//! The shader files vtium ships, in `install/shaders/`: each reads cleanly
//! through vtium-settings's shader reader with the parameters the record
//! gives it, stays within the caps on every display up to 3840x2160 at
//! every setting, and compiles and links with present on Mesa's llvmpipe,
//! alone and in the chains of the `crt` and `crt-afterglow` presets. Each
//! reads no farther than the reach its header declares: drawn with a far
//! wider reach it draws the same frame, byte for byte, and drawn in tiles
//! it draws the frame it draws whole. The glow, which turns the places it
//! reads into linear light with a polynomial, draws within one level of
//! the glow that turns each through `vtToLinear()`.
//!
//! Two of them animate. `roll` declares that it reads the time, and draws
//! its bar where the tick it is given puts it. `afterglow` declares that
//! it reads its previous frame, and over a run of frames at given ticks
//! fades what the frame before showed. A fresh install activates both,
//! so the `crt-afterglow` preset reads with all five of its shaders and
//! puts its displays on the frame clock, while `crt` stays still.
//!
//! References:
//! - ADR-1304 D8: the first spatial filters, their parameters, ranges and defaults, their reach and reads, and the files that ship.
//! - ADR-1304 D14: the shader file's grammar, which each file reads under, and `roll` and `afterglow` as its examples of the time and feedback lines.
//! - ADR-1304 D15: a shader compiles and links with present, and keeps to its declared reach, or shows seams where tiles meet.
//! - ADR-1304 D3: the caps of 25 reads a pass and 256 pixels of reach, and the `crt` preset's three passes.
//! - ADR-1305 D1: the time a shader reads wraps every hour.
//! - ADR-1305 D2: an empty history reads as the shader's own input, and the history is tiled as the upright frame.
//! - ADR-1305 D9, its note of 2026-12-01: `roll` ships with no preset, and `crt-afterglow` is `crt` with the afterglow after scanlines.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]

use std::path::Path;
use std::sync::Arc;

use vtium_font::{Font, Unifont};
use vtium_render::filter::{Fixed, Given, Kind};
use vtium_render::gpu::{
    Chain, Config, DrawTarget, Gl, Param, Piece, Pipeline, Size, Spatial, Tick,
};
use vtium_render::{Canvas, Config as RenderConfig, DrawState, Renderer};
use vtium_settings::vtlook::{
    Depth, PACKAGE_SHADERS, ParamDefault, ParamKind, Requires, SHADER_SUFFIX, Shader, Value,
    read_shader,
};
use vtium_term::{Age, Terminal};

use super::{PlatformGl, platform};

/// Each shader file vtium ships, by its filter's name, with its bytes.
const FILES: [(&str, &str); 7] = [
    (
        "scanlines",
        include_str!("../../install/shaders/scanlines.vtshader"),
    ),
    (
        "sharpen",
        include_str!("../../install/shaders/sharpen.vtshader"),
    ),
    ("mask", include_str!("../../install/shaders/mask.vtshader")),
    (
        "curvature",
        include_str!("../../install/shaders/curvature.vtshader"),
    ),
    ("glow", include_str!("../../install/shaders/glow.vtshader")),
    ("roll", include_str!("../../install/shaders/roll.vtshader")),
    (
        "afterglow",
        include_str!("../../install/shaders/afterglow.vtshader"),
    ),
];

/// The record's cap on a chain's reach, in pixels.
const REACH_MAX: u32 = 256;

/// The record's cap on the reads of one pass.
const READS_MAX: u32 = 25;

/// The shader file `name`, read as vtium reads it from the package's
/// folder.
fn shader(name: &str) -> Shader {
    let (_, text) = FILES
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("no packaged shader {name}"));
    let file = Path::new(PACKAGE_SHADERS).join(format!("{name}{SHADER_SUFFIX}"));
    read_shader(name, &file, text.as_bytes()).unwrap_or_else(|f| panic!("{name}: {f:?}"))
}

/// A setting of each of a shader's parameters, by name.
type Setting = Vec<(String, ParamDefault)>;

/// Each parameter of `shader` at its default.
fn defaults(shader: &Shader) -> Setting {
    shader
        .params
        .iter()
        .map(|p| {
            let v = p
                .default
                .unwrap_or_else(|| panic!("{}: {} has no default", shader.name, p.name));
            (p.name.clone(), v)
        })
        .collect()
}

/// Every setting of `shader` that puts each number and integer parameter
/// at one end of its range, the others at their defaults.
fn ends(shader: &Shader) -> Vec<Setting> {
    let mut out = vec![defaults(shader)];
    for p in &shader.params {
        let (low, high) = match &p.kind {
            ParamKind::Number { min, max } => {
                (ParamDefault::Number(*min), ParamDefault::Number(*max))
            }
            ParamKind::Integer { min, max } => {
                (ParamDefault::Integer(*min), ParamDefault::Integer(*max))
            }
            _ => continue,
        };
        out = out
            .into_iter()
            .flat_map(|s| {
                [low, high].map(|v| {
                    let mut s = s.clone();
                    for (n, w) in &mut s {
                        if *n == p.name {
                            *w = v;
                        }
                    }
                    s
                })
            })
            .collect();
    }
    out
}

/// The reach of `shader` under `setting` on a frame `width` by `height`.
fn reach(shader: &Shader, setting: &Setting, width: u32, height: u32) -> u32 {
    let values: Vec<(&str, Value)> = setting
        .iter()
        .filter_map(|(n, v)| match v {
            ParamDefault::Number(f) => Some((n.as_str(), Value::Number(*f))),
            ParamDefault::Integer(i) => Some((n.as_str(), Value::Integer(*i))),
            _ => None,
        })
        .collect();
    shader
        .reach
        .pixels(&values, width, height)
        .unwrap_or_else(|| panic!("{}: no reach under {setting:?}", shader.name))
}

/// `shader` as a piece of a chain under `setting`, on a frame `width` by
/// `height`, declaring `more` pixels of reach than its header gives.
fn piece(shader: &Shader, setting: &Setting, width: u32, height: u32, more: u32) -> Piece {
    let params = setting
        .iter()
        .map(|(n, v)| {
            let p = match *v {
                ParamDefault::Number(f) => Param::Number(f.0 as f32 / Fixed::ONE as f32),
                ParamDefault::Integer(i) => Param::Integer(i32::try_from(i).unwrap()),
                ParamDefault::Color(c) => Param::Color(c),
                ParamDefault::Choice(k) => Param::Choice(u32::try_from(k).unwrap()),
                ParamDefault::Switch(b) => Param::Switch(b),
            };
            (n.clone(), p)
        })
        .collect();
    Piece::new(
        &shader.name,
        Arc::from(shader.source.as_str()),
        reach(shader, setting, width, height) + more,
        shader.reads,
        params,
    )
    .unwrap_or_else(|e| panic!("{}: {e}", shader.name))
    .with_time(shader.time)
    .with_feedback(shader.feedback)
}

/// The packaged shaders `names` at their defaults as one chain, on a frame
/// `width` by `height`.
fn chain_of(names: &[&str], width: u32, height: u32) -> Chain {
    let pieces = names
        .iter()
        .map(|n| {
            let s = shader(n);
            piece(&s, &defaults(&s), width, height, 0)
        })
        .collect();
    Chain::new(pieces).unwrap()
}

fn llvmpipe() -> platform::Context {
    match platform::Context::software() {
        Ok(gl) => {
            assert!(gl.renderer().contains("llvmpipe"), "{}", gl.renderer());
            gl
        }
        Err(e) => panic!(
            "{e}. The GPU path's tests draw on Mesa's llvmpipe through EGL: install \
             libegl1, libegl-mesa0 and libgl1-mesa-dri (Debian, Ubuntu) or mesa (Arch)"
        ),
    }
}

/// A terminal of cells in many colors, bright and dark, foreground and
/// background, so most pixels differ from the ones beside them.
fn colored(columns: usize, rows: usize) -> Terminal {
    let mut term = Terminal::new(columns, rows, 0);
    let mut bytes = Vec::new();
    for i in 0..u32::try_from(columns * rows).unwrap() {
        let (r, g, b) = (i * 37 % 256, 255 - i * 11 % 256, i * 7 % 256);
        bytes.extend(
            format!(
                "\x1b[48;2;{r};{g};{b}m\x1b[38;2;{b};{r};{g}m{}",
                char::from(b'A' + u8::try_from(i % 26).unwrap())
            )
            .bytes(),
        );
    }
    let mut rest = &bytes[..];
    while !rest.is_empty() {
        let taken = term.input(rest);
        assert!(taken > 0, "the terminal stopped taking input");
        rest = &rest[taken..];
    }
    term
}

/// `term` drawn on the CPU path with no filter, and on llvmpipe through
/// `spatial` with the adapter's largest texture held to `largest` pixels
/// when given, at `size`: the CPU path's canvas and the GPU path's RGBA
/// bytes. It fails unless the pipeline keeps the chain, so the chain's
/// passes compiled and linked with present, with no note.
fn drawn(term: &Terminal, spatial: Spatial, size: Size, largest: Option<u32>) -> (Canvas, Vec<u8>) {
    let mut gl = match largest {
        Some(side) => PlatformGl::with_largest_texture(llvmpipe(), side),
        None => PlatformGl::new(llvmpipe()),
    };
    let font = || Font::new(Unifont::new(16));
    let mut cpu = Renderer::new(font(), size.width, size.height, RenderConfig::default());
    let mut gpu = Renderer::new(font(), size.width, size.height, RenderConfig::default());
    let mut canvas = Canvas::new(size.width, size.height, 0);
    let config = Config {
        spatial: spatial.clone(),
        ..Config::default()
    };
    let mut pipeline = Pipeline::new(&mut gl, size, config).unwrap();
    let notes = pipeline.take_notes();
    assert_eq!(pipeline.spatial(), &spatial, "{notes:?}");
    assert!(notes.is_empty(), "{notes:?}");
    let target: DrawTarget = gl.create_buffer(size).unwrap();
    let state = DrawState {
        background: term.blank_background(),
        ..DrawState::default()
    };
    let frame = term.screen().frame(term.palette(), Age::NEVER);
    cpu.draw(&frame, &mut canvas, 0, &state);
    gpu.draw_gpu(&mut gl, &mut pipeline, &frame, &target, 0, &state, &[])
        .unwrap();
    let mut out = vec![0u8; (size.width * size.height * 4) as usize];
    gl.read(&target, size.rect(), &mut out).unwrap();
    gl.free_target(target).unwrap();
    pipeline.free(&mut gl).unwrap();
    (canvas, out)
}

/// The places where two RGBA frames `size` differ.
fn differ(a: &[u8], b: &[u8], size: Size) -> Vec<(u32, u32)> {
    (0..size.height)
        .flat_map(|y| (0..size.width).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let i = ((y * size.width + x) * 4) as usize;
            a[i..i + 3] != b[i..i + 3]
        })
        .collect()
}

/// The CPU path's canvas as RGBA bytes.
fn rgba(canvas: &Canvas, size: Size) -> Vec<u8> {
    let mut out = Vec::with_capacity((size.width * size.height * 4) as usize);
    for y in 0..size.height {
        for x in 0..size.width {
            let [_, r, g, b] = canvas.pixel(x, y).unwrap().to_be_bytes();
            out.extend([r, g, b, 255]);
        }
    }
    out
}

/// The frame every shader file's draws are judged on: 148x83 pixels,
/// which tiles of at most 64 pixels split into six.
const SIZE: Size = Size::new(148, 83);

/// Draws the packaged shader `name` on llvmpipe and judges it.
///
/// - At every setting that puts its number and integer parameters at the
///   ends of their ranges, it compiles and links with present, alone in a
///   chain, and draws the same frame, byte for byte, as when it declares 8
///   pixels more reach. A shader whose code reads past its declared reach
///   loses those reads to the clamp at the declared reach, and so draws
///   another frame than with the wider one.
/// - At its defaults it draws the same frame in six tiles as in one, and
///   changes the picture, unless it reads its previous frame: drawn off
///   the clock, as here, such a shader's history reads as its own input,
///   so it gives back the picture it reads. `afterglow`'s run of frames
///   tests what it changes.
///
/// No tick is set, so a shader that reads the time draws at time 0.
fn judge(name: &str) {
    let s = shader(name);
    let term = colored(18, 5);
    for setting in ends(&s) {
        let at = |more| {
            Spatial::Chain(
                Chain::new(vec![piece(&s, &setting, SIZE.width, SIZE.height, more)]).unwrap(),
            )
        };
        let (_, declared) = drawn(&term, at(0), SIZE, None);
        let (_, wider) = drawn(&term, at(8), SIZE, None);
        let d = differ(&declared, &wider, SIZE);
        assert!(
            d.is_empty(),
            "{name} under {setting:?} reads past its declared reach of {}: {} pixels differ, the first at {:?}",
            reach(&s, &setting, SIZE.width, SIZE.height),
            d.len(),
            d.first()
        );
    }
    let at_defaults = || {
        Spatial::Chain(
            Chain::new(vec![piece(&s, &defaults(&s), SIZE.width, SIZE.height, 0)]).unwrap(),
        )
    };
    let (canvas, whole) = drawn(&term, at_defaults(), SIZE, None);
    let changed = differ(&whole, &rgba(&canvas, SIZE), SIZE).len();
    if s.feedback {
        assert_eq!(changed, 0, "{name} off the clock");
    } else {
        assert!(changed > 100, "{name} changes only {changed} pixels");
    }
    let (_, tiled) = drawn(&term, at_defaults(), SIZE, Some(64));
    let d = differ(&whole, &tiled, SIZE);
    assert!(
        d.is_empty(),
        "{name}: the tiled frame shows a seam: {} pixels differ, the first at {:?}",
        d.len(),
        d.first()
    );
}

/// The parameters each file declares, by name, kind and default, as the
/// record's table of the first filters gives them.
fn record(name: &str) -> Vec<(&'static str, Kind, Option<Given>)> {
    let n = |w, f| Fixed::of(w, f);
    let number = |min, max| Kind::Number { min, max };
    match name {
        "scanlines" => vec![
            (
                "period",
                Kind::Integer { min: 2, max: 8 },
                Some(Given::Integer(3)),
            ),
            (
                "strength",
                number(n(0, 0), n(1, 0)),
                Some(Given::Number(n(0, 3000))),
            ),
        ],
        "sharpen" => vec![(
            "amount",
            number(n(0, 0), n(2, 0)),
            Some(Given::Number(n(0, 5000))),
        )],
        "mask" => vec![
            (
                "kind",
                Kind::Choice(&["grille", "grille-lite", "slot", "shadow"]),
                Some(Given::Choice("grille")),
            ),
            (
                "strength",
                number(n(0, 0), n(1, 0)),
                Some(Given::Number(n(0, 3000))),
            ),
            (
                "size",
                Kind::Integer { min: 1, max: 4 },
                Some(Given::Integer(1)),
            ),
        ],
        "curvature" => vec![
            (
                "horizontal",
                number(n(0, 0), n(0, 1000)),
                Some(Given::Number(n(0, 310))),
            ),
            (
                "vertical",
                number(n(0, 0), n(0, 1000)),
                Some(Given::Number(n(0, 420))),
            ),
            (
                "vignette",
                number(n(0, 0), n(1, 0)),
                Some(Given::Number(n(0, 2500))),
            ),
        ],
        "glow" => vec![
            (
                "strength",
                number(n(0, 0), n(1, 0)),
                Some(Given::Number(n(0, 3000))),
            ),
            (
                "radius",
                Kind::Integer { min: 1, max: 16 },
                Some(Given::Integer(4)),
            ),
            (
                "threshold",
                number(n(0, 0), n(1, 0)),
                Some(Given::Number(n(0, 5000))),
            ),
        ],
        "roll" => vec![
            (
                "period",
                number(n(2, 0), n(60, 0)),
                Some(Given::Number(n(8, 0))),
            ),
            (
                "height",
                number(n(0, 200), n(0, 5000)),
                Some(Given::Number(n(0, 1000))),
            ),
            (
                "strength",
                number(n(0, 0), n(0, 5000)),
                Some(Given::Number(n(0, 600))),
            ),
        ],
        "afterglow" => vec![(
            "decay",
            number(n(0, 0), n(0, 9500)),
            Some(Given::Number(n(0, 6000))),
        )],
        _ => panic!("the record names no filter {name}"),
    }
}

/// The folder holds exactly the files this module judges, so a new
/// shader file cannot ship without its tests.
#[test]
fn the_package_ships_the_seven_shader_files_this_module_judges() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("install/shaders");
    let mut found: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    found.sort();
    let mut want: Vec<String> = FILES
        .iter()
        .map(|(n, _)| format!("{n}{SHADER_SUFFIX}"))
        .collect();
    want.sort();
    assert_eq!(found, want);
    for (name, text) in FILES {
        let on_disk = std::fs::read_to_string(dir.join(format!("{name}{SHADER_SUFFIX}"))).unwrap();
        assert_eq!(on_disk, text, "{name}");
    }
}

/// Each file reads cleanly through the shader reader, under the MIT
/// license with a line of help, and declares the record's parameters,
/// reach and reads: at the defaults, curvature reaches 61 pixels at
/// 3840x2160 and glow 5, and sharpen reads 5 pixels within 1 of its own.
/// The mask alone asks for a display of 16 bits a pixel or more. roll
/// alone declares that it reads the time, and afterglow alone that it
/// reads its previous frame.
#[test]
fn each_packaged_shader_reads_cleanly_with_the_record_s_parameters() {
    // each file's reach at 3840x2160, its reads, and whether it reads the
    // time and its previous frame
    let shape = [
        ("scanlines", 0, 1, false, false),
        ("sharpen", 1, 5, false, false),
        ("mask", 0, 1, false, false),
        ("curvature", 61, 1, false, false),
        ("glow", 5, 25, false, false),
        ("roll", 0, 1, true, false),
        ("afterglow", 0, 1, false, true),
    ];
    assert_eq!(shape.len(), FILES.len());
    for (name, reach_4k, reads, time, feedback) in shape {
        let s = shader(name);
        assert_eq!(s.license.as_deref(), Some("MIT"), "{name}");
        assert!(!s.help.is_empty(), "{name}");
        assert_eq!((s.time, s.feedback), (time, feedback), "{name}");
        let declared: Vec<(&str, Kind, Option<Given>)> = s
            .declaration()
            .params
            .iter()
            .map(|p| (p.name, p.kind, p.default))
            .collect();
        assert_eq!(declared, record(name), "{name}");
        assert_eq!(reach(&s, &defaults(&s), 3840, 2160), reach_4k, "{name}");
        assert_eq!(s.reads, reads, "{name}");
        let requires = if name == "mask" {
            Requires {
                min_depth: Some(Depth::Sixteen),
                ..Requires::default()
            }
        } else {
            Requires::default()
        };
        assert_eq!(s.requires, requires, "{name}");
    }
}

/// On a display up to 3840x2160, either way up, each file at every
/// setting of its parameters' ends reaches at most 256 pixels and reads
/// at most 25 pixels a pass, so a chain of it alone is accepted. The
/// `crt` preset's chain, scanlines, curvature, glow and mask, at the ends
/// that reach furthest stays within the caps too, in three passes, and so
/// does `crt-afterglow`'s, which adds the afterglow after scanlines.
#[test]
fn each_packaged_shader_stays_within_the_caps_on_a_3840x2160_display() {
    for (name, _) in FILES {
        let s = shader(name);
        assert!(s.reads <= READS_MAX, "{name}");
        for setting in ends(&s) {
            for (w, h) in [(3840, 2160), (2160, 3840)] {
                let r = reach(&s, &setting, w, h);
                assert!(r <= REACH_MAX, "{name} at {w}x{h} under {setting:?}: {r}");
                Chain::new(vec![piece(&s, &setting, w, h, 0)])
                    .unwrap_or_else(|e| panic!("{name} at {w}x{h} under {setting:?}: {e}"));
            }
        }
    }
    let furthest = |name: &str| {
        let s = shader(name);
        let setting = ends(&s)
            .into_iter()
            .max_by_key(|t| reach(&s, t, 3840, 2160))
            .unwrap();
        piece(&s, &setting, 3840, 2160, 0)
    };
    let crt = Chain::new(
        ["scanlines", "curvature", "glow", "mask"]
            .map(furthest)
            .to_vec(),
    )
    .unwrap();
    assert_eq!(crt.passes(), 3);
    assert!(crt.reach() <= REACH_MAX, "{}", crt.reach());
    // the afterglow after scanlines ends the pass that curvature's smooth
    // reads would end anyway, so crt-afterglow draws in three passes too
    let afterglow = Chain::new(
        ["scanlines", "afterglow", "curvature", "glow", "mask"]
            .map(furthest)
            .to_vec(),
    )
    .unwrap();
    assert_eq!(afterglow.passes(), 3);
    assert!(afterglow.reach() <= REACH_MAX, "{}", afterglow.reach());
}

/// scanlines compiles and links with present on llvmpipe, keeps to its
/// declared reach of 0 at every end of its parameters, changes the
/// picture, and draws the same frame in tiles as whole.
#[test]
fn scanlines_compiles_with_present_and_keeps_to_its_reach_on_llvmpipe() {
    judge("scanlines");
}

/// sharpen compiles and links with present on llvmpipe, keeps to its
/// declared reach of 1, changes the picture, and draws the same frame in
/// tiles as whole.
#[test]
fn sharpen_compiles_with_present_and_keeps_to_its_reach_on_llvmpipe() {
    judge("sharpen");
}

/// mask compiles and links with present on llvmpipe, keeps to its
/// declared reach of 0, changes the picture, and draws the same frame in
/// tiles as whole.
#[test]
fn mask_compiles_with_present_and_keeps_to_its_reach_on_llvmpipe() {
    judge("mask");
}

/// curvature compiles and links with present on llvmpipe, keeps to the
/// reach its expression gives at the frame's size, changes the picture,
/// and draws the same frame in tiles as whole.
#[test]
fn curvature_compiles_with_present_and_keeps_to_its_reach_on_llvmpipe() {
    judge("curvature");
}

/// glow compiles and links with present on llvmpipe, keeps to its reach of
/// its radius and one, changes the picture, and draws the same frame in
/// tiles as whole.
#[test]
fn glow_compiles_with_present_and_keeps_to_its_reach_on_llvmpipe() {
    judge("glow");
}

/// The glow as it was written before it took the polynomial, turning each
/// of its 25 places into linear light through `vtToLinear()`: the code
/// after the packaged file's header.
const GLOW_EXACT: &str = r#"
vec4 apply(vec2 at) {
    vec4 own = SPATIAL_SMOOTH(at);
    float spread = float(radius) / 2.0;
    vec3 light = max(vtToLinear(own.rgb) - threshold, 0.0);
    float total = 1.0;
    for (int y = -2; y <= 2; y++) {
        for (int x = -2; x <= 2; x++) {
            if (x == 0 && y == 0) continue;
            vec2 offset = vec2(float(x), float(y)) * spread;
            float weight = exp(-0.5 * dot(offset, offset) / (spread * spread));
            vec3 c = vtToLinear(SPATIAL_SMOOTH(at + offset).rgb);
            light += weight * max(c - threshold, 0.0);
            total += weight;
        }
    }
    vec3 lit = vtToLinear(own.rgb) + strength * light / total;
    return vec4(vtToEncoded(min(lit, 1.0)), own.a);
}
"#;

/// The packaged glow turns the 24 places around a pixel into linear light
/// with a polynomial in place of `vtToLinear()`, which costs a GPU far
/// less. Drawn on llvmpipe at its defaults and at each end of its
/// parameters' ranges, it draws every channel of every pixel within one
/// level of the glow that turns each place through `vtToLinear()`, and a
/// frame with no light above the threshold exactly as that glow does.
#[test]
fn glow_draws_within_one_level_of_its_exact_srgb_math_on_llvmpipe() {
    let packaged = shader("glow");
    let text = FILES.iter().find(|(n, _)| *n == "glow").unwrap().1;
    let header = &text[..text.find("vec4 apply(vec2 at)").unwrap()];
    let file = Path::new(PACKAGE_SHADERS).join(format!("glow{SHADER_SUFFIX}"));
    let exact = read_shader("glow", &file, format!("{header}{GLOW_EXACT}").as_bytes())
        .unwrap_or_else(|f| panic!("{f:?}"));
    let term = colored(18, 5);
    let chain = |s: &Shader, setting: &Setting| {
        Spatial::Chain(Chain::new(vec![piece(s, setting, SIZE.width, SIZE.height, 0)]).unwrap())
    };
    for setting in ends(&packaged) {
        let (_, fast) = drawn(&term, chain(&packaged, &setting), SIZE, None);
        let (_, slow) = drawn(&term, chain(&exact, &setting), SIZE, None);
        let far = fast
            .iter()
            .zip(&slow)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        assert!(
            far <= 1,
            "glow under {setting:?} draws a channel {far} levels from its exact math"
        );
    }
    // a dark frame: no place reaches the default threshold of 0.5
    let mut dark = Terminal::new(18, 5, 0);
    let _ = dark.input(b"\x1b[48;2;40;0;90m\x1b[38;2;120;150;20mdark and dim");
    let at_defaults = defaults(&packaged);
    let (_, fast) = drawn(&dark, chain(&packaged, &at_defaults), SIZE, None);
    let (_, slow) = drawn(&dark, chain(&exact, &at_defaults), SIZE, None);
    let d = differ(&fast, &slow, SIZE);
    assert!(
        d.is_empty(),
        "{} pixels differ, the first at {:?}",
        d.len(),
        d.first()
    );
}

/// The `crt` preset's chain, scanlines, curvature, glow and mask, compiles
/// and links on llvmpipe in its three passes, and so does sharpen after
/// scanlines, which share one pass. The chains draw the same frame in
/// tiles as whole.
#[test]
fn the_packaged_shaders_compile_together_in_the_preset_s_chains_on_llvmpipe() {
    let term = colored(18, 5);
    for (names, passes) in [
        (&["scanlines", "curvature", "glow", "mask"][..], 3),
        (&["scanlines", "sharpen"][..], 1),
    ] {
        let chain = || chain_of(names, SIZE.width, SIZE.height);
        assert_eq!(chain().passes(), passes, "{names:?}");
        let (canvas, whole) = drawn(&term, Spatial::Chain(chain()), SIZE, None);
        assert!(
            !differ(&whole, &rgba(&canvas, SIZE), SIZE).is_empty(),
            "{names:?}"
        );
        let (_, tiled) = drawn(&term, Spatial::Chain(chain()), SIZE, Some(64));
        let d = differ(&whole, &tiled, SIZE);
        assert!(
            d.is_empty(),
            "{names:?}: {} pixels differ, the first at {:?}",
            d.len(),
            d.first()
        );
    }
}

/// roll compiles and links with present on llvmpipe, keeps to its
/// declared reach of 0, changes the picture at time 0, and draws the same
/// frame in tiles as whole.
#[test]
fn roll_compiles_with_present_and_keeps_to_its_reach_on_llvmpipe() {
    judge("roll");
}

/// afterglow compiles and links with present on llvmpipe, keeps to its
/// declared reach of 0, gives back the picture it reads off the clock,
/// and draws the same frame in tiles as whole.
#[test]
fn afterglow_compiles_with_present_and_keeps_to_its_reach_on_llvmpipe() {
    judge("afterglow");
}

/// A 60 Hz refresh, in nanoseconds.
const REFRESH: u64 = 16_666_667;

/// Draws `frames` in turn through one pipeline on llvmpipe, each a
/// terminal and the tick its frame takes, `None` for a frame off the
/// clock, through `spatial` at `size`, with the adapter's largest texture
/// held to `largest` pixels when given. Gives each frame's RGBA bytes. It
/// fails unless the pipeline keeps the chain, so the chain's passes
/// compiled and linked with present.
fn run(
    frames: &[(&Terminal, Option<Tick>)],
    spatial: &Spatial,
    size: Size,
    largest: Option<u32>,
) -> Vec<Vec<u8>> {
    let mut gl = match largest {
        Some(side) => PlatformGl::with_largest_texture(llvmpipe(), side),
        None => PlatformGl::new(llvmpipe()),
    };
    let mut renderer = Renderer::new(
        Font::new(Unifont::new(16)),
        size.width,
        size.height,
        RenderConfig::default(),
    );
    let config = Config {
        spatial: spatial.clone(),
        ..Config::default()
    };
    let mut pipeline = Pipeline::new(&mut gl, size, config).unwrap();
    let notes = pipeline.take_notes();
    assert_eq!(pipeline.spatial(), spatial, "{notes:?}");
    assert!(notes.is_empty(), "{notes:?}");
    let target: DrawTarget = gl.create_buffer(size).unwrap();
    let mut out = Vec::new();
    for (term, tick) in frames {
        pipeline.set_tick(&mut gl, *tick).unwrap();
        let state = DrawState {
            background: term.blank_background(),
            ..DrawState::default()
        };
        let frame = term.screen().frame(term.palette(), Age::NEVER);
        renderer
            .draw_gpu(&mut gl, &mut pipeline, &frame, &target, 0, &state, &[])
            .unwrap();
        let mut pixels = vec![0u8; (size.width * size.height * 4) as usize];
        gl.read(&target, size.rect(), &mut pixels).unwrap();
        out.push(pixels);
    }
    gl.free_target(target).unwrap();
    pipeline.free(&mut gl).unwrap();
    out
}

/// The tick of clock frame `n` of a display that starts its clock at
/// `start` nanoseconds and draws at 60 Hz.
fn tick(start: u64, n: u32) -> Tick {
    match n {
        0 => Tick::first(start),
        _ => Tick::new(start + u64::from(n) * REFRESH, n, REFRESH),
    }
}

/// The mean brightness of row `y` of an RGBA frame `size`, over its three
/// channels.
fn row_light(frame: &[u8], size: Size, y: u32) -> f64 {
    let start = (y * size.width * 4) as usize;
    let row = &frame[start..start + (size.width * 4) as usize];
    let sum: u64 = row
        .chunks(4)
        .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
        .sum();
    sum as f64 / f64::from(size.width * 3)
}

/// roll draws its bar where the time puts it: at time 0 at the top of
/// the picture, and half its default period of 8 seconds later across
/// the middle. An hour later the time has wrapped, and the frame is the
/// same, byte for byte, as at 4 seconds. The bar lifts each row it
/// covers above the row as drawn with no filter, and leaves the rows
/// half the picture away from it as they were.
#[test]
fn roll_draws_its_bar_where_the_time_puts_it_on_llvmpipe() {
    let s = shader("roll");
    let term = colored(18, 5);
    let chain = Spatial::Chain(
        Chain::new(vec![piece(&s, &defaults(&s), SIZE.width, SIZE.height, 0)]).unwrap(),
    );
    assert!(chain.clocked());
    const SECOND: u64 = 1_000_000_000;
    let frames = run(
        &[
            (&term, Some(tick(0, 0))),
            (&term, Some(tick(0, 1).next(4 * SECOND))),
            (&term, Some(Tick::new(3604 * SECOND, 2, REFRESH))),
        ],
        &chain,
        SIZE,
        None,
    );
    let (_, plain) = drawn(&term, Spatial::None, SIZE, None);
    let (top, middle) = (0, SIZE.height / 2);
    let lifted = |frame: &[u8], y| row_light(frame, SIZE, y) - row_light(&plain, SIZE, y);
    assert!(lifted(&frames[0], top) > 5.0, "{}", lifted(&frames[0], top));
    assert_eq!(lifted(&frames[0], middle), 0.0);
    assert!(
        lifted(&frames[1], middle) > 5.0,
        "{}",
        lifted(&frames[1], middle)
    );
    assert_eq!(lifted(&frames[1], top), 0.0);
    assert!(
        frames[2] == frames[1],
        "the frame an hour after 4 seconds differs from the frame at 4 seconds"
    );
}

/// Each channel of afterglow's output, from its input `now` and its
/// previous output `prev`, with the default decay of 0.6, rounded to the 8
/// bits the frame keeps.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value lies from 0 to 255 before it is cast"
)]
fn faded(now: u8, prev: u8) -> u8 {
    let prev = (f64::from(prev) / 255.0 * 0.6 - 1.0 / 255.0).max(0.0);
    let out = (f64::from(now) / 255.0).max(prev);
    (out * 255.0).round() as u8
}

/// afterglow over a run of frames at 60 Hz: text shows in the first two
/// frames and is gone from the third. The first frame reads an empty
/// history, so it draws its input as it is. Each later frame keeps the
/// brighter of its input and the frame before, dimmed by the decay and
/// one level, so the text fades and is gone by the twelfth frame. Off
/// the clock, the history is gone and the frame is its input again. The
/// run drawn in six tiles matches the run drawn whole.
#[test]
fn afterglow_fades_what_the_frame_before_showed_on_llvmpipe() {
    let s = shader("afterglow");
    let text = colored(18, 5);
    let blank = Terminal::new(18, 5, 0);
    let chain = || {
        Spatial::Chain(
            Chain::new(vec![piece(&s, &defaults(&s), SIZE.width, SIZE.height, 0)]).unwrap(),
        )
    };
    assert!(chain().clocked());
    let mut frames: Vec<(&Terminal, Option<Tick>)> = vec![(&text, Some(tick(0, 0)))];
    frames.push((&text, Some(tick(0, 1))));
    for n in 2..12 {
        frames.push((&blank, Some(tick(0, n))));
    }
    frames.push((&blank, None));
    let whole = run(&frames, &chain(), SIZE, None);
    let (_, lit) = drawn(&text, Spatial::None, SIZE, None);
    let (_, dark) = drawn(&blank, Spatial::None, SIZE, None);
    assert_ne!(lit, dark);
    let mut want = lit.clone();
    for (n, got) in whole.iter().enumerate().take(12) {
        let input = if n < 2 { &lit } else { &dark };
        if n > 0 {
            for (i, w) in want.iter_mut().enumerate() {
                *w = if i % 4 == 3 {
                    input[i]
                } else {
                    faded(input[i], *w)
                };
            }
        }
        let off: Vec<usize> = (0..got.len())
            .filter(|&i| got[i].abs_diff(want[i]) > 1)
            .collect();
        assert!(
            off.is_empty(),
            "frame {n}: {} channels differ from the fade, the first at {:?}: {} not {}",
            off.len(),
            off.first(),
            off.first().map_or(0, |&i| got[i]),
            off.first().map_or(0, |&i| want[i])
        );
        // keep the frame drawn, as the history does, so a level of
        // rounding does not add up over the run
        want.clone_from(got);
    }
    assert_ne!(whole[2], dark, "the third frame shows no afterglow");
    assert_eq!(
        whole[11], dark,
        "the text has not faded by the twelfth frame"
    );
    assert_eq!(whole[12], dark, "off the clock");
    let tiled = run(&frames, &chain(), SIZE, Some(64));
    for (n, (a, b)) in whole.iter().zip(&tiled).enumerate() {
        let d = differ(a, b, SIZE);
        assert!(
            d.is_empty(),
            "frame {n}: the tiled run shows a seam: {} pixels differ, the first at {:?}",
            d.len(),
            d.first()
        );
    }
}

/// The chain of the `crt-afterglow` preset, scanlines, afterglow,
/// curvature, glow and mask at their defaults, compiles and links on
/// llvmpipe in three passes and draws on the clock: its third frame, once
/// the text is gone, still shows the text's afterglow, and the run drawn
/// in six tiles matches the run drawn whole.
#[test]
fn the_crt_afterglow_chain_compiles_and_draws_on_the_clock_on_llvmpipe() {
    let names = ["scanlines", "afterglow", "curvature", "glow", "mask"];
    let chain = || Spatial::Chain(chain_of(&names, SIZE.width, SIZE.height));
    assert!(chain().clocked());
    let text = colored(18, 5);
    let blank = Terminal::new(18, 5, 0);
    let frames = [
        (&text, Some(tick(0, 0))),
        (&text, Some(tick(0, 1))),
        (&blank, Some(tick(0, 2))),
        (&blank, None),
    ];
    let whole = run(&frames, &chain(), SIZE, None);
    assert_ne!(whole[2], whole[3], "the third frame shows no afterglow");
    let tiled = run(&frames, &chain(), SIZE, Some(64));
    for (n, (a, b)) in whole.iter().zip(&tiled).enumerate() {
        let d = differ(a, b, SIZE);
        assert!(
            d.is_empty(),
            "frame {n}: {} pixels differ, the first at {:?}",
            d.len(),
            d.first()
        );
    }
}

/// The presets that use the packaged shaders, read on a fresh install as
/// a head reads them: the list of a fresh install activates every shader
/// the package ships, `roll` and `afterglow` among them, so `crt` and
/// `crt-afterglow` each read with all their shaders. `crt-afterglow`'s
/// chain holds the afterglow after scanlines and puts its displays on the
/// frame clock, and `crt`'s does not.
#[test]
fn the_crt_presets_read_on_a_fresh_install_and_only_crt_afterglow_animates() {
    use vtium_settings::batch::{Batch, Entry};
    let install = Path::new(env!("CARGO_MANIFEST_DIR")).join("install");
    let dir = crate::scratch::Scratch::new("shader-file-presets");
    let (looks, shaders) = (dir.join("looks"), dir.join("shaders"));
    for name in ["crt", "crt-afterglow"] {
        let file = format!("{name}.vtlook");
        let text = std::fs::read(install.join("looks").join(&file)).unwrap();
        crate::scratch::file(&looks.join(&file), &text, 0o644);
    }
    for (name, text) in FILES {
        let file = shaders.join(format!("{name}{SHADER_SUFFIX}"));
        crate::scratch::file(&file, text.as_bytes(), 0o644);
    }
    let none = Path::new("/nonexistent/vtium-shader-file-presets");
    let fresh = Batch::fresh_install(none, none, &shaders, None, &[], none);
    let active: Vec<std::path::PathBuf> = fresh
        .entries()
        .iter()
        .map(|Entry::Path(p)| p.clone())
        .collect();
    for name in ["roll", "afterglow"] {
        let file = shaders.join(format!("{name}{SHADER_SUFFIX}"));
        assert!(fresh.holds(&file), "{name}");
    }
    for (name, filters, clocked) in [
        (
            "crt",
            &["scanlines", "curvature", "glow", "mask"][..],
            false,
        ),
        (
            "crt-afterglow",
            &["scanlines", "afterglow", "curvature", "glow", "mask"][..],
            true,
        ),
    ] {
        let (chosen, said) = crate::head::look::read_test_vtlook(
            "console",
            name,
            (&[&looks], &[&shaders]),
            &dir,
            &active,
        );
        assert_eq!(said, None, "{name}");
        let spatial = chosen.chain_at(1280, 800).unwrap();
        let pieces: Vec<&str> = match &spatial {
            Spatial::Chain(c) => c.pieces().iter().map(Piece::name).collect(),
            _ => Vec::new(),
        };
        assert_eq!(pieces, filters, "{name}");
        assert_eq!(spatial.clocked(), clocked, "{name}");
    }
}
