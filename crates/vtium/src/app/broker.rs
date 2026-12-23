//! The drawing process's side of the privilege split's process jobs.
//!
//! Under the split, vtium's root process starts every process vtium runs,
//! and the drawing process asks it over their socket: a console's session,
//! a power key, a session's hangup and `SIGWINCH`. The root process
//! answers each request that waits for an answer, and it also sends orders
//! no request asked for: a session's or a helper's exit, `vtium blank`,
//! `vtium wake`, stop, and a reload.
//!
//! The root process owns the reload under the split, since systemd sends
//! SIGHUP to it. Once it has read vtium.conf and found that the file
//! applies, it orders the drawing process to reload, with the file's bytes
//! in a sealed memory file. The drawing process applies those bytes as
//! vtium in one process applies the file it reads, and answers with the
//! keys that wait, or why the file did not apply.
//!
//! The root process owns the control socket too, so it takes a trial of a
//! candidate configuration there, checks and reads the candidate, and
//! orders the drawing process to try it, with the candidate's bytes in a
//! sealed memory file. The drawing process serves the trial as vtium in
//! one process serves it (`conf_trial.rs`): the notice, the count, the
//! keys and the limits. It serves the trial over a socket pair of its
//! own, whose far end stands for the trial's connection, and relays each
//! line it says there to the root process as a typed answer, which the
//! root process says on the real connection. The root process's orders to
//! go back or to keep the candidate end the trial.
//!
//! The drawing process has one socket to the root process, so one reader
//! takes every order from it: the protocol crate's [`Courier`], which the
//! VT's backend shares. A request that waits for its answer blocks until
//! that answer comes, and the courier keeps each other order it reads
//! meanwhile for the loop, which takes them in the order they came.
//!
//! References:
//! - ADR-1400 D4, "What the broker does": the requests and the orders of
//!   the process jobs.
//! - ADR-1400 D4, "The device protocol": one socket, fixed-size messages
//!   and descriptors passed with them.
//! - ADR-1406 D8: the root process reads the file once, and the drawing
//!   process applies the same bytes and answers.
//! - ADR-1401 D12: the trial, its notice and keys, and its answers on the
//!   control socket.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::path::Path;
use std::process::ExitStatus;
use std::rc::Rc;
use std::sync::mpsc;

use vtium_broker_protocol::{
    Candidate, ConfFile, ConsoleRef, Courier, Display, Got, Grid, Head, HeadActive, Helper,
    Identified, KeySet, Link, NotApplied, NotTried, Order, PowerKey, Reloaded, Request,
    SESSIONS_END_MAX, STATE_PART_MAX, Status, TrialAnswer, TrialKind,
};
use vtium_platform::calloop::generic::Generic;
use vtium_platform::calloop::ping::make_ping;
use vtium_platform::calloop::{Interest, Mode, PostAction};
#[cfg(feature = "images")]
use vtium_platform::image_helper;
use vtium_platform::pty::{Pty, Remote, Size};
use vtium_platform::vt::BrokerVt;
use vtium_settings::control::{HeadAnswer, IdentifyAnswer};

use super::reload::{Refused, Waits};
use super::{App, Exit, words};
use crate::blank;
use crate::child::Display as SessionDisplay;
use crate::helper::Launched;

/// Asks the root process behind `courier` for the session of `console`
/// at `size`, with the two hints, and gives the pty's master, or `None`
/// when the root process keeps it for the console's session process.
pub fn open_session(
    courier: &Courier,
    console: &ConsoleRef,
    size: Size,
    display: SessionDisplay,
    truecolor: bool,
) -> io::Result<Option<OwnedFd>> {
    let request = Request::OpenSession {
        console: console.clone(),
        grid: Grid {
            cols: size.cols,
            rows: size.rows,
            cell_width: size.cell_width,
            cell_height: size.cell_height,
        },
        display: match display {
            SessionDisplay::Kms => Display::Kms,
            SessionDisplay::Fbdev => Display::Fbdev,
        },
        truecolor,
    };
    let answers = |o: &Order| matches!(o, Order::Pty { console: c, .. } if c == console);
    match courier.call(&request, answers)? {
        (
            Order::Pty {
                opened: Ok(()),
                master: true,
                ..
            },
            Some(master),
        ) => Ok(Some(master)),
        (
            Order::Pty {
                opened: Ok(()),
                master: false,
                ..
            },
            None,
        ) => Ok(None),
        (
            Order::Pty {
                opened: Err(errno), ..
            },
            _,
        ) => Err(io::Error::from_raw_os_error(i32::from(errno.0))),
        _ => Err(io::Error::other(words::ROOT_PROCESS_ANSWERED_SESSIONS)),
    }
}

/// A session the root process opened for a console.
pub(super) enum Opened {
    /// The pty the session runs on, whose master the root process passed.
    Pty(Box<Pty>),
    /// The session runs on a pty that the console's session process
    /// holds alone, and the root process, which started it, hangs it up
    /// through this.
    #[cfg(feature = "session-processes")]
    Elsewhere(Box<dyn Remote>),
}

/// `status`, as the process's own exit status would read it.
fn exit_status(status: Status) -> ExitStatus {
    use std::os::unix::process::ExitStatusExt;
    ExitStatus::from_raw(match status {
        Status::Code(code) => i32::from(code) << 8,
        Status::Signal(signal) => i32::from(signal),
    })
}

/// The root process, as the process that started a console's session: it
/// hangs the session up for the drawing process.
struct Starter {
    courier: Rc<Courier>,
    console: ConsoleRef,
    /// Where the console's session process's end is held, which goes with
    /// the session.
    #[cfg(feature = "session-processes")]
    root: Option<Rc<RootHelpers>>,
}

impl Remote for Starter {
    fn hang_up(&self) {
        #[cfg(feature = "session-processes")]
        if let Some(root) = &self.root {
            root.session_ends.borrow_mut().remove(&self.console);
        }
        let request = Request::CloseSession {
            console: self.console.clone(),
        };
        if let Err(e) = self.courier.send(&request) {
            words::cannot_ask_root_process(&e, crate::log_to::warn("broker"));
        }
    }
}

/// The helpers that vtium's root process starts for the drawing process:
/// the next id to name one by, and where each one's exit status goes once
/// the root process reports it.
///
/// References:
/// - ADR-1400 D4, "What the broker does": the broker starts and stops the
///   helpers, passes each helper's socket and reports each exit.
pub struct RootHelpers {
    courier: Rc<Courier>,
    next: Cell<u32>,
    waiting: RefCell<BTreeMap<u32, mpsc::Sender<ExitStatus>>>,
    /// This process's end of each console's session process's socket,
    /// from its start until the console takes it, and while a console
    /// whose session runs in this process has one.
    #[cfg(feature = "session-processes")]
    session_ends: RefCell<BTreeMap<ConsoleRef, OwnedFd>>,
    /// The id of the image helper each console's session process was
    /// given last, which is stopped before the next starts.
    #[cfg(all(feature = "session-processes", feature = "images"))]
    image_helpers: RefCell<BTreeMap<ConsoleRef, u32>>,
}

impl RootHelpers {
    pub fn new(courier: Rc<Courier>) -> RootHelpers {
        RootHelpers {
            courier,
            next: Cell::new(1),
            waiting: RefCell::default(),
            #[cfg(feature = "session-processes")]
            session_ends: RefCell::default(),
            #[cfg(all(feature = "session-processes", feature = "images"))]
            image_helpers: RefCell::default(),
        }
    }

    /// Asks the root process for the session process of `console`, whose
    /// session is open, and holds this process's end of its socket.
    ///
    /// References:
    /// - ADR-1400 D4, "One process for each session".
    #[cfg(feature = "session-processes")]
    fn start_session_process(&self, console: &ConsoleRef) {
        let request = Request::StartSessionProcess {
            console: console.clone(),
        };
        let answers =
            |o: &Order| matches!(o, Order::SessionProcess { console: c, .. } if c == console);
        match self.courier.call(&request, answers) {
            Ok((
                Order::SessionProcess {
                    started: Ok(()), ..
                },
                Some(end),
            )) => {
                self.session_ends.borrow_mut().insert(console.clone(), end);
            }
            Ok((order, _)) => words::root_process_started_session(
                console.head.as_str(),
                console.console,
                &order,
                crate::log_to::warn("broker"),
            ),
            Err(e) => words::cannot_ask_root_process_2(&e, crate::log_to::warn("broker")),
        }
    }

    /// Starts an image helper for the session process of `console`, of
    /// `max_bytes` and `largest_file`, once the console's earlier one is
    /// stopped, and gives this process's end of its socket and whether
    /// the helper may read files. The root process is asked first for a
    /// helper that may read a file a picture names. It refuses that one
    /// with `EACCES` before anyone has logged in, as vtium in one process
    /// refuses a file before login, and the helper then starts for inline
    /// bytes alone, as the pre-login account.
    #[cfg(all(feature = "session-processes", feature = "images"))]
    fn start_image_for(
        &self,
        console: &ConsoleRef,
        max_bytes: u64,
        largest_file: u64,
    ) -> io::Result<(OwnedFd, bool)> {
        if let Some(earlier) = self.image_helpers.borrow_mut().remove(console) {
            self.stop(earlier);
        }
        let image = |file| Helper::Image {
            console: console.clone(),
            max_bytes,
            largest_file,
            file,
        };
        let (launched, files) = match self.start(image(true)) {
            Err(e) if e.raw_os_error() == Some(libc::EACCES) => (self.start(image(false))?, false),
            started => (started?, true),
        };
        self.image_helpers
            .borrow_mut()
            .insert(console.clone(), launched.id);
        Ok((launched.socket, files))
    }

    /// Takes this process's end of `console`'s session process's socket.
    #[cfg(feature = "session-processes")]
    fn take_session_end(&self, console: &ConsoleRef) -> Option<OwnedFd> {
        self.session_ends.borrow_mut().remove(console)
    }

    /// The root process started `console`'s session process again, with
    /// the end `end` of its new socket, or it ended for good.
    #[cfg(feature = "session-processes")]
    fn session_process(&self, console: ConsoleRef, end: Option<OwnedFd>) {
        let mut ends = self.session_ends.borrow_mut();
        match end {
            Some(end) => ends.insert(console, end),
            None => ends.remove(&console),
        };
    }

    /// Asks the root process to start a helper of `kind`, and gives the
    /// id it runs under, this process's end of its socket, and where its
    /// exit status comes once the root process has reaped it.
    pub fn start(&self, kind: Helper) -> io::Result<Launched> {
        let id = self.next.get();
        // ids are never 0, and one wraps only after 2^32 starts
        self.next.set(id.checked_add(1).unwrap_or(1));
        let request = Request::StartHelper { helper: id, kind };
        let answers = |o: &Order| matches!(o, Order::Helper { helper, .. } if *helper == id);
        match self.courier.call(&request, answers)? {
            (
                Order::Helper {
                    started: Ok(()), ..
                },
                Some(socket),
            ) => {
                let (tell, exit) = mpsc::channel();
                self.waiting.borrow_mut().insert(id, tell);
                Ok(Launched { id, socket, exit })
            }
            (
                Order::Helper {
                    started: Err(errno),
                    ..
                },
                _,
            ) => Err(io::Error::from_raw_os_error(i32::from(errno.0))),
            _ => Err(io::Error::other(words::ROOT_PROCESS_ANSWERED_WITHOUT)),
        }
    }

    /// Asks the root process to stop helper `id`. Its exit is reported
    /// when the root process reaps it.
    pub fn stop(&self, id: u32) {
        if let Err(e) = self.courier.send(&Request::StopHelper { helper: id }) {
            words::cannot_ask_root_process_3(&e, crate::log_to::warn("broker"));
        }
    }

    /// The root process reaped helper `id`, which ended with `status`.
    fn exited(&self, id: u32, status: Status) {
        if let Some(tell) = self.waiting.borrow_mut().remove(&id) {
            // the helper's reader may have gone already
            let _ = tell.send(exit_status(status));
        }
    }
}

impl crate::helper::Root for RootHelpers {
    fn start_font(&self) -> io::Result<Launched> {
        self.start(Helper::Font)
    }

    fn stop(&self, id: u32) {
        RootHelpers::stop(self, id);
    }
}

/// The image helpers of one console, which vtium's root process starts
/// for each request as the account its rules choose.
///
/// References:
/// - ADR-1400 D4, "What the broker does": the broker chooses each image
///   helper's user.
/// - ADR-1101 D2: the image helper runs as the session's user.
#[cfg(feature = "images")]
pub struct ImagesThroughRoot {
    helpers: Rc<RootHelpers>,
    serves: Serves,
    /// The root process has no image helper to start, as it answered once.
    none: bool,
}

/// What the helpers that an [`ImagesThroughRoot`] starts serve.
#[cfg(feature = "images")]
enum Serves {
    /// One console's pictures, as the console's session's user.
    Console(ConsoleRef),
    /// A head's login picture, as the pre-login account, before any of the
    /// head's sessions opens. The root process sets the helper's limits
    /// itself, so this process names only the head.
    Login(Head),
}

#[cfg(feature = "images")]
impl ImagesThroughRoot {
    pub fn new(helpers: Rc<RootHelpers>, console: ConsoleRef) -> ImagesThroughRoot {
        ImagesThroughRoot {
            helpers,
            serves: Serves::Console(console),
            none: false,
        }
    }

    /// The helpers of head `head`'s login picture.
    pub fn login_picture(helpers: Rc<RootHelpers>, head: Head) -> ImagesThroughRoot {
        ImagesThroughRoot {
            helpers,
            serves: Serves::Login(head),
            none: false,
        }
    }
}

#[cfg(feature = "images")]
impl image_helper::Launch for ImagesThroughRoot {
    /// The root process chooses the account itself. This process tells a
    /// change of account by the owner of the console's pty, which `login`
    /// changes when someone logs in, so a helper of the prompt's account
    /// never serves the user's session.
    fn account(
        &mut self,
        session: &image_helper::Session,
        _: bool,
    ) -> (
        Result<image_helper::Account, image_helper::Refusal>,
        Option<(u32, u32)>,
    ) {
        let account = match &session.pty_owner {
            Ok(owner) => Ok(image_helper::Account {
                uid: *owner,
                gid: *owner,
                groups: None,
            }),
            Err(why) => Err(image_helper::Refusal::NoAccount(
                words::ptys_owner_cannot_read(why),
            )),
        };
        (account, None)
    }

    fn can_start(&self) -> bool {
        !self.none
    }

    fn start(
        &mut self,
        _: &image_helper::Account,
        file: bool,
        max_bytes: u64,
        largest_file: u64,
    ) -> Result<Box<dyn image_helper::Process>, String> {
        let kind = match &self.serves {
            Serves::Console(console) => Helper::Image {
                console: console.clone(),
                max_bytes,
                largest_file,
                file,
            },
            Serves::Login(head) => Helper::LoginPicture { head: head.clone() },
        };
        match self.helpers.start(kind) {
            Ok(launched) => Ok(Box::new(RootImage {
                helpers: Rc::clone(&self.helpers),
                launched,
                ended: Cell::new(None),
                stopped: Cell::new(false),
            })),
            Err(e) => {
                if e.raw_os_error() == Some(libc::ENOEXEC) {
                    self.none = true;
                }
                Err(words::root_process_starts_image(&e))
            }
        }
    }
}

/// An image helper that vtium's root process started, reaps and reports.
#[cfg(feature = "images")]
struct RootImage {
    helpers: Rc<RootHelpers>,
    launched: Launched,
    /// Its exit status, once the root process has reported it.
    ended: Cell<Option<ExitStatus>>,
    /// Whether this process has asked the root process to stop it.
    stopped: Cell<bool>,
}

#[cfg(feature = "images")]
impl RootImage {
    fn status(&self) -> Option<ExitStatus> {
        if self.ended.get().is_none() {
            self.ended.set(self.launched.exit.try_recv().ok());
        }
        self.ended.get()
    }

    fn stop(&self) {
        if !self.stopped.replace(true) {
            self.helpers.stop(self.launched.id);
        }
    }
}

#[cfg(feature = "images")]
impl std::fmt::Debug for RootImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RootImage")
            .field("id", &self.launched.id)
            .finish_non_exhaustive()
    }
}

#[cfg(feature = "images")]
impl image_helper::Process for RootImage {
    fn socket(&self) -> std::os::fd::BorrowedFd<'_> {
        self.launched.socket.as_fd()
    }

    fn pid(&self) -> Option<u32> {
        None
    }

    fn exited(&self) -> bool {
        self.status().is_some()
    }

    fn kill(self: Box<Self>) {
        self.stop();
    }

    /// A helper that closed its socket but still runs is stopped, as
    /// this process stops its own, and its end is known once the root
    /// process reports it.
    fn finish(self: Box<Self>) -> image_helper::Finish {
        match self.status() {
            Some(status) if status.success() => image_helper::Finish::Clean,
            Some(_) => image_helper::Finish::Failed,
            None => {
                self.stop();
                image_helper::Finish::Unknown(self)
            }
        }
    }
}

/// What makes each image host under the privilege split: a host whose
/// helpers vtium's root process at `root` starts, for one console or for
/// the head's login picture, so this process never starts one as its own
/// account. A head whose name the protocol cannot carry gets a host that
/// answers as with no helper.
///
/// References:
/// - ADR-1400 D4, "What the broker does": the broker starts each image
///   helper at the drawer's request and chooses its user.
/// - ADR-1400 D4, the note of 2026-11-25 on the login picture: the broker
///   starts the login picture's helper as the pre-login account.
#[cfg(feature = "images")]
fn images_through_root(root: Rc<RootHelpers>) -> crate::head::images::Helpers {
    use crate::head::images::Host;
    Rc::new(move |head, host| {
        let launch = match host {
            Host::Console(id) => console_ref(head, id)
                .map(|console| ImagesThroughRoot::new(Rc::clone(&root), console)),
            Host::LoginPicture => {
                head_ref(head).map(|head| ImagesThroughRoot::login_picture(Rc::clone(&root), head))
            }
        };
        let host = match launch {
            Ok(launch) => image_helper::ImageHost::launched(Box::new(launch)),
            Err(e) => {
                words::head_starts_image_helper(head, host, &e, crate::log_to::warn("broker"));
                image_helper::ImageHost::new(None, None)
            }
        };
        Box::new(host)
    })
}

/// The protocol's name of head `head`'s console `id`, or an error for a
/// head name the protocol cannot carry, which vtium.conf never gives.
pub(super) fn console_ref(head: &str, id: u64) -> io::Result<ConsoleRef> {
    Ok(ConsoleRef {
        head: head_ref(head)?,
        console: id,
    })
}

/// The protocol's name of head `head`, or an error for a name the protocol
/// cannot carry, which vtium.conf never gives.
fn head_ref(head: &str) -> io::Result<Head> {
    Head::new(head)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, words::HEADS_NAME_ONE_CONF))
}

/// Holds off reloads and other trials in the root process while a
/// console tries a look. The guard lives with the saved configuration.
pub(super) struct LookTrial {
    courier: Rc<Courier>,
    trial: u32,
}

impl LookTrial {
    /// Ask before replacing the installed file's reader. If the wait
    /// fails, dropping the guard cancels even a grant still in transit.
    pub(super) fn reserve(courier: &Rc<Courier>) -> Result<Self, super::conf_trial::NotTried> {
        let trial = NEXT_LOOK.with(|next| next.replace(next.get().checked_add(1).unwrap_or(1)));
        let guard = || Self {
            courier: Rc::clone(courier),
            trial,
        };
        let reply = courier.call(
            &Request::LookTrial { trial },
            |o| matches!(o, Order::LookTrial { trial: id, .. } if *id == trial),
        );
        match reply {
            Ok((Order::LookTrial { allowed: true, .. }, _)) => Ok(guard()),
            Ok(_) => Err(super::conf_trial::NotTried::Running),
            Err(e) => {
                log::warn!(target: "broker", "{}", words::trial_not_answered(&e));
                drop(guard());
                Err(super::conf_trial::NotTried::Running)
            }
        }
    }
}

impl Drop for LookTrial {
    fn drop(&mut self) {
        let request = Request::LookTrialEnd { trial: self.trial };
        while let Err(e) = self.courier.send(&request) {
            if e.kind() != io::ErrorKind::Interrupted {
                log::warn!(target: "broker", "{}", words::trial_not_answered(&e));
                break;
            }
        }
    }
}

/// The longest line a trial's connection carries: `ok` and an item for
/// each key of vtium's key table, with room to spare.
const RELAY_MAX: usize = 16 * 1024;

thread_local! {
    /// vtium.conf's bytes that the root process passed with its reload or
    /// trial order, which the reader of [`from_root_or`] gives while the
    /// drawing process applies that order.
    static FROM_ROOT: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
    /// A late answer to one request must never admit another look trial.
    static NEXT_LOOK: Cell<u32> = const { Cell::new(1) };
}

#[cfg(test)]
thread_local! {
    /// The next socket pair a trial is relayed over fails, as one does
    /// when the process has no file descriptor left: a test's seam.
    static RELAY_FAILS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A reader of vtium.conf for the drawing process, which gives the bytes
/// its root process passed while it applies the root process's reload or
/// trial order, and reads through `read` otherwise, as at a session's end. The
/// root process reads the file once for a reload, so both processes apply
/// one version of it, whatever changes on disk meanwhile.
///
/// References:
/// - ADR-1406 D8: the root process hands the drawing process the bytes it read.
pub fn from_root_or(
    read: fn(&Path) -> io::Result<Option<Vec<u8>>>,
) -> impl FnMut(&Path) -> io::Result<Option<Vec<u8>>> {
    move |path| match FROM_ROOT.with(|bytes| bytes.borrow_mut().take()) {
        Some(bytes) => Ok(Some(bytes)),
        None => read(path),
    }
}

/// What a reload in this process did, as the drawing process answers its
/// root process: the heads kept for their sessions, each of which goes in
/// a [`Request::SessionsEnd`] of its own, and then the answer, with the
/// changed keys that wait by their place in vtium's key table and the
/// count of those heads, or why the file did not apply. The answer names
/// at most [`SESSIONS_END_MAX`] heads, and a name the protocol cannot
/// carry is left out, as vtium.conf allows none.
fn answer(reloaded: &super::reload::Reloaded) -> (Vec<Head>, Reloaded) {
    match reloaded {
        Ok(waiting) => {
            let mut next_session = KeySet::default();
            let mut restart = KeySet::default();
            let mut kept = Vec::new();
            for (when, name) in waiting {
                let keys = match when {
                    Waits::NextSession => &mut next_session,
                    Waits::Restart => &mut restart,
                    Waits::SessionsEnd => {
                        if let Some(head) = Head::new(name)
                            && kept.len() < usize::from(SESSIONS_END_MAX)
                        {
                            kept.push(head);
                        }
                        continue;
                    }
                };
                if let Some(n) = crate::config::KEYS
                    .iter()
                    .position(|k| k.name == *name)
                    .and_then(|n| u16::try_from(n).ok())
                {
                    keys.insert(n);
                }
            }
            let sessions_end = u8::try_from(kept.len()).unwrap_or(SESSIONS_END_MAX);
            (
                kept,
                Reloaded::Applied {
                    next_session,
                    restart,
                    sessions_end,
                },
            )
        }
        Err(why) => (
            Vec::new(),
            Reloaded::NotApplied(match why {
                Refused::Invalid => NotApplied::Invalid,
                Refused::Untrusted => NotApplied::Untrusted,
                Refused::Missing => NotApplied::Missing,
                Refused::ClosedPolicy => NotApplied::ClosedPolicy,
            }),
        ),
    }
}

/// The drawing process's courier to the root process at the other end
/// of `link`, and the VT numbered `vt` through that root process, which
/// the drawing process opens no tty for. The VT goes to [`App::new`] and
/// the courier to [`App::set_broker`].
pub fn through_broker(link: Link, vt: u16) -> (Rc<Courier>, BrokerVt) {
    let courier = Rc::new(Courier::new(link));
    let vt = BrokerVt::new(Rc::clone(&courier), vt);
    (courier, vt)
}

/// The drawing process's word to the root process that its loop still
/// turns: [`Request::Ready`], the word it sends at its start, sent again
/// at half the interval that the root process gives in `env`
/// ([`crate::survive::notify::DRAWER_WATCHDOG`]). The root process passes
/// each one on to systemd's watchdog, so a hung drawing process starves
/// the watchdog as a hung vtium in one process does. `None` when the root
/// process gives no interval, as without systemd's watchdog.
///
/// References:
/// - ADR-1500 D7, the note of 2026-11-29: the watchdog, and the word
///   through the root process under the split.
pub fn drawer_watchdog(
    env: &[(std::ffi::OsString, std::ffi::OsString)],
    courier: &Rc<Courier>,
    now: std::time::Instant,
) -> Option<crate::survive::notify::Watchdog> {
    let interval = crate::survive::notify::interval(env, crate::survive::notify::DRAWER_WATCHDOG)?;
    let courier = Rc::clone(courier);
    Some(crate::survive::notify::Watchdog::new(
        interval,
        now,
        Box::new(move || courier.send(&Request::Ready)),
    ))
}

impl App {
    /// Makes the root process that `courier` reaches start this vtium's
    /// sessions and run its power keys, and takes the root process's
    /// orders through the loop: the VT's to the VT through the root
    /// process, the rest here. The courier pings the loop for the orders a
    /// call left in its queue.
    pub fn set_broker(&mut self, courier: Rc<Courier>) -> io::Result<()> {
        let watched = courier.as_fd().try_clone_to_owned()?;
        self.handle
            .insert_source(
                Generic::new(watched, Interest::READ, Mode::Level),
                |_, _, app: &mut App| {
                    app.take_orders();
                    Ok(PostAction::Continue)
                },
            )
            .map_err(|e| io::Error::other(e.error))?;
        // Orders a call left in the courier's queue do not make the socket
        // readable, so the courier pings the loop for them.
        let (ping, queued) = make_ping()?;
        self.handle
            .insert_source(queued, |(), &mut (), app: &mut App| app.take_orders())
            .map_err(|e| io::Error::other(e.error))?;
        courier.on_queued(Box::new(move || ping.ping()));
        let root = Rc::new(RootHelpers::new(Rc::clone(&courier)));
        self.font_root = Some(Rc::clone(&root) as Rc<dyn crate::helper::Root>);
        #[cfg(feature = "images")]
        self.set_image_helpers(Some(images_through_root(Rc::clone(&root))));
        self.root_helpers = Some(root);
        // The font helper runs as `nobody` for the root process, so the
        // files of root, which vtium runs as, pass its trust rule beside
        // the system's, and not those of the drawing process's account.
        self.launcher = self
            .launcher
            .clone()
            .map(|l| l.with_active(0, &crate::font::gate().batch));
        self.broker = Some(courier);
        // The root process writes the state file the drawing process sends.
        self.state_out = super::state::Out::Broker;
        self.state_due = true;
        Ok(())
    }

    /// Waits for the root process to name the consoles whose sessions an
    /// earlier vtium kept, which it does once at the start, ending with
    /// [`Order::KeptEnd`], and gives them to the seat. vtium calls it once,
    /// after [`App::set_survival`] and before any head starts, so each
    /// head that has kept consoles opens them at its start. Every other
    /// order that comes meanwhile waits for the loop. Without an answer,
    /// the heads start as if nothing was kept, and the kept sessions wait
    /// in the root process for the next vtium.
    ///
    /// References:
    /// - ADR-1400 D4, "What the broker does": the broker keeps the pty
    ///   masters through a restart.
    pub fn take_kept_from_root(&mut self) {
        let Some(courier) = self.broker.clone() else {
            return;
        };
        let mut names = Vec::new();
        loop {
            match courier.wait(|o| matches!(o, Order::Kept { .. } | Order::KeptEnd)) {
                Ok((Order::Kept { console }, _)) => names.push(crate::survive::Name::new(
                    console.head.as_str(),
                    console.console,
                )),
                Ok(_) => break,
                Err(e) => {
                    words::root_process_did_name(&e, crate::log_to::warn("broker"));
                    break;
                }
            }
        }
        self.kept_by_root(names);
    }

    /// Asks the root process for the session of head `h`'s console `id`
    /// at `size`, and makes a pty of the master it passes. Where it keeps
    /// the master for the console's session process, which it starts now,
    /// the session runs there, and only the process that started it is
    /// given.
    pub(super) fn broker_session(
        &self,
        courier: &Rc<Courier>,
        h: usize,
        id: u64,
        size: Size,
        display: SessionDisplay,
        truecolor: bool,
    ) -> io::Result<Opened> {
        let head = self
            .heads
            .get(h)
            .map(|head| head.name())
            .unwrap_or_default();
        let console = console_ref(head, id)?;
        let master = open_session(courier, &console, size, display, truecolor)?;
        #[cfg(feature = "session-processes")]
        if let Some(root) = &self.root_helpers {
            root.start_session_process(&console);
        }
        let starter = Box::new(Starter {
            courier: Rc::clone(courier),
            console,
            #[cfg(feature = "session-processes")]
            root: self.root_helpers.clone(),
        });
        match master {
            Some(master) => Pty::passed(master, starter).map(|pty| Opened::Pty(Box::new(pty))),
            #[cfg(feature = "session-processes")]
            None => Ok(Opened::Elsewhere(starter)),
            #[cfg(not(feature = "session-processes"))]
            None => {
                starter.hang_up();
                Err(io::Error::other(words::ROOT_PROCESS_KEPT_PTYS))
            }
        }
    }

    /// The compositor's side of the session process the root process
    /// started for head `h`'s console `id`, once it started one.
    #[cfg(feature = "session-processes")]
    pub(super) fn session_process_of(
        &self,
        h: usize,
        id: u64,
    ) -> Option<crate::head::remote::Remote> {
        let head = self.heads.get(h)?.name();
        let console = console_ref(head, id).ok()?;
        let end = self.root_helpers.as_ref()?.take_session_end(&console)?;
        match vtium_session_protocol::Link::passed(end) {
            Ok(link) => Some(crate::head::remote::Remote::new(link)),
            Err(e) => {
                words::head_console_cannot_use(head, id, &e, crate::log_to::warn("broker"));
                None
            }
        }
    }

    /// Answers each console's session process that asked for an image
    /// helper: the root process starts one for the console, and its
    /// socket goes to the session process, which uses that one helper for
    /// every picture until the helper ends.
    ///
    /// - The console's earlier helper is stopped first. A session process
    ///   asks only once its helper has ended or hung up, and it cannot
    ///   stop one, so a helper whose worker hangs would run on and count
    ///   against the root process's cap on each console's helpers.
    /// - The helper is sized for any request the console's pictures can
    ///   make: the budget of the newest offer, and for its largest file
    ///   that budget and the frames an animation takes past it, the most
    ///   the root process allows. The session process names no request's
    ///   size.
    /// - The helper is started for files once someone has logged in, as
    ///   the session user's account, and for inline bytes alone before, as
    ///   the pre-login account, since the root process refuses a helper
    ///   for files before login. The answer says which, and the session
    ///   process refuses a picture that reads a file on a helper for inline
    ///   bytes alone, as vtium in one process refuses a file before login.
    /// - The answer says that no helper started only when none can start
    ///   for the console, which the session process keeps for the rest of
    ///   the session: with no root process, or when the root process has
    ///   no image helper to start (`ENOEXEC`). A start that fails only for
    ///   now, such as `EAGAIN`, gets no answer, so the session process
    ///   fails that one request at its reply timer and asks again at the
    ///   next picture.
    ///
    /// References:
    /// - ADR-1400 D4, "What the broker does": the broker starts each image helper at the drawer's request and chooses its user.
    /// - ADR-1400 D4, the later note of 2026-12-02 on the image helper's socket in a session process.
    /// - ADR-1101 D2: the image helper runs as the session's user.
    /// - ADR-1102 D1: the frame allowance, a fixed multiple of the budget.
    #[cfg(all(feature = "session-processes", feature = "images"))]
    pub(super) fn image_helper_asks(&mut self) {
        use vtium_broker_protocol::IMAGE_BYTES_MAX;
        let root = self.root_helpers.clone();
        for head in &mut self.heads {
            let name = head.name().to_owned();
            for console in head.consoles_mut() {
                let id = console.id;
                let Some(remote) = console.session.remote_mut() else {
                    continue;
                };
                if !remote.take_image_helper_ask() {
                    continue;
                }
                let budget = remote.budget().clamp(1, IMAGE_BYTES_MAX);
                let largest_file = budget
                    .saturating_mul(vtium_image::FRAME_ALLOWANCE_FACTOR.saturating_add(1))
                    .min(IMAGE_BYTES_MAX);
                let (Some(root), Ok(console)) = (root.as_ref(), console_ref(&name, id)) else {
                    remote.image_helper(None, false);
                    continue;
                };
                match root.start_image_for(&console, budget, largest_file) {
                    // The session process holds the helper's socket, and
                    // the helper ends when that closes.
                    Ok((socket, files)) => remote.image_helper(Some(socket), files),
                    Err(e) if e.raw_os_error() == Some(libc::ENOEXEC) => {
                        words::head_console_root_process(
                            &name,
                            id,
                            &e,
                            crate::log_to::warn("broker"),
                        );
                        remote.image_helper(None, false);
                    }
                    Err(e) => {
                        words::head_console_root_process_2(
                            &name,
                            id,
                            &e,
                            crate::log_to::warn("broker"),
                        );
                    }
                }
            }
        }
    }

    /// Asks the root process to run the power key `key`, which vtium.conf
    /// binds. Returns `false` when this vtium runs as one process.
    pub(super) fn broker_power(&self, key: crate::power::PowerKey) -> bool {
        let Some(courier) = &self.broker else {
            return false;
        };
        let key = match key {
            crate::power::PowerKey::Reboot => PowerKey::Reboot,
            crate::power::PowerKey::PowerOff => PowerKey::PowerOff,
            crate::power::PowerKey::Suspend => PowerKey::Suspend,
        };
        if let Err(e) = courier.send(&Request::Power { key }) {
            words::cannot_ask_root_process_4(&e, crate::log_to::error("broker"));
        }
        true
    }

    /// Takes each order the root process has sent.
    fn take_orders(&mut self) {
        let Some(courier) = self.broker.clone() else {
            return;
        };
        loop {
            match courier.next() {
                Ok(Got::Message(Ok((order, fd)))) if BrokerVt::takes(&order) => {
                    match self.vt.get::<BrokerVt>() {
                        Some(vt) => vt.take(order, fd),
                        None => log::debug!(
                            target: "broker",
                            "vtium's drawing process has no VT through its root process for {order:?}"
                        ),
                    }
                }
                Ok(Got::Message(Ok((order, fd)))) => self.broker_order(order, fd),
                Ok(Got::Message(Err(why))) => {
                    words::drawing_process_ignores_message(why, crate::log_to::warn("broker"))
                }
                Ok(Got::Nothing) => return,
                Ok(Got::Closed) | Err(_) => {
                    // The VT through the root process reports the hangup,
                    // and vtium ends as at a hangup of its own VT.
                    match self.vt.get::<BrokerVt>() {
                        Some(vt) => vt.closed(),
                        None => {
                            log::error!(target: "broker", "{}", words::DRAWING_PROCESS_LOST_ROOT);
                            self.request_exit(Exit::Signal);
                        }
                    }
                    return;
                }
            }
        }
    }

    /// The root process reaped the session of `console`, which ended with
    /// `status`. The console's pty feeds the output the session left to
    /// the console's terminal, and then the console ends as at the exit
    /// of a session vtium started itself, with the session's own status.
    /// A console that has closed since is not looked for.
    ///
    /// References:
    /// - ADR-1400 D4, "What the broker does": the broker reaps every
    ///   process it starts and reports each exit to the drawer.
    fn session_exit(&mut self, console: &ConsoleRef, status: Status) {
        log::debug!(
            target: "broker",
            "display-group {}: console {}: the session ended: {status:?}",
            console.head.as_str(),
            console.console
        );
        let Some(head) = self
            .heads
            .iter_mut()
            .find(|h| h.name() == console.head.as_str())
        else {
            return;
        };
        if let Some(console) = head.console_mut(console.console) {
            console.session.pty_ended(exit_status(status));
        }
    }

    /// The root process gave up on `console`'s session process, which
    /// ended with `status` once too often, and starts it no more. Nothing
    /// reads the console's session now, so the session ends as at its
    /// program's exit, at the turn's exits: it is hung up through the root
    /// process, and the console starts its login again or ends, as the
    /// console's respawn decides. The head shows a notice that says why.
    ///
    /// References:
    /// - ADR-1400, open question 5: the console's session ends, with a notice, once the root process stops starting its session process again.
    #[cfg(feature = "session-processes")]
    fn session_process_gave_up(&mut self, console: &ConsoleRef, status: Status) {
        let Some(head) = self
            .heads
            .iter_mut()
            .find(|h| h.name() == console.head.as_str())
        else {
            return;
        };
        let Some(session) = head
            .console_mut(console.console)
            .map(|c| &mut c.session)
            .filter(|s| s.remote().is_some())
        else {
            return;
        };
        session.session_process_ended(exit_status(status));
        head.add_notice(crate::notice::words::SESSION_PROCESS_GAVE_UP);
    }

    /// The root process started `console`'s session process again, with
    /// `end`, this process's end of the new process's socket. A console
    /// whose session the compositor reads through its session process
    /// takes the new socket: its mirror empties, and the new process is
    /// sent the console's settings, size, focus and whether it shows.
    /// Otherwise the end is held, as for a session process this process
    /// does not read yet.
    ///
    /// References:
    /// - ADR-1400 D4, "When the drawer dies": a new session process starts on the same master, with an empty screen.
    #[cfg(feature = "session-processes")]
    fn session_process_again(&mut self, console: ConsoleRef, end: Option<OwnedFd>) {
        let h = self
            .heads
            .iter()
            .position(|h| h.name() == console.head.as_str());
        let session = h
            .and_then(|h| self.heads.get_mut(h))
            .and_then(|h| h.console_mut(console.console))
            .map(|c| &mut c.session)
            .filter(|s| s.remote().is_some());
        match (session, end) {
            (Some(session), Some(end)) => match vtium_session_protocol::Link::passed(end) {
                Ok(link) => {
                    session.restarted(|remote| remote.restart(link));
                    if let Some(h) = h {
                        self.watch_remote(h, console.console);
                    }
                }
                Err(e) => words::head_console_cannot_use_2(
                    console.head.as_str(),
                    console.console,
                    &e,
                    crate::log_to::warn("broker"),
                ),
            },
            (_, end) => {
                if let Some(root) = &self.root_helpers {
                    root.session_process(console, end);
                }
            }
        }
    }

    /// Acts on one order from the root process.
    fn broker_order(&mut self, order: Order, fd: Option<OwnedFd>) {
        match order {
            Order::Kmsg => {
                if let Some(kmsg) = fd {
                    self.watch_kernel(crate::kernel::System::with_kmsg(kmsg));
                }
            }
            Order::Font(font) => match fd.map(|file| font.read(&file)) {
                Some(Ok((data, pairs))) => {
                    self.set_console_font(vtium_platform::vt::font::ConsoleFont {
                        width: u32::from(font.width),
                        height: u32::from(font.height),
                        charcount: u32::from(font.glyphs),
                        data,
                        unimap: pairs
                            .into_iter()
                            .map(|(unicode, fontpos)| vtium_platform::vt::font::UniPair {
                                unicode,
                                fontpos,
                            })
                            .collect(),
                    });
                }
                Some(Err(e)) => {
                    words::drawing_process_cannot_read(&e, crate::log_to::warn("broker"))
                }
                None => {}
            },
            Order::Blank => self.order(blank::Order::Blank),
            Order::Wake => self.order(blank::Order::Wake),
            Order::Reload(conf) => self.reload_from_root(conf, fd),
            Order::Trial(candidate) => self.trial_from_root(candidate, fd),
            Order::GoBack | Order::Keep if self.ran.as_ref().is_some_and(|r| r.look.is_some()) => {
                // An order queued during the call belongs to an earlier socket trial.
            }
            // The root process heard the connection of the trial that runs
            // close. The trial or preview that runs goes back and answers
            // so, and the root process takes that answer; a preview that `k`
            // kept has answered `ok` already, which the root process takes
            // first, so the drawing process alone decides how it ends.
            Order::GoBack => {
                if self.served().is_some() {
                    let reverted = vtium_settings::control::Answer::Reverted;
                    self.end_back(Some(&reverted), vtium_term::TrialOutcome::Reverted);
                } else {
                    self.go_back();
                }
            }
            // The trial went back at its limit before the order came; the
            // root process, which kept the candidate, reloads at that answer.
            Order::Keep => {
                if !self.keep() {
                    log::info!(
                        target: "broker",
                        "vtium's drawing process went back from the trial before the order to keep it came, and waits for the root process's reload"
                    );
                }
            }
            Order::HeadActive { head } => {
                let answer = match self.head_active(head.as_str()) {
                    HeadAnswer::Ok => HeadActive::Ok,
                    HeadAnswer::NoSuchHead(_) => HeadActive::NoSuchHead,
                    HeadAnswer::Isolated | HeadAnswer::Other(_) => HeadActive::Isolated,
                };
                if let Some(courier) = &self.broker
                    && let Err(e) = courier.send(&Request::HeadActive { answer })
                {
                    log::warn!(target: "broker", "{}", words::head_active_not_answered(&e));
                }
            }
            Order::Identify => {
                let now = (self.clock)();
                let answer = match self.identify(now) {
                    IdentifyAnswer::Ok => Identified::Ok,
                    IdentifyAnswer::OsdOff | IdentifyAnswer::Other(_) => Identified::OsdOff,
                };
                if let Some(courier) = &self.broker
                    && let Err(e) = courier.send(&Request::Identify { answer })
                {
                    log::warn!(target: "broker", "{}", words::identify_not_answered(&e));
                }
            }
            Order::Stop => self.request_exit(Exit::Signal),
            Order::SessionExit { console, status } => self.session_exit(&console, status),
            Order::HelperExit { helper, status } => {
                log::debug!(target: "broker", "helper {helper} ended: {status:?}");
                if let Some(root) = &self.root_helpers {
                    root.exited(helper, status);
                }
            }
            // A session or a helper that the root process started reaches
            // this arm only after the call that asked for it gave up, since
            // a call takes its own answer. Nothing in this process holds
            // what came, but the root process still does, so this process
            // tells it to let the session or the helper go.
            Order::Pty {
                console,
                opened: Ok(()),
                ..
            } => {
                drop(fd);
                self.let_go(&Request::CloseSession { console });
            }
            Order::Helper {
                helper,
                started: Ok(()),
            } => {
                drop(fd);
                self.let_go(&Request::StopHelper { helper });
            }
            #[cfg(feature = "session-processes")]
            Order::SessionProcess {
                console,
                started: Ok(()),
            } => self.session_process_again(console, fd),
            #[cfg(feature = "session-processes")]
            Order::SessionProcessEnd { console, status } => {
                words::head_console_session_process(
                    console.head.as_str(),
                    console.console,
                    status,
                    crate::log_to::warn("broker"),
                );
                self.session_process_gave_up(&console, status);
                if let Some(root) = &self.root_helpers {
                    root.session_process(console, None);
                }
            }
            other => log::debug!(
                target: "broker",
                "vtium's drawing process ignores the order {other:?}"
            ),
        }
    }

    /// Applies the reload the root process ordered, from the bytes of
    /// vtium.conf in `file`, and answers what it did. The reload runs
    /// between two turns of the loop, as the loop takes the order. A file
    /// this process cannot read changes nothing, and the answer says that
    /// vtium cannot read it.
    fn reload_from_root(&mut self, conf: ConfFile, file: Option<OwnedFd>) {
        let read = file.map_or_else(
            || Err(io::Error::from(io::ErrorKind::NotFound)),
            |file| conf.read(&file),
        );
        let reloaded = match read {
            Ok(bytes) => {
                FROM_ROOT.with(|slot| *slot.borrow_mut() = Some(bytes));
                let reloaded = self.reload();
                // a seat with no reader leaves the bytes untaken
                FROM_ROOT.with(|slot| slot.borrow_mut().take());
                answer(&reloaded)
            }
            Err(e) => {
                log::warn!(target: "broker", "{}", words::reload_not_read(&e));
                (Vec::new(), Reloaded::NotApplied(NotApplied::Untrusted))
            }
        };
        let (kept, reloaded) = reloaded;
        let Some(courier) = &self.broker else {
            return;
        };
        let sent = kept
            .into_iter()
            .map(|head| Request::SessionsEnd { head })
            .chain([Request::Reloaded(reloaded)])
            .try_for_each(|request| courier.send(&request));
        if let Err(e) = sent {
            log::warn!(target: "broker", "{}", words::reload_not_answered(&e));
        }
    }

    /// Tries the candidate the root process ordered, from the bytes of its
    /// vtium.conf in `file`, as vtium in one process tries the candidate a
    /// request on its control socket asks for. This process checks the
    /// staged files itself too, as it would read the batch file from its
    /// place: it tries the candidate only where it finds the files as the
    /// root process found them, with or without a batch. It serves the
    /// trial over a socket pair, and [`App::relay_trial`] passes on each
    /// line said there. A trial this process cannot serve changes nothing,
    /// and its answer says why.
    fn trial_from_root(&mut self, candidate: Candidate, file: Option<OwnedFd>) {
        let trial = candidate.trial;
        let read = file.map_or_else(
            || Err(io::Error::from(io::ErrorKind::NotFound)),
            |file| candidate.conf.read(&file),
        );
        let bytes = match read {
            Ok(bytes) => bytes,
            Err(e) => {
                log::warn!(target: "broker", "{}", words::trial_not_read(&e));
                self.tell_trial(trial, TrialAnswer::NotTried(NotTried::NoCandidate));
                return;
            }
        };
        let staged = self.run_dir.candidate().map(|c| c.batch.is_some());
        if staged != Some(candidate.batch) {
            log::warn!(target: "broker", "{}", words::TRIAL_NOT_AS_STAGED);
            self.tell_trial(trial, TrialAnswer::NotTried(NotTried::NoCandidate));
            return;
        }
        let ours = match self.relay_trial(trial) {
            Ok(ours) => ours,
            Err(e) => {
                log::warn!(target: "broker", "{}", words::trial_not_served(&e));
                // the candidate never applied, so it was not tried, and the
                // root process restarts for none
                self.tell_trial(trial, TrialAnswer::NotTried(NotTried::NoCandidate));
                return;
            }
        };
        let request = match candidate.kind {
            TrialKind::Trial => crate::control::Request::Trial,
            TrialKind::Preview => crate::control::Request::Preview(candidate.session.map(|c| {
                vtium_settings::control::Session {
                    head: c.head.as_str().to_owned(),
                    console: c.console,
                }
            })),
        };
        let now = (self.clock)();
        FROM_ROOT.with(|slot| *slot.borrow_mut() = Some(bytes));
        self.serve_trial(vec![(request, crate::control::Asked::on(ours))], now);
        // a trial refused before its candidate was read leaves the bytes
        FROM_ROOT.with(|slot| slot.borrow_mut().take());
    }

    /// Makes the socket pair over which this process serves trial `trial`,
    /// and watches its far end in the loop, passing each line said there
    /// on to the root process ([`App::relay_line`]) until the trial's end
    /// closes it. Returns the near end, the trial's connection.
    fn relay_trial(&mut self, trial: u32) -> Result<OwnedFd, String> {
        use rustix::net::{AddressFamily, SocketFlags, SocketType};
        #[cfg(test)]
        if RELAY_FAILS.with(std::cell::Cell::take) {
            return Err(io::Error::from_raw_os_error(libc::EMFILE).to_string());
        }
        let (ours, theirs) = rustix::net::socketpair(
            AddressFamily::UNIX,
            SocketType::SEQPACKET,
            SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
            None,
        )
        .map_err(|e| e.to_string())?;
        self.handle
            .insert_source(
                Generic::new(theirs, Interest::READ, Mode::Level),
                move |_, end, app: &mut App| {
                    let mut bytes = vec![0_u8; RELAY_MAX];
                    loop {
                        match rustix::net::recv(
                            end.as_fd(),
                            &mut bytes,
                            rustix::net::RecvFlags::DONTWAIT,
                        ) {
                            Ok((0, _)) => return Ok(PostAction::Remove),
                            Ok((got, _)) => {
                                let line = String::from_utf8_lossy(bytes.get(..got).unwrap_or(&[]))
                                    .into_owned();
                                app.relay_line(trial, &line);
                            }
                            Err(rustix::io::Errno::INTR) => {}
                            Err(rustix::io::Errno::AGAIN) => return Ok(PostAction::Continue),
                            Err(_) => return Ok(PostAction::Remove),
                        }
                    }
                },
            )
            .map_err(|e| e.error.to_string())?;
        Ok(ours)
    }

    /// Passes `line`, which the trial `trial` said on its connection, on to
    /// the root process as a typed answer: the first `ok`, with the keys
    /// that wait and the heads kept for their sessions, each named before
    /// it as for a reload; `kept`; `error reverted`; `error timed-out`; or
    /// the code of a trial
    /// that was not tried, `runs` among them. A line that says none of these goes nowhere.
    fn relay_line(&mut self, trial: u32, line: &str) {
        use vtium_settings::control::{Answer, Wait};
        let answer = match Answer::parse(line) {
            Answer::Ok(waits) => {
                let waiting = waits
                    .into_iter()
                    .filter_map(|wait| match wait {
                        Wait::NextSession(key) => Some((Waits::NextSession, key)),
                        Wait::Restart(key) => Some((Waits::Restart, key)),
                        Wait::SessionsEnd(head) => Some((Waits::SessionsEnd, head)),
                        Wait::Other(_) => None,
                    })
                    .collect();
                let (kept, applied) = answer(&Ok(waiting));
                let Reloaded::Applied {
                    next_session,
                    restart,
                    sessions_end,
                } = applied
                else {
                    return;
                };
                for head in kept {
                    self.tell_root(&Request::SessionsEnd { head });
                }
                TrialAnswer::Ok {
                    next_session,
                    restart,
                    sessions_end,
                }
            }
            Answer::Kept => TrialAnswer::Kept,
            Answer::Reverted => TrialAnswer::Reverted,
            Answer::TimedOut => TrialAnswer::TimedOut,
            Answer::NoCandidate => TrialAnswer::NotTried(NotTried::NoCandidate),
            Answer::CandidateInvalid => TrialAnswer::NotTried(NotTried::CandidateInvalid),
            Answer::TrialRunning => TrialAnswer::NotTried(NotTried::TrialRunning),
            Answer::NoSupervisor => TrialAnswer::NotTried(NotTried::NoSupervisor),
            Answer::Runs => TrialAnswer::NotTried(NotTried::Runs),
            Answer::NoSession => TrialAnswer::NotTried(NotTried::NoSession),
            Answer::ClosesPolicy => TrialAnswer::NotTried(NotTried::ClosesPolicy),
            other => {
                log::debug!(target: "broker", "vtium's drawing process does not pass {other:?} on to its root process");
                return;
            }
        };
        self.tell_trial(trial, answer);
    }

    /// Sends the state file's text `json` to the root process, which owns
    /// the run directory and writes the file: in parts of at most
    /// [`STATE_PART_MAX`] bytes, then the end. A send that fails is
    /// logged, and the next change sends the whole text again.
    ///
    /// References:
    /// - ADR-1401 D12: the state file.
    /// - ADR-1400 D4: the drawing process asks the root process for what needs root.
    pub(super) fn send_state(&self, json: &str) -> Result<(), ()> {
        let Some(courier) = &self.broker else {
            return Err(());
        };
        json.as_bytes()
            .chunks(STATE_PART_MAX)
            .map(|part| Request::StatePart {
                bytes: part.to_vec(),
            })
            .chain([Request::StateEnd])
            .try_for_each(|request| courier.send(&request))
            .map_err(|e| log::warn!(target: "broker", "{}", words::state_not_sent(&e)))
    }

    /// Tells the root process `answer` about trial `trial`.
    fn tell_trial(&self, trial: u32, answer: TrialAnswer) {
        self.tell_root(&Request::TrialAnswer { trial, answer });
    }

    /// Sends `request`, a step of a trial, to the root process.
    fn tell_root(&self, request: &Request) {
        if let Some(courier) = &self.broker
            && let Err(e) = courier.send(request)
        {
            log::warn!(target: "broker", "{}", words::trial_not_answered(&e));
        }
    }

    /// Asks the root process to close the session or stop the helper in
    /// `request`, which it started after this process stopped waiting.
    fn let_go(&self, request: &Request) {
        log::debug!(target: "broker", "vtium's root process answered after the drawing process stopped waiting, so the drawing process sends {request:?}");
        if let Some(courier) = &self.broker
            && let Err(e) = courier.send(request)
        {
            words::cannot_ask_root_process_5(&e, crate::log_to::warn("broker"));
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
mod tests {
    //! The drawing process's side against a stand-in root process on a
    //! thread of its own, over a real socket. The stand-in checks a
    //! session's request as the root process does: the grid and the cell
    //! within the allowed values, and a head vtium.conf knows.

    use super::*;
    use std::path::PathBuf;

    use vtium_broker_protocol::{CELL_MAX, Errno};
    use vtium_platform::pty::{Erase, open_session as start_on_pty};

    use crate::app::tests::{Still, no_fonts, seat_with, shown};

    /// What the stand-in saw, in order, until the drawing process closed
    /// its socket.
    fn stand_in(link: Link, sends: Vec<Order>) -> std::thread::JoinHandle<Vec<Request>> {
        stand_in_ending(link, sends, None)
    }

    /// [`stand_in`], whose first session it reports ended with `exit`
    /// once it has passed the session's master, when `exit` is given.
    fn stand_in_ending(
        link: Link,
        sends: Vec<Order>,
        exit: Option<Status>,
    ) -> std::thread::JoinHandle<Vec<Request>> {
        stand_in_with(link, sends, exit, None)
    }

    /// [`stand_in`] as the root process of session processes: it keeps
    /// each session's master, and answers a session process's start with
    /// one end of a socket whose other end it holds as the process, or,
    /// when `started` is false, refuses it.
    #[cfg(feature = "session-processes")]
    fn stand_in_processes(link: Link, started: bool) -> std::thread::JoinHandle<Vec<Request>> {
        stand_in_with(link, vec![], None, Some(started))
    }

    fn stand_in_with(
        link: Link,
        sends: Vec<Order>,
        mut exit: Option<Status>,
        processes: Option<bool>,
    ) -> std::thread::JoinHandle<Vec<Request>> {
        std::thread::spawn(move || {
            let mut seen = Vec::new();
            let mut sessions = Vec::new();
            // The stand-in's ends of its session processes' sockets.
            #[cfg(feature = "session-processes")]
            let mut processes_held = Vec::new();
            for order in sends {
                link.order(&order, None).unwrap();
            }
            loop {
                let mut fds = [rustix::event::PollFd::new(
                    &link,
                    rustix::event::PollFlags::IN,
                )];
                let bound = rustix::event::Timespec {
                    tv_sec: 30,
                    tv_nsec: 0,
                };
                assert_eq!(
                    rustix::event::poll(&mut fds, Some(&bound)).unwrap(),
                    1,
                    "the drawer went quiet"
                );
                match link.next_request().unwrap() {
                    Got::Message(Ok(request)) => {
                        if let Request::LookTrial { trial } = &request {
                            // The test sends a reload before the look request.
                            let allowed = seen
                                .iter()
                                .any(|r| matches!(r, Request::Reloaded(Reloaded::Applied { .. })));
                            link.order(
                                &Order::LookTrial {
                                    trial: *trial,
                                    allowed,
                                },
                                None,
                            )
                            .unwrap();
                        }
                        // The stand-in starts no session process, unless it
                        // stands in for the root process of session
                        // processes.
                        if let Request::StartSessionProcess { console } = &request {
                            #[cfg(feature = "session-processes")]
                            let started = (processes == Some(true)).then(|| {
                                let (ours, process) = vtium_session_protocol::Link::pair().unwrap();
                                let order = Order::SessionProcess {
                                    console: console.clone(),
                                    started: Ok(()),
                                };
                                link.order(&order, Some(ours.as_fd())).unwrap();
                                processes_held.push(process);
                            });
                            #[cfg(not(feature = "session-processes"))]
                            let started: Option<()> = None;
                            if started.is_none() {
                                let order = Order::SessionProcess {
                                    console: console.clone(),
                                    started: Err(Errno(38)),
                                };
                                link.order(&order, None).unwrap();
                            }
                        }
                        if let Request::OpenSession { console, grid, .. } = &request {
                            let cell = 1..=CELL_MAX;
                            let allowed = grid.cols >= 1
                                && grid.rows >= 1
                                && cell.contains(&grid.cell_width)
                                && cell.contains(&grid.cell_height);
                            let opened = if !allowed {
                                Err(Errno(22))
                            } else if console.head.as_str() != "console" {
                                Err(Errno(2))
                            } else {
                                let mut command = std::process::Command::new("/bin/sleep");
                                command.arg("1000");
                                let size = Size {
                                    cols: grid.cols,
                                    rows: grid.rows,
                                    cell_width: grid.cell_width,
                                    cell_height: grid.cell_height,
                                };
                                Ok(start_on_pty(command, size, Erase::Delete).unwrap())
                            };
                            match opened {
                                Ok(session) => {
                                    let master = processes.is_none();
                                    let order = Order::Pty {
                                        console: console.clone(),
                                        opened: Ok(()),
                                        master,
                                    };
                                    link.order(&order, master.then(|| session.master.as_fd()))
                                        .unwrap();
                                    sessions.push(session);
                                    if let Some(status) = exit.take() {
                                        let order = Order::SessionExit {
                                            console: console.clone(),
                                            status,
                                        };
                                        link.order(&order, None).unwrap();
                                    }
                                }
                                Err(errno) => {
                                    let order = Order::Pty {
                                        console: console.clone(),
                                        opened: Err(errno),
                                        master: false,
                                    };
                                    link.order(&order, None).unwrap();
                                }
                            }
                        }
                        seen.push(request);
                    }
                    Got::Message(Err(refused)) => {
                        panic!("the drawer sent a refused message: {refused:?}")
                    }
                    Got::Nothing => {}
                    Got::Closed => break,
                }
            }
            for session in sessions {
                let mut child = session.child;
                let _ = child.kill();
                let _ = child.wait();
            }
            #[cfg(feature = "session-processes")]
            drop(processes_held);
            seen
        })
    }

    /// Waits, for at most 30 s, until the other end of `fd` has closed.
    /// A child another test forks holds a copy of every descriptor of this
    /// process until it execs, so the close of the stand-in's end reaches
    /// the drawer's end only once no such copy is left.
    fn hung_up(fd: std::os::fd::BorrowedFd<'_>) {
        // With no message waiting, the socket polls ready only once it
        // has hung up.
        let mut fds = [rustix::event::PollFd::new(
            &fd,
            rustix::event::PollFlags::IN,
        )];
        let bound = rustix::event::Timespec {
            tv_sec: 30,
            tv_nsec: 0,
        };
        loop {
            match rustix::event::poll(&mut fds, Some(&bound)) {
                Ok(0) => panic!("the stand-in's end of the socket stays open"),
                Ok(_) => {
                    assert!(fds[0].revents().contains(rustix::event::PollFlags::HUP));
                    return;
                }
                Err(rustix::io::Errno::INTR) => {}
                Err(e) => panic!("{e}"),
            }
        }
    }

    #[test]
    fn a_session_s_call_keeps_the_other_orders_for_the_loop() {
        let (broker, theirs) = Link::pair().unwrap();
        let courier = Courier::new(Link::passed(theirs).unwrap());
        let console = console_ref("console", 1).unwrap();
        broker.order(&Order::Blank, None).unwrap();
        let exit = Order::SessionExit {
            console: console.clone(),
            status: Status::Code(0),
        };
        broker.order(&exit, None).unwrap();
        let refused = Order::Pty {
            console: console.clone(),
            opened: Err(Errno(24)),
            master: false,
        };
        broker.order(&refused, None).unwrap();
        let size = Size {
            cols: 80,
            rows: 25,
            cell_width: 8,
            cell_height: 16,
        };
        let e = open_session(&courier, &console, size, SessionDisplay::Kms, true).unwrap_err();
        assert_eq!(e.raw_os_error(), Some(24), "the root process's error");
        assert!(matches!(
            broker.next_request().unwrap(),
            Got::Message(Ok(Request::OpenSession { .. }))
        ));
        let order = |got| match got {
            Got::Message(Ok((order, _))) => Some(order),
            _ => None,
        };
        assert_eq!(order(courier.next().unwrap()), Some(Order::Blank));
        assert_eq!(order(courier.next().unwrap()), Some(exit));
        assert!(matches!(courier.next().unwrap(), Got::Nothing));
    }

    #[test]
    fn under_the_split_the_root_process_starts_and_hangs_up_the_session() {
        let (broker, theirs) = Link::pair().unwrap();
        // The blank reaches the socket before the session's answer, so the
        // session's call leaves it queued.
        let seen = stand_in(broker, vec![Order::Blank]);
        let (mut lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Still::new(&[(1, "A")])),
        );
        app.start();
        shown(&mut app);
        let id = app.heads.first().unwrap().console.id;
        let pty = app.heads.first().unwrap().console.session.pty().unwrap();
        assert!(
            pty.started_elsewhere(),
            "the session is not the root process's"
        );
        assert_eq!(app.order, None);
        // The courier pings the loop for the order its call queued.
        lp.dispatch(Some(std::time::Duration::ZERO), &mut app)
            .unwrap();
        assert_eq!(app.order, Some(blank::Order::Blank));
        assert!(app.broker_power(crate::power::PowerKey::Reboot));
        // the loop holds its own copy of the socket
        drop((app, lp));
        let seen = seen.join().unwrap();
        // The drawing process sends its state, in parts and an end, for the
        // root process to write as the state file.
        let (state, seen): (Vec<_>, Vec<_>) = seen
            .into_iter()
            .partition(|r| matches!(r, Request::StatePart { .. } | Request::StateEnd));
        assert_eq!(state.last(), Some(&Request::StateEnd), "{state:?}");
        let console = console_ref("console", id).unwrap();
        // With session processes, the drawing process asks for the
        // console's session process once the console's session is open.
        #[cfg(feature = "session-processes")]
        let seen = {
            let mut seen = seen;
            assert_eq!(
                seen.remove(1),
                Request::StartSessionProcess {
                    console: console.clone()
                }
            );
            seen
        };
        assert_eq!(seen.len(), 3, "{seen:?}");
        // The stand-in display is not a DRM device, so the session is told
        // fbdev.
        assert!(
            matches!(&seen[0], Request::OpenSession { console: c, display: Display::Fbdev, truecolor: true, .. } if *c == console),
            "{seen:?}"
        );
        assert_eq!(
            seen[1..],
            [
                Request::Power {
                    key: PowerKey::Reboot
                },
                Request::CloseSession { console }
            ]
        );
    }

    /// Under the split, the consoles whose sessions an earlier vtium kept
    /// come back: the root process names them at the drawing process's
    /// start, and the head opens exactly those at its start, keeping their
    /// ids, and asks the root process for each one's session, which the
    /// root process answers with the kept master. The drawing process asks
    /// the root process to hang up the kept session of a head that is not
    /// in vtium.conf at once, and the one that display-group-consoles-max leaves no
    /// room for at its head's start.
    #[test]
    fn under_the_split_kept_consoles_come_back_and_those_without_a_place_are_hung_up() {
        let (broker, theirs) = Link::pair().unwrap();
        let kept = |head: &str, id| Order::Kept {
            console: console_ref(head, id).unwrap(),
        };
        let seen = stand_in(
            broker,
            vec![
                kept("console", 2),
                kept("gone", 1),
                kept("console", 9),
                kept("console", 5),
                Order::Blank,
                Order::KeptEnd,
            ],
        );
        let (mut lp, mut app) = seat_with(&["--display-group-consoles-max=2"], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        app.take_kept_from_root();
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Still::new(&[(1, "A")])),
        );
        app.start();
        shown(&mut app);
        let head = app.heads.first().unwrap();
        let ids: Vec<u64> = head.consoles().map(|c| c.id).collect();
        assert_eq!(ids, [2, 5], "the kept consoles the caps leave room for");
        for c in head.consoles() {
            assert!(
                c.session.pty().is_some_and(Pty::started_elsewhere),
                "console {} has no session from the root process",
                c.id
            );
        }
        // The order that came amid the kept consoles waits for the loop.
        lp.dispatch(Some(std::time::Duration::ZERO), &mut app)
            .unwrap();
        assert_eq!(app.order, Some(blank::Order::Blank));
        app.release_sessions();
        drop((app, lp));
        let seen = seen.join().unwrap();
        let opened: Vec<u64> = seen
            .iter()
            .filter_map(|r| match r {
                Request::OpenSession { console, .. } => Some(console.console),
                _ => None,
            })
            .collect();
        assert_eq!(opened, [2, 5], "{seen:?}");
        let closed: Vec<ConsoleRef> = seen
            .iter()
            .filter_map(|r| match r {
                Request::CloseSession { console } => Some(console.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            closed,
            [
                console_ref("gone", 1).unwrap(),
                console_ref("console", 9).unwrap()
            ],
            "{seen:?}"
        );
    }

    /// Under the split, a session an earlier vtium kept redraws when it
    /// comes back, though the root process passes it at the console's
    /// grid already: the drawing process sets its pty one row short, and
    /// then the console's size once the redraw's wait has passed in the
    /// loop. A session that the root process starts anew keeps its size.
    ///
    /// References:
    /// - ADR-1401 D13, item 5: a recovered pty redraws at the size it
    ///   already has.
    #[test]
    fn under_the_split_a_kept_session_redraws_at_the_size_it_has() {
        let (broker, theirs) = Link::pair().unwrap();
        let seen = stand_in(
            broker,
            vec![
                Order::Kept {
                    console: console_ref("console", 2).unwrap(),
                },
                Order::KeptEnd,
            ],
        );
        let (mut lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        app.take_kept_from_root();
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Still::new(&[(1, "A")])),
        );
        app.start();
        shown(&mut app);
        let held = |app: &App| {
            let c = app.heads.first().unwrap().consoles().next().unwrap();
            let held = rustix::termios::tcgetwinsize(c.session.pty().unwrap().master()).unwrap();
            (held.ws_col, held.ws_row)
        };
        let size = app.heads[0].console_pty_size(2).unwrap();
        assert_eq!(
            held(&app),
            (size.cols, size.rows - 1),
            "one row short first"
        );
        for _ in 0..100 {
            if held(&app) == (size.cols, size.rows) {
                break;
            }
            lp.dispatch(Some(std::time::Duration::from_millis(50)), &mut app)
                .unwrap();
        }
        assert_eq!(
            held(&app),
            (size.cols, size.rows),
            "then the console's size"
        );
        // A console opened anew is not one the root process kept.
        let now = (app.clock)();
        assert!(app.open_console(0, now));
        let fresh = app.heads[0].consoles().last().unwrap();
        let fresh = rustix::termios::tcgetwinsize(fresh.session.pty().unwrap().master()).unwrap();
        assert_eq!((fresh.ws_col, fresh.ws_row), (size.cols, size.rows));
        app.release_sessions();
        drop((app, lp));
        seen.join().unwrap();
    }

    /// Under session processes, the root process keeps each session's
    /// pty master for the console's session process: the drawing process
    /// holds no pty, the console's session runs through the process's
    /// socket and counts as running, and the console's end asks the root
    /// process to hang the session up, as a passed pty's drop does.
    ///
    /// References:
    /// - ADR-1400 D4, "One process for each session": the session process
    ///   holds its console's pty master, and the compositor none.
    #[cfg(feature = "session-processes")]
    #[test]
    fn under_session_processes_the_drawer_holds_no_pty_and_hangs_up_through_the_root_process() {
        let (broker, theirs) = Link::pair().unwrap();
        let seen = stand_in_processes(broker, true);
        let (lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Still::new(&[(1, "A")])),
        );
        app.start();
        shown(&mut app);
        assert_eq!(app.exit, None);
        let console = &app.heads.first().unwrap().console;
        assert!(
            console.session.pty().is_none(),
            "the drawing process holds the session's pty"
        );
        assert!(console.session.remote().is_some(), "no session process");
        assert!(console.running(), "the session does not count as running");
        let id = console.id;
        drop((app, lp));
        let seen = seen.join().unwrap();
        assert_eq!(
            seen.last(),
            Some(&Request::CloseSession {
                console: console_ref("console", id).unwrap()
            }),
            "{seen:?}"
        );
    }

    /// At the drawing process's exit, a session in its session process
    /// runs on: the drawing process lets it go without asking the root
    /// process to hang it up, and the console no longer runs it.
    #[cfg(feature = "session-processes")]
    #[test]
    fn at_its_exit_the_drawer_lets_a_session_in_its_session_process_go() {
        let (broker, theirs) = Link::pair().unwrap();
        let seen = stand_in_processes(broker, true);
        let (lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Still::new(&[(1, "A")])),
        );
        app.start();
        shown(&mut app);
        assert!(app.heads.first().unwrap().console.running());
        app.release_sessions();
        assert!(
            !app.heads.first().unwrap().console.running(),
            "the drawer still holds the session at its exit"
        );
        drop((app, lp));
        let seen = seen.join().unwrap();
        assert!(
            !seen
                .iter()
                .any(|r| matches!(r, Request::CloseSession { .. })),
            "the drawer asked the root process to hang a session up: {seen:?}"
        );
    }

    /// A session whose master the root process keeps, and whose session
    /// process did not start, has nothing to read it: the drawing process
    /// asks the root process to hang it up, and the session does not
    /// start, which ends vtium for the unit's getty.
    #[cfg(feature = "session-processes")]
    #[test]
    fn a_session_whose_session_process_did_not_start_is_hung_up() {
        let (broker, theirs) = Link::pair().unwrap();
        let seen = stand_in_processes(broker, false);
        let (lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Still::new(&[(1, "A")])),
        );
        app.start();
        shown(&mut app);
        assert_eq!(app.exit, Some(Exit::Spawn));
        let console = &app.heads.first().unwrap().console;
        assert!(!console.running());
        let id = console.id;
        drop((app, lp));
        let seen = seen.join().unwrap();
        let console = console_ref("console", id).unwrap();
        assert!(
            seen.contains(&Request::CloseSession { console }),
            "the session was not hung up: {seen:?}"
        );
    }

    /// When the root process gives up on a console's session process,
    /// the console's session ends as at its program's exit: the drawing
    /// process asks the root process to hang the session up, starts the
    /// console's login again, and the head shows a notice that names the
    /// cause.
    ///
    /// References:
    /// - ADR-1400, open question 5: the console's session ends, with a notice, once the root process stops starting its session process again.
    #[cfg(feature = "session-processes")]
    #[test]
    fn a_session_whose_session_process_the_root_gave_up_on_ends_with_a_notice() {
        let (broker, theirs) = Link::pair().unwrap();
        let seen = stand_in_processes(broker, true);
        let (lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Still::new(&[(1, "A")])),
        );
        app.start();
        shown(&mut app);
        let id = app.heads[0].console.id;
        let console = console_ref("console", id).unwrap();
        app.broker_order(
            Order::SessionProcessEnd {
                console: console.clone(),
                status: Status::Signal(11),
            },
            None,
        );
        let now = (app.clock)();
        app.session_turn(0, now);
        assert_eq!(
            app.heads[0].notice(),
            Some(crate::notice::words::SESSION_PROCESS_GAVE_UP),
        );
        let session = &app.heads[0].console.session;
        assert!(session.runs(), "the console's login started again");
        assert!(session.remote().is_some(), "in a new session process");
        app.release_sessions();
        drop((app, lp));
        let seen = seen.join().unwrap();
        let closed = seen.iter().position(|r| {
            *r == Request::CloseSession {
                console: console.clone(),
            }
        });
        let opened = seen
            .iter()
            .rposition(|r| matches!(r, Request::OpenSession { console: c, .. } if *c == console));
        assert!(
            closed.is_some_and(|c| opened.is_some_and(|o| c < o)),
            "the session was not hung up and opened again: {seen:?}"
        );
    }

    /// At the drawing process's exit, the sessions the root process
    /// started run on: the drawing process lets each pty go without asking
    /// the root process to hang it up, and the root process decides what
    /// its keeper keeps for the next vtium.
    ///
    /// References:
    /// - ADR-1401 D13, item 9: vtium never hangs up a kept session at its
    ///   exit.
    #[test]
    fn at_its_exit_the_drawer_lets_the_root_processs_sessions_go_without_hanging_them_up() {
        let (broker, theirs) = Link::pair().unwrap();
        let seen = stand_in(broker, vec![]);
        let (lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Still::new(&[(1, "A")])),
        );
        app.start();
        shown(&mut app);
        assert!(app.heads.first().unwrap().console.session.pty().is_some());
        app.release_sessions();
        assert!(
            app.heads.first().unwrap().console.session.pty().is_none(),
            "the drawer still holds the session at its exit"
        );
        drop((app, lp));
        let seen = seen.join().unwrap();
        assert!(
            !seen
                .iter()
                .any(|r| matches!(r, Request::CloseSession { .. })),
            "the drawer asked the root process to hang a session up: {seen:?}"
        );
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test's seat reads the host's clock, as the seat tests' do"
    )]
    fn a_session_ends_with_the_status_the_root_process_reports() {
        crate::getty::tests::logged();
        let (broker, theirs) = Link::pair().unwrap();
        let seen = stand_in_ending(broker, vec![], Some(Status::Code(3)));
        let (mut lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Still::new(&[(1, "A")])),
        );
        app.start();
        shown(&mut app);
        assert!(app.heads.first().unwrap().console.session.pty().is_some());
        // The session's program still runs in the stand-in, so only the
        // root process's report can end the console's session.
        let mut ended = Vec::new();
        for _ in 0..50 {
            lp.dispatch(Some(std::time::Duration::from_millis(20)), &mut app)
                .unwrap();
            app.turn(std::time::Instant::now());
            ended.extend(
                crate::getty::tests::logged()
                    .into_iter()
                    .filter(|l| l.starts_with("child exited")),
            );
            if !ended.is_empty() {
                break;
            }
        }
        assert_eq!(ended, ["child exited: exit status: 3"]);
        drop((app, lp));
        let seen = seen.join().unwrap();
        let opened = seen
            .iter()
            .filter(|r| matches!(r, Request::OpenSession { .. }))
            .count();
        assert_eq!(opened, 2, "the console's next session starts: {seen:?}");
    }

    /// A stand-in root process that answers each helper's start with the
    /// next of `answers`, a socket when it is `Ok`, and then reports the
    /// helper ended with `exit`. It gives the requests it saw once the
    /// drawing process closes its socket.
    fn helper_root(
        link: Link,
        answers: Vec<Result<(), Errno>>,
        exit: Status,
    ) -> std::thread::JoinHandle<Vec<Request>> {
        std::thread::spawn(move || {
            let mut seen = Vec::new();
            let mut answers = answers.into_iter();
            let mut kept = Vec::new();
            loop {
                let mut fds = [rustix::event::PollFd::new(
                    &link,
                    rustix::event::PollFlags::IN,
                )];
                let bound = rustix::event::Timespec {
                    tv_sec: 30,
                    tv_nsec: 0,
                };
                assert_eq!(rustix::event::poll(&mut fds, Some(&bound)).unwrap(), 1);
                match link.next_request().unwrap() {
                    Got::Message(Ok(request)) => {
                        if let Request::StartHelper { helper, .. } = &request {
                            let started = answers.next().unwrap();
                            let (ours, theirs) = rustix::net::socketpair(
                                rustix::net::AddressFamily::UNIX,
                                rustix::net::SocketType::STREAM,
                                rustix::net::SocketFlags::CLOEXEC,
                                None,
                            )
                            .unwrap();
                            let order = Order::Helper {
                                helper: *helper,
                                started,
                            };
                            let fd = started.is_ok().then(|| theirs.as_fd());
                            link.order(&order, fd).unwrap();
                            if started.is_ok() {
                                let order = Order::HelperExit {
                                    helper: *helper,
                                    status: exit,
                                };
                                link.order(&order, None).unwrap();
                            }
                            kept.push(ours);
                        }
                        seen.push(request);
                    }
                    Got::Message(Err(refused)) => panic!("{refused:?}"),
                    Got::Nothing => {}
                    Got::Closed => break,
                }
            }
            seen
        })
    }

    /// A session process's ask for an image helper is answered through
    /// the root process. The helper is sized for any picture of the
    /// console's newest offer, its largest file with the frames an
    /// animation takes past the budget. It starts for files, and where the
    /// root process refuses that, as it does before login, for inline
    /// bytes alone; the answer says which. The next ask stops the earlier
    /// helper first, a start that fails for now gets no answer, and one
    /// with no helper to start answers that none starts.
    ///
    /// References:
    /// - ADR-1400 D4, the later note of 2026-12-02 on the image helper's socket in a session process.
    #[cfg(all(feature = "session-processes", feature = "images"))]
    #[test]
    fn a_session_process_s_image_helper_asks_are_answered_through_the_root_process() {
        use vtium_session_protocol::ToSession;
        use vtium_session_protocol::{FromSession, Got as SessionGot, Link as SessionLink};
        let (broker, theirs) = Link::pair().unwrap();
        let again = Err(Errno(u16::try_from(libc::EAGAIN).unwrap()));
        let none = Err(Errno(u16::try_from(libc::ENOEXEC).unwrap()));
        let before_login = Err(Errno(u16::try_from(libc::EACCES).unwrap()));
        let seen = helper_root(
            broker,
            vec![Ok(()), before_login, Ok(()), again, none],
            Status::Code(0),
        );
        let (lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        let (ours, process) = SessionLink::pair().unwrap();
        let session = &mut app.heads.first_mut().unwrap().console.session;
        session.attach(crate::head::remote::Remote::new(ours));
        session.remote_mut().unwrap().offer(&crate::term::Offer {
            limit: 1000,
            switches: vtium_image::Switches {
                sixel: true,
                kitty: true,
                iterm2: false,
            },
            cell: (8, 16),
        });
        // What the session process was told of its helper since the last
        // look.
        let told = |process: &SessionLink| {
            let mut told = Vec::new();
            while let SessionGot::Message(Ok((m, fd))) = process.next_to_session().unwrap() {
                if let ToSession::ImageHelper { started, files } = m {
                    told.push((started, files, fd.is_some()));
                }
            }
            told
        };
        let ask = |app: &mut App| {
            process
                .send_from_session(&FromSession::ImageHelper, None)
                .unwrap();
            let session = &mut app.heads.first_mut().unwrap().console.session;
            session.read_remote().unwrap();
            app.image_helper_asks();
        };
        told(&process);
        ask(&mut app);
        assert_eq!(told(&process), [(true, true, true)], "a helper for files");
        ask(&mut app);
        assert_eq!(
            told(&process),
            [(true, false, true)],
            "a helper for inline bytes, where files are refused"
        );
        ask(&mut app);
        assert_eq!(told(&process), [], "a start that fails for now is answered");
        ask(&mut app);
        assert_eq!(told(&process), [(false, false, false)]);
        drop((app, lp));
        let seen = seen.join().unwrap();
        let console = console_ref("console", 1).unwrap();
        let start = |file| Helper::Image {
            console: console.clone(),
            max_bytes: 1000,
            largest_file: 1000 * (vtium_image::FRAME_ALLOWANCE_FACTOR + 1),
            file,
        };
        assert_eq!(
            seen,
            [
                Request::StartHelper {
                    helper: 1,
                    kind: start(true)
                },
                Request::StopHelper { helper: 1 },
                Request::StartHelper {
                    helper: 2,
                    kind: start(true)
                },
                Request::StartHelper {
                    helper: 3,
                    kind: start(false)
                },
                Request::StopHelper { helper: 3 },
                Request::StartHelper {
                    helper: 4,
                    kind: start(true)
                },
                Request::StartHelper {
                    helper: 5,
                    kind: start(true)
                },
            ]
        );
    }

    #[test]
    fn the_root_process_starts_each_helper_and_reports_its_exit() {
        let (broker, theirs) = Link::pair().unwrap();
        let seen = helper_root(broker, vec![Ok(()), Ok(())], Status::Signal(9));
        let (lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        let root = Rc::clone(app.root_helpers.as_ref().unwrap());
        let first = root.start(Helper::Font).unwrap();
        let second = root.start(Helper::Font).unwrap();
        assert_eq!(
            (first.id, second.id),
            (1, 2),
            "each helper has an id of its own"
        );
        assert!(first.exit.try_recv().is_err(), "no exit before the report");
        // The stand-in sends the second report on its own thread, after
        // its answer, so the loop takes the reports as they come.
        let courier = Rc::clone(app.broker.as_ref().unwrap());
        let mut statuses = [None, None];
        for _ in 0..10 {
            app.take_orders();
            for (got, launched) in statuses.iter_mut().zip([&first, &second]) {
                if got.is_none() {
                    *got = launched.exit.try_recv().ok();
                }
            }
            if statuses.iter().all(Option::is_some) {
                break;
            }
            let mut fds = [rustix::event::PollFd::new(
                &courier,
                rustix::event::PollFlags::IN,
            )];
            let bound = rustix::event::Timespec {
                tv_sec: 30,
                tv_nsec: 0,
            };
            assert_eq!(rustix::event::poll(&mut fds, Some(&bound)).unwrap(), 1);
        }
        drop(courier);
        use std::os::unix::process::ExitStatusExt;
        for status in statuses {
            assert_eq!(
                status.and_then(|s| s.signal()),
                Some(9),
                "the root process's status"
            );
        }
        root.stop(first.id);
        drop((root, app, lp));
        let seen = seen.join().unwrap();
        assert_eq!(
            seen,
            [
                Request::StartHelper {
                    helper: 1,
                    kind: Helper::Font
                },
                Request::StartHelper {
                    helper: 2,
                    kind: Helper::Font
                },
                Request::StopHelper { helper: 1 },
            ]
        );
    }

    #[cfg(feature = "images")]
    #[test]
    fn a_consoles_image_helpers_start_through_the_root_process() {
        use vtium_platform::image_helper::{Launch, Session};
        let (broker, theirs) = Link::pair().unwrap();
        let seen = helper_root(
            broker,
            vec![Err(Errno(13)), Ok(()), Err(Errno(8))],
            Status::Code(0),
        );
        let courier = Rc::new(Courier::new(Link::passed(theirs).unwrap()));
        let root = Rc::new(RootHelpers::new(Rc::clone(&courier)));
        let console = console_ref("console", 2).unwrap();
        let mut launch = ImagesThroughRoot::new(Rc::clone(&root), console.clone());
        let session = Session {
            child: None,
            pty_owner: Ok(1000),
        };
        let (account, _) = launch.account(&session, true);
        let account = account.unwrap();
        assert_eq!(
            account.uid, 1000,
            "a new owner of the pty asks for a new helper"
        );
        // EACCES: no account may read this request, such as a file before
        // anyone has logged in
        assert!(launch.start(&account, true, 4096, 8192).is_err());
        assert!(launch.can_start());
        let process = launch.start(&account, false, 4096, 8192).unwrap();
        assert_eq!(process.pid(), None, "this process never signals it");
        assert!(!process.exited());
        // the root process's report, which the loop takes; the stand-in
        // writes it on its own thread after its answer, so it may not be
        // in the socket yet
        let (helper, status) = until_helper_exit(&courier);
        root.exited(helper, status);
        assert!(process.exited());
        assert!(matches!(
            process.finish(),
            vtium_platform::image_helper::Finish::Clean
        ));
        // ENOEXEC: the root process has no image helper to start
        assert!(launch.start(&account, false, 4096, 8192).is_err());
        assert!(!launch.can_start(), "no helper is asked for again");
        drop((launch, root, courier));
        let kinds: Vec<Request> = seen.join().unwrap();
        let image = |helper, file| Request::StartHelper {
            helper,
            kind: Helper::Image {
                console: console.clone(),
                max_bytes: 4096,
                largest_file: 8192,
                file,
            },
        };
        assert_eq!(kinds, [image(1, true), image(2, false), image(3, false)]);
    }

    /// Reads the root process's report of a helper's end, before the
    /// socket closes, so the stand-in reads no reset, and gives the
    /// helper's id and its status. The stand-in writes the report on its
    /// own thread, so this waits for the socket to be readable while the
    /// report is not there yet. The wait is bounded at 30 s only so that a
    /// report that never comes fails the test instead of hanging it.
    #[cfg(feature = "images")]
    fn until_helper_exit(courier: &Courier) -> (u32, Status) {
        loop {
            match courier.next().unwrap() {
                Got::Message(Ok((Order::HelperExit { helper, status }, _))) => {
                    return (helper, status);
                }
                Got::Message(other) => panic!("{other:?}"),
                Got::Closed => panic!("the root process closed"),
                Got::Nothing => {
                    let mut fds = [rustix::event::PollFd::new(
                        courier,
                        rustix::event::PollFlags::IN,
                    )];
                    let bound = rustix::event::Timespec {
                        tv_sec: 30,
                        tv_nsec: 0,
                    };
                    assert_eq!(rustix::event::poll(&mut fds, Some(&bound)).unwrap(), 1);
                }
            }
        }
    }

    /// Under the split, the hosts the app makes for its consoles start
    /// each image helper through the root process, for the head and the
    /// console the host was made for, and never as this process's account.
    #[cfg(feature = "images")]
    #[test]
    fn under_the_split_a_consoles_image_helper_starts_through_the_root_process() {
        use vtium_image::decode::{Medium, Request as Picture};
        use vtium_platform::image_helper::Session;
        let (broker, theirs) = Link::pair().unwrap();
        let seen = helper_root(broker, vec![Ok(())], Status::Code(0));
        let (lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        let make = app.image_helpers.clone().unwrap();
        let mut host = make("main", crate::head::images::Host::Console(3));
        let picture = Picture {
            medium: Medium::Direct(vec![1, 2, 3]),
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
        };
        let session = Session {
            child: None,
            pty_owner: Ok(1000),
        };
        assert!(
            host.send(&picture, &session).is_ok(),
            "the request went out"
        );
        let courier = Rc::clone(app.broker.as_ref().unwrap());
        until_helper_exit(&courier);
        drop((host, make, courier, app, lp));
        let console = console_ref("main", 3).unwrap();
        let seen: Vec<Request> = seen.join().unwrap();
        // the host's drop stops the helper through the root process too
        assert_eq!(
            seen,
            [
                Request::StartHelper {
                    helper: 1,
                    kind: Helper::Image {
                        console,
                        max_bytes: 1 << 20,
                        largest_file: 1 << 20,
                        file: false,
                    },
                },
                Request::StopHelper { helper: 1 },
            ]
        );
    }

    /// Under the split, the head's first display asks for the login
    /// picture, and its helper starts through the root process as the
    /// login picture's own kind, before the head's first session opens,
    /// since the first login prompt waits for the picture.
    #[cfg(feature = "images")]
    #[test]
    fn under_the_split_the_login_picture_starts_its_helper_through_the_root_process_first() {
        let dir = std::env::temp_dir().join(format!("vtium-split-login-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("banner.png");
        std::fs::write(&file, b"\x89PNG\r\n\x1a\nthe helper decodes it").unwrap();
        let option = format!("--login-image={}", file.display());
        let (broker, theirs) = Link::pair().unwrap();
        let seen = helper_root(broker, vec![Ok(())], Status::Code(0));
        let (lp, mut app) = seat_with(&[option.as_str()], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Still::new(&[(1, "A")])),
        );
        shown(&mut app);
        let head = Head::new(app.heads.first().unwrap().name()).unwrap();
        assert!(
            app.heads.first().unwrap().login_image_waits(),
            "the first login prompt does not wait for the picture"
        );
        let courier = Rc::clone(app.broker.as_ref().unwrap());
        until_helper_exit(&courier);
        drop((courier, app, lp));
        let seen: Vec<Request> = seen.join().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            seen.first(),
            Some(&Request::StartHelper {
                helper: 1,
                kind: Helper::LoginPicture { head },
            }),
            "{seen:?}"
        );
        assert!(
            !seen
                .iter()
                .any(|r| matches!(r, Request::OpenSession { .. })),
            "a session opened before the picture: {seen:?}"
        );
    }

    #[test]
    fn the_kernels_log_and_font_come_from_the_root_process() {
        let (broker, theirs) = Link::pair().unwrap();
        let (lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        let glyphs = vec![0x5a; 16 * 256];
        let (font, file) = vtium_broker_protocol::KernelFont::file(8, 16, &glyphs, &[(0x41, 65)])
            .unwrap()
            .unwrap();
        broker
            .order(&Order::Font(font), Some(file.as_fd()))
            .unwrap();
        // a pipe stands in for /dev/kmsg: readable once the kernel logs
        let (kmsg, _log) = rustix::pipe::pipe().unwrap();
        broker.order(&Order::Kmsg, Some(kmsg.as_fd())).unwrap();
        assert!(app.kernel.is_none());
        app.take_orders();
        let got = app.console_font.as_ref().unwrap();
        assert_eq!((got.width, got.height, got.charcount), (8, 16, 256));
        assert_eq!(got.data, glyphs);
        assert_eq!(
            got.unimap,
            [vtium_platform::vt::font::UniPair {
                unicode: 0x41,
                fontpos: 65
            }]
        );
        assert!(app.kernel.is_some(), "the kernel's messages are not read");
        drop((app, lp, broker));
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test's seat reads the host's clock, as the seat tests' do"
    )]
    fn the_vts_orders_and_the_close_go_to_the_vt_through_the_root_process() {
        use vtium_platform::vt::VtEvent;
        let (broker, theirs) = Link::pair().unwrap();
        let (courier, vt) = through_broker(Link::passed(theirs).unwrap(), 7);
        let lp: vtium_platform::event_loop::Loop<App> =
            vtium_platform::event_loop::Loop::new().unwrap();
        let args: Vec<std::ffi::OsString> = ["--login", "--", "/bin/true"]
            .iter()
            .map(std::ffi::OsString::from)
            .collect();
        let config = crate::config::load(&args, &mut |_: &std::path::Path| Ok(None)).config;
        let mut app = App::new(
            config,
            Box::new(vt),
            lp.handle(),
            Rc::new(std::time::Instant::now),
            Vec::new(),
        );
        app.set_broker(courier).unwrap();
        // A release while the VT is not shown: the VT lets go at once and
        // says so to the root process.
        broker.order(&Order::Release, None).unwrap();
        app.take_orders();
        assert!(matches!(
            broker.next_request().unwrap(),
            Got::Message(Ok(Request::Released))
        ));
        assert_eq!(app.exit, None);
        drop(broker);
        let courier = Rc::clone(app.broker.as_ref().unwrap());
        hung_up(courier.as_fd());
        app.take_orders();
        let events: Vec<VtEvent> = app.vt.events().collect();
        assert!(events.contains(&VtEvent::Hangup), "{events:?}");
        drop((app, lp));
    }

    /// A session and a helper that the root process started after the
    /// drawing process's calls for them gave up are let go: nothing in
    /// this process holds them, so it tells the root process to close the
    /// session and stop the helper.
    #[test]
    fn a_session_and_a_helper_started_after_their_calls_gave_up_are_let_go() {
        let (broker, theirs) = Link::pair().unwrap();
        let (lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        let console = console_ref("main", 4).unwrap();
        let (master, _slave) = rustix::pipe::pipe().unwrap();
        let (socket, _helper) = rustix::pipe::pipe().unwrap();
        broker
            .order(
                &Order::Pty {
                    console: console.clone(),
                    opened: Ok(()),
                    master: true,
                },
                Some(master.as_fd()),
            )
            .unwrap();
        broker
            .order(
                &Order::Helper {
                    helper: 9,
                    started: Ok(()),
                },
                Some(socket.as_fd()),
            )
            .unwrap();
        // refusals carry nothing to let go
        broker
            .order(
                &Order::Helper {
                    helper: 10,
                    started: Err(Errno(13)),
                },
                None,
            )
            .unwrap();
        app.take_orders();
        let mut asked = Vec::new();
        while let Got::Message(Ok(request)) = broker.next_request().unwrap() {
            asked.push(request);
        }
        assert_eq!(
            asked,
            [
                Request::CloseSession { console },
                Request::StopHelper { helper: 9 },
            ]
        );
        drop((app, lp, broker));
    }

    /// A console whose session the compositor reads through its session
    /// process takes the socket of the process the root process started
    /// again: the new process is sent the console's grid, and the mirror
    /// shows an empty screen.
    ///
    /// References:
    /// - ADR-1400 D4, "When the drawer dies": a new session process starts on the same master, with an empty screen.
    #[cfg(feature = "session-processes")]
    #[test]
    fn a_session_process_started_again_takes_the_console_s_state() {
        use vtium_session_protocol::{Link as SessionLink, ToSession};
        let (broker, theirs) = Link::pair().unwrap();
        let seen = stand_in(broker, vec![]);
        let (lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Still::new(&[(1, "A")])),
        );
        app.start();
        shown(&mut app);
        let (old, _old_session) = SessionLink::pair().unwrap();
        let head = app.heads.first_mut().unwrap();
        let id = head.console.id;
        let session = &mut head.console.session;
        session.attach(crate::head::remote::Remote::new(old));
        session.input(crate::term::Input::Size {
            cell: (8, 16),
            display: (80, 64),
        });
        session.input(crate::term::Input::Resize { cols: 10, rows: 4 });
        let (new, session) = SessionLink::pair().unwrap();
        let end = new.as_fd().try_clone_to_owned().unwrap();
        drop(new);
        app.broker_order(
            Order::SessionProcess {
                console: console_ref("console", id).unwrap(),
                started: Ok(()),
            },
            Some(end),
        );
        let mut told = Vec::new();
        while let vtium_session_protocol::Got::Message(m) = session.next_to_session().unwrap() {
            told.push(m.unwrap().0);
        }
        assert!(
            told.contains(&ToSession::Size(vtium_session_protocol::Grid {
                cols: 10,
                rows: 4,
                cell_width: 8,
                cell_height: 16,
            })),
            "the new process gets the console's grid: {told:?}"
        );
        drop((app, lp));
        seen.join().unwrap();
    }

    #[test]
    fn the_root_processs_orders_blank_wake_and_stop() {
        let (broker, theirs) = Link::pair().unwrap();
        // Both orders are in the socket before the drawer reads it.
        broker.order(&Order::Blank, None).unwrap();
        broker.order(&Order::Wake, None).unwrap();
        let (lp, mut app) = seat_with(&[], None, no_fonts());
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        app.take_orders();
        assert_eq!(
            app.order,
            Some(blank::Order::Wake),
            "of two in one turn the last holds"
        );
        assert_eq!(app.exit, None);
        app.take_orders();
        app.broker_order(Order::Stop, None);
        assert_eq!(app.exit, Some(Exit::Signal));
        assert!(
            matches!(broker.next_request().unwrap(), Got::Nothing),
            "the drawer asked something"
        );
        drop((app, lp));
    }

    /// The number of the key `name` in vtium's key table.
    fn key(name: &str) -> u16 {
        let n = crate::config::KEYS
            .iter()
            .position(|k| k.name == name)
            .unwrap();
        u16::try_from(n).unwrap()
    }

    /// A seat of the drawing process whose vtium.conf, in `dir`, holds
    /// `on_disk`, read at its start and at a session's end through
    /// [`from_root_or`] over `check-config`'s reader, since a unit test's
    /// scratch folder is one everyone may write.
    fn reloading_seat(dir: &Path, on_disk: &str) -> (vtium_platform::event_loop::Loop<App>, App) {
        std::fs::write(dir.join("vtium.conf"), on_disk).unwrap();
        let args = vec![std::ffi::OsString::from(format!(
            "--configdir={}",
            dir.display()
        ))];
        let loaded = crate::config::load(&args, &mut crate::config::read_bytes);
        let (lp, mut app) = seat_with(&[], None, no_fonts());
        app.config = loaded.config;
        app.set_config_reader(Box::new(move || {
            crate::config::load(&args, &mut from_root_or(crate::config::read_bytes))
        }));
        (lp, app)
    }

    /// Under the split, the root process's reload order applies the bytes
    /// it passed, not the file on disk, which may have changed since: the
    /// console's session stays, and the drawing process answers with the
    /// keys that wait, `term` for the next session and `display-wait`
    /// for a restart.
    ///
    /// References:
    /// - ADR-1406 D8: the drawing process applies the root process's bytes and answers.
    #[test]
    fn the_root_processs_reload_order_applies_its_bytes_and_the_answer_names_the_keys_that_wait() {
        let dir = crate::scratch::Scratch::new("drawer-reload");
        let (broker, theirs) = Link::pair().unwrap();
        let root = Link::passed(broker.as_fd().try_clone_to_owned().unwrap()).unwrap();
        let seen = stand_in(broker, Vec::new());
        let (mut lp, mut app) = reloading_seat(&dir, "palette = legacy\n");
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Still::new(&[(1, "A")])),
        );
        app.start();
        shown(&mut app);
        let pid = app.pty().and_then(|p| p.child_id());
        assert!(
            app.pty().is_some_and(Pty::started_elsewhere),
            "the session is not the root process's"
        );
        let passed = "palette = nord\nterm = vt100\ndisplay-wait = 9\n";
        let (conf, file) = ConfFile::file(passed.as_bytes()).unwrap().unwrap();
        root.order(&Order::Reload(conf), Some(file.as_fd()))
            .unwrap();
        for _ in 0..1000 {
            if app.config.text(&crate::config::keys::PALETTE) == Some("nord") {
                break;
            }
            lp.dispatch(Some(std::time::Duration::from_millis(10)), &mut app)
                .unwrap();
        }
        assert_eq!(
            app.config.text(&crate::config::keys::PALETTE),
            Some("nord"),
            "the root process's bytes did not apply"
        );
        assert_eq!(app.pty().and_then(|p| p.child_id()), pid, "the session");
        drop((app, lp, root));
        let seen = seen.join().unwrap();
        let opened = seen
            .iter()
            .filter(|r| matches!(r, Request::OpenSession { .. }))
            .count();
        assert_eq!(opened, 1, "the session opened again: {seen:?}");
        let answers: Vec<&Reloaded> = seen
            .iter()
            .filter_map(|r| match r {
                Request::Reloaded(reloaded) => Some(reloaded),
                _ => None,
            })
            .collect();
        let mut next_session = KeySet::default();
        next_session.insert(key("term"));
        let mut restart = KeySet::default();
        restart.insert(key("display-wait"));
        assert_eq!(
            answers,
            [&Reloaded::Applied {
                next_session,
                restart,
                sessions_end: 0,
            }]
        );
    }

    /// A reload order whose bytes hold an error that drops something, or
    /// whose file is not sealed, changes nothing, and the drawing process
    /// answers why: the file is invalid, or vtium cannot read it.
    #[test]
    fn a_reload_order_that_cannot_apply_changes_nothing_and_says_why() {
        let dir = crate::scratch::Scratch::new("drawer-reload-refused");
        let (broker, theirs) = Link::pair().unwrap();
        let (mut lp, mut app) = reloading_seat(&dir, "palette = legacy\n");
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        let invalid = "palette = nord\nfont-size = huge\n";
        let (conf, file) = ConfFile::file(invalid.as_bytes()).unwrap().unwrap();
        broker
            .order(&Order::Reload(conf), Some(file.as_fd()))
            .unwrap();
        let open = rustix::fs::memfd_create("open", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
        rustix::io::write(&open, b"palette = nord\n").unwrap();
        let conf = ConfFile { bytes: 15 };
        broker
            .order(&Order::Reload(conf), Some(open.as_fd()))
            .unwrap();
        lp.dispatch(Some(std::time::Duration::ZERO), &mut app)
            .unwrap();
        app.take_orders();
        assert_eq!(
            app.config.text(&crate::config::keys::PALETTE),
            Some("legacy")
        );
        let mut answers = Vec::new();
        while let Got::Message(Ok(request)) = broker.next_request().unwrap() {
            answers.push(request);
        }
        assert_eq!(
            answers,
            [
                Request::Reloaded(Reloaded::NotApplied(NotApplied::Invalid)),
                Request::Reloaded(Reloaded::NotApplied(NotApplied::Untrusted)),
            ]
        );
        drop((app, lp));
    }

    /// A key event of keysym `sym` with no modifier held, as a keyboard
    /// gives it.
    fn press(sym: u32) -> vtium_platform::input::InputEvent {
        vtium_platform::input::InputEvent::Key(vtium_platform::input::KeyEvent {
            keycode: 30,
            ascii: 0,
            unshifted: 0,
            shifted: 0,
            base: None,
            mods: vtium_platform::input::Mods::empty(),
            keysyms: vec![sym],
            codepoints: vec![char::from_u32(sym).filter(|_| sym < 0x100)],
            repeat: false,
        })
    }

    /// Turns the seat's loop, each turn's end at `now`, until the stand-in
    /// root process at `root` has a trial's answer, and returns what came
    /// about the trial: each head named, then the answer. Empty when no
    /// answer came within a few turns.
    fn trial_steps(
        lp: &mut vtium_platform::event_loop::Loop<App>,
        app: &mut App,
        root: &Link,
        now: std::time::Instant,
    ) -> Vec<Request> {
        let mut seen = Vec::new();
        for _ in 0..20 {
            lp.dispatch(Some(std::time::Duration::from_millis(10)), app)
                .unwrap();
            app.turn(now);
            while let Got::Message(Ok(request)) = root.next_request().unwrap() {
                if matches!(
                    request,
                    Request::TrialAnswer { .. } | Request::SessionsEnd { .. }
                ) {
                    seen.push(request);
                }
            }
            if seen
                .iter()
                .any(|r| matches!(r, Request::TrialAnswer { .. }))
            {
                break;
            }
        }
        seen
    }

    /// The root process's order to try `text`, trial `trial` of `kind`,
    /// sent from `root` with the sealed file of its bytes, naming a batch
    /// where `batch`; a preview is for the session of head `a`'s console 1.
    fn order_trial(root: &Link, trial: u32, kind: TrialKind, text: &str, batch: bool) {
        let (conf, file) = ConfFile::file(text.as_bytes()).unwrap().unwrap();
        let session = (kind == TrialKind::Preview).then(|| ConsoleRef {
            head: Head::new("a").unwrap(),
            console: 1,
        });
        let order = Order::Trial(Candidate {
            trial,
            kind,
            conf,
            batch,
            session,
        });
        root.order(&order, Some(file.as_fd())).unwrap();
    }

    /// A drawing process's seat in `dir`, running `running` under the
    /// privilege split: the root process's end of its link, which stands in
    /// for the root process, the candidate staged in `dir`'s `trial/` as
    /// `staged`, the drawing process's reader of a directory, as `main`
    /// gives it, and a keyboard at `/dev/input/event7`.
    fn split_trial_seat(
        dir: &Path,
        running: &str,
        staged: &str,
    ) -> (vtium_platform::event_loop::Loop<App>, App, Link) {
        use crate::app::reload_tests::seat_on;
        use std::os::unix::fs::PermissionsExt;
        let (lp, mut app) = seat_on(dir, running, &[(1, "A")]);
        let (root, theirs) = Link::pair().unwrap();
        app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
            .unwrap();
        app.set_run_dir(dir.to_path_buf(), rustix::process::geteuid().as_raw());
        let trial = dir.join("trial");
        std::fs::create_dir_all(&trial).unwrap();
        std::fs::set_permissions(&trial, std::fs::Permissions::from_mode(0o755)).unwrap();
        let staged_at = trial.join("vtium.conf");
        std::fs::write(&staged_at, staged).unwrap();
        std::fs::set_permissions(&staged_at, std::fs::Permissions::from_mode(0o644)).unwrap();
        // the drawing process's reader of a directory, as `main` gives it
        app.set_candidate_reader(Box::new(|d: &Path| {
            let configdir = format!("--configdir={}", d.display());
            let args: Vec<std::ffi::OsString> = [configdir.as_str(), "--login", "--", "/bin/true"]
                .iter()
                .map(std::ffi::OsString::from)
                .collect();
            crate::config::load(&args, &mut from_root_or(crate::config::read_bytes))
        }));
        let node = Path::new("/dev/input/event7");
        let keyboard =
            vtium_settings::Identity::input().with_class(vtium_settings::Class::Keyboard);
        app.add_input(node, keyboard);
        (lp, app, root)
    }

    // A reload in progress prevents a program from starting a look
    // trial. Once the broker admits one, both keeping the look and
    // going back let the broker reload again.
    #[test]
    fn a_look_trial_asks_the_broker_before_it_starts_and_reports_when_it_ends() {
        use crate::app::reload_tests::{TWO, at};
        let dir = crate::scratch::Scratch::new("split-look-trial");
        let (lp, mut app, root) = split_trial_seat(&dir, TWO, TWO);
        let args = [std::ffi::OsString::from(format!(
            "--configdir={}",
            dir.display()
        ))];
        app.set_config_reader(Box::new(move || {
            crate::config::load(&args, &mut from_root_or(crate::config::read_bytes))
        }));
        let passed = format!("palette = solarized\n{TWO}");
        let (conf, file) = ConfFile::file(passed.as_bytes()).unwrap().unwrap();
        root.order(&Order::Reload(conf), Some(file.as_fd()))
            .unwrap();
        let h = at(&app, "a");
        let console = app.heads[h].console.id;
        let start = |app: &mut App| {
            app.look_trial_asked(h, console, "[look warm]\npalette = nord\n", (app.clock)());
        };
        let seen = stand_in(root, vec![]);
        start(&mut app);
        assert!(!app.trial_runs(), "the broker is reloading");
        app.take_orders();
        assert_eq!(
            app.config.text(&crate::config::keys::PALETTE),
            Some("solarized")
        );
        for keep in [false, true] {
            start(&mut app);
            assert!(app.trial_runs());
            app.broker_order(Order::GoBack, None);
            app.broker_order(Order::Keep, None);
            assert!(
                app.trial_answered(keep),
                "only the console answers its look trial"
            );
            assert!(!app.trial_runs());
            assert_eq!(
                app.config.text(&crate::config::keys::PALETTE),
                Some("solarized")
            );
        }
        drop((app, lp));
        let requests: Vec<_> = seen
            .join()
            .unwrap()
            .into_iter()
            .filter_map(|r| match r {
                Request::LookTrial { trial } => Some((trial, true)),
                Request::LookTrialEnd { trial } => Some((trial, false)),
                _ => None,
            })
            .collect();
        let [
            (first, true),
            (second, true),
            (back, false),
            (third, true),
            (kept, false),
        ] = &requests[..]
        else {
            panic!("unexpected trial requests {requests:?}");
        };
        assert_ne!(first, second);
        assert_ne!(second, third);
        assert_eq!(second, back);
        assert_eq!(third, kept);
    }

    // Under the split, the root process's order to try a candidate applies
    // the bytes that came with the order, not the file staged on disk, and
    // the drawing process tells the root process each step of the trial:
    // its notice drawn, with the keys that wait, then `k` from a keyboard.
    // The order to keep the candidate ends the trial with it running. The
    // order to go back restores what ran. A trial nothing ends goes back by
    // itself at the end of its count, 10 s after its notice, and says so,
    // which the broker's protocol carries as `error reverted`, and a candidate whose batch
    // the drawing process does not find as the root process found it is
    // not tried.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test's seat reads the host's clock, as the seat tests' do"
    )]
    fn under_the_split_a_trial_order_applies_its_bytes_and_each_step_reaches_the_root_process() {
        use crate::app::reload_tests::TWO;
        use crate::config::keys::PALETTE;
        use std::time::{Duration, Instant};
        let dir = crate::scratch::Scratch::new("split-conf-trial");
        let (mut lp, mut app, root) = split_trial_seat(
            &dir,
            &format!("palette = legacy\n{TWO}"),
            &format!("palette = solarized\n{TWO}"),
        );
        let node = Path::new("/dev/input/event7");
        let nord = format!("palette = nord\n{TWO}");
        let applied = |trial| Request::TrialAnswer {
            trial,
            answer: TrialAnswer::Ok {
                next_session: KeySet::default(),
                restart: KeySet::default(),
                sessions_end: 0,
            },
        };
        let start = Instant::now();
        order_trial(&root, 7, TrialKind::Trial, &nord, false);
        assert_eq!(trial_steps(&mut lp, &mut app, &root, start), [applied(7)]);
        assert_eq!(app.config.text(&PALETTE), Some("nord"), "the order's bytes");
        app.device_input(node, press(0x6b), start);
        assert_eq!(
            trial_steps(&mut lp, &mut app, &root, start),
            [Request::TrialAnswer {
                trial: 7,
                answer: TrialAnswer::Kept
            }]
        );
        root.order(&Order::Keep, None).unwrap();
        assert_eq!(trial_steps(&mut lp, &mut app, &root, start), []);
        assert!(!app.trial_runs(), "kept");
        assert_eq!(app.config.text(&PALETTE), Some("nord"));
        // the order to go back
        let legacy = format!("palette = legacy\n{TWO}");
        order_trial(&root, 8, TrialKind::Trial, &legacy, false);
        assert_eq!(trial_steps(&mut lp, &mut app, &root, start), [applied(8)]);
        assert_eq!(app.config.text(&PALETTE), Some("legacy"));
        root.order(&Order::GoBack, None).unwrap();
        assert_eq!(
            trial_steps(&mut lp, &mut app, &root, start),
            [Request::TrialAnswer {
                trial: 8,
                answer: TrialAnswer::Reverted
            }]
        );
        assert!(!app.trial_runs(), "gone back");
        assert_eq!(app.config.text(&PALETTE), Some("nord"));
        // the count, from the drawn notice, which ends as timed out
        order_trial(&root, 9, TrialKind::Trial, &legacy, false);
        assert_eq!(trial_steps(&mut lp, &mut app, &root, start), [applied(9)]);
        assert_eq!(
            trial_steps(&mut lp, &mut app, &root, start + Duration::from_secs(10)),
            [Request::TrialAnswer {
                trial: 9,
                answer: TrialAnswer::TimedOut
            }]
        );
        assert_eq!(app.config.text(&PALETTE), Some("nord"));
        // the root process found a batch, and this process finds none
        order_trial(&root, 10, TrialKind::Preview, &legacy, true);
        assert_eq!(
            trial_steps(&mut lp, &mut app, &root, start),
            [Request::TrialAnswer {
                trial: 10,
                answer: TrialAnswer::NotTried(NotTried::NoCandidate)
            }]
        );
        assert!(!app.trial_runs());
    }

    // Under the split, the drawing process alone decides how a preview
    // ends. `k` keeps the candidate for the session that asked, and the
    // drawing process answers `ok`; an order to go back that comes after,
    // as when the preview's connection closed while `k` was pressed, finds
    // no trial and changes nothing. A preview that waits for its key goes
    // back at that order, and answers so. A preview for a session the
    // drawing process does not run is not tried.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test's seat reads the host's clock, as the seat tests' do"
    )]
    fn under_the_split_the_drawing_process_alone_decides_how_a_preview_ends() {
        use crate::app::reload_tests::TWO;
        use crate::config::keys::PALETTE;
        use std::time::Instant;
        use vtium_platform::input::Mods;
        let dir = crate::scratch::Scratch::new("split-conf-preview");
        let nord = format!("palette = nord\n{TWO}");
        let (mut lp, mut app, root) =
            split_trial_seat(&dir, &format!("palette = legacy\n{TWO}"), &nord);
        let start = Instant::now();
        let id = app.heads[0].console.id;
        let order = |root: &Link, trial: u32, console: u64| {
            let (conf, file) = ConfFile::file(nord.as_bytes()).unwrap().unwrap();
            let session = Some(ConsoleRef {
                head: Head::new("a").unwrap(),
                console,
            });
            let order = Order::Trial(Candidate {
                trial,
                kind: TrialKind::Preview,
                conf,
                batch: false,
                session,
            });
            root.order(&order, Some(file.as_fd())).unwrap();
        };
        order(&root, 1, id.wrapping_add(5));
        assert_eq!(
            trial_steps(&mut lp, &mut app, &root, start),
            [Request::TrialAnswer {
                trial: 1,
                answer: TrialAnswer::NotTried(NotTried::NoSession)
            }]
        );
        order(&root, 2, id);
        let _ = trial_steps(&mut lp, &mut app, &root, start);
        assert!(app.trial_runs());
        root.order(&Order::GoBack, None).unwrap();
        assert_eq!(
            trial_steps(&mut lp, &mut app, &root, start),
            [Request::TrialAnswer {
                trial: 2,
                answer: TrialAnswer::Reverted
            }]
        );
        assert_eq!(app.config.text(&PALETTE), Some("legacy"));
        order(&root, 3, id);
        let _ = trial_steps(&mut lp, &mut app, &root, start);
        let node = Path::new("/dev/input/event7");
        app.device_input(
            node,
            crate::app::conf_trial_tests::press(0x6b, Mods::empty()),
            start,
        );
        let steps = trial_steps(&mut lp, &mut app, &root, start);
        assert!(
            matches!(
                steps.as_slice(),
                [Request::TrialAnswer {
                    trial: 3,
                    answer: TrialAnswer::Ok { .. }
                }]
            ),
            "{steps:?}"
        );
        root.order(&Order::GoBack, None).unwrap();
        assert_eq!(trial_steps(&mut lp, &mut app, &root, start), []);
        assert!(!app.trial_runs());
        assert_eq!(app.config.text(&PALETTE), Some("nord"), "kept");
    }

    // Under the split, a preview whose candidate closes the open policy is
    // not tried, and the drawing process tells the root process why, which
    // the control socket answers `error closes-policy`.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test's seat reads the host's clock, as the seat tests' do"
    )]
    fn under_the_split_a_preview_that_closes_the_policy_reaches_the_root_process() {
        use crate::app::reload_tests::TWO;
        use crate::config::keys::PALETTE;
        use std::time::Instant;
        let dir = crate::scratch::Scratch::new("split-conf-preview-closes");
        let closed = format!("policy = closed\n{TWO}");
        let (mut lp, mut app, root) =
            split_trial_seat(&dir, &format!("palette = legacy\n{TWO}"), &closed);
        let (conf, file) = ConfFile::file(closed.as_bytes()).unwrap().unwrap();
        let session = Some(ConsoleRef {
            head: Head::new("a").unwrap(),
            console: app.heads[0].console.id,
        });
        let order = Order::Trial(Candidate {
            trial: 1,
            kind: TrialKind::Preview,
            conf,
            batch: false,
            session,
        });
        root.order(&order, Some(file.as_fd())).unwrap();
        assert_eq!(
            trial_steps(&mut lp, &mut app, &root, Instant::now()),
            [Request::TrialAnswer {
                trial: 1,
                answer: TrialAnswer::NotTried(NotTried::ClosesPolicy)
            }]
        );
        assert!(!app.trial_runs());
        assert_eq!(app.config.text(&PALETTE), Some("legacy"));
    }

    // Under the split, the drawing process counts the trial's 30 s from
    // its drawn notice, and goes back at the limit though `k` kept the
    // candidate, when vtium-config's `installed` has not reached the root
    // process by then. The root process can still take `installed` first
    // and order the keep, which comes too late: the candidate is gone. The
    // root process then reloads at the drawing process's `error reverted`
    // for the trial it kept, and the reload's order, with what the
    // installed folder holds, the candidate, brings the drawing process
    // back onto it.
    //
    // References:
    // - ADR-1401 D12, "After `k`, the candidate runs until `/etc/vtium` holds it": vtium never runs a configuration that `/etc/vtium` does not hold.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test's seat reads the host's clock, as the seat tests' do"
    )]
    fn under_the_split_a_keep_after_the_limit_ends_on_the_installed_candidate() {
        use crate::app::reload_tests::TWO;
        use crate::config::keys::PALETTE;
        use std::time::{Duration, Instant};
        let dir = crate::scratch::Scratch::new("split-conf-trial-late-keep");
        let legacy = format!("palette = legacy\n{TWO}");
        let nord = format!("palette = nord\n{TWO}");
        let (mut lp, mut app, root) = split_trial_seat(&dir, &legacy, &nord);
        let node = Path::new("/dev/input/event7");
        let start = Instant::now();
        order_trial(&root, 7, TrialKind::Trial, &nord, false);
        trial_steps(&mut lp, &mut app, &root, start);
        app.device_input(node, press(0x6b), start);
        assert_eq!(
            trial_steps(&mut lp, &mut app, &root, start),
            [Request::TrialAnswer {
                trial: 7,
                answer: TrialAnswer::Kept
            }]
        );
        assert_eq!(
            trial_steps(&mut lp, &mut app, &root, start + Duration::from_secs(30)),
            [Request::TrialAnswer {
                trial: 7,
                answer: TrialAnswer::Reverted
            }],
            "the limit, though kept"
        );
        assert_eq!(app.config.text(&PALETTE), Some("legacy"));
        root.order(&Order::Keep, None).unwrap();
        trial_steps(&mut lp, &mut app, &root, start);
        assert!(!app.trial_runs());
        assert_eq!(
            app.config.text(&PALETTE),
            Some("legacy"),
            "the keep came late"
        );
        // the root process's reload, with the installed folder's bytes,
        // which this seat's reader reads from its folder
        crate::app::reload_tests::conf(&dir, &nord);
        let (conf, file) = ConfFile::file(nord.as_bytes()).unwrap().unwrap();
        root.order(&Order::Reload(conf), Some(file.as_fd()))
            .unwrap();
        for _ in 0..100 {
            if app.config.text(&PALETTE) == Some("nord") {
                break;
            }
            lp.dispatch(Some(Duration::from_millis(10)), &mut app)
                .unwrap();
            app.turn(start);
        }
        assert_eq!(
            app.config.text(&PALETTE),
            Some("nord"),
            "the installed candidate"
        );
    }

    // Under the split, a trial this process cannot relay to the root
    // process, as when it has no file descriptor left for the socket pair,
    // is not tried: the candidate never applies, and the answer says the
    // candidate was not tried, so the root process restarts for none.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test's seat reads the host's clock, as the seat tests' do"
    )]
    fn under_the_split_a_trial_that_cannot_be_relayed_is_not_tried() {
        use crate::app::reload_tests::TWO;
        use crate::config::keys::PALETTE;
        let dir = crate::scratch::Scratch::new("split-conf-trial-unrelayed");
        let legacy = format!("palette = legacy\n{TWO}");
        let nord = format!("palette = nord\n{TWO}");
        let (mut lp, mut app, root) = split_trial_seat(&dir, &legacy, &nord);
        RELAY_FAILS.with(|f| f.set(true));
        order_trial(&root, 7, TrialKind::Trial, &nord, false);
        assert_eq!(
            trial_steps(&mut lp, &mut app, &root, std::time::Instant::now()),
            [Request::TrialAnswer {
                trial: 7,
                answer: TrialAnswer::NotTried(NotTried::NoCandidate)
            }]
        );
        assert!(!app.trial_runs());
        assert_eq!(app.config.text(&PALETTE), Some("legacy"));
    }

    // Under the split, this process decides whether it runs every change
    // of the candidate the root process ordered, and passes `runs` on to
    // the root process as a trial it did not try: no trial runs here, and
    // the configuration that ran stays. The root process then ends its
    // trial with nothing tried, and vtium-config hears `runs`.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test's seat reads the host's clock, as the seat tests' do"
    )]
    fn under_the_split_a_candidate_that_runs_already_reaches_the_root_process_as_runs() {
        use crate::app::reload_tests::TWO;
        use crate::config::keys::PALETTE;
        let dir = crate::scratch::Scratch::new("split-conf-trial-runs");
        let legacy = format!("palette = legacy\n{TWO}");
        let (mut lp, mut app, root) = split_trial_seat(&dir, &legacy, &legacy);
        order_trial(&root, 5, TrialKind::Trial, &legacy, false);
        assert_eq!(
            trial_steps(&mut lp, &mut app, &root, std::time::Instant::now()),
            [Request::TrialAnswer {
                trial: 5,
                answer: TrialAnswer::NotTried(NotTried::Runs)
            }]
        );
        assert!(!app.trial_runs(), "nothing is tried");
        assert!(app.heads.iter().all(|h| h.notice().is_none()), "no banner");
        assert_eq!(app.config.text(&PALETTE), Some("legacy"));
    }

    // Under the split, the root process, which the supervisor starts and
    // watches, decides whether a candidate that closes the open policy may
    // be tried, and refuses one where it found no supervisor. This
    // process, whose parent is the root process, finds no supervisor of its
    // own, so it tries what the root process orders: the trial that vtium
    // in one process would refuse with `no-supervisor` applies. Going back
    // from it is a restart, which the root process owns: this process tells
    // the root process how the trial ended, keeps the trial until the root
    // process stops it, and asks for no exit of its own, so its last answer
    // reaches the root process before it ends.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test's seat reads the host's clock, as the seat tests' do"
    )]
    fn under_the_split_a_closed_candidate_under_open_is_tried_as_the_root_process_orders() {
        use crate::app::reload_tests::TWO;
        use vtium_settings::Policy;
        let dir = crate::scratch::Scratch::new("split-conf-trial-closed");
        let closed = format!(
            "palette = nord\n{}",
            TWO.replace("version = 1\n", "version = 1\npolicy = closed\n")
        );
        let (mut lp, mut app, root) =
            split_trial_seat(&dir, &format!("palette = legacy\n{TWO}"), &closed);
        assert_eq!(app.outcome.policy, Policy::Open);
        let start = std::time::Instant::now();
        order_trial(&root, 4, TrialKind::Trial, &closed, false);
        assert_eq!(
            trial_steps(&mut lp, &mut app, &root, start),
            [Request::TrialAnswer {
                trial: 4,
                answer: TrialAnswer::Ok {
                    next_session: KeySet::default(),
                    restart: KeySet::default(),
                    sessions_end: 0,
                },
            }],
            "tried, not refused"
        );
        assert_eq!(app.outcome.policy, Policy::Closed);
        assert_eq!(app.exit, None, "the trial runs");
        // the count ends: this process tells its root process, which owns
        // the restart, and leaves only when the root process stops it, so
        // the answer reaches the root process before this process ends
        assert_eq!(
            trial_steps(
                &mut lp,
                &mut app,
                &root,
                start + std::time::Duration::from_secs(10)
            ),
            [Request::TrialAnswer {
                trial: 4,
                answer: TrialAnswer::TimedOut
            }]
        );
        // the seat's display wait may end in the 10 s, but no restart of
        // this process's own is asked for
        let restart = Some(crate::app::Exit::Restart);
        assert_ne!(app.exit, restart, "the root process stops this process");
        assert!(app.trial_runs(), "the trial stays until vtium has left");
        // the root process's own order to go back changes nothing more
        root.order(&Order::GoBack, None).unwrap();
        assert_eq!(trial_steps(&mut lp, &mut app, &root, start), []);
        assert_ne!(app.exit, restart, "the root process stops this process");
        assert!(app.trial_runs(), "the trial stays until vtium has left");
    }

    /// Turns the seat's loop, each turn's end at `now`, until the stand-in
    /// root process at `root` has an answer to `identify`, and returns it;
    /// `None` when none came within a few turns.
    fn identify_answer(
        lp: &mut vtium_platform::event_loop::Loop<App>,
        app: &mut App,
        root: &Link,
        now: std::time::Instant,
    ) -> Option<Identified> {
        for _ in 0..20 {
            lp.dispatch(Some(std::time::Duration::from_millis(10)), app)
                .unwrap();
            app.turn(now);
            while let Got::Message(Ok(request)) = root.next_request().unwrap() {
                if let Request::Identify { answer } = request {
                    return Some(answer);
                }
            }
        }
        None
    }

    // Under the split, the root process's order to identify labels every
    // lit display in the drawing process, which answers that it labelled
    // some; under `osd = off` it labels none and answers so.
    //
    // References:
    // - ADR-1401 D12, "The request in code": the drawing process holds the heads and answers `identify`.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test's seat reads the host's clock, as the seat tests' do"
    )]
    fn under_the_split_the_order_to_identify_labels_the_displays_and_is_answered() {
        use crate::app::reload_tests::{TWO, seat_on};
        for (osd, answer, labelled) in [("full", Identified::Ok, 2), ("off", Identified::OsdOff, 0)]
        {
            let dir = crate::scratch::Scratch::new(&format!("split-identify-{osd}"));
            let (mut lp, mut app) =
                seat_on(&dir, &format!("osd = {osd}\n{TWO}"), &[(1, "A"), (2, "B")]);
            let (root, theirs) = Link::pair().unwrap();
            app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
                .unwrap();
            let now = std::time::Instant::now();
            for _ in 0..5 {
                lp.dispatch(Some(std::time::Duration::from_millis(10)), &mut app)
                    .unwrap();
                app.turn(now);
            }
            root.order(&Order::Identify, None).unwrap();
            assert_eq!(
                identify_answer(&mut lp, &mut app, &root, now),
                Some(answer),
                "{osd}"
            );
            assert_eq!(
                app.heads.iter().map(|h| h.labels.len()).sum::<usize>(),
                labelled,
                "{osd}"
            );
        }
    }
}
