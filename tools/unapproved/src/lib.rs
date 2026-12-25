//! The unapproved lists: each store of baselines keeps a file named
//! `unapproved.tsv` that lists the baselines the maintainer has not
//! approved yet. A listed baseline is compared and reported, and fails no
//! run. A baseline the list does not name is approved, and a difference
//! from it fails.
//!
//! Every list has one format. A line that starts with `#` is a comment,
//! and a blank line is skipped. Every other line is a row: the baseline's
//! key, a tab, and the reason it waits for review. The key is whatever
//! name the store gives a baseline, such as a test case's name or a
//! `VARIANT/SCREEN` path, and the store checks that each key names one of
//! its baselines. [`List::parse`] refuses a row with no tab, with a second
//! tab, with no key or with no reason, and a key listed twice, naming the
//! file and the line.
//!
//! A tool that writes a new baseline adds its row with [`List::add`], and
//! the picture sheet takes an approved row off with [`List::remove`].
//! Both keep every other line of the file as it was, comments and order
//! included, so [`List::text`] gives back the file's own bytes with only
//! that row added or taken away.
//!
//! [`stores`] reads which stores a tree has, and where the baselines and the
//! list of each are.
//!
//! References:
//! - ADR-1503 D10: a baseline written from vtium's own output waits for
//!   review, and its author never approves it.
//! - ADR-1503 D11: an unapproved baseline is compared and reported, and
//!   fails no run; each store's list is a file named `unapproved.tsv`.

pub mod stores;

use std::fmt;
use std::path::{Path, PathBuf};

/// The file name every unapproved list has.
pub const FILE: &str = "unapproved.tsv";

/// Why a list could not be read, written or changed, with the file and,
/// for a bad row, its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    /// The error that `why` tells.
    pub fn new(why: String) -> Error {
        Error(why)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<Error> for String {
    fn from(e: Error) -> String {
        e.0
    }
}

/// A row of a list: a baseline's key and the reason it waits for review.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub key: String,
    pub reason: String,
    /// The row's line in the file, counted from 0, which [`List::remove`]
    /// takes out.
    at: usize,
}

/// An unapproved list: the file's lines as they were read, and its rows in
/// the file's order.
#[derive(Clone, Debug)]
pub struct List {
    file: PathBuf,
    /// Each line with its line end, so that the text is given back as it
    /// was read. A removed row leaves an empty string, which keeps every
    /// other row's place.
    lines: Vec<String>,
    rows: Vec<Row>,
}

impl List {
    /// Reads the list `text`, which came from `file`. `file` names the list
    /// in each message, and [`List::write`] writes to it.
    pub fn parse(file: impl AsRef<Path>, text: &str) -> Result<List, Error> {
        let file = file.as_ref().to_path_buf();
        let lines: Vec<String> = text.split_inclusive('\n').map(str::to_owned).collect();
        let mut rows: Vec<Row> = Vec::new();
        for (at, line) in lines.iter().enumerate() {
            let line = line.strip_suffix('\n').unwrap_or(line);
            let line = line.strip_suffix('\r').unwrap_or(line);
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let fault = |what: String| Error(format!("{}:{}: {what}", file.display(), at + 1));
            let Some((key, reason)) = line.split_once('\t') else {
                return Err(fault(
                    "this row has no tab. A row is the key, a tab and the reason.".to_owned(),
                ));
            };
            if reason.contains('\t') {
                return Err(fault(
                    "this row has a second tab. A row is the key, a tab and the reason.".to_owned(),
                ));
            }
            if key.is_empty() {
                return Err(fault("this row has no key before its tab.".to_owned()));
            }
            if reason.trim().is_empty() {
                return Err(fault(format!("{key} has no reason after its tab.")));
            }
            if let Some(first) = rows.iter().find(|r| r.key == key) {
                return Err(fault(format!(
                    "{key} is listed twice. It is listed first on line {}.",
                    first.at + 1
                )));
            }
            rows.push(Row {
                key: key.to_owned(),
                reason: reason.to_owned(),
                at,
            });
        }
        Ok(List { file, lines, rows })
    }

    /// Reads the list at `path`. A file that cannot be read is an error.
    pub fn read(path: impl AsRef<Path>) -> Result<List, Error> {
        let path = path.as_ref();
        let text =
            std::fs::read_to_string(path).map_err(|e| Error(format!("{}: {e}", path.display())))?;
        List::parse(path, &text)
    }

    /// Reads the list at `path`, or gives an empty list when no file is
    /// there. Any other error is an error.
    pub fn read_or_empty(path: impl AsRef<Path>) -> Result<List, Error> {
        let path = path.as_ref();
        match std::fs::read_to_string(path) {
            Ok(text) => List::parse(path, &text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => List::parse(path, ""),
            Err(e) => Err(Error(format!("{}: {e}", path.display()))),
        }
    }

    /// The file the list came from.
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// The rows, in the file's order.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The keys, in the file's order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.rows.iter().map(|r| r.key.as_str())
    }

    /// The reason the list gives for `key`, when it lists `key`.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.rows
            .iter()
            .find(|r| r.key == key)
            .map(|r| r.reason.as_str())
    }

    /// Whether the list names `key`.
    pub fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// Adds the row `key` with `reason` at the end of the list, and returns
    /// whether it added the row: a key the list already names keeps its
    /// row as it is. A key or reason that would not read back as the same
    /// row is refused: an empty key, a blank reason, a tab or a line end in
    /// either, and a key that starts with `#`, which would read as a
    /// comment.
    pub fn add(&mut self, key: &str, reason: &str) -> Result<bool, Error> {
        let breaks = |s: &str| s.contains(['\t', '\n', '\r']);
        if key.is_empty() || key.starts_with('#') || breaks(key) {
            return Err(Error(format!(
                "{}: {key:?} cannot be a key. A key is one line of text, with no tab, and does not start with #.",
                self.file.display()
            )));
        }
        if reason.trim().is_empty() || breaks(reason) {
            return Err(Error(format!(
                "{}: {reason:?} cannot be the reason for {key}. A reason is one line of text, with no tab.",
                self.file.display()
            )));
        }
        if self.contains(key) {
            return Ok(false);
        }
        if let Some(last) = self.lines.iter_mut().rev().find(|l| !l.is_empty())
            && !last.ends_with('\n')
        {
            last.push('\n');
        }
        self.rows.push(Row {
            key: key.to_owned(),
            reason: reason.to_owned(),
            at: self.lines.len(),
        });
        self.lines.push(format!("{key}\t{reason}\n"));
        Ok(true)
    }

    /// Takes the row of `key` out of the list, and returns whether the list
    /// named it.
    pub fn remove(&mut self, key: &str) -> bool {
        let Some(i) = self.rows.iter().position(|r| r.key == key) else {
            return false;
        };
        let row = self.rows.remove(i);
        if let Some(line) = self.lines.get_mut(row.at) {
            line.clear();
        }
        true
    }

    /// The list's text: the file as it was read, with each row that
    /// [`List::add`] added and without each row that [`List::remove`]
    /// took out.
    pub fn text(&self) -> String {
        self.lines.concat()
    }

    /// Writes the list's text to the file it came from.
    pub fn write(&self) -> Result<(), Error> {
        std::fs::write(&self.file, self.text())
            .map_err(|e| Error(format!("{}: {e}", self.file.display())))
    }
}

#[cfg(test)]
mod tests;
