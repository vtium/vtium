//! Outline fonts (ADR-1200 D1, D13, D14): TrueType and OpenType fonts and
//! their collections, rasterised by swash in the parser's child at each
//! cell a set is built at, into R8 coverage for outlines and premultiplied
//! RGBA for color glyphs (COLR and CBDT).
//!
//! The parent sends an [`OutlineRequest`]: the font's bytes, the family to
//! take from a collection, the cells and the codepoints wanted. The child
//! answers with an [`Outline`], every glyph already placed in its cell,
//! which the parent checks field by field before it trusts any:
//!
//! ```text
//! request  magic "VTVOUTB\0", font length u32, the font, family length u32,
//!          the family, cell count u32, each cell's width u32 (0: the font
//!          sets it) and height u32, range count u32, each range's first
//!          and last codepoint u32, stretch range count u32, each range's
//!          first and last codepoint u32, cluster count u32, each cluster's kind
//!          u8, length u8 and scalar values u32, baseline count u32 (0, or
//!          the cell count), each baseline u32, size count u32 (0, or the
//!          cell count), each size in pixels to the em as f32 bits u32,
//!          reach count u32 (0, or the cell count), each reach above and
//!          below the cell u32 and u32, fit u8 (1 for a fallback source,
//!          whose glyphs too big for their cells are drawn smaller, else
//!          0), hinting u8 (0 light, 1 full, 2 full and then 1-bit),
//!          synthesis u8 (bit 1 bold, bit 2 italic), script u8 (0
//!          normal, 1 superscript, 2 subscript), cluster width u8 (0
//!          double, 1 single: the console's `cluster-width`, ADR-1006
//!          D8), double width u8 (1 for a line of double width, whose
//!          glyphs are drawn twice as wide, else 0)
//! answer   magic "VTVOUTL5", family length u32, the family, format length
//!          u32, the format, licence length u32, the licence, strike count
//!          u32, then each strike: cell width u32, cell height u32, baseline
//!          u32, glyph count u32, map length u32, cluster count u32, each
//!          glyph's flags u8 (1 two cells wide, 2 RGBA, 4 an ink box) and
//!          its rows, cut to its cells, then for an ink box its left i32,
//!          top i32, width u32, height u32 and R8 rows, then
//!          the map: each (codepoint u32, glyph u32), sorted, then the
//!          clusters: each length u8, scalar values u32 and glyph u32,
//!          sorted; after the strikes, color count u32 and each codepoint
//!          u32, sorted: the color glyphs a request for a line of double
//!          width leaves out (0 for any other request)
//! ```
//!
//! Little-endian throughout.
//!
//! Each cell's font size is the size the request names for it, the frit's
//! first source's (ADR-1200 D17), or with none the size of a FreeType
//! request for a cell half a pixel under the height: the font's ascent
//! and descent span the cell's height less half a pixel. The baseline sits
//! the ascent below the top, rounded up, and rises by what the lowest ink
//! of the font's printable ASCII passes the cell's bottom (ADR-1302 D3),
//! and the font that sets the cell sets its width
//! from `W`'s advance or ink, whichever is wider. A glyph is placed by its
//! font (ADR-1302 D2): its pen at the cell's left edge, moved by half of
//! what its cells exceed its advance rounded, rounded down, and its ink at
//! its bearing from the pen on the baseline; its pixels are cut at its
//! cells' edges, and the ink past them goes to its ink box, cut at its
//! reach: [`REACH_CELLS`] cells past its cells on each side, and the rows
//! the request gives above and below its cell, by default [`REACH_ROWS`]
//! rows of the cell (ADR-1306 D1). A glyph takes the cells the terminal
//! gives its character, whatever its advance ([`crate::shaping::wide`],
//! ADR-1200 D21). A color glyph larger than its cells is drawn again at
//! the size that fits them, centred across them and kept inside the
//! cell's height. Outlines are hinted as the request says ([`Hinting`],
//! ADR-1200 D1): lightly by default, which moves a glyph's rows only, as
//! FreeType's light hinting does, or fully. A request may also ask for
//! a source's glyphs as a bitmap font draws them ([`Hinting::Bitmap`]):
//! hinted fully and then 1-bit, each pixel the glyph covers at least half
//! of fully on and every other pixel off. Color glyphs are not hinted,
//! and a COLR glyph's layers are laid over each other here, premultiplied
//! with the renderer's rounding.
//!
//! The clusters asked for ([`crate::shaping`]) are shaped once with
//! HarfRust and drawn at each cell: each glyph the shaper gives at its
//! position, laid over the others, and the whole placed as one glyph is.
//!
//! A request may ask for superscript or subscript glyphs
//! ([`OutlineRequest::script`], ADR-1202 D2, D5). The helper then names
//! the size and the baseline that a script glyph takes, and an outline
//! glyph is rasterised at that size and placed on that baseline as any
//! glyph is, so its edges fall on the small size's pixel grid. A color
//! glyph is fitted, as a normal one is, to a box two thirds of its
//! cells' width and height ([`vtium_font::SCRIPT_SCALE`]), scaled once
//! from its source, and placed against the cell's top for a superscript
//! and its bottom for a subscript, centred across.
//!
//! A request may ask for a style the font does not draw itself
//! ([`OutlineRequest::synth`], ADR-1302 D4). For synthetic italic each
//! point of an outline moves right by 0.2 of its height above the
//! baseline before the outline is rasterised, so ink above the baseline
//! leans right and descenders lean left. For synthetic bold each contour
//! grows sideways by a 48th of the size on each side, a 24th in all, as
//! FreeType's `FT_GlyphSlot_Embolden` grew a glyph, and by half a pixel a
//! side at least, but only from side to side, so no ink rises above the
//! font's tallest or falls below its lowest. Bold italic widens first and
//! then slants the widened outline. Neither changes a glyph's advance or
//! the cell, and the ink either adds past the cell goes to the glyph's ink
//! box. A color glyph is drawn as it is.

use std::sync::Arc;

use crate::frit::{Cover, Hinting};
#[cfg(doc)]
use crate::shaping;
use crate::shaping::{Ask, Kind};
use crate::words;
use vtium_font::{
    CELL_SIDE_MAX, CLUSTER_SCALARS_MAX, REACH_CELLS, REACH_ROWS, SET_CHUNK_BYTES, Script, Style,
};

/// The most bytes an outline font file holds; Noto Sans CJK's collection
/// is about 20 MB.
pub const OUTLINE_BYTES_MAX: u64 = 64 << 20;
/// The most bytes an outline answer holds: a strike of GB 2312's 7,445
/// ideographs at 48 pixels is about 34 MB.
/// For tests that limit the size of a reply from the parser.
#[cfg(any(test, feature = "test-hooks"))]
pub const OUTLINE_ANSWER_BYTES_MAX: usize = 128 << 20;
/// The most cells one request draws at: a frit's `size=` lines.
pub const OUTLINE_CELLS_MAX: usize = 3;
/// The most ranges one request names: a frit's `cover=` lines.
const RANGES_MAX: usize = 4096;
/// The most bytes a family's or a format's name takes.
const NAME_MAX: usize = 256;
/// The most bytes of a font's licence description kept.
const LICENSE_MAX: usize = 1024;
/// The most codepoints a strike's map names: every Unicode codepoint.
#[cfg(any(test, feature = "test-hooks"))]
const MAP_MAX: usize = 0x11_0000;
/// The most glyphs a strike holds: a font's glyph ids are 16 bits.
#[cfg(any(test, feature = "test-hooks"))]
const GLYPHS_MAX: usize = 65536;
/// The most clusters one request asks for. The console asks for at most
/// 4096 clusters at a time (`CLUSTERS_WAITING_MAX` in the vtium crate), so
/// its requests stay well under this bound.
pub const CLUSTERS_MAX: usize = 1 << 14;

pub(crate) const REQUEST_MAGIC: &[u8; 8] = b"VTVOUTB\0";
const ANSWER_MAGIC: &[u8; 8] = b"VTVOUTL5";

const GLYPH_WIDE: u8 = 1;
const GLYPH_COLOR: u8 = 2;
/// The glyph's ink box follows its pixels: its left i32, its top i32, its
/// width u32, its height u32 and its R8 pixels.
const GLYPH_INK: u8 = 4;

/// What the parser is given to rasterise an outline font.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutlineRequest {
    /// Shared, so the parent holds one copy of a font however many
    /// requests and pipes carry it.
    pub font: Arc<[u8]>,
    /// The family to take: in a collection, its first face of that family;
    /// a single font must be of it. Empty takes the first face.
    pub family: String,
    /// Each cell to draw at, width and height; a width of 0 lets the font
    /// set the cell's width, as the set's first source does.
    pub cells: Vec<(u32, u32)>,
    /// The codepoints to draw, as ranges; empty for every one the font
    /// maps.
    pub cover: Vec<Cover>,
    /// The codepoints, as ranges, whose fit is `stretch`: the parts of a
    /// picture split across cells, whose outlines are scaled from the
    /// font's own box, its advance across and its descent to its ascent
    /// down, onto their cells before they are rasterised. Empty for none.
    ///
    /// References:
    /// - ADR-1209 D5: the fit, and a frit's `fit=` that sets it for any
    ///   character.
    pub stretch: Vec<Cover>,
    /// The clusters to shape and draw whole.
    pub clusters: Vec<Ask>,
    /// The baseline to draw each cell's glyphs on, one for each cell, as
    /// [`baseline`] gives it and the helper keeps it for the source and the
    /// cell's height; empty, the rasteriser finds each itself.
    pub baselines: Vec<u32>,
    /// The size to draw each cell's glyphs at, in pixels to the em, one for
    /// each cell, as `f32::to_bits` gives it: the size of the frit's first
    /// source, at which a later outline source draws (ADR-1200 D17); empty,
    /// the rasteriser sizes the font so its own ascent and descent span
    /// each cell's height ([`size`]).
    pub sizes: Vec<u32>,
    /// How far each cell's glyphs' ink may reach above and below the cell,
    /// in pixels, one for each cell: where line spacing adds rows to a
    /// cell, the cell here is its text band, and its glyphs' ink may use
    /// the added rows and then a row of the whole cell (ADR-1306 D8);
    /// empty, [`REACH_ROWS`] rows of each cell each way (ADR-1306 D1).
    pub reaches: Vec<(u32, u32)>,
    /// How the outline glyphs are fitted to the pixel grid: the frit's
    /// `hinting=`, or [`Hinting::Bitmap`] for a source whose glyphs draw
    /// 1-bit, with each pixel fully on or fully off, as a bitmap font's
    /// glyphs draw.
    ///
    /// References:
    /// - ADR-1200 D1, the `render=` row: which sources draw 1-bit, and the
    ///   full hinting they draw with whatever `hinting=` says.
    pub hinting: Hinting,
    /// Whether a glyph whose ink would pass its cells is drawn smaller
    /// until it fits, as a fallback source's glyph is (ADR-1200 D17): set
    /// for every outline source but the first of its style.
    pub fit: bool,
    /// The style drawn over the font's own glyphs: bold emboldens each
    /// outline and italic slants it (ADR-1302 D4). Regular draws the
    /// glyphs as the font draws them.
    pub synth: Style,
    /// Where the glyphs sit in their cells (ADR-1202 D2, D5): normal
    /// glyphs, or superscript or subscript ones, whose size and baseline
    /// the request names in `sizes` and `baselines`. A superscript or
    /// subscript color glyph is fitted to two thirds of its cells and
    /// placed against the cell's top or bottom.
    pub script: Script,
    /// The cells the console's terminal gives a cluster with a spacing
    /// mark or a virama conjunct (ADR-1006 D8): a cluster is placed in the
    /// cells [`vtium_term::cluster_width_with`] counts by it.
    pub cluster_width: vtium_term::ClusterWidth,
    /// Whether each glyph is drawn twice as wide as the font draws it, for
    /// a line of double width (DECDWL). Each outline is drawn at the size
    /// the request names, hinted and styled as at that size, and then
    /// stretched sideways to twice its width before it is rasterised, so
    /// its edges stay sharp. Each advance counts twice, so a glyph sits in
    /// a cell twice as wide as it would. A color glyph, a bitmap or layers
    /// of color, cannot be stretched that way, so the rasteriser leaves it
    /// out and names its codepoint in [`Outline::color`] instead.
    pub double_width: bool,
}

/// One glyph placed in its cells: R8 coverage or premultiplied RGBA, row
/// by row, cut to its cells, and the ink box of an R8 glyph whose ink
/// passes them, or of a color emoji drawn in one cell, RGBA (ADR-1302 D5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Placed {
    pub wide: bool,
    pub color: bool,
    pub pixels: Vec<u8>,
    pub ink: Option<InkBox>,
}

/// The pixels an R8 glyph's ink covers past its cells (ADR-1302 D1, D6,
/// ADR-1306 D3): `width` columns from `left`, the offset of the box's
/// first column from the left edge of the glyph's first cell, and
/// `height` rows from `top`, the offset of its first row from the cell's
/// top, each 0 or negative, R8. The box spans the glyph's cells and its
/// ink, cut to its reach.
pub use vtium_font::spacing::InkRows as InkBox;

/// Whether `ink` spans a glyph `span` pixels wide in cells `cell` pixels
/// wide and `height` high, passes them on one side at least, and reaches
/// no further than [`REACH_CELLS`] cells past them on either side,
/// `reach.0` rows above them and `reach.1` below them: the rule
/// vtium-font's reader holds a set's boxes to, with the rows a request's
/// reach gives in place of a row of the cell.
pub fn in_reach(ink: &InkBox, (cell, span, height): (u32, u32, u32), reach: (u32, u32)) -> bool {
    let across = i64::from(cell).saturating_mul(i64::from(REACH_CELLS));
    let (span, height) = (i64::from(span), i64::from(height));
    let (left, top) = (i64::from(ink.left), i64::from(ink.top));
    let right = left.saturating_add(i64::from(ink.width));
    let bottom = top.saturating_add(i64::from(ink.height));
    left <= 0
        && left.saturating_add(across) >= 0
        && right >= span
        && right <= span.saturating_add(across)
        && top <= 0
        && top.saturating_add(i64::from(reach.0)) >= 0
        && bottom >= height
        && bottom <= height.saturating_add(i64::from(reach.1))
        && (left, right, top, bottom) != (0, span, 0, height)
}

/// An outline font's glyphs at one cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Strike {
    pub width: u32,
    pub height: u32,
    /// The baseline's row from the cell's top.
    pub baseline: u32,
    pub glyphs: Vec<Placed>,
    /// Each codepoint and its glyph, sorted by codepoint.
    pub map: Vec<(u32, u32)>,
    /// Each cluster the font shaped as asked, and its glyph, sorted by
    /// cluster.
    pub clusters: Vec<(Vec<u32>, u32)>,
}

/// The parser's answer: the face it took and its glyphs at each cell
/// asked for, in the order asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outline {
    /// The face's family, as its name table gives it.
    pub family: String,
    /// What was read: `outline`, or `outline+color` with color glyphs.
    pub format: String,
    /// The licence the face's name table describes, its blanks run
    /// together into single spaces; empty when it gives none.
    pub license: String,
    pub strikes: Vec<Strike>,
    /// The codepoints a request for a line of double width leaves out
    /// because the font draws them in color, sorted
    /// ([`OutlineRequest::double_width`]); empty for any other request.
    pub color: Vec<u32>,
}

fn put32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn len32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn put_key(out: &mut Vec<u8>, key: &[u32]) {
    out.push(u8::try_from(key.len()).unwrap_or(u8::MAX));
    for &c in key {
        put32(out, c);
    }
}

/// Little-endian fields read from the front of a slice.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], &'static str> {
        if n > self.0.len() {
            return Err(words::CUT_SHORT);
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }

    fn u8(&mut self) -> Result<u8, &'static str> {
        self.take(1)?.first().copied().ok_or(words::CUT_SHORT)
    }

    fn u32(&mut self) -> Result<u32, &'static str> {
        let b = self.take(4)?;
        let a: [u8; 4] = b.try_into().map_err(|_| words::CUT_SHORT)?;
        Ok(u32::from_le_bytes(a))
    }

    /// A cluster's key: a length u8 of 1 to [`CLUSTER_SCALARS_MAX`], then
    /// that many scalar values.
    fn key(&mut self) -> Result<Vec<u32>, &'static str> {
        let n = self.u8()?;
        if n == 0 || u32::from(n) > CLUSTER_SCALARS_MAX {
            return Err(static_message!(
                "{}",
                words::cluster_too_long(CLUSTER_SCALARS_MAX)
            ));
        }
        (0..n)
            .map(|_| {
                let c = self.u32()?;
                char::from_u32(c)
                    .map(|_| c)
                    .ok_or(words::CLUSTER_HOLDING_CODEPOINT_CHARACTER)
            })
            .collect()
    }

    fn count(&mut self, max: usize) -> Result<usize, &'static str> {
        let n = usize::try_from(self.u32()?).map_err(|_| words::COUNT_PAST_USIZE)?;
        if n > max {
            return Err(words::COUNT_PAST_BOUND);
        }
        Ok(n)
    }

    /// A name: UTF-8 of at most `max` bytes, no control character.
    fn name(&mut self, max: usize) -> Result<String, &'static str> {
        let n = self.count(max)?;
        std::str::from_utf8(self.take(n)?)
            .ok()
            .filter(|s| !s.chars().any(char::is_control))
            .map(str::to_owned)
            .ok_or(words::NAME_UTF_8_TEXT)
    }
}

impl OutlineRequest {
    /// For tests that send an outline font to the parser.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn encode(&self) -> Vec<u8> {
        self.pieces()
            .iter()
            .flat_map(|p| p.iter().copied())
            .collect()
    }

    /// The request as written to the parser: its head, the font itself,
    /// not copied, and the rest.
    #[cfg(any(test, feature = "test-hooks"))]
    pub(crate) fn pieces(&self) -> [Arc<[u8]>; 3] {
        let mut head = REQUEST_MAGIC.to_vec();
        put32(&mut head, len32(self.font.len()));
        let mut out = Vec::new();
        put32(&mut out, len32(self.family.len()));
        out.extend_from_slice(self.family.as_bytes());
        put32(&mut out, len32(self.cells.len()));
        for &(w, h) in &self.cells {
            put32(&mut out, w);
            put32(&mut out, h);
        }
        for ranges in [&self.cover, &self.stretch] {
            put32(&mut out, len32(ranges.len()));
            for &(a, b) in ranges {
                put32(&mut out, a);
                put32(&mut out, b);
            }
        }
        put32(&mut out, len32(self.clusters.len()));
        for ask in &self.clusters {
            out.push(ask.kind.code());
            put_key(&mut out, &ask.key);
        }
        put32(&mut out, len32(self.baselines.len()));
        for &b in &self.baselines {
            put32(&mut out, b);
        }
        put32(&mut out, len32(self.sizes.len()));
        for &size in &self.sizes {
            put32(&mut out, size);
        }
        put32(&mut out, len32(self.reaches.len()));
        for &(up, down) in &self.reaches {
            put32(&mut out, up);
            put32(&mut out, down);
        }
        out.push(u8::from(self.fit));
        out.push(match self.hinting {
            Hinting::Light => 0,
            Hinting::Full => 1,
            Hinting::Bitmap => 2,
        });
        out.push(u8::from(self.synth.bold) | u8::from(self.synth.italic) << 1);
        out.push(match self.script {
            Script::Baseline => 0,
            Script::Super => 1,
            Script::Sub => 2,
        });
        out.push(match self.cluster_width {
            vtium_term::ClusterWidth::Double => 0,
            vtium_term::ClusterWidth::Single => 1,
        });
        out.push(u8::from(self.double_width));
        [head.into(), Arc::clone(&self.font), out.into()]
    }

    /// For tests that check how the parser reads a request.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn decode(bytes: &[u8]) -> Result<OutlineRequest, &'static str> {
        Self::from_request(bytes)
    }

    pub(crate) fn from_request(bytes: &[u8]) -> Result<OutlineRequest, &'static str> {
        let mut r = Reader(bytes);
        if r.take(8)? != REQUEST_MAGIC {
            return Err(words::OUTLINE_REQUEST);
        }
        let n = r.count(usize::try_from(OUTLINE_BYTES_MAX).unwrap_or(usize::MAX))?;
        let font = Arc::from(r.take(n)?);
        let family = r.name(NAME_MAX)?;
        let mut cells = Vec::new();
        for _ in 0..r.count(OUTLINE_CELLS_MAX)? {
            let (w, h) = (r.u32()?, r.u32()?);
            if w > CELL_SIDE_MAX || !(1..=CELL_SIDE_MAX).contains(&h) {
                return Err(static_message!(
                    "{}",
                    words::cell_out_of_range(CELL_SIDE_MAX)
                ));
            }
            cells.push((w, h));
        }
        let mut cover = Vec::new();
        for _ in 0..r.count(RANGES_MAX)? {
            cover.push((r.u32()?, r.u32()?));
        }
        let mut stretch = Vec::new();
        for _ in 0..r.count(RANGES_MAX)? {
            stretch.push((r.u32()?, r.u32()?));
        }
        let mut clusters = Vec::new();
        for _ in 0..r.count(CLUSTERS_MAX)? {
            let kind = Kind::from_code(r.u8()?).ok_or(words::UNKNOWN_CLUSTER_KIND)?;
            clusters.push(Ask {
                key: r.key()?,
                kind,
            });
        }
        let mut baselines = Vec::new();
        for _ in 0..r.count(OUTLINE_CELLS_MAX)? {
            baselines.push(r.u32()?);
        }
        if !baselines.is_empty()
            && (baselines.len() != cells.len()
                || baselines.iter().zip(&cells).any(|(&b, &(_, h))| b > h))
        {
            return Err(words::BASELINE_NO_CELL_BELOW_CELL);
        }
        let mut sizes = Vec::new();
        for _ in 0..r.count(OUTLINE_CELLS_MAX)? {
            sizes.push(r.u32()?);
        }
        // a size is a positive number of pixels to the em, at most what a
        // cell's height drawn by a font whose ascent and descent span an
        // eighth of its em would take
        let size_max = 8.0 * CELL_SIDE_MAX as f32;
        if !sizes.is_empty()
            && (sizes.len() != cells.len()
                || sizes
                    .iter()
                    .map(|&b| f32::from_bits(b))
                    .any(|v| !v.is_finite() || v <= 0.0 || v > size_max))
        {
            return Err(words::SIZE_NO_CELL_SIZE);
        }
        let mut reaches = Vec::new();
        for _ in 0..r.count(OUTLINE_CELLS_MAX)? {
            reaches.push((r.u32()?, r.u32()?));
        }
        // a reach is the rows line spacing adds and a row of the whole
        // cell, which is at most CELL_SIDE_MAX high
        let reach_max = CELL_SIDE_MAX.saturating_mul(REACH_ROWS.saturating_add(1));
        if !reaches.is_empty()
            && (reaches.len() != cells.len()
                || reaches
                    .iter()
                    .any(|&(up, down)| up > reach_max || down > reach_max))
        {
            return Err(words::REACH_NO_CELL_PAST_CELL);
        }
        let fit = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(words::UNKNOWN_FIT),
        };
        let hinting = match r.u8()? {
            0 => Hinting::Light,
            1 => Hinting::Full,
            2 => Hinting::Bitmap,
            _ => return Err(words::UNKNOWN_HINTING),
        };
        let synth = match r.u8()? {
            code @ 0..=3 => Style {
                bold: code & 1 != 0,
                italic: code & 2 != 0,
            },
            _ => return Err(words::UNKNOWN_SYNTHESIS),
        };
        let script = match r.u8()? {
            0 => Script::Baseline,
            1 => Script::Super,
            2 => Script::Sub,
            _ => return Err(words::UNKNOWN_SCRIPT),
        };
        let cluster_width = match r.u8()? {
            0 => vtium_term::ClusterWidth::Double,
            1 => vtium_term::ClusterWidth::Single,
            _ => return Err(words::UNKNOWN_CLUSTER_WIDTH),
        };
        let double_width = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(words::UNKNOWN_DOUBLE_WIDTH),
        };
        if !r.0.is_empty() {
            return Err(words::BYTES_AFTER_REQUEST);
        }
        Ok(OutlineRequest {
            font,
            family,
            cells,
            cover,
            stretch,
            clusters,
            baselines,
            sizes,
            reaches,
            hinting,
            synth,
            fit,
            script,
            cluster_width,
            double_width,
        })
    }

    fn covers(&self, c: u32) -> bool {
        self.cover.is_empty() || self.cover.iter().any(|&(a, b)| (a..=b).contains(&c))
    }

    /// Whether `c`'s fit is `stretch` ([`OutlineRequest::stretch`]).
    pub(crate) fn stretches(&self, c: u32) -> bool {
        self.stretch.iter().any(|&(a, b)| (a..=b).contains(&c))
    }

    /// How far cell `i`'s glyphs' ink may reach above and below it, in
    /// pixels: the request's reach, else [`REACH_ROWS`] rows of the cell.
    pub(crate) fn reach(&self, i: usize) -> (u32, u32) {
        self.reaches.get(i).copied().unwrap_or_else(|| {
            let h = self.cells.get(i).map_or(0, |c| c.1);
            let rows = h.saturating_mul(REACH_ROWS);
            (rows, rows)
        })
    }
}

#[cfg(any(test, feature = "test-hooks"))]
impl Placed {
    /// The bytes a glyph of `cells` cells takes at `width` by `height`.
    fn bytes(wide: bool, color: bool, width: u32, height: u32) -> Option<usize> {
        let n = width
            .checked_mul(if wide { 2 } else { 1 })?
            .checked_mul(height)?
            .checked_mul(if color { 4 } else { 1 })?;
        usize::try_from(n).ok()
    }
}

impl Outline {
    /// For tests that supply the parser's reply for an outline font.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn encode(&self) -> Vec<u8> {
        self.answer()
    }

    pub(crate) fn answer(&self) -> Vec<u8> {
        let mut out = ANSWER_MAGIC.to_vec();
        for name in [&self.family, &self.format, &self.license] {
            put32(&mut out, len32(name.len()));
            out.extend_from_slice(name.as_bytes());
        }
        put32(&mut out, len32(self.strikes.len()));
        for s in &self.strikes {
            for v in [
                s.width,
                s.height,
                s.baseline,
                len32(s.glyphs.len()),
                len32(s.map.len()),
                len32(s.clusters.len()),
            ] {
                put32(&mut out, v);
            }
            for g in &s.glyphs {
                let flags = if g.wide { GLYPH_WIDE } else { 0 }
                    | if g.color { GLYPH_COLOR } else { 0 }
                    | if g.ink.is_some() { GLYPH_INK } else { 0 };
                out.push(flags);
                out.extend_from_slice(&g.pixels);
                if let Some(ink) = &g.ink {
                    out.extend_from_slice(&ink.left.to_le_bytes());
                    out.extend_from_slice(&ink.top.to_le_bytes());
                    put32(&mut out, ink.width);
                    put32(&mut out, ink.height);
                    out.extend_from_slice(&ink.pixels);
                }
            }
            for &(c, g) in &s.map {
                put32(&mut out, c);
                put32(&mut out, g);
            }
            for (key, g) in &s.clusters {
                put_key(&mut out, key);
                put32(&mut out, *g);
            }
        }
        put32(&mut out, len32(self.color.len()));
        for &c in &self.color {
            put32(&mut out, c);
        }
        out
    }

    /// Reads and checks an answer to `request`: a strike for each cell
    /// asked for, of its height and, where asked, its width, each inside
    /// [`CELL_SIDE_MAX`] with its baseline inside it; every glyph exactly
    /// as long as its flags say, its ink box no larger than a set's chunk, RGBA
    /// premultiplied; every codepoint a scalar value in order, one the
    /// request covers, and every glyph one the strike holds; every cluster
    /// one the request asked for, in order, its glyph one the strike holds;
    /// nothing after the last strike.
    /// For tests that check the parser's reply against its request.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn decode(bytes: &[u8], request: &OutlineRequest) -> Result<Outline, &'static str> {
        if bytes.len() > OUTLINE_ANSWER_BYTES_MAX {
            return Err(static_message!(
                "{}",
                words::larger_than_bytes(OUTLINE_ANSWER_BYTES_MAX)
            ));
        }
        let mut r = Reader(bytes);
        if r.take(8)? != ANSWER_MAGIC {
            return Err(words::OUTLINE_ANSWER);
        }
        let family = r.name(NAME_MAX)?;
        let format = r.name(NAME_MAX)?;
        let license = r.name(LICENSE_MAX)?;
        let count = r.count(OUTLINE_CELLS_MAX)?;
        if count != request.cells.len() {
            return Err(words::STRIKE_EACH_CELL_ASKED);
        }
        let mut asked: Vec<&[u32]> = request.clusters.iter().map(|a| a.key.as_slice()).collect();
        asked.sort_unstable();
        let mut strikes = Vec::with_capacity(count);
        for (i, &(want_w, want_h)) in request.cells.iter().enumerate() {
            let reach = request.reach(i);
            let (width, height, baseline) = (r.u32()?, r.u32()?, r.u32()?);
            if height != want_h || (want_w != 0 && width != want_w) {
                return Err(words::STRIKE_CELL_ASKED);
            }
            if !(1..=CELL_SIDE_MAX).contains(&width) || baseline > height {
                return Err(static_message!(
                    "{}",
                    words::cell_width_or_baseline(CELL_SIDE_MAX)
                ));
            }
            let glyph_count = r.count(usize::MAX)?;
            let map_len = r.count(MAP_MAX)?;
            let cluster_count = r.count(usize::MAX)?;
            if cluster_count > asked.len() {
                return Err(words::MORE_CLUSTERS_THAN_REQUEST_ASKED);
            }
            // every glyph is one the map or a cluster names, so a strike
            // holds no more glyphs than those, nor than a set's strike holds
            if glyph_count > map_len.saturating_add(cluster_count).min(GLYPHS_MAX) {
                return Err(static_message!(
                    "{}",
                    words::too_many_glyphs_named(GLYPHS_MAX)
                ));
            }
            let mut glyphs = Vec::new();
            for _ in 0..glyph_count {
                let flags = r.u8()?;
                if flags & !(GLYPH_WIDE | GLYPH_COLOR | GLYPH_INK) != 0 {
                    return Err(words::UNKNOWN_GLYPH_FLAG);
                }
                let (wide, color) = (flags & GLYPH_WIDE != 0, flags & GLYPH_COLOR != 0);
                let n = Placed::bytes(wide, color, width, height).ok_or(words::GLYPH_PAST_USIZE)?;
                let pixels = r.take(n)?.to_vec();
                if color
                    && pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|&[cr, cg, cb, a]| cr > a || cg > a || cb > a)
                {
                    return Err(words::RGBA_GLYPH_PREMULTIPLIED);
                }
                let ink = if flags & GLYPH_INK == 0 {
                    None
                } else {
                    let i32_at = |r: &mut Reader<'_>| -> Result<i32, &'static str> {
                        Ok(i32::from_le_bytes(
                            r.take(4)?.try_into().map_err(|_| words::CUT_SHORT)?,
                        ))
                    };
                    let (left, top) = (i32_at(&mut r)?, i32_at(&mut r)?);
                    let (box_width, box_height) = (r.u32()?, r.u32()?);
                    let mut ink = InkBox {
                        left,
                        top,
                        width: box_width,
                        height: box_height,
                        pixels: Vec::new(),
                    };
                    let span = if wide { width.saturating_mul(2) } else { width };
                    if !in_reach(&ink, (width, span, height), reach) {
                        return Err(words::INK_BOX_PAST_GLYPH_REACH_PAST);
                    }
                    // a color glyph's box is a color emoji's edge in one
                    // cell, 1 pixel past each side (ADR-1302 D5)
                    let right = i64::from(left).saturating_add(i64::from(box_width));
                    let edge = !wide
                        && left >= -1
                        && right <= i64::from(width).saturating_add(1)
                        && top == 0
                        && box_height == height;
                    if color && !edge {
                        return Err(words::INK_BOX_COLOR_GLYPH_PAST_1);
                    }
                    let n = Placed::bytes(false, color, box_width, box_height)
                        .ok_or(words::INK_BOX_PAST_USIZE)?;
                    if n > usize::try_from(SET_CHUNK_BYTES).unwrap_or(0) {
                        return Err(words::INK_BOX_LARGER_THAN_SET_CHUNK);
                    }
                    ink.pixels = r.take(n)?.to_vec();
                    Some(ink)
                };
                glyphs.push(Placed {
                    wide,
                    color,
                    pixels,
                    ink,
                });
            }
            if map_len > r.0.len() / 8 {
                return Err(words::ANSWER_CUT_SHORT_MAP_LONGER_THAN);
            }
            let mut map = Vec::with_capacity(map_len);
            for _ in 0..map_len {
                let (c, g) = (r.u32()?, r.u32()?);
                if char::from_u32(c).is_none() {
                    return Err(words::CODEPOINT_UNICODE_SCALAR_VALUE);
                }
                if !request.covers(c) {
                    return Err(words::CODEPOINT_REQUEST_DOES_COVER);
                }
                if usize::try_from(g).map_or(true, |g| g >= glyphs.len()) {
                    return Err(words::GLYPH_PAST_COUNT);
                }
                if map.last().is_some_and(|&(p, _)| p >= c) {
                    return Err(words::MAP_SORTED_NAMES_CODEPOINT_TWICE);
                }
                map.push((c, g));
            }
            // a cluster's length, one scalar value and its glyph at least
            if cluster_count > r.0.len() / 9 {
                return Err(words::ANSWER_CUT_SHORT_CLUSTERS_LONGER_THAN);
            }
            let mut clusters: Vec<(Vec<u32>, u32)> = Vec::with_capacity(cluster_count);
            for _ in 0..cluster_count {
                let key = r.key()?;
                if asked.binary_search(&key.as_slice()).is_err() {
                    return Err(words::CLUSTER_REQUEST_DID_ASK);
                }
                if clusters.last().is_some_and(|(p, _)| *p >= key) {
                    return Err(words::CLUSTERS_SORTED_NAME_ONE_TWICE);
                }
                let g = r.u32()?;
                if usize::try_from(g).map_or(true, |g| g >= glyphs.len()) {
                    return Err(words::CLUSTER_GLYPH_PAST_COUNT);
                }
                clusters.push((key, g));
            }
            strikes.push(Strike {
                width,
                height,
                baseline,
                glyphs,
                map,
                clusters,
            });
        }
        // the codepoints left out in color: only for a line of double
        // width, each one the request covers, in order
        let count = r.count(MAP_MAX)?;
        if count > 0 && !request.double_width {
            return Err(words::COLOR_GLYPHS_LEFT_OUT_REQUEST_LEAVES);
        }
        let mut color: Vec<u32> = Vec::with_capacity(count);
        for _ in 0..count {
            let c = r.u32()?;
            if char::from_u32(c).is_none() || !request.covers(c) {
                return Err(words::COLOR_CODEPOINT_REQUEST_DOES_COVER);
            }
            if color.last().is_some_and(|&last| last >= c) {
                return Err(words::COLOR_CODEPOINTS_SORTED_NAME_ONE_TWICE);
            }
            color.push(c);
        }
        if !r.0.is_empty() {
            return Err(words::BYTES_AFTER_LAST_STRIKE_COLOR_CODEPOINTS);
        }
        Ok(Outline {
            family,
            format,
            license,
            strikes,
            color,
        })
    }
}

/// Lowercase with blanks, `-` and `_` dropped: a family as fontconfig
/// compares it, and as a font's file name spells it.
pub fn family_key(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '_'))
        .flat_map(char::to_lowercase)
        .collect()
}

pub use raster::{baseline, cell_width, decorations, own_box, rasterise, size};

/// Marks a built font fixed-pitch in its `post` table, as a monospace
/// font marks itself, so the cell's width takes the W rule for it. The
/// tests and tier 2 build fonts that map only the few characters a check
/// needs, and such a font is otherwise proportional, since it does not
/// map all of printable ASCII at one width. A font with no `post` table
/// gains one, whose underline is at 0 and 0 units thick, as a font with
/// no `post` table reads. The tables are written out again in order of
/// their tags, each with its checksum. Bytes that are no single font come
/// back as they were. vtium never calls it on a font it draws for a
/// person.
///
/// References:
/// - ADR-1311 D1: a proportional face's cell is as wide as its zero.
pub fn mark_fixed_pitch(font: Vec<u8>) -> Vec<u8> {
    let u32_at = |at: usize| {
        font.get(at..at + 4)
            .and_then(|s| s.try_into().ok())
            .map(u32::from_be_bytes)
    };
    let (Some(version), Some(count)) = (u32_at(0), u32_at(4).map(|n| n >> 16)) else {
        return font;
    };
    let mut tables: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    for i in 0..count as usize {
        let record = 12 + 16 * i;
        let tag = font.get(record..record + 4).and_then(|t| t.try_into().ok());
        let (Some(tag), Some(offset), Some(length)) =
            (tag, u32_at(record + 8), u32_at(record + 12))
        else {
            return font;
        };
        let Some(data) = font.get(offset as usize..offset as usize + length as usize) else {
            return font;
        };
        tables.push((tag, data.to_vec()));
    }
    // isFixedPitch is the u32 after the version, the italic angle and the
    // underline's position and thickness
    let fixed = 1u32.to_be_bytes();
    match tables.iter_mut().find(|(tag, _)| tag == b"post") {
        Some((_, post)) => match post.get_mut(12..16) {
            Some(mark) => mark.copy_from_slice(&fixed),
            None => return font,
        },
        None => {
            let mut post = 0x0003_0000u32.to_be_bytes().to_vec();
            post.extend([0u8; 8]);
            post.extend(fixed);
            post.extend([0u8; 16]);
            tables.push((*b"post", post));
        }
    }
    tables.sort_by_key(|(tag, _)| *tag);
    let n = tables.len() as u16;
    let mut power = 1u16;
    while power * 2 <= n {
        power *= 2;
    }
    let mut out = version.to_be_bytes().to_vec();
    out.extend(n.to_be_bytes());
    out.extend((power * 16).to_be_bytes());
    out.extend((power.ilog2() as u16).to_be_bytes());
    out.extend((n * 16 - power * 16).to_be_bytes());
    let mut offset = 12 + 16 * tables.len();
    let mut body = Vec::new();
    for (tag, data) in &tables {
        let mut padded = data.clone();
        padded.resize(data.len().div_ceil(4) * 4, 0);
        let sum = padded
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_be_bytes(*w))
            .fold(0u32, u32::wrapping_add);
        out.extend(tag);
        out.extend(sum.to_be_bytes());
        out.extend((offset as u32).to_be_bytes());
        out.extend((data.len() as u32).to_be_bytes());
        offset += padded.len();
        body.extend(padded);
    }
    out.extend(body);
    out
}

mod strike;

/// The child's side: swash, on bytes no one has checked. A panic here ends
/// the child, which fails the source and nothing else (ADR-1200 D14).
pub(crate) mod raster;

#[cfg(test)]
#[expect(
    clippy::indexing_slicing,
    clippy::expect_used,
    reason = "a test fails by panicking"
)]
mod tests;
