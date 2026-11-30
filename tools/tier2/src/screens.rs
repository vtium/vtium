//! Tier 2's screens, each with the golden that judges it.
//!
//! The first goldens were drawn with an outline font, DejaVu Sans Mono
//! through FreeType; two of them judge vtium where no outline glyph shows,
//! the two block screens, which hold only sprites and spaces. vtium's own
//! screens follow: text in unifont, color glyphs from an RGBA strike of a
//! vitrified set built in memory (vtium/vtium#23), the small displays in
//! the PSF fonts `tools/testfont` writes (vtium/vtium#75), vtium's own
//! drawing over a frame, its notices and on-screen display, at two display
//! sizes (ADR-1401 D5, D7), and pictures. The outline screens come last,
//! drawn from the test font set of outline fonts that [`crate::fonts`]
//! fetches (ADR-1503 D9).

use vtium_render::filter::{Fixed, Given};
use vtium_render::{Depth, Mark, Orientation, PartialRow, Placement};
use vtium_term::WidthMethod;

use vtium::config::keys::{self, Scheme};

use crate::draw::{
    Alone, DecoSpec, Decorations, Feed, FontKind, InkFonts, LinkHints, Overlay, Screen, Spacing,
    Take, TestFont, Words,
};
use crate::notices;
use crate::pictures;
use crate::pointers::PointerFile;

/// A screen, whose golden is `tools/tier2/goldens/<name>.ppm`.
#[derive(Clone, Copy, Debug)]
pub struct Case {
    pub screen: Screen,
}

/// Block elements and box drawing stacked across rows and columns
/// in one picture.
const BLOCKS: &[u8] = concat!(
    "██████ ▄▄▄▄ ┌──┬──┐ ╔══╦══╗ ┏━━┳━━┓ ╭──╮\r\n",
    "██████ ████ │  │  │ ║  ║  ║ ┃  ┃  ┃ │  │\r\n",
    "██████ ▀▀▀▀ ├──┼──┤ ╠══╬══╣ ┣━━╋━━┫ ╰──╯\r\n",
    "▐▌▐▌▐▌ ▖▗▘▝ │  │  │ ║  ║  ║ ┃  ┃  ┃ ╱╲╳\r\n",
    "▐▌▐▌▐▌ ▙▛▜▟ └──┴──┘ ╚══╩══╝ ┗━━┻━━┛ ▚▞\r\n",
    "▁▂▃▄▅▆▇█ ▏▎▍▌▋▊▉█ ▔▕ ░▒▓█ ┄┈╌ ┅┉╍\r\n",
    "┆┊╎ ┇┋╏ ╞╡╟╢ ╒╕╓╖ ┍┑┎┒ ┝┥┠┨ ╼╽╾╿ ╴╵╶╷\r\n",
    "┆┊╎ ┇┋╏ ╘╛╙╜ ╪╫┿╂ ┕┙┖┚ ╀╁╃╄ ╅╆╇╈ ╉╊\r\n",
    "\x1b[33;44m██▀▄▌▐░▒▓ ┼╋╬ ╭╮╰╯\x1b[0m\r\n",
)
.as_bytes();

const BLOCKS_DESC: &str = "Block elements and box drawing stacked across rows and columns: \
full blocks, halves that meet across a row and side by side, eighths, quadrants, shades, and \
light, double, heavy, rounded, diagonal and dashed lines, then blocks and lines in yellow on \
blue. Correct: blocks fill their cells and lines run from cell to cell with no gap between \
rows or columns.";

/// Text to the right and bottom edges, colored cells in the last column
/// and row, and a wide character whose second column the display lacks.
const EDGES: &[u8] = concat!(
    "edges\x1b[41m R\x1b[0m\x1b[42mG\x1b[0m\r\n",
    "\x1b[44m          \x1b[0m\r\n",
    "\x1b[4;9m0123456\x1b[0m\r\n",
    "\x1b[3;1H\x1b[30;43mlast\x1b[0m",
    "\x1b[1;11H\x1b[4m中\x1b[0m",
    "\x1b[3;11H\x1b[7m語\x1b[0m",
    "\x1b[4;8H\x1b[45m    \x1b[0m",
)
.as_bytes();

const EDGES_DESC: &str = "A grid of 12 by 4 cells on a display that holds 11 and a half \
columns and 4 rows and 3 pixel rows: text and colored cells reach the last whole column and \
row, and two wide characters start in the last whole column, an underlined one in the first \
row and a reversed one in the third, with a cell of the default background between them. \
Correct: the grid's last row on the text's bottom edge, with the 3 spare pixel rows above its \
first row, and the grid centred across, with 2 spare pixel columns on one side and 3 on the \
other, the odd one toward the display's right or bottom; the spare pixels in the default \
background; each wide character's left half, with its underline or reverse, in \
the last whole column, cut at the margin";

/// The `vs16` screen.
const VS16: &[u8] = concat!(
    "a\u{2764}\u{fe0f}b  VS16, wide\r\n",
    "a\u{2764}b  no selector, narrow\r\n",
    "a\u{2764}\u{fe0e}b  VS15, narrow\r\n",
    "\x1b[4ma\u{2764}\u{fe0f}b\x1b[0m  underlined\r\n",
)
.as_bytes();

/// Text, then erases, an insert and a scroll under a pen of bold,
/// underline, strike and a red background.
const ERASE: &[u8] = concat!(
    "line one stays as it is\r\n",
    "line two is erased from here to its end\r\n",
    "line three gets two cells inserted\r\n",
    "line four stays as it is\r\n",
    "line five is erased from here down",
    "\x1b[1;4;9;41m",
    "\x1b[2;13H\x1b[K",
    "\x1b[3;1H\x1b[2@",
    "\x1b[5;19H\x1b[J",
    "\x1b[T",
    "\x1b[0m",
)
.as_bytes();

/// The `wide-deco` screen: wide characters under each
/// underline style and strike, and one written at the last column.
const WIDE_DECO: &[u8] = concat!(
    "\x1b[4m日本語\x1b[0m \x1b[4:3m漢字\x1b[0m \x1b[4:4;58:5:196mカタカナ\x1b[0m\r\n",
    "\x1b[4:2m한글\x1b[0m \x1b[4:5m中文\x1b[0m \x1b[9m日本語\x1b[0m\r\n",
    "\x1b[4ma日b本c\x1b[0m\r\n",
    "\x1b[5;48H\x1b[4;9m語\x1b[0m",
)
.as_bytes();

/// The `ascii` screen.
const ASCII: &[u8] = concat!(
    "The quick brown fox jumps over the lazy dog.\r\n",
    "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG.\r\n",
    "0123456789 !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~\r\n",
    "iiiiiiii llllllll WWWWWWWW mmmmmmmm\r\n",
    "func main() { return 0; }  // 80x24 \r\n",
)
.as_bytes();

/// The `bold` screen.
const BOLD: &[u8] = concat!(
    "regular \x1b[1mbold\x1b[0m regular\r\n",
    "\x1b[1mThe quick brown fox jumps over\r\n",
    "the lazy dog 0123456789 !@#$%^&*()\x1b[0m\r\n",
    "\x1b[1;31mbold red\x1b[0m \x1b[1;32mbold green\x1b[0m \x1b[1;34mbold blue\x1b[0m\r\n",
)
.as_bytes();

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

/// The `palette` screen.
const PALETTE: &[u8] = concat!(
    "\x1b[40m  \x1b[41m  \x1b[42m  \x1b[43m  \x1b[44m  \x1b[45m  \x1b[46m  \x1b[47m  \x1b[100m  \x1b[101m  \x1b[102m  \x1b[103m  \x1b[104m  \x1b[105m  \x1b[106m  \x1b[107m  \x1b[0m\r\n",
    "\x1b[30mAB\x1b[31mAB\x1b[32mAB\x1b[33mAB\x1b[34mAB\x1b[35mAB\x1b[36mAB\x1b[37mAB\x1b[90mAB\x1b[91mAB\x1b[92mAB\x1b[93mAB\x1b[94mAB\x1b[95mAB\x1b[96mAB\x1b[97mAB\x1b[0m\r\n",
    "\x1b[48;5;16m  \x1b[48;5;52m  \x1b[48;5;88m  \x1b[48;5;124m  \x1b[48;5;160m  \x1b[48;5;196m  \x1b[48;5;202m  \x1b[48;5;214m  \x1b[48;5;226m  \x1b[48;5;154m  \x1b[48;5;46m  \x1b[48;5;48m  \x1b[48;5;51m  \x1b[48;5;27m  \x1b[48;5;21m  \x1b[48;5;129m  \x1b[48;5;232m  \x1b[48;5;244m  \x1b[48;5;255m  \x1b[0m\r\n",
    "\x1b[48;2;255;0;0m  \x1b[48;2;223;32;0m  \x1b[48;2;191;64;0m  \x1b[48;2;159;96;0m  \x1b[48;2;127;128;0m  \x1b[48;2;95;160;0m  \x1b[48;2;63;192;0m  \x1b[48;2;31;224;0m  \x1b[48;2;0;255;0m  \x1b[0m\r\n",
).as_bytes();

/// The `inverse` screen.
const INVERSE: &[u8] = concat!(
    "normal \x1b[7minverse\x1b[0m normal\r\n",
    "\x1b[7mWhole line inverted\x1b[0m\r\n",
    "\x1b[31;42mred on green \x1b[7mswapped\x1b[0m\r\n",
    "\x1b[1;7mbold inverse\x1b[0m\r\n",
)
.as_bytes();

/// The `cjk` screen.
const CJK: &[u8] = concat!(
    "日本語の端末表示 テスト\r\n",
    "中文字符 漢字 ひらがな カタカナ\r\n",
    "한글 테스트\r\n",
    "ＡＢＣＤ０１２３ abcd 0123\r\n",
    "a日b本c語d\r\n",
    "\x1b[1m日本語 bold\x1b[0m \x1b[7m日本語 inverse\x1b[0m\r\n",
)
.as_bytes();

/// The `box` screen.
const BOX: &[u8] = concat!(
    "┌──────┬──────┐ ╔══════╦══════╗\r\n",
    "│ cell │ cell │ ║ cell ║ cell ║\r\n",
    "├──────┼──────┤ ╠══════╬══════╣\r\n",
    "│      │      │ ║      ║      ║\r\n",
    "└──────┴──────┘ ╚══════╩══════╝\r\n",
    "░░▒▒▓▓██ ▀▄▌▐ ▁▂▃▄▅▆▇█ ▏▎▍▌▋▊▉█\r\n",
    "╭─╮ ╰─╯ ┏━┓ ┗━┛ ┃ ╱╲╳\r\n",
)
.as_bytes();

/// Links (OSC 8), one of them under the pointer: its pieces on several
/// rows share an id, so they are one link, in each of the styles a cell
/// can carry, and one wraps from the last column (ADR-1002, "Drawing").
const LINK_HOVER: &[u8] = concat!(
    "see \x1b]8;id=a;https://example.com/docs\x1b\\the docs\x1b]8;;\x1b\\ or \x1b]8;;https://example.com/b\x1b\\another link\x1b]8;;\x1b\\\r\n",
    "\x1b[4m\x1b]8;id=a;https://example.com/docs\x1b\\an underlined piece\x1b]8;;\x1b\\\x1b[0m plain text\r\n",
    "\x1b[4:3;58:5:46m\x1b]8;id=a;https://example.com/docs\x1b\\a green curl\x1b]8;;\x1b\\\x1b[0m, \x1b[4:3mthe text's curl\x1b[0m\r\n",
    "\x1b[31;47m\x1b]8;id=a;https://example.com/docs\x1b\\red on white\x1b]8;;\x1b\\\x1b[0m \x1b[7m\x1b]8;id=a;https://example.com/docs\x1b\\reversed\x1b]8;;\x1b\\\x1b[0m\r\n",
    "\x1b[5;29H\x1b]8;id=a;https://example.com/docs\x1b\\a piece that wraps\x1b]8;;\x1b\\",
)
.as_bytes();

/// A link under the pointer with Ctrl held: its address on the bottom
/// row, over the program's text, whose wide character the address's end
/// cuts in half (ADR-1002, "Drawing").
const LINK_OVERLAY: &[u8] = concat!(
    "see \x1b]8;;file://pixie/home/a/README.md\x1b\\README.md\x1b]8;;\x1b\\ for more\r\n",
    "\x1b[32mgreen text\x1b[0m and plain text\r\n",
    "\x1b[7mreversed\x1b[0m\r\n",
    "\r\n",
    "the line above is empty\r\n",
    "\x1b[33;44mabcdefghijklmnopqrstuvwxyz01\u{4e2d}tail text\x1b[0m",
)
.as_bytes();

const LINK_OVERLAY_DESC: &str = "A link (OSC 8) under the pointer on the top row with Ctrl \
held: its address, file://pixie/home/a/README.md, 29 bytes, shows on the bottom row, over \
yellow text on blue whose wide character stands in columns 28 and 29. In unifont. Correct: \
the address from the bottom row's first column in the default colors inverted, light on dark \
turned dark on light, in columns 0 to 28; column 29, the second half of the wide character the \
address covers, blank in blue; `tail text` after it in yellow on blue; the link on the top row \
under a dashed line, and the other rows as written.";

/// The `link-overlay` screen under reverse video (DECSCNM): the overlay
/// inverts against what the screen shows (ADR-1002, "Drawing").
const LINK_OVERLAY_REVERSE: &[u8] = concat!(
    "\x1b[?5h",
    "see \x1b]8;;file://pixie/home/a/README.md\x1b\\README.md\x1b]8;;\x1b\\ for more\r\n",
    "\x1b[32mgreen text\x1b[0m and plain text\r\n",
    "\r\n\r\n\r\n",
    "the bottom row: the program's own text",
)
.as_bytes();

const LINK_OVERLAY_REVERSE_DESC: &str = "A link (OSC 8) under the pointer on the top row with \
Ctrl held, under reverse video (DECSCNM), so the screen is dark text on light grey. In unifont. \
Correct: file://pixie/home/a/README.md on the bottom row in columns 0 to 28, light on dark, \
inverted against the screen; the rest of the bottom row from column 29, a space and `own text`, dark on light \
as the program wrote it; the link on the top row under a dashed line.";

/// A link under the pointer on the bottom row with Ctrl held: its long
/// address on the top row, cut at the row's end (ADR-1002, "Drawing").
const LINK_OVERLAY_CUT: &[u8] = concat!(
    "\x1b[1mthe program's own text on the top row\x1b[0m\r\n",
    "a second row\r\n",
    "\x1b[6;1Hsee \x1b]8;;https://example.com/a/very/long/path/to/a/page/index.html\x1b\\a long link\x1b]8;;\x1b\\ here",
)
.as_bytes();

const LINK_OVERLAY_CUT_DESC: &str = "A link (OSC 8) under the pointer on the bottom row with \
Ctrl held, whose address, https://example.com/a/very/long/path/to/a/page/index.html, is 57 \
bytes on a row of 40 columns. In unifont. Correct: the overlay on the top row, since the \
pointer is on the bottom one: the address's first 39 bytes, `https://example.com/a/very/long/path/to`, \
then `…` in the last column, all in the default colors inverted, over the bold text the \
program wrote there; the link on the bottom row under a dashed line.";

/// Link hints on a listing with three links, one of them on two rows
/// (ADR-1002, section 7).
const LINK_HINTS: &[u8] = concat!(
    "drwxr-xr-x 2 \x1b]8;;file://pixie/docs\x1b\\docs\x1b]8;;\x1b\\\r\n",
    "-rw-r--r-- 1 \x1b[1m\x1b]8;;file://pixie/README.md\x1b\\README.md\x1b]8;;\x1b\\\x1b[0m\r\n",
    "-rw-r--r-- 1 \x1b[32m\x1b]8;;file://pixie/Cargo.toml\x1b\\Cargo.toml\x1b]8;;\x1b\\\x1b[0m\r\n",
    "plain text, and \x1b]8;;file://pixie/docs\x1b\\docs\x1b]8;;\x1b\\ again",
)
.as_bytes();

const LINK_HINTS_DESC: &str = "Link hints (ADR-1002, section 7) on a listing whose names are \
links (OSC 8): docs, README.md in bold, Cargo.toml in green, and docs again on the fourth row. \
In unifont. Correct: the letter a on the d of the first docs, s on the R of README.md and d on \
the C of Cargo.toml, each in the default colors inverted, dark on light; every cell of the \
three links, the second docs included, under a dashed line in the text's color; no label on \
the second docs, which is the first link again; the bottom row reads `Type a link's label to \
copy its address. Press Escape to stop.` from its first column, inverted; the rest as written.";

/// Link hints with 31 links, so each label has two letters, after the
/// letter s is typed (ADR-1002, section 7).
const LINK_HINTS_TYPED: &[u8] = concat!(
    "\x1b]8;;x:00\x1b\\w00\x1b]8;;\x1b\\ \x1b]8;;x:01\x1b\\w01\x1b]8;;\x1b\\ \x1b]8;;x:02\x1b\\w02\x1b]8;;\x1b\\ \x1b]8;;x:03\x1b\\w03\x1b]8;;\x1b\\ \x1b]8;;x:04\x1b\\w04\x1b]8;;\x1b\\ \x1b]8;;x:05\x1b\\w05\x1b]8;;\x1b\\ \x1b]8;;x:06\x1b\\w06\x1b]8;;\x1b\\ \x1b]8;;x:07\x1b\\w07\x1b]8;;\x1b\\ \x1b]8;;x:08\x1b\\w08\x1b]8;;\x1b\\ \x1b]8;;x:09\x1b\\w09\x1b]8;;\x1b\\\r\n",
    "\x1b]8;;x:10\x1b\\w10\x1b]8;;\x1b\\ \x1b]8;;x:11\x1b\\w11\x1b]8;;\x1b\\ \x1b]8;;x:12\x1b\\w12\x1b]8;;\x1b\\ \x1b]8;;x:13\x1b\\w13\x1b]8;;\x1b\\ \x1b]8;;x:14\x1b\\w14\x1b]8;;\x1b\\ \x1b]8;;x:15\x1b\\w15\x1b]8;;\x1b\\ \x1b]8;;x:16\x1b\\w16\x1b]8;;\x1b\\ \x1b]8;;x:17\x1b\\w17\x1b]8;;\x1b\\ \x1b]8;;x:18\x1b\\w18\x1b]8;;\x1b\\ \x1b]8;;x:19\x1b\\w19\x1b]8;;\x1b\\\r\n",
    "\x1b]8;;x:20\x1b\\w20\x1b]8;;\x1b\\ \x1b]8;;x:21\x1b\\w21\x1b]8;;\x1b\\ \x1b]8;;x:22\x1b\\w22\x1b]8;;\x1b\\ \x1b]8;;x:23\x1b\\w23\x1b]8;;\x1b\\ \x1b]8;;x:24\x1b\\w24\x1b]8;;\x1b\\ \x1b]8;;x:25\x1b\\w25\x1b]8;;\x1b\\ \x1b]8;;x:26\x1b\\w26\x1b]8;;\x1b\\ \x1b]8;;x:27\x1b\\w27\x1b]8;;\x1b\\ \x1b]8;;x:28\x1b\\w28\x1b]8;;\x1b\\ \x1b]8;;x:29\x1b\\w29\x1b]8;;\x1b\\\r\n",
    "\x1b[4;64H\x1b]8;;x:30\x1b\\z\x1b]8;;\x1b\\",
)
.as_bytes();

const LINK_HINTS_TYPED_DESC: &str = "Link hints (ADR-1002, section 7) on 31 links (OSC 8), \
w00 to w29 in three rows of ten and z in the last column of the fourth row, after the letter s \
is typed. In unifont. Correct: only the labels that begin with s draw, each of two letters in \
the default colors inverted: sa over the w2 of w26, ss over w27, sd over w28, sf over w29, \
and sg in the last two columns of the fourth row, moved left so that it ends at the row's \
end; no label on w00 to w25; every link, labelled or not, under a dashed line; the bottom row \
reads `Type a link's label to copy its address. Press Escape to stop.`, inverted.";

const LINK_HOVER_DESC: &str = "Links (OSC 8) with the pointer over the first, whose pieces on \
every row share its id: plain, underlined, under a green SGR 58 curl, red on white, reversed, \
and one piece that wraps from the last column onto the next row. In unifont. Correct: every \
piece of the first link takes a dashed underline in place of its own, in the text's color or \
in green under the SGR 58 curl, the wrapped piece on both rows; `another link` and the text \
outside the links draw as plain text, and the curl outside the link stays curly.";

/// The `underline` screen.
const UNDERLINE: &[u8] = concat!(
    "\x1b[4mSingle gjpqy\x1b[0m  \x1b[4;58:5:196mSingle gjpqy\x1b[0m\r\n",
    "\x1b[4:2mDouble gjpqy\x1b[0m  \x1b[4:2;58:2::0:200:255mDouble gjpqy\x1b[0m\r\n",
    "\x1b[4:3mCurly  gjpqy\x1b[0m  \x1b[4:3;58:5:46mCurly  gjpqy\x1b[0m\r\n",
    "\x1b[4:4mDotted gjpqy\x1b[0m  \x1b[4:4;58:2::255:128:0mDotted gjpqy\x1b[0m\r\n",
    "\x1b[4:5mDashed gjpqy\x1b[0m  \x1b[4:5;58:5:201mDashed gjpqy\x1b[0m\r\n",
    "\x1b[31;4:3;58:5:226mred, yellow curl\x1b[59m then fg\x1b[0m\r\n",
    "\x1b[44;4mon blue\x1b[0m \x1b[7;4minverse\x1b[0m \x1b[1;4:2mbold double\x1b[0m\r\n",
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

/// The `strike` screen.
const STRIKE: &[u8] = concat!(
    "\x1b[9mstruck through gjpqy\x1b[0m plain\r\n",
    "\x1b[9;31mred strike\x1b[0m \x1b[9;42mstrike on green\x1b[0m\r\n",
    "\x1b[9;4mstrike and underline\x1b[0m \x1b[9;4:3;58:5:51mcurly too\x1b[0m\r\n",
    "\x1b[1;9mbold struck\x1b[0m \x1b[7;9minverse struck\x1b[0m\r\n",
    "\x1b[9m      \x1b[0m struck spaces\r\n",
)
.as_bytes();

/// The `conceal` screen.
const CONCEAL: &[u8] = concat!(
    "\x1b[8msecret\x1b[0m shown after a concealed word\r\n",
    "\x1b[8;4;9;53mlined\x1b[0m its underline, strike and overline hidden\r\n",
    "\x1b[8;41mon red\x1b[0m \x1b[8;7mreversed\x1b[0m \x1b[8;1;3mbold italic\x1b[0m\r\n",
    "password: \x1b[8mhunter2\x1b[28m revealed\x1b[0m\r\n",
)
.as_bytes();

/// The `rapid-blink-` screens: SGR 5 beside SGR 6, alone, both on one
/// word, with colors and lines, reversed, wide and bold, and ended by SGR
/// 25.
const RAPID_BLINK: &[u8] = concat!(
    "\x1b[5mslow\x1b[0m blinks by SGR 5, \x1b[6mfast\x1b[0m by SGR 6\r\n",
    "\x1b[5;6mboth\x1b[0m blinks at SGR 6's phase\r\n",
    "\x1b[6;4;31mred underlined fast\x1b[0m \x1b[6;7mreversed fast\x1b[0m\r\n",
    "\x1b[6m\u{4e2d}\u{6587}\x1b[0m wide \x1b[6;1mbold fast\x1b[25m steady\x1b[0m\r\n",
)
.as_bytes();

/// The `script-unifont` screen: superscript and subscript beside normal
/// text, in formulas, over descenders and accents, wide, in bold, italic,
/// red and reverse, under lines, and on block and line characters; then a
/// superscript and a subscript under each underline style, the strike, the
/// overline and both, and an underline across normal and script cells.
const SCRIPT: &[u8] = concat!(
    "x\x1b[73m2\x1b[75m + y\x1b[73m10\x1b[75m = z  H\x1b[74m2\x1b[75mO  C\x1b[74m6\x1b[75mH\x1b[74m12\x1b[0m\r\n",
    "normal \x1b[73msuperscript\x1b[75m \x1b[74msubscript\x1b[75m normal\r\n",
    "\x1b[73mgjpqy \u{c9}\u{c5}\x1b[75m gjpqy \u{c9}\u{c5} \x1b[74mgjpqy \u{c9}\u{c5}\x1b[0m\r\n",
    "\x1b[73m\u{4e2d}\u{6587}\x1b[75m\u{4e2d}\u{6587}\x1b[74m\u{4e2d}\u{6587}\x1b[0m wide\r\n",
    "\x1b[1;73mbold\x1b[0m \x1b[3;74mitalic\x1b[0m \x1b[31;73mred\x1b[0m \x1b[7;74mreversed\x1b[0m\r\n",
    "\x1b[4;73munder\x1b[0m \x1b[9;74mstruck\x1b[0m \x1b[73m\u{2500}\u{2588}\u{2591}\x1b[74m\u{2500}\u{2588}\u{2591}\x1b[0m blocks\r\n",
    "\x1b[73;4mxy\x1b[4:2mxy\x1b[4:3mxy\x1b[4:4mxy\x1b[4:5mxy\x1b[24;9mxy\x1b[29;53mxy\x1b[9mxy\x1b[0m superscript lines\r\n",
    "\x1b[74;4mxy\x1b[4:2mxy\x1b[4:3mxy\x1b[4:4mxy\x1b[4:5mxy\x1b[24;9mxy\x1b[29;53mxy\x1b[9mxy\x1b[0m subscript lines\r\n",
    "\x1b[4mx\x1b[73m2\x1b[75m+y\x1b[74m2\x1b[75m=z\x1b[73mn\x1b[0m underlined across scripts\r\n",
)
.as_bytes();

/// The `script-source` screen: superscript and subscript beside normal
/// text in a font that the test fonts draw, in formulas, over descenders,
/// in bold, italic, red and reverse, and under lines; then a superscript
/// and a subscript under each line, and an underline across normal and
/// script cells.
const SCRIPT_ASCII: &[u8] = concat!(
    "x\x1b[73m2\x1b[75m + y\x1b[73m10\x1b[75m = z  H\x1b[74m2\x1b[75mO  C\x1b[74m6\x1b[75mH\x1b[74m12\x1b[0m\r\n",
    "normal \x1b[73msuperscript\x1b[75m \x1b[74msubscript\x1b[75m normal\r\n",
    "gjpqy \x1b[73mgjpqy\x1b[75m \x1b[74mgjpqy\x1b[0m\r\n",
    "\x1b[1;73mbold\x1b[0m \x1b[3;74mitalic\x1b[0m \x1b[31;73mred\x1b[0m \x1b[7;74mreversed\x1b[0m\r\n",
    "\x1b[4;73munder\x1b[0m \x1b[9;74mstruck\x1b[0m\r\n",
    "\x1b[73;4mxy\x1b[4:2mxy\x1b[4:3mxy\x1b[4:4mxy\x1b[4:5mxy\x1b[24;9mxy\x1b[29;53mxy\x1b[9mxy\x1b[0m superscript lines\r\n",
    "\x1b[74;4mxy\x1b[4:2mxy\x1b[4:3mxy\x1b[4:4mxy\x1b[4:5mxy\x1b[24;9mxy\x1b[29;53mxy\x1b[9mxy\x1b[0m subscript lines\r\n",
    "\x1b[4mx\x1b[73m2\x1b[75m+y\x1b[74m2\x1b[75m=z\x1b[73mn\x1b[0m underlined across scripts\r\n",
)
.as_bytes();

/// The `overline` screen.
const OVERLINE: &[u8] = concat!(
    "\x1b[53moverlined gjpqy \u{c9}\u{c5}\x1b[0m plain\r\n",
    "\x1b[53;31mred over\x1b[0m \x1b[53;42mover on green\x1b[0m\r\n",
    "\x1b[53;4mover and under\x1b[0m \x1b[53;9mover and strike\x1b[0m\r\n",
    "\x1b[1;53mbold over\x1b[0m \x1b[7;53mreversed over\x1b[0m\r\n",
    "\x1b[53m      \x1b[0m overlined spaces\r\n",
    "\x1b[53mtwo rows\x1b[0m\r\n",
    "\x1b[53moverlined\x1b[0m\r\n",
)
.as_bytes();

/// The `deco-config` screen.
/// Also the `deco-force` screen's.
const DECO_CONFIG: &[u8] = concat!(
    "\x1b[4mconfigured underline\x1b[0m \x1b[9mconfigured strike\x1b[0m\r\n",
    "\x1b[4:3;58:5:46mSGR 58 green\x1b[0m \x1b[4:4;58:2::255:255:0mSGR 58 yellow\x1b[0m\r\n",
    "\x1b[32;4mgreen text\x1b[0m \x1b[33;9mstruck yellow text\x1b[0m\r\n",
    "\x1b[4:2;9mdouble and strike\x1b[0m\r\n",
)
.as_bytes();

/// The `combining` screen.
const COMBINING: &[u8] = concat!(
    "precomposed: é ã ñ\r\n",
    "decomposed:  e\u{301} a\u{303}\u{300} n\u{308}\r\n",
    "in words: cafe\u{301} na\u{303}\u{300}o n\u{308}ice\r\n",
    "\x1b[4mu\u{308}nderlined e\u{301}\x1b[0m \x1b[9mstruck a\u{303}\u{300}\x1b[0m\r\n",
    "bold: \x1b[1me\u{301} a\u{303}\u{300} n\u{308}\x1b[0m\r\n",
)
.as_bytes();

/// The `mosaic` screen.
const MOSAIC: &[u8] = concat!(
    "braille ⠀⠁⠂⠃⠄⠅⠆⠇⠈⠉⠊⠋⠌⠍⠎⠏⠐⠑⠒⠓⠔⠕⠖⠗⠘⠙⠚⠛⠜⠝⠞⠟⠠⠡⠢⠣⠤⠥⠦⠧⠨⠩⠪⠫⠬⠭⠮⠯⠰⠱⠲⠳⠴⠵⠶⠷⠸⠹⠺⠻⠼⠽⠾⠿\r\n",
    "        ⡀⡁⡂⡃⡄⡅⡆⡇⡈⡉⡊⡋⡌⡍⡎⡏⡐⡑⡒⡓⡔⡕⡖⡗⡘⡙⡚⡛⡜⡝⡞⡟⡠⡡⡢⡣⡤⡥⡦⡧⡨⡩⡪⡫⡬⡭⡮⡯⡰⡱⡲⡳⡴⡵⡶⡷⡸⡹⡺⡻⡼⡽⡾⡿\r\n",
    "        ⢀⢁⢂⢃⢄⢅⢆⢇⢈⢉⢊⢋⢌⢍⢎⢏⢐⢑⢒⢓⢔⢕⢖⢗⢘⢙⢚⢛⢜⢝⢞⢟⢠⢡⢢⢣⢤⢥⢦⢧⢨⢩⢪⢫⢬⢭⢮⢯⢰⢱⢲⢳⢴⢵⢶⢷⢸⢹⢺⢻⢼⢽⢾⢿\r\n",
    "        ⣀⣁⣂⣃⣄⣅⣆⣇⣈⣉⣊⣋⣌⣍⣎⣏⣐⣑⣒⣓⣔⣕⣖⣗⣘⣙⣚⣛⣜⣝⣞⣟⣠⣡⣢⣣⣤⣥⣦⣧⣨⣩⣪⣫⣬⣭⣮⣯⣰⣱⣲⣳⣴⣵⣶⣷⣸⣹⣺⣻⣼⣽⣾⣿\r\n",
    "sextants🬀🬁🬂🬃🬄🬅🬆🬇🬈🬉🬊🬋🬌🬍🬎🬏🬐🬑🬒🬓🬔🬕🬖🬗🬘🬙🬚🬛🬜🬝🬞🬟🬠🬡🬢🬣🬤🬥🬦🬧🬨🬩🬪🬫🬬🬭🬮🬯🬰🬱🬲🬳🬴🬵🬶🬷🬸🬹🬺🬻\r\n",
    "octants 𜴀𜴁𜴂𜴃𜴄𜴅𜴆𜴇𜴈𜴉𜴊𜴋𜴌𜴍𜴎𜴏𜴐𜴑𜴒𜴓𜴔𜴕𜴖𜴗𜴘𜴙𜴚𜴛𜴜𜴝𜴞𜴟𜴠𜴡𜴢𜴣𜴤𜴥𜴦𜴧𜴨𜴩𜴪𜴫𜴬𜴭𜴮𜴯𜴰𜴱𜴲𜴳𜴴𜴵𜴶𜴷𜴸𜴹𜴺𜴻𜴼𜴽𜴾𜴿\r\n",
    "        𜵀𜵁𜵂𜵃𜵄𜵅𜵆𜵇𜵈𜵉𜵊𜵋𜵌𜵍𜵎𜵏𜵐𜵑𜵒𜵓𜵔𜵕𜵖𜵗𜵘𜵙𜵚𜵛𜵜𜵝𜵞𜵟𜵠𜵡𜵢𜵣𜵤𜵥𜵦𜵧𜵨𜵩𜵪𜵫𜵬𜵭𜵮𜵯𜵰𜵱𜵲𜵳𜵴𜵵𜵶𜵷𜵸𜵹𜵺𜵻𜵼𜵽𜵾𜵿\r\n",
    "        𜶀𜶁𜶂𜶃𜶄𜶅𜶆𜶇𜶈𜶉𜶊𜶋𜶌𜶍𜶎𜶏𜶐𜶑𜶒𜶓𜶔𜶕𜶖𜶗𜶘𜶙𜶚𜶛𜶜𜶝𜶞𜶟𜶠𜶡𜶢𜶣𜶤𜶥𜶦𜶧𜶨𜶩𜶪𜶫𜶬𜶭𜶮𜶯𜶰𜶱𜶲𜶳𜶴𜶵𜶶𜶷𜶸𜶹𜶺𜶻𜶼𜶽𜶾𜶿\r\n",
    "        𜷀𜷁𜷂𜷃𜷄𜷅𜷆𜷇𜷈𜷉𜷊𜷋𜷌𜷍𜷎𜷏𜷐𜷑𜷒𜷓𜷔𜷕𜷖𜷗𜷘𜷙𜷚𜷛𜷜𜷝𜷞𜷟𜷠𜷡𜷢𜷣𜷤𜷥\r\n",
    "\r\n",
    "🬗🬗🬗🬗🬗🬗🬗🬗 𜶉𜶉𜶉𜶉𜶉𜶉𜶉𜶉 ⣿⣿⣿⣿⣿⣿⣿⣿ ⠀⡠⠔⠉⠉⠑⠤⡀⠀⠀⠀⠀⠀⠀⠀⠀ 🬭🬭🬭🬭 𜷋𜷋𜷋𜷋\r\n",
    "🬤🬤🬤🬤🬤🬤🬤🬤 𜶉𜶉𜶉𜶉𜶉𜶉𜶉𜶉 ⣿⣿⣿⣿⣿⣿⣿⣿ ⠜⠀⠀⠀⠀⠀⠀⠈⢢⠀⠀⠀⠀⠀⠀⢀ 🬰🬰🬰🬰 𜷒𜷒𜷒𜷒\r\n",
    "🬗🬗🬗🬗🬗🬗🬗🬗 𜶉𜶉𜶉𜶉𜶉𜶉𜶉𜶉 ⣿⣿⣿⣿⣿⣿⣿⣿ ⠀⠀⠀⠀⠀⠀⠀⠀⠀⠑⠢⣀⣀⡠⠒⠁ 🬂🬂🬂🬂 𜴂𜴂𜴂𜴂\r\n",
    "\r\n",
    "\x1b[33;44m🬗🬗🬗🬗🬗🬗🬗🬗 𜶉𜶉𜶉𜶉𜶉𜶉𜶉𜶉 ⣿⣿⣿⣿⣿⣿⣿⣿\r\n",
    "🬤🬤🬤🬤🬤🬤🬤🬤 𜶉𜶉𜶉𜶉𜶉𜶉𜶉𜶉 ⣿⣿⣿⣿⣿⣿⣿⣿\x1b[0m",
)
.as_bytes();

/// The `legacy` screens: every block shape of Symbols for Legacy
/// Computing and its Supplement that vtium-font draws as a sprite, in
/// codepoint order; then shapes that join across cells and rows: chained
/// diamonds of light diagonals, the checker board fill beside its
/// inverse, the two diagonal fills side by side, circles of quarters and
/// of halves, staircases of
/// eighth blocks, and patterns of the one quarter blocks; then the
/// diamonds, fills and circles in yellow on blue.
const LEGACY: &[u8] = concat!(
    "legacy  🬼🬽🬾🬿🭀🭁🭂🭃🭄🭅🭆🭇🭈🭉🭊🭋🭌🭍🭎🭏🭐🭑🭒🭓🭔🭕🭖🭗🭘🭙🭚🭛🭜🭝🭞🭟🭠🭡🭢🭣🭤🭥🭦🭧🭨🭩🭪🭫🭬🭭🭮🭯🭰🭱🭲🭳🭴🭵🭶🭷🭸🭹🭺🭻\r\n",
    "        🭼🭽🭾🭿🮀🮁🮂🮃🮄🮅🮆🮇🮈🮉🮊🮋🮌🮍🮎🮏🮐🮑🮒🮔🮕🮖🮗🮘🮙🮚🮛🮜🮝🮞🮟🮠🮡🮢🮣🮤🮥🮦🮧🮨🮩🮪🮫🮬🮭🮮🮯\r\n",
    "        🮽🮾🮿🯎🯏🯐🯑🯒🯓🯔🯕🯖🯗🯘🯙🯚🯛🯜🯝🯞🯟🯠🯡🯢🯣🯤🯥🯦🯧🯨🯩🯪🯫🯬🯭🯮🯯\r\n",
    "quarters𜺠𜺡𜺢𜺣𜺤𜺥𜺦𜺧𜺨𜺩𜺪𜺫𜺬𜺭𜺮𜺯\r\n",
    "\r\n",
    "🮣🮢🮣🮢🮣🮢🮣🮢 🮕🮕🮕🮕🮖🮖🮖🮖 🮘🮘🮘🮘🮙🮙🮙🮙 🯮🯭 🯩🯫 🯪 ▔🭶🭷🭸🭹🭺🭻▁\r\n",
    "🮡🮠🮡🮠🮡🮠🮡🮠 🮕🮕🮕🮕🮖🮖🮖🮖 🮘🮘🮘🮘🮙🮙🮙🮙 🯬🯯 🯩🯫 🯨 ▁🭻🭺🭹🭸🭷🭶▔\r\n",
    "🮣🮢🮣🮢🮣🮢🮣🮢 🮕🮕🮕🮕🮖🮖🮖🮖 🮘🮘🮘🮘🮙🮙🮙🮙 ▏🭰🭱🭲🭳🭴🭵▕ 𜺨𜺬 𜺣𜺠\r\n",
    "🮡🮠🮡🮠🮡🮠🮡🮠 🮕🮕🮕🮕🮖🮖🮖🮖 🮘🮘🮘🮘🮙🮙🮙🮙 ▕🭵🭴🭳🭲🭱🭰▏ 𜺣𜺠 𜺨𜺬\r\n",
    "\r\n",
    "\x1b[33;44m🮣🮢🮣🮢🮣🮢🮣🮢 🮕🮕🮕🮕🮖🮖🮖🮖 🮘🮘🮘🮘🮙🮙🮙🮙 🯮🯭 🯩🯫\r\n",
    "🮡🮠🮡🮠🮡🮠🮡🮠 🮕🮕🮕🮕🮖🮖🮖🮖 🮘🮘🮘🮘🮙🮙🮙🮙 🯬🯯 🯩🯫\x1b[0m",
)
.as_bytes();

const LEGACY_UNIFONT_DESC: &str = "Every block shape of Symbols for Legacy Computing and its Supplement that vtium draws as a sprite, in codepoint order: U+1FB3C to U+1FB92, U+1FB94 to U+1FBAF, U+1FBBD to U+1FBBF and U+1FBCE to U+1FBEF, then the one quarter blocks U+1CEA0 to U+1CEAF. Then shapes that join across cells and rows: chained diamonds of light diagonals, the checker board fill beside its inverse, the two diagonal fills side by side, a circle of four quarters and one of two halves, a circle of two halves stacked, staircases of horizontal and vertical eighth blocks, and patterns of the one quarter blocks; then the diamonds, fills and circles in yellow on blue. In unifont's 8x16 cells. Correct: each shape as the Unicode 18.0 code charts draw it, filling its part of the cell; the diagonals meet at the cells' edges, so the diamonds close; the checker boards and diagonal fills run across cells and rows with no seam; the quarters and halves close into round circles; each eighth block one step from its neighbour's.";

/// The `emoji` screen.
const EMOJI: &[u8] = concat!(
    "😀 👍 a☺b  wide, wide, narrow text\r\n",
    "👨\u{200d}👩\u{200d}👧 👍🏽 🇯🇵 1\u{fe0f}\u{20e3}  family, tone, flag, keycap\r\n",
    "❤\u{fe0f} ❤\u{fe0e} ❤  VS16, VS15, none\r\n",
    "a😀b  between letters\r\n",
    "\x1b[4m😀\x1b[0m \x1b[9m😀\x1b[0m \x1b[7m😀\x1b[0m \x1b[4:3;58:5:196m👍🏽\x1b[0m  under, strike, reverse, curl\r\n",
    "🫨  missing\r\n",
    "\x1b[7;48H😀",
).as_bytes();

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

/// Color glyphs from an RGBA strike (vtium/vtium#23): beside text, on
/// colored backgrounds, reversed, under each decoration, in the narrow
/// presentation, one the set lacks, and one written at the last column.
const EMOJI_RGBA: &[u8] = concat!(
    "a😀b🚀c❤\u{fe0f}d \x1b[1m😀\x1b[0m  text beside color, bold\r\n",
    "\x1b[44m 😀 🚀 ❤\u{fe0f} \x1b[43m 😀 🚀 \x1b[48;5;28m 😀 \x1b[0m on blue, yellow, green\r\n",
    "\x1b[7m 😀 🚀 ❤\u{fe0f} \x1b[0m \x1b[7;34;43m 😀 \x1b[0m  reversed, blue on yellow\r\n",
    "\x1b[4m😀🚀❤\u{fe0f}\x1b[0m \x1b[4:3;58:5:196m😀🚀\x1b[0m \x1b[4:2;44m😀\x1b[0m ",
    "\x1b[4;58;2;0;255;0m🚀\x1b[0m  underlines\r\n",
    "\x1b[9m😀🚀❤\u{fe0f}\x1b[0m \x1b[9;31m😀\x1b[0m \x1b[9;4;41m🚀\x1b[0m \x1b[7;9m😀\x1b[0m  struck\r\n",
    "a❤b a❤\u{fe0e}b a❤\u{fe0f}b \x1b[41ma❤b\x1b[0m  none, VS15, VS16\r\n",
    "lacks \u{1f44d}, text \x1b[32mgreen\x1b[0m \x1b[1;34mbold blue\x1b[0m\r\n",
    "the grin wraps from the last column",
    "\x1b[8;48H😀",
)
.as_bytes();

/// emoji-rgba-marks's bytes: the heart, which takes one cell with no
/// selector, beside the cells a selection covers, and two hearts on each
/// side of the y a block cursor stands on, all on yellow.
const EMOJI_RGBA_MARKS: &[u8] = concat!(
    "\x1b[43ma\u{2764}b  a\u{2764}b    \r\n",
    "x\u{2764}y\u{2764}z       \x1b[0m",
)
.as_bytes();

/// The 320x240 floor (vtium/vtium#75): a full-width title, a shell session
/// with a line that wraps, a box of sprites around styled words, the 16
/// background and foreground colors, block, shade, Braille and sextant
/// sprites, Latin-1 and punctuation the font holds, two characters it
/// lacks, the underline styles, text ending in the last column, and an
/// editor's status line across the last row.
const SMALL_40: &[u8] = concat!(
    "\x1b[7m 320x240, 8x8 PSF2 font: 40x30 cells    \x1b[0m\r\n",
    "login: pi\r\n",
    "\x1b[1;32mpi@sbc\x1b[0m:\x1b[1;34m~\x1b[0m$ ls\r\n",
    "\x1b[1;34mbin\x1b[0m  \x1b[1;32mrun.sh\x1b[0m  notes.txt  \x1b[36mlib.so\x1b[0m\r\n",
    "\x1b[1;32mpi@sbc\x1b[0m:\x1b[1;34m~\x1b[0m$ echo a line past 40 cells wraps\r\n",
    "a line past 40 cells wraps\r\n",
    "\r\n",
    "┌──────────┬─────────┐\r\n",
    "│ \x1b[1mbold\x1b[0m     │ \x1b[4munder\x1b[0m   │\r\n",
    "├──────────┼─────────┤\r\n",
    "│ \x1b[9mstruck\x1b[0m   │ \x1b[7mreverse\x1b[0m │\r\n",
    "└──────────┴─────────┘\r\n",
    "\x1b[40m  \x1b[41m  \x1b[42m  \x1b[43m  \x1b[44m  \x1b[45m  \x1b[46m  \x1b[47m  ",
    "\x1b[100m  \x1b[101m  \x1b[102m  \x1b[103m  \x1b[104m  \x1b[105m  \x1b[106m  \x1b[107m  \x1b[0m\r\n",
    "\x1b[30;47mAB\x1b[31;49mAB\x1b[32mAB\x1b[33mAB\x1b[34mAB\x1b[35mAB\x1b[36mAB\x1b[37mAB",
    "\x1b[90mAB\x1b[91mAB\x1b[92mAB\x1b[93mAB\x1b[94mAB\x1b[95mAB\x1b[96mAB\x1b[97mAB\x1b[0m\r\n",
    "░▒▓█ ▀▄▌▐ ▁▂▃▄▅▆▇█ ⠿⣿⡇ 🬗🬤🬗🬤\r\n",
    "café naïve £5 ½ ¿¡ ©® «» ×÷ ÆØÅ\r\n",
    "“quotes” – — … • € ←↑→↓\r\n",
    "lacks: 中 wide, \u{2603} narrow\r\n",
    "\x1b[4:3mcurly\x1b[0m \x1b[4:2mdouble\x1b[0m \x1b[4:4mdots\x1b[0m \x1b[4:5mdash\x1b[0m ",
    "\x1b[4;58:5:196mred\x1b[0m\r\n",
    "\x1b[4:3;58:5:196mcurl\x1b[0m \x1b[4:2;58:5:46mdouble\x1b[0m \x1b[4:4;58:5:226mdots\x1b[0m ",
    "\x1b[4:5;58:5:201mdash\x1b[0m \x1b[9;31mstruck\x1b[0m \x1b[9;4;36;58:5:226mboth\x1b[0m\r\n",
    "\x1b[1;32mpi@sbc\x1b[0m:\x1b[1;34m~\x1b[0m$ vi notes.txt",
    "\x1b[28;31H\x1b[42mright edge\x1b[0m",
    "\x1b[30;1H\x1b[7m\"notes.txt\" 3L, 42B            1,1   All\x1b[0m",
)
.as_bytes();

/// The 640x480 display: the 320x240 screen's parts at 80 columns, with the
/// 256-color palette's ramps, and a line past 80 cells that wraps.
const SMALL_80: &[u8] = concat!(
    "\x1b[7m 640x480, 8x16 PSF1 font: 80x30 cells, where everything vtium supports is usable\x1b[0m\r\n",
    "login: pi\r\n",
    "\x1b[1;32mpi@sbc\x1b[0m:\x1b[1;34m~\x1b[0m$ ls -l\r\n",
    "total 3\r\n",
    "drwxr-xr-x 2 pi pi 4096 Oct 27 12:00 \x1b[1;34mbin\x1b[0m\r\n",
    "-rwxr-xr-x 1 pi pi  210 Oct 27 12:00 \x1b[1;32mrun.sh\x1b[0m\r\n",
    "-rw-r--r-- 1 pi pi   42 Oct 27 12:00 notes.txt\r\n",
    "\x1b[1;32mpi@sbc\x1b[0m:\x1b[1;34m~\x1b[0m$ echo a line longer than eighty cells wraps to the next row, as a shell's does\r\n",
    "a line longer than eighty cells wraps to the next row, as a shell's does\r\n",
    "\r\n",
    "┌────────────┬────────────┬────────────┬────────────┐ ╔══════╗ ┏━━━━━━┓ ╭──────╮\r\n",
    "│ \x1b[1mbold\x1b[0m       │ \x1b[4munderline\x1b[0m  │ \x1b[9mstruck\x1b[0m     │ \x1b[7mreverse\x1b[0m    │ ║ \x1b[3mital\x1b[0m ║ ┃ \x1b[2mdim\x1b[0m  ┃ │ \x1b[5mblink\x1b[0m│\r\n",
    "└────────────┴────────────┴────────────┴────────────┘ ╚══════╝ ┗━━━━━━┛ ╰──────╯\r\n",
    "\x1b[40m  \x1b[41m  \x1b[42m  \x1b[43m  \x1b[44m  \x1b[45m  \x1b[46m  \x1b[47m  ",
    "\x1b[100m  \x1b[101m  \x1b[102m  \x1b[103m  \x1b[104m  \x1b[105m  \x1b[106m  \x1b[107m  \x1b[0m ",
    "\x1b[30;47mAB\x1b[31;49mAB\x1b[32mAB\x1b[33mAB\x1b[34mAB\x1b[35mAB\x1b[36mAB\x1b[37mAB",
    "\x1b[90mAB\x1b[91mAB\x1b[92mAB\x1b[93mAB\x1b[94mAB\x1b[95mAB\x1b[96mAB\x1b[97mAB\x1b[0m\r\n",
    "\x1b[48;5;16m  \x1b[48;5;52m  \x1b[48;5;88m  \x1b[48;5;124m  \x1b[48;5;160m  \x1b[48;5;196m  \x1b[48;5;202m  \x1b[48;5;214m  \x1b[48;5;226m  \x1b[48;5;154m  ",
    "\x1b[48;5;46m  \x1b[48;5;48m  \x1b[48;5;51m  \x1b[48;5;27m  \x1b[48;5;21m  \x1b[48;5;129m  \x1b[48;5;232m  \x1b[48;5;244m  \x1b[48;5;255m  \x1b[0m ",
    "\x1b[48;2;255;0;0m  \x1b[48;2;191;64;0m  \x1b[48;2;127;128;0m  \x1b[48;2;63;192;0m  \x1b[48;2;0;255;0m  \x1b[0m\r\n",
    "░▒▓█ ▀▄▌▐ ▁▂▃▄▅▆▇█ ▏▎▍▌▋▊▉ ⠁⠃⠇⡇⣇⣧⣷⣿ 🬀🬁🬂🬃🬄🬅 ▖▗▘▝▙▛▜▟\r\n",
    "café naïve £5 ½ ¿¡ ©® «» ×÷ ÆØÅ àéîõü ÀÉÎÕÜ ß µ ¶ § ° ±\r\n",
    "“quotes” ‘single’ – en — em … • €12 ←↑→↓ \u{fffd}\r\n",
    "the font lacks: 中文 wide, \u{2603}\u{266a} narrow, a\u{301} combined\r\n",
    "\x1b[4mone\x1b[0m \x1b[4:2mdouble\x1b[0m \x1b[4:3mcurly\x1b[0m \x1b[4:4mdotted\x1b[0m \x1b[4:5mdashed\x1b[0m ",
    "\x1b[4:3;58:5:196mred curl\x1b[0m \x1b[9;31mred strike\x1b[0m \x1b[1;4mbold under\x1b[0m\r\n",
    "\x1b[4;58:5:46mgreen under\x1b[0m \x1b[4:2;58:5:226myellow double\x1b[0m \x1b[4:4;58:5:201mmagenta dots\x1b[0m ",
    "\x1b[4:5;58:5:51mcyan dash\x1b[0m \x1b[9;32mgreen strike\x1b[0m \x1b[9;4:3;34;58:5:196mblue, red curl\x1b[0m\r\n",
    "\x1b[1;32mpi@sbc\x1b[0m:\x1b[1;34m~\x1b[0m$ vi notes.txt",
    "\x1b[28;71H\x1b[42mright edge\x1b[0m",
    "\x1b[30;1H\x1b[7m\"notes.txt\" 3L, 42B                                            1,1           All\x1b[0m",
)
.as_bytes();

/// The `deco-config` settings: `underline-color=196`,
/// `strike-color=#00c0ff`.
const DECO_CONF: Decorations = Decorations {
    underline: Some(DecoSpec::Index(196)),
    strike: Some(DecoSpec::Rgb(0x00, 0xc0, 0xff)),
    force: false,
};

/// The geometry screen in `orientation`, named `name`.
const fn edges(name: &'static str, orientation: Orientation) -> Case {
    Case {
        screen: Screen {
            orientation,
            display: Some((11 * 8 + 5, 4 * 16 + 3)),
            ..Screen::new(name, EDGES_DESC, EDGES, 12, 4)
        },
    }
}

/// Ten numbered lines, the cursor on the bottom row.
const SCROLL: &[u8] =
    b"line 0\r\nline 1\r\nline 2\r\nline 3\r\nline 4\r\nline 5\r\nline 6\r\nline 7\r\nline 8\r\nline 9";

/// Three line feeds on the bottom row, then a reverse index on the top row,
/// so the screen moves three rows up and one down between two frames.
const SCROLL_NEXT: &[u8] = b"\r\nline 10\r\nline 11\r\nline 12\x1b[1;1H\x1bMtop again\x1b[10;1H";

const SCROLL_DESC: &str = "Four frames into a double-buffered display of 389x167 pixels, a grid of 48 by 10 cells with a border around it: ten numbered lines, then three line feeds on the bottom row and a reverse index on the top row between two frames. Each frame is shown the redraw way, by the pan over buffers taller than the screen and by the copy from a ring in memory, and the three must show the same pixels. In unifont. Correct: `top again` on the top row, `line 3` to `line 11` below it, and the border plain around the grid.";

/// A screen that scrolls between frames, which the pan and the copy show
/// as the redraw does (ADR-1310 D6), on a display turned as `orientation`
/// says.
const fn scrolls(name: &'static str, orientation: Orientation) -> Case {
    Case {
        screen: Screen {
            orientation,
            display: Some((48 * 8 + 5, 10 * 16 + 7)),
            next: Some(SCROLL_NEXT),
            scrollback: 100,
            ..Screen::new(name, SCROLL_DESC, SCROLL, 48, 10)
        },
    }
}

/// Thirteen numbered lines on the main screen, three in the scrollback,
/// then the alternate screen with two lines of its own.
const ROWS_ABOVE_ALT: &[u8] = concat!(
    "line 0\r\nline 1\r\nline 2\r\nline 3\r\nline 4\r\nline 5\r\nline 6\r\n",
    "line 7\r\nline 8\r\nline 9\r\nline 10\r\nline 11\r\nline 12",
    "\x1b[?1049h\x1b[Hon the alternate screen\r\nno row lies above it",
)
.as_bytes();

const ROWS_ABOVE_ALT_DESC: &str = "The rows above the screen on the alternate screen: a grid of 48 by 10 cells on a display of 389x167 pixels, with smooth scrolling on and 7 spare lines above the grid. Thirteen numbered lines on the main screen put three in its scrollback, then the program switches to the alternate screen (DEC mode 1049) and writes two lines there. In unifont. Correct: `on the alternate screen` on the top row and `no row lies above it` below it; the 7 spare lines above the grid in the border's color across the whole display, since the alternate screen has no scrollback; the grid's last row on the display's bottom edge.";

/// Thirteen numbered lines, three in the scrollback, each line in its own
/// background color so the row above shows in the spare lines.
const ROWS_ABOVE_NOTICE: &[u8] = concat!(
    "\x1b[44mline 0\x1b[K\r\n\x1b[45mline 1\x1b[K\r\n\x1b[46mline 2\x1b[K\r\n",
    "\x1b[0mline 3\r\nline 4\r\nline 5\r\nline 6\r\nline 7\r\nline 8\r\n",
    "line 9\r\nline 10\r\nline 11\r\nline 12",
)
.as_bytes();

const ROWS_ABOVE_NOTICE_DESC: &str = "A notice ending over the spare lines: a grid of 48 by 10 cells on a display of 389x167 pixels, with smooth scrolling on and 7 spare lines above the grid. Thirteen numbered lines put three in the scrollback, the third, line 2, on a cyan background. A notice is drawn over the first frame at the display's top, across the spare lines and the top rows, then it goes, and two more frames are drawn, one into each buffer. In unifont. Correct: no trace of the notice; the spare lines show the bottom of line 2's cyan row across the grid's width, with the border's color beside it; `line 3` to `line 12` on the screen; the grid's last row on the display's bottom edge.";

/// The grid at the bottom with the rows of history in the spare lines
/// above it, as a console with smooth scrolling on places it, under
/// `partial-row`'s default.
const SMOOTH: Placement = Placement::Bottom(PartialRow::History);

const ROWS_ABOVE_BLANK_DESC: &str = "The partial row blanked: a grid of 48 by 10 cells on a display of 389x167 pixels, with smooth scrolling on and `partial-row = blank`, which leaves 7 spare lines above the grid. Thirteen numbered lines put three in the scrollback, the third, line 2, on a cyan background. In unifont. Correct: the 7 spare lines above the grid in the border's color across the whole display, with no trace of line 2's cyan row; `line 3` to `line 12` on the screen; the grid's last row on the display's bottom edge.";

const ROWS_ABOVE_FADE_DESC: &str = "The partial row faded: a grid of 48 by 10 cells on a display of 389x167 pixels, with smooth scrolling on and `partial-row = fade`, which leaves 7 spare lines above the grid. Thirteen numbered lines put three in the scrollback, the third, line 2, on a cyan background. In unifont. Correct: the bottom of line 2's cyan row in the spare lines across the grid's width, its own color on the line next to the grid and fading evenly into the border's color toward the display's top edge, whose line is the border's color; the border's color beside it; `line 3` to `line 12` on the screen; the grid's last row on the display's bottom edge.";

const CENTRED_BARS_DESC: &str = "The grid centred with smooth scrolling off, the default: a grid of 48 by 10 cells on a display of 389x167 pixels, which leaves 5 spare pixel columns and 7 spare lines. Thirteen numbered lines put three in the scrollback, the third, line 2, on a cyan background. In unifont. Correct: bars in the border's color on all four sides, 2 pixel columns on the left and 3 on the right, 3 pixel lines above the grid and 4 below it; no trace of line 2's cyan row; `line 3` to `line 12` on the screen.";

/// A line of cedillas and hooks, which goes into the scrollback, above a
/// line of capitals with accents, which the screen's top row shows.
const ROWS_ABOVE_INK: &[u8] = "çç ƒ çç ç\r\nÀÉÎẤỘ ÀÉ\r\nrow two\r\nrow three".as_bytes();

const ROWS_ABOVE_INK_DESC: &str = "Ink across the screen's top edge: a grid of 20 by 3 cells in the ink test font at 16 pixels, on a display of 240x72 pixels, with smooth scrolling on, which leaves spare lines above the grid. The first line, cedillas and the hooked f, has scrolled into the scrollback, so it is the row above the screen; the screen's top row holds capitals whose accents rise above the row. Correct: the spare lines show the bottom of the line of cedillas, with the tips of the top row's accents reaching up into it; the cedillas reach down into the top row's cells, crossing the accented capitals there; `row two` and `row three` below; the grid's last row on the display's bottom edge.";

/// A double-height pair whose top line has scrolled into the scrollback,
/// so the screen's top row shows the pair's bottom line.
const ROWS_ABOVE_DHL: &[u8] = b"\x1b#3Tall AaGg\r\n\x1b#4Tall AaGg\r\nline 2\r\nline 3";

const ROWS_ABOVE_DHL_DESC: &str = "A double-height pair split at the screen's top edge: a grid of 24 by 3 cells on a display of 197x55 pixels, with smooth scrolling on and 7 spare lines above the grid. The pair's top line (ESC # 3) has scrolled into the scrollback, and its bottom line (ESC # 4) is the screen's top row, both reading Tall AaGg. In unifont. Correct: the spare lines show the last 7 pixel lines of the pair's top half, the middle of each doubled letter, which join without a gap or a step to the bottom half on the top row; `line 2` and `line 3` below at the normal size; the grid's last row on the display's bottom edge.";

/// A light theme set by OSC 10 and 11, for a 1-bit display: default
/// text, a red word, colored and reversed cells, decorations and sprites
/// (vtium/vtium#135).
const LIGHT: &[u8] = concat!(
    "\x1b]10;rgb:20/20/20\x1b\\\x1b]11;rgb:f0/f0/f0\x1b\\",
    "default text on a light background\r\n",
    "\x1b[31mred\x1b[0m \x1b[44mon blue\x1b[0m \x1b[7mreversed\x1b[0m\r\n",
    "\x1b[4munder\x1b[0m \x1b[9mstruck\x1b[0m \x1b[4:3mcurly\x1b[0m \x1b[4:4mdots\x1b[0m\r\n",
    "\x1b[47mon grey\x1b[0m \x1b[40mon black\x1b[0m \x1b[30;107mblack on white\x1b[0m\r\n",
    "\u{2591}\u{2592}\u{2593}\u{2588} \u{2500}\u{2500}\u{252c}\u{2500}\u{2500} \u{2502}ok\u{2502}",
)
.as_bytes();

/// A shell session beneath the on-screen display (ADR-1401 D5,
/// vtium/vtium#169).
const OSD_SHELL: &[u8] = concat!(
    "desk login: pi\r\n",
    "Password:\r\n",
    "pi@desk:~$ ls\r\n",
    "\x1b[1;34mbin\x1b[0m  notes.txt  \x1b[1;32mrun.sh\x1b[0m\r\n",
    "pi@desk:~$ ",
)
.as_bytes();

/// The same shell session on a light terminal, OSC 11's white behind
/// OSC 10's dark grey, for the light color scheme (ADR-1401 D5).
const OSD_SHELL_LIGHT: &[u8] = concat!(
    "\x1b]10;rgb:1f/29/33\x1b\\\x1b]11;rgb:ff/ff/ff\x1b\\",
    "desk login: pi\r\n",
    "Password:\r\n",
    "pi@desk:~$ ls\r\n",
    "\x1b[1;34mbin\x1b[0m  notes.txt  \x1b[1;32mrun.sh\x1b[0m\r\n",
    "pi@desk:~$ ",
)
.as_bytes();

/// A longer shell session for the overlay screens at their two display
/// sizes, so text shows beneath the tallest box and below it.
const OVERLAY_SHELL: &[u8] = concat!(
    "desk login: pi\r\n",
    "Password:\r\n",
    "Last login: Fri Oct 30 21:14:02 on tty2\r\n",
    "pi@desk:~$ ls\r\n",
    "\x1b[1;34mbin\x1b[0m  notes.txt  \x1b[1;32mrun.sh\x1b[0m\r\n",
    "pi@desk:~$ cat notes.txt\r\n",
    "buy milk\r\n",
    "call the plumber about the kitchen tap\r\n",
    "\x1b[31mback up the laptop\x1b[0m before friday\r\n",
    "pi@desk:~$ uname -sr\r\n",
    "Linux 7.2.11-arch1-1\r\n",
    "pi@desk:~$ ",
)
.as_bytes();

/// The overlay screens' two displays (ADR-1401 D5, D7): the operator's
/// small panel, 800x480 in unifont's 8x16 cells, 100 by 30; and a large
/// display in the 24x54 cell of the operator's 7680x2160 one, as its top
/// band where the bars are: 3840x540, 160 by 10 cells, which keeps a large
/// golden small. Each glyph is unifont's tripled on its cell's bottom rows,
/// as vtium-config places a bitmap font in a larger cell.
const fn small(name: &'static str, desc: &'static str, overlay: Overlay) -> Case {
    Case {
        screen: Screen {
            overlay: Some(overlay),
            ..Screen::new(name, desc, OVERLAY_SHELL, 100, 30)
        },
    }
}

const fn large(name: &'static str, desc: &'static str, overlay: Overlay) -> Case {
    Case {
        screen: Screen {
            font: FontKind::Frit {
                builtin: "unifont",
                width: 24,
                height: 54,
            },
            overlay: Some(overlay),
            ..Screen::new(name, desc, OVERLAY_SHELL, 160, 10)
        },
    }
}

/// The screen the display guard lights for a notice alone (ADR-1401 D7,
/// D9): no session behind it and no cursor, so the terminal draws nothing
/// beneath the notice.
const BLANK: &[u8] = b"\x1b[?25l";

/// The notice `words` alone on the blank screen of the small display,
/// 800x480 as 100 by 30 cells.
const fn alone_small(name: &'static str, desc: &'static str, alone: Alone) -> Case {
    Case {
        screen: Screen {
            alone: Some(alone),
            ..Screen::new(name, desc, BLANK, 100, 30)
        },
    }
}

/// The notice `words` alone on the blank screen of the large display's
/// top band, 3840x540 as 160 by 10 cells of 24x54.
const fn alone_large(name: &'static str, desc: &'static str, alone: Alone) -> Case {
    Case {
        screen: Screen {
            font: FontKind::Frit {
                builtin: "unifont",
                width: 24,
                height: 54,
            },
            alone: Some(alone),
            ..Screen::new(name, desc, BLANK, 160, 10)
        },
    }
}

/// One of the example configuration's other color schemes (ADR-1401 D5)
/// on `overlay`, over the shell session `bytes` in unifont, 100 by 8
/// cells: the width of the operator's small panel and the top of it,
/// where the bars are.
const fn scheme(
    name: &'static str,
    desc: &'static str,
    bytes: &'static [u8],
    overlay: Overlay,
    scheme: &'static Scheme,
) -> Case {
    Case {
        screen: Screen {
            overlay: Some(Overlay {
                scheme: Some(scheme),
                ..overlay
            }),
            ..Screen::new(name, desc, bytes, 100, 8)
        },
    }
}

/// An overlay of `notices` alone.
const fn shown(notices: &'static [Words]) -> Overlay {
    Overlay {
        line: None,
        notices,
        mark: None,
        scheme: None,
    }
}

const OSD_FULL: Overlay = Overlay {
    line: Some(notices::osd_active),
    notices: &[],
    mark: None,
    scheme: None,
};

const OSD_FULL_OTHER: Overlay = Overlay {
    line: Some(notices::osd_other),
    ..OSD_FULL
};

const OSD_MINIMAL: Overlay = Overlay {
    line: None,
    notices: &[],
    mark: Some(Mark::Focus),
    scheme: None,
};

const OSD_MINIMAL_OTHER: Overlay = Overlay {
    mark: Some(Mark::NoFocus),
    ..OSD_MINIMAL
};

const OSD_FULL_NOTICE: Overlay = Overlay {
    notices: &[notices::no_keyboard],
    ..OSD_FULL
};

const OSD_MINIMAL_NOTICE: Overlay = Overlay {
    notices: &[notices::no_keyboard],
    ..OSD_MINIMAL
};

/// The four notices a head shows at most, those `NOTICES_MAX` names.
const FOUR: &[Words] = &[
    notices::head_file_one_error,
    notices::no_keyboard,
    notices::anti_lockout,
    notices::rescue,
];

const NO_KEYBOARD_DESC: &str = "vtium's notice that the start found no keyboard (ADR-1401 D8), over a shell session. Correct: the notice on one line, saying no keyboard was found and to plug one in, in a pale red box with a dark red edge across the top, the width of the display, its text dark, its first letter half a cell in from the edge; the session's first row hidden behind the box; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const ANTI_LOCKOUT_DESC: &str = "vtium's notice that the anti-lockout guard sent every keyboard to the head desk (ADR-1401 D9), over a shell session. Correct: the notice saying no keyboard was reaching a screen that is on, so every keyboard now types into desk, then that a keyboard is sent elsewhere by changing its rule in /etc/vtium/vtium.conf and restarting vtium or rebooting, wrapped at a space where it is wider than the box, in the notices' pale red box with a dark red edge across the top, the width of the display, its text dark; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const RESCUE_DESC: &str = "vtium's notice that the rescue key moved the keyboard at /dev/input/event3 while desk is the active head (ADR-1401 D9), over a shell session. Correct: the notice naming the keyboard's device and saying it types into the active screen, desk, until the next boot, then that a rule in /etc/vtium/vtium.conf keeps it there after that, in the notices' pale red box with a dark red edge across the top, the width of the display, its text dark, wrapped at a space onto a second line where it is wider than the box; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const RESCUE_NO_HEAD_DESC: &str = "vtium's notice that the rescue key moved the keyboard at /dev/input/event3 while no head is active (ADR-1401 D9), over a shell session. Correct: the notice naming the keyboard's device, saying it types into the active screen until the next boot and that no screen is active now, then to press Ctrl+Super+↑ to choose one, in the notices' pale red box with a dark red edge across the top, wrapped at a space onto a second line where it is wider than the box; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const ONESHOT_DESC: &str = "vtium's notice that the head's session ended under `oneshot` and will not start again (vtium/vtium#156), over the session's last screen. Correct: the notice saying the session has ended and will not start again, then to press Ctrl+Super+↑ to switch to another screen, in the notices' pale red box with a dark red edge across the top, the width of the display, its text dark, wrapped at a space where it is wider than the box; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const NO_CONSOLE_OPENED_DESC: &str = "vtium's notice that a console the open chord opened did not open, because its login could not start (ADR-1401 D5), a notice of a problem that shows at every level of `osd` but `silent`, over a shell session. Correct: the notice `Console not opened: login could not start.` on one line, in the notices' pale red box with a dark red edge across the top, the width of the display, its text dark, its first letter half a cell in from the edge; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const HEAD_FILE_DESC: &str = "vtium's notice of partly broken sections of vtium.conf (ADR-1401 D7, ADR-1403 D3): its rule on line 4 names the head `desc`, which the file does not declare, so that rule alone is dropped. Correct: two lines in the notices' pale red box with a dark red edge across the top, the console line `config partly invalid, running what's valid`, naming no error, since the log keeps the errors, then its next step, `Run vtium check-config /etc/vtium/vtium.conf to see why.`; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const HEAD_FILE_TWO_DESC: &str = "vtium's notice of broken sections of vtium.conf under the open policy (ADR-1401 D7, ADR-1403 D3): a key the head section does not take on line 3 drops the head, and with it every rule naming it, so nothing usable survives and the shipped rules run. Correct: two lines in the notices' pale red box with a dark red edge across the top, the console line `invalid config skipped, using builtin`, naming no error, then its next step, `Run vtium check-config /etc/vtium/vtium.conf to see why.`; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const PANIC_DESC: &str = "vtium's panic screen (ADR-1401 D7): the sections of a closed vtium.conf have four errors and no head survives them, so vtium runs nothing and shows this on the boot display for as long as it runs, with no session behind it. Correct: one pale red box with a dark red edge across the top of an otherwise empty screen, holding, each on a line of its own and wrapped at a space where it is wider than the box, `vtium: config invalid, policy closed: input off`; that the errors in /etc/vtium/vtium.conf leave no head that can run; the file's first three errors, on lines 4, 5 and 7, each starting with the file and its line; `More errors: 1`; and last, that nothing on this console takes input and to run vtium check-config /etc/vtium/vtium.conf over ssh or from other boot media for the full report; and below the box, the screen's background and nothing else.";

const PANIC_SMALL_DESC: &str = "vtium's panic screen (ADR-1401 D7) on minspec's 320x240 display floor, in unifont as 40 by 15 cells, too small for the whole report. Correct: the box keeps the report's first two lines, `vtium: config invalid, policy closed: input off` and that the errors in /etc/vtium/vtium.conf leave no head that can run, and its last, that nothing on this console takes input and to run vtium check-config /etc/vtium/vtium.conf over ssh or from other boot media for the full report, each wrapped at a space; between them, the file's first error, on line 4, then `More errors: 3`, which counts the two errors the screen has no room for and the one past the three it lists, so no error goes uncounted and no line is cut; below the box, the screen's background and nothing else.";

const PANIC_800X480_DESC: &str = "vtium's panic screen (ADR-1401 D7) in a build without image support, on 800x480 as 100 by 30 cells of unifont's 8x16: the sections of a closed vtium.conf have four errors and no head survives them, so vtium runs nothing and shows this on the boot display for as long as it runs, with no session behind it. Correct: one pale red box with a dark red edge across the top of an otherwise empty screen; in its top left, the maintainer's drawing of a panicked Tux in a monitor, 32 columns by 20 rows of 7-bit ASCII in the box's dark text color; two empty columns, then, each on a line of its own and wrapped at a space in the remaining 64 columns, `vtium.conf has errors and counts as closed: all input is off.`; that the errors in /etc/vtium/vtium.conf leave no head that can run; the file's first three errors, on lines 4, 5 and 7, each starting with the file and its line; `More errors: 1`; and last, that this console takes no input and to run vtium check-config /etc/vtium/vtium.conf over ssh or from other boot media for the full report; the box as tall as the drawing; below the box, the screen's background and nothing else.";

const PANIC_80X25_DESC: &str = "vtium's panic screen (ADR-1401 D7) in a build without image support, on an 80x25 screen of unifont's 8x16 cells, 640x400: the panic-800x480 screen's report, three errors listed and `More errors: 1`, with the maintainer's drawing of a panicked Tux in a monitor beside it. Correct: one pale red box with a dark red edge across the top of an otherwise empty screen; in its top left, the drawing in 7-bit ASCII, 32 columns by 20 rows, in the box's dark text color: sparks `\\|/` and `-o-` at the top corners, the monitor with Tux inside it, eyes `o_O` and an open mouth, arms raised, and a keyboard below; two empty columns, then the report's text, left-aligned in the remaining 44 columns from the box's first row, every line whole, each wrapped at a space; the box as tall as the taller of the drawing and the text; below the box, the screen's background and nothing else.";

const PANIC_40X25_DESC: &str = "vtium's panic screen (ADR-1401 D7) in a build without image support, on a 40x25 screen of unifont's 8x16 cells, 320x400, for a closed vtium.conf with one error. Correct: one pale red box with a dark red edge across the top; at its top, centered, the small drawing, 21 columns by 10 rows of 7-bit ASCII: the monitor cropped from the full drawing, Tux inside it with eyes `o_O`, no sparks and no keyboard; an empty row; then the report from the box's left: `vtium.conf has errors and counts as closed: all input is off.`, that no display head can run because of the errors in /etc/vtium/vtium.conf, the file's one error on line 4, and the next step naming vtium check-config, every line whole, each wrapped at a space; below the box, the screen's background and nothing else.";

const PANIC_IMAGES_80X25_DESC: &str = "vtium's panic screen (ADR-1401 D7) in a build with image support, on the panic-640x400 screen: the maintainer's 80x80 sprite of a panicked Tux in a monitor in place of the drawing in text, each of its pixels a sharp 3x3 square, 240x240, in its six colors: black, white, gray, beak orange, mouth dark red and tongue pink. Correct: the sprite's black square at the box's top left, inside the edge and the inset; its 30 by 15 cells, then two empty columns, then the report's text, every line whole, in the remaining 46 columns; the box as tall as the taller of the text and the sprite; below the box, the screen's background and nothing else.";

const PANIC_IMAGES_40X25_DESC: &str = "vtium's panic screen (ADR-1401 D7) in a build with image support, on the panic-one-320x400 screen: in place of the small drawing, the sprite cropped to its monitor, x 15 to 64 and y 6 to 49 of the sprite, 50×44 pixels, as the small drawing is the monitor cropped from the full one. The crop is the monitor's white bezel and its screen, with Tux inside, and the black background in the four corners outside the rounded bezel. It shows no arm, spark, stand or keyboard. Correct: the crop with each of its pixels a sharp 3×3 square, 150×132, centered across the box at its top in the 19 by 9 cells it takes; an empty row; then the report with its one error, every line whole; below the box, the screen's background and nothing else.";

const ALONE_PARTLY_DESC: &str = "vtium's notice of partly broken sections of vtium.conf, alone on the boot display (ADR-1401 D7, D9, ADR-1403 D3): under the closed policy the heads that survive have no display lit, so the display guard lights the boot display for the start's notice alone, with no session behind it, until a head lights. Correct: one pale red box with a dark red edge across the top of an otherwise empty screen, holding `config partly invalid, running what's valid` and, on the next line, `Run vtium check-config /etc/vtium/vtium.conf to see why.`; below the box, the screen's background and nothing else.";

const ALONE_STOPPED_DESC: &str = "vtium's notice that a crash loop stopped every head under the closed policy, alone on the boot display (ADR-1401 D1): a session kept ending as soon as it started, so vtium hung every session up and holds its VT with this notice for as long as it runs, with no session behind it. Correct: one pale red box with a dark red edge across the top of an otherwise empty screen, holding the notice that a session kept ending as soon as it started, so vtium stopped every screen and nothing here takes input, then to fix the login command in /etc/vtium/vtium.conf and restart vtium or reboot, wrapped at a space where it is wider than the box; below the box, the screen's background and nothing else.";

const OSD_FULL_DESC: &str = "vtium's on-screen display under `osd = full` on the active head, alone (ADR-1401 D5, vtium/vtium#169). Correct: a dark box with a grey edge across the top, the width of the display, holding `● desk · console 2 of 3` in light text, its first letter half a cell in from the edge, the filled dot meaning desk is the active head; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const OSD_FULL_OTHER_DESC: &str = "vtium's on-screen display under `osd = full` on a head that is not the active one (ADR-1401 D5, vtium/vtium#169). Correct: a dark box with a grey edge across the top, the width of the display, holding `○ side · console 1 of 1` in light text, the hollow dot meaning side is not the active head; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const OSD_MINIMAL_DESC: &str = "vtium's on-screen display under `osd = minimal`, the default, on the active head (ADR-1401 D5, vtium/vtium#169). Correct: the session as the terminal drew it, and a filled circle in the top-right cell, light on the on-screen display's dark grey; every other cell untouched.";

const OSD_MINIMAL_OTHER_DESC: &str = "vtium's on-screen display under `osd = minimal` on a head that is not the active one (ADR-1401 D5, vtium/vtium#169). Correct: the session as the terminal drew it, and a hollow circle in the top-right cell, light on the on-screen display's dark grey; every other cell untouched.";

const OSD_FULL_NOTICE_DESC: &str = "vtium's on-screen display under `osd = full` sharing its box with the notice that no keyboard was found (ADR-1401 D5, D7). Correct: one box across the top in the notices' colors, pale red with a dark red edge and dark text, since a notice is in it: `● desk · console 2 of 3` on its first line and the notice on the line beneath; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const OSD_MINIMAL_NOTICE_DESC: &str = "vtium's on-screen display under `osd = minimal`, the default, with the notice that no keyboard was found, as a head shows them at the start (ADR-1401 D5, D7). Correct: the notice in the notices' pale red box with a dark red edge across the top, and the filled circle drawn over the top-right cell, at the box's top right, the notice's line ending before that cell; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const NOTICES_FOUR_DESC: &str = "Four notices at once, the most a head shows (ADR-1401 D7): one error in vtium.conf's sections, no keyboard found, the anti-lockout guard and the rescue key, oldest first. Correct: one pale red box with a dark red edge across the top holding the four, the two lines of the error's notice first, its console line and its next step, each notice starting on a line of its own and wrapping at a space where it is wider than the box; the box as tall as the lines it holds; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const PICTURES_KITTY_DESC: &str = "Kitty pictures over unifont text and colored cells (ADR-1100 D4, D5; ADR-1303 D2): across the top, one at its own size, then pictures shrunk by 1.5, 2.5, 4 and 8, grown by 2 and 3, and one shrunk across and grown down; below them a picture below the backgrounds, a picture below the text, two half transparent pictures above it, and a half transparent picture over an opaque one. Correct: each picture fills its cells' box, filtered smoothly with no lost lines; the picture below the backgrounds shows only through cells of the default background; text draws over the picture below the text; the half transparent pictures let the text and cells beneath show through.";

const PICTURES_RIGHT_DESC: &str = "The kitty picture screen on a display turned a quarter right, 5 pixels wider and 3 taller than its grid, so its margins are odd (ADR-1303 D3). Correct: the same screen turned, every picture turned with its cells and placed on the same cells.";

const PICTURES_SELECTION_DESC: &str = "The kitty picture screen with a selection from the fourth cell of the fifth row to the twenty-first of the tenth (ADR-1100 D4): the selection tints the cells and the pictures over them at SELECTION_TINT. Correct: the selected cells and the parts of pictures over them half tinted with the selection's color, the rest as the kitty screen.";

const PICTURES_SIXEL_DESC: &str = "Sixel pictures made in a 10x20 cell and drawn in unifont's 8x16 (ADR-1100 D8): two shrunk by 1.25, one 40x40 and one 70x36, and a small one 10x18. Correct: each sixel's tiles of eight colors and its black diagonals, shrunk smoothly into the cells the picture covers.";

const PICTURES_BUDGET_DESC: &str = "A 160x64 display, whose pictures' bound is two screens of it, 81,920 bytes (ADR-1100 D5, ADR-1303 D2): a 200x200 picture drawn in 8 by 2 cells, whose own pixels pass the bound and whose drawn copy fits, and one drawn over 40 by 12 cells, far past the display, whose copy passes it too, scaled for each frame. Correct: both pictures drawn smoothly as the CPU path keeps or scales them, the second cut at the display's edge.";

const PICTURES_TILED_DESC: &str = "Three pictures wider and taller than 64 pixels, which the GPU path holds in textures of at most 64 a side for this screen (ADR-1303 D2): one grown by about 2, one shrunk by 1.5 and one shrunk by 4 below the text. Correct: each picture whole and smooth, with no seam where its tiles meet on the GPU path.";

/// A row of text that pictures cover, 47 characters long.
macro_rules! text_row {
    () => {
        "sixels over text, text over sixels, sixels over\r\n"
    };
}

/// The text below one layer's picture in `img-bands` and `kitty-bands`,
/// on the row `$row` from 1: a word, blue cells, a word, green cells and
/// a word.
macro_rules! band_text {
    ($row:literal) => {
        concat!(
            "\x1b[",
            $row,
            ";16HText \x1b[44m    \x1b[0m over \x1b[42m  \x1b[0m pic"
        )
    };
}

/// Each layer's name, and the text its picture covers.
const BANDS: &[u8] = concat!(
    "lowest band",
    band_text!(2),
    "\x1b[4;1Hmiddle band",
    band_text!(5),
    "\x1b[7;1Htop band",
    band_text!(8),
)
.as_bytes();

/// Five rows of text under `img-sixel`'s sixels.
const SIXEL_ROWS: &[u8] = concat!(
    text_row!(),
    text_row!(),
    text_row!(),
    text_row!(),
    text_row!()
)
.as_bytes();

/// Eight rows of text under `img-moves`'s pictures.
const MOVES_ROWS: &[u8] = concat!(
    text_row!(),
    text_row!(),
    text_row!(),
    text_row!(),
    text_row!(),
    text_row!(),
    text_row!(),
    text_row!(),
)
.as_bytes();

/// Six rows of text under `img-ed2`'s pictures.
const ED2_ROWS: &[u8] = concat!(
    text_row!(),
    text_row!(),
    text_row!(),
    text_row!(),
    text_row!(),
    text_row!(),
)
.as_bytes();

/// `img-scale`'s labels, on the eighth row under each picture.
const SCALE_LABELS: &[u8] =
    b"\x1b[8;2H1:1\x1b[8;8Hfit 10x5\x1b[8;20Hshrunk 12x2\x1b[8;34H5x8 cells";

/// The ten rows `img-region` scrolls.
const REGION_ROWS: &[u8] =
    b"row 0\r\nrow 1\r\nrow 2\r\nrow 3\r\nrow 4\r\nrow 5\r\nrow 6\r\nrow 7\r\nrow 8\r\nrow 9";

/// The banner screens' scroll region, the last two rows, with the cursor
/// on the last.
const BANNER_REGION: &[u8] = b"\x1b[9;10r\x1b[10;1H";

/// The text `kitty-text`'s disc covers, and the screen's title.
const KITTY_TEXT_ROWS: &[u8] = b"kitty pictures under and over text\x1b[3;26Hfirst row, around it\x1b[4;26Hmiddle row, erased\x1b[5;26Hlast row, around it";

/// The text under `sixel-vte`'s second sixel.
const SIXEL_VTE_TEXT: &[u8] = concat!(
    "sixel strings through the vte\r\n",
    "\r\n",
    "                    text text text text\r\n",
    "                    text text text text\r\n",
)
.as_bytes();

/// `sixel-vte`'s sixels, written by hand as a program sends them: four
/// bands of red, green, blue and white bars, 40x24, with `TEXT` written
/// across their second row; and orange stripes 5 pixels wide with clear
/// gaps between them, 30x24, which leave their unset pixels clear.
const SIXEL_VTE: &[u8] = concat!(
    "\x1b[3;2H\x1bPq\"1;1;40;24",
    "#1;2;100;0;0#2;2;0;100;0#3;2;0;0;100#4;2;100;100;100",
    "#1!10~#2!10~#3!10~#4!10~-",
    "#1!10~#2!10~#3!10~#4!10~-",
    "#1!10~#2!10~#3!10~#4!10~-",
    "#1!10~#2!10~#3!10~#4!10~",
    "\x1b\\",
    "\x1b[4;4HTEXT",
    "\x1b[3;21H\x1bP0;1q\"1;1;30;24#5;2;100;50;0",
    "#5!5~!5?!5~!5?!5~!5?-",
    "#5!5~!5?!5~!5?!5~!5?-",
    "#5!5~!5?!5~!5?!5~!5?-",
    "#5!5~!5?!5~!5?!5~!5?",
    "\x1b\\",
)
.as_bytes();

/// Feeds `sixel-vte`'s sixels.
fn sixel_vte(f: &mut Feed) -> Result<(), String> {
    f.bytes(SIXEL_VTE)
}

const IMG_BANDS_DESC: &str = "One picture in each layer a kitty picture can draw in (ADR-1100 D4), its left half opaque and its right half at half alpha, each over a row of text in DejaVu Sans Mono at 16 pixels with blue and green cells: below the cell backgrounds at the top, below the text in the middle, above the text at the bottom. Each image is sent first and then put at its cell by a command of its own. Correct: in the lowest band the picture shows only through cells on the default background, so the blue and green cells stay solid, and the text draws over it; in the middle band the picture covers the backgrounds, the blue cells hidden under its opaque half and the green ones tinted under its clear half, and the text draws over it; in the top band the opaque half hides the text and the clear half shows it dimmed.";
const KITTY_BANDS_DESC: &str = "The img-bands screen with each picture sent and placed by one kitty command at the cursor, which DECSC and DECRC keep where it was, in chunks of 4096 base64 characters. Correct: the same as img-bands, pixel for pixel.";
const IMG_SIXEL_DESC: &str = "Three sixels over five rows of text in DejaVu Sans Mono at 16 pixels: a gradient 3 pixels narrower and 5 shorter than 10 by 3 cells, a disc whose corners are clear, and a gradient that `TEXT` is written over afterwards. Correct: the left picture hides the text under it, its right and bottom edges ending inside their cells, where the text past them shows; the disc hides the text inside it and the text shows around it; the right picture has a hole where `TEXT` was written over it, and the word draws there as plain text on the background, since a character written into a cell cuts a sixel there (ADR-1100 D3).";
const SIXEL_VTE_DESC: &str = "Two sixel strings written by hand, as a program sends them, over text in DejaVu Sans Mono at 16 pixels: at the left, red, green, blue and white bars 10 pixels wide and 24 tall, with `TEXT` written across their second row; at the right, orange stripes 5 pixels wide with clear gaps between them, over two rows of text, a string that asks for its unset pixels to stay clear. Correct: at the left the four bars side by side, `TEXT` on the background with no picture behind it, and the bars' lower 8 pixel rows left only in the two cells the word does not reach; at the right the stripes, with the text under them showing through the gaps.";
const IMG_SCALE_DESC: &str = "Kitty pictures at their own size and scaled, above `1:1`, `fit 10x5`, `shrunk 12x2` and `5x8 cells` in DejaVu Sans Mono at 16 pixels: a 40x20 gradient at its own size; the same image put again fitted to 10 by 5 cells; 480x160 stripes a pixel wide fitted to 12 by 2 cells; and a 20x16 gradient made while the terminal told programs a cell of 5x8 pixels, at its own size there, 4 by 2 of those cells. Correct: the gradients smooth with no steps; the fitted one 90x45, keeping its shape, centred in its box of 90x80; the stripes shrunk to an even olive 96x32, centred in their 108x32 box, with no moire; the last picture drawn over 4 by 2 of the font's 9x16 cells, 36x32.";
const IMG_REGION_DESC: &str = "A scroll of two lines in a region from the third row to the eighth, over `row 0` to `row 9` in DejaVu Sans Mono at 16 pixels, with three pictures on the screen: a sixel inside the region from its top row, a kitty picture of 6 by 2 cells inside it, and a kitty picture of 6 by 4 cells that starts above it. Correct: the rows read `row 0`, `row 1`, `row 4` to `row 7`, two empty rows, `row 8` and `row 9`; the sixel lost the rows that left the region and its lower half sits in the third and fourth rows; the small kitty picture moved up two rows and its top row, pushed past the region's top, is cut, so only its lower half shows, in the third row; the tall kitty picture, which crosses the region's edge, stays where it was (ADR-1100 D3).";
const IMG_ROTATED_DESC: &str = "A display turned a quarter right, 24 by 6 cells of DejaVu Sans Mono at 16 pixels: a line of text, and one half-transparent picture placed twice, at its own size above the text and fitted to 6 by 3 cells below it. Correct: the text reads from top to bottom and the pictures turn with it, each in its own cells, the opaque half of each toward the top of the image; the text under the first picture hidden by its opaque half and dimmed under its clear half, and drawn over the second.";
const IMG_MOVES_DESC: &str = "Four frames into a double-buffered display over eight rows of text in DejaVu Sans Mono at 16 pixels. Before the first frame, two kitty pictures and a sixel disc; before the third, the first kitty placement moved by a put with the same placement id, the second picture's image sent again, which removes its placement, the sixel's two rows erased from its first column to the end, and a new picture placed below the text. Both buffers must then hold what a fresh draw of the last screen draws. Correct: the moved picture at its new place and no trace of its old one, where the text shows whole; no trace of the removed picture at the right, where the text shows whole; the sixel gone with the text of its rows from its first column; the new picture under the text of its rows.";
const IMG_BANNER_BG_DESC: &str = "A picture the size of the screen sent again as the same image before each of three frames, which removes the last one's placement, and put at the top left below the cell backgrounds; after it, a banner line of blue and green cells that scrolls in the bottom two rows, in DejaVu Sans Mono at 16 pixels. Both buffers must then hold what a fresh draw of the last screen draws. Correct: the last frame's picture alone, `banner 1` and `banner 2` in the bottom rows, their blue and green cells solid over the picture.";
const IMG_BANNER_TEXT_DESC: &str = "The img-banner-bg screen with the picture below the text and over the cell backgrounds. Correct: the last frame's picture under every cell, the banner's blue and green cells hidden under it, and only the banner's letters drawn over it.";
const IMG_ED2_DESC: &str = "A sixel and a kitty disc below the text over six rows of text, shown for two frames; then ED 2 and `cleared`, in DejaVu Sans Mono at 16 pixels. Both buffers must then hold what a fresh draw of the last screen draws. Correct: only the word `cleared`, with no pixel of either picture left, since ED 2 removes every placement on the screen (ADR-1100 D8).";
const KITTY_TEXT_DESC: &str = "Text and kitty pictures in DejaVu Sans Mono at 16 pixels. At the left, an opaque gradient sent as RGB below the text, placed with the cursor moving past it, so the `<after` that follows starts on its last row just past its right edge; then `TEXT`, white on red, and `on it` written over its middle row. At the right, a disc above three rows of text, the middle row then erased from the twentieth column by EL. Correct: the gradient whole under the white `TEXT`, with no red showing, since the picture covers the cell backgrounds; the disc whole, since only ED 2 removes a kitty picture; the words of the first and last rows showing only outside the disc, and nothing left of the middle row's.";
const KITTY_BANNER_BG_DESC: &str = "The img-banner-bg screen with each frame's picture sent and placed by one kitty command at the top left, as RGBA, RGB and RGBA in turn, each replacing the last image. Correct: the same as img-banner-bg, pixel for pixel.";
const KITTY_BANNER_TEXT_DESC: &str = "The img-banner-text screen with each frame's picture sent and placed by one kitty command at the top left, as RGBA, RGB and RGBA in turn, each replacing the last image. Correct: the same as img-banner-text, pixel for pixel.";

/// A picture screen: vtium's golden, drawn by vtium.
/// A screen of `cols` by `rows` in the test frit of outline fonts
/// (ADR-1503 D9), with its color emoji font.
const fn outline(
    name: &'static str,
    desc: &'static str,
    bytes: &'static [u8],
    cols: usize,
    rows: usize,
) -> Screen {
    Screen {
        font: FontKind::Outline {
            color: true,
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
const SPACED_30: Spacing = Spacing {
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
            color: true,
            spacing: Some(spacing),
        },
        ..outline(name, desc, bytes, cols, rows)
    }
}

const fn picture(screen: Screen) -> Case {
    Case { screen }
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
const AT_16_AND_32: [Take; 2] = [Take::at(16), Take::at(32)];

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
const fn ink(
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
const fn one_bit(name: &'static str, screen: Screen) -> Screen {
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
const INK_CASES: [[Case; 4]; 9] = [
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
const AT_16: [Take; 1] = [Take::at(16)];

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
const BIDI_CASES: [Case; 16] = bidi_cases([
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
        font: FontKind::Builtin,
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

/// The pointer's tip on its screens: the corner where the sixth and
/// seventh columns meet the first and second rows.
const POINTER_TIP: (u32, u32) = (48, 16);

/// A screen of 12 by 3 cells in unifont that sets the pointer's shape to
/// `$shape` with OSC 22, then writes a dark row, a light row in reverse
/// video and a dark row, and draws the pointer at [`POINTER_TIP`], as a
/// display without a cursor plane draws it.
macro_rules! pointer_shape {
    ($name:literal, $desc:expr, $shape:literal) => {
        Case {
            screen: Screen {
                arrow: Some(POINTER_TIP),
                ..Screen::new(
                    $name,
                    $desc,
                    concat!(
                        "\x1b]22;",
                        $shape,
                        "\x1b\\abcdefghijkl\r\n\x1b[7mABCDEFGHIJKL\x1b[m\r\n012345678901"
                    )
                    .as_bytes(),
                    12,
                    3,
                )
            },
        }
    };
}

const POINTER_DEFAULT_DESC: &str = "The default shape, OSC 22 default, on a screen of 12 by 3 cells at 8×16 pixels: abcdefghijkl, ABCDEFGHIJKL in reverse video on a light background, and 012345678901. Correct: the arrow, 11×16 pixels, white with a black outline, pointing up and left with its tip at pixel 48,16, over the light second row.";

const POINTER_TEXT_DESC: &str = "The text shape, OSC 22 text. See pointer-default for the screen. Correct: an I-beam 7×16 pixels, a white stem one pixel wide with a bar five pixels wide and two tall across each end, outlined in black, its centre on pixel 48,16, so its top half lies over the dark first row and its bottom half over the light second row.";

const POINTER_HAND_DESC: &str = "The pointer shape, OSC 22 pointer, the hand over a link. See pointer-default for the screen. Correct: a white hand 13×16 pixels with a black outline, its index finger raised with its tip at pixel 48,16, the palm and the three folded fingers below and to the right, and the thumb at the left, over the light row.";

const POINTER_CROSSHAIR_DESC: &str = "The crosshair shape, OSC 22 crosshair. See pointer-default for the screen. Correct: a white cross 16×16 pixels, each arm one pixel wide inside a black outline, its centre on pixel 48,16, half over the dark first row and half over the light second row.";

const POINTER_WAIT_DESC: &str = "The wait shape, OSC 22 wait, an hourglass. See pointer-default for the screen. Correct: a white hourglass 12×16 pixels with a black outline and a bar across its top and its bottom, its waist on pixel 48,16, its top half over the dark first row and its bottom half over the light second row.";

const POINTER_PROGRESS_DESC: &str = "The progress shape, OSC 22 progress. See pointer-default for the screen. Correct: the arrow with a small white hourglass at its lower right, 16×16 pixels together, outlined in black, the arrow's tip at pixel 48,16, over the light second row.";

const POINTER_NOT_ALLOWED_DESC: &str = "The not-allowed shape, OSC 22 not-allowed. See pointer-default for the screen. Correct: a white ring 16×16 pixels with a black outline and a white slash from its upper left to its lower right, its centre on pixel 48,16, half over the dark first row and half over the light second row.";

const POINTER_MOVE_DESC: &str = "The move shape, OSC 22 move. See pointer-default for the screen. Correct: a white cross of four arrows 16×16 pixels, each arrowhead pointing outwards, outlined in black, its centre on pixel 48,16, half over the dark first row and half over the light second row.";

const POINTER_EW_DESC: &str = "The ew-resize shape, OSC 22 ew-resize. See pointer-default for the screen. Correct: a white double arrow pointing left and right, 16 pixels wide and 8 tall, outlined in black, its centre on pixel 48,16, across the boundary of the first two rows.";

const POINTER_NS_DESC: &str = "The ns-resize shape, OSC 22 ns-resize. See pointer-default for the screen. Correct: a white double arrow pointing up and down, 9 pixels wide and 16 tall, outlined in black, its centre on pixel 48,16, its upper head over the dark first row and its lower head over the light second row.";

const POINTER_CHANGE_DESC: &str = "A change of shape between frames: the program sets wait, two frames are drawn, then it sets pointer and two more frames are drawn into the same two buffers. See pointer-default for the screen. Correct: the same picture as pointer-pointer, the hand with its tip at pixel 48,16, with no part of the hourglass left. Tier 2 also checks that both buffers and a fresh draw end equal.";

/// The `pointer_shape!` screen `$name` with its pointer drawn from
/// `$file`, the pointer file whose checked pictures the renderer holds, as
/// the console's renderer holds them once the font helper answers.
macro_rules! pointer_file_shape {
    ($name:literal, $desc:expr, $shape:literal, $file:expr) => {
        Case {
            screen: Screen {
                pointer_file: Some($file),
                ..pointer_shape!($name, $desc, $shape).screen
            },
        }
    };
}

const POINTER_FILE_DEFAULT_DESC: &str = "The default shape from vtium's own pointer file, crates/vtium/install/pointers.svg, which vtium installs as /usr/share/vtium/pointers.svg. The font helper's SVG code draws each of the file's ten shapes for cells 16 pixels tall, each picture is checked as the console checks the helper's answer, and the renderer draws the default one. See pointer-default for the screen. Correct: the arrow, 11×16 pixels, white with a black outline, pointing up and left, its hotspot on its top left pixel and so its tip on pixel 48,16, over the light second row. It is the picture of pointer-default within a pixel at each edge: the file's outline is thinner in places and its tip starts a pixel further up and left, since the file's outline scales smoothly where the compiled-in outline grows by whole pixels.";
const POINTER_FILE_TEXT_DESC: &str = "The text shape from vtium's pointer file. See pointer-file-default for how the file is drawn and pointer-default for the screen. Correct: an I-beam 8×16 pixels, a white stem with a bar across each end, outlined in black, its centre on pixel 48,16, so its top half lies over the dark first row and its bottom half over the light second row. It is the picture of pointer-text within a pixel at each edge of the outline.";
const POINTER_FILE_HAND_DESC: &str = "The pointer shape from vtium's pointer file, the hand over a link. See pointer-file-default for how the file is drawn and pointer-default for the screen. Correct: a white hand 12×16 pixels with a black outline, its index finger raised with its tip at pixel 48,16, the palm and the three folded fingers below and to the right, and the thumb at the left, over the light row. It is the picture of pointer-pointer within a pixel at each edge: the file's hand is one pixel narrower, and its fingertip starts a pixel higher.";
const POINTER_FILE_CROSSHAIR_DESC: &str = "The crosshair shape from vtium's pointer file. See pointer-file-default for how the file is drawn and pointer-default for the screen. Correct: a white cross 16×16 pixels, each arm one pixel wide inside a black outline, its centre on pixel 48,16, half over the dark first row and half over the light second row, pixel for pixel the picture of pointer-crosshair.";
const POINTER_FILE_WAIT_DESC: &str = "The wait shape from vtium's pointer file, an hourglass. See pointer-file-default for how the file is drawn and pointer-default for the screen. Correct: a white hourglass 12×16 pixels with a black outline and a bar across its top and its bottom, its waist on pixel 48,16, its top half over the dark first row and its bottom half over the light second row. It is the picture of pointer-wait within a pixel at each edge of the outline.";
const POINTER_FILE_PROGRESS_DESC: &str = "The progress shape from vtium's pointer file. See pointer-file-default for how the file is drawn and pointer-default for the screen. Correct: the arrow with a small white hourglass at its lower right, 16×16 pixels together, outlined in black, the arrow's tip at pixel 48,16, over the light second row. It is the picture of pointer-progress within a pixel at each edge: the file's arrow starts a pixel further up and left, and the outline of its small hourglass differs by a pixel in places.";
const POINTER_FILE_NOT_ALLOWED_DESC: &str = "The not-allowed shape from vtium's pointer file. See pointer-file-default for how the file is drawn and pointer-default for the screen. Correct: a white ring 16×16 pixels with a black outline and a white slash from its upper left to its lower right, its centre on pixel 48,16, half over the dark first row and half over the light second row. It is the picture of pointer-not-allowed within a pixel at each edge of the outline.";
const POINTER_FILE_MOVE_DESC: &str = "The move shape from vtium's pointer file. See pointer-file-default for how the file is drawn and pointer-default for the screen. Correct: a white cross of four arrows 16×16 pixels, each arrowhead pointing outwards, outlined in black, its centre on pixel 48,16, half over the dark first row and half over the light second row. It is the picture of pointer-move within a pixel at each edge of the outline.";
const POINTER_FILE_EW_DESC: &str = "The ew-resize shape from vtium's pointer file. See pointer-file-default for how the file is drawn and pointer-default for the screen. Correct: a white double arrow pointing left and right, 16 pixels wide and 8 tall, outlined in black, its centre on pixel 48,16, across the boundary of the first two rows. It is the picture of pointer-ew-resize within a pixel at each edge of the outline.";
const POINTER_FILE_NS_DESC: &str = "The ns-resize shape from vtium's pointer file. See pointer-file-default for how the file is drawn and pointer-default for the screen. Correct: a white double arrow pointing up and down, 9 pixels wide and 16 tall, outlined in black, its centre on pixel 48,16, its upper head over the dark first row and its lower head over the light second row. It is the picture of pointer-ns-resize within a pixel at each edge of the outline.";
const POINTER_FILE_ADWAITA_DESC: &str = "The default shape from a cursor theme: Adwaita 51.0's default cursor file, which tier 2 fetches by its pinned URL and SHA-256. The font helper's Xcursor code reads the file at nominal size 24, as pointer-size=24 asks, the picture is checked as the console checks the helper's answer, and the renderer draws it at its own size, never scaled. See pointer-default for the screen. Correct: Adwaita's arrow, 24×24 pixels, black with a white outline, pointing up and left, with a soft grey shadow below and to the right of it. Its hotspot, the picture's pixel 3,1, lies on pixel 48,16, so the arrow's white tip starts just below that pixel, over the light second row. The half-transparent shadow blends over the text and the rows it covers.";
const POINTER_FILE_TURNED_DESC: &str = "The default shape from vtium's pointer file, as pointer-file-default draws it, on a display turned right, 48×96 pixels. The text reads from top to bottom, with the first row along the right edge. Correct: the arrow of pointer-file-default turned a quarter turn clockwise with the screen, white with a black outline, its tip on display pixel 31,48, where the grid's pixel 48,16 lands. The arrow's body lies below and to the left of its tip, over the light middle column.";

/// The screen the color filters' cases draw, 40 by 6 cells in unifont: a
/// line of text, the sixteen ANSI background colors, a line of colored
/// words, a gradient from green to red over a mid blue, a gray ramp from
/// black to white, and a prompt, with the pointer over the colored words.
const COLORS: &[u8] = concat!(
    "vtlook color filters\r\n",
    "\x1b[40m  \x1b[41m  \x1b[42m  \x1b[43m  \x1b[44m  \x1b[45m  \x1b[46m  \x1b[47m  \x1b[100m  \x1b[101m  \x1b[102m  \x1b[103m  \x1b[104m  \x1b[105m  \x1b[106m  \x1b[107m  \x1b[0m\r\n",
    "\x1b[31mred \x1b[32mgreen \x1b[33myellow \x1b[34mblue \x1b[35mmagenta \x1b[36mcyan \x1b[1;37mwhite\x1b[0m\r\n",
    "\x1b[48;2;0;255;128m \x1b[48;2;7;248;128m \x1b[48;2;13;242;128m \x1b[48;2;20;235;128m \x1b[48;2;26;229;128m \x1b[48;2;33;222;128m \x1b[48;2;39;216;128m \x1b[48;2;46;209;128m \x1b[48;2;52;203;128m \x1b[48;2;59;196;128m \x1b[48;2;65;190;128m \x1b[48;2;72;183;128m \x1b[48;2;78;177;128m \x1b[48;2;85;170;128m \x1b[48;2;92;163;128m \x1b[48;2;98;157;128m \x1b[48;2;105;150;128m \x1b[48;2;111;144;128m \x1b[48;2;118;137;128m \x1b[48;2;124;131;128m \x1b[48;2;131;124;128m \x1b[48;2;137;118;128m \x1b[48;2;144;111;128m \x1b[48;2;150;105;128m \x1b[48;2;157;98;128m \x1b[48;2;163;92;128m \x1b[48;2;170;85;128m \x1b[48;2;177;78;128m \x1b[48;2;183;72;128m \x1b[48;2;190;65;128m \x1b[48;2;196;59;128m \x1b[48;2;203;52;128m \x1b[48;2;209;46;128m \x1b[48;2;216;39;128m \x1b[48;2;222;33;128m \x1b[48;2;229;26;128m \x1b[48;2;235;20;128m \x1b[48;2;242;13;128m \x1b[48;2;248;7;128m \x1b[48;2;255;0;128m \x1b[0m\r\n",
    "\x1b[48;2;0;0;0m \x1b[48;2;7;7;7m \x1b[48;2;13;13;13m \x1b[48;2;20;20;20m \x1b[48;2;26;26;26m \x1b[48;2;33;33;33m \x1b[48;2;39;39;39m \x1b[48;2;46;46;46m \x1b[48;2;52;52;52m \x1b[48;2;59;59;59m \x1b[48;2;65;65;65m \x1b[48;2;72;72;72m \x1b[48;2;78;78;78m \x1b[48;2;85;85;85m \x1b[48;2;92;92;92m \x1b[48;2;98;98;98m \x1b[48;2;105;105;105m \x1b[48;2;111;111;111m \x1b[48;2;118;118;118m \x1b[48;2;124;124;124m \x1b[48;2;131;131;131m \x1b[48;2;137;137;137m \x1b[48;2;144;144;144m \x1b[48;2;150;150;150m \x1b[48;2;157;157;157m \x1b[48;2;163;163;163m \x1b[48;2;170;170;170m \x1b[48;2;177;177;177m \x1b[48;2;183;183;183m \x1b[48;2;190;190;190m \x1b[48;2;196;196;196m \x1b[48;2;203;203;203m \x1b[48;2;209;209;209m \x1b[48;2;216;216;216m \x1b[48;2;222;222;222m \x1b[48;2;229;229;229m \x1b[48;2;235;235;235m \x1b[48;2;242;242;242m \x1b[48;2;248;248;248m \x1b[48;2;255;255;255m \x1b[0m\r\n",
    "pi@desk:~$ ",
)
.as_bytes();

/// Where the color filters' cases draw the pointer: over the colored
/// words of the third row.
const COLORS_TIP: (u32, u32) = (52, 40);

/// The amber look of docs/looks.md: tint toward 255,176,0 at full
/// amount, then a contrast of 1.15.
const AMBER: &[(&str, &[Given])] = &[
    (
        "tint",
        &[Given::Color([255, 176, 0]), Given::Number(Fixed::of(1, 0))],
    ),
    (
        "contrast",
        &[
            Given::Number(Fixed::of(1, 1500)),
            Given::Number(Fixed::of(0, 0)),
        ],
    ),
];

/// Deuteranopia simulated at full amount.
const DEUTERANOPIA: &[(&str, &[Given])] = &[(
    "color-blind",
    &[
        Given::Choice("deuteranopia"),
        Given::Choice("simulate"),
        Given::Number(Fixed::of(1, 0)),
    ],
)];

/// The amber look with a brightness floor of 0.15 on its tint, so dark
/// colors such as blue stay visible.
const AMBER_FLOOR: &[(&str, &[Given])] = &[
    (
        "tint",
        &[
            Given::Color([255, 176, 0]),
            Given::Number(Fixed::of(1, 0)),
            Given::Number(Fixed::of(0, 1500)),
        ],
    ),
    (
        "contrast",
        &[
            Given::Number(Fixed::of(1, 1500)),
            Given::Number(Fixed::of(0, 0)),
        ],
    ),
];

/// The green preset: a tint toward 51,255,102 at full amount.
const GREEN: &[(&str, &[Given])] = &[(
    "tint",
    &[
        Given::Color([51, 255, 102]),
        Given::Number(Fixed::of(1, 0)),
        Given::Number(Fixed::of(0, 0)),
    ],
)];

/// The white preset: a tint toward 230,235,255 at full amount.
const WHITE: &[(&str, &[Given])] = &[(
    "tint",
    &[
        Given::Color([230, 235, 255]),
        Given::Number(Fixed::of(1, 0)),
        Given::Number(Fixed::of(0, 0)),
    ],
)];

/// A cube filter reading tier 2's sepia table, a 3D table of 9 a side.
const SEPIA: &[(&str, &[Given])] = &[("cube", &[])];

const LOOK_AMBER_DESC: &str = "A vtlook's color filters on the CPU path (ADR-1304 D2): tint toward amber, 255,176,0, at full amount, then a contrast of 1.15, merged into one color table that every pixel is looked up in. The screen is 40 by 6 cells: a title, the sixteen ANSI background colors, colored words, a gradient from green at the left to red at the right over a mid blue, a gray ramp from black to white and a prompt, with vtium's pointer over the word green. Correct: every pixel is a shade of amber or black, with no other hue anywhere: the text, each color block, both gradients and the pointer, whose outline stays black. Each shade follows its color's lightness, so the gray ramp runs evenly from black to a bright amber, the blue block and the word blue are nearly black, yellow and white are the brightest, and the green-to-red gradient darkens from left to right because green is lighter than red.";

const LOOK_DEUTERANOPIA_DESC: &str = "A vtlook's color filters on the CPU path (ADR-1304 D2): color-blind simulating deuteranopia at full amount, through Machado, Oliveira and Fernandes's matrix in linear light. The screen is look-amber's, with vtium's pointer over the word green. Correct: red and green no longer stand apart. Red, green and yellow, as blocks and as words, become olive and golden yellows, blue stays a strong blue, magenta becomes a mid blue and cyan a pale blue gray. The gradient runs from a pale khaki at the left through a blue gray to a gray olive at the right. Every gray of the gray ramp, the white text, the black background and the white pointer with its black outline stay as they are.";

const LOOK_AMBER_FLOOR_DESC: &str = "A vtlook's color filters on the CPU path (ADR-1304 D2, D21): look-amber's tint and contrast, with the tint's brightness floor at 0.15. The screen is look-amber's, with vtium's pointer over the word green. Correct: as look-amber, every pixel is a shade of amber or black, with no other hue, and the shades keep look-amber's order. Every color above black is lighter than in look-amber, most of all the dark ones: the blue block and the word blue are a dim but plainly visible amber where look-amber shows them nearly black, and the darkest steps of the gray ramp lift off black. The black background, the black outline of the pointer and the first step of the gray ramp stay black, and white and yellow stay about as bright as in look-amber.";

const LOOK_GREEN_DESC: &str = "A vtlook's color filters on the CPU path (ADR-1304 D2): the green preset, a tint toward 51,255,102 at full amount, as a green phosphor monitor. The screen is look-amber's, with vtium's pointer over the word green. Correct: every pixel is a shade of one green or black, with no other hue anywhere. Each shade follows its color's lightness as in look-amber, so the gray ramp runs evenly from black to a bright green, the blue block and the word blue are nearly black, yellow and white are the brightest, and the green-to-red gradient darkens from left to right.";

const LOOK_CUBE_SEPIA_DESC: &str = "A vtlook's cube filter on the CPU path (ADR-1304 D2, D9): tools/tier2/cubes/sepia.cube, a 3D table of 9 a side holding the classic sepia matrix, read by the console's .cube reader and sampled into the 33-a-side color table. The screen is look-amber's, with vtium's pointer over the word green. Correct: every pixel is a warm brown, a cream or black, with no blue, green or purple hue anywhere. Each color becomes the sepia of its own mix: white becomes a pale cream, 255,255,239, and black stays black. Red and green, as blocks and as words, become mid browns and tans, yellow a pale cream, blue a dark brown close to black, magenta a mid brown and cyan a light tan. The gray ramp runs from black through browns to a pale cream at its light end, where it reaches full brightness before its last step. The green-to-red gradient runs from a lighter tan at the left to a darker brown at the right, and the pointer keeps its black outline around a cream fill.";

const LOOK_WHITE_DESC: &str = "A vtlook's color filters on the CPU path (ADR-1304 D2): the white preset, a tint toward 230,235,255 at full amount, as a paper-white monochrome monitor. The screen is look-amber's, with vtium's pointer over the word green. Correct: every pixel is a gray with a faint cool cast, or black, with no other hue anywhere. Each gray follows its color's lightness as in look-amber, so the gray ramp runs evenly from black to a slightly blue white, the blue block and the word blue are nearly black, yellow and white are the brightest, and the green-to-red gradient darkens from left to right.";

/// The screen each color scheme's case draws, 40 by 12 cells in unifont:
/// the sixteen colors as labelled swatches, normal, bold and dim text,
/// the six colors and their bright twins as words, a prompt, a listing as
/// `ls --color` colors it, a diff as `git diff` colors it, and a last
/// prompt where the cursor waits.
const SCHEME: &[u8] = concat!(
    " 0\x1b[40m  \x1b[0m  1\x1b[41m  \x1b[0m  2\x1b[42m  \x1b[0m  3\x1b[43m  \x1b[0m  4\x1b[44m  \x1b[0m  5\x1b[45m  \x1b[0m  6\x1b[46m  \x1b[0m  7\x1b[47m  \x1b[0m \r\n",
    " 8\x1b[100m  \x1b[0m  9\x1b[101m  \x1b[0m 10\x1b[102m  \x1b[0m 11\x1b[103m  \x1b[0m 12\x1b[104m  \x1b[0m 13\x1b[105m  \x1b[0m 14\x1b[106m  \x1b[0m 15\x1b[107m  \x1b[0m \r\n",
    "Normal text, \x1b[1mbold text\x1b[0m, \x1b[2mdim text\x1b[0m\r\n",
    "\x1b[31mred \x1b[32mgreen \x1b[33myellow \x1b[34mblue \x1b[35mmagenta \x1b[36mcyan \x1b[37mwhite\x1b[0m\r\n",
    "\x1b[91mred \x1b[92mgreen \x1b[93myellow \x1b[94mblue \x1b[95mmagenta \x1b[96mcyan \x1b[97mwhite\x1b[0m\r\n",
    "\x1b[1;32mpi@desk\x1b[0m:\x1b[1;34m~/src\x1b[0m$ ls --color\r\n",
    "\x1b[1;34mdocs\x1b[0m  \x1b[1;32mrun.sh\x1b[0m  \x1b[1;36mlib\x1b[0m  README  \x1b[1;31ma.tgz\x1b[0m  \x1b[1;35ma.png\x1b[0m\r\n",
    "\x1b[1;32mpi@desk\x1b[0m:\x1b[1;34m~/src\x1b[0m$ git diff \x1b[90m# one line\x1b[0m\r\n",
    "\x1b[36m@@ -4,2 +4,2 @@\x1b[0m int main(void)\r\n",
    "\x1b[31m-    puts(\"goodbye\");\x1b[0m\r\n",
    "\x1b[32m+    puts(\"hello, world\");\x1b[0m\r\n",
    "\x1b[1;32mpi@desk\x1b[0m:\x1b[1;34m~/src\x1b[0m$ make",
)
.as_bytes();

/// What a color scheme's case shows and what correct looks like:
/// `$scheme` names the scheme, and `$correct` says what correct looks
/// like, which depends on whether the file sets the cursor's and the
/// selection's colors.
macro_rules! scheme_desc {
    ($scheme:literal, $correct:expr) => {
        concat!(
            $scheme,
            ", read from its file in crates/vtium/install/palettes by vtium-settings's palette reader and given to the terminal as a head gives a look's palette (ADR-1205 D10). The screen is 40 by 12 cells in unifont: the sixteen colors as swatches, each labelled with its number in the foreground; normal, bold and dim text; the words red to white in colors 1 to 7, then in 9 to 15; a prompt in bold green and bold blue; a listing as ls --color colors it; a diff as git diff colors it, its command followed by a comment in color 8; and a prompt with a steady block cursor after the word make. The diff's added line is selected. ",
            $correct,
        )
    };
}

/// The correct words of a scheme whose file sets the cursor's color and
/// the selection's colors.
macro_rules! scheme_set {
    () => {
        "Correct: the background and the text are the file's background and foreground; each swatch and each colored word is the file's color of that number; bold text is the foreground drawn bold and dim text a fainter foreground; the cursor is a block in the file's cursor color; and the selected line is drawn in the file's selection foreground on its selection background. The maintainer judges by eye whether every word reads well on the background."
    };
}

/// The correct words of a scheme whose file sets neither the cursor's
/// color nor the selection's.
macro_rules! scheme_inverted {
    () => {
        "The file sets no cursor color and no selection colors. Correct: the background and the text are the file's background and foreground; each swatch and each colored word is the file's color of that number; bold text is the foreground drawn bold and dim text a fainter foreground; the cursor draws the cell under it inverted, a block in the foreground; and the selected line draws inverted, each letter in the background's color on a block of its own color. The maintainer judges by eye whether every word reads well on the background."
    };
}

const PALETTE_KILN_DESC: &str = scheme_desc!(
    "Kiln, vtium's own color scheme: a warm near-black background, saturated glaze colors, a warm light foreground and an ember-orange cursor",
    scheme_set!()
);
const PALETTE_SUNNY_DESC: &str = scheme_desc!(
    "Sunny, vtium's own color scheme: black text on a white background, deep colors that read on white, a light gray color 7, a vermilion cursor and a pale blue selection",
    scheme_set!()
);
const PALETTE_INK_DESC: &str = scheme_desc!(
    "Ink, vtium's own color scheme for a display of three inks: black text on white, colors 1, 3 and 5 and their bright colors in pure red, colors 2, 4, 6 and 8 and their bright colors in black, colors 7 and 15 white, a red cursor and a red selection with white text",
    scheme_set!()
);
const PALETTE_DRACULA_DESC: &str = scheme_desc!("Dracula, a dark color scheme", scheme_set!());
const PALETTE_CATPPUCCIN_LATTE_DESC: &str = scheme_desc!(
    "Catppuccin Latte, the light flavor of Catppuccin",
    scheme_set!()
);
const PALETTE_CATPPUCCIN_FRAPPE_DESC: &str = scheme_desc!(
    "Catppuccin Frappé, the lightest of Catppuccin's three dark flavors",
    scheme_set!()
);
const PALETTE_CATPPUCCIN_MACCHIATO_DESC: &str = scheme_desc!(
    "Catppuccin Macchiato, the middle one of Catppuccin's three dark flavors",
    scheme_set!()
);
const PALETTE_CATPPUCCIN_MOCHA_DESC: &str = scheme_desc!(
    "Catppuccin Mocha, the darkest of Catppuccin's flavors",
    scheme_set!()
);
const PALETTE_TOKYO_NIGHT_DESC: &str =
    scheme_desc!("Tokyo Night, a dark blue color scheme", scheme_set!());
const PALETTE_TOKYO_NIGHT_STORM_DESC: &str = scheme_desc!(
    "Tokyo Night Storm, Tokyo Night on a lighter slate background",
    scheme_set!()
);
const PALETTE_TOKYO_NIGHT_MOON_DESC: &str = scheme_desc!(
    "Tokyo Night Moon, Tokyo Night's softer dark variant",
    scheme_set!()
);
const PALETTE_TOKYO_NIGHT_DAY_DESC: &str = scheme_desc!(
    "Tokyo Night Day, Tokyo Night's light variant, with dark blue text",
    scheme_set!()
);
const PALETTE_GRUVBOX_DARK_DESC: &str = scheme_desc!(
    "Gruvbox dark, a warm retro color scheme on a dark background",
    scheme_inverted!()
);
const PALETTE_GRUVBOX_LIGHT_DESC: &str = scheme_desc!(
    "Gruvbox light, a warm retro color scheme on a light background",
    scheme_inverted!()
);

/// A case drawing [`SCHEME`] in the color scheme whose file's bytes are
/// `file`, with the cursor shown and the diff's added line selected.
const fn color_scheme(name: &'static str, desc: &'static str, file: &'static [u8]) -> Case {
    Case {
        screen: Screen {
            palette: Some(file),
            selection: Some(((0, 10), (25, 10))),
            tail: b"\x1b[2 q\x1b[?25h",
            phase: crate::draw::Phase {
                cursor_on: true,
                blink_hidden: false,
                rapid_hidden: false,
            },
            ..Screen::new(name, desc, SCHEME, 40, 12)
        },
    }
}

const LOOK_DEUTERANOPIA_CORRECT_DESC: &str = "The deuteranopia preset, crates/vtium/install/looks/deuteranopia.vtlook, read by vtium-settings's vtlook reader and built into one color table (ADR-1304 D2, D8): color-blind correcting for deuteranopia at full amount. In linear light, the filter works out the difference between each color and how a viewer with deuteranopia sees it, through Machado, Oliveira and Fernandes's matrix, and adds that lost difference to green and blue. The screen is look-amber's, with vtium's pointer over the word green. Correct: the reds gain blue, so red turns a rose pink and bright red a pink; green and bright green stay pure greens, a little darker; yellow stays yellow; blue turns a brighter blue, magenta a lilac and cyan a teal green. The gradient runs from a pure green at the left through a neutral gray to a pink at the right, so its two ends differ in blue as well as in red and green. Every gray of the gray ramp, the white text, the black background and the white pointer with its black outline stay exactly as they are, since a gray loses nothing to deuteranopia.";

/// Every case, in the order the report lists them: the screens below,
/// then the ink screens, then the right-to-left screens.
pub const CASES: &[Case] =
    &join::<{ BASE.len() + 4 * INK_CASES.len() + BIDI_CASES.len() }>(BASE, &INK_CASES, &BIDI_CASES);

/// `base` followed by each of `ink`'s cases, then `rest`, `N` in all.
const fn join<const N: usize>(base: &[Case], ink: &[[Case; 4]], rest: &[Case]) -> [Case; N] {
    assert!(
        N == base.len() + 4 * ink.len() + rest.len(),
        "every case once"
    );
    let mut all = [base[0]; N];
    let mut i = 0;
    while i < base.len() {
        all[i] = base[i];
        i += 1;
    }
    let mut k = 0;
    while k < ink.len() {
        let mut j = 0;
        while j < 4 {
            all[base.len() + 4 * k + j] = ink[k][j];
            j += 1;
        }
        k += 1;
    }
    let mut r = 0;
    while r < rest.len() {
        all[base.len() + 4 * ink.len() + r] = rest[r];
        r += 1;
    }
    all
}

/// The screens before the ink screens, part by part.
const BASE_PARTS: &[&[Case]] = &[
    GRID_CASES,
    TEXT_CASES,
    POINTER_CASES,
    MORE_TEXT_CASES,
    SMALL_CASES,
    OVERLAY_CASES,
    PICTURE_CASES,
    OUTLINE_CASES,
    OUTLINE_PICTURE_CASES,
    FONT_SET_CASES,
    LINE_CASES,
    MERGED_CASES,
    LOGIN_CASES,
    LOOK_CASES,
];

/// The screens before the ink screens.
const BASE: &[Case] = &concat::<{ total(BASE_PARTS) }>(BASE_PARTS);

/// How many cases `parts` hold in all.
const fn total(parts: &[&[Case]]) -> usize {
    let mut n = 0;
    let mut p = 0;
    while p < parts.len() {
        n += parts[p].len();
        p += 1;
    }
    n
}

/// Each of `parts`' cases in order, `N` in all.
const fn concat<const N: usize>(parts: &[&[Case]]) -> [Case; N] {
    let mut all = [parts[0][0]; N];
    let mut i = 0;
    let mut p = 0;
    while p < parts.len() {
        let mut j = 0;
        while j < parts[p].len() {
            all[i] = parts[p][j];
            i += 1;
            j += 1;
        }
        p += 1;
    }
    assert!(i == N, "every case once");
    all
}

/// The block screens, and the screens of the grid on its display: its
/// edges, turned four ways, scrolling between frames, and the rows above
/// the screen in the spare lines.
const GRID_CASES: &[Case] = &[
    Case {
        screen: Screen {
            font: FontKind::Sprites {
                width: 9,
                height: 16,
            },
            ..Screen::new("blocks", BLOCKS_DESC, BLOCKS, 48, 10)
        },
    },
    // DejaVu Sans Mono at 22 pixels, its line height and 6 pixel rows more
    Case {
        screen: Screen {
            font: FontKind::Sprites {
                width: 12,
                height: 28,
            },
            ..Screen::new("blocks-spaced", BLOCKS_DESC, BLOCKS, 48, 10)
        },
    },
    edges("edges", Orientation::Normal),
    edges("edges-right", Orientation::Right),
    edges("edges-upside-down", Orientation::UpsideDown),
    edges("edges-left", Orientation::Left),
    scrolls("scroll-unifont", Orientation::Normal),
    scrolls("scroll-unifont-right", Orientation::Right),
    // ADR-1310 D10: the rows of history above the screen in the spare lines,
    // with smooth scrolling on
    Case {
        screen: Screen {
            scrollback: 100,
            placement: SMOOTH,
            display: Some((48 * 8 + 5, 10 * 16 + 7)),
            ..Screen::new(
                "rows-above-alt",
                ROWS_ABOVE_ALT_DESC,
                ROWS_ABOVE_ALT,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            scrollback: 100,
            placement: SMOOTH,
            overlay: Some(shown(&[notices::no_keyboard])),
            overlay_ends: true,
            display: Some((48 * 8 + 5, 10 * 16 + 7)),
            ..Screen::new(
                "rows-above-notice",
                ROWS_ABOVE_NOTICE_DESC,
                ROWS_ABOVE_NOTICE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            scrollback: 100,
            placement: SMOOTH,
            display: Some((240, 72)),
            ..ink(
                "rows-above-ink",
                ROWS_ABOVE_INK_DESC,
                ROWS_ABOVE_INK,
                (20, 3),
                &AT_16,
            )
        },
    },
    Case {
        screen: Screen {
            scrollback: 100,
            placement: SMOOTH,
            display: Some((24 * 8 + 5, 3 * 16 + 7)),
            ..Screen::new("rows-above-dhl", ROWS_ABOVE_DHL_DESC, ROWS_ABOVE_DHL, 24, 3)
        },
    },
    // ADR-1310 D12: the partial row blanked and faded with smooth scrolling
    // on, and the grid centred with blank bars with smooth scrolling off
    Case {
        screen: Screen {
            scrollback: 100,
            placement: Placement::Bottom(PartialRow::Blank),
            display: Some((48 * 8 + 5, 10 * 16 + 7)),
            ..Screen::new(
                "rows-above-blank",
                ROWS_ABOVE_BLANK_DESC,
                ROWS_ABOVE_NOTICE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            scrollback: 100,
            placement: Placement::Bottom(PartialRow::Fade),
            display: Some((48 * 8 + 5, 10 * 16 + 7)),
            ..Screen::new(
                "rows-above-fade",
                ROWS_ABOVE_FADE_DESC,
                ROWS_ABOVE_NOTICE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            scrollback: 100,
            display: Some((48 * 8 + 5, 10 * 16 + 7)),
            ..Screen::new("centred-bars", CENTRED_BARS_DESC, ROWS_ABOVE_NOTICE, 48, 10)
        },
    },
];

/// The text screens in unifont that come before the pointer screens.
const TEXT_CASES: &[Case] = &[
    Case {
        screen: Screen::new(
            "erase-pen",
            "Five lines of text, then, under a pen of bold, underline, strike and a red \
             background: an erase from the middle of line 2 to its end, two cells inserted at \
             the start of line 3, an erase from the middle of line 5 to the end of the screen, \
             and a scroll down of one line. Correct: every erased, inserted and scrolled-in \
             cell plain red, with no underline or strike; the top row red, each line a row \
             lower, and line 3 two cells to the right.",
            ERASE,
            40,
            6,
        ),
    },
    Case {
        screen: Screen::new(
            "vs16-unifont",
            "A heart with VS16, with no selector and with VS15, and the VS16 heart \
             underlined, by the Unicode width method (mode 2027 set). Correct: the VS16 heart \
             takes two cells, the text heart centred in them and the b after it a column \
             further right; the other hearts one cell each.",
            VS16,
            32,
            5,
        ),
    },
    Case {
        screen: Screen {
            width_method: WidthMethod::Wcwidth,
            ..Screen::new(
                "vs16-wcwidth",
                "The vs16-unifont screen by wcwidth (grapheme-width=wcwidth, mode 2027 reset). \
                 Correct: every heart one cell, the VS16 one included, so each b sits right \
                 after its heart.",
                VS16,
                32,
                5,
            )
        },
    },
    Case {
        screen: Screen::new(
            "wide-deco-unifont",
            "Wide characters under each underline style and under strike, a decorated run \
             mixing narrow and wide, and a decorated wide character written at the last \
             column, which wraps to the start of the next row. Correct: \
             every decoration spans both cells of its wide character.",
            WIDE_DECO,
            48,
            10,
        ),
    },
    Case {
        screen: Screen {
            next: Some(
                b"\x1b[2;1Hline 2 CHANGED \x1b[4:3mcurly\x1b[0m\x1b[4;1H\x1b[9mnew struck\x1b[0m",
            ),
            ..Screen::new(
                "redraw-unifont",
                "Four frames into a double-buffered display: the second part rewrites line 2 \
                 and adds a struck line 4, and both buffers must then hold it and equal a \
                 fresh draw. Correct: line 2 reads 'line 2 CHANGED curly' with nothing left of \
                 the first part's text.",
                b"unchanged line\r\nline two, before\r\nline three stays\r\n",
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "ascii-unifont",
                "Printable ASCII in the regular face: a pangram in both cases, digits and punctuation, runs of narrow and wide letters, and a line of code. In unifont. Correct: every glyph whole and inside its own cell, with columns aligned down the screen.",
                ASCII,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "bold-unifont",
                "Bold beside regular, a bold pangram over two lines, and bold in red, green and blue, in unifont. Correct: the bold text drawn as unifont's glyphs widened by a pixel, at the same cell width; the colored words in their colors.",
                BOLD,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "palette-unifont",
                "The 16 ANSI background colors, the 16 foreground colors on letter pairs, a ramp through the 256-color palette, and a 24-bit gradient from red to green. In unifont. Correct: each block filled edge to edge in its own color, with no gaps between cells.",
                PALETTE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "inverse-unifont",
                "Reverse video (SGR 7): one word, a whole line, red on green swapped, and bold with reverse. In unifont. Correct: foreground and background exchanged, so the swapped word is green on red.",
                INVERSE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "cjk-unifont",
                "Double-width Japanese, Chinese and Korean, full-width Latin, narrow letters between wide characters, and wide text in bold and in reverse. In unifont. Correct: each wide character takes two cells and the narrow letters between them keep their own columns.",
                CJK,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "box-unifont",
                "Box drawing in light and double lines, shades and block elements, eighth blocks, and rounded, heavy and diagonal pieces. In unifont. Correct: lines join from cell to cell with no gaps, and blocks fill their cells.",
                BOX,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "underline-unifont",
                "Each underline style (single, double, curly, dotted, dashed) in the text color and in an SGR 58 color, over descenders; a red curl ended by SGR 59; underlines on a background, in reverse and in bold. In unifont. Correct: the five styles distinct, the colored ones in their SGR 58 color, and the line after SGR 59 in the text color.",
                UNDERLINE,
                48,
                10,
            )
        },
    },
];

/// The pointer screens: links under the pointer, the pointer's shapes
/// from vtium's own pictures and from a cursor file, and a link's
/// address and the link hints.
const POINTER_CASES: &[Case] = &[
    Case {
        screen: Screen {
            pointer: Some((5, 0)),
            ..Screen::new("link-hover-unifont", LINK_HOVER_DESC, LINK_HOVER, 40, 7)
        },
    },
    Case {
        screen: Screen {
            pointer: Some((5, 0)),
            depth: Depth::One,
            ..Screen::new(
                "link-hover-unifont-1bit",
                "link-hover-unifont on a 1-bit display. Correct: the hovered link's dashes lit like its text, unlit on the white and reversed pieces, where the text is unlit too.",
                LINK_HOVER,
                40,
                7,
            )
        },
    },
    pointer_shape!("pointer-default", POINTER_DEFAULT_DESC, "default"),
    pointer_shape!("pointer-text", POINTER_TEXT_DESC, "text"),
    pointer_shape!("pointer-pointer", POINTER_HAND_DESC, "pointer"),
    pointer_shape!("pointer-crosshair", POINTER_CROSSHAIR_DESC, "crosshair"),
    pointer_shape!("pointer-wait", POINTER_WAIT_DESC, "wait"),
    pointer_shape!("pointer-progress", POINTER_PROGRESS_DESC, "progress"),
    pointer_shape!(
        "pointer-not-allowed",
        POINTER_NOT_ALLOWED_DESC,
        "not-allowed"
    ),
    pointer_shape!("pointer-move", POINTER_MOVE_DESC, "move"),
    pointer_shape!("pointer-ew-resize", POINTER_EW_DESC, "ew-resize"),
    pointer_shape!("pointer-ns-resize", POINTER_NS_DESC, "ns-resize"),
    Case {
        screen: Screen {
            next: Some(b"\x1b]22;pointer\x1b\\"),
            ..pointer_shape!("pointer-change", POINTER_CHANGE_DESC, "wait").screen
        },
    },
    pointer_file_shape!(
        "pointer-file-default",
        POINTER_FILE_DEFAULT_DESC,
        "default",
        PointerFile::Shipped
    ),
    pointer_file_shape!(
        "pointer-file-text",
        POINTER_FILE_TEXT_DESC,
        "text",
        PointerFile::Shipped
    ),
    pointer_file_shape!(
        "pointer-file-pointer",
        POINTER_FILE_HAND_DESC,
        "pointer",
        PointerFile::Shipped
    ),
    pointer_file_shape!(
        "pointer-file-crosshair",
        POINTER_FILE_CROSSHAIR_DESC,
        "crosshair",
        PointerFile::Shipped
    ),
    pointer_file_shape!(
        "pointer-file-wait",
        POINTER_FILE_WAIT_DESC,
        "wait",
        PointerFile::Shipped
    ),
    pointer_file_shape!(
        "pointer-file-progress",
        POINTER_FILE_PROGRESS_DESC,
        "progress",
        PointerFile::Shipped
    ),
    pointer_file_shape!(
        "pointer-file-not-allowed",
        POINTER_FILE_NOT_ALLOWED_DESC,
        "not-allowed",
        PointerFile::Shipped
    ),
    pointer_file_shape!(
        "pointer-file-move",
        POINTER_FILE_MOVE_DESC,
        "move",
        PointerFile::Shipped
    ),
    pointer_file_shape!(
        "pointer-file-ew-resize",
        POINTER_FILE_EW_DESC,
        "ew-resize",
        PointerFile::Shipped
    ),
    pointer_file_shape!(
        "pointer-file-ns-resize",
        POINTER_FILE_NS_DESC,
        "ns-resize",
        PointerFile::Shipped
    ),
    pointer_file_shape!(
        "pointer-file-adwaita",
        POINTER_FILE_ADWAITA_DESC,
        "default",
        PointerFile::Adwaita
    ),
    Case {
        screen: Screen {
            orientation: Orientation::Right,
            ..pointer_file_shape!(
                "pointer-file-turned",
                POINTER_FILE_TURNED_DESC,
                "default",
                PointerFile::Shipped
            )
            .screen
        },
    },
    Case {
        screen: Screen {
            pointer: Some((5, 0)),
            ctrl: true,
            ..Screen::new(
                "link-overlay-unifont",
                LINK_OVERLAY_DESC,
                LINK_OVERLAY,
                40,
                6,
            )
        },
    },
    Case {
        screen: Screen {
            pointer: Some((5, 0)),
            ctrl: true,
            ..Screen::new(
                "link-overlay-reverse-unifont",
                LINK_OVERLAY_REVERSE_DESC,
                LINK_OVERLAY_REVERSE,
                40,
                6,
            )
        },
    },
    Case {
        screen: Screen {
            pointer: Some((6, 5)),
            ctrl: true,
            ..Screen::new(
                "link-overlay-cut-unifont",
                LINK_OVERLAY_CUT_DESC,
                LINK_OVERLAY_CUT,
                40,
                6,
            )
        },
    },
    Case {
        screen: Screen {
            link_hints: Some(LinkHints { typed: "" }),
            ..Screen::new("link-hints-unifont", LINK_HINTS_DESC, LINK_HINTS, 64, 6)
        },
    },
    Case {
        screen: Screen {
            link_hints: Some(LinkHints { typed: "" }),
            depth: Depth::One,
            ..Screen::new(
                "link-hints-unifont-1bit",
                "link-hints-unifont on a 1-bit display. Correct: each label lit behind an unlit letter, the dashes under the links lit like their text, and the bottom row's line lit behind unlit letters.",
                LINK_HINTS,
                64,
                6,
            )
        },
    },
    Case {
        screen: Screen {
            link_hints: Some(LinkHints { typed: "s" }),
            ..Screen::new(
                "link-hints-typed-unifont",
                LINK_HINTS_TYPED_DESC,
                LINK_HINTS_TYPED,
                64,
                6,
            )
        },
    },
];

/// The text screens in unifont that come after the pointer screens.
const MORE_TEXT_CASES: &[Case] = &[
    Case {
        screen: Screen {
            ..Screen::new(
                "strike-unifont",
                "Strike-through (SGR 9) alone, in color, on a background, with straight and curly underlines, in bold, in reverse, and over spaces. In unifont. Correct: a line through the middle of every struck cell, the spaces included.",
                STRIKE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "conceal-unifont",
                "Concealed text (SGR 8) alone, with an underline, a strike and an overline, on red, reversed, in bold italic, and revealed by SGR 28 after a password. In unifont. Correct: each concealed cell shows its background alone, red under `on red` and the light foreground under `reversed`, with no letter and no line; the text around them and `revealed` draw as usual.",
                CONCEAL,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            phase: crate::draw::Phase {
                cursor_on: false,
                blink_hidden: true,
                rapid_hidden: false,
            },
            ..Screen::new(
                "rapid-blink-shown-unifont",
                "Blinking text by SGR 5 beside rapidly blinking text by SGR 6, alone, on one word with both, red and underlined, reversed, wide, in bold, and ended by SGR 25, drawn with SGR 5's blink in its hidden phase and SGR 6's in its shown phase. In unifont. Correct: `slow` dimmed halfway to its background, as vtium draws blinking text in its hidden phase; every word that SGR 6 marks drawn as usual, `both` included, since a cell with SGR 6 blinks at SGR 6's phase; `steady` drawn as usual.",
                RAPID_BLINK,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            phase: crate::draw::Phase {
                cursor_on: false,
                blink_hidden: false,
                rapid_hidden: true,
            },
            ..Screen::new(
                "rapid-blink-hidden-unifont",
                "The rapid-blink-shown-unifont screen drawn with SGR 6's blink in its hidden phase and SGR 5's in its shown phase. In unifont. Correct: `slow` drawn as usual; `fast`, `both`, `red underlined fast`, `reversed fast`, the two wide characters and `bold fast` dimmed halfway to their backgrounds, the red underline kept in full, `reversed fast` dimmed toward its light background; `steady` and the plain words drawn as usual.",
                RAPID_BLINK,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "script-unifont",
                "Superscript (SGR 73) and subscript (SGR 74) beside normal text after SGR 75: in formulas, over descenders and accented capitals, on wide characters, in bold, italic, red and reverse, under an underline and a strike, and on line, block and shade characters. In unifont, a bitmap font. Correct: each superscript and subscript glyph is unifont's own glyph at two thirds of its width and height, centred across its cell, with every pixel fully lit or fully dark; a superscript's top on the cell's top row and a subscript's bottom on the cell's bottom row; each stroke one pixel wide, and in a few letters a gap one pixel high closed, as in the dot of i; bold widened by a pixel and italic slanted after the glyph is made small; a wide character's small glyph centred across its two cells; the line, the block and the shade drawn at the small size with edges on whole pixels; under a superscript, each underline style on the blank rows below the raised glyph, the single line on row 10, the double on rows 10 and 12 and the curl in rows 10 to 12, the strike-through across the raised glyph on row 5 and the overline on the cell's top row; under a subscript, each underline style on the cell's bottom rows as under a normal cell, the strike-through across the lowered glyph on row 10 and the overline on row 5, the lowered glyph's top; each line one row thick, every pixel fully lit; an underline across normal and script cells stepping at each edge between them; the cell's background whole; the normal text as usual (ADR-1202 D8).",
                SCRIPT,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            font: FontKind::UnifontAt(2),
            ..Screen::new(
                "script-unifont-2x",
                "The script-unifont screen in unifont drawn at twice its size, in 16x32 cells, as a high-DPI display draws it (ADR-1202 D3). Correct: each superscript and subscript glyph is unifont's own glyph at its own 8x16 size, every pixel of the font one pixel of the screen, never scaled, centred across its cell with 4 columns on each side; a superscript's top on the cell's top row and a subscript's bottom on the cell's bottom row, half the cell high; bold widened by one of the font's pixels and italic slanted by whole rows of them; a wide character's glyph unifont's own 16x16, centred across its two cells; the line, the block and the shade drawn at two thirds of the cell with edges on whole pixels; under a superscript, the underline from row 15, under the raised glyph, the strike-through on row 8 and the overline on the cell's top row; under a subscript, the underline on row 31, the strike-through on row 24 and the overline on row 16, the lowered glyph's top; each line one row thick, as unifont draws its lines at its own size; an underline across normal and script cells stepping at each edge between them; the normal text as usual (ADR-1202 D8).",
                SCRIPT,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            font: FontKind::UnifontAt(2),
            ..Screen::new(
                "underline-unifont-2x",
                "The underline-unifont screen in unifont drawn at twice its size, in 16x32 cells, as a high-DPI display draws it. Unifont's letters end on row 27 of each cell, and its single underline is two rows thick in rows 30 and 31. Correct: each double underline two lines one row thick, in rows 29 and 31, below the letters, so the bottom rows of the letters stay whole; the other styles as underline-unifont draws them, every pixel doubled.",
                UNDERLINE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            font: FontKind::UnifontAt(3),
            ..Screen::new(
                "script-unifont-3x",
                "The script-unifont screen in unifont drawn at three times its size, in 24x48 cells (ADR-1202 D3). Correct: each superscript and subscript glyph is unifont's own glyph at twice its size, each of the font's pixels a 2x2 block, never resampled, 16x32 and centred across its cell with 4 columns on each side, two thirds of the cell high; a superscript's top on the cell's top row and a subscript's bottom on the cell's bottom row; bold widened by one of the font's pixels, two screen pixels, and italic slanted by whole rows of the font's pixels; a wide character's glyph unifont's 16x16 at twice its size, centred across its two cells; the line, the block and the shade drawn at two thirds of the cell with edges on whole pixels; under a superscript, the underline from row 30, under the raised glyph, the strike-through on rows 16 and 17 and the overline on rows 0 and 1; under a subscript, the underline on rows 46 and 47, the strike-through on rows 32 and 33 and the overline on rows 16 and 17, the lowered glyph's top; each line two rows thick, as unifont draws its lines at twice its size; an underline across normal and script cells stepping at each edge between them; the normal text as usual (ADR-1202 D8).",
                SCRIPT,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            font: FontKind::ScriptSource {
                font: TestFont::Small8x16,
                small: TestFont::Small8x8,
            },
            ..Screen::new(
                "script-source",
                "Superscript (SGR 73) and subscript (SGR 74) beside normal text in the 8x16 PSF1 test font, from a frit whose script-source= line names the 8x8 PSF2 test font (ADR-1202 D3, D12): in formulas, over descenders, in bold, italic, red and reverse, and under an underline and a strike. The glyphs come from vtium-config's engine, as the helper answers the console's asks. Correct: each superscript and subscript glyph is the 8x8 test font's own glyph, unscaled, filling the top half of its cell for a superscript and the bottom half for a subscript, every pixel fully lit or fully dark; bold widened by a pixel and italic slanted by whole rows, as the 8x8 font draws them; the 8x8 font's own lines placed with its glyph: under a superscript, the underline from row 7, under the raised glyph, the strike-through on row 4 and the overline on the cell's top row; under a subscript, the underline on row 15, the strike-through on row 12 and the overline on row 8, the lowered glyph's top; each line one row thick; an underline across normal and script cells stepping at each edge between them; the normal text in the 8x16 font as usual (ADR-1202 D8).",
                SCRIPT_ASCII,
                48,
                8,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "overline-unifont",
                "Overline (SGR 53) alone, over descenders and accented capitals, in color, on a background, with an underline, with a strike, in bold, reversed, over spaces, and on two rows one above the other. In unifont. Correct: a line along the top row of every overlined cell, the spaces included, in the text color, drawn over the accents; the underline and strike beside it as usual.",
                OVERLINE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            decorations: DECO_CONF,
            ..Screen::new(
                "deco-config-unifont",
                "Underline and strike with the configured colors (underline-color=196, strike-color=#00c0ff), beside SGR 58 colors and colored text. In unifont. Correct: underlines and strikes without an SGR 58 color take the configured colors; an SGR 58 color still applies.",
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
            ..Screen::new(
                "deco-force-unifont",
                "The deco-config screen with force-decoration-colors set. In unifont. Correct: every underline and strike in the configured color, the SGR 58 ones included.",
                DECO_CONFIG,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "combining-unifont",
                "Accented letters precomposed and as a base letter with combining marks, in words, underlined, struck and in bold, in unifont, which shapes nothing and draws a cluster as its first character. Correct: each decomposed cluster in one cell, showing its base letter alone; each precomposed letter with its accent.",
                COMBINING,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "mosaic-unifont",
                "Every Braille pattern, sextant and octant in codepoint order; then checkerboards of sextants and of octants, a grid of eight-dot Braille, a Braille wave, and sextant and octant bands that cross the boundaries between rows; then the checkerboards and grid in yellow on blue; in unifont's 8x16 cells. Correct: square dots on the same 2x4 grid in every cell; blocks on exact halves and thirds or quarters of the cell, so the checkerboards and bands run across cells with no seam.",
                MOSAIC,
                72,
                16,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new("legacy-unifont", LEGACY_UNIFONT_DESC, LEGACY, 72, 12)
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "emoji-unifont",
                "The emoji screen in unifont, which has no color glyphs: two wide emoji and a narrow text smiley; a ZWJ family, a skin tone, a flag and a keycap; a heart with VS16, VS15 and no selector; an emoji between letters; emoji under underline, strike, reverse and a red curl; a codepoint of Unicode 15; and an emoji written at the last column, which wraps. Correct: each emoji its unifont glyph in the text color, a cluster drawn as its first character centred in its cells; the emoji and the VS16 heart two cells wide, the other hearts and the smiley one.",
                EMOJI,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            font: FontKind::ColorSet { height: 16 },
            ..Screen::new(
                "emoji-rgba",
                "Color glyphs (vtium/vtium#23), drawn from a vitrified set built in memory: unifont's ASCII in a 1-bit strike and a grin, a rocket and a heart in a premultiplied RGBA strike at the same 8x16 cell, each two cells wide with edges of partial alpha and the rocket's flame translucent. The glyphs between letters and in bold; on blue, yellow and 256-color green backgrounds; reversed, plain and blue on yellow; under a single underline, a red curl, a double line on blue and a 24-bit green line; struck plain, in red, over an underline on red, and reversed; the heart with no selector, VS15 and VS16, and with no selector on red; an emoji the set lacks; and a grin written at the last column, which wraps to row 9. Correct: each color glyph in its own colors whatever the foreground, bold and reverse, its edges and the flame blended into the cell's background, which shows through around and under it; underlines below the glyphs and strikes over them in their own colors; the heart two cells wide with VS16; otherwise the whole heart scaled to a 10×10 square centred on its one cell, reaching 1 pixel into the cell on each side (ADR-1302 D5); the lacking emoji as `?` centred in two cells; the text glyphs drawn as in unifont.",
                EMOJI_RGBA,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            font: FontKind::ColorSet { height: 16 },
            selection: Some(((2, 0), (5, 0))),
            tail: b"\x1b[2;3H\x1b[2 q\x1b[?25h",
            phase: crate::draw::Phase {
                cursor_on: true,
                blink_hidden: false,
                rapid_hidden: false,
            },
            ..Screen::new(
                "emoji-rgba-marks",
                "The heart of emoji-rgba's color set, which takes one cell with no selector, beside a selection and beside a block cursor (ADR-1302 D5, ADR-1306 D4), on yellow cells so its ink shows where it reaches. The first row is a❤b, two spaces, then a❤b, with a selection from the b after the first heart to the a before the second. The second row is x❤y❤z, with a block cursor on the y. Correct: each heart scaled to a 10×10 square centred on its one cell, reaching 1 pixel into the cell on each side, in its own colors; the hearts themselves unselected, and their edges that reach into the selected b and a in the hearts' own colors over the selection's background; and the edges of the two hearts beside the cursor reaching into the cursor's cell in the hearts' own colors over the cursor's background, on each side of the y.",
                EMOJI_RGBA_MARKS,
                12,
                2,
            )
        },
    },
];

/// The small displays, in the PSF fonts `tools/testfont` writes
/// (vtium/vtium#75).
const SMALL_CASES: &[Case] = &[
    Case {
        screen: Screen {
            display: Some((320, 240)),
            font: FontKind::Psf(TestFont::Small8x8),
            ..Screen::new(
                "small-320x240",
                "minspec's display floor (vtium/vtium#75): a 320x240 display drawn with an 8x8 PSF2 font as 40 by 30 cells. A reversed title across the first row; a shell session, its line past 40 cells wrapping to the next row; a box of sprites around bold, underlined, struck and reversed words; the 16 background colors and 16 foreground colors; shade, block, eighth, Braille and sextant sprites; Latin-1 and punctuation the font holds; a wide and a narrow character it lacks; the five underline styles and a red underline; the underline styles in SGR 58 colors, red struck text, and cyan text struck with a yellow underline; `right edge` ending in the last column of row 28; an editor's status line reversed across the last row. Correct: every glyph and sprite inside its 8x8 cell, the box lines joined, the colors filling their cells, each lacking character drawn as the missing glyph, every decoration inside its cell and below the letters, each colored line in its own color and told apart from the glyphs and the other lines, and nothing past the 40th column or the 30th row.",
                SMALL_40,
                40,
                30,
            )
        },
    },
    Case {
        screen: Screen {
            display: Some((640, 480)),
            font: FontKind::Psf(TestFont::Small8x16),
            ..Screen::new(
                "small-640x480",
                "A 640x480 display drawn with an 8x16 PSF1 font as 80 by 30 cells (vtium/vtium#75): the small-320x240 screen's parts at 80 columns, with `ls -l`, three boxes in light, double, heavy and rounded lines around bold, underlined, struck, reversed, italic, dim and blinking words, ramps through the 256-color palette and in 24-bit color, more sprites and Latin-1, a combining mark, and the decorations in color: each underline style in its own SGR 58 color, green struck text, and blue text struck over a red curl. Correct: as small-320x240, at 80 columns: the italic word leaning, sheared by 0.2 about the font's baseline a pixel row at a time, since the font has no italic, the dim word fainter, the blinking word drawn as text, and a combined character as its base letter.",
                SMALL_80,
                80,
                30,
            )
        },
    },
    Case {
        screen: Screen {
            display: Some((320, 240)),
            font: FontKind::Psf(TestFont::Small8x8),
            depth: Depth::One,
            ..Screen::new(
                "small-320x240-1bit",
                "small-320x240 on a 1-bit display (vtium/vtium#135). Correct: only black and white pixels; text on the default background lit whatever its color, the dark blue and red included; the reversed title and status line and every background of luma 128 or more lit with their glyphs unlit, and darker backgrounds unlit with their glyphs lit; a foreground equal to its background, as black on the black background block, invisible; every underline, strike and sprite lit like the text in its cell; the border unlit.",
                SMALL_40,
                40,
                30,
            )
        },
    },
    Case {
        screen: Screen {
            display: Some((640, 480)),
            font: FontKind::Psf(TestFont::Small8x16),
            depth: Depth::One,
            ..Screen::new(
                "small-640x480-1bit",
                "small-640x480 on a 1-bit display (vtium/vtium#135). Correct: as small-320x240-1bit, at 80 columns; the dim word drawn as plain lit text; the 256-color and 24-bit ramps lit where a block's luma is 128 or more and unlit under it.",
                SMALL_80,
                80,
                30,
            )
        },
    },
    Case {
        screen: Screen {
            depth: Depth::One,
            ..Screen::new(
                "palette-unifont-1bit",
                "palette-unifont on a 1-bit display (vtium/vtium#135). Correct: the background blocks and the ramps lit where their luma is 128 or more and unlit under it; every letter pair lit, black ones included, on the default background.",
                PALETTE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            depth: Depth::One,
            ..Screen::new(
                "underline-unifont-1bit",
                "underline-unifont on a 1-bit display (vtium/vtium#135). Correct: every underline style lit, in the text color or in an SGR 58 color alike; on blue, under luma 128, the cell unlit with its glyph and underline lit, and in reverse the cell lit with its glyph and underline unlit; the curl's coverage cut at half.",
                UNDERLINE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            depth: Depth::One,
            ..Screen::new(
                "legacy-unifont-1bit",
                "legacy-unifont on a 1-bit display. Correct: each shape lit where its coverage is at least half, so the diagonals and circles keep their edges as whole pixels and the fills keep their patterns; the diamonds, fills and circles in yellow on blue lit, on blue's unlit cells.",
                LEGACY,
                72,
                12,
            )
        },
    },
    Case {
        screen: Screen {
            depth: Depth::One,
            ..Screen::new(
                "light-theme-1bit",
                "A light theme, OSC 11's #f0f0f0 behind OSC 10's #202020, on a 1-bit display (vtium/vtium#135). Correct: the screen and border lit, as a light default background lights a mono panel; default and red text unlit on it; the grey cell and `black on white` lit with their letters unlit, on the default's side of the luma cut; the blue, reversed and black cells unlit with their letters lit, flipping from the screen; the underlines, strike and box lines unlit like the text; the shades as patterns.",
                LIGHT,
                40,
                5,
            )
        },
    },
    Case {
        screen: Screen {
            font: FontKind::Set {
                font: TestFont::Small8x8,
                fill: Some("unscii-8"),
            },
            ..Screen::new(
                "vitrified-320x240",
                "The small-320x240 screen drawn from the glyphs vtium-config's engine generates from a frit naming the 8x8 PSF2 test font, with the built-in Unscii-8 filling the characters it lacks (ADR-1301 D2, vtium/vtium#126, vtium/vtium#145). Correct: as small-320x240 in the same 40 by 30 cells of 8x8, the box, shades, Braille and sextants still sprites, since the sprites win over a fill font's glyphs; but `中` and the snowman, which neither font holds, drawn as Unscii-8's U+25A1, the missing glyph, where small-320x240 draws `?`.",
                SMALL_40,
                40,
                30,
            )
        },
    },
    Case {
        screen: Screen {
            display: Some((640, 480)),
            font: FontKind::Set {
                font: TestFont::Small8x16,
                fill: Some("unifont"),
            },
            ..Screen::new(
                "vitrified-640x480",
                "The small-640x480 screen drawn from the glyphs vtium-config's engine generates from a frit naming the 8x16 PSF1 test font, with the built-in unifont filling the characters it lacks (ADR-1301 D2, vtium/vtium#126, vtium/vtium#145). Correct: as small-640x480 in the same 80 by 30 cells of 8x16, the boxes, shades and Braille still sprites, since the sprites win over a fill font's glyphs; but `中文` in unifont's two-cell glyphs and the snowman and the note in its one-cell glyphs, where small-640x480 draws `?`.",
                SMALL_80,
                80,
                30,
            )
        },
    },
];

/// vtium's own drawing over a frame: its on-screen display, its notices
/// and its panic screen at two display sizes (ADR-1401 D5, D7), and the
/// example configuration's other color schemes.
const OVERLAY_CASES: &[Case] = &[
    Case {
        screen: Screen {
            overlay: Some(Overlay {
                line: Some(notices::osd_active),
                notices: &[],
                mark: None,
                scheme: None,
            }),
            ..Screen::new(
                "osd-full",
                "vtium's on-screen display under `osd = full` over a shell session, in unifont, 40 by 6 cells (ADR-1401 D5, vtium/vtium#169). Correct: a dark box with a grey edge across the top, the width of the display, holding `● desk · console 2 of 3` in light text, its first letter half a cell in from the edge, the filled dot meaning desk is the active head; the session's first row covered by the box and its second row partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.",
                OSD_SHELL,
                40,
                6,
            )
        },
    },
    Case {
        screen: Screen {
            overlay: Some(Overlay {
                line: None,
                notices: &[],
                mark: Some(Mark::Focus),
                scheme: None,
            }),
            ..Screen::new(
                "osd-minimal",
                "vtium's on-screen display under `osd = minimal`, the default, over the same shell session (ADR-1401 D5, vtium/vtium#169). Correct: the session as the terminal drew it, and a filled circle in the top-right cell, light on the on-screen display's dark grey and cut at the cell's right edge, meaning this head is the active head; every other cell untouched.",
                OSD_SHELL,
                40,
                6,
            )
        },
    },
    small(
        "notice-no-keyboard-800x480",
        NO_KEYBOARD_DESC,
        shown(&[notices::no_keyboard]),
    ),
    small(
        "notice-anti-lockout-800x480",
        ANTI_LOCKOUT_DESC,
        shown(&[notices::anti_lockout]),
    ),
    small(
        "notice-rescue-800x480",
        RESCUE_DESC,
        shown(&[notices::rescue]),
    ),
    small(
        "notice-rescue-no-head-800x480",
        RESCUE_NO_HEAD_DESC,
        shown(&[notices::rescue_no_head]),
    ),
    small(
        "notice-oneshot-800x480",
        ONESHOT_DESC,
        shown(&[notices::oneshot]),
    ),
    small(
        "notice-no-console-opened-800x480",
        NO_CONSOLE_OPENED_DESC,
        shown(&[notices::no_console_opened]),
    ),
    small(
        "notice-head-file-800x480",
        HEAD_FILE_DESC,
        shown(&[notices::head_file_one_error]),
    ),
    small(
        "notice-head-file-two-800x480",
        HEAD_FILE_TWO_DESC,
        shown(&[notices::head_file_two_errors]),
    ),
    small("osd-full-800x480", OSD_FULL_DESC, OSD_FULL),
    small(
        "osd-full-other-800x480",
        OSD_FULL_OTHER_DESC,
        OSD_FULL_OTHER,
    ),
    small("osd-minimal-800x480", OSD_MINIMAL_DESC, OSD_MINIMAL),
    small(
        "osd-minimal-other-800x480",
        OSD_MINIMAL_OTHER_DESC,
        OSD_MINIMAL_OTHER,
    ),
    small(
        "osd-full-notice-800x480",
        OSD_FULL_NOTICE_DESC,
        OSD_FULL_NOTICE,
    ),
    small(
        "osd-minimal-notice-800x480",
        OSD_MINIMAL_NOTICE_DESC,
        OSD_MINIMAL_NOTICE,
    ),
    small("notices-four-800x480", NOTICES_FOUR_DESC, shown(FOUR)),
    alone_small("panic-800x480", PANIC_800X480_DESC, notices::panic_screen),
    alone_small(
        "notice-alone-partly-800x480",
        ALONE_PARTLY_DESC,
        notices::partly,
    ),
    alone_small(
        "notice-alone-stopped-800x480",
        ALONE_STOPPED_DESC,
        notices::stopped,
    ),
    large(
        "notice-no-keyboard-3840x540",
        NO_KEYBOARD_DESC,
        shown(&[notices::no_keyboard]),
    ),
    large(
        "notice-anti-lockout-3840x540",
        ANTI_LOCKOUT_DESC,
        shown(&[notices::anti_lockout]),
    ),
    large(
        "notice-rescue-3840x540",
        RESCUE_DESC,
        shown(&[notices::rescue]),
    ),
    large(
        "notice-rescue-no-head-3840x540",
        RESCUE_NO_HEAD_DESC,
        shown(&[notices::rescue_no_head]),
    ),
    large(
        "notice-oneshot-3840x540",
        ONESHOT_DESC,
        shown(&[notices::oneshot]),
    ),
    large(
        "notice-no-console-opened-3840x540",
        NO_CONSOLE_OPENED_DESC,
        shown(&[notices::no_console_opened]),
    ),
    large(
        "notice-head-file-3840x540",
        HEAD_FILE_DESC,
        shown(&[notices::head_file_one_error]),
    ),
    large(
        "notice-head-file-two-3840x540",
        HEAD_FILE_TWO_DESC,
        shown(&[notices::head_file_two_errors]),
    ),
    large("osd-full-3840x540", OSD_FULL_DESC, OSD_FULL),
    large(
        "osd-full-other-3840x540",
        OSD_FULL_OTHER_DESC,
        OSD_FULL_OTHER,
    ),
    large("osd-minimal-3840x540", OSD_MINIMAL_DESC, OSD_MINIMAL),
    large(
        "osd-minimal-other-3840x540",
        OSD_MINIMAL_OTHER_DESC,
        OSD_MINIMAL_OTHER,
    ),
    large(
        "osd-full-notice-3840x540",
        OSD_FULL_NOTICE_DESC,
        OSD_FULL_NOTICE,
    ),
    large(
        "osd-minimal-notice-3840x540",
        OSD_MINIMAL_NOTICE_DESC,
        OSD_MINIMAL_NOTICE,
    ),
    large("notices-four-3840x540", NOTICES_FOUR_DESC, shown(FOUR)),
    alone_large("panic-3840x540", PANIC_DESC, notices::panic_screen),
    alone_large(
        "notice-alone-partly-3840x540",
        ALONE_PARTLY_DESC,
        notices::partly,
    ),
    alone_large(
        "notice-alone-stopped-3840x540",
        ALONE_STOPPED_DESC,
        notices::stopped,
    ),
    Case {
        screen: Screen {
            alone: Some(notices::panic_screen),
            ..Screen::new("panic-320x240", PANIC_SMALL_DESC, BLANK, 40, 15)
        },
    },
    Case {
        screen: Screen {
            alone: Some(notices::panic_screen),
            ..Screen::new("panic-640x400", PANIC_80X25_DESC, BLANK, 80, 25)
        },
    },
    Case {
        screen: Screen {
            alone: Some(notices::panic_one_screen),
            ..Screen::new("panic-one-320x400", PANIC_40X25_DESC, BLANK, 40, 25)
        },
    },
    Case {
        screen: Screen {
            alone: Some(notices::panic_images_screen),
            ..Screen::new(
                "panic-images-640x400",
                PANIC_IMAGES_80X25_DESC,
                BLANK,
                80,
                25,
            )
        },
    },
    Case {
        screen: Screen {
            alone: Some(notices::panic_images_one_screen),
            ..Screen::new(
                "panic-images-one-320x400",
                PANIC_IMAGES_40X25_DESC,
                BLANK,
                40,
                25,
            )
        },
    },
    scheme(
        "scheme-light-notice",
        "The example configuration's `light` color scheme (ADR-1401 D5) on the notice that no keyboard was found, with the on-screen display's dot under `osd = minimal`, over a shell session on a light terminal, OSC 11's white behind OSC 10's dark grey. Correct: a dark red `#991b1b` box with a darker `#450a0a` edge across the top, the width of the display, holding the notice in white `#ffffff`; the filled circle in dark `#1f2933` on pale grey `#f3f4f6` over the top-right cell, at the box's top right; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them, dark on white.",
        OSD_SHELL_LIGHT,
        OSD_MINIMAL_NOTICE,
        &keys::LIGHT,
    ),
    scheme(
        "scheme-light-osd",
        "The example configuration's `light` color scheme (ADR-1401 D5) on the on-screen display's line under `osd = full`, over the same session on a light terminal. Correct: a pale grey `#f3f4f6` box with a grey `#9ca3af` edge across the top, the width of the display, holding `● desk · console 2 of 3` in dark `#1f2933`; the row just below the box partly covered, on purpose; and the rows below it as the terminal drew them, dark on white.",
        OSD_SHELL_LIGHT,
        OSD_FULL,
        &keys::LIGHT,
    ),
    scheme(
        "scheme-dark-notice",
        "The example configuration's `dark` color scheme (ADR-1401 D5) on the notice that no keyboard was found, with the on-screen display's dot under `osd = minimal`, over a shell session. Correct: a red `#b91c1c` box with a light red `#f87171` edge across the top, the width of the display, holding the notice in pale `#fee2e2`; the filled circle in light grey `#d1d5db` on near black `#111827` over the top-right cell, at the box's top right; the row just below the box partly covered, on purpose; and the rows below it as the terminal drew them.",
        OSD_SHELL,
        OSD_MINIMAL_NOTICE,
        &keys::DARK,
    ),
    scheme(
        "scheme-dark-osd",
        "The example configuration's `dark` color scheme (ADR-1401 D5) on the on-screen display's line under `osd = full`, over a shell session. Correct: a near black `#111827` box with a grey `#4b5563` edge across the top, the width of the display, holding `● desk · console 2 of 3` in light grey `#d1d5db`; the row just below the box partly covered, on purpose; and the rows below it as the terminal drew them.",
        OSD_SHELL,
        OSD_FULL,
        &keys::DARK,
    ),
    scheme(
        "scheme-color-blind-safe-notice",
        "The example configuration's `color-blind-safe` color scheme (ADR-1401 D5) on the notice that no keyboard was found, with the on-screen display's dot under `osd = minimal`, over a shell session. Correct: a bright orange `#ffb000` box with a darker orange `#fe6100` edge across the top, the width of the display, holding the notice in near black `#1c1917`; the filled circle in near white `#eef2ff` on dark blue `#0b2a5b` over the top-right cell, at the box's top right; the row just below the box partly covered, on purpose; and the rows below it as the terminal drew them.",
        OSD_SHELL,
        OSD_MINIMAL_NOTICE,
        &keys::COLOR_BLIND_SAFE,
    ),
    scheme(
        "scheme-color-blind-safe-osd",
        "The example configuration's `color-blind-safe` color scheme (ADR-1401 D5) on the on-screen display's line under `osd = full`, over a shell session. Correct: a dark blue `#0b2a5b` box with a blue `#648fff` edge across the top, the width of the display, holding `● desk · console 2 of 3` in near white `#eef2ff`; the row just below the box partly covered, on purpose; and the rows below it as the terminal drew them.",
        OSD_SHELL,
        OSD_FULL,
        &keys::COLOR_BLIND_SAFE,
    ),
];

/// The picture screens in unifont.
const PICTURE_CASES: &[Case] = &[
    picture(Screen {
        pictures: Some(pictures::kitty),
        ..Screen::new(
            "pictures-kitty",
            PICTURES_KITTY_DESC,
            pictures::KITTY_TEXT,
            64,
            12,
        )
    }),
    picture(Screen {
        pictures: Some(pictures::kitty),
        orientation: Orientation::Right,
        display: Some((64 * 8 + 5, 12 * 16 + 3)),
        ..Screen::new(
            "pictures-kitty-right",
            PICTURES_RIGHT_DESC,
            pictures::KITTY_TEXT,
            64,
            12,
        )
    }),
    picture(Screen {
        pictures: Some(pictures::kitty),
        selection: Some(((3, 4), (20, 9))),
        ..Screen::new(
            "pictures-selection",
            PICTURES_SELECTION_DESC,
            pictures::KITTY_TEXT,
            64,
            12,
        )
    }),
    picture(Screen {
        pictures: Some(pictures::sixels),
        made_cell: Some((10, 20)),
        ..Screen::new(
            "pictures-sixel",
            PICTURES_SIXEL_DESC,
            pictures::SIXEL_TEXT,
            56,
            6,
        )
    }),
    picture(Screen {
        pictures: Some(pictures::budget),
        ..Screen::new(
            "pictures-budget",
            PICTURES_BUDGET_DESC,
            b"budget: copy, then scaled each frame",
            20,
            4,
        )
    }),
    picture(Screen {
        pictures: Some(pictures::tiled),
        largest_texture: Some(64),
        ..Screen::new(
            "pictures-tiled",
            PICTURES_TILED_DESC,
            b"pictures held in tiles of 64 pixels on the GPU path\r\ntext under the third",
            80,
            16,
        )
    }),
];

/// The outline screens (ADR-1503 D9).
const OUTLINE_CASES: &[Case] = &[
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
                color: false,
                spacing: None,
            },
            ..Screen::new(
                "emoji-mono",
                "The emoji screen in the test font set without its color emoji font: DejaVu Sans Mono, then Noto Sans CJK, at 16 pixels. Correct: no emoji in color; each emoji drawn in the text color as the glyph DejaVu Sans Mono or Noto Sans CJK has for it, else as the built-in font's, at the same places and widths as on the emoji screen.",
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

/// The outline picture screens.
const OUTLINE_PICTURE_CASES: &[Case] = &[
    // The outline picture screens: pictures over text in the test font
    // set, sent as kitty commands and sixel strings through the
    // terminal's own handlers (ADR-1100)
    picture(Screen {
        pictures: Some(pictures::img_bands),
        ..outline("img-bands", IMG_BANDS_DESC, BANDS, 48, 10)
    }),
    picture(Screen {
        pictures: Some(pictures::kitty_bands),
        ..outline("kitty-bands", KITTY_BANDS_DESC, BANDS, 48, 10)
    }),
    picture(Screen {
        pictures: Some(pictures::img_sixel),
        ..outline("img-sixel", IMG_SIXEL_DESC, SIXEL_ROWS, 48, 10)
    }),
    picture(Screen {
        pictures: Some(sixel_vte),
        ..outline("sixel-vte", SIXEL_VTE_DESC, SIXEL_VTE_TEXT, 48, 10)
    }),
    picture(Screen {
        pictures: Some(pictures::img_scale),
        ..outline("img-scale", IMG_SCALE_DESC, SCALE_LABELS, 48, 10)
    }),
    picture(Screen {
        pictures: Some(pictures::img_region),
        ..outline("img-region", IMG_REGION_DESC, REGION_ROWS, 48, 10)
    }),
    picture(Screen {
        pictures: Some(pictures::img_rotated),
        orientation: Orientation::Right,
        ..outline(
            "img-rotated",
            IMG_ROTATED_DESC,
            b"rotated: pictures turn with the text",
            24,
            6,
        )
    }),
    picture(Screen {
        pictures: Some(pictures::img_moves),
        next: Some(b""),
        ..outline("img-moves", IMG_MOVES_DESC, MOVES_ROWS, 48, 10)
    }),
    picture(Screen {
        pictures: Some(pictures::img_banner_bg),
        next: Some(b""),
        ..outline("img-banner-bg", IMG_BANNER_BG_DESC, BANNER_REGION, 48, 10)
    }),
    picture(Screen {
        pictures: Some(pictures::img_banner_text),
        next: Some(b""),
        ..outline(
            "img-banner-text",
            IMG_BANNER_TEXT_DESC,
            BANNER_REGION,
            48,
            10,
        )
    }),
    picture(Screen {
        pictures: Some(pictures::img_ed2),
        next: Some(b"\x1b[2J\x1b[Hcleared"),
        ..outline("img-ed2", IMG_ED2_DESC, ED2_ROWS, 48, 10)
    }),
    picture(Screen {
        pictures: Some(pictures::kitty_text),
        ..outline("kitty-text", KITTY_TEXT_DESC, KITTY_TEXT_ROWS, 48, 10)
    }),
    picture(Screen {
        pictures: Some(pictures::kitty_banner_bg),
        next: Some(b""),
        ..outline(
            "kitty-banner-bg",
            KITTY_BANNER_BG_DESC,
            BANNER_REGION,
            48,
            10,
        )
    }),
    picture(Screen {
        pictures: Some(pictures::kitty_banner_text),
        next: Some(b""),
        ..outline(
            "kitty-banner-text",
            KITTY_BANNER_TEXT_DESC,
            BANNER_REGION,
            48,
            10,
        )
    }),
];

/// The screens of the font sets: scripts that shape, ligatures, block
/// fill, and a frit for each script.
const FONT_SET_CASES: &[Case] = &[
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

/// The line size screens and the sized run screens.
const LINE_CASES: &[Case] = &[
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

/// The screens of fonts merged behind another: glyph fit, and a bitmap
/// font with outline fonts behind it.
const MERGED_CASES: &[Case] = &[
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

/// The login picture screens.
const LOGIN_CASES: &[Case] = &[
    picture(Screen {
        pictures: Some(login_cover),
        ..outline("login-cover", LOGIN_COVER_DESC, LOGIN_TEXT, 40, 8)
    }),
    picture(Screen {
        pictures: Some(login_contain),
        display: Some(LOGIN_WIDE),
        ..outline("login-contain", LOGIN_CONTAIN_DESC, LOGIN_TEXT, 64, 12)
    }),
    picture(Screen {
        pictures: Some(login_rotated),
        orientation: Orientation::Right,
        ..outline("login-rotated", LOGIN_ROTATED_DESC, LOGIN_TEXT, 40, 8)
    }),
    picture(Screen {
        pictures: Some(login_banner),
        display: Some(LOGIN_WIDE),
        ..outline("login-banner", LOGIN_BANNER_DESC, b"", 64, 12)
    }),
    picture(Screen {
        pictures: Some(login_contain_top_left),
        display: Some(LOGIN_WIDE),
        ..outline(
            "login-contain-top-left",
            LOGIN_CONTAIN_TOP_LEFT_DESC,
            LOGIN_TEXT,
            64,
            12,
        )
    }),
    picture(Screen {
        pictures: Some(login_contain_right),
        display: Some(LOGIN_WIDE),
        ..outline(
            "login-contain-right",
            LOGIN_CONTAIN_RIGHT_DESC,
            LOGIN_TEXT,
            64,
            12,
        )
    }),
    picture(Screen {
        pictures: Some(login_contain_bottom),
        display: Some(LOGIN_WIDE),
        ..outline(
            "login-contain-bottom",
            LOGIN_CONTAIN_BOTTOM_DESC,
            LOGIN_TEXT,
            64,
            12,
        )
    }),
    picture(Screen {
        pictures: Some(login_cover_top),
        ..outline("login-cover-top", LOGIN_COVER_TOP_DESC, LOGIN_TEXT, 40, 8)
    }),
    picture(Screen {
        pictures: Some(login_none_bottom_left),
        ..outline(
            "login-none-bottom-left",
            LOGIN_NONE_BOTTOM_LEFT_DESC,
            b"login: ",
            10,
            3,
        )
    }),
    picture(Screen {
        pictures: Some(login_scale_bottom_right),
        display: Some(LOGIN_WIDE),
        ..outline(
            "login-scale-bottom-right",
            LOGIN_SCALE_BOTTOM_RIGHT_DESC,
            LOGIN_TEXT,
            64,
            12,
        )
    }),
    picture(Screen {
        pictures: Some(login_banner_bottom_right),
        display: Some(LOGIN_WIDE),
        ..outline(
            "login-banner-bottom-right",
            LOGIN_BANNER_BOTTOM_RIGHT_DESC,
            b"",
            64,
            12,
        )
    }),
    picture(Screen {
        pictures: Some(login_rotated_scale),
        orientation: Orientation::Right,
        ..outline(
            "login-rotated-scale",
            LOGIN_ROTATED_SCALE_DESC,
            LOGIN_TEXT,
            40,
            8,
        )
    }),
];

/// The looks' color filters and the shipped palettes.
const LOOK_CASES: &[Case] = &[
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            color_filters: Some(AMBER),
            ..Screen::new("look-amber", LOOK_AMBER_DESC, COLORS, 40, 6)
        },
    },
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            color_filters: Some(DEUTERANOPIA),
            ..Screen::new("look-deuteranopia", LOOK_DEUTERANOPIA_DESC, COLORS, 40, 6)
        },
    },
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            color_filters: Some(AMBER_FLOOR),
            ..Screen::new("look-amber-floor", LOOK_AMBER_FLOOR_DESC, COLORS, 40, 6)
        },
    },
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            color_filters: Some(GREEN),
            ..Screen::new("look-green", LOOK_GREEN_DESC, COLORS, 40, 6)
        },
    },
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            color_filters: Some(WHITE),
            ..Screen::new("look-white", LOOK_WHITE_DESC, COLORS, 40, 6)
        },
    },
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            color_filters: Some(SEPIA),
            cube: Some(include_str!("../cubes/sepia.cube")),
            ..Screen::new("look-cube-sepia", LOOK_CUBE_SEPIA_DESC, COLORS, 40, 6)
        },
    },
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            vtlook: Some(include_bytes!(
                "../../../crates/vtium/install/looks/deuteranopia.vtlook"
            )),
            ..Screen::new(
                "look-deuteranopia-correct",
                LOOK_DEUTERANOPIA_CORRECT_DESC,
                COLORS,
                40,
                6,
            )
        },
    },
    color_scheme(
        "palette-kiln",
        PALETTE_KILN_DESC,
        include_bytes!("../../../crates/vtium/install/palettes/kiln.palette"),
    ),
    color_scheme(
        "palette-dracula",
        PALETTE_DRACULA_DESC,
        include_bytes!("../../../crates/vtium/install/palettes/dracula.palette"),
    ),
    color_scheme(
        "palette-catppuccin-latte",
        PALETTE_CATPPUCCIN_LATTE_DESC,
        include_bytes!("../../../crates/vtium/install/palettes/catppuccin-latte.palette"),
    ),
    color_scheme(
        "palette-catppuccin-frappe",
        PALETTE_CATPPUCCIN_FRAPPE_DESC,
        include_bytes!("../../../crates/vtium/install/palettes/catppuccin-frappe.palette"),
    ),
    color_scheme(
        "palette-catppuccin-macchiato",
        PALETTE_CATPPUCCIN_MACCHIATO_DESC,
        include_bytes!("../../../crates/vtium/install/palettes/catppuccin-macchiato.palette"),
    ),
    color_scheme(
        "palette-catppuccin-mocha",
        PALETTE_CATPPUCCIN_MOCHA_DESC,
        include_bytes!("../../../crates/vtium/install/palettes/catppuccin-mocha.palette"),
    ),
    color_scheme(
        "palette-tokyo-night",
        PALETTE_TOKYO_NIGHT_DESC,
        include_bytes!("../../../crates/vtium/install/palettes/tokyo-night.palette"),
    ),
    color_scheme(
        "palette-tokyo-night-storm",
        PALETTE_TOKYO_NIGHT_STORM_DESC,
        include_bytes!("../../../crates/vtium/install/palettes/tokyo-night-storm.palette"),
    ),
    color_scheme(
        "palette-tokyo-night-moon",
        PALETTE_TOKYO_NIGHT_MOON_DESC,
        include_bytes!("../../../crates/vtium/install/palettes/tokyo-night-moon.palette"),
    ),
    color_scheme(
        "palette-tokyo-night-day",
        PALETTE_TOKYO_NIGHT_DAY_DESC,
        include_bytes!("../../../crates/vtium/install/palettes/tokyo-night-day.palette"),
    ),
    color_scheme(
        "palette-gruvbox-dark",
        PALETTE_GRUVBOX_DARK_DESC,
        include_bytes!("../../../crates/vtium/install/palettes/gruvbox-dark.palette"),
    ),
    color_scheme(
        "palette-gruvbox-light",
        PALETTE_GRUVBOX_LIGHT_DESC,
        include_bytes!("../../../crates/vtium/install/palettes/gruvbox-light.palette"),
    ),
    color_scheme(
        "palette-sunny",
        PALETTE_SUNNY_DESC,
        include_bytes!("../../../crates/vtium/install/palettes/sunny.palette"),
    ),
    color_scheme(
        "palette-ink",
        PALETTE_INK_DESC,
        include_bytes!("../../../crates/vtium/install/palettes/ink.palette"),
    ),
];

/// The `bitmap-outline` screens: ASCII from the built-in GNU Unifont, a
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

const BITMAP_OUTLINE_DESC: &str = "A font set whose first source is the built-in GNU Unifont, limited to ASCII, with outline fonts behind it: DejaVu Sans Mono, Noto Sans Hebrew, Noto Sans Arabic, Noto Sans CJK SC and Noto Color Emoji. No source has a render= line, so each outline source draws 1-bit, as a bitmap font's glyphs draw (ADR-1200 D1). 40 by 6 cells at 16 and 32 pixels. The first row is ASCII from Unifont. The second row has accented Latin letters and symbols from DejaVu Sans Mono, the third Hebrew, Chinese and two color emoji, the fourth bold and reversed text, and the last two rows box drawing and blocks, which vtium draws itself. Correct: every pixel of every glyph from an outline font is fully lit or fully dark, with no grey edge, so the outline glyphs look like Unifont's own. Each glyph keeps its strokes and dots, none broken away. The emoji keep their color. The box lines and blocks fill their cells and join.";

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

/// Three rows of text, which the `osd` screen draws the render timer's
/// line over.
const OSD_TEXT: &[u8] = concat!(
    "sixels over text, text over sixels, sixels over\r\n",
    "sixels over text, text over sixels, sixels over\r\n",
    "sixels over text, text over sixels, sixels over\r\n",
)
.as_bytes();

/// The outline screens whose drawing shows a defect, each listed in
/// `pending.tsv` with the issue that owes the fix. `tier2 run` does not
/// draw them, so no golden records the defect; `tier2 render` draws them
/// with the others, so the defect can be seen. When its fix lands, a
/// screen moves to [`CASES`], its golden is added and its pending row
/// goes.
pub const WAITING: &[Case] = &[];

/// The scripts screens' one drawing, at 40 pixels, in Iosevka Term's
/// 16x40 cell.
const AT_40: [Take; 1] = [Take::at(crate::fonts::SCRIPTS_HEIGHT)];

/// A screen of `cols` by `rows` cells drawn in the scripts frit
/// ([`InkFonts::Scripts`]) at 40 pixels, in Iosevka Term's 16x40 cell, the
/// showcase's.
const fn scripts(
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

const LIGATURES_OFF_DESC: &str = "The ligatures screen's text with font-ligatures off, vtium's default: Iosevka Term at 40 pixels draws every character on its own, so ->, !=, === and the other operators show as their separate characters (ADR-1308 D8).";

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
    color: true,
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
// The login picture's screens: the picture made by vtium-image's login
// module, as the console makes it, and placed as the console places it, a
// kitty placement with no id at the lowest z, before or below a login
// prompt's text.
//
// References:
// - ADR-1100 D17: the login picture's forms and its placement.

/// The text of a login prompt over a background: a cell with a background
/// color of its own, which covers the picture, and reverse video.
const LOGIN_TEXT: &[u8] = concat!(
    "vtium 0.1 tty1\r\n",
    "\r\n",
    "\x1b[44m blue cells \x1b[0m cover it, \x1b[7mreverse\x1b[0m too\r\n",
    "login: ",
)
.as_bytes();

/// The display of the wide screens: 10 pixel columns and 5 pixel rows more
/// than a grid of 64×12 cells of the outline font's 9×16 cell.
const LOGIN_WIDE: (u32, u32) = (64 * 9 + 10, 12 * 16 + 5);

/// The source picture, 96×64 pixels, opaque: a gradient from red at the
/// left to green at the right and blue at the bottom, a dark blue frame two
/// pixels wide, and a dark disc in the middle. Its shape, 3:2, is neither
/// the grid's nor the display's, so cover cuts it and contain leaves bands.
fn login_source() -> ((u32, u32), Vec<u32>) {
    let (w, h) = (96u32, 64u32);
    let px = (0..h)
        .flat_map(|y| {
            (0..w).map(move |x| {
                let (dx, dy) = (i64::from(x) - 48, i64::from(y) - 32);
                if x < 2 || y < 2 || x >= w - 2 || y >= h - 2 {
                    0xff10_30c0
                } else if dx * dx + dy * dy < 14 * 14 {
                    0xff20_2030
                } else {
                    let r = 255 - x * 255 / w;
                    let g = x * 255 / w;
                    let b = y * 255 / h;
                    0xff00_0000 | r << 16 | g << 8 | b
                }
            })
        })
        .collect();
    ((w, h), px)
}

/// Standard base64 of `bytes`, as kitty's payloads take it.
fn login_base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = c
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= c.len() {
                out.push(char::from(A[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The picture `form` makes on a screen of `grid` cells of `f`'s cell and
/// a display of `display`, placed as the console places it: a kitty
/// transmission with no id at the lowest z that keeps the cursor, at the
/// top left of the placement's box, and for a banner a cursor move to the
/// row where the login prompt starts. The grid's origin comes from the
/// renderer's own rule, as the console takes it. Every login screen draws
/// with the default placement, the grid centred, and a screen with a
/// display of its own is unturned; a turned one's grid fills its display.
fn login_place(
    f: &mut Feed,
    form: vtium_term::images::login::Form,
    grid: (u32, u32),
    display: Option<(u32, u32)>,
) -> Result<(), String> {
    use vtium_term::images::login::{Geometry, make};
    let (cw, ch) = f.cell;
    let pixels = (grid.0 * cw, grid.1 * ch);
    let display = display.unwrap_or(pixels);
    let geometry = Geometry {
        display,
        cell: f.cell,
        grid,
        origin: vtium_render::grid_origin(Placement::Centred, Orientation::Normal, display, pixels),
    };
    let (size, source) = login_source();
    let made = make(&form, &geometry, size, &source).ok_or("the login picture has no room")?;
    // every pixel is opaque or wholly transparent, so straight RGBA carries
    // the premultiplied pixels exactly
    let mut rgba = Vec::with_capacity(made.pixels.as_slice().len() * 4);
    for p in made.pixels.as_slice() {
        let a = p >> 24;
        if a != 0 && a != 0xff {
            return Err(format!("a login picture pixel of alpha {a}"));
        }
        rgba.extend([(p >> 16) as u8, (p >> 8) as u8, *p as u8, a as u8]);
    }
    let boxed = if made.place.cols > 0 {
        format!(",c={},r={}", made.place.cols, made.place.rows)
    } else {
        String::new()
    };
    let payload = login_base64(&rgba);
    let chunks: Vec<&str> = payload
        .as_bytes()
        .chunks(4096)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect();
    let mut out = format!("\x1b[{};{}H", made.place.row + 1, made.place.col + 1).into_bytes();
    for (i, chunk) in chunks.iter().enumerate() {
        let more = u8::from(i + 1 < chunks.len());
        let keys = if i == 0 {
            format!(
                "a=T,f=32,s={},v={}{boxed},z={},C=1,q=2,m={more}",
                made.width,
                made.height,
                vtium_term::images::login::Z
            )
        } else {
            format!("m={more}")
        };
        out.extend(format!("\x1b_G{keys};{chunk}\x1b\\").into_bytes());
    }
    if let Some(row) = made.prompt_row {
        out.extend(format!("\x1b[{};1H", row + 1).into_bytes());
    }
    f.bytes(&out)
}

/// `login-cover`: a background under `cover` on a grid of 40×8 cells.
fn login_cover(f: &mut Feed) -> Result<(), String> {
    login_place(f, login_form(Fit::Cover), (40, 8), None)
}

/// `login-contain`: a background under `contain` on the wide display.
fn login_contain(f: &mut Feed) -> Result<(), String> {
    login_place(f, login_form(Fit::Contain), (64, 12), Some(LOGIN_WIDE))
}

/// `login-rotated`: `login-cover` on a display turned a quarter clockwise.
fn login_rotated(f: &mut Feed) -> Result<(), String> {
    login_place(f, login_form(Fit::Cover), (40, 8), None)
}

/// `login-banner`: a banner at its own size, centered, and the login
/// prompt below it.
fn login_banner(f: &mut Feed) -> Result<(), String> {
    let form = login_at(Fit::Banner, Position::Center, SCALE_FULL);
    login_place(f, form, (64, 12), Some(LOGIN_WIDE))?;
    f.bytes(LOGIN_TEXT)
}

/// `login-contain-top-left`: `login-contain` at `top-left`.
fn login_contain_top_left(f: &mut Feed) -> Result<(), String> {
    let form = login_at(Fit::Contain, Position::TopLeft, SCALE_FULL);
    login_place(f, form, (64, 12), Some(LOGIN_WIDE))
}

/// `login-contain-right`: `login-contain` at `right`.
fn login_contain_right(f: &mut Feed) -> Result<(), String> {
    let form = login_at(Fit::Contain, Position::Right, SCALE_FULL);
    login_place(f, form, (64, 12), Some(LOGIN_WIDE))
}

/// `login-contain-bottom`: `login-contain` at `bottom`.
fn login_contain_bottom(f: &mut Feed) -> Result<(), String> {
    let form = login_at(Fit::Contain, Position::Bottom, SCALE_FULL);
    login_place(f, form, (64, 12), Some(LOGIN_WIDE))
}

/// `login-cover-top`: `login-cover` at `top`.
fn login_cover_top(f: &mut Feed) -> Result<(), String> {
    login_place(
        f,
        login_at(Fit::Cover, Position::Top, SCALE_FULL),
        (40, 8),
        None,
    )
}

/// `login-none-bottom-left`: the picture at its own size at `bottom-left`
/// on a grid of 10×3 cells, smaller than the picture.
fn login_none_bottom_left(f: &mut Feed) -> Result<(), String> {
    let form = login_at(Fit::Natural, Position::BottomLeft, SCALE_FULL);
    login_place(f, form, (10, 3), None)
}

/// `login-scale-bottom-right`: `login-contain` at 30% and `bottom-right`.
fn login_scale_bottom_right(f: &mut Feed) -> Result<(), String> {
    let form = login_at(Fit::Contain, Position::BottomRight, 30);
    login_place(f, form, (64, 12), Some(LOGIN_WIDE))
}

/// `login-banner-bottom-right`: a banner at its own size at
/// `bottom-right`, and the login prompt above it.
fn login_banner_bottom_right(f: &mut Feed) -> Result<(), String> {
    let form = login_at(Fit::Banner, Position::BottomRight, SCALE_FULL);
    login_place(f, form, (64, 12), Some(LOGIN_WIDE))?;
    f.bytes(LOGIN_TEXT)
}

/// `login-rotated-scale`: `login-rotated` under contain at 50% and
/// `bottom-right`.
fn login_rotated_scale(f: &mut Feed) -> Result<(), String> {
    let form = login_at(Fit::Contain, Position::BottomRight, 50);
    login_place(f, form, (40, 8), None)
}

use vtium_term::images::login::{Fit, Position, SCALE_FULL};

/// The form of `fit` with no anchor and the scale at 100, as vtium.conf
/// gives it when it names only the fit.
fn login_form(fit: Fit) -> vtium_term::images::login::Form {
    vtium_term::images::login::Form {
        fit,
        rows: None,
        position: None,
        scale: SCALE_FULL,
    }
}

/// The form of `fit` at `position` and `scale`.
fn login_at(fit: Fit, position: Position, scale: u8) -> vtium_term::images::login::Form {
    vtium_term::images::login::Form {
        position: Some(position),
        scale,
        ..login_form(fit)
    }
}

const LOGIN_COVER_DESC: &str = concat!(
    "A login prompt over a login picture as a background under cover, on a grid of 40 by 8 cells of 9 by 16 pixels: the picture scaled until it covers the 360 by 128 display, keeping its shape, and centered (ADR-1100 D17). ",
    "The picture is 96 by 64 pixels: a gradient from red at the left to green at the right, with blue growing toward the bottom, a dark blue frame two pixels wide and a dark disc in the middle. ",
    "Correct: the picture's full width fills the screen, its frame at the left and right edges, and its top and bottom cut off equally, so the frame shows at neither; the disc is round, in the middle; the text draws over the picture, the blue cells and the reversed word cover it, and the picture shows through every other cell."
);

const LOGIN_CONTAIN_DESC: &str = concat!(
    "A login prompt over a login picture as a background under contain, on a grid of 64 by 12 cells of 9 by 16 pixels on a display of 586 by 197 pixels: the picture scaled until it fits inside the display, keeping its shape, and centered. The renderer centers the grid across the display, with 5 spare pixel columns on each side, and puts its last row on the display's bottom edge, so the 5 spare pixel rows lie above it. ",
    "The picture is 96 by 64 pixels: a gradient from red at the left to green at the right, with blue growing toward the bottom, a dark blue frame two pixels wide and a dark disc in the middle. ",
    "Correct: the picture 296 by 197 pixels, centered on the display, its frame at the left and right, with bands of the default background beside it; the grid shows the picture's last 192 pixel rows, its bottom frame on the display's bottom row; its first 5 pixel rows, part of its top frame, fall in the strip above the grid, which shows the default background, as do the spare pixel columns beside the grid; the disc is round; the text draws over the picture and the bands alike."
);

const LOGIN_ROTATED_DESC: &str = concat!(
    "login-cover on a display turned a quarter clockwise, so the text reads from top to bottom: the picture is made for the screen as the text sees it, 360 by 128 pixels, and turns with the text. ",
    "The picture is 96 by 64 pixels: a gradient from red at the left to green at the right, with blue growing toward the bottom, a dark blue frame two pixels wide and a dark disc in the middle. ",
    "Correct: the same drawing as login-cover, turned a quarter clockwise as a whole, the picture with the text."
);

const LOGIN_BANNER_DESC: &str = concat!(
    "A login picture as a banner at its own size, centered, above a login prompt, on a grid of 64 by 12 cells of 9 by 16 pixels: the banner is 96 by 64 pixels, so its box is 11 columns by 4 rows, and the 53 spare columns put 26 on its left and 27 on its right. ",
    "The picture is 96 by 64 pixels: a gradient from red at the left to green at the right, with blue growing toward the bottom, a dark blue frame two pixels wide and a dark disc in the middle. ",
    "Correct: the whole picture, drawn one to one, starting 26 columns from the left at the top of the screen, its frame on all four sides; the login prompt starts in the first column of the fifth row, below the banner, and its text covers no part of the picture."
);

const LOGIN_CONTAIN_TOP_LEFT_DESC: &str = concat!(
    "login-contain with login-image-position=top-left: a login prompt over a login picture as a background under contain, on a grid of 64 by 12 cells of 9 by 16 pixels on a display of 586 by 197 pixels, the picture against the grid's top and left edges (ADR-1100 D17). Contain scales the picture to 296 by 197 pixels, 5 pixel rows taller than the grid of 192. ",
    "The picture is 96 by 64 pixels: a gradient from red at the left to green at the right, with blue growing toward the bottom, a dark blue frame two pixels wide and a dark disc in the middle. ",
    "Correct: the picture starts at the grid's first pixel column and first pixel row, its frame along the left edge and the top edge of the grid; its last 5 pixel rows, the bottom of its frame, are cut off; the default background shows to its right and in the strip outside the grid; the disc is round; the text draws over the picture and the background alike."
);

const LOGIN_CONTAIN_RIGHT_DESC: &str = concat!(
    "login-contain with login-image-position=right: a login prompt over a login picture as a background under contain, on a grid of 64 by 12 cells of 9 by 16 pixels on a display of 586 by 197 pixels, the picture against the grid's right edge and centered down the display (ADR-1100 D17). Contain scales the picture to 296 by 197 pixels. ",
    "The picture is 96 by 64 pixels: a gradient from red at the left to green at the right, with blue growing toward the bottom, a dark blue frame two pixels wide and a dark disc in the middle. ",
    "Correct: the picture ends at the grid's last pixel column, its frame along the grid's right edge, and starts 280 pixels into the grid; down the screen it is placed as in login-contain, centered on the display, so its first 5 pixel rows fall in the strip above the grid, which shows the default background; the default background shows to its left; the disc is round; the text draws over the picture and the background alike."
);

const LOGIN_CONTAIN_BOTTOM_DESC: &str = concat!(
    "login-contain with login-image-position=bottom: a login prompt over a login picture as a background under contain, on a grid of 64 by 12 cells of 9 by 16 pixels on a display of 586 by 197 pixels, the picture against the grid's bottom edge and centered across the display (ADR-1100 D17). Contain scales the picture to 296 by 197 pixels, 5 pixel rows taller than the grid of 192. ",
    "The picture is 96 by 64 pixels: a gradient from red at the left to green at the right, with blue growing toward the bottom, a dark blue frame two pixels wide and a dark disc in the middle. ",
    "Correct: across the screen the picture is placed as in login-contain, centered, with bands of the default background left and right; its last pixel row lies on the grid's last pixel row, so the bottom of its frame shows along the grid's bottom edge, and its first 5 pixel rows, the top of its frame, are cut off; the disc is round; the text draws over the picture and the bands alike."
);

const LOGIN_COVER_TOP_DESC: &str = concat!(
    "login-cover with login-image-position=top: a login prompt over a login picture as a background under cover, on a grid of 40 by 8 cells of 9 by 16 pixels on a display of 360 by 128 pixels (ADR-1100 D17). Cover scales the picture to 360 by 240 pixels, and the anchor keeps its top. ",
    "The picture is 96 by 64 pixels: a gradient from red at the left to green at the right, with blue growing toward the bottom, a dark blue frame two pixels wide and a dark disc in the middle. ",
    "Correct: the picture's full width fills the screen, its frame at the left and right edges and along the top edge; its bottom 112 pixel rows are cut off, so the frame does not show at the bottom, and the bottom edge cuts the disc just below its middle; the text draws over the picture, the blue cells and the reversed word cover it, and the picture shows through every other cell."
);

const LOGIN_NONE_BOTTOM_LEFT_DESC: &str = concat!(
    "A login picture at its own size, login-image-fit=none, at login-image-position=bottom-left, on a grid of 10 by 3 cells of 9 by 16 pixels, 90 by 48 pixels, smaller than the picture (ADR-1100 D17). ",
    "The picture is 96 by 64 pixels: a gradient from red at the left to green at the right, with blue growing toward the bottom, a dark blue frame two pixels wide and a dark disc in the middle. ",
    "Correct: the picture drawn one to one, its left edge on the grid's left edge and its bottom edge on the grid's bottom edge; its frame shows along the left and the bottom; its rightmost 6 pixel columns and its top 16 pixel rows are cut off, so the frame shows neither on the right nor at the top; the disc sits a little right of the middle and above it, nearly reaching the top; the word login draws over the picture."
);

const LOGIN_SCALE_BOTTOM_RIGHT_DESC: &str = concat!(
    "login-contain at login-image-scale=30 and login-image-position=bottom-right: a login prompt over a login picture as a background, on a grid of 64 by 12 cells of 9 by 16 pixels on a display of 586 by 197 pixels (ADR-1100 D17). Contain scales the picture to 296 by 197 pixels, and 30% of that is 89 by 59 pixels. ",
    "The picture is 96 by 64 pixels: a gradient from red at the left to green at the right, with blue growing toward the bottom, a dark blue frame two pixels wide and a dark disc in the middle. ",
    "Correct: the whole picture, small, its frame on all four sides, its right edge on the grid's last pixel column and its bottom edge on the grid's last pixel row, in the bottom right corner of the screen; the default background everywhere else; the disc is round; the text, which ends near the top of the screen, does not reach the picture."
);

const LOGIN_BANNER_BOTTOM_RIGHT_DESC: &str = concat!(
    "A login picture as a banner at its own size at login-image-position=bottom-right, below a login prompt, on a grid of 64 by 12 cells of 9 by 16 pixels: the banner is 96 by 64 pixels, so its box is 11 columns by 4 rows, in the last 4 rows and against the right margin, starting in the 54th column (ADR-1100 D17). ",
    "The picture is 96 by 64 pixels: a gradient from red at the left to green at the right, with blue growing toward the bottom, a dark blue frame two pixels wide and a dark disc in the middle. ",
    "Correct: the whole picture, drawn one to one, its frame on all four sides, at the top left of its box in the last 4 rows, so 3 pixel columns of the box's last cell column stay empty at the screen's right edge; the login prompt starts in the first column of the first row and its text ends above the banner."
);

const LOGIN_ROTATED_SCALE_DESC: &str = concat!(
    "A login picture under contain at login-image-scale=50 and login-image-position=bottom-right, on a display turned a quarter clockwise, so the text reads from top to bottom: the picture is made for the screen as the text sees it, a grid of 40 by 8 cells of 9 by 16 pixels, 360 by 128 pixels (ADR-1100 D17). Contain scales the picture to 192 by 128 pixels, and 50% of that is 96 by 64 pixels, the picture's own size. ",
    "The picture is 96 by 64 pixels: a gradient from red at the left to green at the right, with blue growing toward the bottom, a dark blue frame two pixels wide and a dark disc in the middle. ",
    "Correct: the whole picture, its frame on all four sides, at the end of the grid's last row as the text reads, its right edge on the grid's last pixel column and its bottom edge on the grid's last pixel row, turned a quarter clockwise with the text; on the panel that is the bottom left corner; the default background everywhere else; the text draws over the picture where they meet."
);
