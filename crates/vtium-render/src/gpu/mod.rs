//! The GPU path, behind the `gpu` feature (ADR-1303).
//!
//! The renderer draws through the safe [`Gl`] trait and never calls GL
//! itself: vtium-render forbids unsafe code, and every unsafe call to GL,
//! EGL and GBM lives in vtium-platform. The binary implements [`Gl`] with an
//! adapter over vtium-platform's GL type, and checks each call through a
//! [`Ledger`], as `StandIn`, the tests' GL, does.
//!
//! A display's frame passes through the [`Pipeline`]'s five slots: pictures
//! at another size, composition into the upright frame, color, spatial
//! effects, and present into the display's buffer. In a build with
//! `filters`, the spatial slot holds a vtlook's spatial filters as a
//! `Chain` of `Piece`s, and a chain whose shaders read the time takes
//! each frame's `Tick` from `Pipeline::set_tick`. A chain with a shader
//! that reads its previous frame keeps a history of two textures a tile
//! while it draws on the frame clock. The `measure` module's run measures
//! a vtlook's filters on a display against its frame-rate floor. The
//! renderer decides
//! what each frame draws, as on the CPU path, and draws it through the
//! pipeline with `Renderer::draw_gpu`.

mod beside;
mod box_lines;
pub(crate) mod compose;
mod gl;
pub(crate) mod glyphs;
#[cfg(feature = "filters")]
mod history;
mod ink;
mod ledger;
#[cfg(feature = "filters")]
pub mod measure;
#[cfg(any(test, feature = "test-hooks"))]
mod model;
#[cfg(feature = "filters")]
mod passes;
#[cfg(feature = "images")]
pub(crate) mod pictures;
mod pipeline;
mod region;
mod shift;
#[cfg(feature = "filters")]
mod spatial;
#[cfg(any(test, feature = "test-hooks"))]
mod stand_in;
#[cfg(feature = "filters")]
mod tick;
mod tile;
pub(crate) mod turn;
mod words;

pub use compose::{ArrowAt, COPY, Work};
pub use gl::{
    Active, Batch, Blend, ContextId, DesktopDraw, DesktopGl, DesktopProgram, Draw, DrawTarget,
    Error, ErrorKind, Fence, Filter, Format, Gl, Input, InputKind, Limits, Linked, Program, Quad,
    Size, Source, Texture, VOLUME_SIDE_MAX, Value,
};
pub use ledger::{Checked, DesktopChecked, Ledger, Resolved, TargetInfo, TextureInfo};
#[cfg(feature = "images")]
pub use pictures::PictureStep;
pub use pipeline::{Color, Config, Pipeline, Spatial};
pub use shift::shift_band;
#[cfg(feature = "filters")]
pub use spatial::{Chain, Param, Piece, Refused};
#[cfg(any(test, feature = "test-hooks"))]
pub use stand_in::{Call, GpuClock, Op, Seen, StandIn};
#[cfg(feature = "filters")]
pub use tick::Tick;
pub use tile::{Tile, tiles};
