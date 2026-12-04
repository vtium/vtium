//! Words of `head::view`: the log lines, errors and texts that its
//! files show a person.

use std::fmt;

/// A warning that `View::hand_colors` logs.
#[cfg(feature = "filters")]
pub fn display_keeps_previous_colors<R>(
    video: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display {video} keeps its previous colors: vtium has no memory for the vtlook's color table: {e}"
    ))
}

/// A warning that `View::tell_way` logs.
#[cfg(feature = "scroll-pan")]
pub fn display_cannot_pan_because<R>(
    name: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "Display {name} cannot pan, because its driver does not allow it. The display scrolls by copying instead."
    ))
}

/// A warning that `View::ask_buffers` logs.
#[cfg(feature = "scroll-pan")]
pub fn cannot_set_up_buffers<R>(
    video: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "cannot set up the buffers of display {video} for scrolling: {e}"
    ))
}

/// A warning that `Presented::present` logs.
pub fn cannot_swap_display<R>(
    video: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot swap display {video}: {e}"))
}

/// A warning that `ScrollDraw::configured` logs.
pub const BUILD_HAS_FASTER_SCROLLING: &str = "This build of vtium has no faster scrolling, so it ignores scroll-draw and redraws every line a scroll moves.";
