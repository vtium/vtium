#![forbid(unsafe_code)]
// The terminal's replies are untrusted input: nothing they hold can panic
// the reader.
#![deny(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo
)]
//! What vtium-config knows of the terminal it runs in.
//!
//! [`probe`] gives the terminal a level of support, bare, partial or
//! native, which says what styled output may use there, and asks the
//! terminal only when that is safe. [`env`](mod@env) reads what `TERM`, `COLORTERM`
//! and `NO_COLOR` say of it. [`raw`] asks a batch of queries in raw mode
//! and waits for the replies, which `use-frit`, `preview` and the probe
//! do, and [`reply`] reads the replies, for those batches and for the
//! TUI's decoders. [`query`] holds the queries' bytes.
//!
//! References:
//! - ADR-1407 D4, D5 and D6: the levels, the probe and this crate.

pub mod env;
pub mod probe;
pub mod query;
pub mod raw;
pub mod reply;
