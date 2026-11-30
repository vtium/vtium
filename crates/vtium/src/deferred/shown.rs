//! What the displays show, read from a terminal's frame: each character
//! and each cluster in each variant a cell draws its glyph in, on every row
//! the frame holds, and what each line of double size shows at its size.
//! The console asks the font helper for the glyphs of what this reads.
//!
//! References:
//! - ADR-1200 D21 and ADR-1202 D11: the variants the helper is asked for.
//! - ADR-1310 D2 and D10: the rows above the screen that a frame holds.

use vtium_font::{Doubled, Script, Style, Variant};

use super::Text;
#[cfg(feature = "bidi")]
use super::presentation;

/// What the displays show in one variant, a style and a script: each
/// character, and each cluster of more than one, each sorted and once.
/// A line of double size shows its characters at that size as well
/// (`doubled`), and the console asks the helper for those glyphs at that
/// size in a request of their own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub variant: Variant,
    /// The double size the characters are shown at, on a line of double
    /// width or double height; `None` for the normal size. A double size
    /// shows characters and clusters in the normal script alone, since the
    /// helper draws no superscript or subscript at a double size.
    pub doubled: Option<Doubled>,
    /// The cells the display's terminal gives a cluster with a spacing
    /// mark or a virama conjunct (ADR-1006 D8), which the helper places
    /// the clusters in.
    pub cluster_width: vtium_term::ClusterWidth,
    pub chars: Vec<char>,
    pub clusters: Vec<Text>,
}

/// The frame of `term`'s view that the console reads to ask the helper
/// for the glyphs its displays draw. In a build with `scroll-pan` the frame
/// holds the rows of history above the screen that the term's views asked
/// their last frames to hold: the rows the spare lines above the grid and
/// the overscan draw. A view asks for them as it takes its frame, so the
/// glyphs of a row that output moves above the screen are asked for in the
/// turn before the frame that draws it.
///
/// References:
/// - ADR-1310 D2 and D10: the rows above the screen that a view asks for.
pub fn frame_shown(term: &crate::term::Term) -> vtium_term::Frame<'_> {
    let palette = term.terminal.palette();
    let screen = term.terminal.screen();
    #[cfg(feature = "scroll-pan")]
    return screen.frame_reaching(
        palette,
        vtium_term::Age::NEVER,
        vtium_term::Reach {
            above: term.rows_above(),
            ..vtium_term::Reach::default()
        },
    );
    #[cfg(not(feature = "scroll-pan"))]
    return screen.frame(palette, vtium_term::Age::NEVER);
}

/// Adds to `all` what `frame` shows in a build without the bidi feature:
/// each character and each cluster whole, in each variant a cell draws its
/// glyph in, on every row the frame holds (`positions`), and what each
/// line of double size shows at its size ([`read_doubled`]).
#[cfg(not(feature = "bidi"))]
pub fn read_shown(frame: &vtium_term::Frame<'_>, all: &mut Vec<Shown>) {
    use vtium_term::Glyph;
    read_doubled(frame, all);
    for row in positions(frame) {
        for cell in cells_at(frame, row) {
            let i = shown_index(all, variant_of(cell.attrs), None);
            let Some(shown) = all.get_mut(i) else {
                continue;
            };
            match cell.glyph {
                Glyph::Char(c) => shown.chars.push(c),
                Glyph::Cluster(text) => {
                    shown.chars.extend(text.chars());
                    shown.clusters.push(text.chars().collect());
                }
                Glyph::Empty => {}
            }
        }
    }
}

/// Adds to `all` what `frame` shows, as the console reads it to ask the
/// helper for the glyphs a display draws. It reads every row the frame
/// holds: the screen's rows, and in a build with `scroll-pan` the rows of
/// history above the screen that the spare lines and the overscan draw, so
/// that a row the screen never showed has its glyphs before it is drawn.
/// It reads each variant a cell
/// draws its glyph in: bold, italic, both or neither, and normal,
/// superscript or subscript. It adds each character, every character of a
/// cluster among them, and each cluster whole. It adds what a
/// right-to-left row draws ([`vtium_render::joined`]): each joined
/// letter's key, each lam-alef ligature's, a mirrored cluster as it draws,
/// and the presentation form each key draws where no font holds the joined
/// form. It asks for each syllable whose clusters join too, piece by
/// piece, in the variant of its first cell ([`vtium_render::syllable`]),
/// whatever the cursor and the cells' colors, which only decide whether it
/// draws joined. With `ligatures`, it asks for each run of ASCII symbols
/// in the same way. A variant `all` lacks is added after the others. A
/// build without the bidi feature reads the frame in `Head::visible`
/// alone, so the minspec build carries none of this.
///
/// References:
/// - ADR-1200 D21 and ADR-1202 D11: the variants the helper is asked for.
/// - ADR-1004 D6 and D7: the joined letters, the lam-alef ligature and
///   mirroring.
/// - ADR-1203 D3: a syllable's pieces.
/// - ADR-1308 D8: the programming ligatures.
/// - ADR-1310 D2 and D10: the rows above the screen that the frame holds.
#[cfg(feature = "bidi")]
pub fn read_shown(frame: &vtium_term::Frame<'_>, all: &mut Vec<Shown>, ligatures: bool) {
    use vtium_render::joined;
    use vtium_render::syllable::Runs;
    use vtium_term::Glyph;
    let shown_in = |all: &mut Vec<Shown>, variant: Variant| shown_index(all, variant, None);
    let mut drawn = Vec::new();
    let mut runs = Runs::default();
    read_doubled(frame, all);
    for row in positions(frame) {
        // a line of double size asks for what it draws at its size too
        let doubled = line_at(frame, row).and_then(|l| doubled_of(l.flags().size()));
        let sized = |all: &mut Vec<Shown>, variant: Variant| {
            doubled
                .filter(|_| variant.script == Script::Baseline)
                .map(|d| shown_index(all, variant, Some(d)))
        };
        for (col, cell) in cells_at(frame, row).enumerate() {
            // a syllable's pieces, once, from its first cell
            if let Some((run, 0)) = runs.find_at(frame, (col, row), &cell, ligatures)
                && let Some(s) = runs.get(run)
            {
                let mut keys = Vec::new();
                for index in 0..s.len() {
                    let mut key = Vec::new();
                    if s.key(index, &mut key).is_some() {
                        keys.push(key);
                    }
                }
                let i = shown_in(all, s.variant());
                if let Some(shown) = all.get_mut(i) {
                    shown.clusters.extend(keys.iter().cloned());
                }
                if let Some(shown) = sized(all, s.variant()).and_then(|i| all.get_mut(i)) {
                    shown.clusters.extend(keys);
                }
            }
            let i = shown_in(all, variant_of(cell.attrs));
            let Some(shown) = all.get_mut(i) else {
                continue;
            };
            match cell.glyph {
                Glyph::Char(c) => shown.chars.push(c),
                Glyph::Cluster(text) => {
                    shown.chars.extend(text.chars());
                    shown.clusters.push(text.chars().collect());
                }
                Glyph::Empty => {}
            }
            // the cell's own text, and a lam-alef ligature's too, since the
            // cursor standing on it draws its letters apart
            drawn.clear();
            joined::text(&cell, &mut drawn);
            let mut texts = vec![drawn.clone()];
            if joined::span_at(frame, (col, row), &cell, None) == joined::Span::Pair
                && let Some(lam) = cell_at(frame, row, col.saturating_add(1))
            {
                let mut pair = Vec::new();
                joined::pair_text(&cell, &lam, &mut pair);
                texts.push(pair);
            }
            let texts: Vec<Text> = texts.into_iter().filter(|t| t.len() > 1).collect();
            for text in &texts {
                shown.chars.extend(presentation(text));
                shown
                    .chars
                    .extend(text.iter().filter(|&&c| c != joined::ZWJ));
                shown.clusters.push(text.clone());
            }
            let variant = variant_of(cell.attrs);
            if let Some(shown) = sized(all, variant).and_then(|i| all.get_mut(i)) {
                for text in texts {
                    shown.chars.extend(presentation(&text));
                    shown.clusters.push(text);
                }
            }
        }
    }
}

/// Where in `all` the characters shown in `variant` at `doubled` go, a
/// [`Shown`] added after the others where `all` has none.
pub fn shown_index(all: &mut Vec<Shown>, variant: Variant, doubled: Option<Doubled>) -> usize {
    match all
        .iter()
        .position(|s| s.variant == variant && s.doubled == doubled)
    {
        Some(i) => i,
        None => {
            all.push(Shown {
                variant,
                doubled,
                ..Shown::default()
            });
            all.len().saturating_sub(1)
        }
    }
}

/// Adds to `all` the characters and the clusters each line of double size
/// in `frame` shows, on the screen or above it, at that size and in each cell's variant, which the
/// console asks the helper to render at that size (vtium/vtium#61): a
/// cluster's characters and the cluster whole, as at the normal size, so
/// an emoji sequence and a letter with its marks draw at that size too.
/// Only cells in the normal script go in, since the helper draws no
/// superscript or subscript at a double size. Every build reads them, so
/// every build draws an outline font's lines of double size from glyphs
/// rendered at that size. A build with the bidi feature adds the joined
/// forms and syllables those lines draw (`read_shown`).
pub fn read_doubled(frame: &vtium_term::Frame<'_>, all: &mut Vec<Shown>) {
    use vtium_term::Glyph;
    for row in positions(frame) {
        let Some(doubled) = line_at(frame, row).and_then(|l| doubled_of(l.flags().size())) else {
            continue;
        };
        for cell in cells_at(frame, row) {
            let variant = variant_of(cell.attrs);
            if variant.script != Script::Baseline || cell.glyph == Glyph::Empty {
                continue;
            }
            let i = shown_index(all, variant, Some(doubled));
            let Some(shown) = all.get_mut(i) else {
                continue;
            };
            match cell.glyph {
                Glyph::Char(c) => shown.chars.push(c),
                Glyph::Cluster(text) => {
                    shown.chars.extend(text.chars());
                    shown.clusters.push(text.chars().collect());
                }
                Glyph::Empty => {}
            }
        }
    }
}

/// The positions of the rows `frame` holds: the screen's rows from 0, and
/// in a build with `scroll-pan` the rows beyond the screen, which lie above
/// it at negative positions and below it from the screen's row count.
fn positions(frame: &vtium_term::Frame<'_>) -> core::ops::Range<isize> {
    #[cfg(feature = "scroll-pan")]
    return frame.captured();
    #[cfg(not(feature = "scroll-pan"))]
    return 0..isize::try_from(frame.rows()).unwrap_or(isize::MAX);
}

/// The line at position `row` of `frame` ([`positions`]).
fn line_at<'a>(frame: &vtium_term::Frame<'a>, row: isize) -> Option<&'a vtium_term::Line> {
    #[cfg(feature = "scroll-pan")]
    return frame.line_at(row);
    #[cfg(not(feature = "scroll-pan"))]
    return usize::try_from(row).ok().and_then(|r| frame.line(r));
}

/// The cells of the row at position `row` of `frame` as drawn, left to
/// right ([`positions`]).
fn cells_at<'a, 'f>(
    frame: &'f vtium_term::Frame<'a>,
    row: isize,
) -> impl Iterator<Item = vtium_term::FrameCell<'a>> + 'f {
    #[cfg(feature = "scroll-pan")]
    return frame.cells_at(row);
    #[cfg(not(feature = "scroll-pan"))]
    return usize::try_from(row)
        .ok()
        .into_iter()
        .flat_map(move |r| frame.cells(r));
}

/// The cell at column `col` of the row at position `row` of `frame`
/// ([`positions`]).
#[cfg(feature = "bidi")]
fn cell_at<'a>(
    frame: &vtium_term::Frame<'a>,
    row: isize,
    col: usize,
) -> Option<vtium_term::FrameCell<'a>> {
    #[cfg(feature = "scroll-pan")]
    return frame.cell_at(row, col);
    #[cfg(not(feature = "scroll-pan"))]
    return usize::try_from(row).ok().and_then(|r| frame.cell(r, col));
}

/// The double size a line of `size` draws its glyphs at: `None` for a
/// line of the normal size, and the same size for both lines of a pair of
/// double height, which draw the two halves of one glyph.
pub fn doubled_of(size: vtium_term::LineSize) -> Option<Doubled> {
    use vtium_term::LineSize;
    match size {
        LineSize::Single => None,
        LineSize::DoubleWidth => Some(Doubled::Width),
        LineSize::DoubleHeightTop | LineSize::DoubleHeightBottom => Some(Doubled::Height),
    }
}

/// The variant a cell with `attrs` draws its glyph in: its style, bold,
/// italic, both or neither, and its script, normal, superscript (SGR 73)
/// or subscript (SGR 74), as the renderer draws it.
pub fn variant_of(attrs: vtium_term::Attrs) -> Variant {
    use vtium_term::{Attrs, Script as Position};
    Variant {
        style: Style {
            bold: attrs.contains(Attrs::BOLD),
            italic: attrs.contains(Attrs::ITALIC),
        },
        script: match attrs.script() {
            Position::Baseline => Script::Baseline,
            Position::Super => Script::Super,
            Position::Sub => Script::Sub,
        },
    }
}

/// Each of `all`'s characters and clusters sorted and once, white space
/// left out, as the console asks the helper for them.
pub fn settle(all: &mut [Shown]) {
    for shown in all {
        shown.chars.retain(|c| !c.is_whitespace());
        shown.chars.sort_unstable();
        shown.chars.dedup();
        shown.clusters.sort_unstable();
        shown.clusters.dedup();
    }
}
