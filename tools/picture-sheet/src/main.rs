//! `picture-sheet --base REV [--head REV] [--notes FILE] [--out DIR]
//! [--title TEXT] [--root DIR] [--only SOURCES] [--changed]`: writes the picture sheet
//! of every baseline that an unapproved list names, and of every baseline
//! that moved or was added between BASE and HEAD, to DIR/index.html. The
//! pictures go under DIR/img/ and the list of files to publish in
//! DIR/files.json. HEAD is `HEAD` by default, DIR is `target/picture-sheet`,
//! and ROOT, the checkout git reads, is the current folder. SOURCES is a
//! comma-separated list of `tier1`, `tier2`, `render`, `specimens`,
//! `tier3`, `screens` and `snapshots`, and the sheet holds every source
//! without it. `--changed` leaves out the baselines that only an unapproved
//! list names, so the sheet holds the moved and added ones. The tool warns of
//! each list row that names no baseline, and of each store that BASE
//! declares and HEAD does not. It refuses a HEAD whose stores and
//! unapproved lists do not match ([`vtium_unapproved::stores`]).
//!
//! `picture-sheet --apply FILE [--root DIR]` takes the rows the sheet's
//! page wrote into FILE, `LIST<TAB>NAME` each, off their unapproved lists
//! in ROOT's working tree, and warns of each row its list does not hold.
//!
//! `picture-sheet --words-check --base REV [--head REV] [--words CSV]
//! [--seed N] [--out DIR] [--root DIR]`: sorts every baseline that moved
//! between BASE and HEAD by whether it moved only by the texts of CSV, the
//! file of a bulk rewording, with its layout whole, and writes the
//! approvals file of those that did, a report of the rest and a seeded
//! sample of them to DIR, `target/words-review` by default. It applies
//! nothing. `make words-review` runs it.
//!
//! `picture-sheet --layout-rules [--root DIR]`: checks every text
//! baseline of a TUI's screens in ROOT's working tree against the
//! layout rules of every screen, and the list of the breaks that wait,
//! `tools/picture-sheet/layout-exempt.tsv` ([`vtium_picture_sheet::rules`]).
//! It prints each failure and exits 1 when it finds one. The crate's test
//! `layout_rules` runs the same check.
//!
//! The tool exits 2 when it cannot do what it is asked. `make
//! picture-sheet` runs it.

use std::path::PathBuf;
use std::process::ExitCode;

use vtium_picture_sheet::{Change, Options, Source, Today, rewording, rules};

const USAGE: &str = "usage: picture-sheet --base REV [--head REV] [--notes FILE] [--out DIR] [--title TEXT] [--root DIR] [--only tier1,tier2,render,specimens,tier3,screens,snapshots] [--changed]\n       picture-sheet --apply FILE [--root DIR]\n       picture-sheet --words-check --base REV [--head REV] [--words CSV] [--seed N] [--out DIR] [--root DIR]\n       picture-sheet --layout-rules [--root DIR]";

fn main() -> ExitCode {
    let mut options = Options {
        root: PathBuf::from("."),
        base: String::new(),
        head: "HEAD".to_string(),
        notes: None,
        title: "Picture sheet".to_string(),
        only: Vec::new(),
        changed: false,
    };
    let mut out = None;
    let mut approvals = None;
    let mut words_check = false;
    let mut layout_rules = false;
    let mut words = None;
    let mut seed = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--changed" {
            options.changed = true;
            continue;
        }
        if arg == "--words-check" {
            words_check = true;
            continue;
        }
        if arg == "--layout-rules" {
            layout_rules = true;
            continue;
        }
        let Some(value) = args.next() else {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        };
        match arg.as_str() {
            "--base" => options.base = value,
            "--head" => options.head = value,
            "--notes" => options.notes = Some(PathBuf::from(value)),
            "--out" => out = Some(PathBuf::from(value)),
            "--words" => words = Some(PathBuf::from(value)),
            "--seed" => match value.parse() {
                Ok(n) => seed = Some(n),
                Err(_) => {
                    eprintln!("picture-sheet: --seed takes a whole number\n{USAGE}");
                    return ExitCode::from(2);
                }
            },
            "--title" => options.title = value,
            "--root" => options.root = PathBuf::from(value),
            "--apply" => approvals = Some(PathBuf::from(value)),
            "--only" => {
                for name in value.split(',').filter(|n| !n.is_empty()) {
                    match Source::parse(name) {
                        Ok(source) => options.only.push(source),
                        Err(e) => {
                            eprintln!("picture-sheet: {e}\n{USAGE}");
                            return ExitCode::from(2);
                        }
                    }
                }
            }
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    if let Some(file) = approvals {
        return apply(&options.root, &file);
    }
    if layout_rules {
        return layout(&options.root);
    }
    if options.base.is_empty() || options.head.is_empty() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    if words_check {
        let review = rewording::Options {
            root: options.root,
            base: options.base,
            head: options.head,
            words,
            seed,
        };
        let out = out.unwrap_or_else(|| PathBuf::from("target/words-review"));
        return words_review(&review, &out);
    }
    let out = out.unwrap_or_else(|| PathBuf::from("target/picture-sheet"));
    let sheet = match vtium_picture_sheet::gather(&options) {
        Ok(sheet) => sheet,
        Err(e) => {
            eprintln!("picture-sheet: {e}");
            return ExitCode::from(2);
        }
    };
    let written = match vtium_picture_sheet::write(&sheet, &out) {
        Ok(written) => written,
        Err(e) => {
            eprintln!("picture-sheet: {e}");
            return ExitCode::from(2);
        }
    };
    for row in &sheet.missing {
        eprintln!("picture-sheet: warning: {row} names no baseline at the head commit");
    }
    for store in &sheet.left {
        eprintln!("picture-sheet: warning: this store is gone at the head commit: {store}");
    }
    for card in &sheet.cards {
        if let Today::Missing(file) = &card.today {
            eprintln!(
                "picture-sheet: warning: {} is not held against today's drawing, which {file} would hold; run make tier2",
                card.path
            );
        }
    }
    let count = |change| sheet.cards.iter().filter(|c| c.change == change).count();
    let unapproved = sheet
        .cards
        .iter()
        .filter(|c| c.unapproved.is_some())
        .count();
    println!(
        "picture-sheet: {} cards, {} moved, {} new and {} only on an unapproved list, {unapproved} of them unapproved",
        sheet.cards.len(),
        count(Change::Moved),
        count(Change::Added),
        count(Change::Listed),
    );
    if let Some((_, index)) = written.files.first() {
        println!("picture-sheet: wrote {}", index.display());
        println!(
            "picture-sheet: {} files to publish are listed in {}",
            written.files.len(),
            index.with_file_name("files.json").display()
        );
    }
    ExitCode::SUCCESS
}

/// Checks the text baselines under `root` against the layout rules, and
/// prints each failure. A tree with no such baseline fails, because then the
/// check read nothing.
fn layout(root: &std::path::Path) -> ExitCode {
    if rules::baselines(root).is_ok_and(|found| found.is_empty()) {
        eprintln!(
            "picture-sheet: {} declares no text baseline of a screen",
            root.display()
        );
        return ExitCode::from(2);
    }
    match rules::check(root) {
        Ok(failures) if failures.is_empty() => {
            println!("picture-sheet: every screen keeps the layout rules");
            ExitCode::SUCCESS
        }
        Ok(failures) => {
            for line in &failures {
                eprintln!("{line}");
            }
            eprintln!(
                "picture-sheet: {} breaks of the layout rules",
                failures.len()
            );
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("picture-sheet: {e}");
            ExitCode::from(2)
        }
    }
}

/// Takes the rows `file` names off their lists under `root`.
fn apply(root: &std::path::Path, file: &std::path::Path) -> ExitCode {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("picture-sheet: cannot read {}: {e}", file.display());
            return ExitCode::from(2);
        }
    };
    let applied = match vtium_picture_sheet::apply::apply(root, &text) {
        Ok(applied) => applied,
        Err(e) => {
            eprintln!("picture-sheet: {e}");
            return ExitCode::from(2);
        }
    };
    for row in &applied.absent {
        eprintln!("picture-sheet: warning: the list holds no row {row}");
    }
    let rows: usize = applied.removed.values().map(Vec::len).sum();
    println!(
        "picture-sheet: took {rows} approved rows off {} unapproved lists",
        applied.removed.len()
    );
    for (list, names) in &applied.removed {
        println!("{list}: {}", names.join(", "));
    }
    ExitCode::SUCCESS
}

/// Sorts the baselines that moved between the two commits by the words
/// check, writes its files into `out`, and prints the summary.
fn words_review(options: &rewording::Options, out: &std::path::Path) -> ExitCode {
    let review = match rewording::gather(options) {
        Ok(review) => review,
        Err(e) => {
            eprintln!("picture-sheet: {e}");
            return ExitCode::from(2);
        }
    };
    let written = match rewording::write(&review, out) {
        Ok(written) => written,
        Err(e) => {
            eprintln!("picture-sheet: {e}");
            return ExitCode::from(2);
        }
    };
    for line in rewording::summary(&review) {
        println!("picture-sheet: {line}");
    }
    for path in written {
        println!("picture-sheet: wrote {}", path.display());
    }
    ExitCode::SUCCESS
}
