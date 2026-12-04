//! The broker's loop against stand-in drawers. Each stand-in is this
//! test binary, started through the drawer's real start and setup as
//! the user running the tests, which runs only [`fake_drawer`]; the
//! variable `VTIUM_FAKE_DRAWER` says how the stand-in behaves.

use super::outbox::Outbox;
use super::protocol::{Errno, Got, Order, Request};
#[cfg(feature = "libseat")]
use super::split_plan::decide;
use super::start::Started;
use super::watch::FAILURE;
use super::*;
use std::cell::Cell;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use vtium_platform::calloop::ping::{Ping, make_ping};

const MODE: &str = "VTIUM_FAKE_DRAWER";

/// The named pipe through which a test tells the stand-in `backlog`
/// to start reading its orders.
const FIFO: &str = "VTIUM_FAKE_DRAWER_FIFO";

/// How many requests the stand-in `backlog` sends before it reads.
const BACKLOG: u32 = 2_000;

/// A request to open a device, which [`Unserved`] answers.
fn open_device(device: u32) -> Request {
    Request::OpenDevice {
        device,
        path: protocol::DevicePath::new("/dev/dri/card0").unwrap(),
    }
}

/// How long the socket from [`lingering`] waits at its last close for
/// its unsent data to go. The test that passes the socket waits a
/// quarter of this for the broker, so a broker that closes the socket
/// on its loop fails that test instead of passing it late.
const LINGER: Duration = Duration::from_secs(120);

/// A loopback TCP connection whose last close blocks for [`LINGER`]:
/// the socket, with `SO_LINGER` set and its send queue full, and its
/// peer, which reads nothing. The close blocks for as long as the
/// peer stays open.
fn lingering() -> (OwnedFd, std::net::TcpStream) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (peer, _) = listener.accept().unwrap();
    rustix::net::sockopt::set_socket_recv_buffer_size(&peer, 4096).unwrap();
    rustix::net::sockopt::set_socket_linger(&socket, Some(LINGER)).unwrap();
    socket.set_nonblocking(true).unwrap();
    let chunk = [b'x'; 65_536];
    while std::io::Write::write(&mut &socket, &chunk).is_ok() {}
    (OwnedFd::from(socket), peer)
}

/// Sends `request` with the descriptor `fd` on `drawer`, the drawer's
/// end of the socket, as a hostile drawer would.
fn send_with(
    drawer: impl AsFd,
    request: &Request,
    fd: BorrowedFd<'_>,
) -> rustix::io::Result<usize> {
    let mut space = [std::mem::MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = rustix::net::SendAncillaryBuffer::new(&mut space);
    let fds = [fd];
    assert!(control.push(rustix::net::SendAncillaryMessage::ScmRights(&fds)));
    rustix::net::sendmsg(
        drawer,
        &[std::io::IoSlice::new(&request.encode())],
        &mut control,
        rustix::net::SendFlags::empty(),
    )
}

/// A request to switch to VT 0, which the reader refuses.
fn refused_vt() -> [u8; protocol::SIZE] {
    let mut bytes = Request::SwitchVt { vt: 1 }.encode();
    bytes[4] = 0;
    bytes
}

/// Bounds long enough that no test meets them unless it sets out to.
const LONG: Bounds = Bounds {
    start: Duration::from_secs(60),
    stop: Duration::from_secs(60),
};

/// The user running the tests, as the drawer's account, so the real
/// setup runs without root.
fn me() -> Account {
    Account {
        uid: rustix::process::getuid().as_raw(),
        gid: rustix::process::getgid().as_raw(),
        groups: None,
    }
}

/// This test binary as a stand-in drawer that behaves as `mode` says.
fn stand_in(mode: &str) -> Program {
    Program {
        path: std::env::current_exe().unwrap(),
        arg0: "vtium".into(),
        args: [
            "--exact",
            "broker::tests::fake_drawer",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
            "-q",
        ]
        .map(OsString::from)
        .to_vec(),
        clear_env: false,
        env: vec![(MODE.into(), mode.into())],
    }
}

/// Serves the stand-ins' requests: a power key asks the broker to
/// stop, the way systemd's SIGTERM does, so a test stops the broker
/// once its drawer is ready and without a timer. Every other request
/// gets the answer [`Unserved`] gives it.
struct StopOnPower(Ping);

impl Serve for StopOnPower {
    fn serve(&mut self, request: Request, out: &mut Outbox<'_>) -> io::Result<()> {
        if matches!(request, Request::Power { .. }) {
            self.0.ping();
            return Ok(());
        }
        Unserved.serve(request, out)
    }
}

/// Asks the broker to stop once the drawer's orders wait in the
/// broker's queue because the drawer reads none of them, and serves
/// every request as [`StopOnPower`] does until then.
struct StopWhenFull(Ping);

impl Serve for StopWhenFull {
    fn serve(&mut self, request: Request, out: &mut Outbox<'_>) -> io::Result<()> {
        Unserved.serve(request, out)?;
        if out.full() {
            self.0.ping();
        }
        Ok(())
    }
}

/// Tells the stand-in, through the named pipe at `fifo`, to start
/// reading its orders once they wait in the broker's queue, and
/// otherwise serves as [`StopOnPower`] does.
struct ReadAgainWhenFull {
    stop: StopOnPower,
    fifo: std::path::PathBuf,
    told: Rc<Cell<bool>>,
}

impl Serve for ReadAgainWhenFull {
    fn serve(&mut self, request: Request, out: &mut Outbox<'_>) -> io::Result<()> {
        let served = self.stop.serve(request, out);
        if out.full() && !self.told.get() {
            use std::io::Write;
            self.told.set(true);
            let mut fifo = std::fs::OpenOptions::new()
                .write(true)
                .open(&self.fifo)
                .unwrap();
            fifo.write_all(b"r").unwrap();
        }
        served
    }
}

/// What one run of the broker gave.
#[derive(Debug, PartialEq, Eq)]
struct Ran {
    /// The broker's exit status.
    status: u8,
    /// How often the broker put the VT back.
    restored: u32,
    /// Whether the drawer was still running when the broker first put
    /// the VT back.
    running: Option<bool>,
    /// Whether the broker's loop had seen a request to stop when it
    /// first put the VT back.
    asked_to_stop: Option<bool>,
}

/// A run of the broker against the stand-in `mode`: its exit status,
/// and how often it put the VT back.
fn broker(mode: &str, bounds: Bounds) -> (u8, u32) {
    let (status, restored, _) = broker_watching(mode, bounds);
    (status, restored)
}

/// As [`broker`], and also whether the drawer was still running when
/// the broker first put the VT back.
fn broker_watching(mode: &str, bounds: Bounds) -> (u8, u32, Option<bool>) {
    let ran = broker_serving(mode, &[], bounds, |ping, _| Box::new(StopOnPower(ping)));
    (ran.status, ran.restored, ran.running)
}

/// A run of the broker against the stand-in `mode`, with `env` added
/// to the stand-in's environment, serving through what `serve` makes
/// from the ping that asks the broker to stop. The broker's end of the
/// socket refuses descriptors where the kernel can, as in [`broker`].
fn broker_serving(
    mode: &str,
    env: &[(&str, &std::path::Path)],
    bounds: Bounds,
    serve: impl FnOnce(Ping, &Started) -> Box<dyn Serve>,
) -> Ran {
    broker_on(descriptors::link().unwrap(), mode, env, bounds, serve)
}

/// As [`broker_serving`], over the socket `(link, theirs)`.
fn broker_on(
    (link, theirs): (Link, OwnedFd),
    mode: &str,
    env: &[(&str, &std::path::Path)],
    bounds: Bounds,
    serve: impl FnOnce(Ping, &Started) -> Box<dyn Serve>,
) -> Ran {
    let mut lp: Loop<Seen> = Loop::new().unwrap();
    let (ping, source) = make_ping().unwrap();
    let asked = Rc::new(Cell::new(false));
    let asking = Rc::clone(&asked);
    lp.handle()
        .insert_source(source, move |_, _, seen: &mut Seen| {
            asking.set(true);
            seen.stop = true;
        })
        .unwrap();
    let mut program = stand_in(mode);
    program.env.extend(
        env.iter()
            .map(|(k, v)| (OsString::from(k), v.as_os_str().to_owned())),
    );
    let drawer = start::spawn(&program, &me(), theirs, false).unwrap();
    let mut serve = serve(ping, &drawer);
    let pidfd = drawer.pidfd.try_clone().unwrap();
    let restored = Rc::new(Cell::new(0));
    let running = Rc::new(Cell::new(None));
    let asked_first = Rc::new(Cell::new(None));
    let (count, first, stop_first) = (
        Rc::clone(&restored),
        Rc::clone(&running),
        Rc::clone(&asked_first),
    );
    let mut restore = move || {
        count.set(count.get() + 1);
        if first.get().is_none() {
            // waits for nothing and reaps nothing
            let options = rustix::process::WaitIdOptions::EXITED
                | rustix::process::WaitIdOptions::NOHANG
                | rustix::process::WaitIdOptions::NOWAIT;
            let exited =
                rustix::process::waitid(rustix::process::WaitId::PidFd(pidfd.as_fd()), options);
            first.set(Some(matches!(exited, Ok(None))));
            stop_first.set(Some(asked.get()));
        }
    };
    let status = run(
        &mut lp,
        &link,
        &drawer,
        serve.as_mut(),
        &mut restore,
        bounds,
        &now,
    );
    Ran {
        status,
        restored: restored.get(),
        running: running.get(),
        asked_to_stop: asked_first.get(),
    }
}

/// The log lines this thread wrote since the last call. The tests of
/// the binary that read the log share this one logger, since a process
/// sets its logger once.
fn logged() -> Vec<String> {
    use std::cell::RefCell;
    use std::sync::Once;
    thread_local! {
        static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }
    struct Capture;
    impl log::Log for Capture {
        fn enabled(&self, _: &log::Metadata<'_>) -> bool {
            true
        }
        fn log(&self, record: &log::Record<'_>) {
            LINES.with(|l| l.borrow_mut().push(record.args().to_string()));
        }
        fn flush(&self) {}
    }
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        log::set_logger(&Capture).unwrap();
        log::set_max_level(log::LevelFilter::Info);
    });
    LINES.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// Runs `broker` on a thread of its own and waits at most 30 s for it,
/// so that a broker stuck in a send fails the test instead of hanging
/// it.
fn bounded<T: Send + 'static>(broker: impl FnOnce() -> T + Send + 'static) -> T {
    let (done, ran) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(broker());
    });
    ran.recv_timeout(Duration::from_secs(30))
        .expect("the broker is stuck")
}

/// A drawer that has said it runs and exits with status N makes the
/// broker exit with N, and the VT is put back once.
#[test]
fn a_drawers_status_is_the_brokers() {
    assert_eq!(broker("exit:0", LONG), (0, 1));
    assert_eq!(broker("exit:3", LONG), (3, 1));
    assert_eq!(broker("exit:255", LONG), (255, 1));
}

/// A drawer that exits leaves the broker's loop with no warning from the
/// loop. The broker stops watching the socket once the drawer closes it,
/// and the socket's room is watched only while orders wait, so its source
/// is disabled then; taking a disabled source out of the loop must not ask
/// the poller to forget a descriptor it no longer watches, which logged
/// "Failed to unregister source from the polling system" with `ENOENT` at
/// every stop of the console.
#[test]
fn a_drawer_that_exits_leaves_no_warning_from_the_loop() {
    logged();
    assert_eq!(broker("exit:0", LONG), (0, 1));
    let lines = logged();
    assert!(
        !lines.iter().any(|l| l.contains("unregister")),
        "{lines:#?}"
    );
}

/// A drawer that a signal kills makes the broker exit with a failure.
#[test]
fn a_drawer_killed_by_a_signal_is_a_failure() {
    assert_eq!(broker("signal", LONG), (FAILURE, 1));
}

/// A drawer that is not ready within the start bound is stopped, and
/// killed when it does not stop, and the broker fails. A drawer that
/// exits before it is ready fails the start too, even with status 0.
#[test]
fn no_ready_within_the_bound_stops_the_drawer_and_fails() {
    let now = Bounds {
        start: Duration::ZERO,
        stop: Duration::ZERO,
    };
    assert_eq!(broker("silent", now), (FAILURE, 1));
    assert_eq!(broker("early:0", LONG), (FAILURE, 1));
}

/// A stop sends the drawer stop, and the drawer's own status is the
/// broker's. A drawer that does not stop within the stop bound is
/// killed, which is a failure.
#[test]
fn a_stop_ends_the_drawer_within_its_bound() {
    assert_eq!(broker("stop:7", LONG), (7, 1));
    let short = Bounds {
        start: LONG.start,
        stop: Duration::ZERO,
    };
    assert_eq!(broker("stubborn", short), (FAILURE, 1));
}

/// Serves as [`Unserved`] does, and stands in for the VT's holder: a
/// power key sets a time 20 ms on, and the first turn at or after that
/// time reports a hung-up VT. Nothing else wakes the loop then, so only
/// a loop that waits for [`Serve::due`] and runs [`Serve::turn`] stops
/// the drawer.
struct HangUpWhenDue(Option<Instant>);

impl Serve for HangUpWhenDue {
    fn serve(&mut self, request: Request, out: &mut Outbox<'_>) -> io::Result<()> {
        if matches!(request, Request::Power { .. }) {
            self.0 = Some(now() + Duration::from_millis(20));
            return Ok(());
        }
        Unserved.serve(request, out)
    }

    fn turn(&mut self, now: Instant, _: &mut Outbox<'_>) -> bool {
        self.0.is_some_and(|due| now >= due)
    }

    fn due(&self) -> Option<Instant> {
        self.0
    }
}

/// The loop runs the devices' turn when it is due, with no event from
/// the drawer or the kernel, and a VT that hung up stops the drawer.
/// The broker then exits with a failure although the drawer stops with
/// status 0, as vtium in one process exits at a hangup, so systemd
/// restarts vtium under the closed policy.
#[test]
fn the_loop_runs_the_devices_turn_when_due_and_a_hangup_stops_the_drawer() {
    let ran =
        bounded(move || broker_serving("stop:0", &[], LONG, |_, _| Box::new(HangUpWhenDue(None))));
    assert_eq!((ran.status, ran.restored), (FAILURE, 1));
}

/// A drawer whose release runs out its bound, as the VT's holder
/// reports through [`Serve::turn`], is stopped, and one that then
/// reads no stop, as a hung drawer reads none, is killed at the stop
/// bound. The broker puts the VT back once and exits with a failure,
/// which the unit's `Restart=` and `OnFailure=` act on (ADR-1500 D7,
/// the note of 2026-11-29).
#[test]
fn a_hung_drawer_that_misses_the_release_bound_is_ended_and_the_broker_fails() {
    let short = Bounds {
        start: LONG.start,
        stop: Duration::from_millis(50),
    };
    let ran = bounded(move || {
        broker_serving("stubborn", &[], short, |_, _| Box::new(HangUpWhenDue(None)))
    });
    assert_eq!((ran.status, ran.restored), (FAILURE, 1));
    assert_eq!(ran.running, Some(false), "the drawer was ended first");
}

/// Serves as [`StopOnPower`] does, and counts the drawer's words that
/// it runs, which [`Served`] passes on to systemd's watchdog.
struct CountsAlive(StopOnPower, Arc<std::sync::atomic::AtomicU32>);

impl Serve for CountsAlive {
    fn serve(&mut self, request: Request, out: &mut Outbox<'_>) -> io::Result<()> {
        self.0.serve(request, out)
    }

    fn alive(&mut self) {
        self.1.fetch_add(1, Ordering::SeqCst);
    }
}

/// Each `Ready` the drawer sends, the one at its start and each one
/// its loop sends at half the watchdog's interval, reaches
/// [`Serve::alive`], which passes it on to systemd's watchdog.
#[test]
fn each_word_from_the_drawer_that_it_runs_reaches_the_watchdog() {
    let words = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let counted = Arc::clone(&words);
    let ran = bounded(move || {
        broker_serving("alive:3", &[], LONG, move |ping, _| {
            Box::new(CountsAlive(StopOnPower(ping), counted))
        })
    });
    assert_eq!((ran.status, ran.restored), (0, 1));
    assert_eq!(
        words.load(Ordering::SeqCst),
        4,
        "the start's and three more"
    );
}

/// Serves as [`StopOnPower`] does, and counts the calls of
/// [`Serve::end`].
struct CountsEnd(StopOnPower, Arc<std::sync::atomic::AtomicU32>);

impl Serve for CountsEnd {
    fn serve(&mut self, request: Request, out: &mut Outbox<'_>) -> io::Result<()> {
        self.0.serve(request, out)
    }

    fn end(&mut self) {
        self.1.fetch_add(1, Ordering::SeqCst);
    }
}

/// However the drawer ends, the broker ends what it runs for the drawer
/// once, after the drawer: the sessions the keeper holds run on, and
/// the broker hangs up the rest. A drawer that stops when told, one
/// that a signal kills, and one that exits before it says it runs all
/// count.
#[test]
fn the_broker_ends_the_sessions_once_after_any_end_of_the_drawer() {
    for (mode, status) in [("stop:7", 7), ("signal", FAILURE), ("early:3", FAILURE)] {
        let ended = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let counts = Arc::clone(&ended);
        let ran = bounded(move || {
            broker_serving(mode, &[], LONG, |ping, _| {
                Box::new(CountsEnd(StopOnPower(ping), counts))
            })
        });
        assert_eq!((ran.status, ran.restored), (status, 1), "{mode}");
        assert_eq!(
            ended.load(Ordering::SeqCst),
            1,
            "{mode}: the sessions were not ended once"
        );
    }
}

/// Asks the broker to leave by a restart once the drawer sends a power
/// key, as a trial that went back from a candidate that closed the open
/// policy asks it, and counts the calls of [`Serve::end`].
struct RestartOnPower {
    restart: bool,
    ended: Arc<std::sync::atomic::AtomicU32>,
}

impl Serve for RestartOnPower {
    fn serve(&mut self, request: Request, out: &mut Outbox<'_>) -> io::Result<()> {
        if matches!(request, Request::Power { .. }) {
            self.restart = true;
            return Ok(());
        }
        Unserved.serve(request, out)
    }

    fn end(&mut self) {
        self.ended.fetch_add(1, Ordering::SeqCst);
    }

    fn restarts(&self) -> bool {
        self.restart
    }
}

/// A trial that went back by a restart makes the broker stop the drawer
/// by itself, as systemd's stop does, so the sessions the keeper holds
/// run on, and exit with the status 100, whatever the drawer's own
/// status, so the supervisor starts vtium again. The stand-in exits only
/// at the stop, with status 7. A drawer that the stop bound has to kill
/// still leaves the broker with 100.
#[test]
fn a_restart_stops_the_drawer_and_the_broker_exits_with_100() {
    let short = Bounds {
        start: LONG.start,
        stop: Duration::from_millis(50),
    };
    for (mode, bounds) in [("stop:7", LONG), ("stubborn", short)] {
        let ended = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let counts = Arc::clone(&ended);
        let ran = bounded(move || {
            broker_serving(mode, &[], bounds, |_, _| {
                Box::new(RestartOnPower {
                    restart: false,
                    ended: counts,
                })
            })
        });
        assert_eq!((ran.status, ran.restored), (watch::RESTART, 1), "{mode}");
        assert_eq!(watch::RESTART, 100);
        assert_eq!(
            ended.load(Ordering::SeqCst),
            1,
            "{mode}: the sessions ended once"
        );
    }
}

/// A message that the protocol refuses is dropped, and the broker
/// goes on serving the drawer. The stand-in follows the refused message
/// with a request that waits for an answer, checks the answer, and
/// then sends a power key and stops with status 7 when told. A broker
/// that ended the drawer at the refused message would exit with a
/// failure, and a wrong answer makes the stand-in exit with 20.
#[test]
fn a_refused_message_leaves_the_drawer_served() {
    assert_eq!(broker("refused:7", LONG), (7, 1));
}

/// A refused request whose kind waits for an answer gets an answer
/// with an error, under the request's own id, so the drawer never
/// waits for it. The stand-in exits with 21 when the answer is not
/// the device's refusal with `EINVAL`.
#[test]
fn a_refused_request_gets_an_error_answer() {
    assert_eq!(broker("answer:7", LONG), (7, 1));
}

/// An empty message from a drawer that keeps its socket open is a
/// message of the wrong size, not a closed socket: the broker refuses
/// it and goes on serving, so the power key that follows stops the
/// drawer with its own 7. A broker that took the empty message for a
/// close would put the VT back before it read the power key, so before
/// anything asked it to stop.
///
/// The test does not check whether the drawer still ran at the
/// restore. The stand-in's exit closes its socket before the kernel
/// reports the exit, and the broker puts the VT back at the close, so
/// the drawer can still be running then.
#[test]
fn an_empty_message_is_refused_and_not_a_close() {
    let bounds = Bounds {
        start: LONG.start,
        stop: Duration::from_secs(2),
    };
    let ran = broker_serving("empty:7", &[], bounds, |ping, _| {
        Box::new(StopOnPower(ping))
    });
    assert_eq!(
        (ran.status, ran.restored, ran.asked_to_stop),
        (7, 1, Some(true))
    );
}

/// A drawer that sends refused messages in a loop writes only a few
/// lines to the log: the first refusal in full, and then at most one
/// line a second that counts the rest. The stand-in sends 10,000
/// refused messages and then a power key, so the broker also serves
/// it to the end.
#[test]
fn a_flood_of_refused_messages_writes_few_log_lines() {
    logged();
    let started = now();
    assert_eq!(broker("refusals:7", LONG), (7, 1));
    let seconds = u32::try_from(started.elapsed().as_secs()).unwrap();
    let lines = logged();
    let refusals = lines.iter().filter(|l| l.contains("refuse")).count();
    let bound = 2 + usize::try_from(seconds).unwrap();
    assert!(
        (1..=bound).contains(&refusals),
        "{refusals} lines about refused messages in {seconds} s: {lines:#?}"
    );
}

/// A descriptor that comes with a request never holds up the broker's
/// loop, even when its last close blocks. Before the stand-in starts,
/// the test puts a request on the drawer's end of the socket with a
/// TCP socket whose last close waits out a linger time of 120 s, and
/// closes its own copy. Until the broker reads the message, the kernel
/// holds the socket in it, so the broker's copy is the only one. The
/// broker's close of that copy blocks until the test closes the peer,
/// after the run. The broker's own end here takes descriptors, as on a
/// kernel older than Linux 6.16, so the descriptor reaches the broker,
/// which refuses the request. The stand-in checks the error answer and
/// sends a power key. A broker that closed the socket on its loop
/// would not serve the power key for 120 s, and the test waits 30 s.
///
/// The test sends the socket itself because a stand-in that sent it
/// would race the broker. When the broker closed its copy first, the
/// stand-in's own close would be the last one, and the stand-in would
/// wait in that close instead of sending the power key.
#[test]
fn a_descriptor_whose_close_blocks_leaves_the_broker_serving() {
    let ran = bounded(|| {
        let (link, theirs) = Link::pair().unwrap();
        let (socket, peer) = lingering();
        send_with(&theirs, &open_device(3), socket.as_fd()).unwrap();
        drop(socket);
        let ran = broker_on((link, theirs), "linger:7", &[], LONG, |ping, _| {
            Box::new(StopOnPower(ping))
        });
        // The peer resets the connection as it closes, which ends the
        // close that blocks on the broker's closing thread.
        drop(peer);
        ran
    });
    assert_eq!((ran.status, ran.restored), (7, 1));
}

/// On a kernel that supports `SO_PASSRIGHTS`, the broker's own socket
/// refuses the same descriptor: the stand-in's send fails with
/// `EPERM`, and the stand-in exits with 25 when it does not. The
/// broker then serves the power key that follows. A kernel older than
/// Linux 6.16 skips the test.
#[test]
fn the_brokers_socket_refuses_a_descriptor_whose_close_blocks() {
    let (link, theirs) = Link::pair().unwrap();
    if descriptors::refuse(&link).is_err() {
        eprintln!("skipped: this kernel has no SO_PASSRIGHTS");
        return;
    }
    let ran = bounded(|| {
        broker_on((link, theirs), "linger-refused:7", &[], LONG, |ping, _| {
            Box::new(StopOnPower(ping))
        })
    });
    assert_eq!((ran.status, ran.restored), (7, 1));
}

/// A drawer that sends requests and never reads the answers fills its
/// socket. The broker never waits on the full socket: it keeps the
/// answers in its queue, stops reading the drawer's requests while the
/// queue is full, and stays free to stop the drawer. The broker is
/// asked to stop once its queue is full; the stop cannot reach this
/// drawer, so the stop bound ends it.
#[test]
fn a_drawer_that_reads_no_answers_is_stopped_within_its_bound() {
    let bounds = Bounds {
        start: LONG.start,
        stop: Duration::from_millis(500),
    };
    let ran = bounded(move || {
        broker_serving("flood", &[], bounds, |ping, _| Box::new(StopWhenFull(ping)))
    });
    assert_eq!(
        ran,
        Ran {
            status: FAILURE,
            restored: 1,
            running: Some(false),
            asked_to_stop: Some(true),
        }
    );
}

/// A drawer that stops reading its answers and later reads again is
/// served again. The stand-in sends 2,000 requests without reading,
/// far more than the socket and the broker's queue hold together. Once
/// the queue is full, the test tells the stand-in through a named pipe
/// to read. The stand-in then reads every answer, sends a power key,
/// and stops with status 7 when told, or exits with 22 when an answer
/// is missing.
#[test]
fn a_drawer_that_reads_again_is_served_again() {
    /// The named pipe, removed when the test ends, whether it passes
    /// or fails.
    struct Fifo(std::path::PathBuf);
    impl Drop for Fifo {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let fifo =
        Fifo(std::env::temp_dir().join(format!("vtium-broker-backlog-{}", std::process::id())));
    let _ = std::fs::remove_file(&fifo.0);
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &fifo.0,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
        0,
    )
    .unwrap();
    let told = Arc::new(AtomicBool::new(false));
    let (path, seen) = (fifo.0.clone(), Arc::clone(&told));
    let ran = bounded(move || {
        let full = Rc::new(Cell::new(false));
        let ran = broker_serving("backlog:7", &[(FIFO, &path)], LONG, |ping, _| {
            Box::new(ReadAgainWhenFull {
                stop: StopOnPower(ping),
                fifo: path.clone(),
                told: Rc::clone(&full),
            })
        });
        seen.store(full.get(), Ordering::Relaxed);
        (ran.status, ran.restored)
    });
    assert!(
        told.load(Ordering::Relaxed),
        "the broker's queue never filled"
    );
    assert_eq!(ran, (7, 1));
}

/// A drawer that closes its socket and hangs has the VT put back at
/// the close, while it still runs, and is killed at the stop bound.
/// A drawer that never says it runs is killed first, and the VT comes
/// back after it.
#[test]
fn a_closed_socket_puts_the_vt_back_and_ends_the_drawer() {
    let short = Bounds {
        start: LONG.start,
        stop: Duration::ZERO,
    };
    assert_eq!(broker_watching("close", short), (FAILURE, 1, Some(true)));
    let now = Bounds {
        start: Duration::ZERO,
        stop: Duration::ZERO,
    };
    assert_eq!(broker_watching("silent", now), (FAILURE, 1, Some(false)));
}

/// The drawer's real setup, checked from inside the drawer after the
/// exec: it is not dumpable, it has no-new-privileges, it holds no
/// capability, it leads a session of its own, so it has no controlling
/// terminal, and its standard input is `/dev/null`. The stand-in exits
/// 0 only when each holds.
#[test]
fn the_drawer_runs_set_up() {
    assert_eq!(broker("check", LONG), (0, 1));
}

/// The kernel kills the drawer when the broker's thread that started
/// it ends. The stand-in never ends by itself, so only that signal
/// ends it; the wait is bounded only so that the test fails instead of
/// hanging.
#[test]
fn the_drawer_dies_with_its_broker() {
    let (_link, theirs) = Link::pair().unwrap();
    let drawer = std::thread::spawn(move || {
        start::spawn(&stand_in("silent"), &me(), theirs, false).unwrap()
    })
    .join()
    .unwrap();
    let mut fds = [rustix::event::PollFd::new(
        &drawer.pidfd,
        rustix::event::PollFlags::IN,
    )];
    let bound = rustix::time::Timespec {
        tv_sec: 30,
        tv_nsec: 0,
    };
    rustix::event::poll(&mut fds, Some(&bound)).unwrap();
    let ended = watch::ended(drawer.pidfd.as_fd()).unwrap();
    if ended.is_none() {
        // a stand-in still running would hold the test's output open
        watch::kill(drawer.pidfd.as_fd());
    }
    assert_eq!(ended, Some(watch::Ended::Signal(9)));
}

/// A stand-in drawer, run only by the tests above in a process of its
/// own, as `VTIUM_FAKE_DRAWER` says.
#[test]
#[ignore = "a stand-in drawer that the broker's tests start"]
fn fake_drawer() {
    let Ok(mode) = std::env::var(MODE) else {
        return;
    };
    let (mode, code) = mode.split_once(':').unwrap_or((&mode, "0"));
    let code: i32 = code.parse().unwrap();
    let hang = || -> ! {
        loop {
            std::thread::park();
        }
    };
    if mode == "silent" {
        hang();
    }
    if mode == "early" {
        std::process::exit(code);
    }
    let link = start::begin().unwrap();
    match mode {
        "exit" => std::process::exit(code),
        "signal" => {
            let _ = rustix::process::kill_process(
                rustix::process::getpid(),
                rustix::process::Signal::KILL,
            );
            hang();
        }
        "stop" | "stubborn" | "refused" | "answer" | "empty" | "refusals" | "linger"
        | "linger-refused" | "alive" => {
            let send = |bytes: &[u8]| {
                rustix::net::send(&link, bytes, rustix::net::SendFlags::empty()).unwrap();
            };
            // the next order, waiting for it
            let next = || loop {
                let mut fds = [rustix::event::PollFd::new(
                    &link,
                    rustix::event::PollFlags::IN,
                )];
                rustix::event::poll(&mut fds, None).unwrap();
                match link.next_order().unwrap() {
                    Got::Message(Ok((order, _))) => return order,
                    Got::Nothing => {}
                    other => panic!("the stand-in read {other:?}"),
                }
            };
            let power = || {
                link.request(&Request::Power {
                    key: protocol::PowerKey::Reboot,
                })
                .unwrap();
            };
            // The power key goes before the answer is read, so a
            // broker that sends no answer sends the stop first, and
            // the stand-in fails at once instead of waiting.
            let answered = |device: u32, errno: i32, fail: i32| {
                power();
                let wanted = Order::Device {
                    device,
                    opened: Err(Errno(u16::try_from(errno).unwrap())),
                };
                if next() != wanted {
                    std::process::exit(fail);
                }
            };
            match mode {
                "refused" => {
                    send(&refused_vt());
                    link.request(&open_device(1)).unwrap();
                    answered(1, libc::ENOSYS, 20);
                }
                "answer" => {
                    // a device path that does not start with /dev/
                    let mut bytes = open_device(5).encode();
                    bytes[9] = b'e';
                    send(&bytes);
                    answered(5, libc::EINVAL, 21);
                }
                "empty" => {
                    send(&[]);
                    power();
                }
                // N more words that the drawer runs, as its loop sends
                // them, then the stop, which it exits 0 at.
                "alive" => {
                    for _ in 0..code {
                        link.request(&Request::Ready).unwrap();
                    }
                    power();
                }
                "refusals" => {
                    for _ in 0..10_000 {
                        send(&refused_vt());
                    }
                    power();
                }
                // The test sent the request and its socket before the
                // stand-in started, so the first order the stand-in
                // reads is the broker's error answer to that request.
                "linger" => answered(3, libc::EINVAL, 24),
                "linger-refused" => {
                    let (socket, _peer) = lingering();
                    match send_with(&link, &open_device(3), socket.as_fd()) {
                        Err(rustix::io::Errno::PERM) => {
                            // The stand-in's copy is the only one, and
                            // without its linger time it closes at once.
                            rustix::net::sockopt::set_socket_linger(&socket, None).unwrap();
                            drop(socket);
                            power();
                        }
                        _ => std::process::exit(25),
                    }
                }
                _ => power(),
            }
            if mode == "stubborn" {
                hang();
            }
            let code = if mode == "alive" { 0 } else { code };
            loop {
                if next() == Order::Stop {
                    std::process::exit(code);
                }
            }
        }
        "close" => {
            drop(link);
            hang();
        }
        "flood" => {
            for device in 1.. {
                if link.request(&open_device(device)).is_err() {
                    break;
                }
            }
            hang();
        }
        "backlog" => {
            std::thread::scope(|s| {
                s.spawn(|| {
                    // waits until the test says the broker's queue is full
                    let fifo = std::env::var_os(FIFO).unwrap();
                    let mut word = [0u8; 1];
                    std::io::Read::read_exact(&mut std::fs::File::open(fifo).unwrap(), &mut word)
                        .unwrap();
                    let mut answers = 0u32;
                    loop {
                        let mut fds = [rustix::event::PollFd::new(
                            &link,
                            rustix::event::PollFlags::IN,
                        )];
                        rustix::event::poll(&mut fds, None).unwrap();
                        match link.next_order().unwrap() {
                            Got::Message(Ok((Order::Device { .. }, _))) => answers += 1,
                            Got::Message(Ok((Order::Stop, _))) => {
                                std::process::exit(if answers == BACKLOG { code } else { 22 })
                            }
                            Got::Nothing => {}
                            _ => std::process::exit(23),
                        }
                    }
                });
                for device in 1..=BACKLOG {
                    link.request(&open_device(device)).unwrap();
                }
                link.request(&Request::Power {
                    key: protocol::PowerKey::Reboot,
                })
                .unwrap();
            });
            hang();
        }
        "check" => {
            use rustix::process::DumpableBehavior;
            let status = std::fs::read_to_string("/proc/self/status").unwrap();
            let field = |name: &str| {
                status
                    .lines()
                    .find_map(|l| l.strip_prefix(name))
                    .map(str::trim)
                    .unwrap_or("missing")
                    .to_owned()
            };
            let checks = [
                rustix::process::dumpable_behavior().unwrap() == DumpableBehavior::NotDumpable,
                field("NoNewPrivs:") == "1",
                field("CapEff:") == "0000000000000000",
                field("CapPrm:") == "0000000000000000",
                field("CapInh:") == "0000000000000000",
                field("CapAmb:") == "0000000000000000",
                rustix::process::getsid(None).ok() == Some(rustix::process::getpid()),
                std::fs::read_link("/proc/self/fd/0").ok()
                    == Some(std::path::PathBuf::from("/dev/null")),
            ];
            let failed = checks.iter().position(|ok| !ok);
            std::process::exit(failed.map_or(0, |i| 10 + i32::try_from(i).unwrap()));
        }
        other => panic!("no stand-in drawer is called {other}"),
    }
}

struct Stand {
    root: bool,
    account: Option<Account>,
    /// A seat manager serves the seat: logind, or seatd with `seatd`.
    seat_manager: bool,
    seatd: bool,
    seatd_only: bool,
    /// The split's seat unit, which names logind outside any session.
    logind: bool,
    /// The drawer's account may connect to seatd's socket.
    reaches_seatd: bool,
    /// The account the session processes run as.
    session: Option<Account>,
    /// The landlock ABI the kernel reports, or its error number.
    abi: Result<u32, i32>,
}

impl Stand {
    /// Root, with the account, on a machine without a seat manager.
    fn root(account: Option<Account>) -> Stand {
        Stand {
            root: true,
            account,
            seat_manager: false,
            seatd: false,
            seatd_only: false,
            logind: false,
            reaches_seatd: false,
            session: Some(session_account()),
            abi: Ok(6),
        }
    }
}

impl Facts for Stand {
    fn root(&self) -> bool {
        self.root
    }
    fn account(&self, name: &str) -> Option<Account> {
        match name {
            "vtium" => self.account.clone(),
            "vtium-session" => self.session.clone(),
            other => panic!("no account {other} is asked for"),
        }
    }
    fn seat(&self) -> Seat {
        Seat {
            served: self.seat_manager,
            seatd: self.seatd,
            seatd_only: self.seatd_only,
            logind: self.logind,
        }
    }
    fn reaches_seatd(&self, account: &Account) -> bool {
        assert_eq!(Some(account), self.account.as_ref());
        self.reaches_seatd
    }
    fn landlock_abi(&self) -> std::io::Result<u32> {
        self.abi.map_err(std::io::Error::from_raw_os_error)
    }
}

fn session_account() -> Account {
    Account {
        uid: 968,
        gid: 968,
        groups: Some(vec![968]),
    }
}

fn account() -> Account {
    Account {
        uid: 970,
        gid: 970,
        groups: Some(vec![970, 952]),
    }
}

/// vtium logs that it looked for seatd alone once, and only when it
/// splits. A vtium that runs as one process logs the same line itself
/// as it pins libseat to seatd, so the broker's plan logs none then.
#[cfg(feature = "libseat")]
#[test]
fn seatd_only_is_logged_once_and_only_when_vtium_splits() {
    let seatd_lines = |lines: &[String]| {
        lines
            .iter()
            .filter(|l| *l == vtium_platform::seat::SEATD_ONLY)
            .count()
    };
    logged();
    let splits = Stand {
        seatd_only: true,
        ..Stand::root(Some(account()))
    };
    assert!(decide(&splits).is_some());
    assert_eq!(seatd_lines(&logged()), 1, "the split logs the line once");
    let alone = Stand {
        account: None,
        ..splits
    };
    assert!(decide(&alone).is_none());
    let lines = logged();
    assert_eq!(
        seatd_lines(&lines),
        0,
        "one process logs it itself: {lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("account vtium does not exist")),
        "{lines:?}"
    );
}

/// In a logind session of its own, as on `vtium-seat@.service`, vtium
/// runs as one process, as root, with the account or without it, and
/// logs one line that names the split's seat unit. Without root it logs
/// nothing, as always.
#[test]
fn in_a_logind_session_of_its_own_vtium_runs_as_one_process() {
    for account in [Some(account()), None] {
        let seated = Stand {
            seat_manager: true,
            ..Stand::root(account)
        };
        let Plan::Seat(line) = plan_at(&seated, false) else {
            panic!("one process under logind: {:?}", plan_at(&seated, false));
        };
        assert!(line.contains("logind session"), "{line}");
        assert!(line.contains("vtium-seat-split@.service"), "{line}");
        assert!(!line.contains('\n'), "{line}");
    }
    let user = Stand {
        root: false,
        seat_manager: true,
        ..Stand::root(None)
    };
    assert_eq!(plan_at(&user, false), Plan::OneProcess(None));
}

/// On the split's seat unit, which names logind and opens no session,
/// vtium splits in seat mode, and the drawer takes its devices from
/// logind. Without the account it runs as one process with the account's
/// line; without root it runs as one process and says nothing.
#[test]
fn on_the_split_seat_unit_vtium_splits_under_logind() {
    let unit = Stand {
        logind: true,
        ..Stand::root(Some(account()))
    };
    assert_eq!(
        plan_at(&unit, false),
        Plan::Split {
            account: account(),
            mode: Mode::Logind,
            seatd_only: false,
            session: None,
        }
    );
    let missing = Stand {
        account: None,
        ..unit
    };
    let Plan::OneProcess(Some(line)) = plan_at(&missing, false) else {
        panic!("one process with a line: {:?}", plan_at(&missing, false));
    };
    assert!(line.contains("account vtium does not exist"), "{line}");
    let user = Stand {
        root: false,
        logind: true,
        ..Stand::root(Some(account()))
    };
    assert_eq!(plan_at(&user, false), Plan::OneProcess(None));
}

/// Where seatd serves the seat, vtium splits in seat mode, and the
/// drawer takes its devices from seatd, when the drawer's account may
/// connect to seatd's socket. When it may not, vtium runs as one
/// process, as root, and logs one line that names the account and what
/// to do. Without the account it runs as one process as always.
#[test]
fn under_seatd_vtium_splits_in_seat_mode() {
    let seatd = Stand {
        seat_manager: true,
        seatd: true,
        reaches_seatd: true,
        ..Stand::root(Some(account()))
    };
    assert_eq!(
        plan_at(&seatd, false),
        Plan::Split {
            account: account(),
            mode: Mode::Seatd,
            seatd_only: false,
            session: None,
        }
    );
    let refused = Stand {
        reaches_seatd: false,
        ..seatd
    };
    let Plan::OneProcess(Some(line)) = plan_at(&refused, false) else {
        panic!("one process with a line: {:?}", plan_at(&refused, false));
    };
    assert!(
        line.contains("vtium cannot connect to seatd's socket"),
        "{line}"
    );
    assert!(line.contains("group"), "{line}");
    assert!(!line.contains('\n'), "{line}");
    let missing = Stand {
        account: None,
        ..refused
    };
    let Plan::OneProcess(Some(line)) = plan_at(&missing, false) else {
        panic!("one process with a line");
    };
    assert!(line.contains("account vtium does not exist"), "{line}");
}

/// A Unix socket's file lets an account connect when the bits of the
/// account's class give write: the owner's for its owner, the group's for
/// a member of its group, through the account's own group or a
/// supplementary one, and the others' for everyone else. seatd's socket
/// is root's, of group seat and mode 0660.
#[test]
fn an_account_connects_to_a_socket_its_class_may_write() {
    let a = account();
    assert!(may_connect(0o140660, 0, 952, &a), "a member of seat");
    assert!(!may_connect(0o140660, 0, 953, &a), "not a member");
    assert!(may_connect(0o140666, 0, 953, &a), "anyone may write");
    assert!(may_connect(0o140660, 0, 970, &a), "the account's own group");
    assert!(
        !may_connect(0o140606, 0, 952, &a),
        "the group may not write"
    );
    assert!(may_connect(0o140200, 970, 0, &a), "its owner");
    assert!(
        !may_connect(0o140066, 970, 952, &a),
        "the owner's bits decide for the owner"
    );
    let no_groups = Account {
        groups: None,
        ..account()
    };
    assert!(!may_connect(0o140660, 0, 952, &no_groups));
}

/// vtium splits only as root with the account `vtium`. Without root
/// it runs as one process and logs nothing; as root without the
/// account it runs as one process and logs one line naming the
/// account. Without a seat manager the broker holds the VT and the
/// devices.
#[test]
fn vtium_splits_only_as_root_with_the_account() {
    let split = Stand::root(Some(account()));
    assert_eq!(
        plan_at(&split, false),
        Plan::Split {
            account: account(),
            mode: Mode::Direct,
            seatd_only: false,
            session: None,
        }
    );
    let user = Stand {
        root: false,
        ..Stand::root(Some(account()))
    };
    assert_eq!(plan_at(&user, false), Plan::OneProcess(None));
    let missing = Stand::root(None);
    let Plan::OneProcess(Some(line)) = plan_at(&missing, false) else {
        panic!("one process with a line");
    };
    assert!(line.contains("account vtium does not exist"), "{line}");
    assert!(!line.contains('\n'), "{line}");
}

/// Where the kernel floor applies, a kernel whose landlock ABI is below 6,
/// or that reports none, gets one process, as root, and one line that
/// names what the kernel reported. At the floor vtium splits, and needs
/// the session processes' account too. Where the floor does not apply,
/// the kernel does not matter.
///
/// References:
/// - ADR-1400 D4, "The kernel floor".
#[test]
fn below_the_kernel_floor_vtium_runs_as_one_process_and_says_so() {
    for (abi, found) in [
        (Ok(5), "landlock ABI 5"),
        (Ok(1), "landlock ABI 1"),
        (Err(libc::EOPNOTSUPP), "no landlock ABI"),
        (Err(libc::ENOSYS), "no landlock ABI"),
    ] {
        let old = Stand {
            abi,
            ..Stand::root(Some(account()))
        };
        let Plan::OneProcess(Some(line)) = plan_at(&old, true) else {
            panic!("one process with a line: {:?}", plan_at(&old, true));
        };
        assert!(line.contains("below vtium's floor"), "{line}");
        assert!(line.contains(found), "{line}");
        assert!(line.contains("one process, as root"), "{line}");
        assert!(!line.contains('\n'), "{line}");
        assert_eq!(
            plan_at(&old, false),
            Plan::Split {
                account: account(),
                mode: Mode::Direct,
                seatd_only: false,
                session: None,
            },
            "the floor applies only with session processes"
        );
    }
    for abi in [6, 7, 10] {
        let new = Stand {
            abi: Ok(abi),
            ..Stand::root(Some(account()))
        };
        assert_eq!(
            plan_at(&new, true),
            Plan::Split {
                account: account(),
                mode: Mode::Direct,
                seatd_only: false,
                session: Some(session_account()),
            },
            "ABI {abi}"
        );
    }
    let no_session = Stand {
        session: None,
        ..Stand::root(Some(account()))
    };
    let Plan::OneProcess(Some(line)) = plan_at(&no_session, true) else {
        panic!("one process with a line");
    };
    assert!(
        line.contains("account vtium-session does not exist"),
        "{line}"
    );
    // without root nothing is asked and nothing is logged
    let user = Stand {
        root: false,
        abi: Ok(5),
        ..Stand::root(Some(account()))
    };
    assert_eq!(plan_at(&user, true), Plan::OneProcess(None));
}

/// The tests run as a user without root, so the split's own entry
/// takes the one-process path and starts no drawer.
#[test]
fn without_root_split_starts_no_drawer() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    assert_eq!(split(&[]), None);
}

/// Only a command line that starts with `drawer` makes this process
/// the drawer; any other leaves the arguments alone.
#[test]
fn only_the_drawers_word_makes_a_drawer() {
    let mut args: Vec<OsString> = vec!["--vt=tty3".into()];
    assert!(drawer(&mut args).unwrap().is_none());
    assert_eq!(args, [OsString::from("--vt=tty3")]);
}

/// The drawer takes the VT's number and its mode that follow its word,
/// and the broker's own arguments stay; a number that is missing or is
/// no VT's, and a mode that is missing or unknown, are errors.
#[test]
fn the_drawer_takes_the_vts_number_and_its_mode_after_its_word() {
    let words = |w: &[&str]| -> Vec<OsString> { w.iter().map(OsString::from).collect() };
    let mut args = words(&["drawer", "3", "direct", "--vt=tty3"]);
    assert_eq!(drawers_vt(&mut args).unwrap().unwrap(), (3, Mode::Direct));
    assert_eq!(args, words(&["--vt=tty3"]));
    let mut args = words(&["drawer", "3", "seatd", "--login"]);
    assert_eq!(drawers_vt(&mut args).unwrap().unwrap(), (3, Mode::Seatd));
    assert_eq!(args, words(&["--login"]));
    let mut args = words(&["drawer", "3", "logind"]);
    assert_eq!(drawers_vt(&mut args).unwrap().unwrap(), (3, Mode::Logind));
    assert!(args.is_empty());
    for bad in [
        &["drawer"][..],
        &["drawer", "x"],
        &["drawer", "0", "direct"],
        &["drawer", "64", "direct"],
        &["drawer", "3"],
        &["drawer", "3", "--vt=tty3"],
        &["drawer", "3", "Logind"],
    ] {
        let mut args = words(bad);
        assert!(drawers_vt(&mut args).unwrap().is_err(), "{bad:?}");
    }
}
