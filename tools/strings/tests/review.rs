//! The strings review on a small tree of its own: a covered crate with a
//! words.rs that holds a constant, a format function, a text that would
//! end a script and a private text that another item names, the code that
//! shows them, and a snapshot that shows the greeting. The tests check what the collector finds for each item,
//! and that the page holds every item with its file and line and keeps a
//! text's `</script>` from ending the page's script.
//!
//! References:
//! - ADR-1514 D2: what a words item looks like.

use std::fs;
use std::path::{Path, PathBuf};

use vtium_strings::review::{self, Place};
use vtium_strings::scan::ItemKind;

const LIB: &str = r#"//! A crate whose words have moved.

pub mod words;

/// The demo screen.
pub fn show(n: usize) -> String {
    format!("{} {} {} {}", words::GREETING, words::count(n, "things"), words::SCRIPT, words::last(n))
}
"#;

const WORDS: &str = r#"//! What the demo screen says.

/// The greeting at the top of the demo screen.
pub const GREETING: &str = "Hello there, person.";

/// How many things the demo screen lists: `n` of them, each a `what`.
///
/// It shows on the second line.
#[allow(clippy::useless_format)]
pub fn count(n: usize, what: &str) -> String {
    format!("{n} {what} on the list")
}

/// A text that would end the page's script if the page held it as it is.
pub const SCRIPT: &str = "a </script> in a text";

/// The end of the list's last line, which only `last` names.
const END: &str = "and no more";

/// The list's last line, after `n` things.
pub fn last(n: usize) -> String {
    format!("{n} {END}")
}
"#;

const SNAPSHOT: &str = "== demo 40x3 ==\n Demo                                   \n   Hello there, person.                 \n";

fn tree(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("strings-review")
        .join(name);
    let _ = fs::remove_dir_all(&root);
    for (path, text) in [
        ("crates/demo/Cargo.toml", "[package]\nname = \"demo\"\n"),
        ("crates/demo/src/lib.rs", LIB),
        ("crates/demo/src/words.rs", WORDS),
        ("crates/demo/tests/snapshots/demo-40x3.txt", SNAPSHOT),
        ("tools/strings/crates.tsv", "# the covered crates\ndemo\n"),
    ] {
        let file = root.join(path);
        fs::create_dir_all(file.parent().expect("a file has a folder"))
            .expect("the folder is made");
        fs::write(&file, text).expect("the file is written");
    }
    root
}

#[test]
fn the_collector_finds_a_constant_and_a_format_function() {
    let found = review::collect(&tree("collect")).expect("the review runs");
    assert_eq!((found.words_files, found.items.len()), (1, 5));
    let item = |name: &str| {
        found
            .items
            .iter()
            .find(|i| i.name == name)
            .unwrap_or_else(|| panic!("{name} is collected"))
    };

    let greeting = item("GREETING");
    assert_eq!(greeting.id, "demo::words::GREETING");
    assert_eq!(greeting.kind, ItemKind::Const);
    assert_eq!(
        (greeting.file.as_str(), greeting.line),
        ("crates/demo/src/words.rs", 4)
    );
    assert_eq!(greeting.texts, ["Hello there, person."]);
    assert_eq!(greeting.doc, "The greeting at the top of the demo screen.");
    assert_eq!(greeting.group, "demo");
    assert_eq!(
        greeting.shown_by,
        [Place {
            label: "demo › show".to_owned(),
            file: "crates/demo/src/lib.rs".to_owned(),
            line: 7,
        }]
    );
    assert_eq!(
        greeting.snapshot,
        Some(Place {
            label: "Hello there, person.".to_owned(),
            file: "crates/demo/tests/snapshots/demo-40x3.txt".to_owned(),
            line: 3,
        })
    );

    let count = item("count");
    assert_eq!(count.kind, ItemKind::Fn);
    assert_eq!(count.line, 10);
    assert_eq!(count.params, ["n", "what"]);
    assert_eq!(count.texts, ["{n} {what} on the list"]);
    assert_eq!(
        count.doc,
        "How many things the demo screen lists: `n` of them, each a `what`.\n\nIt shows on the second line."
    );
    assert_eq!(count.snapshot, None);

    // a private item that only another item of the words.rs names
    assert_eq!(
        item("END").shown_by,
        [Place {
            label: "demo › words › last".to_owned(),
            file: "crates/demo/src/words.rs".to_owned(),
            line: 22,
        }]
    );
}

#[test]
fn the_page_holds_every_item_with_its_file_and_line() {
    let found = review::collect(&tree("page")).expect("the review runs");
    let page = review::page(&found);
    assert_eq!(page.matches("{\"id\":").count(), found.items.len());
    for item in &found.items {
        let at = format!("\"file\":\"{}\",\"line\":{}", item.file, item.line);
        assert!(page.contains(&at), "the page names {at}");
    }
    assert!(page.contains("\"root\":"), "the page names its checkout");
    assert!(
        !page.contains("/*DATA*/"),
        "the data took the template's slot"
    );
}

#[test]
fn the_page_escapes_a_script_end_in_a_text() {
    let page = review::page(&review::collect(&tree("script")).expect("the review runs"));
    // the template's own closing tag, and none from the text
    assert_eq!(page.matches("</script>").count(), 1);
    assert!(page.contains(r"a \u003c/script\u003e in a text"));
}
