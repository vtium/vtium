//! The set reader (ADR-1200 D2, D13): a set's header and every section
//! but its glyph chunks read and checked once, and each chunk inflated the
//! first time a glyph is drawn from it, then kept as stored; a 1-bit glyph
//! is expanded to an 8-bit mask as it is drawn.

use std::fmt;
use std::sync::OnceLock;

use crate::bounds::{
    SET_BYTES_MAX, SET_CHUNKS_MAX, SET_META_BYTES_MAX, SET_RECORD_BYTES_MAX, SET_SECTIONS_MAX,
};
use crate::face::{Cell, Decorations, Style, Width};
use crate::glyph::{Format, Glyph};
use crate::policy::{Coverage, RangeCoverage, SpritePolicy};
use crate::script::{Origin, Script, Variant};
use crate::set::format::{
    CHUNK_RECORD, CLUS, CMAP, FORMAT_BITS, FORMAT_R8, FORMAT_RGBA, GLYF, INK_GLYPH, INKX, MAGIC,
    MAJOR, META, POLY, PRELUDE_BYTES, SECTION_BYTES, STRK, TABLE_HEAD_BYTES, glyph_bytes,
};
use crate::sprite::Range;
use crate::words;

mod parse;

use parse::{
    ClusterMap, InkMap, parse_clusters, parse_cmap, parse_index, parse_inks, parse_meta,
    parse_poly, parse_strikes,
};

/// Why a set was refused, or a chunk of it.
#[derive(Debug)]
#[non_exhaustive]
pub enum SetError {
    /// The set does not start with `VTGLASS\0`.
    NotSet,
    /// The set's major format version is not one this build reads.
    UnknownMajor(u16),
    /// The set ends before what its header or a table describes.
    Truncated,
    /// A count or size passes the named bound.
    Bound(&'static str),
    /// A section or record contradicts the format or itself.
    Malformed(&'static str),
    /// A strike's pixel format is one this build does not draw.
    UnknownFormat(u8),
    /// The chunk is not a deflate stream of exactly its decoded length.
    ChunkLength(usize),
}

impl fmt::Display for SetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SetError::NotSet => f.write_str(words::NOT_SET),
            SetError::UnknownMajor(v) => words::wrong_version(f, v, MAJOR),
            SetError::Truncated => f.write_str(words::SET_TRUNCATED),
            SetError::Bound(name) => words::set_passes(f, name),
            SetError::Malformed(why) => words::malformed_set(f, why),
            SetError::UnknownFormat(v) => words::unknown_format(f, v),
            SetError::ChunkLength(i) => words::chunk_length(f, i),
        }
    }
}

impl std::error::Error for SetError {}

/// How a strike's glyphs are stored in the file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PixelFormat {
    /// A bit a pixel, rows padded to a byte, expanded to an 8-bit mask
    /// as each glyph is drawn. Bitmap fonts.
    Bits,
    /// A byte of coverage a pixel. Outline fonts.
    R8,
    /// Four bytes a pixel, premultiplied. Color glyphs.
    Rgba,
}

impl PixelFormat {
    pub(crate) fn code(self) -> u8 {
        match self {
            PixelFormat::Bits => FORMAT_BITS,
            PixelFormat::R8 => FORMAT_R8,
            PixelFormat::Rgba => FORMAT_RGBA,
        }
    }

    fn from_code(code: u8) -> Result<PixelFormat, SetError> {
        match code {
            FORMAT_BITS => Ok(PixelFormat::Bits),
            FORMAT_R8 => Ok(PixelFormat::R8),
            FORMAT_RGBA => Ok(PixelFormat::Rgba),
            other => Err(SetError::UnknownFormat(other)),
        }
    }
}

/// One strike's description: what `STRK` holds for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StrikeInfo {
    pub style: Style,
    pub format: PixelFormat,
    /// Where its glyphs sit in their cells (ADR-1202 D11): normal glyphs,
    /// or superscript or subscript glyphs that the source made small and
    /// placed in the whole cell.
    pub script: Script,
    pub cell: Cell,
    /// The baseline's row from the cell's top.
    pub baseline: u32,
    pub decorations: Decorations,
    pub glyph_count: u32,
}

/// A run of codepoints whose glyphs are consecutive and of one width.
#[derive(Clone, Copy, Debug)]
struct Run {
    first: u32,
    len: u32,
    glyph: u32,
}

/// A run that brought glyphs into the strike: where they lie in its glyph
/// bytes.
#[derive(Clone, Copy, Debug)]
struct Span {
    glyph: u32,
    len: u32,
    wide: bool,
    stored: u64,
}

struct Strike {
    info: StrikeInfo,
    runs: Vec<Run>,
    spans: Vec<Span>,
    /// The bytes of its glyphs as stored.
    stored: u64,
    coverage: Coverage,
    /// The strike's chunks, `[first, end)` of the set's.
    chunks: (usize, usize),
    /// The strike's clusters, `[first, end)` of the set's.
    clusters: (usize, usize),
}

/// A chunk's index entry, with where it starts in its strike's glyph
/// bytes.
struct Chunk {
    offset: u64,
    stored: u32,
    decoded: u32,
    deflated: bool,
    strike: usize,
    start: u64,
}

/// Where the chunks' bytes are.
enum Bytes {
    /// Compiled in: a built-in set.
    Static(&'static [u8]),
    /// The whole set, held in memory.
    Owned(Vec<u8>),
}

/// A chunk once read: its bytes in memory, or `None` when it did not
/// decode.
type Loaded = OnceLock<Option<Box<[u8]>>>;

/// A vitrified set: its provenance, strikes, maps and sprite policy, held
/// in memory once checked, and its glyph chunks, each decoded the first
/// time a glyph is drawn from it and kept.
pub struct Set {
    version: (u16, u16),
    meta: String,
    policy: SpritePolicy,
    strikes: Vec<Strike>,
    chunks: Vec<Chunk>,
    clusters: ClusterMap,
    inks: InkMap,
    bytes: Bytes,
    loaded: Box<[Loaded]>,
    fault: OnceLock<SetError>,
}

impl fmt::Debug for Set {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Set")
            .field("name", &self.name())
            .field("version", &self.version)
            .field("strikes", &self.strikes.len())
            .field("chunks", &self.chunks.len())
            .finish()
    }
}

/// Little-endian fields read from the front of a slice.
struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], SetError> {
        if n > self.0.len() {
            return Err(SetError::Truncated);
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], SetError> {
        self.take(N)?.try_into().map_err(|_| SetError::Truncated)
    }

    fn u8(&mut self) -> Result<u8, SetError> {
        Ok(u8::from_le_bytes(self.array()?))
    }

    fn u16(&mut self) -> Result<u16, SetError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    fn u32(&mut self) -> Result<u32, SetError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn u64(&mut self) -> Result<u64, SetError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    /// A table's count, checked against `bound`, and its record size,
    /// at least `known`: the count and each record as a cursor holding
    /// exactly the fields this version knows.
    fn table(
        &mut self,
        bound: u32,
        bound_name: &'static str,
        known: u32,
    ) -> Result<(u32, usize), SetError> {
        let count = self.u32()?;
        let size = self.u32()?;
        if count > bound {
            return Err(SetError::Bound(bound_name));
        }
        if size < known {
            return Err(SetError::Malformed(words::RECORD_SMALLER_THAN_FIELDS));
        }
        if size > SET_RECORD_BYTES_MAX {
            return Err(SetError::Bound("SET_RECORD_BYTES_MAX"));
        }
        Ok((count, usize_of(size)?))
    }

    /// The next record of `size` bytes, as a cursor over its fields.
    fn record(&mut self, size: usize) -> Result<Cursor<'a>, SetError> {
        Ok(Cursor(self.take(size)?))
    }

    fn end(&self) -> Result<(), SetError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(SetError::Malformed(words::BYTES_AFTER_SECTION_LAST_RECORD))
        }
    }
}

fn usize_of(n: impl TryInto<usize>) -> Result<usize, SetError> {
    n.try_into().map_err(|_| SetError::Bound("usize"))
}

fn add(a: u64, b: u64) -> Result<u64, SetError> {
    a.checked_add(b)
        .ok_or(SetError::Malformed(words::OFFSET_PAST_U64))
}

fn mul(a: u64, b: u64) -> Result<u64, SetError> {
    a.checked_mul(b)
        .ok_or(SetError::Malformed(words::OFFSET_PAST_U64))
}

/// The header: versions and the section table.
struct Header {
    version: (u16, u16),
    sections: Vec<([u8; 4], u64, u64)>,
}

impl Header {
    /// The header's length from its first 16 bytes, checking the magic
    /// and the major version.
    fn len(prelude: &[u8]) -> Result<usize, SetError> {
        let mut c = Cursor(prelude);
        if c.array::<8>().ok() != Some(MAGIC) {
            return Err(SetError::NotSet);
        }
        let major = c.u16()?;
        if major != MAJOR {
            return Err(SetError::UnknownMajor(major));
        }
        let _minor = c.u16()?;
        let count = c.u32()?;
        if count > SET_SECTIONS_MAX {
            return Err(SetError::Bound("SET_SECTIONS_MAX"));
        }
        usize_of(PRELUDE_BYTES.saturating_add(count.saturating_mul(SECTION_BYTES)))
    }

    /// The header, from bytes that hold it, of a file `file_len` long:
    /// the sections must follow it in order and fill the file.
    fn parse(bytes: &[u8], file_len: u64) -> Result<Header, SetError> {
        let len = Header::len(bytes)?;
        let mut c = Cursor(bytes);
        c.take(8)?;
        let version = (c.u16()?, c.u16()?);
        let count = c.u32()?;
        let mut at = u64::try_from(len).map_err(|_| SetError::Truncated)?;
        let mut sections = Vec::new();
        for _ in 0..count {
            let tag = c.array::<4>()?;
            let (offset, length) = (c.u64()?, c.u64()?);
            if offset != at {
                return Err(SetError::Malformed(
                    words::SECTIONS_PACKED_ORDER_AFTER_HEADER,
                ));
            }
            at = add(at, length)?;
            if sections.iter().any(|&(t, _, _)| t == tag) {
                return Err(SetError::Malformed(words::SECTION_LISTED_TWICE));
            }
            sections.push((tag, offset, length));
        }
        if at < file_len {
            return Err(SetError::Malformed(words::BYTES_AFTER_LAST_SECTION));
        }
        if at > file_len {
            return Err(SetError::Truncated);
        }
        for tag in [META, STRK, CMAP, POLY, GLYF] {
            if !sections.iter().any(|&(t, _, _)| t == tag) {
                return Err(SetError::Malformed(words::REQUIRED_SECTION_MISSING));
            }
        }
        Ok(Header { version, sections })
    }

    fn section(&self, tag: [u8; 4]) -> Result<(u64, u64), SetError> {
        self.sections
            .iter()
            .find(|&&(t, _, _)| t == tag)
            .map(|&(_, o, l)| (o, l))
            .ok_or(SetError::Malformed(words::REQUIRED_SECTION_MISSING))
    }
}

/// The sections a set is checked from: every one but `GLYF`'s chunk
/// bytes, which stay where [`Bytes`] says.
struct Parts<'a> {
    version: (u16, u16),
    meta: &'a [u8],
    strk: &'a [u8],
    cmap: &'a [u8],
    poly: &'a [u8],
    /// `GLYF`'s head and chunk index.
    index: &'a [u8],
    glyf: (u64, u64),
    /// `CLUS` but its chunks' bytes, and where it lies, when the set has
    /// one.
    clus: Option<(&'a [u8], (u64, u64))>,
    /// `INKX` but its chunks' bytes, and where it lies, when the set has
    /// one.
    inkx: Option<(&'a [u8], (u64, u64))>,
}

/// The length of `GLYF`'s head and index, from its first 8 bytes.
fn index_len(head: &[u8]) -> Result<u64, SetError> {
    let mut c = Cursor(head);
    let (count, size) = c.table(SET_CHUNKS_MAX, "SET_CHUNKS_MAX", CHUNK_RECORD)?;
    add(
        u64::from(TABLE_HEAD_BYTES),
        mul(
            u64::from(count),
            u64::try_from(size).map_err(|_| SetError::Truncated)?,
        )?,
    )
}

impl Set {
    /// Reads and checks a whole set held in memory: every bound, every
    /// table and the chunk index. Each chunk is decoded when a glyph is
    /// first drawn from it, or by the tests' check of every chunk.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Set, SetError> {
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > u64::from(SET_BYTES_MAX) {
            return Err(SetError::Bound("SET_BYTES_MAX"));
        }
        let mut set = {
            let parts = Set::split(&bytes)?;
            Set::build(&parts)?
        };
        set.bytes = Bytes::Owned(bytes);
        Ok(set)
    }

    /// A built-in set, compiled into the binary.
    pub(crate) fn from_static(bytes: &'static [u8]) -> Result<Set, SetError> {
        let parts = Set::split(bytes)?;
        let mut set = Set::build(&parts)?;
        set.bytes = Bytes::Static(bytes);
        Ok(set)
    }

    /// The sections of a whole set in memory.
    fn split(bytes: &[u8]) -> Result<Parts<'_>, SetError> {
        let file_len = u64::try_from(bytes.len()).map_err(|_| SetError::Truncated)?;
        let header = Header::parse(bytes, file_len)?;
        let get = |tag| -> Result<&[u8], SetError> {
            let (offset, len) = header.section(tag)?;
            let start = usize_of(offset)?;
            let end = usize_of(add(offset, len)?)?;
            bytes.get(start..end).ok_or(SetError::Truncated)
        };
        let glyf = get(GLYF)?;
        let index = glyf
            .get(..usize_of(index_len(glyf)?)?)
            .ok_or(SetError::Truncated)?;
        Ok(Parts {
            version: header.version,
            meta: get(META)?,
            strk: get(STRK)?,
            cmap: get(CMAP)?,
            poly: get(POLY)?,
            index,
            glyf: header.section(GLYF)?,
            clus: match header.section(CLUS) {
                Ok(at) => Some((get(CLUS)?, at)),
                Err(_) => None,
            },
            inkx: match header.section(INKX) {
                Ok(at) => Some((get(INKX)?, at)),
                Err(_) => None,
            },
        })
    }

    /// Checks every section and builds the set, its chunks not yet read.
    fn build(parts: &Parts<'_>) -> Result<Set, SetError> {
        if parts.meta.len() > usize_of(SET_META_BYTES_MAX)? {
            return Err(SetError::Bound("SET_META_BYTES_MAX"));
        }
        let meta = parse_meta(parts.meta)?;
        let mut strikes = parse_strikes(parts.strk)?;
        parse_cmap(parts.cmap, &mut strikes)?;
        let policy = parse_poly(parts.poly, &mut strikes)?;
        let mut chunks = parse_index(parts.index, parts.glyf, &mut strikes)?;
        let clusters = match parts.clus {
            Some((bytes, at)) => {
                let (map, more) = parse_clusters(bytes, at, &mut strikes, chunks.len())?;
                chunks.extend(more);
                if u32::try_from(chunks.len()).map_or(true, |n| n > SET_CHUNKS_MAX) {
                    return Err(SetError::Bound("SET_CHUNKS_MAX"));
                }
                map
            }
            None => ClusterMap::default(),
        };
        let inks = match parts.inkx {
            Some((bytes, at)) => {
                let (map, more) = parse_inks(bytes, at, &strikes, &clusters, chunks.len())?;
                chunks.extend(more);
                if u32::try_from(chunks.len()).map_or(true, |n| n > SET_CHUNKS_MAX) {
                    return Err(SetError::Bound("SET_CHUNKS_MAX"));
                }
                map
            }
            None => InkMap::default(),
        };
        let loaded = chunks.iter().map(|_| OnceLock::new()).collect();
        Ok(Set {
            version: parts.version,
            meta,
            policy,
            strikes,
            chunks,
            clusters,
            inks,
            bytes: Bytes::Static(&[]),
            loaded,
            fault: OnceLock::new(),
        })
    }

    /// The set's name, from its provenance.
    pub fn name(&self) -> &str {
        self.meta_values("name").next().unwrap_or_default()
    }

    /// The provenance's `key=value` lines, in order.
    pub fn meta(&self) -> impl Iterator<Item = (&str, &str)> {
        self.meta.lines().filter_map(|l| l.split_once('='))
    }

    /// Every value of `key` in the provenance, in order.
    pub fn meta_values<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.meta().filter(move |(k, _)| *k == key).map(|(_, v)| v)
    }

    /// The format's major and minor version the set was written in.
    pub fn version(&self) -> (u16, u16) {
        self.version
    }

    /// The sprite policy the set was built with.
    pub fn policy(&self) -> SpritePolicy {
        self.policy
    }

    /// Each strike, sorted by cell height, then width, then style, then
    /// format.
    pub fn strikes(&self) -> impl Iterator<Item = StrikeInfo> + '_ {
        self.strikes.iter().map(|s| s.info)
    }

    /// The distinct cell sizes its strikes are of, of any style, smallest
    /// first.
    pub fn cells(&self) -> Vec<Cell> {
        let mut cells: Vec<Cell> = Vec::new();
        for s in &self.strikes {
            if cells.last() != Some(&s.info.cell) {
                cells.push(s.info.cell);
            }
        }
        cells
    }

    /// Each cluster `CLUS` maps, with its strike's cell and style, strike
    /// after strike, each strike's sorted by key.
    pub fn clusters(&self) -> impl Iterator<Item = (Cell, Style, Vec<char>)> + '_ {
        self.strike_clusters()
            .map(|(info, key)| (info.cell, info.style, key))
    }

    /// Each cluster `CLUS` maps, with its whole strike's description, its
    /// script among it (ADR-1202 D11), as [`Set::clusters`] lists them.
    pub fn strike_clusters(&self) -> impl Iterator<Item = (StrikeInfo, Vec<char>)> + '_ {
        self.strikes.iter().flat_map(|s| {
            (s.clusters.0..s.clusters.1).filter_map(|i| {
                let key = self.clusters.key_of(i)?;
                Some((s.info, key))
            })
        })
    }

    /// How many glyph chunks are held in memory.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn loaded_chunks(&self) -> usize {
        self.loaded
            .iter()
            .filter(|l| l.get().is_some_and(Option::is_some))
            .count()
    }

    /// The first chunk that did not decode since the set was read, if
    /// any: its glyphs draw as missing ones.
    pub fn fault(&self) -> Option<&SetError> {
        self.fault.get()
    }

    /// Decodes every chunk without keeping it: the whole set's check.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn check_chunks(&self) -> Result<(), SetError> {
        (0..self.chunks.len()).try_for_each(|i| self.decode(i).map(drop))
    }

    /// Chunk `i` read and inflated.
    fn decode(&self, i: usize) -> Result<Box<[u8]>, SetError> {
        let chunk = self
            .chunks
            .get(i)
            .ok_or(SetError::Malformed(words::NO_SUCH_CHUNK))?;
        let stored = usize_of(chunk.stored)?;
        let read_slice = |all: &[u8]| -> Result<Vec<u8>, SetError> {
            let start = usize_of(chunk.offset)?;
            all.get(start..start.saturating_add(stored))
                .map(<[u8]>::to_vec)
                .ok_or(SetError::Truncated)
        };
        let bytes = match &self.bytes {
            Bytes::Static(all) => read_slice(all)?,
            Bytes::Owned(all) => read_slice(all)?,
        };
        let decoded = usize_of(chunk.decoded)?;
        let bytes = if chunk.deflated {
            miniz_oxide::inflate::decompress_to_vec_with_limit(&bytes, decoded)
                .ok()
                .filter(|d| d.len() == decoded)
                .ok_or(SetError::ChunkLength(i))?
        } else {
            bytes
        };
        Ok(bytes.into_boxed_slice())
    }

    /// Chunk `i` in memory, read the first time it is asked for.
    fn chunk(&self, i: usize) -> Option<&[u8]> {
        self.loaded
            .get(i)?
            .get_or_init(|| match self.decode(i) {
                Ok(bytes) => Some(bytes),
                Err(e) => {
                    let _ = self.fault.set(e);
                    None
                }
            })
            .as_deref()
    }

    /// The strike that draws `cp` at `cell` in `variant`, and how the
    /// style it lacks is drawn ([`Synth`]): the style's own strike in the
    /// variant's script, else the regular one in that script, widened for
    /// bold and, where it is 1-bit, sheared for italic after the widening
    /// (ADR-1302 D4). Bold italic with no strike of its own is the regular
    /// glyph widened and sheared, never a bold or an italic strike drawn in
    /// the other style (the maintainer, 2026-11-04). Of a style's strikes,
    /// one a pixel format, the one that maps `cp` draws it. A strike lacking
    /// `cp` passes it on, so a style drawn from fewer sources than the
    /// regular falls back to the regular glyphs (ADR-1200 D1, `style=`). A
    /// strike of another script never draws it: a superscript strike's
    /// glyph is small and placed for a superscript cell (ADR-1202 D11).
    fn strike_for(&self, cell: Cell, variant: Variant, cp: u32) -> Option<(&Strike, Synth)> {
        self.strike_by(cell, variant, |k| k.run(cp).is_some())
    }

    /// The strike [`Set::strike_for`] picks, of those `holds` takes.
    fn strike_by(
        &self,
        cell: Cell,
        variant: Variant,
        holds: impl Fn(&Strike) -> bool,
    ) -> Option<(&Strike, Synth)> {
        let find = |bold: bool, italic: bool| {
            self.strikes.iter().find(|k| {
                k.info.cell == cell
                    && k.info.script == variant.script
                    && k.info.style == Style { bold, italic }
                    && holds(k)
            })
        };
        let Style { bold, italic } = variant.style;
        if let Some(own) = find(bold, italic) {
            return Some((own, Synth::of(own, false, false)));
        }
        let regular = find(false, false)?;
        Some((regular, Synth::of(regular, bold, italic)))
    }

    /// Every regular strike of normal glyphs, in order.
    fn regulars(&self) -> impl Iterator<Item = &Strike> {
        self.strikes
            .iter()
            .filter(|k| k.info.style == Style::default() && k.info.script == Script::Baseline)
    }

    /// The regular strikes for `cell`, one a pixel format, their
    /// codepoints apart: 1-bit glyphs from bitmap sources, R8 from outline
    /// fonts, RGBA from color fonts.
    fn regular(&self, cell: Cell) -> impl Iterator<Item = &Strike> {
        self.regulars().filter(move |k| k.info.cell == cell)
    }

    /// Whether the set maps `c` at `cell`.
    pub(crate) fn has(&self, cell: Cell, c: char) -> bool {
        self.regular(cell).any(|s| s.run(u32::from(c)).is_some())
    }

    /// The same strike lookup as drawing, without decoding the glyph.
    pub(crate) fn has_style(&self, cell: Cell, c: char, style: Style) -> bool {
        self.strike_for(cell, style.into(), u32::from(c)).is_some()
    }

    /// The regular strikes' coverage of `range` at `cell`, summed.
    pub(crate) fn coverage(&self, cell: Cell, range: Range) -> Option<RangeCoverage> {
        self.regular(cell)
            .map(|s| s.coverage.get(range))
            .reduce(|a, b| RangeCoverage {
                covered: a.covered.saturating_add(b.covered).min(a.total),
                total: a.total,
            })
    }

    /// The first regular strike's decorations at `cell`, else, in a set
    /// that holds only another style's or another script's strikes there,
    /// the first of those.
    pub(crate) fn decorations(&self, cell: Cell) -> Option<Decorations> {
        let strike = self
            .regular(cell)
            .next()
            .or_else(|| self.strikes.iter().find(|k| k.info.cell == cell))?;
        Some(strike.info.decorations)
    }

    /// The lines the strikes of `script` at `cell` report, as the glyph
    /// helper's superscript and subscript strikes report them (ADR-1202
    /// D8): the regular style's first, else another style's. `None` for
    /// the baseline and while the set holds no strike of `script` there.
    pub(crate) fn script_decorations(&self, cell: Cell, script: Script) -> Option<Decorations> {
        if script == Script::Baseline {
            return None;
        }
        let of = |k: &&Strike| k.info.cell == cell && k.info.script == script;
        let strike = self
            .strikes
            .iter()
            .filter(of)
            .find(|k| k.info.style == Style::default())
            .or_else(|| self.strikes.iter().find(of))?;
        Some(strike.info.decorations)
    }

    /// How many cells `c`'s regular glyph at `cell` spans, as its strike's
    /// map marks it, read without decoding the glyph's chunk; `None` when
    /// the set lacks it.
    pub(crate) fn advance(&self, cell: Cell, c: char) -> Option<Width> {
        let cp = u32::from(c);
        let (strike, _) = self.strike_for(cell, Style::default().into(), cp)?;
        let at = strike.locate(&self.chunks, strike.index(cp)?)?;
        Some(if at.wide { Width::Wide } else { Width::Narrow })
    }

    /// The glyph for `c` at `cell`, drawn at `scale`; `None` when the set
    /// lacks it or its chunk does not decode.
    pub(crate) fn draw(&self, cell: Cell, c: char, style: Style, scale: u32) -> Option<Glyph> {
        self.draw_variant(cell, c, style.into(), scale)
    }

    /// The glyph for `c` at `cell` in `variant`, drawn at `scale`, from a
    /// strike of the variant's script alone (ADR-1202 D11); `None` when
    /// the set holds no such glyph or its chunk does not decode.
    pub(crate) fn draw_variant(
        &self,
        cell: Cell,
        c: char,
        variant: Variant,
        scale: u32,
    ) -> Option<Glyph> {
        let (strike, synth) = self.strike_for(cell, variant, u32::from(c))?;
        let index = strike.index(u32::from(c))?;
        self.draw_index(strike, index, synth, scale)
    }

    /// The glyph `CLUS` maps `cluster` to at `cell`, drawn at `scale`,
    /// from a strike chosen as [`Set::draw`] chooses one; `None` when the
    /// set maps no such cluster, or its chunk fails its check.
    pub(crate) fn cluster(
        &self,
        cell: Cell,
        cluster: &[char],
        style: Style,
        scale: u32,
    ) -> Option<Glyph> {
        self.cluster_variant(cell, cluster, style.into(), scale)
    }

    /// [`Set::cluster`] in `variant`, from a strike of its script alone.
    pub(crate) fn cluster_variant(
        &self,
        cell: Cell,
        cluster: &[char],
        variant: Variant,
        scale: u32,
    ) -> Option<Glyph> {
        let (strike, synth) = self.strike_by(cell, variant, |k| {
            self.clusters.find(k.clusters, cluster).is_some()
        })?;
        let at = self.clusters.find(strike.clusters, cluster)?;
        self.draw_at(strike, &at, synth, scale)
    }

    /// Glyph 0 of the first regular strike at `cell` that holds a glyph,
    /// drawn when the set holds neither U+25A1 nor `?`.
    pub(crate) fn last_resort(&self, cell: Cell, style: Style, scale: u32) -> Option<Glyph> {
        let strike = self.regular(cell).find(|s| s.info.glyph_count > 0)?;
        self.draw_index(
            strike,
            0,
            Synth::of(strike, style.bold, style.italic),
            scale,
        )
    }

    /// What the glyph for `c` at `cell` in `style` is made from, at
    /// `scale` (ADR-1202 D4, D7), or for the last resort when `c` is
    /// `None`: a 1-bit strike's glyph is a bitmap whose own box is the
    /// whole glyph, sheared about the strike's baseline, with the bold and
    /// italic that the strike draws by widening and shearing left to the
    /// small glyph; any other strike's is smooth. `None` when the set
    /// lacks the glyph.
    pub(crate) fn origin(
        &self,
        cell: Cell,
        c: Option<char>,
        style: Style,
        scale: u32,
    ) -> Option<Origin> {
        let (strike, synth) = match c {
            Some(c) => self.strike_for(cell, style.into(), u32::from(c))?,
            None => {
                let strike = self.regular(cell).find(|s| s.info.glyph_count > 0)?;
                (strike, Synth::of(strike, style.bold, style.italic))
            }
        };
        if strike.info.format != PixelFormat::Bits {
            return Some(Origin::default());
        }
        let baseline = strike.info.baseline.saturating_mul(scale.max(1));
        let synth = Style {
            bold: synth.widen,
            italic: synth.slant,
        };
        Some(Origin::bitmap(baseline, synth))
    }

    /// Glyph `glyph` of `strike` drawn at `scale`, a 1-bit glyph expanded
    /// to a mask of 0 and 255 (ADR-1200 D13), in the style `synth` draws:
    /// bold widened, a pixel set when it or its left neighbour in the same
    /// cell is, as vtium-font's bitmap faces widen, and italic sheared after
    /// the widening.
    fn draw_index(&self, strike: &Strike, glyph: u32, synth: Synth, scale: u32) -> Option<Glyph> {
        let at = strike.locate(&self.chunks, glyph)?;
        self.draw_at(strike, &at, synth, scale)
    }

    /// The glyph of `strike` that lies `at`, drawn as
    /// [`Set::draw_index`] draws one, with its ink box when `INKX` gives
    /// it one (ADR-1302 D6), drawn at the same scale and widened inside
    /// the box. A glyph sheared for italic is sheared at the strike's own
    /// size about the strike's baseline and then scaled, and carries the
    /// ink box the shear gives it; a glyph that already carries a box is
    /// drawn upright, since its box was placed for the glyph as it is.
    fn draw_at(&self, strike: &Strike, at: &Located, synth: Synth, scale: u32) -> Option<Glyph> {
        if synth.slant {
            let upright = Synth {
                slant: false,
                ..synth
            };
            let small = self.draw_at(strike, at, upright, 1)?;
            if small.ink().is_none() {
                return crate::italic::sheared(&small, strike.info.baseline, scale);
            }
            return self.draw_at(strike, at, upright, scale);
        }
        let widen = synth.widen;
        let info = strike.info;
        let cells = if at.wide { 2 } else { 1 };
        let w = info.cell.width.checked_mul(cells)?;
        let len = usize_of(strike.size(at.wide)?).ok()?;
        let chunk = self.chunk(at.chunk)?;
        let start = usize_of(at.offset).ok()?;
        let src = chunk.get(start..start.checked_add(len)?)?;
        let scale = scale.max(1);
        let (format, pixels) = paint(
            info,
            src,
            (w, info.cell.height),
            Some(info.cell.width),
            widen,
            scale,
        )?;
        let glyph = Glyph::from_pixels(
            w.checked_mul(scale)?,
            info.cell.height.checked_mul(scale)?,
            format,
            pixels,
        )?
        .with_cells(if at.wide { Width::Wide } else { Width::Narrow });
        let number = self.strikes.iter().position(|k| std::ptr::eq(k, strike))?;
        let Some(ink) = self.inks.find(number, at.key) else {
            return Some(glyph);
        };
        // a record written without the box's height gives the cell's
        let height = ink.height.unwrap_or(info.cell.height);
        let ink_src = (|| {
            let offset = u32::try_from(ink.offset).ok()?;
            let (start, n) =
                parse::ink_span(info.format.code(), (ink.top, ink.width, height), offset)?;
            let chunk = self.chunk(ink.chunk)?;
            let start = usize_of(start).ok()?;
            chunk.get(start..start.checked_add(usize_of(n).ok()?)?)
        })();
        // a box that does not decode leaves the glyph cut to its cells
        let Some((_, box_pixels)) =
            ink_src.and_then(|src| paint(info, src, (ink.width, height), None, widen, scale))
        else {
            return Some(glyph);
        };
        let scaled = i32::try_from(scale).ok()?;
        let (left, top) = (ink.left.checked_mul(scaled)?, ink.top.checked_mul(scaled)?);
        let (width, height) = (ink.width.checked_mul(scale)?, height.checked_mul(scale)?);
        glyph
            .clone()
            .with_ink((left, top), (width, height), box_pixels)
            .or(Some(glyph))
    }
}

/// How a strike's glyph is drawn for a style the strike does not hold:
/// bold widened by a pixel, and italic sheared (ADR-1302 D4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Synth {
    widen: bool,
    slant: bool,
}

impl Synth {
    /// `strike` drawn widened when `widen` asks, and sheared when `italic`
    /// is asked of a 1-bit strike that is not itself italic. An R8 or
    /// RGBA strike is never sheared: an outline's slant is the helper's,
    /// drawn before it is rasterised, and color glyphs never lean.
    fn of(strike: &Strike, widen: bool, italic: bool) -> Synth {
        Synth {
            widen,
            slant: italic && !strike.info.style.italic && strike.info.format == PixelFormat::Bits,
        }
    }
}

/// The pixels of `src`, `w` pixels of `info`'s format a row over `h`
/// rows, drawn at `scale` as a mask or RGBA: a 1-bit pixel
/// expanded to 0 or 255 (ADR-1200 D13), and bold widened when `widen`
/// asks, a pixel set when it or its left neighbour is, within each cell
/// of `cell` pixels when `cell` is given, else within the whole row.
fn paint(
    info: StrikeInfo,
    src: &[u8],
    (w, h): (u32, u32),
    cell: Option<u32>,
    widen: bool,
    scale: u32,
) -> Option<(Format, Vec<u8>)> {
    let row = src.len().checked_div(usize_of(h).ok()?)?;
    let out_w = w.checked_mul(scale)?;
    let out_h = h.checked_mul(scale)?;
    let format = match info.format {
        PixelFormat::Rgba => Format::Rgba,
        PixelFormat::Bits | PixelFormat::R8 => Format::Mask,
    };
    // the pixel at `x` of `line` in the strike's format, as mask or RGBA
    // bytes
    let pixel = |line: &[u8], x: u32| -> Option<[u8; 4]> {
        let x = usize_of(x).ok()?;
        match info.format {
            PixelFormat::Bits => {
                let byte = line.get(x / 8)?;
                let on = byte >> 7usize.saturating_sub(x % 8) & 1 != 0;
                Some([if on { 0xff } else { 0 }; 4])
            }
            PixelFormat::R8 => Some([*line.get(x)?; 4]),
            PixelFormat::Rgba => line.get(x.checked_mul(4)?..)?.first_chunk().copied(),
        }
    };
    let bpp = usize_of(format.bytes_per_pixel()).ok()?;
    let mut pixels = Vec::with_capacity(
        usize_of(out_w.saturating_mul(out_h))
            .ok()?
            .saturating_mul(bpp),
    );
    for y in 0..out_h {
        let sy = usize_of(y.checked_div(scale)?).ok()?;
        let line = src.get(sy.checked_mul(row)?..)?.get(..row)?;
        for x in 0..out_w {
            let sx = x.checked_div(scale)?;
            let p = pixel(line, sx)?;
            if format == Format::Mask {
                let inside = match cell {
                    Some(cw) => sx.checked_rem(cw)? != 0,
                    None => sx != 0,
                };
                let left = (widen && inside)
                    .then(|| pixel(line, sx.checked_sub(1)?))
                    .flatten();
                pixels.push(left.map_or(p[0], |l| p[0].max(l[0])));
            } else {
                pixels.extend_from_slice(&p);
            }
        }
    }
    Some((format, pixels))
}

/// Where a glyph lies: its chunk and its offset in the chunk.
struct Located {
    chunk: usize,
    offset: u64,
    wide: bool,
    /// The kind and number `INKX` finds its ink box by: a glyph of
    /// `GLYF`, or a cluster of `CLUS`.
    key: (u16, u32),
}

impl Strike {
    /// The run holding codepoint `cp`.
    fn run(&self, cp: u32) -> Option<&Run> {
        let i = self
            .runs
            .partition_point(|r| r.first <= cp)
            .checked_sub(1)?;
        self.runs
            .get(i)
            .filter(|r| cp.wrapping_sub(r.first) < r.len)
    }

    /// The glyph codepoint `cp` draws.
    fn index(&self, cp: u32) -> Option<u32> {
        let r = self.run(cp)?;
        r.glyph.checked_add(cp.checked_sub(r.first)?)
    }

    /// Where glyph `glyph` lies among `chunks`, the set's.
    fn locate(&self, chunks: &[Chunk], glyph: u32) -> Option<Located> {
        let i = self
            .spans
            .partition_point(|s| s.glyph <= glyph)
            .checked_sub(1)?;
        let span = self.spans.get(i)?;
        let k = u64::from(glyph.checked_sub(span.glyph)?);
        if k >= u64::from(span.len) {
            return None;
        }
        let size = self.size(span.wide)?;
        let at = span.stored.checked_add(k.checked_mul(size)?)?;
        let (first, end) = self.chunks;
        let mine = chunks.get(first..end)?;
        let c = mine.partition_point(|c| c.start <= at).checked_sub(1)?;
        let chunk = mine.get(c)?;
        Some(Located {
            chunk: first.checked_add(c)?,
            offset: at.checked_sub(chunk.start)?,
            wide: span.wide,
            key: (INK_GLYPH, glyph),
        })
    }

    /// A glyph's bytes as stored, one cell or two wide.
    fn size(&self, wide: bool) -> Option<u64> {
        let info = self.info;
        let cells = if wide { 2 } else { 1 };
        glyph_bytes(info.format.code(), info.cell.width, info.cell.height, cells).map(u64::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{SET_RECORD_BYTES_MAX, SET_RUNS_MAX, SET_STRIKES_MAX};

    // The map a set can make the reader hold: 36 bytes a run, a run and
    // the glyph span it may bring in, so at most 9 MiB at SET_RUNS_MAX, and
    // CMAP's bytes while they are read, at most 16,777,352 (the crate's
    // README, Bounds)
    #[test]
    fn the_map_stays_within_its_figures() {
        let per_run = size_of::<Run>() + size_of::<Span>();
        assert_eq!(per_run, 36);
        let runs = usize::try_from(SET_RUNS_MAX).unwrap_or(usize::MAX);
        assert_eq!(per_run * runs, 9 << 20);
        let cmap = 8 + 4 * SET_STRIKES_MAX + SET_RUNS_MAX * SET_RECORD_BYTES_MAX;
        assert_eq!(cmap, 16_777_352);
    }
}
