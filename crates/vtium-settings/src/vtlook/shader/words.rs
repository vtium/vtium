//! What vtium says of a shader file, a vtlook's spatial filter: each error
//! its reader finds in the file's header and code, and why vtium treats the
//! file as missing. check-config prints each after the file and line it
//! names, vtium-config's Problems list shows it, and the journal logs the
//! first error of a vtlook that fails.
//!
//! References:
//! - ADR-1304: the shader file's header, its parameters and its checks.
//! - ADR-1514 D1: the words of shader.rs live in its folder's words.rs.

use std::fmt;

/// A shader file with neither a reach nor a reads line.
pub const SHADER_NO_REACH_OR_READS: &str = "found no reach or reads, needs both";

/// A shader file's line `found` before its `#pragma vtium shader 1` line.
pub fn before_shader_line(found: impl fmt::Display) -> String {
    format!("found {found} before #pragma vtium shader 1, needs #pragma vtium shader 1 first")
}

/// A shader file's `what` line a second time, the first on line `first`.
pub fn keyword_again(what: impl fmt::Display, first: impl fmt::Display) -> String {
    format!("found {what} again, needs it once; the first is on line {first}")
}

/// What a shader file holds: a `#pragma vtium` line with nothing after it.
pub const PRAGMA_EMPTY: &str = "#pragma vtium with nothing after it";

/// A shader file's `#pragma vtium` line `found` that names no keyword vtium
/// knows, with the `keywords` it knows.
pub fn unknown_pragma(found: impl fmt::Display, keywords: impl fmt::Display) -> String {
    format!("found {found}, needs {keywords}")
}

/// A shader file's `#pragma vtium shader` line of `found`, a version vtium does
/// not read.
pub fn bad_shader_version(found: impl fmt::Display) -> String {
    format!("found #pragma vtium shader {found}, needs #pragma vtium shader 1")
}

/// A shader file's `help` line of `found`, which is not quoted text.
pub fn bad_help(found: impl fmt::Display) -> String {
    format!(
        "found help {found}, needs help \"TEXT\", with \\\" for a quote and \\\\ for a backslash"
    )
}

/// A shader file's `license` line of `found`, which is not an SPDX identifier.
pub fn bad_license(found: impl fmt::Display) -> String {
    format!("found license {found}, needs an SPDX license identifier, such as MIT")
}

/// A shader file's `reads` line of `found`, outside 1 to `reads_max`.
pub fn bad_reads(found: impl fmt::Display, reads_max: impl fmt::Display) -> String {
    format!("found reads {found}, needs a whole number from 1 to {reads_max}")
}

/// A shader file's `#pragma vtium` `keyword` line with the argument `found`,
/// which it does not take.
pub fn pragma_takes_nothing(keyword: impl fmt::Display, found: impl fmt::Display) -> String {
    format!("found #pragma vtium {keyword} {found}, needs #pragma vtium {keyword} with no argument")
}

/// A shader file's `reach` line of `found`, which is not an expression vtium
/// reads.
pub fn bad_reach(found: impl fmt::Display) -> String {
    format!(
        "found reach {found}, needs whole numbers, parameters, width and height joined by + - * /, parentheses, min and max"
    )
}

/// A shader file's `reach` line of `count` tokens, more than
/// `reach_tokens_max`.
pub fn reach_too_long(count: impl fmt::Display, reach_tokens_max: impl fmt::Display) -> String {
    format!("found a reach of {count} words, numbers and signs, needs at most {reach_tokens_max}")
}

/// A shader file's `requires` line of `found`, with no key and value.
pub fn bad_requires(found: impl fmt::Display) -> String {
    format!("found requires {found}, needs requires KEY VALUE")
}

/// A shader file's `requires` key `found` that vtium does not know, with the
/// `keys` it knows.
pub fn unknown_requires(found: impl fmt::Display, keys: impl fmt::Display) -> String {
    format!("found requires {found}, needs one of {keys}")
}

/// A shader file's `requires` `key` of `found`, which is not what it `needs`.
pub fn bad_requires_value(
    key: impl fmt::Display,
    found: impl fmt::Display,
    needs: impl fmt::Display,
) -> String {
    format!("found requires {key} {found}, needs {needs}")
}

/// A shader file's `param` line `found` that does not read as a parameter.
pub fn bad_param(found: impl fmt::Display) -> String {
    format!(
        "found {found}, needs param NAME KIND RANGE DEFAULT \"HELP\", where KIND RANGE is number MIN MAX, integer MIN MAX, color, choice A,B,C or on/off"
    )
}

/// A shader file's `param` line `found` whose kind vtium does not know.
pub fn bad_param_kind(found: impl fmt::Display, kind: impl fmt::Display) -> String {
    format!(
        "found {found}, needs a kind: number, integer, color, choice or on/off, and {kind} is none of them"
    )
}

/// A shader file's number `param` line `found` with no number range.
pub fn bad_number_range(found: impl fmt::Display) -> String {
    format!(
        "found {found}, needs a minimum and a maximum, each a number with at most four digits after the point"
    )
}

/// A shader file's integer `param` line `found` with no whole-number range.
pub fn bad_integer_range(found: impl fmt::Display) -> String {
    format!("found {found}, needs a minimum and a maximum, each a whole number")
}

/// A shader file's choice `param` line `found` whose choices vtium does not
/// read.
pub fn bad_choices(found: impl fmt::Display) -> String {
    format!(
        "found {found}, needs choices A,B,C, each of lowercase letters, digits and -, each once"
    )
}

/// A shader file's `param` line `found` whose default is not what it `needs`.
pub fn bad_param_default(found: impl fmt::Display, needs: impl fmt::Display) -> String {
    format!("found {found}, needs {needs}")
}

/// A shader file's `param` line `found` whose name vtium does not read.
pub fn bad_param_name(found: impl fmt::Display) -> String {
    format!("found {found}, needs a name of lowercase letters, digits and -")
}

/// A shader file's parameter `name` a second time, the first on line `first`.
pub fn param_again(name: impl fmt::Display, first: impl fmt::Display) -> String {
    format!("found {name} a second time, needs each parameter once; the first is on line {first}")
}

/// A shader file's `param` line `found` whose minimum passes its maximum.
pub fn param_min_past_max(found: impl fmt::Display) -> String {
    format!("found {found}, needs a minimum no larger than its maximum")
}

/// What a number parameter's default needs: from `min` to `max`.
pub fn default_number(min: impl fmt::Display, max: impl fmt::Display) -> String {
    format!("a default from {min} to {max}")
}

/// What an integer parameter's default needs: from `min` to `max`.
pub fn default_integer(min: impl fmt::Display, max: impl fmt::Display) -> String {
    format!("a default from {min} to {max}")
}

/// What a color parameter's default needs.
pub const DEFAULT_COLOR: &str = "a default r,g,b, each 0 to 255";

/// What a choice parameter's default needs: one of `choices`.
pub fn default_choice(choices: impl fmt::Display) -> String {
    format!("a default of {choices}")
}

/// What an on-off parameter's default needs.
pub const DEFAULT_SWITCH: &str = "a default of yes or no";

/// A shader file's `#pragma parameter` line `found` that does not read as a
/// parameter.
pub fn bad_libretro(found: impl fmt::Display) -> String {
    format!(
        "found {found}, needs #pragma parameter ID \"LABEL\" DEFAULT MIN MAX, with an optional STEP"
    )
}

/// A shader file's `#pragma parameter` line `found` whose ID vtium does not
/// read.
pub fn bad_libretro_id(found: impl fmt::Display) -> String {
    format!("found {found}, needs an ID of letters, digits and _")
}

/// A shader file's `#pragma parameter` line `found` whose numbers vtium does
/// not read.
pub fn bad_libretro_numbers(found: impl fmt::Display) -> String {
    format!(
        "found {found}, needs DEFAULT, MIN and MAX, each a number with at most four digits after the point"
    )
}

/// A shader file's `#pragma parameter` line `found` whose step vtium does not
/// read.
pub fn bad_libretro_step(found: impl fmt::Display) -> String {
    format!("found {found}, needs a STEP that is a number with at most four digits after the point")
}

/// A shader file's `#pragma parameter` line `found` whose minimum passes its
/// maximum.
pub fn libretro_min_past_max(found: impl fmt::Display) -> String {
    format!("found {found}, needs a MIN no larger than its MAX")
}

/// A shader file's `#pragma parameter` line `found` whose default is outside
/// `min` to `max`.
pub fn libretro_default_range(
    found: impl fmt::Display,
    min: impl fmt::Display,
    max: impl fmt::Display,
) -> String {
    format!("found {found}, needs a default from {min} to {max}")
}

/// A shader file whose header ends with no `#pragma vtium shader 1` line.
pub const NO_SHADER_LINE: &str =
    "found the header's end with no #pragma vtium shader 1, needs #pragma vtium shader 1 first";

/// A shader file whose header ends with no `#pragma vtium reach` line.
pub const NO_REACH_LINE: &str = "found the header's end with no #pragma vtium reach, needs a reach";

/// A shader file's `reach` line `found` that names the parameter `name`, which
/// a reach cannot read.
pub fn reach_names_choice(found: impl fmt::Display, name: impl fmt::Display) -> String {
    format!(
        "found reach {found}, needs parameters, width or height in a reach, and {name} is none of them"
    )
}

/// A shader file's `reach` line `found` that names the parameter `name`, which
/// is not a number or an integer.
pub fn reach_names_other(found: impl fmt::Display, name: impl fmt::Display) -> String {
    format!(
        "found reach {found}, needs number and integer parameters in a reach, and {name} is neither"
    )
}

/// A shader file whose header ends with no `#pragma vtium reads` line.
pub const NO_READS_LINE: &str =
    "found the header's end with no #pragma vtium reads, needs the reads";

/// A shader file's `what` line after its first line of code.
pub fn pragma_after_code(what: impl fmt::Display) -> String {
    format!(
        "found {what} after the first line of code, needs every #pragma vtium and #pragma parameter line in the header"
    )
}

/// A shader file's for loop bounded by `bound`, which is not a constant.
pub fn loop_unbounded(bound: impl fmt::Display) -> String {
    format!("found a for loop bounded by {bound}, needs a constant bound")
}

/// A shader file's do loop.
pub const DO_LOOP: &str = "found a do loop, needs a for loop with a constant bound";

/// A shader file's while loop.
pub const WHILE_LOOP: &str = "found a while loop, needs a for loop with a constant bound";

/// What a shader file calls more times than it declares, in [`too_many_reads`].
pub const CALLS_IN_AND_SMOOTH: &str = "calls to SPATIAL_IN and SPATIAL_SMOOTH";

/// What a shader file calls more times than it declares, in [`too_many_reads`].
pub const CALLS_IN: &str = "calls to SPATIAL_IN";

/// A shader file that makes `calls` `what`, more than its declared `reads`.
pub fn too_many_reads(
    calls: impl fmt::Display,
    what: impl fmt::Display,
    reads: impl fmt::Display,
) -> String {
    format!("found {calls} {what}, needs at most the declared reads, {reads}")
}

/// A shader file with no `apply` function.
pub const NO_APPLY: &str = "found no vec4 apply(vec2 at), needs one";

/// What a for loop's bound is when its loop has no condition, in
/// [`loop_unbounded`].
pub const NO_CONDITION: &str = "no condition";

/// A spatial filter's name `found`, which is not the name of a shader file.
pub fn bad_shader_name(found: impl fmt::Display) -> String {
    format!("found {found}, needs the name of a shader file: lowercase letters, digits and -")
}

/// Where vtium looks for a shader file when no folder is set, in
/// [`no_shader_file`].
pub const NO_FOLDER: &str = "no folder";

/// A shader that is in none of the folders `within` names, neither in
/// vtium's dialect, the file `vtshader`, nor in Ghostty's, the file
/// `glsl`.
pub fn no_shader_file(
    vtshader: impl fmt::Display,
    glsl: impl fmt::Display,
    within: impl fmt::Display,
) -> String {
    format!("There is no shader file {vtshader} or {glsl} in {within}.")
}

/// Why vtium treats a shader file as missing: `why`.
pub fn missing_because(why: impl fmt::Display) -> String {
    format!("vtium treats the file as missing, because {why}")
}

/// Why vtium treats a shader file as missing: it is larger than `kib` KiB,
/// `shader_file_max` bytes.
pub fn shader_too_large(kib: impl fmt::Display, shader_file_max: impl fmt::Display) -> String {
    format!(
        "the file is larger than {kib} KiB ({shader_file_max} bytes), the most that a shader file can hold."
    )
}

/// Why vtium treats a shader file as missing: the system's error `kind`.
pub fn cannot_read_it(kind: impl fmt::Display) -> String {
    format!("vtium cannot read the file: {kind}.")
}

/// A line of a shader file that is not UTF-8 text.
pub const LINE_NOT_UTF8: &str = "found bytes that are not UTF-8 text, needs a line of text";

/// A line of a shader file that holds a control character other than tab.
pub const LINE_CONTROL: &str = "found a control character, needs a line with none but tab";
