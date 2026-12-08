//! A vtlook that holds a shader in Ghostty's dialect, loaded through the
//! loop on llvmpipe as a start loads it: the head reads the author's
//! `.glsl` file from its shader folder, the render thread translates it
//! for the desktop context, and the display draws it. The log says once
//! for the display that the shader loaded, with its translation report
//! under the vtlook, the filter's place and the file, and the linked
//! program decides whether the display draws on the frame clock.
//!
//! References:
//! - ADR-1304 D20: a `.glsl` file in a shader folder is a shader in Ghostty's dialect, loads as its author wrote it, logs its translation report at each load, and draws on the clock only when its linked program reads the time.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use vtium_platform::display::DisplayId;
use vtium_platform::event_loop::Loop;

use super::App;
use super::tests::{Still, no_fonts, pixels, seat_with, settle, shown_at};
use crate::painter::{GpuSource, TestGpu};
use crate::scratch::Scratch;

const ONE_HEAD: &str = "version = 1\n[head a]\n[rules]\ndisplay connector:mem/A -> a\n";

/// A file in Ghostty's dialect that paints the bottom half of the frame
/// white and passes the top half through, and reads `iBackgroundColor`,
/// which vtium does not provide, so it reads 0 and adds nothing. `TIME`
/// stands for what it adds of the time.
const HALVES: &str = "void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    vec4 c = uv.y < 0.5 ? vec4(1.0) : texture(iChannel0, uv);
    fragColor = vec4(c.rgb + iBackgroundColor + TIME, 1.0);
}";

/// The display the tests draw: `A` on the device at `/dev/mem0`.
fn key() -> (PathBuf, DisplayId) {
    (PathBuf::from("/dev/mem0"), DisplayId(1))
}

/// A seat whose head `a` draws on the GPU path, on llvmpipe, shown at
/// `t0` on one display of 320 by 160 pixels and settled, with the text's
/// blink off. With `shader`, the head's vtlook `halves` holds one spatial
/// filter, the file `halves.glsl` that holds `shader`, read from the
/// test's folder `dir` as a start reads it; without, the head draws the
/// built-in vtlook.
fn seat(dir: &Path, shader: Option<&str>, t0: Instant) -> (Loop<App>, App) {
    use std::os::unix::fs::PermissionsExt;
    let (mut lp, mut app) = seat_with(
        &["--font-size=16", "--hwaccel", "--blink-text=off"],
        Some(ONE_HEAD),
        no_fonts(),
    );
    app.set_gpu_source(GpuSource::Test(Arc::new(TestGpu::default())));
    if let Some(shader) = shader {
        let write = |file: &Path, text: &str| {
            std::fs::write(file, text).unwrap();
            std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o644)).unwrap();
        };
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let file = dir.join("halves.glsl");
        write(&file, shader);
        write(
            &dir.join("halves.vtlook"),
            "version = 1\n[spatial halves]\n",
        );
        let (chosen, said) =
            crate::head::look::read_test_vtlook("a", "halves", (&[dir], &[dir]), dir, &[file]);
        assert_eq!(said, None);
        app.heads.first_mut().unwrap().vtlook = chosen;
    }
    app.add_video(
        PathBuf::from("/dev/mem0"),
        Box::new(Still::new(&[(1, "A")])),
    );
    shown_at(&mut app, t0);
    settle(&mut lp, &mut app, t0);
    // the turn after the render thread said the head draws on the GPU
    // path gives the display its chain, and the one after draws with it
    for _ in 0..2 {
        app.heads.first_mut().unwrap().draw_now = true;
        app.turn(t0);
        settle(&mut lp, &mut app, t0);
    }
    (lp, app)
}

/// Whether head `a`'s display draws on the clock.
fn runs(app: &App) -> bool {
    app.heads.first().unwrap().frame_clock.runs(key())
}

/// The log lines since the last call that are about the shader `halves`.
fn about_halves() -> Vec<String> {
    crate::getty::tests::logged()
        .into_iter()
        .filter(|l| l.contains("spatial filter 1 of 1, halves ("))
        .collect()
}

// The display draws the shader as its author wrote it: its bottom half
// white, its top half what the built-in vtlook draws there, within a
// level. The log says once, under the vtlook, the filter's place and the
// file, that the shader loaded on the desktop context, and gives its
// translation report's one line, for iBackgroundColor.
#[test]
fn a_vtlook_s_ghostty_shader_draws_on_the_gpu_path_and_logs_its_report() {
    let t0 = Instant::now();
    let plain = {
        let dir = Scratch::new("ghostty-plain");
        let (_lp, mut app) = seat(&dir, None, t0);
        pixels(&mut app)
    };
    let dir = Scratch::new("ghostty-halves");
    crate::getty::tests::logged();
    let (_lp, mut app) = seat(&dir, Some(&HALVES.replace("TIME", "0.0")), t0);
    let drawn = pixels(&mut app);
    assert_eq!(drawn.len(), plain.len());
    let row = drawn.len() / 160;
    for (y, (got, want)) in drawn.chunks(row).zip(plain.chunks(row)).enumerate() {
        for (x, (g, w)) in got.chunks(4).zip(want.chunks(4)).enumerate() {
            if y < 80 {
                assert!(
                    g[..3].iter().zip(&w[..3]).all(|(a, b)| a.abs_diff(*b) <= 1),
                    "({x}, {y}): {g:?}, the built-in vtlook draws {w:?}"
                );
            } else {
                assert_eq!(g[..3], [255, 255, 255], "({x}, {y})");
            }
        }
    }
    let version = {
        use vtium_render::gpu::Gl;
        let context = vtium_platform::gpu::Context::software().unwrap();
        crate::gpu::PlatformGl::new(context)
            .desktop_version()
            .unwrap()
            .version
    };
    let about = format!(
        "{}, on head a, display A: ",
        crate::head::words::vtlook_spatial_shader(
            "halves",
            dir.join("halves.vtlook").display(),
            2,
            1,
            1,
            "halves",
            dir.join("halves.glsl").display(),
        )
    );
    assert_eq!(
        about_halves(),
        [
            format!("{about}{}", crate::gpu::words::ghostty_loaded(&version, 1)),
            format!(
                "{about}{}",
                crate::gpu::words::uniform_not_provided("iBackgroundColor")
            ),
        ]
    );
    assert!(!runs(&app), "the program reads no time");
}

// The linked program decides the clock: a shader whose code reads
// `iTime` puts its display on the clock, and one that names `iTime` only
// inside a branch the preprocessor removes does not.
#[test]
fn the_linked_program_puts_a_ghostty_shader_s_display_on_the_clock() {
    let t0 = Instant::now();
    let time = HALVES.replace("TIME", "fract(iTime) * 0.001");
    let removed = HALVES.replace("TIME", "0.0\n#if 0\n    + iTime\n#endif\n");
    for (code, clocked) in [(&time, true), (&removed, false)] {
        let dir = Scratch::new("ghostty-clock");
        let (_lp, app) = seat(&dir, Some(code), t0);
        assert_eq!(runs(&app), clocked, "{code}");
    }
}
