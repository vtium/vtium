//! What the font helper's serving loop and its own program,
//! `vtium-font-helper`, say: the errors of a command line that is wrong,
//! why the console or the font helper refuses a message on the socket
//! between them, the errors and notes about a font set the font helper
//! loads, and the errors of its sandbox. The console logs each one, and
//! vtium-config shows those about a font set beside it. A person who runs
//! the program by hand reads the command line's errors on standard error.

use std::fmt;

/// The command line named an option that the font helper does not take.
pub fn unknown_option(option: &str) -> String {
    format!(
        "The font helper does not take the option {option}. vtium starts it with --font-dir, --kbd-dir, --vconsole-conf, --kernel-cmdline, --locale and --sandbox."
    )
}

/// The command line ended right after an option that needs a value.
pub fn needs_value(option: &str) -> String {
    format!("The font helper's option {option} needs a value after it.")
}

/// `--sandbox` was given a value other than `on` or `off`.
pub fn sandbox_on_or_off(value: &str) -> String {
    format!("The font helper's option --sandbox takes on or off, not {value}.")
}

/// The command line held an argument that is not an option.
pub fn takes_no_argument(argument: &str) -> String {
    format!(
        "The font helper takes options alone, not the argument {argument}. vtium starts it itself, so running it by hand does nothing useful."
    )
}

/// The command line held an argument that is not UTF-8, shown with each
/// byte that is not UTF-8 replaced by U+FFFD.
pub fn not_utf8(argument: &str) -> String {
    format!("The font helper reads only UTF-8 arguments, and {argument} is not.")
}

/// The helper could not mark the descriptors it inherited close-on-exec,
/// with the system's error `e`.
pub fn cannot_mark_inherited(e: &std::io::Error) -> String {
    format!("The font helper cannot mark the files it inherited close-on-exec: {e}")
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const CONSOLE_FONT_HELPER_COME_DIFFERENT_BUILDS: &str = "the console and the font helper come from different builds of vtium, so the font helper cannot read the console's request; reinstall vtium so that both come from one build";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const REQUEST_CUT_SHORT: &str = "a request cut short";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn what_past_bound_max(what: impl fmt::Display, max: impl fmt::Display) -> String {
    format!("{what} past its bound of {max}")
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const UNKNOWN_REQUEST_KIND: &str = "an unknown request kind";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const FONT_SET_NAME: &str = "a font set's name";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const FONT_SET_NAME_OUTSIDE_SET: &str = "a font set's name outside A-Z a-z 0-9 . _ + -";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const FONT_SET_TEXT: &str = "a font set's text";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const FONT_SET_TEXT_NOT_UTF_8: &str = "a font set's text that is not UTF-8";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn cell_query_cell_height_more_than(cell_side_max: impl fmt::Display) -> String {
    format!("a cell query at a cell, or at a height of more than {cell_side_max} pixels")
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const SOURCES_COVERAGE_QUERY_HEIGHT: &str = "a sources or coverage query at a height";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn cell_side_0_more_than_cell(cell_side_max: impl fmt::Display) -> String {
    format!("a cell side of 0 or of more than {cell_side_max} pixels")
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const LINE_SPACING_CELL_SOURCES_QUERY: &str = "line spacing on a cell or sources query";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const LINE_SPACING_LEAVES_CELL_NO_TEXT: &str = "line spacing that leaves the cell no text band";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const UNKNOWN_STYLE: &str = "an unknown style";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const STYLE_OTHER_THAN_REGULAR_REQUEST_ASK: &str =
    "a style other than regular on a request that is not an ask";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const UNKNOWN_SCRIPT: &str = "an unknown script";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const SUPERSCRIPT_SUBSCRIPT_REQUEST_ASK: &str =
    "a superscript or subscript on a request that is not an ask";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const UNKNOWN_CLUSTER_WIDTH: &str = "an unknown cluster width";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const CLUSTER_WIDTH_REQUEST_ASK: &str = "a cluster width on a request that is not an ask";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const UNKNOWN_LINE_SIZE: &str = "an unknown line size";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const DOUBLE_SIZE_REQUEST_ASK: &str = "a double size on a request that is not an ask";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const SUPERSCRIPT_SUBSCRIPT_DOUBLE_SIZE: &str = "a superscript or subscript at a double size";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn double_size_whose_cell_side_more(cell_side_max: impl fmt::Display) -> String {
    format!("a double size whose cell has a side of more than {cell_side_max} pixels")
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const DISPLAY_CAPABILITIES_HELPER_DOES_READ: &str =
    "display capabilities this helper does not read";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const CODEPOINTS_ASKED: &str = "the codepoints asked for";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const CODEPOINT_UNICODE_SCALAR_VALUE: &str = "a codepoint that is not a Unicode scalar value";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const CLUSTERS_ASKED: &str = "the clusters asked for";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const CLUSTER_SCALAR_VALUES: &str = "a cluster's scalar values";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const CLUSTER_HOLDING_CODEPOINT_SCALAR_VALUE: &str =
    "a cluster holding a codepoint that is not a scalar value";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const EMPTY_CLUSTER: &str = "an empty cluster";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const RANGES_HELD: &str = "the ranges held";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const HELD_RANGE_OUT_ORDER_PAST_UNICODE: &str = "a held range out of order or past Unicode";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const CONSOLE_FONT_PAST_KERNEL_BOUNDS: &str = "a console font past the kernel's bounds";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const CONSOLE_FONT_DATA: &str = "a console font's data";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const CONSOLE_FONT_DATA_LONG_SHAPE: &str = "a console font's data not as long as its shape";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const CONSOLE_FONT_MAP: &str = "a console font's map";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const UNKNOWN_CONSOLE_FONT_FLAG: &str = "an unknown console font flag";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn cannot_read_request_e(e: impl fmt::Display) -> String {
    format!("cannot read a request: {e}")
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const SERVE_REQUEST: &str = "not a serve request";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const FONT_FILE_PATH: &str = "a font file's path";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const FONT_FILE_PATH_ABSOLUTE_UTF_8: &str =
    "a font file's path that is not an absolute UTF-8 path";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const ACTIVE_FONTS: &str = "the active fonts";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const ACTIVE_FONT_PATH: &str = "an active font's path";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn active_fonts_paths_past_their_bound(active_bytes_max: impl fmt::Display) -> String {
    format!("active fonts' paths past their bound of {active_bytes_max} bytes")
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const ACTIVE_FONT_PATH_ABSOLUTE_UTF_8: &str =
    "an active font's path that is not an absolute UTF-8 path";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn active_fonts_whose_files_belong_uid(owner: impl fmt::Display) -> String {
    format!(
        "active fonts whose files belong to uid {owner}, which is neither root nor the font helper's own account"
    )
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn sources_left_out_past_max(max: impl fmt::Display) -> String {
    format!("sources left out past the {max} a font set holds")
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const GLYPH_REQUEST_WHERE_POINTER_ASK_EXPECTED: &str =
    "a glyph request where a pointer ask was expected";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const POINTER_ASK_UNKNOWN_FILE_KIND: &str = "a pointer ask of an unknown file kind";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const POINTER_ASK_UNKNOWN_SHAPE: &str = "a pointer ask for an unknown shape";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const POINTER_ASK_WHOSE_POINTER_SIZE_8: &str =
    "a pointer ask whose pointer-size is not 8 to 64, or set for an SVG file";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const POINTER_ASK_HEIGHTS: &str = "a pointer ask's heights";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const POINTER_ASK_SVG_FILE_NO_HEIGHT: &str = "a pointer ask for an SVG file with no height";

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub fn pointer_ask_height_0_more_than(cell_side_max: impl fmt::Display) -> String {
    format!("a pointer ask's height of 0 or of more than {cell_side_max} pixels")
}

/// Why the console, the font helper or its parsing child refuses a message
/// on the socket between them. The log line of the refusal shows it.
pub const POINTER_FILE_BYTES: &str = "a pointer file's bytes";

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub fn helper_cannot_close_what_inherited_e(e: impl fmt::Display) -> String {
    format!("the font helper cannot close what it inherited: {e}")
}

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub fn helper_cannot_start_again_without_what(why: impl fmt::Display) -> String {
    format!("the font helper cannot start again without what it inherited: {why}")
}

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub fn helper_cannot_set_limits_e(e: impl fmt::Display) -> String {
    format!("the font helper cannot set its limits: {e}")
}

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub fn cannot_read_ids(e: impl fmt::Display) -> String {
    format!("the font helper cannot read its ids from /proc/self/status: {e}")
}

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub fn no_ids_line(key: impl fmt::Display) -> String {
    format!("the font helper cannot read its ids: /proc/self/status has no {key} line it reads")
}

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub const HELPER_REFUSES_RUN_ROOT: &str = "the font helper refuses to run as root";

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub const HELPER_REFUSES_RUN_GROUP_0_ROOT: &str =
    "the font helper refuses to run with group 0, root's group";

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub fn helper_cannot_enter_landlock_domain_e(e: impl fmt::Display) -> String {
    format!("the font helper cannot enter its landlock domain: {e}")
}

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub fn helper_cannot_build_socket_filter_e(e: impl fmt::Display) -> String {
    format!("the font helper cannot build its socket filter: {e}")
}

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub fn helper_cannot_install_socket_filter_e(e: impl fmt::Display) -> String {
    format!("the font helper cannot install its socket filter: {e}")
}

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub const HELPER_PROCESS_ID_NEGATIVE: &str = "the font helper's process id is negative";

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub fn helper_cannot_build_fallback_filter_e(e: impl fmt::Display) -> String {
    format!("the font helper cannot build its fallback filter: {e}")
}

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub fn helper_cannot_install_fallback_filter_e(e: impl fmt::Display) -> String {
    format!("the font helper cannot install its fallback filter: {e}")
}

/// The font helper's error when it cannot set up its sandbox, which ends
/// it. The console logs it.
pub fn helper_cannot_set_no_new_privileges(e: impl fmt::Display) -> String {
    format!("the font helper cannot set no-new-privileges: {e}")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
#[allow(clippy::too_many_arguments)]
pub fn line_script_source_spelling_gives_no(
    name: impl fmt::Display,
    line: impl fmt::Display,
    spelling: impl fmt::Display,
    width: impl fmt::Display,
    height: impl fmt::Display,
    cell_height: impl fmt::Display,
    lowest: impl fmt::Display,
    highest: impl fmt::Display,
    normal: impl fmt::Display,
) -> String {
    format!(
        "{name}:{line}: script-source={spelling} gives no superscripts or subscripts in the font set's own {width}x{height} character cell. Its characters are {cell_height} pixels high, and there a smaller size must be from {lowest} to {highest} pixels high, from half to three quarters of the {normal}-pixel characters of the font above it."
    )
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub const DOUBLE_SIZE_PAST_LARGEST_CELL: &str = "a double size past the largest cell";

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn no_strike_pixels(height: impl fmt::Display) -> String {
    format!("no strike at {height} pixels")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub const BUILT_FONT_DRAWS_TEXT_PLACE_CHAR: &str = "The built-in font draws the text in its place, and the character cell comes from the configuration";

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn text_font_source_spelling(spelling: impl fmt::Display) -> String {
    format!("the text font source={spelling}")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn font_font_file_file(font: impl fmt::Display, file: impl fmt::Display) -> String {
    format!("{font}, the font file {file},")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn font_among_active_fonts_instead_activat(
    font: impl fmt::Display,
    instead: impl fmt::Display,
    file: impl fmt::Display,
) -> String {
    format!(
        "{font} is not among the active fonts. {instead}. To activate the font file, run vtium-config activate {file} --install"
    )
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn font_counts_missing_because_because_instead(
    font: impl fmt::Display,
    because: impl fmt::Display,
    instead: impl fmt::Display,
) -> String {
    format!("{font} counts as missing because {because} {instead}")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn font_missing_instead(
    font: impl fmt::Display,
    trim_end_matches: impl fmt::Display,
    instead: impl fmt::Display,
) -> String {
    format!("{font} is missing: {trim_end_matches}. {instead}")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn font_cannot_read_instead(
    font: impl fmt::Display,
    trim_end_matches: impl fmt::Display,
    instead: impl fmt::Display,
) -> String {
    format!("{font} cannot be read: {trim_end_matches}. {instead}")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn vtium_left_out_text_font_source(text: impl fmt::Display) -> String {
    format!(
        "vtium left out the text font source={text} after it made the font helper fail, so the built-in font draws the text in its place"
    )
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub const FONT_SET_NO_FONT_OWN_ONLY: &str = "the font set has no font of its own, only layers, so the built-in font draws the text, and the cell comes from the configuration";

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub const NO_SOURCE_LEFT_FOR_CELL: &str =
    "the font set has no source of its own left to take a cell from";

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn source_outline_font_whose_cell_needs(spelling: impl fmt::Display) -> String {
    format!("source={spelling} is an outline font, whose cell needs the height it is drawn at")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn source_x_cell_does_fit_source(
    spelling: impl fmt::Display,
    width: impl fmt::Display,
    height: impl fmt::Display,
    first_spelling: impl fmt::Display,
    cell_width: impl fmt::Display,
    cell_height: impl fmt::Display,
) -> String {
    format!(
        "source={spelling}'s {width}x{height} cell does not fit source={first_spelling}'s {cell_width}x{cell_height}"
    )
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn shortest_strike_source_source_shortest_pixels(
    source: impl fmt::Display,
    shortest: impl fmt::Display,
    height: impl fmt::Display,
) -> String {
    format!(
        "the shortest strike of source={source} is {shortest} pixels high, taller than the {height}-pixel cell, so the built-in font draws the text in the cell of the configuration"
    )
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn source_x_cell_does_fit(
    spelling: impl fmt::Display,
    width: impl fmt::Display,
    height: impl fmt::Display,
) -> String {
    format!("source={spelling}: its {width}x{height} cell does not fit")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn no_glyph_at(width: impl fmt::Display, height: impl fmt::Display) -> String {
    format!("the font set gives no glyph at {width}x{height}")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub const CONSOLE_READ_NO_FONT_VT_START: &str = "the console read no font from its VT at start";

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn font_holds_no_face_family_family(family: impl fmt::Display) -> String {
    format!("the font contains no faces in the {family} family")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn layer_layer(layer: impl fmt::Display) -> String {
    format!(" from the layer {layer}")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn set_needs_font_file_which_vtium(
    set: impl fmt::Display,
    path: impl fmt::Display,
    from: impl fmt::Display,
    because: impl fmt::Display,
) -> String {
    format!(
        "{set} needs the font file {path}{from}, which vtium treats as missing, because {because} vtium draws the font's characters from the next font that has them."
    )
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub const OUTLINE_FONT_SMALLER_BITMAP_FONT: &str =
    "this is an outline font, not a smaller bitmap font";

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn script_source_spelling_e_font_left(
    at: impl fmt::Display,
    spelling: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!("{at}: script-source={spelling}: {e}; the font is left out")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn source_e_because_error_vtium_draws(
    at: impl fmt::Display,
    spelling: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!(
        "{at}: source={spelling}: {e}. Because of this error, vtium draws only the strike of its own cell."
    )
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub const OUTLINE_FONT_BITMAP_STRIKE: &str = "this is an outline font, not a bitmap strike";

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn strike_e_because_error_vtium_leaves(
    at: impl fmt::Display,
    spelling: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!("{at}: strike={spelling}: {e}. Because of this error, vtium leaves the strike out.")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn font_name_machine_lacks_u_c(c: impl fmt::UpperHex) -> String {
    format!(
        "the font of that name on this machine lacks U+{c:04X}, which check= names, so it is not the font the set needs"
    )
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn script_source_ignored_source_above(
    at: impl fmt::Display,
    spelling: impl fmt::Display,
) -> String {
    format!(
        "{at}: script-source={spelling} is ignored: the source above it is an outline font, which draws its own superscripts and subscripts at a smaller size"
    )
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn line_source_left_out(at: impl fmt::Display, line: impl fmt::Display) -> String {
    format!("{at}: {line}; the source is left out")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn render_ignored_because_bitmap_font_whose(
    at: impl fmt::Display,
    spelling: impl fmt::Display,
) -> String {
    format!(
        "{at}: render= is ignored, because {spelling} is a bitmap font, whose characters always have sharp edges"
    )
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn names_no_source(file: impl fmt::Display) -> String {
    format!("{file}: the font set names no source")
}

/// An error or a note of the font helper about a font set it loads. The
/// console logs it, and vtium-config shows it beside the font set.
pub fn malformed_request_why(why: impl fmt::Display) -> String {
    format!("a malformed request: {why}")
}
