//! A spatial shader that reads the time, on Mesa's llvmpipe through EGL's
//! software device: a shader whose header declares the time compiles with
//! present and reads each frame's tick, and the same shader without the
//! declaration does not compile, so the display draws the built-in vtlook
//! and the note for the log names the shader. Where llvmpipe or Mesa's
//! EGL is missing, each test fails and names the packages.
//!
//! References:
//! - ADR-1305 D1: `vtTime`, `vtFrame` and `vtTimeDelta`, which a shader that declares the time reads.
//! - ADR-1305 D2: a shader that uses the names without its time line does not compile, and the error names the shader.
#![cfg(feature = "filters")]

use std::path::Path;
use std::sync::Arc;

use vtium_gpu::PlatformGl;
use vtium_render::gpu::{Config, Gl, Pipeline, Size, Spatial, Tick, Work};
use vtium_settings::vtlook::{self, Filter, Requires, Vtlook};

/// The display the tests draw.
const SIZE: Size = Size::new(32, 16);

/// The color the frame is cleared to.
const BORDER: u32 = 0x0020_4080;

/// A shader that writes the tick as a color: the time's fraction in red,
/// the frame count in green and ten times the delta in blue. `TIME` stands
/// for its time line.
const SHADER: &str = r#"// roll.vtshader: the tick as a color, for the clock's tests.
#pragma vtium shader 1
#pragma vtium help "Shows the time, the frame and the delta as a color."
#pragma vtium license MIT
#pragma vtium reach 0
#pragma vtium reads 1
TIME

vec4 apply(vec2 at) {
    vec4 c = SPATIAL_IN(at);
    return vec4(fract(vtTime), float(vtFrame % 256u) / 255.0, vtTimeDelta * 10.0, c.a);
}
"#;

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

/// A vtlook whose one spatial filter is the shader `roll`, with its time
/// line when `time` says so, built into the chain the console draws.
fn chain(time: bool) -> Spatial {
    let source = SHADER.replace("TIME", if time { "#pragma vtium time" } else { "" });
    let file = Path::new("/etc/vtium/shaders/roll.vtshader");
    let shader = vtlook::read_shader("roll", file, source.as_bytes()).unwrap();
    assert_eq!(shader.time, time);
    let look = Vtlook {
        name: "rolling".to_owned(),
        file: Path::new("/etc/vtium/looks/rolling.vtlook").to_path_buf(),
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
    vtium_gpu::chain(&look, SIZE.width, SIZE.height).unwrap()
}

/// The pixel at the top left of the frame `pipeline` presents at `tick`
/// into a new buffer.
fn presented(gl: &mut PlatformGl, pipeline: &mut Pipeline, tick: Tick) -> [u8; 4] {
    pipeline.set_tick(gl, Some(tick)).unwrap();
    let target = gl.create_buffer(SIZE).unwrap();
    pipeline
        .frame(gl, &Work::new(BORDER, &[], &[]), &target, 0)
        .unwrap();
    let mut out = vec![0u8; (SIZE.width * SIZE.height * 4) as usize];
    gl.read(&target, SIZE.rect(), &mut out).unwrap();
    gl.free_target(target).unwrap();
    // every pixel reads the same tick
    assert!(out.chunks(4).all(|p| p == &out[..4]), "{:?}", &out[..8]);
    [out[0], out[1], out[2], out[3]]
}

/// Whether `got` is `want` within one level in each channel, the rounding
/// of a float to 8 bits.
fn near(got: [u8; 4], want: [u8; 4]) -> bool {
    got.iter().zip(want).all(|(&g, w)| g.abs_diff(w) <= 1)
}

// A shader that declares the time compiles with present and reads each
// frame's tick through the adapter: the time wrapped at the hour, the
// frame count and the delta. With no tick it reads the still tick.
#[test]
fn a_shader_that_declares_the_time_reads_each_ticks_time_frame_and_delta_on_llvmpipe() {
    let mut gl = llvmpipe();
    let spatial = chain(true);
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
    assert_eq!(pipeline.take_notes(), Vec::<String>::new());
    // 3600.25 s after the clock started, frame 7, 40 ms after the last
    let got = presented(
        &mut gl,
        &mut pipeline,
        Tick::new(3_600_250_000_000, 7, 40_000_000),
    );
    assert!(near(got, [64, 7, 102, 255]), "{got:?}");
    // 24 hours and 0.5 s, past the frame count's wrap
    let tick = Tick::new(86_400_500_000_000, u32::MAX, 0).next(86_400_520_000_000);
    let got = presented(&mut gl, &mut pipeline, tick);
    assert!(near(got, [133, 0, 51, 255]), "{got:?}");
    let got = presented(&mut gl, &mut pipeline, Tick::STILL);
    assert!(near(got, [0, 0, 0, 255]), "{got:?}");
    pipeline.free(&mut gl).unwrap();
}

// The same shader without its time line does not compile, since nothing
// defines the names it uses: the display draws the built-in vtlook, and
// the note for the log carries the driver's error and names the shader by
// its place in the chain, the number the driver's log gives its lines.
#[test]
fn a_shader_that_uses_the_time_without_declaring_it_does_not_compile_on_llvmpipe() {
    let mut gl = llvmpipe();
    let spatial = chain(false);
    assert!(!spatial.clocked());
    let mut pipeline = Pipeline::new(
        &mut gl,
        SIZE,
        Config {
            spatial,
            ..Config::default()
        },
    )
    .unwrap();
    assert_eq!(pipeline.spatial(), &Spatial::None);
    let notes = pipeline.take_notes();
    assert_eq!(notes.len(), 1, "{notes:?}");
    let note = &notes[0];
    assert!(
        note.contains("compiling the spatial filters failed"),
        "{note}"
    );
    assert!(note.contains("1 roll") && note.contains("vtTime"), "{note}");
    assert!(note.contains("1:"), "{note}");
    // the display draws the frame as the built-in vtlook does
    let got = presented(&mut gl, &mut pipeline, Tick::first(0));
    assert_eq!(got, [0x20, 0x40, 0x80, 255]);
    pipeline.free(&mut gl).unwrap();
}
