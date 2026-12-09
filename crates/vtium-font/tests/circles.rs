//! ADR-1209's slice C: the circle pieces of Symbols for Legacy Computing
//! Supplement. Each test reads what a character is from its Unicode 18.0.0
//! name, as `NAMES` gives it, and builds the shape its pieces make
//! together: the twelfth circles round the edge of a block of 4x4 cells,
//! the quarter circles in its middle 2x2 cells, the two half circles in a
//! cell, and the left and right halves of a white ellipse. Each shape is
//! checked whole across the cells: a closed outline with no gap at any
//! cell edge, the same on either side of each edge, mirrored about the
//! middle of its block, and a stroke of the same width all round. The
//! tests run at the cells tier 3 draws (11x24, with Cullet Mono's text),
//! the console's 8x16, and a cell whose light line is 2 pixels.

use std::f64::consts::PI;
use std::ops::Range;

use vtium_font::{Glyph, sprite};

/// The characters this file holds, with their Unicode 18.0.0 names.
#[rustfmt::skip]
const NAMES: [(u32, &str); 20] = [
    (0x1cc30, "UPPER LEFT TWELFTH CIRCLE"),
    (0x1cc31, "UPPER CENTRE LEFT TWELFTH CIRCLE"),
    (0x1cc32, "UPPER CENTRE RIGHT TWELFTH CIRCLE"),
    (0x1cc33, "UPPER RIGHT TWELFTH CIRCLE"),
    (0x1cc34, "UPPER MIDDLE LEFT TWELFTH CIRCLE"),
    (0x1cc35, "UPPER LEFT QUARTER CIRCLE"),
    (0x1cc36, "UPPER RIGHT QUARTER CIRCLE"),
    (0x1cc37, "UPPER MIDDLE RIGHT TWELFTH CIRCLE"),
    (0x1cc38, "LOWER MIDDLE LEFT TWELFTH CIRCLE"),
    (0x1cc39, "LOWER LEFT QUARTER CIRCLE"),
    (0x1cc3a, "LOWER RIGHT QUARTER CIRCLE"),
    (0x1cc3b, "LOWER MIDDLE RIGHT TWELFTH CIRCLE"),
    (0x1cc3c, "LOWER LEFT TWELFTH CIRCLE"),
    (0x1cc3d, "LOWER CENTRE LEFT TWELFTH CIRCLE"),
    (0x1cc3e, "LOWER CENTRE RIGHT TWELFTH CIRCLE"),
    (0x1cc3f, "LOWER RIGHT TWELFTH CIRCLE"),
    (0x1ce00, "RIGHT HALF AND LEFT HALF WHITE CIRCLE"),
    (0x1ce01, "LOWER HALF AND UPPER HALF WHITE CIRCLE"),
    (0x1ce0b, "LEFT HALF WHITE ELLIPSE"),
    (0x1ce0c, "RIGHT HALF WHITE ELLIPSE"),
];

/// The cells the shapes are checked in, each with its light line.
const CELLS: [(u32, u32, u32); 3] = [(11, 24, 1), (8, 16, 1), (16, 34, 2)];

/// The place of each circle piece in its block of 4x4 cells, (column,
/// row), as its name gives it: UPPER, UPPER MIDDLE, LOWER MIDDLE and
/// LOWER name the rows, and LEFT, CENTRE LEFT, CENTRE RIGHT and RIGHT the
/// columns. A twelfth on a middle row is at the side its name gives; a
/// quarter circle is in the middle 2x2 cells, at the corner its name
/// gives.
fn place(name: &str) -> (u32, u32) {
    let quarter = name.ends_with("QUARTER CIRCLE");
    let row = if name.starts_with("UPPER MIDDLE") {
        1
    } else if name.starts_with("LOWER MIDDLE") {
        2
    } else if name.starts_with("UPPER") {
        if quarter { 1 } else { 0 }
    } else if quarter {
        2
    } else {
        3
    };
    let col = if name.contains("CENTRE LEFT") {
        1
    } else if name.contains("CENTRE RIGHT") {
        2
    } else if name.contains("LEFT") {
        if quarter { 1 } else { 0 }
    } else if quarter {
        2
    } else {
        3
    };
    (col, row)
}

/// The block of 4x4 cells, row by row, each cell the circle piece its name
/// puts there.
fn block() -> [[u32; 4]; 4] {
    let mut b = [[0x20; 4]; 4];
    for &(cp, name) in NAMES.iter().take(16) {
        let (c, r) = place(name);
        assert_eq!(b[r as usize][c as usize], 0x20, "{name} shares a cell");
        b[r as usize][c as usize] = cp;
    }
    b
}

fn quarter(cp: u32) -> bool {
    NAMES
        .iter()
        .any(|&(c, n)| c == cp && n.ends_with("QUARTER CIRCLE"))
}

fn code(name: &str) -> u32 {
    NAMES
        .iter()
        .find(|(_, n)| *n == name)
        .map(|&(cp, _)| cp)
        .unwrap_or_else(|| panic!("no character is named {name}"))
}

fn draw(cp: u32, w: u32, h: u32, t: u32) -> Glyph {
    let c = char::from_u32(cp).expect("a char");
    let g =
        sprite::draw(c, w, h, t).unwrap_or_else(|| panic!("U+{cp:04X} at {w}x{h} drew nothing"));
    assert_eq!((g.width(), g.height()), (w, h), "U+{cp:04X}");
    g
}

/// How a field reads a cell's pixels as lit: `Ink`, any coverage, as the
/// outline shows on a display that blends it; `Bit`, as a 1-bit display
/// draws it, from `sprite::one_bit` where it gives a shape and its
/// coverage cut at half elsewhere.
#[derive(Clone, Copy, Debug)]
enum View {
    Ink,
    Bit,
}

const VIEWS: [View; 2] = [View::Ink, View::Bit];

/// `cp` as `view` lights it: 0xff lit and 0 blank.
fn lit_pixels(cp: u32, (w, h, t): (u32, u32, u32), view: View) -> Vec<u8> {
    let c = char::from_u32(cp).expect("a char");
    let g = match view {
        View::Bit => sprite::one_bit(c, w, h, t).unwrap_or_else(|| draw(cp, w, h, t)),
        View::Ink => draw(cp, w, h, t),
    };
    let cut = match view {
        View::Ink => 1,
        View::Bit => 0x80,
    };
    g.pixels()
        .iter()
        .map(|&p| if p >= cut { 0xff } else { 0 })
        .collect()
}

/// A field of cells side by side and row under row, each a sprite or, for
/// a space, blank, with a blank cell all round so that the outside of a
/// shape is one region: which of its pixels are lit, and its size.
struct Field {
    w: u32,
    h: u32,
    on: Vec<bool>,
}

impl Field {
    fn new(rows: &[&[u32]], cell @ (w, h, _): (u32, u32, u32), view: View) -> Field {
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0) as u32 + 2;
        let (fw, fh) = (cols * w, (rows.len() as u32 + 2) * h);
        let mut on = vec![false; (fw * fh) as usize];
        for (r, row) in rows.iter().enumerate() {
            for (c, &cp) in row.iter().enumerate() {
                if cp == 0x20 {
                    continue;
                }
                let px = lit_pixels(cp, cell, view);
                let (x0, y0) = ((c as u32 + 1) * w, (r as u32 + 1) * h);
                for y in 0..h {
                    for x in 0..w {
                        let i = ((y0 + y) * fw + x0 + x) as usize;
                        on[i] |= px[(y * w + x) as usize] != 0;
                    }
                }
            }
        }
        Field { w: fw, h: fh, on }
    }

    fn lit(&self, x: u32, y: u32) -> bool {
        self.on[(y * self.w + x) as usize]
    }

    /// The regions of pixels that are `lit` or not: ink touching at a side
    /// or a corner is one region, and the blank only at a side, so a
    /// closed outline of ink keeps its inside apart from its outside. Each
    /// region is its pixels' indices.
    fn regions(&self, lit: bool) -> Vec<Vec<usize>> {
        let mut seen = vec![false; self.on.len()];
        let mut out = Vec::new();
        let steps: &[(i64, i64)] = if lit {
            &[
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ]
        } else {
            &[(0, -1), (-1, 0), (1, 0), (0, 1)]
        };
        for start in 0..self.on.len() {
            if seen[start] || self.on[start] != lit {
                continue;
            }
            let mut region = vec![start];
            let mut stack = vec![start];
            seen[start] = true;
            while let Some(i) = stack.pop() {
                let (x, y) = ((i as u32 % self.w) as i64, (i as u32 / self.w) as i64);
                for &(dx, dy) in steps {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= self.w as i64 || ny >= self.h as i64 {
                        continue;
                    }
                    let j = (ny as u32 * self.w + nx as u32) as usize;
                    if !seen[j] && self.on[j] == lit {
                        seen[j] = true;
                        region.push(j);
                        stack.push(j);
                    }
                }
            }
            out.push(region);
        }
        out
    }

    /// The blank region that holds the pixel at `(x, y)`, and whether it
    /// reaches the field's border.
    fn inside(&self, x: u32, y: u32) -> (Vec<usize>, bool) {
        let i = (y * self.w + x) as usize;
        let region = self
            .regions(false)
            .into_iter()
            .find(|r| r.contains(&i))
            .unwrap_or_else(|| panic!("({x}, {y}) is lit"));
        let border = region.iter().any(|&j| {
            let (x, y) = (j as u32 % self.w, j as u32 / self.w);
            x == 0 || y == 0 || x == self.w - 1 || y == self.h - 1
        });
        (region, border)
    }

    /// Whether the field is the same mirrored left to right about the
    /// vertical line `x2` half pixels from its left, and top to bottom
    /// about the horizontal line `y2` half pixels from its top, in the box
    /// of `half_w` by `half_h` pixels on each side: the pixel at `p` along
    /// a line is the mirror of the one at `x2 - 1 - p`.
    fn mirrored(&self, (x2, y2): (u32, u32), (half_w, half_h): (u32, u32)) -> bool {
        let (xs, ys) = (
            x2 / 2 - half_w..x2.div_ceil(2) + half_w,
            y2 / 2 - half_h..y2.div_ceil(2) + half_h,
        );
        ys.clone().all(|py| {
            xs.clone()
                .all(|px| self.lit(px, py) == self.lit(x2 - 1 - px, py))
        }) && xs.clone().all(|px| {
            ys.clone()
                .all(|py| self.lit(px, py) == self.lit(px, y2 - 1 - py))
        })
    }
}

/// Where the ink of `g` lies along the column or row `k` pixels in from
/// its edge `side`, 0 left, 1 right, 2 top, 3 bottom, between the places
/// `span` along it: the middle of its coverage there, or `None` where it
/// holds no ink.
fn ink_at(g: &Glyph, side: u32, k: u32, span: Range<u32>) -> Option<f64> {
    let (w, h) = (g.width(), g.height());
    let at = |x: u32, y: u32| f64::from(g.pixels()[(y * w + x) as usize]);
    let line: Vec<(f64, f64)> = match side {
        0 => span.map(|y| (f64::from(y), at(k, y))).collect(),
        1 => span.map(|y| (f64::from(y), at(w - 1 - k, y))).collect(),
        2 => span.map(|x| (f64::from(x), at(x, k))).collect(),
        _ => span.map(|x| (f64::from(x), at(x, h - 1 - k))).collect(),
    };
    let sum: f64 = line.iter().map(|&(_, p)| p).sum();
    (sum > 0.0).then(|| line.iter().map(|&(i, p)| i * p).sum::<f64>() / sum)
}

/// Whether the outline runs on across the edge between `a`'s side `sa`
/// and `b`'s side `sb` as it runs inside each cell: the ink lies on both
/// sides of the edge, and it moves from the line beside the edge in `a` to
/// the line beside it in `b` by what it moves between the edge's line
/// and the next one in, on average over the two cells, within half a
/// pixel. A piece out of place steps there. Only the places `span` along
/// the edge count, so that each crossing is checked on its own.
fn runs_on(a: &Glyph, sa: u32, b: &Glyph, sb: u32, span: Range<u32>) -> Result<(), String> {
    let at = |g: &Glyph, side: u32, k: u32| ink_at(g, side, k, span.clone());
    let lines = (at(a, sa, 1), at(a, sa, 0), at(b, sb, 0), at(b, sb, 1));
    let (Some(a1), Some(a0), Some(b0), Some(b1)) = lines else {
        return Err(format!("no ink beside the edge: {lines:?}"));
    };
    let across = b0 - a0;
    let inside = ((a0 - a1) + (b1 - b0)) / 2.0;
    if (across - inside).abs() <= 0.5 {
        Ok(())
    } else {
        Err(format!(
            "steps {across:.2} across the edge, {inside:.2} inside"
        ))
    }
}

/// The ink of a sprite in pixels: its coverage summed, a lit pixel
/// counting one.
fn area(g: &Glyph) -> f64 {
    g.pixels().iter().map(|&p| f64::from(p) / 255.0).sum()
}

/// How long the ellipse round `(cx, cy)` with radii `(rx, ry)` runs inside
/// the box from `(x0, y0)` to `(x1, y1)`, measured along 20,000 chords.
fn length_in(
    (cx, cy): (f64, f64),
    (rx, ry): (f64, f64),
    (x0, y0): (f64, f64),
    (x1, y1): (f64, f64),
) -> f64 {
    let n = 20_000;
    let at = |i: u32| {
        let a = 2.0 * PI * f64::from(i) / f64::from(n);
        (cx + rx * a.cos(), cy + ry * a.sin())
    };
    (0..n)
        .map(|i| {
            let (p, q) = (at(i), at(i + 1));
            let (mx, my) = ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
            if mx >= x0 && mx < x1 && my >= y0 && my < y1 {
                (q.0 - p.0).hypot(q.1 - p.1)
            } else {
                0.0
            }
        })
        .sum()
}

/// Whether a stroke `t` wide that the ellipse runs `len` pixels along
/// draws `ink` pixels: its width, ink over length, between nine tenths of
/// `t` and `t` and a twentieth.
fn even_width(ink: f64, len: f64, t: u32) -> bool {
    let width = ink / len;
    width >= 0.9 * f64::from(t) && width <= 1.05 * f64::from(t)
}

// Every character this file holds is a sprite, and draws ink in every
// cell from 4x8 to 32x64 and nothing past the cell; the pictures beside
// the half circles stay with the face.
// covers: text.sprites
#[test]
fn each_character_is_a_sprite_with_ink_in_every_cell() {
    for (cp, name) in NAMES {
        let c = char::from_u32(cp).expect("a char");
        assert!(sprite::has(c), "U+{cp:04X} {name}");
        for h in 1..=64 {
            for w in 1..=32 {
                let g = draw(cp, w, h, sprite::light_line(h));
                if w >= 4 && h >= 8 {
                    assert!(
                        g.pixels().iter().any(|&p| p != 0),
                        "U+{cp:04X} {name} at {w}x{h} is blank"
                    );
                }
            }
        }
    }
    // the explosion before the half circles and the explosion at the
    // horizon after them
    for cp in [0x1cdff, 0x1ce02] {
        assert!(
            !sprite::has(char::from_u32(cp).expect("a char")),
            "U+{cp:04X}"
        );
    }
}

// The sixteen circle pieces, each in the cell of the 4x4 block its name
// gives it, draw two closed outlines: the twelve twelfths one round the
// block's edge, and the four quarters one round its middle 2x2 cells.
// The ink is two pieces, and the blank three regions, the outside, the
// ring between the outlines and the inside of the smaller one, which
// holds the block's middle. Each outline is fitted to its cells: the
// twelfths reach the block's first and last rows and columns, and the
// whole is the same mirrored about the block's middle, across and down.
// covers: text.sprites
#[test]
fn the_circle_pieces_close_two_outlines_round_the_middle_of_their_block() {
    let b = block();
    let rows: Vec<&[u32]> = b.iter().map(|r| &r[..]).collect();
    for (cell @ (w, h, _), view) in CELLS.into_iter().flat_map(|c| VIEWS.map(|v| (c, v))) {
        let f = Field::new(&rows, cell, view);
        assert_eq!(f.regions(true).len(), 2, "{w}x{h} {view:?}: ink");
        assert_eq!(f.regions(false).len(), 3, "{w}x{h} {view:?}: blank");
        let (mid_x, mid_y) = (3 * w, 3 * h);
        let (inside, border) = f.inside(mid_x, mid_y);
        assert!(!border, "{w}x{h} {view:?}: the inside reaches the border");
        // the inside lies within the middle 2x2 cells
        assert!(inside.iter().all(|&i| {
            let (x, y) = (i as u32 % f.w, i as u32 / f.w);
            x >= 2 * w && x < 4 * w && y >= 2 * h && y < 4 * h
        }));
        assert!(
            f.mirrored((2 * mid_x, 2 * mid_y), (2 * w, 2 * h)),
            "{w}x{h} {view:?}"
        );
        // fitted to the block: ink on its first and last rows and columns
        let (x0, y0, x1, y1) = (w, h, 5 * w - 1, 5 * h - 1);
        assert!((x0..=x1).any(|x| f.lit(x, y0)), "{w}x{h}: top");
        assert!((x0..=x1).any(|x| f.lit(x, y1)), "{w}x{h}: bottom");
        assert!((y0..=y1).any(|y| f.lit(x0, y)), "{w}x{h}: left");
        assert!((y0..=y1).any(|y| f.lit(x1, y)), "{w}x{h}: right");
        // and the quarters' outline is fitted to the middle 2x2 cells
        assert!((2 * w..4 * w).any(|x| f.lit(x, 2 * h)), "{w}x{h}");
        assert!((2 * h..4 * h).any(|y| f.lit(2 * w, y)), "{w}x{h}");
    }
}

// The twelfths alone close the outline round the block's edge, and the
// quarters alone close a circle of their own across 2x2 cells.
// covers: text.sprites
#[test]
fn the_twelfths_and_the_quarters_each_close_a_circle() {
    let b = block();
    let twelfths: Vec<Vec<u32>> = b
        .iter()
        .map(|r| {
            r.iter()
                .map(|&cp| if quarter(cp) { 0x20 } else { cp })
                .collect()
        })
        .collect();
    let twelfths: Vec<&[u32]> = twelfths.iter().map(|r| &r[..]).collect();
    let quarters = [
        [
            code("UPPER LEFT QUARTER CIRCLE"),
            code("UPPER RIGHT QUARTER CIRCLE"),
        ],
        [
            code("LOWER LEFT QUARTER CIRCLE"),
            code("LOWER RIGHT QUARTER CIRCLE"),
        ],
    ];
    let quarters: Vec<&[u32]> = quarters.iter().map(|r| &r[..]).collect();
    for (cell @ (w, h, _), view) in CELLS.into_iter().flat_map(|c| VIEWS.map(|v| (c, v))) {
        let f = Field::new(&twelfths, cell, view);
        assert_eq!(f.regions(true).len(), 1, "{w}x{h} {view:?}: twelfths' ink");
        assert_eq!(
            f.regions(false).len(),
            2,
            "{w}x{h} {view:?}: twelfths' blank"
        );
        assert!(!f.inside(3 * w, 3 * h).1, "{w}x{h} {view:?}");
        let f = Field::new(&quarters, cell, view);
        assert_eq!(f.regions(true).len(), 1, "{w}x{h} {view:?}: quarters' ink");
        assert_eq!(
            f.regions(false).len(),
            2,
            "{w}x{h} {view:?}: quarters' blank"
        );
        assert!(!f.inside(2 * w, 2 * h).1, "{w}x{h} {view:?}");
        assert!(f.mirrored((4 * w, 4 * h), (w, h)), "{w}x{h} {view:?}");
    }
}

// Round each outline, each piece meets the next at the cell edge where
// the outline crosses it, and the outline runs on across the edge as it
// runs inside each cell, so it neither steps nor breaks there.
// covers: text.sprites
#[test]
fn each_circle_piece_meets_the_next_at_the_cell_edge() {
    let b = block();
    // each outline's cells in order round it, (column, row)
    let outer = [
        (0, 0),
        (1, 0),
        (2, 0),
        (3, 0),
        (3, 1),
        (3, 2),
        (3, 3),
        (2, 3),
        (1, 3),
        (0, 3),
        (0, 2),
        (0, 1),
    ];
    let inner = [(1, 1), (2, 1), (2, 2), (1, 2)];
    for (w, h, t) in CELLS {
        for ring in [&outer[..], &inner[..]] {
            for (i, &(c, r)) in ring.iter().enumerate() {
                let (nc, nr) = ring[(i + 1) % ring.len()];
                let a = draw(b[r][c], w, h, t);
                let n = draw(b[nr][nc], w, h, t);
                // the sides of a and of n that face each other
                let (sa, sn, len) = match (nc as i32 - c as i32, nr as i32 - r as i32) {
                    (1, 0) => (1, 0, h),
                    (-1, 0) => (0, 1, h),
                    (0, 1) => (3, 2, w),
                    _ => (2, 3, w),
                };
                if let Err(e) = runs_on(&a, sa, &n, sn, 0..len) {
                    panic!("{w}x{h}: U+{:04X} to U+{:04X}: {e}", b[r][c], b[nr][nc]);
                }
            }
        }
    }
}

// Each piece's stroke is a light line wide: the ink a piece draws, over
// the length of the outline's middle line inside its cell, is between
// nine tenths of the light line and a twentieth more, so no piece is
// thicker or thinner than the rest.
// covers: text.sprites
#[test]
fn each_circle_piece_strokes_a_light_line() {
    let b = block();
    for (w, h, t) in CELLS {
        let (wf, hf, tf) = (f64::from(w), f64::from(h), f64::from(t));
        for (r, row) in b.iter().enumerate() {
            for (c, &cp) in row.iter().enumerate() {
                // the outline's middle line, half a stroke in from its
                // outer side, round the block's middle
                let (rx, ry) = if quarter(cp) {
                    (wf - tf / 2.0, hf - tf / 2.0)
                } else {
                    (2.0 * wf - tf / 2.0, 2.0 * hf - tf / 2.0)
                };
                let (x0, y0) = (c as f64 * wf, r as f64 * hf);
                let len = length_in((2.0 * wf, 2.0 * hf), (rx, ry), (x0, y0), (x0 + wf, y0 + hf));
                let ink = area(&draw(cp, w, h, t));
                assert!(
                    even_width(ink, len, t),
                    "{w}x{h}: U+{cp:04X} draws {ink:.2} along {len:.2}"
                );
            }
        }
    }
}

// The two half circles in a cell are the halves of circles centred on
// its edges, which the cells beside it complete: in a row of U+1CE00
// between U+1FBE1, the left half of a circle on its right edge, and
// U+1FBE3, the right half of one on its left edge, each pair of cells
// closes a circle on the edge between them, mirrored about that edge: the
// blank is the outside and the inside of each of the three circles.
// U+1CE00 is U+1FBE3 and U+1FBE1 drawn in one cell, and likewise U+1CE01
// down a column is U+1FBE0 and U+1FBE2, so the halves complete with
// those as with each other. On a 1-bit display two U+1CE00 side by side,
// and two U+1CE01 one over the other, still close their circle.
// covers: text.sprites
#[test]
fn the_half_circles_complete_with_the_cells_beside_them() {
    let across = code("RIGHT HALF AND LEFT HALF WHITE CIRCLE");
    let down = code("LOWER HALF AND UPPER HALF WHITE CIRCLE");
    // (cells, the circles' centres in half pixels of the field) for a row
    // or a column of `n` cells, its circles on the edges between them
    let row = |cps: &[u32], (w, h, _): (u32, u32, u32)| {
        let centres: Vec<(u32, u32)> = (1..cps.len() as u32)
            .map(|k| (2 * (k + 1) * w, 3 * h))
            .collect();
        (vec![cps.to_vec()], centres)
    };
    let column = |cps: &[u32], (w, h, _): (u32, u32, u32)| {
        let centres: Vec<(u32, u32)> = (1..cps.len() as u32)
            .map(|k| (3 * w, 2 * (k + 1) * h))
            .collect();
        (cps.iter().map(|&cp| vec![cp]).collect::<Vec<_>>(), centres)
    };
    for cell @ (w, h, _) in CELLS {
        let fields = [
            (View::Ink, row(&[0x1fbe1, across, across, 0x1fbe3], cell)),
            (View::Ink, column(&[0x1fbe2, down, down, 0x1fbe0], cell)),
            (View::Bit, row(&[across, across], cell)),
            (View::Bit, column(&[down, down], cell)),
        ];
        for (view, (cells, centres)) in fields {
            let rows: Vec<&[u32]> = cells.iter().map(|r| &r[..]).collect();
            let f = Field::new(&rows, cell, view);
            let at = format!("{w}x{h} {view:?} {:X?}", cells);
            assert_eq!(f.regions(false).len(), centres.len() + 1, "{at}");
            for (x2, y2) in centres {
                assert!(
                    !f.inside(x2 / 2, y2 / 2).1,
                    "{at}: the circle at {x2}/2, {y2}/2"
                );
                let r = w.min(h) / 2;
                assert!(
                    f.mirrored((x2, y2), (r, r)),
                    "{at}: the circle at {x2}/2, {y2}/2"
                );
            }
        }
    }
    for (w, h, t) in CELLS {
        let both = |a: u32, b: u32| {
            let (a, b) = (draw(a, w, h, t), draw(b, w, h, t));
            a.pixels()
                .iter()
                .zip(b.pixels())
                .map(|(&p, &q)| p.max(q))
                .collect::<Vec<u8>>()
        };
        assert_eq!(draw(across, w, h, t).pixels(), &both(0x1fbe1, 0x1fbe3)[..]);
        assert_eq!(draw(down, w, h, t).pixels(), &both(0x1fbe0, 0x1fbe2)[..]);
    }
}

// The left and right halves of a white ellipse close one ellipse across
// two cells, fitted to them: it reaches both cells' outer sides and their
// top and bottom rows, it is mirrored about the edge between them, the
// outline runs on across that edge at the top and at the bottom, and the
// stroke is a light line wide in each half.
// covers: text.sprites
#[test]
fn the_half_ellipses_close_one_ellipse_across_two_cells() {
    let (left, right) = (
        code("LEFT HALF WHITE ELLIPSE"),
        code("RIGHT HALF WHITE ELLIPSE"),
    );
    for (cell @ (w, h, _), view) in CELLS.into_iter().flat_map(|c| VIEWS.map(|v| (c, v))) {
        let f = Field::new(&[&[left, right]], cell, view);
        assert_eq!(f.regions(true).len(), 1, "{w}x{h} {view:?}");
        assert_eq!(f.regions(false).len(), 2, "{w}x{h} {view:?}");
        let (x, y) = (2 * w, 3 * h / 2);
        assert!(!f.inside(x, y).1, "{w}x{h} {view:?}");
        assert!(f.mirrored((2 * x, 3 * h), (w, h / 2)), "{w}x{h} {view:?}");
        assert!(
            (h..2 * h).any(|y| f.lit(w, y)),
            "{w}x{h} {view:?}: left side"
        );
        assert!(
            (h..2 * h).any(|y| f.lit(3 * w - 1, y)),
            "{w}x{h} {view:?}: right side"
        );
        assert!((w..3 * w).any(|x| f.lit(x, h)), "{w}x{h} {view:?}: top");
        assert!(
            (w..3 * w).any(|x| f.lit(x, 2 * h - 1)),
            "{w}x{h} {view:?}: bottom"
        );
    }
    for (w, h, t) in CELLS {
        let (a, b) = (draw(left, w, h, t), draw(right, w, h, t));
        for span in [0..h / 2, h / 2..h] {
            if let Err(e) = runs_on(&a, 1, &b, 0, span.clone()) {
                panic!("{w}x{h}: rows {span:?}: {e}");
            }
        }
        let (wf, hf, tf) = (f64::from(w), f64::from(h), f64::from(t));
        let radii = (wf - tf / 2.0, hf / 2.0 - tf / 2.0);
        for (g, x0) in [(&a, 0.0), (&b, wf)] {
            let len = length_in((wf, hf / 2.0), radii, (x0, 0.0), (x0 + wf, hf));
            assert!(even_width(area(g), len, t), "{w}x{h}: {}", area(g) / len);
        }
    }
}
