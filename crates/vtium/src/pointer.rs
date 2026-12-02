//! The mouse pointer's picture on a display: the shape a program names,
//! the pictures of the pointer file, and `soft-cursor`, which no longer
//! chooses anything.
//!
//! The pointer is the renderer's arrow, or the glyph `pointer-char` names
//! ([`Renderer::arrow`]), sized to the display's cells and turned with it.
//! The renderer draws it into the frame on every display, with any vtlook
//! or none, before the look's filters run, so that the look's colors and
//! effects reach the arrow as they reach the cells. vtium sets up no
//! display's cursor plane. A filter that moves pixels, as curvature does,
//! then moves the arrow with the cell under its tip, so the cell the
//! person sees under the arrow is the cell the pointer acts on, and the
//! hit test, which reads the pointer's place in the grid, needs no map of
//! the warp. A move of the pointer redraws the arrow's old and new places.
//!
//! A program can ask for another shape with OSC 22, such as a hand over a
//! link or an I-beam over text. Before each draw, [`follow`] hands the
//! shape the terminal names to the display's renderer, which draws the new
//! shape's picture from that draw on.
//!
//! References:
//! - ADR-1304 D7: the arrow is in the frame on every display, before every filter, and no display's cursor plane is set up.
//! - ADR-1303 D5: a step that bends the picture bends the pointer with the cell it selects.

use vtium_font::Face;
use vtium_render::Renderer;
use vtium_term::PointerShape;

use crate::config::{Config, keys};

/// Before a draw: shows `shape`, the shape the terminal on the display
/// names, with `renderer`.
///
/// It also hands the renderer the pointer file's pictures in `file`, the
/// console's store, when they changed since, so that a picture the font
/// helper drew replaces vtium's own from this draw on. And it asks
/// through `file` for an SVG pointer file to be drawn at the renderer's
/// cell height.
pub fn follow<F: Face>(
    renderer: &mut Renderer<F>,
    shape: PointerShape,
    file: &crate::pointer_file::Store,
) {
    file.want(renderer.pointer_cell_height());
    let pictures = file.current();
    let same = match (renderer.pointer_pictures(), &pictures) {
        (None, None) => true,
        (Some(held), Some(new)) => std::sync::Arc::ptr_eq(held, new),
        _ => false,
    };
    if renderer.pointer_shape() == shape && same {
        return;
    }
    if !same {
        renderer.set_pointer_pictures(pictures);
    }
    renderer.set_pointer_shape(shape);
}

/// Logs, once for each run of vtium, that `soft-cursor` has no effect,
/// when `config` sets it and `told` says that the line was not logged yet.
/// Gives back whether the line has been logged. vtium still accepts the
/// key, so a vtium.conf that sets it passes `vtium check-config`.
///
/// References:
/// - ADR-1304 D7, the amendment of 2026-12-02: the arrow is always in the frame, and `soft-cursor` chooses nothing.
pub(crate) fn tell_soft_cursor(config: &Config, told: bool) -> bool {
    if told || !config.switch(&keys::SOFT_CURSOR) {
        return told;
    }
    say(
        log::Level::Info,
        format_args!(
            "soft-cursor has no effect: vtium always draws the mouse pointer into the picture"
        ),
    );
    true
}

/// Writes a line of the pointer's log at `level`. Under test it also
/// keeps the line, for the tests to read back.
fn say(level: log::Level, line: std::fmt::Arguments<'_>) {
    log::log!(target: "pointer", level, "{line}");
    #[cfg(test)]
    SAID.with(|s| s.borrow_mut().push((level, line.to_string())));
}

#[cfg(test)]
thread_local! {
    /// The lines the pointer logged on this thread, with their level.
    static SAID: std::cell::RefCell<Vec<(log::Level, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The lines the pointer logged on this thread since the last call, with
/// their level, for the tests to read.
#[cfg(test)]
pub(crate) fn said() -> Vec<(log::Level, String)> {
    SAID.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pointer_file::Store;
    use vtium_font::{Font, Unifont};
    use vtium_render::{Arrow, Config as RenderConfig, Orientation};

    /// A renderer of 8 by 16 cells on a display 4 cells by 2, turned as
    /// `o` says.
    fn renderer(o: Orientation) -> Renderer<Unifont> {
        let config = RenderConfig {
            orientation: o,
            ..RenderConfig::default()
        };
        Renderer::new(Font::new(Unifont::new(16)), 32, 32, config)
    }

    // A program's OSC 22 shape: the renderer draws the shape's picture,
    // and the same shape again changes nothing.
    // covers: window.pointer-shape
    #[test]
    fn a_new_shape_goes_to_the_renderer() {
        let mut r = renderer(Orientation::Normal);
        follow(&mut r, PointerShape::Pointer, &Store::default());
        let hand = Arrow::shape(PointerShape::Pointer, 16, Orientation::Normal);
        assert_eq!(
            (r.pointer_shape(), r.arrow()),
            (PointerShape::Pointer, &hand)
        );
        follow(&mut r, PointerShape::Pointer, &Store::default());
        assert_eq!(r.arrow(), &hand);
        // back to the default shape, the arrow
        follow(&mut r, PointerShape::Default, &Store::default());
        assert_eq!(r.arrow(), &Arrow::new(16, Orientation::Normal));
    }

    // The renderer turned with the display draws the shape turned too.
    // covers: window.pointer-shape
    #[test]
    fn a_new_shape_on_a_turned_display_is_turned() {
        let mut r = renderer(Orientation::Right);
        follow(&mut r, PointerShape::Text, &Store::default());
        assert_eq!(
            r.arrow(),
            &Arrow::shape(PointerShape::Text, 16, Orientation::Right)
        );
    }
}
