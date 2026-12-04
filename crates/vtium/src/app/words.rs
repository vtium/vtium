//! Words the seat logs for a reload of vtium.conf: why a reload changed
//! nothing, each changed key that waits, the keymap a reload could not
//! compile, a word to systemd that did not go out, and a control socket
//! the loop cannot watch. Words it logs for a trial of a new
//! configuration: the trial's start, a candidate not tried or not found,
//! one refused because nothing would start vtium again, its countdown
//! shown, a blank it holds off, the person's `k`, going back and why, by a
//! restart included, and keeping.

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

/// The log line of a reload that changed nothing because a trial of a
/// new configuration runs.
pub const RELOAD_TRIAL_RUNNING: &str = "vtium.conf was not reloaded, because vtium is trying a new configuration. Reload again once the trial has ended.";

/// The log line of a trial that began, with `path`, the vtium.conf vtium
/// tries.
pub fn trying(path: &std::path::Path) -> String {
    let path = path.display();
    format!(
        "vtium is trying the configuration in {path}. It goes back to the configuration it ran before unless the trial is kept."
    )
}

/// The log line of a trial vtium did not begin, with `path`, the
/// vtium.conf it was given, which would not apply as a reload.
pub fn not_tried(path: &std::path::Path) -> String {
    let path = path.display();
    format!(
        "vtium did not try the configuration in {path}, because it would not apply as a reload of vtium.conf. vtium check-config {path} says why."
    )
}

/// The log line of a trial or a preview whose countdown's notice the
/// displays show, from which its count runs.
pub const TRIAL_SHOWN: &str = "The countdown of the new configuration's trial is on screen: k keeps the configuration, and any other key goes back.";

/// The log line of a blank asked for from outside while a trial runs,
/// which vtium drops, since the person has to see the countdown.
pub const BLANK_IN_TRIAL: &str =
    "The displays were not blanked, because vtium is trying a new configuration.";

/// The log line of a trial that ended by going back.
pub const WENT_BACK: &str = "vtium went back to the configuration it ran before the trial.";

/// The log line of a trial or a preview asked for on the control socket
/// with no candidate staged, or one that fails the ownership check.
pub const NO_CANDIDATE: &str = "vtium did not try a new configuration, because none is staged in its run directory's trial folder, or the staged files are not owned by root alone.";

/// The log line of a trial that a person kept with `k`, which runs until
/// vtium-config has installed it.
pub const TRIAL_K: &str =
    "The new configuration was kept with k. vtium runs it until vtium-config has installed it.";

/// The log line of a trial ended by a request to revert.
pub const REVERT_ASKED: &str = "vtium was asked to revert the new configuration it is trying.";

/// The log line of a trial whose connection closed before vtium-config
/// installed the new configuration.
pub const TRIAL_CLOSED: &str = "The connection that asked for the trial of a new configuration closed before the configuration was installed, so vtium goes back.";

/// The log line of a trial or a preview whose time ran out.
pub const TRIAL_TIMED_OUT: &str =
    "The trial of a new configuration was not ended in time, so vtium goes back.";

/// The log line of a trial that ended with the new configuration kept.
pub const TRIAL_KEPT: &str = "vtium keeps the configuration it tried.";

/// The log line of a trial that goes back by a restart, because the new
/// configuration closed the policy that was open, with `supervisor`, the
/// name of what starts vtium again.
pub fn back_by_restart(supervisor: &str) -> String {
    format!(
        "vtium goes back to the configuration it ran before the trial by a restart, because the new configuration closed the policy, which stays closed while vtium runs. vtium exits with status 100, the sessions keep running, and {supervisor} starts vtium again with the installed vtium.conf."
    )
}

/// The log line of a trial vtium did not begin, with `path`, the
/// vtium.conf it was given, which would close the open policy while no
/// supervisor starts vtium again after it exits.
pub fn no_supervisor(path: &std::path::Path) -> String {
    let path = path.display();
    format!(
        "vtium did not try the configuration in {path}, because it closes the open policy, and only a restart of vtium could go back from it. No supervisor that vtium knows starts vtium again: systemd, runsv, s6-supervise, supervise-daemon or init."
    )
}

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

/// The log line of a trial under the privilege split whose vtium.conf the
/// drawing process cannot read from the sealed file its root process
/// passed, with `error`, why. Nothing changes.
#[cfg(feature = "split")]
pub fn trial_not_read(error: &std::io::Error) -> String {
    format!(
        "vtium did not try a new configuration: vtium's drawing process cannot read the file its root process passed: {error}"
    )
}

/// The log line of a trial under the privilege split whose staged files
/// the drawing process does not find as its root process found them: a
/// batch file staged or not, or files that fail the check. Nothing
/// changes.
#[cfg(feature = "split")]
pub const TRIAL_NOT_AS_STAGED: &str = "vtium did not try a new configuration, because its drawing process does not find the staged files as its root process found them.";

/// The log line of a trial under the privilege split that the drawing
/// process cannot serve, because it cannot make or watch the connection
/// that carries the trial's answers, with `error`, why. Nothing changes.
#[cfg(feature = "split")]
pub fn trial_not_served(error: &str) -> String {
    format!(
        "vtium did not try a new configuration, because its drawing process cannot carry the trial's answers to its root process: {error}"
    )
}

/// The log line of a trial under the privilege split whose step the
/// drawing process cannot tell its root process, with `error`, why.
#[cfg(feature = "split")]
pub fn trial_not_answered(error: &std::io::Error) -> String {
    format!(
        "vtium's drawing process cannot tell its root process how the trial of a new configuration goes: {error}"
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
