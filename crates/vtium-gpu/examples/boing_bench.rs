//! vtium's Boing benchmark: what a frame shaped like vtium-demo's Boing
//! costs the GPU path, frame after frame, on Mesa's llvmpipe.
//!
//! Boing sends each frame as a new kitty picture of 320x240 opaque pixels
//! with the same id, placed in a box of cells that fills most of the
//! window, so the renderer scales it. The benchmark sends such a picture
//! each frame, through the image helper's reply as the picture benchmark in
//! vtium-render does, so the PNG decoder's time is left out. Under the
//! picture lies a grid filled with text, the case where each covered cell
//! has a glyph. It draws each frame through `Renderer::draw_gpu` on
//! llvmpipe into one of two buffers in memory, as tier 2's GPU path does.
//! It prints the medians of the time the renderer took to draw a frame,
//! the part of it spent inside the GL's calls, where llvmpipe draws on the
//! CPU, and the rest, the renderer's own work on the CPU, which a real GPU
//! leaves as it is. It also prints how many draws and quads a frame sent
//! to the GL. With `cpu` it draws the same frames through the CPU path into
//! a canvas in memory instead, for comparison.
//!
//! The screen is 160 by 50 cells of 8x16, 1280x800 pixels, as tier 3's
//! `gpu-1280x800` display, and the picture's box is 120 by 45 cells, 960x720
//! pixels: Boing's 4:3 view at its default fill of 0.9. With `blank` the
//! grid under the picture is blank, as Boing's own screen is.
//!
//! Run it with `cargo run --release -p vtium-gpu --example boing_bench --
//! [--frames N] [gpu|cpu] [blank]`. It sends 120 frames by default and
//! leaves the first 8 out of the median. Under `perf record` it shows where
//! a frame's time goes.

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

use std::time::{Duration, Instant};

use vtium_font::{Font, Unifont};
use vtium_gpu::PlatformGl;
use vtium_render::Rect;
use vtium_render::gpu::{
    Batch, Config as GpuConfig, Draw, DrawTarget, Error, Fence, Format, Gl, Limits, Pipeline,
    Program, Size, Source, Texture,
};
use vtium_render::{Canvas, Config, DrawState, Renderer};
use vtium_term::images::decode::{Payload, Reply};
use vtium_term::images::{Kitty, Switches};
use vtium_term::{Age, ImageString, Terminal};

const COLS: usize = 160;
const ROWS: usize = 50;
const CELL_W: u32 = 8;
const CELL_H: u32 = 16;
/// Boing's frames, at its default width.
const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;
/// The picture's box in cells: Boing's 4:3 view at a fill of 0.9.
const BOX: (usize, usize) = (120, 45);
/// Distinct frames the benchmark cycles through.
const DISTINCT: usize = 12;
/// Frames left out of the median while caches fill.
const WARM: usize = 8;

/// A terminal that offers kitty graphics and has an image helper, its grid
/// filled with text unless `blank`.
fn terminal(blank: bool) -> Terminal {
    let mut t = Terminal::new(COLS, ROWS, 0);
    t.screen_mut().set_image_limit(320 << 20);
    t.screen_mut()
        .set_image_cell(CELL_W, CELL_H)
        .expect("a cell");
    t.set_image_switches(Switches {
        sixel: false,
        kitty: true,
        iterm2: false,
    });
    t.set_image_handler(ImageString::Kitty, Some(Box::new(Kitty::default())));
    t.set_image_helper(true);
    if !blank {
        const TEXT: &[u8] =
            b"The quick brown fox jumps over the lazy dog; 0123456789 {}[]()<>=+-*/ ";
        for row in 0..ROWS {
            let line: Vec<u8> = (0..COLS)
                .map(|c| TEXT[(c + row * 7) % TEXT.len()])
                .collect();
            let color = format!("\x1b[{}H\x1b[3{}m", row + 1, 1 + row % 7);
            t.input(color.as_bytes());
            t.input(&line);
        }
        t.input(b"\x1b[0m");
    }
    t
}

/// Frame `n`'s pixels as the image helper hands them back: opaque,
/// premultiplied R, G, B, A bytes, a pattern that moves with `n`.
fn pixels(n: usize) -> Vec<u8> {
    let n = n as u32;
    (0..HEIGHT)
        .flat_map(|y| {
            (0..WIDTH).flat_map(move |x| {
                [
                    (x.wrapping_add(n * 7) & 0xff) as u8,
                    (y.wrapping_add(n * 3) & 0xff) as u8,
                    ((x ^ y).wrapping_add(n) & 0xff) as u8,
                    255,
                ]
            })
        })
        .collect()
}

/// The bytes Boing's frame `n` would send: the picture placed in [`BOX`]
/// at the cell `at`, the cursor left where it is.
fn sequence(n: usize, at: (usize, usize)) -> Vec<u8> {
    let path = format!("/usr/share/vtium-demo/boing/{n:03}.png");
    format!(
        "\x1b[?2026h\x1b[{};{}H\x1b_Ga=T,t=f,f=100,i=1,p=1,C=1,q=0,c={},r={};{}\x1b\\\x1b[?2026l",
        at.1,
        at.0,
        BOX.0,
        BOX.1,
        base64(path.as_bytes())
    )
    .into_bytes()
}

fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in bytes.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let v = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        for k in 0..4 {
            if k <= c.len() {
                s.push(char::from(A[(v >> (18 - 6 * k) & 63) as usize]));
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// Feeds `bytes` to `t`, answering the image helper's request with
/// `frame`'s pixels, and checks the picture was taken.
fn send(t: &mut Terminal, bytes: &[u8], frame: &[u8]) {
    let mut rest = bytes;
    while !rest.is_empty() {
        let n = t.input(rest);
        rest = &rest[n..];
        if t.take_image_request().is_some() {
            t.image_reply(Reply::Ok(Payload::Rgba {
                width: WIDTH,
                height: HEIGHT,
                data: frame.to_vec(),
            }));
        }
    }
    let replies = t.take_replies();
    assert!(
        replies.ends_with(b";OK\x1b\\"),
        "the frame was refused: {}",
        String::from_utf8_lossy(&replies)
    );
}

fn median(mut t: Vec<Duration>) -> f64 {
    t.sort();
    t[t.len() / 2].as_secs_f64() * 1e3
}

/// A GL that times each call it passes on to `gl`, and counts the draws
/// and the quads they send.
struct Timed<G> {
    gl: G,
    spent: Duration,
    draws: usize,
    quads: usize,
}

impl<G: Gl> Timed<G> {
    fn timed<T>(&mut self, call: impl FnOnce(&mut G) -> T) -> T {
        let start = Instant::now();
        let out = call(&mut self.gl);
        self.spent += start.elapsed();
        out
    }

    /// The time spent in calls, the draws and the quads since the last
    /// take.
    fn take(&mut self) -> (Duration, usize, usize) {
        let taken = (self.spent, self.draws, self.quads);
        (self.spent, self.draws, self.quads) = (Duration::ZERO, 0, 0);
        taken
    }
}

impl<G: Gl> Gl for Timed<G> {
    type Buffer = G::Buffer;

    fn limits(&self) -> Limits {
        self.gl.limits()
    }

    fn create_texture(&mut self, format: Format, size: Size) -> Result<Texture, Error> {
        self.timed(|gl| gl.create_texture(format, size))
    }

    fn fill_texture(
        &mut self,
        texture: &Texture,
        rect: Rect,
        pixels: &[u8],
        stride: usize,
    ) -> Result<(), Error> {
        self.timed(|gl| gl.fill_texture(texture, rect, pixels, stride))
    }

    fn create_volume(&mut self, side: u32, texels: &[u8]) -> Result<Texture, Error> {
        self.timed(|gl| gl.create_volume(side, texels))
    }

    fn free_texture(&mut self, texture: Texture) -> Result<(), Error> {
        self.timed(|gl| gl.free_texture(texture))
    }

    fn create_frame(&mut self, size: Size) -> Result<DrawTarget, Error> {
        self.timed(|gl| gl.create_frame(size))
    }

    fn import_buffer(&mut self, buffer: &Self::Buffer) -> Result<DrawTarget, Error> {
        self.timed(|gl| gl.import_buffer(buffer))
    }

    fn create_buffer(&mut self, size: Size) -> Result<DrawTarget, Error> {
        self.timed(|gl| gl.create_buffer(size))
    }

    fn free_target(&mut self, target: DrawTarget) -> Result<(), Error> {
        self.timed(|gl| gl.free_target(target))
    }

    fn compile(&mut self, source: &Source<'_>) -> Result<Program, Error> {
        self.timed(|gl| gl.compile(source))
    }

    fn free_program(&mut self, program: Program) -> Result<(), Error> {
        self.timed(|gl| gl.free_program(program))
    }

    fn clear(&mut self, target: &DrawTarget, rect: Rect, color: u32) -> Result<(), Error> {
        self.timed(|gl| gl.clear(target, rect, color))
    }

    fn draw(&mut self, draw: &Draw<'_>) -> Result<(), Error> {
        self.draws += 1;
        self.quads += draw.quads.len();
        self.timed(|gl| gl.draw(draw))
    }

    fn submit(&mut self, target: &DrawTarget) -> Result<Fence, Error> {
        self.timed(|gl| gl.submit(target))
    }

    fn wait(&mut self, fence: Fence) -> Result<(), Error> {
        self.timed(|gl| gl.wait(fence))
    }

    fn check(&mut self, batch: Batch) -> Result<(), Error> {
        self.timed(|gl| gl.check(batch))
    }

    fn read(&mut self, target: &DrawTarget, rect: Rect, out: &mut [u8]) -> Result<(), Error> {
        self.timed(|gl| gl.read(target, rect, out))
    }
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

/// A frame's figures over `frames` frames, on the GPU path or on the CPU
/// path.
fn run(frames: usize, gpu: bool, blank: bool) -> Figures {
    let mut t = terminal(blank);
    let (w, h) = (COLS as u32 * CELL_W, ROWS as u32 * CELL_H);
    let mut r = Renderer::new(Font::new(Unifont::new(CELL_H)), w, h, Config::default());
    assert_eq!(r.grid_size(), (COLS, ROWS), "the display holds the grid");
    let state = DrawState {
        background: t.palette().bg(),
        ..DrawState::default()
    };
    let at = ((COLS - BOX.0) / 2 + 1, (ROWS - BOX.1) / 2 + 1);
    let shown: Vec<Vec<u8>> = (0..DISTINCT).map(pixels).collect();
    let mut gl = gpu.then(|| {
        let context = vtium_platform::gpu::Context::software().expect("Mesa's llvmpipe");
        Timed {
            gl: PlatformGl::new(context),
            spent: Duration::ZERO,
            draws: 0,
            quads: 0,
        }
    });
    let size = Size::new(w, h);
    let mut on_gpu = gl.as_mut().map(|gl| {
        let pipeline = Pipeline::new(gl, size, GpuConfig::default()).expect("a pipeline");
        let buffers = [
            gl.create_frame(size).expect("a buffer"),
            gl.create_frame(size).expect("a buffer"),
        ];
        (pipeline, buffers)
    });
    let mut canvas = Canvas::new(w, h, 0);
    let mut since = Age::NEVER;
    let (mut draw, mut in_gl, mut own, mut draws, mut quads) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for n in 0..frames {
        send(&mut t, &sequence(n % DISTINCT, at), &shown[n % DISTINCT]);
        let frame = t.screen().frame(t.palette(), since);
        let start = Instant::now();
        let sent = match (gl.as_mut(), on_gpu.as_mut()) {
            (Some(gl), Some((pipeline, buffers))) => {
                gl.take();
                // two buffers, each two frames old once both are drawn
                let age = if n < 2 { 0 } else { 2 };
                let target = &buffers[n % 2];
                r.draw_gpu(gl, pipeline, &frame, target, age, &state, &[])
                    .expect("a frame on the GPU path");
                gl.take()
            }
            _ => {
                r.draw(&frame, &mut canvas, 1, &state);
                (Duration::ZERO, 0, 0)
            }
        };
        let took = start.elapsed();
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
    let mut frames = 120;
    let mut gpu = true;
    let mut blank = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--frames" => {
                frames = args
                    .next()
                    .and_then(|n| n.parse().ok())
                    .expect("--frames N")
            }
            "gpu" => gpu = true,
            "cpu" => gpu = false,
            "blank" => blank = true,
            _ => panic!("the arguments are --frames N, gpu or cpu, and blank"),
        }
    }
    assert!(frames > WARM, "--frames must be more than {WARM}");
    println!(
        "{WIDTH}x{HEIGHT} pictures in {}x{} cells on {COLS}x{ROWS} cells of {CELL_W}x{CELL_H}, {}, {frames} frames",
        BOX.0,
        BOX.1,
        if blank {
            "a blank grid"
        } else {
            "a grid of text"
        }
    );
    let f = run(frames, gpu, blank);
    if gpu {
        println!(
            "GPU path, medians: draw {:.3} ms a frame, {:.3} ms in the GL, {:.3} ms of the renderer's own; {} draws of {} quads",
            f.draw, f.gl, f.own, f.draws, f.quads
        );
    } else {
        println!("CPU path, median: draw {:.3} ms a frame", f.draw);
    }
}
