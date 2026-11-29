//! `vtium-strings check [--root DIR]`: runs the words check on the tree
//! at DIR, the current folder by default, prints each failure as
//! `path:line: kind: message`, and exits 1 when it finds any, 2 when it
//! cannot run, and 0 when the words pass. `make strings-check` runs it.

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: vtium-strings check [--root DIR]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["check"] => PathBuf::from("."),
        ["check", "--root", dir] => PathBuf::from(dir),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let root = match root.canonicalize() {
        Ok(root) => root,
        Err(e) => {
            eprintln!("strings-check: cannot open {}: {e}", root.display());
            return ExitCode::from(2);
        }
    };
    let report = match vtium_strings::check(&root) {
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
    if report.findings.is_empty() {
        println!(
            "strings-check: the words of {crates} pass: {} words.rs files, {} items, {} source files read",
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
