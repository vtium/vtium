use std::fs;

use vtium_platform::vt::font::UniPair;
use vtium_settings::batch::Batch;
use vtium_settings::cullet::Rule;
use vtium_settings::mounts::Mounts;

use super::*;
use crate::words;

/// A directory of a test's own, removed when the test drops it.
struct Tree(PathBuf);

impl Tree {
    /// A fresh tree for `test`, named with the test process's id, so
    /// two test runs at once never remove each other's tree.
    fn new(test: &str) -> Tree {
        let dir = std::env::temp_dir().join(format!(
            "vtium-config-sources-{test}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Tree(dir)
    }

    fn file(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn found(tree: &Tree, name: &str, dirs: &[&str]) -> Option<String> {
    let dirs: Vec<PathBuf> = dirs.iter().map(|d| tree.0.join(d)).collect();
    find(name, &dirs, "consolefonts", &FONT_SUFFIXES)
        .map(|p| p.strip_prefix(&tree.0).unwrap().display().to_string())
}

#[test]
fn kbd_names_resolve_in_setfonts_order() {
    let t = Tree::new("order");
    t.file("a/consolefonts/ter.psf.gz", b"x");
    t.file("a/consolefonts/ter.psfu.zst", b"x");
    t.file("a/consolefonts/lat.psf", b"x");
    t.file("a/consolefonts/lat.psf.gz", b"x");
    t.file("a/consolefonts/exact", b"x");
    t.file("a/consolefonts/exact.psfu", b"x");
    t.file("b/consolefonts/ter.psfu", b"x");
    t.file("b/consolefonts/only-b.fnt.xz", b"x");
    t.file("b/consolefonts/sub/deep.cp.bz2", b"x");
    fs::create_dir_all(t.0.join("a/consolefonts/dir.psfu")).unwrap();
    // the first directory holding the name wins, then the first suffix
    // with a file, compressed or not, then plain before compressed
    assert_eq!(
        found(&t, "ter", &["a", "b"]).as_deref(),
        Some("a/consolefonts/ter.psfu.zst")
    );
    assert_eq!(
        found(&t, "ter", &["b", "a"]).as_deref(),
        Some("b/consolefonts/ter.psfu")
    );
    assert_eq!(
        found(&t, "lat", &["a"]).as_deref(),
        Some("a/consolefonts/lat.psf")
    );
    assert_eq!(
        found(&t, "exact", &["a"]).as_deref(),
        Some("a/consolefonts/exact")
    );
    assert_eq!(
        found(&t, "only-b", &["a", "b"]).as_deref(),
        Some("b/consolefonts/only-b.fnt.xz")
    );
    assert_eq!(
        found(&t, "sub/deep", &["a", "b"]).as_deref(),
        Some("b/consolefonts/sub/deep.cp.bz2")
    );
    // a directory is not a font, and a missing name finds nothing
    assert_eq!(found(&t, "dir", &["a"]), None);
    assert_eq!(found(&t, "missing", &["a", "b"]), None);
    // an absolute path takes the suffixes too
    let abs = t.0.join("a/consolefonts/ter");
    let p = find(abs.to_str().unwrap(), &[], "consolefonts", &FONT_SUFFIXES).unwrap();
    assert_eq!(p, t.0.join("a/consolefonts/ter.psfu.zst"));
}

#[test]
fn a_relative_name_is_never_read_from_the_working_directory() {
    let t = Tree::new("cwd");
    // the test's working directory is the crate's, which holds Cargo.toml
    assert!(Path::new("Cargo.toml").exists());
    assert_eq!(found(&t, "Cargo.toml", &["a"]), None);
}

#[test]
fn a_console_font_becomes_a_psf_with_its_map() {
    let font = ConsoleFont {
        width: 8,
        height: 2,
        charcount: 3,
        data: vec![1, 1, 2, 2, 3, 3],
        unimap: vec![
            UniPair {
                unicode: 0x41,
                fontpos: 1,
            },
            UniPair {
                unicode: 0xc0,
                fontpos: 1,
            },
            UniPair {
                unicode: 0x2500,
                fontpos: 2,
            },
            UniPair {
                unicode: 0x42,
                fontpos: 9,
            },
        ],
    };
    let psf = vtium_font::Psf::parse(&console_psf(&font)).expect("a PSF");
    assert_eq!((psf.glyph_count(), psf.glyph_size()), (3, (8, 2)));
    assert_eq!(psf.glyph_index('A'), Some(1));
    assert_eq!(psf.glyph_index('À'), Some(1));
    assert_eq!(psf.glyph_index('─'), Some(2));
    assert_eq!(psf.glyph_index('B'), None);
}

struct Graphics;

impl Consoles for Graphics {
    fn font(&self, vt: u16) -> Result<ConsoleFont, String> {
        Err(format!("VT {vt} is in graphics mode"))
    }
}

fn host<'a>(t: &Tree, consoles: &'a dyn Consoles) -> Host<'a> {
    Host {
        kbd_dirs: vec![t.0.join("kbd")],
        font_dirs: vec![t.0.join("fonts")],
        vconsole_conf: t.0.join("vconsole.conf"),
        kernel_cmdline: t.0.join("cmdline"),
        consoles,
        gate: &Gate::Open,
    }
}

fn source(spelling: &str, origin: Origin, unimap: Option<&str>) -> Source {
    Source {
        spelling: spelling.into(),
        origin,
        unimap: unimap.map(Into::into),
        cover: Vec::new(),
        cp_size: None,
        script_sources: Vec::new(),
        strikes: Vec::new(),
        style: vtium_font::Style::default(),
        fits: Vec::new(),
        layer: None,
        line: 1,
        needs: crate::frit::Needs::default(),
    }
}

/// The request a source resolves to.
fn request(r: Input) -> Request {
    match r {
        Input::Font(request) => request,
        other => panic!("not a font: {other:?}"),
    }
}

#[test]
fn each_source_reads_its_bytes() {
    let t = Tree::new("resolve");
    t.file("kbd/consolefonts/f.psfu.gz", b"font bytes");
    t.file("kbd/unimaps/lat1u.uni", b"0x41 U+0041\n");
    t.file("kbd/unimaps/def.uni", b"0x00 U+0041\n");
    let consoles = Graphics;
    let h = host(&t, &consoles);
    let r = request(resolve(&source("kbd:f", Origin::Kbd("f".into()), None), &h).unwrap());
    assert_eq!(
        (r.font.as_slice(), r.unimap, r.def_uni.as_deref()),
        (&b"font bytes"[..], None, Some(&b"0x00 U+0041\n"[..]))
    );
    let lat1u = source("kbd:f", Origin::Kbd("f".into()), Some("lat1u"));
    let r = request(resolve(&lat1u, &h).unwrap());
    // def.uni is not read when the frit names a unimap
    assert_eq!(
        (r.unimap.as_deref(), r.def_uni),
        (Some(&b"0x41 U+0041\n"[..]), None)
    );
    // a font not here is missing
    let e = resolve(&source("kbd:g", Origin::Kbd("g".into()), None), &h).unwrap_err();
    assert!(
        matches!(&e, SourceError::Missing(w) if w.starts_with("no kbd font g in ")),
        "{e:?}"
    );
    let e = resolve(
        &source("file:/nope.psf", Origin::File("/nope.psf".into()), None),
        &h,
    )
    .unwrap_err();
    assert!(matches!(e, SourceError::Missing(_)), "{e:?}");
    // a VT that cannot give its font fails the set
    let e = resolve(&source("console:3", Origin::Console(3), None), &h).unwrap_err();
    assert!(
        matches!(&e, SourceError::Failed(w) if w.contains(vtium_platform::vt::words::GRAPHICS_MODE)),
        "{e:?}"
    );
}

/// A stand-in kernel holding an 8x4 font of 256 glyphs for VT 3.
struct Kernel;

impl Consoles for Kernel {
    fn font(&self, vt: u16) -> Result<ConsoleFont, String> {
        if vt != 3 {
            return Err(format!("there is no VT {vt}"));
        }
        Ok(ConsoleFont {
            width: 8,
            height: 4,
            charcount: 256,
            data: (0..256u32 * 4).map(|i| (i / 4) as u8).collect(),
            unimap: (0x20..0x7f)
                .map(|c| UniPair {
                    unicode: c,
                    fontpos: c,
                })
                .chain([UniPair {
                    unicode: 0x2588,
                    fontpos: 0xdb,
                }])
                .collect(),
        })
    }
}

#[test]
fn the_kernels_font_parses_as_a_psf_with_its_map() {
    let t = Tree::new("console");
    let consoles = Kernel;
    let h = host(&t, &consoles);
    let request = request(resolve(&source("console:3", Origin::Console(3), None), &h).unwrap());
    let g = crate::decode::font(&request.font, None, None).expect("parses");
    assert_eq!(
        (g.width, g.height, g.count, g.format.as_str()),
        (8, 4, 256, "psf2+table")
    );
    assert_eq!(g.map.len(), 0x7f - 0x20 + 1);
    assert!(g.map.contains(&(0x2588, 0xdb)));
    assert_eq!(g.glyph(0xdb), Some(&[0xdbu8; 4][..]));
    // the kernel's answer for another VT names it
    let e = resolve(&source("console:4", Origin::Console(4), None), &h).unwrap_err();
    assert_eq!(e, SourceError::Failed("there is no VT 4".into()));
}

#[test]
fn a_builtin_reads_as_its_glyphs() {
    let t = Tree::new("builtin");
    let consoles = Graphics;
    let h = host(&t, &consoles);
    let r = resolve(
        &source("builtin:unscii-8", Origin::Builtin("unscii-8".into()), None),
        &h,
    )
    .unwrap();
    let font = crate::font::Font::from_builtin("unscii-8").unwrap();
    assert_eq!(r, Input::Bitmap(font));
}

// ADR-1200 D1: cp-size= hands the parser the CPI font of that height
#[test]
fn cp_size_hands_the_parser_the_cpi_font_of_its_height() {
    let t = Tree::new("cp-size");
    let cp = crate::decode::tests::cpi_file(&[16, 14, 8]);
    t.file(
        "kbd/consolefonts/437.cp.gz",
        &crate::decode::tests::gzip(&cp),
    );
    let consoles = Graphics;
    let h = host(&t, &consoles);
    let mut s = source("kbd:437", Origin::Kbd("437".into()), None);
    s.cp_size = Some(14);
    let r = request(resolve(&s, &h).unwrap());
    assert_eq!(r.font, crate::decode::cpi(&cp, 14).unwrap());
    let psf = vtium_font::Psf::parse(&r.font).expect("a PSF");
    assert_eq!(psf.glyph_size(), (8, 14));
    // a PSF with cp-size= fails its source
    t.file(
        "kbd/consolefonts/f.psf",
        &crate::decode::tests::psf2(8, 16, 4, None),
    );
    let mut s = source("kbd:f", Origin::Kbd("f".into()), None);
    s.cp_size = Some(16);
    let e = resolve(&s, &h).unwrap_err();
    assert!(e.to_string().contains("cp-size= is for a CPI font"), "{e}");
}

// ADR-1200 D1, D14: a bdf: source is read by vtium-config's own reader
#[test]
fn a_bdf_source_reads_as_its_glyphs() {
    let t = Tree::new("bdf");
    let path = t.file(
        "fonts/t.bdf.xz",
        &crate::decode::tests::xz(crate::bdf::tests::bdf("").as_bytes()),
    );
    let consoles = Graphics;
    let h = host(&t, &consoles);
    let r = resolve(&source("bdf:", Origin::Bdf(path), None), &h).unwrap();
    let Input::Bdf(bytes) = r else {
        panic!("not a BDF font's bytes: {r:?}")
    };
    let font = crate::bdf::font(&bytes).unwrap();
    assert_eq!(
        (font.cell.width, font.cell.height, font.format.as_str()),
        (4, 6, "bdf+xz")
    );
    let gone = t.0.join("fonts/gone.bdf");
    let e = resolve(&source("bdf:", Origin::Bdf(gone), None), &h).unwrap_err();
    assert!(matches!(e, SourceError::Missing(_)), "{e}");
    let bad = t.file("fonts/bad.bdf", b"STARTFONT 2.1\nCHARS 1\n");
    // reading the bytes does not parse them: the parse is the
    // sandboxed side's
    let r = resolve(&source("bdf:", Origin::Bdf(bad), None), &h).unwrap();
    assert!(matches!(r, Input::Bdf(ref b) if b.starts_with(b"STARTFONT")));
}

// A source with a sha256= line gets the SHA-256 of the bytes its read
// took from the file, as the file is stored, for each source kind
// that names a file. A source with no sha256= line, and a source that
// names no file of its own, gets no hash.
//
// References:
// - ADR-1204 D7: sha256= is the hash of the file a source names.
#[test]
fn a_source_with_a_sha256_line_is_hashed_from_the_bytes_it_reads() {
    let t = Tree::new("hashed");
    let consoles = Graphics;
    let h = host(&t, &consoles);
    let hash_of = |bytes: &[u8]| sha256_hex(&Sha256::digest(bytes));
    let bdf = crate::decode::tests::xz(crate::bdf::tests::bdf("").as_bytes());
    let hex = format!("0041:{}\n", "00".repeat(16)).into_bytes();
    let psf = crate::decode::tests::psf2(8, 16, 4, None);
    let ttf = vtium_testfont::ttf::test_mono().build();
    let cases = [
        (Origin::Bdf(t.file("fonts/t.bdf.xz", &bdf)), hash_of(&bdf)),
        (Origin::Hex(t.file("fonts/u.hex", &hex)), hash_of(&hex)),
        (Origin::File(t.file("fonts/f.psf", &psf)), hash_of(&psf)),
        (Origin::Outline(t.file("fonts/m.ttf", &ttf)), hash_of(&ttf)),
    ];
    for (origin, hash) in cases {
        let mut s = source("x", origin.clone(), None);
        assert_eq!(resolve_hashed(&s, &h).unwrap().1, None, "{origin:?}");
        s.needs.sha256 = Some("0".repeat(64));
        assert_eq!(resolve_hashed(&s, &h).unwrap().1, Some(hash), "{origin:?}");
    }
    t.file("kbd/consolefonts/k.psf", &psf);
    let mut s = source("kbd:k", Origin::Kbd("k".into()), None);
    s.needs.sha256 = Some("0".repeat(64));
    assert_eq!(resolve_hashed(&s, &h).unwrap().1, None);
}

// A hex: source reads its file's bytes as they are, for the sandboxed
// side to parse. A file that is not here is missing, a gzipped file is
// refused, because vtium reads a .hex font uncompressed, and a file
// past the 16 MiB that bounds every bitmap file is refused.
//
// References:
// - ADR-1204 D5: the hex: source, uncompressed, up to 16 MiB.
#[test]
fn a_hex_source_reads_its_file_uncompressed() {
    let t = Tree::new("hex");
    let text = format!("0041:{}\n", "00".repeat(16));
    let path = t.file("fonts/u.hex", text.as_bytes());
    let consoles = Graphics;
    let h = host(&t, &consoles);
    let hex = |p: PathBuf| source("hex:", Origin::Hex(p), None);
    let r = resolve(&hex(path), &h).unwrap();
    assert_eq!(r, Input::Hex(text.clone().into_bytes()));
    let gone = t.0.join("fonts/gone.hex");
    let e = resolve(&hex(gone), &h).unwrap_err();
    assert!(matches!(e, SourceError::Missing(_)), "{e}");
    let gz = t.file(
        "fonts/u.hex.gz",
        &crate::decode::tests::gzip(text.as_bytes()),
    );
    let e = resolve(&hex(gz), &h).unwrap_err();
    assert!(
        matches!(&e, SourceError::Failed(why) if why.contains("is gzipped") && why.contains("uncompressed")),
        "{e}"
    );
    let big = t.file(
        "fonts/big.hex",
        &vec![b'0'; usize::try_from(PSF_BYTES_MAX).unwrap() + 1],
    );
    let e = resolve(&hex(big), &h).unwrap_err();
    assert!(
        matches!(&e, SourceError::Failed(why) if why.contains("larger than")),
        "{e}"
    );
}

#[test]
fn a_family_scan_past_its_entry_cap_fails() {
    let t = Tree::new("cap");
    for i in 0..4 {
        t.file(&format!("a/consolefonts/f{i}.psf"), b"x");
    }
    let dirs = [t.0.join("a")];
    assert!(
        find_family_capped("f3", &dirs, 4, &Gate::Open)
            .unwrap()
            .is_some()
    );
    assert!(find_family_capped("F 3", &dirs, 3, &Gate::Open).is_err());
}

#[test]
fn a_family_matches_a_kbd_font_with_case_and_blanks_ignored() {
    let t = Tree::new("family");
    t.file("a/consolefonts/README", b"x");
    t.file("a/consolefonts/Lat2-Terminus16.psfu.gz", b"x");
    t.file("b/consolefonts/ter-v16n.psf.zst", b"x");
    t.file("b/consolefonts/ter-v16b.psf.gz", b"x");
    let dirs = [t.0.join("a"), t.0.join("b")];
    let found = |family: &str| {
        find_family(family, &dirs)
            .unwrap()
            .map(|p| p.strip_prefix(&t.0).unwrap().display().to_string())
    };
    assert_eq!(
        found("Lat2-Terminus16").as_deref(),
        Some("a/consolefonts/Lat2-Terminus16.psfu.gz")
    );
    assert_eq!(
        found("lat2-terminus 16").as_deref(),
        Some("a/consolefonts/Lat2-Terminus16.psfu.gz")
    );
    assert_eq!(
        found("TER-V16N").as_deref(),
        Some("b/consolefonts/ter-v16n.psf.zst")
    );
    assert_eq!(found("ter-v16"), None);
    assert_eq!(found("Terminus"), None);
}

/// An outline font file holding one face of `family` in `style`.
fn outline_font(family: &str, style: &str) -> Vec<u8> {
    crate::names::sfnt(&[&[(1, family), (2, style)]])
}

fn found_outline(t: &Tree, family: &str, dirs: &[&str]) -> Result<Option<String>, String> {
    let dirs: Vec<PathBuf> = dirs.iter().map(|d| t.0.join(d)).collect();
    let root = fs::canonicalize(&t.0).unwrap();
    find_outline_family(family, &dirs)
        .map(|p| p.map(|p| p.strip_prefix(&root).unwrap().display().to_string()))
}

#[test]
fn an_outline_family_is_found_by_its_file_name_and_confirmed_by_its_name_table() {
    let t = Tree::new("outline-family");
    t.file(
        "a/TTF/JetBrainsMono-Bold.ttf",
        &outline_font("JetBrains Mono Bold", "Regular"),
    );
    t.file(
        "a/TTF/JetBrainsMono-Regular.ttf",
        &outline_font("JetBrains Mono", "Regular"),
    );
    t.file(
        "a/noto/NotoColorEmoji.ttf",
        &outline_font("Noto Color Emoji", "Regular"),
    );
    t.file("a/noto/NotoColorEmoji.txt", b"x");
    t.file(
        "b/SymbolsNerdFontMono-Regular.TTF",
        &outline_font("Symbols Nerd Font Mono", "Regular"),
    );
    t.file(
        "b/deep/1/2/3/4/5/6/7/8/9/Hidden.ttf",
        &outline_font("Hidden", "Regular"),
    );
    t.file(
        "b/NotoColorEmoji.ttf",
        &outline_font("Noto Color Emoji", "Regular"),
    );
    let found = |family: &str| found_outline(&t, family, &["a", "b"]).unwrap();
    assert_eq!(
        found("JetBrains Mono").as_deref(),
        Some("a/TTF/JetBrainsMono-Regular.ttf")
    );
    // the first directory given wins
    assert_eq!(
        found("noto color emoji").as_deref(),
        Some("a/noto/NotoColorEmoji.ttf")
    );
    assert_eq!(
        found("Symbols Nerd Font Mono").as_deref(),
        Some("b/SymbolsNerdFontMono-Regular.TTF")
    );
    assert_eq!(
        found("JetBrains Mono Bold").as_deref(),
        Some("a/TTF/JetBrainsMono-Bold.ttf")
    );
    // a family's prefix, too deep
    assert_eq!(found("JetBrains"), None);
    assert_eq!(found("Hidden"), None);
}

// ADR-1500 D8: the family is the one the font stores, so a file of
// another name is found, a variable font's included, and a file named
// for a family it does not hold is not taken.
#[test]
fn an_outline_family_is_found_by_the_family_its_name_table_stores() {
    let t = Tree::new("outline-name-table");
    t.file(
        "a/JetBrainsMono[wght].ttf",
        &outline_font("JetBrains Mono", "Regular"),
    );
    t.file(
        "a/Misnamed-Regular.ttf",
        &outline_font("Something Else", "Regular"),
    );
    t.file(
        "a/x/terminus.ttf",
        &outline_font("Terminus (TTF)", "Regular"),
    );
    let found = |family: &str| found_outline(&t, family, &["a"]).unwrap();
    assert_eq!(
        found("JetBrains Mono").as_deref(),
        Some("a/JetBrainsMono[wght].ttf")
    );
    assert_eq!(
        found("jetbrainsmono").as_deref(),
        Some("a/JetBrainsMono[wght].ttf")
    );
    assert_eq!(found("Misnamed"), None);
    assert_eq!(
        found("Something Else").as_deref(),
        Some("a/Misnamed-Regular.ttf")
    );
    assert_eq!(found("Terminus (TTF)").as_deref(), Some("a/x/terminus.ttf"));
}

// ADR-1500 D8: of several files of a family, the Regular face wins,
// then the directory listed first, then the path that sorts first.
#[test]
fn of_several_files_of_a_family_the_regular_face_wins_then_the_directory_then_the_path() {
    let t = Tree::new("outline-choice");
    let heavy = crate::names::sfnt(&[&[
        (1, "Fam ExtraBold"),
        (2, "Regular"),
        (16, "Fam"),
        (17, "ExtraBold"),
    ]]);
    t.file("a/fam-extrabold.ttf", &heavy);
    t.file("a/fam-italic.otf", &outline_font("Fam", "Italic"));
    let found = |family: &str, dirs: &[&str]| found_outline(&t, family, dirs).unwrap();
    // no Regular face: the first by directory and path
    assert_eq!(found("Fam", &["a"]).as_deref(), Some("a/fam-extrabold.ttf"));
    t.file("b/z.ttf", &outline_font("Fam", "Regular"));
    assert_eq!(found("Fam", &["a", "b"]).as_deref(), Some("b/z.ttf"));
    t.file("a/y.ttf", &outline_font("Fam", "Regular"));
    t.file("a/sub/a.ttf", &outline_font("Fam", "Regular"));
    assert_eq!(found("Fam", &["b", "a"]).as_deref(), Some("b/z.ttf"));
    assert_eq!(found("Fam", &["a", "b"]).as_deref(), Some("a/sub/a.ttf"));
    // the heavy face's legacy family names it alone
    assert_eq!(
        found("Fam ExtraBold", &["a", "b"]).as_deref(),
        Some("a/fam-extrabold.ttf")
    );
}

#[test]
fn a_family_in_a_collection_is_found() {
    let t = Tree::new("outline-collection");
    let both = crate::names::sfnt(&[
        &[(1, "Alpha"), (2, "Regular")],
        &[(1, "Beta"), (2, "Regular")],
    ]);
    t.file("a/pair.ttc", &both);
    assert_eq!(
        found_outline(&t, "Beta", &["a"]).unwrap().as_deref(),
        Some("a/pair.ttc")
    );
}

// ADR-1500 D8: a search opens at most its cap of files, and one that
// reaches the cap fails, naming the cap and the family.
#[test]
fn a_family_search_past_its_file_cap_fails() {
    let t = Tree::new("outline-cap");
    for i in 0..3 {
        t.file(
            &format!("a/f{i}.ttf"),
            &outline_font(&format!("F{i}"), "Regular"),
        );
    }
    let dirs = [t.0.join("a")];
    assert!(
        find_outline_family_capped("Absent", &dirs, 3, &Gate::Open, &mut None)
            .unwrap()
            .is_none()
    );
    let e = find_outline_family_capped("Absent", &dirs, 2, &Gate::Open, &mut None).unwrap_err();
    assert!(e.contains("Absent") && e.contains('2'), "{e}");
    // a match by file name opens one file
    assert!(
        find_outline_family_capped("F2", &dirs, 1, &Gate::Open, &mut None)
            .unwrap()
            .is_some()
    );
    assert_eq!(FAMILY_FILES_MAX, 4096);
}

// ADR-1500 D8: a search that reaches its cap fails even with a face
// of the family in another style in hand, and names that file.
#[test]
fn a_family_search_at_its_cap_names_a_face_of_another_style_it_found() {
    let t = Tree::new("outline-cap-other-style");
    t.file("a/a.ttf", &outline_font("Fam", "Bold"));
    t.file("a/b.ttf", &outline_font("Other", "Regular"));
    t.file("a/c.ttf", &outline_font("Fam", "Regular"));
    let dirs = [t.0.join("a")];
    let e = find_outline_family_capped("Fam", &dirs, 2, &Gate::Open, &mut None).unwrap_err();
    assert!(
        e.contains("no Regular face of family Fam") && e.contains("a.ttf"),
        "{e}"
    );
    assert!(
        find_outline_family_capped("Fam", &dirs, 3, &Gate::Open, &mut None)
            .unwrap()
            .unwrap()
            .ends_with("c.ttf")
    );
}

// A family that several files hold in the style vtium draws gives the
// file the search takes and the others, in the search's order. Two files
// of one family, neither Regular, as Atascii-Basic.ttf and
// Atascii-Mono.ttf are, share it, and the first by path is the one drawn.
// A Regular face beside them is the one drawn, and the others are only
// the files with a Regular face, so a Bold or Italic file of the family
// is none of them. A family one file holds is shared by none.
#[test]
fn a_family_several_files_hold_names_the_file_taken_and_the_others() {
    let t = Tree::new("outline-shared");
    t.file("a/Atascii-Mono.ttf", &outline_font("Atascii", "Mono"));
    t.file("a/Atascii-Basic.ttf", &outline_font("Atascii", "Basic"));
    t.file("a/Alone.ttf", &outline_font("Alone", "Regular"));
    t.file("a/Alone-Bold.ttf", &outline_font("Alone", "Bold"));
    let root = fs::canonicalize(&t.0).unwrap();
    let shared = |family: &str, dirs: &[&str]| {
        let dirs: Vec<PathBuf> = dirs.iter().map(|d| t.0.join(d)).collect();
        shared_family(family, &dirs, &Gate::Open).map(|(took, others)| {
            let rel = |p: &Path| p.strip_prefix(&root).unwrap().display().to_string();
            (
                rel(&took),
                others.iter().map(|p| rel(p)).collect::<Vec<_>>(),
            )
        })
    };
    let took = |family: &str, dirs: &[&str]| found_outline(&t, family, dirs).unwrap().unwrap();
    assert_eq!(
        shared("atascii", &["a"]),
        Some((
            "a/Atascii-Basic.ttf".to_owned(),
            vec!["a/Atascii-Mono.ttf".to_owned()]
        ))
    );
    assert_eq!(took("atascii", &["a"]), "a/Atascii-Basic.ttf");
    assert_eq!(shared("Alone", &["a"]), None);
    assert_eq!(shared("Gone", &["a"]), None);
    // a Regular face is drawn, and only the other Regular faces share it
    t.file("b/z.ttf", &outline_font("Atascii", "Regular"));
    t.file("c/Atascii-Regular.ttf", &outline_font("Atascii", "Regular"));
    assert_eq!(
        shared("Atascii", &["a", "b", "c"]),
        Some((
            "c/Atascii-Regular.ttf".to_owned(),
            vec!["b/z.ttf".to_owned()]
        ))
    );
    assert_eq!(took("Atascii", &["a", "b", "c"]), "c/Atascii-Regular.ttf");
    // the same font in two folders
    t.file("b/Alone.ttf", &outline_font("Alone", "Regular"));
    assert_eq!(
        shared("Alone", &["a", "b"]),
        Some(("a/Alone.ttf".to_owned(), vec!["b/Alone.ttf".to_owned()]))
    );
}

// Through an active gate, only the fonts the batch lists share a family,
// as only they can draw.
//
// References:
// - ADR-1205 D4: a font draws only while the batch lists it and it passes the trust rule.
#[test]
fn only_active_fonts_share_a_family() {
    let t = Tree::new("gate-shared");
    let basic = t.file("a/Atascii-Basic.ttf", &outline_font("Atascii", "Basic"));
    let mono = t.file("a/Atascii-Mono.ttf", &outline_font("Atascii", "Mono"));
    let dirs = [t.0.join("a")];
    assert_eq!(
        shared_family("Atascii", &dirs, &active(&t, &[&basic])),
        None
    );
    assert_eq!(
        shared_family("Atascii", &dirs, &active(&t, &[&basic, &mono])),
        Some((basic, vec![mono]))
    );
}

// The search and the rasteriser decide by one predicate, so a family
// stored only in another language is found and then taken.
#[test]
fn a_family_in_another_language_is_found_and_taken() {
    let t = Tree::new("outline-localized");
    let font = crate::names::sfnt_in(&[&[(1, 0x0804, "文鼎测试楷"), (2, 0x0804, "Regular")]]);
    t.file("a/gkai00mp.ttf", &font);
    assert_eq!(
        found_outline(&t, "文鼎测试楷", &["a"]).unwrap().as_deref(),
        Some("a/gkai00mp.ttf")
    );
}

// A FIFO under the font directories, named like a font, is neither
// opened as a font nor waited on.
#[test]
fn a_fifo_named_like_a_font_does_not_hold_up_the_search() {
    let t = Tree::new("outline-fifo");
    fs::create_dir_all(t.0.join("a")).unwrap();
    let fifo = t.0.join("a/Fam-Regular.ttf");
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &fifo,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o644),
        0,
    )
    .unwrap();
    t.file("a/real.ttf", &outline_font("Fam", "Regular"));
    let (send, got) = std::sync::mpsc::channel();
    let dirs = [t.0.join("a")];
    std::thread::spawn(move || {
        let _ = send.send((
            find_outline_family("Fam", &dirs).map(|p| p.map(|p| p.ends_with("real.ttf"))),
            open_regular(&fifo).map(|_| ()),
        ));
    });
    // bounded only so a hang fails the test instead of stalling it
    let (search, opened) = got
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the search or the open waited on the FIFO");
    assert_eq!(search, Ok(Some(true)));
    assert_eq!(opened, Err(words::REGULAR_FILE.to_owned()));
}

#[test]
fn an_outline_font_linked_out_of_the_font_directories_is_refused() {
    let t = Tree::new("outline-link");
    let outside = t.file("outside/Secret.ttf", &outline_font("Secret", "Regular"));
    fs::create_dir_all(t.0.join("fonts")).unwrap();
    std::os::unix::fs::symlink(&outside, t.0.join("fonts/Secret.ttf")).unwrap();
    let e = find_outline_family("Secret", &[t.0.join("fonts")]).unwrap_err();
    assert!(e.contains("leads out of the font directories"), "{e}");
    // a link of another name is not opened to read its family
    let t = Tree::new("outline-link-other");
    let outside = t.file("outside/Other.ttf", &outline_font("Secret", "Regular"));
    fs::create_dir_all(t.0.join("fonts")).unwrap();
    std::os::unix::fs::symlink(&outside, t.0.join("fonts/link.ttf")).unwrap();
    assert_eq!(
        find_outline_family("Secret", &[t.0.join("fonts")]).unwrap(),
        None
    );
}

#[test]
fn a_font_source_takes_an_outline_family_when_kbd_has_none() {
    let t = Tree::new("outline-resolve");
    let font = outline_font("Test", "Regular");
    t.file("fonts/Test-Regular.otf", &font);
    let consoles = Graphics;
    let h = host(&t, &consoles);
    let r = resolve(&source("font:Test", Origin::Font("Test".into()), None), &h).unwrap();
    let Input::Outline(req) = &r else {
        panic!("not an outline: {r:?}");
    };
    assert_eq!((&req.font[..], req.family.as_str()), (&font[..], "Test"));
    let e = resolve(
        &source("font:Absent", Origin::Font("Absent".into()), None),
        &h,
    )
    .unwrap_err();
    assert!(
        matches!(e, SourceError::Missing(ref why) if why.contains("no outline font")),
        "{e}"
    );
    let path = t.0.join("fonts/Test-Regular.otf");
    let r = resolve(&source("outline:", Origin::Outline(path), None), &h).unwrap();
    assert!(matches!(&r, Input::Outline(req) if req.family.is_empty()));
    let gone = t.0.join("fonts/Gone.ttf");
    let e = resolve(&source("outline:", Origin::Outline(gone), None), &h).unwrap_err();
    assert!(matches!(e, SourceError::Missing(_)), "{e}");
}

#[test]
fn vconsole_resolves_its_font_as_a_kbd_name() {
    let t = Tree::new("vconsole");
    t.file("kbd/consolefonts/lat2-16.psfu.gz", b"lat2");
    t.file("kbd/consolefonts/ter-v16n.psf.gz", b"ter");
    t.file("kbd/unimaps/x.uni", b"0x41 U+0041\n");
    let consoles = Graphics;
    let h = host(&t, &consoles);
    let vc = source("vconsole", Origin::Vconsole, None);
    let e = resolve(&vc, &h).unwrap_err().to_string();
    assert!(e.contains("names no FONT="), "{e}");
    t.file("vconsole.conf", b"FONT=ter-v16n\n");
    assert_eq!(request(resolve(&vc, &h).unwrap()).font, b"ter");
    t.file("cmdline", b"vconsole.font=lat2-16 vconsole.font_unimap=x\n");
    let r = request(resolve(&vc, &h).unwrap());
    assert_eq!(r.font, b"lat2");
    assert_eq!(r.unimap.as_deref(), Some(&b"0x41 U+0041\n"[..]));
}

/// A gate that lets through the files `paths` names, under the rule of
/// the test's own account, its folder check stopping at the tree, which
/// sits in the system's temporary folder that every account can write.
fn active(t: &Tree, paths: &[&Path]) -> Gate {
    use vtium_settings::batch::Entry;
    let me = rustix::process::geteuid().as_raw();
    Gate::Active(Box::new(cullet::Gate::new(
        Rule::running_as(me).below(&t.0),
        None,
        Batch::new(paths.iter().map(|p| Entry::Path(p.to_path_buf())).collect()),
    )))
}

fn host_through<'a>(t: &Tree, consoles: &'a dyn Consoles, gate: &'a Gate) -> Host<'a> {
    Host {
        gate,
        ..host(t, consoles)
    }
}

/// Why `origin` reads no font through `gate`, as the log shows it.
fn refused(t: &Tree, gate: &Gate, origin: Origin) -> SourceError {
    let consoles = Graphics;
    let h = host_through(t, &consoles, gate);
    resolve(&source("s", origin, None), &h).unwrap_err()
}

fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

// Through an active gate, a font file the batch lists and
// that passes the trust rule reads as it does through an open gate
//
// References:
// - ADR-1205 D4: a font draws only while the batch lists it and it passes the trust rule.
#[test]
fn an_active_font_that_passes_the_rule_reads() {
    let t = Tree::new("gate-pass");
    let font = t.file("fonts/f.psf", b"font bytes");
    let unimap = t.file("kbd/unimaps/def.uni", b"0x00 U+0041\n");
    set_mode(&font, 0o644);
    set_mode(&unimap, 0o644);
    let gate = active(&t, &[&font]);
    let consoles = Graphics;
    let h = host_through(&t, &consoles, &gate);
    let r = request(resolve(&source("f", Origin::File(font.clone()), None), &h).unwrap());
    assert_eq!(r.font, b"font bytes");
}

// A font file the batch does not list is not active, and
// counts as missing, whatever else it passes
//
// References:
// - ADR-1205 D4: a font draws only while the batch lists it and it passes the trust rule.
#[test]
fn a_font_the_batch_does_not_list_is_refused() {
    let t = Tree::new("gate-unlisted");
    let font = t.file("fonts/f.psf", b"font bytes");
    let other = t.file("fonts/g.psf", b"other");
    let e = refused(&t, &active(&t, &[&other]), Origin::File(font.clone()));
    assert_eq!(
        e,
        SourceError::Refused {
            path: font.clone(),
            because: NOT_ACTIVE.to_owned()
        }
    );
    assert_eq!(
        e.to_string(),
        format!("{}{MISSING_BECAUSE}{NOT_ACTIVE}", font.display())
    );
    // an open gate, as vtium-config's own previews read, reads it
    let consoles = Graphics;
    let h = host(&t, &consoles);
    assert!(resolve(&source("f", Origin::File(font), None), &h).is_ok());
}

// Through an active gate, a unimap that a source's `unimap=` names by its
// absolute path is read through the gate, as a font file is: one the
// batch does not list counts as missing and is never read, whether the
// line names the file or its name before a suffix. One the batch lists
// reads. A unimap named by kbd's name is still found in kbd's folders.
//
// References:
// - ADR-1205 D4: the console's helper opens a file only through the gate.
#[test]
fn an_absolute_unimap_the_batch_does_not_list_is_refused() {
    let t = Tree::new("gate-unimap");
    let font = t.file("fonts/f.psf", b"font bytes");
    let unimap = t.file("home/u.uni", b"0x41 U+0041\n");
    let named = t.file("kbd/unimaps/n.uni", b"0x42 U+0042\n");
    for path in [&font, &unimap, &named] {
        set_mode(path, 0o644);
    }
    let consoles = Graphics;
    let bare = t.0.join("home/u");
    for spelling in [&unimap, &bare] {
        let s = source(
            "f",
            Origin::File(font.clone()),
            Some(&spelling.display().to_string()),
        );
        let gate = active(&t, &[&font]);
        let h = host_through(&t, &consoles, &gate);
        assert_eq!(
            resolve(&s, &h).unwrap_err(),
            SourceError::Refused {
                path: unimap.clone(),
                because: NOT_ACTIVE.to_owned()
            },
            "{}",
            spelling.display()
        );
        let gate = active(&t, &[&font, &unimap]);
        let h = host_through(&t, &consoles, &gate);
        let r = request(resolve(&s, &h).unwrap());
        assert_eq!(r.unimap.as_deref(), Some(&b"0x41 U+0041\n"[..]));
    }
    let gate = active(&t, &[&font]);
    let h = host_through(&t, &consoles, &gate);
    let s = source("f", Origin::File(font.clone()), Some("n"));
    let r = request(resolve(&s, &h).unwrap());
    assert_eq!(r.unimap.as_deref(), Some(&b"0x42 U+0042\n"[..]));
}

// A font file its group can write fails the rule, even
// when the batch lists it, and the refusal names the file and the mode
//
// References:
// - ADR-1205 D4: a font draws only while the batch lists it and it passes the trust rule.
#[test]
fn a_group_writable_font_is_refused() {
    let t = Tree::new("gate-writable");
    let font = t.file("fonts/f.bdf", b"STARTFONT 2.1\n");
    set_mode(&font, 0o664);
    let e = refused(&t, &active(&t, &[&font]), Origin::Bdf(font.clone()));
    let SourceError::Refused { path, because } = &e else {
        panic!("not refused: {e:?}");
    };
    assert_eq!(path, &font);
    assert!(because.contains("664"), "{because}");
    // the same file, which its group cannot write, passes
    set_mode(&font, 0o644);
    let consoles = Graphics;
    let gate = active(&t, &[&font]);
    let h = host_through(&t, &consoles, &gate);
    assert!(resolve(&source("f", Origin::Bdf(font), None), &h).is_ok());
}

// A font reached through a symbolic link fails the rule,
// the link as the file and a link as a folder on the way, even when the
// batch lists the link's path
//
// References:
// - ADR-1205 D4: a font draws only while the batch lists it and it passes the trust rule.
#[test]
fn a_font_through_a_symbolic_link_is_refused() {
    let t = Tree::new("gate-link");
    let real = t.file("fonts/real.ttf", b"outline");
    let link = t.0.join("fonts/link.ttf");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let e = refused(&t, &active(&t, &[&link]), Origin::Outline(link.clone()));
    assert!(
        matches!(&e, SourceError::Refused { path, because }
            if path == &link && because.contains("is a symbolic link")),
        "{e:?}"
    );
    std::os::unix::fs::symlink(t.0.join("fonts"), t.0.join("linked")).unwrap();
    let through = t.0.join("linked/real.ttf");
    let e = refused(
        &t,
        &active(&t, &[&through]),
        Origin::Outline(through.clone()),
    );
    assert!(
        matches!(&e, SourceError::Refused { because, .. }
            if because.contains(&format!("{} is a symbolic link", t.0.join("linked").display()))),
        "{e:?}"
    );
}

// The gate judges the filesystem that holds the file by
// the mount table it is given, and refuses a network filesystem
//
// References:
// - ADR-1205 D4: a font draws only while the batch lists it and it passes the trust rule.
#[test]
fn a_font_on_a_network_filesystem_is_refused() {
    let t = Tree::new("gate-nfs");
    let font = t.file("fonts/f.psf", b"font bytes");
    let me = rustix::process::geteuid().as_raw();
    // the system's mount table, each filesystem's type made nfs4, so
    // the line that holds the tree's folder says nfs4. The filesystem on
    // `/` passes whatever its type, so the table mounts it on the tree.
    let point = t.0.to_str().unwrap().replace(' ', "\\040");
    let table: String = fs::read_to_string("/proc/self/mountinfo")
        .unwrap()
        .lines()
        .map(|line| {
            let (head, tail) = line.split_once(" - ").unwrap();
            let rest = tail.split_once(' ').map_or("", |(_, rest)| rest);
            // the fifth field is the mount point
            let head: Vec<&str> = head
                .split(' ')
                .enumerate()
                .map(|(n, field)| {
                    if (n, field) == (4, "/") {
                        &point
                    } else {
                        field
                    }
                })
                .collect();
            let head = head.join(" ");
            format!("{head} - nfs4 {rest}\n")
        })
        .collect();
    let gate = Gate::Active(Box::new(cullet::Gate::new(
        Rule::running_as(me).below(&t.0),
        Some(Mounts::parse(table, Path::new("/nonexistent-sys"))),
        Batch::new(vec![vtium_settings::batch::Entry::Path(font.clone())]),
    )));
    let e = refused(&t, &gate, Origin::File(font));
    assert!(
        matches!(&e, SourceError::Refused { because, .. } if because.contains("nfs4")),
        "{e:?}"
    );
}

// A font in a user's own folder, which
// `font-paths` names, is no active font. The batch does not list it,
// so a family search through an active gate never takes it; and listed,
// it fails the rule, because root does not own the folder
//
// References:
// - ADR-1205 D4: a font draws only while the batch lists it and it passes the trust rule.
// - ADR-1200 D25: `font-paths` names folders of a user's own fonts.
#[test]
fn a_font_in_a_users_folder_that_font_paths_names_is_not_active() {
    use vtium_settings::Trust;
    use vtium_settings::batch::Entry;
    let t = Tree::new("gate-user-folder");
    let font = t.file(
        "home/me/.local/share/fonts/Fam-Regular.ttf",
        &outline_font("Fam", "Regular"),
    );
    let consoles = Graphics;
    let family = || source("font:Fam", Origin::Font("Fam".into()), None);
    let mut h = host(&t, &consoles);
    h.font_dirs = vec![t.0.join("home/me/.local/share/fonts")];
    // an open gate finds it
    assert!(resolve(&family(), &h).is_ok());
    // an active gate whose batch does not list it names the file, which
    // is not active
    let gate = active(&t, &[]);
    h.gate = &gate;
    assert_eq!(
        resolve(&family(), &h).unwrap_err(),
        SourceError::Refused {
            path: font.clone(),
            because: NOT_ACTIVE.to_owned()
        }
    );
    // listed, under the rule of a console that runs as root, the
    // user's folder fails the owner check
    let gate = Gate::Active(Box::new(cullet::Gate::new(
        Rule::new(Trust::ROOT).below(&t.0),
        None,
        Batch::new(vec![Entry::Path(font.clone())]),
    )));
    h.gate = &gate;
    let e = resolve(&family(), &h).unwrap_err();
    assert!(
        matches!(&e, SourceError::Refused { path, because }
            if path == &font && because.contains("belongs to")),
        "{e:?}"
    );
}

// A family search through an active gate takes only the
// fonts the batch lists, so an active font of the family draws even
// when a font that is not active comes first in the search's order;
// a family the machine lacks is missing, as through an open gate
//
// References:
// - ADR-1205 D4: a font draws only while the batch lists it and it passes the trust rule.
#[test]
fn a_family_search_takes_the_active_font_of_the_family() {
    let t = Tree::new("gate-family");
    // the first file differs from the listed one by its style's name
    t.file("a/Fam-Regular.ttf", &outline_font("Fam", "Book"));
    let listed = t.file("b/Fam-Regular.ttf", &outline_font("Fam", "Regular"));
    let consoles = Graphics;
    let gate = active(&t, &[&listed]);
    let mut h = host_through(&t, &consoles, &gate);
    h.font_dirs = vec![t.0.join("a"), t.0.join("b")];
    let family = |name: &str| source("font:x", Origin::Font(name.into()), None);
    let Input::Outline(read) = resolve(&family("Fam"), &h).unwrap() else {
        panic!("not an outline font");
    };
    assert_eq!(&read.font[..], &fs::read(&listed).unwrap()[..]);
    let e = resolve(&family("Gone"), &h).unwrap_err();
    assert!(
        matches!(&e, SourceError::Missing(w) if w.starts_with("no font of family Gone:")),
        "{e:?}"
    );
}

// A family search through an active gate blames a refused file only
// when the file's name names the family. Here the batch lists b.ttf, of
// family B, and the gate refuses it because root does not own its
// folder. A search for family C, which the machine lacks, opens b.ttf in
// its second pass, which reads families from the files' name tables,
// and the gate refuses the file before any face is read. That refusal
// says nothing of family C, so the search reports the family missing.
//
// References:
// - ADR-1205 D4: a font draws only while the batch lists it and it passes the trust rule.
#[test]
fn a_missing_family_is_missing_whatever_file_of_another_family_the_gate_refuses() {
    use vtium_settings::Trust;
    use vtium_settings::batch::Entry;
    let t = Tree::new("gate-family-blame");
    let other = t.file("a/b.ttf", &outline_font("B", "Regular"));
    let consoles = Graphics;
    let gate = Gate::Active(Box::new(cullet::Gate::new(
        Rule::new(Trust::ROOT).below(&t.0),
        None,
        Batch::new(vec![Entry::Path(other.clone())]),
    )));
    let mut h = host_through(&t, &consoles, &gate);
    h.font_dirs = vec![t.0.join("a")];
    let family = |name: &str| source("font:x", Origin::Font(name.into()), None);
    // the file named for its family is refused, with why
    let e = resolve(&family("B"), &h).unwrap_err();
    assert!(
        matches!(&e, SourceError::Refused { path, .. } if path == &other),
        "{e:?}"
    );
    // a family the machine lacks is missing
    let e = resolve(&family("C"), &h).unwrap_err();
    assert!(
        matches!(&e, SourceError::Missing(w) if w.starts_with("no font of family C:")),
        "{e:?}"
    );
}

// A kbd font, found as setfont finds it, draws only while
// the batch lists the file found
//
// References:
// - ADR-1205 D4: a font draws only while the batch lists it and it passes the trust rule.
#[test]
fn a_kbd_font_draws_only_while_the_batch_lists_it() {
    let t = Tree::new("gate-kbd");
    let font = t.file("kbd/consolefonts/ter-v16n.psf.gz", b"ter");
    t.file("vconsole.conf", b"FONT=ter-v16n\n");
    let consoles = Graphics;
    for origin in [Origin::Kbd("ter-v16n".into()), Origin::Vconsole] {
        let e = refused(&t, &active(&t, &[]), origin.clone());
        assert_eq!(
            e,
            SourceError::Refused {
                path: font.clone(),
                because: NOT_ACTIVE.to_owned()
            },
            "{origin:?}"
        );
        let gate = active(&t, &[&font]);
        let h = host_through(&t, &consoles, &gate);
        assert_eq!(
            request(resolve(&source("s", origin, None), &h).unwrap()).font,
            b"ter"
        );
    }
    // a kbd name that finds a link, here to a font in the same folder,
    // reads nothing, even when the batch lists both files
    let link = t.0.join("kbd/consolefonts/alias.psf.gz");
    std::os::unix::fs::symlink(&font, &link).unwrap();
    let e = refused(
        &t,
        &active(&t, &[&font, &link]),
        Origin::Kbd("alias".into()),
    );
    assert!(
        matches!(&e, SourceError::Refused { path, because }
            if path == &link && because.contains("is a symbolic link")),
        "{e:?}"
    );
}
