//! The frame-rate floor's run: what a vtlook's filters cost on a display,
//! measured against the frame rate the display must keep.
//!
//! A display's floor is the frame rate its filters must reach, for example
//! 60 frames a second. When a vtlook loads or a display changes, the head
//! measures each display: it draws a run of 8 frames off-screen, at the
//! display's own size, over the frame the head shows. Each frame runs every
//! pass of the vtlook's spatial chain and the display's present with the
//! vtlook's pieces. The run times each frame on the CPU's clock, between a
//! `glFinish` before the frame and a `glFinish` after it, so the time
//! includes all the work the GPU did for the frame. The measured rate is one
//! second over the median frame's time, and a display meets its floor when
//! the median frame takes no longer than one second over the floor. A
//! display that misses its floor draws the built-in vtlook, and the head's
//! other displays keep the vtlook.
//!
//! The run gives a shader that reads the time the ticks that drawing at the
//! display's refresh from time 0 gives: frame 0 at time 0, then one refresh
//! apart. Under `look-clock=off` every frame reads time 0 and frame 0. A
//! chain with a filter that reads its previous frame starts the run from an
//! empty history and draws its frames in sequence, each reading what the
//! frame before wrote, so the measured time includes the history's read
//! and write. The run keeps that history when the display meets its floor
//! and frees it when the display misses.
//!
//! A floor of `any` asks for no rate, and the run then draws nothing. The
//! floor a display meets is the higher of the machine's, vtium.conf's
//! `look-min-fps`, and the vtlook's own `min-fps`, and a vtlook's `any`
//! adds no demand of its own.
//!
//! The run reads the time from a [`Clock`], which the binary makes from the
//! monotonic clock and a test gives, so a test drives the run with timings
//! it chooses and never with the wall clock. This is the one place where
//! the machine's speed decides what vtium draws, and it decides only
//! whether a display's filters run, never the terminal's state.
//!
//! Only tests call the run until the binary measures a vtlook against its
//! floor, so it builds only for them.
//!
//! References:
//! - ADR-1304 D16: the floor, its values and the higher of the two, the run of 8 frames off-screen at the display's size, timed with `glFinish` on every driver, the rate as one second over the median frame, and the log line.
//! - ADR-1305 D4: the run's ticks from time 0 a refresh apart, or time 0 under `look-clock=off`, and a feedback look's frames in sequence from an empty history, freed when the display misses its floor.
//! - docs/architecture.md, "Time enters in named places only": tests drive the floor with the timings they give.
#![cfg(any(test, feature = "test-hooks"))]

use core::num::NonZeroU16;
use std::time::{Duration, Instant};

use super::gl::{Error, Gl, Size};
use super::pipeline::Pipeline;
use super::tick::Tick;
use super::words;
use crate::bounds::FLOOR_RUN_FRAMES;

/// Nanoseconds in a second.
const NANOS_PER_SECOND: u128 = 1_000_000_000;

/// Where the run reads the time.
pub trait Clock {
    /// The time since some fixed start, which never goes back.
    fn now(&mut self) -> Duration;
}

/// The monotonic clock, from the moment it was made: the binary's
/// [`Clock`].
#[derive(Clone, Copy, Debug)]
pub struct Monotonic {
    start: Instant,
}

impl Monotonic {
    /// A clock that starts now.
    #[expect(
        clippy::disallowed_methods,
        reason = "the frame-rate floor's run times frames on the CPU's clock"
    )]
    pub fn new() -> Monotonic {
        Monotonic {
            start: Instant::now(),
        }
    }
}

impl Default for Monotonic {
    fn default() -> Monotonic {
        Monotonic::new()
    }
}

impl Clock for Monotonic {
    fn now(&mut self) -> Duration {
        self.start.elapsed()
    }
}

/// The frame rate a display's filters must reach: vtium.conf's
/// `look-min-fps` or a vtlook's `min-fps`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Floor {
    /// No rate: the display never misses it, and the run draws nothing.
    Any,
    /// The display's refresh rate, from its mode.
    Refresh,
    /// This many frames a second, which the key table bounds to 1 to 1000.
    PerSecond(NonZeroU16),
}

impl Floor {
    /// The longest a frame may take under this floor on a display that
    /// refreshes every `refresh`: the refresh interval, or one second over
    /// the number. `None` under [`Floor::Any`], which sets no limit.
    pub fn budget(self, refresh: Duration) -> Option<Duration> {
        match self {
            Floor::Any => None,
            Floor::Refresh => Some(refresh),
            Floor::PerSecond(n) => Duration::from_secs(1).checked_div(u32::from(n.get())),
        }
    }

    /// The higher of this floor, the machine's, and `look`, a vtlook's own,
    /// on a display that refreshes every `refresh`: the one that gives a
    /// frame less time. A vtlook's `any` adds no demand, and only the
    /// machine's `any` with the vtlook's leaves no floor at all. Where both
    /// give a frame the same time, the machine's stands.
    #[must_use]
    pub fn higher(self, look: Floor, refresh: Duration) -> Floor {
        match (self.budget(refresh), look.budget(refresh)) {
            (Some(mine), Some(theirs)) if theirs < mine => look,
            (None, Some(_)) => look,
            _ => self,
        }
    }
}

/// How the run gives a shader that reads the time its ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ticks {
    /// The ticks of drawing at the display's refresh from time 0: frame 0
    /// at time 0, and each frame after one refresh later.
    Refresh,
    /// Time 0 and frame 0 on every frame, with no history, as under
    /// `look-clock=off`.
    Still,
}

/// The run's frames and the rate they give.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Measured {
    /// The size of the display the run drew at.
    size: Size,
    /// Each frame's time, in the order the run drew them.
    frames: Vec<Duration>,
}

impl Measured {
    /// The size of the display the run drew at.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Each frame's time, in the order the run drew them.
    pub fn frames(&self) -> &[Duration] {
        &self.frames
    }

    /// The median frame's time: the mean of the two middle frames, as the
    /// run draws an even number of them.
    pub fn median(&self) -> Duration {
        let mut sorted = self.frames.clone();
        sorted.sort_unstable();
        let mid = sorted.len() / 2;
        let high = sorted.get(mid).copied().unwrap_or_default();
        if sorted.len() % 2 == 1 {
            return high;
        }
        let low = mid
            .checked_sub(1)
            .and_then(|i| sorted.get(i))
            .copied()
            .unwrap_or(high);
        low.checked_add(high)
            .and_then(|sum| sum.checked_div(2))
            .unwrap_or(high)
    }

    /// The measured rate in thousandths of a frame a second: one second
    /// over the median frame's time. A median of no time gives the largest
    /// rate.
    pub fn millihertz(&self) -> u64 {
        let ns = self.median().as_nanos();
        let rate = NANOS_PER_SECOND
            .saturating_mul(1_000)
            .checked_div(ns)
            .unwrap_or(u128::MAX);
        u64::try_from(rate).unwrap_or(u64::MAX)
    }

    /// Whether the median frame fits `budget`.
    fn fits(&self, budget: Duration) -> bool {
        self.median() <= budget
    }
}

/// What the run found for one display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Judged {
    /// The floor is `any`, so the run drew nothing and the display keeps
    /// its vtlook.
    Unmeasured,
    /// The display keeps its vtlook.
    Met(Measured),
    /// The display draws the built-in vtlook: its filters run below
    /// `floor`, the floor it was judged against.
    Missed {
        measured: Measured,
        floor: Floor,
        refresh: Duration,
    },
}

impl Judged {
    /// Whether the display keeps its vtlook.
    pub fn met(&self) -> bool {
        !matches!(self, Judged::Missed { .. })
    }

    /// The rate the run measured, where it drew.
    pub fn measured(&self) -> Option<&Measured> {
        match self {
            Judged::Unmeasured => None,
            Judged::Met(m) | Judged::Missed { measured: m, .. } => Some(m),
        }
    }

    /// For a display that missed its floor, the end of the log line that
    /// says so, such as `measured 41 fps at 3840x2160, needs 60 (refresh)`.
    /// The head writes the line's start, which names the vtlook and the
    /// display. Both rates are whole frames a second, the measured rate
    /// rounded down and the refresh rate rounded to the nearest, so a rate
    /// that misses never reads as the floor itself.
    pub fn missed(&self) -> Option<String> {
        let Judged::Missed {
            measured,
            floor,
            refresh,
        } = self
        else {
            return None;
        };
        let fps = measured.millihertz() / 1_000;
        let size = measured.size();
        let at = format!("{}x{}", size.width, size.height);
        let needs = match floor {
            Floor::Refresh => words::refresh_floor(&rounded_rate(*refresh).to_string()),
            Floor::PerSecond(n) => n.to_string(),
            Floor::Any => return None,
        };
        Some(words::missed_floor(&fps.to_string(), &at, &needs))
    }
}

/// The rate of a display that refreshes every `interval`, in whole frames a
/// second, rounded to the nearest: 60 for 59.94 Hz.
fn rounded_rate(interval: Duration) -> u128 {
    let ns = interval.as_nanos();
    NANOS_PER_SECOND
        .saturating_add(ns / 2)
        .checked_div(ns)
        .unwrap_or(0)
}

/// Measures `pipeline`, a display's frame, against `floor` on a display
/// that refreshes every `refresh`, giving its shaders the ticks `ticks`
/// says, and reading the time from `clock`.
///
/// Under [`Floor::Any`] it draws nothing. Otherwise it makes a buffer of
/// the display's size that no display shows, and draws
/// `FLOOR_RUN_FRAMES` frames into it over the frame the head shows: each
/// runs every pass of the chain and present over the whole frame, and is
/// timed between a [`Gl::finish`] before it and one after it. A chain with
/// a filter that reads its previous frame starts from an empty history and
/// draws its frames in sequence. The run then frees the buffer, gives back
/// the pipeline's tick, keeps the history only when the display met its
/// floor, and makes the pipeline's next frame compose and present whole.
///
/// An error from GL ends the run, frees what it made, the history
/// included, and is the run's, which the head answers as any GL error on
/// the GPU path.
pub fn run<G: Gl, C: Clock>(
    gl: &mut G,
    clock: &mut C,
    pipeline: &mut Pipeline,
    floor: Floor,
    refresh: Duration,
    ticks: Ticks,
) -> Result<Judged, Error> {
    let Some(budget) = floor.budget(refresh) else {
        return Ok(Judged::Unmeasured);
    };
    let size = pipeline.size();
    let target = gl.create_buffer(size)?;
    let was = match pipeline.start_run(gl) {
        Ok(t) => t,
        Err(e) => {
            // the error that matters is the free's
            let _ = gl.free_target(target);
            return Err(e);
        }
    };
    let timed = time_frames(gl, clock, pipeline, &target, refresh, ticks);
    let measured = timed.map(|frames| Measured { size, frames });
    let met = measured.as_ref().is_ok_and(|m| m.fits(budget));
    let ended = pipeline.end_run(gl, was, met);
    let freed = gl.free_target(target);
    let measured = measured?;
    ended.and(freed)?;
    Ok(if met {
        Judged::Met(measured)
    } else {
        Judged::Missed {
            measured,
            floor,
            refresh,
        }
    })
}

/// Draws the run's frames into `target` and gives each one's time, from
/// the clock read after a finish before the frame to the clock read after
/// a finish after it.
fn time_frames<G: Gl, C: Clock>(
    gl: &mut G,
    clock: &mut C,
    pipeline: &mut Pipeline,
    target: &super::gl::DrawTarget,
    refresh: Duration,
    ticks: Ticks,
) -> Result<Vec<Duration>, Error> {
    let step = u64::try_from(refresh.as_nanos()).unwrap_or(u64::MAX);
    let mut tick = match ticks {
        Ticks::Refresh => Some(Tick::first(0)),
        Ticks::Still => None,
    };
    let mut frames = Vec::with_capacity(FLOOR_RUN_FRAMES);
    let mut at: u64 = 0;
    for _ in 0..FLOOR_RUN_FRAMES {
        gl.finish()?;
        let start = clock.now();
        pipeline.run_frame(gl, target, tick)?;
        gl.finish()?;
        frames.push(clock.now().saturating_sub(start));
        at = at.saturating_add(step);
        tick = tick.map(|t| t.next(at));
    }
    Ok(frames)
}
