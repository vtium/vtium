//! The words of the files at the crate's root that a person reads: the
//! errors and notes of the seat, udev, ptys, power and the passed
//! descriptors, which the console logs, and the errors of the PAM session
//! that vtium's root process opens (`pam`), which vtium logs when the
//! session cannot open or close.
//!
//! A function for a log line takes the log call last, as `out`, and hands
//! it the text: `words::name(.., crate::log_to::warn("vt"))` logs a line
//! under the target `vt`. The logger formats the text once, as a
//! `log::warn!` at the call site would, and no `String` is made for it.

use std::fmt;

#[cfg(feature = "pam")]
use std::ffi::c_int;

/// A PAM call that failed, with what libpam said: the error of a session
/// that did not open or close.
#[cfg(feature = "pam")]
pub fn pam_failed(call: &str, why: &str) -> String {
    format!("PAM's {call} failed: {why}")
}

/// libpam itself could not be opened or lacks a call vtium makes.
#[cfg(feature = "pam")]
pub fn pam_unloaded(library: &str, why: &str) -> String {
    format!("{library} cannot be used: {why}")
}

/// libpam's own words for an answer that is not success, with the
/// answer's number, which security/_pam_types.h names.
#[cfg(feature = "pam")]
pub fn pam_answer(code: c_int, said: &str) -> String {
    format!("{said} (PAM answer {code})")
}

/// A name or variable that holds a NUL byte, which no PAM call can take.
#[cfg(feature = "pam")]
pub fn pam_nul(name: &str) -> String {
    format!("{name:?} contains a NUL byte, which PAM does not accept")
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub const PASSED_DESCRIPTORS_WERE_ALREADY_TAKEN: &str = "the passed descriptors were already taken";

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub fn cannot_mark_inherited_descriptors_close_exec(e: impl fmt::Display) -> String {
    format!("cannot mark the inherited descriptors close-on-exec: {e}")
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub fn cannot_unmap_framebuffer_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot unmap a framebuffer: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub const ECHO_MEM_SYS_POWER_STATE: &str = "echo mem > /sys/power/state";

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub fn write_sys_power_state_failed_status(
    status: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "the write to /sys/power/state failed: {status}"
    ))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub const SESSION_PTY_ENDED: &str = "the session on the pty has ended";

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub fn cannot_set_size_session_taken_back(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot set the size of a session taken back: {e}"
    ))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub const THREAD_STARTS_SESSION_ENDED: &str = "the thread that starts the session ended";

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub fn sigrtmin_offset_past_sigrtmax(offset: impl fmt::Display) -> String {
    format!("SIGRTMIN+{offset} exceeds SIGRTMAX")
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn libseat_seat_library_reports_error_text(text: impl fmt::Display) -> String {
    format!("libseat, the seat library, reports an error: {text}")
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub const VTIUM_NO_LOGIND_SESSION_OWN_SO: &str = "vtium is in no logind session of its own, so it does not take the seat from logind, and it uses the kernel's VT";

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub const VTIUM_NO_LOGIND_SESSION_OWN_SO_2: &str = "vtium is in no logind session of its own, so it takes the seat from seatd alone, and never from logind";

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_close_through_seat_manager_e(
    path: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot close {path} through the seat manager: {e}"
    ))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_read_vt_shown_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot read the VT shown: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn vtium_cannot_watch_which_vt_shown(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "vtium cannot watch which VT is shown, so it cannot tell when seatd can give it the seat: {e}"
    ))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_open_seat_after_tries_e(
    saturating_add: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot open the seat after {saturating_add} tries: {e}"
    ))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_watch_seat_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot watch the seat: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn seat_manager_connection_failed_e(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("the seat manager's connection failed: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_let_seat_go_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot let the seat go: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_open_through_seat_manager_after(
    path: impl fmt::Display,
    tried: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot open {path} through the seat manager after {tried} tries: {e}"
    ))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_set_seat_timer_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot set the seat's timer: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_put_vt_num_graphics_mode(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot put VT {num} in graphics mode: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_turn_vt_num_keyboard_off(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot turn VT {num}'s keyboard off: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_restore_vt_num_keyboard_mode(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot restore VT {num}'s keyboard mode: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_put_vt_num_back_text(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot put VT {num} back in text mode: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_enter_vt_num_e(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot enter VT {num}: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(all(feature = "libseat", feature = "split"))]
pub fn cannot_switch_vt_target_e(
    target: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot switch to VT {target}: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_switch_session_target_e(
    target: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot switch to session {target}: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_ring_vt_num_bell_e(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot ring VT {num}'s bell: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_open_through_seat_manager_after_2(
    node: impl fmt::Display,
    tried: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot open {node} through the seat manager after {tried} tries: {e}"
    ))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "libseat")]
pub fn cannot_close_through_seat_manager_e_2(
    node: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot close {node} through the seat manager: {e}"
    ))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "split")]
pub const CHARACTER_DEVICE: &str = "it is not a character device";

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "split")]
pub fn major_number_major_drm_card_framebuffer(
    f: &mut fmt::Formatter<'_>,
    major: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "its major number {major} is not a DRM card's, a framebuffer's or an input device's"
    )
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "split")]
pub fn name_drm_card_framebuffer_event_device(
    f: &mut fmt::Formatter<'_>,
    name: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{name} is not a DRM card, a framebuffer or an event device"
    )
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "split")]
pub fn belongs_seat_seat(f: &mut fmt::Formatter<'_>, seat: impl fmt::Display) -> fmt::Result {
    write!(f, "it belongs to seat {seat}")
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "split")]
pub const UDEV_TAGGED_SEAT_DEVICE: &str = "udev has not tagged it as a seat's device";

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "split")]
pub const CHANGED_WHILE_VTIUM_OPENED: &str = "it changed while vtium opened it";

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
#[cfg(feature = "split")]
pub fn vtium_does_open_drawing_process_because(
    path: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "vtium does not open {path} for its rendering process, because {why}"
    ))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub fn left_out_sysfs_name_past_bound(
    name: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("left out the sysfs {name} past the bound"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub fn left_out_dropped_udev_properties_past(
    dropped: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "left out {dropped} udev properties past the bounds"
    ))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub fn cannot_get_driver_e(
    node: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot get the driver of {node}: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub fn cannot_read_id_e(
    node: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot read the id of {node}: {e}"))
}

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub const VESA_VGA: &str = "VESA VGA";

/// An error or a note of vtium's platform layer about the seat, udev, a pty
/// or power, which the console logs.
pub const UDEV_MONITOR_CLOSED: &str = "the udev monitor closed";
