//! Words the seat logs for a reload of vtium.conf: why a reload changed
//! nothing, each changed key that waits, the keymap a reload could not
//! compile, a word to systemd that did not go out, and a control socket
//! the loop cannot watch.

/// The log line of a reload that changed nothing because vtium.conf has
/// an error that drops something. The lines before it name the error.
pub const RELOAD_INVALID: &str = "vtium.conf was not reloaded: the file has an error that drops part of it, so the running configuration stays. The lines above name the error.";

/// The log line of a reload that changed nothing because vtium cannot
/// read vtium.conf or does not trust it. The lines before it say why.
pub const RELOAD_UNTRUSTED: &str = "vtium.conf was not reloaded: vtium cannot read the file or does not trust it, so the running configuration stays. The lines above say why.";

/// The log line of a reload that changed nothing because vtium.conf is
/// gone.
pub const RELOAD_MISSING: &str =
    "vtium.conf was not reloaded: there is no such file, so the running configuration stays.";

/// The log line of a reload that changed nothing because vtium.conf
/// states an open policy while a closed one runs.
pub const RELOAD_CLOSED_POLICY: &str = "vtium.conf was not reloaded: the file states an open policy while a closed one runs, and only a restart of vtium moves from closed to open.";

/// The log line of a reload that applied vtium.conf.
pub const RELOADED: &str = "vtium.conf was reloaded.";

/// The log line of a reload under the privilege split whose vtium.conf
/// the drawing process cannot read from the sealed file its root process
/// passed, with `error`, why. Nothing changes.
#[cfg(feature = "split")]
pub fn reload_not_read(error: &std::io::Error) -> String {
    format!(
        "vtium.conf was not reloaded: vtium's drawing process cannot read the file its root process passed, so the running configuration stays: {error}"
    )
}

/// The log line of a reload under the privilege split whose outcome the
/// drawing process cannot send to its root process, with `error`, why.
#[cfg(feature = "split")]
pub fn reload_not_answered(error: &std::io::Error) -> String {
    format!(
        "vtium's drawing process cannot tell its root process what the reload of vtium.conf did: {error}"
    )
}

/// The log line of a reload whose `xkb-*` keys name a keymap that does
/// not compile.
pub const KEYMAP_KEPT: &str = "The keyboard layout stays as it was: the xkb keys in vtium.conf name a keymap that does not compile.";

/// The log line for the key `key`, which a reload changed, and which
/// takes effect at each console's next session.
pub fn waits_for_next_session(key: &str) -> String {
    format!("{key} changed and takes effect at each console's next session.")
}

/// The log line for the key `key`, which a reload changed, and which
/// takes effect only when vtium starts again.
pub fn waits_for_restart(key: &str) -> String {
    format!("{key} changed and takes effect only when vtium starts again.")
}

/// The log line for the head `head`, which a reload removed or renamed
/// while it holds sessions, and which keeps running as it was configured
/// until its last session ends.
pub fn waits_for_sessions_end(head: &str) -> String {
    format!(
        "head {head} is gone from vtium.conf, but it keeps running as it was until its last session ends."
    )
}

/// The log line for the head `head`, which a reload kept for its
/// sessions, once its last session has ended: its displays and inputs
/// follow the reloaded rules from then on.
pub fn kept_head_ends(head: &str) -> String {
    format!(
        "The last session of head {head} ended, so vtium places its displays and inputs by the reloaded vtium.conf."
    )
}

/// The log line of a reload that could not tell systemd that it began or
/// ended, with `error`, why the notification socket refused it.
pub fn systemd_not_told(error: &std::io::Error) -> String {
    format!("systemd was not told of the reload of vtium.conf, which goes on: {error}")
}

/// The log line at the start of a vtium whose unit names a notification
/// socket that cannot be opened, with `error`, why.
pub fn systemd_unreachable(error: &std::io::Error) -> String {
    format!(
        "systemd's notification socket cannot be opened, so systemd is not told when vtium reloads vtium.conf: {error}"
    )
}

/// The log line at the start of a vtium whose loop cannot watch its
/// control socket, with `error`, why.
pub fn control_unwatched(error: &std::io::Error) -> String {
    format!(
        "vtium cannot watch its control socket, so vtium reload cannot reach it, and SIGHUP still reloads it: {error}"
    )
}
