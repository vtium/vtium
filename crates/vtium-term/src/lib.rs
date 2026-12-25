#![forbid(unsafe_code)]
// Determinism under hostile input (docs/architecture.md, "Determinism"):
// nothing a program sends can panic the terminal state.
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
//! Terminal state.
//!
//! Applies parsed actions to the screen: cells and lines, scrollback,
//! wrapping, grapheme clusters and widths, the cursor, character sets,
//! attributes (SGR), the mode registry, and the replies a program can ask
//! for (device attributes, mode reports, identification, capability
//! queries). Produces frames: what changed since a display last drew.
//!
//! # The cell, line and frame model
//!
//! ADR-1001 records the model.
//!
//! - A [`Cell`] is 8 bytes: its content and width, and the indices of its
//!   [`Style`] and its hyperlink in its line's tables.
//! - A [`Line`] owns those tables, an arena of its grapheme clusters
//!   bounded by its width, a [`LineId`]
//!   that image placements and prompt marks anchor to, and its
//!   [`LineFlags`]: the reflow flag, the shell-integration marks and the
//!   line size.
//! - [`Damage`] keeps change ages by screen position, so cells and the
//!   scrollback carry none.
//! - A [`Frame`] is what a renderer reads: the visible lines with colors
//!   resolved through the [`Palette`] at draw time, each cell marked
//!   changed or not for the reading display, and the [`Cursor`].
//!
//! # The screen
//!
//! A [`Screen`] holds the main and alternate screens' lines, the cursor,
//! the margins and tab stops, the scrollback and its view, and the
//! selection, and carries printing, cursor movement, erasing, inserting,
//! deleting and scrolling. Text is cut into grapheme clusters by UAX #29,
//! with widths from the Unicode Character Database, at the version this
//! crate's README names. A [`Terminal`] feeds the bytes a program writes
//! through `vtium-parse` and applies their actions to its screen.
//!
//! # Bounds
//!
//! Each bound is defined once in `src/bounds.rs` and tabulated in the
//! crate's README: [`COLUMNS_MAX`], [`ROWS_MAX`], [`CLUSTER_MAX`],
//! [`CLUSTER_BYTES_PER_CELL`] and the scrollback
//! caps [`SB_SIZE_CAP_SMALL`], [`SB_SIZE_CAP_MEDIUM`] and
//! [`SB_SIZE_CAP_LARGE`], which [`sb_size`] applies by the machine's
//! memory unless the configuration sets a cap, at most [`SB_SIZE_MAX`];
//! the scrollback's byte budget's fence, [`SB_MEMORY_MIN`] and
//! [`SB_MEMORY_MAX`], which [`sb_memory`] applies with a quarter of the
//! machine's memory;
//! and the replies' [`REPLIES_PENDING_MAX`], [`VERSION_MAX`], [`TERMCAP_ENTRIES_MAX`],
//! [`TERMCAP_NAME_MAX`], [`TERMCAP_VALUE_MAX`], [`XTGETTCAP_NAMES`] and
//! [`XTGETTCAP_REPLY_MAX`]; OSC 52's [`CLIPBOARD_MAX`]; OSC 50's
//! [`LOOK_TRIAL_MAX`]; OSC 8's link
//! store's [`LINKS_BYTES_MAX`]; and the stacks' [`SGR_STACK_MAX`],
//! [`COLOR_STACK_MAX`] and [`KEYBOARD_FLAGS_MAX`].

mod bounds;
mod cell;
mod damage;
mod display_text;
mod frame;
mod line;
mod links;
#[cfg(feature = "bidi")]
mod order;
mod palette;
#[cfg(feature = "images")]
mod placeholder;
mod screen;
mod scrollback;
mod style;
mod termcap;
mod terminal;
mod unicode;
mod words;

pub use bounds::{
    CLIPBOARD_MAX, CLUSTER_BYTES_PER_CELL, CLUSTER_MAX, COLOR_STACK_MAX, COLUMNS_MAX,
    KEYBOARD_FLAGS_MAX, LINKS_BYTES_MAX, LOOK_TRIAL_MAX, REPLIES_PENDING_MAX, ROWS_MAX,
    SB_MEMORY_MAX, SB_MEMORY_MIN, SB_SIZE_CAP_LARGE, SB_SIZE_CAP_MEDIUM, SB_SIZE_CAP_SMALL,
    SB_SIZE_MAX, SGR_STACK_MAX, TERMCAP_ENTRIES_MAX, TERMCAP_NAME_MAX, TERMCAP_VALUE_MAX,
    VERSION_MAX, XTGETTCAP_NAMES, XTGETTCAP_REPLY_MAX,
};
pub use cell::{Cell, ClusterOffset, Content, LinkIndex, StyleIndex, Width};
pub use damage::{Age, Damage, Move, Moves};
pub use display_text::{is_printable, printable};
pub use frame::{
    Cursor, CursorExtent, CursorShape, Frame, FrameCell, LinkHint, Overlay, blank_background, dim,
};
pub use line::{
    Glyph, Line, LineFlags, LineId, LineParts, LineSize, LinkId, PartsError, SizedRun, TextSize,
};
#[cfg(feature = "bidi")]
pub use order::{ColumnMarks, Joins, Order, RowOrderParts};
pub use palette::{PALETTE_NAMES, Palette, Special};
#[cfg(feature = "rows-beyond")]
pub use screen::Reach;
pub use screen::{Erase, Screen, WidthMethod};
pub use scrollback::{
    MINSPEC_GRID, MINSPEC_PEAK, MINSPEC_REST, SB_MEMORY_DEFAULT, SB_MEMORY_DEFAULT_IMAGES,
    SB_MEMORY_DEFAULT_MINSPEC, SB_SIZE_DEFAULT, sb_memory, sb_memory_cap, sb_size, sb_size_cap,
};
#[cfg(any(test, feature = "test-hooks"))]
pub use scrollback::{sb_memory_default, screens_bytes_max};
pub use style::{Attrs, Color, Rgb, Script, Style, UnderlineStyle};
pub use termcap::{Termcap, TermcapError};
#[cfg(feature = "bidi")]
pub use terminal::TextDirection;
pub use terminal::{
    BlankRequest, BlankTimeout, CursorStyle, DisplayRequest, Extent, GridRequest, InputStep,
    InputStop, Key, KeyEvent, Mods, MouseButton, MouseEvent, MouseTracking,
    POINTER_QUERY_NAMES_MAX, POINTER_STACK_MAX, PointerShape, Terminal, TrialOutcome, VersionError,
    clipboard_len,
};
#[cfg(feature = "images")]
pub use terminal::{ImageNote, ImageString};
pub use unicode::{ClusterWidth, Clusters, cluster_width, cluster_width_with, clusters};
/// The image pipeline's types, which a build with images reaches through
/// vtium-term (ADR-1100).
#[cfg(feature = "images")]
pub use vtium_image as images;
/// A run of kitty placeholder cells, as vtium-term reads it and hands it
/// to the image store (ADR-1100, D13).
#[cfg(feature = "images")]
pub use vtium_image::PlaceholderRun;

/// The page "Getting started" of the crates' interfaces,
/// `docs/api/getting-started.md`, included here so that `cargo test` runs
/// its code as doc tests. A change to vtium-term that breaks the page's
/// code then fails the tests. The item exists only when rustdoc collects
/// doc tests, so it adds nothing to the crate.
///
/// References:
/// - ADR-1508 D1: vtium-term's doc tests compile and run the page's code.
#[cfg(doctest)]
#[doc = include_str!("../../../docs/api/getting-started.md")]
pub struct GettingStarted;
