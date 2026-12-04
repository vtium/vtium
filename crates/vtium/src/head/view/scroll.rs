//! How a display draws a scroll: the way vtium.conf's `scroll-draw` asks
//! for, the way each frame is drawn into the display's buffer, and the
//! buffer a view asks its display for.
//!
//! References:
//! - ADR-1310 D6: the pan, the copy and the redraw, and where the driver allows each.

use std::sync::atomic::Ordering;

use vtium_font::Face;
use vtium_platform::display::Token;
use vtium_render::{Orientation, Renderer};

use super::words;
use crate::config::Config;

/// How a display draws a scroll, as vtium.conf's `scroll-draw` asks for
/// it, at its top level or in the head's section.
///
/// References:
/// - ADR-1310 D6, "Where the driver allows it": the key's four ways.
/// - ADR-1401 D3: the key is set for each head, since the buffer belongs to
///   the display.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollDraw {
    /// Pan where the display allows it, and copy where it does not.
    Auto,
    /// Pan where the display allows it, as `Auto` does, and log a warning
    /// where the display refuses the pan and copies.
    Pan,
    /// Copy the window from a ring of drawn rows in system memory.
    Copy,
    /// Draw again every row that changed, the rows a scroll moved among
    /// them. A view draws this way until its head says otherwise, and a
    /// head that draws with the GPU, or can move to it, always does.
    #[default]
    Redraw,
}

impl ScrollDraw {
    /// The way `config`, a head's configuration, asks for. A build without
    /// `scroll-pan` draws every scroll the `redraw` way, and the first time
    /// a head asks for `pan` or `copy` it logs that once for the run.
    pub fn configured(config: &Config) -> ScrollDraw {
        let asked = match config.text(&crate::config::keys::SCROLL_DRAW) {
            Some("pan") => ScrollDraw::Pan,
            Some("copy") => ScrollDraw::Copy,
            Some("redraw") => ScrollDraw::Redraw,
            _ => ScrollDraw::Auto,
        };
        if cfg!(feature = "scroll-pan") {
            return asked;
        }
        static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if matches!(asked, ScrollDraw::Pan | ScrollDraw::Copy)
            && !TOLD.swap(true, Ordering::Relaxed)
        {
            log::warn!("{}", words::BUILD_HAS_FASTER_SCROLLING);
        }
        ScrollDraw::Redraw
    }
}

/// The way one frame is drawn into the display's buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// Over a buffer taller than the screen, by moving the window shown.
    #[cfg(feature = "scroll-pan")]
    Pan,
    /// From the copy's ring in system memory, into a buffer the screen's
    /// size.
    #[cfg(feature = "scroll-pan")]
    Copy,
    /// Each changed cell again, at its place on the screen.
    Redraw,
}

impl Way {
    /// The way a frame asked to draw `scroll` is drawn into `token`'s
    /// buffer by `renderer`, turned to `orientation`, and whether the
    /// buffer is taller than the screen without fitting the renderer's
    /// ring. A display shows a window of a tall buffer only where the
    /// buffer holds the ring and one screen more and runs along the rows:
    /// the height on an upright display, the width on one turned on its
    /// side. The buffer may run on past them ([`tall_for`]).
    /// A display that holds screen-sized buffers, because the driver
    /// refused the tall buffer or the pan, copies under `auto` and `pan`.
    /// A tall buffer that does not fit, as for the moment between a new
    /// font and the buffers made for its ring, is drawn whole in its first
    /// screen, the `redraw` way, with the window at its start.
    #[cfg(feature = "scroll-pan")]
    pub(super) fn of<F: Face>(
        scroll: ScrollDraw,
        token: &Token,
        renderer: &Renderer<F>,
        orientation: Orientation,
    ) -> (Way, bool) {
        let tall = token.size() != token.screen();
        let turned = matches!(orientation, Orientation::Right | Orientation::Left);
        let ((width, height), (needs_w, needs_h)) = (token.size(), renderer.pan_buffer_size());
        let holds = match turned {
            true => height == needs_h && width >= needs_w,
            false => width == needs_w && height >= needs_h,
        };
        let fits = tall && holds && token.turned() == turned;
        match scroll {
            ScrollDraw::Auto | ScrollDraw::Pan if fits => (Way::Pan, false),
            ScrollDraw::Auto | ScrollDraw::Pan | ScrollDraw::Copy if !tall => (Way::Copy, false),
            ScrollDraw::Redraw if !tall => (Way::Redraw, false),
            _ => (Way::Redraw, true),
        }
    }

    /// A build without `scroll-pan` draws every frame the `redraw` way.
    #[cfg(not(feature = "scroll-pan"))]
    pub(super) fn of<F: Face>(
        _: ScrollDraw,
        _: &Token,
        _: &Renderer<F>,
        _: Orientation,
    ) -> (Way, bool) {
        (Way::Redraw, false)
    }
}

/// How much longer than the screen the ring that the pan's buffers hold
/// may be, in pixels along the rows. The ring is one row more than the
/// screen holds, and in a build with `smooth-scroll` also the overscan's
/// K rows more, so it is longer than the screen by at most one cell, or
/// by at most K + 1 cells. A buffer made for this margin holds the ring of
/// every cell up to 256 pixels long, taller than the cell of the largest
/// height a zoom in reaches (`ZOOM_IN_MAX`, 150 pixels), so a change of
/// the font's size asks the display for no new buffers, and drm2d sets no
/// mode for it. Only a taller cell asks for longer buffers.
///
/// References:
/// - ADR-1310 D6, "The ring inside the buffer": the margin, and the K slots the ring keeps for a slide.
#[cfg(feature = "scroll-pan")]
pub(super) const RING_MARGIN: u32 = 256 * (1 + SLIDE_ROWS);

/// The rows the ring keeps beyond the screen for a slide: the overscan's
/// K rows in a build with `smooth-scroll`, none without it.
#[cfg(all(feature = "scroll-pan", feature = "smooth-scroll"))]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the overscan's bound is a few rows, and a const takes no `try_from`"
)]
const SLIDE_ROWS: u32 = vtium_render::OVERSCAN_ROWS as u32;
#[cfg(all(feature = "scroll-pan", not(feature = "smooth-scroll")))]
const SLIDE_ROWS: u32 = 0;

/// The buffer `view` asks its display for: under `auto` and `pan` on the
/// CPU path, one longer than the screen by the ring that `renderer` draws
/// the pan over, along the rows, or by the screen and `margin`, which is
/// [`RING_MARGIN`], where that is longer; else one the screen's size.
///
/// References:
/// - ADR-1310 D6, "The ring inside the buffer": the ring and one screen
///   more lie in the buffer.
#[cfg(feature = "scroll-pan")]
pub(super) fn tall_for<F: Face>(
    scroll: ScrollDraw,
    renderer: &Renderer<F>,
    (screen, margin): ((u32, u32), u32),
    orientation: Orientation,
) -> Option<vtium_platform::display::Tall> {
    if !matches!(scroll, ScrollDraw::Auto | ScrollDraw::Pan) {
        return None;
    }
    let turned = matches!(orientation, Orientation::Right | Orientation::Left);
    let (width, height) = renderer.pan_buffer_size();
    let (ring, along) = match turned {
        true => (width.saturating_sub(screen.0), screen.0),
        false => (height.saturating_sub(screen.1), screen.1),
    };
    let ring = ring.max(along.saturating_add(margin));
    Some(vtium_platform::display::Tall { ring, turned })
}
