//! The pty and the event loop through a real pty, with children that are
//! this binary run again in a role named by `VTIUM_PTY_CHILD`.
//!
//! The binary has its own `main` (`harness = false`): a signal the loop
//! handles is blocked in the thread that adds it, and this way that thread
//! is the only one, so a signal sent to the process waits for the loop.
//! `cargo test -p vtium-platform --test pty <name>` runs the cases whose
//! name contains `<name>`.

use std::cell::Cell;
use std::fs;
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::rc::Rc;
use std::time::Duration;

use rustix::termios::{OptionalActions, SpecialCodeIndex, tcgetattr, tcsetattr};
use vtium_platform::calloop::timer::{TimeoutAction, Timer};
use vtium_platform::event_loop::{Loop, Signal};
use vtium_platform::pty::{Consumer, Erase, Pty, Replies, Size};
use vtium_platform::{MOTION_COALESCE_AT, REPLY_HIGH, REPLY_LOW};

const SIZE: Size = Size {
    cols: 80,
    rows: 25,
    cell_width: 8,
    cell_height: 16,
};

fn main() {
    if let Ok(role) = std::env::var("VTIUM_PTY_CHILD") {
        if role == "sigparent" {
            sigparent();
        } else {
            child(&role);
        }
        return;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |f: &str| args.iter().any(|a| a == f);
    let filter: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    // With --exact a filter names one case whole, as libtest reads it, so
    // that cargo-nextest, which runs each case by its name in a process of
    // its own, runs only that case.
    let exact = flag("--exact");
    let cases: [(&str, fn()); 13] = [
        // first: no thread has started yet
        (
            "sigterm_is_served_while_the_loop_waits",
            sigterm_is_served_while_the_loop_waits,
        ),
        (
            "replies_to_a_child_that_does_not_read_stay_bounded",
            replies_to_a_child_that_does_not_read_stay_bounded,
        ),
        (
            "a_child_under_1003_sees_every_button_and_a_bounded_queue",
            a_child_under_1003_sees_every_button_and_a_bounded_queue,
        ),
        (
            "output_and_replies_do_not_depend_on_how_reads_split",
            output_and_replies_do_not_depend_on_how_reads_split,
        ),
        (
            "the_window_size_reaches_the_child",
            the_window_size_reaches_the_child,
        ),
        (
            "the_child_starts_with_default_signals_and_none_blocked",
            the_child_starts_with_default_signals_and_none_blocked,
        ),
        (
            "a_writing_grandchild_does_not_hold_back_the_exit",
            a_writing_grandchild_does_not_hold_back_the_exit,
        ),
        ("the_child_holds_only_the_pty", the_child_holds_only_the_pty),
        (
            "closing_the_pty_signals_its_leader_before_its_input_ends",
            closing_the_pty_signals_its_leader_before_its_input_ends,
        ),
        (
            "closing_the_pty_signals_a_leader_its_child_handed_the_pty_to",
            closing_the_pty_signals_a_leader_its_child_handed_the_pty_to,
        ),
        (
            "closing_a_pty_with_no_session_signals_its_child",
            closing_a_pty_with_no_session_signals_its_child,
        ),
        (
            "a_released_pty_leaves_its_session_to_the_pty_that_adopts_it",
            a_released_pty_leaves_its_session_to_the_pty_that_adopts_it,
        ),
        (
            "a_pty_whose_session_ended_is_not_adopted",
            a_pty_whose_session_ended_is_not_adopted,
        ),
    ];
    // `--list --format terse` lists the cases the way libtest does, one
    // `name: test` line each, so cargo-nextest can find them. None is
    // ignored, so the list of ignored cases is empty.
    if flag("--list") {
        if !flag("--ignored") {
            for (name, _) in cases {
                println!("{name}: test");
            }
        }
        return;
    }
    let mut ran = 0;
    for (name, case) in cases {
        let named = |f: &&String| {
            if exact {
                name == f.as_str()
            } else {
                name.contains(f.as_str())
            }
        };
        if !filter.is_empty() && !filter.iter().any(named) {
            continue;
        }
        print!("test {name} ... ");
        std::io::stdout().flush().ok();
        case();
        println!("ok");
        ran += 1;
    }
    println!("\ntest result: ok. {ran} passed");
}

/// splitmix64: a seeded generator with no dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        (self.next() % n as u64) as usize
    }
}

/// A seeded stream of text and runs of queries.
fn stream(seed: u64, len: usize) -> Vec<u8> {
    let mut rng = Rng(seed);
    let mut s = Vec::with_capacity(len);
    while s.len() < len {
        if rng.below(5) == 0 {
            s.extend(std::iter::repeat_n(b'?', 1 + rng.below(500)));
        } else {
            for _ in 0..1 + rng.below(2000) {
                let b = rng.below(256) as u8;
                s.push(if b == b'?' { b'.' } else { b });
            }
        }
    }
    s.truncate(len);
    s
}

/// The replies a whole feed gives: `R<n>;` for the n-th `?`.
fn replies_to(stream: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut n = 0;
    for &b in stream {
        if b == b'?' {
            n += 1;
            out.extend_from_slice(format!("R{n};").as_bytes());
        }
    }
    out
}

// ---- the children ----

fn child(role: &str) {
    let stdin = std::io::stdin();
    let mut t = tcgetattr(stdin.as_fd()).expect("tcgetattr");
    t.make_raw();
    tcsetattr(stdin.as_fd(), OptionalActions::Now, &t).expect("tcsetattr");
    let mut out = std::io::stdout();
    match role {
        // Floods queries and never reads.
        "flood" => {
            let _ = out.write_all(&vec![b'?'; 1 << 20]);
            loop {
                std::thread::park();
            }
        }
        // Says it is ready if it leads the pty's session and sees the
        // erase character the host set, reads up to a `Q`, records it and
        // exits.
        "echo" => {
            let leader = rustix::termios::tcgetsid(stdin.as_fd()).expect("tcgetsid")
                == rustix::process::getpid();
            let erase = t.special_codes[SpecialCodeIndex::VERASE] == 0x7f;
            out.write_all(if leader && erase { b"!" } else { b"N" })
                .expect("ready");
            out.flush().expect("flush");
            let got = read_until(|got| got.ends_with(b"Q"));
            fs::write(env_path("VTIUM_PTY_OUT"), got).expect("record");
        }
        // Says it is ready, reads nothing until told to, then reads up to
        // the last button release and records it.
        "late" => {
            out.write_all(b"!").expect("ready");
            out.flush().expect("flush");
            let go = env_path("VTIUM_PTY_GO");
            while !go.exists() {
                nap(10);
            }
            let got = read_until(|got| got.ends_with(LAST_RELEASE));
            fs::write(env_path("VTIUM_PTY_OUT"), got).expect("record");
        }
        // Writes a seeded stream in random pieces while a thread reads the
        // replies, then records them.
        "stream" => {
            let seed: u64 = std::env::var("VTIUM_PTY_SEED")
                .expect("seed")
                .parse()
                .expect("seed");
            let s = stream(seed, STREAM_LEN);
            let want = replies_to(&s).len();
            let reader = std::thread::spawn(move || read_until(|got| got.len() >= want));
            let mut rng = Rng(seed ^ 0x5eed);
            let mut at = 0;
            while at < s.len() {
                let n = (1 + rng.below(4096)).min(s.len() - at);
                out.write_all(&s[at..at + n]).expect("write");
                out.flush().expect("flush");
                at += n;
                if rng.below(8) == 0 {
                    nap(1);
                }
            }
            let got = reader.join().expect("reader");
            fs::write(env_path("VTIUM_PTY_OUT"), got).expect("record");
        }
        // Reports its window size, then waits for a SIGWINCH's new size.
        "winsize" => {
            let first = rustix::termios::tcgetwinsize(stdin.as_fd()).expect("size");
            let line = format!(
                "{}x{} {}x{}!",
                first.ws_col, first.ws_row, first.ws_xpixel, first.ws_ypixel
            );
            out.write_all(line.as_bytes()).expect("write");
            out.flush().expect("flush");
            loop {
                let now = rustix::termios::tcgetwinsize(stdin.as_fd()).expect("size");
                if now.ws_col != first.ws_col {
                    let line = format!(
                        "{}x{} {}x{}!",
                        now.ws_col, now.ws_row, now.ws_xpixel, now.ws_ypixel
                    );
                    out.write_all(line.as_bytes()).expect("write");
                    out.flush().expect("flush");
                    break;
                }
                nap(5);
            }
            read_until(|got| got.ends_with(b"Q"));
        }
        // Blocks SIGWINCH and says it is ready; at each of the next three
        // SIGWINCHes writes the size it then has, then reads up to a `Q`.
        "winch" => {
            #[expect(
                unsafe_code,
                reason = "blocking a signal and waiting for it are libc calls"
            )]
            // SAFETY: the process has one thread, so the mask it sets is
            // the process's, and nothing else in it waits for SIGWINCH; the
            // sigset_t is owned and initialised before use.
            unsafe {
                let mut set: libc::sigset_t = std::mem::zeroed();
                libc::sigemptyset(&mut set);
                libc::sigaddset(&mut set, libc::SIGWINCH);
                assert_eq!(
                    libc::sigprocmask(libc::SIG_BLOCK, &set, std::ptr::null_mut()),
                    0
                );
                out.write_all(b"!").expect("ready");
                out.flush().expect("flush");
                for _ in 0..3 {
                    assert_eq!(
                        libc::sigwaitinfo(&set, std::ptr::null_mut()),
                        libc::SIGWINCH
                    );
                    let now = rustix::termios::tcgetwinsize(stdin.as_fd()).expect("size");
                    let line = format!("W{}x{}!", now.ws_col, now.ws_row);
                    out.write_all(line.as_bytes()).expect("write");
                    out.flush().expect("flush");
                }
            }
            read_until(|got| got.ends_with(b"Q"));
        }
        // Blocks SIGHUP, says it is ready, waits for SIGHUP and records
        // who sent the first one.
        "hup-first" => record_first_sighup(&mut out),
        // Hands the pty on as util-linux login does: it ignores SIGHUP,
        // gives the pty up, forwards SIGHUP to its fork's process group
        // and waits. The fork starts a new session with the pty as its
        // controlling terminal, so it leads the pty's session and this
        // process is outside it, then does what "hup-first" does.
        "login-shaped" => {
            #[expect(
                unsafe_code,
                reason = "forking, signal handlers and the tty ioctls are libc calls"
            )]
            // SAFETY: the process has one thread, so the fork's child may
            // call anything and the masks set are the process's; the
            // handler makes only kill(2), which is async-signal-safe, and
            // reads an atomic; the sigaction, sigset_t and siginfo_t are
            // owned and initialised before use.
            unsafe {
                static FORK: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
                extern "C" fn forward(sig: libc::c_int) {
                    let fork = FORK.load(std::sync::atomic::Ordering::SeqCst);
                    if fork > 0 {
                        // SAFETY: kill(2) is async-signal-safe.
                        unsafe { libc::kill(-fork, sig) };
                    }
                }
                let mut ignore: libc::sigaction = std::mem::zeroed();
                ignore.sa_sigaction = libc::SIG_IGN;
                let mut default: libc::sigaction = std::mem::zeroed();
                libc::sigaction(libc::SIGHUP, &ignore, &mut default);
                libc::ioctl(0, libc::TIOCNOTTY);
                let mut handler: libc::sigaction = std::mem::zeroed();
                handler.sa_sigaction = forward as extern "C" fn(libc::c_int) as libc::sighandler_t;
                libc::sigaction(libc::SIGHUP, &handler, std::ptr::null_mut());
                let fork = libc::fork();
                assert!(fork >= 0, "fork");
                if fork > 0 {
                    FORK.store(fork, std::sync::atomic::Ordering::SeqCst);
                    libc::close(0);
                    libc::close(1);
                    libc::close(2);
                    while libc::waitpid(fork, std::ptr::null_mut(), 0) < 0 {}
                    return;
                }
                libc::sigaction(libc::SIGHUP, &default, std::ptr::null_mut());
                assert!(libc::setsid() > 0, "setsid");
                assert_eq!(libc::ioctl(0, libc::TIOCSCTTY, 0), 0, "TIOCSCTTY");
            }
            record_first_sighup(&mut out);
        }
        // Leads the pty's session and gives the pty up, as a session
        // leader may: the kernel then clears the pty's session, so the pty
        // has none while this process runs on. Then does what "hup-first"
        // does.
        "no-session" => {
            #[expect(
                unsafe_code,
                reason = "the signal handlers and the tty ioctl are libc calls"
            )]
            // SAFETY: the process has one thread, so the dispositions it
            // sets are the process's; the sigaction is owned and
            // initialised before use.
            unsafe {
                // Giving the pty up sends SIGHUP to the pty's foreground
                // process group, this process's own, so SIGHUP is
                // ignored meanwhile.
                let mut ignore: libc::sigaction = std::mem::zeroed();
                ignore.sa_sigaction = libc::SIG_IGN;
                let mut default: libc::sigaction = std::mem::zeroed();
                libc::sigaction(libc::SIGHUP, &ignore, &mut default);
                assert_eq!(libc::ioctl(0, libc::TIOCNOTTY), 0, "TIOCNOTTY");
                libc::sigaction(libc::SIGHUP, &default, std::ptr::null_mut());
            }
            record_first_sighup(&mut out);
        }
        _ => panic!("no child role {role}"),
    }
}

/// Blocks SIGHUP, writes `!` to `out`, waits for SIGHUP and records who
/// sent the first one, its `si_code` and `si_pid`, at `VTIUM_PTY_OUT`. A
/// blocked SIGHUP is pending once, so a second one is not recorded.
fn record_first_sighup(out: &mut std::io::Stdout) {
    #[expect(
        unsafe_code,
        reason = "blocking a signal and waiting for it are libc calls"
    )]
    // SAFETY: the process has one thread, so the mask it sets is the
    // process's, and nothing else in it waits for SIGHUP; the sigset_t and
    // siginfo_t are owned and initialised before use.
    let (code, pid) = unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGHUP);
        assert_eq!(
            libc::sigprocmask(libc::SIG_BLOCK, &set, std::ptr::null_mut()),
            0
        );
        out.write_all(b"!").expect("ready");
        out.flush().expect("flush");
        let mut info: libc::siginfo_t = std::mem::zeroed();
        assert_eq!(libc::sigwaitinfo(&set, &mut info), libc::SIGHUP);
        (info.si_code, info.si_pid())
    };
    let record = env_path("VTIUM_PTY_OUT");
    let partial = record.with_extension("partial");
    fs::write(&partial, format!("{code} {pid}")).expect("record");
    fs::rename(&partial, &record).expect("record");
}

/// Runs under `env --ignore-signal=INT,SYS,RTMAX --block-signal=TERM`, starts
/// `cat /proc/self/status` on a pty from its loop, and prints its own
/// signal state and the child's. cat changes no signal's disposition, as
/// a Rust child, whose runtime ignores SIGPIPE, would.
fn sigparent() {
    let mut lp = host_loop();
    let mut h = Host::default();
    let mut cat = Command::new("cat");
    cat.arg("/proc/self/status");
    open(&lp, &mut h, cat);
    turn_until(&mut lp, &mut h, 500, |h| h.term.exited.is_some());
    let (ignored, blocked) =
        signal_state(&fs::read_to_string("/proc/self/status").expect("status"));
    println!("parent {ignored:x} {blocked:x}");
    let (ignored, blocked) = signal_state(&String::from_utf8_lossy(&h.term.taken));
    println!("child {ignored:x} {blocked:x}");
}

/// The signals ignored and blocked in a `/proc/<pid>/status`: bit n-1 is
/// signal n.
fn signal_state(status: &str) -> (u64, u64) {
    let field = |name: &str| {
        let hex = status
            .lines()
            .find_map(|l| l.strip_prefix(name))
            .expect(name)
            .trim();
        u64::from_str_radix(hex, 16).expect(name)
    };
    (field("SigIgn:"), field("SigBlk:"))
}

fn read_until(done: impl Fn(&[u8]) -> bool) -> Vec<u8> {
    let mut got = Vec::new();
    let mut buf = [0u8; 4096];
    let mut stdin = std::io::stdin();
    while !done(&got) {
        let n = stdin.read(&mut buf).expect("read");
        assert!(n > 0, "the pty closed");
        got.extend_from_slice(&buf[..n]);
    }
    got
}

#[expect(
    clippy::disallowed_methods,
    reason = "a test child paces itself; time reaches no state under test"
)]
fn nap(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn env_path(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).expect(name))
}

/// A scratch directory for one case, removed when the case ends, whether
/// it passes or fails. It is under the build's own directory on disk, and
/// not in `/tmp`, a RAM-backed tmpfs with a quota for each user that every
/// process of the machine shares: a child that cannot write its record
/// there exits with a failure that says nothing of the pty.
struct Scratch(PathBuf);

impl Scratch {
    fn new(case: &str) -> Self {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("vtium-platform-pty-{}-{case}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        Scratch(dir)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn role(name: &str) -> Command {
    let mut c = Command::new(std::env::current_exe().expect("current exe"));
    c.env("VTIUM_PTY_CHILD", name);
    c
}

// ---- the host ----

/// The terminal stand-in: records what it takes, replies `R<n>;` to the
/// n-th `?`, and takes a random part of what it is offered when it has a
/// generator.
#[derive(Default)]
struct Term {
    taken: Vec<u8>,
    queries: usize,
    reply_len_max: usize,
    takes: Option<Rng>,
    /// Counts NUL bytes instead of keeping them.
    count_nul: bool,
    nul: u64,
    exited: Option<ExitStatus>,
}

impl Consumer for Term {
    fn output(&mut self, output: &[u8], replies: &mut Replies<'_>) -> usize {
        let limit = match &mut self.takes {
            Some(rng) => rng.below(output.len() + 1),
            None => output.len(),
        };
        for (i, &b) in output[..limit].iter().enumerate() {
            if self.count_nul && b == 0 {
                self.nul += 1;
                continue;
            }
            self.taken.push(b);
            if b == b'?' {
                self.queries += 1;
                let reply = format!("R{};", self.queries);
                self.reply_len_max = self.reply_len_max.max(reply.len());
                replies.write(reply.as_bytes());
                if replies.full() {
                    return i + 1;
                }
            }
        }
        limit
    }

    fn exited(&mut self, status: ExitStatus) {
        self.exited = Some(status);
    }
}

#[derive(Default)]
struct Host {
    pty: Option<Pty>,
    /// A pidfd for each child the case started, killed if the case fails.
    children: Vec<std::os::fd::OwnedFd>,
    term: Term,
    ticks: u64,
    usr1: u64,
}

impl Drop for Host {
    /// A case that fails kills every child it started, so none outlives
    /// the run, including one a hangup does not stop.
    fn drop(&mut self) {
        if !std::thread::panicking() {
            return;
        }
        for child in &self.children {
            let _ = rustix::process::pidfd_send_signal(child, rustix::process::Signal::KILL);
        }
    }
}

fn parts(h: &mut Host) -> Option<(&mut Pty, &mut Term)> {
    let term = &mut h.term;
    h.pty.as_mut().map(|p| (p, term))
}

/// A loop with a timer that ticks every 5 ms and a SIGUSR1 counter.
fn host_loop() -> Loop<Host> {
    let mut lp: Loop<Host> = Loop::new().expect("loop");
    lp.handle()
        .insert_source(
            Timer::from_duration(Duration::from_millis(5)),
            |_, _, h: &mut Host| {
                h.ticks += 1;
                TimeoutAction::ToDuration(Duration::from_millis(5))
            },
        )
        .expect("timer");
    lp.on_signal(Signal::SIGUSR1, |h: &mut Host| h.usr1 += 1)
        .expect("SIGUSR1");
    lp
}

fn open(lp: &Loop<Host>, h: &mut Host, command: Command) {
    let mut pty = Pty::spawn(command, SIZE, Erase::Delete).expect("spawn");
    let pid = pty
        .child_id()
        .and_then(|p| i32::try_from(p).ok())
        .and_then(rustix::process::Pid::from_raw)
        .expect("child pid");
    h.children.push(
        rustix::process::pidfd_open(pid, rustix::process::PidfdFlags::empty()).expect("pidfd"),
    );
    pty.insert(&lp.handle(), parts).expect("insert");
    h.pty = Some(pty);
}

/// Turns the loop until `done`, at most `turns` turns of up to 10 ms.
fn turn_until(lp: &mut Loop<Host>, h: &mut Host, turns: usize, done: impl Fn(&Host) -> bool) {
    for _ in 0..turns {
        if done(h) {
            return;
        }
        lp.dispatch(Some(Duration::from_millis(10)), h)
            .expect("dispatch");
    }
    assert!(done(h), "the loop did not get there in {turns} turns");
}

fn raise(signal: rustix::process::Signal) {
    rustix::process::kill_process(rustix::process::getpid(), signal).expect("kill");
}

// ---- the cases ----

// vtium/vtium#20: SIGTERM served while the loop waits.
fn sigterm_is_served_while_the_loop_waits() {
    struct Data {
        term: Rc<Cell<bool>>,
    }
    let mut lp: Loop<Data> = Loop::new().expect("loop");
    let stop = lp.stopper();
    lp.on_signal(Signal::SIGTERM, move |d: &mut Data| {
        d.term.set(true);
        stop.stop();
    })
    .expect("SIGTERM");
    // The sender starts after the mask is set, so it inherits it, and the
    // signal can only wait for the loop's signalfd.
    let sender = std::thread::spawn(|| {
        nap(100);
        raise(rustix::process::Signal::TERM);
    });
    let mut data = Data {
        term: Rc::new(Cell::new(false)),
    };
    // No timeout and no other source: the loop wakes for the signal alone.
    lp.run(&mut data, |_| {}).expect("run");
    sender.join().expect("sender");
    assert!(data.term.get());
}

// vtium/vtium#20: the reply bound, timers and signals
// served throughout, and a pty reopened with an empty queue.
fn replies_to_a_child_that_does_not_read_stay_bounded() {
    let mut lp = host_loop();
    let mut h = Host::default();
    open(&lp, &mut h, role("flood"));

    // Turn until the reading has stalled: 50 turns with nothing taken
    // while the replies queued hold the stall, at REPLY_LOW or more. The
    // stall starts at REPLY_HIGH, and the kernel can take more of the
    // queue after it starts, so the queue may sit below REPLY_HIGH while
    // the reading stays stalled; the reading resumes only below REPLY_LOW.
    let mut most = 0;
    let mut still = 0;
    let mut last = 0;
    for _ in 0..5000 {
        lp.dispatch(Some(Duration::from_millis(10)), &mut h)
            .expect("dispatch");
        let queued = h.pty.as_ref().expect("pty").queued_replies();
        most = most.max(queued);
        if h.term.taken.len() == last && most >= REPLY_HIGH && queued >= REPLY_LOW {
            still += 1;
            if still == 50 {
                break;
            }
        } else {
            still = 0;
            last = h.term.taken.len();
        }
    }
    assert_eq!(still, 50, "the reading never stalled");
    assert!(most >= REPLY_HIGH);
    assert!(
        most < REPLY_HIGH + h.term.reply_len_max,
        "{most} bytes of replies queued"
    );
    assert!(h.term.taken.len() < 1 << 20, "the flood was read whole");

    // The stall stalls the pty alone: timers and signals are served.
    let (ticks, taken) = (h.ticks, h.term.taken.len());
    raise(rustix::process::Signal::USR1);
    turn_until(&mut lp, &mut h, 500, |h| {
        h.usr1 == 1 && h.ticks >= ticks + 10
    });
    assert_eq!(h.term.taken.len(), taken);

    // The session ends; the next one starts with nothing queued and its
    // child reads only what is written to it.
    h.pty = None;
    let dir = Scratch::new("reopen");
    let mut echo = role("echo");
    echo.env("VTIUM_PTY_OUT", dir.join("out"));
    h.term = Term::default();
    open(&lp, &mut h, echo);
    assert_eq!(h.pty.as_ref().expect("pty").queued(), 0);
    turn_until(&mut lp, &mut h, 500, |h| !h.term.taken.is_empty());
    assert!(
        h.term.taken == b"!",
        "the child does not lead the pty's session, or VERASE is not DEL: {}",
        String::from_utf8_lossy(&h.term.taken)
    );
    h.pty.as_mut().expect("pty").write(b"hello Q");
    turn_until(&mut lp, &mut h, 500, |h| h.term.exited.is_some());
    assert!(h.term.exited.expect("exit").success());
    assert_eq!(fs::read(dir.join("out")).expect("out"), b"hello Q");
}

const LAST_RELEASE: &[u8] = b"\x1b[<0;999;999m";

// vtium/vtium#20: under any-motion tracking (mode
// 1003) a child that does not read sees a bounded queue, every button
// report in order, and the latest position.
fn a_child_under_1003_sees_every_button_and_a_bounded_queue() {
    let dir = Scratch::new("1003");
    let mut lp = host_loop();
    let mut h = Host::default();
    let mut late = role("late");
    late.env("VTIUM_PTY_OUT", dir.join("out"))
        .env("VTIUM_PTY_GO", dir.join("go"));
    open(&lp, &mut h, late);
    turn_until(&mut lp, &mut h, 500, |h| h.term.taken.ends_with(b"!"));

    let mut buttons: Vec<Vec<u8>> = Vec::new();
    let mut last_motion = Vec::new();
    let mut motion_bytes = 0;
    let mut most = 0;
    for i in 0..40_000u32 {
        let (x, y) = (1 + i % 200, 1 + i % 60);
        let pty = h.pty.as_mut().expect("pty");
        let motion = format!("\x1b[<35;{x};{y}M").into_bytes();
        motion_bytes += motion.len();
        pty.write_motion(&motion);
        last_motion = motion;
        if i % 400 == 399 {
            let press = format!("\x1b[<0;{x};{y}M").into_bytes();
            let release = format!("\x1b[<0;{x};{y}m").into_bytes();
            pty.write(&press);
            pty.write(&release);
            buttons.push(press);
            buttons.push(release);
        }
        most = most.max(pty.queued());
        if i % 100 == 0 {
            lp.dispatch(Some(Duration::ZERO), &mut h).expect("dispatch");
        }
    }
    h.pty.as_mut().expect("pty").write(LAST_RELEASE);
    buttons.push(LAST_RELEASE.to_vec());

    // Past the bound only button reports and one motion report after each
    // of them can be queued.
    let button_bytes: usize = buttons.iter().map(Vec::len).sum();
    let bound = MOTION_COALESCE_AT + button_bytes + (buttons.len() + 1) * 16;
    assert!(most <= bound, "{most} bytes queued, bound {bound}");
    assert!(
        motion_bytes > 10 * bound,
        "the motion would not have passed it"
    );

    fs::write(dir.join("go"), b"").expect("go");
    turn_until(&mut lp, &mut h, 3000, |h| h.term.exited.is_some());
    assert!(h.term.exited.expect("exit").success());
    let got = fs::read(dir.join("out")).expect("out");
    let reports = sgr_reports(&got);
    let seen: Vec<&[u8]> = reports
        .iter()
        .copied()
        .filter(|r| !r.starts_with(b"\x1b[<35;"))
        .collect();
    let sent: Vec<&[u8]> = buttons.iter().map(Vec::as_slice).collect();
    assert_eq!(seen, sent, "the child missed or reordered a button report");
    let last_seen_motion = reports
        .iter()
        .rev()
        .find(|r| r.starts_with(b"\x1b[<35;"))
        .expect("a motion report");
    assert_eq!(*last_seen_motion, last_motion.as_slice());
}

/// The SGR mouse reports in `bytes`, each `ESC [ <` up to `M` or `m`.
fn sgr_reports(bytes: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut rest = bytes;
    while let Some(at) = rest.windows(3).position(|w| w == b"\x1b[<") {
        let tail = &rest[at..];
        let end = tail
            .iter()
            .position(|&b| b == b'M' || b == b'm')
            .expect("a whole report");
        out.push(&tail[..=end]);
        rest = &tail[end + 1..];
    }
    out
}

const STREAM_LEN: usize = 400_000;

// docs/architecture.md, "Determinism": chunking invariance through a real
// pty, the child writing in random pieces and the consumer taking random
// parts.
fn output_and_replies_do_not_depend_on_how_reads_split() {
    for seed in [1u64, 2, 3] {
        let dir = Scratch::new(&format!("stream-{seed}"));
        let mut lp = host_loop();
        let mut h = Host::default();
        h.term.takes = Some(Rng(seed.wrapping_mul(77)));
        let mut child = role("stream");
        child
            .env("VTIUM_PTY_OUT", dir.join("out"))
            .env("VTIUM_PTY_SEED", seed.to_string());
        open(&lp, &mut h, child);
        turn_until(&mut lp, &mut h, 30_000, |h| h.term.exited.is_some());
        assert!(h.term.exited.expect("exit").success(), "seed {seed}");
        let s = stream(seed, STREAM_LEN);
        let differ = h.term.taken.iter().zip(&s).position(|(a, b)| a != b);
        assert!(
            h.term.taken == s,
            "seed {seed}: the consumer saw other bytes: {} of {}, first difference at {differ:?}",
            h.term.taken.len(),
            s.len()
        );
        let got = fs::read(dir.join("out")).expect("out");
        assert!(
            got == replies_to(&s),
            "seed {seed}: the child read other replies"
        );
    }
}

/// Waits for the child `pid`, which the case started and which no pty
/// reaps once its pty was released or adopted.
fn reap(pid: u32) {
    let pid = i32::try_from(pid)
        .ok()
        .and_then(rustix::process::Pid::from_raw)
        .expect("pid");
    let _ = rustix::process::waitpid(Some(pid), rustix::process::WaitOptions::empty());
}

// ADR-1401 D13: vtium lets its ptys go at its exit without hanging their
// sessions up, while a copy of each master stays open outside it, and the
// vtium that starts next takes each master back. The session runs on
// through the release, the adopted pty watches its leader, and the
// adoption's redraw makes the program draw again: through a SIGWINCH vtium
// sends itself at the size the pty already has, and through the kernel's
// at a new size.
fn a_released_pty_leaves_its_session_to_the_pty_that_adopts_it() {
    let mut lp = host_loop();
    let mut h = Host::default();
    open(&lp, &mut h, role("winch"));
    turn_until(&mut lp, &mut h, 500, |h| h.term.taken.ends_with(b"!"));
    let pty = h.pty.take().expect("pty");
    let pid = pty.child_id().expect("the child");
    let kept = pty
        .master()
        .try_clone_to_owned()
        .expect("a copy of the master");
    pty.release();

    let mut adopted = Pty::adopt(kept).expect("the session still runs, so its pty is adopted");
    assert_eq!(
        adopted.child_id(),
        Some(pid),
        "the adopted pty watches the session's leader"
    );
    assert!(adopted.adopted());
    adopted.insert(&lp.handle(), parts).expect("insert");
    h.pty = Some(adopted);
    h.term.taken.clear();

    // At the size it has, the session sees one row fewer and then its
    // size, two changes that the redraw's wait keeps apart.
    h.pty.as_mut().expect("pty").redraw(SIZE).expect("redraw");
    turn_until(&mut lp, &mut h, 500, |h| h.term.taken.ends_with(b"W80x25!"));
    assert_eq!(h.term.taken, b"W80x24!W80x25!", "a redraw at the same size");
    let seen = h.term.taken.len();
    let big = Size {
        cols: 132,
        rows: 43,
        ..SIZE
    };
    h.pty.as_mut().expect("pty").redraw(big).expect("redraw");
    turn_until(&mut lp, &mut h, 500, |h| {
        h.term.taken.len() > seen && h.term.taken.ends_with(b"!")
    });
    assert_eq!(&h.term.taken[seen..], b"W132x43!", "a redraw at a new size");

    h.pty.as_mut().expect("pty").write(b"Q");
    turn_until(&mut lp, &mut h, 500, |h| h.term.exited.is_some());
    assert_eq!(h.term.exited.map(|s| s.code()), Some(Some(0)));
    reap(pid);
}

// A session whose program ended while no vtium ran has no leader on its
// pty, so its master is not adopted.
fn a_pty_whose_session_ended_is_not_adopted() {
    let scratch = Scratch::new("ended");
    let mut lp = host_loop();
    let mut h = Host::default();
    let mut child = role("echo");
    child.env("VTIUM_PTY_OUT", scratch.join("record"));
    open(&lp, &mut h, child);
    turn_until(&mut lp, &mut h, 500, |h| h.term.taken.ends_with(b"!"));
    let kept = h
        .pty
        .as_ref()
        .expect("pty")
        .master()
        .try_clone_to_owned()
        .expect("a copy of the master");
    h.pty.as_mut().expect("pty").write(b"Q");
    turn_until(&mut lp, &mut h, 500, |h| h.term.exited.is_some());
    h.pty = None;
    let adopted = Pty::adopt(kept).map(|_| ());
    assert_eq!(
        adopted.map_err(|e| e.kind()),
        Err(std::io::ErrorKind::NotFound)
    );
}

fn the_window_size_reaches_the_child() {
    let mut lp = host_loop();
    let mut h = Host::default();
    open(&lp, &mut h, role("winsize"));
    turn_until(&mut lp, &mut h, 500, |h| h.term.taken.ends_with(b"!"));
    assert_eq!(h.term.taken, b"80x25 640x400!");
    let big = Size {
        cols: 300,
        rows: 100,
        cell_width: 300,
        cell_height: 16,
    };
    h.pty.as_mut().expect("pty").resize(big).expect("resize");
    turn_until(&mut lp, &mut h, 500, |h| {
        h.term.taken.len() > 14 && h.term.taken.ends_with(b"!")
    });
    // 300 cells of 300 pixels pass 16 bits: the pixel width is 65535.
    assert_eq!(&h.term.taken[14..], b"300x100 65535x1600!");
    h.pty.as_mut().expect("pty").write(b"Q");
    turn_until(&mut lp, &mut h, 500, |h| h.term.exited.is_some());
}

// A vtium started in the background ignores SIGINT and SIGQUIT, and its
// loop blocks the signals it reads: login, the shell and everything they
// start must inherit neither. SIGSYS and SIGRTMAX are checked too, since a
// reset that stopped below SIGSYS would pass them on. env's
// --ignore-signal and --block-signal need coreutils 8.31 or later.
fn the_child_starts_with_default_signals_and_none_blocked() {
    let out = Command::new("env")
        .args(["--ignore-signal=INT,SYS,RTMAX", "--block-signal=TERM"])
        .arg(std::env::current_exe().expect("current exe"))
        .env("VTIUM_PTY_CHILD", "sigparent")
        .output()
        .expect("sigparent");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "sigparent: {}: {text}{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let state = |who: &str| {
        let line = text
            .lines()
            .find_map(|l| l.strip_prefix(who))
            .unwrap_or_else(|| panic!("no {who}line in {text:?}"));
        let (ignored, blocked) = line.split_once(' ').expect("two fields");
        (
            u64::from_str_radix(ignored, 16).expect("ignored"),
            u64::from_str_radix(blocked, 16).expect("blocked"),
        )
    };
    let (ignored, blocked) = state("parent ");
    let int = 1 << (rustix::process::Signal::INT.as_raw() - 1);
    let sys = 1 << (rustix::process::Signal::SYS.as_raw() - 1);
    let rtmax = 1 << 63;
    let term = 1 << (rustix::process::Signal::TERM.as_raw() - 1);
    assert_eq!(
        ignored & (int | sys | rtmax),
        int | sys | rtmax,
        "the parent ignores SIGINT, SIGSYS and SIGRTMAX"
    );
    assert_ne!(blocked & term, 0, "the parent blocks SIGTERM");
    assert_eq!(state("child "), (0, 0), "the child's ignored and blocked");
}

// A descriptor vtium's parent passed down without
// close-on-exec reaches neither the login shell nor what it starts.
fn the_child_holds_only_the_pty() {
    // numbered high so it is never the one ls opens
    let null = fs::File::open("/dev/null").expect("/dev/null");
    let held = rustix::io::fcntl_dupfd_cloexec(&null, 100).expect("dup");
    rustix::io::fcntl_setfd(&held, rustix::io::FdFlags::empty()).expect("setfd");
    let mut lp = host_loop();
    let mut h = Host::default();
    let mut ls = Command::new("ls");
    ls.args(["-1", "/proc/self/fd"]);
    open(&lp, &mut h, ls);
    turn_until(&mut lp, &mut h, 500, |h| h.term.exited.is_some());
    let listed = String::from_utf8_lossy(&h.term.taken);
    let fds: Vec<&str> = listed.lines().map(str::trim_end).collect();
    let held = std::os::fd::AsRawFd::as_raw_fd(&held).to_string();
    // ls opens one descriptor of its own to read the directory
    assert!(
        fds.len() <= 4
            && ["0", "1", "2"].iter().all(|f| fds.contains(f))
            && !fds.contains(&held.as_str()),
        "{fds:?}"
    );
}

// Closing the master alone is not enough: the kernel's hangup wakes a reader of the pty with EIO before it sends SIGHUP to the
// session's leader, so a leader that read the EIO and exited in between
// was never signalled. Dropping the pty sends the leader SIGHUP before the
// master closes: the leader, which blocks SIGHUP, finds pending the one
// its parent sent, not the kernel's.
fn closing_the_pty_signals_its_leader_before_its_input_ends() {
    let scratch = Scratch::new("hup-first");
    let record = scratch.join("record");
    let mut lp = host_loop();
    let mut h = Host::default();
    let mut child = role("hup-first");
    child.env("VTIUM_PTY_OUT", &record);
    open(&lp, &mut h, child);
    turn_until(&mut lp, &mut h, 500, |h| h.term.taken.ends_with(b"!"));
    h.pty = None;
    turn_until(&mut lp, &mut h, 500, |_| record.exists());
    let first = fs::read_to_string(&record).expect("the record");
    assert_eq!(
        first,
        format!("{} {}", libc::SI_USER, std::process::id()),
        "the first SIGHUP is the parent's (si_code 0, its pid), not the kernel's hangup (si_code 128)"
    );
}

// A child shaped like util-linux login hands the pty to a fork that leads
// a new session on it, and forwards SIGHUP to that fork once the signal
// reaches it. Dropping the pty sends SIGHUP to the session's leader, the
// fork, and not to the child, whose forwarding could come after the
// master closes: the fork's first SIGHUP is its grandparent's.
fn closing_the_pty_signals_a_leader_its_child_handed_the_pty_to() {
    let scratch = Scratch::new("login-shaped");
    let record = scratch.join("record");
    let mut lp = host_loop();
    let mut h = Host::default();
    let mut child = role("login-shaped");
    child.env("VTIUM_PTY_OUT", &record);
    open(&lp, &mut h, child);
    turn_until(&mut lp, &mut h, 500, |h| h.term.taken.ends_with(b"!"));
    let forwarder = h.pty.as_ref().and_then(Pty::child_id).expect("the child");
    h.pty = None;
    turn_until(&mut lp, &mut h, 500, |_| record.exists());
    let first = fs::read_to_string(&record).expect("the record");
    assert_eq!(
        first,
        format!("{} {}", libc::SI_USER, std::process::id()),
        "the first SIGHUP is the parent's (si_code 0, its pid), not the forwarding child's (pid {forwarder}) nor the kernel's hangup (si_code 128)"
    );
}

// A child that leads the pty's session can give the pty up, and the
// kernel then clears the pty's session: closing the master signals no
// session leader, since there is none. Dropping the pty sends SIGHUP to
// the child itself while it runs, so the child still hears of the
// hang-up, and the first SIGHUP it finds is its parent's.
fn closing_a_pty_with_no_session_signals_its_child() {
    let scratch = Scratch::new("no-session");
    let record = scratch.join("record");
    let mut lp = host_loop();
    let mut h = Host::default();
    let mut child = role("no-session");
    child.env("VTIUM_PTY_OUT", &record);
    open(&lp, &mut h, child);
    turn_until(&mut lp, &mut h, 500, |h| h.term.taken.ends_with(b"!"));
    h.pty = None;
    turn_until(&mut lp, &mut h, 500, |_| record.exists());
    let first = fs::read_to_string(&record).expect("the record");
    assert_eq!(
        first,
        format!("{} {}", libc::SI_USER, std::process::id()),
        "the first SIGHUP is the parent's (si_code 0, its pid)"
    );
}

// The child exits while a grandchild that ignores the hangup goes on
// writing: the exit is told in bounded time, after the output the child
// wrote before it.
fn a_writing_grandchild_does_not_hold_back_the_exit() {
    let mut lp = host_loop();
    let mut h = Host::default();
    h.term.count_nul = true;
    let mut sh = Command::new("sh");
    sh.arg("-c")
        .arg("printf START; trap '' HUP; head -c 2G /dev/zero & sleep 0.3; printf END; exit 0");
    open(&lp, &mut h, sh);
    turn_until(&mut lp, &mut h, 2000, |h| h.term.exited.is_some());
    assert!(h.term.exited.expect("exit").success());
    assert_eq!(h.term.taken, b"STARTEND");
    // Closing the pty ends the grandchild's writes.
    h.pty = None;
}
