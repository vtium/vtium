//! The privilege split's lines in the journal that a person reads after a
//! start: why vtium runs as one process where it would split, why the root
//! process refuses a request of the drawing process in seat mode, why the
//! drawing process stops when its seat manager does not answer it, why
//! the drawing process's greeter session does not open under logind, and
//! why a reload changed nothing or did not reach systemd.

/// The journal line of a vtium started as root on a machine without the
/// system account `account`, which runs as one process.
pub fn no_account(account: &str) -> String {
    format!("The system account {account} does not exist, so vtium runs as one process, as root.")
}

/// The journal line of a vtium started as root on a kernel below vtium's
/// floor, which runs as one process: `abi` is the kernel's answer to
/// landlock's version query, the highest ABI it supports or the error
/// that says it has no landlock.
///
/// References:
/// - ADR-1400 D4, "The kernel floor": one line that says the kernel is
///   below the floor and names the landlock ABI it found.
pub fn below_floor(abi: &std::io::Result<u32>) -> String {
    let found = match abi {
        Ok(v) => format!("landlock ABI {v}"),
        Err(e) => format!("no landlock ABI ({e})"),
    };
    format!(
        "This kernel is below vtium's floor: it reports {found}, and vtium splits only from landlock ABI {}, of Linux 6.12, with landlock among the active security modules. So vtium runs as one process, as root.",
        vtium_platform::landlock::FLOOR_ABI
    )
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
/// `manager`, seatd or logind, serves there.
pub fn seat_mode_refuses(manager: &str) -> String {
    format!(
        "In seat mode vtium's root process opens no device and takes no DRM master, because {manager} serves them, so it refuses the drawing process's request."
    )
}

/// The journal line of a drawing process in seat mode that `manager`,
/// seatd or logind, does not answer, which stops, so the root process
/// exits with a failure.
pub fn no_seat_manager(manager: &str) -> String {
    format!(
        "{manager} does not answer vtium's drawing process, so the drawing process cannot take its seat and stops."
    )
}

/// The journal line of a vtium started as root in a logind session of its
/// own, as seat mode's unit for one process, `vtium-seat@.service`, opens
/// it. That session serves its seat, and vtium runs as one process.
pub const ONE_PROCESS_SEAT_UNIT: &str = "vtium runs in a logind session of its own, as on seat mode's unit vtium-seat@.service, so it takes its seat from that session and runs as one process, as root. On vtium-seat-split@.service, vtium runs in seat mode as a root process and a drawing process.";

/// Why the drawing process's greeter session did not open: the worker
/// that opens it gave no answer in time.
pub const GREETER_NO_ANSWER: &str =
    "the process that opens the drawing process's logind session gave no answer";

/// Why the drawing process's greeter session did not open: the worker's
/// answer was not one vtium reads.
pub const GREETER_GARBLED: &str =
    "the process that opens the drawing process's logind session gave an answer vtium cannot read";

/// Why the drawing process's greeter session did not open: PAM refused it,
/// as `why` says.
pub fn greeter_refused(why: &str) -> String {
    format!("PAM did not open the drawing process's logind session: {why}")
}

/// The journal line of the worker that opens the greeter session, started
/// without a VT's number or without its socket.
pub const GREETER_NO_VT: &str = "vtium's greeter worker needs a VT's number and its socket to vtium's root process, which vtium's root process gives it; it is not run by hand.";

/// The journal line of a root process whose drawing process's greeter
/// session does not open, `why`, which then exits with a failure.
pub fn no_greeter(why: &str) -> String {
    format!(
        "vtium cannot open the logind session its drawing process takes the seat from, so vtium stops: {why}"
    )
}

/// The journal line of a root process whose drawing process's greeter
/// session ended while the drawing process ran, which then stops the
/// drawing process and exits with a failure.
pub const GREETER_ENDED: &str = "The logind session that vtium's drawing process takes the seat from has ended, so vtium stops its drawing process.";

/// The log's line for a session on `place` that runs in the scope `unit`,
/// as vtium in one process writes it.
pub fn in_scope(place: &str, unit: &str) -> String {
    format!("The session on {place} runs in the systemd scope {unit}.")
}

/// The log's line for a session on `place` that the root process cannot
/// move into a scope of its own, because of `why`. The session then
/// starts in vtium's unit, outside every logind session, where
/// `pam_systemd` still gives it a logind session of its own.
pub fn no_scope(place: &str, why: &str) -> String {
    format!(
        "The session on {place} starts without a systemd scope of its own: vtium cannot move it into one, because {why}. It starts in vtium's unit, where logind still gives it a logind session of its own."
    )
}

/// The journal line of a reload whose vtium.conf holds more bytes than
/// the order to the drawing process can carry, so nothing changes.
pub const RELOAD_TOO_LONG: &str = "vtium.conf was not reloaded: the file is longer than vtium reads, so the running configuration stays.";

/// The journal line of a reload whose vtium.conf the root process cannot
/// hand to the drawing process, because of `why`, so nothing changes.
pub fn reload_not_passed(why: &std::io::Error) -> String {
    format!(
        "vtium.conf was not reloaded: vtium's root process cannot hand the file to its drawing process, so the running configuration stays: {why}"
    )
}

/// The journal line of a reload that the drawing process did not apply,
/// though the root process found that the file applies, with the
/// drawing process's answer, `answer`.
pub fn drawer_not_applied(answer: &str) -> String {
    format!(
        "vtium's drawing process did not apply the reloaded vtium.conf, so its screens keep the running configuration. Its answer is: {answer}"
    )
}

/// The journal line of a reload that cannot tell systemd that it began
/// or ended, because of `why`. The reload goes on.
pub fn systemd_not_told(why: &std::io::Error) -> String {
    format!(
        "vtium cannot tell systemd that a reload began or ended, so systemctl may show the wrong state: {why}"
    )
}

/// The journal line of a reload that SIGHUP or a request asked for while
/// a trial of a new configuration runs, so nothing changes.
pub const RELOAD_TRIAL_RUNNING: &str = "vtium.conf was not reloaded, because vtium is trying a new configuration. Reload again once the trial has ended.";

/// The journal line of a trial asked for when no candidate is staged in
/// the VT's run directory, or the staged files fail the check.
pub const NO_CANDIDATE: &str = "vtium did not try a new configuration, because none is staged in its run directory's trial folder, or the staged files are not owned by root alone.";

/// The journal line of a trial whose candidate, the vtium.conf at `path`,
/// would not apply as a reload, so nothing changes.
pub fn not_tried(path: &std::path::Path) -> String {
    let path = path.display();
    format!(
        "vtium did not try the configuration in {path}, because it would not apply as a reload of vtium.conf. vtium check-config {path} says why."
    )
}

/// The journal line of a trial whose candidate the root process cannot
/// hand to the drawing process, because of `why`, so nothing changes.
pub fn trial_not_passed(why: &std::io::Error) -> String {
    format!(
        "vtium did not try a new configuration: vtium's root process cannot hand the file to its drawing process: {why}"
    )
}

/// The journal line of a trial that the drawing process did not start,
/// with its answer, `answer`, so nothing changes.
pub fn drawer_not_tried(answer: &str) -> String {
    format!(
        "vtium's drawing process did not try the new configuration, so nothing changed. Its answer is: {answer}"
    )
}

/// The log line of a `revert` that ends a trial.
pub const REVERT_ASKED: &str = "vtium was asked to revert the new configuration it is trying.";

/// The journal line of a trial whose connection closed before
/// vtium-config installed the new configuration.
pub const TRIAL_CLOSED: &str = "The connection that asked for the trial of a new configuration closed before the configuration was installed, so vtium goes back.";

/// The log line of a root process whose loop cannot watch its control
/// socket, with `why`.
pub fn control_unwatched(why: &std::io::Error) -> String {
    format!(
        "vtium's root process cannot watch its control socket, so vtium reload cannot reach it, and SIGHUP still reloads it: {why}"
    )
}

/// The journal line of a session process that died and starts again, on
/// the same pty master with a blank terminal, while its console's session
/// runs on.
#[cfg(feature = "session-processes")]
pub fn session_process_restarted(
    console: &super::protocol::ConsoleRef,
    status: super::protocol::Status,
) -> String {
    format!(
        "head {}: console {}: the session process ended ({status:?}), so vtium starts it again with a blank screen. The session runs on.",
        console.head.as_str(),
        console.console
    )
}

/// The journal line of a session process that ended too soon after its
/// start too many times running, so vtium does not start it again.
#[cfg(feature = "session-processes")]
pub fn session_process_too_quick(console: &super::protocol::ConsoleRef) -> String {
    format!(
        "head {}: console {}: the session process ended within {} s of its start {} times running, so vtium does not start it again.",
        console.head.as_str(),
        console.console,
        vtium::respawn::QUICK.as_secs(),
        vtium::respawn::QUICK_RESTARTS.saturating_add(1)
    )
}
