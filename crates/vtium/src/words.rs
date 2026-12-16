//! Words the console shows that live in no catalog of their own yet: the
//! notice of a console whose output waits for the font helper, the start's
//! journal line for a font name that differs from a font set's only in
//! case, the journal lines for a font of a look's chain that vtium moves
//! past, and the journal's warnings about a display the GPU path draws
//! into its own buffers. The rest of the console's notices are in
//! [`crate::notice::words`].

use std::fmt;

/// The one-line notice over a console whose program's output has waited
/// more than [`crate::head::PAUSE_NOTICE_AFTER`] for the font helper to
/// give the size of a font's character cells, after a font switch or a
/// text area request. It shows until the output flows again.
pub const OUTPUT_PAUSED: &str =
    "Output paused: vtium waits for the font helper to measure this font.";

/// The start's journal line for a `font-name` whose value, `name`, is no
/// font set's name, while the font set `set`'s name differs from it only
/// in case: it names `set` and tells the person to correct the name, in
/// the words check-config uses ([`crate::check::words::other_case`]).
pub fn font_set_in_other_case(name: &str, set: &str) -> String {
    format!(
        "No font set has the name {name:?}. {other_case}",
        other_case = crate::check::words::other_case(set)
    )
}

/// The name the log gives the built-in font where it ends a look's chain
/// of text fonts.
pub const BUILTIN_FONT: &str = "the built-in font";

/// The journal line for a font of the look `look`'s chain, `font`, whose
/// font file `path` is not there, so the next font of the chain, `next`,
/// draws in its place.
///
/// References:
/// - ADR-1204 D16: a missing font file moves to the next font of the
///   chain, and the built-in font ends every chain.
pub fn chain_font_missing<R>(
    look: impl fmt::Display,
    font: impl fmt::Display,
    path: impl fmt::Display,
    next: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "look {look}: {next} draws in place of {font}, because the font file {path} is missing."
    ))
}

/// The journal line for a font of the look `look`'s chain, `font`, whose
/// font file `path` is there but not an active font, so the next font of
/// the chain, `next`, draws in its place. `vtium config active` lists the
/// active fonts.
///
/// References:
/// - ADR-1204 D16: each look's fonts must be active to draw.
pub fn chain_font_inactive<R>(
    look: impl fmt::Display,
    font: impl fmt::Display,
    path: impl fmt::Display,
    next: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "look {look}: {next} draws in place of {font}, because the font file {path} is not an active font."
    ))
}

/// The journal line for the font a person chose for the look `look`,
/// `font`, whose font set vtium cannot read, so the next font of the
/// chain, `next`, draws in its place. `why`, one sentence or more, says
/// why, and may tell the person how to mend it.
///
/// References:
/// - ADR-1204 D16: a font a person chose falls to the end of the default
///   look's chain.
pub fn chain_font_unread<R>(
    look: impl fmt::Display,
    font: impl fmt::Display,
    why: impl fmt::Display,
    next: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "look {look}: {next} draws in place of {font}. {why}"
    ))
}

/// The journal line for a font of the look `look`'s chain, `font`, whose
/// cell on the head, `cell`, is under its `min-cell`, `min`, so the next
/// font of the chain, `next`, draws in its place.
///
/// References:
/// - ADR-1304 D7: vtium logs one line each time a miss moves the font.
pub fn chain_font_under_min_cell<R>(
    look: impl fmt::Display,
    font: impl fmt::Display,
    cell: impl fmt::Display,
    min: impl fmt::Display,
    next: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "look {look}: {next} draws in place of {font}, because the {cell} character cell of {font} is smaller than min-cell {min}."
    ))
}

/// The journal's warning for display `display`, whose own buffers the GPU
/// cannot import, for the driver's reason `why`: the display takes buffers
/// in memory again, and the GPU path draws its frames through a copy.
#[cfg(feature = "gpu")]
pub fn gpu_cannot_import(display: &str, why: &str) -> String {
    format!(
        "Display {display}: the GPU draws the frames through a copy. The GPU cannot draw straight into the buffers of the display ({why})."
    )
}

/// The journal's warning for display `display`, whose frame failed on the
/// GPU path for `why` while the display lent its own buffer, which only
/// the GPU draws into: the frame is dropped, the next is drawn whole, and
/// the display's later failures go unlogged.
#[cfg(feature = "gpu")]
pub fn gpu_frame_dropped(display: &str, why: &str) -> String {
    format!(
        "Display {display}: vtium drops a frame that failed on the GPU path ({why}), and draws the next frame whole. vtium does not log the later failures of frames on this display."
    )
}

/// The journal's warning for display `display`, which cannot change its
/// buffers to those its head's drawing path asks for, for `why`.
#[cfg(feature = "gpu")]
pub fn gpu_buffers_unchanged(display: &str, why: &str) -> String {
    format!(
        "Display {display}: vtium cannot change the buffers that the display group draws into ({why})."
    )
}

/// Text that `i32::run` shows or passes on.
pub const CONFIGURATION_TOOL: &str = "the configuration tool";

/// A warning that `mark` logs.
pub fn vt_cannot_mark_keep<R>(
    tty: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot mark {tty} to keep a login prompt away, because {tty} is not a VT (closed policy)"
    ))
}

/// An error line that `mark_vt` logs.
pub fn cannot_write_if_fails<R>(
    marker: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "cannot write {marker}: {e}. If vtium fails, a login prompt starts on this VT, although the policy is closed."
    ))
}

/// A warning that `mark_vt` logs.
pub fn cannot_remove_if_fails<R>(
    marker: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "cannot remove {marker}: {e}. If vtium fails, no login prompt starts on this VT."
    ))
}

/// Text that grab.rs shows or passes on.
pub const CAPS_LOCK: &str = "Caps Lock";

/// An error that `parse` gives.
pub const A_WITH_NO: &str = "a '<' with no '>'";

/// An error that `parse` gives.
pub const MODIFIER_OTHER_THAN_SHIFT: &str =
    "a modifier other than Shift, Lock, Control, Ctrl, Alt or Logo";

/// An error that `keysym` gives.
pub const KEY_NAME_XKB_DOES: &str = "a key name xkb does not know";

/// An error that `keysym` gives.
pub const KEY_NAME_WRONG_CASE: &str = "a key name in the wrong case. Key names are case-sensitive.";

/// A warning that `off_at_start` logs.
pub fn turned_off_boot_kernel<R>(
    enable: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium is off for this boot, because the kernel command line sets {enable}=0. No login prompt starts on this VT, because the policy in vtium.conf is closed. To start vtium again, remove {enable}=0 from the kernel command line."
    ))
}

/// A warning that `off_at_start` logs.
pub fn turned_off_boot_kernel_2<R>(
    enable: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium is off for this boot, because the kernel command line sets {enable}=0. To start vtium again, remove {enable}=0 from the kernel command line."
    ))
}

/// A warning that `honored` logs.
pub fn does_read_policy_because<R>(
    path: impl fmt::Display,
    reason: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium does not read the policy of {path}, because {reason}"
    ))
}

/// A warning that `honored` logs.
pub fn does_read_policy<R>(
    path: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium does not read the policy of {path}: {e}."
    ))
}

/// Text that `revision` shows or passes on.
pub fn vtium_revision(revision: impl fmt::Display) -> String {
    format!("vtium Revision {revision}")
}

/// An error line that `main` logs.
pub fn drawing_process_cannot_reach<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's drawing process cannot reach its root process: {e}"
    ))
}

/// An error line that `main` logs.
pub const CANNOT_START_THESE_OPTIONS: &str =
    "vtium cannot start with these options. See vtium --help.";

/// An error line that `main` logs.
pub fn cannot_start_vt_found<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot start: no VT found: {e}"))
}

/// A warning that `leave` logs.
pub fn drawing_thread_still_waiting<R>(
    running: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium exits at once, without its usual clean-up, because {running} drawing thread(s) still wait for the GPU driver"
    ))
}

/// An error that `run_kernel` gives.
pub const SEAT_KEPT_VT_DID: &str = "the seat kept a VT that vtium did not choose";

/// An error line that `run` logs.
pub const KEYMAP_CANNOT_READ_KEYBOARD: &str =
    "vtium cannot read the keyboard, because vtium has no keymap";

/// A warning that `run` logs.
pub fn cannot_list_devices<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot list the devices: {e}"))
}

/// A warning that `run` logs.
pub fn cannot_watch_new_devices<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot watch for new devices: {e}"))
}

/// An error line that `run` logs.
pub fn cannot_switch_vt<R>(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!("cannot switch to vtium's VT: {e}"))
}

/// A warning that `Osd::configured` logs.
pub fn focus_mark_old_key<R>(
    old: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "focus-mark is an old key. Use osd and osd-timeout instead. vtium reads focus-mark = {old} as the same osd settings."
    ))
}

/// Text that `Result::start` shows or passes on.
pub fn render_name(name: impl fmt::Display) -> String {
    format!("render {name}")
}

/// A warning that `Painter::take_set_up` logs.
pub fn head_draws_without_gpu<R>(
    name: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display-group {name}: the display group draws without the GPU, because {why}"
    ))
}

/// A warning that `Painter::wait_to_end` logs.
pub fn head_gpu_driver_did<R>(
    name: impl fmt::Display,
    let_go_ms: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display-group {name}: the GPU driver did not release the display group within {let_go_ms} ms. vtium goes on and does not wait."
    ))
}

/// Text that `Figures::line` shows or passes on.
pub fn head_frames_compose_mean(
    name: impl fmt::Display,
    frames: impl fmt::Display,
    as_micros: impl fmt::Display,
    as_micros2: impl fmt::Display,
) -> String {
    format!("display-group {name}: {frames} frames, compose mean {as_micros} max {as_micros2} us")
}

/// Text that `Figures::line` shows or passes on.
pub fn key_echoes_key_present(
    count: impl fmt::Display,
    as_micros: impl fmt::Display,
    as_micros2: impl fmt::Display,
) -> String {
    format!(", {count} key echoes, key to present mean {as_micros} max {as_micros2} us")
}

/// Text that `theme_refused_line` shows or passes on.
pub fn treats_pointer_theme_missing(theme: impl fmt::Display, check: impl fmt::Display) -> String {
    format!(
        "{theme}: vtium draws its own pointer pictures. vtium treats this pointer theme as missing, because {check}"
    )
}

/// Text that `bytes` shows or passes on.
pub fn does_read_pointer_file(path: impl fmt::Display, because: impl fmt::Display) -> String {
    format!("vtium does not read the pointer file {path}, because {because}")
}

/// An error that `bytes` gives.
pub fn reading_failed(e: impl fmt::Display) -> String {
    format!("vtium cannot read the file ({e}).")
}

/// An error that `bytes` gives.
pub fn longer_than_mib(value: impl fmt::Display) -> String {
    format!("the file is longer than {value} MiB.")
}

/// An error that `Reply::frame` gives.
pub const FONT_HELPER_ANSWERED_SHAPE: &str =
    "the font helper answered a shape that vtium did not ask for";

/// An error that `Reply::frame` gives.
pub fn font_helper_sent_more(frames_max: impl fmt::Display) -> String {
    format!("the font helper sent more than {frames_max} pictures for one shape")
}

/// An error that `Reply::picture` gives.
pub const FONT_HELPER_SENT_PICTURE: &str = "the font helper sent a picture without its fields";

/// An error that `Reply::picture` gives.
pub const FONT_HELPER_SENT_PICTURE_2: &str =
    "the font helper sent a picture of a shape that vtium did not ask for";

/// An error that `Reply::picture` gives.
pub fn font_helper_sent_picture(size: impl fmt::Display) -> String {
    format!(
        "the font helper sent a picture for character cells {size} pixels tall, and vtium did not ask for that size"
    )
}

/// An error that `Reply::picture` gives.
pub const FONT_HELPER_SENT_PICTURE_3: &str = "the font helper sent a picture of size 0";

/// An error that `Reply::picture` gives.
pub fn font_helper_sent_two(size: impl fmt::Display) -> String {
    format!("the font helper sent two pictures of size {size}")
}

/// An error that `Reply::picture` gives.
pub fn font_helper_sent(why: impl fmt::Display) -> String {
    format!("the font helper sent {why}")
}

/// An error that `Reply::picture` gives.
pub const FONT_HELPER_SENT_PICTURE_4: &str =
    "the font helper sent a picture in which no pixel shows";

/// An error that `Reply::picture` gives.
pub fn font_helper_sent_pictures(pointer_theme_pixels_max: impl fmt::Display) -> String {
    format!("the font helper sent pictures of more than {pointer_theme_pixels_max} pixels in all")
}

/// Text that `listed` shows or passes on.
pub fn and_last(rest: impl fmt::Display, last: impl fmt::Display) -> String {
    format!("{rest} and {last}")
}

/// Text that `lacks_line` shows or passes on.
pub fn pointer_file_has_picture(
    path: impl fmt::Display,
    listed: impl fmt::Display,
    shapes: impl fmt::Display,
    them: impl fmt::Display,
) -> String {
    format!(
        "vtium draws its own pictures for the {listed} {shapes}, because the pointer file {path} has no picture for {them}."
    )
}

/// Text that `unused_line` shows or passes on.
pub fn font_helper_cannot_draw(
    shape: impl fmt::Display,
    path: impl fmt::Display,
    why: impl fmt::Display,
) -> String {
    format!(
        "vtium draws its own picture for the {shape} shape. The font helper cannot draw that shape from {path}, because {why}."
    )
}

/// Text that `unused_line` shows or passes on.
pub fn does_use_picture_because(
    shape: impl fmt::Display,
    path: impl fmt::Display,
    why: impl fmt::Display,
) -> String {
    format!(
        "vtium draws its own picture for the {shape} shape. vtium does not use the picture from {path}, because {why}."
    )
}

/// Text that `lost_line` shows or passes on.
pub fn font_helper_cannot_draw_2(path: impl fmt::Display, why: impl fmt::Display) -> String {
    format!(
        "vtium draws its own pictures for each shape that has no picture yet. The font helper cannot draw the pointer file {path}, because {why}."
    )
}

/// Text that `unusable_line` shows or passes on.
pub fn pointer_file_neither_svg(path: impl fmt::Display) -> String {
    format!(
        "vtium draws its own pointer pictures. The pointer file {path} is not an SVG file, and not a folder that holds a cursors folder."
    )
}

/// A warning that `Loader::start_with` logs.
pub fn does_read_pointer_file_2<R>(
    path: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium does not read the pointer file {path}, because the file is missing."
    ))
}

/// A warning that `System::suspend` logs.
pub const KEY_SUSPEND_LOGIND_TOOK: &str = "key-suspend: logind took the request";

/// A warning that `System::suspend` logs.
pub const KEY_SUSPEND_WRITING_MEM: &str = "key-suspend: vtium writes mem to /sys/power/state";

/// A warning that `press` logs.
pub const KEY_REBOOT_ASKING_INIT: &str = "key-reboot: vtium asks init to reboot";

/// A warning that `press` logs.
pub const KEY_REBOOT_RESTARTING_KERNEL: &str = "key-reboot: vtium restarts the kernel at once";

/// A warning that `press` logs.
pub const KEY_POWER_OFF_ASKING: &str = "key-power-off: vtium asks init to power off";

/// A warning that `press` logs.
pub const KEY_SUSPEND_LAST_SUSPEND: &str =
    "key-suspend: the system has not woken from the last suspend yet";

/// A warning that `press` logs.
pub const KEY_SUSPEND_SUSPENDING: &str = "key-suspend: vtium suspends the system";

/// A warning that `ctrl_alt_del` logs.
pub const KEY_REBOOT_CANNOT_READ: &str =
    "key-reboot: vtium cannot read /proc/sys/kernel/ctrl-alt-del, and asks init to reboot";

/// A warning that `ctrl_alt_del` logs.
pub fn key_reboot_cannot_open<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "key-reboot: vtium cannot open /proc/sys/kernel/ctrl-alt-del ({e}), and asks init to reboot"
    ))
}

/// The log line of a vtium.conf that turns soft-cursor on, which changes
/// nothing, since vtium draws the mouse pointer into the picture anyway.
pub fn soft_cursor_no_effect<R>(out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!(
        "soft-cursor changes nothing, because vtium always draws the mouse pointer into the picture"
    ))
}

/// What `vtium --version` prints: the version `version`, the revision it
/// was built from, `revision`, and `features`, the cargo features it was
/// built with, or none.
pub fn version(version: &str, revision: &str, features: String) -> String {
    use std::fmt::Write as _;
    let mut text = String::new();
    let _ = writeln!(text, "vtium {version}");
    let _ = writeln!(text, "revision {revision}");
    let _ = writeln!(text, "features {features}");
    text
}
