//! The adapter on Mesa's llvmpipe, through EGL's software device: what it
//! does with the errors the context reports. Where llvmpipe or Mesa's EGL
//! is missing, each test fails and names the packages; none passes without
//! having drawn. The console's tests draw frames through the adapter.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]

use vtium_render::gpu::{Input, InputKind, Quad, Value};

use super::*;

fn software() -> PlatformGl {
    match platform::Context::software() {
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

fn area(x: u32, y: u32, width: u32, height: u32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// Two textures of one draw, each read through the uniform the draw
/// names, with a uniform the driver drops set as a no-op, and quads at
/// the contract's attribute locations, in rows from the first in
/// memory.
#[test]
fn a_draws_inputs_and_quads_reach_the_program_through_the_adapter() {
    const VERT: &str = "#version 300 es
precision highp float;
precision highp int;
layout(location = 0) in ivec4 quad_dst;
layout(location = 1) in uvec4 quad_src;
layout(location = 2) in uvec4 quad_params;
uniform vec2 target_size;
out vec2 src_at;
flat out uvec4 params;
void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
    vec2 at = vec2(quad_dst.xy) + corner * vec2(quad_dst.zw);
    gl_Position = vec4(at / target_size * 2.0 - 1.0, 0.0, 1.0);
    src_at = vec2(quad_src.xy) + corner * vec2(quad_src.zw);
    params = quad_params;
}
";
    const FRAG: &str = "#version 300 es
precision highp float;
precision highp int;
uniform highp sampler2D reds;
uniform highp sampler2D greens;
uniform float dropped;
in vec2 src_at;
flat in uvec4 params;
out vec4 color;
void main() {
    ivec2 at = ivec2(src_at);
    float blue = float(params.x) / 255.0;
    color = vec4(texelFetch(reds, at, 0).r, texelFetch(greens, at, 0).r, blue, 1.0);
}
";
    let mut gl = software();
    let inputs = [
        Input {
            name: "target_size",
            kind: InputKind::Vec2,
        },
        Input {
            name: "reds",
            kind: InputKind::Texture,
        },
        Input {
            name: "greens",
            kind: InputKind::Texture,
        },
        Input {
            name: "dropped",
            kind: InputKind::Float,
        },
    ];
    let program = gl
        .compile(&Source {
            vertex: &[VERT],
            fragment: &[FRAG],
            inputs: &inputs,
        })
        .unwrap();
    let reds = gl.create_texture(Format::R8, Size::new(2, 2)).unwrap();
    gl.fill_texture(&reds, area(0, 0, 2, 2), &[10, 20, 30, 40], 2)
        .unwrap();
    let greens = gl.create_texture(Format::R8, Size::new(2, 2)).unwrap();
    gl.fill_texture(&greens, area(0, 0, 2, 2), &[50, 60, 70, 80], 2)
        .unwrap();
    let target = gl.create_frame(Size::new(2, 2)).unwrap();
    // the top row from one quad, the bottom from another, each with its
    // own blue
    let quads = [
        Quad {
            dst: [0, 0, 2, 1],
            src: [0, 0, 2, 1],
            params: [100, 0, 0, 0],
        },
        Quad {
            dst: [0, 1, 2, 1],
            src: [0, 1, 2, 1],
            params: [200, 0, 0, 0],
        },
    ];
    gl.draw(&Draw {
        target: &target,
        program: &program,
        inputs: &[
            ("greens", Value::Texture(&greens, Filter::Nearest)),
            ("target_size", Value::Vec2([2.0, 2.0])),
            ("reds", Value::Texture(&reds, Filter::Nearest)),
            ("dropped", Value::Float(1.0)),
        ],
        quads: &quads,
        blend: Blend::Replace,
        scissor: None,
    })
    .unwrap();
    gl.check(Batch::Draws).unwrap();
    let mut out = [0u8; 16];
    gl.read(&target, area(0, 0, 2, 2), &mut out).unwrap();
    assert_eq!(
        out,
        [
            10, 50, 100, 255, 20, 60, 100, 255, 30, 70, 200, 255, 40, 80, 200, 255
        ]
    );
    gl.free_target(target).unwrap();
    gl.free_texture(reds).unwrap();
    gl.free_texture(greens).unwrap();
    gl.free_program(program).unwrap();
    assert!(gl.uniforms.is_empty());
    gl.check(Batch::Uploads).unwrap();
}

/// A finish returns only once the GPU has done the work sent before it.
/// A fence made after a slow draw, which sends the draw to the GPU, has
/// passed when the finish returns, asked without waiting. A finish that
/// returned at once would find llvmpipe still drawing.
///
/// References:
/// - ADR-1304 D16: the frame-rate floor's run times each frame between two finishes.
#[test]
fn a_finish_returns_after_the_gl_work_sent_before_it() {
    const VERT: &str = "#version 300 es
precision highp float;
precision highp int;
layout(location = 0) in ivec4 quad_dst;
uniform vec2 target_size;
void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
    vec2 at = vec2(quad_dst.xy) + corner * vec2(quad_dst.zw);
    gl_Position = vec4(at / target_size * 2.0 - 1.0, 0.0, 1.0);
}
";
    // a loop whose length is a uniform, so the compiler cannot fold it
    const FRAG: &str = "#version 300 es
precision highp float;
precision highp int;
uniform int spins;
out vec4 color;
void main() {
    float acc = gl_FragCoord.x * 0.001 + gl_FragCoord.y;
    for (int i = 0; i < spins; i++) {
        acc = fract(sin(acc * 12.9898 + float(i)) * 43758.5453);
    }
    color = vec4(acc, acc, acc, 1.0);
}
";
    const SIDE: u32 = 512;
    let mut gl = software();
    assert!(gl.gl.fence_syncs(), "llvmpipe makes fence syncs");
    let inputs = [
        Input {
            name: "target_size",
            kind: InputKind::Vec2,
        },
        Input {
            name: "spins",
            kind: InputKind::Int,
        },
    ];
    let program = gl
        .compile(&Source {
            vertex: &[VERT],
            fragment: &[FRAG],
            inputs: &inputs,
        })
        .unwrap();
    let target = gl.create_frame(Size::new(SIDE, SIDE)).unwrap();
    let side = i32::try_from(SIDE).unwrap();
    gl.draw(&Draw {
        target: &target,
        program: &program,
        inputs: &[
            ("target_size", Value::Vec2([512.0, 512.0])),
            ("spins", Value::Int(SPINS)),
        ],
        quads: &[Quad {
            dst: [0, 0, side, side],
            src: [0, 0, 0, 0],
            params: [0, 0, 0, 0],
        }],
        blend: Blend::Replace,
        scissor: None,
    })
    .unwrap();
    // the fence after the draw, made on the context beside the ledger
    let fence = gl.gl.submit().unwrap();
    gl.finish().unwrap();
    assert!(
        gl.gl.passed(fence).unwrap(),
        "the GPU passed the draw's fence when the finish returned"
    );
    gl.gl.wait(fence).unwrap();
    gl.check(Batch::Frame).unwrap();
    gl.free_target(target).unwrap();
    gl.free_program(program).unwrap();
}

/// The iterations of the slow draw's loop for each pixel.
const SPINS: i32 = 2000;

#[test]
fn a_shader_the_driver_refuses_is_a_compile_error_with_its_log() {
    let mut gl = software();
    let e = gl
        .compile(&Source {
            vertex: &["#version 300 es\nvoid main() { gl_Position = vec4(0.0); }\n"],
            fragment: &["#version 300 es\nvoid main() { nonsense; }\n"],
            inputs: &[],
        })
        .unwrap_err();
    assert_eq!(e.kind, ErrorKind::Compile);
    assert!(e.detail.contains("nonsense"), "{e}");
    assert_eq!(gl.ledger().live(), (0, 0, 0));
}

/// A lost context or out of memory that the context reports inside one
/// of the ledger's calls leaves every later call refused, as one from a
/// check does.
#[test]
fn a_lost_context_or_out_of_memory_inside_a_call_fails_every_later_call() {
    for raised in [
        platform::ErrorKind::ContextLost,
        platform::ErrorKind::OutOfMemory,
    ] {
        let mut gl = software();
        gl.raise(raised);
        let e = gl.create_texture(Format::R8, Size::new(1, 1)).unwrap_err();
        assert_eq!(e.kind, kind(raised), "{e}");
        let e = gl.create_frame(Size::new(1, 1)).unwrap_err();
        assert_eq!(e.kind, ErrorKind::ContextLost, "after {raised:?}");
    }
}

#[test]
fn a_gl_error_a_check_finds_names_its_batch() {
    let mut gl = software();
    // past the largest texture, made on the context beside the ledger:
    // GL_INVALID_VALUE, which only a check reads
    let past = gl.limits().texture.saturating_add(1);
    gl.gl
        .create_texture(platform::TextureFormat::R8, past, 1)
        .unwrap();
    let e = gl.check(Batch::Uploads).unwrap_err();
    assert_eq!(
        (e.kind, e.batch),
        (ErrorKind::Gl, Some(Batch::Uploads)),
        "{e}"
    );
    gl.check(Batch::Frame).unwrap();
}

/// A lost context and an out-of-memory error from the context's check
/// both leave every later call refused, reaching no GL; any other GL
/// error does not.
#[test]
fn a_lost_context_or_out_of_memory_from_check_fails_every_later_call() {
    for raised in [
        platform::ErrorKind::ContextLost,
        platform::ErrorKind::OutOfMemory,
    ] {
        let mut gl = software();
        gl.raise(raised);
        let e = gl.check(Batch::Frame).unwrap_err();
        assert_eq!((e.kind, e.batch), (kind(raised), Some(Batch::Frame)), "{e}");
        let e = gl.create_texture(Format::R8, Size::new(1, 1)).unwrap_err();
        assert_eq!(e.kind, ErrorKind::ContextLost, "after {raised:?}");
        assert_eq!(
            gl.check(Batch::Frame).unwrap_err().kind,
            ErrorKind::ContextLost
        );
    }
    let mut gl = software();
    gl.raise(platform::ErrorKind::Gl(0x0501));
    assert_eq!(gl.check(Batch::Draws).unwrap_err().kind, ErrorKind::Gl);
    gl.create_texture(Format::R8, Size::new(1, 1)).unwrap();
    gl.check(Batch::Uploads).unwrap();
}
