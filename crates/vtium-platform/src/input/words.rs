//! What vtium says about input devices: the errors and notes of evdev, the
//! keyboard's keymap, the pointer and the input link, which the console
//! logs.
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

/// An error or a note about an input device, which the console logs.
pub fn short_input_event_len_bytes(len: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("a short input_event: {len} bytes"))
}

/// An error or a note about an input device, which the console logs.
pub fn cannot_compile_keymap_taking_syst(
    model: impl fmt::Display,
    layout: impl fmt::Display,
    variant: impl fmt::Display,
    options: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot compile the keymap ({model}, {layout}, {variant}, {options}), taking the system's default"
    ))
}

/// An error or a note about an input device, which the console logs.
pub const CANNOT_COMPILE_DEFAULT_KEYMAP_TAKING_BUILT: &str =
    "cannot compile the default keymap, taking the built-in one";

/// An error or a note about an input device, which the console logs.
pub fn cannot_read_compose_file_e(
    path: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot read the compose file {path}: {e}"))
}

/// An error or a note about an input device, which the console logs.
pub const CANNOT_PARSE_COMPOSE_FILE_TAKING_LOCALE: &str =
    "cannot parse the compose file, taking the locale's";

/// An error or a note about an input device, which the console logs.
pub const CANNOT_LOAD_LOCALE_COMPOSE_TABLE_COMPOSE: &str =
    "cannot load the locale's compose table, compose is off";

/// An error or a note about an input device, which the console logs.
pub const KEYBOARD_LAYOUTS_MISSING_VTIUM_CANNOT_FIND: &str = "The keyboard layouts are missing. vtium cannot find xkb's layout data in /usr/share/X11/xkb or another directory that libxkbcommon searches. vtium uses its built-in US keymap, so the xkb-layout setting and the other xkb-* settings have no effect. Installing xkeyboard-config (xkb-data on Debian) adds the layouts.";

/// An error or a note about an input device, which the console logs.
pub const LIBXKBCOMMON_CANNOT_CREATE_CONTEXT_SO_VTIUM: &str =
    "libxkbcommon cannot create a context, so vtium has no keymap";

/// An error or a note about an input device, which the console logs.
pub fn cannot_open_keymap_file(path: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot open the keymap file {path}"))
}

/// An error or a note about an input device, which the console logs.
pub fn cannot_compile_keymap_file(path: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot compile the keymap file {path}"))
}

/// An error or a note about an input device, which the console logs.
pub const CANNOT_COMPILE_BUILT_KEYMAP: &str = "cannot compile the built-in keymap";

/// An error or a note about an input device, which the console logs.
pub const KEYBOARD_STATE: &str = "a keyboard state";

/// An error or a note about an input device, which the console logs.
pub const COMPOSE_STATE: &str = "a compose state";

/// An error or a note about an input device, which the console logs.
pub fn libxkbcommon_out_memory_cannot_create_what(
    what: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "libxkbcommon is out of memory and cannot create {what}, so vtium stops"
    ))
}

/// An error or a note about an input device, which the console logs.
pub fn cannot_watch_device(error: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot watch a device: {error}"))
}

/// An error or a note about an input device, which the console logs.
pub fn cannot_start_key_repeat(error: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot start the key repeat: {error}"))
}

/// An error or a note about an input device, which the console logs.
pub fn cannot_arm_pointer_hide_timer(
    error: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot arm the pointer's hide timer: {error}"))
}

/// An error or a note about an input device, which the console logs.
pub fn cannot_arm_timer_tries_devices_again(
    error: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot arm the timer that tries the devices again: {error}"
    ))
}

/// An error or a note about an input device, which the console logs.
pub const VIRTUAL_MOUSE: &str = "virtual mouse";

/// An error or a note about an input device, which the console logs.
pub const INPUT_AWAKE_DEVICES_OPEN: &str = "the input is awake, and its devices are open";

/// An error or a note about an input device, which the console logs.
pub fn cannot_open_e(
    node: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot open {node}: {e}"))
}

/// An error or a note about an input device, which the console logs.
pub fn cannot_watch_e(
    node: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot watch {node}: {e}"))
}

/// An error or a note about an input device, which the console logs.
pub fn cannot_read_e(
    node: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot read {node}: {e}"))
}

/// An error or a note about an input device, which the console logs.
pub fn cannot_read_which_keys_down_e(
    node: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot read which keys are down on {node}: {e}"
    ))
}

/// An error or a note about an input device, which the console logs.
pub fn cannot_probe_label_e_vtium_skips(
    label: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot probe {label}: {e}. vtium skips the device and probes it again the next time it opens the input devices."
    ))
}

/// An error or a note about an input device, which the console logs.
pub fn cannot_probe_label_e_vtium_does(
    label: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot probe {label}: {e}. vtium does not use the device."
    ))
}

/// An error or a note about an input device, which the console logs.
pub fn keyboard_pointer(pointer: impl fmt::Display) -> String {
    format!("keyboard and {pointer}")
}

/// An error or a note about an input device, which the console logs.
pub const DEVICE_NO_KEYS_NO_POINTER: &str = "a device with no keys and no pointer";

/// An error or a note about an input device, which the console logs.
pub fn cannot_set_leds_e(
    node: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot set the LEDs of {node}: {e}"))
}
