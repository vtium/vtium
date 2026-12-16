//! The seven rules of `make strings-check`, applied to the crates that
//! `tools/strings/crates.tsv` lists.
//!
//! References:
//! - ADR-1514 D5: the seven kinds of failure, each naming `path:line`, and
//!   the crates the check covers.
//! - ADR-1514 D2: what a words item looks like, which rules 2 to 6 hold it to.
//! - ADR-1514 D5 item 6, as edited 2026-11-29: a test is held only to the
//!   words of its own crate and of the crates its crate depends on.
//! - ADR-1520 D5 and D6 item 2: three rules more, a long sentence, an
//!   opening "It" or "This", and a word the dictionary rules out, which
//!   hold only the crates and tables that `tools/strings/reworded.tsv`
//!   lists.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::lex;
use crate::rules::{self, Forbidden};
use crate::scan::{ItemKind, Literal};
use crate::ste::{self, Term};
use crate::tables;
use crate::tree::{File, Tree, inner};

/// The kinds of failure, in the record's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    /// 1: a string of more than one word outside a words.rs.
    Outside,
    /// 2: a words item that no code outside tests uses.
    Unused,
    /// 3: a words item with no doc comment, or a words.rs with no module
    /// comment.
    NoDoc,
    /// 4: an unnamed placeholder in a words item's text.
    Unnamed,
    /// 5: a line break in a words item's text.
    LineBreak,
    /// 6: a test that repeats the whole text of a words constant of a crate
    /// its crate can name.
    Repeated,
    /// 7: a word the words rule forbids, in a words item's text.
    Forbidden,
    /// ADR-1520 D5: a sentence of more than 25 words, in a reworded text.
    LongSentence,
    /// ADR-1520 D5: a sentence that opens with "It", or with "This" or
    /// "That" before a verb, in a reworded text.
    Opening,
    /// ADR-1520 D5: a word that dictionary.tsv lists as one not to use, in
    /// a reworded text.
    Dictionary,
}

impl Rule {
    /// The rule's short name, which starts its messages.
    pub fn name(self) -> &'static str {
        match self {
            Rule::Outside => "words outside a words.rs",
            Rule::Unused => "unused words item",
            Rule::NoDoc => "no doc comment",
            Rule::Unnamed => "unnamed placeholder",
            Rule::LineBreak => "line break",
            Rule::Repeated => "repeated text",
            Rule::Forbidden => "forbidden word",
            Rule::LongSentence => "long sentence",
            Rule::Opening => "opening pronoun",
            Rule::Dictionary => "dictionary word",
        }
    }
}

/// One failure, at a line of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub path: PathBuf,
    pub line: u32,
    pub rule: Rule,
    pub message: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}: {}",
            self.path.display(),
            self.line,
            self.rule.name(),
            self.message
        )
    }
}

/// What a run of the check found, and how much it read.
#[derive(Debug, Default)]
pub struct Report {
    pub findings: Vec<Finding>,
    /// The crates `crates.tsv` lists.
    pub crates: Vec<String>,
    /// The crates and tables `reworded.tsv` lists, which ADR-1520's rules
    /// hold.
    pub reworded: Vec<String>,
    /// The words.rs files of those crates.
    pub words_files: usize,
    /// The items of those words.rs files.
    pub items: usize,
    /// Every `.rs` file read, under `crates/` and `tools/`.
    pub files_read: usize,
}

/// Runs the check on the tree at `root`, which holds `crates/`, `tools/`
/// and `tools/strings/crates.tsv`, `forbidden.tsv`, `reworded.tsv` and
/// `dictionary.tsv`.
pub fn check(root: &Path) -> Result<Report, String> {
    let cover = Cover::read(&root.join("tools/strings/crates.tsv"))?;
    let reworded = Reworded::read(&root.join("tools/strings/reworded.tsv"))?;
    let dictionary_path = root.join("tools/strings/dictionary.tsv");
    let dictionary = ste::read_dictionary(
        &fs::read_to_string(&dictionary_path)
            .map_err(|e| format!("cannot read {}: {e}", dictionary_path.display()))?,
    )
    .map_err(|e| format!("{}: {e}", dictionary_path.display()))?;
    let forbidden_path = root.join("tools/strings/forbidden.tsv");
    let forbidden = rules::read_forbidden(
        &fs::read_to_string(&forbidden_path)
            .map_err(|e| format!("cannot read {}: {e}", forbidden_path.display()))?,
    )
    .map_err(|e| format!("{}: {e}", forbidden_path.display()))?;
    let tree = Tree::read(root)?;
    cover.check_against(&tree)?;
    reworded.check_against(&tree, &cover)?;
    let in_scope = |f: &File| cover.covers(&tree, f);
    let rules = Ste {
        forbidden: &forbidden,
        dictionary: &dictionary,
    };
    let used = uses(&tree);
    let constants = constants(&tree, &in_scope);

    let mut reach: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();

    let mut report = Report {
        crates: cover.lines.clone(),
        reworded: reworded
            .cover
            .lines
            .iter()
            .chain(&reworded.tables)
            .cloned()
            .collect(),
        files_read: tree.files.len(),
        ..Report::default()
    };
    for file in tree.files.iter().filter(|f| in_scope(f)) {
        if file.is_words() && !file.test {
            report.words_files += 1;
            report.items += file.scan.items.iter().filter(|i| !i.test).count();
            words_file(&tree, file, &used, &forbidden, &mut report.findings);
            if reworded.cover.covers(&tree, file) {
                ste_words(file, &rules, &mut report.findings);
            }
        } else if !file.test && !file.scan.generated {
            outside(file, &mut report.findings);
        }
        if let Some(package) = file.package.as_deref() {
            let reach = reach.entry(package).or_insert_with(|| tree.reach(package));
            repeated(file, &constants, reach, &mut report.findings);
        }
    }
    for table in &reworded.tables {
        ste_table(root, table, &rules, &mut report.findings)?;
    }
    report
        .findings
        .sort_by(|a, b| (&a.path, a.line, a.rule).cmp(&(&b.path, b.line, b.rule)));
    Ok(report)
}

/// What `crates.tsv` covers. A line names a crate by its package name,
/// and the check covers the whole crate. A line may name a part of a
/// crate instead, as the package's name, a slash and a path in the
/// crate's folder, such as `vtium/src/check`, while the rest of the
/// crate's words wait to move: the part is the file or folder at that
/// path, and a path to a module also takes the module's `.rs` file. A
/// line that starts with `!` names a part of a covered crate that the
/// check passes over, such as a table that keeps its text in its rows.
#[derive(Debug, Default)]
pub struct Cover {
    /// The lines that name what the check covers, as they are written.
    pub lines: Vec<String>,
    /// The crates those lines name, each once, in the order of the lines.
    pub crates: Vec<String>,
    /// Each part a line names, as its crate and its path; a whole crate's
    /// path is empty.
    parts: Vec<(String, PathBuf)>,
    /// The parts that `!` lines name.
    skipped: Vec<(String, PathBuf)>,
}

impl Cover {
    /// Reads `crates.tsv`: the first column of each line, with lines that
    /// start with `#` and blank lines left out.
    pub fn read(path: &Path) -> Result<Cover, String> {
        let text =
            fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        Ok(Cover::from_entries(entries(&text)))
    }

    /// The cover that `entries`, lines of `crates.tsv` or `reworded.tsv`,
    /// name.
    fn from_entries<'a>(entries: impl Iterator<Item = &'a str>) -> Cover {
        let mut cover = Cover::default();
        for entry in entries {
            let (skip, entry) = match entry.strip_prefix('!') {
                Some(rest) => (true, rest),
                None => (false, entry),
            };
            let (package, part) = entry.split_once('/').unwrap_or((entry, ""));
            let row = (package.to_owned(), PathBuf::from(part));
            if skip {
                cover.skipped.push(row);
                continue;
            }
            if !cover.crates.iter().any(|c| c == package) {
                cover.crates.push(package.to_owned());
            }
            cover.lines.push(entry.to_owned());
            cover.parts.push(row);
        }
        cover
    }

    /// Fails on a line that names a crate no manifest names, or a part
    /// that holds no source file.
    pub fn check_against(&self, tree: &Tree) -> Result<(), String> {
        for (package, part) in self.parts.iter().chain(&self.skipped) {
            if !tree.packages.contains_key(package) {
                return Err(format!(
                    "tools/strings/crates.tsv lists {package}, but no Cargo.toml under crates/ or tools/ names that package"
                ));
            }
            let held = tree.files.iter().any(|f| {
                f.package.as_deref() == Some(package.as_str())
                    && in_crate(tree, f).is_some_and(|p| within(p, part))
            });
            if !held {
                return Err(format!(
                    "tools/strings/crates.tsv names {}, but {package} has no source file there",
                    Path::new(package).join(part).display()
                ));
            }
        }
        Ok(())
    }

    /// Whether the check covers `file`: a line names its crate or a part
    /// that holds it, and no `!` line names a part that holds it.
    pub fn covers(&self, tree: &Tree, file: &File) -> bool {
        let (Some(package), Some(path)) = (file.package.as_deref(), in_crate(tree, file)) else {
            return false;
        };
        let named = |rows: &[(String, PathBuf)]| {
            rows.iter()
                .any(|(p, part)| p == package && within(path, part))
        };
        named(&self.parts) && !named(&self.skipped)
    }
}

/// The first column of each line of a table such as `crates.tsv`, with
/// lines that start with `#` and blank lines left out.
fn entries(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| l.split('\t').next().unwrap_or_default().trim())
}

/// What `reworded.tsv` lists: the crates and the tables that a card has
/// reworded by ADR-1520's rules, which only they are held to. A crate
/// line names a crate, or a part of one, as a line of `crates.tsv` does.
/// A table line gives the table's path from the top of the tree, and ends
/// in `.tsv`.
#[derive(Debug, Default)]
pub struct Reworded {
    pub cover: Cover,
    pub tables: Vec<String>,
}

impl Reworded {
    /// Reads `reworded.tsv`.
    pub fn read(path: &Path) -> Result<Reworded, String> {
        let text =
            fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let (tables, crates): (Vec<&str>, Vec<&str>) =
            entries(&text).partition(|e| e.ends_with(".tsv"));
        Ok(Reworded {
            cover: Cover::from_entries(crates.into_iter()),
            tables: tables.into_iter().map(str::to_owned).collect(),
        })
    }

    /// Fails on a crate line that `crates.tsv` does not cover, since the
    /// rules would never reach it, and on a line that names no crate or
    /// part of one.
    fn check_against(&self, tree: &Tree, cover: &Cover) -> Result<(), String> {
        self.cover
            .check_against(tree)
            .map_err(|e| e.replace("crates.tsv", "reworded.tsv"))?;
        for package in &self.cover.crates {
            if !cover.crates.contains(package) {
                return Err(format!(
                    "tools/strings/reworded.tsv lists {package}, but tools/strings/crates.tsv does not, so the words check does not read it"
                ));
            }
        }
        Ok(())
    }
}

/// What ADR-1520's rules read: the forbidden words, which a text already
/// fails on, and the dictionary.
struct Ste<'a> {
    forbidden: &'a [Forbidden],
    dictionary: &'a [Term],
}

impl Ste<'_> {
    /// ADR-1520's three rules over one text, each failure as its rule and
    /// its message, which `whose` starts. A word that forbidden.tsv also
    /// lists fails there, under rule 7, so the dictionary passes it over
    /// when `forbidden_too`.
    fn apply(&self, whose: &str, text: &str, forbidden_too: bool) -> Vec<(Rule, String)> {
        let mut out = Vec::new();
        for (sentence, n) in ste::long_sentences(text) {
            out.push((
                Rule::LongSentence,
                format!(
                    "{whose} holds a sentence of {n} words, over the {} that ADR-1520 D4 allows: \"{}\". Split it, one statement a sentence.",
                    ste::MOST_WORDS,
                    shown(sentence)
                ),
            ));
        }
        if let Some(opening) = ste::pronoun_opening(text) {
            out.push((
                Rule::Opening,
                format!(
                    "{whose} opens a sentence with \"{opening}\". Name the thing the pronoun stands for (ADR-1520 D4)."
                ),
            ));
        }
        for (word, term) in ste::ruled_out(text, self.dictionary) {
            let listed = forbidden_too
                && self
                    .forbidden
                    .iter()
                    .any(|f| f.word.eq_ignore_ascii_case(word));
            if !listed {
                out.push((
                    Rule::Dictionary,
                    format!(
                        "{whose} says \"{word}\". Write \"{}\": {} (tools/strings/dictionary.tsv).",
                        term.term,
                        lowered(term.meaning.trim_end_matches('.'))
                    ),
                ));
            }
        }
        out
    }
}

/// ADR-1520's rules over the words items of a reworded words.rs.
fn ste_words(file: &File, rules: &Ste<'_>, findings: &mut Vec<Finding>) {
    for l in file
        .scan
        .literals
        .iter()
        .filter(|l| !l.test && l.passed_over.is_none())
    {
        let whose = whose(file, l);
        for (rule, message) in rules.apply(&whose, &lex::value(&l.source), true) {
            findings.push(Finding {
                path: file.rel.clone(),
                line: l.line,
                rule,
                message,
            });
        }
    }
}

/// ADR-1520's rules over the text columns of a reworded table.
fn ste_table(
    root: &Path,
    table: &str,
    rules: &Ste<'_>,
    findings: &mut Vec<Finding>,
) -> Result<(), String> {
    for text in tables::read(root, table)? {
        let whose = format!("row {}, column {},", text.id, text.column);
        for (rule, message) in rules.apply(&whose, &text.text, false) {
            findings.push(Finding {
                path: PathBuf::from(table),
                line: text.line,
                rule,
                message,
            });
        }
    }
    Ok(())
}

/// A meaning as a message quotes it after a colon: its first letter in
/// lower case, unless the second is a capital too, as in "VT".
fn lowered(meaning: &str) -> String {
    let mut chars = meaning.chars();
    match (chars.next(), chars.next()) {
        (Some(first), Some(second)) if !second.is_uppercase() => first
            .to_lowercase()
            .chain(meaning.chars().skip(1))
            .collect(),
        _ => meaning.to_owned(),
    }
}

/// The path of `file` in its crate's folder.
fn in_crate<'a>(tree: &Tree, file: &'a File) -> Option<&'a Path> {
    let dir = tree.packages.get(file.package.as_deref()?)?;
    let dir = dir.strip_prefix(&tree.root).unwrap_or(dir);
    file.rel.strip_prefix(dir).ok()
}

/// Whether `path`, a path in a crate's folder, is in the part `part`: the
/// whole crate when `part` is empty, else the file or folder at `part`,
/// or the module file `part`.rs.
fn within(path: &Path, part: &Path) -> bool {
    part.as_os_str().is_empty() || path.starts_with(part) || path == part.with_extension("rs")
}

/// Every words item that code outside tests names, anywhere in the tree,
/// as the words.rs it is in and its name.
fn uses(tree: &Tree) -> BTreeSet<(PathBuf, String)> {
    let mut used = BTreeSet::new();
    for file in tree.files.iter().filter(|f| !f.test) {
        for p in file.scan.paths.iter().filter(|p| !p.test) {
            let module = inner(&file.module, &p.module);
            if let Some(words) = tree.resolve_words(&module, &p.prefix) {
                used.insert((words, p.name.clone()));
            }
        }
    }
    used
}

/// The texts of the words constants of the covered crates that read as
/// words, each with the crates whose words.rs hold it and the path a test
/// should name instead: `words::NAME`.
fn constants(
    tree: &Tree,
    in_scope: &dyn Fn(&File) -> bool,
) -> BTreeMap<String, Vec<(String, String)>> {
    let mut out: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for file in tree
        .files
        .iter()
        .filter(|f| f.is_words() && !f.test && in_scope(f))
    {
        for l in file.scan.literals.iter().filter(|l| !l.test) {
            let Some(item) = l.item.and_then(|i| file.scan.items.get(i)) else {
                continue;
            };
            if item.kind != ItemKind::Const && item.kind != ItemKind::Static {
                continue;
            }
            let text = lex::value(&l.source);
            if rules::reads_as_words(&lex::without_escapes(&l.source)) {
                out.entry(text).or_default().push((
                    file.package.clone().unwrap_or_default(),
                    format!("words::{} in {}", item.name, file.rel.display()),
                ));
            }
        }
    }
    out
}

/// Rule 1, over a file that is neither a words.rs nor a test.
fn outside(file: &File, findings: &mut Vec<Finding>) {
    for l in file
        .scan
        .literals
        .iter()
        .filter(|l| !l.test && l.passed_over.is_none())
    {
        if rules::reads_as_words(&lex::without_escapes(&l.source)) {
            findings.push(Finding {
                path: file.rel.clone(),
                line: l.line,
                rule: Rule::Outside,
                message: format!(
                    "{} reads as words. Move it into the words.rs beside this code and name it as words::NAME, or, when no person reads it, end its line with `// not on screen: <why>`.",
                    shown(&l.source)
                ),
            });
        }
    }
}

/// Rules 2 to 5 and 7, over a words.rs.
fn words_file(
    tree: &Tree,
    file: &File,
    used: &BTreeSet<(PathBuf, String)>,
    forbidden: &[Forbidden],
    findings: &mut Vec<Finding>,
) {
    let at = |line, rule, message| Finding {
        path: file.rel.clone(),
        line,
        rule,
        message,
    };
    if !file.scan.module_comment {
        findings.push(at(
            1,
            Rule::NoDoc,
            "this words.rs has no module comment. Start it with `//!` lines that name the screens or commands its words cover.".to_owned(),
        ));
    }
    let full = tree.root.join(&file.rel);
    for item in file.scan.items.iter().filter(|i| !i.test) {
        if !item.doc {
            findings.push(at(
                item.line,
                Rule::NoDoc,
                format!(
                    "words::{} has no doc comment. Say in `///` lines what the text is for and where it shows.",
                    item.name
                ),
            ));
        }
        if item.public && !used.contains(&(full.clone(), item.name.clone())) {
            findings.push(at(
                item.line,
                Rule::Unused,
                format!(
                    "no code outside tests names words::{}. Use it through words::{}, or remove it.",
                    item.name, item.name
                ),
            ));
        }
    }
    for l in file
        .scan
        .literals
        .iter()
        .filter(|l| !l.test && l.passed_over != Some(crate::scan::PassedOver::Attribute))
    {
        let whose = whose(file, l);
        let text = lex::value(&l.source);
        if let Some(p) = rules::unnamed_placeholder(&text) {
            findings.push(at(
                l.line,
                Rule::Unnamed,
                format!(
                    "{whose} holds the placeholder `{p}`. Name what goes there, as `{{n}}` or `{{key}}`, so a person editing the text sees what goes where."
                ),
            ));
        }
        if lex::has_line_break(&l.source) {
            findings.push(at(
                l.line,
                Rule::LineBreak,
                format!(
                    "{whose} holds a line break. Keep a text on one line of the source and let the screen wrap it; a text of several lines is an array of lines."
                ),
            ));
        }
        for row in forbidden
            .iter()
            .filter(|row| rules::holds_phrase(&text, &row.word))
        {
            findings.push(at(
                l.line,
                Rule::Forbidden,
                format!(
                    "{whose} says \"{}\". Write {} instead ({}).",
                    row.word, row.instead, row.source
                ),
            ));
        }
    }
}

/// Rule 6, over the tests of a covered crate: a test repeats a text only
/// of a crate in `reach`, the crates its own crate can name. The message
/// of an `expect` compares against nothing, so it repeats no text.
fn repeated(
    file: &File,
    constants: &BTreeMap<String, Vec<(String, String)>>,
    reach: &BTreeSet<String>,
    findings: &mut Vec<Finding>,
) {
    let compared = |l: &&crate::scan::Literal| {
        l.test && l.passed_over != Some(crate::scan::PassedOver::Expect)
    };
    for l in file.scan.literals.iter().filter(compared) {
        let found = constants.get(&lex::value(&l.source)).and_then(|items| {
            items
                .iter()
                .find(|(package, _)| reach.contains(package))
                .map(|(_, item)| item)
        });
        if let Some(item) = found {
            findings.push(Finding {
                path: file.rel.clone(),
                line: l.line,
                rule: Rule::Repeated,
                message: format!(
                    "this test repeats the text of {item}. Compare against the words item instead, so that a rewording moves only the snapshots and baselines."
                ),
            });
        }
    }
}

/// How a message names the text a literal belongs to.
fn whose(file: &File, l: &Literal) -> String {
    match l.item.and_then(|i| file.scan.items.get(i)) {
        Some(item) => format!("the text of words::{}", item.name),
        None => format!("the text {}", shown(&l.source)),
    }
}

/// A literal as a message quotes it, cut short past 60 characters.
fn shown(source: &str) -> String {
    let mut chars = source.chars();
    let head: String = chars.by_ref().take(60).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}
