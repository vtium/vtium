//! What vtium draws of its own over a display's frame, outside the
//! terminal's cells: the box of the notices and the on-screen display's
//! line, the on-screen display's dot, and the colors of both.
//!
//! References:
//! - ADR-1401 D5, D7: the overlay, its colors, and the screen a notice alone lights.

use vtium_font::{Face, Font};
use vtium_platform::display::Rect as DisplayRect;
use vtium_render::{
    Canvas, Colors, Depth, Mark, Notice, Orientation, Rect as RenderRect, Renderer, Surface, Target,
};
use vtium_term::Rgb;

use crate::config::Config;
use crate::config::keys::{OVERLAY_COLORS, Scheme};

/// The colors of what vtium draws of its own (ADR-1401 D5): a notice's
/// box, and the on-screen display's line and dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayColors {
    pub notice: Colors,
    pub osd: Colors,
}

impl OverlayColors {
    /// The colors vtium.conf's six color keys set, each unset key at its
    /// default, which is the color vtium draws with none set.
    pub fn configured(config: &Config) -> OverlayColors {
        let [notice, osd] =
            OVERLAY_COLORS.map(|keys| colors(keys.map(|k| config.rgb(k).unwrap_or_default())));
        OverlayColors { notice, osd }
    }

    /// The colors of `scheme`, one of the example configuration's.
    pub fn scheme(scheme: &Scheme) -> OverlayColors {
        OverlayColors {
            notice: colors(scheme.notice),
            osd: colors(scheme.osd),
        }
    }
}

/// The colors of a text, a box and its edge, in that order.
fn colors([ink, paper, edge]: [[u8; 3]; 3]) -> Colors {
    let rgb = |[r, g, b]: [u8; 3]| Rgb::new(r, g, b);
    Colors {
        ink: rgb(ink),
        paper: rgb(paper),
        edge: rgb(edge),
    }
}

impl Default for OverlayColors {
    /// The colors with none of the keys set: the keys' defaults, as a head
    /// draws them.
    fn default() -> OverlayColors {
        OverlayColors::configured(&Config::default())
    }
}

/// What vtium draws of its own over a display's frame, outside the
/// terminal's cells (ADR-1401 D5, D7): a box across the top, of the
/// on-screen display's line and the notices, and the on-screen display's
/// dot over the top-right cell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overlay {
    pub notice: Option<Notice>,
    /// The box holds a notice of a problem, and is drawn in the notice's
    /// colors; else in the on-screen display's.
    pub problem: bool,
    pub mark: Option<Mark>,
    pub colors: OverlayColors,
}

impl Overlay {
    /// What a head draws of its own: one box holding the on-screen
    /// display's full line `status` and the `notices` beneath it, each
    /// starting a line, in the notices' colors while a notice is in it and
    /// else in the on-screen display's, and the on-screen display's dot
    /// `mark` in the on-screen display's colors, all from `colors`. Tier 2
    /// and the specimens build their pictures of the overlay with it too.
    pub fn new(
        status: Option<&str>,
        notices: &[&str],
        mark: Option<Mark>,
        colors: OverlayColors,
    ) -> Overlay {
        let lines: Vec<&str> = status.into_iter().chain(notices.iter().copied()).collect();
        Overlay {
            notice: (!lines.is_empty()).then(|| Notice::new(lines.join("\n"))),
            problem: !notices.is_empty(),
            mark,
            colors,
        }
    }

    /// What the screen the display guard lights for a notice alone draws
    /// (ADR-1401 D7, D9): `notice` alone, in the notice's colors from
    /// `colors`, the panic screen's report among them. Tier 2 builds its
    /// pictures of that screen with it too.
    pub fn alone(notice: Notice, colors: OverlayColors) -> Overlay {
        Overlay {
            notice: Some(notice),
            problem: true,
            mark: None,
            colors,
        }
    }

    /// Draws the overlay over the `grid` that `renderer` drew into
    /// `target`, turned as `orientation` says, and returns the areas it
    /// covers. Tier 2 draws its pictures of the overlay through it.
    pub fn draw<F: Face>(
        &self,
        renderer: &Renderer<F>,
        grid: (usize, usize),
        orientation: Orientation,
        target: &mut Canvas,
    ) -> Vec<DisplayRect> {
        let size = (target.width(), target.height());
        self.draw_into(renderer, grid, orientation, size, target)
    }

    /// Draws the overlay into `target`, a display buffer of `size` that is
    /// only written, as [`Overlay::draw`] does. Every character of a notice
    /// and the mark comes from vtium's built-in font in the renderer's cell
    /// ([`crate::font::own_face`]), whatever font the terminal draws in.
    /// The renderer's sprite policy holds for it. A character the built-in
    /// font lacks draws as a hollow box, and the mark as its square. An
    /// overlay with no notice and no mark draws nothing, so the frames
    /// that show neither build no face for it.
    ///
    /// References:
    /// - ADR-1204 D1: vtium's own messages always draw in the built-in
    ///   font.
    pub fn draw_into<F: Face>(
        &self,
        renderer: &Renderer<F>,
        grid: (usize, usize),
        orientation: Orientation,
        size: (u32, u32),
        target: &mut impl Target,
    ) -> Vec<DisplayRect> {
        if self.notice.is_none() && self.mark.is_none() {
            return Vec::new();
        }
        let cell = self.mark_cell(renderer, grid);
        self.draw_in(
            renderer.font(),
            renderer.depth(),
            cell,
            orientation,
            size,
            target,
        )
    }

    /// Draws the overlay into `target` as [`Overlay::draw_into`] does,
    /// through the renderer's color slot, so that a vtlook's color filters
    /// reach the notices and the mark as they reach the frame.
    ///
    /// References:
    /// - ADR-1304 D2: every pixel of the display passes through the color slot.
    #[cfg(feature = "filters")]
    pub fn draw_colored<F: Face>(
        &self,
        renderer: &mut Renderer<F>,
        grid: (usize, usize),
        orientation: Orientation,
        size: (u32, u32),
        target: &mut impl Target,
    ) -> Vec<DisplayRect> {
        if self.notice.is_none() && self.mark.is_none() {
            return Vec::new();
        }
        let cell = self.mark_cell(renderer, grid);
        let (font, depth, mut colored) = renderer.colored_with_font(target);
        self.draw_in(font, depth, cell, orientation, size, &mut colored)
    }

    /// The display rectangle the focus mark takes, when the overlay shows
    /// it: the top-right cell of the `grid` that `renderer` draws, where
    /// the renderer places and turns that cell.
    fn mark_cell<F: Face>(
        &self,
        renderer: &Renderer<F>,
        grid: (usize, usize),
    ) -> Option<RenderRect> {
        self.mark.and_then(|_| top_right(renderer, grid))
    }

    /// Draws the overlay into `target`, a display of `size`, as a frame of
    /// `renderer` draws it: through the renderer's color slot in a build
    /// with frame filters, as [`Overlay::draw_colored`] does, and else as
    /// [`Overlay::draw_into`] does.
    pub(super) fn draw_over<F: Face>(
        &self,
        renderer: &mut Renderer<F>,
        grid: (usize, usize),
        orientation: Orientation,
        size: (u32, u32),
        target: &mut impl Target,
    ) -> Vec<DisplayRect> {
        #[cfg(feature = "filters")]
        return self.draw_colored(renderer, grid, orientation, size, target);
        #[cfg(not(feature = "filters"))]
        self.draw_into(renderer, grid, orientation, size, target)
    }

    /// The overlay as [`Overlay::draw_over`] draws it over a display of
    /// `size`, each part upright at its place in the text's view of the
    /// display, in the order drawn: for the GPU path, which composes it
    /// into the upright frame and turns it with the frame, so that a
    /// vtlook's color filters reach it as they reach the frame. An overlay
    /// with no notice and no mark gives nothing.
    ///
    /// References:
    /// - ADR-1303 D3: the composition puts the notices and the focus mark where the CPU path puts them, mapped back into upright coordinates.
    /// - ADR-1204 D1: vtium's own messages always draw in the built-in font.
    #[cfg(feature = "gpu")]
    pub(super) fn upright<F: Face>(
        &self,
        renderer: &Renderer<F>,
        grid: (usize, usize),
        orientation: Orientation,
        (width, height): (u32, u32),
    ) -> Vec<vtium_render::Placed> {
        if self.notice.is_none() && self.mark.is_none() {
            return Vec::new();
        }
        let cell = self.mark_cell(renderer, grid);
        let surface = Surface {
            width,
            height,
            orientation,
            depth: renderer.depth(),
        };
        let own = renderer.font();
        match crate::font::own_face(own.face().cell()) {
            Some(face) => {
                let font = Font::new(face).with_policy(own.policy());
                self.upright_with(&font, surface, cell)
            }
            None => self.upright_with(own, surface, cell),
        }
    }

    /// The overlay's parts upright, as [`Overlay::upright`] gives them,
    /// drawn with `font`, the focus mark in the display rectangle `cell`.
    #[cfg(feature = "gpu")]
    fn upright_with<F: Face>(
        &self,
        font: &Font<F>,
        surface: Surface,
        cell: Option<RenderRect>,
    ) -> Vec<vtium_render::Placed> {
        let OverlayColors {
            notice: problem,
            osd,
        } = self.colors;
        let boxed = if self.problem { problem } else { osd };
        let notice = self
            .notice
            .as_ref()
            .and_then(|n| n.upright(font, surface, boxed, cell));
        let mark = self
            .mark
            .zip(cell)
            .and_then(|(m, c)| m.upright(font, surface, c, osd));
        [notice, mark].into_iter().flatten().collect()
    }

    /// Draws the overlay into `target` with vtium's built-in font in the
    /// cell of `own`, the renderer's font, under `own`'s sprite policy, the
    /// focus mark in the display rectangle `cell`.
    fn draw_in<F: Face>(
        &self,
        own: &Font<F>,
        depth: Depth,
        cell: Option<RenderRect>,
        orientation: Orientation,
        size: (u32, u32),
        target: &mut impl Target,
    ) -> Vec<DisplayRect> {
        match crate::font::own_face(own.face().cell()) {
            Some(face) => {
                let font = Font::new(face).with_policy(own.policy());
                self.draw_with(&font, depth, cell, orientation, size, target)
            }
            None => self.draw_with(own, depth, cell, orientation, size, target),
        }
    }

    /// Draws the overlay into `target` with `font`, as
    /// [`Overlay::draw_into`] does.
    fn draw_with<F: Face>(
        &self,
        font: &Font<F>,
        depth: Depth,
        cell: Option<RenderRect>,
        orientation: Orientation,
        (width, height): (u32, u32),
        target: &mut impl Target,
    ) -> Vec<DisplayRect> {
        let surface = Surface {
            width,
            height,
            orientation,
            depth,
        };
        let OverlayColors {
            notice: problem,
            osd,
        } = self.colors;
        let boxed = if self.problem { problem } else { osd };
        let notice = self
            .notice
            .as_ref()
            .and_then(|n| n.draw(font, surface, boxed, cell, target));
        let mark = self
            .mark
            .zip(cell)
            .and_then(|(m, c)| m.draw(font, surface, c, osd, target));
        [notice, mark]
            .into_iter()
            .flatten()
            .map(|r| DisplayRect {
                x: r.x,
                y: r.y,
                width: r.width,
                height: r.height,
            })
            .collect()
    }
}

/// The lines a display's box starts with, one under another, or `None`
/// for none: the display's label while `identify` shows it, the on-screen
/// display's line `status`, and the display's render timer line `timer`.
/// A head puts its notices beneath them, and tier 2 builds its picture of
/// the label with it.
///
/// References:
/// - ADR-1401 D12, "Where the label sits and what it says": the label first, above the on-screen display's line and the render timer's line.
pub fn box_lines(label: Option<&str>, status: Option<&str>, timer: Option<&str>) -> Option<String> {
    let lines: Vec<&str> = label.into_iter().chain(status).chain(timer).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// The display rectangle of the top-right cell of a `grid` of columns and
/// rows, as `renderer` places and turns that cell, or `None` for an empty
/// grid.
pub(super) fn top_right<F: Face>(
    renderer: &Renderer<F>,
    grid: (usize, usize),
) -> Option<RenderRect> {
    renderer.cell_rect(grid, grid.0.checked_sub(1)?, 0)
}
