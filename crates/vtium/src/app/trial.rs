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
//! that a plain switch could not, unless root granted the trial. Root
//! grants a trial of one font file or font set that the batch does not
//! make active by writing a grant in this VT's run directory
//! ([`crate::trial_grant`]), which vtium-config asks for through `sudo
//! vtium-config apply`. While a trial of exactly that font runs, the
//! switch also takes the font files the grant names, and the font set's
//! helper is told them beside the batch's. A font file that a `-` line of
//! the batch turns off, in itself or by a folder above it, stays off.
//!
//! A kept trial keeps its grant for the session: keeping a look means the
//! console now draws that font, so the switch and the font set's helper
//! go on taking the granted files, and glyphs the font draws later still
//! come from them. The console drops the grant at `back:`, when the head
//! switches to another font, by a plain OSC 50 switch, a `back:` or a
//! trial of another font, when the session of the console ends, and at
//! [`TRIAL_MAX`] after a trial started that no `keep:` answered, the
//! recovery limit that ends a trial vtium-config never ended, as when it
//! crashed or lost its terminal. The font set's helper then reads the
//! batch alone again.
//!
//! References:
//! - ADR-1201 D4, its note of 2026-11-28: Try live sends the font and the size, and its three forms.
//! - ADR-1205 D4, its note of 2026-11-29: a trial draws active fonts only, and never adds a path to the batch.
//! - ADR-1205 D4, its note of 2026-11-30: a trial of a font that is not active runs only under root's grant, a kept trial keeps it for the session, and TRIAL_MAX is recovery, not permission.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use vtium_settings::batch::{Batch, Entry};
use vtium_settings::cullet;
use vtium_term::{FontRequest, FontTrial};

use super::App;
use crate::font::Chosen;
use crate::head::Head;
use crate::head::console::Fit;
use crate::helper::Launcher;
use crate::trial_grant;

/// The longest a trial runs on the console, the recovery limit.
/// vtium-config's countdown takes ten seconds, and the console ends a
/// trial that outlives this by itself, keeping the font and the size it
/// draws, and drops the trial's grant unless an earlier `keep:` kept it.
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
    /// Root's grant the trial runs under, where it tries a font the batch
    /// does not make active.
    grant: Option<trial_grant::Taken>,
}

/// Root's grant that a kept trial left a head drawing under. The head
/// keeps it while it draws the font the grant names, for the rest of the
/// session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptGrant {
    /// The font set or font file the trial kept, by the name OSC 50 gave.
    font: String,
    grant: trial_grant::Taken,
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
                if let Some(t) = self.end_trial(h, true)
                    && let Some(head) = self.heads.get_mut(h)
                {
                    head.kept_size.get_or_insert(t.before);
                    log::info!("Try live kept the font {}", super::logged_name(&t.font));
                }
            }
            Some(FontTrial::Back) => {
                let tried = self.end_trial(h, false);
                self.switch_font(h, &name);
                self.leave_kept_grant(h);
                if let Some(t) = tried {
                    self.give_size(h, t.before);
                }
            }
            None => {
                let tried = self.end_trial(h, false);
                let kept = self.heads.get_mut(h).and_then(|head| head.kept_size.take());
                self.switch_font(h, &name);
                self.leave_kept_grant(h);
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
    ///
    /// Where root's grant names exactly `name`, the trial runs under it: the
    /// switch takes the font files it names, and the font set's helper is
    /// told them. A trial it replaces drops its own grant, unless that is
    /// the same grant or the grant a kept trial left. A trial that switches
    /// the head to another font than a kept trial's drops that kept grant.
    fn start_trial(&mut self, h: usize, name: &str, points: Option<u32>, now: Instant) {
        self.choose_font(h);
        let grant = self.grants.read().filter(|r| r.grant.font == name);
        let Some(head) = self.heads.get_mut(h) else {
            return;
        };
        let running = head.trial.take();
        let kept = head.kept_grant.as_ref().map(|k| k.grant.id);
        let replaced = running.is_some();
        let before = running.as_ref().map_or_else(|| head.fit(), |t| t.before);
        head.trial = Some(Trial {
            font: name.to_owned(),
            before,
            until: now.checked_add(TRIAL_MAX).unwrap_or(now),
            grant: grant.clone(),
        });
        log::info!("Try live tries the font {}", super::logged_name(name));
        if let Some(old) = running
            && let Some(was) = old.grant
            && grant.as_ref().map(|g| g.id) != Some(was.id)
            && kept != Some(was.id)
        {
            self.grants.drop_grant(was.id);
            self.rehelp(&old.font);
        }
        if grant.is_some() {
            log::info!(
                "root granted the trial of the font {}",
                super::logged_name(name)
            );
            self.rehelp(name);
        }
        self.switch_font(h, name);
        self.leave_kept_grant(h);
        if !self.heads.get(h).is_some_and(|head| draws(head, name)) {
            // the console still draws the replaced trial's font at its
            // size, which the next plain switch gives back as a kept
            // trial's
            if let Some(t) = self.end_trial(h, false)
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
            head.console
                .session
                .term_mut()
                .terminal
                .set_font_trial(name, drawn);
        }
    }

    /// Ends head `h`'s trial, `kept` at `keep:` or not, and returns it. A
    /// kept trial's grant stays with the head as its kept grant, and the
    /// font set's helper goes on reading the granted files. A trial not
    /// kept drops the grant it ran under, unless that is the head's kept
    /// grant, and the font set's helper reads the batch alone again.
    fn end_trial(&mut self, h: usize, kept: bool) -> Option<Trial> {
        let head = self.heads.get_mut(h)?;
        let trial = head.trial.take()?;
        // the console shown may have changed since the trial began, so
        // every console of the head says no trial runs
        for console in head.consoles_mut() {
            console.session.term_mut().terminal.clear_font_trial();
        }
        let Some(grant) = trial.grant.clone() else {
            return Some(trial);
        };
        if kept {
            let was = head.kept_grant.replace(KeptGrant {
                font: trial.font.clone(),
                grant: grant.clone(),
            });
            if let Some(was) = was
                && was.grant.id != grant.id
            {
                self.grants.drop_grant(was.grant.id);
                self.rehelp(&was.font);
            }
        } else if head.kept_grant.as_ref().map(|k| k.grant.id) != Some(grant.id) {
            self.grants.drop_grant(grant.id);
        }
        self.rehelp(&trial.font);
        Some(trial)
    }

    /// Drops head `h`'s kept grant where the head no longer draws the font
    /// it names, after a switch to another font, and the font set's helper
    /// reads the batch alone again.
    fn leave_kept_grant(&mut self, h: usize) {
        let Some(head) = self.heads.get_mut(h) else {
            return;
        };
        let drawn = head
            .kept_grant
            .as_ref()
            .is_none_or(|k| draws(head, &k.font));
        if drawn {
            return;
        }
        if let Some(kept) = head.kept_grant.take() {
            self.grants.drop_grant(kept.grant.id);
            self.rehelp(&kept.font);
        }
    }

    /// Drops root's grant at the end of a session of head `h`'s console:
    /// the grant a kept trial left the head, and the grant in the run
    /// directory, whatever font it names, so a grant no trial took ends
    /// there too.
    pub(super) fn drop_grant_at_session_end(&mut self, h: usize) {
        if let Some(kept) = self
            .heads
            .get_mut(h)
            .and_then(|head| head.kept_grant.take())
        {
            self.grants.drop_grant(kept.grant.id);
            self.rehelp(&kept.font);
        }
        self.grants.drop_any();
    }

    /// The font files root granted the font `name` on `head`: those of a
    /// trial of `name` that runs under a grant, and those of the grant a
    /// kept trial of `name` left.
    fn head_granted<'a>(head: &'a Head, name: &str) -> impl Iterator<Item = &'a PathBuf> {
        let trial = head
            .trial
            .as_ref()
            .filter(|t| t.font == name)
            .and_then(|t| t.grant.as_ref());
        let kept = head
            .kept_grant
            .as_ref()
            .filter(|k| k.font == name)
            .map(|k| &k.grant);
        trial
            .into_iter()
            .chain(kept)
            .flat_map(|g| g.grant.paths.iter())
    }

    /// The font files root granted the font `name` on any head, each once,
    /// `None` where no head tries or keeps `name` under a grant.
    fn granted(&self, name: &str) -> Option<Vec<PathBuf>> {
        let mut paths: Vec<PathBuf> = self
            .heads
            .iter()
            .flat_map(|head| Self::head_granted(head, name))
            .cloned()
            .collect();
        paths.sort_unstable();
        paths.dedup();
        (!paths.is_empty()).then_some(paths)
    }

    /// The batch a granted font draws from: the console's, with each font
    /// file of `paths` that it does not hold, except one that a `-` line
    /// turns off, in itself or by a folder above it.
    fn granted_batch(paths: &[PathBuf]) -> Batch {
        let batch = &crate::font::gate().batch;
        let mut entries = batch.entries().to_vec();
        for path in paths {
            let off = path.ancestors().any(|p| batch.turns_off(p));
            if !off && !batch.holds(path) {
                entries.push(Entry::Path(path.clone()));
            }
        }
        Batch::new(entries)
    }

    /// The gate an OSC 50 switch of head `h` to `name` checks a font file's
    /// path against: the console's, whose batch also holds the font files
    /// root granted while head `h`'s trial of `name` runs under a grant, or
    /// while head `h` keeps the grant of a kept trial of `name`. The trust
    /// rule still judges each file's folder.
    pub(super) fn switch_gate(&self, h: usize, name: &str) -> Arc<cullet::Gate> {
        let gate = crate::font::gate();
        let mut paths: Vec<PathBuf> = self
            .heads
            .get(h)
            .into_iter()
            .flat_map(|head| Self::head_granted(head, name))
            .cloned()
            .collect();
        if paths.is_empty() {
            return gate;
        }
        paths.sort_unstable();
        paths.dedup();
        Arc::new(cullet::Gate::new(
            gate.rule.clone(),
            gate.mounts.clone(),
            Self::granted_batch(&paths),
        ))
    }

    /// The launcher the helper of the font set `name` starts from: the
    /// console's, whose active fonts also hold the font files root granted
    /// while a trial of `name` runs under a grant, or while a head keeps
    /// the grant of a kept trial of `name`.
    pub(super) fn launcher_for(&self, name: &str) -> Result<Launcher, String> {
        let launcher = self.launcher.clone()?;
        match self.granted(name) {
            Some(paths) => Ok(launcher.with_active(
                rustix::process::geteuid().as_raw(),
                &Self::granted_batch(&paths),
            )),
            None => Ok(launcher),
        }
    }

    /// Starts the helper of the font set `name` again where the active
    /// fonts it was told are not those [`App::launcher_for`] gives now, and
    /// draws the font set's glyphs again through it. A helper told them
    /// already keeps running, so a flood of the same trial starts none
    /// afresh. A font set with no helper yet gets the right one at its
    /// first need.
    fn rehelp(&mut self, name: &str) {
        let Ok(launcher) = self.launcher_for(name) else {
            return;
        };
        let Some(frit) = self.frits.get_mut(name) else {
            return;
        };
        let Some(helper) = frit.helper.as_mut() else {
            return;
        };
        if helper.active_request() == launcher.active() {
            return;
        }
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

    /// Tells the helper of each font set a granted trial tries, or a head
    /// keeps the grant of, its granted fonts again, after a new batch
    /// started every helper afresh with the batch alone.
    pub(super) fn rehelp_granted(&mut self) {
        let mut tried: Vec<String> = Vec::new();
        for head in &self.heads {
            let trial = head.trial.as_ref().filter(|t| t.grant.is_some());
            tried.extend(trial.map(|t| t.font.clone()));
            tried.extend(head.kept_grant.as_ref().map(|k| k.font.clone()));
        }
        tried.sort_unstable();
        tried.dedup();
        for name in tried {
            self.rehelp(&name);
        }
    }

    /// Ends head `h`'s trial where it has run past [`TRIAL_MAX`] at `now`,
    /// as when vtium-config quit without ending it, or where the console's
    /// session ended. The font and the size stay as a kept trial's, and
    /// the trial's grant is dropped unless an earlier `keep:` kept it.
    pub(super) fn end_trial_due(&mut self, h: usize, now: Instant, ended: bool) {
        let due = self
            .heads
            .get(h)
            .and_then(|head| head.trial.as_ref())
            .is_some_and(|t| ended || now >= t.until);
        if !due {
            return;
        }
        if let Some(t) = self.end_trial(h, false)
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
