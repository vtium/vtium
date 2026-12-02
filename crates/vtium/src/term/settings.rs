//! The settings a session's terminal takes from vtium.conf: the palette,
//! the switches of the window operations, the scrollback's bounds and the
//! image limits among them. A session reads no file, so the compositor
//! gives it these. The module holds no value yet, because the head still
//! sets each one on the terminal.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": a session process opens no file of its own.
