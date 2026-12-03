//! What vtium says about logind: the errors and notes of the session, its
//! scope, localed and following the seat's active session, which the
//! console logs.
//!
//! A function for a log line takes the log call last, as `out`, and hands
//! it the text: `words::name(.., crate::log_to::warn("vt"))` logs a line
//! under the target `vt`. The logger formats the text once, as a
//! `log::warn!` at the call site would, and no `String` is made for it.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.
//! - ADR-1514 D6: what moving the console's words may cost its binary.

use std::fmt;

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn keyboard_layout_stays_localed_announced_new(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "The keyboard layout stays as it is. localed announced a new layout, but vtium cannot read it: {e}."
    ))
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn keymap_file(path: impl fmt::Display) -> String {
    format!("the keymap file {path}")
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn layout_model_variant_options(
    layout: impl fmt::Debug,
    model: impl fmt::Debug,
    variant: impl fmt::Debug,
    options: impl fmt::Debug,
) -> String {
    format!("layout {layout:?}, model {model:?}, variant {variant:?} and options {options:?}")
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub const BUILT_KEYMAP: &str = "its built-in keymap";

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn console_keymap_keymap_etc_vconsole_conf(keymap: impl fmt::Display) -> String {
    format!("the console keymap {keymap} in /etc/vconsole.conf")
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub const XKB_DEFAULT_BECAUSE_SYSTEM_SETS_NONE: &str =
    "xkb's default, because the system sets none";

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn cannot_bound_bus_answer(errno: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot bound the bus's answer: {errno}"))
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn cannot_bound_localed_answer(n: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot bound localed's answer: {n}"))
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn system_keyboard_layout_read_because_localed(
    name: impl fmt::Display,
    message: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "The system's keyboard layout is not read, because localed refused: {name}: {message}. vtium uses xkb's default layout unless vtium.conf sets one."
    ))
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub const SYSTEMD_INIT_PROCESS: &str = "systemd is not the init process";

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn there_no_system_bus_e(f: &mut fmt::Formatter<'_>, e: impl fmt::Display) -> fmt::Result {
    write!(f, "there is no system bus: {e}")
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn systemd_answered_name(f: &mut fmt::Formatter<'_>, name: impl fmt::Display) -> fmt::Result {
    write!(f, "systemd answered {name}")
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn systemd_answered_name_message(
    f: &mut fmt::Formatter<'_>,
    name: impl fmt::Display,
    message: impl fmt::Display,
) -> fmt::Result {
    write!(f, "systemd answered {name}: {message}")
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub const SYSTEM_BUS_DID_ANSWER_TIME: &str = "the system bus did not answer in time";

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn systemd_did_start_scope_within_seconds(
    f: &mut fmt::Formatter<'_>,
    as_secs: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "systemd did not start the scope within {as_secs} seconds, so vtium cancelled its job"
    )
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn systemd_did_start_scope_within_seconds_2(
    f: &mut fmt::Formatter<'_>,
    as_secs: impl fmt::Display,
    why: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "systemd did not start the scope within {as_secs} seconds, and vtium could not cancel its job ({why}), so the session may still move into the scope later"
    )
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn systemd_job_scope_ended_result(
    f: &mut fmt::Formatter<'_>,
    result: impl fmt::Display,
) -> fmt::Result {
    write!(f, "systemd's job for the scope ended {result}")
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn login_vtium_started_process_pid(pid: impl fmt::Display) -> String {
    format!("The login vtium started as process {pid}")
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub const SYSTEMD_DID_ANSWER_REQUEST_TIME: &str =
    "systemd did not answer the request for it in time";

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn no_system_bus_e(f: &mut fmt::Formatter<'_>, e: impl fmt::Display) -> fmt::Result {
    write!(f, "no system bus: {e}")
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn logind_bus_name(f: &mut fmt::Formatter<'_>, name: impl fmt::Display) -> fmt::Result {
    write!(f, "logind is not on the bus ({name})")
}

/// An error or a note about logind and vtium's session, which the console
/// logs.
pub fn cannot_bound_logind_answer(n: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot bound logind's answer: {n}"))
}
