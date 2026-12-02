//! The GPU path's move pass on Mesa's llvmpipe, through EGL's software
//! device: after random scrolls, scrolls inside margins, scrolls on the
//! alternate screen, inserts and deletes of lines, reverse indexes,
//! writes and pictures, with the pointer's arrow over the rows, each frame on the GPU
//! path matches the CPU path's whole redraw of the same screen, byte for
//! byte, at each of the four turns. Where llvmpipe or Mesa's EGL is
//! missing, the test fails and names the packages.
//!
//! References:
//! - ADR-1310 D5, "The move pass": one draw shifts the rows already composed, then only the rows that came in and the cells that changed compose.
//! - ADR-1310 Verification, "The GPU path moves what it composed".
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "a test fails by panicking, on sizes it chose"
)]

use vtium_font::{Font, Unifont};
use vtium_gpu::PlatformGl;
use vtium_render::gpu::{Config as GpuConfig, Gl, Pipeline, Size};
use vtium_render::{Canvas, Config, DrawState, Orientation, Renderer};
use vtium_term::images::{Kitty, Switches};
use vtium_term::{Age, ImageString, Terminal};

/// 25 by 9 cells of 8x16 inside a border, upright.
const UPRIGHT: (u32, u32) = (206, 150);

fn llvmpipe() -> PlatformGl {
    match vtium_platform::gpu::Context::software() {
        Ok(gl) => {
            assert!(gl.renderer().contains("llvmpipe"), "{}", gl.renderer());
            PlatformGl::new(gl)
        }
        Err(e) => panic!(
            "{e}. The GPU path's tests draw on Mesa's llvmpipe through EGL: install \
             libegl1, libegl-mesa0 and libgl1-mesa-dri (Debian, Ubuntu) or mesa (Arch)"
        ),
    }
}

/// Row `y`'s text, `cols` long, in one of eight colors on one of eight
/// backgrounds.
fn line(y: usize, cols: usize) -> String {
    let text: String = (0..cols)
        .map(|x| char::from(b'a' + ((x * 7 + y * 3) % 26) as u8))
        .collect();
    format!("\x1b[3{};4{}m{text}\x1b[m", y % 8, (y / 3) % 8)
}

/// A pseudo-random number below `n`, from `seed`.
fn below(seed: &mut u64, n: usize) -> usize {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*seed >> 33) as usize % n
}

/// A kitty picture of two opaque cells, one above the other, 8x32 pixels
/// of one color from `k`, at the cursor, which it leaves where it was. A
/// move of a range of rows can cut it at the range's edge.
fn picture(k: usize) -> String {
    let px = [(k * 40 % 256) as u8, 96, 128, 255].repeat(8 * 32);
    let mut b64 = String::new();
    for c in px.chunks(3) {
        let byte = |i: usize| u32::from(c.get(i).copied().unwrap_or(0));
        let n = byte(0) << 16 | byte(1) << 8 | byte(2);
        for i in 0..=c.len() {
            let v = (n >> (18 - 6 * i)) & 63;
            b64.push(char::from(
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"[v as usize],
            ));
        }
        for _ in c.len()..3 {
            b64.push('=');
        }
    }
    format!(
        "\x1b_Ga=T,f=32,s=8,v=32,i={},C=1,q=2,m=0;{b64}\x1b\\",
        k + 1
    )
}

/// One step's bytes on a screen `cols` by `rows`: a move of rows, a row
/// written, a picture placed, or the alternate screen entered or left.
fn step(seed: &mut u64, k: usize, cols: usize, rows: usize) -> String {
    let l = line(k + 40, cols - 1);
    let at = below(seed, rows - 2) + 2;
    match below(seed, 10) {
        0 | 1 => format!("\x1b[{rows};1H\r\n{l}"),
        2 => format!("\x1b[{at};{rows}r\x1b[{rows};1H\r\n{l}\x1b[r"),
        3 => format!("\x1b[2;{at}r\x1b[2;1H\x1bM{l}\x1b[r"),
        4 => format!("\x1b[{at};1H\x1b[{}L{l}", below(seed, 3) + 1),
        5 => format!("\x1b[{at};1H\x1b[{}M\x1b[{rows};1H{l}", below(seed, 3) + 1),
        6 => format!("\x1b[1;1H\x1bM{l}"),
        7 => format!("\x1b[{at};1H{}", line(k + 70, cols)),
        8 => format!("\x1b[{at};{}H{}", below(seed, cols) + 1, picture(k)),
        _ => ["\x1b[?1049h", "\x1b[?1049l"][below(seed, 2)].to_owned(),
    }
}

#[test]
fn each_frame_after_moves_on_llvmpipe_is_the_cpu_paths_whole_redraw() {
    let font = || Font::new(Unifont::new(16));
    for orientation in [
        Orientation::Normal,
        Orientation::Right,
        Orientation::UpsideDown,
        Orientation::Left,
    ] {
        let (w, h) = match orientation {
            Orientation::Right | Orientation::Left => (UPRIGHT.1, UPRIGHT.0),
            _ => UPRIGHT,
        };
        let size = Size::new(w, h);
        let config = Config {
            orientation,
            ..Config::default()
        };
        let mut gpu = Renderer::new(font(), w, h, config);
        let (cols, rows) = gpu.grid_size();
        let mut term = Terminal::new(cols, rows, 100);
        term.screen_mut().set_image_limit(1 << 20);
        term.screen_mut().set_image_cell(8, 16).unwrap();
        term.set_image_switches(Switches {
            sixel: false,
            kitty: true,
            iterm2: false,
        });
        term.set_image_handler(ImageString::Kitty, Some(Box::new(Kitty::default())));
        for y in 0..rows {
            term.input(format!("\x1b[{};1H{}", y + 1, line(y, cols)).as_bytes());
        }
        let mut gl = llvmpipe();
        let mut pipeline = Pipeline::new(&mut gl, size, GpuConfig::default()).unwrap();
        let buffers = [
            gl.create_frame(size).unwrap(),
            gl.create_frame(size).unwrap(),
        ];
        let mut out = vec![0u8; (w * h * 4) as usize];
        let (mut since, mut seed, mut pictured) = (Age::NEVER, 0x9e37_79b9_u64, 0);
        for n in 0..60 {
            if n > 0 {
                for _ in 0..=below(&mut seed, 2) {
                    let bytes = step(&mut seed, n, cols, rows);
                    term.input(bytes.as_bytes());
                }
            }
            // the arrow stands still for a few frames, then moves
            let pointer = (n / 4 % 3 == 0).then(|| ((n as u32 * 37) % w, (n as u32 * 53) % h));
            let state = DrawState {
                cursor_on: true,
                background: term.palette().bg(),
                pointer,
                ..DrawState::default()
            };
            let frame = term.screen().frame(term.palette(), since);
            // two buffers, each two frames old once both hold a frame
            let (k, age) = (n % 2, if n < 2 { 0 } else { 2 });
            gpu.draw_gpu(
                &mut gl,
                &mut pipeline,
                &frame,
                &buffers[k],
                age,
                &state,
                &[],
            )
            .unwrap();
            drop(frame);
            since = term.screen_mut().checkpoint();
            gl.read(&buffers[k], size.rect(), &mut out).unwrap();
            // the CPU path draws the same screen whole on a new renderer
            let mut whole = Renderer::new(font(), w, h, config);
            let mut canvas = Canvas::new(w, h, 0);
            let frame = term.screen().frame(term.palette(), Age::NEVER);
            whole.draw(&frame, &mut canvas, 0, &state);
            let differ: Vec<(u32, u32)> = (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    let i = ((y * w + x) * 4) as usize;
                    let p = u32::from(out[i]) << 16
                        | u32::from(out[i + 1]) << 8
                        | u32::from(out[i + 2]);
                    canvas.pixel(x, y) != Some(p)
                })
                .collect();
            // the pictures' pixels end in 60 80, which no color of text has
            pictured += usize::from(canvas.pixels().iter().any(|p| p & 0xffff == 0x6080));
            assert!(
                differ.is_empty(),
                "{orientation:?}, frame {n}: {} pixels differ, the first at {:?}",
                differ.len(),
                differ.first()
            );
        }
        assert!(pictured > 0, "{orientation:?}: no frame showed a picture");
    }
}
