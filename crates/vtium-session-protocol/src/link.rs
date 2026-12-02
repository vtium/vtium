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
            return Err(io::Error::other(
                "the descriptor is not a socket from vtium's compositor",
            ));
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
            return Err(io::Error::other(
                "a message goes with a descriptor exactly when it carries one",
            ));
        }
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut control = SendAncillaryBuffer::new(&mut space);
        let fds;
        if let Some(fd) = fd {
            fds = [fd];
            if !control.push(SendAncillaryMessage::ScmRights(&fds)) {
                return Err(io::Error::other("no room for the descriptor"));
            }
        }
        let sent = rustix::net::sendmsg(
            &self.0,
            &[IoSlice::new(bytes)],
            &mut control,
            SendFlags::NOSIGNAL,
        )?;
        if sent != SIZE {
            return Err(io::Error::other("the socket took part of a message"));
        }
        Ok(())
    }

    /// Reads one message and its descriptors, and checks it with `decode`,
    /// which gives the message and whether it carries a descriptor.
    fn next<T>(&self, decode: impl Fn(&[u8]) -> Result<(T, bool), Refusal>) -> io::Result<Got<T>> {
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(SCM_MAX_FD))];
        let mut control = RecvAncillaryBuffer::new(&mut space);
        let mut bytes = [0u8; SIZE];
        let got = match rustix::net::recvmsg(
            &self.0,
            &mut [IoSliceMut::new(&mut bytes)],
            &mut control,
            RecvFlags::DONTWAIT | RecvFlags::CMSG_CLOEXEC,
        ) {
            Ok(got) => got,
            Err(rustix::io::Errno::AGAIN) => return Ok(Got::Nothing),
            Err(e) => return Err(e.into()),
        };
        let mut fds = Vec::new();
        for message in control.drain() {
            if let RecvAncillaryMessage::ScmRights(passed) = message {
                fds.extend(passed);
            }
        }
        if got.bytes == 0 && fds.is_empty() && self.hung_up()? {
            return Ok(Got::Closed);
        }
        let truncated = got
            .flags
            .intersects(ReturnFlags::TRUNC | ReturnFlags::CTRUNC);
        let checked = match (truncated, got.bytes) {
            (true, _) => Err(Refusal::Truncated),
            (false, SIZE) => {
                decode(&bytes).and_then(|(m, carries)| match fds.len() == usize::from(carries) {
                    true => Ok(m),
                    false => Err(Refusal::Descriptors(fds.len())),
                })
            }
            (false, n) => Err(Refusal::Size(n)),
        };
        Ok(Got::Message(match checked {
            Ok(m) => Ok((m, fds.pop())),
            Err(why) => Err(Refused {
                why,
                descriptors: fds,
            }),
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
