//! A display's slide: how each frame the loop takes for the display feeds
//! smooth scrolling's pacing, and what the pacing asks of the loop.
//!
//! At each frame of a display that slides, the view reads what the
//! terminal's scroll record counts since the display's previous frame. A
//! move of the whole screen adds to the lag, which [`crate::slide`]
//! closes over the frames that follow. The person's scroll through the
//! scrollback is told from the program's output by the head's count of
//! the person's moves. Every other change jumps and ends the slide: a
//! frame drawn whole, a change the record cannot count as rows, a move of
//! a range of rows, a screen whose every row changed in place, as a clear
//! leaves it, a jump to a prompt, and a key the program receives that
//! returns the view from the scrollback.
//!
//! A display slides only while its console's scrolls slide and the
//! display's path draws the row slot, which shows the lag: the GPU path
//! does, at any depth but 1 bit, and the CPU path does not yet. A
//! console's scrolls slide while its DECSCLM is set. The console's
//! `smooth-scroll` sets the state it starts in, and a program changes it
//! with DECSCLM. Reset, which a program asks for with `CSI ? 4 l`, both
//! the program's output and the person's scroll through the scrollback
//! jump by whole rows, and a slide in progress ends with its lag at 0. A
//! session process's frame does not carry the state, so the head's
//! `smooth-scroll` decides for it. Where a display does not slide, the
//! view keeps no slide, its lag is 0, and it asks the loop for nothing. Each frame of a display that slides carries the lag to
//! the renderer, which draws the grid's rows moved by it.
//!
//! References:
//! - ADR-1310 D1: the scrolls that slide, and every other change that jumps.
//! - ADR-1310 D2, "The offset is the renderer's": the lag is read in the turn that takes the snapshot.
//! - ADR-1310 D3: the person's scroll, the hold and the pacing by flips.
//! - ADR-1310 D4, "Proposed, requirements": a display whose path does not draw the effect draws without it.
//! - ADR-1310 D5: the row slot on the GPU path, which draws the lag.
//! - ADR-1310 D8: DECSCLM switches the slide, from the start `smooth-scroll` sets.

use std::time::Instant;

use crate::slide::{Pacing, Slide, Source};

use super::{Job, View};

/// The moves of the view through the scrollback that the person asked
/// for on a head, counted since the head started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewMoves {
    /// Moves by lines or pages, by the wheel or the scrolling keys, which
    /// slide.
    pub scrolls: u64,
    /// Jumps to the previous or the next prompt, which jump.
    pub jumps: u64,
}

/// What a display's last frame saw, against which the next frame tells
/// what moved its rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Seen {
    /// How far the view was scrolled back into the scrollback.
    back: usize,
    moves: ViewMoves,
    /// The keys sent to the program.
    keys: u64,
}

/// What the head gives each frame of one of its displays.
#[derive(Clone, Copy, Debug)]
pub struct SlideInput {
    /// The pacing of the head's slides.
    pub pacing: Pacing,
    /// The head's configured `smooth-scroll` is on, in a build with the
    /// feature: whether a frame that does not carry its console's DECSCLM
    /// slides.
    pub configured: bool,
    /// The person's moves of the view so far.
    pub moves: ViewMoves,
    /// The keys sent to the program so far.
    pub keys: u64,
}

impl View {
    /// The loop took `job` for the display at `now`, the turn's time: the
    /// rows the terminal moved since the display's previous frame reach
    /// the display's slide, the frame takes its step, and `job` carries
    /// the lag the frame shows to the renderer. Returns whether the lag
    /// the frame shows differs from the last frame's, so that the head
    /// maps the pointer again.
    pub fn slide_frame(&mut self, job: &mut Job, input: SlideInput, now: Instant) -> bool {
        let before = self.slide_lag();
        let slides = job.snapshot.smooth.unwrap_or(input.configured);
        let pacing = input.pacing;
        if !(slides && self.row_slot) {
            self.slide = None;
            self.seen = None;
            #[cfg(feature = "gpu")]
            {
                job.slide = None;
            }
            return before != 0;
        }
        let frame = job.snapshot.frame(job.since);
        let back = job.snapshot.back;
        let seen = self.seen.replace(Seen {
            back,
            moves: input.moves,
            keys: input.keys,
        });
        let (row, rows, refresh) = (self.cell.height, frame.rows(), self.refresh);
        let overscan = vtium_render::OVERSCAN_ROWS;
        let slide = self
            .slide
            .get_or_insert_with(|| Slide::new(pacing, row, rows, overscan, refresh));
        slide.set_pacing(pacing);
        slide.fit(row, rows, refresh);
        let range_moved = frame.moves().is_some_and(|mut m| m.any(|m| !m.counted));
        // a clear changes every row in place, so the rows the slide would
        // bring into sight are no longer the screen's
        let rewritten = (0..rows).all(|r| frame.row_changed_in_place(r));
        match (seen, frame.scrolled()) {
            // the display's first frame, a frame drawn whole, a change the
            // record cannot count, a move of a range of rows and a screen
            // whose every row changed jump
            (None, _) | (_, None) => slide.jump(),
            _ if job.whole || range_moved || rewritten => slide.jump(),
            (Some(seen), Some(rows)) => {
                let moves = input.moves;
                let returned =
                    seen.back > 0 && back == 0 && input.keys != seen.keys && moves == seen.moves;
                if moves.jumps != seen.moves.jumps || returned {
                    slide.jump();
                } else {
                    let source = match moves.scrolls != seen.moves.scrolls || back != seen.back {
                        true => Source::View,
                        false => Source::Output,
                    };
                    slide.moved(rows, source, now);
                }
            }
        }
        slide.frame(now);
        #[cfg(feature = "gpu")]
        {
            job.slide = Some(self.slide_lag());
        }
        self.slide_lag() != before
    }

    /// The lag the display's last frame shows, in its own pixels: 0 while
    /// it does not slide.
    pub fn slide_lag(&self) -> i64 {
        self.slide.as_ref().map_or(0, Slide::lag)
    }

    /// Whether the display's slide asks for a frame at `now`: while its
    /// lag is not zero, once the flip of its last frame completed or is
    /// overdue.
    pub fn slide_asks(&self, now: Instant) -> bool {
        self.slide.as_ref().is_some_and(|s| s.asks(now))
    }

    /// When the display's slide next asks for a frame with no flip having
    /// completed, after `now`.
    pub fn slide_due(&self, now: Instant) -> Option<Instant> {
        self.slide.as_ref().and_then(|s| s.due(now))
    }

    /// A program holds updates, or the hold ended, at `now`.
    pub fn slide_hold(&mut self, held: bool, now: Instant) {
        if let Some(slide) = &mut self.slide {
            slide.hold(held, now);
        }
    }

    /// Notes whether the display draws on the GPU path, `gpu`, whose row
    /// slot shows the lag. A 1-bit display, which the GPU path does not
    /// draw, does not slide.
    #[cfg(feature = "gpu")]
    pub fn set_row_slot(&mut self, gpu: bool) {
        #[cfg(test)]
        if self.row_slot_kept {
            return;
        }
        self.row_slot = gpu && self.depth() != vtium_render::Depth::One;
    }

    /// Lets the display slide as a path that draws the row slot does,
    /// whatever path its head draws on, so that the loop's tests drive the
    /// pacing and the pointer's mapping.
    #[cfg(test)]
    pub(crate) fn draw_row_slot(&mut self) {
        self.row_slot = true;
        self.row_slot_kept = true;
    }
}
