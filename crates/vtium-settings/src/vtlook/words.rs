//! What vtium says of a vtlook and the files it names: each error the
//! reader finds in a vtlook file, its `[requires]` section and its `.cube`
//! color tables, a spatial filter whose shader file vtium does not read,
//! a planned filter, and the journal's line on a vtlook a head does not
//! draw. check-config prints each error after the file and line it names,
//! and vtium-config's Problems list shows it. The words of shader files
//! are in `shader/words.rs`.
//!
//! References:
//! - ADR-1304: the vtlook, its filters and its color tables.
//! - ADR-1514 D1: the words of the vtlook module's files.

use std::fmt;

/// The error of a `[spatial NAME]` section whose shader file `file` is
/// installed but not active, which names the file and the command that
/// activates it.
///
/// References:
/// - ADR-1205 D4, "An upgrade activates what the package newly ships": a shader that is not active says so, and "planned" is kept for a filter with no shader file.
pub fn inactive_shader(file: &str) -> String {
    format!(
        "vtium does not read the shader file {file}, because the file is installed but not active. A shader is active while {batch} lists the file's path. To activate the shader, select it on vtium-config's Effects tab and press [Space]. Or run vtium-config activate {file} --install.",
        batch = crate::batch::BATCH_FILE
    )
}

/// A `.cube` file's line `found` that starts with no keyword vtium knows, which
/// names the keywords.
pub fn cube_unknown_keyword(found: impl fmt::Display) -> String {
    format!("found {found}, needs TITLE, LUT_3D_SIZE, LUT_1D_SIZE, DOMAIN_MIN or DOMAIN_MAX")
}

/// A `.cube` file's `keyword` line after the first data line.
pub fn cube_keyword_after_data(keyword: impl fmt::Display) -> String {
    format!("found {keyword} after the first data line, needs every keyword line before the data")
}

/// A `.cube` file's `keyword` line a second time, the first on line `first`.
pub fn cube_keyword_again(keyword: impl fmt::Display, first: impl fmt::Display) -> String {
    format!("found {keyword} again, needs each keyword once; the first is on line {first}")
}

/// A `.cube` file's TITLE line `found` whose title is not quoted text.
pub fn cube_bad_title(found: impl fmt::Display) -> String {
    format!("found {found}, needs TITLE \"text\"")
}

/// A `.cube` file's `keyword` line `found` that does not hold the three numbers
/// `w` stands for.
pub fn cube_bad_domain(
    found: impl fmt::Display,
    keyword: impl fmt::Display,
    w: impl fmt::Display,
) -> String {
    format!("found {found}, needs {keyword} {w} {w} {w}")
}

/// A `.cube` file's `keyword` line after the size line `other`, of the other
/// kind.
pub fn cube_both_sizes(keyword: impl fmt::Display, other: impl fmt::Display) -> String {
    format!("found {keyword} after {other}, needs one of the two")
}

/// A `.cube` file's size line `found` whose size is outside `min` to `max`.
pub fn cube_size_out_of_range(
    found: impl fmt::Display,
    min: impl fmt::Display,
    max: impl fmt::Display,
) -> String {
    format!("found {found}, needs {min} to {max}")
}

/// A `.cube` file's size line `found` whose table vtium has no memory for.
pub fn cube_too_big(found: impl fmt::Display) -> String {
    format!("found {found}, and vtium has no memory for a table of that size")
}

/// A `.cube` file's data line `found` that does not hold three numbers.
pub fn cube_bad_data(found: impl fmt::Display) -> String {
    format!("found \"{found}\", needs three numbers separated by blanks")
}

/// A line of a `.cube` or shader file that is not UTF-8 text.
pub const LINE_NOT_UTF8: &str = "found bytes that are not UTF-8 text, needs a line of text";

/// A line of a `.cube` or shader file that holds a control character other than
/// tab.
pub const LINE_CONTROL: &str = "found a control character, needs a line with none but tab";

/// A `.cube` file with no size line.
pub const CUBE_NO_SIZE: &str = "found no LUT_3D_SIZE or LUT_1D_SIZE line, needs one of the two";

/// The size line a `.cube` file's data needs: `keyword` and `s`, as
/// `found_data_lines` names it.
pub fn cube_size_of(keyword: impl fmt::Display, s: impl fmt::Display) -> String {
    format!("{keyword} {s} cubed")
}

/// A `.cube` file whose `found` data lines are not the `want` that its size
/// line `of` asks for.
pub fn cube_data_lines(
    found: impl fmt::Display,
    want: impl fmt::Display,
    of: impl fmt::Display,
) -> String {
    format!("found {found} data lines, needs {want}, {of}")
}

/// A `.cube` file whose table, of the size `of`, vtium cannot hold.
pub fn cube_unholdable(of: impl fmt::Display) -> String {
    format!("found a table vtium cannot hold, needs {of}")
}

/// Why vtium treats a `.cube` or shader file as missing: `why`.
pub fn missing_because(why: impl fmt::Display) -> String {
    format!("vtium treats the file as missing, because {why}")
}

/// Why vtium treats a `.cube` file as missing: it is larger than `mib` MiB,
/// `bytes` bytes.
pub fn cube_too_large(mib: impl fmt::Display, bytes: impl fmt::Display) -> String {
    format!(
        "the file is larger than {mib} MiB ({bytes} bytes), the most that a .cube file can hold."
    )
}

/// Why vtium treats a `.cube` or shader file as missing: the system's error
/// `kind`.
pub fn cannot_read_it(kind: impl fmt::Display) -> String {
    format!("vtium cannot read the file: {kind}.")
}

/// A vtlook file named as the built-in vtlook, `default` and `suffix`, which
/// vtium never reads.
pub fn default_name_taken(default: impl fmt::Display, suffix: impl fmt::Display) -> String {
    format!(
        "vtium never reads a file named {default}{suffix}, because {default} is the name of the built-in vtlook. Give the file another name."
    )
}

/// A look's `vtlook` that names `name`, which is not a vtlook's name of 1 to
/// `max` characters.
pub fn bad_vtlook_name(name: impl fmt::Display, max: impl fmt::Display) -> String {
    format!(
        "The name \"{name}\" is not a vtlook's name. A vtlook's name is 1 to {max} of the characters A-Z a-z 0-9 . _ + -, with no path."
    )
}

/// A vtlook file `name` and `suffix` in `dir` that is a symbolic link to
/// nothing.
pub fn dangling_link(
    name: impl fmt::Display,
    suffix: impl fmt::Display,
    dir: impl fmt::Display,
) -> String {
    format!("{name}{suffix} in {dir} is a symbolic link to a file that does not exist.")
}

/// A vtlook `name` and `suffix` that is not in `dir`.
pub fn no_vtlook_file(
    name: impl fmt::Display,
    suffix: impl fmt::Display,
    dir: impl fmt::Display,
) -> String {
    format!("There is no file {name}{suffix} in {dir}.")
}

/// Why vtium does not read a vtlook file, the trust rule's `why`.
pub fn not_read_because(why: impl fmt::Display) -> String {
    format!("vtium does not read the file, because {why}")
}

/// A vtlook file larger than `vtlook_file_max` bytes.
pub fn vtlook_too_large(vtlook_file_max: impl fmt::Display) -> String {
    format!("The file is larger than {vtlook_file_max} bytes, the most a vtlook may hold.")
}

/// A vtlook that is not a regular file.
pub const VTLOOK_NOT_A_FILE: &str = "The vtlook is not a regular file.";

/// A vtlook file vtium cannot read, for the system's error `kind`.
pub fn vtlook_unreadable(kind: impl fmt::Display) -> String {
    format!("vtium cannot read the file: {kind}.")
}

/// A vtlook file vtium cannot read, with no error from the system.
pub const VTLOOK_UNREADABLE: &str = "vtium cannot read the file.";

/// After [`dangling_link`]: the link hides the preset `file` in `preset`.
pub fn link_hides_preset(file: impl fmt::Display, preset: impl fmt::Display) -> String {
    format!(
        " vtium does not read the preset {file} in {preset} while the link is there. To use the preset, fix the link or remove the link."
    )
}

/// A list of words, `rest` joined by commas, then `last` after "or".
pub fn or_list(rest: impl fmt::Display, last: impl fmt::Display) -> String {
    format!("{rest} or {last}")
}

/// A file `file` that is in none of the folders `within` names.
pub fn no_file_in(file: impl fmt::Display, within: impl fmt::Display) -> String {
    format!("There is no file {file} in {within}.")
}

/// A vtlook's line that is not UTF-8 text.
pub const LINE_BYTES_NOT_UTF8: &str = "This line holds bytes that are not UTF-8 text.";

/// A vtlook's line that holds a control character other than tab.
pub const LINE_CONTROL_IN_VTLOOK: &str =
    "This line holds a control character. A vtlook allows no control character other than tab.";

/// A vtlook's line `found` before its `version = 1` line.
pub fn before_version(found: impl fmt::Display) -> String {
    format!("found {found} before version = 1, needs version = 1 first")
}

/// A vtlook with more than `vtlook_sections_max` sections.
pub fn too_many_sections(vtlook_sections_max: impl fmt::Display) -> String {
    format!("The file has more than {vtlook_sections_max} sections, the most a vtlook may have.")
}

/// A vtlook's line `found` that is neither a section heading nor a setting.
pub fn not_a_line(found: impl fmt::Display) -> String {
    format!("found {found}, needs a section heading or key = value")
}

/// A vtlook's second `version` line, the first on line `first`.
pub fn version_again(first: impl fmt::Display) -> String {
    format!("version is set twice, needs it once; the first is on line {first}")
}

/// A vtlook's `version` line of `found`, a version vtium does not read.
pub fn bad_version(found: impl fmt::Display) -> String {
    format!("version = {found}, needs version = 1")
}

/// A vtlook's key `found` before its first section, where only `version`
/// stands.
pub fn key_before_section(found: impl fmt::Display) -> String {
    format!("found {found} before the first section, needs version = 1 alone there")
}

/// A vtlook with no `version = 1` line.
pub const NO_VERSION: &str =
    "The file has no version = 1 line. A vtlook needs that line before its first section.";

/// A vtlook's section heading `found` that names no kind of section.
pub fn bad_heading(found: impl fmt::Display) -> String {
    format!("found {found}, needs [requires], [color FILTER] or [spatial FILTER]")
}

/// A vtlook's second `[requires]` section, the first on line `first`.
pub fn requires_again(first: impl fmt::Display) -> String {
    format!("found a second [requires], needs one at most; the first is on line {first}")
}

/// A vtlook's filter `found` a second time, the first on line `first`.
pub fn filter_again(found: impl fmt::Display, first: impl fmt::Display) -> String {
    format!("found {found} a second time, needs each filter once; the first is on line {first}")
}

/// A vtlook with two shaders that read their previous frame.
pub const TWO_FRAME_READERS: &str =
    "found two shaders that read their previous frame, needs at most one";

/// A vtlook's key `key` set twice, the first on line `first`.
pub fn key_again(key: impl fmt::Display, first: impl fmt::Display) -> String {
    format!("{key} is set twice, needs it once; the first is on line {first}")
}

/// A vtlook's filter `found` of the layer `layer`, which this build of vtium
/// has no filters of.
pub fn filter_not_built(found: impl fmt::Display, layer: impl fmt::Display) -> String {
    format!("found {found}, but this build of vtium has no {layer} filters")
}

/// A vtlook's filter `found` that vtium does not know, with the filters it
/// knows, `needs`.
pub fn unknown_filter(found: impl fmt::Display, needs: impl fmt::Display) -> String {
    format!("found {found}, needs {needs}")
}

/// What a setting in the section of the filter `name`, which has no parameter,
/// needs.
pub fn no_parameter(name: impl fmt::Display) -> String {
    format!("no parameter, because {name} has no parameters")
}

/// What a setting needs: one of `choices`.
pub fn one_of(choices: impl fmt::Display) -> String {
    format!("one of {choices}")
}

/// A vtlook's parameter `found` that its filter does not have, with what it
/// `needs`.
pub fn unknown_parameter(found: impl fmt::Display, needs: impl fmt::Display) -> String {
    format!("found {found}, needs {needs}")
}

/// A vtlook's parameter `key` set twice, the first on line `first`.
pub fn parameter_again(key: impl fmt::Display, first: impl fmt::Display) -> String {
    format!("{key} is set twice, needs it once; the first is on line {first}")
}

/// A vtlook's parameter `key` set to `value`, which is not what it `needs`.
pub fn bad_parameter(
    key: impl fmt::Display,
    value: impl fmt::Display,
    needs: impl fmt::Display,
) -> String {
    format!("{key} = {value}, needs {needs}")
}

/// A vtlook's parameter `name`, which has no default and is not set, with what
/// it `needs`.
pub fn parameter_unset(name: impl fmt::Display, needs: impl fmt::Display) -> String {
    format!("{name} is not set and has no default, needs {needs}")
}

/// What a number parameter needs: a number from `min` to `max`.
pub fn number_from(min: impl fmt::Display, max: impl fmt::Display) -> String {
    format!("a number from {min} to {max}")
}

/// What an integer parameter needs: an integer from `min` to `max`.
pub fn integer_from(min: impl fmt::Display, max: impl fmt::Display) -> String {
    format!("an integer from {min} to {max}")
}

/// What a color parameter needs.
pub const A_COLOR: &str = "a color r,g,b, each 0 to 255";

/// What an on-off parameter needs.
pub const YES_OR_NO: &str = "yes or no";

/// What a file parameter needs: the name of a file of the `suffixes` in
/// `looks`.
pub fn file_parameter(suffixes: impl fmt::Display, looks: impl fmt::Display) -> String {
    format!("the name of a {suffixes} file in {looks}, with no path")
}

/// The stage of a vtlook's run that failed: its color table, in the journal's
/// line on the vtlook.
pub const BUILDING_TABLE: &str = "building the color table";

/// The stage of a vtlook's run that failed: a shader's compile, in the
/// journal's line on the vtlook.
pub const COMPILING_SHADER: &str = "compiling the shader";

/// The filter `name`, of the layer `layer`, at `place` of `of` in its layer, in
/// the journal's line on a vtlook.
pub fn filter_place(
    f: &mut fmt::Formatter<'_>,
    layer: impl fmt::Display,
    place: impl fmt::Display,
    of: impl fmt::Display,
    name: impl fmt::Display,
) -> fmt::Result {
    write!(f, "{layer} filter {place} of {of}, {name}")
}

/// The filters `p` and `q`, `a` and `b`, of the layer `layer`, in the journal's
/// line on a vtlook.
pub fn filter_pair(
    f: &mut fmt::Formatter<'_>,
    layer: impl fmt::Display,
    p: impl fmt::Display,
    q: impl fmt::Display,
    a: impl fmt::Display,
    b: impl fmt::Display,
) -> fmt::Result {
    write!(f, "{layer} filters {p} and {q}, {a} and {b}")
}

/// After a vtlook's first error, one more error that the line does not name.
pub const ONE_MORE_ERROR: &str = "; 1 more error";

/// After a vtlook's first error, `n` more errors, two or more, that the line
/// does not name.
pub fn more_errors(n: impl fmt::Display) -> String {
    format!("; {n} more errors")
}

/// The journal's line on the vtlook `vtlook`, read at `at`, that the head
/// `head` does not draw: its first error `said`, and `more`.
pub fn vtlook_failed(
    vtlook: impl fmt::Display,
    at: impl fmt::Display,
    said: impl fmt::Display,
    more: impl fmt::Display,
    head: impl fmt::Display,
) -> String {
    format!(
        "vtlook {vtlook} ({at}): {said}{more}; display group {head} draws the built-in vtlook instead"
    )
}

/// The note on the planned `layer` filter `filter`, on the line `line` of the
/// vtlook `file`, which vtium reads and does nothing with yet.
pub fn filter_planned(
    file: impl fmt::Display,
    line: impl fmt::Display,
    layer: impl fmt::Display,
    filter: impl fmt::Display,
) -> String {
    format!(
        "{file}:{line}: The {layer} filter {filter} is planned. vtium reads the filter and does nothing with it yet."
    )
}

/// The planned filter `last` that the head `head` draws the vtlook without, in
/// [`vtlook_drawn`].
pub fn planned_filter(last: impl fmt::Display, head: impl fmt::Display) -> String {
    format!(
        "display group {head} draws the vtlook without the planned filter {last}, which does nothing yet"
    )
}

/// The planned filters `rest` and `last` that the head `head` draws the vtlook
/// without, in [`vtlook_drawn`].
pub fn planned_filters(
    rest: impl fmt::Display,
    last: impl fmt::Display,
    head: impl fmt::Display,
) -> String {
    format!(
        "display group {head} draws the vtlook without the planned filters {rest} and {last}, which do nothing yet"
    )
}

/// The journal's line on the vtlook `vtlook`, read at `at`, that the head draws
/// with `said`.
pub fn vtlook_drawn(
    vtlook: impl fmt::Display,
    at: impl fmt::Display,
    said: impl fmt::Display,
) -> String {
    format!("vtlook {vtlook} ({at}): {said}")
}

/// What `min-size` and `max-size` need.
pub const NEEDS_SIZE: &str = "any or WxH, each side a whole number from 1 to 65535";

/// What `min-dpi` and `max-dpi` need.
pub const NEEDS_DPI: &str = "any or a whole number from 1 to 1000";

/// What `min-fps` needs.
pub const NEEDS_FPS: &str = "any, refresh or a whole number from 1 to 1000";

/// What `gpu` needs.
pub const NEEDS_GPU: &str = "any, yes or no";

/// A `[requires]` key `found` that vtium does not know, with the keys it knows.
pub fn unknown_requirement(found: impl fmt::Display, keys: impl fmt::Display) -> String {
    format!("found {found}, needs one of {keys}")
}

/// A `[requires]` key `key` set to `value`, which is not what it `needs`.
pub fn bad_requirement(
    key: impl fmt::Display,
    value: impl fmt::Display,
    needs: impl fmt::Display,
) -> String {
    format!("{key} = {value}, needs {needs}")
}

/// A `[requires]` pair whose minimum `min`, `min_value`, exceeds its maximum
/// `max`, `max_value`.
pub fn min_exceeds_max(
    min: impl fmt::Display,
    min_value: impl fmt::Display,
    max: impl fmt::Display,
    max_value: impl fmt::Display,
) -> String {
    format!("{min} = {min_value} exceeds {max} = {max_value}")
}

/// Why vtium treats a vtlook's `.cube` file as missing in the table's own
/// check.
pub const CUBE_INACTIVE: &str = "vtium treats the file as missing. vtium reads a .cube file only after the batch and the trust rule pass the file. Nothing passed this file.";

/// The filter `filter`, which names no color table.
pub fn no_color_table(filter: impl fmt::Display) -> String {
    format!("{filter} has no color table")
}
