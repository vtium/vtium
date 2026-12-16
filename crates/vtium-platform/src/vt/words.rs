//! What vtium says about the VT it runs on and the VT broker: the errors
//! and notes of the kernel's VT calls, the tty and the kernel font, which
//! the console logs.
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

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub const VT_BUSY_SO_VTIUM_MISSES_ONE: &str = "the VT is busy, so vtium misses one of its events";

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn vtium_cannot_put_vt_modes_back(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("vtium cannot put the VT's modes back: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn vtium_cannot_let_vt_go_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("vtium cannot let the VT go: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn vtium_cannot_open_again_e(
    path: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("vtium cannot open {path} again: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn vtium_drawing_process_did_let_vt(
    as_millis: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "vtium revokes device access because the rendering process did not release the VT within {as_millis} ms"
    ))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub const VTIUM_STOPS_DRAWING_PROCESS_WHICH_DID: &str =
    "vtium stops the rendering process because it did not release the VT in time";

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn vtium_cannot_switch_vt_vt_drawing(
    vt: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "vtium cannot switch to VT {vt} for its rendering process: {e}"
    ))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub const VTIUM_DRAWING_PROCESS_HOLDS_NO_TTY: &str =
    "vtium's rendering process holds no tty of its VT";

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub const VTIUM_ROOT_PROCESS_CLOSED_SOCKET: &str = "vtium's root process has closed its socket";

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_tell_vtium_root_process_devices(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot tell vtium's root process that the devices are let go: {e}"
    ))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub const VTIUM_ROOT_PROCESS_LETS_VT_GO: &str =
    "vtium's root process lets the VT go at its bound, so the VT cannot be kept";

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_leave_vt_vt_target_e(
    num: impl fmt::Display,
    target: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot leave VT {num} for VT {target}: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub const VT_GRAPHICS_MODE_KERNEL_GIVES_FONT: &str =
    "the VT is in graphics mode, and the kernel gives a font only for a VT in text mode";

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn kernel_font_x_glyphs_past_font(
    f: &mut fmt::Formatter<'_>,
    width: impl fmt::Display,
    height: impl fmt::Display,
    charcount: impl fmt::Display,
    font_width_max: impl fmt::Display,
    font_pitch_tall: impl fmt::Display,
    font_glyphs_max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "the kernel's font is {width}x{height} with {charcount} glyphs, past {font_width_max} pixels wide, {font_pitch_tall} high or {font_glyphs_max} glyphs"
    )
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_read_vt_shown_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot read the VT shown: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_find_vt_screen_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot find the VT on screen: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_put_vt_num_graphics_mode(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot put VT {num} in graphics mode: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_take_vt_num_switching_e(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot take VT {num}'s switching: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_read_vt_num_keyboard_mode(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot read VT {num}'s keyboard mode: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn vt_num_keyboard_mode_kb_mode(
    num: impl fmt::Display,
    kb_mode: impl fmt::Debug,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "VT {num}'s keyboard mode was {kb_mode:?}, restoring K_UNICODE"
    ))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_set_vt_num_keyboard_k(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot set VT {num}'s keyboard to K_RAW: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_set_vt_num_keyboard_k_2(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot set VT {num}'s keyboard to K_OFF: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_read_vt_num_line_settings(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot read VT {num}'s line settings: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_silence_vt_num_tty_e(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot silence VT {num}'s tty: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_take_vt_num_what_again(
    num: impl fmt::Display,
    what: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot take VT {num}'s {what} again: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub const GRAPHICS_MODE: &str = "graphics mode";

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub const SILENT_TTY: &str = "silent tty";

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn vt_switching_vtium_taking(num: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!(
        "VT {num}'s switching was not vtium's, taking it"
    ))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn leaving_vt_though_ours(num: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("leaving VT {num} though it is not ours"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_answer_vt_release_e(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot answer VT {num}'s release: {e}"))
}

/// The warning when vtium takes the VT `num` again after it could not
/// answer the kernel's release, with where the VT is, `place`: one of the
/// two texts below. The console logs it.
pub fn taking_vt_again(
    num: impl fmt::Display,
    place: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("taking VT {num} again, {place}"))
}

/// Where a VT that vtium takes again is: still on the screen.
pub const STILL_SHOWN: &str = "still shown";

/// Where a VT that vtium takes again is: in the background.
pub const IN_THE_BACKGROUND: &str = "in the background";

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn input_vt_tty_taking_vt_again(num: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("input on VT {num}'s tty, taking the VT again"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn vt_shown_shown_no_release_vt(
    shown: impl fmt::Display,
    num: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "VT {shown} shown with no release of VT {num}, leaving it"
    ))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_reset_vt_num_what_e(
    num: impl fmt::Display,
    what: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot reset VT {num}'s {what}: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub const DISPLAY_TEXT_MODE: &str = "display to text mode";

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub const SWITCHING_VT_AUTO: &str = "switching to VT_AUTO";

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub const KEYBOARD_MODE: &str = "keyboard mode";

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub const LINE_SETTINGS: &str = "line settings";

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn entering_vt_though_ours(num: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("entering VT {num} though it is ours"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_enter_vt_e(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot enter VT {num}: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_leave_vt_vt_back_e(
    num: impl fmt::Display,
    back: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot leave VT {num} for VT {back}: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_take_vt_switching_e(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot take VT {num}'s switching: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_ring_vt_bell_e(
    num: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot ring VT {num}'s bell: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_ignore_signal_e(
    signal: impl fmt::Debug,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot ignore {signal:?}: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_watch_vt_shown_running_without(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot watch the VT shown, running without it: {e}"
    ))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_open_tty_e(
    path: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot open tty {path}: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_find_parent_tty_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot find a parent tty: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub fn cannot_get_unused_tty_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot get an unused tty: {e}"))
}

/// An error or a note about the VT that vtium runs on, which the console
/// logs.
pub const NO_UNUSED_TTY: &str = "no unused tty";
