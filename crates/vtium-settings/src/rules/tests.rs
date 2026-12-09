//! One test for each rule of the table, and the table's own shape.

use vtium_font::set::layer;

use super::*;

/// A noto-emoji-small layer, cut to the smileys and a letter the built-in
/// font holds.
const EMOJI_LAYER: &str =
    "role=emoji\nsource=font:Noto Color Emoji\ncover=U+1F600-U+1F64F\ncover=U+0041\n";

/// The table, in the order [`check`] gives its findings.
const RULES: [Rule; 5] = [CELL_FIT, NO_HELPER, COLOR_FALLBACK, SMALL_GRID, FONT_SIZE];

/// The name of the emoji layer among `placed`, the layers [`layer::expand`]
/// put in place, as the caller of [`check`] names it in [`Frit::emoji`].
fn emoji_layer(placed: &[layer::Placed]) -> Option<&str> {
    placed
        .iter()
        .find(|p| p.role == layer::Role::Emoji)
        .map(|p| p.name.as_str())
}

/// `text` with its layers put in place from `layers`, by name, and the
/// name of its emoji layer.
fn spliced(text: &str, layers: &[(&str, &str)]) -> (String, Option<String>) {
    let mut read = |name: &str| -> Result<Option<String>, String> {
        Ok(layers
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| (*t).to_owned()))
    };
    let expanded = layer::expand(text, &mut read);
    let emoji = emoji_layer(&expanded.placed).map(str::to_owned);
    (expanded.text, emoji)
}

fn frit<'a>(text: &'a str, cell: Option<(u32, u32)>, emoji: Option<&'a str>) -> Frit<'a> {
    Frit {
        name: "f",
        text,
        cell,
        emoji,
    }
}

fn facts<'a>() -> Facts<'a> {
    Facts {
        look: None,
        frit: None,
        helper: true,
        display: None,
        cell: None,
        size: None,
    }
}

fn display<'a>(depth: Depth, size: Option<(u32, u32)>) -> Display<'a> {
    Display {
        name: Some("DP-1"),
        depth,
        size,
        turned: false,
    }
}

/// The texts of the findings of `rule` on `facts`.
fn found(facts: &Facts<'_>, rule: Rule) -> Vec<String> {
    check(facts)
        .into_iter()
        .filter(|f| f.rule == rule)
        .map(|f| f.text)
        .collect()
}

// The table holds each rule once, by a distinct id, in the order check
// gives its findings.
//
// References:
// - ADR-1301 D8: each rule has an id, its reason and a severity.
#[test]
fn the_table_names_each_rule_once() {
    let ids: Vec<&str> = RULES.iter().map(|r| r.id).collect();
    assert_eq!(
        ids,
        [
            "cell-fit",
            "no-helper",
            "color-fallback",
            "small-grid",
            "font-size"
        ]
    );
    assert!(RULES.iter().all(|r| !r.reason.is_empty()));
    let warnings: Vec<&str> = RULES
        .iter()
        .filter(|r| r.severity == Severity::Warning)
        .map(|r| r.id)
        .collect();
    assert_eq!(warnings, ["cell-fit", "no-helper", "font-size"]);
}

// A built-in source whose own cell does not fit the font set's cell gives
// nothing, and a cell under 8x8 cuts the built-in font. The line counted
// is the font set's own, past a layer put in place above it, and a
// layer's own source is not the font set's line.
//
// References:
// - ADR-1200 D17: the helper generates glyphs for the cell and never changes it.
#[test]
fn a_built_in_source_that_does_not_fit_the_cell_is_found() {
    let (text, _) = spliced(
        "cell=8x12\nlayer=more\nsource=builtin:unifont\n",
        &[("more", "role=symbols\nsource=builtin:unifont\n")],
    );
    let f = facts();
    let small = Facts {
        frit: Some(frit(&text, Some((8, 12)), None)),
        ..f
    };
    assert_eq!(
        found(&small, CELL_FIT),
        [words::font_set_source_does_not_fit(
            "f",
            3,
            "builtin:unifont",
            8,
            16,
            8,
            12
        )]
    );
    let tiny = Facts {
        frit: Some(frit(
            "cell=6x6\nsource=builtin:unscii-8\n",
            Some((6, 6)),
            None,
        )),
        ..f
    };
    assert_eq!(
        found(&tiny, CELL_FIT),
        [
            words::font_set_cell_below_builtin("f", 6, 6),
            words::font_set_source_does_not_fit("f", 2, "builtin:unscii-8", 8, 8, 6, 6),
        ]
    );
    // too narrow for the built-in font, each built-in source named on
    // its own line
    let narrow = Facts {
        frit: Some(frit(
            "source=outline:/f.ttf\nsource=builtin:unifont\nsource=builtin:unscii-8\ncell=6x12\n",
            Some((6, 12)),
            None,
        )),
        ..f
    };
    assert_eq!(
        found(&narrow, CELL_FIT),
        [
            words::font_set_cell_below_builtin("f", 6, 12),
            words::font_set_source_does_not_fit("f", 2, "builtin:unifont", 8, 16, 6, 12),
            words::font_set_source_does_not_fit("f", 3, "builtin:unscii-8", 8, 8, 6, 12),
        ]
    );
    let fine = Facts {
        frit: Some(frit("source=builtin:unifont\n", Some((10, 20)), None)),
        ..f
    };
    assert!(found(&fine, CELL_FIT).is_empty());
    let unstated = Facts {
        frit: Some(frit("source=builtin:unifont\n", None, None)),
        ..f
    };
    assert!(found(&unstated, CELL_FIT).is_empty());
}

// A font set where the font helper cannot start is found, worded for the
// look that uses it; the built-in font needs no font helper.
//
// References:
// - ADR-1301 D8: a font set with no helper to draw it is a warning.
#[test]
fn a_font_set_with_no_font_helper_is_found() {
    let f = facts();
    let without = Facts {
        frit: Some(frit("source=font:A\n", None, None)),
        helper: false,
        ..f
    };
    assert_eq!(found(&without, NO_HELPER), [words::font_set_no_helper("f")]);
    let look = Facts {
        look: Some("big"),
        ..without
    };
    assert_eq!(found(&look, NO_HELPER), [words::look_no_helper("big", "f")]);
    assert!(
        found(
            &Facts {
                helper: true,
                ..without
            },
            NO_HELPER
        )
        .is_empty()
    );
    assert!(found(&Facts { helper: false, ..f }, NO_HELPER).is_empty());
}

// On a 1-bit or gray display, the emoji layer's characters that the
// built-in font lacks are named; a letter the built-in font holds is not.
// In color, or with no emoji layer, there is nothing to say.
//
// References:
// - ADR-1301 D8: color glyphs with no bitmap fallback, naming the characters left out.
#[test]
fn color_emoji_with_no_stand_in_are_named_on_a_black_and_white_display() {
    let (text, emoji) = spliced(
        "cell=8x16\nsource=font:A\nlayer=noto-emoji\n",
        &[("noto-emoji", EMOJI_LAYER)],
    );
    let emoji = emoji.as_deref();
    assert_eq!(emoji, Some("noto-emoji"));
    let f = Facts {
        frit: Some(frit(&text, Some((8, 16)), emoji)),
        cell: Some((8, 16)),
        display: Some(display(Depth::One, None)),
        ..facts()
    };
    let left = words::emoji_named("noto-emoji", "U+1F600-U+1F64F");
    assert_eq!(
        found(&f, COLOR_FALLBACK),
        [words::color_on_one_bit("f", "display DP-1", &left)]
    );
    let gray = Facts {
        display: Some(display(Depth::Gray, None)),
        ..f
    };
    assert_eq!(
        found(&gray, COLOR_FALLBACK),
        [words::color_on_gray("f", "display DP-1", &left)]
    );
    // every display, as display-depth sets, with no cell known
    let every = Facts {
        display: Some(Display {
            name: None,
            ..display(Depth::One, None)
        }),
        cell: None,
        ..f
    };
    assert_eq!(
        found(&every, COLOR_FALLBACK),
        [words::color_on_one_bit(
            "f",
            words::DISPLAYS_DEPTH_SETS,
            &left
        )]
    );
    // a cell the built-in font does not draw exactly in leaves every emoji
    let odd = Facts {
        cell: Some((10, 20)),
        ..f
    };
    assert_eq!(
        found(&odd, COLOR_FALLBACK),
        [words::color_on_one_bit(
            "f",
            "display DP-1",
            &words::every_emoji("noto-emoji")
        )]
    );
    let color = Facts {
        display: Some(display(Depth::Color, None)),
        ..f
    };
    assert!(found(&color, COLOR_FALLBACK).is_empty());
    let none = Facts {
        frit: Some(frit(&text, Some((8, 16)), None)),
        ..f
    };
    assert!(found(&none, COLOR_FALLBACK).is_empty());
}

// An emoji layer with no cover= line holds whatever its font holds, so
// the note names the layer's emoji that the built-in font lacks; one whose
// every character the built-in font holds gives no note.
#[test]
fn an_emoji_layer_without_cover_lines_is_named_as_a_whole() {
    let (text, emoji) = spliced(
        "source=font:A\nlayer=noto-emoji\n",
        &[("noto-emoji", "role=emoji\nsource=font:Noto Color Emoji\n")],
    );
    let f = Facts {
        frit: Some(frit(&text, None, emoji.as_deref())),
        display: Some(display(Depth::One, None)),
        ..facts()
    };
    assert_eq!(
        found(&f, COLOR_FALLBACK),
        [words::color_on_one_bit(
            "f",
            "display DP-1",
            &words::emoji_outside_builtin("noto-emoji")
        )]
    );
    let (text, emoji) = spliced(
        "source=font:A\nlayer=letters\n",
        &[("letters", "role=emoji\nsource=font:E\ncover=ascii\n")],
    );
    let held = Facts {
        frit: Some(frit(&text, None, emoji.as_deref())),
        ..f
    };
    assert!(found(&held, COLOR_FALLBACK).is_empty());
}

// A cover= value reads as the font helper reads it: each code point is
// four to six hexadecimal digits, at most U+10FFFF. A value the font
// helper refuses names no characters, so the note names the layer as a
// whole, as for a layer with no cover= line. A range up to U+FFFFFFFF
// would otherwise walk four billion code points on the console's event
// loop.
#[test]
fn a_cover_value_the_font_helper_refuses_names_no_characters() {
    let none: [(u32, u32); 0] = [];
    assert_eq!(cover("U+0000-U+FFFFFFFF"), none);
    assert_eq!(cover("U+110000"), none);
    assert_eq!(cover("U+41"), none, "fewer than four digits");
    assert_eq!(cover("U++0041"), none, "a sign is not a digit");
    assert_eq!(cover("U+0000-U+10FFFF"), [(0, 0x10_ffff)]);
    assert_eq!(cover("U+1F600"), [(0x1F600, 0x1F600)]);
    let (text, emoji) = spliced(
        "source=font:A\nlayer=wide\n",
        &[(
            "wide",
            "role=emoji\nsource=font:E\ncover=U+0000-U+FFFFFFFF\n",
        )],
    );
    let f = Facts {
        frit: Some(frit(&text, None, emoji.as_deref())),
        display: Some(display(Depth::One, None)),
        ..facts()
    };
    assert_eq!(
        found(&f, COLOR_FALLBACK),
        [words::color_on_one_bit(
            "f",
            "display DP-1",
            &words::emoji_outside_builtin("wide")
        )]
    );
}

// A note names at most eight ranges and counts the rest.
#[test]
fn a_long_list_of_characters_is_cut_with_a_count() {
    let covers: Vec<(u32, u32)> = (0..10u32)
        .map(|i| 0x1F600 + 2 * i)
        .map(|c| (c, c))
        .collect();
    let named = named(&missing_ranges(&covers));
    assert!(named.starts_with("U+1F600, U+1F602,"), "{named}");
    assert!(named.ends_with(&words::ranges_more(2)), "{named}");
}

// A cell that leaves fewer than 80x25 characters is noted, and on a
// display too small for 80x25 in the 8x8 cell, fewer than 40x30; a
// display too small for either in the 8x8 cell gets no note.
//
// References:
// - ADR-1301 D8: a cell size that leaves fewer than 80x25 cells, or 40x30 at the 320x240 floor.
// - ADR-1200 D17: the small-display rule draws a 320x240 display in 40 by 30 cells of 8x8.
#[test]
fn a_cell_that_leaves_too_few_characters_is_noted() {
    let on = |size: (u32, u32), cell: (u32, u32)| {
        let f = Facts {
            display: Some(display(Depth::Color, Some(size))),
            cell: Some(cell),
            ..facts()
        };
        found(&f, SMALL_GRID)
    };
    assert!(on((1920, 1080), (8, 16)).is_empty());
    assert!(on((640, 400), (8, 16)).is_empty());
    assert_eq!(
        on((640, 480), (32, 64)),
        [words::grid_below(
            "display DP-1",
            (32, 64),
            (20, 7),
            (640, 480)
        )]
    );
    assert_eq!(
        on((320, 240), (8, 16)),
        [words::grid_below_floor(
            "display DP-1",
            (8, 16),
            (40, 15),
            (320, 240)
        )]
    );
    assert!(on((320, 240), (8, 8)).is_empty());
    assert!(
        on((160, 120), (8, 16)).is_empty(),
        "no cell would do better"
    );
    // turned on its side, the rows run along the display's width
    let turned = Facts {
        display: Some(Display {
            turned: true,
            ..display(Depth::Color, Some((240, 320)))
        }),
        cell: Some((8, 8)),
        ..facts()
    };
    assert!(found(&turned, SMALL_GRID).is_empty());
}

// A font-size whose height the look's fonts have no size for is found,
// with the nearest size they have; an outline font supplies any size.
//
// References:
// - ADR-1205 D7: check-config warns when the look's fonts cannot supply its font-size.
// - ADR-1200 D17: vtium still draws that size.
#[test]
fn a_font_size_the_fonts_cannot_supply_is_found() {
    let text = "source=bdf:/t.bdf\n";
    let sized = |supplied: Supplied| Facts {
        look: Some("big"),
        frit: Some(frit(text, None, None)),
        size: Some(Size {
            points: 13,
            pixels: 17,
            supplied,
        }),
        ..facts()
    };
    assert_eq!(
        found(&sized(Supplied::Height(16)), FONT_SIZE),
        [words::look_size_not_supplied(
            "big",
            "f",
            13,
            17,
            &words::nearest_height(16)
        )]
    );
    assert_eq!(
        found(&sized(Supplied::Nothing), FONT_SIZE),
        [words::look_size_not_supplied(
            "big",
            "f",
            13,
            17,
            words::NO_SIZE_THAT_SMALL
        )]
    );
    assert!(found(&sized(Supplied::Height(17)), FONT_SIZE).is_empty());
    assert!(found(&sized(Supplied::Any), FONT_SIZE).is_empty());
    let top = Facts {
        look: None,
        ..sized(Supplied::Height(16))
    };
    assert_eq!(
        found(&top, FONT_SIZE),
        [words::size_not_supplied(
            "f",
            13,
            17,
            &words::nearest_height(16)
        )]
    );
}
