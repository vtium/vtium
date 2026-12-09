//! The circle pieces of Symbols for Legacy Computing Supplement: the
//! twelfth and quarter circles, U+1CC30-U+1CC3F, the two half circles in a
//! cell, U+1CE00 and U+1CE01, and the left and right halves of a white
//! ellipse, U+1CE0B and U+1CE0C. Each is vtium's own geometry, read from
//! the character's name in Unicode 18.0 and from the code chart's subhead
//! "Circle segments", whose glyphs are not prescriptive, so nothing is
//! traced from a chart.
//!
//! Every outline is the ring between two ellipses round one centre: the
//! outer one fitted to the cells the shape spans, and the inner one a light
//! line inside it across and down. Each cell draws its part of that one
//! ring, so the parts meet at every cell edge on the same pixels. In a cell
//! that is not square, the circle is an ellipse, as its cells are.
//!
//! - The twelfth circles take the twelve cells round the edge of a block of
//!   4x4 cells, and their outline is fitted to the block. The quarter
//!   circles take its middle 2x2 cells, and theirs is fitted to those
//!   cells, round the same centre. So the sixteen pieces draw one ring
//!   round another, and the four quarters alone draw a circle across 2x2
//!   cells. The names place the pieces across then down the block: UPPER,
//!   UPPER MIDDLE, LOWER MIDDLE and LOWER name its rows, LEFT, CENTRE LEFT,
//!   CENTRE RIGHT and RIGHT its columns, and the quarters sit at the
//!   corner of the middle cells that their names give.
//! - The two half circles in a cell are U+1FBE3 and U+1FBE1 in one cell,
//!   or U+1FBE0 and U+1FBE2: halves of circles centred on its edges, as
//!   wide as the cell's shorter side, which the cells beside it complete,
//!   whether those hold the same character or U+1FBE0 to U+1FBE3.
//! - The half ellipses are the halves of one ellipse fitted to two cells
//!   side by side, centred on the edge between them.

use super::Pt;
use super::legacy::{Region, circle, paint, pt};
use crate::glyph::Glyph;

/// Draws `cp` into the empty `buf` with light lines `t` wide.
pub(super) fn draw(buf: &mut Glyph, cp: u32, t: u32) {
    let (w, h) = (f64::from(buf.width()), f64::from(buf.height()));
    match cp {
        0x1cc30..=0x1cc3f => {
            let n = cp.saturating_sub(0x1cc30);
            let (col, row) = (f64::from(n % 4), f64::from(n / 4));
            // the block's middle, from this cell's top left
            let o = pt(2.0 * w - col * w, 2.0 * h - row * h);
            // the quarters, in the middle 2x2 cells, draw the smaller ring
            let middle = (1.0..3.0).contains(&col) && (1.0..3.0).contains(&row);
            let (rx, ry) = if middle { (w, h) } else { (2.0 * w, 2.0 * h) };
            paint(buf, &[ring(o, (rx, ry), t)], false, 0xff);
        }
        // the right half of a circle on the left edge, and the left half
        // of one on the right edge, each painted on its own so the cell
        // draws what the two characters draw
        0x1ce00 => {
            circle(buf, 0x1fbe3, t);
            circle(buf, 0x1fbe1, t);
        }
        // the lower half of a circle on the top edge, and the upper half
        // of one on the bottom edge
        0x1ce01 => {
            circle(buf, 0x1fbe0, t);
            circle(buf, 0x1fbe2, t);
        }
        // the ellipse round the right edge for the left half, round the
        // left edge for the right half
        0x1ce0b | 0x1ce0c => {
            let x = if cp == 0x1ce0b { w } else { 0.0 };
            paint(buf, &[ring(pt(x, h / 2.0), (w, h / 2.0), t)], false, 0xff);
        }
        _ => {}
    }
}

/// The ring round `o` between the ellipse with `radii` across and down and
/// the one `t` inside it each way.
fn ring(o: Pt, (rx, ry): (f64, f64), t: u32) -> Region {
    let tf = f64::from(t);
    Region::Oval(o, (rx, ry), (rx - tf, ry - tf))
}
