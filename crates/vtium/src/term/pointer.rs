//! The session's half of the pointer: mouse reports, the selection, the
//! wheel and the hovered link. The compositor keeps the pointer's shape
//! and draws it. The module holds no code yet, because the head still
//! handles both halves.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": the pointer crosses the seam in cells and pixels.
