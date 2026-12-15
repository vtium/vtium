//! Tier 1's pass over the test repository, `tools/testcases/`: each test
//! case's fixture written to a fresh terminal of the fixture's own size,
//! and the terminal's state judged against the test case's state baseline.
//!
//! Tier 1 draws nothing, so a test case's state is the same in every test
//! configuration: the display profile, the font, the look and the render
//! path change what is drawn, not the grid, the cursor or the replies.
//! Each test case is therefore replayed once, on the reference host, in
//! the screen and frame views, whose blocks carry the replies, and in the
//! display view when its baseline is kept.
//!
//! The baselines live in the test repository, under
//! `tools/testcases/baselines/tier1/`: one directory a view, each baseline
//! at its test case's id, as `screen/attributes/strike.txt`. The store's
//! own `unapproved.tsv` lists the test cases whose baselines wait for
//! review, in the form of tier 1's list. A difference from an unapproved
//! baseline is reported and fails nothing.
//!
//! References:
//! - ADR-1503 D11 decides that tier 1 writes each test case's fixture,
//!   draws nothing, and compares the grid, the cursor and the replies with
//!   the test case's state baseline.
//! - ADR-1503 D10 decides how a state baseline is reviewed before it judges.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::replay::{self, Input};
use crate::runner::{self, Verdict, unapproved};
use crate::view::View;

/// The command that writes test cases' baselines, which a missing
/// baseline's failure names.
pub const WRITE: &str = "make conformance-testcases-write IDS=";

/// The views every test case is judged in, each with the directory of its
/// baselines under the store's root.
pub const VIEWS: [(View, &str); 2] = [(View::Screen, "screen"), (View::Frame, "frame")];

/// The display view, which judges a test case only when the store keeps
/// its baseline. [`Store::write`] keeps one when the display view draws a
/// row in another order than the screen view holds it, as right-to-left
/// text draws.
#[cfg(feature = "bidi")]
pub const DISPLAY: (View, &str) = (View::Display, "display");

/// The reason [`Store::write`] gives a new baseline on the unapproved
/// list, with the day it was written.
pub fn recorded(date: &str) -> String {
    format!("recorded from vtium's output on {date}; its state baseline waits for D10's review")
}

/// One test case as tier 1 replays it: its id, its fixture's size, and the
/// fixture's bytes for a terminal of that size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub cols: usize,
    pub rows: usize,
    pub data: Vec<u8>,
}

impl Item {
    /// Every test case of the repository, in the order its `cases.list`
    /// gives, each placed at the top left of a terminal of its own size.
    pub fn repository() -> Vec<Item> {
        vtium_testcases::cases()
            .iter()
            .map(|c| Item {
                id: c.id.clone(),
                cols: c.size.cols,
                rows: c.size.rows,
                data: c.fixture.placed(0, 0),
            })
            .collect()
    }
}

/// A test case's outcome in one view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The output matches the baseline.
    Pass,
    /// The output differs from a baseline the unapproved list names, which
    /// judges nothing: how it differs.
    Unapproved(String),
    /// Why the test case fails the run.
    Fail(String),
}

/// The store of tier 1's state baselines in the test repository, with the
/// test cases they judge.
#[derive(Debug)]
pub struct Store {
    pub root: PathBuf,
    pub items: Vec<Item>,
}

impl Store {
    /// The store at `root` for `items`. Refuses an empty list, so a run
    /// that found no test case does not report a pass.
    pub fn open(root: &Path, items: Vec<Item>) -> Result<Self, String> {
        if items.is_empty() {
            return Err("the test repository holds no test case; refusing to report a pass".into());
        }
        Ok(Self {
            root: root.to_owned(),
            items,
        })
    }

    /// The baseline of `item` in the view whose baselines are in `dir`.
    pub fn path(&self, item: &Item, dir: &str) -> PathBuf {
        self.root.join(dir).join(format!("{}.txt", item.id))
    }

    /// The replay input of `item` in `view`: the fixture's bytes with no
    /// cut, so the replay prints one block, after the last byte.
    pub fn input(&self, item: &Item, view: View) -> Input {
        Input {
            view,
            cols: item.cols,
            rows: item.rows,
            data: item.data.clone(),
            cuts: Vec::new(),
            // a fixture of the test repository asks the host for no file;
            // this directory does not exist, so the host answers no request
            fixtures: self.root.join(format!("{}.files", item.id)),
        }
    }

    /// The store's unapproved list, each name checked to be a test case.
    pub fn unapproved(&self) -> Result<BTreeMap<String, String>, String> {
        let path = self.root.join(unapproved::FILE);
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let list = unapproved::parse(&text)?;
        for name in list.keys() {
            if !self.items.iter().any(|i| &i.id == name) {
                return Err(format!(
                    "{} names {name}, which is no test case of tools/testcases/cases/cases.list.",
                    path.display()
                ));
            }
        }
        Ok(list)
    }

    /// The baselines, the `.txt` files under the view directories `dirs`,
    /// whose test case the repository no longer holds. Other files, such as
    /// the copy kept while a defect is planted, are left alone.
    pub fn strays(&self, dirs: &[&str]) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for dir in dirs {
            let base = self.root.join(dir);
            let mut stack = vec![base.clone()];
            while let Some(at) = stack.pop() {
                let Ok(entries) = std::fs::read_dir(&at) else {
                    continue;
                };
                for path in entries.filter_map(|e| e.ok().map(|e| e.path())) {
                    if path.is_dir() {
                        stack.push(path);
                        continue;
                    }
                    let Some(id) = path
                        .strip_prefix(&base)
                        .ok()
                        .and_then(|p| p.to_str())
                        .and_then(|p| p.strip_suffix(".txt"))
                    else {
                        continue;
                    };
                    if !self.items.iter().any(|i| i.id == id) {
                        out.push(path);
                    }
                }
            }
        }
        out.sort();
        out
    }

    /// The baseline of `item` in the view whose baselines are in `dir`. A
    /// missing baseline's refusal names the command that writes it.
    pub fn baseline(&self, item: &Item, dir: &str) -> Result<String, String> {
        let path = self.path(item, dir);
        std::fs::read_to_string(&path).map_err(|e| {
            format!(
                "has no {dir} baseline ({}: {e}). Write it with `{WRITE}{}`, which lists it as unapproved.",
                path.display(),
                item.id
            )
        })
    }

    /// Replays `item` in `view` and judges the output against its baseline
    /// in `dir`. `reason` is the unapproved list's reason for `item`, when
    /// the list names it.
    pub fn judge(&self, item: &Item, view: View, dir: &str, reason: Option<&str>) -> Outcome {
        let baseline = match self.baseline(item, dir) {
            Ok(text) => text,
            Err(why) => return Outcome::Fail(why),
        };
        let got = replay::run(&self.input(item, view));
        match (runner::judge(&got, &baseline), reason) {
            (Verdict::Pass, _) => Outcome::Pass,
            (Verdict::Fail(why), Some(_)) => Outcome::Unapproved(why),
            (Verdict::Fail(why), None) => Outcome::Fail(why),
        }
    }

    /// Writes `item`'s baselines from vtium's output: the screen and frame
    /// views, and the display view when it draws a row in another order
    /// than the screen view holds it. A new baseline goes on the
    /// unapproved list with `reason`. An existing one is refused unless
    /// `replace`, which rewrites it in a baseline commit and leaves the
    /// list as it is. Returns the files written and whether the list
    /// gained the test case.
    pub fn write(
        &self,
        item: &Item,
        replace: bool,
        reason: &str,
    ) -> Result<(Vec<PathBuf>, bool), String> {
        let screen = self.path(item, VIEWS[0].1);
        if screen.exists() && !replace {
            return Err(format!(
                "{} exists. A baseline changes only in a baseline commit, written with REPLACE=1.",
                screen.display()
            ));
        }
        let mut views: Vec<(View, &str, String)> = Vec::new();
        for (view, dir) in VIEWS {
            let out = replay::run(&self.input(item, view))
                .map_err(|f| format!("{}: the replay exits {}: {}", item.id, f.code, f.message))?;
            views.push((view, dir, out));
        }
        #[cfg(feature = "bidi")]
        {
            let (view, dir) = DISPLAY;
            let out = replay::run(&self.input(item, view))
                .map_err(|f| format!("{}: the replay exits {}: {}", item.id, f.code, f.message))?;
            // each row's text, the spaces at its right end left out: the
            // display view draws a space for each blank cell that was
            // written, where the screen view trims them
            let rows = |text: &str| -> Vec<String> {
                text.lines()
                    .filter(|l| l.starts_with("row "))
                    .map(|l| l.strip_suffix('|').unwrap_or(l).trim_end().to_owned())
                    .collect()
            };
            let path = self.path(item, dir);
            if rows(&out) != rows(&views[0].2) {
                views.push((view, dir, out));
            } else if path.exists() {
                std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
        let mut written = Vec::new();
        for (_, dir, out) in &views {
            let path = self.path(item, dir);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            std::fs::write(&path, out).map_err(|e| format!("{}: {e}", path.display()))?;
            written.push(path);
        }
        let list = self.root.join(unapproved::FILE);
        let mut text = std::fs::read_to_string(&list).unwrap_or_default();
        let listed = unapproved::parse(&text)?;
        if replace || listed.contains_key(&item.id) {
            return Ok((written, false));
        }
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("{}\t{reason}\n", item.id));
        std::fs::write(&list, text).map_err(|e| format!("{}: {e}", list.display()))?;
        Ok((written, true))
    }
}
