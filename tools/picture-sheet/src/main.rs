//! `picture-sheet --base REV [--head REV] [--notes FILE] [--out DIR]
//! [--title TEXT] [--root DIR]`: writes the picture sheet of every pixel
//! golden that moved or was added between BASE and HEAD to DIR/index.html,
//! with its pictures under DIR/img/ and the list of files to publish in
//! DIR/files.json. HEAD is `HEAD` by default, DIR is
//! `target/picture-sheet`, and ROOT, the checkout git reads, is the current
//! folder. It exits 2 when it cannot write the sheet. `make picture-sheet`
//! runs it.

use std::path::PathBuf;
use std::process::ExitCode;

use vtium_picture_sheet::{Change, Options};

const USAGE: &str = "usage: picture-sheet --base REV [--head REV] [--notes FILE] [--out DIR] [--title TEXT] [--root DIR]";

fn main() -> ExitCode {
    let mut options = Options {
        root: PathBuf::from("."),
        base: String::new(),
        head: "HEAD".to_string(),
        notes: None,
        title: "Picture sheet".to_string(),
    };
    let mut out = PathBuf::from("target/picture-sheet");
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let Some(value) = args.next() else {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        };
        match arg.as_str() {
            "--base" => options.base = value,
            "--head" => options.head = value,
            "--notes" => options.notes = Some(PathBuf::from(value)),
            "--out" => out = PathBuf::from(value),
            "--title" => options.title = value,
            "--root" => options.root = PathBuf::from(value),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    if options.base.is_empty() || options.head.is_empty() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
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
    let added = sheet
        .cards
        .iter()
        .filter(|c| c.change == Change::Added)
        .count();
    let provisional = sheet.cards.iter().filter(|c| c.provisional).count();
    println!(
        "picture-sheet: {} cards, {} moved and {added} new, {provisional} of them provisional",
        sheet.cards.len(),
        sheet.cards.len() - added,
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
