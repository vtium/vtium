//! The demonstration set (vtium/vtium#142): vtium's test card, drawn by
//! the renderer in memory for each display profile.
//!
//! [`card`] writes the card's byte stream, [`bars`] draws vtium's message
//! bars on the screen after it, [`profiles`] holds the display
//! profiles and how each arrays the card, [`fonts`] pins the outline
//! fonts and generates the jetbrains-mono set's glyphs, [`draw`] draws a profile's
//! screens and its collage, [`png`] reads and writes them, [`docs`] lays
//! out `docs/specimens/`, and [`check`] writes it or judges it. The test
//! module `tiers` holds each built-in look to what it promises on each
//! install tier.

pub mod bars;
pub mod card;
pub mod check;
pub mod docs;
pub mod draw;
pub mod fonts;
pub mod png;
pub mod profiles;
#[cfg(test)]
pub mod tiers;
pub mod title;
