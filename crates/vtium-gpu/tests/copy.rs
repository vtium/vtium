//! The move pass's copy on Mesa's llvmpipe, through EGL's software device:
//! a rectangle copied from one upright frame into another, and a band of
//! a frame moved up or down through a scratch strip, land where the
//! stand-in GL puts them, pixel for pixel. The moves go up and down, by
//! less than half the band, so its rows overlap their own new places, and
//! by more, through a strip that takes the moved rows at once and through
//! one that takes them in pieces. Where llvmpipe or Mesa's EGL is missing,
//! each test fails and names the packages.
//!
//! References:
//! - ADR-1310 D5, "The move pass": one draw shifts the rows already composed, through a scratch strip.
//! - ADR-1310 Verification, "The GPU path moves what it composed".
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "a test fails by panicking, on sizes it chose"
)]

use vtium_gpu::PlatformGl;
use vtium_render::Rect;
use vtium_render::gpu::{DrawTarget, Gl, Size, StandIn, shift_band};

const SIZE: Size = Size::new(40, 30);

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

fn rect(x: u32, y: u32, width: u32, height: u32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// A frame of [`SIZE`] whose every pixel has its own color: each pixel
/// line cleared in runs of 4 pixels, `0xYYYYXX` from the line and the run.
fn patterned<G: Gl>(gl: &mut G) -> DrawTarget {
    let frame = gl.create_frame(SIZE).unwrap();
    for y in 0..SIZE.height {
        for x in (0..SIZE.width).step_by(4) {
            gl.clear(
                &frame,
                rect(x, y, 4.min(SIZE.width - x), 1),
                (y << 8) | (x / 4),
            )
            .unwrap();
        }
    }
    frame
}

/// The pixels of `frame` on llvmpipe, `0x00RRGGBB`.
fn read(gl: &mut PlatformGl, frame: &DrawTarget) -> Vec<u32> {
    let size = frame.size();
    let mut out = vec![0u8; (size.width * size.height * 4) as usize];
    gl.read(frame, size.rect(), &mut out).unwrap();
    out.chunks(4)
        .map(|p| u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2]))
        .collect()
}

/// The pixels of the stand-in's frame made `k`-th.
fn held(gl: &StandIn, k: usize) -> Vec<u32> {
    gl.frame_pixels(gl.frame_names()[k]).unwrap().1.to_vec()
}

/// `pixels` with `band` moved `by` lines down, or up when negative.
fn moved(pixels: &[u32], band: Rect, by: i32) -> Vec<u32> {
    let mut out = pixels.to_vec();
    let w = SIZE.width as usize;
    for y in band.y..band.y + band.height {
        let from = i64::from(y) - i64::from(by);
        if from < i64::from(band.y) || from >= i64::from(band.y + band.height) {
            continue;
        }
        for x in band.x..band.x + band.width {
            out[y as usize * w + x as usize] = pixels[from as usize * w + x as usize];
        }
    }
    out
}

#[test]
fn a_rectangle_copied_between_frames_lands_where_the_stand_in_puts_it() {
    let (src, at) = (rect(6, 4, 20, 9), (11, 17));
    let mut cpu = StandIn::new();
    let a = patterned(&mut cpu);
    let b = patterned(&mut cpu);
    cpu.copy_rect(&a, src, &b, at).unwrap();
    let want = held(&cpu, 1);
    let mut gpu = llvmpipe();
    let a = patterned(&mut gpu);
    let b = patterned(&mut gpu);
    gpu.copy_rect(&a, src, &b, at).unwrap();
    assert_eq!(read(&mut gpu, &b), want);
    // the copy read the first frame and left it as it was
    assert_eq!(read(&mut gpu, &a), held(&cpu, 0));
}

#[test]
fn a_band_moved_up_or_down_through_the_strip_lands_where_the_stand_in_puts_it() {
    let shifts = [
        (rect(4, 3, 24, 20), -3, 32),
        (rect(4, 3, 24, 20), 3, 32),
        (rect(0, 0, 40, 30), -12, 32),
        (rect(0, 0, 40, 30), 17, 32),
        (rect(2, 5, 30, 22), -2, 4),
        (rect(2, 5, 30, 22), 2, 4),
    ];
    for (band, by, strip_h) in shifts {
        let what = format!("{band:?} by {by} through {strip_h} lines");
        let mut cpu = StandIn::new();
        let frame = patterned(&mut cpu);
        let before = held(&cpu, 0);
        let strip = cpu.create_frame(Size::new(SIZE.width, strip_h)).unwrap();
        shift_band(&mut cpu, &frame, &strip, band, by).unwrap();
        let want = held(&cpu, 0);
        assert_eq!(want, moved(&before, band, by), "the stand-in: {what}");
        let mut gpu = llvmpipe();
        let frame = patterned(&mut gpu);
        let strip = gpu.create_frame(Size::new(SIZE.width, strip_h)).unwrap();
        shift_band(&mut gpu, &frame, &strip, band, by).unwrap();
        assert_eq!(read(&mut gpu, &frame), want, "llvmpipe: {what}");
    }
}
