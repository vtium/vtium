//! [`Face`], what a glyph source provides, and [`Font`], which draws a
//! cluster into its cells from a face and the sprites.

use crate::glyph::{Format, Glyph};
use crate::hex;
use crate::policy::{Coverage, Missing, RangeCoverage, Source, SpritePolicy};
use crate::script::{self, Kind, Origin, Script, Variant};
use crate::spacing::{Band, Fit};
use crate::sprite::{self, Range};

/// The size tried once when the first lookup fails.
pub const FALLBACK_SIZE: u32 = 16;

/// The height `font-size=0` picks for a display `width` by `height`, for
/// a font whose smallest height is `smallest`: at most 120 columns,
/// taking a cell as half as wide as it is high, and at least 40 rows, and
/// never under 16; but where 16-pixel cells
/// would leave fewer than 80 by 25, the font's own smallest height, so a
/// 320x240 display draws an 8x8 font as 40 by 30 cells (vtium/vtium#118).
pub fn auto_size(width: u32, height: u32, smallest: u32) -> u32 {
    if width == 0 || height == 0 {
        return FALLBACK_SIZE;
    }
    let by_width = width.saturating_mul(2) / 120;
    let size = by_width.min(height / 40).max(16);
    if small_display(width, height) {
        size.min(smallest.max(1))
    } else {
        size
    }
}

/// Whether a display `width` by `height` is small: 16-pixel cells, 8
/// pixels wide, would leave it fewer than 80 columns or 25 rows. There
/// [`auto_size`] takes the font's own smallest height, and with no font
/// named vtium draws the built-in font's 8×8 strike in place of the
/// default set, so a 320×240 panel shows 40 columns by 30 rows. A display
/// whose size is not known yet, 0 by 0, is not small.
///
/// References:
/// - ADR-1200 D17: the small-display rule.
/// - ADR-1204 D2: an 8-pixel cell draws the built-in font's 8×8 strike,
///   because Terminus has no strike under 12 pixels.
pub fn small_display(width: u32, height: u32) -> bool {
    width != 0 && height != 0 && (width < 80 * 8 || height < 25 * 16)
}

/// How a glyph is drawn. Bitmap faces draw bold by widening each row by a
/// pixel, and draw italic by shearing the glyph about its baseline
/// ([`crate::italic`], ADR-1302 D4). For bold italic the widening comes
/// first and the shear moves the widened rows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
}

impl Style {
    /// This style less `other`'s bold and italic.
    pub fn without(self, other: Style) -> Style {
        Style {
            bold: self.bold && !other.bold,
            italic: self.italic && !other.italic,
        }
    }
}

/// How many cells a glyph spans.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Width {
    #[default]
    Narrow,
    Wide,
}

impl Width {
    /// 1 or 2.
    pub fn cells(self) -> u32 {
        match self {
            Width::Narrow => 1,
            Width::Wide => 2,
        }
    }
}

/// A cell's size in pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    pub width: u32,
    pub height: u32,
}

/// How a line of double size (DECDWL or DECDHL) draws its glyphs: twice
/// as wide, or twice as wide and twice as tall. Both halves of a line of
/// double height draw from the same glyph, so one size covers them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Doubled {
    /// A line of double width: each glyph twice as wide, as tall as it is.
    Width,
    /// A line of double height: each glyph twice as wide and twice as
    /// tall, its upper half on the top line and its lower half on the
    /// bottom line.
    Height,
}

impl Doubled {
    /// How many times taller than its cell a glyph is drawn: 1 or 2.
    pub fn rows(self) -> u32 {
        match self {
            Doubled::Width => 1,
            Doubled::Height => 2,
        }
    }

    /// The cell a glyph of `cell` is drawn in at this size; `None` past
    /// [`crate::CELL_SIDE_MAX`].
    pub fn cell(self, cell: Cell) -> Option<Cell> {
        let out = Cell {
            width: cell.width.checked_mul(2)?,
            height: cell.height.checked_mul(self.rows())?,
        };
        (out.width <= crate::CELL_SIDE_MAX && out.height <= crate::CELL_SIDE_MAX).then_some(out)
    }

    /// The rows line spacing adds above and below a cell drawn at this
    /// size, when `band` adds them to the cell itself: twice as many on a
    /// line of double height.
    pub fn band(self, band: Band) -> Band {
        Band {
            above: band.above.saturating_mul(self.rows()),
            below: band.below.saturating_mul(self.rows()),
        }
    }
}

/// Where underline, strike-through and overline go in a cell, in pixel
/// rows from its top, each inside the cell and at least a row thick. The
/// overline is as thick as the underline. A normal cell's overline lies on
/// the cell's top row; a superscript or subscript cell's lies on the top
/// row of its small glyph's own box (ADR-1202 D8).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Decorations {
    pub underline: u32,
    pub underline_thickness: u32,
    pub strike: u32,
    pub strike_thickness: u32,
    pub overline: u32,
}

impl Decorations {
    /// The lines a cell `height` tall gets from a face with no metrics of
    /// its own: a sixteenth of the cell thick, between 1 and a quarter of
    /// the cell, the underline on the bottom rows, the strike from the
    /// middle and the overline on the top row.
    pub fn for_height(height: u32) -> Decorations {
        let h = height.max(1);
        let thick = (h / 16).clamp(1, (h / 4).max(1));
        let bottom = h.saturating_sub(thick);
        Decorations {
            underline: bottom,
            underline_thickness: thick,
            strike: (h / 2).min(bottom),
            strike_thickness: thick,
            overline: 0,
        }
    }
}

/// A glyph source: a font file, the built-in unifont, or later an outline
/// font.
pub trait Face {
    /// The cell this face draws into.
    fn cell(&self) -> Cell;

    /// How far one zoom step moves the height asked for: the font's own
    /// height for a bitmap font, which scales by whole factors.
    fn size_step(&self) -> u32;

    /// Whether the face holds a glyph for `c`.
    fn has_glyph(&self, c: char) -> bool;

    /// How many of `range`'s characters the face holds, from
    /// [`Face::has_glyph`]. A face that reads a character map may count
    /// it faster.
    fn coverage(&self, range: Range) -> RangeCoverage {
        RangeCoverage::count(range, |c| self.has_glyph(c))
    }

    /// The policy a [`Font`] of this face draws with until it is given
    /// one: [`SpritePolicy::default_for`] the face's coverage.
    fn sprite_policy(&self) -> SpritePolicy {
        SpritePolicy::default_for(&Coverage::new(|range| self.coverage(range)))
    }

    /// How many cells the face's glyph for `c` spans, as [`Face::draw`]
    /// marks the glyph: the glyph's advance, which text is measured by
    /// before it is drawn. `None` when the face draws no glyph for `c`.
    /// This default draws the glyph to find out. A face that keeps each
    /// glyph's width in its map reads the width there, so measuring a
    /// character does not draw it.
    fn advance(&self, c: char) -> Option<Width> {
        self.draw(&[c], Style::default()).map(|g| g.cells())
    }

    /// The glyph for `cluster` at the face's own width for it, marked with
    /// the cells that width spans, or `None`
    /// when the face lacks it. A face that cannot shape draws the first
    /// character.
    fn draw(&self, cluster: &[char], style: Style) -> Option<Glyph>;

    /// [`Face::draw`] for a cluster the terminal gives `cells` cells, 1 or
    /// 2. A face that builds a cluster from its characters' glyphs may lay
    /// them out across those cells (ADR-1302 D14); the default draws the
    /// cluster as [`Face::draw`] does, whatever its cells.
    fn draw_cells(&self, cluster: &[char], style: Style, cells: u32) -> Option<Glyph> {
        let _ = cells;
        self.draw(cluster, style)
    }

    /// The glyph drawn when the face lacks the character, U+25A1 and `?`.
    fn last_resort(&self, _style: Style) -> Option<Glyph> {
        None
    }

    /// The face's own glyph for `cluster` in `variant` drawn at the double
    /// size `doubled`, in a cell [`Doubled::cell`] gives, as a line of
    /// double size draws it: a source that draws from outlines renders it
    /// at that size, so its strokes stay sharp. `None` when the face holds
    /// no such glyph, as for a bitmap font and for a glyph still on its
    /// way, and the renderer then doubles each pixel of the glyph at its
    /// own size. The default holds none.
    fn doubled(&self, _cluster: &[char], _variant: Variant, _doubled: Doubled) -> Option<Glyph> {
        None
    }

    /// Where underline, strike-through and overline go in a normal cell.
    fn decorations(&self) -> Decorations {
        Decorations::for_height(self.cell().height)
    }

    /// Where a cell's lines go in `script` (ADR-1202 D8): the normal lines
    /// for the baseline, and for a superscript or subscript the lines of
    /// the script glyph's own size, placed where its own box lies
    /// ([`script::lines::of_face`]). A face whose source reports its own
    /// script lines gives those.
    fn script_decorations(&self, script: Script) -> Decorations {
        script::lines::of_face(self, script)
    }

    /// The lines of [`Face::strike`] at its own size, which a script cell
    /// takes at a smaller multiple of it (ADR-1202 D8 step 3): the lines a
    /// face with no metrics of its own gives the strike's height. A face
    /// with no strike gives its normal lines.
    fn strike_decorations(&self) -> Decorations {
        self.strike().map_or_else(
            || self.decorations(),
            |(own, _)| Decorations::for_height(own.height),
        )
    }

    /// The whole factor a bitmap face scales its glyphs by, each pixel a
    /// square; 1 for a face that draws at its own size.
    fn scale(&self) -> u32 {
        1
    }

    /// [`Face::draw`] at scale 1, for a renderer that stores a bitmap
    /// glyph small and scales it while drawing (ADR-1300 D2). `None` from
    /// a face that cannot.
    fn draw_unscaled(&self, _cluster: &[char], _style: Style) -> Option<Glyph> {
        None
    }

    /// [`Face::last_resort`] at scale 1.
    fn last_resort_unscaled(&self, _style: Style) -> Option<Glyph> {
        None
    }

    /// The 1-bit strike a bitmap face draws its glyphs from, as the
    /// strike's own cell and the whole multiple the face draws it at, for a
    /// face that can also draw the strike at a smaller multiple
    /// ([`Face::draw_multiple`]). A superscript or subscript glyph takes its
    /// size from these (ADR-1202 D3). `None` for any other face.
    fn strike(&self) -> Option<(Cell, u32)> {
        None
    }

    /// [`Face::draw`] from [`Face::strike`] at the whole multiple
    /// `multiple` of its own cell, each pixel of the font a square
    /// `multiple` pixels across, bold widened by one of the font's pixels
    /// and italic sheared by whole rows of them (ADR-1202 D3, D7). `None`
    /// from a face that cannot.
    fn draw_multiple(&self, _cluster: &[char], _style: Style, _multiple: u32) -> Option<Glyph> {
        None
    }

    /// The rows the cell adds above and below its text band for line
    /// spacing (ADR-1302 D13): none for a face whose cell is the text's
    /// own height.
    fn band(&self) -> Band {
        Band::NONE
    }

    /// How the face's own glyph for `c` in `style` uses a cell that line
    /// spacing makes taller ([`Face::band`]), where [`Font`] draws `c`
    /// itself as a sprite: `c`'s default fit, unless the face knows a
    /// font set's `fit=` for it.
    fn fit(&self, c: char, _style: Style) -> Fit {
        Fit::default_for(u32::from(c))
    }

    /// The built-in fonts fitted to this face's cell, which the console
    /// draws its own notices and focus mark with (ADR-1401 D5, D7), for a
    /// face that draws a font set's glyphs over the built-in fonts. `None`
    /// for any other face, which draws the notices itself: the built-in
    /// fonts' own faces, and every face that is not the console's.
    fn builtins(&self) -> Option<Box<dyn Face + '_>> {
        None
    }

    /// What the face's glyph for `cluster` in `style` is made from, which
    /// its superscript and subscript are made by (ADR-1202 D1, D4, D7): the
    /// kind of source, the glyph's own box, its baseline, and the part of
    /// the style the face leaves for the small glyph to take. An empty
    /// `cluster` asks for the last resort's. The default is a smooth glyph
    /// over the text band, drawn in its whole style.
    fn origin(&self, _cluster: &[char], _style: Style) -> Origin {
        Origin::default()
    }

    /// Where the superscript or subscript glyph for `cluster` in
    /// `variant` comes from (ADR-1202 D11). A face whose source makes its
    /// own script glyphs gives the one it holds; one whose source's glyph
    /// is still on its way has the built-in fonts draw the cell meanwhile;
    /// every other face's script glyph is made from its normal glyph, as
    /// [`Font::drawn_variant`] makes it.
    fn script(&self, _cluster: &[char], _variant: Variant) -> ScriptFrom {
        ScriptFrom::Normal
    }

    /// A glyph from another font that draws `cluster` in `style` in
    /// place of the face's own, which would draw as the last step of the
    /// fallback (ADR-1302 D14): a mask wider than `width` pixels, which
    /// would be squeezed, or, when `color`, a color glyph that would draw
    /// in one cell. The other font's text glyph comes first for a
    /// character that presents as text by default, and otherwise only a
    /// glyph no wider than `width`. The default, for a face with no other
    /// font behind it, is none.
    fn fallback(
        &self,
        _cluster: &[char],
        _style: Style,
        _width: u32,
        _color: bool,
    ) -> Option<Glyph> {
        None
    }

    /// Whether the face holds a glyph made for the whole of `cluster` in
    /// `variant`, which it draws without building it from parts: the
    /// renderer draws a syllable joined across its clusters only while the
    /// face holds every piece of it (ADR-1203 D4, [`crate::syllable`]).
    /// The default, for a face that shapes nothing across clusters, is no.
    fn holds(&self, _cluster: &[char], _variant: Variant) -> bool {
        false
    }
}

/// Where a face's superscript or subscript glyph comes from
/// ([`Face::script`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptFrom {
    /// The glyph the face's source made, small and placed in the whole
    /// cell, as the glyph helper sends it.
    Made(Glyph),
    /// The glyph made from the face's normal glyph.
    Normal,
    /// The source's glyph is on its way, and the built-in fonts
    /// ([`Face::builtins`]) draw the cell until it arrives, as they draw
    /// any glyph on its way (ADR-1200 D7, D22).
    Builtins,
}

impl<F: Face + ?Sized> Face for Box<F> {
    fn cell(&self) -> Cell {
        (**self).cell()
    }
    fn size_step(&self) -> u32 {
        (**self).size_step()
    }
    fn has_glyph(&self, c: char) -> bool {
        (**self).has_glyph(c)
    }
    fn coverage(&self, range: Range) -> RangeCoverage {
        (**self).coverage(range)
    }
    fn sprite_policy(&self) -> SpritePolicy {
        (**self).sprite_policy()
    }
    fn advance(&self, c: char) -> Option<Width> {
        (**self).advance(c)
    }
    fn draw(&self, cluster: &[char], style: Style) -> Option<Glyph> {
        (**self).draw(cluster, style)
    }
    fn draw_cells(&self, cluster: &[char], style: Style, cells: u32) -> Option<Glyph> {
        (**self).draw_cells(cluster, style, cells)
    }
    fn last_resort(&self, style: Style) -> Option<Glyph> {
        (**self).last_resort(style)
    }
    fn decorations(&self) -> Decorations {
        (**self).decorations()
    }
    fn script_decorations(&self, script: Script) -> Decorations {
        (**self).script_decorations(script)
    }
    fn strike_decorations(&self) -> Decorations {
        (**self).strike_decorations()
    }
    fn scale(&self) -> u32 {
        (**self).scale()
    }
    fn draw_unscaled(&self, cluster: &[char], style: Style) -> Option<Glyph> {
        (**self).draw_unscaled(cluster, style)
    }
    fn last_resort_unscaled(&self, style: Style) -> Option<Glyph> {
        (**self).last_resort_unscaled(style)
    }
    fn strike(&self) -> Option<(Cell, u32)> {
        (**self).strike()
    }
    fn draw_multiple(&self, cluster: &[char], style: Style, multiple: u32) -> Option<Glyph> {
        (**self).draw_multiple(cluster, style, multiple)
    }
    fn band(&self) -> Band {
        (**self).band()
    }
    fn fit(&self, c: char, style: Style) -> Fit {
        (**self).fit(c, style)
    }
    fn builtins(&self) -> Option<Box<dyn Face + '_>> {
        (**self).builtins()
    }
    fn origin(&self, cluster: &[char], style: Style) -> Origin {
        (**self).origin(cluster, style)
    }
    fn script(&self, cluster: &[char], variant: Variant) -> ScriptFrom {
        (**self).script(cluster, variant)
    }
    fn fallback(&self, cluster: &[char], style: Style, width: u32, color: bool) -> Option<Glyph> {
        (**self).fallback(cluster, style, width, color)
    }
    fn holds(&self, cluster: &[char], variant: Variant) -> bool {
        (**self).holds(cluster, variant)
    }
    fn doubled(&self, cluster: &[char], variant: Variant, doubled: Doubled) -> Option<Glyph> {
        (**self).doubled(cluster, variant, doubled)
    }
}

/// What the renderer draws text with: a face, and the sprites its
/// [`SpritePolicy`] draws over it for the characters that fill their cell.
#[derive(Clone, Debug)]
pub struct Font<F> {
    face: F,
    policy: SpritePolicy,
    missing: Missing,
}

/// Drawn for a character the face lacks under [`Missing::Replacement`].
pub const REPLACEMENT: char = '\u{25a1}';

/// A glyph as [`Font::drawn`] gives it, with what a cache needs to know of
/// it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub glyph: Glyph,
    /// The size of each of the glyph's pixels, as a square this many
    /// pixels across: the face's scale from [`Font::glyph_unscaled`], else
    /// 1. Drawn at that size, the glyph is [`Font::glyph`]'s.
    pub scale: u32,
    /// Whether the glyph is the font's missing glyph, because the face drew
    /// nothing for the cluster. That glyph comes from the fallback chain,
    /// U+25A1, `?` and the last resort, so it can change whenever the face
    /// gains glyphs, though the cluster's own characters did not arrive.
    pub missing: bool,
}

impl Drawn {
    fn new(glyph: Glyph, scale: u32, missing: bool) -> Drawn {
        Drawn {
            glyph,
            scale,
            missing,
        }
    }
}

impl<F: Face> Font<F> {
    /// `face`, drawn with its own [`Face::sprite_policy`] and
    /// [`Missing::Replacement`] for a character it lacks.
    pub fn new(face: F) -> Font<F> {
        Font {
            policy: face.sprite_policy(),
            missing: Missing::default(),
            face,
        }
    }

    /// This font with each range drawn from the source `policy` gives it.
    pub fn with_policy(self, policy: SpritePolicy) -> Font<F> {
        Font { policy, ..self }
    }

    /// This font with a character the face lacks drawn as `missing`.
    pub fn with_missing(self, missing: Missing) -> Font<F> {
        Font { missing, ..self }
    }

    pub fn policy(&self) -> SpritePolicy {
        self.policy
    }

    pub fn missing(&self) -> Missing {
        self.missing
    }

    /// How much of each sprite range the face holds.
    pub fn coverage(&self) -> Coverage {
        Coverage::new(|range| self.face.coverage(range))
    }

    pub fn face(&self) -> &F {
        &self.face
    }

    pub fn cell(&self) -> Cell {
        self.face.cell()
    }

    pub fn decorations(&self) -> Decorations {
        self.face.decorations()
    }

    /// Where a cell's lines go in `script` ([`Face::script_decorations`]):
    /// the normal lines for the baseline (ADR-1202 D8).
    pub fn script_decorations(&self, script: Script) -> Decorations {
        match script {
            Script::Baseline => self.face.decorations(),
            _ => self.face.script_decorations(script),
        }
    }

    /// Whether the face holds a glyph made for the whole of `cluster` in
    /// `variant` ([`Face::holds`]).
    pub fn holds(&self, cluster: &[char], variant: Variant) -> bool {
        !self.suppressed(cluster) && self.face.holds(cluster, variant)
    }

    /// A group set to none takes the missing glyph on every drawing path.
    fn suppressed(&self, cluster: &[char]) -> bool {
        cluster
            .first()
            .and_then(|&c| Range::of(c))
            .is_some_and(|range| self.policy.source(range) == Source::None)
    }

    fn face_has(&self, c: char) -> bool {
        !self.suppressed(&[c]) && self.face.has_glyph(c)
    }

    /// Whether `c` draws as itself: a sprite always does.
    pub fn has_glyph(&self, c: char) -> bool {
        match Range::of(c).map(|r| self.policy.source(r)) {
            Some(Source::None) => false,
            Some(Source::Sprites | Source::Auto) => true,
            _ => self.face.has_glyph(c),
        }
    }

    /// Whether `c` draws as a sprite under the policy.
    fn draws_sprite(&self, c: char) -> bool {
        Range::of(c).is_some_and(|range| match self.policy.source(range) {
            Source::Sprites => true,
            Source::Font | Source::None => false,
            Source::Auto => !self.face.has_glyph(c),
        })
    }

    /// The character `cluster` draws as a sprite: a single character the
    /// policy draws as one, or the first of a longer cluster when the
    /// policy draws it as one and the face lacks it. The marks are
    /// dropped, since a bitmap face draws no marks, and the character
    /// still draws as its sprite instead of as a missing glyph.
    fn sprite_base(&self, cluster: &[char]) -> Option<char> {
        match *cluster {
            [c] => self.draws_sprite(c).then_some(c),
            [c, ..] => (self.draws_sprite(c) && !self.face.has_glyph(c)).then_some(c),
            [] => None,
        }
    }

    /// The sprite that `cluster` draws as in a cell `cell` whose line
    /// spacing adds `band`, `width` cells wide in `style`, or `None` when
    /// the font draws `cluster` from its face ([`Font::sprite_base`]). A
    /// line of the normal size draws it in the face's cell
    /// ([`Font::drawn`]), and a line of double size in the doubled cell
    /// ([`sprite::doubled`]), so both choose the same way. The sprite fills
    /// the whole cell, the rows line spacing adds included, unless the
    /// face's fit for it keeps it to the text band. Its light lines take
    /// the weight that [`sprite::light_line`] gives the cell's height.
    ///
    /// References:
    /// - ADR-1302 D13: which sprites fill the rows that line spacing adds.
    pub(crate) fn sprite_in(
        &self,
        cluster: &[char],
        (cell, band): (Cell, Band),
        (width, style): (Width, Style),
    ) -> Option<Glyph> {
        let c = self.sprite_base(cluster)?;
        let fit = self.face.fit(c, style);
        let height = match fit {
            Fit::Fill | Fit::Stretch => cell.height,
            Fit::Natural | Fit::Room => cell.height.saturating_sub(band.added()),
        };
        let w = cell.width.checked_mul(width.cells())?;
        let s = sprite::draw(c, w, height, sprite::light_line(cell.height))?;
        let s = match height == cell.height {
            true => s,
            false => crate::spacing::place(&s, band, fit, true)?,
        };
        Some(s.with_cells(width))
    }

    /// The glyph for `cluster`, exactly `width` cells wide and a cell high:
    /// [`Font::drawn`]'s glyph.
    pub fn glyph(&self, cluster: &[char], width: Width, style: Style) -> Option<Glyph> {
        self.drawn(cluster, width, style).map(|d| d.glyph)
    }

    /// The glyph for `cluster`, exactly `width` cells wide and a cell high,
    /// at scale 1, and whether it is the font's missing glyph.
    /// A character the policy draws as a sprite fills the cell, alone or
    /// as the base of a cluster the face lacks, with the light lines
    /// [`sprite::light_line`] gives the cell's height. A cluster the face
    /// draws nothing for, because it lacks the first character or holds no
    /// glyph for the cluster, otherwise draws as the font's missing glyph:
    /// the [`Missing`] glyph, whose last fallback is U+25A1, else `?`, else
    /// the face's last resort. A glyph narrower than its cells is centred
    /// in them. No column of a wider mask is cut: it is squeezed into its
    /// cells, or drawn a pixel past them on each side, as [`Glyph::fit`]
    /// says (ADR-1302 D14). A wider color glyph is drawn as a color emoji
    /// in one cell (ADR-1302 D5).
    /// `None` only for an empty cluster or a face that can draw nothing.
    pub fn drawn(&self, cluster: &[char], width: Width, style: Style) -> Option<Drawn> {
        let &first = cluster.first()?;
        let cell = self.face.cell();
        let w = cell.width.saturating_mul(width.cells());
        if let Some(s) = self.sprite_in(cluster, (cell, self.face.band()), (width, style)) {
            return Some(Drawn::new(s, 1, false));
        }
        let cells = width.cells();
        let own = |f: &F, c: &[char], s: Style| f.draw_cells(c, s, cells);
        let (glyph, missing) = match self.own(cluster, style, own) {
            Some(g) => (g, false),
            None => {
                let g = self
                    .missing_glyph(first, width)
                    .or_else(|| self.face.draw_cells(&[REPLACEMENT], style, cells))
                    .or_else(|| self.face.draw(&['?'], style))
                    .or_else(|| self.face.last_resort(style))?;
                (g, true)
            }
        };
        // ADR-1302 D14: a squeeze, or a color emoji in one cell, is the
        // last step of the fallback, after another font's glyph
        let color = glyph.format() == Format::Rgba && width == Width::Narrow;
        let squeezed = glyph.format() == Format::Mask && glyph.width() > w;
        let glyph = match (color || squeezed) && !missing {
            true => self
                .face
                .fallback(cluster, style, w, color)
                .unwrap_or(glyph),
            false => glyph,
        };
        Some(Drawn::new(glyph.fit(w, width)?, 1, missing))
    }

    /// [`Font::drawn`] in `variant`. A superscript or subscript glyph is
    /// made small and placed in its cells by [`Glyph::scripted`]
    /// (ADR-1202). A character the policy draws as a sprite is drawn at the
    /// small box's size (D6). Any other glyph comes from the face that
    /// draws the cell's normal glyph, with the [`Origin`] the face gives it
    /// (D15): the face's own glyph, else the font's missing glyph, the hex
    /// glyph a 1-bit glyph of its own. The face draws the glyph without
    /// the part of the style the origin leaves to the small glyph (D7).
    ///
    /// A face whose source makes its own script glyphs ([`Face::script`])
    /// gives the glyph it holds, fitted to the cells, or has the built-in
    /// fonts draw the cell while that glyph is on its way (ADR-1202 D11).
    pub fn drawn_variant(&self, cluster: &[char], width: Width, variant: Variant) -> Option<Drawn> {
        let script = variant.script;
        if script == Script::Baseline {
            return self.drawn(cluster, width, variant.style);
        }
        if !self.suppressed(cluster) && self.sprite_base(cluster).is_none() {
            match self.face.script(cluster, variant) {
                ScriptFrom::Made(glyph) => {
                    let w = self.face.cell().width.saturating_mul(width.cells());
                    return Some(Drawn::new(glyph.fit(w, width)?, 1, false));
                }
                ScriptFrom::Builtins => {
                    let builtins = Font {
                        face: self.face.builtins()?,
                        policy: self.policy,
                        missing: self.missing,
                    };
                    return builtins.drawn_variant(cluster, width, variant);
                }
                ScriptFrom::Normal => {}
            }
        }
        let &first = cluster.first()?;
        let cell = self.face.cell();
        let band = self.face.band();
        let w = cell.width.saturating_mul(width.cells());
        if let Some(c) = self.sprite_base(cluster)
            && let Some(s) = script::sprite(c, script, (w, cell.height), band)
        {
            return Some(Drawn::new(s.with_cells(width), 1, false));
        }
        if let Some((small, _)) = self.smaller(cluster, variant.style) {
            let placed = small.placed(script, (w, cell.height), band)?;
            return Some(Drawn::new(placed.fit(w, width)?, 1, false));
        }
        let style = variant.style;
        let draw = |chars: &[char]| -> Option<(Glyph, Origin)> {
            let mut origin = self.face.origin(chars, style);
            if origin.kind != Kind::Bitmap {
                origin.synth = Style::default();
            }
            let drawn = style.without(origin.synth);
            let glyph = match chars {
                [] => self.face.last_resort(drawn),
                _ => self.face.draw_cells(chars, drawn, width.cells()),
            };
            Some((glyph?, origin))
        };
        let own = self.face_has(first).then(|| draw(cluster)).flatten();
        let (glyph, origin, missing) = match own {
            Some((g, origin)) => (g, origin, false),
            None => {
                let hex = self.missing_glyph(first, width).map(|g| {
                    let origin = Origin {
                        kind: Kind::Bitmap,
                        ..Origin::default()
                    };
                    (g, origin)
                });
                let (g, origin) = hex
                    .or_else(|| draw(&[REPLACEMENT]))
                    .or_else(|| draw(&['?']))
                    .or_else(|| draw(&[]))?;
                (g, origin, true)
            }
        };
        let small = glyph.scripted(script, &origin, band)?;
        Some(Drawn::new(small.fit(w, width)?, 1, missing))
    }

    /// The glyph for `cluster` in `style` from a smaller size of the face's
    /// own 1-bit strike (ADR-1202 D3), unplaced, and the whole multiple it
    /// is drawn at: the largest smaller multiple whose height is from one
    /// half to three quarters of the normal glyph's
    /// ([`script::smaller`]). `None` when the face draws the cluster from
    /// no such strike, when it is drawn at its own size, so no smaller
    /// multiple lies in the range, or when it lacks the cluster's first
    /// character; the glyph is then made small by D4.
    fn smaller(&self, cluster: &[char], style: Style) -> Option<(Glyph, u32)> {
        let &first = cluster.first()?;
        let (own, multiple) = self.face.strike()?;
        if !self.face_has(first) || self.face.origin(cluster, style).kind != Kind::Bitmap {
            return None;
        }
        let normal = own.height.checked_mul(multiple)?;
        let cell = self.face.cell().width;
        let chosen = script::smaller(normal, cell, &[own])?;
        let glyph = self.face.draw_multiple(cluster, style, chosen.multiple)?;
        Some((glyph, chosen.multiple))
    }

    /// The face's own glyph for `cluster`, drawn by `draw`, when the face
    /// has its first character.
    fn own(
        &self,
        cluster: &[char],
        style: Style,
        draw: impl Fn(&F, &[char], Style) -> Option<Glyph>,
    ) -> Option<Glyph> {
        let &first = cluster.first()?;
        self.face_has(first)
            .then(|| draw(&self.face, cluster, style))
            .flatten()
    }

    /// The glyph [`Missing`] draws for `c` across `width`, or `None` for
    /// U+25A1's chain.
    fn missing_glyph(&self, c: char, width: Width) -> Option<Glyph> {
        match self.missing {
            Missing::Replacement => None,
            Missing::Hex => hex::draw(c, self.face.cell(), width),
        }
    }

    /// [`Font::glyph_unscaled`] in `variant`. A superscript or subscript
    /// glyph that a bitmap face draws at a smaller whole multiple j
    /// (ADR-1202 D3) comes at the face's scale 1 with scale j, as a normal
    /// bitmap glyph comes at its scale (ADR-1300 D2), where its cells, the
    /// line spacing and its place in them are whole blocks of j. Any other
    /// script glyph comes at its drawn size, with scale 1, since two thirds
    /// of a bitmap glyph is no whole number of its pixels.
    pub fn glyph_unscaled_variant(
        &self,
        cluster: &[char],
        width: Width,
        variant: Variant,
    ) -> Option<Drawn> {
        match variant.script {
            Script::Baseline => self.glyph_unscaled(cluster, width, variant.style),
            Script::Super | Script::Sub => self
                .smaller_unscaled(cluster, width, variant)
                .or_else(|| self.drawn_variant(cluster, width, variant)),
        }
    }

    /// The glyph [`Font::drawn_variant`] takes from a smaller multiple j of
    /// the face's strike, at scale 1 with scale j: drawn at the strike's
    /// own size and placed in cells a j-th of the size. `None` unless the
    /// glyph comes from a smaller multiple j of 2 or more and the cells,
    /// the rows line spacing adds and the glyph's place are each whole
    /// blocks of j, so that the result drawn with each pixel a square j
    /// across is exactly [`Font::drawn_variant`]'s.
    fn smaller_unscaled(&self, cluster: &[char], width: Width, variant: Variant) -> Option<Drawn> {
        if self.suppressed(cluster)
            || self.sprite_base(cluster).is_some()
            || self.face.script(cluster, variant) != ScriptFrom::Normal
        {
            return None;
        }
        let (glyph, j) = self.smaller(cluster, variant.style)?;
        if j < 2 {
            return None;
        }
        let cell = self.face.cell();
        let band = self.face.band();
        let w = cell.width.saturating_mul(width.cells());
        let whole = |n: u32| n.checked_rem(j) == Some(0);
        let (gw, gh) = (glyph.width(), glyph.height());
        let at = script::place(variant.script, (gw, gh), (w, cell.height), band);
        if ![w, cell.height, band.above, band.below, gw, gh, at.0, at.1]
            .into_iter()
            .all(whole)
        {
            return None;
        }
        let one = self.face.draw_multiple(cluster, variant.style, 1)?;
        let small = Band {
            above: band.above.checked_div(j)?,
            below: band.below.checked_div(j)?,
        };
        let (sw, sh) = (w.checked_div(j)?, cell.height.checked_div(j)?);
        let placed = one.placed(variant.script, (sw, sh), small)?;
        Some(Drawn::new(placed.fit(sw, width)?, j, false))
    }

    /// [`Font::drawn`] for a renderer that stores bitmap glyphs small: the
    /// glyph at the face's scale 1 with that scale, which drawn with each
    /// pixel a square `scale` across is exactly [`Font::glyph`]'s. A
    /// sprite, a face that draws at its own size, a glyph wider than its
    /// cells, which is squeezed in the screen's pixels (ADR-1302 D14), and
    /// a glyph whose box to its cells does not scale (centred in an odd
    /// number of spare pixels) come at their drawn size, with scale 1.
    pub fn glyph_unscaled(&self, cluster: &[char], width: Width, style: Style) -> Option<Drawn> {
        let drawn = || self.drawn(cluster, width, style);
        let scale = self.face.scale();
        if scale <= 1 || self.sprite_base(cluster).is_some() {
            return drawn();
        }
        let w = self
            .face
            .cell()
            .width
            .checked_div(scale)?
            .saturating_mul(width.cells());
        let own = self.own(cluster, style, Face::draw_unscaled);
        if own.is_none() && self.missing == Missing::Hex {
            return drawn();
        }
        let missing = own.is_none();
        // a face that holds U+25A1 and draws it at the cell's own size
        // only, as the built-in font draws its hollow box, gives it at its
        // drawn size, never `?` in its place
        let glyph = own.or_else(|| match self.face.has_glyph(REPLACEMENT) {
            true => self.face.draw_unscaled(&[REPLACEMENT], style),
            false => self
                .face
                .draw_unscaled(&['?'], style)
                .or_else(|| self.face.last_resort_unscaled(style)),
        });
        match glyph {
            // a glyph wider than its cells is squeezed in the screen's
            // pixels (ADR-1302 D14), so it comes at its drawn size
            Some(g) if g.width() <= w && w.abs_diff(g.width()) % 2 == 0 => {
                Some(Drawn::new(g.fit(w, width)?, scale, missing))
            }
            _ => drawn(),
        }
    }
}
