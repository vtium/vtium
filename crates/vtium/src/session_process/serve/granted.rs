//! The image helpers of a session process's console, as the compositor
//! passes their sockets on, with what vtium's root process granted each:
//! whether it may read a file that a picture names.
//!
//! The root process starts a helper for files once someone has logged in,
//! as the session user's account, and for inline bytes alone before, as
//! the pre-login account. vtium in one process refuses a picture that
//! reads a file before login, and a helper for inline bytes alone would
//! read that file as the pre-login account. So [`Granted`] refuses a
//! picture that reads a file while the helper that would serve it was
//! granted inline bytes alone, with the reply vtium in one process gives
//! before login. A helper serves until it ends, and the root process stops
//! a console's helper when the console's pty changes owner at a login, so
//! the next helper the session process asks for after the login reads
//! files.
//!
//! References:
//! - ADR-1101 D2: a file before login is refused.
//! - ADR-1400 D4, the later note of 2026-12-02 on a restarted session process: the compositor's answer says whether the helper may read files.

use std::cell::RefCell;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::rc::{Rc, Weak};

use vtium_platform::image_helper::{
    Account, Finish, ImageHost, Launch, Passed, Process, Refusal, Session,
};

/// A console's helpers whose sockets the compositor passes on, and what
/// each was granted. The clones share one state, as [`Passed`]'s do.
#[derive(Clone, Debug, Default)]
pub(super) struct Granted {
    passed: Passed,
    grant: Rc<RefCell<Grant>>,
}

#[derive(Debug, Default)]
struct Grant {
    /// The socket that came last may read files.
    waiting: bool,
    /// The helper the host runs, while the host holds it, and whether it
    /// may read files.
    running: Option<(Weak<()>, bool)>,
}

impl Granted {
    /// The console's host, whose helpers are the ones whose sockets come
    /// through [`Granted::give`].
    pub(super) fn host(&self) -> ImageHost {
        ImageHost::launched(Box::new(self.clone()))
    }

    /// The compositor's answer to an ask: the socket of a helper the root
    /// process started and whether it may read files, or `None` when none
    /// started.
    pub(super) fn give(&self, socket: Option<OwnedFd>, files: bool) {
        self.grant.borrow_mut().waiting = files && socket.is_some();
        self.passed.give(socket);
    }

    /// Whether a request sent now would find no helper, as
    /// [`Passed::needs`] says.
    pub(super) fn needs(&self) -> bool {
        self.passed.needs()
    }

    /// Whether the helper that would serve a request now may read files:
    /// the one the host runs, or else the one whose socket came last.
    fn files(&self) -> bool {
        let grant = self.grant.borrow();
        match &grant.running {
            Some((running, files)) if running.strong_count() > 0 => *files,
            _ => grant.waiting,
        }
    }
}

impl Launch for Granted {
    /// A request for a file that a helper for inline bytes alone would
    /// serve is refused, as a file before login is. Any other takes the
    /// account [`Passed`] gives.
    fn account(
        &mut self,
        session: &Session,
        file: bool,
    ) -> (Result<Account, Refusal>, Option<(u32, u32)>) {
        if file && !self.files() {
            return (Err(Refusal::BeforeLogin), None);
        }
        self.passed.account(session, file)
    }

    fn can_start(&self) -> bool {
        self.passed.can_start()
    }

    fn fixed(&self) -> bool {
        self.passed.fixed()
    }

    /// Takes the socket that waits, as [`Passed`] does, and keeps what
    /// its helper was granted while the host runs it.
    fn start(
        &mut self,
        account: &Account,
        file: bool,
        max_bytes: u64,
        largest_file: u64,
    ) -> Result<Box<dyn Process>, String> {
        let process = self.passed.start(account, file, max_bytes, largest_file)?;
        let alive = Rc::new(());
        let mut grant = self.grant.borrow_mut();
        grant.running = Some((Rc::downgrade(&alive), grant.waiting));
        Ok(Box::new(Running { process, alive }))
    }
}

/// A helper the host runs, which marks its grant as the running one for as
/// long as the host holds it.
#[derive(Debug)]
struct Running {
    process: Box<dyn Process>,
    alive: Rc<()>,
}

impl Process for Running {
    fn socket(&self) -> BorrowedFd<'_> {
        self.process.socket()
    }

    fn pid(&self) -> Option<u32> {
        self.process.pid()
    }

    fn exited(&self) -> bool {
        self.process.exited()
    }

    fn kill(self: Box<Self>) {
        self.process.kill();
    }

    fn finish(self: Box<Self>) -> Finish {
        let Running { process, alive } = *self;
        match process.finish() {
            Finish::Unknown(process) => Finish::Unknown(Box::new(Running { process, alive })),
            done => done,
        }
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use std::os::fd::AsFd;

    use vtium_image::decode::{Medium, Reply, Request};

    use super::*;

    /// A console's session, which a helper whose socket was passed in
    /// does not read.
    fn session() -> Session {
        Session {
            child: None,
            pty_owner: Ok(0),
        }
    }

    /// A request for the PNG of `medium`.
    fn request(medium: Medium) -> Request {
        Request {
            medium,
            offset: 0,
            max: 0,
            min: 0,
            inflate: false,
            png: true,
            exact: false,
            discard: false,
            any_image: false,
            frames: None,
            pixels: None,
            largest: (100, 100),
            largest_bytes: 1 << 20,
            fit: None,
        }
    }

    /// A socket pair: the end a helper would hold, and the one passed in.
    fn pair() -> (OwnedFd, OwnedFd) {
        rustix::net::socketpair(
            rustix::net::AddressFamily::UNIX,
            rustix::net::SocketType::SEQPACKET,
            rustix::net::SocketFlags::CLOEXEC,
            None,
        )
        .unwrap()
    }

    // A picture that reads a file is refused on a helper granted inline
    // bytes alone, with the reply vtium in one process gives a file
    // before login, and nothing reaches the helper; inline bytes go to
    // it. Once a helper granted files serves the console, as after a
    // login, a file goes to it.
    //
    // References:
    // - ADR-1101 D2: a file before login is refused.
    #[test]
    fn a_file_is_refused_on_a_helper_granted_inline_bytes_alone() {
        let granted = Granted::default();
        let mut host = granted.host();
        let file = request(Medium::File(b"/etc/hostname".to_vec()));
        let inline = request(Medium::Direct(vec![1, 2, 3]));
        let (helper, passed) = pair();
        granted.give(Some(passed), false);
        assert_eq!(host.send(&file, &session()).unwrap_err(), Reply::Unreadable);
        assert!(!readable(helper.as_fd()), "the helper got no request");
        host.send(&inline, &session()).unwrap();
        assert!(readable(helper.as_fd()), "inline bytes reach the helper");
        // the helper ends, and one granted files comes
        drop(helper);
        host.stop();
        let (helper, passed) = pair();
        granted.give(Some(passed), true);
        host.send(&file, &session()).unwrap();
        assert!(readable(helper.as_fd()), "the file reaches the helper");
    }

    /// Whether a request waits on `socket`.
    fn readable(socket: BorrowedFd<'_>) -> bool {
        let mut fds = [rustix::event::PollFd::new(
            &socket,
            rustix::event::PollFlags::IN,
        )];
        let now = rustix::event::Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        rustix::event::poll(&mut fds, Some(&now)).unwrap() > 0
    }
}
