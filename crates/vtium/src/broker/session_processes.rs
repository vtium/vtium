//! The session processes the root process starts, one for each console
//! whose session the drawing process opened and asked one for.
//!
//! The root process starts each one as it starts the drawing process: it
//! forks, the child drops root to the account `vtium-session`, and the
//! child runs vtium's own binary again, in the session process's role.
//! The child takes one end of a new `SOCK_SEQPACKET` socket on its
//! descriptor 3. Before the root process hands the other end to the
//! drawing process, it sends the console's pty master over it, as the
//! session protocol's first message, `Pty`. So the session process takes
//! its pty from the root process alone, and the drawing process only ever
//! holds the end of a socket whose first message has been read.
//!
//! When a session process dies while its console's session is open, the
//! root process starts it again on the same pty master and passes the
//! drawing process the end of the new socket. The new process starts
//! from a blank terminal. The console's respawn count bounds the restarts:
//! a session process that dies too soon after its start too many times
//! running is not started again, and the drawing process learns that it
//! ended.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": the broker starts each
//!   session process with the setup of a helper, and passes it the pty
//!   master and its end of a socket to the compositor.
//! - ADR-1400 D4, "When the drawer dies": a dead session process starts
//!   again on the same master, within the console's respawn count.
//! - ADR-1400 D4, "The third slice's design": a restart keeps no terminal
//!   state.
//! - ADR-1401 D1: the respawn count, 5 quick exits running.

use std::collections::{BTreeMap, VecDeque};
use std::ffi::OsString;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::PathBuf;
use std::time::Duration;

use rustix::process::{Signal, WaitId, WaitIdOptions};
use vtium::respawn::{Next, Respawn};
use vtium_session_protocol::{Link, ToSession};

use super::protocol::{ConsoleRef, Errno, Order, Status};
use super::sessions::{Wake, errno, status_of};
use super::start::{self, Account, Program};
use super::words;

/// The word on a session process's command line that tells vtium it runs
/// as a session process.
pub const SESSION: &str = "session";

/// A session process that runs: its pidfd, and its console's respawn
/// count.
struct Running {
    pidfd: OwnedFd,
    respawn: Respawn,
}

/// The session processes the root process runs, by their console.
pub struct SessionProcesses {
    account: Account,
    program: Program,
    /// The root process runs as root, so a child's bounding set empties.
    root: bool,
    wake: Wake,
    running: BTreeMap<ConsoleRef, Running>,
    /// The pidfds of session processes stopped and not yet reaped.
    stopping: Vec<OwnedFd>,
    /// The orders no request asked for: a restarted process's end of its
    /// socket, and the end of a session process that does not come back.
    orders: VecDeque<(Order, Option<OwnedFd>)>,
}

impl SessionProcesses {
    /// The session processes, started from `program` as `account`. `wake`
    /// watches each one's pidfd, so the loop turns once it exits.
    pub fn new(account: Account, program: Program, root: bool, wake: Wake) -> SessionProcesses {
        SessionProcesses {
            account,
            program,
            root,
            wake,
            running: BTreeMap::new(),
            stopping: Vec::new(),
            orders: VecDeque::new(),
        }
    }

    /// vtium's own binary, through `/proc/self/exe` as the drawing process
    /// runs it, in the session process's role. Its environment names the
    /// account [`start::SESSION_ACCOUNT`], whose home is `/`, and keeps of
    /// `broker`, the root process's own, only what the drawing process
    /// keeps, such as the locale.
    pub fn program(arg0: OsString, broker: &[(OsString, OsString)]) -> Program {
        let mut env: Vec<(OsString, OsString)> = broker
            .iter()
            .filter(|(k, _)| {
                start::kept(k) && !matches!(k.to_str(), Some("HOME" | "USER" | "LOGNAME"))
            })
            .cloned()
            .collect();
        env.extend([
            ("HOME".into(), "/".into()),
            ("USER".into(), start::SESSION_ACCOUNT.into()),
            ("LOGNAME".into(), start::SESSION_ACCOUNT.into()),
        ]);
        Program {
            path: PathBuf::from("/proc/self/exe"),
            arg0,
            args: vec![OsString::from(SESSION)],
            clear_env: true,
            env,
        }
    }

    /// Starts the session process of `console`, whose pty master is
    /// `master`, at `now` on the root process's clock, and gives the
    /// drawing process's end of its socket, or why it started none:
    ///
    /// - `EEXIST`: the console's session process runs already.
    /// - any other error: the process did not start.
    pub fn start(
        &mut self,
        console: &ConsoleRef,
        master: BorrowedFd<'_>,
        now: Duration,
    ) -> Result<OwnedFd, Errno> {
        if self.running.contains_key(console) {
            return Err(errno(libc::EEXIST));
        }
        let (ours, running) = self.spawn(master, Respawn::new(now))?;
        self.running.insert(console.clone(), running);
        Ok(ours)
    }

    /// Forks and runs one session process on `master`, and sends it the
    /// master as its first message.
    fn spawn(
        &mut self,
        master: BorrowedFd<'_>,
        respawn: Respawn,
    ) -> Result<(OwnedFd, Running), Errno> {
        let failed = |what: &str, e: &std::io::Error| {
            log::warn!(target: "broker", "vtium's root process cannot start a session process: {what}: {e}");
            errno(e.raw_os_error().unwrap_or(libc::EIO))
        };
        let (ours, theirs) = Link::pair().map_err(|e| failed("its socket", &e))?;
        let theirs = theirs
            .as_fd()
            .try_clone_to_owned()
            .map_err(|e| failed("its socket", &e))?;
        let started = start::spawn(&self.program, &self.account, theirs, self.root)
            .map_err(|e| failed("its process", &e))?;
        // The socket is new and empty, so the first message fits; the
        // process reads it once it has confined itself.
        if let Err(e) = ours.send_to_session(&ToSession::Pty, Some(master)) {
            let _ = rustix::process::pidfd_send_signal(&started.pidfd, Signal::KILL);
            self.stopping.push(started.pidfd);
            return Err(failed("its pty", &e));
        }
        (self.wake)(started.pidfd.as_fd());
        let ours = ours
            .as_fd()
            .try_clone_to_owned()
            .map_err(|e| failed("its socket", &e))?;
        Ok((
            ours,
            Running {
                pidfd: started.pidfd,
                respawn,
            },
        ))
    }

    /// Stops the session process of `console`, when one runs, because its
    /// session closed or ended: it gets `SIGKILL` and does not start
    /// again.
    pub fn stop(&mut self, console: &ConsoleRef) {
        if let Some(running) = self.running.remove(console) {
            let _ = rustix::process::pidfd_send_signal(&running.pidfd, Signal::KILL);
            self.stopping.push(running.pidfd);
        }
    }

    /// Reaps each session process that has exited at `now`. One whose
    /// console's session is still open, which `master` gives, starts
    /// again on that master unless its respawn count is spent; the
    /// drawing process gets the end of the new socket, or the news that
    /// the console's session process ended.
    pub fn reap<'a>(
        &mut self,
        now: Duration,
        master: impl Fn(&ConsoleRef) -> Option<BorrowedFd<'a>>,
    ) {
        self.stopping.retain(|pidfd| ended(pidfd.as_fd()).is_none());
        let done: Vec<(ConsoleRef, Status)> = self
            .running
            .iter()
            .filter_map(|(c, r)| ended(r.pidfd.as_fd()).map(|status| (c.clone(), status)))
            .collect();
        for (console, status) in done {
            let Some(mut running) = self.running.remove(&console) else {
                continue;
            };
            let Some(master) = master(&console) else {
                continue;
            };
            if running.respawn.exited(now, false) != Next::Restart {
                log::warn!(target: "broker", "{}", words::session_process_too_quick(&console));
                self.orders
                    .push_back((Order::SessionProcessEnd { console, status }, None));
                continue;
            }
            log::info!(target: "broker", "{}", words::session_process_restarted(&console, status));
            match self.spawn(master, running.respawn) {
                Ok((ours, again)) => {
                    running = again;
                    self.running.insert(console.clone(), running);
                    self.orders.push_back((
                        Order::SessionProcess {
                            console,
                            started: Ok(()),
                        },
                        Some(ours),
                    ));
                }
                Err(_) => self
                    .orders
                    .push_back((Order::SessionProcessEnd { console, status }, None)),
            }
        }
    }

    /// The next order no request asked for.
    pub fn next_order(&mut self) -> Option<(Order, Option<OwnedFd>)> {
        self.orders.pop_front()
    }

    /// Stops every session process, at the drawing process's end.
    pub fn end(&mut self) {
        let consoles: Vec<ConsoleRef> = self.running.keys().cloned().collect();
        for console in consoles {
            self.stop(&console);
        }
    }

    /// The pidfd of `console`'s session process, when one runs.
    #[cfg(test)]
    pub fn pidfd(&self, console: &ConsoleRef) -> Option<BorrowedFd<'_>> {
        self.running.get(console).map(|r| r.pidfd.as_fd())
    }
}

/// How the process behind `pidfd` ended, once it has, reaped through the
/// pidfd.
fn ended(pidfd: BorrowedFd<'_>) -> Option<Status> {
    let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG;
    loop {
        match rustix::process::waitid(WaitId::PidFd(pidfd), options) {
            Ok(Some(status)) => return Some(status_of(&status)),
            Ok(None) => return None,
            Err(rustix::io::Errno::INTR) => {}
            // reaped already: nothing more to learn
            Err(_) => return Some(Status::Code(0)),
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "a test fails by panicking"
)]
mod tests {
    use std::os::fd::AsFd;

    use vtium_broker_protocol::Got;
    use vtium_session_protocol::{FromSession, Grid as SessionGrid, Layout};

    use super::super::Serve;
    use super::super::outbox::Outbox;
    use super::super::protocol::{Display, Link as DrawerLink, Request};
    use super::super::sessions::Sessions;
    use super::super::sessions::tests::{GRID, WIDE, conf, console, jobs, watching};
    use super::super::store::Nowhere;
    use super::*;

    /// The test binary's own account, which the stand-in runs as.
    fn me() -> Account {
        Account {
            uid: rustix::process::getuid().as_raw(),
            gid: rustix::process::getgid().as_raw(),
            groups: None,
        }
    }

    /// This test binary as the real session process.
    fn stand_in() -> Program {
        let (path, args, var) =
            crate::session_process::tests::this_binary("session_process::tests::stand_in", "1");
        Program {
            path,
            arg0: "vtium".into(),
            args,
            clear_env: false,
            env: vec![var],
        }
    }

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// The next order the drawer reads.
    fn next(drawer: &DrawerLink) -> (Order, Option<OwnedFd>) {
        match drawer.next_order().unwrap() {
            Got::Message(Ok(got)) => got,
            other => panic!("no order: {other:?}"),
        }
    }

    /// Starts the session process at the other end of `end` as the
    /// compositor does, with the settings and then the grid `grid`, and
    /// gives the layout of the screen file it sends, waiting for it. The
    /// process then runs the console's terminal on its pty, and sets the
    /// pty to the grid.
    fn sized(end: &Link, grid: SessionGrid) -> Layout {
        let bytes = crate::session_process::tests::record().encode();
        let file = vtium_session_protocol::write_sealed("record", &bytes).unwrap();
        let settings = ToSession::Settings {
            bytes: u32::try_from(bytes.len()).unwrap(),
            recolor: vtium_session_protocol::Recolor::Now,
        };
        end.send_to_session(&settings, Some(file.as_fd())).unwrap();
        end.send_to_session(&ToSession::Size(grid), None).unwrap();
        screen(end)
    }

    /// Waits until the pty whose master is `master` has `grid`'s columns
    /// and rows, which only the session process that holds the pty sets;
    /// the wait is bounded, so the test fails instead of hanging.
    fn pty_takes(master: std::os::fd::BorrowedFd<'_>, grid: SessionGrid) {
        for _ in 0..200 {
            let size = rustix::termios::tcgetwinsize(master).unwrap();
            if (size.ws_col, size.ws_row) == (grid.cols, grid.rows) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the pty did not take the grid the session process was sent");
    }

    /// The grid a stand-in compositor sets for the console, which differs
    /// from the pty's.
    const SET: SessionGrid = SessionGrid {
        cols: 120,
        rows: 40,
        cell_width: 8,
        cell_height: 16,
    };

    /// The layout of the next screen file that the session process at the
    /// other end of `end` sends, waiting for it.
    fn screen(end: &Link) -> Layout {
        for _ in 0..200 {
            let mut fds = [rustix::event::PollFd::new(
                end,
                rustix::event::PollFlags::IN,
            )];
            let tick = rustix::event::Timespec {
                tv_sec: 0,
                tv_nsec: 50_000_000,
            };
            let _ = rustix::event::poll(&mut fds, Some(&tick));
            match end.next_from_session().unwrap() {
                vtium_session_protocol::Got::Message(Ok((
                    FromSession::Screen { layout },
                    Some(_),
                ))) => {
                    return layout;
                }
                // a running session's frames and requests come between
                vtium_session_protocol::Got::Nothing
                | vtium_session_protocol::Got::Message(Ok((_, None))) => {}
                other => panic!("the session process sent {other:?}, not its screen"),
            }
        }
        panic!("the session process sent no screen");
    }

    /// Waits until the process behind `pidfd` has exited.
    fn exited(pidfd: BorrowedFd<'_>) {
        let mut fds = [rustix::event::PollFd::new(
            &pidfd,
            rustix::event::PollFlags::IN,
        )];
        let bound = rustix::event::Timespec {
            tv_sec: 10,
            tv_nsec: 0,
        };
        assert_eq!(rustix::event::poll(&mut fds, Some(&bound)).unwrap(), 1);
    }

    // ADR-1400 D4, "One process for each session": the drawing process
    // asks for a console's session process once the console's session is
    // open, and gets its end of the process's socket. The process takes
    // the console's pty master from the root process, so the grid the
    // drawing process sets reaches the console's pty, and it sends a
    // screen file for each grid the drawing process sets.
    #[test]
    fn a_session_process_starts_on_its_consoles_pty_and_sends_a_screen_file_for_each_grid() {
        let (mut jobs, _) = jobs(conf("sleep 1000", "exit 0", WIDE));
        let (_, wake) = watching();
        jobs.processes.session_processes =
            Some(SessionProcesses::new(me(), stand_in(), false, wake));
        let (link, theirs) = DrawerLink::pair().unwrap();
        let drawer = DrawerLink::passed(theirs).unwrap();
        let mut out = Outbox::new(&link);
        let left = console("left", 1);
        let start = || Request::StartSessionProcess {
            console: left.clone(),
        };

        // no session open yet
        jobs.serve(start(), &mut out).unwrap();
        let (order, fd) = next(&drawer);
        assert_eq!(
            order,
            Order::SessionProcess {
                console: left.clone(),
                started: Err(errno(libc::ENOENT))
            }
        );
        assert!(fd.is_none());
        let open = Request::OpenSession {
            console: left.clone(),
            grid: GRID,
            display: Display::Kms,
            truecolor: false,
        };
        jobs.serve(open, &mut out).unwrap();
        // the session process holds the master alone
        let (order, fd) = next(&drawer);
        assert_eq!(
            order,
            Order::Pty {
                console: left.clone(),
                opened: Ok(()),
                master: false,
            }
        );
        assert!(fd.is_none(), "the drawing process got the pty's master");

        jobs.serve(start(), &mut out).unwrap();
        let (order, end) = next(&drawer);
        assert_eq!(
            order,
            Order::SessionProcess {
                console: left.clone(),
                started: Ok(())
            }
        );
        let end = Link::passed(end.unwrap()).unwrap();
        assert_eq!(
            sized(&end, SET),
            Layout {
                cols: SET.cols,
                rows: SET.rows
            },
            "the first screen file has the grid the drawing process set"
        );
        pty_takes(jobs.processes.sessions.master(&left).unwrap(), SET);
        // a second one for the same console is refused
        jobs.serve(start(), &mut out).unwrap();
        assert_eq!(
            next(&drawer).0,
            Order::SessionProcess {
                console: left.clone(),
                started: Err(errno(libc::EEXIST))
            }
        );
        let grid = SessionGrid {
            cols: 100,
            rows: 30,
            ..SET
        };
        end.send_to_session(&ToSession::Size(grid), None).unwrap();
        assert_eq!(
            screen(&end),
            Layout {
                cols: 100,
                rows: 30
            }
        );
        pty_takes(jobs.processes.sessions.master(&left).unwrap(), grid);

        // the session closes, and its session process goes with it
        let pidfd = jobs
            .processes
            .session_processes
            .as_ref()
            .unwrap()
            .pidfd(&left)
            .unwrap()
            .try_clone_to_owned()
            .unwrap();
        jobs.serve(Request::CloseSession { console: left }, &mut out)
            .unwrap();
        exited(pidfd.as_fd());
        jobs.tick(&mut out);
        assert!(
            !matches!(
                drawer.next_order().unwrap(),
                Got::Message(Ok((
                    Order::SessionProcess { .. } | Order::SessionProcessEnd { .. },
                    _
                )))
            ),
            "a closed console's session process came back"
        );
    }

    // ADR-1400 D4, "When the drawer dies", and ADR-1401 D1: a session
    // process that dies while its session is open starts again on the
    // same pty, and the drawing process gets the new socket's end, up to
    // the respawn count: the fifth quick death in a row starts it again,
    // and the sixth ends it.
    #[test]
    fn a_dead_session_process_starts_again_within_the_respawn_count() {
        let (_, session_wake) = watching();
        let mut sessions = Sessions::new(
            conf("sleep 1000", "exit 0", WIDE),
            Box::new(Nowhere),
            session_wake,
        );
        let left = console("left", 2);
        let _master = sessions.open(&left, &GRID, Display::Kms, false).unwrap();
        let (_, wake) = watching();
        let mut processes = SessionProcesses::new(me(), stand_in(), false, wake);
        let end = processes
            .start(&left, sessions.master(&left).unwrap(), ms(0))
            .unwrap();
        sized(&Link::passed(end).unwrap(), SET);
        let kill = |processes: &SessionProcesses| {
            let pidfd = processes.pidfd(&left).unwrap();
            rustix::process::pidfd_send_signal(pidfd, Signal::KILL).unwrap();
            exited(pidfd);
        };
        for death in 1..=QUICK_DEATHS {
            kill(&processes);
            processes.reap(ms(death * 10), |c| sessions.master(c));
            let (order, end) = processes.next_order().unwrap();
            assert_eq!(
                order,
                Order::SessionProcess {
                    console: left.clone(),
                    started: Ok(())
                },
                "death {death}"
            );
            let end = Link::passed(end.unwrap()).unwrap();
            let grid = SessionGrid {
                cols: SET.cols + u16::try_from(death).unwrap(),
                ..SET
            };
            assert_eq!(
                sized(&end, grid),
                Layout {
                    cols: grid.cols,
                    rows: grid.rows
                },
                "death {death}"
            );
            pty_takes(sessions.master(&left).unwrap(), grid);
        }
        kill(&processes);
        processes.reap(ms(100), |c| sessions.master(c));
        let (order, fd) = processes.next_order().unwrap();
        assert_eq!(
            order,
            Order::SessionProcessEnd {
                console: left.clone(),
                status: Status::Signal(9)
            }
        );
        assert!(fd.is_none());
        assert!(processes.pidfd(&left).is_none());
        assert!(processes.next_order().is_none());
        sessions.close(&left);
    }

    /// The quick deaths in a row after which a session process still
    /// starts again: the console's respawn count.
    const QUICK_DEATHS: u64 = vtium::respawn::QUICK_RESTARTS as u64;

    // A session process that dies after its console's session closed does
    // not start again.
    #[test]
    fn a_session_process_of_a_closed_session_does_not_start_again() {
        let (_, session_wake) = watching();
        let mut sessions = Sessions::new(
            conf("sleep 1000", "exit 0", WIDE),
            Box::new(Nowhere),
            session_wake,
        );
        let left = console("left", 3);
        let _master = sessions.open(&left, &GRID, Display::Kms, false).unwrap();
        let (_, wake) = watching();
        let mut processes = SessionProcesses::new(me(), stand_in(), false, wake);
        let end = processes
            .start(&left, sessions.master(&left).unwrap(), ms(0))
            .unwrap();
        // the drawing process closes its end, which ends the process
        drop(end);
        let pidfd = processes
            .pidfd(&left)
            .unwrap()
            .try_clone_to_owned()
            .unwrap();
        exited(pidfd.as_fd());
        sessions.close(&left);
        processes.reap(ms(10), |c| sessions.master(c));
        assert!(processes.next_order().is_none());
        assert!(processes.pidfd(&left).is_none());
    }
}
