//! The holder, which keeps the sessions' pty masters on a host without
//! systemd's file-descriptor store (ADR-1401 D13), as dtach keeps a
//! session's terminal for a program that detaches from it.
//!
//! When vtium runs as root and finds no store, it starts the holder, its
//! own binary run as `vtium hold`, before it blocks any signal. The holder
//! leads a session of its own, so no signal meant for vtium's session or
//! process group reaches it, and it listens on a socket at
//! `/run/vtium/<tty>/hold` that only root may open; it also checks that
//! whoever connects runs as its own user. vtium binds the socket and hands
//! it to the holder as its standard input, so the socket is ready before
//! the holder runs.
//!
//! vtium sends the holder a copy of each session's master with
//! `keep NAME`, and `forget NAME` when the session ends. A vtium that
//! starts on that VT finds the socket, connects, and sends `take`; the
//! holder answers with `kept NAME` and a copy of each master it holds,
//! then `end`, and goes on holding them. The holder serves one vtium at a
//! time, and when that vtium's connection closes, because it exited or
//! crashed, the holder waits for the next one. It exits once a connection
//! closes and it holds no master, so a vtium whose sessions have all ended
//! leaves no holder behind. A vtium that is stopped and never started
//! again leaves its sessions running in the holder until someone ends the
//! holder, which hangs them up.
//!
//! The messages are packets on a `SOCK_SEQPACKET` socket, each a line of
//! text with at most one descriptor attached.

use std::ffi::OsString;
use std::io::{self, IoSlice, IoSliceMut};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use rustix::io::Errno;
use rustix::net::{
    AddressFamily, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer,
    SendAncillaryMessage, SendFlags, SocketAddrUnix, SocketFlags, SocketType, accept_with, bind,
    connect, listen, recvmsg, sendmsg, socket_with, sockopt,
};
use rustix::process::{Uid, geteuid};

use super::words;
use super::{NAME_MAX, Name};

/// The most masters the holder keeps, as many as the most consoles vtium
/// opens (ADR-1401 D10), which the unit's `FileDescriptorStoreMax=` also
/// sets for systemd's store.
pub const MAX_KEPT: usize = 50;

/// How long a starting vtium waits for the holder's answer to `take`. The
/// bound only keeps a holder that has stopped answering from hanging
/// vtium's start; the holder answers at once.
const ANSWER_WAIT: Duration = Duration::from_secs(5);

/// The longest packet either side sends: a word, a space and a name.
const PACKET_MAX: usize = NAME_MAX + 16;

/// The word of the packet that asks the holder to keep the master it
/// carries under the name after the word. No one sees the holder's
/// protocol, so its words stay here rather than in a words module, and
/// the side that sends each word and the side that reads it share one
/// constant.
const KEEP: &str = "keep";

/// The word of the packet that asks the holder to close its copy of the
/// master kept under the name after the word.
const FORGET: &str = "forget";

/// The word of each packet that answers `take`: the name after it, and a
/// copy of the master kept under that name.
const KEPT: &str = "kept";

/// The packet of `word` and `name`, with a space between them.
fn packet(word: &str, name: &str) -> String {
    format!("{word} {name}") // not on screen: a packet of the holder's protocol
}

/// The holder's socket in the VT's run directory `dir`.
pub fn socket_path(dir: &Path) -> PathBuf {
    dir.join("hold")
}

fn seqpacket() -> io::Result<OwnedFd> {
    Ok(socket_with(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    )?)
}

/// Whether the peer on `conn` runs as `owner`, vtium's user: the
/// connecting vtium, as the holder sees it, or the vtium that bound the
/// holder's socket, as a connecting vtium sees it.
fn peer_is(conn: BorrowedFd<'_>, owner: Uid) -> bool {
    sockopt::socket_peercred(conn).is_ok_and(|c| c.uid == owner)
}

/// Sends `text`, with `fd` attached when there is one.
pub(super) fn send(conn: BorrowedFd<'_>, text: &str, fd: Option<BorrowedFd<'_>>) -> io::Result<()> {
    let fds: Vec<BorrowedFd<'_>> = fd.into_iter().collect();
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    if !fds.is_empty() && !control.push(SendAncillaryMessage::ScmRights(&fds)) {
        return Err(io::Error::from(io::ErrorKind::OutOfMemory));
    }
    sendmsg(
        conn,
        &[IoSlice::new(text.as_bytes())],
        &mut control,
        SendFlags::NOSIGNAL,
    )?;
    Ok(())
}

/// The next packet's text and the descriptors attached to it; `None` once
/// the peer has closed the connection.
///
/// vtium waits for the holder's answer with a receive timeout. The kernel
/// ends such a wait with EINTR, and does not restart it, when vtium is
/// stopped and continued, or when a signal reaches the waiting thread
/// (signal(7), "Interruption of system calls and library functions by
/// signal handlers" and "by stop signals"). An interrupted recvmsg has
/// taken no packet, so `receive` calls it again, as the kernel itself
/// restarts a wait that has no time limit. Each call waits at most the
/// receive timeout again.
pub(super) fn receive(conn: BorrowedFd<'_>) -> io::Result<Option<(String, Vec<OwnedFd>)>> {
    let mut bytes = [0_u8; PACKET_MAX];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(4))];
    let mut control = RecvAncillaryBuffer::new(&mut space);
    let got = loop {
        match recvmsg(
            conn,
            &mut [IoSliceMut::new(&mut bytes)],
            &mut control,
            RecvFlags::CMSG_CLOEXEC,
        ) {
            Err(Errno::INTR) => {}
            got => break got?,
        }
    };
    let mut fds = Vec::new();
    for message in control.drain() {
        if let RecvAncillaryMessage::ScmRights(received) = message {
            fds.extend(received);
        }
    }
    if got.bytes == 0 && fds.is_empty() {
        return Ok(None);
    }
    let text = bytes
        .get(..got.bytes)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_default();
    Ok(Some((text, fds)))
}

/// The holder's side: serves vtium after vtium on `listener` until a
/// connection closes with no master held. A peer that runs as another
/// user is turned away.
pub fn serve(listener: OwnedFd) -> io::Result<()> {
    serve_for(listener, geteuid())
}

/// [`serve`], turning away every peer that does not run as `owner`.
pub(super) fn serve_for(listener: OwnedFd, owner: Uid) -> io::Result<()> {
    let mut held: Vec<(String, OwnedFd)> = Vec::new();
    loop {
        let conn = accept_with(&listener, SocketFlags::CLOEXEC)?;
        if !peer_is(conn.as_fd(), owner) {
            continue;
        }
        serve_one(conn.as_fd(), &mut held);
        if held.is_empty() {
            return Ok(());
        }
    }
}

/// Serves one vtium on `conn` until it closes the connection.
fn serve_one(conn: BorrowedFd<'_>, held: &mut Vec<(String, OwnedFd)>) {
    loop {
        let (text, mut fds) = match receive(conn) {
            Ok(Some(packet)) => packet,
            Ok(None) | Err(_) => return,
        };
        let (word, name) = text.split_once(' ').unwrap_or((text.as_str(), ""));
        match word {
            KEEP if fds.len() == 1 && Name::parse(name).is_some() => {
                held.retain(|(n, _)| n != name);
                if held.len() < MAX_KEPT
                    && let Some(fd) = fds.pop()
                {
                    held.push((name.to_owned(), fd));
                }
            }
            FORGET => held.retain(|(n, _)| n != name),
            "take" => {
                for (name, fd) in held.iter() {
                    if send(conn, &packet(KEPT, name), Some(fd.as_fd())).is_err() {
                        return;
                    }
                }
                if send(conn, "end", None).is_err() {
                    return;
                }
            }
            // Anything else is not vtium's, and is dropped with any
            // descriptor it carried.
            _ => {}
        }
    }
}

/// vtium's side of the holder.
pub struct Client {
    conn: OwnedFd,
}

impl Client {
    /// Connects to the holder at `path`, whose socket must have been set
    /// up by vtium's user: the socket's credentials name the vtium that
    /// bound it and handed it to the holder.
    pub fn connect(path: &Path) -> io::Result<Client> {
        Client::connect_for(path, geteuid())
    }

    /// [`Client::connect`], refusing a socket that `owner` did not set up.
    pub(super) fn connect_for(path: &Path, owner: Uid) -> io::Result<Client> {
        let conn = seqpacket()?;
        connect(&conn, &SocketAddrUnix::new(path)?)?;
        if !peer_is(conn.as_fd(), owner) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                words::set_up_another_user(path.display()),
            ));
        }
        Ok(Client { conn })
    }

    /// Takes a copy of every master the holder keeps, with its name.
    pub fn take(&self) -> io::Result<Vec<(String, OwnedFd)>> {
        sockopt::set_socket_timeout(&self.conn, sockopt::Timeout::Recv, Some(ANSWER_WAIT))?;
        send(self.conn.as_fd(), "take", None)?;
        let mut kept = Vec::new();
        loop {
            let Some((text, mut fds)) = receive(self.conn.as_fd())? else {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
            };
            if text == "end" {
                break;
            }
            let name = text.split_once(' ').filter(|(word, _)| *word == KEPT);
            if let (Some((_, name)), Some(fd)) = (name, fds.pop())
                && kept.len() < MAX_KEPT
            {
                kept.push((name.to_owned(), fd));
            }
        }
        sockopt::set_socket_timeout(&self.conn, sockopt::Timeout::Recv, None)?;
        Ok(kept)
    }

    /// Gives the holder a copy of `fd` under `name`.
    pub fn keep(&self, name: &str, fd: BorrowedFd<'_>) -> io::Result<()> {
        send(self.conn.as_fd(), &packet(KEEP, name), Some(fd))
    }

    /// Tells the holder to close its copy kept under `name`.
    pub fn forget(&self, name: &str) -> io::Result<()> {
        send(self.conn.as_fd(), &packet(FORGET, name), None)
    }
}

/// Makes the VT's run directory `dir`, owned by vtium's user and writable
/// by no one else (ADR-1401 D10), or checks the one there.
pub fn run_dir(dir: &Path) -> io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o755)
        .create(dir)?;
    let meta = std::fs::symlink_metadata(dir)?;
    let mine = meta.uid() == geteuid().as_raw();
    if !meta.is_dir() || !mine || meta.mode() & 0o022 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            words::directory_only_user_can(dir.display()),
        ));
    }
    Ok(())
}

/// Connects to the holder of the VT whose run directory is `dir`, or,
/// when none answers there, starts one by running `exe hold`. Returns the
/// connection and the masters the holder kept from an earlier vtium.
pub fn start(dir: &Path, exe: &Path) -> io::Result<(Client, Vec<(String, OwnedFd)>)> {
    run_dir(dir)?;
    let path = socket_path(dir);
    match Client::connect(&path) {
        Ok(client) => {
            let kept = client.take()?;
            return Ok((client, kept));
        }
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Err(e),
        // No holder: none was started, or the last one exited and left
        // its socket.
        Err(_) => {}
    }
    match std::fs::remove_file(&path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let listener = seqpacket()?;
    bind(&listener, &SocketAddrUnix::new(&path)?)?;
    rustix::fs::chmod(&path, rustix::fs::Mode::from_raw_mode(0o600))?;
    listen(&listener, 4)?;
    vtium_platform::cloexec_above_stdio()?;
    spawn(exe, listener)?;
    let client = Client::connect(&path)?;
    Ok((client, Vec::new()))
}

/// Starts the holder: `exe hold`, with the socket `listener` as its
/// standard input. The holder gets `/dev/null` for its standard output and
/// its standard error, and nothing of vtium's. vtium's own output may be a
/// pipe that someone reads until it closes, such as the log of a review
/// run, and the holder can outlive vtium by hours, so a holder that kept
/// that pipe open would keep its reader waiting as long. The holder's own
/// log lines are lost, and vtium logs a holder that stops answering.
pub(super) fn spawn(exe: &Path, listener: OwnedFd) -> io::Result<std::process::Child> {
    Command::new(exe)
        .arg("hold")
        .stdin(Stdio::from(listener))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

/// `vtium hold`, which vtium runs to start the holder: serves the socket
/// on standard input in a session of its own. Returns the exit status, or
/// `None` for any other command line.
pub fn subcommand(args: &[OsString]) -> Option<i32> {
    if args.first().is_none_or(|a| a != "hold") {
        return None;
    }
    if args.len() > 1 {
        log::error!("{}", words::HOLD_TAKES_ARGUMENTS_STARTS);
        return Some(2);
    }
    // A session of its own, so that no signal for vtium's session or
    // process group reaches the holder.
    if let Err(e) = rustix::process::setsid() {
        words::hold_cannot_lead_session(e, crate::log_to::warn(module_path!()));
    }
    let listener = match io::stdin().as_fd().try_clone_to_owned() {
        Ok(fd) => fd,
        Err(e) => {
            words::hold_has_socket_serve(&e, crate::log_to::error(module_path!()));
            return Some(1);
        }
    };
    match serve(listener) {
        Ok(()) => Some(0),
        Err(e) => {
            words::hold_stops(&e, crate::log_to::error(module_path!()));
            Some(1)
        }
    }
}
