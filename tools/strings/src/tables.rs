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
    /// What to call the table in a sentence.
    name: &'static str,
    id: &'static [&'static str],
    text: &'static [&'static str],
}

/// The tables of ADR-1520 D1.
const TABLES: &[Table] = &[
    Table {
        path: "docs/architecture/platform/ADR-1403-keys.tsv",
        name: "ADR-1403's key table",
        id: &["id"],
        text: &["means", "label"],
    },
    Table {
        path: "docs/architecture/platform/ADR-1407-commands.tsv",
        name: "ADR-1407's command table",
        id: &["id"],
        text: &["summary", "detail", "arg-means"],
    },
    Table {
        path: "docs/architecture/platform/ADR-1407-options.tsv",
        name: "ADR-1407's option table",
        id: &["node", "option"],
        text: &["means"],
    },
];

/// The paths of the tables the check can read, in the order of ADR-1520
/// D1.
pub fn known() -> Vec<&'static str> {
    TABLES.iter().map(|t| t.path).collect()
}

/// What to call the table at `path` in a sentence, as "ADR-1403's key
/// table", or the path itself for a table the check does not know.
pub fn name(path: &str) -> &str {
    TABLES
        .iter()
        .find(|t| t.path == path)
        .map_or(path, |t| t.name)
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
    /// Where the text starts and ends in the file, as byte offsets, so
    /// that `vtium-strings import` can write a new text in its place.
    pub start: usize,
    pub end: usize,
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
    // each line with its number and the offset it starts at
    let mut offset = 0;
    let mut lines = tsv
        .split_inclusive('\n')
        .map(|l| {
            let at = offset;
            offset += l.len();
            (at, l.trim_end_matches('\n').trim_end_matches('\r'))
        })
        .enumerate()
        .filter(|(_, (_, l))| !l.trim().is_empty() && !l.starts_with('#'));
    let header: Vec<&str> = lines
        .next()
        .map(|(_, (_, l))| l.split('\t').collect())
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
    for (n, (at, line)) in lines {
        let cells = pieces(line, "\t", at);
        let cell = |i: usize| cells.get(i).copied().unwrap_or((0, ""));
        let id = ids.iter().map(|&i| cell(i).1).collect::<Vec<_>>().join(" ");
        for &(name, i) in &texts {
            let (at, text) = cell(i);
            let parts = if name == "arg-means" {
                pieces(text, " | ", at)
            } else {
                vec![(at, text)]
            };
            for (start, text) in parts.into_iter().map(|(at, p)| trimmed(at, p)) {
                if text.is_empty() || text == "-" {
                    continue;
                }
                out.push(Text {
                    line: u32::try_from(n + 1).unwrap_or(u32::MAX),
                    id: id.clone(),
                    column: name,
                    text: text.to_owned(),
                    start,
                    end: start + text.len(),
                });
            }
        }
    }
    Ok(out)
}

/// The pieces of `s` between each `sep`, each trimmed, with the offset it
/// starts at, counted from `at`, the offset of `s`.
fn pieces<'a>(s: &'a str, sep: &str, at: usize) -> Vec<(usize, &'a str)> {
    let mut offset = at;
    s.split(sep)
        .map(|piece| {
            let found = trimmed(offset, piece);
            offset += piece.len() + sep.len();
            found
        })
        .collect()
}

/// `s` trimmed, with the offset it then starts at, counted from `at`, the
/// offset of `s`.
fn trimmed(at: usize, s: &str) -> (usize, &str) {
    let start = s.trim_start();
    (at + s.len() - start.len(), start.trim_end())
}
