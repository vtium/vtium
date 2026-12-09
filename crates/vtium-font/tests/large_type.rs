//! ADR-1209's slice B: the large type pieces of Symbols for Legacy
//! Computing Supplement, U+1CE1A-U+1CE50, which build letters several
//! cells tall. The model is written from the pieces' Unicode 18.0.0 names
//! and the geometry ADR-1209 D3 sets, apart from `src/sprite/large_type.rs`:
//! a stem runs down the middle quarter of the cell, from 3/8 of its width
//! to 5/8, and the cell's height is cut into five parts, numbered from the
//! top as STEM-2345 numbers them, each edge at k/5 of the height rounded. A
//! bar fills part 3, a diagonal meets a side in part 2 or part 4, and a
//! stroke that leaves the cell leaves it at one of those places, so every
//! piece meets the piece beside it stroke for stroke.
//!
//! Each piece is checked against the places on its four edges that its
//! name gives it, at every cell from 6x10 to 32x64, and letters built from
//! the pieces are checked whole: one piece of ink, every stroke that
//! leaves a cell met by the cell beside it, at the cells tier 3 draws
//! (11x24) and the console's 8x16, and in a cell whose light line is 2.

use vtium_font::{Glyph, sprite};

/// The pieces with their Unicode 18.0.0 names, and where each meets the
/// edges of its cell, top, right, bottom and left: `S` where a stem
/// leaves, digits for the parts of the height a stroke covers on a side,
/// a space between two strokes, and `-` for none.
#[rustfmt::skip]
const PIECES: [(u32, &str, [&str; 4]); 55] = [
    (0x1ce1a, "UPPER LEFT ARC", ["-", "3", "S", "-"]),
    (0x1ce1b, "UPPER LEFT CORNER", ["-", "3", "S", "-"]),
    (0x1ce1c, "UPPER TERMINAL", ["-", "-", "S", "-"]),
    (0x1ce1d, "UPPER LEFT CROTCH", ["-", "4", "S", "-"]),
    (0x1ce1e, "LEFT ARM", ["-", "3", "-", "-"]),
    (0x1ce1f, "CROSSBAR", ["-", "3", "-", "3"]),
    (0x1ce20, "CROSSBAR WITH LOWER STEM", ["-", "3", "S", "3"]),
    (0x1ce21, "UPPER HALF VERTEX OF M", ["-", "4", "S", "4"]),
    (0x1ce22, "DIAGONAL LOWER LEFT", ["-", "-", "S", "4"]),
    (0x1ce23, "SHORT UPPER TERMINAL", ["-", "-", "S", "-"]),
    (0x1ce24, "UPPER RIGHT ARC", ["-", "-", "S", "3"]),
    (0x1ce25, "RIGHT ARM", ["-", "-", "-", "3"]),
    (0x1ce26, "UPPER RIGHT CROTCH", ["-", "-", "S", "4"]),
    (0x1ce27, "UPPER RIGHT CORNER", ["-", "-", "S", "3"]),
    (0x1ce28, "STEM WITH RIGHT CROSSBAR", ["S", "3", "S", "-"]),
    (0x1ce29, "STEM", ["S", "-", "S", "-"]),
    (0x1ce2a, "DIAGONAL UPPER RIGHT AND LOWER RIGHT", ["S", "2 4", "S", "-"]),
    (0x1ce2b, "DIAGONAL UPPER RIGHT", ["S", "2", "-", "-"]),
    (0x1ce2c, "DIAGONAL LOWER RIGHT", ["-", "4", "S", "-"]),
    (0x1ce2d, "SHORT LOWER TERMINAL", ["S", "-", "-", "-"]),
    (0x1ce2e, "LOWER LEFT AND UPPER LEFT ARC", ["S", "3", "S", "-"]),
    (0x1ce2f, "CENTRE OF K", ["-", "2 4", "-", "3"]),
    (0x1ce30, "LOWER HALF VERTEX OF M", ["S", "-", "-", "-"]),
    (0x1ce31, "UPPER HALF VERTEX OF W", ["-", "-", "S", "-"]),
    (0x1ce32, "CENTRE OF X", ["-", "2 4", "-", "2 4"]),
    (0x1ce33, "CENTRE OF Y", ["-", "2", "S", "2"]),
    (0x1ce34, "CENTRE OF Z WITH CROSSBAR", ["-", "23", "-", "34"]),
    (0x1ce35, "RAISED UPPER LEFT ARC", ["-", "2", "S", "-"]),
    (0x1ce36, "STEM WITH LEFT CROSSBAR", ["S", "-", "S", "3"]),
    (0x1ce37, "LOWER RIGHT AND UPPER RIGHT ARC", ["S", "-", "S", "3"]),
    (0x1ce38, "DIAGONAL UPPER LEFT AND LOWER LEFT", ["S", "-", "S", "2 4"]),
    (0x1ce39, "STEM WITH LEFT JOINT", ["S", "-", "S", "2"]),
    (0x1ce3a, "STEM WITH CROSSBAR", ["S", "3", "S", "3"]),
    (0x1ce3b, "DIAGONAL UPPER LEFT", ["S", "-", "-", "2"]),
    (0x1ce3c, "LOWER TERMINAL", ["S", "-", "-", "-"]),
    (0x1ce3d, "LOWER LEFT CORNER", ["S", "3", "-", "-"]),
    (0x1ce3e, "LOWER LEFT ARC", ["S", "3", "-", "-"]),
    (0x1ce3f, "LOWER LEFT CROTCH", ["S", "2", "-", "-"]),
    (0x1ce40, "CROSSBAR WITH UPPER STEM", ["S", "3", "-", "3"]),
    (0x1ce41, "VERTEX OF V", ["-", "2", "-", "2"]),
    (0x1ce42, "LOWER HALF VERTEX OF W", ["S", "2", "-", "2"]),
    (0x1ce43, "LOWER RIGHT ARC", ["S", "-", "-", "3"]),
    (0x1ce44, "LOWER RIGHT CORNER", ["S", "-", "-", "3"]),
    (0x1ce45, "LOWER RIGHT ARC WITH TAIL", ["S", "-", "-", "3"]),
    (0x1ce46, "LOWER RIGHT CROTCH", ["S", "-", "-", "2"]),
    (0x1ce47, "STEM-45", ["-", "-", "S", "-"]),
    (0x1ce48, "STEM-2345", ["-", "-", "S", "-"]),
    (0x1ce49, "STEM-4", ["-", "-", "-", "-"]),
    (0x1ce4a, "STEM-34", ["-", "-", "-", "-"]),
    (0x1ce4b, "STEM-234", ["-", "-", "-", "-"]),
    (0x1ce4c, "STEM-1234", ["S", "-", "-", "-"]),
    (0x1ce4d, "STEM-3", ["-", "-", "-", "-"]),
    (0x1ce4e, "STEM-23", ["-", "-", "-", "-"]),
    (0x1ce4f, "STEM-2", ["-", "-", "-", "-"]),
    (0x1ce50, "STEM-12", ["S", "-", "-", "-"]),
];

/// The cells the letters are checked in, each with its light line.
const CELLS: [(u32, u32, u32); 3] = [(11, 24, 1), (8, 16, 1), (16, 34, 2)];

fn code(name: &str) -> u32 {
    PIECES
        .iter()
        .find(|(_, n, _)| *n == name)
        .map(|&(cp, _, _)| cp)
        .unwrap_or_else(|| panic!("no piece is named {name}"))
}

fn draw(cp: u32, w: u32, h: u32, t: u32) -> Glyph {
    let c = char::from_u32(cp).expect("a char");
    let g =
        sprite::draw(c, w, h, t).unwrap_or_else(|| panic!("U+{cp:04X} at {w}x{h} drew nothing"));
    assert_eq!((g.width(), g.height()), (w, h), "U+{cp:04X}");
    g
}

fn lit(g: &Glyph, x: u32, y: u32) -> bool {
    g.pixels()[(y * g.width() + x) as usize] >= 0x80
}

/// `n`/`d` of `size`, rounded half up, as a pixel edge.
fn at(size: u32, n: u32, d: u32) -> u32 {
    (2 * n * size + d) / (2 * d)
}

/// The model's stem columns and the edges of the five parts.
fn grid(w: u32, h: u32) -> ((u32, u32), [u32; 6]) {
    let s0 = at(w, 3, 8).min(w - 1);
    let s1 = at(w, 5, 8).max(s0 + 1);
    ((s0, s1), [0, 1, 2, 3, 4, 5].map(|k| at(h, k, 5)))
}

/// The runs of lit pixels along an edge, as (first, past the last).
fn runs(len: u32, on: impl Fn(u32) -> bool) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for i in 0..len {
        if on(i) {
            match out.last_mut() {
                Some((_, end)) if *end == i => *end += 1,
                _ => out.push((i, i + 1)),
            }
        }
    }
    out
}

/// The runs an edge's code gives: the stem's columns for `S`, and for
/// each group of digits the parts of the height from the first to the
/// last.
fn expected(code: &str, w: u32, h: u32) -> Vec<(u32, u32)> {
    let ((s0, s1), e) = grid(w, h);
    match code {
        "-" => vec![],
        "S" => vec![(s0, s1)],
        _ => code
            .split(' ')
            .map(|parts| {
                let first = (parts.as_bytes()[0] - b'0') as usize;
                let last = (parts.as_bytes()[parts.len() - 1] - b'0') as usize;
                (e[first - 1], e[last])
            })
            .collect(),
    }
}

/// The lit runs along each of `g`'s edges: top, right, bottom and left.
fn edges(g: &Glyph) -> [Vec<(u32, u32)>; 4] {
    let (w, h) = (g.width(), g.height());
    [
        runs(w, |x| lit(g, x, 0)),
        runs(h, |y| lit(g, w - 1, y)),
        runs(w, |x| lit(g, x, h - 1)),
        runs(h, |y| lit(g, 0, y)),
    ]
}

/// Whether two lists of runs match: as many, each overlapping its
/// partner.
fn overlap(a: &[(u32, u32)], b: &[(u32, u32)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.0 < q.1 && q.0 < p.1)
}

// Every piece meets its cell's edges where its name puts its strokes: a
// stem where the stem runs, a bar or a diagonal in the parts of the
// height the name gives, and nothing elsewhere, in every cell from 6x10
// to 32x64. Stems and bars meet the edge exactly. A diagonal or an arc
// crosses the edge at a slant, so the pixels along the edge spread past
// the place by its slope: each run of them overlaps its place and comes
// within a pixel of the place's middle.
// covers: text.sprites
#[test]
fn each_piece_meets_its_edges_where_its_name_says() {
    let names = ["TOP", "RIGHT", "BOTTOM", "LEFT"];
    for h in 10..=64 {
        for w in 6..=32 {
            let t = 1 + h / 24;
            for (cp, name, places) in PIECES {
                let g = draw(cp, w, h, t);
                let straight = !["ARC", "DIAGONAL", "CROTCH", "JOINT", "VERTEX", "CENTRE"]
                    .iter()
                    .any(|word| name.contains(word));
                for (side, (got, place)) in edges(&g).iter().zip(places).enumerate() {
                    let want = expected(place, w, h);
                    let at = format!("U+{cp:04X} {name} at {w}x{h}, {} edge", names[side]);
                    if straight {
                        assert_eq!(got, &want, "{at}");
                        continue;
                    }
                    assert!(overlap(got, &want), "{at}: {got:?}, want {want:?}");
                    for (run, place) in got.iter().zip(&want) {
                        let middle = (place.0 + place.1) / 2;
                        assert!(
                            run.0 <= middle + 1 && middle <= run.1,
                            "{at}: {got:?}, want {want:?}"
                        );
                    }
                }
            }
        }
    }
}

// A stem piece STEM-n covers the parts of the height its digits number,
// down the stem's columns and nowhere else.
// covers: text.sprites
#[test]
fn each_stem_covers_the_parts_it_numbers() {
    for (w, h, t) in CELLS {
        let ((s0, s1), e) = grid(w, h);
        for (cp, name, _) in PIECES {
            let Some(digits) = name.strip_prefix("STEM-") else {
                continue;
            };
            let parts: Vec<usize> = digits.bytes().map(|d| (d - b'0') as usize).collect();
            let g = draw(cp, w, h, t);
            for y in 0..h {
                for x in 0..w {
                    let part = (1..=5).find(|&k| y >= e[k - 1] && y < e[k]).unwrap();
                    let want = x >= s0 && x < s1 && parts.contains(&part);
                    assert_eq!(lit(&g, x, y), want, "U+{cp:04X} {name} {w}x{h} at {x},{y}");
                }
            }
        }
    }
}

/// Letters built from the pieces, each as rows of piece names, `.` for a
/// blank cell: V, T, I, U, M, A, K, N, S, O and Q.
const LETTERS: [(&str, [&[&str]; 3]); 11] = [
    (
        "V",
        [
            &["UPPER TERMINAL", ".", "UPPER TERMINAL"],
            &["STEM", ".", "STEM"],
            &["DIAGONAL UPPER RIGHT", "VERTEX OF V", "DIAGONAL UPPER LEFT"],
        ],
    ),
    (
        "T",
        [
            &["LEFT ARM", "CROSSBAR WITH LOWER STEM", "RIGHT ARM"],
            &[".", "STEM", "."],
            &[".", "LOWER TERMINAL", "."],
        ],
    ),
    ("I", [&["UPPER TERMINAL"], &["STEM"], &["LOWER TERMINAL"]]),
    (
        "U",
        [
            &["UPPER TERMINAL", "UPPER TERMINAL"],
            &["STEM", "STEM"],
            &["LOWER LEFT ARC", "LOWER RIGHT ARC"],
        ],
    ),
    (
        "M",
        [
            &[
                "UPPER LEFT CROTCH",
                "UPPER HALF VERTEX OF M",
                "UPPER RIGHT CROTCH",
            ],
            &["STEM", "LOWER HALF VERTEX OF M", "STEM"],
            &["LOWER TERMINAL", ".", "LOWER TERMINAL"],
        ],
    ),
    (
        "A",
        [
            &["UPPER LEFT ARC", "UPPER RIGHT ARC"],
            &["STEM WITH RIGHT CROSSBAR", "STEM WITH LEFT CROSSBAR"],
            &["LOWER TERMINAL", "LOWER TERMINAL"],
        ],
    ),
    (
        "K",
        [
            &["UPPER TERMINAL", ".", "UPPER TERMINAL"],
            &[
                "STEM WITH RIGHT CROSSBAR",
                "CENTRE OF K",
                "DIAGONAL UPPER LEFT AND LOWER LEFT",
            ],
            &["LOWER TERMINAL", ".", "LOWER TERMINAL"],
        ],
    ),
    (
        "N",
        [
            &["UPPER LEFT CROTCH", "DIAGONAL LOWER LEFT", "UPPER TERMINAL"],
            &["STEM", "DIAGONAL UPPER RIGHT", "STEM WITH LEFT JOINT"],
            &["LOWER TERMINAL", ".", "LOWER TERMINAL"],
        ],
    ),
    (
        "S",
        [
            &["UPPER LEFT ARC", "RIGHT ARM"],
            &["LOWER LEFT ARC", "UPPER RIGHT ARC"],
            &["LEFT ARM", "LOWER RIGHT ARC"],
        ],
    ),
    (
        "O",
        [
            &["UPPER LEFT ARC", "UPPER RIGHT ARC"],
            &["STEM", "STEM"],
            &["LOWER LEFT ARC", "LOWER RIGHT ARC"],
        ],
    ),
    (
        "Q",
        [
            &["UPPER LEFT ARC", "UPPER RIGHT ARC"],
            &["STEM", "STEM"],
            &["LOWER LEFT ARC", "LOWER RIGHT ARC WITH TAIL"],
        ],
    ),
];

/// The letter's cells drawn, row by row, `None` for a blank cell.
fn cells(rows: &[&[&str]; 3], (w, h, t): (u32, u32, u32)) -> Vec<Vec<Option<Glyph>>> {
    rows.iter()
        .map(|row| {
            row.iter()
                .map(|&n| (n != ".").then(|| draw(code(n), w, h, t)))
                .collect()
        })
        .collect()
}

/// How many pieces of ink the letter holds, pixels touching at a side or
/// a corner counting as one.
fn pieces(grid: &[Vec<Option<Glyph>>], w: u32, h: u32) -> usize {
    let cols = grid[0].len() as u32;
    let (fw, fh) = (cols * w, grid.len() as u32 * h);
    let on = |x: i64, y: i64| {
        if x < 0 || y < 0 || x >= i64::from(fw) || y >= i64::from(fh) {
            return false;
        }
        let (x, y) = (x as u32, y as u32);
        grid[(y / h) as usize][(x / w) as usize]
            .as_ref()
            .is_some_and(|g| lit(g, x % w, y % h))
    };
    let mut seen = vec![false; (fw * fh) as usize];
    let mut n = 0;
    for y in 0..i64::from(fh) {
        for x in 0..i64::from(fw) {
            let i = (y * i64::from(fw) + x) as usize;
            if seen[i] || !on(x, y) {
                continue;
            }
            n += 1;
            seen[i] = true;
            let mut stack = vec![(x, y)];
            while let Some((x, y)) = stack.pop() {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let (nx, ny) = (x + dx, y + dy);
                        if on(nx, ny) {
                            let j = (ny * i64::from(fw) + nx) as usize;
                            if !seen[j] {
                                seen[j] = true;
                                stack.push((nx, ny));
                            }
                        }
                    }
                }
            }
        }
    }
    n
}

// A letter assembled from its pieces is continuous: its ink is one piece,
// every stroke that leaves a cell enters the cell beside it at the same
// place, its pixels along the edge overlapping, no stroke leaves the
// letter's block of cells, and
// the letter stands from the top of part 3 of its first row to the bottom
// of part 3 of its last, but for the tail of Q.
// covers: text.sprites
#[test]
fn letters_built_from_pieces_are_continuous() {
    for cell @ (w, h, _) in CELLS {
        let (_, e) = grid(w, h);
        for (letter, rows) in LETTERS {
            let grid = cells(&rows, cell);
            assert_eq!(pieces(&grid, w, h), 1, "{letter} at {w}x{h}");
            let none = Vec::new();
            for (r, row) in grid.iter().enumerate() {
                for (c, g) in row.iter().enumerate() {
                    let Some(g) = g else {
                        continue;
                    };
                    let [top, right, bottom, left] = edges(g);
                    let beside = |dr: i64, dc: i64, side: usize| -> Vec<(u32, u32)> {
                        let (r, c) = (r as i64 + dr, c as i64 + dc);
                        if r < 0 || c < 0 {
                            return none.clone();
                        }
                        grid.get(r as usize)
                            .and_then(|row| row.get(c as usize))
                            .and_then(Option::as_ref)
                            .map_or_else(Vec::new, |n| edges(n)[side].clone())
                    };
                    let at = format!("{letter} at {w}x{h}, row {r} column {c}");
                    assert!(overlap(&top, &beside(-1, 0, 2)), "{at} top {top:?}");
                    assert!(overlap(&right, &beside(0, 1, 3)), "{at} right {right:?}");
                    assert!(overlap(&bottom, &beside(1, 0, 0)), "{at} bottom {bottom:?}");
                    assert!(overlap(&left, &beside(0, -1, 1)), "{at} left {left:?}");
                }
            }
            let inked = |r: usize| -> Vec<u32> {
                (0..h)
                    .filter(|&y| {
                        grid[r]
                            .iter()
                            .flatten()
                            .any(|g| (0..w).any(|x| lit(g, x, y)))
                    })
                    .collect()
            };
            assert_eq!(inked(0)[0], e[2], "{letter} at {w}x{h}: its top");
            // a Q's tail runs on below its foot
            if letter != "Q" {
                assert_eq!(
                    *inked(2).last().unwrap() + 1,
                    e[3],
                    "{letter} at {w}x{h}: its foot"
                );
            }
        }
    }
}
