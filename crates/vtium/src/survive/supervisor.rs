//! The supervisor that starts vtium again after it exits, which vtium
//! finds once, at its start.
//!
//! A trial of a configuration that closes an open policy can go back only
//! by a restart, since a closed policy stays closed for the rest of a run.
//! vtium then leaves with the exit status 100, and the supervisor that
//! watches it starts it again, so vtium refuses such a trial where it
//! finds none. vtium looks in this order:
//!
//! - systemd, when `INVOCATION_ID` is set, as systemd sets it for every
//!   service it starts;
//! - runit's `runsv`, s6's `s6-supervise` or OpenRC's `supervise-daemon`,
//!   when vtium's parent process has that name;
//! - init, when vtium's parent is process 1, as for an `/etc/inittab` line;
//! - none, for anything else, such as a shell.
//!
//! The check has two limits. A supervisor vtium does not know by name
//! counts as none. And under init, vtium cannot tell an inittab line that
//! says `respawn` from one that says `once`, or from a vtium that a script
//! left running in the background, so init counts as a supervisor.
//!
//! The kernel keeps a process's name to 15 bytes, so `supervise-daemon`
//! shows as `supervise-daemo` in `/proc`, and vtium takes either.
//!
//! References:
//! - ADR-1401 D12, "A closed candidate tried under an open policy goes back by a restart": the order of the check, its names, its two limits, and the refusal `no-supervisor`.

use std::ffi::OsString;
use std::path::Path;

/// What starts vtium again after it exits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Supervisor {
    /// systemd, which runs vtium as a service.
    Systemd,
    /// runit's `runsv`.
    Runsv,
    /// s6's `s6-supervise`.
    S6Supervise,
    /// OpenRC's `supervise-daemon`.
    SuperviseDaemon,
    /// Process 1, as for an `/etc/inittab` line.
    Init,
    /// Nothing vtium knows, such as a shell.
    Unwatched,
}

/// The parents vtium knows by name, with the supervisor each one is.
const NAMED: [(&str, Supervisor); 3] = [
    ("runsv", Supervisor::Runsv),
    ("s6-supervise", Supervisor::S6Supervise),
    ("supervise-daemon", Supervisor::SuperviseDaemon),
];

/// The longest name the kernel keeps for a process: `TASK_COMM_LEN`, 16,
/// less its closing NUL (proc_pid_comm(5)).
const COMM_MAX: usize = 15;

impl Supervisor {
    /// The supervisor of the process `pid` whose environment is `env`,
    /// read from `proc`, which is `/proc` outside a test.
    pub fn find(env: &[(OsString, OsString)], proc: &Path, pid: u32) -> Supervisor {
        if env
            .iter()
            .any(|(k, v)| k == "INVOCATION_ID" && !v.is_empty())
        {
            return Supervisor::Systemd;
        }
        let Some(parent) = parent(proc, pid) else {
            return Supervisor::Unwatched;
        };
        let comm =
            std::fs::read_to_string(proc.join(parent.to_string()).join("comm")).unwrap_or_default();
        let comm = comm.strip_suffix('\n').unwrap_or(&comm);
        let named = NAMED
            .iter()
            .find(|(name, _)| comm == *name || name.get(..COMM_MAX).is_some_and(|cut| comm == cut));
        match named {
            Some((_, supervisor)) => *supervisor,
            None if parent == 1 => Supervisor::Init,
            None => Supervisor::Unwatched,
        }
    }

    /// The supervisor's name, as the state file names it.
    pub fn name(self) -> &'static str {
        match self {
            Supervisor::Systemd => "systemd",
            Supervisor::Runsv => "runsv",
            Supervisor::S6Supervise => "s6-supervise",
            Supervisor::SuperviseDaemon => "supervise-daemon",
            Supervisor::Init => "init",
            Supervisor::Unwatched => "none",
        }
    }

    /// Whether something starts vtium again after it exits.
    pub fn restarts(self) -> bool {
        self != Supervisor::Unwatched
    }
}

/// The parent of process `pid`, from the `PPid:` line of its `status`
/// under `proc`; `None` where that cannot be read, or for a process with
/// no parent.
fn parent(proc: &Path, pid: u32) -> Option<u32> {
    let status = std::fs::read_to_string(proc.join(pid.to_string()).join("status")).ok()?;
    let ppid = status
        .lines()
        .find_map(|line| line.strip_prefix("PPid:"))?
        .trim()
        .parse()
        .ok()?;
    (ppid != 0).then_some(ppid)
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test's set-up fails loudly")]
mod tests {
    use std::ffi::OsString;
    use std::path::Path;

    use super::Supervisor;
    use crate::scratch::Scratch;

    /// A process `pid` under the fake `/proc` at `proc`, whose parent is
    /// `ppid`, and whose name is `comm` where one is given.
    fn process(proc: &Path, pid: u32, ppid: u32, comm: Option<&str>) {
        let dir = proc.join(pid.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("status"),
            format!(
                "Name:\tvtium\nState:\tS (sleeping)\nTgid:\t{pid}\nPid:\t{pid}\nPPid:\t{ppid}\n"
            ),
        )
        .unwrap();
        if let Some(comm) = comm {
            std::fs::write(dir.join("comm"), format!("{comm}\n")).unwrap();
        }
    }

    /// The supervisor of a vtium, process 400, whose parent, process
    /// `ppid`, has the name `comm`, with no systemd variable set.
    fn under(name: &str, ppid: u32, comm: &str) -> Supervisor {
        let proc = Scratch::new(name);
        process(&proc, ppid, 0, Some(comm));
        process(&proc, 400, ppid, Some("vtium"));
        Supervisor::find(&[], &proc, 400)
    }

    // A vtium whose parent is runsv, s6-supervise or supervise-daemon has
    // that supervisor, and the kernel's 15-byte cut of supervise-daemon's
    // name counts too.
    #[test]
    fn a_parent_vtium_knows_by_name_is_its_supervisor() {
        assert_eq!(under("sup-runsv", 120, "runsv"), Supervisor::Runsv);
        assert_eq!(
            under("sup-s6", 120, "s6-supervise"),
            Supervisor::S6Supervise
        );
        assert_eq!(
            under("sup-openrc", 120, "supervise-daemo"),
            Supervisor::SuperviseDaemon
        );
        assert_eq!(
            under("sup-openrc-whole", 120, "supervise-daemon"),
            Supervisor::SuperviseDaemon
        );
        assert_eq!(Supervisor::SuperviseDaemon.name(), "supervise-daemon");
    }

    // A vtium whose parent is process 1 runs under init, and one whose
    // parent is a shell, or a supervisor vtium does not know by name, has
    // none, which restarts nothing.
    #[test]
    fn process_one_is_init_and_any_other_parent_is_none() {
        assert_eq!(under("sup-init", 1, "init"), Supervisor::Init);
        assert!(Supervisor::Init.restarts());
        assert_eq!(under("sup-shell", 120, "bash"), Supervisor::Unwatched);
        assert_eq!(
            under("sup-daemontools", 120, "supervise"),
            Supervisor::Unwatched
        );
        assert_eq!(
            under("sup-runsvdir", 120, "runsvdir"),
            Supervisor::Unwatched
        );
        assert!(!Supervisor::Unwatched.restarts());
        assert_eq!(Supervisor::Unwatched.name(), "none");
    }

    // systemd's INVOCATION_ID names systemd whatever the parent is, and an
    // empty one does not; a process whose status cannot be read has none.
    #[test]
    fn invocation_id_is_systemd_and_an_unread_status_is_none() {
        let proc = Scratch::new("sup-systemd");
        process(&proc, 120, 0, Some("bash"));
        process(&proc, 400, 120, Some("vtium"));
        let id = |v: &str| vec![(OsString::from("INVOCATION_ID"), OsString::from(v))];
        assert_eq!(
            Supervisor::find(&id("6c0d3a64d1a24f4c9b1f0e0e7c5d2a11"), &proc, 400),
            Supervisor::Systemd
        );
        assert_eq!(Supervisor::find(&id(""), &proc, 400), Supervisor::Unwatched);
        assert_eq!(Supervisor::find(&[], &proc, 401), Supervisor::Unwatched);
    }
}
