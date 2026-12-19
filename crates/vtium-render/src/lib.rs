#![forbid(unsafe_code)]
// What a frame draws comes from a program (docs/architecture.md,
// "Determinism"): nothing it writes can panic the renderer.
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
//! Rendering.
//!
//! Draws `vtium-term`'s frames into a display buffer on the CPU: each cell
//! through the drawn-glyph cache, its decorations as tinted sprites, the
//! cursor and the pointer, in any of four orientations, redrawing only the
//! cells a buffer lacks and returning them as damage. ADR-1300 records the
//! design: glyphs cached under their text in four pools, stored at 1 bit
//! and at the font's own size, drawn uncached when the cache is full, and
//! each run of a row's drawn cells composed in a row scratch and written a
//! pixel line at a time.
//!
//! ```
//! use vtium_font::{Font, Unifont};
//! use vtium_render::{Canvas, Config, DrawState, Renderer};
//! use vtium_term::{Age, Cursor, Damage, Frame, Glyph, Line, LineId, Palette, Rgb, Style, Width};
//!
//! let mut line = Line::new(LineId::new(1), 4);
//! line.write(0, Glyph::Char('h'), Width::Narrow, &Style::DEFAULT, None);
//! let damage = Damage::new(4, 1);
//! let palette = Palette::new([Rgb::default(); 256], Rgb::new(200, 200, 200), Rgb::new(0, 0, 0));
//! let frame = Frame::new(vec![&line], &damage, &palette, Age::NEVER, Cursor::default(), false);
//!
//! let mut r = Renderer::new(Font::new(Unifont::new(16)), 32, 16, Config::default());
//! let mut canvas = Canvas::new(32, 16, 0);
//! // a new buffer's contents are unknown: age 0 draws it whole
//! let drawn = r.draw(&frame, &mut canvas, 0, &DrawState::default());
//! assert_eq!(drawn.damage.len(), 1);
//! assert_eq!(drawn.stats.cells, 4);
//! ```
//!
//! Each `draw` takes the buffer's age from the display, 1 when it holds the
//! frame drawn last, and draws only what that buffer lacks, keeping the
//! history itself: each cell carries the frame that last changed it. A
//! frame with no damage changed nothing and is not swapped.
//!
//! The display buffer is a [`Target`], which only takes runs of pixels:
//! device memory is never read. A [`Canvas`] keeps them in memory, for
//! tests and tier 2; a [`Mapped`] writes them into a mapped dumb buffer.
//!
//! With the `gpu` feature, the `gpu` module holds the GPU path: the safe
//! `Gl` trait it draws through and the pipeline of slots each frame passes
//! (ADR-1303).
//!
//! # Bounds
//!
//! Each bound is defined once in `src/bounds.rs` and tabulated in the
//! crate's README: [`POOL_BYTES_PERFORMANCE`], [`ROW_SCRATCH_MAX`] and
//! [`RENDER_TIMER_SAMPLES`].

mod arrow;
mod beside;
mod blend;
mod bounds;
mod cache;
mod compose;
mod damage;
mod deco;
#[cfg(feature = "filters")]
pub mod filter;
#[cfg(feature = "gpu")]
pub mod gpu;
#[cfg(feature = "bidi")]
pub mod joined;
mod link_row;
mod mono;
mod notice;
#[cfg(feature = "images")]
mod picture;
mod pointer_file;
mod reach;
mod renderer;
mod skip;
mod sprite;
mod start;
mod stored;
#[cfg(feature = "bidi")]
pub mod syllable;
mod target;
mod timer;
mod trig;
mod variant;
mod words;

pub use arrow::Arrow;
#[cfg(feature = "gpu")]
pub use bounds::GPU_IDLE_FRAMES;
#[cfg(feature = "images")]
pub use bounds::PICTURE_CACHE_SCREENS;
pub use bounds::{
    OVERSCAN_ROWS, POINTER_SIDE_MAX, POINTER_SVG_BYTES_MAX, POINTER_THEME_PIXELS_MAX,
    POOL_BYTES_PERFORMANCE, RENDER_TIMER_SAMPLES, ROW_SCRATCH_MAX, XCURSOR_FILE_MAX,
    XCURSOR_TOC_MAX,
};
pub use cache::{Budgets, CacheCounts, Profile, Storage};
pub use mono::Depth;
#[cfg(feature = "images")]
pub use notice::Sprite;
pub use notice::{
    Colors, Drawing, Mark, Notice, NoticeReport, Picture, Placed, Surface, TEXT_BESIDE_MIN, quote,
};
#[cfg(feature = "images")]
pub use picture::{PictureCounts, PlacedPicture, SELECTION_TINT, placed_picture};
pub use pointer_file::{PictureSizes, PointerPictures, svg as pointer_file_svg};
#[cfg(any(test, feature = "test-hooks"))]
#[doc(hidden)]
pub use renderer::TestInk;
#[cfg(feature = "scroll-pan")]
pub use renderer::ring::RING_EXTRA_ROWS;
pub use renderer::{
    BlinkStyle, Config, DecoColor, DecorationColors, DrawState, Drawn, PartialRow, Placement,
    PointerShape, Renderer, Stats, TextBlink, grid_origin,
};
pub use target::{Canvas, Mapped, Orientation, Rect, Target};
pub use timer::{RenderTimer, Report};

/// Whether this build's renderer draws a frame's image placements: true
/// with the `images` feature. A head offers sixel and kitty graphics only
/// while every one of its displays draws them (ADR-1100 D10).
pub const DRAWS_PLACEMENTS: bool = cfg!(feature = "images");
