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
//! the trial itself, because vtium-config cannot ask for it. A kept trial's size
//! stays until the next plain OSC 50 switch, which gives back the size
//! from before the first kept trial, as when vtium-config leaves after a
//! kept trial and gives the console its start font back.
//!
//! While the trial runs, the font helper of the font set it tries is told
//! the active fonts as a trial's. That helper may then also open a font
//! file the batch does not list yet, as long as the file passes the trust
//! rule, so a font the person's draft activates draws before the draft is
//! saved. The helper starts again with the batch alone as the trial ends,
//! kept or not, and the font set's glyphs are drawn again from the batch.
//! A trial ends at the latest [`TRIAL_MAX`] after it started, or when the
//! session of the console ends, so a vtium-config that quits without
//! ending its trial leaves no helper with wider fonts behind.
//!
//! References:
//! - ADR-1201 D4, its note of 2026-11-28: Try live sends the font and the size, and its three forms.
//! - ADR-1205 D4, its note of 2026-11-28: during a live trial the font helper may open trusted fonts the batch does not list yet.

use std::time::{Duration, Instant};

use vtium_settings::batch::{Batch, Entry};
use vtium_settings::cullet;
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
    /// A trial that goes ahead is reported to OSC 50's `trial:?` with the
    /// size the console then draws at, so vtium-config says the trial
    /// runs only once the console's answer shows it.
    fn start_trial(&mut self, h: usize, name: &str, points: Option<u32>, now: Instant) {
        self.choose_font(h);
        let Some(head) = self.heads.get_mut(h) else {
            return;
        };
        let running = head.trial.take();
        let before = running.as_ref().map_or_else(|| head.fit(), |t| t.before);
        head.trial = Some(Trial {
            font: name.to_owned(),
            before,
            until: now.checked_add(TRIAL_MAX).unwrap_or(now),
        });
        log::info!("Try live tries the font {}", super::logged_name(name));
        if let Some(old) = running.filter(|t| t.font != name) {
            self.rehelp(&old.font);
        }
        // a helper that already draws the font set reads the trial's fonts
        // from now on; a new one starts with them
        self.rehelp(name);
        self.switch_font(h, name);
        if !self.heads.get(h).is_some_and(|head| draws(head, name)) {
            self.end_trial(h);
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

    /// Ends head `h`'s trial, kept or not, and returns it: the font set's
    /// helper starts again with the batch alone.
    fn end_trial(&mut self, h: usize) -> Option<Trial> {
        let head = self.heads.get_mut(h)?;
        let trial = head.trial.take()?;
        // the console shown may have changed since the trial began, so
        // every console of the head says no trial runs
        for console in head.consoles_mut() {
            console.term.terminal.clear_font_trial();
        }
        self.rehelp(&trial.font);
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
                "Try live's trial of the font {} ended without vtium-config, so the font helper reads the active fonts alone again",
                super::logged_name(&t.font)
            );
        }
    }

    /// The gate an OSC 50 switch to `name` checks a font file's path
    /// against: the console's, whose batch also lists `name` while a live
    /// trial tries that path, so a trusted font the person's draft
    /// activates can be tried. The trust rule still judges its folder.
    pub(super) fn switch_gate(&self, name: &str) -> std::sync::Arc<cullet::Gate> {
        let gate = crate::font::gate();
        if !name.contains('/') || !self.tried(name) {
            return gate;
        }
        let mut entries = gate.batch.entries().to_vec();
        entries.push(Entry::Path(name.into()));
        std::sync::Arc::new(cullet::Gate::new(
            gate.rule.clone(),
            gate.mounts.clone(),
            Batch::new(entries),
        ))
    }

    /// Whether a trial that runs on any head tries the font set `name`,
    /// whose helper then reads the trial's fonts.
    pub(super) fn tried(&self, name: &str) -> bool {
        self.heads
            .iter()
            .any(|head| head.trial.as_ref().is_some_and(|t| t.font == name))
    }

    /// Starts the helper of the font set `name` again, told the active
    /// fonts as a trial's while a trial tries it and the batch alone
    /// otherwise, and draws the font set's glyphs again through it. A font
    /// set with no helper yet gets the right one at its first need.
    fn rehelp(&mut self, name: &str) {
        let trial = self.tried(name);
        let Ok(launcher) = &self.launcher else {
            return;
        };
        let launcher = if trial {
            launcher.for_trial()
        } else {
            launcher.clone()
        };
        let Some(frit) = self.frits.get_mut(name) else {
            return;
        };
        let Some(helper) = frit.helper.as_mut() else {
            return;
        };
        helper.begin_again(&launcher);
        frit.own.clear();
        frit.asked.clear();
        for h in 0..self.heads.len() {
            let Some(head) = self.heads.get_mut(h) else {
                continue;
            };
            if head.frit() != Some(name) {
                continue;
            }
            let mut visible: Vec<char> = head.visible().into_iter().flat_map(|s| s.chars).collect();
            visible.sort_unstable();
            visible.dedup();
            for v in head.views.values_mut() {
                v.glyphs_changed(&visible);
            }
            head.draw_now = true;
            self.ask_glyphs(h);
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
