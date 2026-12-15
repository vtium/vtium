//! The Ghostty screens (ADR-1304 D20): each draws its author's file byte
//! for byte, and on Mesa's llvmpipe a translation report other than the
//! pinned one, or a file the driver refuses, is an error, never a drawing
//! of the built-in vtlook passed off as the shader's.
#![cfg(feature = "gpu")]

use vtium_font::{Sha256, sha256_hex};
use vtium_tier2::draw::{FontKind, Screen};
use vtium_tier2::gpu::{self, SHADERS};
use vtium_tier2::screens::{GPU_ONLY, Ghostty, GpuOnly, Judge};

/// The SHA-256 of each Ghostty file the screens draw, by its shader's
/// name: the author's file in hackrdotsh/ghostty-shaders at
/// 6b3e4d1c88e62989e5fa626a9fa59b4a8664ce6f, byte for byte.
const SHA256: &[(&str, &str)] = &[
    (
        "crt",
        "a963689b984b204bf300db7b3b66e79be7d174d2860b42e800e4399c202c07dd",
    ),
    (
        "vhs",
        "bf0f3e4ecfc32c733dc4fb6faf06e1cf433cae8972150e3637de1ae27b17bbe8",
    ),
];

/// Each Ghostty screen with its shader.
fn cases() -> Vec<(&'static GpuOnly, &'static Ghostty)> {
    GPU_ONLY
        .iter()
        .filter_map(|c| match c.judge {
            Judge::Ghostty(g) => Some((c, g)),
            _ => None,
        })
        .collect()
}

/// `case`'s screen drawn through `shader` in place of its own, in the
/// built-in unifont in place of DejaVu Sans Mono. A planted shader is an
/// error at the display's set-up, whatever the font, and no pixel is
/// judged, so the test needs none of the fonts `make tier2-fonts` fetches
/// and runs wherever the workspace's tests run. `make tier2` draws each
/// screen in its own font, against its baseline.
fn with(case: &GpuOnly, shader: Ghostty) -> GpuOnly {
    GpuOnly {
        screen: Screen {
            font: FontKind::Unifont,
            ..case.screen
        },
        judge: Judge::Ghostty(Box::leak(Box::new(shader))),
    }
}

#[test]
fn each_ghostty_screen_draws_its_author_s_file_unchanged() {
    let cases = cases();
    assert_eq!(cases.len(), SHA256.len());
    for (name, sha) in SHA256 {
        let (_, g) = cases
            .iter()
            .find(|(_, g)| g.name == *name)
            .unwrap_or_else(|| panic!("no screen draws {name}.glsl"));
        assert_eq!(
            sha256_hex(&Sha256::digest(g.code.as_bytes())),
            *sha,
            "{name}.glsl is not its author's file"
        );
    }
}

#[test]
fn each_ghostty_shader_loads_with_its_pinned_report() {
    let mut gl = gpu::llvmpipe().expect("llvmpipe");
    for (case, g) in cases() {
        let report =
            gpu::ghostty_report(&mut gl, g).unwrap_or_else(|e| panic!("{}: {e}", case.screen.name));
        assert_eq!(report, g.report, "{}", case.screen.name);
    }
}

// a report that differs from the pinned one fails the screen, so new
// support for a uniform, or a lost one, shows in a reviewed change
#[test]
fn a_report_other_than_the_pinned_one_is_an_error() {
    let mut gl = gpu::llvmpipe().expect("llvmpipe");
    let (case, g) = cases()[0];
    let planted = with(
        case,
        Ghostty {
            report: &["uniform iMouse: a line the report does not hold"],
            ..*g
        },
    );
    let e = gpu::draw_only(&planted, &mut gl, SHADERS, None).unwrap_err();
    assert!(e.contains("translation report"), "{e}");
}

// a file the driver refuses drops the shader, and the display would draw
// the built-in vtlook: the screen is an error that says why
#[test]
fn a_file_without_main_image_is_an_error() {
    let mut gl = gpu::llvmpipe().expect("llvmpipe");
    let (case, g) = cases()[0];
    let planted = with(
        case,
        Ghostty {
            code: "void main_image(out vec4 c, in vec2 p) { c = vec4(1.0); }\n",
            ..*g
        },
    );
    let e = gpu::draw_only(&planted, &mut gl, SHADERS, None).unwrap_err();
    assert!(e.contains("mainImage"), "{e}");
}
