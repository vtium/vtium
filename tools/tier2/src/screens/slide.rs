//! The slide's screens: the grid drawn while it slides, as a console with
//! smooth scrolling on draws it. On the GPU path alone, through the
//! renderer's `set_slide` and the row slot, each screen's frames are
//! stacked from the top into one picture, judged against its own baseline
//! and against tier 2's model of the slide built from the CPU path's
//! drawings of the same screen (`crate::slide`), with a gray band between
//! two frames (`crate::clock::stack`). On the CPU path, through the
//! renderer's `set_ring_lag`, the pan and the copy draw the same frames,
//! judged against their own baseline like any screen.
//!
//! References:
//! - ADR-1310 D4: only the grid's area slides; the border stays.
//! - ADR-1310 D5: the row slot draws the grid's rows moved by the lag, from the ring of drawn rows.
//! - ADR-1310 D6: the row slot on the CPU path, by the pan and by the copy.
//! - ADR-1310 D10: the grid at the bottom while smooth scrolling is on, and the rows slide through the spare lines.

use vtium_render::{PartialRow, Placement};

use super::{Case, GpuOnly, Judge, Slide, SlideStep};
use crate::draw::Screen;

/// The screen before the line feed, 32 by 5 cells in unifont: a blue row
/// on top, which the line feed takes off the screen, a yellow row, a plain
/// row, a green row and a prompt on the bottom row.
const SLIDE: &[u8] = concat!(
    "\x1b[97;44mthe top row, which leaves\x1b[K\x1b[m\r\n",
    "\x1b[30;43mthe second row\x1b[K\x1b[m\r\n",
    "plain text on the third row\r\n",
    "\x1b[30;42mthe fourth row\x1b[K\x1b[m\r\n",
    "pi@desk:~$ ",
)
.as_bytes();

/// The line feed on the bottom row, which moves every row up one, and a
/// new magenta row on the bottom row.
const SLIDE_NEXT: &[u8] = b"\r\n\x1b[97;45mthe new row\x1b[K\x1b[m";

/// The lag half a row into the line's slide: half of unifont's 16 lines.
const HALF_ROW: i64 = 8;

/// The screen at rest, the frame half a row into the line feed's slide,
/// and the frame at rest after it.
const HALF_ROW_STEPS: &[SlideStep] = &[
    SlideStep {
        lag: 0,
        next: false,
    },
    SlideStep {
        lag: HALF_ROW,
        next: true,
    },
    SlideStep {
        lag: 0,
        next: false,
    },
];

const SLIDE_HALF_ROW_DESC: &str = concat!(
    "The row slot on the GPU path: a grid of 32 by 5 cells in unifont on a display of 261x87 pixels, at the display's bottom as smooth scrolling places it, with 2 spare pixel columns on the left, 3 on the right and 7 spare lines above the grid, and no scrollback. Drawn on the GPU path alone on llvmpipe in three frames, stacked from the top, each 261x87, with a gray band 4 pixels high between two frames. The first frame is the screen at rest: a blue row `the top row, which leaves`, a yellow row, a plain row, a green row and the prompt `pi@desk:~$`. Before the second frame a line feed on the bottom row moves every row up one and writes a magenta row `the new row`; the second frame is drawn with a lag of 8 pixels, half a row into the line's slide. The third frame is the same screen at rest. ",
    "Correct: in the first and third frames the 7 spare lines and the side columns show the border's color, and the grid's last row lies on the display's bottom edge; the third frame shows the yellow row on top and the magenta row at the bottom. In the second frame, across the grid's 256 columns only, every row sits 8 lines below its place in the third frame: the blue row's lower 15 lines fill the spare lines and the grid's first 8 lines, the yellow, plain and green rows and the prompt follow, and only the magenta row's top half shows, on the display's bottom 8 lines. The side columns show the border's color from top to bottom in every frame, and no row is torn or doubled."
);

const SLIDE_HALF_ROW_CPU_DESC: &str = concat!(
    "The row slot on the CPU path, by the pan over a buffer taller than the screen: the same screen and frames as slide-half-row, a grid of 32 by 5 cells in unifont on a display of 261x87 pixels, at the display's bottom as smooth scrolling places it, with 2 spare pixel columns on the left, 3 on the right and 7 spare lines above the grid, and no scrollback. Drawn on the CPU path in three frames, stacked from the top, each 261x87, with a gray band 4 pixels high between two frames: the screen at rest, a line feed on the bottom row drawn with a lag of 8 pixels, half a row into its slide, and the same screen at rest. The rows are drawn where they lie at rest, and the second frame shows the window over the buffer 8 lines earlier; the copy, where the driver refuses the pan, shows the same frames. ",
    "Correct: as slide-half-row. In the first and third frames the 7 spare lines and the side columns show the border's color, and the grid's last row lies on the display's bottom edge; the third frame shows the yellow row on top and the magenta row at the bottom. In the second frame every row sits 8 lines below its place in the third frame: the blue row's lower 15 lines fill the spare lines and the grid's first 8 lines, the yellow, plain and green rows and the prompt follow, and only the magenta row's top half shows, on the display's bottom 8 lines. The side columns show the border's color from top to bottom in every frame, and no row is torn or doubled."
);

/// The screens drawn while the grid slides on the CPU path.
pub(super) const SLIDE_CPU_CASES: &[Case] = &[Case {
    screen: Screen {
        next: Some(SLIDE_NEXT),
        placement: Placement::Bottom(PartialRow::History),
        display: Some((32 * 8 + 5, 5 * 16 + 7)),
        slide: Some(&Slide {
            steps: HALF_ROW_STEPS,
        }),
        ..Screen::new("slide-half-row-cpu", SLIDE_HALF_ROW_CPU_DESC, SLIDE, 32, 5)
    },
}];

/// The screens drawn while the grid slides.
pub(super) const SLIDE_CASES: &[GpuOnly] = &[GpuOnly {
    screen: Screen {
        next: Some(SLIDE_NEXT),
        placement: Placement::Bottom(PartialRow::History),
        display: Some((32 * 8 + 5, 5 * 16 + 7)),
        ..Screen::new("slide-half-row", SLIDE_HALF_ROW_DESC, SLIDE, 32, 5)
    },
    judge: Judge::Slide(&Slide {
        steps: HALF_ROW_STEPS,
    }),
}];
