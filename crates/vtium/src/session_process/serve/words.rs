//! Words of `session_process::serve`: the log lines, errors and texts that its
//! files show a person.

use std::fmt;

/// An error that `serve` gives.
pub fn cannot_read_ptys_size(e: impl fmt::Display) -> String {
    format!("it cannot read its pty's size: {e}")
}

/// An error that `serve` gives.
pub fn cannot_make_loop(e: impl fmt::Display) -> String {
    format!("it cannot make its loop: {e}")
}

/// An error that `serve` gives.
pub fn cannot_watch_socket(e: impl fmt::Display) -> String {
    format!("it cannot watch its socket: {e}")
}

/// An error that `serve` gives.
pub fn loop_failed(e: impl fmt::Display) -> String {
    format!("its loop failed: {e}")
}

/// An error that `new_screen` gives.
pub fn cannot_make_screen_file(e: impl fmt::Display) -> String {
    format!("it cannot make its screen file: {e}")
}

/// An error that `new_screen` gives.
pub fn cannot_send_screen_file(e: impl fmt::Display) -> String {
    format!("it cannot send its screen file: {e}")
}

/// Text that `Serve::send` shows or passes on.
pub fn cannot_send_compositor(e: impl fmt::Display) -> String {
    format!("it cannot send to the compositor: {e}")
}

/// Text that `Serve::read` shows or passes on.
pub fn cannot_read_socket(e: impl fmt::Display) -> String {
    format!("it cannot read its socket: {e}")
}

/// Text that `Serve::start` shows or passes on.
pub fn cannot_run_consoles_pty(e: impl fmt::Display) -> String {
    format!("it cannot run its console's pty: {e}")
}

/// A warning that `Serve::size` logs.
pub fn session_process_cannot_set<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's session process cannot set its pty's size: {e}"
    ))
}

/// Text that `Serve::frame` shows or passes on.
pub fn cannot_write_screen_file(e: impl fmt::Display) -> String {
    format!("it cannot write its screen file: {e}")
}
