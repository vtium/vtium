//! The GPU path's move pass on the stand-in GL: after a scroll, a scroll
//! inside margins, a scroll on the alternate screen, an insert or a delete
//! of lines, the upright frame moves the rows it already holds through the
//! scratch strip and composes only the rows that came in and the cells
//! that changed. Random steps leave the upright frame as a whole redraw
//! draws it, pixel for pixel in the stand-in's model of the cell shader. A
//! frame split into tiles composes every moved row again. The tests count
//! quads and copies, never time.
//!
//! References:
//! - ADR-1310 D5, "The move pass": one draw shifts the rows already composed, then only new rows compose; a frame in tiles is drawn whole as before.
//! - ADR-1310 Verification, "The GPU path moves what it composed".
#![cfg(feature = "gpu")]

mod common;

use common::unifont;
use vtium_font::Unifont;
use vtium_render::gpu::{
    Call, Config as GpuConfig, DrawTarget, Gl, Limits, Pipeline, Size, StandIn,
};
use vtium_render::{Config, DrawState, Renderer};
use vtium_term::{Age, Terminal};

/// 21 by 6 cells of 8x16.
const DISPLAY: Size = Size::new(168, 100);

/// A display on the stand-in GL and the terminal it shows.
struct Gpu {
    gl: StandIn,
    pipeline: Pipeline,
    buffer: DrawTarget,
    renderer: Renderer<Unifont>,
    term: Terminal,
    since: Age,
}

impl Gpu {
    fn new(limits: Limits) -> Gpu {
        let mut gl = StandIn::with_limits(limits);
        let pipeline = Pipeline::new(&mut gl, DISPLAY, GpuConfig::default()).unwrap();
        let buffer = gl.import_buffer(&DISPLAY).unwrap();
        let renderer = Renderer::new(unifont(), DISPLAY.width, DISPLAY.height, Config::default());
        let (cols, rows) = renderer.grid_size();
        let mut term = Terminal::new(cols, rows, 100);
        for y in 0..rows {
            term.input(format!("\x1b[{};1H{}", y + 1, line(y, cols)).as_bytes());
        }
        Gpu {
            gl,
            pipeline,
            buffer,
            renderer,
            term,
            since: Age::NEVER,
        }
    }

    /// Draws the terminal's next frame, the buffer one frame old, and
    /// gives the quads the cell program drew and the copies made.
    fn frame(&mut self) -> (usize, usize) {
        self.gl.clear_calls();
        let state = DrawState {
            cursor_on: true,
            background: self.term.palette().bg(),
            ..DrawState::default()
        };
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
        let calls = self.gl.calls();
        let quads = calls
            .iter()
            .filter_map(|c| match c {
                Call::Draw { quads, inputs, .. } if inputs.contains(&"masks") => Some(quads.len()),
                _ => None,
            })
            .sum();
        let copies = calls
            .iter()
            .filter(|c| matches!(c, Call::CopyRect(..)))
            .count();
        (quads, copies)
    }

    /// The upright frame's pixels, its first tile's.
    fn upright(&self) -> Vec<u32> {
        let name = self.gl.frame_names()[0];
        self.gl.frame_pixels(name).unwrap().1.to_vec()
    }
}

/// Row `y`'s text, `cols` long, in one of eight colors.
fn line(y: usize, cols: usize) -> String {
    let text: String = (0..cols)
        .map(|x| char::from(b'a' + ((x * 7 + y * 3) % 26) as u8))
        .collect();
    format!("\x1b[3{}m{text}", y % 8)
}

/// The change each case makes, on a screen `rows` high, `cols` wide.
fn change(name: &str, cols: usize, rows: usize, k: usize) -> String {
    let l = line(k + 50, cols - 1);
    match name {
        "scroll" => format!("\x1b[{rows};1H\r\n{l}"),
        "region" => format!("\x1b[1;{}r\x1b[{};1H\r\n{l}\x1b[r", rows - 1, rows - 1),
        // a line feed on the bottom row, made on the alternate screen
        "alternate" => format!("\x1b[{rows};1H\r\n{l}"),
        "il" => format!("\x1b[3;1H\x1b[L{l}"),
        "dl" => format!("\x1b[3;1H\x1b[M\x1b[{rows};1H{l}"),
        "reverse" => format!("\x1b[1;1H\x1bM{l}"),
        _ => unreachable!(),
    }
}

#[test]
fn a_one_line_move_composes_one_row_and_moves_the_rest() {
    for name in ["scroll", "region", "alternate", "il", "dl", "reverse"] {
        let mut gpu = Gpu::new(StandIn::LIMITS);
        let (cols, rows) = gpu.renderer.grid_size();
        gpu.frame();
        if name == "alternate" {
            // the switch draws the screen whole; the move comes after
            gpu.term.input(b"\x1b[?1049h");
            for y in 0..rows {
                gpu.term
                    .input(format!("\x1b[{};1H{}", y + 1, line(y + 9, cols)).as_bytes());
            }
            gpu.frame();
        }
        gpu.term.input(change(name, cols, rows, 1).as_bytes());
        let (quads, copies) = gpu.frame();
        // the row that came in, and the cell the cursor left or reached
        assert!(
            quads <= cols + 2,
            "{name}: {quads} quads composed, {cols} a row"
        );
        assert_eq!(copies, 2, "{name}: one move through the strip");
    }
}

#[test]
fn an_upright_frame_in_tiles_composes_every_moved_row() {
    let limits = Limits {
        texture: 64,
        ..StandIn::LIMITS
    };
    let mut gpu = Gpu::new(limits);
    let (cols, rows) = gpu.renderer.grid_size();
    gpu.frame();
    gpu.term.input(change("scroll", cols, rows, 1).as_bytes());
    let (quads, copies) = gpu.frame();
    assert_eq!(copies, 0);
    // every row, each cell once in each tile it meets
    assert!(
        quads >= cols * rows,
        "{quads} quads for {cols}x{rows} cells"
    );
}

#[test]
fn random_moves_and_writes_leave_the_upright_frame_as_a_whole_redraw_draws_it() {
    let names = ["scroll", "region", "il", "dl", "reverse"];
    let mut gpu = Gpu::new(StandIn::LIMITS);
    let (cols, rows) = gpu.renderer.grid_size();
    gpu.frame();
    let mut seed = 0x2545_f491_u64;
    let mut next = |n: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % n
    };
    let (mut moved, mut log) = (0, Vec::new());
    for step in 0..80 {
        // one to three changes a frame: moves, a row written, the
        // alternate screen entered or left
        for _ in 0..=next(3) {
            let bytes = match next(8) {
                0..=4 => change(names[next(names.len())], cols, rows, step),
                5 => format!("\x1b[{};1H{}", next(rows) + 1, line(step + 20, cols)),
                6 => "\x1b[?1049h".to_owned(),
                _ => "\x1b[?1049l".to_owned(),
            };
            gpu.term.input(bytes.as_bytes());
            log.extend_from_slice(bytes.as_bytes());
        }
        let (_, copies) = gpu.frame();
        moved += copies;
        // a new display shown the same bytes draws its frame whole
        let mut whole = Gpu::new(StandIn::LIMITS);
        whole.term.input(&log);
        whole.frame();
        assert_eq!(gpu.upright(), whole.upright(), "step {step}");
    }
    assert!(moved > 0, "no step moved rows");
}
