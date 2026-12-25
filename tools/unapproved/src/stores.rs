//! The stores of baselines, as the files named `baseline-stores.conf`
//! declare them. A store is one set of saved expected results, such as
//! tier 2's screens or a crate's snapshots, with one unapproved list. The
//! picture sheet reads the declarations to find and name each baseline, and
//! `make bless` reads the step that writes a store's baselines again.
//!
//! Each owner of stores declares them in a file of its own:
//! `tools/baseline-stores.conf` holds the stores of vtium's tools and
//! crates, and a program that has its own repository, or will have one,
//! keeps its file in its own folder. The tools find every file of that
//! name in the tree, so neither names a store in its code, and a program's
//! stores leave with its folder.
//!
//! A store is on record twice, as a section of a declaration and as an
//! `unapproved.tsv` in the tree, and [`Stores::checked`] holds each record
//! to the other. So a store that vanishes by mistake is an error: a
//! declared store whose list or whose baselines are gone, and a list that
//! no declaration names. A store that somebody removes on purpose takes
//! its section with it, or its owner's whole folder with the declaration
//! inside. [`Stores::left`] names the stores that went between two commits,
//! which the picture sheet shows, so the maintainer sees each removal.
//!
//! The format: a line that starts with `#` is a comment, a `[NAME]` line
//! starts the store NAME, and each other line is `KEY = VALUE`.
//!
//! | Key | Value |
//! |---|---|
//! | `source` | `tier1`, `tier2`, `render`, `specimens`, `tier3`, `screens` or `snapshots`: the sheet's group, and what its `--only` takes |
//! | `kind` | `image`, `screen` (text screens of a TUI, which the sheet draws) or `text` |
//! | `baselines` | the patterns of the baselines' paths, with a space between two: `*` stands for any run of characters inside one name, and a `**` folder for any number of folders |
//! | `list` | the path of the store's unapproved list |
//! | `key` | how a row of the list names a baseline: `name`, `path`, `profile` or `case` ([`Key`]) |
//! | `today` | the folder where the store's last run wrote today's drawings as `KEY.ppm`, for a store that has one |
//! | `write` | how the baselines are written again: `tests`, `make`, `transcripts` or `nothing` ([`Step`]) |
//! | `rows` | `bless` where `make bless` lists each baseline it moved, because the store's own step lists none |
//! | `asked` | why `make bless` runs the store only when `STORES=` names it |
//!
//! With `write = tests`, the key `package` names the package whose tests
//! write the baselines, `binary` and `test` narrow them to one test binary
//! and to the tests whose names hold a word, and `with` names the packages
//! to build beside them, which must be members of the same workspace. With
//! `write = make`, `targets` names the make targets. `make` and
//! `transcripts` take `build`, the build the step runs in. With
//! `write = nothing`, `how` says how the baselines change.
//!
//! A line `book = FOLDER` before the first store names a folder of
//! Markdown chapters whose fenced `text` blocks show screens, which the
//! review of a bulk rewording reads.
//!
//! References:
//! - ADR-1503 D11: baselines and unapproved baselines, in standard testing
//!   terms; each store's list is a file named `unapproved.tsv`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use crate::{Error, FILE};

/// The name of every file that declares stores.
pub const DECLARATION: &str = "baseline-stores.conf";

/// Where a baseline comes from. The picture sheet's groups follow this
/// order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// Tier 1's state baselines and scenario transcripts.
    Tier1,
    Tier2,
    /// vtium-render's picture tests.
    Render,
    Specimens,
    Tier3,
    /// A TUI's screens, and the screen baselines of its acceptance test
    /// cases.
    Screens,
    /// The snapshots that a crate's tests compare.
    Snapshots,
}

impl Source {
    /// The source that `name` names, as a declaration and the sheet's
    /// `--only` give it.
    pub fn parse(name: &str) -> Result<Source, String> {
        Ok(match name {
            "tier1" => Source::Tier1,
            "tier2" => Source::Tier2,
            "render" => Source::Render,
            "specimens" => Source::Specimens,
            "tier3" => Source::Tier3,
            "screens" => Source::Screens,
            "snapshots" => Source::Snapshots,
            _ => {
                return Err(format!(
                    "{name} is not tier1, tier2, render, specimens, tier3, screens or snapshots"
                ));
            }
        })
    }
}

/// How a store's baselines are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A PPM or PNG picture, shown as it is.
    Image,
    /// Text screens of a TUI, each drawn by vtium's renderer.
    Screen,
    /// Text shown as it is, such as tier 1's state dumps.
    Text,
}

/// How an unapproved list's row names a baseline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// `name`: the file's name without its extension.
    Stem,
    /// `path`: the path under the store's root without its extension, as
    /// tier 3's `VARIANT/SCREEN`.
    Below,
    /// `profile`: the last folder's name, as the specimens' profile. The
    /// row stands for every file in that folder.
    Profile,
    /// `case`: the path under the store's first folder below its root,
    /// without its extension: a test case's id, as tier 1's `VIEW/ID`
    /// baselines of the test cases name it, so one row names the test case
    /// in each view.
    Case,
}

/// How a store's baselines are written again from vtium's output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// `tests`: tests that write the store's baselines when
    /// `VTIUM_CONFIG_BLESS` is set, those of `package`, narrowed to the
    /// test binary `binary` and to the tests whose names hold `test`.
    /// `with` names the packages the tests need built beside them. Every
    /// store of this kind runs in one cargo-nextest run, which builds each
    /// test binary once.
    Tests {
        package: String,
        binary: Option<String>,
        test: Option<String>,
        with: Vec<String>,
    },
    /// `make`: make targets, run one after another. Stores whose steps
    /// share the build `build` run one after another, after the stores
    /// before them.
    Make { build: String, targets: Vec<String> },
    /// `transcripts`: `make conformance-scenarios-write` for each
    /// behaviour scenario of tier 1 that has no transcript yet, in the
    /// build `build`.
    Transcripts { build: String },
    /// `nothing`: no tool writes the store's baselines. The text says how
    /// they change.
    None(String),
}

/// One store of baselines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Store {
    /// The name that `make bless STORES=` gives.
    pub name: String,
    pub source: Source,
    pub kind: Kind,
    /// The patterns of its baselines' paths, from the root of the tree.
    pub baselines: Vec<String>,
    /// The path of its unapproved list.
    pub list: String,
    pub key: Key,
    /// The folder where the store's last run wrote what it draws today for
    /// its baselines, as `KEY.ppm`; none for a store that no run redraws
    /// into a folder.
    pub today: Option<String>,
    pub step: Step,
    /// Whether `make bless` lists each baseline it moved, because the
    /// store's own step lists none.
    pub bless_lists: bool,
    /// Why `make bless` runs the store only when `STORES=` names it, when
    /// its step needs the network, a GPU or a virtual machine.
    pub asked: Option<String>,
    /// The file that declares the store.
    declared: String,
}

impl Store {
    /// Whether `path` is one of this store's baselines. A specimens'
    /// collage only gathers its profile's screens, so it is none.
    pub fn holds(&self, path: &str) -> bool {
        let file = path.rsplit('/').next().unwrap_or(path);
        self.baselines.iter().any(|p| glob(p, path)) && !file.contains("collage")
    }

    /// Whether `path` lies where the store's baselines are, its list
    /// aside: a baseline, or a file beside the baselines, such as the maps
    /// that a walk's test writes beside its snapshots.
    pub fn has(&self, path: &str) -> bool {
        path != self.list && self.baselines.iter().any(|p| path.starts_with(literal(p)))
    }

    /// The folder the store's names start from: the deepest folder that
    /// every pattern starts with, ended by a slash.
    pub fn root(&self) -> &str {
        let mut root = self.baselines.first().map_or("", |p| literal(p));
        for pattern in &self.baselines {
            while !pattern.starts_with(root) {
                root = root.get(..root.len().saturating_sub(1)).unwrap_or("");
            }
        }
        root.rfind('/')
            .and_then(|slash| root.get(..=slash))
            .unwrap_or("")
    }

    /// The name that a row of the list gives the baseline at `path`.
    pub fn key_of(&self, path: &str) -> String {
        let rest = path.strip_prefix(self.root()).unwrap_or(path);
        let (dir, file) = rest.rsplit_once('/').unwrap_or(("", rest));
        let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        let below = |dir: &str| match dir {
            "" => stem.to_owned(),
            dir => format!("{dir}/{stem}"),
        };
        match self.key {
            Key::Stem => stem.to_owned(),
            Key::Below => below(dir),
            Key::Profile => dir.rsplit('/').next().unwrap_or("").to_owned(),
            Key::Case => below(dir.split_once('/').map_or("", |(_, below)| below)),
        }
    }

    /// The row that `make bless` adds to the store's list once the file at
    /// `path` moved: none where the store's own step lists its baselines,
    /// and for a file that no row stands for.
    pub fn row_of(&self, path: &str) -> Option<String> {
        let stands = self.holds(path) || (self.key == Key::Profile && self.has(path));
        (self.bless_lists && stands)
            .then(|| self.key_of(path))
            .filter(|key| !key.is_empty())
    }

    /// The build the store's step runs in: stores of one build run one
    /// after another, and builds run side by side.
    pub fn build(&self) -> Option<&str> {
        match &self.step {
            Step::Tests { .. } => Some("tests"),
            Step::Make { build, .. } | Step::Transcripts { build } => Some(build),
            Step::None(_) => None,
        }
    }
}

/// The part of `pattern` before its first `*`.
fn literal(pattern: &str) -> &str {
    pattern.split('*').next().unwrap_or("")
}

/// The stores that one tree declares, in the order of the files that
/// declare them and of the sections in each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stores {
    pub stores: Vec<Store>,
    /// The folders of Markdown chapters whose `text` blocks show screens.
    pub books: Vec<String>,
    /// The tree's files, sorted.
    files: Vec<String>,
}

impl Stores {
    /// The stores that a tree of the files `files` declares, whose text
    /// `read` gives. It holds nothing to the tree: [`Stores::checked`]
    /// does.
    pub fn read(
        mut files: Vec<String>,
        read: impl Fn(&str) -> Result<String, Error>,
    ) -> Result<Stores, Error> {
        files.sort();
        let mut stores = Stores::default();
        for file in &files {
            if file_name(file) == DECLARATION {
                parse(file, &read(file)?, &mut stores)?;
            }
        }
        stores.files = files;
        Ok(stores)
    }

    /// The stores of the working tree at `root`, a git checkout, held to
    /// the tree: every file that git tracks or would add, and that is
    /// there.
    pub fn in_tree(root: &Path) -> Result<Stores, Error> {
        let fail = |what: String| Error(format!("{}: {what}", root.display()));
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["ls-files", "-z", "--cached", "--others"])
            .arg("--exclude-standard")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .map_err(|e| fail(format!("cannot run git: {e}")))?;
        if !out.status.success() {
            return Err(fail(format!(
                "git ls-files failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        let files: BTreeSet<String> = String::from_utf8_lossy(&out.stdout)
            .split('\0')
            .filter(|f| !f.is_empty() && root.join(f).is_file())
            .map(str::to_owned)
            .collect();
        Stores::read(files.into_iter().collect(), |file| {
            std::fs::read_to_string(root.join(file)).map_err(|e| fail(format!("{file}: {e}")))
        })?
        .checked()
    }

    /// The stores, once the tree holds what they declare and they declare
    /// what the tree holds. An error names each fault: a name or a list
    /// that two stores share, a declared store whose list or whose
    /// baselines are gone, a list that no store names, and a baseline that
    /// no store has.
    pub fn checked(self) -> Result<Stores, Error> {
        let mut faults = Vec::new();
        let has = |path: &str| {
            self.files
                .binary_search_by(|f| f.as_str().cmp(path))
                .is_ok()
        };
        for (n, s) in self.stores.iter().enumerate() {
            for t in self.stores.iter().take(n) {
                if t.name == s.name || t.list == s.list {
                    faults.push(format!(
                        "{}: the store {} shares its name or its list with the store {} of {}.",
                        s.declared, s.name, t.name, t.declared
                    ));
                }
            }
            let gone = if !has(&s.list) {
                format!("its list {} is gone", s.list)
            } else if !self.files.iter().any(|f| s.holds(f)) {
                format!("no baseline matches {}", s.baselines.join(" "))
            } else {
                continue;
            };
            faults.push(format!(
                "{}: the store {} is declared, and {gone}. Put the store back, or take its section out as well if it was removed on purpose.",
                s.declared, s.name
            ));
        }
        // how many baselines with no store each folder holds
        let mut loose: BTreeMap<&str, usize> = BTreeMap::new();
        for file in &self.files {
            if file_name(file) == FILE && !self.stores.iter().any(|s| s.list == *file) {
                faults.push(format!(
                    "{file} is the list of no declared store. Declare its store in a file named {DECLARATION}, or put back the declaration that held it."
                ));
            } else if in_baselines(file) && !self.stores.iter().any(|s| s.has(file)) {
                let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
                *loose.entry(folder).or_default() += 1;
            }
        }
        for (folder, held) in loose {
            faults.push(format!(
                "{folder} holds baselines of no declared store, {held} in all. Declare their store in a file named {DECLARATION}."
            ));
        }
        if faults.is_empty() {
            Ok(self)
        } else {
            Err(Error(faults.join("\n")))
        }
    }

    /// The tree's files, sorted.
    pub fn files(&self) -> &[String] {
        &self.files
    }

    /// The store that holds the baseline `path`, if any.
    pub fn store_of(&self, path: &str) -> Option<&Store> {
        self.stores.iter().find(|s| s.holds(path))
    }

    /// The store named `name`.
    pub fn named(&self, name: &str) -> Option<&Store> {
        self.stores.iter().find(|s| s.name == name)
    }

    /// Each of these stores whose list no store of the later tree `later`
    /// has, with how many baselines it held.
    pub fn left(&self, later: &Stores) -> Vec<(&Store, usize)> {
        self.stores
            .iter()
            .filter(|s| !later.stores.iter().any(|l| l.list == s.list))
            .map(|s| (s, self.files.iter().filter(|f| s.holds(f)).count()))
            .collect()
    }
}

/// The last name of `path`.
fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Whether `path` looks like a baseline: a picture or a text in a folder
/// named `baselines` or `snapshots`.
fn in_baselines(path: &str) -> bool {
    let folder = |name: &str| name == "baselines" || name == "snapshots";
    let file = file_name(path);
    let named = [".txt", ".png", ".ppm"]
        .iter()
        .any(|end| file.ends_with(end));
    named && path.split('/').any(folder)
}

/// One `[NAME]` section while it is read: its keys that no field has taken
/// yet, each with its line.
struct Section<'a> {
    file: &'a str,
    line: usize,
    name: &'a str,
    keys: Vec<(&'a str, &'a str, usize)>,
}

impl Section<'_> {
    fn fault(&self, what: &str) -> Error {
        Error(format!(
            "{}:{}: the store {}: {what}",
            self.file, self.line, self.name
        ))
    }

    /// Takes the value of `key` out of the section, where it is given.
    fn take(&mut self, key: &str) -> Option<String> {
        let at = self.keys.iter().position(|(k, _, _)| *k == key)?;
        Some(self.keys.remove(at).1.to_owned())
    }

    fn need(&mut self, key: &str) -> Result<String, Error> {
        self.take(key)
            .ok_or_else(|| self.fault(&format!("it has no line {key} = VALUE.")))
    }

    fn words(&mut self, key: &str) -> Option<Vec<String>> {
        Some(
            self.take(key)?
                .split_whitespace()
                .map(str::to_owned)
                .collect(),
        )
    }

    fn store(mut self) -> Result<Store, Error> {
        let source = self.need("source")?;
        let source = Source::parse(&source).map_err(|e| self.fault(&e))?;
        let kind = match self.need("kind")?.as_str() {
            "image" => Kind::Image,
            "screen" => Kind::Screen,
            "text" => Kind::Text,
            other => return Err(self.fault(&format!("{other} is not image, screen or text"))),
        };
        let key = match self.need("key")?.as_str() {
            "name" => Key::Stem,
            "path" => Key::Below,
            "profile" => Key::Profile,
            "case" => Key::Case,
            other => {
                return Err(self.fault(&format!("{other} is not name, path, profile or case")));
            }
        };
        let step = match self.need("write")?.as_str() {
            "tests" => Step::Tests {
                package: self.need("package")?,
                binary: self.take("binary"),
                test: self.take("test"),
                with: self.words("with").unwrap_or_default(),
            },
            "make" => Step::Make {
                build: self.need("build")?,
                targets: self
                    .words("targets")
                    .ok_or_else(|| self.fault("it has no line targets = VALUE."))?,
            },
            "transcripts" => Step::Transcripts {
                build: self.need("build")?,
            },
            "nothing" => Step::None(self.need("how")?),
            other => {
                return Err(self.fault(&format!(
                    "{other} is not tests, make, transcripts or nothing"
                )));
            }
        };
        let bless_lists = match self.take("rows").as_deref() {
            None => false,
            Some("bless") => true,
            Some(other) => {
                return Err(self.fault(&format!("rows is bless or left out, not {other}")));
            }
        };
        let baselines = self.need("baselines")?;
        let store = Store {
            name: self.name.to_owned(),
            source,
            kind,
            baselines: baselines.split_whitespace().map(str::to_owned).collect(),
            list: self.need("list")?,
            key,
            today: self.take("today"),
            step,
            bless_lists,
            asked: self.take("asked"),
            declared: self.file.to_owned(),
        };
        if file_name(&store.list) != FILE {
            return Err(self.fault(&format!("its list is not a file named {FILE}")));
        }
        match self.keys.first() {
            None => Ok(store),
            Some((key, _, line)) => Err(Error(format!(
                "{}:{line}: the store {} takes no key {key} here, or gives it twice.",
                self.file, self.name
            ))),
        }
    }
}

/// Reads the declaration `text` of the file `file` into `stores`.
fn parse(file: &str, text: &str, stores: &mut Stores) -> Result<(), Error> {
    let mut open: Option<Section<'_>> = None;
    for (n, line) in text.lines().enumerate() {
        let (line, n) = (line.trim(), n + 1);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            if let Some(done) = open.take() {
                stores.stores.push(done.store()?);
            }
            open = Some(Section {
                file,
                line: n,
                name: name.trim(),
                keys: Vec::new(),
            });
            continue;
        }
        let pair = line
            .split_once('=')
            .map(|(k, v)| (k.trim(), v.trim()))
            .filter(|(_, v)| !v.is_empty());
        match (pair, &mut open) {
            (Some((key, value)), Some(section)) => section.keys.push((key, value, n)),
            (Some(("book", folder)), None) => stores.books.push(folder.to_owned()),
            _ => {
                return Err(Error(format!(
                    "{file}:{n}: this line is no [STORE], no KEY = VALUE of a store, and no book = FOLDER before the first store."
                )));
            }
        }
    }
    if let Some(done) = open {
        stores.stores.push(done.store()?);
    }
    Ok(())
}

/// Whether `path` matches `pattern`, folder by folder: `*` stands for any
/// run of characters inside one name, and a `**` folder for any number of
/// folders, none included.
pub fn glob(pattern: &str, path: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    match_parts(&pattern, &path)
}

fn match_parts(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => {
            (0..=path.len()).any(|skip| path.get(skip..).is_some_and(|p| match_parts(rest, p)))
        }
        Some((first, rest)) => match path.split_first() {
            Some((name, path_rest)) => match_name(first, name) && match_parts(rest, path_rest),
            None => false,
        },
    }
}

/// Whether one folder's or file's `name` matches `pattern`, where `*`
/// stands for any run of characters.
fn match_name(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or("");
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else {
        // no `*`: the whole name is the pattern
        return rest.is_empty();
    };
    for part in middle {
        match rest.split_once(part) {
            Some((_, after)) => rest = after,
            None => return false,
        }
    }
    rest.len() >= last.len() && rest.ends_with(last)
}

#[cfg(test)]
mod tests;
