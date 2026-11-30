//! Synthetic italic and bold: an outline's points moved before it is
//! filled, so a face draws a style the font does not draw itself, slanted,
//! widened, or both, while the glyph's advance and the cell stay the same.
//!
//! References:
//! - ADR-1302 D4: synthetic italic and bold, and how far each moves a
//!   glyph.

use swash::zeno::{Command, Point, Transform};

#[cfg(doc)]
use super::Drawer;
use super::Style;

/// Synthetic italic's slant (ADR-1302 D4): each point moves right by
/// 0.2 of its height above the baseline, the pen's origin.
const SLANT: Transform = Transform {
    xx: 1.0,
    xy: 0.0,
    yx: 0.2,
    yy: 1.0,
    x: 0.0,
    y: 0.0,
};

/// How far synthetic bold grows each side of a glyph's strokes at
/// `ppem` pixels to the em (ADR-1302 D4): a 48th of the size, a 24th
/// in all, as FreeType's `FT_GlyphSlot_Embolden` grew a glyph, and at
/// least half a pixel, so the strokes grow by a whole pixel at least
/// at small sizes (the maintainer, 2026-11-04).
pub(crate) fn embolden_per_side(ppem: f32) -> f32 {
    (ppem / 48.0).max(0.5)
}

/// `path`, an outline at `ppem` pixels to the em, with `synth` drawn
/// over it (ADR-1302 D4): emboldened for bold, then slanted for
/// italic, so bold italic widens first and slants the widened outline.
pub(crate) fn synthesise(path: &mut [Command], synth: Style, ppem: f32) {
    if synth.bold {
        embolden(path, embolden_per_side(ppem));
    }
    if synth.italic {
        slant(path);
    }
}

/// Every point of `path` slanted for synthetic italic ([`SLANT`]).
fn slant(path: &mut [Command]) {
    transform(path, SLANT);
}

/// Every point of `path` moved `by` times as far from the pen sideways,
/// as a line of double width stretches a glyph ([`Drawer::widening`]).
pub(super) fn widen(path: &mut [Command], by: f32) {
    transform(path, Transform::scale(by, 1.0));
}

/// Every point of `path` moved through `with`.
fn transform(path: &mut [Command], with: Transform) {
    let t = |p: &mut Point| *p = with.transform_point(*p);
    for command in path {
        match command {
            Command::MoveTo(p) | Command::LineTo(p) => t(p),
            Command::QuadTo(c, p) => {
                t(c);
                t(p);
            }
            Command::CurveTo(c0, c1, p) => {
                t(c0);
                t(c1);
                t(p);
            }
            Command::Close => {}
        }
    }
}

/// The points of `path`, a list of closed contours, moved so that each
/// edge moves outward by `by` pixels from side to side and not at all
/// up or down (ADR-1302 D4's synthetic bold). Each point moves along
/// the mitre of its two edges' outward normals, whose sideways part
/// alone is taken; a point where its edges fold back on each other,
/// at more than 160 degrees, stays where it is, as FreeType's
/// `FT_Outline_EmboldenXY` left it. Which side is outward follows the
/// path's winding: the side its filled area lies away from.
fn embolden(path: &mut [Command], by: f32) {
    // the points of each contour, control points included, by their
    // place in `path`
    let mut contours: Vec<Vec<(usize, usize)>> = Vec::new();
    for (i, command) in path.iter().enumerate() {
        match command {
            Command::MoveTo(_) => contours.push(vec![(i, 0)]),
            Command::LineTo(_) => contours.last_mut().into_iter().for_each(|c| c.push((i, 0))),
            Command::QuadTo(..) => contours
                .last_mut()
                .into_iter()
                .for_each(|c| c.extend([(i, 0), (i, 1)])),
            Command::CurveTo(..) => contours
                .last_mut()
                .into_iter()
                .for_each(|c| c.extend([(i, 0), (i, 1), (i, 2)])),
            Command::Close => {}
        }
    }
    let point = |path: &[Command], (i, k): (usize, usize)| -> Point {
        match (path.get(i), k) {
            (Some(Command::MoveTo(p) | Command::LineTo(p)), _) => *p,
            (Some(Command::QuadTo(c, _)), 0) => *c,
            (Some(Command::QuadTo(_, p)), _) => *p,
            (Some(Command::CurveTo(c, _, _)), 0) => *c,
            (Some(Command::CurveTo(_, c, _)), 1) => *c,
            (Some(Command::CurveTo(_, _, p)), _) => *p,
            _ => Point::new(0.0, 0.0),
        }
    };
    // twice the signed area of every contour: positive when the filled
    // area lies left of the path's direction, y pointing up
    let area: f32 = contours
        .iter()
        .map(|c| {
            let ps: Vec<Point> = c.iter().map(|&at| point(path, at)).collect();
            ps.iter()
                .zip(ps.iter().cycle().skip(1))
                .map(|(a, b)| a.x * b.y - b.x * a.y)
                .sum::<f32>()
        })
        .sum();
    let side = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut moves: Vec<((usize, usize), f32)> = Vec::new();
    for contour in &contours {
        let ps: Vec<Point> = contour.iter().map(|&at| point(path, at)).collect();
        let n = ps.len();
        for (j, &p) in ps.iter().enumerate() {
            // the nearest points before and after that differ from it
            let at = |k: usize| ps.get(k % n).copied();
            let before = (1..n).filter_map(|k| at(j + n - k)).find(|q| *q != p);
            let after = (1..n).filter_map(|k| at(j + k)).find(|q| *q != p);
            let (Some(before), Some(after)) = (before, after) else {
                continue;
            };
            let (din, dout) = ((p - before).normalize(), (after - p).normalize());
            // the outward normal of a direction: right of it when the
            // fill lies left
            let normal = |d: Point| Point::new(d.y * side, -d.x * side);
            let (nin, nout) = (normal(din), normal(dout));
            let d = nin.dot(nout);
            if d <= -0.9396 {
                continue;
            }
            let mitre = (nin.x + nout.x) / (1.0 + d);
            if let Some(&at) = contour.get(j) {
                moves.push((at, mitre * by));
            }
        }
    }
    for ((i, k), dx) in moves {
        let shift = |p: &mut Point| p.x += dx;
        match (path.get_mut(i), k) {
            (Some(Command::MoveTo(p) | Command::LineTo(p)), _) => shift(p),
            (Some(Command::QuadTo(c, _)), 0) => shift(c),
            (Some(Command::QuadTo(_, p)), _) => shift(p),
            (Some(Command::CurveTo(c, _, _)), 0) => shift(c),
            (Some(Command::CurveTo(_, c, _)), 1) => shift(c),
            (Some(Command::CurveTo(_, _, p)), _) => shift(p),
            _ => {}
        }
    }
}
