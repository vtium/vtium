//! The words of the rule checker: each rule's reason, and each finding,
//! which `vtium check-config` prints and vtium logs once for each display
//! it draws on, a warning as a warning and a note as information.
//!
//! References:
//! - ADR-1301 D8: the rule checker and its findings.
//! - ADR-1514 D1: the words of a module folder live in its own words.rs.

/// The reason of the rule on a font set's fonts that do not fit its
/// character cell.
pub const REASON_CELL_FIT: &str = "A font whose characters are larger than the character cell gives nothing, so the font set draws without it.";

/// The reason of the rule on a font set where the font helper cannot
/// start.
pub const REASON_NO_HELPER: &str = "Only the font helper reads a font set's fonts, so without it the built-in font draws every character, one glyph for each character with no shaping.";

/// The reason of the rule on color glyphs on a black and white or gray
/// display.
pub const REASON_COLOR_FALLBACK: &str = "A black and white or gray display cannot show color glyphs, and only the built-in font's character can stand in for one, where the built-in font holds it.";

/// The reason of the rule on a character cell that leaves too few
/// characters on a display.
pub const REASON_SMALL_GRID: &str = "Most programs expect at least 80 columns and 25 rows, and a display too small for them in the smallest character cell can still hold 40 columns and 30 rows.";

/// The reason of the rule on a font size the look's fonts cannot supply.
pub const REASON_FONT_SIZE: &str = "A bitmap font has only the sizes its file holds, so vtium draws its nearest size in a character cell of the size asked for.";

/// A font set's stated character cell is smaller than the built-in font's
/// smallest, 8x8.
pub fn font_set_cell_below_builtin(name: &str, width: u32, height: u32) -> String {
    format!(
        "font set {name}: its {width}x{height} character cell is smaller than the built-in font's 8x8, so the built-in font is cut to fit until the font set's characters are ready"
    )
}

/// A built-in source on line `n` of a font set, `source={value}`, whose
/// own cell does not fit the font set's character cell.
pub fn font_set_source_does_not_fit(
    name: &str,
    n: usize,
    value: &str,
    own_width: u32,
    own_height: u32,
    width: u32,
    height: u32,
) -> String {
    format!(
        "font set {name}: line {n}: the characters of source={value} ({own_width}x{own_height}) do not fit the {width}x{height} character cell, so vtium does not use that source"
    )
}

/// The top level's font set, which the font helper cannot start to draw.
pub fn font_set_no_helper(set: &str) -> String {
    format!(
        "font set {set}: vtium cannot start the font helper, so the built-in font draws in its place, one glyph for each character with no shaping"
    )
}

/// A look's font set, which the font helper cannot start to draw.
pub fn look_no_helper(look: &str, set: &str) -> String {
    format!(
        "Look {look} uses the font set {set}, and vtium cannot start the font helper, so the built-in font draws in its place, one glyph for each character with no shaping"
    )
}

/// The display a finding is about, by its connector's name.
pub fn display_named(name: &str) -> String {
    format!("display {name}")
}

/// The displays a finding is about where `display-depth` states the
/// depth of every display.
pub const DISPLAYS_DEPTH_SETS: &str = "every display, as display-depth sets";

/// Every emoji of the emoji layer `layer` is left without a stand-in,
/// since the built-in font does not draw exactly in the character cell.
pub fn every_emoji(layer: &str) -> String {
    format!(
        "every emoji of the layer {layer}, since the built-in font cannot draw exactly in this character cell"
    )
}

/// The emoji of the layer `layer` that the built-in font lacks, where the
/// layer names no characters and holds whatever its font holds.
pub fn emoji_outside_builtin(layer: &str) -> String {
    format!("the emoji of the layer {layer} that the built-in font lacks")
}

/// The emoji of the layer `layer` that the built-in font lacks, named as
/// `ranges` of characters.
pub fn emoji_named(layer: &str, ranges: &str) -> String {
    format!("{ranges} of the layer {layer}")
}

/// The count of ranges of characters a note leaves unnamed, after the
/// ranges it names.
pub fn ranges_more(rest: usize) -> String {
    format!(" and {rest} more ranges")
}

/// Color emoji on a black and white display, `on`, with the characters
/// `left` that no bitmap glyph stands in for.
pub fn color_on_one_bit(set: &str, on: &str, left: &str) -> String {
    format!(
        "font set {set} on {on}: the display shows only black and white, and the built-in font has no character to stand in for {left}, so those emoji draw as solid shapes in the text color"
    )
}

/// Color emoji on a gray display, `on`, with the characters `left` that
/// no bitmap glyph stands in for.
pub fn color_on_gray(set: &str, on: &str, left: &str) -> String {
    format!(
        "font set {set} on {on}: the display shows only shades of gray, and the built-in font has no character to stand in for {left}, so those emoji draw in color for the display to turn gray"
    )
}

/// A character cell `cell` that leaves `held` characters on the display
/// `on` of `size` pixels, fewer than 80 by 25.
pub fn grid_below(on: &str, cell: (u32, u32), held: (u32, u32), size: (u32, u32)) -> String {
    let ((cw, ch), (cols, rows), (w, h)) = (cell, held, size);
    format!(
        "{on}: the {cw}x{ch} character cell leaves {cols} columns and {rows} rows on its {w}x{h} pixels, fewer than the 80 columns and 25 rows most programs expect"
    )
}

/// A character cell `cell` that leaves `held` characters on the display
/// `on` of `size` pixels, a display at the 320x240 floor, fewer than 40
/// by 30.
pub fn grid_below_floor(on: &str, cell: (u32, u32), held: (u32, u32), size: (u32, u32)) -> String {
    let ((cw, ch), (cols, rows), (w, h)) = (cell, held, size);
    format!(
        "{on}: the {cw}x{ch} character cell leaves {cols} columns and {rows} rows on its {w}x{h} pixels, fewer than the 40 columns and 30 rows the built-in font's 8x8 character cell holds there"
    )
}

/// The height of the fonts' nearest size, in pixels.
pub fn nearest_height(height: u32) -> String {
    format!("the nearest size they have is {height} pixels high")
}

/// The fonts have no size as small as the one asked for.
pub const NO_SIZE_THAT_SMALL: &str = "they have no size that small";

/// The top level's `font-size`, which the fonts of its font set `set`
/// cannot supply; `nearest` says what they have.
pub fn size_not_supplied(set: &str, points: u32, pixels: u32, nearest: &str) -> String {
    format!(
        "font-size {points} is {pixels} pixels high, and the fonts of the font set {set} have no size of that height: {nearest}. vtium draws that size anyway, in a character cell {pixels} pixels high"
    )
}

/// A look's `font-size`, which the fonts of its font set `set` cannot
/// supply; `nearest` says what they have.
pub fn look_size_not_supplied(
    look: &str,
    set: &str,
    points: u32,
    pixels: u32,
    nearest: &str,
) -> String {
    format!(
        "Look {look} asks for font-size {points}, {pixels} pixels high, and the fonts of its font set {set} have no size of that height: {nearest}. vtium draws that size anyway, in a character cell {pixels} pixels high"
    )
}
