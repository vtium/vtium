//! `vtium-strings check [--root DIR]`: runs the words check on the tree
//! at DIR, the current folder by default, prints each failure as
//! `path:line: kind: message`, and exits 1 when it finds any, 2 when it
//! cannot run, and 0 when the words pass. `make strings-check` runs it.
//!
//! `vtium-strings review [--root DIR] [--out FILE]`: writes the strings
//! review, a page of every words item of the tree at DIR, to FILE,
//! `target/strings-review/index.html` by default, and exits 2 when it
//! cannot. `make strings-review` runs it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: vtium-strings check [--root DIR]\n       vtium-strings review [--root DIR] [--out FILE]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = args.split_first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let mut root = PathBuf::from(".");
    let mut out = None;
    let mut rest = rest.iter();
    while let Some(arg) = rest.next() {
        match (command.as_str(), arg.as_str(), rest.next()) {
            (_, "--root", Some(dir)) => root = PathBuf::from(dir),
            ("review", "--out", Some(file)) => out = Some(PathBuf::from(file)),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let root = match root.canonicalize() {
        Ok(root) => root,
        Err(e) => {
            eprintln!("strings-{command}: cannot open {}: {e}", root.display());
            return ExitCode::from(2);
        }
    };
    match command.as_str() {
        "check" => check(&root),
        "review" => review(
            &root,
            &out.unwrap_or_else(|| PathBuf::from("target/strings-review/index.html")),
        ),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn check(root: &Path) -> ExitCode {
    let report = match vtium_strings::check(root) {
        Ok(report) => report,
        Err(e) => {
            eprintln!("strings-check: {e}");
            return ExitCode::from(2);
        }
    };
    for finding in &report.findings {
        println!("{finding}");
    }
    let crates = report.crates.join(", ");
    let reworded = match report.reworded.as_slice() {
        [] => "no crate or table yet".to_owned(),
        listed => listed.join(", "),
    };
    if report.findings.is_empty() {
        println!(
            "strings-check: the words of {crates} pass: {} words.rs files, {} items, {} source files read; ADR-1520's rules hold {reworded}",
            report.words_files, report.items, report.files_read
        );
        ExitCode::SUCCESS
    } else {
        let problems = match report.findings.len() {
            1 => "1 problem".to_owned(),
            n => format!("{n} problems"),
        };
        println!(
            "strings-check: {problems} in the words of {crates}; docs/contributing/strings.md says what each rule asks"
        );
        ExitCode::from(1)
    }
}

fn review(root: &Path, out: &Path) -> ExitCode {
    let found = match vtium_strings::review::collect(root) {
        Ok(found) => found,
        Err(e) => {
            eprintln!("strings-review: {e}");
            return ExitCode::from(2);
        }
    };
    let page = vtium_strings::review::page(&found);
    let written = out
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(out, page));
    if let Err(e) = written {
        eprintln!("strings-review: cannot write {}: {e}", out.display());
        return ExitCode::from(2);
    }
    let shown = found.items.iter().filter(|i| i.snapshot.is_some()).count();
    println!(
        "strings-review: {} items of {} words.rs files in {} crates, {shown} of them found in a snapshot, written to {}",
        found.items.len(),
        found.words_files,
        found.crates.len(),
        out.display()
    );
    ExitCode::SUCCESS
}
