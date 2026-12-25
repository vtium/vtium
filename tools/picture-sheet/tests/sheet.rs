//! The picture sheet on a throwaway git repository of its own. The base
//! commit holds tier 2 baselines in PPM and PNG, a specimen profile with a
//! screen and a collage, and both unapproved lists. A second repository
//! holds tier 3's baselines and its unapproved list, and a third the stores
//! of text baselines. The head commits move some baselines, add others,
//! delete one, and touch files that are not baselines. The tests check
//! which baselines the sheet shows, their names and groups, the text under
//! each card, the unapproved tags, that a PPM
//! becomes a PNG of the same pixels, and that the page holds every card
//! with both of its radios.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use vtium_picture_sheet::{
    Baseline, CHANGED, Card, Change, Diff, Git, Kind, Options, Picture, Pixels, Source, Today,
    View, card_id, card_name, decode_ppm, decode_rgb, encode_png, gather, group, json_string, page,
    write,
};

mod declared;

/// Every baseline that moved or was added between two commits of the
/// repository, from every store that the later one declares.
fn changed(f: &Fixture, base: &str, head: &str) -> Vec<Baseline> {
    let git = Git::new(&f.repo.root);
    let stores = git.checked_stores(head).unwrap();
    let all: Vec<_> = stores.stores.iter().collect();
    git.changed(base, head, &all).unwrap()
}

/// A card's picture at the head commit, in its first panel.
fn after(card: &Card) -> &Picture {
    card.panels[0].after.picture().expect("a picture")
}

/// A card's picture at the base commit, in its first panel.
fn before(card: &Card) -> Option<&Picture> {
    card.panels[0].before.as_ref().and_then(View::picture)
}

/// A git repository in a folder of its own under cargo's temporary folder.
struct Repo {
    root: PathBuf,
}

impl Repo {
    fn new(name: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("picture-sheet-{name}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let repo = Repo { root };
        repo.git(&["init", "-q", "-b", "main"]);
        repo
    }

    /// Runs git in the repository with no global or system configuration,
    /// so that the user's settings do not reach the test.
    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    fn put(&self, path: &str, bytes: &[u8]) {
        let file = self.root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }

    fn remove(&self, path: &str) {
        fs::remove_file(self.root.join(path)).unwrap();
    }

    fn commit(&self, subject: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", subject]);
        self.git(&["rev-parse", "HEAD"])
    }
}

/// A P6 PPM of `width`x`height` whose pixels count up from `seed`.
fn ppm(width: u32, height: u32, seed: u8) -> Vec<u8> {
    let mut bytes = format!("P6\n{width} {height}\n255\n").into_bytes();
    bytes.extend(rgb(width, height, seed));
    bytes
}

fn rgb(width: u32, height: u32, seed: u8) -> Vec<u8> {
    (0..width * height * 3)
        .map(|i| seed.wrapping_add((i * 7) as u8))
        .collect()
}

fn png(width: u32, height: u32, seed: u8) -> Vec<u8> {
    encode_png(&Pixels {
        width,
        height,
        channels: 3,
        data: rgb(width, height, seed),
    })
    .unwrap()
}

/// The RGB pixels of a PNG, and its size.
fn decode_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut data).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgb);
    data.truncate(info.buffer_size());
    (info.width, info.height, data)
}

/// The repository of the tests, and its two commits.
struct Fixture {
    repo: Repo,
    base: String,
    head: String,
}

fn fixture(name: &str) -> Fixture {
    let repo = Repo::new(name);
    repo.put(declared::TOOLS, &declared::tools(&["tier2", "specimens"]));
    repo.put("tools/tier2/baselines/moved.ppm", &ppm(3, 2, 1));
    repo.put("tools/tier2/baselines/deleted.ppm", &ppm(2, 2, 2));
    repo.put("tools/tier2/baselines/same.png", &png(2, 2, 3));
    repo.put("tools/tier2/baselines/drawn.png", &png(2, 1, 4));
    repo.put(
        "tools/tier2/unapproved.tsv",
        b"# NAME\twhy\nmoved\tnot yet seen\n",
    );
    repo.put("tools/tier2/README.md", b"tier 2\n");
    repo.put("docs/specimens/640x480/screen-1.png", &png(4, 3, 5));
    repo.put("docs/specimens/640x480/collage.png", &png(4, 3, 6));
    repo.put("docs/specimens/640x480/README.md", b"one\n");
    repo.put(
        "docs/specimens/unapproved.tsv",
        b"# PROFILE\twhy\n320x240\tnot yet seen\n320x240-gray4\tsimulated, not yet seen\n",
    );
    let base = repo.commit("the base");

    repo.put("tools/tier2/baselines/moved.ppm", &ppm(3, 2, 9));
    repo.remove("tools/tier2/baselines/deleted.ppm");
    repo.put("tools/tier2/baselines/new.ppm", &ppm(5, 1, 10));
    repo.put("tools/tier2/baselines/drawn.png", &png(2, 1, 11));
    repo.put("tools/tier2/README.md", b"tier 2, again\n");
    repo.put("docs/specimens/640x480/screen-1.png", &png(4, 3, 12));
    repo.put("docs/specimens/640x480/collage.png", &png(4, 3, 13));
    repo.put("docs/specimens/640x480/README.md", b"two\n");
    repo.put("docs/specimens/320x240/screen-2.png", &png(2, 2, 14));
    repo.put(
        "docs/specimens/simulated/320x240-gray4/screen-1.png",
        &png(2, 2, 15),
    );
    repo.put("crates/elsewhere/baseline.ppm", &ppm(1, 1, 16));
    repo.commit("the first redraw");
    repo.put("tools/tier2/baselines/moved.ppm", &ppm(3, 2, 17));
    let head = repo.commit("the moved baseline, drawn again");
    Fixture { repo, base, head }
}

fn options(f: &Fixture) -> Options {
    Options {
        root: f.repo.root.clone(),
        base: f.base.clone(),
        head: f.head.clone(),
        notes: None,
        title: "Test sheet".to_string(),
        only: Vec::new(),
        changed: false,
    }
}

#[test]
fn the_sheet_lists_moved_and_added_baselines_and_leaves_out_the_rest() {
    let f = fixture("list");
    let baselines = changed(&f, &f.base, &f.head);
    let baseline = |change, path: &str| Baseline {
        change,
        path: path.to_string(),
    };
    assert_eq!(
        baselines,
        vec![
            baseline(Change::Added, "docs/specimens/320x240/screen-2.png"),
            baseline(Change::Moved, "docs/specimens/640x480/screen-1.png"),
            baseline(
                Change::Added,
                "docs/specimens/simulated/320x240-gray4/screen-1.png"
            ),
            baseline(Change::Moved, "tools/tier2/baselines/drawn.png"),
            baseline(Change::Moved, "tools/tier2/baselines/moved.ppm"),
            baseline(Change::Added, "tools/tier2/baselines/new.ppm"),
        ]
    );
}

#[test]
fn a_renamed_baseline_is_a_new_baseline() {
    let f = fixture("rename");
    f.repo.git(&[
        "mv",
        "tools/tier2/baselines/same.png",
        "tools/tier2/baselines/renamed.png",
    ]);
    let head = f.repo.commit("rename a baseline");
    let baselines = changed(&f, &f.head, &head);
    assert_eq!(
        baselines,
        vec![Baseline {
            change: Change::Added,
            path: "tools/tier2/baselines/renamed.png".into()
        }]
    );
}

#[test]
fn names_and_groups_follow_the_paths() {
    let stores = declared::of_the_checkout();
    let card_id = |path| card_id(&stores, path);
    let card_name = |path| card_name(&stores, path);
    let group = |path| group(&stores, path);
    assert_eq!(card_id("tools/tier2/baselines/ascii.ppm"), "tier2-ascii");
    assert_eq!(
        card_id("docs/specimens/640x480/screen-1.png"),
        "640x480-screen-1"
    );
    assert_eq!(
        card_id("docs/specimens/simulated/320x240-gray4/screen-5.png"),
        "simulated-320x240-gray4-screen-5"
    );
    assert_eq!(card_name("tools/tier2/baselines/ascii.ppm"), "ascii");
    assert_eq!(
        card_name("docs/specimens/640x480/screen-1.png"),
        "640x480-screen-1"
    );
    assert_eq!(group("tools/tier2/baselines/ascii.ppm"), "Tier 2");
    assert_eq!(
        group("tools/testcases/baselines/tier2/outline/attributes/strike.ppm"),
        "Tier 2: test cases, outline"
    );
    assert_eq!(
        group("tools/testcases/baselines/tier1/frame/attributes/strike.txt"),
        "Tier 1: test cases"
    );
    assert_eq!(
        group("tools/conformance/corpus/baselines-frame/autowrap.txt"),
        "Tier 1"
    );
    assert_eq!(
        card_name("tools/testcases/baselines/tier1/frame/attributes/strike.txt"),
        "frame/attributes/strike"
    );
    assert_eq!(
        group("docs/specimens/simulated/320x240-gray4/screen-5.png"),
        "Specimens: simulated-320x240-gray4"
    );
}

#[test]
fn cards_come_in_order_with_their_text_and_tags() {
    let f = fixture("cards");
    let sheet = gather(&options(&f)).unwrap();
    let seen: Vec<_> = sheet
        .cards
        .iter()
        .map(|c| {
            (
                c.group.as_str(),
                c.name.as_str(),
                c.change,
                c.unapproved.is_some(),
                c.why.as_str(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        vec![
            ("Tier 2", "new", Change::Added, false, "the first redraw"),
            ("Tier 2", "drawn", Change::Moved, false, "the first redraw"),
            ("Tier 2", "moved", Change::Moved, true, "not yet seen"),
            (
                "Specimens: 320x240",
                "320x240-screen-2",
                Change::Added,
                true,
                "not yet seen"
            ),
            (
                "Specimens: 640x480",
                "640x480-screen-1",
                Change::Moved,
                false,
                "the first redraw"
            ),
            (
                "Specimens: simulated-320x240-gray4",
                "simulated-320x240-gray4-screen-1",
                Change::Added,
                true,
                "simulated, not yet seen"
            ),
        ]
    );
    assert!(
        sheet
            .cards
            .iter()
            .all(|c| before(c).is_some() == (c.change == Change::Moved))
    );
}

#[test]
fn a_notes_file_gives_the_text_under_its_baselines() {
    let f = fixture("notes");
    let notes = f.repo.root.join("notes.tsv");
    fs::write(
        &notes,
        "# path\ttext\ntools/tier2/baselines/new.ppm\tA new case, <b>bold</b> as text.\n",
    )
    .unwrap();
    let sheet = gather(&Options {
        notes: Some(notes),
        ..options(&f)
    })
    .unwrap();
    let why = |name: &str| {
        sheet
            .cards
            .iter()
            .find(|c| c.name == name)
            .unwrap()
            .why
            .clone()
    };
    assert_eq!(why("new"), "A new case, <b>bold</b> as text.");
    assert_eq!(why("drawn"), "the first redraw");
    assert!(page(&sheet).contains("A new case, &lt;b&gt;bold&lt;/b&gt; as text."));
}

#[test]
fn a_ppm_becomes_a_png_of_the_same_pixels() {
    let f = fixture("pixels");
    let sheet = gather(&options(&f)).unwrap();
    let moved = sheet.cards.iter().find(|c| c.name == "moved").unwrap();
    assert_eq!(decode_png(&after(moved).png), (3, 2, rgb(3, 2, 17)));
    assert_eq!(
        decode_png(&before(moved).unwrap().png),
        (3, 2, rgb(3, 2, 1))
    );
    let new = sheet.cards.iter().find(|c| c.name == "new").unwrap();
    assert_eq!((after(new).width, after(new).height), (5, 1));
    assert_eq!(decode_png(&after(new).png), (5, 1, rgb(5, 1, 10)));
    // A PNG baseline goes on the sheet as it is.
    let drawn = sheet.cards.iter().find(|c| c.name == "drawn").unwrap();
    assert_eq!(after(drawn).png, png(2, 1, 11));
}

#[test]
fn a_ppm_header_may_hold_comments_and_a_smaller_maximum() {
    let mut bytes = b"P6 # a comment\n2 # another\n1\n15\n".to_vec();
    bytes.extend([0, 15, 5, 15, 0, 10]);
    let pixels = decode_ppm(&bytes).unwrap();
    assert_eq!((pixels.width, pixels.height, pixels.channels), (2, 1, 3));
    assert_eq!(pixels.data, vec![0, 255, 85, 255, 0, 170]);
    assert!(decode_ppm(b"P3\n1 1\n255\n0 0 0\n").is_err());
    assert!(decode_ppm(b"P6\n2 2\n255\n\0\0\0").is_err());
}

#[test]
fn the_page_holds_every_card_with_both_radios() {
    let f = fixture("page");
    let sheet = gather(&options(&f)).unwrap();
    let html = page(&sheet);
    assert_eq!(sheet.cards.len(), 6);
    for card in &sheet.cards {
        let id = &card.id;
        assert!(
            html.contains(&format!("<article class=\"c\" id=\"{id}\">")),
            "{id}"
        );
        assert!(
            html.contains(&format!(
                "<input type=\"radio\" name=\"{id}\" value=\"ok\"> Approved"
            )),
            "{id}"
        );
        assert!(
            html.contains(&format!(
                "<input type=\"radio\" name=\"{id}\" value=\"no\"> Not approved"
            )),
            "{id}"
        );
        assert!(html.contains(&format!("<textarea data-n=\"{id}\"")), "{id}");
        assert!(
            html.contains(&format!(
                "{{\"id\":{},\"name\":{},",
                json_string(id),
                json_string(&card.name)
            )),
            "{id}"
        );
    }
    assert_eq!(html.matches("<span class=\"tag\">new</span>").count(), 3);
    assert_eq!(
        html.matches("<span class=\"tag p\">unapproved</span>")
            .count(),
        3
    );
    assert_eq!(html.matches("img/before-").count(), 3);
    assert!(!html.contains("__"), "a marker is left in the page");
    assert!(html.contains(&format!("picture-sheet:{}..{}", &f.base[..9], &f.head[..9])));
}

#[test]
fn write_puts_the_page_the_pictures_and_the_list_in_the_folder() {
    let f = fixture("write");
    let out = f.repo.root.join("out");
    fs::create_dir_all(out.join("img")).unwrap();
    fs::write(out.join("img/after-stale.png"), b"from an earlier sheet").unwrap();
    fs::write(out.join("img/diff-stale.png"), b"from an earlier sheet").unwrap();
    let sheet = gather(&options(&f)).unwrap();
    let written = write(&sheet, &out).unwrap();
    let served: Vec<_> = written
        .files
        .iter()
        .map(|(served, _)| served.as_str())
        .collect();
    assert_eq!(served[0], "index.html");
    // The page, an after for each card, and a before and a changed-pixels
    // picture for each of the three moved cards.
    assert_eq!(served.len(), 1 + 6 + 3 + 3);
    assert!(served.contains(&"img/diff-tier2-moved.png"));
    assert!(served.contains(&"img/before-tier2-moved.png"));
    assert!(served.contains(&"img/after-tier2-new.png"));
    assert!(!out.join("img/after-stale.png").exists());
    assert!(!out.join("img/diff-stale.png").exists());
    for (_, path) in &written.files {
        assert!(path.is_absolute() && path.is_file(), "{}", path.display());
    }
    let json = fs::read_to_string(out.join("files.json")).unwrap();
    assert!(json.starts_with("[{\"as\": \"index.html\", \"path\": \"/"));
    assert_eq!(json.matches("\"as\":").count(), served.len());
    let before = fs::read(out.join("img/before-tier2-moved.png")).unwrap();
    assert_eq!(decode_png(&before), (3, 2, rgb(3, 2, 1)));
}

#[test]
fn the_page_sizes_each_picture_by_the_display_ratio_without_smoothing() {
    let f = fixture("dpr");
    let html = page(&gather(&options(&f)).unwrap());
    assert!(html.contains("devicePixelRatio"), "no scaling script");
    assert!(html.contains("(resolution:"), "no watch for a ratio change");
    assert!(
        html.contains("image-rendering:pixelated"),
        "pictures smooth"
    );
    assert!(html.contains("one image pixel per screen pixel"));
    // Without script, each image keeps its pixel size as CSS pixels.
    assert!(html.contains("width=\"") && html.contains("height=\""));
}

#[test]
fn text_never_ends_the_script() {
    assert_eq!(
        json_string("a</script>\"\\\n"),
        "\"a\\u003c/script>\\\"\\\\\\n\""
    );
}

#[test]
fn an_unknown_commit_is_an_error() {
    let f = fixture("unknown");
    let err = gather(&Options {
        base: "no-such-commit".into(),
        ..options(&f)
    })
    .unwrap_err();
    assert!(
        err.to_string().contains("no-such-commit names no commit"),
        "{err}"
    );
}

#[test]
fn a_moved_baseline_shows_its_changed_pixels_and_their_count() {
    let repo = Repo::new("diff");
    repo.put(declared::TOOLS, &declared::tools(&["tier2", "specimens"]));
    repo.put("tools/tier2/unapproved.tsv", b"# NAME\twhy\n");
    repo.put("docs/specimens/unapproved.tsv", b"# PROFILE\twhy\n");
    // Black 4x3 pictures. At the head, (1, 0) differs in all three channels
    // and (3, 2) in its blue alone; the PNG pair differs at (0, 1).
    let black = |w: u32, h: u32| {
        let mut bytes = format!("P6\n{w} {h}\n255\n").into_bytes();
        bytes.extend(vec![0; (w * h * 3) as usize]);
        bytes
    };
    let header = "P6\n4 3\n255\n".len();
    let mut dots = black(4, 3);
    dots[header + 3..header + 6].copy_from_slice(&[200, 100, 50]);
    dots[header + 11 * 3 + 2] = 1;
    let gray = |v: [u8; 4]| {
        encode_png(&Pixels {
            width: 2,
            height: 2,
            channels: 1,
            data: v.to_vec(),
        })
        .unwrap()
    };
    repo.put("tools/tier2/baselines/dots.ppm", &black(4, 3));
    repo.put("tools/tier2/baselines/resized.ppm", &black(2, 2));
    repo.put(
        "docs/specimens/640x480/screen-1.png",
        &gray([10, 20, 30, 40]),
    );
    let base = repo.commit("the base");
    repo.put("tools/tier2/baselines/dots.ppm", &dots);
    repo.put("tools/tier2/baselines/resized.ppm", &black(3, 2));
    repo.put(
        "docs/specimens/640x480/screen-1.png",
        &gray([10, 20, 99, 40]),
    );
    let head = repo.commit("two dots, a wider picture, a gray pixel");
    let options = Options {
        root: repo.root.clone(),
        base,
        head,
        notes: None,
        title: "Diff sheet".to_string(),
        only: Vec::new(),
        changed: false,
    };
    let sheet = gather(&options).unwrap();
    let card = |name: &str| sheet.cards.iter().find(|c| c.name == name).unwrap();

    let Some(Diff::Pixels { count, picture }) = &card("dots").panels[0].diff else {
        panic!("dots has no changed-pixels picture");
    };
    assert_eq!(*count, 2);
    let mut expected = vec![0; 4 * 3 * 3];
    expected[3..6].copy_from_slice(&CHANGED);
    expected[11 * 3..12 * 3].copy_from_slice(&CHANGED);
    assert_eq!(decode_png(&picture.png), (4, 3, expected));

    let Some(Diff::Pixels { count, picture }) = &card("640x480-screen-1").panels[0].diff else {
        panic!("the gray specimen has no changed-pixels picture");
    };
    assert_eq!(*count, 1);
    let mut expected = vec![0; 2 * 2 * 3];
    expected[6..9].copy_from_slice(&CHANGED);
    assert_eq!(decode_png(&picture.png), (2, 2, expected));

    assert!(matches!(
        card("resized").panels[0].diff,
        Some(Diff::Sizes {
            before: (2, 2),
            after: (3, 2)
        })
    ));

    let html = page(&sheet);
    assert!(html.contains("<span class=\"px\">2 px differ</span>"));
    assert!(html.contains("<span class=\"px\">1 px differ</span>"));
    assert!(html.contains("<span class=\"px\">sizes differ: 2×2 before, 3×2 after</span>"));
    assert!(html.contains("<img src=\"img/diff-tier2-dots.png\" width=\"4\" height=\"3\""));
    assert!(!html.contains("img/diff-tier2-resized.png"));

    let out = repo.root.join("out");
    let written = write(&sheet, &out).unwrap();
    let served: Vec<_> = written.files.iter().map(|(s, _)| s.as_str()).collect();
    assert!(served.contains(&"img/diff-tier2-dots.png"));
    assert!(!served.contains(&"img/diff-tier2-resized.png"));
}

#[test]
fn a_png_with_alpha_compares_by_its_colour_alone() {
    let rgba = |a: u8| {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, 1, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[1, 2, 3, a]).unwrap();
        writer.finish().unwrap();
        out
    };
    let pixels = decode_rgb("x.png", &rgba(255)).unwrap();
    assert_eq!((pixels.channels, pixels.data.clone()), (3, vec![1, 2, 3]));
    assert_eq!(pixels, decode_rgb("x.png", &rgba(0)).unwrap());
}

/// A repository of tier 3 baselines. At the base it holds three screens of
/// one variant, a tier 2 baseline, tier 3's README and a tolerance file. At the
/// head one screen moved, another variant's screen is new, the tier 2 baseline
/// moved, and tier 3's unapproved list names the new screen, a screen that
/// did not move, and a screen that does not exist.
fn tier3_fixture(name: &str) -> Fixture {
    let repo = Repo::new(name);
    repo.put(declared::TOOLS, &declared::tools(&["tier2", "tier3"]));
    repo.put("tools/tier2/unapproved.tsv", b"# NAME\twhy\n");
    repo.put("tools/tier3/baselines/2d-1280x800/sgr.png", &png(3, 2, 1));
    repo.put("tools/tier3/baselines/2d-1280x800/cjk.png", &png(2, 2, 2));
    repo.put(
        "tools/tier3/baselines/2d-1280x800/blocks.png",
        &png(2, 2, 3),
    );
    repo.put("tools/tier3/baselines/README.md", b"baselines\n");
    repo.put("tools/tier3/baselines/builtin-font/login.tol", b"0\n");
    repo.put("tools/tier2/baselines/ascii.ppm", &ppm(2, 1, 4));
    repo.put("tools/tier3/unapproved.tsv", b"# VARIANT/SCREEN\twhy\n");
    let base = repo.commit("the base");
    repo.put("tools/tier3/baselines/2d-1280x800/sgr.png", &png(3, 2, 9));
    repo.put(
        "tools/tier3/baselines/usb-keyboards/identify.png",
        &png(4, 1, 5),
    );
    repo.put("tools/tier2/baselines/ascii.ppm", &ppm(2, 1, 6));
    repo.put("tools/tier3/baselines/README.md", b"baselines, again\n");
    repo.put("tools/tier3/baselines/builtin-font/login.tol", b"1\n");
    repo.put(
        "tools/tier3/unapproved.tsv",
        b"# VARIANT/SCREEN\twhy\n\
usb-keyboards/identify\tnew with vtium identify\n\
2d-1280x800/cjk\tmoves with the grid at rest\n\
2d-1280x800/gone\tnamed, never drawn\n",
    );
    let head = repo.commit("tier 3 redraws");
    Fixture { repo, base, head }
}

#[test]
fn tier3_baselines_that_moved_or_were_added_are_listed() {
    let f = tier3_fixture("tier3-list");
    let baselines = changed(&f, &f.base, &f.head);
    let paths: Vec<_> = baselines
        .iter()
        .map(|g| (g.change, g.path.as_str()))
        .collect();
    assert_eq!(
        paths,
        vec![
            (Change::Moved, "tools/tier2/baselines/ascii.ppm"),
            (Change::Moved, "tools/tier3/baselines/2d-1280x800/sgr.png"),
            (
                Change::Added,
                "tools/tier3/baselines/usb-keyboards/identify.png"
            ),
        ]
    );
}

#[test]
fn tier3_names_and_groups_follow_the_variant_and_the_screen() {
    let stores = declared::of_the_checkout();
    let path = "tools/tier3/baselines/gl-1280x800-ghostty/sgr.png";
    assert_eq!(card_id(&stores, path), "tier3-gl-1280x800-ghostty-sgr");
    assert_eq!(card_name(&stores, path), "gl-1280x800-ghostty/sgr");
    assert_eq!(group(&stores, path), "Tier 3: gl-1280x800-ghostty");
}

#[test]
fn tier3_cards_come_by_variant_with_the_unapproved_reason_as_their_text() {
    let f = tier3_fixture("tier3-cards");
    let sheet = gather(&options(&f)).unwrap();
    let seen: Vec<_> = sheet
        .cards
        .iter()
        .map(|c| {
            (
                c.group.as_str(),
                c.name.as_str(),
                c.change,
                c.unapproved.is_some(),
                c.why.as_str(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        vec![
            ("Tier 2", "ascii", Change::Moved, false, "tier 3 redraws"),
            (
                "Tier 3: 2d-1280x800",
                "2d-1280x800/sgr",
                Change::Moved,
                false,
                "tier 3 redraws"
            ),
            (
                "Tier 3: 2d-1280x800",
                "2d-1280x800/cjk",
                Change::Listed,
                true,
                "moves with the grid at rest"
            ),
            (
                "Tier 3: usb-keyboards",
                "usb-keyboards/identify",
                Change::Added,
                true,
                "new with vtium identify"
            ),
        ]
    );
    let card = |name: &str| sheet.cards.iter().find(|c| c.name == name).unwrap();
    // A baseline that only the list names shows its picture at the head alone.
    let cjk = card("2d-1280x800/cjk");
    assert!(before(cjk).is_none() && cjk.panels[0].diff.is_none());
    assert_eq!(after(cjk).png, png(2, 2, 2));
    assert!(matches!(
        card("2d-1280x800/sgr").panels[0].diff,
        Some(Diff::Pixels { count: 6, .. })
    ));
    let html = page(&sheet);
    assert!(html.contains("<article class=\"c\" id=\"tier3-2d-1280x800-cjk\">"));
    assert!(html.contains("<span class=\"px\">the same at both commits</span>"));
    // The contents link each group's heading, with its number of cards.
    assert!(html.contains("<h2 id=\"g-tier-3-2d-1280x800\">Tier 3: 2d-1280x800 <button"));
    assert!(html.contains("<a href=\"#g-tier-3-2d-1280x800\">Tier 3: 2d-1280x800</a> 2"));
    assert!(html.contains("<a href=\"#g-tier-3-usb-keyboards\">Tier 3: usb-keyboards</a> 1"));
}

#[test]
fn a_notes_row_wins_over_the_unapproved_reason() {
    let f = tier3_fixture("tier3-notes");
    let notes = f.repo.root.join("notes.tsv");
    fs::write(
        &notes,
        "tools/tier3/baselines/2d-1280x800/cjk.png\tAccepted on 2026-12-09.\n",
    )
    .unwrap();
    let sheet = gather(&Options {
        notes: Some(notes),
        ..options(&f)
    })
    .unwrap();
    let cjk = sheet
        .cards
        .iter()
        .find(|c| c.name == "2d-1280x800/cjk")
        .unwrap();
    assert_eq!(cjk.why, "Accepted on 2026-12-09.");
}

#[test]
fn an_unapproved_row_that_names_no_baseline_is_reported() {
    let f = tier3_fixture("tier3-missing");
    let sheet = gather(&options(&f)).unwrap();
    assert_eq!(
        sheet.missing,
        vec!["tools/tier3/unapproved.tsv: 2d-1280x800/gone".to_string()]
    );
    assert!(sheet.cards.iter().all(|c| c.name != "2d-1280x800/gone"));
    let html = page(&sheet);
    assert!(
        html.contains("<li><code>tools/tier3/unapproved.tsv: 2d-1280x800/gone</code></li>"),
        "{html}"
    );
}

#[test]
fn only_tier3_leaves_the_other_sources_out() {
    let f = tier3_fixture("tier3-only");
    let sheet = gather(&Options {
        only: vec![Source::parse("tier3").unwrap()],
        changed: false,
        ..options(&f)
    })
    .unwrap();
    let names: Vec<_> = sheet.cards.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "2d-1280x800/sgr",
            "2d-1280x800/cjk",
            "usb-keyboards/identify"
        ]
    );
    let sheet = gather(&Options {
        only: vec![Source::Tier2],
        changed: false,
        ..options(&f)
    })
    .unwrap();
    let names: Vec<_> = sheet.cards.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, vec!["ascii"]);
    assert!(sheet.missing.is_empty());
    assert!(Source::parse("tier4").is_err());
}

/// A repository of every store that a wave of renames moved, under its new
/// name, with text baselines. At the base it holds a TUI screen and a
/// snapshot that no list names, a listed snapshot of two screens with
/// their attributes, a listed walk snapshot, tier 1's case in two views
/// and a scenario, a vtium-render picture and a tier 2 baseline, each of
/// them listed. At the head the unlisted snapshot's second screen moved.
fn text_fixture(name: &str) -> Fixture {
    let repo = Repo::new(name);
    repo.put(
        declared::TOOLS,
        &declared::tools(&["conformance", "render", "tier2"]),
    );
    repo.put(declared::APP, declared::APP_STORES.as_bytes());
    let screens = "crates/app/tests/screens";
    repo.put(&format!("{screens}/help-6x2.txt"), b"ab\n\n");
    repo.put(&format!("{screens}/approved-6x2.txt"), b"cd\n\n");
    repo.put(
        &format!("{screens}/unapproved.tsv"),
        b"# NAME\twhy\nhelp-6x2\tthe Help tab, not yet approved\n",
    );
    let tab = "crates/app-tab-x/tests/snapshots";
    repo.put(
        &format!("{tab}/two.txt"),
        "== map 4x2 ==\nab  \n─┐  \n-- attributes without color --\nrr..\nb...\n== large 3x1 ==\nxyz\n-- attributes without color --\n...\n".as_bytes(),
    );
    repo.put(
        &format!("{tab}/settled.txt"),
        b"== map 2x1 ==\nab\n== large 2x1 ==\ncd\n",
    );
    repo.put(
        &format!("{tab}/unapproved.tsv"),
        b"# NAME\twhy\ntwo\tnot yet approved\n",
    );
    let walk = "crates/app/tests/scenarios/snapshots";
    repo.put(
        &format!("{walk}/any.about.txt"),
        b"== map machine, 3\xc3\x971: any.about (keys: F1)\nabc\n",
    );
    repo.put(
        &format!("{walk}/unapproved.tsv"),
        b"any.about\twalked, not yet approved\n",
    );
    repo.put(
        "tools/conformance/corpus/baselines/case.txt",
        b"size 4x3\nrow 0 |ab|\n",
    );
    repo.put(
        "tools/conformance/corpus/baselines-frame/case.txt",
        b"frame 1\n",
    );
    repo.put(
        "tools/conformance/unapproved.tsv",
        b"case\tnot reviewed yet\nsc\tnot reviewed yet\n",
    );
    repo.put("tools/conformance/scenarios/sc.transcript", b"> a\n< b\n");
    repo.put("crates/vtium-render/tests/pictures/p.ppm", &ppm(2, 2, 1));
    repo.put(
        "crates/vtium-render/tests/pictures/unapproved.tsv",
        b"p\tnot reviewed\n",
    );
    repo.put("tools/tier2/baselines/still.ppm", &ppm(1, 1, 2));
    repo.put("tools/tier2/unapproved.tsv", b"still\tnot reviewed\n");
    let base = repo.commit("the base");
    repo.put(
        &format!("{tab}/settled.txt"),
        b"== map 2x1 ==\nab\n== large 2x1 ==\nce\n",
    );
    let head = repo.commit("a screen moves");
    Fixture { repo, base, head }
}

#[test]
fn every_store_under_its_new_name_shows_its_unapproved_and_moved_baselines() {
    let f = text_fixture("text-cards");
    let sheet = gather(&options(&f)).unwrap();
    let seen: Vec<_> = sheet
        .cards
        .iter()
        .map(|c| {
            (
                c.group.as_str(),
                c.name.as_str(),
                c.change,
                c.unapproved
                    .as_ref()
                    .map(|r| (r.list.as_str(), r.name.as_str())),
            )
        })
        .collect();
    let row = |list, name| Some((list, name));
    assert_eq!(
        seen,
        vec![
            (
                "Tier 1",
                "corpus/baselines-frame/case",
                Change::Listed,
                row("tools/conformance/unapproved.tsv", "case")
            ),
            (
                "Tier 1",
                "corpus/baselines/case",
                Change::Listed,
                row("tools/conformance/unapproved.tsv", "case")
            ),
            (
                "Tier 1: scenarios",
                "scenarios/sc",
                Change::Listed,
                row("tools/conformance/unapproved.tsv", "sc")
            ),
            (
                "Tier 2",
                "still",
                Change::Listed,
                row("tools/tier2/unapproved.tsv", "still")
            ),
            (
                "vtium-render's pictures",
                "p",
                Change::Listed,
                row("crates/vtium-render/tests/pictures/unapproved.tsv", "p")
            ),
            (
                "app's screens",
                "help-6x2",
                Change::Listed,
                row("crates/app/tests/screens/unapproved.tsv", "help-6x2")
            ),
            (
                "app's walk",
                "app/walk/any.about",
                Change::Listed,
                row(
                    "crates/app/tests/scenarios/snapshots/unapproved.tsv",
                    "any.about"
                )
            ),
            (
                "app-tab-x's snapshots",
                "app-tab-x/settled",
                Change::Moved,
                None
            ),
            (
                "app-tab-x's snapshots",
                "app-tab-x/two",
                Change::Listed,
                row("crates/app-tab-x/tests/snapshots/unapproved.tsv", "two")
            ),
        ]
    );
    assert!(sheet.missing.is_empty(), "{:?}", sheet.missing);
    let card = |name: &str| sheet.cards.iter().find(|c| c.name == name).unwrap();
    // Tier 1's state baselines show as their text.
    assert!(
        matches!(&card("corpus/baselines/case").panels[0].after, View::Text(t) if t == "size 4x3\nrow 0 |ab|\n")
    );
    // Each screen of a snapshot is drawn by vtium in unifont, 8x16 pixels
    // a cell, under its caption, at its grid's size.
    let two = card("app-tab-x/two");
    let sizes: Vec<_> = two
        .panels
        .iter()
        .map(|p| {
            (
                p.caption.as_str(),
                p.after.picture().map(|p| (p.width, p.height)),
            )
        })
        .collect();
    assert_eq!(
        sizes,
        vec![("map 4x2", Some((32, 32))), ("large 3x1", Some((24, 16)))]
    );
    let screen = card("help-6x2");
    assert_eq!(screen.panels.len(), 1);
    assert_eq!((after(screen).width, after(screen).height), (48, 32));
    // Only the screen that moved shows a before and its changed pixels.
    let settled = card("app-tab-x/settled");
    assert!(settled.panels[0].before.is_none() && settled.panels[0].diff.is_none());
    assert!(settled.panels[1].before.is_some());
    assert!(matches!(settled.panels[1].diff, Some(Diff::Pixels { count, .. }) if count > 0));
    assert!(sheet.cards.iter().all(|c| c.name != "approved-6x2"));

    let html = page(&sheet);
    assert!(html.contains(&format!(
        "\"list\":{},\"row\":{}",
        json_string("crates/app-tab-x/tests/snapshots/unapproved.tsv"),
        json_string("two")
    )));
    assert!(html.contains("<p class=\"cap\">large 3x1</p>"));
    assert!(html.contains("<img src=\"img/1/after-app-tab-x-two.png\" width=\"24\" height=\"16\""));
    assert!(html.contains("<pre>size 4x3\nrow 0 |ab|\n</pre>"));
    assert!(html.contains("data-g=\"g-app-s-screens\">Approve the group"));
    let out = f.repo.root.join("out");
    let written = write(&sheet, &out).unwrap();
    let served: Vec<_> = written.files.iter().map(|(s, _)| s.as_str()).collect();
    assert!(served.contains(&"img/1/diff-app-tab-x-settled.png"));
    assert!(served.contains(&"img/1/before-app-tab-x-settled.png"));
    assert!(!served.contains(&"img/before-app-tab-x-settled.png"));
    let drawn = fs::read(out.join("img/after-app-tab-x-two.png")).unwrap();
    assert_eq!(decode_png(&drawn).0, 32);
}

/// The acceptance test cases' screen baselines, each a case's screen after
/// a step, are a store of their own beside app's screens: a
/// baseline its list names shows by its case and step, drawn from its
/// text, and an approved one that did not move does not show.
#[test]
fn an_acceptance_test_case_s_unapproved_screen_baseline_shows() {
    let repo = Repo::new("acceptance");
    repo.put(declared::APP, declared::APP_CASES.as_bytes());
    let store = "crates/app/tests/acceptance/baselines";
    repo.put(
        &format!("{store}/looks/a-look/step-2.txt"),
        b"ab 
cd 
",
    );
    repo.put(
        &format!("{store}/fonts/a-font/step-6.txt"),
        b"ef
",
    );
    repo.put(
        &format!("{store}/unapproved.tsv"),
        b"# NAME\twhy\nlooks/a-look/step-2\twritten by a bless run\n",
    );
    let base = repo.commit("the base");
    let f = Fixture {
        repo,
        head: base.clone(),
        base,
    };
    let sheet = gather(&options(&f)).unwrap();
    let seen: Vec<_> = sheet
        .cards
        .iter()
        .map(|c| {
            (
                c.group.as_str(),
                c.name.as_str(),
                c.unapproved
                    .as_ref()
                    .map(|r| (r.list.as_str(), r.name.as_str())),
            )
        })
        .collect();
    assert_eq!(
        seen,
        vec![(
            "app's screens",
            "looks/a-look/step-2",
            Some((
                "crates/app/tests/acceptance/baselines/unapproved.tsv",
                "looks/a-look/step-2"
            ))
        )]
    );
    // a screen of 3 by 2 cells, drawn in unifont at 8x16 pixels a cell
    let card = &sheet.cards[0];
    assert_eq!((after(card).width, after(card).height), (24, 32));
}

#[test]
fn only_the_text_sources_leave_the_pictures_out() {
    let f = text_fixture("text-only");
    let sheet = gather(&Options {
        only: vec![Source::Screens, Source::Snapshots],
        changed: false,
        ..options(&f)
    })
    .unwrap();
    let groups: std::collections::BTreeSet<_> =
        sheet.cards.iter().map(|c| c.group.as_str()).collect();
    assert_eq!(
        groups.into_iter().collect::<Vec<_>>(),
        vec!["app's screens", "app's walk", "app-tab-x's snapshots"]
    );
    assert!(Source::parse("snapshots").is_ok() && Source::parse("render").is_ok());
}

#[test]
fn approvals_take_their_rows_off_the_lists_and_leave_the_rest() {
    use vtium_picture_sheet::apply::apply;
    let f = text_fixture("apply");
    let root = &f.repo.root;
    let tab = "crates/app-tab-x/tests/snapshots/unapproved.tsv";
    fs::write(
        root.join(tab),
        "# NAME\twhy\ntwo\tnot yet approved\nthree\tnor this\n",
    )
    .unwrap();
    // the page's whole verdict text, pasted, with its rows at the end
    let text = format!(
        "approved: app-tab-x/two, help-6x2\nnot approved: none\n\n# picture-sheet approvals: each row LIST<TAB>NAME\n{tab}\ttwo\ncrates/app/tests/screens/unapproved.tsv\thelp-6x2\ntools/tier2/unapproved.tsv\tnever-listed\n"
    );
    let applied = apply(root, &text).unwrap();
    assert_eq!(
        fs::read_to_string(root.join(tab)).unwrap(),
        "# NAME\twhy\nthree\tnor this\n"
    );
    assert_eq!(
        fs::read_to_string(root.join("crates/app/tests/screens/unapproved.tsv")).unwrap(),
        "# NAME\twhy\n"
    );
    assert_eq!(applied.removed.len(), 2);
    assert_eq!(applied.removed[tab], vec!["two".to_string()]);
    assert_eq!(
        applied.absent,
        vec!["tools/tier2/unapproved.tsv\tnever-listed".to_string()]
    );
    // Once applied, the sheet no longer shows the approved baselines.
    let approved = f.repo.commit("approved");
    let sheet = gather(&Options {
        head: approved,
        ..options(&f)
    })
    .unwrap();
    assert!(
        sheet
            .cards
            .iter()
            .all(|c| c.name != "help-6x2" && c.name != "app-tab-x/two")
    );
    // A list outside the checkout is refused.
    let err = apply(root, "../elsewhere/unapproved.tsv\ttwo\n").unwrap_err();
    assert!(
        err.to_string().contains("not a path under the checkout"),
        "{err}"
    );
    assert!(apply(root, "/etc/unapproved.tsv\ttwo\n").is_err());
}

/// The unapproved lists of the text stores in this checkout name only
/// baselines that are there, so a removed screen leaves no row behind.
#[test]
fn the_checkouts_text_lists_name_only_baselines_on_disk() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let stores = declared::of_the_checkout();
    let mut lists = 0;
    for store in stores.stores.iter().filter(|s| s.kind == Kind::Screen) {
        let there: std::collections::BTreeSet<_> = stores
            .files()
            .iter()
            .filter(|f| store.holds(f))
            .map(|f| store.key_of(f))
            .collect();
        lists += 1;
        let text = fs::read_to_string(root.join(&store.list)).unwrap();
        for name in vtium_picture_sheet::list_rows(&store.list, &text)
            .unwrap()
            .keys()
        {
            assert!(
                there.contains(name),
                "{} names {name}, which is no baseline there",
                store.list
            );
        }
    }
    assert!(lists > 0, "no list of a text store was read");
}

/// A store that goes with its owner's folder is named on the page, and a
/// store that vanishes alone stops the sheet.
#[test]
fn a_store_that_left_is_named_and_one_that_vanished_stops_the_sheet() {
    let f = text_fixture("left");
    let screens = "crates/app/tests/screens";
    f.repo.git(&["rm", "-q", "-r", screens]);
    let vanished = Options {
        head: f.repo.commit("the screens vanish"),
        ..options(&f)
    };
    let error = gather(&vanished).expect_err("a vanished store").0;
    assert!(
        error.contains(&format!(
            "crates/app/baseline-stores.conf: the store screens is declared, and its list {screens}/unapproved.tsv is gone."
        )),
        "{error}"
    );
    // the sheet's own check of one source stops too
    let only = Options {
        only: vec![Source::Tier2],
        ..vanished
    };
    assert!(gather(&only).is_err());

    // the whole of app leaves, its declaration included
    f.repo
        .git(&["rm", "-q", "-r", "crates/app", "crates/app-tab-x"]);
    let gone = Options {
        head: f.repo.commit("app moves to a repository of its own"),
        ..options(&f)
    };
    let sheet = gather(&gone).unwrap();
    assert_eq!(
        sheet.left,
        [
            "crates/app/tests/screens/unapproved.tsv: 2 baselines",
            "crates/app/tests/scenarios/snapshots/unapproved.tsv: 1 baselines",
            "crates/app-tab-x/tests/snapshots/unapproved.tsv: 2 baselines",
        ]
    );
    assert!(
        page(&sheet)
            .contains("<li><code>crates/app/tests/screens/unapproved.tsv: 2 baselines</code></li>")
    );
    assert!(
        sheet
            .cards
            .iter()
            .all(|c| !c.path.starts_with("crates/app"))
    );
    // a sheet between two commits that hold the same stores says nothing
    let still = gather(&options(&f)).unwrap();
    assert!(still.left.is_empty() && !page(&still).contains("gone at the second"));
}

/// A repository whose tier 2 holds `stale`, listed as unapproved, `fresh`,
/// listed too, and `plain`, which no list names.
fn today_fixture(name: &str) -> Fixture {
    let repo = Repo::new(name);
    repo.put(declared::TOOLS, &declared::tools(&["tier2"]));
    repo.put("tools/tier2/baselines/stale.ppm", &ppm(3, 2, 1));
    repo.put("tools/tier2/baselines/fresh.ppm", &ppm(3, 2, 2));
    repo.put("tools/tier2/baselines/plain.ppm", &ppm(3, 2, 3));
    repo.put(
        "tools/tier2/unapproved.tsv",
        b"# NAME\twhy\nstale\tnot yet seen\nfresh\tnot yet seen\n",
    );
    let base = repo.commit("the base");
    repo.put("tools/tier2/README.md", b"tier 2\n");
    let head = repo.commit("the head");
    Fixture { repo, base, head }
}

fn cards_by_name(f: &Fixture) -> Result<Vec<Card>, String> {
    gather(&options(f)).map(|s| s.cards).map_err(|e| e.0)
}

#[test]
fn an_unapproved_baseline_that_differs_from_todays_drawing_stops_the_sheet() {
    let f = today_fixture("today-differs");
    f.repo
        .put("tools/tier2/out/actual/fresh.ppm", &ppm(3, 2, 2));
    f.repo
        .put("tools/tier2/out/actual/stale.ppm", &ppm(3, 2, 99));
    let error = cards_by_name(&f).expect_err("the stale baseline stops the sheet");
    assert!(
        error.contains("tools/tier2/baselines/stale.ppm: 6 pixels differ")
            && error
                .contains("cp tools/tier2/out/actual/stale.ppm tools/tier2/baselines/stale.ppm"),
        "{error}"
    );
    assert!(!error.contains("fresh.ppm"), "{error}");

    // redrawn, the sheet builds and says the baseline is today's drawing
    f.repo
        .put("tools/tier2/baselines/stale.ppm", &ppm(3, 2, 99));
    f.repo.commit("redrawn");
    let head = f.repo.git(&["rev-parse", "HEAD"]);
    let sheet = gather(&Options {
        head,
        ..options(&f)
    })
    .unwrap();
    let today = |name: &str| {
        sheet
            .cards
            .iter()
            .find(|c| c.name == name)
            .map(|c| c.today.clone())
    };
    assert_eq!(today("stale"), Some(Today::Same));
    assert_eq!(today("fresh"), Some(Today::Same));
}

#[test]
fn a_baseline_with_no_drawing_of_today_says_so_on_its_card() {
    let f = today_fixture("today-missing");
    f.repo
        .put("tools/tier2/out/actual/fresh.ppm", &ppm(3, 2, 2));
    let sheet = gather(&options(&f)).unwrap();
    let card = |name: &str| sheet.cards.iter().find(|c| c.name == name).unwrap();
    assert_eq!(
        card("stale").today,
        Today::Missing("tools/tier2/out/actual/stale.ppm".to_string())
    );
    assert_eq!(card("fresh").today, Today::Same);
    let page = page(&sheet);
    assert!(
        page.contains("not held against today&#39;s drawing")
            || page.contains("not held against today's drawing"),
        "the page says nothing of the missing drawing"
    );
}

#[test]
fn a_store_with_no_drawing_of_today_is_left_as_it_is() {
    let f = fixture("today-none");
    let sheet = gather(&Options {
        only: vec![Source::Specimens],
        changed: false,
        ..options(&f)
    })
    .unwrap();
    assert!(!sheet.cards.is_empty());
    assert!(sheet.cards.iter().all(|c| c.today == Today::Unchecked));
}

/// The count of cards, of verdict rows and of entries in the script's card
/// list that a page holds.
fn page_counts(sheet: &vtium_picture_sheet::Sheet) -> (usize, usize, usize) {
    let html = page(sheet);
    let list = html.split("const C=").nth(1).unwrap();
    let list = &list[..list.find("];").unwrap()];
    (
        html.matches("<article class=\"c\"").count(),
        html.matches("<div class=\"v\">").count(),
        list.matches("{\"id\":").count(),
    )
}

#[test]
fn changed_leaves_out_the_baselines_that_only_an_unapproved_list_names() {
    let f = tier3_fixture("tier3-changed");
    let mut o = Options {
        only: vec![Source::parse("tier3").unwrap()],
        ..options(&f)
    };
    let all = gather(&o).unwrap();
    assert_eq!(page_counts(&all), (3, 3, 3));
    o.changed = true;
    let changed = gather(&o).unwrap();
    let names: Vec<_> = changed.cards.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["2d-1280x800/sgr", "usb-keyboards/identify"]);
    assert_eq!(page_counts(&changed), (2, 2, 2));
    // a list row that names no baseline is still reported
    assert_eq!(changed.missing, all.missing);
}
