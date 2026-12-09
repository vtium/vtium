//! The socket between the compositor and one session process: one end of
//! it, the sending of a message with its descriptor, and the reading of
//! one, with the checks of its size and its descriptors and the closed
//! socket told apart from an empty message.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": the broker passes the session process its end of a socket to the compositor.

use std::io::{self, IoSlice, IoSliceMut};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};

use rustix::net::{
    AddressFamily, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, ReturnFlags,
    SendAncillaryBuffer, SendAncillaryMessage, SendFlags, SocketFlags, SocketType,
};

use crate::words;
use crate::{FromSession, Refusal, SIZE, ToSession};

/// What one read of the socket found.
#[derive(Debug)]
pub enum Got<T> {
    /// A message with its descriptor, or why the reader refused it.
    Message(Result<(T, Option<OwnedFd>), Refused>),
    /// Nothing waits on the socket.
    Nothing,
    /// The other end closed the socket.
    Closed,
}

/// A message the reader refused: why, and the descriptors that came with
/// it, still open, for the caller to close.
#[derive(Debug)]
pub struct Refused {
    pub why: Refusal,
    pub descriptors: Vec<OwnedFd>,
}

/// What one read of the socket found, before the reader checks it.
enum Received {
    Message(Raw),
    Nothing,
    Closed,
}

/// A message's bytes and the descriptors that came with it, before the
/// reader checks them.
struct Raw {
    bytes: [u8; SIZE],
    /// How many bytes the message held.
    len: usize,
    /// Whether the socket cut the message or its descriptors short.
    truncated: bool,
    fds: Vec<OwnedFd>,
}

/// The most descriptors that one message on a Unix socket can carry,
/// which the kernel calls `SCM_MAX_FD`. A read makes room for all of them,
/// so the kernel installs each one in the reader instead of closing it
/// inside the read.
const SCM_MAX_FD: usize = 253;

/// One end of the socket between the compositor and a session process.
/// Neither end blocks: a send to a full socket fails at once with
/// [`io::ErrorKind::WouldBlock`], so a session process that reads nothing
/// cannot stall the compositor.
#[derive(Debug)]
pub struct Link(OwnedFd);

impl Link {
    /// A new socket pair, both ends close-on-exec and non-blocking: the
    /// compositor's end and the session process's.
    pub fn pair() -> io::Result<(Link, Link)> {
        let (a, b) = rustix::net::socketpair(
            AddressFamily::UNIX,
            SocketType::SEQPACKET,
            SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
            None,
        )?;
        Ok((Link(a), Link(b)))
    }

    /// The link over `fd`, an end the process was passed, once `fd` is
    /// checked to be a Unix `SOCK_SEQPACKET` socket. The end is made
    /// non-blocking.
    pub fn passed(fd: OwnedFd) -> io::Result<Link> {
        let unix = rustix::net::sockopt::socket_domain(&fd)? == AddressFamily::UNIX;
        let seqpacket = rustix::net::sockopt::socket_type(&fd)? == SocketType::SEQPACKET;
        if !(unix && seqpacket) {
            return Err(io::Error::other(words::NOT_COMPOSITOR_SOCKET));
        }
        rustix::io::ioctl_fionbio(&fd, true)?;
        Ok(Link(fd))
    }

    /// Sends a session process's message, with `fd` exactly when the
    /// message carries one.
    pub fn send_from_session(
        &self,
        message: &FromSession,
        fd: Option<BorrowedFd<'_>>,
    ) -> io::Result<()> {
        self.send(&message.encode(), message.carries_descriptor(), fd)
    }

    /// Sends the compositor's message, with `fd` exactly when the message
    /// carries one.
    pub fn send_to_session(
        &self,
        message: &ToSession,
        fd: Option<BorrowedFd<'_>>,
    ) -> io::Result<()> {
        self.send(&message.encode(), message.carries_descriptor(), fd)
    }

    /// Reads the next message from the session process without waiting:
    /// the compositor's read.
    pub fn next_from_session(&self) -> io::Result<Got<FromSession>> {
        self.next(|bytes| {
            let m = FromSession::decode(bytes)?;
            Ok((m, m.carries_descriptor()))
        })
    }

    /// Reads the next message from the compositor without waiting: the
    /// session process's read.
    pub fn next_to_session(&self) -> io::Result<Got<ToSession>> {
        self.next(|bytes| {
            let m = ToSession::decode(bytes)?;
            Ok((m, m.carries_descriptor()))
        })
    }

    pub(crate) fn send(
        &self,
        bytes: &[u8; SIZE],
        carries: bool,
        fd: Option<BorrowedFd<'_>>,
    ) -> io::Result<()> {
        if carries != fd.is_some() {
            return Err(io::Error::other(words::DESCRIPTOR_MISMATCH));
        }
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut control = SendAncillaryBuffer::new(&mut space);
        let fds;
        if let Some(fd) = fd {
            fds = [fd];
            if !control.push(SendAncillaryMessage::ScmRights(&fds)) {
                return Err(io::Error::other(words::NO_DESCRIPTOR_ROOM));
            }
        }
        let sent = rustix::net::sendmsg(
            &self.0,
            &[IoSlice::new(bytes)],
            &mut control,
            SendFlags::NOSIGNAL,
        )?;
        if sent != SIZE {
            return Err(io::Error::other(words::PART_SENT));
        }
        Ok(())
    }

    /// Reads one message and its descriptors, and checks it with `decode`,
    /// which gives the message and whether it carries a descriptor. Where
    /// the read reports the end, the reader reads again, so that a message
    /// waiting in front of the end is not lost; [`past_the_end`] says why.
    fn next<T>(&self, decode: impl Fn(&[u8]) -> Result<(T, bool), Refusal>) -> io::Result<Got<T>> {
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(SCM_MAX_FD))];
        let mut raw = match past_the_end(&mut || self.look(&mut space))? {
            Received::Message(raw) => raw,
            Received::Nothing => return Ok(Got::Nothing),
            Received::Closed => return Ok(Got::Closed),
        };
        let checked = match (raw.truncated, raw.len) {
            (true, _) => Err(Refusal::Truncated),
            (false, SIZE) => decode(&raw.bytes).and_then(|(m, carries)| {
                match raw.fds.len() == usize::from(carries) {
                    true => Ok(m),
                    false => Err(Refusal::Descriptors(raw.fds.len())),
                }
            }),
            (false, n) => Err(Refusal::Size(n)),
        };
        Ok(Got::Message(match checked {
            Ok(m) => Ok((m, raw.fds.pop())),
            Err(why) => Err(Refused {
                why,
                descriptors: raw.fds,
            }),
        }))
    }

    /// One read of one message and its descriptors, into `space`, without
    /// waiting. A longer message, or more descriptors than `space` holds,
    /// sets the truncation flag.
    fn look(&self, space: &mut [MaybeUninit<u8>]) -> io::Result<Received> {
        let mut control = RecvAncillaryBuffer::new(space);
        let mut bytes = [0u8; SIZE];
        let got = match rustix::net::recvmsg(
            &self.0,
            &mut [IoSliceMut::new(&mut bytes)],
            &mut control,
            RecvFlags::DONTWAIT | RecvFlags::CMSG_CLOEXEC,
        ) {
            Ok(got) => got,
            Err(rustix::io::Errno::AGAIN) => return Ok(Received::Nothing),
            Err(e) => return Err(e.into()),
        };
        let mut fds = Vec::new();
        for message in control.drain() {
            if let RecvAncillaryMessage::ScmRights(passed) = message {
                fds.extend(passed);
            }
        }
        if got.bytes == 0 && fds.is_empty() && self.hung_up()? {
            return Ok(Received::Closed);
        }
        Ok(Received::Message(Raw {
            bytes,
            len: got.bytes,
            truncated: got
                .flags
                .intersects(ReturnFlags::TRUNC | ReturnFlags::CTRUNC),
            fds,
        }))
    }

    /// Whether the other end has closed the socket. A read of 0 bytes
    /// means either a closed socket or an empty message, which a
    /// `SOCK_SEQPACKET` socket carries like any other, so the reader asks
    /// `poll` without waiting: only a closed socket sets `POLLHUP`.
    fn hung_up(&self) -> io::Result<bool> {
        use rustix::event::{PollFd, PollFlags};
        let mut fds = [PollFd::new(&self.0, PollFlags::IN)];
        let now = rustix::event::Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        loop {
            match rustix::event::poll(&mut fds, Some(&now)) {
                Ok(_) => break,
                Err(rustix::io::Errno::INTR) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(fds.iter().any(|fd| fd.revents().contains(PollFlags::HUP)))
    }
}

impl AsFd for Link {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

/// What the reads of the socket find, where `look` makes one read without
/// waiting: the first read's result, unless that read reported the end of
/// the socket while a message still waited in front of the end.
///
/// Linux can report the end too soon. A read that does not wait checks in
/// turn for an error that the other end's close left, for a waiting
/// message, and whether the other end has closed. The other end can send
/// its last message and close between those checks, and the read then
/// reports the end with the message still waiting. Where the other end
/// closed with messages of this end unread, its close also leaves a reset
/// error, which one read reports once, in front of any waiting message.
/// The end is final, since the other end can send nothing after it, so the
/// reads after it see everything the other end sent: after an end, a
/// second read finds the waiting message, and where that read reports the
/// reset instead, a third read finds it. Where they find no message, the
/// first read's end stands.
fn past_the_end(look: &mut dyn FnMut() -> io::Result<Received>) -> io::Result<Received> {
    let first = look();
    if !(matches!(first, Ok(Received::Closed)) || is_reset(&first)) {
        return first;
    }
    let mut again = look();
    if is_reset(&again) {
        again = look();
    }
    match again {
        Ok(Received::Message(_)) => again,
        _ => first,
    }
}

/// Whether a read reported the reset that the other end's close leaves
/// where it closed with messages of this end unread.
fn is_reset(read: &io::Result<Received>) -> bool {
    matches!(read, Err(e) if e.kind() == io::ErrorKind::ConnectionReset)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    /// What a read gave, as a test compares it.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Saw {
        /// A message of [`SIZE`] bytes that all hold this byte.
        Message(u8),
        Nothing,
        Closed,
        Error(io::ErrorKind),
    }

    /// What [`past_the_end`] finds where the reads give `reads` in turn,
    /// and how many of them it made.
    fn found(reads: &[Saw]) -> (Saw, usize) {
        let mut made = 0;
        let got = past_the_end(&mut || {
            let read = reads.get(made).unwrap();
            made = made.saturating_add(1);
            match read {
                Saw::Message(byte) => Ok(Received::Message(Raw {
                    bytes: [*byte; SIZE],
                    len: SIZE,
                    truncated: false,
                    fds: Vec::new(),
                })),
                Saw::Nothing => Ok(Received::Nothing),
                Saw::Closed => Ok(Received::Closed),
                Saw::Error(kind) => Err((*kind).into()),
            }
        });
        let saw = match got {
            Ok(Received::Message(raw)) => Saw::Message(raw.bytes.first().copied().unwrap()),
            Ok(Received::Nothing) => Saw::Nothing,
            Ok(Received::Closed) => Saw::Closed,
            Err(e) => Saw::Error(e.kind()),
        };
        (saw, made)
    }

    // The other end's last message, which Linux can report behind the end
    // when the other end sends it and closes at once, or behind the reset
    // that a close with messages unread leaves, or behind both, is still
    // read. An end with no message behind it stays the end it was.
    #[test]
    fn a_message_queued_in_front_of_the_end_is_read() {
        use Saw::{Closed, Message, Nothing};
        let reset = Saw::Error(io::ErrorKind::ConnectionReset);
        assert_eq!(found(&[Closed, Message(7)]), (Message(7), 2));
        assert_eq!(found(&[reset, Message(7)]), (Message(7), 2));
        assert_eq!(found(&[Closed, reset, Message(7)]), (Message(7), 3));
        assert_eq!(found(&[Message(1)]), (Message(1), 1));
        assert_eq!(found(&[Nothing]), (Nothing, 1));
        assert_eq!(found(&[Closed, Closed]), (Closed, 2));
        assert_eq!(found(&[Closed, reset, Closed]), (Closed, 3));
        assert_eq!(found(&[reset, Closed]), (reset, 2));
        let denied = Saw::Error(io::ErrorKind::PermissionDenied);
        assert_eq!(found(&[denied]), (denied, 1));
    }
}
