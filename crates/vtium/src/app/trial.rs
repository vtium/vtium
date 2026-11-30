//! vtium-config's live trial on the console: Try live switches the shown
//! console to a font set, and to a look's size, for a few seconds, then
//! keeps it or puts back the font and the size the console drew before.
//!
//! vtium-config names the font in three forms of OSC 50 of its own
//! (`vtium-term`'s `terminal/font.rs`): `trial:SIZE:NAME` starts the
//! trial, `keep:NAME` keeps the font and the size, and `back:NAME` puts
//! back NAME at the size before the trial. A fourth, `trial:?`, asks
//! which trial runs, and the console answers with the font tried and the
//! size it draws at while one does, so vtium-config says a look is tried
//! only once the console shows it. The console remembers the size before
//! the trial itself, because vtium-config cannot ask for it. A kept
//! trial's size stays until the next plain OSC 50 switch, which gives back
//! the size from before the first kept trial, as when vtium-config leaves
//! after a kept trial and gives the console its start font back, or until
//! the console's session ends.
//!
//! A trial draws only the fonts the batch makes active, as any other OSC
//! 50 switch does: a font file the batch does not list is refused, and a
//! font set's fonts that the batch does not list count as missing. So any
//! program may send the trial's forms, and none of them reaches a font
//! that a plain switch could not. A trial ends at the latest [`TRIAL_MAX`]
//! after it started, or when the session of the console ends, so a
//! vtium-config that quits without ending its trial leaves no trial
//! behind.
//!
//! References:
//! - ADR-1201 D4, its note of 2026-11-28: Try live sends the font and the size, and its three forms.
//! - ADR-1205 D4, its note of 2026-11-29: a trial draws active fonts only, and never adds a path to the batch.

use std::time::{Duration, Instant};

use vtium_term::{FontRequest, FontTrial};

use super::App;
use crate::font::Chosen;
use crate::head::Head;
use crate::head::console::Fit;

/// The longest a trial runs on the console. vtium-config's countdown takes
/// ten seconds, and the console ends a trial that outlives this by
/// itself, keeping the font and the size it draws.
pub const TRIAL_MAX: Duration = Duration::from_secs(30);

/// A live trial that runs on a head's shown console.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trial {
    /// The font set tried, by the name OSC 50 gave.
    pub font: String,
    /// How the shown console fitted the displays before the trial, which
    /// `back:` gives back.
    before: Fit,
    /// When the console ends the trial by itself.
    until: Instant,
}

impl Trial {
    /// When the console ends the trial by itself, which the loop wakes
    /// for.
    pub fn until(&self) -> Instant {
        self.until
    }
}

/// Whether `head` draws the font OSC 50 names `name`.
fn draws(head: &Head, name: &str) -> bool {
    match head.chosen() {
        Chosen::Frit { name: now, .. } => now == name,
        Chosen::Builtin { name: Some(n), .. } => *n == name,
        Chosen::Builtin { name: None, .. } => false,
    }
}

impl App {
    /// OSC 50 asked head `h`'s shown console for a font, `now`: a plain
    /// switch, or one of the live trial's three forms.
    pub(super) fn font_request(&mut self, h: usize, request: FontRequest, now: Instant) {
        let FontRequest { name, trial } = request;
        match trial {
            Some(FontTrial::Start { points }) => self.start_trial(h, &name, points, now),
            Some(FontTrial::Keep) => {
                if let Some(t) = self.end_trial(h)
                    && let Some(head) = self.heads.get_mut(h)
                {
                    head.kept_size.get_or_insert(t.before);
                    log::info!("Try live kept the font {}", super::logged_name(&t.font));
                }
            }
            Some(FontTrial::Back) => {
                let tried = self.end_trial(h);
                self.switch_font(h, &name);
                if let Some(t) = tried {
                    self.give_size(h, t.before);
                }
            }
            None => {
                let tried = self.end_trial(h);
                let kept = self.heads.get_mut(h).and_then(|head| head.kept_size.take());
                self.switch_font(h, &name);
                if let Some(fit) = kept.or(tried.map(|t| t.before)) {
                    self.give_size(h, fit);
                }
            }
        }
    }

    /// Starts a trial of the font `name` on head `h`, at `points` where it
    /// is given, `Some(0)` for the automatic size. The trial goes ahead
    /// whatever the console draws now, so a trial of the font it draws at
    /// another size, or of exactly what it draws, runs as any other. A
    /// trial that replaces one still running keeps the size from before the
    /// first. A font the switch refuses ends the trial at once, and the
    /// console's answer to vtium-config's query names the font it kept.
    /// Where the refused trial replaced one still running, the console
    /// keeps that trial's font and size on screen, and keeps the size from
    /// before the first trial as a kept trial's, for the next plain switch
    /// to give back.
    /// A trial that goes ahead is reported to OSC 50's `trial:?` with the
    /// size the console then draws at, so vtium-config says the trial
    /// runs only once the console's answer shows it.
    fn start_trial(&mut self, h: usize, name: &str, points: Option<u32>, now: Instant) {
        self.choose_font(h);
        let Some(head) = self.heads.get_mut(h) else {
            return;
        };
        let running = head.trial.take();
        let replaced = running.is_some();
        let before = running.as_ref().map_or_else(|| head.fit(), |t| t.before);
        head.trial = Some(Trial {
            font: name.to_owned(),
            before,
            until: now.checked_add(TRIAL_MAX).unwrap_or(now),
        });
        log::info!("Try live tries the font {}", super::logged_name(name));
        self.switch_font(h, name);
        if !self.heads.get(h).is_some_and(|head| draws(head, name)) {
            // the console still draws the replaced trial's font at its
            // size, which the next plain switch gives back as a kept
            // trial's
            if let Some(t) = self.end_trial(h)
                && replaced
                && let Some(head) = self.heads.get_mut(h)
            {
                head.kept_size.get_or_insert(t.before);
            }
            return;
        }
        if let Some(points) = points {
            self.take_points(h, points);
        }
        if let Some(head) = self.heads.get_mut(h) {
            let drawn = if head.auto_size { Some(0) } else { head.points };
            head.console.term.terminal.set_font_trial(name, drawn);
        }
    }

    /// Ends head `h`'s trial, kept or not, and returns it.
    fn end_trial(&mut self, h: usize) -> Option<Trial> {
        let head = self.heads.get_mut(h)?;
        let trial = head.trial.take()?;
        // the console shown may have changed since the trial began, so
        // every console of the head says no trial runs
        for console in head.consoles_mut() {
            console.term.terminal.clear_font_trial();
        }
        Some(trial)
    }

    /// Ends head `h`'s trial where it has run past [`TRIAL_MAX`] at `now`,
    /// as when vtium-config quit without ending it, or where the console's
    /// session ended. The font and the size stay as a kept trial's.
    pub(super) fn end_trial_due(&mut self, h: usize, now: Instant, ended: bool) {
        let due = self
            .heads
            .get(h)
            .and_then(|head| head.trial.as_ref())
            .is_some_and(|t| ended || now >= t.until);
        if !due {
            return;
        }
        if let Some(t) = self.end_trial(h)
            && let Some(head) = self.heads.get_mut(h)
        {
            if !ended {
                head.kept_size.get_or_insert(t.before);
            }
            log::info!(
                "Try live's trial of the font {} ended without vtium-config",
                super::logged_name(&t.font)
            );
        }
    }

    /// Head `h` draws at `points`, a look's `font-size`, as a configured
    /// size is drawn: following the displays' density, or the automatic
    /// size for 0. A size the font draws nothing at leaves the size as it
    /// was, with one line saying why.
    fn take_points(&mut self, h: usize, points: u32) {
        self.drop_climb(h);
        let Some(head) = self.heads.get_mut(h) else {
            return;
        };
        let before = head.fit();
        head.points = (points != 0).then_some(points);
        head.auto_size = points == 0;
        head.asked = None;
        let outline = head.chosen().outline();
        if let Some(frit) = head
            .frit()
            .filter(|_| outline)
            .and_then(|n| self.frits.get_mut(n))
        {
            frit.own.retain(|_, answer| answer.is_ok());
        }
        if self.relayout(h) {
            return;
        }
        self.give_size(h, before);
        log::warn!(
            "Try live asked for {points} pt, which the font draws nothing at, so the size stays"
        );
    }

    /// Head `h` fits the displays as `fit` says again: its size in points
    /// or pixels, and a grid a program asked for.
    fn give_size(&mut self, h: usize, fit: Fit) {
        self.drop_climb(h);
        let Some(head) = self.heads.get_mut(h) else {
            return;
        };
        head.points = fit.points;
        head.auto_size = fit.auto_size;
        head.font_size = fit.font_size;
        head.asked = fit.asked;
        head.refont = true;
        self.relayout(h);
    }
}
