//! A vtlook's spatial filters on Mesa's llvmpipe, through the adapter: the
//! places and the colors a piece of GLSL reads, the clamp to its reach,
//! the passes and their intermediate frames, the smooth read, the tiles,
//! and a piece the driver refuses. The stand-in GL draws no pixel of
//! present or of a pass, so these tests judge the pixels; vtium-render's
//! `tests/gpu_spatial.rs` judges the calls.
//!
//! References:
//! - ADR-1304 D17: the three verification cases, places from the top left at a pixel's center and encoded color.
//! - ADR-1304 D3: the reach clamp, the passes and their intermediate frames, and the overlap of the tiles at twice the chain's reach.
//! - ADR-1304 D18: the smooth read's verification cases, its clamp at the reach less half a pixel among them.
//! - ADR-1304 D6: a refused compile compiles present again without the pieces.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]

use std::sync::Arc;

use vtium_font::{Font, Unifont};
use vtium_render::gpu::{
    Chain, Config, DrawTarget, Gl, Param, Piece, Pipeline, Size, Spatial, Work,
};
use vtium_render::{Canvas, Config as RenderConfig, DrawState, Orientation, Renderer};
use vtium_term::{Age, Terminal};

use super::{PlatformGl, platform};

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

/// One filter `name` of `code`, reaching `reach` pixels, reading
/// `reads`, with `params`.
fn piece(name: &str, code: &str, reach: u32, reads: u32, params: Vec<(&str, Param)>) -> Piece {
    let params = params.into_iter().map(|(n, v)| (n.to_owned(), v)).collect();
    Piece::new(name, Arc::from(code), reach, reads, params).unwrap()
}

fn chain(pieces: Vec<Piece>) -> Spatial {
    Spatial::Chain(Chain::new(pieces).unwrap())
}

/// A chain of one piece that reads a parameter of each kind, and draws
/// its input unchanged unless they are unlike the values set here.
pub(super) fn every_kind() -> Chain {
    let code = "// a test's piece: each parameter by its bare name\n\
        vec4 apply(vec2 at) {\n\
            vec4 c = SPATIAL_IN(at);\n\
            bool set = strength == 0.25 && size == 3 && kind == 2 && lit && tint == vec3(1.0, 0.0, 0.2);\n\
            return set ? c : vec4(1.0, 0.0, 1.0, 1.0);\n\
        }\n";
    let params = vec![
        ("strength", Param::Number(0.25)),
        ("size", Param::Integer(3)),
        ("kind", Param::Choice(2)),
        ("lit", Param::Switch(true)),
        ("tint", Param::Color([255, 0, 51])),
    ];
    Chain::new(vec![piece("every-kind", code, 0, 1, params)]).unwrap()
}

/// A chain of two pieces, the second reading the first a pixel away.
pub(super) fn two_pieces() -> Chain {
    let first = piece(
        "first",
        "vec4 apply(vec2 at) { return SPATIAL_IN(at) * 0.5; }",
        0,
        1,
        Vec::new(),
    );
    let second = piece(
        "second",
        "vec4 apply(vec2 at) { return SPATIAL_IN(at) + SPATIAL_IN(at + vec2(1.0, 0.0)); }",
        1,
        2,
        Vec::new(),
    );
    Chain::new(vec![first, second]).unwrap()
}

/// A chain of three passes: a shift, a smooth read that takes a parameter
/// of each kind in a pass of its own, and a second shift with a filter of
/// its own pixel in present's pass.
pub(super) fn three_passes() -> Chain {
    let code = "vec4 apply(vec2 at) {\n\
            bool set = strength == 0.25 && size == 3 && kind == 2 && lit && tint == vec3(1.0, 0.0, 0.2);\n\
            return set ? SPATIAL_SMOOTH(at + vec2(0.5, 0.0)) : vec4(1.0, 0.0, 1.0, 1.0);\n\
        }\n";
    let params = vec![
        ("strength", Param::Number(0.25)),
        ("size", Param::Integer(3)),
        ("kind", Param::Choice(2)),
        ("lit", Param::Switch(true)),
        ("tint", Param::Color([255, 0, 51])),
    ];
    let chain = Chain::new(vec![
        shift("first"),
        piece("smooth", code, 1, 1, params),
        shift("second"),
        invert(),
    ])
    .unwrap();
    assert_eq!(chain.passes(), 3);
    chain
}

/// The pixels a pipeline set up with `spatial` presents into a buffer of
/// `size` turned as `orientation` says, over an upright frame of the
/// border alone, as RGBA bytes.
fn presented(spatial: Spatial, size: Size, orientation: Orientation) -> Vec<u8> {
    let mut gl = PlatformGl::new(llvmpipe());
    let config = Config {
        spatial: spatial.clone(),
        ..Config::default()
    };
    let mut pipeline = Pipeline::turned(&mut gl, size, orientation, config).unwrap();
    let notes = pipeline.take_notes();
    assert_eq!(pipeline.spatial(), &spatial, "{notes:?}");
    let target = gl.create_buffer(size).unwrap();
    pipeline
        .frame(&mut gl, &Work::new(0x20_4080, &[], &[]), &target, 0)
        .unwrap();
    let mut out = vec![0u8; (size.width * size.height * 4) as usize];
    gl.read(&target, size.rect(), &mut out).unwrap();
    gl.free_target(target).unwrap();
    pipeline.free(&mut gl).unwrap();
    out
}

/// The pixel at `x`, `y` of RGBA bytes `width` pixels across.
fn at(out: &[u8], width: u32, x: u32, y: u32) -> [u8; 3] {
    let i = ((y * width + x) * 4) as usize;
    [out[i], out[i + 1], out[i + 2]]
}

/// The byte a channel of `v`, from 0 to 1, lands on, give or take the
/// driver's rounding.
fn near(byte: u8, v: f64) -> bool {
    (f64::from(byte) - v * 255.0).abs() <= 1.0
}

/// D17's first case. A piece that writes `at.y / SPATIAL_SIZE.y` as green
/// draws black at the upright frame's top row and near white at its
/// bottom, each row the center of its pixel, `at.x / SPATIAL_SIZE.x` as
/// red likewise across, and the fractions of `at` add to one, since a
/// place is a pixel's center. On a display turned a quarter clockwise, the
/// upright frame's top row lands on the display's right column, which
/// present turns there: the piece never turns a place itself.
#[test]
fn a_piece_reads_places_from_the_top_left_at_pixel_centers_on_llvmpipe() {
    let code = "vec4 apply(vec2 at) {\n\
        return vec4(at.x / SPATIAL_SIZE.x, at.y / SPATIAL_SIZE.y, fract(at.x) + fract(at.y), 1.0);\n\
    }\n";
    let gradient = || chain(vec![piece("gradient", code, 0, 1, Vec::new())]);
    // tall enough that the top row's center is under half a level
    let size = Size::new(64, 256);
    let out = presented(gradient(), size, Orientation::Normal);
    // the top row's green is black, the bottom row's near white
    assert!((0..64).all(|x| at(&out, 64, x, 0)[1] == 0));
    assert!((0..64).all(|x| at(&out, 64, x, 255)[1] >= 254));
    for y in 0..256 {
        for x in 0..64 {
            let [r, g, b] = at(&out, 64, x, y);
            let (cx, cy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            assert!(
                near(r, cx / 64.0) && near(g, cy / 256.0) && b == 255,
                "{x},{y}: {r} {g} {b}"
            );
        }
    }
    // turned a quarter clockwise: the display is 256 across and 64 down,
    // and the upright pixel x, y lands at 255 - y, x
    let size = Size::new(256, 64);
    let out = presented(gradient(), size, Orientation::Right);
    for dy in 0..64 {
        for dx in 0..256 {
            let (x, y) = (dy, 255 - dx);
            let [r, g, b] = at(&out, 256, dx, dy);
            let (cx, cy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            assert!(
                near(r, cx / 64.0) && near(g, cy / 256.0) && b == 255,
                "{dx},{dy}: {r} {g} {b}"
            );
        }
    }
}

/// `SPATIAL_PANEL(at)` names the display's own pixel that the place lands
/// on, and `SPATIAL_TURN` the turn in degrees, at each of the four turns:
/// a piece that writes its panel pixel's column and row as red and green
/// finds them in the pixel it wrote.
#[test]
fn the_panel_pixel_is_the_display_pixel_a_place_lands_on_at_every_turn_on_llvmpipe() {
    let code = "vec4 apply(vec2 at) {\n\
        ivec2 p = ivec2(SPATIAL_PANEL(at));\n\
        return vec4(vec2(p) / 255.0, float(SPATIAL_TURN) / 360.0, 1.0);\n\
    }\n";
    let size = Size::new(200, 120);
    for (orientation, turn) in [
        (Orientation::Normal, 0.0),
        (Orientation::Right, 90.0),
        (Orientation::UpsideDown, 180.0),
        (Orientation::Left, 270.0),
    ] {
        let panel = chain(vec![piece("panel", code, 0, 1, Vec::new())]);
        let out = presented(panel, size, orientation);
        for y in 0..size.height {
            for x in 0..size.width {
                let [r, g, b] = at(&out, size.width, x, y);
                assert_eq!(
                    (u32::from(r), u32::from(g)),
                    (x, y),
                    "{orientation:?} at {x},{y}"
                );
                assert!(near(b, turn / 360.0), "{orientation:?}: turn {b}");
            }
        }
    }
}

/// A terminal of cells in many colors, foreground and background, which
/// moves most pixels from the one beside it.
fn colored(columns: usize, rows: usize) -> Terminal {
    let mut term = Terminal::new(columns, rows, 0);
    let mut bytes = Vec::new();
    for i in 0..u32::try_from(columns * rows).unwrap() {
        let (r, g, b) = (i % 256, 255 - i % 256, i * 7 % 256);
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

/// `term` drawn on the CPU path, and on llvmpipe through `spatial` with
/// the adapter's largest texture held to `largest` pixels when given, at
/// `size`: the CPU path's canvas and the GPU path's RGBA bytes.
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

/// The CPU path's pixel at `x`, `y` as red, green and blue.
fn cpu(canvas: &Canvas, x: u32, y: u32) -> [u8; 3] {
    let [_, r, g, b] = canvas.pixel(x, y).unwrap().to_be_bytes();
    [r, g, b]
}

/// D17's second case. A piece that returns `SPATIAL_IN(at + vec2(1.0,
/// 0.0))` moves the picture left by exactly one pixel, each pixel its
/// right neighbour's bytes with nothing blended, and the last column
/// keeps its own, the nearest pixel at the frame's edge. The same piece
/// declared with a reach of 0 reads within it, its own pixel, so the
/// picture stays where it was: the prelude clamps every read to the
/// declared reach.
#[test]
fn a_read_one_pixel_right_moves_the_picture_left_by_exactly_one_pixel_on_llvmpipe() {
    let code = "vec4 apply(vec2 at) { return SPATIAL_IN(at + vec2(1.0, 0.0)); }";
    let term = colored(16, 4);
    let size = Size::new(132, 67);
    let (canvas, out) = drawn(
        &term,
        chain(vec![piece("left", code, 1, 1, Vec::new())]),
        size,
        None,
    );
    for y in 0..size.height {
        for x in 0..size.width {
            let want = cpu(&canvas, (x + 1).min(size.width - 1), y);
            assert_eq!(at(&out, size.width, x, y), want, "{x},{y}");
        }
    }
    let (canvas, out) = drawn(
        &term,
        chain(vec![piece("left", code, 0, 1, Vec::new())]),
        size,
        None,
    );
    for y in 0..size.height {
        for x in 0..size.width {
            assert_eq!(
                at(&out, size.width, x, y),
                cpu(&canvas, x, y),
                "reach 0: {x},{y}"
            );
        }
    }
}

/// D17's third case. `vtToEncoded(vtToLinear(c))` gives back each of the
/// 256 levels of each channel once written to the 8-bit buffer: cells
/// whose backgrounds and letters hold every level of red, green and blue
/// draw through it as the CPU path draws them, byte for byte.
#[test]
fn encoded_to_linear_and_back_keeps_every_level_on_llvmpipe() {
    let code = "vec4 apply(vec2 at) {\n\
        vec4 c = SPATIAL_IN(at);\n\
        return vec4(vtToEncoded(vtToLinear(c.rgb)), c.a);\n\
    }\n";
    let term = colored(16, 16);
    let size = Size::new(132, 259);
    let (canvas, out) = drawn(
        &term,
        chain(vec![piece("linear", code, 0, 1, Vec::new())]),
        size,
        None,
    );
    let mut seen = [[false; 256]; 3];
    for y in 0..size.height {
        for x in 0..size.width {
            let want = cpu(&canvas, x, y);
            assert_eq!(at(&out, size.width, x, y), want, "{x},{y}");
            for (c, &v) in want.iter().enumerate() {
                seen[c][usize::from(v)] = true;
            }
        }
    }
    assert!(
        seen.iter().all(|s| s.iter().all(|&v| v)),
        "a level is missing from the frame"
    );
}

/// A piece that reads two pixels on each side, and shades by its place,
/// draws the same frame from six tiles as from one, byte for byte: the
/// tiles overlap by twice the chain's reach, so each pixel a tile owns has
/// every pixel the piece reads in that tile, and each tile's places and
/// reads are the upright frame's, not the tile's own.
#[test]
fn a_frame_in_tiles_matches_the_frame_in_one_on_llvmpipe() {
    let code = "vec4 apply(vec2 at) {\n\
        vec4 sum = vec4(0.0);\n\
        for (int dy = -2; dy <= 2; dy++) {\n\
            sum += SPATIAL_IN(at + vec2(float(dy), float(dy))) * 0.6;\n\
            sum += SPATIAL_IN(at + vec2(float(-dy), float(dy))) * 0.4;\n\
        }\n\
        return mix(sum / 5.0, vec4(at / SPATIAL_SIZE, 0.0, 1.0), 0.25);\n\
    }\n";
    let blur = || chain(vec![piece("blur", code, 2, 10, Vec::new())]);
    let term = colored(18, 5);
    let size = Size::new(148, 83);
    let (_, whole) = drawn(&term, blur(), size, None);
    let (_, tiled) = drawn(&term, blur(), size, Some(64));
    let differ: Vec<(u32, u32)> = (0..size.height)
        .flat_map(|y| (0..size.width).map(move |x| (x, y)))
        .filter(|&(x, y)| at(&whole, size.width, x, y) != at(&tiled, size.width, x, y))
        .collect();
    assert!(
        differ.is_empty(),
        "{} pixels differ, the first at {:?}",
        differ.len(),
        differ.first()
    );
}

/// A piece the driver refuses leaves the pipeline set up: present is
/// compiled again without the vtlook's filters, the display draws as a
/// pipeline with none would, and one note for the log carries the
/// driver's log on one line, naming the line of the piece's file.
#[test]
fn a_piece_the_driver_refuses_draws_the_frame_without_filters_on_llvmpipe() {
    let code = "// line 1\n// line 2\nvec4 apply(vec2 at) { return SPATIAL_IN(at) * nowhere; }\n";
    let mut gl = PlatformGl::new(llvmpipe());
    let config = Config {
        spatial: chain(vec![piece("broken", code, 0, 1, Vec::new())]),
        ..Config::default()
    };
    let size = Size::new(64, 40);
    let mut pipeline = Pipeline::new(&mut gl, size, config).unwrap();
    assert_eq!(pipeline.spatial(), &Spatial::None);
    let notes = pipeline.take_notes();
    assert_eq!(notes.len(), 1, "{notes:?}");
    let note = &notes[0];
    assert!(
        note.contains("compiling the spatial filters failed") && note.contains("nowhere"),
        "{note}"
    );
    assert!(!note.contains('\n'), "{note}");
    // the driver names the piece's source string, 1, and its line, 3
    assert!(note.contains("1:3"), "{note}");
    let target = gl.create_buffer(size).unwrap();
    pipeline
        .frame(&mut gl, &Work::new(0x20_4080, &[], &[]), &target, 0)
        .unwrap();
    let mut out = vec![0u8; (size.width * size.height * 4) as usize];
    gl.read(&target, size.rect(), &mut out).unwrap();
    assert!(out.chunks(4).all(|p| p == [0x20, 0x40, 0x80, 255]));
    gl.free_target(target).unwrap();
    pipeline.free(&mut gl).unwrap();
    assert_eq!(gl.ledger().live(), (0, 0, 0));
}

/// Each parameter reaches its piece through the adapter as the type of its
/// kind, and with the value the vtlook set: a piece that reads a number,
/// an integer, a choice, on/off and a color draws the frame unchanged only
/// when every one holds what was set, and magenta otherwise. The same
/// holds in a pass before present's, whose frame the last pass inverts.
#[test]
fn each_parameter_reaches_its_piece_as_its_kinds_type_on_llvmpipe() {
    let size = Size::new(64, 40);
    let out = presented(Spatial::Chain(every_kind()), size, Orientation::Normal);
    assert!(
        out.chunks(4).all(|p| p == [0x20, 0x40, 0x80, 255]),
        "{:?}",
        &out[..8]
    );
    let out = presented(Spatial::Chain(three_passes()), size, Orientation::Normal);
    assert!(
        out.chunks(4).all(|p| p == [0xdf, 0xbf, 0x7f, 255]),
        "{:?}",
        &out[..8]
    );
}

/// A piece that reads its input one pixel to the right, `reach` 1.
fn shift(name: &str) -> Piece {
    piece(
        name,
        "vec4 apply(vec2 at) { return SPATIAL_IN(at + vec2(1.0, 0.0)); }",
        1,
        1,
        Vec::new(),
    )
}

/// A piece that inverts its own pixel's color, reach 0.
fn invert() -> Piece {
    piece(
        "invert",
        "vec4 apply(vec2 at) { vec4 c = SPATIAL_IN(at); return vec4(1.0 - c.rgb, c.a); }",
        0,
        1,
        Vec::new(),
    )
}

/// The pixels of `out`, `size`, that are not `want(x, y)`.
fn unlike(out: &[u8], size: Size, want: impl Fn(u32, u32) -> [u8; 3]) -> Vec<(u32, u32)> {
    (0..size.height)
        .flat_map(|y| (0..size.width).map(move |x| (x, y)))
        .filter(|&(x, y)| at(out, size.width, x, y) != want(x, y))
        .collect()
}

/// Each pass of a chain reads the frame the pass before drew: two shifts
/// one pixel right, each a pass of its own, move the picture left by two
/// pixels, and three shifts, which write their two intermediate frames in
/// turn, by three. A filter that reads only its own pixel after them joins
/// present's pass. At the right edge each pass takes the nearest pixel,
/// so the last columns repeat the frame's last column.
#[test]
fn each_pass_reads_the_frame_the_pass_before_drew_on_llvmpipe() {
    let term = colored(16, 4);
    let size = Size::new(132, 67);
    let last = size.width - 1;
    for n in [2u32, 3] {
        let mut pieces: Vec<Piece> = (0..n).map(|k| shift(&format!("shift{k}"))).collect();
        pieces.push(invert());
        let chain = Chain::new(pieces).unwrap();
        assert_eq!(chain.passes(), n as usize);
        let (canvas, out) = drawn(&term, Spatial::Chain(chain), size, None);
        let differ = unlike(&out, size, |x, y| {
            cpu(&canvas, (x + n).min(last), y).map(|c| 255 - c)
        });
        assert!(
            differ.is_empty(),
            "{n} passes: {} pixels differ, the first at {:?}",
            differ.len(),
            differ.first()
        );
    }
}

/// A chain of three passes, each reading two pixels around the one it
/// writes and shading by its place, draws the same frame in six tiles as
/// in one: the tiles overlap by twice the chain's reach, its passes'
/// reaches together, so every pass's output is right wherever the next
/// pass reads it.
#[test]
fn a_chain_of_passes_in_tiles_matches_the_chain_in_one_on_llvmpipe() {
    let code = "vec4 apply(vec2 at) {\n\
        vec4 sum = SPATIAL_IN(at + vec2(-2.0, 1.0)) + SPATIAL_IN(at + vec2(2.0, -2.0));\n\
        return mix(sum * 0.5, vec4(at / SPATIAL_SIZE, 0.0, 1.0), 0.2);\n\
    }\n";
    let blur = || {
        let pieces = (0..3)
            .map(|k| piece(&format!("blur{k}"), code, 2, 2, Vec::new()))
            .collect();
        Spatial::Chain(Chain::new(pieces).unwrap())
    };
    let term = colored(18, 5);
    let size = Size::new(148, 83);
    let (_, whole) = drawn(&term, blur(), size, None);
    let (_, tiled) = drawn(&term, blur(), size, Some(64));
    let differ = unlike(&tiled, size, |x, y| at(&whole, size.width, x, y));
    assert!(
        differ.is_empty(),
        "{} pixels differ, the first at {:?}",
        differ.len(),
        differ.first()
    );
}

/// The reference blend of the smooth read's verification: the even mix of
/// two pixels, each channel weighed in 32-bit floats and rounded once to
/// a byte.
fn even_mix(a: [u8; 3], b: [u8; 3]) -> [u8; 3] {
    let mut out = [0u8; 3];
    for c in 0..3 {
        let v = (0.5 * f32::from(a[c]) / 255.0 + 0.5 * f32::from(b[c]) / 255.0) * 255.0;
        // a mix of two bytes is a byte
        out[c] = (0..=255u8)
            .find(|&n| f32::from(n) == (v + 0.5).floor())
            .unwrap();
    }
    out
}

/// The pixels of `out`, `size`, more than one level in any channel from
/// `want(x, y)`, and how many of `out`'s pixels hold a blend of two
/// different pixels at all, which shows the test can tell a blend from
/// either pixel.
fn beyond_a_level(
    out: &[u8],
    size: Size,
    want: impl Fn(u32, u32) -> [u8; 3],
) -> Vec<(u32, u32, [u8; 3], [u8; 3])> {
    (0..size.height)
        .flat_map(|y| (0..size.width).map(move |x| (x, y)))
        .filter_map(|(x, y)| {
            let (got, want) = (at(out, size.width, x, y), want(x, y));
            let far = got.iter().zip(want).any(|(&g, w)| g.abs_diff(w) > 1);
            far.then_some((x, y, got, want))
        })
        .collect()
}

/// One smooth reader of `reach` that reads `SPATIAL_SMOOTH(at + by)`.
fn smooth(reach: u32, by: &str) -> Spatial {
    let code = format!("vec4 apply(vec2 at) {{ return SPATIAL_SMOOTH(at + {by}); }}");
    Spatial::Chain(Chain::new(vec![piece("smooth", &code, reach, 1, Vec::new())]).unwrap())
}

/// D18's first case. A smooth read half a pixel to the right draws each
/// pixel as the even mix of itself and its right neighbour, within one
/// level of the reference blend; a pixel at the frame's right edge mixes
/// with itself. The frame's cells differ in every channel from their
/// neighbours, so a read through nearest filtering, which returns one of
/// the two pixels, misses the blend by far more than a level.
#[test]
fn a_smooth_read_half_a_pixel_right_is_the_even_mix_of_a_pixel_and_its_neighbour_on_llvmpipe() {
    let term = colored(16, 4);
    let size = Size::new(132, 67);
    let last = size.width - 1;
    let (canvas, out) = drawn(&term, smooth(1, "vec2(0.5, 0.0)"), size, None);
    let want = |x: u32, y: u32| even_mix(cpu(&canvas, x, y), cpu(&canvas, (x + 1).min(last), y));
    let far = beyond_a_level(&out, size, want);
    assert!(
        far.is_empty(),
        "{} pixels differ, the first {:?}",
        far.len(),
        far.first()
    );
    // the blend is seen: many pixels lie between two that differ
    let mixed = (0..size.height)
        .flat_map(|y| (0..last).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let (a, b) = (cpu(&canvas, x, y), cpu(&canvas, x + 1, y));
            a.iter().zip(b).any(|(&p, q)| p.abs_diff(q) > 8)
        })
        .count();
    assert!(
        mixed > 500,
        "only {mixed} pixels lie between two that differ"
    );
}

/// D18's second case: a smooth read at a pixel's center returns the pixel
/// exactly, byte for byte.
#[test]
fn a_smooth_read_at_a_pixels_center_returns_the_pixel_on_llvmpipe() {
    let term = colored(16, 4);
    let size = Size::new(132, 67);
    let (canvas, out) = drawn(&term, smooth(1, "vec2(0.0)"), size, None);
    let differ = unlike(&out, size, |x, y| cpu(&canvas, x, y));
    assert!(
        differ.is_empty(),
        "{} pixels differ, the first at {:?}",
        differ.len(),
        differ.first()
    );
}

/// D18's third and fourth cases. A piece of reach 1 that asks for a smooth
/// read 1.25 pixels to the right is clamped to the reach less half a
/// pixel, and draws the even mix of each pixel and its right neighbour: a
/// clamp at the full reach would give the neighbour alone. Asked 3 pixels
/// away, it stays within its reach and draws the same mix, and its frame
/// in tiles matches its frame in one, byte for byte.
#[test]
fn a_smooth_read_past_its_reach_is_clamped_to_the_reach_less_half_a_pixel_on_llvmpipe() {
    let term = colored(16, 4);
    let size = Size::new(132, 67);
    let last = size.width - 1;
    for by in ["vec2(1.25, 0.0)", "vec2(3.0, 0.0)"] {
        let (canvas, out) = drawn(&term, smooth(1, by), size, None);
        let want =
            |x: u32, y: u32| even_mix(cpu(&canvas, x, y), cpu(&canvas, (x + 1).min(last), y));
        let far = beyond_a_level(&out, size, want);
        assert!(
            far.is_empty(),
            "{by}: {} pixels differ, the first {:?}",
            far.len(),
            far.first()
        );
    }
    let (_, whole) = drawn(&term, smooth(1, "vec2(3.0, -3.0)"), size, None);
    let (_, tiled) = drawn(&term, smooth(1, "vec2(3.0, -3.0)"), size, Some(64));
    let differ = unlike(&tiled, size, |x, y| at(&whole, size.width, x, y));
    assert!(
        differ.is_empty(),
        "{} pixels differ, the first at {:?}",
        differ.len(),
        differ.first()
    );
}

/// D18's fifth case: a piece of reach 0 that asks for a smooth read half a
/// pixel away returns each pixel exactly, since the clamp leaves only the
/// pixel's center, which the prelude reads with no filter.
#[test]
fn a_smooth_read_of_reach_0_returns_each_pixel_on_llvmpipe() {
    let term = colored(16, 4);
    let size = Size::new(132, 67);
    let (canvas, out) = drawn(&term, smooth(0, "vec2(0.5, 0.5)"), size, None);
    let differ = unlike(&out, size, |x, y| cpu(&canvas, x, y));
    assert!(
        differ.is_empty(),
        "{} pixels differ, the first at {:?}",
        differ.len(),
        differ.first()
    );
}

/// A smooth read in a later pass blends the intermediate frame the pass
/// before drew: a shift one pixel right, then a smooth read half a pixel
/// right in a pass of its own, draws each pixel as the even mix of the
/// pixels one and two to its right.
#[test]
fn a_smooth_read_in_a_later_pass_blends_the_intermediate_frame_on_llvmpipe() {
    let term = colored(16, 4);
    let size = Size::new(132, 67);
    let last = size.width - 1;
    let code = "vec4 apply(vec2 at) { return SPATIAL_SMOOTH(at + vec2(0.5, 0.0)); }";
    let chain = Chain::new(vec![
        shift("shift"),
        piece("smooth", code, 1, 1, Vec::new()),
    ])
    .unwrap();
    assert_eq!(chain.passes(), 2);
    let (canvas, out) = drawn(&term, Spatial::Chain(chain), size, None);
    let want = |x: u32, y: u32| {
        even_mix(
            cpu(&canvas, (x + 1).min(last), y),
            cpu(&canvas, (x + 2).min(last), y),
        )
    };
    let far = beyond_a_level(&out, size, want);
    assert!(
        far.is_empty(),
        "{} pixels differ, the first {:?}",
        far.len(),
        far.first()
    );
}
