//! The row slot on the GPU path: the step of the composition that moves the
//! grid's rows by the slide's offset while smooth scrolling is on.
//!
//! The upright frame keeps the grid at rest, where the terminal's newest
//! frame puts it, so a frame of the composition stays the frame it is
//! today. Beside it the composition keeps a ring of the grid's rows: a
//! frame as wide as the grid and as tall as its rows and the overscan's K
//! rows beyond each side. Each row has a slot in the ring, and grid row `r`
//! lies in slot `(base + r + K) mod slots`. A scroll of the whole screen by
//! `n` rows moves `base` by `n`, so every line keeps its slot: the rows that
//! leave the screen stay in the ring beyond it, already drawn, and only the
//! rows that come in are composed. The ring takes each row's pixels from
//! the upright frame once the frame's cells are composed and before the
//! pointer's arrow and the notices go over them, so the ring holds the
//! grid's own pixels and never the arrow's or a notice's.
//!
//! While the slide's lag is not zero, the slot draws the grid's band of the
//! upright frame from the ring: every row moved by the lag, the rows beyond
//! the screen sliding into sight through the spare lines, and the border's
//! color where the ring holds no row. The pointer's arrow and the notices
//! are then drawn over the band at their places, so only the text moves.
//! At the first frame at rest after a slide, the slot draws the band once
//! more with the screen's rows at their places and the spare lines in the
//! border's color, which puts the upright frame back as the composition
//! left it.
//!
//! References:
//! - ADR-1310 D4: the character and row slot sits inside the composition, after the grid's cells and before the border, the pointer and the notices, and only the grid's area slides.
//! - ADR-1310 D5: the ring of drawn rows, each row drawn once, a scroll that rotates the ring's start, and the grid's area drawn whole during a slide.
//! - ADR-1310 D2: K rows beyond each side of the screen.
//! - ADR-1310 D10, "Every build": the rows move through the spare lines during a slide, which show the border's color again at rest.

use crate::bounds::OVERSCAN_ROWS;
use crate::gpu::gl::{DrawTarget, Error, Gl, Limits, Size};
use crate::gpu::tile::meet;
use crate::target::Rect;

/// The row slot's work for one frame, in the upright frame's pixels.
///
/// References:
/// - ADR-1310 D11: the lag counts down the screen, positive while new output slides the text up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    /// The part of the upright frame that slides: the grid's columns, the
    /// whole length of the frame along the rows, so that the rows slide
    /// through the spare lines above and below the grid.
    pub(crate) band: Rect,
    /// Where the grid's first row starts along the rows, which may lie off
    /// the frame on a display that shows part of a larger grid.
    pub(crate) top: i64,
    /// The grid's rows.
    pub(crate) rows: usize,
    /// A row's height in pixels.
    pub(crate) height: u32,
    /// How far below its place the frame shows the text, in pixels: above
    /// it while negative, at rest at 0.
    pub(crate) lag: i64,
    /// How many rows the whole screen's lines moved up since the last
    /// frame, down while negative, as the scroll record counts them;
    /// `None` when the record cannot say.
    pub(crate) scrolled: Option<i64>,
}

impl Slot {
    /// What a ring is made for: the band's width, the grid's rows and a
    /// row's height. A ring made for other ones is made anew.
    pub(crate) fn key(&self) -> (u32, usize, u32) {
        (self.band.width, self.rows, self.height)
    }

    /// The size of the ring's frame for this slot: the band's width, and
    /// a slot for each of the screen's rows and the K rows on each side.
    pub(crate) fn ring_size(&self) -> Size {
        let slots = self.rows.saturating_add(OVERSCAN_ROWS.saturating_mul(2));
        let tall = u32::try_from(slots)
            .unwrap_or(u32::MAX)
            .saturating_mul(self.height);
        Size::new(self.band.width, tall)
    }

    /// Whether the GPU of `limits` can make the ring's frame: within the
    /// largest texture and the largest viewport.
    pub(crate) fn fits(&self, limits: &Limits) -> bool {
        let size = self.ring_size();
        limits.fits_texture(size) && limits.fits_viewport(size)
    }
}

/// A part of one row that the slot draws: the grid row, the first of its
/// pixel lines that shows, the band's line it lands on and how many lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Piece {
    pub(crate) row: i64,
    pub(crate) from: u32,
    pub(crate) to: u32,
    pub(crate) lines: u32,
}

/// The parts of the grid's rows that `slot` shows in its band, top to
/// bottom: each row from K rows above the screen to K rows below it, moved
/// down by the lag, cut to the band. At `rest` only the screen's rows show,
/// at their places.
pub(crate) fn pieces(slot: &Slot, rest: bool) -> Vec<Piece> {
    let h = i64::from(slot.height);
    let k = i64::try_from(OVERSCAN_ROWS).unwrap_or(0);
    let rows = i64::try_from(slot.rows).unwrap_or(0);
    if h == 0 || rows == 0 {
        return Vec::new();
    }
    let lag = if rest { 0 } else { slot.lag };
    let (first, last) = match rest {
        true => (0, rows),
        false => (0i64.saturating_sub(k), rows.saturating_add(k)),
    };
    let band0 = i64::from(slot.band.y);
    let band1 = band0.saturating_add(i64::from(slot.band.height));
    // the rows whose lines meet the band
    let start = slot.top.saturating_add(lag);
    let low = band0.saturating_sub(start).div_euclid(h);
    let high = band1
        .saturating_sub(start)
        .saturating_add(h.saturating_sub(1))
        .div_euclid(h);
    let mut out = Vec::new();
    for row in low.max(first)..high.min(last) {
        let y0 = start.saturating_add(row.saturating_mul(h));
        let y1 = y0.saturating_add(h);
        let (c0, c1) = (y0.max(band0), y1.min(band1));
        if c1 <= c0 {
            continue;
        }
        let side = |v: i64| u32::try_from(v).unwrap_or(0);
        out.push(Piece {
            row,
            from: side(c0.saturating_sub(y0)),
            to: side(c0),
            lines: side(c1.saturating_sub(c0)),
        });
    }
    out
}

/// The ring of the grid's drawn rows, and the slot's state between frames.
#[derive(Debug)]
pub(crate) struct Ring {
    target: DrawTarget,
    key: (u32, usize, u32),
    /// The slot of the row K rows above the screen.
    base: usize,
    /// For each slot, whether it holds the row the ring maps to it.
    held: Vec<bool>,
    /// The last frame drew the band from the ring with a lag, so the upright
    /// frame's band does not hold the grid at rest.
    shown: bool,
}

/// Rows in consecutive slots that one copy takes: the first row's slot and
/// piece, and the lines the copy reaches so far.
#[derive(Clone, Copy, Debug)]
struct Run {
    slot: usize,
    piece: Piece,
    /// The last row the run holds, and its slot.
    last: (i64, usize),
    /// The run reaches its last row's last line.
    ends_row: bool,
}

impl Ring {
    /// A ring for `slot`, holding no row yet: one frame of GL.
    pub(crate) fn make<G: Gl>(gl: &mut G, slot: &Slot) -> Result<Ring, Error> {
        let slots = slot.rows.saturating_add(OVERSCAN_ROWS.saturating_mul(2));
        let target = gl.create_frame(slot.ring_size())?;
        Ok(Ring {
            target,
            key: slot.key(),
            base: 0,
            held: vec![false; slots],
            shown: false,
        })
    }

    /// What the ring was made for ([`Slot::key`]).
    pub(crate) fn key(&self) -> (u32, usize, u32) {
        self.key
    }

    /// Gives the ring's frame back to GL.
    pub(crate) fn free<G: Gl>(self, gl: &mut G) -> Result<(), Error> {
        gl.free_target(self.target)
    }

    /// The slot that grid row `row` lies in, for a row from K rows above the
    /// screen to K rows below it.
    fn slot_of(&self, row: i64) -> Option<usize> {
        let k = i64::try_from(OVERSCAN_ROWS).ok()?;
        let i = usize::try_from(row.checked_add(k)?).ok()?;
        let slots = self.held.len();
        (i < slots).then(|| self.base.saturating_add(i).checked_rem(slots).unwrap_or(0))
    }

    /// The slot of grid row `row` where the ring holds the row.
    fn holds(&self, row: i64) -> Option<usize> {
        self.slot_of(row)
            .filter(|&s| self.held.get(s).copied().unwrap_or(false))
    }

    /// Marks whether the slot of grid row `row` holds its row.
    fn set_held(&mut self, row: i64, held: bool) {
        if let Some(h) = self.slot_of(row).and_then(|s| self.held.get_mut(s)) {
            *h = held;
        }
    }

    /// The rows the ring holds: K above the screen, the screen's, and K
    /// below, as the first row and the row past the last.
    fn reach(&self) -> (i64, i64) {
        let k = i64::try_from(OVERSCAN_ROWS).unwrap_or(0);
        let slots = i64::try_from(self.held.len()).unwrap_or(0);
        (0i64.saturating_sub(k), slots.saturating_sub(k))
    }

    /// Forgets every row the ring holds, as for a frame composed whole.
    pub(crate) fn forget(&mut self) {
        self.held.fill(false);
    }

    /// The whole screen's lines moved `scrolled` rows up since the last
    /// frame, or down while negative: the ring's start moves with them, so
    /// each line keeps its slot, and the slots that come round to the far
    /// side hold nothing yet. When the record cannot say how the lines
    /// moved, the rows beyond the screen are forgotten, and the screen's
    /// rows keep their slots, since the composition draws every row that
    /// moved again.
    pub(crate) fn moved(&mut self, scrolled: Option<i64>) {
        let (first, past) = self.reach();
        let k = i64::try_from(OVERSCAN_ROWS).unwrap_or(0);
        let Some(n) = scrolled else {
            for row in (first..0).chain(past.saturating_sub(k)..past) {
                self.set_held(row, false);
            }
            return;
        };
        let slots = past.saturating_sub(first);
        if n == 0 {
            return;
        }
        if n.unsigned_abs() >= slots.unsigned_abs() {
            self.forget();
            return;
        }
        let base = i64::try_from(self.base).unwrap_or(0);
        self.base = usize::try_from(base.saturating_add(n).rem_euclid(slots.max(1))).unwrap_or(0);
        // the rows whose slots held lines that are now past the ring's other
        // end
        let came = match n > 0 {
            true => past.saturating_sub(n)..past,
            false => first..first.saturating_sub(n),
        };
        for row in came {
            self.set_held(row, false);
        }
    }

    /// Copies into the ring the pixels of the grid's rows that the frame
    /// composed into `frame`, the upright frame, in `drawn`, and marks each
    /// screen row the copies cover whole as held. A row not wholly on the
    /// frame is never held. Gives how many copies it made.
    pub(crate) fn take<G: Gl>(
        &mut self,
        gl: &mut G,
        frame: &DrawTarget,
        slot: &Slot,
        drawn: &[Rect],
    ) -> Result<usize, Error> {
        let h = slot.height;
        let band = slot.band;
        let mut copies = 0usize;
        // each row's runs of columns the copies cover whole, as offsets in
        // the band
        let mut rows: Vec<Covered> = Vec::new();
        for r in 0..i64::try_from(slot.rows).unwrap_or(0) {
            let y0 = slot.top.saturating_add(r.saturating_mul(i64::from(h)));
            let (Ok(y), Some(s)) = (u32::try_from(y0), self.slot_of(r)) else {
                continue;
            };
            let line = Rect {
                x: band.x,
                y,
                width: band.width,
                height: h,
            };
            if !frame.size().holds(line) {
                continue;
            }
            let mut spans: Vec<(u32, u32)> = Vec::new();
            for &d in drawn {
                let Some(m) = meet(d, line) else { continue };
                if m.height == h {
                    spans.push((m.x.saturating_sub(band.x), m.width));
                    continue;
                }
                // a part of the row's height alone
                let at = (
                    m.x.saturating_sub(band.x),
                    slot_line(s, h).saturating_add(m.y.saturating_sub(y)),
                );
                gl.copy_rect(frame, m, &self.target, at)?;
                copies = copies.saturating_add(1);
            }
            let spans = merge(spans);
            if spans == [(0, band.width)] {
                self.set_held(r, true);
            }
            if !spans.is_empty() {
                rows.push((r, y, spans));
            }
        }
        // rows in consecutive slots whose runs are alike go in one copy
        let mut rest = rows.as_slice();
        while let Some(((r, y, spans), more)) = rest.split_first() {
            let first = self.slot_of(*r).unwrap_or(0);
            let alike = more
                .iter()
                .zip(1usize..)
                .take_while(|((next, _, s), n)| {
                    *next == r.saturating_add(i64::try_from(*n).unwrap_or(0))
                        && s == spans
                        && self.slot_of(*next) == Some(first.saturating_add(*n))
                })
                .count();
            let tall = u32::try_from(alike.saturating_add(1))
                .unwrap_or(u32::MAX)
                .saturating_mul(h);
            for &(x, width) in spans {
                let src = Rect {
                    x: band.x.saturating_add(x),
                    y: *y,
                    width,
                    height: tall,
                };
                gl.copy_rect(frame, src, &self.target, (x, slot_line(first, h)))?;
                copies = copies.saturating_add(1);
            }
            rest = more.get(alike..).unwrap_or_default();
        }
        Ok(copies)
    }

    /// Whether the last frame drew the band with a lag, so the upright
    /// frame's band does not hold the grid at rest.
    pub(crate) fn shown(&self) -> bool {
        self.shown
    }

    /// Whether the slot draws the band this frame: while the lag is not
    /// zero, and at the first frame at rest after a slide.
    pub(crate) fn draws(&self, slot: &Slot) -> bool {
        slot.lag != 0 || self.shown
    }

    /// Draws `slot`'s band of `frame`, the upright frame, from the ring:
    /// the band in `border`, the border's color, then each row the ring
    /// holds, moved by the lag. Gives how many copies it made.
    pub(crate) fn draw<G: Gl>(
        &mut self,
        gl: &mut G,
        frame: &DrawTarget,
        slot: &Slot,
        border: u32,
    ) -> Result<usize, Error> {
        let rest = slot.lag == 0;
        gl.clear(frame, slot.band, border)?;
        let h = slot.height;
        let mut copies = 0usize;
        let mut run: Option<Run> = None;
        for p in pieces(slot, rest) {
            let Some(s) = self.holds(p.row) else {
                copies = copies.saturating_add(self.put(gl, frame, slot, run.take())?);
                continue;
            };
            // a row that goes on from the run's last row, in the next slot,
            // joins it
            if let Some(r) = &mut run {
                let joins = r.ends_row
                    && p.from == 0
                    && p.row == r.last.0.saturating_add(1)
                    && s == r.last.1.saturating_add(1)
                    && r.piece.to.saturating_add(r.piece.lines) == p.to;
                if joins {
                    r.piece.lines = r.piece.lines.saturating_add(p.lines);
                    r.last = (p.row, s);
                    r.ends_row = p.lines == h;
                    continue;
                }
            }
            copies = copies.saturating_add(self.put(gl, frame, slot, run.take())?);
            run = Some(Run {
                slot: s,
                piece: p,
                last: (p.row, s),
                ends_row: p.from.saturating_add(p.lines) == h,
            });
        }
        copies = copies.saturating_add(self.put(gl, frame, slot, run)?);
        self.shown = !rest;
        Ok(copies)
    }

    /// Copies `run` from the ring into the band. Gives how many copies it
    /// made.
    fn put<G: Gl>(
        &self,
        gl: &mut G,
        frame: &DrawTarget,
        slot: &Slot,
        run: Option<Run>,
    ) -> Result<usize, Error> {
        let Some(Run { slot: s, piece, .. }) = run else {
            return Ok(0);
        };
        let src = Rect {
            x: 0,
            y: slot_line(s, slot.height).saturating_add(piece.from),
            width: slot.band.width,
            height: piece.lines,
        };
        gl.copy_rect(&self.target, src, frame, (slot.band.x, piece.to))?;
        Ok(1)
    }
}

/// A screen row the frame drew into: the grid row, its first line in the
/// upright frame, and the runs of columns the frame drew whole, as offsets
/// in the band and widths.
type Covered = (i64, u32, Vec<(u32, u32)>);

/// The ring's first pixel line of slot `s`, for rows `h` lines high.
fn slot_line(s: usize, h: u32) -> u32 {
    u32::try_from(s).unwrap_or(u32::MAX).saturating_mul(h)
}

/// `spans`, runs of columns as starts and widths, joined where they meet
/// or overlap, sorted.
fn merge(mut spans: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    spans.sort_unstable();
    let mut out: Vec<(u32, u32)> = Vec::with_capacity(spans.len());
    for (x, w) in spans {
        match out.last_mut() {
            Some((lx, lw)) if x <= lx.saturating_add(*lw) => {
                let end = lx.saturating_add(*lw).max(x.saturating_add(w));
                *lw = end.saturating_sub(*lx);
            }
            _ => out.push((x, w)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid of 5 rows 20 pixels high whose first row starts 10 lines
    /// down a band 110 lines long.
    fn slot(lag: i64) -> Slot {
        Slot {
            band: Rect {
                x: 4,
                y: 0,
                width: 80,
                height: 110,
            },
            top: 10,
            rows: 5,
            height: 20,
            lag,
            scrolled: Some(0),
        }
    }

    fn row(row: i64, from: u32, to: u32, lines: u32) -> Piece {
        Piece {
            row,
            from,
            to,
            lines,
        }
    }

    #[test]
    fn at_rest_the_screens_rows_show_at_their_places() {
        let p = pieces(&slot(0), true);
        let want: Vec<Piece> = (0..5u32)
            .map(|r| row(i64::from(r), 0, 10 + 20 * r, 20))
            .collect();
        assert_eq!(p, want);
    }

    #[test]
    fn a_lag_moves_every_row_down_and_shows_the_rows_above() {
        // 13 lines of lag: the row above shows its last 23 lines through the
        // spare lines, and the last row its first 7 before the band ends
        let p = pieces(&slot(13), false);
        assert_eq!(p.len(), 7);
        assert_eq!(p.first(), Some(&row(-2, 17, 0, 3)));
        assert_eq!(p.get(1), Some(&row(-1, 0, 3, 20)));
        assert_eq!(p.get(2), Some(&row(0, 0, 23, 20)));
        assert_eq!(p.last(), Some(&row(4, 0, 103, 7)));
    }

    #[test]
    fn a_lag_above_shows_the_rows_below() {
        // the view slid back: the text shows 30 lines higher, the first row
        // has left the band, and the rows below the screen come into sight
        // at the bottom
        let p = pieces(&slot(-30), false);
        assert_eq!(p.first(), Some(&row(1, 0, 0, 20)));
        assert!(p.contains(&row(5, 0, 80, 20)));
        assert_eq!(p.last(), Some(&row(6, 0, 100, 10)));
    }

    #[test]
    fn no_row_past_the_overscan_shows() {
        // 6 rows of lag: rows up to K above the screen show, and the band's
        // top beyond them is left to the border's color
        let p = pieces(&slot(120), false);
        assert_eq!(p.first(), Some(&row(-4, 0, 50, 20)));
        assert_eq!(p.last(), Some(&row(-2, 0, 90, 20)));
    }

    #[test]
    fn spans_join_where_they_meet() {
        assert_eq!(merge(vec![(8, 8), (0, 8), (24, 8)]), vec![(0, 16), (24, 8)]);
        assert_eq!(merge(vec![(0, 10), (4, 2)]), vec![(0, 10)]);
    }
}
