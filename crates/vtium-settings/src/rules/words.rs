//! The words of the rule checker: each rule's reason, and each finding,
//! which `vtium check-config` prints and vtium logs once for each display
//! it draws on, a warning as a warning and a note as information.
//!
//! References:
//! - ADR-1301 D8: the rule checker and its findings.
//! - ADR-1514 D1: the words of a module folder live in its own words.rs.

/// The reason of the rule on a font set's fonts that do not fit its
/// character cell.
pub const REASON_CELL_FIT: &str =
    "The font set draws without a font whose characters are larger than the character cell.";

/// The reason of the rule on a font set where the font helper cannot
/// start.
pub const REASON_NO_HELPER: &str = "Only the font helper reads the fonts of a font set. Without the font helper, the built-in font draws every character, one glyph for each character and with no shaping.";

/// The reason of the rule on color glyphs on a black and white or gray
/// display.
pub const REASON_COLOR_FALLBACK: &str = "A black and white or gray display cannot show color glyphs. In place of a color glyph, vtium can draw only the character of the built-in font, if the built-in font has one.";

/// The reason of the rule on a character cell that leaves too few
/// characters on a display.
pub const REASON_SMALL_GRID: &str = "Most programs expect at least 80 columns and 25 rows. A display that is too small for 80 columns and 25 rows in the smallest character cell can still hold 40 columns and 30 rows.";

/// The reason of the rule on a font size the look's fonts cannot supply.
pub const REASON_FONT_SIZE: &str = "A bitmap font has only the sizes that its file holds. vtium draws the nearest size in a character cell of the size that the configuration asks for.";

/// A font set's stated character cell is smaller than the built-in font's
/// smallest, 8x8.
pub fn font_set_cell_below_builtin(name: &str, width: u32, height: u32) -> String {
    format!(
        "font set {name}: the {width}x{height} character cell is smaller than the 8x8 character cell of the built-in font. vtium cuts the built-in font to fit until the characters of the font set are ready"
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
        "font set {name}: line {n}: vtium does not use source={value}, because its {own_width}x{own_height} characters do not fit the {width}x{height} character cell"
    )
}

/// The top level's font set, which the font helper cannot start to draw.
pub fn font_set_no_helper(set: &str) -> String {
    format!(
        "font set {set}: the built-in font draws in place of the font set, one glyph for each character and with no shaping. vtium cannot start the font helper"
    )
}

/// A look's font set, which the font helper cannot start to draw.
pub fn look_no_helper(look: &str, set: &str) -> String {
    format!(
        "Look {look}: the built-in font draws in place of the font set {set}, one glyph for each character and with no shaping. vtium cannot start the font helper"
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
        "any emoji of the layer {layer}, because the built-in font does not fit this character cell exactly"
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
        "font set {set} on {on}: some emoji draw as solid shapes in the text color. The display shows only black and white. The built-in font has no character in place of {left}"
    )
}

/// Color emoji on a gray display, `on`, with the characters `left` that
/// no bitmap glyph stands in for.
pub fn color_on_gray(set: &str, on: &str, left: &str) -> String {
    format!(
        "font set {set} on {on}: some emoji draw in color, and the display turns their colors to gray. The display shows only shades of gray. The built-in font has no character in place of {left}"
    )
}

/// A character cell `cell` that leaves `held` characters on the display
/// `on` of `size` pixels, fewer than 80 by 25.
pub fn grid_below(on: &str, cell: (u32, u32), held: (u32, u32), size: (u32, u32)) -> String {
    let ((cw, ch), (cols, rows), (w, h)) = (cell, held, size);
    format!(
        "{on}: the {cw}x{ch} character cell leaves {cols} columns and {rows} rows on {w}x{h} pixels. Most programs expect at least 80 columns and 25 rows"
    )
}

/// A character cell `cell` that leaves `held` characters on the display
/// `on` of `size` pixels, a display at the 320x240 floor, fewer than 40
/// by 30.
pub fn grid_below_floor(on: &str, cell: (u32, u32), held: (u32, u32), size: (u32, u32)) -> String {
    let ((cw, ch), (cols, rows), (w, h)) = (cell, held, size);
    format!(
        "{on}: the {cw}x{ch} character cell leaves {cols} columns and {rows} rows on {w}x{h} pixels. The 8x8 character cell of the built-in font leaves 40 columns and 30 rows there"
    )
}

/// The height of the fonts' nearest size, in pixels.
pub fn nearest_height(height: u32) -> String {
    format!("the nearest size is {height} pixels high")
}

/// The fonts have no size as small as the one asked for.
pub const NO_SIZE_THAT_SMALL: &str = "no size of these fonts is that small";

/// The top level's `font-size`, which the fonts of its font set `set`
/// cannot supply; `nearest` says what they have.
pub fn size_not_supplied(set: &str, points: u32, pixels: u32, nearest: &str) -> String {
    format!(
        "font-size {points} asks for {pixels} pixels. The fonts of the font set {set} have no size of that height: {nearest}. vtium still draws in a character cell {pixels} pixels high"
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
        "Look {look} asks for font-size {points}, {pixels} pixels high. The fonts of its font set {set} have no size of that height: {nearest}. vtium still draws in a character cell {pixels} pixels high"
    )
}
