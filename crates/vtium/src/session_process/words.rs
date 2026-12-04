//! Words of `session_process`: the log lines, errors and texts that its
//! files show a person.

use std::fmt;

/// An error line that `role` logs.
pub fn session_process_stops<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("vtium's session process stops: {e}"))
}

/// An error that `run` gives.
pub fn cannot_make_itself_dumpable(e: impl fmt::Display) -> String {
    format!("it cannot make itself not dumpable: {e}")
}

/// An error that `run` gives.
pub fn cannot_take_socket(e: impl fmt::Display) -> String {
    format!("it cannot take its socket: {e}")
}

/// An error that `run` gives.
pub const ROOT_PROCESS_PASSED_SOCKET: &str = "the root process passed no socket on descriptor 3";

/// An error that `run` gives.
pub const DESCRIPTOR_SOCKET: &str = "descriptor 3 is not its socket";

/// An error that `domain` gives.
pub fn kernel_reports_below_landlock(
    found: impl fmt::Display,
    floor_abi: impl fmt::Display,
) -> String {
    format!(
        "the kernel reports {found}, below landlock ABI {floor_abi}, whose scopes a session process needs"
    )
}

/// The landlock ABI `v` that the kernel reports, as
/// [`kernel_reports_below_landlock`] names it.
pub fn landlock_abi(v: impl fmt::Display) -> String {
    format!("landlock ABI {v}")
}

/// A kernel that reports no landlock ABI, with the error `e`, as
/// [`kernel_reports_below_landlock`] names it.
pub fn no_landlock_abi(e: impl fmt::Display) -> String {
    format!("no landlock ABI ({e})")
}

/// An error that `domain` gives.
pub const KERNEL_DID_ENFORCE_LANDLOCK: &str = "the kernel did not enforce its landlock domain";

/// An error that `domain` gives.
pub fn cannot_enter_landlock_domain(e: impl fmt::Display) -> String {
    format!("it cannot enter its landlock domain: {e}")
}

/// An error that `filter` gives.
pub fn cannot_build_seccomp_filter(e: impl fmt::Display) -> String {
    format!("it cannot build its seccomp filter: {e}")
}

/// An error that `filter` gives.
pub fn cannot_install_seccomp_filter(e: impl fmt::Display) -> String {
    format!("it cannot install its seccomp filter: {e}")
}

/// An error that `filter` gives.
#[cfg(not(feature = "session-processes"))]
pub const BUILDS_SECCOMP_FILTER_SESSION: &str =
    "vtium builds no seccomp filter for a session process on this architecture";

/// An error that `first_pty` gives.
pub const SOCKET_CLOSED_BEFORE_PTY: &str = "its socket closed before its pty came";

/// An error that `first_pty` gives.
pub fn first_message_pty(other: impl fmt::Debug) -> String {
    format!("its first message is not its pty: {other:?}")
}

/// An error that `first_pty` gives.
pub fn cannot_read_socket(e: impl fmt::Display) -> String {
    format!("it cannot read its socket: {e}")
}

/// An error that `wait` gives.
pub fn cannot_wait_socket(e: impl fmt::Display) -> String {
    format!("it cannot wait on its socket: {e}")
}
