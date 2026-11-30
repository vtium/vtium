//! Tier 2's screens, each with the golden that judges it.
//!
//! The first goldens were drawn with an outline font, DejaVu Sans Mono
//! through FreeType; two of them judge vtium where no outline glyph shows,
//! the two block screens, which hold only sprites and spaces. vtium's own
//! screens follow: text in unifont, color glyphs from an RGBA strike of a
//! vitrified set built in memory (vtium/vtium#23), the small displays in
//! the PSF fonts `tools/testfont` writes (vtium/vtium#75), vtium's own
//! drawing over a frame, its notices and on-screen display, at two display
//! sizes (ADR-1401 D5, D7), and pictures. The outline screens come last,
//! drawn from the test font set of outline fonts that [`crate::fonts`]
//! fetches (ADR-1503 D9).

use crate::draw::Screen;
use bidi::BIDI_CASES;
use font_sets::{FONT_SET_CASES, MERGED_CASES};
use grid::GRID_CASES;
use images::{OUTLINE_PICTURE_CASES, PICTURE_CASES};
use ink::INK_CASES;
use lines::LINE_CASES;
use login::LOGIN_CASES;
use looks::LOOK_CASES;
use outline::OUTLINE_CASES;
use overlays::OVERLAY_CASES;
use pointer::POINTER_CASES;
use small::SMALL_CASES;
use text::{MORE_TEXT_CASES, TEXT_CASES};

mod bidi;
mod font_sets;
mod grid;
mod images;
mod ink;
mod lines;
mod login;
mod looks;
mod outline;
mod overlays;
mod pointer;
mod small;
mod text;

/// A screen, whose golden is `tools/tier2/goldens/<name>.ppm`.
#[derive(Clone, Copy, Debug)]
pub struct Case {
    pub screen: Screen,
}

/// Every case, in the order the report lists them: the screens below,
/// then the ink screens, then the right-to-left screens.
pub const CASES: &[Case] =
    &join::<{ BASE.len() + 4 * INK_CASES.len() + BIDI_CASES.len() }>(BASE, &INK_CASES, &BIDI_CASES);

/// `base` followed by each of `ink`'s cases, then `rest`, `N` in all.
const fn join<const N: usize>(base: &[Case], ink: &[[Case; 4]], rest: &[Case]) -> [Case; N] {
    assert!(
        N == base.len() + 4 * ink.len() + rest.len(),
        "every case once"
    );
    let mut all = [base[0]; N];
    let mut i = 0;
    while i < base.len() {
        all[i] = base[i];
        i += 1;
    }
    let mut k = 0;
    while k < ink.len() {
        let mut j = 0;
        while j < 4 {
            all[base.len() + 4 * k + j] = ink[k][j];
            j += 1;
        }
        k += 1;
    }
    let mut r = 0;
    while r < rest.len() {
        all[base.len() + 4 * ink.len() + r] = rest[r];
        r += 1;
    }
    all
}

/// The screens before the ink screens, part by part.
const BASE_PARTS: &[&[Case]] = &[
    GRID_CASES,
    TEXT_CASES,
    POINTER_CASES,
    MORE_TEXT_CASES,
    SMALL_CASES,
    OVERLAY_CASES,
    PICTURE_CASES,
    OUTLINE_CASES,
    OUTLINE_PICTURE_CASES,
    FONT_SET_CASES,
    LINE_CASES,
    MERGED_CASES,
    LOGIN_CASES,
    LOOK_CASES,
];

/// The screens before the ink screens.
const BASE: &[Case] = &concat::<{ total(BASE_PARTS) }>(BASE_PARTS);

/// How many cases `parts` hold in all.
const fn total(parts: &[&[Case]]) -> usize {
    let mut n = 0;
    let mut p = 0;
    while p < parts.len() {
        n += parts[p].len();
        p += 1;
    }
    n
}

/// Each of `parts`' cases in order, `N` in all.
const fn concat<const N: usize>(parts: &[&[Case]]) -> [Case; N] {
    let mut all = [parts[0][0]; N];
    let mut i = 0;
    let mut p = 0;
    while p < parts.len() {
        let mut j = 0;
        while j < parts[p].len() {
            all[i] = parts[p][j];
            i += 1;
            j += 1;
        }
        p += 1;
    }
    assert!(i == N, "every case once");
    all
}

/// The outline screens whose drawing shows a defect, each listed in
/// `pending.tsv` with the issue that owes the fix. `tier2 run` does not
/// draw them, so no golden records the defect; `tier2 render` draws them
/// with the others, so the defect can be seen. When its fix lands, a
/// screen moves to [`CASES`], its golden is added and its pending row
/// goes.
pub const WAITING: &[Case] = &[];
