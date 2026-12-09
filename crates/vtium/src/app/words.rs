//! Words the seat logs for a reload of vtium.conf: why a reload changed
//! nothing, each changed key that waits, the keymap a reload could not
//! compile, a word to systemd that did not go out, and a control socket
//! the loop cannot watch. Words it logs for a trial of a new
//! configuration: the trial's start, a candidate not tried or not found,
//! one refused because nothing would start vtium again, its countdown
//! shown, a blank it holds off, the person's `k`, going back and why, by a
//! restart included, and keeping. The line of a request that moved the
//! active head, and the lines of a request to identify the displays. The head line, with each head's font set, cell, grid and
//! palette.

use std::fmt;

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

/// Text that `logged_name` shows or passes on.
pub fn cut_short_name_has(shown: impl fmt::Display, len: impl fmt::Display) -> String {
    format!("{shown}... (cut short: the name has {len} bytes)")
}

/// An error that `login_scope` gives.
#[cfg(not(feature = "logind"))]
pub const BUILT_WITHOUT_LOGIND_FEATURE: &str =
    "this vtium is built without the logind feature, which asks systemd for it";

/// Text that `in_scope` shows or passes on.
pub fn session_runs_systemd_scope(place: impl fmt::Display, unit: impl fmt::Display) -> String {
    format!("The session on {place} runs in the systemd scope {unit}.")
}

/// Text that `no_scope` shows or passes on.
pub fn session_gets_logind_session(place: impl fmt::Display, why: impl fmt::Display) -> String {
    format!(
        "The session on {place} gets no logind session of its own: vtium cannot move it into a systemd scope, because {why}. The session runs inside vtium's own logind session instead."
    )
}

/// A warning that `App::kernel_ready` logs.
pub fn cannot_read_kernels_messages<R>(
    kmsg: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot read the kernel's messages from {kmsg} any more: {e}. It shows no more of them on screen."
    ))
}

/// A warning that `App::restart_blank` logs.
pub fn cannot_unblank<R>(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!("cannot unblank: {e}"))
}

/// A warning that `App::restart_blank` logs.
pub fn cannot_set_up_again<R>(
    node: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot set up {node} again: {e}"))
}

/// A warning that `App::activity` logs.
pub fn cannot_wake_displays<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot wake the displays: {e}"))
}

/// An error that `open_session` gives.
#[cfg(feature = "split")]
pub const ROOT_PROCESS_ANSWERED_SESSIONS: &str =
    "vtium's root process answered a session's start with neither the pty's master nor a refusal";

/// A warning that `Starter::hang_up` logs.
#[cfg(feature = "split")]
pub fn cannot_ask_root_process<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot ask its root process to hang up a session: {e}"
    ))
}

/// A warning that `RootHelpers::start_session_process` logs.
#[cfg(feature = "session-processes")]
pub fn root_process_started_session<R>(
    head: impl fmt::Display,
    console: impl fmt::Display,
    order: impl fmt::Debug,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's root process started no session process for head {head} console {console}: {order:?}"
    ))
}

/// A warning that `RootHelpers::start_session_process` logs.
#[cfg(feature = "session-processes")]
pub fn cannot_ask_root_process_2<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot ask its root process for a session process: {e}"
    ))
}

/// An error that `RootHelpers::start` gives.
#[cfg(feature = "split")]
pub const ROOT_PROCESS_ANSWERED_WITHOUT: &str =
    "vtium's root process answered without the started helper's socket";

/// A warning that `RootHelpers::stop` logs.
#[cfg(feature = "split")]
pub fn cannot_ask_root_process_3<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot ask its root process to stop a helper: {e}"
    ))
}

/// An error that `ImagesThroughRoot::account` gives.
#[cfg(all(feature = "split", feature = "images"))]
pub fn ptys_owner_cannot_read(why: impl fmt::Display) -> String {
    format!("the pty's owner cannot be read: {why}")
}

/// An error that `ImagesThroughRoot::start` gives.
#[cfg(all(feature = "split", feature = "images"))]
pub fn root_process_starts_image(e: impl fmt::Display) -> String {
    format!("vtium's root process starts no image helper for this request: {e}")
}

/// A warning that `images_through_root` logs.
#[cfg(all(feature = "split", feature = "images"))]
pub fn head_starts_image_helper<R>(
    head: impl fmt::Display,
    host: impl fmt::Debug,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {head}: {host:?}: vtium starts no image helper: {e}"
    ))
}

/// An error that `head_ref` gives.
#[cfg(feature = "split")]
pub const HEADS_NAME_ONE_CONF: &str = "the head's name is not one vtium.conf allows";

/// A warning that `App::take_kept_from_root` logs.
#[cfg(feature = "split")]
pub fn root_process_did_name<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's root process did not name the sessions it kept, so the consoles open as if none was kept: {e}"
    ))
}

/// An error that `App::broker_session` gives.
#[cfg(all(feature = "split", not(feature = "session-processes")))]
pub const ROOT_PROCESS_KEPT_PTYS: &str =
    "vtium's root process kept the pty's master, and this vtium runs no session process";

/// A warning that `App::session_process_of` logs.
#[cfg(feature = "session-processes")]
pub fn head_console_cannot_use<R>(
    head: impl fmt::Display,
    id: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {head} console {id}: vtium cannot use the socket of the console's session process, so the console's terminal runs in this process: {e}"
    ))
}

/// A warning that `App::image_helper_asks` logs.
#[cfg(all(feature = "session-processes", feature = "images"))]
pub fn head_console_root_process<R>(
    name: impl fmt::Display,
    id: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {name} console {id}: vtium's root process has no image helper to start, so the console shows no picture that only the image helper decodes: {e}"
    ))
}

/// A warning that `App::image_helper_asks` logs.
#[cfg(all(feature = "session-processes", feature = "images"))]
pub fn head_console_root_process_2<R>(
    name: impl fmt::Display,
    id: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {name} console {id}: vtium's root process starts no image helper for the console's session process now, so its picture fails: {e}"
    ))
}

/// An error line that `App::broker_power` logs.
#[cfg(feature = "split")]
pub fn cannot_ask_root_process_4<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot ask its root process to run a power key: {e}"
    ))
}

/// A warning that `App::take_orders` logs.
#[cfg(feature = "split")]
pub fn drawing_process_ignores_message<R>(
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's drawing process ignores a message from vtium's root process: {why}"
    ))
}

/// An error line that `App::take_orders` logs.
#[cfg(feature = "split")]
pub const DRAWING_PROCESS_LOST_ROOT: &str =
    "vtium's drawing process lost its root process, so it stops";

/// A warning that `App::session_process_again` logs.
#[cfg(feature = "session-processes")]
pub fn head_console_cannot_use_2<R>(
    head: impl fmt::Display,
    console: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {head} console {console}: vtium cannot use the socket of the console's new session process: {e}"
    ))
}

/// A warning that `App::broker_order` logs.
#[cfg(feature = "split")]
pub fn drawing_process_cannot_read<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's drawing process cannot read the kernel's font from its root process: {e}"
    ))
}

/// A warning that `App::broker_order` logs.
#[cfg(feature = "session-processes")]
pub fn head_console_session_process<R>(
    head: impl fmt::Display,
    console: impl fmt::Display,
    status: impl fmt::Debug,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {head} console {console}: the session process ended for good: {status:?}"
    ))
}

/// A warning that `App::let_go` logs.
#[cfg(feature = "split")]
pub fn cannot_ask_root_process_5<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot ask its root process to let a late session or helper go: {e}"
    ))
}

/// A warning that `App::vt_event` logs.
pub fn cannot_wake<R>(
    node: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot wake {node}: {e}"))
}

/// Text that `App::video_event` shows or passes on.
pub const UNNAMED_DISPLAY: &str = "an unnamed display";

/// Text that `App::video_event` shows or passes on.
pub fn display_name(name: impl fmt::Display) -> String {
    format!("display {name}")
}

/// A warning that `App::video_event` logs.
pub fn cannot_draw_display_new<R>(
    name: impl fmt::Display,
    size: impl fmt::Display,
    size2: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "cannot draw display {name} at its new size {size}x{size2}: {e}"
    ))
}

/// A warning that `App::video_event` logs.
pub fn displays_did_wake_tries<R>(
    node: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{node}: the displays did not wake. vtium tries again once a second while this VT is shown, and at once at the next key press"
    ))
}

/// A warning that `App::video_event` logs.
pub fn displays_did_wake_tries_2<R>(
    node: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{node}: the displays did not wake. vtium tries again at the next key press"
    ))
}

/// A warning that `App::device_events` logs.
pub fn hotplug_e<R>(
    node: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("{node}: hotplug: {e}"))
}

/// A warning that `App::add_video_device` logs.
pub fn cannot_open<R>(
    node: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot open {node}: {e}"))
}

/// A warning that `App::darken` logs.
pub fn cannot_set_display_off<R>(
    video: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot set display {video} off: {e}"))
}

/// An error line that `App::add_display` logs.
pub fn cannot_load_font_display<R>(
    name: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot load the font for display {name}"))
}

/// An error line that `App::lay_out` logs.
pub fn cannot_load_font<R>(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!("cannot load the font: {e}"))
}

/// An error that `App::painter` gives.
pub fn cannot_make_wake_up(e: impl fmt::Display) -> String {
    format!("cannot make its wake-up: {e}")
}

/// An error that `App::painter` gives.
pub fn cannot_watch_wake_up(e: impl fmt::Display) -> String {
    format!("cannot watch its wake-up: {e}")
}

/// A warning that `App::painter` logs.
pub fn head_render_thread_cannot<R>(
    head: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {head}: the render thread cannot start ({why}): the loop draws its frames"
    ))
}

/// An error that `App::gpu_source` gives.
#[cfg(feature = "gpu")]
pub fn head_has_render_node(
    head: impl fmt::Display,
    node: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!("head {head}: {node} has no render node ({e}): it draws on the CPU path")
}

/// A warning that `left_gpu` logs.
pub fn head_gpu_path_failed<R>(
    head: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {head}: the GPU path failed ({why}): it draws on the CPU path until vtium restarts"
    ))
}

/// A warning that `failed_gpu_frame` logs.
pub fn display_frame_failed_gpu<R>(
    video: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display {video}: a frame failed on the GPU path ({why}): the CPU path draws it, and later failures of this display's frames are not logged"
    ))
}

/// A line that `gpu_notes` logs about a shader in Ghostty's dialect on a
/// display of a head: a warning that it did not load, or the information
/// that it loaded and each line of its translation report. `about` names
/// the shader's vtlook, its place among the spatial filters and its file.
pub fn shader_on_display<R>(
    about: impl fmt::Display,
    head: impl fmt::Display,
    name: impl fmt::Display,
    text: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{about}, on head {head}, display {name}: {text}"
    ))
}

/// A warning that `gpu_notes` logs.
pub fn head_display<R>(
    head: impl fmt::Display,
    name: impl fmt::Display,
    text: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("head {head}, display {name}: {text}"))
}

/// A warning that `refused_gpu_display` logs.
pub fn display_gpu_path_cannot<R>(
    name: impl fmt::Display,
    w: impl fmt::Display,
    h: impl fmt::Display,
    why: impl fmt::Display,
    head: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display {name}: the GPU path cannot set it up at {w}x{h} ({why}): head {head} draws on the CPU path until the display's size changes or it leaves the head"
    ))
}

/// A warning that `power_down` logs.
pub fn cannot_blank_display<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot blank a display: {e}"))
}

/// Text that `render_timer_line` shows or passes on.
pub fn display_report(
    report: impl fmt::Display,
    node: impl fmt::Display,
    id: impl fmt::Display,
) -> String {
    format!("{report} display={node}[{id}]")
}

/// A warning that `App::key_elsewhere` logs.
pub fn enter_keyboard_cannot_switch<R>(
    keyboard: impl fmt::Display,
    n: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "Enter on keyboard {keyboard} cannot switch to VT {n}: this VT is not shown."
    ))
}

/// A warning that `App::key_elsewhere` logs.
pub fn enter_keyboard_switches_nowhere<R>(
    keyboard: impl fmt::Display,
    crate_value: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "Enter on keyboard {keyboard} switches nowhere: {crate_value}"
    ))
}

/// A warning that `App::key_elsewhere` logs.
pub fn enter_keyboard_switches_nowhere_2<R>(
    keyboard: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "Enter on keyboard {keyboard} switches nowhere: vtium cannot tell which VTs vtium runs on, because {why}"
    ))
}

/// A warning that `App::key_elsewhere` logs.
pub fn enter_keyboard_switches_nowhere_3<R>(
    keyboard: impl fmt::Display,
    name: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "Enter on keyboard {keyboard} switches nowhere: no VT of {name} is one Ctrl-Alt and a function key can switch to."
    ))
}

/// A warning that `App::own_cell_within` logs.
pub fn font_set_own_cell_known<R>(
    name: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the font set {name}'s own cell is not known ({why}): it draws in the display's cell"
    ))
}

/// A warning that `App::own_cell_within` logs.
pub fn font_set_cell_pixels_known<R>(
    name: impl fmt::Display,
    height: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the font set {name}'s cell at {height} pixels is not known ({why}): it draws as wide as the built-in font"
    ))
}

/// An error that `App::switch_font` gives.
pub fn draws_nothing_pixels(size: impl fmt::Display) -> String {
    format!("it draws nothing at {size} pixels")
}

/// A warning that `App::switch_font` logs.
pub fn osc_asked_font_font<R>(
    logged_name: impl fmt::Display,
    why: impl fmt::Display,
    logged_name2: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "OSC 50 asked for the font {logged_name}: {why}; the font stays {logged_name2}, and OSC 50's further refusals are counted until a switch"
    ))
}

/// A warning that `App::zoom_stops` logs.
pub fn head_font_helper_could<R>(
    head: impl fmt::Display,
    name: impl fmt::Display,
    size: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {head}: the font helper could not say which strike of the font set {name} draws below {size} pixels ({why}), so a zoom out stops there"
    ))
}

/// A warning that `App::font_stays` logs.
pub fn head_configured_font_draws<R>(
    head: impl fmt::Display,
    tried: impl fmt::Display,
    head2: impl fmt::Display,
    font_size: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {head}: the configured font draws nothing at {tried} pixels: the font and the size stay {head2} at {font_size}"
    ))
}

/// A warning that `App::helper` logs.
pub fn font_helper_could_draw<R>(
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the font helper could not draw the font ({why}), so vtium uses its built-in font, one character at a time with no combined characters"
    ))
}

/// An error that `App::helper_wake` gives.
pub fn cannot_make_wake_up_2(e: impl fmt::Display) -> String {
    format!("vtium cannot make a wake-up for the font helper's answers: {e}")
}

/// An error that `App::helper_wake` gives.
pub fn cannot_watch_font_helpers(e: impl fmt::Display) -> String {
    format!("vtium cannot watch for the font helper's answers: {e}")
}

/// Text that `late_refusal_line` shows or passes on.
pub const NEXT_FRAME_FONT_SET: &str =
    "From the next frame, the font set no longer draws in the cell it gave earlier.";

/// Text that `late_refusal_line` shows or passes on.
pub const FONT_SET_KEEPS_CHARACTER: &str = "The font set keeps the character cell it draws in now.";

/// Text that `late_refusal_line` shows or passes on.
pub fn font_set_has_character(
    name: impl fmt::Display,
    why: impl fmt::Display,
    does: impl fmt::Display,
) -> String {
    format!(
        "The font set {name} has no character cell of its own. The font helper answered after vtium stopped waiting for it: {why}. {does} To see each font the font set lacks, and to activate a font that is not active, run vtium config fonts."
    )
}

/// Text that `late_refusal_line` shows or passes on.
pub fn font_set_has_character_2(
    name: impl fmt::Display,
    why: impl fmt::Display,
    does: impl fmt::Display,
) -> String {
    format!(
        "The font set {name} has no character cell of its own. The font helper could not answer: {why}. {does}"
    )
}

/// A warning that `App::guard` logs.
pub fn display_guard_lights_display<R>(
    key: impl fmt::Display,
    logged: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the display guard lights display {key} for the notice alone: {logged}"
    ))
}

/// A warning that `App::guard` logs.
pub fn display_guard_lights_display_2<R>(
    key: impl fmt::Display,
    value: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the display guard lights display {key} in head {value}"
    ))
}

/// A warning that `App::guard` logs.
pub fn cannot_set_display<R>(
    video: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot set display {video} on: {e}"))
}

/// A warning that `App::guard` logs.
pub fn display_guard_asks_display<R>(
    node: impl fmt::Display,
    connector: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the display guard asks {node} for display {connector} again"
    ))
}

/// A warning that `App::guard` logs.
pub fn anti_lockout<R>(line: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!("anti-lockout: {line}"))
}

/// Text that `App::attachment` shows or passes on.
pub fn of_head(head: impl fmt::Display) -> String {
    format!(" of head {head}")
}

/// A warning that `App::attachment` logs.
pub fn last_display_gone_session<R>(
    of: impl fmt::Display,
    cols: impl fmt::Display,
    rows: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the last display{of} is gone: the session runs on at {cols}x{rows} until the next comes"
    ))
}

/// A warning that `App::attachment` logs.
pub fn last_display_gone_session_2<R>(
    of: impl fmt::Display,
    secs: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the last display{of} is gone: the session hangs up in {secs} s unless one comes"
    ))
}

/// Text that `App::end_hand_over` shows or passes on.
pub const CONSOLE_SENT_SETFOREGROUND: &str = "console {id} sent setForeground";

/// Text that `App::end_hand_over` shows or passes on.
pub const SESSION_CONSOLE_ENDED: &str = "the session of console {id} ended";

/// Text that `App::end_hand_over` shows or passes on.
pub const VT_SHOWN_AGAIN: &str = "this VT is shown again";

/// Text that `App::end_hand_over` shows or passes on.
pub fn takes_back_graphics_cards(list: impl fmt::Display) -> String {
    format!(" vtium takes back the graphics cards {list}.")
}

/// Text that `App::end_hand_over` shows or passes on.
pub fn takes_back_graphics_cards_2(list: impl fmt::Display) -> String {
    format!(" vtium takes back the graphics cards {list} when this VT is shown again.")
}

/// A warning that `App::end_hand_over` logs.
pub fn cannot_put_vts_modes<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "cannot put the VT's modes back after the hand-over: {e}"
    ))
}

/// Text that `String::list` shows or passes on.
pub const NO_CARD: &str = "no card";

/// An error line that `App::key` logs.
pub fn key_suspend_cannot_watch<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "key-suspend: cannot watch the write to /sys/power/state: {e}"
    ))
}

/// A warning that `follow` logs.
#[cfg(feature = "logind")]
pub fn stops_following_systems_keyboard<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium stops following the system's keyboard layout, because its connection to the system bus failed: {e}. The keyboard layout stays as it is until vtium starts again."
    ))
}

/// A warning that `App::show_notices` logs.
pub fn hotplug_e_2<R>(
    key: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("{key}: hotplug: {e}"))
}

/// A warning that `App::park_notice` logs.
pub fn cannot_park_display<R>(
    key: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot park display {key}: {e}"))
}

/// A warning that `App::park_notice` logs.
pub fn cannot_set_display_off_2<R>(
    key: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot set display {key} off: {e}"))
}

/// An error that `App::start_session` gives.
pub const COMMAND_RUN: &str = "no command to run";

/// An error that `App::start_session` gives.
pub fn cannot_start_session(e: impl fmt::Display) -> String {
    format!("cannot start the session: {e}")
}

/// An error that `App::start_session` gives.
pub fn cannot_watch_sessions_pty(e: impl fmt::Display) -> String {
    format!("cannot watch the session's pty: {e}")
}

/// An error that `App::start_elsewhere` gives.
#[cfg(feature = "session-processes")]
pub const CANNOT_START_SESSION_ROOT: &str =
    "cannot start the session: vtium's root process started no session process to read it";

/// A warning that `App::watch_remote` logs.
#[cfg(feature = "session-processes")]
pub fn cannot_watch_consoles_session<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot watch a console's session process: {e}"
    ))
}

/// A warning that `App::watch_remote` logs.
#[cfg(feature = "session-processes")]
pub fn cannot_watch_consoles_session_2<R>(
    error: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot watch a console's session process: {error}"
    ))
}

/// A warning that `App::open_console` logs.
pub fn head_console_opens_head<R>(
    head: impl fmt::Display,
    n: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {head}: no console opens: the head has {n}, head-consoles-max"
    ))
}

/// A warning that `App::open_console` logs.
pub fn head_console_opens_every<R>(
    head: impl fmt::Display,
    total: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {head}: no console opens: every head together has {total}, consoles-max"
    ))
}

/// A warning that `App::open_console` logs.
pub fn head_console_does_open<R>(
    head: impl fmt::Display,
    id: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {head}: console {id} does not open: {why}"
    ))
}

/// An error line that `App::gave_up` logs.
pub const SESSION_KEPT_ENDING_SOON: &str = "a session kept ending as soon as it started, so vtium exits. Check the login command in vtium.conf.";

/// An error line that `App::gave_up` logs.
pub const SESSION_KEPT_ENDING_SOON_2: &str = "a session kept ending as soon as it started, so vtium stops every head; with the closed policy it keeps the VT";

/// Text that `App::set_survival` shows or passes on.
pub const ANOTHER_SESSION_KEPT_SAME: &str = "another session was kept for the same console";

/// Text that `App::set_survival` shows or passes on.
pub const HEAD_CONF: &str = "its head is not in vtium.conf";

/// A warning that `App::let_go_kept` logs.
pub fn hangs_up_session_kept<R>(
    describe: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{describe}: vtium hangs up its session, kept from the last vtium, because {why}"
    ))
}

/// A warning that `App::let_go_kept` logs.
#[cfg(feature = "split")]
pub fn cannot_ask_root_process_6<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot ask its root process to hang up a kept session: {e}"
    ))
}

/// A warning that `App::hang_up_kept` logs.
pub const HANGS_UP_SESSION_KEPT: &str =
    "vtium hangs up a session kept from the last vtium under a name it does not know";

/// Text that `App::open_kept` shows or passes on.
pub const CONSOLE_CAPS_LEAVE_ROOM: &str = "the console caps leave no room for it";

/// A warning that `App::redraw_from_root` logs.
#[cfg(feature = "split")]
pub fn head_console_cannot_size<R>(
    head: impl fmt::Display,
    id: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {head}: console {id}: cannot size the recovered session: {e}"
    ))
}

/// A warning that `App::adopt_kept` logs.
pub fn head_console_cannot_size_2<R>(
    head_name: impl fmt::Display,
    id: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {head_name}: console {id}: cannot size the recovered session: {e}"
    ))
}

/// A warning that `App::adopt_kept` logs.
pub fn head_console_cannot_watch<R>(
    head_name: impl fmt::Display,
    id: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "head {head_name}: console {id}: cannot watch the recovered session: {e}"
    ))
}

/// A warning that `App::take_points` logs.
pub fn try_live_asked_pt<R>(
    points: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "Try live asked for {points} pt, which the font draws nothing at, so the size stays"
    ))
}

/// A warning that `App::turn` logs.
pub fn did_let_go_displays<R>(
    cards: impl fmt::Display,
    as_secs: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{cards} did not let go of its displays within {as_secs} s, so vtium lets the VT go anyway"
    ))
}

/// A warning that `App::turn` logs.
pub fn cannot_let_vt_go<R>(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!("cannot let the VT go: {e}"))
}

/// An error line that `App::turn` logs.
pub fn display_appeared_within_display<R>(
    as_secs: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "no display appeared within {as_secs} s (display-wait), so vtium exits"
    ))
}

/// A warning that `App::exiting` logs.
pub fn cannot_switch_back<R>(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!("cannot switch back: {e}"))
}

/// The warning of a display, `name`, that reports no physical size, so
/// that vtium draws it at `dpi`, the DPI it assumes, until vtium.conf's
/// display-dpi states one.
pub fn no_physical_size<R>(
    name: impl fmt::Display,
    dpi: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display {name} reports no physical size: vtium assumes {dpi} DPI, which display-dpi can state"
    ))
}

/// The warning of a font that draws only `covered` of the `total`
/// characters of `range`, a block of characters vtium also draws as
/// sprites, so that the sprites draw that block.
pub fn font_covers_part<R>(
    covered: impl fmt::Display,
    total: impl fmt::Display,
    range: impl fmt::Debug,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the font covers {covered} of {total} characters of {range:?}; that range draws the sprites unless glyph-source says otherwise"
    ))
}

/// The log line of a `head active` request on the control socket that
/// made the head `head` the active head, the one that roaming keyboards
/// type into.
pub fn head_active_asked(head: &str) -> String {
    format!("Head {head} is the active head now, as a request on the control socket asked.")
}

/// The log line of a request on the control socket to identify the
/// displays, which labels `n` displays with their names and their heads'
/// names.
pub fn identifying(n: usize) -> String {
    match n {
        1 => "vtium labels 1 display with its name and its head's name, as a request on the control socket asked.".to_owned(),
        n => format!("vtium labels {n} displays with their names and their heads' names, as a request on the control socket asked."),
    }
}

/// The log line of a request to identify the displays that labels none,
/// because `osd = off` or `osd = silent` hides what vtium draws of its own.
pub const IDENTIFY_OSD_OFF: &str =
    "vtium labels no display, because osd = off or osd = silent in vtium.conf hides the labels.";

/// The log line of a request to identify the displays that labels none,
/// because no display that is on shows a head.
pub const IDENTIFY_NO_DISPLAY: &str =
    "vtium labels no display, because no display that is on shows a head.";

/// The log line of a blank asked for from outside while the displays show
/// their labels, which vtium drops, since the person has to see them.
pub const BLANK_IN_IDENTIFY: &str =
    "The displays were not blanked, because they show their labels.";

/// The head line ([`super::head_line`]): head `head` draws the font set
/// `font` in a character cell of `w` by `h` pixels, at a grid of `cols`
/// columns and `rows` rows, in the palette `palette`. Tier 3's runner of
/// vtium-config's use cases reads the line, so its form stays as it is.
pub fn head_line(
    head: &str,
    font: &str,
    (w, h): (u32, u32),
    (cols, rows): (usize, usize),
    palette: &str,
) -> String {
    format!("head {head}: font set {font}, cell {w}x{h}, grid {cols}x{rows}, palette {palette}")
}

/// The log line of a state file vtium could not write, with `path`, the
/// state file, and `error`, why. vtium tries again at the next change.
pub fn state_not_written(path: &str, error: &dyn fmt::Display) -> String {
    format!(
        "vtium cannot write its state file {path}: {error}. vtium status shows the state of the last write until a later change is written."
    )
}

/// The log line of a `head active` request under the privilege split
/// whose answer the drawing process cannot send its root process, with
/// `error`, why.
#[cfg(feature = "split")]
pub fn head_active_not_answered(error: &std::io::Error) -> String {
    format!(
        "vtium's drawing process cannot tell its root process the answer to a request to change the active head: {error}"
    )
}

/// The log line of a request to identify the displays under the privilege
/// split whose answer the drawing process cannot send its root process,
/// with `error`, why.
#[cfg(feature = "split")]
pub fn identify_not_answered(error: &std::io::Error) -> String {
    format!(
        "vtium's drawing process cannot tell its root process the answer to a request to identify the displays: {error}"
    )
}

/// The log line of a state file under the privilege split that the
/// drawing process cannot send its root process, which writes the file,
/// with `error`, why.
#[cfg(feature = "split")]
pub fn state_not_sent(error: &std::io::Error) -> String {
    format!(
        "vtium's drawing process cannot send its state to its root process, which writes the state file: {error}"
    )
}
