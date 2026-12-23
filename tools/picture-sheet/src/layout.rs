//! The layout check of a bulk rewording. When the maintainer rewords many
//! texts in one CSV file (`make strings-export`, `make strings-import`),
//! the CSV is the review of the words, and this check reads the layout: it
//! compares a text baseline's screens at two commits, and says whether
//! every change is one of the imported texts and whether the screen's
//! layout held.
//!
//! A change is words-only when every word that differs between the two
//! screens lies inside an imported text: on the new screen inside a
//! replacement, on the old screen inside the text it replaced. A text may
//! wrap onto the next line of its column, and it may end in `…` where the
//! screen cuts it. A text's placeholders, such as `{n}`, match any word.
//!
//! The layout flags, each of which sends the screen to the maintainer:
//!
//! - `wider`: a line is now wider than the screen.
//! - `border`: a border character, such as `│`, `┐` or `╮`, moved or was
//!   lost, or a rule line changed, so a text no longer fits its box.
//! - `ellipsis`: a line now holds a `…` where the old line was whole.
//! - `cut`: a replacement shows only in part, cut at the edge of its
//!   column with no `…`.
//! - `block`: a block, the run of lines between blank lines and lines of
//!   borders alone, holds a different number of lines.
//! - `line-gone`: a line is gone, with no line in its place.
//! - `footer` and `key-hints`: the last rule line or the last row of key
//!   hints, such as `[Esc] Back`, is on another row.
//! - `screens`: the file holds a different number of screens.
//! - `attributes`: the bold, underline or reverse cells of a line changed
//!   where the line's text did not.
//!
//! References:
//! - ADR-1521 D5, a bulk rewording carries its own verdict: the maintainer's
//!   CSV is the review of the words, this check reads the layout, and the
//!   maintainer sees what it flags and a sample of the rest.
//! - ADR-1206 D10: each screen readable at 100×30 and 80×25.

use std::collections::BTreeMap;
use std::fmt;

use unicode_width::UnicodeWidthChar;

use crate::screens::{self, TextScreen};

/// The texts that a rewording replaced: each imported row's old text and
/// its replacement.
#[derive(Debug, Default, Clone)]
pub struct Texts {
    /// The old texts, as the CSV's `text` column holds them.
    pub old: Vec<String>,
    /// The new texts, as its `replacement` column holds them.
    pub new: Vec<String>,
}

impl Texts {
    /// The rows of the CSV `file`, as `make strings-export` writes it and
    /// the maintainer edits it, whose replacement holds a text other than
    /// the old one.
    pub fn from_csv(file: &str) -> Result<Texts, String> {
        let records = vtium_strings::csv::parse(file)?;
        let Some((header, rows)) = records.split_first() else {
            return Err("the CSV file is empty".to_owned());
        };
        let column = |name: &str| {
            header
                .fields
                .iter()
                .position(|f| f.trim() == name)
                .ok_or_else(|| format!("the CSV file has no {name} column"))
        };
        let (text, replacement) = (column("text")?, column("replacement")?);
        let mut texts = Texts::default();
        for row in rows {
            let field = |i: usize| row.fields.get(i).map_or("", String::as_str);
            let (old, new) = (field(text), field(replacement));
            if !new.trim().is_empty() && new != old {
                texts.old.push(old.to_owned());
                texts.new.push(new.to_owned());
            }
        }
        Ok(texts)
    }
}

/// One layout flag, with the line of the screen it names, counted from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Flag {
    /// The new line's width in cells, and the screen's.
    Wider {
        line: usize,
        width: usize,
        cols: usize,
    },
    Border {
        line: usize,
    },
    Ellipsis {
        line: usize,
    },
    Cut {
        line: usize,
    },
    /// The block that starts at `line` on the old screen held `old` lines
    /// and now holds `new`.
    Block {
        line: usize,
        old: usize,
        new: usize,
    },
    /// The first old line that is gone.
    LineGone {
        line: usize,
    },
    /// The rule line's row before and after, if the screen has one.
    Footer {
        old: Option<usize>,
        new: Option<usize>,
    },
    KeyHints {
        old: Option<usize>,
        new: Option<usize>,
    },
    Screens {
        old: usize,
        new: usize,
    },
    Attributes {
        line: usize,
    },
}

impl Flag {
    /// The flag's name, as the report gives it.
    pub fn name(&self) -> &'static str {
        match self {
            Flag::Wider { .. } => "wider",
            Flag::Border { .. } => "border",
            Flag::Ellipsis { .. } => "ellipsis",
            Flag::Cut { .. } => "cut",
            Flag::Block { .. } => "block",
            Flag::LineGone { .. } => "line-gone",
            Flag::Footer { .. } => "footer",
            Flag::KeyHints { .. } => "key-hints",
            Flag::Screens { .. } => "screens",
            Flag::Attributes { .. } => "attributes",
        }
    }
}

impl fmt::Display for Flag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let row = |r: &Option<usize>| r.map_or_else(|| "none".to_owned(), |r| format!("row {r}"));
        let name = self.name();
        match self {
            Flag::Wider { line, width, cols } => write!(
                f,
                "{name}: line {line} takes {width} cells, and the screen has {cols}"
            ),
            Flag::Border { line } => {
                write!(f, "{name}: a border on line {line} moved or was lost")
            }
            Flag::Ellipsis { line } => write!(f, "{name}: line {line} now ends in …"),
            Flag::Cut { line } => write!(
                f,
                "{name}: line {line} shows a new text only in part, with no …"
            ),
            Flag::Block { line, old, new } => write!(
                f,
                "{name}: the block at line {line} held {old} lines and now holds {new}"
            ),
            Flag::LineGone { line } => {
                write!(f, "{name}: old line {line} has no line in its place")
            }
            Flag::Footer { old, new } => write!(
                f,
                "{name}: the rule line above the footer moved from {} to {}",
                row(old),
                row(new)
            ),
            Flag::KeyHints { old, new } => write!(
                f,
                "{name}: the row of key hints moved from {} to {}",
                row(old),
                row(new)
            ),
            Flag::Screens { old, new } => {
                write!(f, "{name}: the file held {old} screens and now holds {new}")
            }
            Flag::Attributes { line } => write!(
                f,
                "{name}: line {line}'s bold, underline or reverse cells changed where its text did not"
            ),
        }
    }
}

/// What the check found in one screen, or one file of screens.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Check {
    /// Each flag, after the caption of the screen it fired on.
    pub flags: Vec<(String, Flag)>,
    /// Each changed word that no imported text explains, after its
    /// screen's caption, with `-` for an old word and `+` for a new one.
    pub unexplained: Vec<(String, String)>,
    /// The changed lines with a few lines of context, as a diff: each line
    /// starts with `  `, `- ` or `+ `, and a screen's caption with `@@ `.
    pub excerpt: Vec<String>,
}

impl Check {
    /// Whether the change is words-only: every change lies inside an
    /// imported text, and no layout flag fired.
    pub fn words_only(&self) -> bool {
        self.flags.is_empty() && self.unexplained.is_empty()
    }

    /// Whether anything changed at all.
    pub fn changed(&self) -> bool {
        !self.excerpt.is_empty() || !self.flags.is_empty()
    }

    fn extend(&mut self, other: Check) {
        self.flags.extend(other.flags);
        self.unexplained.extend(other.unexplained);
        self.excerpt.extend(other.excerpt);
    }
}

/// The lines of context the excerpt keeps on each side of a change.
const CONTEXT: usize = 2;

/// The most lines one change shows in the excerpt.
const EXCERPT_MAX: usize = 40;

/// Checks a text baseline of vtium-config's TUI, whose path is `path`,
/// from its text at the two commits: each screen of the file against the
/// screen in the same place.
pub fn check_screens(path: &str, old: &str, new: &str, texts: &Texts) -> Check {
    let old_screens = screens::parse(path, old);
    let new_screens = screens::parse(path, new);
    let mut check = Check::default();
    if old_screens.len() != new_screens.len() {
        check.flags.push((
            String::new(),
            Flag::Screens {
                old: old_screens.len(),
                new: new_screens.len(),
            },
        ));
    }
    let file = path.rsplit('/').next().unwrap_or(path);
    for (a, b) in old_screens.iter().zip(&new_screens) {
        let cols = screens::size_in(&b.caption)
            .or_else(|| screens::size_in(file))
            .map(|(c, _)| c);
        check.extend(check_screen(a, b, cols, texts));
    }
    check
}

/// Checks a text that is one screen, such as tier 1's state baseline or a
/// block of the design notes book, whose width is not given.
pub fn check_text(caption: &str, old: &str, new: &str, texts: &Texts) -> Check {
    let screen = |text: &str| TextScreen {
        caption: caption.to_owned(),
        rows: text.lines().map(str::to_owned).collect(),
        attributes: Vec::new(),
        cols: 0,
        lines: 0,
    };
    check_screen(&screen(old), &screen(new), None, texts)
}

/// Checks one screen against the screen it was. `cols` is the screen's
/// width when its caption or file name gives one; otherwise a screen whose
/// every line has the same width, as a grid's rows do, is that wide.
pub fn check_screen(
    old: &TextScreen,
    new: &TextScreen,
    cols: Option<usize>,
    texts: &Texts,
) -> Check {
    let caption = new.caption.clone();
    let mut check = Check::default();
    let mut flag = |f: Flag| {
        if !check.flags.iter().any(|(_, g)| *g == f) {
            check.flags.push((caption.clone(), f));
        }
    };
    let cols = cols.or_else(|| grid_width(&old.rows));
    let hunks = line_hunks(&old.rows, &new.rows);
    // the whole screen's words, so a text that starts on a line that did
    // not change still explains the lines of it that did
    let old_side = Side::new(&old.rows);
    let new_side = Side::new(&new.rows);
    let (old_cover, _) = old_side.cover(&texts.old);
    let (new_cover, new_cuts) = new_side.cover(&texts.new);
    let mut unexplained = Vec::new();
    for hunk in &hunks {
        let old_lines = &old.rows[hunk.old.clone()];
        let new_lines = &new.rows[hunk.new.clone()];
        for (i, line) in new_lines.iter().enumerate() {
            let at = hunk.new.start + i + 1;
            if let Some(cols) = cols {
                let width = screens::width(line.trim_end());
                if width > cols {
                    flag(Flag::Wider {
                        line: at,
                        width,
                        cols,
                    });
                }
            }
            let before = old_lines.get(i).map_or("", String::as_str);
            let paired = i < old_lines.len();
            let rule_moved = before != line && (is_rule(before) || is_rule(line));
            if paired && (borders(before) != borders(line) || rule_moved) {
                flag(Flag::Border { line: at });
            }
            if line.matches('…').count() > before.matches('…').count() {
                flag(Flag::Ellipsis { line: at });
            }
        }
        if old_lines.len() > new_lines.len() {
            flag(Flag::LineGone {
                line: hunk.old.start + new_lines.len() + 1,
            });
        }
        // the words that changed in this run of lines
        let old_words = old_side.words_in(&hunk.old);
        let new_words = new_side.words_in(&hunk.new);
        let (old_changed, new_changed) =
            changed_words(&old_side, &old_words, &new_side, &new_words);
        for w in old_changed {
            if !old_side.covered(&old_cover, w) {
                unexplained.push(format!("-{}", old_side.word(w)));
            }
        }
        for w in new_changed {
            if new_side.covered(&new_cover, w) {
                continue;
            }
            match new_cuts.iter().find(|cut| cut.contains(&w.start)) {
                Some(cut) => flag(Flag::Cut {
                    line: new_side.line_of[cut.start] + 1,
                }),
                None => unexplained.push(format!("+{}", new_side.word(w))),
            }
        }
    }
    let (old_blocks, new_blocks) = (blocks(&old.rows), blocks(&new.rows));
    if let Some(i) = (0..old_blocks.len().max(new_blocks.len()))
        .find(|&i| old_blocks.get(i).map(|b| b.1) != new_blocks.get(i).map(|b| b.1))
    {
        let start = old_blocks
            .get(i)
            .or_else(|| new_blocks.get(i))
            .map_or(0, |b| b.0);
        flag(Flag::Block {
            line: start + 1,
            old: old_blocks.get(i).map_or(0, |b| b.1),
            new: new_blocks.get(i).map_or(0, |b| b.1),
        });
    }
    let footer = |rows: &[String]| rows.iter().rposition(|r| is_rule(r)).map(|r| r + 1);
    let (a, b) = (footer(&old.rows), footer(&new.rows));
    if a != b {
        flag(Flag::Footer { old: a, new: b });
    }
    let keys = |rows: &[String]| rows.iter().rposition(|r| key_hints(r) >= 2).map(|r| r + 1);
    let (a, b) = (keys(&old.rows), keys(&new.rows));
    if a != b {
        flag(Flag::KeyHints { old: a, new: b });
    }
    let rows = old.attributes.len().max(new.attributes.len());
    if let Some(r) = (0..rows).find(|&r| {
        old.attributes.get(r) != new.attributes.get(r) && old.rows.get(r) == new.rows.get(r)
    }) {
        flag(Flag::Attributes { line: r + 1 });
    }
    unexplained.dedup();
    check.unexplained = unexplained
        .into_iter()
        .map(|w| (new.caption.clone(), w))
        .collect();
    check.excerpt = excerpt(&new.caption, &old.rows, &new.rows, &hunks);
    check
}

/// The width of a grid's rows, when every row of `rows` has the same
/// width and there are at least two.
fn grid_width(rows: &[String]) -> Option<usize> {
    let mut widths = rows.iter().map(|r| screens::width(r));
    let first = widths.next()?;
    (rows.len() >= 2 && first > 0 && widths.all(|w| w == first)).then_some(first)
}

/// Whether `c` draws a box: the block of box-drawing characters, U+2500 to
/// U+257F.
fn is_box(c: char) -> bool {
    ('\u{2500}'..='\u{257f}').contains(&c)
}

/// Whether `c` is a box's horizontal line, which a title on a border may
/// lengthen or shorten.
fn is_horizontal(c: char) -> bool {
    matches!(
        c,
        '─' | '━'
            | '┄'
            | '┅'
            | '┈'
            | '┉'
            | '╌'
            | '╍'
            | '═'
            | '╴'
            | '╶'
            | '╸'
            | '╺'
            | '╼'
            | '╾'
    )
}

/// Each corner, side and joint of a box on `line`, by the cell it stands
/// in.
fn borders(line: &str) -> Vec<(usize, char)> {
    let mut cell = 0;
    let mut out = Vec::new();
    for c in line.chars() {
        if is_box(c) && !is_horizontal(c) {
            out.push((cell, c));
        }
        cell += c.width().unwrap_or(0);
    }
    out
}

/// Whether `line` is a rule: three or more horizontal lines, and nothing
/// else but blanks.
fn is_rule(line: &str) -> bool {
    line.chars().filter(|&c| is_horizontal(c)).count() >= 3
        && line.chars().all(|c| c == ' ' || is_horizontal(c))
}

/// Whether `line` separates blocks: it holds nothing but blanks and box
/// characters.
fn is_separator(line: &str) -> bool {
    line.chars().all(|c| c.is_whitespace() || is_box(c))
}

/// How many key hints, such as `[Esc]` or `[Ctrl+S]`, `line` holds.
fn key_hints(line: &str) -> usize {
    line.split('[')
        .skip(1)
        .filter(|rest| {
            rest.split_once(']')
                .is_some_and(|(key, _)| !key.is_empty() && !key.contains(' '))
        })
        .count()
}

/// Each block of `rows`, its first row and its count of rows: a block is a
/// run of rows between separators.
fn blocks(rows: &[String]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut open = false;
    for (i, row) in rows.iter().enumerate() {
        if is_separator(row) {
            open = false;
        } else if open {
            if let Some(last) = out.last_mut() {
                last.1 += 1;
            }
        } else {
            out.push((i, 1));
            open = true;
        }
    }
    out
}

/// A run of changed lines: the old lines it replaces and the new lines in
/// their place.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Hunk {
    old: std::ops::Range<usize>,
    new: std::ops::Range<usize>,
}

/// The runs of lines that differ between `old` and `new`, from the longest
/// common run of lines.
fn line_hunks(old: &[String], new: &[String]) -> Vec<Hunk> {
    let pairs = common(old, new);
    let mut hunks = Vec::new();
    let (mut i, mut j) = (0, 0);
    for (a, b) in pairs
        .into_iter()
        .chain(std::iter::once((old.len(), new.len())))
    {
        if a > i || b > j {
            hunks.push(Hunk {
                old: i..a,
                new: j..b,
            });
        }
        i = a + 1;
        j = b + 1;
    }
    hunks
}

/// The most cells a table of the longest common subsequence may hold;
/// past it the middle counts as changed whole.
const LCS_MAX: usize = 4_000_000;

/// The pairs of indices of a longest common subsequence of `a` and `b`,
/// after their common start and end are taken off.
fn common<T: PartialEq>(a: &[T], b: &[T]) -> Vec<(usize, usize)> {
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (am, bm) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let mut pairs: Vec<(usize, usize)> = (0..head).map(|i| (i, i)).collect();
    let (n, m) = (am.len(), bm.len());
    if n > 0 && m > 0 && (n + 1) * (m + 1) <= LCS_MAX {
        let mut table = vec![0u32; (n + 1) * (m + 1)];
        let at = |i: usize, j: usize| i * (m + 1) + j;
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                table[at(i, j)] = if am[i] == bm[j] {
                    table[at(i + 1, j + 1)] + 1
                } else {
                    table[at(i + 1, j)].max(table[at(i, j + 1)])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n && j < m {
            if am[i] == bm[j] {
                pairs.push((head + i, head + j));
                i += 1;
                j += 1;
            } else if table[at(i + 1, j)] >= table[at(i, j + 1)] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    let (a_tail, b_tail) = (a.len() - tail, b.len() - tail);
    pairs.extend((0..tail).map(|k| (a_tail + k, b_tail + k)));
    pairs
}

/// A screen's words in reading order: each column's lines joined, so a
/// text that wraps onto the next line of its column reads on.
///
/// A line splits into segments at box characters and at runs of two or
/// more blanks. A segment continues the column of the segment on the line
/// above whose cells it overlaps most; otherwise it starts a column. The
/// columns are joined with a line break, which no text holds, and the
/// segments of one column with a blank.
struct Side {
    chars: Vec<char>,
    /// The screen line each character came from.
    line_of: Vec<usize>,
    /// Whether a character is the last of its segment.
    seg_end: Vec<bool>,
    /// Each word's range of characters.
    words: Vec<std::ops::Range<usize>>,
    /// The characters where a word starts, by the character.
    starts: BTreeMap<char, Vec<usize>>,
    /// Every character's place, by the character.
    places: BTreeMap<char, Vec<usize>>,
}

/// A segment of a line: its line, its first and last cell, and its text.
struct Segment {
    line: usize,
    from: usize,
    to: usize,
    text: String,
}

impl Side {
    fn new(rows: &[String]) -> Side {
        let mut columns: Vec<Vec<Segment>> = Vec::new();
        // the columns that a segment on the line above ended, by column
        let mut above: Vec<usize> = Vec::new();
        for (line, row) in rows.iter().enumerate() {
            let mut here = Vec::new();
            let mut taken = Vec::new();
            for seg in segments(line, row) {
                let best = above
                    .iter()
                    .filter(|&&c| !taken.contains(&c))
                    .filter_map(|&c| {
                        let last = columns[c].last()?;
                        let overlap =
                            seg.to.min(last.to) as isize - seg.from.max(last.from) as isize;
                        (overlap > 0).then_some((overlap, c))
                    })
                    .max();
                let c = match best {
                    Some((_, c)) => c,
                    None => {
                        columns.push(Vec::new());
                        columns.len() - 1
                    }
                };
                taken.push(c);
                columns[c].push(seg);
                here.push(c);
            }
            above = here;
        }
        let mut side = Side {
            chars: Vec::new(),
            line_of: Vec::new(),
            seg_end: Vec::new(),
            words: Vec::new(),
            starts: BTreeMap::new(),
            places: BTreeMap::new(),
        };
        for (n, column) in columns.iter().enumerate() {
            if n > 0 {
                side.push('\n', usize::MAX);
            }
            for (k, seg) in column.iter().enumerate() {
                if k > 0 {
                    side.push(' ', usize::MAX);
                }
                for c in seg.text.chars() {
                    side.push(c, seg.line);
                }
                if let Some(last) = side.seg_end.last_mut() {
                    *last = true;
                }
            }
        }
        let mut start = None;
        for (i, &c) in side.chars.iter().enumerate() {
            side.places.entry(c).or_default().push(i);
            match (c == ' ' || c == '\n', start) {
                (true, Some(s)) => {
                    side.words.push(s..i);
                    start = None;
                }
                (false, None) => {
                    start = Some(i);
                    side.starts.entry(c).or_default().push(i);
                }
                _ => {}
            }
        }
        if let Some(s) = start {
            side.words.push(s..side.chars.len());
        }
        side
    }

    fn push(&mut self, c: char, line: usize) {
        self.chars.push(c);
        self.line_of.push(line);
        self.seg_end.push(false);
    }

    /// The words that stand on the lines `lines`, in reading order.
    fn words_in(&self, lines: &std::ops::Range<usize>) -> Vec<std::ops::Range<usize>> {
        self.words
            .iter()
            .filter(|w| lines.contains(&self.line_of[w.start]))
            .cloned()
            .collect()
    }

    fn word(&self, w: &std::ops::Range<usize>) -> String {
        self.chars[w.clone()].iter().collect()
    }

    /// Whether every character of the word `w` lies inside a text.
    fn covered(&self, cover: &[bool], w: &std::ops::Range<usize>) -> bool {
        cover[w.clone()].iter().all(|&c| c)
    }

    /// Where `texts` stand on this side: each character that a text covers
    /// whole, or up to a `…` that cuts it; and each place where a text
    /// starts and is cut at the edge of its column with no `…`. A
    /// placeholder's value is covered where the pieces of its text on
    /// either side of it stand close together in one column, so a value
    /// that a new text moves is part of the text.
    fn cover(&self, texts: &[String]) -> (Vec<bool>, Vec<std::ops::Range<usize>>) {
        let mut cover = vec![false; self.chars.len()];
        let mut cuts = Vec::new();
        for text in texts {
            let pieces = fragments(text);
            let found: Vec<Vec<Found>> = pieces.iter().map(|f| self.find(f)).collect();
            for (n, piece) in found.iter().enumerate() {
                for hit in piece {
                    match hit {
                        Found::Whole(r) | Found::Ellipsis(r) => cover[r.clone()].fill(true),
                        Found::Cut(r) => cuts.push(r.clone()),
                    }
                }
                if !pieces[n].placeholder_after {
                    continue;
                }
                let Some(next) = found.get(n + 1) else {
                    continue;
                };
                for a in piece.iter().filter_map(Found::whole) {
                    let b = next.iter().filter_map(Found::whole_or_cut).find(|b| {
                        b.start >= a.end
                            && b.start - a.end <= VALUE_MAX
                            && !self.chars[a.end..b.start].contains(&'\n')
                    });
                    if let Some(b) = b {
                        cover[a.end..b.start].fill(true);
                    }
                }
            }
        }
        (cover, cuts)
    }

    /// Each place where `fragment` stands.
    fn find(&self, fragment: &Fragment) -> Vec<Found> {
        let f: Vec<char> = fragment.text.chars().collect();
        let Some(&first) = f.first() else {
            return Vec::new();
        };
        let from = if fragment.open_start {
            self.places.get(&first)
        } else {
            self.starts.get(&first)
        };
        let len = self.chars.len();
        let boundary = |i: usize| i >= len || self.chars[i] == ' ' || self.chars[i] == '\n';
        let mut found = Vec::new();
        for &i in from.into_iter().flatten() {
            let k = f
                .iter()
                .zip(&self.chars[i..])
                .take_while(|(a, b)| a == b)
                .count();
            if k == f.len() {
                if fragment.open_end || boundary(i + k) {
                    found.push(Found::Whole(i..i + k));
                }
            } else if k >= 2 && self.chars.get(i + k) == Some(&'…') {
                found.push(Found::Ellipsis(i..i + k + 1));
            } else if k > 0 {
                // the text stops where its column's segment ends, whole
                // words or in the middle of one
                let end = if self.chars[i + k - 1] == ' ' {
                    k - 1
                } else {
                    k
                };
                if end > 0 && self.seg_end[i + end - 1] && f[..end].contains(&' ') {
                    found.push(Found::Cut(i..i + end));
                }
            }
        }
        found
    }
}

/// The most characters a placeholder's value may take between the pieces
/// of its text.
const VALUE_MAX: usize = 60;

/// Where a piece of a text stands: whole, cut by a `…` (the range holds
/// the `…`), or cut at the edge of its column.
enum Found {
    Whole(std::ops::Range<usize>),
    Ellipsis(std::ops::Range<usize>),
    Cut(std::ops::Range<usize>),
}

impl Found {
    fn whole(&self) -> Option<&std::ops::Range<usize>> {
        match self {
            Found::Whole(r) => Some(r),
            _ => None,
        }
    }

    /// The range of a piece that the text's next piece may follow: whole,
    /// or cut in any way, since a value can stand before a cut.
    fn whole_or_cut(&self) -> Option<&std::ops::Range<usize>> {
        match self {
            Found::Whole(r) | Found::Ellipsis(r) | Found::Cut(r) => Some(r),
        }
    }
}

/// The segments of `row`, the screen's line `line`.
fn segments(line: usize, row: &str) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut from = 0;
    let mut blanks = 0;
    let mut cell = 0;
    let close = |cur: &mut String, end: usize, out: &mut Vec<Segment>, from: usize| {
        let text = cur.trim_end().to_owned();
        if !text.is_empty() {
            out.push(Segment {
                line,
                from,
                to: end,
                text,
            });
        }
        cur.clear();
    };
    for c in row.chars() {
        let w = c.width().unwrap_or(0);
        let gap = is_box(c) || c.is_whitespace();
        if gap {
            blanks += 1;
            if is_box(c) || blanks >= 2 {
                close(&mut cur, cell, &mut out, from);
            } else if !cur.is_empty() {
                cur.push(' ');
            }
        } else {
            if cur.is_empty() {
                from = cell;
            }
            blanks = 0;
            cur.push(c);
        }
        cell += w.max(usize::from(gap));
    }
    close(&mut cur, cell, &mut out, from);
    out
}

/// A piece of a text: its words, one blank between each two. A text splits
/// into pieces at its placeholders, and where a screen splits a line into
/// segments: at a run of two or more blanks and at a box character.
struct Fragment {
    text: String,
    /// A placeholder stands right before it, with no blank between.
    open_start: bool,
    /// A placeholder stands right after it, with no blank between.
    open_end: bool,
    /// A placeholder follows it, glued or not.
    placeholder_after: bool,
}

/// The pieces of `text` between its placeholders. A placeholder is `{`, a
/// name of letters, digits and `_`, and `}`; `{{` and `}}` are braces.
fn fragments(text: &str) -> Vec<Fragment> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut open_start = false;
    let mut chars = text.chars().peekable();
    let push = |cur: &mut String, open_start: bool, open_end: bool, out: &mut Vec<Fragment>| {
        let parts = split_segments(cur);
        let count = parts.len();
        for (n, part) in parts.into_iter().enumerate() {
            let (first, last) = (n == 0, n + 1 == count);
            out.push(Fragment {
                open_start: first && open_start && !cur.starts_with(char::is_whitespace),
                open_end: last && open_end && !cur.ends_with(char::is_whitespace),
                placeholder_after: last && open_end,
                text: part,
            });
        }
        cur.clear();
    };
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                cur.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                cur.push('}');
            }
            '{' => {
                let name: String = chars
                    .clone()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                let closes = chars.clone().nth(name.chars().count()) == Some('}');
                if name.is_empty() || !closes {
                    cur.push('{');
                    continue;
                }
                for _ in 0..=name.chars().count() {
                    chars.next();
                }
                push(&mut cur, open_start, true, &mut out);
                open_start = true;
            }
            c => cur.push(c),
        }
    }
    push(&mut cur, open_start, false, &mut out);
    out
}

/// The parts of `text` that a screen would show as separate segments, each
/// with one blank between its words.
fn split_segments(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut word = String::new();
    let mut blanks = 0;
    let mut words: Vec<String> = Vec::new();
    let flush = |words: &mut Vec<String>, parts: &mut Vec<String>| {
        if !words.is_empty() {
            parts.push(words.join(" "));
            words.clear();
        }
    };
    for c in text.chars() {
        if c.is_whitespace() || is_box(c) {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            blanks += 1;
            if blanks >= 2 || is_box(c) {
                flush(&mut words, &mut parts);
            }
        } else {
            blanks = 0;
            word.push(c);
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    flush(&mut words, &mut parts);
    parts
}

/// The words of `old` and `new` that a longest common run of words leaves
/// out: those that changed.
fn changed_words<'a>(
    old_side: &Side,
    old: &'a [std::ops::Range<usize>],
    new_side: &Side,
    new: &'a [std::ops::Range<usize>],
) -> (
    Vec<&'a std::ops::Range<usize>>,
    Vec<&'a std::ops::Range<usize>>,
) {
    let a: Vec<&[char]> = old.iter().map(|w| &old_side.chars[w.clone()]).collect();
    let b: Vec<&[char]> = new.iter().map(|w| &new_side.chars[w.clone()]).collect();
    let pairs = common(&a, &b);
    let mut kept_a = vec![false; old.len()];
    let mut kept_b = vec![false; new.len()];
    for (i, j) in pairs {
        kept_a[i] = true;
        kept_b[j] = true;
    }
    let old_changed = old
        .iter()
        .zip(&kept_a)
        .filter(|(_, k)| !**k)
        .map(|(w, _)| w)
        .collect();
    let new_changed = new
        .iter()
        .zip(&kept_b)
        .filter(|(_, k)| !**k)
        .map(|(w, _)| w)
        .collect();
    (old_changed, new_changed)
}

/// The changed lines of a screen with [`CONTEXT`] lines on each side, as
/// [`Check::excerpt`] holds them.
fn excerpt(caption: &str, old: &[String], new: &[String], hunks: &[Hunk]) -> Vec<String> {
    let mut out = Vec::new();
    if hunks.is_empty() {
        return out;
    }
    if !caption.is_empty() {
        out.push(format!("@@ {caption}"));
    }
    for (n, hunk) in hunks.iter().enumerate() {
        if n > 0 {
            out.push("  ⋯".to_owned());
        }
        let from = hunk.new.start.saturating_sub(CONTEXT);
        out.extend(new[from..hunk.new.start].iter().map(|l| format!("  {l}")));
        let lines: Vec<String> = old[hunk.old.clone()]
            .iter()
            .map(|l| format!("- {l}"))
            .chain(new[hunk.new.clone()].iter().map(|l| format!("+ {l}")))
            .collect();
        let more = lines.len().saturating_sub(EXCERPT_MAX);
        out.extend(lines.into_iter().take(EXCERPT_MAX));
        if more > 0 {
            out.push(format!("  … {more} more changed lines"));
        }
        let to = (hunk.new.end + CONTEXT).min(new.len());
        out.extend(new[hunk.new.end..to].iter().map(|l| format!("  {l}")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(pairs: &[(&str, &str)]) -> Texts {
        Texts {
            old: pairs.iter().map(|p| p.0.to_owned()).collect(),
            new: pairs.iter().map(|p| p.1.to_owned()).collect(),
        }
    }

    fn check(old: &str, new: &str, cols: Option<usize>, t: &Texts) -> Check {
        let screen = |text: &str| TextScreen {
            caption: String::new(),
            rows: text.lines().map(str::to_owned).collect(),
            attributes: Vec::new(),
            cols: 0,
            lines: 0,
        };
        check_screen(&screen(old), &screen(new), cols, t)
    }

    fn names(c: &Check) -> Vec<&'static str> {
        c.flags.iter().map(|(_, f)| f.name()).collect()
    }

    const BOX_OLD: &str = "\
┌ Fonts ─────────────────────┐
│ No font set is active.     │
│ Press [a] to add one.      │
└────────────────────────────┘
────────────────────────────────
 [a] Add  [Esc] Back";

    #[test]
    fn a_word_changed_inside_a_line_is_words_only() {
        let new = BOX_OLD.replace("No font set is active.", "No font set is in use.");
        let t = texts(&[("No font set is active.", "No font set is in use.")]);
        let c = check(BOX_OLD, &new, Some(32), &t);
        assert!(c.words_only(), "{c:?}");
        assert!(c.changed());
        assert!(
            c.excerpt
                .iter()
                .any(|l| l.starts_with("+ ") && l.contains("in use"))
        );
    }

    #[test]
    fn a_placeholder_matches_its_value_and_a_wrapped_text_reads_on() {
        let old = "Saved 3 files to\n/etc/vtium today.\n\n[q] Quit  [s] Save";
        let new = "vtium saved 3 files in\n/etc/vtium today.\n\n[q] Quit  [s] Save";
        let t = texts(&[(
            "Saved {n} files to {dir} today.",
            "vtium saved {n} files in {dir} today.",
        )]);
        let c = check(old, new, None, &t);
        assert!(c.words_only(), "{c:?}");
    }

    #[test]
    fn a_text_that_wraps_to_one_more_line_in_its_block_is_flagged() {
        let old = " Pick a font set.\n Then press Enter.\n\n [Esc] Back  [q] Quit";
        let new = " Pick the font set that\n vtium draws with.\n Then press Enter.\n [Esc] Back  [q] Quit";
        let t = texts(&[(
            "Pick a font set.",
            "Pick the font set that vtium draws with.",
        )]);
        let c = check(old, new, Some(24), &t);
        assert!(c.unexplained.is_empty(), "{c:?}");
        assert!(names(&c).contains(&"block"), "{c:?}");
        assert!(!c.words_only());
    }

    #[test]
    fn a_line_cut_with_an_ellipsis_is_flagged() {
        let old = "│ Font set: Terminus │\n│ size 16             │";
        let new = "│ The font set: Ter… │\n│ size 16             │";
        let t = texts(&[("Font set: Terminus", "The font set: Terminus")]);
        let c = check(old, new, None, &t);
        assert!(c.unexplained.is_empty(), "{c:?}");
        assert_eq!(names(&c), ["ellipsis"], "{c:?}");
    }

    #[test]
    fn a_line_cut_at_its_border_with_no_ellipsis_is_flagged() {
        let old = "│ Pick a font. │ x\n│              │ y";
        let new = "│ Pick the font│ x\n│              │ y";
        let t = texts(&[("Pick a font.", "Pick the font set now.")]);
        let c = check(old, new, None, &t);
        assert!(names(&c).contains(&"cut"), "{c:?}");
    }

    #[test]
    fn a_border_shifted_is_flagged() {
        let new = BOX_OLD.replace(
            "│ No font set is active.     │",
            "│ No font set is active at all. │",
        );
        let t = texts(&[("No font set is active.", "No font set is active at all.")]);
        let c = check(BOX_OLD, &new, Some(40), &t);
        assert!(c.unexplained.is_empty(), "{c:?}");
        assert_eq!(names(&c), ["border"], "{c:?}");
    }

    #[test]
    fn a_line_wider_than_the_screen_is_flagged() {
        let old = "abc def\nxyz";
        let new = "abc defghijk\nxyz";
        let t = texts(&[("abc def", "abc defghijk")]);
        let c = check(old, new, Some(8), &t);
        assert_eq!(names(&c), ["wider"], "{c:?}");
    }

    #[test]
    fn a_moved_line_that_holds_no_replacement_is_not_words_only() {
        let new = BOX_OLD.replace("Press [a] to add one.", "Press [n] to add one.");
        let t = texts(&[("No font set is active.", "No font set is in use.")]);
        let c = check(BOX_OLD, &new, Some(32), &t);
        assert!(c.flags.is_empty(), "{c:?}");
        assert_eq!(
            c.unexplained,
            [
                (String::new(), "-[a]".to_owned()),
                (String::new(), "+[n]".to_owned())
            ]
        );
        assert!(!c.words_only());
        // and with no CSV at all, a change is never words-only
        let c = check(
            BOX_OLD,
            &BOX_OLD.replace("active", "in use"),
            Some(32),
            &Texts::default(),
        );
        assert!(!c.words_only());
    }

    #[test]
    fn a_line_gone_and_a_moved_footer_are_flagged() {
        let old = "a b\nc d\ne f\n────\n[q] Quit  [s] Save";
        let new = "a b\ne f\n────\n[q] Quit  [s] Save";
        let c = check(old, new, None, &Texts::default());
        let n = names(&c);
        for flag in ["line-gone", "block", "footer", "key-hints"] {
            assert!(n.contains(&flag), "{flag}: {c:?}");
        }
    }

    #[test]
    fn a_column_beside_another_reads_on_its_own() {
        let old = " Pick a font  │ Terminus\n set here.    │ Unifont";
        let new = " Pick the     │ Terminus\n font here.   │ Unifont";
        let t = texts(&[("Pick a font set here.", "Pick the font here.")]);
        let c = check(old, new, None, &t);
        assert!(c.words_only(), "{c:?}");
    }

    #[test]
    fn a_snapshot_with_a_different_count_of_screens_is_flagged() {
        let old = "== map 4x1 ==\nab\n== map 3x1 ==\nxy\n";
        let new = "== map 4x1 ==\nab\n";
        let c = check_screens(
            "crates/a/tests/snapshots/s.txt",
            old,
            new,
            &Texts::default(),
        );
        assert_eq!(names(&c), ["screens"]);
    }

    #[test]
    fn attributes_that_change_on_a_line_whose_text_did_not_are_flagged() {
        let old = "== map 2x2 ==\nab\ncd\n-- attributes without color --\nrr\n..\n";
        let new = "== map 2x2 ==\nab\ncd\n-- attributes without color --\nr.\n..\n";
        let c = check_screens("s.txt", old, new, &Texts::default());
        assert_eq!(names(&c), ["attributes"]);
    }

    #[test]
    fn the_csv_gives_each_row_whose_replacement_differs() {
        let csv = "identifier,describes,text,replacement,criteria,where\r\n\
            a::A,x,Old text,New text,,f:1\r\n\
            a::B,x,Same,,,f:2\r\n\
            a::C,x,Kept,Kept,,f:3\r\n";
        let t = Texts::from_csv(csv).expect("reads");
        assert_eq!(t.old, ["Old text"]);
        assert_eq!(t.new, ["New text"]);
        assert!(Texts::from_csv("a,b\r\n").is_err());
    }

    #[test]
    fn a_placeholder_s_value_that_the_new_text_moves_is_part_of_the_text() {
        let old = " Font set proof names JetBrains Mono, which is missing.\n [q] Quit  [s] Save";
        let new = " Font JetBrains Mono in font set proof is missing.\n [q] Quit  [s] Save";
        let t = texts(&[(
            "Font set {set} names {font}, which is missing.",
            "Font {font} in font set {set} is missing.",
        )]);
        let c = check(old, new, None, &t);
        assert!(c.words_only(), "{c:?}");
    }

    #[test]
    fn a_text_with_a_run_of_blanks_stands_as_two_segments() {
        let old = " Label  Left_     [Enter] keeps it\n";
        let new = " Label  Left_     [Enter] Accept   Leave blank to remove\n";
        let t = texts(&[("[Enter] keeps it", "[Enter] Accept   Leave blank to remove")]);
        let c = check(old, new, None, &t);
        assert!(c.words_only(), "{c:?}");
    }

    #[test]
    fn a_text_splits_at_its_placeholders() {
        let f = fragments("Saved {n} files{{x}} to {dir}");
        let got: Vec<(&str, bool, bool, bool)> = f
            .iter()
            .map(|f| {
                (
                    f.text.as_str(),
                    f.open_start,
                    f.open_end,
                    f.placeholder_after,
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                ("Saved", false, false, true),
                ("files{x} to", false, false, true)
            ]
        );
        let f = fragments("{n}% done");
        assert_eq!((f[0].text.as_str(), f[0].open_start), ("% done", true));
        let f = fragments("[Enter] Accept   Leave {it}│blank");
        let got: Vec<&str> = f.iter().map(|f| f.text.as_str()).collect();
        assert_eq!(got, ["[Enter] Accept", "Leave", "blank"]);
        assert!(f[1].placeholder_after && !f[0].placeholder_after);
    }
}
