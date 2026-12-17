//! The control socket, through which a person or a tool asks a running
//! vtium to reload its configuration or to try a new one, and `vtium
//! reload`, which asks for a reload.
//!
//! vtium listens on `/run/vtium/ttyN/control`, a Unix socket of the
//! `SOCK_SEQPACKET` kind, so each request and each answer is one packet
//! holding one short line of text. Any local process can connect, and
//! vtium checks who each one is by the credentials the kernel recorded at
//! the connection (`SO_PEERCRED`). vtium takes a request from root, from
//! the user it runs as, and from a user logged in on one of its consoles:
//! a user who owns a process whose controlling terminal is one of those
//! consoles' ptys. Everyone else gets `error not-allowed`, whatever they
//! asked for. `trial` and `preview` are narrower: vtium takes them from
//! root alone.
//!
//! `reload` reloads between two turns of its loop and answers on the same
//! connection once the reload has applied: `ok`, with an item
//! `next-session=KEY` or `restart=KEY` for each changed key that waits, or
//! `error not-applied` and why the file did not apply. `trial` and
//! `preview` try the candidate that root staged in the VT's `trial/`, and
//! vtium holds their connection while the trial runs, answers on it
//! again, and goes back when it closes too early (`app/conf_trial.rs`).
//! `installed` is a line of a
//! trial's connection, and no request of its own. A request vtium does
//! not know, or one that is not a short line of text, gets `error
//! unknown-request`, and vtium goes on serving. The answers are fixed
//! codes, never sentences, so a tool can read them and say them in a
//! person's language; `vtium reload` says them in English.
//!
//! The console that holds the session listens: vtium itself in one
//! process, and under the privilege split the root process, which runs as
//! root and serves every request as vtium in one process does. A vtium
//! that runs as an ordinary user has no run directory under `/run/vtium`, so it does not
//! listen, and SIGHUP is its only trigger. A crashed vtium leaves its
//! socket behind, and the vtium that starts next on that VT replaces it,
//! unless a vtium still answers there.
//!
//! References:
//! - ADR-1401 D12: the control socket, who may use it, `trial` and `preview` from root alone, the trial's connection, and answers that are codes.
//! - ADR-1406 D1: the request `reload` and `vtium reload --vt N`; the unit carries no `ExecReload=` (see ADR-1406 D1's note of 2026-12-01).
//! - ADR-1406 D7: who may ask for a reload, and the answer's codes.
//! - ADR-1406 D8: which process listens under the privilege split.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::OsString;
use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use rustix::io::Errno;
use rustix::net::{
    AddressFamily, RecvFlags, SendFlags, SocketAddrUnix, SocketFlags, SocketType, accept_with,
    bind, connect, listen, recv, send, socket_with, sockopt,
};
use vtium_platform::calloop::generic::Generic;
use vtium_platform::calloop::{Interest, LoopHandle, Mode, PostAction, RegistrationToken};
pub use vtium_settings::control::Request;
use vtium_settings::control::{Answer, Reason, Wait};

use crate::app::reload::{Refused, Reloaded, Waits};
use crate::notice::words::blank as option_words;

pub mod head;
pub mod identify;
pub mod words;

/// `vtium reload`'s usage as one text, the lines of [`words::USAGE`].
pub(crate) const USAGE: &str = crate::joined!(words::USAGE);

/// The subcommand's word, `vtium reload`.
pub const WORD: &str = "reload";

/// The longest request vtium reads: a word, or `head active` and a head's
/// name, so a longer packet is no request vtium knows.
const REQUEST_MAX: usize = 128;

/// The longest answer `vtium reload` reads: `ok` and an item for each key
/// of vtium's key table, with room to spare.
const ANSWER_MAX: usize = 16 * 1024;

/// The most connections that vtium holds while they have sent no request.
/// A connection past it pushes out the one that has waited longest, so a
/// process that connects and never asks cannot keep others out.
const SILENT_MAX: usize = 16;

/// How long `vtium reload`, `vtium head active` and `vtium identify` wait
/// for the answer. A reload answers as soon as it has applied, which
/// takes well under a second; the bound only ends a wait on a vtium that
/// has stopped answering, and it stays below systemd's default 90 s for
/// `ExecReload=`.
pub(crate) const ANSWER_WAIT: Duration = Duration::from_secs(60);

/// The control socket in the run directory of VT `vt` under `dir`,
/// `/run/vtium/ttyN/control`.
pub fn socket_path(dir: &Path, vt: u16) -> PathBuf {
    vtium_settings::control::socket_path(dir, vt)
}

fn seqpacket(flags: SocketFlags) -> io::Result<OwnedFd> {
    Ok(socket_with(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        flags,
        None,
    )?)
}

/// Binds the control socket at `path` and listens on it. A socket that a
/// crashed vtium left there is replaced: the new one is bound under a name
/// of its own beside it and renamed over it, so `path` never stands empty
/// and nothing else that stood there survives. A socket where a vtium
/// still answers is kept, and the bind fails, since two vtiums on one VT
/// would fight over it anyway. The socket's file lets everyone connect,
/// because vtium checks each connection's credentials itself.
pub fn bind_at(path: &Path) -> io::Result<OwnedFd> {
    let probe = seqpacket(SocketFlags::CLOEXEC)?;
    if connect(&probe, &SocketAddrUnix::new(path)?).is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AddrInUse,
            words::ANSWERS_THERE_ALREADY,
        ));
    }
    let name = format!(
        ".{}.{}",
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        std::process::id()
    );
    let fresh = path.with_file_name(name);
    match std::fs::remove_file(&fresh) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let socket = seqpacket(SocketFlags::CLOEXEC | SocketFlags::NONBLOCK)?;
    bind(&socket, &SocketAddrUnix::new(&fresh)?)?;
    let placed = rustix::fs::chmod(&fresh, rustix::fs::Mode::from_raw_mode(0o666))
        .map_err(io::Error::from)
        .and_then(|()| Ok(listen(&socket, 16)?))
        .and_then(|()| std::fs::rename(&fresh, path));
    if let Err(e) = placed {
        let _ = std::fs::remove_file(&fresh);
        return Err(e);
    }
    Ok(socket)
}

/// The control socket of a vtium that runs as root on VT `vt`, in the VT's
/// run directory under `dir`, which it makes when it is not there. A
/// vtium that runs as another user has no run directory under
/// `/run/vtium` and listens on nothing. A socket that cannot be bound is
/// logged, and vtium runs on without it.
pub fn bind_for(dir: &Path, vt: u16) -> Option<OwnedFd> {
    if !rustix::process::geteuid().is_root() {
        log::debug!("vtium runs as an ordinary user, so it has no control socket");
        return None;
    }
    let path = socket_path(dir, vt);
    let bound = path
        .parent()
        .map_or(Ok(()), crate::survive::hold::run_dir)
        .and_then(|()| bind_at(&path));
    match bound {
        Ok(socket) => Some(socket),
        Err(e) => {
            log::warn!("{}", words::not_listening(&path.display().to_string(), &e));
            None
        }
    }
}

/// The request a packet of `bytes` holds: its text, with a line's end
/// allowed after it. `None` for anything else.
fn request_of(bytes: &[u8]) -> Option<Request> {
    Request::parse(std::str::from_utf8(bytes).ok()?)
}

/// Who may ask vtium for anything: root, the user vtium runs as, and a
/// user logged in on one of its consoles; and who may ask for a trial:
/// root alone.
pub struct Who {
    /// The user vtium runs as.
    me: u32,
    /// Where the processes are listed, `/proc`.
    proc: PathBuf,
    /// The user who counts as root: root, or a test's user.
    root: u32,
}

impl Who {
    /// Who may ask the vtium of this process.
    pub fn here() -> Who {
        Who {
            me: rustix::process::geteuid().as_raw(),
            proc: PathBuf::from("/proc"),
            root: 0,
        }
    }

    /// Who may ask a vtium that runs as `me`, its processes listed under
    /// `proc`, for a test that stands in for another user or a list of
    /// processes.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn with(me: u32, proc: &Path) -> Who {
        Who {
            me,
            proc: proc.to_owned(),
            root: 0,
        }
    }

    /// The same, with `uid` counted as root as well, for a test that
    /// stands in for root.
    #[cfg(any(test, feature = "test-hooks"))]
    #[must_use]
    pub fn root_is(self, uid: u32) -> Who {
        Who { root: uid, ..self }
    }

    /// Whether `uid` may ask, where `consoles` lists the numbers of the
    /// consoles' ptys, `/dev/pts/N`.
    pub fn allows(&self, uid: u32, consoles: &[u32]) -> bool {
        self.is_root(uid) || uid == self.me || on_a_console(&self.proc, uid, consoles)
    }

    /// Whether `uid` is root, who alone may ask for a trial or a preview.
    pub fn is_root(&self, uid: u32) -> bool {
        uid == 0 || uid == self.root
    }
}

/// Whether `uid` owns a process, listed under `proc`, whose controlling
/// terminal is one of the ptys numbered in `consoles`. A process's owner
/// is its real user, which a program it runs with another effective user
/// keeps.
fn on_a_console(proc: &Path, uid: u32, consoles: &[u32]) -> bool {
    if consoles.is_empty() {
        return false;
    }
    let Ok(entries) = std::fs::read_dir(proc) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let dir = entry.path();
        let pid = entry.file_name();
        if pid
            .to_str()
            .is_none_or(|p| !p.bytes().all(|b| b.is_ascii_digit()))
        {
            return false;
        }
        // The cheap test first: only a process on a console is worth its
        // owner's lookup.
        std::fs::read_to_string(dir.join("stat"))
            .ok()
            .and_then(|stat| controlling_pts(&stat))
            .is_some_and(|pts| consoles.contains(&pts))
            && real_uid(&dir) == Some(uid)
    })
}

/// The kernel's major number of the ptys' slaves, `/dev/pts/N`, whose
/// minor number is N (UNIX98_PTY_SLAVE_MAJOR; devpts makes each slave's
/// node so).
const PTS_MAJOR: u32 = 136;

/// The number N of the pty `/dev/pts/N` that is the controlling terminal
/// in a process's `stat` line, as proc_pid_stat(5) gives it: its seventh
/// field, `tty_nr`, after the command's name in parentheses, which may
/// itself hold spaces and parentheses. The kernel packs the device's minor
/// number into bits 0 to 7 and 20 to 31 of `tty_nr`, and its major number
/// into bits 8 to 19. `None` for a process with no controlling terminal,
/// or one that is not a pty.
fn controlling_pts(stat: &str) -> Option<u32> {
    let (_, after) = stat.rsplit_once(')')?;
    // state, ppid, pgrp, session, tty_nr
    let tty: u32 = after
        .split_whitespace()
        .nth(4)?
        .parse::<i64>()
        .ok()?
        .try_into()
        .ok()?;
    let major = (tty >> 8) & 0xfff;
    let minor = (tty & 0xff) | ((tty >> 12) & 0xfff00);
    (major == PTS_MAJOR).then_some(minor)
}

/// The real user of the process whose directory under `/proc` is `dir`,
/// from the `Uid:` line of its `status`.
pub(crate) fn real_uid(dir: &Path) -> Option<u32> {
    let status = std::fs::read_to_string(dir.join("status")).ok()?;
    status
        .lines()
        .find_map(|l| l.strip_prefix("Uid:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// The number N of the pty `/dev/pts/N` behind the master `master`.
pub fn pts_number(master: BorrowedFd<'_>) -> Option<u32> {
    let name = rustix::pty::ptsname(master, Vec::new()).ok()?;
    name.to_str().ok()?.strip_prefix("/dev/pts/")?.parse().ok()
}

/// A connection that asked for something, which waits for its answer.
#[derive(Debug)]
pub struct Asked {
    conn: OwnedFd,
}

impl Asked {
    /// The request that came on `conn`, for the drawing process under the
    /// privilege split, which serves a trial over a connection of its own
    /// whose other end stands for the root process's connection.
    #[cfg(feature = "split")]
    pub(crate) fn on(conn: OwnedFd) -> Asked {
        Asked { conn }
    }

    /// Sends `line`, the answer, and closes the connection. A peer that has
    /// gone gets nothing, and that is no error of vtium's.
    pub fn answer(self, line: &str) {
        say(self.conn.as_fd(), line);
    }
}

/// What came on a connection vtium holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// A line, with the request it holds where vtium knows it.
    Line(Option<Request>),
    /// The peer closed the connection, or it failed.
    Closed,
}

/// A connection vtium holds after its request: a trial's or a preview's,
/// on which vtium answers again later, and whose close it watches in the
/// loop. Dropping it closes the connection.
pub struct Held<D: 'static> {
    conn: OwnedFd,
    heard: Rc<RefCell<Vec<Heard>>>,
    source: Option<(LoopHandle<'static, D>, RegistrationToken)>,
}

impl<D: 'static> Held<D> {
    /// Holds the connection of `asked` and watches it in the loop behind
    /// `handle`. A connection the loop cannot watch reads as closed at
    /// once, so a trial never runs on a connection whose close vtium
    /// would miss.
    pub fn watch(asked: Asked, handle: &LoopHandle<'static, D>) -> Held<D> {
        let conn = asked.conn;
        let heard = Rc::new(RefCell::new(Vec::new()));
        let theirs = Rc::clone(&heard);
        let watched = conn
            .try_clone()
            .map_err(|e| e.to_string())
            .and_then(|watched| {
                handle
                    .insert_source(
                        Generic::new(watched, Interest::READ, Mode::Level),
                        move |_, watched, _: &mut D| {
                            let got = match read(watched.as_fd()) {
                                Read::Nothing => return Ok(PostAction::Continue),
                                Read::Request(request) => Heard::Line(request),
                                Read::Closed => Heard::Closed,
                            };
                            let closed = got == Heard::Closed;
                            theirs.borrow_mut().push(got);
                            Ok(if closed {
                                PostAction::Remove
                            } else {
                                PostAction::Continue
                            })
                        },
                    )
                    .map_err(|e| e.error.to_string())
            });
        let source = match watched {
            Ok(token) => Some((handle.clone(), token)),
            Err(e) => {
                log::debug!("vtium cannot watch a trial's connection on its control socket: {e}");
                heard.borrow_mut().push(Heard::Closed);
                None
            }
        };
        Held {
            conn,
            heard,
            source,
        }
    }

    /// Sends `line` on the connection.
    pub fn say(&self, line: &str) {
        say(self.conn.as_fd(), line);
    }

    /// What came since the last call, in order.
    pub fn heard(&self) -> Vec<Heard> {
        std::mem::take(&mut *self.heard.borrow_mut())
    }
}

impl<D: 'static> Drop for Held<D> {
    fn drop(&mut self) {
        if let Some((handle, token)) = self.source.take() {
            handle.remove(token);
        }
    }
}

/// Sends `line` on `conn` without waiting, as one packet.
fn say(conn: BorrowedFd<'_>, line: &str) {
    if let Err(e) = send(
        conn,
        line.as_bytes(),
        SendFlags::NOSIGNAL | SendFlags::DONTWAIT,
    ) {
        log::debug!("vtium cannot answer a request on its control socket: {e}");
    }
}

/// A connection whose request has come, with its peer's user.
struct Came {
    conn: OwnedFd,
    uid: u32,
    request: Option<Request>,
}

/// What the loop's sources hand the listener between two turns: the
/// requests that came, and the connections that have sent nothing yet,
/// oldest first, each with its number and its place in the loop.
#[derive(Default)]
struct Shared {
    came: Vec<Came>,
    silent: VecDeque<(u64, RegistrationToken)>,
    next: u64,
}

/// The control socket in a loop: it takes connections and their requests
/// as they come, and [`Listener::requests`] takes what came at the end of
/// a turn. vtium never removes the socket's file, because the vtium that
/// starts next on the VT may already have put its own in that place.
pub struct Listener {
    shared: Rc<RefCell<Shared>>,
}

impl Listener {
    /// Listens on `socket`, which [`bind_at`] gave, in the loop behind
    /// `handle`.
    pub fn watch<D: 'static>(
        socket: OwnedFd,
        handle: &LoopHandle<'static, D>,
    ) -> io::Result<Listener> {
        let shared = Rc::new(RefCell::new(Shared::default()));
        let (theirs, loops) = (Rc::clone(&shared), handle.clone());
        handle
            .insert_source(
                Generic::new(socket, Interest::READ, Mode::Level),
                move |_, socket, _: &mut D| {
                    accept_all(socket.as_fd(), &theirs, &loops);
                    Ok(PostAction::Continue)
                },
            )
            .map_err(|e| e.error)?;
        Ok(Listener { shared })
    }

    /// Takes the requests that came since the last call. Each one from
    /// someone [`Who`] refuses gets `error not-allowed`, and so does a
    /// trial or a preview from anyone but root. Each one vtium does not
    /// know gets `error unknown-request`, as does `installed`, which is a
    /// line of a trial's connection and no request of its own. These are
    /// answered at once; the others are returned, each to be answered
    /// once it is done. `consoles` lists the numbers of the consoles'
    /// ptys.
    pub fn requests(&self, who: &Who, consoles: &[u32]) -> Vec<(Request, Asked)> {
        let came = std::mem::take(&mut self.shared.borrow_mut().came);
        let mut asked = Vec::new();
        for c in came {
            if !who.allows(c.uid, consoles) {
                log::info!(
                    "vtium refuses a request on its control socket from user {}, who is neither root, its own user nor logged in on one of its consoles",
                    c.uid
                );
                say(c.conn.as_fd(), &Answer::NotAllowed.to_string());
                continue;
            }
            match c.request {
                Some(Request::Trial | Request::Preview(_)) if !who.is_root(c.uid) => {
                    log::info!(
                        "vtium refuses a trial on its control socket from user {}, since it takes a trial from root alone",
                        c.uid
                    );
                    say(c.conn.as_fd(), &Answer::NotAllowed.to_string());
                }
                Some(Request::Installed) | None => {
                    say(c.conn.as_fd(), &Answer::UnknownRequest.to_string())
                }
                Some(request) => asked.push((request, Asked { conn: c.conn })),
            }
        }
        asked
    }
}

/// Takes every connection that waits on `socket`, reading the request of
/// each that has sent one, and watching the others in the loop behind
/// `handle` until they send one or close.
fn accept_all<D: 'static>(
    socket: BorrowedFd<'_>,
    shared: &Rc<RefCell<Shared>>,
    handle: &LoopHandle<'static, D>,
) {
    loop {
        let conn = match accept_with(socket, SocketFlags::CLOEXEC | SocketFlags::NONBLOCK) {
            Ok(conn) => conn,
            Err(Errno::INTR | Errno::CONNABORTED) => continue,
            Err(Errno::AGAIN) => return,
            Err(e) => {
                log::debug!("vtium cannot take a connection on its control socket: {e}");
                return;
            }
        };
        // The kernel records the peer's credentials at its connect, so a
        // socket passed on to another process speaks as the one that
        // connected.
        let Ok(uid) = sockopt::socket_peercred(&conn).map(|c| c.uid.as_raw()) else {
            continue;
        };
        match read(conn.as_fd()) {
            Read::Request(request) => shared.borrow_mut().came.push(Came { conn, uid, request }),
            Read::Closed => {}
            Read::Nothing => wait_for_request(conn, uid, shared, handle),
        }
    }
}

/// What a connection holds.
enum Read {
    /// A packet, with the request it holds, if it is one vtium knows.
    Request(Option<Request>),
    /// Nothing yet.
    Nothing,
    /// The peer closed the connection, or it failed.
    Closed,
}

/// Reads the packet that waits on `conn`, without waiting. Where the read
/// reports the end, it reads again, so that a request waiting in front of
/// the end is not lost; [`past_the_end`] says why.
fn read(conn: BorrowedFd<'_>) -> Read {
    let mut bytes = [0_u8; REQUEST_MAX];
    loop {
        let got = past_the_end(&mut || {
            recv(conn, &mut bytes, RecvFlags::DONTWAIT | RecvFlags::TRUNC).map(|(_, full)| full)
        });
        return match got.map(|full| (full.min(REQUEST_MAX), full)) {
            // An empty packet reads as the peer's close.
            Ok((_, 0)) => Read::Closed,
            Ok((got, full)) if got == full => Read::Request(bytes.get(..got).and_then(request_of)),
            Ok(_) => Read::Request(None),
            Err(Errno::INTR) => continue,
            Err(Errno::AGAIN) => Read::Nothing,
            Err(_) => Read::Closed,
        };
    }
}

/// What the reads of a connection find, where `recv` makes one read and
/// gives the length of the packet it read, 0 at the end: the first
/// read's result, unless that read reported the end of the connection
/// while a packet still waited in front of the end.
///
/// Linux can report the end too soon. A read that does not wait checks in
/// turn for an error that the peer's close left, for a waiting packet, and
/// whether the peer has closed. The peer can send its last packet and
/// close between those checks, as a client that sends its request and
/// closes without waiting for the answer does, and the read then reports
/// the end with the packet still waiting. Where the peer closed with
/// packets of vtium's unread, its close also leaves a reset error, which
/// one read reports once, in front of any waiting packet. The end is
/// final, since the peer can send nothing after it, so the reads after it
/// see everything the peer sent: after an end, a second read finds the
/// waiting packet, and where that read reports the reset instead, a third
/// read finds it. Where they find no packet, the first read's end stands.
fn past_the_end(recv: &mut dyn FnMut() -> rustix::io::Result<usize>) -> rustix::io::Result<usize> {
    let first = recv();
    if !matches!(first, Ok(0) | Err(Errno::CONNRESET)) {
        return first;
    }
    let mut again = recv();
    if again == Err(Errno::CONNRESET) {
        again = recv();
    }
    match again {
        Ok(full) if full > 0 => again,
        _ => first,
    }
}

/// Watches `conn`, from user `uid`, in the loop behind `handle` until its
/// request comes or it closes. When [`SILENT_MAX`] connections wait so
/// already, the one that has waited longest is closed.
fn wait_for_request<D: 'static>(
    conn: OwnedFd,
    uid: u32,
    shared: &Rc<RefCell<Shared>>,
    handle: &LoopHandle<'static, D>,
) {
    let Ok(watched) = conn.try_clone() else {
        return;
    };
    let id = {
        let mut s = shared.borrow_mut();
        if s.silent.len() >= SILENT_MAX
            && let Some((_, oldest)) = s.silent.pop_front()
        {
            handle.remove(oldest);
        }
        let id = s.next;
        s.next = s.next.wrapping_add(1);
        id
    };
    let theirs = Rc::clone(shared);
    let mut conn = Some(conn);
    let token = handle.insert_source(
        Generic::new(watched, Interest::READ, Mode::Level),
        move |_, _, _: &mut D| {
            let request = match conn.as_ref().map(|c| read(c.as_fd())) {
                Some(Read::Nothing) => return Ok(PostAction::Continue),
                Some(Read::Request(request)) => Some(request),
                Some(Read::Closed) | None => None,
            };
            let mut s = theirs.borrow_mut();
            s.silent.retain(|(n, _)| *n != id);
            if let (Some(request), Some(conn)) = (request, conn.take()) {
                s.came.push(Came { conn, uid, request });
            }
            Ok(PostAction::Remove)
        },
    );
    match token {
        Ok(token) => shared.borrow_mut().silent.push_back((id, token)),
        Err(e) => log::debug!(
            "vtium cannot wait for a request on its control socket: {}",
            e.error
        ),
    }
}

/// The answer to a reload request that `reloaded` gives: `ok`, followed
/// by `next-session=KEY` for each changed key that waits for each
/// console's next session, then `restart=KEY` for each that waits for a
/// restart, then `sessions-end=head:NAME` for each head kept for its
/// sessions, or `error not-applied` and the reason's code.
///
/// References:
/// - ADR-1406 D7: the answer and its codes.
pub fn answer(reloaded: &Reloaded) -> String {
    match reloaded {
        Ok(waiting) => {
            let mut waits = Vec::new();
            for when in [Waits::NextSession, Waits::Restart, Waits::SessionsEnd] {
                for (_, what) in waiting.iter().filter(|(w, _)| *w == when) {
                    waits.push(match when {
                        Waits::NextSession => Wait::NextSession(what.clone()),
                        Waits::Restart => Wait::Restart(what.clone()),
                        Waits::SessionsEnd => Wait::SessionsEnd(what.clone()),
                    });
                }
            }
            Answer::Ok(waits)
        }
        Err(why) => Answer::NotApplied(match why {
            Refused::Invalid => Reason::Invalid,
            Refused::Untrusted => Reason::Untrusted,
            Refused::Missing => Reason::Missing,
            Refused::ClosedPolicy => Reason::ClosedPolicy,
        }),
    }
    .to_string()
}

/// The answer `answer` of the vtium on VT `vt` in sentences, one a line,
/// and whether it says that the file applied.
pub fn said(vt: u16, answer: &str) -> (String, bool) {
    let line = match Answer::parse(answer) {
        Answer::Ok(waits) => {
            let mut lines = vec![words::reloaded(vt)];
            lines.extend(waits.iter().map(|wait| match wait {
                Wait::NextSession(key) => words::waits_for_next_session(key),
                Wait::Restart(key) => words::waits_for_restart(key),
                Wait::SessionsEnd(head) => words::waits_for_sessions_end(head),
                Wait::Other(item) => words::also_said(item),
            }));
            return (lines.join("\n"), true);
        }
        Answer::NotAllowed => words::not_allowed(vt),
        Answer::NotApplied(Reason::Invalid) => words::invalid(vt),
        Answer::NotApplied(Reason::Untrusted) => words::untrusted(vt),
        Answer::NotApplied(Reason::Missing) => words::missing(vt),
        Answer::NotApplied(Reason::ClosedPolicy) => words::closed_policy(vt),
        Answer::Kept => words::kept(vt),
        Answer::Runs => words::runs(vt),
        Answer::NoCandidate => words::no_candidate(vt),
        Answer::CandidateInvalid => words::candidate_invalid(vt),
        Answer::TrialRunning => words::trial_running(vt),
        Answer::NoSupervisor => words::no_supervisor(vt),
        Answer::NoSession => words::no_session(vt),
        Answer::ClosesPolicy => words::closes_policy(vt),
        Answer::Reverted => words::reverted(vt),
        Answer::TimedOut => words::timed_out(vt),
        Answer::UnknownRequest => words::unknown_request(vt),
        Answer::NotApplied(Reason::Other(_)) | Answer::Other(_) => words::answered(vt, answer),
    };
    (line, false)
}

/// Why `vtium reload` has no answer.
#[derive(Debug)]
pub enum Unanswered {
    /// Nothing listens at the socket's path.
    NoSocket,
    /// The socket cannot be reached, for this reason.
    Unreachable(io::Error),
    /// The vtium there closed the connection without an answer, as it
    /// does when it ends before the reload has applied.
    Closed,
    /// The vtium there did not answer in time.
    Late,
}

/// Sends `request` to the vtium whose control socket is at `path`, and
/// waits at most `wait` for its answer, which it returns as the line it
/// sent.
pub fn ask(path: &Path, request: &Request, wait: Duration) -> Result<String, Unanswered> {
    let conn = seqpacket(SocketFlags::CLOEXEC).map_err(Unanswered::Unreachable)?;
    let addr = SocketAddrUnix::new(path).map_err(|e| Unanswered::Unreachable(e.into()))?;
    match connect(&conn, &addr) {
        Ok(()) => {}
        Err(Errno::NOENT | Errno::CONNREFUSED) => return Err(Unanswered::NoSocket),
        Err(e) => return Err(Unanswered::Unreachable(e.into())),
    }
    sockopt::set_socket_timeout(&conn, sockopt::Timeout::Recv, Some(wait))
        .map_err(|e| Unanswered::Unreachable(e.into()))?;
    send(&conn, request.to_string().as_bytes(), SendFlags::NOSIGNAL)
        .map_err(|e| Unanswered::Unreachable(e.into()))?;
    let mut bytes = vec![0_u8; ANSWER_MAX];
    let got = loop {
        // A read that waits checks for a waiting packet before it checks
        // for the end too, so vtium can answer and close between those
        // checks here as well.
        match past_the_end(&mut || recv(&conn, &mut bytes, RecvFlags::empty()).map(|(got, _)| got))
        {
            Ok(got) => break got,
            // A stop and continue, or a signal, ends the wait early.
            Err(Errno::INTR) => {}
            Err(Errno::AGAIN) => return Err(Unanswered::Late),
            Err(_) => return Err(Unanswered::Closed),
        }
    };
    match bytes.get(..got) {
        Some(b) if !b.is_empty() => Ok(String::from_utf8_lossy(b).into_owned()),
        _ => Err(Unanswered::Closed),
    }
}

/// What `vtium reload`'s words ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parsed {
    /// Reload the vtium on this VT.
    Run(u16),
    Help,
}

/// `vtium reload`'s words parsed, `None` when the first word is not
/// `reload`. `--vt N` or `--vt=N` names the VT, N its number or `ttyN`,
/// so the unit's `--vt=%I` reads as `--vt=ttyN`.
pub fn parse(args: &[OsString]) -> Option<Result<Parsed, String>> {
    if args.first()? != WORD {
        return None;
    }
    let mut vt = None;
    let mut rest = args.iter().skip(1);
    while let Some(word) = rest.next() {
        let Some(word) = word.to_str() else {
            return Some(Err(option_words::not_utf8(word)));
        };
        let value = match word.split_once('=') {
            Some(("--vt", value)) => value,
            None if word == "--vt" => match rest.next().and_then(|w| w.to_str()) {
                Some(value) => value,
                None => return Some(Err(option_words::VT_NEEDS_NUMBER.to_owned())),
            },
            None if word == "--help" || word == "-h" => return Some(Ok(Parsed::Help)),
            _ => return Some(Err(option_words::unknown_option(word))),
        };
        if vt.is_some() {
            return Some(Err(option_words::VT_TWICE.to_owned()));
        }
        match crate::blank::vt_number(value) {
            Some(n) => vt = Some(n),
            None => return Some(Err(option_words::not_a_vt(value, crate::blank::LAST_VT))),
        }
    }
    Some(
        vt.map(Parsed::Run)
            .ok_or_else(|| option_words::VT_MISSING.to_owned()),
    )
}

/// `vtium reload --vt N`: asks the vtium on VT N to reload, prints its
/// answer in sentences, and returns the exit status, 0 when the file
/// applied, 1 when it did not or no answer came, and 2 for words it does
/// not take. `None` for any other command line.
pub fn subcommand(args: &[OsString]) -> Option<i32> {
    Some(match parse(args)? {
        Ok(Parsed::Run(vt)) => run(
            &socket_path(Path::new(crate::getty::DIR), vt),
            vt,
            ANSWER_WAIT,
        ),
        Ok(Parsed::Help) => {
            print!("{USAGE}");
            0
        }
        Err(why) => {
            eprint!("{}", option_words::refused(WORD, &why, USAGE));
            2
        }
    })
}

/// Asks the vtium on VT `vt`, whose control socket is at `path`, to
/// reload, waiting at most `wait`; prints the outcome and returns the exit
/// status, as [`subcommand`] says.
pub fn run(path: &Path, vt: u16, wait: Duration) -> i32 {
    let shown = path.display().to_string();
    match ask(path, &Request::Reload, wait) {
        Ok(answer) => {
            let (lines, applied) = said(vt, &answer);
            if applied {
                println!("{lines}");
                0
            } else {
                eprintln!("{lines}");
                1
            }
        }
        Err(Unanswered::NoSocket) => {
            eprintln!("{}", words::no_socket(vt, &shown));
            1
        }
        Err(Unanswered::Unreachable(e)) => {
            eprintln!("{}", words::unreachable(vt, &shown, &e));
            1
        }
        Err(Unanswered::Closed) => {
            eprintln!("{}", words::closed(vt));
            1
        }
        Err(Unanswered::Late) => {
            eprintln!("{}", words::no_answer(vt, wait.as_secs()));
            1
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

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]
mod identify_tests;
