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
//! each, to the CSV file FILE, and exits 2 when it cannot. It prints the
//! commit the tree has checked out, and FILE is
//! `target/strings/strings-<commit>.csv` by default, or
//! `target/strings/strings.csv` outside a git repository.
//! `make strings-export` runs it.
//!
//! `vtium-strings import FILE [--root DIR] [--commit COMMIT]`: writes
//! each replacement of the CSV file FILE into the tree at DIR, runs
//! rustfmt on each Rust file it changed, then runs the words check. First it prints which words.rs files and tables
//! changed between the commit of the export and the working tree, and how
//! many of FILE's rows sit in them. COMMIT names that commit, or else
//! FILE's name, as `strings-<commit>.csv`; when neither does, it says so.
//! Then it prints a line for each row it applies and each row it refuses,
//! with the reason, and the check's findings. It exits 0 when it applied
//! every replacement and the check passes, 1 when it refused a row or the
//! check failed, and 2 when it cannot run. `make strings-import` runs it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: vtium-strings check [--root DIR]\n       vtium-strings review [--root DIR] [--out FILE]\n       vtium-strings export [--root DIR] [--out FILE]\n       vtium-strings import FILE [--root DIR] [--commit COMMIT]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = args.split_first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let mut root = PathBuf::from(".");
    let mut out = None;
    let mut file = None;
    let mut commit = None;
    let mut rest = rest.iter();
    while let Some(arg) = rest.next() {
        let named = matches!(arg.as_str(), "--root" | "--out" | "--commit");
        match (
            command.as_str(),
            arg.as_str(),
            named.then(|| rest.next()).flatten(),
        ) {
            (_, "--root", Some(dir)) => root = PathBuf::from(dir),
            ("review" | "export", "--out", Some(f)) => out = Some(PathBuf::from(f)),
            ("import", "--commit", Some(c)) => commit = Some(c.clone()),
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
        "export" => export(&root, out),
        "import" => match file {
            Some(file) => import(&root, &file, commit),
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

fn export(root: &Path, out: Option<PathBuf>) -> ExitCode {
    use vtium_strings::snapshot;
    let targets = match vtium_strings::export::targets(root) {
        Ok(targets) => targets,
        Err(e) => {
            eprintln!("strings-export: {e}");
            return ExitCode::from(2);
        }
    };
    let commit = snapshot::head(root).ok();
    let out = out.unwrap_or_else(|| {
        let name = commit
            .as_deref()
            .map_or_else(|| "strings.csv".to_owned(), snapshot::file_name);
        Path::new("target/strings").join(name)
    });
    let written = out
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&out, vtium_strings::export::csv(&targets)));
    if let Err(e) = written {
        eprintln!("strings-export: cannot write {}: {e}", out.display());
        return ExitCode::from(2);
    }
    let tables = targets
        .iter()
        .filter(|t| t.form != vtium_strings::export::Form::Literal)
        .count();
    let from = commit.as_deref().map_or_else(
        || "from no git commit".to_owned(),
        |c| format!("from commit {c}"),
    );
    println!(
        "strings-export: {} texts, {} of words items and {tables} of tables, {from}, written to {}",
        targets.len(),
        targets.len() - tables,
        out.display()
    );
    let Some(commit) = commit else {
        return ExitCode::SUCCESS;
    };
    if snapshot::commit_of_name(&out).as_deref() != Some(commit.as_str()) {
        println!(
            "strings-export: the file's name does not name the commit, so import it with COMMIT={commit}"
        );
    }
    match snapshot::changed(root, "HEAD") {
        Ok(changed) if !changed.is_empty() => println!(
            "strings-export: {} differ from {commit} in the working tree, {}; the file holds their texts as the working tree says them, so commit them first, or the import counts them as changed",
            files(changed.len()),
            changed.join(", ")
        ),
        _ => {}
    }
    ExitCode::SUCCESS
}

/// "1 words.rs file or table", or "N words.rs files or tables".
fn files(n: usize) -> String {
    match n {
        1 => "1 words.rs file or table".to_owned(),
        n => format!("{n} words.rs files or tables"),
    }
}

/// Prints which words.rs files and tables changed between the commit the
/// CSV file `csv` was exported from and the working tree, and how many
/// of its rows sit in them.
fn drift(root: &Path, file: &Path, csv: &str, commit: Option<String>) {
    use vtium_strings::snapshot;
    let Some(commit) = commit.or_else(|| snapshot::commit_of_name(file)) else {
        println!(
            "strings-import: drift: not checked, because neither the file's name, strings-<commit>.csv, nor COMMIT= names the commit the file was exported from"
        );
        return;
    };
    if !snapshot::known(root, &commit) {
        println!(
            "strings-import: drift: not checked, because git does not know the commit {commit}"
        );
        return;
    }
    let changed = match snapshot::changed(root, &commit) {
        Ok(changed) => changed,
        Err(e) => {
            println!("strings-import: drift: not checked, because git diff failed: {e}");
            return;
        }
    };
    if changed.is_empty() {
        println!(
            "strings-import: drift: none; no words.rs file or table changed between {commit} and the working tree"
        );
        return;
    }
    let counted = match snapshot::drift(root, csv, &changed) {
        Ok(d) => {
            let it = if changed.len() == 1 { "it" } else { "them" };
            format!(
                "; {} of the file's {} rows sit in {it}, {} of them with a replacement, and the import refuses each of those whose text changed",
                d.changed, d.rows, d.replaced
            )
        }
        Err(_) => String::new(),
    };
    println!(
        "strings-import: drift: {} changed between {commit} and the working tree, {}{counted}",
        files(changed.len()),
        changed.join(", ")
    );
}

fn import(root: &Path, file: &Path, commit: Option<String>) -> ExitCode {
    let csv = match fs::read_to_string(file) {
        Ok(csv) => csv,
        Err(e) => {
            eprintln!("strings-import: cannot read {}: {e}", file.display());
            return ExitCode::from(2);
        }
    };
    drift(root, file, &csv, commit);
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
    let already = match outcome.already.len() {
        0 => String::new(),
        n => format!(", {n} already in place"),
    };
    println!(
        "strings-import: {} applied{already}, {} refused, {} problems in the words after the import",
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
