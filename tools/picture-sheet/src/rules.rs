//! The layout rules that hold on every screen of vtium-config, read from a
//! text baseline alone. The layout check of a bulk rewording
//! ([`crate::layout`]) compares a screen at two commits. This check reads
//! one screen as it is, so a screen that breaks a rule fails on the day a
//! baseline shows it, whatever moved it.
//!
//! The check finds three kinds of break, each named by the rules of every
//! screen that it reads:
//!
//! - `beside-box`, rules 15 and 17: a letter or a mark of a word, such as
//!   `,` or `'`, touches the outside of a box's left or right edge. A box
//!   over a screen covers each line it sits on from edge to edge, so no
//!   part of a word beneath it shows beside it, and a text that runs under
//!   a box shows the same mark.
//! - `ellipsis`, rule 16: a sentence ends in `…`. A text counts as a
//!   sentence when it holds a key in brackets, `. ` or `? `, or six words
//!   or more. Only a name in a list may end in `…`, and a name has no such
//!   marks, so a short label that ends in `…`, such as a menu's `Install
//!   as a system font…`, passes. The top row is left out: the only text
//!   there that may end in `…` is the draft's name, which rule 18 shortens.
//! - `top-row`, rule 18: the top row shows `●` with no count of the
//!   changes not saved after it.
//!
//! A text baseline cannot show everything the rules say. Rule 16 covers a
//! description as well as a hint or a message, but a short description
//! that ends in `…` reads as a name in a list. Rule 18 says the top row
//! shows each count, but a count the row left out leaves no mark, so the
//! check sees only the count of changes that `●` stands for.
//!
//! Each break that a later card settles has a row in `layout-exempt.tsv`
//! beside this crate's manifest, which names the baseline, the break and
//! why it waits. The check fails on a break with no row, and on a row that
//! names no break, so the list only shrinks.
//!
//! References:
//! - docs/design-notes/vtium-config/ui-spec/every-screen.md, rules 15 to
//!   18: the layout of every screen.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use unicode_width::UnicodeWidthChar;

use crate::screens::{self, TextScreen};
use crate::stores::{Kind, STORES};

/// The list of the breaks that wait for a later card, beside the crate's
/// manifest.
pub const EXEMPT: &str = "tools/picture-sheet/layout-exempt.tsv";

/// A kind of break of the layout rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    /// Rules 15 and 17: a word touches the outside of a box.
    BesideBox,
    /// Rule 16: a sentence ends in `…`.
    Ellipsis,
    /// Rule 18: the top row's `●` has no count after it.
    TopRow,
}

impl Rule {
    /// The rule's name in `layout-exempt.tsv` and in a report.
    pub const fn name(self) -> &'static str {
        match self {
            Rule::BesideBox => "beside-box",
            Rule::Ellipsis => "ellipsis",
            Rule::TopRow => "top-row",
        }
    }

    fn parse(name: &str) -> Option<Rule> {
        [Rule::BesideBox, Rule::Ellipsis, Rule::TopRow]
            .into_iter()
            .find(|r| r.name() == name)
    }
}

/// One break of a screen: its rule, the row, counted from 0, and the
/// row's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Break {
    pub rule: Rule,
    pub row: usize,
    pub text: String,
}

const TOP_LEFT: &[char] = &['┌', '┏', '╔', '╭'];
const TOP_RIGHT: &[char] = &['┐', '┓', '╗', '╮'];
const BOTTOM_LEFT: &[char] = &['└', '┗', '╚', '╰'];
const BOTTOM_RIGHT: &[char] = &['┘', '┛', '╝', '╯'];
const LEFT_SIDE: &[char] = &['│', '┃', '║', '┆', '┊', '├', '┠', '╟', '┝'];
const RIGHT_SIDE: &[char] = &['│', '┃', '║', '┆', '┊', '┤', '┨', '╢', '┥'];
/// The rules between the columns of a row, which end a text as two blanks
/// do.
const COLUMN_RULES: &[char] = &['│', '┃', '║', '┆', '┊', '┌', '┐', '└', '┘', '├', '┤'];

/// Whether `c` is part of a word: a letter, a digit, or a mark that sits
/// against a word.
fn in_word(c: char) -> bool {
    c.is_alphanumeric() || "'’….,:;!?_()[]{}".contains(c)
}

/// The cells of `row`, one character each; a wide character's second cell
/// holds `\0`.
fn cells(row: &str) -> Vec<char> {
    let mut out = Vec::new();
    for c in row.chars() {
        out.push(c);
        if c.width() == Some(2) {
            out.push('\0');
        }
    }
    out
}

/// Every break of the layout rules on `screen`.
pub fn breaks(screen: &TextScreen) -> Vec<Break> {
    let mut out = beside_box(&screen.rows);
    out.extend(ellipsis(&screen.rows));
    out.extend(top_row(&screen.rows));
    out.sort_by_key(|b| (b.rule, b.row));
    out
}

/// Each row where a word touches the outside of a closed box: one whose
/// top corners, sides and bottom corners all stand.
fn beside_box(rows: &[String]) -> Vec<Break> {
    let grid: Vec<Vec<char>> = rows.iter().map(|r| cells(r)).collect();
    let at = |y: usize, x: usize| grid.get(y).and_then(|r| r.get(x)).copied().unwrap_or(' ');
    let mut hit = BTreeSet::new();
    for (top, row) in grid.iter().enumerate() {
        for (left, c) in row.iter().enumerate() {
            if !TOP_LEFT.contains(c) {
                continue;
            }
            let Some(right) = row
                .iter()
                .enumerate()
                .skip(left + 1)
                .take_while(|(_, c)| !TOP_LEFT.contains(c))
                .find(|(_, c)| TOP_RIGHT.contains(c))
                .map(|(x, _)| x)
            else {
                continue;
            };
            let mut bottom = None;
            for y in top + 1..grid.len() {
                let (l, r) = (at(y, left), at(y, right));
                if BOTTOM_LEFT.contains(&l) && BOTTOM_RIGHT.contains(&r) {
                    bottom = Some(y);
                    break;
                }
                if !(LEFT_SIDE.contains(&l) && RIGHT_SIDE.contains(&r)) {
                    break;
                }
            }
            let Some(bottom) = bottom else { continue };
            for y in top..=bottom {
                let outside_left = left > 0 && in_word(at(y, left - 1));
                if outside_left || in_word(at(y, right + 1)) {
                    hit.insert(y);
                }
            }
        }
    }
    hit.into_iter()
        .map(|row| Break {
            rule: Rule::BesideBox,
            row,
            text: rows.get(row).cloned().unwrap_or_default(),
        })
        .collect()
}

/// Each row under the top row where a sentence ends in `…`: the text
/// before it, back to two blanks or a column's rule, holds a key in
/// brackets, `. ` or `? `, or six words or more.
fn ellipsis(rows: &[String]) -> Vec<Break> {
    let mut out = Vec::new();
    for (row, line) in rows.iter().enumerate().skip(1) {
        let chars: Vec<char> = line.chars().collect();
        let ends = chars.iter().enumerate().filter(|(i, c)| {
            **c == '…'
                && chars
                    .get(i + 1)
                    .is_none_or(|n| *n == ' ' || COLUMN_RULES.contains(n))
        });
        let mut found = false;
        for (i, _) in ends {
            let mut from = i;
            while from > 0 {
                let c = chars.get(from - 1).copied().unwrap_or(' ');
                let two_blanks = c == ' ' && from >= 2 && chars.get(from - 2).copied() == Some(' ');
                if COLUMN_RULES.contains(&c) || two_blanks {
                    break;
                }
                from -= 1;
            }
            let text: String = chars.get(from..=i).unwrap_or(&[]).iter().collect();
            let text = text.trim();
            let words = text
                .split_whitespace()
                .filter(|w| w.chars().any(char::is_alphanumeric))
                .count();
            let marked = text.contains('[') || text.contains(". ") || text.contains("? ");
            if words >= 4 && (marked || words >= 6) {
                found = true;
            }
        }
        if found {
            out.push(Break {
                rule: Rule::Ellipsis,
                row,
                text: line.clone(),
            });
        }
    }
    out
}

/// The top row, where its `●` has no count of the changes not saved after
/// it, such as `● · 1 problem`.
fn top_row(rows: &[String]) -> Vec<Break> {
    let Some(first) = rows.first() else {
        return Vec::new();
    };
    let counted = first.match_indices('●').all(|(at, dot)| {
        let after = first.get(at + dot.len()..).unwrap_or("");
        let digits = after
            .strip_prefix(' ')
            .map_or(0, |a| a.chars().take_while(char::is_ascii_digit).count());
        digits > 0
    });
    if counted {
        Vec::new()
    } else {
        vec![Break {
            rule: Rule::TopRow,
            row: 0,
            text: first.clone(),
        }]
    }
}

/// The path, under `root`, of every text baseline of vtium-config's
/// screens that a store of [`STORES`] holds, sorted.
pub fn baselines(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut folders = vec![root.join("crates")];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n != "target") {
                    folders.push(path);
                }
                continue;
            }
            let Some(rel) = path
                .strip_prefix(root)
                .ok()
                .and_then(|p| p.to_str())
                .map(|p| p.replace('\\', "/"))
            else {
                continue;
            };
            if STORES
                .iter()
                .any(|s| s.kind == Kind::Screen && s.holds(&rel))
            {
                out.push(rel);
            }
        }
    }
    out.sort();
    out
}

/// One row of `layout-exempt.tsv`: a baseline and a rule it breaks.
type Exempt = (String, Rule);

/// The rows of `layout-exempt.tsv`'s text `text`: `PATH<TAB>RULE<TAB>WHY`,
/// after `#` comments and blank lines.
pub fn exempt_rows(text: &str) -> Result<BTreeSet<Exempt>, String> {
    let mut out = BTreeSet::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split('\t');
        let (Some(path), Some(rule), Some(why)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(format!(
                "{EXEMPT}:{}: a row is PATH, RULE and WHY, tab-separated",
                n + 1
            ));
        };
        let Some(rule) = Rule::parse(rule) else {
            return Err(format!(
                "{EXEMPT}:{}: {rule} is not beside-box, ellipsis or top-row",
                n + 1
            ));
        };
        if why.trim().is_empty() {
            return Err(format!(
                "{EXEMPT}:{}: the row says nothing of why it waits",
                n + 1
            ));
        }
        out.insert((path.to_string(), rule));
    }
    Ok(out)
}

/// Checks every text baseline under `root` against the layout rules and
/// `layout-exempt.tsv`, and returns one line for each failure: a break
/// with no row, then a row that names no break.
pub fn check(root: &Path) -> Result<Vec<String>, String> {
    let exempt_text =
        fs::read_to_string(root.join(EXEMPT)).map_err(|e| format!("cannot read {EXEMPT}: {e}"))?;
    let exempt = exempt_rows(&exempt_text)?;
    let mut seen: BTreeSet<Exempt> = BTreeSet::new();
    let mut out = Vec::new();
    for path in baselines(root) {
        let text =
            fs::read_to_string(root.join(&path)).map_err(|e| format!("cannot read {path}: {e}"))?;
        for screen in screens::parse(&path, &text) {
            for b in breaks(&screen) {
                let key = (path.clone(), b.rule);
                if exempt.contains(&key) {
                    seen.insert(key);
                    continue;
                }
                let at = if screen.caption.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", screen.caption)
                };
                out.push(format!(
                    "{path}{at}, row {}: {}: {}",
                    b.row + 1,
                    b.rule.name(),
                    b.text.trim_end()
                ));
            }
        }
    }
    for (path, rule) in exempt.difference(&seen) {
        out.push(format!(
            "{EXEMPT}: {path} no longer breaks {}, so its row goes",
            rule.name()
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(rows: &[&str]) -> TextScreen {
        TextScreen {
            caption: String::new(),
            rows: rows.iter().map(|r| (*r).to_string()).collect(),
            attributes: Vec::new(),
            cols: 40,
            lines: rows.len(),
        }
    }

    fn rules(rows: &[&str]) -> Vec<(Rule, usize)> {
        breaks(&screen(rows))
            .into_iter()
            .map(|b| (b.rule, b.row))
            .collect()
    }

    #[test]
    fn a_word_cut_beside_a_box_breaks_and_a_whole_one_does_not() {
        let cut = [
            " Login   ┌─────┐ult: /bin/login",
            " Press [e│ ● 1 │",
            "         └─────┘",
        ];
        assert_eq!(rules(&cut), [(Rule::BesideBox, 0), (Rule::BesideBox, 1)]);
        let whole = [
            " Login   ┌─────┐ /bin/login",
            " Press   │ ● 1 │",
            "         └─────┘",
        ];
        assert_eq!(rules(&whole), []);
    }

    #[test]
    fn a_word_inside_a_box_or_beside_an_open_rule_passes() {
        let rows = ["┌──────┐ name│value", "│inside│ ◄┄┄┄roaming", "└──────┘"];
        assert_eq!(rules(&rows), []);
    }

    /// The top row of a screen, which the ellipsis check leaves out.
    const TOP: &str = " File ▾ │ Fonts Effects Looks Flow Settings Help works… ● 1 not saved";

    #[test]
    fn a_sentence_that_ends_in_an_ellipsis_breaks_and_a_name_does_not() {
        assert_eq!(
            rules(&[
                TOP,
                "   Press [Space] in PARTS to add a part or remove the selected… "
            ]),
            [(Rule::Ellipsis, 1)]
        );
        assert_eq!(
            rules(&[
                TOP,
                "│ No font set with this name is installed or added t… "
            ]),
            [(Rule::Ellipsis, 1)]
        );
        assert_eq!(rules(&[TOP, "   broken · removed at t… │ Keyboard …"]), []);
        assert_eq!(rules(&[TOP, "│ Install as a system font…  │"]), []);
    }

    #[test]
    fn a_top_row_whose_dot_has_no_count_breaks() {
        assert_eq!(
            rules(&[" File ▾ │ Fonts        ● · 1 problem"]),
            [(Rule::TopRow, 0)]
        );
        assert_eq!(rules(&[" File ▾ │ Fonts  ● 1 not saved · 1 problem"]), []);
        assert_eq!(
            rules(&[" File ▾ │ Fonts       1 not saved · 1 problem"]),
            []
        );
    }

    #[test]
    fn the_exempt_list_names_a_rule_and_a_reason() {
        let rows = exempt_rows("# comment\n\na.txt\tellipsis\tlater card\n").unwrap();
        assert!(rows.contains(&("a.txt".to_string(), Rule::Ellipsis)));
        assert!(exempt_rows("a.txt\tellipsis\t\n").is_err());
        assert!(exempt_rows("a.txt\tcut\twhy\n").is_err());
    }
}
