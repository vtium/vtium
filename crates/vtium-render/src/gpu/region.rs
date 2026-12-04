//! The union of damage rectangles, as a small set of rectangles that do not
//! overlap.
//!
//! Present draws what a buffer lacks over its age: the rectangles each of
//! the frames since the buffer was last drawn composed. Those frames often
//! compose the same place again, as a moving picture or a blinking cursor
//! does, so the rectangles hold one another or overlap. Drawn and read back
//! as they come, every pixel of a buffer three frames old would be drawn,
//! read and committed up to three times. [`union`] gives each damaged pixel
//! once.
//!
//! The union is cut into bands across the display, as the X server's and
//! pixman's regions are: each band is a run of pixel lines over which the
//! same spans of pixels are damaged, and each span of a band is one
//! rectangle. Spans that overlap or touch join into one, and a band whose
//! spans are those of the band just above it joins that band. So the
//! rectangles cover exactly the damaged pixels, each once. Past
//! [`DAMAGE_RECTS`] rectangles the union is their bounding box, as
//! wlroots' damage ring does past 20, so the quads present draws and the
//! reads the display makes stay few however many places the frames changed.
//! Drawing a pixel that was not damaged is safe, because present copies it
//! from the upright frame, which the buffer already matches there.
//!
//! References:
//! - ADR-1303 D6: present draws what a buffer lacks over its age.
//! - wlroots, types/wlr_damage_ring.c, `WLR_DAMAGE_RING_MAX_RECTS`: a buffer's damage over its age past 20 rectangles becomes their bounding box.
//! - pixman, pixman-region.c: a region as bands of rectangles sorted by y and then x, with bands of equal spans joined.

use crate::bounds::DAMAGE_RECTS;
use crate::target::Rect;

/// The pixels `rects` cover, each once: rectangles that do not overlap,
/// sorted top to bottom and then left to right, at most [`DAMAGE_RECTS`]
/// of them. Empty rectangles cover nothing.
pub(crate) fn union(rects: impl IntoIterator<Item = Rect>) -> Vec<Rect> {
    let mut rects: Vec<Rect> = rects
        .into_iter()
        .filter(|r| r.width > 0 && r.height > 0)
        .collect();
    if rects.len() <= 1 {
        return rects;
    }
    rects.sort_unstable_by_key(|r| (r.y, r.x));
    let mut edges: Vec<u32> = rects.iter().flat_map(|r| [r.y, bottom(r)]).collect();
    edges.sort_unstable();
    edges.dedup();

    let mut out: Vec<Rect> = Vec::new();
    // the rectangles not yet reached, and those that may reach the band
    // being cut
    let mut pending = rects.iter().peekable();
    let mut active: Vec<Rect> = Vec::new();
    let mut starts: Vec<(u32, u32)> = Vec::new();
    let mut band: Vec<(u32, u32)> = Vec::new();
    // the band above: its spans, where its rectangles start in `out`, and
    // its bottom
    let mut above: Vec<(u32, u32)> = Vec::new();
    let mut above_at = 0;
    let mut above_bottom = 0;
    for (&top, &end) in edges.iter().zip(edges.iter().skip(1)) {
        while let Some(r) = pending.next_if(|r| r.y <= top) {
            active.push(*r);
        }
        active.retain(|r| bottom(r) > top);
        starts.clear();
        starts.extend(active.iter().map(|r| (r.x, right(r))));
        starts.sort_unstable();
        join(&starts, &mut band);
        let height = end.saturating_sub(top);
        if band.is_empty() {
            above.clear();
        } else if band == above && above_bottom == top {
            for r in out.iter_mut().skip(above_at) {
                r.height = r.height.saturating_add(height);
            }
        } else {
            above_at = out.len();
            out.extend(band.iter().map(|&(x, x_end)| Rect {
                x,
                y: top,
                width: x_end.saturating_sub(x),
                height,
            }));
            core::mem::swap(&mut above, &mut band);
        }
        above_bottom = end;
    }
    if out.len() > DAMAGE_RECTS {
        return vec![bounding_box(&rects)];
    }
    out
}

/// Joins `spans`, sorted, where they overlap or touch, into `joined`.
fn join(spans: &[(u32, u32)], joined: &mut Vec<(u32, u32)>) {
    joined.clear();
    for &(x, x_end) in spans {
        match joined.last_mut() {
            Some(last) if x <= last.1 => last.1 = last.1.max(x_end),
            _ => joined.push((x, x_end)),
        }
    }
}

/// The smallest rectangle that holds every one of `rects`, which are not
/// empty.
fn bounding_box(rects: &[Rect]) -> Rect {
    let x = rects.iter().map(|r| r.x).min().unwrap_or(0);
    let y = rects.iter().map(|r| r.y).min().unwrap_or(0);
    let x_end = rects.iter().map(right).max().unwrap_or(x);
    let y_end = rects.iter().map(bottom).max().unwrap_or(y);
    Rect {
        x,
        y,
        width: x_end.saturating_sub(x),
        height: y_end.saturating_sub(y),
    }
}

fn right(r: &Rect) -> u32 {
    r.x.saturating_add(r.width)
}

fn bottom(r: &Rect) -> u32 {
    r.y.saturating_add(r.height)
}

#[cfg(test)]
#[expect(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "a test fails by panicking, on a grid of 24 pixels a side"
)]
mod tests {
    use super::*;

    fn rect(x: u32, y: u32, width: u32, height: u32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    /// How many of `rects` cover each pixel of a `side` by `side` grid.
    fn coverage(rects: &[Rect], side: u32) -> Vec<u32> {
        let mut grid = vec![0; (side * side) as usize];
        for r in rects {
            for y in r.y..bottom(r) {
                for x in r.x..right(r) {
                    grid[(y * side + x) as usize] += 1;
                }
            }
        }
        grid
    }

    #[test]
    fn a_rectangle_held_by_another_is_dropped() {
        let big = rect(0, 0, 16, 16);
        assert_eq!(union([rect(4, 4, 4, 4), big, big]), [big]);
    }

    #[test]
    fn rectangles_that_touch_side_by_side_or_one_above_the_other_join() {
        assert_eq!(
            union([rect(8, 0, 8, 16), rect(0, 0, 8, 16)]),
            [rect(0, 0, 16, 16)]
        );
        assert_eq!(
            union([rect(0, 16, 8, 16), rect(0, 0, 8, 16)]),
            [rect(0, 0, 8, 32)]
        );
    }

    #[test]
    fn rectangles_that_overlap_across_bands_cover_each_pixel_once() {
        let got = union([rect(0, 0, 16, 16), rect(8, 8, 16, 16)]);
        assert_eq!(
            got,
            [rect(0, 0, 16, 8), rect(0, 8, 24, 8), rect(8, 16, 16, 8)]
        );
    }

    #[test]
    fn past_the_bound_the_union_is_the_bounding_box() {
        // a row of separate cells, each a rectangle of its own
        let cells = |n: u32| (0..n).map(|k| rect(k * 4, k % 2 * 4, 2, 2));
        assert_eq!(union(cells(DAMAGE_RECTS as u32)).len(), DAMAGE_RECTS);
        let n = DAMAGE_RECTS as u32 + 1;
        assert_eq!(union(cells(n)), [rect(0, 0, (n - 1) * 4 + 2, 6)]);
    }

    #[test]
    fn the_union_covers_exactly_the_pixels_of_its_rectangles_each_once() {
        // a fixed sequence of pseudo-random sets on a 24-pixel grid
        let mut seed = 0x2545_f491_u32;
        let mut next = |m: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % m
        };
        const SIDE: u32 = 24;
        for _ in 0..2000 {
            let rects: Vec<Rect> = (0..1 + next(6))
                .map(|_| {
                    let (x, y) = (next(SIDE), next(SIDE));
                    rect(x, y, next(SIDE - x + 1), next(SIDE - y + 1))
                })
                .collect();
            let got = union(rects.iter().copied());
            let want: Vec<u32> = coverage(&rects, SIDE)
                .into_iter()
                .map(|n| n.min(1))
                .collect();
            assert_eq!(coverage(&got, SIDE), want, "{rects:?} gave {got:?}");
            assert!(got.iter().all(|r| r.width > 0 && r.height > 0));
            assert!(
                got.windows(2).all(|w| (w[0].y, w[0].x) < (w[1].y, w[1].x)),
                "{got:?}"
            );
        }
    }
}
