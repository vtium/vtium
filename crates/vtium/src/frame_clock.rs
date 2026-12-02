//! The frame clock: which of a head's displays ask for a clock frame, and
//! the tick each frame takes.
//!
//! A spatial shader that reads the time, or its own output from the frame
//! before, changes the screen with every frame, so a display that draws
//! such a look draws on a clock. One frame clock serves one head. It is
//! given the event loop's time at each turn and the events that start and
//! stop it, and reads no clock itself.
//!
//! A display draws on the clock while all of these hold: vtium's VT is
//! shown and its terminals are awake, the displays are not blanked,
//! `look-clock` is not `off`, and the display draws, on the GPU path, a
//! look that holds a filter which reads the time or its previous frame. The
//! loop says the last of these for each display, since it knows the
//! display's path and the look in force on it. When any of them stops
//! holding, the display stops asking, and the frame it last presented
//! stays on the screen.
//!
//! The head's clock starts at 0 when its first display starts while none
//! runs, and stops when its last display stops. A display that joins a
//! running clock reads the head's time, so mirrored displays show a moving
//! effect at the same place, and counts its own frames from 0. A change of
//! look restarts every display and the head's clock from 0.
//!
//! How fast a running display asks follows `look-clock`. Under `refresh`
//! it asks as soon as the flip of its last frame completes, so it draws at
//! the display's refresh rate and never has two frames on their way. Under
//! a number it asks once that many frames a second, the next frame due
//! that long after the last was taken, and still waits for the last
//! frame's flip; a number at or above the display's refresh rate paces as
//! `refresh` does. A flip can fail to come: the card may refuse a commit
//! as busy and be unable to wait for a vblank, which leaves no flip in
//! flight and nothing that asks again. So under `refresh`, a display whose
//! last frame has seen no flip for one refresh interval asks again, and
//! goes on asking at that interval only while the flip is overdue.
//!
//! The event loop keeps one clock for each head, keyed by each display's
//! device and its id there, since two cards can number their connectors
//! alike. At each turn it gives the clock what changed, draws the
//! displays that ask, gives each frame of a running display the tick the
//! clock gives, and tells the clock of each flip.
//!
//! References:
//! - ADR-1305 D1: one clock for each head, started at 0 by its first display and stopped with its last, the time a joining display reads, and the turn's time each tick takes.
//! - ADR-1305 D3: the five conditions under which a display draws on the clock, and what a display does when it stops.
//! - ADR-1305 D4: `look-clock`'s pacing by flips or by a rate, and the note of 2026-12-01 on a display whose flip is overdue.
//! - ADR-1305 D5: time enters as an argument, and the clock reads no clock itself.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use vtium_platform::display::DisplayId;
use vtium_render::gpu::Tick;

use crate::config::LookClock;

/// One head's frame clock, its displays known by `K`.
#[derive(Debug)]
pub struct FrameClock<K = DisplayId> {
    /// `look-clock` from the head's configuration.
    rate: LookClock,
    /// vtium's VT is shown and its terminals are awake.
    active: bool,
    /// The displays are blanked.
    blanked: bool,
    /// When the head's clock started; `None` while no display runs.
    start: Option<Instant>,
    /// The head's displays, by id.
    displays: BTreeMap<K, Display>,
}

/// One display of a head, as the clock sees it.
#[derive(Clone, Copy, Debug)]
struct Display {
    /// The display draws, on the GPU path, a look with a filter that reads
    /// the time or its previous frame.
    animated: bool,
    /// The interval between the display's refreshes, where its mode gives
    /// a rate.
    refresh: Option<Duration>,
    /// The display's run on the clock; `None` while it does not draw on
    /// the clock.
    run: Option<Run>,
}

/// A display's state while it draws on the clock.
#[derive(Clone, Copy, Debug)]
struct Run {
    /// The turn at which the display started to draw on the clock, from
    /// which it asks for its first frame.
    since: Instant,
    /// The tick of the last frame the display took, and the turn's time it
    /// was taken at; `None` before its first frame.
    last: Option<(Tick, Instant)>,
    /// The last frame's flip has not completed yet.
    on_its_way: bool,
}

/// How a running display's frames are paced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pace {
    /// The next frame when the last frame's flip completes.
    Flips,
    /// The next frame this long after the last was taken, once its flip
    /// completed.
    Every(Duration),
}

impl<K: Ord + Clone> FrameClock<K> {
    /// A head's clock under `look-clock` = `rate`, with no displays, before
    /// the VT is activated.
    pub fn new(rate: LookClock) -> FrameClock<K> {
        FrameClock {
            rate,
            active: false,
            blanked: false,
            start: None,
            displays: BTreeMap::new(),
        }
    }

    /// vtium's VT is shown and its terminals woke, at `now`.
    pub fn activate(&mut self, now: Instant) {
        self.active = true;
        self.settle(now);
    }

    /// The VT went to another program, or vtium's terminals went to sleep.
    pub fn deactivate(&mut self, now: Instant) {
        self.active = false;
        self.settle(now);
    }

    /// The displays were blanked.
    pub fn blank(&mut self, now: Instant) {
        self.blanked = true;
        self.settle(now);
    }

    /// The displays woke from a blank, at `now`.
    pub fn wake(&mut self, now: Instant) {
        self.blanked = false;
        self.settle(now);
    }

    /// A reload gave `look-clock` = `rate`. A change between two rates that
    /// run keeps the head's clock and each display's count; `off` stops
    /// them, and a rate after `off` starts them again at 0.
    pub fn set_rate(&mut self, rate: LookClock, now: Instant) {
        self.rate = rate;
        self.settle(now);
    }

    /// Display `id` of the head, as it is at `now`: whether it draws a look
    /// with a filter that reads the time or its previous frame on the GPU
    /// path, and the interval between its refreshes. A display the clock
    /// has not seen joins the head. A display that moves to the CPU path,
    /// or falls to the default look, stops; one whose look reads the time
    /// again starts, with its own count at 0.
    pub fn set_display(&mut self, id: K, animated: bool, refresh: Option<Duration>, now: Instant) {
        let d = self.displays.entry(id).or_insert(Display {
            animated,
            refresh,
            run: None,
        });
        d.animated = animated;
        d.refresh = refresh;
        self.settle(now);
    }

    /// Display `id` left the head.
    #[cfg(test)]
    pub fn remove(&mut self, id: K, now: Instant) {
        self.retain(|d| *d != id, now);
    }

    /// Keeps the displays `keep` holds to: the others left the head.
    pub fn retain(&mut self, keep: impl Fn(&K) -> bool, now: Instant) {
        let before = self.displays.len();
        self.displays.retain(|id, _| keep(id));
        if self.displays.len() != before {
            self.settle(now);
        }
    }

    /// The head's look changed. Every display that runs stops and starts
    /// again, and the head's clock starts again at 0, so the new look's
    /// animation begins at time 0 and frame 0. The loop gives each
    /// display's new state with [`FrameClock::set_display`] first.
    pub fn new_look(&mut self, now: Instant) {
        for d in self.displays.values_mut() {
            d.run = None;
        }
        self.start = None;
        self.settle(now);
    }

    /// The flip of the last frame display `id` took has completed.
    pub fn flipped(&mut self, id: K) {
        if let Some(run) = self.displays.get_mut(&id).and_then(|d| d.run.as_mut()) {
            run.on_its_way = false;
        }
    }

    /// Whether display `id` draws on the clock.
    pub fn runs(&self, id: K) -> bool {
        self.displays.get(&id).is_some_and(|d| d.run.is_some())
    }

    /// The tick of the last frame display `id` took since it started to
    /// draw on the clock, for the tests.
    #[cfg(test)]
    pub fn last(&self, id: K) -> Option<Tick> {
        Some(self.displays.get(&id)?.run?.last?.0)
    }

    /// The displays that ask for a clock frame at `now`, in order of their
    /// ids.
    pub fn asks(&self, now: Instant) -> Vec<K> {
        self.displays
            .iter()
            .filter(|(_, d)| d.asks_from(self.rate).is_some_and(|at| at <= now))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// The earliest time after `now` at which a display that does not ask
    /// at `now` starts to ask: under a number, the next frame's due time;
    /// under `refresh`, the time the last frame's flip becomes overdue.
    /// `None` while every display either asks already or waits for a
    /// flip, whose event wakes the loop. A display that asks at `now` and
    /// that the loop cannot draw, as under a synchronized-output hold,
    /// adds no time, so the loop does not spin while it waits.
    pub fn due(&self, now: Instant) -> Option<Instant> {
        self.displays
            .values()
            .filter_map(|d| d.asks_from(self.rate))
            .filter(|&at| at > now)
            .min()
    }

    /// The loop takes a frame for display `id` at `now`, the turn's time,
    /// and the frame takes the tick this returns. The frame is now on its
    /// way, so the display asks for no other until its flip completes. A
    /// display that does not draw on the clock gives the still tick, time
    /// 0 and frame 0, and every frame a running display takes counts,
    /// whatever asked for it.
    pub fn take(&mut self, id: K, now: Instant) -> Tick {
        let (Some(start), Some(run)) = (
            self.start,
            self.displays.get_mut(&id).and_then(|d| d.run.as_mut()),
        ) else {
            return Tick::STILL;
        };
        let nanos =
            u64::try_from(now.saturating_duration_since(start).as_nanos()).unwrap_or(u64::MAX);
        let tick = match run.last {
            None => Tick::first(nanos),
            Some((last, _)) => last.next(nanos),
        };
        run.last = Some((tick, now));
        run.on_its_way = true;
        tick
    }

    /// Whether a display draws on the clock under what the clock knows now.
    fn holds(&self, d: &Display) -> bool {
        self.active && !self.blanked && self.rate != LookClock::Off && d.animated
    }

    /// Stops each display that no longer draws on the clock, stops the
    /// head's clock once none runs, and starts each display that now draws
    /// on it, starting the head's clock at `now` if it had stopped.
    fn settle(&mut self, now: Instant) {
        let holds: Vec<(K, bool)> = self
            .displays
            .iter()
            .map(|(id, d)| (id.clone(), self.holds(d)))
            .collect();
        for (id, holds) in &holds {
            if let Some(d) = self.displays.get_mut(id)
                && !holds
            {
                d.run = None;
            }
        }
        if self.displays.values().all(|d| d.run.is_none()) {
            self.start = None;
        }
        for (id, holds) in holds {
            if let Some(d) = self.displays.get_mut(&id)
                && holds
                && d.run.is_none()
            {
                self.start.get_or_insert(now);
                d.run = Some(Run {
                    since: now,
                    last: None,
                    on_its_way: false,
                });
            }
        }
    }
}

impl Display {
    /// How this display's frames are paced under `rate`.
    fn pace(&self, rate: LookClock) -> Pace {
        match rate {
            LookClock::PerSecond(n) => {
                let every = Duration::from_secs(1)
                    .checked_div(u32::from(n.get()))
                    .unwrap_or_default();
                match self.refresh {
                    Some(r) if every <= r => Pace::Flips,
                    _ => Pace::Every(every),
                }
            }
            LookClock::Refresh | LookClock::Off => Pace::Flips,
        }
    }

    /// The time from which this display asks for a clock frame, under
    /// `rate`; `None` while it does not run, or waits for a flip that is
    /// not overdue or that no fallback covers.
    fn asks_from(&self, rate: LookClock) -> Option<Instant> {
        let run = self.run?;
        let Some((_, taken)) = run.last else {
            return Some(run.since);
        };
        match (self.pace(rate), run.on_its_way) {
            (Pace::Flips, false) => Some(taken),
            (Pace::Every(every), false) => taken.checked_add(every),
            // the flip is overdue one refresh after the frame was taken
            (Pace::Flips, true) => self.refresh.and_then(|r| taken.checked_add(r)),
            (Pace::Every(_), true) => None,
        }
    }
}

#[cfg(test)]
mod tests;
