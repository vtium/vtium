//! The rule checker: one table of rules about a look, the font set it
//! draws and the display it draws on, and the findings each rule gives.
//!
//! Some combinations draw badly: a font set whose emoji have no black and
//! white form on a display that shows only black and white, a character
//! cell too large for the display, a size the fonts have no strike for.
//! vtium draws every one of them anyway, and the checker says what will
//! draw badly and why. A finding never refuses a font set.
//!
//! Each place that checks gathers what it knows into [`Facts`] and calls
//! [`check`], so the same facts give the same findings everywhere:
//! `vtium check-config` prints them, and vtium logs each one once for each
//! display it draws on. A place passes only the facts it has. check-config
//! reads no display, so it gives a display only where `display-depth`
//! states one for every display, and the rules that need a display's size
//! say nothing there.
//!
//! The functions here read no file and open no device. The caller reads
//! the font set and resolves its layers' roles; the table reads the font
//! set's text with its layers in place, and asks vtium-font only which
//! characters the built-in font holds.
//!
//! References:
//! - ADR-1301 D8: the rule checker, its table, its severities, and that a combination never refuses a font set.
//! - ADR-1205 D7: a look whose `font-size` its fonts cannot supply draws anyway, and `vtium check-config` warns.
//! - ADR-1200 D17: the 320x240 floor, where the built-in font's 8x8 cell gives 40x30 characters.
//! - ADR-1204 D5 and D6: layers, their roles and the splice that puts them in place.

use core::fmt::Write as _;

use vtium_font::set::{layer, own};
use vtium_font::{Cell, Face as _};

pub mod words;

/// How much a finding matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// Worth knowing; vtium draws as well as the display allows.
    Note,
    /// Something draws worse than the person likely expects.
    Warning,
}

/// One rule of the table: its id, which the tests and the record name it
/// by, its severity, and the reason the combination draws badly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: &'static str,
    pub severity: Severity,
    pub reason: &'static str,
}

/// A font set's fonts do not fit the character cell it states.
pub const CELL_FIT: Rule = Rule {
    id: "cell-fit",
    severity: Severity::Warning,
    reason: words::REASON_CELL_FIT,
};

/// A font set that only the font helper can draw, where the font helper
/// cannot start.
pub const NO_HELPER: Rule = Rule {
    id: "no-helper",
    severity: Severity::Warning,
    reason: words::REASON_NO_HELPER,
};

/// Color glyphs on a 1-bit or gray display with no bitmap glyph to stand
/// in for them.
pub const COLOR_FALLBACK: Rule = Rule {
    id: "color-fallback",
    severity: Severity::Note,
    reason: words::REASON_COLOR_FALLBACK,
};

/// A character cell that leaves fewer than 80x25 characters, or fewer
/// than 40x30 on a display at the 320x240 floor.
pub const SMALL_GRID: Rule = Rule {
    id: "small-grid",
    severity: Severity::Note,
    reason: words::REASON_SMALL_GRID,
};

/// A `font-size` the look's fonts cannot supply.
pub const FONT_SIZE: Rule = Rule {
    id: "font-size",
    severity: Severity::Warning,
    reason: words::REASON_FONT_SIZE,
};

/// What one rule found, in the words a person reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule: Rule,
    pub text: String,
}

/// A display's depth, as `display-depth` or the display itself gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    /// Colors drawn as they are.
    Color,
    /// A gray panel, which turns the colors it is sent to its shades.
    Gray,
    /// Black and white: each pixel lit or dark.
    One,
}

/// The display a look draws on, as far as the place that checks knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Display<'a> {
    /// The display's connector name, such as `DP-1`; `None` for every
    /// display, as `display-depth` states for them all.
    pub name: Option<&'a str>,
    pub depth: Depth,
    /// Its size in pixels, width by height, as its mode states it; `None`
    /// where the place that checks reads no display.
    pub size: Option<(u32, u32)>,
    /// It is turned on its side, so the text's rows run along its width.
    pub turned: bool,
}

/// The font set a look draws, as its file and its layers give it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frit<'a> {
    /// Its name, as `font-name` names it.
    pub name: &'a str,
    /// Its text with each layer put in place ([`layer::expand`]), so a
    /// line of its own keeps its number through [`layer::lines`].
    pub text: &'a str,
    /// The cell its `cell=` line states, width by height, as the caller
    /// read and checked it; `None` when it states none.
    pub cell: Option<(u32, u32)>,
    /// The name of its layer whose role is emoji, the one layer of color
    /// glyphs it can hold; `None` when it has none.
    pub emoji: Option<&'a str>,
}

/// What the look's fonts supply at the size `font-size` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Supplied {
    /// They draw at any size, as an outline font does, or the place that
    /// checks cannot tell.
    Any,
    /// They draw this many pixels high there: a bitmap font's strike.
    Height(u32),
    /// They have no size that small.
    Nothing,
}

/// The size a look asks for with `font-size`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub points: u32,
    /// The points at the display's density, in pixels.
    pub pixels: u32,
    pub supplied: Supplied,
}

/// Everything a place knows when it checks one look on one display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts<'a> {
    /// The look's name; `None` for the top level's own font.
    pub look: Option<&'a str>,
    /// The font set it draws; `None` for the built-in font or a console
    /// font, which need no font helper.
    pub frit: Option<Frit<'a>>,
    /// The font helper can start.
    pub helper: bool,
    pub display: Option<Display<'a>>,
    /// The character cell drawn on that display, width by height; `None`
    /// where the place that checks cannot tell.
    pub cell: Option<(u32, u32)>,
    /// The size `font-size` asks for; `None` when it asks for none.
    pub size: Option<Size>,
}

/// The findings of every rule of the table on `facts`, in the table's
/// order: [`CELL_FIT`], [`NO_HELPER`], [`COLOR_FALLBACK`], [`SMALL_GRID`]
/// and [`FONT_SIZE`]. The two rules on subpixel glyphs join the table when
/// vtium draws subpixel glyphs.
pub fn check(facts: &Facts<'_>) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut found = |rule: Rule, texts: Vec<String>| {
        out.extend(texts.into_iter().map(|text| Finding { rule, text }));
    };
    found(CELL_FIT, facts.frit.map(cell_fit).unwrap_or_default());
    found(NO_HELPER, no_helper(facts).into_iter().collect());
    found(COLOR_FALLBACK, color_fallback(facts).into_iter().collect());
    found(SMALL_GRID, small_grid(facts).into_iter().collect());
    found(FONT_SIZE, font_size(facts).into_iter().collect());
    out
}

/// The own cell of each built-in source a `source=` line can name, the
/// smallest cell it draws in: `builtin:unscii-8`'s 8x8, the 8x16 of
/// `builtin:unifont`, the spelling of font sets written before Unifont
/// left the binary, and the built-in font's 8x8, its smallest strike,
/// since it draws the strike that fits the cell.
fn builtin_cell(value: &str) -> Option<(u32, u32)> {
    match value.strip_prefix("builtin:")? {
        "unscii-8" => Some((8, 8)),
        "unifont" => Some((8, 16)),
        name if name == own::SET_NAME => Some((8, 8)),
        _ => None,
    }
}

/// [`CELL_FIT`]: a stated cell smaller than the built-in font's 8x8
/// strike, which the built-in font is cut to until the font set's glyphs
/// are ready, and each built-in source of the font set's own lines whose
/// own cell does not fit it, which gives nothing. Whether a font file's
/// glyphs fit is the font helper's to tell.
fn cell_fit(frit: Frit<'_>) -> Vec<String> {
    let Some((width, height)) = frit.cell else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if width < 8 || height < 8 {
        out.push(words::font_set_cell_below_builtin(frit.name, width, height));
    }
    for (line, from) in frit.text.split('\n').zip(layer::lines(frit.text)) {
        let layer::Line::Set(n) = from else {
            continue;
        };
        let body = line.split('#').next().unwrap_or_default();
        let Some((key, value)) = body.split_once('=') else {
            continue;
        };
        let value = value.trim();
        if key.trim() != "source" {
            continue;
        }
        let Some(own) = builtin_cell(value) else {
            continue;
        };
        if own.0 > width || own.1 > height {
            out.push(words::font_set_source_does_not_fit(
                frit.name, n, value, own.0, own.1, width, height,
            ));
        }
    }
    out
}

/// [`NO_HELPER`]: a font set where the font helper cannot start.
fn no_helper(facts: &Facts<'_>) -> Option<String> {
    let frit = facts.frit.filter(|_| !facts.helper)?;
    Some(match facts.look {
        Some(look) => words::look_no_helper(look, frit.name),
        None => words::font_set_no_helper(frit.name),
    })
}

/// The most ranges of characters a [`COLOR_FALLBACK`] note names; it
/// counts the rest.
const NAMED_MAX: usize = 8;

/// [`COLOR_FALLBACK`]: on a 1-bit or gray display, the emoji of the font
/// set's emoji layer that no bitmap glyph stands in for. The built-in
/// font's glyph of the same character stands in for a color glyph where
/// its list holds the character and it draws exactly in the cell, so the
/// note names the layer's characters outside that list, or all of them
/// where the built-in font does not draw exactly in the cell.
fn color_fallback(facts: &Facts<'_>) -> Option<String> {
    let display = facts.display.filter(|d| d.depth != Depth::Color)?;
    let frit = facts.frit?;
    let layer = frit.emoji?;
    let one_bit = display.depth == Depth::One;
    let exact = facts.cell.is_none_or(|(width, height)| {
        let cell = Cell { width, height };
        own::face(cell).is_some_and(|f| f.cell() == cell)
    });
    let covers = layer_covers(frit.text, layer);
    let left = if !exact {
        words::every_emoji(layer)
    } else if covers.is_empty() {
        words::emoji_outside_builtin(layer)
    } else {
        let missing = missing_ranges(&covers);
        if missing.is_empty() {
            return None;
        }
        words::emoji_named(layer, &named(&missing))
    };
    let on = display.name.map_or_else(
        || words::DISPLAYS_DEPTH_SETS.to_owned(),
        words::display_named,
    );
    Some(match one_bit {
        true => words::color_on_one_bit(frit.name, &on, &left),
        false => words::color_on_gray(frit.name, &on, &left),
    })
}

/// The last code point Unicode has, U+10FFFF.
const LAST_CHARACTER: u32 = 0x10_ffff;

/// The ranges of characters the `cover=` lines of the layer `name` name
/// in `text`, a font set's text with its layers in place; none when the
/// layer has no `cover=` line, and so holds whatever its font holds.
fn layer_covers(text: &str, name: &str) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for (line, from) in text.split('\n').zip(layer::lines(text)) {
        let layer::Line::Layer { name: of, .. } = from else {
            continue;
        };
        if of != name {
            continue;
        }
        let body = line.split('#').next().unwrap_or_default();
        if let Some(("cover", value)) = body.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
            out.extend(cover(value));
        }
    }
    out
}

/// A `cover=` value's ranges where they can be read without the font
/// helper: `ascii`, `latin-1`, `U+XXXX` or `U+XXXX-U+YYYY`. A named CJK
/// set gives none. A code point is read as the font helper reads it, with
/// four to six hexadecimal digits and at most U+10FFFF, and a value the
/// font helper refuses gives none, so a range never reaches past the last
/// character.
fn cover(value: &str) -> Vec<(u32, u32)> {
    const ASCII: (u32, u32) = (0x20, 0x7e);
    let point = |s: &str| {
        let hex = s.strip_prefix("U+")?;
        if !(4..=6).contains(&hex.len()) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(hex, 16)
            .ok()
            .filter(|&c| c <= LAST_CHARACTER)
    };
    match value {
        "ascii" => vec![ASCII],
        "latin-1" => vec![ASCII, (0xa0, 0xff)],
        _ => match value.split_once('-') {
            Some((a, b)) => point(a)
                .zip(point(b))
                .filter(|(a, b)| a <= b)
                .into_iter()
                .collect(),
            None => point(value).map(|c| (c, c)).into_iter().collect(),
        },
    }
}

/// The characters of `covers` the built-in font's list does not hold, as
/// ranges in order.
fn missing_ranges(covers: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut covers = covers.to_vec();
    covers.sort_unstable();
    let mut out: Vec<(u32, u32)> = Vec::new();
    // the first character no earlier range reaches, so ranges that
    // overlap visit each character once
    let mut next = 0u32;
    for (first, last) in covers {
        for c in first.max(next)..=last {
            if char::from_u32(c).is_none_or(own::holds) {
                continue;
            }
            match out.last_mut() {
                Some((_, end)) if end.checked_add(1) == Some(c) => *end = c,
                _ => out.push((c, c)),
            }
        }
        next = next.max(last.saturating_add(1));
    }
    out
}

/// `ranges` written as `U+XXXX` or `U+XXXX-U+YYYY`, at most [`NAMED_MAX`]
/// of them, with a count of the rest.
fn named(ranges: &[(u32, u32)]) -> String {
    let mut s = String::new();
    for (i, &(first, last)) in ranges.iter().take(NAMED_MAX).enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        let _ = match first == last {
            true => write!(s, "U+{first:04X}"),
            false => write!(s, "U+{first:04X}-U+{last:04X}"),
        };
    }
    let rest = ranges.len().saturating_sub(NAMED_MAX);
    if rest > 0 {
        s.push_str(&words::ranges_more(rest));
    }
    s
}

/// The characters most programs expect a display to hold, columns by
/// rows.
const GRID: (u32, u32) = (80, 25);

/// The characters a display at the 320x240 floor holds in the built-in
/// font's smallest cell, 8x8.
const FLOOR_GRID: (u32, u32) = (40, 30);

/// The built-in font's smallest cell's side, which decides whether a
/// display could hold a grid at all.
const SMALLEST_SIDE: u32 = 8;

/// [`SMALL_GRID`]: a cell that leaves the display fewer characters than
/// [`GRID`], or than [`FLOOR_GRID`] on a display too small for [`GRID`]
/// in the smallest cell. A display too small for either in the smallest
/// cell gets no note, since no cell would do better.
fn small_grid(facts: &Facts<'_>) -> Option<String> {
    let display = facts.display?;
    let size = display.size?;
    let cell = facts.cell?;
    let fit = crate::fit::Fit::of(size, cell, display.turned);
    let (across, along) = match display.turned {
        true => (size.1, size.0),
        false => size,
    };
    let reaches = |(cols, rows): (u32, u32)| {
        across.checked_div(SMALLEST_SIDE).is_some_and(|c| c >= cols)
            && along.checked_div(SMALLEST_SIDE).is_some_and(|r| r >= rows)
    };
    let want = [GRID, FLOOR_GRID].into_iter().find(|g| reaches(*g))?;
    let held = (fit.columns.cells, fit.rows.cells);
    if held.0 >= want.0 && held.1 >= want.1 {
        return None;
    }
    let on = display.name.map_or_else(
        || words::DISPLAYS_DEPTH_SETS.to_owned(),
        words::display_named,
    );
    Some(match want == GRID {
        true => words::grid_below(&on, cell, held, size),
        false => words::grid_below_floor(&on, cell, held, size),
    })
}

/// [`FONT_SIZE`]: a `font-size` whose height the look's fonts have no size
/// for.
fn font_size(facts: &Facts<'_>) -> Option<String> {
    let size = facts.size?;
    let frit = facts.frit.map_or(own::SET_NAME, |f| f.name);
    let nearest = match size.supplied {
        Supplied::Any => return None,
        Supplied::Height(h) if h == size.pixels => return None,
        Supplied::Height(h) => words::nearest_height(h),
        Supplied::Nothing => words::NO_SIZE_THAT_SMALL.to_owned(),
    };
    Some(match facts.look {
        Some(look) => words::look_size_not_supplied(look, frit, size.points, size.pixels, &nearest),
        None => words::size_not_supplied(frit, size.points, size.pixels, &nearest),
    })
}

#[cfg(test)]
mod tests;
