//! The words check on a small tree of its own: a covered crate with a
//! words.rs at its root and one in a module folder, its tests, and a
//! second crate that uses the first one's words. The tree passes as it is
//! written, and each test plants one defect of one of the seven kinds and
//! checks that the check names it, at its file and line, and nothing else.
//! Four tests add a second covered crate, far, and check that a test
//! repeats a text only of a crate its own crate can name. Five tests
//! cover a part of a crate, or pass a part over, as crates.tsv's lines
//! may name. The last test reads the tables the real check starts from.
//!
//! References:
//! - ADR-1514 D5: the seven kinds of failure, and the tool's own tests,
//!   with a planted defect of each kind.
//! - ADR-1514 D5 item 6, as edited 2026-11-29: the crates a test can
//!   name are its own and those its crate depends on.
//! - ADR-1514 D5, its note of 2026-12-02: crates.tsv may name a part of a
//!   crate until the crate's words have all moved.

use std::fs;
use std::path::{Path, PathBuf};

use vtium_strings::{Finding, Rule, check};

const LIB: &str = r#"//! A crate whose words have moved.

pub mod edit;
pub mod words;

/// The first screen.
pub fn show(n: usize) -> String {
    log::info!("showing the first screen");
    let style = "Bold Italic"; // not on screen: a style name matched in a font file
    let _ = style;
    format!("{} {}", words::GREETING, words::count(n))
}
"#;

const WORDS: &str = r#"//! What the first screen says.

/// The greeting at the top of the first screen.
pub const GREETING: &str = "Hello there, person.";

/// What the last screen says on the way out, which the other crate shows.
pub const FAREWELL: &str = "Goodbye for now.";

/// How many things the first screen lists.
pub fn count(n: usize) -> String {
    match n {
        1 => "1 thing".to_owned(),
        n => format!("{n} things"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts() {
        assert_eq!(count(2), "2 things");
        let _ = GREETING;
    }
}
"#;

const EDIT: &str = r#"//! The editor.

mod words;

/// The editor's title, and the greeting of the crate's root.
pub fn title() -> String {
    format!("{} {}", words::TITLE, crate::words::GREETING)
}
"#;

const EDIT_WORDS: &str = r#"//! What the editor says.

/// The editor's title, on its top row.
pub const TITLE: &str = "Edit the thing";
"#;

const TEST: &str = r#"use demo::words;

#[test]
fn shows_the_greeting() {
    assert!(demo::show(1).contains(words::GREETING));
    assert!(demo::show(1).contains("Hello there"));
}
"#;

const OTHER: &str = r#"//! A crate whose words have not moved yet.

/// The way out, in the words of the covered crate, and words of its own.
pub fn bye() -> String {
    format!("{} {}", demo::words::FAREWELL, "words of its own")
}
"#;

/// Writes the tree under a folder named for `name`, with each of `plant`'s
/// files written over the tree's own, and returns its root.
fn tree(name: &str, plant: &[(&str, &str)]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("strings-check")
        .join(name);
    let _ = fs::remove_dir_all(&root);
    let mut files = vec![
        ("crates/demo/Cargo.toml", "[package]\nname = \"demo\"\n"),
        ("crates/demo/src/lib.rs", LIB),
        ("crates/demo/src/words.rs", WORDS),
        ("crates/demo/src/edit/mod.rs", EDIT),
        ("crates/demo/src/edit/words.rs", EDIT_WORDS),
        ("crates/demo/tests/screens.rs", TEST),
        ("crates/other/Cargo.toml", "[package]\nname = \"other\"\n"),
        ("crates/other/src/lib.rs", OTHER),
        ("tools/strings/crates.tsv", "# the covered crates\ndemo\n"),
        (
            "tools/strings/forbidden.tsv",
            "# words no text may say\nword\tinstead\tsource\nbook\t\"guide\"\ta rule\nthe helper\t\"the font helper\"\tanother rule\n",
        ),
    ];
    for &(path, text) in plant {
        match files.iter_mut().find(|(p, _)| *p == path) {
            Some(file) => file.1 = text,
            None => files.push((path, text)),
        }
    }
    for (path, text) in files {
        let file = root.join(path);
        fs::create_dir_all(file.parent().expect("a file has a folder"))
            .expect("the folder is made");
        fs::write(&file, text).expect("the file is written");
    }
    root
}

fn findings(root: &Path) -> Vec<Finding> {
    check(root).expect("the check runs").findings
}

/// The one finding a planted defect makes, as its rule, its file and its
/// line.
fn one(name: &str, plant: &[(&str, &str)]) -> (Rule, String, u32) {
    let found = findings(&tree(name, plant));
    let [finding] = found.as_slice() else {
        panic!("{name}: one finding, not {found:#?}");
    };
    (
        finding.rule,
        finding.path.display().to_string(),
        finding.line,
    )
}

#[test]
fn the_tree_passes_as_it_is_written() {
    let root = tree("clean", &[]);
    let report = check(&root).expect("the check runs");
    assert_eq!(report.findings, []);
    assert_eq!((report.words_files, report.crates.len()), (2, 1));
}

#[test]
fn a_string_of_more_than_one_word_outside_a_words_rs() {
    let lib = LIB.replace(
        "    let _ = style;",
        "    let _ = style;\n    let _ = \"{n} more things\";",
    );
    assert_eq!(
        one("outside", &[("crates/demo/src/lib.rs", &lib)]),
        (Rule::Outside, "crates/demo/src/lib.rs".to_owned(), 11)
    );
}

#[test]
fn a_marker_without_a_reason_does_not_pass_a_literal_over() {
    let lib = LIB.replace(
        "// not on screen: a style name matched in a font file",
        "// not on screen:",
    );
    assert_eq!(
        one("marker", &[("crates/demo/src/lib.rs", &lib)]),
        (Rule::Outside, "crates/demo/src/lib.rs".to_owned(), 9)
    );
}

#[test]
fn a_words_item_nothing_uses() {
    let words = WORDS.replace(
        "/// How many things",
        "/// A spare text that only a test names.\npub const SPARE: &str = \"spare words\";\n\n/// How many things",
    );
    assert_eq!(
        one("unused", &[("crates/demo/src/words.rs", &words)]),
        (Rule::Unused, "crates/demo/src/words.rs".to_owned(), 10)
    );
}

#[test]
fn a_use_in_another_crate_counts_and_a_use_in_a_test_does_not() {
    let other = OTHER.replace("demo::words::FAREWELL", "\"Goodbye for now.\"")
        + "\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn bye() {\n        let _ = demo::words::FAREWELL;\n    }\n}\n";
    let test = TEST.replace(
        "    assert!(demo::show(1).contains(words::GREETING));",
        "    assert!(demo::show(1).contains(words::GREETING));\n    let _ = words::FAREWELL;",
    );
    assert_eq!(
        one(
            "unused-elsewhere",
            &[
                ("crates/other/src/lib.rs", &other),
                ("crates/demo/tests/screens.rs", &test)
            ]
        ),
        (Rule::Unused, "crates/demo/src/words.rs".to_owned(), 7)
    );
}

/// A module and a function brought into its parent under the module's
/// name, as `pub use tool::tool;` brings one: the path `demo::tool::words`
/// still names the module's own words.rs, `tool/words.rs` beside
/// `tool.rs`, so a use in another crate through it counts.
#[test]
fn a_use_through_a_module_that_shares_its_name_with_a_function_counts() {
    let lib = LIB.replace(
        "pub mod words;\n",
        "pub mod tool;\npub mod words;\n\npub use tool::tool;\n",
    );
    let tool = "//! A tool.\n\npub mod words;\n\n/// Runs the tool.\npub fn tool() {}\n";
    let tool_words = "//! What the tool says.\n\n/// The tool's name, which the other crate shows.\npub const NAME: &str = \"Use the tool\";\n";
    let other = OTHER.replace(
        "demo::words::FAREWELL, \"words of its own\"",
        "demo::words::FAREWELL, demo::tool::words::NAME",
    );
    let root = tree(
        "same-name",
        &[
            ("crates/demo/src/lib.rs", &lib),
            ("crates/demo/src/tool.rs", tool),
            ("crates/demo/src/tool/words.rs", tool_words),
            ("crates/other/src/lib.rs", &other),
        ],
    );
    assert_eq!(findings(&root), []);
}

#[test]
fn a_words_item_with_no_doc_comment() {
    let words = WORDS.replace(
        "/// The greeting at the top of the first screen.\n",
        "// A plain comment.\n",
    );
    assert_eq!(
        one("no-doc", &[("crates/demo/src/words.rs", &words)]),
        (Rule::NoDoc, "crates/demo/src/words.rs".to_owned(), 4)
    );
}

#[test]
fn a_words_rs_with_no_module_comment() {
    let words = EDIT_WORDS.replace("//! What the editor says.\n\n", "");
    assert_eq!(
        one(
            "no-module-doc",
            &[("crates/demo/src/edit/words.rs", &words)]
        ),
        (Rule::NoDoc, "crates/demo/src/edit/words.rs".to_owned(), 1)
    );
}

#[test]
fn an_unnamed_placeholder() {
    let words = WORDS.replace(
        "n => format!(\"{n} things\"),",
        "n => format!(\"{} things\", n),",
    );
    assert_eq!(
        one("unnamed", &[("crates/demo/src/words.rs", &words)]),
        (Rule::Unnamed, "crates/demo/src/words.rs".to_owned(), 13)
    );
}

#[test]
fn a_line_break_in_a_text() {
    let words = WORDS.replace("\"Hello there, person.\"", "\"Hello there,\\nperson.\"");
    assert_eq!(
        one("line-break", &[("crates/demo/src/words.rs", &words)]),
        (Rule::LineBreak, "crates/demo/src/words.rs".to_owned(), 4)
    );
}

#[test]
fn a_test_that_repeats_a_text() {
    let test = TEST.replace(
        "contains(\"Hello there\")",
        "contains(\"Hello there, person.\")",
    );
    assert_eq!(
        one("repeated", &[("crates/demo/tests/screens.rs", &test)]),
        (Rule::Repeated, "crates/demo/tests/screens.rs".to_owned(), 6)
    );
}

#[test]
fn an_expect_message_in_a_test_repeats_no_text() {
    let test = TEST.replace("contains(\"Hello there\")", "contains(words::GREETING)")
        + "\n#[test]\nfn reads() {\n    std::fs::read(\"x\").expect(\"Hello there, person.\");\n}\n";
    assert_eq!(
        findings(&tree(
            "expect-message",
            &[("crates/demo/tests/screens.rs", &test)]
        )),
        []
    );
}

const FAR_LIB: &str = r#"//! A second crate whose words have moved.

pub mod words;

/// Where the far crate is.
pub fn away() -> &'static str {
    words::AWAY
}
"#;

const FAR_WORDS: &str = r#"//! What the far crate says.

/// Where the far crate is, on its only screen.
pub const AWAY: &str = "Far away from here.";
"#;

/// The tree with far covered too, demo's manifest written as `demo`, a
/// test of demo that repeats far's text, and `more` files besides.
fn far_tree(name: &str, demo: &str, more: &[(&str, &str)]) -> Vec<Finding> {
    let test = TEST.replace(
        "contains(\"Hello there\")",
        "contains(\"Far away from here.\")",
    );
    let mut plant = vec![
        ("tools/strings/crates.tsv", "demo\nfar\n"),
        ("crates/far/Cargo.toml", "[package]\nname = \"far\"\n"),
        ("crates/far/src/lib.rs", FAR_LIB),
        ("crates/far/src/words.rs", FAR_WORDS),
        ("crates/demo/Cargo.toml", demo),
        ("crates/demo/tests/screens.rs", &test),
    ];
    plant.extend_from_slice(more);
    findings(&tree(name, &plant))
}

/// The one finding of `found`, as its rule, its file and its line.
fn only(found: &[Finding]) -> (Rule, String, u32) {
    let [finding] = found else {
        panic!("one finding, not {found:#?}");
    };
    (
        finding.rule,
        finding.path.display().to_string(),
        finding.line,
    )
}

fn repeated_in_demo() -> (Rule, String, u32) {
    (Rule::Repeated, "crates/demo/tests/screens.rs".to_owned(), 6)
}

#[test]
fn a_test_that_repeats_a_text_of_a_crate_it_cannot_reach_is_not_a_finding() {
    let found = far_tree(
        "far-unreachable",
        "[package]\nname = \"demo\"\n\n[dependencies]\nlog = \"0.4\"\n",
        &[],
    );
    assert_eq!(found, []);
}

#[test]
fn a_test_that_repeats_a_text_of_a_crate_it_depends_on() {
    let found = far_tree(
        "far-dependency",
        "[package]\nname = \"demo\"\n\n[dependencies]\n# the far crate's words\nfar.workspace = true\n",
        &[],
    );
    assert_eq!(only(&found), repeated_in_demo());
}

#[test]
fn a_dev_dependency_counts() {
    let found = far_tree(
        "far-dev-dependency",
        "[package]\nname = \"demo\"\n\n[dev-dependencies]\nfar = { path = \"../far\" }\n",
        &[],
    );
    assert_eq!(only(&found), repeated_in_demo());
}

#[test]
fn a_dependency_s_dependency_counts_and_its_dev_dependency_does_not() {
    let demo = "[package]\nname = \"demo\"\n\n[dependencies]\nmid.workspace = true\n";
    let mid =
        |section: &str| format!("[package]\nname = \"mid\"\n\n[{section}]\nfar.workspace = true\n");
    let normal = mid("dependencies");
    let dev = mid("dev-dependencies");
    let mid_lib = ("crates/mid/src/lib.rs", "//! Between demo and far.\n");
    let found = far_tree(
        "far-through",
        demo,
        &[("crates/mid/Cargo.toml", &normal), mid_lib],
    );
    assert_eq!(only(&found), repeated_in_demo());
    let found = far_tree(
        "far-through-dev",
        demo,
        &[("crates/mid/Cargo.toml", &dev), mid_lib],
    );
    assert_eq!(found, []);
}

#[test]
fn a_word_the_words_rule_forbids() {
    let words = EDIT_WORDS.replace("\"Edit the thing\"", "\"Edit the Book\"");
    assert_eq!(
        one("forbidden", &[("crates/demo/src/edit/words.rs", &words)]),
        (
            Rule::Forbidden,
            "crates/demo/src/edit/words.rs".to_owned(),
            4
        )
    );
}

/// The editor's code with a literal of more than one word on its line 7.
fn edit_with_words() -> String {
    EDIT.replace(
        "pub fn title() -> String {",
        "pub fn title() -> String {\n    let _ = \"{n} more things\";",
    )
}

/// The root's code with a literal of more than one word on its line 11.
fn lib_with_words() -> String {
    LIB.replace(
        "    let _ = style;",
        "    let _ = style;\n    let _ = \"{n} more things\";",
    )
}

#[test]
fn a_line_that_names_a_part_covers_that_part() {
    let found = findings(&tree(
        "part-inside",
        &[
            ("tools/strings/crates.tsv", "demo/src/edit\n"),
            ("crates/demo/src/edit/mod.rs", &edit_with_words()),
        ],
    ));
    let [finding] = found.as_slice() else {
        panic!("one finding, not {found:#?}");
    };
    assert_eq!(
        (
            finding.rule,
            finding.path.display().to_string(),
            finding.line
        ),
        (Rule::Outside, "crates/demo/src/edit/mod.rs".to_owned(), 7)
    );
}

#[test]
fn a_line_that_names_a_part_leaves_the_rest_of_the_crate_out() {
    let root = tree(
        "part-outside",
        &[
            ("tools/strings/crates.tsv", "demo/src/edit\n"),
            ("crates/demo/src/lib.rs", &lib_with_words()),
        ],
    );
    let report = check(&root).expect("the check runs");
    assert_eq!(report.findings, []);
    assert_eq!(report.crates, ["demo/src/edit"]);
    assert_eq!(report.words_files, 1);
}

#[test]
fn a_part_named_as_a_module_takes_its_rs_file() {
    let lib = LIB.replace("pub mod edit;", "#[path = \"edit.rs\"]\npub mod edit;");
    let found = findings(&tree(
        "part-module-file",
        &[
            ("tools/strings/crates.tsv", "demo/src/edit\n"),
            ("crates/demo/src/lib.rs", &lib),
            ("crates/demo/src/edit.rs", &edit_with_words()),
        ],
    ));
    assert!(
        found
            .iter()
            .any(|f| f.rule == Rule::Outside && f.path == Path::new("crates/demo/src/edit.rs")),
        "{found:#?}"
    );
}

#[test]
fn a_line_that_starts_with_a_bang_passes_a_part_over() {
    let root = tree(
        "part-skipped",
        &[
            ("tools/strings/crates.tsv", "demo\n!demo/src/edit\n"),
            ("crates/demo/src/edit/mod.rs", &edit_with_words()),
        ],
    );
    let report = check(&root).expect("the check runs");
    assert_eq!(report.findings, []);
    assert_eq!(report.words_files, 1);
}

#[test]
fn a_part_the_table_names_must_hold_a_file() {
    let root = tree(
        "missing-part",
        &[("tools/strings/crates.tsv", "demo/src/none-such\n")],
    );
    let err = check(&root).expect_err("an empty part stops the check");
    assert!(err.contains("demo/src/none-such"), "{err}");
}

#[test]
fn a_crate_the_table_lists_must_exist() {
    let root = tree(
        "missing-crate",
        &[("tools/strings/crates.tsv", "demo\nnone-such\n")],
    );
    let err = check(&root).expect_err("an unknown crate stops the check");
    assert!(err.contains("none-such"), "{err}");
}

#[test]
fn the_tables_start_as_the_record_says() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crates = vtium_strings::check::Cover::read(&dir.join("crates.tsv"))
        .expect("crates.tsv")
        .crates;
    assert!(
        crates.contains(&"vtium-config-tab-settings".to_owned()),
        "{crates:?}"
    );
    let text = fs::read_to_string(dir.join("forbidden.tsv")).expect("forbidden.tsv");
    let rows = vtium_strings::rules::read_forbidden(&text).expect("its rows");
    let words: Vec<&str> = rows.iter().map(|r| r.word.as_str()).collect();
    for word in ["book", "chapter", "frit", "frits", "the helper"] {
        assert!(
            words.contains(&word),
            "forbidden.tsv starts with {word:?}: {words:?}"
        );
    }
    assert!(
        rows.iter()
            .all(|r| !r.instead.is_empty() && !r.source.is_empty())
    );
}
