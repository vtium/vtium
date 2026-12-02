//! A spatial shader that reads its previous frame, on Mesa's llvmpipe
//! through EGL's software device. Its first clock frame reads its own
//! input in place of the history, and each frame after reads what the
//! frame before drew. A shader that reads its previous frame without
//! declaring it, or at a place, does not compile. A frame drawn in two
//! tiles matches the same frame drawn in one over 60 frames, the seam
//! included. Where llvmpipe or Mesa's EGL is missing, each test fails and
//! names the packages.
//!
//! References:
//! - ADR-1305 D2: `SPATIAL_PREV()` reads the shader's own output one frame back at the pixel it writes, an empty history reads as the shader's own input, and the history is tiled as the upright frame.
//! - ADR-1305 Verification, "The history across tiles".
#![cfg(feature = "filters")]

use std::path::Path;
use std::sync::Arc;

use vtium_gpu::PlatformGl;
use vtium_render::gpu::{
    Chain, Config, DrawTarget, Gl, Piece, Pipeline, Size, Spatial, Tick, Work, tiles,
};
use vtium_settings::vtlook::{self, Filter, Requires, Vtlook};

/// The color the frame is cleared to.
const BORDER: u32 = 0x0020_4080;

/// Ticks a 60 Hz refresh apart.
const REFRESH: u64 = 16_666_667;

fn llvmpipe(largest: u32) -> PlatformGl {
    match vtium_platform::gpu::Context::software() {
        Ok(gl) => {
            assert!(gl.renderer().contains("llvmpipe"), "{}", gl.renderer());
            PlatformGl::with_largest_texture(gl, largest)
        }
        Err(e) => panic!(
            "{e}. The GPU path's tests draw on Mesa's llvmpipe through EGL: install \
             libegl1, libegl-mesa0 and libgl1-mesa-dri (Debian, Ubuntu) or mesa (Arch)"
        ),
    }
}

/// The tick of clock frame `n`, a 60 Hz refresh after the one before.
fn tick(n: u32) -> Tick {
    match n.checked_sub(1) {
        None => Tick::first(0),
        Some(_) => Tick::new(u64::from(n) * REFRESH, n, REFRESH),
    }
}

/// The pixels of the frame `pipeline` presents into `target`, RGBA.
fn presented(gl: &mut PlatformGl, pipeline: &mut Pipeline, target: &DrawTarget) -> Vec<u8> {
    let size = pipeline.size();
    pipeline
        .frame(gl, &Work::new(BORDER, &[], &[]), target, 0)
        .unwrap();
    let mut out = vec![0u8; (size.width * size.height * 4) as usize];
    gl.read(target, size.rect(), &mut out).unwrap();
    out
}

/// A shader that halves its previous frame and adds a quarter, with the
/// header line `FEEDBACK` stands for, and `PREV` for how it reads the
/// history.
const HALVES: &str = r#"// halves.vtshader: its previous frame halved, for the history's tests.
#pragma vtium shader 1
#pragma vtium help "Halves its previous frame and adds a quarter."
#pragma vtium license MIT
#pragma vtium reach 0
#pragma vtium reads 1
FEEDBACK

vec4 apply(vec2 at) {
    vec4 p = PREV;
    return vec4(p.rgb * 0.5 + 0.25, 1.0);
}
"#;

/// The vtlook of the one shader `source`, built into the chain the console
/// draws at `size`.
fn chain(source: &str, size: Size) -> Spatial {
    let file = Path::new("/etc/vtium/shaders/halves.vtshader");
    let shader = vtlook::read_shader("halves", file, source.as_bytes()).unwrap();
    let look = Vtlook {
        name: "halving".to_owned(),
        file: Path::new("/etc/vtium/looks/halving.vtlook").to_path_buf(),
        requires: Requires::default(),
        spatial: vec![Filter {
            declaration: shader.declaration(),
            line: 2,
            values: Vec::new(),
            shader: Some(Arc::new(shader)),
        }],
        color: Vec::new(),
        planned: Vec::new(),
    };
    vtium_gpu::chain(&look, size.width, size.height).unwrap()
}

// The first clock frame after the history is made reads the shader's own
// input, the border, so it draws the border halved plus a quarter; each
// frame after reads the one before. Off the clock every frame reads its
// own input, and after a VT release the clock's next frame starts again
// from the border.
#[test]
fn a_feedback_shader_reads_its_own_input_first_and_its_previous_frame_after_on_llvmpipe() {
    const SIZE: Size = Size::new(32, 16);
    let mut gl = llvmpipe(u32::MAX);
    let source = HALVES
        .replace("FEEDBACK", "#pragma vtium feedback")
        .replace("PREV", "SPATIAL_PREV()");
    let spatial = chain(&source, SIZE);
    assert!(spatial.clocked());
    let mut pipeline = Pipeline::new(
        &mut gl,
        SIZE,
        Config {
            spatial: spatial.clone(),
            ..Config::default()
        },
    )
    .unwrap();
    assert_eq!(pipeline.spatial(), &spatial);
    let target = gl.create_buffer(SIZE).unwrap();
    // each channel of the frame after `c`, as 8 bits keep it
    let after = |c: [u8; 3]| c.map(|v| (f32::from(v) * 0.5 + 63.75).round() as u8);
    let first = after([0x20, 0x40, 0x80]);
    let pixel = |out: &[u8]| -> [u8; 3] {
        assert!(out.chunks(4).all(|p| p == &out[..4]), "{:?}", &out[..8]);
        [out[0], out[1], out[2]]
    };
    let near = |got: [u8; 3], want: [u8; 3]| got.iter().zip(want).all(|(&g, w)| g.abs_diff(w) <= 1);

    let mut want = first;
    for n in 0..4 {
        pipeline.set_tick(&mut gl, Some(tick(n))).unwrap();
        let got = pixel(&presented(&mut gl, &mut pipeline, &target));
        assert!(near(got, want), "frame {n}: {got:?}, not {want:?}");
        want = after(got);
    }
    pipeline.set_tick(&mut gl, None).unwrap();
    for _ in 0..2 {
        let got = pixel(&presented(&mut gl, &mut pipeline, &target));
        assert!(near(got, first), "off the clock: {got:?}");
    }
    pipeline.set_tick(&mut gl, Some(tick(0))).unwrap();
    pixel(&presented(&mut gl, &mut pipeline, &target));
    pipeline.release(&mut gl).unwrap();
    pipeline.set_tick(&mut gl, Some(tick(1))).unwrap();
    let got = pixel(&presented(&mut gl, &mut pipeline, &target));
    assert!(near(got, first), "after a release: {got:?}");
    gl.free_target(target).unwrap();
    pipeline.free(&mut gl).unwrap();
}

// A shader that reads its previous frame without the feedback line finds
// no `SPATIAL_PREV`, and one that reads it at a place passes the macro an
// argument it does not take: the driver refuses both, and the display
// draws the built-in vtlook with a note that names the shader.
#[test]
fn a_shader_that_reads_its_previous_frame_undeclared_or_at_a_place_does_not_compile_on_llvmpipe() {
    const SIZE: Size = Size::new(32, 16);
    for (line, prev) in [
        ("", "SPATIAL_PREV()"),
        ("#pragma vtium feedback", "SPATIAL_PREV(at)"),
    ] {
        let mut gl = llvmpipe(u32::MAX);
        let source = HALVES.replace("FEEDBACK", line).replace("PREV", prev);
        let mut pipeline = Pipeline::new(
            &mut gl,
            SIZE,
            Config {
                spatial: chain(&source, SIZE),
                ..Config::default()
            },
        )
        .unwrap();
        assert_eq!(pipeline.spatial(), &Spatial::None, "{line} {prev}");
        let notes = pipeline.take_notes();
        assert!(
            notes.len() == 1 && notes[0].contains("1 halves"),
            "{notes:?}"
        );
        pipeline.free(&mut gl).unwrap();
    }
}

/// A pattern that reads the time: a dim gradient across the frame, a
/// bright bar that moves 3 pixels a frame across it, and a row that moves
/// down a pixel a frame.
const PATTERN: &str = "vec4 apply(vec2 at) {
    vec4 c = SPATIAL_IN(at);
    float bar = abs(at.x - float((vtFrame * 3u) % 56u) - 0.5) < 2.0 ? 1.0 : 0.0;
    float row = abs(at.y - float(vtFrame % 24u) - 0.5) < 1.0 ? 0.8 : 0.0;
    vec3 base = vec3(at.x / 56.0, at.y / 24.0, 0.25) * 0.4;
    return vec4(max(base, vec3(bar, row, bar * 0.5)), c.a);
}
";

/// A blur a pixel around.
const BLUR: &str = "vec4 apply(vec2 at) {
    vec4 sum = SPATIAL_IN(at) * 2.0;
    sum += SPATIAL_IN(at + vec2(1.0, 0.0)) + SPATIAL_IN(at - vec2(1.0, 0.0));
    sum += SPATIAL_IN(at + vec2(0.0, 1.0)) + SPATIAL_IN(at - vec2(0.0, 1.0));
    return sum / 6.0;
}
";

/// An afterglow: the brighter of the pixel's input and its previous frame
/// dimmed, less a little so that it fades to black in 8 bits.
const AFTERGLOW: &str = "vec4 apply(vec2 at) {
    vec4 c = SPATIAL_IN(at);
    vec4 p = SPATIAL_PREV();
    return vec4(max(c.rgb, p.rgb * 0.85 - 2.0 / 255.0), c.a);
}
";

/// A sharpen a pixel around, which reads the history past the pixel it
/// writes.
const SHARPEN: &str = "vec4 apply(vec2 at) {
    vec4 c = SPATIAL_IN(at);
    vec4 around = SPATIAL_IN(at + vec2(1.0, 0.0)) + SPATIAL_IN(at - vec2(1.0, 0.0))
        + SPATIAL_IN(at + vec2(0.0, 1.0)) + SPATIAL_IN(at - vec2(0.0, 1.0));
    return vec4(clamp(c.rgb * 2.0 - around.rgb * 0.25, 0.0, 1.0), c.a);
}
";

/// The pattern, the blur and the afterglow in the pass that writes the
/// history, and the sharpen in present's, which reads it: a reach of 2.
fn glow_chain() -> Spatial {
    let piece = |name: &str, code: &str, reach: u32, reads: u32| {
        Piece::new(name, Arc::from(code), reach, reads, Vec::new()).unwrap()
    };
    Spatial::Chain(
        Chain::new(vec![
            piece("pattern", PATTERN, 0, 1).with_time(true),
            piece("blur", BLUR, 1, 5),
            piece("afterglow", AFTERGLOW, 0, 1).with_feedback(true),
            piece("sharpen", SHARPEN, 1, 5),
        ])
        .unwrap(),
    )
}

// With the largest texture held to 32 pixels, a display 56 wide draws in
// two tiles that overlap by twice the chain's reach. Over 60 clock frames,
// in which a bar crosses the seam several times and leaves its afterglow,
// each frame matches the same frame drawn in one tile within a level, the
// seam included: each tile reads and writes its own history, and writes
// the whole tile, overlap included, which the sharpen after it reads.
#[test]
fn a_frame_in_two_tiles_matches_one_tile_over_60_frames_of_an_afterglow_on_llvmpipe() {
    const SIZE: Size = Size::new(56, 24);
    let spatial = glow_chain();
    assert_eq!(spatial.reach(), 2);
    let two = tiles(SIZE, Size::new(32, 32), 4).unwrap();
    assert_eq!(two.len(), 2);
    let seam = two[1].owned.x;
    let mut one_gl = llvmpipe(u32::MAX);
    let mut two_gl = llvmpipe(32);
    let set_up = |gl: &mut PlatformGl| {
        let pipeline = Pipeline::new(
            gl,
            SIZE,
            Config {
                spatial: spatial.clone(),
                ..Config::default()
            },
        )
        .unwrap();
        assert_eq!(pipeline.spatial(), &spatial, "{:?}", pipeline);
        let target = gl.create_buffer(SIZE).unwrap();
        (pipeline, target)
    };
    let (mut one, one_target) = set_up(&mut one_gl);
    let (mut two, two_target) = set_up(&mut two_gl);
    let mut lit_at_seam = 0;
    for n in 0..60 {
        one.set_tick(&mut one_gl, Some(tick(n))).unwrap();
        two.set_tick(&mut two_gl, Some(tick(n))).unwrap();
        let want = presented(&mut one_gl, &mut one, &one_target);
        let got = presented(&mut two_gl, &mut two, &two_target);
        for (i, (g, w)) in got.iter().zip(&want).enumerate() {
            let px = i / 4;
            let (x, y) = (px % SIZE.width as usize, px / SIZE.width as usize);
            assert!(
                g.abs_diff(*w) <= 1,
                "frame {n}, pixel {x},{y} (the seam at {seam}): {:?}, not {:?}",
                &got[px * 4..px * 4 + 4],
                &want[px * 4..px * 4 + 4]
            );
        }
        let at_seam = (seam as usize - 1) * 4;
        if want[at_seam] > 0x80 {
            lit_at_seam += 1;
        }
    }
    // the bar and its afterglow crossed the seam
    assert!(lit_at_seam >= 3, "{lit_at_seam}");
    one_gl.free_target(one_target).unwrap();
    two_gl.free_target(two_target).unwrap();
    one.free(&mut one_gl).unwrap();
    two.free(&mut two_gl).unwrap();
}
