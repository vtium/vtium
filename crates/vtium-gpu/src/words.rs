//! What vtium-gpu says: the reason the adapter refuses a texture, and the
//! errors of a vtlook's chain of spatial filters, which the console logs
//! and vtium-config shows beside the Effects tab's picture.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.

/// Why the adapter refuses a 2D texture of half floats: such a texture
/// can only be a 3D texture. The GPU path's error carries it.
pub const RGBA16F_IS_3D: &str = "an RGBA16F texture can only be a 3D texture";

/// The error of a vtlook's checking stage when a shader's reach, at a
/// display or picture of `width` by `height` pixels, is not a whole number
/// of pixels. The console logs it, and vtium-config shows it beside the
/// Effects tab's picture.
#[cfg(feature = "filters")]
pub fn reach_unknown(width: u32, height: u32) -> String {
    format!(
        "found a reach vtium cannot work out at {width}x{height}, needs a whole number of pixels from 0"
    )
}

/// The error of a vtlook's checking stage when the chain of its spatial
/// filters, at a display or picture of `width` by `height` pixels, passes
/// a cap, as `why` says. The console logs it, and vtium-config shows it
/// beside the Effects tab's picture.
#[cfg(feature = "filters")]
pub fn chain_refused(width: u32, height: u32, why: &str) -> String {
    format!("at {width}x{height}: {why}")
}
