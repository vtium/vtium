//! Tier 2: what the renderer draws in memory, compared pixel for pixel
//! with baselines.
//!
//! [`screens`] holds the screens and where each one's baseline lives,
//! [`draw`] draws them through `vtium-term` and `vtium-render`, [`ppm`],
//! [`tol`] and [`compare`] read and judge the images as tier 3 does, and
//! [`runner`] runs them all and writes the [`report`]. [`bands`] checks
//! that a screen drawn with line spacing keeps its text as it is drawn
//! without it. [`fonts`] fetches the outline fonts the outline screens
//! draw with, [`inkfont`] builds the ink test font the ink screens draw
//! with, [`fitfont`] builds the short symbol font the glyph-fit screens
//! merge behind DejaVu Sans Mono, [`colorset`] builds
//! the vitrified set the color glyph screen draws with, [`notices`] the
//! words of the screens of vtium's notices and on-screen display, and
//! [`pictures`] the sixel and kitty strings of the picture screens.
//! [`pointers`] makes the pointer pictures of the pointer file screens,
//! from vtium's own `pointers.svg` and from a pinned cursor file.
//! With the `gpu` feature, `gpu` draws the screens on the GPU path and
//! judges them against the CPU path's drawing. [`reference`] holds tier
//! 2's own Rust versions of the shaders only the GPU path draws,
//! [`clock`] what the screens drawn on the frame clock should show, and
//! [`slide`] what the screens drawn while the grid slides should show.
//! [`trace`] checks that each screen names the requirements it verifies
//! and the reasons it narrows its test configurations. [`testcases`] draws
//! each test case of the test repository in each test configuration and
//! judges it against its baseline there.
//! With the `wire` feature, `wire` takes each frame through the screen's
//! codec before it draws, when a run asks for the wire option.

pub mod bands;
pub mod clock;
pub mod colorset;
pub mod compare;
pub mod draw;
pub mod fitfont;
pub mod fonts;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod inkfont;
pub mod notices;
pub mod pictures;
pub mod pointers;
pub mod ppm;
pub mod reference;
pub mod report;
pub mod runner;
pub mod screens;
pub mod slide;
pub mod testcases;
pub mod tol;
pub mod trace;
#[cfg(feature = "wire")]
pub mod wire;
