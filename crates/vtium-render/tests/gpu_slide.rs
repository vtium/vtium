//! The row slot on the GPU path, on the stand-in GL: while smooth scrolling
//! is on, the upright frame's band of the grid shows the grid's rows moved
//! down by the slide's lag, or up while it is negative, with the rows that
//! left the screen sliding back into sight from the ring, and the border
//! beside the grid where it was. A frame at rest is the frame a display
//! with smooth scrolling off draws, pixel for pixel in the stand-in's model
//! of the cell shader, and composes the same quads. The tests count quads
//! and read pixels, never time.
//!
//! References:
//! - ADR-1310 D4: only the grid's area slides.
//! - ADR-1310 D5: the ring of drawn rows and the slot's draw at the offset.
//! - ADR-1310 Verification, "What moves and what stays" and "The ring draws each row once".
#![cfg(all(feature = "gpu", feature = "smooth-scroll"))]

mod common;

use common::unifont;
use vtium_font::Unifont;
use vtium_render::gpu::{
    Call, Config as GpuConfig, DrawTarget, Gl, Limits, Pipeline, Size, StandIn,
};
use vtium_render::{Config, DrawState, PartialRow, Placement, Renderer};
use vtium_term::{Age, Terminal};

/// 21 by 6 cells of 8x16, with 2 spare columns on each side and 4 spare
/// lines above the grid, which sits against the bottom edge.
const DISPLAY: Size = Size::new(172, 100);
/// Where the grid's first row starts.
const TOP: u32 = 4;
/// A row's height.
const ROW: u32 = 16;
/// A column inside the grid, and one in the border beside it.
const IN: u32 = 10;
const BESIDE: u32 = 0;

/// A display on the stand-in GL and the terminal it shows, each row its
/// own background color.
struct Gpu {
    gl: StandIn,
    pipeline: Pipeline,
    buffer: DrawTarget,
    renderer: Renderer<Unifont>,
    term: Terminal,
    since: Age,
    cols: usize,
    rows: usize,
    /// The next row's color.
    next: u32,
}

impl Gpu {
    fn new() -> Gpu {
        Gpu::with_limits(StandIn::LIMITS)
    }

    /// A display on a stand-in GL that reports `limits`.
    fn with_limits(limits: Limits) -> Gpu {
        let mut gl = StandIn::with_limits(limits);
        let pipeline = Pipeline::new(&mut gl, DISPLAY, GpuConfig::default()).unwrap();
        let buffer = gl.import_buffer(&DISPLAY).unwrap();
        let config = Config {
            placement: Placement::Bottom(PartialRow::History),
            ..Config::default()
        };
        let renderer = Renderer::new(unifont(), DISPLAY.width, DISPLAY.height, config);
        let (cols, rows) = renderer.grid_size();
        assert_eq!((cols, rows), (21, 6));
        let mut term = Terminal::new(cols, rows, 100);
        term.screen_mut().set_scrollback_max(100);
        let mut gpu = Gpu {
            gl,
            pipeline,
            buffer,
            renderer,
            term,
            since: Age::NEVER,
            cols,
            rows,
            next: 0,
        };
        for y in 0..rows {
            let row = gpu.paint(y);
            gpu.term.input(row.as_bytes());
        }
        gpu
    }

    /// Row `y` of the screen, filled with the next color.
    fn paint(&mut self, y: usize) -> String {
        self.next += 1;
        format!(
            "\x1b[{};1H\x1b[48;5;{}m{}\x1b[m",
            y + 1,
            16 + self.next * 11,
            " ".repeat(self.cols)
        )
    }

    /// `n` new lines at the bottom of the screen, each its own color.
    fn lines(&mut self, n: usize) {
        for _ in 0..n {
            let at = format!("\x1b[{};1H\r\n", self.rows);
            self.term.input(at.as_bytes());
            let row = self.paint(self.rows - 1);
            self.term.input(row.as_bytes());
        }
    }

    /// Draws the terminal's next frame with `slide`, the buffer one frame
    /// old, and gives the quads the cell program drew.
    fn frame(&mut self, slide: Option<i64>) -> usize {
        self.gl.clear_calls();
        let state = DrawState {
            cursor_on: false,
            background: self.term.palette().bg(),
            ..DrawState::default()
        };
        self.renderer.set_slide(slide);
        let frame = self.term.screen().frame(self.term.palette(), self.since);
        self.renderer
            .draw_gpu(
                &mut self.gl,
                &mut self.pipeline,
                &frame,
                &self.buffer,
                1,
                &state,
                &[],
            )
            .unwrap();
        drop(frame);
        self.since = self.term.screen_mut().checkpoint();
        self.gl
            .calls()
            .iter()
            .filter_map(|c| match c {
                Call::Draw { quads, inputs, .. } if inputs.contains(&"masks") => Some(quads.len()),
                _ => None,
            })
            .sum()
    }

    /// The upright frame's pixels.
    fn upright(&self) -> Vec<u32> {
        let name = self.gl.frame_names()[0];
        self.gl.frame_pixels(name).unwrap().1.to_vec()
    }

    /// The upright frame's pixel at `x`, `y`.
    fn px(&self, x: u32, y: u32) -> u32 {
        self.upright()[(y * DISPLAY.width + x) as usize]
    }

    /// The color of each of the screen's rows, read from the upright frame.
    fn colors(&self) -> Vec<u32> {
        (0..self.rows as u32)
            .map(|r| self.px(IN, TOP + r * ROW + ROW / 2))
            .collect()
    }

    /// The pixels of the column inside the grid from line `y0` to `y1`.
    fn column(&self, y0: u32, y1: u32) -> Vec<u32> {
        (y0..y1).map(|y| self.px(IN, y)).collect()
    }
}

/// `n` lines of `color`.
fn lines(color: u32, n: u32) -> Vec<u32> {
    vec![color; n as usize]
}

#[test]
fn a_frame_at_rest_is_the_frame_without_the_slide() {
    let mut today = Gpu::new();
    let mut slid = Gpu::new();
    // each step's input and the lag the sliding display shows
    let region = "\x1b[2;5r\x1b[5;1H\r\n\x1b[r";
    let steps = [
        ("", 0, 0),
        ("", 1, 0),
        ("", 1, 11),
        // more output while the text slides
        ("", 1, 25),
        ("", 0, 4),
        ("", 0, 0),
        ("\x1b[3;4H\x1b[41mx", 0, 0),
        ("", 2, 21),
        // a move inside the margins at the slide's end
        (region, 0, 0),
        ("", 1, 7),
        ("", 0, 0),
        // a move inside the margins while the text slides
        ("", 1, 9),
        (region, 0, 3),
        ("", 0, 0),
    ];
    for (i, &(input, n, lag)) in steps.iter().enumerate() {
        for gpu in [&mut today, &mut slid] {
            gpu.term.input(input.as_bytes());
            gpu.lines(n);
        }
        let quads = today.frame(None);
        let slid_quads = slid.frame(Some(lag));
        assert_eq!(quads, slid_quads, "step {i}: the slide composes no more");
        if lag == 0 {
            assert!(today.upright() == slid.upright(), "step {i} at rest");
        } else {
            assert!(today.upright() != slid.upright(), "step {i} slides");
        }
    }
}

#[test]
fn the_slot_draws_the_grid_moved_by_the_lag() {
    let mut gpu = Gpu::new();
    gpu.frame(Some(0));
    let before = gpu.colors();
    let border = gpu.px(BESIDE, 50);
    // the frame of a line feed's slide 5 lines before its end
    gpu.lines(1);
    gpu.frame(Some(5));
    let slid = gpu.column(0, DISPLAY.height);
    let beside: Vec<u32> = (0..DISPLAY.height).map(|y| gpu.px(BESIDE, y)).collect();
    gpu.frame(Some(0));
    let after = gpu.colors();
    assert_eq!(after[..5], before[1..], "the rows moved up one");
    // every row 5 lines below its place, and the row that left the screen
    // in the spare lines and the grid's first 5 lines
    let mut want = lines(before[0], TOP + 5);
    for &c in &after {
        want.extend(lines(c, ROW));
    }
    want.truncate(DISPLAY.height as usize);
    assert_eq!(slid, want);
    // the border beside the grid stays
    assert_eq!(beside, lines(border, DISPLAY.height));
    // at rest again, the spare lines show the border's color
    let mut rest = lines(border, TOP);
    for &c in &after {
        rest.extend(lines(c, ROW));
    }
    assert_eq!(gpu.column(0, DISPLAY.height), rest);
}

#[test]
fn a_slide_goes_on_through_more_output() {
    let mut gpu = Gpu::new();
    gpu.frame(Some(0));
    let before = gpu.colors();
    gpu.lines(1);
    gpu.frame(Some(5));
    // a second line while the first one's slide has 5 lines to go
    gpu.lines(1);
    gpu.frame(Some(21));
    let slid = gpu.column(0, DISPLAY.height);
    gpu.frame(Some(0));
    let after = gpu.colors();
    let mut want = lines(before[0], TOP + 5);
    want.extend(lines(before[1], ROW));
    for &c in &after {
        want.extend(lines(c, ROW));
    }
    want.truncate(DISPLAY.height as usize);
    assert_eq!(slid, want);
}

#[test]
fn the_rows_beyond_the_screen_reach_the_slot() {
    let mut gpu = Gpu::new();
    gpu.frame(Some(0));
    let before = gpu.colors();
    let border = gpu.px(BESIDE, 50);
    // three lines in one frame, the slide at its start: the three rows that
    // left the screen show above it, and the ring holds nothing further up
    gpu.lines(3);
    gpu.frame(Some(3 * i64::from(ROW)));
    let mut want = lines(border, TOP);
    for &c in &before {
        want.extend(lines(c, ROW));
    }
    assert_eq!(gpu.column(0, DISPLAY.height), want);
    gpu.frame(Some(0));
    let newest = gpu.colors();
    // the view moves two lines back into the scrollback, the slide at its
    // start: the picture shows the text 32 lines higher, the two rows that
    // left the screen's bottom show below it, and the spare lines show the
    // line just above the newest screen
    gpu.term.screen_mut().scroll_view_up(2);
    gpu.frame(Some(-2 * i64::from(ROW)));
    let mut want = lines(before[2], TOP);
    for &c in &newest {
        want.extend(lines(c, ROW));
    }
    assert_eq!(
        gpu.column(0, DISPLAY.height),
        want,
        "the newest screen, where it was"
    );
}

// Smooth scrolling turns off for the display in the middle of a slide, as
// a program's reset of DECSCLM does: the next frame shows the grid at
// rest, with no band left where the slide put it, whether or not a cell
// changed with it.
//
// References:
// - ADR-1310 D5, "Memory": the ring is freed when smooth scrolling turns off for the display.
#[test]
fn a_slide_turned_off_midway_shows_the_grid_at_rest() {
    for input in ["", "\x1b[3;4H\x1b[41mXYZ"] {
        let mut today = Gpu::new();
        let mut slid = Gpu::new();
        today.frame(None);
        slid.frame(Some(0));
        for gpu in [&mut today, &mut slid] {
            gpu.lines(1);
        }
        today.frame(None);
        slid.frame(Some(5));
        assert!(
            today.upright() != slid.upright(),
            "{input:?}: the frame slides"
        );
        for gpu in [&mut today, &mut slid] {
            gpu.term.input(input.as_bytes());
        }
        today.frame(None);
        slid.frame(None);
        assert!(
            today.upright() == slid.upright(),
            "{input:?}: the frame after the slide turned off is at rest"
        );
    }
}

// A GPU whose largest texture holds the upright frame and not the ring,
// whose slots keep the K rows on each side of the screen: the display
// does not slide, and draws each frame as a display with smooth scrolling
// off does, where making the ring would fail every frame.
//
// References:
// - ADR-1310 D5, "Memory": the ring is a frame of GL, which the GPU's limits bound.
#[test]
fn a_ring_past_the_largest_texture_leaves_the_display_unslid() {
    // the ring holds 6 rows and 4 on each side, 16 lines each: 224 lines
    let limits = Limits {
        texture: 223,
        ..StandIn::LIMITS
    };
    let mut today = Gpu::with_limits(limits);
    let mut slid = Gpu::with_limits(limits);
    today.frame(None);
    slid.frame(Some(0));
    for (n, lag) in [(1, 11), (0, 0)] {
        for gpu in [&mut today, &mut slid] {
            gpu.lines(n);
        }
        today.frame(None);
        slid.frame(Some(lag));
        assert!(today.upright() == slid.upright(), "lag {lag}");
    }
}
