//! `bless --date DATE [--reason TEXT] [STORE...]`, which `make bless`
//! runs: writes the baselines of every store again from vtium's output, in
//! one pass, and prints what moved in each store.
//!
//! Each store keeps an unapproved list, and its declaration in a file named
//! `baseline-stores.conf` ([`vtium_unapproved::stores`]) names the step
//! that writes its baselines: a test run with `VTIUM_CONFIG_BLESS` set, a
//! make target, or none. It stops before it runs anything when a declared
//! store is gone or a list has no declared store. With no STORE named, it runs every store
//! whose step needs no network, no GPU and no virtual machine. Those
//! stores, and the stores that no tool writes, are named at the end, each
//! with how its baselines change. The stores of one build run one after
//! another, and the builds run side by side.
//!
//! Before and after the steps it takes the state of the working tree, and
//! each file whose state differs moved. For a store whose step lists
//! nothing, such as a crate's snapshots, it lists each baseline that moved
//! and now differs from what git holds in the store's list, as unapproved since DATE, with `--reason`'s TEXT
//! or a reason of its own. It never takes a row off a list: a bless only
//! writes baselines and lists them, and the maintainer approves them.
//!
//! It prints, store by store, the files that moved and the rows its lists
//! gained, or one line when nothing moved, and then the files outside any
//! store that the run wrote. It exits 0 when every step ran to its end, 1
//! when a step failed or a list lost a row, and 2 when it cannot run.
//!
//! References:
//! - ADR-1503 D10: a baseline written from vtium's output waits for
//!   review, and its author never approves it.
//! - ADR-1503 D11: each store's unapproved list is a file named
//!   `unapproved.tsv`.

mod moved;
mod run;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use vtium_unapproved::List;
use vtium_unapproved::stores::{Step, Store, Stores};

const USAGE: &str = "usage: bless --date DATE [--reason TEXT] [STORE...]";

fn main() -> ExitCode {
    match bless() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("make bless: {e}");
            ExitCode::from(2)
        }
    }
}

/// The options: the day, the reason, and the stores named.
struct Options<'a> {
    date: String,
    reason: Option<String>,
    named: Vec<&'a Store>,
}

fn options<'a>(args: &[String], stores: &'a Stores) -> Result<Options<'a>, String> {
    let (mut date, mut reason) = (None, None);
    let mut named: Vec<&Store> = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--date" => date = args.next().cloned(),
            "--reason" => reason = args.next().cloned().filter(|r| !r.trim().is_empty()),
            name => match stores.named(name) {
                Some(s) if !named.iter().any(|n| std::ptr::eq(*n, s)) => named.push(s),
                Some(_) => {}
                None => {
                    let names: Vec<&str> = stores.stores.iter().map(|s| s.name.as_str()).collect();
                    return Err(format!(
                        "{name} names no store. The stores are {}.",
                        names.join(", ")
                    ));
                }
            },
        }
    }
    let date = date.ok_or_else(|| format!("--date names the day.\n{USAGE}"))?;
    Ok(Options {
        date,
        reason,
        named,
    })
}

/// The top of the git checkout that holds the current folder.
fn root() -> Result<PathBuf, String> {
    let out = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err("make bless runs in a git checkout of vtium".to_owned());
    }
    Ok(PathBuf::from(
        String::from_utf8_lossy(&out.stdout).trim().to_owned(),
    ))
}

/// The keys of the list `path` under `root`.
fn keys(root: &Path, path: &str) -> Result<BTreeSet<String>, String> {
    Ok(List::read_or_empty(root.join(path))?
        .keys()
        .map(str::to_owned)
        .collect())
}

#[expect(
    clippy::disallowed_methods,
    reason = "the run's wall time is printed for the person, and reaches no state of vtium"
)]
fn bless() -> Result<bool, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = root()?;
    let stores = Stores::in_tree(&root)?;
    let options = options(&args, &stores)?;
    let chosen: Vec<&Store> = if options.named.is_empty() {
        stores
            .stores
            .iter()
            .filter(|s| s.asked.is_none() && !matches!(s.step, Step::None(_)))
            .collect()
    } else {
        options.named.clone()
    };
    let before: Vec<BTreeSet<String>> = chosen
        .iter()
        .map(|s| keys(&root, &s.list))
        .collect::<Result<_, _>>()?;
    let tree = moved::Tree::take(&root)?;
    let logs = root.join("target/bless");
    std::fs::create_dir_all(&logs).map_err(|e| format!("cannot make {}: {e}", logs.display()))?;

    let start = std::time::Instant::now();
    let outcomes = run::run(&root, &logs, &chosen);
    let took = start.elapsed().as_secs();
    let now = moved::Tree::take(&root)?;
    let moved = tree.moved(&now);

    let reason = format!(
        "unapproved since {}: {}",
        options.date,
        options.reason.as_deref().unwrap_or(
            "make bless wrote it from vtium's output, and the maintainer has not reviewed it"
        )
    );
    let mut ok = true;
    let mut total = (0, 0);
    println!();
    for ((store, failed), before) in outcomes.iter().zip(&before) {
        if let Step::None(how) = &store.step {
            println!("{}: not run: {how}", store.name);
            continue;
        }
        let files: Vec<&String> = moved.iter().filter(|p| store.has(p)).collect();
        if store.bless_lists {
            let mut list = List::read_or_empty(root.join(&store.list))?;
            let mut added = false;
            for path in &files {
                // a baseline put back as git holds it is the approved one
                if let Some(key) = store.row_of(path)
                    && now.differs(path)
                {
                    added |= list.add(&key, &reason)?;
                }
            }
            if added {
                list.write()?;
            }
        }
        let after = keys(&root, &store.list)?;
        let gained: Vec<&String> = after.difference(before).collect();
        let lost: Vec<&String> = before.difference(&after).collect();
        total = (total.0 + files.len(), total.1 + gained.len());
        let mut line = match (files.len(), gained.len()) {
            (0, 0) => "nothing moved".to_owned(),
            (f, r) => format!(
                "{} moved, {} added to {}",
                count(f, "file", "files"),
                count(r, "row", "rows"),
                store.list
            ),
        };
        if let Some(why) = failed {
            ok = false;
            line = format!("FAILED, {why}; {line}");
        }
        println!("{}: {line}", store.name);
        for path in files {
            let gone = if root.join(path).exists() {
                ""
            } else {
                " (removed)"
            };
            println!("  {path}{gone}");
        }
        for key in gained {
            println!("  listed {key}");
        }
        if !lost.is_empty() {
            ok = false;
            let lost: Vec<&str> = lost.iter().map(|k| k.as_str()).collect();
            println!(
                "  FAILED: the list lost {}, and a bless never approves a baseline; put the rows back",
                lost.join(", ")
            );
        }
    }

    let other: Vec<&String> = moved
        .iter()
        .filter(|p| !stores.stores.iter().any(|s| s.has(p) || s.list == **p))
        .collect();
    if !other.is_empty() {
        println!("The run also wrote these files, outside any store:");
        for path in other {
            println!("  {path}");
        }
    }
    if options.named.is_empty() {
        for s in stores
            .stores
            .iter()
            .filter(|s| !chosen.iter().any(|c| std::ptr::eq(*c, *s)))
        {
            match (&s.step, &s.asked) {
                (Step::None(how), _) => println!("{}: not run: {how}", s.name),
                (_, Some(why)) => println!(
                    "{}: not run, because {why}. make bless STORES={} runs it.",
                    s.name, s.name
                ),
                _ => {}
            }
        }
    }
    println!(
        "make bless: {} in {} min {} s; {} moved, {} added",
        count(chosen.len(), "store", "stores"),
        took / 60,
        took % 60,
        count(total.0, "file", "files"),
        count(total.1, "row", "rows")
    );
    Ok(ok)
}

/// `n` with the noun's form for it.
fn count(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}
