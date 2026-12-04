//! A display's history on the stand-in GL (ADR-1305 D2): when a pipeline
//! makes the two textures a tile of a chain whose filter reads its
//! previous frame, when it frees them, and which of them each clock frame
//! reads and writes. The stand-in draws no pixel of a pass, so these tests
//! judge the calls, the textures each draw reads and the target it writes;
//! vtium-gpu's `tests/history.rs` judges the pixels on llvmpipe.
//!
//! References:
//! - ADR-1305 Verification, "The history's life" and "The history's frames".
#![cfg(all(feature = "gpu", feature = "filters"))]

use std::sync::Arc;

use vtium_render::gpu::{
    Call, Chain, Config, DrawTarget, ErrorKind, Gl, Limits, Op, Piece, Pipeline, Size, Spatial,
    StandIn, Tick, Work, tiles,
};
use vtium_render::{Orientation, Rect};

const DISPLAY: Size = Size::new(64, 32);
const BORDER: u32 = 0x0010_2030;

/// Ticks a 60 Hz refresh apart.
const REFRESH: u64 = 16_666_667;

/// The tick of clock frame `n`, a 60 Hz refresh after the one before.
fn tick(n: u32) -> Tick {
    match n.checked_sub(1) {
        None => Tick::first(0),
        Some(_) => Tick::new(u64::from(n) * REFRESH, n, REFRESH),
    }
}

/// An afterglow: the brighter of the pixel's input and its own output the
/// frame before.
fn afterglow() -> Piece {
    Piece::new(
        "afterglow",
        Arc::from("vec4 apply(vec2 at) { return max(SPATIAL_IN(at), SPATIAL_PREV()); }\n"),
        0,
        1,
        Vec::new(),
    )
    .unwrap()
    .with_feedback(true)
}

/// A piece named `name` that reads `reach` pixels from its own.
fn reader(name: &str, reach: u32) -> Piece {
    Piece::new(
        name,
        Arc::from("vec4 apply(vec2 at) { return SPATIAL_IN(at + vec2(1.0, 0.0)); }\n"),
        reach,
        1,
        Vec::new(),
    )
    .unwrap()
}

/// The afterglow alone: a pass that writes the history, and present's
/// with no piece, which reads it.
fn glow() -> Spatial {
    Spatial::Chain(Chain::new(vec![afterglow()]).unwrap())
}

/// A blur, the afterglow and a sharpen: the pass that writes the history
/// reads the upright frame a pixel around, and present reads the history
/// a pixel around, so the tiles overlap by 4.
fn glow_between() -> Spatial {
    Spatial::Chain(Chain::new(vec![reader("blur", 1), afterglow(), reader("sharpen", 1)]).unwrap())
}

fn with(spatial: Spatial) -> Config {
    Config {
        spatial,
        ..Config::default()
    }
}

fn idle() -> Work<'static> {
    Work::new(BORDER, &[], &[])
}

/// One draw of a pass that ends at the afterglow: the history texture it
/// read, the target it wrote, whether it was told the history is empty,
/// and the pass's own input.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fed {
    read: u32,
    write: u32,
    empty: bool,
    input: u32,
}

/// The draws of the pass that ends at the afterglow since the calls were
/// last forgotten, tile by tile in their order.
fn fed(gl: &StandIn) -> Vec<Fed> {
    gl.seen()
        .iter()
        .filter_map(|s| {
            let texture = |name: &str| s.textures.iter().find(|(n, _)| *n == name).map(|t| t.1);
            let empty = s.bools.iter().find(|(n, _)| *n == "vtHistoryEmpty")?.1;
            Some(Fed {
                read: texture("vtHistory")?,
                write: s.target,
                empty,
                input: texture("frame")?,
            })
        })
        .collect()
}

/// The texture each of present's draws since the calls were last
/// forgotten read as its input: present draws into the display's buffer,
/// which is no frame the stand-in made.
fn present_reads(gl: &StandIn) -> Vec<u32> {
    let frames = gl.live_frames();
    gl.seen()
        .iter()
        .filter(|s| !frames.contains(&s.target))
        .filter_map(|s| s.textures.iter().find(|(n, _)| *n == "frame").map(|t| t.1))
        .collect()
}

/// The sizes of the frames made since the calls were last forgotten.
fn made(gl: &StandIn) -> Vec<Size> {
    gl.calls()
        .iter()
        .filter_map(|c| match c {
            Call::CreateFrame(s) => Some(*s),
            _ => None,
        })
        .collect()
}

/// Draws one clock frame at `tick` into `buffer`, forgetting the calls
/// before it, and gives the afterglow's draws.
fn clock_frame(gl: &mut StandIn, p: &mut Pipeline, buffer: &DrawTarget, tick: Tick) -> Vec<Fed> {
    p.set_tick(gl, Some(tick)).unwrap();
    gl.clear_calls();
    p.frame(gl, &idle(), buffer, 1).unwrap();
    fed(gl)
}

// The history exists only while the display draws the afterglow on the
// clock. Off the clock the afterglow's pass draws into an intermediate
// frame. The first clock frame makes two textures the tile's size in its
// place, and a VT release, the clock's stop and the fall to the built-in
// vtlook each free them at once; the next clock frame makes a new pair,
// empty. A chain that reads the time alone, or reads neither, holds none
// on the clock.
#[test]
fn a_display_holds_a_history_only_while_it_draws_a_feedback_chain_on_the_clock() {
    let mut gl = StandIn::new();
    let mut p = Pipeline::new(&mut gl, DISPLAY, with(glow())).unwrap();
    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    for _ in 0..3 {
        p.frame(&mut gl, &idle(), &buffer, 1).unwrap();
    }
    // the upright frame and the afterglow pass's intermediate frame
    assert_eq!(gl.live_frames().len(), 2);
    let upright = gl.live_frames()[0];

    // a tick makes nothing by itself; the clock frame makes the history in
    // place of the intermediate frame, which it no longer needs
    let mut n = 0;
    p.set_tick(&mut gl, Some(tick(n))).unwrap();
    assert_eq!(gl.live_frames().len(), 2);
    gl.clear_calls();
    p.frame(&mut gl, &idle(), &buffer, 1).unwrap();
    assert_eq!(made(&gl), [DISPLAY, DISPLAY]);
    let first = fed(&gl);
    assert_eq!(first.len(), 1, "{:?}", gl.calls());
    let pair = [first[0].read, first[0].write];
    assert_eq!(gl.live_frames(), [upright, pair[0], pair[1]]);
    // further clock frames make nothing
    for _ in 0..5 {
        n += 1;
        clock_frame(&mut gl, &mut p, &buffer, tick(n));
        assert_eq!(made(&gl), []);
    }

    // a VT release frees it with the upright frame
    p.release(&mut gl).unwrap();
    assert_eq!(gl.live_frames(), []);
    n += 1;
    let again = clock_frame(&mut gl, &mut p, &buffer, tick(n));
    assert!(again[0].empty, "{again:?}");
    assert!(!pair.contains(&again[0].read) && !pair.contains(&again[0].write));
    assert_eq!(gl.live_frames().len(), 3);

    // the clock stops: the history goes at once, and the next frame draws
    // the afterglow from its own input into an intermediate frame
    let pair = [again[0].read, again[0].write];
    p.set_tick(&mut gl, None).unwrap();
    assert_eq!(gl.live_frames().len(), 1);
    gl.clear_calls();
    p.frame(&mut gl, &idle(), &buffer, 1).unwrap();
    let off = fed(&gl);
    assert!(off[0].empty && !pair.contains(&off[0].write), "{off:?}");
    assert_eq!(gl.live_frames().len(), 2);

    // GL out of memory while the history is made fails the frame, as any
    // allocation's error, and leaves no texture of it behind; the next
    // clock frame makes it whole
    n += 1;
    p.set_tick(&mut gl, Some(tick(n))).unwrap();
    let before = gl.live_frames();
    gl.fail_after(Op::CreateFrame, 1, ErrorKind::OutOfMemory);
    let e = p.frame(&mut gl, &idle(), &buffer, 1).unwrap_err();
    assert_eq!(e.kind, ErrorKind::OutOfMemory);
    assert_eq!(gl.live_frames(), before);
    n += 1;
    assert!(clock_frame(&mut gl, &mut p, &buffer, tick(n))[0].empty);
    assert_eq!(gl.live_frames().len(), 3);
    p.set_tick(&mut gl, None).unwrap();

    // the fall to the built-in vtlook, when a color table fails under the
    // chain, frees the history with the chain
    n += 1;
    clock_frame(&mut gl, &mut p, &buffer, tick(n));
    assert_eq!(gl.live_frames().len(), 3);
    let table = {
        use vtium_render::filter::{Fixed, Given, Map, Table, color};
        let given = [Given::Color([255, 176, 0]), Given::Number(Fixed::of(1, 0))];
        Table::build(&[Map::new(color("tint").unwrap(), &given).unwrap()]).unwrap()
    };
    gl.fail_next(Op::CreateVolume, ErrorKind::Gl);
    p.set_color_table(&mut gl, Some((1, &table))).unwrap();
    assert_eq!(p.spatial(), &Spatial::None);
    assert_eq!(gl.live_frames().len(), 1);
    n += 1;
    assert_eq!(clock_frame(&mut gl, &mut p, &buffer, tick(n)), []);
    assert_eq!(gl.live_frames().len(), 1);
    p.free(&mut gl).unwrap();
    gl.free_target(buffer).unwrap();
    assert_eq!(gl.live(), (0, 0, 0));

    // a chain that reads the time alone, one that reads neither and no
    // chain hold nothing more on the clock than off it
    let roll = Piece::new(
        "roll",
        Arc::from("vec4 apply(vec2 at) { return SPATIAL_IN(at) * fract(vtTime); }\n"),
        0,
        1,
        Vec::new(),
    )
    .unwrap()
    .with_time(true);
    for spatial in [
        Spatial::Chain(Chain::new(vec![roll]).unwrap()),
        Spatial::Chain(Chain::new(vec![reader("a", 1), reader("b", 1)]).unwrap()),
        Spatial::None,
    ] {
        let mut gl = StandIn::new();
        let mut p = Pipeline::new(&mut gl, DISPLAY, with(spatial.clone())).unwrap();
        let buffer = gl.import_buffer(&DISPLAY).unwrap();
        p.frame(&mut gl, &idle(), &buffer, 0).unwrap();
        let held = gl.live_frames();
        for n in 0..10 {
            assert_eq!(clock_frame(&mut gl, &mut p, &buffer, tick(n)), []);
            assert_eq!(gl.live_frames(), held, "{spatial:?}");
        }
        p.free(&mut gl).unwrap();
        gl.free_target(buffer).unwrap();
        assert_eq!(gl.live(), (0, 0, 0));
    }
}

// Each clock frame's afterglow pass reads, in each tile, the texture the
// frame before wrote in that tile, and writes the tile's other texture,
// which the pass after it reads. The first frame after the history is
// made is told that the history is empty, and the frames after it are
// not. A frame that a GL error drops leaves the history as the last
// presented frame left it, so the next frame reads what that frame read.
// Off the clock every frame is told the history is empty and reads its
// own input in its place.
#[test]
fn each_clock_frame_reads_the_history_the_frame_before_wrote_and_writes_the_other() {
    let mut gl = StandIn::with_limits(Limits {
        texture: 48,
        ..StandIn::LIMITS
    });
    let spatial = glow_between();
    assert_eq!(spatial.reach(), 2);
    // 64 across in a tile of 48 and one of 20, overlapping by 4
    let held: Vec<Rect> = tiles(DISPLAY, Size::new(48, 48), 4)
        .unwrap()
        .iter()
        .map(|t| t.held)
        .collect();
    assert_eq!(held.len(), 2);
    let mut p = Pipeline::new(&mut gl, DISPLAY, with(spatial)).unwrap();
    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    p.frame(&mut gl, &idle(), &buffer, 0).unwrap();

    let mut n = 0;
    let mut before: Vec<Fed> = Vec::new();
    for frame in 0..8 {
        let now = clock_frame(&mut gl, &mut p, &buffer, tick(n));
        assert_eq!(now.len(), 2, "frame {frame}: {:?}", gl.calls());
        if frame == 0 {
            assert_eq!(
                made(&gl),
                held.iter()
                    .flat_map(|r| [Size::new(r.width, r.height); 2])
                    .collect::<Vec<_>>()
            );
        }
        for (k, f) in now.iter().enumerate() {
            assert_eq!(f.empty, frame == 0, "frame {frame}, tile {k}");
            assert_ne!(f.read, f.write, "frame {frame}, tile {k}");
            if let Some(b) = before.get(k) {
                assert_eq!(
                    (f.read, f.write),
                    (b.write, b.read),
                    "frame {frame}, tile {k}"
                );
            }
        }
        // the tiles' textures are their own
        let mut names: Vec<u32> = now.iter().flat_map(|f| [f.read, f.write]).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 4);
        // present reads, in each tile, the history this frame wrote there
        let wrote: Vec<u32> = now.iter().map(|f| f.write).collect();
        assert_eq!(present_reads(&gl), wrote, "frame {frame}");
        before = now;
        n += 1;
    }

    // a frame that GL's error drops still draws, but swaps nothing
    p.set_tick(&mut gl, Some(tick(n))).unwrap();
    gl.raise(ErrorKind::Gl);
    gl.clear_calls();
    assert!(p.frame(&mut gl, &idle(), &buffer, 1).is_err());
    let dropped = fed(&gl);
    for (k, f) in dropped.iter().enumerate() {
        assert_eq!((f.read, f.write), (before[k].write, before[k].read));
    }
    n += 1;
    let after = clock_frame(&mut gl, &mut p, &buffer, tick(n));
    assert_eq!(after, dropped);

    // off the clock, each frame reads its own input in place of a history
    p.set_tick(&mut gl, None).unwrap();
    for _ in 0..3 {
        gl.clear_calls();
        p.frame(&mut gl, &idle(), &buffer, 0).unwrap();
        let off = fed(&gl);
        assert_eq!(off.len(), 2);
        assert!(off.iter().all(|f| f.empty && f.read == f.input), "{off:?}");
    }
    p.free(&mut gl).unwrap();
    gl.free_target(buffer).unwrap();
    assert_eq!(gl.live(), (0, 0, 0));

    // a first clock frame that a GL error drops leaves the history empty
    let mut gl = StandIn::new();
    let mut p = Pipeline::new(&mut gl, DISPLAY, with(glow())).unwrap();
    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    p.set_tick(&mut gl, Some(Tick::first(0))).unwrap();
    gl.raise(ErrorKind::Gl);
    assert!(p.frame(&mut gl, &idle(), &buffer, 0).is_err());
    let next = clock_frame(&mut gl, &mut p, &buffer, tick(1));
    assert!(next[0].empty, "{next:?}");
    let next = clock_frame(&mut gl, &mut p, &buffer, tick(2));
    assert!(!next[0].empty, "{next:?}");
    p.free(&mut gl).unwrap();
    gl.free_target(buffer).unwrap();
    assert_eq!(gl.live(), (0, 0, 0));
}

// A turn frees the history at once, even a half turn that keeps the
// upright frame's tiles, since the grid's place in the upright frame
// moved, and the next clock frame makes it again for the new tiles,
// empty. A mode change sets the display up anew: the old pipeline's free
// takes its history, and the new one makes its own at its own tiles,
// empty.
#[test]
fn a_turn_or_a_mode_change_frees_the_history_and_the_next_clock_frame_makes_it_empty() {
    let limits = Limits {
        texture: 48,
        ..StandIn::LIMITS
    };
    let sizes = |size: Size| -> Vec<Size> {
        tiles(size, Size::new(48, 48), 4)
            .unwrap()
            .iter()
            .flat_map(|t| [Size::new(t.held.width, t.held.height); 2])
            .collect()
    };
    let mut gl = StandIn::with_limits(limits);
    let mut p = Pipeline::new(&mut gl, DISPLAY, with(glow_between())).unwrap();
    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    let mut n = 0;
    let mut history = |gl: &mut StandIn, p: &mut Pipeline| {
        let mut out = Vec::new();
        for _ in 0..3 {
            out = clock_frame(gl, p, &buffer, tick(n));
            n += 1;
        }
        out
    };
    let names = |fed: &[Fed]| -> Vec<u32> { fed.iter().flat_map(|f| [f.read, f.write]).collect() };
    let old = history(&mut gl, &mut p);
    assert!(old.iter().all(|f| !f.empty));

    // a quarter turn reshapes the upright frame to 32 by 64, in a tile of
    // 48 rows and one of 20
    p.turn(&mut gl, Orientation::Right).unwrap();
    let live = gl.live_frames();
    assert!(names(&old).iter().all(|n| !live.contains(n)), "{live:?}");
    gl.clear_calls();
    let now = clock_frame(&mut gl, &mut p, &buffer, Tick::first(0));
    let upright = Size::new(DISPLAY.height, DISPLAY.width);
    let new = made(&gl);
    assert!(new.ends_with(&sizes(upright)), "{new:?}");
    assert!(now.len() == 2 && now.iter().all(|f| f.empty), "{now:?}");

    // a half turn keeps the tiles and still starts the history again
    let old = history(&mut gl, &mut p);
    assert!(old.iter().all(|f| !f.empty));
    p.turn(&mut gl, Orientation::Left).unwrap();
    let live = gl.live_frames();
    assert!(names(&old).iter().all(|n| !live.contains(n)), "{live:?}");
    let now = clock_frame(&mut gl, &mut p, &buffer, Tick::first(0));
    assert!(now.len() == 2 && now.iter().all(|f| f.empty), "{now:?}");
    assert!(names(&now).iter().all(|n| !names(&old).contains(n)));

    // a mode change: the display is set up anew at its new size
    let old = names(&history(&mut gl, &mut p));
    p.free(&mut gl).unwrap();
    gl.free_target(buffer).unwrap();
    assert_eq!(gl.live(), (0, 0, 0));
    let mode = Size::new(40, 72);
    let mut p = Pipeline::new(&mut gl, mode, with(glow_between())).unwrap();
    let buffer = gl.import_buffer(&mode).unwrap();
    gl.clear_calls();
    let now = clock_frame(&mut gl, &mut p, &buffer, Tick::first(0));
    assert!(made(&gl).ends_with(&sizes(mode)), "{:?}", made(&gl));
    assert!(now.len() == 2 && now.iter().all(|f| f.empty), "{now:?}");
    assert!(names(&now).iter().all(|n| !old.contains(n)));
    p.free(&mut gl).unwrap();
    gl.free_target(buffer).unwrap();
    assert_eq!(gl.live(), (0, 0, 0));
}
