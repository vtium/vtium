//! The name of vtium's built-in font in its sets, and the test of whether
//! its list holds a character: the part of the font's account that both
//! the library and `build.rs` read. `build.rs` includes this file beside
//! `cut.rs`, which cuts the strikes with the list, and the library reads
//! both through `set::own`.
//!
//! References:
//! - ADR-1204 D1: the built-in font, its name and its list.

/// The font's name in its sets' provenance, where a set's name holds no
/// space.
pub const SET_NAME: &str = "vtium-builtin";

/// Whether `ranges` holds `cp`.
pub(crate) fn listed(ranges: &[(u32, u32)], cp: u32) -> bool {
    ranges.iter().any(|&(a, b)| (a..=b).contains(&cp))
}
