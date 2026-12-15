//! The outline screens: the text screens drawn again in the test font
//! set of outline fonts that `crate::fonts` fetches, with its color emoji
//! font, and the screens of that font set with line spacing, which makes
//! each row taller. The helpers that make an outline screen live here too,
//! since the picture, line size and right-to-left screens use them.
//!
//! References:
//! - ADR-1503 D9: the test font set the outline screens draw with.
//! - ADR-1302 D13: line spacing and how it splits above and below the text.

use super::Case;
use super::text::{
    ASCII, BOX, CJK, COMBINING, CONCEAL, DECO_CONF, DECO_CONFIG, EMOJI, INVERSE, LEGACY, MOSAIC,
    OVERLINE, PALETTE, STRIKE, UNDERLINE, VS16, WIDE_DECO,
};
use crate::draw::{Decorations, Emoji, FontKind, Overlay, Screen, Spacing};
use crate::notices;

/// The `bold` screen in the outline fonts: the `bold` screen's lines, then
/// italic and bold italic, which the test font set draws from DejaVu Sans
/// Mono's Oblique and Bold Oblique faces.
const FACES: &[u8] = concat!(
    "regular \x1b[1mbold\x1b[0m regular\r\n",
    "\x1b[1mThe quick brown fox jumps over\r\n",
    "the lazy dog 0123456789 !@#$%^&*()\x1b[0m\r\n",
    "\x1b[1;31mbold red\x1b[0m \x1b[1;32mbold green\x1b[0m \x1b[1;34mbold blue\x1b[0m\r\n",
    "\x1b[3mitalic The quick brown fox\x1b[0m regular\r\n",
    "\x1b[1;3mbold italic jumps over the lazy dog\x1b[0m\r\n",
)
.as_bytes();

/// The `underline-spaces` screen: each underline style, the strike and the
/// overline over spaces alone, so no character the font draws is on
/// screen.
const UNDERLINE_SPACES: &[u8] = concat!(
    "\x1b[4m            \x1b[0m  \x1b[4;58:5:196m            \x1b[0m\r\n",
    "\x1b[4:2m            \x1b[0m  \x1b[4:2;58:2::0:200:255m            \x1b[0m\r\n",
    "\x1b[4:3m            \x1b[0m  \x1b[4:3;58:5:46m            \x1b[0m\r\n",
    "\x1b[4:4m            \x1b[0m  \x1b[4:4;58:2::255:128:0m            \x1b[0m\r\n",
    "\x1b[4:5m            \x1b[0m  \x1b[4:5;58:5:201m            \x1b[0m\r\n",
    "\x1b[9m            \x1b[0m  \x1b[53m            \x1b[0m\r\n",
    "\x1b[44;4m            \x1b[0m  \x1b[7;4m            \x1b[0m",
)
.as_bytes();

/// The `emoji-spaced` screen: a box whose sides must join from row to
/// row, around Latin text with ascenders, descenders and accents, emoji
/// alone, in clusters, between letters, under each decoration and on a
/// background; then blocks and lines, and underlined and struck Latin.
const EMOJI_SPACED: &[u8] = concat!(
    "┌──────────────────────────────────────────────┐\r\n",
    "│ Hxgjpqy ÀÉÎ ŞĘ  Latin on its baseline\x1b[48G│\r\n",
    "│ 😀 👍 🚀  wide emoji, never stretched\x1b[48G│\r\n",
    "│ 👨\u{200d}👩\u{200d}👧 👍🏽 🇯🇵  family, tone, flag\x1b[48G│\r\n",
    "│ a😀b a☺b  between letters, narrow text\x1b[48G│\r\n",
    "│ \x1b[4m😀 under\x1b[0m \x1b[9m😀 struck\x1b[0m \x1b[7m😀 rev\x1b[0m ",
    "\x1b[4:3;58:5:196m👍🏽curl\x1b[0m\x1b[48G│\r\n",
    "│ \x1b[44m on blue, the added rows too \x1b[0m\x1b[48G│\r\n",
    "└──────────────────────────────────────────────┘\r\n",
    "▀▄█▌▐░▒▓▖▝ ═║╬ ╭╮╰╯  blocks and lines fill\r\n",
    "\x1b[4mgjpq underlined\x1b[0m \x1b[9mgjpq struck\x1b[0m \x1b[4:3;9;31mboth, red\x1b[0m",
)
.as_bytes();

/// A picture screen: vtium's baseline, drawn by vtium.
/// A screen of `cols` by `rows` in the test frit of outline fonts
/// (ADR-1503 D9), with its color emoji font.
pub(super) const fn outline(
    name: &'static str,
    desc: &'static str,
    bytes: &'static [u8],
    cols: usize,
    rows: usize,
) -> Screen {
    Screen {
        font: FontKind::Outline {
            emoji: Emoji::Color,
            spacing: None,
        },
        ..Screen::new(name, desc, bytes, cols, rows)
    }
}

/// 12 per cent of line spacing on the 16-pixel text: 1.92 rows, which
/// the console rounds to 2 and splits evenly, 1 above the text band and 1
/// below it (ADR-1302 D13). DejaVu Sans Mono's 9x16 cell becomes 9x18.
const SPACED_12: Spacing = Spacing {
    percent: 12,
    above: 1,
    below: 1,
};

/// 30 per cent of line spacing on the 16-pixel text: 4.8 rows, which the
/// console rounds to 5 and splits with the odd row above, 3 above the
/// text band and 2 below it (ADR-1302 D13). The cell becomes 9x21.
pub(super) const SPACED_30: Spacing = Spacing {
    percent: 30,
    above: 3,
    below: 2,
};

/// [`outline`]'s screen with each row made taller by `spacing`, set by
/// the test frit's `line-spacing=` (ADR-1302 D13).
const fn spaced(
    name: &'static str,
    desc: &'static str,
    bytes: &'static [u8],
    (cols, rows): (usize, usize),
    spacing: Spacing,
) -> Screen {
    Screen {
        font: FontKind::Outline {
            emoji: Emoji::Color,
            spacing: Some(spacing),
        },
        ..outline(name, desc, bytes, cols, rows)
    }
}

/// What the `mosaic-spaced-` screens show and what correct looks like,
/// after the sentence that gives each one's spacing.
macro_rules! mosaic_spaced {
    () => {
        "Every Braille pattern, sextant and octant in codepoint order; then checkerboards of sextants and of octants, a grid of eight-dot Braille, a Braille wave, and sextant and octant bands that cross the boundaries between rows; then the checkerboards and grid in yellow on blue. Correct: vtium's sprites stretch to the whole taller cell, so the dots keep one 2x4 grid in every cell and the checkerboards, the grid and the bands run from row to row with no seam and no gap where the rows were added; the labels in DejaVu Sans Mono at their own size on the baseline, with blank rows above and below them, each cell of a label holding its pixels with no spacing."
    };
}

/// What the `emoji-spaced-` screens show and what correct looks like,
/// after the sentence that gives each one's spacing.
macro_rules! emoji_spaced {
    () => {
        "A box of light lines around Latin letters with ascenders, descenders and accents; three wide emoji; a ZWJ family, a skin tone and a flag; an emoji between letters and a narrow text smiley; emoji under underline, strike, reverse and a red curl; text on a blue background; then blocks, double lines and rounded corners, and Latin underlined, struck, and both in red. The emoji come from Noto Color Emoji 2.051, the text from DejaVu Sans Mono. No Arabic is drawn: its marks would reach into the added rows under fit=room, which draws as natural until the right-to-left work builds it. Correct: the box's sides and the blocks and lines stretch to the whole taller cell and join from row to row; each Latin letter at DejaVu Sans Mono's own size on its baseline in the 16-row text band, with the added rows blank above and below it, the accents above À, É and Î whole, reaching above the text band into the added rows (ADR-1306 D1, D8); each emoji whole, the size it is with no spacing, inside the text band and never stretched; each underline and strike moved down with the text band; the blue background filling the whole cell, the added rows included. Every cell but the sprites' holds in its text band the pixels it has with no spacing."
    };
}

/// The outline screens (ADR-1503 D9).
pub(super) const OUTLINE_CASES: &[Case] = &[
    // The outline screens (ADR-1503 D9), in the test font set's outline
    // fonts, which `make tier2-fonts` fetches
    Case {
        screen: outline(
            "ascii",
            "Printable ASCII in the regular face: a pangram in both cases, digits and punctuation, runs of narrow and wide letters, and a line of code. In DejaVu Sans Mono at 16 pixels, its 9x16 cell. Correct: every glyph whole, anti-aliased and inside its own cell, with columns aligned down the screen.",
            ASCII,
            48,
            10,
        ),
    },
    Case {
        screen: outline(
            "bold",
            "Bold beside regular, a bold pangram over two lines, bold in red, green and blue, then italic beside regular and bold italic. In DejaVu Sans Mono at 16 pixels, with its Bold, Oblique and Bold Oblique faces. Correct: the bold text drawn from DejaVu Sans Mono Bold, heavier than the regular text and at the same cell width; the colored words in their colors; the italic text slanted, drawn from DejaVu Sans Mono Oblique, and the bold italic from DejaVu Sans Mono Bold Oblique, a letter's ink leaning into the cell beside it where the face draws it there (ADR-1306 D12).",
            FACES,
            48,
            10,
        ),
    },
    Case {
        screen: outline(
            "palette",
            "The 16 ANSI background colors, the 16 foreground colors on letter pairs, a ramp through the 256-color palette, and a 24-bit gradient from red to green. In DejaVu Sans Mono at 16 pixels. Correct: each block filled edge to edge in its own color, with no gaps between cells, and each letter pair in its color.",
            PALETTE,
            48,
            10,
        ),
    },
    Case {
        screen: outline(
            "inverse",
            "Reverse video (SGR 7): one word, a whole line, red on green swapped, and bold with reverse. In DejaVu Sans Mono at 16 pixels. Correct: foreground and background exchanged, so the swapped word is green on red, and the bold reversed text drawn from the bold face.",
            INVERSE,
            48,
            10,
        ),
    },
    Case {
        screen: outline(
            "box",
            "Box drawing in light and double lines, shades and block elements, eighth blocks, and rounded, heavy and diagonal pieces, with the word cell in DejaVu Sans Mono at 16 pixels. Correct: vtium's sprites draw the lines and blocks, so lines join from cell to cell with no gaps and blocks fill their 9x16 cells.",
            BOX,
            48,
            10,
        ),
    },
    Case {
        screen: outline(
            "underline",
            "Each underline style (single, double, curly, dotted, dashed) in the text color and in an SGR 58 color, over descenders; a red curl ended by SGR 59; underlines on a background, in reverse and in bold. In DejaVu Sans Mono at 16 pixels, the underline placed where the font's own tables put it. Correct: the five styles distinct, the colored ones in their SGR 58 color, the line after SGR 59 in the text color, and the dashed line one dash in each cell, from the cell's left edge for five eighths of its width.",
            UNDERLINE,
            48,
            10,
        ),
    },
    Case {
        screen: outline(
            "underline-spaces",
            "Underlined spaces alone, with no character the font draws on screen: each underline style (single, double, curly, dotted, dashed) in the text color and in an SGR 58 color, the strike and the overline, and an underline on blue and in reverse. In DejaVu Sans Mono at 16 pixels, the lines placed where the font's own tables put them, as the console holds them once the helper's fill has answered. Correct: every underline in the rows the underline screen draws its lines in, the single line on row 13 of each 16-row cell and not on the cell's bottom row; the strike on the underline screen's strike row; the overline on the cell's top row.",
            UNDERLINE_SPACES,
            28,
            7,
        ),
    },
    Case {
        screen: outline(
            "strike",
            "Strike-through (SGR 9) alone, in color, on a background, with straight and curly underlines, in bold, in reverse, and over spaces. In DejaVu Sans Mono at 16 pixels, the strike placed where the font's own tables put it. Correct: a line through every struck cell, the spaces included, at the same height in every cell.",
            STRIKE,
            48,
            10,
        ),
    },
    Case {
        screen: outline(
            "conceal",
            "Concealed text (SGR 8) alone, with an underline, a strike and an overline, on red, reversed, in bold italic, and revealed by SGR 28 after a password. In DejaVu Sans Mono at 16 pixels. Correct: each concealed cell shows its background alone, red under `on red` and the light foreground under `reversed`, with no letter, no line and no ink from a neighbour's glyph; the text around them and `revealed` draw as usual.",
            CONCEAL,
            48,
            10,
        ),
    },
    Case {
        screen: outline(
            "overline",
            "Overline (SGR 53) alone, over descenders and accented capitals, in color, on a background, with an underline, with a strike, in bold, reversed, over spaces, and on two rows one above the other. In DejaVu Sans Mono at 16 pixels. Correct: a line along the top row of every overlined cell, the spaces included, in the text color, drawn over the accents; the underline and strike beside it at the lines the font's tables give.",
            OVERLINE,
            48,
            10,
        ),
    },
    Case {
        screen: Screen {
            decorations: DECO_CONF,
            ..outline(
                "deco-config",
                "Underline and strike with the configured colors (underline-color=196, strike-color=#00c0ff), beside SGR 58 colors and colored text. In DejaVu Sans Mono at 16 pixels. Correct: underlines and strikes without an SGR 58 color take the configured colors; an SGR 58 color still applies.",
                DECO_CONFIG,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            decorations: Decorations {
                force: true,
                ..DECO_CONF
            },
            ..outline(
                "deco-force",
                "The deco-config screen with force-decoration-colors set. In DejaVu Sans Mono at 16 pixels. Correct: every underline and strike in the configured color, the SGR 58 ones included.",
                DECO_CONFIG,
                48,
                10,
            )
        },
    },
    Case {
        screen: outline(
            "combining",
            "Accented letters precomposed and as a base letter with combining marks, in words, underlined, struck and in bold. In DejaVu Sans Mono at 16 pixels, whose glyphs vtium-config's engine shapes for each cluster. Correct: each mark sits on its base letter, matching the precomposed form where there is one; the grave over the tilde on each a passes the top of its row and draws whole in the row above, where the font puts it (ADR-1306 D1, D2).",
            COMBINING,
            48,
            10,
        ),
    },
    Case {
        screen: outline(
            "mosaic",
            "Every Braille pattern, sextant and octant in codepoint order; then checkerboards of sextants and of octants, a grid of eight-dot Braille, a Braille wave, and sextant and octant bands that cross the boundaries between rows; then the checkerboards and grid in yellow on blue; in the 9x16 cell DejaVu Sans Mono gives at 16 pixels. Correct: vtium's sprites draw them all, square dots on the same 2x4 grid in every cell and blocks on exact halves and thirds or quarters of the cell, so the checkerboards and bands run across cells with no seam.",
            MOSAIC,
            72,
            16,
        ),
    },
    Case {
        screen: outline(
            "legacy",
            "The legacy-unifont screen in the 9x16 cell DejaVu Sans Mono gives at 16 pixels, whose width is not a whole number of halves or thirds of the shapes' own grids. Correct: vtium's sprites draw every shape, as legacy-unifont describes, each diagonal still meeting its neighbour's at the cell's edge and each fill keeping its period across cells.",
            LEGACY,
            72,
            12,
        ),
    },
    Case {
        screen: Screen {
            font: FontKind::Outline {
                emoji: Emoji::Unifont,
                spacing: None,
            },
            ..Screen::new(
                "emoji-mono",
                "The emoji screen in the test font set as a default install draws a set whose color emoji font it lacks: DejaVu Sans Mono, then Noto Sans CJK, then GNU Unifont, the layer unifont every build installs (ADR-1204 D2, D5), at 16 pixels. Correct: no emoji in color; each emoji drawn in the text color as the glyph DejaVu Sans Mono or Noto Sans CJK has for it, else as Unifont's 1-bit glyph, at the same places and widths as on the emoji screen.",
                EMOJI,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            next: Some(
                b"\x1b[2;1Hline 2 CHANGED \x1b[4:3mcurly\x1b[0m\x1b[4;1H\x1b[9mnew struck\x1b[0m",
            ),
            ..outline(
                "redraw",
                "Four frames into a double-buffered display: the second part rewrites line 2 and adds a struck line 4, and both buffers must then hold it and equal a fresh draw. In DejaVu Sans Mono at 16 pixels. Correct: line 2 reads 'line 2 CHANGED curly' with nothing left of the first part's text.",
                b"unchanged line\r\nline two, before\r\nline three stays\r\n",
                48,
                10,
            )
        },
    },
    // The outline screens that waited for fixes to wide characters,
    // emoji presentation and the console's notices (vtium/vtium#323,
    // #324, #325, #326)
    Case {
        screen: outline(
            "cjk",
            "Double-width Japanese, Chinese and Korean, full-width Latin, narrow letters between wide characters, and wide text in bold and in reverse. The wide characters come from Noto Sans CJK, the narrow ones from DejaVu Sans Mono, at 16 pixels in the 9x16 cell. Correct: each wide character drawn by Noto Sans CJK across two cells, the bold ones emboldened, since the font set names no bold CJK face, and the narrow letters between them in their own columns.",
            CJK,
            48,
            10,
        ),
    },
    Case {
        screen: outline(
            "emoji",
            "Emoji: two wide emoji and a narrow text smiley; a ZWJ family, a skin tone, a flag and a keycap; a heart with VS16, VS15 and no selector; an emoji between letters; emoji under underline, strike, reverse and a red curl; the shaking face of Unicode 15; and an emoji written at the last column, which wraps. The emoji come from Noto Color Emoji 2.051, the text from DejaVu Sans Mono, at 16 pixels. Correct: each emoji in color, whole and fitted to its two cells whatever the foreground and reverse; the family, the tone, the flag and the keycap one picture each where the font holds one; the VS16 heart in color across two cells, the other hearts and the smiley one cell each in the text color.",
            EMOJI,
            48,
            10,
        ),
    },
    Case {
        screen: outline(
            "vs16",
            "A heart with VS16, with no selector and with VS15, and the VS16 heart underlined, by the Unicode width method (mode 2027 set). At 16 pixels in the test font set. Correct: the VS16 hearts take two cells and draw as Noto Color Emoji's red heart, the b after each a column further right; the other hearts one cell each, DejaVu Sans Mono's text heart in the text color.",
            VS16,
            32,
            5,
        ),
    },
    Case {
        screen: outline(
            "wide-deco",
            "Wide characters under each underline style and under strike, a decorated run mixing narrow and wide, and a decorated wide character written at the last column, which wraps to the start of the next row. Noto Sans CJK and DejaVu Sans Mono at 16 pixels. Correct: every decoration spans both cells of its wide character, the dashed line one dash in each cell.",
            WIDE_DECO,
            48,
            10,
        ),
    },
    Case {
        screen: Screen {
            overlay: Some(Overlay {
                line: Some(notices::render_timer),
                notices: &[],
                mark: None,
                scheme: None,
            }),
            ..outline(
                "osd",
                "The render timer's line, `59.9 fps 12.345 ms 100.0%`, drawn by the console's overlay as the on-screen display's line over three rows of text in DejaVu Sans Mono at 16 pixels. Correct: the line in the on-screen display's colors in a box across the top of the display, over the text there; its characters drawn by the built-in font in the 9x16 cell, since the console draws its notices and the on-screen display from the built-in font whatever the head's font set is; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.",
                OSD_TEXT,
                48,
                10,
            )
        },
    },
    // The spaced outline screens: the test font set with line spacing
    // (ADR-1302 D13), each screen at an even split and an odd one
    Case {
        screen: spaced(
            "mosaic-spaced-12",
            concat!(
                "The mosaic screen with line spacing: the test font set's line-spacing=12 adds 12 per cent of the 16-pixel text height, 1.92 pixel rows, which round to 2, 1 above the text band and 1 below it, so DejaVu Sans Mono's 9x16 cell is 9x18. ",
                mosaic_spaced!(),
                " The labels sit 1 row lower in the cell than with no spacing."
            ),
            MOSAIC,
            (72, 16),
            SPACED_12,
        ),
    },
    Case {
        screen: spaced(
            "mosaic-spaced-30",
            concat!(
                "The mosaic screen with line spacing: the test font set's line-spacing=30 adds 30 per cent of the 16-pixel text height, 4.8 pixel rows, which round to 5, 3 above the text band and 2 below it, the odd row above, so DejaVu Sans Mono's 9x16 cell is 9x21. ",
                mosaic_spaced!(),
                " The labels sit 3 rows lower in the cell than with no spacing."
            ),
            MOSAIC,
            (72, 16),
            SPACED_30,
        ),
    },
    Case {
        screen: spaced(
            "emoji-spaced-12",
            concat!(
                "Emoji and Latin text with line spacing: the test font set's line-spacing=12 adds 12 per cent of the 16-pixel text height, 1.92 pixel rows, which round to 2, 1 above the text band and 1 below it, so DejaVu Sans Mono's 9x16 cell is 9x18. ",
                emoji_spaced!(),
                " Each text band sits 1 row lower in its cell than with no spacing."
            ),
            EMOJI_SPACED,
            (48, 10),
            SPACED_12,
        ),
    },
    Case {
        screen: spaced(
            "emoji-spaced-30",
            concat!(
                "Emoji and Latin text with line spacing: the test font set's line-spacing=30 adds 30 per cent of the 16-pixel text height, 4.8 pixel rows, which round to 5, 3 above the text band and 2 below it, the odd row above, so DejaVu Sans Mono's 9x16 cell is 9x21. ",
                emoji_spaced!(),
                " Each text band sits 3 rows lower in its cell than with no spacing."
            ),
            EMOJI_SPACED,
            (48, 10),
            SPACED_30,
        ),
    },
];

/// Three rows of text, which the `osd` screen draws the render timer's
/// line over.
const OSD_TEXT: &[u8] = concat!(
    "sixels over text, text over sixels, sixels over\r\n",
    "sixels over text, text over sixels, sixels over\r\n",
    "sixels over text, text over sixels, sixels over\r\n",
)
.as_bytes();
