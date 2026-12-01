//! The privilege split's lines in the journal that a person reads after a
//! start: why vtium runs as one process where it would split, why the root
//! process refuses a request of the drawing process in seat mode, and why
//! the drawing process stops when seatd does not answer it.

/// The journal line of a vtium started as root on a machine without the
/// system account `account`, which runs as one process.
pub fn no_account(account: &str) -> String {
    format!("The system account {account} does not exist, so vtium runs as one process, as root.")
}

/// The journal line of a vtium started as root where seatd serves the
/// seat and the system account `account`, which the drawing process runs
/// as, may not connect to seatd's socket. vtium then runs as one process.
pub fn seatd_unreachable(account: &str) -> String {
    format!(
        "The system account {account} cannot connect to seatd's socket, so vtium runs as one process, as root. Add the account {account} to the group of seatd's socket, as vtium's package does."
    )
}

/// The journal line, written once, when the drawing process asks the root
/// process in seat mode to open a device or to take DRM master, which
/// seatd serves there.
pub const SEAT_MODE_REFUSES: &str = "In seat mode vtium's root process opens no device and takes no DRM master, because seatd serves them, so it refuses the drawing process's request.";

/// The journal line of a drawing process in seat mode that seatd does not
/// answer, which stops, so the root process exits with a failure.
pub const NO_SEATD: &str = "seatd does not answer vtium's drawing process, so the drawing process cannot take its seat and stops.";
