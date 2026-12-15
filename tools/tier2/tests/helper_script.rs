//! The superscript and subscript glyphs the font helper draws from GNU
//! Unifont, as the console draws tools/vt's `script-unifont` frit, judged
//! against the baselines of the in-process unifont that draws the same
//! screen: at 1x, at 2x, where each small glyph is Unifont's own, and at
//! 3x, where it is Unifont at twice its size and bold and italic act on
//! whole 2x2 blocks of its pixels.
//!
//! References:
//! - ADR-1202 D7: a small glyph drawn at a whole multiple j is widened by one of its own pixels, j screen pixels, and its rows shift by whole blocks of j.

use std::path::Path;

use vtium_tier2::draw::{self, FontKind};
use vtium_tier2::ppm;
use vtium_tier2::screens::CASES;

/// The screen `name` drawn through the helper's engine at the multiple
/// `k`, against its baseline; the rows of cells that differ, top first.
fn rows_off(name: &str, k: u32) -> Vec<u32> {
    let case = CASES
        .iter()
        .find(|c| c.screen.name == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let screen = draw::Screen {
        font: FontKind::HelperUnifontAt(k),
        ..case.screen
    };
    let drawn = draw::draw(&screen).unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("baselines")
        .join(format!("{name}.ppm"));
    let baseline = ppm::parse(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        (drawn.width(), drawn.height()),
        (baseline.width(), baseline.height()),
        "{name}"
    );
    let cell = 16 * k;
    let mut off: Vec<u32> = (0..drawn.height())
        .filter(|&y| drawn.row(y) != baseline.row(y))
        .map(|y| y / cell)
        .collect();
    off.dedup();
    off
}

#[test]
fn the_helpers_unifont_scripts_match_the_baselines_at_1x() {
    assert_eq!(rows_off("script-unifont", 1), Vec::<u32>::new());
}

#[test]
fn the_helpers_unifont_scripts_match_the_baselines_at_2x() {
    assert_eq!(rows_off("script-unifont-2x", 2), Vec::<u32>::new());
}

#[test]
fn the_helpers_unifont_scripts_bold_and_slant_whole_blocks_at_3x() {
    assert_eq!(rows_off("script-unifont-3x", 3), Vec::<u32>::new());
}
