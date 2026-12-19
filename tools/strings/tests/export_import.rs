//! The export and the import on a small tree of their own: a covered
//! crate whose words.rs holds a plain constant, a format function, a
//! function with a text for each form of a count, a constant with a
//! quote, and a raw string, and ADR-1407's command table with a cell of
//! two arguments, the second with a blank on each side. The tests check the CSV file the export writes, that an
//! import of it unchanged writes nothing, what an import writes for each
//! kind of text, what it refuses and why, and that it reports what the
//! words check finds after it writes.
//!
//! References:
//! - ADR-1514 D4: the export and the import.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use vtium_strings::Rule;
use vtium_strings::csv;
use vtium_strings::export::{csv as export_csv, targets};
use vtium_strings::import::import;

const LIB: &str = r#"//! A crate whose words have moved.

pub mod words;

/// The demo screen.
pub fn show(n: usize) -> String {
    format!(
        "{} {} {} {} {}",
        words::GREETING,
        words::count(n),
        words::things(n),
        words::QUOTED,
        words::RAW
    )
}
"#;

const WORDS: &str = r#"//! What the demo screen says.

/// The greeting at the top of the demo screen.
pub const GREETING: &str = "Hello there, person.";

/// How many things the list holds, `n`.
pub fn count(n: usize) -> String {
    format!("The list holds {n} things.")
}

/// The list's size, one form for each count.
pub fn things(n: usize) -> String {
    match n {
        1 => "1 thing".to_owned(),
        n => format!("{n} things"),
    }
}

/// The hint under the list.
pub const QUOTED: &str = "Press \"q\" to leave the list.";

/// A path the demo screen names.
pub const RAW: &str = r"The folder C:\demo holds it.";
"#;

const COMMANDS: &str = "# ADR-1407's command table, two rows\nid\tsummary\tdetail\targs\targ-means\nlist\tshow the list\tShows each thing of the list.\tN | WHAT\tthe count |  the kind of thing \nquit\tleave the demo\t-\t-\t-\n";

const DICTIONARY: &str =
    "# the terms\nterm\tmeaning\tnot\tconfig\tcode\nlook\tA section of vtium.conf.\t\tlook\tlook\n";

const FORBIDDEN: &str = "# words no text may say\nword\tinstead\tsource\nbook\t\"guide\"\ta rule\n";

/// Writes the tree under a folder named for `name`, and returns its root.
fn tree(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("strings-export-import")
        .join(name);
    let _ = fs::remove_dir_all(&root);
    for (path, text) in [
        ("crates/demo/Cargo.toml", "[package]\nname = \"demo\"\n"),
        ("crates/demo/src/lib.rs", LIB),
        ("crates/demo/src/words.rs", WORDS),
        ("docs/architecture/platform/ADR-1407-commands.tsv", COMMANDS),
        ("tools/strings/crates.tsv", "# the covered crates\ndemo\n"),
        ("tools/strings/forbidden.tsv", FORBIDDEN),
        ("tools/strings/reworded.tsv", "# the reworded crates\n"),
        ("tools/strings/dictionary.tsv", DICTIONARY),
    ] {
        let file = root.join(path);
        fs::create_dir_all(file.parent().expect("a file has a folder"))
            .expect("the folder is made");
        fs::write(&file, text).expect("the file is written");
    }
    root
}

/// Every file of the tree at `root`, by its path, with its bytes.
fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).expect("the folder reads") {
            let path = entry.expect("the entry reads").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let bytes = fs::read(&path).expect("the file reads");
                out.insert(path, bytes);
            }
        }
    }
    out
}

/// A CSV file of the columns the import reads, a row for each of `rows`:
/// an identifier, the text as the row says it, and a replacement.
fn rows(rows: &[(&str, &str, &str)]) -> String {
    let mut out = String::new();
    csv::record(&mut out, &["identifier", "text", "replacement", "criteria"]);
    for &(id, text, new) in rows {
        csv::record(
            &mut out,
            &[id, text, new, "a reason the import never writes"],
        );
    }
    out
}

fn read(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).expect("the file reads")
}

#[test]
fn the_export_writes_a_row_for_each_text() {
    let root = tree("export");
    let expected = [
        "identifier,describes,text,replacement,criteria,where",
        "demo::words::GREETING,The greeting at the top of the demo screen.,\"Hello there, person.\",,,crates/demo/src/words.rs:4",
        "demo::words::count,\"How many things the list holds, `n`.\",The list holds {n} things.,,,crates/demo/src/words.rs:8",
        "demo::words::things#1,\"The list's size, one form for each count.\",1 thing,,,crates/demo/src/words.rs:14",
        "demo::words::things#2,\"The list's size, one form for each count.\",{n} things,,,crates/demo/src/words.rs:15",
        "demo::words::QUOTED,The hint under the list.,\"Press \"\"q\"\" to leave the list.\",,,crates/demo/src/words.rs:20",
        "demo::words::RAW,A path the demo screen names.,The folder C:\\demo holds it.,,,crates/demo/src/words.rs:23",
        "docs/architecture/platform/ADR-1407-commands.tsv#list#summary,ADR-1407's command table: the summary column of the row list,show the list,,,docs/architecture/platform/ADR-1407-commands.tsv:3",
        "docs/architecture/platform/ADR-1407-commands.tsv#list#detail,ADR-1407's command table: the detail column of the row list,Shows each thing of the list.,,,docs/architecture/platform/ADR-1407-commands.tsv:3",
        "docs/architecture/platform/ADR-1407-commands.tsv#list#arg-means#1,\"ADR-1407's command table: the arg-means column of the row list, argument 1\",the count,,,docs/architecture/platform/ADR-1407-commands.tsv:3",
        "docs/architecture/platform/ADR-1407-commands.tsv#list#arg-means#2,\"ADR-1407's command table: the arg-means column of the row list, argument 2\",the kind of thing,,,docs/architecture/platform/ADR-1407-commands.tsv:3",
        "docs/architecture/platform/ADR-1407-commands.tsv#quit#summary,ADR-1407's command table: the summary column of the row quit,leave the demo,,,docs/architecture/platform/ADR-1407-commands.tsv:4",
    ];
    let found = export_csv(&targets(&root).expect("the export runs"));
    assert_eq!(found.split_terminator("\r\n").collect::<Vec<_>>(), expected);
    assert!(found.ends_with("\r\n"), "each record ends with CRLF");
}

#[test]
fn an_import_of_the_export_unchanged_writes_nothing() {
    let root = tree("unchanged");
    let before = files(&root);
    let exported = export_csv(&targets(&root).expect("the export runs"));
    let outcome = import(&root, &exported).expect("the import runs");
    assert!(outcome.applied.is_empty() && outcome.refused.is_empty());
    assert_eq!(files(&root), before, "no byte of the tree moves");
}

#[test]
fn an_import_writes_each_kind_of_text_in_its_source_s_form() {
    let root = tree("apply");
    let before = read(&root, "crates/demo/src/words.rs");
    let outcome = import(
        &root,
        &rows(&[
            ("demo::words::GREETING", "Hello there, person.", "Good day."),
            (
                "demo::words::count",
                "The list holds {n} things.",
                "{n} things are on the list.",
            ),
            ("demo::words::things#2", "{n} things", "{n} things in all"),
            (
                "demo::words::QUOTED",
                "Press \"q\" to leave the list.",
                "Press \"Esc\" \\ \"q\".\nThen go.",
            ),
            (
                "demo::words::RAW",
                "The folder C:\\demo holds it.",
                "C:\\demo holds \"it\".",
            ),
            (
                "docs/architecture/platform/ADR-1407-commands.tsv#list#arg-means#2",
                "the kind of thing",
                "what each thing is",
            ),
        ]),
    )
    .expect("the import runs");
    assert_eq!(outcome.refused, []);
    assert_eq!(
        outcome
            .applied
            .iter()
            .map(|a| format!("{} {}:{}", a.identifier, a.file, a.line))
            .collect::<Vec<_>>(),
        [
            "demo::words::GREETING crates/demo/src/words.rs:4",
            "demo::words::count crates/demo/src/words.rs:8",
            "demo::words::things#2 crates/demo/src/words.rs:15",
            "demo::words::QUOTED crates/demo/src/words.rs:20",
            "demo::words::RAW crates/demo/src/words.rs:23",
            "docs/architecture/platform/ADR-1407-commands.tsv#list#arg-means#2 docs/architecture/platform/ADR-1407-commands.tsv:3",
        ]
    );
    let expected = before
        .replace("\"Hello there, person.\"", "\"Good day.\"")
        .replace(
            "\"The list holds {n} things.\"",
            "\"{n} things are on the list.\"",
        )
        .replace("\"{n} things\"", "\"{n} things in all\"")
        .replace(
            r#""Press \"q\" to leave the list.""#,
            r#""Press \"Esc\" \\ \"q\".\nThen go.""#,
        )
        .replace(
            r#"r"The folder C:\demo holds it.""#,
            r##"r#"C:\demo holds "it"."#"##,
        );
    assert_eq!(read(&root, "crates/demo/src/words.rs"), expected);
    assert_eq!(
        read(&root, "docs/architecture/platform/ADR-1407-commands.tsv"),
        COMMANDS.replace("the kind of thing", "what each thing is")
    );
    // the line break in QUOTED's new text breaks a rule of the check
    let found: Vec<(Rule, u32)> = outcome.findings.iter().map(|f| (f.rule, f.line)).collect();
    assert_eq!(found, [(Rule::LineBreak, 20)]);
}

#[test]
fn an_import_refuses_a_changed_text_a_lost_placeholder_and_an_unknown_item() {
    let root = tree("refuse");
    let outcome = import(
        &root,
        &rows(&[
            ("demo::words::GREETING", "Hello, person.", "Good day."),
            (
                "demo::words::count",
                "The list holds {n} things.",
                "Some things.",
            ),
            ("demo::words::things#2", "{n} things", "{count} things"),
            ("demo::words::GONE", "Gone.", "Still gone."),
            (
                "demo::words::RAW",
                "The folder C:\\demo holds it.",
                "C:\\demo holds it.",
            ),
            (
                "demo::words::RAW",
                "The folder C:\\demo holds it.",
                "Twice.",
            ),
        ]),
    )
    .expect("the import runs");
    let refused: Vec<(u32, &str, &str)> = outcome
        .refused
        .iter()
        .map(|r| (r.line, r.identifier.as_str(), r.reason.as_str()))
        .collect();
    assert_eq!(
        refused,
        [
            (
                2,
                "demo::words::GREETING",
                "the text has changed since the export: crates/demo/src/words.rs:4 now says \"Hello there, person.\""
            ),
            (
                3,
                "demo::words::count",
                "the replacement must keep the placeholders of the text, {n}, and it holds none"
            ),
            (
                4,
                "demo::words::things#2",
                "the replacement must keep the placeholders of the text, {n}, and it holds {count}"
            ),
            (
                5,
                "demo::words::GONE",
                "no words item or table text has this identifier"
            ),
            (
                7,
                "demo::words::RAW",
                "the row on line 6 replaces this text already"
            ),
        ]
    );
    // the good row among them is applied
    assert_eq!(outcome.applied.len(), 1);
    assert!(read(&root, "crates/demo/src/words.rs").contains(r#"r"C:\demo holds it.""#));
}

#[test]
fn the_command_exits_1_on_a_refused_row_or_a_finding_and_2_when_it_cannot_run() {
    let run = |root: &Path, csv: &str| {
        let file = root.join("edits.csv");
        fs::write(&file, csv).expect("the CSV file is written");
        Command::new(env!("CARGO_BIN_EXE_vtium-strings"))
            .args(["import", &file.to_string_lossy(), "--root"])
            .arg(root)
            .output()
            .expect("the command runs")
    };
    let root = tree("exit");
    let good = run(
        &root,
        &rows(&[("demo::words::GREETING", "Hello there, person.", "Good day.")]),
    );
    let stdout = String::from_utf8_lossy(&good.stdout);
    assert_eq!(good.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.starts_with("strings-import: drift: not checked, because neither the file's name, strings-<commit>.csv, nor COMMIT= names the commit the file was exported from\napplied: demo::words::GREETING at crates/demo/src/words.rs:4\n"),
        "{stdout}"
    );

    let forbidden = run(
        &root,
        &rows(&[("demo::words::GREETING", "Good day.", "Read the book.")]),
    );
    let stdout = String::from_utf8_lossy(&forbidden.stdout);
    assert_eq!(forbidden.status.code(), Some(1), "{stdout}");
    assert!(
        stdout.contains("crates/demo/src/words.rs:4: forbidden word: "),
        "{stdout}"
    );

    let refused = run(&root, &rows(&[("demo::words::GONE", "Gone.", "Still.")]));
    let stdout = String::from_utf8_lossy(&refused.stdout);
    assert_eq!(refused.status.code(), Some(1), "{stdout}");
    assert!(
        stdout.contains("refused: demo::words::GONE on line 2 of "),
        "{stdout}"
    );

    let no_column = run(
        &root,
        "identifier,text\r\ndemo::words::GREETING,Good day.\r\n",
    );
    assert_eq!(no_column.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&no_column.stderr)
            .contains("the header row has no column replacement")
    );
}

/// The export of the tree at `root` as a spreadsheet saves it: each record
/// of the export, with `replacement` set to `new` on the row of `id`,
/// every field quoted when `quote_all`, `empty` empty fields after each
/// record, the header included, and `rows` records of empty fields after
/// the last, each record ended by `eol`, and a byte order mark first when
/// `bom`.
struct Saved {
    bom: bool,
    /// The character between fields: a comma, or a semicolon as a
    /// spreadsheet in a semicolon locale saves the file.
    sep: char,
    eol: &'static str,
    quote_all: bool,
    empty: usize,
    rows: usize,
}

fn saved(root: &Path, id: &str, new: &str, how: &Saved) -> String {
    let exported = export_csv(&targets(root).expect("the export runs"));
    let records = csv::parse(&exported).expect("the export reads");
    let width = records[0].fields.len() + how.empty;
    let mut out = String::new();
    if how.bom {
        out.push('\u{feff}');
    }
    let mut write = |fields: &[String]| {
        let fields: Vec<String> = fields
            .iter()
            .map(|f| {
                if how.quote_all || f.contains([how.sep, '"', '\n', '\r']) {
                    format!("\"{}\"", f.replace('"', "\"\""))
                } else {
                    f.clone()
                }
            })
            .chain(std::iter::repeat_n(String::new(), width - fields.len()))
            .collect();
        out.push_str(&fields.join(&how.sep.to_string()));
        out.push_str(how.eol);
    };
    for record in &records {
        let mut fields = record.fields.clone();
        if fields[0] == id {
            fields[3] = new.to_owned();
        }
        write(&fields);
    }
    for _ in 0..how.rows {
        write(&[]);
    }
    out
}

#[test]
fn a_spreadsheet_s_file_with_a_byte_order_mark_and_crlf_endings_imports() {
    let root = tree("spreadsheet-crlf");
    let file = saved(
        &root,
        "demo::words::QUOTED",
        "Press \"Esc\" to leave the list.",
        &Saved {
            bom: true,
            sep: ',',
            eol: "\r\n",
            quote_all: true,
            empty: 0,
            rows: 0,
        },
    );
    assert!(file.starts_with("\u{feff}\"identifier\",\"describes\","));
    let outcome = import(&root, &file).expect("the import runs");
    assert_eq!(outcome.refused, []);
    assert_eq!(outcome.applied.len(), 1);
    assert!(
        read(&root, "crates/demo/src/words.rs")
            .contains(r#"pub const QUOTED: &str = "Press \"Esc\" to leave the list.";"#)
    );
}

#[test]
fn a_spreadsheet_s_file_with_lf_endings_and_empty_columns_and_rows_imports() {
    let root = tree("spreadsheet-lf");
    let file = saved(
        &root,
        "docs/architecture/platform/ADR-1407-commands.tsv#quit#summary",
        "close the demo",
        &Saved {
            bom: false,
            sep: ',',
            eol: "\n",
            quote_all: false,
            empty: 3,
            rows: 4,
        },
    );
    assert!(file.starts_with("identifier,describes,text,replacement,criteria,where,,,\n"));
    assert!(file.ends_with("\n,,,,,,,,\n,,,,,,,,\n"));
    let outcome = import(&root, &file).expect("the import runs");
    assert_eq!(outcome.refused, []);
    assert_eq!(outcome.applied.len(), 1);
    assert_eq!(
        read(&root, "docs/architecture/platform/ADR-1407-commands.tsv"),
        COMMANDS.replace("leave the demo", "close the demo")
    );
}

#[test]
fn a_spreadsheet_s_file_with_semicolons_between_its_fields_imports() {
    let root = tree("spreadsheet-semicolon");
    let file = saved(
        &root,
        "demo::words::GREETING",
        "Hello, person; good day.",
        &Saved {
            bom: false,
            sep: ';',
            eol: "\r\n",
            quote_all: false,
            empty: 0,
            rows: 0,
        },
    );
    assert!(file.starts_with("identifier;describes;text;replacement;criteria;where\r\n"));
    let outcome = import(&root, &file).expect("the import runs");
    assert_eq!(outcome.refused, []);
    assert_eq!(outcome.applied.len(), 1);
    assert!(
        read(&root, "crates/demo/src/words.rs")
            .contains(r#"pub const GREETING: &str = "Hello, person; good day.";"#)
    );
}

#[test]
fn an_import_leaves_each_words_rs_as_rustfmt_writes_it() {
    let root = tree("rustfmt");
    // too long for the line of its name, and short enough for a line of its own
    let long = "Hello there, person. This greeting is too long for the line that names it.";
    let outcome = import(
        &root,
        &rows(&[("demo::words::GREETING", "Hello there, person.", long)]),
    )
    .expect("the import runs");
    assert_eq!(outcome.refused, []);
    let words = read(&root, "crates/demo/src/words.rs");
    assert!(
        words.contains(&format!("pub const GREETING: &str =\n    \"{long}\";\n")),
        "{words}"
    );
    assert_eq!(
        outcome.applied[0].line,
        words
            .lines()
            .position(|l| l.contains(long))
            .map(|i| i as u32 + 1)
            .expect("the text is in the file"),
        "the line the import reports is the text's line after rustfmt"
    );
    let check = Command::new("rustfmt")
        .args(["--check", "--edition", "2024"])
        .arg(root.join("crates/demo/src/words.rs"))
        .output()
        .expect("rustfmt runs");
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stdout)
    );
}

/// Runs git in the repository at `root` with no global or system
/// configuration, so that the user's settings do not reach the test, and
/// returns what it prints.
fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .expect("git prints UTF-8")
        .trim()
        .to_owned()
}

/// Runs `vtium-strings` with `args` in the folder `root`, and returns its
/// exit code and what it printed.
fn strings(root: &Path, args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_vtium-strings"))
        .args(args)
        .current_dir(root)
        .output()
        .expect("the command runs");
    let printed = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code(), printed)
}

#[test]
fn the_export_names_its_commit_and_the_import_reports_what_changed_since() {
    let root = tree("snapshot");
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "the demo"]);
    let commit = git(&root, &["rev-parse", "--short", "HEAD"]);

    let (code, printed) = strings(&root, &["export"]);
    assert_eq!(code, Some(0), "{printed}");
    let name = format!("target/strings/strings-{commit}.csv");
    assert!(
        printed.contains(&format!("from commit {commit}, written to {name}")),
        "{printed}"
    );
    assert!(root.join(&name).is_file(), "{printed}");

    let (code, printed) = strings(&root, &["import", &name]);
    assert_eq!(code, Some(0), "{printed}");
    assert!(
        printed.contains(&format!(
            "strings-import: drift: none; no words.rs file or table changed between {commit} and the working tree\n"
        )),
        "{printed}"
    );

    // the edit of the snapshot, and meanwhile a change to the words and to
    // a file that holds none
    let edited = saved(
        &root,
        "demo::words::GREETING",
        "Good day.",
        &Saved {
            bom: false,
            sep: ',',
            eol: "\r\n",
            quote_all: false,
            empty: 0,
            rows: 0,
        },
    );
    fs::write(root.join(&name), &edited).expect("the edit is saved");
    let words = read(&root, "crates/demo/src/words.rs");
    fs::write(
        root.join("crates/demo/src/words.rs"),
        words.replace("leave the list", "close the list"),
    )
    .expect("the words change");
    let lib = read(&root, "crates/demo/src/lib.rs");
    fs::write(root.join("crates/demo/src/lib.rs"), format!("{lib}\n")).expect("the code changes");

    let drift = format!(
        "strings-import: drift: 1 words.rs file or table changed between {commit} and the working tree, crates/demo/src/words.rs; 6 of the file's 11 rows sit in it, 1 of them with a replacement, and the import refuses each of those whose text changed\n"
    );
    let (code, printed) = strings(&root, &["import", &name]);
    assert_eq!(code, Some(0), "{printed}");
    assert!(printed.contains(&drift), "{printed}");
    assert!(
        printed.find(&drift) < printed.find("applied: demo::words::GREETING"),
        "the drift shows before the import applies: {printed}"
    );

    // a file whose name names no commit takes it from --commit
    fs::write(root.join("edits.csv"), &edited).expect("the copy is saved");
    git(&root, &["checkout", "-q", "--", "crates/demo/src/words.rs"]);
    fs::write(
        root.join("crates/demo/src/words.rs"),
        words.replace("leave the list", "close the list"),
    )
    .expect("the words change");
    let (code, printed) = strings(&root, &["import", "edits.csv", "--commit", &commit]);
    assert_eq!(code, Some(0), "{printed}");
    assert!(printed.contains(&drift), "{printed}");

    let (_, printed) = strings(&root, &["import", "edits.csv"]);
    assert!(
        printed.contains("strings-import: drift: not checked, because neither the file's name, strings-<commit>.csv, nor COMMIT= names the commit the file was exported from\n"),
        "{printed}"
    );

    let (_, printed) = strings(&root, &["import", "edits.csv", "--commit", "0123456789"]);
    assert!(
        printed.contains(
            "strings-import: drift: not checked, because git does not know the commit 0123456789\n"
        ),
        "{printed}"
    );
}

#[test]
fn a_second_import_of_the_same_file_passes_over_the_rows_already_in_place() {
    let root = tree("again");
    let file = rows(&[
        ("demo::words::GREETING", "Hello there, person.", "Good day."),
        ("demo::words::GONE", "Gone.", "Still gone."),
    ]);
    let first = import(&root, &file).expect("the first import runs");
    assert_eq!(first.applied.len(), 1);
    assert_eq!(first.refused.len(), 1);
    let after = files(&root);

    let second = import(&root, &file).expect("the second import runs");
    assert_eq!(second.applied, []);
    assert_eq!(second.already, ["demo::words::GREETING"]);
    assert_eq!(
        second
            .refused
            .iter()
            .map(|r| r.identifier.as_str())
            .collect::<Vec<_>>(),
        ["demo::words::GONE"]
    );
    assert_eq!(files(&root), after, "no byte of the tree moves");
}
