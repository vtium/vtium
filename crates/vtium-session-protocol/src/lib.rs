//! The messages between the compositor and a session process, the socket
//! that carries them, and the memory files that carry what does not fit
//! in a message: each console's screen, its pictures and its text.
//!
//! Under the privilege split, each console's session runs in a session
//! process of its own: the process holds the console's pty master, parses
//! the console's output and keeps its terminal. The compositor holds the
//! displays, the input devices and the fonts, and draws every console. A
//! session process that crafted output has taken over must not reach the
//! compositor, so everything a session process sends is untrusted input
//! to the compositor, and the compositor checks every field before it uses
//! the field.
//!
//! Each message is exactly `SIZE` bytes on one `SOCK_SEQPACKET` socket,
//! which keeps each message whole. A descriptor travels with the one
//! message it belongs to, as `SCM_RIGHTS`. The reader refuses the whole
//! message for a kind it does not know, a field outside its range, a byte
//! set past the fields, a message of another size, or a descriptor where
//! none belongs. The encoding is canonical, so a message the reader
//! accepts encodes back to the same bytes, which the fuzz target `session`
//! checks. All numbers are little-endian. Bytes 0 and 1 hold the kind,
//! bytes 2 and 3 are zero, and the body follows from byte 4.
//!
//! The screen crosses through one memory file for each console, the
//! screen file, which the session process writes and the compositor only
//! reads. For each frame, the session process writes the changed rows
//! into the file and sends one `FromSession::Frame` that names them.
//! The compositor copies the named rows out of the file before it checks
//! them, because the session process can still write the file while the
//! compositor reads it. The file also carries what a frame holds beside
//! the screen's rows: the rows of history above the screen, their
//! placements, and the labels of link hints. Each row carries its sized
//! runs and, when it is drawn in another order than it was written, that
//! order. Pictures, the text of a copy and the text a program puts in the
//! clipboard cross as memory files sealed against any change, and so do
//! the terminal's settings, the font names and the login picture that the
//! compositor sends. The reader
//! of every memory file checks its seals before it trusts the file's
//! size.
//!
//! The crate depends on std and rustix only, so the compositor and the
//! session process can both depend on it.
//!
//! The broker's first message on a new session process's socket is
//! [`ToSession::Pty`], which passes the console's pty master, before the
//! compositor holds its end. A session process takes the pty from that
//! first message alone.
//!
//! Only vtium's feature `session-processes` links the crate, which no
//! shipped build names until the drawer becomes the compositor.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": what crosses each way, and the compositor's checks.
//! - ADR-1400 D4, "The third slice's design": the screen's memory file, one fixed-size message for each frame, and the copy before the check.
//! - ADR-1400 D4, "One process for each session", its edit of 2026-12-02: the terminal's settings cross from the compositor as one record.
//! - ADR-1400 D4, the later note of 2026-12-02 on the input: what the pointer's gesture, the keys and the overlay send a session process.

#![forbid(unsafe_code)]
// Determinism under hostile input (docs/architecture.md, "Determinism"):
// the compositor reads what every session process sends, so nothing a
// session process sends can panic it.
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

use std::{fmt, io};

mod fields;
mod link;
mod messages;
mod row;
mod screen;
mod sealed;
mod settings;
mod wire;

pub use fields::{
    Asked, Blank, Color, CopyWhat, Cursor, CursorShape, DisplayRequest, Extent, FontTrial, Grid,
    HintStep, Hover, Key, KeyEvent, Letters, LoginPicture, MouseTracking, Offer, Pointer,
    PointerAction, PointerButton, PointerShape, Recolor, Rgb, Select, Style, TextKind,
    TrialOutcome,
};
pub use link::{Got, Link, Refused};
pub use messages::{Frame, FromSession, ToSession};
pub use row::{Cell, Content, LineSize, Row, RowOrder, SizedRun, Width};
pub use screen::{
    Hint, Layout, Move, MoveTable, Palette, Placement, PlacementLayer, ScreenFile, ScreenWriter,
    Span,
};
pub use sealed::{read_sealed, write_sealed};
pub use settings::{BlinkText, ClusterWidth, Settings, TextDirection};

/// The size of every message, in bytes.
pub const SIZE: usize = 64;

/// The most columns a screen has, as vtium-term bounds a screen's width.
pub const COLUMNS_MAX: u16 = 8192;

/// The most rows a screen has, as vtium-term bounds a screen's height.
pub const ROWS_MAX: u16 = 2048;

/// The widest or tallest character cell, in pixels.
pub const CELL_MAX: u32 = 1024;

/// The most codepoints one grapheme cluster holds, as vtium-term keeps
/// at most 32.
pub const CLUSTER_MAX: usize = 32;

/// The bytes of grapheme clusters a row's arena holds for each of its
/// cells: one cluster of [`CLUSTER_MAX`] codepoints of 4 bytes and its
/// length byte, 129 bytes, vtium-term's own bound on one cluster's bytes.
///
/// vtium-term's line names at most one cluster from each cell, and no
/// cluster holds more, a sized run's text included, so this holds every
/// line vtium-term keeps. No smaller figure does. vtium-term holds a
/// line's clusters to 6 bytes a cell of the width it was written at, not
/// of the cells it keeps. A row the scrollback trims keeps its clusters
/// and drops its empty end, and a rewrap gathers long clusters onto a
/// narrow row, so a row can hold the longest cluster in each of its cells.
pub const ARENA_BYTES_PER_CELL: usize = 1 + CLUSTER_MAX * 4;

/// The most rows of history above the screen that one frame holds:
/// vtium-term's capture asks for at most [`ROWS_MAX`] rows on a side, and
/// holds one more for the ink those rows take from their neighbour.
pub const ABOVE_MAX: u16 = ROWS_MAX + 1;

/// The most labels of link hints that one frame holds, one for each link
/// in the view: vtium-term's link store holds at most 4096 links.
pub const HINTS_MAX: u16 = 4096;

/// The most moves of rows that one frame names, as vtium-term's scroll
/// record keeps at most 64 moves (its bound `MOVE_LOG`). A session
/// process whose record holds more since its last frame names none, and
/// marks the rows they moved as changed in place.
pub const MOVES_MAX: u8 = 64;

/// The most letters in one label of link hints. The labels of 4096 links
/// take 3 of the 26 lowercase letters each.
pub const LABEL_BYTES_MAX: usize = 8;

/// The most pictures one frame places on the screen, and the most it
/// places on the rows above it, as vtium-image's `PLACEMENTS_PER_BUFFER`
/// bounds the placements one screen buffer holds.
pub const PLACEMENTS_MAX: u16 = 4096;

/// The widest or tallest picture, in pixels, as vtium-image bounds an
/// image's side.
pub const PICTURE_SIDE_MAX: u32 = 65_535;

/// The most bytes of pixels one picture holds, four bytes a pixel:
/// 512 MiB, which holds a picture at the default `max-graphic-size` of
/// 10000 by 10000 pixels.
pub const PICTURE_BYTES_MAX: u64 = 1 << 29;

/// The most bytes of text one OSC 52 puts in the clipboard, as vtium-term
/// bounds it: 512 KiB.
pub const CLIPBOARD_BYTES_MAX: u32 = 512 * 1024;

/// The most bytes of a font's name that one OSC 50 asks for, and of the
/// names the compositor sends back: the font the head draws in, and the
/// font on trial.
pub const FONT_NAME_BYTES_MAX: u32 = 4096;

/// The most bytes of the vtium.conf text of a look that one OSC 50
/// `trial:look:` asks to try, as vtium-term bounds it: 4 KiB.
pub const LOOK_BYTES_MAX: u32 = 4096;

/// The most bytes of a look's name in the outcome of its trial, which
/// vtium.conf's name rule bounds to 64 characters of ASCII.
pub const LOOK_NAME_BYTES_MAX: u32 = 64;

/// The largest size, in points, that a font's live trial names: OSC 50's
/// trial takes at most 4 digits, as vtium-term reads it.
pub const TRIAL_POINTS_MAX: u32 = 9999;

/// The largest picture budget a console is offered, in bytes, as
/// `image-storage-limit` bounds it: 1 TiB.
pub const IMAGE_BUDGET_MAX: u64 = 1 << 40;

/// The most bytes of `TERM` in the terminal's settings, as vtium.conf
/// bounds a text value.
pub const TERM_BYTES_MAX: usize = 4095;

/// The most lines a scrollback's cap allows, as vtium-term's
/// `SB_SIZE_MAX` bounds it.
pub const SCROLLBACK_LINES_MAX: u32 = 100_000;

/// The most bytes a scrollback's budget holds, as vtium-term's
/// `SB_MEMORY_MAX` bounds `sb-memory`: 1 GiB.
pub const SCROLLBACK_BYTES_MAX: u32 = 1 << 30;

/// The longest hold of mode 2026, in milliseconds, as `sync-timeout`
/// bounds it.
pub const SYNC_TIMEOUT_MS_MAX: u16 = 10_000;

/// The fewest and the most sixel color registers, as
/// `num-color-registers` bounds them.
pub const COLOR_REGISTERS_MIN: u32 = 2;
pub const COLOR_REGISTERS_MAX: u32 = 65_535;

/// The most bytes of a link's address, as vtium-term bounds an OSC 8 URI.
pub const ADDRESS_BYTES_MAX: u32 = 2083;

/// The most bytes of selected text one copy hands the compositor: 16 MiB.
pub const COPY_BYTES_MAX: u32 = 16 << 20;

/// The most bytes of text one paste hands a session process: 16 MiB.
pub const PASTE_BYTES_MAX: u32 = 16 << 20;

/// The most lines one scroll of the view moves, either way: past the
/// largest scrollback and screen together.
pub const VIEW_SCROLL_MAX: u32 = 1 << 17;

/// The longest blank timeout a program sets, in minutes, as the Linux
/// console caps it.
pub const BLANK_MINUTES_MAX: u8 = 60;

/// The shortest cursor blink interval a frame names, in milliseconds,
/// as the Linux console takes `CSI 16 ; n ]`: from 50 to 65535.
pub const CURSOR_BLINK_MS_MIN: u16 = 50;

/// The most bytes of vtium's note on the overlay row: the longest note
/// is a copied link's address of [`ADDRESS_BYTES_MAX`] bytes after the
/// note's words, and this holds the words in any language.
pub const NOTE_BYTES_MAX: u32 = 4096;

/// Why the reader refused a message, a row, a placement or a file. The
/// reader acts on no part of what it refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The message is not [`SIZE`] bytes long, or a placement or the
    /// palette is not its own fixed size.
    Size(usize),
    /// The socket cut the message or its descriptors short.
    Truncated,
    /// The message's kind is not one this direction carries.
    Kind(u16),
    /// The named field is outside the values it allows. The name is one
    /// of the field names in [`words`], such as [`words::ROWS_ORDER`].
    Field(&'static str),
    /// A byte past the fields is not zero.
    Padding,
    /// The message came with this many descriptors, where its kind
    /// carries a different number.
    Descriptors(usize),
    /// A memory file lacks the seals its kind needs.
    Unsealed,
    /// A memory file holds this many bytes, not the bytes its message
    /// names.
    FileSize(u64),
    /// A memory file could not be read.
    Read(io::ErrorKind),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Size(n) => words::wrong_size(f, n),
            Refusal::Truncated => f.write_str(words::CUT_SHORT),
            Refusal::Kind(k) => words::unknown_kind(f, k),
            Refusal::Field(name) => words::out_of_range(f, name),
            Refusal::Padding => f.write_str(words::PADDING),
            Refusal::Descriptors(n) => words::wrong_descriptors(f, n),
            Refusal::Unsealed => f.write_str(words::UNSEALED),
            Refusal::FileSize(n) => words::wrong_file_size(f, n),
            Refusal::Read(kind) => words::unreadable(f, kind),
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "a test fails by panicking"
)]
mod tests;
pub mod words;
