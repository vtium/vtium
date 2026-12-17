//! A trial of a candidate configuration under the split: the root process
//! takes `trial` or `preview` on the control socket, checks the candidate
//! root staged in the VT's `trial/` and reads its vtium.conf, and passes
//! the bytes to the drawer in a sealed memory file with the order, as it
//! passes them for a reload. The drawer applies the candidate, shows the
//! countdown's notice and reads the keys, and answers the root process at
//! each step of the trial: once the notice is drawn, when a person keeps
//! or rejects the candidate, and when the trial goes back by itself. The
//! root process tells the drawer to go back, or to keep the candidate once
//! vtium-config has installed it. A preview names the session that asked
//! for it, and the drawer alone decides how it ends: `k` keeps the
//! candidate for that session, which the drawer answers `ok`, and every
//! other end goes back.
//!
//! Each trial has an id that the order gives and each answer names, so an
//! answer the drawer sent for a trial that the root process has already
//! ended never reaches the next one.
//!
//! References:
//! - ADR-1401 D12: the trial, the preview, and their answers on the control socket.
//! - ADR-1406 D8: the root process reads the file once and hands the drawing process the same bytes.

use crate::{ConfFile, ConsoleRef, KeySet};

#[cfg(doc)]
use crate::{Order, Request};

/// Which request on the control socket runs a trial.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrialKind {
    /// `trial`, which `k` keeps until vtium-config has installed the
    /// candidate.
    Trial,
    /// `preview`, which `k` keeps for the session that asked until that
    /// session ends.
    Preview,
}

/// The candidate that [`Order::Trial`] tells the drawer to try.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// The trial's id, never 0, which each [`Request::TrialAnswer`] names.
    pub trial: u32,
    pub kind: TrialKind,
    /// The candidate's vtium.conf, in the sealed memory file that comes
    /// with the order.
    pub conf: ConfFile,
    /// Whether root staged a batch beside the candidate's vtium.conf. The
    /// drawer reads the staged batch from its place, as it reads the
    /// installed batch at a reload, and refuses the trial when it finds
    /// otherwise.
    pub batch: bool,
    /// The session that asked for a preview, which keeps its candidate,
    /// by its display group and console; `None` for a trial.
    pub session: Option<ConsoleRef>,
}

/// Why the drawer did not try a candidate, as the control socket's codes
/// name the reasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotTried {
    /// The drawer found no candidate staged, or did not trust it.
    NoCandidate,
    /// The candidate would not apply as a reload applies a file.
    CandidateInvalid,
    /// A trial runs already.
    TrialRunning,
    /// Going back from the candidate needs a restart, and nothing would
    /// start vtium again.
    NoSupervisor,
    /// The drawer runs every change of the candidate already, as after a
    /// person confirmed the same look with Use, so there is nothing to
    /// try, and the control socket answers `runs`.
    Runs,
    /// The preview names a session that the drawer does not run.
    NoSession,
    /// The preview's candidate closes the open policy, which a kept
    /// preview would keep until a restart.
    ClosesPolicy,
}

/// What the drawer tells the root process about a trial, which
/// [`Request::TrialAnswer`] carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrialAnswer {
    /// For a trial, the countdown's notice is drawn, with the changed keys
    /// that wait in `next_session` and `restart`, and the count of the
    /// heads kept for their sessions, which the drawer names in a
    /// [`Request::SessionsEnd`] each just before, as for a reload. For a
    /// preview, `k` was pressed and the drawer keeps the candidate for the
    /// session that asked.
    Ok {
        next_session: KeySet,
        restart: KeySet,
        sessions_end: u8,
    },
    /// `k` kept the trial's candidate, which runs until the root process
    /// orders [`Order::Keep`] or [`Order::GoBack`].
    Kept,
    /// The drawer went back: another key, the end of a preview's count, a
    /// kept trial's limit, or a preview whose connection closed before
    /// `k`, which the root process passes on with [`Order::GoBack`].
    Reverted,
    /// The drawer went back by itself because the trial's count ended with
    /// no key pressed, which the control socket answers `error timed-out`.
    TimedOut,
    /// The drawer did not try the candidate, and nothing changed.
    NotTried(NotTried),
}
