//! A vtlook's spatial filters on the stand-in GL (ADR-1304 D1, D3, D6):
//! where the chain joins present, the inputs the ledger checks, the tiles'
//! overlap, damage, and what a refused compile or a failed table leaves.
//! The stand-in draws no pixel of present, so these tests judge the calls;
//! vtium's `src/gpu/spatial_tests.rs` judges the pixels on llvmpipe.
#![cfg(all(feature = "gpu", feature = "filters"))]

use std::sync::Arc;

use vtium_render::Rect;
use vtium_render::gpu::{
    Call, Chain, Color, Config, ErrorKind, Filter, Gl, Input, InputKind, Limits, Op, Param, Piece,
    Pipeline, Quad, Size, Source, Spatial, StandIn, Tick, Work, tiles,
};

const DISPLAY: Size = Size::new(64, 32);
const BORDER: u32 = 0x0010_2030;
const HEAD: &str = include_str!("../src/gpu/glsl/present_head.frag");
const PRELUDE: &str = include_str!("../src/gpu/glsl/spatial_prelude.frag");
const MAIN: &str = include_str!("../src/gpu/glsl/present_main.frag");
const CELL_VERT: &str = include_str!("../src/gpu/glsl/cell.vert");

/// How many programs the composition compiles before present's at set-up.
fn programs() -> usize {
    let mut gl = StandIn::new();
    let p = Pipeline::new(&mut gl, DISPLAY, Config::default()).unwrap();
    let compiled = gl
        .calls()
        .iter()
        .filter(|c| matches!(c, Call::Compile(_)))
        .count();
    p.free(&mut gl).unwrap();
    compiled - 1
}

/// A present draw: the names of its inputs, and its `ivec4` inputs'
/// values.
type PresentDraw = (Vec<&'static str>, Vec<(&'static str, [i32; 4])>);

fn rect(x: u32, y: u32, width: u32, height: u32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// A piece named `name` that reads its own pixel, or `reach` pixels from
/// it, with `params`.
fn piece(name: &str, reach: u32, params: Vec<(&str, Param)>) -> Piece {
    let params = params.into_iter().map(|(n, v)| (n.to_owned(), v)).collect();
    Piece::new(
        name,
        Arc::from("vec4 apply(vec2 at) { return SPATIAL_IN(at); }\n"),
        reach,
        1,
        params,
    )
    .unwrap()
}

/// A chain of a mask that takes a parameter of each kind and reads its own
/// pixel, then a sharpen that reads `reach` pixels around it.
fn chain(reach: u32) -> Spatial {
    let mask = piece(
        "mask",
        0,
        vec![
            ("strength", Param::Number(0.3)),
            ("size", Param::Integer(2)),
            ("kind", Param::Choice(1)),
            ("lit", Param::Switch(false)),
            ("tint", Param::Color([255, 176, 0])),
        ],
    );
    let sharpen = piece("sharpen", reach, vec![("amount", Param::Number(0.5))]);
    Spatial::Chain(Chain::new(vec![mask, sharpen]).unwrap())
}

fn with(spatial: Spatial) -> Config {
    Config {
        spatial,
        ..Config::default()
    }
}

/// The fragment shader of the last program compiled.
fn last_compiled(gl: &StandIn) -> String {
    gl.calls()
        .iter()
        .rev()
        .find_map(|c| match c {
            Call::Compile(t) => Some(t.clone()),
            _ => None,
        })
        .unwrap()
}

/// Present's draws since the calls were last forgotten: the names of
/// their inputs and the values of their `ivec4` inputs.
fn present_draws(gl: &StandIn) -> Vec<PresentDraw> {
    let draws = gl.calls().iter().filter_map(|c| match c {
        Call::Draw { inputs, .. } => Some(inputs.clone()),
        _ => None,
    });
    draws
        .zip(gl.seen())
        .filter(|(inputs, _)| inputs.contains(&"frame") && inputs.contains(&"target_size"))
        .map(|(inputs, seen)| (inputs, seen.ivec4.clone()))
        .collect()
}

// A chain joins present after its head and the prelude, before present's
// main, and each parameter is an input of the program: a uniform named
// for its filter, of the type that carries its kind. Each present draw
// gives the tile's place and the frame's size, and each parameter's
// value.
#[test]
fn a_chain_joins_present_after_the_prelude_with_each_parameter_an_input() {
    let mut gl = StandIn::new();
    let mut p = Pipeline::new(&mut gl, DISPLAY, with(chain(1))).unwrap();
    assert_eq!(p.spatial(), &chain(1));
    let text = last_compiled(&gl);
    let place = |s: &str| text.find(s).unwrap_or_else(|| panic!("{s} in\n{text}"));
    assert_eq!(place(HEAD), 0);
    assert!(place(PRELUDE) == HEAD.len());
    assert!(place("// spatial filter 1, mask") < place("// spatial filter 2, sharpen"));
    assert!(text.ends_with(MAIN));
    for line in [
        "uniform float mask_strength;",
        "uniform int mask_size;",
        "uniform int mask_kind;",
        "uniform bool mask_lit;",
        "uniform vec3 mask_tint;",
        "uniform float sharpen_amount;",
    ] {
        assert!(text.lines().any(|l| l == line), "{line}");
    }

    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    gl.clear_calls();
    p.frame(&mut gl, &Work::new(BORDER, &[], &[]), &buffer, 0)
        .unwrap();
    let draws = present_draws(&gl);
    assert_eq!(draws.len(), 1, "{:?}", gl.calls());
    let (inputs, ivec4) = &draws[0];
    assert_eq!(
        inputs,
        &[
            "target_size",
            "frame",
            "spatial_tile",
            "mask_strength",
            "mask_size",
            "mask_kind",
            "mask_lit",
            "mask_tint",
            "sharpen_amount",
        ]
    );
    assert_eq!(ivec4, &[("spatial_tile", [0, 0, 64, 32])]);
    p.free(&mut gl).unwrap();
    gl.free_target(buffer).unwrap();
    assert_eq!(gl.live(), (0, 0, 0));
}

// The upright frame's tiles overlap by twice the chain's reach, the sum of
// its pieces' reaches, and each tile's present draw gives the tile's own
// place in the upright frame, which the prelude's reads take off.
#[test]
fn the_tiles_overlap_by_twice_the_chains_reach_and_each_reads_its_own_place() {
    let mut gl = StandIn::with_limits(Limits {
        texture: 24,
        ..StandIn::LIMITS
    });
    let spatial = chain(2);
    assert_eq!(spatial.reach(), 2);
    let mut p = Pipeline::new(&mut gl, DISPLAY, with(spatial)).unwrap();
    let frames: Vec<Size> = gl
        .calls()
        .iter()
        .filter_map(|c| match c {
            Call::CreateFrame(s) => Some(*s),
            _ => None,
        })
        .collect();
    // 64 across in tiles of 24 that step by 20, 32 down in 24 and 12
    assert_eq!(
        frames,
        [
            Size::new(24, 24),
            Size::new(24, 24),
            Size::new(24, 24),
            Size::new(24, 12),
            Size::new(24, 12),
            Size::new(24, 12),
        ]
    );
    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    gl.clear_calls();
    p.frame(&mut gl, &Work::new(BORDER, &[], &[]), &buffer, 0)
        .unwrap();
    let places: Vec<[i32; 4]> = present_draws(&gl)
        .iter()
        .map(|(_, ivec4)| {
            ivec4
                .iter()
                .find(|(n, _)| *n == "spatial_tile")
                .map(|(_, v)| *v)
                .unwrap()
        })
        .collect();
    assert_eq!(
        places,
        [
            [0, 0, 64, 32],
            [20, 0, 64, 32],
            [40, 0, 64, 32],
            [0, 20, 64, 32],
            [20, 20, 64, 32],
            [40, 20, 64, 32],
        ]
    );
}

// A chain whose filters read only their own pixel keeps damage tracking:
// present draws what the buffer lacks. One whose filters read any other
// pixel presents whole.
#[test]
fn a_chain_that_reads_other_pixels_presents_whole_and_one_that_does_not_keeps_damage() {
    let cell = [rect(8, 0, 8, 16)];
    for (reach, damage) in [(0, cell.to_vec()), (1, vec![DISPLAY.rect()])] {
        let mut gl = StandIn::new();
        let spatial = chain(reach);
        assert_eq!(spatial.presents_whole(), reach > 0);
        let mut p = Pipeline::new(&mut gl, DISPLAY, with(spatial)).unwrap();
        let buffer = gl.import_buffer(&DISPLAY).unwrap();
        p.frame(&mut gl, &Work::new(BORDER, &[], &[]), &buffer, 0)
            .unwrap();
        let drawn = p
            .frame(&mut gl, &Work::new(BORDER, &cell, &cell), &buffer, 1)
            .unwrap();
        assert_eq!(drawn, damage, "reach {reach}");
    }
}

// A present the driver refuses with the chain joined is compiled again
// with none of the vtlook's filters, the color step included: the set-up
// succeeds, the display draws the built-in vtlook, and one note for the
// log says why, on one line. No table goes in afterwards, since the
// vtlook failed. Only a present that fails without the filters too fails
// the set-up, and leaves nothing behind.
#[test]
fn a_refused_compile_compiles_present_again_without_the_filters() {
    let mut gl = StandIn::new();
    gl.fail_after(Op::Compile, programs(), ErrorKind::Compile);
    let config = Config {
        color: Color::Table,
        spatial: chain(1),
    };
    let mut p = Pipeline::new(&mut gl, DISPLAY, config).unwrap();
    assert_eq!((p.color(), p.spatial()), (Color::None, &Spatial::None));
    assert_eq!(last_compiled(&gl), [HEAD, MAIN].concat());
    assert!(!gl.calls().contains(&Call::CreateVolume(33)));
    let notes = p.take_notes();
    assert!(
        notes.len() == 1 && notes[0].contains("compiling the spatial filters failed"),
        "{notes:?}"
    );
    let table = {
        use vtium_render::filter::{Fixed, Given, Map, Table, color};
        let given = [Given::Color([255, 176, 0]), Given::Number(Fixed::of(1, 0))];
        Table::build(&[Map::new(color("tint").unwrap(), &given).unwrap()]).unwrap()
    };
    gl.clear_calls();
    p.set_color_table(&mut gl, Some((1, &table))).unwrap();
    assert_eq!((p.color(), gl.calls()), (Color::None, &[][..]));
    // the next frame presents through the bare present, which takes no
    // input of the chain's
    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    gl.clear_calls();
    p.frame(&mut gl, &Work::new(BORDER, &[], &[]), &buffer, 0)
        .unwrap();
    assert_eq!(present_draws(&gl)[0].0, ["target_size", "frame"]);
    p.free(&mut gl).unwrap();
    gl.free_target(buffer).unwrap();
    assert_eq!(gl.live(), (0, 0, 0));

    let mut gl = StandIn::new();
    gl.fail_after(Op::Compile, programs(), ErrorKind::Compile);
    // and the compile without the filters right after it
    gl.fail_next(Op::Compile, ErrorKind::Compile);
    let e = Pipeline::new(&mut gl, DISPLAY, with(chain(1))).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Compile);
    assert_eq!(gl.live(), (0, 0, 0));
}

// The ledger refuses a program whose source lacks the uniform of a
// parameter it lists as an input, or declares it of another type, as it
// refuses any program's: the check that every piece's uniforms match its
// parameters. A present whose chain the ledger refuses draws without the
// vtlook's filters, as one the driver refuses does.
#[test]
fn the_ledger_refuses_a_piece_whose_uniform_is_missing_or_of_another_type() {
    let mut gl = StandIn::new();
    let p = Pipeline::new(&mut gl, DISPLAY, with(chain(0))).unwrap();
    let text = last_compiled(&gl);
    let inputs = [
        Input {
            name: "target_size",
            kind: InputKind::Vec2,
        },
        Input {
            name: "frame",
            kind: InputKind::Texture,
        },
        Input {
            name: "spatial_tile",
            kind: InputKind::IVec4,
        },
        Input {
            name: "mask_strength",
            kind: InputKind::Float,
        },
    ];
    let compile = |gl: &mut StandIn, fragment: &str| {
        gl.compile(&Source {
            vertex: &[CELL_VERT],
            fragment: &[fragment],
            inputs: &inputs,
        })
    };
    let program = compile(&mut gl, &text).unwrap();
    gl.free_program(program).unwrap();
    let missing = text.replace("uniform float mask_strength;\n", "");
    let e = compile(&mut gl, &missing).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Misuse);
    assert!(e.detail.contains("no uniform `mask_strength`"), "{e}");
    let other = text.replace(
        "uniform float mask_strength;",
        "uniform vec4 mask_strength;",
    );
    let e = compile(&mut gl, &other).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Misuse);
    assert!(
        e.detail.contains("`mask_strength` is declared a vec4"),
        "{e}"
    );
    p.free(&mut gl).unwrap();
    assert_eq!(gl.live(), (0, 0, 0));
}

// A color table that fails while a chain is in force drops the chain too:
// a vtlook's filters stand or fall together, so the display draws the
// built-in vtlook and no later table goes in.
#[test]
fn a_color_table_that_fails_under_a_chain_drops_the_chain_too() {
    let table = {
        use vtium_render::filter::{Fixed, Given, Map, Table, color};
        let given = [Given::Color([255, 176, 0]), Given::Number(Fixed::of(1, 0))];
        Table::build(&[Map::new(color("tint").unwrap(), &given).unwrap()]).unwrap()
    };
    let mut gl = StandIn::new();
    let mut p = Pipeline::new(&mut gl, DISPLAY, with(chain(1))).unwrap();
    gl.fail_next(Op::CreateVolume, ErrorKind::Gl);
    p.set_color_table(&mut gl, Some((1, &table))).unwrap();
    assert_eq!((p.color(), p.spatial()), (Color::None, &Spatial::None));
    assert_eq!(last_compiled(&gl), [HEAD, MAIN].concat());
    let notes = p.take_notes();
    assert!(
        notes.len() == 1 && notes[0].contains("uploading the color table"),
        "{notes:?}"
    );
    p.set_color_table(&mut gl, Some((2, &table))).unwrap();
    assert_eq!(p.color(), Color::None);
    p.free(&mut gl).unwrap();
    assert_eq!(gl.live(), (0, 0, 0));
}

/// A piece named `name` that reaches `reach` pixels and reads `reads`,
/// through `SPATIAL_SMOOTH` when `smooth` says so.
fn reader(name: &str, reach: u32, reads: u32, smooth: bool) -> Piece {
    let code = if smooth {
        "vec4 apply(vec2 at) { return SPATIAL_SMOOTH(at + vec2(0.5, 0.0)); }\n"
    } else {
        "vec4 apply(vec2 at) { return SPATIAL_IN(at + vec2(1.0, 0.0)); }\n"
    };
    Piece::new(name, Arc::from(code), reach, reads, Vec::new()).unwrap()
}

/// Each draw since the calls were last forgotten: the name of its target,
/// the names of its inputs, and its textures with their filters.
type Drawn = (
    u32,
    Vec<&'static str>,
    Vec<(&'static str, u32)>,
    Vec<(&'static str, Filter)>,
);

fn drawn(gl: &StandIn) -> Vec<Drawn> {
    let draws = gl.calls().iter().filter_map(|c| match c {
        Call::Draw { inputs, .. } => Some(inputs.clone()),
        _ => None,
    });
    draws
        .zip(gl.seen())
        .map(|(inputs, s)| (s.target, inputs, s.textures.clone(), s.filters.clone()))
        .collect()
}

/// The sizes of the frames made since the calls were last forgotten.
fn frames_made(gl: &StandIn) -> Vec<Size> {
    gl.calls()
        .iter()
        .filter_map(|c| match c {
            Call::CreateFrame(s) => Some(*s),
            _ => None,
        })
        .collect()
}

// A chain of two passes draws its first pass into an intermediate frame,
// tiled as the upright frame with the same tiles, and present reads that
// frame in place of the upright frame. Each pass draws the whole tile and
// gives the tile's place. A chain of three passes or more holds two
// intermediate frames a tile, which its passes write in turn, and a chain
// of one pass holds none. The tiles overlap by twice the chain's reach,
// its passes' reaches together. Everything is given back when the
// pipeline is freed.
#[test]
fn a_chain_of_passes_draws_into_intermediate_frames_tiled_as_the_upright_frame() {
    let largest = Size::new(24, 24);
    for (n, intermediates) in [(1usize, 0usize), (2, 1), (3, 2), (4, 2)] {
        let pieces: Vec<Piece> = (0..n)
            .map(|k| reader(&format!("shift{k}"), 1, 1, false))
            .collect();
        let chain = Chain::new(pieces).unwrap();
        assert_eq!(chain.passes(), n);
        let layout = tiles(DISPLAY, largest, 2 * n as u32).unwrap();
        let mut gl = StandIn::with_limits(Limits {
            texture: 24,
            ..StandIn::LIMITS
        });
        let mut p = Pipeline::new(&mut gl, DISPLAY, with(Spatial::Chain(chain))).unwrap();
        let sizes: Vec<Size> = layout
            .iter()
            .map(|t| Size::new(t.held.width, t.held.height))
            .collect();
        let made = frames_made(&gl);
        // the upright frame's tiles, then each tile's intermediate frames,
        // of the tile's size
        assert_eq!(made[..sizes.len()], sizes[..], "{n} passes");
        let between: Vec<Size> = sizes
            .iter()
            .flat_map(|&s| std::iter::repeat_n(s, intermediates))
            .collect();
        assert_eq!(made[sizes.len()..], between[..], "{n} passes");
        let upright = gl.frame_names()[..sizes.len()].to_vec();
        let own = gl.frame_names()[sizes.len()..].to_vec();
        let buffer = gl.import_buffer(&DISPLAY).unwrap();
        gl.clear_calls();
        p.frame(&mut gl, &Work::new(BORDER, &[], &[]), &buffer, 0)
            .unwrap();
        let draws: Vec<Drawn> = drawn(&gl)
            .into_iter()
            .filter(|(_, inputs, _, _)| inputs.contains(&"spatial_tile"))
            .collect();
        assert_eq!(draws.len(), layout.len() * n, "{n} passes");
        let places: Vec<[i32; 4]> = gl
            .seen()
            .iter()
            .filter_map(|s| s.ivec4.iter().find(|(n, _)| *n == "spatial_tile"))
            .map(|(_, v)| *v)
            .collect();
        let frame = |d: &Drawn| d.2.iter().find(|t| t.0 == "frame").unwrap().1;
        for (k, tile_draws) in draws.chunks(n).enumerate() {
            let held = layout[k].held;
            // the first pass reads the upright frame's tile
            assert_eq!(frame(&tile_draws[0]), upright[k], "{n} passes, tile {k}");
            for (j, d) in tile_draws.iter().enumerate() {
                if j + 1 < n {
                    // a pass before present draws into the tile's own
                    // intermediate frames in turn
                    let mine = &own[k * intermediates..(k + 1) * intermediates];
                    assert_eq!(
                        d.0,
                        mine[j % intermediates],
                        "{n} passes, tile {k}, pass {j}"
                    );
                } else {
                    assert!(!upright.contains(&d.0) && !own.contains(&d.0));
                }
                // each later pass reads the frame the pass before drew
                if j > 0 {
                    assert_eq!(
                        frame(d),
                        tile_draws[j - 1].0,
                        "{n} passes, tile {k}, pass {j}"
                    );
                }
                assert_eq!(
                    places[k * n + j],
                    [held.x as i32, held.y as i32, 64, 32],
                    "{n} passes, tile {k}, pass {j}"
                );
            }
        }
        // a pass before present draws one quad over its whole tile
        let quads: Vec<Vec<Quad>> = gl
            .calls()
            .iter()
            .filter_map(|c| match c {
                Call::Draw { quads, inputs, .. } if inputs.contains(&"spatial_tile") => {
                    Some(quads.clone())
                }
                _ => None,
            })
            .collect();
        for (k, l) in layout.iter().enumerate() {
            let (w, h) = (l.held.width, l.held.height);
            for q in &quads[k * n..k * n + n - 1] {
                assert_eq!(
                    (q.len(), q[0].dst, q[0].src),
                    (1, [0, 0, w as i32, h as i32], [0, 0, w, h])
                );
            }
        }
        p.free(&mut gl).unwrap();
        gl.free_target(buffer).unwrap();
        assert_eq!(gl.live(), (0, 0, 0), "{n} passes");
    }
}

// A release gives the intermediate frames back with the upright frame, and
// the next frame makes them again. A quarter turn that reshapes the
// upright frame makes them again at its new tiles, freeing the old.
#[test]
fn a_release_or_a_reshaping_turn_makes_the_intermediate_frames_again() {
    let chain = Chain::new(vec![reader("a", 1, 1, false), reader("b", 1, 1, false)]).unwrap();
    let mut gl = StandIn::new();
    let mut p = Pipeline::new(&mut gl, DISPLAY, with(Spatial::Chain(chain))).unwrap();
    let held = gl.live();
    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    p.release(&mut gl).unwrap();
    // the upright frame's tile and its intermediate frame, each a texture
    // and a target
    assert_eq!(gl.live(), (held.0 - 2, held.1 - 2 + 1, held.2));
    gl.clear_calls();
    p.frame(&mut gl, &Work::new(BORDER, &[], &[]), &buffer, 0)
        .unwrap();
    assert_eq!(frames_made(&gl), [DISPLAY, DISPLAY]);
    gl.free_target(buffer).unwrap();
    gl.clear_calls();
    p.turn(&mut gl, vtium_render::Orientation::Right).unwrap();
    let tall = Size::new(32, 64);
    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    p.frame(&mut gl, &Work::new(BORDER, &[], &[]), &buffer, 0)
        .unwrap();
    assert_eq!(frames_made(&gl), [tall, tall]);
    assert_eq!(gl.live().1, held.1 + 1);
    p.free(&mut gl).unwrap();
    gl.free_target(buffer).unwrap();
    assert_eq!(gl.live(), (0, 0, 0));
}

// A pass whose first piece reads through `SPATIAL_SMOOTH` samples its
// input with GL_LINEAR, present's pass too, and every other pass samples
// its input texel by texel.
#[test]
fn a_pass_whose_first_piece_reads_smoothly_samples_its_input_linearly() {
    let filters = |chain: Chain| {
        let mut gl = StandIn::new();
        let mut p = Pipeline::new(&mut gl, DISPLAY, with(Spatial::Chain(chain))).unwrap();
        let buffer = gl.import_buffer(&DISPLAY).unwrap();
        gl.clear_calls();
        p.frame(&mut gl, &Work::new(BORDER, &[], &[]), &buffer, 0)
            .unwrap();
        let out: Vec<Filter> = drawn(&gl)
            .into_iter()
            .filter(|(_, inputs, _, _)| inputs.contains(&"spatial_tile"))
            .map(|(_, _, _, f)| f.iter().find(|f| f.0 == "frame").unwrap().1)
            .collect();
        p.free(&mut gl).unwrap();
        gl.free_target(buffer).unwrap();
        out
    };
    // scanlines, then curvature reading smoothly in a pass of its own
    let crt = Chain::new(vec![
        piece("scanlines", 0, vec![]),
        reader("curvature", 2, 1, true),
    ]);
    assert_eq!(filters(crt.unwrap()), [Filter::Nearest, Filter::Linear]);
    // a smooth reader first in the chain, then glow in a pass of its own
    let warp = Chain::new(vec![
        reader("warp", 2, 1, true),
        reader("glow", 2, 9, false),
    ]);
    assert_eq!(filters(warp.unwrap()), [Filter::Linear, Filter::Nearest]);
    let plain = Chain::new(vec![reader("left", 1, 1, false)]);
    assert_eq!(filters(plain.unwrap()), [Filter::Nearest]);
}

// A pass before present that the driver refuses drops the chain as a
// present the driver refuses does: present is compiled again without the
// filters, no intermediate frame is made, and one note says why.
#[test]
fn a_refused_pass_compiles_present_again_without_the_filters() {
    let chain = Chain::new(vec![reader("a", 1, 1, false), reader("b", 1, 1, false)]).unwrap();
    let mut gl = StandIn::new();
    gl.fail_after(Op::Compile, programs(), ErrorKind::Compile);
    let p = Pipeline::new(&mut gl, DISPLAY, with(Spatial::Chain(chain))).unwrap();
    assert_eq!(p.spatial(), &Spatial::None);
    assert_eq!(last_compiled(&gl), [HEAD, MAIN].concat());
    assert_eq!(frames_made(&gl), [DISPLAY]);
    let notes = {
        let mut p = p;
        let n = p.take_notes();
        p.free(&mut gl).unwrap();
        n
    };
    assert!(
        notes.len() == 1 && notes[0].contains("compiling the spatial filters failed"),
        "{notes:?}"
    );
    assert_eq!(gl.live(), (0, 0, 0));
}

/// A chain of a shader in Ghostty's dialect between two pieces of vtium's
/// own.
fn ghostty() -> Spatial {
    let code = Arc::from("void mainImage(out vec4 c, in vec2 p) { c = vec4(1.0); }\n");
    Spatial::Chain(
        Chain::new(vec![
            piece("scanlines", 0, Vec::new()),
            Piece::ghostty("bloom", code).unwrap(),
            piece("mask", 0, Vec::new()),
        ])
        .unwrap(),
    )
}

/// The notes a pipeline set up with `config` on `gl` leaves, and what `gl`
/// holds once the pipeline is freed.
fn notes_of(gl: &mut StandIn, config: Config) -> (Spatial, Vec<String>) {
    let mut p = Pipeline::new(gl, DISPLAY, config).unwrap();
    let spatial = p.spatial().clone();
    let notes = p.take_notes();
    p.free(gl).unwrap();
    assert_eq!(gl.live(), (0, 0, 0));
    (spatial, notes)
}

// A GL with no desktop context, such as the stand-in, refuses a shader in
// Ghostty's dialect as a refused compile: present is compiled again
// without the filters, and one note says that the GPU offers no desktop
// OpenGL.
#[test]
fn a_ghostty_shader_on_a_gl_without_a_desktop_context_draws_without_the_filters() {
    let mut gl = StandIn::new();
    let (spatial, notes) = notes_of(&mut gl, with(ghostty()));
    assert_eq!(spatial, Spatial::None);
    assert_eq!(last_compiled(&gl), [HEAD, MAIN].concat());
    assert!(
        notes.len() == 1 && notes[0].contains("offers no desktop OpenGL"),
        "{notes:?}"
    );
}

// A shader in Ghostty's dialect reads the whole frame, which tiles cannot
// give it: a display whose upright frame needs more than one tile draws
// without the filters, and the note says why before any compile is tried.
#[test]
fn a_ghostty_shader_on_a_frame_of_several_tiles_draws_without_the_filters() {
    let mut gl = StandIn::with_limits(Limits {
        texture: 48,
        ..StandIn::LIMITS
    });
    let (spatial, notes) = notes_of(&mut gl, with(ghostty()));
    assert_eq!(spatial, Spatial::None);
    assert!(
        notes.len() == 1 && notes[0].contains("64x32 is larger than the GPU's largest texture"),
        "{notes:?}"
    );
    // a chain of vtium's own dialect draws on the same tiles
    let mut gl = StandIn::with_limits(Limits {
        texture: 48,
        ..StandIn::LIMITS
    });
    let own = Chain::new(vec![piece("mask", 0, Vec::new())]).unwrap();
    let (spatial, notes) = notes_of(&mut gl, with(Spatial::Chain(own.clone())));
    assert_eq!((spatial, notes), (Spatial::Chain(own), Vec::new()));
}

// A color table that fails under a chain of passes drops the passes with
// the chain: their programs and intermediate frames are freed, and the
// next frame presents straight from the upright frame.
#[test]
fn a_color_table_that_fails_under_a_chain_of_passes_frees_the_passes() {
    let table = {
        use vtium_render::filter::{Fixed, Given, Map, Table, color};
        let given = [Given::Color([255, 176, 0]), Given::Number(Fixed::of(1, 0))];
        Table::build(&[Map::new(color("tint").unwrap(), &given).unwrap()]).unwrap()
    };
    let chain = Chain::new(vec![reader("a", 1, 1, false), reader("b", 1, 1, false)]).unwrap();
    let mut gl = StandIn::new();
    let bare = {
        let p = Pipeline::new(&mut gl, DISPLAY, Config::default()).unwrap();
        let live = gl.live();
        p.free(&mut gl).unwrap();
        live
    };
    let mut p = Pipeline::new(&mut gl, DISPLAY, with(Spatial::Chain(chain))).unwrap();
    gl.fail_next(Op::CreateVolume, ErrorKind::Gl);
    p.set_color_table(&mut gl, Some((1, &table))).unwrap();
    assert_eq!(p.spatial(), &Spatial::None);
    assert_eq!(gl.live(), bare);
    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    gl.clear_calls();
    p.frame(&mut gl, &Work::new(BORDER, &[], &[]), &buffer, 0)
        .unwrap();
    assert_eq!(present_draws(&gl).len(), 1);
    p.free(&mut gl).unwrap();
    gl.free_target(buffer).unwrap();
    assert_eq!(gl.live(), (0, 0, 0));
}

/// A chain of a `roll` that reads the time, reaching `reach` pixels, then a
/// mask that does not.
fn clocked(reach: u32) -> Spatial {
    let roll = piece("roll", reach, Vec::new()).with_time(true);
    Spatial::Chain(Chain::new(vec![roll, piece("mask", 0, Vec::new())]).unwrap())
}

/// The tick the last draw gave: `vtClockTime`, the time and the delta,
/// and `vtClockFrame`, the frame count first.
fn tick_seen(gl: &StandIn) -> ([f32; 2], [u32; 4]) {
    let seen = gl.seen().last().unwrap();
    let time = seen
        .vec2
        .iter()
        .find(|(n, _)| *n == "vtClockTime")
        .unwrap()
        .1;
    let frame = seen
        .uvec4
        .iter()
        .find(|(n, _)| *n == "vtClockFrame")
        .unwrap()
        .1;
    (time, frame)
}

/// The draws since the calls were last forgotten that are not present's:
/// the composition's, which the cell program and the others make.
fn composition_draws(gl: &StandIn) -> usize {
    gl.calls()
        .iter()
        .filter(|c| match c {
            Call::Draw { inputs, .. } => !inputs.contains(&"spatial_tile"),
            Call::Clear(..) => true,
            _ => false,
        })
        .count()
}

// Present lists the tick's two uniforms among its inputs only when a
// piece of its pass reads the time, and a draw then gives them the tick's
// values: the time and the delta in seconds, and the frame count. A chain
// that reads no time compiles present without them.
#[test]
fn present_takes_the_tick_only_when_a_piece_reads_the_time() {
    let mut gl = StandIn::new();
    let p = Pipeline::new(&mut gl, DISPLAY, with(chain(0))).unwrap();
    let text = last_compiled(&gl);
    assert!(
        !text.contains("vtClock") && !text.contains("vtTime"),
        "{text}"
    );
    p.free(&mut gl).unwrap();

    let mut gl = StandIn::new();
    let mut p = Pipeline::new(&mut gl, DISPLAY, with(clocked(0))).unwrap();
    let text = last_compiled(&gl);
    for line in [
        "uniform highp vec2 vtClockTime;",
        "uniform highp uvec4 vtClockFrame;",
        "#define vtTime vtClockTime.x",
        "#define vtFrame vtClockFrame.x",
    ] {
        assert!(text.lines().any(|l| l == line), "{line} in\n{text}");
    }
    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    // with no tick a shader reads time 0 and frame 0
    gl.clear_calls();
    p.frame(&mut gl, &Work::new(BORDER, &[], &[]), &buffer, 0)
        .unwrap();
    let draws = present_draws(&gl);
    assert_eq!(
        draws[0].0,
        [
            "target_size",
            "frame",
            "spatial_tile",
            "vtClockTime",
            "vtClockFrame"
        ]
    );
    assert_eq!(tick_seen(&gl), ([0.0, 0.0], [0, 0, 0, 0]));
    // a tick 3600.25 s after the clock started, 16 ms after the last
    p.set_tick(
        &mut gl,
        Some(Tick::new(3_600_250_000_000, 216_015, 16_000_000)),
    )
    .unwrap();
    gl.clear_calls();
    p.frame(&mut gl, &Work::new(BORDER, &[], &[]), &buffer, 1)
        .unwrap();
    assert_eq!(tick_seen(&gl), ([0.25, 0.016], [216_015, 0, 0, 0]));
    p.free(&mut gl).unwrap();
    gl.free_target(buffer).unwrap();
    assert_eq!(gl.live(), (0, 0, 0));
}

// A clock frame on an idle screen composes nothing and still presents the
// whole buffer, queued like any frame that drew: present's draw, the
// frame's check, its submit and the wait on its fence. Each clock frame
// counts for the buffers' ages, so once the clock stops, the first frame
// presents whole once, its shaders back at time 0, and the frames after it
// present only what changed.
#[test]
fn a_clock_frame_on_an_idle_screen_presents_whole_and_composes_nothing() {
    let mut gl = StandIn::new();
    let mut p = Pipeline::new(&mut gl, DISPLAY, with(clocked(0))).unwrap();
    assert!(p.spatial().clocked() && !p.presents_whole());
    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    let idle = Work::new(BORDER, &[], &[]);
    p.frame(&mut gl, &idle, &buffer, 0).unwrap();
    let mut tick = Tick::first(0);
    p.set_tick(&mut gl, Some(tick)).unwrap();
    assert!(p.presents_whole());
    for _ in 0..3 {
        gl.clear_calls();
        let drawn = p.frame(&mut gl, &idle, &buffer, 1).unwrap();
        assert_eq!(drawn, [DISPLAY.rect()]);
        assert_eq!(composition_draws(&gl), 0, "{:?}", gl.calls());
        assert_eq!(present_draws(&gl).len(), 1);
        assert!(gl.calls().contains(&Call::Submit) && gl.calls().contains(&Call::Wait));
        tick = tick.next(16_666_667);
        p.set_tick(&mut gl, Some(tick)).unwrap();
    }
    p.set_tick(&mut gl, None).unwrap();
    assert!(!p.presents_whole());
    assert_eq!(
        p.frame(&mut gl, &idle, &buffer, 1).unwrap(),
        [DISPLAY.rect()]
    );
    assert_eq!(tick_seen(&gl), ([0.0, 0.0], [0, 0, 0, 0]));
    assert_eq!(p.frame(&mut gl, &idle, &buffer, 1).unwrap(), []);
    let cell = [rect(8, 0, 8, 16)];
    assert_eq!(
        p.frame(&mut gl, &Work::new(BORDER, &cell, &cell), &buffer, 1)
            .unwrap(),
        cell
    );
    p.free(&mut gl).unwrap();
    gl.free_target(buffer).unwrap();
    assert_eq!(gl.live(), (0, 0, 0));
}

// Without a tick a chain that reads the time keeps damage as a chain that
// reads none does: an idle frame makes no call, and a changed cell
// presents that cell alone. A tick changes nothing for a chain that reads
// neither the time nor its previous frame, nor for a chain the pipeline
// dropped after a refused compile, which draws the built-in vtlook.
#[test]
fn without_the_clock_damage_works_as_for_a_chain_that_reads_no_time() {
    let cell = [rect(8, 0, 8, 16)];
    let idle = Work::new(BORDER, &[], &[]);
    let changed = Work::new(BORDER, &cell, &cell);
    for (spatial, tick) in [
        (clocked(0), None),
        (chain(0), Some(Tick::first(0))),
        (Spatial::None, Some(Tick::first(0))),
    ] {
        let mut gl = StandIn::new();
        let mut p = Pipeline::new(&mut gl, DISPLAY, with(spatial.clone())).unwrap();
        p.set_tick(&mut gl, tick).unwrap();
        assert!(!p.presents_whole(), "{spatial:?}");
        let buffer = gl.import_buffer(&DISPLAY).unwrap();
        p.frame(&mut gl, &idle, &buffer, 0).unwrap();
        gl.clear_calls();
        assert_eq!(p.frame(&mut gl, &idle, &buffer, 1).unwrap(), []);
        assert_eq!(gl.calls(), &[]);
        assert_eq!(p.frame(&mut gl, &changed, &buffer, 1).unwrap(), cell);
    }

    let mut gl = StandIn::new();
    gl.fail_after(Op::Compile, programs(), ErrorKind::Compile);
    let mut p = Pipeline::new(&mut gl, DISPLAY, with(clocked(0))).unwrap();
    assert_eq!(p.spatial(), &Spatial::None);
    p.set_tick(&mut gl, Some(Tick::first(0))).unwrap();
    assert!(!p.presents_whole());
    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    p.frame(&mut gl, &idle, &buffer, 0).unwrap();
    gl.clear_calls();
    assert_eq!(p.frame(&mut gl, &idle, &buffer, 1).unwrap(), []);
    assert_eq!(gl.calls(), &[]);
}

// A pass before present that holds the time piece takes the tick; present,
// whose pieces read no time, takes none.
#[test]
fn a_pass_before_present_takes_the_tick_when_its_piece_reads_the_time() {
    let roll = piece("roll", 0, Vec::new()).with_time(true);
    let warp = reader("warp", 2, 1, true);
    let spatial = Spatial::Chain(Chain::new(vec![roll, warp]).unwrap());
    let mut gl = StandIn::new();
    let mut p = Pipeline::new(&mut gl, DISPLAY, with(spatial)).unwrap();
    p.set_tick(&mut gl, Some(Tick::new(500_000_000, 30, 16_666_667)))
        .unwrap();
    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    gl.clear_calls();
    p.frame(&mut gl, &Work::new(BORDER, &[], &[]), &buffer, 0)
        .unwrap();
    let passes: Vec<(Vec<&str>, usize)> = gl
        .calls()
        .iter()
        .filter_map(|c| match c {
            Call::Draw { inputs, .. } if inputs.contains(&"spatial_tile") => Some(inputs.clone()),
            _ => None,
        })
        .zip(
            gl.seen()
                .iter()
                .filter(|s| s.ivec4.iter().any(|(n, _)| *n == "spatial_tile")),
        )
        .map(|(inputs, seen)| (inputs, seen.uvec4.len()))
        .collect();
    assert_eq!(passes.len(), 2, "{:?}", gl.calls());
    assert!(passes[0].0.contains(&"vtClockTime") && passes[0].1 == 1);
    assert!(!passes[1].0.contains(&"vtClockTime") && passes[1].1 == 0);
    p.free(&mut gl).unwrap();
    gl.free_target(buffer).unwrap();
}
