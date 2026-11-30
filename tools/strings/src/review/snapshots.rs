//! The snapshots the strings review searches for a line that shows an
//! item's text: every `.txt` or `.snap` file under a crate's `tests/`
//! folder, inside a folder named `snapshots` or `screens`, read as plain
//! text and indexed by word.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::{Place, slashed};

/// The lines of the snapshot files, with an index from each word to the
/// lines that hold it.
pub(super) struct Snapshots {
    /// Each line, trimmed, with its file and its line number.
    lines: Vec<(usize, u32, String)>,
    files: Vec<String>,
    words: BTreeMap<String, Vec<u32>>,
}

impl Snapshots {
    pub(super) fn read(root: &Path) -> Snapshots {
        let mut paths = Vec::new();
        if let Ok(entries) = fs::read_dir(root.join("crates")) {
            let mut crates: Vec<PathBuf> =
                entries.filter_map(Result::ok).map(|e| e.path()).collect();
            crates.sort();
            for c in crates {
                walk(&c.join("tests"), false, &mut paths);
            }
        }
        let mut s = Snapshots {
            lines: Vec::new(),
            files: Vec::new(),
            words: BTreeMap::new(),
        };
        for path in paths {
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let f = s.files.len();
            s.files
                .push(slashed(path.strip_prefix(root).unwrap_or(&path)));
            for (n, line) in text.lines().enumerate() {
                let id = s.lines.len() as u32;
                let mut seen = BTreeSet::new();
                for w in words_of(line) {
                    if seen.insert(w) {
                        s.words.entry(w.to_owned()).or_default().push(id);
                    }
                }
                s.lines.push((f, n as u32 + 1, line.trim().to_owned()));
            }
        }
        s
    }

    /// The first snapshot line that holds the longest plain part of the
    /// texts, cut to its first few words, since a snapshot wraps a long
    /// text over several lines.
    pub(super) fn find(&self, texts: &[String]) -> Option<Place> {
        let needle = needle(texts)?;
        // a word of the needle that no snapshot has means no line holds it
        let mut postings = Vec::new();
        for w in words_of(&needle) {
            postings.push(self.words.get(w)?);
        }
        let rarest = postings.into_iter().min_by_key(|ids| ids.len())?;
        rarest.iter().find_map(|&id| {
            let (f, n, line) = self.lines.get(id as usize)?;
            holds(line, &needle).then(|| Place {
                label: line.clone(),
                file: self.files[*f].clone(),
                line: *n,
            })
        })
    }
}

/// Every snapshot file under `dir`; `inside` says whether `dir` is
/// already inside a folder named `snapshots` or `screens`.
fn walk(dir: &Path, inside: bool, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            walk(
                &path,
                inside || name == "snapshots" || name == "screens",
                out,
            );
        } else if inside && (name.ends_with(".txt") || name.ends_with(".snap")) {
            out.push(path);
        }
    }
}

/// The words of a line: its runs of letters and digits.
fn words_of(line: &str) -> impl Iterator<Item = &str> {
    line.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
}

/// What to search the snapshots for: the longest part of the texts
/// between `{name}` parts, trimmed, cut to its first 32 characters at a
/// word's end. A part of fewer than 3 characters, or one with no letter or
/// digit, finds nothing useful.
fn needle(texts: &[String]) -> Option<String> {
    let mut best = String::new();
    for text in texts {
        for part in plain_parts(text) {
            let part = part.trim();
            if part.chars().count() > best.chars().count() {
                best = part.to_owned();
            }
        }
    }
    if best.chars().count() > 32 {
        let cut: String = best.chars().take(32).collect();
        best = match cut.rfind(' ') {
            Some(at) if at > 8 => cut[..at].trim_end().to_owned(),
            _ => cut,
        };
    }
    (best.chars().count() >= 3 && best.chars().any(char::is_alphanumeric)).then_some(best)
}

/// The parts of a format template between its `{…}` placeholders, with
/// `{{` and `}}` read as the braces they print.
fn plain_parts(text: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' if chars.peek() == Some(&c) => {
                chars.next();
                if let Some(p) = parts.last_mut() {
                    p.push(c);
                }
            }
            '{' => {
                for c in chars.by_ref() {
                    if c == '}' {
                        break;
                    }
                }
                parts.push(String::new());
            }
            c => {
                if let Some(p) = parts.last_mut() {
                    p.push(c);
                }
            }
        }
    }
    parts
}

/// Whether `line` holds `needle` where neither end splits a word.
fn holds(line: &str, needle: &str) -> bool {
    let alnum_start = needle.chars().next().is_some_and(char::is_alphanumeric);
    let alnum_end = needle.chars().last().is_some_and(char::is_alphanumeric);
    line.match_indices(needle).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + needle.len()..].chars().next();
        !(alnum_start && before.is_some_and(char::is_alphanumeric))
            && !(alnum_end && after.is_some_and(char::is_alphanumeric))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_needle_is_the_longest_plain_part_cut_at_a_word() {
        let t = |s: &str| vec![s.to_owned()];
        assert_eq!(
            needle(&t("{n} fonts found")).as_deref(),
            Some("fonts found")
        );
        assert_eq!(
            needle(&t("press {key} to open the font set editor and change it")).as_deref(),
            Some("to open the font set editor and")
        );
        assert_eq!(needle(&t("{{literal}} {x}")).as_deref(), Some("{literal}"));
        assert_eq!(needle(&t("{a}: {b}")), None);
        assert_eq!(needle(&t("ok")), None);
    }

    #[test]
    fn a_line_holds_a_needle_only_at_word_ends() {
        assert!(holds("  Size   12", "Size"));
        assert!(!holds("  Sizes  12", "Size"));
        assert!(holds("[q] quit", "[q]"));
    }
}
