//! What the font helper says outside its serving loop: why it cannot read
//! a font file, a font set's file or a pointer theme, the notes about the
//! fonts a font set needs, the groups of characters a font's description
//! names, and the errors of its seccomp rules and its parsing child. The
//! console logs them, and check-config and vtium-config show those about a
//! font or a font set beside it.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.

use std::fmt;

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const NERD_FONTS: &str = "Nerd Fonts";

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const COLOR_EMOJI: &str = "color emoji";

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const BOX_DRAWING: &str = "box drawing";

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const FILE_FONT_VTIUM: &str =
    "this file is not a font that vtium reads. vtium reads OpenType, PSF, BDF and .hex fonts.";

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const OPENTYPE_FILE_HOLDS_NO_FACE: &str = "this OpenType file contains no font faces";

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const FONT_DESCRIPTION_CUT_SHORT: &str = "a font description cut short";

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub fn font_description_what_past_max(what: impl fmt::Display, max: impl fmt::Display) -> String {
    format!("a font description with {what} past {max}")
}

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const NAME: &str = "a name";

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const FONT_DESCRIPTION_NAME_UTF_8: &str = "a font description's name that is not UTF-8";

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const FONT_DESCRIPTION_UNKNOWN_FORMAT: &str = "a font description of an unknown format";

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const FONT_DESCRIPTION_MALFORMED_VERSION: &str = "a font description with a malformed version";

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const FONT_DESCRIPTION_UNKNOWN_FLAGS: &str = "a font description with unknown flags";

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const FONT_DESCRIPTION_UNKNOWN_GROUP: &str = "a font description with an unknown group";

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const FONT_DESCRIPTION_UNKNOWN_SCRIPT: &str = "a font description with an unknown script";

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const FONT_DESCRIPTION_MALFORMED_RANGE: &str = "a font description with a malformed range";

/// A group of characters that a font covers, as vtium-config's description
/// of the font names it.
pub const FONT_DESCRIPTION_BYTES_AFTER_LAST_FACE: &str =
    "a font description with bytes after its last face";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_line_n_line_too_long(n: impl fmt::Display) -> String {
    format!("BDF line {n}: the line is too long")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_line_n_utf_8_text(n: impl fmt::Display) -> String {
    format!("BDF line {n}: not UTF-8 text")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const BDF_FONT_EMPTY: &str = "the BDF font is empty";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const BDF_FONT_NO_STARTFONT_LINE: &str = "not a BDF font (no STARTFONT line)";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const BDF_FONT_CUT_SHORT_BEFORE_CHARS: &str = "a BDF font cut short before CHARS";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_line_n_why(n: impl fmt::Display, why: impl fmt::Display) -> String {
    format!("BDF line {n}: {why}")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const FONTBOUNDINGBOX_MUST_FOUR_NUMBERS: &str = "FONTBOUNDINGBOX must be four numbers";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const DWIDTH_MUST_TWO_NUMBERS: &str = "DWIDTH must be two numbers";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const BDF_FONT_ENDS_INSIDE_PROPERTIES: &str = "the BDF font ends inside its properties";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const FONT_ASCENT_MUST_NUMBER: &str = "FONT_ASCENT must be a number";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const FONT_DESCENT_MUST_NUMBER: &str = "FONT_DESCENT must be a number";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const CHARS_MUST_NUMBER: &str = "CHARS must be a number";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const BDF_FONT_TOO_MANY_GLYPHS: &str = "the BDF font has too many glyphs";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const ENDFONT_COMES_BEFORE_CHARS: &str = "ENDFONT comes before CHARS";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const BDF_FONT_ENDS_BEFORE_ENDFONT: &str = "the BDF font ends before ENDFONT";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_line_n_more_glyphs_than(n: impl fmt::Display) -> String {
    format!("BDF line {n}: glyph count exceeds the value specified by CHARS")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_line_n_expected_startchar_endfont(n: impl fmt::Display) -> String {
    format!("BDF line {n}: expected STARTCHAR or ENDFONT")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_font_uses_charset_encoding_e(e: impl fmt::Display) -> String {
    format!(
        "the BDF font uses CHARSET_ENCODING {e}, which is not Unicode: vtium-config reads only ISO10646-1"
    )
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_font_uses_charset_registry_r(r: impl fmt::Display) -> String {
    format!(
        "the BDF font uses CHARSET_REGISTRY {r}, which is not Unicode: vtium-config reads only ISO10646"
    )
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const BDF_FONT_NO_CHARSET_REGISTRY_PROPERTIES: &str = "a BDF font with no CHARSET_REGISTRY, in its properties or its XLFD name, so its encodings are not known to be Unicode's";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_line_start_glyph_cut_short(start: impl fmt::Display) -> String {
    format!("BDF line {start}: a glyph is cut short")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const ENCODING_MUST_NUMBER: &str = "ENCODING must be a number";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const BBX_MUST_FOUR_NUMBERS: &str = "BBX must be four numbers";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const BITMAP_COMES_BEFORE_BBX: &str = "BITMAP comes before BBX";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_line_start_bitmap_cut_short(start: impl fmt::Display) -> String {
    format!("BDF line {start}: a bitmap is cut short")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_line_n_bitmap_row_does(n: impl fmt::Display, n2: impl fmt::Display) -> String {
    format!("BDF line {n}: a bitmap row does not have {n2} hex digits")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_line_n_hex_number(n: impl fmt::Display) -> String {
    format!("BDF line {n}: not a hex number")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_line_n_bitmap_longer_than(n: impl fmt::Display) -> String {
    format!("BDF line {n}: a bitmap is longer than its BBX, or has no ENDCHAR")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_line_start_glyph_no_encoding(start: impl fmt::Display) -> String {
    format!("BDF line {start}: a glyph has no ENCODING")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const ENDCHAR_COMES_BEFORE_BITMAP: &str = "ENDCHAR comes before BITMAP";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const GLYPH_NO_ENDCHAR: &str = "a glyph has no ENDCHAR";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const BDF_FONT_NO_FONT_ASCENT_FONT: &str =
    "a BDF font with no FONT_ASCENT and FONT_DESCENT, nor FONTBOUNDINGBOX";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_font_ascent_pixels_above_baseline(
    ascent: impl fmt::Display,
    descent: impl fmt::Display,
    frit_cell_max: impl fmt::Display,
) -> String {
    format!(
        "the BDF font is {ascent} pixels above its baseline and {descent} below; the total must be 1 to {frit_cell_max}"
    )
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const BDF_FONT_NO_GLYPH_ANY_UNICODE: &str =
    "the BDF font has no glyph for any Unicode character";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_font_characters_mostly_width_pixels(
    width: impl fmt::Display,
    frit_cell_max: impl fmt::Display,
) -> String {
    format!("the BDF font's characters are mostly {width} pixels wide, more than {frit_cell_max}")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_line_glyphs_would_take_more(
    line: impl fmt::Display,
    psf_bytes_max: impl fmt::Display,
    width: impl fmt::Display,
    height: impl fmt::Display,
) -> String {
    format!(
        "BDF line {line}: the glyphs would take more than {psf_bytes_max} bytes in their {width}x{height} character cell"
    )
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn bdf_line_too_many_glyphs(line: impl fmt::Display) -> String {
    format!("BDF line {line}: too many glyphs")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const HEX_FONT_TEXT_HEX_FONT_HOLDS: &str =
    "The .hex font is not text: a .hex font holds only code points, colons and hexadecimal digits.";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const HEX_FONT_EMPTY_HOLDS_NO_GLYPH: &str = "The .hex font contains no glyphs.";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn line_n_hex_font_why(n: impl fmt::Display, why: impl fmt::Display) -> String {
    format!("Line {n} of the .hex font {why}")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const HEX_FONT_HOLDS_TOO_MANY_GLYPHS: &str = "The .hex font contains too many glyphs.";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn line_n_hex_font_gives_second(
    n: impl fmt::Display,
    c: impl fmt::UpperHex,
    n2: impl fmt::Display,
) -> String {
    format!(
        "Line {n} of the .hex font gives a second glyph for U+{c:04X}, after line {n2}. A .hex font holds one glyph for each character."
    )
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const GLYPH_GLYPH_LINE: &str = "is not a glyph. A glyph's line reads CODEPOINT:BITS, such as 0041:0000000018242442427E424242420000.";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const NOTHING_BEFORE_COLON: &str = "has nothing before the colon";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn starts_code(code: impl fmt::Display) -> String {
    format!("starts with {code}")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn characters_before_colon(chars_count: impl fmt::Display) -> String {
    format!("has {chars_count} characters before the colon")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn does_start_code_point_found_code(
    found: impl fmt::Display,
    code_point_digits_max: impl fmt::Display,
) -> String {
    format!(
        "does not start with a code point: it {found}. A code point is 1 to {code_point_digits_max} hexadecimal digits, such as 0041."
    )
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn names_code_which_unicode_character(code: impl fmt::Display) -> String {
    format!("names {code}, which is not a Unicode character.")
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const ENDS_CARRIAGE_RETURN_HEX_FONT_LINES: &str = "ends with a carriage return. A .hex font's lines end with a newline alone, so convert the file's line endings from Windows to Unix.";

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub fn n_characters_after_colon_glyph_narrow(
    n: impl fmt::Display,
    narrow_digits: impl fmt::Display,
    wide_digits: impl fmt::Display,
) -> String {
    format!(
        "has {n} characters after the colon. A glyph is {narrow_digits} hexadecimal digits for an 8×16 character, or {wide_digits} for a 16×16 one."
    )
}

/// An error of a BDF or .hex font that the font helper cannot read. The
/// console logs it, and check-config and vtium-config show it beside the
/// font.
pub const CHARACTER_AFTER_COLON_HEXADECIMAL_D: &str =
    "has a character after the colon that is not a hexadecimal digit.";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn file_larger_than_psf_bytes_max(psf_bytes_max: impl fmt::Display) -> String {
    format!("the file is larger than {psf_bytes_max} bytes")
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn larger_than_compressed_bytes_max_bytes(
    name: impl fmt::Display,
    compressed_bytes_max: impl fmt::Display,
) -> String {
    format!("{name} is larger than {compressed_bytes_max} bytes before it is decompressed")
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const COMPRESSED_DATA_CUT_SHORT: &str = "the compressed data is cut short";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const COMPRESSED_DATA_DAMAGED_CHECKSUM_MISMATCH: &str =
    "the compressed data is damaged (checksum mismatch)";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn font_compressed_mib_window_vtium_confi(
    div_ceil: impl fmt::Display,
    n: impl fmt::Display,
    n2: impl fmt::Display,
) -> String {
    format!(
        "the font is compressed with a {div_ceil} MiB window and vtium-config reads at most {n} MiB: recompress it with a window of {n2} MiB or less"
    )
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn data_damaged_cut_short_e(e: impl fmt::Display) -> String {
    format!("the data is damaged or cut short: {e}")
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn data_decompresses_more_than_limit_bytes(limit: impl fmt::Display) -> String {
    format!("the data decompresses to more than {limit} bytes")
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const GZIP_DATA_CORRUPT_CUT_SHORT: &str = "gzip data corrupt or cut short";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const GZIP_TRAILER_CUT_SHORT: &str = "gzip trailer cut short";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const GZIP_CRC_32_MISMATCH: &str = "gzip CRC-32 mismatch";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const GZIP_LENGTH_MISMATCH: &str = "gzip length mismatch";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const GZIP_MEMBER_METHOD_OTHER_THAN_DEFLATE: &str =
    "not a gzip member, or a method other than deflate";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const GZIP_FLAGS_UNKNOWN: &str = "gzip flags unknown";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const GZIP_EXTRA_FIELD_CUT_SHORT: &str = "gzip extra field cut short";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const GZIP_NAME_COMMENT_UNTERMINATED: &str = "gzip name or comment unterminated";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const GZIP_HEADER_CRC_CUT_SHORT: &str = "gzip header CRC cut short";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const UNIMAP_UTF_8_TEXT: &str = "the unimap is not UTF-8 text";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn unimap_line_n_why(n: impl fmt::Display, why: impl fmt::Display) -> String {
    format!("unimap line {n}: {why}")
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const NO_GLYPH_NUMBER: &str = "no glyph number";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const GLYPH_NUMBER_ABOVE_0X1FF_RANGE_RUNS: &str =
    "a glyph number above 0x1ff, or a range that runs backwards";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const CODE_POINT_WRITTEN_U_XXXX: &str = "a code point not written as U+XXXX";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const CODE_POINT_RANGE_WRONG_LENGTH: &str = "a code point range of the wrong length";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const U_XXXX: &str = "not U+XXXX";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const RANGE_IDEM_U_XXXX_U_XXXX: &str = "a range is idem, U+XXXX or U+XXXX-U+YYYY";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const MORE_ENTRIES_THAN_UNIMAP_CAN_HOLD: &str = "more entries than a unimap can hold";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const CP_SIZE_CPI_FONT_ONE: &str = "cp-size= is for a CPI font, and this is not one";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn cp_size_height_cpi_font_sizes(height: impl fmt::Display, join: impl fmt::Display) -> String {
    format!("cp-size={height}: the CPI font has sizes {join} pixels high, but not {height}")
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const BDF_FONT_NAME_BDF_SOURCE: &str = "this is a BDF font: name it with a bdf: source";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const CPI_FONT_SEVERAL_SIZES_GIVE_SOURCE: &str =
    "a CPI font has several sizes: give the source cp-size= 8, 14 or 16";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn glyph_g_cannot_drawn(g: impl fmt::Display) -> String {
    format!("glyph {g} cannot be drawn")
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const FONT_NO_UNICODE_TABLE_KBD_DEF: &str = "the font has no Unicode table, and kbd's def.uni was not found: give the source a unimap= line";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn built_font_name_no_size_draw(name: impl fmt::Display) -> String {
    format!("the built-in font {name} has no size to draw")
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const TOO_MANY_GLYPHS: &str = "too many glyphs";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn there_no_built_font_name(name: impl fmt::Display) -> String {
    format!("there is no built-in font {name}")
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const GLYPH_FORM: &str = "not a glyph form";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const SIZE_PAST_PSF_BOUNDS: &str = "a size past the PSF bounds";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const FORMAT_NAME_PRINTABLE_ASCII: &str = "a format name that is not printable ASCII";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const GLYPHS_PAST_USIZE: &str = "glyphs exceeds the range of usize";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const CODEPOINT_UNICODE_SCALAR_VALUE: &str = "a codepoint that is not a Unicode scalar value";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const GLYPH_PAST_COUNT: &str = "a glyph past the count";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const MAP_SORTED_NAMES_CODEPOINT_TWICE: &str =
    "the map contains unsorted or duplicate code points";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const BYTES_AFTER_MAP: &str = "bytes after the map";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const CUT_SHORT: &str = "cut short";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const TRUETYPE_OPENTYPE_FONT: &str = "not a TrueType or OpenType font";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn font_collection_lists_count_faces_more(
    count: impl fmt::Display,
    faces_max: impl fmt::Display,
) -> String {
    format!(
        "the font collection lists {count} faces, more than the {faces_max} that vtium-config reads"
    )
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn font_damaged_glyph_id_no_outline(id: impl fmt::Display) -> String {
    format!("the font is damaged: its glyph {id} has no outline points but gives flags for some")
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn font_damaged_what(what: impl fmt::Display) -> String {
    format!("the font is damaged: {what}")
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const TABLE_DIRECTORY_RUNS_PAST_END_FILE: &str =
    "its table directory runs past the end of the file";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn table(t: impl fmt::Display) -> String {
    format!("the {t} table")
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const TABLE: &str = "a table";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn table_directory_places_name_past_end(name: impl fmt::Display) -> String {
    format!("its table directory places {name} past the end of the file")
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const NAME_TABLE_POINTS_PAST_OWN_END: &str = "its name table points past its own end";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const HHEA_TABLE_GIVES_NO_GLYPH_WIDTHS: &str = "its hhea table gives no glyph widths";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const LACKS_HEAD_MAXP_TABLE_SWASH: &str =
    "it lacks the head or maxp table that swash reads its glyph widths after";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub fn tag_table_gives_descender_32768(tag: impl fmt::Display) -> String {
    format!("its {tag} table gives a descender of -32768")
}

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const OS_2_TABLE_GIVES_TYPOGRAPHIC_DESCENDER: &str =
    "its OS/2 table gives a typographic descender of -32768";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const CHARACTER_MAP_RUNS_PAST_END_FILE: &str =
    "its character map runs past the end of the file";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const CHARACTER_MAP_MAPS_CHARACTER_PAST_U: &str =
    "the character map contains a code point above U+10FFFF";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const CHARACTER_MAP_MAPS_CHARACTER_GLYPH_PAST: &str =
    "the character map references an out-of-range glyph index";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const HVAR_TABLE_POINTS_PAST_LARGEST_OFFSET: &str =
    "its HVAR table points past the largest offset a font can hold";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const HVAR_TABLE_HOLDS_ADVANCE_WIDTH_MAP: &str =
    "the HVAR table contains an empty advance width map";

/// An error of a font file that the font helper cannot read. The console
/// logs it, and check-config and vtium-config show it beside the font.
pub const HVAR_TABLE_GIVES_MORE_16_BIT: &str =
    "its HVAR table gives more 16-bit deltas than regions";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const FILE_UTF_8_TEXT: &str = "the file is not UTF-8 text.";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn layer_name_does_name_layer_vtium(name: impl fmt::Display, n: impl fmt::Display) -> String {
    format!("layer={name} does not name a layer. {n} vtium draws the font set without it.")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn layer_name_missing_because_there_no(
    name: impl fmt::Display,
    file: impl fmt::Display,
) -> String {
    format!(
        "the layer {name} is missing, because there is no file {file}. vtium draws the font set without that layer."
    )
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn vtium_config_cannot_read_layer_name(
    name: impl fmt::Display,
    file: impl fmt::Display,
    why: impl fmt::Display,
) -> String {
    format!(
        "vtium-config cannot read the layer {name} from {file}: {why} vtium draws the font set without that layer."
    )
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn layer_name_file_error_e_vtium(
    name: impl fmt::Display,
    file: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!(
        "the layer {name} in {file} has an error: {e}. vtium draws the font set without that layer."
    )
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn layer_name_already_line_first_so(
    name: impl fmt::Display,
    first: impl fmt::Display,
) -> String {
    format!("the layer {name} is already on line {first}, so vtium leaves this line out.")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn layer_name_second_role_layer_after(
    name: impl fmt::Display,
    role: impl fmt::Display,
    by: impl fmt::Display,
    at: impl fmt::Display,
) -> String {
    format!(
        "the layer {name} is a second {role} layer, after {by} on line {at}. A font set holds one {role} layer, so vtium draws the font set without {name}."
    )
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn layer_name_would_give_font_set(
    name: impl fmt::Display,
    count: impl fmt::Display,
    n: impl fmt::Display,
) -> String {
    format!(
        "the layer {name} would give the font set {count} sources, and a font set holds {n} at most. vtium draws the font set without that layer."
    )
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn layer_name_would_make_font_set(name: impl fmt::Display, n: impl fmt::Display) -> String {
    format!(
        "the layer {name} would make the font set larger than {n} bytes. vtium draws the font set without that layer."
    )
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn font_set_more_than_layer_lines(n: impl fmt::Display, name: impl fmt::Display) -> String {
    format!("the font set has more than {n} layer= lines, so vtium does not read the layer {name}.")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn cover_value_one_ascii_latin_1(value: impl fmt::Display) -> String {
    format!(
        "cover={value} is not one of ascii, latin-1, gb2312, gbk, big5, jis-x-0208, ks-x-1001, U+XXXX or U+XXXX-U+YYYY"
    )
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const VERSION_FONT_YOU_INSTALL_SOURCE_ABOVE: &str = "version= is for a font you install, and the source above it is built into vtium or names the system's console font.";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const CHECK_FONT_YOU_INSTALL_SOURCE_ABOVE: &str = "check= is for a font you install, and the source above it is built into vtium or names the system's console font.";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const SHA256_SOURCE_NAMED_PATH_FILE_BDF: &str = "sha256= is for a source named by its path, file:, bdf:, hex: or outline:, and the source above it names no file.";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn key_appears_twice_one_source(key: impl fmt::Display) -> String {
    format!("{key}= appears twice for one source")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn version_value_version_write_version_numb(value: impl fmt::Display) -> String {
    format!(
        "version={value} is not a version. Write the version as numbers separated by dots, such as 2.304."
    )
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn check_value_one_u_xxxx_u(value: impl fmt::Display) -> String {
    format!("check={value} is not one of U+XXXX or U+XXXX-U+YYYY")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const SHA256_TAKES_FILE_SHA_256_64: &str =
    "sha256= takes the file's SHA-256 as 64 hexadecimal digits";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn url_value_web_address_give_font(value: impl fmt::Display) -> String {
    format!(
        "url={value} is not a web address. Give the font's page as an address that starts with https:// or http://."
    )
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn file_too_large_frit_bytes_max(frit_bytes_max: impl fmt::Display) -> String {
    format!("the file is too large ({frit_bytes_max} bytes at most)")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const UTF_8: &str = "not UTF-8";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const LINE_TOO_LONG: &str = "the line is too long";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const LINE_CONTAINS_NUL_BYTE: &str = "the line contains a NUL byte";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const LINE_KEY_VALUE: &str = "the line is not key=value";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn key_key_vtium_knows(key: impl fmt::Display) -> String {
    format!("{key}= is not a key vtium knows.")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn key_no_value(key: impl fmt::Display) -> String {
    format!("{key}= has no value")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn key_contains_control_character(key: impl fmt::Display) -> String {
    format!("{key}= contains a control character")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn key_appears_twice(key: impl fmt::Display) -> String {
    format!("{key}= appears twice")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const THERE_NO_SOURCE_LINE: &str = "there is no source line";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn layer_value_does_name_layer(value: impl fmt::Display, n: impl fmt::Display) -> String {
    format!("layer={value} does not name a layer. {n}")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn too_many_sources_most_frit_sources(frit_sources_max: impl fmt::Display) -> String {
    format!("too many sources (at most {frit_sources_max})")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const UNIMAP_SOURCE_WITHOUT_OWN_MAP_SOURCE: &str =
    "unimap= is for a source without its own map, and the source above it maps its own characters.";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const UNIMAP_TAKES_KBD_UNIMAP_NAME_ABSOLUTE: &str =
    "unimap= takes a kbd unimap name or an absolute path";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const CP_SIZE_CPI_FONT_KBD_FONT: &str = "cp-size= is for a CPI font, from a kbd:, font:, file: or vconsole source, and the source above it is not one.";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const CP_SIZE_8_14_16: &str = "cp-size= is 8, 14 or 16";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const SCRIPT_SOURCE_BITMAP_FONT_SOURCE_ABOVE: &str =
    "script-source= is for a bitmap font, and the source above it is an outline font.";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const SCRIPT_SOURCE_TAKES_SMALLER_BITMAP_FONT: &str =
    "script-source= takes a smaller bitmap font as kbd:NAME, file:PATH or bdf:PATH";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const STRIKE_FONT_YOU_INSTALL_SOURCE_ABOVE: &str = "strike= is for a font you install, and the source above it is built into vtium or names the system's console font.";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const STRIKE_TAKES_BITMAP_FONT_KBD_NAME: &str =
    "strike= takes a bitmap font as kbd:NAME, file:PATH or bdf:PATH";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const STRIKE_NAMES_FONT_TWICE_ONE_SOURCE: &str = "strike= names this font twice for one source";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const SHA256_STRIKE_NAMED_PATH_FILE_BDF: &str = "sha256= is for a strike named by its path, file: or bdf:, and the strike above it names no file.";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const SHA256_APPEARS_TWICE_ONE_STRIKE: &str = "sha256= appears twice for one strike";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const STYLE_APPEARS_TWICE_ONE_SOURCE: &str = "style= appears twice for one source";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const STYLE_TAKES_REGULAR_BOLD_ITALIC_BOLD: &str =
    "style= takes regular, bold, italic or bold-italic";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const COMPRESS_NO_EFFECT_HERE_IGNORED: &str = "compress= has no effect here, and is ignored";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn size_takes_size_points_frit_size(
    frit_size_min: impl fmt::Display,
    frit_size_max: impl fmt::Display,
) -> String {
    format!("size= takes a size in points from {frit_size_min} to {frit_size_max}")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn cell_takes_widthxheight_pixels_each_frit(
    frit_cell_min: impl fmt::Display,
    frit_cell_max: impl fmt::Display,
) -> String {
    format!("cell= takes WIDTHxHEIGHT in pixels, each from {frit_cell_min} to {frit_cell_max}")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const ANTIALIAS_TAKES_AUTO_NO: &str = "antialias= takes auto or no";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn line_spacing_takes_whole_percentage_0(line_spacing_max: impl fmt::Display) -> String {
    format!("line-spacing= takes a whole percentage from 0 to {line_spacing_max}")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const FIT_TAKES_FILL_STRETCH_NATURAL_ROOM: &str = "fit= takes fill, stretch, natural or room";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const FIT_APPEARS_TWICE_ONE_SET: &str = "fit= appears twice for one set";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const SOURCE_ABOVE_RENDER_LINE_BITMAP_FONT: &str = "the source above this render= line is a bitmap font, whose characters always have sharp edges, so render= does not apply to it.";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const RENDER_APPEARS_TWICE_ONE_SOURCE: &str = "render= appears twice for one source";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const RENDER_TAKES_BITMAP_SMOOTH: &str = "render= takes bitmap or smooth";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const HINTING_TAKES_LIGHT_FULL: &str = "hinting= takes light or full";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn k_key_vtium_knows(k: impl fmt::Display) -> String {
    format!("{k}= is not a key vtium knows.")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn k_appears_twice(k: impl fmt::Display) -> String {
    format!("{k}= appears twice")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn glyph_source_choices(k: impl fmt::Display) -> String {
    format!("{k}= takes font, sprites, none or auto")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn name_cannot_font_set_name_use(name: impl fmt::Debug) -> String {
    format!(
        "{name:?} cannot be a font set's name: use 1 to 64 of A-Z a-z 0-9 . _ + -, not starting with ."
    )
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn name_name_built_font_set(name: impl fmt::Display) -> String {
    format!("{name} is the name of a built-in font set")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const THERE_NO_SOURCE_LAYER_LINE: &str = "there is no source= or layer= line";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn source_value_one_font_kbd_file(value: impl fmt::Display) -> String {
    format!(
        "source={value} is not one of font:, kbd:, file:, bdf:, hex:, outline:, vconsole, console: or builtin:"
    )
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const FONT_TAKES_FAMILY_NAME_NO: &str = "font: takes a family name, with no /";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const KBD_NAME_CANNOT_CONTAIN: &str = "a kbd: name cannot contain ..";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub fn kind_takes_absolute_path(kind: impl fmt::Display) -> String {
    format!("{kind}: takes an absolute path")
}

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const CONSOLE_TAKES_VT_NUMBER_1_63: &str = "console: takes a VT number from 1 to 63";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const BUILTIN_TAKES_VTIUM_BUILTIN_UNIFONT_UNSCII: &str =
    "builtin: takes vtium-builtin, unifont or unscii-8";

/// An error or a warning in a font set's file. check-config and
/// vtium-config show it beside the font set, and the console logs it.
pub const VTIUM_IGNORES_LINE: &str = "vtium ignores this line and reads the rest of the font set.";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const APPLE_COLOR_EMOJI: &str = "Apple Color Emoji";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const FONT_HOLDS_NO_FACE: &str = "the font contains no faces";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub fn font_family_other_family(other: impl fmt::Display, family: impl fmt::Display) -> String {
    format!("the font is of family {other}, not {family}")
}

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const FONT_HOLDS_NO_FACE_OWN_INDEX: &str = "the font holds no face at its own index";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const FONT_GIVES_NO_ASCENT_DESCENT_UNITS: &str =
    "the font gives no ascent, descent or units per em";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub fn c_draws_wider_taller_than_glyph(
    c: impl fmt::Display,
    glyph_side_text: impl fmt::Display,
    h: impl fmt::Display,
) -> String {
    format!(
        "its {c} draws wider or taller than {glyph_side_text} pixels in a character cell {h} pixels high, so vtium cannot size a character cell from this font"
    )
}

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub fn cell_height_pixels_high_more_than(
    height: impl fmt::Display,
    n: impl fmt::Display,
) -> String {
    format!("a cell {height} pixels high, more than {n}")
}

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const NO_FACE_TAKE_CELL: &str = "no face to take the cell from";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const CLUSTERS_LINE_DOUBLE_WIDTH: &str = "clusters on a line of double width";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const CLUSTER_HOLDING_CODEPOINT_CHARACTER: &str =
    "a cluster holding a codepoint that is not a character";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const COUNT_PAST_USIZE: &str = "a count exceeds the range of usize";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const COUNT_PAST_BOUND: &str = "a count past its bound";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const NAME_UTF_8_TEXT: &str = "a name that is not UTF-8 text";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const OUTLINE_REQUEST: &str = "not an outline request";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const UNKNOWN_CLUSTER_KIND: &str = "an unknown cluster kind";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const BASELINE_NO_CELL_BELOW_CELL: &str = "a baseline for no cell, or below its cell";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const SIZE_NO_CELL_SIZE: &str = "a size for no cell, or not a size";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const REACH_NO_CELL_PAST_CELL: &str = "a reach for no cell, or past a cell";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const UNKNOWN_FIT: &str = "an unknown fit";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const UNKNOWN_HINTING: &str = "an unknown hinting";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const UNKNOWN_SYNTHESIS: &str = "an unknown synthesis";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const UNKNOWN_SCRIPT: &str = "an unknown script";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const UNKNOWN_CLUSTER_WIDTH: &str = "an unknown cluster width";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const UNKNOWN_DOUBLE_WIDTH: &str = "an unknown double width";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const BYTES_AFTER_REQUEST: &str = "bytes after the request";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const OUTLINE_ANSWER: &str = "not an outline answer";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const STRIKE_EACH_CELL_ASKED: &str = "not a strike for each cell asked for";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const STRIKE_CELL_ASKED: &str = "a strike at a cell not asked for";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const MORE_CLUSTERS_THAN_REQUEST_ASKED: &str =
    "the response contains more clusters than requested";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const UNKNOWN_GLYPH_FLAG: &str = "an unknown glyph flag";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const GLYPH_PAST_USIZE: &str = "a glyph exceeds the range of usize";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const RGBA_GLYPH_PREMULTIPLIED: &str = "an RGBA glyph that is not premultiplied";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const INK_BOX_PAST_GLYPH_REACH_PAST: &str =
    "an ink box past its glyph's reach, or not past its cells";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const INK_BOX_COLOR_GLYPH_PAST_1: &str =
    "an ink box on a color glyph past 1 pixel beside its cell";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const INK_BOX_PAST_USIZE: &str = "an ink box exceeds the range of usize";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const INK_BOX_LARGER_THAN_SET_CHUNK: &str = "an ink box larger than a set's chunk";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const ANSWER_CUT_SHORT_MAP_LONGER_THAN: &str =
    "truncated response: the map exceeds the remaining data";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const CODEPOINT_REQUEST_DOES_COVER: &str = "a codepoint the request does not cover";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const ANSWER_CUT_SHORT_CLUSTERS_LONGER_THAN: &str =
    "truncated response: the clusters exceed the remaining data";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const CLUSTER_REQUEST_DID_ASK: &str = "a cluster the request did not ask for";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const CLUSTERS_SORTED_NAME_ONE_TWICE: &str = "duplicate or unsorted clusters";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const CLUSTER_GLYPH_PAST_COUNT: &str = "a cluster's glyph past the count";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const COLOR_GLYPHS_LEFT_OUT_REQUEST_LEAVES: &str =
    "color glyphs left out of a request that leaves none out";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const COLOR_CODEPOINT_REQUEST_DOES_COVER: &str = "a color codepoint the request does not cover";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const COLOR_CODEPOINTS_SORTED_NAME_ONE_TWICE: &str = "duplicate or unsorted color code points";

/// Why the font helper cannot draw an outline font. The console logs it,
/// and vtium-config shows it beside the font.
pub const BYTES_AFTER_LAST_STRIKE_COLOR_CODEPOINTS: &str =
    "bytes after the last strike and the color codepoints";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const PARSE_REQUEST: &str = "not a parse request";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const NO_FONT: &str = "no font";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn parser_cannot_set_no_new_privileges(e: impl fmt::Display) -> String {
    format!("the parser cannot set no-new-privileges: {e}")
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn parser_cannot_set_limits_e(e: impl fmt::Display) -> String {
    format!("the parser cannot set its limits: {e}")
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const PARSER_REFUSES_RUN_ROOT: &str = "the parser refuses to run as root";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn parser_cannot_read_request_e(e: impl fmt::Display) -> String {
    format!("the parser cannot read its request: {e}")
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn malformed_outline_request_why(why: impl fmt::Display) -> String {
    format!("a malformed outline request: {why}")
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn malformed_parse_request_why(why: impl fmt::Display) -> String {
    format!("a malformed parse request: {why}")
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn parser_cannot_answer_e(e: impl fmt::Display) -> String {
    format!("the parser cannot answer: {e}")
}

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub const SECCOMP_RULE_NAMES_TOO_MANY_VALUES: &str = "a seccomp rule names too many values";

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub fn call_number_call_does_fit_filter(call: impl fmt::Display) -> String {
    format!("the call number {call} does not fit a filter")
}

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub fn call_no_argument_arg(arg: impl fmt::Display) -> String {
    format!("a call has no argument {arg}")
}

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub const SECCOMP_RULE_NAMES_NO_VALUES: &str = "a seccomp rule names no values";

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub const SECCOMP_FILTER_MORE_INSTRUCTIONS_THAN_KERNEL: &str =
    "the seccomp filter exceeds the kernel's instruction limit";

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn font_later(font: impl fmt::Display, spelling: impl fmt::Display) -> String {
    format!("{font} {spelling} or later")
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn layer_layer(layer: impl fmt::Display) -> String {
    format!(" from the layer {layer}")
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn set_needs_font_font_which_mac(
    set: impl fmt::Display,
    font: impl fmt::Display,
    from: impl fmt::Display,
) -> String {
    format!(
        "{set} needs the font {font}{from}, which is not on this machine, so vtium draws its characters from the next font that has them"
    )
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn set_needs_font_font_font_nam(
    set: impl fmt::Display,
    font: impl fmt::Display,
    from: impl fmt::Display,
    c: impl fmt::UpperHex,
) -> String {
    format!(
        "{set} needs the font {font}{from}, and the font of that name on this machine lacks U+{c:04X}, so vtium counts it as missing and draws its characters from the next font that has them"
    )
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn set_needs_font_font_which_mac_2(
    set: impl fmt::Display,
    font: impl fmt::Display,
    from: impl fmt::Display,
    of: impl fmt::Display,
) -> String {
    format!(
        "{set} needs the font {font}{from}, which is not on this machine. That font is {of} at one size, so vtium draws {of} at that size without it"
    )
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn machine(path: impl fmt::Display) -> String {
    format!("{path} is not on this machine")
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub const REGULAR_FILE: &str = "not a regular file";

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn larger_than_limit_bytes(limit: impl fmt::Display) -> String {
    format!("larger than {limit} bytes")
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn more_than_cap_entries(dir: impl fmt::Display, cap: impl fmt::Display) -> String {
    format!("{dir} has more than {cap} entries")
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn no_font_family_family_among_first(
    family: impl fmt::Display,
    cap: impl fmt::Display,
) -> String {
    format!(
        "font family {family} not found in the first {cap} outline font files (the search limit)"
    )
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn no_regular_face_family_family_among(
    family: impl fmt::Display,
    cap: impl fmt::Display,
    path: impl fmt::Display,
) -> String {
    format!(
        "no Regular face of family {family} among the first {cap} outline font files, the most one search opens; {path} holds a face of it in another style"
    )
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn link_leads_out_font_directories(path: impl fmt::Display) -> String {
    format!("{path} is a link that leads out of the font directories")
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn more_than_family_entries_max_entries(
    dir: impl fmt::Display,
    family_entries_max: impl fmt::Display,
) -> String {
    format!("{dir} has more than {family_entries_max} entries")
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn link_leads_out_kbd_data_directories(path: impl fmt::Display) -> String {
    format!("{path} is a link that leads out of the kbd data directories")
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn no_font_family_family_no_kbd(
    family: impl fmt::Display,
    kbd: impl fmt::Display,
    join: impl fmt::Display,
) -> String {
    format!(
        "no font of family {family}: no kbd console font of that name in {kbd}, and no outline font of that family in {join}"
    )
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn no_kbd_font_name(name: impl fmt::Display, dirs: impl fmt::Display) -> String {
    format!("no kbd font {name} in {dirs}")
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn no_kbd_unimap_name(name: impl fmt::Display) -> String {
    format!("no kbd unimap {name}")
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn gzipped_vtium(path: impl fmt::Display) -> String {
    format!(
        "{path} is gzipped. vtium reads a .hex font uncompressed, so decompress the file with gunzip and name the file that gives."
    )
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn cp_size_cpi_font_outline_font(path: impl fmt::Display) -> String {
    format!("cp-size= is for a CPI font, and {path} is an outline font")
}

/// Why the font helper cannot find or use a font file that a font set
/// names. The console logs it, and check-config and vtium-config show it
/// beside the font set.
pub fn names_no_font_kernel_command_line(vconsole_conf: impl fmt::Display) -> String {
    format!(
        "{vconsole_conf} names no FONT= and the kernel command line no vconsole.font=, so the console keeps the kernel's font: use console:VT"
    )
}

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub fn more_than_one_element_id_id(id: impl fmt::Display) -> String {
    format!("more than one element has the id {id}")
}

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const SYMBOL_VIEWBOX_FOUR_NUMBERS_WIDTH: &str =
    "its symbol's viewBox is not four numbers with a width and a height above 0";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const SYMBOL_NO_VIEWBOX: &str = "its symbol has no viewBox";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const SYMBOL_DATA_HOTSPOT_TWO_NUMBERS: &str = "its symbol's data-hotspot is not two numbers";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const SYMBOL_NO_DATA_HOTSPOT: &str = "its symbol has no data-hotspot";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const SYMBOL_DATA_HOTSPOT_LIES_OUTSIDE_VIEWBOX: &str =
    "its symbol's data-hotspot lies outside its viewBox";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub fn longer_than_mib(n: impl fmt::Display) -> String {
    format!("it is longer than {n} MiB")
}

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const UTF_8_TEXT: &str = "it is not UTF-8 text";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub fn xml_file_vtium_can_read_e(e: impl fmt::Display) -> String {
    format!("it is not an XML file vtium can read ({e})")
}

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const SVG_FILE: &str = "it is not an SVG file";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const VTIUM_CANNOT_READ_ATTRIBUTES_SVG_ELEMENT: &str =
    "vtium cannot read the attributes of its svg element";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub fn drawing_failed_e(e: impl fmt::Display) -> String {
    format!("drawing it failed: {e}")
}

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const PICTURE_NO_PIXELS: &str = "its picture has no pixels";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const SYMBOL_DRAWS_NOTHING: &str = "its symbol draws nothing";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const CURSOR_FILE_DOES_START_XCUR: &str =
    "it is not a cursor file: it does not start with Xcur";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const ENDS_INSIDE_HEADER: &str = "it ends inside its header";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub fn header_header_bytes_long_shorter_than(
    header: impl fmt::Display,
    header_min: impl fmt::Display,
) -> String {
    format!("its header is {header} bytes long, shorter than the {header_min} bytes of its fields")
}

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub fn table_contents_entries_entries_more_than(
    entries: impl fmt::Display,
    xcursor_toc_max: impl fmt::Display,
) -> String {
    format!("its table of contents has {entries} entries, more than {xcursor_toc_max}")
}

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const TABLE_CONTENTS_RUNS_PAST_END_FILE: &str =
    "its table of contents runs past the end of the file";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub fn no_picture_most_pointer_side_max(pointer_side_max: impl fmt::Display) -> String {
    format!("it has no picture of at most {pointer_side_max} pixels a side")
}

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const IMAGE_HEADER_RUNS_PAST_END_FILE: &str = "an image's header runs past the end of the file";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub fn image_header_length_bytes_long_image(
    length: impl fmt::Display,
    image_header: impl fmt::Display,
) -> String {
    format!("an image's header is {length} bytes long, not {image_header}")
}

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const CHUNK_TABLE_CALLS_IMAGE_ONE: &str = "a chunk the table calls an image is not one";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub fn image_size_sub_sits_where_table(
    sub: impl fmt::Display,
    subtype: impl fmt::Display,
) -> String {
    format!("an image of size {sub} sits where the table names size {subtype}")
}

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub fn image_version_version_1(version: impl fmt::Display) -> String {
    format!("an image has version {version}, not 1")
}

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const IMAGE_NO_PIXELS: &str = "an image has no pixels";

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub fn image_hotspot_xhot_yhot_lies_outside(
    xhot: impl fmt::Display,
    yhot: impl fmt::Display,
    width: impl fmt::Display,
    height: impl fmt::Display,
) -> String {
    format!("an image's hotspot {xhot},{yhot} lies outside its {width} × {height} pixels")
}

/// Why the font helper cannot read a pointer theme's file. The console logs
/// it, and vtium-config shows it beside the theme.
pub const IMAGE_PIXELS_RUN_PAST_END_FILE: &str = "an image's pixels run past the end of the file";

/// Why the console refuses an answer of the font helper's, of glyphs or of
/// an outline font's cells: it is larger than `max` bytes. The log line of
/// the refusal shows it.
pub fn larger_than_bytes(max: impl fmt::Display) -> String {
    format!("larger than {max} bytes")
}

/// Why the console refuses an outline answer: a cluster in it is empty or
/// holds more than `max` characters. The log line of the refusal shows it.
pub fn cluster_too_long(max: impl fmt::Display) -> String {
    format!("a cluster that is empty or holds more than {max} characters")
}

/// Why the console refuses an outline request or answer: its cell is wider
/// than `max` pixels, or 0 or more than `max` pixels high. The log line of
/// the refusal shows it.
pub fn cell_out_of_range(max: impl fmt::Display) -> String {
    format!("a cell wider than {max} pixels, or a height of 0 or of more than {max} pixels")
}

/// Why the console refuses an outline answer: its cell is 0 or more than
/// `max` pixels wide, or its baseline lies below the cell. The log line of
/// the refusal shows it.
pub fn cell_width_or_baseline(max: impl fmt::Display) -> String {
    format!("a cell width of 0 or of more than {max} pixels, or a baseline below the cell")
}

/// Why the console refuses an outline answer: it holds more glyphs than its
/// map and clusters name, or more than `max`. The log line of the refusal
/// shows it.
pub fn too_many_glyphs_named(max: impl fmt::Display) -> String {
    format!("more glyphs than the map and clusters name, or more than {max}")
}
