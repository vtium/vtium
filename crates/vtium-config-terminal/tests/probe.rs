//! The probe against a test terminal: a pty whose other end a thread plays
//! as vtium, as another terminal, or as a terminal that answers nothing.
//! Each test checks the level the answers give, the exact bytes the probe
//! wrote, and that the terminal's mode is back with no input left over.
//!
//! The tests of when the probe runs at all start a child process, this
//! test binary's ignored test `child`, with the pty as its controlling
//! terminal, as `setsid --ctty` makes it. The child probes with the pty as
//! the stream the output goes to, and prints the level it found.
//!
//! References:
//! - ADR-1407 D4: the three levels, and when each applies.
//! - ADR-1407 D5: when the probe runs, its two batches, each ended by DA1,
//!   its wait of at most one second, and the keys it drops.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use nix::sys::signal::{SigSet, Signal};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{LocalModes, tcgetattr};
use vtium_config_terminal::env::Env;
use vtium_config_terminal::probe::{Level, Support, ask_terminal, probe_at};
use vtium_config_terminal::query::{DA1, UNDERLINES, XTVERSION};
use vtium_config_terminal::raw::{Raw, WAIT};
use vtium_term::Terminal;

/// A pty: its master, its slave opened without becoming this process's
/// controlling terminal, and the slave's path.
fn pair() -> (File, File, String) {
    let master =
        openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC).expect("a pty");
    grantpt(&master).expect("grantpt");
    unlockpt(&master).expect("unlockpt");
    let name = ptsname(&master, Vec::new()).expect("ptsname");
    let path = name.to_str().expect("a path").to_owned();
    let slave = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(rustix::fs::OFlags::NOCTTY.bits() as i32)
        .open(&path)
        .expect("the slave");
    (File::from(master), slave, path)
}

/// Who plays the terminal on the pty's master.
#[derive(Clone, Copy)]
enum Other {
    /// vtium-term's terminal, as vtium's console answers.
    Vtium,
    /// A terminal that answers XTVERSION with another name and DA1 with
    /// color, and XTGETTCAP: it has `Smulx` and not `Setulc`.
    Xterm,
    /// A terminal of the VT100 line that answers DA1 alone, without color.
    Vt100,
    /// A terminal that reads and never answers.
    Silent,
    /// A terminal that answers XTVERSION with another name and never DA1.
    NoDa1,
    /// vtium, while the person types `ls` before its answers come and
    /// pastes a kilobyte of text after them, more than one read takes.
    Typing,
    /// A terminal on a slow link, which answers the first batch as
    /// another terminal that has color, its name and DA1, after the
    /// delay, and never answers a second batch.
    Late(Duration),
}

/// Plays `other` on `master` until the slave closes, and returns every
/// byte the probe wrote.
fn play(mut master: File, other: Other) -> JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut vtium = Terminal::new(80, 24, 0);
        let mut written = Vec::new();
        let mut seen = 0;
        let mut answered = false;
        let mut buf = [0u8; 1024];
        while let Ok(n @ 1..) = master.read(&mut buf) {
            written.extend_from_slice(&buf[..n]);
            let reply = match other {
                Other::Vtium => {
                    vtium.input(&buf[..n]);
                    vtium.take_replies()
                }
                Other::Typing => {
                    vtium.input(&buf[..n]);
                    let replies = vtium.take_replies();
                    if replies.is_empty() {
                        replies
                    } else {
                        [b"ls".as_slice(), &replies, &[b'x'; 1024]].concat()
                    }
                }
                Other::Silent => Vec::new(),
                Other::Late(delay) => {
                    if answered || !written.starts_with(&batch(XTVERSION)) {
                        Vec::new()
                    } else {
                        answered = true;
                        slow_link(delay);
                        b"\x1bP>|xterm(390)\x1b\\\x1b[?64;1;2;22c".to_vec()
                    }
                }
                Other::Xterm | Other::Vt100 | Other::NoDa1 => {
                    let (reply, used) = scripted(other, &written[seen..]);
                    seen += used;
                    reply
                }
            };
            if !reply.is_empty() && master.write_all(&reply).is_err() {
                break;
            }
        }
        written
    })
}

/// The delay of a slow link between the terminal and the probe, which the
/// tests of the probe's wait set out to play.
#[expect(
    clippy::disallowed_methods,
    reason = "a slow link is time passing, which the tests of the wait play"
)]
fn slow_link(delay: Duration) {
    thread::sleep(delay);
}

/// The answers a scripted terminal gives to the whole queries in `new`,
/// and how many bytes of `new` those queries took.
fn scripted(other: Other, new: &[u8]) -> (Vec<u8>, usize) {
    let mut reply = Vec::new();
    let mut at = 0;
    loop {
        let rest = &new[at..];
        if let Some(after) = rest.strip_prefix(XTVERSION) {
            if !matches!(other, Other::Vt100) {
                reply.extend_from_slice(b"\x1bP>|xterm(390)\x1b\\");
            }
            at = new.len() - after.len();
        } else if let Some(after) = rest.strip_prefix(DA1) {
            match other {
                Other::Xterm => reply.extend_from_slice(b"\x1b[?64;1;2;22c"),
                Other::Vt100 => reply.extend_from_slice(b"\x1b[?1;2c"),
                _ => {}
            }
            at = new.len() - after.len();
        } else if let Some(after) = rest.strip_prefix(b"\x1bP+q")
            && let Some(end) = after.windows(2).position(|w| w == b"\x1b\\")
        {
            // Smulx is known and Setulc is not, each answered on its own
            let names = std::str::from_utf8(&after[..end]).expect("hex");
            for name in names.split(';') {
                if name == "536d756c78" {
                    reply.extend_from_slice(b"\x1bP1+r536d756c78=1b5b343a25703125646d\x1b\\");
                } else {
                    reply.extend_from_slice(format!("\x1bP0+r{name}\x1b\\").as_bytes());
                }
            }
            at = new.len() - after.len() + end + 2;
        } else {
            return (reply, at);
        }
    }
}

/// An environment of `TERM` and `COLORTERM`, with `NO_COLOR` unset.
fn env(term: Option<&str>) -> Env {
    let term = term.map(str::to_owned);
    Env::from_fn(&|name| match name {
        "TERM" => term.clone(),
        _ => None,
    })
}

/// What a probe of the pty with `ask_terminal` left behind.
struct Run {
    support: Support,
    /// Every byte the probe wrote to the terminal.
    written: Vec<u8>,
    /// Whether the terminal's mode was back, cooked with echo, after it.
    back: bool,
    /// The input left for the shell after it.
    left: Vec<u8>,
    /// How long the probe took.
    took: Duration,
}

#[expect(
    clippy::disallowed_methods,
    reason = "the tests of the probe's wait measure how long it took"
)]
fn now() -> Instant {
    Instant::now()
}

/// Probes a pty that `other` plays, with `TERM` set to `term`, waiting
/// at most `wait`. The probe ends on its own; the bound on the channel
/// only keeps a broken probe from hanging the test.
fn run(other: Other, term: &str, wait: Duration) -> Run {
    run_typed(other, term, wait, b"")
}

/// [`run`] after the person typed `typed` at the terminal, before the
/// probe starts. The terminal echoes it back, which tells the test that
/// the terminal holds it as input.
fn run_typed(other: Other, term: &str, wait: Duration, typed: &[u8]) -> Run {
    let (mut master, slave, _) = pair();
    master.write_all(typed).expect("typing");
    let mut echo = vec![0u8; typed.len()];
    master.read_exact(&mut echo).expect("the echo");
    assert_eq!(echo, typed);
    let player = play(master, other);
    let env = env(Some(term));
    let (tx, rx) = mpsc::channel();
    let tty = slave.try_clone().expect("dup");
    thread::spawn(move || {
        let start = now();
        let support = ask_terminal(&tty, &env, wait);
        tx.send((support, now().saturating_duration_since(start)))
    });
    let (support, took) = rx
        .recv_timeout(Duration::from_secs(30))
        .expect("the probe ends");
    let modes = tcgetattr(&slave).expect("tcgetattr").local_modes;
    let back = modes.contains(LocalModes::ICANON | LocalModes::ECHO);
    let left = unread(&slave);
    drop(slave);
    let written = player.join().expect("the terminal's thread");
    Run {
        support,
        written,
        back,
        left,
        took,
    }
}

/// The input waiting on `slave`, read without waiting for more.
fn unread(slave: &File) -> Vec<u8> {
    let mut mode = tcgetattr(slave).expect("tcgetattr");
    let saved = mode.clone();
    mode.make_raw();
    mode.special_codes[rustix::termios::SpecialCodeIndex::VMIN] = 0;
    mode.special_codes[rustix::termios::SpecialCodeIndex::VTIME] = 0;
    rustix::termios::tcsetattr(slave, rustix::termios::OptionalActions::Now, &mode)
        .expect("tcsetattr");
    let mut left = Vec::new();
    let mut buf = [0u8; 256];
    let mut reader = slave;
    while let Ok(n @ 1..) = reader.read(&mut buf) {
        left.extend_from_slice(&buf[..n]);
    }
    rustix::termios::tcsetattr(slave, rustix::termios::OptionalActions::Now, &saved)
        .expect("tcsetattr");
    left
}

fn batch(queries: &[u8]) -> Vec<u8> {
    [queries, DA1].concat()
}

// vtium names itself in its answer to XTVERSION, so one batch settles the
// level: native, with color, the curly underline and its color. No DCS
// string is sent.
#[test]
fn a_vtium_console_is_native_after_one_batch() {
    let run = run(Other::Vtium, "xterm-vtium", WAIT);
    assert_eq!(
        run.support,
        Support {
            level: Level::Native,
            color: true,
            curly: true,
            underline_color: true,
        }
    );
    assert_eq!(run.written, batch(XTVERSION));
    assert!(run.back, "the terminal's mode is back");
    assert_eq!(run.left, b"");
}

// A terminal whose XTVERSION answer names another terminal parses DCS
// strings, so a second batch asks XTGETTCAP for the curly underline and
// its color, and ends with DA1 too. The terminal has Smulx and not Setulc,
// and DA1's 22 says it has color.
#[test]
fn another_terminal_that_answers_xtversion_is_asked_xtgettcap_in_a_second_batch() {
    let run = run(Other::Xterm, "xterm", WAIT);
    assert_eq!(
        run.support,
        Support {
            level: Level::Partial,
            color: true,
            curly: true,
            underline_color: false,
        }
    );
    assert_eq!(
        run.written,
        [batch(XTVERSION), batch(UNDERLINES)].concat(),
        "two batches, each ending with DA1"
    );
    assert_eq!(UNDERLINES, b"\x1bP+q536d756c78;536574756c63\x1b\\");
    assert!(run.back);
    assert_eq!(run.left, b"");
}

// A terminal that does not answer XTVERSION may not parse DCS strings, so
// it never gets one. Its DA1 answer has no 22, and a monochrome TERM says
// the same, so it is partial without color.
#[test]
fn a_terminal_that_does_not_answer_xtversion_gets_no_dcs_string() {
    let run = run(Other::Vt100, "vt100", WAIT);
    assert_eq!(
        run.support,
        Support {
            level: Level::Partial,
            color: false,
            curly: false,
            underline_color: false,
        }
    );
    assert_eq!(run.written, batch(XTVERSION));
    assert!(!run.written.contains(&0x90) && !run.written.windows(2).any(|w| w == b"\x1bP"));
    assert!(run.back);
}

// A terminal that answers nothing ends the probe when the wait runs out,
// and the level then comes from TERM alone: partial, with color, since
// xterm-256color names a color terminal.
#[test]
fn a_silent_terminal_ends_the_wait_and_takes_its_level_from_term() {
    let run = run(Other::Silent, "xterm-256color", Duration::from_millis(300));
    assert_eq!(
        run.support,
        Support {
            level: Level::Partial,
            color: true,
            curly: false,
            underline_color: false,
        }
    );
    assert_eq!(run.written, batch(XTVERSION));
    assert!(run.back);
}

// The whole probe waits at most one second: a terminal that answers
// XTVERSION but never DA1 uses the whole wait in the first batch, so no
// second batch follows, and the probe ends with the level from TERM.
#[test]
fn a_terminal_that_never_answers_da1_gets_one_batch() {
    assert_eq!(WAIT, Duration::from_secs(1));
    let run = run(Other::NoDa1, "xterm", WAIT);
    assert_eq!(run.support.level, Level::Partial);
    assert!(!run.support.curly);
    assert_eq!(run.written, batch(XTVERSION), "no second batch");
}

// One deadline covers both batches. The terminal answers the first batch
// after 800 ms of a wait of two seconds, which leaves time for a second
// batch, and never answers that one: the probe ends when the first wait
// ends, not a whole wait after the second batch began.
//
// The test measures time, since the wait is what it checks. A wait of two
// seconds and a link of 800 ms let the second batch go out with time to
// spare, and keep 500 ms between the bound and the end of the wait, for a
// loaded machine. A second batch with a wait of its own would end 800 ms
// after the wait, past the bound however fast the machine is.
#[test]
fn both_batches_end_within_the_one_wait() {
    let wait = Duration::from_secs(2);
    let run = run(Other::Late(Duration::from_millis(800)), "xterm", wait);
    assert_eq!(
        run.written,
        [batch(XTVERSION), batch(UNDERLINES)].concat(),
        "the second batch goes out"
    );
    let bound = wait + Duration::from_millis(500);
    assert!(run.took < bound, "the probe took {:?}", run.took);
    assert_eq!(
        run.support,
        Support {
            level: Level::Partial,
            color: true,
            curly: false,
            underline_color: false,
        }
    );
    assert!(run.back);
}

// A first batch whose round trip is longer than the time left gets no
// second batch: its replies would come after the wait, once the mode is
// back, and reach the shell. The terminal answers the first batch after
// 600 ms of the one second, so the probe asks no more, and takes the level
// from the first batch's answers and TERM.
#[test]
fn a_slow_round_trip_leaves_no_second_batch() {
    let run = run(Other::Late(Duration::from_millis(600)), "xterm", WAIT);
    assert_eq!(run.written, batch(XTVERSION), "no second batch");
    assert_eq!(
        run.support,
        Support {
            level: Level::Partial,
            color: true,
            curly: false,
            underline_color: false,
        }
    );
    assert!(run.back);
    assert_eq!(run.left, b"");
}

// Keys typed before the probe starts are the shell's, such as the rest of
// a pasted line: the probe finds them waiting, asks the terminal nothing,
// takes the level from TERM, partial with color for xterm-vtium, and
// leaves the keys for the shell.
#[test]
fn keys_typed_before_the_probe_are_kept_for_the_shell() {
    let run = run_typed(Other::Vtium, "xterm-vtium", WAIT, b"ls");
    assert_eq!(run.written, b"", "no query");
    assert_eq!(
        run.support,
        Support {
            level: Level::Partial,
            color: true,
            curly: false,
            underline_color: false,
        }
    );
    assert!(run.back);
    assert_eq!(run.left, b"ls");
}

/// The signals the probe holds while the terminal is raw.
const HELD: [Signal; 5] = [
    Signal::SIGTERM,
    Signal::SIGHUP,
    Signal::SIGINT,
    Signal::SIGQUIT,
    Signal::SIGTSTP,
];

fn mask() -> SigSet {
    SigSet::thread_get_mask().expect("the thread's signal mask")
}

// While the terminal is raw, the signals that end or stop the process are
// held, so the mode always comes back before one acts. The thread's mask
// before, which holds SIGUSR1 here, comes back after the raw mode, after a
// whole probe, and after a file that is no terminal refuses the mode.
#[test]
fn the_signal_mask_comes_back_after_the_probe() {
    SigSet::from(Signal::SIGUSR1)
        .thread_block()
        .expect("SIGUSR1 held");
    let before = mask();
    let (master, slave, _) = pair();
    let raw = Raw::new(&slave).expect("the raw mode");
    let during = mask();
    for signal in HELD {
        assert!(during.contains(signal), "{signal:?} is held");
    }
    assert!(during.contains(Signal::SIGUSR1));
    drop(raw);
    assert_eq!(mask(), before, "after the raw mode");
    let player = play(master, Other::Vtium);
    let support = ask_terminal(&slave, &env(Some("xterm-vtium")), WAIT);
    drop(slave);
    player.join().expect("the terminal's thread");
    assert_eq!(support.level, Level::Native);
    assert_eq!(mask(), before, "after a probe");
    let null = File::open("/dev/null").expect("/dev/null");
    assert!(Raw::new(&null).is_err(), "/dev/null is no terminal");
    assert_eq!(mask(), before, "after the mode was refused");
}

// Keys typed once the probe has begun are dropped: those before DA1's
// reply as the probe reads them, and those after it when the probe puts
// the mode back, so nothing reaches the shell's prompt, as each batch of
// `look use` drops them.
#[test]
fn keys_typed_during_the_probe_are_dropped() {
    let run = run(Other::Typing, "xterm-vtium", WAIT);
    assert_eq!(run.support.level, Level::Native);
    assert!(run.back);
    assert_eq!(run.left, b"");
}

// With NO_COLOR set, a vtium console stays native and keeps the curly
// underline, and color is off, the underline's color included.
#[test]
fn no_color_keeps_the_level_and_turns_color_off() {
    let (master, slave, _) = pair();
    let player = play(master, Other::Vtium);
    let env = Env::from_fn(&|name| match name {
        "TERM" => Some("xterm-vtium".into()),
        "NO_COLOR" => Some("1".into()),
        _ => None,
    });
    let support = ask_terminal(&slave, &env, WAIT);
    drop(slave);
    player.join().expect("the terminal's thread");
    assert_eq!(
        support,
        Support {
            level: Level::Native,
            color: false,
            curly: true,
            underline_color: false,
        }
    );
}

// With NO_COLOR set, a terminal other than vtium stays partial, and color
// is off, the underline's color included, though DA1 says color.
#[test]
fn no_color_turns_color_off_on_another_terminal() {
    let (master, slave, _) = pair();
    let player = play(master, Other::Xterm);
    let env = Env::from_fn(&|name| match name {
        "TERM" => Some("xterm".into()),
        "NO_COLOR" => Some("1".into()),
        _ => None,
    });
    let support = ask_terminal(&slave, &env, WAIT);
    drop(slave);
    player.join().expect("the terminal's thread");
    assert_eq!(
        support,
        Support {
            level: Level::Partial,
            color: false,
            curly: true,
            underline_color: false,
        }
    );
}

// Output that goes to a pipe gets no probe and the bare level, whatever
// the terminal is.
#[test]
fn no_probe_when_the_output_is_not_a_terminal() {
    let (master, slave, path) = pair();
    let player = play(master, Other::Vtium);
    let (reader, writer) = std::io::pipe().expect("a pipe");
    let support = probe_at(writer.as_fd(), Path::new(&path), &env(Some("xterm")), WAIT);
    drop((slave, reader, writer));
    assert_eq!(support.level, Level::Bare);
    assert_eq!(player.join().expect("the terminal's thread"), b"");
}

// Output to a terminal that is not this process's controlling terminal
// gets no probe either, since the probe would ask another terminal than
// the one the output goes to.
#[test]
fn no_probe_when_the_output_is_not_the_controlling_terminal() {
    let (master, slave, path) = pair();
    let player = play(master, Other::Vtium);
    let support = probe_at(slave.as_fd(), Path::new(&path), &env(Some("xterm")), WAIT);
    drop(slave);
    assert_eq!(support.level, Level::Bare);
    assert_eq!(player.join().expect("the terminal's thread"), b"");
}

/// The child the session tests start: it probes with standard input, the
/// pty, as the stream the output goes to, and prints the level it found.
#[test]
#[ignore = "the child process of the session tests, which give it a controlling terminal"]
fn child() {
    let support = probe_at(
        std::io::stdin().as_fd(),
        Path::new("/dev/tty"),
        &Env::current(),
        WAIT,
    );
    println!("support: {support:?}");
}

/// How the child is started on the pty.
#[derive(Clone, Copy)]
enum Job {
    /// As the pty's foreground process group.
    Foreground,
    /// As a background job of a shell with job control.
    Background,
}

/// Runs the child in a session whose controlling terminal is a pty that
/// `other` plays, with `TERM` set to `term`, as `job`: the level the child
/// printed and every byte that reached the terminal.
fn in_session(term: Option<&str>, other: Other, job: Job) -> (String, Vec<u8>) {
    let (master, slave, _) = pair();
    let player = play(master, other);
    let exe = std::env::current_exe().expect("the test binary");
    let mut command = Command::new("setsid");
    command.arg("--ctty");
    if matches!(job, Job::Background) {
        // The shell kills the child if a stop leaves it behind, so the
        // test ends either way.
        command.args([
            "bash",
            "-c",
            "exec 2>/dev/null; set -m; \"$0\" \"$@\" & pid=$!; wait $pid; kill -KILL $pid",
        ]);
    }
    command
        .arg(&exe)
        .args([
            "child",
            "--exact",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env_remove("NO_COLOR")
        .env_remove("COLORTERM");
    match term {
        Some(term) => command.env("TERM", term),
        None => command.env_remove("TERM"),
    };
    let child = command
        .stdin(Stdio::from(slave))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("setsid runs");
    // the command holds the slave given to the child: dropped, the child
    // holds the last one, and the terminal's thread ends when it exits
    drop(command);
    let out = ended(child);
    let written = player.join().expect("the terminal's thread");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let line = stdout
        .lines()
        // libtest prints the test's name on the line before the child's own
        .find_map(|l| l.split_once("support: ").map(|(_, level)| level))
        .unwrap_or_else(|| {
            panic!(
                "the child printed no level: {stdout} {}",
                String::from_utf8_lossy(&out.stderr)
            )
        })
        .to_owned();
    (line, written)
}

/// The child's output once it ends. The bound only keeps a child that a
/// stop or a broken probe leaves behind from hanging the test.
fn ended(child: std::process::Child) -> Output {
    let pid = rustix::process::Pid::from_child(&child);
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || tx.send(child.wait_with_output()));
    match rx.recv_timeout(Duration::from_secs(30)) {
        Ok(out) => out.expect("the child's output"),
        Err(_) => {
            let _ = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
            panic!("the child did not end");
        }
    }
}

fn shown(support: Support) -> String {
    format!("{support:?}")
}

// In the foreground of its controlling terminal, with the output on that
// terminal, the child probes, and vtium's answer makes the level native.
#[test]
fn a_foreground_process_probes_its_controlling_terminal() {
    let (level, written) = in_session(Some("xterm-vtium"), Other::Vtium, Job::Foreground);
    assert_eq!(
        level,
        shown(Support {
            level: Level::Native,
            color: true,
            curly: true,
            underline_color: true,
        })
    );
    assert_eq!(written, batch(XTVERSION));
}

// A background job may not set the terminal's mode or read from it, so it
// gets no probe and the bare level, and nothing reaches the terminal.
#[test]
fn a_background_job_gets_no_probe() {
    let (level, written) = in_session(Some("xterm-vtium"), Other::Vtium, Job::Background);
    assert_eq!(level, shown(Support::BARE));
    assert_eq!(written, b"");
}

// A TERM that is unset or dumb names no terminal to style for: bare, and
// nothing is sent.
#[test]
fn an_unset_or_dumb_term_is_bare_without_a_probe() {
    for term in [None, Some("dumb"), Some("")] {
        let (level, written) = in_session(term, Other::Vtium, Job::Foreground);
        assert_eq!(level, shown(Support::BARE), "{term:?}");
        assert_eq!(written, b"", "{term:?}");
    }
}

// The kernel's own console answers neither XTVERSION nor XTGETTCAP, so a
// TERM of linux gives partial from TERM, with color, and sends nothing.
#[test]
fn the_kernel_console_is_partial_from_term_without_a_probe() {
    for term in ["linux", "linux-16color"] {
        let (level, written) = in_session(Some(term), Other::Vtium, Job::Foreground);
        assert_eq!(
            level,
            shown(Support {
                level: Level::Partial,
                color: true,
                curly: false,
                underline_color: false,
            }),
            "{term}"
        );
        assert_eq!(written, b"", "{term}");
    }
}
