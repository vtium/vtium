//! What the compositor sends a session: its keys, the pointer, paste,
//! focus, whether it is shown, its size and the view's scroll. The module
//! holds no value yet, because the head still reaches the terminal for
//! each of them. Each joins it as it crosses the seam.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": what crosses from the compositor to a session.
