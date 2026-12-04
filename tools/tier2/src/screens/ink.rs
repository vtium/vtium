//! The ink screens: glyphs whose ink reaches past their cell, accents,
//! marks, italics and wide characters on backgrounds that alternate from
//! cell to cell, drawn in the ink test font at many heights, then each on a
//! 1-bit display, in DejaVu Sans Mono, and in DejaVu Sans Mono on a 1-bit
//! display. The takes these screens and others share live here too.
//!
//! References:
//! - ADR-1306 D1: ink that reaches up and down past its cell.

use vtium_render::Depth;

use super::Case;
use super::outline::SPACED_30;
use crate::draw::{FontKind, InkFonts, Screen, Take};
use crate::pictures;

/// The ink screens' takes: every cell height from 12 to 32 pixels, each
/// with nothing fed after the bytes, then `more`. `N` is 21 more than `M`.
const fn sweep<const M: usize, const N: usize>(more: [Take; M]) -> [Take; N] {
    assert!(N == 21 + M, "21 heights and the takes after them");
    let mut all = [Take::at(12); N];
    let mut i = 0;
    while i < N {
        all[i] = if i < 21 {
            Take::at(12 + i as u32)
        } else {
            more[i - 21]
        };
        i += 1;
    }
    all
}

/// A take at 16 pixels with `tail` fed after the bytes.
const fn at_16(tail: &'static [u8]) -> Take {
    Take {
        height: 16,
        tail,
        blink_hidden: false,
    }
}

/// A take at 16 pixels in blinking text's hidden phase.
const BLINK_HIDDEN_16: Take = Take {
    height: 16,
    tail: b"",
    blink_hidden: true,
};

/// The `overflow-accents` screen, 18 by 4 cells in the ink test font:
/// accented capitals on the grid's first row, plain, reversed and red;
/// `gjpqy___` and ç on backgrounds that alternate from cell to cell; under
/// them the capitals À, É, Î, Ấ and Ộ, É as E with a combining acute, and
/// H with combining marks, on alternating backgrounds the other way round,
/// then a blinking ÉÎ and a reversed ÀÉÎ; and a last row of `gjpqy___`,
/// plain and reversed.
const OVERFLOW_ACCENTS: &[u8] = concat!(
    "ÀÉÎẤỘ \x1b[7mÀÉÎ\x1b[27m \x1b[31mÉÎ\x1b[39m\r\n",
    "\x1b[48;5;24mg\x1b[48;5;58mj\x1b[48;5;24mp\x1b[48;5;58mq\x1b[48;5;24my\x1b[48;5;58m_\x1b[48;5;24m_\x1b[48;5;58m_\x1b[48;5;24mg\x1b[48;5;58mj\x1b[48;5;24mp\x1b[48;5;58mq\x1b[48;5;24my\x1b[48;5;58m_\x1b[48;5;24m_\x1b[48;5;58m_\x1b[48;5;24mç\x1b[48;5;58m_\x1b[49m\r\n",
    "\x1b[48;5;58mÀ\x1b[48;5;24mÉ\x1b[48;5;58mÎ\x1b[48;5;24mẤ\x1b[48;5;58mỘ\x1b[48;5;24mE\u{301}\x1b[48;5;58mH\u{301}\x1b[48;5;24mH\u{302}\u{323}\x1b[49m \x1b[5mÉÎ\x1b[25m \x1b[7mÀÉÎ\x1b[27m\r\n",
    "gjpqy___ \x1b[7mgjpqy\x1b[27m",
)
.as_bytes();

/// `overflow-accents`' takes: every height from 12 to 32 pixels; then at
/// 16 pixels a block, an underline and a bar cursor on the É of the third
/// row and on the j above it; then the blinking letters in their hidden
/// phase.
const OVERFLOW_ACCENTS_TAKES: [Take; 28] = sweep([
    at_16(b"\x1b[?25h\x1b[2 q\x1b[3;2H"),
    at_16(b"\x1b[?25h\x1b[2 q\x1b[2;2H"),
    at_16(b"\x1b[?25h\x1b[4 q\x1b[3;2H"),
    at_16(b"\x1b[?25h\x1b[4 q\x1b[2;2H"),
    at_16(b"\x1b[?25h\x1b[6 q\x1b[3;2H"),
    at_16(b"\x1b[?25h\x1b[6 q\x1b[2;2H"),
    BLINK_HIDDEN_16,
]);

/// The `overflow-marks` screen, 16 by 3 cells in the ink test font: a
/// row of empty cells on alternating backgrounds; Arabic letters with marks
/// above and below, beh with fatha, beh with kasra, lam with shadda and
/// fatha, noon with damma, alef with sukun, beh with kasratan, lam with
/// shadda, fatha and the superscript alef, and beh with the superscript
/// alef, then lam with shadda and fatha and noon with damma again; and
/// another row of empty cells on alternating backgrounds.
const OVERFLOW_MARKS: &[u8] = concat!(
    "\x1b[48;5;24m \x1b[48;5;58m \x1b[48;5;24m \x1b[48;5;58m \x1b[48;5;24m \x1b[48;5;58m \x1b[48;5;24m \x1b[48;5;58m \x1b[48;5;24m \x1b[48;5;58m \x1b[48;5;24m \x1b[48;5;58m \x1b[48;5;24m \x1b[48;5;58m \x1b[48;5;24m \x1b[48;5;58m \x1b[49m\r\n",
    "\x1b[48;5;58m\u{628}\u{64e}\x1b[48;5;24m\u{628}\u{650}\x1b[48;5;58m\u{644}\u{651}\u{64e}\x1b[48;5;24m\u{646}\u{64f}\x1b[48;5;58m\u{627}\u{652}\x1b[48;5;24m\u{628}\u{64d}\x1b[48;5;58m\u{644}\u{651}\u{64e}\u{670}\x1b[48;5;24m\u{628}\u{670}\x1b[49m \x1b[48;5;24m\u{644}\u{651}\u{64e}\x1b[48;5;58m\u{646}\u{64f}\x1b[49m\r\n",
    "\x1b[48;5;58m \x1b[48;5;24m \x1b[48;5;58m \x1b[48;5;24m \x1b[48;5;58m \x1b[48;5;24m \x1b[48;5;58m \x1b[48;5;24m \x1b[48;5;58m \x1b[48;5;24m \x1b[48;5;58m \x1b[48;5;24m \x1b[48;5;58m \x1b[48;5;24m \x1b[48;5;58m \x1b[48;5;24m \x1b[49m",
)
.as_bytes();

/// Every height from 12 to 32 pixels.
const SWEEP: [Take; 21] = sweep([]);

/// The `overflow-meet` screen, 14 by 3 cells in the ink test font: red
/// ç over green É, the cedilla and the acute meeting where the rows meet;
/// the same on blue and olive cells; and red ç over green Ấ.
const OVERFLOW_MEET: &[u8] = concat!(
    "\x1b[31mçççç \x1b[48;5;24mçç\x1b[49m çç\x1b[39m\r\n",
    "\x1b[32mÉÉÉÉ \x1b[48;5;58mÉÉ\x1b[49m ẤẤ\x1b[39m\r\n",
)
.as_bytes();

/// The ink screens drawn at 16 and 32 pixels.
pub(super) const AT_16_AND_32: [Take; 2] = [Take::at(16), Take::at(32)];

/// The `overflow-spaced` screen, 16 by 3 cells in the ink test font with
/// line spacing: `gjpqy___` twice on alternating backgrounds; the
/// accented capitals and Arabic letters with marks; and `gjpqy___` on
/// alternating backgrounds.
const OVERFLOW_SPACED: &[u8] = concat!(
    "\x1b[48;5;24mg\x1b[48;5;58mj\x1b[48;5;24mp\x1b[48;5;58mq\x1b[48;5;24my\x1b[48;5;58m_\x1b[48;5;24m_\x1b[48;5;58m_\x1b[48;5;24mg\x1b[48;5;58mj\x1b[48;5;24mp\x1b[48;5;58mq\x1b[48;5;24my\x1b[48;5;58m_\x1b[48;5;24m_\x1b[48;5;58m_\x1b[49m\r\n",
    "ÀÉÎẤỘ \u{628}\u{64e}\u{644}\u{651}\u{64e}\u{628}\u{64d}\u{646}\u{64f}\u{644}\u{651}\u{64e}\u{670} ÉÎ\r\n",
    "\x1b[48;5;58m_\x1b[48;5;24mg\x1b[48;5;58mj\x1b[48;5;24mp\x1b[48;5;58mq\x1b[48;5;24my\x1b[48;5;58m_\x1b[48;5;24m_\x1b[48;5;58m_\x1b[48;5;24mg\x1b[48;5;58mj\x1b[48;5;24mp\x1b[48;5;58mq\x1b[48;5;24my\x1b[48;5;58m_\x1b[48;5;24m_\x1b[49m",
)
.as_bytes();

/// The `overflow-pictures` screen, 24 by 6 cells in the ink test font:
/// accented capitals in the third row, under the four pictures of the
/// second row, and Arabic letters with kasra and kasratan in the fourth,
/// over the four pictures of the fifth ([`pictures::overflow`]); the
/// pictures' rows hold no text.
const OVERFLOW_PICTURES: &[u8] = concat!(
    "\r\n",
    "\r\n",
    "ÀÉÎẤ  ÀÉÎẤ  ÀÉÎẤ  ÀÉÎẤ\r\n",
    "\u{628}\u{64d}\u{628}\u{650}\u{628}\u{64d}\u{628}\u{650}  \u{628}\u{64d}\u{628}\u{650}\u{628}\u{64d}\u{628}\u{650}  \u{628}\u{64d}\u{628}\u{650}\u{628}\u{64d}\u{628}\u{650}  \u{628}\u{64d}\u{628}\u{650}\u{628}\u{64d}\u{628}\u{650}",
)
.as_bytes();

/// The `overhang-italic` screen, 20 by 3 cells in the ink test font: an
/// italic run on backgrounds that alternate from cell to cell, then
/// italic words underlined and struck; an italic Arabic run, then a
/// blinking italic word beside a steady one; and the same letters upright.
const OVERHANG_ITALIC: &[u8] = concat!(
    "\x1b[3m\x1b[48;5;24mH\x1b[48;5;58mI\x1b[48;5;24mE\x1b[48;5;58mW\x1b[48;5;24mm\x1b[48;5;58mA\x1b[48;5;24mO\x1b[48;5;58mƒ\x1b[49m \x1b[4mHIE\x1b[24m \x1b[9mOWm\x1b[29m\x1b[23m\r\n",
    "\x1b[3m\u{628}\u{644}\u{646}\u{627}\u{628} \x1b[5mHIE\x1b[25m HIE\x1b[23m\r\n",
    "HIEWmAOƒ HIE OWm",
)
.as_bytes();

/// `overhang-italic`'s takes: at 16 pixels, with no cursor, with a block
/// cursor on the leaning I of the first row and on the space just after
/// the run, and with the blinking word hidden; then at 32 pixels.
const OVERHANG_ITALIC_TAKES: [Take; 5] = [
    Take::at(16),
    at_16(b"\x1b[?25h\x1b[2 q\x1b[1;2H"),
    at_16(b"\x1b[?25h\x1b[2 q\x1b[1;9H"),
    BLINK_HIDDEN_16,
    Take::at(32),
];

/// The `overhang-wm` screen, 14 by 2 cells in the ink test font: W and m,
/// then ƒ, whose hooks reach both sides, between them, on alternating
/// backgrounds; then the same in bold.
const OVERHANG_WM: &[u8] = concat!(
    "WWWWmmmm \x1b[48;5;24mW\x1b[48;5;58mƒ\x1b[48;5;24mm\x1b[48;5;58mƒ\x1b[48;5;24mW\x1b[49m\r\n",
    "\x1b[1mWWWWmmmm \x1b[48;5;24mW\x1b[48;5;58mƒ\x1b[48;5;24mm\x1b[48;5;58mƒ\x1b[48;5;24mW\x1b[0m",
)
.as_bytes();

/// The `overhang-underscore` screen, 12 by 2 cells in the ink test font:
/// underscores and `gjpqy` on alternating backgrounds, twice, so a row's
/// bottom meets the next row's top.
const OVERHANG_UNDERSCORE: &[u8] = concat!(
    "\x1b[48;5;24m_\x1b[48;5;58m_\x1b[48;5;24m_\x1b[48;5;58mg\x1b[48;5;24mj\x1b[48;5;58mp\x1b[48;5;24mq\x1b[48;5;58my\x1b[48;5;24m_\x1b[48;5;58m_\x1b[48;5;24m_\x1b[49m\r\n",
    "\x1b[48;5;58m_\x1b[48;5;24m_\x1b[48;5;58m_\x1b[48;5;24mg\x1b[48;5;58mj\x1b[48;5;24mp\x1b[48;5;58mq\x1b[48;5;24my\x1b[48;5;58m_\x1b[48;5;24m_\x1b[48;5;58m_\x1b[49m",
)
.as_bytes();

/// The `overhang-wide` screen, 12 by 4 cells in the ink test font: the
/// ideograph 一 between narrow letters and beside another on alternating
/// backgrounds; at the grid's last two columns; and written at the last
/// column of the third row, which wraps it to the start of the fourth.
const OVERHANG_WIDE: &[u8] = concat!(
    "H一H \x1b[48;5;24m一\x1b[48;5;58m一\x1b[49m H\r\n",
    "HIE\x1b[2;11H一",
    "\x1b[3;1HHIE\x1b[3;12H一",
)
.as_bytes();

/// A screen of `cols` by `rows` in the ink test font (`crate::inkfont`),
/// drawn once for each of `takes`, stacked from the top.
pub(super) const fn ink(
    name: &'static str,
    desc: &'static str,
    bytes: &'static [u8],
    (cols, rows): (usize, usize),
    takes: &'static [Take],
) -> Screen {
    Screen {
        font: FontKind::Ink {
            takes,
            spacing: None,
            fonts: InkFonts::Test,
        },
        ..Screen::new(name, desc, bytes, cols, rows)
    }
}

/// `screen` on a 1-bit display, named `name`.
pub(super) const fn one_bit(name: &'static str, screen: Screen) -> Screen {
    Screen {
        name,
        desc: ONE_BIT_DESC,
        depth: Depth::One,
        ..screen
    }
}

/// The ink screen `screen` drawn in DejaVu Sans Mono and Noto Sans CJK in
/// place of the ink test font, with the same bytes and takes, named
/// `name`.
const fn dejavu(name: &'static str, screen: Screen) -> Screen {
    let FontKind::Ink { takes, spacing, .. } = screen.font else {
        panic!("an ink screen");
    };
    Screen {
        name,
        desc: DEJAVU_DESC,
        font: FontKind::Ink {
            takes,
            spacing,
            fonts: InkFonts::DejaVu,
        },
        ..screen
    }
}

const DEJAVU_DESC: &str = "The screen of the same name without `-dejavu`, with the same bytes, takes, selection and pictures, drawn in the test font set without its color emoji font: DejaVu Sans Mono's Regular, Bold, Oblique and Bold Oblique faces, then Noto Sans Hebrew and Noto Sans Arabic, which draw the Hebrew and Arabic blocks, then Noto Sans CJK, as the console draws a font set, and in the built-in font for what none holds. DejaVu Sans Mono lacks the precomposed Ấ, so Noto Sans CJK draws it, smaller where it would pass the row, on DejaVu Sans Mono's baseline (ADR-1200 D17). The Arabic comes from Noto Sans Arabic at DejaVu Sans Mono's size, each letter in the joined form its neighbours give it, the run drawn right to left (ADR-1004 D3, D6), and lam with shadda, fatha and superscript alef drawn whole as the font shapes it. Noto Sans Arabic has no italic face, so italic Arabic draws as its regular glyphs slanted. Correct: each glyph where its font puts it, and the ink a real font sends past its cell drawn into the neighbouring cells by the rules the test-font screen's caption gives; where DejaVu Sans Mono's ink stays in its cell, as it does for most glyphs at most heights, nothing reaches the cells around it.";

/// The ink screens, each drawn in the ink test font, on a 1-bit display,
/// in DejaVu Sans Mono and in DejaVu Sans Mono on a 1-bit display.
const fn ink_cases(names: [&'static str; 3], screen: Screen) -> [Case; 4] {
    let real = dejavu(names[1], screen);
    [
        Case { screen },
        Case {
            screen: one_bit(names[0], screen),
        },
        Case { screen: real },
        Case {
            screen: one_bit(names[2], real),
        },
    ]
}

const OVERFLOW_ACCENTS_SCREEN: Screen = Screen {
    selection: Some(((8, 1), (11, 2))),
    ..ink(
        "overflow-accents",
        OVERFLOW_ACCENTS_DESC,
        OVERFLOW_ACCENTS,
        (18, 4),
        &OVERFLOW_ACCENTS_TAKES,
    )
};

const OVERFLOW_SPACED_SCREEN: Screen = Screen {
    font: FontKind::Ink {
        takes: &AT_16_AND_32,
        spacing: Some(SPACED_30),
        fonts: InkFonts::Test,
    },
    ..ink(
        "overflow-spaced",
        OVERFLOW_SPACED_DESC,
        OVERFLOW_SPACED,
        (16, 3),
        &AT_16_AND_32,
    )
};

const OVERFLOW_PICTURES_SCREEN: Screen = Screen {
    pictures: Some(pictures::overflow),
    ..ink(
        "overflow-pictures",
        OVERFLOW_PICTURES_DESC,
        OVERFLOW_PICTURES,
        (24, 6),
        &AT_16,
    )
};

const OVERHANG_ITALIC_SCREEN: Screen = Screen {
    selection: Some(((2, 0), (4, 0))),
    ..ink(
        "overhang-italic",
        OVERHANG_ITALIC_DESC,
        OVERHANG_ITALIC,
        (20, 3),
        &OVERHANG_ITALIC_TAKES,
    )
};

/// Every ink screen: four cases each, from [`ink_cases`].
pub(super) static INK_CASES: [[Case; 4]; 9] = [
    ink_cases(
        [
            "overflow-accents-1bit",
            "overflow-accents-dejavu",
            "overflow-accents-dejavu-1bit",
        ],
        OVERFLOW_ACCENTS_SCREEN,
    ),
    ink_cases(
        [
            "overflow-marks-1bit",
            "overflow-marks-dejavu",
            "overflow-marks-dejavu-1bit",
        ],
        ink(
            "overflow-marks",
            OVERFLOW_MARKS_DESC,
            OVERFLOW_MARKS,
            (16, 3),
            &SWEEP,
        ),
    ),
    ink_cases(
        [
            "overflow-meet-1bit",
            "overflow-meet-dejavu",
            "overflow-meet-dejavu-1bit",
        ],
        ink(
            "overflow-meet",
            OVERFLOW_MEET_DESC,
            OVERFLOW_MEET,
            (14, 3),
            &AT_16_AND_32,
        ),
    ),
    ink_cases(
        [
            "overflow-spaced-1bit",
            "overflow-spaced-dejavu",
            "overflow-spaced-dejavu-1bit",
        ],
        OVERFLOW_SPACED_SCREEN,
    ),
    ink_cases(
        [
            "overflow-pictures-1bit",
            "overflow-pictures-dejavu",
            "overflow-pictures-dejavu-1bit",
        ],
        OVERFLOW_PICTURES_SCREEN,
    ),
    ink_cases(
        [
            "overhang-italic-1bit",
            "overhang-italic-dejavu",
            "overhang-italic-dejavu-1bit",
        ],
        OVERHANG_ITALIC_SCREEN,
    ),
    ink_cases(
        [
            "overhang-wm-1bit",
            "overhang-wm-dejavu",
            "overhang-wm-dejavu-1bit",
        ],
        ink(
            "overhang-wm",
            OVERHANG_WM_DESC,
            OVERHANG_WM,
            (14, 2),
            &AT_16_AND_32,
        ),
    ),
    ink_cases(
        [
            "overhang-underscore-1bit",
            "overhang-underscore-dejavu",
            "overhang-underscore-dejavu-1bit",
        ],
        ink(
            "overhang-underscore",
            OVERHANG_UNDERSCORE_DESC,
            OVERHANG_UNDERSCORE,
            (12, 2),
            &SWEEP,
        ),
    ),
    ink_cases(
        [
            "overhang-wide-1bit",
            "overhang-wide-dejavu",
            "overhang-wide-dejavu-1bit",
        ],
        ink(
            "overhang-wide",
            OVERHANG_WIDE_DESC,
            OVERHANG_WIDE,
            (12, 4),
            &AT_16_AND_32,
        ),
    ),
];

/// One drawing at 16 pixels.
pub(super) const AT_16: [Take; 1] = [Take::at(16)];

const ONE_BIT_DESC: &str = "The screen of the same name without `-1bit`, drawn the same way on a 1-bit display, every pixel black or white. Correct: the same shapes as on the color screen; ink that reaches into a neighbouring cell lit or unlit like the text it belongs to, over that cell's own lit or unlit background; the blue and olive cells both unlit, being under luma 128, so the text on them is lit.";

const OVERFLOW_ACCENTS_DESC: &str = "Accented capitals whose accents pass the top of their row, in the ink test font built in memory, drawn at every cell height from 12 to 32 pixels from the top down, then seven more times at 16 pixels: with a block, an underline and a bar cursor on the É of the third row and on the j above it, and with blinking text in its hidden phase. Each drawing is 18 by 4 cells: À, É, Î, Ấ and Ộ, then ÀÉÎ reversed and ÉÎ in red, on the grid's first row; gjpqy___ twice and ç_ on cells that alternate between blue and olive; below them À, É, Î, Ấ, Ộ, E with a combining acute, H with a combining acute and H with a combining circumflex and dot below, on the alternating cells the other way round, a blinking ÉÎ and ÀÉÎ reversed; and gjpqy___ and a reversed gjpqy in the last row. A selection runs from the ninth cell of the second row to the twelfth of the third. Correct (ADR-1306 D1, D4, D6): on the first row each accent cut at the grid's top edge; in the third row each accent whole in the cell above its letter, over that cell's blue or olive background, which never paints over it, Ấ's acute reaching half a cell up; E with the combining acute drawn as É is; Ộ's dot whole in the row below; where the second row's descenders and the third row's accents meet, each cell's own glyph over the ink it receives; the selected capitals in the first eight cells of the third row, under unselected cells, their accents there in the colors they have unselected; the reversed ÀÉÎ of the third row, unselected, under selected cells, their accents there in the selection's text color, since a selection takes over the ink inside it; the blinking ÉÎ, selected under selected cells, their accents cut at the top of their row in every take, since a blinking letter's ink stays in its own cell. In the cursor takes, at 16 pixels, where the j above the É hides most of its acute: a block cursor on the É draws its cell in the cursor's colors and leaves the acute in the j's cell in the colors it has unselected; a block cursor on the j draws the acute inside it in the cursor's text color; an underline cursor on the É underlines its cell, and on the j the acute crosses the underline; a bar cursor on the É draws along the left edge of its cell with the É still drawn beside it, its acute still above it, and on the j the bar draws over the acute, with the j still drawn beside it. In the last take the blinking letters dimmed, as vtium draws blinking text in its hidden phase, and every other pixel as in the 16-pixel take of the sweep.";

const OVERFLOW_MARKS_DESC: &str = "Arabic letters with marks above and below their row, in the ink test font built in memory, drawn at every cell height from 12 to 32 pixels from the top down. Each drawing is 16 by 3 cells: a row of empty cells that alternate between blue and olive; beh with fatha, beh with kasra, lam with shadda and fatha, noon with damma, alef with sukun, beh with kasratan, lam with shadda, fatha and the superscript alef, and beh with the superscript alef, on alternating cells, then lam with shadda and fatha and noon with damma again; and another row of empty alternating cells. The program writes the letters in the order they are read, and vtium draws them right to left in the order the bidirectional algorithm gives, one cell each, each cell keeping its background (ADR-1004 D3): the two letters after the space at the left end of the row, then the space, then the first eight letters, beh with fatha rightmost. Each letter takes the joined form its neighbours give it where the font holds one; the ink test font holds none, so each draws its own glyph (ADR-1004 D6). Correct (ADR-1306 D1, D2): each mark above its letter whole in the row above, where the font puts it, over that row's backgrounds; kasra and kasratan whole in the row below; lam with shadda and fatha at its full height, the lam's stem passing into the row above; the superscript alef, which stands past the one row ink may reach, moved down or scaled with its letter until it ends inside the row above, at every height.";

const OVERFLOW_MEET_DESC: &str = "A descender in one row meeting an accent in the row below, in the ink test font built in memory, drawn at 16 and at 32 pixels. Each drawing is 14 by 3 cells: red ç four times, twice on blue and twice more, over green É four times, twice on olive, and green Ấ twice. Correct (ADR-1306 D4): each cedilla reaching down into the row below and each acute reaching up into the row above, crossing where the rows meet. Each crossing lies in a cell where one of the two inks is that cell's own glyph, and a cell's own glyph draws over the ink it receives: in the upper row the red cedilla lies over the green acute, and in the lower row the green acute lies over the red cedilla. The blue and olive backgrounds lie under the ink of both rows.";

const OVERFLOW_SPACED_DESC: &str = "The accents and marks with line spacing, in the ink test font built in memory with line-spacing=30, drawn at 16 and at 32 pixels. Each drawing is 16 by 3 cells: gjpqy___ twice on cells that alternate between blue and olive; À, É, Î, Ấ and Ộ, then beh with fatha, lam with shadda and fatha, beh with kasratan, noon with damma and lam with shadda, fatha and the superscript alef, then ÉÎ, the Arabic drawn right to left as the bidirectional algorithm orders it, beh with fatha rightmost, in each letter's joined form where the font holds one (ADR-1004 D3, D6); and _gjpqy___ twice on alternating cells. Correct (ADR-1306 D1, D8): the letters at the font's own size on their baselines in the text band, the rows the spacing adds blank around them; each accent and mark whole, using the added rows above and below the text band before it reaches the row beyond, and reaching that row where the added rows are too few; the backgrounds filling the whole taller cells.";

const OVERFLOW_PICTURES_DESC: &str = "Accents and Arabic marks reaching into the cells of pictures, in the ink test font built in memory at 16 pixels, 24 by 6 cells: in the second row, which holds no text, a kitty picture 4 cells wide below the cell backgrounds, one below the text at z -1, one above the text at z 0 and a sixel; under each, ÀÉÎẤ in the third row; Arabic beh with kasratan and with kasra in the fourth row, each run of four drawn right to left as the bidirectional algorithm orders it, and joined where the font holds the joined forms (ADR-1004 D3, D6), over the same four pictures in the fifth. Correct (ADR-1306 D7): the accents and the marks drawn over the picture below the backgrounds and the picture below the text, as the text is; hidden under the picture above the text and under the sixel, as the text of those cells is.";

const OVERHANG_ITALIC_DESC: &str = "Italic text whose letters lean into the next cell, in the ink test font built in memory, which has no italic face, so the glyph helper slants its regular glyphs by 0.2 about the baseline (ADR-1302 D4). Drawn at 16 pixels with no cursor, with a block cursor on the leaning I of the first row and on the space after the run, with blinking text in its hidden phase, and at 32 pixels. Each drawing is 20 by 3 cells: HIEWmAOƒ italic on cells that alternate between blue and olive, then HIE underlined and OWm struck; an italic run of Arabic letters, beh, lam, noon, alef and beh, drawn right to left as the bidirectional algorithm orders it, and joined where the font holds the joined forms (ADR-1004 D3, D6), then a blinking italic HIE beside a steady one; and the same Latin letters upright. A selection covers the second to the fifth cell of the first row. Correct (ADR-1302 D1, D4, D7, D8): each italic letter's top leaning into the cell on its right and its foot into the cell on its left, unbroken across the cell edges and over the blue and olive backgrounds; the underline and strike straight; the Arabic leaning right like the Latin; the selected letters in the selection's colors and the ink they send into the unselected cells beside them in the text's colors; the cursor on the I with the I in the cursor's colors and the ink of its neighbours over it; the blinking HIE's lean cut at its own cells in every take; in the blinking take the blinking HIE dimmed, as vtium draws blinking text in its hidden phase, and the steady HIE beside it as in the first take.";

const OVERHANG_WM_DESC: &str = "W and m in the ink test font built in memory, whose W fills its advance, so its ink sets the cell's width, drawn at 16 and at 32 pixels. Each drawing is 14 by 2 cells: WWWWmmmm, then W, ƒ, m, ƒ, W on cells that alternate between blue and olive; and the same in bold. Correct (ADR-1302 D1, D2, D4): each regular W and m inside its own cell, touching its cell's sides; the ƒ's hooks reaching a quarter of a cell into the cells on both sides, over the W and m there and their backgrounds; the bold letters a pixel or more wider, grown sideways by synthetic bold, and where the growth passes a cell's side it reaches into the cell beside it, as at 16 pixels, where it lands in the first, second, third and ninth cells of the bold row.";

const OVERHANG_UNDERSCORE_DESC: &str = "The underscore and gjpqy in the ink test font built in memory, drawn at every cell height from 12 to 32 pixels from the top down. Each drawing is 12 by 2 cells: ___gjpqy___ on cells that alternate between blue and olive, twice, the second row's colors the other way round. Correct (ADR-1302 D3): each underscore whole at the bottom of its cell, running unbroken from cell to cell, and every descender ending inside its own row, so no ink of the first row reaches the second at any height.";

const OVERHANG_WIDE_DESC: &str = "The ideograph 一, two cells wide, in the ink test font built in memory, whose bar reaches a quarter of a cell past each side, drawn at 16 and at 32 pixels. Each drawing is 12 by 4 cells: H, 一, H, then 一 twice on blue and olive cells, and H; HIE and 一 in the last two columns; HIE and 一 written at the last column of the third row, which wraps it to the start of the fourth. Correct (ADR-1302 D1, D5): the bar running into the H on each side and into the neighbouring ideograph, over the backgrounds there; in the last two columns the bar reaching left into the cell before it and cut at the grid's right edge; the wrapped ideograph at the start of the fourth row, its bar cut at the grid's left edge, and the third row's last cell empty.";
