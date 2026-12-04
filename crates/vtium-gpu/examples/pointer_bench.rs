//! vtium's pointer benchmark: what a move of the mouse pointer costs at
//! 1920×1080 with the built-in vtlook, which holds no filter.
//!
//! vtium draws the mouse arrow into the frame on every display and sets up
//! no cursor plane, so each move of the pointer draws a frame: the cells
//! under the arrow's old place and its new one. The benchmark fills a grid
//! of 240 by 67 cells of Unifont at 16 pixels with text in eight colors,
//! then moves the pointer 7 pixels across and 3 down each frame, with
//! nothing else on the screen changing. It draws each frame into one of two
//! buffers, each two frames old once both are drawn, as a display with two
//! buffers lends them. It prints the medians of the time a move's frame
//! takes and of the pixels its damage covers.
//!
//! - `cpu`: the CPU path, `Renderer::draw` into a canvas in memory.
//! - `gpu`: the GPU path on Mesa's llvmpipe, `Renderer::draw_gpu` into a
//!   buffer, then a fence waited for, so the time counts the GL's work on
//!   the CPU too.
//! - `gpu NODE`: the same on the GPU behind the render node `NODE`, such
//!   as `/dev/dri/renderD128`, the time to the fence counting the GPU's
//!   work.
//!
//! Run it with `cargo run --release -p vtium-gpu --example pointer_bench --
//! [--frames N] cpu|gpu [NODE]`. It draws 240 moves by default and leaves
//! the first 8 out of the medians.
//!
//! References:
//! - ADR-1304 D7: the arrow in the frame on every display, and the cost of a move.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::indexing_slicing,
    clippy::print_stdout,
    reason = "a benchmark program prints its figures and stops on a bad argument"
)]
#![allow(
    clippy::disallowed_methods,
    reason = "a benchmark measures wall time; the renderer it drives reads its own clock"
)]

use std::path::PathBuf;
use std::time::{Duration, Instant};

use vtium_font::{Font, Unifont};
use vtium_gpu::PlatformGl;
use vtium_render::gpu::{Config as GpuConfig, Gl, Pipeline, Size};
use vtium_render::{Canvas, Config, DrawState, Renderer};
use vtium_term::{Age, Terminal};

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
const CELL_H: u32 = 16;
/// Moves left out of the medians while caches fill.
const WARM: usize = 8;

/// A terminal the display's size in cells, filled with text in eight
/// colors.
fn terminal(cols: usize, rows: usize) -> Terminal {
    let mut t = Terminal::new(cols, rows, 0);
    const TEXT: &[u8] = b"The quick brown fox jumps over the lazy dog; 0123456789 {}[]()<>=+-*/ ";
    for row in 0..rows {
        let line: Vec<u8> = (0..cols)
            .map(|c| TEXT[(c + row * 7) % TEXT.len()])
            .collect();
        t.input(format!("\x1b[{}H\x1b[3{}m", row + 1, 1 + row % 7).as_bytes());
        t.input(&line);
    }
    t.input(b"\x1b[0m\x1b[?25l");
    t
}

/// The pointer's tip for move `n`, in the grid's pixels: 7 pixels across
/// and 3 down a move, wrapping inside the grid.
fn tip(n: usize, grid: (u32, u32)) -> (u32, u32) {
    let n = n as u32;
    ((40 + n * 7) % (grid.0 - 80), (40 + n * 3) % (grid.1 - 80))
}

fn median_ms(mut t: Vec<Duration>) -> f64 {
    t.sort();
    t[t.len() / 2].as_secs_f64() * 1e3
}

fn median(mut v: Vec<u64>) -> u64 {
    v.sort_unstable();
    v[v.len() / 2]
}

/// The medians of a move's frame: milliseconds, and pixels of damage.
fn run(frames: usize, gpu: Option<Option<PathBuf>>) -> (f64, u64) {
    let mut r = Renderer::new(
        Font::new(Unifont::new(CELL_H)),
        WIDTH,
        HEIGHT,
        Config::default(),
    );
    let (cols, rows) = r.grid_size();
    let mut t = terminal(cols, rows);
    let grid = (cols as u32 * 8, rows as u32 * CELL_H);
    let background = t.palette().bg();
    let size = Size::new(WIDTH, HEIGHT);
    let mut gl = gpu.map(|node| {
        let context = match node {
            Some(node) => vtium_platform::gpu::Context::on_render_node(&node)
                .unwrap_or_else(|e| panic!("{}: {e}", node.display())),
            None => vtium_platform::gpu::Context::software().expect("Mesa's llvmpipe"),
        };
        println!("GL renderer: {}", context.renderer());
        let mut gl = PlatformGl::new(context);
        let pipeline = Pipeline::new(&mut gl, size, GpuConfig::default()).expect("a pipeline");
        let buffers = [
            gl.create_frame(size).expect("a buffer"),
            gl.create_frame(size).expect("a buffer"),
        ];
        (gl, pipeline, buffers)
    });
    let mut canvases = [Canvas::new(WIDTH, HEIGHT, 0), Canvas::new(WIDTH, HEIGHT, 0)];
    let mut since = Age::NEVER;
    let (mut took, mut damage) = (Vec::new(), Vec::new());
    for n in 0..frames {
        let frame = t.screen().frame(t.palette(), since);
        let state = DrawState {
            background,
            pointer: Some(tip(n, grid)),
            ..DrawState::default()
        };
        // two buffers, each two frames old once both are drawn
        let age = if n < 2 { 0 } else { 2 };
        let start = Instant::now();
        let px = match gl.as_mut() {
            Some((gl, pipeline, buffers)) => {
                let target = &buffers[n % 2];
                let px = r
                    .draw_gpu(gl, pipeline, &frame, target, age, &state, &[])
                    .expect("a frame on the GPU path")
                    .stats
                    .damage_px;
                let fence = gl.submit(target).expect("a fence");
                gl.wait(fence).expect("the fence passed");
                px
            }
            None => {
                r.draw(&frame, &mut canvases[n % 2], age, &state)
                    .stats
                    .damage_px
            }
        };
        if n >= WARM {
            took.push(start.elapsed());
            damage.push(px);
        }
        drop(frame);
        since = t.screen_mut().checkpoint();
    }
    (median_ms(took), median(damage))
}

fn main() {
    let mut frames = 240;
    let mut gpu = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--frames" => {
                frames = args
                    .next()
                    .and_then(|n| n.parse().ok())
                    .expect("--frames N")
            }
            "cpu" => gpu = None,
            "gpu" => gpu = Some(None),
            node if gpu.is_some() => gpu = Some(Some(PathBuf::from(node))),
            _ => panic!("the arguments are --frames N, and cpu, or gpu with a render node"),
        }
    }
    assert!(frames > WARM, "--frames must be more than {WARM}");
    let path = match &gpu {
        None => "the CPU path".to_owned(),
        Some(None) => "the GPU path on llvmpipe".to_owned(),
        Some(Some(node)) => format!("the GPU path on {}", node.display()),
    };
    let (ms, px) = run(frames, gpu);
    println!(
        "a pointer move at {WIDTH}x{HEIGHT} with the built-in vtlook, {path}, {frames} moves: \
         {ms:.3} ms a move, {px} pixels of damage"
    );
}
