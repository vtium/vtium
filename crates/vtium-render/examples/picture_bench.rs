//! vtium-render's picture benchmark: what a video player's kitty frames
//! cost the CPU path, frame after frame, as vtium-demo's player sends them.
//!
//! The player sends each frame as a new picture with the same kitty id,
//! wrapped in a synchronized update: `ESC [ ? 2026 h`, the cursor moved to
//! the picture's cell, `ESC _ G a=T,t=f,f=100,i=31337,p=1,C=1,q=0;<path>
//! ESC \`, then `ESC [ ? 2026 l`, and it waits for vtium's answer before it
//! sends the next. The benchmark sends those bytes to a terminal that
//! offers kitty graphics and has an image helper. It answers each request
//! for the file with the frame's pixels already decoded, as the image
//! helper does once it has read the PNG, so the PNG decoder's time is left
//! out: it is the same whatever size the picture is drawn at. It then draws
//! the terminal's frame through the CPU path into a canvas in memory and
//! takes the frame's checkpoint, as the console does after each frame.
//!
//! Each run sends 384x216 frames on a screen of 160 by 45 cells of 8x16,
//! 1280x720 pixels, once at the picture's own size and once placed in a
//! box of 96 by 27 cells with `c` and `r`, so the renderer scales it to
//! 768x432, twice its size. It prints, for each, the median time the
//! terminal took to read a frame's bytes and store the picture, the median
//! time the renderer took to draw the frame, and the frames a second those
//! two times allow.
//!
//! Run it with `cargo run --release -p vtium-render --features images
//! --example picture_bench -- [--frames N] [own|2x]`. It sends 120 frames
//! by default and leaves the first 8 out of the medians. With `own` or
//! `2x` it runs that case alone, so a counter such as `perf stat`'s
//! measures one case: the difference between two runs of different
//! lengths is what the extra frames cost.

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
use vtium_render::{Canvas, Config, DrawState, Renderer};
use vtium_term::images::decode::{Payload, Reply};
use vtium_term::images::{Kitty, Switches};
use vtium_term::{Age, ImageString, Terminal};

const COLS: usize = 160;
const ROWS: usize = 45;
const CELL_W: u32 = 8;
const CELL_H: u32 = 16;
/// The demo's frames.
const WIDTH: u32 = 384;
const HEIGHT: u32 = 216;
/// Distinct frames the benchmark cycles through, as the demo's loop does.
const DISTINCT: usize = 12;
/// Frames left out of the medians while caches fill.
const WARM: usize = 8;

/// A terminal that offers kitty graphics and has an image helper.
fn terminal() -> Terminal {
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
    t
}

/// Frame `n`'s pixels as the image helper hands them back: opaque,
/// premultiplied R, G, B, A bytes, a gradient that moves with `n`.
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

/// The bytes the player sends for frame `n`: the picture at its own size,
/// or with `boxed`, placed in a box of `boxed` columns and rows.
fn sequence(n: usize, at: (usize, usize), boxed: Option<(usize, usize)>) -> Vec<u8> {
    let path = format!("/usr/share/vtium-demo/video/{n:03}.png");
    let size = boxed.map_or(String::new(), |(c, r)| format!(",c={c},r={r}"));
    format!(
        "\x1b[?2026h\x1b[{};{}H\x1b_Ga=T,t=f,f=100,i=31337,p=1,C=1,q=0{size};{}\x1b\\\x1b[?2026l",
        at.1,
        at.0,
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
/// `frame`'s pixels, and checks the player's answer came back.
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

/// The median milliseconds a frame takes to read and to draw over
/// `frames` frames, the picture placed in a box of `boxed` cells or at its
/// own size.
fn run(frames: usize, boxed: Option<(usize, usize)>) -> (f64, f64) {
    let mut t = terminal();
    let (w, h) = (COLS as u32 * CELL_W, ROWS as u32 * CELL_H);
    let mut r = Renderer::new(Font::new(Unifont::new(CELL_H)), w, h, Config::default());
    assert_eq!(r.grid_size(), (COLS, ROWS), "the display holds the grid");
    let mut canvas = Canvas::new(w, h, 0);
    let state = DrawState {
        background: t.palette().bg(),
        ..DrawState::default()
    };
    let (bc, br) = boxed.unwrap_or((
        WIDTH.div_ceil(CELL_W) as usize,
        HEIGHT.div_ceil(CELL_H) as usize,
    ));
    let at = ((COLS - bc) / 2 + 1, (ROWS - br - 2) / 2 + 1);
    let shown: Vec<Vec<u8>> = (0..DISTINCT).map(pixels).collect();
    let mut since = Age::NEVER;
    let (mut read, mut draw) = (Vec::new(), Vec::new());
    for n in 0..frames {
        let bytes = sequence(n % DISTINCT, at, boxed);
        let start = Instant::now();
        send(&mut t, &bytes, &shown[n % DISTINCT]);
        let sent = Instant::now();
        let frame = t.screen().frame(t.palette(), since);
        r.draw(&frame, &mut canvas, 1, &state);
        drop(frame);
        since = t.screen_mut().checkpoint();
        if n >= WARM {
            read.push(sent - start);
            draw.push(sent.elapsed());
        }
    }
    (median(read), median(draw))
}

fn main() {
    let mut frames = 120;
    let mut only = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--frames" => {
                frames = args
                    .next()
                    .and_then(|n| n.parse().ok())
                    .expect("--frames N")
            }
            "own" | "2x" => only = Some(a),
            _ => panic!("the arguments are --frames N, and own or 2x"),
        }
    }
    assert!(frames > WARM, "--frames must be more than {WARM}");
    println!(
        "{WIDTH}x{HEIGHT} frames on {COLS}x{ROWS} cells of {CELL_W}x{CELL_H}, {frames} frames"
    );
    println!("case          read ms  draw ms  frames a second");
    let own = (
        WIDTH.div_ceil(CELL_W) as usize,
        HEIGHT.div_ceil(CELL_H) as usize,
    );
    for (name, label, boxed) in [
        ("own", "own size", None),
        ("2x", "2x with c/r", Some((own.0 * 2, own.1 * 2))),
    ] {
        if only.as_ref().is_some_and(|o| o != name) {
            continue;
        }
        let (read, draw) = run(frames, boxed);
        let fps = 1e3 / (read + draw);
        println!("{label:<12} {read:8.3} {draw:8.3}  {fps:8.1}");
    }
}
