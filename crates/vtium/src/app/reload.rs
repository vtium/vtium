//! The reload: vtium reads vtium.conf and the batch again while it runs,
//! and applies what it can without ending a session.
//!
//! A reload reads the file with the reader vtium started with, and logs
//! what a start logs for it. A file that applies changes the running
//! configuration in full; one that does not changes nothing, and the log
//! says why. Each key that changed takes effect as its class says. A key
//! that applies at once reaches every head and every console, the shown
//! one and the hidden ones, and the sessions, screens and scrollback stay.
//! A key that waits keeps its running value where a restart alone changes
//! it, or reaches each console at its next session, and the log names
//! each such key with what it waits for. A key of the class that applies
//! at once which a running vtium cannot change yet waits for a restart in
//! the same way, so no changed key is left unnamed. A change to the heads,
//! the rules or a display key starts the heads again in place, which
//! `reheads.rs` does: every session, screen and scrollback stays, and a
//! head that the file removes while it holds sessions keeps running as it
//! was until its last session ends, which the answer names.
//!
//! What a program chose stays. A color it set itself keeps its value
//! until the program resets it, and a font it switched to keeps drawing
//! until its session ends, while a font trial that runs is left as it is.
//!
//! A request `next-session` on the control socket says that a new
//! vtium.conf is installed and waits, as a Save away from the console
//! leaves it: vtium answers `ok` and changes nothing yet. When a session
//! ends, as the person logs out, vtium reloads before the console's next
//! session starts, so that login draws the new file and takes the keys
//! that wait for a console's next session. A restart reads the file too.
//!
//! In one process SIGHUP, or a request to reload on the control socket,
//! asks for a reload, which runs at the end of the loop's next turn, so a
//! reload never runs inside a turn, and several signals and requests
//! before that turn ask for one reload. Each request gets that reload's
//! answer once it has applied. Under the privilege split the root process
//! owns the reload and the control socket, so the drawing process takes
//! no signal for it and reloads only when its root process orders it.
//!
//! A process that runs under systemd with no root process beside it tells
//! systemd that a reload begins, with `RELOADING=1` and the monotonic
//! clock's time, and that it ended, with `READY=1`, whether the file
//! applied or not, so `systemctl status` shows the unit reloading
//! meanwhile.
//!
//! References:
//! - ADR-1406 D1: SIGHUP and the control socket's `reload` trigger a reload, between two turns of the loop, and what systemd is told.
//! - ADR-1406 D7: the answer to a request.
//! - ADR-1406 D2: the same reader and checks as a start, which file applies, all or nothing, and the log.
//! - ADR-1406 D3: when a changed key takes effect, by its class.
//! - ADR-1406 D4: a changed color scheme applies at once, and a program's own colors stay.
//! - ADR-1406 D5: a font a program switched stays until its session ends.
//! - ADR-1406 D6: a change that would end sessions waits for them to end.
//! - ADR-1406 D8: under the split the drawing process ignores SIGHUP.
//! - The UI spec's Fonts and looks, decision 2 (<https://github.com/vtium/vtium-config/blob/main/docs/design-notes/vtium-config/ui-spec/fonts-and-looks.md>): a Save away from the console leaves the running sessions, and the next login on a VT takes the change.

use std::path::Path;
use std::time::Instant;

use vtium_platform::event_loop::{Loop, Signal};
use vtium_settings::keys::reload::{Change, Place, Reload, changes};
use vtium_settings::{Outcome, Policy, Read, Rest, Stated};

use super::{App, physical_memory, to_usize, words};
use crate::config::{Config, File, Loaded, Problem, keys};
use crate::control::{Listener, Who};
use crate::survive::notify::Notifier;
use crate::term::Recolor;

/// Why a reload changed nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The file has an error that drops something.
    Invalid,
    /// The file fails the ownership check, or cannot be read.
    Untrusted,
    /// There is no file.
    Missing,
    /// The file states an open policy while a closed one runs.
    ClosedPolicy,
}

impl Refused {
    /// The reason's code, as the answer to a reload request gives it.
    pub fn code(self) -> &'static str {
        match self {
            Refused::Invalid => "invalid",
            Refused::Untrusted => "untrusted",
            Refused::Missing => "missing",
            Refused::ClosedPolicy => "closed-policy",
        }
    }

    /// The reason in words, as the log gives it.
    pub fn said(self) -> &'static str {
        match self {
            Refused::Invalid => words::RELOAD_INVALID,
            Refused::Untrusted => words::RELOAD_UNTRUSTED,
            Refused::Missing => words::RELOAD_MISSING,
            Refused::ClosedPolicy => words::RELOAD_CLOSED_POLICY,
        }
    }
}

/// The log line when `next-session` says that a new vtium.conf is
/// installed and waits for the next session, in one process or in the
/// root process under the split.
pub fn waits_said() -> &'static str {
    words::RELOAD_WAITS
}

/// When a changed key that a reload leaves running takes effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waits {
    /// At each console's next session.
    NextSession,
    /// At vtium's next start.
    Restart,
    /// When the last session of a head the file removed or renamed ends.
    SessionsEnd,
}

impl Waits {
    /// The code, as the answer to a reload request gives it.
    pub fn code(self) -> &'static str {
        match self {
            Waits::NextSession => "next-session",
            Waits::Restart => "restart",
            Waits::SessionsEnd => "sessions-end",
        }
    }
}

/// What a reload did: each changed key that waits, with what it waits
/// for, and each head kept for its sessions, by its name, or why nothing
/// changed.
pub type Reloaded = Result<Vec<(Waits, String)>, Refused>;

/// The keys of the class that applies at once that a running vtium cannot
/// change yet. Each waits for a restart and keeps its running value. The
/// font helper's launcher reads `font-paths` at the start, and the font
/// sources read `font-frits` there.
const NOT_YET_IN_PLACE: [&keys::Key; 2] = [&keys::FONT_PATHS, &keys::FONT_FRITS];

/// The bytes of a vtium.conf that was read, which a reload compares the
/// next file with; empty where no file was read.
pub(super) fn bytes_of(file: &File) -> Vec<u8> {
    match file {
        File::Read(bytes) => bytes.clone(),
        File::Missing | File::Untrusted(_) | File::Inaccessible => Vec::new(),
    }
}

/// What tells systemd that a reload begins: `RELOADING=1`, with the
/// monotonic clock's time in microseconds, as sd_notify(3) asks.
fn reloading() -> String {
    let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    let usec = u64::try_from(now.tv_sec)
        .unwrap_or(0)
        .saturating_mul(1_000_000)
        .saturating_add(u64::try_from(now.tv_nsec).unwrap_or(0) / 1_000);
    format!("RELOADING=1\nMONOTONIC_USEC={usec}\n")
}

/// Takes SIGHUP through the loop `lp`. In one process each signal asks
/// for a reload at the end of the next turn. Under the privilege split,
/// with `split`, the drawing process logs the signal and does nothing
/// else, because its root process owns the reload and orders it. A
/// signal left at its default action would end the drawing process.
pub fn listen(lp: &mut Loop<App>, split: bool) -> std::io::Result<()> {
    if split {
        lp.on_signal(Signal::SIGHUP, |_| {
            log::info!(
                "vtium's drawing process ignores SIGHUP: its root process reloads the configuration"
            );
        })
    } else {
        lp.on_signal(Signal::SIGHUP, App::ask_reload)
    }
}

impl App {
    /// Asks for a reload at the end of the next turn, as SIGHUP does.
    pub fn ask_reload(&mut self) {
        self.reload_due = true;
    }

    /// Tells `notifier`, the unit's notification socket, when each reload
    /// begins and ends. `main` gives it to a process with no root process
    /// beside it. A socket that could not be opened is logged, and the
    /// reloads tell systemd nothing.
    pub fn set_notifier(&mut self, notifier: std::io::Result<Notifier>) {
        match notifier {
            Ok(notifier) => self.notifier = Some(notifier),
            Err(e) => log::warn!("{}", words::systemd_unreachable(&e)),
        }
    }

    /// Sends `text` to systemd's notification socket, where there is one.
    /// A send that fails is logged, and the reload goes on.
    fn tell_systemd(&self, text: &str) {
        if let Some(notifier) = &self.notifier
            && let Err(e) = notifier.send(text)
        {
            log::warn!("{}", words::systemd_not_told(&e));
        }
    }

    /// Listens on the control socket `socket`, which
    /// [`crate::control::bind_for`] bound, for requests to reload from
    /// whoever [`Who::here`] allows. A socket the loop cannot watch is
    /// logged, and SIGHUP still reloads.
    pub fn listen_control(&mut self, socket: std::os::fd::OwnedFd) {
        self.listen_control_for(socket, Who::here());
    }

    /// [`App::listen_control`], allowing whoever `who` allows.
    pub(crate) fn listen_control_for(&mut self, socket: std::os::fd::OwnedFd, who: Who) {
        match Listener::watch(socket, &self.handle) {
            Ok(listener) => self.control = Some((listener, who)),
            Err(e) => log::warn!("{}", words::control_unwatched(&e)),
        }
    }

    /// The numbers of the consoles' ptys, `/dev/pts/N`, whose users may
    /// ask for a reload.
    fn console_ptys(&self) -> Vec<u32> {
        self.heads
            .iter()
            .flat_map(|h| h.consoles())
            .filter_map(|c| c.session.pty())
            .filter_map(|p| crate::control::pts_number(p.master()))
            .collect()
    }

    /// Runs the reload asked for, at the end of a turn: by SIGHUP, or by
    /// requests on the control socket, which it answers once the reload
    /// has applied. Several requests before the turn's end share one
    /// reload and its answer. `head active` and `identify` are answered at once, and the
    /// control socket's other requests, and the trial they run, are served
    /// first (`conf_trial.rs`). While a
    /// trial of a candidate runs, nothing reloads, each request gets
    /// `error trial-running`, and systemd hears the reload begin and end.
    ///
    /// References:
    /// - ADR-1406 D2, D7: a reload during a trial answers `trial-running` and changes nothing.
    pub(super) fn reload_turn(&mut self, now: Instant) {
        let taken = match &self.control {
            Some((listener, who)) => listener.requests(who, &self.console_ptys()),
            None => Vec::new(),
        };
        let mut trials = Vec::new();
        for (request, asked) in taken {
            match request {
                crate::control::Request::Reload => {
                    self.reload_due = true;
                    self.asking.push(asked);
                }
                crate::control::Request::NextSession => {
                    log::info!("{}", waits_said());
                    self.reload_waits = true;
                    asked.answer(&vtium_settings::control::Answer::Ok(Vec::new()).to_string());
                }
                crate::control::Request::HeadActive(name) => {
                    asked.answer(&self.head_active(&name).to_string());
                }
                crate::control::Request::Identify => {
                    asked.answer(&self.identify(now).to_string());
                }
                request => trials.push((request, asked)),
            }
        }
        self.serve_trial(trials, now);
        if std::mem::take(&mut self.reload_due) {
            // A trial's candidate runs, and the configuration to go back to
            // waits in memory, so a reload would replace one or the other.
            // systemd still hears the reload begin and end, as under the
            // split (`Reloads::begin`), so its reload ends at once.
            if self.trial_runs() {
                self.tell_systemd(&reloading());
                log::warn!("{}", words::RELOAD_TRIAL_RUNNING);
                let line = vtium_settings::control::Answer::TrialRunning.to_string();
                for asked in std::mem::take(&mut self.asking) {
                    asked.answer(&line);
                }
                self.tell_systemd("READY=1\n");
                return;
            }
            let reloaded = self.reload_at(now);
            self.state_due = true;
            let line = crate::control::answer(&reloaded);
            for asked in std::mem::take(&mut self.asking) {
                asked.answer(&line);
            }
        }
    }

    /// Reloads the vtium.conf that `next-session` said waits, as a session
    /// of head `h` ended, so the console's next session starts with it;
    /// returns where head `h` is after the reload, by its name, `None`
    /// where it is gone. While a trial runs, nothing reloads, and the file
    /// waits for the next session that ends after the trial.
    pub(super) fn reload_waiting(&mut self, h: usize, now: Instant) -> Option<usize> {
        if !self.reload_waits || self.trial_runs() {
            return Some(h);
        }
        self.reload_waits = false;
        let name = self.heads.get(h)?.name().to_owned();
        let _ = self.reload_at(now);
        self.state_due = true;
        self.heads.iter().position(|head| head.name() == name)
    }

    /// Reads vtium.conf and the batch again and applies them, as the
    /// module says. Returns each changed key that waits, or why nothing
    /// changed. A seat given no reader reads no file, so nothing changes,
    /// as for a missing file. This is the one entry point of a reload,
    /// whatever asked for it.
    pub fn reload(&mut self) -> Reloaded {
        let now = (self.clock)();
        self.reload_at(now)
    }

    /// The reload at `now`, between the two words to systemd.
    fn reload_at(&mut self, now: Instant) -> Reloaded {
        self.tell_systemd(&reloading());
        let reloaded = match self.reread.as_mut() {
            Some(read) => {
                let loaded = read();
                self.apply(loaded, now)
            }
            None => Err(Refused::Missing),
        };
        match &reloaded {
            Ok(_) => log::info!("{}", words::RELOADED),
            Err(why) => log::warn!("{}", why.said()),
        }
        self.tell_systemd("READY=1\n");
        reloaded
    }

    /// Applies `loaded`, a vtium.conf that was read, and the batch, where
    /// it applies: the installed one at a reload, or a candidate at a
    /// trial. Both go through the same checks and the same changes, and
    /// the log names each changed key that waits. Returns those keys, or
    /// why nothing changed. The configuration a session kept from a
    /// preview, then the looks that sessions kept, are laid over the file
    /// first, so a reload keeps each (`kept_conf.rs`, `look_trial.rs`). A
    /// kept configuration that the file no longer fits yields to the file.
    pub(super) fn apply(&mut self, mut loaded: Loaded, now: Instant) -> Reloaded {
        let installed = self
            .lay_kept_conf(&mut loaded)
            .and_then(|laid| self.fit_kept_conf(&mut loaded, laid));
        let kept = self.lay_kept_looks(&mut loaded);
        let start = self.admit(&loaded)?;
        if let (Some(conf), Some(laid)) = (self.kept_conf.as_mut(), installed) {
            conf.applied(laid);
        }
        if let Some(kept) = kept {
            self.take_kept(kept);
        }
        let outcome = self.outcome.reload(&start.read());
        let waiting = self.put(loaded.config, bytes_of(&loaded.file), start, outcome, now);
        for (when, key) in &waiting {
            log::info!(
                "{}",
                match when {
                    Waits::NextSession => words::waits_for_next_session(key),
                    Waits::Restart => words::waits_for_restart(key),
                    Waits::SessionsEnd => words::waits_for_sessions_end(key),
                }
            );
        }
        Ok(waiting)
    }

    /// The heads' start of `file`, read from `path`, on the VT vtium runs
    /// on, so the heads it starts again are the heads of that VT alone
    /// (ADR-1401 D2). A reload, the trial of a configuration and its end,
    /// and a kept look laid again each run it.
    pub(super) fn head_file(&self, path: &Path, file: &File) -> crate::head::Start {
        crate::head::rules(path, file).on_vt(self.vt_heads.vt())
    }

    /// The heads' start of `loaded`, once its warnings are logged, or why
    /// it does not apply while the running policy runs.
    pub(super) fn admit(&self, loaded: &Loaded) -> Result<crate::head::Start, Refused> {
        for w in crate::check::warnings(loaded) {
            crate::warn::warn(w);
        }
        let start = self.head_file(&loaded.path, &loaded.file);
        match self.refused(&loaded.file, &start, &loaded.reports) {
            Some(why) => Err(why),
            None => Ok(start),
        }
    }

    /// Why `file`, whose heads' start is `start` and whose top level gave
    /// `reports`, does not apply while the running policy runs, or `None`
    /// when it applies. It logs nothing.
    pub(super) fn refused(
        &self,
        file: &File,
        start: &crate::head::Start,
        reports: &[crate::config::Report],
    ) -> Option<Refused> {
        match file {
            File::Read(_) => App::refusal(self.outcome.policy, start.read(), reports),
            File::Missing => Some(Refused::Missing),
            File::Untrusted(_) | File::Inaccessible => Some(Refused::Untrusted),
        }
    }

    /// Makes `config`, read from the vtium.conf whose bytes are `new`, with
    /// the heads' start `start`, the running configuration under
    /// `outcome`, and reads the batch again. Each changed key takes effect
    /// as its class says. Returns each changed key that waits, with what
    /// it waits for.
    pub(super) fn put(
        &mut self,
        mut config: Config,
        new: Vec<u8>,
        start: crate::head::Start,
        outcome: Outcome,
        now: Instant,
    ) -> Vec<(Waits, String)> {
        let changed = changes(&self.running_file, &new);
        let (mut waiting, rebuilt) = self.waiting(&changed, &mut config);
        let rebuild = rebuilt
            || super::reheads::reshaped(&self.file_rules, &start.rules)
            || self.drawings_move(&start);
        if rebuild {
            for name in self.kept_for_sessions(&start) {
                waiting.push((Waits::SessionsEnd, name));
            }
        }
        self.running_file = new;
        self.config = config;
        self.outcome = outcome;
        // The looks the file has now, under the heads, rules and labels
        // that run until the heads start again.
        self.rules.looks.clone_from(&start.rules.looks);
        let names: Vec<&'static str> = changed.iter().map(|c| c.key.name).collect();
        self.take_live(&names, now);
        crate::config::Config::forget_palettes();
        self.batch_changed(true);
        if rebuild {
            self.ask_reheads(Some(start), &names);
        } else {
            // The same heads and rules, with the keys and lines the file
            // has now.
            self.rules = crate::head::route::in_force(start.rules.clone(), &self.config);
            self.file_rules = start.rules;
        }
        if !self.reheads_now() {
            for h in 0..self.heads.len() {
                self.reload_head(h, &names);
            }
        }
        if names.iter().any(|k| k.starts_with("pointer-")) {
            self.reload_pointers();
        }
        waiting
    }

    /// Why the trusted file whose sections read as `read`, with the top
    /// level's `reports`, does not apply while the policy `policy` runs,
    /// or `None` when it applies. Under the privilege split the root
    /// process decides by it too, before it orders the drawing process to
    /// reload. A key vtium does not know, or one its
    /// place does not take, is reported and ignored as at a start, and a
    /// key binding by its old name is read by its new one, so neither
    /// stops the file. A value a known key cannot take does.
    ///
    /// References:
    /// - ADR-1401 D7, its note of 2026-11-23: a file with an error that drops something, and an ignored key that counts as an unknown one.
    pub fn refusal(
        policy: Policy,
        read: Read,
        reports: &[crate::config::Report],
    ) -> Option<Refused> {
        let top = reports.iter().any(|r| {
            matches!(r.origin, crate::config::Origin::File { .. })
                && !matches!(
                    r.problem,
                    Problem::UnknownKey(_)
                        | Problem::CommandLineOnly(_)
                        | Problem::SectionOnly(_)
                        | Problem::Renamed { .. }
                        | Problem::Clamped { .. }
                )
        });
        let stated = match read {
            _ if top => return Some(Refused::Invalid),
            Read::Trusted(t) if !matches!(t.rest, Rest::Partly | Rest::Broken) => t.stated,
            Read::Trusted(_) => return Some(Refused::Invalid),
            // a file with no section runs the compiled-in flow
            Read::Missing => Stated::Unset,
            Read::Untrusted | Read::Inaccessible => return Some(Refused::Untrusted),
        };
        match (policy, stated) {
            (_, Stated::Unreadable) => Some(Refused::Invalid),
            (Policy::Closed, Stated::Unset | Stated::Open) => Some(Refused::ClosedPolicy),
            _ => None,
        }
    }

    /// Each key of `changed` that waits, with what it waits for, and
    /// whether a key changed whose heads start again in place. Every key
    /// that waits for a restart keeps its running value in `config`, the
    /// configuration the reload read, and so does each key of
    /// [`NOT_YET_IN_PLACE`]. A key whose heads start again in place waits
    /// for nothing: `reheads.rs` applies it, a lowered console cap
    /// included, which closes no console but opens none past it.
    /// A scrollback cap applies at once when it rises, and when it falls,
    /// each console takes it at its next session, so that no screen loses
    /// lines. A raised `sb-size-cap` waits for a restart, since a running
    /// console's scrollback keeps the cap it was made with. A key the
    /// command line sets keeps the command line's value, so its change in
    /// the file waits for nothing.
    fn waiting(&self, changed: &[Change], config: &mut Config) -> (Vec<(Waits, String)>, bool) {
        let mut out: Vec<(Waits, String)> = Vec::new();
        let mut kept: Vec<&'static keys::Key> = Vec::new();
        let mut rebuilt = false;
        for c in changed {
            let cmdline = matches!(
                config.origin(c.key),
                Some(crate::config::Origin::CommandLine { .. })
            );
            let not_yet = NOT_YET_IN_PLACE.iter().any(|k| k.name == c.key.name);
            let when = match c.key.reload {
                _ if cmdline && c.place == Place::Top => None,
                Reload::InPlace if not_yet => {
                    kept.push(c.key);
                    Some(Waits::Restart)
                }
                Reload::InPlace => None,
                Reload::RaisedInPlace => {
                    let new = config.number(c.key).unwrap_or(u64::MAX);
                    let old = self.config.number(c.key).unwrap_or(u64::MAX);
                    if new < old {
                        Some(Waits::NextSession)
                    } else if new > old && c.key.name == keys::SB_SIZE_CAP.name {
                        kept.push(c.key);
                        Some(Waits::Restart)
                    } else {
                        None
                    }
                }
                Reload::NextSession => Some(Waits::NextSession),
                Reload::HeadRebuilt => {
                    rebuilt = true;
                    None
                }
                Reload::Restart => {
                    kept.push(c.key);
                    Some(Waits::Restart)
                }
            };
            if let Some(when) = when
                && !out.iter().any(|(w, k)| *w == when && k == c.key.name)
            {
                out.push((when, c.key.name.to_owned()));
            }
        }
        config.take_keys(&self.config, &kept);
        (out, rebuilt)
    }

    /// Takes the keys the seat reads once from the configuration that a
    /// reload applied: the switches, the key bindings, the blank's
    /// timeout, the on-screen display, who shows the kernel's messages,
    /// the keyboard's layout and repeat, the pointer's hide time, and the
    /// scrollback a console opened
    /// from now on gets. A raised scrollback cap reaches every console at
    /// once, in the settings record each takes, and a lowered one waits
    /// for each console's next session. `changed` names the keys the
    /// reload changed.
    fn take_live(&mut self, changed: &[&'static str], now: Instant) {
        let config = &self.config;
        self.oneshot = config.switch(&keys::ONESHOT);
        self.clipboard_write = config.switch(&keys::CLIPBOARD_WRITE);
        self.program_blank = config.switch(&keys::PROGRAM_BLANK);
        self.bell = config.switch(&keys::BELL);
        self.bindings = crate::grab::Bindings::of(config);
        self.hide_while_typing = config.switch(&keys::POINTER_HIDE_WHILE_TYPING);
        self.natural_scrolling = config.switch(&keys::NATURAL_SCROLLING);
        self.osd = crate::osd::Osd::configured(config);
        self.kernel_deferral = crate::kernel::Deferral::configured(config);
        if let Some(kernel) = self.kernel.as_mut() {
            kernel.set_deferral(self.kernel_deferral);
        }
        let dpms = config
            .number(&keys::DPMS_TIMEOUT)
            .map(std::time::Duration::from_secs)
            .filter(|d| !d.is_zero());
        if dpms != self.dpms_timeout {
            self.dpms_timeout = dpms;
            self.blank.set_timeout(dpms, now);
        }
        self.caps = super::session::Caps::of(config);
        let cap = config.number(&keys::SB_SIZE_CAP).map(to_usize);
        let lines = vtium_term::sb_size(
            config
                .number(&keys::SB_SIZE)
                .map_or(vtium_term::SB_SIZE_DEFAULT, to_usize),
            physical_memory(),
            cap,
        );
        let cap = vtium_term::sb_size_cap(physical_memory(), cap);
        let bytes = crate::head::session::scrollback_bytes(config, self.caps, self.heads().len());
        self.scrollback = (cap, lines);
        self.scrollback_bytes = bytes;
        let timing = [
            &keys::XKB_REPEAT_DELAY,
            &keys::XKB_REPEAT_RATE,
            &keys::POINTER_HIDE_TIMEOUT,
        ];
        let timed = changed.iter().any(|k| timing.iter().any(|t| t.name == *k));
        let layout = changed
            .iter()
            .any(|k| k.starts_with("xkb-") && timing.iter().all(|t| t.name != *k));
        if timed || layout {
            self.reinput(layout);
        }
        self.soft_cursor_told =
            crate::pointer::tell_soft_cursor(&self.config, self.soft_cursor_told);
        let scrollback = crate::head::scrollback(&self.config, self.scrollback, bytes);
        for head in &mut self.heads {
            head.term_settings.scrollback = scrollback;
            head.resettle(Recolor::Now);
        }
    }

    /// Gives the seat's input the keyboard and pointer keys again: the
    /// repeat and the pointer's hide time, and with `layout` the keymap the
    /// `xkb-*` keys name, compiled again over the system's layout as at a
    /// start and given to every keyboard. A keymap that does not compile
    /// leaves the running one.
    fn reinput(&mut self, layout: bool) {
        let Some(input) = self.input.as_mut() else {
            return;
        };
        let start = crate::start::Start::new(&self.config, self.locale.clone());
        let settings = start.input_settings();
        input.set_repeat(settings.repeat_delay, settings.repeat_rate);
        input.set_pointer_hide(settings.pointer_hide);
        if !layout {
            return;
        }
        let system = vtium_platform::input::system_layout();
        match vtium_platform::input::Keymap::new(&start.keymap_settings().follow(&system)) {
            Some(keymap) => input.set_keymap(keymap),
            None => log::warn!("{}", words::KEYMAP_KEPT),
        }
    }

    /// Brings head `h` up to the configuration a reload applied: its
    /// sections' keys with the reloaded looks, its live keys, its palette
    /// at once, its vtlook, and its font and size, where no program
    /// switched its font. A screen that shows vtium's own notice alone is
    /// left as it is. `changed` names the keys the reload changed, which
    /// only a build that draws vtlooks on the GPU reads, for a new
    /// frame-rate floor.
    #[cfg_attr(
        not(all(feature = "filters", feature = "gpu")),
        expect(unused_variables, reason = "only the frame-rate floor reads the keys")
    )]
    pub(super) fn reload_head(&mut self, h: usize, changed: &[&'static str]) {
        // a screen that shows vtium's own notice alone keeps what it draws,
        // and a head kept for its sessions keeps the configuration it ran
        if self
            .heads
            .get(h)
            .is_none_or(|head| head.notice_only || head.kept_for_sessions)
        {
            return;
        }
        let settings = self.heads.get(h).and_then(|head| {
            let section = self.rules.heads.iter().find(|s| s.name == head.name())?;
            let mut settings: Vec<vtium_settings::Setting> = self
                .rules
                .settings(section)
                .into_iter()
                .map(|(_, s)| s.clone())
                .collect();
            crate::head::look::with_look_vtlook(&mut settings, self.rules.look(section));
            Some(settings)
        });
        if let (Some(settings), Some(head)) = (settings, self.heads.get_mut(h)) {
            head.settings = settings;
        }
        let config = self.head_config(h);
        let top = self.config.palette();
        let Some(head) = self.heads.get_mut(h) else {
            return;
        };
        head.take_live(&config);
        head.repalette(&config, top, true);
        // the frame clock takes the new rate at the turn's end
        #[cfg(all(feature = "gpu", feature = "filters"))]
        {
            head.look_clock = config.look_clock();
        }
        #[cfg(feature = "filters")]
        {
            let chosen = crate::head::look::choose(head.name(), &config);
            // A new floor, or a display that missed its floor, measures
            // each display again: a display stays on the built-in vtlook
            // only until vtium reads its configuration again.
            #[cfg(feature = "gpu")]
            let refloor = changed.contains(&crate::config::keys::LOOK_MIN_FPS.name)
                || head
                    .views
                    .values()
                    .any(crate::head::view::View::floor_missed);
            #[cfg(not(feature = "gpu"))]
            let refloor = false;
            if chosen != head.vtlook {
                head.vtlook = chosen;
                #[cfg(feature = "gpu")]
                {
                    head.look_changed = true;
                }
                self.give_colors_again(h);
            } else if refloor {
                self.give_colors_again(h);
            }
        }
        let rebatched = self
            .heads
            .get(h)
            .is_some_and(|head| head.batch != self.batch_changes);
        self.reload_font(h, rebatched);
        if let Some(head) = self.heads.get_mut(h) {
            head.batch = self.batch_changes;
            head.draw_now = true;
        }
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use std::ffi::OsString;
    use std::path::Path;
    use std::time::Instant;

    use super::super::tests::{no_fonts, seat_with, shown};

    // A raised `sb-size` reaches each running console at once, through the
    // settings record it takes, and a lowered one leaves the console's
    // scrollback as it is until its next session.
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn a_raised_scrollback_reaches_each_console_at_once() {
        let (_lp, mut app) = seat_with(&["--font-size=16", "--sb-size=500"], None, no_fonts());
        shown(&mut app);
        let lines = |app: &super::App| app.term().unwrap().terminal.screen().scrollback_max();
        assert_eq!(lines(&app), 500);
        let reload = |app: &mut super::App, size: &str| {
            let args = [OsString::from(format!("--sb-size={size}"))];
            app.config = crate::config::load(&args, &mut |_: &Path| Ok(None)).config;
            app.take_live(&["sb-size"], Instant::now());
        };
        reload(&mut app, "900");
        assert_eq!(lines(&app), 900, "raised at once");
        reload(&mut app, "300");
        assert_eq!(lines(&app), 900, "a lowered size waits");
    }
}
