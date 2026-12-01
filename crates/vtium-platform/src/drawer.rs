//! The drawing process's start under the privilege split: vtium's root
//! process forks, the child drops root, and the child runs the program the
//! root process gives it, which is vtium's own binary again as the drawer.
//!
//! The root process resolves the account and builds the program's command
//! line and environment. [`spawn`] then opens `/dev/null` and builds the
//! group list before the fork, so the child allocates nothing and takes no
//! lock. Between the fork and the exec the child makes these calls, in this
//! order:
//!
//! 1. It starts a session of its own with `setsid`, so it has no
//!    controlling terminal. A root run by hand, from a root login or
//!    through sudo, would otherwise leave the drawer in the root shell's
//!    session. The drawer could then open `/dev/tty` and push keystrokes
//!    into the root shell with `TIOCSTI`. When that terminal is a VT, the
//!    kernel would also let the drawer make the VT calls that only the
//!    root process makes.
//! 2. It puts `/dev/null` on its standard input and its end of the socket
//!    on descriptor 3, and marks every descriptor from 4 up close-on-exec.
//!    Its standard output and standard error stay the root process's, so
//!    that its log reaches the journal.
//! 3. It empties the capability bounding set, while it still holds the
//!    capability that this needs.
//! 4. It sets its supplementary groups, then its real, effective and saved
//!    group ids, then its user ids, to the account's.
//! 5. It reads the ids back, and stops the start when any differs.
//! 6. It asks the kernel to send it `SIGKILL` when the root process dies.
//!    The kernel clears that request at a change of credentials, so the
//!    child makes it after step 4. When the root process is already gone,
//!    the child stops the start.
//! 7. It clears its ambient, effective, permitted and inheritable
//!    capabilities.
//! 8. It sets no-new-privileges, so no program it runs gains privilege.
//!
//! These calls live here, and not in the root process's own module of the
//! vtium binary, because the hook that runs them between the fork and the
//! exec, and three of the calls, need unsafe code, which the binary
//! forbids.
//!
//! References:
//! - ADR-1400 D4, "The drawer's setup": the steps, and the death signal
//!   after `setresuid`.
//! - ADR-1400 D2: the helper's setup, whose order this follows, `setsid`
//!   and `/dev/null` first among them.

use std::io;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::Command;

use rustix::process::{Gid, Pid, PidfdFlags, Uid};

/// A started drawer: its pid and its pidfd. The root process holds the
/// pidfd from the start, so it never signals or waits on a process it did
/// not start.
#[derive(Debug)]
pub struct Started {
    pub pid: Pid,
    pub pidfd: OwnedFd,
}

/// Starts `command` as the drawer, as the account whose user and group ids
/// are `ids`, with the supplementary groups `groups` when they are given,
/// and with `theirs`, the drawer's end of the socket, on its descriptor 3.
/// `root` says the root process runs as root, so the bounding set must
/// empty; a process without root, as in a test, cannot empty it and has no
/// capability to keep from the drawer.
pub fn spawn(
    mut command: Command,
    ids: (u32, u32),
    groups: Option<&[u32]>,
    theirs: OwnedFd,
    root: bool,
) -> io::Result<Started> {
    // Above 3, so the child's moves onto 0 and 3 are real moves that clear
    // the close-on-exec flag, and close-on-exec until then.
    let theirs = rustix::io::fcntl_dupfd_cloexec(&theirs, 4)?;
    let null = rustix::io::fcntl_dupfd_cloexec(
        rustix::fs::open(
            "/dev/null",
            rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::CLOEXEC,
            rustix::fs::Mode::empty(),
        )?,
        4,
    )?;
    // built here, before the fork, so the child allocates nothing
    let groups: Option<Vec<Gid>> =
        groups.map(|g| g.iter().map(|&gid| Gid::from_raw(gid)).collect());
    let parent = rustix::process::getpid();
    let mut system = System {
        socket: theirs.as_raw_fd(),
        null: null.as_raw_fd(),
    };
    #[expect(
        unsafe_code,
        reason = "the drawer's descriptors and credentials can only be set between fork and exec"
    )]
    // SAFETY: the hook runs in the forked child before exec, which has one
    // thread, and makes only raw system calls through rustix and libc,
    // which allocate nothing and take no lock. The account and its group
    // list were resolved and `/dev/null` opened before the fork.
    unsafe {
        command.pre_exec(move || setup(&mut system, ids, groups.as_deref(), parent, root));
    }
    crate::fds::cloexec_above_stdio()?;
    let child = command.spawn()?;
    drop(theirs);
    drop(null);
    let pid = Pid::from_child(&child);
    // the child is not reaped before this, since nothing else waits on it
    let pidfd = rustix::process::pidfd_open(pid, PidfdFlags::empty())?;
    drop(child);
    Ok(Started { pid, pidfd })
}

/// Moves `null` onto descriptor 0 and the socket onto descriptor 3, which
/// clears their close-on-exec flags, and marks every descriptor from 4 up
/// close-on-exec, so the drawer inherits only `/dev/null` as its standard
/// input, the root process's standard output and standard error, and the
/// socket.
fn descriptors(null: i32, socket: i32) -> io::Result<()> {
    for (from, onto) in [(null, 0), (socket, 3)] {
        #[expect(
            unsafe_code,
            reason = "dup2(2) onto the drawer's standard input and descriptor 3"
        )]
        // SAFETY: dup2 duplicates a descriptor this child holds onto
        // `onto`, replacing whatever `onto` held, and touches no memory.
        let moved = unsafe { libc::dup2(from, onto) };
        if moved != onto {
            return Err(io::Error::last_os_error());
        }
    }
    // A kernel without CLOSE_RANGE_CLOEXEC leaves it to the marking the
    // root process made before the fork.
    let _ = crate::fds::close_range_cloexec(4);
    Ok(())
}

/// The calls the drawer's setup makes, so a test can follow their order
/// and answer for the kernel. The real calls are [`System`]'s.
trait Calls {
    /// Starts a session of its own, which has no controlling terminal.
    fn new_session(&mut self) -> io::Result<()>;
    /// Puts `/dev/null` on standard input and the socket on descriptor 3,
    /// and marks the rest close-on-exec.
    fn descriptors(&mut self) -> io::Result<()>;
    /// Empties the capability bounding set. Without the capability to,
    /// that fails only when `required`.
    fn drop_bounding_set(&mut self, required: bool) -> io::Result<()>;
    fn set_groups(&mut self, groups: &[Gid]) -> io::Result<()>;
    fn set_gids(&mut self, gid: u32) -> io::Result<()>;
    fn set_uids(&mut self, uid: u32) -> io::Result<()>;
    /// The real, effective and saved user ids, then the group ids.
    fn read_ids(&mut self) -> io::Result<([u32; 3], [u32; 3])>;
    fn kill_at_parent_death(&mut self) -> io::Result<()>;
    fn parent(&mut self) -> Option<Pid>;
    fn clear_capabilities(&mut self) -> io::Result<()>;
    fn no_new_privs(&mut self) -> io::Result<()>;
}

/// The drawer's setup between fork and exec, in the order the module's
/// comment gives. `parent` is the root process's pid, read before the
/// fork.
fn setup(
    calls: &mut impl Calls,
    (uid, gid): (u32, u32),
    groups: Option<&[Gid]>,
    parent: Pid,
    root: bool,
) -> io::Result<()> {
    calls.new_session()?;
    calls.descriptors()?;
    calls.drop_bounding_set(root)?;
    if let Some(groups) = groups {
        calls.set_groups(groups)?;
    }
    calls.set_gids(gid)?;
    calls.set_uids(uid)?;
    let (uids, gids) = calls.read_ids()?;
    if uids != [uid; 3] || gids != [gid; 3] {
        // an error that allocates nothing, after the fork
        return Err(io::Error::from_raw_os_error(libc::EPERM));
    }
    calls.kill_at_parent_death()?;
    // A root process that died before the call above sent no signal, and
    // the child now has another parent.
    if calls.parent() != Some(parent) {
        return Err(io::Error::from_raw_os_error(libc::ESRCH));
    }
    calls.clear_capabilities()?;
    calls.no_new_privs()?;
    Ok(())
}

/// The real calls, with the descriptors of `/dev/null` and of the
/// drawer's end of the socket. Each is a raw system call, so it may run
/// between fork and exec.
struct System {
    socket: i32,
    null: i32,
}

/// The highest capability number the bounding set is emptied up to. A
/// kernel that knows fewer answers EINVAL past its last, which ends the
/// loop.
const CAPABILITY_LAST: libc::c_ulong = 63;

impl Calls for System {
    fn new_session(&mut self) -> io::Result<()> {
        rustix::process::setsid()?;
        Ok(())
    }

    fn descriptors(&mut self) -> io::Result<()> {
        descriptors(self.null, self.socket)
    }

    fn drop_bounding_set(&mut self, required: bool) -> io::Result<()> {
        for capability in 0..=CAPABILITY_LAST {
            #[expect(unsafe_code, reason = "prctl(2) with PR_CAPBSET_DROP")]
            // SAFETY: PR_CAPBSET_DROP reads its integer argument and
            // touches no memory of this process.
            let dropped = unsafe { libc::prctl(libc::PR_CAPBSET_DROP, capability, 0, 0, 0) };
            if dropped == 0 {
                continue;
            }
            let errno = io::Error::last_os_error();
            return match errno.raw_os_error() {
                // past the kernel's last capability
                Some(libc::EINVAL) if capability > 0 => Ok(()),
                Some(libc::EPERM) if !required => Ok(()),
                _ => Err(errno),
            };
        }
        Ok(())
    }

    fn set_groups(&mut self, groups: &[Gid]) -> io::Result<()> {
        Ok(rustix::thread::set_thread_groups(groups)?)
    }

    fn set_gids(&mut self, gid: u32) -> io::Result<()> {
        let g = Gid::from_raw(gid);
        Ok(rustix::thread::set_thread_res_gid(g, g, g)?)
    }

    fn set_uids(&mut self, uid: u32) -> io::Result<()> {
        let u = Uid::from_raw(uid);
        Ok(rustix::thread::set_thread_res_uid(u, u, u)?)
    }

    fn read_ids(&mut self) -> io::Result<([u32; 3], [u32; 3])> {
        let (mut r, mut e, mut s) = (0, 0, 0);
        let (mut rg, mut eg, mut sg) = (0, 0, 0);
        #[expect(
            unsafe_code,
            reason = "getresuid(2) and getresgid(2), which rustix does not wrap"
        )]
        // SAFETY: each call writes one id through each pointer, each a
        // live local of the right type.
        let read = unsafe {
            libc::getresuid(&mut r, &mut e, &mut s) == 0
                && libc::getresgid(&mut rg, &mut eg, &mut sg) == 0
        };
        if !read {
            return Err(io::Error::last_os_error());
        }
        Ok(([r, e, s], [rg, eg, sg]))
    }

    fn kill_at_parent_death(&mut self) -> io::Result<()> {
        Ok(rustix::process::set_parent_process_death_signal(Some(
            rustix::process::Signal::KILL,
        ))?)
    }

    fn parent(&mut self) -> Option<Pid> {
        rustix::process::getppid()
    }

    fn clear_capabilities(&mut self) -> io::Result<()> {
        use rustix::thread::{CapabilitySet, CapabilitySets};
        rustix::thread::clear_ambient_capability_set()?;
        rustix::thread::set_capabilities(
            None,
            CapabilitySets {
                effective: CapabilitySet::empty(),
                permitted: CapabilitySet::empty(),
                inheritable: CapabilitySet::empty(),
            },
        )?;
        Ok(())
    }

    fn no_new_privs(&mut self) -> io::Result<()> {
        Ok(rustix::thread::set_no_new_privs(true)?)
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]
mod tests {
    use super::*;

    /// A stand-in for the kernel that records each call by name, and
    /// answers the id read-back and the parent as told.
    struct Record {
        steps: Vec<&'static str>,
        ids: ([u32; 3], [u32; 3]),
        parent: Option<Pid>,
    }

    impl Calls for Record {
        fn new_session(&mut self) -> io::Result<()> {
            self.steps.push("setsid");
            Ok(())
        }
        fn descriptors(&mut self) -> io::Result<()> {
            self.steps.push("descriptors");
            Ok(())
        }
        fn drop_bounding_set(&mut self, required: bool) -> io::Result<()> {
            self.steps.push(if required {
                "bounding set, required"
            } else {
                "bounding set"
            });
            Ok(())
        }
        fn set_groups(&mut self, _: &[Gid]) -> io::Result<()> {
            self.steps.push("setgroups");
            Ok(())
        }
        fn set_gids(&mut self, _: u32) -> io::Result<()> {
            self.steps.push("setresgid");
            Ok(())
        }
        fn set_uids(&mut self, _: u32) -> io::Result<()> {
            self.steps.push("setresuid");
            Ok(())
        }
        fn read_ids(&mut self) -> io::Result<([u32; 3], [u32; 3])> {
            self.steps.push("read back");
            Ok(self.ids)
        }
        fn kill_at_parent_death(&mut self) -> io::Result<()> {
            self.steps.push("PDEATHSIG");
            Ok(())
        }
        fn parent(&mut self) -> Option<Pid> {
            self.steps.push("getppid");
            self.parent
        }
        fn clear_capabilities(&mut self) -> io::Result<()> {
            self.steps.push("capabilities");
            Ok(())
        }
        fn no_new_privs(&mut self) -> io::Result<()> {
            self.steps.push("NO_NEW_PRIVS");
            Ok(())
        }
    }

    fn broker() -> Pid {
        Pid::from_raw(4242).unwrap()
    }

    fn record(ids: ([u32; 3], [u32; 3])) -> Record {
        Record {
            steps: Vec::new(),
            ids,
            parent: Some(broker()),
        }
    }

    fn groups() -> [Gid; 2] {
        [Gid::from_raw(970), Gid::from_raw(971)]
    }

    /// The setup makes its calls in the module's order: a session of its
    /// own first, then `/dev/null` and the socket on their descriptors, the
    /// bounding set while root still can, the groups and ids, the
    /// read-back, the death signal after `setresuid`, the check that the
    /// broker still lives, then the capabilities and no-new-privileges
    /// last.
    #[test]
    fn the_drawers_setup_runs_in_order() {
        let mut calls = record(([970; 3], [970; 3]));
        setup(&mut calls, (970, 970), Some(&groups()), broker(), true).unwrap();
        assert_eq!(
            calls.steps,
            [
                "setsid",
                "descriptors",
                "bounding set, required",
                "setgroups",
                "setresgid",
                "setresuid",
                "read back",
                "PDEATHSIG",
                "getppid",
                "capabilities",
                "NO_NEW_PRIVS",
            ]
        );
        // a broker without root sets no groups, and the bounding set may
        // stay as it is
        let mut calls = record(([1000; 3], [1000; 3]));
        setup(&mut calls, (1000, 1000), None, broker(), false).unwrap();
        assert_eq!(
            calls.steps[..4],
            ["setsid", "descriptors", "bounding set", "setresgid"]
        );
    }

    /// An id that reads back other than the account's stops the setup at
    /// once, before the drawer can run with it: any of the three user ids,
    /// or any of the three group ids.
    #[test]
    fn a_failed_read_back_stops_the_start() {
        for (uids, gids) in [
            ([0, 970, 970], [970; 3]),
            ([970, 0, 970], [970; 3]),
            ([970, 970, 0], [970; 3]),
            ([970; 3], [0, 970, 970]),
            ([970; 3], [970, 0, 970]),
            ([970; 3], [970, 970, 0]),
        ] {
            let mut calls = record((uids, gids));
            let e = setup(&mut calls, (970, 970), Some(&groups()), broker(), true).unwrap_err();
            assert_eq!(e.raw_os_error(), Some(libc::EPERM));
            assert_eq!(calls.steps.last(), Some(&"read back"), "{uids:?} {gids:?}");
        }
    }

    /// A broker that died before the child asked for the death signal
    /// stops the start, since the kernel will never send that signal.
    #[test]
    fn a_broker_gone_before_the_death_signal_stops_the_start() {
        let mut calls = record(([970; 3], [970; 3]));
        calls.parent = Some(Pid::from_raw(1).unwrap());
        let e = setup(&mut calls, (970, 970), None, broker(), true).unwrap_err();
        assert_eq!(e.raw_os_error(), Some(libc::ESRCH));
        assert_eq!(calls.steps.last(), Some(&"getppid"));
    }
}
