//! Where a login lands when vtium's unit sets no `PAMName=` (ADR-1400 D3,
//! the note of 2026-11-22). The split's seat unit opens no PAM session of
//! its own: the broker runs in the unit's control group, outside every
//! logind session, and opens the drawer's greeter session itself. The
//! note asks which logind session, scope and seat a login then gets, and
//! whether a login still needs the scope that vtium makes for it.
//!
//! `guest/rootchecks` runs `lands` as the main process of a transient
//! service with `KillMode=process` and no `PAMName=`, as the split's unit
//! runs the broker. It logs the account L in three times, each through
//! util-linux's `login -f` on a pty of its own, as vtium starts a login,
//! with the variables of vtium's own session removed from its
//! environment, as vtium removes them:
//!
//! 1. before the greeter session opens;
//! 2. after the probe opened a greeter session of U on VT V through
//!    vtium's PAM opener, as the broker opens the drawer's;
//! 3. after that, inside a transient scope of its own, which
//!    `systemd-run --scope` makes before it runs `login`, as vtium's
//!    `StartTransientUnit` does.
//!
//! Between the first and the second, it runs CMD in the greeter session as
//! U, as `session` does. For each login it answers the cgroup and the XDG
//! variables of the login's shell and of `login` itself, and what logind
//! says of the shell's session. It also answers the probe's own cgroup
//! before and after the greeter session opens, since `pam_systemd` makes
//! the process that opens a session its leader.

use std::ffi::c_int;
use std::os::unix::process::CommandExt;

use crate::sys::{self, answer, fork_run};
use crate::{Args, greeter, logind_session, run_in_session, turn, vt};

/// The variables of a logind session that vtium removes from the
/// environment of every child it starts in seat mode.
const SESSION_VARS: [&str; 2] = ["XDG_SEAT", "XDG_VTNR"];

pub fn run(args: &Args) -> i32 {
    let check = args.get("check");
    let (service, user, login) = (args.get("service"), args.get("user"), args.get("login"));
    let Some(n) = args.vt() else { return 2 };
    answer(&check, "the probe's cgroup", cgroup("self"));
    answer(&check, "the probe's XDG variables", xdg_of("self"));
    answer(&check, "seat0 before", seat0());

    land(&check, "login 1, before the greeter session", &login, &[]);

    answer(
        &check,
        &format!("show tty{n}"),
        vt::activate(n).map_or_else(|e| e, |()| "ok".into()),
    );
    let tty = match vt::open(n) {
        Ok(fd) => fd,
        Err(e) => {
            answer(&check, "open the VT", e);
            return 1;
        }
    };
    let Some(session) = greeter(&check, &service, &user, n, &[]) else {
        return 1;
    };
    answer(
        &check,
        "the probe's cgroup after the greeter session opened",
        cgroup("self"),
    );
    answer(&check, "seat0 with the greeter session", seat0());
    let env = crate::env_lines(&session);
    run_in_session(&check, &user, tty, &args.rest, &env);

    land(&check, "login 2, after the greeter session", &login, &[]);
    land(
        &check,
        "login 3, after the greeter session, in a scope of its own",
        &login,
        &["systemd-run", "--scope", "--quiet", "--collect", "--"],
    );
    answer(&check, "seat0 after the logins", seat0());
    answer(
        &check,
        "pam_close_session",
        session
            .close()
            .map_or_else(|e| e.to_string(), |()| "ok".into()),
    );
    0
}

/// Logs `account` in through `login -f` on a new pty, run through `wrap`
/// first when it is not empty, and answers where the login landed. It
/// ends the login by closing the pty, as a hang-up ends one.
fn land(check: &str, label: &str, account: &str, wrap: &[&str]) {
    // SAFETY: opens a pty master and unlocks its slave; ptsname's static
    // buffer is copied at once.
    let (master, slave) = unsafe {
        let m = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC);
        if m < 0 || libc::grantpt(m) != 0 || libc::unlockpt(m) != 0 {
            answer(check, label, format!("no pty: {}", sys::last_error()));
            return;
        }
        (m, sys::text(libc::ptsname(m)))
    };
    let path = sys::cstring(&slave);
    let mut argv: Vec<String> = wrap.iter().map(|s| s.to_string()).collect();
    argv.extend(["/usr/bin/login", "-f", account].map(String::from));
    let child = fork_run(|| {
        // SAFETY: a new session whose controlling terminal is the pty's
        // slave, on descriptors 0 to 2.
        unsafe {
            libc::setsid();
            let s = libc::open(path.as_ptr(), libc::O_RDWR);
            libc::ioctl(s, libc::TIOCSCTTY, 0);
            for fd in 0..3 {
                libc::dup2(s, fd);
            }
            if s > 2 {
                libc::close(s);
            }
        }
        let mut cmd = std::process::Command::new(&argv[0]);
        cmd.args(&argv[1..]);
        for (name, _) in std::env::vars_os() {
            let n = name.to_string_lossy();
            if SESSION_VARS.contains(&n.as_ref()) || n.starts_with("XDG_SESSION_") {
                cmd.env_remove(&name);
            }
        }
        let e = cmd.exec();
        eprintln!("exec: {e}");
        1
    });
    let pid = match child {
        Ok(p) => p,
        Err(e) => {
            answer(check, label, e);
            return;
        }
    };
    // The shell is login's child, forked once the PAM session opened, and
    // it is the shell once it has left login's image. At most 100 turns of
    // 100 ms: the bound fails a login that never starts its shell.
    let mut out = Vec::new();
    let mut shell = None;
    for _ in 0..100 {
        drain(master, &mut out);
        shell = children_of(pid)
            .into_iter()
            .find(|c| comm(*c).is_some_and(|name| name != "login"));
        if shell.is_some() || exited(pid) {
            break;
        }
        turn();
    }
    match shell {
        Some(sh) => {
            let at = format!("/proc/{sh}");
            answer(
                check,
                &format!("{label}: the shell's cgroup"),
                cgroup(&sh.to_string()),
            );
            answer(
                check,
                &format!("{label}: the shell's XDG variables"),
                xdg_of(&sh.to_string()),
            );
            answer(
                check,
                &format!("{label}: login's cgroup"),
                cgroup(&pid.to_string()),
            );
            let id = environ(&at)
                .into_iter()
                .find_map(|e| e.strip_prefix("XDG_SESSION_ID=").map(str::to_string))
                .unwrap_or_default();
            answer(
                check,
                &format!("{label}: logind's session"),
                logind_session(&id),
            );
        }
        None => answer(
            check,
            &format!("{label}: no shell"),
            format!(
                "login wrote: {}",
                sys::one_line(&String::from_utf8_lossy(&out))
            ),
        ),
    }
    // SAFETY: closes the master this function opened; the slave's session
    // gets its hang-up.
    unsafe { libc::close(master) };
    let mut ended = None;
    for _ in 0..50 {
        if let Some(how) = reap(pid) {
            ended = Some(how);
            break;
        }
        turn();
    }
    let ended = ended.unwrap_or_else(|| {
        // SAFETY: ends our own child, which still runs 5 s after its hang-up.
        unsafe { libc::kill(pid, libc::SIGKILL) };
        format!(
            "still running 5 s after the hang-up, then {}",
            sys::wait(pid)
        )
    });
    answer(check, &format!("{label}: login ended"), ended);
}

/// Reads what the pty holds, so login never blocks on a full pty.
fn drain(master: c_int, out: &mut Vec<u8>) {
    loop {
        let mut pfd = libc::pollfd {
            fd: master,
            events: libc::POLLIN,
            revents: 0,
        };
        let mut buf = [0u8; 512];
        // SAFETY: polls the master without waiting, and reads it into a
        // valid buffer.
        let n = unsafe {
            if libc::poll(&mut pfd, 1, 0) != 1 {
                return;
            }
            libc::read(master, buf.as_mut_ptr().cast(), buf.len())
        };
        if n <= 0 {
            return;
        }
        out.extend_from_slice(&buf[..n as usize]);
    }
}

/// Whether the child `pid` has ended, without reaping it.
fn exited(pid: libc::pid_t) -> bool {
    // SAFETY: siginfo_t is plain data, for which zeroes are a value.
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    // SAFETY: waitid on our own child with WNOWAIT leaves it to reap.
    let r = unsafe {
        libc::waitid(
            libc::P_PID,
            pid as libc::id_t,
            &mut info,
            libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
        )
    };
    // SAFETY: waitid filled info, whose si_pid is 0 while the child runs.
    r == 0 && unsafe { info.si_pid() } != 0
}

/// How the child `pid` ended, once it has, and reaps it.
fn reap(pid: libc::pid_t) -> Option<String> {
    let mut status: c_int = 0;
    // SAFETY: waits for our own child without blocking.
    if unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) } != pid {
        return None;
    }
    Some(if libc::WIFEXITED(status) {
        format!("exit {}", libc::WEXITSTATUS(status))
    } else {
        format!("signal {}", libc::WTERMSIG(status))
    })
}

/// The processes whose parent is `pid`.
fn children_of(pid: libc::pid_t) -> Vec<libc::pid_t> {
    let parent = pid.to_string();
    let mut out = Vec::new();
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Ok(stat) = std::fs::read_to_string(e.path().join("stat")) else {
            continue;
        };
        // The fields after the name, which ends at the last ')': state,
        // then the parent's pid.
        let Some(rest) = stat.rsplit_once(')').map(|(_, r)| r) else {
            continue;
        };
        if rest.split_whitespace().nth(1) == Some(parent.as_str())
            && let Ok(child) = e.file_name().to_string_lossy().parse()
        {
            out.push(child);
        }
    }
    out
}

/// A process's name, as /proc gives it.
fn comm(pid: libc::pid_t) -> Option<String> {
    std::fs::read_to_string(format!("/proc/{pid}/comm"))
        .ok()
        .map(|s| s.trim().to_string())
}

/// A process's cgroup, as /proc gives it, on one line.
fn cgroup(pid: &str) -> String {
    std::fs::read_to_string(format!("/proc/{pid}/cgroup"))
        .map(|s| sys::one_line(&s))
        .unwrap_or_else(|e| format!("cannot read: {e}"))
}

/// A process's environment, one `NAME=VALUE` each.
fn environ(at: &str) -> Vec<String> {
    std::fs::read(format!("{at}/environ"))
        .map(|b| {
            b.split(|&c| c == 0)
                .filter(|e| !e.is_empty())
                .map(|e| String::from_utf8_lossy(e).into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// A process's XDG variables, or "none".
fn xdg_of(pid: &str) -> String {
    let xdg: Vec<String> = environ(&format!("/proc/{pid}"))
        .into_iter()
        .filter(|e| e.starts_with("XDG_"))
        .collect();
    if xdg.is_empty() {
        "none".into()
    } else {
        xdg.join(" ")
    }
}

/// seat0's active session and its sessions, as logind says.
fn seat0() -> String {
    sys::run(&[
        "loginctl",
        "show-seat",
        "seat0",
        "-p",
        "ActiveSession",
        "-p",
        "Sessions",
    ])
}
