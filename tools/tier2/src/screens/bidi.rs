//! The right-to-left screens: Hebrew and Arabic paragraphs mixed with
//! Latin and numbers, set right to left, in explicit mode, under a cursor
//! and a selection, and in the built-in font, each also on a 1-bit display.
//!
//! References:
//! - ADR-1004 D14: the tests of right-to-left text, these screens among
//!   them.

use super::Case;
use super::ink::one_bit;
use super::outline::outline;
use crate::draw::{FontKind, Screen};

/// The right-to-left screens' lines (ADR-1004 D14), one paragraph to a
/// row: Latin around the Hebrew word shalom and a bracketed 1; Arabic
/// marhaban bil-alam, then a colon, 123 and Latin in brackets; the Hebrew
/// word tapuz, 42 in square brackets, Latin, the Arabic burtuqal and 7 in
/// braces; the Arabic as-salamu alaykum, whose lam and alef join into
/// their ligature, then a date; and the Hebrew shalom olam with olam in
/// brackets, then 3.14.
/// A right-to-left paragraph, set by SCP 2, that names Article 1 of the
/// Universal Declaration of Human Rights by the Declaration's Arabic
/// title, with the Latin UDHR in brackets and the numbers 1 and 1948.
const BIDI_TITLE: &[u8] =
    "\x1b[2 kالمادة 1 من الإعلان العالمي لحقوق الإنسان (UDHR) لعام 1948.".as_bytes();

const BIDI_MIXED: &[u8] = concat!(
    "abc \u{5e9}\u{5dc}\u{5d5}\u{5dd} (1) def\r\n",
    "\u{645}\u{631}\u{62d}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}: 123 (abc)\r\n",
    "\u{5ea}\u{5e4}\u{5d5}\u{5d6} [42] and \u{628}\u{631}\u{62a}\u{642}\u{627}\u{644} {7}\r\n",
    "\u{627}\u{644}\u{633}\u{644}\u{627}\u{645} \u{639}\u{644}\u{64a}\u{643}\u{645} 2024-11-06\r\n",
    "\u{5e9}\u{5dc}\u{5d5}\u{5dd} (\u{5e2}\u{5d5}\u{5dc}\u{5dd}) 3.14",
)
.as_bytes();

/// [`BIDI_MIXED`] with every paragraph right to left: SCP 2 at the first
/// position of the first paragraph, which each new paragraph takes.
const BIDI_MIXED_RTL: &[u8] = concat!(
    "\x1b[2 k",
    "abc \u{5e9}\u{5dc}\u{5d5}\u{5dd} (1) def\r\n",
    "\u{645}\u{631}\u{62d}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}: 123 (abc)\r\n",
    "\u{5ea}\u{5e4}\u{5d5}\u{5d6} [42] and \u{628}\u{631}\u{62a}\u{642}\u{627}\u{644} {7}\r\n",
    "\u{627}\u{644}\u{633}\u{644}\u{627}\u{645} \u{639}\u{644}\u{64a}\u{643}\u{645} 2024-11-06\r\n",
    "\u{5e9}\u{5dc}\u{5d5}\u{5dd} (\u{5e2}\u{5d5}\u{5dc}\u{5dd}) 3.14",
)
.as_bytes();

/// Explicit mode, BDSM reset: two left-to-right paragraphs a program laid
/// out itself in the order they are drawn, shalom and marhaban bil-alam
/// written reversed, then two right-to-left paragraphs after SCP 2, abc
/// and 123 written reversed.
const BIDI_EXPLICIT: &[u8] = concat!(
    "\x1b[8labc \u{5dd}\u{5d5}\u{5dc}\u{5e9} (1) def\r\n",
    "123 \u{645}\u{644}\u{627}\u{639}\u{644}\u{627}\u{628} \u{627}\u{628}\u{62d}\u{631}\u{645}\r\n",
    "\x1b[2 k\u{5e9}\u{5dc}\u{5d5}\u{5dd} cba (1)\r\n",
    "\u{645}\u{631}\u{62d}\u{628}\u{627} 321 [\u{628}]",
)
.as_bytes();

/// Shalom between Latin, and marhaban before Latin, the cursor, shown, on
/// the third letter of marhaban, hah, the third cell the program wrote.
const BIDI_CURSOR: &[u8] = concat!(
    "abc \u{5e9}\u{5dc}\u{5d5}\u{5dd} def\r\n",
    "\u{645}\u{631}\u{62d}\u{628}\u{627} abc",
    "\x1b[2;3H",
)
.as_bytes();

/// Arabic for the built-in font: marhaban bil-alam, a colon and 123;
/// as-salamu alaykum; and lam with alef alone, after beh, and in brackets.
const BIDI_UNIFONT: &[u8] = concat!(
    "\u{645}\u{631}\u{62d}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}: 123\r\n",
    "\u{627}\u{644}\u{633}\u{644}\u{627}\u{645} \u{639}\u{644}\u{64a}\u{643}\u{645}\r\n",
    "\u{644}\u{627} \u{628}\u{644}\u{627} (\u{644}\u{627})",
)
.as_bytes();

/// The right-to-left screens (ADR-1004 D14), each followed by its twin on
/// a 1-bit display.
pub(super) const BIDI_CASES: [Case; 16] = bidi_cases([
    outline("bidi-mixed", BIDI_MIXED_DESC, BIDI_MIXED, 26, 5),
    outline("bidi-title", BIDI_TITLE_DESC, BIDI_TITLE, 64, 2),
    outline("bidi-mixed-rtl", BIDI_MIXED_RTL_DESC, BIDI_MIXED_RTL, 26, 5),
    outline("bidi-explicit", BIDI_EXPLICIT_DESC, BIDI_EXPLICIT, 18, 4),
    Screen {
        tail: b"\x1b[2 q\x1b[?25h",
        phase: crate::draw::Phase {
            cursor_on: true,
            blink_hidden: false,
            rapid_hidden: false,
        },
        ..outline(
            "bidi-cursor-block",
            BIDI_CURSOR_BLOCK_DESC,
            BIDI_CURSOR,
            14,
            2,
        )
    },
    Screen {
        tail: b"\x1b[6 q\x1b[?25h",
        phase: crate::draw::Phase {
            cursor_on: true,
            blink_hidden: false,
            rapid_hidden: false,
        },
        ..outline("bidi-cursor-bar", BIDI_CURSOR_BAR_DESC, BIDI_CURSOR, 14, 2)
    },
    Screen {
        selection: Some(((2, 0), (9, 0))),
        ..outline("bidi-selection", BIDI_SELECTION_DESC, BIDI_MIXED, 26, 5)
    },
    Screen {
        font: FontKind::Builtin(1),
        ..Screen::new("bidi-unifont", BIDI_UNIFONT_DESC, BIDI_UNIFONT, 20, 3)
    },
]);

/// Each of `screens`, then the same screen on a 1-bit display, named with
/// `-1bit` after its name.
const fn bidi_cases(screens: [Screen; 8]) -> [Case; 16] {
    const NAMES: [&str; 8] = [
        "bidi-mixed-1bit",
        "bidi-title-1bit",
        "bidi-mixed-rtl-1bit",
        "bidi-explicit-1bit",
        "bidi-cursor-block-1bit",
        "bidi-cursor-bar-1bit",
        "bidi-selection-1bit",
        "bidi-unifont-1bit",
    ];
    let mut all = [Case { screen: screens[0] }; 16];
    let mut i = 0;
    while i < 8 {
        all[2 * i] = Case { screen: screens[i] };
        all[2 * i + 1] = Case {
            screen: Screen {
                desc: BIDI_ONE_BIT_DESC,
                ..one_bit(NAMES[i], screens[i])
            },
        };
        i += 1;
    }
    all
}

const BIDI_ONE_BIT_DESC: &str = "The screen of the same name without `-1bit`, drawn the same way on a 1-bit display, every pixel black or white. Correct: the same letters in the same places and forms as on the color screen, lit on an unlit background, with a cursor or a selection drawn lit and its text unlit.";

const BIDI_TITLE_DESC: &str = "A right-to-left paragraph, set by SCP 2, drawn in the test font set at 16 pixels, 64 by 2 cells, its second row empty so the dots under final yeh show, with Arabic from Noto Sans Arabic: al-madda 1 min al-i'lan al-'alami li-huquq al-insan (UDHR) li-'am 1948, Article 1 of the Universal Declaration of Human Rights, named by its Arabic title. Noto Sans Arabic draws lam-alef as two glyphs, lam's and alef's joined forms. Correct: the row ends at the right edge and reads from the right, with the full stop at the left end. UDHR in its brackets and the numbers 1 and 1948 read left to right inside it. Each word is joined. In al-i'lan the alef stands alone, since alef never joins the letter after it; lam with alef-hamza-below draws as one ligature across its two cells; ain takes its initial form and joins the final lam-alef on its left; and the noon stands alone after it. Each lam-alef ligature stands against the right edge of its two cells, where its lam joins the letter before it, so ain and the ligature meet; any space inside the two cells lies on the ligature's left, the side where alef joins nothing.";

const BIDI_MIXED_DESC: &str = "Right-to-left text mixed with Latin, digits and brackets, in the default mode: vtium runs the Unicode bidirectional algorithm over each paragraph, and every paragraph runs left to right (ADR-1004 D3, D5). Drawn in the test font set at 16 pixels, 26 by 5 cells, with Hebrew from Noto Sans Hebrew and Arabic from Noto Sans Arabic. The program writes each row in the order it is read: abc, the Hebrew word shalom, (1) and def; the Arabic words marhaban bil-alam, a colon, 123 and (abc); the Hebrew word tapuz, [42], and, the Arabic word burtuqal and {7}; the Arabic words as-salamu alaykum and the date 2024-11-06; and the Hebrew words shalom and olam, olam in brackets, then 3.14. Correct: every row starts at the left edge. Each run of Hebrew or Arabic reads right to left, so shalom's shin is its rightmost letter, and the words of a run stand from right to left in the order they were written. The first row reads abc (1) shalom def: the number and its brackets go with the Hebrew word before them. The second row reads 123, the colon, the two Arabic words and (abc): the colon and 123 go with the Arabic before them. The third row reads [42], tapuz, and, {7}, burtuqal. In the fourth row the date's three numbers stand in right-to-left order, 06-11-2024, each number still read left to right, because numbers after Arabic letters take the Arabic text's direction. The fifth row reads 3.14, then olam in its brackets, then shalom. Digits always read left to right. A bracket inside right-to-left text draws the glyph of its mirror image, so each pair still opens toward what it holds. Each Arabic letter takes the form its neighbours give it, so each word is joined, and the lam and alef of salam draw as their single ligature across their two cells.";

const BIDI_MIXED_RTL_DESC: &str = "The bidi-mixed screen with every paragraph right to left: the program sends SCP 2 (CSI 2 SP k) before its first row, and each row after it takes that direction (ADR-1004 D2, D5). Drawn in the test font set at 16 pixels, 26 by 5 cells. Correct: every row ends at the right edge, with its empty cells at the left. Each row reads from the right in the order it was written: the first row has abc at the right edge, then shalom, then (1), then def at the left. Latin words and numbers still read left to right inside their own runs. Brackets inside right-to-left text are mirrored, and the Arabic letters are joined, with the lam-alef ligature in salam.";

const BIDI_EXPLICIT_DESC: &str = "Explicit mode, which a program that lays out right-to-left text itself turns on with BDSM reset (CSI 8 l): vtium runs no algorithm and draws each row's cells in the order the program wrote them (ADR-1004 D4). Drawn in the test font set at 16 pixels, 18 by 4 cells. The first two rows are left-to-right paragraphs whose text the program has already put in the order it is drawn: abc, shalom spelled backwards, (1) and def; and 123, then marhaban bil-alam with each word spelled backwards and the two words swapped. Then the program sends SCP 2, and the last two rows are right-to-left paragraphs: shalom, cba and (1); and marhaban, 321 and beh in square brackets. Correct: the first two rows start at the left edge, and their Hebrew and Arabic read right to left because the program wrote them backwards: abc shalom (1) def, and 123 then marhaban bil-alam. The Arabic letters are joined, read from right to left as they are drawn. The last two rows end at the right edge, the first character the program wrote rightmost: shalom at the right, then abc, then (1) at the left; and marhaban at the right, joined, then 123, then beh between square brackets at the left. In those two rows every bracket draws its mirror image, so each pair still opens toward what it holds.";

const BIDI_CURSOR_BLOCK_DESC: &str = "A block cursor on a right-to-left letter, drawn in the test font set at 16 pixels, 14 by 2 cells: abc, shalom and def, then marhaban and abc, with the cursor shown on hah, the third letter of marhaban, its shape set by DECSCUSR 2. The cursor stays on the cell the program wrote, wherever that cell is drawn (ADR-1004 D9). Correct: marhaban reads right to left with its letters joined, and the block covers hah, the middle letter of the five, in the third cell from the left, drawn in the cursor's colors.";

const BIDI_CURSOR_BAR_DESC: &str = "The bidi-cursor-block screen with a bar cursor, set by DECSCUSR 6, on hah, the third letter of marhaban. Correct: the bar stands on the right side of the cursor's cell, the third from the left, because hah reads right to left; a bar on a left-to-right letter stands on the left side of its cell (ADR-1004 D9). The letter stays drawn in its cell beside the bar, as it does under a bar cursor on any letter.";

const BIDI_SELECTION_DESC: &str = "A selection across a row that mixes directions, on the bidi-mixed screen: the pointer drags from the c of abc, the third cell from the left of the first row, to the tenth cell from the left, where the first row draws the vav of shalom. The selection holds the cells between those two in the order the program wrote them (ADR-1004 D10). Correct: the first row reads abc (1) shalom def. The selected cells are c, the space after it, and shin, lamed and vav, the first three letters of shalom, which stand at the right end of the word as it is drawn. So the selection shows in two pieces: c and the space at the left, and the three letters of shalom further right, with (1) and the final mem unselected between them.";

const BIDI_UNIFONT_DESC: &str = "Arabic in the built-in font, GNU Unifont, as the console draws it for a display with no font set, 20 by 3 cells at 16 pixels: marhaban bil-alam, a colon and 123; as-salamu alaykum; and lam with alef alone, after beh, and in brackets. Unifont is a bitmap font, which the glyph helper does not shape, so each joined letter draws the glyph Unifont has for the Arabic presentation form of its joined form (ADR-1004 D6). Correct: the words read right to left, each letter in its initial, medial or final form, so each word is joined. Lam with alef draws Unifont's lam-alef ligature, isolated or final, which Unifont draws one cell wide, centred across the ligature's two cells. The brackets round the last lam-alef are mirrored, since they stand in right-to-left text.";
