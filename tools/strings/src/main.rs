//! `vtium-strings check [--root DIR]`: runs the words check on the tree
//! at DIR, the current folder by default, prints each failure as
//! `path:line: kind: message`, and exits 1 when it finds any, 2 when it
//! cannot run, and 0 when the words pass. `make strings-check` runs it.
//!
//! `vtium-strings review [--root DIR] [--out FILE]`: writes the strings
//! review, a page of every words item of the tree at DIR, to FILE,
//! `target/strings-review/index.html` by default, and exits 2 when it
//! cannot. `make strings-review` runs it.
//!
//! `vtium-strings export [--root DIR] [--out FILE]`: writes every text of
//! the words items and of ADR-1520's tables in the tree at DIR, one row
//! each, to the CSV file FILE, `target/strings/strings.csv` by default,
//! and exits 2 when it cannot. `make strings-export` runs it.
//!
//! `vtium-strings import FILE [--root DIR]`: writes each replacement of
//! the CSV file FILE into the tree at DIR, then runs the words check.
//! It prints a line for each row it applies and each row it refuses, with
//! the reason, and the check's findings. It exits 0 when it applied every
//! replacement and the check passes, 1 when it refused a row or the check
//! failed, and 2 when it cannot run. `make strings-import` runs it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: vtium-strings check [--root DIR]\n       vtium-strings review [--root DIR] [--out FILE]\n       vtium-strings export [--root DIR] [--out FILE]\n       vtium-strings import FILE [--root DIR]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = args.split_first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let mut root = PathBuf::from(".");
    let mut out = None;
    let mut file = None;
    let mut rest = rest.iter();
    while let Some(arg) = rest.next() {
        let named = matches!(arg.as_str(), "--root" | "--out");
        match (
            command.as_str(),
            arg.as_str(),
            named.then(|| rest.next()).flatten(),
        ) {
            (_, "--root", Some(dir)) => root = PathBuf::from(dir),
            ("review" | "export", "--out", Some(f)) => out = Some(PathBuf::from(f)),
            ("import", f, None) if !named && file.is_none() && !f.starts_with("--") => {
                file = Some(PathBuf::from(f));
            }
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
        "export" => export(
            &root,
            &out.unwrap_or_else(|| PathBuf::from("target/strings/strings.csv")),
        ),
        "import" => match file {
            Some(file) => import(&root, &file),
            None => {
                eprintln!("{USAGE}");
                ExitCode::from(2)
            }
        },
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

fn export(root: &Path, out: &Path) -> ExitCode {
    let targets = match vtium_strings::export::targets(root) {
        Ok(targets) => targets,
        Err(e) => {
            eprintln!("strings-export: {e}");
            return ExitCode::from(2);
        }
    };
    let written = out
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(out, vtium_strings::export::csv(&targets)));
    if let Err(e) = written {
        eprintln!("strings-export: cannot write {}: {e}", out.display());
        return ExitCode::from(2);
    }
    let tables = targets
        .iter()
        .filter(|t| t.form != vtium_strings::export::Form::Literal)
        .count();
    println!(
        "strings-export: {} texts, {} of words items and {tables} of tables, written to {}",
        targets.len(),
        targets.len() - tables,
        out.display()
    );
    ExitCode::SUCCESS
}

fn import(root: &Path, file: &Path) -> ExitCode {
    let csv = match fs::read_to_string(file) {
        Ok(csv) => csv,
        Err(e) => {
            eprintln!("strings-import: cannot read {}: {e}", file.display());
            return ExitCode::from(2);
        }
    };
    let outcome = match vtium_strings::import::import(root, &csv) {
        Ok(outcome) => outcome,
        Err(e) => {
            eprintln!("strings-import: {}: {e}", file.display());
            return ExitCode::from(2);
        }
    };
    for a in &outcome.applied {
        println!("applied: {} at {}:{}", a.identifier, a.file, a.line);
    }
    for r in &outcome.refused {
        println!(
            "refused: {} on line {} of {}: {}",
            r.identifier,
            r.line,
            file.display(),
            r.reason
        );
    }
    for finding in &outcome.findings {
        println!("{finding}");
    }
    println!(
        "strings-import: {} applied, {} refused, {} problems in the words after the import",
        outcome.applied.len(),
        outcome.refused.len(),
        outcome.findings.len()
    );
    if !outcome.applied.is_empty() {
        println!(
            "strings-import: next, write the snapshots and baselines again and review them, as docs/contributing/strings.md says"
        );
    }
    if outcome.refused.is_empty() && outcome.findings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
