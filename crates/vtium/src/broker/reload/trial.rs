//! The trial of a candidate configuration under the privilege split, on
//! the root process's side.
//!
//! The root process owns the control socket, so it takes `trial` and
//! `preview`, and holds a trial's connection while the trial runs. For `trial` and `preview`, which only root may send, it checks
//! the candidate root staged in the VT's `trial/`, with the check vtium
//! in one process uses: the run directory, the folder, its vtium.conf and
//! its batch file, if one is there, must each be owned by root with no
//! one else able to write it. It reads the candidate's vtium.conf with the
//! reader it started with, ownership check included, and decides by the
//! rule of a reload whether the candidate applies. A candidate that is not
//! there, or fails the check, gets `error no-candidate`, and one that
//! would not apply as a reload, `error candidate-invalid`.
//!
//! For a candidate that applies, the root process saves what it runs
//! itself, the policy, the keys a session reads at its start and the
//! image budget, then takes the candidate's: it writes or removes the
//! closed policy's marker, gives the sessions it starts from now on the
//! candidate's keys, and holds the image helpers it starts to the
//! candidate's budget, as a reload does. It then passes the candidate's bytes to the drawing
//! process in a sealed memory file with [`Order::Trial`]. The drawing
//! process applies them, shows the countdown's notice and reads the keys,
//! and answers at each step with `Request::TrialAnswer`: once the
//! notice is drawn, which the root process passes on as the trial's first
//! `ok`, when `k` keeps the candidate, which it passes on as `kept`, and
//! when the drawing process goes back by itself, which it passes on as
//! `error reverted` for another key and `error timed-out` for the end of
//! its count.
//! The count of 10 s, and the limit of 30 s on a kept trial's `installed`,
//! run in the drawing process, from its drawn notice.
//!
//! The drawing process answers `runs` in place of trying a `trial` whose
//! candidate changes nothing that it runs, with the looks that sessions
//! keep, which only the drawing process holds. The root process then puts
//! its own state back, as for a candidate that was not tried, and passes
//! `runs` on.
//!
//! A preview names the session that asked for it, which the root process
//! passes on with the candidate: a preview that names none gets `error
//! no-session` at once, and one whose candidate closes the open policy
//! `error closes-policy`. The drawing process alone decides how a preview
//! ends. `k` keeps the candidate there for that session, which it answers
//! `ok`, and the root process passes `ok` on and puts its own state back,
//! since every new session starts from the installed configuration. A
//! preview's connection that closes orders the drawing process to go back,
//! and the preview ends at the drawing process's answer: `error reverted`,
//! or `ok` where `k` came first.
//!
//! The trial's connection decides the rest, as in one process:
//! `installed` after `kept` keeps the candidate, and a close before
//! `installed` goes back. The root process then orders the
//! drawing process to go back, with [`Order::GoBack`], or to keep the
//! candidate, with [`Order::Keep`]. Going back puts the root process's own
//! policy, marker, session keys and image budget back. Keeping the candidate keeps the
//! candidate's keys, with the installed configuration directory, since
//! the installed directory now holds the candidate.
//!
//! A candidate that closes the open policy that runs cannot go back while
//! vtium runs, since a closed policy stays closed for the rest of a run,
//! so only a restart goes back from it. The root process is the one its
//! supervisor starts and watches, since it is the unit's main process and
//! the drawing process's parent, so the root process found the supervisor
//! at its start, and decides. Where it found none, it refuses such a
//! candidate with `error no-supervisor` before anything applies, and
//! orders nothing. Once such a trial goes back, however it goes back, the
//! root process logs the restart, puts its own state back, stops its
//! drawing process as it does when systemd stops vtium, so each session
//! the keeper of the pty masters holds runs on for the next vtium, and
//! exits with the status 100, which asks the supervisor to start vtium
//! again. Until it has left, a reload and another trial answer
//! `trial-running`.
//!
//! Each trial has an id, so an answer the drawing process sent for a trial
//! that the root process has already ended reaches no later one. One such
//! answer still counts: the drawing process can go back at its 30 s limit
//! after `k`, while `installed` reaches the root process, which keeps the
//! candidate. The root process then logs it and reloads, since the
//! installed folder holds the candidate now, so the two processes run the
//! same configuration again. A trial
//! asked for while a reload waits for the drawing process's answer begins
//! once that answer has come. The drawing process logs each step of the
//! trial it runs, and the root process logs only what the drawing process
//! cannot see: a candidate it refused, and a connection that closed.
//!
//! References:
//! - ADR-1401 D12, the control socket's table: `trial` and `preview`, from root alone, their answers, and the trial's connection.
//! - The UI spec's rules on every screen, rule 4: a confirmed route lasts as long as a confirmed look, for the session that confirmed it.
//! - The UI spec's rules on every screen, rule 5: Save installs with no trial when the session already runs every change.
//! - ADR-1401 D10: a candidate in `trial/` applies only when root alone can write it.
//! - ADR-1401 D12, "The countdown starts when the person can see it": the first `ok` once the notice is drawn, and the limits.
//! - ADR-1401 D12, "After `k`, the candidate runs until `/etc/vtium` holds it": `installed`, and the close before it.
//! - ADR-1406 D8: the root process reads the file once and hands the drawing process the same bytes, and owns the marker and the next session's keys.
//! - ADR-1401 D9: the closed policy's marker.
//! - ADR-1401 D12, "A closed candidate tried under an open policy goes back by a restart": the supervisor, `no-supervisor` before anything applies, and the exit status 100.
//! - ADR-1401 D13: the sessions the keeper holds run on when vtium leaves.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use vtium::app::App;
use vtium::app::conf_trial::closes;
use vtium::app::reload::Refused;
use vtium::candidate::RunDir;
use vtium::config::File;
use vtium::control::{Asked, Heard, Held};
use vtium::survive::supervisor::Supervisor;
use vtium_settings::Outcome;
use vtium_settings::control::Answer;

use super::super::protocol::{
    Candidate, ConfFile, ConsoleRef, Head, NotTried, Order, Reloaded, SESSIONS_END_MAX, TrialAnswer,
};
use super::super::sessions::{SessionKeys, Sessions};
use super::super::watch::Seen;
use super::super::words;
use super::{Reloads, Request};

pub use super::super::protocol::TrialKind as Kind;

/// What the root process ran before a trial, which going back puts back.
struct Before {
    outcome: Outcome,
    keys: SessionKeys,
    image_limit: Option<u64>,
}

/// The trial that runs.
struct Running {
    /// Its id, which the order gave and each answer names.
    trial: u32,
    kind: Kind,
    /// The connection that asked for it, held while it runs.
    held: Held<Seen>,
    /// The drawing process drew the notice, and the first `ok` went out.
    shown: bool,
    /// `k` kept the candidate, and `kept` went out.
    kept: bool,
    /// The preview's connection closed, and the order to go back went to
    /// the drawing process, whose answer ends the preview.
    closing: bool,
    /// The heads the drawing process named for the first `ok`, kept for
    /// their sessions, at most [`SESSIONS_END_MAX`].
    heads: Vec<Head>,
    before: Before,
}

/// The trials that the control socket asks for: those that wait to
/// begin, the one that runs, and the orders that end it, which wait for
/// the loop's turn to go to the drawing process.
pub(super) struct Trials {
    /// Where root stages a candidate, in the VT's run directory.
    run_dir: RunDir,
    waiting: VecDeque<(Kind, Option<ConsoleRef>, Asked)>,
    running: Option<Running>,
    /// The id the drawer reserved for a look trial on a console.
    look: Option<u32>,
    orders: Vec<Order>,
    /// The id the next trial takes, never 0.
    next: u32,
    /// What starts vtium again after the root process exits, which the
    /// root process found at its start.
    supervisor: Supervisor,
    /// A trial went back by a restart, so the root process leaves with
    /// the status 100.
    restart: bool,
    /// The id of the last trial that ended with its candidate kept, until
    /// an answer for it comes.
    kept: Option<u32>,
}

impl Trials {
    /// The trials of a VT whose run directory is `run`, `None` without a
    /// kernel VT, where no candidate is ever found.
    pub(super) fn new(run: Option<PathBuf>) -> Trials {
        Trials {
            run_dir: RunDir::new(run, 0),
            waiting: VecDeque::new(),
            running: None,
            look: None,
            orders: Vec::new(),
            next: 1,
            supervisor: Supervisor::Unwatched,
            restart: false,
            kept: None,
        }
    }

    /// Takes a request of `kind` for a trial, which begins at the turn's
    /// end, with the session that asked for a preview.
    pub(super) fn ask(&mut self, kind: Kind, session: Option<ConsoleRef>, asked: Asked) {
        self.waiting.push_back((kind, session, asked));
    }

    /// Takes a head that the drawing process kept for its sessions, which
    /// it names just before the trial's first answer. A name while no
    /// trial waits for that answer is ignored, as is one past
    /// [`SESSIONS_END_MAX`].
    pub(super) fn kept_head(&mut self, head: Head) {
        match self.running.as_mut() {
            Some(r) if !r.shown && r.heads.len() < usize::from(SESSIONS_END_MAX) => {
                r.heads.push(head);
            }
            _ => {
                log::debug!(target: "broker", "vtium's root process ignores a kept head it cannot place in an answer")
            }
        }
    }

    /// The id for a new trial.
    fn id(&mut self) -> u32 {
        let id = self.next;
        self.next = self.next.checked_add(1).unwrap_or(1);
        id
    }
}

/// How a trial ends on the root process's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// Going back. `order` when the root process ends the trial, so the
    /// drawing process must go back too; not when the drawing process
    /// went back itself, or never tried the candidate. `tried` when the
    /// drawing process tried the candidate, or will try it before the
    /// order to go back reaches it; not when the order to try it never
    /// left, or the drawing process did not try it.
    Back { order: bool, tried: bool },
    /// The candidate is kept, now that vtium-config has installed it.
    Keep,
}

/// `args`, the command line the root process started with, reading
/// vtium.conf in `dir`: `--configdir=DIR` before the `--` that starts a
/// login's command, so it is the last of vtium's options, as the drawing
/// process reads a candidate.
fn args_at(args: &[OsString], dir: &Path) -> Vec<OsString> {
    let mut args = args.to_vec();
    let mut configdir = OsString::from("--configdir=");
    configdir.push(dir);
    let end = args.iter().position(|a| a == "--").unwrap_or(args.len());
    args.insert(end, configdir);
    args
}

/// The code for a candidate that would not apply for the reason `why`: a
/// file that is gone or that the reader does not trust is no candidate,
/// and one that is not valid, or states an open policy while a closed
/// one runs, is an invalid candidate.
fn refusal(why: Refused) -> Answer {
    match why {
        Refused::Missing | Refused::Untrusted => Answer::NoCandidate,
        Refused::Invalid | Refused::ClosedPolicy => Answer::CandidateInvalid,
    }
}

impl Reloads {
    /// Whether a trial runs, or one went back by a restart and the root
    /// process is leaving.
    pub(super) fn trial_runs(&self) -> bool {
        self.trials.running.is_some() || self.trials.look.is_some() || self.trials.restart
    }

    /// A console asks the drawer to try a look. Reserve the trial before
    /// the drawer replaces its reader of the installed file. An order
    /// already sent to reload that file must reach the original reader.
    ///
    /// References:
    /// - ADR-1406 D2, D8: a trial excludes a reload, which the root process orders.
    pub(in crate::broker) fn begin_look(&mut self, trial: u32) -> bool {
        if self.waiting || self.trial_runs() {
            return false;
        }
        self.trials.look = Some(trial);
        true
    }

    /// Release only the trial the drawer named, even if it gave up
    /// waiting for an answer.
    pub(in crate::broker) fn end_look(&mut self, trial: u32) {
        if self.trials.look == Some(trial) {
            self.trials.look = None;
        }
    }

    /// The supervisor that starts vtium again after the root process
    /// exits, which the root process found at its start. Until it is
    /// given, the root process knows of none.
    pub fn watched_by(&mut self, supervisor: Supervisor) {
        self.trials.supervisor = supervisor;
    }

    /// The name of the supervisor that starts vtium again, as the state
    /// file names it.
    pub(super) fn trials_supervisor(&self) -> &'static str {
        self.trials.supervisor.name()
    }

    /// Whether a trial went back by a restart, so the root process stops
    /// its drawing process and exits with the status 100.
    pub fn restarts(&self) -> bool {
        self.trials.restart
    }

    /// The candidates are looked for in `run`, owned by `owner`, in place
    /// of the VT's run directory owned by root: a test's.
    #[cfg(test)]
    pub(in crate::broker) fn stage_trials_in(&mut self, run: PathBuf, owner: u32) {
        self.trials.run_dir = RunDir::new(Some(run), owner);
    }

    /// The orders for the drawing process that ended trials since the last
    /// call, in the order they were made.
    pub fn trial_orders(&mut self) -> Vec<Order> {
        std::mem::take(&mut self.trials.orders)
    }

    /// Begins the trial that waits longest, once no reload waits for the
    /// drawing process's answer: checks and reads its candidate, takes the
    /// candidate's policy, marker and next-session keys from `sessions`,
    /// holds the trial's connection, and gives the order that passes the
    /// candidate to the drawing process. A trial asked for while another
    /// runs gets `error trial-running`, and a candidate that is not there,
    /// fails the check or would not apply gets its code at once, with no
    /// order. A candidate that closes the open policy that runs, where the
    /// root process found no supervisor, gets `error no-supervisor` at
    /// once too. `None` when no trial begins.
    pub fn begin_trial(&mut self, sessions: &mut Sessions) -> Option<(Order, OwnedFd)> {
        if self.waiting {
            return None;
        }
        if self.trial_runs() {
            for (_, _, asked) in std::mem::take(&mut self.trials.waiting) {
                asked.answer(&Answer::TrialRunning.to_string());
            }
            return None;
        }
        let (kind, session, asked) = self.trials.waiting.pop_front()?;
        let handle = match &self.control {
            Some((_, _, handle)) => handle.clone(),
            None => return None,
        };
        let Some(candidate) = self.trials.run_dir.candidate() else {
            log::warn!(target: "broker", "{}", words::NO_CANDIDATE);
            asked.answer(&Answer::NoCandidate.to_string());
            return None;
        };
        let loaded = vtium::config::load(&args_at(&self.args, &candidate.dir), &mut self.read);
        let start = vtium::head::rules(&loaded.path, &loaded.file);
        let refused = match &loaded.file {
            File::Read(_) => App::refusal(self.outcome.policy, start.read(), &loaded.reports),
            File::Missing => Some(Refused::Missing),
            File::Untrusted(_) | File::Inaccessible => Some(Refused::Untrusted),
        };
        let bytes = match (&loaded.file, refused) {
            (File::Read(bytes), None) => bytes,
            (_, why) => {
                log::warn!(target: "broker", "{}", words::not_tried(&loaded.path));
                asked.answer(&refusal(why.unwrap_or(Refused::Missing)).to_string());
                return None;
            }
        };
        let outcome = self.outcome.reload(&start.read());
        if kind == Kind::Preview && closes(self.outcome, outcome) {
            log::warn!(target: "broker", "{}", words::PREVIEW_CLOSES_POLICY);
            asked.answer(&Answer::ClosesPolicy.to_string());
            return None;
        }
        if closes(self.outcome, outcome) && !self.trials.supervisor.restarts() {
            log::warn!(target: "broker", "{}", words::no_supervisor(&loaded.path));
            asked.answer(&Answer::NoSupervisor.to_string());
            return None;
        }
        let (conf, fd) = match ConfFile::file(bytes) {
            Ok(Some(passed)) => passed,
            Ok(None) => {
                log::warn!(target: "broker", "{}", words::not_tried(&loaded.path));
                asked.answer(&Answer::CandidateInvalid.to_string());
                return None;
            }
            Err(e) => {
                log::warn!(target: "broker", "{}", words::trial_not_passed(&e));
                asked.answer(&Answer::NoCandidate.to_string());
                return None;
            }
        };
        let before = Before {
            outcome: self.outcome,
            keys: sessions.keys(),
            image_limit: self.image_limit,
        };
        self.outcome = outcome;
        self.image_limit = super::image_limit(&loaded.config);
        if let Some(vt) = self.vt {
            vtium::getty::mark_vt(&self.dir, vt, self.outcome.policy);
        }
        sessions.reload(&loaded.config, &start.rules);
        let trial = self.trials.id();
        self.trials.running = Some(Running {
            trial,
            kind,
            held: Held::watch(asked, &handle),
            shown: false,
            kept: false,
            closing: false,
            heads: Vec::new(),
            before,
        });
        let order = Order::Trial(Candidate {
            trial,
            kind,
            conf,
            batch: candidate.batch.is_some(),
            session,
        });
        Some((order, fd))
    }

    /// The order of the trial that began could not be sent, so the
    /// drawing process never tries the candidate: the root process puts
    /// back what it ran, and the trial's connection closes with no answer.
    pub fn trial_not_sent(&mut self, sessions: &mut Sessions) {
        self.end_trial(
            End::Back {
                order: false,
                tried: false,
            },
            None,
            sessions,
        );
    }

    /// Takes the drawing process's `answer` about trial `trial`, as the
    /// module's comment says. An answer about another trial, or one that
    /// does not fit the trial's step, is ignored, but for one case: the
    /// drawing process went back at its limit from the trial the root
    /// process has just kept, as `installed` and the limit crossed. The
    /// installed folder holds the candidate now, so the root process
    /// reloads, and the drawing process runs what that folder holds again.
    pub fn trial_answered(&mut self, trial: u32, answer: TrialAnswer, sessions: &mut Sessions) {
        let Some(running) = self.trials.running.as_mut().filter(|r| r.trial == trial) else {
            if answer == TrialAnswer::Reverted
                && self.trials.kept.take_if(|k| *k == trial).is_some()
            {
                log::warn!(target: "broker", "{}", words::KEPT_TRIAL_REVERTED);
                self.asked.set(true);
                return;
            }
            log::debug!(target: "broker", "vtium's root process ignores an answer about a trial that does not run");
            return;
        };
        match (answer, running.kind) {
            (
                TrialAnswer::Ok {
                    next_session,
                    restart,
                    sessions_end,
                },
                Kind::Trial,
            ) if !running.shown => {
                running.shown = true;
                let heads = std::mem::take(&mut running.heads);
                let applied = Reloaded::Applied {
                    next_session,
                    restart,
                    sessions_end,
                };
                running.held.say(&super::answer(&applied, &heads));
            }
            (TrialAnswer::Ok { .. }, Kind::Preview) => {
                self.end_trial(
                    End::Back {
                        order: false,
                        tried: true,
                    },
                    Some(&Answer::Ok(Vec::new()).to_string()),
                    sessions,
                );
            }
            (TrialAnswer::Kept, Kind::Trial) if running.shown && !running.kept => {
                running.kept = true;
                running.held.say(&Answer::Kept.to_string());
            }
            (TrialAnswer::Reverted | TrialAnswer::TimedOut, _) => {
                let line = match answer {
                    TrialAnswer::TimedOut => Answer::TimedOut,
                    _ => Answer::Reverted,
                };
                self.end_trial(
                    End::Back {
                        order: false,
                        tried: true,
                    },
                    Some(&line.to_string()),
                    sessions,
                );
            }
            (TrialAnswer::NotTried(why), _) => {
                let code = match why {
                    NotTried::NoCandidate => Answer::NoCandidate,
                    NotTried::CandidateInvalid => Answer::CandidateInvalid,
                    NotTried::TrialRunning => Answer::TrialRunning,
                    NotTried::NoSupervisor => Answer::NoSupervisor,
                    NotTried::Runs => Answer::Runs,
                    NotTried::NoSession => Answer::NoSession,
                    NotTried::ClosesPolicy => Answer::ClosesPolicy,
                };
                let line = code.to_string();
                // the drawing process logs that it runs the candidate
                // already, which is no fault
                if why != NotTried::Runs {
                    log::warn!(target: "broker", "{}", words::drawer_not_tried(&line));
                }
                self.end_trial(
                    End::Back {
                        order: false,
                        tried: false,
                    },
                    Some(&line),
                    sessions,
                );
            }
            (answer, _) => {
                log::debug!(target: "broker", "vtium's root process ignores {answer:?} at this step of the trial");
            }
        }
    }

    /// Takes what came on the trial's connection: `installed` after
    /// `kept` keeps the candidate, and a close before `installed` goes
    /// back. Any other line gets `error unknown-request`, and the trial
    /// goes on.
    pub(super) fn trial_heard(&mut self, sessions: &mut Sessions) {
        let heard = match &self.trials.running {
            Some(running) => running.held.heard(),
            None => return,
        };
        for line in heard {
            let Some(kept) = self.trials.running.as_ref().map(|r| r.kept) else {
                return;
            };
            let preview = self
                .trials
                .running
                .as_mut()
                .filter(|r| r.kind == Kind::Preview);
            match line {
                // the drawing process decides how a preview ends: it goes
                // back and answers so, unless `k` kept the candidate first
                Heard::Closed if preview.is_some() => {
                    if let Some(running) = preview.filter(|r| !r.closing) {
                        running.closing = true;
                        self.trials.orders.push(Order::GoBack);
                    }
                }
                Heard::Closed => {
                    log::warn!(target: "broker", "{}", words::TRIAL_CLOSED);
                    self.end_trial(
                        End::Back {
                            order: true,
                            tried: true,
                        },
                        None,
                        sessions,
                    );
                }
                // the connection closes once the trial has ended
                Heard::Line(Some(Request::Installed)) if kept => {
                    self.end_trial(End::Keep, None, sessions);
                }
                Heard::Line(_) => {
                    if let Some(running) = &self.trials.running {
                        running.held.say(&Answer::UnknownRequest.to_string());
                    }
                }
            }
        }
    }

    /// Ends the trial that runs, as `end` says, then sends `line` on its
    /// connection, where one is given, and closes it. Going back puts the
    /// root process's policy, marker and next-session keys back, and from
    /// a candidate the drawing process tried that closed the open policy,
    /// it asks the root process to leave by a restart. Keeping
    /// the candidate keeps the candidate's keys, with the installed
    /// configuration directory.
    fn end_trial(&mut self, end: End, line: Option<&str>, sessions: &mut Sessions) {
        let Some(running) = self.trials.running.take() else {
            return;
        };
        self.trials.kept = (end == End::Keep).then_some(running.trial);
        match end {
            End::Back { order, tried } => {
                if order {
                    self.trials.orders.push(Order::GoBack);
                }
                if tried && closes(running.before.outcome, self.outcome) {
                    log::warn!(
                        target: "broker",
                        "{}",
                        words::back_by_restart(self.trials.supervisor.name())
                    );
                    self.trials.restart = true;
                }
                self.outcome = running.before.outcome;
                self.image_limit = running.before.image_limit;
                if let Some(vt) = self.vt {
                    vtium::getty::mark_vt(&self.dir, vt, self.outcome.policy);
                }
                sessions.put_keys(running.before.keys);
            }
            End::Keep => {
                self.trials.orders.push(Order::Keep);
                sessions.keep_keys(&running.before.keys);
            }
        }
        if let Some(line) = line {
            running.held.say(line);
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]
mod tests;
