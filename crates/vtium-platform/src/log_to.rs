//! The log calls that a words function of a log line hands its text to.
//!
//! A log line's words function in a words.rs writes its text as
//! [`fmt::Arguments`] and passes them to the call one of these returns, as
//! `words::cannot_open_e(node, &e, log_to::warn("input"))`. The text is
//! formatted once, by the logger, and each call site costs what a
//! `log::warn!` of its own would, so moving the words costs the console's
//! binary nothing.
//!
//! References:
//! - ADR-1514 D6: what moving the console's words may cost its binary.

use std::fmt;

use log::Level;

/// A line at warn level under `target`, which is `module_path!()` where the
/// line names no target of its own.
pub(crate) fn warn(target: &'static str) -> impl FnOnce(fmt::Arguments<'_>) {
    at(Level::Warn, target)
}

/// A line at error level under `target`, as [`warn`] gives.
pub(crate) fn error(target: &'static str) -> impl FnOnce(fmt::Arguments<'_>) {
    at(Level::Error, target)
}

/// A line at `level` under `target`, as [`warn`] gives.
pub(crate) fn at(level: Level, target: &'static str) -> impl FnOnce(fmt::Arguments<'_>) {
    move |text| line(level, target, text)
}

/// Logs `text`, as `log::log!` does: only at a level the build and the
/// logger keep.
#[inline(never)]
fn line(level: Level, target: &'static str, text: fmt::Arguments<'_>) {
    if level <= log::STATIC_MAX_LEVEL && level <= log::max_level() {
        log::logger().log(
            &log::Record::builder()
                .args(text)
                .level(level)
                .target(target)
                .build(),
        );
    }
}
