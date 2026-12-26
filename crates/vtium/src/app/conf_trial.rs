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
//! Two kinds of request start the one trial, with the same banner,
//! countdown and keys. A program in a console's terminal asks for the
//! trial of a look with OSC 50 (`look_trial.rs`), as the user who runs it,
//! and the look is tried on that console's head alone. The control socket
//! asks for the trial of a whole configuration.
//!
//! The control socket serves the trial. `trial` and `preview`, which only
//! root may send, read the candidate root staged in the VT's `trial/`
//! (`candidate.rs`), and vtium holds their connection while the trial
//! runs. A `trial` whose candidate, with the looks that sessions keep laid
//! over it, changes nothing that runs, as after a person confirmed the
//! same look with Use, gets `runs`: vtium tries nothing and shows no
//! banner, and vtium-config installs the candidate with no trial. A `trial/` with no batch file tries the candidate's vtium.conf
//! with the installed batch, since a draft that changes no resource
//! stages none; a batch file that is there must pass the same check as
//! vtium.conf. A candidate that is not there, or fails that check, gets
//! `error no-candidate`; one that would not apply as a reload, `error
//! candidate-invalid`.
//!
//! Once the candidate applies, every head shows the countdown's notice
//! above everything else on its displays, or for the trial of a look only
//! the head that asked, and the trial wakes every display and holds off
//! the blank until it ends, so no key is spent waking a display. The count
//! starts at the turn whose frames first draw the notice, which needs
//! vtium's VT shown: a trial asked for while another VT is shown waits for
//! the switch back. vtium counts the countdown itself: the notice counts
//! down 10 s, and goes once `k` is pressed or the trial ends. A count that
//! ends with no key pressed goes back, and the trial timed out.
//!
//! A trial answers its first `ok` once its notice is drawn, with each
//! changed key that waits, as a reload's `ok` gives them. While its count
//! runs, every key pressed on every keyboard vtium has open is the
//! person's answer, or for the trial of a look every key typed into the
//! head that asked, and none reaches a session (`input.rs`): `k`, read as
//! a keysym in the layout that runs, which is the candidate's, so Shift+k
//! counts too, answers `kept`, and any other key goes back and answers
//! `error reverted`. A modifier pressed alone, or a key's repeat, answers
//! nothing, and the VT's keys and the rescue key act as they always do
//! and answer nothing. A count that ends answers `error timed-out`. After
//! `kept`, the keys reach the sessions again, and `installed` on the same
//! connection ends the trial with the candidate kept. A connection that
//! closes before `installed` goes back, as when vtium-config cannot write
//! the kept candidate or stops, and so does a kept trial whose `installed`
//! has not come 30 s after its notice was drawn, which then answers
//! `error reverted`. The trial of a look ends at `k`, and the look stays for
//! the session that asked (`look_trial.rs`).
//!
//! A preview answers once, at its end. It names the session that asked for
//! it, by its display group and its console, and vtium refuses one that
//! names no session it runs with `error no-session`, and one whose
//! candidate closes the open policy with `error closes-policy`. It shows
//! the same notice and takes the same keys, and vtium counts its 10 s
//! itself from the drawn notice. `k` answers `ok`, and the candidate goes
//! on running for that session until it ends (`kept_conf.rs`); any other
//! key or the end of the count goes back and answers `error reverted`. A
//! preview whose connection closes before `k` goes back at once.
//!
//! References:
//! - ADR-1401 D12, "A candidate is tried before it is kept": the candidate applies live through the reload, as a reload applies it, and the configuration that ran stays in memory.
//! - ADR-1401 D12, "A closed candidate tried under an open policy goes back by a restart": the restart, its exit status 100, and `no-supervisor` before anything applies.
//! - ADR-1401 D13: how vtium leaves with the sessions kept.
//! - ADR-1406 D2, D7: during a trial a reload answers `trial-running` and changes nothing.
//! - ADR-1401 D12, the control socket's table: `trial` and `preview`, their answers, and the trial's connection.
//! - ADR-1401 D12, "The countdown starts when the person can see it": the notice on every lit display, the first `ok` once it is drawn, vtium going back by itself after it, and the displays woken with the blank held off.
//! - ADR-1401 D12, "Only a key at the machine confirms": every keyboard, `k` as a keysym in the candidate's layout, a modifier alone, and the VT's and the rescue keys.
//! - ADR-1401 D12, "A preview is a trial that always goes back", and its dated note of 2026-12-16: vtium counts 10 s itself, `k` answers `ok`, and keeps the change as the spec's rules 4 and 5 say.
//! - The UI spec's rules on every screen, rule 4: a confirmed route lasts as long as a confirmed look.
//! - ADR-1401 D12, "After `k`, the candidate runs until `/etc/vtium` holds it": `installed`, and the close before it.
//! - The UI spec's rules on every screen, rule 5 (<https://github.com/vtium/vtium-config/blob/main/docs/design-notes/vtium-config/ui-spec/every-screen.md>): one trial whichever program asks, vtium counts every countdown, the control socket answers kept, reverted or timed out, and Save installs with no trial when the session already runs every change.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use vtium_settings::Outcome;
use vtium_settings::control::{Answer, Session};
use vtium_term::TrialOutcome;

use super::reload::{Refused, Waits};
use super::{App, Exit, Reread, words};
use crate::config::{Config, File, Loaded, keys};
use crate::control::{Asked, Heard, Held, Request};
use crate::survive::supervisor::Supervisor;

/// How long a kept trial runs at most once its notice is drawn, before
/// vtium goes back by itself: the recovery limit for an install whose
/// `installed` never comes.
pub const TRIAL_LIMIT: Duration = Duration::from_secs(30);

/// How long the countdown of every trial and preview runs once its notice
/// is drawn. vtium counts it, and goes back when it ends with no key
/// pressed.
pub const COUNT: Duration = Duration::from_secs(10);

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
    /// Keeps the root process from ordering a reload while a console
    /// tries a look. Both keeping the look and going back release it.
    #[cfg(feature = "split")]
    pub(super) look: Option<super::broker::LookTrial>,
    /// Who asked for the trial and hears how it ends, once the trial has
    /// begun to serve it.
    pub(super) serving: Option<Serving>,
    /// The looks that sessions keep as the candidate lays them, which a
    /// kept trial takes and a trial that goes back drops; `None` where the
    /// candidate lays the kept looks as the file that ran lays them.
    pub(super) kept: Option<super::look_trial::Kept>,
    /// The heads whose session that kept a look ended while the trial
    /// ran, whose looks go once the trial ends.
    pub(super) ended: Vec<String>,
    /// The candidate as it was read, before the configuration that a
    /// session kept from a preview was laid over it, and as it was laid:
    /// the installed file once a trial of the control socket keeps it.
    /// `None` where no session kept a preview's configuration when the
    /// trial began.
    installed: Option<super::kept_conf::Laid>,
    /// The configuration that a session kept from a preview no longer fits
    /// the candidate, so the trial runs the candidate on its own, and the
    /// kept configuration goes once the trial is kept.
    yields: bool,
    /// The installed file that runs again once the trial ends, where the
    /// session that kept a preview's configuration ended while the trial
    /// ran.
    pub(super) dropped: Option<super::kept_conf::Dropped>,
}

/// Which request runs a trial.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `trial`, which `k` keeps until `installed`.
    Trial,
    /// `preview`, which `k` keeps for the session that asked until that
    /// session ends (`kept_conf.rs`).
    Preview,
}

/// Who asked for the trial that runs, and hears how it ends.
pub(super) enum Asker {
    /// A request on the control socket, whose connection vtium holds while
    /// the trial runs.
    Socket(Held<App>),
    /// A program in the terminal of a console, which asked for the trial
    /// of a look with OSC 50: the look, laid under a section of its own
    /// for the console's head. That console's `trial:?` reads how the
    /// trial goes.
    Console(super::look_trial::Laid),
}

/// The trial that runs for a request: who asked, and its count once its
/// notice is drawn.
pub(super) struct Serving {
    kind: Kind,
    pub(super) asker: Asker,
    /// The trial's first answer, which waits until its notice is drawn.
    first: Option<String>,
    /// When the displays first drew the notice, from which the count runs.
    shown: Option<Instant>,
    /// `k` kept the trial, and vtium answered `kept`.
    kept: bool,
    /// For a preview, the session that asked, which keeps the candidate,
    /// and the candidate as root staged it, before the looks that sessions
    /// keep were laid over it.
    pub(super) preview: Option<(Session, Vec<u8>)>,
}

impl Serving {
    /// A trial of `kind` for `asker`, whose notice is still to be drawn,
    /// with the first answer `first` to give once it is.
    pub(super) fn new(kind: Kind, asker: Asker, first: Option<String>) -> Serving {
        Serving {
            kind,
            asker,
            first,
            shown: None,
            kept: false,
            preview: None,
        }
    }

    /// When vtium goes back by itself, once the notice is drawn: at the
    /// end of the count, or for a kept trial at the recovery limit.
    fn until(&self) -> Option<Instant> {
        let limit = if self.kept { TRIAL_LIMIT } else { COUNT };
        self.shown.map(|at| super::after(at, limit))
    }

    /// When the count that the notice shows ends.
    fn count_end(&self) -> Option<Instant> {
        self.shown.map(|at| super::after(at, COUNT))
    }

    /// The whole seconds the notice shows at `now`, a part of a second
    /// counting as a whole one, so it reads 10 for the first second and
    /// 1 for the last. Until the notice is drawn, the whole count.
    fn left(&self, now: Instant) -> u64 {
        let Some(end) = self.count_end() else {
            return COUNT.as_secs();
        };
        let left = end.saturating_duration_since(now);
        left.as_secs()
            .saturating_add(u64::from(left.subsec_nanos() > 0))
    }

    /// When the seconds the notice shows next change, or the trial goes
    /// back by itself, whichever comes first.
    fn due(&self, now: Instant) -> Option<Instant> {
        let until = self.until()?;
        if self.kept {
            return Some(until);
        }
        let end = self.count_end()?;
        let ahead = Duration::from_secs(self.left(now).saturating_sub(1));
        let tick = end.checked_sub(ahead).unwrap_or(end);
        Some(until.min(tick))
    }

    /// The head the trial's notice shows on, by its name: the head that
    /// asked for the trial of a look, and `None` for every head.
    fn head(&self) -> Option<&str> {
        match &self.asker {
            Asker::Socket(_) => None,
            Asker::Console(laid) => Some(&laid.head),
        }
    }

    /// Says `line` on the trial's connection, where a request on the
    /// control socket asked for it.
    pub(super) fn say(&self, line: &str) {
        if let Asker::Socket(held) = &self.asker {
            held.say(line);
        }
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

impl Ran {
    /// The bytes of the vtium.conf that ran before the trial.
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The configuration that ran before the trial.
    pub(super) fn config(&self) -> &Config {
        &self.config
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
        self.try_laid(loaded, batch, None)
    }

    /// [`App::try_candidate`] of `loaded`, over which `kept` laid the
    /// looks that sessions keep, where it laid them; the trial takes them
    /// if it is kept.
    fn try_laid(
        &mut self,
        loaded: Loaded,
        batch: Option<PathBuf>,
        kept: Option<super::look_trial::Kept>,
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
        #[cfg(feature = "split")]
        let look = match (&self.laying, &self.broker) {
            (Some(_), Some(courier)) => Some(super::broker::LookTrial::reserve(courier)?),
            _ => None,
        };
        log::info!("{}", words::trying(&loaded.path));
        let given = copy(&loaded);
        let ran = Ran {
            config: self.config.clone(),
            bytes: self.running_file.clone(),
            outcome: self.outcome,
            batch: self.batch_places.0.file.clone(),
            reread: self.reread.replace(Box::new(move || copy(&given))),
            #[cfg(feature = "split")]
            look,
            serving: None,
            kept,
            ended: Vec::new(),
            installed: None,
            yields: false,
            dropped: None,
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
    /// status 100, and its supervisor starts it again; under the privilege
    /// split the root process does both and stops this process, which asks
    /// for no exit of its own, so the trial's last answer reaches the root
    /// process first. Returns how it went back, or `None` when no trial
    /// runs.
    pub fn go_back(&mut self) -> Option<Back> {
        let ran = self.ran.as_ref()?;
        if closes(ran.outcome, self.outcome) {
            // under the privilege split the root process owns the restart:
            // it stops this process once it has heard how the trial ended
            if !self.root_restarts() {
                log::warn!("{}", words::back_by_restart(self.supervisor.name()));
                self.request_exit(Exit::Restart);
            }
            return Some(Back::Restart);
        }
        let ran = self.ran.take()?;
        let now = (self.clock)();
        let path = crate::config::path(&ran.config);
        // the looks of the sessions that ended during the trial go now, and
        // so does the configuration a session kept from a preview, where
        // that session ended: the installed file runs again
        let mut config = ran.config;
        let bytes = if ran.ended.is_empty() && ran.dropped.is_none() {
            ran.bytes
        } else {
            if let Some(dropped) = &ran.dropped {
                dropped.restore(&mut config, None);
            }
            let base = ran
                .dropped
                .map(|d| d.bytes)
                .or_else(|| self.conf_base.clone())
                .unwrap_or(ran.bytes);
            self.laid_again(&base, &ran.ended)
        };
        let file = if bytes.is_empty() {
            File::Missing
        } else {
            File::Read(bytes.clone())
        };
        let start = self.head_file(&path, &file);
        self.reread = ran.reread;
        self.batch_places.0.file = ran.batch;
        self.put(config, bytes, start, ran.outcome, now);
        log::info!("{}", words::WENT_BACK);
        Some(Back::Went)
    }

    /// Ends the trial that runs with the candidate kept, once the
    /// configuration directory holds it: vtium.conf is read from there
    /// again at a session's end and at a reload, and the batch from its
    /// installed place. Where a session keeps a preview's configuration,
    /// the candidate as it was read is the installed file it lies over from
    /// now on, or, where it no longer fit the candidate, it goes. Returns
    /// whether a trial ran.
    pub fn keep(&mut self) -> bool {
        let Some(ran) = self.ran.take() else {
            return false;
        };
        // the file the kept looks lie over from now on, which is the
        // candidate as it was read where the session that kept a preview's
        // configuration ended during the trial
        let base = match (&ran.dropped, &ran.kept) {
            (Some(dropped), _) => Some(
                ran.installed
                    .as_ref()
                    .map_or_else(|| dropped.bytes.clone(), |i| i.installed.bytes.clone()),
            ),
            (None, Some(kept)) => Some(kept.raw().to_vec()),
            (None, None) => self.conf_base.clone(),
        };
        if let Some(dropped) = &ran.dropped {
            let from = ran.installed.as_ref().map(|i| &i.installed.config);
            dropped.restore(&mut self.config, from);
        }
        if ran.yields {
            self.yield_kept_conf_to_trial();
        }
        if let (Some(conf), Some(laid)) = (self.kept_conf.as_mut(), ran.installed) {
            conf.applied(laid);
        }
        if let Some(kept) = ran.kept {
            self.take_kept(kept);
        }
        self.reread = ran.reread;
        self.batch_places.0.file = ran.batch;
        // the candidate was read from its own directory
        self.config.take_keys(&ran.config, &[&keys::CONFIGDIR]);
        log::info!("{}", words::TRIAL_KEPT);
        // the looks of the sessions that ended during the trial go now, and
        // the configuration of a preview whose session ended
        if !ran.ended.is_empty() || ran.dropped.is_some() {
            let base = base.unwrap_or_else(|| self.running_file.clone());
            let now = (self.clock)();
            self.lay_again(&base, &ran.ended, now);
        }
        true
    }
}

impl App {
    /// The trial that runs for a request, where one does.
    pub(super) fn serving(&mut self) -> Option<&mut Serving> {
        self.ran.as_mut()?.serving.as_mut()
    }

    /// The trial that runs for a request, where one does, to read.
    pub(super) fn served(&self) -> Option<&Serving> {
        self.ran.as_ref()?.serving.as_ref()
    }

    /// When the loop wakes for the trial that runs for a request: the next
    /// change of the seconds its notice shows, or its going back by itself.
    pub(super) fn trial_due(&self, now: Instant) -> Option<Instant> {
        self.served()?.due(now)
    }

    /// Whether the countdown of the trial that runs for a request is on
    /// screen and waits for the person's key.
    pub(crate) fn trial_counts(&self) -> bool {
        self.served().is_some_and(|s| s.shown.is_some() && !s.kept)
    }

    /// Whether a key from the keyboard at `node`, or from none, answers
    /// the trial whose countdown runs: every key for a trial of the
    /// control socket, and for the trial of a look a key typed into the
    /// head that asked.
    pub(crate) fn trial_takes_key(&self, node: Option<&std::path::Path>) -> bool {
        let Some(name) = self.served().and_then(Serving::head) else {
            return true;
        };
        self.routes
            .head(&self.vt_heads, node, self.focus)
            .and_then(|h| self.heads.get(h))
            .is_some_and(|head| head.name() == name)
    }

    /// The trial's notice, the displays and the blank at `now`, before the
    /// turn draws: each head the trial reaches shows the countdown's
    /// notice while the person may answer it, and none once the trial is
    /// kept or ended. While a trial runs, every display wakes, a parked
    /// notice's display included, and the blank's countdown starts again
    /// at each turn, so the displays stay lit until the trial ends.
    pub(super) fn trial_turn(&mut self, now: Instant) {
        let text = self.served().and_then(|s| s.notice(now));
        let only = self.served().and_then(Serving::head).map(str::to_owned);
        for head in &mut self.heads {
            let shows = only.as_deref().is_none_or(|name| head.name() == name);
            head.set_trial_notice(text.as_deref().filter(|_| shows));
        }
        if self.served().is_some() {
            self.wake(now);
            self.wake_notices();
        }
    }

    /// Starts the count of the trial that runs for a request at `now`, once
    /// the turn's frames draw its notice: vtium's VT is shown, the
    /// terminals are awake, and a head with a display shows the notice. A
    /// trial of the control socket then answers its first `ok`.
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
            serving.say(&first);
        }
        log::info!("{}", words::TRIAL_SHOWN);
    }

    /// Serves the trial at the end of a turn: what came on the trial's own
    /// connection, the requests `asked` other than `reload`, and the
    /// trial's time running out by `now`.
    pub(super) fn serve_trial(&mut self, asked: Vec<(Request, Asked)>, now: Instant) {
        self.trial_heard();
        for (request, asked) in asked {
            match request {
                Request::Trial => self.begin_trial(Kind::Trial, None, asked, now),
                Request::Preview(session) => {
                    self.begin_trial(Kind::Preview, Some(session), asked, now);
                }
                // the listener answers `installed` itself, and `reload_turn`
                // takes each `reload`, `next-session`, `head active` and
                // `identify`
                Request::Reload
                | Request::NextSession
                | Request::Installed
                | Request::HeadActive(_)
                | Request::Identify => {
                    asked.answer(&Answer::UnknownRequest.to_string());
                }
            }
        }
        let Some((kind, kept, until)) = self.served().map(|s| (s.kind, s.kept, s.until())) else {
            return;
        };
        if until.is_none_or(|until| until > now) {
            return;
        }
        log::warn!("{}", words::TRIAL_TIMED_OUT);
        // a kept trial whose `installed` never came went back as a key
        // would send it back, and a preview's end is its one answer
        let answer = match (kind, kept) {
            (Kind::Trial, false) => Answer::TimedOut,
            (Kind::Trial, true) | (Kind::Preview, _) => Answer::Reverted,
        };
        self.end_back(Some(&answer), TrialOutcome::TimedOut);
    }

    /// Takes what came on the trial's connection: `installed` after
    /// `kept` keeps the candidate, and a close before `installed` goes
    /// back. Any other line gets `error unknown-request`, and the trial
    /// goes on.
    fn trial_heard(&mut self) {
        let heard = match self.serving().map(|s| &mut s.asker) {
            Some(Asker::Socket(held)) => held.heard(),
            Some(Asker::Console(_)) | None => return,
        };
        for line in heard {
            let Some(kept) = self.serving().map(|s| s.kept) else {
                return;
            };
            match line {
                Heard::Closed => {
                    log::warn!("{}", words::TRIAL_CLOSED);
                    self.end_back(None, TrialOutcome::Reverted);
                }
                // the connection closes once the trial has ended
                Heard::Line(Some(Request::Installed)) if kept => {
                    self.keep();
                }
                Heard::Line(_) => {
                    if let Some(serving) = self.serving() {
                        serving.say(&Answer::UnknownRequest.to_string());
                    }
                }
            }
        }
    }

    /// Begins a trial of `kind` for the request on `asked`: reads the
    /// candidate staged in the run directory's `trial/`, lays over it the
    /// configuration a session kept from a preview and the looks that
    /// sessions kept, tries it, and holds the connection, or answers why
    /// nothing was tried. A candidate that the configuration a session
    /// kept no longer fits is tried on its own, and the kept configuration
    /// goes only once the trial is kept (`kept_conf.rs`). A `trial` whose
    /// candidate changes nothing that runs answers `runs`, and nothing
    /// changes. A preview, which
    /// `preview` names as `Some`, is tried for the session it names, which
    /// must run here, and its candidate takes the place of a configuration
    /// a session kept before, so nothing is laid over it but the looks. A
    /// preview whose candidate closes the open policy is refused.
    fn begin_trial(
        &mut self,
        kind: Kind,
        preview: Option<Option<Session>>,
        asked: Asked,
        now: Instant,
    ) {
        if self.trial_runs() {
            asked.answer(&Answer::TrialRunning.to_string());
            return;
        }
        let session = match preview {
            Some(Some(session)) if self.runs_session(&session) => Some(session),
            Some(_) => {
                log::warn!("{}", words::PREVIEW_NO_SESSION);
                asked.answer(&Answer::NoSession.to_string());
                return;
            }
            None => None,
        };
        let Some(candidate) = self.run_dir.candidate() else {
            log::warn!("{}", words::NO_CANDIDATE);
            asked.answer(&Answer::NoCandidate.to_string());
            return;
        };
        let Some(mut loaded) = self.read_candidate(&candidate.dir) else {
            log::warn!("{}", words::NO_CANDIDATE);
            asked.answer(&Answer::NoCandidate.to_string());
            return;
        };
        let raw = super::reload::bytes_of(&loaded.file);
        let fitted = match session {
            None => self
                .lay_kept_conf(&mut loaded)
                .map(|laid| self.fit_kept_trial(&mut loaded, laid)),
            Some(_) => None,
        };
        let (installed, yields) = fitted.map_or((None, false), |(laid, y)| (Some(laid), y));
        if session.is_some() && self.closes_policy(&loaded) {
            log::warn!("{}", words::PREVIEW_CLOSES_POLICY);
            asked.answer(&Answer::ClosesPolicy.to_string());
            return;
        }
        let kept = self.lay_kept_looks(&mut loaded);
        if kind == Kind::Trial && self.runs_already(&loaded, candidate.batch.as_deref()) {
            log::info!("{}", words::TRIAL_RUNS);
            asked.answer(&Answer::Runs.to_string());
            return;
        }
        let answer = match self.try_laid(loaded, candidate.batch, kept) {
            Ok(waits) => {
                let first = match kind {
                    Kind::Trial => Some(crate::control::answer(&Ok(waits))),
                    Kind::Preview => None,
                };
                let held = Held::watch(asked, &self.handle);
                if let Some(ran) = self.ran.as_mut() {
                    let mut serving = Serving::new(kind, Asker::Socket(held), first);
                    serving.preview = session.map(|s| (s, raw));
                    ran.serving = Some(serving);
                    ran.installed = installed;
                    ran.yields = yields;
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

    /// Whether `loaded`, a candidate vtium.conf with the looks that
    /// sessions keep laid over it, and the batch in the file `batch`, or
    /// the running batch where `batch` is `None`, would change nothing that
    /// runs, so the VT already runs every change the candidate makes. That
    /// holds when the candidate applies under the policy that runs and
    /// keeps it, declares the same heads, rules and labels, has each head
    /// draw what it draws now, sets every key that runs as the running
    /// file sets it, and comes with the batch vtium applied. A look that no
    /// head draws in either file runs nowhere, so a change to it counts for
    /// nothing. vtium decides from what it runs, the looks that sessions
    /// keep included, so a look a person confirmed with Use counts as
    /// running.
    ///
    /// The batch the trial would read, the staged file or, where none is
    /// staged, the installed one, is read as the trial reads it and
    /// compared with the console's gate, which holds the batch vtium read
    /// last: at its start, a login, a reload, or a trial and its end. A
    /// batch file that root wrote and vtium has not read, by hand or by an
    /// apply that failed after its batch file was written, thus counts as
    /// a change. A staged batch file vtium cannot read cleanly counts as
    /// one too.
    ///
    /// References:
    /// - The UI spec's rules on every screen, rule 5: Save installs with no trial when the running session already runs every change that Save installs.
    fn runs_already(&self, loaded: &Loaded, batch: Option<&Path>) -> bool {
        use vtium_settings::batch::{Batch, Finding, Places};
        use vtium_settings::keys::reload::{Place, changes};
        let File::Read(new) = &loaded.file else {
            return false;
        };
        let installed = &self.batch_places.0;
        let places = Places {
            file: batch.map_or_else(|| installed.file.clone(), Path::to_path_buf),
            ..installed.clone()
        };
        let read = Batch::system(&places, &self.font_sources.trust);
        let unread = read.findings.iter().any(|f| {
            matches!(
                f,
                Finding::Missing { path } | Finding::Refused { path, .. } if *path == places.file
            )
        });
        if (batch.is_some() && unread) || read.batch != crate::font::gate().batch {
            return false;
        }
        let start = self.head_file(&loaded.path, &loaded.file);
        if App::refusal(self.outcome.policy, start.read(), &loaded.reports).is_some()
            || self.outcome.reload(&start.read()) != self.outcome
            || super::reheads::reshaped(&self.file_rules, &start.rules)
            || self.drawings_move(&start)
        {
            return false;
        }
        let drawn = |name: &str| {
            start
                .rules
                .heads
                .iter()
                .chain(&self.file_rules.heads)
                .any(|head| head.look == name)
        };
        changes(&self.running_file, new)
            .iter()
            .all(|c| matches!(&c.place, Place::Look(name) if !drawn(name)))
    }

    /// Ends the trial that runs by going back. A trial of the control
    /// socket hears `answer` on its connection, where one is given, and
    /// the connection closes; the console that asked for the trial of a
    /// look reads `outcome` with `trial:?`.
    pub(super) fn end_back(&mut self, answer: Option<&Answer>, outcome: TrialOutcome) {
        let serving = self.ran.as_mut().and_then(|r| r.serving.take());
        self.go_back();
        // the head that tried a look draws from the helper it shares again
        self.own_helpers();
        match serving.map(|s| s.asker) {
            Some(Asker::Socket(held)) => {
                if let Some(answer) = answer {
                    held.say(&answer.to_string());
                }
            }
            Some(Asker::Console(laid)) => {
                self.tell_outcome(&laid.head, laid.console, outcome, &laid.look.name);
            }
            None => {}
        }
    }

    /// The answer of a person at the machine to the trial that runs for a
    /// request, a key from a keyboard (`input.rs`): `k` when `keep`, any
    /// other key otherwise. In a trial of the control socket `k` answers
    /// `kept`, and the candidate runs until `installed`; in a preview it
    /// answers `ok` and keeps the candidate for the session that asked
    /// (`kept_conf.rs`); in the trial of a look it keeps the look for the
    /// session that asked. Any other key goes back and
    /// answers `error reverted`. Returns whether a trial took the key,
    /// which is not so once `k` has kept it.
    pub(crate) fn trial_answered(&mut self, keep: bool) -> bool {
        let Some(serving) = self.serving() else {
            return false;
        };
        if serving.kept {
            return false;
        }
        let look = matches!(serving.asker, Asker::Console(_));
        match (serving.kind, keep) {
            (_, true) if look => self.keep_look(),
            (Kind::Trial, true) => {
                serving.kept = true;
                serving.say(&Answer::Kept.to_string());
                log::info!("{}", words::TRIAL_K);
            }
            (Kind::Preview, true) => self.keep_preview(),
            (_, false) => self.end_back(Some(&Answer::Reverted), TrialOutcome::Reverted),
        }
        true
    }
}
