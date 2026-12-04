//! An image helper host whose helpers another process starts and whose
//! sockets reach this process already connected: under the privilege
//! split, a session process's helpers, which vtium's root process starts
//! as the account its rules choose and whose sockets the compositor
//! passes on.
//!
//! [`Passed`] holds the sockets as they come, and [`Passed::host`] makes
//! the console's [`ImageHost`] over them. The host speaks to each helper
//! exactly as it speaks to one it started: one request at a time, every
//! reply checked before a pixel is read, a failed check a crash, and the
//! same crash limit. What differs follows from who started the helper:
//!
//! - **One socket, one helper.** The host takes the socket that waits when
//!   a request needs a helper, and uses that helper until it ends. It never
//!   starts one itself, so a request that finds no helper running and no
//!   socket waiting fails as a failed start does, and [`Passed::needs`]
//!   tells the session process to ask for a socket before it sends one.
//! - **The account and the caps are the starter's.** The root process
//!   chose the helper's account and its memory cap when it started it, and
//!   this process can neither read nor change them, so the host never
//!   stops a running helper to start another for a different account or a
//!   larger request.
//! - **The end.** This process can neither signal the helper nor read its
//!   exit status. Stopping the helper closes this process's end of its
//!   socket, and an honest helper exits when its socket closes. The host
//!   learns that a helper ended from its socket hanging up. A helper whose
//!   socket hangs up while a request is out counts a crash, since the root
//!   process alone knows whether it exited with status 0; one that hangs
//!   up with no request out idled out, and counts nothing.
//! - **None can start.** When the compositor answers that no helper
//!   started, [`Passed::give`] with no socket, the host answers every
//!   request as without a helper, as a console with no helper's program
//!   does, and the terminal offers no picture that only the helper decodes.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": a session process talks
//!   to its console's image helper.
//! - ADR-1400 D4, "What the broker does": the broker starts each image
//!   helper and chooses its user.
//! - ADR-1101 D8: the reply timer and the crash limit.

use std::cell::RefCell;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::rc::{Rc, Weak};

use super::identity::{Account, Refusal, Session};
use super::{Finish, ImageHost, Launch, Process};
use crate::image_helper::words;

/// The sockets of one console's image helpers, as the compositor passes
/// them, shared by the console's host and the loop that receives them.
#[derive(Clone, Debug, Default)]
pub struct Passed {
    slot: Rc<RefCell<Slot>>,
}

#[derive(Debug, Default)]
struct Slot {
    /// A socket that came and that no request has used yet.
    waiting: Option<OwnedFd>,
    /// The socket of the helper the host is using, while the host holds it.
    running: Weak<OwnedFd>,
    /// The compositor answered that no helper can start.
    refused: bool,
}

impl Passed {
    /// No socket yet: the first request that needs a helper asks for one.
    pub fn new() -> Passed {
        Passed::default()
    }

    /// The console's host, whose helpers are the ones whose sockets come
    /// through [`Passed::give`].
    pub fn host(&self) -> ImageHost {
        ImageHost::starting_with(Box::new(self.clone()))
    }

    /// The compositor's answer to an ask: the socket of a helper the root
    /// process started, or `None` when none started, after which the host
    /// starts no helper and answers every request as without one. A socket
    /// that came earlier and was never used is closed, so its helper ends.
    pub fn give(&self, socket: Option<OwnedFd>) {
        let mut slot = self.slot.borrow_mut();
        match socket {
            Some(socket) => slot.waiting = Some(socket),
            None => {
                slot.waiting = None;
                slot.refused = true;
            }
        }
    }

    /// Whether a request sent now would find no helper: no socket waits
    /// whose helper is still there, and the helper the host used, if any,
    /// has hung up its socket. The session process then asks the
    /// compositor for a socket before it sends the request. `false` once
    /// the compositor answered that no helper can start, since asking again
    /// starts none.
    pub fn needs(&self) -> bool {
        let slot = self.slot.borrow();
        if slot.refused || slot.waiting.as_ref().is_some_and(|s| !hung_up(s.as_fd())) {
            return false;
        }
        slot.running.upgrade().is_none_or(|s| hung_up(s.as_fd()))
    }
}

impl Launch for Passed {
    /// The root process chose the helper's account, which this process
    /// does not know, so every request takes the same account and no
    /// running helper is stopped for another.
    fn account(&mut self, _: &Session, _: bool) -> (Result<Account, Refusal>, Option<(u32, u32)>) {
        (
            Ok(Account {
                uid: u32::MAX,
                gid: u32::MAX,
                groups: None,
            }),
            None,
        )
    }

    fn can_start(&self) -> bool {
        !self.slot.borrow().refused
    }

    fn fixed(&self) -> bool {
        true
    }

    /// Takes the socket that waits. A socket whose helper has already hung
    /// up is closed, and no helper starts.
    fn start(&mut self, _: &Account, _: bool, _: u64, _: u64) -> Result<Box<dyn Process>, String> {
        let mut slot = self.slot.borrow_mut();
        let socket = slot
            .waiting
            .take()
            .filter(|s| !hung_up(s.as_fd()))
            .ok_or_else(|| words::NO_IMAGE_HELPER_SOCKET_PASSED_PROCESS.to_owned())?;
        let socket = Rc::new(socket);
        slot.running = Rc::downgrade(&socket);
        Ok(Box::new(Helper { socket }))
    }
}

/// A helper whose socket was passed in.
#[derive(Debug)]
struct Helper {
    socket: Rc<OwnedFd>,
}

impl Process for Helper {
    fn socket(&self) -> BorrowedFd<'_> {
        self.socket.as_fd()
    }

    fn pid(&self) -> Option<u32> {
        None
    }

    fn exited(&self) -> bool {
        hung_up(self.socket.as_fd())
    }

    /// Closes this process's end of the socket, which ends an honest
    /// helper; vtium's root process reaps it.
    fn kill(self: Box<Self>) {}

    fn finish(self: Box<Self>) -> Finish {
        Finish::Unreported
    }
}

/// Whether the other end of `socket` has closed, or the socket failed.
fn hung_up(socket: BorrowedFd<'_>) -> bool {
    use rustix::event::{PollFd, PollFlags, Timespec};
    let mut fds = [PollFd::new(&socket, PollFlags::empty())];
    let now = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    loop {
        match rustix::event::poll(&mut fds, Some(&now)) {
            Ok(_) => {
                return fds
                    .first()
                    .is_some_and(|f| f.revents().intersects(PollFlags::HUP | PollFlags::ERR));
            }
            Err(rustix::io::Errno::INTR) => {}
            Err(_) => return true,
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]
mod tests;
