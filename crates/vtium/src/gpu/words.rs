//! Words of `gpu`: the log lines, errors and texts that its
//! files show a person.

use std::fmt;

/// How `End::fmt` writes a `End` as text.
pub const GL_ERROR_TWO_DISPLAYS: &str = "a GL error in two of a display's frames in a row";

/// How `End::fmt` writes a `End` as text.
pub fn gl_error_displays_last<R>(
    failed_in_window: impl fmt::Display,
    window: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "a GL error in {failed_in_window} of a display's last {window} frames"
    ))
}

/// An error that `Result::target` gives.
pub const IMPORT_KEPT_LOST: &str = "an import kept and lost";

/// Text that `HeadGpu::hold` shows or passes on.
pub fn display_refused_again_after(trips_back: impl fmt::Display, e: impl fmt::Display) -> String {
    format!(
        "a display refused it again after {trips_back} trips back to it in this run, the last {e}"
    )
}

/// Text that `HeadGpu::failed` shows or passes on.
pub fn the_last(end: impl fmt::Display, e: impl fmt::Display) -> String {
    format!("{end}, the last {e}")
}

/// An error that `HeadGpu::raise_a_set_up_fault` gives.
#[cfg(any(test, feature = "test-hooks"))]
pub const TESTS_GPU_TOO_SMALL: &str = "the test's GPU is too small for the display";

/// An error that `HeadGpu::set_up` gives.
pub fn x_buffer_passes_gpus(
    width: impl fmt::Display,
    height: impl fmt::Display,
    renderbuffer: impl fmt::Display,
    width2: impl fmt::Display,
    height2: impl fmt::Display,
) -> String {
    format!(
        "its {width}x{height} buffer passes the GPU's largest renderbuffer, {renderbuffer}, or its largest viewport, {width2}x{height2}"
    )
}

/// An error that `HeadGpu::draw_through` gives.
pub const DISPLAY_DRAWN_BEFORE_SET: &str = "a display drawn before its set-up";
