//! The snapshot that an export is. `vtium-strings export` names its file
//! for the commit the tree was at, as `strings-<commit>.csv`, and
//! `vtium-strings import` reads that commit back from the file's name, or
//! from `--commit`. Before it writes, the import asks git which words.rs
//! files and tables changed between that commit and the working tree, and
//! counts the file's rows that sit in them. The count only warns: the
//! import still refuses each row whose text the source no longer says.
//!
//! References:
//! - ADR-1514 D4: the export and import, which the maintainer asked for on
//!   2026-12-16 as a snapshot: export, edit the file while other work goes
//!   on, then apply the edits in bulk.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use crate::csv;
use crate::export::targets;
use crate::tables;

/// The fewest hex digits a commit takes in a file's name, as git's
/// shortest abbreviation.
const SHORTEST: usize = 7;

/// The name of the file that an export of the commit `commit` writes by
/// default.
pub fn file_name(commit: &str) -> String {
    format!("strings-{commit}.csv")
}

/// The commit that the name of the file `path` holds: the hex digits after
/// `strings-` in a name that ends in `.csv`, at least seven, up to the
/// first character that is neither a digit nor a letter. A spreadsheet
/// that saves `strings-1a2b3c4d5.csv` as `strings-1a2b3c4d5 (2).csv` keeps
/// the commit.
pub fn commit_of_name(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let rest = name.strip_suffix(".csv")?.strip_prefix("strings-")?;
    let end = rest
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(rest.len());
    let commit = &rest[..end];
    (commit.len() >= SHORTEST && commit.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| commit.to_owned())
}

/// Runs git in `root` with `args`, and returns what it prints, or why it
/// failed.
fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// The short id of the commit that the tree at `root` has checked out.
pub fn head(root: &Path) -> Result<String, String> {
    git(root, &["rev-parse", "--short", "HEAD"])
}

/// Whether git in `root` knows `commit` as a commit.
pub fn known(root: &Path, commit: &str) -> bool {
    git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{commit}^{{commit}}"),
        ],
    )
    .is_ok()
}

/// Whether the export reads the file at `path`, from the top of the tree:
/// a words.rs, or one of the tables.
fn holds_texts(path: &str) -> bool {
    path == "words.rs" || path.ends_with("/words.rs") || tables::known().contains(&path)
}

/// The words.rs files and tables of the tree at `root` that differ
/// between `commit` and the working tree, by their paths from `root`.
pub fn changed(root: &Path, commit: &str) -> Result<Vec<String>, String> {
    let listed = git(
        root,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "--relative",
            commit,
            "--",
        ],
    )?;
    Ok(listed
        .lines()
        .filter(|path| holds_texts(path))
        .map(str::to_owned)
        .collect())
}

/// How many rows of a CSV file sit in the changed files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drift {
    /// Every row of the file, the header left out.
    pub rows: usize,
    /// The rows whose text sits in a changed file.
    pub changed: usize,
    /// The rows of `changed` that hold a replacement.
    pub replaced: usize,
}

/// Counts the rows of `file`, a CSV file that the export wrote, whose text
/// sits in one of the files `changed` names. A row's file is the one the
/// tree at `root` holds its identifier in, or else the file of its
/// `where` column. A row that holds nothing at all is left out.
pub fn drift(root: &Path, file: &str, changed: &[String]) -> Result<Drift, String> {
    let records = csv::parse(file)?;
    let Some((header, rows)) = records.split_first() else {
        return Ok(Drift::default());
    };
    let column = |name: &str| header.fields.iter().position(|h| h.trim() == name);
    let (identifier, replacement, place) =
        (column("identifier"), column("replacement"), column("where"));
    let found = targets(root)?;
    let files: BTreeMap<&str, &str> = found
        .iter()
        .map(|t| (t.identifier.as_str(), t.file.as_str()))
        .collect();
    let changed: BTreeSet<&str> = changed.iter().map(String::as_str).collect();
    let mut drift = Drift::default();
    for row in rows {
        let field = |i: Option<usize>| {
            i.and_then(|i| row.fields.get(i))
                .map_or("", |f| f.as_str())
                .trim()
        };
        if row.fields.iter().all(|f| f.trim().is_empty()) {
            continue;
        }
        drift.rows += 1;
        let file = files.get(field(identifier)).copied().unwrap_or_else(|| {
            let place = field(place);
            place.rsplit_once(':').map_or(place, |(file, _)| file)
        });
        if changed.contains(file) {
            drift.changed += 1;
            if !field(replacement).is_empty() {
                drift.replaced += 1;
            }
        }
    }
    Ok(drift)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_s_name_gives_its_commit() {
        let commit = |name: &str| commit_of_name(Path::new(name));
        assert_eq!(
            commit("target/strings/strings-f3d0e883d.csv").as_deref(),
            Some("f3d0e883d")
        );
        assert_eq!(
            commit("strings-F3D0E883D (2).csv").as_deref(),
            Some("F3D0E883D")
        );
        assert_eq!(
            commit("strings-f3d0e883d-edited.csv").as_deref(),
            Some("f3d0e883d")
        );
        assert_eq!(commit("strings.csv"), None);
        assert_eq!(commit("strings-f3d0e8.csv"), None, "too short");
        assert_eq!(commit("strings-f3d0e883g.csv"), None, "not hex");
        assert_eq!(commit("strings-f3d0e883d.tsv"), None);
        assert_eq!(commit("edits-f3d0e883d.csv"), None);
    }

    #[test]
    fn a_words_file_or_a_table_holds_texts_and_other_files_do_not() {
        assert!(holds_texts("crates/demo/src/words.rs"));
        assert!(holds_texts(
            "docs/architecture/platform/ADR-1407-commands.tsv"
        ));
        assert!(!holds_texts("crates/demo/src/lib.rs"));
        assert!(!holds_texts("crates/demo/src/keywords.rs"));
    }
}
