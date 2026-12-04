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
//! trial goes back by a restart.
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
//! A trial answers its first `ok` once the candidate applies, with each
//! changed key that waits, as a reload's `ok` gives them. `k` from a
//! person at the machine answers `kept`, and any other key goes back and
//! answers `error reverted`. After `kept`, `installed` on the same
//! connection ends the trial with the candidate kept. `revert` on that
//! connection goes back and answers `ok`. A connection that closes before
//! `installed` goes back, and so does a trial that has not ended 30 s
//! after its first `ok`, which then answers `error reverted`.
//!
//! A preview answers once, at its end. vtium counts 10 s itself and
//! always goes back: `k` answers `ok`, and any other key, the end of the
//! count or a `revert` answers `error reverted`. A preview whose
//! connection closes goes back at once.
//!
//! `revert` on any other connection, from anyone who may reload, goes
//! back and answers `ok`; the trial's own connection then gets `error
//! reverted`. With no trial running, `revert` answers `error no-trial`.
//!
//! The 10 s and the 30 s count from the candidate's application until the
//! notice of the countdown is drawn, and the keys reach the trial through
//! `App::trial_answered` until the keyboards send them.
//!
//! References:
//! - ADR-1401 D12, "A candidate is tried before it is kept": the candidate applies live through the reload, as a reload applies it, and the configuration that ran stays in memory.
//! - ADR-1401 D12, "A closed candidate tried under an open policy goes back by a restart".
//! - ADR-1406 D2, D7: during a trial a reload answers `trial-running` and changes nothing.
//! - ADR-1401 D12, the control socket's table: `trial`, `preview` and `revert`, their answers, and the trial's connection.
//! - ADR-1401 D12, "The countdown starts when the person can see it": vtium goes back by itself 30 s after the notice.
//! - ADR-1401 D12, "A preview is a trial that always goes back": vtium counts 10 s itself, and `k` answers `ok`.
//! - ADR-1401 D12, "After `k`, the candidate runs until `/etc/vtium` holds it": `installed`, and the close before it.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use vtium_settings::Outcome;
use vtium_settings::control::Answer;

use super::reload::{Refused, Waits};
use super::{App, Reread, words};
use crate::config::{Config, File, Loaded, keys};
use crate::control::{Asked, Heard, Held, Request};

/// How long a trial runs at most once vtium has answered its first `ok`,
/// before vtium goes back by itself: the font trial's recovery limit.
pub const TRIAL_LIMIT: Duration = Duration::from_secs(30);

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

/// A trial that a request on the control socket runs: its connection,
/// held while the trial runs, and when vtium goes back by itself.
pub(super) struct Serving {
    kind: Kind,
    held: Held<App>,
    /// `k` kept the trial, and vtium answered `kept`.
    kept: bool,
    /// When vtium goes back by itself.
    until: Instant,
}

/// Why a candidate was not tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotTried {
    /// A trial runs already.
    Running,
    /// The candidate would not apply as a reload, for this reason.
    Refused(Refused),
}

/// How a trial went back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    /// The configuration that ran before runs again.
    Went,
    /// The candidate closed the policy that was open, so only a restart
    /// goes back. The candidate still runs, and so does the trial.
    Restart,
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

    /// Whether a trial of a candidate runs.
    pub fn trial_runs(&self) -> bool {
        self.ran.is_some()
    }

    /// Tries `loaded`, a candidate vtium.conf, with the batch in the file
    /// `batch`, or the running batch where `batch` is `None`. The
    /// candidate applies as a reload applies a file, and what ran is
    /// saved for [`App::go_back`]. Returns each changed key that waits,
    /// or why vtium did not try the candidate, which changes nothing.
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
        let outcome = self.outcome.reload(&start.read());
        let bytes = super::reload::bytes_of(&loaded.file);
        Ok(self.put(loaded.config, bytes, start, outcome, now))
    }

    /// Goes back from the trial that runs to the configuration that ran
    /// before it: its vtium.conf, its policy, its head rules and its
    /// batch, with every session kept. Returns how it went back, or
    /// `None` when no trial runs.
    pub fn go_back(&mut self) -> Option<Back> {
        let ran = self.ran.as_ref()?;
        if ran.outcome.policy == vtium_settings::Policy::Open
            && self.outcome.policy == vtium_settings::Policy::Closed
        {
            log::warn!("{}", words::BACK_NEEDS_RESTART);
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

    /// When the trial that the control socket runs goes back by itself.
    pub(super) fn trial_due(&self) -> Option<Instant> {
        self.ran.as_ref()?.serving.as_ref().map(|s| s.until)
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
                // takes each `reload`
                Request::Reload | Request::Installed => {
                    asked.answer(&Answer::UnknownRequest.to_string());
                }
            }
        }
        if self.trial_due().is_some_and(|until| until <= now) {
            log::warn!("{}", words::TRIAL_TIMED_OUT);
            self.go_back_and_say(Some(&Answer::Reverted.to_string()));
        }
    }

    /// Takes what came on the trial's connection: `revert` goes back and
    /// answers `ok`, `installed` after `kept` keeps the candidate, and a
    /// close before `installed` goes back. Any other line gets `error
    /// unknown-request`, and the trial goes on.
    fn trial_heard(&mut self) {
        let heard = match self.serving() {
            Some(serving) => serving.held.heard(),
            None => return,
        };
        for line in heard {
            let Some(kept) = self.serving().map(|s| s.kept) else {
                return;
            };
            match line {
                Heard::Closed => {
                    log::warn!("{}", words::TRIAL_CLOSED);
                    self.go_back_and_say(None);
                }
                Heard::Line(Some(Request::Revert)) => {
                    log::info!("{}", words::REVERT_ASKED);
                    self.go_back_and_say(Some(&Answer::Ok(Vec::new()).to_string()));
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
                let held = Held::watch(asked, &self.handle);
                let limit = match kind {
                    Kind::Trial => {
                        held.say(&crate::control::answer(&Ok(waits)));
                        TRIAL_LIMIT
                    }
                    Kind::Preview => PREVIEW_COUNT,
                };
                if let Some(ran) = self.ran.as_mut() {
                    ran.serving = Some(Serving {
                        kind,
                        held,
                        kept: false,
                        until: super::after(now, limit),
                    });
                }
                return;
            }
            Err(NotTried::Running) => Answer::TrialRunning,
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
    /// that the control socket runs: `k` when `keep`, any other key
    /// otherwise. In a trial `k` answers `kept`, and the candidate runs
    /// until `installed`; in a preview it goes back and answers `ok`. Any
    /// other key goes back and answers `error reverted`. Returns whether a
    /// trial took the key, which is not so once `k` has kept it.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the keyboards send no key to the trial yet")
    )]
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
