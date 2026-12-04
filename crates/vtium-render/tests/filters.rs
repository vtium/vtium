//! The CPU path's filter slot: with a look's color table set, every pixel
//! the renderer writes, the border, the cells and the pointer, is the
//! pixel it writes with no table, looked up in the table. With the look's
//! scanlines and mask set, each pixel runs through them first, at its
//! place. The notices write through the same slot, and a 1-bit display's
//! cut comes after it.
//!
//! References:
//! - ADR-1303 D4: the color slot sits between the pointer's blend and the 1-bit cut.
//! - ADR-1304 D2: each pixel the CPU path writes is looked up in the table, and a new table draws whole.
//! - ADR-1304 D3, the maintainer's decision of 2026-11-30: scanlines and the mask run on the CPU path before the table, and keep damage tracking.
#![cfg(feature = "filters")]

mod common;

use common::{Screen, rgb, style, unifont};
use vtium_render::filter::{CpuSpatial, Fixed, Given, Lookup, Map, Table, color};
use vtium_render::{Canvas, Config, Depth, DrawState, Orientation, Rect, Renderer, Target};
use vtium_term::Age;

/// The color filter `name` with `values`, as a table.
fn table(steps: &[(&str, &[Given])]) -> Table {
    let maps: Vec<Map> = steps
        .iter()
        .map(|(name, values)| Map::new(color(name).unwrap(), values).unwrap())
        .collect();
    Table::build(&maps).unwrap()
}

fn amber() -> Table {
    table(&[(
        "tint",
        &[Given::Color([255, 176, 0]), Given::Number(Fixed::of(1, 0))],
    )])
}

fn screen() -> Screen {
    let bg = rgb("102030");
    let mut s = Screen::new(10, 3, rgb("c0c0c0"), bg);
    s.text(0, 0, "Hello", style(rgb("ff4040"), bg));
    s.text(2, 1, "world", style(rgb("40ff80"), rgb("202080")));
    s.text(0, 2, "#@%", style(rgb("ffffff"), bg));
    s
}

const W: u32 = 10 * 8 + 6;
const H: u32 = 3 * 16 + 5;

fn state(s: &Screen) -> DrawState {
    DrawState {
        background: s.palette.bg(),
        // the pointer over the second row, so its blend passes the slot
        pointer: Some((20, 20)),
        ..DrawState::default()
    }
}

/// `s` drawn whole with `table`, on a display with a border on each side.
fn drawn(s: &Screen, config: Config, table: Option<&Table>) -> Canvas {
    let mut r = Renderer::new(unifont(), W, H, config);
    r.set_color_table(table).unwrap();
    assert_eq!(r.colors(), table.is_some());
    let mut c = Canvas::new(W, H, 0x00ab_cdef);
    r.draw(&s.frame(Age::NEVER), &mut c, 0, &state(s));
    c
}

// Every pixel of a frame drawn with a table is the pixel drawn without
// one, looked up: the border, the cells, the glyphs' edges and the
// pointer, since nothing the frame writes passes the slot by.
#[test]
fn every_pixel_written_is_looked_up_in_the_table() {
    let s = screen();
    let t = amber();
    let plain = drawn(&s, Config::default(), None);
    let looked = drawn(&s, Config::default(), Some(&t));
    let mut lookup = Lookup::new(&t).unwrap();
    let mut moved = 0;
    for (i, (&p, &l)) in plain.pixels().iter().zip(looked.pixels()).enumerate() {
        assert_eq!(l, lookup.map(p), "pixel {i}: {p:06x}");
        moved += usize::from(l != p);
    }
    // the tint changes almost every pixel, and the canvas's own fill
    // shows nowhere, so the frame wrote each pixel through the slot
    assert!(moved > plain.pixels().len() / 2, "{moved} pixels moved");
    assert!(!looked.pixels().contains(&0x00ab_cdef));
    // the identity table changes no pixel
    let identity = Table::build(&[]).unwrap();
    assert_eq!(drawn(&s, Config::default(), Some(&identity)), plain);
}

// A new table changes every pixel, so the frame after it draws whole into
// a buffer that otherwise lacks nothing.
#[test]
fn a_new_table_draws_the_next_frame_whole() {
    let mut s = screen();
    let mut r = Renderer::new(unifont(), W, H, Config::default());
    let mut c = Canvas::new(W, H, 0);
    let st = state(&s);
    r.draw(&s.frame(Age::NEVER), &mut c, 0, &st);
    let since = s.damage.checkpoint();
    assert!(r.draw(&s.frame(since), &mut c, 1, &st).damage.is_empty());
    let t = amber();
    r.set_color_table(Some(&t)).unwrap();
    let damage: Vec<Rect> = r.draw(&s.frame(since), &mut c, 1, &st).damage.to_vec();
    let area: u64 = damage.iter().map(Rect::area).sum();
    assert_eq!(area, u64::from(W * H), "{damage:?}");
    assert_eq!(c, drawn(&s, Config::default(), Some(&t)));
    // and back to no table, the frame draws whole again
    r.set_color_table(None).unwrap();
    assert!(!r.draw(&s.frame(since), &mut c, 1, &st).damage.is_empty());
    assert_eq!(c, drawn(&s, Config::default(), None));
}

/// A target that records each run written.
#[derive(Default)]
struct Runs(Vec<(u32, u32, Vec<u32>)>);

impl Target for Runs {
    fn write(&mut self, x: u32, y: u32, pixels: &[u32]) {
        self.0.push((x, y, pixels.to_vec()));
    }
}

// What vtium's notices write beside the frame passes the same slot: each
// run is looked up, and with no table it passes unchanged.
#[test]
fn a_notice_writes_through_the_same_slot() {
    let mut r = Renderer::new(unifont(), W, H, Config::default());
    let run = [0x00ff_ffff, 0x0000_0000, 0x0012_3456];
    let mut out = Runs::default();
    r.colored_with_font(&mut out).2.write(3, 4, &run);
    assert_eq!(out.0, [(3, 4, run.to_vec())]);
    let t = amber();
    r.set_color_table(Some(&t)).unwrap();
    let mut lookup = Lookup::new(&t).unwrap();
    let mut out = Runs::default();
    r.colored_with_font(&mut out).2.write(3, 4, &run);
    assert_eq!(out.0, [(3, 4, run.map(|p| lookup.map(p)).to_vec())]);
}

// On a 1-bit display the look's filters run before the cut at half: a
// filter that darkens white below the cut leaves no pixel lit.
#[test]
fn a_1_bit_display_cuts_after_the_filters() {
    let s = screen();
    let one = Config {
        depth: Depth::One,
        ..Config::default()
    };
    let plain = drawn(&s, one, None);
    assert!(plain.pixels().contains(&0x00ff_ffff));
    let darker = table(&[(
        "contrast",
        &[Given::Number(Fixed::of(0, 0)), Given::Number(Fixed(-2000))],
    )]);
    let cut = drawn(&s, one, Some(&darker));
    assert!(cut.pixels().iter().all(|&p| p == 0), "a pixel stayed lit");
    // a tint keeps white light enough to stay lit
    let tinted = drawn(&s, one, Some(&amber()));
    assert!(tinted.pixels().iter().all(|&p| p == 0 || p == 0x00ff_ffff));
    assert!(tinted.pixels().contains(&0x00ff_ffff));
}

// A display that turns keeps its look's colors: the renderer a turn makes
// holds the table the renderer before it held, so the frame it draws is
// the frame with the table, and not the plain one.
#[test]
fn a_turned_renderer_keeps_its_color_table() {
    let s = screen();
    let t = amber();
    let mut r = Renderer::new(unifont(), W, H, Config::default());
    r.set_color_table(Some(&t)).unwrap();
    let mut r = r.turned(vtium_render::Orientation::Normal);
    assert!(r.colors());
    let mut c = Canvas::new(W, H, 0x00ab_cdef);
    r.draw(&s.frame(Age::NEVER), &mut c, 0, &state(&s));
    assert_eq!(c, drawn(&s, Config::default(), Some(&t)));
}

// On the GPU path the renderer hands its table to the pipeline's color
// slot at its next frame, a turned renderer too, and a renderer with no
// table empties the slot.
#[cfg(feature = "gpu")]
#[test]
fn the_gpu_path_takes_the_renderer_s_table_into_its_color_slot() {
    use vtium_render::gpu::{Call, Color, Config as GpuConfig, Gl, Pipeline, Size, StandIn};
    let s = screen();
    let t = amber();
    let mut gl = StandIn::new();
    let size = Size::new(W, H);
    let mut pipeline = Pipeline::new(&mut gl, size, GpuConfig::default()).unwrap();
    let target = gl.import_buffer(&size).unwrap();
    let mut r = Renderer::new(unifont(), W, H, Config::default());
    r.set_color_table(Some(&t)).unwrap();
    let mut r = r.turned(vtium_render::Orientation::Normal);
    let frame = s.frame(Age::NEVER);
    r.draw_gpu(&mut gl, &mut pipeline, &frame, &target, 0, &state(&s), &[])
        .unwrap();
    assert_eq!(pipeline.color(), Color::Table);
    // the next frame uploads nothing again
    gl.clear_calls();
    r.draw_gpu(&mut gl, &mut pipeline, &frame, &target, 1, &state(&s), &[])
        .unwrap();
    assert!(!gl.calls().contains(&Call::CreateVolume(33)));
    r.set_color_table(None).unwrap();
    r.draw_gpu(&mut gl, &mut pipeline, &frame, &target, 1, &state(&s), &[])
        .unwrap();
    assert_eq!(pipeline.color(), Color::None);
}

/// The CPU path's scanlines, a line every third row at half, then a slot
/// mask whose gaps keep 0.6 of each channel.
fn crt() -> Vec<CpuSpatial> {
    vec![
        CpuSpatial::new(
            "scanlines",
            &[
                ("period", Given::Integer(3)),
                ("strength", Given::Number(Fixed::of(0, 5000))),
            ],
        )
        .unwrap(),
        CpuSpatial::new(
            "mask",
            &[
                ("kind", Given::Choice("slot")),
                ("strength", Given::Number(Fixed::of(0, 4000))),
            ],
        )
        .unwrap(),
    ]
}

/// `s` drawn whole on a display turned as `o` says, with the CPU path's
/// spatial `filters` and `table`.
fn drawn_turned(
    s: &Screen,
    o: Orientation,
    filters: &[CpuSpatial],
    table: Option<&Table>,
) -> Canvas {
    let config = Config {
        orientation: o,
        ..Config::default()
    };
    let mut r = Renderer::new(unifont(), W, H, config);
    r.set_color_table(table).unwrap();
    r.set_spatial_cpu(filters);
    let mut c = Canvas::new(W, H, 0x00ab_cdef);
    r.draw(&s.frame(Age::NEVER), &mut c, 0, &state(s));
    c
}

/// `px` through `filters` at the upright place `upright` and the panel
/// place `panel`, as the GPU path works it: each channel read from 0 to 1
/// as the byte times the float nearest 1/255, and rounded once at the end
/// to the nearest level, a half to the even one.
fn through(filters: &[CpuSpatial], px: u32, upright: (u32, u32), panel: (u32, u32)) -> u32 {
    let mut c = [16, 8, 0].map(|s| (px >> s & 0xff) as f32 * (1.0 / 255.0));
    for f in filters {
        c = f.apply(c, upright, panel);
    }
    let [r, g, b] = c.map(|v| (v * 255.0).round_ties_even().clamp(0.0, 255.0) as u32);
    r << 16 | g << 8 | b
}

/// The row of the upright frame that the display pixel `x`, `y` shows on
/// a display `W` by `H` turned as `o` says: the frame's top row lands on
/// the display's right column when it is turned a quarter clockwise.
fn upright_row(o: Orientation, x: u32, y: u32) -> u32 {
    match o {
        Orientation::Normal => y,
        Orientation::Right => W - 1 - x,
        Orientation::UpsideDown => H - 1 - y,
        Orientation::Left => x,
    }
}

// Every pixel of a frame drawn with the CPU path's spatial filters is the
// plain frame's pixel run through scanlines and then the mask, at its own
// place, and then looked up in the table: the filters come before the
// table. In each of the four turns the scanlines run along the upright
// frame's rows, which a quarter turn lays down the display's columns, and
// the mask's stripes stay on the panel's own columns.
//
// References:
// - ADR-1304 D3, the maintainer's decision of 2026-11-30: scanlines and the mask on the CPU path, before the table's lookup.
#[test]
fn the_cpu_path_s_spatial_filters_run_at_each_pixel_s_place_before_the_table() {
    let s = screen();
    let t = amber();
    let filters = crt();
    let mut lookup = Lookup::new(&t).unwrap();
    for o in [
        Orientation::Normal,
        Orientation::Right,
        Orientation::UpsideDown,
        Orientation::Left,
    ] {
        let plain = drawn_turned(&s, o, &[], None);
        let looked = drawn_turned(&s, o, &filters, Some(&t));
        let mut darkened = 0;
        for y in 0..H {
            for x in 0..W {
                let p = plain.pixel(x, y).unwrap();
                let row = upright_row(o, x, y);
                let want = lookup.map(through(&filters, p, (0, row), (x, y)));
                assert_eq!(looked.pixel(x, y), Some(want), "{o:?} {x},{y}: {p:06x}");
                darkened += usize::from(row % 3 == 2);
            }
        }
        assert!(darkened > 0);
        // the table before the filters gives another frame
        let mut swapped = 0;
        for y in 0..H {
            for x in 0..W {
                let p = plain.pixel(x, y).unwrap();
                let row = upright_row(o, x, y);
                let other = through(&filters, lookup.map(p), (0, row), (x, y));
                swapped += usize::from(looked.pixel(x, y) != Some(other));
            }
        }
        assert!(swapped > 0, "{o:?}");
    }
    // the scanline on the display turned a quarter clockwise: the third
    // column from the right is dark from top to bottom over the border
    let turned = drawn_turned(&s, Orientation::Right, &filters[..1], None);
    let plain = drawn_turned(&s, Orientation::Right, &[], None);
    let border = plain.pixel(W - 3, 0).unwrap();
    assert_ne!(turned.pixel(W - 3, 0), Some(border));
    assert_eq!(turned.pixel(W - 2, 0), plain.pixel(W - 2, 0));
}

// A change of the CPU path's spatial filters draws the next frame whole,
// and the filters the renderer holds already draw nothing. Since each
// filter reads only the pixel it writes, a later frame draws only the
// cells that changed, and the buffer then holds what a whole frame draws.
// A turned renderer keeps its filters.
#[test]
fn the_cpu_path_s_spatial_filters_keep_damage_tracking() {
    let mut s = screen();
    let filters = crt();
    let mut r = Renderer::new(unifont(), W, H, Config::default());
    let mut c = Canvas::new(W, H, 0);
    let st = state(&s);
    r.draw(&s.frame(Age::NEVER), &mut c, 0, &st);
    let since = s.damage.checkpoint();
    r.set_spatial_cpu(&filters);
    assert_eq!(r.spatial_cpu(), filters.as_slice());
    let damage: Vec<Rect> = r.draw(&s.frame(since), &mut c, 1, &st).damage.to_vec();
    let area: u64 = damage.iter().map(Rect::area).sum();
    assert_eq!(area, u64::from(W * H), "{damage:?}");
    let since = s.damage.checkpoint();
    r.set_spatial_cpu(&filters);
    assert!(r.draw(&s.frame(since), &mut c, 1, &st).damage.is_empty());
    let bg = rgb("102030");
    s.text(4, 2, "Q", style(rgb("ffffff"), bg));
    let damage: Vec<Rect> = r.draw(&s.frame(since), &mut c, 1, &st).damage.to_vec();
    let area: u64 = damage.iter().map(Rect::area).sum();
    assert!(area > 0 && area < u64::from(W * H) / 4, "{damage:?}");
    assert_eq!(c, drawn_turned(&s, Orientation::Normal, &filters, None));
    let r = r.turned(Orientation::Right);
    assert_eq!(r.spatial_cpu(), filters.as_slice());
}

// What vtium's notices write beside the frame passes the spatial filters
// too, at the places the runs are written to.
#[test]
fn a_notice_writes_through_the_spatial_filters() {
    let mut r = Renderer::new(unifont(), W, H, Config::default());
    let filters = crt();
    r.set_spatial_cpu(&filters);
    let run = [0x00ff_ffff, 0x00c8_c8c8, 0x0012_3456];
    let mut out = Runs::default();
    r.colored_with_font(&mut out).2.write(3, 5, &run);
    let want: Vec<u32> = (0..3)
        .map(|i| through(&filters, run[i as usize], (0, 5), (3 + i, 5)))
        .collect();
    assert_eq!(out.0, [(3, 5, want)]);
    assert_ne!(out.0[0].2, run.to_vec());
}
