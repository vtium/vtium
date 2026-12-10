//! A shader in Ghostty's dialect set up on a display's pipeline, as the
//! head's render thread sets it up: on Mesa's llvmpipe and on each render
//! node of the machine that opens, the author's file is translated for the
//! desktop context and draws, and the translation report names what the
//! linked program reads that vtium leaves at 0. On the stand-in GL, which
//! offers no desktop context, and for a file the driver refuses, the
//! display draws the built-in vtlook with one warning.
//!
//! References:
//! - ADR-1304 D20: the translation at every load, the translation report, Ghostty's coordinates from the bottom left, and the desktop context.
//! - ADR-1304 D6: a refused compile drops the vtlook's filters, with one log line.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]

use std::sync::Arc;

use vtium_render::Orientation;
use vtium_render::gpu::{Chain, Config, Gl, Piece, Pipeline, Size, Spatial, StandIn, Work};

use super::ghostty::{Line, pipeline};
use super::{PlatformGl, platform, words};

const SIZE: Size = Size::new(16, 8);

/// The color of the frame's border, which fills the upright frame the
/// tests present: 0x20, 0x40, 0x80.
const BORDER: u32 = 0x20_4080;

/// The contexts the tests run on, each with the driver's name for its GPU:
/// llvmpipe first, then one on each render node of the machine that sets a
/// context up.
fn contexts() -> Vec<(String, PlatformGl)> {
    let named = |gl: platform::Context| (gl.renderer().to_owned(), PlatformGl::new(gl));
    let soft = match platform::Context::software() {
        Ok(gl) => {
            assert!(gl.renderer().contains("llvmpipe"), "{}", gl.renderer());
            named(gl)
        }
        Err(e) => panic!(
            "{e}. The GPU path's tests draw on Mesa's llvmpipe through EGL: install \
             libegl1, libegl-mesa0 and libgl1-mesa-dri (Debian, Ubuntu) or mesa (Arch)"
        ),
    };
    let mut out = vec![soft];
    for n in 128..136 {
        let node = format!("/dev/dri/renderD{n}");
        if let Ok(gl) = platform::Context::on_render_node(node.as_ref()) {
            out.push(named(gl));
        }
    }
    out
}

/// A chain of one shader in Ghostty's dialect, `name`, whose file is
/// `code`, as the head's vtlook gives it to the render thread.
fn ghostty(name: &str, code: &str) -> Spatial {
    Spatial::Chain(Chain::new(vec![Piece::ghostty(name, Arc::from(code)).unwrap()]).unwrap())
}

/// The pixels `pipeline` presents over an upright frame of the border
/// alone, RGBA rows from the top.
fn presented<G: Gl>(gl: &mut G, pipeline: &mut Pipeline) -> Vec<[u8; 4]> {
    let target = gl.create_buffer(SIZE).unwrap();
    pipeline
        .frame(gl, &Work::new(BORDER, &[], &[]), &target, 0)
        .unwrap();
    let mut out = vec![0u8; (SIZE.width * SIZE.height * 4) as usize];
    gl.read(&target, SIZE.rect(), &mut out).unwrap();
    gl.free_target(target).unwrap();
    out.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]).collect()
}

/// The pixel at `x`, `y` of `p`.
fn at(p: &[[u8; 4]], x: u32, y: u32) -> [u8; 4] {
    p[(y * SIZE.width + x) as usize]
}

/// The texts of `lines` about `shader` at `level`.
fn texts(lines: &[Line], shader: &str, level: log::Level) -> Vec<String> {
    lines
        .iter()
        .filter(|l| l.shader == shader && l.level == level)
        .map(|l| l.text.clone())
        .collect()
}

/// A file in Ghostty's dialect that paints the bottom half of the frame
/// white and passes the top half through, as Ghostty counts places from
/// the bottom left and reads `iChannel0` bottom row first.
const HALVES: &str = "void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    fragColor = uv.y < 0.5 ? vec4(1.0) : texture(iChannel0, uv);
}";

// The author's file, as the vtlook gives it, is translated for the desktop
// context at the set-up and draws: the frame's bottom half white, its top
// half the border, which comes back within a level of where it was. The
// head logs at information that it loaded on the desktop context, with an
// empty translation report, and no warning.
#[test]
fn a_ghostty_shader_is_translated_at_set_up_and_draws_on_the_desktop_context() {
    for (renderer, mut gl) in contexts() {
        let spatial = ghostty("halves", HALVES);
        let (mut p, lines) = pipeline(&mut gl, SIZE, Orientation::Normal, &spatial, true).unwrap();
        assert!(
            matches!(p.spatial(), Spatial::Chain(_)),
            "{renderer}: {lines:?}"
        );
        let version = gl.desktop_version().unwrap().version;
        assert_eq!(
            texts(&lines, "halves", log::Level::Info),
            [words::ghostty_loaded(&version, 0, 0, Some(0))],
            "{renderer}"
        );
        assert!(texts(&lines, "halves", log::Level::Warn).is_empty());
        let out = presented(&mut gl, &mut p);
        let near = |got: [u8; 4], want: [u8; 3]| {
            got[..3].iter().zip(want).all(|(&g, w)| g.abs_diff(w) <= 1)
        };
        for x in 0..SIZE.width {
            assert!(
                near(at(&out, x, 0), [0x20, 0x40, 0x80]),
                "{renderer}: top {:?}",
                at(&out, x, 0)
            );
            assert!(
                near(at(&out, x, 3), [0x20, 0x40, 0x80]),
                "{renderer}: row 3 {:?}",
                at(&out, x, 3)
            );
            assert_eq!(at(&out, x, 4), [255, 255, 255, 255], "{renderer}: row 4");
            assert_eq!(at(&out, x, 7), [255, 255, 255, 255], "{renderer}: bottom");
        }
        p.free(&mut gl).unwrap();
    }
}

/// A file in Ghostty's dialect that reads a name vtium does not provide,
/// a uniform and a sampler of its own, a name Ghostty itself leaves at 0,
/// and the time, all of which read 0, so it draws black.
const UNSUPPORTED: &str = "uniform float glowAmount;
uniform sampler2D iChannel1;
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec3 c = iBackgroundColor + vec3(glowAmount) + texture(iChannel1, fragCoord).rgb;
    fragColor = vec4(c + vec3(iMouse.x + iTime), 1.0);
}";

// The translation report holds a line for each name the linked program
// reads that Ghostty gives a value and vtium leaves at 0, iBackgroundColor,
// for the shader's own uniform and for its own sampler, and none for
// iMouse, which Ghostty leaves at 0 too, nor for the time, which vtium
// gives. Each reads 0, so the frame is black. The head logs one line at
// information, which counts the report's lines by kind, two uniforms set
// to 0 and one sampler that reads black, and carries the report's lines
// for the debug log.
#[test]
fn the_translation_report_names_each_uniform_vtium_leaves_at_zero() {
    for (renderer, mut gl) in contexts() {
        let spatial = ghostty("unsupported", UNSUPPORTED);
        let (mut p, lines) = pipeline(&mut gl, SIZE, Orientation::Normal, &spatial, true).unwrap();
        assert!(
            matches!(p.spatial(), Spatial::Chain(_)),
            "{renderer}: {lines:?}"
        );
        let version = gl.desktop_version().unwrap().version;
        assert_eq!(
            texts(&lines, "unsupported", log::Level::Info),
            [words::ghostty_loaded(&version, 2, 1, Some(0))],
            "{renderer}"
        );
        let mut got = lines[0].report.clone();
        got.sort();
        assert_eq!(
            got,
            [
                words::sampler_reads_black("iChannel1"),
                words::uniform_of_its_own("glowAmount"),
                words::uniform_not_provided("iBackgroundColor"),
            ],
            "{renderer}"
        );
        assert!(p.clocked(), "{renderer}: the program reads the time");
        let out = presented(&mut gl, &mut p);
        assert!(
            out.iter().all(|&c| c == [0, 0, 0, 255]),
            "{renderer}: {:?}",
            out[0]
        );
        p.free(&mut gl).unwrap();
    }
}

/// A file in Ghostty's dialect that reads a local variable before it
/// sets one, at its line 3. GLSL leaves such a read undefined, and Mesa's
/// compiler warns about it: "`x' used uninitialized".
const UNINITIALIZED: &str = "void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    float x;
    fragColor = vec4(vec3(x), 1.0);
}";

// The shader compiles with a warning, so it loads and draws, and its
// translation report holds one line for the warning, which names line 3
// of the author's file, where the shader reads `x`, and gives the
// driver's message. The head's line at information counts one compiler
// warning. On Mesa the message is the one Mesa words; on another driver
// the report still holds one warning about line 3. The file ends in a
// comment no earlier run compiled, so that the driver compiles it.
#[test]
fn the_translation_report_gives_a_line_for_each_compiler_warning() {
    for (renderer, mut gl) in contexts() {
        let spatial = ghostty("uninitialized", UNINITIALIZED);
        let (p, lines) = pipeline(&mut gl, SIZE, Orientation::Normal, &spatial, true).unwrap();
        assert!(
            matches!(p.spatial(), Spatial::Chain(_)),
            "{renderer}: {lines:?}"
        );
        let version = gl.desktop_version().unwrap().version;
        assert_eq!(
            texts(&lines, "uninitialized", log::Level::Info),
            [words::ghostty_loaded(&version, 0, 0, Some(1))],
            "{renderer}"
        );
        let report = &lines[0].report;
        if version.contains("Mesa") {
            assert_eq!(
                report,
                &[words::compiler_warning(Some(3), "`x' used uninitialized")],
                "{renderer}"
            );
        } else {
            let start = words::compiler_warning(Some(3), "");
            assert!(
                matches!(report.as_slice(), [line] if line.starts_with(&start)),
                "{renderer}: {report:?}"
            );
        }
        p.free(&mut gl).unwrap();
    }
}

// A shader with a warning loads for drawing without the whole report,
// as at information: nothing more is compiled, its line counts no
// warning and says that the debug setting logs the whole report, and the
// report holds no line. The driver's cache of compiled shaders now holds
// the shader's text. Loaded again with the whole report asked for, as at
// debug, the report still lists the warning, about line 3, and the line
// counts it: the report's compile ends the text in a comment no cache has
// seen, so the driver compiles it and gives its warnings. The file has no
// comment of the test's own, so from the second run of the test on, even
// the first load finds its text in the cache.
#[test]
fn the_report_asked_for_after_a_cached_load_still_lists_the_compiler_warning() {
    for (renderer, mut gl) in contexts() {
        let spatial = ghostty("uninitialized", UNINITIALIZED);
        let version = gl.desktop_version().unwrap().version;
        let (p, lines) = pipeline(&mut gl, SIZE, Orientation::Normal, &spatial, false).unwrap();
        assert_eq!(
            texts(&lines, "uninitialized", log::Level::Info),
            [words::ghostty_loaded(&version, 0, 0, None)],
            "{renderer}"
        );
        assert!(lines[0].report.is_empty(), "{renderer}: {lines:?}");
        p.free(&mut gl).unwrap();
        let (p, lines) = pipeline(&mut gl, SIZE, Orientation::Normal, &spatial, true).unwrap();
        assert_eq!(
            texts(&lines, "uninitialized", log::Level::Info),
            [words::ghostty_loaded(&version, 0, 0, Some(1))],
            "{renderer}"
        );
        let start = words::compiler_warning(Some(3), "");
        assert!(
            matches!(lines[0].report.as_slice(), [line] if line.starts_with(&start)),
            "{renderer}: {:?}",
            lines[0].report
        );
        p.free(&mut gl).unwrap();
    }
}

// The lines of a driver's log of a compile that succeeded are its
// warnings, one each: the line of the file comes from a place in Mesa's
// form or NVIDIA's at the line's start, and the message is what follows
// the place and the word `warning`. A line in another form is a warning
// about no line of the file, given whole, and a blank line is none.
#[test]
fn each_line_of_a_successful_compile_s_log_is_a_warning_with_its_line() {
    let log = "0:3(11): warning: `x' used uninitialized
0(27) : warning C7050: \"x\" might be used before being initialized

a note the driver gives in a form of its own
12:5(1): warning: line 5 of source string 12
";
    let got: Vec<(Option<u32>, &str)> = super::ghostty::warnings(log).collect();
    assert_eq!(
        got,
        [
            (Some(3), "`x' used uninitialized"),
            (
                Some(27),
                "C7050: \"x\" might be used before being initialized"
            ),
            (None, "a note the driver gives in a form of its own"),
            (Some(5), "line 5 of source string 12"),
        ]
    );
    assert_eq!(super::ghostty::warnings("").count(), 0);
    assert_eq!(super::ghostty::warnings("\n  \n").count(), 0);
}

// A file without Ghostty's `mainImage` fails to compile: the display
// draws the built-in vtlook, the border alone, and the one warning
// carries the driver's log and says that the file must define
// `mainImage`. No line says the shader loaded.
#[test]
fn a_file_the_driver_refuses_draws_the_built_in_vtlook_with_one_warning() {
    for (renderer, mut gl) in contexts() {
        let spatial = ghostty("libretro", "void main() { }");
        let (mut p, lines) = pipeline(&mut gl, SIZE, Orientation::Normal, &spatial, true).unwrap();
        assert_eq!(p.spatial(), &Spatial::None, "{renderer}");
        let warned = texts(&lines, "libretro", log::Level::Warn);
        assert!(
            warned.len() == 1 && warned[0].ends_with(&words::ghostty_refused("")[1..]),
            "{renderer}: {warned:?}"
        );
        assert!(texts(&lines, "libretro", log::Level::Info).is_empty());
        let out = presented(&mut gl, &mut p);
        assert!(
            out.iter().all(|&c| c == [0x20, 0x40, 0x80, 255]),
            "{renderer}: {:?}",
            out[0]
        );
        p.free(&mut gl).unwrap();
    }
}

// A display whose upright frame needs more than one tile cannot run a
// shader in Ghostty's dialect, which reads the whole frame. The display
// draws the built-in vtlook, and the one warning names the shader and
// gives the pipeline's own reason, which says that a tuned .vtshader with
// a smaller reach can run there. The file itself is fine, so the warning
// says nothing about `mainImage`.
#[test]
fn a_display_of_more_than_one_tile_draws_the_built_in_vtlook_with_the_vtshader_advice() {
    let size = Size::new(96, 16);
    let llvmpipe = || platform::Context::software().unwrap();
    let mut gl = PlatformGl::with_largest_texture(llvmpipe(), 64);
    let spatial = ghostty("halves", HALVES);
    let (p, lines) = pipeline(&mut gl, size, Orientation::Normal, &spatial, true).unwrap();
    assert_eq!(p.spatial(), &Spatial::None);
    p.free(&mut gl).unwrap();
    // the pipeline's own reason, from a set-up of the same chain alone
    let config = Config {
        spatial: spatial.clone(),
        ..Config::default()
    };
    let mut alone = Pipeline::turned(&mut gl, size, Orientation::Normal, config).unwrap();
    let why = alone.take_notes();
    alone.free(&mut gl).unwrap();
    assert_eq!(why.len(), 1, "{why:?}");
    assert!(why[0].contains(".vtshader"), "{why:?}");
    assert_eq!(texts(&lines, "halves", log::Level::Warn), why);
    let hint = &words::ghostty_refused("")[2..];
    assert!(!why[0].contains(hint), "{why:?}");
    assert!(texts(&lines, "halves", log::Level::Info).is_empty());
}

// A chain that holds a shader in Ghostty's dialect and, after it, a piece
// in vtium's own dialect that the driver refuses: the display draws the
// built-in vtlook, and the warning is the pipeline's, about the piece the
// driver refused, as for a chain in vtium's own dialect alone. It names
// that piece by its place, the place the compiler's log numbers its lines
// with, names no shader in Ghostty's dialect and says nothing about
// `mainImage`. No line says the Ghostty shader loaded.
#[test]
fn a_refused_piece_in_vtium_s_dialect_beside_a_ghostty_shader_is_the_warning_s_subject() {
    for (renderer, mut gl) in contexts() {
        let broken = Piece::new(
            "broken",
            Arc::from("vec4 apply(vec2 at) { return nowhere; }"),
            0,
            1,
            Vec::new(),
        )
        .unwrap();
        let halves = Piece::ghostty("halves", Arc::from(HALVES)).unwrap();
        let spatial = Spatial::Chain(Chain::new(vec![halves, broken]).unwrap());
        let (mut p, lines) = pipeline(&mut gl, SIZE, Orientation::Normal, &spatial, true).unwrap();
        assert_eq!(p.spatial(), &Spatial::None, "{renderer}");
        assert!(lines.is_empty(), "{renderer}: {lines:?}");
        let notes = p.take_notes();
        let hint = &words::ghostty_refused("")[2..];
        assert!(
            notes.len() == 1
                && notes[0].contains("2 broken")
                && !notes[0].contains("halves")
                && !notes[0].contains(hint),
            "{renderer}: {notes:?}"
        );
        p.free(&mut gl).unwrap();
    }
}

// A GPU that offers OpenGL ES alone, as the stand-in GL does, refuses the
// desktop context: the display draws the built-in vtlook, and the one
// warning says that the shader needs a desktop context and gives the GPU's
// reason, with no hint about `mainImage`, since the file was never
// compiled.
#[test]
fn a_gpu_that_offers_opengl_es_alone_draws_the_built_in_vtlook() {
    let mut gl = StandIn::new();
    assert!(
        gl.desktop_version().is_err(),
        "the stand-in offers no desktop context"
    );
    let spatial = ghostty("halves", HALVES);
    let (p, lines) = pipeline(&mut gl, SIZE, Orientation::Normal, &spatial, true).unwrap();
    assert_eq!(p.spatial(), &Spatial::None);
    let why = gl.desktop_version().unwrap_err().detail;
    assert_eq!(
        texts(&lines, "halves", log::Level::Warn),
        [words::ghostty_needs_desktop(&why)]
    );
    assert!(texts(&lines, "halves", log::Level::Info).is_empty());
    p.free(&mut gl).unwrap();
}

// A chain with no shader in Ghostty's dialect sets up as it is, with no
// line about a shader.
#[test]
fn a_chain_without_a_ghostty_shader_sets_up_as_it_is() {
    let mut gl = StandIn::new();
    let piece = Piece::new(
        "plain",
        Arc::from("vec4 apply(vec2 at) { return SPATIAL_IN(at); }"),
        0,
        1,
        Vec::new(),
    )
    .unwrap();
    let spatial = Spatial::Chain(Chain::new(vec![piece]).unwrap());
    let (p, lines) = pipeline(&mut gl, SIZE, Orientation::Normal, &spatial, true).unwrap();
    assert_eq!(p.spatial(), &spatial);
    assert!(lines.is_empty(), "{lines:?}");
    p.free(&mut gl).unwrap();
}
