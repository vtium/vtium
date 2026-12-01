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
//! wait, which the root process logs.
//!
//! systemd learns that a reload began, with `RELOADING=1`, and that it
//! ended, with `READY=1`, once the drawing process has answered or the
//! root process has refused the file. One reload runs at a time. SIGHUP
//! while the drawing process applies a reload asks for one more, which
//! begins once the answer has come, and several signals ask for one.
//!
//! References:
//! - ADR-1406 D1: SIGHUP triggers a reload, one at a time, and what systemd is told.
//! - ADR-1406 D2: which file applies, the closed marker, and the log.
//! - ADR-1406 D7: the answer's codes, which the log carries for a reload a signal started.
//! - ADR-1406 D8: the root process reads, decides, marks and orders, and the drawing process applies.
//! - ADR-1401 D9: the closed policy's marker.

use std::cell::Cell;
use std::ffi::OsString;
use std::io;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use vtium::app::App;
use vtium::app::reload::Refused;
use vtium::config::File;
use vtium::survive::notify::Notifier;
use vtium_platform::event_loop::{Loop, Signal};
use vtium_settings::Outcome;

use super::protocol::{ConfFile, KeySet, NotApplied, Order, Reloaded};
use super::sessions::Sessions;
use super::watch::Seen;
use super::words;

/// Reads vtium.conf at a path, as [`vtium::config::read_file`] does with
/// its ownership check.
pub type Read = Box<dyn FnMut(&Path) -> io::Result<Option<Vec<u8>>>>;

/// What the root process holds for its reloads: whether SIGHUP asked for
/// one, whether one waits for the drawing process's answer, how it reads
/// vtium.conf, where the closed policy's marker goes, the policy that
/// runs, and the unit's notification socket.
pub struct Reloads {
    asked: Rc<Cell<bool>>,
    waiting: bool,
    args: Vec<OsString>,
    read: Read,
    /// The folder of the marker, and the VT it marks: `None` without a
    /// kernel VT, where no getty can take one.
    dir: PathBuf,
    vt: Option<u16>,
    /// What runs of vtium.conf's sections, whose policy decides which
    /// file a reload accepts.
    outcome: Outcome,
    notifier: Option<Notifier>,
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
    /// vtium.conf through `read`, marks VT `vt` in `dir`, runs `outcome`,
    /// and tells systemd through `notifier`.
    pub fn new(
        args: Vec<OsString>,
        read: Read,
        (dir, vt): (PathBuf, Option<u16>),
        outcome: Outcome,
        notifier: Option<Notifier>,
    ) -> Reloads {
        Reloads {
            asked: Rc::default(),
            waiting: false,
            args,
            read,
            dir,
            vt,
            outcome,
            notifier,
        }
    }

    /// Takes SIGHUP through `lp`, each signal asking for a reload, so the
    /// signal no longer ends the root process and, with it, every session.
    pub fn listen(&self, lp: &mut Loop<Seen>) -> io::Result<()> {
        let asked = Rc::clone(&self.asked);
        lp.on_signal(Signal::SIGHUP, move |_: &mut Seen| asked.set(true))
    }

    /// Asks for a reload, as SIGHUP does.
    #[cfg(test)]
    pub fn ask(&self) {
        self.asked.set(true);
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
    /// whose answer it then waits for. `None` when no reload is due.
    pub fn begin(&mut self, sessions: &mut Sessions) -> Option<Began> {
        if !self.due() {
            return None;
        }
        self.asked.set(false);
        self.tell_systemd(&reloading());
        let began = self.read_and_decide(sessions);
        match &began {
            Began::Ordered(..) => self.waiting = true,
            Began::Refused(why) => {
                log::warn!(target: "broker", "{}", why.said());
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
        let (conf, fd) = passed;
        Began::Ordered(Order::Reload(conf), fd)
    }

    /// Takes the drawing process's answer to the reload order: logs what
    /// it says, as the answer to a request would say it, and tells systemd
    /// that the reload ended. An answer while no order waits for one is
    /// ignored, since the drawing process is not trusted to start a
    /// reload.
    pub fn answered(&mut self, reloaded: Reloaded) {
        if !std::mem::take(&mut self.waiting) {
            log::debug!(target: "broker", "vtium's root process ignores an answer to a reload it did not order");
            return;
        }
        match reloaded {
            Reloaded::Applied { .. } => log::info!(
                target: "broker",
                "vtium reloaded vtium.conf; its answer is: {}",
                answer(&reloaded)
            ),
            Reloaded::NotApplied(_) => log::warn!(
                target: "broker",
                "{}",
                words::drawer_not_applied(&answer(&reloaded))
            ),
        }
        self.tell_systemd("READY=1\n");
    }

    /// The order of the reload that began could not be sent, so no
    /// answer comes: the reload ends here, and the next SIGHUP begins
    /// another.
    pub fn not_sent(&mut self) {
        self.waiting = false;
        self.tell_systemd("READY=1\n");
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

/// The answer to a reload request that `reloaded` gives: `ok`, followed by
/// `next-session=KEY` and `restart=KEY` for each changed key that waits,
/// or `error not-applied` and the reason's code. A key number that vtium's
/// key table does not hold names no key.
///
/// References:
/// - ADR-1406 D7: the answer and its codes.
pub fn answer(reloaded: &Reloaded) -> String {
    match reloaded {
        Reloaded::Applied {
            next_session,
            restart,
        } => {
            let mut line = String::from("ok");
            for (when, keys) in [("next-session", next_session), ("restart", restart)] {
                for name in names(keys) {
                    line.push_str(&format!(" {when}={name}"));
                }
            }
            line
        }
        Reloaded::NotApplied(why) => format!("error not-applied {}", code(*why)),
    }
}

/// The names of the keys in `keys`, by their place in vtium's key table.
fn names(keys: &KeySet) -> impl Iterator<Item = &'static str> + '_ {
    keys.iter()
        .filter_map(|n| vtium::config::KEYS.get(usize::from(n)).map(|k| k.name))
}

/// The code of the reason `why`, as the answer gives it.
fn code(why: NotApplied) -> &'static str {
    match why {
        NotApplied::Invalid => Refused::Invalid.code(),
        NotApplied::Untrusted => Refused::Untrusted.code(),
        NotApplied::Missing => Refused::Missing.code(),
        NotApplied::ClosedPolicy => Refused::ClosedPolicy.code(),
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

    use std::os::unix::fs::PermissionsExt;

    use super::super::outbox::Outbox;
    use super::super::protocol::{Display, Got, Link, Request};
    use super::super::sessions::tests::{GRID, WIDE, conf, console, jobs, read_until};
    use super::super::{Jobs, Serve};
    use super::*;

    /// The VT the tests mark.
    const VT: u16 = 5;

    /// A scratch folder, which holds vtium.conf and the folder of the
    /// marker, removed at its drop.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir()
                .join(format!("vtium-broker-reload-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }

        /// Writes `text` as vtium.conf.
        fn conf(&self, text: &str) {
            std::fs::write(self.0.join("vtium.conf"), text).unwrap();
        }

        fn args(&self) -> Vec<OsString> {
            vec![OsString::from(format!("--configdir={}", self.0.display()))]
        }

        /// The folder the marker goes in.
        fn run(&self) -> PathBuf {
            self.0.join("run")
        }

        fn marker(&self) -> PathBuf {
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
    fn started(scratch: &Scratch, text: &str, login: &str) -> (Jobs, Link, Link) {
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
            outcome,
            None,
        ));
        let (broker, theirs) = Link::pair().unwrap();
        (jobs, broker, Link::passed(theirs).unwrap())
    }

    /// A vtium.conf of `policy` with one head, `left`, which takes every
    /// display.
    fn heads(policy: &str) -> String {
        format!("version = 1\npolicy = {policy}\n[head left]\n[rules]\ndisplay * -> left\n")
    }

    fn reloads(jobs: &mut Jobs) -> &mut Reloads {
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
    fn order(drawer: &Link) -> Option<Vec<u8>> {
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
        std::fs::write(&script, "#!/bin/sh\necho OTHER-LOGIN\nexec sleep 1000\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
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
    // keys a session reads at its start, such as the login command, while
    // a key that waits for its head to start again, such as the caps on
    // consoles, keeps its running value, as in the drawing process.
    #[test]
    fn a_reload_gives_the_next_session_its_keys_and_keeps_the_caps() {
        let scratch = Scratch::new("next-session");
        let (mut jobs, broker, drawer) = started(&scratch, "", "echo FIRST-LOGIN; sleep 1000");
        let mut out = Outbox::new(&broker);
        let script = scratch.0.join("new-login");
        std::fs::write(&script, "#!/bin/sh\necho NEW-LOGIN\nexec sleep 1000\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        scratch.conf(&format!(
            "login = {}\nhead-consoles-max = 1\n",
            script.display()
        ));
        reloads(&mut jobs).ask();
        jobs.tick(&mut out);
        assert!(order(&drawer).is_some());
        let sessions = &mut jobs.processes.sessions;
        for id in [1, 2] {
            let master = sessions
                .open(&console("left", id), &GRID, Display::Kms, true)
                .unwrap_or_else(|e| panic!("console {id}: {e:?}"));
            let said = read_until(&master, "LOGIN");
            assert!(said.contains("NEW-LOGIN"), "console {id}: {said}");
        }
        for id in [1, 2] {
            sessions.close(&console("left", id));
        }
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
        let line = answer(&Reloaded::Applied {
            next_session,
            restart,
        });
        let mut want = vec!["ok"];
        let mut session: Vec<&str> = vec!["next-session=term", "next-session=login"];
        session.sort_by_key(|w| number(w.split_once('=').unwrap().1));
        want.extend(session);
        want.push("restart=cluster-width");
        assert_eq!(line, want.join(" "));
        assert_eq!(
            answer(&Reloaded::Applied {
                next_session: KeySet::default(),
                restart: KeySet::default()
            }),
            "ok"
        );
        for (why, code) in [
            (NotApplied::Invalid, "invalid"),
            (NotApplied::Untrusted, "untrusted"),
            (NotApplied::Missing, "missing"),
            (NotApplied::ClosedPolicy, "closed-policy"),
        ] {
            assert_eq!(
                answer(&Reloaded::NotApplied(why)),
                format!("error not-applied {code}")
            );
        }
    }
}
