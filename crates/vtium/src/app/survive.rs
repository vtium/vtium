//! The seat's side of the sessions that survive a vtium restart (ADR-1401
//! D13): where each console's pty master is kept, and how a vtium that
//! starts again puts each kept session back on the console it ran on.
//!
//! The keeper ([`crate::survive`]) holds a copy of each running session's
//! master under the name of its head and console. At the end of each turn
//! the seat tells it which masters run now, so a session whose program
//! started again is kept under its new pty and one that ended is dropped.
//! A starting vtium is given the masters an earlier vtium left. When a
//! head starts, each console whose name has a kept master takes that pty
//! back in place of starting a new session, and a console the head would
//! not open at its start opens again for it, within the caps. A master
//! whose head is gone from vtium.conf, or for which the caps leave no
//! room, is hung up. A kept master whose session ended while no vtium ran
//! counts as that console's program exiting at the start. At its exit,
//! vtium lets go of every session the keeper holds without hanging it up.

use std::os::fd::{BorrowedFd, OwnedFd};
use std::rc::Rc;
use std::time::Duration;

use vtium_platform::pty::Pty;

use super::App;
use super::words;
use crate::head::session::AfterExit;
use crate::respawn::Respawn;
use crate::survive::{Keeper, Kept, Ledger, Name, describe};

/// What the seat keeps through a restart.
#[derive(Default)]
pub(crate) struct Survival {
    keeper: Keeper,
    /// The masters an earlier vtium left, until their consoles start.
    kept: Kept,
    ledger: Ledger,
    /// vtium let go of the sessions the keeper holds, as it exits, so it
    /// tells the keeper nothing more.
    released: bool,
    /// The id the next pty the seat opens or takes back gets.
    next_pty_id: u64,
    /// The names under which the keeper held a second master, which vtium
    /// hung up: the keeper drops every master of such a name when the
    /// first is taken back, and is given it again at the turn's end.
    rekeep: Vec<String>,
    /// Under the privilege split, the consoles whose kept sessions the
    /// root process holds, until their heads start. A head that starts
    /// opens each of them, and asks the root process for its session as
    /// for any other, which the root process answers with the kept master.
    #[cfg(feature = "split")]
    elsewhere: Vec<Name>,
    /// Under the privilege split, the consoles of a started head whose
    /// kept sessions the root process passes back, until each one's pty
    /// comes and is asked to redraw.
    #[cfg(feature = "split")]
    from_root: Vec<Name>,
}

/// What became of a console's kept master at its start.
enum Taken {
    /// Its session runs on in the console.
    Adopted,
    /// Its session ended while no vtium ran.
    Ended,
    /// No master was kept for the console.
    None,
}

impl App {
    /// Keeps each session's master with `keeper` from now on, and gives the
    /// seat `kept`, the masters an earlier vtium left with each name it
    /// kept them under. Each goes back to its console as its head starts;
    /// one whose head is not among the seat's heads is hung up at once.
    pub fn set_survival(&mut self, keeper: Keeper, kept: Vec<(String, OwnedFd)>) {
        let mut kept = Kept::new(kept);
        let heads: Vec<String> = self
            .heads
            .iter()
            .filter(|head| !head.notice_only)
            .map(|head| head.name().to_owned())
            .collect();
        let apart = kept.without_place(|head| heads.iter().any(|h| h == head));
        self.survival = Survival {
            keeper,
            kept,
            next_pty_id: self.survival.next_pty_id,
            ..Survival::default()
        };
        for (name, master) in apart {
            match Name::parse(&name) {
                // A second master under a name whose first has a place:
                // dropping the name would drop the first too.
                Some(n) if heads.contains(&n.head) => {
                    self.survival.rekeep.push(name.clone());
                    self.hang_up_kept(&name, master, words::ANOTHER_SESSION_KEPT_SAME, false);
                }
                Some(_) => self.hang_up_kept(&name, master, words::HEAD_CONF, true),
                None => self.hang_up_kept(&name, master, "", true),
            }
        }
    }

    /// Under the privilege split, takes `names`, the consoles whose
    /// sessions an earlier vtium kept and the root process holds. Each
    /// opens again as its head starts, as a kept master does; the session
    /// of one whose head is not among the seat's heads is hung up at once.
    ///
    /// References:
    /// - ADR-1400 D4, "What the broker does": the broker keeps the pty
    ///   masters through a restart.
    #[cfg(feature = "split")]
    pub(super) fn kept_by_root(&mut self, names: Vec<Name>) {
        let heads: Vec<String> = self
            .heads
            .iter()
            .filter(|head| !head.notice_only)
            .map(|head| head.name().to_owned())
            .collect();
        for name in names {
            if heads.contains(&name.head) {
                self.survival.elsewhere.push(name);
            } else {
                self.let_go_kept(&name, words::HEAD_CONF);
            }
        }
    }

    /// Under the privilege split, asks the root process to hang up the
    /// session kept for `name`, which it holds, for the reason `why`,
    /// which is logged as [`App::hang_up_kept`] logs it.
    #[cfg(feature = "split")]
    fn let_go_kept(&mut self, name: &Name, why: &str) {
        words::hangs_up_session_kept(
            describe(&name.encode()),
            why,
            crate::log_to::warn(module_path!()),
        );
        if let Some(console) = super::broker::console_ref(&name.head, name.console).ok()
            && let Some(courier) = &self.broker
            && let Err(e) = courier.send(&vtium_broker_protocol::Request::CloseSession { console })
        {
            words::cannot_ask_root_process_6(&e, crate::log_to::warn("broker"));
        }
    }

    /// The id of a pty the seat opens or takes back now, which no other
    /// pty of this run has.
    pub(super) fn next_pty_id(&mut self) -> u64 {
        let id = self.survival.next_pty_id;
        self.survival.next_pty_id = id.saturating_add(1);
        id
    }

    /// Hangs up the kept session `name` for the reason `why`, which is
    /// logged while its session still runs: with `forget`, the keeper
    /// drops its copy, and the session's leader gets SIGHUP before the
    /// master closes, as a console that closes does.
    fn hang_up_kept(&mut self, name: &str, master: OwnedFd, why: &str, forget: bool) {
        if forget {
            let Survival { keeper, ledger, .. } = &mut self.survival;
            ledger.forget(keeper, name);
        }
        let Ok(pty) = Pty::adopt(master) else {
            return;
        };
        if Name::parse(name).is_some() {
            words::hangs_up_session_kept(describe(name), why, crate::log_to::warn(module_path!()));
        } else {
            log::warn!("{}", words::HANGS_UP_SESSION_KEPT);
        }
        drop(pty);
    }

    /// Opens on head `h` exactly the consoles it has kept masters for, the
    /// lowest shown, within the caps (ADR-1401 D10), and hangs up each
    /// kept session the caps leave no room for. Returns whether the head
    /// had kept masters, in which case it opens no other console at its
    /// start.
    pub(super) fn open_kept(&mut self, h: usize) -> bool {
        let Some(name) = self.heads.get(h).map(|head| head.name().to_owned()) else {
            return false;
        };
        #[cfg_attr(
            not(feature = "split"),
            expect(unused_mut, reason = "only the split adds ids")
        )]
        let mut ids = self.survival.kept.consoles(&name);
        // Under the privilege split, the root process holds the kept
        // masters, and this head's consoles among them open here too.
        #[cfg(feature = "split")]
        let theirs: Vec<u64> = {
            let (mine, rest): (Vec<Name>, Vec<Name>) = std::mem::take(&mut self.survival.elsewhere)
                .into_iter()
                .partition(|n| n.head == name);
            self.survival.elsewhere = rest;
            let mine: Vec<u64> = mine
                .into_iter()
                .map(|n| {
                    let id = n.console;
                    self.survival.from_root.push(n);
                    id
                })
                .collect();
            for id in &mine {
                let at = ids.binary_search(id).unwrap_or_else(|at| at);
                if ids.get(at) != Some(id) {
                    ids.insert(at, *id);
                }
            }
            mine
        };
        if ids.is_empty() {
            return false;
        }
        // The consoles the other heads have, or will open at their start.
        let others: usize = self
            .heads
            .iter()
            .enumerate()
            .filter(|&(i, head)| i != h && !head.notice_only)
            .map(|(_, head)| {
                if head.started() {
                    head.console_count()
                } else {
                    head.wanted
                }
            })
            .fold(0, usize::saturating_add);
        let room = self.caps.head.min(self.caps.total.saturating_sub(others));
        let App {
            heads,
            config,
            scrollback,
            scrollback_bytes,
            clock,
            ..
        } = self;
        let Some(head) = heads.get_mut(h) else {
            return false;
        };
        let left = head.open_kept(&ids, room, || {
            crate::head::terminal(config, *scrollback, *scrollback_bytes, Rc::clone(clock))
        });
        for id in left {
            if let Some(master) = self.survival.kept.take(&name, id) {
                let key = Name::new(&name, id).encode();
                self.hang_up_kept(&key, master, words::CONSOLE_CAPS_LEAVE_ROOM, true);
            }
            #[cfg(feature = "split")]
            if theirs.contains(&id) {
                let kept = Name::new(&name, id);
                self.survival.from_root.retain(|n| *n != kept);
                self.let_go_kept(&kept, words::CONSOLE_CAPS_LEAVE_ROOM);
            }
        }
        true
    }

    /// Starts the session of head `h`'s console `id` at `since`: the one
    /// kept for it, when an earlier vtium left one that still runs, and
    /// otherwise a new one, as [`App::spawn`] starts it.
    pub(super) fn start_console(&mut self, h: usize, id: u64, since: Duration) {
        match self.adopt_kept(h, id, since) {
            Taken::Adopted => {}
            Taken::Ended => {
                let oneshot = self.oneshot;
                let after = self
                    .heads
                    .get_mut(h)
                    .and_then(|head| head.ended_away(id, since, oneshot));
                if matches!(after, Some(AfterExit::Restart)) {
                    self.spawn(h, id);
                }
                if let Some(exit) = crate::head::session::exit_due(&self.heads) {
                    self.request_exit(exit);
                }
            }
            Taken::None => {
                self.spawn(h, id);
                #[cfg(feature = "split")]
                self.redraw_from_root(h, id);
            }
        }
    }

    /// Under the privilege split, makes the program on head `h`'s console
    /// `id` redraw, when the root process passed back the session an
    /// earlier vtium kept for it. The root process sets the pty to the
    /// console's grid; the redraw is the drawing process's, as in one
    /// process, since it holds the pty in its loop. A console whose
    /// session runs in its session process holds no pty here: the
    /// session process redraws the program as it starts on the pty, as
    /// it does at every start.
    ///
    /// References:
    /// - ADR-1400 D4, "The third slice's design": a restart keeps each
    ///   console's session and asks its program to redraw.
    #[cfg(feature = "split")]
    fn redraw_from_root(&mut self, h: usize, id: u64) {
        let Some(head) = self.heads.get_mut(h) else {
            return;
        };
        let name = Name::new(head.name(), id);
        let Some(at) = self.survival.from_root.iter().position(|n| *n == name) else {
            return;
        };
        self.survival.from_root.swap_remove(at);
        let Some(size) = head.console_pty_size(id) else {
            return;
        };
        if let Some(pty) = head.console_mut(id).and_then(|c| c.session.pty_mut())
            && let Err(e) = pty.redraw(size)
        {
            words::head_console_cannot_size(
                &name.head,
                id,
                &e,
                crate::log_to::warn(module_path!()),
            );
        }
    }

    /// Puts the master kept for head `h`'s console `id` back in the
    /// console: the pty is adopted, set to the console's size with a
    /// redraw, and watched by the loop.
    fn adopt_kept(&mut self, h: usize, id: u64, since: Duration) -> Taken {
        let Some(head_name) = self.heads.get(h).map(|head| head.name().to_owned()) else {
            return Taken::None;
        };
        let Some(master) = self.survival.kept.take(&head_name, id) else {
            return Taken::None;
        };
        let name = Name::new(&head_name, id).encode();
        let rekeep = self.survival.rekeep.contains(&name);
        if rekeep {
            self.survival.rekeep.retain(|n| *n != name);
        }
        let mut pty = match Pty::adopt(master) {
            Ok(pty) => pty,
            Err(_) => {
                log::info!(
                    "display-group {head_name}: console {id}: its session ended while vtium was away"
                );
                let Survival { keeper, ledger, .. } = &mut self.survival;
                ledger.forget(keeper, &name);
                return Taken::Ended;
            }
        };
        if let Some(size) = self.heads.get(h).and_then(|head| head.console_pty_size(id))
            && let Err(e) = pty.redraw(size)
        {
            words::head_console_cannot_size_2(
                &head_name,
                id,
                &e,
                crate::log_to::warn(module_path!()),
            );
        }
        if let Err(e) = self.watch(h, id, &mut pty) {
            words::head_console_cannot_watch(
                &head_name,
                id,
                &e,
                crate::log_to::warn(module_path!()),
            );
            let Survival { keeper, ledger, .. } = &mut self.survival;
            ledger.forget(keeper, &name);
            return Taken::None;
        }
        let pty_id = self.next_pty_id();
        let Survival { keeper, ledger, .. } = &mut self.survival;
        if rekeep {
            // Drops the second master too; the turn's end keeps this one
            // again.
            ledger.forget(keeper, &name);
        } else {
            ledger.held(name, pty_id);
        }
        let Some(console) = self.heads.get_mut(h).and_then(|head| head.console_mut(id)) else {
            return Taken::None;
        };
        console.session.set_pty(Some(pty));
        console.pty_id = Some(pty_id);
        console.respawn = Some(Respawn::recovered(since));
        log::info!(
            "display-group {head_name}: console {id} takes back the session that outlived the last vtium"
        );
        Taken::Adopted
    }

    /// Tells the keeper which masters run now: each console's with a
    /// session, under its head's name and its id.
    pub(super) fn sync_kept(&mut self) {
        let App {
            heads, survival, ..
        } = self;
        if !survival.keeper.keeps() || survival.released {
            return;
        }
        let live: Vec<(String, u64, BorrowedFd<'_>)> = heads
            .iter()
            .filter(|head| !head.notice_only)
            .flat_map(|head| {
                head.consoles().filter_map(|c| {
                    let pty = c.session.pty()?;
                    Some((
                        Name::new(head.name(), c.id).encode(),
                        c.pty_id?,
                        pty.master(),
                    ))
                })
            })
            .collect();
        survival.ledger.sync(&mut survival.keeper, live);
    }

    /// Lets go of every session the keeper holds, as vtium exits, without
    /// hanging it up, so that the next vtium takes it back, and tells the
    /// keeper nothing from then on. A session the keeper does not hold
    /// stays in its console, and dropping the seat hangs it up.
    ///
    /// Under the privilege split, the root process started each session
    /// and keeps its master, so the drawing process lets every such session
    /// go, whatever its own keeper. The root process then keeps each
    /// session its keeper holds and hangs up the rest.
    ///
    /// References:
    /// - ADR-1400 D4, "What the broker does": the broker keeps the pty
    ///   masters through a restart.
    pub fn release_sessions(&mut self) {
        let keeps = self.survival.keeper.keeps();
        // Only a build with the split has sessions another process started.
        let split = cfg!(feature = "split");
        if !(keeps || split) || self.survival.released {
            return;
        }
        if keeps {
            self.sync_kept();
        }
        self.survival.released = true;
        let App {
            heads, survival, ..
        } = self;
        for head in heads.iter_mut() {
            let name = head.name().to_owned();
            for console in head.consoles_mut() {
                // A session in its session process: the root process
                // holds its pty, and keeps it as for any other.
                #[cfg(feature = "session-processes")]
                if console.session.let_go_elsewhere() {
                    continue;
                }
                let elsewhere = split && console.session.pty().is_some_and(Pty::started_elsewhere);
                let held = keeps
                    && survival
                        .ledger
                        .holds(&Name::new(&name, console.id).encode());
                if (elsewhere || held)
                    && let Some(pty) = console.session.take_pty()
                {
                    pty.release();
                }
            }
        }
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test's set-up fails loudly")]
#[expect(clippy::indexing_slicing, reason = "a test indexes the heads it built")]
#[expect(
    clippy::disallowed_methods,
    reason = "the loop's clock in a test, as the seat's tests read it"
)]
mod tests {
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::Instant;

    use rustix::event::{PollFd, PollFlags, poll};
    use rustix::process::{Pid, PidfdFlags, WaitOptions, pidfd_open, waitpid};
    use vtium_platform::event_loop::Loop;
    use vtium_platform::pty::{Erase, Size};
    use vtium_platform::vt::FakeVt;

    use super::*;
    use crate::app::tests::{Still, no_fonts, shown};
    use crate::scratch::Scratch;
    use crate::survive::hold;

    /// A session an earlier vtium started and let go of at its exit: its
    /// leader's process id and a copy of its master, which the keeper
    /// held. It starts at 10x5, a size no seat here draws.
    fn left_running(script: &str) -> (u32, OwnedFd) {
        let mut sh = Command::new("/bin/sh");
        sh.args(["-c", script]);
        let size = Size {
            cols: 10,
            rows: 5,
            cell_width: 8,
            cell_height: 16,
        };
        let pty = Pty::spawn(sh, size, Erase::Delete).unwrap();
        let pid = pty.child_id().unwrap();
        let master = pty.master().try_clone_to_owned().unwrap();
        pty.release();
        (pid, master)
    }

    fn pid(raw: u32) -> Pid {
        Pid::from_raw(i32::try_from(raw).unwrap()).unwrap()
    }

    /// Whether the process `raw`, a child of the test, exits within 10 s;
    /// it is reaped when it does.
    fn exits(raw: u32) -> bool {
        let pidfd = pidfd_open(pid(raw), PidfdFlags::empty()).unwrap();
        let mut fds = [PollFd::new(&pidfd, PollFlags::IN)];
        let timeout = rustix::time::Timespec {
            tv_sec: 10,
            tv_nsec: 0,
        };
        let done = poll(&mut fds, Some(&timeout)).unwrap() == 1;
        if done {
            let _ = waitpid(Some(pid(raw)), WaitOptions::empty());
        }
        done
    }

    /// Whether the process `raw` still runs.
    fn runs(raw: u32) -> bool {
        let Ok(pidfd) = pidfd_open(pid(raw), PidfdFlags::empty()) else {
            return false;
        };
        let mut fds = [PollFd::new(&pidfd, PollFlags::IN)];
        poll(&mut fds, Some(&rustix::time::Timespec::default())).unwrap() == 0
    }

    /// Ends the session `raw` leads, and reaps it.
    fn end(raw: u32) {
        let _ = rustix::process::kill_process_group(pid(raw), rustix::process::Signal::KILL);
        let _ = waitpid(Some(pid(raw)), WaitOptions::empty());
    }

    /// A seat whose new sessions run `script`, with one display, set up
    /// with `set` before its start, shown, after its first turn.
    fn seat(options: &[&str], script: &str, set: impl FnOnce(&mut App)) -> (Loop<App>, App) {
        let env = vec![("PATH".into(), "/usr/bin:/bin".into())];
        seat_with_env(options, script, env, set)
    }

    /// [`seat`], vtium's environment `env`.
    fn seat_with_env(
        options: &[&str],
        script: &str,
        env: Vec<(OsString, OsString)>,
        set: impl FnOnce(&mut App),
    ) -> (Loop<App>, App) {
        let args: Vec<OsString> = ["--font-size=16"]
            .iter()
            .chain(options)
            .chain(&["--login", "--", "/bin/sh", "-c", script])
            .map(OsString::from)
            .collect();
        let loaded = crate::config::load(&args, &mut |_: &Path| Ok(None));
        let lp: Loop<App> = Loop::new().unwrap();
        let mut app = App::new(
            loaded.config,
            Box::new(FakeVt::new()),
            lp.handle(),
            Rc::new(Instant::now),
            env,
        );
        app.set_font_sources(no_fonts());
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Still::new(&[(1, "A")])),
        );
        set(&mut app);
        app.start();
        shown(&mut app);
        (lp, app)
    }

    /// Turns the loop until `done`, at most 500 turns of up to 10 ms.
    fn until(lp: &mut Loop<App>, app: &mut App, done: impl Fn(&App) -> bool) -> bool {
        for _ in 0..500 {
            if done(app) {
                return true;
            }
            lp.dispatch(Some(Duration::from_millis(10)), app).unwrap();
            app.turn(Instant::now());
        }
        done(app)
    }

    fn shows(app: &App, text: &str) -> bool {
        app.screen_text().iter().any(|row| row.contains(text))
    }

    const FRESH: &str = "echo fresh; while read a; do echo new:$a; done";

    // ADR-1401 D13: the session an earlier vtium left goes back to its
    // console, set to the console's size, and answers as it did; no new
    // session starts there.
    #[test]
    fn a_kept_session_goes_back_to_its_console_at_its_size() {
        let (leader, master) = left_running("while read a; do echo got:$a; done");
        let held = master.try_clone().unwrap();
        let (mut lp, mut app) = seat(&[], FRESH, |app| {
            app.set_survival(Keeper::Off, vec![("pty.1.console".into(), master)]);
        });
        let pty = app.heads()[0].pty().unwrap();
        assert!(pty.adopted(), "the console took the kept pty back");
        assert_eq!(pty.child_id(), Some(leader));
        let size = app.heads()[0].console_pty_size(1).unwrap();
        let now = rustix::termios::tcgetwinsize(&held).unwrap();
        assert_eq!(
            (now.ws_col, now.ws_row),
            (size.cols, size.rows),
            "the kept pty has the console's size"
        );
        if let Some(pty) = app
            .heads
            .get_mut(0)
            .and_then(|h| h.console.session.pty_mut())
        {
            pty.write(b"on\r");
        }
        assert!(until(&mut lp, &mut app, |a| shows(a, "got:on")));
        assert!(!shows(&app, "fresh"), "no new session started");
        drop(app);
        end(leader);
    }

    /// A program that redraws only when the size it reads differs from
    /// the one it had, as zsh and bash do: at each `SIGWINCH` it reads the
    /// size, and prints `redrawn ROWSxCOLS` when the size changed.
    const REDRAWS_ON_A_NEW_SIZE: &str = "import fcntl, signal, struct, termios
def size():
    return struct.unpack('HHHH', fcntl.ioctl(0, termios.TIOCGWINSZ, bytes(8)))[:2]
last = size()
def winch(*_):
    global last
    now = size()
    if now != last:
        print('redrawn %dx%d' % now, flush=True)
    last = now
signal.signal(signal.SIGWINCH, winch)
print('ready', flush=True)
while True:
    signal.pause()
";

    /// Reads `master` until its program has printed `ready`, at most 10 s.
    fn ready(master: &OwnedFd) {
        let mut seen = Vec::new();
        let timeout = rustix::time::Timespec {
            tv_sec: 10,
            tv_nsec: 0,
        };
        while !String::from_utf8_lossy(&seen).contains("ready") {
            let mut fds = [PollFd::new(master, PollFlags::IN)];
            assert_eq!(poll(&mut fds, Some(&timeout)).unwrap(), 1, "never ready");
            let mut buf = [0; 256];
            let n = rustix::io::read(master, &mut buf).unwrap();
            seen.extend_from_slice(&buf[..n]);
        }
    }

    // ADR-1401 D13, item 5: a kept session that already has the console's
    // size redraws all the same. Setting the size the pty holds sends no
    // SIGWINCH, and zsh and bash ignore a SIGWINCH that brings no new
    // size, so the program sees one row fewer first, and then the
    // console's size.
    #[test]
    fn a_kept_session_at_the_consoles_size_redraws() {
        let size = {
            let (_lp, app) = seat(&[], FRESH, |_| {});
            app.heads()[0].console_pty_size(1).unwrap()
        };
        let mut python = Command::new("python3");
        python.args(["-c", REDRAWS_ON_A_NEW_SIZE]);
        let pty = Pty::spawn(python, size, Erase::Delete).unwrap();
        let leader = pty.child_id().unwrap();
        let master = pty.master().try_clone_to_owned().unwrap();
        pty.release();
        ready(&master);
        let (mut lp, mut app) = seat(&[], FRESH, |app| {
            app.set_survival(Keeper::Off, vec![("pty.1.console".into(), master)]);
        });
        assert!(app.heads()[0].pty().unwrap().adopted());
        let redrawn = format!("redrawn {}x{}", size.rows, size.cols);
        assert!(
            until(&mut lp, &mut app, |a| shows(a, &redrawn)),
            "{:?}",
            app.screen_text()
        );
        drop(app);
        end(leader);
    }

    // A kept session whose program ended while no vtium ran counts as an
    // exit at the start: under respawn its console starts a new session,
    // and under oneshot the console ends.
    #[test]
    fn a_kept_session_that_ended_meanwhile_counts_as_an_exit() {
        for (options, fresh) in [(&[][..], true), (&["--oneshot"][..], false)] {
            let (leader, master) = left_running("exit 0");
            assert!(exits(leader), "the earlier session ends");
            let (mut lp, mut app) = seat(options, FRESH, |app| {
                app.set_survival(Keeper::Off, vec![("pty.1.console".into(), master)]);
            });
            if fresh {
                assert!(
                    until(&mut lp, &mut app, |a| shows(a, "fresh")),
                    "a new session"
                );
                assert!(!app.heads()[0].pty().unwrap().adopted());
            } else {
                assert!(app.heads()[0].pty().is_none(), "the console ended");
                assert!(app.heads()[0].ended());
            }
        }
    }

    // A kept session whose head is gone from vtium.conf has no console,
    // so vtium hangs it up.
    #[test]
    fn a_kept_session_with_no_head_is_hung_up() {
        let (leader, master) = left_running("while read a; do :; done");
        let (_lp, _app) = seat(&[], FRESH, |app| {
            app.set_survival(Keeper::Off, vec![("pty.1.gone".into(), master)]);
        });
        assert!(exits(leader), "the session got SIGHUP");
    }

    // At vtium's exit, a session its keeper holds runs on, and the keeper
    // still holds its master for the next vtium.
    #[test]
    fn a_held_session_outlives_the_vtium_that_started_it() {
        let dir = Scratch::new("app-survive");
        let path = hold::socket_path(&dir);
        let listener = rustix::net::socket_with(
            rustix::net::AddressFamily::UNIX,
            rustix::net::SocketType::SEQPACKET,
            rustix::net::SocketFlags::CLOEXEC,
            None,
        )
        .unwrap();
        rustix::net::bind(&listener, &rustix::net::SocketAddrUnix::new(&path).unwrap()).unwrap();
        rustix::net::listen(&listener, 4).unwrap();
        let holder = std::thread::spawn(move || hold::serve(listener));

        let client = hold::Client::connect(&path).unwrap();
        let (mut lp, mut app) = seat(&[], FRESH, |app| {
            app.set_survival(Keeper::Hold(client), Vec::new());
        });
        assert!(until(&mut lp, &mut app, |a| shows(a, "fresh")));
        let leader = app.heads()[0].pty().and_then(Pty::child_id).unwrap();
        // vtium ends as SIGTERM ends it, through its turns, then lets go of
        // the seat as main does.
        app.request_exit(crate::app::Exit::Signal);
        assert!(until(&mut lp, &mut app, |a| a.finished().is_some()));
        app.release_sessions();
        drop(app);
        drop(lp);
        assert!(runs(leader), "the session runs on after vtium's exit");

        let next = hold::Client::connect(&path).unwrap();
        let mut kept = Kept::new(next.take().unwrap());
        assert!(
            kept.take("console", 1).is_some(),
            "the holder holds console 1"
        );
        next.forget(&Name::new("console", 1).encode()).unwrap();
        drop(next);
        assert!(holder.join().unwrap().is_ok());
        end(leader);
    }

    /// A holder serving on a socket in a directory of its own: the
    /// directory, the socket's path and the holder's thread.
    fn holder(
        name: &str,
    ) -> (
        Scratch,
        PathBuf,
        std::thread::JoinHandle<std::io::Result<()>>,
    ) {
        let dir = Scratch::new(&format!("app-{name}"));
        let path = hold::socket_path(&dir);
        let listener = rustix::net::socket_with(
            rustix::net::AddressFamily::UNIX,
            rustix::net::SocketType::SEQPACKET,
            rustix::net::SocketFlags::CLOEXEC,
            None,
        )
        .unwrap();
        rustix::net::bind(&listener, &rustix::net::SocketAddrUnix::new(&path).unwrap()).unwrap();
        rustix::net::listen(&listener, 4).unwrap();
        (dir, path, std::thread::spawn(move || hold::serve(listener)))
    }

    // The maintainer's answer of 2026-11-06 (ADR-1401 D13): a head with
    // kept sessions opens exactly those consoles and no fresh one, and
    // shows the lowest. Consoles 2 to 5 under display-group-consoles-max 4 all come
    // back, and nothing is hung up.
    #[test]
    fn a_head_with_kept_sessions_opens_exactly_those_consoles() {
        let kept: Vec<(u64, u32, OwnedFd)> = (2..=5)
            .map(|id| {
                let (leader, master) = left_running("while read a; do :; done");
                (id, leader, master)
            })
            .collect();
        let leaders: Vec<(u64, u32)> = kept.iter().map(|&(id, leader, _)| (id, leader)).collect();
        let named = kept
            .into_iter()
            .map(|(id, _, master)| (Name::new("console", id).encode(), master))
            .collect();
        let (_lp, app) = seat(&["--display-group-consoles-max=4"], FRESH, |app| {
            app.set_survival(Keeper::Off, named);
        });
        let head = &app.heads()[0];
        let ids: Vec<u64> = head.consoles().map(|c| c.id).collect();
        assert_eq!(ids, [2, 3, 4, 5], "the kept consoles, the lowest shown");
        for (id, leader) in &leaders {
            let console = head.consoles().find(|c| c.id == *id).unwrap();
            let frame = console.session.frame_shown();
            assert_eq!((frame.cols(), frame.rows()), head.grid(), "console {id}");
            let pty = console.session.pty();
            assert_eq!(pty.and_then(Pty::child_id), Some(*leader), "console {id}");
            assert!(runs(*leader), "console {id}'s session runs");
        }
        drop(app);
        for (_, leader) in leaders {
            end(leader);
        }
    }

    // Two masters kept under one console's name: the second is hung up,
    // and the keeper ends up holding the first, which the console took
    // back, and only it.
    #[test]
    fn a_second_master_for_one_console_is_hung_up_and_the_first_kept() {
        let (first, master) = left_running("while read a; do :; done");
        let (second, again) = left_running("while read a; do :; done");
        let held = master.try_clone().unwrap();
        let (_dir, path, holder) = holder("duplicate");
        let client = hold::Client::connect(&path).unwrap();
        let name = Name::new("console", 1).encode();
        let (mut lp, mut app) = seat(&[], FRESH, |app| {
            app.set_survival(
                Keeper::Hold(client),
                vec![(name.clone(), master), (name.clone(), again)],
            );
        });
        assert!(exits(second), "the second session is hung up");
        assert_eq!(app.heads()[0].pty().and_then(Pty::child_id), Some(first));
        app.request_exit(crate::app::Exit::Signal);
        assert!(until(&mut lp, &mut app, |a| a.finished().is_some()));
        app.release_sessions();
        drop(app);
        drop(lp);
        let next = hold::Client::connect(&path).unwrap();
        let kept = next.take().unwrap();
        let pts = |fd| rustix::pty::ptsname(fd, Vec::new()).unwrap();
        let names: Vec<&str> = kept.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, [name.as_str()], "one master kept");
        assert_eq!(pts(&kept[0].1), pts(&held), "the first session's");
        next.forget(&name).unwrap();
        drop(next);
        assert!(holder.join().unwrap().is_ok());
        end(first);
    }

    /// Types `text` on a keyboard that follows the focus.
    fn typed(app: &mut App, text: &str) {
        use vtium_platform::input::{InputEvent, KeyEvent, Mods};
        for c in text.chars() {
            let keysym = if c == '\r' { 0xff0d } else { u32::from(c) };
            let key = KeyEvent {
                keycode: 0,
                ascii: 0,
                unshifted: 0,
                shifted: 0,
                base: None,
                mods: Mods::empty(),
                keysyms: vec![keysym],
                codepoints: vec![(c != '\r').then_some(c)],
                repeat: false,
            };
            app.input_event(InputEvent::Key(key), Instant::now());
        }
    }

    // ADR-1401 D16, the maintainer's answer of 2026-11-13: a restart of
    // vtium ends a hand-over of the display. The session that sent
    // setBackground outlives the vtium it paused, and the next vtium, which
    // knows of no hand-over, takes its display and sends keys to the
    // console again. A setForeground the session sends then ends no
    // hand-over, and vtium ignores it.
    // covers: platform.hand-back
    #[test]
    fn a_restart_ends_a_hand_over() {
        let (_dir, path, holder) = holder("hand-over");
        let script = "echo fresh; while read a; do case \"$a\" in \
                      bg) printf '\\033]setBackground\\007';; \
                      fg) printf '\\033]setForeground\\007';; esac; \
                      echo \"got:$a\"; done";
        let client = hold::Client::connect(&path).unwrap();
        let (mut lp, mut app) = seat(&[], script, |app| {
            app.set_survival(Keeper::Hold(client), Vec::new());
        });
        assert!(until(&mut lp, &mut app, |a| shows(a, "fresh")));
        typed(&mut app, "bg\r");
        assert!(
            until(&mut lp, &mut app, |a| a.wholly_paused(0)),
            "the hand-over pauses the head"
        );
        typed(&mut app, "k\r");
        let leader = app.heads()[0].pty().and_then(Pty::child_id).unwrap();
        app.request_exit(crate::app::Exit::Signal);
        assert!(until(&mut lp, &mut app, |a| a.finished().is_some()));
        app.release_sessions();
        drop(app);
        drop(lp);
        assert!(runs(leader), "the session outlives vtium");

        let next = hold::Client::connect(&path).unwrap();
        let masters = next.take().unwrap();
        let (mut lp, mut app) = seat(&[], FRESH, |app| {
            app.set_survival(Keeper::Hold(next), masters);
        });
        assert!(
            app.heads()[0].pty().unwrap().adopted(),
            "the session is back"
        );
        assert!(!app.wholly_paused(0), "the new vtium knows of no hand-over");
        typed(&mut app, "x\r");
        assert!(
            until(&mut lp, &mut app, |a| shows(a, "got:x")),
            "keys reach it"
        );
        typed(&mut app, "fg\r");
        assert!(until(&mut lp, &mut app, |a| shows(a, "got:fg")));
        typed(&mut app, "y\r");
        assert!(
            until(&mut lp, &mut app, |a| shows(a, "got:y")),
            "the setForeground changed nothing"
        );
        assert!(
            !shows(&app, "got:k"),
            "the key typed while paused never arrived"
        );
        app.request_exit(crate::app::Exit::Signal);
        assert!(until(&mut lp, &mut app, |a| a.finished().is_some()));
        app.release_sessions();
        drop(app);
        drop(lp);
        let last = hold::Client::connect(&path).unwrap();
        for (name, _) in last.take().unwrap() {
            last.forget(&name).unwrap();
        }
        drop(last);
        assert!(holder.join().unwrap().is_ok());
        end(leader);
    }

    // No session inherits what systemd says to vtium alone, through the
    // seat as main builds it, with reset-env off.
    #[test]
    fn no_session_inherits_systemds_variables() {
        let env = [
            ("PATH", "/usr/bin:/bin"),
            ("HOME", "/home-of-the-test"),
            ("NOTIFY_SOCKET", "/run/systemd/notify"),
            ("INVOCATION_ID", "1234"),
            ("MEMORY_PRESSURE_WATCH", "/sys/fs/cgroup/memory.pressure"),
        ]
        .iter()
        .map(|(k, v)| ((*k).into(), (*v).into()))
        .collect();
        let script = "echo \"N=${NOTIFY_SOCKET:-none} I=${INVOCATION_ID:-none} M=${MEMORY_PRESSURE_WATCH:-none} H=$HOME\"; read a";
        let (mut lp, mut app) = seat_with_env(&["--no-reset-env"], script, env, |_| {});
        assert!(until(&mut lp, &mut app, |a| shows(
            a,
            "H=/home-of-the-test"
        )));
        assert!(shows(&app, "N=none I=none M=none H=/home-of-the-test"));
    }
}
