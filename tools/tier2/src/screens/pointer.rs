//! The pointer screens: links (OSC 8) under the pointer, which take a
//! dashed underline; each pointer shape that OSC 22 sets, drawn from
//! vtium's own pictures and from a pinned cursor file; a link's address
//! shown with Ctrl held; and the link hints, whose labels pick a link by
//! keyboard.
//!
//! References:
//! - ADR-1002: how links are drawn under the pointer, and the link hints.

use vtium_render::{Depth, Orientation};

use super::Case;
use crate::draw::{LinkHints, Screen};
use crate::pointers::PointerFile;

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

/// The pointer screens: links under the pointer, the pointer's shapes
/// from vtium's own pictures and from a cursor file, and a link's
/// address and the link hints.
pub(super) const POINTER_CASES: &[Case] = &[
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
