//! The second, desktop OpenGL context on a real GL: Mesa's llvmpipe through
//! EGL's software device, and the machine's GPU through each render node
//! that opens. A desktop program compiles from desktop GLSL with no
//! `#version` line, lists the uniforms it reads, and draws over a frame of
//! the ES context that it reads through an EGL image, decoded to linear
//! light, into another frame that the ES context then reads back. A shader
//! the driver refuses is a compile error, and a chain that holds it draws
//! without the vtlook's filters. Where llvmpipe or Mesa's EGL is missing,
//! each test fails and names the packages.
//!
//! References:
//! - ADR-1304 D20, "desktop GL syntax compiled as desktop GLSL", "the handoff between the two contexts", "what the linked program says the shader uses" and "where the decode happens".
//! - ADR-1304 D6: a refused compile puts the display on the built-in vtlook.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a test fails by panicking, on sizes it chose"
)]

use vtium_gpu::PlatformGl;
use vtium_render::Rect;
use vtium_render::gpu::{
    Active, DesktopDraw, DrawTarget, ErrorKind, Filter, Gl, InputKind, Size, Value,
};

const SIZE: Size = Size::new(24, 8);

/// The desktop vertex shader vtium-render's passes draw with.
const VERT: &str = include_str!("../../vtium-render/src/gpu/glsl/desktop.vert");

/// The contexts the tests run on: llvmpipe first, then one on each render
/// node of the machine that sets a context up.
fn contexts() -> Vec<PlatformGl> {
    let soft = match vtium_platform::gpu::Context::software() {
        Ok(gl) => {
            assert!(gl.renderer().contains("llvmpipe"), "{}", gl.renderer());
            PlatformGl::new(gl)
        }
        Err(e) => panic!(
            "{e}. The GPU path's tests draw on Mesa's llvmpipe through EGL: install \
             libegl1, libegl-mesa0 and libgl1-mesa-dri (Debian, Ubuntu) or mesa (Arch)"
        ),
    };
    let mut out = vec![soft];
    for n in 128..136 {
        let node = format!("/dev/dri/renderD{n}");
        if let Ok(gl) = vtium_platform::gpu::Context::on_render_node(node.as_ref()) {
            out.push(PlatformGl::new(gl));
        }
    }
    out
}

/// Checks that `gl` holds no texture, target or program, where the
/// ledger is in reach: the crate's `test-hooks` feature gives it.
fn holds_nothing(gl: &PlatformGl) {
    #[cfg(feature = "test-hooks")]
    assert_eq!(gl.ledger().live(), (0, 0, 0));
    let _ = gl;
}

fn rect(x: u32, y: u32, width: u32, height: u32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// A frame of [`SIZE`]: black on the left third, gray 0x80 in the middle,
/// white on the right, and a red top row, so that a draw that turns the
/// frame shows.
fn input<G: Gl>(gl: &mut G) -> DrawTarget {
    let frame = gl.create_frame(SIZE).unwrap();
    gl.clear(&frame, rect(0, 0, 8, 8), 0x0000_0000).unwrap();
    gl.clear(&frame, rect(8, 0, 8, 8), 0x0080_8080).unwrap();
    gl.clear(&frame, rect(16, 0, 8, 8), 0x00ff_ffff).unwrap();
    gl.clear(&frame, rect(0, 0, 24, 1), 0x00ff_0000).unwrap();
    frame
}

/// Every pixel of `frame`, RGBA8 rows from the top.
fn pixels<G: Gl>(gl: &mut G, frame: &DrawTarget) -> Vec<[u8; 4]> {
    let mut out = vec![0u8; (SIZE.width * SIZE.height * 4) as usize];
    gl.read(frame, SIZE.rect(), &mut out).unwrap();
    out.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]).collect()
}

fn at(p: &[[u8; 4]], x: u32, y: u32) -> [u8; 4] {
    p[(y * SIZE.width + x) as usize]
}

/// Draws the desktop shader `fragment` from a frame made by [`input`] into
/// a new frame, and gives the new frame's pixels and the uniforms the
/// program reads.
fn drawn(gl: &mut PlatformGl, fragment: &str, filter: Filter) -> (Vec<[u8; 4]>, Vec<Active>) {
    let from = input(gl);
    let to = gl.create_frame(SIZE).unwrap();
    let (program, active) = gl.desktop_compile(VERT, fragment).unwrap();
    gl.desktop_draw(&DesktopDraw {
        target: &to,
        program: &program,
        input: ("iChannel0", from.texture().unwrap(), filter),
        values: &[("iResolution", Value::Vec3([24.0, 8.0, 1.0]))],
    })
    .unwrap();
    let out = pixels(gl, &to);
    gl.free_desktop_program(program).unwrap();
    gl.free_target(from).unwrap();
    gl.free_target(to).unwrap();
    (out, active)
}

/// Desktop GLSL that ES refuses: an int literal where a float is needed,
/// and a `{}` initializer.
const INVERT: &str = r"
uniform sampler2D iChannel0;
out vec4 fragColor;
void main() {
    vec3 one[1] = { vec3(1) };
    vec4 c = texelFetch(iChannel0, ivec2(gl_FragCoord.xy), 0);
    fragColor = vec4(one[0] - c.rgb, 1);
}
";

/// The sRGB encoding of linear light, as vtium's shaders write it.
const IDENTITY: &str = r"
uniform sampler2D iChannel0;
uniform vec3 iResolution;
out vec4 fragColor;
vec3 encode(vec3 c) {
    return mix(c * 12.92, 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c));
}
void main() {
    vec4 c = texture(iChannel0, gl_FragCoord.xy / iResolution.xy);
    fragColor = vec4(encode(c.rgb), c.a);
}
";

// A shader that inverts the colors changes the pixels read back, in linear
// light: black reads white, white black, and gray 0x80, 0.216 in linear
// light, reads 0.784, 200 in 8 bits. Its desktop syntax compiles, and the
// top row stays the top row.
#[test]
fn a_desktop_shader_that_inverts_changes_the_pixels_read_back() {
    for mut gl in contexts() {
        assert_eq!(gl.desktop_version(), None);
        let (p, active) = drawn(&mut gl, INVERT, Filter::Nearest);
        let version = gl.desktop_version().unwrap();
        eprintln!("{}: desktop {version}", gl.context().renderer());
        assert_eq!(at(&p, 0, 4), [255, 255, 255, 255], "{version}");
        assert_eq!(at(&p, 20, 4), [0, 0, 0, 255], "{version}");
        let gray = at(&p, 12, 4);
        assert!(gray[..3].iter().all(|&c| c.abs_diff(200) <= 1), "{gray:?}");
        assert_eq!(at(&p, 0, 0), [0, 255, 255, 255], "{version}");
        // the shader reads no iResolution, which is not listed
        let names: Vec<&str> = active.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["iChannel0"]);
        holds_nothing(&gl);
    }
}

// The input reaches the shader as linear light, decoded before the GPU's
// blend: a shader that encodes what it reads gives the frame back within a
// level, where an undecoded read would brighten gray 0x80 to 0xbc.
#[test]
fn a_desktop_shader_reads_its_input_as_linear_light() {
    for mut gl in contexts() {
        let (p, active) = drawn(&mut gl, IDENTITY, Filter::Linear);
        let want = [[0, 0, 0, 255], [128, 128, 128, 255], [255, 255, 255, 255]];
        for (x, want) in [4, 12, 20].into_iter().zip(want) {
            let got = at(&p, x, 4);
            assert!(
                got.iter().zip(want).all(|(&g, w)| g.abs_diff(w) <= 1),
                "{x}: {got:?}"
            );
        }
        let kinds: Vec<(&str, Option<InputKind>)> =
            active.iter().map(|a| (a.name.as_str(), a.kind)).collect();
        assert!(kinds.contains(&("iResolution", Some(InputKind::Vec3))));
        assert!(kinds.contains(&("iChannel0", Some(InputKind::Texture))));
    }
}

// The linked program lists what the shader reads: a name inside a branch
// the preprocessor removes is not read, an array is listed once with its
// length up to the last element read, and a sampler other than the
// input's reads black, (0, 0, 0, 1), through `texture` and `texelFetch`.
#[test]
fn the_linked_program_lists_what_the_shader_reads_and_another_sampler_reads_black() {
    let shader = r"
uniform sampler2D iChannel0;
uniform sampler2D iChannel1;
uniform float iTime;
uniform vec3 iPalette[256];
uniform mat4 own;
out vec4 fragColor;
void main() {
    vec4 c = texelFetch(iChannel1, ivec2(0), 0) * texture(iChannel1, gl_FragCoord.xy / 8.0);
#if 0
    c.r += iTime;
#endif
    // all three are 0, and the compiler cannot know it
    fragColor = c + vec4(iPalette[255], 0) + own[0];
    if (texelFetch(iChannel0, ivec2(0), 0).a > 2.0) {
        fragColor = vec4(1);
    }
}
";
    for mut gl in contexts() {
        let (p, mut active) = drawn(&mut gl, shader, Filter::Nearest);
        assert!(
            p.iter().all(|&c| c == [0, 0, 0, 255]),
            "{:?}",
            at(&p, 20, 4)
        );
        active.sort_by(|a, b| a.name.cmp(&b.name));
        let listed: Vec<(&str, Option<InputKind>, u32)> = active
            .iter()
            .map(|a| (a.name.as_str(), a.kind, a.count))
            .collect();
        assert_eq!(
            listed,
            [
                ("iChannel0", Some(InputKind::Texture), 1),
                ("iChannel1", Some(InputKind::Texture), 1),
                ("iPalette", Some(InputKind::Vec3), 256),
                ("own", None, 1),
            ]
        );
    }
}

// A shader the driver refuses is a compile error that carries the driver's
// log, and a value of another kind than the uniform the shader reads is
// refused before the draw. Neither leaves anything behind.
#[test]
fn a_refused_desktop_shader_is_a_compile_error_with_the_drivers_log() {
    for mut gl in contexts() {
        let e = gl
            .desktop_compile(
                VERT,
                "out vec4 fragColor;\nvoid main() { fragColor = nope; }\n",
            )
            .unwrap_err();
        assert_eq!(e.kind, ErrorKind::Compile);
        assert!(e.detail.contains("nope"), "{}", e.detail);
        let from = input(&mut gl);
        let to = gl.create_frame(SIZE).unwrap();
        let (program, _) = gl.desktop_compile(VERT, IDENTITY).unwrap();
        let e = gl
            .desktop_draw(&DesktopDraw {
                target: &to,
                program: &program,
                input: ("iChannel0", from.texture().unwrap(), Filter::Linear),
                values: &[("iResolution", Value::Float(1.0))],
            })
            .unwrap_err();
        assert_eq!(e.kind, ErrorKind::Misuse);
        // the draw reads no texture it draws into
        let e = gl
            .desktop_draw(&DesktopDraw {
                target: &to,
                program: &program,
                input: ("iChannel0", to.texture().unwrap(), Filter::Linear),
                values: &[],
            })
            .unwrap_err();
        assert_eq!(e.kind, ErrorKind::Misuse);
        gl.free_desktop_program(program).unwrap();
        gl.free_target(from).unwrap();
        gl.free_target(to).unwrap();
        holds_nothing(&gl);
    }
}

#[cfg(feature = "filters")]
mod pipeline {
    use std::sync::Arc;

    use vtium_render::gpu::{Chain, Config, Piece, Pipeline, Spatial, Work};

    use super::*;

    /// The pixel at the top left of the frame `pipeline` presents into a
    /// new buffer over a black border.
    fn presented(gl: &mut PlatformGl, pipeline: &mut Pipeline) -> [u8; 4] {
        let target = gl.create_buffer(SIZE).unwrap();
        pipeline
            .frame(gl, &Work::new(0, &[], &[]), &target, 0)
            .unwrap();
        let p = pixels(gl, &target);
        gl.free_target(target).unwrap();
        assert!(p.iter().all(|&c| c == p[0]), "{:?}", &p[..2]);
        p[0]
    }

    fn ghostty(code: &str) -> Config {
        Config {
            spatial: Spatial::Chain(
                Chain::new(vec![Piece::ghostty("invert", Arc::from(code)).unwrap()]).unwrap(),
            ),
            ..Config::default()
        }
    }

    // A chain that holds a shader in Ghostty's dialect draws it through the
    // desktop context: the black frame presents white. One the driver
    // refuses draws the built-in vtlook, black, and the note says why.
    #[test]
    fn a_ghostty_pass_draws_through_the_desktop_context_or_falls_back() {
        for mut gl in contexts() {
            let mut p = Pipeline::new(&mut gl, SIZE, Config::default()).unwrap();
            assert_eq!(presented(&mut gl, &mut p), [0, 0, 0, 255]);
            p.free(&mut gl).unwrap();

            let mut p = Pipeline::new(&mut gl, SIZE, ghostty(INVERT)).unwrap();
            assert!(p.take_notes().is_empty());
            assert!(matches!(p.spatial(), Spatial::Chain(_)));
            assert_eq!(presented(&mut gl, &mut p), [255, 255, 255, 255]);
            let read: Vec<(&str, Vec<&str>)> = p
                .desktop_uniforms()
                .into_iter()
                .map(|(n, a)| (n, a.iter().map(|a| a.name.as_str()).collect()))
                .collect();
            assert_eq!(read, [("invert", vec!["iChannel0"])]);
            assert!(!p.clocked());
            p.free(&mut gl).unwrap();

            let refused = "out vec4 fragColor;\nvoid main() { fragColor = nope; }\n";
            let mut p = Pipeline::new(&mut gl, SIZE, ghostty(refused)).unwrap();
            assert_eq!(p.spatial(), &Spatial::None);
            let notes = p.take_notes();
            assert!(
                notes.len() == 1 && notes[0].contains("1 invert") && notes[0].contains("nope"),
                "{notes:?}"
            );
            assert_eq!(presented(&mut gl, &mut p), [0, 0, 0, 255]);
            p.free(&mut gl).unwrap();
            holds_nothing(&gl);
        }
    }

    // The linked program decides the clock: a shader that reads `iTime`
    // draws on the clock, and one that names it only inside a branch the
    // preprocessor removes does not.
    #[test]
    fn the_linked_program_decides_whether_a_ghostty_pass_draws_on_the_clock() {
        let reads = |read: &str| {
            format!(
                "uniform float iTime;\nout vec4 fragColor;\nvoid main() {{\n{read}\n    fragColor = vec4(t);\n}}\n"
            )
        };
        let time = reads("    float t = fract(iTime);");
        let removed = reads("    float t = 0.0;\n#if 0\n    t = iTime;\n#endif");
        for mut gl in contexts() {
            for (code, clocked) in [(&time, true), (&removed, false)] {
                let p = Pipeline::new(&mut gl, SIZE, ghostty(code)).unwrap();
                assert!(matches!(p.spatial(), Spatial::Chain(_)));
                assert_eq!(p.clocked(), clocked, "{code}");
                p.free(&mut gl).unwrap();
            }
        }
    }
}
