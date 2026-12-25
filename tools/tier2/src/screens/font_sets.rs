//! The screens of whole font sets: scripts that need shaping, in the
//! scripts font set at the showcase's size; ligatures on and off; block
//! and box characters drawn from a font in place of vtium's sprites; a
//! proportional text font in a cell as wide as its zero; a screen for
//! each script's shipped font set; and fonts merged behind another, a
//! symbol font behind a text font and outline fonts behind a bitmap font.
//!
//! References:
//! - ADR-1200 D1: the font set, a frit.
//! - ADR-1308 D8: ligatures.
//! - ADR-1311 D1: a proportional text font's cell and its overhang.

use super::Case;
use super::ink::AT_16_AND_32;
use super::outline::SPACED_30;
use crate::draw::{FontKind, InkFonts, Screen, Spacing, Take};

/// The screens of the font sets: scripts that shape, ligatures, block
/// fill, and a frit for each script.
pub(super) const FONT_SET_CASES: &[Case] = &[
    Case {
        screen: scripts("scripts-indic", SCRIPTS_INDIC_DESC, SCRIPTS_INDIC, (72, 2)),
    },
    Case {
        screen: scripts(
            "scripts-arabic",
            SCRIPTS_ARABIC_DESC,
            SCRIPTS_ARABIC,
            (64, 2),
        ),
    },
    Case {
        screen: ligatures("ligatures", LIGATURES_DESC, &LIGATURE_TAKES, true),
    },
    Case {
        screen: ligatures("ligatures-off", LIGATURES_OFF_DESC, &AT_40, false),
    },
    Case {
        screen: block_fill(
            "block-fill-dejavu",
            BLOCK_FILL_DEJAVU_DESC,
            InkFonts::BlocksFromFont { scripts: false },
        ),
    },
    Case {
        screen: block_fill(
            "block-fill-iosevka",
            BLOCK_FILL_IOSEVKA_DESC,
            InkFonts::BlocksFromFont { scripts: true },
        ),
    },
    Case {
        screen: Screen {
            font: FontKind::Ink {
                takes: &[Take::at(16)],
                spacing: None,
                fonts: InkFonts::AnsiVga,
            },
            ..Screen::new("ansi-ibm-vga-9x16", VGA_DESC, VGA, 39, 5)
        },
    },
    Case {
        screen: PROPORTIONAL_SCREEN,
    },
    Case {
        screen: shipped(0, "frit-arabic", FRIT_ARABIC_DESC, FRIT_ARABIC, 5),
    },
    Case {
        screen: shipped(1, "frit-hebrew", FRIT_HEBREW_DESC, FRIT_HEBREW, 4),
    },
    Case {
        screen: shipped(2, "frit-indic", FRIT_INDIC_DESC, FRIT_INDIC, 12),
    },
    Case {
        screen: shipped(
            2,
            "frit-kannada-syllables",
            FRIT_KANNADA_DESC,
            FRIT_KANNADA,
            4,
        ),
    },
    Case {
        screen: shipped(3, "frit-thai-lao", FRIT_THAI_LAO_DESC, FRIT_THAI_LAO, 6),
    },
    Case {
        screen: shipped(
            4,
            "frit-vietnamese",
            FRIT_VIETNAMESE_DESC,
            FRIT_VIETNAMESE,
            6,
        ),
    },
    Case {
        screen: shipped(5, "frit-cjk-jp", FRIT_CJK_JP_DESC, FRIT_CJK_JP, 6),
    },
    Case {
        screen: shipped(6, "frit-cjk-tc", FRIT_CJK_TC_DESC, FRIT_CJK_TC, 6),
    },
    Case {
        screen: shipped(7, "frit-cjk-kr", FRIT_CJK_KR_DESC, FRIT_CJK_KR, 6),
    },
];

/// The screens of fonts merged behind another: glyph fit, and a bitmap
/// font with outline fonts behind it.
pub(super) const MERGED_CASES: &[Case] = &[
    Case {
        screen: merged("glyph-fit", GLYPH_FIT_DESC, GLYPH_FIT, None, ""),
    },
    Case {
        screen: merged(
            "glyph-fit-spaced",
            GLYPH_FIT_SPACED_DESC,
            GLYPH_FIT_SPACED,
            Some(SPACED_30),
            "cover=U+1FB00-U+1FBFF\nfit=natural\n",
        ),
    },
    Case {
        screen: bitmap_outline("bitmap-outline", BITMAP_OUTLINE_DESC, false),
    },
    Case {
        screen: bitmap_outline("bitmap-outline-smooth", BITMAP_OUTLINE_SMOOTH_DESC, true),
    },
];

/// The `bitmap-outline` screens: ASCII from GNU Unifont, read from the tree's .hex file, a
/// bitmap font, and around it characters that only the outline fonts
/// behind it hold: accented Latin and symbols from DejaVu Sans Mono,
/// Hebrew, CJK and color emoji, in bold and in reverse too, and the box
/// drawing and blocks that vtium draws itself.
const BITMAP_OUTLINE: &[u8] = concat!(
    "ASCII, Unifont: Hamburg 0123 gjpqy\r\n",
    "DejaVu: \u{e9} \u{f1} \u{fc} \u{df} \u{2605} \u{2200} \u{2211} \u{2260} \u{21d2} \u{2713} \u{266a} \u{222b}\r\n",
    "Noto: \u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{4e2d}\u{6587}\u{5b57} \u{1f600} \u{1f680}\r\n",
    "\x1b[1mbold \u{2605}\u{2200} \u{4e2d}\x1b[0m \x1b[7m rev \u{2605} \u{4e2d} \x1b[0m\r\n",
    "\u{250c}\u{2500}\u{252c}\u{2500}\u{2510} \u{2580}\u{2584}\u{2588} \u{2591}\u{2592}\u{2593}\r\n",
    "\u{2514}\u{2500}\u{2534}\u{2500}\u{2518} \u{2584}\u{2580}\u{2588} \u{2591}\u{2592}\u{2593}",
)
.as_bytes();

const BITMAP_OUTLINE_DESC: &str = "A font set whose first source is GNU Unifont, read from the tree's .hex file and limited to ASCII, with outline fonts behind it: DejaVu Sans Mono, Noto Sans Hebrew, Noto Sans Arabic, Noto Sans CJK SC and Noto Color Emoji. No source has a render= line, so each outline source draws 1-bit, as a bitmap font's glyphs draw (ADR-1200 D1). 40 by 6 cells at 16 and 32 pixels. The first row is ASCII from Unifont. The second row has accented Latin letters and symbols from DejaVu Sans Mono, the third Hebrew, Chinese and two color emoji, the fourth bold and reversed text, and the last two rows box drawing and blocks, which vtium draws itself. Correct: every pixel of every glyph from an outline font is fully lit or fully dark, with no grey edge, so the outline glyphs look like Unifont's own. Each glyph keeps its strokes and dots, none broken away. The emoji keep their color. The box lines and blocks fill their cells and join.";

const BITMAP_OUTLINE_SMOOTH_DESC: &str = "The bitmap-outline screen with a render=smooth line under each outline source of the font set, which overrides the 1-bit default (ADR-1200 D1). Correct: Unifont's ASCII stays 1-bit, and the glyphs from the outline fonts are antialiased, with grey pixels along their edges, as an outline font draws behind an outline first source. The emoji keep their color, and the box lines and blocks are as in bitmap-outline.";

/// A screen of [`BITMAP_OUTLINE`], 40 by 6 cells at 16 and 32 pixels, in
/// the bitmap-first font set ([`InkFonts::Bitmap`]), with `render=smooth`
/// under each outline source when `smooth` is set.
const fn bitmap_outline(name: &'static str, desc: &'static str, smooth: bool) -> Screen {
    Screen {
        font: FontKind::Ink {
            takes: &AT_16_AND_32,
            spacing: None,
            fonts: InkFonts::Bitmap { smooth },
        },
        ..Screen::new(name, desc, BITMAP_OUTLINE, 40, 6)
    }
}

/// The `glyph-fit` screens: a Powerline prompt and two icons from the
/// merged symbol font, Latin letters with combining marks, and the box
/// drawing and block elements vtium draws itself.
const GLYPH_FIT: &[u8] = concat!(
    "\x1b[30;44m vt \x1b[34;42m\u{e0b0}\x1b[30m src \x1b[32;49m\u{e0b0}\x1b[0m \u{e0b1} \u{e0b2}\x1b[7m ok \x1b[0m\r\n",
    "\u{f015} home  \u{f07b} src  gjpqy\r\n",
    "e\u{301} a\u{308} o\u{302} q\u{323} A\u{30a} n\u{303}\r\n",
    "\u{250c}\u{2500}\u{252c}\u{2500}\u{2510} \u{2580}\u{2584}\u{2588} \u{2502}\u{2502}\r\n",
    "\u{2514}\u{2500}\u{2534}\u{2500}\u{2518} \u{2588}\u{2588}\u{2588} \u{2502}\u{2502}",
)
.as_bytes();

/// The `glyph-fit-spaced` screen: the `glyph-fit` screen's rows, with two
/// full-height bars of Legacy Computing beside the box lines, which no
/// font of the font set holds, so vtium draws them itself.
const GLYPH_FIT_SPACED: &[u8] = concat!(
    "\x1b[30;44m vt \x1b[34;42m\u{e0b0}\x1b[30m src \x1b[32;49m\u{e0b0}\x1b[0m \u{e0b1} \u{e0b2}\x1b[7m ok \x1b[0m\r\n",
    "\u{f015} home  \u{f07b} src  gjpqy\r\n",
    "e\u{301} a\u{308} o\u{302} q\u{323} A\u{30a} n\u{303}\r\n",
    "\u{250c}\u{2500}\u{252c}\u{2500}\u{2510} \u{2580}\u{2584}\u{2588} \u{2502}\u{2502} \u{1fb70}\u{1fb73}\r\n",
    "\u{2514}\u{2500}\u{2534}\u{2500}\u{2518} \u{2588}\u{2588}\u{2588} \u{2502}\u{2502} \u{1fb70}\u{1fb73}",
)
.as_bytes();

const GLYPH_FIT_DESC: &str = "A font set of DejaVu Sans Mono with a short symbol font merged behind it by cover= for the Private Use Area, 24 by 5 cells at 16 and 32 pixels, with no line spacing. The symbol font's ascent and descent span 0.8 em, where DejaVu Sans Mono's span about 1.16 em. The first row is a prompt of Powerline segments: solid triangles between colored segments, a thin separator, and a left-pointing triangle before a reversed segment. The second row has a house icon and a folder icon beside letters with descenders. The third row has Latin letters with combining marks, and the last two rows have box drawing and block elements, which vtium draws itself. Correct: each separator runs from the top row of its cell to the bottom row, so the colored segments join it with no gap above or below. Each icon stands in the middle of its cell. Each mark sits over or under its letter. The box lines and blocks fill their cells and join from row to row.";

const GLYPH_FIT_SPACED_DESC: &str = "The glyph-fit screen with 30 per cent of line spacing, which adds 5 rows to the 16-pixel text and 10 to the 32-pixel text, 3 and 5 of them above the text. Two full-height bars of Legacy Computing, U+1FB70 and U+1FB73, stand beside the box lines in the last two rows. No font of the font set holds them, so vtium draws them itself. The font set's fit= gives Legacy Computing, U+1FB00 to U+1FBFF, the value natural, and leaves everything else at its default. Correct: the Powerline separators stretch to the whole taller cell, since they are fill by default, so the segments still join them. The icons and letters keep their size on the text's baseline, with blank rows above and below. The box lines and blocks, which vtium draws itself and no fit= line names, stretch to the whole cell and join from row to row. The two Legacy Computing bars keep the text band's height under fit=natural, so they show a gap between the rows.";

/// A screen of `bytes`, 24 by 5 cells, in the merged font set ([`InkFonts::Merged`])
/// at 16 and 32 pixels, its rows made taller by `spacing` when it is
/// set, with the frit lines `extra` after the symbol font's `source=`
/// and `cover=` lines.
const fn merged(
    name: &'static str,
    desc: &'static str,
    bytes: &'static [u8],
    spacing: Option<Spacing>,
    extra: &'static str,
) -> Screen {
    Screen {
        font: FontKind::Ink {
            takes: &AT_16_AND_32,
            spacing,
            fonts: InkFonts::Merged { extra },
        },
        ..Screen::new(name, desc, bytes, 24, 5)
    }
}

/// The scripts screens' one drawing, at 40 pixels, in Iosevka Term's
/// 16x40 cell.
const AT_40: [Take; 1] = [Take::at(crate::fonts::SCRIPTS_HEIGHT)];

/// A screen of `cols` by `rows` cells drawn in the scripts frit
/// ([`InkFonts::Scripts`]) at 40 pixels, in Iosevka Term's 16x40 cell, the
/// showcase's.
pub(super) const fn scripts(
    name: &'static str,
    desc: &'static str,
    bytes: &'static [u8],
    (cols, rows): (usize, usize),
) -> Screen {
    Screen {
        font: FontKind::Ink {
            takes: &AT_40,
            spacing: None,
            fonts: InkFonts::Scripts,
        },
        ..Screen::new(name, desc, bytes, cols, rows)
    }
}

/// Single and double lines cross in each combination. The VGA
/// face repeats the eighth pixel in the ninth column of horizontal lines.
///
/// References:
/// - ADR-1010 D8: the picture of VGA shades and line drawing.
/// - ADR-1011 D1: the font sets of ANSI art.
const VGA: &[u8] = concat!(
    "┌───┬───┐ ╔═══╦═══╗ ╒═══╤═══╕ ╓───╥───╖\r\n",
    "│░░░│▒▒▒│ ║░░░║▒▒▒║ │░░░│▒▒▒│ ║░░░║▒▒▒║\r\n",
    "├───┼───┤ ╠═══╬═══╣ ╞═══╪═══╡ ╟───╫───╢\r\n",
    "│▓▓▓│███│ ║▓▓▓║███║ │▓▓▓│▐█▌│ ║▓▓▓║▀█▄║\r\n",
    "└───┴───┘ ╚═══╩═══╝ ╘═══╧═══╛ ╙───╨───╜",
)
.as_bytes();

const VGA_DESC: &str = "Px437 IBM VGA draws four boxes in 9×16 cells. The single and double lines join across every cell boundary. The three shades show progressively more dots of the foreground color.";

/// The block fill screens' text, 40 by 5 cells: full blocks stacked
/// three rows high beside text with accents and descenders, upper and
/// lower half blocks stacked in turn, boxes of light, heavy and double
/// lines, then blocks, shades and lines in yellow on blue, where any gap
/// between rows or cells shows blue, and eighths, rounded corners and
/// diagonals.
const BLOCK_FILL: &[u8] = concat!(
    "Égjy ████ ▀▀▀▀ ┌──┬──┐ ┏━━┳━━┓ ╔══╦══╗\r\n",
    "████ ████ ▄▄▄▄ │  │  │ ┃  ┃  ┃ ║  ║  ║\r\n",
    "████ ████ ▀▀▀▀ ├──┼──┤ ┣━━╋━━┫ ╠══╬══╣\r\n",
    "Égjy ████ ▄▄▄▄ └──┴──┘ ┗━━┻━━┛ ╚══╩══╝\r\n",
    "\x1b[33;44m██▀▀▄▄▌▐░▒▓ │┃║ ─━═ ┼╋╬\x1b[0m ▏▕▔▁ ╭─╮╰─╯ ╱╲╳",
)
.as_bytes();

/// The block fill screens' three drawings, stacked: at 12, 16 and 24
/// pixels.
const BLOCK_FILL_TAKES: [Take; 3] = [Take::at(12), Take::at(16), Take::at(24)];

/// The block fill screen drawn in `fonts` at each of [`BLOCK_FILL_TAKES`],
/// named `name`. Each font maps every box line and block element, and the
/// font set's `glyph-source-box=font` and `glyph-source-block=font` lines
/// have them drawn from the font, not from vtium's sprites.
const fn block_fill(name: &'static str, desc: &'static str, fonts: InkFonts) -> Screen {
    Screen {
        font: FontKind::Ink {
            takes: &BLOCK_FILL_TAKES,
            spacing: None,
            fonts,
        },
        ..Screen::new(name, desc, BLOCK_FILL, 40, 5)
    }
}

const BLOCK_FILL_DEJAVU_DESC: &str = "Box lines and block elements drawn from DejaVu Sans Mono at 12, 16 and 24 pixels. The font maps all of them, and the test font set's `glyph-source-box=font` and `glyph-source-block=font` lines have the font draw them in place of vtium's sprites. The screen stacks full blocks three rows high beside `Égjy`, upper and lower half blocks, and boxes of light, heavy and double lines. Then come blocks, shades and lines in yellow on blue, eighths, rounded corners and diagonals. DejaVu Sans Mono draws its full block taller than its line, 20 units above its ascent and 29 below its descent. The helper maps the full block's ink onto the cell, and every box line and block element with it, and cuts their ink at the cell. Correct: at every size the stacked full blocks form one solid rectangle with no line between rows and no spill into the `Égjy` rows; each half block fills exactly its half; each line meets the next cell's line with no gap, across and down; the blue shows only around the yellow glyphs, never as a line between two blocks or two lines that meet.";

const BLOCK_FILL_IOSEVKA_DESC: &str = "The block-fill-dejavu screen drawn from Iosevka Term, in the scripts screens' font set with the same two `glyph-source` lines, at 12, 16 and 24 pixels. Iosevka Term draws its full block exactly from its descent to its ascent, so the size rule, which spans those with the cell's height less half a pixel, left the block short of the cell. Correct: the same as block-fill-dejavu, in Iosevka Term's narrower cells: solid stacked blocks, halves that fill their halves, and lines that meet from cell to cell.";

/// The `proportional` screen's text, 32 by 4 cells: W, i, m and the zero
/// mixed in words and in runs of each, the same in bold, and wide and
/// narrow letters on cells of their own backgrounds, with the cursor
/// hidden.
const PROPORTIONAL: &[u8] = concat!(
    "\x1b[?25l",
    "Wim 0 WiWi mmm 000 iii WWW Mx\r\n",
    "Swimming 100 km in 2024, Willow\r\n",
    "\x1b[1mBold WMW 0 im Willow\x1b[0m\r\n",
    "\x1b[44mW\x1b[0mi\x1b[41mW\x1b[0m \x1b[42mi\x1b[0mW\x1b[42mi\x1b[0m ",
    "\x1b[44mm\x1b[43m0\x1b[44mm\x1b[0m",
)
.as_bytes();

/// The `proportional` screen: [`PROPORTIONAL`] in Noto Sans CJK SC alone
/// ([`InkFonts::Proportional`]), drawn at 16 and 32 pixels.
const PROPORTIONAL_SCREEN: Screen = Screen {
    font: FontKind::Ink {
        takes: &AT_16_AND_32,
        spacing: None,
        fonts: InkFonts::Proportional,
    },
    ..Screen::new("proportional", PROPORTIONAL_DESC, PROPORTIONAL, 32, 4)
};

const PROPORTIONAL_DESC: &str = "A proportional text font as a font set's only source: Noto Sans CJK SC, whose Latin letters and digits each advance by a width of their own, drawn at 16 and 32 pixels, 32 by 4 cells each. The font does not mark itself fixed-pitch and its printable ASCII advances by many widths, so the font helper takes the cell as wide as its digit zero's advance at each height, rounded, not as wide as its W (ADR-1311 D1). The first row mixes W, i, m and the zero in words and in runs of each; the second is a sentence with digits; the third is bold; the fourth puts W, i, m and the zero on cells of their own backgrounds, blue, red, green and yellow, beside cells of the default background. Correct: every letter keeps its own size and shape, centred on its advance in its cell, nothing squeezed or drawn smaller; the zeros and the other digits each fill about their own cell; i stands narrow in the middle of its cell, with space on both sides; W and m are wider than the cell and their ink reaches past both edges into the cells beside them, drawn over those cells' backgrounds, and in the runs WWW and mmm the letters overlap one another; bold capitals overlap more; on the fourth row each colored cell's background fills exactly its own cell, and a W's ink reaches over its neighbours' backgrounds, where the cell's own glyph lies on top of the ink it receives (ADR-1302 D7); the words read as words, in about the font's own spacing.";

/// The ligatures screens' text: operators that Iosevka Term draws as its
/// ligatures, runs it does not join, and an arrow in two colors, with the
/// cursor hidden.
const LIGATURES: &[u8] = concat!(
    "\x1b[?25l",
    "a -> b => c != d === e\r\n",
    "f <= g >= h && i || j /* k */\r\n",
    "apart: ,- >, \x1b[38;2;255;110;110m-\x1b[38;2;120;210;120m>\x1b[0m",
)
.as_bytes();

/// The `ligatures` screen's two drawings, stacked: as written, and with
/// the cursor shown on the `!` of `!=`.
const LIGATURE_TAKES: [Take; 2] = [
    Take::at(crate::fonts::SCRIPTS_HEIGHT),
    Take {
        tail: b"\x1b[?25h\x1b[1;13H",
        ..Take::at(crate::fonts::SCRIPTS_HEIGHT)
    },
];

/// A screen of the ligatures text, 30 by 3 cells, drawn in the scripts frit
/// at 40 pixels in Iosevka Term's 16x40 cell once for each of `takes`, with
/// `font-ligatures` set as `on` says and the cursor's blink in its shown
/// phase.
const fn ligatures(
    name: &'static str,
    desc: &'static str,
    takes: &'static [Take],
    on: bool,
) -> Screen {
    Screen {
        font: FontKind::Ink {
            takes,
            spacing: None,
            fonts: InkFonts::Scripts,
        },
        ligatures: on,
        phase: crate::draw::Phase {
            cursor_on: true,
            blink_hidden: false,
            rapid_hidden: false,
        },
        ..Screen::new(name, desc, LIGATURES, 30, 3)
    }
}

const LIGATURES_DESC: &str = "With font-ligatures on, Iosevka Term at 40 pixels in its 16×40 cell draws ->, =>, !=, ===, <=, >=, ||, /* and */ as its ligatures, each across the cells of its characters, so every character keeps its column. The font does not join &&, ,- or >,, so each of their characters draws alone, and so does an arrow whose two characters differ in color. The second drawing shows the cursor on the ! of !=, which then draws as its two characters while the other ligatures stay joined (ADR-1308 D8).";

const LIGATURES_OFF_DESC: &str = "The ligatures screen's text with font-ligatures off: Iosevka Term at 40 pixels draws every character on its own, so ->, !=, === and the other operators show as their separate characters (ADR-1308 D8).";

/// The `scripts-indic` screen: the first sentence of the Universal
/// Declaration of Human Rights in Hindi, then in Bengali, as the
/// showcase's scripts scene writes them.
const SCRIPTS_INDIC: &[u8] = concat!(
    "सभी मनुष्यों को गौरव और अधिकारों के मामले में जन्मजात स्वतन्त्रता और समानता प्राप्त है ।\r\n",
    "সমস্ত মানুষ স্বাধীনভাবে সমান মর্যাদা এবং অধিকার নিয়ে জন্মগ্রহণ করে।",
)
.as_bytes();

const SCRIPTS_INDIC_DESC: &str = "The first sentence of the Universal Declaration of Human Rights in Hindi and in Bengali, as the showcase's scripts scene writes them, drawn in Iosevka Term's 16x40 cell at 40 pixels with Noto Sans Devanagari and Noto Sans Bengali behind it, 72 by 2 cells, so the Hindi line's 70 cells under ADR-1006's cluster widths fit on one row.";

/// The `scripts-arabic` screen: two right-to-left paragraphs, set by SCP
/// 2: the first sentence of the Universal Declaration of Human Rights in
/// Arabic, as the showcase's scripts scene writes it, and a line that
/// mixes directions, which names the Declaration by its Arabic title with
/// the Latin UDHR and the numbers 1 and 1948 inside it.
const SCRIPTS_ARABIC: &[u8] = concat!(
    "\x1b[2 k",
    "يولد جميع الناس أحرارًا متساوين في الكرامة والحقوق.\r\n",
    "المادة 1 من الإعلان العالمي لحقوق الإنسان (UDHR) لعام 1948.",
)
.as_bytes();

const SCRIPTS_ARABIC_DESC: &str = "Two right-to-left paragraphs, set by SCP 2, drawn in Iosevka Term's 16x40 cell at 40 pixels with Noto Sans Arabic behind it, 64 by 2 cells: the first sentence of the Universal Declaration of Human Rights in Arabic, as the showcase's scripts scene writes it, and Article 1 of the Declaration named by its Arabic title, with the Latin UDHR in brackets and the numbers 1 and 1948.";

/// The `frit-` screens' one drawing, at 32 pixels of text, which each font
/// set's own line spacing makes taller.
const AT_SHIPPED: [Take; 1] = [Take::at(crate::fonts::SHIPPED_HEIGHT)];

/// A screen 48 cells wide and `rows` high drawn in the shipped font set
/// `crate::fonts::SHIPPED_FRITS[frit]` ([`InkFonts::Shipped`]), as it
/// ships, at 32 pixels of text.
const fn shipped(
    frit: usize,
    name: &'static str,
    desc: &'static str,
    bytes: &'static [u8],
    rows: usize,
) -> Screen {
    Screen {
        font: FontKind::Ink {
            takes: &AT_SHIPPED,
            spacing: None,
            fonts: InkFonts::Shipped(crate::fonts::SHIPPED_FRITS[frit]),
        },
        ..Screen::new(name, desc, bytes, 48, rows)
    }
}

/// The `frit-arabic` screen: Arabic with every mark written, then Persian
/// and Urdu words with the letters those languages add, each line inside
/// a box of light lines that join from row to row.
const FRIT_ARABIC: &[u8] = concat!(
    "┌──────────────────────────────────────────────\r\n",
    "│ يُولَدُ جَمِيعُ النَّاسِ أَحْرَارًا مُتَسَاوِينَ فِي الْكَرَامَةِ\r\n",
    "│ فارسی: پدر، چای، ژاله، گل\r\n",
    "│ اردو: ٹوپی، ڈاک، پڑھنا، ہے\r\n",
    "└──────────────────────────────────────────────",
)
.as_bytes();

const FRIT_ARABIC_DESC: &str = "The shipped font set arabic at 32 pixels of text, with its 30 per cent of line spacing, 48 by 5 cells: the start of Article 1 of the Universal Declaration of Human Rights in Arabic with every vowel mark, shadda and tanween written, then Persian words with pe, che, zhe and gaf, and Urdu words with tte, ddal, rre, do-chashmi he and bari ye, each line in left-to-right paragraphs inside a box of light lines whose left side joins from row to row through the added rows.";

/// The `frit-hebrew` screen: the first verse of Genesis with its vowel
/// points and cantillation marks, and the start of Article 1 of the
/// Declaration with its vowel points, inside a box of light lines.
const FRIT_HEBREW: &[u8] = concat!(
    "┌──────────────────────────────────────────────\r\n",
    "│ בְּרֵאשִׁ֖ית בָּרָ֣א אֱלֹהִ֑ים אֵ֥ת הַשָּׁמַ֖יִם וְאֵ֥ת הָאָֽרֶץ׃\r\n",
    "│ כָּל בְּנֵי הָאָדָם נוֹלְדוּ בְּנֵי חוֹרִין\r\n",
    "└──────────────────────────────────────────────",
)
.as_bytes();

const FRIT_HEBREW_DESC: &str = "The shipped font set hebrew at 32 pixels of text, with its 10 per cent of line spacing, 48 by 4 cells: the first verse of Genesis with its vowel points and its cantillation marks above and below the letters, and the start of Article 1 of the Universal Declaration of Human Rights with its vowel points, each in a left-to-right paragraph inside a box of light lines whose left side joins from row to row.";

/// The `frit-indic` screen: a line in each script the font set names, with
/// vowel signs, reph and conjuncts, inside a box of light lines.
const FRIT_INDIC: &[u8] = concat!(
    "┌──────────────────────────────────────────────\r\n",
    "│ हिन्दी: धर्म कार्य क्षत्रिय शुद्ध कि की कु कू कृ\r\n",
    "│ বাংলা: কর্ম ক্ষমা স্ত্রী কু কূ\r\n",
    "│ ਪੰਜਾਬੀ: ਗੁਰਮੁਖੀ ਪ੍ਰੇਮ\r\n",
    "│ ગુજરાતી: ધર્મ ક્ષમા\r\n",
    "│ ଓଡ଼ିଆ: କର୍ମ କ୍ଷମା\r\n",
    "│ தமிழ்: க்ஷ கொ கை கூ\r\n",
    "│ తెలుగు: క్ష్మ స్త్రీ కృ\r\n",
    "│ ಕನ್ನಡ: ಕ್ಷ್ಮ ಸ್ತ್ರೀ ಕೃ\r\n",
    "│ മലയാളം: ക്ഷ്മ സ്ത്രീ\r\n",
    "│ සිංහල: භාෂාව ලංකා\r\n",
    "└──────────────────────────────────────────────",
)
.as_bytes();

const FRIT_INDIC_DESC: &str = "The shipped font set indic at 32 pixels of text, with its 40 per cent of line spacing, 48 by 12 cells: a line in each script the set names, Devanagari, Bengali, Gurmukhi, Gujarati, Odia, Tamil, Telugu, Kannada, Malayalam and Sinhala, each naming its language and then words with vowel signs above and below, reph and conjuncts, inside a box of light lines whose left side joins from row to row.";

/// The `frit-kannada-syllables` screen: Kannada syllables that Unicode's
/// grapheme rules cut into several clusters, joined across their cells,
/// and the same syllables split by a change of color or of style, inside
/// a box of light lines (ADR-1203).
const FRIT_KANNADA: &[u8] = concat!(
    "┌──────────────────────────────────────────────\r\n",
    "│ ಕ್ರ ರ್ಕ ಸ್ತ್ರೀ ಕನ್ನಡ ಕಾರ್ತ್ಸ್ನ್ಯ\r\n",
    "│ ಕ್\x1b[31mರ\x1b[m ಸ್\x1b[1mತ್\x1b[mರೀ ಕ\x1b[4mನ್ನ\x1b[mಡ\r\n",
    "└──────────────────────────────────────────────",
)
.as_bytes();

const FRIT_KANNADA_DESC: &str = "The shipped font set indic at 32 pixels of text, with its 40 per cent of line spacing, 48 by 4 cells: ka with ra, ra with ka, stree, kannada and kartsnya, each syllable shaped once and drawn across the cells of its clusters, with ra under ka, the reph over ka, stree as one stacked conjunct, na under na and the five consonants of rtsny stacked (ADR-1203); then ka with a red ra and sa with a bold ta drawn split, each cluster on its own with its virama showing, and kannada with its na-na underlined and still joined, inside a box of light lines whose left side joins from row to row.";

/// The `frit-thai-lao` screen: Thai and Lao with vowels and tone marks
/// stacked above and below, inside a box of light lines.
const FRIT_THAI_LAO: &[u8] = concat!(
    "┌──────────────────────────────────────────────\r\n",
    "│ ภาษาไทย: ผู้ใหญ่ กี่ ปู่ น้ำ ฎุ ฏู\r\n",
    "│ มนุษย์ทั้งหลายเกิดมามีอิสระและเสมอภาคกัน\r\n",
    "│ ພາສາລາວ: ກີ່ ຜູ້ ນ້ຳ\r\n",
    "│ ມະນຸດທັງຫຼາຍເກີດມາມີສິດເສລີພາບ\r\n",
    "└──────────────────────────────────────────────",
)
.as_bytes();

const FRIT_THAI_LAO_DESC: &str = "The shipped font set thai-lao at 32 pixels of text, with its 25 per cent of line spacing, 48 by 6 cells: Thai words with a vowel and a tone mark stacked over one consonant and vowels under consonants that have a tail below, the start of Article 1 of the Universal Declaration of Human Rights in Thai, then Lao words with stacked marks and the start of the same article in Lao, inside a box of light lines whose left side joins from row to row.";

/// The `frit-vietnamese` screen: a Vietnamese sentence, then lowercase
/// letters with descenders over capitals whose two marks stand above the
/// line, inside a box of light lines, and under the box two letters
/// precomposed and then decomposed.
const FRIT_VIETNAMESE: &[u8] = concat!(
    "┌──────────────────────────────────────────────\r\n",
    "│ Tất cả mọi người sinh ra đều được tự do\r\n",
    "│ gjpqy ặ ộ ỵ ỹ ợ ự\r\n",
    "│ ẤẦẨẪẬ ẮẰẲẴẶ ẾỀỂỄỆ ỐỒỔỖỘ ỚỜỞỠỢ ỨỪỬỮỰ\r\n",
    "└──────────────────────────────────────────────\r\n",
    "  Ấ ộ  A\u{302}\u{301} o\u{323}\u{302}",
)
.as_bytes();

const FRIT_VIETNAMESE_DESC: &str = "The shipped font set vietnamese at 32 pixels of text, with its 25 per cent of line spacing, 48 by 6 cells: the start of Article 1 of the Universal Declaration of Human Rights in Vietnamese, lowercase letters with descenders and with marks below, then capitals whose vowel mark and tone mark stack above the line under that row, inside a box of light lines whose left side joins from row to row, and below the box Ấ and ộ written first as one precomposed character each and then as a letter and its two combining marks, which draw alike.";

/// The Han characters whose forms differ by region, which each CJK
/// `frit-` screen draws first, so the screens show the same characters in
/// each region's forms.
macro_rules! regional_han {
    () => {
        "│ 直 骨 刃 写 角 次 化 今 令 器\r\n"
    };
}

/// The `frit-cjk-jp` screen: the Han characters whose forms differ by
/// region, Japanese with kana and full-width punctuation, the start of
/// Article 1 of the Declaration in Japanese, and Latin letters with
/// descenders beside Han, inside a box of light lines.
const FRIT_CJK_JP: &[u8] = concat!(
    "┌──────────────────────────────────────────────\r\n",
    regional_han!(),
    "│ 日本語：ひらがな、カタカナ、漢字。\r\n",
    "│ すべての人間は、生まれながらにして自由であり\r\n",
    "│ gjpqy ÁÉ 漢字 gjpqy\r\n",
    "└──────────────────────────────────────────────",
)
.as_bytes();

const FRIT_CJK_JP_DESC: &str = "The shipped font set cjk-jp at 32 pixels of text, with no line spacing, 48 by 6 cells: ten Han characters whose forms differ by region, 直 骨 刃 写 角 次 化 今 令 器, in Noto Sans CJK JP's Japanese forms, then Japanese with hiragana, katakana and full-width punctuation set low in its cells, the start of Article 1 of the Universal Declaration of Human Rights in Japanese, and Latin letters with descenders and accented capitals from Noto Sans Mono beside two Han characters on one baseline, each wide character across two cells, inside a box of light lines whose left side joins from row to row.";

/// The `frit-cjk-tc` screen: the Han characters whose forms differ by
/// region, Traditional Chinese with bopomofo and full-width punctuation,
/// the start of Article 1 of the Declaration in Traditional Chinese, and
/// Latin letters with descenders beside Han, inside a box of light lines.
const FRIT_CJK_TC: &[u8] = concat!(
    "┌──────────────────────────────────────────────\r\n",
    regional_han!(),
    "│ 繁體中文：注音符號 ㄅㄆㄇㄈ，標點。\r\n",
    "│ 人人生而自由，在尊嚴和權利上一律平等。\r\n",
    "│ gjpqy ÁÉ 漢字 gjpqy\r\n",
    "└──────────────────────────────────────────────",
)
.as_bytes();

const FRIT_CJK_TC_DESC: &str = "The shipped font set cjk-tc at 32 pixels of text, with no line spacing, 48 by 6 cells: ten Han characters whose forms differ by region, 直 骨 刃 写 角 次 化 今 令 器, in Noto Sans CJK TC's Taiwanese forms, then Traditional Chinese with bopomofo and full-width punctuation centred in its cells, the start of Article 1 of the Universal Declaration of Human Rights in Traditional Chinese, and Latin letters with descenders and accented capitals from Noto Sans Mono beside two Han characters on one baseline, each wide character across two cells, inside a box of light lines whose left side joins from row to row.";

/// The `frit-cjk-kr` screen: the Han characters whose forms differ by
/// region, Korean with Hangul and its letters, the start of Article 1 of
/// the Declaration in Korean, and Latin letters with descenders beside
/// Hangul and Han, inside a box of light lines.
const FRIT_CJK_KR: &[u8] = concat!(
    "┌──────────────────────────────────────────────\r\n",
    regional_han!(),
    "│ 한국어: 한글 ㄱㄴㄷ ㅏㅑㅓ 漢字\r\n",
    "│ 모든 인간은 태어날 때부터 자유로우며\r\n",
    "│ gjpqy ÁÉ 한글 漢字 gjpqy\r\n",
    "└──────────────────────────────────────────────",
)
.as_bytes();

const FRIT_CJK_KR_DESC: &str = "The shipped font set cjk-kr at 32 pixels of text, with no line spacing, 48 by 6 cells: ten Han characters whose forms differ by region, 直 骨 刃 写 角 次 化 今 令 器, in Noto Sans CJK KR's Korean forms, then Korean in Hangul syllables, Hangul letters and Han, the start of Article 1 of the Universal Declaration of Human Rights in Korean, and Latin letters with descenders and accented capitals from Noto Sans Mono beside Hangul and Han on one baseline, each wide character across two cells, inside a box of light lines whose left side joins from row to row.";

#[test]
fn the_vga_screen_fits_every_cp437_shade_line_and_block() {
    let screen = FONT_SET_CASES
        .iter()
        .map(|case| &case.screen)
        .find(|s| s.name == "ansi-ibm-vga-9x16")
        .expect("a screen for the VGA font set of ANSI art");
    let sample = std::str::from_utf8(screen.bytes).expect("UTF-8");
    assert_eq!(sample.lines().count(), screen.rows);
    for line in sample.lines() {
        assert_eq!(line.chars().count(), screen.cols);
    }
    // Every shade, line and block of code page 437: its bytes B0 through DF,
    // 16 to a row, as Unicode's CP437.TXT maps them
    // (https://www.unicode.org/Public/MAPPINGS/VENDORS/MICSFT/PC/CP437.TXT).
    let drawing = [
        "░▒▓│┤╡╢╖╕╣║╗╝╜╛┐",
        "└┴┬├─┼╞╟╚╔╩╦╠═╬╧",
        "╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀",
    ];
    for ch in drawing.iter().flat_map(|row| row.chars()) {
        assert!(sample.contains(ch), "missing {ch}");
    }
}
