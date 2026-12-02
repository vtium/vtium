//! vtium's GPU scroll benchmark: what the frame after a scroll or a write
//! costs the GPU path, on Mesa's llvmpipe.
//!
//! It runs the scroll benchmarks of vtium-render's `draw_bench` on the GPU
//! path, on displays of 1024×768 and 1920×1080 pixels: 128 by 48 and 240
//! by 67 cells of Unifont at 16 pixels. Each row holds words in one of
//! eight colors. Each benchmark makes its change once a frame and draws
//! each frame through `Renderer::draw_gpu` into one of two buffers in
//! memory, each two frames old once both are drawn, as tier 2's GPU path
//! does. A display on the GPU path draws the `redraw` way.
//!
//! - `scroll`: a line feed on the bottom row, which moves the whole screen
//!   up one line, and the new line written.
//! - `region`: the same inside DECSTBM margins that leave the bottom row
//!   out, as `vim` and `less` scroll above a status line.
//! - `alternate`: a one-line scroll of the whole alternate screen, as
//!   full-screen programs scroll.
//! - `il` and `dl`: an insert or a delete of one line (IL, DL) at row 10,
//!   which moves the rows from there to the bottom down or up, and the
//!   line that came in written.
//! - `one-row`: row 10 written again in another color, nothing moved.
//! - `every-row`: every row written again in another color.
//!
//! For each it prints the medians of the time the renderer took to draw a
//! frame, the part of it spent inside the GL's calls, where llvmpipe draws
//! on the CPU, and the rest, the renderer's own work on the CPU, which a
//! real GPU leaves as it is. It also prints how many draws and quads a
//! frame sent to the GL. Before it times anything, each benchmark checks
//! that the frame's scroll record holds the moves its change makes.
//!
//! Run it with `LP_NUM_THREADS=0 cargo run --release -p vtium-gpu --example
//! scroll_bench -- [--frames N] [NAME ...]`, where `LP_NUM_THREADS=0` keeps
//! llvmpipe's drawing on the calling thread. With no name it runs every
//! benchmark. It draws 60 frames by default and leaves the first 8 out of
//! the medians.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::indexing_slicing,
    clippy::print_stdout,
    reason = "a benchmark program prints its figures and stops on a bad argument"
)]
#![allow(
    clippy::disallowed_methods,
    reason = "a benchmark measures wall time; the renderer it drives reads its own clock"
)]

mod timed;

use std::time::{Duration, Instant};

use vtium_font::{Font, Unifont};
use vtium_gpu::PlatformGl;
use vtium_render::gpu::{Config as GpuConfig, Gl, Pipeline, Size};
use vtium_render::{Config, DrawState, Renderer};
use vtium_term::{Age, Terminal};

use timed::Timed;

const CELL_H: u32 = 16;

/// The benchmarks, in the order they run: the scroll benchmarks of
/// vtium-render's `draw_bench`.
const SCROLLS: [&str; 7] = [
    "scroll",
    "region",
    "alternate",
    "il",
    "dl",
    "one-row",
    "every-row",
];

/// The displays the benchmarks draw on, in pixels.
const DISPLAYS: [(u32, u32); 2] = [(1024, 768), (1920, 1080)];

/// The row, counted from 0, that `il`, `dl` and `one-row` change.
const ROW: usize = 9;

/// Frames left out of the medians while caches fill.
const WARM: usize = 8;

/// Plain words, `cols` cells of them, starting at word `y`.
fn words(y: usize, cols: usize) -> String {
    const WORDS: [&str; 8] = [
        "the", "terminal", "draws", "each", "cell,", "of", "plain", "text;",
    ];
    let mut s = String::new();
    let mut i = y;
    while s.len() < cols {
        s.push_str(WORDS[i % WORDS.len()]);
        s.push(' ');
        i += 3;
    }
    s.truncate(cols);
    s
}

/// Row `y` of a benchmark's screen, `cols` cells of words in one of eight
/// colors, which `k` shifts.
fn colored(y: usize, k: usize, cols: usize) -> String {
    format!("\x1b[3{}m{}", (y + k) % 8, words(y + k, cols))
}

/// A terminal of `cols` by `rows` cells for the benchmark `name`, every
/// row filled, with the margins and the screen its change needs.
fn screen(name: &str, cols: usize, rows: usize) -> Terminal {
    let mut t = Terminal::new(cols, rows, 1000);
    if name == "alternate" {
        t.input(b"\x1b[?1049h");
    }
    for y in 0..rows {
        t.input(format!("\x1b[{};1H{}", y + 1, colored(y, 0, cols)).as_bytes());
    }
    if name == "region" {
        // the margins leave the bottom row out, as a status line
        t.input(format!("\x1b[1;{}r", rows - 1).as_bytes());
    }
    t
}

/// Makes the change of the benchmark `name` for frame `k`. A line that
/// comes in is written one cell short of the right edge, so the cursor
/// never waits to wrap.
fn change(t: &mut Terminal, name: &str, cols: usize, rows: usize, k: usize) {
    let line = colored(k, k, cols - 1);
    let bytes = match name {
        "scroll" | "alternate" => format!("\x1b[{rows};1H\r\n{line}"),
        "region" => format!("\x1b[{};1H\r\n{line}", rows - 1),
        "il" => format!("\x1b[{};1H\x1b[L{line}", ROW + 1),
        "dl" => format!("\x1b[{};1H\x1b[M\x1b[{rows};1H{line}", ROW + 1),
        "one-row" => format!("\x1b[{};1H{}", ROW + 1, colored(ROW, k, cols)),
        "every-row" => (0..rows)
            .map(|y| format!("\x1b[{};1H{}", y + 1, colored(y, k, cols)))
            .collect(),
        _ => panic!("{name} is not a benchmark; they are {}", SCROLLS.join(", ")),
    };
    t.input(bytes.as_bytes());
}

/// The moves the scroll record holds after one change of the benchmark
/// `name`, as top row, bottom row, rows moved up, and whether the move is
/// of the whole main screen.
fn expected_moves(name: &str, rows: usize) -> Vec<(usize, usize, isize, bool)> {
    let bottom = rows - 1;
    match name {
        "scroll" => vec![(0, bottom, 1, true)],
        "region" => vec![(0, bottom - 1, 1, false)],
        "alternate" => vec![(0, bottom, 1, false)],
        "il" => vec![(ROW, bottom, -1, false)],
        "dl" => vec![(ROW, bottom, 1, false)],
        _ => Vec::new(),
    }
}

fn median(mut t: Vec<Duration>) -> f64 {
    t.sort();
    t[t.len() / 2].as_secs_f64() * 1e3
}

/// The medians of a frame's figures: milliseconds to draw it, of them
/// inside the GL and in the renderer's own work, and the draws and quads
/// it sent.
struct Figures {
    draw: f64,
    gl: f64,
    own: f64,
    draws: usize,
    quads: usize,
}

/// A frame's figures for the benchmark `name` over `frames` frames, on a
/// display of `w` by `h` pixels.
fn run(name: &str, (w, h): (u32, u32), frames: usize) -> Figures {
    let mut r = Renderer::new(Font::new(Unifont::new(CELL_H)), w, h, Config::default());
    let (cols, rows) = r.grid_size();
    let mut t = screen(name, cols, rows);
    let state = DrawState {
        cursor_on: true,
        background: t.palette().bg(),
        ..DrawState::default()
    };
    let context = vtium_platform::gpu::Context::software().expect("Mesa's llvmpipe");
    let mut gl = Timed::new(PlatformGl::new(context));
    let size = Size::new(w, h);
    let mut pipeline = Pipeline::new(&mut gl, size, GpuConfig::default()).expect("a pipeline");
    let buffers = [
        gl.create_frame(size).expect("a buffer"),
        gl.create_frame(size).expect("a buffer"),
    ];
    let want = expected_moves(name, rows);
    let mut since = Age::NEVER;
    let (mut draw, mut in_gl, mut own, mut draws, mut quads) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for n in 0..frames {
        if n > 0 {
            change(&mut t, name, cols, rows, n);
        }
        let frame = t.screen().frame(t.palette(), since);
        if n > 0 {
            let moves: Vec<_> = frame
                .moves()
                .expect("the scroll record holds the frame's moves")
                .map(|m| (m.top, m.bottom, m.n, m.counted))
                .collect();
            assert_eq!(moves, want, "{name}: the moves of frame {n}");
        }
        gl.take();
        // two buffers, each two frames old once both are drawn
        let age = if n < 2 { 0 } else { 2 };
        let start = Instant::now();
        r.draw_gpu(
            &mut gl,
            &mut pipeline,
            &frame,
            &buffers[n % 2],
            age,
            &state,
            &[],
        )
        .expect("a frame on the GPU path");
        let took = start.elapsed();
        let sent = gl.take();
        if n >= WARM {
            draw.push(took);
            in_gl.push(sent.0);
            own.push(took.saturating_sub(sent.0));
            draws.push(sent.1);
            quads.push(sent.2);
        }
        drop(frame);
        since = t.screen_mut().checkpoint();
    }
    let middle = |mut v: Vec<usize>| {
        v.sort_unstable();
        v[v.len() / 2]
    };
    Figures {
        draw: median(draw),
        gl: median(in_gl),
        own: median(own),
        draws: middle(draws),
        quads: middle(quads),
    }
}

fn main() {
    let mut frames = 60;
    let mut names = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--frames" {
            frames = args
                .next()
                .and_then(|n| n.parse().ok())
                .expect("--frames N");
        } else {
            assert!(
                SCROLLS.contains(&a.as_str()),
                "{a} is not a benchmark; they are {}",
                SCROLLS.join(", ")
            );
            names.push(a);
        }
    }
    assert!(frames > WARM, "--frames must be more than {WARM}");
    println!(
        "the GPU path on llvmpipe, two buffers, {frames} frames, medians of the last {}",
        frames - WARM
    );
    println!("benchmark   display    ms/frame  in GL ms  own ms  draws   quads");
    for name in SCROLLS {
        if !names.is_empty() && !names.iter().any(|n| n == name) {
            continue;
        }
        for display in DISPLAYS {
            let f = run(name, display, frames);
            let size = format!("{}×{}", display.0, display.1);
            println!(
                "{name:<11} {size:<9}  {:8.3}  {:8.3}  {:6.3}  {:5}  {:6}",
                f.draw, f.gl, f.own, f.draws, f.quads
            );
        }
    }
}
