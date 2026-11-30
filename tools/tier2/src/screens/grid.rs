//! The first screens of tier 2: the two block screens, which hold only
//! sprites and spaces, and the screens that show where the grid sits on
//! its display. These draw text and colored cells up to the edges of a
//! display a few pixels larger than the grid, turned each of four ways; a
//! screen that scrolls between frames, shown by a full redraw, by a pan
//! over tall buffers and by a copy from a ring in memory; the rows of
//! history that smooth scrolling shows in the spare lines above the grid;
//! and the partial row blanked or faded, or the grid centred when smooth
//! scrolling is off.
//!
//! References:
//! - ADR-1310 D6: the pan and the copy, which must show what the redraw shows.
//! - ADR-1310 D10: where the grid sits on the display, and the rows of
//!   history above it.
//! - ADR-1310 D12: the partial row blanked or faded, and the centred grid.

use vtium_render::{Orientation, PartialRow, Placement};

use super::Case;
use super::ink::{AT_16, ink};
use super::overlays::shown;
use crate::draw::{FontKind, Screen};
use crate::notices;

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

/// The block screens, and the screens of the grid on its display: its
/// edges, turned four ways, scrolling between frames, and the rows above
/// the screen in the spare lines.
pub(super) const GRID_CASES: &[Case] = &[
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
