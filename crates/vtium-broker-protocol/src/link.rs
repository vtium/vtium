//! The socket between the broker and the drawer: one end of it, the
//! sending of a message with its descriptor, and the reading of one, with
//! the checks of its size and its descriptors and the closed socket told
//! apart from an empty message.
//!
//! References:
//! - ADR-1400 D4, "The device protocol": the socket, `SCM_RIGHTS`, and why only the broker sends descriptors.

use std::io::{self, IoSlice, IoSliceMut};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};

use rustix::net::{
    AddressFamily, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, ReturnFlags,
    SendAncillaryBuffer, SendAncillaryMessage, SendFlags, SocketFlags, SocketType,
};

use crate::{Order, Refusal, Request, SIZE};

/// What one read of the socket found.
#[derive(Debug)]
pub enum Got<T, E = Refusal> {
    /// A message, or why the reader refused it.
    Message(Result<T, E>),
    /// Nothing waits on the socket.
    Nothing,
    /// The other end closed the socket.
    Closed,
}

/// A request the reader refused: why, the answer that tells the drawer
/// the request failed, when the request's kind waits for one, and the
/// descriptors that came with the request.
///
/// The reader leaves the descriptors open, because closing one can block.
/// For example, the last close of a TCP socket with `SO_LINGER` set and
/// data still unsent waits out the whole linger time. The broker closes
/// them on a thread of its own, so its loop never waits on a close.
#[derive(Debug)]
pub struct Refused {
    pub why: Refusal,
    pub answer: Option<Order>,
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
    /// How many of `bytes` the message filled.
    len: usize,
    /// Whether the socket cut the message or its descriptors short.
    truncated: bool,
    fds: Vec<OwnedFd>,
}

impl Raw {
    /// The message's bytes, once the socket is known to have carried
    /// exactly [`SIZE`] of them and every descriptor.
    fn whole(&self) -> Result<&[u8; SIZE], Refusal> {
        if self.truncated {
            return Err(Refusal::Truncated);
        }
        if self.len != SIZE {
            return Err(Refusal::Size(self.len));
        }
        Ok(&self.bytes)
    }

    /// The request, checked. A refused request hands back the
    /// descriptors that came with it, still open.
    fn request(self) -> Result<Request, Refused> {
        let checked = self.whole().and_then(|bytes| match self.fds.len() {
            0 => Request::decode(bytes),
            n => Err(Refusal::Descriptors(n)),
        });
        checked.map_err(|why| Refused {
            why,
            answer: Request::refused_answer(self.bytes.get(..self.len).unwrap_or_default()),
            descriptors: self.fds,
        })
    }

    /// The order and its descriptor, checked.
    fn order(mut self) -> Result<(Order, Option<OwnedFd>), Refusal> {
        let order = Order::decode(self.whole()?)?;
        let wanted = usize::from(order.carries_descriptor());
        if self.fds.len() != wanted {
            return Err(Refusal::Descriptors(self.fds.len()));
        }
        Ok((order, self.fds.pop()))
    }
}

/// The most descriptors that one message on a Unix socket can carry,
/// which the kernel calls `SCM_MAX_FD`.
const SCM_MAX_FD: usize = 253;

/// One end of the socket between the broker and the drawer.
#[derive(Debug)]
pub struct Link(OwnedFd);

impl Link {
    /// A new socket pair, both ends close-on-exec: the broker's link and
    /// the drawer's end, which the drawer's start puts on descriptor 3.
    ///
    /// The broker's end never blocks: a send to a full socket fails at
    /// once with [`io::ErrorKind::WouldBlock`], and the broker's outbox
    /// keeps the order until the socket has room. The drawer's end blocks
    /// as usual.
    pub fn pair() -> io::Result<(Link, OwnedFd)> {
        let (ours, theirs) = rustix::net::socketpair(
            AddressFamily::UNIX,
            SocketType::SEQPACKET,
            SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
            None,
        )?;
        rustix::io::ioctl_fionbio(&theirs, false)?;
        Ok((Link(ours), theirs))
    }

    /// The drawer's link over `fd`, once `fd` is checked to be a Unix
    /// `SOCK_SEQPACKET` socket.
    pub fn passed(fd: OwnedFd) -> io::Result<Link> {
        let unix = rustix::net::sockopt::socket_domain(&fd)? == AddressFamily::UNIX;
        let seqpacket = rustix::net::sockopt::socket_type(&fd)? == SocketType::SEQPACKET;
        if !(unix && seqpacket) {
            return Err(io::Error::other(
                "descriptor 3 is not the socket from vtium's root process",
            ));
        }
        Ok(Link(fd))
    }

    /// Sends a request. The drawer never sends a descriptor.
    pub fn request(&self, request: &Request) -> io::Result<()> {
        self.send(&request.encode(), None)
    }

    /// Sends an order, with `fd` exactly when the order carries one. On
    /// the broker's end, a full socket fails the send with
    /// [`io::ErrorKind::WouldBlock`].
    pub fn order(&self, order: &Order, fd: Option<BorrowedFd<'_>>) -> io::Result<()> {
        if order.carries_descriptor() != fd.is_some() {
            return Err(io::Error::other(
                "an order goes with a descriptor exactly when it carries one",
            ));
        }
        self.send(&order.encode(), fd)
    }

    pub(super) fn send(&self, bytes: &[u8; SIZE], fd: Option<BorrowedFd<'_>>) -> io::Result<()> {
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

    /// Reads the next request without waiting. A request that came with
    /// any descriptor is refused, and [`Refused`] hands the descriptors
    /// to the caller to close.
    ///
    /// The read makes room for as many descriptors as the kernel lets one
    /// message carry, so the kernel installs each of them here. A
    /// descriptor that finds no room is closed by the kernel inside the
    /// read, and that close could block the reader.
    pub fn next_request(&self) -> io::Result<Got<Request, Refused>> {
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(SCM_MAX_FD))];
        Ok(match self.receive(&mut space)? {
            Received::Message(raw) => Got::Message(raw.request()),
            Received::Nothing => Got::Nothing,
            Received::Closed => Got::Closed,
        })
    }

    /// Reads the next order without waiting, with its descriptor.
    pub fn next_order(&self) -> io::Result<Got<(Order, Option<OwnedFd>)>> {
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        Ok(match self.receive(&mut space)? {
            Received::Message(raw) => Got::Message(raw.order()),
            Received::Nothing => Got::Nothing,
            Received::Closed => Got::Closed,
        })
    }

    /// Reads one message and the descriptors that came with it, into
    /// `space`. A longer message, or more descriptors than `space` holds,
    /// sets a truncation flag; the kernel closes the descriptors that did
    /// not fit.
    fn receive(&self, space: &mut [MaybeUninit<u8>]) -> io::Result<Received> {
        let mut bytes = [0u8; SIZE];
        let mut control = RecvAncillaryBuffer::new(space);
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
            len: got.bytes.min(SIZE),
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
        self.hung_up_within(0)
    }

    /// Whether the other end closes the socket within `seconds`.
    fn hung_up_within(&self, seconds: i64) -> io::Result<bool> {
        use rustix::event::{PollFd, PollFlags};
        let mut fds = [PollFd::new(&self.0, PollFlags::IN)];
        let bound = rustix::event::Timespec {
            tv_sec: seconds,
            tv_nsec: 0,
        };
        loop {
            match rustix::event::poll(&mut fds, Some(&bound)) {
                Ok(_) => break,
                Err(rustix::io::Errno::INTR) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(fds.iter().any(|fd| fd.revents().contains(PollFlags::HUP)))
    }

    /// Waits for the other end's close to reach this end. A test that
    /// closes one end waits for this, because a child that another test
    /// forks holds a copy of every descriptor until it runs its program.
    /// The wait is bounded only so that a test fails instead of hanging.
    /// Only tests have this method: the crate's own, and those of a crate
    /// that turns on the `test-hooks` feature, as vtium's tests do.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn wait_for_close(&self) {
        assert!(
            matches!(self.hung_up_within(30), Ok(true)),
            "the other end stays open"
        );
    }
}

impl AsFd for Link {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
