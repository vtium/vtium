//! The words check, `make strings-check`. Every string of more than one
//! word that vtium shows a person lives in a file named `words.rs`, beside
//! the code that shows it. The check reads every `.rs` file under
//! `crates/` and `tools/` with a lexer of its own, and fails, naming each
//! `path:line`, on seven kinds of failure in the crates that
//! `tools/strings/crates.tsv` lists: a string of more than one word
//! outside a words.rs, a words item nothing uses, a words item or a
//! words.rs without its comment, an unnamed placeholder, a line break in a
//! text, a test that repeats a text, and a word that `forbidden.tsv`
//! forbids. In the crates and tables that `tools/strings/reworded.tsv`
//! lists, it also fails on three of ADR-1520's rules: a sentence of more
//! than 25 words, a sentence that opens with "It", or with "This" or
//! "That" before a verb, and a word that `dictionary.tsv` lists as one not
//! to use. docs/contributing/strings.md gives the loop of a person who
//! edits the words.
//!
//! The same crate draws the strings review, `make strings-review`: a page
//! that lists every words item with its text, its file and line, and the
//! code that shows it, so that a person can find a text to edit.
//!
//! `make strings-export` writes every text into a CSV file that a person
//! can edit in a spreadsheet, and `make strings-import` writes the file's
//! replacements back into the words.rs files and the tables, then runs
//! the check. The file's name records the commit it was exported from,
//! and the import says which words.rs files and tables changed since.
//!
//! References:
//! - ADR-1514 D4: the tool, a crate with no dependency that lexes the
//!   source itself, and no report.
//! - ADR-1514 D5: the check and its seven kinds of failure.
//! - ADR-1520 D5 and D6 item 2: the three rules of the rewording, and the
//!   list of what a card has reworded.
//! - ADR-1514 D4: a tool that exports the words and imports the edits back
//!   can come when the maintainer asks for one, as the maintainer did on
//!   2026-12-16.

#![forbid(unsafe_code)]

pub mod check;
pub mod csv;
pub mod export;
pub mod import;
pub mod lex;
pub mod review;
pub mod rules;
pub mod scan;
pub mod snapshot;
pub mod ste;
pub mod tables;
pub mod tree;

pub use check::{Finding, Report, Rule, check};
