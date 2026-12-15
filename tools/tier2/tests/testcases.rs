//! The test cases' run on a tree of baselines written here: each test case
//! in each configuration, skipped with its reason where it narrows them,
//! and judged against its baseline, approved or not.

use std::fs;
use std::path::PathBuf;

use vtium_testcases::{Narrowed, TestCase};
use vtium_tier2::ppm::{self, Image};
use vtium_tier2::report::{CaseReport, Status};
use vtium_tier2::testcases::{self, Configuration, Store};

fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("testcases")
        .join(name);
    if d.exists() {
        fs::remove_dir_all(&d).unwrap();
    }
    fs::create_dir_all(&d).unwrap();
    d
}

/// Two configurations in unifont, on a color display and on a 1-bit one.
fn configs() -> Vec<Configuration> {
    testcases::configurations(
        "color\tunifont\t16\tcolor\tcpu\t-\nmono\tunifont\t16\t1-bit\tcpu\t-\n",
    )
    .unwrap()
}

/// The repository's `text/ascii`, as `group/id`, narrowed to `narrowed`
/// when it is given.
fn case(id: &str, narrowed: Option<&[&str]>) -> TestCase {
    let mut c = vtium_testcases::cases()
        .iter()
        .find(|c| c.id == "text/ascii")
        .unwrap()
        .clone();
    c.id = id.to_owned();
    c.configurations = narrowed.map(|names| Narrowed {
        names: names.iter().map(|n| (*n).to_owned()).collect(),
        reason: "it judges color alone".to_owned(),
    });
    c
}

/// Each case's report from a run of `cases` in `configs` against the
/// baselines in `tree`, with `unapproved` not yet approved.
fn run(
    tree: &std::path::Path,
    cases: &[TestCase],
    configs: &[Configuration],
    unapproved: &[String],
) -> Vec<CaseReport> {
    let planned = testcases::plan(cases, configs);
    let (baselines, out) = (tree.join("baselines"), tree.join("out"));
    let store = Store {
        baselines: &baselines,
        unapproved,
        out: &out,
        root: tree,
    };
    testcases::check_lists(&planned, &store).unwrap();
    testcases::run(&planned, &store).unwrap()
}

fn status(reports: &[CaseReport], name: &str) -> (Status, String) {
    let r = reports
        .iter()
        .find(|r| r.name == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    (r.status, r.note.clone().unwrap_or_default())
}

#[test]
fn the_committed_configurations_read() {
    let text =
        fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("configurations.tsv"))
            .unwrap();
    let configs = testcases::configurations(&text).unwrap();
    let names: Vec<&str> = configs.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "unifont",
            "unifont-1bit",
            "outline",
            "tier3-text-19",
            "tier3-text-38",
            "acceptance-outline"
        ]
    );
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert_eq!(testcases::load_configurations(&root).unwrap(), configs);
}

// A vt-frit configuration names a font set of the VT review whose every
// file tier 2 pins a copy of: a set that names a file it does not pin, or
// a name that is no set, is refused.
#[test]
fn a_vt_frit_configuration_names_a_font_set_tier_2_can_draw() {
    let tree = dir("vt-frit");
    let frits = tree.join("tools/vt/sections/frits");
    fs::create_dir_all(&frits).unwrap();
    fs::create_dir_all(tree.join("tools/tier2")).unwrap();
    fs::write(
        frits.join("pinned.vtfrit"),
        "name=pinned\nsource=outline:/usr/share/fonts/TTF/DejaVuSansMono.ttf\n",
    )
    .unwrap();
    fs::write(
        frits.join("terminus.vtfrit"),
        "name=terminus\nsource=file:/usr/share/kbd/consolefonts/ter-v16n.psf.gz\n",
    )
    .unwrap();
    let tsv = tree.join("tools/tier2/configurations.tsv");
    for (name, why) in [
        ("pinned", None),
        ("terminus", Some("tier 2 pins no copy of")),
        ("absent", Some("absent.vtfrit")),
    ] {
        fs::write(&tsv, format!("{name}\tvt-frit\t16\tcolor\tcpu\t-\n")).unwrap();
        match (testcases::load_configurations(&tree), why) {
            (Ok(c), None) => assert_eq!(c[0].name, name),
            (Err(e), Some(why)) => assert!(e.contains(why), "{name}: {e}"),
            (got, _) => panic!("{name}: {got:?}"),
        }
    }
}

// A test case that names none of the configurations is named, with the
// configurations it runs in and its reason, so it is not left undrawn
// unseen; one that names a configuration, or none at all, is not.
#[test]
fn a_test_case_drawn_in_no_configuration_is_named() {
    let cases = [
        case("t/elsewhere", Some(&["tier3-only", "vt-only"])),
        case("t/narrowed", Some(&["color"])),
        case("t/all", None),
    ];
    let undrawn = testcases::undrawn(&cases, &configs());
    let named: Vec<(&str, &str)> = undrawn
        .iter()
        .map(|(c, why)| (c.id.as_str(), why.as_str()))
        .collect();
    assert_eq!(
        named,
        [(
            "t/elsewhere",
            "it runs only in tier3-only, vt-only: it judges color alone"
        )]
    );
}

#[test]
fn a_malformed_configuration_is_refused() {
    for (row, why) in [
        ("a\tunifont\t16\tcolor\tcpu", "want NAME"),
        ("a\tunifont\t20\tcolor\tcpu\t-", "multiple of 16"),
        ("a\toutline\t19\tcolor\tcpu\t-", "draws at 16"),
        ("a\tterminus\t16\tcolor\tcpu\t-", "is not unifont"),
        ("a\tunifont\t16\tgray\tcpu\t-", "not color or 1-bit"),
        ("a\tunifont\t16\t1-bit\tcpu,gpu\t-", "depth reduction"),
        ("a\tunifont\t16\tcolor\tgpu\t-", "not cpu or cpu,gpu"),
        ("A\tunifont\t16\tcolor\tcpu\t-", "lowercase"),
    ] {
        let e = testcases::configurations(row).unwrap_err();
        assert!(e.contains(why), "{row:?}: {e}");
    }
    let e =
        testcases::configurations("a\tunifont\t16\tcolor\tcpu\t-\na\tunifont\t32\tcolor\tcpu\t-")
            .unwrap_err();
    assert!(e.contains("listed twice"), "{e}");
    assert!(testcases::configurations("# none\n").is_err());
}

// A test case that names its configurations runs in those, and in each of
// the others it is skipped with its reason; one that names none runs in
// every configuration.
#[test]
fn a_narrowed_test_case_is_skipped_with_its_reason_where_it_does_not_run() {
    let tree = dir("narrowed");
    let cases = [
        case("t/narrowed", Some(&["color", "tier3-only"])),
        case("t/all", None),
    ];
    let configs = configs();
    let planned = testcases::plan(&cases, &configs);
    let written = testcases::record(&planned, &tree.join("baselines"), "drawn here").unwrap();
    assert_eq!(written, ["color/t/narrowed", "color/t/all", "mono/t/all"]);
    let reports = run(&tree, &cases, &configs, &[]);
    let (st, note) = status(&reports, "mono/t/narrowed");
    assert_eq!(st, Status::Skip);
    assert_eq!(
        note,
        "skipped: the test case runs only in color: it judges color alone"
    );
    for name in ["color/t/narrowed", "color/t/all", "mono/t/all"] {
        assert_eq!(status(&reports, name).0, Status::Pass, "{name}");
    }
    assert!(Status::Skip.passes());
    // a narrowing that names none of tier 2's configurations skips them all
    let elsewhere = [case("t/elsewhere", Some(&["tier3-only"]))];
    let planned = testcases::plan(&elsewhere, &configs);
    assert!(planned.iter().all(|p| p.skip.as_deref()
        == Some("the test case runs in none of tier 2's configurations: it judges color alone")));
}

// An approved baseline judges its case: a pixel that moved fails it. Listed
// as unapproved, the same difference is noted and fails nothing.
#[test]
fn a_moved_pixel_fails_an_approved_baseline_and_is_noted_on_an_unapproved_one() {
    let tree = dir("moved");
    let cases = [case("t/a", None)];
    let configs = configs();
    let planned = testcases::plan(&cases, &configs);
    testcases::record(&planned, &tree.join("baselines"), "drawn here").unwrap();
    let list = fs::read_to_string(tree.join("baselines/unapproved.tsv")).unwrap();
    assert!(
        list.ends_with("color/t/a\tdrawn here\nmono/t/a\tdrawn here\n"),
        "{list}"
    );
    let path = tree.join("baselines/color/t/a.ppm");
    let img = ppm::parse(&fs::read(&path).unwrap()).unwrap();
    let mut rgb = img.rgb().to_vec();
    rgb[(5 * img.width() as usize + 3) * 3] ^= 0x40;
    let moved = Image::new(img.width(), img.height(), rgb).unwrap();
    fs::write(&path, moved.to_ppm()).unwrap();

    let reports = run(&tree, &cases, &configs, &[]);
    let (st, _) = status(&reports, "color/t/a");
    assert_eq!(st, Status::Fail);
    assert_eq!(status(&reports, "mono/t/a").0, Status::Pass);
    assert!(tree.join("out/testcases/diff/color/t/a.ppm").exists());

    let unapproved = ["color/t/a".to_owned()];
    let reports = run(&tree, &cases, &configs, &unapproved);
    let (st, note) = status(&reports, "color/t/a");
    assert_eq!(st, Status::Unapproved);
    assert!(note.contains("judged, it would be fail"), "{note}");
}

// A case with no baseline is missing and names the command that records
// it; a baseline that no case draws is missing too; record keeps a
// baseline that exists.
#[test]
fn a_missing_baseline_names_its_record_command_and_record_keeps_what_exists() {
    let tree = dir("missing");
    let cases = [case("t/a", None)];
    let configs = configs();
    let reports = run(&tree, &cases, &configs, &[]);
    let (st, note) = status(&reports, "color/t/a");
    assert_eq!(st, Status::Missing);
    assert_eq!(
        note,
        "no baseline: `make tier2-record` draws it, unapproved"
    );

    let planned = testcases::plan(&cases, &configs);
    let baselines = tree.join("baselines");
    fs::create_dir_all(baselines.join("color/t")).unwrap();
    fs::write(baselines.join("color/t/a.ppm"), b"kept").unwrap();
    fs::write(baselines.join("color/t/gone.ppm"), b"P6 1 1 255\n\0\0\0").unwrap();
    let written = testcases::record(&planned, &baselines, "drawn here").unwrap();
    assert_eq!(written, ["mono/t/a"]);
    assert_eq!(fs::read(baselines.join("color/t/a.ppm")).unwrap(), b"kept");
    fs::write(baselines.join("color/t/a.ppm"), b"P6 1 1 255\n\0\0\0").unwrap();
    let reports = run(&tree, &cases, &configs, &["mono/t/a".to_owned()]);
    let (st, note) = status(&reports, "color/t/gone");
    assert_eq!(st, Status::Missing);
    assert_eq!(
        note,
        "a baseline that no test case draws in that configuration"
    );
    assert!(testcases::record(&planned, &baselines, "two\tfields").is_err());
}

// An unapproved row must name a case the run draws, so a row left behind
// by a removed or narrowed test case is refused before any case runs.
#[test]
fn an_unapproved_row_that_names_no_drawn_case_is_refused() {
    let tree = dir("rows");
    let cases = [case("t/narrowed", Some(&["color"]))];
    let configs = configs();
    let planned = testcases::plan(&cases, &configs);
    let (baselines, out) = (tree.join("baselines"), tree.join("out"));
    let unapproved = ["mono/t/narrowed".to_owned()];
    let store = Store {
        baselines: &baselines,
        unapproved: &unapproved,
        out: &out,
        root: &tree,
    };
    let e = testcases::check_lists(&planned, &store).unwrap_err();
    assert!(
        e.ends_with("lists mono/t/narrowed, which no test case draws in that configuration"),
        "{e}"
    );
}

/// The repository's test case `id` as it is, run in every configuration.
fn committed(id: &str) -> TestCase {
    let mut c = vtium_testcases::cases()
        .iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("no test case {id}"))
        .clone();
    c.configurations = None;
    c
}

// A test case that writes a character no font of its configuration draws
// fails, naming the character, and is not recorded: GNU Unifont leaves out
// the private-use area where Nerd Fonts' icons are, such as the Arch Linux
// logo, U+F303. A kitty placeholder, U+10EEEE, draws a picture and no text,
// so it asks for no glyph.
#[test]
fn a_test_case_writing_a_character_no_font_draws_fails_and_is_not_recorded() {
    let tree = dir("glyphless");
    let cases = [
        committed("sprites/nerd-fonts"),
        committed("pictures/kitty-placeholders"),
    ];
    let configs = configs();
    let planned = testcases::plan(&cases, &configs);
    let e = testcases::record(&planned, &tree.join("baselines"), "drawn here").unwrap_err();
    assert!(e.contains("sprites/nerd-fonts: not recorded"), "{e}");
    assert!(!tree.join("baselines/color/sprites/nerd-fonts.ppm").exists());

    let reports = run(&tree, &cases, &configs, &[]);
    let (st, note) = status(&reports, "color/sprites/nerd-fonts");
    assert_eq!(st, Status::Fail);
    assert!(
        note.contains("U+F303") && note.contains("no font of color"),
        "{note}"
    );
    assert!(!note.contains("U+0041"), "{note}");
    let (st, note) = status(&reports, "color/pictures/kitty-placeholders");
    assert_eq!(st, Status::Missing, "{note}");
}

/// How many of `img`'s pixels are `rgb`.
fn pixels_of(img: &Image, rgb: [u8; 3]) -> usize {
    img.rgb()
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|p| **p == rgb)
        .count()
}

// A test case's terminal has sixel and kitty graphics on, as the console
// starts one, so the pictures its bytes send draw: kitty-above's stripes
// are yellow, F0D21E, and blue, 2850E6, colors no text of it draws, and
// kitty-placeholders' picture has a red square, E02020, where its
// placeholder characters are.
#[test]
fn a_kitty_test_case_draws_its_pictures() {
    let configs = configs();
    for (id, rgb) in [
        ("pictures/kitty-above", [0xf0, 0xd2, 0x1e]),
        ("pictures/kitty-above", [0x28, 0x50, 0xe6]),
        ("pictures/kitty-placeholders", [0xe0, 0x20, 0x20]),
    ] {
        let cases = [committed(id)];
        for p in testcases::plan(&cases, &configs)
            .iter()
            .filter(|p| p.config.name == "color")
        {
            let img = vtium_tier2::draw::draw(&p.screen()).unwrap();
            assert!(
                pixels_of(&img, rgb) > 0,
                "{}: no pixel of {rgb:02X?}",
                p.name()
            );
        }
    }
}
