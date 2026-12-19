//! Words of `survive`: the log lines, errors and texts that its
//! files show a person.

use std::fmt;

/// Text that `describe` shows or passes on.
pub fn head_console(head: impl fmt::Display, console: impl fmt::Display) -> String {
    format!("display-group {head}: console {console}")
}

/// Text that `describe` shows or passes on.
pub const SESSION_KEPT_UNDER_NAME: &str = "a session kept under a name that vtium does not know";

/// A warning that `start` logs.
pub fn cannot_start_hold_process<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot start vtium hold, the process that keeps the ptys of the sessions, so the sessions end if vtium restarts: {e}"
    ))
}

/// A warning that `IntoIterator::sync` logs.
pub fn keeps_copy_pty_keeper<R>(
    describe: impl fmt::Display,
    len: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{describe}: vtium keeps no copy of this pty, because vtium hold already holds {len} ptys. This session ends if vtium restarts."
    ))
}

/// A warning that `Ledger::give_up` logs.
pub fn can_longer_keep_sessions<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium can no longer keep the ptys of the sessions through a restart ({e}), so the sessions end if vtium restarts"
    ))
}

/// An error that `Client::connect_for` gives.
pub fn set_up_another_user(path: impl fmt::Display) -> String {
    format!("another user set up {path}")
}

/// An error that `run_dir` gives.
pub fn directory_only_user_can(dir: impl fmt::Display) -> String {
    format!("{dir} is not a folder that only the user of vtium can write")
}

/// An error line that `subcommand` logs.
pub const HOLD_TAKES_ARGUMENTS_STARTS: &str =
    "vtium hold takes no arguments. vtium starts vtium hold by itself.";

/// A warning that `subcommand` logs.
pub fn hold_cannot_lead_session<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium hold cannot lead a session of its own, so vtium hold stays in the session of vtium: {e}"
    ))
}

/// An error line that `subcommand` logs.
pub fn hold_has_socket_serve<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("vtium hold has no socket to serve: {e}"))
}

/// An error line that `subcommand` logs.
pub fn hold_stops<R>(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!("vtium hold stops: {e}"))
}

/// A warning that `Store::from_env` logs.
pub fn cannot_reach_systemds_notification<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot reach systemd's notification socket, so the sessions end if vtium restarts: {e}"
    ))
}

/// An error that `Store::send` gives.
pub fn systemd_takes_descriptor_named(name: impl fmt::Debug) -> String {
    format!("systemd takes no descriptor named {name:?}")
}

/// A warning that `Watchdog::systemd` logs.
pub fn cannot_reach_systemds_notification_2<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot reach systemd's notification socket, so systemd's watchdog may stop vtium: {e}"
    ))
}

/// A warning that `Watchdog::turn` logs.
pub fn cannot_tell_systemds_watchdog<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot tell systemd's watchdog that vtium runs, so systemd may stop vtium: {e}"
    ))
}

/// A warning that `Result::opened` logs.
pub fn cannot_tell_systemd_holds<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot tell systemd that vtium holds its VT, so the unit of vtium may never start: {e}"
    ))
}

/// A warning that `passed` logs.
pub const SYSTEMD_PASSED_DESCRIPTORS_ANOTHER: &str =
    "systemd passed descriptors to another process, so vtium takes none of them";

/// A warning that `passed` logs.
pub fn cannot_take_descriptors_systemd<R>(
    count: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot take the {count} descriptors that systemd passed: {e}"
    ))
}
