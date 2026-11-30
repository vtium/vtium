//! A proportional font as a font set's text font, through the real font
//! helper: the font helper describes the face as not monospaced, takes the
//! set's character cell from it by the W rule as it does for any outline
//! text font, and draws each character in one cell of that grid, a narrow
//! letter narrower than a wide one, so the console draws the set and its
//! text looks uneven.
//!
//! References:
//! - ADR-1205 D6, its note of 2026-11-29: a proportional face may fill the text role, and the console draws it in its grid.
//! - ADR-1200 D17: the text font sets the cell, an outline one by the W rule.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use vtium_font::set::{Set, SetFace};
use vtium_font::{Cell, Face as _, Style, Width};
use vtium_font_helper::serve::{Engine, FritText, OwnCell, Paths};
use vtium_testfont::ttf::{self, Glyph};

/// `Test Serif`: a proportional outline font. Its space, `i`, `A`, `M` and
/// `W` each advance by a width of their own, from 250 to 940 units of a
/// 1000-unit em, and each letter's ink fills most of its advance.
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
    ];
    font.cmap = vec![(0x20, 1), (0x69, 2), (0x41, 3), (0x4d, 4), (0x57, 5)];
    font.colr = Vec::new();
    font.palette = Vec::new();
    font
}

/// A folder of the test's own under the target's temporary folder, with
/// the font under `fonts/`.
fn world(test: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("vtium-proportional")
        .join(test);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("fonts")).expect("mkdir");
    fs::write(
        root.join("fonts/TestSerif-Regular.ttf"),
        test_serif().build(),
    )
    .expect("the font");
    root
}

/// How many columns of `c`'s glyph hold ink, in pixels.
fn ink_width(face: &SetFace, c: char) -> u32 {
    let g = face
        .draw(&[c], Style::default())
        .unwrap_or_else(|| panic!("{c} draws"));
    assert_eq!(g.cells(), Width::Narrow, "{c} takes one cell");
    if let Some(ink) = g.ink() {
        return ink.width();
    }
    let rows: Vec<&[u8]> = g.rows().collect();
    let width = rows.first().map_or(0, |r| r.len());
    let inked = (0..width)
        .filter(|&x| rows.iter().any(|r| r.get(x).is_some_and(|&p| p != 0)))
        .count();
    u32::try_from(inked).unwrap_or(u32::MAX)
}

#[test]
fn a_proportional_text_font_gets_a_cell_and_draws_each_character_in_it() {
    let described = vtium_font_helper::describe::describe(&test_serif().build(), "serif.ttf")
        .expect("the font helper describes the font");
    assert!(
        !described.faces[0].monospaced,
        "the face is proportional: {:?}",
        described.faces[0]
    );
    let root = world("cell");
    let paths = Paths {
        font_dirs: vec![root.join("fonts")],
        ..Paths::default()
    };
    let frit = FritText {
        name: "serif".to_owned(),
        text: "name=serif\nsource=font:Test Serif\n".to_owned(),
    };
    let engine = Engine::load(&frit, &paths, None).expect("the font set loads");
    let cell = match engine.own_cell(20) {
        Ok(OwnCell::Outline(cell)) => cell,
        other => panic!("no cell of its own at 20 pixels: {other:?}"),
    };
    assert_eq!(cell.height, 20);
    assert!(cell.width > 0, "{cell:?}");
    let bytes = engine
        .draw(cell, engine.coverage())
        .expect("draws")
        .expect("some glyph");
    let set = Arc::new(Set::from_bytes(bytes).expect("the set reads"));
    assert_eq!(set.cells(), vec![Cell { ..cell }]);
    let face = SetFace::new(set, cell.height).expect("a face");
    let (i, w) = (ink_width(&face, 'i'), ink_width(&face, 'W'));
    assert!(i > 0 && w > 0, "both letters have ink: i {i}, W {w}");
    assert!(i < w, "the narrow letter stays narrow: i {i}, W {w}");
    assert!(w <= cell.width, "W fits the cell: {w} in {cell:?}");
}
