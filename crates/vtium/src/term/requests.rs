//! What a session asks of the compositor: the bell, the clipboard, a
//! font, a grid, a blank, a display and a copied selection, and the
//! compositor's answers. The module holds no value yet, because the head
//! still takes each request from the terminal. Each joins it as it
//! crosses the seam.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": what crosses from a session to the compositor.
