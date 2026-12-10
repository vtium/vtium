//! The Symbols for Legacy Computing sprites (vtium/vtium#27, ADR-1209)
//! against a model written apart from `src/sprite/legacy.rs` and
//! `src/sprite/supplement.rs`, from the Unicode 18.0.0 character names and
//! the Unicode 18.0 code charts for Symbols for Legacy Computing
//! (U+1FB00-U+1FBFF) and its supplement (U+1CC00-U+1CEBF):
//! - every codepoint of U+1CEA0-U+1CEAF and U+1FB3C-U+1FBFF, and of the
//!   ranges ADR-1209's slice A names, is drawn as a sprite, or is a
//!   pictograph left to the face, or is unassigned; `tests/wires.rs` and
//!   `tests/large_type.rs` hold slice B's sprites, U+1FBBB and U+1FBBC
//!   among them;
//! - each sprite against the model built from its name, at every cell size
//!   from 1x1 to 32x64 with the light line thickening from 1 to 3 down the
//!   sizes, and in two large cells;
//! - literal masks of sprites from each family at a few sizes, odd widths
//!   among them.
//!
//! The model draws blocks, eighths, quarters, shades and fills pixel for
//! pixel, each edge at its exact fraction of the cell rounded as Ghostty's
//! common.zig Fraction.min() and max() round it. A slanted or curved shape
//! is held by the pixels it covers whole, which must be fully on, and the
//! pixels it misses, which must be off; the pixels its edge crosses may
//! take any coverage up to the shape's value.

use vtium_font::{Glyph, sprite};

/// The characters drawn as sprites, with their Unicode 18.0.0 names.
#[rustfmt::skip]
const NAMES: [(u32, &str); 280] = [
    (0x1cc21, "SEPARATED BLOCK QUADRANT-1"),
    (0x1cc22, "SEPARATED BLOCK QUADRANT-2"),
    (0x1cc23, "SEPARATED BLOCK QUADRANT-12"),
    (0x1cc24, "SEPARATED BLOCK QUADRANT-3"),
    (0x1cc25, "SEPARATED BLOCK QUADRANT-13"),
    (0x1cc26, "SEPARATED BLOCK QUADRANT-23"),
    (0x1cc27, "SEPARATED BLOCK QUADRANT-123"),
    (0x1cc28, "SEPARATED BLOCK QUADRANT-4"),
    (0x1cc29, "SEPARATED BLOCK QUADRANT-14"),
    (0x1cc2a, "SEPARATED BLOCK QUADRANT-24"),
    (0x1cc2b, "SEPARATED BLOCK QUADRANT-124"),
    (0x1cc2c, "SEPARATED BLOCK QUADRANT-34"),
    (0x1cc2d, "SEPARATED BLOCK QUADRANT-134"),
    (0x1cc2e, "SEPARATED BLOCK QUADRANT-234"),
    (0x1cc2f, "SEPARATED BLOCK QUADRANT-1234"),
    (0x1cc40, "SPARSE HORIZONTAL FILL"),
    (0x1cc41, "SPARSE VERTICAL FILL"),
    (0x1cc42, "ORTHOGONAL CROSSHATCH FILL"),
    (0x1cc43, "DIAGONAL CROSSHATCH FILL"),
    (0x1cc44, "DENSE VERTICAL FILL"),
    (0x1cc45, "DENSE HORIZONTAL FILL"),
    (0x1cc46, "SPECKLE FILL FRAME-1"),
    (0x1cc47, "SPECKLE FILL FRAME-2"),
    (0x1cc8a, "SQUARE FOUR CORNER DIAGONALS"),
    (0x1cc8b, "SQUARE FOUR CORNER BLACK TRIANGLES"),
    (0x1cc8c, "SQUARE APERTURE"),
    (0x1cc8d, "INVERSE BLACK DIAMOND"),
    (0x1cc8e, "LEFT AND UPPER ONE EIGHTH BLOCK CONTAINING BLACK SMALL SQUARE"),
    (0x1cc8f, "INVERSE BLACK SMALL SQUARE"),
    (0x1ce51, "SEPARATED BLOCK SEXTANT-1"),
    (0x1ce52, "SEPARATED BLOCK SEXTANT-2"),
    (0x1ce53, "SEPARATED BLOCK SEXTANT-12"),
    (0x1ce54, "SEPARATED BLOCK SEXTANT-3"),
    (0x1ce55, "SEPARATED BLOCK SEXTANT-13"),
    (0x1ce56, "SEPARATED BLOCK SEXTANT-23"),
    (0x1ce57, "SEPARATED BLOCK SEXTANT-123"),
    (0x1ce58, "SEPARATED BLOCK SEXTANT-4"),
    (0x1ce59, "SEPARATED BLOCK SEXTANT-14"),
    (0x1ce5a, "SEPARATED BLOCK SEXTANT-24"),
    (0x1ce5b, "SEPARATED BLOCK SEXTANT-124"),
    (0x1ce5c, "SEPARATED BLOCK SEXTANT-34"),
    (0x1ce5d, "SEPARATED BLOCK SEXTANT-134"),
    (0x1ce5e, "SEPARATED BLOCK SEXTANT-234"),
    (0x1ce5f, "SEPARATED BLOCK SEXTANT-1234"),
    (0x1ce60, "SEPARATED BLOCK SEXTANT-5"),
    (0x1ce61, "SEPARATED BLOCK SEXTANT-15"),
    (0x1ce62, "SEPARATED BLOCK SEXTANT-25"),
    (0x1ce63, "SEPARATED BLOCK SEXTANT-125"),
    (0x1ce64, "SEPARATED BLOCK SEXTANT-35"),
    (0x1ce65, "SEPARATED BLOCK SEXTANT-135"),
    (0x1ce66, "SEPARATED BLOCK SEXTANT-235"),
    (0x1ce67, "SEPARATED BLOCK SEXTANT-1235"),
    (0x1ce68, "SEPARATED BLOCK SEXTANT-45"),
    (0x1ce69, "SEPARATED BLOCK SEXTANT-145"),
    (0x1ce6a, "SEPARATED BLOCK SEXTANT-245"),
    (0x1ce6b, "SEPARATED BLOCK SEXTANT-1245"),
    (0x1ce6c, "SEPARATED BLOCK SEXTANT-345"),
    (0x1ce6d, "SEPARATED BLOCK SEXTANT-1345"),
    (0x1ce6e, "SEPARATED BLOCK SEXTANT-2345"),
    (0x1ce6f, "SEPARATED BLOCK SEXTANT-12345"),
    (0x1ce70, "SEPARATED BLOCK SEXTANT-6"),
    (0x1ce71, "SEPARATED BLOCK SEXTANT-16"),
    (0x1ce72, "SEPARATED BLOCK SEXTANT-26"),
    (0x1ce73, "SEPARATED BLOCK SEXTANT-126"),
    (0x1ce74, "SEPARATED BLOCK SEXTANT-36"),
    (0x1ce75, "SEPARATED BLOCK SEXTANT-136"),
    (0x1ce76, "SEPARATED BLOCK SEXTANT-236"),
    (0x1ce77, "SEPARATED BLOCK SEXTANT-1236"),
    (0x1ce78, "SEPARATED BLOCK SEXTANT-46"),
    (0x1ce79, "SEPARATED BLOCK SEXTANT-146"),
    (0x1ce7a, "SEPARATED BLOCK SEXTANT-246"),
    (0x1ce7b, "SEPARATED BLOCK SEXTANT-1246"),
    (0x1ce7c, "SEPARATED BLOCK SEXTANT-346"),
    (0x1ce7d, "SEPARATED BLOCK SEXTANT-1346"),
    (0x1ce7e, "SEPARATED BLOCK SEXTANT-2346"),
    (0x1ce7f, "SEPARATED BLOCK SEXTANT-12346"),
    (0x1ce80, "SEPARATED BLOCK SEXTANT-56"),
    (0x1ce81, "SEPARATED BLOCK SEXTANT-156"),
    (0x1ce82, "SEPARATED BLOCK SEXTANT-256"),
    (0x1ce83, "SEPARATED BLOCK SEXTANT-1256"),
    (0x1ce84, "SEPARATED BLOCK SEXTANT-356"),
    (0x1ce85, "SEPARATED BLOCK SEXTANT-1356"),
    (0x1ce86, "SEPARATED BLOCK SEXTANT-2356"),
    (0x1ce87, "SEPARATED BLOCK SEXTANT-12356"),
    (0x1ce88, "SEPARATED BLOCK SEXTANT-456"),
    (0x1ce89, "SEPARATED BLOCK SEXTANT-1456"),
    (0x1ce8a, "SEPARATED BLOCK SEXTANT-2456"),
    (0x1ce8b, "SEPARATED BLOCK SEXTANT-12456"),
    (0x1ce8c, "SEPARATED BLOCK SEXTANT-3456"),
    (0x1ce8d, "SEPARATED BLOCK SEXTANT-13456"),
    (0x1ce8e, "SEPARATED BLOCK SEXTANT-23456"),
    (0x1ce8f, "SEPARATED BLOCK SEXTANT-123456"),
    (0x1ce90, "UPPER LEFT ONE SIXTEENTH BLOCK"),
    (0x1ce91, "UPPER CENTRE LEFT ONE SIXTEENTH BLOCK"),
    (0x1ce92, "UPPER CENTRE RIGHT ONE SIXTEENTH BLOCK"),
    (0x1ce93, "UPPER RIGHT ONE SIXTEENTH BLOCK"),
    (0x1ce94, "UPPER MIDDLE LEFT ONE SIXTEENTH BLOCK"),
    (0x1ce95, "UPPER MIDDLE CENTRE LEFT ONE SIXTEENTH BLOCK"),
    (0x1ce96, "UPPER MIDDLE CENTRE RIGHT ONE SIXTEENTH BLOCK"),
    (0x1ce97, "UPPER MIDDLE RIGHT ONE SIXTEENTH BLOCK"),
    (0x1ce98, "LOWER MIDDLE LEFT ONE SIXTEENTH BLOCK"),
    (0x1ce99, "LOWER MIDDLE CENTRE LEFT ONE SIXTEENTH BLOCK"),
    (0x1ce9a, "LOWER MIDDLE CENTRE RIGHT ONE SIXTEENTH BLOCK"),
    (0x1ce9b, "LOWER MIDDLE RIGHT ONE SIXTEENTH BLOCK"),
    (0x1ce9c, "LOWER LEFT ONE SIXTEENTH BLOCK"),
    (0x1ce9d, "LOWER CENTRE LEFT ONE SIXTEENTH BLOCK"),
    (0x1ce9e, "LOWER CENTRE RIGHT ONE SIXTEENTH BLOCK"),
    (0x1ce9f, "LOWER RIGHT ONE SIXTEENTH BLOCK"),
    (0x1cea0, "RIGHT HALF LOWER ONE QUARTER BLOCK"),
    (0x1cea1, "RIGHT THREE QUARTERS LOWER ONE QUARTER BLOCK"),
    (0x1cea2, "LEFT THREE QUARTERS LOWER ONE QUARTER BLOCK"),
    (0x1cea3, "LEFT HALF LOWER ONE QUARTER BLOCK"),
    (0x1cea4, "LOWER HALF LEFT ONE QUARTER BLOCK"),
    (0x1cea5, "LOWER THREE QUARTERS LEFT ONE QUARTER BLOCK"),
    (0x1cea6, "UPPER THREE QUARTERS LEFT ONE QUARTER BLOCK"),
    (0x1cea7, "UPPER HALF LEFT ONE QUARTER BLOCK"),
    (0x1cea8, "LEFT HALF UPPER ONE QUARTER BLOCK"),
    (0x1cea9, "LEFT THREE QUARTERS UPPER ONE QUARTER BLOCK"),
    (0x1ceaa, "RIGHT THREE QUARTERS UPPER ONE QUARTER BLOCK"),
    (0x1ceab, "RIGHT HALF UPPER ONE QUARTER BLOCK"),
    (0x1ceac, "UPPER HALF RIGHT ONE QUARTER BLOCK"),
    (0x1cead, "UPPER THREE QUARTERS RIGHT ONE QUARTER BLOCK"),
    (0x1ceae, "LOWER THREE QUARTERS RIGHT ONE QUARTER BLOCK"),
    (0x1ceaf, "LOWER HALF RIGHT ONE QUARTER BLOCK"),
    (0x1fb3c, "LOWER LEFT BLOCK DIAGONAL LOWER MIDDLE LEFT TO LOWER CENTRE"),
    (0x1fb3d, "LOWER LEFT BLOCK DIAGONAL LOWER MIDDLE LEFT TO LOWER RIGHT"),
    (0x1fb3e, "LOWER LEFT BLOCK DIAGONAL UPPER MIDDLE LEFT TO LOWER CENTRE"),
    (0x1fb3f, "LOWER LEFT BLOCK DIAGONAL UPPER MIDDLE LEFT TO LOWER RIGHT"),
    (0x1fb40, "LOWER LEFT BLOCK DIAGONAL UPPER LEFT TO LOWER CENTRE"),
    (0x1fb41, "LOWER RIGHT BLOCK DIAGONAL UPPER MIDDLE LEFT TO UPPER CENTRE"),
    (0x1fb42, "LOWER RIGHT BLOCK DIAGONAL UPPER MIDDLE LEFT TO UPPER RIGHT"),
    (0x1fb43, "LOWER RIGHT BLOCK DIAGONAL LOWER MIDDLE LEFT TO UPPER CENTRE"),
    (0x1fb44, "LOWER RIGHT BLOCK DIAGONAL LOWER MIDDLE LEFT TO UPPER RIGHT"),
    (0x1fb45, "LOWER RIGHT BLOCK DIAGONAL LOWER LEFT TO UPPER CENTRE"),
    (0x1fb46, "LOWER RIGHT BLOCK DIAGONAL LOWER MIDDLE LEFT TO UPPER MIDDLE RIGHT"),
    (0x1fb47, "LOWER RIGHT BLOCK DIAGONAL LOWER CENTRE TO LOWER MIDDLE RIGHT"),
    (0x1fb48, "LOWER RIGHT BLOCK DIAGONAL LOWER LEFT TO LOWER MIDDLE RIGHT"),
    (0x1fb49, "LOWER RIGHT BLOCK DIAGONAL LOWER CENTRE TO UPPER MIDDLE RIGHT"),
    (0x1fb4a, "LOWER RIGHT BLOCK DIAGONAL LOWER LEFT TO UPPER MIDDLE RIGHT"),
    (0x1fb4b, "LOWER RIGHT BLOCK DIAGONAL LOWER CENTRE TO UPPER RIGHT"),
    (0x1fb4c, "LOWER LEFT BLOCK DIAGONAL UPPER CENTRE TO UPPER MIDDLE RIGHT"),
    (0x1fb4d, "LOWER LEFT BLOCK DIAGONAL UPPER LEFT TO UPPER MIDDLE RIGHT"),
    (0x1fb4e, "LOWER LEFT BLOCK DIAGONAL UPPER CENTRE TO LOWER MIDDLE RIGHT"),
    (0x1fb4f, "LOWER LEFT BLOCK DIAGONAL UPPER LEFT TO LOWER MIDDLE RIGHT"),
    (0x1fb50, "LOWER LEFT BLOCK DIAGONAL UPPER CENTRE TO LOWER RIGHT"),
    (0x1fb51, "LOWER LEFT BLOCK DIAGONAL UPPER MIDDLE LEFT TO LOWER MIDDLE RIGHT"),
    (0x1fb52, "UPPER RIGHT BLOCK DIAGONAL LOWER MIDDLE LEFT TO LOWER CENTRE"),
    (0x1fb53, "UPPER RIGHT BLOCK DIAGONAL LOWER MIDDLE LEFT TO LOWER RIGHT"),
    (0x1fb54, "UPPER RIGHT BLOCK DIAGONAL UPPER MIDDLE LEFT TO LOWER CENTRE"),
    (0x1fb55, "UPPER RIGHT BLOCK DIAGONAL UPPER MIDDLE LEFT TO LOWER RIGHT"),
    (0x1fb56, "UPPER RIGHT BLOCK DIAGONAL UPPER LEFT TO LOWER CENTRE"),
    (0x1fb57, "UPPER LEFT BLOCK DIAGONAL UPPER MIDDLE LEFT TO UPPER CENTRE"),
    (0x1fb58, "UPPER LEFT BLOCK DIAGONAL UPPER MIDDLE LEFT TO UPPER RIGHT"),
    (0x1fb59, "UPPER LEFT BLOCK DIAGONAL LOWER MIDDLE LEFT TO UPPER CENTRE"),
    (0x1fb5a, "UPPER LEFT BLOCK DIAGONAL LOWER MIDDLE LEFT TO UPPER RIGHT"),
    (0x1fb5b, "UPPER LEFT BLOCK DIAGONAL LOWER LEFT TO UPPER CENTRE"),
    (0x1fb5c, "UPPER LEFT BLOCK DIAGONAL LOWER MIDDLE LEFT TO UPPER MIDDLE RIGHT"),
    (0x1fb5d, "UPPER LEFT BLOCK DIAGONAL LOWER CENTRE TO LOWER MIDDLE RIGHT"),
    (0x1fb5e, "UPPER LEFT BLOCK DIAGONAL LOWER LEFT TO LOWER MIDDLE RIGHT"),
    (0x1fb5f, "UPPER LEFT BLOCK DIAGONAL LOWER CENTRE TO UPPER MIDDLE RIGHT"),
    (0x1fb60, "UPPER LEFT BLOCK DIAGONAL LOWER LEFT TO UPPER MIDDLE RIGHT"),
    (0x1fb61, "UPPER LEFT BLOCK DIAGONAL LOWER CENTRE TO UPPER RIGHT"),
    (0x1fb62, "UPPER RIGHT BLOCK DIAGONAL UPPER CENTRE TO UPPER MIDDLE RIGHT"),
    (0x1fb63, "UPPER RIGHT BLOCK DIAGONAL UPPER LEFT TO UPPER MIDDLE RIGHT"),
    (0x1fb64, "UPPER RIGHT BLOCK DIAGONAL UPPER CENTRE TO LOWER MIDDLE RIGHT"),
    (0x1fb65, "UPPER RIGHT BLOCK DIAGONAL UPPER LEFT TO LOWER MIDDLE RIGHT"),
    (0x1fb66, "UPPER RIGHT BLOCK DIAGONAL UPPER CENTRE TO LOWER RIGHT"),
    (0x1fb67, "UPPER RIGHT BLOCK DIAGONAL UPPER MIDDLE LEFT TO LOWER MIDDLE RIGHT"),
    (0x1fb68, "UPPER AND RIGHT AND LOWER TRIANGULAR THREE QUARTERS BLOCK"),
    (0x1fb69, "LEFT AND LOWER AND RIGHT TRIANGULAR THREE QUARTERS BLOCK"),
    (0x1fb6a, "UPPER AND LEFT AND LOWER TRIANGULAR THREE QUARTERS BLOCK"),
    (0x1fb6b, "LEFT AND UPPER AND RIGHT TRIANGULAR THREE QUARTERS BLOCK"),
    (0x1fb6c, "LEFT TRIANGULAR ONE QUARTER BLOCK"),
    (0x1fb6d, "UPPER TRIANGULAR ONE QUARTER BLOCK"),
    (0x1fb6e, "RIGHT TRIANGULAR ONE QUARTER BLOCK"),
    (0x1fb6f, "LOWER TRIANGULAR ONE QUARTER BLOCK"),
    (0x1fb70, "VERTICAL ONE EIGHTH BLOCK-2"),
    (0x1fb71, "VERTICAL ONE EIGHTH BLOCK-3"),
    (0x1fb72, "VERTICAL ONE EIGHTH BLOCK-4"),
    (0x1fb73, "VERTICAL ONE EIGHTH BLOCK-5"),
    (0x1fb74, "VERTICAL ONE EIGHTH BLOCK-6"),
    (0x1fb75, "VERTICAL ONE EIGHTH BLOCK-7"),
    (0x1fb76, "HORIZONTAL ONE EIGHTH BLOCK-2"),
    (0x1fb77, "HORIZONTAL ONE EIGHTH BLOCK-3"),
    (0x1fb78, "HORIZONTAL ONE EIGHTH BLOCK-4"),
    (0x1fb79, "HORIZONTAL ONE EIGHTH BLOCK-5"),
    (0x1fb7a, "HORIZONTAL ONE EIGHTH BLOCK-6"),
    (0x1fb7b, "HORIZONTAL ONE EIGHTH BLOCK-7"),
    (0x1fb7c, "LEFT AND LOWER ONE EIGHTH BLOCK"),
    (0x1fb7d, "LEFT AND UPPER ONE EIGHTH BLOCK"),
    (0x1fb7e, "RIGHT AND UPPER ONE EIGHTH BLOCK"),
    (0x1fb7f, "RIGHT AND LOWER ONE EIGHTH BLOCK"),
    (0x1fb80, "UPPER AND LOWER ONE EIGHTH BLOCK"),
    (0x1fb81, "HORIZONTAL ONE EIGHTH BLOCK-1358"),
    (0x1fb82, "UPPER ONE QUARTER BLOCK"),
    (0x1fb83, "UPPER THREE EIGHTHS BLOCK"),
    (0x1fb84, "UPPER FIVE EIGHTHS BLOCK"),
    (0x1fb85, "UPPER THREE QUARTERS BLOCK"),
    (0x1fb86, "UPPER SEVEN EIGHTHS BLOCK"),
    (0x1fb87, "RIGHT ONE QUARTER BLOCK"),
    (0x1fb88, "RIGHT THREE EIGHTHS BLOCK"),
    (0x1fb89, "RIGHT FIVE EIGHTHS BLOCK"),
    (0x1fb8a, "RIGHT THREE QUARTERS BLOCK"),
    (0x1fb8b, "RIGHT SEVEN EIGHTHS BLOCK"),
    (0x1fb8c, "LEFT HALF MEDIUM SHADE"),
    (0x1fb8d, "RIGHT HALF MEDIUM SHADE"),
    (0x1fb8e, "UPPER HALF MEDIUM SHADE"),
    (0x1fb8f, "LOWER HALF MEDIUM SHADE"),
    (0x1fb90, "INVERSE MEDIUM SHADE"),
    (0x1fb91, "UPPER HALF BLOCK AND LOWER HALF INVERSE MEDIUM SHADE"),
    (0x1fb92, "UPPER HALF INVERSE MEDIUM SHADE AND LOWER HALF BLOCK"),
    (0x1fb94, "LEFT HALF INVERSE MEDIUM SHADE AND RIGHT HALF BLOCK"),
    (0x1fb95, "CHECKER BOARD FILL"),
    (0x1fb96, "INVERSE CHECKER BOARD FILL"),
    (0x1fb97, "HEAVY HORIZONTAL FILL"),
    (0x1fb98, "UPPER LEFT TO LOWER RIGHT FILL"),
    (0x1fb99, "UPPER RIGHT TO LOWER LEFT FILL"),
    (0x1fb9a, "UPPER AND LOWER TRIANGULAR HALF BLOCK"),
    (0x1fb9b, "LEFT AND RIGHT TRIANGULAR HALF BLOCK"),
    (0x1fb9c, "UPPER LEFT TRIANGULAR MEDIUM SHADE"),
    (0x1fb9d, "UPPER RIGHT TRIANGULAR MEDIUM SHADE"),
    (0x1fb9e, "LOWER RIGHT TRIANGULAR MEDIUM SHADE"),
    (0x1fb9f, "LOWER LEFT TRIANGULAR MEDIUM SHADE"),
    (0x1fba0, "BOX DRAWINGS LIGHT DIAGONAL UPPER CENTRE TO MIDDLE LEFT"),
    (0x1fba1, "BOX DRAWINGS LIGHT DIAGONAL UPPER CENTRE TO MIDDLE RIGHT"),
    (0x1fba2, "BOX DRAWINGS LIGHT DIAGONAL MIDDLE LEFT TO LOWER CENTRE"),
    (0x1fba3, "BOX DRAWINGS LIGHT DIAGONAL MIDDLE RIGHT TO LOWER CENTRE"),
    (0x1fba4, "BOX DRAWINGS LIGHT DIAGONAL UPPER CENTRE TO MIDDLE LEFT TO LOWER CENTRE"),
    (0x1fba5, "BOX DRAWINGS LIGHT DIAGONAL UPPER CENTRE TO MIDDLE RIGHT TO LOWER CENTRE"),
    (0x1fba6, "BOX DRAWINGS LIGHT DIAGONAL MIDDLE LEFT TO LOWER CENTRE TO MIDDLE RIGHT"),
    (0x1fba7, "BOX DRAWINGS LIGHT DIAGONAL MIDDLE LEFT TO UPPER CENTRE TO MIDDLE RIGHT"),
    (0x1fba8, "BOX DRAWINGS LIGHT DIAGONAL UPPER CENTRE TO MIDDLE LEFT AND MIDDLE RIGHT TO LOWER CENTRE"),
    (0x1fba9, "BOX DRAWINGS LIGHT DIAGONAL UPPER CENTRE TO MIDDLE RIGHT AND MIDDLE LEFT TO LOWER CENTRE"),
    (0x1fbaa, "BOX DRAWINGS LIGHT DIAGONAL UPPER CENTRE TO MIDDLE RIGHT TO LOWER CENTRE TO MIDDLE LEFT"),
    (0x1fbab, "BOX DRAWINGS LIGHT DIAGONAL UPPER CENTRE TO MIDDLE LEFT TO LOWER CENTRE TO MIDDLE RIGHT"),
    (0x1fbac, "BOX DRAWINGS LIGHT DIAGONAL MIDDLE LEFT TO UPPER CENTRE TO MIDDLE RIGHT TO LOWER CENTRE"),
    (0x1fbad, "BOX DRAWINGS LIGHT DIAGONAL MIDDLE RIGHT TO UPPER CENTRE TO MIDDLE LEFT TO LOWER CENTRE"),
    (0x1fbae, "BOX DRAWINGS LIGHT DIAGONAL DIAMOND"),
    (0x1fbaf, "BOX DRAWINGS LIGHT HORIZONTAL WITH VERTICAL STROKE"),
    (0x1fbb5, "LEFTWARDS ARROW AND UPPER AND LOWER ONE EIGHTH BLOCK"),
    (0x1fbb6, "RIGHTWARDS ARROW AND UPPER AND LOWER ONE EIGHTH BLOCK"),
    (0x1fbb7, "DOWNWARDS ARROW AND RIGHT ONE EIGHTH BLOCK"),
    (0x1fbb8, "UPWARDS ARROW AND RIGHT ONE EIGHTH BLOCK"),
    (0x1fbbd, "NEGATIVE DIAGONAL CROSS"),
    (0x1fbbe, "NEGATIVE DIAGONAL MIDDLE RIGHT TO LOWER CENTRE"),
    (0x1fbbf, "NEGATIVE DIAGONAL DIAMOND"),
    (0x1fbce, "LEFT TWO THIRDS BLOCK"),
    (0x1fbcf, "LEFT ONE THIRD BLOCK"),
    (0x1fbd0, "BOX DRAWINGS LIGHT DIAGONAL MIDDLE RIGHT TO LOWER LEFT"),
    (0x1fbd1, "BOX DRAWINGS LIGHT DIAGONAL UPPER RIGHT TO MIDDLE LEFT"),
    (0x1fbd2, "BOX DRAWINGS LIGHT DIAGONAL UPPER LEFT TO MIDDLE RIGHT"),
    (0x1fbd3, "BOX DRAWINGS LIGHT DIAGONAL MIDDLE LEFT TO LOWER RIGHT"),
    (0x1fbd4, "BOX DRAWINGS LIGHT DIAGONAL UPPER LEFT TO LOWER CENTRE"),
    (0x1fbd5, "BOX DRAWINGS LIGHT DIAGONAL UPPER CENTRE TO LOWER RIGHT"),
    (0x1fbd6, "BOX DRAWINGS LIGHT DIAGONAL UPPER RIGHT TO LOWER CENTRE"),
    (0x1fbd7, "BOX DRAWINGS LIGHT DIAGONAL UPPER CENTRE TO LOWER LEFT"),
    (0x1fbd8, "BOX DRAWINGS LIGHT DIAGONAL UPPER LEFT TO MIDDLE CENTRE TO UPPER RIGHT"),
    (0x1fbd9, "BOX DRAWINGS LIGHT DIAGONAL UPPER RIGHT TO MIDDLE CENTRE TO LOWER RIGHT"),
    (0x1fbda, "BOX DRAWINGS LIGHT DIAGONAL LOWER LEFT TO MIDDLE CENTRE TO LOWER RIGHT"),
    (0x1fbdb, "BOX DRAWINGS LIGHT DIAGONAL UPPER LEFT TO MIDDLE CENTRE TO LOWER LEFT"),
    (0x1fbdc, "BOX DRAWINGS LIGHT DIAGONAL UPPER LEFT TO LOWER CENTRE TO UPPER RIGHT"),
    (0x1fbdd, "BOX DRAWINGS LIGHT DIAGONAL UPPER RIGHT TO MIDDLE LEFT TO LOWER RIGHT"),
    (0x1fbde, "BOX DRAWINGS LIGHT DIAGONAL LOWER LEFT TO UPPER CENTRE TO LOWER RIGHT"),
    (0x1fbdf, "BOX DRAWINGS LIGHT DIAGONAL UPPER LEFT TO MIDDLE RIGHT TO LOWER LEFT"),
    (0x1fbe0, "TOP JUSTIFIED LOWER HALF WHITE CIRCLE"),
    (0x1fbe1, "RIGHT JUSTIFIED LEFT HALF WHITE CIRCLE"),
    (0x1fbe2, "BOTTOM JUSTIFIED UPPER HALF WHITE CIRCLE"),
    (0x1fbe3, "LEFT JUSTIFIED RIGHT HALF WHITE CIRCLE"),
    (0x1fbe4, "UPPER CENTRE ONE QUARTER BLOCK"),
    (0x1fbe5, "LOWER CENTRE ONE QUARTER BLOCK"),
    (0x1fbe6, "MIDDLE LEFT ONE QUARTER BLOCK"),
    (0x1fbe7, "MIDDLE RIGHT ONE QUARTER BLOCK"),
    (0x1fbe8, "TOP JUSTIFIED LOWER HALF BLACK CIRCLE"),
    (0x1fbe9, "RIGHT JUSTIFIED LEFT HALF BLACK CIRCLE"),
    (0x1fbea, "BOTTOM JUSTIFIED UPPER HALF BLACK CIRCLE"),
    (0x1fbeb, "LEFT JUSTIFIED RIGHT HALF BLACK CIRCLE"),
    (0x1fbec, "TOP RIGHT JUSTIFIED LOWER LEFT QUARTER BLACK CIRCLE"),
    (0x1fbed, "BOTTOM LEFT JUSTIFIED UPPER RIGHT QUARTER BLACK CIRCLE"),
    (0x1fbee, "BOTTOM RIGHT JUSTIFIED UPPER LEFT QUARTER BLACK CIRCLE"),
    (0x1fbef, "TOP LEFT JUSTIFIED LOWER RIGHT QUARTER BLACK CIRCLE"),
];

/// The pictographs of U+1FB3C-U+1FBFF, left to the face: the pointer, check
/// mark, running man and inverse downwards arrow with its tip leftwards;
/// the folders; the saltire, pointing index, squared question mark, stick
/// figures, chevrons, cross mark and bracket; the segmented digits and the
/// alarm bell.
const LEFT_TO_THE_FACE: [(u32, u32); 4] = [
    (0x1fbb0, 0x1fbb4),
    (0x1fbb9, 0x1fbba),
    (0x1fbc0, 0x1fbcd),
    (0x1fbf0, 0x1fbfa),
];

/// The sprites of these ranges that `tests/wires.rs` holds: the voided
/// Greek cross and the right open squared dot (ADR-1209's slice B).
const HELD_ELSEWHERE: [(u32, u32); 1] = [(0x1fbbb, 0x1fbbc)];

/// Unassigned in Unicode 17.0.0.
const UNASSIGNED: [(u32, u32); 2] = [(0x1fb93, 0x1fb93), (0x1fbfb, 0x1fbff)];

/// The ranges vtium/vtium#27 names, then those of ADR-1209's slice A: the
/// separated quadrants, the fills, the cell-square terminal graphics, the
/// separated sextants and the one sixteenth blocks of the Supplement.
const ISSUE_RANGES: [(u32, u32); 9] = [
    (0x1cea0, 0x1ceaf),
    (0x1fb82, 0x1fb85),
    (0x1fbe4, 0x1fbe7),
    (0x1fb3c, 0x1fbff),
    (0x1cc21, 0x1cc2f),
    (0x1cc40, 0x1cc47),
    (0x1cc8a, 0x1cc8f),
    (0x1ce51, 0x1ce8f),
    (0x1ce90, 0x1ce9f),
];

fn named(cp: u32) -> Option<&'static str> {
    NAMES.iter().find(|(c, _)| *c == cp).map(|(_, n)| *n)
}

fn in_ranges(ranges: &[(u32, u32)], cp: u32) -> bool {
    ranges.iter().any(|&(a, b)| (a..=b).contains(&cp))
}

fn draw(cp: u32, w: u32, h: u32, t: u32) -> Glyph {
    let c = char::from_u32(cp).expect("a char");
    let g =
        sprite::draw(c, w, h, t).unwrap_or_else(|| panic!("U+{cp:04X} at {w}x{h} drew nothing"));
    assert_eq!((g.width(), g.height()), (w, h), "U+{cp:04X}");
    g
}

#[derive(Clone, Copy, Debug)]
struct Pt {
    x: f64,
    y: f64,
}

fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

/// The cross product of b - a and p - a: its sign says which side of the
/// line a-b `p` is on.
fn side(a: Pt, b: Pt, p: Pt) -> f64 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

fn dist2(p: Pt, q: Pt) -> f64 {
    (p.x - q.x) * (p.x - q.x) + (p.y - q.y) * (p.y - q.y)
}

/// The squared distance from `p` to the segment a-b.
fn seg_dist2(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let u = if len2 > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    dist2(p, pt(a.x + u * dx, a.y + u * dy))
}

/// Samples a pixel side, as `src/sprite.rs` takes them.
const SS: u32 = 8;

/// Past half a pixel's diagonal: a pixel whose centre is this much farther
/// than a shape's reach lies wholly outside it.
const HALF_DIAGONAL: f64 = 0.7072;

enum Shape {
    /// The side of the line a-b that holds the third point.
    Half(Pt, Pt, Pt),
    Tri([Pt; 3]),
    /// A convex polygon, its corners in order round it.
    Poly(Vec<Pt>),
    /// Within the radius of the segment.
    Seg(Pt, Pt, f64),
    /// From the inner radius to the outer one round the centre.
    Ring(Pt, f64, f64),
}

/// The part of `poly` on `inside`'s side of the line a-b (Sutherland and
/// Hodgman).
fn clip(poly: &[Pt], a: Pt, b: Pt, inside: Pt) -> Vec<Pt> {
    let s = side(a, b, inside);
    let keep = |p: Pt| side(a, b, p) * s >= 0.0;
    let mut out = Vec::new();
    for (i, &p) in poly.iter().enumerate() {
        let q = poly[(i + 1) % poly.len()];
        if keep(p) {
            out.push(p);
        }
        if keep(p) != keep(q) {
            let (fp, fq) = (side(a, b, p), side(a, b, q));
            let u = fp / (fp - fq);
            out.push(pt(p.x + u * (q.x - p.x), p.y + u * (q.y - p.y)));
        }
    }
    out
}

fn area(poly: &[Pt]) -> f64 {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (p, q) = (poly[i], poly[(i + 1) % n]);
            p.x * q.y - q.x * p.y
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

fn corners(x: u32, y: u32) -> [Pt; 4] {
    let (x, y) = (f64::from(x), f64::from(y));
    [
        pt(x, y),
        pt(x + 1.0, y),
        pt(x, y + 1.0),
        pt(x + 1.0, y + 1.0),
    ]
}

impl Shape {
    /// The exact share of the pixel at `x`, `y` a straight-edged shape
    /// covers; `None` for a curved one.
    fn share(&self, x: u32, y: u32) -> Option<f64> {
        let [p0, p1, p2, p3] = corners(x, y);
        let square = vec![p0, p1, p3, p2];
        match *self {
            Shape::Half(a, b, inside) => Some(area(&clip(&square, a, b, inside))),
            Shape::Tri(v) => {
                let mut poly = square;
                for i in 0..3 {
                    poly = clip(&poly, v[i], v[(i + 1) % 3], v[(i + 2) % 3]);
                }
                Some(area(&poly))
            }
            Shape::Poly(ref v) => {
                let mid = centroid(v);
                let mut poly = square;
                for i in 0..v.len() {
                    poly = clip(&poly, v[i], v[(i + 1) % v.len()], mid);
                }
                Some(area(&poly))
            }
            Shape::Seg(..) | Shape::Ring(..) => None,
        }
    }

    /// Whether the shape covers the pixel at `x`, `y` whole.
    fn covers(&self, x: u32, y: u32) -> bool {
        let c = corners(x, y);
        match *self {
            Shape::Half(a, b, inside) => {
                let s = side(a, b, inside);
                c.iter().all(|&p| side(a, b, p) * s >= 0.0)
            }
            Shape::Tri(v) => (0..3).all(|i| {
                let (a, b, o) = (v[i], v[(i + 1) % 3], v[(i + 2) % 3]);
                let s = side(a, b, o);
                c.iter().all(|&p| side(a, b, p) * s >= 0.0)
            }),
            Shape::Poly(ref v) => {
                let mid = centroid(v);
                (0..v.len()).all(|i| {
                    let (a, b) = (v[i], v[(i + 1) % v.len()]);
                    let s = side(a, b, mid);
                    c.iter().all(|&p| side(a, b, p) * s >= 0.0)
                })
            }
            Shape::Seg(a, b, r) => c.iter().all(|&p| seg_dist2(p, a, b) <= r * r),
            Shape::Ring(o, r0, r1) => {
                let far = c.iter().map(|&p| dist2(p, o)).fold(0.0, f64::max);
                far <= r1 * r1 && near2(o, x, y) >= r0 * r0
            }
        }
    }

    /// Whether the shape misses the pixel at `x`, `y` entirely.
    fn misses(&self, x: u32, y: u32) -> bool {
        let c = corners(x, y);
        let mid = pt(f64::from(x) + 0.5, f64::from(y) + 0.5);
        match *self {
            Shape::Half(a, b, inside) => {
                let s = side(a, b, inside);
                c.iter().all(|&p| side(a, b, p) * s < 0.0)
            }
            Shape::Tri(v) => (0..3).any(|i| {
                let (a, b, o) = (v[i], v[(i + 1) % 3], v[(i + 2) % 3]);
                let s = side(a, b, o);
                c.iter().all(|&p| side(a, b, p) * s < 0.0)
            }),
            Shape::Poly(ref v) => {
                let o = centroid(v);
                (0..v.len()).any(|i| {
                    let (a, b) = (v[i], v[(i + 1) % v.len()]);
                    let s = side(a, b, o);
                    c.iter().all(|&p| side(a, b, p) * s < 0.0)
                })
            }
            Shape::Seg(a, b, r) => seg_dist2(mid, a, b) > (r + HALF_DIAGONAL) * (r + HALF_DIAGONAL),
            Shape::Ring(o, r0, r1) => {
                let far = c.iter().map(|&p| dist2(p, o)).fold(0.0, f64::max);
                near2(o, x, y) > r1 * r1 || far < r0 * r0
            }
        }
    }
}

/// The mean of a polygon's corners, inside it when it is convex.
fn centroid(v: &[Pt]) -> Pt {
    let n = v.len() as f64;
    pt(
        v.iter().map(|p| p.x).sum::<f64>() / n,
        v.iter().map(|p| p.y).sum::<f64>() / n,
    )
}

/// The squared distance from `o` to the nearest point of the pixel.
fn near2(o: Pt, x: u32, y: u32) -> f64 {
    let (x, y) = (f64::from(x), f64::from(y));
    dist2(o, pt(o.x.clamp(x, x + 1.0), o.y.clamp(y, y + 1.0)))
}

/// A cell `w` by `h` with light lines `t` wide.
#[derive(Clone, Copy)]
struct Cell {
    w: u32,
    h: u32,
    t: u32,
}

impl Cell {
    fn wf(self) -> f64 {
        f64::from(self.w)
    }

    fn hf(self) -> f64 {
        f64::from(self.h)
    }

    /// The light lines' centre across `size`, as U+2500 and U+2502 draw
    /// them: (size - t) / 2 rounded down, plus half a line.
    fn mid(self, size: u32) -> f64 {
        f64::from(size.saturating_sub(self.t) / 2) + f64::from(self.t) / 2.0
    }
}

/// What a sprite should be.
enum Model {
    /// Every pixel.
    Exact(Vec<u8>),
    /// Pixels the shapes together cover whole are `on`, those they all miss
    /// are `off`, and the rest lie between.
    Cover { shapes: Vec<Shape>, on: u8, off: u8 },
    /// The pixels `blocks` holds at 0xff are 0xff, and the rest follow
    /// `shapes` as `Cover` does, from 0 to 0xff.
    Mixed { blocks: Vec<u8>, shapes: Vec<Shape> },
}

/// The near and far edges of `f0` to `f1` of `size`: Fraction.min(),
/// size - round((1 - f0) * size), and Fraction.max(), round(f1 * size).
fn edges(size: u32, f0: f64, f1: f64) -> (u32, u32) {
    let s = f64::from(size);
    (
        size - ((1.0 - f0) * s).round() as u32,
        (f1 * s).round() as u32,
    )
}

/// Fractions across and down a cell.
type Rect = ((f64, f64), (f64, f64));

const WHOLE: (f64, f64) = (0.0, 1.0);

fn paint(px: &mut [u8], c: Cell, r: Rect, v: u8) {
    let (x0, x1) = edges(c.w, r.0.0, r.0.1);
    let (y0, y1) = edges(c.h, r.1.0, r.1.1);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = &mut px[(y * c.w + x) as usize];
            *p = (*p).max(v);
        }
    }
}

/// The band `f` of the cell along `side`.
fn band(side: &str, f: f64) -> Rect {
    match side {
        "LEFT" => ((0.0, f), WHOLE),
        "RIGHT" => ((1.0 - f, 1.0), WHOLE),
        "UPPER" => (WHOLE, (0.0, f)),
        "LOWER" => (WHOLE, (1.0 - f, 1.0)),
        _ => panic!("no side {side}"),
    }
}

fn meet(a: Rect, b: Rect) -> Rect {
    (
        (a.0.0.max(b.0.0), a.0.1.min(b.0.1)),
        (a.1.0.max(b.1.0), a.1.1.min(b.1.1)),
    )
}

fn number(word: &str) -> f64 {
    match word {
        "ONE" => 1.0,
        "TWO" => 2.0,
        "THREE" => 3.0,
        "FIVE" => 5.0,
        "SEVEN" => 7.0,
        "QUARTER" | "QUARTERS" => 4.0,
        "EIGHTH" | "EIGHTHS" => 8.0,
        "THIRD" | "THIRDS" => 3.0,
        _ => panic!("no number {word}"),
    }
}

/// "HALF", or a count and a denominator: "THREE EIGHTHS".
fn fraction(words: &[&str]) -> f64 {
    match words {
        ["HALF"] => 0.5,
        [n, d] => number(n) / number(d),
        _ => panic!("no fraction {words:?}"),
    }
}

/// A point named on the smooth mosaics' grid: thirds down the sides,
/// halves along the top and bottom.
fn mosaic_point(c: Cell, name: &str) -> Pt {
    let (x, y) = match name {
        "UPPER LEFT" => (0.0, 0.0),
        "UPPER CENTRE" => (0.5, 0.0),
        "UPPER RIGHT" => (1.0, 0.0),
        "UPPER MIDDLE LEFT" => (0.0, 1.0 / 3.0),
        "UPPER MIDDLE RIGHT" => (1.0, 1.0 / 3.0),
        "LOWER MIDDLE LEFT" => (0.0, 2.0 / 3.0),
        "LOWER MIDDLE RIGHT" => (1.0, 2.0 / 3.0),
        "LOWER LEFT" => (0.0, 1.0),
        "LOWER CENTRE" => (0.5, 1.0),
        "LOWER RIGHT" => (1.0, 1.0),
        _ => panic!("no mosaic point {name}"),
    };
    pt(x * c.wf(), y * c.hf())
}

/// A point named on a diagonal line, and whether it lies on the cell's
/// edge. The centres are the light lines' centres, so the diagonals meet
/// box drawing's lines.
fn line_point(c: Cell, name: &str) -> (Pt, bool) {
    let (v, h) = name.split_once(' ').expect("two words");
    let x = match h {
        "LEFT" => 0.0,
        "CENTRE" => c.mid(c.w),
        "RIGHT" => c.wf(),
        _ => panic!("no point {name}"),
    };
    let y = match v {
        "UPPER" => 0.0,
        "MIDDLE" => c.mid(c.h),
        "LOWER" => c.hf(),
        _ => panic!("no point {name}"),
    };
    (pt(x, y), name != "MIDDLE CENTRE")
}

/// `p` moved far from `q` along the line through both: a line that ends on
/// the cell's edge runs on through it, cut off by the edge.
fn beyond(p: Pt, q: Pt, c: Cell) -> Pt {
    let (dx, dy) = (p.x - q.x, p.y - q.y);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return p;
    }
    // far past the cell in any direction
    let k = 4.0 * (c.wf() + c.hf()) / len2.sqrt();
    pt(p.x + dx * k, p.y + dy * k)
}

/// The segments of light diagonals named "P TO Q TO R AND S TO T".
fn diagonals(c: Cell, spec: &str, out: &mut Vec<Shape>) {
    let spec = match spec {
        "DIAMOND" => "UPPER CENTRE TO MIDDLE LEFT TO LOWER CENTRE TO MIDDLE RIGHT TO UPPER CENTRE",
        "CROSS" => "UPPER LEFT TO LOWER RIGHT AND UPPER RIGHT TO LOWER LEFT",
        s => s,
    };
    let r = f64::from(c.t) / 2.0;
    for path in spec.split(" AND ") {
        let pts: Vec<(Pt, bool)> = path.split(" TO ").map(|n| line_point(c, n)).collect();
        for pair in pts.windows(2) {
            let ((a, a_edge), (b, b_edge)) = (pair[0], pair[1]);
            let a2 = if a_edge { beyond(a, b, c) } else { a };
            let b2 = if b_edge { beyond(b, a, c) } else { b };
            out.push(Shape::Seg(a2, b2, r));
        }
    }
}

/// The checkerboard: four squares across, and down the even number of rows
/// nearest to square ones, at least two, so the board tiles across cells.
fn checkerboard(c: Cell, odd: u32) -> Vec<u8> {
    let mut px = vec![0; (c.w * c.h) as usize];
    let rows = 2 * ((2.0 * c.hf() / c.wf()).round() as u32).max(1);
    let edge =
        |size: u32, i: u32, n: u32| (f64::from(size) * f64::from(i) / f64::from(n)).round() as u32;
    for j in 0..rows {
        for i in 0..4 {
            if (i + j) % 2 != odd {
                continue;
            }
            for y in edge(c.h, j, rows)..edge(c.h, j + 1, rows) {
                for x in edge(c.w, i, 4)..edge(c.w, i + 1, 4) {
                    px[(y * c.w + x) as usize] = 0xff;
                }
            }
        }
    }
    px
}

/// Diagonal hatching: light lines parallel to the diagonal from the upper
/// left (or, `rising`, the upper right), evenly spaced so they run on into
/// the cells beside and below, as many across the cell as leaves at least a
/// line's width clear between them, and at least one.
fn hatch(c: Cell, rising: bool) -> Vec<Shape> {
    let apart = |n: u32| wf_hf(c) / (f64::from(n) * (c.wf() * c.wf() + c.hf() * c.hf()).sqrt());
    let n = (1..=c.w)
        .rev()
        .find(|&n| apart(n) >= 2.0 * f64::from(c.t))
        .unwrap_or(1);
    let s = c.wf() / f64::from(n);
    let r = f64::from(c.t) / 2.0;
    let n = i64::from(n);
    (-n - 1..=n + 1)
        .map(|k| {
            let o = k as f64 * s;
            let (a, b) = if rising {
                (pt(c.wf() + o, 0.0), pt(o, c.hf()))
            } else {
                (pt(o, 0.0), pt(c.wf() + o, c.hf()))
            };
            Shape::Seg(beyond(a, b, c), beyond(b, a, c), r)
        })
        .collect()
}

fn wf_hf(c: Cell) -> f64 {
    c.wf() * c.hf()
}

/// The pixels from `lo` to `hi` across and down, held to the cell; an end
/// before its start is empty.
fn fill_px(px: &mut [u8], c: Cell, x: (i64, i64), y: (i64, i64), v: u8) {
    let held = |a: i64, size: u32| a.clamp(0, i64::from(size)) as u32;
    for yy in held(y.0, c.h)..held(y.1, c.h) {
        for xx in held(x.0, c.w)..held(x.1, c.w) {
            px[(yy * c.w + xx) as usize] = v;
        }
    }
}

/// `f` of `size`, rounded half up, as a pixel edge.
fn at(size: u32, f: f64) -> i64 {
    (f * f64::from(size)).round() as i64
}

/// Line `i` of `n` lines evenly spaced across `size`, a light line wide:
/// centred on the middle of its share, its near edge rounded down, so the
/// lines keep their spacing into the next cell.
fn stripe(c: Cell, size: u32, i: u32, n: u32) -> (i64, i64) {
    let centre = f64::from(2 * i + 1) * f64::from(size) / f64::from(2 * n);
    let lo = (centre - f64::from(c.t) / 2.0).floor().max(0.0) as i64;
    (lo, lo + i64::from(c.t))
}

/// The number of lines down a cell that are as far apart as `across` lines
/// across it are: `across` times the height over the width, rounded, at
/// least one.
fn lines_down(c: Cell, across: u32) -> u32 {
    ((f64::from(across) * c.hf() / c.wf()).round() as u32).max(1)
}

/// The light lines of a fill: `across` vertical lines and `down` horizontal
/// ones, each evenly spaced over the cell.
fn fill_lines(c: Cell, across: u32, down: u32) -> Vec<u8> {
    let mut px = vec![0; (c.w * c.h) as usize];
    let (w, h) = (i64::from(c.w), i64::from(c.h));
    for i in 0..across {
        fill_px(&mut px, c, stripe(c, c.w, i, across), (0, h), 0xff);
    }
    for i in 0..down {
        fill_px(&mut px, c, (0, w), stripe(c, c.h, i, down), 0xff);
    }
    px
}

/// The model of a character that ADR-1209's slice A makes a sprite, or
/// `None` for another.
fn supplement(name: &str, c: Cell) -> Option<Model> {
    let mut px = vec![0u8; (c.w * c.h) as usize];
    let (wf, hf) = (c.wf(), c.hf());
    let t = i64::from(c.t);
    let r = f64::from(c.t) / 2.0;
    // "SEPARATED BLOCK SEXTANT-1246": the pieces the digits number, across
    // then down, each its share of the grid less a light line's gap at its
    // right and bottom
    let separated = [
        ("SEPARATED BLOCK QUADRANT-", 2u32),
        ("SEPARATED BLOCK SEXTANT-", 3),
    ];
    for (prefix, rows) in separated {
        if let Some(digits) = name.strip_prefix(prefix) {
            for d in digits.bytes().map(|d| u32::from(d - b'1')) {
                let (col, row) = (d % 2, d / 2);
                let x0 = at(c.w, f64::from(col) / 2.0);
                let x1 = at(c.w, f64::from(col + 1) / 2.0) - t;
                let y0 = at(c.h, f64::from(row) / f64::from(rows));
                let y1 = at(c.h, f64::from(row + 1) / f64::from(rows)) - t;
                fill_px(&mut px, c, (x0, x1), (y0, y1), 0xff);
            }
            return Some(Model::Exact(px));
        }
    }
    // "UPPER MIDDLE CENTRE LEFT ONE SIXTEENTH BLOCK": one block of a 4x4
    // grid, its edges rounded as the quarter blocks' are
    if let Some(place) = name.strip_suffix(" ONE SIXTEENTH BLOCK") {
        let rows = ["UPPER MIDDLE ", "LOWER MIDDLE ", "UPPER ", "LOWER "];
        let row_at = [1.0, 2.0, 0.0, 3.0];
        let i = rows.iter().position(|r| place.starts_with(r))?;
        let col = match &place[rows[i].len()..] {
            "LEFT" => 0.0,
            "CENTRE LEFT" => 1.0,
            "CENTRE RIGHT" => 2.0,
            "RIGHT" => 3.0,
            other => panic!("no column {other}"),
        };
        let row = row_at[i];
        paint(
            &mut px,
            c,
            (
                (col / 4.0, (col + 1.0) / 4.0),
                (row / 4.0, (row + 1.0) / 4.0),
            ),
            0xff,
        );
        return Some(Model::Exact(px));
    }
    // the fills, which tile across cells: two lines across a cell, and four
    // where they are dense, and as many down as leaves them about as far
    // apart
    let fill = match name {
        "SPARSE HORIZONTAL FILL" => Some((0, lines_down(c, 2))),
        "SPARSE VERTICAL FILL" => Some((2, 0)),
        "ORTHOGONAL CROSSHATCH FILL" => Some((2, lines_down(c, 2))),
        "DENSE VERTICAL FILL" => Some((4, 0)),
        "DENSE HORIZONTAL FILL" => Some((0, lines_down(c, 4))),
        _ => None,
    };
    if let Some((across, down)) = fill {
        return Some(Model::Exact(fill_lines(c, across, down)));
    }
    if name == "DIAGONAL CROSSHATCH FILL" {
        let mut shapes = hatch(c, false);
        shapes.extend(hatch(c, true));
        return Some(Model::Cover {
            shapes,
            on: 0xff,
            off: 0,
        });
    }
    // "SPECKLE FILL FRAME-1": square dots a light line wide on a grid four
    // across and four down for each cell width of height; frame 1 lights
    // the even rows and frame 2 the odd ones, each row's dots in every
    // other column, so each frame is a lattice of diamonds and the frames
    // take turns
    if let Some(frame) = name.strip_prefix("SPECKLE FILL FRAME-") {
        let rows = 4 * ((c.hf() / c.wf()).round() as u32).max(1);
        for row in 0..rows {
            for col in 0..4 {
                let lit = match frame {
                    "1" => row % 2 == 0 && col % 2 == (row / 2) % 2,
                    "2" => row % 2 == 1 && col % 2 == row.div_ceil(2) % 2,
                    _ => panic!("no frame {frame}"),
                };
                if lit {
                    let x = stripe(c, c.w, col, 4);
                    let y = stripe(c, c.h, row, rows);
                    fill_px(&mut px, c, x, y, 0xff);
                }
            }
        }
        return Some(Model::Exact(px));
    }
    // the cell's square: the points a third of each side from each corner
    let (w3, h3) = (wf / 3.0, hf / 3.0);
    let corner_cuts = [
        (pt(0.0, h3), pt(w3, 0.0), pt(0.0, 0.0)),
        (pt(wf - w3, 0.0), pt(wf, h3), pt(wf, 0.0)),
        (pt(wf, hf - h3), pt(wf - w3, hf), pt(wf, hf)),
        (pt(w3, hf), pt(0.0, hf - h3), pt(0.0, hf)),
    ];
    let (w2, h2) = (wf / 2.0, hf / 2.0);
    // the small square: half the cell's narrower side, rounded, in pixels
    // both ways
    let small = at(c.w, 0.5).min(at(c.h, 0.5));
    match name {
        // a light line across each corner, between the points a third of
        // the way along the sides from it, run on through the edges
        "SQUARE FOUR CORNER DIAGONALS" => {
            let shapes = corner_cuts
                .iter()
                .map(|&(a, b, _)| Shape::Seg(beyond(a, b, c), beyond(b, a, c), r))
                .collect();
            return Some(Model::Cover {
                shapes,
                on: 0xff,
                off: 0,
            });
        }
        "SQUARE FOUR CORNER BLACK TRIANGLES" => {
            let shapes = corner_cuts
                .iter()
                .map(|&(a, b, o)| Shape::Tri([a, b, o]))
                .collect();
            return Some(Model::Cover {
                shapes,
                on: 0xff,
                off: 0,
            });
        }
        // the cell black but for a diamond whose points touch the middle of
        // each side: a triangle in each corner
        "INVERSE BLACK DIAMOND" => {
            let shapes = vec![
                Shape::Tri([pt(0.0, 0.0), pt(w2, 0.0), pt(0.0, h2)]),
                Shape::Tri([pt(wf, 0.0), pt(w2, 0.0), pt(wf, h2)]),
                Shape::Tri([pt(wf, hf), pt(w2, hf), pt(wf, h2)]),
                Shape::Tri([pt(0.0, hf), pt(w2, hf), pt(0.0, h2)]),
            ];
            return Some(Model::Cover {
                shapes,
                on: 0xff,
                off: 0,
            });
        }
        // the cell's square outline a light line wide, and four blades:
        // each side of a diamond halfway in, run on one way to the edge
        "SQUARE APERTURE" => {
            let (w, h) = (i64::from(c.w), i64::from(c.h));
            fill_px(&mut px, c, (0, w), (0, t), 0xff);
            fill_px(&mut px, c, (0, w), (h - t, h), 0xff);
            fill_px(&mut px, c, (0, t), (0, h), 0xff);
            fill_px(&mut px, c, (w - t, w), (0, h), 0xff);
            let (left, top) = (pt(wf / 4.0, h2), pt(w2, hf / 4.0));
            let (right, bottom) = (pt(wf * 0.75, h2), pt(w2, hf * 0.75));
            let blades = [
                (left, pt(wf * 0.75, 0.0)),
                (top, pt(wf, hf * 0.75)),
                (right, pt(wf / 4.0, hf)),
                (bottom, pt(0.0, hf / 4.0)),
            ];
            let shapes = blades
                .iter()
                .map(|&(a, b)| Shape::Seg(a, beyond(b, a, c), r))
                .collect();
            return Some(Model::Mixed { blocks: px, shapes });
        }
        "LEFT AND UPPER ONE EIGHTH BLOCK CONTAINING BLACK SMALL SQUARE" => {
            paint(&mut px, c, band("LEFT", 0.125), 0xff);
            paint(&mut px, c, band("UPPER", 0.125), 0xff);
            // centred in what the eighths leave
            let (ex, ey) = (at(c.w, 0.125), at(c.h, 0.125));
            let x0 = ex + ((i64::from(c.w) - ex - small) / 2).max(0);
            let y0 = ey + ((i64::from(c.h) - ey - small) / 2).max(0);
            fill_px(&mut px, c, (x0, x0 + small), (y0, y0 + small), 0xff);
            return Some(Model::Exact(px));
        }
        "INVERSE BLACK SMALL SQUARE" => {
            px.fill(0xff);
            let x0 = (i64::from(c.w) - small) / 2;
            let y0 = (i64::from(c.h) - small) / 2;
            fill_px(&mut px, c, (x0, x0 + small), (y0, y0 + small), 0);
            return Some(Model::Exact(px));
        }
        _ => {}
    }
    // "LEFTWARDS ARROW AND UPPER AND LOWER ONE EIGHTH BLOCK": the eighth
    // blocks, and between them an arrow: a heavy shaft a whole number of
    // pixels across, centred as box drawing's heavy lines are, and a head
    // at a right angle
    let (way, blocks) = name.split_once(" ARROW AND ")?;
    for side in blocks.strip_suffix(" ONE EIGHTH BLOCK")?.split(" AND ") {
        paint(&mut px, c, band(side, 0.125), 0xff);
    }
    let heavy = 2 * t;
    let (e1, e7) = (0.125, 0.875);
    let shapes = match way {
        "LEFTWARDS" | "RIGHTWARDS" => {
            let y0 = ((i64::from(c.h) - heavy) / 2).max(0) as f64;
            let (y1, cy) = (y0 + heavy as f64, y0 + f64::from(c.t));
            let head = (wf * 3.0 / 8.0).min(hf / 4.0);
            let (tip, base, tail) = if way == "LEFTWARDS" {
                (wf * e1, wf * e1 + head, wf * e7)
            } else {
                (wf * e7, wf * e7 - head, wf * e1)
            };
            vec![
                Shape::Tri([pt(tip, cy), pt(base, cy - head), pt(base, cy + head)]),
                Shape::Poly(vec![pt(base, y0), pt(tail, y0), pt(tail, y1), pt(base, y1)]),
            ]
        }
        "DOWNWARDS" | "UPWARDS" => {
            let x0 = ((7 * i64::from(c.w) - 16 * t) / 16).max(0) as f64;
            let (x1, cx) = (x0 + heavy as f64, x0 + f64::from(c.t));
            let head = (hf * 3.0 / 8.0).min(wf * 5.0 / 16.0);
            let (tip, base, tail) = if way == "DOWNWARDS" {
                (hf * e7, hf * e7 - head, hf * e1)
            } else {
                (hf * e1, hf * e1 + head, hf * e7)
            };
            vec![
                Shape::Tri([pt(cx, tip), pt(cx - head, base), pt(cx + head, base)]),
                Shape::Poly(vec![pt(x0, base), pt(x1, base), pt(x1, tail), pt(x0, tail)]),
            ]
        }
        _ => panic!("no arrow {way}"),
    };
    Some(Model::Mixed { blocks: px, shapes })
}

fn model(name: &str, c: Cell) -> Model {
    if let Some(m) = supplement(name, c) {
        return m;
    }
    let mut px = vec![0u8; (c.w * c.h) as usize];
    let (wf, hf) = (c.wf(), c.hf());
    let centre = pt(wf / 2.0, hf / 2.0);
    let corner = |n: &str| match n {
        "UPPER LEFT" | "TOP LEFT" => pt(0.0, 0.0),
        "UPPER RIGHT" | "TOP RIGHT" => pt(wf, 0.0),
        "LOWER LEFT" | "BOTTOM LEFT" => pt(0.0, hf),
        "LOWER RIGHT" | "BOTTOM RIGHT" => pt(wf, hf),
        _ => panic!("no corner {n}"),
    };

    // smooth mosaics: "LOWER LEFT BLOCK DIAGONAL P TO Q", the cell on the
    // block's side of the line P-Q
    if let Some((block, line)) = name.split_once(" BLOCK DIAGONAL ") {
        let (p, q) = line.split_once(" TO ").expect("P TO Q");
        let shape = Shape::Half(mosaic_point(c, p), mosaic_point(c, q), corner(block));
        return Model::Cover {
            shapes: vec![shape],
            on: 0xff,
            off: 0,
        };
    }
    if let Some(spec) = name.strip_prefix("BOX DRAWINGS LIGHT DIAGONAL ") {
        let mut shapes = Vec::new();
        diagonals(c, spec, &mut shapes);
        return Model::Cover {
            shapes,
            on: 0xff,
            off: 0,
        };
    }
    if let Some(spec) = name.strip_prefix("NEGATIVE DIAGONAL ") {
        let mut shapes = Vec::new();
        diagonals(c, spec, &mut shapes);
        return Model::Cover {
            shapes,
            on: 0,
            off: 0xff,
        };
    }
    // "UPPER LEFT TRIANGULAR MEDIUM SHADE": the half of the cell on the
    // corner's side of the diagonal through the two corners beside it
    if let Some(at) = name.strip_suffix(" TRIANGULAR MEDIUM SHADE") {
        let o = corner(at);
        let shape = Shape::Tri([o, pt(wf - o.x, o.y), pt(o.x, hf - o.y)]);
        return Model::Cover {
            shapes: vec![shape],
            on: 0x80,
            off: 0,
        };
    }
    // "UPPER AND LOWER TRIANGULAR HALF BLOCK": a triangle on each edge named,
    // its apex at the cell's centre
    if let Some((sides, _)) = name.split_once(" TRIANGULAR ") {
        let shapes = sides
            .split(" AND ")
            .map(|s| {
                let (a, b) = match s {
                    "LEFT" => (pt(0.0, 0.0), pt(0.0, hf)),
                    "RIGHT" => (pt(wf, 0.0), pt(wf, hf)),
                    "UPPER" => (pt(0.0, 0.0), pt(wf, 0.0)),
                    "LOWER" => (pt(0.0, hf), pt(wf, hf)),
                    _ => panic!("no edge {s}"),
                };
                Shape::Tri([a, b, centre])
            })
            .collect();
        return Model::Cover {
            shapes,
            on: 0xff,
            off: 0,
        };
    }
    // "TOP RIGHT JUSTIFIED LOWER LEFT QUARTER BLACK CIRCLE": a circle as wide
    // as the cell's shorter side, centred on the edge or corner named;
    // white is its outline a light line wide
    if let Some((at, rest)) = name.split_once(" JUSTIFIED ") {
        let o = match at {
            "TOP" => pt(wf / 2.0, 0.0),
            "BOTTOM" => pt(wf / 2.0, hf),
            "LEFT" => pt(0.0, hf / 2.0),
            "RIGHT" => pt(wf, hf / 2.0),
            _ => corner(at),
        };
        let r = wf.min(hf) / 2.0;
        let r0 = if rest.ends_with("WHITE CIRCLE") {
            (r - f64::from(c.t)).max(0.0)
        } else {
            0.0
        };
        return Model::Cover {
            shapes: vec![Shape::Ring(o, r0, r)],
            on: 0xff,
            off: 0,
        };
    }
    if name.contains("MEDIUM SHADE") {
        // "UPPER HALF BLOCK AND LOWER HALF INVERSE MEDIUM SHADE"; the
        // inverse of half coverage is half coverage
        for part in name.split(" AND ") {
            let (what, v) = match part.strip_suffix(" BLOCK") {
                Some(w) => (w, 0xff),
                None => (part.strip_suffix(" MEDIUM SHADE").expect("a shade"), 0x80),
            };
            let what = what
                .trim_end_matches(" INVERSE")
                .trim_start_matches("INVERSE");
            let r = match what.split_once(' ') {
                Some((s, "HALF")) => band(s, 0.5),
                None if what.is_empty() => (WHOLE, WHOLE),
                _ => panic!("no shade {part}"),
            };
            paint(&mut px, c, r, v);
        }
        return Model::Exact(px);
    }
    match name {
        "CHECKER BOARD FILL" => return Model::Exact(checkerboard(c, 0)),
        "INVERSE CHECKER BOARD FILL" => return Model::Exact(checkerboard(c, 1)),
        // the second and fourth quarters down, so the bars tile down a column
        "HEAVY HORIZONTAL FILL" => {
            paint(&mut px, c, (WHOLE, (0.25, 0.5)), 0xff);
            paint(&mut px, c, (WHOLE, (0.75, 1.0)), 0xff);
            return Model::Exact(px);
        }
        "UPPER LEFT TO LOWER RIGHT FILL" => {
            return Model::Cover {
                shapes: hatch(c, false),
                on: 0xff,
                off: 0,
            };
        }
        "UPPER RIGHT TO LOWER LEFT FILL" => {
            return Model::Cover {
                shapes: hatch(c, true),
                on: 0xff,
                off: 0,
            };
        }
        // U+2500's light line across, and a heavy stroke down the middle half,
        // so it differs from U+2542, whose heavy line runs the cell's height
        "BOX DRAWINGS LIGHT HORIZONTAL WITH VERTICAL STROKE" => {
            let y0 = c.h.saturating_sub(c.t) / 2;
            let x0 = c.w.saturating_sub(2 * c.t) / 2;
            let (v0, v1) = edges(c.h, 0.25, 0.75);
            for y in 0..c.h {
                for x in 0..c.w {
                    let across = (y0..y0 + c.t).contains(&y);
                    let down = (x0..x0 + 2 * c.t).contains(&x) && (v0..v1).contains(&y);
                    if across || down {
                        px[(y * c.w + x) as usize] = 0xff;
                    }
                }
            }
            return Model::Exact(px);
        }
        _ => {}
    }
    let digits = |s: &str| s.bytes().map(|d| f64::from(d - b'0')).collect::<Vec<_>>();
    if let Some(n) = name.strip_prefix("VERTICAL ONE EIGHTH BLOCK-") {
        for d in digits(n) {
            paint(&mut px, c, (((d - 1.0) / 8.0, d / 8.0), WHOLE), 0xff);
        }
        return Model::Exact(px);
    }
    if let Some(n) = name.strip_prefix("HORIZONTAL ONE EIGHTH BLOCK-") {
        for d in digits(n) {
            paint(&mut px, c, (WHOLE, ((d - 1.0) / 8.0, d / 8.0)), 0xff);
        }
        return Model::Exact(px);
    }
    if let Some(sides) = name.strip_suffix(" ONE EIGHTH BLOCK") {
        for s in sides.split(" AND ") {
            paint(&mut px, c, band(s, 0.125), 0xff);
        }
        return Model::Exact(px);
    }
    // "UPPER CENTRE ONE QUARTER BLOCK": a block half the cell's width and
    // half its height, centred on the side
    let quarter = match name {
        "UPPER CENTRE ONE QUARTER BLOCK" => Some(((0.25, 0.75), (0.0, 0.5))),
        "LOWER CENTRE ONE QUARTER BLOCK" => Some(((0.25, 0.75), (0.5, 1.0))),
        "MIDDLE LEFT ONE QUARTER BLOCK" => Some(((0.0, 0.5), (0.25, 0.75))),
        "MIDDLE RIGHT ONE QUARTER BLOCK" => Some(((0.5, 1.0), (0.25, 0.75))),
        _ => None,
    };
    if let Some(r) = quarter {
        paint(&mut px, c, r, 0xff);
        return Model::Exact(px);
    }
    // "RIGHT HALF LOWER ONE QUARTER BLOCK": the lower quarter band, over the
    // right half; "UPPER ONE QUARTER BLOCK", "LEFT TWO THIRDS BLOCK": a band
    let words: Vec<&str> = name
        .strip_suffix(" BLOCK")
        .expect("a block")
        .split(' ')
        .collect();
    let r = match words.as_slice() {
        [side, amount @ .., across, "ONE", "QUARTER"] if !amount.is_empty() => {
            meet(band(side, fraction(amount)), band(across, 0.25))
        }
        [side, amount @ ..] => band(side, fraction(amount)),
        _ => panic!("no model for {name}"),
    };
    paint(&mut px, c, r, 0xff);
    Model::Exact(px)
}

/// Failures, reported together, the first 20 in full.
#[derive(Default)]
struct Failures(Vec<String>);

impl Failures {
    fn fail(&mut self, cp: u32, c: Cell, why: String) {
        self.0.push(format!(
            "U+{cp:04X} at {}x{} thickness {}: {why}",
            c.w, c.h, c.t
        ));
    }

    fn assert_none(self) {
        assert!(
            self.0.is_empty(),
            "{} failures, first:\n{}",
            self.0.len(),
            self.0[..self.0.len().min(20)].join("\n")
        );
    }
}

fn check(cp: u32, name: &str, c: Cell, f: &mut Failures) {
    let g = draw(cp, c.w, c.h, c.t);
    let px = g.pixels();
    match model(name, c) {
        Model::Exact(want) => {
            if px != want.as_slice() {
                f.fail(cp, c, "differs from the model".into());
            }
        }
        Model::Cover { shapes, on, off } => {
            if c.w >= 4 && c.h >= 8 && px.iter().all(|&p| p == off) {
                f.fail(cp, c, "blank".into());
            }
            cover(cp, c, px, &shapes, (on, off), None, f);
        }
        Model::Mixed { blocks, shapes } => {
            cover(cp, c, px, &shapes, (0xff, 0), Some(&blocks), f);
        }
    }
}

/// Holds `px` to `shapes` as `Model::Cover` describes, where the pixels
/// `blocks` holds at 0xff are 0xff whatever the shapes say.
fn cover(
    cp: u32,
    c: Cell,
    px: &[u8],
    shapes: &[Shape],
    (on, off): (u8, u8),
    blocks: Option<&[u8]>,
    f: &mut Failures,
) {
    for y in 0..c.h {
        for x in 0..c.w {
            let i = (y * c.w + x) as usize;
            let v = px[i];
            if blocks.is_some_and(|b| b[i] == 0xff) {
                if v != 0xff {
                    f.fail(cp, c, format!("{v:#04x} at {x},{y}, in a block"));
                    return;
                }
                continue;
            }
            // straight-edged shapes, which never overlap but along an
            // edge: within a sample a sample row, and a step of the
            // rounding down, of the exact area
            let share: Option<f64> = shapes.iter().map(|s| s.share(x, y)).sum();
            if let Some(share) = share {
                let exact = share * f64::from(on);
                let slack = f64::from(on) / f64::from(SS) + 1.0;
                if (f64::from(v) - exact).abs() > slack {
                    f.fail(cp, c, format!("{v:#04x} at {x},{y}, area {exact:.1}"));
                    return;
                }
            }
            let want = if shapes.iter().any(|s| s.covers(x, y)) {
                Some(on)
            } else if shapes.iter().all(|s| s.misses(x, y)) {
                Some(off)
            } else {
                None
            };
            let bad = match want {
                Some(w) => v != w,
                None => v > on.max(off),
            };
            if bad {
                f.fail(cp, c, format!("{v:#04x} at {x},{y}, want {want:?}"));
                return;
            }
        }
    }
}

/// The light line's thickness down the sizes, as a font's underline grows.
fn thickness(h: u32) -> u32 {
    1 + h / 24
}

// covers: text.sprites
#[test]
fn every_codepoint_in_the_ranges_is_a_sprite_or_left_to_the_face() {
    for (first, last) in ISSUE_RANGES {
        for cp in first..=last {
            let drawn = named(cp).is_some() || in_ranges(&HELD_ELSEWHERE, cp);
            let left = in_ranges(&LEFT_TO_THE_FACE, cp) || in_ranges(&UNASSIGNED, cp);
            assert!(
                drawn != left,
                "U+{cp:04X}: drawn {drawn}, left to the face {left}"
            );
            let c = char::from_u32(cp).expect("a char");
            assert_eq!(sprite::has(c), drawn, "U+{cp:04X}");
            assert_eq!(sprite::draw(c, 9, 17, 1).is_some(), drawn, "U+{cp:04X}");
        }
    }
    // the table holds only the ranges, in order, once each
    assert!(NAMES.windows(2).all(|p| p[0].0 < p[1].0));
    assert!(NAMES.iter().all(|&(cp, _)| in_ranges(&ISSUE_RANGES, cp)));
    // the pictures beside the Supplement's ranges stay with the face:
    // the bassinet after the fills, the four corner saltires before the
    // cell-square graphics, and the zigzag and strawberry after the one
    // quarter blocks
    for cp in [0x1cc48, 0x1cc89, 0x1ceb0, 0x1cebf] {
        assert!(
            !sprite::has(char::from_u32(cp).expect("a char")),
            "U+{cp:04X}"
        );
    }
}

/// Every sprite against the model in each cell from 1 to 32 wide and
/// `heights` high.
fn sweep(heights: std::ops::RangeInclusive<u32>) {
    let mut f = Failures::default();
    for h in heights {
        for w in 1..=32 {
            let c = Cell {
                w,
                h,
                t: thickness(h),
            };
            for (cp, name) in NAMES {
                check(cp, name, c, &mut f);
            }
        }
    }
    f.assert_none();
}

// The cells from 1x1 to 32x64, a band of heights a test so they run side
// by side.
// covers: text.sprites
#[test]
fn cells_1_to_24_high_match_the_model() {
    sweep(1..=24);
}

// covers: text.sprites
#[test]
fn cells_25_to_40_high_match_the_model() {
    sweep(25..=40);
}

// covers: text.sprites
#[test]
fn cells_41_to_52_high_match_the_model() {
    sweep(41..=52);
}

// covers: text.sprites
#[test]
fn cells_53_to_64_high_match_the_model() {
    sweep(53..=64);
}

// covers: text.sprites
#[test]
fn large_cells_match_the_model() {
    let mut f = Failures::default();
    for c in [
        Cell {
            w: 253,
            h: 509,
            t: 13,
        },
        Cell {
            w: 120,
            h: 80,
            t: 4,
        },
    ] {
        for (cp, name) in NAMES {
            check(cp, name, c, &mut f);
        }
    }
    // the blocks, eighths, shades and fills in the large cell the other
    // sprites are checked in
    let c = Cell {
        w: 1000,
        h: 2000,
        t: 1,
    };
    for (cp, name) in NAMES {
        if matches!(model(name, Cell { w: 2, h: 2, t: 1 }), Model::Exact(_)) {
            check(cp, name, c, &mut f);
        }
    }
    f.assert_none();
}

/// Sprites as text, a row a line: `#` fully on, `.` off, `:` the medium
/// shade (0x80), and a digit for any other coverage, in tenths rounded
/// down, at least 1.
fn mask(g: &Glyph) -> String {
    g.rows()
        .map(|row| {
            row.iter()
                .map(|&p| match p {
                    0xff => '#',
                    0 => '.',
                    0x80 => ':',
                    _ => char::from(b'0' + (u32::from(p) * 10 / 256).max(1) as u8),
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A character, its cell and light line thickness, and its mask.
type Literal = (u32, u32, u32, u32, &'static str);

/// Masks of sprites from each family, odd widths among them. The blocks,
/// eighths, quarters, shades and checkerboards were worked out by hand from
/// the rounding rule; the slanted and curved shapes were drawn, then read
/// against the code charts' glyphs and the geometry the model gives.
#[rustfmt::skip]
const LITERALS: &[Literal] = &[
    (0x1cea0, 9, 17, 1, "
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
....#####
....#####
....#####
....#####
"),
    (0x1cea5, 8, 15, 1, "
........
........
........
........
##......
##......
##......
##......
##......
##......
##......
##......
##......
##......
##......
"),
    (0x1fb82, 9, 17, 1, "
#########
#########
#########
#########
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
"),
    (0x1fb85, 7, 13, 1, "
#######
#######
#######
#######
#######
#######
#######
#######
#######
#######
.......
.......
.......
"),
    (0x1fbe4, 9, 17, 1, "
..#####..
..#####..
..#####..
..#####..
..#####..
..#####..
..#####..
..#####..
..#####..
.........
.........
.........
.........
.........
.........
.........
.........
"),
    (0x1fbe6, 10, 15, 1, "
..........
..........
..........
..........
#####.....
#####.....
#####.....
#####.....
#####.....
#####.....
#####.....
..........
..........
..........
..........
"),
    (0x1fb3c, 9, 18, 1, "
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
3........
91.......
#81......
##6......
###3.....
###91....
"),
    (0x1fb41, 8, 16, 1, "
...3####
..19####
.18#####
.6######
3#######
9#######
########
########
########
########
########
########
########
########
########
########
"),
    (0x1fb4b, 9, 18, 1, "
........1
........3
........6
........8
.......1#
.......3#
.......6#
.......8#
......1##
......3##
......6##
......8##
.....1###
.....3###
.....6###
.....8###
....1####
....3####
"),
    (0x1fb67, 7, 15, 1, "
#######
#######
#######
#######
#######
39#####
.17####
..159##
....28#
.....16
.......
.......
.......
.......
.......
"),
    (0x1fb6c, 9, 18, 1, "
2........
7........
#2.......
#7.......
##2......
##7......
###2.....
###7.....
####2....
####2....
###7.....
###2.....
##7......
##2......
#7.......
#2.......
7........
2........
"),
    (0x1fb68, 8, 16, 1, "
7#######
2#######
.7######
.2######
..7#####
..2#####
...7####
...2####
...2####
...7####
..2#####
..7#####
.2######
.7######
2#######
7#######
"),
    (0x1fb9a, 9, 16, 1, "
7#######7
19#####91
.5#####5.
.19###91.
..4###4..
..18#81..
...3#3...
....5....
....5....
...3#3...
..18#81..
..4###4..
.19###91.
.5#####5.
19#####91
7#######7
"),
    (0x1fb70, 9, 6, 1, "
.#.......
.#.......
.#.......
.#.......
.#.......
.#.......
"),
    (0x1fb7c, 9, 17, 1, "
#........
#........
#........
#........
#........
#........
#........
#........
#........
#........
#........
#........
#........
#........
#........
#########
#########
"),
    (0x1fb81, 8, 16, 1, "
########
########
........
........
########
########
........
........
########
########
........
........
........
........
########
########
"),
    (0x1fb91, 7, 9, 1, "
#######
#######
#######
#######
#######
:::::::
:::::::
:::::::
:::::::
"),
    (0x1fb8c, 9, 8, 1, "
:::::....
:::::....
:::::....
:::::....
:::::....
:::::....
:::::....
:::::....
"),
    (0x1fb95, 8, 16, 1, "
##..##..
##..##..
..##..##
..##..##
##..##..
##..##..
..##..##
..##..##
##..##..
##..##..
..##..##
..##..##
##..##..
##..##..
..##..##
..##..##
"),
    (0x1fb96, 9, 13, 1, "
..###..##
..###..##
##...##..
##...##..
..###..##
..###..##
..###..##
##...##..
##...##..
..###..##
..###..##
##...##..
##...##..
"),
    (0x1fb97, 9, 17, 1, "
.........
.........
.........
.........
#########
#########
#########
#########
#########
.........
.........
.........
.........
#########
#########
#########
#########
"),
    (0x1fb98, 8, 16, 1, "
8.641913
8319146.
38.64191
.8319146
138.6419
6.831914
9138.641
46.83191
19138.64
146.8319
419138.6
9146.831
6419138.
19146.83
.6419138
319146.8
"),
    (0x1fb99, 9, 18, 2, "
8118#3.3#
3.3#8118#
118#3.3#8
.3#8118#3
18#3.3#81
3#8118#3.
8#3.3#811
#8118#3.3
#3.3#8118
8118#3.3#
3.3#8118#
118#3.3#8
.3#8118#3
18#3.3#81
3#8118#3.
8#3.3#811
#8118#3.3
#3.3#8118
"),
    (0x1fb9c, 9, 12, 1, "
::::::::3
:::::::41
::::::41.
::::::1..
:::::3...
::::41...
:::41....
:::1.....
::3......
:41......
41.......
1........
"),
    (0x1fba0, 9, 18, 1, "
...38....
..182....
..37.....
.181.....
.46......
191......
46.......
91.......
5........
1........
.........
.........
.........
.........
.........
.........
.........
.........
"),
    (0x1fbae, 11, 18, 2, "
...4##5....
..19##92...
..5#75#81..
.19#118#5..
.6#6..2992.
1#91...5#81
7#5....18#5
#91.....299
#4.......5#
#4.......5#
#91.....299
7#5....18#5
1#91...5#81
.6#6..2992.
.19#118#5..
..5#75#81..
..19##92...
...4##5....
"),
    (0x1fbaf, 9, 17, 1, "
.........
.........
.........
.........
...##....
...##....
...##....
...##....
#########
...##....
...##....
...##....
...##....
.........
.........
.........
.........
"),
    (0x1fbbd, 9, 14, 1, "
19#####91
34#####43
917###719
#619#916#
##24#42##
##81618##
###5.5###
###5.5###
##81618##
##24#42##
#619#916#
917###719
34#####43
19#####91
"),
    (0x1fbbf, 8, 16, 1, "
##6.6###
##2419##
#71944##
#35#917#
819##62#
34####26
19####71
3######2
19####81
26####34
62###819
918##35#
#54#719#
#91926##
##3319##
##7.6###
"),
    (0x1fbce, 9, 6, 1, "
######...
######...
######...
######...
######...
######...
"),
    (0x1fbd0, 9, 18, 1, "
.........
.........
.........
.........
.........
.........
.........
........1
.......16
.......67
......571
.....571.
....481..
...481...
..391....
.381.....
391......
92.......
"),
    (0x1fbd8, 9, 18, 1, "
8.......8
73.....37
281...182
.64...46.
.191.191.
..64.46..
..19191..
...585...
...191...
.........
.........
.........
.........
.........
.........
.........
.........
.........
"),
    (0x1fbe0, 9, 18, 1, "
91.....19
73.....37
281...182
.3964693.
..13431..
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
"),
    (0x1fbe8, 10, 18, 1, "
9########9
7########7
2########2
.5######5.
..279972..
..........
..........
..........
..........
..........
..........
..........
..........
..........
..........
..........
..........
..........
"),
    (0x1fbec, 9, 18, 1, "
....4####
....2####
.....7###
.....17##
.......24
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
.........
"),
];

// covers: text.sprites
#[test]
fn chosen_sprites_match_their_literal_masks() {
    let mut failures = Vec::new();
    for &(cp, w, h, t, want) in LITERALS {
        let got = mask(&draw(cp, w, h, t));
        if got != want.trim_matches('\n') {
            failures.push(format!("U+{cp:04X} at {w}x{h} thickness {t}:\n{got}\n"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

// ADR-1209's slice A, the Supplement's separated mosaics, one sixteenth
// blocks, fills and cell-square graphics, and the arrows with one eighth
// blocks: how each meets the cells beside it, at the cells tier 3 draws
// (11x24, with Cullet Mono's text) and the console's 8x16, and in a cell
// whose light line is 2 pixels.

/// The cells the joins are checked in, each with its light line.
const JOIN_CELLS: [(u32, u32, u32); 3] = [(11, 24, 1), (8, 16, 1), (16, 34, 2)];

fn lit(g: &Glyph, x: u32, y: u32) -> bool {
    g.pixels()[(y * g.width() + x) as usize] != 0
}

/// `g` tiled `n` by `n`: whether the field's pixel at `x`, `y` is lit.
fn field(g: &Glyph) -> impl Fn(u32, u32) -> bool + '_ {
    move |x, y| lit(g, x % g.width(), y % g.height())
}

/// The runs of `true` and `false` along `0..len`, as (value, length).
fn runs(len: u32, on: impl Fn(u32) -> bool) -> Vec<(bool, u32)> {
    let mut out: Vec<(bool, u32)> = Vec::new();
    for i in 0..len {
        let v = on(i);
        match out.last_mut() {
            Some((last, n)) if *last == v => *n += 1,
            _ => out.push((v, 1)),
        }
    }
    out
}

/// The joined mosaic piece that the separated piece `bit` sits in: the
/// Block Elements quadrants, and the sextants' one-piece characters.
fn joined_piece(rows: u32, bit: u32) -> u32 {
    if rows == 2 {
        [0x2598, 0x259d, 0x2596, 0x2597][bit as usize]
    } else {
        // SEXTANT-1, -2, -3, -4, -5 and -6
        [0x1fb00, 0x1fb01, 0x1fb03, 0x1fb07, 0x1fb0f, 0x1fb1e][bit as usize]
    }
}

// A field of separated quadrants or sextants, all pieces on, is one even
// lattice: each column and row of the field is a gap exactly a light line
// wide or a run of piece, the same inside a cell and across its edges, and
// a pixel is lit exactly where its column and its row are. Each piece is
// the joined piece it sits in with that gap cut from its right and bottom.
// covers: text.sprites
#[test]
fn separated_pieces_leave_one_even_lattice_of_gaps() {
    for (w, h, t) in JOIN_CELLS {
        for (full, first, rows) in [(0x1cc2f, 0x1cc20, 2), (0x1ce8f, 0x1ce50, 3)] {
            let g = draw(full, w, h, t);
            let on = field(&g);
            let (fw, fh) = (3 * w, 3 * h);
            let col = |x: u32| (0..fh).any(|y| on(x, y));
            let row = |y: u32| (0..fw).any(|x| on(x, y));
            for y in 0..fh {
                for x in 0..fw {
                    assert_eq!(
                        on(x, y),
                        col(x) && row(y),
                        "U+{full:04X} {w}x{h} at {x},{y}"
                    );
                }
            }
            for (len, along, pieces) in [(fw, &col as &dyn Fn(u32) -> bool, 2), (fh, &row, rows)] {
                let r = runs(len, along);
                let gaps: Vec<u32> = r.iter().filter(|&&(v, _)| !v).map(|&(_, n)| n).collect();
                assert_eq!(
                    gaps,
                    vec![t; 3 * pieces as usize],
                    "U+{full:04X} {w}x{h} gaps {r:?}"
                );
                assert!(r[0].0, "U+{full:04X} {w}x{h}: a piece starts the cell");
            }
            // each piece is its joined piece less the gap on its right and
            // bottom; where the joined pieces of an odd cell overlap by a
            // pixel, the piece starts where the one before it ends
            for bit in 0..2 * rows {
                let piece = draw(first + (1 << bit), w, h, t);
                let joined = draw(joined_piece(rows, bit), w, h, t);
                let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
                for y in 0..h {
                    for x in 0..w {
                        if lit(&piece, x, y) {
                            assert!(
                                lit(&joined, x, y),
                                "U+{:04X} {w}x{h} at {x},{y}",
                                first + (1 << bit)
                            );
                            (x0, y0) = (x0.min(x), y0.min(y));
                            x1 = x1.max(x + 1);
                            y1 = y1.max(y + 1);
                        }
                    }
                }
                for y in 0..h {
                    for x in 0..w {
                        if lit(&joined, x, y) && !lit(&piece, x, y) {
                            let beyond = x >= x1 || y >= y1 || x + 1 == x0 || y + 1 == y0;
                            assert!(beyond, "U+{:04X} {w}x{h} at {x},{y}", first + (1 << bit));
                        }
                    }
                }
                // the gap a light line wide on the right and the bottom,
                // where the joined piece ends at the next piece or the edge
                let jx1 = (0..w)
                    .filter(|&x| (0..h).any(|y| lit(&joined, x, y)))
                    .max()
                    .unwrap()
                    + 1;
                let jy1 = (0..h)
                    .filter(|&y| (0..w).any(|x| lit(&joined, x, y)))
                    .max()
                    .unwrap()
                    + 1;
                assert!(
                    jx1 - x1 >= t && jx1 - x1 <= t + 1,
                    "U+{:04X} {w}x{h}",
                    first + (1 << bit)
                );
                assert!(
                    jy1 - y1 >= t && jy1 - y1 <= t + 1,
                    "U+{:04X} {w}x{h}",
                    first + (1 << bit)
                );
            }
            // every pattern is the union of its pieces
            for mask in 1..1u32 << (2 * rows) {
                let g = draw(first + mask, w, h, t);
                let pieces: Vec<Glyph> = (0..2 * rows)
                    .filter(|b| mask >> b & 1 == 1)
                    .map(|b| draw(first + (1 << b), w, h, t))
                    .collect();
                for y in 0..h {
                    for x in 0..w {
                        let want = pieces.iter().any(|p| lit(p, x, y));
                        assert_eq!(
                            lit(&g, x, y),
                            want,
                            "U+{:04X} {w}x{h} at {x},{y}",
                            first + mask
                        );
                    }
                }
            }
        }
    }
}

// The sixteen one sixteenth blocks tile their cell, a 4x4 grid: together
// they cover every pixel, each lies in its own quarter across and down,
// and those of the outer columns and rows reach the cell's edges, so they
// meet the blocks of the cells beside them.
// covers: text.sprites
#[test]
fn sixteen_one_sixteenth_blocks_fill_a_cell() {
    for (w, h, t) in JOIN_CELLS {
        let blocks: Vec<Glyph> = (0x1ce90..=0x1ce9f).map(|cp| draw(cp, w, h, t)).collect();
        for y in 0..h {
            for x in 0..w {
                assert!(
                    blocks.iter().any(|b| lit(b, x, y)),
                    "{w}x{h} at {x},{y} is empty"
                );
            }
        }
        for (i, b) in blocks.iter().enumerate() {
            let (col, row) = (i as u32 % 4, i as u32 / 4);
            let xs: Vec<u32> = (0..w).filter(|&x| (0..h).any(|y| lit(b, x, y))).collect();
            let ys: Vec<u32> = (0..h).filter(|&y| (0..w).any(|x| lit(b, x, y))).collect();
            let (x0, x1) = (xs[0], xs[xs.len() - 1] + 1);
            let (y0, y1) = (ys[0], ys[ys.len() - 1] + 1);
            // a solid rectangle within a pixel of its quarter
            for y in y0..y1 {
                for x in x0..x1 {
                    assert!(lit(b, x, y), "U+{:04X} {w}x{h} at {x},{y}", 0x1ce90 + i);
                }
            }
            let near =
                |v: u32, size: u32, k: u32| (i64::from(v) * 4 - i64::from(size * k)).abs() <= 4;
            assert!(
                near(x0, w, col) && near(x1, w, col + 1),
                "U+{:04X} {w}x{h} across",
                0x1ce90 + i
            );
            assert!(
                near(y0, h, row) && near(y1, h, row + 1),
                "U+{:04X} {w}x{h} down",
                0x1ce90 + i
            );
            assert_eq!(col == 0, x0 == 0, "U+{:04X} {w}x{h}", 0x1ce90 + i);
            assert_eq!(col == 3, x1 == w, "U+{:04X} {w}x{h}", 0x1ce90 + i);
            assert_eq!(row == 0, y0 == 0, "U+{:04X} {w}x{h}", 0x1ce90 + i);
            assert_eq!(row == 3, y1 == h, "U+{:04X} {w}x{h}", 0x1ce90 + i);
        }
    }
}

/// Where each run of lit lines starts along `len`, in a field of the fill
/// tiled three times.
fn starts(len: u32, on: impl Fn(u32) -> bool) -> Vec<u32> {
    (0..len)
        .filter(|&i| on(i) && (i == 0 || !on(i - 1)))
        .collect()
}

// Each fill tiles across cells: the lines of a horizontal, vertical or
// orthogonal fill are a light line thick and evenly spaced through a field
// of cells, the spacing across a cell's edge within a pixel of the spacing
// inside it; a dense fill has twice the lines of a sparse one across; the
// diagonal crosshatch's lines run on into the cell beside and below; and
// the two frames of the speckle fill light the same number of dots, never
// the same pixel, and keep their spacing across cells.
// covers: text.sprites
#[test]
fn fills_tile_across_cells() {
    for (w, h, t) in JOIN_CELLS {
        let (fw, fh) = (3 * w, 3 * h);
        // (codepoint, lines across, whether there are lines down)
        for (cp, across, down) in [
            (0x1cc40, 0, true),
            (0x1cc41, 2, false),
            (0x1cc42, 2, true),
            (0x1cc44, 4, false),
            (0x1cc45, 0, true),
        ] {
            let g = draw(cp, w, h, t);
            let on = field(&g);
            let full_col = |x: u32| (0..fh).all(|y| on(x, y));
            let full_row = |y: u32| (0..fw).all(|x| on(x, y));
            let cols = starts(fw, full_col);
            let rows = starts(fh, full_row);
            assert_eq!(
                cols.len() as u32,
                3 * across,
                "U+{cp:04X} {w}x{h} columns {cols:?}"
            );
            assert_eq!(rows.is_empty(), !down, "U+{cp:04X} {w}x{h} rows {rows:?}");
            for lines in [&cols, &rows] {
                let gaps: Vec<u32> = lines.windows(2).map(|p| p[1] - p[0]).collect();
                if let (Some(lo), Some(hi)) = (gaps.iter().min(), gaps.iter().max()) {
                    assert!(hi - lo <= 1, "U+{cp:04X} {w}x{h} spacing {gaps:?}");
                }
            }
            // each line a light line thick, and nothing lit off the lines
            for (len, full) in [(fw, &full_col as &dyn Fn(u32) -> bool), (fh, &full_row)] {
                for (v, n) in runs(len, full) {
                    assert!(!v || n == t, "U+{cp:04X} {w}x{h}: a line {n} thick");
                }
            }
            for y in 0..fh {
                for x in 0..fw {
                    assert_eq!(
                        on(x, y),
                        full_col(x) || full_row(y),
                        "U+{cp:04X} {w}x{h} at {x},{y}"
                    );
                }
            }
        }
        // dense has twice sparse's lines down, within one for the rounding
        let count = |cp| {
            let g = draw(cp, w, h, t);
            let on = field(&g);
            starts(fh, |y| (0..fw).all(|x| on(x, y))).len()
        };
        assert!(count(0x1cc45).abs_diff(2 * count(0x1cc40)) <= 3, "{w}x{h}");

        // the diagonal crosshatch: every lit pixel on a cell's right edge
        // has a lit pixel beside it in the next cell, a row up or down,
        // and likewise down across the bottom edge
        let g = draw(0x1cc43, w, h, t);
        let on = |x: u32, y: u32| g.pixels()[((y % h) * w + x % w) as usize] > 0x40;
        for y in 0..h {
            if on(w - 1, y + h) {
                assert!(
                    (y + h - 1..=y + h + 1).any(|yy| on(w, yy)),
                    "U+1CC43 {w}x{h} right at {y}"
                );
            }
        }
        for x in 0..w {
            if on(x + w, h - 1) {
                assert!(
                    (x + w - 1..=x + w + 1).any(|xx| on(xx, h)),
                    "U+1CC43 {w}x{h} bottom at {x}"
                );
            }
        }

        // the speckle's frames
        let one = draw(0x1cc46, w, h, t);
        let two = draw(0x1cc47, w, h, t);
        let dots = |g: &Glyph| g.pixels().iter().filter(|&&p| p != 0).count();
        assert!(dots(&one) > 0, "{w}x{h}");
        assert_eq!(dots(&one), dots(&two), "{w}x{h}");
        for y in 0..h {
            for x in 0..w {
                assert!(!(lit(&one, x, y) && lit(&two, x, y)), "{w}x{h} at {x},{y}");
            }
        }
        for g in [&one, &two] {
            let on = field(g);
            let rows = starts(fh, |y| (0..fw).any(|x| on(x, y)));
            let gaps: Vec<u32> = rows.windows(2).map(|p| p[1] - p[0]).collect();
            let (lo, hi) = (gaps.iter().min().unwrap(), gaps.iter().max().unwrap());
            assert!(hi - lo <= 1, "{w}x{h} speckle rows {gaps:?}");
        }
    }
}

// The cell-square graphics meet their neighbours: the corner diagonals,
// the corner triangles and the inverse diamond are as lit on the cell's
// right edge as on its left, and on its bottom as on its top, so four
// cells meeting at a corner close a diamond round it; the aperture's frame
// and the inverse small square's black run round the cell's edges; the
// eighth blocks of U+1CC8E are U+1FB7D's; and each small square is a
// square, half the cell wide.
// covers: text.sprites
#[test]
fn cell_square_graphics_meet_their_neighbours() {
    for (w, h, t) in JOIN_CELLS {
        for cp in [0x1cc8a, 0x1cc8b, 0x1cc8d] {
            let g = draw(cp, w, h, t);
            let px = |x: u32, y: u32| g.pixels()[(y * w + x) as usize];
            let left: Vec<u8> = (0..h).map(|y| px(0, y)).collect();
            let right: Vec<u8> = (0..h).map(|y| px(w - 1, y)).collect();
            let top: Vec<u8> = (0..w).map(|x| px(x, 0)).collect();
            let bottom: Vec<u8> = (0..w).map(|x| px(x, h - 1)).collect();
            assert!(
                left.iter().any(|&p| p != 0),
                "U+{cp:04X} {w}x{h}: no ink on the edge"
            );
            assert_eq!(left, right, "U+{cp:04X} {w}x{h}");
            assert_eq!(top, bottom, "U+{cp:04X} {w}x{h}");
            if cp == 0x1cc8d {
                // the diamond's points touch the middle of each side, and
                // its middle is clear
                assert_eq!(px(w / 2, h / 2), 0, "U+1CC8D {w}x{h}");
                assert_eq!(px(0, 0), 0xff, "U+1CC8D {w}x{h}");
            } else {
                // the middle of each side lies between two corners' ink:
                // clear of the triangles, and less than half lit by the
                // diagonals, whose strokes at 8 pixels wide come within a
                // pixel of it
                let most = if cp == 0x1cc8b { 0 } else { 0x7f };
                let (l, t) = (left[(h / 2) as usize], top[(w / 2) as usize]);
                assert!(
                    l <= most && t <= most,
                    "U+{cp:04X} {w}x{h}: the side's middle is lit"
                );
                assert_eq!(px(w / 2, h / 2), 0, "U+{cp:04X} {w}x{h}");
            }
        }
        // the diagonals and the triangles end a third of the way along
        let tri = draw(0x1cc8b, w, h, t);
        let along = (0..w / 2).filter(|&x| lit(&tri, x, 0)).count() as u32;
        assert!(
            along.abs_diff(w / 3) <= 1,
            "U+1CC8B {w}x{h}: {along} along the top"
        );
        for cp in [0x1cc8c, 0x1cc8f] {
            let g = draw(cp, w, h, t);
            for x in 0..w {
                assert!(
                    lit(&g, x, 0) && lit(&g, x, h - 1),
                    "U+{cp:04X} {w}x{h} at {x}"
                );
            }
            for y in 0..h {
                assert!(
                    lit(&g, 0, y) && lit(&g, w - 1, y),
                    "U+{cp:04X} {w}x{h} at {y}"
                );
            }
        }
        let side = w.div_ceil(2).min(h.div_ceil(2));
        let hole = draw(0x1cc8f, w, h, t);
        let clear: Vec<(u32, u32)> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| !lit(&hole, x, y))
            .collect();
        assert_eq!(clear.len() as u32, side * side, "U+1CC8F {w}x{h}");
        let (cx, cy) = (clear[0].0 * 2 + side, clear[0].1 * 2 + side);
        assert!(
            cx.abs_diff(w) <= 1 && cy.abs_diff(h) <= 1,
            "U+1CC8F {w}x{h}: off centre"
        );
        let framed = draw(0x1cc8e, w, h, t);
        let eighths = draw(0x1fb7d, w, h, t);
        let mut square = 0;
        for y in 0..h {
            for x in 0..w {
                if lit(&eighths, x, y) {
                    assert!(lit(&framed, x, y), "U+1CC8E {w}x{h} at {x},{y}");
                } else if lit(&framed, x, y) {
                    square += 1;
                    // clear of the eighths
                    assert!(
                        !lit(&eighths, x.saturating_sub(1), y),
                        "U+1CC8E {w}x{h} at {x},{y}"
                    );
                    assert!(
                        !lit(&eighths, x, y.saturating_sub(1)),
                        "U+1CC8E {w}x{h} at {x},{y}"
                    );
                }
            }
        }
        assert_eq!(square, side * side, "U+1CC8E {w}x{h}");
    }
}

// Each arrow's one eighth blocks are those of U+1FB80 or U+2595, so they
// meet the eighth blocks beside them, and the arrow between them points
// the way its name says, its head wider than its shaft, clear of the
// blocks.
// covers: text.sprites
#[test]
fn arrows_keep_their_eighth_blocks_and_point_their_way() {
    for (w, h, t) in JOIN_CELLS {
        for (cp, blocks, across, forward) in [
            (0x1fbb5, 0x1fb80, true, false),
            (0x1fbb6, 0x1fb80, true, true),
            (0x1fbb7, 0x2595, false, true),
            (0x1fbb8, 0x2595, false, false),
        ] {
            let g = draw(cp, w, h, t);
            let b = draw(blocks, w, h, t);
            // the blocks' pixels, and a pixel's width round them, are the
            // blocks' alone
            let near_block = |x: u32, y: u32| {
                (x.saturating_sub(1)..(x + 2).min(w))
                    .any(|xx| (y.saturating_sub(1)..(y + 2).min(h)).any(|yy| lit(&b, xx, yy)))
            };
            for y in 0..h {
                for x in 0..w {
                    if lit(&b, x, y) {
                        assert_eq!(g.pixels()[(y * w + x) as usize], 0xff, "U+{cp:04X} {w}x{h}");
                    } else if near_block(x, y) {
                        assert!(
                            !lit(&g, x, y),
                            "U+{cp:04X} {w}x{h} at {x},{y} touches the block"
                        );
                    }
                }
            }
            // the arrow's ink along its length: the head is the widest
            // part, in the half of the arrow it points to
            let len = if across { w } else { h };
            let ink: Vec<u32> = (0..len)
                .map(|i| {
                    let n = if across { h } else { w };
                    (0..n)
                        .filter(|&j| {
                            let (x, y) = if across { (i, j) } else { (j, i) };
                            !lit(&b, x, y) && g.pixels()[(y * w + x) as usize] >= 0x80
                        })
                        .count() as u32
                })
                .collect();
            let widest = ink.iter().copied().max().unwrap();
            let at = ink.iter().position(|&n| n == widest).unwrap() as u32;
            let shaft = ink.iter().copied().filter(|&n| n > 0).min().unwrap();
            assert!(widest > shaft, "U+{cp:04X} {w}x{h}: {ink:?}");
            let first = ink.iter().position(|&n| n > 0).unwrap() as u32;
            let last = ink.iter().rposition(|&n| n > 0).unwrap() as u32;
            let ahead = if forward {
                at * 2 > first + last
            } else {
                at * 2 < first + last
            };
            assert!(ahead, "U+{cp:04X} {w}x{h}: head at {at} of {ink:?}");
        }
    }
}
