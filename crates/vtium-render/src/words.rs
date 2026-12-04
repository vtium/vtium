//! What vtium-render says outside its GPU path and its filters: why a
//! pointer picture is refused, which the console logs, and why the GPU
//! renderer refuses a display or a buffer.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.

use std::fmt;

/// Why a pointer picture of `width` by `height` pixels is refused: a side
/// is 0 or past `pointer_side_max`.
pub fn picture_size(
    width: impl fmt::Display,
    height: impl fmt::Display,
    pointer_side_max: impl fmt::Display,
) -> String {
    format!("a picture of {width} × {height} pixels, outside 1 to {pointer_side_max} a side")
}

/// Why a pointer picture of `width` by `height` pixels is refused: its rows
/// hold `bytes` bytes, not 4 for each pixel.
pub fn picture_bytes(
    width: impl fmt::Display,
    height: impl fmt::Display,
    bytes: impl fmt::Display,
) -> String {
    format!("a picture of {width} × {height} pixels whose rows hold {bytes} bytes")
}

/// Why a pointer picture of `width` by `height` pixels is refused: its
/// hotspot, `x`,`y`, lies outside it.
pub fn hotspot_outside(
    x: impl fmt::Display,
    y: impl fmt::Display,
    width: impl fmt::Display,
    height: impl fmt::Display,
) -> String {
    format!("a picture whose hotspot {x},{y} lies outside its {width} × {height} pixels")
}

/// Why a pointer picture is refused: a pixel's color is above its alpha,
/// which premultiplied pixels never are.
pub const COLOR_ABOVE_ALPHA: &str = "a picture with a color above its alpha";

/// Why the GPU renderer refuses a display of 1 bit to a pixel: present does
/// not reduce the depth yet.
#[cfg(feature = "gpu")]
pub const NO_ONE_BIT: &str = "the GPU path draws no 1-bit display until present reduces the depth";

/// Why the GPU renderer refuses a pipeline or a buffer that is not its
/// display's.
#[cfg(feature = "gpu")]
pub const NOT_RENDERER_DISPLAY: &str = "the pipeline or the buffer is not the renderer's display";

/// The comment that opens vtium's pointer file, a line of the file to each
/// item, wrapped at 78 columns for a terminal editor. A person reads it on
/// opening the installed file to draw a pointer of their own.
pub const POINTER_FILE_HEADER: [&str; 14] = [
    "<!--",
    "  vtium's own pointer pictures: one symbol for each pointer shape that a",
    "  program can ask for. Each symbol's id is the shape's name, its viewBox",
    "  sets its proportions, and data-hotspot is the point the pointer names, in",
    "  the viewBox's units.",
    "",
    "  The format is described in the pointer file reference:",
    "  https://vtium.github.io/vtium/reference/pointer-file/",
    "",
    "  To draw your own pointer, copy this file, change its symbols in an SVG",
    "  editor, and point pointer-theme in vtium.conf at the copy. vtium writes",
    "  this file from the pictures built into it, so a change to the installed",
    "  file is lost at the next upgrade.",
    "-->",
];
