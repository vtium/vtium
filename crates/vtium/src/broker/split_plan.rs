//! Whether vtium splits into a broker and a drawer: the facts that
//! decide it, the plan they give, the line vtium logs for that plan, and
//! the split itself when the plan says so.
//!
//! References:
//! - ADR-1400 D4, "When vtium runs as one process": the three cases, and the seat managers.
//! - ADR-1400 D4, "Seat mode under the split": the split under seatd and
//!   under logind, and the two seat units.
//! - ADR-1400 D4, "The kernel floor": the landlock ABI that the split needs
//!   once it starts session processes, and the line below it.

use std::ffi::OsString;
use std::io;

use super::broker;
use super::start::{self, ACCOUNT, Account, Mode, SESSION_ACCOUNT};
use super::watch::FAILURE;
use super::words;

/// What decides whether vtium splits: whether it runs as root, the
/// account the drawer runs as, and the seat managers.
pub trait Facts {
    fn root(&self) -> bool;
    fn account(&self, name: &str) -> Option<Account>;
    /// What vtium finds about the seat managers, before it opens anything.
    fn seat(&self) -> Seat;
    /// Whether `account` may connect to seatd's socket, which takes write
    /// permission on the socket's file.
    fn reaches_seatd(&self, account: &Account) -> bool;
    /// The highest landlock ABI the running kernel reports, or why it
    /// reports none.
    fn landlock_abi(&self) -> io::Result<u32>;
}

/// Whether vtium's kernel floor applies: only in a build that starts a
/// session process for each console, the feature `session-processes`.
/// Until then the split runs on any kernel, as the first two slices do.
///
/// References:
/// - ADR-1400 D4, "The kernel floor": the floor takes effect when the
///   third slice lands.
pub const FLOOR_APPLIES: bool = cfg!(feature = "session-processes");

/// What vtium finds about the seat managers at its start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seat {
    /// A seat manager, seatd or logind, would serve vtium's seat.
    pub served: bool,
    /// seatd would serve vtium's seat: it listens, and libseat tries it
    /// before logind.
    pub seatd: bool,
    /// vtium looks for seatd alone, being in no logind session of its own
    /// with no libseat backend named.
    pub seatd_only: bool,
    /// logind runs, `LIBSEAT_BACKEND` names logind, and vtium is in no
    /// logind session of its own: vtium runs on the split's seat unit,
    /// `vtium-seat-split@.service`, whose broker opens the drawer's
    /// greeter session. Only a build with `libseat` and `logind` finds it.
    pub logind: bool,
}

/// The directory where logind keeps its seats while it runs, which
/// sd-login's `sd_get_seats` lists.
#[cfg(feature = "libseat")]
const LOGIND_SEATS: &str = "/run/systemd/seats";

/// The running system.
struct System;

impl Facts for System {
    fn root(&self) -> bool {
        rustix::process::geteuid().is_root()
    }

    fn account(&self, name: &str) -> Option<Account> {
        start::lookup(name)
    }

    #[cfg(feature = "libseat")]
    fn seat(&self) -> Seat {
        let managers = vtium_platform::seat::managers();
        // With logind named, libseat's logind backend serves vtium only in
        // a session of its own, so a logind that runs while nothing serves
        // vtium means vtium is in none.
        let logind = cfg!(feature = "logind")
            && std::env::var_os("LIBSEAT_BACKEND").is_some_and(|b| b == "logind")
            && !managers.serve
            && std::path::Path::new(LOGIND_SEATS).is_dir();
        Seat {
            served: managers.serve,
            seatd: managers.seatd,
            seatd_only: managers.seatd_only,
            logind,
        }
    }

    #[cfg(not(feature = "libseat"))]
    fn seat(&self) -> Seat {
        Seat::default()
    }

    #[cfg(feature = "libseat")]
    fn reaches_seatd(&self, account: &Account) -> bool {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(vtium_platform::seat::seatd_socket())
            .is_ok_and(|m| may_connect(m.mode(), m.uid(), m.gid(), account))
    }

    #[cfg(not(feature = "libseat"))]
    fn reaches_seatd(&self, _account: &Account) -> bool {
        false
    }

    fn landlock_abi(&self) -> io::Result<u32> {
        vtium_platform::landlock::abi()
    }
}

/// Whether `account` may connect to a Unix socket whose file has the mode
/// `mode`, the owner `uid` and the group `gid`: connecting takes write
/// permission on the file. As for any file, the kernel reads the owner's
/// bits for its owner, the group's bits for a member of its group, and
/// the others' bits for everyone else.
#[cfg(any(test, feature = "libseat"))]
pub fn may_connect(mode: u32, uid: u32, gid: u32, account: &Account) -> bool {
    let member = account.gid == gid
        || account
            .groups
            .as_deref()
            .is_some_and(|groups| groups.contains(&gid));
    let bit = if account.uid == uid {
        0o200
    } else if member {
        0o020
    } else {
        0o002
    };
    mode & bit != 0
}

/// Whether vtium splits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// vtium runs as one process, and logs the line, if any.
    OneProcess(Option<String>),
    /// vtium runs as one process because it is in a logind session of its
    /// own, which serves its seat, as on `vtium-seat@.service`, and logs
    /// the line.
    Seat(String),
    /// vtium starts a broker and a drawer that runs as the account, and
    /// reaches its seat as `mode` says. With `seatd_only`, vtium looked
    /// for seatd alone and found none, so it splits on the kernel's VT.
    /// `session` is the account the session processes run as, where the
    /// build starts them.
    Split {
        account: Account,
        mode: Mode,
        seatd_only: bool,
        session: Option<Account>,
    },
}

/// vtium splits only when it runs as root and the account `vtium` exists,
/// and it is in no logind session of its own. A vtium started without
/// root has no privilege to drop, so it runs as one process and says
/// nothing. A vtium in a logind session of its own, which
/// `vtium-seat@.service` opens with `PAMName=`, takes its seat from that
/// session and runs as one process, and logs one line that names the
/// split's seat unit. A vtium started as root without the account also
/// runs as one process, and logs one line that names the account.
///
/// On the split's seat unit, `vtium-seat-split@.service`, which names
/// logind as libseat's backend and opens no session, the drawer takes its
/// devices from logind, [`Mode::Logind`], through a greeter session that
/// the broker has opened for it. Where seatd serves the seat, the drawer
/// takes its devices from seatd, [`Mode::Seatd`], which it reaches
/// through the group of seatd's socket. So a vtium whose drawer's account
/// may not connect to that socket runs as one process, and logs one line
/// that says so. Everywhere else the broker holds the VT and the devices,
/// [`Mode::Direct`].
///
/// References:
/// - ADR-1400 D4, "When vtium runs as one process": the three cases.
/// - ADR-1400 D4, "Seat mode under the split": the two seat units, the
///   drawer under logind and under seatd, and seatd's group.
pub fn plan(facts: &dyn Facts) -> Plan {
    plan_at(facts, FLOOR_APPLIES)
}

/// [`plan`], with the kernel floor applied or not as `floor` says. Where
/// it applies, vtium splits only on a kernel whose landlock ABI is at the
/// floor, [`vtium_platform::landlock::FLOOR_ABI`], and only when the
/// account [`SESSION_ACCOUNT`] exists too. Below the floor it runs as one
/// process, as root, and logs one line that names the ABI it found.
///
/// References:
/// - ADR-1400 D4, "The kernel floor": the call that finds the ABI, and
///   one process below the floor with one line.
/// - ADR-1400 D4, "When vtium runs as one process": from the third slice
///   on, vtium needs both accounts and a kernel at its floor to split.
pub fn plan_at(facts: &dyn Facts, floor: bool) -> Plan {
    if !facts.root() {
        return Plan::OneProcess(None);
    }
    let seat = facts.seat();
    if seat.served && !seat.seatd {
        return Plan::Seat(words::ONE_PROCESS_SEAT_UNIT.to_owned());
    }
    if floor {
        let abi = facts.landlock_abi();
        if !vtium_platform::landlock::at_floor(&abi) {
            return Plan::OneProcess(Some(words::below_floor(&abi)));
        }
    }
    let Some(account) = facts.account(ACCOUNT) else {
        return Plan::OneProcess(Some(words::no_account(ACCOUNT)));
    };
    let session = match floor {
        true => match facts.account(SESSION_ACCOUNT) {
            Some(session) => Some(session),
            None => return Plan::OneProcess(Some(words::no_account(SESSION_ACCOUNT))),
        },
        false => None,
    };
    if seat.logind {
        return Plan::Split {
            account,
            mode: Mode::Logind,
            seatd_only: false,
            session,
        };
    }
    if seat.seatd {
        if !facts.reaches_seatd(&account) {
            return Plan::OneProcess(Some(words::seatd_unreachable(ACCOUNT)));
        }
        return Plan::Split {
            account,
            mode: Mode::Seatd,
            seatd_only: false,
            session,
        };
    }
    Plan::Split {
        account,
        mode: Mode::Direct,
        seatd_only: seat.seatd_only,
        session,
    }
}

/// Logs what [`plan`] decides from `facts`, and returns the drawer's
/// account and mode, and the session processes' account where the build
/// starts them, when vtium splits. A vtium that splits after it
/// looked for seatd alone and found none logs that once here. A vtium
/// that runs as one process logs it as it pins libseat to seatd, so the
/// line never comes twice.
pub(super) fn decide(facts: &dyn Facts) -> Option<(Account, Mode, Option<Account>)> {
    match plan(facts) {
        Plan::OneProcess(line) => {
            if let Some(line) = line {
                log::warn!(target: "broker", "{line}");
            }
            None
        }
        Plan::Seat(line) => {
            log::info!(target: "broker", "{line}");
            None
        }
        Plan::Split {
            account,
            mode,
            seatd_only,
            session,
        } => {
            // vtium looked for seatd alone and found none, so it splits on
            // the kernel's VT, as vtium in one process runs on it then.
            #[cfg(feature = "libseat")]
            if seatd_only {
                log::info!(target: "seat", "{}", vtium_platform::seat::SEATD_ONLY);
            }
            #[cfg(not(feature = "libseat"))]
            let _ = seatd_only;
            Some((account, mode, session))
        }
    }
}

/// Splits vtium when [`plan`] says so: starts the drawer, runs the broker
/// until the drawer ends, and returns the broker's exit status. Returns
/// `None` when vtium runs as one process.
pub fn split(args: &[OsString]) -> Option<u8> {
    let (account, mode, session) = decide(&System)?;
    Some(match broker(args, &account, mode, session) {
        Ok(status) => status,
        Err(e) => {
            log::error!(target: "broker", "vtium cannot start its drawing process: {e}");
            FAILURE
        }
    })
}
