//! The maintainer's approvals, taken off the unapproved lists. The sheet's
//! page writes each approved row as `LIST<TAB>NAME`, where LIST is the path
//! of an `unapproved.tsv` from the checkout's root and NAME the row's first
//! field. `picture-sheet --apply FILE` removes each such row from its list
//! in the working tree, and leaves every other line of the list as it was.
//! The file may hold the page's whole verdict text: a line whose first
//! field is not the path of an unapproved list is passed over.
//!
//! References:
//! - ADR-1503 D10: only the maintainer approves a pixel baseline, by eye.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path};

use crate::stores::UNAPPROVED;
use crate::{Error, Result};

/// What [`apply`] did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// Each list it changed, and the rows it removed from it.
    pub removed: BTreeMap<String, Vec<String>>,
    /// The rows it was asked to remove that their list does not hold, as
    /// `LIST<TAB>NAME`.
    pub absent: Vec<String>,
}

/// The rows `text` asks to remove, by list, in the order it gives them.
pub fn read(text: &str) -> Result<BTreeMap<String, Vec<String>>> {
    let mut rows: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in text.lines() {
        let Some((list, name)) = line.split_once('\t') else {
            continue;
        };
        let (list, name) = (list.trim(), name.trim());
        if !list.ends_with(UNAPPROVED) || list.starts_with('#') {
            continue;
        }
        let safe = Path::new(list)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        if !safe {
            return Err(Error(format!(
                "{list} is not a path under the checkout's root"
            )));
        }
        if name.is_empty() {
            return Err(Error(format!("{list}: a row with no name")));
        }
        rows.entry(list.to_string())
            .or_default()
            .push(name.to_string());
    }
    Ok(rows)
}

/// Removes each row that `text` names from its list under `root`.
pub fn apply(root: &Path, text: &str) -> Result<Applied> {
    let mut applied = Applied::default();
    for (list, names) in read(text)? {
        let path = root.join(&list);
        let old = fs::read_to_string(&path)
            .map_err(|e| Error(format!("cannot read {}: {e}", path.display())))?;
        let first = |line: &str| line.split('\t').next().unwrap_or("").trim().to_string();
        let mut kept = String::with_capacity(old.len());
        let mut removed = Vec::new();
        for line in old.split_inclusive('\n') {
            let name = first(line.trim_end_matches('\n'));
            if !line.starts_with('#') && names.contains(&name) {
                removed.push(name);
            } else {
                kept.push_str(line);
            }
        }
        for name in &names {
            if !removed.contains(name) {
                applied.absent.push(format!("{list}\t{name}"));
            }
        }
        if !removed.is_empty() {
            fs::write(&path, kept)
                .map_err(|e| Error(format!("cannot write {}: {e}", path.display())))?;
            applied.removed.insert(list, removed);
        }
    }
    Ok(applied)
}
