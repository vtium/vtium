//! Words of `font`: the log lines, errors and texts that its
//! files show a person.

use std::fmt;

/// An error that `frit_text` gives.
pub const FILE_MISSING: &str = "the file is missing.";

/// An error that `trusted_text` gives.
pub fn file_longer_than_bytes(file_max: impl fmt::Display) -> String {
    format!("the file is longer than {file_max} bytes.")
}

/// An error that `trusted_text` gives.
pub const FILE_UTF_TEXT: &str = "the file is not UTF-8 text.";

/// Text that `layer_ignored` shows or passes on.
pub fn font_set_line_layer(
    name: impl fmt::Display,
    line: impl fmt::Display,
    layer: impl fmt::Display,
    quoted: impl fmt::Display,
    why: impl fmt::Display,
) -> String {
    format!(
        "font set {name}: line {line} of the layer {layer} in {quoted}: {why} vtium ignores this line and reads the rest of the font set."
    )
}

/// Text that `layer_note` shows or passes on.
pub fn font_set_line_layer_2(
    name: impl fmt::Display,
    n: impl fmt::Display,
    layer: impl fmt::Display,
    name_rule: impl fmt::Display,
) -> String {
    format!(
        "font set {name}: line {n}: layer={layer} does not name a layer. {name_rule} vtium draws the font set without it."
    )
}

/// Text that `layer_note` shows or passes on.
pub fn font_set_line_layer_3(
    name: impl fmt::Display,
    n: impl fmt::Display,
    layer: impl fmt::Display,
    file: impl fmt::Display,
) -> String {
    format!(
        "font set {name}: line {n}: the layer {layer} is missing, because there is no file {file}. vtium draws the font set without that layer."
    )
}

/// Text that `layer_note` shows or passes on.
pub fn font_set_line_does(
    name: impl fmt::Display,
    n: impl fmt::Display,
    layer: impl fmt::Display,
    file: impl fmt::Display,
    why: impl fmt::Display,
) -> String {
    format!(
        "font set {name}: line {n}: vtium does not read the layer {layer} from {file}, because {why} vtium draws the font set without that layer."
    )
}

/// Text that `layer_note` shows or passes on.
pub fn font_set_line_layer_4(
    name: impl fmt::Display,
    n: impl fmt::Display,
    layer: impl fmt::Display,
    file: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!(
        "font set {name}: line {n}: the layer {layer} in {file} has an error: {e}. vtium draws the font set without that layer."
    )
}

/// Text that `layer_note` shows or passes on.
pub fn font_set_line_layer_5(
    name: impl fmt::Display,
    n: impl fmt::Display,
    layer: impl fmt::Display,
    first: impl fmt::Display,
) -> String {
    format!(
        "font set {name}: line {n}: the layer {layer} is already on line {first}, so vtium leaves this line out."
    )
}

/// Text that `layer_note` shows or passes on.
pub fn font_set_line_layer_6(
    name: impl fmt::Display,
    n: impl fmt::Display,
    layer: impl fmt::Display,
    role: impl fmt::Display,
    by: impl fmt::Display,
    at: impl fmt::Display,
) -> String {
    format!(
        "font set {name}: line {n}: the layer {layer} is a second {role} layer, after {by} on line {at}. A font set holds one {role} layer, so vtium draws the font set without {layer}."
    )
}

/// Text that `layer_note` shows or passes on.
pub fn font_set_line_layer_7(
    name: impl fmt::Display,
    n: impl fmt::Display,
    layer: impl fmt::Display,
    count: impl fmt::Display,
    set_sources_max: impl fmt::Display,
) -> String {
    format!(
        "font set {name}: line {n}: the layer {layer} would give the font set {count} sources, and a font set holds {set_sources_max} at most. vtium draws the font set without that layer."
    )
}

/// Text that `layer_note` shows or passes on.
pub fn font_set_line_layer_8(
    name: impl fmt::Display,
    n: impl fmt::Display,
    layer: impl fmt::Display,
    set_bytes_max: impl fmt::Display,
) -> String {
    format!(
        "font set {name}: line {n}: the layer {layer} would make the font set larger than {set_bytes_max} bytes. vtium draws the font set without that layer."
    )
}

/// Text that `layer_note` shows or passes on.
pub fn font_set_line_font(
    name: impl fmt::Display,
    n: impl fmt::Display,
    layers_max: impl fmt::Display,
    layer: impl fmt::Display,
) -> String {
    format!(
        "font set {name}: line {n}: the font set has more than {layers_max} layer= lines, so vtium does not read the layer {layer}."
    )
}

/// Text that `unread` shows or passes on.
pub const FILE_REGULAR_FILE: &str = "the file is not a regular file.";

/// Text that `unread` shows or passes on.
pub fn reading_failed(std: impl fmt::Display) -> String {
    format!("reading it failed ({std}).")
}

/// Text that `unread` shows or passes on.
pub const FILE_CANNOT_READ: &str = "the file cannot be read.";

/// Text that `refusal` shows or passes on.
pub fn does_read_font_set(
    name: impl fmt::Display,
    quoted: impl fmt::Display,
    reason: impl fmt::Display,
) -> String {
    format!("vtium does not read the font set {name} from {quoted}, because {reason}")
}

/// An error that `frit_line` gives.
pub fn line_appears_twice(n: impl fmt::Display, key: impl fmt::Display) -> String {
    format!("line {n}: {key}= appears twice")
}

/// An error that `frit_cell` gives.
pub fn line_cell_widthxheight_pixels(
    n: impl fmt::Display,
    value: impl fmt::Display,
    frit_cell_min: impl fmt::Display,
    frit_cell_max: impl fmt::Display,
) -> String {
    format!(
        "line {n}: cell={value} is not WIDTHxHEIGHT in pixels, each from {frit_cell_min} to {frit_cell_max}"
    )
}

/// An error that `frit_size` gives.
pub fn line_size_size_points(
    n: impl fmt::Display,
    value: impl fmt::Display,
    frit_size_min: impl fmt::Display,
    frit_size_max: impl fmt::Display,
) -> String {
    format!(
        "line {n}: size={value} is not a size in points from {frit_size_min} to {frit_size_max}"
    )
}

/// An error that `frit_line_spacing` gives.
pub fn line_line_spacing_whole(
    n: impl fmt::Display,
    value: impl fmt::Display,
    line_spacing_max: impl fmt::Display,
) -> String {
    format!("line {n}: line-spacing={value} is not a whole percentage from 0 to {line_spacing_max}")
}

/// Text that `frit_warnings` shows or passes on.
pub fn font_set_uses_built(name: impl fmt::Display, why: impl fmt::Display) -> String {
    format!("font set {name}: {why}, so vtium uses its built-in font")
}

/// Text that `frit_warnings` shows or passes on.
pub fn font_set_x_character(
    name: impl fmt::Display,
    width: impl fmt::Display,
    height: impl fmt::Display,
) -> String {
    format!(
        "font set {name}: its {width}x{height} character cell is smaller than the built-in font's 8x8, so the built-in font is cut to fit until the font set's characters are ready"
    )
}

/// Text that `frit_warnings` shows or passes on.
pub fn font_set_line_characters(
    name: impl fmt::Display,
    n: impl fmt::Display,
    trim: impl fmt::Display,
    own: impl fmt::Display,
    own2: impl fmt::Display,
    width: impl fmt::Display,
    height: impl fmt::Display,
) -> String {
    format!(
        "font set {name}: line {n}: the characters of source={trim} ({own}x{own2}) do not fit the {width}x{height} character cell, so vtium does not use that source"
    )
}

/// An error that `by_name` gives.
pub const THERE_FONT_SET_NAME: &str = "there is no font set of that name";

/// An error that `one_source` gives.
pub const FONT_SET_WOULD_MAKE: &str =
    "the font set vtium would make for this path would name another file";

/// An error that `qualifying` gives.
pub const FONTS_PATH_MUST_ABSOLUTE: &str = "a font's path must be absolute and plain: no `.`, `..` or empty component, no `/` at its end, no control character, no `#`, and no space at either end";

/// An error that `qualifying` gives.
pub const FILE_FOLDER_SEARCHES_FONTS: &str = "the file is not in a folder that vtium searches for fonts: those of font-paths, the package's font folder and kbd's console-font folders";

/// An error that `qualifying` gives.
pub fn font_active_because_does(batch_file: impl fmt::Display) -> String {
    format!("the font is not active, because {batch_file} does not list it")
}

/// An error that `qualifying` gives.
pub fn folder_fails_trust_rule(dir: impl fmt::Display, check: impl fmt::Display) -> String {
    format!("the folder {dir} fails the trust rule, because {check}")
}

/// Why no font of a look's chain that the font helper reads can draw: the
/// console cannot start the helper, for `why`.
pub fn no_font_helper(why: impl fmt::Display) -> String {
    format!("vtium cannot start the font helper, which reads every font file: {why}.")
}
