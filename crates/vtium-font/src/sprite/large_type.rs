//! The large type pieces of Symbols for Legacy Computing Supplement,
//! U+1CE1A-U+1CE50: pieces that build a letter several cells tall, each
//! drawn from its Unicode 18.0 name as vtium's own geometry, so nothing is
//! traced from a chart.
//!
//! Every stroke that leaves a cell leaves it at one of a few places, the
//! same in every piece at a given cell size, so each piece meets the piece
//! beside, above or below it stroke for stroke:
//!
//! - A vertical stroke, a stem, runs down the middle quarter of the cell,
//!   from three eighths of its width to five eighths, and leaves through
//!   the top and bottom edges there.
//! - The cell's height is cut into five parts, numbered 1 to 5 from the
//!   top, as the names STEM-2345 and STEM-12 number them. A horizontal
//!   stroke, a bar, fills part 3 and leaves through the side edges there. A
//!   letter's top and bottom are the top of part 3 in its first row and the
//!   bottom of part 3 in its last, so a terminal stem stops there, and a
//!   letter three rows tall has its middle bar in part 3 of its middle row.
//! - A diagonal runs from where a stem leaves the top or bottom edge to
//!   where part 2 or part 4 meets a side edge, its outline the four corners
//!   of those two places. So a diagonal that leaves one cell through part 2
//!   of its side enters the next through part 2 of that cell's side, and
//!   one that leaves through the bottom enters the cell below as a stem
//!   would. A crotch or a joint starts its diagonal at the stem, where the
//!   letter's top or bottom crosses it.
//! - An arc is the quarter of the ring between two ellipses round a corner
//!   of the cell, the outer one through the stem's outer side and the bar's
//!   outer side, the inner one through their inner sides, so the arc meets
//!   a stem on one edge and a bar on the other. A raised arc meets part 2
//!   instead of the bar.
//! - The halves of a vertex are cut at the cell edge: the half with the two
//!   diagonals ends on the edge where the stem would leave, and the other
//!   half is the vertex's point, the stem's width on the edge narrowing to
//!   a point as far past it as the stem is wide, and two pixels at least.
//!
//! The tail of the lower right arc with tail is a diagonal a stem wide that
//! crosses the arc down from the top of part 2, half a stem to the left of
//! the stem, to the bottom of part 4, half a stem to its right, so it stays
//! inside the cell.

use super::legacy::{Region, paint, poly, pt, quad};
use super::{Pt, frac_max};
use crate::glyph::Glyph;

/// Where a cell's strokes lie: the stem's columns, and the edges of the
/// five parts down the cell, `e[0]` the top and `e[5]` the bottom.
struct Grid {
    w: u32,
    s0: u32,
    s1: u32,
    e: [u32; 6],
}

impl Grid {
    fn new(buf: &Glyph) -> Grid {
        let (w, h) = (buf.width(), buf.height());
        let s0 = frac_max(w, 3, 8).min(w.saturating_sub(1));
        let s1 = frac_max(w, 5, 8).max(s0.saturating_add(1));
        let e = [0, 1, 2, 3, 4, 5].map(|k| frac_max(h, k, 5));
        Grid { w, s0, s1, e }
    }

    fn edge(&self, k: usize) -> u32 {
        self.e.get(k).copied().unwrap_or(0)
    }

    /// The edge of part `k` as a coordinate.
    fn y(&self, k: usize) -> f64 {
        f64::from(self.edge(k))
    }

    /// The stem from the top of part `a + 1` to the bottom of part `b`.
    fn stem(&self, buf: &mut Glyph, a: usize, b: usize) {
        buf.fill(self.s0, self.edge(a), self.s1, self.edge(b), 0xff);
    }

    /// The bar across part 3 from column `x0` to `x1`.
    fn bar(&self, buf: &mut Glyph, x0: u32, x1: u32) {
        buf.fill(x0, self.edge(2), x1, self.edge(3), 0xff);
    }

    /// The stem's two sides where they cross the line `y`.
    fn across(&self, y: f64) -> [Pt; 2] {
        [pt(f64::from(self.s0), y), pt(f64::from(self.s1), y)]
    }

    /// The side edge at `x` from the top of part `k` to its bottom.
    fn side(&self, x: f64, k: usize) -> [Pt; 2] {
        [pt(x, self.y(k.saturating_sub(1))), pt(x, self.y(k))]
    }

    /// The diagonal between two places a stroke crosses.
    fn diagonal(&self, [a, b]: [Pt; 2], [c, d]: [Pt; 2]) -> Region {
        quad(a, b, c, d)
    }

    /// The arc round the corner `o` from the stem to the bar, or, `raised`,
    /// to part 2: the ring between the ellipse through the stem's and the
    /// bar's outer sides and the one through their inner sides.
    fn arc(&self, o: Pt, raised: bool) -> Region {
        let (s0, s1) = (f64::from(self.s0), f64::from(self.s1));
        let near_part = if raised { 1 } else { 2 };
        // across: the stem's side farther from the corner is the outer one
        let (out_x, in_x) = if o.x > 0.0 {
            (o.x - s0, o.x - s1)
        } else {
            (s1, s0)
        };
        // down: the bar's side farther from the corner is the outer one
        let (top, bottom) = (self.y(near_part), self.y(near_part.saturating_add(1)));
        let (out_y, in_y) = if o.y > 0.0 {
            (o.y - top, o.y - bottom)
        } else {
            (bottom, top)
        };
        Region::Oval(o, (out_x, out_y), (in_x, in_y))
    }
}

/// Draws the large type piece `cp` into the empty `buf`.
pub(super) fn draw(buf: &mut Glyph, cp: u32) {
    let g = Grid::new(buf);
    let (w, h) = (buf.width(), buf.height());
    let (wf, hf) = (f64::from(w), f64::from(h));
    let (s0, s1) = (f64::from(g.s0), f64::from(g.s1));
    let top = g.across(0.0);
    let bottom = g.across(hf);
    // the letter's bottom, where a stem that ends the letter stops
    let foot = g.across(g.y(3));
    let head = g.across(g.y(2));
    let (left, right) = (0.0, wf);
    let upper_left_arc = g.arc(pt(wf, hf), false);
    let upper_right_arc = g.arc(pt(0.0, hf), false);
    let lower_left_arc = g.arc(pt(wf, 0.0), false);
    let lower_right_arc = g.arc(pt(0.0, 0.0), false);
    let mut shapes: Vec<Region> = Vec::new();
    match cp {
        0x1ce1a => shapes.push(upper_left_arc),
        0x1ce1b => {
            g.stem(buf, 2, 5);
            g.bar(buf, g.s0, g.w);
        }
        0x1ce1c => g.stem(buf, 2, 5),
        0x1ce1d => {
            g.stem(buf, 2, 5);
            shapes.push(g.diagonal(head, g.side(right, 4)));
        }
        0x1ce1e => g.bar(buf, g.s0, g.w),
        0x1ce1f => g.bar(buf, 0, g.w),
        0x1ce20 => {
            g.bar(buf, 0, g.w);
            g.stem(buf, 2, 5);
        }
        0x1ce21 => {
            shapes.push(g.diagonal(g.side(left, 4), bottom));
            shapes.push(g.diagonal(g.side(right, 4), bottom));
        }
        0x1ce22 => shapes.push(g.diagonal(g.side(left, 4), bottom)),
        0x1ce23 => g.stem(buf, 4, 5),
        0x1ce24 => shapes.push(upper_right_arc),
        0x1ce25 => g.bar(buf, 0, g.s1),
        0x1ce26 => {
            g.stem(buf, 2, 5);
            shapes.push(g.diagonal(head, g.side(left, 4)));
        }
        0x1ce27 => {
            g.bar(buf, 0, g.s1);
            g.stem(buf, 2, 5);
        }
        0x1ce28 => {
            g.stem(buf, 0, 5);
            g.bar(buf, g.s0, g.w);
        }
        0x1ce29 => g.stem(buf, 0, 5),
        0x1ce2a => {
            shapes.push(g.diagonal(top, g.side(right, 2)));
            shapes.push(g.diagonal(g.side(right, 4), bottom));
        }
        0x1ce2b => shapes.push(g.diagonal(top, g.side(right, 2))),
        0x1ce2c => shapes.push(g.diagonal(g.side(right, 4), bottom)),
        0x1ce2d => g.stem(buf, 0, 1),
        0x1ce2e => {
            shapes.push(lower_left_arc);
            shapes.push(upper_left_arc);
        }
        // the bar from the stem on the left, and an arm from where it
        // reaches the middle up to part 2 of the right edge and one down to
        // part 4
        0x1ce2f => {
            g.bar(buf, 0, g.s1);
            let joint = [pt(s0, g.y(2)), pt(s0, g.y(3))];
            shapes.push(g.diagonal(joint, g.side(right, 2)));
            shapes.push(g.diagonal(joint, g.side(right, 4)));
        }
        0x1ce30 => shapes.push(poly(&vertex_point(&g, 0.0))),
        0x1ce31 => shapes.push(poly(&vertex_point(&g, hf))),
        0x1ce32 => {
            shapes.push(g.diagonal(g.side(left, 2), g.side(right, 4)));
            shapes.push(g.diagonal(g.side(left, 4), g.side(right, 2)));
        }
        0x1ce33 => {
            shapes.push(g.diagonal(g.side(left, 2), foot));
            shapes.push(g.diagonal(g.side(right, 2), foot));
            g.stem(buf, 3, 5);
        }
        0x1ce34 => {
            g.bar(buf, 0, g.w);
            shapes.push(g.diagonal(g.side(right, 2), g.side(left, 4)));
        }
        0x1ce35 => shapes.push(g.arc(pt(wf, hf), true)),
        0x1ce36 => {
            g.stem(buf, 0, 5);
            g.bar(buf, 0, g.s1);
        }
        0x1ce37 => {
            shapes.push(lower_right_arc);
            shapes.push(upper_right_arc);
        }
        0x1ce38 => {
            shapes.push(g.diagonal(top, g.side(left, 2)));
            shapes.push(g.diagonal(g.side(left, 4), bottom));
        }
        0x1ce39 => {
            g.stem(buf, 0, 5);
            shapes.push(g.diagonal(g.side(left, 2), foot));
        }
        0x1ce3a => {
            g.stem(buf, 0, 5);
            g.bar(buf, 0, g.w);
        }
        0x1ce3b => shapes.push(g.diagonal(top, g.side(left, 2))),
        0x1ce3c => g.stem(buf, 0, 3),
        0x1ce3d => {
            g.stem(buf, 0, 3);
            g.bar(buf, g.s0, g.w);
        }
        0x1ce3e => shapes.push(lower_left_arc),
        0x1ce3f => {
            g.stem(buf, 0, 3);
            shapes.push(g.diagonal(g.side(right, 2), foot));
        }
        0x1ce40 => {
            g.bar(buf, 0, g.w);
            g.stem(buf, 0, 3);
        }
        0x1ce41 => {
            shapes.push(g.diagonal(g.side(left, 2), foot));
            shapes.push(g.diagonal(g.side(right, 2), foot));
        }
        0x1ce42 => {
            shapes.push(g.diagonal(top, g.side(left, 2)));
            shapes.push(g.diagonal(top, g.side(right, 2)));
        }
        0x1ce43 => shapes.push(lower_right_arc),
        0x1ce44 => {
            g.stem(buf, 0, 3);
            g.bar(buf, 0, g.s1);
        }
        0x1ce45 => {
            shapes.push(lower_right_arc);
            let half = (s1 - s0) / 2.0;
            shapes.push(quad(
                pt(s0 - half, g.y(1)),
                pt(s1 - half, g.y(1)),
                pt(s1 + half, g.y(4)),
                pt(s0 + half, g.y(4)),
            ));
        }
        0x1ce46 => {
            g.stem(buf, 0, 3);
            shapes.push(g.diagonal(g.side(left, 2), foot));
        }
        // STEM-45 to STEM-12: the parts each name numbers, from the top
        0x1ce47..=0x1ce50 => {
            const PARTS: [(usize, usize); 10] = [
                (3, 5),
                (1, 5),
                (3, 4),
                (2, 4),
                (1, 4),
                (0, 4),
                (2, 3),
                (1, 3),
                (1, 2),
                (0, 2),
            ];
            let i = usize::try_from(cp.saturating_sub(0x1ce47)).unwrap_or(usize::MAX);
            if let Some(&(a, b)) = PARTS.get(i) {
                g.stem(buf, a, b);
            }
        }
        _ => {}
    }
    paint(buf, &shapes, false, 0xff);
}

/// The point of a vertex past the edge at `y`: the stem's width on the
/// edge, narrowing to a point as far from the edge as the stem is wide,
/// and two pixels at least, so the pixels along the edge stay lit.
fn vertex_point(g: &Grid, y: f64) -> [Pt; 3] {
    let (s0, s1) = (f64::from(g.s0), f64::from(g.s1));
    let depth = (s1 - s0).max(2.0);
    let tip = if y > 0.0 { y - depth } else { y + depth };
    [pt(s0, y), pt(s1, y), pt((s0 + s1) / 2.0, tip)]
}
