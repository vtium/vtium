//! The session process: the role of vtium's binary that the root process
//! starts for one console's session, as the account `vtium-session`.
//!
//! The root process starts it as it starts the drawing process, so it runs
//! with no capabilities, with `NO_NEW_PRIVS`, in a session of its own, and
//! is killed when the root process dies. After the exec it makes itself
//! not dumpable, takes its socket from descriptor 3, and confines itself:
//! first a landlock domain of its own, which opens no file and scopes the
//! process's signals and abstract unix sockets to the domain, then a
//! seccomp filter that allows only the calls it makes. Only then does it
//! read its first message, the console's pty master, which the root
//! process sent before the drawing process held the socket's other end.
//!
//! It then runs its loop ([`serve`]): from the compositor's first
//! settings record on, it runs the console's terminal on the pty, and from
//! the compositor's first grid on, it writes each frame into a screen file
//! laid out for that grid and sends the frames and the program's
//! requests. Its first screen file waits for that grid, since the
//! compositor refuses a screen file for any other grid, and the pty's
//! grid can differ from the one the compositor set. A closed socket ends
//! it. Until the
//! first settings record it holds the pty master and reads nothing from
//! it, so a drawing process that still keeps every console's terminal
//! itself, and sends no record, never shares the pty with it.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": the session process's
//!   setup, its pty and its socket to the compositor.
//! - ADR-1400 D4, the notes of 2026-12-02: a closed socket ends the
//!   process, and a screen file for each grid.
//! - ADR-1400 D4, the later note of 2026-12-02 on a restarted session
//!   process: the first screen file waits for the compositor's grid.
//! - ADR-1400 D4, "The kernel floor": the scopes need landlock ABI 6.
//! - ADR-1400 D4, the answer of 2026-11-30 on the order of confinement:
//!   landlock, then seccomp.

use std::ffi::OsString;
use std::os::fd::OwnedFd;

use vtium_session_protocol::{Got, Link, ToSession};

use crate::broker::session_processes::SESSION;

mod serve;

/// When this process runs as a session process, which [`SESSION`] first
/// on its command line says, runs it and gives its exit status. Any other
/// run gives `None`.
pub fn role(args: &[OsString]) -> Option<u8> {
    if args.first().is_none_or(|a| a != SESSION) {
        return None;
    }
    Some(match run() {
        Ok(()) => 0,
        Err(e) => {
            log::error!(target: "session", "vtium's session process stops: {e}");
            1
        }
    })
}

/// The session process, from its start to its end.
pub fn run() -> Result<(), String> {
    rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)
        .map_err(|e| format!("it cannot make itself not dumpable: {e}"))?;
    let passed =
        vtium_platform::take_passed(1).map_err(|e| format!("it cannot take its socket: {e}"))?;
    let link = passed
        .into_iter()
        .next()
        .ok_or("the root process passed no socket on descriptor 3")
        .and_then(|fd| Link::passed(fd).map_err(|_| "descriptor 3 is not its socket"))?;
    confine()?;
    let master = first_pty(&link)?;
    serve::serve(link, master, crate::clock())
}

/// Confines the process: its landlock domain, then its seccomp filter.
pub fn confine() -> Result<(), String> {
    domain()?;
    filter()
}

/// Enters a landlock domain of the process's own, which opens no file,
/// binds and connects no TCP socket, and is scoped, so the process
/// signals no process outside it and connects to no abstract unix socket
/// bound outside it. A kernel below vtium's floor has no scopes, so the
/// process refuses to run there rather than run without them.
pub fn domain() -> Result<(), String> {
    let abi = vtium_platform::landlock::abi();
    if !vtium_platform::landlock::at_floor(&abi) {
        return Err(format!(
            "the kernel reports {}, below landlock ABI {}, whose scopes a session process needs",
            match &abi {
                Ok(v) => format!("landlock ABI {v}"),
                Err(e) => format!("no landlock ABI ({e})"),
            },
            vtium_platform::landlock::FLOOR_ABI
        ));
    }
    match vtium_sandbox::enter(vtium_sandbox::Handled::All) {
        Ok(None) => Ok(()),
        Ok(Some(_)) => Err("the kernel did not enforce its landlock domain".to_owned()),
        Err(e) => Err(format!("it cannot enter its landlock domain: {e}")),
    }
}

/// Installs the seccomp filter: the calls the process makes, and `ENOSYS`
/// for every other.
#[cfg(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    target_arch = "riscv64"
))]
pub fn filter() -> Result<(), String> {
    let program =
        seccomp::program().map_err(|e| format!("it cannot build its seccomp filter: {e}"))?;
    seccompiler::apply_filter_all_threads(&program)
        .map_err(|e| format!("it cannot install its seccomp filter: {e}"))
}

/// Where seccompiler builds no filter, as on 32-bit ARM, a session
/// process refuses to run rather than run without one.
#[cfg(not(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    target_arch = "riscv64"
)))]
pub fn filter() -> Result<(), String> {
    Err("vtium builds no seccomp filter for a session process on this architecture".to_owned())
}

/// The session process's seccomp filter.
#[cfg(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    target_arch = "riscv64"
))]
mod seccomp {
    use std::collections::BTreeMap;

    use seccompiler::{
        BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
        SeccompRule, TargetArch,
    };

    #[cfg(target_arch = "x86_64")]
    const ARCH: TargetArch = TargetArch::x86_64;
    #[cfg(target_arch = "aarch64")]
    const ARCH: TargetArch = TargetArch::aarch64;
    #[cfg(target_arch = "riscv64")]
    const ARCH: TargetArch = TargetArch::riscv64;

    /// The calls a session process makes, allowed with any arguments:
    /// reading and writing descriptors, `pread` and `pwrite`, packets with
    /// descriptors, memory files and their seals, the waits on its socket,
    /// the memory calls of the Rust allocator, `fstat`, closing, exiting,
    /// signal masks and handlers, random bytes, the clocks, and the futex
    /// and scheduling calls of the standard library. Its loop adds the
    /// calls of calloop's poller: an epoll instance, which watches the
    /// socket and the pty and ends its wait at the session's next timer,
    /// and an eventfd, which wakes the poller. The poller would end its
    /// wait with a timerfd, and with none it bounds the epoll wait
    /// itself, so the timerfd's calls stay out. The image helper's host
    /// adds no call: it talks to the helper over the socket the compositor
    /// passed on, sending each request and its memory file of inline bytes
    /// and receiving each reply's memory file as packets with descriptors,
    /// checks a reply's file with `fstat` and its seals, reads it out of a
    /// read-only mapping or with `pread`, and polls the helper's socket to
    /// learn whether the helper hung up. `mmap`
    /// and `mprotect` are allowed without `PROT_EXEC`, and `ioctl` only to
    /// read and set the pty's size. Opening a file, making or connecting a
    /// socket, signalling a process, starting a program, tracing and
    /// mounting are left out, so the process can neither start an image
    /// helper nor stop one: vtium's root process does both.
    const ALLOWED: &[libc::c_long] = &[
        libc::SYS_read,
        libc::SYS_write,
        libc::SYS_readv,
        libc::SYS_writev,
        libc::SYS_pread64,
        libc::SYS_pwrite64,
        libc::SYS_pwritev,
        libc::SYS_lseek,
        libc::SYS_close,
        libc::SYS_ftruncate,
        libc::SYS_memfd_create,
        libc::SYS_fcntl,
        libc::SYS_sendmsg,
        libc::SYS_recvmsg,
        libc::SYS_ppoll,
        #[cfg(target_arch = "x86_64")]
        libc::SYS_poll,
        libc::SYS_munmap,
        libc::SYS_mremap,
        libc::SYS_madvise,
        libc::SYS_brk,
        libc::SYS_fstat,
        libc::SYS_newfstatat,
        libc::SYS_statx,
        libc::SYS_exit,
        libc::SYS_exit_group,
        libc::SYS_getpid,
        libc::SYS_gettid,
        libc::SYS_rt_sigprocmask,
        libc::SYS_rt_sigaction,
        libc::SYS_rt_sigreturn,
        libc::SYS_sigaltstack,
        libc::SYS_restart_syscall,
        libc::SYS_getrandom,
        libc::SYS_futex,
        libc::SYS_sched_yield,
        libc::SYS_clock_gettime,
        libc::SYS_clock_nanosleep,
        libc::SYS_epoll_create1,
        libc::SYS_epoll_ctl,
        libc::SYS_epoll_pwait,
        libc::SYS_eventfd2,
    ];

    /// The filter's program.
    pub fn program() -> Result<BpfProgram, String> {
        let fail = |e: &dyn std::fmt::Display| e.to_string();
        let no_exec = |arg: u8| {
            SeccompCondition::new(
                arg,
                SeccompCmpArgLen::Qword,
                SeccompCmpOp::MaskedEq(libc::PROT_EXEC as u64),
                0,
            )
            .and_then(|c| SeccompRule::new(vec![c]))
            .map_err(|e| fail(&e))
        };
        let mut rules: BTreeMap<i64, Vec<SeccompRule>> =
            ALLOWED.iter().map(|&call| (call, Vec::new())).collect();
        rules.insert(libc::SYS_mmap, vec![no_exec(2)?]);
        rules.insert(libc::SYS_mprotect, vec![no_exec(2)?]);
        // the pty's size: read at the start, set at each grid
        let ioctl = |request: u64| {
            SeccompCondition::new(1, SeccompCmpArgLen::Dword, SeccompCmpOp::Eq, request)
                .and_then(|c| SeccompRule::new(vec![c]))
                .map_err(|e| fail(&e))
        };
        rules.insert(
            libc::SYS_ioctl,
            vec![ioctl(libc::TIOCGWINSZ)?, ioctl(libc::TIOCSWINSZ)?],
        );
        let filter = SeccompFilter::new(
            rules,
            SeccompAction::Errno(libc::ENOSYS as u32),
            SeccompAction::Allow,
            ARCH,
        )
        .map_err(|e| fail(&e))?;
        filter
            .try_into()
            .map_err(|e: seccompiler::BackendError| fail(&e))
    }
}

/// Waits for the process's first message, the console's pty master, and
/// gives it. Any other first message ends the process.
fn first_pty(link: &Link) -> Result<OwnedFd, String> {
    loop {
        wait(link)?;
        match link.next_to_session() {
            Ok(Got::Message(Ok((ToSession::Pty, Some(master))))) => return Ok(master),
            Ok(Got::Nothing) => {}
            Ok(Got::Closed) => return Err("its socket closed before its pty came".to_owned()),
            Ok(Got::Message(other)) => {
                return Err(format!("its first message is not its pty: {other:?}"));
            }
            Err(e) => return Err(format!("it cannot read its socket: {e}")),
        }
    }
}

/// Waits until the socket has a message or closes.
fn wait(link: &Link) -> Result<(), String> {
    let mut fds = [rustix::event::PollFd::new(
        link,
        rustix::event::PollFlags::IN,
    )];
    match rustix::event::poll(&mut fds, None) {
        Ok(_) | Err(rustix::io::Errno::INTR) => Ok(()),
        Err(e) => Err(format!("it cannot wait on its socket: {e}")),
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]
pub(crate) mod tests {
    use std::os::fd::AsFd;
    use std::process::Command;

    use rustix::net::{AddressFamily, SocketAddrUnix, SocketType};
    use vtium_session_protocol::{
        BlinkText, ClusterWidth, Layout, Palette, Rgb, ScreenWriter, Settings, TextDirection,
    };

    use super::*;

    /// The variable that makes this test binary a stand-in.
    const STAND_IN: &str = "VTIUM_SESSION_STAND_IN";

    /// This test binary, run again to run only the ignored test `name`,
    /// with [`STAND_IN`] set to `value`.
    pub(crate) fn this_binary(
        name: &str,
        value: &str,
    ) -> (std::path::PathBuf, Vec<OsString>, (OsString, OsString)) {
        (
            std::env::current_exe().unwrap(),
            [
                "--exact",
                name,
                "--ignored",
                "--nocapture",
                "--test-threads=1",
                "-q",
            ]
            .map(OsString::from)
            .to_vec(),
            (STAND_IN.into(), value.into()),
        )
    }

    /// The settings record a stand-in compositor sends: vtium.conf's
    /// defaults, with a palette whose colors differ from each other.
    pub(crate) fn record() -> Settings {
        let mut palette = Palette::default();
        for (i, c) in palette.colors.iter_mut().enumerate() {
            let n = u8::try_from(i).unwrap();
            *c = Rgb {
                r: n,
                g: n.wrapping_mul(3),
                b: n.wrapping_mul(7),
            };
        }
        palette.fg = Rgb {
            r: 200,
            g: 200,
            b: 200,
        };
        Settings {
            scrollback_cap: 100,
            scrollback_lines: 100,
            scrollback_bytes: 1 << 20,
            scrollback_bytes_set: false,
            backspace_delete: true,
            blink: false,
            blink_text: BlinkText::Partial,
            font_ops: false,
            window_ops: false,
            display_ops: false,
            text_direction: TextDirection::Ltr,
            cluster_width: ClusterWidth::Double,
            sync_timeout_ms: 200,
            graphic_width: 1000,
            graphic_height: 1000,
            registers: 256,
            private_registers: true,
            smooth_scroll: false,
            palette,
            term: "vtium".to_owned(),
        }
    }

    /// The real session process, run by this test binary, which the
    /// broker's tests start in place of vtium's own binary.
    #[test]
    #[ignore = "a stand-in session process that the broker's tests start"]
    fn stand_in() {
        if std::env::var_os(STAND_IN).is_none() {
            return;
        }
        std::process::exit(match run() {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("the stand-in session process stops: {e}");
                1
            }
        });
    }

    /// An abstract unix socket that listens, named for this process.
    fn listener(name: &str) -> OwnedFd {
        let socket = rustix::net::socket(AddressFamily::UNIX, SocketType::STREAM, None).unwrap();
        let address = SocketAddrUnix::new_abstract_name(name.as_bytes()).unwrap();
        rustix::net::bind(&socket, &address).unwrap();
        rustix::net::listen(&socket, 1).unwrap();
        socket
    }

    /// The answers of a signal to `pid` and of a connection to the
    /// abstract socket `name`, as 0 or the error's number.
    fn reach(pid: rustix::process::Pid, name: &str) -> (i32, i32) {
        let signal =
            rustix::process::test_kill_process(pid).map_or_else(|e| e.raw_os_error(), |()| 0);
        let connect = rustix::net::socket(AddressFamily::UNIX, SocketType::STREAM, None)
            .and_then(|s| {
                let address = SocketAddrUnix::new_abstract_name(name.as_bytes())?;
                rustix::net::connect(&s, &address)
            })
            .map_or_else(|e| e.raw_os_error(), |()| 0);
        (signal, connect)
    }

    /// Runs this test binary's ignored test `name` with `value`, and gives
    /// its exit code and what it wrote to standard error.
    fn child(name: &str, value: &str) -> (Option<i32>, String) {
        let (path, args, (k, v)) = this_binary(name, value);
        let out = Command::new(path).args(args).env(k, v).output().unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    /// The probe inside a session process's domain: it reaches the
    /// process and the socket that [`STAND_IN`] names before it enters
    /// the domain, and neither after.
    #[test]
    #[ignore = "a probe that the domain's test starts"]
    fn probe_domain() {
        let Ok(value) = std::env::var(STAND_IN) else {
            return;
        };
        let (pid, name) = value.split_once('/').unwrap();
        let pid = rustix::process::Pid::from_raw(pid.parse().unwrap()).unwrap();
        let before = reach(pid, name);
        domain().unwrap();
        let after = reach(pid, name);
        eprintln!("before {before:?} after {after:?}");
        let eperm = libc::EPERM;
        std::process::exit(i32::from(!(before == (0, 0) && after == (eperm, eperm))));
    }

    // ADR-1400 D4, "The kernel floor" and check 8: a session process's
    // landlock domain is scoped, so it signals no process outside the
    // domain and connects to no abstract unix socket bound outside it,
    // though it reached both before it entered the domain.
    #[test]
    fn a_session_process_signals_and_connects_to_nothing_outside_its_domain() {
        if !vtium_platform::landlock::at_floor(&vtium_platform::landlock::abi()) {
            eprintln!("skipped: this kernel is below landlock ABI 6");
            return;
        }
        let name = format!("vtium-session-test-{}", std::process::id());
        let _socket = listener(&name);
        let value = format!("{}/{name}", std::process::id());
        let (code, err) = child("session_process::tests::probe_domain", &value);
        assert_eq!(code, Some(0), "{err}");
    }

    /// The probe under a session process's filter: it makes and seals a
    /// memory file, makes its loop, reads and sets its pty's size, and
    /// every call outside the filter answers `ENOSYS`, another `ioctl` on
    /// the pty among them.
    #[test]
    #[ignore = "a probe that the filter's test starts"]
    fn probe_filter() {
        if std::env::var_os(STAND_IN).is_none() {
            return;
        }
        let master =
            rustix::pty::openpt(rustix::pty::OpenptFlags::RDWR | rustix::pty::OpenptFlags::NOCTTY)
                .unwrap();
        filter().unwrap();
        let screen = ScreenWriter::new(Layout { cols: 80, rows: 24 });
        let event_loop = vtium_platform::calloop::EventLoop::<()>::try_new().map(drop);
        let size = vtium_platform::pty::Size {
            cols: 80,
            rows: 24,
            cell_width: 8,
            cell_height: 16,
        };
        let resize = vtium_platform::pty::set_size(master.as_fd(), size)
            .and_then(|()| vtium_platform::pty::size(master.as_fd()))
            .map(|got| got == size);
        let termios = rustix::termios::tcgetattr(&master)
            .map(drop)
            .map_err(|e| e.raw_os_error());
        let socket = rustix::net::socket(AddressFamily::UNIX, SocketType::STREAM, None)
            .map(drop)
            .map_err(|e| e.raw_os_error());
        let signal = rustix::process::test_kill_process(rustix::process::getpid())
            .map_err(|e| e.raw_os_error());
        let open = rustix::fs::open("/", rustix::fs::OFlags::RDONLY, rustix::fs::Mode::empty())
            .map(drop)
            .map_err(|e| e.raw_os_error());
        let openat = rustix::fs::openat(
            rustix::fs::CWD,
            "/",
            rustix::fs::OFlags::RDONLY,
            rustix::fs::Mode::empty(),
        )
        .map(drop)
        .map_err(|e| e.raw_os_error());
        eprintln!(
            "screen {:?} loop {event_loop:?} resize {resize:?} termios {termios:?} socket {socket:?} signal {signal:?} open {open:?} openat {openat:?}",
            screen.as_ref().map(|_| ())
        );
        let enosys = Err(libc::ENOSYS);
        let ok = screen.is_ok()
            && event_loop.is_ok()
            && matches!(resize, Ok(true))
            && termios == enosys
            && socket == enosys
            && signal == enosys
            && open == enosys
            && openat == enosys;
        std::process::exit(i32::from(!ok));
    }

    // ADR-1400 D4, "One process for each session": a session process's
    // seccomp filter lets it make its screen file, run its loop and set
    // its pty's size, and refuses opening a file, making a socket,
    // signalling and any other ioctl, with ENOSYS.
    #[test]
    fn a_session_processs_filter_allows_its_screen_and_refuses_the_rest() {
        let (code, err) = child("session_process::tests::probe_filter", "1");
        assert_eq!(code, Some(0), "{err}");
    }
}
