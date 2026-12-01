#![forbid(unsafe_code)]
// Determinism under hostile input (docs/architecture.md, "Determinism"):
// a vtlook and its shader files are untrusted input, and nothing in them
// can panic the console.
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
//! The join of vtium-render's GPU path to vtium-platform's GL context,
//! which the console and vtium-config both draw through.
//!
//! vtium-render draws through its `Gl` trait, and vtium-platform holds
//! the GL context and every unsafe call to GL. Neither crate depends on
//! the other, so [`PlatformGl`] implements the trait over the context
//! here. The console draws each head's frames through it, and vtium-config
//! draws the Effects tab's picture of a vtlook's spatial filters through
//! it, in its own process.
//!
//! With the `filters` feature, [`chain`] turns a vtlook's spatial filters
//! into the chain of shader pieces the pipeline draws, at one display's
//! size. The console and the Effects tab's picture build the chain the
//! same way, so the picture shows what the console draws.
//!
//! References:
//! - ADR-1303 D7: vtium-render's `Gl` trait, vtium-platform's safe GL type, and the adapter between them that keeps vtium-platform building without vtium-render.
//! - ADR-1304 D11, its note of 2026-11-30: the Effects tab previews a vtlook's spatial filters through the console's GPU pipeline, in vtium-config's own process.

mod adapter;
#[cfg(feature = "filters")]
mod chain;
mod words;

pub use adapter::PlatformGl;
#[cfg(feature = "filters")]
pub use chain::chain;
