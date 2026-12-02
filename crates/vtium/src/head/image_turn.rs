//! What a head gives its consoles for pictures at each turn: the budget
//! and the switches its displays allow, the cell size, and the login
//! picture fitted to its first display.

use std::time::Instant;

use vtium_platform::calloop::LoopHandle;

use super::images::{Given, Helpers, Make, console_host, iterm2, log_notes, login_host, offer};
use crate::app::App;

impl crate::head::Head {
    /// The image turn at `now`: each console gets the budget, the
    /// switches and the cell size the head's state gives, and whether
    /// its own host, which `helpers` makes at its first turn, can start
    /// a helper; the request each one made goes to its host, or its
    /// reply comes back, the host's socket watched in the loop behind
    /// `handle` meanwhile. A reply the shown console takes draws the
    /// head at the turn's end, as the picture it placed or the answer
    /// it wrote changed the screen.
    pub(crate) fn image_turn(
        &mut self,
        now: Instant,
        helpers: Option<&Helpers>,
        handle: &LoopHandle<'static, App>,
    ) {
        let draw = self.views.values().all(super::view::View::draws_placements);
        let sizes = self.views.values().map(|v| v.size);
        let (limit, switches) = offer(&self.image_settings, sizes, draw);
        let name = self.name.as_str();
        let shown = &mut self.console;
        let make = console_host(helpers, name, shown.id);
        let (term, pty) = shown.session.parts_mut();
        if shown.pictures.turn(
            term,
            pty,
            (limit, switches, self.cell),
            now,
            make.as_ref().map(|make| make as Make<'_>),
            handle,
        ) {
            self.draw_now = true;
        }
        for console in &mut self.hidden {
            let make = console_host(helpers, name, console.id);
            let (term, pty) = console.session.parts_mut();
            console.pictures.turn(
                term,
                pty,
                (limit, switches, console.fit.cell),
                now,
                make.as_ref().map(|make| make as Make<'_>),
                handle,
            );
        }
        // after every turn, so a note a reply made reaches the log
        // this turn, and one loop reads every console, shown or hidden
        for console in std::iter::once(&mut self.console).chain(&mut self.hidden) {
            log_notes(&self.name, console.id, console.session.term_mut());
        }
        let geometry = self.login_geometry();
        // The login picture has a host of its own, since the picture is
        // decoded before any of the head's sessions opens.
        let make = login_host(helpers, &self.name);
        self.login_image.turn(
            geometry,
            now,
            make.as_ref().map(|make| make as Make<'_>),
            handle,
        );
    }

    /// When each request out of the head's consoles fails unanswered,
    /// and the login picture's request.
    pub(crate) fn image_due(&self) -> impl Iterator<Item = Instant> + '_ {
        self.consoles()
            .filter_map(|c| c.pictures.due())
            .chain(self.login_image.due())
    }

    /// The screen the login picture is made for: the head's first
    /// display, as text reads on it, the head's cell and its grid.
    /// `None` while the head has no display.
    fn login_geometry(&self) -> Option<vtium_image::login::Geometry> {
        let view = self.views.values().next()?;
        login_geometry(
            view.size,
            view.orientation,
            self.placement,
            self.cell,
            self.grid,
        )
    }

    /// Whether the head's first login prompt waits for its login
    /// picture, which the head asks for at its first display.
    pub(crate) fn login_image_waits(&self) -> bool {
        self.login_image.waits()
    }

    /// Places the login picture in console `id`, whose session's
    /// program is about to start, once the head's state has given the
    /// console its budget and cell. Only a console that stores new
    /// pictures, on displays that all draw them, takes it.
    pub(crate) fn place_login_image(&mut self, id: u64) {
        let draw = self.views.values().all(super::view::View::draws_placements);
        let sizes = self.views.values().map(|v| v.size);
        let (limit, switches) = offer(&self.image_settings, sizes, draw);
        let (console, cell) = if self.console.id == id {
            (&mut self.console, self.cell)
        } else {
            let Some(console) = self.hidden.iter_mut().find(|c| c.id == id) else {
                return;
            };
            let cell = console.fit.cell;
            (console, cell)
        };
        let helper = console.pictures.helper();
        console.pictures.give(
            console.session.term_mut(),
            Given {
                limit,
                switches: iterm2(switches, limit, helper),
                cell,
                helper,
            },
        );
        self.login_image
            .place(console.session.term_mut(), draw && limit > 0);
    }
}

/// The screen the login picture is made for on a display `size` pixels
/// in its own pixels, turned by `orientation`, which draws a grid of
/// `grid` columns and rows of `cell` pixels where `placement` puts it:
/// the display and the grid as the text reads, and the grid's origin
/// from the renderer's own rule, so the picture lines up with the grid
/// the renderer draws. `None` for a grid too large to count.
///
/// References:
/// - ADR-1310 D10 and D12: where the grid sits with smooth scrolling on
///   and off.
/// - ADR-1100 D17: the login picture fitted to the grid on the display.
fn login_geometry(
    size: (u32, u32),
    orientation: vtium_render::Orientation,
    placement: vtium_render::Placement,
    cell: (u32, u32),
    (cols, rows): (usize, usize),
) -> Option<vtium_image::login::Geometry> {
    use vtium_render::Orientation;
    let (w, h) = size;
    let display = match orientation {
        Orientation::Right | Orientation::Left => (h, w),
        Orientation::Normal | Orientation::UpsideDown => (w, h),
    };
    let grid = (u32::try_from(cols).ok()?, u32::try_from(rows).ok()?);
    let pixels = (grid.0.checked_mul(cell.0)?, grid.1.checked_mul(cell.1)?);
    Some(vtium_image::login::Geometry {
        display,
        cell,
        grid,
        origin: vtium_render::grid_origin(placement, orientation, size, pixels),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // The login picture's screen names where the renderer draws the
    // grid. A display 35x53 in its own pixels, turned left, holds a grid
    // of 6x2 cells of 8x16 with 3 spare columns and 5 spare lines.
    // Centred, the odd line goes to the display's bottom, the text's
    // left, so the grid starts at 3,1 as the text reads. With smooth
    // scrolling on, all 3 spare columns of the display lie above the
    // text, so the grid starts at 3,3.
    //
    // References:
    // - ADR-1310 D10 and D12: where the grid sits with smooth scrolling
    //   on and off.
    #[test]
    fn the_login_picture_s_screen_starts_where_the_renderer_draws_the_grid() {
        use vtium_render::{Orientation, PartialRow, Placement};
        let screen = |placement| {
            login_geometry((35, 53), Orientation::Left, placement, (8, 16), (6, 2))
                .map(|g| (g.display, g.grid, g.origin))
        };
        assert_eq!(screen(Placement::Centred), Some(((53, 35), (6, 2), (3, 1))));
        assert_eq!(
            screen(Placement::Bottom(PartialRow::History)),
            Some(((53, 35), (6, 2), (3, 3)))
        );
    }
}
