//! The picture sheet on a throwaway git repository of its own. The base
//! commit holds tier 2 goldens in PPM and PNG, a specimen profile with a
//! screen and a collage, and both provisional lists. The head commits move
//! some goldens, add others, delete one, and touch files that are not
//! goldens. The tests check which goldens the sheet shows, their names and
//! groups, the text under each card, the provisional tags, that a PPM
//! becomes a PNG of the same pixels, and that the page holds every card
//! with both of its radios.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use vtium_picture_sheet::{
    CHANGED, Change, Diff, Git, Golden, Options, Pixels, card_name, decode_ppm, decode_rgb,
    encode_png, gather, group, image_name, json_string, page, write,
};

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
    repo.put("tools/tier2/goldens/moved.ppm", &ppm(3, 2, 1));
    repo.put("tools/tier2/goldens/deleted.ppm", &ppm(2, 2, 2));
    repo.put("tools/tier2/goldens/same.png", &png(2, 2, 3));
    repo.put("tools/tier2/goldens/drawn.png", &png(2, 1, 4));
    repo.put(
        "tools/tier2/provisional.tsv",
        b"# NAME\twhy\nmoved\tnot yet seen\n",
    );
    repo.put("tools/tier2/README.md", b"tier 2\n");
    repo.put("docs/specimens/640x480/screen-1.png", &png(4, 3, 5));
    repo.put("docs/specimens/640x480/collage.png", &png(4, 3, 6));
    repo.put("docs/specimens/640x480/README.md", b"one\n");
    repo.put(
        "docs/specimens/provisional.tsv",
        b"# PROFILE\twhy\n320x240\tnot yet seen\n320x240-gray4\tsimulated, not yet seen\n",
    );
    let base = repo.commit("the base");

    repo.put("tools/tier2/goldens/moved.ppm", &ppm(3, 2, 9));
    repo.remove("tools/tier2/goldens/deleted.ppm");
    repo.put("tools/tier2/goldens/new.ppm", &ppm(5, 1, 10));
    repo.put("tools/tier2/goldens/drawn.png", &png(2, 1, 11));
    repo.put("tools/tier2/README.md", b"tier 2, again\n");
    repo.put("docs/specimens/640x480/screen-1.png", &png(4, 3, 12));
    repo.put("docs/specimens/640x480/collage.png", &png(4, 3, 13));
    repo.put("docs/specimens/640x480/README.md", b"two\n");
    repo.put("docs/specimens/320x240/screen-2.png", &png(2, 2, 14));
    repo.put(
        "docs/specimens/simulated/320x240-gray4/screen-1.png",
        &png(2, 2, 15),
    );
    repo.put("crates/elsewhere/golden.ppm", &ppm(1, 1, 16));
    repo.commit("the first redraw");
    repo.put("tools/tier2/goldens/moved.ppm", &ppm(3, 2, 17));
    let head = repo.commit("the moved golden, drawn again");
    Fixture { repo, base, head }
}

fn options(f: &Fixture) -> Options {
    Options {
        root: f.repo.root.clone(),
        base: f.base.clone(),
        head: f.head.clone(),
        notes: None,
        title: "Test sheet".to_string(),
    }
}

#[test]
fn the_sheet_lists_moved_and_added_goldens_and_leaves_out_the_rest() {
    let f = fixture("list");
    let goldens = Git::new(&f.repo.root).goldens(&f.base, &f.head).unwrap();
    let golden = |change, path: &str| Golden {
        change,
        path: path.to_string(),
    };
    assert_eq!(
        goldens,
        vec![
            golden(Change::Added, "docs/specimens/320x240/screen-2.png"),
            golden(Change::Moved, "docs/specimens/640x480/screen-1.png"),
            golden(
                Change::Added,
                "docs/specimens/simulated/320x240-gray4/screen-1.png"
            ),
            golden(Change::Moved, "tools/tier2/goldens/drawn.png"),
            golden(Change::Moved, "tools/tier2/goldens/moved.ppm"),
            golden(Change::Added, "tools/tier2/goldens/new.ppm"),
        ]
    );
}

#[test]
fn a_renamed_golden_is_a_new_golden() {
    let f = fixture("rename");
    f.repo.git(&[
        "mv",
        "tools/tier2/goldens/same.png",
        "tools/tier2/goldens/renamed.png",
    ]);
    let head = f.repo.commit("rename a golden");
    let goldens = Git::new(&f.repo.root).goldens(&f.head, &head).unwrap();
    assert_eq!(
        goldens,
        vec![Golden {
            change: Change::Added,
            path: "tools/tier2/goldens/renamed.png".into()
        }]
    );
}

#[test]
fn names_and_groups_follow_the_paths() {
    assert_eq!(
        image_name("tools/tier2/goldens/ascii.ppm"),
        "tier2-ascii.png"
    );
    assert_eq!(
        image_name("docs/specimens/640x480/screen-1.png"),
        "640x480-screen-1.png"
    );
    assert_eq!(
        image_name("docs/specimens/simulated/320x240-gray4/screen-5.png"),
        "simulated-320x240-gray4-screen-5.png"
    );
    assert_eq!(card_name("tools/tier2/goldens/ascii.ppm"), "ascii");
    assert_eq!(
        card_name("docs/specimens/640x480/screen-1.png"),
        "640x480-screen-1"
    );
    assert_eq!(group("tools/tier2/goldens/ascii.ppm"), "Tier 2");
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
                c.provisional,
                c.why.as_str(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        vec![
            ("Tier 2", "new", Change::Added, false, "the first redraw"),
            ("Tier 2", "drawn", Change::Moved, false, "the first redraw"),
            (
                "Tier 2",
                "moved",
                Change::Moved,
                true,
                "the moved golden, drawn again"
            ),
            (
                "Specimens: 320x240",
                "320x240-screen-2",
                Change::Added,
                true,
                "the first redraw"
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
                "the first redraw"
            ),
        ]
    );
    assert!(
        sheet
            .cards
            .iter()
            .all(|c| c.before.is_some() == (c.change == Change::Moved))
    );
}

#[test]
fn a_notes_file_gives_the_text_under_its_goldens() {
    let f = fixture("notes");
    let notes = f.repo.root.join("notes.tsv");
    fs::write(
        &notes,
        "# path\ttext\ntools/tier2/goldens/new.ppm\tA new case, <b>bold</b> as text.\n",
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
    assert_eq!(decode_png(&moved.after.png), (3, 2, rgb(3, 2, 17)));
    assert_eq!(
        decode_png(&moved.before.as_ref().unwrap().png),
        (3, 2, rgb(3, 2, 1))
    );
    let new = sheet.cards.iter().find(|c| c.name == "new").unwrap();
    assert_eq!((new.after.width, new.after.height), (5, 1));
    assert_eq!(decode_png(&new.after.png), (5, 1, rgb(5, 1, 10)));
    // A PNG golden goes on the sheet as it is.
    let drawn = sheet.cards.iter().find(|c| c.name == "drawn").unwrap();
    assert_eq!(drawn.after.png, png(2, 1, 11));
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
                "<input type=\"radio\" name=\"{id}\" value=\"ok\"> Accepted"
            )),
            "{id}"
        );
        assert!(
            html.contains(&format!(
                "<input type=\"radio\" name=\"{id}\" value=\"no\"> Not accepted"
            )),
            "{id}"
        );
        assert!(html.contains(&format!("<textarea data-n=\"{id}\"")), "{id}");
        assert!(
            html.contains(&format!(
                "{{\"id\":{},\"name\":{}}}",
                json_string(id),
                json_string(&card.name)
            )),
            "{id}"
        );
    }
    assert_eq!(html.matches("<span class=\"tag\">new</span>").count(), 3);
    assert_eq!(
        html.matches("<span class=\"tag p\">provisional</span>")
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
fn a_moved_golden_shows_its_changed_pixels_and_their_count() {
    let repo = Repo::new("diff");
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
    repo.put("tools/tier2/goldens/dots.ppm", &black(4, 3));
    repo.put("tools/tier2/goldens/resized.ppm", &black(2, 2));
    repo.put(
        "docs/specimens/640x480/screen-1.png",
        &gray([10, 20, 30, 40]),
    );
    let base = repo.commit("the base");
    repo.put("tools/tier2/goldens/dots.ppm", &dots);
    repo.put("tools/tier2/goldens/resized.ppm", &black(3, 2));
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
    };
    let sheet = gather(&options).unwrap();
    let card = |name: &str| sheet.cards.iter().find(|c| c.name == name).unwrap();

    let Some(Diff::Pixels { count, picture }) = &card("dots").diff else {
        panic!("dots has no changed-pixels picture");
    };
    assert_eq!(*count, 2);
    let mut expected = vec![0; 4 * 3 * 3];
    expected[3..6].copy_from_slice(&CHANGED);
    expected[11 * 3..12 * 3].copy_from_slice(&CHANGED);
    assert_eq!(decode_png(&picture.png), (4, 3, expected));

    let Some(Diff::Pixels { count, picture }) = &card("640x480-screen-1").diff else {
        panic!("the gray specimen has no changed-pixels picture");
    };
    assert_eq!(*count, 1);
    let mut expected = vec![0; 2 * 2 * 3];
    expected[6..9].copy_from_slice(&CHANGED);
    assert_eq!(decode_png(&picture.png), (2, 2, expected));

    assert!(matches!(
        card("resized").diff,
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
