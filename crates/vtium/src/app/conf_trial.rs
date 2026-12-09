//! The trial of a candidate configuration: vtium runs a vtium.conf and a
//! batch that are not installed yet, keeps the configuration it ran in
//! memory, and either goes back to it or keeps the candidate.
//!
//! A candidate goes through the reload's own path (`reload.rs`): the
//! same checks, so that under an open policy any valid trusted file
//! applies and under a closed policy only a valid closed one, and the
//! same changes, so every session, screen and scrollback stays. Before
//! the candidate applies, vtium saves what runs: the bytes and the
//! configuration of vtium.conf, the policy, the batch's place, and the
//! reader that reads vtium.conf again at a session's end. Going back
//! applies the saved configuration through the same path, and reads the
//! installed batch again, so the color schemes, the head rules and each
//! key that changed return as a reload returns them. Keeping the
//! candidate ends the trial once the configuration directory holds the
//! candidate.
//!
//! While a trial runs, a session that ends reads the candidate's font
//! keys and batch, the ones that run, and a reload changes nothing, so
//! the configuration to go back to stays the one that ran before.
//!
//! A candidate that closes an open policy cannot go back while vtium
//! runs, since a closed policy stays closed for the rest of the run; that
//! trial goes back by a restart. vtium then leaves as it leaves at a stop,
//! with each session its keeper holds left running for the next vtium,
//! and exits with the status 100, which asks its supervisor to start it
//! again. The next vtium reads the installed vtium.conf afresh, which the
//! trial never changed. Where vtium found no supervisor at its start,
//! nothing would start it again, so it refuses such a trial before
//! anything applies. Under the privilege split, the root process is the
//! one its supervisor starts and watches, so the root process makes that
//! check before it orders the trial, logs the restart and exits with the
//! status 100; the drawing process tries what its root process orders,
//! and leaves when its root process stops it.
//!
//! The control socket serves the trial. `trial` and `preview`, which only
//! root may send, read the candidate root staged in the VT's `trial/`
//! (`trial_grant.rs`), and vtium holds their connection while the trial
//! runs. A `trial/` with no batch file tries the candidate's vtium.conf
//! with the installed batch, since a draft that changes no resource
//! stages none; a batch file that is there must pass the same check as
//! vtium.conf. A candidate that is not there, or fails that check, gets
//! `error no-candidate`; one that would not apply as a reload, `error
//! candidate-invalid`.
//!
//! Once the candidate applies, every head shows the countdown's notice
//! above everything else on its displays, and the trial wakes every
//! display and holds off the blank until it ends, so no key is spent
//! waking a display. The count starts at the turn whose frames first draw
//! the notice, which needs vtium's VT shown: a trial asked for while
//! another VT is shown waits for the switch back. The notice counts down
//! the 10 s vtium-config counts, then the rest of vtium's own 30 s limit,
//! and goes once `k` is pressed or the trial ends.
//!
//! A trial answers its first `ok` once its notice is drawn, with each
//! changed key that waits, as a reload's `ok` gives them. While its count
//! runs, every key pressed on every keyboard vtium has open is the
//! person's answer, and none reaches a session (`input.rs`): `k`, read as
//! a keysym in the layout that runs, which is the candidate's, so
//! Shift+k counts too, answers `kept`, and any other key goes back and
//! answers `error reverted`. A modifier pressed alone, or a key's repeat,
//! answers nothing, and the VT's keys and the rescue key act as they
//! always do and answer nothing. After `kept`, the keys reach the
//! sessions again, and `installed` on the same connection ends the trial
//! with the candidate kept. `revert` on that connection goes back and
//! answers `ok`. A connection that closes before `installed` goes back,
//! and so does a trial that has not ended 30 s after its notice was
//! drawn, which then answers `error reverted`.
//!
//! A preview answers once, at its end. It shows the same notice and takes
//! the same keys, and vtium counts its 10 s itself from the drawn notice
//! and always goes back: `k` answers `ok`, and any other key, the end of
//! the count or a `revert` answers `error reverted`. A preview whose
//! connection closes goes back at once.
//!
//! `revert` on any other connection, from anyone who may reload, goes
//! back and answers `ok`; the trial's own connection then gets `error
//! reverted`. With no trial running, `revert` answers `error no-trial`.
//!
//! References:
//! - ADR-1401 D12, "A candidate is tried before it is kept": the candidate applies live through the reload, as a reload applies it, and the configuration that ran stays in memory.
//! - ADR-1401 D12, "A closed candidate tried under an open policy goes back by a restart": the restart, its exit status 100, and `no-supervisor` before anything applies.
//! - ADR-1401 D13: how vtium leaves with the sessions kept.
//! - ADR-1406 D2, D7: during a trial a reload answers `trial-running` and changes nothing.
//! - ADR-1401 D12, the control socket's table: `trial`, `preview` and `revert`, their answers, and the trial's connection.
//! - ADR-1401 D12, "The countdown starts when the person can see it": the notice on every lit display, the first `ok` once it is drawn, vtium going back by itself 30 s after it, and the displays woken with the blank held off.
//! - ADR-1401 D12, "Only a key at the machine confirms": every keyboard, `k` as a keysym in the candidate's layout, a modifier alone, and the VT's and the rescue keys.
//! - ADR-1401 D12, "A preview is a trial that always goes back": vtium counts 10 s itself, and `k` answers `ok`.
//! - ADR-1401 D12, "After `k`, the candidate runs until `/etc/vtium` holds it": `installed`, and the close before it.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use vtium_settings::Outcome;
use vtium_settings::control::Answer;

use super::reload::{Refused, Waits};
use super::{App, Exit, Reread, words};
use crate::config::{Config, File, Loaded, keys};
use crate::control::{Asked, Heard, Held, Request};
use crate::survive::supervisor::Supervisor;

/// How long a trial runs at most once its notice is drawn, before vtium
/// goes back by itself: the font trial's recovery limit.
pub const TRIAL_LIMIT: Duration = Duration::from_secs(30);

/// How long vtium-config counts down a trial from its first `ok`, the
/// length of the font trial, which the notice counts first.
pub const TRIAL_COUNT: Duration = Duration::from_secs(10);

/// How long vtium shows a preview before it goes back.
pub const PREVIEW_COUNT: Duration = Duration::from_secs(10);

/// Reads vtium.conf in a given directory, on the command line vtium
/// started with and through the reader that the start's reader uses, so a
/// candidate is read as the installed file is.
pub type ReadAt = Box<dyn FnMut(&Path) -> Loaded>;

/// What ran before a trial, which going back applies again.
pub(super) struct Ran {
    /// The running configuration.
    config: Config,
    /// The bytes of the vtium.conf that ran; empty where none did.
    bytes: Vec<u8>,
    /// What the head file resolved to.
    outcome: Outcome,
    /// Where the batch was read from.
    batch: PathBuf,
    /// The reader of the installed vtium.conf, which the trial replaces
    /// with one that gives the candidate.
    reread: Option<Reread>,
    /// The request on the control socket that runs the trial, where one
    /// does.
    serving: Option<Serving>,
}

/// Which request runs a trial.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `trial`, which `k` keeps until `installed`.
    Trial,
    /// `preview`, which always goes back.
    Preview,
}

impl Kind {
    /// How long the notice counts down first: vtium-config's count for a
    /// trial, vtium's own for a preview.
    fn count(self) -> Duration {
        match self {
            Kind::Trial => TRIAL_COUNT,
            Kind::Preview => PREVIEW_COUNT,
        }
    }

    /// How long the trial runs at most once its notice is drawn.
    fn limit(self) -> Duration {
        match self {
            Kind::Trial => TRIAL_LIMIT,
            Kind::Preview => PREVIEW_COUNT,
        }
    }
}

/// A trial that a request on the control socket runs: its connection,
/// held while the trial runs, and its count once its notice is drawn.
pub(super) struct Serving {
    kind: Kind,
    held: Held<App>,
    /// The trial's first answer, which waits until its notice is drawn.
    first: Option<String>,
    /// When the displays first drew the notice, from which the count runs.
    shown: Option<Instant>,
    /// `k` kept the trial, and vtium answered `kept`.
    kept: bool,
}

impl Serving {
    /// When vtium goes back by itself, once the notice is drawn.
    fn until(&self) -> Option<Instant> {
        self.shown.map(|at| super::after(at, self.kind.limit()))
    }

    /// When the count that the notice shows at `now` ends: vtium-config's
    /// 10 s for a trial, then vtium's own limit.
    fn count_end(&self, now: Instant) -> Option<Instant> {
        let shown = self.shown?;
        let count = super::after(shown, self.kind.count());
        Some(if now < count { count } else { self.until()? })
    }

    /// The whole seconds the notice shows at `now`, a part of a second
    /// counting as a whole one, so it reads 10 for the first second and
    /// 1 for the last. Until the notice is drawn, the whole count.
    fn left(&self, now: Instant) -> u64 {
        let Some(end) = self.count_end(now) else {
            return self.kind.count().as_secs();
        };
        let left = end.saturating_duration_since(now);
        left.as_secs()
            .saturating_add(u64::from(left.subsec_nanos() > 0))
    }

    /// When the seconds the notice shows next change, or the trial goes
    /// back by itself, whichever comes first.
    fn due(&self, now: Instant) -> Option<Instant> {
        let end = self.count_end(now)?;
        let ahead = Duration::from_secs(self.left(now).saturating_sub(1));
        let tick = end.checked_sub(ahead).unwrap_or(end);
        Some(self.until().map_or(tick, |until| until.min(tick)))
    }

    /// The countdown's notice at `now`, while the person may answer it.
    fn notice(&self, now: Instant) -> Option<String> {
        if self.kept {
            return None;
        }
        let left = self.left(now);
        Some(match self.kind {
            Kind::Trial => crate::notice::words::trial(left),
            Kind::Preview => crate::notice::words::preview(left),
        })
    }
}

/// Why a candidate was not tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotTried {
    /// A trial runs already.
    Running,
    /// The candidate would not apply as a reload, for this reason.
    Refused(Refused),
    /// The candidate closes the open policy that runs, so only a restart
    /// could go back from it, and vtium found no supervisor to start it
    /// again.
    NoSupervisor,
}

/// How a trial went back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    /// The configuration that ran before runs again.
    Went,
    /// The candidate closed the policy that was open, so only a restart
    /// goes back: vtium has asked to exit with the status 100. The
    /// candidate runs until vtium has left, and the trial stays, so no
    /// reload or other trial begins meanwhile.
    Restart,
}

/// Whether going from `ran` to `tried` closes an open policy, which no
/// reload opens again while vtium runs, so only a restart goes back. The
/// root process under the privilege split decides by it too.
pub fn closes(ran: Outcome, tried: Outcome) -> bool {
    ran.policy == vtium_settings::Policy::Open && tried.policy == vtium_settings::Policy::Closed
}

/// A copy of `loaded`, which the trial's reader gives at each session's
/// end.
fn copy(loaded: &Loaded) -> Loaded {
    Loaded {
        config: loaded.config.clone(),
        reports: loaded.reports.clone(),
        check: loaded.check,
        candidate: loaded.candidate.clone(),
        no_devices: loaded.no_devices,
        draft_frits: loaded.draft_frits.clone(),
        draft_palettes: loaded.draft_palettes.clone(),
        draft_active: loaded.draft_active.clone(),
        path: loaded.path.clone(),
        file: loaded.file.clone(),
    }
}

impl App {
    /// How vtium.conf is read in a given directory, such as the one a
    /// trial's candidate is staged in: `main` gives the reader it starts
    /// with, on the same command line.
    pub fn set_candidate_reader(&mut self, read: ReadAt) {
        self.read_at = Some(read);
    }

    /// vtium.conf in `dir`, read as the installed one is, or `None` where
    /// `main` gave no reader for a directory.
    pub fn read_candidate(&mut self, dir: &Path) -> Option<Loaded> {
        self.read_at.as_mut().map(|read| read(dir))
    }

    /// What starts vtium again after it exits, which `main` finds at the
    /// start. Until it is given, vtium knows of none.
    pub fn set_supervisor(&mut self, supervisor: Supervisor) {
        self.supervisor = supervisor;
    }

    /// Whether vtium's root process, under the privilege split, owns the
    /// restart that goes back from a candidate that closed the open
    /// policy. The supervisor starts and watches the root process, not
    /// this one, whose parent is the root process: the root process
    /// refuses such a trial where it found no supervisor, before it
    /// orders the trial, and once the trial goes back it logs the
    /// restart, stops this process and exits with the status 100.
    ///
    /// References:
    /// - ADR-1401 D12, "A closed candidate tried under an open policy goes back by a restart": `no-supervisor` before anything applies, and the exit status 100.
    /// - ADR-1406 D8: the root process owns the trial under the split.
    fn root_restarts(&self) -> bool {
        #[cfg(feature = "split")]
        let root = self.broker.is_some();
        #[cfg(not(feature = "split"))]
        let root = false;
        root
    }

    /// Whether a trial of a candidate runs.
    pub fn trial_runs(&self) -> bool {
        self.ran.is_some()
    }

    /// Tries `loaded`, a candidate vtium.conf, with the batch in the file
    /// `batch`, or the running batch where `batch` is `None`. The
    /// candidate applies as a reload applies a file, and what ran is
    /// saved for [`App::go_back`]. A candidate that closes the open
    /// policy that runs is tried only where a supervisor starts vtium
    /// again, since only a restart goes back from it. Returns each changed
    /// key that waits, or why vtium did not try the candidate, which
    /// changes nothing.
    pub fn try_candidate(
        &mut self,
        loaded: Loaded,
        batch: Option<PathBuf>,
    ) -> Result<Vec<(Waits, String)>, NotTried> {
        if self.trial_runs() {
            return Err(NotTried::Running);
        }
        let now = (self.clock)();
        let start = match self.admit(&loaded) {
            Ok(start) => start,
            Err(why) => {
                log::warn!("{}", words::not_tried(&loaded.path));
                return Err(NotTried::Refused(why));
            }
        };
        let outcome = self.outcome.reload(&start.read());
        if closes(self.outcome, outcome) && !self.root_restarts() && !self.supervisor.restarts() {
            log::warn!("{}", words::no_supervisor(&loaded.path));
            return Err(NotTried::NoSupervisor);
        }
        log::info!("{}", words::trying(&loaded.path));
        let given = copy(&loaded);
        let ran = Ran {
            config: self.config.clone(),
            bytes: self.running_file.clone(),
            outcome: self.outcome,
            batch: self.batch_places.0.file.clone(),
            reread: self.reread.replace(Box::new(move || copy(&given))),
            serving: None,
        };
        self.ran = Some(ran);
        if let Some(batch) = batch {
            self.batch_places.0.file = batch;
        }
        let bytes = super::reload::bytes_of(&loaded.file);
        Ok(self.put(loaded.config, bytes, start, outcome, now))
    }

    /// Goes back from the trial that runs to the configuration that ran
    /// before it: its vtium.conf, its policy, its head rules and its
    /// batch, with every session kept. Where the candidate closed the open
    /// policy, only a restart goes back, so vtium asks to exit with the
    /// status 100, and its supervisor starts it again. Returns how it went
    /// back, or `None` when no trial runs.
    pub fn go_back(&mut self) -> Option<Back> {
        let ran = self.ran.as_ref()?;
        if closes(ran.outcome, self.outcome) {
            if !self.root_restarts() {
                log::warn!("{}", words::back_by_restart(self.supervisor.name()));
            }
            self.request_exit(Exit::Restart);
            return Some(Back::Restart);
        }
        let ran = self.ran.take()?;
        let now = (self.clock)();
        let path = crate::config::path(&ran.config);
        let file = if ran.bytes.is_empty() {
            File::Missing
        } else {
            File::Read(ran.bytes.clone())
        };
        let start = crate::head::rules(&path, &file);
        self.reread = ran.reread;
        self.batch_places.0.file = ran.batch;
        self.put(ran.config, ran.bytes, start, ran.outcome, now);
        log::info!("{}", words::WENT_BACK);
        Some(Back::Went)
    }

    /// Ends the trial that runs with the candidate kept, once the
    /// configuration directory holds it: vtium.conf is read from there
    /// again at a session's end and at a reload, and the batch from its
    /// installed place. Returns whether a trial ran.
    pub fn keep(&mut self) -> bool {
        let Some(ran) = self.ran.take() else {
            return false;
        };
        self.reread = ran.reread;
        self.batch_places.0.file = ran.batch;
        // the candidate was read from its own directory
        self.config.take_keys(&ran.config, &[&keys::CONFIGDIR]);
        log::info!("{}", words::TRIAL_KEPT);
        true
    }
}

impl App {
    /// The trial that a request on the control socket runs, where one does.
    fn serving(&mut self) -> Option<&mut Serving> {
        self.ran.as_mut()?.serving.as_mut()
    }

    /// The trial that a request on the control socket runs, where one
    /// does, to read.
    fn served(&self) -> Option<&Serving> {
        self.ran.as_ref()?.serving.as_ref()
    }

    /// When the loop wakes for the trial that the control socket runs: the
    /// next change of the seconds its notice shows, or its going back by
    /// itself.
    pub(super) fn trial_due(&self, now: Instant) -> Option<Instant> {
        self.served()?.due(now)
    }

    /// Whether the countdown of the trial that the control socket runs is
    /// on screen and waits for the person's key.
    pub(crate) fn trial_counts(&self) -> bool {
        self.served().is_some_and(|s| s.shown.is_some() && !s.kept)
    }

    /// The trial's notice, the displays and the blank at `now`, before the
    /// turn draws: each head shows the countdown's notice while the
    /// person may answer it, and none once the trial is kept or ended.
    /// While a trial runs, every display wakes, a parked notice's display
    /// included, and the blank's countdown starts again at each turn, so
    /// the displays stay lit until the trial ends.
    pub(super) fn trial_turn(&mut self, now: Instant) {
        let text = self.served().and_then(|s| s.notice(now));
        for head in &mut self.heads {
            head.set_trial_notice(text.as_deref());
        }
        if self.served().is_some() {
            self.wake(now);
            self.wake_notices();
        }
    }

    /// Starts the count of the trial that the control socket runs at
    /// `now`, once the turn's frames draw its notice: vtium's VT is shown,
    /// the terminals are awake, and a head with a display shows the
    /// notice. A trial then answers its first `ok`.
    pub(super) fn trial_drawn(&mut self, now: Instant) {
        let drawn = self.awake
            && self.vt.is_active()
            && self.heads.iter().any(crate::head::Head::shows_trial_notice);
        let Some(serving) = self.serving().filter(|s| s.shown.is_none()) else {
            return;
        };
        if !drawn {
            return;
        }
        serving.shown = Some(now);
        if let Some(first) = serving.first.take() {
            serving.held.say(&first);
        }
        log::info!("{}", words::TRIAL_SHOWN);
    }

    /// Serves the control socket's trial at the end of a turn: what came
    /// on the trial's own connection, the requests `asked` other than
    /// `reload`, and the trial's time running out by `now`.
    pub(super) fn serve_trial(&mut self, asked: Vec<(Request, Asked)>, now: Instant) {
        self.trial_heard();
        for (request, asked) in asked {
            match request {
                Request::Trial => self.begin_trial(Kind::Trial, asked, now),
                Request::Preview => self.begin_trial(Kind::Preview, asked, now),
                Request::Revert if self.trial_runs() => {
                    log::info!("{}", words::REVERT_ASKED);
                    self.go_back_and_say(Some(&Answer::Reverted.to_string()));
                    asked.answer(&Answer::Ok(Vec::new()).to_string());
                }
                Request::Revert => asked.answer(&Answer::NoTrial.to_string()),
                // the listener answers `installed` itself, and `reload_turn`
                // takes each `reload`, `head active` and `identify`
                Request::Reload
                | Request::Installed
                | Request::HeadActive(_)
                | Request::Identify => {
                    asked.answer(&Answer::UnknownRequest.to_string());
                }
            }
        }
        let until = self.served().and_then(Serving::until);
        if until.is_some_and(|until| until <= now) {
            log::warn!("{}", words::TRIAL_TIMED_OUT);
            self.go_back_and_say(Some(&Answer::Reverted.to_string()));
        }
    }

    /// Takes what came on the trial's connection: `revert` goes back and
    /// answers `ok`, or `error reverted` for a preview, whose one line is
    /// its answer; `installed` after `kept` keeps the candidate, and a
    /// close before `installed` goes back. Any other line gets `error
    /// unknown-request`, and the trial goes on.
    fn trial_heard(&mut self) {
        let heard = match self.serving() {
            Some(serving) => serving.held.heard(),
            None => return,
        };
        for line in heard {
            let Some((kind, kept)) = self.serving().map(|s| (s.kind, s.kept)) else {
                return;
            };
            match line {
                Heard::Closed => {
                    log::warn!("{}", words::TRIAL_CLOSED);
                    self.go_back_and_say(None);
                }
                Heard::Line(Some(Request::Revert)) => {
                    log::info!("{}", words::REVERT_ASKED);
                    let answer = match kind {
                        Kind::Trial => Answer::Ok(Vec::new()),
                        Kind::Preview => Answer::Reverted,
                    };
                    self.go_back_and_say(Some(&answer.to_string()));
                }
                // the connection closes once the trial has ended
                Heard::Line(Some(Request::Installed)) if kept => {
                    self.keep();
                }
                Heard::Line(_) => {
                    if let Some(serving) = self.serving() {
                        serving.held.say(&Answer::UnknownRequest.to_string());
                    }
                }
            }
        }
    }

    /// Begins a trial of `kind` for the request on `asked`: reads the
    /// candidate staged in the run directory's `trial/`, tries it, and
    /// holds the connection, or answers why nothing was tried.
    fn begin_trial(&mut self, kind: Kind, asked: Asked, now: Instant) {
        if self.trial_runs() {
            asked.answer(&Answer::TrialRunning.to_string());
            return;
        }
        let Some(candidate) = self.grants.candidate() else {
            log::warn!("{}", words::NO_CANDIDATE);
            asked.answer(&Answer::NoCandidate.to_string());
            return;
        };
        let Some(loaded) = self.read_candidate(&candidate.dir) else {
            log::warn!("{}", words::NO_CANDIDATE);
            asked.answer(&Answer::NoCandidate.to_string());
            return;
        };
        let answer = match self.try_candidate(loaded, candidate.batch) {
            Ok(waits) => {
                let first = match kind {
                    Kind::Trial => Some(crate::control::answer(&Ok(waits))),
                    Kind::Preview => None,
                };
                let held = Held::watch(asked, &self.handle);
                if let Some(ran) = self.ran.as_mut() {
                    ran.serving = Some(Serving {
                        kind,
                        held,
                        first,
                        shown: None,
                        kept: false,
                    });
                }
                // the displays wake at once, as a key would wake them
                self.activity(now);
                return;
            }
            Err(NotTried::Running) => Answer::TrialRunning,
            Err(NotTried::NoSupervisor) => Answer::NoSupervisor,
            Err(NotTried::Refused(Refused::Missing | Refused::Untrusted)) => Answer::NoCandidate,
            Err(NotTried::Refused(Refused::Invalid | Refused::ClosedPolicy)) => {
                Answer::CandidateInvalid
            }
        };
        asked.answer(&answer.to_string());
    }

    /// Ends the trial that runs by going back, then sends `line` on its
    /// connection, where one is held, and closes it.
    fn go_back_and_say(&mut self, line: Option<&str>) {
        let serving = self.ran.as_mut().and_then(|r| r.serving.take());
        self.go_back();
        if let (Some(serving), Some(line)) = (serving, line) {
            serving.held.say(line);
        }
    }

    /// The answer of a person at the machine to the trial or the preview
    /// that the control socket runs, a key from a keyboard (`input.rs`):
    /// `k` when `keep`, any other key otherwise. In a trial `k` answers
    /// `kept`, and the candidate runs until `installed`; in a preview it
    /// goes back and answers `ok`. Any other key goes back and answers
    /// `error reverted`. Returns whether a trial took the key, which is
    /// not so once `k` has kept it.
    pub(crate) fn trial_answered(&mut self, keep: bool) -> bool {
        let Some(serving) = self.serving() else {
            return false;
        };
        if serving.kept {
            return false;
        }
        match (serving.kind, keep) {
            (Kind::Trial, true) => {
                serving.kept = true;
                serving.held.say(&Answer::Kept.to_string());
                log::info!("{}", words::TRIAL_K);
            }
            (Kind::Preview, true) => {
                self.go_back_and_say(Some(&Answer::Ok(Vec::new()).to_string()))
            }
            (_, false) => self.go_back_and_say(Some(&Answer::Reverted.to_string())),
        }
        true
    }
}
