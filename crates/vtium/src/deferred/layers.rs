//! How a cluster drawn from its parts is laid together: a nonspacing mark
//! overstruck on its letter, a spacing mark beside it, and the pieces of a
//! conjunct side by side, each part keeping the ink it carries past its
//! cells.
//!
//! References:
//! - ADR-1200 D22 step 3: a cluster built from its base and its marks.
//! - ADR-1302 D14: a spacing mark stands beside its letter.
//! - ADR-1306 D1: the ink a glyph carries past its cells.

use vtium_font::{Format, Glyph, Narrowing, Width};

#[cfg(doc)]
use super::DeferredFace;
use super::unicode::{is_ignorable, is_mark};

/// Parts of a glyph laid together with the ink each carries past its cells
/// (ADR-1200 D22 step 3, ADR-1306 D1): a canvas over the reach of a glyph
/// `width` by `height` pixels that spans `cells` cells, from `x0`, `y0`
/// relative to the glyph's top left, so that a mark the font sets above
/// the row keeps its ink when the cluster is built from its parts.
pub(super) struct Layers {
    width: u32,
    height: u32,
    cells: Width,
    x0: i64,
    y0: i64,
    stride: usize,
    pixels: Vec<u8>,
}

impl Layers {
    pub(super) fn new(width: u32, height: u32, cells: Width) -> Option<Layers> {
        let cell = i64::from(width.checked_div(cells.cells())?);
        let across = cell.checked_mul(i64::from(vtium_font::REACH_CELLS))?;
        let down = i64::from(height).checked_mul(i64::from(vtium_font::REACH_ROWS))?;
        let stride = i64::from(width).checked_add(across.checked_mul(2)?)?;
        let rows = i64::from(height).checked_add(down.checked_mul(2)?)?;
        Some(Layers {
            width,
            height,
            cells,
            x0: across.checked_neg()?,
            y0: down.checked_neg()?,
            stride: usize::try_from(stride).ok()?,
            pixels: vec![0; usize::try_from(stride.checked_mul(rows)?).ok()?],
        })
    }

    /// `part` laid with its cells' left edge at column `dx`: its ink box
    /// where it has one, else its own pixels; ink past the reach is cut.
    pub(super) fn lay(&mut self, part: &Glyph, dx: i64) {
        let (left, top, w, px) = match part.ink() {
            Some(ink) => (ink.left(), ink.top(), ink.width(), ink.pixels()),
            None => (0, 0, part.width(), part.pixels()),
        };
        let Ok(w) = usize::try_from(w) else { return };
        let x0 = i64::from(left).saturating_add(dx).saturating_sub(self.x0);
        let y0 = i64::from(top).saturating_sub(self.y0);
        for (y, row) in (y0..).zip(px.chunks_exact(w.max(1))) {
            let Ok(y) = usize::try_from(y) else { continue };
            let Some(line) = self
                .pixels
                .get_mut(y.saturating_mul(self.stride)..)
                .and_then(|l| l.get_mut(..self.stride))
            else {
                continue;
            };
            for (x, &p) in (x0..).zip(row) {
                if let Some(at) = usize::try_from(x).ok().and_then(|x| line.get_mut(x)) {
                    *at = (*at).max(p);
                }
            }
        }
    }

    /// The glyph the parts make: its own pixels inside its cells, and an
    /// ink box over its cells and the ink past them, where there is any.
    pub(super) fn glyph(self) -> Option<Glyph> {
        let (w, h) = (i64::from(self.width), i64::from(self.height));
        // the box: the cells, and every row and column that holds ink
        let (mut l, mut t, mut r, mut b) = (0i64, 0i64, w, h);
        for (y, line) in self.pixels.chunks_exact(self.stride.max(1)).enumerate() {
            let inked = line.iter().position(|&p| p > 0);
            let last = line.iter().rposition(|&p| p > 0);
            if let (Some(first), Some(last)) = (inked, last) {
                let y = i64::try_from(y).ok()?.checked_add(self.y0)?;
                (t, b) = (t.min(y), b.max(y.checked_add(1)?));
                l = l.min(i64::try_from(first).ok()?.checked_add(self.x0)?);
                r = r.max(
                    i64::try_from(last)
                        .ok()?
                        .checked_add(1)?
                        .checked_add(self.x0)?,
                );
            }
        }
        let cut = |x0: i64, y0: i64, bw: i64, bh: i64| -> Option<Vec<u8>> {
            let mut out = Vec::with_capacity(usize::try_from(bw.checked_mul(bh)?).ok()?);
            for y in y0..y0.checked_add(bh)? {
                let row = usize::try_from(y.checked_sub(self.y0)?).ok()?;
                let from = usize::try_from(x0.checked_sub(self.x0)?).ok()?;
                let line = self.pixels.get(row.checked_mul(self.stride)?..)?;
                out.extend_from_slice(
                    line.get(from..from.checked_add(usize::try_from(bw).ok()?)?)?,
                );
            }
            Some(out)
        };
        let own = cut(0, 0, w, h)?;
        let glyph =
            Glyph::from_pixels(self.width, self.height, Format::Mask, own)?.with_cells(self.cells);
        if (l, t, r, b) == (0, 0, w, h) {
            return Some(glyph);
        }
        let (bw, bh) = (r.checked_sub(l)?, b.checked_sub(t)?);
        let boxed = cut(l, t, bw, bh)?;
        let at = (i32::try_from(l).ok()?, i32::try_from(t).ok()?);
        let size = (u32::try_from(bw).ok()?, u32::try_from(bh).ok()?);
        glyph.clone().with_ink(at, size, boxed).or(Some(glyph))
    }
}

/// `base` with each of `marks` overstruck on it, the base and each mark
/// centred across the widest of them, so a mark two cells wide, as U+20E3
/// is in unifont, makes the glyph two cells wide. Each part keeps the ink
/// it carries past its cells, cut to the reach (ADR-1200 D22 step 3).
pub(super) fn overstrike(base: &Glyph, marks: &[Glyph]) -> Option<Glyph> {
    if marks.is_empty() {
        return Some(base.clone());
    }
    let parts: Vec<&Glyph> = std::iter::once(base).chain(marks).collect();
    let w = parts.iter().map(|g| g.width()).max()?;
    let wide = parts.iter().any(|g| g.cells() == Width::Wide);
    let cells = if wide { Width::Wide } else { base.cells() };
    let mut layers = Layers::new(w, base.height(), cells)?;
    for part in parts {
        layers.lay(part, i64::from(w.saturating_sub(part.width()) / 2));
    }
    layers.glyph()
}

/// Whether the font already draws `mark` where it belongs against `letter`,
/// the side it stands on given by `before`. The mark's box must be as wide
/// as the letter's, and then either its ink wraps the letter's ink, as GNU
/// Unifont draws Myanmar's medial ra round its consonant, lying both left
/// and right of it, or over its whole height, past it above or below, and
/// past it on the mark's own side; or the outer edge of its ink lies
/// in the quarter of the box on its own side: a mark before its letter
/// starts in the left quarter, and a mark after it ends in the right
/// quarter. Unifont draws its Devanagari, Bengali, Tamil and Malayalam
/// vowel signs that way, each in a box as wide as its letter's with its
/// ink reaching the box's edge on its side, so that laid on the letter it
/// lands beside it, whatever the letter's shape. A mark drawn in the middle
/// of its box, or on the other side, is not placed.
pub(super) fn drawn_beside(letter: &Glyph, mark: &Glyph, before: bool) -> bool {
    let w = mark.width();
    if w != letter.width() {
        return false;
    }
    let Some((first, last)) = ink_columns(mark) else {
        return false;
    };
    if let (Some((top, bottom)), Some((from, to)), Some((high, low))) =
        (ink_rows(mark), ink_columns(letter), ink_rows(letter))
    {
        // left and right of the letter's ink
        let across = first < from && last > to;
        // over its whole height, past it at the top or the bottom, and past
        // it on the mark's own side
        let round = top <= high
            && bottom >= low
            && (top < high || bottom > low)
            && if before { first < from } else { last > to };
        if across || round {
            return true;
        }
    }
    let quarter = i64::from(w / 4);
    if before {
        first < quarter
    } else {
        last >= i64::from(w).saturating_sub(quarter)
    }
}

/// The first and last rows of `g` that hold ink.
fn ink_rows(g: &Glyph) -> Option<(i64, i64)> {
    let inked: Vec<bool> = g.rows().map(|r| r.iter().any(|&p| p > 0)).collect();
    let first = inked.iter().position(|&i| i)?;
    let last = inked.iter().rposition(|&i| i)?;
    Some((i64::try_from(first).ok()?, i64::try_from(last).ok()?))
}

/// The first and last columns of `g` that hold ink.
fn ink_columns(g: &Glyph) -> Option<(i64, i64)> {
    let inked = |x: u32| g.rows().any(|r| r.get(x as usize).is_some_and(|&p| p > 0));
    let first = (0..g.width()).find(|&x| inked(x))?;
    let last = (0..g.width()).rev().find(|&x| inked(x))?;
    Some((i64::from(first), i64::from(last)))
}

/// What [`DeferredFace::part`] draws for one piece of a cluster.
pub(super) enum Drawn {
    /// A glyph the piece comes as whole.
    Whole(Glyph),
    /// The piece's letter and its spacing marks.
    Parts(Part),
}

/// A letter with its nonspacing marks over it, and its spacing marks, each
/// with whether its body stands before the letter.
pub(super) struct Part {
    pub(super) letter: Glyph,
    pub(super) spacing: Vec<(Glyph, bool)>,
}

/// Where `cluster` is cut before a letter that follows a linker, a virama
/// or a stacker with only U+200D after it: the index of that letter, if
/// any.
pub(super) fn after_linker(cluster: &[char]) -> Option<usize> {
    cluster.iter().enumerate().skip(1).find_map(|(i, &c)| {
        let linked = cluster
            .get(..i)?
            .iter()
            .rev()
            .find(|&&b| b != '\u{200d}')
            .is_some_and(|&b| vtium_font::syllable::is_linker(b));
        (linked && !is_mark(c) && !is_ignorable(c)).then_some(i)
    })
}

/// `slots` side by side, each glyph whole in the cells it spans, as one
/// glyph two cells wide or more; the one glyph itself when there is one.
pub(super) fn in_cells(slots: &[Glyph]) -> Option<Glyph> {
    match slots {
        [] => None,
        [one] => Some(one.clone()),
        _ => {
            let width = slots
                .iter()
                .try_fold(0u32, |w, g| w.checked_add(g.width()))?;
            let height = slots.iter().map(Glyph::height).max()?;
            let mut layers = Layers::new(width, height, Width::Wide)?;
            let mut x = 0i64;
            for g in slots {
                layers.lay(g, x);
                x = x.checked_add(i64::from(g.width()))?;
            }
            layers.glyph()
        }
    }
}

/// `letter` with each of `marks` standing beside it (ADR-1302 D14): a
/// mark after the letter has its first column of ink in the column after
/// the last ink so far, and a mark before it, which the flag says, its
/// last in the column before the first. The run of ink is centred in the
/// letter's cells, each part keeping the ink it carries past its cells.
/// Where the run is wider than the cells, no ink is cut. A run of 1-bit
/// parts, such as bitmap glyphs, comes whole, as wide as its ink, for
/// [`Glyph::fit`] to squeeze into the cells it is drawn in by OR pooling,
/// as it squeezes any bitmap glyph wider than its cells. A run with an
/// outline part is narrowed to the cells by coverage
/// ([`Glyph::narrowed`]).
pub(super) fn beside(letter: Glyph, marks: &[(Glyph, bool)]) -> Option<Glyph> {
    if marks.is_empty() {
        return Some(letter);
    }
    let w = i64::from(letter.width());
    let (mut lo, mut hi) = ink_columns(&letter).unwrap_or((0, w.checked_sub(1)?));
    let mut placed: Vec<(&Glyph, i64)> = vec![(&letter, 0)];
    for (mark, before) in marks {
        let Some((first, last)) = ink_columns(mark) else {
            continue;
        };
        let x = if *before {
            let x = lo.checked_sub(1)?.checked_sub(last)?;
            lo = x.checked_add(first)?;
            x
        } else {
            let x = hi.checked_add(1)?.checked_sub(first)?;
            hi = x.checked_add(last)?;
            x
        };
        placed.push((mark, x));
    }
    let span = hi.checked_sub(lo)?.checked_add(1)?;
    let (canvas, shift) = if span <= w {
        (w, w.checked_sub(span)?.checked_div(2)?.checked_sub(lo)?)
    } else {
        (span, lo.checked_neg()?)
    };
    let h = letter.height();
    if canvas == w {
        let mut layers = Layers::new(letter.width(), h, letter.cells())?;
        for (part, x) in placed {
            layers.lay(part, x.checked_add(shift)?);
        }
        return layers.glyph();
    }
    let one_bit = placed
        .iter()
        .all(|(part, _)| part.pixels().iter().all(|&p| p == 0 || p == 255));
    let stride = usize::try_from(canvas).ok()?;
    let mut pixels = vec![0u8; stride.checked_mul(usize::try_from(h).ok()?)?];
    for (part, x) in placed {
        let x = x.checked_add(shift)?;
        for (row, line) in part.rows().zip(pixels.chunks_exact_mut(stride)) {
            for (from, &p) in (x..).zip(row) {
                if let Some(px) = usize::try_from(from).ok().and_then(|i| line.get_mut(i)) {
                    *px = (*px).max(p);
                }
            }
        }
    }
    let run = Glyph::from_pixels(u32::try_from(canvas).ok()?, h, Format::Mask, pixels)?
        .with_cells(letter.cells());
    if one_bit {
        return Some(run);
    }
    run.narrowed(letter.width(), Narrowing::Coverage)
        .map(|g| g.with_cells(letter.cells()))
}
