//! The ring of drawn rows: how the CPU path shows a scroll without drawing
//! the rows that moved.
//!
//! Each line of the grid keeps a fixed place, a slot, in a ring of drawn
//! rows. Grid row `y` lies in slot `(base + y) mod slots`, so a scroll by
//! `n` rows moves `base` by `n` and leaves every line in its slot. The
//! display shows a window over the ring that starts at `base`. The grid's
//! last row touches the screen's far edge, so the spare pixel lines, left
//! when the screen's length is not a whole number of rows, lie above the
//! grid's first row. The ring has one slot more than the screen has rows,
//! and that slot lies directly above the grid's first row, so the spare
//! lines are the bottom of that slot. On a grid smaller than the screen,
//! the slots the grid leaves lie above it too. The renderer draws the
//! rows of history above the screen into those slots, as it draws them
//! in every way of drawing, so the spare lines show the bottom of the
//! row above, and the border's color only where no row exists.
//!
//! The pan keeps the ring in the display's own buffer, which is one
//! screen longer than the ring along the axis the rows run down. Each
//! pixel line that lies in the ring's first screen-length has a second
//! copy, its twin, one ring's length further on, so a window that starts
//! anywhere in the ring ends inside the buffer and shows its lines in
//! order. vtium writes the copy that the window being shown holds, and
//! records, for that buffer, that the slot's other copy is stale. It draws
//! the slot's row again just before it shows a window that holds the
//! stale copy. A frame that scrolls writes one copy more. A scroll up
//! moves the window toward the ring's end, past which it shows every
//! first copy again at once, so vtium writes the first copy with each
//! twin it writes. A scroll down moves the window toward the ring's start,
//! past which it shows every twin at once, so vtium writes the twin with
//! each first copy it writes. Without that, the frame that passes the end
//! or the start would draw the whole screen. The border is drawn into both
//! copies at once, since it is a thin strip and its copies then never go
//! stale.
//!
//! The copy keeps the ring in system memory, with no twins, and copies the
//! window into a display buffer the screen's size. Both write through the
//! same filters as every other pixel the CPU path writes, and neither
//! reads the display's buffer. The scanlines and the mask that the CPU
//! path draws belong to places on the screen, not to lines, so while a
//! renderer holds them a scroll rests the window and draws the screen
//! whole, as a renderer without the ring draws the rows that moved.
//!
//! The pan and the copy move the renderer's history of drawn cells with
//! the lines, so they read which cells changed in place from the frame's
//! scroll record, and a scroll draws only the rows that came in and the
//! cells written in place.
//!
//! Some scrolls move only a range of rows and leave the rows outside it in
//! place: a scroll inside the top and bottom margins, any scroll on the
//! alternate screen, an insert or a delete of lines. One window cannot show
//! such a move, so the pan draws the moved rows again. The copy's ring is
//! ordinary memory, so the copy shifts the range's pixel rows inside it and
//! moves the history of drawn cells with them. It applies each move the
//! scroll record holds in turn, then draws only the rows that came in and
//! the cells changed in place. It never moves pixels inside the display's
//! own buffer, which the kernel maps write-combined, so reading it back is
//! slow.
//!
//! The renderer keeps one history of drawn cells for all of a display's
//! buffers. Since a line's slot is the same in every buffer, a buffer `n`
//! frames old lacks exactly the cells stamped in the last `n` frames, as
//! it does without the ring.
//!
//! References:
//! - ADR-1310 D6: the pan over a tall buffer, the twins drawn only where a window reaches them, the copy, and the window at rest.
//! - ADR-1310 D10: the grid flush to the screen's bottom edge, with the spare lines above it, which show the rows of history above the screen.
//! - ADR-1401 D2: the copy's ring in system memory, in a build with `scroll-pan`.
//! - ADR-1310 D2: the scroll record the ring reads its changes from, and its moves of a range of rows.
//! - ADR-1310 D6, "The copy applies moves": the copy shifts a range's pixel rows inside its ring, never inside the display's buffer.

use core::cell::Cell;
use std::time::Instant;

use vtium_font::Face;
use vtium_term::{Frame, LineSize, Move};

#[cfg(feature = "smooth-scroll")]
use super::pass::Plan;
use super::{DrawState, Drawn, Grid, Layout, PartialRow, Placement, Renderer};
use crate::bounds::{COPY_FRAMES, OVERSCAN_ROWS, TWIN_BUFFERS};
use crate::compose::{Area, int};
use crate::link_row::LinkRow;
use crate::target::{Orientation, Rect, Target};

#[path = "ring/tests.rs"]
#[cfg(test)]
mod tests;

/// Where the ring lies along the axis the text's rows run down: the
/// display's y axis, or its x axis on a display turned on its side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Geometry {
    /// The rows run along the display's x axis.
    turned: bool,
    /// The grid's rows count up as the buffer's coordinate grows: on a
    /// display that is upright or turned to the left. On the two others
    /// they count up as it falls.
    forward: bool,
    /// A row's length along the axis, in pixels.
    ch: u32,
    /// The ring's slots: one more than the most rows the screen holds.
    slots: u32,
    /// The screen's length along the axis.
    screen: u32,
    /// The display's length across the axis.
    across: u32,
    /// How far the grid's first row lies from the screen's edge where row
    /// numbers start: the spare lines, since the grid's last row touches
    /// the other edge.
    off: u32,
}

impl Geometry {
    /// The ring of a renderer whose layout is `l`, around the grid `g`,
    /// whose screen's rows it holds as they lie on the display.
    fn new(l: &Layout, g: &Grid) -> Geometry {
        let g = &l.screen_of(g);
        let (screen, across) = if l.orientation.turned() {
            (l.width, l.height)
        } else {
            (l.height, l.width)
        };
        let to = |v: i64| u32::try_from(v.max(0)).unwrap_or(0);
        let off = match l.orientation {
            Orientation::Normal => to(g.off_y),
            Orientation::UpsideDown => screen.saturating_sub(to(g.max_y)),
            Orientation::Right => screen.saturating_sub(to(g.max_x)),
            Orientation::Left => to(g.off_x),
        };
        Geometry {
            turned: l.orientation.turned(),
            forward: matches!(l.orientation, Orientation::Normal | Orientation::Left),
            ch: u32::try_from(l.ch).unwrap_or(1).max(1),
            slots: u32::try_from(l.max_rows)
                .unwrap_or(u32::MAX)
                .saturating_add(1)
                .saturating_add(slide_slots(l)),
            screen,
            across,
            off,
        }
    }

    /// The ring's length along the axis.
    fn period(&self) -> u32 {
        self.slots.saturating_mul(self.ch)
    }

    /// The pan's buffer's length along the axis: the ring and a screen of
    /// twins.
    fn extent(&self) -> u32 {
        self.period().saturating_add(self.screen)
    }

    /// The pan's buffer as width and height.
    fn pan_size(&self) -> (u32, u32) {
        match self.turned {
            true => (self.extent(), self.across),
            false => (self.across, self.extent()),
        }
    }

    /// Where the window starts, counted in the rows' direction from the
    /// ring's start, when grid row 0 lies in slot `base`.
    fn window(&self, base: u32) -> u32 {
        base.saturating_mul(self.ch)
    }

    /// Where the window starts in the pan's buffer, along the axis: the
    /// plane's `SRC_Y`, or `SRC_X` on a turned display.
    fn src(&self, base: u32) -> u32 {
        self.src_at(self.window(base))
    }

    /// Where a window that starts `w` lines from the ring's start, counted
    /// in the rows' direction, starts in the pan's buffer.
    fn src_at(&self, w: u32) -> u32 {
        match self.forward {
            true => w,
            false => self.period().saturating_sub(w),
        }
    }

    /// How many lines from the ring's start a window that starts `w`
    /// lines from it shows as twins: the part of the window that passes
    /// the ring's end.
    fn twins_shown_at(&self, w: u32) -> u32 {
        w.saturating_add(self.screen).saturating_sub(self.period())
    }

    /// Where the window starts, counted in the rows' direction from the
    /// ring's start, when grid row 0 lies in slot `base` and the picture
    /// shows the text `shown` lines further down the screen than the
    /// terminal puts it: the window starts `shown` lines earlier in the
    /// ring, or later where `shown` is negative.
    fn window_shown(&self, base: u32, shown: i64) -> u32 {
        let p = i64::from(self.period().max(1));
        let w = i64::from(self.window(base))
            .saturating_sub(shown)
            .rem_euclid(p);
        u32::try_from(w).unwrap_or(0)
    }

    /// The lines of the window that the display's `area` lies over,
    /// counted in the rows' direction from the window's start, cut to the
    /// window.
    #[cfg(feature = "smooth-scroll")]
    fn along(&self, area: Area) -> (i64, i64) {
        let (at, len) = match self.turned {
            true => (area.x, area.w),
            false => (area.y, area.h),
        };
        let screen = i64::from(self.screen);
        let (a, b) = match self.forward {
            true => (at, at.saturating_add(len)),
            false => (
                screen.saturating_sub(at.saturating_add(len)),
                screen.saturating_sub(at),
            ),
        };
        (a.clamp(0, screen), b.clamp(0, screen))
    }

    /// The slot that line `l` of the ring belongs to, `l` counted in the
    /// rows' direction from the ring's start.
    fn slot_of(&self, l: u32) -> u32 {
        let p = self.period();
        let from = rem(
            rem(l, p).saturating_add(p).saturating_sub(rem(self.off, p)),
            p,
        );
        from.checked_div(self.ch).unwrap_or(0)
    }

    /// How far line `l` of the ring lies into its slot.
    fn depth_in_slot(&self, l: u32) -> u32 {
        let p = self.period();
        let from = rem(
            rem(l, p).saturating_add(p).saturating_sub(rem(self.off, p)),
            p,
        );
        rem(from, self.ch)
    }

    /// Whether slot `s` holds any of the ring's lines from `a` up to `b`.
    fn slot_meets(&self, s: u32, a: u32, b: u32) -> bool {
        let p = self.period();
        let start = rem(self.off.saturating_add(s.saturating_mul(self.ch)), p);
        let end = start.saturating_add(self.ch);
        // the slot's lines, as up to two runs that do not pass the end
        let runs = [(start, end.min(p)), (0, end.saturating_sub(p))];
        runs.iter().any(|&(s0, s1)| s0 < s1 && s0 < b && a < s1)
    }

    /// The buffer coordinate `b` lies in the twins' part of the pan's
    /// buffer.
    fn in_twins(&self, b: u32) -> bool {
        match self.forward {
            true => b >= self.period(),
            false => b < self.screen,
        }
    }

    /// The first copy of the line whose twin lies at `b`.
    fn first_of(&self, b: u32) -> u32 {
        match self.forward {
            true => b.saturating_sub(self.period()),
            false => b.saturating_add(self.period()),
        }
    }

    /// The twin of the line whose first copy lies at `b`, where it has one.
    fn twin_of(&self, b: u32) -> Option<u32> {
        match self.forward {
            true => (b < self.screen).then(|| b.saturating_add(self.period())),
            false => b.checked_sub(self.period()),
        }
    }

    /// The ring's line that the first copy at `b` holds, counted in the
    /// rows' direction.
    fn line_of(&self, b: u32) -> u32 {
        match self.forward {
            true => b,
            false => self.extent().saturating_sub(1).saturating_sub(b),
        }
    }

    /// Where the buffer's coordinates from `b0` up to `b1` change part: at
    /// the ring's end and at the screen's length.
    fn split(&self, b0: u32, b1: u32) -> impl Iterator<Item = (u32, u32)> {
        let mut cuts = [self.screen, self.period()];
        cuts.sort_unstable();
        let mut at = b0;
        let mut points = cuts.into_iter().filter(move |&c| c > b0 && c < b1);
        core::iter::from_fn(move || {
            if at >= b1 {
                return None;
            }
            let next = points.next().unwrap_or(b1);
            let piece = (at, next);
            at = next;
            Some(piece)
        })
    }

    /// Where display coordinate `d` along the axis lies in the copy's
    /// ring, which holds each line once, when the window starts `w` lines
    /// from the ring's start, counted in the rows' direction:
    /// [`Geometry::window`] of the slot grid row 0 lies in, or
    /// [`Geometry::window_shown`] while the picture slides.
    fn copy_at(&self, w: u32, d: u32) -> u32 {
        let p = self.period();
        let w = rem(w, p);
        let c = match self.forward {
            true => w,
            // the ring is laid out in the buffer's direction, so the
            // window's first display line is the last of its lines
            false => rem(
                p.saturating_mul(2)
                    .saturating_sub(w)
                    .saturating_sub(rem(self.screen, p)),
                p,
            ),
        };
        rem(c.saturating_add(rem(d, p)), p)
    }
}

/// What the ring keeps from frame to frame.
#[derive(Debug, Default)]
pub(crate) struct Ring {
    /// The slot that grid row 0 lies in.
    base: u32,
    /// The scroll the next frame shows, and whether it is drawn whole.
    pending: Option<(i64, bool)>,
    /// Whether the frame being drawn reads which cells changed in place,
    /// after its lines moved, rather than at their places on the screen.
    in_place: bool,
    /// Whether the frame being drawn applied every move of rows its scroll
    /// record holds, the moves of a range of rows too, and so reads which
    /// cells still differ after them.
    after_moves: bool,
    /// The frame being planned is drawn by the copy, which can apply the
    /// moves of a range of rows inside its ring.
    copying: bool,
    /// The moves of rows the frame being planned applies one by one,
    /// oldest first, when it applies the moves of a range of rows.
    steps: Vec<Move>,
    /// The display areas whose pixels the copy moved inside its ring in
    /// the frame being drawn.
    bands: Vec<Rect>,
    /// Whether the last frame drew the hovered link's row or the link
    /// labels over the screen's cells.
    decorated: bool,
    /// For each buffer the pan remembers, the serial of the frame it holds
    /// and a bit for each slot whose twin is stale in it, then a bit for
    /// each slot whose first copy is stale in it.
    twins: Vec<(u64, Vec<u64>)>,
    /// The frame's damage in the pan's buffer.
    damage: Vec<Rect>,
    /// The rows the frame being drawn moved the lines up, or down when
    /// negative.
    moved: i64,
    /// The serial of the frame that the buffer the pan drew last holds,
    /// when that frame drew nothing and so did not count. A display that
    /// presents the frame anyway, for an overlay, makes it count
    /// ([`Renderer::pan_damage`]).
    uncounted: Option<u64>,
    /// The copy's ring in system memory, empty until the copy draws.
    pixels: Vec<u32>,
    /// The damage of the copy's last frames, the newest last.
    log: Vec<Vec<Rect>>,
    /// The areas the copy wrote into the display's buffer.
    copied: Vec<Rect>,
    /// The frame being planned is drawn on the CPU path, which draws the
    /// rows of history above the screen.
    above: bool,
    /// How many of the grid's rows above the screen exist in the frame
    /// being planned: the rows of history the frame holds above the screen,
    /// the hidden row whose ink reaches down included.
    held: usize,
    /// How many of the rows the spare lines show existed in the frame
    /// planned last.
    existed: Option<usize>,
    /// The slide's lag the next frame asks to show, in lines along the
    /// rows, positive while the picture shows the text further down than
    /// the terminal puts it ([`Renderer::set_ring_lag`]).
    #[cfg(feature = "smooth-scroll")]
    lag: i64,
    /// The display slides, so its frames write both copies of each line
    /// the pan draws: a window moved by a lag can show either.
    #[cfg(feature = "smooth-scroll")]
    slides: bool,
    /// The part of the lag the frame drawn last shows.
    #[cfg(feature = "smooth-scroll")]
    shown: i64,
    /// How far the window moved since the renderer began, in lines along
    /// the rows, toward the ring's end.
    #[cfg(feature = "smooth-scroll")]
    travel: i64,
    /// For each buffer the pan remembers, keyed as `twins` is, the lines
    /// beside its window that hold what an earlier window showed.
    #[cfg(feature = "smooth-scroll")]
    helds: Vec<(u64, Held)>,
    /// The same, for the copy's ring in system memory.
    #[cfg(feature = "smooth-scroll")]
    copy_held: Held,
    /// The window the copy showed last, and the part of the lag it showed.
    #[cfg(feature = "smooth-scroll")]
    copy_shown: Option<(u32, i64)>,
    /// Where the window the pan showed last starts in its buffer.
    #[cfg(feature = "smooth-scroll")]
    src_shown: Option<u32>,
}

impl Ring {
    /// The frame planned next is drawn on the CPU path, with the rows of
    /// history above the screen.
    pub(crate) fn draw_above(&mut self) {
        self.above = true;
    }

    /// Moves the window to the ring's start, where it holds no twin, and
    /// forgets every buffer's twins: the frame draws every row anyway, so
    /// it reads no change in place.
    fn rest(&mut self) {
        self.base = 0;
        self.in_place = false;
        self.after_moves = false;
        self.steps.clear();
        self.twins.clear();
        #[cfg(feature = "smooth-scroll")]
        {
            self.helds.clear();
            self.copy_held = Held {
                at: self.travel,
                ..Held::default()
            };
        }
    }

    /// Whether the frame being drawn reads which cells changed in place.
    pub(crate) fn in_place(&self) -> bool {
        self.in_place
    }

    /// Whether the frame being drawn reads which cells still differ once
    /// it applied every move of rows, the moves of a range of rows too.
    pub(crate) fn after_moves(&self) -> bool {
        self.after_moves
    }

    /// Takes the stale copies of the buffer being drawn, which holds the
    /// frame with serial `held`: a bit for each slot's twin, then one for
    /// each slot's first copy. A new buffer has none, and a buffer the
    /// ring does not remember has every copy stale.
    fn take_twins(&mut self, held: Option<u64>, slots: u32) -> Vec<u64> {
        let words = usize::try_from(slots.saturating_mul(2).div_ceil(64)).unwrap_or(0);
        let mut bits = match held {
            None => Vec::new(),
            Some(h) => match self.twins.iter().position(|&(k, _)| k == h) {
                Some(i) => self.twins.swap_remove(i).1,
                None => vec![u64::MAX; words],
            },
        };
        bits.resize(words, 0);
        bits
    }

    /// Keeps `bits` as the stale twins of the buffer that holds the frame
    /// with serial `key`, and forgets the oldest buffer past
    /// [`TWIN_BUFFERS`].
    fn keep_twins(&mut self, key: u64, bits: Vec<u64>) {
        self.twins.retain(|&(k, _)| k != key);
        self.twins.push((key, bits));
        if self.twins.len() > TWIN_BUFFERS
            && let Some(i) = self
                .twins
                .iter()
                .enumerate()
                .min_by_key(|(_, (k, _))| *k)
                .map(|(i, _)| i)
        {
            self.twins.swap_remove(i);
        }
        #[cfg(feature = "smooth-scroll")]
        {
            let twins = &self.twins;
            self.helds
                .retain(|(k, _)| twins.iter().any(|(t, _)| t == k));
        }
    }

    /// The lines beside the window of the buffer being drawn, which holds
    /// the frame with serial `held`, once the window moved on to where the
    /// frame shows it: none in a new buffer or one the ring does not
    /// remember, since only what a window showed in that buffer is there.
    #[cfg(feature = "smooth-scroll")]
    fn take_held(&mut self, held: Option<u64>, beyond: u32) -> Held {
        let travel = self.travel;
        let fresh = Held {
            at: travel,
            ..Held::default()
        };
        let Some(h) = held else {
            return fresh;
        };
        match self.helds.iter().position(|&(k, _)| k == h) {
            Some(i) => self.helds.swap_remove(i).1.moved(travel, beyond),
            None => fresh,
        }
    }
}

/// Whether the frame's scroll record holds a move of the whole screen
/// after a move of a range of rows, or no longer holds every move.
fn range_before_scroll(frame: &Frame<'_>) -> bool {
    let Some(moves) = frame.moves() else {
        return true;
    };
    let mut range = false;
    for m in moves {
        if m.counted && range {
            return true;
        }
        range |= !m.counted;
    }
    false
}

/// The slots the ring keeps beyond the screen's rows and the slot above
/// them, so that a slide shows the rows that left the screen: the K rows
/// of the overscan, which a slide's lag never passes.
///
/// References:
/// - ADR-1310 D2: K rows beyond the screen, the bound `OVERSCAN_ROWS`.
/// - ADR-1310 D3, rule 3: the lag never passes K rows.
#[cfg(feature = "smooth-scroll")]
fn slide_slots(_: &Layout) -> u32 {
    u32::try_from(OVERSCAN_ROWS).unwrap_or(0)
}

/// A build without `smooth-scroll` keeps no slot for a slide.
#[cfg(not(feature = "smooth-scroll"))]
fn slide_slots(_: &Layout) -> u32 {
    0
}

/// How many of a ring's lines next to the window hold what an earlier
/// window showed, on each side, in the rows' direction: the lines a slide
/// can show beyond the screen. Lines leave the window on one side as a
/// scroll moves it, and keep their pixels until the ring draws over them.
///
/// A line that left the window under a notice keeps its pixels, which
/// are drawn over the same place of the display at every frame, so it is
/// held as any other line is: the slide moves it with the rows. A line
/// that left the window under the arrow drawn in software keeps the
/// arrow's pixels, which no frame draws over, since the arrow stays where
/// it is: the buffer keeps a fence there, and a slide shows the lines up
/// to the fence and no further.
#[cfg(feature = "smooth-scroll")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Held {
    /// The lines before the window's start.
    pub(super) before: u32,
    /// The lines after the window's end.
    pub(super) after: u32,
    /// The renderer's travel ([`Ring::travel`]) when the lines were
    /// counted.
    pub(super) at: i64,
    /// The lines the buffer's last frame drew the arrow over, counted as
    /// the travel counts the window's start.
    pub(super) arrow: Option<(i64, i64)>,
    /// The fences, counted as the travel is: the line past the last line
    /// before the window that holds an earlier arrow's pixels, and the
    /// first such line after the window.
    pub(super) fences: (Option<i64>, Option<i64>),
}

#[cfg(feature = "smooth-scroll")]
impl Held {
    /// The lines held once the window moved on to `travel`, in a ring whose
    /// lines beyond the window number `beyond`. The lines the window leaves
    /// behind join one side, the lines it moves over leave the other, and
    /// the lines it draws at its far end come off the far end of the first.
    pub(super) fn moved(self, travel: i64, beyond: u32) -> Held {
        let by = travel.saturating_sub(self.at);
        let n = u32::try_from(by.unsigned_abs()).unwrap_or(u32::MAX);
        let (before, after) = match by >= 0 {
            true => {
                let after = self.after.saturating_sub(n);
                let before = self
                    .before
                    .saturating_add(n)
                    .min(beyond.saturating_sub(after));
                (before, after)
            }
            false => {
                let before = self.before.saturating_sub(n);
                let after = self
                    .after
                    .saturating_add(n)
                    .min(beyond.saturating_sub(before));
                (before, after)
            }
        };
        Held {
            before,
            after,
            at: travel,
            ..self
        }
    }

    /// The lines held once the frame drawn last into the buffer, with the
    /// arrow over [`Held::arrow`], is followed by a frame whose window at
    /// rest starts at [`Held::at`] and is `screen` lines long. The lines
    /// that came into the window since are drawn again, and the lines of
    /// that arrow that now lie beyond the window keep its pixels, so a
    /// fence goes before the nearest of them on each side.
    ///
    /// References:
    /// - ADR-1310 D4: the arrow stays where it is, and no earlier arrow shows while the rows slide.
    pub(super) fn fenced(self, screen: u32) -> Held {
        let start = self.at;
        let end = start.saturating_add(i64::from(screen));
        let (mut before, mut after) = self.fences;
        before = before.map(|f| f.min(start));
        after = after.map(|f| f.max(end));
        if let Some((a, b)) = self.arrow {
            if a < start {
                let f = b.min(start);
                before = Some(before.map_or(f, |g| g.max(f)));
            }
            if b > end {
                let f = a.max(end);
                after = Some(after.map_or(f, |g| g.min(f)));
            }
        }
        let room = |v: i64| u32::try_from(v.max(0)).unwrap_or(u32::MAX);
        Held {
            before: before.map_or(self.before, |f| {
                self.before.min(room(start.saturating_sub(f)))
            }),
            after: after.map_or(self.after, |f| {
                self.after.min(room(f.saturating_sub(end)))
            }),
            arrow: None,
            fences: (before, after),
            ..self
        }
    }

    /// The lines held once the frame drew the arrow over `lines`, counted
    /// from the window's start at rest along the rows, or drew none.
    pub(super) fn drew_arrow(self, lines: Option<(i64, i64)>) -> Held {
        let at = self.at;
        Held {
            arrow: lines.map(|(a, b)| (at.saturating_add(a), at.saturating_add(b))),
            ..self
        }
    }

    /// The part of a lag of `lag` lines that these lines can show: all of
    /// it while they reach that far, and else as far as they reach.
    fn shows(&self, lag: i64) -> i64 {
        lag.clamp(
            i64::from(self.after).saturating_neg(),
            i64::from(self.before),
        )
    }
}

/// `a` modulo `b`, and 0 for a `b` of 0.
fn rem(a: u32, b: u32) -> u32 {
    a.checked_rem(b).unwrap_or(0)
}

fn bit(bits: &[u64], s: u32) -> bool {
    let (w, b) = (usize::try_from(s / 64).unwrap_or(usize::MAX), s % 64);
    bits.get(w).is_some_and(|&v| v & (1 << b) != 0)
}

fn set_bit(bits: &mut [u64], s: u32, on: bool) {
    let (w, b) = (usize::try_from(s / 64).unwrap_or(usize::MAX), s % 64);
    if let Some(v) = bits.get_mut(w) {
        if on {
            *v |= 1 << b;
        } else {
            *v &= !(1 << b);
        }
    }
}

/// The pan's buffer as the renderer sees it: a display the screen's size,
/// whose every write lands at its place in the window over the ring.
pub(crate) struct Pan<'a, T: Target + ?Sized> {
    inner: &'a mut T,
    g: Geometry,
    /// Where the window starts in the buffer, along the axis.
    src: u32,
    /// Set while the renderer draws the border, whose twins are written
    /// with it.
    border: &'a Cell<bool>,
    /// The way the frame moved the lines: up when positive, which moves
    /// the window toward the ring's end, and down when negative, which
    /// moves it toward the ring's start.
    moved: i64,
    /// A bit for each slot whose twin is stale in this buffer, then a bit
    /// for each slot whose first copy is.
    stale: &'a mut [u64],
    /// Every write lands in both copies of its line, as the border's do:
    /// while a slide shows a window other than the one the rows are drawn
    /// for, which can show the other copy.
    both: bool,
}

impl<T: Target + ?Sized> Pan<'_, T> {
    /// Writes `pixels` at buffer coordinate `b` along the axis, at `at`
    /// across it.
    fn put(&mut self, b: u32, at: u32, pixels: &[u32]) {
        match self.g.turned {
            true => self.inner.write(b, at, pixels),
            false => self.inner.write(at, b, pixels),
        }
    }

    /// Writes the buffer's coordinates from `b0` up to `b1`, which lie in
    /// one part of the buffer, the first copy and its twin where they need
    /// it.
    fn piece(&mut self, (b0, b1): (u32, u32), at: u32, pixels: &[u32]) {
        self.put(b0, at, pixels);
        if self.g.in_twins(b0) {
            let first = self.g.first_of(b0);
            if self.border.get() || self.both || self.moved > 0 {
                // a scroll up moves the window toward the ring's end, past
                // which it shows every first copy again at once, so the
                // first copy is written with the twin rather than all in
                // the one frame that passes the end
                self.put(first, at, pixels);
            } else {
                // the first copy is stale until the slot's row is drawn
                // again for a window that shows it: a screen at rest may
                // rewrite its cells in every frame, and a scroll down shows
                // the first copies of the twins it leaves one row at a time
                let last = self.g.first_of(b1.saturating_sub(1));
                self.mark((first, last.saturating_add(1)), self.g.slots);
            }
            return;
        }
        let Some(twin) = self.g.twin_of(b0) else {
            return;
        };
        if self.border.get() || self.both || self.moved < 0 {
            // a scroll down moves the window toward the ring's start, past
            // which it shows every twin at once, so the twin is written
            // with the first copy rather than all in the one frame that
            // passes the start
            self.put(twin, at, pixels);
            return;
        }
        // the window does not show the twin: it is stale until the slot's
        // row is drawn again for a window that does
        self.mark((b0, b1), 0);
    }

    /// Marks stale in this buffer a copy of each slot that holds a line of
    /// the first copies from buffer coordinate `b0` up to `b1`: the twin
    /// with `of` at 0, the first copy with `of` at the ring's slots.
    fn mark(&mut self, (b0, b1): (u32, u32), of: u32) {
        let (l0, l1) = match self.g.forward {
            true => (b0, b1),
            false => (
                self.g.line_of(b1.saturating_sub(1)),
                self.g.line_of(b0).saturating_add(1),
            ),
        };
        let mut l = l0;
        while l < l1 {
            let s = self.g.slot_of(l);
            set_bit(self.stale, of.saturating_add(s), true);
            let into = self.g.depth_in_slot(l);
            l = l.saturating_add(self.g.ch.saturating_sub(into).max(1));
        }
    }
}

impl<T: Target + ?Sized> Target for Pan<'_, T> {
    fn write(&mut self, x: u32, y: u32, pixels: &[u32]) {
        let (d, at, len) = match self.g.turned {
            true => (x, y, pixels.len()),
            false => (y, x, 1),
        };
        if d >= self.g.screen {
            return;
        }
        let len = u32::try_from(len)
            .unwrap_or(u32::MAX)
            .min(self.g.screen.saturating_sub(d));
        let b0 = self.src.saturating_add(d);
        let g = self.g;
        for (p0, p1) in g.split(b0, b0.saturating_add(len)) {
            let run = match self.g.turned {
                true => {
                    let from = usize::try_from(p0.saturating_sub(b0)).unwrap_or(usize::MAX);
                    let to = usize::try_from(p1.saturating_sub(b0)).unwrap_or(usize::MAX);
                    pixels.get(from..to).unwrap_or(&[])
                }
                false => pixels,
            };
            self.piece((p0, p1), at, run);
        }
    }
}

/// What draws over the pan's window in the display's coordinates, as
/// vtium's notices do: each write lands at its place in the window, and in
/// the line's other copy where it has one, as the border's writes do. A
/// line's twin that is not stale then always holds what its first copy
/// holds, whichever copy a later window shows.
///
/// While a slide shows a window other than the one the rows are drawn for,
/// the notices are drawn over the lines beyond the window at rest too, so
/// that they stand whole at their places. Those lines hold rows that left
/// the screen, and keep the notices' pixels as they slide on, as the lines
/// that left the screen under a notice do.
struct Over<'a, T: Target + ?Sized> {
    inner: &'a mut T,
    g: Geometry,
    src: u32,
}

impl<T: Target + ?Sized> Target for Over<'_, T> {
    fn write(&mut self, x: u32, y: u32, pixels: &[u32]) {
        let both = Cell::new(true);
        let mut pan = Pan {
            inner: &mut *self.inner,
            g: self.g,
            src: self.src,
            border: &both,
            moved: 0,
            stale: &mut [],
            both: true,
        };
        pan.write(x, y, pixels);
    }
}

/// The copy's ring in system memory, as the renderer sees it: a display
/// the screen's size, whose every write lands at its place in the ring.
struct CopyRing<'a> {
    pixels: &'a mut [u32],
    g: Geometry,
    base: u32,
}

impl Target for CopyRing<'_> {
    fn write(&mut self, x: u32, y: u32, pixels: &[u32]) {
        let g = self.g;
        let p = g.period();
        if g.turned {
            if x >= g.screen || y >= g.across {
                return;
            }
            let len = u32::try_from(pixels.len())
                .unwrap_or(u32::MAX)
                .min(g.screen.saturating_sub(x));
            let row = to_usize(y).saturating_mul(to_usize(p));
            let mut done = 0u32;
            while done < len {
                let b = g.copy_at(g.window(self.base), x.saturating_add(done));
                let n = len.saturating_sub(done).min(p.saturating_sub(b)).max(1);
                let at = row.saturating_add(to_usize(b));
                let src = pixels.get(to_usize(done)..to_usize(done.saturating_add(n)));
                if let (Some(dst), Some(src)) = (
                    self.pixels
                        .get_mut(at..at.saturating_add(src.map_or(0, <[u32]>::len))),
                    src,
                ) {
                    dst.copy_from_slice(src);
                }
                done = done.saturating_add(n);
            }
        } else {
            if y >= g.screen || x >= g.across {
                return;
            }
            let b = g.copy_at(g.window(self.base), y);
            let n = to_usize(g.across.saturating_sub(x)).min(pixels.len());
            let at = to_usize(b)
                .saturating_mul(to_usize(g.across))
                .saturating_add(to_usize(x));
            if let (Some(dst), Some(src)) = (
                self.pixels.get_mut(at..at.saturating_add(n)),
                pixels.get(..n),
            ) {
                dst.copy_from_slice(src);
            }
        }
    }
}

fn to_usize(v: u32) -> usize {
    usize::try_from(v).unwrap_or(usize::MAX)
}

/// Copies the display area `r` of the window that starts `w` lines into
/// the copy's ring `pixels` into `target`.
fn copy_out(pixels: &[u32], g: Geometry, w: u32, r: Rect, target: &mut impl Target) {
    let p = g.period();
    let (x1, y1) = (r.x.saturating_add(r.width), r.y.saturating_add(r.height));
    for y in r.y..y1 {
        if g.turned {
            let row = to_usize(y).saturating_mul(to_usize(p));
            let mut x = r.x;
            while x < x1.min(g.screen) {
                let b = g.copy_at(w, x);
                let n = x1
                    .min(g.screen)
                    .saturating_sub(x)
                    .min(p.saturating_sub(b))
                    .max(1);
                let at = row.saturating_add(to_usize(b));
                if let Some(src) = pixels.get(at..at.saturating_add(to_usize(n))) {
                    target.write(x, y, src);
                }
                x = x.saturating_add(n);
            }
        } else if y < g.screen {
            let b = g.copy_at(w, y);
            let n = to_usize(r.width.min(g.across.saturating_sub(r.x)));
            let at = to_usize(b)
                .saturating_mul(to_usize(g.across))
                .saturating_add(to_usize(r.x));
            if let Some(src) = pixels.get(at..at.saturating_add(n)) {
                target.write(r.x, y, src);
            }
        }
    }
}

/// Moves the pixels of the copy's ring `pixels` that show the display
/// area `band` by `by` lines along the axis the rows run down, toward
/// higher display coordinates where `by` is positive, with the window over
/// the ring where grid row 0 lies in slot `base`. The lines that move past
/// the band's edge are dropped, and those the move leaves at its other
/// edge keep what they held. Each line is copied once, in the order that
/// reads every line before a copy writes over it.
fn shift_band(pixels: &mut [u32], g: Geometry, base: u32, band: Rect, by: i64) {
    let (d0, d1, a0, a1) = match g.turned {
        true => (
            band.x,
            band.x.saturating_add(band.width),
            band.y,
            band.y.saturating_add(band.height),
        ),
        false => (
            band.y,
            band.y.saturating_add(band.height),
            band.x,
            band.x.saturating_add(band.width),
        ),
    };
    let d1 = d1.min(g.screen);
    let a1 = a1.min(g.across);
    let distance = u32::try_from(by.unsigned_abs()).unwrap_or(u32::MAX);
    if distance == 0 || d1.saturating_sub(d0) <= distance || a0 >= a1 {
        return;
    }
    let p = g.period();
    let len = to_usize(a1.saturating_sub(a0));
    let size = pixels.len();
    // copies a run of `k` lines that lies in one piece of the ring at its
    // source, from ring line `from`, and at its destination, ring line `to`
    let mut run = |from: u32, to: u32, k: u32| {
        let (from, to, k, a0) = (to_usize(from), to_usize(to), to_usize(k), to_usize(a0));
        let fits = |at: usize, n: usize| at.saturating_add(n) <= size;
        if g.turned {
            // a line is a column of the ring, which lies along each row
            let p = to_usize(p);
            for y in a0..a0.saturating_add(len) {
                let row = y.saturating_mul(p);
                let (src, dst) = (row.saturating_add(from), row.saturating_add(to));
                if fits(src, k) && fits(dst, k) {
                    pixels.copy_within(src..src.saturating_add(k), dst);
                }
            }
            return;
        }
        // a line is a row of the ring; the lines of a run are copied in the
        // order the run moves, so none is written before it is read
        let across = to_usize(g.across);
        for j in 0..k {
            let i = match by < 0 {
                true => j,
                false => k.saturating_sub(1).saturating_sub(j),
            };
            let at = |line: usize| {
                line.saturating_add(i)
                    .saturating_mul(across)
                    .saturating_add(a0)
            };
            let (src, dst) = (at(from), at(to));
            if fits(src, len) && fits(dst, len) {
                pixels.copy_within(src..src.saturating_add(len), dst);
            }
        }
    };
    if by < 0 {
        // the lines move to lower coordinates: from the band's start on
        let end = d1.saturating_sub(distance);
        let mut at = d0;
        while at < end {
            let to = g.copy_at(g.window(base), at);
            let from = g.copy_at(g.window(base), at.saturating_add(distance));
            let k = end
                .saturating_sub(at)
                .min(p.saturating_sub(to))
                .min(p.saturating_sub(from))
                .max(1);
            run(from, to, k);
            at = at.saturating_add(k);
        }
    } else {
        // the lines move to higher coordinates: from the band's end back
        let start = d0.saturating_add(distance);
        let mut end = d1;
        while end > start {
            let last = end.saturating_sub(1);
            let to = g.copy_at(g.window(base), last);
            let from = g.copy_at(g.window(base), last.saturating_sub(distance));
            let k = end
                .saturating_sub(start)
                .min(to.saturating_add(1))
                .min(from.saturating_add(1))
                .max(1);
            run(
                from.saturating_add(1).saturating_sub(k),
                to.saturating_add(1).saturating_sub(k),
                k,
            );
            end = end.saturating_sub(k);
        }
    }
}

impl<F: Face> Renderer<F> {
    /// Sets the slide's lag that the frames [`Renderer::draw_pan`] and
    /// [`Renderer::draw_copy`] draw next show, `None` on a display that
    /// does not slide. The lag is in the display's pixels along the rows:
    /// positive while new output slides the text up, so
    /// the picture shows the text further down than the terminal puts it,
    /// and negative while the view slides back through the scrollback. The
    /// rows are drawn where they lie at rest, and the window shown moves
    /// by the lag: the pan shows another part of its buffer, and the copy
    /// copies another part of its ring. The lines the lag brings into
    /// sight beyond the screen are those that left it, which the ring
    /// keeps until it draws over them. A frame shows as much of the lag as
    /// those lines reach, and none of it where the pan's buffer holds a
    /// stale copy of one of them. A lag of 0 shows the window at rest. On a
    /// display that slides, the pan writes both copies of each line it
    /// draws, at rest too, so that a later window moved by a lag finds
    /// every line it shows in the copy it shows. `None`, the default,
    /// draws as a renderer that never slides.
    ///
    /// References:
    /// - ADR-1310 D6: the row slot on the CPU path, by the pan over a tall buffer, and the copy where the driver refuses the pan.
    /// - ADR-1310 D2, "The offset is the renderer's": the lag is the display's state, read in the turn that takes the snapshot.
    /// - ADR-1310 D4: the grid's rows slide, and the notices and the arrow stay.
    #[cfg(feature = "smooth-scroll")]
    pub fn set_ring_lag(&mut self, lag: Option<i64>) {
        self.ring.slides = lag.is_some();
        self.ring.lag = lag.unwrap_or(0);
    }

    /// The frame that ends a slide draws the spare lines again: the rows
    /// that left the screen slid through them, where the border's color or
    /// the rows of history stand at rest.
    ///
    /// References:
    /// - ADR-1310 D10 and D12: the rows slide through the spare lines, which show the border's color or the rows of history again at rest.
    #[cfg(feature = "smooth-scroll")]
    fn rest_after_slide(&mut self) {
        if self.ring.lag != 0 || self.ring.shown == 0 {
            return;
        }
        let Some(g) = self.grid else {
            return;
        };
        let g = self.layout.screen_of(&g);
        for r in self.layout.bars(&g).into_iter().flatten() {
            self.touched.push(r);
        }
    }

    /// `state` for a frame drawn for the window at rest while a slide shows
    /// the window moved by `lag` lines, on a screen of `rows` rows: the
    /// arrow drawn in software goes where that window shows its place, so
    /// it stays still while the rows slide. An arrow whose place lies
    /// beyond the screen's rows in that window, over the lines that left
    /// the screen, hides, since its cells are not drawn. The lag a frame
    /// shows keeps the place on the rows ([`Renderer::arrow_room`]), so
    /// only the lag asked, before the frame knows what it shows, hides it.
    ///
    /// References:
    /// - ADR-1310 D4: the mouse arrow stays where it is while the text slides.
    #[cfg(feature = "smooth-scroll")]
    fn slid_state(&self, state: &DrawState, lag: i64, rows: usize) -> DrawState {
        if lag == 0 {
            return *state;
        }
        let end = int(rows).saturating_mul(self.layout.ch);
        let pointer = state.pointer.and_then(|(x, y)| {
            let y = i64::from(y).checked_sub(lag).filter(|&y| y < end)?;
            Some((x, u32::try_from(y).ok()?))
        });
        DrawState { pointer, ..*state }
    }

    /// The lags, least and most, that a frame may show with the arrow
    /// drawn in software that `state` places on `grid` still whole at its
    /// place: its place in the window moved by the lag lies on the lines
    /// of the window at rest, which the frame draws, and its tip on the
    /// screen's rows. Any lag with no arrow. A frame that shows less of
    /// the lag keeps the arrow whole rather than hide it.
    ///
    /// References:
    /// - ADR-1310 D4: the mouse arrow stays where it is while the text slides.
    #[cfg(feature = "smooth-scroll")]
    fn arrow_room(&self, grid: &Grid, state: &DrawState, g: &Geometry) -> (i64, i64) {
        let Some((x, y)) = state.pointer else {
            return (i64::MIN, i64::MAX);
        };
        let Some(p) = self.place_pointer(grid, (x, y)) else {
            return (i64::MIN, i64::MAX);
        };
        let rows = self.layout.screen_of(grid).rows;
        let end = int(rows).saturating_mul(self.layout.ch);
        let tip = i64::from(y);
        if tip >= end {
            return (0, 0);
        }
        let (a, b) = g.along(p.at);
        let screen = i64::from(g.screen);
        (
            b.saturating_sub(screen)
                .max(tip.saturating_sub(end).saturating_add(1)),
            a.min(tip),
        )
    }

    /// The lag a frame asks to show before it knows how much the lines
    /// beside its window can show: none in a frame drawn `whole`, beside
    /// whose window no line holds a row.
    #[cfg(feature = "smooth-scroll")]
    fn asked_lag(&self, whole: bool) -> i64 {
        if whole { 0 } else { self.ring.lag }
    }

    /// Moves the arrow that `plan` placed for the lag asked to where the
    /// window shows its place once the frame shows `shown` lines of the
    /// lag, as after a frame drawn whole or a count the scroll record does
    /// not state, where the lines beside the window show less of it than
    /// asked. The cells under both places are drawn again, and the border
    /// where the arrow reaches into it. Gives `given`, the frame's state,
    /// for the window shown.
    ///
    /// References:
    /// - ADR-1310 D4: the mouse arrow stays where it is while the text slides.
    #[cfg(feature = "smooth-scroll")]
    fn arrow_at_shown(&mut self, plan: &mut Plan, given: &DrawState, shown: i64) -> DrawState {
        let rows = self.layout.screen_of(&plan.grid).rows;
        let state = self.slid_state(given, shown, rows);
        let pointer = state
            .pointer
            .and_then(|p| self.place_pointer(&plan.grid, p));
        if pointer != plan.pointer {
            for p in [plan.pointer, pointer].into_iter().flatten() {
                self.stamp_pointer(&p);
            }
            self.pointer = pointer;
            plan.pointer = pointer;
            plan.full = self.cells.border_stale();
            plan.border = match plan.full {
                true => Vec::new(),
                false => self.cells.stale_border_areas().collect(),
            };
        }
        state
    }

    /// The part of the slide's lag that the frame [`Renderer::draw_pan`]
    /// or [`Renderer::draw_copy`] drew last shows, in the display's pixels
    /// along the rows.
    #[cfg(feature = "smooth-scroll")]
    pub fn ring_lag_shown(&self) -> i64 {
        self.ring.shown
    }

    /// The size of the display buffer that [`Renderer::draw_pan`] draws
    /// into, as width and height: the ring of rows, one more than the
    /// screen holds, and one screen more for the twins, along the axis
    /// the rows run down. That is the height on an upright display and the
    /// width on a display turned on its side.
    pub fn pan_buffer_size(&self) -> (u32, u32) {
        Geometry::new(&self.layout, &Grid::default()).pan_size()
    }

    /// The bytes the copy's ring in system memory holds once
    /// [`Renderer::draw_copy`] has drawn: the ring of rows, one more than
    /// the screen holds, at four bytes a pixel.
    pub fn copy_ring_bytes(&self) -> usize {
        let g = Geometry::new(&self.layout, &Grid::default());
        to_usize(g.period())
            .saturating_mul(to_usize(g.across))
            .saturating_mul(4)
    }

    /// Draws `frame` into `target`, a buffer `age` frames old of the size
    /// [`Renderer::pan_buffer_size`] gives, as [`Renderer::draw`] draws.
    /// The screen's lines moved `scrolled` rows up since the frame drawn
    /// last, or down when `scrolled` is negative. A line keeps its pixels
    /// where they lie in the ring, so only the rows that came in and the
    /// cells that changed are drawn. Pass the count the frame's
    /// [`Frame::scrolled`] states. A frame whose record states another
    /// count, or cannot say, is drawn whole. When `whole` says the frame
    /// changes every cell, as a switch between the main and the alternate
    /// screen or a clear does, the window moves back to the ring's start,
    /// where it holds no twin. A jump past the screen's rows and a frame
    /// drawn whole for another reason do too.
    ///
    /// Returns what the frame drew, its damage in the buffer's own
    /// coordinates, and where the window starts in the buffer along the
    /// axis the rows run down: `SRC_Y`, or `SRC_X` on a turned display.
    /// Every frame of a renderer has to be drawn this way once one is, or
    /// the renderer's history forgotten ([`Renderer::forget_history`]).
    ///
    /// References:
    /// - ADR-1310 D6: the pan over a tall buffer and the window at rest.
    #[expect(
        clippy::disallowed_methods,
        reason = "the render timer's CPU time per frame"
    )]
    pub fn draw_pan(
        &mut self,
        frame: &Frame<'_>,
        target: &mut impl Target,
        age: u32,
        state: &DrawState,
        scrolled: i64,
        whole: bool,
    ) -> (Drawn<'_>, u32) {
        let start = Instant::now();
        #[cfg(feature = "gpu")]
        self.gpu.drew_on_cpu();
        self.ring.pending = Some((scrolled, whole));
        self.ring.uncounted = None;
        self.ring.draw_above();
        #[cfg(feature = "smooth-scroll")]
        self.rest_after_slide();
        // the arrow goes where the window the slide asks for shows its
        // place, and moves once the frame knows how much of the lag it shows
        #[cfg(feature = "smooth-scroll")]
        let asked = self.slid_state(state, self.asked_lag(whole), frame.rows());
        #[cfg(feature = "smooth-scroll")]
        let (state, given) = (&asked, state);
        #[cfg_attr(
            not(feature = "smooth-scroll"),
            expect(unused_mut, reason = "no slide moves the arrow")
        )]
        let mut plan = self.plan(frame, age, state);
        let g = Geometry::new(&self.layout, &plan.grid);
        let base = self.ring.base;
        let held = self.cells.held();
        let mut stale = self.ring.take_twins(held, g.slots);
        // the part of the slide's lag that the lines beside this buffer's
        // window can show, where none of them is a stale copy
        #[cfg(feature = "smooth-scroll")]
        let (lines, shown) = {
            let beyond = g.period().saturating_sub(g.screen);
            let lines = self.ring.take_held(held, beyond).fenced(g.screen);
            let (least, most) = self.arrow_room(&plan.grid, given, &g);
            let shown = lines.shows(self.ring.lag).clamp(least, most);
            let w = g.window_shown(base, shown);
            match shown != 0 && self.beyond_stale(&g, &plan.grid, &stale, w) {
                true => (lines, 0),
                false => (lines, shown),
            }
        };
        #[cfg(not(feature = "smooth-scroll"))]
        let shown = 0i64;
        #[cfg(feature = "smooth-scroll")]
        let placed = self.arrow_at_shown(&mut plan, given, shown);
        #[cfg(feature = "smooth-scroll")]
        let lines = lines.drew_arrow(plan.pointer.map(|p| g.along(p.at)));
        #[cfg(feature = "smooth-scroll")]
        let state = &placed;
        let w = g.window_shown(base, shown);
        #[cfg(feature = "smooth-scroll")]
        let both = self.ring.slides || shown != 0;
        #[cfg(not(feature = "smooth-scroll"))]
        let both = false;
        self.draw_stale_twins(&g, &plan.grid, &mut stale, (w, both));
        let flag = Cell::new(false);
        let painted = {
            let mut pan = Pan {
                inner: target,
                g,
                src: g.src(base),
                border: &flag,
                moved: self.ring.moved,
                stale: &mut stale,
                both,
            };
            self.paint_through(&plan, frame, state, &mut pan, Some(&flag))
        };
        let ((cells, rows), missing) = painted;
        let stats = self.finish(&plan, (cells, rows), missing, start).stats;
        let drawn_at = g.src(base);
        self.ring.damage.clear();
        for &r in self.cells.damage() {
            buffer_rects(&g, drawn_at, r, &mut self.ring.damage);
        }
        let src = g.src_at(w);
        // a window the display did not show last is presented even where
        // the frame drew nothing, so the frame counts
        #[cfg(feature = "smooth-scroll")]
        let moves = self.ring.src_shown.replace(src).is_some_and(|s| s != src);
        #[cfg(not(feature = "smooth-scroll"))]
        let moves = false;
        // a frame that drew nothing does not count, and the buffer still
        // holds the frame it held, unless the display presents it anyway
        let key = match (self.cells.damage().is_empty(), moves) {
            (true, false) => {
                self.ring.uncounted = held;
                held
            }
            (true, true) => {
                self.cells.count_presented();
                Some(self.cells.serial())
            }
            (false, _) => Some(self.cells.serial()),
        };
        #[cfg(feature = "smooth-scroll")]
        {
            self.ring.shown = shown;
            if let Some(key) = key {
                self.ring.helds.retain(|&(k, _)| k != key);
                self.ring.helds.push((key, lines));
            }
        }
        if let Some(key) = key {
            self.ring.keep_twins(key, stale);
        }
        (
            Drawn {
                damage: &self.ring.damage,
                stats,
            },
            src,
        )
    }

    /// A target over `target`, the buffer [`Renderer::draw_pan`] drew the
    /// last frame into, that draws in the display's coordinates, as
    /// vtium's notices and the on-screen display do. Each pixel lands
    /// where the window shows that place of the display, and in the line's
    /// other copy too, so whichever copy a later window shows holds it.
    ///
    /// The pixels stay on their lines in the ring, and a scroll moves them
    /// with the lines. So pass the cells under each area drawn through this
    /// target, which [`Renderer::pan_rows_under`] gives, to
    /// [`Renderer::redraw_area`] after every frame it is drawn over, not
    /// only when the overlay changes or goes: the renderer then stamps the
    /// cells under it, moves those stamps with the lines on a scroll, and
    /// the next frame draws them again wherever the lines went. The area's
    /// damage in the buffer is what [`Renderer::pan_damage`] gives.
    ///
    /// Over the copy, draw straight into the display's buffer instead: the
    /// copy writes the whole window again when it moves.
    ///
    /// References:
    /// - ADR-1310 D6: the pan's two copies of a line, and the window over them.
    pub fn pan_overlay<'a, T: Target + ?Sized>(
        &self,
        target: &'a mut T,
    ) -> impl Target + use<'a, T, F> {
        let g = Geometry::new(&self.layout, &self.grid.unwrap_or_default());
        Over {
            inner: target,
            g,
            src: self.shown_src(&g),
        }
    }

    /// Where the window the frame drawn last shows starts in the pan's
    /// buffer: the window its rows were drawn for, moved by the part of
    /// the slide's lag it shows.
    fn shown_src(&self, g: &Geometry) -> u32 {
        g.src_at(g.window_shown(self.ring.base, self.shown_lag()))
    }

    /// The part of the slide's lag the frame drawn last shows, in lines
    /// along the rows: 0 in a build without `smooth-scroll`.
    fn shown_lag(&self) -> i64 {
        #[cfg(feature = "smooth-scroll")]
        return self.ring.shown;
        #[cfg(not(feature = "smooth-scroll"))]
        0
    }

    /// How far a place on the display lies, along the axis, from the place
    /// whose line the window drawn at rest shows there: positive where the
    /// window shown lies further along the buffer.
    fn shown_shift(&self, g: &Geometry) -> i64 {
        match g.forward {
            true => self.shown_lag().saturating_neg(),
            false => self.shown_lag(),
        }
    }

    /// The display's places along the axis whose lines lie in the window
    /// the rows are drawn for, in the window the frame drawn last shows.
    fn kept(&self, g: &Geometry) -> (u32, u32) {
        let screen = i64::from(g.screen);
        let d = self.shown_shift(g);
        let cut = |v: i64| u32::try_from(v.clamp(0, screen)).unwrap_or(0);
        (cut(d.saturating_neg()), cut(screen.saturating_sub(d)))
    }

    /// The part of the display area `area`, as the window the pan showed
    /// last shows it, whose lines lie in the window the rows are drawn
    /// for, at its place in that window: where the cells under an overlay
    /// drawn through [`Renderer::pan_overlay`] lie. While no slide moves
    /// the window shown, that is `area` itself. `None` where no part of it
    /// does.
    ///
    /// References:
    /// - ADR-1310 D4: the notices and the arrow stay at their places while the grid slides.
    pub fn pan_rows_under(&self, area: Rect) -> Option<Rect> {
        let g = Geometry::new(&self.layout, &self.grid.unwrap_or_default());
        let area = cut_along(&g, area, self.kept(&g))?;
        let d = self.shown_shift(&g);
        let shift = |v: u32| u32::try_from(i64::from(v).saturating_add(d)).unwrap_or(0);
        Some(match g.turned {
            true => Rect {
                x: shift(area.x),
                ..area
            },
            false => Rect {
                y: shift(area.y),
                ..area
            },
        })
    }

    /// The areas of the pan's buffer that drawing over the display area
    /// `area` through [`Renderer::pan_overlay`] writes: where the window
    /// shows it, and its other copy where it has one. A display presents
    /// them as damage beside the frame's own, so call this for each area
    /// drawn over a frame the display presents, and only then.
    ///
    /// When the frame drew nothing of its own, it does not count as a
    /// frame: the buffer still holds the frame it held. The display then
    /// presents it for the overlay alone, so this call makes the frame
    /// count after all. The renderer's history and its record of the stale
    /// copies then follow the buffers the display really presents.
    pub fn pan_damage(&mut self, area: Rect) -> Vec<Rect> {
        let g = Geometry::new(&self.layout, &self.grid.unwrap_or_default());
        let (w, h) = (self.layout.width, self.layout.height);
        // only the part of the area on the display is written
        let (x, y) = (area.x.min(w), area.y.min(h));
        let area = Rect {
            x,
            y,
            width: area.width.min(w.saturating_sub(x)),
            height: area.height.min(h.saturating_sub(y)),
        };
        let mut out = Vec::new();
        if area.area() > 0 {
            buffer_rects(&g, self.shown_src(&g), area, &mut out);
        }
        if !out.is_empty()
            && let Some(held) = self.ring.uncounted.take()
        {
            // both halves keep the frames after this one cheap: without
            // the serial, the next buffer's age names a frame older than
            // it holds; without the new key, this buffer's record waits
            // under a frame no buffer holds. Either way a buffer finds no
            // record of its stale copies, takes every copy as stale and
            // draws the whole screen
            self.cells.count_presented();
            let serial = self.cells.serial();
            if let Some(entry) = self.ring.twins.iter_mut().find(|(k, _)| *k == held) {
                entry.0 = serial;
            }
            #[cfg(feature = "smooth-scroll")]
            if let Some(entry) = self.ring.helds.iter_mut().find(|(k, _)| *k == held) {
                entry.0 = serial;
            }
        }
        out
    }

    /// Draws `frame` into the copy's ring in system memory, then copies
    /// the window over it into `target`, a display buffer `age` frames old
    /// of the screen's size, as [`Renderer::draw`] draws. `scrolled` and
    /// `whole` say what [`Renderer::draw_pan`] says. The copy writes the
    /// areas that changed in the last `age` frames, which is the whole
    /// window when it moved in those frames, and returns them as the
    /// frame's damage. Every frame of a renderer has to be drawn this way
    /// once one is, or the renderer's history forgotten.
    ///
    /// References:
    /// - ADR-1310 D6: the copy, where the driver refuses the pan.
    /// - ADR-1401 D2: the copy keeps its ring in system memory.
    #[expect(
        clippy::disallowed_methods,
        reason = "the render timer's CPU time per frame"
    )]
    pub fn draw_copy(
        &mut self,
        frame: &Frame<'_>,
        target: &mut impl Target,
        age: u32,
        state: &DrawState,
        scrolled: i64,
        whole: bool,
    ) -> Drawn<'_> {
        let start = Instant::now();
        #[cfg(feature = "gpu")]
        self.gpu.drew_on_cpu();
        let size = self.copy_ring_bytes() / 4;
        // the ring is one buffer that holds every frame drawn into it
        let ring_age = match self.ring.pixels.len() == size {
            true => 1,
            false => {
                self.ring.pixels.clear();
                self.ring.pixels.resize(size, 0);
                self.ring.log.clear();
                0
            }
        };
        #[cfg_attr(
            not(feature = "smooth-scroll"),
            expect(unused_variables, reason = "no slide")
        )]
        let fresh = ring_age == 0;
        self.ring.pending = Some((scrolled, whole));
        self.ring.copying = true;
        let before = self.ring.base;
        self.ring.draw_above();
        #[cfg(feature = "smooth-scroll")]
        self.rest_after_slide();
        #[cfg(feature = "smooth-scroll")]
        let asked = self.slid_state(state, self.asked_lag(whole), frame.rows());
        #[cfg(feature = "smooth-scroll")]
        let (state, given) = (&asked, state);
        #[cfg_attr(
            not(feature = "smooth-scroll"),
            expect(unused_mut, reason = "no slide moves the arrow")
        )]
        let mut plan = self.plan(frame, ring_age, state);
        let g = Geometry::new(&self.layout, &plan.grid);
        let base = self.ring.base;
        // the part of the slide's lag that the lines beside the window can
        // show; a new ring holds nothing beside it
        #[cfg(feature = "smooth-scroll")]
        let shown = {
            let beyond = g.period().saturating_sub(g.screen);
            let lines = match fresh {
                true => Held {
                    at: self.ring.travel,
                    ..Held::default()
                },
                false => core::mem::take(&mut self.ring.copy_held).moved(self.ring.travel, beyond),
            }
            .fenced(g.screen);
            let (least, most) = self.arrow_room(&plan.grid, given, &g);
            let shown = lines.shows(self.ring.lag).clamp(least, most);
            self.ring.copy_held = lines;
            shown
        };
        #[cfg(not(feature = "smooth-scroll"))]
        let shown = 0i64;
        #[cfg(feature = "smooth-scroll")]
        let placed = self.arrow_at_shown(&mut plan, given, shown);
        #[cfg(feature = "smooth-scroll")]
        {
            self.ring.copy_held = self
                .ring
                .copy_held
                .drew_arrow(plan.pointer.map(|p| g.along(p.at)));
        }
        #[cfg(feature = "smooth-scroll")]
        let state = &placed;
        let w = g.window_shown(base, shown);
        // the window shown moved when the rows did, or when the part of the
        // lag it shows changed
        #[cfg(feature = "smooth-scroll")]
        let slid = self
            .ring
            .copy_shown
            .replace((base, shown))
            .map_or(0, |(_, s)| s)
            != shown;
        #[cfg(feature = "smooth-scroll")]
        {
            self.ring.shown = shown;
        }
        #[cfg(not(feature = "smooth-scroll"))]
        let slid = false;
        let mut pixels = core::mem::take(&mut self.ring.pixels);
        let painted = {
            let mut ring = CopyRing {
                pixels: &mut pixels,
                g,
                base,
            };
            self.paint_through(&plan, frame, state, &mut ring, None)
        };
        let ((cells, rows), missing) = painted;
        let stats = self.finish(&plan, (cells, rows), missing, start).stats;
        let screen = Rect {
            x: 0,
            y: 0,
            width: self.layout.width,
            height: self.layout.height,
        };
        // the copy's damage log holds one entry for each frame the display
        // swaps in, the newest last; this frame's entry is the area it
        // changed, which may be none, or the whole screen when the window
        // moved, since every pixel of the screen then shows another line.
        // The rows a move of a range of rows shifted inside the ring show
        // other lines too, so their area joins the entry
        self.ring.copied.clear();
        let entry = match self.ring.base == before && !slid {
            true => {
                let mut e = self.cells.damage().to_vec();
                e.extend_from_slice(&self.ring.bands);
                e
            }
            false => vec![screen],
        };
        self.ring.log.push(entry);
        if self.ring.log.len() > COPY_FRAMES {
            self.ring.log.remove(0);
        }
        // a buffer `age` frames old lacks what the last `age` frames
        // changed, and the whole window when one of them moved it
        let n = to_usize(age);
        let log = &self.ring.log;
        let lacking = log.iter().skip(log.len().saturating_sub(n)).flatten();
        if n == 0 || n > log.len() || lacking.clone().any(|&r| r == screen) {
            self.ring.copied.push(screen);
        } else {
            self.ring.copied.extend(lacking.copied());
        }
        if self.ring.copied.is_empty() {
            // nothing to copy: the display keeps the buffer it shows
            self.ring.log.pop();
        }
        for &r in &self.ring.copied {
            copy_out(&pixels, g, w, r, target);
        }
        self.ring.pixels = pixels;
        Drawn {
            damage: &self.ring.copied,
            stats,
        }
    }

    /// The scroll that the frame being planned shows: whether it rests the
    /// window and draws the frame whole, and how many rows its lines
    /// moved. A frame not drawn through the ring moves nothing.
    ///
    /// A frame drawn through the ring moves the history of what was drawn
    /// by those rows, so it reads which cells changed in place, as the
    /// frame's scroll record states them once the lines moved: the rows
    /// that came in and the cells written in place. A one-line scroll then
    /// draws one row, not every row that moved.
    ///
    /// That holds only while the record states the scroll the ring moves
    /// by. When it states another, or cannot say, the lines' pixels would
    /// stand where the record does not put them, and neither the changes
    /// in place nor those at the cells' places on the screen would say
    /// which rows to draw. Such a frame rests the window and draws whole,
    /// so a caller that passes the wrong count costs a redraw and never
    /// shows a wrong picture. A frame whose lines move while the renderer
    /// holds spatial filters for the CPU path rests and draws whole too:
    /// scanlines and the mask belong to places on the screen, not to
    /// lines, so a line that kept its pixels would carry them along.
    ///
    /// References:
    /// - ADR-1310 D2: the scroll record, and the changes it states in place.
    /// - ADR-1304 D3, the maintainer's decision of 2026-11-30: scanlines and the mask on the CPU path, functions of a pixel's place in the upright frame and on the panel.
    pub(super) fn ring_scroll(&mut self, frame: &Frame<'_>, grid: &Grid) -> (bool, i64) {
        self.ring.in_place = false;
        self.ring.after_moves = false;
        self.ring.steps.clear();
        self.ring.bands.clear();
        self.ring.moved = 0;
        let copying = core::mem::take(&mut self.ring.copying);
        let Some((n, whole)) = self.ring.pending.take() else {
            return (false, 0);
        };
        let agrees = frame
            .scrolled()
            .is_some_and(|s| i64::try_from(s).is_ok_and(|s| s == n));
        // the hovered link's row and the link labels stand at places on
        // the screen, not on lines, so a scroll under them draws whole
        let decorated = LinkRow::new(frame, grid.cols, grid.rows).is_some();
        let was = core::mem::replace(&mut self.ring.decorated, decorated);
        let rows = u64::try_from(grid.rows).unwrap_or(u64::MAX);
        let moved = n != 0;
        // the CPU path's spatial filters read each pixel's place on the
        // screen, so lines that keep their pixels as they move would carry
        // the scanlines and the mask with them
        #[cfg(feature = "filters")]
        let placed = !self.spatial_cpu.is_empty();
        #[cfg(not(feature = "filters"))]
        let placed = false;
        let mut rest =
            whole || !agrees || (moved && (n.unsigned_abs() >= rows || decorated || was || placed));
        // the copy moves a range of rows inside its ring, unless the frame
        // draws over the rows something that stands at places on the
        // screen: then the rows a move carried are drawn again where they
        // now lie, as the pan draws them
        if copying && !rest && !(decorated || was || placed) {
            self.take_moves(frame, grid, n);
        }
        // a ring that does not apply the moves of a range of rows draws a
        // line such a move carried or brought in again where the line now
        // lies on the screen. A scroll of the whole screen after the move
        // can take the line above the screen, where a row reads as changed
        // only in a frame drawn whole, so the ring would show the pixels
        // its slot held before the move. Such a frame is drawn whole, and
        // so is one whose record no longer holds every move
        if !rest && !self.ring.after_moves && range_before_scroll(frame) {
            rest = true;
        }
        self.ring.in_place = !rest;
        (rest, n)
    }

    /// Takes the moves of rows that the frame's scroll record holds since
    /// the frame the copy drew last, to apply one by one, when there is a
    /// move of a range of rows among them. The moves of the whole screen
    /// among them have to add up to the `n` rows the frame moves the
    /// window by, and each range has to lie on the screen `screen`. When
    /// the record cannot say, or holds no move of a range, the frame moves
    /// only the window, and reads which cells changed in place.
    ///
    /// References:
    /// - ADR-1310 D2, "Moves of a range of rows": the log of moves beside the count, oldest first.
    /// - ADR-1310 D6, "The copy applies moves": each move applied inside the copy's ring.
    fn take_moves(&mut self, frame: &Frame<'_>, screen: &Grid, n: i64) {
        let Some(moves) = frame.moves() else {
            return;
        };
        let mut steps = core::mem::take(&mut self.ring.steps);
        let (mut counted, mut ranges, mut fits) = (0i64, false, true);
        for m in moves {
            if m.counted {
                counted = counted.saturating_add(i64::try_from(m.n).unwrap_or(i64::MAX));
            } else {
                ranges = true;
                fits &= m.top <= m.bottom && m.bottom < screen.rows;
            }
            steps.push(m);
        }
        if ranges && fits && counted == n {
            self.ring.after_moves = true;
        } else {
            steps.clear();
        }
        self.ring.steps = steps;
    }

    /// Moves the grid `g`'s lines as the frame being planned moves them:
    /// by `n` rows of the whole screen, or by each move of rows in turn
    /// when the copy applies the moves of a range of rows.
    pub(super) fn ring_moves(&mut self, g: &Grid, n: i64) {
        let steps = core::mem::take(&mut self.ring.steps);
        if steps.is_empty() {
            if n != 0 {
                self.scroll_rows(g, n);
            }
            return;
        }
        for &m in &steps {
            let by = i64::try_from(m.n).unwrap_or(0);
            match m.counted {
                true if by != 0 => self.scroll_rows(g, by),
                true => {}
                false => self.move_range(g, m, by),
            }
        }
        self.ring.steps = steps;
        self.ring.steps.clear();
    }

    /// The screen's rows from the move's top row to its bottom row moved
    /// `n` rows up, or down when `n` is negative, while the rows outside
    /// them stayed: a scroll inside the top and bottom margins, a scroll
    /// on the alternate screen, an insert or a delete of lines. The copy
    /// shifts the rows' pixels inside its ring, across the grid's columns,
    /// so the border beside them stays where it is. The renderer's record
    /// of drawn cells, the rows' sizes, the cursor's last places and the
    /// pictures drawn wholly inside the rows move with them. The rows
    /// that come in at the range's other edge are drawn whole, and a
    /// picture that the range's edge cuts is drawn again where it now
    /// lies. An arrow drawn in software over the rows stays at its place
    /// on the screen, so the cells it covered are drawn again.
    ///
    /// References:
    /// - ADR-1310 D6, "The copy applies moves": the region's pixel rows shift within the ring, and the record of drawn cells moves with them.
    fn move_range(&mut self, g: &Grid, m: Move, n: i64) {
        let (top, bottom) = (
            m.top.saturating_add(g.above),
            m.bottom.saturating_add(g.above),
        );
        if n == 0 || top > bottom || bottom >= g.rows {
            return;
        }
        if let Some(p) = self.pointer.filter(|p| p.meets_rows((top, bottom))) {
            self.stamp_pointer(&p);
            self.pointer = None;
        }
        // a picture the range's edge cuts is drawn again: its cells are
        // stamped before the cells' history moves, so the stamps go with
        // the lines that carry its pixels
        #[cfg(feature = "images")]
        {
            let cells = &mut self.cells;
            self.compose
                .pictures
                .move_rows((top, bottom), n, (g.cols, g.rows), |c, r| cells.stamp(c, r));
        }
        self.cells.move_rows((top, bottom), n);
        let shift = usize::try_from(n.unsigned_abs())
            .unwrap_or(usize::MAX)
            .min(bottom.saturating_sub(top).saturating_add(1));
        if let Some(sizes) = self.sizes.get_mut(top..bottom.saturating_add(1)) {
            let fresh = match n > 0 {
                true => {
                    sizes.rotate_left(shift);
                    sizes.len().saturating_sub(shift)..sizes.len()
                }
                false => {
                    sizes.rotate_right(shift);
                    0..shift
                }
            };
            if let Some(part) = sizes.get_mut(fresh) {
                part.fill(LineSize::Single);
            }
        }
        let moved = |at: Option<(usize, usize)>| {
            let (col, row) = at?;
            if row < top || row > bottom {
                return Some((col, row));
            }
            let row = i64::try_from(row).ok()?.checked_sub(n)?;
            let row = usize::try_from(row)
                .ok()
                .filter(|&r| r >= top && r <= bottom)?;
            Some((col, row))
        };
        self.cursor_at = moved(self.cursor_at);
        self.held_at = moved(self.held_at);
        let geometry = Geometry::new(&self.layout, g);
        if let Some(band) = self.layout.rows_rect(g, (top, bottom.saturating_add(1))) {
            let by = n.saturating_mul(self.layout.ch);
            // the lines move toward row 0: to lower coordinates where the
            // rows count up as the coordinate grows
            let by = match geometry.forward {
                true => by.saturating_neg(),
                false => by,
            };
            shift_band(&mut self.ring.pixels, geometry, self.ring.base, band, by);
            self.ring.bands.push(band);
        }
    }

    /// The frame was drawn whole: the window rests at the ring's start.
    pub(super) fn ring_rest(&mut self) {
        self.ring.rest();
    }

    /// The grid's lines moved `n` rows up, or down when `n` is negative:
    /// each keeps its slot in the ring, and the renderer's record of what
    /// it drew moves with it.
    ///
    /// What lay over the lines before they moved changes: the areas other
    /// code drew over, and the arrow drawn in software, which stay at
    /// their places on the screen. The cursor's last places move with the
    /// lines, so the cells it was drawn in are drawn again once it is gone.
    /// The border's areas move with the lines too, and the border that the
    /// window shows anew changes ([`Renderer::scroll_border`]).
    pub(super) fn scroll_rows(&mut self, g: &Grid, n: i64) {
        for area in core::mem::take(&mut self.touched) {
            self.stamp_area(g, area);
        }
        if let Some(p) = self.pointer.take() {
            self.stamp_pointer(&p);
        }
        self.cells.rotate(n);
        // a scroll down moves the hidden row above the spare lines into
        // them, and the row the spare lines show in part further down: the
        // ring holds no pixel of a hidden row, and only the part on the
        // display of a row shown in part
        if n < 0 && g.above > 0 {
            let k = usize::try_from(n.unsigned_abs()).unwrap_or(usize::MAX);
            let l = self.layout;
            let spare = l.spare_lines(&l.screen_of(g));
            let in_part = g.above > 1 && spare.checked_rem(l.ch).is_some_and(|r| r != 0);
            let last = k
                .saturating_add(1)
                .saturating_add(usize::from(in_part))
                .min(g.rows);
            for row in k..last {
                for col in 0..g.cols {
                    self.cells.stamp(col, row);
                }
            }
            // the rows of the spare lines that exist in this frame and took
            // the pixels of rows that did not exist in the last, since the
            // line between the rows that exist and the border above them
            // stays where it is as the rows move down
            let before = g.above.saturating_sub(self.ring.existed.unwrap_or(0));
            let now = g.above.saturating_sub(self.existing_above(g));
            for row in now..before.saturating_add(k).min(g.above) {
                for col in 0..g.cols {
                    self.cells.stamp(col, row);
                }
            }
        }
        // under `blank` and `fade` the ring's slots under the spare lines
        // hold covered pixels: the rows that moved into the spare lines
        // are drawn covered, and those that moved out of them whole
        if matches!(
            self.layout.placement,
            Placement::Bottom(PartialRow::Blank | PartialRow::Fade)
        ) && g.above > 0
        {
            let k = usize::try_from(n.unsigned_abs()).unwrap_or(usize::MAX);
            let last = match n < 0 {
                true => g.above.saturating_add(k),
                false => g.above,
            };
            for row in 0..last.min(g.rows) {
                for col in 0..g.cols {
                    self.cells.stamp(col, row);
                }
            }
        }
        self.scroll_border(g, n);
        let shift = usize::try_from(n.unsigned_abs()).unwrap_or(usize::MAX);
        let rows = self.sizes.len();
        let shift_sizes = shift.min(rows);
        if n > 0 {
            self.sizes.rotate_left(shift_sizes);
            if let Some(tail) = self.sizes.get_mut(rows.saturating_sub(shift_sizes)..) {
                tail.fill(LineSize::Single);
            }
        } else {
            self.sizes.rotate_right(shift_sizes);
            if let Some(head) = self.sizes.get_mut(..shift_sizes) {
                head.fill(LineSize::Single);
            }
        }
        let moved = |at: Option<(usize, usize)>| {
            let (col, row) = at?;
            let row = i64::try_from(row).ok()?.checked_sub(n)?;
            let row = usize::try_from(row).ok().filter(|&r| r < g.rows)?;
            Some((col, row))
        };
        self.cursor_at = moved(self.cursor_at);
        self.held_at = moved(self.held_at);
        let slots = i64::from(Geometry::new(&self.layout, g).slots.max(1));
        let base = i64::from(self.ring.base)
            .saturating_add(n.rem_euclid(slots))
            .rem_euclid(slots);
        self.ring.base = u32::try_from(base).unwrap_or(0);
        self.ring.moved = n;
        #[cfg(feature = "smooth-scroll")]
        {
            let lines = n.saturating_mul(self.layout.ch);
            self.ring.travel = self.ring.travel.saturating_add(lines);
        }
    }

    /// The border after the grid's lines moved `n` rows up, or down when
    /// `n` is negative. The border's areas that the history keeps move
    /// with the lines, as the cells' history does. Two bands across the
    /// screen then change. The lines that the window did not show before,
    /// at the screen's end the lines moved away from, hold whatever the
    /// ring held there. And the spare lines above the grid show the border
    /// where no row of history exists, but a scroll up moves the rows that
    /// leave the screen into them, so the part of the spare lines above the
    /// rows that exist is drawn as border. Every other line keeps its
    /// border pixels as it moves, since the border is one color. The
    /// border skips the rows drawn, so a band that crosses them draws only
    /// its side margins. The arrow drawn in software is stamped on its own.
    ///
    /// References:
    /// - ADR-1310 D10: the spare lines above the grid show the rows of history above the screen, and the border's color where none exists.
    fn scroll_border(&mut self, g: &Grid, n: i64) {
        let l = self.layout;
        let (w, h) = (l.width, l.height);
        let turned = l.orientation.turned();
        let forward = matches!(l.orientation, Orientation::Normal | Orientation::Left);
        // the lines move to lower coordinates when the rows count up as
        // the coordinate grows
        let by = n.saturating_mul(l.ch);
        let by = if forward { by.saturating_neg() } else { by };
        let shift = if turned { (by, 0) } else { (0, by) };
        self.cells.move_border_areas(shift, (w, h));
        let k = usize::try_from(n.unsigned_abs())
            .unwrap_or(usize::MAX)
            .min(g.rows);
        if k == 0 || g.cols == 0 {
            return;
        }
        let screen = i64::from(if turned { w } else { h });
        // the lines the window shows anew: those whose place before the
        // move lay past the screen's end
        let fresh = match by < 0 {
            true => (screen.saturating_add(by), screen),
            false => (0, by),
        };
        let cut = |v: i64| u32::try_from(v.clamp(0, screen)).unwrap_or(0);
        let (from, to) = (cut(fresh.0), cut(fresh.1));
        let band = match turned {
            true => Rect {
                x: from,
                y: 0,
                width: to.saturating_sub(from),
                height: h,
            },
            false => Rect {
                x: 0,
                y: from,
                width: w,
                height: to.saturating_sub(from),
            },
        };
        // the rows of the spare lines where no row of history exists that
        // now hold pixels of a row: a scroll up moves the rows leaving the
        // screen there, and a scroll down moves lines in from above the
        // grid, which the window did not show
        let before = g.above.saturating_sub(self.ring.existed.unwrap_or(0));
        let now = g.above.saturating_sub(self.existing_above(g));
        let bands = match n > 0 {
            true => [(before.saturating_sub(k).max(1), now), (0, 0)],
            false => [(1, k.min(now)), (before.saturating_add(k).max(1), now)],
        };
        // while the picture slides, the rows that leave the screen slide
        // through the spare lines, so the border goes over them only once
        // the slide ends ([`Renderer::rest_after_slide`])
        #[cfg(feature = "smooth-scroll")]
        let sliding = self.ring.lag != 0;
        #[cfg(not(feature = "smooth-scroll"))]
        let sliding = false;
        let empty = match sliding {
            true => [None, None],
            false => bands.map(|rows| self.strip_band(g, rows)),
        };
        // a centred grid's bars show the border's color in every window,
        // but a scroll moves the lines of the rows that leave the screen
        // into them, so both are drawn as border again
        let bars = match (sliding, self.layout.placement) {
            (false, Placement::Centred) => self.layout.bars(g),
            _ => [None, None],
        };
        for r in [Some(band)].into_iter().chain(empty).chain(bars).flatten() {
            if r.area() > 0 {
                self.cells.stamp_border_area(r);
            }
        }
    }

    /// The band of the spare lines that the grid's rows from `r0` up to
    /// `r1` cover, all across the display; `None` where it holds no pixel.
    fn strip_band(&self, g: &Grid, (r0, r1): (usize, usize)) -> Option<Rect> {
        if r0 >= r1 {
            return None;
        }
        let r = self.layout.rows_rect(g, (r0, r1))?;
        let (w, h) = (self.layout.width, self.layout.height);
        Some(match self.layout.orientation.turned() {
            true => Rect {
                y: 0,
                height: h,
                ..r
            },
            false => Rect {
                x: 0,
                width: w,
                ..r
            },
        })
    }

    /// How many of the rows the spare lines show exist in the frame being
    /// planned.
    fn existing_above(&self, g: &Grid) -> usize {
        self.ring.held.min(g.above.saturating_sub(1))
    }

    /// The grid of the screen's grid `s` that the frame being planned
    /// draws: on the CPU path, with the rows of history above the screen
    /// that the spare lines show, and the one above them for its ink; on
    /// the GPU path, the screen's grid alone. Notes how many of the rows
    /// the spare lines show exist in `frame`.
    ///
    /// References:
    /// - ADR-1310 D10, "Every build": every way of drawing on the CPU path draws the bottom of the row above into the spare lines.
    pub(super) fn with_rows_above(&mut self, frame: &Frame<'_>, s: Grid) -> Grid {
        let cpu = core::mem::take(&mut self.ring.above);
        let g = match cpu {
            true => self.layout.with_rows_above(s),
            false => s,
        };
        self.ring.held = frame.rows_above().min(g.above);
        g
    }

    /// Readies the grid's rows above the screen for the frame being
    /// planned. A row the frame does not hold sends no ink, as no row does
    /// where none exists, so the cells its ink reached are drawn again
    /// without it, and its reach is read again when it comes back. When the frame holds more or fewer of the rows the
    /// spare lines show than the frame planned last, those rows and the
    /// spare lines above them are stamped, so each buffer draws the rows
    /// that came and the border where rows went. A frame that `reset` the
    /// history draws everything anyway.
    pub(super) fn rows_above_exist(&mut self, g: &Grid, reset: bool) {
        let missing = g.above.saturating_sub(self.ring.held);
        for row in 0..missing {
            if !self.cells.rows_reach(row, row) {
                continue;
            }
            for col in 0..g.cols {
                self.reach_to(col, row, 1, (true, crate::reach::Reach::NONE));
                // a missing row sends no ink, but its line's glyphs still
                // reach as far as they did: when the row comes back, the
                // frame that draws it reads that reach again and draws the
                // ink into its neighbours
                self.cells.reread_reach(col, row);
            }
        }
        let existing = self.existing_above(g);
        let was = self.ring.existed.replace(existing);
        if reset || was == Some(existing) || g.above < 2 {
            return;
        }
        for row in 1..g.above {
            for col in 0..g.cols {
                self.cells.stamp(col, row);
            }
        }
        let band = self.strip_band(g, (1, g.above.saturating_sub(existing)));
        if let Some(r) = band {
            self.cells.stamp_border_area(r);
        }
    }

    /// The display area that the rows of `g` cover where they exist: the
    /// screen's grid and the rows of history the frame holds above it.
    /// The border leaves it. `None` when the screen's grid is empty.
    pub(super) fn drawn_area(&self, g: &Grid) -> Option<Area> {
        if g.cols == 0 || g.rows <= g.above {
            return None;
        }
        let top = g.above.saturating_sub(self.existing_above(g));
        let l = &self.layout;
        Some(l.area(
            g,
            0,
            int(top).saturating_mul(l.ch),
            int(g.cols).saturating_mul(l.cw),
            int(g.rows.saturating_sub(top)).saturating_mul(l.ch),
        ))
    }

    /// The frame's pictures that `g` shows, and how many rows `g` holds
    /// above the frame's row 0, which the pictures' rows count from: on a
    /// grid that reaches above the screen, the pictures on every row the
    /// frame holds, whole, when it holds rows beyond the screen, or else
    /// the screen's. The list is the frame's own, so nothing is copied.
    #[cfg(feature = "images")]
    pub(super) fn placements_above<'a>(
        frame: &'a Frame<'_>,
        g: &Grid,
    ) -> (&'a [vtium_image::FramePlacement], i64) {
        let above = i64::try_from(g.above).unwrap_or(i64::MAX);
        let beyond = frame.rows_above().saturating_add(frame.rows_below()) > 0;
        match (above, beyond) {
            (0, _) | (_, false) => (frame.placements(), above),
            _ => (frame.placements_beyond(), above),
        }
    }

    /// How many rows of history above the screen a frame of a grid of
    /// `grid` columns and rows asks the terminal for: the overscan's 4
    /// rows (the bound `OVERSCAN_ROWS`), or as many as the spare lines above the grid show
    /// where that is more. The terminal hands one row more, for the ink of
    /// the row above the last. A centred grid's spare lines show the
    /// border's color and no row of history, so a centred grid asks for the
    /// overscan's rows alone, however many spare lines lie above it.
    ///
    /// References:
    /// - ADR-1310 D2: K rows on each side, and one more for the ink of the rows next to them.
    /// - ADR-1310 D10, "A strip taller than a row": the capture holds as many rows above as the spare lines show.
    /// - ADR-1310 D12, "With smooth scrolling off": the spare lines of a centred grid show the border's color.
    pub fn rows_above_asked(&self, (cols, rows): (usize, usize)) -> usize {
        if self.layout.placement == Placement::Centred {
            return OVERSCAN_ROWS;
        }
        let s = self.layout.grid_of(cols, rows);
        self.layout.strip_rows(&s).max(OVERSCAN_ROWS)
    }

    /// Readies the copies of the buffer being drawn, whose stale copies
    /// `stale` marks, for the window this frame shows, which starts `w`
    /// lines into the ring. A row this frame draws whole anyway writes the
    /// copy the window shows afresh, and marks the other copy stale as it
    /// does, so its marks are cleared. A row whose stale copy the window
    /// shows, its twin or its first copy, is drawn whole into this buffer,
    /// and only this buffer: the other buffers keep their history. With
    /// `both`, the frame writes both copies of each line it draws, so a row
    /// drawn whole clears both marks.
    fn draw_stale_twins(
        &mut self,
        g: &Geometry,
        grid: &Grid,
        stale: &mut [u64],
        (w, both): (u32, bool),
    ) {
        for s in 0..g.slots {
            let Some(row) = self.slot_row(g, grid, s) else {
                // a slot no grid row lies in, whose twin is drawn with the
                // border
                continue;
            };
            for (b, shows) in shown_copies(g, s, w) {
                if !bit(stale, b) {
                    continue;
                }
                if self.cells.row_whole_stale(row) {
                    set_bit(stale, b, false);
                } else if shows {
                    self.cells.force_row(row);
                    set_bit(stale, b, false);
                } else {
                    continue;
                }
                if both {
                    for (other, _) in shown_copies(g, s, w) {
                        set_bit(stale, other, false);
                    }
                }
            }
        }
    }

    /// Whether the window that starts `w` lines into the ring shows a
    /// stale copy of a slot that no grid row of `grid` lies in: a line that
    /// left the screen, which the ring cannot draw again.
    #[cfg(feature = "smooth-scroll")]
    fn beyond_stale(&self, g: &Geometry, grid: &Grid, stale: &[u64], w: u32) -> bool {
        (0..g.slots).any(|s| {
            self.slot_row(g, grid, s).is_none()
                && shown_copies(g, s, w)
                    .iter()
                    .any(|&(b, shows)| shows && bit(stale, b))
        })
    }

    /// The grid row of `grid` that slot `s` holds: a row of the screen, or
    /// a row of history above it that the spare lines show. `None` for a
    /// slot that holds neither, such as the hidden row above the spare
    /// lines, which is never drawn into it, or a row that left the screen.
    fn slot_row(&self, g: &Geometry, grid: &Grid, s: u32) -> Option<usize> {
        let (rows, above) = (grid.rows, grid.above);
        let base = self.ring.base;
        // the screen's row in the slot, counted from the screen's first
        // row, and the slots the screen's rows leave above them
        let y = rem(
            s.saturating_add(g.slots).saturating_sub(rem(base, g.slots)),
            g.slots,
        );
        let y = usize::try_from(y).unwrap_or(usize::MAX);
        let screen = rows.saturating_sub(above);
        match y < screen {
            true => Some(y.saturating_add(above)),
            // a row of history above the screen, which the spare lines
            // show; the hidden row above them is never drawn into it
            false => usize::try_from(g.slots)
                .ok()
                .and_then(|slots| slots.checked_sub(y))
                .and_then(|up| above.checked_sub(up))
                .filter(|&r| r >= 1),
        }
    }
}

/// The two copies of slot `s` in the pan's buffer, as their bits in the
/// record of stale copies, the twin's first, each with whether the window
/// that starts `w` lines into the ring shows it.
fn shown_copies(g: &Geometry, s: u32, w: u32) -> [(u32, bool); 2] {
    let shown = g.twins_shown_at(w);
    // the first copies the window shows, counted in the rows' direction
    // from the ring's start
    let firsts = (w, w.saturating_add(g.screen).min(g.period()));
    [
        (s, shown > 0 && g.slot_meets(s, 0, shown)),
        (
            g.slots.saturating_add(s),
            g.slot_meets(s, firsts.0, firsts.1),
        ),
    ]
}

/// The part of the display area `r` whose places along the axis lie from
/// `k0` up to `k1`; `None` where no part does.
fn cut_along(g: &Geometry, r: Rect, (k0, k1): (u32, u32)) -> Option<Rect> {
    let (a, n) = match g.turned {
        true => (r.x, r.width),
        false => (r.y, r.height),
    };
    let (a0, a1) = (a.max(k0), a.saturating_add(n).min(k1));
    let out = match g.turned {
        true => Rect {
            x: a0,
            width: a1.saturating_sub(a0),
            ..r
        },
        false => Rect {
            y: a0,
            height: a1.saturating_sub(a0),
            ..r
        },
    };
    (out.area() > 0).then_some(out)
}

/// Adds to `out` the pan buffer's areas that the display area `r` was
/// written to, with the window at `src`: where the window shows it, and
/// its other copy where it has one.
fn buffer_rects(g: &Geometry, src: u32, r: Rect, out: &mut Vec<Rect>) {
    let (d0, len) = match g.turned {
        true => (r.x, r.width),
        false => (r.y, r.height),
    };
    let b0 = src.saturating_add(d0);
    let rect = |b: u32, n: u32| match g.turned {
        true => Rect {
            x: b,
            width: n,
            ..r
        },
        false => Rect {
            y: b,
            height: n,
            ..r
        },
    };
    for (p0, p1) in g.split(b0, b0.saturating_add(len)) {
        let n = p1.saturating_sub(p0);
        out.push(rect(p0, n));
        let other = match g.in_twins(p0) {
            true => Some(g.first_of(p0)),
            false => g.twin_of(p0),
        };
        if let Some(o) = other {
            out.push(rect(o, n));
        }
    }
}
