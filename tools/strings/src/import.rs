//! `vtium-strings import`: brings the replacements of a file that
//! `vtium-strings export` wrote back into the source. For each row whose
//! `replacement` holds text, the import finds the text the row's
//! `identifier` names, checks that the source still says the row's
//! `text`, checks that the replacement keeps the text's `{name}`
//! placeholders, and writes the replacement in place of the text. A words
//! item's text becomes a Rust string literal written as its old literal
//! was, and a table's text takes its cell's place. Every other byte of the
//! file stays as it was, until rustfmt formats each Rust file the import
//! wrote, so that a long text leaves the file as `cargo fmt` writes it. It
//! refuses a row that fails a check, applies the rest, and then runs the
//! words check on the tree, so a replacement that breaks a rule shows at
//! once. A row whose replacement the source already says is passed over,
//! so the same file can be imported again after its refused rows are
//! fixed. `criteria`, `describes` and `where` never reach the source.
//!
//! References:
//! - ADR-1514 D4: a tool that exports the words for editing elsewhere and
//!   imports the edits back into the words.rs files, which the maintainer
//!   asked for on 2026-12-16.
//! - ADR-1514 D5 and ADR-1520 D5: the rules the words check holds a text
//!   to, which the import runs after it writes.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::check::{Finding, check};
use crate::csv;
use crate::export::{Form, Target, targets};

/// A row the import applied: its identifier, and where the new text is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub identifier: String,
    pub file: String,
    pub line: u32,
}

/// A row the import refused: its line in the CSV file, its identifier,
/// and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub line: u32,
    pub identifier: String,
    pub reason: String,
}

/// What an import did.
#[derive(Debug, Default)]
pub struct Outcome {
    pub applied: Vec<Applied>,
    pub refused: Vec<Refused>,
    /// The identifiers of the rows whose replacement the source already
    /// says, as after an earlier import of the same file.
    pub already: Vec<String>,
    /// What the words check found in the tree after the import wrote.
    pub findings: Vec<Finding>,
}

/// One change to a file: the byte range it replaces, and what goes there.
struct Edit {
    start: usize,
    end: usize,
    new: String,
}

/// Applies the replacements of `file`, the text of a CSV file that the
/// export wrote, to the tree at `root`. Fails, writing nothing, when the
/// file has no `identifier`, `text` or `replacement` column, or when the
/// tree cannot be read; fails after writing when a file cannot be written,
/// rustfmt cannot format a Rust file it wrote, or the words check cannot
/// run.
pub fn import(root: &Path, file: &str) -> Result<Outcome, String> {
    let records = csv::parse(file)?;
    let Some((header, rows)) = records.split_first() else {
        return Err("the file is empty, and has no header row".to_owned());
    };
    let column = |name: &str| {
        header
            .fields
            .iter()
            .position(|h| h.trim() == name)
            .ok_or_else(|| format!("the header row has no column {name}"))
    };
    let (identifier, text, replacement) = (
        column("identifier")?,
        column("text")?,
        column("replacement")?,
    );

    let found = targets(root)?;
    let mut by_identifier: BTreeMap<&str, Vec<&Target>> = BTreeMap::new();
    for t in &found {
        by_identifier.entry(&t.identifier).or_default().push(t);
    }

    let mut outcome = Outcome::default();
    let mut edits: BTreeMap<String, Vec<Edit>> = BTreeMap::new();
    // each identifier replaced so far, with the CSV line that replaced it
    let mut replaced: BTreeMap<String, u32> = BTreeMap::new();
    for row in rows {
        let field = |i: usize| row.fields.get(i).map_or("", String::as_str);
        let (id, old, new) = (field(identifier).trim(), field(text), field(replacement));
        if new.trim().is_empty() || new == old {
            continue;
        }
        let refuse = |reason: String| Refused {
            line: row.line,
            identifier: id.to_owned(),
            reason,
        };
        let target = match by_identifier.get(id).map(Vec::as_slice) {
            Some([one]) => *one,
            Some(several) => {
                outcome.refused.push(refuse(format!(
                    "the identifier names {} texts, at {}, so the import cannot tell which to replace",
                    several.len(),
                    several
                        .iter()
                        .map(|t| format!("{}:{}", t.file, t.line))
                        .collect::<Vec<_>>()
                        .join(" and ")
                )));
                continue;
            }
            None => {
                outcome.refused.push(refuse(unknown(id, &by_identifier)));
                continue;
            }
        };
        if let Some(earlier) = replaced.get(id) {
            outcome.refused.push(refuse(format!(
                "the row on line {earlier} replaces this text already"
            )));
            continue;
        }
        if target.text == new {
            // an earlier import of the same file wrote this row already
            outcome.already.push(id.to_owned());
            replaced.insert(id.to_owned(), row.line);
            continue;
        }
        if target.text != old {
            outcome.refused.push(refuse(format!(
                "the text has changed since the export: {}:{} now says {:?}",
                target.file, target.line, target.text
            )));
            continue;
        }
        let (had, has) = (placeholders(old), placeholders(new));
        if had != has {
            outcome.refused.push(refuse(format!(
                "the replacement must keep the placeholders of the text, {}, and it holds {}",
                listed(&had),
                listed(&has)
            )));
            continue;
        }
        let source = fs::read_to_string(root.join(&target.file))
            .map_err(|e| format!("cannot read {}: {e}", target.file))?;
        let written: Result<Vec<Edit>, String> = target
            .spans
            .iter()
            .map(|&(start, end)| {
                let new = match target.form {
                    Form::Literal => literal(source.get(start..end).unwrap_or(""), new)?,
                    Form::Cell { arg_means } => cell(new, arg_means)?,
                };
                Ok(Edit { start, end, new })
            })
            .collect();
        match written {
            Ok(written) => {
                edits
                    .entry(target.file.clone())
                    .or_default()
                    .extend(written);
                replaced.insert(id.to_owned(), row.line);
                outcome.applied.push(Applied {
                    identifier: id.to_owned(),
                    file: target.file.clone(),
                    line: target.line,
                });
            }
            Err(reason) => outcome.refused.push(refuse(reason)),
        }
    }

    let mut rust = Vec::new();
    for (file, mut edits) in edits {
        let path = root.join(&file);
        let mut source =
            fs::read_to_string(&path).map_err(|e| format!("cannot read {file}: {e}"))?;
        // from the end of the file, so each range still holds when it is replaced
        edits.sort_by_key(|e| std::cmp::Reverse(e.start));
        for e in edits {
            source.replace_range(e.start..e.end, &e.new);
        }
        fs::write(&path, source).map_err(|e| format!("cannot write {file}: {e}"))?;
        if file.ends_with(".rs") {
            rust.push(path);
        }
    }
    if !rust.is_empty() {
        rustfmt(root, &rust)?;
        // rustfmt can move a long text to the line after its name
        let moved = targets(root)?;
        for a in &mut outcome.applied {
            if let [t] = moved
                .iter()
                .filter(|t| t.identifier == a.identifier)
                .collect::<Vec<_>>()[..]
            {
                a.line = t.line;
            }
        }
    }
    if !outcome.applied.is_empty() {
        outcome.findings = check(root)?.findings;
    }
    Ok(outcome)
}

/// Formats the Rust files at `paths` as `cargo fmt` does, so that a text
/// that makes its line too long leaves the file as `cargo fmt --all
/// --check` wants it. rustfmt takes the edition from the workspace's
/// `Cargo.toml` at `root`, as cargo passes it, or 2024 when that file
/// names none.
fn rustfmt(root: &Path, paths: &[std::path::PathBuf]) -> Result<(), String> {
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    let edition = manifest
        .lines()
        .find_map(|l| l.trim().strip_prefix("edition = "))
        .map_or("2024", |e| e.trim_matches('"'));
    let out = Command::new("rustfmt")
        .args(["--edition", edition])
        .args(paths)
        .output()
        .map_err(|e| format!("wrote the texts, and cannot run rustfmt on them: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "wrote the texts, and rustfmt could not format them: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// Why no text has the identifier `id`: an item that has a different
/// number of texts now gets a hint.
fn unknown(id: &str, by_identifier: &BTreeMap<&str, Vec<&Target>>) -> String {
    let base = id.split_once('#').map_or(id, |(base, _)| base);
    let now: Vec<&str> = by_identifier
        .keys()
        .copied()
        .filter(|k| *k == base || k.strip_prefix(base).is_some_and(|r| r.starts_with('#')))
        .collect();
    if now.is_empty() || base.contains('/') {
        "no words item or table text has this identifier".to_owned()
    } else {
        format!(
            "no text has this identifier, and the item's texts are now {}: the item has changed since the export",
            now.join(", ")
        )
    }
}

/// The placeholders of a text: the name in each `{name}` or
/// `{name:spec}`, and an empty name for `{}` or `{:?}`. `{{` and `}}`
/// are braces, not placeholders.
pub fn placeholders(text: &str) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    let mut rest = text;
    while let Some(at) = rest.find(['{', '}']) {
        let brace = &rest[at..at + 1];
        rest = &rest[at + 1..];
        if brace == "}" {
            rest = rest.strip_prefix('}').unwrap_or(rest);
            continue;
        }
        if let Some(after) = rest.strip_prefix('{') {
            rest = after;
            continue;
        }
        let end = rest.find('}').unwrap_or(rest.len());
        let inside = &rest[..end];
        out.insert(
            inside
                .split_once(':')
                .map_or(inside, |(name, _)| name)
                .trim(),
        );
        rest = rest.get(end + 1..).unwrap_or("");
    }
    out
}

fn listed(names: &BTreeSet<&str>) -> String {
    if names.is_empty() {
        return "none".to_owned();
    }
    names
        .iter()
        .map(|n| format!("{{{n}}}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A table cell's new text. A tab or a line break would end the cell or
/// the row, and an `arg-means` cell separates its arguments with " | ".
fn cell(text: &str, arg_means: bool) -> Result<String, String> {
    if text.contains(['\t', '\n', '\r']) {
        return Err("a table's text cannot hold a tab or a line break".to_owned());
    }
    if arg_means && text.contains(" | ") {
        return Err(
            "an argument's text cannot hold \" | \", which separates the arguments".to_owned(),
        );
    }
    Ok(text.trim().to_owned())
}

/// `text` written as a Rust string literal in the form of `original`, the
/// literal it replaces. A raw string stays raw, with more `#` when the
/// text needs them, unless the text holds a carriage return, which a raw
/// string cannot. An ordinary string escapes `\` and `"`, writes a line
/// break, a tab and each other control character as an escape, and writes
/// a character that `original` wrote as an escape with the same escape.
/// Fails on a byte string or a C string, which no words item uses.
pub fn literal(original: &str, text: &str) -> Result<String, String> {
    let open = original.find('"').unwrap_or(0);
    let prefix = original.get(..open).unwrap_or("");
    if prefix.contains(['b', 'c']) {
        return Err(format!(
            "the text is the byte or C string {original}, which the import does not write"
        ));
    }
    if prefix.starts_with('r') && !text.contains('\r') {
        let mut hashes = prefix.matches('#').count();
        while text.contains(&format!("\"{}", "#".repeat(hashes))) {
            hashes += 1;
        }
        let hashes = "#".repeat(hashes);
        return Ok(format!("r{hashes}\"{text}\"{hashes}"));
    }
    let kept = if prefix.starts_with('r') {
        BTreeMap::new()
    } else {
        escapes(original)
    };
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c if kept.contains_key(&c) => out.push_str(&kept[&c]),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    Ok(out)
}

/// Each character that the ordinary string literal `original` writes as an
/// escape, with the escape as it is written, such as `\u{2014}` for an em
/// dash.
fn escapes(original: &str) -> BTreeMap<char, String> {
    let mut out = BTreeMap::new();
    let open = original.find('"').map_or(0, |at| at + 1);
    let body = original
        .get(open..original.len().saturating_sub(1))
        .unwrap_or("");
    let mut rest = body;
    while let Some(at) = rest.find('\\') {
        rest = &rest[at..];
        let len = match rest.as_bytes().get(1) {
            Some(b'x') => 4,
            Some(b'u') => rest.find('}').map_or(rest.len(), |end| end + 1),
            Some(_) => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
            None => rest.len(),
        };
        let escape = &rest[..len.min(rest.len())];
        let value = crate::lex::value(&format!("\"{escape}\""));
        let mut chars = value.chars();
        if let (Some(c), None) = (chars.next(), chars.next())
            && !matches!(c, '\\' | '"')
        {
            out.entry(c).or_insert_with(|| escape.to_owned());
        }
        rest = &rest[len.min(rest.len())..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lex;

    #[test]
    fn a_literal_written_again_from_its_own_text_is_the_same_literal() {
        for original in [
            r#""plain words""#,
            r#""say \"hi\" \\ there""#,
            r#""a dash \u{2014} and a tab\t""#,
            r#""an \x41 and an \'""#,
            "r\"raw \\ text\"",
            "r#\"raw \"quoted\" text\"#",
            r#""{n} of {total}, {{braces}}""#,
        ] {
            assert_eq!(
                literal(original, &lex::value(original)).as_deref(),
                Ok(original),
                "{original}"
            );
        }
    }

    #[test]
    fn a_raw_string_takes_more_hashes_when_the_text_needs_them() {
        assert_eq!(
            literal("r\"x\"", "say \"hi\"").as_deref(),
            Ok("r#\"say \"hi\"\"#")
        );
        assert_eq!(
            literal("r#\"x\"#", "a \"# b").as_deref(),
            Ok("r##\"a \"# b\"##")
        );
        assert_eq!(literal("r\"x\"", "a\rb").as_deref(), Ok("\"a\\rb\""));
    }

    #[test]
    fn placeholders_are_named_and_doubled_braces_are_not() {
        let found: Vec<&str> = placeholders("{n} of {total:>4} {{x}} {} {:?}")
            .into_iter()
            .collect();
        assert_eq!(found, ["", "n", "total"]);
    }
}
