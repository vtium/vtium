//! The face a display draws through while the font is a frit: the glyph
//! the helper sent where the store holds one, else the built-in font's, in
//! the frit's cell, and a cluster the store lacks built from its parts.
//!
//! References:
//! - ADR-1200 D22: the lookup a cell's cluster runs.
//! - ADR-1302 D13: a built-in glyph in a cell made taller by line spacing.
//! - ADR-1202 D11: a superscript or subscript cell's glyph.

use std::sync::Arc;

use crate::font::DisplayFace;

use vtium_font::spacing::{Band, Fit, SpacedCell};
use vtium_font::sprite::Range;
use vtium_font::{
    Cell, Decorations, Doubled, Face, Format, Glyph, Origin, RangeCoverage, Script, ScriptFrom,
    SpritePolicy, Style, Variant, Width,
};

use super::FritFits;
#[cfg(feature = "bidi")]
use super::joined;
use super::layers::{Drawn, Part, after_linker, beside, drawn_beside, in_cells, overstrike};
use super::store::{Shared, lock};
#[cfg(feature = "bidi")]
use super::unicode::Sides;
use super::unicode::{decompose, is_ignorable, is_mark, precomposed, spacing_side};

/// The most marks a cluster may hold for [`DeferredFace::held_part`] to
/// look for the parts of it the store holds: each set of marks left out is
/// one lookup, 2 to the power of this at most.
const HELD_PART_MARKS: usize = 6;

/// A display's face while the font is a frit: the generated glyph where
/// the helper sent one, else the built-in font's, in the frit's cell
/// (#145), a cluster found as the module says. The built-in fonts in a
/// look's cell, and in a cell made taller by line spacing, draw through it
/// with a store that stays empty. Its cell never moves when glyphs arrive.
/// A built-in glyph is centred in a larger cell and cropped to a smaller
/// one, so both kinds come at the cell's size and the renderer stores them
/// alike.
///
/// Where line spacing adds rows above and below the text band (ADR-1302
/// D13), the helper sends glyphs already placed in the whole cell, and a
/// built-in glyph is fitted to the text band and placed in the whole cell
/// by the frit's `fit=` for the set that holds the character, else by its
/// default fit ([`FritFits`]): by default a line or block character
/// stretches, by repeating its top and bottom rows, and the rest keeps its
/// size with blank rows above and below.
pub struct DeferredFace {
    pub(super) builtin: DisplayFace,
    pub(super) cell: Cell,
    band: Band,
    step: u32,
    pub(super) generated: Shared,
    fits: Arc<FritFits>,
}

impl DeferredFace {
    /// `builtin` drawing in `cell`, which a zoom moves by `step`.
    pub fn new(builtin: DisplayFace, cell: Cell, step: u32, generated: Shared) -> DeferredFace {
        DeferredFace::spaced(builtin, cell, Band::NONE, step, generated)
    }

    /// `builtin` drawing in `text`, the text band of a cell that line
    /// spacing makes taller by `band` (ADR-1302 D13), which a zoom moves
    /// by `step`.
    pub fn spaced(
        builtin: DisplayFace,
        text: Cell,
        band: Band,
        step: u32,
        generated: Shared,
    ) -> DeferredFace {
        DeferredFace {
            builtin,
            cell: Cell {
                width: text.width,
                height: text.height.saturating_add(band.added()),
            },
            band,
            step,
            generated,
            fits: Arc::default(),
        }
    }

    /// The face with the frit's `fit=` lines, `fits`, which place the
    /// built-in glyphs it draws in a cell made taller by line spacing.
    #[must_use]
    pub fn with_fits(self, fits: Arc<FritFits>) -> DeferredFace {
        DeferredFace { fits, ..self }
    }

    /// The cell and band the store holds the face's glyphs by.
    pub(super) fn at(&self) -> SpacedCell {
        SpacedCell {
            cell: self.cell,
            band: self.band,
        }
    }

    /// The cell's text band, the cell less the rows line spacing adds.
    fn text(&self) -> Cell {
        Cell {
            width: self.cell.width,
            height: self.cell.height.saturating_sub(self.band.added()),
        }
    }

    pub(super) fn generated_has(&self, c: char) -> bool {
        lock(&self.generated).held_any(self.at(), &[c])
    }

    /// `c`'s glyph in `variant`: the store's in that variant, else the
    /// built-in font's in the cell, which draws the style and the script
    /// itself.
    pub(super) fn single(&self, c: char, variant: Variant) -> Option<Glyph> {
        let held = lock(&self.generated).draw(self.at(), &[c], variant);
        held.or_else(|| self.built_in_variant(c, variant))
    }

    /// `cluster`'s glyph in `variant` (ADR-1200 D22): the store's glyph for
    /// the whole cluster in the variant, else, for a joined letter's key or
    /// lam and alef, their joined forms (ADR-1004 D6), else the cluster
    /// built from its parts ([`DeferredFace::unshaped`]), each part from the
    /// store in the variant or else from the built-in font.
    fn draw_in(&self, cluster: &[char], variant: Variant) -> Option<Glyph> {
        self.draw_across(cluster, variant, 1)
    }

    /// [`DeferredFace::draw_in`] for a cluster the terminal gives `cells`
    /// cells: a cluster drawn from its characters' glyphs lays them out
    /// across those cells ([`DeferredFace::unshaped_across`]).
    fn draw_across(&self, cluster: &[char], variant: Variant, cells: u32) -> Option<Glyph> {
        match cluster {
            [] => None,
            // the missing glyph across a wide character's cells: the
            // store's, else the built-in font's hollow box as wide as them
            // (ADR-1204 D1)
            &[vtium_font::REPLACEMENT] if cells > 1 && variant.script == Script::Baseline => {
                let c = vtium_font::REPLACEMENT;
                let held = lock(&self.generated).draw(self.at(), &[c], variant);
                held.or_else(|| {
                    let fit = self.fits.fit(u32::from(c), variant.style);
                    self.fit(self.builtin.draw_cells(&[c], variant.style, cells)?, fit)
                })
            }
            &[c] => self.single(c, variant),
            _ => {
                let held = lock(&self.generated).draw(self.at(), cluster, variant);
                // a syllable's piece is the helper's or nothing: the
                // renderer draws its clusters on their own while the store
                // lacks it (ADR-1203 D4). Only the console's syllable
                // finder makes a piece's key, and no cell's own cluster is
                // one ([`vtium_font::syllable`])
                #[cfg(feature = "bidi")]
                if vtium_font::syllable::piece_of_chars(cluster).is_some() {
                    return held;
                }
                #[cfg(feature = "bidi")]
                if let Some(key) = joined::Key::of(cluster) {
                    return held.or_else(|| self.joined(&key, variant));
                }
                #[cfg(feature = "bidi")]
                return held
                    .or_else(|| self.unshaped_across(Sides::default(), cluster, variant, cells));
                #[cfg(not(feature = "bidi"))]
                held.or_else(|| self.unshaped_across(cluster, variant, cells))
            }
        }
    }

    /// `c`'s glyph in `variant` from the built-in font, fitted to the cell:
    /// the normal glyph, or the built-in font's own superscript or
    /// subscript glyph, made small as the built-in font's (ADR-1202 D4,
    /// D11).
    pub(super) fn built_in_variant(&self, c: char, variant: Variant) -> Option<Glyph> {
        let normal = self.built_in(c, variant.style)?;
        if variant.script == Script::Baseline {
            return Some(normal);
        }
        let font = vtium_font::Font::new(Builtins(self));
        Some(font.drawn_variant(&[c], normal.cells(), variant)?.glyph)
    }

    /// `c`'s glyph in `style` from the built-in font, fitted to the cell
    /// and placed in it by the frit's `fit=` for `c`, else `c`'s default.
    fn built_in(&self, c: char, style: Style) -> Option<Glyph> {
        let fit = self.fits.fit(u32::from(c), style);
        self.fit(self.builtin.draw(&[c], style)?, fit)
    }

    /// The built-in font's origin for `cluster`'s first character in
    /// `style`, or for its last resort when `cluster` is empty, moved where
    /// [`DeferredFace::fit`] puts the built-in glyph in the text band
    /// (ADR-1202 D1, D4); the default, a smooth glyph over the text band,
    /// when the built-in font draws nothing for it.
    fn built_in_origin(&self, cluster: &[char], style: Style) -> Origin {
        let first = cluster.get(..1).unwrap_or_default();
        let glyph = match *first {
            [] => self.builtin.last_resort(style),
            _ => self.builtin.draw(first, style),
        };
        let Some(glyph) = glyph else {
            return Origin::default();
        };
        let text = self.text();
        let to = (
            text.width.saturating_mul(glyph.cells().cells()),
            text.height,
        );
        self.builtin.origin(first, style).boxed(
            (glyph.width(), glyph.height()),
            to,
            self.band.above,
        )
    }

    /// A cluster the store does not hold drawn without its own glyph
    /// (ADR-1200 D22, steps 2 to 4): its NFC form's, else its base's with
    /// its combining marks; the default ignorables and the rest of the
    /// cluster left out. A color base takes no mark, and a color mark is
    /// left out.
    ///
    /// A nonspacing mark is overstruck on the base ([`overstrike`]). A
    /// spacing mark (ADR-1302 D14), a two-part vowel sign as its canonical
    /// parts, is overstruck too where the font already draws it in place
    /// against its letter ([`drawn_beside`]), as GNU Unifont draws the
    /// Indic vowel signs and Myanmar's medial ra; any
    /// other stands beside the letter ([`beside`]), after it, or before it
    /// where its body stands before its letter, as the vowel sign i does.
    ///
    /// The letter is joined on `sides` (ADR-1004 D6): it takes the store's
    /// part of its key ([`DeferredFace::held_part`]) or its joined form
    /// ([`DeferredFace::letter`]), and no NFC form, which would draw it
    /// unjoined. A build without the bidi feature joins nothing.
    #[cfg(feature = "bidi")]
    pub(super) fn unshaped(
        &self,
        sides: Sides,
        cluster: &[char],
        variant: Variant,
    ) -> Option<Glyph> {
        self.unshaped_across(sides, cluster, variant, 1)
    }

    /// [`DeferredFace::unshaped`] for a cluster the terminal gives `cells`
    /// cells. A bitmap font draws Indic scripts on a best-effort basis
    /// (ADR-1203, ADR-1302 D14): each character's own glyph is shown. The
    /// letters after a linker, a virama or a stacker, are drawn after the
    /// letter before them, each with its own marks, as the pieces of the
    /// conjunct the font has no glyph for. A spacing mark whose body stands
    /// before its letter, as the vowel sign i's does, stands before the
    /// whole cluster. In a cluster of two cells or more, each piece takes a
    /// whole cell of its own, in order: each spacing mark that stands
    /// before its letter, then each letter with its nonspacing marks over
    /// it and its other spacing marks after it; [`vtium_font::Font`] then
    /// fits the run to the cells. In one cell they stand side by side by
    /// their ink.
    fn unshaped_across(
        &self,
        #[cfg(feature = "bidi")] sides: Sides,
        cluster: &[char],
        variant: Variant,
        cells: u32,
    ) -> Option<Glyph> {
        // the cluster cut before each letter that follows a linker
        let mut segments: Vec<&[char]> = Vec::new();
        let mut rest = cluster;
        while let Some(i) = after_linker(rest) {
            let (head, tail) = rest.split_at_checked(i)?;
            segments.push(head);
            rest = tail;
        }
        segments.push(rest);
        let one = segments.len() == 1;
        let mut parts: Vec<Part> = Vec::new();
        for (k, segment) in segments.into_iter().enumerate() {
            #[cfg(feature = "bidi")]
            let sides = if k == 0 { sides } else { Sides::default() };
            #[cfg(not(feature = "bidi"))]
            let _ = k;
            match self.part(
                #[cfg(feature = "bidi")]
                sides,
                segment,
                variant,
            )? {
                Drawn::Whole(glyph) if one => return Some(glyph),
                Drawn::Whole(letter) => parts.push(Part {
                    letter,
                    spacing: Vec::new(),
                }),
                Drawn::Parts(part) => parts.push(part),
            }
        }
        if cells >= 2 {
            // each piece in a cell of its own, the marks that stand before
            // their letters first
            let mut slots: Vec<Glyph> = Vec::new();
            for part in &parts {
                slots.extend(
                    part.spacing
                        .iter()
                        .filter(|(_, b)| *b)
                        .map(|(g, _)| g.clone()),
                );
            }
            for part in parts {
                slots.push(part.letter);
                slots.extend(
                    part.spacing
                        .into_iter()
                        .filter(|(_, b)| !*b)
                        .map(|(g, _)| g),
                );
            }
            return in_cells(&slots);
        }
        let mut parts = parts.into_iter();
        let Part {
            mut letter,
            spacing,
        } = parts.next()?;
        let mut stand: Vec<(Glyph, bool)> = Vec::new();
        for (mark, before) in spacing {
            if drawn_beside(&letter, &mark, before) {
                letter = overstrike(&letter, std::slice::from_ref(&mark))?;
            } else {
                stand.push((mark, before));
            }
        }
        for Part {
            letter: mut next,
            spacing,
        } in parts
        {
            let mut after: Vec<(Glyph, bool)> = Vec::new();
            for (mark, before) in spacing {
                if drawn_beside(&next, &mark, before) {
                    next = overstrike(&next, std::slice::from_ref(&mark))?;
                } else if before {
                    stand.push((mark, true));
                } else {
                    after.push((mark, false));
                }
            }
            stand.push((next, false));
            stand.extend(after);
        }
        beside(letter, &stand)
    }

    /// One piece of a cluster drawn from its characters' glyphs: a letter
    /// and the marks after it, with no linker between them
    /// ([`DeferredFace::unshaped_across`]). The store's glyph for the whole
    /// piece or its NFC form, or a color letter, comes whole; else the
    /// letter with its nonspacing marks over it, and its spacing marks.
    fn part(
        &self,
        #[cfg(feature = "bidi")] sides: Sides,
        cluster: &[char],
        variant: Variant,
    ) -> Option<Drawn> {
        #[cfg(not(feature = "bidi"))]
        if let Some(c) = precomposed(cluster)
            && let Some(g) = lock(&self.generated).draw(self.at(), &[c], variant)
        {
            return Some(Drawn::Whole(g));
        }
        #[cfg(feature = "bidi")]
        if sides.none()
            && let Some(c) = precomposed(cluster)
            && let Some(g) = lock(&self.generated).draw(self.at(), &[c], variant)
        {
            return Some(Drawn::Whole(g));
        }
        let (&base, rest) = cluster.split_first()?;
        let marks: Vec<char> = rest
            .iter()
            .copied()
            .filter(|&c| is_mark(c) && !is_ignorable(c))
            .collect();
        #[cfg(not(feature = "bidi"))]
        let (glyph, marks) = match self.held_part(base, &marks, variant) {
            Some(held) => held,
            None => (self.single(base, variant)?, marks),
        };
        #[cfg(feature = "bidi")]
        let (glyph, marks) = match self.held_part(sides, base, &marks, variant) {
            Some(held) => held,
            None => (self.letter(sides, base, variant)?, marks),
        };
        if glyph.format() != Format::Mask {
            return Some(Drawn::Whole(glyph));
        }
        let mask = |c| {
            self.single(c, variant)
                .filter(|g| g.format() == Format::Mask)
        };
        let mut over: Vec<Glyph> = Vec::new();
        let mut spacing: Vec<(Glyph, bool)> = Vec::new();
        for c in marks {
            if spacing_side(c).is_none() {
                over.extend(mask(c));
                continue;
            }
            let mut parts = Vec::new();
            decompose(c, &mut parts);
            for part in parts {
                match spacing_side(part) {
                    Some(before) => spacing.extend(mask(part).map(|g| (g, before))),
                    None => over.extend(mask(part)),
                }
            }
        }
        let letter = overstrike(&glyph, &over)?;
        Some(Drawn::Parts(Part { letter, spacing }))
    }

    /// `base`'s own glyph joined on `sides`: the base's glyph where it
    /// joins nothing ([`DeferredFace::single`]), else a joined letter's
    /// form ([`DeferredFace::form`]).
    #[cfg(feature = "bidi")]
    fn letter(&self, sides: Sides, base: char, variant: Variant) -> Option<Glyph> {
        if sides.none() {
            self.single(base, variant)
        } else {
            self.form(sides, base, variant)
        }
    }

    /// The store's glyph for the most of a cluster it holds, `base` joined
    /// on `sides` with as many of `marks` as the helper shaped with it, and
    /// the marks left out, which the caller lays over it (ADR-1200 D22 step
    /// 3): a cluster whose mark the font set lacks, as lam with shadda,
    /// fatha and superscript alef, draws the rest as the font shapes it,
    /// its marks where the font puts them. The helper sends that part under
    /// its own key when it shapes a cluster whose mark no glyph draws. `None` when the store holds no such part
    /// with at least one mark, or the cluster has more than
    /// [`HELD_PART_MARKS`] marks.
    fn held_part(
        &self,
        #[cfg(feature = "bidi")] sides: Sides,
        base: char,
        marks: &[char],
        variant: Variant,
    ) -> Option<(Glyph, Vec<char>)> {
        let n = marks.len();
        if !(2..=HELD_PART_MARKS).contains(&n) {
            return None;
        }
        let store = lock(&self.generated);
        // the fewest marks left out first, at least one, at most all but one
        for out in 1..n {
            for set in 0u32..1 << n {
                if set.count_ones() as usize != out {
                    continue;
                }
                let left = |i: usize| set >> i & 1 == 1;
                let mut text = vec![base];
                text.extend((0..n).filter(|&i| !left(i)).filter_map(|i| marks.get(i)));
                #[cfg(feature = "bidi")]
                let text = sides.key(text);
                let Some(glyph) = store.draw(self.at(), &text, variant) else {
                    continue;
                };
                let rest = (0..n).filter(|&i| left(i)).filter_map(|i| marks.get(i));
                return Some((glyph, rest.copied().collect()));
            }
        }
        None
    }

    /// The built-in's `glyph` at the cell's size: centred in the text
    /// band, padded or cropped, the spare row or column after it, and then
    /// placed in the whole cell as `fit` says (ADR-1302 D13).
    fn fit(&self, glyph: Glyph, fit: Fit) -> Option<Glyph> {
        let boxed = self.boxed(glyph)?;
        vtium_font::spacing::place(&boxed, self.band, fit, true)
    }

    /// The built-in's `glyph` at the text band's height, centred, its rows
    /// padded or cut, the spare row after it, and padded to the text
    /// band's width of its cells, centred, the spare column after it. No
    /// column of a glyph wider than its cells is cut here: it keeps its
    /// width, and [`Glyph::fit`] squeezes it, or lets it reach a pixel past
    /// the cells it is drawn in (ADR-1200 D7, ADR-1302 D14).
    fn boxed(&self, glyph: Glyph) -> Option<Glyph> {
        let cells = glyph.cells();
        let text = self.text();
        let width = text.width.checked_mul(cells.cells())?;
        let height = text.height;
        if (glyph.width(), glyph.height()) == (width, height) {
            return Some(glyph);
        }
        let bpp = usize::try_from(glyph.format().bytes_per_pixel()).ok()?;
        let dy = i64::from(height).saturating_sub(i64::from(glyph.height())) / 2;
        let stride = usize::try_from(glyph.width()).ok()?.checked_mul(bpp)?;
        let mut pixels = vec![0u8; stride.checked_mul(usize::try_from(height).ok()?)?];
        for (y, row) in pixels.chunks_exact_mut(stride).enumerate() {
            let src = i64::try_from(y)
                .ok()
                .and_then(|y| usize::try_from(y.saturating_sub(dy)).ok())
                .and_then(|sy| glyph.rows().nth(sy));
            if let Some(src) = src {
                row.copy_from_slice(src);
            }
        }
        let rows = Glyph::from_pixels(glyph.width(), height, glyph.format(), pixels)?;
        if rows.width() < width {
            rows.fit(width, cells)
        } else {
            Some(rows.with_cells(cells))
        }
    }
}

impl Face for DeferredFace {
    fn cell(&self) -> Cell {
        self.cell
    }

    fn size_step(&self) -> u32 {
        self.step
    }

    /// Whether the store or the built-in font holds `c`, or the store a
    /// cluster `c` begins: the renderer asks by a cluster's first
    /// character before it draws the cluster.
    /// In a build with the bidi feature U+200D counts as held too: a key
    /// that starts with it is a joined letter's (`joined`), which draws
    /// at least the letter's own glyph.
    fn has_glyph(&self, c: char) -> bool {
        #[cfg(feature = "bidi")]
        if c == '\u{200d}' {
            return true;
        }
        self.generated_has(c)
            || self.builtin.has_glyph(c)
            || lock(&self.generated).begins(self.at(), c)
    }

    /// The built-in font's, so the sprites draw the same ranges before the
    /// generated glyphs arrive and after.
    fn coverage(&self, range: Range) -> RangeCoverage {
        self.builtin.coverage(range)
    }

    fn sprite_policy(&self) -> SpritePolicy {
        self.builtin.sprite_policy()
    }

    /// The store's glyph's cells, else the built-in font's: the glyph
    /// [`Face::draw`] gives `c`, measured without drawing it. A built-in
    /// glyph keeps its cells when it is fitted to the face's cell.
    fn advance(&self, c: char) -> Option<Width> {
        lock(&self.generated)
            .advance(self.at(), c)
            .or_else(|| self.builtin.advance(c))
    }

    fn draw(&self, cluster: &[char], style: Style) -> Option<Glyph> {
        self.draw_in(cluster, style.into())
    }

    fn draw_cells(&self, cluster: &[char], style: Style, cells: u32) -> Option<Glyph> {
        self.draw_across(cluster, style.into(), cells)
    }

    /// Whether the store holds the glyph the helper made for the whole of
    /// `cluster` in `variant`, as it makes each piece of a syllable
    /// (ADR-1203 D3).
    fn holds(&self, cluster: &[char], variant: Variant) -> bool {
        lock(&self.generated).held(self.at(), variant, cluster)
    }

    /// The helper's glyph for a character or a cluster drawn at a double
    /// size, which the helper renders at that size: an outline glyph, a
    /// color glyph, a shaped cluster, a joined letter or a syllable's
    /// piece. The store holds no such glyph for a superscript or
    /// subscript, or for a character a bitmap font draws, and the renderer
    /// then doubles the pixels of the glyph at the normal size.
    fn doubled(&self, cluster: &[char], variant: Variant, doubled: Doubled) -> Option<Glyph> {
        lock(&self.generated).draw_doubled(self.at(), cluster, (variant, doubled))
    }

    fn last_resort(&self, style: Style) -> Option<Glyph> {
        self.fit(self.builtin.last_resort(style)?, Fit::Natural)
    }

    fn band(&self) -> Band {
        self.band
    }

    /// The frit's `fit=` for `c`, else `c`'s default ([`FritFits`]), which
    /// places a sprite as `DeferredFace::built_in` places a built-in
    /// glyph.
    fn fit(&self, c: char, style: Style) -> Fit {
        self.fits.fit(u32::from(c), style)
    }

    /// For a character the store lacks, and for the last resort, the
    /// built-in font's origin, moved where `DeferredFace::fit` puts the
    /// built-in glyph in the text band (ADR-1202 D1, D4). The store's
    /// glyphs come from the helper, and a longer cluster draws from several
    /// glyphs, so their origin is the default, a smooth glyph over the text
    /// band.
    fn origin(&self, cluster: &[char], style: Style) -> Origin {
        match *cluster {
            [] => self.built_in_origin(cluster, style),
            [c] if lock(&self.generated)
                .draw(self.at(), &[c], style.into())
                .is_none() =>
            {
                self.built_in_origin(cluster, style)
            }
            _ => Origin::default(),
        }
    }

    /// The face's built-in font alone, fitted to its cell as it draws a
    /// character the store lacks, whatever the store holds.
    fn builtins(&self) -> Option<Box<dyn Face + '_>> {
        Some(Box::new(Builtins(self)))
    }

    /// A superscript or subscript cell's glyph (ADR-1202 D11): the one the
    /// helper sent for the cluster in its variant, drawn as it came, small
    /// and placed in the whole cell; else, while it is on its way or when
    /// the frit lacks the character, the built-in font's script glyph,
    /// which also draws the character's normal glyph meanwhile (ADR-1200
    /// D7, D22 step 4). The frit's normal glyph is never made small here,
    /// since only the helper's source draws a frit's script glyph
    /// (ADR-1202 D15).
    ///
    /// A cluster runs ADR-1200 D22's chain within the cell's script
    /// (ADR-1202 D11): its own glyph in the script, else its NFC form's,
    /// else its base's with each mark's laid over it, each from the store
    /// in the script, and the built-in font's script glyph only for a part
    /// the store lacks or that is still on its way.
    fn script(&self, cluster: &[char], variant: Variant) -> ScriptFrom {
        if variant.script == Script::Baseline {
            return ScriptFrom::Normal;
        }
        let made = match cluster {
            [_] => lock(&self.generated).draw(self.at(), cluster, variant),
            _ => self.draw_in(cluster, variant),
        };
        match made {
            Some(glyph) => ScriptFrom::Made(glyph),
            None => ScriptFrom::Builtins,
        }
    }

    /// The built-in font's glyph for a single character, in place of the
    /// font set's own that would draw as the last step of the fallback
    /// (ADR-1302 D14, ADR-1200 D7): for a character whose Emoji_Presentation
    /// is No, which takes one cell, as ❤ does, its text glyph before a
    /// color glyph in one cell; and for any character a built-in glyph no
    /// wider than `width`, before a squeeze. A cluster of several
    /// characters takes none.
    fn fallback(&self, cluster: &[char], style: Style, width: u32, color: bool) -> Option<Glyph> {
        let &[c] = cluster else {
            return None;
        };
        if !self.builtin.has_glyph(c) {
            return None;
        }
        let glyph = self.built_in(c, style)?;
        let text = color && presents_as_text(c);
        (glyph.format() == Format::Mask && (text || glyph.width() <= width)).then_some(glyph)
    }

    /// The lines the helper's strikes at the cell report, once the helper
    /// has answered there: an outline first source's own, measured from
    /// the font's `post` and `OS/2` tables, and a bitmap first source's
    /// the lines for the cell's height. The helper moves a font's line
    /// that would pass the cell inside it, and the set reader refuses a
    /// strike whose line passes its cell, so a line held here always lies
    /// in the cell's rows. The store keeps these lines after a full store
    /// evicts every glyph at the cell, so the underline stays on the
    /// font's row while the built-in font draws the cell's text. Before
    /// the helper's first answer at the cell: the built-in font's lines in
    /// its own cell, and in another the lines for the cell's height. Line
    /// spacing moves the built-in font's lines down with its text band;
    /// the helper's strikes report them moved already.
    ///
    /// References:
    /// - ADR-1302 D13: line spacing adds rows to the cell and moves the
    ///   text band, and the lines with it, down.
    fn decorations(&self) -> Decorations {
        if let Some(lines) = lock(&self.generated).decorations(self.at(), Script::Baseline) {
            return lines;
        }
        let text = self.text();
        let lines = if self.builtin.cell() == text {
            self.builtin.decorations()
        } else {
            Decorations::for_height(text.height)
        };
        Decorations {
            underline: lines.underline.saturating_add(self.band.above),
            strike: lines.strike.saturating_add(self.band.above),
            ..lines
        }
    }

    /// A superscript or subscript cell's lines: the lines the helper's
    /// strike of that script reports, once one is held at the cell. While
    /// that strike is on its way, vtium maps the cell's normal lines to
    /// the small glyph's rows, taking the text band as their own box
    /// ([`vtium_font::script::lines::of_face`]), and the strike's lines
    /// replace them when it arrives. Before the helper's first answer at
    /// the cell, the built-in font's own script lines in its own cell,
    /// moved down with its text band, as its glyphs are drawn then.
    ///
    /// References:
    /// - ADR-1202 D8: a superscript or subscript cell takes the lines its
    ///   own strike reports.
    /// - ADR-1202 D4: how a cell's normal lines map to the small glyph's
    ///   rows.
    fn script_decorations(&self, script: Script) -> Decorations {
        if script == Script::Baseline {
            return self.decorations();
        }
        let at = self.at();
        let held = {
            let store = lock(&self.generated);
            match store.decorations(at, script) {
                Some(lines) => return lines,
                None => store.answered(at) || store.holds(at),
            }
        };
        if !held && self.builtin.cell() == self.text() {
            let lines = self.builtin.script_decorations(script);
            return Decorations {
                underline: lines.underline.saturating_add(self.band.above),
                strike: lines.strike.saturating_add(self.band.above),
                overline: lines.overline.saturating_add(self.band.above),
                ..lines
            };
        }
        vtium_font::script::lines::of_face(self, script)
    }
}

/// A [`DeferredFace`]'s built-in font alone, in the face's cell: what the
/// console draws its notices and focus mark with (ADR-1401 D5, D7), so a
/// notice draws in one font on one baseline whatever the helper sent for
/// the characters the terminal shows. It draws a cluster as its first
/// character, and its lines are the built-in font's as the face places
/// them.
struct Builtins<'a>(&'a DeferredFace);

impl Face for Builtins<'_> {
    fn cell(&self) -> Cell {
        self.0.cell
    }

    fn size_step(&self) -> u32 {
        self.0.step
    }

    fn has_glyph(&self, c: char) -> bool {
        self.0.builtin.has_glyph(c)
    }

    fn coverage(&self, range: Range) -> RangeCoverage {
        self.0.builtin.coverage(range)
    }

    fn sprite_policy(&self) -> SpritePolicy {
        self.0.builtin.sprite_policy()
    }

    fn advance(&self, c: char) -> Option<Width> {
        self.0.builtin.advance(c)
    }

    fn draw(&self, cluster: &[char], style: Style) -> Option<Glyph> {
        self.0.built_in(*cluster.first()?, style)
    }

    fn last_resort(&self, style: Style) -> Option<Glyph> {
        self.0.last_resort(style)
    }

    fn band(&self) -> Band {
        self.0.band
    }

    fn fit(&self, c: char, style: Style) -> Fit {
        self.0.fits.fit(u32::from(c), style)
    }

    /// The built-in font's origin, as it draws the cluster's first
    /// character, so the placeholder for a superscript or subscript glyph
    /// on its way is made small as the built-in font's own (ADR-1202 D4,
    /// D11).
    fn origin(&self, cluster: &[char], style: Style) -> Origin {
        self.0.built_in_origin(cluster, style)
    }

    /// The built-in font's strike, so its superscripts and subscripts come
    /// from a smaller multiple of it as its own face's do (ADR-1202 D3).
    fn strike(&self) -> Option<(Cell, u32)> {
        self.0.builtin.strike()
    }

    fn draw_multiple(&self, cluster: &[char], style: Style, multiple: u32) -> Option<Glyph> {
        self.0.builtin.draw_multiple(cluster, style, multiple)
    }
}

/// Whether the single character `c` presents as text and takes one cell,
/// so that the built-in font's text glyph comes before a color glyph drawn
/// in one cell (ADR-1302 D14, step 2).
///
/// ADR-1302 D14 and the glyph helper read the character's
/// Emoji_Presentation, which must be No, and its width, which must be one
/// cell. The console reads only the width. vtium-term gives two cells to
/// every character whose Emoji_Presentation is Yes, so a character of one
/// cell always has Emoji_Presentation No, and the two rules give the same
/// answer for every character that takes a cell. The console reads the
/// width because it already carries vtium-term's width table. The helper's
/// table of Emoji_Presentation lives in vtium-config, and linking that
/// crate would bring the whole glyph helper into the console. The test
/// `presents_as_text_agrees_with_the_helper` checks every character, at
/// the Unicode version each crate carries.
pub(super) fn presents_as_text(c: char) -> bool {
    vtium_term::cluster_width(&[c]) == 1
}
