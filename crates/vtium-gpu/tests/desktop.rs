//! The second, desktop OpenGL context on a real GL: Mesa's llvmpipe through
//! EGL's software device, and the machine's GPU through each render node
//! that opens. A desktop program compiles from desktop GLSL that starts
//! with the `#version` line the context's version calls for, lists the
//! uniforms it reads, and draws over a frame of the ES context that it reads
//! through an EGL image, decoded to linear light, into another frame that
//! the ES context then reads back. A shader in Ghostty's dialect, as the
//! translation gives it, sees Ghostty's contract: its input bottom row
//! first and `gl_FragCoord` from the bottom left, while the frame it draws
//! comes back top row first. A shader the driver refuses is a compile error,
//! and a chain that holds it draws without the vtlook's filters. Where
//! llvmpipe or Mesa's EGL is missing, each test fails and names the
//! packages.
//!
//! References:
//! - ADR-1304 D20, its note of 2026-12-08: vtium intercepts nothing of a Ghostty shader's code, and the GL side turns the frame over and back.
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
/// white on the right, a red top row and a green bottom row, so that a
/// draw that turns the frame shows.
fn input<G: Gl>(gl: &mut G) -> DrawTarget {
    let frame = gl.create_frame(SIZE).unwrap();
    gl.clear(&frame, rect(0, 0, 8, 8), 0x0000_0000).unwrap();
    gl.clear(&frame, rect(8, 0, 8, 8), 0x0080_8080).unwrap();
    gl.clear(&frame, rect(16, 0, 8, 8), 0x00ff_ffff).unwrap();
    gl.clear(&frame, rect(0, 0, 24, 1), 0x00ff_0000).unwrap();
    gl.clear(&frame, rect(0, 7, 24, 1), 0x0000_ff00).unwrap();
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
    let (program, linked) = gl.desktop_compile(VERT, fragment).unwrap();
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
    (out, linked.actives)
}

/// The lines that start a shader in `gl`'s desktop context, as
/// vtium-settings' `Version::for_context` chooses them.
fn version_lines(gl: &mut PlatformGl) -> &'static str {
    let v = gl.desktop_version().unwrap();
    match (v.major, v.minor) {
        (5.., _) | (4, 3..) => "#version 430 core\n",
        (4, 2) => "#version 420 core\n",
        _ if v.pack_420 => {
            "#version 330 core\n#extension GL_ARB_shading_language_420pack : enable\n"
        }
        _ => panic!("the desktop context compiles no Ghostty GLSL: {v:?}"),
    }
}

/// `code`, a whole shader but for its `#version` line, with the line `gl`'s
/// desktop context calls for.
fn versioned(gl: &mut PlatformGl, code: &str) -> String {
    [version_lines(gl), code].concat()
}

/// The text a translation puts between its version lines and the author's
/// file: Ghostty's uniforms and the prelude.
const HEAD: &str = include_str!("ghostty/head.glsl");
/// The `main()` that a translation with an encoded output ends with.
const MAIN: &str = include_str!("ghostty/main-encoded.glsl");

/// `code`, a file in Ghostty's dialect, translated for `gl`'s desktop
/// context as vtium-settings' `translate` joins it, with an encoded output:
/// the version lines, the head, `#line 1`, the file and `main()`.
fn translated(gl: &mut PlatformGl, code: &str) -> String {
    [version_lines(gl), HEAD, "#line 1\n", code, "\n", MAIN].concat()
}

/// Desktop GLSL that ES refuses: an int literal where a float is needed,
/// and a `{}` initializer.
const INVERT: &str = r"uniform sampler2D iChannel0;
out vec4 fragColor;
void main() {
    vec3 one[1] = { vec3(1) };
    vec4 c = texelFetch(iChannel0, ivec2(gl_FragCoord.xy), 0);
    fragColor = vec4(one[0] - c.rgb, 1);
}
";

// A shader that inverts the colors changes the pixels read back, in linear
// light: black reads white, white black, and gray 0x80, 0.216 in linear
// light, reads 0.784, 200 in 8 bits. Its desktop syntax compiles, and the
// top row stays the top row.
#[test]
fn a_desktop_shader_that_inverts_changes_the_pixels_read_back() {
    for mut gl in contexts() {
        let desktop = gl.desktop_version().unwrap();
        let version = desktop.version;
        eprintln!("{}: desktop {version}", gl.context().renderer());
        let invert = versioned(&mut gl, INVERT);
        let (p, active) = drawn(&mut gl, &invert, Filter::Nearest);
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

/// Draws `program` from `from` into `to`.
fn draw_into(
    gl: &mut PlatformGl,
    program: &vtium_render::gpu::DesktopProgram,
    from: &DrawTarget,
    to: &DrawTarget,
) -> Result<(), vtium_render::gpu::Error> {
    gl.desktop_draw(&DesktopDraw {
        target: to,
        program,
        input: ("iChannel0", from.texture().unwrap(), Filter::Nearest),
        values: &[],
    })
}

// Each fence of a desktop draw's handoff goes into the commands of the
// context it follows: the first into the ES context's, after the commands
// that drew the input, and the second into the desktop context's, after
// its draw. That holds for a draw that shares new textures with the
// desktop context, as the first draw and each after a resize do, and for
// one that finds them shared already. The desktop context sees the input
// as the ES context last drew it, and each draw leaves no fence behind.
#[test]
fn each_fence_of_the_handoff_follows_the_context_it_is_made_for() {
    for mut gl in contexts() {
        let live = gl.context().live_syncs();
        let start = live.get();
        let invert = versioned(&mut gl, INVERT);
        let (program, _) = gl.desktop_compile(VERT, &invert).unwrap();
        let first = (input(&mut gl), gl.create_frame(SIZE).unwrap());
        let second = (input(&mut gl), gl.create_frame(SIZE).unwrap());
        for (k, (from, to)) in [&first, &second].into_iter().enumerate() {
            let _ = gl.context().fences_in_es();
            draw_into(&mut gl, &program, from, to).unwrap();
            assert_eq!(gl.context().fences_in_es(), [true, false], "draw {k}");
            assert_eq!(live.get(), start, "draw {k}");
            let p = pixels(&mut gl, to);
            assert_eq!(at(&p, 0, 4), [255, 255, 255, 255], "draw {k}");
            assert_eq!(at(&p, 20, 4), [0, 0, 0, 255], "draw {k}");
        }
        // the first pair again, already shared, the input drawn white and
        // the output red since the last draw
        let (from, to) = &first;
        gl.clear(from, SIZE.rect(), 0x00ff_ffff).unwrap();
        gl.clear(to, SIZE.rect(), 0x00ff_0000).unwrap();
        let _ = gl.context().fences_in_es();
        draw_into(&mut gl, &program, from, to).unwrap();
        assert_eq!(gl.context().fences_in_es(), [true, false]);
        assert_eq!(live.get(), start);
        let p = pixels(&mut gl, to);
        assert!(p.iter().all(|&c| c == [0, 0, 0, 255]), "{:?}", at(&p, 0, 0));
        gl.free_desktop_program(program).unwrap();
        for (from, to) in [first, second] {
            gl.free_target(from).unwrap();
            gl.free_target(to).unwrap();
        }
        holds_nothing(&gl);
    }
}

// A desktop draw that fails part way, at any step that makes one of the
// two contexts current, leaves no fence behind: one that fails after the
// ES context's fence, or after the desktop context's, destroys it. The
// draw that then goes through draws as any other.
#[cfg(feature = "test-hooks")]
#[test]
fn a_desktop_draw_that_fails_part_way_leaves_no_fence_behind() {
    let raised = vtium_platform::gpu::ErrorKind::Gl(0x0502);
    for mut gl in contexts() {
        let live = gl.context().live_syncs();
        let start = live.get();
        let invert = versioned(&mut gl, INVERT);
        let (program, _) = gl.desktop_compile(VERT, &invert).unwrap();
        let (from, to) = (input(&mut gl), gl.create_frame(SIZE).unwrap());
        // how many fences each failed draw made before it failed
        let mut fenced = Vec::new();
        let mut calls = 0;
        loop {
            assert!(calls < 16, "no draw went past the raised error");
            gl.raise_after(calls, raised);
            let _ = gl.context().fences_in_es();
            let drawn = draw_into(&mut gl, &program, &from, &to);
            let made = gl.context().fences_in_es().len();
            if drawn.is_ok() {
                break;
            }
            assert_eq!(live.get(), start, "a draw failed after {calls} steps");
            fenced.push(made);
            calls += 1;
        }
        assert!(fenced.contains(&1) && fenced.contains(&2), "{fenced:?}");
        assert_eq!(live.get(), start);
        // the draw that went through let every step it took through, so
        // the raised error waits for the next call
        assert!(gl.finish().is_err());
        let p = pixels(&mut gl, &to);
        assert_eq!(at(&p, 0, 4), [255, 255, 255, 255]);
        gl.free_desktop_program(program).unwrap();
        gl.free_target(from).unwrap();
        gl.free_target(to).unwrap();
        holds_nothing(&gl);
    }
}

/// A file in Ghostty's dialect that writes its pixel as `READ` reads it.
const READS: &str =
    "void mainImage(out vec4 c, in vec2 f) { vec2 uv = f / iResolution.xy; c = READ; }";

// A shader in Ghostty's dialect that writes what
// `texture(iChannel0, f / iResolution.xy)` reads gives the frame back
// within a level, not turned over: the draw hands the frame over bottom row
// first and turns the output back. The input reaches the shader as linear
// light, decoded before the GPU's blend, and the translation's `main()`
// encodes what the shader writes; an undecoded read would brighten gray
// 0x80 to 0xbc.
#[test]
fn a_pass_through_shader_gives_the_frame_back_unflipped() {
    for mut gl in contexts() {
        let from = {
            let from = input(&mut gl);
            let p = pixels(&mut gl, &from);
            gl.free_target(from).unwrap();
            p
        };
        let shader = translated(&mut gl, &READS.replace("READ", "texture(iChannel0, uv)"));
        let (p, active) = drawn(&mut gl, &shader, Filter::Linear);
        for (k, (got, want)) in p.iter().zip(&from).enumerate() {
            assert!(
                got.iter().zip(want).all(|(&g, &w)| g.abs_diff(w) <= 1),
                "pixel {k}: {got:?}, the frame holds {want:?}"
            );
        }
        assert_eq!(at(&p, 12, 4)[..3], [128, 128, 128]);
        let kinds: Vec<(&str, Option<InputKind>)> =
            active.iter().map(|a| (a.name.as_str(), a.kind)).collect();
        assert!(kinds.contains(&("iResolution", Some(InputKind::Vec3))));
        assert!(kinds.contains(&("iChannel0", Some(InputKind::Texture))));
    }
}

// `texelFetch` at the fragment's pixel, `textureGrad` at its center with
// gradients of a pixel and of a tenth of the frame, and `textureLod` at
// level 3 read what `texture` reads: the input holds one level and its
// filter reads no mipmap, so no read finds another level, and all agree
// pixel for pixel.
#[test]
fn texel_fetch_and_texture_grad_read_what_texture_reads() {
    let reads = [
        "texture(iChannel0, uv)",
        "texelFetch(iChannel0, ivec2(f), 0)",
        "textureGrad(iChannel0, uv, vec2(1.0 / iResolution.x, 0), vec2(0, 1.0 / iResolution.y))",
        "textureGrad(iChannel0, uv, vec2(0.1, 0), vec2(0, 0.1))",
        "textureLod(iChannel0, uv, 3.0)",
    ];
    for mut gl in contexts() {
        let drawn: Vec<Vec<[u8; 4]>> = reads
            .iter()
            .map(|r| {
                let shader = translated(&mut gl, &READS.replace("READ", r));
                drawn(&mut gl, &shader, Filter::Linear).0
            })
            .collect();
        for (r, p) in reads.iter().zip(&drawn).skip(1) {
            assert_eq!(p, &drawn[0], "{r}");
        }
    }
}

// The shader sees Ghostty's contract: `iChannel0` holds the frame's bottom
// row first, and `gl_FragCoord` counts from the bottom left. A shader that
// writes row 0 of its input everywhere writes the frame's bottom row,
// green. One that writes `f.y / iResolution.y` comes out brightest at the
// top of vtium's frame and darkest at its bottom, each row darker than the
// one above it.
#[test]
fn the_shader_sees_the_frame_bottom_row_first() {
    let row_0 =
        "void mainImage(out vec4 c, in vec2 f) { c = texelFetch(iChannel0, ivec2(f.x, 0), 0); }";
    let rising = "void mainImage(out vec4 c, in vec2 f) { c = vec4(f.y / iResolution.y); }";
    for mut gl in contexts() {
        let shader = translated(&mut gl, row_0);
        let (p, _) = drawn(&mut gl, &shader, Filter::Nearest);
        assert!(
            p.iter().all(|&c| c == [0, 255, 0, 255]),
            "{:?}",
            at(&p, 0, 0)
        );
        let shader = translated(&mut gl, rising);
        let (p, _) = drawn(&mut gl, &shader, Filter::Nearest);
        let rows: Vec<u8> = (0..8).map(|y| at(&p, 5, y)[0]).collect();
        assert!(rows.windows(2).all(|w| w[0] > w[1]), "{rows:?}");
        // row 0, the top, is 7.5 / 8 of the way up, encoded
        assert!(rows[0].abs_diff(248) <= 1, "{rows:?}");
    }
}

// The linked program lists what the shader reads: a name inside a branch
// the preprocessor removes is not read, an array is listed once with its
// length up to the last element read, and a sampler other than the
// input's reads black, (0, 0, 0, 1), through `texture` and `texelFetch`.
#[test]
fn the_linked_program_lists_what_the_shader_reads_and_another_sampler_reads_black() {
    let shader = r"uniform sampler2D iChannel0;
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
        let shader = versioned(&mut gl, shader);
        let (p, mut active) = drawn(&mut gl, &shader, Filter::Nearest);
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
        let refused = versioned(
            &mut gl,
            "out vec4 fragColor;\nvoid main() { fragColor = nope; }\n",
        );
        let e = gl.desktop_compile(VERT, &refused).unwrap_err();
        assert_eq!(e.kind, ErrorKind::Compile);
        assert!(e.detail.contains("nope"), "{}", e.detail);
        let from = input(&mut gl);
        let to = gl.create_frame(SIZE).unwrap();
        let shader = translated(&mut gl, &READS.replace("READ", "texture(iChannel0, uv)"));
        let (program, _) = gl.desktop_compile(VERT, &shader).unwrap();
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

    /// A vtlook whose one filter, `invert`, is `code`, a file in Ghostty's
    /// dialect, translated for `gl`'s desktop context.
    fn ghostty(gl: &mut PlatformGl, code: &str) -> Config {
        let code = translated(gl, code);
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

            let invert = "void mainImage(out vec4 c, in vec2 f) {\n    c = vec4(1.0 - texelFetch(iChannel0, ivec2(f), 0).rgb, 1.0);\n}";
            let config = ghostty(&mut gl, invert);
            let mut p = Pipeline::new(&mut gl, SIZE, config).unwrap();
            assert!(p.take_notes().is_empty());
            assert!(matches!(p.spatial(), Spatial::Chain(_)));
            assert_eq!(presented(&mut gl, &mut p), [255, 255, 255, 255]);
            let read: Vec<(&str, Vec<&str>)> = p
                .desktop_linked()
                .into_iter()
                .map(|(n, l)| (n, l.actives.iter().map(|a| a.name.as_str()).collect()))
                .collect();
            assert_eq!(read, [("invert", vec!["iChannel0"])]);
            assert!(!p.clocked());
            p.free(&mut gl).unwrap();

            let config = ghostty(
                &mut gl,
                "void mainImage(out vec4 c, in vec2 f) { c = nope; }",
            );
            let mut p = Pipeline::new(&mut gl, SIZE, config).unwrap();
            assert_eq!(p.spatial(), &Spatial::None);
            let notes = p.take_notes();
            assert!(
                notes.len() == 1 && notes[0].contains("invert") && notes[0].contains("nope"),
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
            format!("void mainImage(out vec4 c, in vec2 f) {{\n{read}\n    c = vec4(t);\n}}")
        };
        let time = reads("    float t = fract(iTime);");
        let removed = reads("    float t = 0.0;\n#if 0\n    t = iTime;\n#endif");
        for mut gl in contexts() {
            for (code, clocked) in [(&time, true), (&removed, false)] {
                let config = ghostty(&mut gl, code);
                let p = Pipeline::new(&mut gl, SIZE, config).unwrap();
                assert!(matches!(p.spatial(), Spatial::Chain(_)));
                assert_eq!(p.clocked(), clocked, "{code}");
                p.free(&mut gl).unwrap();
            }
        }
    }
}
