//! What a program that writes man pages does with its command line: `write
//! DIR` writes its pages into DIR. `check DIR` writes nothing: it exits 1
//! and names each page in DIR that differs from what the program writes, is
//! missing, or is one the program does not write, and exits 0 when the pages
//! match.

use std::path::Path;
use std::process::ExitCode;

use crate::Page;

/// Runs `program write DIR` or `program check DIR`, from the command line,
/// over `pages`, every page that the program writes.
pub fn run(program: &str, pages: &[Page]) -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mode, dir) = match args.as_slice() {
        [mode, dir] if mode == "write" || mode == "check" => (mode.as_str(), Path::new(dir)),
        _ => {
            eprintln!("usage: {program} write|check DIR");
            return ExitCode::from(2);
        }
    };
    if mode == "write" {
        if let Err(e) = std::fs::create_dir_all(dir) {
            eprintln!("{program}: cannot create {}: {e}", dir.display());
            return ExitCode::FAILURE;
        }
        for page in pages {
            let path = dir.join(page.file);
            if let Err(e) = std::fs::write(&path, &page.text) {
                eprintln!("{program}: cannot write {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        }
        return ExitCode::SUCCESS;
    }
    let stale = stale(dir, pages);
    if stale.is_empty() {
        return ExitCode::SUCCESS;
    }
    for line in stale {
        eprintln!("{program}: {line}");
    }
    eprintln!("{program}: the man pages are stale. Run make man and commit the pages it writes.");
    ExitCode::FAILURE
}

/// What is wrong with the pages in `dir`, a line for each.
fn stale(dir: &Path, pages: &[Page]) -> Vec<String> {
    let mut stale = Vec::new();
    for page in pages {
        let path = dir.join(page.file);
        match std::fs::read_to_string(&path) {
            Ok(text) if text == page.text => {}
            Ok(_) => stale.push(format!(
                "{} differs from what the code says",
                path.display()
            )),
            Err(e) => stale.push(format!("{}: {e}", path.display())),
        }
    }
    let known: Vec<&str> = pages.iter().map(|p| p.file).collect();
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut extra: Vec<String> = entries
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| !known.contains(&name.as_str()))
            .collect();
        extra.sort();
        for name in extra {
            stale.push(format!(
                "{} is not a page the generator writes",
                dir.join(name).display()
            ));
        }
    }
    stale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stale_a_missing_and_a_foreign_page_are_each_named() {
        let dir = std::env::temp_dir().join(format!("vtium-man-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pages = ["a.1", "b.1", "c.1"].map(|file| Page {
            file,
            text: format!("page {file}"),
        });
        std::fs::write(dir.join("a.1"), "page a.1").unwrap();
        std::fs::write(dir.join("b.1"), "an older page").unwrap();
        std::fs::write(dir.join("d.1"), "another program's").unwrap();
        let found = stale(&dir, &pages);
        for page in &pages {
            std::fs::write(dir.join(page.file), &page.text).unwrap();
        }
        std::fs::remove_file(dir.join("d.1")).unwrap();
        let clean = stale(&dir, &pages);
        std::fs::remove_dir_all(&dir).unwrap();
        let names: Vec<bool> = found
            .iter()
            .zip(["b.1 differs", "c.1: ", "d.1 is not a page"])
            .map(|(line, says)| line.contains(says))
            .collect();
        assert_eq!(names, [true; 3], "{found:?}");
        assert!(clean.is_empty(), "{clean:?}");
    }
}
