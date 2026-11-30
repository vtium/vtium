//! The Braille card's patterns: dot graphics drawn from braille cells, as
//! terminal programs draw a curve or a chart with them.
//!
//! A braille cell is a grid of dots two across and four down, and the
//! character U+2800 plus the cell's dot bits names it. Unicode numbers the
//! dots 1, 2 and 3 down the left column, 4, 5 and 6 down the right, and 7
//! and 8 under them, left and right, and dot `n` is bit `n - 1`. So a card
//! of `cols` columns and `rows` rows is a grid of dots `2 * cols` across and
//! `4 * rows` down, and each pattern says which of those dots are raised.
//!
//! The rows go to three bands, one under the other: a sine curve over one
//! whole period of the card's width, a row of bars that rise from the left
//! to the right, and a gradient of dot density from no dot at the left to
//! every dot at the right. Each band takes a third of the rows, and the
//! first bands take the one or two rows left over. All of it is plain
//! integer arithmetic, so a card of one size always draws the same dots.
//!
//! References:
//! - ADR-1201 D4, its note of 2026-11-29: the script cards.

/// The patterns that fill `rows` rows of `cols` braille cells, one line
/// of `cols` characters for each row: the sine curve, the bars and the
/// gradient, one under the other. A cell with no dot raised is U+2800, the
/// braille cell with no dot, so every character is one of the block's.
pub fn patterns(cols: usize, rows: usize) -> Vec<String> {
    if cols == 0 {
        return Vec::new();
    }
    let bands = [
        rows.saturating_add(2) / 3,
        rows.saturating_add(1) / 3,
        rows / 3,
    ];
    let [curve, bars, gradient] = bands;
    let mut lines = band(cols, curve, sine);
    lines.extend(band(cols, bars, rising));
    lines.extend(band(cols, gradient, density));
    lines
}

/// The bit of the dot `x` across and `y` down in a braille cell.
fn dot(x: usize, y: usize) -> u32 {
    match (x, y) {
        (0, 0) => 0x01,
        (0, 1) => 0x02,
        (0, 2) => 0x04,
        (1, 0) => 0x08,
        (1, 1) => 0x10,
        (1, 2) => 0x20,
        (0, _) => 0x40,
        _ => 0x80,
    }
}

/// `rows` lines of `cols` braille cells, each dot raised where `raised`
/// says, given the dot's place across and down and the band's size in
/// dots.
fn band(
    cols: usize,
    rows: usize,
    raised: fn((usize, usize), (usize, usize)) -> bool,
) -> Vec<String> {
    let size = (cols.saturating_mul(2), rows.saturating_mul(4));
    (0..rows)
        .map(|row| {
            (0..cols)
                .map(|col| {
                    let mut bits = 0;
                    for y in 0..4 {
                        for x in 0..2 {
                            let at = (
                                col.saturating_mul(2).saturating_add(x),
                                row.saturating_mul(4).saturating_add(y),
                            );
                            if raised(at, size) {
                                bits |= dot(x, y);
                            }
                        }
                    }
                    char::from_u32(0x2800 | bits).unwrap_or('\u{2800}')
                })
                .collect()
        })
        .collect()
}

/// How far up from the middle the sine curve is at `t` of a half period
/// of `half`, in thousandths of the band's half height, by Bhaskara I's
/// approximation of the sine, 16t(π − t) / (5π² − 4t(π − t)), which is
/// within two thousandths of it.
fn bhaskara(t: i64, half: i64) -> i64 {
    let p = t.saturating_mul(half.saturating_sub(t));
    let below = half
        .saturating_mul(half)
        .saturating_mul(5)
        .saturating_sub(p.saturating_mul(4));
    p.saturating_mul(16_000).checked_div(below).unwrap_or(0)
}

/// The dot row of the sine curve at the dot column `x` of a band `w` dots
/// across and `h` down: one whole period across, up first, from the
/// middle of the band to its top and bottom. Each column is sampled at its
/// middle, so the curve is the same read from either end.
fn sine_row(x: usize, (w, h): (usize, usize)) -> i64 {
    let (w, h) = (
        i64::try_from(w).unwrap_or(i64::MAX),
        i64::try_from(h).unwrap_or(i64::MAX),
    );
    let x = i64::try_from(x).unwrap_or(0);
    // in half dot columns, so the middle of column x is 2x + 1, the half
    // period is w and the whole period 2w
    let t = x.saturating_mul(2).saturating_add(1);
    let up = if t < w {
        bhaskara(t, w)
    } else {
        -bhaskara(t.saturating_sub(w), w)
    };
    // the middle of the band is (h - 1) / 2 dots down, and the curve
    // reaches (h - 1) / 2 above and below it; rounded to the nearest dot
    let span = h.saturating_sub(1);
    span.saturating_mul(1000)
        .saturating_sub(up.saturating_mul(span))
        .saturating_add(1000)
        .div_euclid(2000)
}

/// Whether the dot at `(x, y)` is on the sine curve: from the curve's row
/// in this column half way to its row in each column beside it, so the
/// curve has no gap where it climbs or falls steeply.
fn sine((x, y): (usize, usize), size: (usize, usize)) -> bool {
    let here = sine_row(x, size);
    let toward = |n: Option<usize>| {
        n.filter(|&n| n < size.0).map_or(here, |n| {
            let there = sine_row(n, size);
            here.saturating_add(there.saturating_sub(here) / 2)
        })
    };
    let (before, after) = (toward(x.checked_sub(1)), toward(x.checked_add(1)));
    let y = i64::try_from(y).unwrap_or(i64::MAX);
    let top = here.min(before).min(after);
    let bottom = here.max(before).max(after);
    (top..=bottom).contains(&y)
}

/// Whether the dot at `(x, y)` is in a bar: one bar in the left dot column
/// of each cell, rising from the band's bottom, the first one dot or more
/// high and the last the band's whole height.
fn rising((x, y): (usize, usize), (w, h): (usize, usize)) -> bool {
    let cols = w / 2;
    if x % 2 == 1 || cols == 0 {
        return false;
    }
    let bar = x / 2;
    let height = bar
        .saturating_add(1)
        .saturating_mul(h)
        .saturating_add(cols.saturating_sub(1))
        / cols;
    y >= h.saturating_sub(height)
}

/// The place of the dot at `(x, y)` in the order a 4 by 4 ordered dither
/// raises its dots, from 0 to 15: the bits of `x` xor `y` and of `y`
/// interleaved and read backwards, which spreads each next dot as far from
/// those already raised as the grid allows.
fn order(x: usize, y: usize) -> usize {
    let (a, b) = ((x ^ y) & 3, y & 3);
    ((a & 1) << 3) | ((b & 1) << 2) | (a & 2) | ((b & 2) >> 1)
}

/// Whether the dot at `(x, y)` is raised in the gradient: the share of
/// dots raised grows from none in the left dot column to all in the right,
/// spread by the ordered dither's order.
fn density((x, y): (usize, usize), (w, _): (usize, usize)) -> bool {
    let level = x.saturating_mul(16) / w.saturating_sub(1).max(1);
    order(x, y) < level
}

#[cfg(test)]
mod tests {
    use super::*;

    // each dot's bit is the one Unicode gives it: dots 1 to 3 down the
    // left, 4 to 6 down the right, 7 and 8 under them
    #[test]
    fn each_dot_has_unicode_s_bit() {
        let bit = |n: u32| 1u32 << (n - 1);
        let dots = [
            ((0, 0), 1),
            ((0, 1), 2),
            ((0, 2), 3),
            ((1, 0), 4),
            ((1, 1), 5),
            ((1, 2), 6),
            ((0, 3), 7),
            ((1, 3), 8),
        ];
        for ((x, y), n) in dots {
            assert_eq!(dot(x, y), bit(n), "dot {n}");
        }
    }

    // the dither's order raises each of the sixteen dots once
    #[test]
    fn the_dither_orders_each_dot_once() {
        let mut seen = [false; 16];
        for y in 0..4 {
            for x in 0..4 {
                let n = order(x, y);
                assert!(!seen[n], "{x},{y}");
                seen[n] = true;
            }
        }
    }

    // the cells of a card eight columns across and six rows down: two rows
    // of the sine curve, two of bars and two of the gradient
    #[test]
    fn the_patterns_of_a_small_card() {
        assert_eq!(
            patterns(8, 6),
            [
                // one whole period of the sine curve, up first
                "⡠⠊⠑⢄⠀⠀⠀⠀",
                "⠀⠀⠀⠀⠑⢄⡠⠊",
                // eight bars, one dot to eight dots high
                "⠀⠀⠀⠀⡀⡄⡆⡇",
                "⡀⡄⡆⡇⡇⡇⡇⡇",
                // no dot at the left, every dot in the right dot column
                "⠀⠄⠕⢕⢝⢽⢽⣽",
                "⠀⠄⠕⢕⢝⢽⢽⣽",
            ]
        );
    }

    // every row is the card's width, and the bands take the rows given
    #[test]
    fn the_patterns_fill_the_rows_given() {
        for rows in 0..12 {
            for cols in 1..30 {
                let lines = patterns(cols, rows);
                assert_eq!(lines.len(), rows);
                for line in &lines {
                    assert_eq!(line.chars().count(), cols);
                    assert!(line.chars().all(|c| ('\u{2800}'..='\u{28ff}').contains(&c)));
                }
            }
        }
        assert!(patterns(0, 4).is_empty());
    }
}
