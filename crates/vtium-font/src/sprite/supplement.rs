//! The shapes of Symbols for Legacy Computing Supplement (U+1CC00-U+1CEBF)
//! that join the cells beside them, and the arrows with one eighth blocks of
//! Symbols for Legacy Computing (U+1FBB5-U+1FBB8): the separated quadrants
//! and sextants, the one sixteenth blocks, the fills and the cell-square
//! terminal graphics. Each shape is vtium's own geometry, read from the
//! character's name in Unicode 18.0 and from the subheads and annotations
//! of the code charts, whose glyphs are not prescriptive, so nothing is
//! traced from a chart.
//!
//! - A separated quadrant or sextant is the piece of the joined mosaic it
//!   names, from one line of the cell's 2x2 or 2x3 grid to the next, with
//!   a gap a light line wide cut from its right and bottom. So a field of
//!   them is one even lattice of gaps, inside each cell and across its
//!   edges. The joined quadrants of an odd cell overlap by a pixel, and
//!   the separated piece starts where the piece before it ends, so the gap
//!   between them stays a light line wide.
//! - A one sixteenth block is one block of the cell's 4x4 grid, its edges
//!   rounded as the one quarter blocks' are, so the sixteen tile the cell.
//! - The fills tile across cells. The horizontal, vertical and orthogonal
//!   fills are light lines, each centred on its share of the cell: two
//!   across a sparse fill and four across a dense one, and down the cell as
//!   many as leaves them about as far apart as across it. The diagonal
//!   crosshatch is both diagonal fills, U+1FB98 and U+1FB99, at once. The
//!   speckle fill is square dots a light line wide on a grid four across,
//!   and four down for each cell width of height: frame 1 lights every
//!   other dot of the even rows, frame 2 every other dot of the odd rows,
//!   so each frame is a lattice of diamonds and the two take turns.
//! - The cell-square terminal graphics take the cell as their square. The
//!   four corner diagonals are light lines across the corners and the four
//!   corner triangles fill the same corners, between the points a third of
//!   the way along the sides from each corner; four cells meeting at a
//!   corner close a diamond round it. The square aperture is the cell's
//!   outline a light line wide, and four blades that continue the sides of
//!   a diamond halfway in to the cell's edges. The inverse black diamond is
//!   the cell lit but for a diamond whose points touch the middle of each
//!   side. The small squares are half the cell's narrower side, square in
//!   pixels: black inside U+1FB7D's eighth blocks, centred in what they
//!   leave, and clear in the middle of a lit cell.
//! - Each arrow keeps its one eighth blocks as U+1FB80 and U+2595 draw
//!   them, so they meet the eighth blocks beside it. The arrow between them
//!   runs over the middle three quarters of the cell's length: a heavy
//!   shaft, a whole number of pixels across and centred as box drawing's
//!   heavy lines are, and a head at a right angle, clear of the blocks.

use super::legacy::{Points, hatch, paint, poly, pt, rect};
use super::{Pt, frac_max};
use crate::glyph::Glyph;

/// Draws `cp` into the empty `buf` with light lines `t` wide.
pub(super) fn draw(buf: &mut Glyph, cp: u32, t: u32) {
    let (w, h) = (buf.width(), buf.height());
    let n = |first: u32| cp.saturating_sub(first);
    match cp {
        0x1cc21..=0x1cc2f => separated(buf, n(0x1cc20), 2, t),
        0x1ce51..=0x1ce8f => separated(buf, n(0x1ce50), 3, t),
        // across then down the 4x4 grid
        0x1ce90..=0x1ce9f => {
            let (col, row) = (n(0x1ce90) % 4, n(0x1ce90) / 4);
            rect(
                buf,
                [col, col.saturating_add(1), 4],
                [row, row.saturating_add(1), 4],
                0xff,
            );
        }
        // sparse horizontal and vertical, orthogonal crosshatch
        0x1cc40 => lines(buf, 0, lines_down(w, h, 2), t),
        0x1cc41 => lines(buf, 2, 0, t),
        0x1cc42 => lines(buf, 2, lines_down(w, h, 2), t),
        0x1cc43 => paint(
            buf,
            &[hatch(w, h, t, false), hatch(w, h, t, true)],
            false,
            0xff,
        ),
        // dense vertical and horizontal
        0x1cc44 => lines(buf, 4, 0, t),
        0x1cc45 => lines(buf, 0, lines_down(w, h, 4), t),
        0x1cc46 => speckle(buf, false, t),
        0x1cc47 => speckle(buf, true, t),
        0x1cc8a => {
            let p = Points::new(buf, t);
            let cuts = corner_cuts(buf).map(|(a, b, _)| p.line(a, b, true, true));
            paint(buf, &cuts, false, 0xff);
        }
        0x1cc8b => {
            let corners = corner_cuts(buf).map(|(a, b, o)| poly(&[a, b, o]));
            paint(buf, &corners, false, 0xff);
        }
        0x1cc8c => aperture(buf, t),
        0x1cc8d => {
            let (wf, hf) = (f64::from(w), f64::from(h));
            let diamond = [
                pt(wf / 2.0, 0.0),
                pt(wf, hf / 2.0),
                pt(wf / 2.0, hf),
                pt(0.0, hf / 2.0),
            ];
            paint(buf, &[poly(&diamond)], true, 0xff);
        }
        // U+1FB7D, left and upper one eighth block, with a black small
        // square centred in what the eighths leave
        0x1cc8e => {
            rect(buf, [0, 1, 8], [0, 1, 1], 0xff);
            rect(buf, [0, 1, 1], [0, 1, 8], 0xff);
            let s = small_square(w, h);
            let (ex, ey) = (frac_max(w, 1, 8), frac_max(h, 1, 8));
            let x = ex.saturating_add(w.saturating_sub(ex).saturating_sub(s) / 2);
            let y = ey.saturating_add(h.saturating_sub(ey).saturating_sub(s) / 2);
            buf.fill(x, y, x.saturating_add(s), y.saturating_add(s), 0xff);
        }
        // the cell lit, and a small square clear in its middle
        0x1cc8f => {
            buf.fill(0, 0, w, h, 0xff);
            let s = small_square(w, h);
            let (x, y) = (w.saturating_sub(s) / 2, h.saturating_sub(s) / 2);
            buf.fill(x, y, x.saturating_add(s), y.saturating_add(s), 0);
        }
        0x1fbb5..=0x1fbb8 => arrow(buf, cp, t),
        _ => {}
    }
}

/// The separated mosaic whose pieces `mask` holds, on a grid two pieces
/// across and `rows` down, bit 2r + c for the piece in column c of row r.
/// Each piece runs from its line of the grid to the next, each line at its
/// fraction of the cell rounded as Fraction.max() rounds it, less `t` on
/// its right and bottom.
fn separated(buf: &mut Glyph, mask: u32, rows: u32, t: u32) {
    let (w, h) = (buf.width(), buf.height());
    for i in 0..rows.saturating_mul(2) {
        if mask >> i & 1 == 0 {
            continue;
        }
        let (c, r) = (i % 2, i / 2);
        buf.fill(
            frac_max(w, c, 2),
            frac_max(h, r, rows),
            frac_max(w, c.saturating_add(1), 2).saturating_sub(t),
            frac_max(h, r.saturating_add(1), rows).saturating_sub(t),
            0xff,
        );
    }
}

/// The first and last-but-one pixel of line `i` of `n` evenly spaced
/// across `size`, `t` wide: centred on the middle of its share of the
/// size, (2i + 1) size / 2n, with its near edge rounded down. Every cell
/// draws its lines at the same places, so they keep their spacing into
/// the next cell.
pub(super) fn stripe(size: u32, i: u32, n: u32, t: u32) -> (u32, u32) {
    let middle = i.saturating_mul(2).saturating_add(1).saturating_mul(size);
    let lo = middle
        .saturating_sub(n.saturating_mul(t))
        .checked_div(n.saturating_mul(2))
        .unwrap_or(0);
    (lo, lo.saturating_add(t))
}

/// How many lines down a `w` by `h` cell lie as far apart as `across`
/// lines across it: `across` h / w, rounded, and at least one.
pub(super) fn lines_down(w: u32, h: u32, across: u32) -> u32 {
    across
        .saturating_mul(h)
        .saturating_mul(2)
        .saturating_add(w)
        .checked_div(w.saturating_mul(2))
        .unwrap_or(0)
        .max(1)
}

/// `across` vertical light lines and `down` horizontal ones, each evenly
/// spaced over the cell.
fn lines(buf: &mut Glyph, across: u32, down: u32, t: u32) {
    let (w, h) = (buf.width(), buf.height());
    for i in 0..across {
        let (x0, x1) = stripe(w, i, across, t);
        buf.fill(x0, 0, x1, h, 0xff);
    }
    for i in 0..down {
        let (y0, y1) = stripe(h, i, down, t);
        buf.fill(0, y0, w, y1, 0xff);
    }
}

/// A frame of the speckle fill: square dots `t` wide on a grid of four
/// columns, and four rows for each cell width of height. The first frame
/// lights the even rows and the `second` the odd ones, each row every
/// other column, the columns lit swapping each time the frame's rows come
/// round, so each frame is a lattice of diamonds that tiles across cells.
fn speckle(buf: &mut Glyph, second: bool, t: u32) {
    let (w, h) = (buf.width(), buf.height());
    let rows = lines_down(w, h, 1).saturating_mul(4);
    for row in 0..rows {
        let lit_col = if second {
            (row % 2 == 1).then_some(row.saturating_add(1) / 2 % 2)
        } else {
            (row % 2 == 0).then_some(row / 2 % 2)
        };
        let Some(lit_col) = lit_col else {
            continue;
        };
        let (y0, y1) = stripe(h, row, rows, t);
        for col in (0..4u32).filter(|c| c % 2 == lit_col) {
            let (x0, x1) = stripe(w, col, 4, t);
            buf.fill(x0, y0, x1, y1, 0xff);
        }
    }
}

/// Each corner of the cell's square cut off a third of the way along its
/// sides: the point on the corner's vertical side, the point on its
/// horizontal side, and the corner, upper left, upper right, lower right
/// and lower left.
fn corner_cuts(buf: &Glyph) -> [(Pt, Pt, Pt); 4] {
    let (w, h) = (f64::from(buf.width()), f64::from(buf.height()));
    let (w3, h3) = (w / 3.0, h / 3.0);
    [
        (pt(0.0, h3), pt(w3, 0.0), pt(0.0, 0.0)),
        (pt(w, h3), pt(w - w3, 0.0), pt(w, 0.0)),
        (pt(w, h - h3), pt(w - w3, h), pt(w, h)),
        (pt(0.0, h - h3), pt(w3, h), pt(0.0, h)),
    ]
}

/// The side of a small square in a `w` by `h` cell: half the narrower
/// side, rounded.
pub(super) fn small_square(w: u32, h: u32) -> u32 {
    frac_max(w, 1, 2).min(frac_max(h, 1, 2))
}

/// U+1CC8C, square aperture: the cell's outline `t` wide, and four blades.
/// Each blade is a side of the diamond whose points lie halfway from the
/// cell's middle to the middle of each side, run on past one of its points
/// to the cell's edge, each turning the same way round, like the leaves of
/// a shutter.
fn aperture(buf: &mut Glyph, t: u32) {
    let (w, h) = (buf.width(), buf.height());
    buf.fill(0, 0, w, t, 0xff);
    buf.fill(0, h.saturating_sub(t), w, h, 0xff);
    buf.fill(0, 0, t, h, 0xff);
    buf.fill(w.saturating_sub(t), 0, w, h, 0xff);
    let (wf, hf) = (f64::from(w), f64::from(h));
    let (left, top) = (pt(wf / 4.0, hf / 2.0), pt(wf / 2.0, hf / 4.0));
    let (right, bottom) = (pt(wf * 3.0 / 4.0, hf / 2.0), pt(wf / 2.0, hf * 3.0 / 4.0));
    let p = Points::new(buf, t);
    let blades = [
        p.line(left, pt(wf * 3.0 / 4.0, 0.0), false, true),
        p.line(top, pt(wf, hf * 3.0 / 4.0), false, true),
        p.line(right, pt(wf / 4.0, hf), false, true),
        p.line(bottom, pt(0.0, hf / 4.0), false, true),
    ];
    paint(buf, &blades, false, 0xff);
}

/// U+1FBB5-U+1FBB8: the leftwards and rightwards arrows between upper and
/// lower one eighth blocks, and the downwards and upwards arrows beside a
/// right one eighth block. The arrow runs from an eighth of the cell's
/// length to seven eighths; its shaft is a heavy line, 2t, and its head a
/// right angle as long as it is half wide, three eighths of the length at
/// most and narrow enough to stay clear of the blocks.
fn arrow(buf: &mut Glyph, cp: u32, t: u32) {
    let (w, h) = (buf.width(), buf.height());
    let (wf, hf) = (f64::from(w), f64::from(h));
    let heavy = t.saturating_mul(2);
    let tf = f64::from(t);
    let parts = if cp <= 0x1fbb6 {
        rect(buf, [0, 1, 1], [0, 1, 8], 0xff);
        rect(buf, [0, 1, 1], [7, 8, 8], 0xff);
        let y0 = h.saturating_sub(heavy) / 2;
        let (y0, y1) = (f64::from(y0), f64::from(y0.saturating_add(heavy)));
        let cy = y0 + tf;
        let head = (wf * 3.0 / 8.0).min(hf / 4.0);
        let (tip, base, tail) = if cp == 0x1fbb5 {
            (wf / 8.0, wf / 8.0 + head, wf * 7.0 / 8.0)
        } else {
            (wf * 7.0 / 8.0, wf * 7.0 / 8.0 - head, wf / 8.0)
        };
        [
            poly(&[pt(tip, cy), pt(base, cy - head), pt(base, cy + head)]),
            poly(&[pt(base, y0), pt(tail, y0), pt(tail, y1), pt(base, y1)]),
        ]
    } else {
        rect(buf, [7, 8, 8], [0, 1, 1], 0xff);
        // the shaft centred on the part of the cell the block leaves
        let x0 = w.saturating_mul(7).saturating_sub(t.saturating_mul(16)) / 16;
        let (x0, x1) = (f64::from(x0), f64::from(x0.saturating_add(heavy)));
        let cx = x0 + tf;
        let head = (hf * 3.0 / 8.0).min(wf * 5.0 / 16.0);
        let (tip, base, tail) = if cp == 0x1fbb7 {
            (hf * 7.0 / 8.0, hf * 7.0 / 8.0 - head, hf / 8.0)
        } else {
            (hf / 8.0, hf / 8.0 + head, hf * 7.0 / 8.0)
        };
        [
            poly(&[pt(cx, tip), pt(cx - head, base), pt(cx + head, base)]),
            poly(&[pt(x0, base), pt(x1, base), pt(x1, tail), pt(x0, tail)]),
        ]
    };
    paint(buf, &parts, false, 0xff);
}
