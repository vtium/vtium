//! A proportional font as a font set's text font, through the real font
//! helper: the font helper describes the face as not monospaced and takes
//! the set's character cell from its digit zero, as wide as the zero's
//! advance at the cell's height. Each character keeps its own size, a
//! narrow letter narrower than a wide one, and a letter wider than the cell
//! carries its ink past the cell into both neighbours. A monospace face
//! keeps the W rule's cell, and the description and the cell agree on
//! which face is which.
//!
//! References:
//! - ADR-1311 D1: a proportional face draws in a cell as wide as its zero, and a wider glyph reaches into its neighbours.
//! - ADR-1205 D6, its note of 2026-11-29: a proportional face may fill the text role, and the console draws it in its grid.
//! - ADR-1200 D17: the text font sets the cell, a monospace outline one by the W rule.
//! - ADR-1302 D1, D2, D6: a glyph is centred on its advance, and ink past its cell goes to its ink box.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use vtium_font::set::{Set, SetFace};
use vtium_font::{Cell, Face as _, Style, Width};
use vtium_font_helper::outline::{cell_width, mark_fixed_pitch};
use vtium_font_helper::serve::{Engine, FritText, OwnCell, Paths};
use vtium_testfont::ttf::{self, Glyph};

/// `Test Serif`: a proportional outline font. Its space, `i`, `A`, `M`,
/// `W` and `0` each advance by a width of their own, from 250 to 940 units
/// of a 1000-unit em, and each letter's ink fills most of its advance.
/// The zero advances 500 units, and its ink reaches 40 units past each side
/// of its advance, so a cell that counted the zero's ink would be wider
/// than its advance.
fn test_serif() -> ttf::Font {
    let mut font = ttf::test_mono();
    font.family = "Test Serif".to_owned();
    font.glyphs = vec![
        Glyph::empty(500),
        Glyph::empty(250),
        Glyph::rect(280, 60, 0, 220, 700),
        Glyph::rect(650, 40, 0, 610, 700),
        Glyph::rect(860, 40, 0, 820, 700),
        Glyph::rect(940, 20, 0, 920, 700),
        Glyph::rect(500, -40, 0, 540, 700),
    ];
    font.cmap = vec![
        (0x20, 1),
        (0x30, 6),
        (0x41, 3),
        (0x4d, 4),
        (0x57, 5),
        (0x69, 2),
    ];
    font.colr = Vec::new();
    font.palette = Vec::new();
    font
}

/// `Test Serif Bold`: Test Serif's bold face, its zero advancing 560 units.
fn test_serif_bold() -> ttf::Font {
    let mut font = test_serif();
    font.family = "Test Serif Bold".to_owned();
    if let Some(zero) = font.glyphs.get_mut(6) {
        *zero = Glyph::rect(560, -40, 0, 600, 700);
    }
    font
}

/// `Test Even`: a monospace face that does not mark itself fixed-pitch but
/// maps every printable ASCII character at 600 units. Its W's ink reaches
/// 50 units past each side of its advance, so the W rule's cell, which
/// counts W's ink, is wider than its zero's advance.
fn test_even() -> ttf::Font {
    let mut font = ttf::test_mono();
    font.family = "Test Even".to_owned();
    font.glyphs = vec![
        Glyph::empty(600),
        Glyph::empty(600),
        Glyph::rect(600, 100, 0, 500, 700),
        Glyph::rect(600, -50, 0, 650, 700),
    ];
    font.cmap = (0x20..=0x7e)
        .map(|c| {
            (
                c,
                if c == 0x57 {
                    3
                } else if c == 0x20 {
                    1
                } else {
                    2
                },
            )
        })
        .collect();
    font.colr = Vec::new();
    font.palette = Vec::new();
    font
}

/// A folder of the test's own under the target's temporary folder, with
/// each of `fonts`, a file name and its bytes, under `fonts/`.
fn world(test: &str, fonts: &[(&str, Vec<u8>)]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("vtium-proportional")
        .join(test);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("fonts")).expect("mkdir");
    for (name, bytes) in fonts {
        fs::write(root.join("fonts").join(name), bytes).expect("the font");
    }
    root
}

/// The font set `text` over the fonts in `root`'s `fonts/`, loaded.
fn engine(root: &Path, text: &str) -> Engine {
    let paths = Paths {
        font_dirs: vec![root.join("fonts")],
        ..Paths::default()
    };
    let frit = FritText {
        name: "serif".to_owned(),
        text: text.to_owned(),
    };
    Engine::load(&frit, &paths, None).expect("the font set loads")
}

/// The outline cell `engine` gives at `height`.
fn own_cell(engine: &Engine, height: u32) -> Cell {
    match engine.own_cell(height) {
        Ok(OwnCell::Outline(cell)) => cell,
        other => panic!("no cell of its own at {height} pixels: {other:?}"),
    }
}

/// `engine`'s glyphs drawn in `cell`, as a face.
fn face_in(engine: &Engine, cell: Cell) -> SetFace {
    let bytes = engine
        .draw(cell, engine.coverage())
        .expect("draws")
        .expect("some glyph");
    let set = Arc::new(Set::from_bytes(bytes).expect("the set reads"));
    assert_eq!(set.cells(), vec![cell]);
    SetFace::new(set, cell.height).expect("a face")
}

/// The first and last columns of `c`'s glyph that hold ink, counted from
/// the left edge of its cell: negative left of the cell, and the cell's
/// width or more right of it.
fn inked_columns(face: &SetFace, c: char) -> (i32, i32) {
    let g = face
        .draw(&[c], Style::default())
        .unwrap_or_else(|| panic!("{c} draws"));
    assert_eq!(g.cells(), Width::Narrow, "{c} takes one cell");
    let (left, width, pixels): (i32, usize, Vec<u8>) = match g.ink() {
        Some(ink) => (ink.left(), ink.width() as usize, ink.pixels().to_vec()),
        None => {
            let rows: Vec<&[u8]> = g.rows().collect();
            let width = rows.first().map_or(0, |r| r.len());
            (0, width, rows.concat())
        }
    };
    let inked: Vec<i32> = (0..width)
        .filter(|&x| pixels.iter().skip(x).step_by(width.max(1)).any(|&p| p != 0))
        .map(|x| left + i32::try_from(x).unwrap_or(i32::MAX))
        .collect();
    match (inked.first(), inked.last()) {
        (Some(&first), Some(&last)) => (first, last),
        _ => panic!("{c} has no ink"),
    }
}

// The zero advances 500 units of 1000. At 20 pixels the face is drawn at
// 19.5 pixels to the em, so the zero advances 9.75 pixels, a cell 10 wide,
// and at 32 pixels 15.75, a cell 16 wide. Its ink spans 580 units, 11.3
// and 18.3 pixels, which would give 12 and 19 if it counted. W's rule
// would give 19 and 30.
#[test]
fn a_proportional_face_takes_its_zeros_width_at_two_heights() {
    let serif = test_serif().build();
    let root = world("zero", &[("TestSerif-Regular.ttf", serif.clone())]);
    let engine = engine(&root, "name=serif\nsource=font:Test Serif\n");
    for (height, width) in [(20, 10), (32, 16)] {
        assert_eq!(own_cell(&engine, height), Cell { width, height });
        assert_eq!(cell_width(&[(&serif, "")], height), Ok(width));
    }
}

// The cell is the wider of the regular and bold faces' zeros: the bold
// zero advances 560 units, 10.92 pixels at 20, so the cell is 11 wide
#[test]
fn a_proportional_faces_cell_takes_its_bold_faces_zero() {
    let root = world(
        "bold",
        &[
            ("TestSerif-Regular.ttf", test_serif().build()),
            ("TestSerif-Bold.ttf", test_serif_bold().build()),
        ],
    );
    let alone = engine(&root, "name=serif\nsource=font:Test Serif\n");
    let both = engine(
        &root,
        "name=serif\nsource=font:Test Serif\nsource=font:Test Serif Bold\nstyle=bold\n",
    );
    assert_eq!(own_cell(&alone, 20).width, 10);
    assert_eq!(own_cell(&both, 20).width, 11);
}

// Each character keeps its own size in the zero's cell: W draws as wide
// as it draws in a cell wide enough to hold it, centred on its advance, so
// its ink reaches past both edges of the cell into each neighbour, and i
// stays narrower than the cell
#[test]
fn a_w_keeps_its_size_and_reaches_both_neighbours() {
    let root = world(
        "overhang",
        &[("TestSerif-Regular.ttf", test_serif().build())],
    );
    let engine = engine(&root, "name=serif\nsource=font:Test Serif\n");
    let cell = own_cell(&engine, 20);
    let zero = face_in(&engine, cell);
    let wide = face_in(
        &engine,
        Cell {
            width: 24,
            height: 20,
        },
    );
    let (first, last) = inked_columns(&zero, 'W');
    let (wide_first, wide_last) = inked_columns(&wide, 'W');
    assert_eq!(
        last - first,
        wide_last - wide_first,
        "W keeps its width: {first}..={last} in {cell:?}, {wide_first}..={wide_last} in a cell 24 wide"
    );
    let width = i32::try_from(cell.width).unwrap_or(i32::MAX);
    assert!(
        first < 0 && last >= width,
        "W's ink reaches both neighbours: {first}..={last} in {cell:?}"
    );
    let (i_first, i_last) = inked_columns(&zero, 'i');
    assert!(
        i_first >= 0 && i_last < width && i_last - i_first < last - first,
        "i stays in its cell and narrower than W: {i_first}..={i_last}"
    );
}

// A monospace face keeps the W rule: Test Even's zero advances 600 units,
// 9.3 pixels at 16, but its W's ink spans -0.78 to 10.08 pixels, 12
// columns, which the W rule's cell holds
#[test]
fn a_monospace_face_keeps_the_w_rule() {
    let even = test_even().build();
    let root = world("even", &[("TestEven-Regular.ttf", even.clone())]);
    let engine = engine(&root, "name=even\nsource=font:Test Even\n");
    assert_eq!(
        own_cell(&engine, 16),
        Cell {
            width: 12,
            height: 16
        }
    );
    assert_eq!(cell_width(&[(&even, "")], 16), Ok(12));
}

// The description and the cell never disagree: a face the description
// calls monospaced takes the W rule's cell, and one it calls proportional
// takes the zero's. Each face's two rules give different widths at 16
// pixels, so the cell shows which rule it took. Test Mono marked
// fixed-pitch is monospaced by its mark alone, though it maps only a few
// characters; without the mark it is proportional, and with no zero takes
// half the height.
#[test]
fn the_description_and_the_cell_agree_on_each_face() {
    let faces = [
        ("serif", test_serif().build(), 8, 15, false),
        ("even", test_even().build(), 9, 12, true),
        (
            "marked",
            mark_fixed_pitch(ttf::test_mono().build()),
            8,
            10,
            true,
        ),
        ("unmarked", ttf::test_mono().build(), 8, 10, false),
    ];
    for (name, bytes, zero, w_rule, monospaced) in faces {
        assert_ne!(zero, w_rule, "{name}: the two rules differ");
        let described = vtium_font_helper::describe::describe(&bytes, "face.ttf")
            .expect("the font helper describes the font");
        assert_eq!(described.faces[0].monospaced, monospaced, "{name}");
        let width = cell_width(&[(&bytes, "")], 16).expect("a width");
        assert_eq!(
            width,
            if monospaced { w_rule } else { zero },
            "{name}: described as monospaced {monospaced}"
        );
    }
}
