//! The drawer of one face's glyphs: outlines read by skrifa, hinted as
//! the request says and filled by zeno, COLR glyphs laid over each other
//! layer by layer, the glyphs of color bitmap strikes, and the 1-bit
//! coverage of a source drawn as a bitmap font is drawn.
//!
//! References:
//! - ADR-1200 D1: the hinting a frit asks for, and the `render=` row's
//!   1-bit coverage.

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{
    DrawSettings, Engine, GlyphStyles, HintingInstance, HintingOptions, OutlineGlyphCollection,
    OutlineGlyphFormat, OutlinePen, SmoothMode,
};
use skrifa::{GlyphId, MetadataProvider};
use swash::scale::image::{Content, Image};
use swash::scale::{ScaleContext, Source, StrikeWith};
use swash::zeno::{Bounds, Command, Fill, Mask, Origin, Placement, Point, Transform};
use swash::{FontRef, StringId};

use crate::resample::{self, METHOD};
use crate::words;

#[cfg(doc)]
use super::OutlineRequest;
#[cfg(doc)]
use super::place::place_block;
use super::synth::{synthesise, widen};
use super::{FOREGROUND, Hinting, Style, div255, drew_color, fits, glyph_box, nothing};

/// Draws one face's glyphs: color glyphs unhinted, as COLR layers or
/// bitmaps, and outlines hinted as [`Hinting`] says.
pub(crate) struct Drawer<'a> {
    pub(crate) font: FontRef<'a>,
    pub(super) context: ScaleContext,
    /// The face's outlines as skrifa reads them, which swash's own
    /// scaler hints in one fixed mode only.
    outlines: Option<OutlineGlyphCollection<'a>>,
    hinting: Hinting,
    /// The hinter for the last size an outline was drawn at.
    hinter: Option<(f32, HintingInstance)>,
    /// The automatic hinter's classes of the face's glyphs, found once.
    styles: Option<GlyphStyles>,
    /// The face's color bitmap strikes, which vtium-config reads itself.
    strikes: super::strike::Strikes<'a>,
    /// The style drawn over each outline ([`OutlineRequest::synth`]).
    synth: Style,
    /// How many times wider than the font draws it each outline is
    /// drawn: 1, or 2 on a line of double width
    /// ([`OutlineRequest::double_width`]).
    pub(super) widen: f32,
}

/// An outline as skrifa draws it, as the path zeno fills: its points
/// moved by the transform when there is one, and each contour closed,
/// as swash's own scaler writes them.
struct Pen {
    path: Vec<Command>,
    transform: Option<Transform>,
}

impl Pen {
    fn point(&self, x: f32, y: f32) -> Point {
        let p = Point::new(x, y);
        self.transform.map_or(p, |t| t.transform_point(p))
    }

    fn end_contour(&mut self) {
        if !matches!(self.path.last(), None | Some(Command::Close)) {
            self.path.push(Command::Close);
        }
    }
}

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.end_contour();
        let p = self.point(x, y);
        self.path.push(Command::MoveTo(p));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.point(x, y);
        self.path.push(Command::LineTo(p));
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let (c, p) = (self.point(cx0, cy0), self.point(x, y));
        self.path.push(Command::QuadTo(c, p));
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (c0, c1, p) = (self.point(cx0, cy0), self.point(cx1, cy1), self.point(x, y));
        self.path.push(Command::CurveTo(c0, c1, p));
    }

    fn close(&mut self) {
        self.path.push(Command::Close);
    }
}

impl<'a> Drawer<'a> {
    /// A drawer of the glyphs of `font`, face `index` of its file,
    /// hinting its outlines as `hinting` says.
    pub(crate) fn new(font: FontRef<'a>, index: u32, hinting: Hinting) -> Self {
        let raw = skrifa::FontRef::from_index(font.data, index).ok();
        // swash's test for Apple Color Emoji, on the family name
        let apple = || {
            font.localized_strings()
                .find_by_id(StringId::Family, None)
                .is_some_and(|name| name.chars().eq(words::APPLE_COLOR_EMOJI.chars()))
        };
        Self {
            font,
            context: ScaleContext::new(),
            outlines: raw.as_ref().map(|f| f.outline_glyphs()),
            hinting,
            hinter: None,
            styles: None,
            strikes: raw.map_or(super::strike::Strikes::None, |f| {
                super::strike::Strikes::new(&f, apple)
            }),
            synth: Style::default(),
            widen: 1.0,
        }
    }

    /// This drawer, stretching each outline sideways by `by` about the
    /// pen once it is hinted and styled, as a line of double width
    /// draws it with `by` at 2 ([`OutlineRequest::double_width`]). A
    /// transform the caller gives moves the outline before the stretch,
    /// so a squeeze keeps its ratio and a move is made in the
    /// stretched glyph's pixels. Color glyphs are drawn as they are.
    pub(crate) fn widening(mut self, by: f32) -> Self {
        self.widen = by;
        self
    }

    /// This drawer, drawing `synth` over each outline: bold emboldened
    /// and italic slanted (ADR-1302 D4). Color glyphs are drawn as they
    /// are.
    pub(crate) fn synthesising(mut self, synth: Style) -> Self {
        self.synth = synth;
        self
    }

    /// Glyph `g` at `ppem`: its color form if it has one, else its
    /// outline as coverage. A color bitmap is scaled from its largest
    /// strike to `ppem`, and further to fit `fit`, by this build's
    /// [`METHOD`].
    pub(crate) fn draw(&mut self, g: u16, ppem: f32, fit: (u32, u32)) -> Option<Image> {
        self.draw_stretched(g, ppem, fit, 1.0)
    }

    /// [`Drawer::draw`], an outline scaled sideways by `sx` about its
    /// origin before it is rasterised (ADR-1302 D2's joining stretch);
    /// a color glyph is drawn as it is.
    pub(crate) fn draw_stretched(
        &mut self,
        g: u16,
        ppem: f32,
        fit: (u32, u32),
        sx: f32,
    ) -> Option<Image> {
        let stretch = (sx != 1.0).then(|| Transform::scale(sx, 1.0));
        self.draw_transformed(g, ppem, fit, stretch)
    }

    /// Whether [`Drawer::draw_transformed`] draws glyph `g` at `ppem` in
    /// color: from layers of color, or from a color bitmap strike that
    /// holds it. It reads the font's tables and draws nothing.
    pub(crate) fn is_color(&mut self, g: u16, ppem: f32) -> bool {
        let mut scaler = self.context.builder(self.font).size(ppem).build();
        (scaler.has_color_outlines() && scaler.scale_color_outline(g).is_some())
            || self.strikes.holds(g)
    }

    /// Glyph `g` drawn as [`Drawer::draw`] draws it, its outline moved
    /// through `transform` before it is rasterised; a color glyph is
    /// drawn as it stands.
    pub(crate) fn draw_transformed(
        &mut self,
        g: u16,
        ppem: f32,
        fit: (u32, u32),
        transform: Option<Transform>,
    ) -> Option<Image> {
        let mut scaler = self.context.builder(self.font).size(ppem).build();
        if scaler.has_color_outlines()
            && let Some(layers) = scaler.scale_color_outline(g)
        {
            drew_color();
            return Some(self.compose(&layers));
        }
        if let Some(image) = self.bitmap(g, ppem, fit) {
            drew_color();
            return Some(image);
        }
        self.outline(g, ppem, transform)
    }

    /// Glyph `g` drawn at `ppem` and moved `dx` pixels right of its pen,
    /// a fraction of a pixel included, as a right-to-left joining letter
    /// is moved so its advance ends at its cell's right edge (ADR-1302
    /// D2). A color glyph is drawn where it stands.
    pub(crate) fn draw_moved(
        &mut self,
        g: u16,
        ppem: f32,
        fit: (u32, u32),
        dx: f32,
    ) -> Option<Image> {
        // the move is made before the widening, which stretches it too
        let dx = dx / self.widen;
        let moved = (dx != 0.0).then(|| Transform::translation(dx, 0.0));
        self.draw_transformed(g, ppem, fit, moved)
    }

    /// How the hinter is set for this face (ADR-1200 D1), as FreeType
    /// sets it for a light load. Light hinting gives a TrueType face to
    /// the automatic hinter, which moves rows only, since FreeType's
    /// TrueType driver does not hint lightly itself and FreeType sends a
    /// light load to the automatic hinter; a CFF face keeps its own
    /// hints, which move rows only. Full hinting runs a TrueType face's
    /// own instructions, or the automatic hinter at full strength for a
    /// face that has none, and a CFF face's hints.
    fn options(&mut self, outlines: &OutlineGlyphCollection<'_>) -> HintingOptions {
        match self.hinting {
            Hinting::Light if outlines.format() == Some(OutlineGlyphFormat::Glyf) => {
                let styles = self
                    .styles
                    .get_or_insert_with(|| GlyphStyles::new(outlines))
                    .clone();
                HintingOptions {
                    engine: Engine::Auto(Some(styles)),
                    target: SmoothMode::Light.into(),
                }
            }
            Hinting::Light => HintingOptions {
                engine: Engine::Interpreter,
                target: SmoothMode::Light.into(),
            },
            Hinting::Full | Hinting::Bitmap => HintingOptions {
                engine: Engine::AutoFallback,
                target: SmoothMode::Normal.into(),
            },
        }
    }

    /// Glyph `g`'s outline at `ppem`, hinted, its points moved by
    /// `transform`, then emboldened and after that slanted as the
    /// drawer's synthesis asks, the widening first (ADR-1302 D4), as
    /// coverage with its top-left corner above the baseline and right
    /// of the pen, as swash places one. A face whose hinter cannot be
    /// set up for the size, or a glyph whose hinting fails, is drawn
    /// unhinted rather than not at all.
    fn outline(&mut self, g: u16, ppem: f32, transform: Option<Transform>) -> Option<Image> {
        let path = self.path(g, ppem, transform)?;
        Some(self.coverage(path, self.synth, ppem))
    }

    /// Glyph `g` of a box line or block element at `ppem`, its outline
    /// moved through `transform` and hinted when `hinted`, as
    /// [`place_block`] maps it onto its cells. Synthetic bold grows its
    /// strokes as it grows text at `text` pixels to the em, the text's
    /// size, rather than at `ppem`, the size the box is drawn at.
    /// Synthetic italic leaves it upright, as vtium's own sprites stay
    /// upright, so that a slant does not pull its edges off the cell
    /// and its lines still meet the lines in the cells around it. The
    /// caller turns color glyphs away first.
    pub(crate) fn draw_block(
        &mut self,
        g: u16,
        ppem: f32,
        transform: Transform,
        text: f32,
        hinted: bool,
    ) -> Option<Image> {
        let path = if hinted {
            self.path(g, ppem, Some(transform))?
        } else {
            self.unhinted_path(g, ppem, Some(transform))?
        };
        let upright = Style {
            italic: false,
            ..self.synth
        };
        Some(self.coverage(path, upright, text))
    }

    /// Glyph `g`'s outline at `ppem`, hinted and moved through
    /// `transform`, as `place_stretched` maps a part of a picture
    /// split across cells onto its cells. Synthetic bold grows its
    /// strokes as it grows any glyph's at `ppem`. Synthetic italic
    /// leaves it upright, as vtium's own sprites and a bitmap font's
    /// parts stay upright, so that a slant does not pull its edges off
    /// the cell and the parts still meet at the cells' edges. The caller
    /// turns color glyphs away first.
    pub(crate) fn draw_upright(
        &mut self,
        g: u16,
        ppem: f32,
        transform: Transform,
    ) -> Option<Image> {
        let path = self.path(g, ppem, Some(transform))?;
        let upright = Style {
            italic: false,
            ..self.synth
        };
        Some(self.coverage(path, upright, ppem))
    }

    /// `path`, an outline at `ppem` pixels to the em, with `synth`
    /// drawn over it at `ppem` and widened as the drawer widens, as
    /// coverage with its top-left corner above the baseline and right
    /// of the pen, as swash places one.
    fn coverage(&self, mut path: Vec<Command>, synth: Style, ppem: f32) -> Image {
        synthesise(&mut path, synth, ppem);
        if self.widen != 1.0 {
            widen(&mut path, self.widen);
        }
        if !fits(&path[..]) {
            return nothing(Source::Outline, Content::Mask);
        }
        let mut mask = Mask::new(&path[..]);
        // the placement's top is right only once the mask knows its size
        mask.origin(Origin::BottomLeft).inspect(|_, _, _| {});
        let (mut data, placement) = mask.render();
        if self.hinting == Hinting::Bitmap {
            one_bit(&mut data);
        }
        Image {
            source: Source::Outline,
            content: Content::Mask,
            placement,
            data,
        }
    }

    /// How far glyph `g`'s outline reaches across at `ppem`, in pixels
    /// from the pen: its leftmost and its rightmost point, before any
    /// style or widening. When `hinted`, the outline is hinted as
    /// [`Drawer::draw`] hints it, which can move an edge by part of a
    /// pixel; otherwise it is the font's own outline, scaled. `None`
    /// when the face has no outline for `g`, or the outline has no
    /// width.
    pub(super) fn across(&mut self, g: u16, ppem: f32, hinted: bool) -> Option<(f32, f32)> {
        let b = self.extent(g, ppem, hinted)?;
        (b.min.x.is_finite() && b.max.x.is_finite() && b.min.x < b.max.x)
            .then_some((b.min.x, b.max.x))
    }

    /// The box glyph `g`'s outline fills at `ppem`, in pixels from the
    /// pen and the baseline with y up, before any style or widening,
    /// hinted when `hinted` as [`Drawer::across`] says. `None` when the
    /// face has no outline for `g`.
    pub(super) fn extent(&mut self, g: u16, ppem: f32, hinted: bool) -> Option<Bounds> {
        let path = if hinted {
            self.path(g, ppem, None)?
        } else {
            self.unhinted_path(g, ppem, None)?
        };
        Some(swash::zeno::bounds(&path[..], Fill::NonZero, None))
    }

    /// Glyph `g`'s outline at `ppem` as the font designs it, unhinted,
    /// its points moved by `transform`, each contour closed.
    fn unhinted_path(
        &mut self,
        g: u16,
        ppem: f32,
        transform: Option<Transform>,
    ) -> Option<Vec<Command>> {
        let outlines = self.outlines.clone()?;
        let glyph = outlines.get(GlyphId::new(u32::from(g)))?;
        let mut pen = Pen {
            path: Vec::new(),
            transform,
        };
        let unhinted = DrawSettings::unhinted(Size::new(ppem), LocationRef::default());
        glyph.draw(unhinted, &mut pen).ok()?;
        pen.end_contour();
        Some(pen.path)
    }

    /// Glyph `g`'s outline at `ppem`, hinted, its points moved by
    /// `transform`, each contour closed. A face whose hinter cannot be
    /// set up for the size, or a glyph whose hinting fails, gives the
    /// unhinted outline rather than none.
    fn path(&mut self, g: u16, ppem: f32, transform: Option<Transform>) -> Option<Vec<Command>> {
        let outlines = self.outlines.clone()?;
        let glyph = outlines.get(GlyphId::new(u32::from(g)))?;
        if self.hinter.as_ref().is_none_or(|&(at, _)| at != ppem) {
            let options = self.options(&outlines);
            let size = Size::new(ppem);
            let built = match self.hinter.take() {
                Some((_, mut h)) => h
                    .reconfigure(&outlines, size, LocationRef::default(), options)
                    .ok()
                    .map(|()| h),
                None => HintingInstance::new(&outlines, size, LocationRef::default(), options).ok(),
            };
            self.hinter = built.map(|h| (ppem, h));
        }
        let unhinted = DrawSettings::unhinted(Size::new(ppem), LocationRef::default());
        let mut pen = Pen {
            path: Vec::new(),
            transform,
        };
        let hinted = self
            .hinter
            .as_ref()
            .is_some_and(|(_, h)| glyph.draw(DrawSettings::hinted(h, false), &mut pen).is_ok());
        if !hinted {
            pen.path.clear();
            glyph.draw(unhinted, &mut pen).ok()?;
        }
        pen.end_contour();
        Some(pen.path)
    }

    /// A color bitmap from the font's largest strike holding `g`, its
    /// colors premultiplied, scaled to `ppem` or as far under as fits
    /// `fit`, by [`METHOD`]. vtium-config reads the strike itself
    /// (`strike.rs`), which refuses an image larger than the glyph
    /// bound before decoding it.
    ///
    /// References:
    /// - ADR-1200 D13 and the operator's choice on vtium/vtium#23: the
    ///   resampling method.
    fn bitmap(&mut self, g: u16, ppem: f32, fit: (u32, u32)) -> Option<Image> {
        let image = self.strikes.bitmap(g)?;
        let (strike, w, h) = (image.ppem, image.width, image.height);
        let premultiplied = image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, a]| {
                let m = |c: u8| ((u32::from(c) * u32::from(a) + 127) / 255) as u8;
                [m(r), m(g), m(b), a]
            })
            .collect();
        let src = resample::Image {
            width: w,
            height: h,
            pixels: premultiplied,
        };
        let s = (f64::from(ppem) / f64::from(strike))
            .min(f64::from(fit.0) / f64::from(w))
            .min(f64::from(fit.1) / f64::from(h));
        // `fit` is unbounded where the baseline and the W rule measure
        // a glyph, so only the glyph bound keeps the scaled bitmap small
        let scaled = Point::new((f64::from(w) * s) as f32, (f64::from(h) * s) as f32);
        if glyph_box(Bounds::new(Point::ZERO, scaled)).is_none() {
            let source = Source::ColorBitmap(StrikeWith::LargestSize);
            return Some(nothing(source, Content::Color));
        }
        let size = |n: u32| ((f64::from(n) * s).round() as u32).max(1);
        let out = resample::resize(&src, size(w), size(h), METHOD);
        Some(Image {
            source: Source::ColorBitmap(StrikeWith::LargestSize),
            content: Content::Color,
            placement: Placement {
                left: (f64::from(image.left) * s).round() as i32,
                top: (f64::from(image.top) * s).round() as i32,
                width: out.width,
                height: out.height,
            },
            data: out.pixels,
        })
    }

    /// A COLR glyph's layers, each filled in its palette color and
    /// laid over those below it, premultiplied, with exact rounding.
    fn compose(&self, layers: &swash::scale::outline::Outline) -> Image {
        let palette = self.font.color_palettes().next();
        let Some(Placement {
            left: x0,
            top: y1,
            width: w,
            height: h,
        }) = glyph_box(layers.bounds())
        else {
            return nothing(Source::ColorOutline(0), Content::Color);
        };
        let Some(size) = (w as usize)
            .checked_mul(h as usize)
            .and_then(|n| n.checked_mul(4))
        else {
            return nothing(Source::ColorOutline(0), Content::Color);
        };
        let mut data = vec![0u8; size];
        for i in 0..layers.len() {
            // each layer's points lie within the glyph's box, so zeno's
            // mask for a layer is no larger than the box checked above
            let Some(layer) = layers.get(i) else { continue };
            let [r, g, b, a] = layer
                .color_index()
                .and_then(|c| palette.map(|p| p.get(c)))
                .unwrap_or(FOREGROUND);
            let mut mask = Mask::new(layer.path());
            mask.origin(Origin::BottomLeft).inspect(|_, _, _| {});
            let (cover, at) = mask.render();
            for (row, line) in cover.chunks(at.width.max(1) as usize).enumerate() {
                let y = y1 - at.top + row as i32;
                for (col, &c) in line.iter().enumerate() {
                    let x = at.left - x0 + col as i32;
                    if c == 0 || x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                        continue;
                    }
                    let i = ((y as u32 * w + x as u32) * 4) as usize;
                    let Some(dst) = data.get_mut(i..i + 4) else {
                        continue;
                    };
                    let alpha = div255(u32::from(c) * u32::from(a));
                    for (d, s) in dst.iter_mut().zip([r, g, b, 255]) {
                        let src = div255(u32::from(s) * alpha);
                        *d = (src + div255(u32::from(*d) * (255 - alpha))) as u8;
                    }
                }
            }
        }
        Image {
            source: Source::ColorOutline(0),
            content: Content::Color,
            placement: Placement {
                left: x0,
                top: y1,
                width: w,
                height: h,
            },
            data,
        }
    }
}

/// Turns a glyph's coverage into 1-bit coverage, as a bitmap font's
/// glyph is drawn. Each pixel the glyph covers at least half of, a
/// coverage of 128 or more out of 255, is fully on, and every other
/// pixel is off. A glyph that would then have no pixel on at all, such
/// as a small dot between two pixels, keeps the one pixel it covers
/// most, the first in row order where several tie, so that no glyph
/// vanishes. A glyph with no coverage at all, such as a space, stays
/// blank.
///
/// References:
/// - ADR-1200 D1, the `render=` row: the half-coverage threshold and
///   the pixel kept so that no glyph vanishes.
pub(crate) fn one_bit(coverage: &mut [u8]) {
    let most = coverage
        .iter()
        .enumerate()
        .rev()
        .max_by_key(|&(_, &c)| c)
        .filter(|&(_, &c)| c > 0 && c < 128)
        .map(|(i, _)| i);
    for c in coverage.iter_mut() {
        *c = if *c >= 128 { 255 } else { 0 };
    }
    if let Some(p) = most.and_then(|i| coverage.get_mut(i)) {
        *p = 255;
    }
}
