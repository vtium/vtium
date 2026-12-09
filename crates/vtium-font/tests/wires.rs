//! ADR-1209's slice B, apart from the large type pieces: the ruler
//! segments, schematic symbols, box drawings along the cell's edges,
//! double diagonals, lines with tick marks, half triple dashes, half heavy
//! white squares and ladders of Symbols for Legacy Computing Supplement,
//! and U+1FBBB and U+1FBBC of Symbols for Legacy Computing. Each test reads
//! what a character is from its Unicode 18.0.0 name, as `NAMES` gives it,
//! and checks that the sprite covers what the name says and meets the
//! sprites beside it with no gap where the shape runs on: box drawing's
//! lines at U+2500's and U+2502's rows and columns, a zigzag or a coil
//! continuous across cells, a field of ticks or rungs evenly spaced
//! across cell edges. Each runs at the cells tier 3 draws (11x24, with
//! Cullet Mono's text), the console's 8x16, and a cell whose light line is
//! 2 pixels.

use vtium_font::{Glyph, sprite};

/// The characters this file holds, with their Unicode 18.0.0 names.
#[rustfmt::skip]
const NAMES: [(u32, &str); 51] = [
    (0x1cc05, "LOWER HORIZONTAL RULER SEGMENT"),
    (0x1cc06, "RIGHT VERTICAL RULER SEGMENT"),
    (0x1cc07, "LOWER RIGHT RULER SEGMENT"),
    (0x1cc08, "ANTENNA"),
    (0x1cc09, "HORIZONTAL RESISTOR SEGMENT"),
    (0x1cc0a, "VERTICAL RESISTOR SEGMENT"),
    (0x1cc0b, "LEFT THIRD INDUCTOR"),
    (0x1cc0c, "MIDDLE THIRD INDUCTOR"),
    (0x1cc0d, "RIGHT THIRD INDUCTOR"),
    (0x1cc0e, "LEFT-POINTING DIODE"),
    (0x1cc0f, "RIGHT-POINTING DIODE"),
    (0x1cc10, "NPN TRANSISTOR"),
    (0x1cc11, "PNP TRANSISTOR"),
    (0x1cc12, "RECEPTACLE"),
    (0x1cc13, "HORIZONTAL CAPACITOR"),
    (0x1cc14, "VERTICAL CAPACITOR"),
    (0x1cc15, "LOGIC GATE OR"),
    (0x1cc16, "LOGIC GATE AND"),
    (0x1cc17, "LOGIC GATE INVERTED INPUTS"),
    (0x1cc18, "LOGIC GATE INVERTED OUTPUT"),
    (0x1cc19, "LOGIC GATE BUFFER"),
    (0x1cc1a, "LOGIC GATE BUFFER WITH INVERTED INPUT"),
    (0x1cc1b, "BOX DRAWINGS LIGHT HORIZONTAL AND UPPER RIGHT"),
    (0x1cc1c, "BOX DRAWINGS LIGHT HORIZONTAL AND LOWER RIGHT"),
    (0x1cc1d, "BOX DRAWINGS LIGHT TOP AND UPPER LEFT"),
    (0x1cc1e, "BOX DRAWINGS LIGHT BOTTOM AND LOWER LEFT"),
    (0x1cc1f, "BOX DRAWINGS DOUBLE DIAGONAL UPPER RIGHT TO LOWER LEFT"),
    (0x1cc20, "BOX DRAWINGS DOUBLE DIAGONAL UPPER LEFT TO LOWER RIGHT"),
    (0x1cc84, "VERTICAL LADDER"),
    (0x1cc85, "HORIZONTAL LADDER"),
    (0x1cc90, "VERTICAL LINE WITH FOUR TICK MARKS"),
    (0x1cc91, "HORIZONTAL LINE WITH FOUR TICK MARKS"),
    (0x1ce03, "UPPER HALF HEAVY WHITE SQUARE"),
    (0x1ce04, "LOWER HALF HEAVY WHITE SQUARE"),
    (0x1ce09, "BOX DRAWINGS DOUBLE DIAGONAL LOWER LEFT TO MIDDLE CENTRE TO LOWER RIGHT"),
    (0x1ce0a, "BOX DRAWINGS DOUBLE DIAGONAL UPPER LEFT TO MIDDLE CENTRE TO UPPER RIGHT"),
    (0x1ce0d, "LEFT HALF TRIPLE DASH HORIZONTAL"),
    (0x1ce0e, "RIGHT HALF TRIPLE DASH HORIZONTAL"),
    (0x1ce0f, "HORIZONTAL LINE WITH TICK MARK"),
    (0x1ce10, "LEFT HALF HORIZONTAL LINE WITH THREE TICK MARKS"),
    (0x1ce11, "RIGHT HALF HORIZONTAL LINE WITH THREE TICK MARKS"),
    (0x1ce12, "HORIZONTAL LINE WITH THREE TICK MARKS"),
    (0x1ce13, "LOWER HALF VERTICAL LINE WITH THREE TICK MARKS"),
    (0x1ce14, "UPPER HALF VERTICAL LINE WITH THREE TICK MARKS"),
    (0x1ce15, "VERTICAL LINE WITH THREE TICK MARKS"),
    (0x1ce16, "BOX DRAWINGS LIGHT VERTICAL AND TOP RIGHT"),
    (0x1ce17, "BOX DRAWINGS LIGHT VERTICAL AND BOTTOM RIGHT"),
    (0x1ce18, "BOX DRAWINGS LIGHT VERTICAL AND TOP LEFT"),
    (0x1ce19, "BOX DRAWINGS LIGHT VERTICAL AND BOTTOM LEFT"),
    (0x1fbbb, "VOIDED GREEK CROSS"),
    (0x1fbbc, "RIGHT OPEN SQUARED DOT"),
];

/// The cells the joins are checked in, each with its light line.
const CELLS: [(u32, u32, u32); 3] = [(11, 24, 1), (8, 16, 1), (16, 34, 2)];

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

/// A field of cells side by side and row under row, each a sprite or, for
/// a space, blank: its pixels and size.
struct Field {
    w: u32,
    h: u32,
    px: Vec<u8>,
}

impl Field {
    fn new(rows: &[&[u32]], (w, h, t): (u32, u32, u32)) -> Field {
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0) as u32;
        let (fw, fh) = (cols * w, rows.len() as u32 * h);
        let mut px = vec![0u8; (fw * fh) as usize];
        for (r, row) in rows.iter().enumerate() {
            for (c, &cp) in row.iter().enumerate() {
                if cp == 0x20 {
                    continue;
                }
                let g = draw(cp, w, h, t);
                for y in 0..h {
                    for x in 0..w {
                        let i = ((r as u32 * h + y) * fw + c as u32 * w + x) as usize;
                        px[i] = px[i].max(g.pixels()[(y * w + x) as usize]);
                    }
                }
            }
        }
        Field { w: fw, h: fh, px }
    }

    fn lit(&self, x: u32, y: u32) -> bool {
        x < self.w && y < self.h && self.px[(y * self.w + x) as usize] >= 0x80
    }

    /// How many pieces of ink the field holds, pixels touching at a side
    /// or a corner counting as one piece.
    fn pieces(&self) -> usize {
        let mut seen = vec![false; self.px.len()];
        let mut n = 0;
        for start in 0..self.px.len() {
            if seen[start] || self.px[start] < 0x80 {
                continue;
            }
            n += 1;
            let mut stack = vec![start];
            seen[start] = true;
            while let Some(i) = stack.pop() {
                let (x, y) = ((i as u32 % self.w) as i64, (i as u32 / self.w) as i64);
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let (nx, ny) = (x + dx, y + dy);
                        if nx < 0 || ny < 0 || nx >= self.w as i64 || ny >= self.h as i64 {
                            continue;
                        }
                        let j = (ny as u32 * self.w + nx as u32) as usize;
                        if !seen[j] && self.px[j] >= 0x80 {
                            seen[j] = true;
                            stack.push(j);
                        }
                    }
                }
            }
        }
        n
    }
}

fn lit(g: &Glyph, x: u32, y: u32) -> bool {
    g.pixels()[(y * g.width() + x) as usize] >= 0x80
}

/// The rows lit in column `x`.
fn column(g: &Glyph, x: u32) -> Vec<u32> {
    (0..g.height()).filter(|&y| lit(g, x, y)).collect()
}

/// The columns lit in row `y`.
fn row(g: &Glyph, y: u32) -> Vec<u32> {
    (0..g.width()).filter(|&x| lit(g, x, y)).collect()
}

/// U+2500's rows and U+2502's columns in the cell.
fn wire_rows(w: u32, h: u32, t: u32) -> (Vec<u32>, Vec<u32>) {
    (
        column(&draw(0x2500, w, h, t), 0),
        row(&draw(0x2502, w, h, t), 0),
    )
}

/// A character's name, and the pixels lit along its left and right
/// columns and its top and bottom rows.
type Edges = (&'static str, Vec<u32>, Vec<u32>, Vec<u32>, Vec<u32>);

/// Where each run of `true` starts along `0..len`.
fn starts(len: u32, on: impl Fn(u32) -> bool) -> Vec<u32> {
    (0..len)
        .filter(|&i| on(i) && (i == 0 || !on(i - 1)))
        .collect()
}

/// Whether the gaps between `places` differ by at most a pixel.
fn even(places: &[u32]) -> bool {
    let gaps: Vec<u32> = places.windows(2).map(|p| p[1] - p[0]).collect();
    match (gaps.iter().min(), gaps.iter().max()) {
        (Some(lo), Some(hi)) => hi - lo <= 1,
        _ => true,
    }
}

// Every character this file holds is a sprite, and draws ink in every
// cell from 4x8 to 32x64 and nothing past the cell; the pictures beside
// the ranges stay with the face.
// covers: text.sprites
#[test]
fn each_character_is_a_sprite_with_ink_in_every_cell() {
    for (cp, name) in NAMES {
        let c = char::from_u32(cp).expect("a char");
        assert!(sprite::has(c), "U+{cp:04X} {name}");
        for h in 1..=64 {
            for w in 1..=32 {
                let g = draw(cp, w, h, 1 + h / 24);
                if w >= 4 && h >= 8 {
                    assert!(
                        g.pixels().iter().any(|&p| p != 0),
                        "U+{cp:04X} {name} at {w}x{h} is blank"
                    );
                }
            }
        }
    }
    // the pictures beside the ranges stay with the face: the stick figure
    // before the rulers, the striped triangle before the ladders, the
    // white lower left pointer after them, the fish after the tick marks,
    // the explosion before the half squares, the heavy white square
    // containing a black very small square after them, the funnel before
    // the double diagonals, the half ellipses after them, which slice C
    // draws, and the right half folder before U+1FBBB
    for cp in [
        0x1cc04, 0x1cc83, 0x1cc86, 0x1cc92, 0x1ce02, 0x1ce05, 0x1ce08, 0x1ce0b, 0x1ce0c, 0x1fbba,
    ] {
        assert!(
            !sprite::has(char::from_u32(cp).expect("a char")),
            "U+{cp:04X}"
        );
    }
}

// The rulers run along the lower quarter of a row and down the right
// quarter of a column. A row of horizontal segments is one line with a
// tick a cell apart, a column of vertical ones likewise, and the lower
// right segment turns the corner: its line meets the horizontal ruler on
// its left and the vertical ruler above it on the same rows and columns.
// covers: text.sprites
#[test]
fn rulers_run_on_and_turn_the_corner() {
    let (across, down, corner) = (
        code("LOWER HORIZONTAL RULER SEGMENT"),
        code("RIGHT VERTICAL RULER SEGMENT"),
        code("LOWER RIGHT RULER SEGMENT"),
    );
    for cell @ (w, h, t) in CELLS {
        let f = Field::new(&[&[0x20, 0x20, down], &[across, across, corner]], cell);
        assert_eq!(f.pieces(), 1, "{w}x{h}");
        let a = draw(across, w, h, t);
        // the line: a light line wide, in the lower quarter, across the
        // whole cell
        let line: Vec<u32> = (0..h).filter(|&y| row(&a, y).len() == w as usize).collect();
        assert_eq!(line.len() as u32, t, "{w}x{h}");
        assert!(line[0] * 4 >= h * 2 && line[0] * 4 <= h * 4, "{w}x{h}");
        let ticks = starts(3 * w, |x| {
            (h..2 * h).filter(|&y| f.lit(x, y)).count() as u32 > t
        });
        assert_eq!(ticks.len(), 3, "{w}x{h} ticks {ticks:?}");
        assert!(ticks.windows(2).all(|p| p[1] - p[0] == w), "{w}x{h}");
        let c = draw(corner, w, h, t);
        assert_eq!(column(&a, w - 1), column(&c, 0), "{w}x{h}");
        let d = draw(down, w, h, t);
        assert_eq!(row(&d, h - 1), row(&c, 0), "{w}x{h}");
        assert_eq!(row(&d, 0), row(&d, h - 1), "{w}x{h}");
    }
}

// A resistor between two box-drawing wires connects: a wire, two
// horizontal segments and a wire are one piece of ink, as are two
// vertical segments between two vertical wires, and each segment's
// zigzag goes out to both sides of the line. Each segment's ends hold the
// wire's line, so a wire meets either end.
// covers: text.sprites
#[test]
fn a_resistor_between_wires_connects() {
    let (r, v) = (
        code("HORIZONTAL RESISTOR SEGMENT"),
        code("VERTICAL RESISTOR SEGMENT"),
    );
    for cell @ (w, h, t) in CELLS {
        let (rows, cols) = wire_rows(w, h, t);
        let f = Field::new(&[&[0x2500, r, r, 0x2500]], cell);
        assert_eq!(f.pieces(), 1, "{w}x{h}");
        let g = draw(r, w, h, t);
        for x in [0, w - 1] {
            assert!(rows.iter().all(|y| column(&g, x).contains(y)), "{w}x{h}");
        }
        let (above, below) = (rows[0], rows[rows.len() - 1]);
        assert!(
            (0..above).any(|y| !row(&g, y).is_empty()),
            "{w}x{h}: nothing above"
        );
        assert!(
            (below + 1..h).any(|y| !row(&g, y).is_empty()),
            "{w}x{h}: nothing below"
        );
        let f = Field::new(&[&[0x2502], &[v], &[v], &[0x2502]], cell);
        assert_eq!(f.pieces(), 1, "{w}x{h}");
        let g = draw(v, w, h, t);
        for y in [0, h - 1] {
            assert!(cols.iter().all(|x| row(&g, y).contains(x)), "{w}x{h}");
        }
    }
}

// An inductor's three thirds draw one coil with three arches between two
// wires: the wires and the thirds are one piece of ink, each third meets
// the next on the same pixels, and the coil rises off the wire's line in
// three arches.
// covers: text.sprites
#[test]
fn an_inductors_thirds_make_one_coil() {
    let thirds = [
        code("LEFT THIRD INDUCTOR"),
        code("MIDDLE THIRD INDUCTOR"),
        code("RIGHT THIRD INDUCTOR"),
    ];
    for cell @ (w, h, t) in CELLS {
        let f = Field::new(&[&[0x2500, thirds[0], thirds[1], thirds[2], 0x2500]], cell);
        assert_eq!(f.pieces(), 1, "{w}x{h}");
        for pair in thirds.windows(2) {
            let (a, b) = (draw(pair[0], w, h, t), draw(pair[1], w, h, t));
            let (ea, eb) = (column(&a, w - 1), column(&b, 0));
            // the curve crosses the edge between the two cells, so each
            // side's pixels lie within a pixel of the other's
            for y in ea.iter().chain(eb.iter()) {
                assert!(
                    ea.iter()
                        .chain(eb.iter())
                        .filter(|&&z| z.abs_diff(*y) <= 1)
                        .count()
                        >= 2,
                    "{w}x{h} U+{:04X} at row {y}",
                    pair[0]
                );
            }
        }
        // the arches: where the coil stands clear of the wire's line by
        // two light lines, three runs of columns
        let (rows, _) = wire_rows(w, h, t);
        let clear = rows[0].saturating_sub(2 * t);
        let arches = starts(5 * w, |x| (0..clear).any(|y| f.lit(x, y)));
        assert_eq!(arches.len(), 3, "{w}x{h} {arches:?}");
        assert!(arches.iter().all(|&x| x >= w && x < 4 * w), "{w}x{h}");
    }
}

/// A large cell, where a diode's triangle and a transistor's arrow are
/// big enough for their shapes to show which way they point; at the cells
/// tier 3 and the console draw, each is a few pixels.
const LARGE: (u32, u32, u32) = (48, 96, 4);

// A diode sits on a wire through the cell, and a wire on each side meets
// it as one piece of ink. Its triangle narrows towards the way its name
// points: just inside its back, where it stands tallest, it is taller
// than just inside its point.
// covers: text.sprites
#[test]
fn a_diode_points_its_way_on_the_wire() {
    for (name, right) in [
        ("RIGHT-POINTING DIODE", true),
        ("LEFT-POINTING DIODE", false),
    ] {
        let cp = code(name);
        for cell @ (w, h, _) in CELLS.into_iter().chain([LARGE]) {
            let f = Field::new(&[&[0x2500, cp, 0x2500]], cell);
            assert_eq!(f.pieces(), 1, "{name} {w}x{h}");
        }
        let (w, h, t) = LARGE;
        let g = draw(cp, w, h, t);
        let extent = |x: u32| {
            let ys = column(&g, x);
            ys.last().map_or(0, |last| last - ys[0])
        };
        let full = (0..w).map(extent).max().unwrap();
        let ends: Vec<u32> = (0..w).filter(|&x| extent(x) + 2 >= full).collect();
        let (first, last) = (ends[0], ends[ends.len() - 1]);
        let inner: Vec<u32> = (first..last).filter(|&x| extent(x) + 2 < full).collect();
        let (a, b) = (extent(inner[0]), extent(inner[inner.len() - 1]));
        if right {
            assert!(a > b, "{name}: {a} then {b}");
        } else {
            assert!(a < b, "{name}: {a} then {b}");
        }
    }
}

// A transistor's base meets a wire from the left, and its collector and
// emitter meet vertical wires above and below, all one piece of ink. The
// emitter's arrow points out from the plate on NPN, down the emitter, so
// its head tapers down from its widest row, its back, and in on PNP, so it
// tapers up.
// covers: text.sprites
#[test]
fn a_transistor_meets_three_wires() {
    for name in ["NPN TRANSISTOR", "PNP TRANSISTOR"] {
        let cp = code(name);
        for cell @ (w, h, _) in CELLS.into_iter().chain([LARGE]) {
            let f = Field::new(&[&[0x20, 0x2502], &[0x2500, cp], &[0x20, 0x2502]], cell);
            assert_eq!(f.pieces(), 1, "{name} {w}x{h}");
        }
        let (w, h, t) = LARGE;
        let g = draw(cp, w, h, t);
        let plate = (0..w)
            .take_while(|&x| column(&g, x).len() as u32 >= h / 2)
            .count() as u32;
        assert!(plate >= 1, "{name}: no plate on the left edge");
        // how much wider than the emitter, where it leaves the cell, each
        // row below the middle is: the head's widest row is its back, and
        // its point tapers away from it, so the head's weight lies below
        // its widest row when it points down the emitter and above it
        // when it points back up
        let width = |y: u32| row(&g, y).iter().filter(|&&x| x >= plate).count() as f64;
        let stem = width(h - 1);
        let excess = |y: u32| (width(y) - stem).max(0.0);
        let widest = (h / 2..h).max_by_key(|&y| width(y) as u32).unwrap();
        let mass: f64 = (h / 2..h).map(excess).sum();
        let centre = (h / 2..h).map(|y| f64::from(y) * excess(y)).sum::<f64>() / mass;
        if name.starts_with("NPN") {
            assert!(
                centre > f64::from(widest),
                "{name}: {centre} against {widest}"
            );
        } else {
            assert!(
                centre < f64::from(widest),
                "{name}: {centre} against {widest}"
            );
        }
    }
}

// The receptacle takes a wire from the right and opens into jaws on the
// left; the antenna's mast stands on a vertical wire below it, its arms
// spread to both sides above.
// covers: text.sprites
#[test]
fn the_receptacle_and_the_antenna_meet_their_wires() {
    for cell @ (w, h, t) in CELLS {
        let rec = code("RECEPTACLE");
        assert_eq!(Field::new(&[&[rec, 0x2500]], cell).pieces(), 1, "{w}x{h}");
        let g = draw(rec, w, h, t);
        let (rows, _) = wire_rows(w, h, t);
        // open on the left: no ink on the wire's rows in the left quarter
        for y in &rows {
            assert!(row(&g, *y).iter().all(|&x| x >= w / 4), "{w}x{h}");
        }
        let left = |y: u32| row(&g, y).iter().any(|&x| x < w / 2);
        assert!(
            (0..rows[0]).any(left) && (rows[0] + t..h).any(left),
            "{w}x{h}"
        );
        let ant = code("ANTENNA");
        assert_eq!(
            Field::new(&[&[ant], &[0x2502]], cell).pieces(),
            1,
            "{w}x{h}"
        );
        let g = draw(ant, w, h, t);
        let top: Vec<u32> = (0..h / 4).flat_map(|y| row(&g, y)).collect();
        assert!(top.iter().any(|&x| x < w / 3), "{w}x{h}");
        assert!(top.iter().any(|&x| x >= w - w / 3), "{w}x{h}");
    }
}

// A capacitor's two plates do not touch: on its own its ink is two
// pieces, a plate and its lead each, and between two wires, across or
// down, still two, each holding one wire.
// covers: text.sprites
#[test]
fn a_capacitor_keeps_its_plates_apart() {
    for cell @ (w, h, _) in CELLS {
        let across = code("HORIZONTAL CAPACITOR");
        assert_eq!(Field::new(&[&[across]], cell).pieces(), 2, "{w}x{h}");
        let f = Field::new(&[&[0x2500, across, 0x2500]], cell);
        assert_eq!(f.pieces(), 2, "{w}x{h}");
        let down = code("VERTICAL CAPACITOR");
        assert_eq!(Field::new(&[&[down]], cell).pieces(), 2, "{w}x{h}");
        let f = Field::new(&[&[0x2502], &[down], &[0x2502]], cell);
        assert_eq!(f.pieces(), 2, "{w}x{h}");
    }
}

// A gate wired up is one piece of ink: a wire into each gate and out of
// it, the inverted inputs before the or and the and, with wires from
// above and below, and the inverted output after them, and each buffer
// between two wires.
// covers: text.sprites
#[test]
fn gates_wire_up_as_one_piece() {
    let inputs = code("LOGIC GATE INVERTED INPUTS");
    let output = code("LOGIC GATE INVERTED OUTPUT");
    for cell @ (w, h, _) in CELLS {
        for name in ["LOGIC GATE OR", "LOGIC GATE AND"] {
            let gate = code(name);
            let f = Field::new(&[&[0x2500, gate, 0x2500]], cell);
            assert_eq!(f.pieces(), 1, "{name} {w}x{h}");
            let f = Field::new(
                &[
                    &[0x2502, 0x20, 0x20],
                    &[inputs, gate, output, 0x2500],
                    &[0x2502, 0x20, 0x20],
                ],
                cell,
            );
            assert_eq!(f.pieces(), 1, "{name} {w}x{h} inverted");
        }
        for name in ["LOGIC GATE BUFFER", "LOGIC GATE BUFFER WITH INVERTED INPUT"] {
            let f = Field::new(&[&[0x2500, code(name), 0x2500]], cell);
            assert_eq!(f.pieces(), 1, "{name} {w}x{h}");
        }
    }
}

// The box drawings along the edges meet U+2500 and U+2502 at the cell's
// edges on the same rows and columns, and their edge lines lie along the
// edges their names give: the right edge's upper or lower half, the whole
// top or bottom edge with the left edge's upper or lower half, or the top
// or bottom edge's right or left half. Two of them side by side join
// along the top or bottom edge.
// covers: text.sprites
#[test]
fn edge_box_drawings_meet_the_light_lines() {
    for (w, h, t) in CELLS {
        let (rows, cols) = wire_rows(w, h, t);
        let full_cols: Vec<u32> = (0..w).collect();
        let upper: Vec<u32> = (0..=rows[rows.len() - 1]).collect();
        let lower: Vec<u32> = (rows[0]..h).collect();
        let edge =
            |y: u32| -> Vec<u32> { (0..t).map(|i| if y == 0 { i } else { h - t + i }).collect() };
        // (name, left column, right column, top row, bottom row)
        let cases: [Edges; 8] = [
            (
                "BOX DRAWINGS LIGHT HORIZONTAL AND UPPER RIGHT",
                rows.clone(),
                upper.clone(),
                (w - t..w).collect(),
                vec![],
            ),
            (
                "BOX DRAWINGS LIGHT HORIZONTAL AND LOWER RIGHT",
                rows.clone(),
                lower.clone(),
                vec![],
                (w - t..w).collect(),
            ),
            (
                "BOX DRAWINGS LIGHT TOP AND UPPER LEFT",
                upper.clone(),
                edge(0),
                full_cols.clone(),
                vec![],
            ),
            (
                "BOX DRAWINGS LIGHT BOTTOM AND LOWER LEFT",
                lower.clone(),
                edge(h - 1),
                vec![],
                full_cols.clone(),
            ),
            (
                "BOX DRAWINGS LIGHT VERTICAL AND TOP RIGHT",
                vec![],
                edge(0),
                (cols[0]..w).collect(),
                cols.clone(),
            ),
            (
                "BOX DRAWINGS LIGHT VERTICAL AND BOTTOM RIGHT",
                vec![],
                edge(h - 1),
                cols.clone(),
                (cols[0]..w).collect(),
            ),
            (
                "BOX DRAWINGS LIGHT VERTICAL AND TOP LEFT",
                edge(0),
                vec![],
                (0..=cols[cols.len() - 1]).collect(),
                cols.clone(),
            ),
            (
                "BOX DRAWINGS LIGHT VERTICAL AND BOTTOM LEFT",
                edge(h - 1),
                vec![],
                cols.clone(),
                (0..=cols[cols.len() - 1]).collect(),
            ),
        ];
        for (name, left, right, top, bottom) in cases {
            let g = draw(code(name), w, h, t);
            assert_eq!(column(&g, 0), left, "{name} {w}x{h} left");
            assert_eq!(column(&g, w - 1), right, "{name} {w}x{h} right");
            assert_eq!(row(&g, 0), top, "{name} {w}x{h} top");
            assert_eq!(row(&g, h - 1), bottom, "{name} {w}x{h} bottom");
        }
        // the top right and top left corners close a box's top along the
        // edge, over U+2502s that carry its sides down
        let (tr, tl) = (
            code("BOX DRAWINGS LIGHT VERTICAL AND TOP RIGHT"),
            code("BOX DRAWINGS LIGHT VERTICAL AND TOP LEFT"),
        );
        let f = Field::new(&[&[tr, tl], &[0x2502, 0x2502]], (w, h, t));
        assert_eq!(f.pieces(), 1, "{w}x{h}");
        // a wire steps up the shared edge of the horizontal and upper
        // right and the top and upper left, and runs on along the top
        let f = Field::new(
            &[&[
                0x2500,
                code("BOX DRAWINGS LIGHT HORIZONTAL AND UPPER RIGHT"),
                code("BOX DRAWINGS LIGHT TOP AND UPPER LEFT"),
                tl,
            ]],
            (w, h, t),
        );
        assert_eq!(f.pieces(), 1, "{w}x{h}");
    }
}

/// The runs of lit pixels along row `y` of `g`.
fn row_runs(g: &Glyph, y: u32) -> usize {
    starts(g.width(), |x| lit(g, x, y)).len()
}

// A double diagonal is two lines, a light line apart: across each row
// well inside the cell, two runs of ink. The straight ones and the ones
// that turn at the middle meet across rows on the same columns, so a
// column of them zigzags with no break: upper right to lower left over
// upper left to lower right, and the turn up over the turn down, which
// close a diamond. Each
// half of a turning one is the matching half of a straight one.
// covers: text.sprites
#[test]
fn double_diagonals_meet_across_rows() {
    let rising = code("BOX DRAWINGS DOUBLE DIAGONAL UPPER RIGHT TO LOWER LEFT");
    let falling = code("BOX DRAWINGS DOUBLE DIAGONAL UPPER LEFT TO LOWER RIGHT");
    let up = code("BOX DRAWINGS DOUBLE DIAGONAL LOWER LEFT TO MIDDLE CENTRE TO LOWER RIGHT");
    let down = code("BOX DRAWINGS DOUBLE DIAGONAL UPPER LEFT TO MIDDLE CENTRE TO UPPER RIGHT");
    for (w, h, t) in CELLS {
        for cp in [rising, falling] {
            let g = draw(cp, w, h, t);
            for y in h / 4..h - h / 4 {
                assert_eq!(row_runs(&g, y), 2, "U+{cp:04X} {w}x{h} row {y}");
            }
        }
        for (a, b) in [(rising, falling), (falling, rising), (up, down)] {
            let (ga, gb) = (draw(a, w, h, t), draw(b, w, h, t));
            assert_eq!(
                row(&ga, h - 1),
                row(&gb, 0),
                "U+{a:04X} over U+{b:04X} {w}x{h}"
            );
            assert!(!row(&ga, h - 1).is_empty(), "U+{a:04X} {w}x{h}");
        }
        // the halves, away from the middle column the turn shares
        for (turn, left, right) in [(up, rising, falling), (down, falling, rising)] {
            let (g, l, r) = (
                draw(turn, w, h, t),
                draw(left, w, h, t),
                draw(right, w, h, t),
            );
            for y in 0..h {
                for x in 0..w {
                    let want = if 2 * x + 2 < w {
                        lit(&l, x, y)
                    } else if 2 * x > w + 2 {
                        lit(&r, x, y)
                    } else {
                        continue;
                    };
                    assert_eq!(lit(&g, x, y), want, "U+{turn:04X} {w}x{h} at {x},{y}");
                }
            }
        }
    }
}

// Ticks keep their spacing from cell to cell: a row of three lines with
// four tick marks has twelve evenly spaced ticks, three lines with three
// tick marks nine, and the left half beside the right half three; each
// line is U+2500's or U+2502's, so it meets the light lines at its ends.
// The single tick mark is below the line, and the halves' ticks below it
// or left of it.
// covers: text.sprites
#[test]
fn tick_marks_keep_their_spacing() {
    for cell @ (w, h, t) in CELLS {
        let (rows, cols) = wire_rows(w, h, t);
        let across: [(&[&str], usize); 4] = [
            (&["HORIZONTAL LINE WITH FOUR TICK MARKS"; 3], 12),
            (&["HORIZONTAL LINE WITH THREE TICK MARKS"; 3], 9),
            (&["HORIZONTAL LINE WITH TICK MARK"; 3], 3),
            (
                &[
                    "LEFT HALF HORIZONTAL LINE WITH THREE TICK MARKS",
                    "RIGHT HALF HORIZONTAL LINE WITH THREE TICK MARKS",
                ],
                3,
            ),
        ];
        for (names, count) in across {
            let mut cps: Vec<u32> = vec![0x2500];
            cps.extend(names.iter().map(|n| code(n)));
            cps.push(0x2500);
            let f = Field::new(&[&cps], cell);
            assert_eq!(f.pieces(), 1, "{names:?} {w}x{h}");
            let below = rows[rows.len() - 1] + 1;
            let ticks = starts(f.w, |x| f.lit(x, below));
            assert_eq!(ticks.len(), count, "{names:?} {w}x{h} {ticks:?}");
            assert!(even(&ticks), "{names:?} {w}x{h} {ticks:?}");
            for n in names {
                let g = draw(code(n), w, h, t);
                for x in [0, w - 1] {
                    assert!(
                        rows.iter().all(|y| column(&g, x).contains(y)),
                        "{n} {w}x{h}"
                    );
                }
                let above = rows[0].checked_sub(1).map(|y| row(&g, y));
                let crossing = n.contains("FOUR");
                assert_eq!(
                    above.is_some_and(|r| !r.is_empty()),
                    crossing,
                    "{n} {w}x{h}"
                );
            }
        }
        let down: [(&[&str], usize); 3] = [
            (&["VERTICAL LINE WITH FOUR TICK MARKS"; 3], 12),
            (&["VERTICAL LINE WITH THREE TICK MARKS"; 3], 9),
            (
                &[
                    "UPPER HALF VERTICAL LINE WITH THREE TICK MARKS",
                    "LOWER HALF VERTICAL LINE WITH THREE TICK MARKS",
                ],
                3,
            ),
        ];
        for (names, count) in down {
            let mut rows_of: Vec<[u32; 1]> = vec![[0x2502]];
            rows_of.extend(names.iter().map(|n| [code(n)]));
            rows_of.push([0x2502]);
            let refs: Vec<&[u32]> = rows_of.iter().map(|r| r.as_slice()).collect();
            let f = Field::new(&refs, cell);
            assert_eq!(f.pieces(), 1, "{names:?} {w}x{h}");
            let left = cols[0] - 1;
            let ticks = starts(f.h, |y| f.lit(left, y));
            assert_eq!(ticks.len(), count, "{names:?} {w}x{h} {ticks:?}");
            assert!(even(&ticks), "{names:?} {w}x{h} {ticks:?}");
            for n in names {
                let g = draw(code(n), w, h, t);
                for y in [0, h - 1] {
                    assert!(cols.iter().all(|x| row(&g, y).contains(x)), "{n} {w}x{h}");
                }
                let right = column(&g, cols[cols.len() - 1] + 1);
                assert_eq!(!right.is_empty(), n.contains("FOUR"), "{n} {w}x{h}");
            }
        }
    }
}

// The half triple dashes draw U+2504's three dashes across two cells: on
// U+2500's rows, three dashes within a pixel of one length, the middle one
// across the edge between the halves, with half a gap at each end.
// covers: text.sprites
#[test]
fn half_triple_dashes_make_three_dashes() {
    for cell @ (w, h, t) in CELLS {
        let (rows, _) = wire_rows(w, h, t);
        let f = Field::new(
            &[&[
                code("LEFT HALF TRIPLE DASH HORIZONTAL"),
                code("RIGHT HALF TRIPLE DASH HORIZONTAL"),
            ]],
            cell,
        );
        let mut runs: Vec<(u32, u32)> = Vec::new();
        for x in 0..f.w {
            if f.lit(x, rows[0]) {
                match runs.last_mut() {
                    Some((_, end)) if *end == x => *end += 1,
                    _ => runs.push((x, x + 1)),
                }
            }
        }
        assert_eq!(runs.len(), 3, "{w}x{h} {runs:?}");
        let lens: Vec<u32> = runs.iter().map(|&(a, b)| b - a).collect();
        assert!(
            even(&[0, lens[0], lens[0] + lens[1].min(lens[2])]),
            "{w}x{h} {lens:?}"
        );
        assert!(
            runs[1].0 < w && runs[1].1 > w,
            "{w}x{h}: the middle dash {runs:?}"
        );
        for y in 0..f.h {
            let on = (0..f.w).any(|x| f.lit(x, y));
            assert_eq!(on, rows.contains(&y), "{w}x{h} row {y}");
        }
    }
}

// The half heavy white squares make one square across two rows: its
// outline is one piece round a hole, as wide as it is tall within a
// pixel, centred on the edge between the rows.
// covers: text.sprites
#[test]
fn half_squares_make_one_square() {
    for cell @ (w, h, _) in CELLS {
        let f = Field::new(
            &[
                &[code("UPPER HALF HEAVY WHITE SQUARE")],
                &[code("LOWER HALF HEAVY WHITE SQUARE")],
            ],
            cell,
        );
        assert_eq!(f.pieces(), 1, "{w}x{h}");
        let ys: Vec<u32> = (0..f.h)
            .filter(|&y| (0..f.w).any(|x| f.lit(x, y)))
            .collect();
        let xs: Vec<u32> = (0..f.w)
            .filter(|&x| (0..f.h).any(|y| f.lit(x, y)))
            .collect();
        let (top, bottom) = (ys[0], ys[ys.len() - 1] + 1);
        let (left, right) = (xs[0], xs[xs.len() - 1] + 1);
        assert!((bottom - top).abs_diff(right - left) <= 1, "{w}x{h}");
        assert!((top + bottom).abs_diff(2 * h) <= 1, "{w}x{h}");
        // the hole: the middle of the square is clear
        assert!(!f.lit((left + right) / 2, h), "{w}x{h}");
    }
}

// Ladders stack along their rails: a column of vertical ladders has two
// rails unbroken from top to bottom and rungs evenly spaced across the
// cell edges, about as far apart as the rails; a row of horizontal
// ladders the same across.
// covers: text.sprites
#[test]
fn ladders_stack_along_their_rails() {
    for cell @ (w, h, _) in CELLS {
        let v = code("VERTICAL LADDER");
        let f = Field::new(&[&[v], &[v], &[v]], cell);
        let rails: Vec<u32> = (0..f.w)
            .filter(|&x| (0..f.h).all(|y| f.lit(x, y)))
            .collect();
        assert_eq!(starts(f.w, |x| rails.contains(&x)).len(), 2, "{w}x{h}");
        let mid = (rails[0] + rails[rails.len() - 1]) / 2;
        let rungs = starts(f.h, |y| f.lit(mid, y));
        assert!(even(&rungs), "{w}x{h} {rungs:?}");
        let apart = rails[rails.len() - 1] - rails[0];
        let spacing = rungs[1] - rungs[0];
        assert!(spacing.abs_diff(apart) * 3 <= apart.max(3), "{w}x{h}");
        let hz = code("HORIZONTAL LADDER");
        let f = Field::new(&[&[hz, hz, hz]], cell);
        let rails: Vec<u32> = (0..f.h)
            .filter(|&y| (0..f.w).all(|x| f.lit(x, y)))
            .collect();
        assert_eq!(starts(f.h, |y| rails.contains(&y)).len(), 2, "{w}x{h}");
        let mid = (rails[0] + rails[rails.len() - 1]) / 2;
        let rungs = starts(f.w, |x| f.lit(x, mid));
        assert!(rungs.len() >= 3 && even(&rungs), "{w}x{h} {rungs:?}");
    }
}

// The voided Greek cross is the outline of a cross whose arms run to the
// edges as double lines: the outline U+256C draws, meeting U+2550 and
// U+2551 at every edge. The right open squared dot is a frame of one
// eighth blocks open on its right, whose top and bottom meet U+1FB80's
// upper and lower one eighth blocks beside it, with a dot inside.
// covers: text.sprites
#[test]
fn the_voided_cross_and_the_open_squared_dot() {
    for (w, h, t) in CELLS {
        let cross = draw(code("VOIDED GREEK CROSS"), w, h, t);
        assert_eq!(cross.pixels(), draw(0x256c, w, h, t).pixels(), "{w}x{h}");
        let dot = draw(code("RIGHT OPEN SQUARED DOT"), w, h, t);
        let beside = draw(0x1fb80, w, h, t);
        assert_eq!(column(&dot, w - 1), column(&beside, 0), "{w}x{h}");
        let left = column(&draw(0x258f, w, h, t), 0);
        assert_eq!(column(&dot, 0), left, "{w}x{h}");
        // the dot, clear of the frame, in the middle rows
        let inside: Vec<u32> = (h / 4..h - h / 4)
            .filter(|&y| row(&dot, y).iter().any(|&x| x > w / 4))
            .collect();
        assert!(!inside.is_empty(), "{w}x{h}");
    }
}
