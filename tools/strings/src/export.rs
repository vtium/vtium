//! `vtium-strings export`: every text that vtium shows a person and that
//! the words check reads, one row each, in a CSV file that a person can
//! edit in a spreadsheet and bring back with `vtium-strings import`. The
//! rows are the texts of each words item that the strings review lists,
//! in the review's order, and then the texts of the three tables of
//! ADR-1520 D1 that the tree holds.
//!
//! A row's columns:
//!
//! - `identifier`: a words item's full path, as
//!   `vtium_config_tab_looks::forms::words::NAME`, with `#k` after it for
//!   the item's text `k`, counted from 1, when the item has more than one
//!   text. A table's text is its path, its row's id and its column,
//!   joined by `#`, as
//!   `docs/architecture/platform/ADR-1407-commands.tsv#install#summary`,
//!   with `#k` for each argument of an `arg-means` cell that names more
//!   than one.
//! - `describes`: the item's doc comment, or which table, row and column
//!   holds the text.
//! - `text`: the text exactly as the source means it. For a words item,
//!   that is the string literal's value: an escape such as `\"` or `\n`
//!   becomes the character it stands for, and a format template keeps
//!   each `{name}` and each `{{` as the source writes it. A table's text
//!   is its cell's text.
//! - `replacement` and `criteria`, empty: a person writes the new text and
//!   the reason for it there.
//! - `where`: the file and line of the text, for the reader. The import
//!   ignores it.
//!
//! References:
//! - ADR-1514 D4: the words.rs files are where the words live, and a tool
//!   that exports them for editing elsewhere and imports the edits back
//!   can come when the maintainer asks for one. The maintainer asked on
//!   2026-12-16, for a CSV file whose edits come back "like a lint".
//! - ADR-1520 D1: the three tables whose text columns are words vtium
//!   shows a person.

use std::path::Path;

use crate::csv;
use crate::review;
use crate::tables;

/// The columns of the file, in order.
pub const COLUMNS: [&str; 6] = [
    "identifier",
    "describes",
    "text",
    "replacement",
    "criteria",
    "where",
];

/// One text that the export writes a row for and the import can replace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub identifier: String,
    pub describes: String,
    pub text: String,
    /// The file that holds the text, from the top of the tree.
    pub file: String,
    pub line: u32,
    /// Where the text is written in `file`, as byte ranges: one for a
    /// table's cell, and one for each literal of a words item's text.
    pub spans: Vec<(usize, usize)>,
    pub form: Form,
}

/// How the file writes the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// A Rust string literal in a words.rs.
    Literal,
    /// A cell of a table, or one argument's text in an `arg-means` cell.
    Cell { arg_means: bool },
}

/// Every text of the tree at `root` that the export lists, in its order.
pub fn targets(root: &Path) -> Result<Vec<Target>, String> {
    let found = review::collect(root)?;
    let mut out = Vec::new();
    for item in &found.items {
        let several = item.texts.len() > 1;
        for (k, (text, source)) in item.texts.iter().zip(&item.sources).enumerate() {
            out.push(Target {
                identifier: if several {
                    format!("{}#{}", item.id, k + 1)
                } else {
                    item.id.clone()
                },
                describes: item.doc.clone(),
                text: text.clone(),
                file: item.file.clone(),
                line: source.line,
                spans: source.spans.clone(),
                form: Form::Literal,
            });
        }
    }
    for path in tables::known() {
        if !root.join(path).is_file() {
            continue;
        }
        let texts = tables::read(root, path)?;
        // the texts of one cell: one, or an `arg-means` cell's arguments
        for cell in texts.chunk_by(|a, b| a.line == b.line && a.column == b.column) {
            for (k, t) in cell.iter().enumerate() {
                let mut identifier = format!("{path}#{}#{}", t.id, t.column);
                let mut describes = format!(
                    "{}: the {} column of the row {}",
                    tables::name(path),
                    t.column,
                    t.id
                );
                if cell.len() > 1 {
                    identifier = format!("{identifier}#{}", k + 1);
                    describes = format!("{describes}, argument {}", k + 1);
                }
                out.push(Target {
                    identifier,
                    describes,
                    text: t.text.clone(),
                    file: path.to_owned(),
                    line: t.line,
                    spans: vec![(t.start, t.end)],
                    form: Form::Cell {
                        arg_means: t.column == "arg-means",
                    },
                });
            }
        }
    }
    Ok(out)
}

/// The CSV file of `targets`: the header, then a row for each, with
/// `replacement` and `criteria` empty.
pub fn csv(targets: &[Target]) -> String {
    let mut out = String::new();
    csv::record(&mut out, &COLUMNS);
    for t in targets {
        let place = format!("{}:{}", t.file, t.line);
        csv::record(
            &mut out,
            &[&t.identifier, &t.describes, &t.text, "", "", &place],
        );
    }
    out
}
