//! The control socket's words, which vtium and vtium-config share: where
//! the socket of a VT is, the request that asks for a reload, and the
//! answer, read into its parts and written back as the line vtium sends.
//!
//! vtium listens on `/run/vtium/ttyN/control`, and the one request is
//! `reload`. The answer is one line of codes: `ok`, then an item
//! `next-session=KEY`, `restart=KEY` or `sessions-end=head:NAME` for each
//! change that waits; or `error` and a code, `not-applied` with its
//! reason, `not-allowed`, `trial-running` or `unknown-request`. A code is
//! never reused for another meaning once a release ships it, so a reader
//! keeps an item or an answer it does not know as it came, and says it
//! as it came. This module holds no socket: vtium serves the socket, and
//! vtium-config asks it, each with its own.
//!
//! References:
//! - ADR-1401 D12: the control socket, and answers that are codes.
//! - ADR-1406 D7: the answer to `reload`, its codes, and that a code keeps its meaning.

use std::fmt;
use std::path::{Path, PathBuf};

/// The control socket's file name in a VT's run directory.
pub const FILE: &str = "control";

/// The request that asks vtium to reload vtium.conf and the batch.
pub const RELOAD: &str = "reload";

/// The control socket of VT `vt` under `run`, the folder of the VTs' run
/// directories: `/run/vtium/ttyN/control` for [`crate::grant::RUN_DIR`].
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
    /// The file applied, and these changes wait.
    Ok(Vec<Wait>),
    /// The file did not apply, for this reason, and vtium keeps its
    /// running configuration.
    NotApplied(Reason),
    /// vtium takes no request from this user.
    NotAllowed,
    /// A trial of a configuration runs, so vtium did not reload.
    TrialRunning,
    /// vtium does not know the request.
    UnknownRequest,
    /// An answer this reader does not know, as it came.
    Other(String),
}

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
            (Some("error"), Some("not-allowed"), None, None) => Answer::NotAllowed,
            (Some("error"), Some("trial-running"), None, None) => Answer::TrialRunning,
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
            Answer::NotAllowed => f.write_str("error not-allowed"), // not on screen: a reply of the control socket's protocol, which vtium reload reads
            Answer::TrialRunning => f.write_str("error trial-running"), // not on screen: a reply of the control socket's protocol, which vtium reload reads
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
            ("error trial-running", Answer::TrialRunning),
            ("error unknown-request", Answer::UnknownRequest),
            ("busy", Answer::Other("busy".into())),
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

    #[test]
    fn a_vt_s_socket_is_in_its_run_directory() {
        assert_eq!(
            socket_path(Path::new(crate::grant::RUN_DIR), 2),
            Path::new("/run/vtium/tty2/control")
        );
    }
}
