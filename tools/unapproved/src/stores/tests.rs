use super::*;

/// A declaration of two stores of a crate `app`: a tab's snapshots, and
/// the screens of its test cases.
const APP: &str = "\
# the stores of app
book = design/app/

[tab]
source = snapshots
kind = screen
baselines = crates/app-tab/tests/snapshots/*.txt
list = crates/app-tab/tests/snapshots/unapproved.tsv
key = name
write = tests
package = app-tab
rows = bless

[cases]
source = screens
kind = screen
baselines = crates/app/tests/cases/**/*.txt
list = crates/app/tests/cases/unapproved.tsv
key = path
write = tests
package = app
binary = cases
test = every_case
with = helper other
asked = it takes long
";

const DECLARED: &str = "crates/app/baseline-stores.conf";

/// The files of a tree that holds what [`APP`] declares.
const TREE: [&str; 6] = [
    DECLARED,
    "crates/app-tab/tests/snapshots/one.txt",
    "crates/app-tab/tests/snapshots/map.tsv",
    "crates/app-tab/tests/snapshots/unapproved.tsv",
    "crates/app/tests/cases/a/step-1.txt",
    "crates/app/tests/cases/unapproved.tsv",
];

fn tree(files: &[&str], declaration: &str) -> Result<Stores, Error> {
    Stores::read(files.iter().map(|f| (*f).to_owned()).collect(), |_| {
        Ok(declaration.to_owned())
    })
}

fn app() -> Stores {
    tree(&TREE, APP).unwrap_or_else(|e| panic!("{e}"))
}

/// The faults of a tree of `files` with the declaration `declaration`.
fn faults(files: &[&str], declaration: &str) -> String {
    match tree(files, declaration).and_then(Stores::checked) {
        Ok(_) => String::new(),
        Err(e) => e.to_string(),
    }
}

fn without(gone: &str) -> Vec<&'static str> {
    TREE.into_iter().filter(|f| !f.starts_with(gone)).collect()
}

#[test]
fn a_declaration_gives_each_store_its_fields() {
    let app = app();
    assert_eq!(app.books, ["design/app/"]);
    let names: Vec<&str> = app.stores.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["tab", "cases"]);
    let cases = app.named("cases").expect("the store cases");
    assert_eq!(
        (cases.source, cases.kind, cases.key),
        (Source::Screens, Kind::Screen, Key::Below)
    );
    assert_eq!(
        cases.step,
        Step::Tests {
            package: "app".into(),
            binary: Some("cases".into()),
            test: Some("every_case".into()),
            with: vec!["helper".into(), "other".into()],
        }
    );
    assert_eq!(cases.asked.as_deref(), Some("it takes long"));
    assert_eq!((cases.bless_lists, cases.build()), (false, Some("tests")));
    assert_eq!(app.stores.first().map(|s| s.bless_lists), Some(true));
}

#[test]
fn a_line_a_store_does_not_take_is_refused_with_its_file_and_line() {
    let refusal = |from: &str, to: &str| match tree(&TREE, &APP.replacen(from, to, 1)) {
        Ok(_) => panic!("{to:?} is taken"),
        Err(e) => e.to_string(),
    };
    for (from, to, why) in [
        (
            "kind = screen",
            "kind = photo",
            "conf:4: the store tab: photo is not image, screen or text",
        ),
        (
            "source = snapshots",
            "source = tier4",
            "conf:4: the store tab: tier4 is not tier1, ",
        ),
        (
            "key = name",
            "key = stem",
            "conf:4: the store tab: stem is not name, path, profile or case",
        ),
        (
            "write = tests",
            "write = hand",
            "conf:4: the store tab: hand is not tests, make, ",
        ),
        (
            "rows = bless",
            "rows = step",
            "conf:4: the store tab: rows is bless or left out",
        ),
        (
            "package = app-tab\n",
            "",
            "conf:4: the store tab: it has no line package = VALUE.",
        ),
        (
            "rows = bless",
            "folder = x",
            "conf:12: the store tab takes no key folder here",
        ),
        (
            "rows = bless",
            "key = name",
            "conf:12: the store tab takes no key key here",
        ),
        (
            "snapshots/unapproved.tsv",
            "snapshots/list.tsv",
            "conf:4: the store tab: its list is not a file named unapproved.tsv",
        ),
        ("rows = bless", "rows", "conf:12: this line is no [STORE]"),
        ("book = ", "books = ", "conf:2: this line is no [STORE]"),
    ] {
        let said = refusal(from, to);
        assert!(said.starts_with("crates/app/baseline-stores."), "{said}");
        assert!(said.contains(why), "{to:?}: {said}");
    }
}

#[test]
fn a_tree_that_holds_what_it_declares_has_no_fault() {
    assert_eq!(faults(&TREE, APP), "");
    assert_eq!(app().checked().map(|s| s.files().len()), Ok(6));
}

#[test]
fn a_store_that_vanishes_while_its_section_stays_is_a_fault() {
    let said = faults(&without("crates/app-tab/"), APP);
    assert_eq!(
        said,
        "crates/app/baseline-stores.conf: the store tab is declared, and its list crates/app-tab/tests/snapshots/unapproved.tsv is gone. Put the store back, or take its section out as well if it was removed on purpose."
    );
    let said = faults(&without("crates/app-tab/tests/snapshots/one.txt"), APP);
    assert!(
        said.contains("the store tab is declared, and no baseline matches crates/app-tab/tests/snapshots/*.txt."),
        "{said}"
    );
}

#[test]
fn a_store_whose_section_vanishes_while_it_stays_is_a_fault() {
    let said = faults(&without(DECLARED), APP);
    for part in [
        "crates/app-tab/tests/snapshots/unapproved.tsv is the list of no declared store.",
        "crates/app/tests/cases/unapproved.tsv is the list of no declared store.",
        "crates/app-tab/tests/snapshots holds baselines of no declared store, 1 in all.",
    ] {
        assert!(said.contains(part), "{said}");
    }
}

#[test]
fn a_program_s_stores_leave_with_its_folder_and_are_named() {
    // everything of app is gone, its declaration included
    assert_eq!(faults(&without("crates/app"), APP), "");
    let later = tree(&without("crates/app"), APP).unwrap_or_else(|e| panic!("{e}"));
    let before = app();
    let left: Vec<(&str, usize)> = before
        .left(&later)
        .iter()
        .map(|(s, n)| (s.name.as_str(), *n))
        .collect();
    assert_eq!(left, [("tab", 1), ("cases", 1)]);
    assert_eq!(before.left(&app()), []);
}

#[test]
fn two_stores_that_share_a_name_or_a_list_are_a_fault() {
    let twice = APP.replace("[cases]", "[tab]");
    assert!(faults(&TREE, &twice).contains("the store tab shares its name or its list"));
}

#[test]
fn a_list_names_a_baseline_by_its_file_its_path_its_profile_or_its_case() {
    let store = |key: &str, baselines: &str| {
        let text = format!(
            "[x]\nsource = tier1\nkind = text\nkey = {key}\nbaselines = {baselines}\nlist = unapproved.tsv\nwrite = nothing\nhow = by hand\nrows = bless\n"
        );
        match tree(&[DECLARED], &text) {
            Ok(mut stores) => stores.stores.remove(0),
            Err(e) => panic!("{e}"),
        }
    };
    let name = store("name", "corpus/baselines*/*.txt corpus/runs/*.transcript");
    assert_eq!(name.root(), "corpus/");
    assert_eq!(name.key_of("corpus/baselines-frame/wrap.on.txt"), "wrap.on");
    assert!(name.has("corpus/runs/a.scenario") && !name.holds("corpus/runs/a.scenario"));
    assert_eq!(name.row_of("corpus/runs/a.scenario"), None);
    let path = store("path", "shots/*/*.png");
    assert_eq!(path.key_of("shots/2d-1280x800/sgr.png"), "2d-1280x800/sgr");
    let case = store("case", "cases/*/**/*.txt");
    assert_eq!(case.key_of("cases/frame/a/b.txt"), "a/b");
    assert_eq!(case.key_of("cases/frame/b.txt"), "b");
    let profile = store("profile", "specimens/**/*.png");
    assert_eq!(
        profile.key_of("specimens/simulated/320x240/one.png"),
        "320x240"
    );
    assert!(!profile.holds("specimens/320x240/collage.png"));
    // a profile's row stands for every file of its folder
    assert_eq!(
        profile.row_of("specimens/320x240/README.md").as_deref(),
        Some("320x240")
    );
    assert_eq!(profile.row_of("specimens/README.md"), None);
}

#[test]
fn a_star_stays_inside_one_name_and_two_stars_cross_folders() {
    for (pattern, path, matches) in [
        ("crates/*/tests/*.txt", "crates/a/tests/b.txt", true),
        ("crates/*/tests/*.txt", "crates/a/b/tests/c.txt", false),
        ("crates/*/tests/*.txt", "crates/a/tests/b.tsv", false),
        ("shots/**/*.png", "shots/640x480/screen-1.png", true),
        ("shots/**/*.png", "shots/simulated/320x240/a.png", true),
        ("shots/**/*.png", "shots/a.png", true),
        (
            "corpus/baselines*/*.txt",
            "corpus/baselines-frame/x.txt",
            true,
        ),
        ("corpus/baselines*/*.txt", "corpus/cases/x.txt", false),
        ("a*b*c", "aXbYc", true),
        ("a*b*c", "aXcYb", false),
        ("*.txt", ".txt", true),
    ] {
        assert_eq!(glob(pattern, path), matches, "{pattern} {path}");
    }
}
