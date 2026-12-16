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
        "display {video} keeps its previous colors. vtium has no memory for the color table of the vtlook: {e}"
    ))
}

/// A warning that `View::tell_way` logs.
#[cfg(feature = "scroll-pan")]
pub fn display_cannot_pan_because<R>(
    name: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "Display {name} scrolls by a copy of its lines, because the display's driver does not allow a pan."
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
        "vtium cannot set up the scroll buffers of display {video}: {e}"
    ))
}

/// A warning that `Presented::present` logs.
pub fn cannot_swap_display<R>(
    video: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("vtium cannot swap display {video}: {e}"))
}

/// A warning that `ScrollDraw::configured` logs.
pub const BUILD_HAS_FASTER_SCROLLING: &str = "vtium ignores scroll-draw and draws again every line that a scroll moves. This build of vtium has no faster scroll.";
