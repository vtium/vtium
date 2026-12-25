#![forbid(unsafe_code)]
// The terminal's replies are untrusted input, and nothing the decoder or
// the helpers are given can panic the tool.
#![deny(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo
)]
//! Terminal widgets for tools that draw with ratatui.
//!
//! [`canvas`] lays out text. [`backend`] converts ratatui cells to bytes.
//! [`input`] and [`keys`] decode the bytes that come back.
//! [`menu`], [`list_box`] and [`search`] take their data from the caller.
//! They draw with [`paint`], which also lays out and draws styled text
//! for callers that need their own controls.

pub mod backend;
pub mod canvas;
pub mod color;
pub mod input;
pub mod keys;
pub mod list_box;
pub mod menu;
pub mod paint;
pub mod search;
