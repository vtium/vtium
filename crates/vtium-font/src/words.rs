//! What vtium-font says: why a PSF font, a gzipped font, a vitrified font
//! set or a layer's file does not load, and why vtium cannot write a font
//! set. The console logs them, and check-config and vtium-config show
//! them beside the font they name.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.

use std::fmt;

/// A font file vtium cannot read, with the system's error `e`.
pub fn cannot_read_font(f: &mut fmt::Formatter<'_>, e: impl fmt::Display) -> fmt::Result {
    write!(f, "cannot read the font: {e}")
}

/// A font file that is neither a PSF font nor a raw font of 256 glyphs
/// `RAW_HEIGHT_MAX` rows tall at most, given as `raw_height_max`.
pub fn not_psf(f: &mut fmt::Formatter<'_>, raw_height_max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "not a PSF font, and not a raw font of 256*N bytes, 0 < N <= {raw_height_max}"
    )
}

/// A PSF font whose header is wrong, as `why` says.
pub fn bad_psf_header(f: &mut fmt::Formatter<'_>, why: impl fmt::Display) -> fmt::Result {
    write!(f, "bad PSF header: {why}")
}

/// A PSF font shorter than its header says.
pub const FONT_TRUNCATED: &str = "the font file is shorter than the size specified in its header";

/// A font file larger than `psf_bytes_max` bytes, or than `gzip_bytes_max`
/// bytes gzipped.
pub fn font_too_large(
    f: &mut fmt::Formatter<'_>,
    psf_bytes_max: impl fmt::Display,
    gzip_bytes_max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "the font is larger than {psf_bytes_max} bytes, or than {gzip_bytes_max} gzipped"
    )
}

/// A PSF font whose unicode table maps more than `psf_entries_max`
/// codepoints.
pub fn too_many_codepoints(
    f: &mut fmt::Formatter<'_>,
    psf_entries_max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "the font's unicode table maps more than {psf_entries_max} codepoints"
    )
}

/// A gzipped PSF font, in a build without the gzip feature.
pub const NO_GZIP: &str = "compressed PSF fonts need the gzip feature, which this build leaves out";

/// A gzipped PSF font that does not decompress, as `why` says.
pub fn bad_gzip_font(f: &mut fmt::Formatter<'_>, why: impl fmt::Display) -> fmt::Result {
    write!(f, "bad gzip font: {why}")
}

/// Why a PSF header is wrong: its glyph size is not what its width and
/// height take.
pub const GLYPH_SIZE_MISMATCH: &str = "the glyph size does not match its width and height";

/// Why a PSF header is wrong: the file is shorter than a PSF2 header.
pub const HEADER_SHORT: &str = "the header is shorter than 32 bytes";

/// Why a PSF header is wrong: it has no glyphs, or more than 65535.
pub const GLYPH_COUNT: &str = "no glyphs, or more than 65535";

/// Why a PSF header is wrong: its glyph is 0 pixels across, wider than 32
/// or taller than 256.
pub const GLYPH_SHAPE: &str = "a glyph 0 pixels across, wider than 32 or taller than 256";

/// The error of a font set vtium cannot write, as `why` says; `why` is one
/// of the reasons below.
pub fn cannot_write_set(f: &mut fmt::Formatter<'_>, why: impl fmt::Display) -> fmt::Result {
    write!(f, "cannot write the set: {why}")
}

/// An error in a layer's file at line `line`, as `why` says; line 0 means
/// the file as a whole.
pub fn layer_line(
    f: &mut fmt::Formatter<'_>,
    line: impl fmt::Display,
    why: impl fmt::Display,
) -> fmt::Result {
    write!(f, "line {line}: {why}")
}

/// A layer's file that sets `key`, a key that only a font set's file may
/// set.
pub fn set_key_in_layer(key: impl fmt::Display) -> String {
    format!("{key}= is a font set's key, which applies to every source, so a layer cannot set it.")
}

/// A layer's file that sets `key`, a key that describes a font set's own
/// source.
pub fn source_key_in_layer(key: impl fmt::Display) -> String {
    format!("{key}= describes a font set's own source, and a layer's source does not take it.")
}

/// A line of a layer's file that is not key=value.
pub const NOT_KEY_VALUE: &str = "the line is not key=value";

/// A layer's file whose first line is `key`=, not role=.
pub fn role_first(key: impl fmt::Display) -> String {
    format!(
        "a layer starts with role=, and this line is {key}=. role= takes script, symbols, emoji or fallback"
    )
}

/// A layer's role= line whose `value` is not a role.
pub fn not_a_role(value: impl fmt::Display) -> String {
    format!("role={value} is not a role: use script, symbols, emoji or fallback")
}

/// A layer's file with two role= lines.
pub const ROLE_TWICE: &str = "role= appears twice";

/// A layer's file with a layer= line, which only a font set's file holds.
pub const LAYER_IN_LAYER: &str =
    "a layer cannot add another layer: only a font set holds layer= lines";

/// A line of a layer's file whose key, `k`, is no key vtium knows.
pub fn unknown_key(k: impl fmt::Display) -> String {
    format!("{k}= is not a key vtium knows.")
}

/// A layer's file with no role= line.
pub const NO_ROLE: &str = "the layer has no role= line";

/// A layer's file with no source= line.
pub const NO_SOURCE: &str = "the layer has no source= line";

/// How the rule for a layer's name reads in a message: what the name may
/// hold. A message about a layer= line that names no layer ends with it.
pub const LAYER_NAME_RULE: &str = "A layer's name has 1 to 64 characters: letters, digits, '.', '_', '+' and '-', and it does not start with a dot.";

/// A font set's line that sets `key`, which describes a source, before any
/// source= line.
pub fn key_before_source(key: impl fmt::Display) -> String {
    format!("{key}= comes before any source= line, so it has no source to describe.")
}

/// A font set's line that sets `key`, which describes a source, after a
/// layer= line.
pub fn key_after_layer(key: impl fmt::Display) -> String {
    format!(
        "{key}= follows a layer= line, which has no source for it to describe. Put {key}= in the layer's file, or after a source= line of the font set."
    )
}

/// A file that is not a vitrified font set.
pub const NOT_SET: &str = "not a vitrified set";

/// A font set whose format version, `v`, is not `major`, the version this
/// vtium reads.
pub fn wrong_version(
    f: &mut fmt::Formatter<'_>,
    v: impl fmt::Display,
    major: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "the set's format version {v} is not {major}, the version this vtium reads"
    )
}

/// A font set shorter than its header says.
pub const SET_TRUNCATED: &str = "the font set is shorter than the size specified in its header";

/// A font set that passes the bound `name`.
pub fn set_passes(f: &mut fmt::Formatter<'_>, name: impl fmt::Display) -> fmt::Result {
    write!(f, "the set passes {name}")
}

/// A malformed font set, as `why` says; `why` is one of the reasons below.
pub fn malformed_set(f: &mut fmt::Formatter<'_>, why: impl fmt::Display) -> fmt::Result {
    write!(f, "malformed set: {why}")
}

/// A font set's strike in pixel format `v`, which vtium does not draw.
pub fn unknown_format(f: &mut fmt::Formatter<'_>, v: impl fmt::Display) -> fmt::Result {
    write!(f, "a strike in pixel format {v}, not drawn")
}

/// A font set whose glyph chunk `i` does not decode to its length.
pub fn chunk_length(f: &mut fmt::Formatter<'_>, i: impl fmt::Display) -> fmt::Result {
    write!(f, "glyph chunk {i} does not decode to its length")
}

/// The name of Unicode's Box Drawing range, as a warning about it reads.
pub const BOX_DRAWING: &str = "box drawing";

/// The name of Unicode's Block Elements range, as a warning about it reads.
pub const BLOCK_ELEMENTS: &str = "block elements";

/// The name of Unicode's Symbols for Legacy Computing range, as a warning
/// about it reads.
pub const LEGACY_COMPUTING: &str = "Legacy Computing";

/// Why a gzipped font does not decompress, which follows "bad gzip font:"
/// in the error of a font that does not load.
pub const GZIP_TRAILER_CUT_SHORT: &str = "gzip trailer cut short";

/// Why a gzipped font does not decompress, which follows "bad gzip font:"
/// in the error of a font that does not load.
pub const GZIP_CRC_32_MISMATCH: &str = "gzip CRC-32 mismatch";

/// Why a gzipped font does not decompress, which follows "bad gzip font:"
/// in the error of a font that does not load.
pub const GZIP_LENGTH_MISMATCH: &str = "gzip length mismatch";

/// Why a gzipped font does not decompress, which follows "bad gzip font:"
/// in the error of a font that does not load.
pub const GZIP_MEMBER: &str = "not a gzip member";

/// Why a gzipped font does not decompress, which follows "bad gzip font:"
/// in the error of a font that does not load.
pub const GZIP_METHOD_FLAGS_UNKNOWN: &str = "gzip method or flags unknown";

/// Why a gzipped font does not decompress, which follows "bad gzip font:"
/// in the error of a font that does not load.
pub const GZIP_EXTRA_FIELD_CUT_SHORT: &str = "gzip extra field cut short";

/// Why a gzipped font does not decompress, which follows "bad gzip font:"
/// in the error of a font that does not load.
pub const GZIP_NAME_COMMENT_UNTERMINATED: &str = "gzip name or comment unterminated";

/// Why a gzipped font does not decompress, which follows "bad gzip font:"
/// in the error of a font that does not load.
pub const GZIP_HEADER_CRC_CUT_SHORT: &str = "gzip header CRC cut short";

/// Why a gzipped font does not decompress, which follows "bad gzip font:"
/// in the error of a font that does not load.
pub const GZIP_DEFLATE_DATA_CORRUPT_CUT_SHORT: &str = "gzip deflate data corrupt or cut short";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const META_UTF_8: &str = "META is not UTF-8";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const META_LAST_LINE_ENDED: &str = "META's last line is not ended";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const META_NAME_SET_NAME: &str = "META's name is not a set name";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const META_LINE_KEY_VALUE: &str = "a META line that is not key=value";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const META_NAMES_SET_OTHER_THAN_ONCE: &str = "META must specify the font set name exactly once";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const DECORATION_OUTSIDE_CELL: &str = "a decoration outside its cell";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const SET_NO_STRIKES: &str = "a set with no strikes";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load, or why vtium cannot write a font
/// set, which follows "cannot write the set:".
pub const UNKNOWN_SCRIPT: &str = "an unknown script";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load, or why vtium cannot write a font
/// set, which follows "cannot write the set:".
pub const UNKNOWN_STYLE: &str = "an unknown style";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const CELL_0_PIXELS_ACROSS: &str = "a cell 0 pixels across";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const BASELINE_BELOW_CELL: &str = "a baseline below its cell";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const STRIKES_OUT_ORDER_REPEATED: &str = "strikes out of order or repeated";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const CMAP_STRIKES_STRK: &str = "CMAP's strikes are not STRK's";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const UNKNOWN_RUN_FLAG: &str = "an unknown run flag";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const EMPTY_RUN_ONE_PAST_U32: &str = "an empty run or one exceeds the range of u32";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const RUN_CODEPOINTS_CHARACTERS: &str = "a run of codepoints that are not characters";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const RUNS_OUT_ORDER_OVERLAPPING: &str = "runs out of order or overlapping";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const RUN_PAST_STRIKE_GLYPHS: &str = "a run past its strike's glyphs";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const RUN_WHOSE_GLYPHS_NEITHER_NEW_NOR: &str = "a run whose glyphs are neither new nor earlier";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const STRIKE_GLYPH_COUNT_MAP: &str = "a strike's glyph count is not its map's";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load, or why vtium cannot write a font
/// set, which follows "cannot write the set:".
pub const TWO_STRIKES_CELL_MAP_ONE_CODEPOINT: &str = "two strikes at a cell map one codepoint";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const RUN_REUSES_GLYPHS_ANOTHER_WIDTH: &str = "a run that reuses glyphs of another width";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const RESERVED_FIELD_0: &str = "a reserved field that is not 0";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load, or why vtium cannot write a font
/// set, which follows "cannot write the set:".
pub const UNKNOWN_SPRITE_SOURCE: &str = "an unknown sprite source";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const POLY_STRIKES_STRK: &str = "POLY's strikes are not STRK's";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const POLY_COVERAGE_CMAP: &str = "POLY's coverage is not CMAP's";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const UNKNOWN_CHUNK_FLAG: &str = "an unknown chunk flag";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const CHUNKS_PACKED_ORDER: &str = "chunks not packed in order";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const EMPTY_CHUNK: &str = "an empty chunk";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const RAW_CHUNK_WHOSE_LENGTHS_DIFFER: &str = "a raw chunk whose lengths differ";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const SECTION_LENGTH_CHUNKS: &str = "a section's length is not its chunks'";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const CHUNK_SPLITS_GLYPH: &str = "a chunk that splits a glyph";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const FEWER_CHUNK_BYTES_THAN_GLYPH_BYTES: &str = "fewer chunk bytes than glyph bytes";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const CHUNK_PAST_SET_CHUNK_BYTES_ONE: &str =
    "a chunk past SET_CHUNK_BYTES that is not one glyph";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const CHUNK_ACROSS_TWO_STRIKES: &str = "a chunk across two strikes";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const MORE_CHUNK_BYTES_THAN_GLYPH_BYTES: &str = "more chunk bytes than glyph bytes";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const MALFORMED_CLUSTER: &str = "a malformed cluster";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const MALFORMED_INK_BOX: &str = "a malformed ink box";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const INK_BOX_STRIKE_SET_LACKS: &str = "an ink box of a strike the set lacks";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const INK_BOX_GLYPH_STRIKE_LACKS: &str = "an ink box of a glyph the strike lacks";

/// Why vtium cannot write a font set, which follows "cannot write the
/// set:" in the error.
pub const INK_BOX_FOR_GLYPH_STRIKE_LACKS: &str = "an ink box for a glyph the strike lacks";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load, or why vtium cannot write a font
/// set, which follows "cannot write the set:".
pub const INK_BOX_COLOR_STRIKE_PAST_1: &str =
    "an ink box in a color strike past 1 pixel beside a one-cell glyph";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const INK_BOX_PAST_GLYPH_REACH_PAST: &str =
    "an ink box past its glyph's reach, or not past its cells";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const INK_BOX_OUTSIDE_CHUNK: &str = "an ink box outside its chunk";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const INK_BOXES_OUT_ORDER_ONE_TWICE: &str = "duplicate or unsorted ink boxes";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const RECORD_SMALLER_THAN_FIELDS: &str = "record too small to contain its fields";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const BYTES_AFTER_SECTION_LAST_RECORD: &str = "bytes after a section's last record";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const OFFSET_PAST_U64: &str = "an offset exceeds the range of u64";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const SECTIONS_PACKED_ORDER_AFTER_HEADER: &str =
    "sections not packed in order after the header";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const SECTION_LISTED_TWICE: &str = "duplicate section";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const BYTES_AFTER_LAST_SECTION: &str = "bytes after the last section";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const REQUIRED_SECTION_MISSING: &str = "a required section missing";

/// Why a vitrified font set is malformed, which follows "malformed set:" in
/// the error of a set that does not load.
pub const NO_SUCH_CHUNK: &str = "no such chunk";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const METRIC_PAST_U16: &str = "a metric exceeds the range of u16";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const BASELINE_DECORATION_OUTSIDE_CELL: &str = "a baseline or decoration outside the cell";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const NAME_SET_NAME_ADR_1200_D1: &str = "the name is not a set name (ADR-1200 D1)";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const NAME_FORMAT_BUILDER_WRITE: &str = "name and format are the builder's to write";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const COUNT_PAST_U32: &str = "a count exceeds the range of u32";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const COUNT_PAST_U64: &str = "a count exceeds the range of u64";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const CODEPOINT_MAPPED_TWICE: &str = "duplicate code point mapping";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const CODEPOINT_CHARACTER: &str = "a codepoint that is not a character";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const GLYPH_INDEX_PAST_USIZE: &str = "a glyph index exceeds the range of usize";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const CODEPOINT_MAPPED_GLYPH_STRIKE_LACKS: &str =
    "a codepoint mapped to a glyph the strike lacks";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const UNKNOWN_PIXEL_FORMAT: &str = "an unknown pixel format";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const GLYPH_WHOSE_BYTES_DO_FIT_CELLS: &str =
    "a glyph whose bytes do not fit its cells and format";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const MORE_GLYPHS_STRIKE_THAN_SET_GLYPHS: &str = "more glyphs in a strike than SET_GLYPHS_MAX";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const CHUNK_PAST_USIZE: &str = "a chunk exceeds the range of usize";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const STRIKE_PAST_U16: &str = "a strike exceeds the range of u16";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const CLUSTER_MAPPED_TWICE: &str = "duplicate cluster mapping";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const CLUSTER_MAPPED_GLYPH_STRIKE_LACKS: &str = "a cluster mapped to a glyph the strike lacks";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const CLUSTER_EMPTY_LONGER_THAN_CLUSTER_SCALARS: &str =
    "a cluster empty or longer than CLUSTER_SCALARS_MAX";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const CLUSTER_HOLDING_CODEPOINT_CHARACTER: &str =
    "a cluster holding a codepoint that is not a character";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const KEY_PAST_U16: &str = "a key exceeds the range of u16";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const MORE_CLUSTERS_THAN_SET_CLUSTERS_MAX: &str = "more clusters than SET_CLUSTERS_MAX";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const MORE_CLUSTER_CHUNKS_THAN_SET_CHUNKS: &str = "more cluster chunks than SET_CHUNKS_MAX";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const INK_BOX_OUTSIDE_GLYPH_REACH_PAST: &str =
    "an ink box outside its glyph's reach, or not past its cells";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const INK_BOX_WHOSE_BYTES_DO_FIT: &str =
    "an ink box whose bytes do not fit its width and format";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const INK_BOX_LARGER_THAN_CHUNK: &str = "an ink box larger than a chunk";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const GLYPH_TWO_INK_BOXES: &str = "a glyph with two ink boxes";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const INK_BOX_LOST: &str = "an ink box lost";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const INK_BOX_PAST_U32: &str = "an ink box exceeds the range of u32";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const MORE_INK_BOXES_THAN_SET_INKS: &str = "more ink boxes than SET_INKS_MAX";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const MORE_CHUNKS_OVER_GLYF_CLUS_INKX: &str =
    "more chunks over GLYF, CLUS and INKX than SET_CHUNKS_MAX";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const META_KEY_VALUE_LINE_BREAK_MISPLACED: &str =
    "a META key or value with a line break or a misplaced '='";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const META_LARGER_THAN_SET_META_BYTES: &str = "META larger than SET_META_BYTES_MAX";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const NO_STRIKES_MORE_THAN_SET_STRIKES: &str = "no strikes, or more than SET_STRIKES_MAX";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const TWO_STRIKES_ONE_SCRIPT_STYLE_CELL: &str =
    "duplicate strikes with the same script, style, cell size, and format";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const CELL_0_PIXELS_ACROSS_PAST_CELL: &str = "a cell 0 pixels across or past CELL_SIDE_MAX";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const MORE_RUNS_THAN_SET_RUNS_MAX: &str = "more runs than SET_RUNS_MAX";

/// Why vtium cannot write a font set, which follows "cannot write the set:"
/// in the error.
pub const SET_LARGER_THAN_SET_BYTES_MAX: &str = "a set larger than SET_BYTES_MAX";
