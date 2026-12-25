//! `picture-sheet --words-check`: the review of a bulk rewording's moved
//! baselines. The maintainer's CSV is the review of the words, so the
//! moved baselines that only show those words need no person's eye. The
//! check reads every baseline that moved between BASE and HEAD and sorts
//! it into one class:
//!
//! - **words-only:** a text baseline whose every change lies inside an
//!   imported text, and on which no layout flag fired ([`crate::layout`]).
//!   The approvals file names its unapproved list's row.
//! - **flagged:** a text baseline on which a layout flag fired.
//! - **not words-only:** a text baseline with a change that no imported
//!   text explains.
//! - **needs eyes:** a picture. Tier 2's notice and panic screens are
//!   drawn by vtium's overlay from vtium's own functions, outside the
//!   terminal's cells, and the tree stores only their pixels; the
//!   specimens, tier 3 and vtium-render's pictures are pixels too. None
//!   has a text grid that the check could compare without building BASE.
//! - **new:** a baseline that did not exist at BASE, which has nothing to
//!   compare with.
//!
//! It also reads the text blocks of the design notes book, which a bless
//! writes into the chapters of each folder that a declaration of stores
//! names as a `book` ([`vtium_unapproved::stores`]). The book has no unapproved list, so a block is reported and never
//! approved.
//!
//! The check writes four files: `approvals.tsv`, in the `LIST<TAB>NAME`
//! form that `make picture-sheet APPLY=FILE` reads, holding only the rows
//! of words-only baselines; `report.txt` and `index.html`, which show the
//! flagged screens, then a sample of up to ten words-only ones drawn with
//! a seed that the report prints, then the rest that need eyes; and
//! `classes.tsv`, every moved baseline with its class and flags. It
//! applies nothing: the steering session applies the approvals file once
//! the maintainer has looked at the flagged screens and the sample.
//!
//! References:
//! - ADR-1521 D5: a bulk rewording carries its own verdict.
//! - ADR-1503 D10: only the maintainer approves a pixel baseline, by eye.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use crate::layout::{self, Check, Texts};
use crate::{Change, Error, Git, Kind, Result, html, list_rows, utf8};
use vtium_unapproved::stores::{Store, Stores};

/// How many words-only screens the sample shows at most.
pub const SAMPLE: usize = 10;

/// What `--words-check` is given.
#[derive(Debug, Clone)]
pub struct Options {
    /// The checkout to read.
    pub root: PathBuf,
    pub base: String,
    pub head: String,
    /// The CSV of the rewording; with none, no change is words-only.
    pub words: Option<PathBuf>,
    /// The sample's seed; by default the first 16 hex digits of HEAD's
    /// hash, so a rerun on the same HEAD draws the same sample.
    pub seed: Option<u64>,
}

/// A moved baseline's class.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Flagged,
    NotWordsOnly,
    NeedsEyes,
    New,
    WordsOnly,
}

impl Class {
    /// The class's name, as the report and `classes.tsv` give it.
    pub fn name(self) -> &'static str {
        match self {
            Class::Flagged => "flagged",
            Class::NotWordsOnly => "not words-only",
            Class::NeedsEyes => "needs eyes",
            Class::New => "new",
            Class::WordsOnly => "words-only",
        }
    }
}

/// One moved baseline, or one chapter of the book with a moved block.
#[derive(Debug, Clone)]
pub struct Entry {
    pub path: String,
    pub class: Class,
    /// The path of the unapproved list that would name it, and the name,
    /// for a baseline of a store.
    pub row: Option<(String, String)>,
    pub check: Check,
}

/// The whole review.
#[derive(Debug)]
pub struct Review {
    /// The full hashes of the two commits.
    pub base: String,
    pub head: String,
    /// The CSV file it read, if any, and how many of its rows replace a
    /// text.
    pub words: Option<String>,
    pub replacements: usize,
    pub seed: u64,
    /// Every moved baseline, by path.
    pub entries: Vec<Entry>,
    /// The approvals file's rows: a list's path and a row's name.
    pub approvals: Vec<(String, String)>,
    /// Each words-only baseline's row that the approvals file leaves out,
    /// as `LIST<TAB>NAME`, and why.
    pub held: Vec<(String, String)>,
    /// The words-only baselines whose list holds no row for them at HEAD,
    /// so the approvals file has nothing to take off for them.
    pub unlisted: Vec<String>,
    /// The sample: indices into `entries` of words-only baselines.
    pub sample: Vec<usize>,
}

impl Review {
    /// How many entries have `class`.
    pub fn count(&self, class: Class) -> usize {
        self.entries.iter().filter(|e| e.class == class).count()
    }
}

/// Reads the baselines that moved between the two commits and sorts them.
pub fn gather(options: &Options) -> Result<Review> {
    let git = Git::new(&options.root);
    let base = git.commit(&options.base)?;
    let head = git.commit(&options.head)?;
    let texts = match &options.words {
        Some(file) => {
            let text = fs::read_to_string(file)
                .map_err(|e| Error(format!("cannot read {}: {e}", file.display())))?;
            Texts::from_csv(&text).map_err(|e| Error(format!("{}: {e}", file.display())))?
        }
        None => Texts::default(),
    };
    let all = git.checked_stores(&head)?;
    let stores: Vec<&Store> = all.stores.iter().collect();
    let mut entries = Vec::new();
    for baseline in git.changed(&base, &head, &stores)? {
        let Some(store) = all.store_of(&baseline.path) else {
            continue;
        };
        let row = Some((store.list.clone(), store.key_of(&baseline.path)));
        let (class, check) = match (baseline.change, store.kind) {
            (Change::Added, _) | (Change::Listed, _) => (Class::New, Check::default()),
            (Change::Moved, Kind::Image) => (Class::NeedsEyes, Check::default()),
            (Change::Moved, kind) => {
                let old = utf8(git.blob(&base, &baseline.path)?)?;
                let new = utf8(git.blob(&head, &baseline.path)?)?;
                let check = match kind {
                    Kind::Screen => layout::check_screens(&baseline.path, &old, &new, &texts),
                    _ => layout::check_text("", &old, &new, &texts),
                };
                (classify(&check), check)
            }
        };
        entries.push(Entry {
            path: baseline.path,
            class,
            row,
            check,
        });
    }
    for folder in &all.books {
        entries.extend(book(&git, &base, &head, folder, &texts)?);
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    let sorted = approvals(&git, &head, &all, &entries)?;
    let seed = match options.seed {
        Some(seed) => seed,
        None => u64::from_str_radix(&head[..16.min(head.len())], 16)
            .map_err(|_| Error(format!("{head} is not a hash")))?,
    };
    let words_only: Vec<usize> = (0..entries.len())
        .filter(|&i| entries[i].class == Class::WordsOnly)
        .collect();
    let sample = sample(words_only.len(), seed, SAMPLE)
        .into_iter()
        .map(|i| words_only[i])
        .collect();
    Ok(Review {
        base,
        head,
        words: options.words.as_ref().map(|f| f.display().to_string()),
        replacements: texts.new.len(),
        seed,
        entries,
        approvals: sorted.rows,
        held: sorted.held,
        unlisted: sorted.unlisted,
        sample,
    })
}

/// The class that a text baseline's check gives it. A file whose bytes
/// moved while no line did, such as one whose line ends changed, is not
/// words-only.
fn classify(check: &Check) -> Class {
    if !check.flags.is_empty() {
        Class::Flagged
    } else if check.words_only() && check.changed() {
        Class::WordsOnly
    } else {
        Class::NotWordsOnly
    }
}

/// Each chapter of the book in `folder` whose text blocks changed between the two
/// commits, its blocks checked in order, one against the one in its
/// place.
fn book(git: &Git, base: &str, head: &str, folder: &str, texts: &Texts) -> Result<Vec<Entry>> {
    let out = git.run(&[
        "diff",
        "--name-status",
        "--no-renames",
        "-z",
        base,
        head,
        "--",
        folder,
    ])?;
    let text = utf8(out)?;
    let mut fields = text.split('\0');
    let mut entries = Vec::new();
    while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
        if status != "M" || !path.ends_with(".md") {
            continue;
        }
        let old = blocks(&utf8(git.blob(base, path)?)?);
        let new = blocks(&utf8(git.blob(head, path)?)?);
        let mut check = Check::default();
        if old.len() != new.len() {
            check.flags.push((
                String::new(),
                layout::Flag::Screens {
                    old: old.len(),
                    new: new.len(),
                },
            ));
        }
        for (n, (a, b)) in old.iter().zip(&new).enumerate() {
            if a.1 == b.1 {
                continue;
            }
            let caption = format!("block {}, line {}", n + 1, b.0);
            let found = layout::check_text(&caption, &a.1, &b.1, texts);
            check.flags.extend(found.flags);
            check.unexplained.extend(found.unexplained);
            check.excerpt.extend(found.excerpt);
        }
        if check.changed() {
            entries.push(Entry {
                path: path.to_owned(),
                class: classify(&check),
                row: None,
                check,
            });
        }
    }
    Ok(entries)
}

/// The fenced `text` blocks of a Markdown chapter: each block's first line
/// in the file, counted from 1, and its lines.
fn blocks(chapter: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut open: Option<(usize, String)> = None;
    for (n, line) in chapter.lines().enumerate() {
        match &mut open {
            None if line.trim_start() == "```text" => open = Some((n + 2, String::new())),
            None => {}
            Some(_) if line.trim_start() == "```" => out.extend(open.take()),
            Some((_, text)) => {
                text.push_str(line);
                text.push('\n');
            }
        }
    }
    out
}

/// The words-only baselines' rows, sorted by what the approvals file does
/// with them.
#[derive(Debug, Default)]
struct Sorted {
    /// The rows it holds: a list's path and a row's name.
    rows: Vec<(String, String)>,
    /// The rows it holds back, as `LIST<TAB>NAME`, and why.
    held: Vec<(String, String)>,
    /// The baselines whose list holds no row for them.
    unlisted: Vec<String>,
}

/// Sorts the words-only baselines' rows. A row goes into the approvals
/// file only when its list holds it at HEAD and every baseline it names at
/// HEAD is words-only, as a tier 1 test case's row names the case in each
/// of its views.
fn approvals(git: &Git, head: &str, stores: &Stores, entries: &[Entry]) -> Result<Sorted> {
    let words_only: BTreeSet<&str> = entries
        .iter()
        .filter(|e| e.class == Class::WordsOnly)
        .map(|e| e.path.as_str())
        .collect();
    let rows: BTreeSet<&(String, String)> = entries
        .iter()
        .filter(|e| e.class == Class::WordsOnly)
        .filter_map(|e| e.row.as_ref())
        .collect();
    let mut sorted = Sorted::default();
    if rows.is_empty() {
        return Ok(sorted);
    }
    // every baseline at HEAD that each row names
    let mut named: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for file in stores.files() {
        if let Some(store) = stores.store_of(file) {
            named
                .entry((store.list.clone(), store.key_of(file)))
                .or_default()
                .push(file.clone());
        }
    }
    let mut lists: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for row in rows {
        let (list, name) = row;
        if !lists.contains_key(list) {
            let rows = match git.blob_if_any(head, list)? {
                Some(bytes) => list_rows(list, &String::from_utf8_lossy(&bytes))?,
                None => BTreeMap::new(),
            };
            lists.insert(list.clone(), rows);
        }
        let label = format!("{list}\t{name}");
        if !lists.get(list).is_some_and(|rows| rows.contains_key(name)) {
            sorted.unlisted.extend(
                entries
                    .iter()
                    .filter(|e| e.class == Class::WordsOnly && e.row.as_ref() == Some(row))
                    .map(|e| e.path.clone()),
            );
            continue;
        }
        let others: Vec<&String> = named
            .get(row)
            .into_iter()
            .flatten()
            .filter(|f| !words_only.contains(f.as_str()))
            .collect();
        match others.first() {
            Some(other) => sorted.held.push((
                label,
                format!("the row also names {other}, which is not words-only"),
            )),
            None => sorted.rows.push(row.clone()),
        }
    }
    Ok(sorted)
}

/// Up to `take` indices below `count`, drawn without repeats by a
/// generator that `seed` starts, in order: the same seed always draws the
/// same indices.
pub fn sample(count: usize, seed: u64, take: usize) -> Vec<usize> {
    // SplitMix64, Steele, Lea and Flood, "Fast splittable pseudorandom
    // number generators", OOPSLA 2014
    let mut state = seed;
    let mut next = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    let mut all: Vec<usize> = (0..count).collect();
    let take = take.min(count);
    for i in 0..take {
        let span = (count - i) as u64;
        let j = i + (next() % span) as usize;
        all.swap(i, j);
    }
    let mut picked = all[..take].to_vec();
    picked.sort_unstable();
    picked
}

/// The approvals file: a comment that says what it holds, then one
/// `LIST<TAB>NAME` row for each words-only baseline's row.
pub fn approvals_text(review: &Review) -> String {
    let mut out = format!(
        "# The rows of the baselines that moved between {} and {} only by the texts of {}, with no layout flag.\n# The maintainer's CSV is their verdict (ADR-1521 D5). Apply with make picture-sheet APPLY=FILE once the flagged screens and the sample are looked at.\n",
        review.base,
        review.head,
        review.words.as_deref().unwrap_or("no CSV"),
    );
    for (list, name) in &review.approvals {
        let _ = writeln!(out, "{list}\t{name}");
    }
    out
}

/// `classes.tsv`: each moved baseline's path, class and flags.
pub fn classes_text(review: &Review) -> String {
    let mut out = String::from("# path\tclass\tflags\n");
    for e in &review.entries {
        let mut names: Vec<&str> = e.check.flags.iter().map(|(_, f)| f.name()).collect();
        names.dedup();
        let _ = writeln!(out, "{}\t{}\t{}", e.path, e.class.name(), names.join(","));
    }
    out
}

/// The sections of the report, in order: each heading, what it says, and
/// its entries.
fn sections(review: &Review) -> Vec<(String, String, Vec<&Entry>)> {
    let of = |class| review.entries.iter().filter(|e| e.class == class).collect();
    vec![
        (
            "Flagged".to_owned(),
            "A layout flag fired on each of these. Look at each one.".to_owned(),
            of(Class::Flagged),
        ),
        (
            format!("A sample of the words-only screens, seed {}", review.seed),
            format!(
                "{} of the {} words-only baselines, drawn at random so the check stays honest. Look at each one. A rerun with the same seed draws the same sample.",
                review.sample.len(),
                review.count(Class::WordsOnly),
            ),
            review.sample.iter().map(|&i| &review.entries[i]).collect(),
        ),
        (
            "Not words-only".to_owned(),
            "No imported text explains a change on each of these. They need the picture sheet."
                .to_owned(),
            of(Class::NotWordsOnly),
        ),
        (
            "Needs eyes".to_owned(),
            "Pictures, whose text grid the check cannot read. They need the picture sheet."
                .to_owned(),
            of(Class::NeedsEyes),
        ),
        (
            "New".to_owned(),
            "Baselines that BASE did not hold. They need the picture sheet.".to_owned(),
            of(Class::New),
        ),
    ]
}

/// The summary's lines, which the report starts with and the tool prints.
pub fn summary(review: &Review) -> Vec<String> {
    let mut lines = vec![
        format!("base {}, head {}", review.base, review.head),
        match &review.words {
            Some(file) => format!("words: {file}, {} replaced texts", review.replacements),
            None => "words: no CSV, so no change is words-only".to_owned(),
        },
        format!(
            "{} moved baselines: {} words-only, {} flagged, {} not words-only, {} need eyes, {} new",
            review.entries.len(),
            review.count(Class::WordsOnly),
            review.count(Class::Flagged),
            review.count(Class::NotWordsOnly),
            review.count(Class::NeedsEyes),
            review.count(Class::New),
        ),
        format!(
            "{} rows in the approvals file; {} rows held back; {} words-only baselines have no row on their list, so there is nothing to apply for them",
            review.approvals.len(),
            review.held.len(),
            review.unlisted.len(),
        ),
        format!("sample seed {}", review.seed),
    ];
    if review.count(Class::NotWordsOnly) + review.count(Class::NeedsEyes) + review.count(Class::New)
        > 0
    {
        lines.push(format!(
            "the rest: make picture-sheet BASE={} HEAD={} CHANGED=1",
            review.base, review.head
        ));
    }
    lines
}

/// The report as text.
pub fn report_text(review: &Review) -> String {
    let mut out = String::from("Words review\n\n");
    for line in summary(review) {
        let _ = writeln!(out, "{line}");
    }
    for (label, row) in &review.held {
        let _ = writeln!(out, "held back: {} ({row})", label.replace('\t', ": "));
    }
    for path in &review.unlisted {
        let _ = writeln!(out, "no row on its list: {path}");
    }
    for (heading, says, entries) in sections(review) {
        let _ = write!(out, "\n== {heading}: {} ==\n{says}\n", entries.len());
        for e in entries {
            let _ = writeln!(out, "\n{}", e.path);
            for (caption, flag) in &e.check.flags {
                let at = if caption.is_empty() {
                    String::new()
                } else {
                    format!(" ({caption})")
                };
                let _ = writeln!(out, "  flag {flag}{at}");
            }
            if !e.check.unexplained.is_empty() {
                let words: Vec<&str> = e
                    .check
                    .unexplained
                    .iter()
                    .map(|(_, w)| w.as_str())
                    .collect();
                let _ = writeln!(out, "  unexplained: {}", words.join(" "));
            }
            for line in &e.check.excerpt {
                let _ = writeln!(out, "    {line}");
            }
        }
    }
    out
}

/// The report as a small HTML page, with no script.
pub fn report_page(review: &Review) -> String {
    let mut body = String::new();
    let _ = write!(body, "<h1>Words review</h1>\n<ul>\n");
    for line in summary(review) {
        let _ = writeln!(body, "<li>{}</li>", html(&line));
    }
    for (label, row) in &review.held {
        let _ = writeln!(
            body,
            "<li>held back: {} ({})</li>",
            html(&label.replace('\t', ": ")),
            html(row)
        );
    }
    for path in &review.unlisted {
        let _ = writeln!(body, "<li>no row on its list: {}</li>", html(path));
    }
    body.push_str("</ul>\n");
    for (heading, says, entries) in sections(review) {
        let _ = writeln!(
            body,
            "<h2>{} ({})</h2>\n<p>{}</p>",
            html(&heading),
            entries.len(),
            html(&says)
        );
        for e in entries {
            let _ = writeln!(body, "<section><h3>{}</h3>", html(&e.path));
            if !e.check.flags.is_empty() {
                body.push_str("<ul class=\"flags\">\n");
                for (caption, flag) in &e.check.flags {
                    let at = if caption.is_empty() {
                        String::new()
                    } else {
                        format!(" ({caption})")
                    };
                    let _ = writeln!(body, "<li>{}</li>", html(&format!("{flag}{at}")));
                }
                body.push_str("</ul>\n");
            }
            if !e.check.unexplained.is_empty() {
                let words: Vec<&str> = e
                    .check
                    .unexplained
                    .iter()
                    .map(|(_, w)| w.as_str())
                    .collect();
                let _ = writeln!(
                    body,
                    "<p>unexplained: <code>{}</code></p>",
                    html(&words.join(" "))
                );
            }
            if !e.check.excerpt.is_empty() {
                body.push_str("<pre>");
                for line in &e.check.excerpt {
                    let class = match line.get(..2) {
                        Some("- ") => "old",
                        Some("+ ") => "new",
                        Some("@@") => "caption",
                        _ => "same",
                    };
                    let _ = writeln!(body, "<span class=\"{class}\">{}</span>", html(line));
                }
                body.push_str("</pre>\n");
            }
            body.push_str("</section>\n");
        }
    }
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>Words review</title>\n<style>\nbody {{ font-family: sans-serif; margin: 1.5rem; }}\npre {{ font-family: monospace; line-height: 1.2; overflow-x: auto; background: #f6f6f6; padding: 0.5rem; }}\n.old {{ color: #a11; }}\n.new {{ color: #161; }}\n.caption {{ color: #555; font-weight: bold; }}\n.flags li {{ color: #a11; }}\n@media (prefers-color-scheme: dark) {{ body {{ background: #111; color: #ddd; }} pre {{ background: #1c1c1c; }} .old, .flags li {{ color: #f77; }} .new {{ color: #7d7; }} .caption {{ color: #aaa; }} }}\n</style>\n</head>\n<body>\n{body}</body>\n</html>\n"
    )
}

/// Writes the four files into `out` and returns their paths.
pub fn write(review: &Review, out: &Path) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(out).map_err(|e| Error(format!("cannot write {}: {e}", out.display())))?;
    let files = [
        ("approvals.tsv", approvals_text(review)),
        ("report.txt", report_text(review)),
        ("index.html", report_page(review)),
        ("classes.tsv", classes_text(review)),
    ];
    let mut written = Vec::new();
    for (name, text) in files {
        let path = out.join(name);
        fs::write(&path, text)
            .map_err(|e| Error(format!("cannot write {}: {e}", path.display())))?;
        written.push(path);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_is_the_same_for_a_seed_and_holds_no_index_twice() {
        let a = sample(100, 42, 10);
        assert_eq!(a, sample(100, 42, 10));
        assert_eq!(a.len(), 10);
        let unique: BTreeSet<usize> = a.iter().copied().collect();
        assert_eq!(unique.len(), 10);
        assert!(a.iter().all(|&i| i < 100));
        assert_ne!(a, sample(100, 43, 10));
        assert_eq!(sample(3, 7, 10), [0, 1, 2]);
        assert!(sample(0, 7, 10).is_empty());
    }

    #[test]
    fn a_chapter_s_text_blocks_come_with_their_first_line() {
        let chapter = "# A\n\n```text\nab\ncd\n```\n\n```rust\nx\n```\n```text\nef\n```\n";
        assert_eq!(
            blocks(chapter),
            [(4, "ab\ncd\n".to_owned()), (12, "ef\n".to_owned())]
        );
    }
}
