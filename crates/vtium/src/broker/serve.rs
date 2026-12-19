//! How the broker serves the drawer's requests: the trait each server
//! implements, the devices and the VT beside the other jobs, the refusal
//! of a request that no job serves yet, and the process jobs, which run
//! the sessions, the helpers and the power keys, and send the orders that
//! no request asked for, a reload's among them.
//!
//! References:
//! - ADR-1400 D4, "What the broker does": the requests the broker serves and the orders it sends unasked.

use std::io;
use std::time::Instant;

use vtium_platform::event_loop::Loop;

use super::outbox::Outbox;
use super::protocol::{Errno, Order, Request};
use super::watch::Seen;
use super::{STOP_BOUND, devices, greeter, helpers, now, power, protocol, reload, sessions, words};

/// What the broker does for each of the drawer's requests other than
/// ready, which the broker's loop handles itself. `serve` sends its answer
/// through `out`, which queues the answer while the drawer's socket is
/// full.
pub trait Serve {
    fn serve(&mut self, request: Request, out: &mut Outbox<'_>) -> io::Result<()>;

    /// Runs once a turn of the broker's loop, at `now`: acts on what the
    /// loop saw outside the drawer's requests, such as the VT's switches,
    /// and sends what follows through `out`. Returns whether the drawer
    /// must stop: the VT hung up, or a release ran out its bound. The
    /// broker then stops the drawer and exits with a failure.
    fn turn(&mut self, now: Instant, out: &mut Outbox<'_>) -> bool {
        let _ = (now, out);
        false
    }

    /// When the loop must run [`Serve::turn`] again, at the latest.
    fn due(&self) -> Option<Instant> {
        None
    }

    /// The drawer said that it runs: once at its start, and then at half
    /// the watchdog's interval while its loop turns.
    fn alive(&mut self) {}

    /// Sends the orders that no request asked for, such as a session's
    /// exit, once each turn of the loop while the drawer's socket is open.
    /// It sends nothing while the queue of orders is full, and keeps what
    /// it holds for a later turn.
    fn tick(&mut self, _out: &mut Outbox<'_>) {}

    /// Runs once, after the drawer has ended and the VT is back, however
    /// the drawer ended.
    fn end(&mut self) {}

    /// Whether the broker must leave so that its supervisor starts vtium
    /// again: a trial of a candidate that closed the open policy went
    /// back. The broker then stops the drawer as it does at systemd's
    /// stop and exits with [`super::watch::RESTART`].
    fn restarts(&self) -> bool {
        false
    }
}

/// The broker's requests as the broker serves them: the devices and the VT
/// through [`devices::Devices`], and the rest through [`Jobs`].
pub struct Served {
    pub devices: devices::Devices,
    pub jobs: Jobs,
    /// The unit's notification socket, when systemd's watchdog watches
    /// the broker: each word from the drawer that it runs goes on to the
    /// watchdog as `WATCHDOG=1`.
    pub watchdog: Option<vtium::survive::notify::Notifier>,
    /// The drawer's greeter session in seat mode under logind, through
    /// the worker that leads it. It closes after the drawer's end. Should
    /// it end first, the drawer has lost its seat, and the broker stops
    /// the drawer and exits with a failure.
    pub greeter: Option<greeter::Greeter>,
    /// The greeter session ended while the drawer ran.
    pub greeter_ended: bool,
}

impl Serve for Served {
    fn serve(&mut self, request: Request, out: &mut Outbox<'_>) -> io::Result<()> {
        // The devices and the VT.
        if devices::Devices::serves(&request) {
            return self.devices.serve(request, now(), out);
        }
        self.jobs.serve(request, out)
    }

    fn tick(&mut self, out: &mut Outbox<'_>) {
        self.jobs.tick(out);
    }

    fn turn(&mut self, now: Instant, out: &mut Outbox<'_>) -> bool {
        let hung_up = self.devices.turn(now, out);
        if let Some(greeter) = self.greeter.take_if(|g| g.ended()) {
            log::error!(target: "broker", "{}", words::GREETER_ENDED);
            greeter.close(STOP_BOUND);
            self.greeter_ended = true;
        }
        hung_up || self.greeter_ended
    }

    fn due(&self) -> Option<Instant> {
        self.devices.due()
    }

    fn alive(&mut self) {
        if let Some(notifier) = &self.watchdog
            && let Err(e) = notifier.alive()
        {
            log::debug!(target: "broker", "vtium's root process cannot pass its drawing process's word on to systemd's watchdog: {e}");
        }
    }

    fn end(&mut self) {
        self.jobs.end();
        if let Some(greeter) = self.greeter.take() {
            greeter.close(STOP_BOUND);
        }
    }

    fn restarts(&self) -> bool {
        self.jobs.restarts()
    }
}

/// The broker before it serves any request: each request that waits for
/// an answer gets a refusal, and the others do nothing. The cards that
/// move the devices, the VT, the sessions and the helpers into the broker
/// replace it.
pub struct Unserved;

impl Serve for Unserved {
    fn serve(&mut self, request: Request, out: &mut Outbox<'_>) -> io::Result<()> {
        let refused = Err(Errno(
            u16::try_from(libc::ENOSYS).unwrap_or(protocol::ERRNO_MAX),
        ));
        let answer = match request {
            Request::OpenDevice { device, .. } => Order::Device {
                device,
                opened: refused,
            },
            Request::TakeMaster { device } => Order::Master {
                device,
                taken: false,
            },
            Request::OpenSession { console, .. } => Order::Pty {
                console,
                opened: refused,
                master: false,
            },
            Request::StartHelper { helper, .. } => Order::Helper {
                helper,
                started: refused,
            },
            Request::LookTrial { trial } => Order::LookTrial {
                trial,
                allowed: false,
            },
            Request::StartSessionProcess { console } => Order::SessionProcess {
                console,
                started: refused,
            },
            other => {
                log::debug!(target: "broker", "vtium's root process does not serve {other:?} yet");
                return Ok(());
            }
        };
        out.order(answer, None)
    }
}

/// The broker's jobs: each request goes to the job that serves it.
pub struct Jobs {
    pub processes: Processes,
}

impl Serve for Jobs {
    fn serve(&mut self, request: Request, out: &mut Outbox<'_>) -> io::Result<()> {
        match request {
            // The process jobs: sessions, helpers and the power keys.
            Request::OpenSession { .. }
            | Request::CloseSession { .. }
            | Request::Winch { .. }
            | Request::StartHelper { .. }
            | Request::StopHelper { .. }
            | Request::Power { .. }
            | Request::Reloaded(_)
            | Request::SessionsEnd { .. }
            | Request::LookTrial { .. }
            | Request::LookTrialEnd { .. }
            | Request::TrialAnswer { .. }
            | Request::HeadActive { .. }
            | Request::Identify { .. }
            | Request::StatePart { .. }
            | Request::StateEnd
            | Request::StartSessionProcess { .. } => self.processes.serve(request, out),
            other => Unserved.serve(other, out),
        }
    }

    fn tick(&mut self, out: &mut Outbox<'_>) {
        self.processes.tick(out);
    }

    /// The sessions the keeper holds run on for the next vtium, and the
    /// rest are hung up, as vtium in one process does at its exit.
    fn end(&mut self) {
        self.processes.sessions.end();
        #[cfg(feature = "session-processes")]
        if let Some(processes) = &mut self.processes.session_processes {
            processes.end();
        }
    }

    fn restarts(&self) -> bool {
        self.processes
            .reloads
            .as_ref()
            .is_some_and(reload::Reloads::restarts)
    }
}

/// The broker's process jobs: the sessions, the helpers, the power keys,
/// `vtium blank` and `vtium wake`, which reach the broker as signals
/// because the broker holds the VT open, and the reload, which SIGHUP
/// asks for because systemd signals the unit's main process, and which a
/// request on the control socket asks for because the broker holds the
/// session, as it asks for a trial of a candidate configuration.
///
/// References:
/// - ADR-1400 D4, "What the broker does": the sessions, the helpers, the
///   power keys, reaping, the exits reported, and `vtium blank` and
///   `vtium wake` passed on.
/// - ADR-1406 D8: the root process owns the reload under the split.
pub struct Processes {
    pub sessions: sessions::Sessions,
    pub helpers: helpers::Helpers,
    pub power: power::PowerKeys,
    /// The orders no request asked for, in the order they came: the exits
    /// of sessions and helpers, blank and wake, and the end of a trial.
    /// They are at most as many as the sessions and helpers that can end,
    /// one blank or wake, and the ends of the trials and the `head active`
    /// and `identify` orders of one turn, each of which a request on the
    /// control socket asked for.
    pub(super) unasked: std::collections::VecDeque<Order>,
    /// The blanks and wakes that signals asked for since the last turn.
    pub(super) signalled: std::rc::Rc<std::cell::RefCell<Vec<vtium::blank::Order>>>,
    /// The reloads, where the root process read vtium.conf at its start
    /// and so can read it again.
    pub reloads: Option<reload::Reloads>,
    /// The session processes, where the build starts them and the account
    /// `vtium-session` exists; without them the root process refuses to
    /// start one, with `ENOSYS`.
    #[cfg(feature = "session-processes")]
    pub session_processes: Option<super::session_processes::SessionProcesses>,
    /// When the root process started, from which a session process's
    /// respawn count reads its times.
    #[cfg(feature = "session-processes")]
    pub(super) started: std::time::Instant,
}

impl Processes {
    pub fn new(
        sessions: sessions::Sessions,
        helpers: helpers::Helpers,
        power: power::PowerKeys,
    ) -> Processes {
        Processes {
            sessions,
            helpers,
            power,
            unasked: std::collections::VecDeque::new(),
            signalled: std::rc::Rc::default(),
            reloads: None,
            #[cfg(feature = "session-processes")]
            session_processes: None,
            #[cfg(feature = "session-processes")]
            started: now(),
        }
    }

    /// Names to the drawer each console whose session an earlier vtium
    /// kept, as the first orders no request asks for, and ends the list
    /// with [`Order::KeptEnd`]. The drawer waits for that end at its start,
    /// so it knows every kept console before its heads start. It opens
    /// each of them as its head starts, and closes each one it has no
    /// place for.
    ///
    /// References:
    /// - ADR-1400 D4, "What the broker does": the broker keeps the pty
    ///   masters through a restart.
    /// - ADR-1401 D13: a head that starts opens the consoles whose
    ///   sessions were kept, within the caps.
    pub fn name_kept(&mut self) {
        for console in self.sessions.kept() {
            self.unasked.push_back(Order::Kept { console });
        }
        self.unasked.push_back(Order::KeptEnd);
    }

    /// Takes `SIGRTMIN+1` and `SIGRTMIN+2`, which `vtium blank` and
    /// `vtium wake` send to the process that holds the VT, through `lp`,
    /// and passes each on to the drawer as [`Order::Blank`] or
    /// [`Order::Wake`]. Takes SIGHUP too, which asks for a reload, and
    /// listens on the control socket, where a request asks for one.
    pub fn listen(&mut self, lp: &mut Loop<Seen>) -> io::Result<()> {
        let signalled = std::rc::Rc::clone(&self.signalled);
        vtium::blank::listen_with(&lp.handle(), move |order, _: &mut Seen| {
            signalled.borrow_mut().push(order);
        })?;
        if let Some(reloads) = &mut self.reloads {
            reloads.listen(lp)?;
        }
        Ok(())
    }

    /// Whether the drawing process gets a copy of each session's pty
    /// master: only where the root process runs no session processes. A
    /// build with `session-processes` that splits always runs them, since
    /// it splits only when the account `vtium-session` exists.
    ///
    /// References:
    /// - ADR-1400 D4, "One process for each session": the session process
    ///   holds its console's pty master, and the compositor holds none.
    fn passes_master(&self) -> bool {
        #[cfg(feature = "session-processes")]
        return self.session_processes.is_none();
        #[cfg(not(feature = "session-processes"))]
        true
    }

    fn serve(&mut self, request: Request, out: &mut Outbox<'_>) -> io::Result<()> {
        match request {
            Request::OpenSession {
                console,
                grid,
                display,
                truecolor,
            } => match self.sessions.open(&console, &grid, display, truecolor) {
                Ok(master) => {
                    self.helpers.stop_login_picture(&console.head);
                    // A console's session process holds the master alone
                    // where the root process runs session processes, so
                    // the drawing process reads no session's output.
                    let master = self.passes_master().then_some(master);
                    out.order(
                        Order::Pty {
                            console,
                            opened: Ok(()),
                            master: master.is_some(),
                        },
                        master,
                    )
                }
                Err(errno) => out.order(
                    Order::Pty {
                        console,
                        opened: Err(errno),
                        master: false,
                    },
                    None,
                ),
            },
            Request::CloseSession { console } => {
                self.sessions.close(&console);
                self.helpers.stop_console(&console);
                #[cfg(feature = "session-processes")]
                if let Some(processes) = &mut self.session_processes {
                    processes.stop(&console);
                }
                Ok(())
            }
            #[cfg(feature = "session-processes")]
            Request::StartSessionProcess { console } => {
                let started = match (&mut self.session_processes, self.sessions.master(&console)) {
                    (None, _) => Err(sessions::errno(libc::ENOSYS)),
                    (Some(_), None) => Err(sessions::errno(libc::ENOENT)),
                    (Some(processes), Some(master)) => {
                        let at = now().saturating_duration_since(self.started);
                        processes.start(&console, master, at)
                    }
                };
                match started {
                    Ok(fd) => out.order(
                        Order::SessionProcess {
                            console,
                            started: Ok(()),
                        },
                        Some(fd),
                    ),
                    Err(errno) => out.order(
                        Order::SessionProcess {
                            console,
                            started: Err(errno),
                        },
                        None,
                    ),
                }
            }
            Request::Winch { console } => {
                self.sessions.winch(&console);
                Ok(())
            }
            Request::StartHelper { helper, kind } => {
                match self.helpers.start(helper, &kind, &self.sessions) {
                    Ok(socket) => out.order(
                        Order::Helper {
                            helper,
                            started: Ok(()),
                        },
                        Some(socket),
                    ),
                    Err(errno) => out.order(
                        Order::Helper {
                            helper,
                            started: Err(errno),
                        },
                        None,
                    ),
                }
            }
            Request::StopHelper { helper } => {
                self.helpers.stop(helper);
                Ok(())
            }
            Request::Power { key } => {
                self.power.run(key);
                Ok(())
            }
            Request::Reloaded(reloaded) => {
                match &mut self.reloads {
                    Some(reloads) => reloads.answered(reloaded),
                    None => {
                        log::debug!(target: "broker", "vtium's root process ignores an answer to a reload it did not order")
                    }
                }
                Ok(())
            }
            Request::SessionsEnd { head } => {
                match &mut self.reloads {
                    Some(reloads) => reloads.kept_head(head),
                    None => {
                        log::debug!(target: "broker", "vtium's root process ignores a kept head of a reload it did not order")
                    }
                }
                Ok(())
            }
            Request::LookTrial { trial } => {
                let allowed = self.reloads.as_mut().is_some_and(|r| r.begin_look(trial));
                let sent = out.order(Order::LookTrial { trial, allowed }, None);
                if allowed
                    && sent.is_err()
                    && let Some(reloads) = &mut self.reloads
                {
                    reloads.end_look(trial);
                }
                sent
            }
            Request::LookTrialEnd { trial } => {
                if let Some(reloads) = &mut self.reloads {
                    reloads.end_look(trial);
                }
                Ok(())
            }
            Request::TrialAnswer { trial, answer } => {
                match &mut self.reloads {
                    Some(reloads) => {
                        reloads.trial_answered(trial, answer, &mut self.sessions);
                        self.helpers.set_image_limit(reloads.image_limit());
                    }
                    None => {
                        log::debug!(target: "broker", "vtium's root process ignores an answer about a trial it did not order")
                    }
                }
                Ok(())
            }
            Request::HeadActive { answer } => {
                if let Some(reloads) = &mut self.reloads {
                    reloads.head_answered(answer);
                }
                Ok(())
            }
            Request::Identify { answer } => {
                if let Some(reloads) = &mut self.reloads {
                    reloads.identify_answered(answer);
                }
                Ok(())
            }
            Request::StatePart { bytes } => {
                if let Some(reloads) = &mut self.reloads {
                    reloads.state_part(&bytes);
                }
                Ok(())
            }
            Request::StateEnd => {
                if let Some(reloads) = &mut self.reloads {
                    reloads.state_end();
                }
                Ok(())
            }
            other => Unserved.serve(other, out),
        }
    }

    fn tick(&mut self, out: &mut Outbox<'_>) {
        // The control socket's requests first, so a trial they end goes to
        // the drawer with the other orders no request asked for, ahead of
        // any trial that begins at this turn.
        if let Some(reloads) = &mut self.reloads {
            reloads.take_requests(&mut self.sessions);
            self.unasked.extend(reloads.trial_orders());
            self.unasked.extend(reloads.control_orders());
        }
        for (console, status) in self.sessions.reap() {
            // a vtium.conf that waits for the next session reloads in this
            // turn, before the console's next session opens
            if let Some(reloads) = &mut self.reloads {
                reloads.session_ended();
            }
            self.helpers.stop_console(&console);
            #[cfg(feature = "session-processes")]
            if let Some(processes) = &mut self.session_processes {
                processes.stop(&console);
            }
            self.unasked
                .push_back(Order::SessionExit { console, status });
        }
        // A console's image helper that a session process holds serves
        // one account until it ends, so the root process stops it when
        // the pty changes owner.
        #[cfg(feature = "session-processes")]
        if self.session_processes.is_some() {
            self.helpers.stop_other_owners(&self.sessions);
        }
        for (helper, status) in self.helpers.reap() {
            self.unasked.push_back(Order::HelperExit { helper, status });
        }
        // Of several blanks and wakes still unsent, the last holds, as it
        // does for vtium in one process, so a flood of signals while the
        // drawer reads nothing keeps one order waiting.
        if let Some(order) = self.signalled.borrow_mut().drain(..).next_back() {
            self.unasked
                .retain(|o| !matches!(o, Order::Blank | Order::Wake));
            self.unasked.push_back(match order {
                vtium::blank::Order::Blank => Order::Blank,
                vtium::blank::Order::Wake => Order::Wake,
            });
        }
        while !out.full()
            && let Some(order) = self.unasked.pop_front()
        {
            if let Err(e) = out.order(order, None) {
                words::root_process_cannot_tell_2(&e, vtium::log_to::warn("broker"));
            }
        }
        #[cfg(feature = "session-processes")]
        if let Some(processes) = &mut self.session_processes {
            let at = now().saturating_duration_since(self.started);
            let sessions = &self.sessions;
            processes.reap(at, |console| sessions.master(console));
            while !out.full()
                && let Some((order, fd)) = processes.next_order()
            {
                if let Err(e) = out.order(order, fd) {
                    words::root_process_cannot_tell_2(&e, vtium::log_to::warn("broker"));
                }
            }
        }
        // A reload or a trial begins only once the drawer's socket has room
        // for its order, so the order never waits behind a full queue while
        // the marker and the sessions' keys have changed already.
        if !out.full()
            && let Some(reloads) = &mut self.reloads
            && let Some(reload::Began::Ordered(order, fd)) = reloads.begin(&mut self.sessions)
            && let Err(e) = out.order(order, Some(fd))
        {
            words::root_process_cannot_tell_2(&e, vtium::log_to::warn("broker"));
            reloads.not_sent();
        }
        if !out.full()
            && let Some(reloads) = &mut self.reloads
            && let Some((order, fd)) = reloads.begin_trial(&mut self.sessions)
            && let Err(e) = out.order(order, Some(fd))
        {
            words::root_process_cannot_tell_2(&e, vtium::log_to::warn("broker"));
            reloads.trial_not_sent(&mut self.sessions);
        }
        // The image helpers that start from now on are held to the budget
        // of the configuration that runs now, which this turn's reload or
        // trial may have changed.
        if let Some(reloads) = &self.reloads {
            self.helpers.set_image_limit(reloads.image_limit());
        }
    }
}
