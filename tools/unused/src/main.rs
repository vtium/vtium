//! `vtium-unused [--root DIR] [--counts]`: runs the unused-code check on
//! the tree at DIR, the current folder by default, prints each finding as
//! `path:line: kind: name`, and exits 1 when it finds any, 2 when it
//! cannot run, and 0 when nothing is unused. `--counts` adds a table of
//! the findings by crate and kind. `make unused` runs it.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: vtium-unused [--root DIR] [--counts]";

fn main() -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut counts = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.len()) {
            ("--root", n) if n > 0 => root = args.next().map(PathBuf::from).unwrap_or(root),
            ("--counts", _) => counts = true,
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let root = match root.canonicalize() {
        Ok(root) => root,
        Err(e) => {
            eprintln!("unused: cannot open {}: {e}", root.display());
            return ExitCode::from(2);
        }
    };
    let report = match vtium_unused::check(&root) {
        Ok(report) => report,
        Err(e) => {
            eprintln!("unused: {e}");
            return ExitCode::from(2);
        }
    };
    for finding in &report.findings {
        println!("{finding}");
    }
    if counts {
        let mut table: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
        for f in &report.findings {
            *table
                .entry(&f.package)
                .or_default()
                .entry(&f.kind)
                .or_default() += 1;
        }
        for (package, kinds) in &table {
            let total: usize = kinds.values().sum();
            let kinds: Vec<String> = kinds.iter().map(|(k, n)| format!("{k} {n}")).collect();
            println!("{package}\t{total}\t{}", kinds.join(", "));
        }
    }
    let summary = format!(
        "{} pub items of {} library crates, {} source files read",
        report.items,
        report.libraries.len(),
        report.files_read
    );
    if report.findings.is_empty() {
        println!("unused: nothing unused: {summary}");
        ExitCode::SUCCESS
    } else {
        println!(
            "unused: {} findings: {summary}; docs/contributing/unused.md says what each kind asks",
            report.findings.len()
        );
        ExitCode::from(1)
    }
}
