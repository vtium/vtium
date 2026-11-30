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
            log::warn!(
                "This build of vtium has no faster scrolling, so it ignores scroll-draw and redraws every line a scroll moves."
            );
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
    /// buffer is the size the ring needs and runs along the rows: the
    /// height on an upright display, the width on one turned on its side.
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
        let fits = tall && token.size() == renderer.pan_buffer_size() && token.turned() == turned;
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

/// The buffer `view` asks its display for: under `auto` and `pan` on the
/// CPU path, one longer than the screen by the ring that `renderer` draws
/// the pan over, along the rows; else one the screen's size.
///
/// References:
/// - ADR-1310 D6, "The ring inside the buffer": the buffer is the ring and
///   one screen more.
#[cfg(feature = "scroll-pan")]
pub(super) fn tall_for<F: Face>(
    scroll: ScrollDraw,
    renderer: &Renderer<F>,
    screen: (u32, u32),
    orientation: Orientation,
) -> Option<vtium_platform::display::Tall> {
    if !matches!(scroll, ScrollDraw::Auto | ScrollDraw::Pan) {
        return None;
    }
    let turned = matches!(orientation, Orientation::Right | Orientation::Left);
    let (width, height) = renderer.pan_buffer_size();
    let ring = match turned {
        true => width.saturating_sub(screen.0),
        false => height.saturating_sub(screen.1),
    };
    Some(vtium_platform::display::Tall { ring, turned })
}
