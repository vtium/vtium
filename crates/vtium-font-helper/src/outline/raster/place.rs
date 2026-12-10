//! The placing of each glyph in its cells: by its font's pen and bearing,
//! squeezed or drawn smaller where it must fit, box lines and block
//! elements scaled to the box the font designs them in, Powerline
//! separators stretched or squeezed onto their cells, the parts of a
//! picture split across cells stretched to fill them, and a color emoji
//! that must draw in one cell fitted to it. The ink past a glyph's cells
//! goes to its ink box, cut at its reach.
//!
//! References:
//! - ADR-1302 D2: a glyph placed by its font.
//! - ADR-1302 D5: a color emoji in one cell.
//! - ADR-1306 D1: the ink box and its reach.

use swash::scale::image::{Content, Image};
use swash::zeno::{Bounds, Transform};

#[cfg(doc)]
use super::OutlineRequest;
use super::drawer::Drawer;
use super::{InkBox, Placed, REACH_CELLS, SET_CHUNK_BYTES, Script, copy};

/// The cell glyphs are placed in, the size they are drawn at, and how
/// far their ink may reach above and below the cell, in pixels
/// ([`OutlineRequest::reaches`]).
pub(crate) struct Cell {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) baseline: u32,
    pub(crate) ppem: f32,
    pub(crate) reach: (u32, u32),
    /// Where the glyphs sit in the cell ([`OutlineRequest::script`]).
    pub(crate) script: Script,
    /// The cells a cluster takes ([`OutlineRequest::cluster_width`]).
    pub(crate) cluster_width: vtium_term::ClusterWidth,
}

/// What [`place`] reads of a glyph's character to choose how it places
/// the glyph: whether the character is a Powerline separator, is
/// stretched to its cells, joins its neighbors, belongs to an Indic
/// script, runs right to left, and takes two cells. A font can map characters that differ in any of
/// these to one glyph, so the helper keeps each placed glyph by its
/// glyph id and by this, and two characters share a placed glyph only
/// when they agree on all of it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Placing {
    separator: bool,
    /// Whether the character is a box line or a block element
    /// ([`block`]).
    block: bool,
    /// Whether the character's fit is `stretch`
    /// ([`OutlineRequest::stretch`]).
    stretch: bool,
    joins: bool,
    indic: bool,
    /// Whether a joining character runs right to left; false for a
    /// character that does not join, since `place` asks only then.
    backward: bool,
    wide: bool,
}

impl Placing {
    /// How `c` is placed, `stretch` when its fit is `stretch`.
    pub(super) fn of(c: u32, stretch: bool) -> Placing {
        let joins = crate::shaping::joins(c);
        Placing {
            separator: separator(c),
            block: block(c),
            stretch,
            joins,
            indic: crate::shaping::indic(c),
            backward: joins && crate::shaping::shape::backward(c),
            wide: crate::shaping::wide(&[c]),
        }
    }
}

/// Glyph `g` of a character that is placed as `how` says, advancing
/// `advance` pixels, placed in `cell`; `None` when the font draws
/// nothing for it. The glyph takes two cells when the terminal gives
/// its character two. A glyph wider than its cells of a character that
/// joins or of an Indic script is squeezed sideways before it is
/// rasterised, by its cells' width over its advance, unrounded, its pen
/// on its cell's left edge, so its advance fills its cells, and it is
/// never drawn smaller. A joining letter no wider than its cells keeps
/// its width, its advance against the edge where it meets the letter
/// read before it: the right edge for a right-to-left script. Any other
/// glyph whose ink would pass its cells is drawn smaller to fit them
/// when `fit`, as a later source's glyph is. A Powerline separator is
/// drawn as [`place_separator`] draws it, a box line or block element
/// as [`place_block`] draws it, and a character whose fit is `stretch`
/// as [`place_stretched`] draws it, whatever the source.
///
/// References:
/// - ADR-1200 D21: a character the terminal gives two cells is drawn across both.
/// - ADR-1302 D2, D11: a joining letter is squeezed to its cells, or kept against the edge where it joins.
/// - ADR-1307 D1: an Indic letter wider than its cells is squeezed to them.
/// - ADR-1200 D17: a later source's glyph is drawn smaller to fit its cells.
pub(super) fn place(
    drawer: &mut Drawer<'_>,
    g: u16,
    how: Placing,
    at: Measures,
    fit: bool,
    cell: &Cell,
) -> Option<Placed> {
    let Measures {
        advance,
        design,
        arrow,
        blocks,
    } = at;
    let wide = how.wide;
    let span = cell.width as f32 * if wide { 2.0 } else { 1.0 };
    if how.separator
        && let Some(placed) =
            place_separator(drawer, g, (advance, design, arrow), cells(wide), cell)
    {
        return Some(placed);
    }
    if how.block
        && let Some(placed) =
            blocks.and_then(|blocks| place_block(drawer, g, (advance, blocks), cells(wide), cell))
    {
        return Some(placed);
    }
    if how.stretch
        && let Some(placed) = place_stretched(drawer, g, (advance, design), cells(wide), cell)
    {
        return Some(placed);
    }
    let joins = how.joins;
    if (joins || how.indic) && advance > span {
        let sx = span / advance;
        return place_drawn(
            &mut |ppem, bounds| drawer.draw_stretched(g, ppem, bounds, sx),
            cells(wide),
            None,
            false,
            cell,
        );
    }
    if joins && advance > 0.0 {
        let dx = if how.backward { span - advance } else { 0.0 };
        return place_drawn(
            &mut |ppem, bounds| drawer.draw_moved(g, ppem, bounds, dx),
            cells(wide),
            None,
            false,
            cell,
        );
    }
    place_drawn(
        &mut |ppem, bounds| drawer.draw(g, ppem, bounds),
        cells(wide),
        Some(advance),
        fit,
        cell,
    )
}

/// What [`place`] measures of the font at the cell's size, besides the
/// glyph itself.
#[derive(Clone, Copy)]
pub(super) struct Measures {
    /// The glyph's advance in pixels, widened on a line of double width.
    pub(super) advance: f32,
    /// The font's ascent and descent in pixels.
    pub(super) design: (f32, f32),
    /// The width the font's separators are designed in
    /// ([`separator_box`]).
    pub(super) arrow: Option<f32>,
    /// Where box lines and block elements are drawn ([`block_fit`]),
    /// measured only when the request asks for one of them.
    pub(super) blocks: Option<BlockFit>,
}

/// Whether `c` is a box line or a block element, U+2500 to U+259F:
/// the box drawing characters, the block elements and the shades. Each
/// is designed to fill or meet the edges of its character cell, so
/// that the cells above, below and beside it join it.
pub(super) fn block(c: u32) -> bool {
    (0x2500..=0x259f).contains(&c)
}

/// U+2588, the full block, whose ink is the box a font designs its box
/// lines and block elements in.
pub(super) const FULL_BLOCK: u32 = 0x2588;

/// The size and the box that a font's box lines and block elements are
/// drawn in, for one cell ([`block_fit`]).
#[derive(Clone, Copy)]
pub(super) struct BlockFit {
    /// The size, in pixels to the em.
    ppem: f32,
    /// The box's left and right edges at that size, in pixels from the
    /// pen; `None` where the font has no full block, and each glyph's
    /// advance is its box across.
    across: Option<(f32, f32)>,
    /// The box's bottom and top at that size, in pixels above the
    /// baseline.
    up: (f32, f32),
    /// How much larger than the text's size `ppem` is.
    scale: f32,
    /// Whether the box was measured on the hinted full block, so the
    /// glyphs are hinted at `ppem` too. Without a hinted full block,
    /// the box is the font's design, and the glyphs are drawn unhinted
    /// so that their edges land where the box says.
    hinted: bool,
}

/// How much larger or smaller than the text's size box lines and block
/// elements may be drawn: from an eighth of it to eight times it. A
/// real font's full block spans about its line, so it draws them close
/// to the text's size. A font whose full block lies far outside this
/// range did not design it to meet the cells around it, and drawing at
/// such a size would hand the hinter an extreme size from the font's
/// own data. [`block_fit`] then leaves the glyphs to be placed as text
/// is placed.
const BLOCK_SCALE: std::ops::RangeInclusive<f32> = 0.125..=8.0;

/// Where box lines and block elements are drawn in a cell `height`
/// pixels high, for a font drawn at `ppem` whose full block is glyph
/// `full`, 0 for none, and whose ascent and descent are `design`, in
/// pixels at `ppem`.
///
/// The box is the full block's ink, which a font draws to meet the
/// cells around it. Fonts draw it from their own vertical metrics:
/// Fira Code's spans its ascent and descent, Cascadia Code's reaches
/// its Windows ascent above its line, and DejaVu Sans Mono's reaches
/// past its line on both sides. A font with no full block has the box
/// from its descent to its ascent.
///
/// The glyphs are drawn at the size at which the box, unhinted, is the
/// cell's height, and hinted at that size, so a line keeps the stroke
/// the hinter fits to whole pixels and the font's stroke width at that
/// size. The box is then measured on the hinted full block, whose edges
/// [`place_block`] maps onto the cell's. A font with no full block, or
/// one whose full block the hinter collapses, keeps the unhinted box,
/// and its glyphs are drawn unhinted, because the hinter would move
/// their edges to whole pixels while the box's edges stay between
/// them, and a line would then stop short of the cell's top or bottom.
///
/// `None` when the box has no height, or when drawing it the cell's
/// height would take a size outside [`BLOCK_SCALE`].
pub(super) fn block_fit(
    drawer: &mut Drawer<'_>,
    full: u16,
    ppem: f32,
    (ascent, descent): (f32, f32),
    height: u32,
) -> Option<BlockFit> {
    let solid = |b: &Bounds| {
        [b.min.x, b.min.y, b.max.x, b.max.y]
            .iter()
            .all(|v| v.is_finite())
            && b.min.x < b.max.x
            && b.min.y < b.max.y
    };
    let mut ink = |at: f32, hinted: bool| {
        (full != 0)
            .then(|| drawer.extent(full, at, hinted))
            .flatten()
            .filter(solid)
    };
    let (bottom, top) = ink(ppem, false).map_or((-descent, ascent), |b| (b.min.y, b.max.y));
    if top <= bottom {
        return None;
    }
    let scale = height as f32 / (top - bottom);
    if !BLOCK_SCALE.contains(&scale) {
        return None;
    }
    let at = ppem * scale;
    let fit = match ink(at, true) {
        Some(b) => BlockFit {
            ppem: at,
            across: Some((b.min.x, b.max.x)),
            up: (b.min.y, b.max.y),
            scale,
            hinted: true,
        },
        None => BlockFit {
            ppem: at,
            across: None,
            up: (bottom * scale, top * scale),
            scale,
            hinted: false,
        },
    };
    Some(fit)
}

/// Glyph `g` of a box line or block element, advancing `advance`
/// pixels at the text's size, drawn as `blocks` says ([`block_fit`])
/// and mapped onto its cells, so that it fills or meets their edges
/// exactly, whatever the font's vertical metrics.
///
/// The full block's box lands on the cells: its top on the cell's top
/// row, its bottom on the bottom row, and its sides on the cells' left
/// and right edges. Every other glyph of the range moves with it, so a
/// full block covers every pixel of its cell, an upper half block the
/// top half, a vertical line runs from the cell's top to its bottom,
/// and a horizontal line meets both sides. A font without a full block
/// has its advance mapped across instead.
///
/// Synthetic italic does not slant these glyphs, and synthetic bold
/// grows their strokes by as much as it grows the text's
/// ([`Drawer::draw_block`]), so the mapping holds in every style.
///
/// Ink past the cells is cut, as for the box lines and blocks that
/// vtium draws itself. Fonts draw box lines past the box so that they
/// overlap their neighbors, as Fira Code's vertical line runs 0.16 em
/// past its full block at each end. Once the box meets the cell's
/// edges, that overlap would only reach into the rows above and below.
///
/// `None` for a color glyph, a superscript or subscript, which keeps
/// the script's size, and a box with no width, which [`place`] then
/// places as any other glyph.
///
/// References:
/// - ADR-1302 D1: vtium's own box lines and blocks stay inside their cells.
/// - ADR-1200 D17: a Powerline separator is mapped onto its cells the same way.
/// - ADR-1302 D4: the synthetic bold and italic drawn over outlines.
pub(super) fn place_block(
    drawer: &mut Drawer<'_>,
    g: u16,
    (advance, blocks): (f32, BlockFit),
    cells: u32,
    cell: &Cell,
) -> Option<Placed> {
    if cell.script != Script::Baseline || drawer.is_color(g, cell.ppem) {
        return None;
    }
    // The drawer widens a line of double width after this transform,
    // so the box is mapped in the drawer's pixels before the widening,
    // onto the cells' width before it too.
    let widen = drawer.widen;
    let (left, right) = blocks
        .across
        .unwrap_or((0.0, advance / widen * blocks.scale));
    let (bottom, top) = blocks.up;
    if left >= right || bottom >= top {
        return None;
    }
    let width = (cell.width * cells) as f32 / widen;
    let (sx, sy) = (width / (right - left), cell.height as f32 / (top - bottom));
    // the box's top lands on the cell's top row, which lies `baseline`
    // pixels above the baseline the outline is drawn on
    let up = cell.baseline as f32 - top * sy;
    let transform = Transform::scale(sx, sy).then_translate(-left * sx, up);
    let (text, hinted) = (cell.ppem, blocks.hinted);
    let mut draw = |_, _| drawer.draw_block(g, blocks.ppem, transform, text, hinted);
    let placed = place_drawn(&mut draw, cells, None, false, cell)?;
    Some(Placed {
        ink: None,
        ..placed
    })
}

/// Whether `c` is a Powerline separator: one of the triangles, half
/// circles, slants and other shapes from U+E0B0 to U+E0D7 that a shell
/// prompt puts between its colored segments. The Powerline icons before
/// them, such as the branch and the padlock, are not separators.
fn separator(c: u32) -> bool {
    (0xe0b0..=0xe0d7).contains(&c)
}

/// U+E0B0, the solid right-pointing triangle that every Powerline font
/// draws. Its flat side lies on the pen and its point on the right side
/// of the box the font designs its separators in.
pub(super) const ARROW: u32 = 0xe0b0;

/// How much of its advance a separator's ink may fall short of a side
/// and still reach that side: a sixteenth. The Nerd Fonts patcher draws
/// its separators about that far past their box, so that they overlap
/// their neighbors, and its pixelated squares (U+E0C4 to U+E0C7) start
/// a thirtieth of the advance inside the pen. A thin divider in the
/// middle of its advance lies far inside both sides.
const SEPARATOR_SLACK: f32 = 1.0 / 16.0;

/// The width, in the drawer's pixels at `ppem` before any widening,
/// that the font designs its separators in: the ink of `arrow`, its
/// glyph for U+E0B0, unhinted and cut to that glyph's pen and advance.
/// Monoid Nerd Font Mono's triangles span their whole advance. Symbols
/// Nerd Font Mono advances a whole em, which is wider than a cell, and
/// draws its separators in a box about 0.65 em wide, against the pen or
/// against the advance. `None` when the font has no such glyph or it
/// has no ink inside its advance, and the separators' advance is then
/// their box.
pub(super) fn separator_box(
    drawer: &mut Drawer<'_>,
    arrow: u16,
    ppem: f32,
    advances: &swash::GlyphMetrics<'_>,
) -> Option<f32> {
    if arrow == 0 {
        return None;
    }
    let advance = advances.advance_width(arrow);
    let (l, r) = drawer.across(arrow, ppem, false)?;
    let (l, r) = (l.max(0.0), r.min(advance));
    (l < r).then_some(r - l)
}

/// Glyph `g` of a Powerline separator, advancing `advance` pixels,
/// stretched or squeezed onto its cells, and never drawn smaller to
/// fit them. A separator meets the colored segment beside it, so a side
/// that its ink reaches has to meet its cell's edge on every row.
///
/// Up and down, the helper maps the box from the font's descent to its
/// ascent (`design`, in pixels at the cell's size) onto the cell's rows.
///
/// Across, the helper looks at each side on its own. Where the ink
/// reaches the side of the box the font designs the separator in, the
/// ink's edge lands on the cell's edge. Where the ink stops short of
/// that side, the box's side lands on the cell's edge, so the font's
/// own spacing stays on that side. A triangle therefore fills its cell
/// from its flat side to its point. A thin divider in the middle of its
/// advance stays a thin bar in the middle of the cell, and a bar against
/// one side keeps its width. The ink reaches a side when the font's own
/// outline passes that side, or stops short of it by no more than
/// [`SEPARATOR_SLACK`] of the advance. The helper decides that on the
/// unhinted outline, since hinting at a small size can move an edge by
/// part of a pixel, and then maps the hinted edge, the one that is
/// drawn.
///
/// The box is the advance, from the pen. Some fonts design their
/// separators narrower than their advance, which `arrow` measures
/// ([`separator_box`]). Symbols Nerd Font Mono advances a whole em and
/// draws U+E0B0 from the pen to about 0.65 em, and U+E0B2 from about
/// 0.35 em to the advance. In such a font, a separator whose ink
/// reaches the pen but not the advance has its box that wide from the
/// pen. One that reaches the advance but not the pen has its box that
/// wide up to the advance.
///
/// The Nerd Fonts patcher draws each separator a little past its box,
/// so that it overlaps its neighbors. The helper cuts the ink to the pen
/// and the advance before it maps it, so the ink past them goes to the
/// glyph's ink box, as any glyph's ink past its cells does. Placed as
/// other glyphs are, such a separator would be centered in its cells,
/// or drawn smaller because its ink passes them, and a column of
/// background would show between it and its segment.
///
/// The pen stays on the cell's left edge. Other glyphs are moved right
/// by half of what their cells' width exceeds their advance, which
/// centers them; a separator's stretch already lines its box up with
/// the cells' edges, so it is not moved.
///
/// `None` for a color glyph and for a font with no advance, box or
/// outline for it, which [`place`] then places as any other glyph.
///
/// References:
/// - ADR-1200 D17: separators from every outline source are mapped
///   onto their cells, side by side, while other glyphs of a later
///   source are drawn smaller to fit.
/// - ADR-1302 D2: the pen rule that centers other glyphs, which a
///   separator does not follow.
/// - ADR-1302 D1: the ink box that takes the ink past the cells.
fn place_separator(
    drawer: &mut Drawer<'_>,
    g: u16,
    (advance, (ascent, descent), arrow): (f32, (f32, f32), Option<f32>),
    cells: u32,
    cell: &Cell,
) -> Option<Placed> {
    let span = ascent + descent;
    if advance <= 0.0 || span <= 0.0 || drawer.is_color(g, cell.ppem) {
        return None;
    }
    // The drawer widens a line of double width after this transform,
    // so the ink and the advance are mapped in the drawer's pixels
    // before the widening, onto the cells' width before it too.
    let widen = drawer.widen;
    let advance = advance / widen;
    let width = (cell.width * cells) as f32 / widen;
    // The ink across, cut to the pen and the advance; ink that lies
    // wholly outside them, or has no width, maps the advance instead.
    // Whether the ink reaches a side is a matter of the font's design,
    // so the helper decides it on the unhinted outline, which hinting
    // at a small size cannot move. Where the ink reaches a side, the
    // hinted outline's edge, the edge that is drawn, meets the cell's.
    let cut = |(l, r): (f32, f32)| Some((l.max(0.0), r.min(advance))).filter(|(l, r)| l < r);
    let design = drawer.across(g, cell.ppem, false).and_then(cut);
    let drawn = drawer.across(g, cell.ppem, true).and_then(cut);
    let mapped = match design.zip(drawn) {
        Some(((dl, dr), (l, r))) => {
            let slack = advance * SEPARATOR_SLACK;
            let narrow = arrow.map_or(advance, |w| w.min(advance));
            // the box the font designs this separator in
            let (b0, b1) = match (dl <= slack, dr >= advance - slack) {
                (true, false) => (0.0, narrow),
                (false, true) => (advance - narrow, advance),
                _ => (0.0, advance),
            };
            // each side lands on the cell's edge where the ink reaches
            // it, and keeps the font's spacing where the ink does not
            let l = if dl <= b0 + slack { l } else { b0 };
            let r = if dr >= b1 - slack { r } else { b1 };
            (l, r)
        }
        None => (0.0, advance),
    };
    // on a tiny cell a hinted edge can cross the box's other side, and
    // the advance is mapped instead
    let (left, right) = if mapped.0 < mapped.1 {
        mapped
    } else {
        (0.0, advance)
    };
    let (sx, sy) = (width / (right - left), cell.height as f32 / span);
    // the box's top lands on the cell's top row, and the outline is
    // placed on the cell's baseline, so the move up is what the
    // baseline lies below the box's top
    let up = cell.baseline as f32 - ascent * sy;
    let transform = Transform::scale(sx, sy).then_translate(-left * sx, up);
    let mut draw = |ppem, fit| drawer.draw_transformed(g, ppem, fit, Some(transform));
    place_drawn(&mut draw, cells, None, false, cell)
}

/// Glyph `g` of a part of a picture split across cells, advancing
/// `advance` pixels, its outline scaled from the font's own box onto its
/// cells before it is rasterised: the advance across, from the pen, and
/// the font's descent to its ascent (`design`, in pixels at the cell's
/// size) down. A font draws the parts of such a picture to meet at the
/// edges of that box, so once the box is the cells, the parts meet at
/// the cells' edges. The pen stays on the cell's left edge, and ink past
/// the box goes to the glyph's ink box, as any glyph's ink past its
/// cells does. The outline stays upright under synthetic italic, as
/// vtium's own box lines do, so the parts still meet.
///
/// `None` for a color glyph, which keeps its size, a superscript or
/// subscript, which keeps the script's size, and a font with no advance
/// or box for it, which [`place`] then places as any other glyph.
///
/// References:
/// - ADR-1209 D5: the box, and an outline scaled before it is
///   rasterised.
/// - ADR-1302 D13: a color glyph is never stretched.
fn place_stretched(
    drawer: &mut Drawer<'_>,
    g: u16,
    (advance, (ascent, descent)): (f32, (f32, f32)),
    cells: u32,
    cell: &Cell,
) -> Option<Placed> {
    let span = ascent + descent;
    if cell.script != Script::Baseline
        || advance <= 0.0
        || span <= 0.0
        || drawer.is_color(g, cell.ppem)
    {
        return None;
    }
    // The drawer widens a line of double width after this transform, so
    // the advance is mapped in the drawer's pixels before the widening,
    // onto the cells' width before it too.
    let widen = drawer.widen;
    let width = (cell.width * cells) as f32 / widen;
    let (sx, sy) = (width / (advance / widen), cell.height as f32 / span);
    // the box's top lands on the cell's top row, and the outline is placed
    // on the cell's baseline, so the move up is what the baseline lies
    // below the box's top
    let up = cell.baseline as f32 - ascent * sy;
    let transform = Transform::scale(sx, sy).then_translate(0.0, up);
    let mut draw = |ppem, _fit| drawer.draw_upright(g, ppem, transform);
    place_drawn(&mut draw, cells, None, false, cell)
}

/// The cells a glyph two cells wide when `wide` spans.
pub(crate) fn cells(wide: bool) -> u32 {
    if wide { 2 } else { 1 }
}

/// What `draw` draws at a size and within a box, placed across `cells`
/// cells of `cell`: 1 or 2 for a character or a cluster, and the cells
/// of all its clusters for a syllable (ADR-1203 D3), which
/// [`super::super::shaping::shape`] then cuts into its pieces. A mask
/// is placed by the font (ADR-1302 D2):
/// its pen starts at the cell's left edge, moved right by half of what
/// its cells' width exceeds its advance rounded to the nearest pixel,
/// rounded down, which is a move left when the advance is wider, and
/// its ink lies at its bearing from the pen; with no advance, as for a
/// ligature shaping places, the pen stays on the left edge. Nothing
/// moves it to keep its ink inside its cells: the ink past them goes
/// to its ink box, cut at its reach (ADR-1306 D1, D2). A color image, and when `fit` a
/// mask whose ink so placed would pass its cells, is fitted instead
/// (ADR-1200 D17, D21): drawn again, smaller, while it is larger than
/// its cells, and centred across them. A fitted mask is drawn smaller
/// until its ink above and below its baseline fits the rows above and
/// below the cell's baseline, so it keeps the baseline; a color image
/// is drawn smaller until it fits the cells' height, and kept on its
/// baseline as far as the row allows.
pub(crate) fn place_drawn(
    draw: &mut dyn FnMut(f32, (u32, u32)) -> Option<Image>,
    cells: u32,
    advance: Option<f32>,
    fit: bool,
    cell: &Cell,
) -> Option<Placed> {
    let h = cell.height;
    let bw = cell.width * cells;
    // a superscript or subscript color glyph fits two thirds of its
    // cells (ADR-1202 D1, D5), as a normal one fits all of them
    let script = cell.script != Script::Baseline;
    let (fw, fh) = if script {
        vtium_font::script::size((bw, h))
    } else {
        (bw, h)
    };
    let mut image = draw(cell.ppem, (fw, fh))?;
    let color = image.content == Content::Color;
    if color && cells == 1 && !script {
        return emoji_in_one_cell(draw, cell);
    }
    let (bw_i, h_i, base) = (bw as i32, h as i32, cell.baseline as i32);
    // where the font places a mask: the advance rounded to the nearest
    // pixel (ADR-1302 D2), and a negative advance counts as none
    let pen = advance.map_or(0, |a| (bw_i - a.max(0.0).round() as i32).div_euclid(2));
    let at = |image: &Image| (pen + image.placement.left, base - image.placement.top);
    let passes = |image: &Image| {
        let (left, top) = at(image);
        let (iw, ih) = (image.placement.width as i32, image.placement.height as i32);
        iw > 0 && ih > 0 && (left < 0 || top < 0 || left + iw > bw_i || top + ih > h_i)
    };
    let fitted = color || (fit && passes(&image));
    // How much smaller a fitted image is drawn so that it fits its
    // cells, 1 or more when it already fits. A color image fits the
    // cells' width and height. A mask fits their width and fits on its
    // baseline: its ink above the baseline fits the rows above it, and
    // its ink below fits the rows below, so it keeps the baseline of
    // the first source's letters. Where the row has no room on a side
    // that the ink needs, the mask fits the height instead.
    let shrink = |image: &Image| {
        let (iw, ih) = (image.placement.width as f32, image.placement.height as f32);
        if color {
            return (fw as f32 / iw).min(fh as f32 / ih);
        }
        let whole = (bw as f32 / iw).min(h as f32 / ih);
        let above = image.placement.top as f32;
        let below = ih - above;
        let room = |ink: f32, rows: i32| {
            if ink > 0.0 {
                rows as f32 / ink
            } else {
                f32::INFINITY
            }
        };
        let (up, down) = (room(above, base), room(below, h_i - base));
        if up > 0.0 && down > 0.0 {
            (bw as f32 / iw).min(up).min(down)
        } else {
            whole
        }
    };
    if fitted {
        // drawn again at the size that fits, a few times at most, since
        // hinting can leave the smaller drawing a pixel over
        let mut ppem = cell.ppem;
        for _ in 0..4 {
            let (iw, ih) = (image.placement.width, image.placement.height);
            if iw == 0 || ih == 0 {
                break;
            }
            let scale = shrink(&image);
            if scale >= 1.0 {
                break;
            }
            ppem *= scale;
            image = draw(ppem, (fw, fh))?;
        }
    }
    let (iw, ih) = (image.placement.width as i32, image.placement.height as i32);
    let (left, top) = if fitted && color && script {
        // placed by vtium-font's script rule, against the cell's top or
        // bottom and centred across (ADR-1202 D1)
        let size = (image.placement.width, image.placement.height);
        let band = vtium_font::spacing::Band::NONE;
        let (x, y) = vtium_font::script::place(cell.script, size, (bw, h), band);
        (x as i32, y as i32)
    } else if fitted {
        let top = (base - image.placement.top).clamp(0, (h_i - ih).max(0));
        ((bw_i - iw) / 2, top)
    } else {
        at(&image)
    };
    let ink = if fitted {
        None
    } else {
        ink_box(&image, cell, bw, (left, top))
    };
    Some(Placed {
        wide: cells == 2,
        color,
        pixels: copy(&image, color, bw, h, left, top),
        ink,
    })
}

/// The tallest cell a frit may state, whose drawing of a color emoji
/// is the one a color emoji in one cell is cut from (ADR-1302 D5).
pub(crate) const LARGEST_CELL: (u32, u32) = (48, 96);

/// A color glyph that must draw in one cell of `cell` (ADR-1302 D5):
/// drawn as large as the tallest cell a frit may state draws it, two
/// cells of [`LARGEST_CELL`], and then cut to the square around its
/// ink and shrunk by nearest neighbour to a square the cell's width
/// and 2 pixels across, centred, by [`vtium_font::Glyph::in_one_cell`].
/// Its 1-pixel edge on each side goes to its ink box.
fn emoji_in_one_cell(
    draw: &mut dyn FnMut(f32, (u32, u32)) -> Option<Image>,
    cell: &Cell,
) -> Option<Placed> {
    let (lw, lh) = LARGEST_CELL;
    let ppem = cell.ppem * lh as f32 / cell.height.max(1) as f32;
    let image = draw(ppem, (lw * 2, lh))?;
    let (iw, ih) = (image.placement.width, image.placement.height);
    let picture = match (iw, ih) {
        (0, _) | (_, 0) => vtium_font::Glyph::rgba(1, 1)?,
        _ => vtium_font::Glyph::from_pixels(
            iw,
            ih,
            vtium_font::Format::Rgba,
            copy(&image, true, iw, ih, 0, 0),
        )?,
    };
    let glyph = picture.in_one_cell((cell.width, cell.height))?;
    let ink = glyph.ink().map(|ink| InkBox {
        left: ink.left(),
        top: ink.top(),
        width: ink.width(),
        height: ink.height(),
        pixels: ink.pixels().to_vec(),
    });
    Some(Placed {
        wide: false,
        color: true,
        pixels: glyph.pixels().to_vec(),
        ink,
    })
}

/// The ink box of a mask placed at `left`, `top` of a glyph `bw`
/// pixels wide in `cell` (ADR-1302 D1, D6, ADR-1306 D1, D3): its ink
/// copied into its reach, [`REACH_CELLS`] cells past its cells on each
/// side and the cell's reach above and below, and cut to the rows and
/// columns that span its cells and its ink; `None` when its ink lies
/// inside its cells, or when the box would pass a set's chunk, where
/// the glyph is cut to its cells.
fn ink_box(image: &Image, cell: &Cell, bw: u32, (left, top): (i32, i32)) -> Option<InkBox> {
    let side = cell.width.checked_mul(REACH_CELLS)?;
    let (up, h) = (cell.reach.0, cell.height);
    let reach_w = bw.checked_add(side.checked_mul(2)?)?;
    let reach_h = h.checked_add(up)?.checked_add(cell.reach.1)?;
    let all = copy(
        image,
        false,
        reach_w,
        reach_h,
        left.checked_add(i32::try_from(side).ok()?)?,
        top.checked_add(i32::try_from(up).ok()?)?,
    );
    let at = |x: u32, y: u32| all.get((y * reach_w + x) as usize).is_some_and(|&p| p != 0);
    let column = |x: u32| (0..reach_h).any(|y| at(x, y));
    let row = |y: u32| (0..reach_w).any(|x| at(x, y));
    let first = (0..reach_w).find(|&x| column(x))?;
    let last = (0..reach_w).rev().find(|&x| column(x))?;
    let highest = (0..reach_h).find(|&y| row(y))?;
    let lowest = (0..reach_h).rev().find(|&y| row(y))?;
    let (from, to) = (first.min(side), (last + 1).max(side + bw));
    let (over, under) = (highest.min(up), (lowest + 1).max(up + h));
    if (from, to, over, under) == (side, side + bw, up, up + h) {
        return None;
    }
    let (width, height) = (to - from, under - over);
    if u64::from(width) * u64::from(height) > u64::from(SET_CHUNK_BYTES) {
        return None;
    }
    let pixels = (over..under)
        .flat_map(|y| {
            let row = (y * reach_w) as usize;
            all.get(row + from as usize..row + to as usize)
                .unwrap_or_default()
                .iter()
                .copied()
        })
        .collect();
    Some(InkBox {
        left: i32::try_from(from).ok()? - i32::try_from(side).ok()?,
        top: i32::try_from(over).ok()? - i32::try_from(up).ok()?,
        width,
        height,
        pixels,
    })
}
