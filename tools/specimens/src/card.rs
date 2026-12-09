//! The card: vtium's test card as a byte stream, in blocks of 40x30 cells.
//!
//! A block is one 320x240 screen at 8x8 (#118). Each is written cell by
//! cell from its own top left with CUP, so the same block draws the same
//! cells wherever a page places it, and a page holds as many as its grid
//! fits. Every line ends with SGR 0, so no pen crosses into another line.
//!
//! A block holds tests. A test is one thing the card checks, such as the
//! five underline styles: its heading names it on a row of its own, and
//! the rows below draw the article, the thing judged, beside the words
//! that explain it. Each test also carries the guidance the VT review
//! shows below it, what right and wrong look like. A grid shorter than a
//! block shows the block in slices cut between tests, so a test is never
//! split across two screens ([`Layout`]).
//!
//! The text takes a color for each role. A heading is palette color 3,
//! yellow, and an explanation palette color 8, gray, each on the default
//! background. The article draws in its own colors and attributes, or the
//! default ones. A role never uses bold, dim, italic, reverse or a
//! background, because each of those is the article of a test on the
//! card. The frame keeps its bars in bold reverse video, and the block's
//! number takes the explanation's color.
//!
//! The blocks: the title card and text, the attributes and color, each on
//! two blocks; the sprites and symbols; overline, character sets and
//! rectangles; the emoji and scripts, ending with wide characters at the
//! right margin. Seven screens of their own follow, each a block that
//! changes a whole row or the whole screen and so shares no page: a wide
//! character in the last column, the ink scheme, double-size lines, a
//! scroll region, right-to-left text, reverse video for the screen and a
//! palette change. [`RESET`] puts back what they set. Every escape is one
//! ADR-1000 lists as supported; `tools/specimens`' README lists what the
//! card leaves out and why.
//!
//! References:
//! - ADR-1517 D1: the card names each test with its id, heading, rows and
//!   guidance, and a grid shorter than a block is sliced between tests.
//! - ADR-1517 D1: the review's pages that change a whole row or the whole
//!   screen become screens of their own after the card's blocks.
//! - ADR-1517 D2: the roles and their colors.

use std::fmt::Write as _;

use crate::profiles::{Layout, Placed, Profile};
use crate::title;

pub const BLOCK_COLS: usize = 40;
pub const BLOCK_ROWS: usize = 30;

/// The rows the title card takes at the top of the first block: its bar,
/// three rows of facts and its rule.
const TITLE_CARD_ROWS: usize = 5;

/// The SGRs the card draws its roles in.
#[derive(Clone, Copy, Debug)]
struct Roles {
    heading: &'static str,
    explanation: &'static str,
}

/// A heading in palette color 3 and an explanation in palette color 8,
/// each the foreground alone.
const ROLES: Roles = Roles {
    heading: "\x1b[33m",
    explanation: "\x1b[90m",
};

/// What the screens of their own set that outlives them on a terminal, put
/// back as a terminal starts: OSC 104 the 16 colors, OSC 110 and OSC 111
/// the default foreground and background, which the ink scheme and the
/// palette change set; CSI ? 5 l reverse video for the screen; and CSI r
/// the scroll region, which its screen ends already. The VT review sends it
/// after each card screen, and each page of the card starts with it. The
/// paragraph direction's screen puts mode 2501 back itself with XTRESTORE,
/// as the terminal had it, so a terminal set to detect the direction keeps
/// detecting it. The double-size lines go when the screen is erased.
pub const RESET: &[u8] = b"\x1b]104\x1b\\\x1b]110\x1b\\\x1b]111\x1b\\\x1b[?5l\x1b[r";

/// One test on the card.
pub struct Test {
    /// The test's name, unique on the card: its block's word, a slash and
    /// its own, as in `attributes/underline-styles`.
    pub id: &'static str,
    /// The words on its heading row, which fit the block's width.
    pub heading: &'static str,
    /// The rows it takes below its heading.
    pub rows: usize,
    /// Whether it sits at the foot of its block, its last row the block's
    /// last, which holds the block's number at its right: the wide
    /// character at the margin, whose wrap lands on the row below.
    pub foot: bool,
    /// Whether the test reaches past its block to the grid's right edge,
    /// so that its rows draw otherwise on a wider grid: the wide
    /// characters at the margin and in the last column, whose dots run to
    /// the edge, a right-to-left paragraph, and the cursor stopped at the
    /// end of a double-width line.
    pub edge: bool,
    /// What the test looks like when vtium draws it right.
    pub look_for: &'static str,
    /// What it looks like when vtium draws it wrong.
    pub wrong_looks_like: &'static str,
    /// Draws the rows below the heading.
    draw: fn(&mut Pen<'_, '_>),
}

/// One block of 40x30 cells: a title bar across its first row, its tests,
/// and its number at the right of its last row.
pub struct Block {
    pub title: &'static str,
    /// Whether the title card takes the block's first rows in place of the
    /// title bar.
    pub title_card: bool,
    /// Whether the block is a screen of its own: one that changes a whole
    /// row or the whole screen, such as the palette or reverse video for
    /// the screen, so it never shares a page with another block. Each
    /// such block comes after the blocks that share pages, holds one test,
    /// and is drawn from the grid's left edge ([`Layout`]).
    pub alone: bool,
    pub tests: &'static [Test],
}

/// The card's blocks, in order. A block whose tests do not all fit gives
/// the rest to a block after it under the same title.
pub const CARD: &[Block] = &[
    Block {
        title: "Text",
        title_card: true,
        alone: false,
        tests: &[
            Test {
                id: "text/ascii",
                heading: "ASCII",
                rows: 3,
                foot: false,
                edge: false,
                look_for: "The printable ASCII characters from ! to ~ in three rows, each whole in its cell.",
                wrong_looks_like: "A character missing, cut, or drawn as a box.",
                draw: ascii,
            },
            Test {
                id: "text/latin",
                heading: "Latin-1 and Latin Extended",
                rows: 4,
                foot: false,
                edge: false,
                look_for: "Each accented letter in one cell with its accent in place, then the punctuation of Latin-1.",
                wrong_looks_like: "A bare letter, an accent beside its letter or cut off at the top of the cell, or a box.",
                draw: latin,
            },
            Test {
                id: "text/greek-cyrillic",
                heading: "Greek and Cyrillic",
                rows: 4,
                foot: false,
                edge: false,
                look_for: "The Greek and Cyrillic capitals and small letters, the accented ones with their accents.",
                wrong_looks_like: "A Latin letter in place of a Greek or Cyrillic one, a missing accent, or a box.",
                draw: greek_cyrillic,
            },
            Test {
                id: "text/combining",
                heading: "Combining marks beside precomposed",
                rows: 4,
                foot: false,
                edge: false,
                look_for: "Each mark on its letter in one cell, so the bars of the marks row stand over those of the precomposed row and the row of x. The two halves of the words row are the same width.",
                wrong_looks_like: "A mark beside its letter or in a cell of its own, a bare letter, or bars out of line.",
                draw: combining,
            },
            Test {
                id: "text/cjk",
                heading: "CJK and Hangul, two cells each",
                rows: 4,
                foot: false,
                edge: false,
                look_for: "Each CJK, Hangul and fullwidth character whole in two cells. The bars of the last two rows line up, as they do only when each CJK character takes two cells.",
                wrong_looks_like: "A character cut, squeezed into one cell or overlapping its neighbour, or the bars of the last two rows out of line.",
                draw: cjk,
            },
        ],
    },
    Block {
        title: "Text",
        title_card: false,
        alone: false,
        tests: &[Test {
            id: "text/symbols",
            heading: "Punctuation and symbols",
            rows: 3,
            foot: false,
            edge: false,
            look_for: "Quotes, dashes, arrows, maths, currency, fractions, superscripts, subscripts and suits, each in one cell.",
            wrong_looks_like: "A box in place of a symbol, or a symbol cut or spilling into the next cell.",
            draw: symbols,
        }],
    },
    Block {
        title: "Attributes",
        title_card: false,
        alone: false,
        tests: &[
            Test {
                id: "attributes/each",
                heading: "Each attribute, then two together",
                rows: 9,
                foot: false,
                edge: false,
                look_for: "Each sample drawn as its SGR on the left names it: bold, dim, italic, reversed, concealed as blank, struck, and the two combinations.",
                wrong_looks_like: "A sample drawn plain or in another line's attribute, or concealed text that shows.",
                draw: each_attribute,
            },
            Test {
                id: "attributes/resets",
                heading: "Resets, SGR 22 to 29, one a word",
                rows: 1,
                foot: false,
                edge: false,
                look_for: "Only the last word, quartz, shows, and it is plain: the words before it are concealed, and SGR 22, 25 and 28 end bold, blink and conceal.",
                wrong_looks_like: "A concealed word that shows, or quartz bold, underlined, struck or hidden.",
                draw: resets,
            },
            Test {
                id: "attributes/underline-styles",
                heading: "Underline styles, SGR 4:n",
                rows: 6,
                foot: false,
                edge: false,
                look_for: "Each sample underlined in the style it names: single, double, curly, dotted, dashed. On the last row, 4:0 and SGR 24 each end an underline before the word off. In 8x8 cells a double or curly underline draws as a single line.",
                wrong_looks_like: "A sample with no underline, an underline under either off, or every style drawn the same in cells taller than 8 pixels.",
                draw: underline_styles,
            },
            Test {
                id: "attributes/underline-colors",
                heading: "Underline colors, SGR 58",
                rows: 6,
                foot: false,
                edge: false,
                look_for: "Each underline in the color its SGR 58 names, red, sky blue, green, yellow and orange, under text in the default color. SGR 58 alone, on the last row, draws no line.",
                wrong_looks_like: "An underline in the text's color, text in the underline's color, or a line under the last row.",
                draw: underline_colors,
            },
        ],
    },
    Block {
        title: "Attributes",
        title_card: false,
        alone: false,
        tests: &[
            Test {
                id: "attributes/together",
                heading: "Underline, strike and colors together",
                rows: 5,
                foot: false,
                edge: false,
                look_for: "Every attribute of a line at once, as its words say. SGR 59 puts the underline back in the text's dim yellow, and SGR 21 doubles it.",
                wrong_looks_like: "An attribute of a line missing, or an underline's color leaking into the text.",
                draw: together,
            },
            Test {
                id: "attributes/strike",
                heading: "Strike, SGR 9, ended by 29",
                rows: 4,
                foot: false,
                edge: false,
                look_for: "A line through the middle of each struck run, in the text's color: across the CJK, in reverse video, and over a red curly underline. It stops at SGR 29, before plain.",
                wrong_looks_like: "No strike, a strike off the middle or in another color, a CJK character struck only in half, or plain struck.",
                draw: strike,
            },
            Test {
                id: "attributes/conceal",
                heading: "Conceal, SGR 8, ended by 28",
                rows: 6,
                foot: false,
                edge: false,
                look_for: "Each pair of brackets holds an empty stretch: no letter, line or mark shows, but the yellow background stays. After SGR 28, shown shows.",
                wrong_looks_like: "A letter, underline or strike of a concealed run, the yellow background gone, or shown still hidden.",
                draw: conceal,
            },
        ],
    },
    Block {
        title: "Color",
        title_card: false,
        alone: false,
        tests: &[
            Test {
                id: "color/sixteen",
                heading: "16 colors: SGR 30-37 and 90-97, bold",
                rows: 5,
                foot: false,
                edge: false,
                look_for: "Each color's SGR and name in the color it names: the eight colors, their bright forms, then the eight in bold. Black on a black background barely shows.",
                wrong_looks_like: "A name in another color than it names, two names in the same color, or a name in the default color.",
                draw: sixteen,
            },
            Test {
                id: "color/backgrounds",
                heading: "Backgrounds: SGR 40-47 and 100-107",
                rows: 2,
                foot: false,
                edge: false,
                look_for: "The eight background colors, then their bright forms, each behind its number.",
                wrong_looks_like: "A background missing or repeated, or a gap between neighbouring cells.",
                draw: backgrounds,
            },
            Test {
                id: "color/256",
                heading: "256 colors: the cube, the 16, the grays",
                rows: 7,
                foot: false,
                edge: false,
                look_for: "Six rows of the 6x6x6 cube stepping evenly, then the 16 colors and the 24 grays, with no gap between cells.",
                wrong_looks_like: "Two neighbouring cells in one color, or the default background between cells.",
                draw: colors_256,
            },
            Test {
                id: "color/24-bit",
                heading: "24-bit color: SGR 38;2 and 48;2",
                rows: 3,
                foot: false,
                edge: false,
                look_for: "A smooth band of hues, a row of half blocks whose top and bottom halves each ramp, and a phrase with each letter in its own hue.",
                wrong_looks_like: "Steps or a gap in a ramp, or letters all in one color.",
                draw: direct,
            },
            Test {
                id: "color/reverse-dim",
                heading: "Reverse, dim, and SGR 39 and 49",
                rows: 2,
                foot: false,
                edge: false,
                look_for: "Red on blue, then reversed and dimmed; orange on navy, dimmed, reversed, then the default colors.",
                wrong_looks_like: "A reversal that does not swap the colors, dim that does not darken, or a default that keeps the colors before it.",
                draw: reverse_dim,
            },
        ],
    },
    Block {
        title: "Color",
        title_card: false,
        alone: false,
        tests: &[
            Test {
                id: "color/forms",
                heading: "Colon and semicolon forms, SGR 38 48",
                rows: 9,
                foot: false,
                edge: false,
                look_for: "Each colon row draws the same colors as the semicolon row above it, swatch for swatch. Both halves of the last row are bold green on blue.",
                wrong_looks_like: "A colon row in the default color or with empty backgrounds, or one half of the last row plain.",
                draw: forms,
            },
            Test {
                id: "color/grays",
                heading: "Grays: 232-255, then 24-bit steps",
                rows: 5,
                foot: false,
                edge: false,
                look_for: "Two gray ramps from black to white as backgrounds, then the grays as letters on black and on white. On a gray panel, neighbouring steps merge where its levels do.",
                wrong_looks_like: "A step out of order, or a ramp that does not reach black or white.",
                draw: grays,
            },
        ],
    },
    Block {
        title: "Sprites and symbols",
        title_card: false,
        alone: false,
        tests: &[
            Test {
                id: "sprites/boxes",
                heading: "Box drawing",
                rows: 6,
                foot: false,
                edge: false,
                look_for: "Light, heavy, double and rounded boxes closed at every corner, their sides running unbroken down four rows through a junction, then junctions and dashes, each line joining its neighbours.",
                wrong_looks_like: "A gap at a corner or between cells, a dark line between the rows of a side, or a line off the middle of its cell.",
                draw: boxes,
            },
            Test {
                id: "sprites/blocks",
                heading: "Blocks, eighths, quadrants and shades",
                rows: 3,
                foot: false,
                edge: false,
                look_for: "Each block filling its part of the cell exactly, quadrants in place, and shades from light to dark. The last row draws blocks, shades and lines in yellow on blue.",
                wrong_looks_like: "A seam between neighbouring blocks, a block of the wrong size, or the last row without its blue.",
                draw: blocks,
            },
            Test {
                id: "sprites/braille",
                heading: "Braille",
                rows: 3,
                foot: false,
                edge: false,
                look_for: "A smooth wave two rows high in cyan dots, then patterns of dots growing from none to all eight.",
                wrong_looks_like: "Dots off the cell's grid, or a wave broken between its rows.",
                draw: braille,
            },
            Test {
                id: "sprites/legacy",
                heading: "Symbols for Legacy Computing",
                rows: 10,
                foot: false,
                edge: false,
                look_for: "Sextants, octants, wedges and the other block shapes, each filling its cell with no seam. The last three rows stack a sextant band, an octant band and solid Braille. The octant band has teeth and a row of square holes, which is its shape.",
                wrong_looks_like: "A box in place of a shape, a seam between cells or rows, or Braille dots off their grid.",
                draw: legacy,
            },
            Test {
                id: "sprites/nerd-fonts",
                heading: "Nerd Font private use",
                rows: 1,
                foot: false,
                edge: false,
                look_for: "The branch, Powerline arrows and icons where the font set holds Nerd Fonts' symbols, and boxes where it does not.",
                wrong_looks_like: "Half an icon, or an icon spilling into the next cell.",
                draw: nerd_fonts,
            },
        ],
    },
    Block {
        title: "Overline, charsets and rectangles",
        title_card: false,
        alone: false,
        tests: &[
            Test {
                id: "escapes/overline",
                heading: "Overline, SGR 53, ended by 55",
                rows: 6,
                foot: false,
                edge: false,
                look_for: "A line along the top of each overlined run, in the text's color and unbroken across the CJK. It stops at SGR 55, before plain.",
                wrong_looks_like: "No overline, one in the middle or at the bottom of the row, a gap between cells, or plain overlined.",
                draw: overline,
            },
            Test {
                id: "escapes/charsets",
                heading: "DEC special graphics, and REP",
                rows: 8,
                foot: false,
                edge: false,
                look_for: "On each row the left side, drawn through a character set or REP, matches the right side, written in Unicode, character for character.",
                wrong_looks_like: "Letters such as lqqk where lines belong, two sides that differ, or text after a row still in line drawing.",
                draw: charsets,
            },
            Test {
                id: "escapes/rectangles",
                heading: "DECCRA, DECFRA and DECERA",
                rows: 5,
                foot: false,
                edge: false,
                look_for: "The copy matches the source box, colors too. The fill is a solid block of #, and the x's have a blank hole two rows high in their middle.",
                wrong_looks_like: "A copy shifted or missing its colors, a fill or a hole of the wrong size or place, or any of them reaching the labels.",
                draw: rectangles,
            },
        ],
    },
    Block {
        title: "Emoji and scripts",
        title_card: false,
        alone: false,
        tests: &[
            Test {
                id: "emoji/emoji",
                heading: "Emoji: skin tones, ZWJ, flags, keycaps",
                rows: 7,
                foot: false,
                edge: false,
                look_for: "Each emoji whole in two cells: each tone, family, profession, flag and keycap one picture, and each symbol as text with VS15 and as emoji with VS16. The bars of the last two rows line up, as they do only when each emoji takes two cells.",
                wrong_looks_like: "An emoji in pieces or over more than two cells, a sequence drawn as its parts, or bars out of line.",
                draw: emoji,
            },
            Test {
                id: "emoji/utf-8",
                heading: "UTF-8: bytes, script; font shaping",
                rows: 15,
                foot: false,
                edge: false,
                look_for: "Each sample in its script, after its bytes a character: marks on their letters, Hebrew and Arabic right to left, and Arabic joined.",
                wrong_looks_like: "Marks beside their letters, Hebrew or Arabic left to right, or a box where the font set holds the script.",
                draw: utf8,
            },
            Test {
                id: "emoji/wide-margin",
                heading: "Wide characters at the right edge",
                rows: 4,
                foot: true,
                edge: true,
                look_for: "On the first two rows a wide character fills the last two columns: placed there, then typed after the dots. On the third the dots end one column short of the right edge, and the character stands whole at the start of the row below.",
                wrong_looks_like: "Half a character at the right edge, a character lost, or the last column of the third row filled.",
                draw: margin,
            },
        ],
    },
    Block {
        title: "Wide characters in the last column",
        title_card: false,
        alone: true,
        tests: &[Test {
            id: "screen/wide-margin",
            heading: "A wide character put in the last column",
            rows: 4,
            foot: false,
            edge: true,
            look_for: "On the first and third rows, dots run from the label to the screen's right edge and stop one column short of it. The CJK character and the emoji, each put with CHA in that empty last column, wrap whole to the start of the row below, before its arrow.",
            wrong_looks_like: "Half a character or half an emoji in the last column, one lost or drawn over the dots or its label, or a gap in the dots before the last column.",
            draw: wide_margin,
        }],
    },
    Block {
        title: "Ink, the scheme for e-paper",
        title_card: false,
        alone: true,
        tests: &[Test {
            id: "screen/ink-scheme",
            heading: "Ink's colors, set with OSC 4, 10 and 11",
            rows: 12,
            foot: false,
            edge: false,
            look_for: "The whole screen turns to white paper with black text. Red, yellow and magenta, normal and bright, print the same red, as the heading does. Black, green, blue, cyan and the gray explanations print black, and white vanishes into the paper. White text shows only on the red and black backgrounds.",
            wrong_looks_like: "Any color other than black, red and white, the dark background left at the edges, or text other than white lost in the paper.",
            draw: ink_scheme,
        }],
    },
    Block {
        title: "Double-width and double-height lines",
        title_card: false,
        alone: true,
        tests: &[Test {
            id: "screen/double-size",
            heading: "DECDWL, DECDHL and DECSWL: ESC # 3 to 6",
            rows: 14,
            foot: false,
            edge: true,
            look_for: "Each 2x wide row draws its letters twice as wide, and each pair of 2x tall rows joins into one line of letters twice as tall. Each double ruler and row of E, 20 characters, ends where the 40 under it end. The X sits at the screen's right edge.",
            wrong_looks_like: "A double row drawn at normal size, the halves of a tall line out of line or one missing, a double ruler longer or shorter than the one under it, or the X short of the right edge.",
            draw: double_size,
        }],
    },
    Block {
        title: "Scroll region",
        title_card: false,
        alone: true,
        tests: &[Test {
            id: "screen/scroll-region",
            heading: "DECSTBM: a region of six rows",
            rows: 9,
            foot: false,
            edge: false,
            look_for: "Between the two marker lines, lines 7 to 12 of 12, in order. The markers, the heading and everything above them stay where they were.",
            wrong_looks_like: "Lines 1 to 6 still showing, a marker line or the heading scrolled away, or numbered lines outside the markers.",
            draw: scroll_region,
        }],
    },
    Block {
        title: "Right-to-left text",
        title_card: false,
        alone: true,
        tests: &[Test {
            id: "screen/bidi",
            heading: "Bidirectional text, and mode 2501",
            rows: 9,
            foot: false,
            edge: true,
            look_for: "Hebrew runs read from the right: alef, like an X, ends each Hebrew word at its right, 123 still reads 123, and brackets face what they hold. The last two rows end at the screen's right edge, and the Arabic letters join into one word. Where the font has no Hebrew or Arabic, their letters draw as boxes in the same places.",
            wrong_looks_like: "Alef at the left of its word, 321, a bracket facing away, a last row at the left edge, or Arabic letters apart.",
            draw: bidi,
        }],
    },
    Block {
        title: "Reverse video for the screen",
        title_card: false,
        alone: true,
        tests: &[Test {
            id: "screen/reverse-screen",
            heading: "DECSCNM: CSI ? 5 h",
            rows: 4,
            foot: false,
            edge: false,
            look_for: "The whole screen inverted to its edges, the title bar and the heading too: dark text on a light background. Each colored word turns to dark letters on its color, yellow on blue to blue on yellow, and reversed to light letters on dark.",
            wrong_looks_like: "Only some rows inverted, a dark background left at the edges, or a colored word that lost its color.",
            draw: reverse_screen,
        }],
    },
    Block {
        title: "Palette change",
        title_card: false,
        alone: true,
        tests: &[Test {
            id: "screen/palette-change",
            heading: "OSC 4 after the text is written",
            rows: 6,
            foot: false,
            edge: false,
            look_for: "Every word written in color 1 shows orange, the background of on color 1 too, though color 1 was red when they were written. The color 9 words stay bright red.",
            wrong_looks_like: "A color 1 word still red, only some of them orange, or the color 9 words changed too.",
            draw: palette_change,
        }],
    },
];

/// The card's blocks.
pub const BLOCKS: usize = CARD.len();

/// A run of a block's rows that a screen shows whole: the title card's
/// facts and rule, or a test from its heading to its last row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Unit {
    /// The test, by its index in the block; `None` for the title card.
    pub test: Option<usize>,
    /// The block's rows it takes, `start` to `end` less one.
    pub start: usize,
    pub end: usize,
    /// Whether it sits at the block's foot ([`Test::foot`]).
    pub foot: bool,
}

/// The runs of `block`'s rows, top to bottom. The tests follow one another
/// from the row below the title bar, or below the title card, and a test
/// at the foot ends on the block's last row.
pub(crate) fn units(block: usize) -> Vec<Unit> {
    let b = &CARD[block];
    let mut out = Vec::new();
    let mut row = 1;
    if b.title_card {
        out.push(Unit {
            test: None,
            start: 1,
            end: TITLE_CARD_ROWS,
            foot: false,
        });
        row = TITLE_CARD_ROWS;
    }
    for (i, t) in b.tests.iter().enumerate() {
        let start = if t.foot { BLOCK_ROWS - 1 - t.rows } else { row };
        out.push(Unit {
            test: Some(i),
            start,
            end: start + 1 + t.rows,
            foot: t.foot,
        });
        row = start + 1 + t.rows;
    }
    out
}

/// What the title card at the top of the first block names: the label at
/// the right of its bar, and its facts, each a label and a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    pub label: String,
    pub facts: Vec<(String, String)>,
}

impl Head {
    /// The title card of `profile`'s card on `layout`: the profile's name,
    /// and its display, cell, grid, depth, font set and display class, in
    /// an order that fits every profile's facts in three rows.
    pub fn of(profile: &Profile, layout: &Layout) -> Head {
        let facts = [
            ("display", format!("{}x{}", profile.width, profile.height)),
            ("cell", format!("{}x{}", profile.cell.0, profile.cell.1)),
            ("grid", format!("{}x{}", layout.cols, layout.rows)),
            ("depth", profile.depth.to_owned()),
            ("set", profile.glyphs.set().to_owned()),
            ("class", profile.class.to_owned()),
        ];
        Head {
            label: profile.name.to_owned(),
            facts: facts.map(|(l, v)| (l.to_owned(), v)).to_vec(),
        }
    }
}

/// One slice of a block being written: where the page places it, and the
/// caller's first row.
struct Writer<'a> {
    out: &'a mut String,
    layout: &'a Layout,
    placed: Placed,
    /// The grid row the page's first row is drawn at.
    origin: usize,
    roles: Roles,
}

impl Writer<'_> {
    /// The grid's row, from 0, that shows the block's `row`; `None` where
    /// another slice shows it.
    fn at(&self, row: usize) -> Option<usize> {
        self.layout
            .row(self.placed.block, self.placed.slice, row)
            .map(|r| self.origin + self.placed.top + r)
    }

    /// `text` at the block's `row` and `col`, then SGR 0; nothing where the
    /// page shows another slice of the block.
    fn put(&mut self, row: usize, col: usize, text: &str) {
        debug_assert!(row < BLOCK_ROWS && col < BLOCK_COLS);
        let Some(at) = self.at(row) else {
            return;
        };
        let _ = write!(
            self.out,
            "\x1b[{};{}H{text}\x1b[m",
            at + 1,
            self.placed.left + col + 1
        );
    }

    /// The block's title bar across its first row, or the title card for
    /// the first block, and its number at the right of its last row in the
    /// explanation's color.
    fn frame(&mut self, head: &Head) {
        let n = self.placed.block;
        let b = &CARD[n];
        if b.title_card {
            let rows = title::card(BLOCK_COLS, "VTium test card", &head.label, &head.facts);
            let (bar, rest) = rows.split_first().expect("a bar");
            let (rule, facts) = rest.split_last().expect("a rule");
            debug_assert!(facts.len() <= TITLE_CARD_ROWS - 2, "{facts:?}");
            self.put(0, 0, bar);
            for (i, f) in facts.iter().take(TITLE_CARD_ROWS - 2).enumerate() {
                self.put(1 + i, 0, f);
            }
            self.put(TITLE_CARD_ROWS - 1, 0, rule);
        } else {
            self.put(0, 0, &title::bar(BLOCK_COLS, b.title, ""));
        }
        let foot = format!("{}/{}", n + 1, BLOCKS);
        let number = format!("{}{foot}", self.roles.explanation);
        self.put(BLOCK_ROWS - 1, BLOCK_COLS - foot.len(), &number);
    }
}

/// The rows of one test below its heading, as its drawing writes them:
/// row 0 is the row below the heading.
struct Pen<'w, 'a> {
    w: &'w mut Writer<'a>,
    first: usize,
    rows: usize,
}

/// A run of a line, drawn as an explanation or as the article.
enum Part<'a> {
    Explain(&'a str),
    Article(&'a str),
}

impl Pen<'_, '_> {
    /// The article `text`, in the SGRs it carries, at `row` and `col`.
    fn article(&mut self, row: usize, col: usize, text: &str) {
        debug_assert!(row < self.rows);
        self.w.put(self.first + row, col, text);
    }

    /// `parts` one after another from `row` and `col`, each from SGR 0, so
    /// no article's pen reaches an explanation after it.
    fn line(&mut self, row: usize, col: usize, parts: &[Part<'_>]) {
        let mut text = String::new();
        for part in parts {
            match part {
                Part::Explain(s) => {
                    let _ = write!(text, "\x1b[m{}{s}", self.w.roles.explanation);
                }
                Part::Article(s) => {
                    let _ = write!(text, "\x1b[m{s}");
                }
            }
        }
        self.article(row, col, &text);
    }

    /// The columns from the test's left edge to the grid's second last.
    fn to_margin(&self) -> usize {
        self.w.layout.cols - (self.w.placed.left + 1)
    }

    /// The leader dots from the test's column `col` to the grid's right
    /// edge, less the last `room` columns, which the character after them
    /// takes or wraps from. A run that reaches the edge shows the reader
    /// where the grid's last column is.
    fn leader(&self, col: usize, room: usize) -> String {
        let n = self.to_margin() + 1 - col - room;
        std::iter::repeat_n('·', n).collect()
    }

    /// The grid's row and column, each from 1 as CUP counts them, of the
    /// test's `row` and `col`: where a sequence that names a rectangle by
    /// its corners finds them.
    fn grid(&self, row: usize, col: usize) -> (usize, usize) {
        let at = self.w.at(self.first + row).expect("a test is shown whole");
        (at + 1, self.w.placed.left + col + 1)
    }
}

/// Page `page` of the card for `profile` on `layout`: what an earlier page
/// set put back ([`RESET`]), a cleared screen, the cursor hidden, and the
/// page's blocks.
pub fn page(profile: &Profile, layout: &Layout, page: usize) -> Vec<u8> {
    let mut out = RESET.to_vec();
    out.extend(b"\x1b[?25l\x1b[H\x1b[2J");
    out.extend(page_at(&Head::of(profile, layout), layout, page, 0));
    out
}

/// The blocks of page `page` on `layout`, the first block's title card
/// naming `head`, with the page's first row on the grid's row `origin`,
/// from 0. It neither clears the screen nor hides the cursor, so a caller
/// can keep rows of its own above and below the page.
pub fn page_at(head: &Head, layout: &Layout, page: usize, origin: usize) -> Vec<u8> {
    write(head, layout, page, origin, ROLES).into_bytes()
}

/// The page's blocks with each role drawn in `roles`.
fn write(head: &Head, layout: &Layout, page: usize, origin: usize, roles: Roles) -> String {
    let mut out = String::new();
    for placed in layout.blocks(page) {
        Writer {
            out: &mut out,
            layout,
            placed,
            origin,
            roles,
        }
        .frame(head);
    }
    for (placed, i) in layout.tests(page) {
        let test = &CARD[placed.block].tests[i];
        let unit = units(placed.block)
            .into_iter()
            .find(|u| u.test == Some(i))
            .expect("every test has its rows");
        let mut w = Writer {
            out: &mut out,
            layout,
            placed,
            origin,
            roles,
        };
        let heading = format!("{}{}", roles.heading, test.heading);
        w.put(unit.start, 0, &heading);
        (test.draw)(&mut Pen {
            w: &mut w,
            first: unit.start + 1,
            rows: test.rows,
        });
    }
    out
}

/// SGR `params` as an escape.
fn sgr(params: &str) -> String {
    format!("\x1b[{params}m")
}

/// The characters `first` to `last`, every `step`th.
fn run(first: u32, last: u32, step: usize) -> String {
    (first..=last)
        .step_by(step)
        .filter_map(char::from_u32)
        .collect()
}

fn ascii(p: &mut Pen<'_, '_>) {
    p.article(0, 0, &run(0x21, 0x48, 1));
    p.article(1, 0, &run(0x49, 0x70, 1));
    p.article(2, 0, &run(0x71, 0x7e, 1));
}

fn latin(p: &mut Pen<'_, '_>) {
    p.article(0, 0, "ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖØÙÚÛÜÝÞß");
    p.article(1, 0, "àáâãäåæçèéêëìíîïðñòóôõöøùúûüýþÿ ¡¿«»");
    p.article(2, 0, "ĀāĂăĄąĆćČčĎďĒēĘęĚěĞğĪīĮįİıŁłŃńŇňŐőŒœŘř");
    p.article(3, 0, "ŚśŞşŠšŢţŤťŮůŰűŸŹźŻżŽžƒǍǎǦǧȘșȚț");
}

fn greek_cyrillic(p: &mut Pen<'_, '_>) {
    p.article(0, 0, "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ ΆΈΉΊΌΎΏ");
    p.article(1, 0, "αβγδεζηθικλμνξοπρςστυφχψω άέήίόύώϊϋ");
    p.article(2, 0, "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ ЄІЇЎ");
    p.article(3, 0, "абвгдеёжзийклмнопрстуфхцчшщъыьэюя єіїў");
}

/// Letters built from a base and its marks, between bars, over the same
/// letters precomposed and a row of x: the bars line up only when each
/// letter takes one cell. Then two words both ways.
fn combining(p: &mut Pen<'_, '_>) {
    let rows = [
        (
            "marks ",
            "|e\u{301}|a\u{300}|o\u{302}|n\u{303}|u\u{308}|c\u{327}|A\u{30a}|z\u{30c}|a\u{303}\u{300}|",
        ),
        ("single", "|é|à|ô|ñ|ü|ç|Å|ž|ã\u{300}|"),
        ("x     ", "|x|x|x|x|x|x|x|x|x|"),
        ("words ", "|cafe\u{301} man\u{303}ana|café mañana|"),
    ];
    for (i, (label, article)) in rows.iter().enumerate() {
        p.line(i, 0, &[Part::Explain(label), Part::Article(article)]);
    }
}

/// CJK, Hangul and fullwidth forms, then bars between CJK characters over
/// bars between pairs of letters, which line up only when each CJK
/// character takes two cells.
fn cjk(p: &mut Pen<'_, '_>) {
    p.article(0, 0, "漢字 中文 日本語 ひらがな カタカナ");
    p.article(1, 0, "한국어 한글 훈민정음 ＡＢＣ１２３");
    p.article(2, 0, "|一|二|三|四|五|  a中b文c");
    p.article(3, 0, "|ab|cd|ef|gh|ij|");
}

fn symbols(p: &mut Pen<'_, '_>) {
    p.article(0, 0, "‘’ “” – — … • † ‡ ‰ ′ ″ ‹› ¶ § © ® ™");
    p.article(1, 0, "←↑→↓↔↕⇐⇒⇔ ∀∂∃∅∇∈∉∏∑−√∞∧∨∩∪≈≠≡≤≥");
    p.article(2, 0, "€£¥¢₹₽₩₿ ½¼¾ ⁰¹²³ⁿ ₀₁₂ ♠♣♥♦ ★☆");
}

/// The sample the attributes draw in.
const SAMPLE: &str = "Sphinx of black quartz";

/// Each attribute vtium draws, on a line with its SGR.
fn each_attribute(p: &mut Pen<'_, '_>) {
    let lines: [(&str, &str); 9] = [
        ("plain", ""),
        ("1 bold", "1"),
        ("2 dim", "2"),
        ("3 italic", "3"),
        ("7 reverse", "7"),
        ("8 conceal", "8"),
        ("9 strike", "9"),
        ("1;2", "1;2"),
        ("1;7;9", "1;7;9"),
    ];
    for (i, (label, params)) in lines.iter().enumerate() {
        let label = format!("{label:<10}");
        let sample = format!("{}{SAMPLE}", sgr(params));
        p.line(i, 0, &[Part::Explain(&label), Part::Article(&sample)]);
    }
}

/// The resets, one a word: italic, underline and strike go in turn, then
/// bold, blink and conceal together.
fn resets(p: &mut Pen<'_, '_>) {
    p.line(
        0,
        0,
        &[
            Part::Explain("22-29 off "),
            Part::Article(
                "\x1b[1;3;4;5;8;9mSph\x1b[23minx\x1b[24m of\x1b[29m black\x1b[22;25;28m quartz",
            ),
        ],
    );
}

/// The five styles, then 4:0 and SGR 24 each ending one in the middle of
/// a line.
fn underline_styles(p: &mut Pen<'_, '_>) {
    let styles = ["single", "double", "curly", "dotted", "dashed"];
    for (i, style) in styles.iter().enumerate() {
        let n = i + 1;
        let label = format!("4:{n} {style:<7}");
        let sample = format!("\x1b[4:{n}m{SAMPLE}");
        p.line(i, 0, &[Part::Explain(&label), Part::Article(&sample)]);
    }
    p.line(
        5,
        0,
        &[
            Part::Explain("4:0, 24    "),
            Part::Article("\x1b[4:3mcurly\x1b[4:0m off \x1b[4:2mdouble\x1b[24m off"),
        ],
    );
}

fn underline_colors(p: &mut Pen<'_, '_>) {
    let colored: [(&str, &str); 5] = [
        ("58;5;196", "4:1;58;5;196"),
        ("58:2::0:192:255", "4:2;58:2::0:192:255"),
        ("58;5;46", "4:3;58;5;46"),
        ("58:5:226", "4:4;58:5:226"),
        ("58;2;255;128;0", "4:5;58;2;255;128;0"),
    ];
    for (i, (label, params)) in colored.iter().enumerate() {
        let label = format!("{label:<16}");
        let sample = format!("{}quartz judge", sgr(params));
        p.line(i, 0, &[Part::Explain(&label), Part::Article(&sample)]);
    }
    // a color for an underline that is not there
    p.line(
        5,
        0,
        &[
            Part::Explain("58;5;196 alone  "),
            Part::Article("\x1b[58;5;196mquartz judge"),
        ],
    );
}

/// The strike across CJK, in reverse video, over a red curly underline,
/// and ended by SGR 29 in the middle of a line.
fn strike(p: &mut Pen<'_, '_>) {
    let rows: [(&str, &str); 4] = [
        ("9 wide", "\x1b[9m中文 日本語"),
        ("9;7", "\x1b[9;7mstruck, reversed"),
        ("9;4:3;58", "\x1b[9;4:3;58;5;196mstruck, red curl"),
        ("9, 29", "\x1b[9mstruck\x1b[29m plain"),
    ];
    for (i, (label, article)) in rows.iter().enumerate() {
        let label = format!("{label:<10}");
        p.line(i, 0, &[Part::Explain(&label), Part::Article(article)]);
    }
}

/// Concealed text between brackets: colored, on a background, reversed,
/// underlined and struck, wide, and ended by SGR 28.
fn conceal(p: &mut Pen<'_, '_>) {
    let rows: [(&str, &str); 6] = [
        ("8;31", "\x1b[8;31mhidden red"),
        ("8;30;43", "\x1b[8;30;43mon yellow"),
        ("8;7", "\x1b[8;7mreversed"),
        ("8;4;9", "\x1b[8;4;9munder, struck"),
        ("8 wide", "\x1b[8m中文 wide"),
        ("8, 28", "\x1b[8mhidden\x1b[28m shown"),
    ];
    for (i, (label, article)) in rows.iter().enumerate() {
        let label = format!("{label:<10}");
        p.line(
            i,
            0,
            &[
                Part::Explain(&label),
                Part::Article("["),
                Part::Article(article),
                Part::Article("]"),
            ],
        );
    }
}

fn together(p: &mut Pen<'_, '_>) {
    p.article(
        0,
        0,
        "\x1b[38;5;45;4:3;58;5;196mcyan, a red curl\x1b[m \x1b[9;31mred, struck",
    );
    p.article(1, 0, "\x1b[36;9;4;58;5;226mcyan struck, yellow underline");
    p.article(2, 0, "\x1b[7;4;58;5;201mreversed, magenta underline");
    // SGR 59 puts the underline back in the text's color
    p.article(3, 0, "\x1b[2;4;33;58;5;196;59mdim yellow, underlined");
    p.article(4, 0, "\x1b[1;21;38;2;255;160;0mbold orange, SGR 21 doubled");
}

/// The 16 colors as foreground, each its SGR and its name, four a row;
/// then the eight in bold.
fn sixteen(p: &mut Pen<'_, '_>) {
    const NAMES: [&str; 8] = [
        "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    ];
    for (first, base) in [(0, 30), (2, 90)] {
        for half in 0..2 {
            let s: Vec<String> = (half * 4..half * 4 + 4)
                .map(|i| format!("\x1b[{}m{} {}\x1b[m", base + i, base + i, NAMES[i]))
                .collect();
            p.article(first + half, 0, &s.join("  "));
        }
    }
    let s: String = (0..8)
        .map(|i| format!("\x1b[1;{}m 1;{}", 30 + i, 30 + i))
        .collect();
    p.article(4, 0, &s);
}

fn backgrounds(p: &mut Pen<'_, '_>) {
    for (row, base) in [(0, 40), (1, 100)] {
        let s: String = (0..8)
            .map(|i| format!("{}{:^5}", sgr(&(base + i).to_string()), base + i))
            .collect();
        p.article(row, 0, &s);
    }
}

/// The 256-color cube, then the 16 and the grays.
fn colors_256(p: &mut Pen<'_, '_>) {
    for g in 0..6 {
        let s: String = (0..6)
            .flat_map(|r| (0..6).map(move |bl| 16 + 36 * r + 6 * g + bl))
            .map(|i| format!("\x1b[48;5;{i}m "))
            .collect();
        p.article(g, 0, &s);
    }
    let s: String = (0..16)
        .chain(232..256)
        .map(|i| format!("\x1b[48:5:{i}m "))
        .collect();
    p.article(6, 0, &s);
}

/// Eight colors as text and as backgrounds, by index and in 24 bits, each
/// in the semicolon form and then the colon form, and bold green on blue
/// with the two forms in one sequence and in the semicolon form alone.
fn forms(p: &mut Pen<'_, '_>) {
    const INDEX: [&str; 8] = ["196", "208", "226", "46", "51", "21", "129", "201"];
    const RGB: [&str; 8] = [
        "255:40:40",
        "255:150:0",
        "230:220:0",
        "40:200:80",
        "0:200:220",
        "40:80:255",
        "150:60:220",
        "240:60:180",
    ];
    let rows: [(&str, &str, &[&str; 8], &str); 8] = [
        ("38;5;n", "38;5;", &INDEX, "██"),
        ("38:5:n", "38:5:", &INDEX, "██"),
        ("48;5;n", "48;5;", &INDEX, "  "),
        ("48:5:n", "48:5:", &INDEX, "  "),
        ("38;2;r;g;b", "38;2;", &RGB, "██"),
        ("38:2::r:g:b", "38:2::", &RGB, "██"),
        ("48;2;r;g;b", "48;2;", &RGB, "  "),
        ("48:2::r:g:b", "48:2::", &RGB, "  "),
    ];
    for (i, (label, prefix, colors, swatch)) in rows.iter().enumerate() {
        let sep = if prefix.contains(':') { ":" } else { ";" };
        let s: String = colors
            .iter()
            .map(|c| format!("\x1b[{prefix}{}m{swatch}\x1b[m ", c.replace(':', sep)))
            .collect();
        let label = format!("{label:<12}");
        p.line(i, 0, &[Part::Explain(&label), Part::Article(&s)]);
    }
    p.line(
        8,
        0,
        &[
            Part::Article("\x1b[1;38:5:46;48;5;19mbold green on blue"),
            Part::Explain(" = "),
            Part::Article("\x1b[1;38;5;46;48;5;19mbold green on blue"),
        ],
    );
}

/// `i` of `n` evenly spaced steps from 0 to 255.
fn ramp(i: usize, n: usize) -> u8 {
    (i * 255 / (n - 1)) as u8
}

/// 24-bit hues as backgrounds, as foreground over background in half
/// blocks, and a letter at a time.
fn direct(p: &mut Pen<'_, '_>) {
    let s: String = (0..BLOCK_COLS)
        .map(|i| {
            let (r, g, bl) = hue(i * 360 / BLOCK_COLS);
            format!("\x1b[48;2;{r};{g};{bl}m ")
        })
        .collect();
    p.article(0, 0, &s);
    let s: String = (0..BLOCK_COLS)
        .map(|i| {
            let v = ramp(i, BLOCK_COLS);
            format!("\x1b[38;2;0;{v};0;48;2;{v};0;{}m▀", 255 - v)
        })
        .collect();
    p.article(1, 0, &s);
    let s: String = "every letter its own hue"
        .chars()
        .enumerate()
        .map(|(i, c)| {
            let (r, g, bl) = hue(i * 15);
            format!("\x1b[1;38;2;{r};{g};{bl}m{c}")
        })
        .collect();
    p.article(2, 0, &s);
}

fn reverse_dim(p: &mut Pen<'_, '_>) {
    p.article(
        0,
        0,
        "\x1b[31;44m red on blue \x1b[7m reversed \x1b[27;2m dimmed ",
    );
    p.article(
        1,
        0,
        "\x1b[38;5;208;48;5;18m orange on navy \x1b[2m dim \x1b[22;7m reversed \x1b[27;39;49m default",
    );
}

/// The grays a gray panel's levels and conversion show on: the 24 grays
/// and a 24-bit ramp as backgrounds, then the grays and a 24-bit ramp as
/// text on black and on white.
fn grays(p: &mut Pen<'_, '_>) {
    let s: String = (232..256).map(|i| format!("\x1b[48;5;{i}m ")).collect();
    p.article(0, 0, &s);
    let s: String = (0..BLOCK_COLS)
        .map(|i| {
            let v = ramp(i, BLOCK_COLS);
            format!("\x1b[48:2::{v}:{v}:{v}m ")
        })
        .collect();
    p.article(1, 0, &s);
    const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWX";
    for (row, on) in [(2, "49"), (3, "48;2;255;255;255")] {
        let s: String = (232..256)
            .zip(LETTERS.chars())
            .map(|(i, c)| format!("\x1b[{on};38;5;{i}m{c}"))
            .collect();
        p.article(row, 0, &s);
    }
    let half = BLOCK_COLS / 2;
    let s: String = ["49", "48;2;255;255;255"]
        .iter()
        .flat_map(|on| {
            (0..half).map(move |i| {
                let v = ramp(i, half);
                format!("\x1b[{on};38;2;{v};{v};{v}m{}", char::from(b'a' + i as u8))
            })
        })
        .collect();
    p.article(4, 0, &s);
}

/// The color `deg` degrees round the hue circle, at full saturation.
fn hue(deg: usize) -> (u8, u8, u8) {
    let x = |d: usize| ((d % 60) * 255 / 60) as u8;
    match (deg % 360) / 60 {
        0 => (255, x(deg), 0),
        1 => (255 - x(deg), 255, 0),
        2 => (0, 255, x(deg)),
        3 => (0, 255 - x(deg), 255),
        4 => (x(deg), 0, 255),
        _ => (255, 0, 255 - x(deg)),
    }
}

/// One period of a sine wave, 20 dots wide and 8 tall: each dot's height.
const WAVE: [usize; 20] = [4, 5, 6, 6, 7, 7, 7, 6, 6, 5, 4, 2, 1, 1, 0, 0, 0, 1, 1, 2];

/// The Braille cells of a wave 80 dots wide and 8 tall: two rows of 40.
fn braille_wave() -> [String; 2] {
    // the dot bits of a Braille cell's column and row
    const BITS: [[u32; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];
    let mut cells = [[0u32; BLOCK_COLS]; 2];
    for x in 0..BLOCK_COLS * 2 {
        let y = 7 - WAVE[x % WAVE.len()];
        cells[y / 4][x / 2] |= BITS[x % 2][y % 4];
    }
    cells.map(|row| {
        row.iter()
            .filter_map(|&bits| char::from_u32(0x2800 + bits))
            .collect()
    })
}

/// Light, heavy, double and rounded boxes, each naming its weight, with
/// sides that run down four rows through a junction; then junctions and
/// dashes.
fn boxes(p: &mut Pen<'_, '_>) {
    let boxes: [(&str, [char; 8]); 4] = [
        ("light", ['┌', '─', '┐', '│', '├', '┤', '└', '┘']),
        ("heavy", ['┏', '━', '┓', '┃', '┣', '┫', '┗', '┛']),
        ("double", ['╔', '═', '╗', '║', '╠', '╣', '╚', '╝']),
        ("round", ['╭', '─', '╮', '│', '├', '┤', '╰', '╯']),
    ];
    for (i, (name, [tl, h, tr, v, jl, jr, bl, br])) in boxes.iter().enumerate() {
        let h7: String = std::iter::repeat_n(*h, 7).collect();
        let (v, name) = (v.to_string(), format!("{name:^7}"));
        p.article(0, i * 10, &format!("{tl}{h7}{tr}"));
        p.line(
            1,
            i * 10,
            &[Part::Article(&v), Part::Explain(&name), Part::Article(&v)],
        );
        p.article(2, i * 10, &format!("{jl}{h7}{jr}"));
        p.article(3, i * 10, &format!("{v}       {v}"));
        p.article(4, i * 10, &format!("{bl}{h7}{br}"));
    }
    p.article(5, 0, "┼┬┴├┤╋┳┻┣┫╬╦╩╠╣╪╫┿╂ ┄┅┈┉╌╍ ╱╲╳ ╴╵╶╷");
}

fn blocks(p: &mut Pen<'_, '_>) {
    p.article(0, 0, "▀▄█▌▐ ▁▂▃▄▅▆▇█ ▏▎▍▌▋▊▉ ▖▗▘▙▚▛▜▝▞▟");
    p.article(1, 0, "░░▒▒▓▓██ ▔▕ \x1b[32m▓▒░\x1b[33m░▒▓\x1b[m ⣿⡇⠿⠛");
    p.article(2, 0, "\x1b[33;44m██▀▄▌▐░▒▓ ┼╋╬ ╭╮╰╯ ▖▗▘▝");
}

/// A wave two rows high, then 40 patterns from no dot to all eight.
fn braille(p: &mut Pen<'_, '_>) {
    let [top, bottom] = braille_wave();
    p.article(0, 0, &format!("\x1b[36m{top}"));
    p.article(1, 0, &format!("\x1b[36m{bottom}"));
    let s: String = (0..BLOCK_COLS as u32)
        .filter_map(|i| char::from_u32(0x2800 + i * 255 / 39))
        .collect();
    p.article(2, 0, &s);
}

/// Sextants, octants and the rest of Symbols for Legacy Computing's block
/// shapes.
fn legacy(p: &mut Pen<'_, '_>) {
    p.article(0, 0, &run(0x1fb00, 0x1fb27, 1));
    p.article(
        1,
        0,
        &format!("{} {}", run(0x1fb28, 0x1fb3b, 1), run(0x1cd00, 0x1cd12, 1)),
    );
    p.article(2, 0, &run(0x1cd13, 0x1cde5, 6));
    p.article(3, 0, &run(0x1fb3c, 0x1fb63, 1));
    p.article(4, 0, &run(0x1fb64, 0x1fb8b, 1));
    p.article(
        5,
        0,
        &format!(
            "{}{}{}{}",
            run(0x1fb8c, 0x1fb92, 1),
            run(0x1fb94, 0x1fbaf, 1),
            run(0x1fbbd, 0x1fbbf, 1),
            run(0x1cea0, 0x1cea1, 1)
        ),
    );
    p.article(
        6,
        0,
        &format!("{}{}", run(0x1fbce, 0x1fbef, 1), run(0x1cea2, 0x1cea7, 1)),
    );
    // A sextant band and an octant band across three rows, beside solid
    // Braille. No octant fills a plain band, so the octant band, octants
    // 678 over 123678 over 123, has teeth and a row of square holes.
    let solid = "⣿⣿⣿⣿⣿⣿⣿⣿";
    p.article(
        7,
        0,
        &format!("🬭🬭🬭🬭🬭🬭 \u{1cdcb}\u{1cdcb}\u{1cdcb}\u{1cdcb}\u{1cdcb}\u{1cdcb} {solid}"),
    );
    p.article(
        8,
        0,
        &format!("🬰🬰🬰🬰🬰🬰 \u{1cdd2}\u{1cdd2}\u{1cdd2}\u{1cdd2}\u{1cdd2}\u{1cdd2} {solid}"),
    );
    p.article(
        9,
        0,
        &format!("🬂🬂🬂🬂🬂🬂 \u{1cd02}\u{1cd02}\u{1cd02}\u{1cd02}\u{1cd02}\u{1cd02} {solid}"),
    );
}

fn nerd_fonts(p: &mut Pen<'_, '_>) {
    p.article(
        0,
        0,
        "\u{e0a0} \u{e0b0}\u{e0b1}\u{e0b2}\u{e0b3} \u{f015} \u{f07b} \u{f09b} \u{e7a8} \u{f121} \u{f0e7} \u{f303}",
    );
}

/// Color emoji single and with skin tones, ZWJ sequences, flags, keycaps,
/// and VS15 against VS16.
fn emoji(p: &mut Pen<'_, '_>) {
    p.article(0, 0, "😀 😂 🥲 🤖 👻 🦀 🌍 🍕 ⚡ 🎉");
    p.article(
        1,
        0,
        "👋 👋\u{1f3fb} 👋\u{1f3fc} 👋\u{1f3fd} 👋\u{1f3fe} 👋\u{1f3ff} 👍\u{1f3fd} 🧑\u{1f3ff}",
    );
    p.article(
        2,
        0,
        "👨\u{200d}👩\u{200d}👧\u{200d}👦 👩\u{200d}💻 🧑\u{200d}🚀 👨\u{200d}🍳 🏳\u{fe0f}\u{200d}🌈 🐻\u{200d}❄\u{fe0f}",
    );
    p.article(
        3,
        0,
        "🇫🇮 🇯🇵 🇧🇷 🇺🇦 🇰🇪 🇺🇸 🏴\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}",
    );
    p.line(
        4,
        0,
        &[
            Part::Article("1\u{fe0f}\u{20e3} #\u{fe0f}\u{20e3} *\u{fe0f}\u{20e3} "),
            Part::Explain("VS15|16"),
            Part::Article(" ☺\u{fe0e}|☺\u{fe0f}| ✈\u{fe0e}|✈\u{fe0f}| ♥\u{fe0e}|♥\u{fe0f}|"),
        ],
    );
    // bars beside each emoji, over bars beside pairs of letters
    p.article(
        5,
        0,
        "|😀|👨\u{200d}👩\u{200d}👧|🇳🇴|1\u{fe0f}\u{20e3}|👍\u{1f3fd}|❤\u{fe0f}|",
    );
    p.article(6, 0, "|ab|cd|ef|gh|ij|kl|");
}

/// UTF-8 samples of 2, 3 and 4 bytes a character, each after its bytes
/// and script, and drawn as vtium draws it: shaped where the font set's
/// fonts shape the script, and from each character's glyph elsewhere.
fn utf8(p: &mut Pen<'_, '_>) {
    let samples: [(&str, &str); 15] = [
        (
            "2 Latin",
            "a\u{308}\u{327}\u{301} o\u{306}\u{324}\u{303} e\u{323}\u{302}\u{300} u\u{308}\u{301}\u{308} x\u{334}\u{335}\u{336}",
        ),
        ("2 Armenian", "Բարեւ աշխարհ"),
        ("2 Hebrew", "שָׁלוֹם עוֹלָם"),
        ("2 Arabic", "مرحبا بالعالم"),
        ("3 Polytonic", "ἀρχὴ ᾅδης ῥῆμα"),
        ("3 Devanagari", "नमस्ते दुनिया"),
        ("3 Tamil", "வணக்கம் உலகம்"),
        ("3 Thai", "สวัสดีชาวโลก"),
        ("3 Georgian", "გამარჯობა"),
        ("3 Ethiopic", "ሰላም ለዓለም"),
        (
            "3 Jamo",
            "\u{1112}\u{119e}\u{11ab} \u{1100}\u{119e}\u{11af} \u{110b}\u{119e}\u{11ab}",
        ),
        ("4 CJK Ext B", "𠀀 𠀋 𡈽 𠀃 𠜎"),
        ("4 Math", "𝐀𝐁𝐂 𝑥𝑦𝑧 𝔄𝔅 𝕏𝕐 𝟘𝟙𝟚"),
        ("4 Gothic", "𐌲𐌿𐍄𐌹𐍃𐌺"),
        ("4 Legacy", "🯰🯱🯲🯳🯴🯵🯶🯷🯸🯹 🯀🯁🯂🯃"),
    ];
    for (i, (label, sample)) in samples.iter().enumerate() {
        let label = format!("{label:<13}");
        p.line(i, 0, &[Part::Explain(&label), Part::Article(sample)]);
    }
}

/// Wide characters at the grid's right edge: one placed with CHA in the
/// last two columns, which fits; one typed after dots that leave two
/// columns, which fits; and one typed where only the last column is left,
/// which wraps whole to the first column of the row below. The dots run
/// past the block when the grid is wider: the last block that shares a
/// page has no neighbour to its right. The row below the wrap is the
/// block's last, whose first two columns are blank in every block, so only
/// one case can wrap there.
fn margin(p: &mut Pen<'_, '_>) {
    let dots = p.to_margin();
    debug_assert!(dots >= BLOCK_COLS - 1);
    let (_, last_two) = p.grid(0, dots - 1);
    let placed = format!("\x1b[{last_two}G中");
    p.line(
        0,
        0,
        &[
            Part::Explain("placed in the last two"),
            Part::Article(&placed),
        ],
    );
    p.article(1, 0, &format!("{}字", p.leader(0, 2)));
    p.article(2, 0, &format!("{}界", p.leader(0, 1)));
}

/// Overline across text, colors, an underline, a strike and wide
/// characters, then ended by SGR 55 in the middle of a line.
fn overline(p: &mut Pen<'_, '_>) {
    let rows: [(&str, &str); 6] = [
        ("53", "\x1b[53moverlined text"),
        ("53;31", "\x1b[53;31moverlined red"),
        ("53;4", "\x1b[53;4moverlined, under"),
        ("53;9", "\x1b[53;9moverlined, struck"),
        ("53 wide", "\x1b[53m中文 日本語"),
        ("53, 55", "\x1b[53moverlined\x1b[55m plain"),
    ];
    for (i, (label, article)) in rows.iter().enumerate() {
        let label = format!("{label:<10}");
        p.line(i, 0, &[Part::Explain(&label), Part::Article(article)]);
    }
}

/// Text drawn through a character set or REP, each beside the same text
/// written in Unicode: DEC special graphics in G0 (ESC ( 0, then ESC ( B),
/// the same set in G1 shifted in with SO and out with SI, and REP. Each run
/// puts the character sets back, so no other line draws through them.
fn charsets(p: &mut Pen<'_, '_>) {
    let rows: [(&str, &str, &str); 8] = [
        ("\x1b(0lqqqwqqqk\x1b(B", "┌───┬───┐", "ESC ( 0, ESC ( B"),
        ("\x1b(0x   x   x\x1b(B", "│   │   │", ""),
        ("\x1b(0tqqqnqqqu\x1b(B", "├───┼───┤", ""),
        ("\x1b(0mqqqvqqqj\x1b(B", "└───┴───┘", ""),
        ("\x1b(0`afgjklmnopq\x1b(B", "◆▒°±┘┐┌└┼⎺⎻─", ""),
        ("\x1b(0rstuvwxyz{|}~\x1b(B", "⎼⎽├┤┴┬│≤≥π≠£·", ""),
        ("\x1b)0abc\x0elqqk\x0fabc\x1b)B", "abc┌──┐abc", "SO, SI"),
        ("x\x1b[5b|中\x1b[3b|", "xxxxxx|中中中中|", "REP"),
    ];
    for (i, (through, unicode, label)) in rows.iter().enumerate() {
        let unicode = format!("  {unicode}");
        let label = if label.is_empty() {
            String::new()
        } else {
            format!("  {label}")
        };
        p.line(
            i,
            0,
            &[
                Part::Article(through),
                Part::Article(&unicode),
                Part::Explain(&label),
            ],
        );
    }
}

/// DECCRA copies a box with its colors, DECFRA fills a rectangle with #,
/// and DECERA erases a hole in a block of x's. Each names its rectangle by
/// the grid's rows and columns.
fn rectangles(p: &mut Pen<'_, '_>) {
    p.article(0, 0, "+------+");
    p.line(
        1,
        0,
        &[
            Part::Article("|"),
            Part::Article("\x1b[1;33;44msource"),
            Part::Article("|"),
        ],
    );
    p.line(
        2,
        0,
        &[
            Part::Article("|"),
            Part::Article("\x1b[4;32mbox 12"),
            Part::Article("|"),
        ],
    );
    p.article(3, 0, "+------+");
    for row in 0..4 {
        p.article(row, 30, "xxxxxxxx");
    }
    let ((top, left), (bottom, _)) = (p.grid(0, 0), p.grid(3, 0));
    let copy = format!(
        "\x1b[{top};{left};{bottom};{};1;{top};{};1$v",
        left + 7,
        left + 10
    );
    let fill = format!("\x1b[35;{top};{};{bottom};{}$x", left + 20, left + 27);
    let hole = format!("\x1b[{};{};{};{}$z", top + 1, left + 32, top + 2, left + 35);
    p.article(0, 0, &format!("{copy}{fill}{hole}"));
    p.line(4, 0, &[Part::Explain("source    copy      fill #    hole")]);
}

/// A wide character and an emoji, each put with CHA in the grid's last
/// column, where it does not fit: each wraps whole to the first column of
/// the row below, and the arrow written after it follows it there. Leader
/// dots run from the label to the grid's second last column, as on the
/// wide characters at the margin, so the reader sees the last column the
/// character began in, left blank. The block is drawn from the grid's left
/// edge, so the wrap lands in its first column.
fn wide_margin(p: &mut Pen<'_, '_>) {
    let (_, last) = p.grid(0, p.to_margin());
    for (row, label, wide) in [
        (0, "placed with CHA in the last column", "文"),
        (2, "an emoji in the last column", "😀"),
    ] {
        let run = format!("{}\x1b[{last}G{wide}", p.leader(label.len(), 1));
        p.line(
            row,
            0,
            &[
                Part::Explain(label),
                Part::Article(&run),
                Part::Explain(" <- wrapped whole"),
            ],
        );
    }
}

/// The color scheme Ink that vtium ships for black, red and white displays,
/// as its file holds it.
const INK: &str = include_str!("../../../crates/vtium/install/palettes/ink.palette");

/// Ink's 16 colors, then its foreground and background, each as OSC 4, 10
/// or 11 sets it, read from the scheme's `palette`, `foreground` and
/// `background` lines.
fn ink_colors() -> String {
    let mut out = String::new();
    for line in INK.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "palette" => {
                let (n, color) = value.split_once('=').expect("palette = N=#rrggbb");
                let _ = write!(out, "\x1b]4;{};{}\x1b\\", n.trim(), color.trim());
            }
            "foreground" => {
                let _ = write!(out, "\x1b]10;{value}\x1b\\");
            }
            "background" => {
                let _ = write!(out, "\x1b]11;{value}\x1b\\");
            }
            _ => {}
        }
    }
    out
}

/// Ink, the scheme for three-color e-paper, set on the whole terminal: the
/// eight colors and their bright forms as text, white text on each
/// background, and the lines of a build's output. Every role takes Ink's
/// colors too, so the heading prints red and the explanations black.
fn ink_scheme(p: &mut Pen<'_, '_>) {
    const NAMES: [&str; 8] = [
        "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    ];
    p.line(
        0,
        0,
        &[
            Part::Article(&ink_colors()),
            Part::Explain("Ink's 16 colors, as it prints them:"),
        ],
    );
    for (row, first) in [(1, 30), (2, 34), (3, 90), (4, 94)] {
        let label = format!("{first}-{} ", first + 3);
        let names: String = (0..4)
            .map(|i| {
                let name = NAMES[(first % 10 + i) as usize];
                format!("\x1b[{}m{name:<8}", first + i)
            })
            .collect();
        p.line(row, 0, &[Part::Explain(&label), Part::Article(&names)]);
    }
    p.line(
        5,
        0,
        &[Part::Explain("white text, SGR 97, on each background:")],
    );
    for (row, first) in [(6, 40), (7, 44)] {
        let label = format!("{first}-{} ", first + 3);
        let names: String = (0..4)
            .map(|i| {
                let name = NAMES[(first % 10 + i) as usize];
                format!("\x1b[{};97m {name:<7}", first + i)
            })
            .collect();
        p.line(row, 0, &[Part::Explain(&label), Part::Article(&names)]);
    }
    p.article(
        8,
        0,
        "\x1b[1;31merror:\x1b[22;39m the build failed in \x1b[34mmain.rs",
    );
    p.article(9, 0, "\x1b[31m- a deleted line");
    p.article(10, 0, "\x1b[32m+ an added line");
    p.article(11, 0, "\x1b[7m reverse video on the paper ");
}

/// Lines of double size: ESC # 6 (DECDWL) makes the cursor's line double
/// width, ESC # 3 and ESC # 4 (DECDHL) the top and bottom halves of a
/// double-height line, and a line written without them stays single. A
/// double line holds half the grid's columns, so 20 characters cover the
/// block's 40 columns, which the block, drawn from the grid's left edge,
/// lines up with. CUF stops at the line's last column, the grid's right
/// edge. The last four rows copy the line sizes vttest draws.
fn double_size(p: &mut Pen<'_, '_>) {
    debug_assert_eq!(p.grid(0, 0).1, 1, "a double line counts from the left edge");
    let (wide, top, bottom) = ("\x1b#6", "\x1b#3", "\x1b#4");
    let ruler = "1234567890".repeat(4);
    let es = "E".repeat(BLOCK_COLS);
    p.line(
        0,
        0,
        &[
            Part::Article(wide),
            Part::Explain("2x wide "),
            Part::Article("one line"),
        ],
    );
    for (row, half) in [(1, top), (2, bottom)] {
        p.line(
            row,
            0,
            &[
                Part::Article(half),
                Part::Explain("2x tall "),
                Part::Article("two rows"),
            ],
        );
    }
    p.article(3, 0, &format!("{wide}{}", &ruler[..BLOCK_COLS / 2]));
    p.article(4, 0, &ruler);
    p.article(5, 0, &format!("{wide}{}", &es[..BLOCK_COLS / 2]));
    p.article(6, 0, &es);
    p.line(
        7,
        0,
        &[
            Part::Article(wide),
            Part::Explain("CUF to the end"),
            Part::Article("\x1b[999CX"),
        ],
    );
    p.line(
        9,
        0,
        &[Part::Explain("the line sizes as vttest draws them:")],
    );
    p.article(10, 0, &format!("{top}Wide and tall"));
    p.article(11, 0, &format!("{bottom}Wide and tall"));
    p.article(12, 0, &format!("{wide}Wide, single height"));
    p.article(13, 0, "Single width, single height");
}

/// A scroll region, DECSTBM: the six rows between two marker lines are the
/// region, twelve numbered lines are printed into it, and only the region
/// scrolls, so its last six lines stay. CSI r then ends the region, and
/// the screen scrolls whole again.
fn scroll_region(p: &mut Pen<'_, '_>) {
    p.line(
        0,
        0,
        &[Part::Explain("twelve lines printed into six rows:")],
    );
    p.article(1, 0, "--------- above the region ---------");
    p.article(8, 0, "--------- below the region ---------");
    let ((first, col), (last, _)) = (p.grid(2, 0), p.grid(7, 0));
    let mut lines = format!("\x1b[{first};{last}r\x1b[{first};{col}H");
    for i in 1..=12 {
        if i > 1 {
            let _ = write!(lines, "\n\x1b[{col}G");
        }
        let _ = write!(lines, "line {i:2} of 12, into the region");
    }
    lines.push_str("\x1b[r");
    p.article(2, 0, &lines);
}

/// Bidirectional text: vtium keeps each line in the order it was typed and
/// draws each paragraph in the order Unicode's bidirectional algorithm
/// gives. The Hebrew is alef, bet, gimel, typed in that order, so alef
/// stands at the right end of each Hebrew run. With DEC mode 2501 set, a
/// paragraph whose first letter is Hebrew or Arabic runs from the grid's
/// right edge. The mode is set at the start of each such row, which marks
/// that row's paragraph, and XTSAVE and XTRESTORE put it back as they
/// found it.
fn bidi(p: &mut Pen<'_, '_>) {
    let (heb, heb2, arabic) = ("אבג", "דהו", "سلام");
    p.line(0, 0, &[Part::Explain("Hebrew, typed alef first:")]);
    for (row, label, text) in [
        (1, "among Latin ", format!("abc {heb} xyz")),
        (2, "a number    ", format!("abc {heb} 123 xyz")),
        (3, "brackets    ", format!("abc ({heb}) xyz")),
        (4, "all Hebrew  ", format!("{heb} ({heb2}) {heb}")),
    ] {
        p.line(row, 0, &[Part::Explain(label), Part::Article(&text)]);
    }
    p.line(6, 0, &[Part::Explain("mode 2501, from the right edge:")]);
    p.article(7, 0, &format!("\x1b[?2501s\x1b[?2501h{heb} 123 {heb2}"));
    p.article(8, 0, &format!("\x1b[?2501h{arabic} 2026\x1b[?2501r"));
}

/// Reverse video for the whole screen, DECSCNM (DEC private mode 5), set
/// once the rest is written: every cell, the frame's too, draws with its
/// colors swapped.
fn reverse_screen(p: &mut Pen<'_, '_>) {
    p.line(
        0,
        0,
        &[Part::Explain("CSI ? 5 h reverses the whole screen:")],
    );
    p.article(1, 0, "a light background and dark text");
    p.line(
        2,
        0,
        &[
            Part::Explain("colors "),
            Part::Article("\x1b[31mred"),
            Part::Article(" "),
            Part::Article("\x1b[32mgreen"),
            Part::Explain(" and "),
            Part::Article("\x1b[33;44myellow on blue"),
        ],
    );
    p.line(
        3,
        0,
        &[
            Part::Explain("SGR 7 turns back "),
            Part::Article("\x1b[7mreversed"),
            Part::Article("\x1b[?5h"),
        ],
    );
}

/// A palette change, OSC 4, after the text is written: vtium resolves a
/// cell's palette color as it draws, so the text already written in color
/// 1 takes the new color, and the text in color 9 keeps its own.
fn palette_change(p: &mut Pen<'_, '_>) {
    p.line(
        0,
        0,
        &[Part::Explain("written in color 1, red when written:")],
    );
    p.article(1, 0, "\x1b[31mcolor 1, color 1, color 1, color 1");
    p.line(
        2,
        0,
        &[
            Part::Article("\x1b[30;41m on color 1 "),
            Part::Explain(" and "),
            Part::Article("\x1b[4;31munderlined in 1"),
        ],
    );
    p.line(
        3,
        0,
        &[Part::Explain("in color 9, bright red, which stays:")],
    );
    p.article(4, 0, "\x1b[91mcolor 9, color 9, color 9, color 9");
    p.line(
        5,
        0,
        &[
            Part::Explain("then OSC 4 sets color 1 to orange."),
            Part::Article("\x1b]4;1;rgb:ff/a5/00\x1b\\"),
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::terminal;
    use crate::profiles::{PROFILES, profile};
    use vtium_term::{Age, Attrs, Glyph, Palette, Rgb, Terminal};

    #[test]
    fn the_wave_is_two_rows_of_braille() {
        let [top, bottom] = braille_wave();
        assert_eq!(top.chars().count(), BLOCK_COLS);
        assert_eq!(bottom.chars().count(), BLOCK_COLS);
        assert!(
            top.chars()
                .chain(bottom.chars())
                .all(|c| ('\u{2800}'..='\u{28ff}').contains(&c))
        );
    }

    #[test]
    fn the_hue_circle_starts_red_and_turns_through_green_and_blue() {
        assert_eq!(hue(0), (255, 0, 0));
        assert_eq!(hue(120), (0, 255, 0));
        assert_eq!(hue(240), (0, 0, 255));
        assert_eq!(hue(359), (255, 0, 5));
    }

    // Each test has a name of its own, a heading that fits the block's
    // width, and guidance; each block's tests fit its rows, below its
    // title and above its number, but a test at the foot, which is its
    // block's last and ends on the block's last row.
    #[test]
    fn every_test_is_named_and_fits_its_block() {
        let tests: Vec<&Test> = CARD.iter().flat_map(|b| b.tests).collect();
        for (i, t) in tests.iter().enumerate() {
            assert!(tests[..i].iter().all(|u| u.id != t.id), "{}", t.id);
            assert!(t.heading.chars().count() <= BLOCK_COLS, "{}", t.id);
            assert!(!t.look_for.is_empty() && !t.wrong_looks_like.is_empty());
        }
        for (n, b) in CARD.iter().enumerate() {
            assert!(!b.tests.is_empty());
            let units = units(n);
            for (u, next) in units.iter().zip(units.iter().skip(1)) {
                assert!(u.end <= next.start, "block {n}: {u:?} {next:?}");
            }
            for u in &units {
                assert!(u.start >= 1 && u.start < u.end);
                if u.foot {
                    assert_eq!(u.end, BLOCK_ROWS, "block {n}");
                    assert_eq!(Some(u), units.last(), "block {n}");
                } else {
                    assert!(u.end < BLOCK_ROWS, "block {n}: {u:?}");
                }
            }
        }
    }

    // The title card at the top of the first block names each profile's
    // facts in the three rows it has, each row within the block.
    #[test]
    fn the_title_card_fits_each_profile_in_its_rows() {
        for p in PROFILES {
            let head = Head::of(p, &p.layout().unwrap());
            let rows = title::card(BLOCK_COLS, "VTium test card", &head.label, &head.facts);
            assert!(rows.len() <= TITLE_CARD_ROWS, "{}: {rows:?}", p.name);
        }
    }

    /// The grids the card is laid on in these tests: each profile's, and
    /// the grids of the VT review's walk on an 80x25 terminal and others,
    /// some shorter than a block and some holding several blocks.
    fn grids() -> Vec<(&'static Profile, Layout)> {
        let mut out: Vec<(&Profile, Layout)> =
            PROFILES.iter().map(|p| (p, p.layout().unwrap())).collect();
        for (cols, rows) in [(80, 19), (80, 22), (53, 26), (120, 20), (100, 50), (40, 30)] {
            out.push((&PROFILES[1], Layout::new(cols, rows).unwrap()));
        }
        out
    }

    /// The cells of `term` that `marked` draws in another color than
    /// `plain` does, each its row, column and that color: the foreground,
    /// or the background under reverse video for the screen, which swaps
    /// them.
    fn moved(plain: &Terminal, marked: &Terminal) -> Vec<(usize, usize, Rgb)> {
        let (a, b) = (
            plain.screen().frame(plain.palette(), Age::NEVER),
            marked.screen().frame(marked.palette(), Age::NEVER),
        );
        let text = |c: &vtium_term::FrameCell<'_>| if a.reverse() { c.bg } else { c.fg };
        let mut out = Vec::new();
        for row in 0..a.rows() {
            for col in 0..a.cols() {
                let (x, y) = (a.cell(row, col).unwrap(), b.cell(row, col).unwrap());
                assert_eq!(x.glyph, y.glyph, "{row},{col}");
                if text(&x) != text(&y) {
                    out.push((row, col, text(&y)));
                }
            }
        }
        out
    }

    // Every heading is drawn in palette color 3 and every explanation, the
    // block's number among them, in palette color 8, each on the default
    // background with no attribute: no bold or dim, which would change the
    // color, and no italic, reverse, underline, strike or conceal. The
    // roles' cells are found by drawing each page again with each role in
    // a color of its own and seeing which cells change.
    #[test]
    fn each_role_draws_in_its_color_alone() {
        let probe = Roles {
            heading: "\x1b[38;2;1;2;3m",
            explanation: "\x1b[38;2;4;5;6m",
        };
        let (heading, explanation) = (Rgb::new(1, 2, 3), Rgb::new(4, 5, 6));
        for (p, l) in grids() {
            let head = Head::of(p, &l);
            for n in 0..l.pages {
                let draw = |roles| terminal(&l, write(&head, &l, n, 0, roles).as_bytes()).unwrap();
                let (term, marked) = (draw(ROLES), draw(probe));
                let pal = term.palette();
                let frame = term.screen().frame(pal, Age::NEVER);
                let mut headings = Vec::new();
                for (row, col, color) in moved(&term, &marked) {
                    let at = format!("{} {}x{} page {n} {row},{col}", p.name, l.cols, l.rows);
                    let cell = frame.cell(row, col).unwrap();
                    // reverse video for the screen swaps every cell's colors
                    let (fg, bg) = if frame.reverse() {
                        (cell.bg, cell.fg)
                    } else {
                        (cell.fg, cell.bg)
                    };
                    if color == heading {
                        headings.push((row, col));
                        assert_eq!(fg, pal.color(3), "{at}");
                    } else {
                        assert_eq!(color, explanation, "{at}");
                        assert_eq!(fg, pal.color(8), "{at}");
                    }
                    let default_bg = cell.default_bg || frame.reverse();
                    assert_eq!((bg, default_bg), (pal.bg(), true), "{at}");
                    assert_eq!(cell.attrs, Attrs::empty(), "{at}");
                }
                // the heading cells are those of the headings of the tests
                // the page shows, each from its block's left edge
                let mut want = Vec::new();
                for (placed, i) in l.tests(n) {
                    let t = &CARD[placed.block].tests[i];
                    let row = placed.top
                        + l.row(placed.block, placed.slice, start(placed.block, i))
                            .unwrap();
                    let cols = placed.left..placed.left + t.heading.chars().count();
                    want.extend(cols.map(|c| (row, c)));
                }
                headings.sort_unstable();
                want.sort_unstable();
                assert_eq!(headings, want, "{} {}x{} page {n}", p.name, l.cols, l.rows);
            }
        }
    }

    /// The block row of the heading of `block`'s test `i`.
    fn start(block: usize, i: usize) -> usize {
        units(block)
            .into_iter()
            .find(|u| u.test == Some(i))
            .unwrap()
            .start
    }

    /// The text of each cell of `term`'s row `row` from `col`, `n` cells.
    fn text(term: &Terminal, row: usize, col: usize, n: usize) -> String {
        let frame = term.screen().frame(term.palette(), Age::NEVER);
        (col..col + n)
            .map(|c| match frame.cell(row, c).map(|c| c.glyph) {
                Some(Glyph::Char(c)) => c.to_string(),
                Some(Glyph::Cluster(s)) => s.to_owned(),
                _ => String::new(),
            })
            .collect()
    }

    // A heading stands alone on its row at the block's left edge, so the
    // layout carries it where its color is lost, as on a 1-bit display.
    #[test]
    fn a_heading_stands_alone_at_the_left_of_its_row() {
        for (p, l) in grids() {
            for n in 0..l.pages {
                let term = terminal(&l, &page(p, &l, n)).unwrap();
                for (placed, i) in l.tests(n) {
                    let t = &CARD[placed.block].tests[i];
                    let row = placed.top
                        + l.row(placed.block, placed.slice, start(placed.block, i))
                            .unwrap();
                    let w = t.heading.chars().count();
                    assert_eq!(text(&term, row, placed.left, w), t.heading, "{}", t.id);
                    let rest = text(&term, row, placed.left + w, BLOCK_COLS - w);
                    assert_eq!(rest.trim(), "", "{}", t.id);
                }
            }
        }
    }

    // A grid shorter than a block shows it in slices cut between tests:
    // each test's rows, its heading to its last, are all on one slice and
    // on no other, and each test is on exactly one page. A grid a block
    // high or more shows each block whole.
    #[test]
    fn no_test_is_split_across_two_screens() {
        let mut grids = grids();
        for rows in 18..BLOCK_ROWS {
            grids.push((&PROFILES[1], Layout::new(40, rows).unwrap()));
        }
        for (p, l) in grids {
            let at = format!("{} {}x{}", p.name, l.cols, l.rows);
            let mut seen = vec![0; CARD.iter().map(|b| b.tests.len()).sum()];
            for n in 0..l.pages {
                for (placed, i) in l.tests(n) {
                    let first = CARD[..placed.block]
                        .iter()
                        .map(|b| b.tests.len())
                        .sum::<usize>();
                    seen[first + i] += 1;
                    let unit = units(placed.block)
                        .into_iter()
                        .find(|u| u.test == Some(i))
                        .unwrap();
                    let rows: Vec<Option<usize>> = (unit.start..unit.end)
                        .map(|r| l.row(placed.block, placed.slice, r))
                        .collect();
                    // shown whole, row under row, and on no other slice
                    assert!(
                        rows.iter().all(Option::is_some),
                        "{at}: {}",
                        CARD[placed.block].tests[i].id
                    );
                    assert!(rows.windows(2).all(|w| w[1] == w[0].map(|r| r + 1)), "{at}");
                    let slices = l.slices(placed.block);
                    // the block's last row, with its number, is on every slice
                    let own = unit.start..unit.end.min(BLOCK_ROWS - 1);
                    for s in (0..slices).filter(|&s| s != placed.slice) {
                        assert!(
                            own.clone().all(|r| l.row(placed.block, s, r).is_none()),
                            "{at}"
                        );
                    }
                }
            }
            assert!(seen.iter().all(|&n| n == 1), "{at}: {seen:?}");
        }
    }

    /// The profiles each test's guidance is checked on: the smallest color
    /// display, one block a screen, and the desktop, four blocks across.
    const GUIDED: [&str; 2] = ["320x240", "1920x1080"];

    /// A test as a profile's card draws it: the terminal of the page that
    /// shows it, and the grid's row and column of the test's first row
    /// below its heading, its row 0.
    struct Drawn {
        term: Terminal,
        row: usize,
        col: usize,
        at: String,
    }

    impl Drawn {
        fn of(profile: &str, id: &str) -> Drawn {
            let p = crate::profiles::profile(profile).unwrap();
            Drawn::on(p, &p.layout().unwrap(), id)
        }

        /// The test `id` as `p`'s card draws it on the grid `l`.
        fn on(p: &Profile, l: &Layout, id: &str) -> Drawn {
            let profile = format!("{} {}x{}", p.name, l.cols, l.rows);
            for n in 0..l.pages {
                for (placed, i) in l.tests(n) {
                    if CARD[placed.block].tests[i].id != id {
                        continue;
                    }
                    let first = start(placed.block, i) + 1;
                    let row = placed.top + l.row(placed.block, placed.slice, first).unwrap();
                    return Drawn {
                        term: terminal(&l, &page(p, &l, n)).unwrap(),
                        row,
                        col: placed.left,
                        at: format!("{profile} {id}"),
                    };
                }
            }
            panic!("{profile}: no test {id}");
        }

        /// The cell at the test's `row` and `col`.
        fn cell(&self, row: usize, col: usize) -> vtium_term::FrameCell<'_> {
            let frame = self.term.screen().frame(self.term.palette(), Age::NEVER);
            frame.cell(self.row + row, self.col + col).unwrap()
        }

        /// The text of each cell of the test's `row`, from its left edge to
        /// the grid's right edge; a blank or the second cell of a wide
        /// character is empty.
        fn cells(&self, row: usize) -> Vec<String> {
            let cols = self
                .term
                .screen()
                .frame(self.term.palette(), Age::NEVER)
                .cols();
            (self.col..cols)
                .map(|c| text(&self.term, self.row + row, c, 1))
                .collect()
        }

        /// The column of the first run of cells on `row` that spells `s`,
        /// one character a cell.
        fn find(&self, row: usize, s: &str) -> usize {
            let cells = self.cells(row);
            let want: Vec<String> = s.chars().map(|c| c.to_string()).collect();
            cells
                .windows(want.len())
                .position(|w| w == want.as_slice())
                .unwrap_or_else(|| panic!("{}: no {s:?} on row {row}: {cells:?}", self.at))
        }

        /// The columns of the bars on `row`.
        fn bars(&self, row: usize) -> Vec<usize> {
            let cells = self.cells(row);
            (0..cells.len()).filter(|&c| cells[c] == "|").collect()
        }

        fn color(&self, index: u8) -> Rgb {
            self.term.palette().color(index)
        }
    }

    // The 16 color names, each with its SGR, in the color it names.
    #[test]
    fn each_color_name_is_drawn_in_its_color() {
        const NAMES: [&str; 8] = [
            "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
        ];
        for p in GUIDED {
            let d = Drawn::of(p, "color/sixteen");
            for (first, sgr, index) in [(0, 30, 0), (2, 90, 8)] {
                for (i, name) in NAMES.iter().enumerate() {
                    let row = first + i / 4;
                    let label = format!("{} {name}", sgr + i);
                    let col = d.find(row, &label);
                    for c in col..col + label.len() {
                        assert_eq!(
                            d.cell(row, c).fg,
                            d.color(index + i as u8),
                            "{} {label}",
                            d.at
                        );
                    }
                }
            }
        }
    }

    // Each colon form draws the colors of the semicolon form above it, and
    // both halves of the last row are bold green on blue.
    #[test]
    fn each_colon_form_matches_its_semicolon_form() {
        for p in GUIDED {
            let d = Drawn::of(p, "color/forms");
            for (semi, text) in [(0, true), (2, false), (4, true), (6, false)] {
                let mut seen = Vec::new();
                for c in 12..BLOCK_COLS {
                    let (a, b) = (d.cell(semi, c), d.cell(semi + 1, c));
                    let (x, y) = if text { (a.fg, b.fg) } else { (a.bg, b.bg) };
                    assert_eq!(x, y, "{} rows {semi} col {c}", d.at);
                    if !seen.contains(&x) {
                        seen.push(x);
                    }
                }
                // the eight colors, and the default between them
                assert_eq!(seen.len(), 9, "{} row {semi}: {seen:?}", d.at);
            }
            assert_eq!(d.cell(1, 12).fg, d.color(196), "{}", d.at);
            assert_eq!(d.cell(5, 12).fg, Rgb::new(255, 40, 40), "{}", d.at);
            let half = "bold green on blue";
            let first = d.find(8, half);
            let second = first
                + half.len()
                + d.cells(8)[first + half.len()..]
                    .iter()
                    .position(|c| c == "b")
                    .unwrap();
            for col in [first, second] {
                for c in col..col + half.len() {
                    let cell = d.cell(8, c);
                    assert!(cell.attrs.contains(Attrs::BOLD), "{} col {c}", d.at);
                    assert_eq!(
                        (cell.fg, cell.bg),
                        (d.color(46), d.color(19)),
                        "{} col {c}",
                        d.at
                    );
                }
            }
        }
    }

    /// The underline style of the cells of `word` on `row`, which the row
    /// holds once.
    fn underlined(d: &Drawn, row: usize, word: &str) -> Vec<vtium_term::UnderlineStyle> {
        let col = d.find(row, word);
        (col..col + word.len())
            .map(|c| d.cell(row, c).attrs.underline())
            .collect()
    }

    // 4:0 and SGR 24 each end an underline in the middle of a line.
    #[test]
    fn an_underline_ends_in_the_middle_of_a_line() {
        use vtium_term::UnderlineStyle::{Curly, Double, None};
        for p in GUIDED {
            let d = Drawn::of(p, "attributes/underline-styles");
            assert_eq!(underlined(&d, 5, "curly"), [Curly; 5], "{}", d.at);
            assert_eq!(underlined(&d, 5, "double"), [Double; 6], "{}", d.at);
            let line = d.cells(5);
            let offs: Vec<usize> = (0..line.len() - 2)
                .filter(|&c| line[c..c + 3] == ["o", "f", "f"])
                .collect();
            assert_eq!(offs.len(), 2, "{}: {line:?}", d.at);
            for c in offs {
                for c in c..c + 3 {
                    assert_eq!(d.cell(5, c).attrs.underline(), None, "{} col {c}", d.at);
                }
            }
        }
    }

    // SGR 58 alone sets a color for an underline that is not there.
    #[test]
    fn an_underline_color_alone_draws_no_line() {
        for p in GUIDED {
            let d = Drawn::of(p, "attributes/underline-colors");
            d.find(5, "quartz judge");
            for c in 0..BLOCK_COLS {
                let style = d.cell(5, c).attrs.underline();
                assert_eq!(style, vtium_term::UnderlineStyle::None, "{} col {c}", d.at);
            }
        }
    }

    // The strike across CJK, in reverse video, over a red curly underline,
    // and ended by SGR 29 in the middle of a line.
    #[test]
    fn the_strike_runs_where_its_line_says() {
        for p in GUIDED {
            let d = Drawn::of(p, "attributes/strike");
            let struck = |row, col| d.cell(row, col).attrs.contains(Attrs::STRIKE);
            let cjk = d.find(0, "中");
            assert!((cjk..cjk + 4).all(|c| struck(0, c)), "{}", d.at);
            let rev = d.find(1, "struck");
            assert!(
                struck(1, rev) && d.cell(1, rev).bg == d.term.palette().fg(),
                "{}",
                d.at
            );
            let curl = d.find(2, "struck");
            let cell = d.cell(2, curl);
            assert!(struck(2, curl), "{}", d.at);
            assert_eq!(
                cell.attrs.underline(),
                vtium_term::UnderlineStyle::Curly,
                "{}",
                d.at
            );
            assert_eq!(cell.underline_color, Some(d.color(196)), "{}", d.at);
            let on = d.find(3, "struck");
            let off = d.find(3, "plain");
            assert!((on..on + 6).all(|c| struck(3, c)), "{}", d.at);
            assert!((off..off + 5).all(|c| !struck(3, c)), "{}", d.at);
        }
    }

    // Between each pair of brackets every cell is concealed, a background
    // stays, and SGR 28 shows the text after it.
    #[test]
    fn concealed_text_shows_only_its_background() {
        for p in GUIDED {
            let d = Drawn::of(p, "attributes/conceal");
            let hidden = |row, col| d.cell(row, col).attrs.contains(Attrs::CONCEAL);
            // the last row's run ends, shown, after SGR 28
            for row in 0..5 {
                let bars = d.cells(row);
                let open = bars.iter().position(|c| c == "[").unwrap();
                let close = bars.iter().position(|c| c == "]").unwrap();
                assert!(close > open + 1, "{} row {row}", d.at);
                assert!(
                    !hidden(row, open) && !hidden(row, close),
                    "{} row {row}",
                    d.at
                );
                assert!(
                    (open + 1..close).all(|c| hidden(row, c)),
                    "{} row {row}",
                    d.at
                );
                if row == 1 {
                    assert_eq!(d.cell(row, open + 1).bg, d.color(3), "{}", d.at);
                }
            }
            let (gone, shown) = (d.find(5, "hidden"), d.find(5, "shown"));
            assert!((gone..gone + 6).all(|c| hidden(5, c)), "{}", d.at);
            assert!((shown..shown + 5).all(|c| !hidden(5, c)), "{}", d.at);
        }
    }

    // Each box's sides run down its rows in one column, through the
    // junction on its third row.
    #[test]
    fn the_box_lines_join_down_their_rows() {
        let sides = [
            ['┌', '│', '├', '│', '└'],
            ['┏', '┃', '┣', '┃', '┗'],
            ['╔', '║', '╠', '║', '╚'],
            ['╭', '│', '├', '│', '╰'],
        ];
        for p in GUIDED {
            let d = Drawn::of(p, "sprites/boxes");
            for (i, side) in sides.iter().enumerate() {
                for (row, c) in side.iter().enumerate() {
                    assert_eq!(d.cells(row)[i * 10], c.to_string(), "{} row {row}", d.at);
                }
            }
        }
    }

    // A row of blocks and lines in yellow on blue.
    #[test]
    fn the_blocks_draw_in_color_on_a_background() {
        for p in GUIDED {
            let d = Drawn::of(p, "sprites/blocks");
            for c in 0..9 {
                let cell = d.cell(2, c);
                assert_eq!(
                    (cell.fg, cell.bg),
                    (d.color(3), d.color(4)),
                    "{} col {c}",
                    d.at
                );
            }
        }
    }

    // The bars of the CJK row stand over those of the Latin row, as they do
    // only when each CJK character takes two cells; the same for the marks
    // on their letters beside the precomposed letters, and for the emoji.
    #[test]
    fn the_bars_line_up() {
        for p in GUIDED {
            let d = Drawn::of(p, "text/cjk");
            assert_eq!(d.bars(2), d.bars(3), "{}", d.at);
            assert_eq!(d.bars(2).len(), 6, "{}", d.at);
            let d = Drawn::of(p, "text/combining");
            assert_eq!(d.bars(0), d.bars(1), "{}", d.at);
            assert_eq!(d.bars(0), d.bars(2), "{}", d.at);
            assert_eq!(d.bars(0).len(), 10, "{}", d.at);
            let words = d.bars(3);
            assert_eq!(words.len(), 3, "{}", d.at);
            assert_eq!(words[1] - words[0], words[2] - words[1], "{}", d.at);
            let d = Drawn::of(p, "emoji/emoji");
            assert_eq!(d.bars(5), d.bars(6), "{}", d.at);
            assert_eq!(d.bars(5).len(), 7, "{}", d.at);
        }
    }

    // The overline runs along each overlined run, across wide characters,
    // and SGR 55 ends it in the middle of a line.
    #[test]
    fn the_overline_runs_where_its_line_says() {
        for p in GUIDED {
            let d = Drawn::of(p, "escapes/overline");
            let over = |row, col| d.cell(row, col).attrs.contains(Attrs::OVERLINE);
            for row in 0..4 {
                let col = d.find(row, "overlined");
                assert!((col..col + 9).all(|c| over(row, c)), "{} row {row}", d.at);
            }
            let cjk = d.find(4, "中");
            assert!((cjk..cjk + 4).all(|c| over(4, c)), "{}", d.at);
            let on = d.find(5, "overlined");
            let off = d.find(5, "plain");
            assert!((on..on + 9).all(|c| over(5, c)), "{}", d.at);
            assert!((off..off + 5).all(|c| !over(5, c)), "{}", d.at);
        }
    }

    // Each run drawn through a character set or REP matches the same text
    // written in Unicode beside it, cell for cell.
    #[test]
    fn each_character_set_matches_its_unicode() {
        for p in GUIDED {
            let d = Drawn::of(p, "escapes/charsets");
            for (row, n) in [
                (0, 9),
                (1, 9),
                (2, 9),
                (3, 9),
                (4, 12),
                (5, 13),
                (6, 10),
                (7, 16),
            ] {
                let cells = d.cells(row);
                assert_eq!(cells[..n], cells[n + 2..2 * n + 2], "{} row {row}", d.at);
                if row < 6 {
                    // drawn through the set: no ASCII letter is left
                    let ascii = cells[..n]
                        .iter()
                        .any(|c| c.chars().any(|ch| ch.is_ascii_graphic()));
                    assert!(!ascii, "{} row {row}: {cells:?}", d.at);
                }
            }
        }
    }

    // DECCRA's copy matches its source, colors too; DECFRA's fill is a
    // block of #; DECERA's hole is two rows high in the middle of the x's.
    #[test]
    fn the_rectangles_copy_fill_and_erase() {
        for p in GUIDED {
            let d = Drawn::of(p, "escapes/rectangles");
            for row in 0..4 {
                for c in 0..8 {
                    let (a, b) = (d.cell(row, c), d.cell(row, c + 10));
                    let at = format!("{} row {row} col {c}", d.at);
                    assert_eq!(
                        (a.glyph, a.fg, a.bg, a.attrs),
                        (b.glyph, b.fg, b.bg, b.attrs),
                        "{at}"
                    );
                    assert_eq!(d.cells(row)[20 + c], "#", "{at}");
                    let hole = (1..3).contains(&row) && (2..6).contains(&c);
                    let want = if hole { "" } else { "x" };
                    assert_eq!(d.cells(row)[30 + c], want, "{at}");
                }
            }
            assert_ne!(d.cell(1, 2).bg, d.term.palette().bg(), "{}", d.at);
        }
    }

    /// The screens of their own, by their tests' ids, in the card's order.
    const ALONE: [&str; 7] = [
        "screen/wide-margin",
        "screen/ink-scheme",
        "screen/double-size",
        "screen/scroll-region",
        "screen/bidi",
        "screen/reverse-screen",
        "screen/palette-change",
    ];

    // The screens of their own end the card, after the blocks that share
    // pages, each a block of one test.
    #[test]
    fn the_screens_of_their_own_end_the_card() {
        let first = CARD
            .iter()
            .position(|b| b.alone)
            .expect("a screen of its own");
        let ids: Vec<&str> = CARD[first..]
            .iter()
            .map(|b| {
                assert!(b.alone, "{}", b.title);
                assert_eq!(b.tests.len(), 1, "{}", b.title);
                b.tests[0].id
            })
            .collect();
        assert_eq!(ids, ALONE);
    }

    /// What a terminal holds that a screen can set and that outlives the
    /// screen: the palette with the default colors, the modes in force,
    /// the scroll region, and reverse video for the screen.
    #[derive(Debug, PartialEq)]
    struct State {
        palette: Palette,
        modes: Vec<(bool, u32)>,
        margins: (usize, usize),
        reverse: bool,
    }

    fn state(term: &Terminal) -> State {
        State {
            palette: term.palette().clone(),
            modes: term.modes_in_force(),
            margins: term.screen().margins(),
            reverse: term.screen().reverse_video(),
        }
    }

    // Each screen of its own, followed by RESET, leaves the terminal as it
    // started. The ink scheme, reverse video and the palette change keep
    // what they set until RESET; the scroll region and the paragraph
    // direction put back theirs themselves.
    #[test]
    fn the_reset_puts_back_what_each_screen_sets() {
        for (p, l) in grids() {
            let at = format!("{} {}x{}", p.name, l.cols, l.rows);
            // a terminal as it starts, with the cursor hidden as a page hides it
            let fresh = state(&terminal(&l, b"\x1b[?25l").unwrap());
            let mut held = Vec::new();
            for n in 0..l.pages {
                let Some(b) = l.blocks(n).find(|b| CARD[b.block].alone) else {
                    continue;
                };
                let id = CARD[b.block].tests[0].id;
                let drawn = page(p, &l, n);
                if state(&terminal(&l, &drawn).unwrap()) != fresh {
                    held.push(id);
                }
                let reset = terminal(&l, &[&drawn[..], RESET].concat()).unwrap();
                assert_eq!(state(&reset), fresh, "{at}: {id}");
            }
            assert_eq!(
                held,
                [
                    "screen/ink-scheme",
                    "screen/reverse-screen",
                    "screen/palette-change"
                ],
                "{at}"
            );
        }
    }

    impl Drawn {
        /// The size the test's `row` draws at.
        fn size(&self, row: usize) -> vtium_term::LineSize {
            let frame = self.term.screen().frame(self.term.palette(), Age::NEVER);
            frame.size(self.row + row)
        }

        /// The test's `row` as one string, from its left edge.
        fn joined(&self, row: usize) -> String {
            self.cells(row).concat()
        }
    }

    // A wide character and an emoji put in the grid's last column each
    // wrap whole to the start of the row below, and the last column stays
    // empty.
    #[test]
    fn a_wide_character_put_in_the_last_column_wraps_whole() {
        for p in GUIDED {
            let d = Drawn::of(p, "screen/wide-margin");
            for (row, wide) in [(0, "文"), (2, "😀")] {
                let cells = d.cells(row);
                assert_eq!(cells.last().unwrap(), "", "{} row {row}", d.at);
                assert!(!cells.iter().any(|c| c == wide), "{} row {row}", d.at);
                let below = d.cells(row + 1);
                assert_eq!(below[..2], [wide, ""], "{} row {row}", d.at);
                assert!(d.joined(row + 1).contains("wrapped whole"), "{}", d.at);
            }
        }
    }

    // On every grid the card is drawn on, each profile's and the walk's on
    // an 80x25 and a 200x50 terminal, the row where each wide character is
    // put runs unbroken from its label to the grid's second last column,
    // so the reader sees that the character began in the last column, the
    // one left blank, before it wrapped.
    #[test]
    fn the_run_to_the_edge_shows_each_wrap() {
        let mut grids = grids();
        for (cols, rows) in [(80, 25), (200, 50)] {
            // the rows the walk keeps for its title card and its footer
            for keep in 2..=12 {
                if let Some(l) = Layout::new(cols, rows - keep) {
                    grids.push((&PROFILES[1], l));
                }
            }
        }
        for (p, l) in &grids {
            let d = Drawn::on(p, l, "screen/wide-margin");
            for (row, label) in [
                (0, "placed with CHA in the last column"),
                (2, "an emoji in the last column"),
            ] {
                let cells = d.cells(row);
                let (last, run) = cells.split_last().unwrap();
                let (said, rest) = run.split_at(label.len());
                let said: String = said
                    .iter()
                    .map(|c| if c.is_empty() { " " } else { c })
                    .collect();
                assert_eq!(said, label, "{} row {row}", d.at);
                let gap = rest.iter().position(|c| c.trim().is_empty());
                assert_eq!(gap, None, "{} row {row}: {cells:?}", d.at);
                assert_eq!(last, "", "{} row {row}", d.at);
            }
        }
    }

    // The ink scheme from the file vtium ships: red, yellow and magenta,
    // normal and bright, print red; black, green, blue, cyan and gray
    // print black; white is the paper, and the default colors black text
    // on white.
    #[test]
    fn the_ink_scheme_prints_black_red_and_white() {
        let (black, red, white) = (
            Rgb::new(0, 0, 0),
            Rgb::new(255, 0, 0),
            Rgb::new(255, 255, 255),
        );
        let eight = [black, red, black, red, black, red, black, white];
        for p in GUIDED {
            let d = Drawn::of(p, "screen/ink-scheme");
            let pal = d.term.palette();
            assert_eq!((pal.fg(), pal.bg()), (black, white), "{}", d.at);
            for (i, &want) in eight.iter().enumerate() {
                assert_eq!(pal.color(i as u8), want, "{} color {i}", d.at);
                assert_eq!(pal.color(i as u8 + 8), want, "{} color {}", d.at, i + 8);
            }
            // each name in its color, as Ink prints it
            for (row, name, want) in [
                (1, "red", red),
                (1, "green", black),
                (1, "yellow", red),
                (2, "magenta", red),
                (2, "cyan", black),
                (3, "yellow", red),
                (4, "blue", black),
            ] {
                let col = d.find(row, name);
                assert_eq!(d.cell(row, col).fg, want, "{} {name} row {row}", d.at);
            }
            // white text on each background
            for (row, name, bg) in [(6, "red", red), (6, "black", black), (7, "white", white)] {
                let col = d.find(row, name);
                let cell = d.cell(row, col);
                assert_eq!((cell.fg, cell.bg), (white, bg), "{} {name}", d.at);
            }
        }
    }

    // Each line takes the size its row says; a double-width line holds
    // half the grid's columns, so the cursor stops in the middle of the
    // grid's columns as the line counts them, which is its right edge.
    #[test]
    fn the_double_lines_take_their_sizes() {
        use vtium_term::LineSize::{DoubleHeightBottom, DoubleHeightTop, DoubleWidth, Single};
        for p in GUIDED {
            let d = Drawn::of(p, "screen/double-size");
            let sizes: Vec<_> = (0..14).map(|r| d.size(r)).collect();
            assert_eq!(
                sizes,
                [
                    DoubleWidth,
                    DoubleHeightTop,
                    DoubleHeightBottom,
                    DoubleWidth,
                    Single,
                    DoubleWidth,
                    Single,
                    DoubleWidth,
                    Single,
                    Single,
                    DoubleHeightTop,
                    DoubleHeightBottom,
                    DoubleWidth,
                    Single
                ],
                "{}",
                d.at
            );
            let ruler = "1234567890".repeat(4);
            assert_eq!(d.joined(3).trim_end(), &ruler[..20], "{}", d.at);
            assert_eq!(d.joined(4).trim_end(), ruler, "{}", d.at);
            assert_eq!(d.joined(5).trim_end(), "E".repeat(20), "{}", d.at);
            assert_eq!(d.joined(6).trim_end(), "E".repeat(40), "{}", d.at);
            assert_eq!(d.joined(1), d.joined(2), "{}", d.at);
            assert_eq!(d.joined(10), d.joined(11), "{}", d.at);
            let cols = d.term.screen().cols();
            assert_eq!(d.cells(7)[cols / 2 - 1], "X", "{}", d.at);
        }
    }

    // Twelve lines printed into a region of six rows leave lines 7 to 12
    // between the markers; the markers, the heading and the rows above
    // stay, and the region ends with the screen.
    #[test]
    fn only_the_scroll_region_scrolls() {
        for p in GUIDED {
            let d = Drawn::of(p, "screen/scroll-region");
            assert!(d.joined(1).contains("above the region"), "{}", d.at);
            assert!(d.joined(8).contains("below the region"), "{}", d.at);
            for (i, row) in (2..8).enumerate() {
                let want = format!("line {:2} of 12", i + 7);
                assert!(d.joined(row).starts_with(&want), "{} row {row}", d.at);
            }
            let screen = d.term.screen();
            let all: String = (0..screen.rows())
                .map(|r| text(&d.term, r, 0, screen.cols()))
                .collect();
            assert!(!all.contains("line  6 of 12"), "{}", d.at);
            let heading = CARD
                .iter()
                .flat_map(|b| b.tests)
                .find(|t| t.id == "screen/scroll-region");
            let heading = heading.unwrap().heading;
            let len = heading.chars().count();
            assert_eq!(text(&d.term, d.row - 1, d.col, len), heading, "{}", d.at);
            assert_eq!(screen.margins(), (0, screen.rows() - 1), "{}", d.at);
        }
    }

    // Hebrew among Latin reads from the right, alef at the right of each
    // run; digits after Hebrew join its run but keep their own order, and
    // the brackets face what they hold. With mode 2501 set, a paragraph
    // that starts with Hebrew or Arabic runs from the grid's right edge.
    #[test]
    fn hebrew_reads_from_the_right() {
        for p in GUIDED {
            let d = Drawn::of(p, "screen/bidi");
            for (row, want) in [
                (1, "abc גבא xyz"),
                (2, "abc 123 גבא xyz"),
                (3, "abc (גבא) xyz"),
                (4, "גבא (והד) גבא"),
            ] {
                assert!(
                    d.joined(row).contains(want),
                    "{} row {row}: {}",
                    d.at,
                    d.joined(row)
                );
            }
            let cols = d.term.screen().cols();
            assert_eq!(d.cells(7)[cols - 1], "א", "{}", d.at);
            assert!(
                d.joined(7).trim().starts_with("והד 123 גבא"),
                "{}: {}",
                d.at,
                d.joined(7)
            );
            assert_eq!(d.cells(8)[cols - 1], "س", "{}", d.at);
        }
    }

    // Reverse video for the screen swaps every cell's colors: the default
    // background behind dark text, red text into dark letters on red,
    // yellow on blue into blue on yellow, and reversed text back to light
    // on dark.
    #[test]
    fn the_whole_screen_turns_to_reverse_video() {
        for p in GUIDED {
            let d = Drawn::of(p, "screen/reverse-screen");
            let frame = d.term.screen().frame(d.term.palette(), Age::NEVER);
            assert!(frame.reverse(), "{}", d.at);
            let pal = d.term.palette();
            let colors = |row, word| {
                let cell = d.cell(row, d.find(row, word));
                (cell.fg, cell.bg)
            };
            assert_eq!(colors(1, "light"), (pal.bg(), pal.fg()), "{}", d.at);
            assert_eq!(colors(2, "red"), (pal.bg(), d.color(1)), "{}", d.at);
            let yb = colors(2, "yellow on blue");
            assert_eq!(yb, (d.color(4), d.color(3)), "{}", d.at);
            assert_eq!(colors(3, "reversed"), (pal.fg(), pal.bg()), "{}", d.at);
        }
    }

    // OSC 4 changes color 1 after the text in it is written, and the text
    // takes the new color; the text in color 9 keeps its own.
    #[test]
    fn the_text_takes_the_palette_changed_after_it() {
        let orange = Rgb::new(255, 165, 0);
        for p in GUIDED {
            let d = Drawn::of(p, "screen/palette-change");
            let start = terminal(&profile(p).unwrap().layout().unwrap(), b"").unwrap();
            assert_eq!(d.color(1), orange, "{}", d.at);
            let one = d.find(1, "color 1");
            assert!(
                (one..one + 7).all(|c| d.cell(1, c).fg == orange),
                "{}",
                d.at
            );
            let on = d.find(2, "on color 1");
            assert_eq!(d.cell(2, on).bg, orange, "{}", d.at);
            let under = d.find(2, "underlined");
            assert_eq!(d.cell(2, under).fg, orange, "{}", d.at);
            let nine = d.find(4, "color 9");
            assert_eq!(d.cell(4, nine).fg, start.palette().color(9), "{}", d.at);
            assert_ne!(start.palette().color(1), orange, "{}", d.at);
        }
    }
}
