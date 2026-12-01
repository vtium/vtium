//! A vtlook's spatial filters on the stand-in GL (ADR-1304 D1, D3, D6):
//! where the chain joins present, the inputs the ledger checks, the tiles'
//! overlap, damage, and what a refused compile or a failed table leaves.
//! The stand-in draws no pixel of present, so these tests judge the calls;
//! vtium's `src/gpu/spatial_tests.rs` judges the pixels on llvmpipe.
#![cfg(all(feature = "gpu", feature = "filters"))]

use std::sync::Arc;

use vtium_render::Rect;
use vtium_render::gpu::{
    Call, Chain, Color, Config, ErrorKind, Gl, Input, InputKind, Limits, Op, Param, Piece,
    Pipeline, Size, Source, Spatial, StandIn, Work,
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
        "uniform ivec4 mask_size;",
        "uniform ivec4 mask_kind;",
        "uniform ivec4 mask_lit;",
        "uniform vec4 mask_tint;",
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
    assert_eq!(
        ivec4,
        &[
            ("spatial_tile", [0, 0, 64, 32]),
            ("mask_size", [2, 0, 0, 0]),
            ("mask_kind", [1, 0, 0, 0]),
            ("mask_lit", [0, 0, 0, 0]),
        ]
    );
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
