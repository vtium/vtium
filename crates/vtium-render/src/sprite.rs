//! Shapes vtium draws itself, as it draws its box-drawing sprites, from
//! the cell's size alone and with no font.
//!
//! [`hollow_box`] is what vtium's own messages and the terminal draw for a
//! character that the built-in font lacks: a hollow box as wide as the
//! character's cells. vtium-font draws it, beside its sprites, so the
//! built-in font's face draws the same box.
//!
//! References:
//! - ADR-1204 D1: a character the built-in font lacks draws as a hollow
//!   box as wide as its cells, which vtium draws itself.

pub use vtium_font::sprite::hollow_box;
