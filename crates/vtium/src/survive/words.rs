//! Words of `survive`: the log lines, errors and texts that its
//! files show a person.

use std::fmt;

/// Text that `describe` shows or passes on.
pub fn head_console(head: impl fmt::Display, console: impl fmt::Display) -> String {
    format!("head {head}: console {console}")
}

/// Text that `describe` shows or passes on.
pub const SESSION_KEPT_UNDER_NAME: &str = "a session kept under a name vtium does not know";

/// A warning that `start` logs.
pub fn cannot_start_hold_process<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot start vtium hold, the process that keeps the sessions' ptys, so the sessions end if vtium restarts: {e}"
    ))
}

/// A warning that `IntoIterator::sync` logs.
pub fn keeps_copy_pty_keeper<R>(
    describe: impl fmt::Display,
    len: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{describe}: vtium keeps no copy of its pty, as the keeper holds {len} already, so its session ends if vtium restarts"
    ))
}

/// A warning that `Ledger::give_up` logs.
pub fn can_longer_keep_sessions<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium can no longer keep the sessions' ptys through a restart ({e}), so the sessions end if vtium restarts"
    ))
}

/// Text that `serve_one` shows or passes on.
pub fn kept_name(name: impl fmt::Display) -> String {
    format!("kept {name}")
}

/// An error that `Client::connect_for` gives.
pub fn set_up_another_user(path: impl fmt::Display) -> String {
    format!("{path} was set up by another user")
}

/// Text that `Client::keep` shows or passes on.
pub fn keep_name(name: impl fmt::Display) -> String {
    format!("keep {name}")
}

/// Text that `Client::forget` shows or passes on.
pub fn forget_name(name: impl fmt::Display) -> String {
    format!("forget {name}")
}

/// An error that `run_dir` gives.
pub fn directory_only_user_can(dir: impl fmt::Display) -> String {
    format!("{dir} is not a directory that only vtium's user can write")
}

/// An error line that `subcommand` logs.
pub const HOLD_TAKES_ARGUMENTS_STARTS: &str =
    "vtium hold takes no arguments; vtium starts it on its own";

/// A warning that `subcommand` logs.
pub fn hold_cannot_lead_session<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium hold cannot lead a session of its own, so it stays in vtium's: {e}"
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
        "cannot reach systemd's notification socket, so the sessions end if vtium restarts: {e}"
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
        "vtium cannot reach systemd's notification socket, so systemd's watchdog may stop it: {e}"
    ))
}

/// A warning that `Watchdog::turn` logs.
pub fn cannot_tell_systemds_watchdog<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot tell systemd's watchdog that it runs, so systemd may stop it: {e}"
    ))
}

/// A warning that `Result::opened` logs.
pub fn cannot_tell_systemd_holds<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot tell systemd that it holds its VT, so its unit may never start: {e}"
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
        "cannot take the {count} descriptors systemd passed: {e}"
    ))
}
