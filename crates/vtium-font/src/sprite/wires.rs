//! The lines and wires of Symbols for Legacy Computing Supplement
//! (U+1CC00-U+1CEBF) that join the cells beside them, and two of Symbols
//! for Legacy Computing's: the ruler segments, the schematic symbols, the
//! box drawings along the cell's edges, the double diagonals, the lines
//! with tick marks, the half triple dashes, the half heavy white squares,
//! the ladders, the voided Greek cross U+1FBBB and the right open squared
//! dot U+1FBBC. Each shape is vtium's own geometry, read from the
//! character's name in Unicode 18.0 and from the subheads and annotations
//! of the code charts, whose glyphs are not prescriptive, so nothing is
//! traced from a chart. The large type pieces are in `large_type`.
//!
//! Lines are the light line of the cell, `t` wide, and heavy ones twice
//! that. A line that leaves the cell where box drawing's do leaves it on
//! the rows or columns U+2500 and U+2502 draw, so it meets them at the
//! edge.
//!
//! - The ruler segments draw a ruler along the lower quarter of a row and
//!   down the right quarter of a column, each segment with a tick across
//!   it at the place where the other ruler runs, so the ticks are a cell
//!   apart and the lower right segment turns the corner with both rulers'
//!   lines running on past it as a tick.
//! - The schematic symbols take their leads from the edges where box
//!   drawing's lines meet them. The resistor segments are one turn of a
//!   zigzag that starts and ends on the wire's line, so a row of them is
//!   one zigzag and a wire meets either end. The three thirds of the
//!   inductor draw one coil across three cells, a lead in, three arches
//!   and a lead out, each third the part of it inside its cell. The diodes
//!   are a triangle and a bar on a wire through the cell. A transistor's
//!   base meets a heavy plate on the left edge, and its collector and
//!   emitter run from the plate to the top and bottom edges, where a
//!   vertical wire meets them, the emitter with an arrow, out from the
//!   plate for NPN and in for PNP. The receptacle is a wire from the right
//!   that opens into two jaws. The antenna is a mast from the bottom edge
//!   with two arms. The capacitors are two heavy plates with a lead from
//!   each edge. The gates are drawn as wide as the cell allows and point
//!   right: the body's back touches the left edge, where an input wire on
//!   the wire's line, or the inverted inputs' bubbles three tenths of the
//!   body's height above and below it, meet it, and its output leaves
//!   through the right edge on the wire's line. The inverted inputs bring
//!   two wires in from the top and bottom edges to bubbles on the right
//!   edge; the inverted output is a bubble on the left edge with a lead to
//!   the right.
//! - The box drawings along the cell's edges are light lines a line wide
//!   inside the edge they name, with U+2500's horizontal or U+2502's
//!   vertical through the middle; each corner closes where its lines meet.
//! - A double diagonal is two light lines, a light line apart, on either
//!   side of the line from corner to corner, so the diagonals of cells
//!   along it are two unbroken lines. The two that turn at the middle
//!   centre take each half from the corner to corner diagonal of that half,
//!   so they meet the straight ones at the corners.
//! - A line with tick marks is U+2500's or U+2502's line with ticks a
//!   light line wide, each centred on its share of the line, so the ticks
//!   keep their spacing from cell to cell: four across, or three, or one.
//!   The left and right halves, and the upper and lower halves, draw three
//!   ticks two thirds of a cell apart across their two cells. The right
//!   half, U+1CE11, and the upper half, U+1CE14, each hold two, a sixth of
//!   a cell in from each of their ends. The left half, U+1CE10, and the
//!   lower half, U+1CE13, each hold one, in their middle.
//! - The half triple dashes draw U+2504's three dashes across two cells,
//!   each half the part inside its cell.
//! - The half heavy white squares are one square three quarters of a cell
//!   wide, centred on the edge between two rows, its outline a heavy line,
//!   each half the part inside its cell.
//! - A ladder's rails run the cell's length half a cell's width apart, and
//!   its rungs are spaced as far apart as the rails, centred on their
//!   shares of the cell, so ladders stack into a longer one.
//! - The voided Greek cross is the outline of a cross whose arms run to the
//!   edges as U+2550 and U+2551's double lines, the outline U+256C draws.
//! - The right open squared dot is a square of one eighth blocks open on
//!   its right, so its top and bottom meet the one eighth blocks of the
//!   cell beside it, and a dot in what the blocks leave.

use super::legacy::{Region, paint, poly, pt, rect};
use super::supplement::{lines_down, small_square, stripe};
use super::{D, Pt, centre, draw_lines, frac_max, lines, stroke};
use crate::glyph::Glyph;

/// Where box drawing's light lines lie in a cell: rows `hy` to `hy + t`
/// across it and columns `vx` to `vx + t` down it, their centres `my` and
/// `mx`, as U+2500 and U+2502 draw them.
struct Wire {
    w: u32,
    h: u32,
    t: u32,
    hy: u32,
    vx: u32,
    wf: f64,
    hf: f64,
    tf: f64,
    mx: f64,
    my: f64,
}

impl Wire {
    fn new(buf: &Glyph, t: u32) -> Wire {
        let (w, h) = (buf.width(), buf.height());
        Wire {
            w,
            h,
            t,
            hy: h.saturating_sub(t) / 2,
            vx: w.saturating_sub(t) / 2,
            wf: f64::from(w),
            hf: f64::from(h),
            tf: f64::from(t),
            mx: centre(w, t),
            my: centre(h, t),
        }
    }

    /// U+2500's line from column `x0` to `x1`.
    fn across(&self, buf: &mut Glyph, x0: u32, x1: u32) {
        buf.fill(x0, self.hy, x1, self.hy.saturating_add(self.t), 0xff);
    }

    /// U+2502's line from row `y0` to `y1`.
    fn down(&self, buf: &mut Glyph, y0: u32, y1: u32) {
        buf.fill(self.vx, y0, self.vx.saturating_add(self.t), y1, 0xff);
    }

    /// A light line `t` wide along the row whose centre is `y`, from
    /// column `x0` to `x1`.
    fn row_at(&self, buf: &mut Glyph, y: f64, x0: u32, x1: u32) {
        let y0 = whole(y - self.tf / 2.0, self.h);
        buf.fill(x0, y0, x1, y0.saturating_add(self.t), 0xff);
    }

    /// `v` moved to the nearest place where a light line centred on it
    /// covers whole pixels.
    fn snap(&self, v: f64) -> f64 {
        (v - self.tf / 2.0 + 0.5).floor() + self.tf / 2.0
    }

    /// The light line from `a` to `b`, with round ends.
    fn seg(&self, a: Pt, b: Pt) -> Region {
        Region::Line(a, b, self.tf / 2.0)
    }

    /// The light line through `a` and `b` that runs on past `b`, so the
    /// cell's edge cuts it.
    fn out(&self, a: Pt, b: Pt) -> Region {
        let k = (self.wf + self.hf) / (b.x - a.x).abs().max((b.y - a.y).abs()).max(1.0);
        let far = pt(b.x + (b.x - a.x) * k, b.y + (b.y - a.y) * k);
        Region::Line(a, far, self.tf / 2.0)
    }
}

/// `v` rounded to the nearest whole pixel, held to `0..=max`.
fn whole(v: f64, max: u32) -> u32 {
    super::clamp_floor(v + 0.5, max)
}

/// Draws `cp` into the empty `buf` with light lines `t` wide.
pub(super) fn draw(buf: &mut Glyph, cp: u32, t: u32) {
    let k = Wire::new(buf, t);
    match cp {
        0x1cc05..=0x1cc07 => ruler(buf, &k, cp),
        0x1cc08 => antenna(buf, &k),
        0x1cc09 | 0x1cc0a => resistor(buf, &k, cp == 0x1cc0a),
        0x1cc0b..=0x1cc0d => inductor(buf, &k, cp.saturating_sub(0x1cc0b)),
        0x1cc0e | 0x1cc0f => diode(buf, &k, cp == 0x1cc0f),
        0x1cc10 | 0x1cc11 => transistor(buf, &k, cp == 0x1cc11),
        0x1cc12 => receptacle(buf, &k),
        0x1cc13 | 0x1cc14 => capacitor(buf, &k, cp == 0x1cc14),
        0x1cc15..=0x1cc1a => gate(buf, &k, cp),
        0x1cc1b..=0x1cc1e | 0x1ce16..=0x1ce19 => edge_box(buf, &k, cp),
        0x1cc1f | 0x1cc20 | 0x1ce09 | 0x1ce0a => double_diagonal(buf, &k, cp),
        0x1cc84 | 0x1cc85 => ladder(buf, &k, cp == 0x1cc85),
        0x1cc90 | 0x1cc91 | 0x1ce0f..=0x1ce15 => ticks(buf, &k, cp),
        0x1ce03 | 0x1ce04 => half_square(buf, &k, cp == 0x1ce04),
        0x1ce0d | 0x1ce0e => half_dash(buf, &k, cp == 0x1ce0e),
        0x1fbbb => draw_lines(buf, lines(D, D, D, D), t),
        0x1fbbc => squared_dot(buf),
        _ => {}
    }
}

/// U+1CC05-U+1CC07: the lower horizontal, right vertical and lower right
/// ruler segments. The horizontal ruler is a light line centred three
/// quarters of the way down, the vertical one three quarters of the way
/// across; each segment's tick crosses its line where the other ruler
/// runs, as long as an eighth of the height or a quarter of the width,
/// whichever is less, on each side.
fn ruler(buf: &mut Glyph, k: &Wire, cp: u32) {
    let (w, h, t) = (k.w, k.h, k.t);
    let y = h.saturating_mul(3).saturating_sub(t.saturating_mul(2)) / 4;
    let x = w.saturating_mul(3).saturating_sub(t.saturating_mul(2)) / 4;
    let tick = frac_max(h, 1, 8).min(frac_max(w, 1, 4)).max(t);
    let (y1, x1) = (y.saturating_add(t), x.saturating_add(t));
    match cp {
        0x1cc05 => {
            buf.fill(0, y, w, y1, 0xff);
            buf.fill(x, y.saturating_sub(tick), x1, y1.saturating_add(tick), 0xff);
        }
        0x1cc06 => {
            buf.fill(x, 0, x1, h, 0xff);
            buf.fill(x.saturating_sub(tick), y, x1.saturating_add(tick), y1, 0xff);
        }
        _ => {
            buf.fill(0, y, x1.saturating_add(tick), y1, 0xff);
            buf.fill(x, 0, x1, y1.saturating_add(tick), 0xff);
        }
    }
}

/// U+1CC08: a mast from the bottom edge up to an eighth of the height
/// from the top, and two arms from its middle up to the eighth's line,
/// each reaching to half a light line from its side.
fn antenna(buf: &mut Glyph, k: &Wire) {
    let top = frac_max(k.h, 1, 8);
    k.down(buf, top, k.h);
    let tip = f64::from(top);
    let reach = k.mx.min(k.wf - k.mx) - k.tf / 2.0;
    let joint = pt(k.mx, k.hf / 2.0);
    let arms = [
        k.seg(joint, pt(k.mx - reach, tip)),
        k.seg(joint, pt(k.mx + reach, tip)),
    ];
    paint(buf, &arms, false, 0xff);
}

/// U+1CC09 and U+1CC0A: one turn of a zigzag along the wire's line, a
/// quarter of the cell's length out to one side and back across to the
/// other, as far out as a quarter of the width, then back to the line at
/// the far edge. Its ends run on through the edges along the zigzag, so a
/// row of segments is one zigzag.
fn resistor(buf: &mut Glyph, k: &Wire, vertical: bool) {
    let parts = if vertical {
        let a = (k.wf / 4.0).min(k.mx - k.tf / 2.0).max(0.0);
        let p = [
            pt(k.mx, 0.0),
            pt(k.mx + a, k.hf / 4.0),
            pt(k.mx - a, k.hf * 3.0 / 4.0),
            pt(k.mx, k.hf),
        ];
        zigzag(k, p)
    } else {
        let a = (k.wf / 4.0).min(k.my - k.tf / 2.0).max(0.0);
        let p = [
            pt(0.0, k.my),
            pt(k.wf / 4.0, k.my - a),
            pt(k.wf * 3.0 / 4.0, k.my + a),
            pt(k.wf, k.my),
        ];
        zigzag(k, p)
    };
    paint(buf, &parts, false, 0xff);
}

fn zigzag(k: &Wire, [a, b, c, d]: [Pt; 4]) -> [Region; 3] {
    [k.out(b, a), k.seg(b, c), k.out(c, d)]
}

/// How many straight pieces each half ellipse is drawn with.
const ARC_STEPS: u32 = 16;

/// The half of the ellipse round `o` with radii `rx` across and `ry` down
/// on the side `up` (above its centre) or below, from its left end to its
/// right one, as points along it. The points come from the rational
/// parametrisation ((1 - u^2), 2u) / (1 + u^2), which needs only the
/// arithmetic every host rounds alike.
fn half_ellipse(o: Pt, rx: f64, ry: f64, up: bool) -> impl Iterator<Item = Pt> {
    let side = if up { -1.0 } else { 1.0 };
    (0..=ARC_STEPS).map(move |i| {
        let u = 1.0 - 2.0 * f64::from(i) / f64::from(ARC_STEPS);
        let d = 1.0 + u * u;
        pt(o.x - rx * 2.0 * u / d, o.y + side * ry * (1.0 - u * u) / d)
    })
}

/// The right half of the ellipse round `o`, from its top to its bottom.
fn right_half_ellipse(o: Pt, rx: f64, ry: f64) -> impl Iterator<Item = Pt> {
    (0..=ARC_STEPS).map(move |i| {
        let u = 1.0 - 2.0 * f64::from(i) / f64::from(ARC_STEPS);
        let d = 1.0 + u * u;
        pt(o.x + rx * (1.0 - u * u) / d, o.y - ry * 2.0 * u / d)
    })
}

/// U+1CC0B-U+1CC0D: the third `third` of a coil three cells long, the
/// three drawing one coil whose leads, each a quarter of a cell long,
/// leave the outer edges on the wire's line, with three arches between
/// them, each half an ellipse as high as it is wide, or as the cell allows.
fn inductor(buf: &mut Glyph, k: &Wire, third: u32) {
    let off = k.wf * f64::from(third);
    let (x0, x1) = (k.wf / 4.0, k.wf * 3.0 - k.wf / 4.0);
    let rx = (x1 - x0) / 6.0;
    let ry = rx.min(k.my - k.tf);
    let mut p = vec![pt(-k.tf - off, k.my)];
    for i in 0..3u32 {
        let cx = x0 + rx * f64::from(i.saturating_mul(2).saturating_add(1));
        p.extend(half_ellipse(pt(cx - off, k.my), rx, ry, true));
    }
    p.push(pt(k.wf * 3.0 + k.tf - off, k.my));
    stroke(buf, &p, k.tf);
}

/// U+1CC0E and U+1CC0F: a wire through the cell with a triangle from a
/// quarter of the width to three quarters, pointing left or `right`, and a
/// bar across its point. The triangle is as high as three fifths of the
/// width, or two thirds of the height.
fn diode(buf: &mut Glyph, k: &Wire, right: bool) {
    let (base, tip) = if right {
        (k.snap(k.wf / 4.0), k.snap(k.wf * 3.0 / 4.0))
    } else {
        (k.snap(k.wf * 3.0 / 4.0), k.snap(k.wf / 4.0))
    };
    let s = (k.wf * 0.3).min(k.hf / 3.0);
    let (near, far) = (base.min(tip), base.max(tip));
    let half = k.tf / 2.0;
    k.across(buf, 0, whole(near + half, k.w));
    k.across(buf, whole(far - half, k.w), k.w);
    let my = k.my;
    let shape = [
        k.seg(pt(base, my - s), pt(base, my + s)),
        k.seg(pt(base, my - s), pt(tip, my)),
        k.seg(pt(base, my + s), pt(tip, my)),
        k.seg(pt(tip, my - s), pt(tip, my + s)),
    ];
    paint(buf, &shape, false, 0xff);
}

/// U+1CC10 and U+1CC11: a heavy plate on the left edge, half the height
/// tall, where a base wire from the left meets it, and the collector and
/// emitter from the plate, a sixteenth of the height above and below the
/// middle, to the top and bottom edges on U+2502's line, where a vertical
/// wire meets them. The emitter's arrow points out from the plate for NPN
/// and in for `pnp`.
fn transistor(buf: &mut Glyph, k: &Wire, pnp: bool) {
    let heavy = k.t.saturating_mul(2);
    buf.fill(0, frac_max(k.h, 1, 4), heavy, frac_max(k.h, 3, 4), 0xff);
    let px = f64::from(heavy);
    let rise = k.hf / 16.0;
    let (c0, e0) = (pt(px, k.my - rise), pt(px, k.my + rise));
    let (c1, e1) = (pt(k.mx, 0.0), pt(k.mx, k.hf));
    let (dx, dy) = (e1.x - e0.x, e1.y - e0.y);
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let (ux, uy) = (dx / len, dy / len);
    let head = (k.wf * 0.35).max(k.tf * 3.0);
    // NPN's tip four fifths of the way out, pointing along the emitter;
    // PNP's two fifths out, pointing back at the plate
    let (tip, back) = if pnp {
        let tip = pt(e0.x + ux * len * 0.4, e0.y + uy * len * 0.4);
        (tip, pt(tip.x + ux * head, tip.y + uy * head))
    } else {
        let tip = pt(e0.x + ux * len * 0.8, e0.y + uy * len * 0.8);
        (tip, pt(tip.x - ux * head, tip.y - uy * head))
    };
    let (nx, ny) = (-uy * head * 0.35, ux * head * 0.35);
    let shape = [
        k.out(c0, c1),
        k.out(e0, e1),
        poly(&[
            tip,
            pt(back.x + nx, back.y + ny),
            pt(back.x - nx, back.y - ny),
        ]),
    ];
    paint(buf, &shape, false, 0xff);
}

/// U+1CC12: a wire from the right edge to the middle, where it opens into
/// two jaws that reach back to an eighth of the width from the left edge,
/// each at a right angle to the other.
fn receptacle(buf: &mut Glyph, k: &Wire) {
    k.across(buf, k.vx, k.w);
    let end = k.wf / 8.0;
    let open = k.mx - end;
    let joint = pt(k.mx, k.my);
    let jaws = [
        k.seg(joint, pt(end, k.my - open)),
        k.seg(joint, pt(end, k.my + open)),
    ];
    paint(buf, &jaws, false, 0xff);
}

/// U+1CC13 and U+1CC14: two heavy plates a sixth of the cell's width
/// apart, or a light line where that is wider, centred on the middle,
/// with a lead from each edge on the wire's line; the plates are half the
/// height tall across the wire, or four fifths of the width wide across
/// the `vertical` one.
fn capacitor(buf: &mut Glyph, k: &Wire, vertical: bool) {
    let heavy = k.t.saturating_mul(2);
    if vertical {
        let gap = frac_max(k.w, 1, 6).max(k.t);
        let span = heavy.saturating_mul(2).saturating_add(gap);
        let y = k.h.saturating_sub(span) / 2;
        let (x0, x1) = (frac_max(k.w, 1, 10), frac_max(k.w, 9, 10));
        buf.fill(x0, y, x1, y.saturating_add(heavy), 0xff);
        let y2 = y.saturating_add(span);
        buf.fill(x0, y2.saturating_sub(heavy), x1, y2, 0xff);
        k.down(buf, 0, y);
        k.down(buf, y2, k.h);
    } else {
        let gap = frac_max(k.w, 1, 6).max(k.t);
        let span = heavy.saturating_mul(2).saturating_add(gap);
        let x = k.w.saturating_sub(span) / 2;
        let (y0, y1) = (frac_max(k.h, 1, 4), frac_max(k.h, 3, 4));
        buf.fill(x, y0, x.saturating_add(heavy), y1, 0xff);
        let x2 = x.saturating_add(span);
        buf.fill(x2.saturating_sub(heavy), y0, x2, y1, 0xff);
        k.across(buf, 0, x);
        k.across(buf, x2, k.w);
    }
}

/// The gates' sizes in a cell: the body's half height `s`, the inputs
/// `d`, three tenths of the body's height, above and below the middle, its
/// tip three quarters of the way across, and a bubble's radius, a sixth of
/// the width or a light line and a half.
struct Gate {
    s: f64,
    d: f64,
    tip: f64,
    bubble: f64,
}

impl Gate {
    fn new(k: &Wire) -> Gate {
        let s = (k.wf * 3.0 / 8.0).min(k.hf * 3.0 / 8.0);
        Gate {
            s,
            d: s * 0.6,
            tip: k.wf * 3.0 / 4.0,
            bubble: (k.wf / 6.0).max(k.tf * 1.5),
        }
    }

    /// A bubble, a ring a light line wide, round `o`.
    fn bubble(&self, k: &Wire, o: Pt) -> Region {
        Region::Ring(o, (self.bubble - k.tf).max(0.0), self.bubble)
    }
}

/// U+1CC15-U+1CC1A: the logic gate or and the logic gate and, the
/// inverted inputs and output that go before and after them, and the
/// buffers.
fn gate(buf: &mut Glyph, k: &Wire, cp: u32) {
    let g = Gate::new(k);
    let (my, half) = (k.my, k.tf / 2.0);
    // the output lead from under the outline's point
    let tip = whole(g.tip - half, k.w);
    match cp {
        // or: a back bowed in a third of the body's half height, its two
        // sides curving out to the point
        0x1cc15 => {
            let bow = g.s / 3.0;
            let mut p: Vec<Pt> = right_half_ellipse(pt(half, my), bow, g.s).collect();
            p.extend(curve(
                pt(half, my + g.s),
                pt(g.tip * 0.55, my + g.s),
                pt(g.tip, my),
            ));
            p.extend(curve(
                pt(g.tip, my),
                pt(g.tip * 0.55, my - g.s),
                pt(half, my - g.s),
            ));
            stroke(buf, &p, k.tf);
            // the leads from the edge to the bowed back, where an input
            // meets it
            let back = |dy: f64| k.tf + bow * (1.0 - (dy / g.s) * (dy / g.s)).max(0.0).sqrt();
            k.across(buf, 0, whole(back(0.0), k.w));
            for dy in [-g.d, g.d] {
                k.row_at(buf, my + dy, 0, whole(back(dy), k.w));
            }
            k.across(buf, tip, k.w);
        }
        // and: a straight back on the left edge, and a half ellipse to
        // the point
        0x1cc16 => {
            let flat = (g.tip - g.s).max(half);
            let mut p = vec![pt(half, my - g.s), pt(flat, my - g.s)];
            p.extend(right_half_ellipse(pt(flat, my), g.tip - flat, g.s));
            p.extend([pt(half, my + g.s), pt(half, my - g.s)]);
            stroke(buf, &p, k.tf);
            k.across(buf, tip, k.w);
        }
        0x1cc17 => {
            let end = whole(k.wf - g.bubble * 2.0 + half, k.w);
            let (upper, lower) = (my - g.d, my + g.d);
            let row = |y: f64| whole(y - half, k.h);
            k.down(buf, 0, row(upper).saturating_add(k.t));
            k.down(buf, row(lower), k.h);
            k.row_at(buf, upper, k.vx, end);
            k.row_at(buf, lower, k.vx, end);
            let bubbles = [
                g.bubble(k, pt(k.wf - g.bubble, upper)),
                g.bubble(k, pt(k.wf - g.bubble, lower)),
            ];
            paint(buf, &bubbles, false, 0xff);
        }
        0x1cc18 => {
            paint(buf, &[g.bubble(k, pt(g.bubble, my))], false, 0xff);
            k.across(buf, whole(g.bubble * 2.0 - half, k.w), k.w);
        }
        // the buffers: a triangle pointing right, its back a quarter of
        // the width in, or a bubble's width more with the inverted input
        _ => {
            let back = if cp == 0x1cc1a {
                let o = pt(k.wf / 4.0, my);
                paint(buf, &[g.bubble(k, o)], false, 0xff);
                k.across(buf, 0, whole(o.x - g.bubble + half, k.w));
                k.snap(o.x + g.bubble)
            } else {
                let back = k.snap(k.wf / 4.0);
                k.across(buf, 0, whole(back + half, k.w));
                back
            };
            let p = [
                pt(back, my - g.s),
                pt(g.tip, my),
                pt(back, my + g.s),
                pt(back, my - g.s),
            ];
            stroke(buf, &p, k.tf);
            k.across(buf, tip, k.w);
        }
    }
}

/// The quadratic Bézier curve from `a` to `c` pulled towards `b`, as
/// points along it.
fn curve(a: Pt, b: Pt, c: Pt) -> impl Iterator<Item = Pt> {
    (0..=ARC_STEPS).map(move |i| {
        let u = f64::from(i) / f64::from(ARC_STEPS);
        let v = 1.0 - u;
        let (k0, k1, k2) = (v * v, 2.0 * v * u, u * u);
        pt(
            k0 * a.x + k1 * b.x + k2 * c.x,
            k0 * a.y + k1 * b.y + k2 * c.y,
        )
    })
}

/// U+1CC1B-U+1CC1E and U+1CE16-U+1CE19: U+2500's or U+2502's line with a
/// light line along part of an edge. Each name says which: the upper or
/// lower half of the right or left edge, or the left or right half of the
/// top or bottom edge, or the whole top or bottom edge.
fn edge_box(buf: &mut Glyph, k: &Wire, cp: u32) {
    let (w, h, t) = (k.w, k.h, k.t);
    let (hy1, vx1) = (k.hy.saturating_add(t), k.vx.saturating_add(t));
    let (right, bottom) = (w.saturating_sub(t), h.saturating_sub(t));
    match cp {
        0x1cc1b => {
            k.across(buf, 0, w);
            buf.fill(right, 0, w, hy1, 0xff);
        }
        0x1cc1c => {
            k.across(buf, 0, w);
            buf.fill(right, k.hy, w, h, 0xff);
        }
        0x1cc1d => {
            buf.fill(0, 0, w, t, 0xff);
            buf.fill(0, 0, t, hy1, 0xff);
        }
        0x1cc1e => {
            buf.fill(0, bottom, w, h, 0xff);
            buf.fill(0, k.hy, t, h, 0xff);
        }
        0x1ce16 => {
            k.down(buf, 0, h);
            buf.fill(k.vx, 0, w, t, 0xff);
        }
        0x1ce17 => {
            k.down(buf, 0, h);
            buf.fill(k.vx, bottom, w, h, 0xff);
        }
        0x1ce18 => {
            k.down(buf, 0, h);
            buf.fill(0, 0, vx1, t, 0xff);
        }
        _ => {
            k.down(buf, 0, h);
            buf.fill(0, bottom, vx1, h, 0xff);
        }
    }
}

/// U+1CC1F, U+1CC20, U+1CE09 and U+1CE0A: two light lines a light line
/// apart, on either side of the diagonal from corner to corner, upper
/// right to lower left (rising) or upper left to lower right; the two
/// that turn at the middle centre take each half of the cell from the
/// diagonal through that half's lower or upper corner.
fn double_diagonal(buf: &mut Glyph, k: &Wire, cp: u32) {
    let (wf, hf, tf) = (k.wf, k.hf, k.tf);
    // measured down the cell, the lines' centres lie t sqrt(w^2 + h^2) / w
    // above and below the diagonal, so they are 2t apart across it, and
    // each is half that thick
    let slant = (wf * wf + hf * hf).sqrt() / wf;
    let (apart, half) = (tf * slant, tf * slant / 2.0);
    let band = |rising: bool, off: f64, x0: f64, x1: f64| {
        let y = |x: f64| {
            off + if rising {
                hf - hf * x / wf
            } else {
                hf * x / wf
            }
        };
        poly(&[
            pt(x0, y(x0) - half),
            pt(x1, y(x1) - half),
            pt(x1, y(x1) + half),
            pt(x0, y(x0) + half),
        ])
    };
    let (lo, mid, hi) = (-wf, wf / 2.0, wf * 2.0);
    let halves: &[(bool, f64, f64)] = match cp {
        0x1cc1f => &[(true, lo, hi)],
        0x1cc20 => &[(false, lo, hi)],
        // lower left up to the middle centre and down to the lower right
        0x1ce09 => &[(true, lo, mid), (false, mid, hi)],
        _ => &[(false, lo, mid), (true, mid, hi)],
    };
    let shapes: Vec<Region> = halves
        .iter()
        .flat_map(|&(rising, x0, x1)| [-apart, apart].map(|off| band(rising, off, x0, x1)))
        .collect();
    paint(buf, &shapes, false, 0xff);
}

/// U+1CC84 and U+1CC85: a ladder's two rails half the cell's width
/// apart, each centred a quarter of the width from its side, or the
/// `horizontal` one's that far above and below the middle, with rungs as
/// far apart as the rails, each centred on its share of the cell.
fn ladder(buf: &mut Glyph, k: &Wire, horizontal: bool) {
    let (w, h, t) = (k.w, k.h, k.t);
    if horizontal {
        let gap = frac_max(w, 1, 4);
        let (y0, y1) = (k.hy.saturating_sub(gap), k.hy.saturating_add(gap));
        buf.fill(0, y0, w, y0.saturating_add(t), 0xff);
        buf.fill(0, y1, w, y1.saturating_add(t), 0xff);
        for i in 0..2 {
            let (x0, x1) = stripe(w, i, 2, t);
            buf.fill(x0, y0, x1, y1.saturating_add(t), 0xff);
        }
    } else {
        let ((a0, a1), (b0, b1)) = (stripe(w, 0, 2, t), stripe(w, 1, 2, t));
        buf.fill(a0, 0, a1, h, 0xff);
        buf.fill(b0, 0, b1, h, 0xff);
        let n = lines_down(w, h, 2);
        for i in 0..n {
            let (y0, y1) = stripe(h, i, n, t);
            buf.fill(a0, y0, b1, y1, 0xff);
        }
    }
}

/// U+1CC90, U+1CC91 and U+1CE0F-U+1CE15: U+2500's or U+2502's line with
/// ticks a light line wide, each centred on its share of the line and as
/// long as a sixth of the height or a third of the width, whichever is
/// less: crossing the line for the four tick marks, and below a horizontal
/// line or left of a vertical one for the others.
fn ticks(buf: &mut Glyph, k: &Wire, cp: u32) {
    let (w, h, t) = (k.w, k.h, k.t);
    let len = frac_max(h, 1, 6).min(frac_max(w, 1, 3)).max(t);
    // (vertical, crossing, the ticks as (place, of so many shares))
    let (vertical, crossing, at): (bool, bool, &[(u32, u32)]) = match cp {
        0x1cc90 => (true, true, &[(0, 4), (1, 4), (2, 4), (3, 4)]),
        0x1cc91 => (false, true, &[(0, 4), (1, 4), (2, 4), (3, 4)]),
        0x1ce0f | 0x1ce10 => (false, false, &[(0, 1)]),
        0x1ce11 => (false, false, &[(0, 3), (2, 3)]),
        0x1ce12 => (false, false, &[(0, 3), (1, 3), (2, 3)]),
        0x1ce13 => (true, false, &[(0, 1)]),
        0x1ce14 => (true, false, &[(0, 3), (2, 3)]),
        _ => (true, false, &[(0, 3), (1, 3), (2, 3)]),
    };
    if vertical {
        k.down(buf, 0, h);
        let x1 = if crossing {
            k.vx.saturating_add(t).saturating_add(len)
        } else {
            k.vx
        };
        for &(i, n) in at {
            let (y0, y1) = stripe(h, i, n, t);
            buf.fill(k.vx.saturating_sub(len), y0, x1, y1, 0xff);
        }
    } else {
        k.across(buf, 0, w);
        let y0 = if crossing {
            k.hy.saturating_sub(len)
        } else {
            k.hy
        };
        for &(i, n) in at {
            let (x0, x1) = stripe(w, i, n, t);
            buf.fill(x0, y0, x1, k.hy.saturating_add(t).saturating_add(len), 0xff);
        }
    }
}

/// U+1CE03 and U+1CE04: the upper or `lower` half of a square three
/// quarters of the width wide, centred across the cell and on the edge
/// between two rows, its outline a heavy line.
fn half_square(buf: &mut Glyph, k: &Wire, lower: bool) {
    let (w, h) = (k.w, k.h);
    let heavy = k.t.saturating_mul(2);
    let side = frac_max(w, 3, 4);
    let x0 = w.saturating_sub(side) / 2;
    let x1 = x0.saturating_add(side);
    // the upper half holds the square's top half, rounded down
    let above = side / 2;
    if lower {
        let below = side.saturating_sub(above);
        buf.fill(x0, 0, x0.saturating_add(heavy), below, 0xff);
        buf.fill(x1.saturating_sub(heavy), 0, x1, below, 0xff);
        buf.fill(x0, below.saturating_sub(heavy), x1, below, 0xff);
    } else {
        let y0 = h.saturating_sub(above);
        buf.fill(x0, y0, x0.saturating_add(heavy), h, 0xff);
        buf.fill(x1.saturating_sub(heavy), y0, x1, h, 0xff);
        buf.fill(x0, y0, x1, y0.saturating_add(heavy), 0xff);
    }
}

/// U+1CE0D and U+1CE0E: the left or `right` half of U+2504's three light
/// dashes drawn across two cells, with gaps of four pixels or a light
/// line, whichever is more, and half a gap at each end, the pixels left
/// over widening the first dashes, as U+2504 shares them out.
fn half_dash(buf: &mut Glyph, k: &Wire, right: bool) {
    let (w, t) = (k.w, k.t);
    let len = w.saturating_mul(2);
    let off = if right { w } else { 0 };
    if len < 6 {
        k.across(buf, 0, w);
        return;
    }
    let gap = t.max(4).min(len / 6);
    let left = len.saturating_sub(gap.saturating_mul(3));
    let dash = left / 3;
    let mut extra = left % 3;
    let mut x = gap / 2;
    for _ in 0..3 {
        let x1 = x.saturating_add(dash).saturating_add(u32::from(extra > 0));
        extra = extra.saturating_sub(1);
        let (a, b) = (x.max(off), x1.min(off.saturating_add(w)));
        if b > a {
            k.across(buf, a.saturating_sub(off), b.saturating_sub(off));
        }
        x = x1.saturating_add(gap);
    }
}

/// U+1FBBC: U+1FB7D's left and upper one eighth blocks and U+1FB7C's lower
/// one, open on the right, and a black square a quarter of the narrower
/// side wide, centred in what they leave.
fn squared_dot(buf: &mut Glyph) {
    let (w, h) = (buf.width(), buf.height());
    rect(buf, [0, 1, 1], [0, 1, 8], 0xff);
    rect(buf, [0, 1, 1], [7, 8, 8], 0xff);
    rect(buf, [0, 1, 8], [0, 1, 1], 0xff);
    let s = (small_square(w, h) / 2).max(1);
    let (ex, ey) = (frac_max(w, 1, 8), frac_max(h, 1, 8));
    let x = ex.saturating_add(w.saturating_sub(ex).saturating_sub(s) / 2);
    let inside = h.saturating_sub(ey.saturating_mul(2));
    let y = ey.saturating_add(inside.saturating_sub(s) / 2);
    buf.fill(x, y, x.saturating_add(s), y.saturating_add(s), 0xff);
}
