//! The rasteriser, which runs in the parser's child on font bytes no one
//! has checked: the face a request names, the bound on the size of one
//! glyph, the font's metrics at a cell's height, the cell's width, the
//! size, baseline and decoration rows a face takes in a cell, and
//! `rasterise`, which draws each glyph and cluster a request asks for at
//! each of its cells. A panic here ends the child, which fails the source
//! and nothing else.
//!
//! References:
//! - ADR-1200 D14: the child that reads the fonts.
//! - ADR-1200 D17: the size a cell is drawn at, and the W rule for its
//!   width.
//! - ADR-1311 D1: the zero's rule for a proportional face's width.
//! - ADR-1302 D3: the baseline.

use swash::scale::image::{Content, Image};
use swash::scale::{Render, Source};
#[cfg(doc)]
use swash::zeno::Mask;
use swash::zeno::{Bounds, Fill, Placement};

use super::{
    Hinting, InkBox, LICENSE_MAX, Outline, OutlineRequest, Placed, REACH_CELLS, SET_CHUNK_BYTES,
    Script, Strike, Style, strike,
};

pub(super) mod drawer;
mod place;
pub(super) mod synth;

pub(crate) use drawer::Drawer;
use place::{ARROW, FULL_BLOCK, Measures, Placing, block, block_fit, place, separator_box};
pub(crate) use place::{Cell, cells, place_drawn};

/// The most pixels across or down that vtium-config rasterises one
/// glyph at: twice the largest cell side, so a glyph two cells wide in
/// the largest cell still draws.
pub(crate) const GLYPH_SIDE_MAX: u32 = 2 * vtium_font::CELL_SIDE_MAX;

/// [`GLYPH_SIDE_MAX`] as an error message writes it.
const GLYPH_SIDE_TEXT: &str = "4,096";
const _: () = assert!(GLYPH_SIDE_MAX == 4096);

/// The whole pixels that a glyph whose points lie within `b` covers, as
/// zeno sizes the mask it fills: its left edge, its top edge above the
/// baseline, and its width and height. `None` when either side is
/// longer than [`GLYPH_SIDE_MAX`], or when an edge is not a number or
/// does not fit an `i32`, and the caller then draws the glyph as empty.
///
/// A font can pass the font check and still scale a glyph to tens of
/// thousands of pixels. One font unit becomes the cell's height less
/// half a pixel, divided by the font's ascent plus its descent in font
/// units, so a font whose ascent and descent span one unit draws each
/// unit almost a cell high. zeno computes a mask's size as a `u32`
/// product that overflows past 4 GB, and turns each point into 24.8
/// fixed point with a conversion that is undefined behavior past
/// 8,388,608 pixels. Every call that rasterises in vtium-config passes
/// the glyph's box through this first, so no glyph mask is larger than
/// 4,096 × 4,096 pixels and every point zeno converts stays in range.
pub(crate) fn glyph_box(b: Bounds) -> Option<Placement> {
    let edge = |v: f32| -> Option<i64> {
        let v = f64::from(v);
        (v.is_finite() && v >= f64::from(i32::MIN) && v <= f64::from(i32::MAX)).then_some(v as i64)
    };
    let side = |lo: f32, hi: f32| -> Option<(i32, i32, u32)> {
        let (lo, hi) = (edge(lo.floor())?, edge(hi.ceil())?);
        let length = u32::try_from(hi.checked_sub(lo)?).ok()?;
        (length <= GLYPH_SIDE_MAX).then_some((
            i32::try_from(lo).ok()?,
            i32::try_from(hi).ok()?,
            length,
        ))
    };
    let (left, _, width) = side(b.min.x, b.max.x)?;
    let (_, top, height) = side(b.min.y, b.max.y)?;
    Some(Placement {
        left,
        top,
        width,
        height,
    })
}

/// Whether zeno may fill `path`: the box [`glyph_box`] gives for the
/// pixels zeno would size its mask from, with the nonzero fill that
/// [`Mask`] and swash's `Render` use when no style is set.
fn fits(path: impl swash::zeno::PathData) -> bool {
    glyph_box(swash::zeno::bounds(path, Fill::NonZero, None)).is_some()
}

/// A glyph drawn as nothing: no pixels and a box of no size, as a
/// space draws. A glyph past [`GLYPH_SIDE_MAX`] draws as this.
fn nothing(source: Source, content: Content) -> Image {
    Image {
        source,
        content,
        placement: Placement::default(),
        data: Vec::new(),
    }
}

#[cfg(test)]
thread_local! {
    /// How many color glyphs [`Drawer::draw_transformed`] has drawn on
    /// this thread, which a test counts.
    pub(crate) static COLOR_DRAWS: core::cell::Cell<u32> = const { core::cell::Cell::new(0) };
}

/// Counts a color glyph drawn, for a test.
fn drew_color() {
    #[cfg(test)]
    COLOR_DRAWS.with(|n| n.set(n.get().saturating_add(1)));
}
use swash::{FontRef, StringId};

/// The face `family` names in `data`, its Regular face first, or its
/// first face for an empty family; with the family its name table
/// gives, English first, and its index in a collection. The face is
/// chosen by [`crate::names::choose`] over [`crate::names::faces`],
/// the reader and the test the search among installed fonts uses, so a
/// face the search finds is a face this takes (ADR-1500 D8).
fn face<'a>(data: &'a [u8], family: &str) -> Result<(FontRef<'a>, String, u32), String> {
    let fonts = crate::names::swash_fonts(data)?;
    if fonts.is_empty() {
        return Err("the font holds no face".to_owned());
    }
    let faces = crate::names::faces(data).unwrap_or_default();
    let named = |f: &crate::names::Face| f.families.first().cloned().unwrap_or_default();
    let (index, name) = if family.is_empty() {
        let first = faces.iter().find(|f| f.index == 0);
        (0, first.map(named).unwrap_or_default())
    } else {
        let found = crate::names::choose(&faces, family).ok_or_else(|| {
            let other = faces.first().map(named).unwrap_or_default();
            format!("the font is of family {other}, not {family}")
        })?;
        (found.index, named(found))
    };
    let font = fonts
        .get(index as usize)
        .ok_or("the font holds no face at its own index")?;
    Ok((font, name, index))
}

/// The pixels of `image` from row `y`, column `x` of its own: one byte
/// a pixel for a mask, four premultiplied for color.
pub(crate) fn pixel(image: &Image, x: u32, y: u32, color: bool) -> [u8; 4] {
    let w = image.placement.width as usize;
    let (x, y) = (x as usize, y as usize);
    if color {
        let at = (y * w + x) * 4;
        match image.data.get(at..at + 4) {
            Some(&[r, g, b, a]) => [r.min(a), g.min(a), b.min(a), a],
            _ => [0; 4],
        }
    } else {
        let a = image.data.get(y * w + x).copied().unwrap_or(0);
        [a; 4]
    }
}

/// Copies `image` into a `bw` by `bh` box at `left`, `top` of the box,
/// cut at its edges.
fn copy(image: &Image, color: bool, bw: u32, bh: u32, left: i32, top: i32) -> Vec<u8> {
    let bpp = if color { 4 } else { 1 };
    let mut out = vec![0u8; (bw * bh) as usize * bpp];
    for y in 0..image.placement.height {
        let ty = top + y as i32;
        if ty < 0 || ty >= bh as i32 {
            continue;
        }
        for x in 0..image.placement.width {
            let tx = left + x as i32;
            if tx < 0 || tx >= bw as i32 {
                continue;
            }
            let at = (ty as usize * bw as usize + tx as usize) * bpp;
            let p = pixel(image, x, y, color);
            if let (Some(dst), Some(src)) = (out.get_mut(at..at + bpp), p.get(..bpp)) {
                dst.copy_from_slice(src);
            }
        }
    }
    out
}

/// The color a COLR layer takes when it names the text's color, which
/// a set cannot know: swash's own default, a mid grey.
pub(crate) const FOREGROUND: [u8; 4] = [128, 128, 128, 255];

/// `t / 255` rounded, for `t` up to 255 * 255.
pub(crate) fn div255(t: u32) -> u32 {
    (t + 127) / 255
}

/// The font's metrics, refused when they give no size to draw at.
fn metrics(font: FontRef<'_>) -> Result<swash::Metrics, String> {
    let metrics = font.metrics(&[]);
    let span = metrics.ascent + metrics.descent.abs();
    if metrics.units_per_em == 0 || span <= 0.0 {
        return Err("the font gives no ascent, descent or units per em".to_owned());
    }
    Ok(metrics)
}

/// The size a face is drawn at in a cell `h` pixels high, in pixels to
/// the em: its ascent and descent span the height less half a pixel,
/// the size a FreeType request for a cell half a pixel under the
/// height gives.
fn ppem(metrics: &swash::Metrics, h: u32) -> f32 {
    let span = metrics.ascent + metrics.descent.abs();
    (h as f32 - 0.5) * f32::from(metrics.units_per_em) / span
}

/// The W rule (ADR-1200 D17): the cell's width is the wider of `W`'s
/// advance, rounded, and the columns its ink covers at `ppem`; a face
/// with no `W` takes `M`'s, then `0`'s, and a face with none of them
/// half the height `h`, so the width never comes from the face's
/// missing-glyph box. The ink is measured on the outline as it is, not
/// hinted: light hinting, the default, moves only rows in a TrueType
/// font, so the outline's width across is the width it draws. DejaVu
/// Sans Mono's `W` at 16 pixels spans 8.02 pixels, 9 columns, where
/// full hinting snaps it to 8. A glyph with no outline, a color or bitmap
/// one, is measured as it is drawn.
///
/// An outline past the glyph bound draws as nothing, so a cell measured
/// without it would hold only empty glyphs, each as large as the cell.
/// The face then gives no width, and the source fails as a whole.
fn w_width(drawer: &mut Drawer<'_>, ppem: f32, h: u32) -> Result<u32, String> {
    let font = drawer.font;
    let (charmap, advances) = (font.charmap(), font.glyph_metrics(&[]).scale(ppem));
    let Some((c, g)) = ['W', 'M', '0']
        .into_iter()
        .map(|c| (c, charmap.map(c)))
        .find(|&(_, g)| g != 0)
    else {
        return Ok(h.div_ceil(2).clamp(1, vtium_font::CELL_SIDE_MAX));
    };
    let mut scaler = drawer.context.builder(font).size(ppem).build();
    // swash's Render rasterises with zeno inside swash, so the glyph
    // bound is checked on the same outline first
    bounded(&mut scaler, c, g, h)?;
    let ink = Render::new(&[Source::Outline])
        .render(&mut scaler, g)
        .or_else(|| drawer.draw(g, ppem, (u32::MAX, u32::MAX)))
        .map_or(0, |i| i.placement.width);
    // vtium rounds the advance once, from a float, where FreeType's
    // advance is already rounded in 26.6 fixed point. They can differ
    // when the fraction is near a half, as DejaVu Sans Mono's W at 15
    // pixels advances 7.4995, which vtium rounds to 7 and FreeType to 8.
    // That changes the cell only for a font whose W ink is narrower
    // than its advance. DejaVu's covers 8 columns either way.
    let width = (advances.advance_width(g).round() as u32).max(ink);
    Ok(width.clamp(1, vtium_font::CELL_SIDE_MAX))
}

/// Whether a face is proportional: it does not mark itself fixed-pitch,
/// and its printable ASCII, U+0021 to U+007E, does not all advance by the
/// same width. A face that lacks any of those characters does not advance
/// them all alike, so a script or symbol font that maps only digits or
/// marks, often of one width, counts as proportional too. vtium-config's
/// description of a font calls a face monospaced exactly when this is
/// false, and the cell's width takes the zero's rule exactly when it is
/// true, so the two never disagree about a face.
///
/// References:
/// - ADR-1311 D1: which face draws in the zero's cell.
/// - ADR-1205 D3: the Fonts tab sorts fonts into monospaced and not.
pub(crate) fn proportional(font: FontRef<'_>) -> bool {
    if font.metrics(&[]).is_monospace {
        return false;
    }
    let charmap = font.charmap();
    let advances = font.glyph_metrics(&[]);
    let width = |g: u16| advances.advance_width(g).to_bits();
    let ascii: Vec<u16> = (0x21u32..0x7f).map(|c| charmap.map(c)).collect();
    let even = match ascii.first() {
        Some(&first) if ascii.iter().all(|&g| g != 0) => {
            ascii.iter().all(|&g| width(g) == width(first))
        }
        _ => false,
    };
    !even
}

/// The zero's rule: a proportional face's cell is as wide as its digit
/// zero's advance at `ppem`, rounded, and a face with no zero takes half
/// the height `h`, as the W rule does for a face with none of its
/// letters. The zero's ink does not count, because ink past the advance
/// is overhang, which draws into the neighbours as any wider glyph's
/// does. Most text fonts advance their digits alike, so a column of
/// numbers keeps each digit in its cell, and the cell is the font's usual
/// character width, the width CSS calls `ch`. A zero whose outline
/// passes the glyph bound fails the face, as the W rule fails a face
/// whose W does.
///
/// References:
/// - ADR-1311 D1: the zero's cell, and the overhang of wider glyphs.
fn zero_width(drawer: &mut Drawer<'_>, ppem: f32, h: u32) -> Result<u32, String> {
    let font = drawer.font;
    let g = font.charmap().map('0');
    if g == 0 {
        return Ok(h.div_ceil(2).clamp(1, vtium_font::CELL_SIDE_MAX));
    }
    let mut scaler = drawer.context.builder(font).size(ppem).build();
    bounded(&mut scaler, '0', g, h)?;
    let advance = font.glyph_metrics(&[]).scale(ppem).advance_width(g);
    Ok((advance.round() as u32).clamp(1, vtium_font::CELL_SIDE_MAX))
}

/// The width a face's own cell takes at `ppem` in a cell `h` pixels
/// high: the zero's rule for a proportional face's cell, else the W rule.
fn own_width(drawer: &mut Drawer<'_>, zero: bool, ppem: f32, h: u32) -> Result<u32, String> {
    if zero {
        zero_width(drawer, ppem, h)
    } else {
        w_width(drawer, ppem, h)
    }
}

/// Refuses a face whose `c`, glyph `g`, has an outline past the glyph
/// bound at the scaler's size in a cell `h` pixels high. Such an outline
/// draws as nothing, and so would the face's other letters, so a cell
/// measured from it would hold only empty glyphs.
fn bounded(scaler: &mut swash::scale::Scaler<'_>, c: char, g: u16, h: u32) -> Result<(), String> {
    if scaler
        .scale_outline(g)
        .is_some_and(|outline| !fits(outline.path()))
    {
        return Err(format!(
            "its {c} draws wider or taller than {GLYPH_SIDE_TEXT} pixels in a character cell {h} pixels high, so vtium cannot size a character cell from this font"
        ));
    }
    Ok(())
}

/// The width of an outline font's own cell `height` pixels high, over
/// each of `faces`, each a font's bytes and the family to take from it.
/// When the first face is proportional, each face's width is its
/// zero's, else its W's, and the widest of them is the cell's, so a bold
/// face wider than the regular one still fits the cell. A face that
/// cannot be read fails the whole answer, since a cell taken without it
/// could be too narrow for its glyphs.
///
/// References:
/// - ADR-1200 D17: the W rule, and the bold face joining it.
/// - ADR-1311 D1: the zero's rule for a proportional face.
pub fn cell_width(faces: &[(&[u8], &str)], height: u32) -> Result<u32, String> {
    if !(1..=vtium_font::CELL_SIDE_MAX).contains(&height) {
        return Err(format!(
            "a cell {height} pixels high, more than {}",
            vtium_font::CELL_SIDE_MAX
        ));
    }
    let mut widest = None;
    let mut zero = None;
    for &(data, family) in faces {
        let (font, _, index) = face(data, family)?;
        let ppem = ppem(&metrics(font)?, height);
        // the first face decides the rule for every face, so a bold face
        // that measures otherwise still takes the regular face's rule
        let zero = *zero.get_or_insert_with(|| proportional(font));
        // the W rule measures the unhinted outline whatever `hinting=`
        // says (ADR-1200 D1, D17); only a color W is drawn, unhinted
        let mut drawer = Drawer::new(font, index, Hinting::default());
        let width = own_width(&mut drawer, zero, ppem, height)?;
        widest = Some(widest.map_or(width, |w: u32| w.max(width)));
    }
    widest.ok_or_else(|| "no face to take the cell from".to_owned())
}

/// The baseline of a face in a cell `h` pixels high, drawn at `ppem`
/// (ADR-1302 D3): its ascent below the cell's top, rounded up, raised by
/// the whole pixels that the lowest ink of the face's printable ASCII,
/// U+0021 to U+007E, hinted as it is drawn, passes the cell's bottom
/// edge, so the underscore and the descenders end in the cell's bottom
/// rows. Every glyph of the face is drawn on it, whatever a request
/// holds. A face with no printable ASCII, or only color glyphs there,
/// keeps its ascent.
fn baseline_at(drawer: &mut Drawer<'_>, metrics: &swash::Metrics, ppem: f32, h: u32) -> u32 {
    let scale = ppem / f32::from(metrics.units_per_em);
    let base = ((metrics.ascent * scale).ceil() as u32).min(h);
    let charmap = drawer.font.charmap();
    let lowest = (0x21u32..=0x7e)
        .filter_map(char::from_u32)
        .map(|c| charmap.map(c))
        .filter(|&g| g != 0)
        .filter_map(|g| drawer.draw(g, ppem, (u32::MAX, u32::MAX)))
        .filter(|i| i.content != Content::Color && i.placement.height > 0)
        // the image's box: swash keeps no row in it whose coverage
        // rounds to 0, so its bottom is the ink's; an underscore
        // dipping 0.0005 of a pixel into a row raises nothing
        // (tests/outline.rs, the_lowest_ink_is_measured_on_the_pixels)
        .map(|i| i64::from(base) - i64::from(i.placement.top) + i64::from(i.placement.height))
        .max();
    match lowest {
        Some(bottom) if bottom > i64::from(h) => {
            base.saturating_sub(u32::try_from(bottom - i64::from(h)).unwrap_or(u32::MAX))
        }
        _ => base,
    }
}

/// The size, in pixels to the em, at which the face `family` of `font`
/// draws in a cell `height` pixels high when nothing else sizes it: its
/// ascent and descent span the height less half a pixel. A frit's first
/// outline source draws at it, and the sources after it draw at the
/// first source's (ADR-1200 D17).
pub fn size(font: &[u8], family: &str, height: u32) -> Result<f32, String> {
    let (font, _, _) = face(font, family)?;
    Ok(ppem(&metrics(font)?, height))
}

/// The rows the face `family` of `font` spans above and below its
/// baseline at `size` pixels to the em, or at its own size for a cell
/// `height` pixels high ([`size`]) with none: its ascent, rounded up as
/// the baseline is, and its descent, rounded to the nearest row. They
/// are its own box (ADR-1202 D1).
pub fn own_box(
    font: &[u8],
    family: &str,
    height: u32,
    size: Option<f32>,
) -> Result<(u32, u32), String> {
    let (font, _, _) = face(font, family)?;
    let metrics = metrics(font)?;
    let at = size.unwrap_or_else(|| ppem(&metrics, height));
    let scale = at / f32::from(metrics.units_per_em);
    let above = (metrics.ascent * scale).ceil().max(0.0) as u32;
    let below = (metrics.descent.abs() * scale).round().max(0.0) as u32;
    Ok((above, below))
}

/// The baseline of the face `family` of `font` in a cell `height`
/// pixels high, drawn at `size` pixels to the em, or at its own
/// ([`size`]) with none, its glyphs hinted as `hinting` says, as
/// [`rasterise`] draws it (ADR-1302 D3).
pub fn baseline(
    font: &[u8],
    family: &str,
    height: u32,
    size: Option<f32>,
    hinting: Hinting,
) -> Result<u32, String> {
    if !(1..=vtium_font::CELL_SIDE_MAX).contains(&height) {
        return Err(format!(
            "a cell {height} pixels high, more than {}",
            vtium_font::CELL_SIDE_MAX
        ));
    }
    let (font, _, index) = face(font, family)?;
    let metrics = metrics(font)?;
    let mut drawer = Drawer::new(font, index, hinting);
    let at = size.unwrap_or_else(|| ppem(&metrics, height));
    Ok(baseline_at(&mut drawer, &metrics, at, height))
}

/// Where the underline and strike-through go in a cell `height` pixels
/// high whose baseline is row `baseline`, from the face `family` of
/// `font` drawn at `size` pixels to the em, or at its own size for the
/// cell ([`size`]) with none (ADR-1302 D3, ADR-1200 D2). A superscript
/// or subscript strike's lines are measured this way at the script
/// size, from the script baseline (ADR-1202 D8). The underline's
/// thickness comes from the `post` table when the font has one and it
/// gives a thickness that rounds above 0, else a fourteenth of the
/// cell's height scaled to `size`. Its centre is below the baseline by `post`'s position less
/// half its thickness, divided as integers, as FreeType's
/// `underline_position` gives it, where that is not 0, else a thickness
/// and a half above the bottom: the cell's at the font's own size, and
/// the row under the font's descent below the baseline at another size.
/// The strike-through's top and thickness come from the `OS/2` table's
/// strikeout, above the baseline, when its size is above 0. Else it is
/// as thick as the underline and centred on half the x-height, which is
/// `OS/2`'s `sxHeight`, else the `x` glyph's height, else half the
/// baseline. Each line is at least a row thick, at most a quarter of
/// the cell, and inside it. The overline lies on row 0. The `x` glyph
/// is hinted as `hinting` says.
pub fn decorations(
    font: &[u8],
    family: &str,
    (height, baseline): (u32, u32),
    size: Option<f32>,
    hinting: Hinting,
) -> Result<vtium_font::Decorations, String> {
    let (font, _, index) = face(font, family)?;
    let m = metrics(font)?;
    let at = size.unwrap_or_else(|| ppem(&m, height));
    let scale = f64::from(at) / f64::from(m.units_per_em);
    let base = f64::from(baseline);
    let h = f64::from(height.max(1));
    // the row under the glyphs' descent at a size not the cell's own
    let bottom = match size {
        None => h,
        Some(_) => (base + (f64::from(m.descent.abs()) * scale).round()).min(h),
    };
    let max_thick = (height / 4).max(1);
    // post: underlinePosition, the stroke's top, at byte 8 and
    // underlineThickness at 10. swash's stroke_size is OS/2's
    // strikeout size when there is no post, so post is read here
    let field = |table: &[u8; 4], at: usize| {
        font.table(swash::tag_from_bytes(table))
            .and_then(|t| t.get(at..at + 2))
            .and_then(|b| b.first_chunk::<2>())
            .map(|&b| f64::from(i16::from_be_bytes(b)))
    };
    let (position, size) = (field(b"post", 8), field(b"post", 10));
    let mut thick = (size.unwrap_or(0.0) * scale).round();
    if thick <= 0.0 {
        // a fourteenth of the height the font's own size spans at `at`
        let tall = h * f64::from(at) / f64::from(ppem(&m, height));
        thick = (tall / 14.0).floor().max(1.0);
    }
    // the stroke's centre is FreeType's underline_position whenever it
    // is not 0: post's underlinePosition less half its
    // underlineThickness, divided as integers; a font with no post
    // table gives 0
    let freetype = position.map(|p| p as i32 - size.unwrap_or(0.0) as i32 / 2);
    let centre = match freetype.filter(|&p| p != 0) {
        Some(p) => base - f64::from(p) * scale,
        None => bottom - thick / 2.0 - thick,
    };
    let ul_thick = (thick as u32).clamp(1, max_thick);
    let ul_pos = ((centre - thick / 2.0).round().max(0.0) as u32).min(height - ul_thick);
    // OS/2: yStrikeoutSize at byte 26, yStrikeoutPosition at 28, and
    // from version 2 sxHeight at 86
    let field = |at: usize| field(b"OS/2", at);
    let version = field(0).unwrap_or(0.0);
    let (strike_top, strike_thick) = match (field(26), field(28)) {
        (Some(size), Some(position)) if size > 0.0 => {
            let t = ((size * scale).round() as u32).clamp(1, max_thick);
            (base - position * scale, t)
        }
        _ => {
            let mut xh = field(86)
                .filter(|&x| version >= 2.0 && x > 0.0)
                .map(|x| x * scale);
            if xh.is_none() {
                // the x glyph's top above the baseline, hinted
                let mut drawer = Drawer::new(font, index, hinting);
                let g = font.charmap().map('x');
                xh = (g != 0)
                    .then(|| drawer.draw(g, at, (u32::MAX, u32::MAX)))
                    .flatten()
                    .map(|i| f64::from(i.placement.top))
                    .filter(|&t| t > 0.0);
            }
            let xh = xh.unwrap_or(base / 2.0);
            (base - xh / 2.0 - f64::from(ul_thick) / 2.0, ul_thick)
        }
    };
    let strike_pos = (strike_top.round().max(0.0) as u32).min(height - strike_thick);
    Ok(vtium_font::Decorations {
        underline: ul_pos,
        underline_thickness: ul_thick,
        strike: strike_pos,
        strike_thickness: strike_thick,
        overline: 0,
    })
}

pub fn rasterise(request: &OutlineRequest) -> Result<Outline, String> {
    // a cluster's glyphs stand where the shaper puts them, which a
    // line of double width would have to move as well
    if request.double_width && !request.clusters.is_empty() {
        return Err("clusters on a line of double width".to_owned());
    }
    let (font, family, index) = face(&request.font, &request.family)?;
    let metrics = metrics(font)?;
    let charmap = font.charmap();
    let wanted = crate::describe::mapped(charmap, |c| request.covers(c));
    let shaped = crate::shaping::shape::shape_all(&request.font, index, font, &request.clusters);
    let widen = if request.double_width { 2.0 } else { 1.0 };
    let mut drawer = Drawer::new(font, index, request.hinting)
        .synthesising(request.synth)
        .widening(widen);
    // the baseline and the cell's width measure the font as it draws
    // itself, whatever style is drawn over it, so every style shares them
    let mut plain = Drawer::new(font, index, request.hinting);
    // a cell the font sets takes the rule `cell_width` takes for it
    let own_zero = request.cells.iter().any(|&(w, _)| w == 0) && proportional(font);
    let mut strikes = Vec::new();
    let mut color_left: Vec<u32> = Vec::new();
    for (i, &(want_w, h)) in request.cells.iter().enumerate() {
        let ppem = request
            .sizes
            .get(i)
            .map_or_else(|| ppem(&metrics, h), |&bits| f32::from_bits(bits));
        let baseline = match request.baselines.get(i) {
            Some(&b) => b,
            None => baseline_at(&mut plain, &metrics, ppem, h),
        };
        let advances = font.glyph_metrics(&[]).scale(ppem);
        // the font's ascent and descent at the size drawn, which a
        // Powerline separator maps onto its cell's rows
        let em = ppem / f32::from(metrics.units_per_em);
        let design = (metrics.ascent * em, metrics.descent.abs() * em);
        // the width the font designs its separators in, from its solid
        // right-pointing triangle, which a separator touching one side
        // of its advance is measured against
        let arrow = separator_box(&mut drawer, charmap.map(ARROW), ppem, &advances);
        // the size and the box that block elements and box lines are
        // drawn in, measured only when the request holds one of them
        let blocks = wanted
            .iter()
            .any(|&(c, _)| block(c))
            .then(|| block_fit(&mut drawer, charmap.map(FULL_BLOCK), ppem, design, h))
            .flatten();
        let width = if want_w != 0 {
            want_w
        } else {
            own_width(&mut plain, own_zero, ppem, h)?
        };
        let cell = Cell {
            width,
            height: h,
            baseline,
            ppem,
            reach: request.reach(i),
            script: request.script,
            cluster_width: request.cluster_width,
        };
        let mut glyphs: Vec<Placed> = Vec::new();
        // Each placed glyph, keyed by its glyph id and by how its
        // character is placed, since a font can map characters that
        // are placed differently to one glyph.
        let mut index: Vec<(u16, Placing, u32)> = Vec::new();
        let mut map = Vec::new();
        for &(c, g) in &wanted {
            let how = Placing::of(c);
            let at = match index.iter().find(|&&(id, h, _)| id == g && h == how) {
                Some(&(_, _, i)) => i,
                None => {
                    // a line of double width stretches each outline
                    // sideways, which a color glyph cannot take: the
                    // glyph is left out and named, not drawn
                    if request.double_width && drawer.is_color(g, ppem) {
                        color_left.push(c);
                        continue;
                    }
                    let advance = advances.advance_width(g) * widen;
                    // a fallback source's glyph too big for its cells is
                    // drawn smaller to fit them (ADR-1200 D17), unless it
                    // is a letter of a joining script, which uses the
                    // reach as the first source's letters do (ADR-1306
                    // D12), or of an Indic script, squeezed to its cell
                    // (ADR-1307 D1); `place` keeps those two at full size
                    let fit = request.fit;
                    let at = Measures {
                        advance,
                        design,
                        arrow,
                        blocks,
                    };
                    let Some(placed) = place(&mut drawer, g, how, at, fit, &cell) else {
                        continue;
                    };
                    let i = u32::try_from(glyphs.len()).map_err(|_| "too many glyphs")?;
                    glyphs.push(placed);
                    index.push((g, how, i));
                    i
                }
            };
            map.push((c, at));
        }
        let clusters = crate::shaping::shape::draw_all(&mut drawer, &shaped, &cell, &mut glyphs)?;
        strikes.push(Strike {
            width,
            height: h,
            baseline,
            glyphs,
            map,
            clusters,
        });
    }
    color_left.sort_unstable();
    color_left.dedup();
    let color = !color_left.is_empty() || strikes.iter().flat_map(|s| &s.glyphs).any(|g| g.color);
    let mut license = font
        .localized_strings()
        .find_by_id(StringId::License, Some("en"))
        .map(|s| {
            s.to_string()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();
    while license.len() > LICENSE_MAX {
        license.pop();
    }
    Ok(Outline {
        family,
        format: if color { "outline+color" } else { "outline" }.to_owned(),
        license,
        strikes,
        color: color_left,
    })
}
