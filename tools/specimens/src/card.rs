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
//! The blocks: the title card and text; the attributes, on two blocks;
//! color; the sprites and symbols; the emoji and scripts, ending with a
//! wide character at the right margin. Every escape is one ADR-1000 lists
//! as supported; `tools/specimens`' README lists what the card leaves out
//! and why.
//!
//! References:
//! - ADR-1517 D1: the card names each test with its id, heading, rows and
//!   guidance, and a grid shorter than a block is sliced between tests.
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
    pub tests: &'static [Test],
}

/// The card's blocks, in order. A block whose tests do not all fit gives
/// the rest to a block after it under the same title.
pub const CARD: &[Block] = &[
    Block {
        title: "Text",
        title_card: true,
        tests: &[
            Test {
                id: "text/ascii",
                heading: "ASCII",
                rows: 3,
                foot: false,
                look_for: "The printable ASCII characters from ! to ~ in three rows, each whole in its cell.",
                wrong_looks_like: "A character missing, cut, or drawn as a box.",
                draw: ascii,
            },
            Test {
                id: "text/latin",
                heading: "Latin-1 and Latin Extended",
                rows: 4,
                foot: false,
                look_for: "Each accented letter in one cell with its accent in place, then the punctuation of Latin-1.",
                wrong_looks_like: "A bare letter, an accent beside its letter or cut off at the top of the cell, or a box.",
                draw: latin,
            },
            Test {
                id: "text/greek-cyrillic",
                heading: "Greek and Cyrillic",
                rows: 4,
                foot: false,
                look_for: "The Greek and Cyrillic capitals and small letters, the accented ones with their accents.",
                wrong_looks_like: "A Latin letter in place of a Greek or Cyrillic one, a missing accent, or a box.",
                draw: greek_cyrillic,
            },
            Test {
                id: "text/combining",
                heading: "Combining marks, then precomposed",
                rows: 1,
                foot: false,
                look_for: "Each mark on its letter in one cell, so the letters before the bar match the precomposed ones after it.",
                wrong_looks_like: "A mark beside its letter or in a cell of its own, or a bare letter.",
                draw: combining,
            },
            Test {
                id: "text/cjk",
                heading: "CJK and Hangul, two cells each",
                rows: 3,
                foot: false,
                look_for: "Each CJK, Hangul and fullwidth character whole in two cells, and the bars of the last row two cells apart.",
                wrong_looks_like: "A character cut, squeezed into one cell or overlapping its neighbour.",
                draw: cjk,
            },
            Test {
                id: "text/symbols",
                heading: "Punctuation and symbols",
                rows: 3,
                foot: false,
                look_for: "Quotes, dashes, arrows, maths, currency, fractions, superscripts, subscripts and suits, each in one cell.",
                wrong_looks_like: "A box in place of a symbol, or a symbol cut or spilling into the next cell.",
                draw: symbols,
            },
        ],
    },
    Block {
        title: "Attributes",
        title_card: false,
        tests: &[
            Test {
                id: "attributes/each",
                heading: "Each attribute, then two together",
                rows: 9,
                foot: false,
                look_for: "Each sample drawn as its SGR on the left names it: bold, dim, italic, reversed, concealed as blank, struck, and the two combinations.",
                wrong_looks_like: "A sample drawn plain or in another line's attribute, or concealed text that shows.",
                draw: each_attribute,
            },
            Test {
                id: "attributes/resets",
                heading: "Resets, SGR 22 to 29, one a word",
                rows: 1,
                foot: false,
                look_for: "Only the last word, quartz, shows, and it is plain: the words before it are concealed, and SGR 22, 25 and 28 end bold, blink and conceal.",
                wrong_looks_like: "A concealed word that shows, or quartz bold, underlined, struck or hidden.",
                draw: resets,
            },
            Test {
                id: "attributes/underline-styles",
                heading: "Underline styles, SGR 4:n",
                rows: 5,
                foot: false,
                look_for: "Each sample underlined in the style it names: single, double, curly, dotted, dashed. In 8x8 cells a double or curly underline draws as a single line.",
                wrong_looks_like: "A sample with no underline, or every style drawn the same in cells taller than 8 pixels.",
                draw: underline_styles,
            },
            Test {
                id: "attributes/underline-colors",
                heading: "Underline colors, SGR 58",
                rows: 5,
                foot: false,
                look_for: "Each underline in the color its SGR 58 names, red, sky blue, green, yellow and orange, under text in the default color.",
                wrong_looks_like: "An underline in the text's color, or text in the underline's color.",
                draw: underline_colors,
            },
        ],
    },
    Block {
        title: "Attributes",
        title_card: false,
        tests: &[Test {
            id: "attributes/together",
            heading: "Underline, strike and colors together",
            rows: 5,
            foot: false,
            look_for: "Every attribute of a line at once, as its words say. SGR 59 puts the underline back in the text's dim yellow, and SGR 21 doubles it.",
            wrong_looks_like: "An attribute of a line missing, or an underline's color leaking into the text.",
            draw: together,
        }],
    },
    Block {
        title: "Color",
        title_card: false,
        tests: &[
            Test {
                id: "color/sixteen",
                heading: "16 colors: SGR 30-37 and 90-97, bold",
                rows: 3,
                foot: false,
                look_for: "Each number in the color it names: the eight colors, their bright forms, then the eight in bold.",
                wrong_looks_like: "Two numbers in the same color, or a number in the default color.",
                draw: sixteen,
            },
            Test {
                id: "color/backgrounds",
                heading: "Backgrounds: SGR 40-47 and 100-107",
                rows: 2,
                foot: false,
                look_for: "The eight background colors, then their bright forms, each behind its number.",
                wrong_looks_like: "A background missing or repeated, or a gap between neighbouring cells.",
                draw: backgrounds,
            },
            Test {
                id: "color/256",
                heading: "256 colors: the cube, the 16, the grays",
                rows: 7,
                foot: false,
                look_for: "Six rows of the 6x6x6 cube stepping evenly, then the 16 colors and the 24 grays, with no gap between cells.",
                wrong_looks_like: "Two neighbouring cells in one color, or the default background between cells.",
                draw: colors_256,
            },
            Test {
                id: "color/24-bit",
                heading: "24-bit color: SGR 38;2 and 48;2",
                rows: 3,
                foot: false,
                look_for: "A smooth band of hues, a row of half blocks whose top and bottom halves each ramp, and a phrase with each letter in its own hue.",
                wrong_looks_like: "Steps or a gap in a ramp, or letters all in one color.",
                draw: direct,
            },
            Test {
                id: "color/reverse-dim",
                heading: "Reverse, dim, and SGR 39 and 49",
                rows: 2,
                foot: false,
                look_for: "Red on blue, then reversed and dimmed; orange on navy, dimmed, reversed, then the default colors.",
                wrong_looks_like: "A reversal that does not swap the colors, dim that does not darken, or a default that keeps the colors before it.",
                draw: reverse_dim,
            },
            Test {
                id: "color/grays",
                heading: "Grays: 232-255, then 24-bit steps",
                rows: 5,
                foot: false,
                look_for: "Two gray ramps from black to white as backgrounds, then the grays as letters on black and on white. On a gray panel, neighbouring steps merge where its levels do.",
                wrong_looks_like: "A step out of order, or a ramp that does not reach black or white.",
                draw: grays,
            },
        ],
    },
    Block {
        title: "Sprites and symbols",
        title_card: false,
        tests: &[
            Test {
                id: "sprites/boxes",
                heading: "Box drawing",
                rows: 4,
                foot: false,
                look_for: "Light, heavy, double and rounded boxes closed at every corner, then junctions and dashes, each line joining its neighbours.",
                wrong_looks_like: "A gap at a corner or between cells, or a line off the middle of its cell.",
                draw: boxes,
            },
            Test {
                id: "sprites/blocks",
                heading: "Blocks, eighths, quadrants and shades",
                rows: 2,
                foot: false,
                look_for: "Each block filling its part of the cell exactly, quadrants in place, and shades from light to dark.",
                wrong_looks_like: "A seam between neighbouring blocks, or a block of the wrong size.",
                draw: blocks,
            },
            Test {
                id: "sprites/braille",
                heading: "Braille",
                rows: 3,
                foot: false,
                look_for: "A smooth wave two rows high in cyan dots, then patterns of dots growing from none to all eight.",
                wrong_looks_like: "Dots off the cell's grid, or a wave broken between its rows.",
                draw: braille,
            },
            Test {
                id: "sprites/legacy",
                heading: "Symbols for Legacy Computing",
                rows: 7,
                foot: false,
                look_for: "Sextants, octants, wedges and the other block shapes, each filling its cell with no seam.",
                wrong_looks_like: "A box in place of a shape, or a seam between cells.",
                draw: legacy,
            },
            Test {
                id: "sprites/nerd-fonts",
                heading: "Nerd Font private use",
                rows: 1,
                foot: false,
                look_for: "The branch, Powerline arrows and icons where the font set holds Nerd Fonts' symbols, and boxes where it does not.",
                wrong_looks_like: "Half an icon, or an icon spilling into the next cell.",
                draw: nerd_fonts,
            },
        ],
    },
    Block {
        title: "Emoji and scripts",
        title_card: false,
        tests: &[
            Test {
                id: "emoji/emoji",
                heading: "Emoji: skin tones, ZWJ, flags, keycaps",
                rows: 5,
                foot: false,
                look_for: "Each emoji whole in two cells: each tone, family, profession, flag and keycap one picture, and each symbol as text with VS15 and as emoji with VS16.",
                wrong_looks_like: "An emoji in pieces or over more than two cells, or a sequence drawn as its parts.",
                draw: emoji,
            },
            Test {
                id: "emoji/utf-8",
                heading: "UTF-8: bytes, script; font shaping",
                rows: 15,
                foot: false,
                look_for: "Each sample in its script, after its bytes a character: marks on their letters, Hebrew and Arabic right to left, and Arabic joined.",
                wrong_looks_like: "Marks beside their letters, Hebrew or Arabic left to right, or a box where the font set holds the script.",
                draw: utf8,
            },
            Test {
                id: "emoji/wide-margin",
                heading: "A wide character at the margin wraps",
                rows: 2,
                foot: true,
                look_for: "The dots end one column short of the right edge, and the wide character stands whole at the start of the row below.",
                wrong_looks_like: "Half a character at the right edge, or the character lost.",
                draw: margin,
            },
        ],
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
}

/// Page `page` of the card for `profile` on `layout`: a cleared screen, the
/// cursor hidden, and the page's blocks.
pub fn page(profile: &Profile, layout: &Layout, page: usize) -> Vec<u8> {
    let mut out = b"\x1b[?25l\x1b[H\x1b[2J".to_vec();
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

fn combining(p: &mut Pen<'_, '_>) {
    p.article(
        0,
        0,
        "e\u{301}a\u{300}o\u{302}n\u{303}u\u{308}c\u{327}a\u{30a}z\u{30c} q\u{323}\u{307} | éàôñüçåž",
    );
}

fn cjk(p: &mut Pen<'_, '_>) {
    p.article(0, 0, "漢字 中文 日本語 ひらがな カタカナ");
    p.article(1, 0, "한국어 한글 훈민정음 ＡＢＣ１２３");
    p.article(2, 0, "a中b文c|字|");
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

fn underline_styles(p: &mut Pen<'_, '_>) {
    let styles = ["single", "double", "curly", "dotted", "dashed"];
    for (i, style) in styles.iter().enumerate() {
        let n = i + 1;
        let label = format!("4:{n} {style:<7}");
        let sample = format!("\x1b[4:{n}m{SAMPLE}");
        p.line(i, 0, &[Part::Explain(&label), Part::Article(&sample)]);
    }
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

/// The 16 colors as foreground, then in bold.
fn sixteen(p: &mut Pen<'_, '_>) {
    for (row, base) in [(0, 30), (1, 90)] {
        let s: String = (0..8)
            .map(|i| format!("{} {}", sgr(&(base + i).to_string()), base + i))
            .collect();
        p.article(row, 0, &s);
    }
    let s: String = (0..8)
        .map(|i| format!("\x1b[1;{}m 1;{}", 30 + i, 30 + i))
        .collect();
    p.article(2, 0, &s);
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

/// Light, heavy, double and rounded boxes, each naming its weight, then
/// junctions and dashes.
fn boxes(p: &mut Pen<'_, '_>) {
    let boxes: [(&str, [char; 6]); 4] = [
        ("light", ['┌', '─', '┐', '│', '└', '┘']),
        ("heavy", ['┏', '━', '┓', '┃', '┗', '┛']),
        ("double", ['╔', '═', '╗', '║', '╚', '╝']),
        ("round", ['╭', '─', '╮', '│', '╰', '╯']),
    ];
    for (i, (name, [tl, h, tr, v, bl, br])) in boxes.iter().enumerate() {
        let h7: String = std::iter::repeat_n(*h, 7).collect();
        let (v, name) = (v.to_string(), format!("{name:^7}"));
        p.article(0, i * 10, &format!("{tl}{h7}{tr}"));
        p.line(
            1,
            i * 10,
            &[Part::Article(&v), Part::Explain(&name), Part::Article(&v)],
        );
        p.article(2, i * 10, &format!("{bl}{h7}{br}"));
    }
    p.article(3, 0, "┼┬┴├┤╋┳┻┣┫╬╦╩╠╣╪╫┿╂ ┄┅┈┉╌╍ ╱╲╳ ╴╵╶╷");
}

fn blocks(p: &mut Pen<'_, '_>) {
    p.article(0, 0, "▀▄█▌▐ ▁▂▃▄▅▆▇█ ▏▎▍▌▋▊▉ ▖▗▘▙▚▛▜▝▞▟");
    p.article(1, 0, "░░▒▒▓▓██ ▔▕ \x1b[32m▓▒░\x1b[33m░▒▓\x1b[m ⣿⡇⠿⠛");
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

/// A wide character written where only the grid's last column is left,
/// which wraps whole to the first column of the row below. The dots run to
/// the grid's second last column, past the block when the grid is wider:
/// the card's last block has no neighbour to its right. The row below is
/// the block's last, whose first two columns are blank in every block.
fn margin(p: &mut Pen<'_, '_>) {
    let dots = p.to_margin();
    debug_assert!(dots >= BLOCK_COLS - 1);
    let line: String = std::iter::repeat_n('·', dots).chain(['界']).collect();
    p.article(0, 0, &line);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::terminal;
    use crate::profiles::PROFILES;
    use vtium_term::{Age, Attrs, Glyph, Rgb, Terminal};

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
    /// `plain` does, each its row, column and that color.
    fn moved(plain: &Terminal, marked: &Terminal) -> Vec<(usize, usize, Rgb)> {
        let (a, b) = (
            plain.screen().frame(plain.palette(), Age::NEVER),
            marked.screen().frame(marked.palette(), Age::NEVER),
        );
        let mut out = Vec::new();
        for row in 0..a.rows() {
            for col in 0..a.cols() {
                let (x, y) = (a.cell(row, col).unwrap(), b.cell(row, col).unwrap());
                assert_eq!(x.glyph, y.glyph, "{row},{col}");
                if x.fg != y.fg {
                    out.push((row, col, y.fg));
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
                    if color == heading {
                        headings.push((row, col));
                        assert_eq!(cell.fg, pal.color(3), "{at}");
                    } else {
                        assert_eq!(color, explanation, "{at}");
                        assert_eq!(cell.fg, pal.color(8), "{at}");
                    }
                    assert_eq!((cell.bg, cell.default_bg), (pal.bg(), true), "{at}");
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
}
