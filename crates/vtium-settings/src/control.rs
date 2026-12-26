//! The control socket's words, which vtium and vtium-config share: where
//! the socket of a VT is, the requests, and the answers, each read into
//! its parts and written back as the line that was sent.
//!
//! vtium listens on `/run/vtium/ttyN/control`. A request is one line:
//! `reload` reads vtium.conf and the batch again; `next-session` says that
//! a new vtium.conf and batch are installed and wait, so vtium reads them
//! again, as `reload` does, when the next session starts on the VT, and
//! leaves the running sessions as they are until then; `trial` tries the
//! candidate staged in the VT's `trial/` until a person keeps it with
//! `k`; `preview HEAD CONSOLE` shows that candidate for a while, keeps
//! it for the session in console CONSOLE of the display group HEAD when a
//! person presses `k`, and goes back otherwise; `head active NAME` makes
//! the head named NAME the active head, the one roaming keyboards type into; and
//! `identify` labels every lit display for a few seconds with its name and
//! its head's. On a trial's connection, vtium-config sends one more line,
//! `installed`, once it has written the kept candidate into `/etc/vtium`.
//! Only `head active` and `preview` take arguments.
//! vtium answers `next-session` with `ok` at once, and the reload it waits
//! for answers no request.
//!
//! An answer is one line of codes: `ok`, then an item
//! `next-session=KEY`, `restart=KEY` or `sessions-end=head:NAME` for each
//! change that waits after a reload; `kept`, on a trial's connection once
//! `k` keeps the candidate; `runs`, to a `trial` whose candidate changes
//! nothing that the VT runs already, so vtium tries nothing; or `error`
//! and a code, `not-applied` with its reason, `not-allowed`,
//! `no-candidate`, `candidate-invalid`, `trial-running`, `no-supervisor`,
//! `no-session`, `closes-policy`, `reverted`, `timed-out` or
//! `unknown-request`. A trial ends in one of
//! three outcomes, each with its answer: `kept`, `error reverted` and
//! `error timed-out`. A trial's connection that closes before `installed`
//! goes back, which is how vtium-config ends a trial it does not go on
//! with. `head active` has codes of its own, which
//! [`HeadAnswer`] reads: `ok`, `error no-such-head` and the name asked
//! for, and `error isolated`. `identify` has codes of its own too, which
//! [`IdentifyAnswer`] reads: `ok`, and `error osd-off` when the on-screen
//! display's setting let vtium label no display. A code is never reused
//! for another meaning once a release ships it, so a reader keeps an item or an answer it does not
//! know as it came, and says it as it came. This module holds no socket:
//! vtium serves the socket, and vtium-config asks it, each with its own.
//!
//! References:
//! - ADR-1401 D12: the control socket, its requests, the trial and the
//!   preview, and answers that are codes.
//! - ADR-1406 D7: the answer to `reload`, its codes, and that a code keeps its meaning.
//! - ADR-1401 D5: which head can be the active head.
//! - ADR-1401 D12, "The overlay" and the bullets after it: `identify`, its answer type and its codes.
//! - The UI spec's Fonts and looks, decision 2 (<https://github.com/vtium/vtium-config/blob/main/docs/design-notes/vtium-config/ui-spec/fonts-and-looks.md>): a Save away from the console installs with no trial, and the next login on a VT takes the change, which `next-session` tells vtium.

use std::fmt;
use std::path::{Path, PathBuf};

/// The control socket's file name in a VT's run directory.
pub const FILE: &str = "control";

/// The request that asks vtium to reload vtium.conf and the batch.
pub const RELOAD: &str = "reload";

/// The request that tells vtium that a new vtium.conf and batch are
/// installed, and that it reads them again, as `reload` does, when the
/// next session starts on its VT.
pub const NEXT_SESSION: &str = "next-session";

/// The request that asks vtium to try the candidate staged in its VT's
/// `trial/` until a person keeps it.
pub const TRIAL: &str = "trial";

/// The request that asks vtium to show the candidate staged in its VT's
/// `trial/` for a while, and keep it for the session that asked when a
/// person presses `k`; the session's display group and console follow.
pub const PREVIEW: &str = "preview";

/// The line vtium-config sends on a trial's connection once it has
/// written the kept candidate into `/etc/vtium`, which ends the trial.
pub const INSTALLED: &str = "installed";

/// The request that asks vtium to label every lit display with its name
/// and its head's.
pub const IDENTIFY: &str = "identify";

/// The words of the request that makes a head the active head, which the
/// head's name follows.
pub const HEAD_ACTIVE: &str = "head active"; // not on screen: a request of the control socket's protocol

/// The longest head name `head active` takes, the longest a head's name
/// may be in vtium.conf.
pub const HEAD_NAME_MAX: usize = crate::NAME_MAX;

/// A request on the control socket, as one line. vtium serves each of
/// them, both as one process and under the privilege split, where the
/// root process owns the socket and the drawing process runs the trial's
/// notice and keys. An older vtium answers each but `reload` with `error
/// unknown-request`, which vtium-config reads as a vtium with no trial,
/// and installs without one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// Read vtium.conf and the batch again and apply them.
    Reload,
    /// A new vtium.conf and batch are installed: read them again and apply
    /// them, as [`Request::Reload`] does, when the next session starts on
    /// the VT, so the sessions that run keep what they run until then.
    NextSession,
    /// Apply the candidate staged in the VT's `trial/`, show the
    /// countdown's notice, and keep the candidate only if a person
    /// presses `k` at the machine.
    Trial,
    /// Apply the candidate staged in the VT's `trial/` and show the
    /// countdown's notice. `k` keeps the candidate for the session named,
    /// until it ends; anything else goes back. `None` where the line names
    /// no session, which vtium refuses.
    Preview(Option<Session>),
    /// On a trial's connection after `kept`: the kept candidate is now in
    /// `/etc/vtium`, so the trial ends and vtium keeps running it.
    Installed,
    /// Make the head of this name the active head, as the roaming chord
    /// does.
    HeadActive(String),
    /// Label every lit display with its name and its head's for a few
    /// seconds, so a person can tell the displays apart.
    Identify,
}

impl Request {
    /// The request that the line `line` holds, with a line's end allowed
    /// after it. `None` for a line that is no request this reader knows.
    pub fn parse(line: &str) -> Option<Request> {
        match line.strip_suffix('\n').unwrap_or(line) {
            RELOAD => Some(Request::Reload),
            NEXT_SESSION => Some(Request::NextSession),
            TRIAL => Some(Request::Trial),
            PREVIEW => Some(Request::Preview(None)),
            INSTALLED => Some(Request::Installed),
            IDENTIFY => Some(Request::Identify),
            line => {
                if let Some(rest) = line.strip_prefix(PREVIEW).and_then(|r| r.strip_prefix(' ')) {
                    return Session::parse(rest).map(|s| Request::Preview(Some(s)));
                }
                let name = line.strip_prefix(HEAD_ACTIVE)?.strip_prefix(' ')?;
                head_name(name).then(|| Request::HeadActive(name.to_owned()))
            }
        }
    }

    /// The request's words, without the arguments of `head active` and
    /// `preview`. The request's [`Display`](fmt::Display) gives the whole
    /// line.
    pub fn word(&self) -> &'static str {
        match self {
            Request::Reload => RELOAD,
            Request::NextSession => NEXT_SESSION,
            Request::Trial => TRIAL,
            Request::Preview(_) => PREVIEW,
            Request::Installed => INSTALLED,
            Request::HeadActive(_) => HEAD_ACTIVE,
            Request::Identify => IDENTIFY,
        }
    }
}

/// Whether `name` can be a head's name in `head active`: one word of at
/// most [`HEAD_NAME_MAX`] bytes, with no white space or control character.
fn head_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= HEAD_NAME_MAX
        && !name.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// The request as the line that is sent, with no line's end.
impl fmt::Display for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Request::HeadActive(name) => write!(f, "{HEAD_ACTIVE} {name}"),
            Request::Preview(Some(session)) => write!(f, "{PREVIEW} {session}"),
            other => f.write_str(other.word()),
        }
    }
}

/// The session a preview names: the console `console` of the display
/// group `head`, as vtium gives each session `VTIUM_HEAD` and
/// `VTIUM_CONSOLE`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub head: String,
    pub console: u64,
}

impl Session {
    /// The session that `text`, `HEAD CONSOLE`, names: a head's name as
    /// `head active` takes it, then the console's id in decimal. `None`
    /// for text in no such form.
    pub fn parse(text: &str) -> Option<Session> {
        let (head, console) = text.split_once(' ')?;
        let digits = !console.is_empty() && console.bytes().all(|b| b.is_ascii_digit());
        if !(head_name(head) && digits) {
            return None;
        }
        Some(Session {
            head: head.to_owned(),
            console: console.parse().ok()?,
        })
    }
}

/// The session as a preview's line names it: `HEAD CONSOLE`.
impl fmt::Display for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.head, self.console)
    }
}

/// The control socket of VT `vt` under `run`, the folder of the VTs' run
/// directories: `/run/vtium/ttyN/control` for [`crate::run::RUN_DIR`].
pub fn socket_path(run: &Path, vt: u16) -> PathBuf {
    run.join(format!("tty{vt}")).join(FILE)
}

/// A change that waits after a reload applied the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wait {
    /// The key, as vtium.conf names it, that each console takes when its
    /// next session starts.
    NextSession(String),
    /// The key that keeps its running value until vtium restarts.
    Restart(String),
    /// The head, by its name, that keeps running as it was configured
    /// until its last session ends.
    SessionsEnd(String),
    /// An item this reader does not know, as it came.
    Other(String),
}

/// Why vtium did not apply the file it read on a reload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The file has an error that drops something.
    Invalid,
    /// The file fails the ownership check, or cannot be read.
    Untrusted,
    /// There is no file.
    Missing,
    /// The file states an open policy while a closed one runs.
    ClosedPolicy,
    /// A reason this reader does not know, as it came.
    Other(String),
}

impl Reason {
    /// The reason's code.
    pub fn code(&self) -> &str {
        match self {
            Reason::Invalid => "invalid",
            Reason::Untrusted => "untrusted",
            Reason::Missing => "missing",
            Reason::ClosedPolicy => "closed-policy",
            Reason::Other(code) => code,
        }
    }

    fn read(code: &str) -> Reason {
        match code {
            "invalid" => Reason::Invalid,
            "untrusted" => Reason::Untrusted,
            "missing" => Reason::Missing,
            "closed-policy" => Reason::ClosedPolicy,
            other => Reason::Other(other.to_owned()),
        }
    }
}

/// vtium's answer to a request on its control socket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The request did what it asked. After `reload`, the file applied
    /// and these changes wait. After `trial` or `preview`, the
    /// countdown's notice shows; `preview` answers `ok` once, when `k`
    /// keeps its candidate for the session that asked.
    Ok(Vec<Wait>),
    /// A person pressed `k` during a trial's countdown, so vtium keeps
    /// the candidate until vtium-config sends `installed`.
    Kept,
    /// The answer to `trial` when the VT already runs every change the
    /// candidate makes, as after a confirmed Use: vtium tries nothing and
    /// shows no banner, and vtium-config installs the candidate with no
    /// trial.
    Runs,
    /// The file did not apply, for this reason, and vtium keeps its
    /// running configuration.
    NotApplied(Reason),
    /// vtium takes no request from this user.
    NotAllowed,
    /// There is no candidate to try in the VT's `trial/`, or vtium does
    /// not trust it: a user other than root can change it.
    NoCandidate,
    /// The candidate would not apply as a reload applies a file: it is
    /// not valid, or it states an open policy while a closed one runs.
    CandidateInvalid,
    /// A trial of a configuration runs, so vtium did not reload or start
    /// another trial.
    TrialRunning,
    /// Going back from the candidate needs vtium to restart, and vtium
    /// found no service manager that would start it again.
    NoSupervisor,
    /// The preview names no session, or one that vtium does not run, so
    /// no session could keep it.
    NoSession,
    /// The preview's candidate closes the open policy that runs, which no
    /// reload opens again, so vtium does not try it.
    ClosesPolicy,
    /// The trial or preview went back to the configuration that ran
    /// before it: a key other than `k` was pressed, or a kept trial's
    /// `installed` never came. A preview answers it
    /// at the end of its count too.
    Reverted,
    /// The trial went back to the configuration that ran before it,
    /// because vtium's countdown ended with no key pressed.
    TimedOut,
    /// vtium does not know the request.
    UnknownRequest,
    /// An answer this reader does not know, as it came.
    Other(String),
}

/// One line of each answer this reader knows, with no item after `ok`,
/// so that each reader's tests can check that it says every one in
/// words.
#[cfg(any(test, feature = "test-hooks"))]
pub const ANSWERS: &[&str] = &[
    "ok",
    "kept",
    "runs",
    "error not-applied invalid", // not on screen: an answer of the control socket's protocol, listed for the tests that say each in words
    "error not-applied untrusted", // not on screen: an answer of the control socket's protocol, listed for the tests that say each in words
    "error not-applied missing", // not on screen: an answer of the control socket's protocol, listed for the tests that say each in words
    "error not-applied closed-policy", // not on screen: an answer of the control socket's protocol, listed for the tests that say each in words
    "error not-allowed", // not on screen: an answer of the control socket's protocol, listed for the tests that say each in words
    "error no-candidate", // not on screen: an answer of the control socket's protocol, listed for the tests that say each in words
    "error candidate-invalid", // not on screen: an answer of the control socket's protocol, listed for the tests that say each in words
    "error trial-running", // not on screen: an answer of the control socket's protocol, listed for the tests that say each in words
    "error no-supervisor", // not on screen: an answer of the control socket's protocol, listed for the tests that say each in words
    "error no-session", // not on screen: an answer of the control socket's protocol, listed for the tests that say each in words
    "error closes-policy", // not on screen: an answer of the control socket's protocol, listed for the tests that say each in words
    "error reverted", // not on screen: an answer of the control socket's protocol, listed for the tests that say each in words
    "error timed-out", // not on screen: an answer of the control socket's protocol, listed for the tests that say each in words
    "error unknown-request", // not on screen: an answer of the control socket's protocol, listed for the tests that say each in words
];

impl Answer {
    /// The answer that the line `line` holds. A line's end after it is
    /// allowed, and an answer in no form this reader knows is
    /// [`Answer::Other`].
    pub fn parse(line: &str) -> Answer {
        let line = line.strip_suffix('\n').unwrap_or(line);
        let mut items = line.split(' ');
        match (items.next(), items.next(), items.next(), items.next()) {
            (Some("ok"), ..) => Answer::Ok(
                line.split(' ')
                    .skip(1)
                    .filter(|i| !i.is_empty())
                    .map(|item| match item.split_once('=') {
                        Some(("next-session", key)) => Wait::NextSession(key.to_owned()),
                        Some(("restart", key)) => Wait::Restart(key.to_owned()),
                        Some(("sessions-end", head)) => match head.strip_prefix("head:") {
                            Some(name) => Wait::SessionsEnd(name.to_owned()),
                            None => Wait::Other(item.to_owned()),
                        },
                        _ => Wait::Other(item.to_owned()),
                    })
                    .collect(),
            ),
            (Some("error"), Some("not-applied"), Some(code), None) => {
                Answer::NotApplied(Reason::read(code))
            }
            (Some("kept"), None, ..) => Answer::Kept,
            (Some("runs"), None, ..) => Answer::Runs,
            (Some("error"), Some("not-allowed"), None, None) => Answer::NotAllowed,
            (Some("error"), Some("no-candidate"), None, None) => Answer::NoCandidate,
            (Some("error"), Some("candidate-invalid"), None, None) => Answer::CandidateInvalid,
            (Some("error"), Some("trial-running"), None, None) => Answer::TrialRunning,
            (Some("error"), Some("no-supervisor"), None, None) => Answer::NoSupervisor,
            (Some("error"), Some("no-session"), None, None) => Answer::NoSession,
            (Some("error"), Some("closes-policy"), None, None) => Answer::ClosesPolicy,
            (Some("error"), Some("reverted"), None, None) => Answer::Reverted,
            (Some("error"), Some("timed-out"), None, None) => Answer::TimedOut,
            (Some("error"), Some("unknown-request"), None, None) => Answer::UnknownRequest,
            _ => Answer::Other(line.to_owned()),
        }
    }

    /// The keys this answer says wait for a restart.
    pub fn restart_keys(&self) -> Vec<&str> {
        match self {
            Answer::Ok(waits) => waits
                .iter()
                .filter_map(|w| match w {
                    Wait::Restart(key) => Some(key.as_str()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// vtium's answer to `head active NAME`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeadAnswer {
    /// The head is the active head now.
    Ok,
    /// vtium has no head of this name.
    NoSuchHead(String),
    /// The head cannot be the active head now: it is isolated, it shows
    /// no lit display, or a program holds all its displays.
    Isolated,
    /// Any other answer, `error not-allowed` among them, read as
    /// [`Answer`] reads it.
    Other(Answer),
}

impl HeadAnswer {
    /// The answer that the line `line` holds, with a line's end allowed
    /// after it.
    pub fn parse(line: &str) -> HeadAnswer {
        let bare = line.strip_suffix('\n').unwrap_or(line);
        match bare.split(' ').collect::<Vec<_>>()[..] {
            ["ok"] => HeadAnswer::Ok,
            ["error", "no-such-head", name] => HeadAnswer::NoSuchHead(name.to_owned()),
            ["error", "isolated"] => HeadAnswer::Isolated,
            _ => HeadAnswer::Other(Answer::parse(line)),
        }
    }
}

/// The answer as the line vtium sends, with no line's end.
impl fmt::Display for HeadAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HeadAnswer::Ok => f.write_str("ok"),
            HeadAnswer::NoSuchHead(name) => write!(f, "error no-such-head {name}"), // not on screen: a reply of the control socket's protocol, which vtium head active reads
            HeadAnswer::Isolated => f.write_str("error isolated"), // not on screen: a reply of the control socket's protocol, which vtium head active reads
            HeadAnswer::Other(answer) => write!(f, "{answer}"),
        }
    }
}

/// vtium's answer to `identify`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IdentifyAnswer {
    /// vtium labelled at least one display.
    Ok,
    /// vtium labelled no display: `osd = off` or `osd = silent` keeps it
    /// from drawing on every display it could label.
    OsdOff,
    /// Any other answer, `error not-allowed` among them, read as
    /// [`Answer`] reads it.
    Other(Answer),
}

impl IdentifyAnswer {
    /// The answer that the line `line` holds, with a line's end allowed
    /// after it.
    pub fn parse(line: &str) -> IdentifyAnswer {
        match line.strip_suffix('\n').unwrap_or(line) {
            "ok" => IdentifyAnswer::Ok,
            "error osd-off" => IdentifyAnswer::OsdOff, // not on screen: a reply of the control socket's protocol, which vtium identify reads
            _ => IdentifyAnswer::Other(Answer::parse(line)),
        }
    }
}

/// The answer as the line vtium sends, with no line's end.
impl fmt::Display for IdentifyAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IdentifyAnswer::Ok => f.write_str("ok"),
            IdentifyAnswer::OsdOff => f.write_str("error osd-off"), // not on screen: a reply of the control socket's protocol, which vtium identify reads
            IdentifyAnswer::Other(answer) => write!(f, "{answer}"),
        }
    }
}

impl fmt::Display for Wait {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Wait::NextSession(key) => write!(f, "next-session={key}"),
            Wait::Restart(key) => write!(f, "restart={key}"),
            Wait::SessionsEnd(head) => write!(f, "sessions-end=head:{head}"),
            Wait::Other(item) => f.write_str(item),
        }
    }
}

/// The answer as the line vtium sends, with no line's end.
impl fmt::Display for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Answer::Ok(waits) => {
                f.write_str("ok")?;
                for wait in waits {
                    write!(f, " {wait}")?;
                }
                Ok(())
            }
            Answer::NotApplied(reason) => write!(f, "error not-applied {}", reason.code()), // not on screen: a reply of the control socket's protocol, which vtium reload reads
            Answer::Kept => f.write_str("kept"),
            Answer::Runs => f.write_str("runs"),
            Answer::NotAllowed => f.write_str("error not-allowed"), // not on screen: a reply of the control socket's protocol, which vtium reload reads
            Answer::NoCandidate => f.write_str("error no-candidate"), // not on screen: a reply of the control socket's protocol, which vtium-config reads
            Answer::CandidateInvalid => f.write_str("error candidate-invalid"), // not on screen: a reply of the control socket's protocol, which vtium-config reads
            Answer::TrialRunning => f.write_str("error trial-running"), // not on screen: a reply of the control socket's protocol, which vtium reload reads
            Answer::NoSupervisor => f.write_str("error no-supervisor"), // not on screen: a reply of the control socket's protocol, which vtium-config reads
            Answer::NoSession => f.write_str("error no-session"), // not on screen: a reply of the control socket's protocol, which vtium-config reads
            Answer::ClosesPolicy => f.write_str("error closes-policy"), // not on screen: a reply of the control socket's protocol, which vtium-config reads
            Answer::Reverted => f.write_str("error reverted"), // not on screen: a reply of the control socket's protocol, which vtium-config reads
            Answer::TimedOut => f.write_str("error timed-out"), // not on screen: a reply of the control socket's protocol, which vtium-config reads
            Answer::UnknownRequest => f.write_str("error unknown-request"), // not on screen: a reply of the control socket's protocol, which vtium reload reads
            Answer::Other(line) => f.write_str(line),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Each answer vtium sends reads back into its parts and writes back
    // as the same line, and an answer or an item of a later vtium is kept
    // as it came.
    #[test]
    fn each_answer_reads_into_its_parts_and_writes_back_as_it_came() {
        let cases = [
            ("ok", Answer::Ok(Vec::new())),
            (
                "ok next-session=login restart=cluster-width sessions-end=head:desk",
                Answer::Ok(vec![
                    Wait::NextSession("login".into()),
                    Wait::Restart("cluster-width".into()),
                    Wait::SessionsEnd("desk".into()),
                ]),
            ),
            (
                "ok later=thing",
                Answer::Ok(vec![Wait::Other("later=thing".into())]),
            ),
            (
                "error not-applied invalid",
                Answer::NotApplied(Reason::Invalid),
            ),
            (
                "error not-applied closed-policy",
                Answer::NotApplied(Reason::ClosedPolicy),
            ),
            (
                "error not-applied stale",
                Answer::NotApplied(Reason::Other("stale".into())),
            ),
            ("error not-allowed", Answer::NotAllowed),
            ("kept", Answer::Kept),
            ("runs", Answer::Runs),
            ("error no-candidate", Answer::NoCandidate),
            ("error candidate-invalid", Answer::CandidateInvalid),
            ("error trial-running", Answer::TrialRunning),
            ("error no-supervisor", Answer::NoSupervisor),
            ("error reverted", Answer::Reverted),
            ("error timed-out", Answer::TimedOut),
            ("error unknown-request", Answer::UnknownRequest),
            ("busy", Answer::Other("busy".into())),
            ("kept later", Answer::Other("kept later".into())),
            (
                "error reverted later",
                Answer::Other("error reverted later".into()),
            ),
        ];
        for (line, answer) in cases {
            assert_eq!(Answer::parse(line), answer, "{line}");
            assert_eq!(Answer::parse(&format!("{line}\n")), answer, "{line}");
            assert_eq!(answer.to_string(), line);
        }
        assert_eq!(
            Answer::parse("ok restart=vt next-session=term restart=mouse").restart_keys(),
            ["vt", "mouse"]
        );
        assert!(Answer::NotAllowed.restart_keys().is_empty());
    }

    // Each answer to `head active` reads into its parts and writes back
    // as the line that came; an answer of another form reads as the
    // control socket's other answers do.
    #[test]
    fn each_answer_to_head_active_reads_into_its_parts() {
        for (line, answer) in [
            ("ok", HeadAnswer::Ok),
            (
                "error no-such-head desk",
                HeadAnswer::NoSuchHead("desk".into()),
            ),
            ("error isolated", HeadAnswer::Isolated),
            ("error not-allowed", HeadAnswer::Other(Answer::NotAllowed)),
            (
                "error isolated now",
                HeadAnswer::Other(Answer::Other("error isolated now".into())),
            ),
            (
                "ok restart=vt",
                HeadAnswer::Other(Answer::Ok(vec![Wait::Restart("vt".into())])),
            ),
        ] {
            assert_eq!(HeadAnswer::parse(line), answer, "{line}");
            assert_eq!(HeadAnswer::parse(&format!("{line}\n")), answer, "{line}");
            assert_eq!(answer.to_string(), line);
        }
    }

    // The list of answers holds one line of each form this reader knows,
    // so a new answer that a reader does not say in words fails that
    // reader's test. Each answer's form is a number of its own here, and
    // the match has no catch-all, so a new answer does not build until it
    // has one.
    #[test]
    fn the_list_of_answers_holds_each_answer_once() {
        fn form(answer: &Answer) -> Option<u8> {
            Some(match answer {
                Answer::Ok(_) => 0,
                Answer::Kept => 1,
                Answer::Runs => 2,
                Answer::NotApplied(Reason::Invalid) => 3,
                Answer::NotApplied(Reason::Untrusted) => 4,
                Answer::NotApplied(Reason::Missing) => 5,
                Answer::NotApplied(Reason::ClosedPolicy) => 6,
                Answer::NotAllowed => 7,
                Answer::NoCandidate => 8,
                Answer::CandidateInvalid => 9,
                Answer::TrialRunning => 10,
                Answer::NoSupervisor => 11,
                Answer::NoSession => 12,
                Answer::ClosesPolicy => 13,
                Answer::Reverted => 14,
                Answer::TimedOut => 15,
                Answer::UnknownRequest => 16,
                Answer::NotApplied(Reason::Other(_)) | Answer::Other(_) => return None,
            })
        }
        let forms: Vec<Option<u8>> = ANSWERS
            .iter()
            .map(|line| {
                let answer = Answer::parse(line);
                assert_eq!(answer.to_string(), *line);
                form(&answer)
            })
            .collect();
        assert_eq!(forms, (0..=16).map(Some).collect::<Vec<_>>());
    }

    // A trial whose countdown ran out has an answer of its own, apart from
    // one a key sent back: the list of answers holds it, and it
    // reads as a code this reader knows, not as an answer kept as it came.
    #[test]
    fn a_trial_that_timed_out_has_an_answer_of_its_own() {
        let line = "error timed-out";
        assert!(ANSWERS.contains(&line), "the list holds {line}");
        let answer = Answer::parse(line);
        assert!(!matches!(answer, Answer::Other(_)), "{answer:?}");
        assert_ne!(answer, Answer::Reverted);
        assert_eq!(answer.to_string(), line);
    }

    // Each answer to `identify` reads into its parts and writes back as
    // the line that came; an answer of another form reads as the control
    // socket's other answers do.
    #[test]
    fn each_answer_to_identify_reads_into_its_parts() {
        for (line, answer) in [
            ("ok", IdentifyAnswer::Ok),
            ("error osd-off", IdentifyAnswer::OsdOff),
            (
                "error not-allowed",
                IdentifyAnswer::Other(Answer::NotAllowed),
            ),
            (
                "error unknown-request",
                IdentifyAnswer::Other(Answer::UnknownRequest),
            ),
            (
                "error osd-off now",
                IdentifyAnswer::Other(Answer::Other("error osd-off now".into())),
            ),
            (
                "ok restart=vt",
                IdentifyAnswer::Other(Answer::Ok(vec![Wait::Restart("vt".into())])),
            ),
        ] {
            assert_eq!(IdentifyAnswer::parse(line), answer, "{line}");
            assert_eq!(
                IdentifyAnswer::parse(&format!("{line}\n")),
                answer,
                "{line}"
            );
            assert_eq!(answer.to_string(), line);
        }
    }

    // Each request reads from its line, with or without the line's end,
    // and writes back as the same line; anything else is no request.
    #[test]
    fn each_request_reads_from_its_line_and_writes_back_as_it_came() {
        for (line, request) in [
            ("reload", Request::Reload),
            ("next-session", Request::NextSession),
            ("trial", Request::Trial),
            ("preview", Request::Preview(None)),
            (
                "preview desk 3",
                Request::Preview(Some(Session {
                    head: "desk".into(),
                    console: 3,
                })),
            ),
            ("installed", Request::Installed),
            ("identify", Request::Identify),
            ("head active desk", Request::HeadActive("desk".into())),
            ("head active Left-2", Request::HeadActive("Left-2".into())),
        ] {
            assert_eq!(Request::parse(line), Some(request.clone()), "{line}");
            assert_eq!(
                Request::parse(&format!("{line}\n")),
                Some(request.clone()),
                "{line}"
            );
            assert_eq!(request.to_string(), line);
        }
        let long = format!("head active {}", "x".repeat(HEAD_NAME_MAX + 1));
        for line in [
            "",
            "confirm",
            "trial now",
            "Trial",
            "revert",
            "installed\n\n",
            "kept",
            "identify now",
            "Identify",
            "head active",
            "head active ",
            "head active two words",
            "head  active desk",
            "head activedesk",
            "head active de\tsk",
            "preview desk",
            "preview desk 3 4",
            "preview desk -3",
            "preview desk x",
            "preview  desk 3",
            &long,
        ] {
            assert_eq!(Request::parse(line), None, "{line:?}");
        }
    }

    #[test]
    fn a_vt_s_socket_is_in_its_run_directory() {
        assert_eq!(
            socket_path(Path::new(crate::run::RUN_DIR), 2),
            Path::new("/run/vtium/tty2/control")
        );
    }
}
