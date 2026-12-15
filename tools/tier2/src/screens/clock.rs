//! The frame clock's screens: the two shaders vtium ships that draw on
//! the clock, each drawn on the GPU path alone at fixed ticks, with no
//! clock at all, so each picture repeats. `roll` reads the time and is
//! drawn at three ticks; `afterglow` reads its previous frame and is drawn
//! through eight frames in sequence from an empty history. Each screen's
//! frames are stacked from the top into one picture, judged against its
//! own baseline and against tier 2's Rust version of the shader's formula,
//! with a gray band between two frames (`crate::clock::stack`).
//!
//! References:
//! - ADR-1305, Verification, "Tier 2": roll at time 0 and frame 0, 0.5 s and frame 30, and 3599.9 s and frame 2^32 − 1; afterglow through 8 frames, a line of text in the first two and gone from the third.

use super::{Clock, ClockTick, GpuOnly, Judge};
use crate::draw::Screen;

/// The screen roll draws over, 40 by 12 cells in unifont, 320x192: a title,
/// colored words, the 24 grays of the 256-color ramp, a white bar and a
/// prompt, with black rows between them where the rolling bar shows most.
const ROLL: &[u8] = concat!(
    "roll: a faint bar rolls down the screen\r\n",
    "\r\n",
    "\x1b[1mbold\x1b[0m \x1b[31mred \x1b[32mgreen \x1b[33myellow \x1b[34mblue \x1b[35mmagenta\x1b[0m\r\n",
    "\r\n",
    "\x1b[48;5;232m \x1b[48;5;233m \x1b[48;5;234m \x1b[48;5;235m \x1b[48;5;236m \x1b[48;5;237m \x1b[48;5;238m \x1b[48;5;239m \x1b[48;5;240m \x1b[48;5;241m \x1b[48;5;242m \x1b[48;5;243m \x1b[48;5;244m \x1b[48;5;245m \x1b[48;5;246m \x1b[48;5;247m \x1b[48;5;248m \x1b[48;5;249m \x1b[48;5;250m \x1b[48;5;251m \x1b[48;5;252m \x1b[48;5;253m \x1b[48;5;254m \x1b[48;5;255m \x1b[0m\r\n",
    "\r\n",
    "\r\n",
    "\x1b[107m                                        \x1b[0m\r\n",
    "\r\n",
    "\r\n",
    "\r\n",
    "pi@desk:~$ ",
)
.as_bytes();

/// The screen afterglow draws over, 32 by 4 cells in unifont, 256x64: one
/// line of text, bold white and colored words on black, on the second
/// row.
const AFTERGLOW: &[u8] = concat!(
    "\r\n",
    " \x1b[1;97mthe phosphor\x1b[0m \x1b[91mstill \x1b[92mglows\x1b[0m \x1b[94mblue\x1b[0m",
)
.as_bytes();

/// What takes the line away before afterglow's third frame: the cursor to
/// the line's start, and the whole line erased.
const AFTERGLOW_GONE: &[u8] = b"\x1b[2;1H\x1b[2K";

/// Roll's three ticks: time 0 at frame 0, half a second at frame 30, and
/// 3599.9 s, a tenth of a second before the time wraps, at the last frame
/// count before the count wraps.
const ROLL_TICKS: &[ClockTick] = &[
    ClockTick {
        nanos: 0,
        frame: 0,
        next: false,
    },
    ClockTick {
        nanos: 500_000_000,
        frame: 30,
        next: false,
    },
    ClockTick {
        nanos: 3_599_900_000_000,
        frame: u32::MAX,
        next: false,
    },
];

/// Nanoseconds between two frames at 60 frames a second, rounded.
const FRAME_60: u64 = 16_666_667;

/// The tick of frame `k` at 60 frames a second from time 0, the line taken
/// away before frame 2.
const fn at_60(k: u32) -> ClockTick {
    ClockTick {
        nanos: k as u64 * FRAME_60,
        frame: k,
        next: k == 2,
    }
}

/// Afterglow's eight frames at 60 frames a second from time 0.
const AFTERGLOW_TICKS: &[ClockTick] = &[
    at_60(0),
    at_60(1),
    at_60(2),
    at_60(3),
    at_60(4),
    at_60(5),
    at_60(6),
    at_60(7),
];

const CLOCK_ROLL_DESC: &str = concat!(
    "The roll shader, crates/vtium/install/shaders/roll.vtshader, at its defaults, a period of 8 s, a bar a tenth of the screen high and a strength of 0.06, drawn on the GPU path alone on llvmpipe at three ticks the case sets: time 0 at frame 0, 0.5 s at frame 30, and 3599.9 s at frame 4294967295, the last before the frame count wraps. The three frames are stacked from the top, each 320x192, with a gray band 4 pixels high between two frames. The screen is 40 by 12 cells in unifont: a title, colored words, the 24 grays of the 256-color ramp, a white bar the width of the screen and a prompt, on black. ",
    "Correct: each frame is the screen with one soft band of light across it, brightest at its middle row, where every channel rises by 15 levels, about 6 per cent, and fading smoothly to nothing about 10 pixels above and below. Black under the band turns a dark gray, the white bar stays white, and nothing else changes. In the first frame the band's middle is the top edge, so its lower half lights the top 10 rows and its upper half the bottom 10 rows. In the second it has moved down a sixteenth of the screen, its middle 12 pixels from the top. In the third its middle lies 1.25 per cent of the screen above the bottom edge, 2.4 pixels, so the bottom rows are lit and the band's lower edge shows across the top 7 rows."
);

const CLOCK_AFTERGLOW_DESC: &str = concat!(
    "The afterglow shader, crates/vtium/install/shaders/afterglow.vtshader, at its default decay of 0.6, drawn on the GPU path alone on llvmpipe through eight frames at 60 frames a second from time 0, from an empty history. The eight frames are stacked from the top, each 256x64, with a gray band 4 pixels high between two frames. The screen is 32 by 4 cells in unifont, black, with one line on its second row in the first two frames: the phosphor in bold bright white, still in bright red, glows in bright green and blue in blue. The line is erased before the third frame. ",
    "Correct: frames one and two show the line exactly as drawn, with no fade-in from black. From the third frame the line is gone from the input, and its letters fade in place: each frame keeps 60 per cent of the frame before less one level, so the white letters fall to about 152, 90, 53, 31, 18 and 10 levels in frames three to eight, and the colored ones fade the same way. The letters keep their shapes, nothing spreads to neighbouring pixels, and the black stays black."
);

/// The screens drawn on the frame clock.
pub(super) const CLOCK_CASES: &[GpuOnly] = &[
    GpuOnly {
        screen: Screen::new("clock-roll", CLOCK_ROLL_DESC, ROLL, 40, 12),
        judge: Judge::Clock(&Clock {
            shader: "roll",
            ticks: ROLL_TICKS,
        }),
    },
    GpuOnly {
        screen: Screen {
            next: Some(AFTERGLOW_GONE),
            ..Screen::new("clock-afterglow", CLOCK_AFTERGLOW_DESC, AFTERGLOW, 32, 4)
        },
        judge: Judge::Clock(&Clock {
            shader: "afterglow",
            ticks: AFTERGLOW_TICKS,
        }),
    },
];
