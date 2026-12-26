//! The reload under the privilege split, on the root process's side.
//!
//! systemd sends SIGHUP to the unit's main process, which under the split
//! is the root process, so the root process owns the reload. At SIGHUP it
//! reads vtium.conf again with the reader it started with, ownership check
//! included, and decides by the same rule as vtium in one process whether
//! the file applies. A file that does not apply changes nothing, and the
//! log says why. For a file that applies, the root process writes the
//! closed policy's marker, or removes it, by the policy that now runs, and
//! takes the keys a session reads at its start for the sessions it starts
//! from now on. It then passes the file's bytes to the drawing process in
//! a sealed memory file, so both processes apply one version of the file.
//! The drawing process applies the rest and answers with the keys that
//! wait and the heads it kept for their sessions, which the root process
//! logs.
//!
//! The root process also listens on the control socket, since it holds
//! the session, and a request to reload there does the same work as
//! SIGHUP. `next-session` says that a new vtium.conf is installed and
//! waits: the root process answers `ok`, and when a session ends it asks
//! for a reload, which begins in that turn, so the root process takes the
//! file's keys before the drawing process asks for the console's next
//! session. So both processes run the new file from that login on.
//! `head active NAME` and `identify` go to the drawing process, which
//! holds the heads and the displays, and its answer goes back on the
//! request's connection. The root process also writes the state file that
//! the drawing process sends, since only root writes the run directory
//! (`reload/state.rs`). Each request gets the answer of the reload it asked for, once
//! the drawing process has answered, or at once when the root process
//! refuses the file. The socket's other requests run a trial of a
//! candidate configuration (`reload/trial.rs`). While a trial runs,
//! nothing reloads: SIGHUP changes nothing and logs why, and each request
//! to reload gets `error trial-running`, as in one process.
//!
//! systemd learns that a reload began, with `RELOADING=1`, and that it
//! ended, with `READY=1`, once the drawing process has answered or the
//! root process has refused the file. One reload runs at a time. SIGHUP
//! or a request while the drawing process applies a reload asks for one
//! more, which begins once the answer has come, and several signals and
//! requests ask for one, which answers each of those requests.
//!
//! References:
//! - ADR-1406 D1: SIGHUP and the control socket's `reload` trigger a reload, one at a time, and what systemd is told.
//! - ADR-1406 D2: which file applies, the closed marker, and the log.
//! - ADR-1406 D7: the answer's codes, which the log carries for a reload a signal started.
//! - ADR-1406 D8: the root process reads, decides, marks and orders, and the drawing process applies.
//! - ADR-1401 D9: the closed policy's marker.
//! - ADR-1406 D2, D7: during a trial a reload answers `trial-running` and changes nothing.
//! - ADR-1401 D12: `head active NAME` and its answer.
//! - ADR-1401 D12, "The request in code": the root process passes `identify` to the drawing process, which answers.
//! - The UI spec's Fonts and looks, decision 2 (<https://github.com/vtium/vtium-config/blob/main/docs/design-notes/vtium-config/ui-spec/fonts-and-looks.md>): a Save away from the console leaves the running sessions, and the next login on a VT takes the change.

mod state;
mod trial;

use std::cell::Cell;
use std::ffi::OsString;
use std::io;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use vtium::app::App;
use vtium::app::reload::{Refused, Waits};
use vtium::config::File;
use vtium::control::{Asked, Listener, Request, Who};
use vtium::survive::notify::Notifier;
use vtium_platform::calloop::LoopHandle;
use vtium_platform::event_loop::{Loop, Signal};
use vtium_settings::Outcome;
use vtium_settings::control::{Answer, HeadAnswer, IdentifyAnswer};

use super::protocol::{
    ConfFile, ConsoleRef, Head, HeadActive, Identified, KeySet, NotApplied, Order, Reloaded,
    SESSIONS_END_MAX,
};
use super::sessions::Sessions;
use super::watch::Seen;
use super::words;

/// Reads vtium.conf at a path, as [`vtium::config::read_file`] does with
/// its ownership check.
pub type Read = Box<dyn FnMut(&Path) -> io::Result<Option<Vec<u8>>>>;

/// What the root process holds for its reloads: whether SIGHUP or a
/// request asked for one, whether one waits for the drawing process's
/// answer, the heads that answer names so far, how it reads vtium.conf,
/// where the closed policy's marker goes, the policy and the image limit
/// that run, the unit's notification socket, and the control socket with
/// the requests that wait for an answer.
pub struct Reloads {
    asked: Rc<Cell<bool>>,
    waiting: bool,
    /// A new vtium.conf is installed and waits for the next session that
    /// ends, which asks for a reload (`next-session`).
    waits: bool,
    /// The heads kept for their sessions that the drawing process named
    /// for the reload that waits, at most [`SESSIONS_END_MAX`].
    kept: Vec<Head>,
    /// The control socket, who may use it, and the loop's handle, which
    /// watches a trial's connection, once the loop listens.
    control: Option<(Listener, Who, LoopHandle<'static, Seen>)>,
    /// The requests for the next reload, and those the reload that runs
    /// answers.
    asking: Vec<Asked>,
    answering: Vec<Asked>,
    args: Vec<OsString>,
    read: Read,
    /// The folder of the marker, and the VT it marks: `None` without a
    /// kernel VT, where no getty can take one.
    dir: PathBuf,
    vt: Option<u16>,
    /// What runs of vtium.conf's sections, whose policy decides which
    /// file a reload accepts.
    outcome: Outcome,
    /// `image-storage-limit` in the configuration that runs, `None` for
    /// `auto`, which the root process holds its image helpers to.
    image_limit: Option<u64>,
    notifier: Option<Notifier>,
    /// The trials of a candidate configuration that the control socket
    /// asks for.
    trials: trial::Trials,
    /// The `head active` requests the drawing process has not answered,
    /// oldest first, each with the head's name.
    heads_asked: std::collections::VecDeque<(String, Asked)>,
    /// The `identify` requests the drawing process has not answered,
    /// oldest first.
    identifies_asked: std::collections::VecDeque<Asked>,
    /// The orders that pass the newest `head active` and `identify`
    /// requests to the drawing process, in the order they came.
    control_orders: Vec<Order>,
    /// The state file's text the drawing process has sent so far.
    state: state::Gathered,
}

/// What a reload that began did at once.
#[derive(Debug)]
pub enum Began {
    /// The file applies: the order for the drawing process, with the
    /// sealed file that holds vtium.conf's bytes.
    Ordered(Order, OwnedFd),
    /// The file does not apply, so nothing changed, for this reason.
    Refused(Refused),
}

impl Reloads {
    /// The reloads of a root process started with `args`, which reads
    /// vtium.conf through `read`, marks VT `vt` in `dir`, runs `outcome`
    /// and the image limit `image_limit` of the file it started with, and
    /// tells systemd through `notifier`.
    pub fn new(
        args: Vec<OsString>,
        read: Read,
        (dir, vt): (PathBuf, Option<u16>),
        (outcome, image_limit): (Outcome, Option<u64>),
        notifier: Option<Notifier>,
    ) -> Reloads {
        let trials = trial::Trials::new(vt.map(|n| dir.join(format!("tty{n}"))));
        Reloads {
            asked: Rc::default(),
            waiting: false,
            waits: false,
            kept: Vec::new(),
            control: None,
            asking: Vec::new(),
            answering: Vec::new(),
            args,
            read,
            dir,
            vt,
            outcome,
            image_limit,
            notifier,
            trials,
            heads_asked: std::collections::VecDeque::new(),
            identifies_asked: std::collections::VecDeque::new(),
            control_orders: Vec::new(),
            state: state::Gathered::default(),
        }
    }

    /// Takes SIGHUP through `lp`, each signal asking for a reload, so the
    /// signal no longer ends the root process and, with it, every session.
    /// Listens on the VT's control socket too, which it binds in the VT's
    /// run directory. A socket that cannot be bound or watched is logged,
    /// and SIGHUP still reloads.
    pub fn listen(&mut self, lp: &mut Loop<Seen>) -> io::Result<()> {
        let asked = Rc::clone(&self.asked);
        lp.on_signal(Signal::SIGHUP, move |_: &mut Seen| asked.set(true))?;
        if let Some(socket) = self
            .vt
            .and_then(|vt| vtium::control::bind_for(&self.dir, vt))
        {
            self.listen_control(socket, Who::here(), lp);
        }
        Ok(())
    }

    /// Listens on the control socket `socket` through `lp`, for requests
    /// from whoever `who` allows.
    pub(super) fn listen_control(&mut self, socket: OwnedFd, who: Who, lp: &Loop<Seen>) {
        match Listener::watch(socket, &lp.handle()) {
            Ok(listener) => self.control = Some((listener, who, lp.handle())),
            Err(e) => log::warn!(target: "broker", "{}", words::control_unwatched(&e)),
        }
    }

    /// Takes the requests that came on the control socket, from whoever may
    /// ask while `sessions` run: a request to reload asks for a reload that
    /// answers it, and the others go to the trial (`reload/trial.rs`),
    /// which also takes what came on its own connection.
    pub fn take_requests(&mut self, sessions: &mut Sessions) {
        let taken = match &self.control {
            Some((listener, who, _)) => listener.requests(who, &sessions.ptys()),
            None => Vec::new(),
        };
        for (request, asked) in taken {
            match request {
                Request::Reload => {
                    self.asked.set(true);
                    self.asking.push(asked);
                }
                Request::Trial => self.trials.ask(trial::Kind::Trial, None, asked),
                // a preview names the session that keeps it, which the
                // drawing process looks for; a name vtium.conf would not
                // allow names no session
                Request::Preview(session) => {
                    match session.and_then(|s| Some((Head::new(&s.head)?, s.console))) {
                        Some((head, console)) => {
                            let session = ConsoleRef { head, console };
                            self.trials.ask(trial::Kind::Preview, Some(session), asked);
                        }
                        None => {
                            log::warn!(target: "broker", "{}", words::PREVIEW_NO_SESSION);
                            asked.answer(&Answer::NoSession.to_string());
                        }
                    }
                }
                // the listener answers `installed` itself, as a line of a
                // trial's connection and no request of its own
                Request::NextSession => {
                    log::info!(target: "broker", "{}", vtium::app::reload::waits_said());
                    self.waits = true;
                    asked.answer(&Answer::Ok(Vec::new()).to_string());
                }
                Request::Installed => asked.answer(&Answer::UnknownRequest.to_string()),
                // A name vtium.conf would not allow names no head.
                Request::HeadActive(name) => match Head::new(&name) {
                    Some(head) => {
                        self.control_orders.push(Order::HeadActive { head });
                        self.heads_asked.push_back((name, asked));
                    }
                    None => asked.answer(&HeadAnswer::NoSuchHead(name).to_string()),
                },
                // The drawing process holds the displays that `identify`
                // labels.
                Request::Identify => {
                    self.control_orders.push(Order::Identify);
                    self.identifies_asked.push_back(asked);
                }
            }
        }
        self.trial_heard(sessions);
    }

    /// The orders that pass `head active` and `identify` to the drawing
    /// process, which answers each in turn.
    pub fn control_orders(&mut self) -> Vec<Order> {
        std::mem::take(&mut self.control_orders)
    }

    /// The drawing process's answer to the oldest `identify` it has not
    /// answered, which goes back on that request's connection.
    pub fn identify_answered(&mut self, answer: Identified) {
        let Some(asked) = self.identifies_asked.pop_front() else {
            log::debug!(target: "broker", "vtium's root process ignores an answer to an identify it did not order");
            return;
        };
        asked.answer(
            &match answer {
                Identified::Ok => IdentifyAnswer::Ok,
                Identified::OsdOff => IdentifyAnswer::OsdOff,
            }
            .to_string(),
        );
    }

    /// The drawing process's answer to the oldest `head active` it has not
    /// answered, which goes back on that request's connection.
    pub fn head_answered(&mut self, answer: HeadActive) {
        let Some((name, asked)) = self.heads_asked.pop_front() else {
            log::debug!(target: "broker", "vtium's root process ignores an answer to a head active it did not order");
            return;
        };
        asked.answer(
            &match answer {
                HeadActive::Ok => HeadAnswer::Ok,
                HeadActive::NoSuchHead => HeadAnswer::NoSuchHead(name),
                HeadActive::Isolated => HeadAnswer::Isolated,
            }
            .to_string(),
        );
    }

    /// Asks for a reload, as SIGHUP does.
    #[cfg(test)]
    pub fn ask(&self) {
        self.asked.set(true);
    }

    /// `image-storage-limit` in the configuration the root process runs
    /// now, `None` for `auto`: the file of the last reload that applied,
    /// or a trial's candidate while it runs and once it is kept.
    pub fn image_limit(&self) -> Option<u64> {
        self.image_limit
    }

    /// A session ended: where `next-session` said that a new vtium.conf
    /// waits, a reload is asked for, which begins before the console's
    /// next session opens, as the drawing process asks for it once it
    /// hears of the end. While a trial runs, the file waits for the next
    /// session that ends after it.
    pub fn session_ended(&mut self) {
        if self.waits && !self.trial_runs() {
            self.waits = false;
            self.asked.set(true);
        }
    }

    /// Whether a reload is asked for and none waits for the drawing
    /// process's answer, so one can begin now.
    pub fn due(&self) -> bool {
        self.asked.get() && !self.waiting
    }

    /// Begins the reload asked for: tells systemd, reads vtium.conf and
    /// decides whether it applies. For a file that applies, it writes or
    /// removes the marker, gives `sessions` the keys of their next start,
    /// and gives the order that passes the file to the drawing process,
    /// whose answer it then waits for. `None` when no reload is due, and
    /// when a trial runs: the reload then changes nothing, its requests
    /// get `error trial-running`, and systemd hears that it began and
    /// ended.
    pub fn begin(&mut self, sessions: &mut Sessions) -> Option<Began> {
        if !self.due() {
            return None;
        }
        self.asked.set(false);
        self.answering = std::mem::take(&mut self.asking);
        self.tell_systemd(&reloading());
        // A trial's candidate runs, and the configuration to go back to
        // waits in memory, so a reload would replace one or the other.
        if self.trial_runs() {
            log::warn!(target: "broker", "{}", words::RELOAD_TRIAL_RUNNING);
            self.answer(&Answer::TrialRunning.to_string());
            self.tell_systemd("READY=1\n");
            return None;
        }
        let began = self.read_and_decide(sessions);
        match &began {
            Began::Ordered(..) => self.waiting = true,
            Began::Refused(why) => {
                log::warn!(target: "broker", "{}", why.said());
                self.answer(&vtium::control::answer(&Err(*why)));
                self.tell_systemd("READY=1\n");
            }
        }
        Some(began)
    }

    /// Reads vtium.conf and decides whether it applies, as [`Reloads::begin`]
    /// says. A file that does not apply never reaches the drawing process,
    /// so the root process logs the warnings a start logs for it, which
    /// the reason's line points to.
    fn read_and_decide(&mut self, sessions: &mut Sessions) -> Began {
        let loaded = vtium::config::load(&self.args, &mut self.read);
        let start = vtium::head::rules(&loaded.path, &loaded.file);
        let refused = match &loaded.file {
            File::Read(_) => App::refusal(self.outcome.policy, start.read(), &loaded.reports),
            File::Missing => Some(Refused::Missing),
            File::Untrusted(_) | File::Inaccessible => Some(Refused::Untrusted),
        };
        let bytes = match (&loaded.file, refused) {
            (File::Read(bytes), None) => bytes,
            (_, why) => {
                for w in vtium::check::warnings(&loaded) {
                    vtium::warn::warn(w);
                }
                return Began::Refused(why.unwrap_or(Refused::Missing));
            }
        };
        let passed = match ConfFile::file(bytes) {
            Ok(Some(passed)) => passed,
            Ok(None) => {
                log::warn!(target: "broker", "{}", words::RELOAD_TOO_LONG);
                return Began::Refused(Refused::Invalid);
            }
            Err(e) => {
                log::warn!(target: "broker", "{}", words::reload_not_passed(&e));
                return Began::Refused(Refused::Untrusted);
            }
        };
        self.outcome = self.outcome.reload(&start.read());
        if let Some(vt) = self.vt {
            vtium::getty::mark_vt(&self.dir, vt, self.outcome.policy);
        }
        sessions.reload(&loaded.config, &start.rules);
        self.image_limit = image_limit(&loaded.config);
        let (conf, fd) = passed;
        Began::Ordered(Order::Reload(conf), fd)
    }

    /// Takes a head the drawing process kept for its sessions, which it
    /// names just before its answer to the reload order, or just before a
    /// trial's first answer. A name while no order waits for an answer is
    /// ignored, as is one past [`SESSIONS_END_MAX`].
    pub fn kept_head(&mut self, head: Head) {
        if !self.waiting {
            self.trials.kept_head(head);
            return;
        }
        if self.kept.len() >= usize::from(SESSIONS_END_MAX) {
            log::debug!(target: "broker", "vtium's root process ignores a kept head it cannot place in a reload's answer");
            return;
        }
        self.kept.push(head);
    }

    /// Takes the drawing process's answer to the reload order: logs what
    /// it says, as the answer to a request would say it, with the heads
    /// the drawing process named before it, and tells systemd that the
    /// reload ended. An answer while no order waits for one is ignored,
    /// since the drawing process is not trusted to start a reload.
    pub fn answered(&mut self, reloaded: Reloaded) {
        let kept = std::mem::take(&mut self.kept);
        if !std::mem::take(&mut self.waiting) {
            log::debug!(target: "broker", "vtium's root process ignores an answer to a reload it did not order");
            return;
        }
        let line = answer(&reloaded, &kept);
        match reloaded {
            Reloaded::Applied { .. } => log::info!(
                target: "broker",
                "vtium reloaded vtium.conf; its answer is: {line}"
            ),
            Reloaded::NotApplied(_) => log::warn!(
                target: "broker",
                "{}",
                words::drawer_not_applied(&line)
            ),
        }
        self.answer(&line);
        self.tell_systemd("READY=1\n");
    }

    /// The order of the reload that began could not be sent, so no
    /// answer comes: the reload ends here, and the next SIGHUP or request
    /// begins another. The requests it would have answered get no answer,
    /// and their connections close, so `vtium reload` says that it cannot
    /// tell what happened.
    pub fn not_sent(&mut self) {
        self.waiting = false;
        self.kept.clear();
        self.answering.clear();
        self.tell_systemd("READY=1\n");
    }

    /// Sends `line` to each request the reload that ran answers.
    fn answer(&mut self, line: &str) {
        for asked in std::mem::take(&mut self.answering) {
            asked.answer(line);
        }
    }

    /// Sends `text` to systemd's notification socket, where there is one.
    /// A send that fails is logged, and the reload goes on.
    fn tell_systemd(&self, text: &str) {
        if let Some(notifier) = &self.notifier
            && let Err(e) = notifier.send(text)
        {
            log::warn!(target: "broker", "{}", words::systemd_not_told(&e));
        }
    }
}

/// `image-storage-limit` in `config`, `None` for `auto`.
pub fn image_limit(config: &vtium::config::Config) -> Option<u64> {
    config.number(&vtium::config::keys::IMAGE_STORAGE_LIMIT)
}

/// What tells systemd that a reload begins: `RELOADING=1`, with the
/// monotonic clock's time in microseconds, as sd_notify(3) asks.
fn reloading() -> String {
    let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    let usec = u64::try_from(now.tv_sec)
        .unwrap_or(0)
        .saturating_mul(1_000_000)
        .saturating_add(u64::try_from(now.tv_nsec).unwrap_or(0) / 1_000);
    format!("RELOADING=1\nMONOTONIC_USEC={usec}\n")
}

/// The answer to a reload request that the drawing process's `reloaded`
/// gives, with the heads `kept` it named before, as vtium in one process
/// gives it: `ok`, followed by `next-session=KEY` and `restart=KEY` for
/// each changed key that waits and `sessions-end=head:NAME` for each head
/// kept for its sessions, or `error not-applied` and the reason's code. A
/// key number that vtium's key table does not hold names no key. The
/// answer counts the heads it names, and only that many of `kept` are
/// named, so a head named for another answer never reaches this one.
///
/// References:
/// - ADR-1406 D7: the answer and its codes.
pub fn answer(reloaded: &Reloaded, kept: &[Head]) -> String {
    vtium::control::answer(&match reloaded {
        Reloaded::Applied {
            next_session,
            restart,
            sessions_end,
        } => Ok(names(next_session)
            .map(|k| (Waits::NextSession, k.to_owned()))
            .chain(names(restart).map(|k| (Waits::Restart, k.to_owned())))
            .chain(
                kept.iter()
                    .take(usize::from(*sessions_end))
                    .map(|h| (Waits::SessionsEnd, h.as_str().to_owned())),
            )
            .collect()),
        Reloaded::NotApplied(why) => Err(refused(*why)),
    })
}

/// The names of the keys in `keys`, by their place in vtium's key table.
fn names(keys: &KeySet) -> impl Iterator<Item = &'static str> + '_ {
    keys.iter()
        .filter_map(|n| vtium::config::KEYS.get(usize::from(n)).map(|k| k.name))
}

/// The reason `why` that the drawing process gave, as vtium in one
/// process gives it.
fn refused(why: NotApplied) -> Refused {
    match why {
        NotApplied::Invalid => Refused::Invalid,
        NotApplied::Untrusted => Refused::Untrusted,
        NotApplied::Missing => Refused::Missing,
        NotApplied::ClosedPolicy => Refused::ClosedPolicy,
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
    //! The root process's reloads against a real socket to a stand-in
    //! drawing process, a vtium.conf in a scratch folder, and real
    //! sessions on ptys. The scratch folder is under the system's
    //! temporary folder, which everyone may write, so the tests read
    //! vtium.conf without the ownership check, as `check-config` does.

    use vtium::control::Who;

    use super::super::outbox::Outbox;
    use super::super::protocol::{Display, Got, Link, Request};
    use super::super::sessions::tests::{GRID, WIDE, conf, console, jobs, read_until};
    use super::super::{Jobs, Serve};
    use super::*;

    /// The VT the tests mark.
    pub(super) const VT: u16 = 5;

    /// A scratch folder, which holds vtium.conf and the folder of the
    /// marker, removed at its drop.
    pub(super) struct Scratch(pub(super) PathBuf);

    impl Scratch {
        pub(super) fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir()
                .join(format!("vtium-broker-reload-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }

        /// Writes `text` as vtium.conf.
        pub(super) fn conf(&self, text: &str) {
            std::fs::write(self.0.join("vtium.conf"), text).unwrap();
        }

        pub(super) fn args(&self) -> Vec<OsString> {
            vec![OsString::from(format!("--configdir={}", self.0.display()))]
        }

        /// The folder the marker goes in.
        pub(super) fn run(&self) -> PathBuf {
            self.0.join("run")
        }

        pub(super) fn marker(&self) -> PathBuf {
            vtium::getty::path(&self.run(), VT)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The process jobs of a root process that started with `text` as
    /// vtium.conf, whose sessions run `login` until a reload names
    /// another, with its reloads, and the drawing process's end of their
    /// socket.
    pub(super) fn started(scratch: &Scratch, text: &str, login: &str) -> (Jobs, Link, Link) {
        scratch.conf(text);
        let loaded = vtium::config::load(&scratch.args(), &mut vtium::config::read_bytes);
        let outcome = vtium::head::rules(&loaded.path, &loaded.file)
            .on_vt(Some(VT))
            .outcome;
        let (mut jobs, _) = jobs(conf(login, login, WIDE));
        jobs.processes.reloads = Some(Reloads::new(
            scratch.args(),
            Box::new(vtium::config::read_bytes),
            (scratch.run(), Some(VT)),
            (outcome, image_limit(&loaded.config)),
            None,
        ));
        let (broker, theirs) = Link::pair().unwrap();
        (jobs, broker, Link::passed(theirs).unwrap())
    }

    /// A vtium.conf of `policy` with one head, `left`, which takes every
    /// display.
    pub(super) fn heads(policy: &str) -> String {
        format!(
            "version = 1\npolicy = {policy}\n[display-group left]\n[rules]\ndisplay * -> left\n"
        )
    }

    pub(super) fn reloads(jobs: &mut Jobs) -> &mut Reloads {
        jobs.processes.reloads.as_mut().unwrap()
    }

    /// Begins the reload asked for, as a turn of the broker's loop does.
    fn begin(jobs: &mut Jobs) -> Option<Began> {
        let p = &mut jobs.processes;
        p.reloads.as_mut().unwrap().begin(&mut p.sessions)
    }

    /// The order the drawing process's end has, with vtium.conf's bytes
    /// read from the sealed file that came with it; `None` when no order
    /// waits.
    pub(super) fn order(drawer: &Link) -> Option<Vec<u8>> {
        match drawer.next_order().unwrap() {
            Got::Message(Ok((Order::Reload(conf), Some(file)))) => Some(conf.read(&file).unwrap()),
            Got::Nothing => None,
            other => panic!("{other:?}"),
        }
    }

    /// Sends SIGHUP to this thread alone, through a pidfd of the thread,
    /// so the signal reaches the loop's signalfd here and no other thread
    /// of the test's process, where its default action would end the
    /// process. `false` on a kernel older than Linux 6.9, which has no
    /// pidfd of a thread.
    fn sighup_this_thread() -> bool {
        // PIDFD_THREAD, which is O_EXCL
        let thread = rustix::process::PidfdFlags::from_bits_retain(0o200);
        match rustix::process::pidfd_open(rustix::thread::gettid(), thread) {
            Ok(pidfd) => {
                rustix::process::pidfd_send_signal(&pidfd, rustix::process::Signal::HUP).unwrap();
                true
            }
            Err(rustix::io::Errno::INVAL) => false,
            Err(e) => panic!("{e}"),
        }
    }

    // SIGHUP makes the root process read vtium.conf again, as it is on
    // disk now, and order the drawing process to reload with the bytes it
    // read. The signal no longer ends the root process: the test's process
    // takes it and goes on. Once the drawing process has answered, the
    // next SIGHUP orders another reload.
    #[test]
    fn sighup_makes_the_root_process_read_vtium_conf_again_and_order_a_reload_with_its_bytes() {
        let scratch = Scratch::new("sighup");
        let (mut jobs, broker, drawer) = started(&scratch, "bell\n", "sleep 1000");
        let mut lp: Loop<Seen> = Loop::new().unwrap();
        jobs.processes.listen(&mut lp).unwrap();
        let mut out = Outbox::new(&broker);
        jobs.tick(&mut out);
        assert_eq!(order(&drawer), None, "a reload nobody asked for");
        let edited = "no-bell\npalette = nord\n";
        scratch.conf(edited);
        if !sighup_this_thread() {
            eprintln!("this kernel has no pidfd of a thread, so the test sends no SIGHUP");
            return;
        }
        lp.dispatch(
            Some(std::time::Duration::from_secs(10)),
            &mut Seen::default(),
        )
        .unwrap();
        jobs.tick(&mut out);
        assert_eq!(order(&drawer).as_deref(), Some(edited.as_bytes()));
        assert_eq!(order(&drawer), None, "one order for one signal");
        jobs.serve(
            Request::Reloaded(Reloaded::Applied {
                next_session: KeySet::default(),
                restart: KeySet::default(),
                sessions_end: 0,
            }),
            &mut out,
        )
        .unwrap();
        assert!(sighup_this_thread());
        lp.dispatch(
            Some(std::time::Duration::from_secs(10)),
            &mut Seen::default(),
        )
        .unwrap();
        jobs.tick(&mut out);
        assert_eq!(order(&drawer).as_deref(), Some(edited.as_bytes()));
    }

    /// The next order the drawing process's end has, `None` when none
    /// waits; a file that came with it is dropped.
    fn next_order(drawer: &Link) -> Option<Order> {
        match drawer.next_order().unwrap() {
            Got::Message(Ok((order, _))) => Some(order),
            Got::Nothing => None,
            other => panic!("{other:?}"),
        }
    }

    // The budget the root process holds each image helper to follows the
    // configuration it runs. Under the start's `image-storage-limit = 0`
    // the root process starts no image helper, and says it runs none, so
    // the drawing process tells the console's session process to stop
    // asking. A reload that raises the limit lets the next helper start.
    //
    // References:
    // - ADR-1406 D8: the root process owns the reload, and reads the file it passes.
    #[cfg(feature = "images")]
    #[test]
    fn the_image_budget_follows_the_configuration_a_reload_runs() {
        use super::super::helpers::Helpers;
        use super::super::helpers::tests::sleeping_images;
        use super::super::protocol::{ConsoleRef, Errno, Helper};
        use super::super::sessions::tests::watching;
        let scratch = Scratch::new("image-budget");
        let (mut jobs, broker, drawer) =
            started(&scratch, "image-storage-limit = 0\n", "sleep 1000");
        let (_watched, wake) = watching();
        jobs.processes.helpers = Helpers::new(None, Some(sleeping_images(0)), wake);
        let mut out = Outbox::new(&broker);
        let left: ConsoleRef = console("left", 1);
        let open = Request::OpenSession {
            console: left.clone(),
            grid: GRID,
            display: Display::Kms,
            truecolor: true,
        };
        jobs.serve(open, &mut out).unwrap();
        assert!(matches!(
            next_order(&drawer),
            Some(Order::Pty { opened: Ok(()), .. })
        ));
        let image = |helper| Request::StartHelper {
            helper,
            kind: Helper::Image {
                console: left.clone(),
                max_bytes: 1 << 20,
                largest_file: 1 << 20,
                file: false,
            },
        };
        jobs.serve(image(1), &mut out).unwrap();
        assert_eq!(
            next_order(&drawer),
            Some(Order::Helper {
                helper: 1,
                started: Err(Errno(u16::try_from(libc::ENOEXEC).unwrap())),
            }),
            "a zero budget runs no image helper"
        );
        scratch.conf("image-storage-limit = 64M\n");
        reloads(&mut jobs).ask();
        jobs.tick(&mut out);
        assert!(order(&drawer).is_some(), "no reload order");
        jobs.serve(
            Request::Reloaded(Reloaded::Applied {
                next_session: KeySet::default(),
                restart: KeySet::default(),
                sessions_end: 0,
            }),
            &mut out,
        )
        .unwrap();
        jobs.serve(image(2), &mut out).unwrap();
        assert_eq!(
            next_order(&drawer),
            Some(Order::Helper {
                helper: 2,
                started: Ok(()),
            }),
            "the reload's budget"
        );
        jobs.serve(Request::StopHelper { helper: 2 }, &mut out)
            .unwrap();
        jobs.processes.sessions.close(&left);
    }

    /// The monotonic clock now, in microseconds, as systemd reads it when
    /// it sends the reload signal.
    fn monotonic_usec() -> u64 {
        let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
        let secs = u64::try_from(now.tv_sec).unwrap();
        let nanos = u64::try_from(now.tv_nsec).unwrap();
        secs.saturating_mul(1_000_000).saturating_add(nanos / 1_000)
    }

    // systemd's reload protocol for `Type=notify-reload`, against a
    // stand-in notification socket: at each signal systemd notes the
    // monotonic clock and waits for `RELOADING=1` with a `MONOTONIC_USEC=`
    // no earlier than that, then for `READY=1`, which the root process
    // sends only once the drawing process has answered. A signal that
    // comes while a reload runs is answered by a reload of its own, which
    // begins after the first one's `READY=1` with a later time, so systemd
    // waits for that one. A file the root process refuses begins and ends
    // at once.
    //
    // References:
    // - ADR-1406 D1: what systemd is told, and one reload at a time.
    #[test]
    fn systemd_hears_reloading_then_ready_once_the_drawing_process_answered() {
        use std::os::unix::net::UnixDatagram;
        let scratch = Scratch::new("notify");
        let (mut jobs, broker, drawer) = started(&scratch, "bell\n", "sleep 1000");
        let path = scratch.0.join("notify");
        let systemd = UnixDatagram::bind(&path).unwrap();
        systemd.set_nonblocking(true).unwrap();
        let env = [(OsString::from("NOTIFY_SOCKET"), path.into_os_string())];
        let loaded = vtium::config::load(&scratch.args(), &mut vtium::config::read_bytes);
        let outcome = vtium::head::rules(&loaded.path, &loaded.file)
            .on_vt(Some(VT))
            .outcome;
        jobs.processes.reloads = Some(Reloads::new(
            scratch.args(),
            Box::new(vtium::config::read_bytes),
            (scratch.run(), Some(VT)),
            (outcome, image_limit(&loaded.config)),
            Some(Notifier::from_env(&env).unwrap().unwrap()),
        ));
        let heard = || -> Vec<String> {
            let mut out = Vec::new();
            let mut buf = [0_u8; 256];
            while let Ok(n) = systemd.recv(&mut buf) {
                out.push(String::from_utf8_lossy(&buf[..n]).into_owned());
            }
            out
        };
        // the time a `RELOADING=1` carries, which must not be before `since`
        let reloading = |words: &[String], since: u64| match words {
            [one] => one
                .strip_prefix("RELOADING=1\nMONOTONIC_USEC=")
                .and_then(|t| t.strip_suffix('\n'))
                .and_then(|t| t.parse::<u64>().ok())
                .is_some_and(|usec| usec >= since),
            _ => false,
        };
        let applied = || {
            Request::Reloaded(Reloaded::Applied {
                next_session: KeySet::default(),
                restart: KeySet::default(),
                sessions_end: 0,
            })
        };
        let mut out = Outbox::new(&broker);
        let first = monotonic_usec();
        reloads(&mut jobs).ask();
        jobs.tick(&mut out);
        assert!(order(&drawer).is_some());
        let words = heard();
        assert!(reloading(&words, first), "{words:?}");
        // systemd signals again while the drawing process applies the
        // first reload
        let second = monotonic_usec();
        reloads(&mut jobs).ask();
        jobs.tick(&mut out);
        assert_eq!(heard(), Vec::<String>::new(), "nothing before the answer");
        jobs.serve(applied(), &mut out).unwrap();
        assert_eq!(heard(), ["READY=1\n"], "the first reload ended");
        jobs.tick(&mut out);
        assert!(order(&drawer).is_some(), "the second signal's reload");
        let words = heard();
        assert!(reloading(&words, second), "{words:?}");
        jobs.serve(applied(), &mut out).unwrap();
        assert_eq!(heard(), ["READY=1\n"]);
        // a refused file begins and ends at once
        scratch.conf("font-size = big\n");
        let third = monotonic_usec();
        reloads(&mut jobs).ask();
        jobs.tick(&mut out);
        assert_eq!(
            order(&drawer),
            None,
            "a refused file reaches no drawing process"
        );
        let words = heard();
        assert_eq!(words.len(), 2, "{words:?}");
        assert!(reloading(&words[..1], third), "{words:?}");
        assert_eq!(words[1], "READY=1\n");
    }

    // One reload runs at a time: signals that come while the drawing
    // process applies one ask for one more, which the root process orders
    // once the answer has come, and an answer nobody waits for is ignored.
    #[test]
    fn signals_during_a_reload_ask_for_one_more_after_the_answer() {
        let scratch = Scratch::new("one-more");
        let (mut jobs, broker, drawer) = started(&scratch, "", "sleep 1000");
        let mut out = Outbox::new(&broker);
        reloads(&mut jobs).ask();
        jobs.tick(&mut out);
        assert!(order(&drawer).is_some());
        reloads(&mut jobs).ask();
        reloads(&mut jobs).ask();
        jobs.tick(&mut out);
        assert_eq!(order(&drawer), None, "a second reload while one runs");
        let applied = Request::Reloaded(Reloaded::NotApplied(NotApplied::Invalid));
        jobs.serve(applied.clone(), &mut out).unwrap();
        jobs.tick(&mut out);
        assert!(order(&drawer).is_some(), "the reload asked for meanwhile");
        jobs.serve(applied.clone(), &mut out).unwrap();
        jobs.tick(&mut out);
        assert_eq!(order(&drawer), None, "a third for the two signals");
        // an answer while no order waits starts nothing and ends nothing
        jobs.serve(applied, &mut out).unwrap();
        reloads(&mut jobs).ask();
        jobs.tick(&mut out);
        assert!(order(&drawer).is_some());
    }

    // A reload that applies a closed file while an open policy runs writes
    // the closed policy's marker, and the closed policy then runs, so an
    // open file is refused and leaves the marker. A reload of an open file
    // under the open policy removes a marker an earlier run left.
    #[test]
    fn a_closed_file_under_an_open_policy_writes_the_marker_and_an_open_one_removes_it() {
        let scratch = Scratch::new("marker");
        let (mut jobs, broker, drawer) = started(&scratch, "", "sleep 1000");
        let mut out = Outbox::new(&broker);
        assert!(!scratch.marker().exists());
        scratch.conf(&heads("closed"));
        reloads(&mut jobs).ask();
        jobs.tick(&mut out);
        assert!(order(&drawer).is_some());
        assert!(scratch.marker().is_file(), "no marker for the closed file");
        jobs.serve(
            Request::Reloaded(Reloaded::NotApplied(NotApplied::Missing)),
            &mut out,
        )
        .unwrap();
        scratch.conf(&heads("open"));
        reloads(&mut jobs).ask();
        let began = begin(&mut jobs);
        assert!(
            matches!(began, Some(Began::Refused(Refused::ClosedPolicy))),
            "{began:?}"
        );
        assert!(
            scratch.marker().is_file(),
            "a refused file moved the marker"
        );

        let scratch = Scratch::new("stale-marker");
        std::fs::create_dir_all(scratch.run()).unwrap();
        std::fs::write(scratch.marker(), "").unwrap();
        let (mut jobs, broker, drawer) = started(&scratch, "", "sleep 1000");
        let mut out = Outbox::new(&broker);
        scratch.conf("no-bell\n");
        reloads(&mut jobs).ask();
        jobs.tick(&mut out);
        assert!(order(&drawer).is_some());
        assert!(!scratch.marker().exists(), "the open file left the marker");
    }

    // A vtium.conf that cannot be read, one that is gone, and one with an
    // error that drops something change nothing: the root process orders
    // no reload, leaves the marker and the sessions' keys as they are,
    // and says why.
    #[test]
    fn a_file_that_does_not_apply_changes_nothing_and_says_why() {
        let scratch = Scratch::new("refused");
        let (mut jobs, broker, drawer) = started(&scratch, "", "echo FIRST-LOGIN; sleep 1000");
        let mut out = Outbox::new(&broker);
        let path = scratch.0.join("vtium.conf");
        let script = scratch.0.join("other-login");
        vtium_testscript::executable(&script, "#!/bin/sh\necho OTHER-LOGIN\nexec sleep 1000\n");
        let cases: [(&str, Refused); 3] = [
            ("dir", Refused::Untrusted),
            ("gone", Refused::Missing),
            ("bell = maybe\n", Refused::Invalid),
        ];
        for (file, why) in cases {
            let _ = std::fs::remove_file(&path);
            let _ = std::fs::remove_dir(&path);
            match file {
                "dir" => std::fs::create_dir(&path).unwrap(),
                "gone" => {}
                text => std::fs::write(
                    &path,
                    format!("policy = closed\nlogin = {}\n{text}", script.display()),
                )
                .unwrap(),
            }
            reloads(&mut jobs).ask();
            let began = begin(&mut jobs);
            assert!(
                matches!(began, Some(Began::Refused(w)) if w == why),
                "{file}: {began:?}"
            );
            jobs.tick(&mut out);
            assert_eq!(order(&drawer), None, "{file}: an order");
            assert!(!scratch.marker().exists(), "{file}: a marker");
        }
        let master = jobs
            .processes
            .sessions
            .open(&console("left", 1), &GRID, Display::Kms, true)
            .unwrap();
        let said = read_until(&master, "LOGIN");
        assert!(said.contains("FIRST-LOGIN"), "{said}");
        jobs.processes.sessions.close(&console("left", 1));
    }

    // A reload gives the sessions the root process starts from now on the
    // keys a session reads at its start, such as the login command. It
    // gives them the caps on consoles too, which the drawing process takes
    // as it starts its heads again: a session open past a lowered cap
    // runs on, and no new one starts past it. A head the file adds may
    // start sessions from now on, and a head it removed still may, since
    // that head runs on while it holds sessions.
    #[test]
    fn a_reload_gives_the_next_session_its_keys_and_the_caps() {
        let scratch = Scratch::new("next-session");
        let (mut jobs, broker, drawer) = started(&scratch, "", "echo FIRST-LOGIN; sleep 1000");
        let mut out = Outbox::new(&broker);
        let open = |jobs: &mut Jobs, head: &str, id| {
            jobs.processes
                .sessions
                .open(&console(head, id), &GRID, Display::Kms, true)
        };
        let second = open(&mut jobs, "left", 2).unwrap();
        assert!(read_until(&second, "LOGIN").contains("FIRST-LOGIN"));
        let script = scratch.0.join("new-login");
        vtium_testscript::executable(&script, "#!/bin/sh\necho NEW-LOGIN\nexec sleep 1000\n");
        scratch.conf(&format!(
            "login = {}\ndisplay-group-consoles-max = 2\nversion = 1\n[display-group right]\n[rules]\ndisplay * -> right\n",
            script.display()
        ));
        reloads(&mut jobs).ask();
        jobs.tick(&mut out);
        assert!(order(&drawer).is_some());
        let first = open(&mut jobs, "left", 1).unwrap();
        assert!(read_until(&first, "LOGIN").contains("NEW-LOGIN"));
        assert!(open(&mut jobs, "left", 3).is_err(), "past the new cap");
        let right = open(&mut jobs, "right", 1).unwrap();
        assert!(read_until(&right, "LOGIN").contains("NEW-LOGIN"));
        for (head, id) in [("left", 1), ("left", 2), ("right", 1)] {
            jobs.processes.sessions.close(&console(head, id));
        }
    }

    /// The root process's reloads in `jobs` listen on a control socket in
    /// `scratch` through `lp`, taking requests from the test's user, or
    /// with `refused`, from no one but root.
    pub(super) fn control(
        jobs: &mut Jobs,
        scratch: &Scratch,
        lp: &Loop<Seen>,
        refused: bool,
    ) -> PathBuf {
        let path = scratch.0.join("control");
        let me = rustix::process::geteuid().as_raw();
        let who = Who::with(
            if refused { me.wrapping_add(1) } else { me },
            Path::new("/nonexistent"),
        );
        reloads(jobs).listen_control(vtium::control::bind_at(&path).unwrap(), who, lp);
        path
    }

    /// A connection to the control socket at `path` that has sent
    /// `reload`.
    pub(super) fn ask(path: &Path) -> OwnedFd {
        ask_for(path, "reload")
    }

    /// A connection to the control socket at `path` that has sent `line`.
    pub(super) fn ask_for(path: &Path, line: &str) -> OwnedFd {
        use rustix::net::{AddressFamily, SocketAddrUnix, SocketType};
        let conn = rustix::net::socket(AddressFamily::UNIX, SocketType::SEQPACKET, None).unwrap();
        rustix::net::connect(&conn, &SocketAddrUnix::new(path).unwrap()).unwrap();
        say(&conn, line);
        conn
    }

    /// Sends `line` on `conn`.
    pub(super) fn say(conn: &OwnedFd, line: &str) {
        rustix::net::send(conn, line.as_bytes(), rustix::net::SendFlags::empty()).unwrap();
    }

    /// The answer waiting on `conn`, `None` while none has come.
    pub(super) fn answer_on(conn: &OwnedFd) -> Option<String> {
        let mut bytes = [0_u8; 256];
        match rustix::net::recv(conn, &mut bytes, rustix::net::RecvFlags::DONTWAIT) {
            Ok((got, _)) => Some(String::from_utf8_lossy(&bytes[..got]).into_owned()),
            Err(rustix::io::Errno::AGAIN) => None,
            Err(e) => panic!("{e}"),
        }
    }

    /// Turns the root process's loop until the control socket's pending
    /// connections are taken, then its jobs once.
    pub(super) fn turn(jobs: &mut Jobs, lp: &mut Loop<Seen>, out: &mut Outbox<'_>) {
        lp.dispatch(Some(std::time::Duration::ZERO), &mut Seen::default())
            .unwrap();
        jobs.tick(out);
    }

    // A request on the control socket makes the root process read
    // vtium.conf and order the drawing process to reload, as SIGHUP does.
    // The request is answered once the drawing process has answered, with
    // `ok` and the keys that wait. A request that comes while that reload
    // runs waits for the next one and gets its answer.
    #[test]
    fn a_request_on_the_control_socket_is_answered_once_the_drawing_process_has_reloaded() {
        let scratch = Scratch::new("control");
        let (mut jobs, broker, drawer) = started(&scratch, "", "sleep 1000");
        let mut lp: Loop<Seen> = Loop::new().unwrap();
        let mut out = Outbox::new(&broker);
        let path = control(&mut jobs, &scratch, &lp, false);
        scratch.conf("term = vtium\n");
        let first = ask(&path);
        turn(&mut jobs, &mut lp, &mut out);
        assert_eq!(
            order(&drawer).as_deref(),
            Some(b"term = vtium\n".as_slice())
        );
        assert_eq!(
            answer_on(&first),
            None,
            "an answer before the drawing process's"
        );
        let second = ask(&path);
        turn(&mut jobs, &mut lp, &mut out);
        assert_eq!(order(&drawer), None, "a second reload while one runs");
        let term = vtium::config::KEYS
            .iter()
            .position(|k| k.name == "term")
            .unwrap();
        let mut next_session = KeySet::default();
        next_session.insert(u16::try_from(term).unwrap());
        jobs.serve(
            Request::Reloaded(Reloaded::Applied {
                next_session,
                restart: KeySet::default(),
                sessions_end: 0,
            }),
            &mut out,
        )
        .unwrap();
        assert_eq!(answer_on(&first).as_deref(), Some("ok next-session=term"));
        assert_eq!(answer_on(&second), None, "the first reload's answer");
        jobs.tick(&mut out);
        assert!(
            order(&drawer).is_some(),
            "the reload the second request asked for"
        );
        jobs.serve(
            Request::Reloaded(Reloaded::NotApplied(NotApplied::Invalid)),
            &mut out,
        )
        .unwrap();
        assert_eq!(
            answer_on(&second).as_deref(),
            Some("error not-applied invalid")
        );
    }

    // Under the split, `next-session` says that a new vtium.conf waits: the
    // root process answers `ok` and orders nothing while the session runs.
    // When the session ends, it reads the file and orders the drawing
    // process to reload, before the console's next session opens, so both
    // processes run the new file from that login on.
    #[test]
    fn a_file_that_waits_for_the_next_session_reloads_when_a_session_ends() {
        let scratch = Scratch::new("control-next-session");
        let (mut jobs, broker, drawer) = started(&scratch, "", "sleep 1");
        let mut lp: Loop<Seen> = Loop::new().unwrap();
        let mut out = Outbox::new(&broker);
        let path = control(&mut jobs, &scratch, &lp, false);
        let _session = jobs
            .processes
            .sessions
            .open(&console("left", 1), &GRID, Display::Kms, true)
            .unwrap();
        scratch.conf("term = vtium\n");
        let asked = ask_for(&path, "next-session");
        turn(&mut jobs, &mut lp, &mut out);
        assert_eq!(answer_on(&asked).as_deref(), Some("ok"));
        assert_eq!(order(&drawer), None, "a reload while the session runs");
        let mut ended = false;
        let mut ordered = None;
        for _ in 0..1000 {
            // the loop waits a little for the session's end
            lp.dispatch(
                Some(std::time::Duration::from_millis(10)),
                &mut Seen::default(),
            )
            .unwrap();
            turn(&mut jobs, &mut lp, &mut out);
            loop {
                match drawer.next_order().unwrap() {
                    Got::Message(Ok((Order::SessionExit { .. }, _))) => ended = true,
                    Got::Message(Ok((Order::Reload(conf), Some(file)))) => {
                        assert!(ended, "the reload comes after the session's end");
                        ordered = Some(conf.read(&file).unwrap());
                    }
                    Got::Nothing => break,
                    other => panic!("{other:?}"),
                }
            }
            if ordered.is_some() {
                break;
            }
        }
        assert_eq!(ordered.as_deref(), Some(b"term = vtium\n".as_slice()));
    }

    // Under the split, a reload whose file removes a head that holds a
    // session answers `sessions-end=head:NAME`: the drawing process names
    // the head kept for its sessions before its answer, which counts it.
    // A name the drawing process sends while no reload waits reaches no
    // answer, and neither does a name past the count.
    #[test]
    fn a_reload_that_removes_a_head_holding_a_session_answers_sessions_end() {
        let scratch = Scratch::new("control-sessions-end");
        let two = "version = 1\n[display-group a]\n[display-group b]\n[rules]\ndisplay * -> a\n";
        let (mut jobs, broker, drawer) = started(&scratch, two, "sleep 1000");
        let mut lp: Loop<Seen> = Loop::new().unwrap();
        let mut out = Outbox::new(&broker);
        let path = control(&mut jobs, &scratch, &lp, false);
        let head = |name: &str| Request::SessionsEnd {
            head: Head::new(name).unwrap(),
        };
        jobs.serve(head("stray"), &mut out).unwrap();
        scratch.conf(
            "version = 1\ncluster-width = double\n[display-group a]\n[rules]\ndisplay * -> a\n",
        );
        let conn = ask(&path);
        turn(&mut jobs, &mut lp, &mut out);
        assert!(order(&drawer).is_some());
        let cluster = vtium::config::KEYS
            .iter()
            .position(|k| k.name == "cluster-width")
            .unwrap();
        let mut restart = KeySet::default();
        restart.insert(u16::try_from(cluster).unwrap());
        jobs.serve(head("b"), &mut out).unwrap();
        jobs.serve(head("past"), &mut out).unwrap();
        jobs.serve(
            Request::Reloaded(Reloaded::Applied {
                next_session: KeySet::default(),
                restart,
                sessions_end: 1,
            }),
            &mut out,
        )
        .unwrap();
        assert_eq!(
            answer_on(&conn).as_deref(),
            Some("ok restart=cluster-width sessions-end=head:b")
        );
        // the next reload's answer names no head of this one
        let next = ask(&path);
        turn(&mut jobs, &mut lp, &mut out);
        assert!(order(&drawer).is_some());
        jobs.serve(
            Request::Reloaded(Reloaded::Applied {
                next_session: KeySet::default(),
                restart: KeySet::default(),
                sessions_end: 1,
            }),
            &mut out,
        )
        .unwrap();
        assert_eq!(answer_on(&next).as_deref(), Some("ok"));
    }

    // A request for a file the root process refuses gets `error
    // not-applied` and the reason at once, with no order to the drawing
    // process.
    #[test]
    fn a_request_for_a_file_that_does_not_apply_is_answered_at_once() {
        let scratch = Scratch::new("control-invalid");
        let (mut jobs, broker, drawer) = started(&scratch, "", "sleep 1000");
        let mut lp: Loop<Seen> = Loop::new().unwrap();
        let mut out = Outbox::new(&broker);
        let path = control(&mut jobs, &scratch, &lp, false);
        scratch.conf("bell = maybe\n");
        let conn = ask(&path);
        turn(&mut jobs, &mut lp, &mut out);
        assert_eq!(order(&drawer), None);
        assert_eq!(
            answer_on(&conn).as_deref(),
            Some("error not-applied invalid")
        );
    }

    // A request from a user the root process refuses gets `error
    // not-allowed`, and the root process neither reads vtium.conf nor
    // orders a reload. The test's user is that user unless it is root.
    #[test]
    fn a_refused_user_gets_not_allowed_and_no_reload_is_ordered() {
        if rustix::process::geteuid().is_root() {
            eprintln!("the test runs as root, whom vtium always takes, so it refuses no one");
            return;
        }
        let scratch = Scratch::new("control-refused");
        let (mut jobs, broker, drawer) = started(&scratch, "", "sleep 1000");
        let mut lp: Loop<Seen> = Loop::new().unwrap();
        let mut out = Outbox::new(&broker);
        let path = control(&mut jobs, &scratch, &lp, true);
        scratch.conf(&heads("closed"));
        let conn = ask(&path);
        turn(&mut jobs, &mut lp, &mut out);
        assert_eq!(order(&drawer), None, "a refused user's reload");
        assert!(
            !scratch.marker().exists(),
            "a refused user's file marked the VT"
        );
        assert_eq!(answer_on(&conn).as_deref(), Some("error not-allowed"));
    }

    // The answer a reload's outcome gives, as the log carries it: `ok`
    // with each key that waits, by its name, or the reason's code. A key
    // number past vtium's key table names nothing.
    #[test]
    fn the_answer_names_each_key_that_waits_or_the_reason() {
        let number = |name: &str| {
            u16::try_from(
                vtium::config::KEYS
                    .iter()
                    .position(|k| k.name == name)
                    .unwrap(),
            )
            .unwrap()
        };
        let mut next_session = KeySet::default();
        next_session.insert(number("term"));
        next_session.insert(number("login"));
        let mut restart = KeySet::default();
        restart.insert(number("cluster-width"));
        restart.insert(super::super::protocol::KEYS_MAX - 1);
        let line = answer(
            &Reloaded::Applied {
                next_session,
                restart,
                sessions_end: 0,
            },
            &[],
        );
        let mut want = vec!["ok"];
        let mut session: Vec<&str> = vec!["next-session=term", "next-session=login"];
        session.sort_by_key(|w| number(w.split_once('=').unwrap().1));
        want.extend(session);
        want.push("restart=cluster-width");
        assert_eq!(line, want.join(" "));
        assert_eq!(
            answer(
                &Reloaded::Applied {
                    next_session: KeySet::default(),
                    restart: KeySet::default(),
                    sessions_end: 0,
                },
                &[]
            ),
            "ok"
        );
        for (why, code) in [
            (NotApplied::Invalid, "invalid"),
            (NotApplied::Untrusted, "untrusted"),
            (NotApplied::Missing, "missing"),
            (NotApplied::ClosedPolicy, "closed-policy"),
        ] {
            assert_eq!(
                answer(&Reloaded::NotApplied(why), &[]),
                format!("error not-applied {code}")
            );
        }
    }

    // Under the split, `identify` on the control socket goes to the drawing
    // process, which holds the displays, as an order of its own, and the
    // drawing process's answer goes back on the connection that asked:
    // `ok`, or `error osd-off` when the on-screen display's setting let it
    // label nothing. Answers come back in the order the requests came,
    // whichever connection asked, and a `head active` between them keeps
    // its own answer. An answer the root process did not order reaches no
    // connection.
    //
    // References:
    // - ADR-1401 D12, "The request in code": the root process passes `identify` to the drawing process, which answers.
    #[test]
    fn identify_goes_to_the_drawing_process_and_its_answer_back_on_the_same_connection() {
        let scratch = Scratch::new("control-identify");
        let (mut jobs, broker, drawer) = started(&scratch, &heads("open"), "sleep 1000");
        let mut lp: Loop<Seen> = Loop::new().unwrap();
        let mut out = Outbox::new(&broker);
        let path = control(&mut jobs, &scratch, &lp, false);
        jobs.serve(
            Request::Identify {
                answer: Identified::Ok,
            },
            &mut out,
        )
        .unwrap();
        let first = ask_for(&path, "identify");
        turn(&mut jobs, &mut lp, &mut out);
        let head = ask_for(&path, "head active left");
        turn(&mut jobs, &mut lp, &mut out);
        let second = ask_for(&path, "identify");
        turn(&mut jobs, &mut lp, &mut out);
        assert_eq!(next_order(&drawer), Some(Order::Identify));
        assert_eq!(
            next_order(&drawer),
            Some(Order::HeadActive {
                head: Head::new("left").unwrap()
            })
        );
        assert_eq!(next_order(&drawer), Some(Order::Identify));
        assert_eq!(next_order(&drawer), None, "one order for each request");
        assert_eq!(
            answer_on(&first),
            None,
            "an answer before the drawing process's"
        );
        jobs.serve(
            Request::Identify {
                answer: Identified::Ok,
            },
            &mut out,
        )
        .unwrap();
        assert_eq!(answer_on(&first).as_deref(), Some("ok"));
        assert_eq!(answer_on(&second), None, "the first request's answer");
        jobs.serve(
            Request::HeadActive {
                answer: HeadActive::Ok,
            },
            &mut out,
        )
        .unwrap();
        assert_eq!(answer_on(&head).as_deref(), Some("ok"));
        jobs.serve(
            Request::Identify {
                answer: Identified::OsdOff,
            },
            &mut out,
        )
        .unwrap();
        assert_eq!(answer_on(&second).as_deref(), Some("error osd-off"));
    }

    // Under the split, `identify` from a user the root process refuses
    // gets `error not-allowed` at once, and the drawing process gets no
    // order. The test's user is that user unless it is root.
    #[test]
    fn identify_from_a_refused_user_orders_nothing() {
        if rustix::process::geteuid().is_root() {
            eprintln!("the test runs as root, whom vtium always takes, so it refuses no one");
            return;
        }
        let scratch = Scratch::new("control-identify-refused");
        let (mut jobs, broker, drawer) = started(&scratch, "", "sleep 1000");
        let mut lp: Loop<Seen> = Loop::new().unwrap();
        let mut out = Outbox::new(&broker);
        let path = control(&mut jobs, &scratch, &lp, true);
        let conn = ask_for(&path, "identify");
        turn(&mut jobs, &mut lp, &mut out);
        assert_eq!(next_order(&drawer), None, "a refused user's identify");
        assert_eq!(answer_on(&conn).as_deref(), Some("error not-allowed"));
    }
}
