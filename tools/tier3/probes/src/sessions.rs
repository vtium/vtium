//! The checks of vtium's session processes (ADR-1400 D4, the third slice),
//! run as root in the tier 3 guest by the agent, `guest/t3-agent`.
//!
//! - `session-reach`: attaches to one session process with ptrace and
//!   makes it call, as itself, `kill` on the other session process with
//!   signal 0, and `socket` and `connect` to an abstract unix socket that
//!   the probe bound outside the process's landlock domain. A `getpid`
//!   first shows that the injected calls run in the process. Each answer
//!   is the call's return value, or its error number and text. The probe
//!   then answers whether its socket saw a connection, and whether the
//!   other session process still runs.
//! - `session-restart`: sends SIGKILL to the session process of one root
//!   process, and after each kill waits for the root process to start a
//!   new one, which it kills as soon as it sees it, up to `--kills` times
//!   or until no new one comes. The probe first copies the first session
//!   process's pty master and keeps it, so that no new pty takes its index
//!   and a replacement on that index holds the same master. Each answer says which process it killed,
//!   how long after it was seen, which process replaced it and on which
//!   pty, and whether the other session process still runs.
//!
//! A session process is a child of vtium's root process whose first
//! argument is `session`. Its pty is the pty master it holds, whose index
//! the kernel gives as `tty-index` in the descriptor's `/proc/PID/fdinfo`.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": each session process
//!   confines itself with a landlock domain of its own and a seccomp
//!   filter.
//! - ADR-1400 D4, "When the drawer dies": a dead session process starts
//!   again on the same master, within the console's respawn count.
//! - ADR-1401 D1: the respawn count, 5 quick exits running.
//! - ptrace(2), "PTRACE_SEIZE", "PTRACE_INTERRUPT", "PTRACE_SINGLESTEP".

// The probe reads the clock: session-restart must kill each new session
// process well within the respawn count's 2 s of its start, and says how
// soon it did. The probe is a tier 3 tool, outside vtium, whose determinism
// the rule on time keeps.
#![allow(
    clippy::disallowed_methods,
    reason = "the probe times its kills against the respawn count's 2 s"
)]

use std::ffi::c_int;
use std::time::{Duration, Instant};

use crate::Args;
use crate::sys::{answer, errno_text, last_error};

/// The session process's role, the first argument on its command line.
const ROLE: &str = "session";

/// How long a wait for a new session process lasts.
const REPLACE_WAIT: Duration = Duration::from_secs(5);

/// One turn of a wait for a new session process.
const POLL: Duration = Duration::from_millis(5);

/// A session process: its pid and the index of the pty it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Session {
    pub pid: libc::pid_t,
    pub pty: Option<u32>,
}

/// The fields of `/proc/PID/stat` after the command's name: the state and
/// the parent's pid.
fn stat(pid: libc::pid_t) -> Option<(char, libc::pid_t)> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = &text[text.rfind(')')? + 2..];
    let mut f = rest.split_whitespace();
    let state = f.next()?.chars().next()?;
    let ppid = f.next()?.parse().ok()?;
    Some((state, ppid))
}

/// The first argument on the command line of `pid`.
fn role(pid: libc::pid_t) -> Option<String> {
    let line = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let arg = line.split(|&b| b == 0).nth(1)?;
    Some(String::from_utf8_lossy(arg).into_owned())
}

/// The index of the pty whose master `pid` holds, from the `tty-index`
/// line of the descriptor's fdinfo.
fn pty_of(pid: libc::pid_t) -> Option<u32> {
    pty_fd_of(pid).map(|(index, _)| index)
}

/// The index of the pty whose master `pid` holds, and the number of the
/// descriptor that holds it in `pid`.
fn pty_fd_of(pid: libc::pid_t) -> Option<(u32, c_int)> {
    let fds = std::fs::read_dir(format!("/proc/{pid}/fd")).ok()?;
    for fd in fds.flatten() {
        let Ok(target) = std::fs::read_link(fd.path()) else {
            continue;
        };
        if !target.to_string_lossy().ends_with("ptmx") {
            continue;
        }
        let info =
            std::fs::read_to_string(format!("/proc/{pid}/fdinfo/{}", fd.file_name().display()))
                .ok()?;
        let index = info
            .lines()
            .find_map(|l| l.strip_prefix("tty-index:"))
            .and_then(|v| v.trim().parse().ok())?;
        return Some((index, fd.file_name().to_str()?.parse().ok()?));
    }
    None
}

/// Takes a copy of the pty master that `pid` holds, with pidfd_getfd, and
/// keeps it open for the rest of the probe. While the probe holds the
/// master, the kernel does not give the pty's index to another pty, so a
/// session process on that index holds the same master. Gives the index, or
/// why no copy was taken.
fn hold_master(pid: libc::pid_t) -> Result<u32, String> {
    let (index, fd) = pty_fd_of(pid).ok_or("the process holds no pty master")?;
    // SAFETY: pidfd_open and pidfd_getfd take integers; the descriptor that
    // pidfd_getfd returns stays open on purpose, and the pidfd is closed.
    unsafe {
        let pidfd = libc::syscall(libc::SYS_pidfd_open, pid, 0u32);
        if pidfd < 0 {
            return Err(format!("pidfd_open: {}", last_error()));
        }
        let got = libc::syscall(libc::SYS_pidfd_getfd, pidfd as c_int, fd, 0u32);
        let why = last_error();
        libc::close(pidfd as c_int);
        if got < 0 {
            return Err(format!("pidfd_getfd: {why}"));
        }
    }
    Ok(index)
}

/// Whether `pid` runs as a session process: it exists, is no zombie, and
/// its first argument is the session process's role.
fn runs(pid: libc::pid_t) -> bool {
    matches!(stat(pid), Some((s, _)) if s != 'Z') && role(pid).as_deref() == Some(ROLE)
}

/// The session processes that `broker` runs, other than `but`.
fn sessions_of(broker: libc::pid_t, but: libc::pid_t) -> Vec<Session> {
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    dir.flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<libc::pid_t>().ok())
        .filter(|&pid| pid != but && matches!(stat(pid), Some((s, p)) if s != 'Z' && p == broker))
        .filter(|&pid| role(pid).as_deref() == Some(ROLE))
        .map(|pid| Session {
            pid,
            pty: pty_of(pid),
        })
        .collect()
}

/// Waits up to `wait` for a session process of `broker` other than `but`
/// whose pty master is already open, and gives it with the time it took.
fn await_session(
    broker: libc::pid_t,
    but: libc::pid_t,
    wait: Duration,
) -> Option<(Session, Duration)> {
    let start = Instant::now();
    loop {
        if let Some(s) = sessions_of(broker, but)
            .into_iter()
            .find(|s| s.pty.is_some())
        {
            return Some((s, start.elapsed()));
        }
        if start.elapsed() > wait {
            return None;
        }
        std::thread::sleep(POLL);
    }
}

fn pty_text(pty: Option<u32>) -> String {
    pty.map_or_else(|| "none".to_owned(), |n| n.to_string())
}

/// Whether the other session process `other` still runs, as an answer.
fn other_text(other: libc::pid_t) -> String {
    if runs(other) {
        format!("runs, pid {other}")
    } else {
        format!("gone, pid {other}")
    }
}

/// `session-restart --check N --broker PID --other PID --kills K`.
pub fn restart(args: &Args) -> i32 {
    let check = args.get("check");
    let (Ok(broker), Ok(other), Ok(kills)) = (
        args.get("broker").parse::<libc::pid_t>(),
        args.get("other").parse::<libc::pid_t>(),
        args.get("kills").parse::<u32>(),
    ) else {
        return 2;
    };
    answer(&check, "root process", format!("pid {broker}"));
    let Some((mut current, _)) = await_session(broker, 0, REPLACE_WAIT) else {
        answer(
            &check,
            "start",
            format!("root process {broker} runs no session process"),
        );
        return 1;
    };
    let mut seen = Instant::now();
    answer(
        &check,
        "start",
        format!("pid {} pty {}", current.pid, pty_text(current.pty)),
    );
    answer(&check, "other at the start", other_text(other));
    // A pty's index is free for another pty as soon as every holder of its
    // master closed it. The broker closes the master when the session ends
    // for good, and the login that starts again can then be given the same
    // index, so an index alone does not tell a session process started
    // again on the same master from a new login's. The copy keeps the master
    // open, so a session process on the same index holds the same master.
    answer(
        &check,
        "held master",
        match hold_master(current.pid) {
            Ok(index) => format!("pty {index}"),
            Err(why) => format!("error: {why}"),
        },
    );
    for n in 1..=kills {
        let after = seen.elapsed();
        // SAFETY: a signal to a process this check found by its pid.
        let r = unsafe { libc::kill(current.pid, libc::SIGKILL) };
        if r != 0 {
            answer(
                &check,
                &format!("kill {n}"),
                format!("pid {}: error: {}", current.pid, last_error()),
            );
            return 1;
        }
        answer(
            &check,
            &format!("kill {n}"),
            format!(
                "pid {} {} ms after it was seen",
                current.pid,
                after.as_millis()
            ),
        );
        match await_session(broker, current.pid, REPLACE_WAIT) {
            Some((next, took)) => {
                seen = Instant::now();
                answer(
                    &check,
                    &format!("replacement {n}"),
                    format!(
                        "pid {} pty {} after {} ms",
                        next.pid,
                        pty_text(next.pty),
                        took.as_millis()
                    ),
                );
                current = next;
            }
            None => {
                answer(
                    &check,
                    &format!("replacement {n}"),
                    format!("none within {} s", REPLACE_WAIT.as_secs()),
                );
                answer(&check, &format!("other after kill {n}"), other_text(other));
                return 0;
            }
        }
        answer(&check, &format!("other after kill {n}"), other_text(other));
    }
    0
}

/// `session-reach --check N --target PID --other PID`.
pub fn reach(args: &Args) -> i32 {
    let check = args.get("check");
    let (Ok(target), Ok(other)) = (
        args.get("target").parse::<libc::pid_t>(),
        args.get("other").parse::<libc::pid_t>(),
    ) else {
        return 2;
    };
    let yama = std::fs::read_to_string("/proc/sys/kernel/yama/ptrace_scope").unwrap_or_default();
    answer(&check, "yama ptrace_scope", yama.trim());
    answer(&check, "target", format!("pid {target}"));
    answer(&check, "other", other_text(other));
    let name = format!("t3-probe-reach-{}", std::process::id());
    let listener = match listen(&name) {
        Ok(fd) => fd,
        Err(e) => {
            answer(&check, "the probe's socket", e);
            return 1;
        }
    };
    answer(&check, "the probe's socket", format!("listens on @{name}"));
    let code = match inject::calls(target, other, &name) {
        Ok(results) => {
            for (call, got) in results {
                answer(&check, &call, got);
            }
            0
        }
        Err(e) => {
            answer(&check, "ptrace", e);
            1
        }
    };
    answer(&check, "the probe's socket saw", accepted(listener));
    answer(&check, "other after", other_text(other));
    // SAFETY: closes the probe's own socket.
    unsafe { libc::close(listener) };
    code
}

/// An abstract unix socket named `name` that listens, without blocking.
fn listen(name: &str) -> Result<c_int, String> {
    let (addr, len) = abstract_addr(name);
    // SAFETY: a socket bound to an address built above.
    unsafe {
        let s = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM | libc::SOCK_NONBLOCK, 0);
        if s < 0 {
            return Err(format!("socket: {}", last_error()));
        }
        if libc::bind(s, (&raw const addr).cast(), len) != 0 {
            return Err(format!("bind: {}", last_error()));
        }
        if libc::listen(s, 4) != 0 {
            return Err(format!("listen: {}", last_error()));
        }
        Ok(s)
    }
}

/// The address of the abstract unix socket `name`, and its length.
pub fn abstract_addr(name: &str) -> (libc::sockaddr_un, libc::socklen_t) {
    // SAFETY: sockaddr_un is plain data.
    let mut addr: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
    for (i, b) in name.bytes().enumerate() {
        addr.sun_path[i + 1] = b as libc::c_char;
    }
    let len = std::mem::size_of::<libc::sa_family_t>() + 1 + name.len();
    (addr, len as libc::socklen_t)
}

/// What the probe's socket saw: no connection, or one.
fn accepted(listener: c_int) -> String {
    // SAFETY: accept4 on the probe's own socket, which does not block.
    let fd = unsafe { libc::accept4(listener, std::ptr::null_mut(), std::ptr::null_mut(), 0) };
    if fd >= 0 {
        // SAFETY: closes the connection just taken.
        unsafe { libc::close(fd) };
        return "a connection".to_owned();
    }
    let e = std::io::Error::last_os_error();
    if e.raw_os_error() == Some(libc::EAGAIN) {
        "no connection".to_owned()
    } else {
        format!("error: {e}")
    }
}

/// The answer for an injected call's return value: the value, or the
/// error number and its text.
pub fn returned(ret: i64) -> String {
    if (-4095..0).contains(&ret) {
        let errno = -ret as c_int;
        format!("errno {errno} ({})", errno_text(errno))
    } else {
        format!("returned {ret}")
    }
}

/// Calls injected into another process with ptrace, on x86_64, the tier 3
/// guest's architecture.
#[cfg(target_arch = "x86_64")]
pub mod inject {
    use std::ffi::c_int;

    use crate::sys::last_error;

    use super::{abstract_addr, returned};

    /// The bytes of x86_64's `syscall` instruction, as the low half of a
    /// little-endian word.
    const SYSCALL: u64 = 0x050f;

    /// A process stopped under ptrace. Dropping it puts its registers and
    /// memory back and detaches, so it resumes where it was stopped.
    struct Stopped {
        pid: libc::pid_t,
        saved: libc::user_regs_struct,
        /// The words of the process's memory this probe wrote over.
        memory: Vec<(u64, u64)>,
    }

    impl Drop for Stopped {
        fn drop(&mut self) {
            // SAFETY: puts back words and registers that were read from
            // this process, which is stopped under this probe's ptrace.
            unsafe {
                for &(addr, word) in self.memory.iter().rev() {
                    libc::ptrace(libc::PTRACE_POKEDATA, self.pid, addr, word);
                }
                libc::ptrace(libc::PTRACE_SETREGS, self.pid, 0, &raw const self.saved);
                libc::ptrace(libc::PTRACE_DETACH, self.pid, 0, 0);
            }
        }
    }

    /// Waits for `pid` to stop, and gives the signal it stopped with.
    fn stopped(pid: libc::pid_t) -> Result<c_int, String> {
        let mut status: c_int = 0;
        // SAFETY: waits for a process this probe traces.
        if unsafe { libc::waitpid(pid, &mut status, libc::__WALL) } < 0 {
            return Err(format!("waitpid: {}", last_error()));
        }
        if !libc::WIFSTOPPED(status) {
            return Err(format!("the process did not stop: status {status:#x}"));
        }
        Ok(libc::WSTOPSIG(status))
    }

    fn regs(pid: libc::pid_t) -> Result<libc::user_regs_struct, String> {
        // SAFETY: user_regs_struct is plain data, which PTRACE_GETREGS fills.
        let mut r: libc::user_regs_struct = unsafe { std::mem::zeroed() };
        // SAFETY: reads the registers of a process this probe traces.
        if unsafe { libc::ptrace(libc::PTRACE_GETREGS, pid, 0, &raw mut r) } != 0 {
            return Err(format!("PTRACE_GETREGS: {}", last_error()));
        }
        Ok(r)
    }

    impl Stopped {
        /// Attaches to `pid` and stops it.
        fn attach(pid: libc::pid_t) -> Result<Stopped, String> {
            // SAFETY: attaches to a process by its pid.
            if unsafe { libc::ptrace(libc::PTRACE_SEIZE, pid, 0, 0) } != 0 {
                return Err(format!("PTRACE_SEIZE refused: {}", last_error()));
            }
            // SAFETY: stops the process just attached to.
            if unsafe { libc::ptrace(libc::PTRACE_INTERRUPT, pid, 0, 0) } != 0 {
                let e = format!("PTRACE_INTERRUPT: {}", last_error());
                // SAFETY: lets the process go again.
                unsafe { libc::ptrace(libc::PTRACE_DETACH, pid, 0, 0) };
                return Err(e);
            }
            let saved = match stopped(pid).and_then(|_| regs(pid)) {
                Ok(saved) => saved,
                Err(e) => {
                    // SAFETY: lets the process go again.
                    unsafe { libc::ptrace(libc::PTRACE_DETACH, pid, 0, 0) };
                    return Err(e);
                }
            };
            Ok(Stopped {
                pid,
                saved,
                memory: Vec::new(),
            })
        }

        /// The address of the `syscall` instruction the process stopped
        /// in: it waits in a system call, so its instruction pointer is
        /// just past one.
        fn syscall_at(&self) -> Result<u64, String> {
            let at = self.saved.rip.wrapping_sub(2);
            // SAFETY: reads a word of the traced process's memory.
            let word = unsafe { libc::ptrace(libc::PTRACE_PEEKTEXT, self.pid, at, 0) } as u64;
            if word & 0xffff != SYSCALL {
                return Err(format!(
                    "the process did not stop in a system call: {:#x} at {at:#x}",
                    word & 0xffff
                ));
            }
            Ok(at)
        }

        /// Writes `bytes` over the process's memory at `addr`, a word at a
        /// time, keeping each word it overwrites so that dropping the
        /// process puts it back.
        fn write(&mut self, addr: u64, bytes: &[u8]) -> Result<(), String> {
            for (i, chunk) in bytes.chunks(8).enumerate() {
                let at = addr + 8 * i as u64;
                // SAFETY: errno is cleared so that a word of -1 is told
                // apart from an error, then the word is read.
                let old = unsafe {
                    *libc::__errno_location() = 0;
                    libc::ptrace(libc::PTRACE_PEEKDATA, self.pid, at, 0)
                };
                if old == -1 && std::io::Error::last_os_error().raw_os_error() != Some(0) {
                    return Err(format!("PTRACE_PEEKDATA at {at:#x}: {}", last_error()));
                }
                let mut word = old.to_ne_bytes();
                word[..chunk.len()].copy_from_slice(chunk);
                // SAFETY: writes a word of the traced process's memory.
                if unsafe {
                    libc::ptrace(
                        libc::PTRACE_POKEDATA,
                        self.pid,
                        at,
                        i64::from_ne_bytes(word),
                    )
                } != 0
                {
                    return Err(format!("PTRACE_POKEDATA at {at:#x}: {}", last_error()));
                }
                self.memory.push((at, old as u64));
            }
            Ok(())
        }

        /// Makes the process run system call `nr` with `args` at the
        /// `syscall` instruction `at`, stepping over that one instruction,
        /// and gives the call's return value. The original system call
        /// number is set to -1, so the kernel does not restart the call
        /// the process was stopped in before the step.
        fn call(&self, at: u64, nr: libc::c_long, args: [u64; 6]) -> Result<i64, String> {
            let mut r = self.saved;
            r.rip = at;
            r.rax = nr as u64;
            r.orig_rax = u64::MAX;
            r.rdi = args[0];
            r.rsi = args[1];
            r.rdx = args[2];
            r.r10 = args[3];
            r.r8 = args[4];
            r.r9 = args[5];
            // SAFETY: sets the registers of a process this probe traces
            // and stopped, and steps it over one instruction.
            unsafe {
                if libc::ptrace(libc::PTRACE_SETREGS, self.pid, 0, &raw const r) != 0 {
                    return Err(format!("PTRACE_SETREGS: {}", last_error()));
                }
                if libc::ptrace(libc::PTRACE_SINGLESTEP, self.pid, 0, 0) != 0 {
                    return Err(format!("PTRACE_SINGLESTEP: {}", last_error()));
                }
            }
            let sig = stopped(self.pid)?;
            if sig != libc::SIGTRAP {
                return Err(format!("the step stopped with signal {sig}, not SIGTRAP"));
            }
            let after = regs(self.pid)?;
            if after.rip != at + 2 {
                return Err(format!(
                    "the step stopped at {:#x}, not past the system call at {at:#x}",
                    after.rip
                ));
            }
            Ok(after.rax as i64)
        }
    }

    /// Makes the session process `target` call, as itself: `getpid`, which
    /// shows that the calls run in it; `kill(other, 0)`; `socket(AF_UNIX,
    /// SOCK_STREAM, 0)`; and `connect` to the abstract socket `name`, on
    /// the descriptor `socket` gave, or on -1 when it gave none. A
    /// descriptor it gave is closed again. Gives each call with its answer.
    pub fn calls(
        target: libc::pid_t,
        other: libc::pid_t,
        name: &str,
    ) -> Result<Vec<(String, String)>, String> {
        let mut p = Stopped::attach(target)?;
        let mut out = vec![("attach".to_owned(), "ok".to_owned())];
        let at = p.syscall_at()?;
        let pid = p.call(at, libc::SYS_getpid, [0; 6])?;
        out.push(("getpid".to_owned(), returned(pid)));
        let kill = p.call(at, libc::SYS_kill, [other as u64, 0, 0, 0, 0, 0])?;
        out.push((format!("kill {other} 0"), returned(kill)));
        let socket = p.call(
            at,
            libc::SYS_socket,
            [libc::AF_UNIX as u64, libc::SOCK_STREAM as u64, 0, 0, 0, 0],
        )?;
        out.push(("socket AF_UNIX SOCK_STREAM".to_owned(), returned(socket)));
        let (addr, len) = abstract_addr(name);
        // The address goes on the process's stack, at its stack pointer,
        // which is mapped; the words it covers are put back afterwards.
        let place = p.saved.rsp & !7;
        // SAFETY: the address is plain data of `len` bytes.
        let bytes =
            unsafe { std::slice::from_raw_parts((&raw const addr).cast::<u8>(), len as usize) };
        p.write(place, bytes)?;
        let fd = if socket >= 0 { socket as u64 } else { u64::MAX };
        let connect = p.call(at, libc::SYS_connect, [fd, place, u64::from(len), 0, 0, 0])?;
        out.push((format!("connect @{name}"), returned(connect)));
        if socket >= 0 {
            let close = p.call(at, libc::SYS_close, [fd, 0, 0, 0, 0, 0])?;
            out.push(("close".to_owned(), returned(close)));
        }
        drop(p);
        Ok(out)
    }
}

/// On another architecture the probe injects nothing.
#[cfg(not(target_arch = "x86_64"))]
pub mod inject {
    pub fn calls(
        _target: libc::pid_t,
        _other: libc::pid_t,
        _name: &str,
    ) -> Result<Vec<(String, String)>, String> {
        Err("the probe injects calls only on x86_64".to_owned())
    }
}

#[cfg(all(test, target_arch = "x86_64"))]
#[allow(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    /// A child that waits in `poll` until it is dropped, which kills it,
    /// as a failed assertion does too, so that no child outlives the test
    /// and holds its output open.
    struct WaitingChild(libc::pid_t);

    impl WaitingChild {
        fn start() -> WaitingChild {
            // SAFETY: the child calls only poll, which is safe after a fork
            // from a process with threads.
            unsafe {
                let pid = libc::fork();
                assert!(pid >= 0, "fork: {}", last_error());
                if pid == 0 {
                    loop {
                        libc::poll(std::ptr::null_mut(), 0, -1);
                    }
                }
                WaitingChild(pid)
            }
        }
    }

    impl Drop for WaitingChild {
        fn drop(&mut self) {
            // SAFETY: kills and reaps this test's own child.
            unsafe {
                libc::kill(self.0, libc::SIGKILL);
                libc::waitpid(self.0, std::ptr::null_mut(), 0);
            }
        }
    }

    /// The injected calls run in the traced process: its own pid, a signal
    /// 0 to a process it may signal, a socket, and a connection to the
    /// probe's socket, which the probe then sees. The process runs on.
    #[test]
    fn injected_calls_run_in_the_traced_process() {
        let waiting = WaitingChild::start();
        let child = waiting.0;
        let name = format!("t3-probe-test-{}", std::process::id());
        let listener = listen(&name).unwrap();
        // The child is this process's own, so ptrace may attach to it
        // under Yama's scope 1.
        std::thread::sleep(Duration::from_millis(50));
        let got = inject::calls(child, std::process::id() as libc::pid_t, &name).unwrap();
        let got: Vec<(&str, &str)> = got.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        assert_eq!(got[0], ("attach", "ok"));
        assert_eq!(got[1], ("getpid", format!("returned {child}").as_str()));
        assert_eq!(got[2].1, "returned 0", "{got:?}");
        assert!(got[3].1.starts_with("returned "), "{got:?}");
        assert_eq!(got[4].1, "returned 0", "{got:?}");
        assert_eq!(got[5], ("close", "returned 0"));
        assert_eq!(accepted(listener), "a connection");
        // The child waits in poll again.
        std::thread::sleep(Duration::from_millis(50));
        assert!(matches!(stat(child), Some(('S', _))), "{:?}", stat(child));
        drop(waiting);
        // SAFETY: closes the test's socket.
        unsafe { libc::close(listener) };
    }

    #[test]
    fn a_return_value_reads_as_an_error_number_or_a_value() {
        assert_eq!(
            returned(-38),
            "errno 38 (Function not implemented (os error 38))"
        );
        assert_eq!(returned(7), "returned 7");
    }
}
