//! Cullet Mono's segmented digits, U+1FBF0 to U+1FBF9: vtium draws them
//! itself, in the design of the font's own figures.
//!
//! Terminus (TTF) draws its outlines from Terminus's 32-pixel bitmaps:
//! each pixel is a square 31.25 units on a side, and every edge lies on
//! that grid, rounded to whole units. A figure is 20 of those pixels high,
//! its stems are 2 pixels wide in the regular face and 3 in the bold, and
//! its bars are 2 pixels high in both. The segmented digits are drawn on
//! the same grid, in the box of the face's own figures, so they sit on the
//! baseline with the figures' height and stroke.
//!
//! Each digit lights the segments of the common seven-segment form of that
//! digit. The segments are named as a seven-segment display names them:
//! a at the top, b and c down the right, d at the bottom, e and f up the
//! left, and g across the middle. The middle bar lies one pixel above the
//! middle of the box, where Terminus's 16-pixel figures draw theirs. Each
//! upright segment has its inner corner cut at both ends, and the top and
//! bottom bars have their inner corners cut, so no two segments touch,
//! even at a corner, and the digit reads as segments. Every cut takes one
//! pixel of a 2x2 square, so at half the size, 16 pixels, where a pixel
//! draws when the glyph covers at least half of it, each segment still
//! draws whole: a digit of 6 by 10 pixels like Terminus's own 16-pixel
//! figures.
//!
//! References:
//! - ADR-1209 D4: Cullet Mono's build adds the ten segmented digits, drawn
//!   by vtium in the common seven-segment form, at the height of Cullet
//!   Mono's figures and in its stroke weight.

use std::collections::{BTreeMap, BTreeSet};

use crate::recipe::Figures;

/// A pixel of the 32-pixel grid: its column from the left of the glyph's
/// cell and its row up from the figures' bottom row.
pub type Pixel = (i32, i32);

/// A corner of the grid's pixels, as (column, row) of the grid's lines.
pub type Corner = (i32, i32);

/// The height of a figure, in pixels of the grid.
pub const HEIGHT: i32 = 20;

/// The height of a bar: the top, middle and bottom segments.
pub const BAR: i32 = 2;

/// The first row of the middle bar. The bar is rows 10 and 11, one row
/// above the middle of the 20 rows, where Terminus's 16-pixel figures draw
/// their middle bar.
pub const MIDDLE: i32 = 10;

/// The seven segments.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Segment {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
}

impl Segment {
    pub const ALL: [Segment; 7] = [
        Segment::A,
        Segment::B,
        Segment::C,
        Segment::D,
        Segment::E,
        Segment::F,
        Segment::G,
    ];

    /// The segment's letter, as a seven-segment display names it.
    pub fn letter(self) -> char {
        match self {
            Segment::A => 'a',
            Segment::B => 'b',
            Segment::C => 'c',
            Segment::D => 'd',
            Segment::E => 'e',
            Segment::F => 'f',
            Segment::G => 'g',
        }
    }
}

/// The segments each digit lights, from 0 to 9, by their letters: the
/// common seven-segment form, with the top bar on the 6, the bottom bar on
/// the 9, and the 7 as the top bar and the right side alone.
pub const LIT: [&str; 10] = [
    "abcdef", "bc", "abdeg", "abcdg", "bcfg", "acdfg", "acdefg", "abc", "abcdefg", "abcdfg",
];

/// The segments digit `d` lights.
pub fn lit(d: usize) -> Vec<Segment> {
    let letters = LIT.get(d).copied().unwrap_or("");
    Segment::ALL
        .into_iter()
        .filter(|s| letters.contains(s.letter()))
        .collect()
}

/// The pixels of segment `s` in the box of `figures`.
pub fn pixels(s: Segment, figures: Figures) -> BTreeSet<Pixel> {
    let Figures { left, right, stem } = figures;
    let mut on = BTreeSet::new();
    let mut rect = |cols: std::ops::Range<i32>, rows: std::ops::Range<i32>| {
        for c in cols {
            for r in rows.clone() {
                on.insert((c, r));
            }
        }
    };
    let across = left.saturating_add(stem)..right.saturating_sub(stem);
    let left_side = left..left.saturating_add(stem);
    let right_side = right.saturating_sub(stem)..right;
    let upper = MIDDLE.saturating_add(BAR)..HEIGHT.saturating_sub(BAR);
    let lower = BAR..MIDDLE;
    match s {
        Segment::A => rect(across.clone(), HEIGHT.saturating_sub(BAR)..HEIGHT),
        Segment::G => rect(across.clone(), MIDDLE..MIDDLE.saturating_add(BAR)),
        Segment::D => rect(across.clone(), 0..BAR),
        Segment::B => rect(right_side.clone(), upper.clone()),
        Segment::C => rect(right_side.clone(), lower.clone()),
        Segment::E => rect(left_side.clone(), lower.clone()),
        Segment::F => rect(left_side.clone(), upper.clone()),
    }
    // the cuts: the inner corners where a segment's end meets another
    // segment's end across a corner
    let (inner_left, inner_right) = (left_side.end.saturating_sub(1), right_side.start);
    let cuts: Vec<Pixel> = match s {
        Segment::A => vec![
            (across.start, HEIGHT.saturating_sub(BAR)),
            (across.end.saturating_sub(1), HEIGHT.saturating_sub(BAR)),
        ],
        Segment::D => vec![
            (across.start, BAR.saturating_sub(1)),
            (across.end.saturating_sub(1), BAR.saturating_sub(1)),
        ],
        Segment::G => vec![],
        Segment::B | Segment::C | Segment::E | Segment::F => {
            let col = if matches!(s, Segment::B | Segment::C) {
                inner_right
            } else {
                inner_left
            };
            let rows = if matches!(s, Segment::B | Segment::F) {
                upper
            } else {
                lower
            };
            vec![(col, rows.start), (col, rows.end.saturating_sub(1))]
        }
    };
    for p in cuts {
        on.remove(&p);
    }
    on
}

/// The outline of a set of pixels that forms one piece with no hole and
/// no two pixels meeting at a corner alone: one contour, clockwise with
/// the rows counted upwards, as TrueType draws the outside of a shape,
/// with no point in the middle of a straight edge. The contour starts at
/// its lowest corner on the left.
pub fn outline(on: &BTreeSet<Pixel>) -> Result<Vec<Corner>, String> {
    // each pixel's edges, clockwise: up its left side, along its top,
    // down its right side and back along its bottom; an edge two pixels
    // share runs both ways and cancels out
    let mut edges: BTreeMap<(Corner, Corner), ()> = BTreeMap::new();
    for &(c, r) in on {
        let corners = [(c, r), (c, r + 1), (c + 1, r + 1), (c + 1, r)];
        for i in 0..4 {
            let from = corners[i];
            let to = corners[(i + 1) % 4];
            if edges.remove(&(to, from)).is_none() {
                edges.insert((from, to), ());
            }
        }
    }
    let mut next: BTreeMap<Corner, Corner> = BTreeMap::new();
    for &(from, to) in edges.keys() {
        if next.insert(from, to).is_some() {
            return Err(format!(
                "two pixels meet at the corner ({}, {}) alone",
                from.0, from.1
            ));
        }
    }
    let Some(&start) = next.keys().min_by_key(|&&(c, r)| (r, c)) else {
        return Err("the shape has no pixel".into());
    };
    let mut path = vec![start];
    let mut at = start;
    loop {
        let Some(&to) = next.get(&at) else {
            return Err(format!("the outline breaks at ({}, {})", at.0, at.1));
        };
        if to == start {
            break;
        }
        path.push(to);
        at = to;
    }
    if path.len() != next.len() {
        return Err("the shape is more than one piece, or has a hole".into());
    }
    // keep only the corners where the outline turns
    let n = path.len();
    let turns: Vec<Corner> = (0..n)
        .filter(|&i| {
            let prev = path[(i + n - 1) % n];
            let here = path[i];
            let next = path[(i + 1) % n];
            let a = (here.0 - prev.0, here.1 - prev.1);
            let b = (next.0 - here.0, next.1 - here.1);
            a.0 * b.1 - a.1 * b.0 != 0
        })
        .map(|i| path[i])
        .collect();
    Ok(turns)
}

/// `n / 4` rounded to the nearest whole number, a half to the even one,
/// as Terminus (TTF)'s own outlines round the grid's edges.
fn quarters(n: i32) -> i32 {
    let (q, rem) = (n.div_euclid(4), n.rem_euclid(4));
    match rem {
        0 | 1 => q,
        3 => q + 1,
        _ => q + (q & 1),
    }
}

/// The font units of a corner of the grid. A pixel is 1000/32 = 31.25
/// units, and the figures' bottom row starts 6 pixels above the cell's
/// bottom, which lies at the descent of 167 units below the baseline:
/// 20.5 units above the baseline.
pub fn units((c, r): Corner) -> (i16, i16) {
    let x = quarters(c.saturating_mul(125));
    let y = quarters(r.saturating_mul(125).saturating_add(82));
    (
        i16::try_from(x).unwrap_or(i16::MAX),
        i16::try_from(y).unwrap_or(i16::MAX),
    )
}

/// One glyph's outline in font units: its contours, each a list of
/// points on the curve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub contours: Vec<Vec<(i16, i16)>>,
}

impl Glyph {
    /// The glyph's box: (xMin, yMin, xMax, yMax).
    pub fn bounds(&self) -> (i16, i16, i16, i16) {
        let points = || self.contours.iter().flatten();
        let min_x = points().map(|p| p.0).min().unwrap_or(0);
        let min_y = points().map(|p| p.1).min().unwrap_or(0);
        let max_x = points().map(|p| p.0).max().unwrap_or(0);
        let max_y = points().map(|p| p.1).max().unwrap_or(0);
        (min_x, min_y, max_x, max_y)
    }

    /// The glyph as a simple glyph of the `glyf` table, with no
    /// instructions: every point on the curve, each coordinate written
    /// in a byte where it moves less than 256 units and left out where it
    /// does not move.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let too_big = || "a segmented digit has too many points".to_owned();
        let count = i16::try_from(self.contours.len()).map_err(|_| too_big())?;
        let (x0, y0, x1, y1) = self.bounds();
        let mut out = Vec::new();
        for v in [count, x0, y0, x1, y1] {
            out.extend(v.to_be_bytes());
        }
        let mut end = 0usize;
        for contour in &self.contours {
            end = end.saturating_add(contour.len());
            let last = u16::try_from(end.saturating_sub(1)).map_err(|_| too_big())?;
            out.extend(last.to_be_bytes());
        }
        out.extend(0u16.to_be_bytes());
        let (mut flags, mut xs, mut ys) = (Vec::new(), Vec::new(), Vec::new());
        let mut at = (0i16, 0i16);
        for &p in self.contours.iter().flatten() {
            let mut flag = 0x01u8;
            for (delta, short, same, bytes) in [
                (i32::from(p.0) - i32::from(at.0), 0x02, 0x10, &mut xs),
                (i32::from(p.1) - i32::from(at.1), 0x04, 0x20, &mut ys),
            ] {
                if delta == 0 {
                    flag |= same;
                } else if let Ok(small) = u8::try_from(delta.unsigned_abs()) {
                    flag |= short;
                    if delta > 0 {
                        flag |= same;
                    }
                    bytes.push(small);
                } else {
                    let wide = i16::try_from(delta).map_err(|_| too_big())?;
                    bytes.extend(wide.to_be_bytes());
                }
            }
            flags.push(flag);
            at = p;
        }
        out.extend(flags);
        out.extend(xs);
        out.extend(ys);
        Ok(out)
    }
}

/// Digit `d` in the box of `figures`, one contour for each segment it
/// lights.
pub fn glyph(d: usize, figures: Figures) -> Result<Glyph, String> {
    let mut contours = Vec::new();
    for s in lit(d) {
        let corners = outline(&pixels(s, figures))
            .map_err(|why| format!("segment {} of the digit {d}: {why}", s.letter()))?;
        contours.push(corners.into_iter().map(units).collect());
    }
    Ok(Glyph { contours })
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;
    use crate::recipe;

    const REGULAR: Figures = recipe::FACES[0].figures;
    const BOLD: Figures = recipe::FACES[1].figures;

    #[test]
    fn each_digit_lights_its_seven_segment_form() {
        // the forms by the segments' names, as a display names them
        let named = [
            "top, upper right, lower right, bottom, lower left, upper left",
            "upper right, lower right",
            "top, upper right, bottom, lower left, middle",
            "top, upper right, lower right, bottom, middle",
            "upper right, lower right, upper left, middle",
            "top, lower right, bottom, upper left, middle",
            "top, lower right, bottom, lower left, upper left, middle",
            "top, upper right, lower right",
            "top, upper right, lower right, bottom, lower left, upper left, middle",
            "top, upper right, lower right, bottom, upper left, middle",
        ];
        let name = |s: Segment| match s {
            Segment::A => "top",
            Segment::B => "upper right",
            Segment::C => "lower right",
            Segment::D => "bottom",
            Segment::E => "lower left",
            Segment::F => "upper left",
            Segment::G => "middle",
        };
        for (d, expected) in named.iter().enumerate() {
            let got: Vec<&str> = lit(d).into_iter().map(name).collect();
            assert_eq!(got.join(", "), *expected, "the digit {d}");
        }
    }

    /// Every pixel of the digit `d`, by the segment that holds it.
    fn digit_pixels(d: usize, figures: Figures) -> BTreeMap<Pixel, Segment> {
        let mut all = BTreeMap::new();
        for s in lit(d) {
            for p in pixels(s, figures) {
                assert!(all.insert(p, s).is_none(), "two segments share {p:?}");
            }
        }
        all
    }

    #[test]
    fn no_two_segments_touch_even_at_a_corner() {
        for figures in [REGULAR, BOLD] {
            let all = digit_pixels(8, figures);
            for (&(c, r), &s) in &all {
                for dc in -1..=1 {
                    for dr in -1..=1 {
                        if let Some(&other) = all.get(&(c + dc, r + dr)) {
                            assert_eq!(
                                other,
                                s,
                                "{figures:?}: {} at {:?} touches {} at {:?}",
                                s.letter(),
                                (c, r),
                                other.letter(),
                                (c + dc, r + dr)
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_eight_fills_the_figures_box() {
        for figures in [REGULAR, BOLD] {
            let all = digit_pixels(8, figures);
            let cols: BTreeSet<i32> = all.keys().map(|p| p.0).collect();
            let rows: BTreeSet<i32> = all.keys().map(|p| p.1).collect();
            assert_eq!(cols.first(), Some(&figures.left));
            assert_eq!(cols.last(), Some(&(figures.right - 1)));
            assert_eq!(rows.first(), Some(&0));
            assert_eq!(rows.last(), Some(&(HEIGHT - 1)));
        }
    }

    /// The digit `d` at half the size: each 2x2 square of the grid, from
    /// the figures' left column and bottom row, drawn where the digit
    /// covers at least half of it. Rows from the top, '#' for a pixel.
    fn at_half(d: usize, figures: Figures) -> Vec<String> {
        let all = digit_pixels(d, figures);
        let width = (figures.right - figures.left) / 2;
        (0..HEIGHT / 2)
            .rev()
            .map(|row| {
                (0..width)
                    .map(|col| {
                        let (c, r) = (figures.left + 2 * col, 2 * row);
                        let covered = [(c, r), (c + 1, r), (c, r + 1), (c + 1, r + 1)]
                            .iter()
                            .filter(|p| all.contains_key(p))
                            .count();
                        if covered >= 2 { '#' } else { '.' }
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn at_16_pixels_the_regular_digits_draw_like_terminus_s_figures() {
        // Terminus's own 16-pixel eight, in the 6x10 box of its figures
        let eight = [
            ".####.", "#....#", "#....#", "#....#", ".####.", "#....#", "#....#", "#....#",
            "#....#", ".####.",
        ];
        assert_eq!(at_half(8, REGULAR), eight);
        let seven = [
            ".####.", ".....#", ".....#", ".....#", "......", ".....#", ".....#", ".....#",
            ".....#", "......",
        ];
        assert_eq!(at_half(7, REGULAR), seven);
    }

    #[test]
    fn each_segment_is_one_contour_without_a_point_on_a_straight_edge() {
        for figures in [REGULAR, BOLD] {
            for s in Segment::ALL {
                let corners = outline(&pixels(s, figures)).unwrap();
                let n = corners.len();
                assert!(n >= 4 && n.is_multiple_of(2), "{s:?}: {corners:?}");
                for i in 0..n {
                    let (a, b, c) = (corners[i], corners[(i + 1) % n], corners[(i + 2) % n]);
                    // every edge runs across or up, and each corner turns
                    assert!(a.0 == b.0 || a.1 == b.1, "{s:?}: {a:?} to {b:?}");
                    assert!(!(a.0 == b.0 && b.0 == c.0) && !(a.1 == b.1 && b.1 == c.1));
                }
            }
        }
    }

    /// The signed area of a contour: negative when it runs clockwise with
    /// the rows counted upwards.
    fn area(corners: &[Corner]) -> i32 {
        let n = corners.len();
        (0..n)
            .map(|i| {
                let (a, b) = (corners[i], corners[(i + 1) % n]);
                a.0 * b.1 - b.0 * a.1
            })
            .sum::<i32>()
    }

    #[test]
    fn a_contour_runs_clockwise_and_encloses_its_pixels() {
        for s in Segment::ALL {
            let on = pixels(s, REGULAR);
            let corners = outline(&on).unwrap();
            assert_eq!(
                -area(&corners),
                2 * i32::try_from(on.len()).unwrap(),
                "{s:?}"
            );
        }
    }

    #[test]
    fn a_shape_that_is_not_one_piece_is_refused() {
        let corner_alone: BTreeSet<Pixel> = [(0, 0), (1, 1)].into();
        assert!(outline(&corner_alone).unwrap_err().contains("corner"));
        let two: BTreeSet<Pixel> = [(0, 0), (3, 0)].into();
        assert!(outline(&two).unwrap_err().contains("more than one piece"));
        let ring: BTreeSet<Pixel> = (0..3)
            .flat_map(|c| (0..3).map(move |r| (c, r)))
            .filter(|&p| p != (1, 1))
            .collect();
        assert!(outline(&ring).unwrap_err().contains("hole"));
        assert!(outline(&BTreeSet::new()).is_err());
    }

    #[test]
    fn the_grid_rounds_as_terminus_s_own_outlines_do() {
        // edges of Terminus (TTF) 4.49.3's regular eight and one, in units
        let xs = [(2, 62), (3, 94), (6, 188), (10, 312), (12, 375), (14, 438)];
        for (c, x) in xs {
            assert_eq!(units((c, 0)).0, x, "column {c}");
        }
        let ys = [
            (0, 20),
            (1, 52),
            (2, 83),
            (8, 270),
            (9, 302),
            (12, 396),
            (20, 646),
        ];
        for (r, y) in ys {
            assert_eq!(units((0, r)).1, y, "row {r}");
        }
    }

    #[test]
    fn the_eight_has_the_box_of_terminus_s_eight() {
        // Terminus (TTF) 4.49.3's U+0038 in each face
        assert_eq!(glyph(8, REGULAR).unwrap().bounds(), (62, 20, 438, 646));
        assert_eq!(glyph(8, BOLD).unwrap().bounds(), (31, 20, 438, 646));
        assert_eq!(glyph(1, REGULAR).unwrap().contours.len(), 2);
    }

    /// The points of a simple glyph, decoded from its `glyf` bytes.
    pub fn decode(bytes: &[u8]) -> Vec<Vec<(i16, i16)>> {
        let be16 = |at: usize| i16::from_be_bytes([bytes[at], bytes[at + 1]]);
        let contours = usize::try_from(be16(0)).unwrap();
        let ends: Vec<usize> = (0..contours)
            .map(|i| usize::try_from(be16(10 + 2 * i)).unwrap())
            .collect();
        let points = ends.last().map_or(0, |e| e + 1);
        let mut at = 10 + 2 * contours;
        let skip = usize::try_from(be16(at)).unwrap();
        at += 2 + skip;
        let flags = bytes[at..at + points].to_vec();
        at += points;
        let mut read = |short: u8, same: u8| -> Vec<i16> {
            let mut v = 0i16;
            flags
                .iter()
                .map(|&f| {
                    if f & short != 0 {
                        let d = i16::from(bytes[at]);
                        at += 1;
                        v += if f & same != 0 { d } else { -d };
                    } else if f & same == 0 {
                        v += be16(at);
                        at += 2;
                    }
                    v
                })
                .collect()
        };
        let xs = read(0x02, 0x10);
        let ys = read(0x04, 0x20);
        let mut out = Vec::new();
        let mut first = 0;
        for e in ends {
            out.push((first..=e).map(|i| (xs[i], ys[i])).collect());
            first = e + 1;
        }
        out
    }

    #[test]
    fn a_glyph_encodes_to_the_points_it_holds() {
        for figures in [REGULAR, BOLD] {
            for d in 0..10 {
                let g = glyph(d, figures).unwrap();
                let bytes = g.encode().unwrap();
                assert_eq!(decode(&bytes), g.contours, "the digit {d}");
                let (x0, y0, x1, y1) = g.bounds();
                let head: Vec<u8> = [x0, y0, x1, y1]
                    .iter()
                    .flat_map(|v| v.to_be_bytes())
                    .collect();
                assert_eq!(bytes[2..10], head[..]);
            }
        }
        let wide = Glyph {
            contours: vec![vec![(0, 0), (0, 600), (400, 600), (400, 0)]],
        };
        assert_eq!(decode(&wide.encode().unwrap()), wide.contours);
    }
}
