//! The drawer's greeter session under logind, which a worker process of
//! vtium's own binary opens and leads for the broker.
//!
//! logind lets only a session's own account, or root, take control of the
//! session's VT and devices, so the drawer, which runs as the account
//! `vtium`, needs a logind session of that account. The broker has one
//! opened through PAM, with the PAM file `vtium`, whose `pam_systemd` line
//! registers it as a greeter's session on the VT, as a display manager
//! opens its greeter's session. The drawer then takes the session that
//! `XDG_SESSION_ID` names ([`super::start::Program::logind`]).
//!
//! `pam_systemd` makes the process that opens a session its leader, and
//! moves that process into the session's scope. Were that the broker, the
//! broker would leave its unit's control group, whatever stopped the
//! scope would stop the broker, and every login the broker started later
//! would land inside the greeter session. So the broker never opens the
//! session itself. It starts a worker, vtium's own binary with the word
//! [`WORD`] and the VT's number, which stays root, opens the session,
//! sends the session's environment back over a socket, and then waits.
//! When the broker closes the socket, or dies, the worker closes the
//! session and exits. The worker is the session's leader for as long as
//! the drawer runs, as a display manager's session worker is.
//!
//! References:
//! - ADR-1400 D4, "Seat mode under the split": the broker opens the
//!   drawer's greeter session through the PAM file `vtium`.
//! - ADR-1400 D3, the note of 2026-11-30 on where a login lands: the
//!   process that opens the session moves into its scope.

use std::ffi::OsString;
use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use rustix::event::{PollFd, PollFlags, Timespec};
use rustix::net::{AddressFamily, SocketFlags, SocketType, socketpair};
use vtium_platform::calloop::generic::Generic;
use vtium_platform::calloop::{Interest, Mode, PostAction};
use vtium_platform::event_loop::Loop;

use super::start::ACCOUNT;
use super::watch::FAILURE;
use super::words;

/// The word on the worker's command line, before the VT's number, that
/// tells vtium it runs as the worker that opens the greeter session.
pub const WORD: &str = "greeter-session";

/// The PAM file the session opens through, `/etc/pam.d/vtium`, which
/// gives the session the class `greeter`.
const SERVICE: &str = "vtium";

/// The first word of the worker's answer when the session opened, before
/// the session's variables.
const OPENED: &[u8] = b"opened";

/// The first word of the worker's answer when the session did not open,
/// before the reason.
const REFUSED: &[u8] = b"refused";

/// The longest answer the broker reads from the worker, and the most
/// variables it takes from it. `pam_systemd` sets a handful.
const ANSWER_MAX: usize = 16_384;
const VARS_MAX: usize = 64;

/// The drawer's greeter session, through the worker that leads it.
pub struct Greeter {
    child: Child,
    socket: OwnedFd,
    env: Vec<(OsString, OsString)>,
}

impl Greeter {
    /// Starts the worker on VT `vt` and waits at most `bound` for its
    /// answer. `arg0` is the worker's name in the process list, and
    /// `broker` the broker's environment, of which the worker keeps only
    /// `PATH`. Gives the open session, or why it did not open.
    pub fn open(
        arg0: &OsString,
        vt: u16,
        broker: &[(OsString, OsString)],
        bound: Duration,
    ) -> io::Result<Greeter> {
        let (ours, theirs) = socketpair(
            AddressFamily::UNIX,
            SocketType::SEQPACKET,
            SocketFlags::CLOEXEC,
            None,
        )?;
        // The worker runs as root and holds the session as long as the
        // drawer runs, so it inherits none of the broker's descriptors,
        // the pty masters among them.
        vtium_platform::cloexec_above_stdio()?;
        let mut command = Command::new("/proc/self/exe");
        command
            .arg0(arg0)
            .args([OsString::from(WORD), OsString::from(vt.to_string())])
            .env_clear()
            .envs(broker.iter().filter(|(k, _)| k == "PATH").cloned())
            .stdin(Stdio::from(theirs))
            .stdout(Stdio::null());
        let mut child = command.spawn()?;
        let answer = match answer(ours.as_fd(), bound) {
            Ok(answer) => answer,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        };
        match read_answer(&answer) {
            Ok(env) => Ok(Greeter {
                child,
                socket: ours,
                env,
            }),
            Err(why) => {
                drop(ours);
                reap(child, bound);
                Err(io::Error::other(why))
            }
        }
    }

    /// The session's environment, as `pam_getenvlist` gave it once the
    /// session opened.
    pub fn env(&self) -> &[(OsString, OsString)] {
        &self.env
    }

    /// The logind session's id, `XDG_SESSION_ID` in its environment.
    pub fn id(&self) -> Option<&str> {
        self.env
            .iter()
            .find(|(k, _)| k == "XDG_SESSION_ID")
            .and_then(|(_, v)| v.to_str())
    }

    /// The worker's process id, the session's leader.
    pub fn leader(&self) -> u32 {
        self.child.id()
    }

    /// Wakes `lp` once when the worker closes its end of the socket, as it
    /// does when it exits, so the broker's next turn finds it
    /// [`Greeter::ended`].
    pub fn watch<D: 'static>(&self, lp: &Loop<D>) -> io::Result<()> {
        let fd = self.socket.try_clone()?;
        lp.handle()
            .insert_source(
                Generic::new(fd, Interest::READ, Mode::Level),
                |_, _, _: &mut D| Ok(PostAction::Remove),
            )
            .map(drop)
            .map_err(|e| io::Error::other(e.error))
    }

    /// Whether the worker has ended, or closed its end of the socket, so
    /// the greeter session has closed or no longer has its leader. The
    /// worker sends nothing after its answer, so a readable socket means
    /// that its end closed.
    pub fn ended(&self) -> bool {
        let mut fds = [PollFd::new(&self.socket, PollFlags::IN)];
        let zero = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        rustix::event::poll(&mut fds, Some(&zero)).map_or(true, |n| n > 0)
    }

    /// Closes the session: the worker sees its socket close, closes the
    /// session and exits. Waits at most `bound` for it, then kills it.
    pub fn close(self, bound: Duration) {
        let Greeter { child, socket, .. } = self;
        drop(socket);
        reap(child, bound);
    }
}

/// Waits at most `bound` for the worker's answer on `socket`, and reads it.
fn answer(socket: std::os::fd::BorrowedFd<'_>, bound: Duration) -> io::Result<Vec<u8>> {
    let mut fds = [PollFd::new(&socket, PollFlags::IN)];
    let timeout = Timespec {
        tv_sec: i64::try_from(bound.as_secs()).unwrap_or(i64::MAX),
        tv_nsec: i64::from(bound.subsec_nanos()),
    };
    loop {
        match rustix::event::poll(&mut fds, Some(&timeout)) {
            Ok(0) => return Err(io::Error::other(words::GREETER_NO_ANSWER)),
            Ok(_) => break,
            Err(rustix::io::Errno::INTR) => {}
            Err(e) => return Err(e.into()),
        }
    }
    let mut buf = vec![0u8; ANSWER_MAX.saturating_add(1)];
    let n = loop {
        match rustix::io::read(socket, &mut buf) {
            Ok(n) => break n,
            Err(rustix::io::Errno::INTR) => {}
            Err(e) => return Err(e.into()),
        }
    };
    buf.truncate(n);
    Ok(buf)
}

/// The session's variables in the worker's answer `answer`, or why the
/// session did not open. An answer longer than [`ANSWER_MAX`], with more
/// than [`VARS_MAX`] variables, or with a variable that has no name, is
/// refused whole.
fn read_answer(answer: &[u8]) -> Result<Vec<(OsString, OsString)>, String> {
    let mut fields = answer.split(|&b| b == 0);
    let first = fields.next().unwrap_or_default();
    if answer.is_empty() {
        return Err(words::GREETER_NO_ANSWER.to_owned());
    }
    if answer.len() > ANSWER_MAX {
        return Err(words::GREETER_GARBLED.to_owned());
    }
    if first == REFUSED {
        let why: Vec<u8> = fields.next().unwrap_or_default().to_vec();
        return Err(words::greeter_refused(&String::from_utf8_lossy(&why)));
    }
    if first != OPENED {
        return Err(words::GREETER_GARBLED.to_owned());
    }
    let mut env = Vec::new();
    for field in fields.filter(|f| !f.is_empty()) {
        let Some(eq) = field.iter().position(|&b| b == b'=').filter(|&at| at > 0) else {
            return Err(words::GREETER_GARBLED.to_owned());
        };
        if env.len() >= VARS_MAX {
            return Err(words::GREETER_GARBLED.to_owned());
        }
        let (name, value) = field.split_at(eq);
        let value = value.get(1..).unwrap_or_default();
        env.push((
            OsString::from_vec(name.to_vec()),
            OsString::from_vec(value.to_vec()),
        ));
    }
    Ok(env)
}

/// The worker's answer for the session's variables `env`.
fn opened_answer(env: &[(OsString, OsString)]) -> Vec<u8> {
    let mut answer = OPENED.to_vec();
    for (name, value) in env {
        answer.push(0);
        answer.extend_from_slice(name.as_bytes());
        answer.push(b'=');
        answer.extend_from_slice(value.as_bytes());
    }
    answer
}

/// The worker's answer for a session that did not open, because `why`.
fn refused_answer(why: &str) -> Vec<u8> {
    let mut answer = REFUSED.to_vec();
    answer.push(0);
    answer.extend(why.bytes().filter(|&b| b != 0));
    answer
}

/// Waits at most `bound` for `child` to exit, then kills it.
fn reap(mut child: Child, bound: Duration) {
    let pid = rustix::process::Pid::from_child(&child);
    if let Ok(pidfd) = rustix::process::pidfd_open(pid, rustix::process::PidfdFlags::empty()) {
        let mut fds = [PollFd::new(&pidfd, PollFlags::IN)];
        let timeout = Timespec {
            tv_sec: i64::try_from(bound.as_secs()).unwrap_or(i64::MAX),
            tv_nsec: i64::from(bound.subsec_nanos()),
        };
        while let Err(rustix::io::Errno::INTR) = rustix::event::poll(&mut fds, Some(&timeout)) {}
    }
    if !matches!(child.try_wait(), Ok(Some(_))) {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// When vtium runs as the worker, its whole run: opens the greeter
/// session of the account `vtium` on the VT that `args` names after
/// [`WORD`], answers the broker on standard input, holds the session
/// until the broker closes its end, and gives the exit status. Any other
/// run returns `None`.
pub fn worker(args: &[OsString]) -> Option<u8> {
    if args.first().is_none_or(|a| a != WORD) {
        return None;
    }
    let vt = args
        .get(1)
        .and_then(|n| n.to_str())
        .and_then(|n| n.parse::<u32>().ok())
        .filter(|&n| (1..=u32::from(super::protocol::VT_MAX)).contains(&n));
    let socket = std::io::stdin().as_fd().try_clone_to_owned();
    let (Some(vt), Ok(socket)) = (vt, socket) else {
        log::error!(target: "broker", "{}", words::GREETER_NO_VT);
        return Some(FAILURE);
    };
    // A session of its own, so that no hangup of the VT or signal for the
    // broker's process group reaches the session's leader.
    if let Err(e) = rustix::process::setsid() {
        log::debug!(target: "broker", "vtium's greeter worker stays in the broker's session: {e}");
    }
    let session = match vtium_platform::pam::open(SERVICE, ACCOUNT, vt, &[]) {
        Ok(session) => session,
        Err(e) => {
            let _ = send(&socket, &refused_answer(&e.to_string()));
            return Some(FAILURE);
        }
    };
    if let Err(e) = send(&socket, &opened_answer(session.env())) {
        log::warn!(target: "broker", "vtium's greeter worker cannot answer vtium's root process: {e}");
    } else {
        // The broker sends nothing; a read returns once its end closes.
        let mut byte = [0u8; 1];
        loop {
            match rustix::io::read(&socket, &mut byte) {
                Ok(0) => break,
                Ok(_) | Err(rustix::io::Errno::INTR) => {}
                Err(_) => break,
            }
        }
    }
    match session.close() {
        Ok(()) => Some(0),
        Err(e) => {
            log::warn!(target: "broker", "vtium's greeter worker cannot close the session: {e}");
            Some(FAILURE)
        }
    }
}

/// Sends `answer` as one message.
fn send(socket: &OwnedFd, answer: &[u8]) -> io::Result<()> {
    loop {
        match rustix::io::write(socket, answer) {
            Ok(_) => return Ok(()),
            Err(rustix::io::Errno::INTR) => {}
            Err(e) => return Err(e.into()),
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]
mod tests {
    use super::*;

    fn env(list: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        list.iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect()
    }

    /// The session's variables cross from the worker to the broker as
    /// they were, a value with `=` in it included.
    #[test]
    fn the_sessions_variables_cross_whole() {
        let sent = env(&[
            ("XDG_SESSION_ID", "c4"),
            ("XDG_SEAT", "seat0"),
            ("XDG_VTNR", "3"),
            ("ODD", "a=b"),
            ("EMPTY", ""),
        ]);
        assert_eq!(read_answer(&opened_answer(&sent)), Ok(sent));
        assert_eq!(read_answer(&opened_answer(&[])), Ok(Vec::new()));
    }

    /// A refusal carries the worker's reason, and anything the broker
    /// cannot read is refused whole: no answer, another first word, a
    /// variable without a name, too many variables or too long an answer.
    #[test]
    fn a_refusal_or_a_garbled_answer_opens_no_session() {
        let refused = read_answer(&refused_answer("pam_open_session failed")).unwrap_err();
        assert!(refused.contains("pam_open_session failed"), "{refused}");
        assert_eq!(read_answer(b""), Err(words::GREETER_NO_ANSWER.to_owned()));
        let garbled = Err(words::GREETER_GARBLED.to_owned());
        assert_eq!(read_answer(b"opened\0=c4"), garbled);
        assert_eq!(read_answer(b"opened\0NOVALUE"), garbled);
        assert_eq!(read_answer(b"open\0XDG_SESSION_ID=c4"), garbled);
        let many: Vec<(OsString, OsString)> = (0..=VARS_MAX)
            .map(|i| (format!("V{i}").into(), "x".into()))
            .collect();
        assert_eq!(read_answer(&opened_answer(&many)), garbled);
        let long = env(&[("V", &"x".repeat(ANSWER_MAX))]);
        assert_eq!(read_answer(&opened_answer(&long)), garbled);
    }

    /// Any run other than the worker's is left to the rest of vtium, and
    /// a worker given no VT fails before it opens anything.
    #[test]
    fn only_the_workers_word_runs_the_worker() {
        assert_eq!(worker(&[]), None);
        assert_eq!(worker(&["drawer".into(), "3".into()]), None);
        assert_eq!(worker(&[WORD.into()]), Some(FAILURE));
        assert_eq!(worker(&[WORD.into(), "0".into()]), Some(FAILURE));
        assert_eq!(worker(&[WORD.into(), "tty3".into()]), Some(FAILURE));
    }

    /// The broker reads the answer of a stand-in worker, a shell whose
    /// standard input is the worker's end of the socket and that waits for
    /// the broker's end to close: the greeter has the session's variables,
    /// has not ended while the shell waits, and ends the shell at its
    /// close. A stand-in that answers nothing in time gets no greeter.
    #[test]
    fn the_broker_reads_the_workers_answer_and_ends_it() {
        let (ours, theirs) = socketpair(
            AddressFamily::UNIX,
            SocketType::SEQPACKET,
            SocketFlags::CLOEXEC,
            None,
        )
        .unwrap();
        let writer = theirs.try_clone().unwrap();
        let child = Command::new("/bin/sh")
            .args(["-c", "read -r line"])
            .stdin(Stdio::from(theirs))
            .spawn()
            .unwrap();
        send(
            &writer,
            &opened_answer(&env(&[("XDG_SESSION_ID", "c7"), ("XDG_VTNR", "3")])),
        )
        .unwrap();
        drop(writer);
        let got = answer(ours.as_fd(), Duration::from_secs(10)).unwrap();
        let greeter = Greeter {
            env: read_answer(&got).unwrap(),
            child,
            socket: ours,
        };
        assert_eq!(greeter.id(), Some("c7"));
        assert_eq!(
            greeter.env(),
            env(&[("XDG_SESSION_ID", "c7"), ("XDG_VTNR", "3")])
        );
        assert!(!greeter.ended(), "the stand-in still holds its end");
        let leader = greeter.leader();
        greeter.close(Duration::from_secs(10));
        assert!(
            !std::path::Path::new(&format!("/proc/{leader}")).exists(),
            "the stand-in ended and was reaped"
        );

        let (ours, theirs) = socketpair(
            AddressFamily::UNIX,
            SocketType::SEQPACKET,
            SocketFlags::CLOEXEC,
            None,
        )
        .unwrap();
        let _held = theirs;
        let e = answer(ours.as_fd(), Duration::from_millis(50)).unwrap_err();
        assert_eq!(e.to_string(), words::GREETER_NO_ANSWER);
    }

    /// A greeter whose worker closed its end has ended.
    #[test]
    fn a_greeter_whose_worker_closed_its_end_has_ended() {
        let (ours, theirs) = socketpair(
            AddressFamily::UNIX,
            SocketType::SEQPACKET,
            SocketFlags::CLOEXEC,
            None,
        )
        .unwrap();
        let greeter = Greeter {
            env: Vec::new(),
            child: Command::new("/bin/true").spawn().unwrap(),
            socket: ours,
        };
        assert!(!greeter.ended());
        drop(theirs);
        assert!(greeter.ended());
        greeter.close(Duration::from_secs(10));
    }
}
