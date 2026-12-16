//! Words of `head`: the log lines, errors and texts that its
//! files show a person.

use std::fmt;

/// An error that `Head::face` gives.
pub fn font_set_has_characters(chosen: impl fmt::Display, height: impl fmt::Display) -> String {
    format!("font set {chosen} has no characters at {height} pixels high")
}

/// A warning that `Head::resize` logs.
pub fn cannot_resize_pty<R>(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!("vtium cannot resize the pty: {e}"))
}

/// Text that `Chosen::table_for` shows or passes on.
#[cfg(feature = "filters")]
pub fn vtlook_display_draws_built(
    name: impl fmt::Display,
    described: impl fmt::Display,
    why: impl fmt::Display,
) -> String {
    format!(
        "vtlook {name}: display {described} draws the built-in vtlook, because vtlook {name} requires {why}"
    )
}

/// Text that `Chosen::met_again` shows or passes on.
#[cfg(feature = "filters")]
pub fn vtlook_display_meets_vtlooks(
    name: impl fmt::Display,
    described: impl fmt::Display,
) -> String {
    format!(
        "vtlook {name}: display {described} meets the requirements of the vtlook again and draws the vtlook"
    )
}

/// Text that `Chosen::cpu_skip` shows or passes on.
#[cfg(feature = "filters")]
pub fn cpu_path_does_draw(last: impl fmt::Display, head: impl fmt::Display) -> String {
    format!(
        "display group {head} draws the vtlook without the spatial filter {last}. The CPU path does not draw that filter"
    )
}

/// Text that `Chosen::cpu_skip` shows or passes on.
#[cfg(feature = "filters")]
pub fn cpu_path_does_draw_2(
    rest: impl fmt::Display,
    last: impl fmt::Display,
    head: impl fmt::Display,
) -> String {
    format!(
        "display group {head} draws the vtlook without the spatial filters {rest} and {last}. The CPU path does not draw these filters"
    )
}

/// Text that `Chosen::cpu_skip` shows or passes on.
#[cfg(feature = "filters")]
pub fn vtlook_said(
    name: impl fmt::Display,
    file: impl fmt::Display,
    said: impl fmt::Display,
) -> String {
    format!("vtlook {name} ({file}): {said}")
}

/// Text that `Chosen::floor_run` shows or passes on.
#[cfg(all(feature = "filters", feature = "gpu"))]
pub fn vtlook_display_draws_built_2(
    name: impl fmt::Display,
    described: impl fmt::Display,
) -> String {
    format!("vtlook {name}: display {described} draws the built-in vtlook: measuring: ")
}

/// The message of a vtlook's checking stage when its spatial filters,
/// with a shader in Ghostty's dialect among them, make no chain on a
/// display whose upright frame is `width` by `height` pixels, for the
/// reason `why`. `Chosen::chain_at` gives it, and the head's log line
/// carries it.
#[cfg(all(feature = "filters", feature = "gpu"))]
pub fn chain_refused_at(
    width: impl fmt::Display,
    height: impl fmt::Display,
    why: impl fmt::Display,
) -> String {
    format!("at {width}x{height}: {why}")
}

/// How a log line about a shader names it: its vtlook `name` in `file`
/// at the filter's `line`, the filter's `place` among the vtlook's `of`
/// spatial filters, and the shader's own name and file. `Chosen::about_shader`
/// gives it.
#[cfg(feature = "filters")]
pub fn vtlook_spatial_shader(
    name: impl fmt::Display,
    file: impl fmt::Display,
    line: impl fmt::Display,
    place: impl fmt::Display,
    of: impl fmt::Display,
    shader: impl fmt::Display,
    shader_file: impl fmt::Display,
) -> String {
    format!(
        "vtlook {name} ({file}:{line}): spatial filter {place} of {of}, {shader} ({shader_file})"
    )
}

/// Text that `described` shows or passes on.
#[cfg(feature = "filters")]
pub const BIT_GRAY: &str = "8-bit gray";

/// Text that `unmet` shows or passes on.
#[cfg(feature = "filters")]
pub fn min_depth(depth: impl fmt::Display) -> String {
    format!("min-depth {depth}")
}

/// Text that `unmet` shows or passes on.
#[cfg(feature = "filters")]
pub fn max_depth(depth: impl fmt::Display) -> String {
    format!("max-depth {depth}")
}

/// Text that `unmet` shows or passes on.
#[cfg(feature = "filters")]
pub fn min_size_x(width: impl fmt::Display, height: impl fmt::Display) -> String {
    format!("min-size {width}x{height}")
}

/// Text that `unmet` shows or passes on.
#[cfg(feature = "filters")]
pub fn max_size_x(width: impl fmt::Display, height: impl fmt::Display) -> String {
    format!("max-size {width}x{height}")
}

/// Text that `unmet` shows or passes on.
#[cfg(feature = "filters")]
pub fn min_dpi(d: impl fmt::Display) -> String {
    format!("min-dpi {d}")
}

/// Text that `unmet` shows or passes on.
#[cfg(feature = "filters")]
pub fn max_dpi(d: impl fmt::Display) -> String {
    format!("max-dpi {d}")
}

/// Text that `unmet` shows or passes on.
#[cfg(feature = "filters")]
pub const GPU_YES: &str = "gpu yes";

/// Text that `unmet` shows or passes on.
#[cfg(feature = "filters")]
pub const GPU_NO: &str = "gpu no";

/// How `Refused::fmt` writes a `Refused` as text.
#[cfg(feature = "session-processes")]
pub fn row_line_keeps<R>(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!("a row is not a line that vtium keeps: {e}"))
}

/// How `Refused::fmt` writes a `Refused` as text.
#[cfg(feature = "session-processes")]
pub fn frames_does_fit<R>(name: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!("the frame's {name} does not fit"))
}

/// An error that `Mirror::read` gives.
#[cfg(feature = "session-processes")]
pub const SCREEN_FILE: &str = "screen file";

/// An error that `Mirror::read` gives.
#[cfg(all(feature = "session-processes", not(feature = "scroll-pan")))]
pub const ROWS_ABOVE: &str = "rows above";

/// An error that `Mirror::read_rows` gives.
#[cfg(feature = "session-processes")]
pub const ROW_BYTES: &str = "row bytes";

/// An error that `cell_from` gives.
#[cfg(feature = "session-processes")]
pub const CLUSTER_OFFSET: &str = "cluster offset";

/// An error that `run_from` gives.
#[cfg(feature = "session-processes")]
pub const SIZED_RUN: &str = "sized run";

/// A warning that `Remote::read` logs.
#[cfg(feature = "session-processes")]
pub fn cannot_read_consoles_session<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium no longer reads from a console's session process, because a read failed: {e}"
    ))
}

/// A warning that `Remote::read` logs.
#[cfg(feature = "session-processes")]
pub fn ignores_message_consoles_session<R>(
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium ignores a message from a console's session process: {why}"
    ))
}

/// Text that `Remote::refused` shows or passes on.
#[cfg(feature = "session-processes")]
pub const PICTURE_SIZE: &str = "picture size";

/// Text that `Remote::refused` shows or passes on.
#[cfg(feature = "session-processes")]
pub const PICTURE_WIDTH: &str = "picture width";

/// Text that `Remote::refused` shows or passes on.
#[cfg(feature = "session-processes")]
pub const PICTURE_HEIGHT: &str = "picture height";

/// Text that `Remote::refused` shows or passes on.
#[cfg(feature = "session-processes")]
pub const TEXT_BYTES: &str = "text bytes";

/// An error that `Remote::take_screen` gives.
#[cfg(feature = "session-processes")]
pub fn screen_file_laid_out(cols: impl fmt::Display, rows: impl fmt::Display) -> String {
    format!("a screen file of {cols} by {rows} does not match the grid that vtium set")
}

/// An error that `Remote::take_screen` gives.
#[cfg(feature = "session-processes")]
pub const SCREEN_FILE_CAME_WITHOUT: &str = "a screen file came without its file";

/// An error that `Remote::take_screen` gives.
#[cfg(feature = "session-processes")]
pub fn screen_file(r: impl fmt::Display) -> String {
    format!("a screen file: {r}")
}

/// An error that `Remote::take_frame` gives.
#[cfg(feature = "session-processes")]
pub const FRAME_CAME_BEFORE_ANY: &str = "a frame came before any screen file";

/// An error that `Remote::take_frame` gives.
#[cfg(feature = "session-processes")]
pub fn frame_answers_keys_sent(answered: impl fmt::Display, keys: impl fmt::Display) -> String {
    format!("a frame answers {answered} keys, and vtium sent {keys}")
}

/// An error that `Remote::take_frame` gives.
#[cfg(feature = "session-processes")]
pub fn a_frame(r: impl fmt::Display) -> String {
    format!("a frame: {r}")
}

/// An error that `Remote::take_picture` gives.
#[cfg(all(feature = "session-processes", not(feature = "images")))]
pub const SHOWS_PICTURES: &str = "this build of vtium shows no pictures";

/// An error that `Remote::take_picture` gives.
#[cfg(all(feature = "session-processes", feature = "images"))]
pub fn picture_bytes_past_consoles(bytes: impl fmt::Display, limit: impl fmt::Display) -> String {
    format!("a picture of {bytes} bytes is past the console's budget of {limit}")
}

/// An error that `Remote::take_picture` gives.
#[cfg(all(feature = "session-processes", feature = "images"))]
pub fn a_picture(r: impl fmt::Display) -> String {
    format!("a picture: {r}")
}

/// An error that `Remote::drop_picture` gives.
#[cfg(all(feature = "session-processes", not(feature = "images")))]
pub const HOLDS_PICTURES: &str = "this build of vtium holds no pictures";

/// An error that `Remote::drop_picture` gives.
#[cfg(all(feature = "session-processes", feature = "images"))]
pub fn picture_one_holds(id: impl fmt::Display) -> String {
    format!("picture {id} is not one that vtium holds")
}

/// An error that `Remote::take_text` gives.
#[cfg(feature = "session-processes")]
pub fn a_text(r: impl fmt::Display) -> String {
    format!("a text: {r}")
}

/// An error that `Remote::take_text` gives.
#[cfg(feature = "session-processes")]
pub const TEXT_UTF: &str = "a text is not UTF-8";

/// An error that `Remote::take_copy_answer` gives.
#[cfg(feature = "session-processes")]
pub fn copy_one_asked(id: impl fmt::Display) -> String {
    format!("copy {id} is not one that vtium asked for")
}

/// An error that `Remote::take_copy_answer` gives.
#[cfg(feature = "session-processes")]
pub const COPY_WAITS_MORE: &str = "the copy waits no more";

/// An error that `Remote::take_copy_answer` gives.
#[cfg(feature = "session-processes")]
pub fn links_address_bytes(bytes: impl fmt::Display) -> String {
    format!("a link's address of {bytes} bytes")
}

/// A warning that `Remote::paste` logs.
#[cfg(feature = "session-processes")]
pub fn pastes_nothing_bytes_past<R>(
    len: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium pastes nothing: {len} bytes is more than a paste can hold"
    ))
}

/// A warning that `Remote::login_picture` logs.
#[cfg(all(feature = "session-processes", feature = "images"))]
pub fn cannot_pass_login_picture<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot pass the login picture to a console's session process: {e}"
    ))
}

/// A warning that `Remote::send_text` logs.
#[cfg(feature = "session-processes")]
pub fn cannot_make_memory_file<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot make the memory file of a message to a console's session process: {e}"
    ))
}

/// A warning that `Remote::send_with` logs.
#[cfg(feature = "session-processes")]
pub const CONSOLES_SESSION_PROCESS_READS: &str = "vtium drops a message to a console's session process, because the session process reads nothing";

/// A warning that `Remote::send_with` logs.
#[cfg(feature = "session-processes")]
pub fn cannot_send_consoles_session<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot send to a console's session process: {e}"
    ))
}

/// A warning that `console_shares` logs.
pub fn head_consoles_more_than<R>(
    name: impl fmt::Display,
    asked: impl fmt::Display,
    head: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display-group {name}: vtium opens {head} consoles, the most that display-group-consoles-max allows. The line consoles = {asked} asks for more"
    ))
}

/// A warning that `console_shares` logs.
pub fn head_consoles_max_leaves<R>(
    name: impl fmt::Display,
    total: impl fmt::Display,
    given: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display-group {name}: consoles-max ({total}) leaves the display group {given} consoles"
    ))
}

/// A warning that `made` logs.
pub fn head_top_levels_value<R>(
    name: impl fmt::Display,
    r: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display-group {name}: vtium keeps the top-level value: {r}"
    ))
}

/// A warning that `Head::black_and_white_joins` logs.
pub fn display_shows_only_black<R>(
    name: impl fmt::Display,
    value: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "Display {name} shows only black and white. vtium told the programs that already run on display group {value} that they have 24-bit color. The programs keep 24-bit color until they start again."
    ))
}

/// A warning that `Head::hang_up` logs.
pub fn head_last_display_gone<R>(
    value: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display-group {value}: when-display-lost hangs up the sessions of the display group. The last display of the display group is gone"
    ))
}

/// An error line that `Head::session_ended` logs.
pub fn head_session_console_ended<R>(
    value: impl fmt::Display,
    id: impl fmt::Display,
    as_secs: impl fmt::Display,
    quick_restarts: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display-group {value}: the session of console {id} ended within {as_secs} s of its start, more than {quick_restarts} times in a row"
    ))
}

/// A warning that `Head::session_ended` logs.
pub fn head_console_program_ended<R>(
    value: impl fmt::Display,
    id: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display-group {value}: console {id}: the program of the console ended under oneshot and does not start again"
    ))
}

/// Text that `place_display` shows or passes on.
pub fn on_vt(vt: impl fmt::Display) -> String {
    format!(" on VT {vt}")
}

/// An error that `place_display` gives.
pub fn display_stays_dark_rule(
    name: impl fmt::Display,
    vt: impl fmt::Display,
    line: impl fmt::Display,
    other: impl fmt::Display,
) -> String {
    format!(
        "display {name} stays dark{vt}: the rule on line {line} of vtium.conf gives the display to display group {other}, which runs on other VTs"
    )
}

/// An error that `place_display` gives.
pub fn display_stays_off_rule(name: impl fmt::Display, line: impl fmt::Display) -> String {
    format!("display {name} stays off: the rule on line {line} of vtium.conf sends it to off")
}

/// Text that `place_display` shows or passes on.
pub fn display_stays_off_rule_2(name: impl fmt::Display) -> String {
    format!("display {name} stays off: no rule in vtium.conf matches it")
}

/// An error that `place_display` gives.
pub fn add_rule_give_head(unclaimed: impl fmt::Display, rule: impl fmt::Display) -> String {
    format!("{unclaimed}. Add the rule `{rule}` to send the display to a display group.")
}

/// An error that `place_display` gives.
pub fn head_conf_runs_vt(unclaimed: impl fmt::Display, rule: impl fmt::Display) -> String {
    format!(
        "{unclaimed}. No display group of vtium.conf runs on this VT. Name this VT in the `vt` key of a `[display-group NAME]` section. Then add the rule `{rule}`."
    )
}

/// An error that `place_display` gives.
pub fn conf_declares_head_give(unclaimed: impl fmt::Display, rule: impl fmt::Display) -> String {
    format!(
        "{unclaimed}. vtium.conf declares no display group. Add a `[display-group NAME]` section for a display group. Then add the rule `{rule}`."
    )
}
