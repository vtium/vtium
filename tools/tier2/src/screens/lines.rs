//! The line size screens and the sized run screens: double-width and
//! double-height lines (DECDWL, DECDHL), and kitty's sized runs (OSC 66),
//! each in unifont and in the outline test font set, with decorations,
//! cursors, emoji, marks, shaped scripts, the characters vtium draws itself
//! and Powerline's symbols on lines of each size.

use super::Case;
use super::font_sets::scripts;
use super::ink::AT_16_AND_32;
use super::outline::outline;
use crate::draw::{Emoji, FontKind, InkFonts, Screen};

/// The line size screens and the sized run screens.
pub(super) const LINE_CASES: &[Case] = &[
    // the line size screens (DECDWL, DECDHL, DECSWL), each in unifont, a
    // bitmap font whose glyphs double each pixel, and in the outline test
    // font set
    Case {
        screen: Screen::new("lines-dwl-unifont", LINES_DWL_DESC, LINES_DWL, 32, 4),
    },
    Case {
        screen: outline("lines-dwl", LINES_DWL_DESC, LINES_DWL, 32, 4),
    },
    Case {
        screen: Screen::new("lines-dhl-unifont", LINES_DHL_DESC, LINES_DHL, 24, 4),
    },
    Case {
        screen: outline("lines-dhl", LINES_DHL_DESC, LINES_DHL, 24, 4),
    },
    Case {
        screen: Screen::new("lines-deco-unifont", LINES_DECO_DESC, LINES_DECO, 48, 4),
    },
    Case {
        screen: outline("lines-deco", LINES_DECO_DESC, LINES_DECO, 48, 4),
    },
    Case {
        screen: Screen {
            selection: Some(((4, 0), (6, 2))),
            ..Screen::new("lines-mixed-unifont", LINES_MIXED_DESC, LINES_MIXED, 26, 6)
        },
    },
    Case {
        screen: Screen {
            selection: Some(((4, 0), (6, 2))),
            ..outline("lines-mixed", LINES_MIXED_DESC, LINES_MIXED, 26, 6)
        },
    },
    lines_cursor(
        ("lines-cursor-dwl-unifont", LINES_CURSOR_DWL_DESC),
        LINES_CURSOR_DWL,
        b"\x1b[1;5H\x1b[2 q\x1b[?25h",
        FontKind::Unifont,
    ),
    lines_cursor(
        ("lines-cursor-dwl", LINES_CURSOR_DWL_DESC),
        LINES_CURSOR_DWL,
        b"\x1b[1;5H\x1b[2 q\x1b[?25h",
        LINES_OUTLINE,
    ),
    lines_cursor(
        ("lines-cursor-dhl-top-unifont", LINES_CURSOR_DHL_TOP_DESC),
        LINES_CURSOR_DHL,
        b"\x1b[1;5H\x1b[6 q\x1b[?25h",
        FontKind::Unifont,
    ),
    lines_cursor(
        ("lines-cursor-dhl-top", LINES_CURSOR_DHL_TOP_DESC),
        LINES_CURSOR_DHL,
        b"\x1b[1;5H\x1b[6 q\x1b[?25h",
        LINES_OUTLINE,
    ),
    lines_cursor(
        (
            "lines-cursor-dhl-bottom-unifont",
            LINES_CURSOR_DHL_BOTTOM_DESC,
        ),
        LINES_CURSOR_DHL,
        b"\x1b[2;5H\x1b[4 q\x1b[?25h",
        FontKind::Unifont,
    ),
    lines_cursor(
        ("lines-cursor-dhl-bottom", LINES_CURSOR_DHL_BOTTOM_DESC),
        LINES_CURSOR_DHL,
        b"\x1b[2;5H\x1b[4 q\x1b[?25h",
        LINES_OUTLINE,
    ),
    // the sized run screens (kitty's text sizing protocol, OSC 66), each in
    // unifont, a bitmap font whose pixels multiply by whole factors, and in
    // the outline test font set
    Case {
        screen: Screen::new("runs-scale-unifont", RUNS_SCALE_DESC, RUNS_SCALE, 40, 10),
    },
    Case {
        screen: outline("runs-scale", RUNS_SCALE_DESC, RUNS_SCALE, 40, 10),
    },
    Case {
        screen: Screen::new(
            "runs-fraction-unifont",
            RUNS_FRACTION_DESC,
            RUNS_FRACTION,
            40,
            6,
        ),
    },
    Case {
        screen: outline("runs-fraction", RUNS_FRACTION_DESC, RUNS_FRACTION, 40, 6),
    },
    Case {
        screen: Screen::new(
            "runs-decorations-unifont",
            RUNS_DECORATIONS_DESC,
            RUNS_DECORATIONS,
            40,
            10,
        ),
    },
    Case {
        screen: outline(
            "runs-decorations",
            RUNS_DECORATIONS_DESC,
            RUNS_DECORATIONS,
            40,
            10,
        ),
    },
    // the line size screens for the characters that are not plain text:
    // color emoji, marks, Arabic, Indic syllables, the sprites vtium draws
    // itself, and Powerline's symbols, each on a line of the normal size, a
    // double-width line and a double-height pair
    Case {
        screen: outline("lines-emoji", LINES_EMOJI_DESC, LINES_EMOJI, 36, 4),
    },
    Case {
        screen: outline("lines-marks", LINES_MARKS_DESC, LINES_MARKS, 30, 4),
    },
    Case {
        screen: outline("lines-arabic", LINES_ARABIC_DESC, LINES_ARABIC, 24, 4),
    },
    Case {
        screen: scripts("lines-indic", LINES_INDIC_DESC, LINES_INDIC, (28, 4)),
    },
    Case {
        screen: outline("lines-graphics", LINES_GRAPHICS_DESC, LINES_GRAPHICS, 30, 5),
    },
    Case {
        screen: Screen::new(
            "lines-graphics-unifont",
            LINES_GRAPHICS_DESC,
            LINES_GRAPHICS,
            30,
            5,
        ),
    },
    Case {
        screen: Screen {
            font: FontKind::Ink {
                takes: &AT_16_AND_32,
                spacing: None,
                fonts: InkFonts::Merged { extra: "" },
            },
            ..Screen::new(
                "lines-powerline",
                LINES_POWERLINE_DESC,
                LINES_POWERLINE,
                32,
                4,
            )
        },
    },
];

/// The `lines-dwl` screens: a line of the normal size, two double-width
/// lines (DECDWL, `ESC # 6`), one of them with colors, reverse video and
/// a wide character, then a line of the normal size again.
const LINES_DWL: &[u8] = concat!(
    "A normal line, for its size\r\n",
    "\x1b#6Double wide AaGg\r\n",
    "\x1b#6\x1b[31mred\x1b[0m \x1b[30;42mgreen\x1b[0m \x1b[7mrev\x1b[0m 中\r\n",
    "A normal line again",
)
.as_bytes();

const LINES_DWL_DESC: &str = "Two double-width lines (DECDWL, ESC # 6) between two lines of the normal size, 32 by 4 cells. The second line reads Double wide AaGg. The third reads red, green on a green background, rev in reverse video, and the wide character 中. Correct: each character on the two middle lines twice as wide as on the normal lines and as tall, each pixel of its glyph doubled sideways; the wide character across four cells; colors and reverse video covering both cells of each character; the normal lines unchanged.";

/// The `runs-scale` screens: sized runs (OSC 66) at scales 2, 3 and 7,
/// a wide character and a word in one block, and a run in colors. The
/// run of scale 7 starts on the fourth row, so its block fits the screen.
const RUNS_SCALE: &[u8] = concat!(
    "Scale 1 \x1b]66;s=2;Ag\x07 \x1b]66;s=3;Ag\x07 \x1b]66;s=2;\u{4e2d}\x07",
    "\x1b]66;s=2:w=3;Big\x07",
    "\x1b[4;1H\x1b]66;s=7;R\x07 ",
    "\x1b[31;47m\x1b]66;s=2;Red\x07\x1b[0m done",
)
.as_bytes();

const RUNS_SCALE_DESC: &str = "Sized runs (kitty's text sizing protocol, OSC 66), 40 by 10 cells. The top row reads Scale 1 at the normal size, then A and g at scale 2, each across 2 by 2 cells, A and g at scale 3, each across 3 by 3 cells, the wide character 中 at scale 2 across 4 by 2 cells, and the word Big at scale 2 in one block of 6 by 2 cells. From the fourth row, R at scale 7 across 7 by 7 cells, then Red at scale 2 in red on a light gray background, then done at the normal size. Correct: each run's letters s times as wide and as tall as at the normal size, filling their blocks; in unifont each pixel of the glyph repeated as a square of s by s pixels; Big as wide as its 6 cells; the colors covering every cell of the red run; the normal text unchanged.";

/// The `runs-fraction` screens: text at a fraction of its run's scale,
/// at each vertical and horizontal alignment, half-size text that fits
/// two letters in a cell, and text wider than its block.
const RUNS_FRACTION: &[u8] = concat!(
    "\x1b]66;s=2:n=1:d=2:v=0:h=0;T\x07|",
    "\x1b]66;s=2:n=1:d=2:v=2:h=2;M\x07|",
    "\x1b]66;s=2:n=1:d=2:v=1:h=1;B\x07|",
    "\x1b]66;s=3:n=2:d=3:v=1:h=0;b\x07|",
    "\x1b]66;s=3:n=1:d=3:v=2:h=2:w=2;mid\x07|",
    "\x1b[4;1H",
    "\x1b]66;n=1:d=2:w=1;Ha\x07\x1b]66;n=1:d=2:w=1;lf\x07 half; ",
    "\x1b]66;n=1:d=2:v=1:w=1;sb\x07 sub; ",
    "\x1b]66;w=2;Squeezed\x07 fits",
)
.as_bytes();

const RUNS_FRACTION_DESC: &str = "Sized runs drawn at a fraction of their scale (OSC 66 with n and d), 40 by 6 cells, each block followed by a bar. The top rows hold T, M and B at half of scale 2, each the normal size inside a block of 2 by 2 cells: T at the top left, M in the middle, B at the bottom right. Then b at two thirds of scale 3, twice the normal size at the bottom left of a 3 by 3 block, and mid at a third of scale 3, the normal size, in the middle of a block of 6 by 3 cells. On the fourth row, Half at half size, two letters in each of two cells along the top of the row, then the word half; sb at half size in one cell along the bottom of the row, then the word sub; and Squeezed in a block of 2 cells, drawn smaller until it fits. At that size its letters cannot be read, so Squeezed is a minimum alignment check: it stands on the row's baseline. Correct: each fraction's text at n/d of its scale, placed in its block where v and h say; half-size letters two to a cell; Squeezed narrow, inside its 2 cells, standing on the row's baseline.";

/// The `runs-decorations` screens: sized runs (OSC 66) under each
/// underline style, a strike-through and an overline, which scale with the
/// run's text; a run that mixes text with a color emoji; and a run with a
/// curly underline across three cells of a double-width line.
const RUNS_DECORATIONS: &[u8] = concat!(
    "\x1b[4m\x1b]66;s=2;Ag\x07\x1b[m ",
    "\x1b[4:3;58:5:1m\x1b]66;s=2;Ag\x07\x1b[m ",
    "\x1b[9m\x1b]66;s=2;Ag\x07\x1b[m ",
    "\x1b[53m\x1b]66;s=2;Ag\x07\x1b[m",
    "\x1b[3;1H\x1b[4:2m\x1b]66;s=3;D\x07\x1b[m ",
    "\x1b[4:4m\x1b]66;s=3;o\x07\x1b[m ",
    "\x1b[4:5m\x1b]66;s=3;d\x07\x1b[m",
    "\x1b[3;14H\x1b]66;s=2:w=4;Hi \u{1f389}\x07",
    "\x1b[7;1H\x1b#6\x1b[4:3m\x1b]66;w=3;abc\x07\x1b[m",
    "\x1b[8;1H\x1b[4;9;53;31m\x1b]66;s=2:w=3;All\x07\x1b[m",
)
.as_bytes();

const RUNS_DECORATIONS_DESC: &str = "Sized runs (OSC 66) with decorations, 40 by 10 cells. The top two rows hold Ag at scale 2 four times: underlined, with a red curly underline, struck through, and overlined. From the third row, D, o and d at scale 3 with a double, a dotted and a dashed underline, and beside them Hi and a party popper emoji at scale 2 in one block of 8 by 2 cells. The seventh row is a double-width line holding abc in a run 3 cells wide with a curly underline. The last two rows hold All at scale 2 in red, underlined, struck through and overlined. Correct: each decoration as thick as the scale times its normal thickness, the underline under the block's bottom row, the strike through the block's middle and the overline over its top row, with no line across the middle of any letter; the curly, dotted and dashed underlines keeping their shape at the larger size; the emoji in its own colors beside the text; the curly underline on the double-width line unbroken under all three cells.";

/// The `lines-dhl` screens: two double-height pairs (DECDHL, `ESC # 3`
/// on the top line and `ESC # 4` on the bottom line), the second with
/// colors and a wide character.
const LINES_DHL: &[u8] = concat!(
    "\x1b#3Tall AaGg\r\n",
    "\x1b#4Tall AaGg\r\n",
    "\x1b#3\x1b[33mGold\x1b[0m \x1b[37;44m中\x1b[0m\r\n",
    "\x1b#4\x1b[33mGold\x1b[0m \x1b[37;44m中\x1b[0m",
)
.as_bytes();

const LINES_DHL_DESC: &str = "Two double-height pairs (DECDHL), 24 by 4 cells: each top line set by ESC # 3 and each bottom line by ESC # 4, with the same text on both lines of a pair. The first pair reads Tall AaGg. The second reads Gold in yellow and the wide character 中 in white on blue. Correct: each character twice as wide and twice as tall as at the normal size, each pixel of its glyph doubled both ways, its upper half on the top line and its lower half on the bottom line, joining with no gap or overlap; the wide character across four cells of each line; the blue background covering both lines of its cells.";

/// The `lines-deco` screens: each underline style, strike-through and
/// overline on a line of the normal size, a double-width line and a
/// double-height pair.
macro_rules! lines_deco_text {
    () => {
        "\x1b[4mund\x1b[4:2mdbl\x1b[4:3mcur\x1b[4:4mdot\x1b[4:5mdsh\x1b[0m \x1b[9mstr\x1b[0m \x1b[53mov\x1b[0m"
    };
}

const LINES_DECO: &[u8] = concat!(
    lines_deco_text!(),
    "\r\n\x1b#6",
    lines_deco_text!(),
    "\r\n\x1b#3",
    lines_deco_text!(),
    "\r\n\x1b#4",
    lines_deco_text!(),
)
.as_bytes();

const LINES_DECO_DESC: &str = "The decorations on lines of double size, 48 by 4 cells: each line holds und with a single underline, dbl with a double underline, cur with a curly one, dot with a dotted one, dsh with a dashed one, str with a strike-through, and ov with an overline. The first line has the normal size, the second double width, and the last two are a double-height pair. Correct: on the double-width line each line twice as long and as thick as on the normal line, each dot, dash and wave twice as long; on the double-height pair each line also twice as thick, the underlines on the bottom line, the overline on the top line, and the strike-through where the doubled glyph's middle lies, each in the same place against its doubled letters as on the normal line.";

/// The `lines-mixed` screens: every size on one screen, and a selection
/// across lines of three sizes.
const LINES_MIXED: &[u8] = concat!(
    "Normal size: AaGg 0123\r\n",
    "\x1b#6Double width\r\n",
    "\x1b#3Double height\r\n",
    "\x1b#4Double height\r\n",
    "\x1b#6\x1b#5Set back to normal\r\n",
    "Normal size: AaGg 0123",
)
.as_bytes();

const LINES_MIXED_DESC: &str = "Every line size on one screen, 26 by 6 cells, with a selection from the fifth cell of the first line to the seventh cell of the third. The lines are a normal line, a double-width line, a double-height pair, a line set to double width and then back to the normal size by ESC # 5 (DECSWL), and a normal line. Correct: each line at its own size, each character on the double-size lines twice as wide; the double-height pair joined into one tall line; the line set back drawn at the normal size; the selection's colors on the cells it holds, each double-size cell across both of its display cells. The selection ends on the doubled b, which the seventh and eighth cells of the third line show, and both lines of the double-height pair show Doub selected, in its upper and lower halves.";

/// The `lines-cursor-` screens: a cursor on a line of each size.
const LINES_CURSOR_DWL: &[u8] = b"\x1b#6Cursor\r\nnormal size";
const LINES_CURSOR_DHL: &[u8] = b"\x1b#3Cursor\r\n\x1b#4Cursor";

const LINES_CURSOR_DWL_DESC: &str = "A block cursor on a double-width line, 16 by 2 cells: the first line reads Cursor at double width with the cursor on its o, and the second line reads normal size at the normal size. Correct: the block covers both display cells of the o, twice as wide as a cell of the normal line, with the o inside it in the background's color.";

const LINES_CURSOR_DHL_TOP_DESC: &str = "A bar cursor on the top line of a double-height pair, 16 by 2 cells: both lines read Cursor, and the cursor stands on the o of the top line. Correct: the cursor covers the whole doubled o. The bar is twice as thick as at the normal size and runs down both lines at the left edge of the o's cells, with the doubled o still drawn beside the bar, as a letter is under a bar cursor on a line of the normal size.";

const LINES_CURSOR_DHL_BOTTOM_DESC: &str = "An underline cursor on the bottom line of a double-height pair, 16 by 2 cells: both lines read Cursor, and the cursor stands on the o of the bottom line. Correct: the cursor covers the whole doubled o, so the underline lies under its lower half, twice as wide and twice as thick as at the normal size, along the bottom of the o's cells on the bottom line. The top line shows the o's upper half with no cursor mark, since an underline lies under the whole character.";

/// A line size screen of 16 by 2 cells in `font`, whose cursor `tail`
/// shapes and places after the bytes, drawn in the cursor's on phase.
const fn lines_cursor(
    (name, desc): (&'static str, &'static str),
    bytes: &'static [u8],
    tail: &'static [u8],
    font: FontKind,
) -> Case {
    Case {
        screen: Screen {
            font,
            tail,
            phase: crate::draw::Phase {
                cursor_on: true,
                blink_hidden: false,
                rapid_hidden: false,
            },
            ..Screen::new(name, desc, bytes, 16, 2)
        },
    }
}

/// The outline test font set's font, for the line size screens.
const LINES_OUTLINE: FontKind = FontKind::Outline {
    emoji: Emoji::Color,
    spacing: None,
};

/// The `lines-emoji` screen: color emoji on each line size, a single
/// emoji, a heart with U+FE0F and a thumb with a skin tone among them.
const LINES_EMOJI: &[u8] = concat!(
    "Emoji \u{1f600} \u{1f525} \u{2764}\u{fe0f} \u{1f44d}\u{1f3fd}\r\n",
    "\x1b#6Emoji \u{1f600} \u{1f525} \u{2764}\u{fe0f} \u{1f44d}\u{1f3fd}\r\n",
    "\x1b#3Emoji \u{1f600} \u{1f525} \u{2764}\u{fe0f} \u{1f44d}\u{1f3fd}\r\n",
    "\x1b#4Emoji \u{1f600} \u{1f525} \u{2764}\u{fe0f} \u{1f44d}\u{1f3fd}",
)
.as_bytes();

const LINES_EMOJI_DESC: &str = "Color emoji on lines of double size, 36 by 4 cells, in the outline test font set with Noto Color Emoji. Each line reads Emoji, then a grinning face, a fire, a red heart written as U+2764 with U+FE0F, and a thumbs up with a medium skin tone. The first line has the normal size, the second double width, and the last two are a double-height pair. Correct: on the double-width line each emoji is twice as wide as on the normal line and as tall, drawn by the font helper at that size, so its edges stay smooth and show no square steps of doubled pixels. On the double-height pair each emoji is twice as wide and twice as tall, its upper half on the top line and its lower half on the bottom line, joining with no gap. The heart and the toned thumb draw as one emoji each, as on the normal line.";

/// The `lines-marks` screen: letters with combining marks on each line
/// size, one mark above, one below, and two stacked.
const LINES_MARKS: &[u8] = concat!(
    "e\u{301} a\u{308} o\u{302} q\u{323} A\u{30a} n\u{303} E\u{323}\u{302}\r\n",
    "\x1b#6e\u{301} a\u{308} o\u{302} q\u{323} A\u{30a} n\u{303} E\u{323}\u{302}\r\n",
    "\x1b#3e\u{301} a\u{308} o\u{302} q\u{323} A\u{30a} n\u{303} E\u{323}\u{302}\r\n",
    "\x1b#4e\u{301} a\u{308} o\u{302} q\u{323} A\u{30a} n\u{303} E\u{323}\u{302}",
)
.as_bytes();

const LINES_MARKS_DESC: &str = "Letters with combining marks on lines of double size, 30 by 4 cells, in the outline test font set: e with an acute accent, a with a diaeresis, o with a circumflex, q with a dot below, A with a ring, n with a tilde, and E with a dot below and a circumflex, each written as the letter and its marks. The first line has the normal size, the second double width, and the last two are a double-height pair. Correct: each letter and its marks are shaped as one character by the font helper at the line's size, so the marks sit on their letter as on the normal line, with smooth edges and no square steps of doubled pixels. On the double-width line each is twice as wide and as tall. On the double-height pair each is twice as wide and twice as tall, the marks above on the top line, the dots below on the bottom line.";

/// The `lines-arabic` screen: Arabic words on each line size, with the
/// lam-alef ligature and letters carrying vowel marks.
const LINES_ARABIC: &[u8] = concat!(
    "سلام مَرْحَبًا\r\n",
    "\x1b#6سلام مَرْحَبًا\r\n",
    "\x1b#3سلام مَرْحَبًا\r\n",
    "\x1b#4سلام مَرْحَبًا",
)
.as_bytes();

const LINES_ARABIC_DESC: &str = "Arabic on lines of double size, 24 by 4 cells, in the outline test font set with Noto Sans Arabic, in left-to-right paragraphs: the word salam, whose lam and alef draw as one ligature, and the word marhaban with its vowel marks, sukun and tanween written. The first line has the normal size, the second double width, and the last two are a double-height pair. Correct: on every line the letters join into words as on the normal line, the lam-alef ligature spans its two letters' cells, and each mark sits on its letter. The font helper draws each joined form at the line's size, so the strokes stay smooth, twice as wide on the double-width line, and twice as wide and twice as tall on the double-height pair, split across its two lines.";

/// The `lines-indic` screen: Hindi and Bengali words on each line size,
/// with conjuncts, vowel signs and a reph.
const LINES_INDIC: &[u8] = concat!(
    "नमस्ते क्षत्रिय র্ক্ষ\r\n",
    "\x1b#6नमस्ते क्षत्रिय র্ক্ষ\r\n",
    "\x1b#3नमस्ते क्षत्रिय র্ক্ষ\r\n",
    "\x1b#4नमस्ते क्षत्रिय র্ক্ষ",
)
.as_bytes();

const LINES_INDIC_DESC: &str = "Indic syllables on lines of double size, 28 by 4 cells, in the scripts font set at 40 pixels, Iosevka Term's 16x40 cell with Noto Sans Devanagari and Noto Sans Bengali behind it: the Hindi words namaste and kshatriya, then a Bengali syllable with a reph over a conjunct. The first line has the normal size, the second double width, and the last two are a double-height pair. Correct: each syllable joins as on the normal line, its conjuncts formed, its vowel signs before, above and after their consonants, and the reph above. The font helper shapes each syllable at the line's size, so the strokes stay smooth, twice as wide on the double-width line, and twice as wide and twice as tall on the double-height pair, its upper half on the top line and its lower half on the bottom line.";

/// The `lines-graphics` screens: DEC special graphics, box drawing and
/// blocks, which vtium draws itself, on each line size.
const LINES_GRAPHICS: &[u8] = concat!(
    "\x1b(0lqwqk\x1b(B \u{2580}\u{2584}\u{2588}\u{2591}\u{2593} \u{2554}\u{2550}\u{2557}\u{256d}\u{2500}\u{256e}\r\n",
    "\x1b#6\x1b(0lqwqk\x1b(B \u{2580}\u{2584}\u{2588}\u{2591}\u{2593}\r\n",
    "\x1b#6\x1b(0mqvqj\x1b(B \u{255a}\u{2550}\u{255d}\u{2570}\u{2500}\u{256f}\r\n",
    "\x1b#3\x1b(0tqnqu\x1b(B \u{2580}\u{2584}\u{2588}\u{2591}\u{2593} \u{2502}\u{2503}\r\n",
    "\x1b#4\x1b(0tqnqu\x1b(B \u{2580}\u{2584}\u{2588}\u{2591}\u{2593} \u{2502}\u{2503}",
)
.as_bytes();

const LINES_GRAPHICS_DESC: &str = "The characters vtium draws itself on lines of double size, 30 by 5 cells: box corners and lines from the DEC special graphics set, chosen by ESC ( 0, then blocks and shades, then double and rounded box drawing. The first line has the normal size. The second and third are double-width lines whose box lines meet to close the top and the bottom of a box. The last two are a double-height pair with crossing lines, blocks, and a light and a heavy vertical line. Correct: vtium draws each character again in the doubled cell instead of doubling its pixels. On the double-width lines a light line is as thin as on the normal line, and the vertical lines of the two lines meet. On the double-height pair a light line is twice as thick, as for a cell twice as tall, and each vertical line runs through both lines with no gap. Every horizontal line joins the next cell's, and each block fills its doubled cell to the edges.";

/// The `lines-powerline` screen: a prompt of Powerline separators on each
/// line size, in the merged font set whose symbol font holds them.
const LINES_POWERLINE: &[u8] = concat!(
    "\x1b[30;44m vt \x1b[34;42m\u{e0b0}\x1b[30m src \x1b[32;49m\u{e0b0}\x1b[0m \u{e0b1} \u{e0b2}\r\n",
    "\x1b#6\x1b[30;44m vt \x1b[34;42m\u{e0b0}\x1b[30m src \x1b[32;49m\u{e0b0}\x1b[0m \u{e0b1}\r\n",
    "\x1b#3\x1b[30;44m vt \x1b[34;42m\u{e0b0}\x1b[30m src \x1b[32;49m\u{e0b0}\x1b[0m \u{e0b1}\r\n",
    "\x1b#4\x1b[30;44m vt \x1b[34;42m\u{e0b0}\x1b[30m src \x1b[32;49m\u{e0b0}\x1b[0m \u{e0b1}",
)
.as_bytes();

const LINES_POWERLINE_DESC: &str = "Powerline separators on lines of double size, 32 by 4 cells, in the merged font set, DejaVu Sans Mono with the symbol test font behind it for the Private Use Area, drawn at 16 and at 32 pixels and stacked. Each line is a prompt of two colored segments, vt and src, each closed by a solid separator, then a thin separator. The first line has the normal size, the second double width, and the last two are a double-height pair. Correct: the font helper fits each separator to its doubled cell, so on every line a separator runs from the cell's top to its bottom and its point meets the next segment's color with no gap. The separators are twice as wide on the double-width line, and twice as wide and twice as tall on the double-height pair, split across its two lines.";
