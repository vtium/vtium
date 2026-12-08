#![forbid(unsafe_code)]
// Determinism under hostile input (docs/architecture.md, "Determinism"):
// a configuration file is untrusted input, and nothing in one can panic
// the console.
#![deny(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo
)]
//! The `vtium` binary's logic, apart from the wiring: the configuration
//! and command line, the terminfo entry and the XTGETTCAP table generated
//! from it, the login child's command and environment, the respawn policy,
//! and the rules the terminal wiring follows (the blink timer, the font
//! fallback and the pointer's shape and pictures).
//!
//! Each is a function of what it is given, time included, so a unit test
//! drives it without a VT, a display or a pty. The crate's README says
//! what each part does and why, and the bounds it sets.

#[cfg(feature = "images")]
pub mod animation;
pub mod app;
pub mod blank;
pub mod blink;
pub mod check;
pub mod child;
pub mod config;
pub mod config_tool;
pub mod console;
pub mod control;
pub mod deferred;
pub mod font;
// The frame clock asks for the frames of a look whose shaders read the
// time, which only the GPU path draws.
#[cfg(all(feature = "gpu", feature = "filters"))]
mod frame_clock;
pub mod getty;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod grab;
pub mod head;
pub mod helper;
pub mod hints;
pub mod hook;
mod joined;
pub mod kernel;
pub mod layout;
pub mod log_to;
pub mod logger;
pub mod notice;
mod ordered;
pub mod osd;
pub mod painter;
pub mod pointer;
pub mod pointer_file;
pub mod power;
pub mod respawn;
#[cfg(test)]
mod scratch;
#[cfg(feature = "smooth-scroll")]
pub mod slide;
pub mod start;
pub mod status;
pub mod survive;
pub mod sync;
pub mod term;
pub mod termcap;
pub mod trial_grant;
pub mod video;
pub mod wait;
pub mod warn;
pub mod words;
