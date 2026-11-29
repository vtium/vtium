//! The unused-code check, `make unused`. rustc's dead-code lint covers
//! private items only, so a `pub` item of a library crate that nothing in
//! the workspace uses is never flagged. This check lists every such item:
//! each bare `pub` fn, const, static, struct, enum, union, trait, type
//! alias, and method or constant of an inherent impl block, that no code
//! outside tests names. It also lists every `allow(dead_code)` and
//! `expect(dead_code)` outside tests, with the item it covers. It reads
//! the source with the lexer and the source tree of the words check,
//! tools/strings, so it builds no crate. A mention counts by its name, and
//! where the check cannot tell which item a mention means, it counts it
//! for each, so the check errs toward calling an item used.
//!
//! References:
//! - ADR-1515 D1: the check and its findings.
//! - ADR-1515 D2: what counts as a use, and how the check errs toward
//!   calling an item used.
//! - ADR-1515 D3 and D4: what is never dead, and the exemption table,
//!   `tools/unused/exempt.tsv`.

#![forbid(unsafe_code)]

pub mod check;
pub mod items;

pub use check::{Finding, Report, check};
