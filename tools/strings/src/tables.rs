//! The text columns of the three tables whose rows vtium-config's help,
//! cards and man page show, read for ADR-1520's rules: `means` and `label`
//! in ADR-1403's key table, `summary`, `detail` and `arg-means` in
//! ADR-1407's command table, and `means` in its option table.
//!
//! References:
//! - ADR-1520 D1: the tables' text columns are words vtium shows a
//!   person; an `example` column holds a command, which is not words.
//! - ADR-1520 D5: each failure names the table, the row's id and the
//!   column.

use std::fs;
use std::path::Path;

/// One table the check can read: its path from the top of the tree, the
/// columns that make a row's id, and its text columns.
struct Table {
    path: &'static str,
    id: &'static [&'static str],
    text: &'static [&'static str],
}

/// The tables of ADR-1520 D1.
const TABLES: &[Table] = &[
    Table {
        path: "docs/architecture/platform/ADR-1403-keys.tsv",
        id: &["id"],
        text: &["means", "label"],
    },
    Table {
        path: "docs/architecture/platform/ADR-1407-commands.tsv",
        id: &["id"],
        text: &["summary", "detail", "arg-means"],
    },
    Table {
        path: "docs/architecture/platform/ADR-1407-options.tsv",
        id: &["node", "option"],
        text: &["means"],
    },
];

/// The paths of the tables the check can read, for a message that lists
/// them.
fn known() -> Vec<&'static str> {
    TABLES.iter().map(|t| t.path).collect()
}

/// One text of a table's row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    /// The row's line in the file, counted from 1.
    pub line: u32,
    /// The row's id: its id column, or for the option table its node and
    /// its option, as `install --force`.
    pub id: String,
    pub column: &'static str,
    pub text: String,
}

/// The texts of the table at `path`, a path from the top of the tree at
/// `root`. A cell that holds `-` or nothing holds no text. `arg-means`
/// gives one text for each argument, separated by " | ", and each is a
/// text of its own. Fails on a table the check does not know, and on one
/// whose header lacks a column the check reads.
pub fn read(root: &Path, path: &str) -> Result<Vec<Text>, String> {
    let table = TABLES.iter().find(|t| t.path == path).ok_or_else(|| {
        format!(
            "tools/strings/reworded.tsv names the table {path}, and the check reads only {}",
            known().join(", ")
        )
    })?;
    let file = root.join(path);
    let tsv =
        fs::read_to_string(&file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    let mut lines = tsv
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#'));
    let header: Vec<&str> = lines
        .next()
        .map(|(_, l)| l.split('\t').collect())
        .unwrap_or_default();
    let column = |name: &str| {
        header
            .iter()
            .position(|h| *h == name)
            .ok_or_else(|| format!("{path}: the header has no column {name}"))
    };
    let ids = table
        .id
        .iter()
        .map(|c| column(c))
        .collect::<Result<Vec<_>, _>>()?;
    let texts = table
        .text
        .iter()
        .map(|c| Ok((*c, column(c)?)))
        .collect::<Result<Vec<_>, String>>()?;
    let mut out = Vec::new();
    for (n, line) in lines {
        let cells: Vec<&str> = line.split('\t').collect();
        let cell = |i: usize| cells.get(i).copied().unwrap_or("").trim();
        let id = ids.iter().map(|&i| cell(i)).collect::<Vec<_>>().join(" ");
        for &(name, i) in &texts {
            let parts: Vec<&str> = if name == "arg-means" {
                cell(i).split(" | ").collect()
            } else {
                vec![cell(i)]
            };
            for text in parts.into_iter().map(str::trim) {
                if text.is_empty() || text == "-" {
                    continue;
                }
                out.push(Text {
                    line: u32::try_from(n + 1).unwrap_or(u32::MAX),
                    id: id.clone(),
                    column: name,
                    text: text.to_owned(),
                });
            }
        }
    }
    Ok(out)
}
