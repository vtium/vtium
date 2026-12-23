//! The vitrified set's layout (ADR-1200 D2): the magic, the version, the
//! section tags and every record's codes and widths, shared by the writer
//! and the reader. `build.rs` includes this file to pack the built-in sets.
//!
//! A set is little-endian throughout, every field of fixed width:
//!
//! ```text
//! header   magic "VTGLASS\0", major u16, minor u16, section count u32,
//!          then each section: tag [u8; 4], offset u64, length u64
//! META     UTF-8 lines "key=value\n"
//! STRK     count u32, record size u32, then each strike:
//!            style u8, format u8, script u16, cell width u16, cell height u16,
//!            baseline u16, underline u16, underline thickness u16,
//!            strike u16, strike thickness u16, overline u16, glyph count u32
//! CMAP     strike count u32, record size u32, then for each strike:
//!            run count u32, then each run:
//!              first codepoint u32, length u32, first glyph u32, flags u32
//! POLY     each sprite range's source [u8; 6], 0 u16, strike count u32,
//!          record size u32, then for each strike and each range:
//!            covered u32, total u32
//! GLYF     chunk count u32, record size u32, then each chunk:
//!            offset u64, stored length u32, decoded length u32, flags u32
//!          then the chunks' bytes
//! CLUS     optional: cluster count u32, record size u32, key pool length
//!          u32, chunk count u32, chunk record size u32, then each
//!          cluster, sorted by strike and then by its key:
//!            strike u16, key length u16, key u32, chunk u32, offset u32,
//!            flags u32
//!          then each scalar value of the key pool u32, then each chunk as
//!          GLYF's, its offset from CLUS's start, then the chunks' bytes
//! INKX     optional: box count u32, record size u32, chunk count u32,
//!          chunk record size u32, then each ink box, sorted by strike,
//!          then kind, then glyph:
//!            strike u16, kind u16 (0 a glyph of GLYF, by its number in its
//!            strike; 1 a cluster of CLUS, by its record's number), glyph
//!            u32, left i32, width u32, chunk u32, offset u32, top i32,
//!            height u32
//!          then each chunk as GLYF's, its offset from INKX's start, then
//!          the chunks' bytes
//! ```
//!
//! A chunk of `GLYF`, `CLUS` or `INKX` holds at most `SET_CHUNK_BYTES`, as
//! stored and decoded, and never splits a glyph or a box. A glyph larger
//! than that, as each glyph of an 8x16 bitmap font drawn 33 times its size
//! is, goes in a `GLYF` or `CLUS` chunk of its own: raw, and exactly its
//! bytes (ADR-1302 D6). A set with no such glyph is laid out as it was
//! before such glyphs were carried, so they added no version.
//!
//! `INKX` holds the ink box of each glyph whose ink passes its cells
//! (ADR-1200 D2, ADR-1302 D6, ADR-1306 D3). A box is `width` columns
//! across from `left`, the offset of its first column from the left edge
//! of the glyph's first cell, which is 0 or negative, and `height` rows
//! down from `top`, the offset of its first row from the top of the
//! glyph's row, which is 0 or negative, in its strike's pixel format. A
//! box spans its glyph's cells and the ink past them, and stays inside the
//! glyph's reach: its cells, `REACH_CELLS` cells more on each side and
//! `REACH_ROWS` rows more above and below (`crate::reach`). Its rows lie
//! one after another in its chunk, and `offset` is where its row at the
//! top of the glyph's row lies, `-top` rows after the box's first.
//! A glyph keeps its pixels cut to its cells in `GLYF` or `CLUS` as before
//! and its whole box in an `INKX` chunk, so a reader that does not know
//! `INKX` skips it and draws every glyph cut to its cells. Only R8 and
//! 1-bit strikes hold boxes; a color strike's glyphs fit their cells. A
//! glyph whose box would pass `SET_CHUNK_BYTES` holds none, and is drawn
//! cut to its cells.
//!
//! Format 2.0 wrote `INKX` records of 24 bytes, without `top` and
//! `height`, and its boxes were the cell's height. Format 2.1 adds the two
//! fields at the record's end. A 2.1 reader reads a 24-byte record as a box
//! of the cell's height. A 2.0 reader reads a 2.1 record's first six
//! fields, the `width` by cell-height rows at `offset`: for a box that
//! passes its cells to the side, it draws the glyph's ink cut at its row,
//! and a box that passes them only above or below it takes for a box of
//! the cells alone, which it refuses, so it refuses the whole set. The
//! console and the helper that writes its sets always come from one build
//! (ADR-1200 D15), so no 2.0 reader meets a 2.1 set there; a set the
//! console refuses draws in the built-in font.
//!
//! `CLUS` maps clusters, short sequences of scalar values, to glyphs drawn
//! for them whole: a cluster's key is `key length` scalars of the pool
//! from `key`, and its glyph lies `offset` bytes into its chunk, one or two
//! cells wide by `RUN_WIDE`, in its strike's cell and pixel format. A set
//! with no cluster has no `CLUS`, and a reader that does not know the
//! section skips it, so it added no version, as `INKX` itself did not.
//!
//! `STRK`'s strikes are sorted by cell height, width, script, style and
//! format, no two alike, so one cell may hold a 1-bit, an R8 and an RGBA
//! strike of each style in each script, their codepoints apart. A cell
//! size usually has a regular strike; a set the glyph helper sends for a
//! bold or italic ask holds only the strikes of the style asked for
//! (ADR-1200 D21), and a set it sends for a superscript or subscript ask
//! holds only the strikes of that script (ADR-1202 D11).
//!
//! A strike's script says where its glyphs sit in their cells (ADR-1202
//! D11): 0 for the normal glyphs, 1 for superscript glyphs (SGR 73) and 2
//! for subscript glyphs (SGR 74), each made small by the source and placed
//! in the whole cell. Format 2.2 gives the script the strike record's
//! 16 bits after the format, which formats 2.0 and 2.1 reserved as 0. A
//! 2.2 reader reads a 2.0 or 2.1 set's strikes as normal ones, since the
//! field is 0 there. A 2.0 or 2.1 reader refuses a reserved field that is
//! not 0, so it refuses a 2.2 set that holds a superscript or subscript
//! strike, whole, and reads a 2.2 set of normal strikes as its own. A
//! reader never draws a script strike's glyph for a normal cell. As with
//! `INKX`'s two fields, the console and the helper come from one build,
//! and a set the console refuses draws in the built-in font.
//!
//! A strike's lines are the underline's top row and thickness, the
//! strike-through's top row and thickness, and the overline's top row, in
//! rows from the cell's top, each inside the cell; the overline is as
//! thick as the underline. A normal strike's overline lies on row 0, and a
//! superscript or subscript strike's on the top row of its small glyph's
//! own box (ADR-1202 D8). Format 2.3 gives the overline the strike
//! record's 16 bits after the strike-through's thickness, which formats
//! 2.0 to 2.2 reserved as 0. A 2.3 reader reads an older set's overlines
//! on row 0, where every overline lay before 2.3. A 2.2 or older reader
//! refuses a reserved field that is not 0, so it refuses, whole, a 2.3 set
//! that holds a strike whose overline is not on row 0, which only a
//! superscript or subscript strike can hold, and reads a 2.3 set of normal
//! strikes as its own.
//!
//! The sections follow the header in the order the table lists them, with
//! no byte between them or after the last. A record size is at least the
//! size this version writes; a reader of this major version reads the
//! fields it knows and skips the rest, so a minor version can add fields at
//! a record's end and sections a reader skips. Reserved fields are 0.

use crate::reach::{REACH_CELLS, REACH_ROWS};

/// The file's first eight bytes.
pub(crate) const MAGIC: [u8; 8] = *b"VTGLASS\0";
/// The format's major version: a reader refuses any other. Version 2
/// dropped the chunk record's SHA-256: the format is the helper's wire
/// format, written to no file (ADR-1200 D2).
pub(crate) const MAJOR: u16 = 2;
/// The format's minor version: a reader takes any. Version 1 added the
/// ink box's top and height to each `INKX` record, version 2 a strike's
/// script, and version 3 a strike's overline.
pub(crate) const MINOR: u16 = 3;

pub(crate) const META: [u8; 4] = *b"META";
pub(crate) const STRK: [u8; 4] = *b"STRK";
pub(crate) const CMAP: [u8; 4] = *b"CMAP";
pub(crate) const POLY: [u8; 4] = *b"POLY";
pub(crate) const GLYF: [u8; 4] = *b"GLYF";
pub(crate) const CLUS: [u8; 4] = *b"CLUS";
pub(crate) const INKX: [u8; 4] = *b"INKX";

/// The magic, the two versions and the section count.
pub(crate) const PRELUDE_BYTES: u32 = 16;
/// A section table entry: tag, offset, length.
pub(crate) const SECTION_BYTES: u32 = 20;
/// A table's count and record size.
pub(crate) const TABLE_HEAD_BYTES: u32 = 8;

pub(crate) const STRIKE_RECORD: u32 = 24;
pub(crate) const RUN_RECORD: u32 = 16;
/// Six ranges' covered and total counts.
pub(crate) const COVERAGE_RECORD: u32 = 48;
pub(crate) const CHUNK_RECORD: u32 = 20;
pub(crate) const CLUSTER_RECORD: u32 = 20;
pub(crate) const INK_RECORD: u32 = 32;
/// The shortest `INKX` record a reader takes: format 2.0's, without the
/// box's top and height.
pub(crate) const INK_RECORD_MIN: u32 = 24;

/// An ink box's kind: a glyph of `GLYF`, or a cluster of `CLUS`.
pub(crate) const INK_GLYPH: u16 = 0;
pub(crate) const INK_CLUSTER: u16 = 1;

/// A run's flag: its glyphs are two cells wide.
pub(crate) const RUN_WIDE: u32 = 1;
/// A chunk's flag: it is stored as a raw deflate stream (RFC 1951).
pub(crate) const CHUNK_DEFLATED: u32 = 1;

/// Pixel formats. A 1-bit row is padded to a byte, its first pixel the
/// high bit; R8 is a byte of coverage a pixel; RGBA is four bytes a pixel,
/// the colors premultiplied by alpha. Format 3 is reserved for ADR-1300's
/// subpixel strikes, and a reader of this version refuses it.
pub(crate) const FORMAT_BITS: u8 = 0;
pub(crate) const FORMAT_R8: u8 = 1;
pub(crate) const FORMAT_RGBA: u8 = 2;

/// A strike's script (ADR-1202 D11): its glyphs normal, superscript or
/// subscript.
pub(crate) const SCRIPT_BASELINE: u16 = 0;
pub(crate) const SCRIPT_SUPER: u16 = 1;
pub(crate) const SCRIPT_SUB: u16 = 2;

/// Style bits: 0 is regular, 3 bold italic.
pub(crate) const STYLE_BOLD: u8 = 1;
pub(crate) const STYLE_ITALIC: u8 = 2;

/// A sprite range's source in `POLY`, in `Range::ALL`'s order.
pub(crate) const SOURCE_FONT: u8 = 0;
pub(crate) const SOURCE_SPRITES: u8 = 1;
pub(crate) const SOURCE_AUTO: u8 = 2;
pub(crate) const SOURCE_NONE: u8 = 3;

/// The bytes one glyph takes as stored, `cells` cells of `width` by
/// `height` in `format`; `None` for an unknown format or past `u32`.
pub(crate) fn glyph_bytes(format: u8, width: u32, height: u32, cells: u32) -> Option<u32> {
    let w = width.checked_mul(cells)?;
    let row = match format {
        FORMAT_BITS => w.div_ceil(8),
        FORMAT_R8 => w,
        FORMAT_RGBA => w.checked_mul(4)?,
        _ => return None,
    };
    row.checked_mul(height)
}

/// An ink box's place and size in pixels: `width` columns from `left`,
/// the offset of its first column from the left edge of its glyph's
/// first cell, and `height` rows from `top`, the offset of its first row
/// from the top of its glyph's row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InkRect {
    pub left: i64,
    pub top: i64,
    pub width: i64,
    pub height: i64,
}

impl InkRect {
    /// Whether the box spans a glyph `span` pixels across and down, in
    /// cells `cell` pixels across and down, passes it on one side at
    /// least, and reaches no further than [`REACH_CELLS`] cells past it on
    /// either side and [`REACH_ROWS`] rows above and below it (ADR-1302
    /// D1, ADR-1306 D1, D12).
    pub(crate) fn in_reach(self, cell: (i64, i64), span: (i64, i64)) -> bool {
        let across = cell.0.saturating_mul(i64::from(REACH_CELLS));
        let down = cell.1.saturating_mul(i64::from(REACH_ROWS));
        let right = self.left.saturating_add(self.width);
        let bottom = self.top.saturating_add(self.height);
        self.left <= 0
            && self.left.saturating_add(across) >= 0
            && right >= span.0
            && right <= span.0.saturating_add(across)
            && self.top <= 0
            && self.top.saturating_add(down) >= 0
            && bottom >= span.1
            && bottom <= span.1.saturating_add(down)
            && (self.left, right, self.top, bottom) != (0, span.0, 0, span.1)
    }

    /// Whether the box is one a color glyph may carry: a color emoji
    /// drawn in one cell `cell_width` pixels wide, which reaches at most 1
    /// pixel past each side of it and stays in its row (ADR-1302 D5). A
    /// glyph `wide` across two cells carries none.
    pub(crate) fn is_emoji_edge(self, cell: (i64, i64), wide: bool) -> bool {
        !wide
            && self.left >= -1
            && self.top >= 0
            && self.left.saturating_add(self.width) <= cell.0.saturating_add(1)
            && self.top.saturating_add(self.height) <= cell.1
    }
}

/// Whether `name` is a set name ADR-1200 D1 admits: 1 to 64 characters of
/// `A-Z a-z 0-9 . _ + -`, not starting with `.`.
pub(crate) fn valid_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-'))
}
