//! Words of `term`: the log lines, errors and texts that its
//! files show a person.

#[cfg(any(feature = "images", feature = "session-processes"))]
use std::fmt;

/// An error that `Input::fold` gives.
#[cfg(feature = "session-processes")]
pub const NOTE_UTF: &str = "a note that is not UTF-8";

/// An error that `Input::fold` gives, for a pointer report, a hovered
/// cell or a change to the selection at a cell past the console's grid.
/// The session process logs it at debug level.
#[cfg(feature = "session-processes")]
pub const CELL_PAST_GRID: &str = "a character cell outside the console's grid";

/// An error that `session` gives.
#[cfg(feature = "images")]
pub const CONSOLE_HAS_PTY: &str = "the console has no pty";

/// A warning that `Pictures::give` logs.
#[cfg(feature = "images")]
pub fn images_cannot_shown_character<R>(
    w: impl fmt::Display,
    h: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot show images with character cells of {w}x{h}"
    ))
}

/// An error that `Answer::fold` gives.
#[cfg(feature = "session-processes")]
pub const FONTS_NAME_UTF: &str = "a font's name that is not UTF-8";

/// An error that `unfit` gives.
#[cfg(feature = "session-processes")]
pub fn frames_does_fit_screen(what: impl fmt::Display) -> String {
    format!("the frame's {what} does not fit the screen file")
}

/// An error that `Encoder::write` gives.
#[cfg(feature = "session-processes")]
pub const TERMINALS_GRID_SCREEN_FILES: &str = "the terminal's grid is not the screen file's";

/// Text that `Encoder::write` shows or passes on.
#[cfg(all(feature = "session-processes", feature = "scroll-pan"))]
pub const ROWS_ABOVE: &str = "rows above";

/// Text that `Encoder::write` shows or passes on.
#[cfg(feature = "session-processes")]
pub const HOVERED_LINK: &str = "hovered link";

/// An error that `run_to` gives.
#[cfg(feature = "session-processes")]
pub const SIZED_RUN: &str = "sized run";

/// Text that `hint_to` shows or passes on.
#[cfg(feature = "session-processes")]
pub const HINTS_LINK: &str = "hint's link";

/// The log line of a picture that the console `id` of head `head` did not
/// show, with `name`, the picture protocol it came by, and `why`, the
/// reason.
#[cfg(feature = "images")]
pub fn picture_refused<R>(
    head: impl fmt::Display,
    id: impl fmt::Display,
    name: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display-group {head}: console {id}: {name}: {why}"
    ))
}

/// The log line of [`picture_refused`] for a reason that came `n` times
/// over.
#[cfg(feature = "images")]
pub fn picture_refused_times<R>(
    head: impl fmt::Display,
    id: impl fmt::Display,
    name: impl fmt::Display,
    why: impl fmt::Display,
    n: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display-group {head}: console {id}: {name}: {why} ({n} times)"
    ))
}
