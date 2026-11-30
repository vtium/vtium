//! Whether vtium splits into a broker and a drawer: the facts that
//! decide it, the plan they give, the line vtium logs for that plan, and
//! the split itself when the plan says so.
//!
//! References:
//! - ADR-1400 D4, "When vtium runs as one process": the three cases, and the seat managers.

use std::ffi::OsString;

use super::broker;
use super::start::{self, ACCOUNT, Account};
use super::watch::FAILURE;

/// What decides whether vtium splits: whether it runs as root, the
/// account the drawer runs as, and the seat managers.
pub trait Facts {
    fn root(&self) -> bool;
    fn account(&self, name: &str) -> Option<Account>;
    /// What vtium finds about the seat managers, before it opens anything.
    fn seat(&self) -> Seat;
}

/// What vtium finds about the seat managers at its start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seat {
    /// A seat manager, seatd or logind, would serve vtium's seat.
    pub served: bool,
    /// vtium looks for seatd alone, being in no logind session of its own
    /// with no libseat backend named.
    pub seatd_only: bool,
}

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
        Seat {
            served: managers.serve,
            seatd_only: managers.seatd_only,
        }
    }

    #[cfg(not(feature = "libseat"))]
    fn seat(&self) -> Seat {
        Seat::default()
    }
}

/// Whether vtium splits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// vtium runs as one process, and logs the line, if any.
    OneProcess(Option<String>),
    /// vtium runs as one process because a seat manager serves its seat,
    /// and logs the line.
    Seat(String),
    /// vtium starts a broker and a drawer that runs as the account. With
    /// `seatd_only`, vtium looked for seatd alone and found none, so it
    /// splits on the kernel's VT.
    Split { account: Account, seatd_only: bool },
}

/// vtium splits only when it runs as root, no seat manager serves its
/// seat, and the account `vtium` exists. A vtium started without root has
/// no privilege to drop, so it runs as one process and says nothing. A
/// vtium that would take its seat from seatd or logind runs as one process
/// and logs one line that says why, since the drawer does not yet take its
/// devices from a seat manager. A vtium started as root without the
/// account also runs as one process, and logs one line that names the
/// account.
///
/// References:
/// - ADR-1400 D4, "When vtium runs as one process": the three cases, and
///   the seat managers until the second slice.
pub fn plan(facts: &dyn Facts) -> Plan {
    if !facts.root() {
        return Plan::OneProcess(None);
    }
    let seat = facts.seat();
    if seat.served {
        return Plan::Seat(
            "A seat manager serves vtium's seat, so vtium runs as one process, as root: its privilege split does not work with a seat manager yet.".to_owned(),
        );
    }
    match facts.account(ACCOUNT) {
        Some(account) => Plan::Split {
            account,
            seatd_only: seat.seatd_only,
        },
        None => Plan::OneProcess(Some(format!(
            "The system account {ACCOUNT} does not exist, so vtium runs as one process, as root."
        ))),
    }
}

/// Logs what [`plan`] decides from `facts`, and returns the drawer's
/// account when vtium splits. A vtium that splits after it looked for
/// seatd alone and found none logs that once here. A vtium that runs as
/// one process logs it as it pins libseat to seatd, so the line never
/// comes twice.
pub(super) fn decide(facts: &dyn Facts) -> Option<Account> {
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
            seatd_only,
        } => {
            // vtium looked for seatd alone and found none, so it splits on
            // the kernel's VT, as vtium in one process runs on it then.
            #[cfg(feature = "libseat")]
            if seatd_only {
                log::info!(target: "seat", "{}", vtium_platform::seat::SEATD_ONLY);
            }
            #[cfg(not(feature = "libseat"))]
            let _ = seatd_only;
            Some(account)
        }
    }
}

/// Splits vtium when [`plan`] says so: starts the drawer, runs the broker
/// until the drawer ends, and returns the broker's exit status. Returns
/// `None` when vtium runs as one process.
pub fn split(args: &[OsString]) -> Option<u8> {
    let account = decide(&System)?;
    Some(match broker(args, &account) {
        Ok(status) => status,
        Err(e) => {
            log::error!(target: "broker", "vtium cannot start its drawing process: {e}");
            FAILURE
        }
    })
}
