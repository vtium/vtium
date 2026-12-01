//! The GPU path's pictures on the stand-in GL (ADR-1303 D2, D9): each
//! picture's textures uploaded once and kept, the CPU copy step, the one
//! bound both paths share with its eviction and its fallbacks to the CPU
//! copy and the scratch texture, tiles past the largest texture, the
//! layers of a cell that pictures reach, the textures given back when idle,
//! and the release call. The stand-in draws no pixels; tier 2 judges the
//! pixels on llvmpipe against the CPU path's.
#![cfg(all(feature = "gpu", feature = "images"))]

mod common;

use common::{Screen, rgb, unifont};
use vtium_font::Unifont;
use vtium_image::{FramePlacement, LineKey, NewImage, Place, Protocol, Rows, Screens, Store};
use vtium_render::gpu::{
    Blend, Call, Config as GpuConfig, DrawTarget, Format, Gl, PictureStep, Pipeline, Quad, Size,
    StandIn, tiles,
};
use vtium_render::{Config, DrawState, GPU_IDLE_FRAMES, Rect, Renderer};
use vtium_term::Age;

/// 20 by 6 cells of 8x16, the grid filling the display: the pictures'
/// bound is two screens, 122,880 bytes.
const DISPLAY: Size = Size::new(160, 96);
const COLS: usize = 20;
const ROWS: usize = 6;

const PICTURE_INPUTS: [&str; 4] = ["target_size", "picture", "scale", "origin"];
/// A picture that is not opaque, drawn over a copy of the pixels beneath
/// with the blend's tables.
const PICTURE_OVER_INPUTS: [&str; 7] = [
    "target_size",
    "picture",
    "scale",
    "origin",
    "under",
    "under_at",
    "tables",
];
const CELL_INPUTS: [&str; 6] = [
    "target_size",
    "masks",
    "colors",
    "sprites",
    "cell",
    "besides",
];
/// A cell's text layer or vtium's mark, drawn over a copy of the pixels
/// beneath.
const LAYER_INPUTS: [&str; 12] = [
    "target_size",
    "masks",
    "colors",
    "sprites",
    "cell",
    "besides",
    "boxes",
    "box_slot",
    "ink",
    "color_boxes",
    "under",
    "under_at",
];
/// The under shader, which copies the pixels beneath a draw out of a tile
/// and draws the selection's tint back from the copy.
const TINT_INPUTS: [&str; 2] = ["target_size", "under"];
/// The pointer's arrow, drawn over a copy of the pixels beneath.
const ARROW_INPUTS: [&str; 4] = ["target_size", "arrow", "under", "under_at"];

/// A picture: its kitty id, its size, where it goes, and the alpha of
/// every pixel.
struct Pic {
    id: u32,
    size: (u32, u32),
    place: Place,
    z: i32,
    alpha: u32,
}

fn pic(id: u32, size: (u32, u32), (col, row): (u32, u32), (cols, rows): (u32, u32)) -> Pic {
    Pic {
        id,
        size,
        place: Place {
            col,
            row,
            cols,
            rows,
            ..Place::default()
        },
        z: 1,
        alpha: 0xff,
    }
}

/// The frame's placements of `pictures`.
fn placements(pictures: &[Pic]) -> Vec<FramePlacement> {
    let keys: Vec<LineKey> = (1..=ROWS as u64).map(LineKey::new).collect();
    let view = Rows {
        screen: &keys,
        above: &[],
    };
    let screens = Screens {
        main: view,
        alt: Rows::default(),
    };
    let mut store = Store::new();
    store.set_limit(1 << 28);
    for p in pictures {
        let (w, h) = p.size;
        let a = p.alpha;
        // premultiplied: each channel at most the alpha
        let c = move |v: u32| (v & 0xff) * a / 0xff;
        let pixels = (0..h)
            .flat_map(|y| (0..w).map(move |x| a << 24 | c(x * 7) << 16 | c(y * 5) << 8 | c(x ^ y)))
            .collect();
        let new = NewImage {
            protocol: Protocol::KITTY,
            width: w,
            height: h,
            pixels,
            id: p.id,
            number: 0,
            transient: false,
            opaque: None,
        };
        let image = store.add_image(new, None, screens).unwrap();
        let place = Place { z: p.z, ..p.place };
        store.place(image, place, screens, COLS).unwrap();
    }
    store.frame(view, COLS)
}

/// A display on the stand-in GL.
struct Gpu {
    gl: StandIn,
    pipeline: Pipeline,
    buffer: DrawTarget,
    renderer: Renderer<Unifont>,
    screen: Screen,
    since: Age,
}

impl Gpu {
    fn new() -> Gpu {
        Gpu::with_limits(StandIn::LIMITS)
    }

    fn with_limits(limits: vtium_render::gpu::Limits) -> Gpu {
        let mut gl = StandIn::with_limits(limits);
        let pipeline = Pipeline::new(&mut gl, DISPLAY, GpuConfig::default()).unwrap();
        let buffer = gl.import_buffer(&DISPLAY).unwrap();
        Gpu {
            gl,
            pipeline,
            buffer,
            renderer: Renderer::new(unifont(), DISPLAY.width, DISPLAY.height, Config::default()),
            screen: Screen::new(COLS, ROWS, rgb("c0c0c0"), rgb("000000")),
            since: Age::NEVER,
        }
    }

    /// One frame showing `placements`, drawn whole when `whole`; the
    /// calls it made are left in the stand-in.
    fn frame(&mut self, placements: &[FramePlacement], whole: bool) {
        if whole {
            self.pipeline.redraw_whole();
        }
        self.frame_in(placements, &DrawState::default());
    }

    /// One frame showing `placements` in `state`; the calls it made are
    /// left in the stand-in.
    fn frame_in(&mut self, placements: &[FramePlacement], state: &DrawState) {
        self.gl.clear_calls();
        let frame = self
            .screen
            .frame(self.since)
            .with_placements(placements.to_vec());
        self.renderer
            .draw_gpu(
                &mut self.gl,
                &mut self.pipeline,
                &frame,
                &self.buffer,
                1,
                state,
                &[],
            )
            .unwrap();
        self.since = self.screen.damage.checkpoint();
    }

    fn calls(&self) -> &[Call] {
        self.gl.calls()
    }

    /// The sizes of the RGBA8 textures the frame made.
    fn made(&self) -> Vec<Size> {
        self.calls()
            .iter()
            .filter_map(|c| match c {
                Call::CreateTexture(Format::Rgba8, s) => Some(*s),
                _ => None,
            })
            .collect()
    }

    fn freed(&self) -> usize {
        self.calls()
            .iter()
            .filter(|c| matches!(c, Call::FreeTexture))
            .count()
    }

    /// Each draw of the frame through the program of `inputs`: its quads
    /// and its blend, in order.
    fn draws(&self, inputs: &[&str]) -> Vec<(Vec<Quad>, Blend)> {
        self.calls()
            .iter()
            .filter_map(|c| match c {
                Call::Draw {
                    quads,
                    blend,
                    inputs: i,
                } if i == inputs => Some((quads.clone(), *blend)),
                _ => None,
            })
            .collect()
    }

    /// The sizes of the targets the frame made: the copy of the pixels
    /// beneath, since the upright frame's tiles stand before it.
    fn made_frames(&self) -> Vec<Size> {
        self.calls()
            .iter()
            .filter_map(|c| match c {
                Call::CreateFrame(s) => Some(*s),
                _ => None,
            })
            .collect()
    }

    fn copies_made(&self) -> usize {
        self.made_frames().len()
    }

    fn targets_freed(&self) -> usize {
        self.calls()
            .iter()
            .filter(|c| matches!(c, Call::FreeTarget))
            .count()
    }

    fn fills(&self) -> usize {
        self.calls()
            .iter()
            .filter(|c| matches!(c, Call::FillTexture(_)))
            .count()
    }
}

/// How many times the quads cover each pixel of the display.
fn cover(quads: &[Quad]) -> Vec<u32> {
    let mut n = vec![0u32; (DISPLAY.width * DISPLAY.height) as usize];
    for q in quads {
        for y in q.dst[1]..q.dst[1] + q.dst[3] {
            for x in q.dst[0]..q.dst[0] + q.dst[2] {
                n[(y as u32 * DISPLAY.width + x as u32) as usize] += 1;
            }
        }
    }
    n
}

// ADR-1303 D2: GPU scaling uploads the picture's own pixels once, keyed
// by the image, the frame and the pixel revision, and keeps them
#[test]
fn a_picture_at_another_size_is_uploaded_once_at_its_own_size_and_kept() {
    let mut g = Gpu::new();
    // 48x48 drawn over 4 by 2 cells, 32x32: shrunk by 1.5
    let p = placements(&[pic(1, (48, 48), (2, 1), (4, 2))]);
    g.frame(&p, false);
    assert_eq!(g.made(), [Size::new(48, 48)]);
    let draws = g.draws(&PICTURE_INPUTS);
    assert_eq!(draws.len(), 1);
    // opaque, it replaces what lies beneath, over its 32x32
    assert_eq!(draws[0].1, Blend::Replace);
    let n = cover(&draws[0].0);
    assert_eq!(n.iter().sum::<u32>(), 32 * 32);
    assert_eq!(n[(16 * 160 + 16) as usize], 1);
    // drawn whole again, nothing is uploaded
    g.frame(&p, true);
    assert_eq!(g.made(), []);
    assert_eq!(g.draws(&PICTURE_INPUTS).len(), 1);
    let c = g.pipeline.picture_counts();
    assert_eq!(
        (c.kept, c.uncached, c.copies, c.bytes),
        (1, 0, 1, 48 * 48 * 4)
    );
}

// ADR-1303 D2: the CPU copy step uploads the CPU path's copy at the drawn
// size, read one texel a pixel
#[test]
fn the_copy_step_uploads_the_cpu_paths_copy_at_the_drawn_size() {
    let mut g = Gpu::new();
    g.pipeline.set_picture_step(PictureStep::Copy);
    let p = placements(&[pic(1, (48, 48), (2, 1), (4, 2))]);
    g.frame(&p, false);
    assert_eq!(g.made(), [Size::new(32, 32)]);
    g.frame(&p, true);
    assert_eq!(g.made(), []);
}

// ADR-1303 D2: where the bound has no room for a picture's own pixels, it
// is drawn from the CPU copy at its drawn size, kept, so the next frame
// that draws it uploads nothing
#[test]
fn a_picture_whose_own_pixels_pass_the_bound_is_drawn_from_its_kept_copy() {
    let mut g = Gpu::new();
    // 160,000 bytes of its own, past the bound of 122,880; drawn 32x32
    let p = placements(&[pic(1, (200, 200), (2, 1), (4, 2))]);
    g.frame(&p, false);
    assert_eq!(g.made(), [Size::new(32, 32)]);
    g.frame(&p, true);
    assert_eq!(g.made(), []);
    let c = g.pipeline.picture_counts();
    assert_eq!((c.kept, c.uncached, c.bytes), (1, 0, 32 * 32 * 4));
}

// ADR-1303 D2: where the drawn copy has no room either, the part the frame
// draws is scaled for that frame alone into the display's one scratch
// texture, which every such picture shares
#[test]
fn pictures_whose_copies_pass_the_bound_share_one_scratch_texture() {
    let mut g = Gpu::new();
    // each drawn over 40 by 12 cells, 320x192 and 245,760 bytes
    let p = placements(&[
        pic(1, (200, 200), (0, 0), (40, 12)),
        pic(2, (210, 210), (1, 1), (40, 12)),
    ]);
    g.frame(&p, false);
    // one scratch texture, the upright frame's size
    assert_eq!(g.made(), [DISPLAY]);
    let first = g.fills();
    assert!(first >= 2, "each picture filled the scratch: {first}");
    g.frame(&p, true);
    assert_eq!(g.made(), []);
    assert!(g.fills() >= 2);
    let c = g.pipeline.picture_counts();
    assert_eq!((c.kept, c.uncached, c.copies), (0, 4, 0));
}

// ADR-1303 D2, ADR-1100 D5: the cache makes room as the CPU path's does,
// evicting what no placement of the frame shows, least recently placed
// first, and frees each evicted texture in GL; a texture the frame shows
// is never evicted
#[test]
fn eviction_frees_the_least_recently_placed_texture_the_frame_does_not_show() {
    let mut g = Gpu::new();
    // 40,000 bytes each of their own
    let a = pic(1, (100, 100), (0, 0), (4, 2));
    let b = pic(2, (100, 100), (5, 0), (4, 2));
    // 57,600: room once one of the others goes
    let c = pic(3, (120, 120), (10, 0), (4, 2));
    let all = placements(&[a, b, c]);
    let (pa, pb, pc) = (all[0].clone(), all[1].clone(), all[2].clone());
    g.frame(&[pa.clone(), pb.clone()], false);
    assert_eq!(g.made().len(), 2);
    // b shown again with c, so a goes, not b
    g.frame(&[pb.clone(), pc.clone()], true);
    assert_eq!(g.made(), [Size::new(120, 120)]);
    assert_eq!(g.freed(), 1);
    assert_eq!(g.pipeline.picture_counts().evicted, 1);
    g.frame(&[pb], true);
    assert_eq!(g.made(), [], "b was kept");
    g.frame(&[pa], true);
    assert_eq!(g.made(), [Size::new(100, 100)], "a was evicted");
}

// ADR-1303 D2: a picture past the largest texture is held in tiles that
// overlap by twice the filter's reach, and each drawn pixel is drawn once,
// from the tile that owns the source pixel under its centre
#[test]
fn a_picture_past_the_largest_texture_is_tiled_with_twice_the_reach_and_drawn_once() {
    let mut g = Gpu::new();
    g.pipeline.limit_picture_textures(Some(64));
    // 150x100 fitted into 10 by 3 cells, 80x48: drawn 72x48, about 2.1:1,
    // so the filter reaches 3 source pixels and the tiles overlap by 6
    let p = placements(&[pic(1, (150, 100), (1, 1), (10, 3))]);
    g.frame(&p, false);
    let want: Vec<Size> = tiles(Size::new(150, 100), Size::new(64, 64), 6)
        .unwrap()
        .iter()
        .map(|t| Size::new(t.held.width, t.held.height))
        .collect();
    assert!(want.len() >= 4, "{want:?}");
    let mut made = g.made();
    made.sort_by_key(|s| (s.width, s.height));
    let mut want_sorted = want.clone();
    want_sorted.sort_by_key(|s| (s.width, s.height));
    assert_eq!(made, want_sorted);
    let draws = g.draws(&PICTURE_INPUTS);
    assert_eq!(draws.len(), want.len(), "a draw for each tile");
    let quads: Vec<Quad> = draws.into_iter().flat_map(|(q, _)| q).collect();
    let n = cover(&quads);
    assert!(n.iter().all(|&k| k <= 1), "a pixel drawn twice");
    assert_eq!(n.iter().sum::<u32>(), 72 * 48);
}

// ADR-1100 D4: a cell that pictures reach draws its background, the
// pictures below the text, its text layer over them, the pictures above
// the text, and the selection's tint, in that order. The text layer goes
// over the pixels beneath it from a copy of them, made just before it.
#[test]
fn a_cell_under_pictures_draws_its_layers_in_order() {
    let mut g = Gpu::new();
    let st = common::style(rgb("ffffff"), rgb("203040"));
    g.screen.text(0, 0, "layers", st);
    let below = Pic {
        z: -5,
        ..pic(1, (48, 32), (0, 0), (6, 2))
    };
    let above = pic(2, (16, 16), (2, 0), (2, 1));
    g.frame(&placements(&[below, above]), false);
    let order: Vec<(&str, Blend)> = g
        .calls()
        .iter()
        .filter_map(|c| match c {
            Call::Draw { inputs, blend, .. } => {
                let name = match &inputs[..] {
                    i if i == PICTURE_INPUTS => "picture",
                    i if i == CELL_INPUTS => "cell",
                    i if i == LAYER_INPUTS => "layer",
                    i if i == TINT_INPUTS => "copy",
                    _ => return None,
                };
                Some((name, *blend))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        order,
        [
            ("cell", Blend::Replace),
            ("picture", Blend::Replace),
            ("copy", Blend::Replace),
            ("layer", Blend::Replace),
            ("picture", Blend::Replace),
        ]
    );
}

// ADR-1303 D2, D3, ADR-1100 D4: the GPU path leaves no blend to the GPU's
// own rounding, which differs between drivers (the issue on GPU blend
// rounding: GitHub's runner's llvmpipe came in one level below the CPU
// path). A picture that is not opaque, a cell's text layer over the
// pictures beneath it, the selection's tint and the pointer's arrow each
// copy the pixels beneath them out of the tile, then draw over them with
// Replace, reading each pixel where the copy put it.
#[test]
fn every_draw_over_a_picture_reads_a_copy_of_the_pixels_beneath_it() {
    let mut g = Gpu::new();
    let st = common::style(rgb("ffffff"), rgb("203040"));
    g.screen.text(0, 0, "layers", st);
    g.screen.text(0, 1, "under glass", st);
    let below = Pic {
        z: -5,
        ..pic(1, (48, 32), (0, 0), (6, 2))
    };
    // half transparent, above the text, over the picture below it
    let glass = Pic {
        alpha: 0x80,
        ..pic(2, (24, 24), (2, 0), (3, 2))
    };
    let frame = g
        .screen
        .frame(Age::NEVER)
        .with_selection([0..0, 1..4].into_iter().collect())
        .with_placements(placements(&[below, glass]));
    let state = DrawState {
        pointer: Some((10, 3)),
        ..DrawState::default()
    };
    g.gl.clear_calls();
    g.renderer
        .draw_gpu(
            &mut g.gl,
            &mut g.pipeline,
            &frame,
            &g.buffer,
            1,
            &state,
            &[],
        )
        .unwrap();
    let draws: Vec<(&Vec<Quad>, &[&str], Blend, &vtium_render::gpu::Seen)> = g
        .calls()
        .iter()
        .filter_map(|c| match c {
            Call::Draw {
                quads,
                inputs,
                blend,
            } => Some((quads, &inputs[..], *blend)),
            _ => None,
        })
        .zip(g.gl.seen())
        .map(|((q, i, b), s)| (q, i, b, s))
        .collect();
    // nothing blends on the GPU
    for &(_, inputs, blend, _) in &draws {
        assert_eq!(blend, Blend::Replace, "{inputs:?} blends on the GPU");
    }
    assert!(draws.iter().any(|d| d.1 == ARROW_INPUTS), "no arrow drawn");
    // each draw over a copy follows the copy of exactly its own pixels,
    // into the copy's own target, and reads each one where it went
    let mut over = Vec::new();
    for (k, &(quads, inputs, _, seen)) in draws.iter().enumerate() {
        if !inputs.contains(&"under_at") {
            continue;
        }
        over.push(inputs);
        let (copied, copy_inputs, _, copy_seen) = draws[k - 1];
        assert_eq!(copy_inputs, TINT_INPUTS, "{inputs:?} follows no copy");
        assert_ne!(
            copy_seen.target, seen.target,
            "the copy draws into the tile"
        );
        assert!(
            copied.iter().all(|q| q.params[0] >> 24 == 0),
            "a copy tints"
        );
        let at = seen.ivec4.iter().find(|(n, _)| *n == "under_at").unwrap().1;
        assert_eq!(copied.len(), quads.len(), "{inputs:?}");
        for (c, q) in copied.iter().zip(quads.iter()) {
            assert_eq!((c.src[0], c.src[1]), (q.dst[0] as u32, q.dst[1] as u32));
            assert_eq!(
                c.dst,
                [q.dst[0] - at[0], q.dst[1] - at[1], q.dst[2], q.dst[3]],
                "{inputs:?} reads its copy elsewhere"
            );
        }
    }
    assert!(over.contains(&&PICTURE_OVER_INPUTS[..]), "{over:?}");
    assert!(over.contains(&&LAYER_INPUTS[..]), "{over:?}");
    assert!(over.contains(&&ARROW_INPUTS[..]), "{over:?}");
    // the tint copies the selected cells out and tints them back
    assert_eq!(
        draws.iter().filter(|d| d.1 == TINT_INPUTS).count(),
        2 + over.len()
    );
}

// ADR-1100 D4: the selection tints a cell and its pictures with the CPU
// path's arithmetic, read from a copy of the cell, since no draw reads
// its own target
#[test]
fn a_selected_cell_under_a_picture_is_copied_out_and_tinted_back() {
    let mut g = Gpu::new();
    let p = placements(&[pic(1, (32, 32), (0, 0), (4, 2))]);
    g.frame(&p, false);
    assert!(g.draws(&TINT_INPUTS).is_empty());
    // twice: the copy is made once and lasts, so the second frame makes and
    // frees no target
    for (made, freed) in [(1, 0), (0, 0)] {
        let frame = g
            .screen
            .frame(Age::NEVER)
            .with_selection(std::iter::once(0..2).collect());
        g.pipeline.redraw_whole();
        g.gl.clear_calls();
        g.renderer
            .draw_gpu(
                &mut g.gl,
                &mut g.pipeline,
                &frame.with_placements(p.clone()),
                &g.buffer,
                1,
                &DrawState::default(),
                &[],
            )
            .unwrap();
        let tints = g.draws(&TINT_INPUTS);
        assert_eq!(tints.len(), 2, "a copy out and a tint back");
        // the copy's quads copy, the tint's tint at SELECTION_TINT
        assert!(tints[0].0.iter().all(|q| q.params[0] >> 24 == 0));
        assert!(
            tints[1].0.iter().all(|q| q.params[0] >> 24 == 1
                && q.params[1] == u32::from(vtium_render::SELECTION_TINT))
        );
        assert_eq!((g.copies_made(), g.targets_freed()), (made, freed));
    }
}

// the issue on the arrow's blend and the copy frame: the copy grows only
// when a frame draws over more pixels of a tile than it holds, to the
// larger of each side, and a frame that draws over fewer makes nothing
#[test]
fn the_copy_of_the_pixels_beneath_grows_only_when_a_frame_needs_more() {
    let mut g = Gpu::new();
    // half transparent, so drawn over a copy: 3 by 2 cells, 24x32 pixels
    let small = Pic {
        alpha: 0x80,
        ..pic(1, (24, 32), (1, 1), (3, 2))
    };
    g.frame(&placements(&[small]), true);
    assert_eq!(g.made_frames(), [Size::new(24, 32)]);
    // 2 by 3 cells, 16x48: taller, so the copy grows to 24x48
    let tall = Pic {
        alpha: 0x80,
        ..pic(2, (16, 48), (1, 1), (2, 3))
    };
    g.frame(&placements(&[tall]), true);
    assert_eq!(g.made_frames(), [Size::new(24, 48)]);
    assert_eq!(g.targets_freed(), 1);
    // 1 by 1 cell: the copy holds it already
    let one = Pic {
        alpha: 0x80,
        ..pic(3, (8, 16), (0, 0), (1, 1))
    };
    g.frame(&placements(&[one]), true);
    assert!(g.made_frames().is_empty());
    assert_eq!(g.targets_freed(), 0);
}

// the issue on GPU texture garbage collection: a picture no frame placed
// for GPU_IDLE_FRAMES frames gives its textures back, counted in frames
#[test]
fn a_picture_texture_no_frame_shows_is_given_back_after_the_idle_frames() {
    let mut g = Gpu::new();
    let p = placements(&[pic(1, (48, 48), (2, 1), (4, 2))]);
    g.frame(&p, false);
    let live = g.gl.live().0;
    for _ in 1..GPU_IDLE_FRAMES {
        g.frame(&[], false);
        assert_eq!(g.freed(), 0);
    }
    g.frame(&[], false);
    assert_eq!(g.freed(), 1);
    assert_eq!(g.gl.live().0, live - 1);
    assert_eq!(g.pipeline.picture_counts().copies, 0);
}

// the issue on GPU texture garbage collection: a glyph pool gives back
// its last texture once no glyph has held a slot of it for the idle frames
#[test]
fn a_glyph_pools_emptied_texture_is_given_back_after_the_idle_frames() {
    let mut g = Gpu::new();
    let st = common::style(rgb("ffffff"), rgb("000000"));
    // 70 glyphs: a pool's first texture holds 64
    let chars: Vec<char> = ('!'..).take(70).collect();
    for (i, &c) in chars.iter().enumerate() {
        g.screen.put(i % COLS, i / COLS, c, false, st);
    }
    g.frame(&[], false);
    let full = g.pipeline.glyph_texture_bytes().unwrap();
    // the screen now shows one glyph, and the font forgets the rest
    for i in 0..chars.len() {
        g.screen.put(i % COLS, i / COLS, ' ', false, st);
    }
    g.screen.put(0, 0, '!', false, st);
    g.renderer.forget_glyphs(&chars);
    g.frame(&[], false);
    for _ in 1..GPU_IDLE_FRAMES {
        g.frame(&[], false);
        assert_eq!(g.freed(), 0);
    }
    g.frame(&[], false);
    assert_eq!(g.freed(), 1);
    // the second texture held 128 slots of 8x16, in one row
    assert_eq!(g.pipeline.glyph_texture_bytes(), Some(full - 128 * 8 * 16));
}

// the issue on GPU texture garbage collection, and the maintainer's
// decision of 2026-11-04: the release call frees the glyph and picture
// textures and the upright frame, keeps the programs, and the next frame
// makes them again at the display's size and draws whole
#[test]
fn a_release_frees_the_glyph_and_picture_textures_and_the_next_frame_draws_whole() {
    let mut g = Gpu::new();
    // the upright frame, one tile, before any glyph or picture
    let (frame_only, _, _) = g.gl.live();
    assert!(frame_only >= 1);
    let st = common::style(rgb("ffffff"), rgb("000000"));
    g.screen.text(0, 5, "text", st);
    let p = placements(&[pic(1, (48, 48), (2, 1), (4, 2))]);
    g.frame(&p, false);
    let (textures, targets, programs) = g.gl.live();
    assert!(textures > frame_only);
    g.gl.clear_calls();
    g.pipeline.release(&mut g.gl).unwrap();
    // only the buffer and the programs stay: the upright frame's tile and
    // its texture go
    assert_eq!(g.gl.live(), (0, targets - 1, programs));
    assert!(g.calls().contains(&Call::FreeTarget));
    g.gl.clear_calls();
    let frame = g.screen.frame(g.since).with_placements(p);
    let drawn = g
        .renderer
        .draw_gpu(
            &mut g.gl,
            &mut g.pipeline,
            &frame,
            &g.buffer,
            1,
            &DrawState::default(),
            &[],
        )
        .unwrap();
    assert_eq!(
        drawn.damage.to_vec(),
        [Rect {
            x: 0,
            y: 0,
            width: DISPLAY.width,
            height: DISPLAY.height
        }]
    );
    assert!(!g.calls().iter().any(|c| matches!(c, Call::Compile(_))));
    // the upright frame made again at the display's size
    assert!(g.calls().contains(&Call::CreateFrame(DISPLAY)));
    assert!(g.made().contains(&Size::new(48, 48)));
    assert_eq!(g.gl.live(), (textures, targets, programs));
}

// ADR-1303 D2, D3: on a GL whose largest texture is 68, with no limit of
// the renderer's own, a picture's textures and the upright frame's tiles
// stay within it, and each picture and tint quad draws into its tile in
// the tile's own pixels, every pixel of the frame once. 68 is no multiple
// of a cell's 8 or 16, so the tiles' seams cross the picture and the
// selected cells. It holds the 24 line sprites of an 8x16 cell, six
// across and four down in 48x64 (ADR-1202 D8).
#[test]
fn pictures_and_tints_draw_tile_local_across_an_upright_frame_of_several_tiles() {
    let limits = vtium_render::gpu::Limits {
        texture: 68,
        ..StandIn::LIMITS
    };
    let mut g = Gpu::with_limits(limits);
    // 150x100 fitted into 10 by 3 cells from cell 1, 2: drawn 72x48 at
    // 12, 32, across the tiles' seams at x 68 and y 68
    let p = placements(&[pic(1, (150, 100), (1, 2), (10, 3))]);
    // cells 6 to 9 of rows 3 and 4 selected, x 48 to 80 and y 48 to 80,
    // across both seams
    let rows: Vec<std::ops::Range<usize>> = (0..ROWS)
        .map(|r| if r == 3 || r == 4 { 6..10 } else { 0..0 })
        .collect();
    let frame = g.screen.frame(Age::NEVER).with_selection(rows);
    g.gl.clear_calls();
    g.renderer
        .draw_gpu(
            &mut g.gl,
            &mut g.pipeline,
            &frame.with_placements(p),
            &g.buffer,
            1,
            &DrawState::default(),
            &[],
        )
        .unwrap();
    let over = |s: &Size| s.width > 68 || s.height > 68;
    assert!(!g.made().iter().any(over), "{:?}", g.made());
    for c in g.calls() {
        if let Call::CreateFrame(s) = c {
            assert!(!over(s), "{s:?}");
        }
    }
    // the upright frame's tiles, in the order the pipeline made them
    let layout = tiles(DISPLAY, Size::new(68, 68), 0).unwrap();
    assert_eq!(layout.len(), 6, "{layout:?}");
    let origin = |name: u32| {
        let k = g.gl.frame_names().iter().position(|&n| n == name)?;
        layout.get(k).map(|t| t.held)
    };
    // each draw of the frame with what the stand-in saw of it
    let draws: Vec<(&Vec<Quad>, &[&str], &vtium_render::gpu::Seen)> = g
        .calls()
        .iter()
        .filter_map(|c| match c {
            Call::Draw { quads, inputs, .. } => Some((quads, &inputs[..])),
            _ => None,
        })
        .zip(g.gl.seen())
        .map(|((q, i), s)| (q, i, s))
        .collect();
    // the draws of `inputs` into a tile, mapped back into the frame
    let cover = |inputs: &[&str], want: Rect| {
        let mut n = vec![0u32; (DISPLAY.width * DISPLAY.height) as usize];
        for &(quads, i, seen) in &draws {
            let Some(held) = (i == inputs).then(|| origin(seen.target)).flatten() else {
                continue;
            };
            for q in quads {
                // tile-local: inside the tile's own pixels
                assert!(
                    q.dst[0] >= 0
                        && q.dst[1] >= 0
                        && (q.dst[0] + q.dst[2]) as u32 <= held.width
                        && (q.dst[1] + q.dst[3]) as u32 <= held.height,
                    "{inputs:?} quad {:?} past its tile {held:?}",
                    q.dst
                );
                for y in q.dst[1]..q.dst[1] + q.dst[3] {
                    for x in q.dst[0]..q.dst[0] + q.dst[2] {
                        let (fx, fy) = (x as u32 + held.x, y as u32 + held.y);
                        n[(fy * DISPLAY.width + fx) as usize] += 1;
                    }
                }
            }
        }
        for y in 0..DISPLAY.height {
            for x in 0..DISPLAY.width {
                let inside = x >= want.x
                    && x < want.x + want.width
                    && y >= want.y
                    && y < want.y + want.height;
                let k = n[(y * DISPLAY.width + x) as usize];
                assert_eq!(k, u32::from(inside), "{inputs:?} at {x},{y}");
            }
        }
    };
    let rect = |x, y, width, height| Rect {
        x,
        y,
        width,
        height,
    };
    cover(&PICTURE_INPUTS, rect(12, 32, 72, 48));
    // the tint's draws back into the tiles
    cover(&TINT_INPUTS, rect(48, 48, 32, 32));
    // each picture draw places the picture's top left, 12, 32, in its
    // tile's own pixels
    let mut pictures = 0;
    for &(_, i, seen) in &draws {
        let Some(held) = (i == PICTURE_INPUTS).then(|| origin(seen.target)).flatten() else {
            continue;
        };
        let o = seen.ivec4.iter().find(|(n, _)| *n == "origin").unwrap().1;
        assert_eq!(
            (o[0], o[1]),
            (12 - held.x as i32, 32 - held.y as i32),
            "{held:?}"
        );
        pictures += 1;
    }
    assert!(pictures >= 4, "{pictures} picture draws");
    // each tint copies a tile's cells out and draws them back where it
    // copied them from: the copy's source is the draw back's destination,
    // and the draw back reads where the copy wrote
    let tints: Vec<_> = draws.iter().filter(|(_, i, _)| *i == TINT_INPUTS).collect();
    assert_eq!(tints.len(), 8, "a copy and a draw back for each of 4 tiles");
    for pair in tints.chunks(2) {
        let (copy, back) = (pair[0], pair[1]);
        assert!(
            origin(copy.2.target).is_none(),
            "the copy draws into its own target"
        );
        assert!(
            origin(back.2.target).is_some(),
            "the draw back goes to a tile"
        );
        assert_eq!(copy.0.len(), back.0.len());
        for (c, b) in copy.0.iter().zip(back.0) {
            assert_eq!(
                (c.src[0], c.src[1]),
                (b.dst[0] as u32, b.dst[1] as u32),
                "copy {c:?}, back {b:?}"
            );
            assert_eq!(
                (b.src[0], b.src[1]),
                (c.dst[0] as u32, c.dst[1] as u32),
                "copy {c:?}, back {b:?}"
            );
            assert_eq!((c.dst[2], c.dst[3]), (b.dst[2], b.dst[3]));
        }
    }
}

// the issue on the arrow's blend and the copy frame: on a GL whose largest
// texture is 68, a picture that is not opaque, the text layers beneath it
// and the pointer's arrow all cross the tiles' seams at x 68 and y 68. In
// every tile, each draw over a copy follows a copy of exactly the pixels it
// writes in that tile, taken from that tile into the copy's own target and
// inside it, and reads each pixel where the copy put it; each covers its
// area of the frame once across the tiles.
#[test]
fn draws_over_a_copy_read_their_own_tiles_pixels_across_the_seams() {
    let limits = vtium_render::gpu::Limits {
        texture: 68,
        ..StandIn::LIMITS
    };
    let mut g = Gpu::with_limits(limits);
    let st = common::style(rgb("ffffff"), rgb("203040"));
    // cells 5 to 8 of rows 3 and 4: x 40 to 72, y 48 to 80
    g.screen.text(5, 3, "seam", st);
    g.screen.text(5, 4, "SEAM", st);
    // half transparent, above the text: 4 by 3 cells from cell 5, 2, drawn
    // at 40, 32, 32x48
    let glass = Pic {
        alpha: 0x80,
        ..pic(1, (32, 48), (5, 2), (4, 3))
    };
    // the arrow's tip at 66, 66, two pixels short of both seams
    let state = DrawState {
        pointer: Some((66, 66)),
        ..DrawState::default()
    };
    let frame = g
        .screen
        .frame(Age::NEVER)
        .with_placements(placements(&[glass]));
    g.gl.clear_calls();
    g.renderer
        .draw_gpu(
            &mut g.gl,
            &mut g.pipeline,
            &frame,
            &g.buffer,
            1,
            &state,
            &[],
        )
        .unwrap();
    let layout = tiles(DISPLAY, Size::new(68, 68), 0).unwrap();
    let tile = |name: u32| {
        let k = g.gl.frame_names().iter().position(|&n| n == name)?;
        layout.get(k).map(|t| t.held)
    };
    // the copy of the pixels beneath, the frame's one new target
    let copy = g.made_frames();
    assert_eq!(copy.len(), 1, "{copy:?}");
    let copy = copy[0];
    let draws: Vec<(&Vec<Quad>, &[&str], &vtium_render::gpu::Seen)> = g
        .calls()
        .iter()
        .filter_map(|c| match c {
            Call::Draw { quads, inputs, .. } => Some((quads, &inputs[..])),
            _ => None,
        })
        .zip(g.gl.seen())
        .map(|((q, i), s)| (q, i, s))
        .collect();
    // how many times each program's draws over a copy cover each pixel of
    // the frame, mapped back from their tiles, and the tiles they reach
    let mut cover: Vec<(&[&str], Vec<u32>, Vec<Rect>)> = Vec::new();
    for (k, &(quads, inputs, seen)) in draws.iter().enumerate() {
        if !inputs.contains(&"under_at") {
            continue;
        }
        let held = tile(seen.target).expect("a draw over a copy goes to a tile");
        let (copied, copy_inputs, copy_seen) = draws[k - 1];
        assert_eq!(copy_inputs, TINT_INPUTS, "{inputs:?} follows no copy");
        assert!(
            tile(copy_seen.target).is_none(),
            "{inputs:?}: the copy draws into a tile"
        );
        let at = seen.ivec4.iter().find(|(n, _)| *n == "under_at").unwrap().1;
        // the part of each quad inside its tile, which GL draws
        let inside: Vec<[i32; 4]> = quads
            .iter()
            .filter_map(|q| {
                let x0 = q.dst[0].max(0);
                let y0 = q.dst[1].max(0);
                let x1 = (q.dst[0] + q.dst[2]).min(held.width as i32);
                let y1 = (q.dst[1] + q.dst[3]).min(held.height as i32);
                (x1 > x0 && y1 > y0).then_some([x0, y0, x1 - x0, y1 - y0])
            })
            .collect();
        assert_eq!(copied.len(), inside.len(), "{inputs:?} in {held:?}");
        for (c, r) in copied.iter().zip(&inside) {
            assert_eq!(
                (c.src[0], c.src[1]),
                (r[0] as u32, r[1] as u32),
                "{inputs:?} in {held:?} copies other pixels"
            );
            assert_eq!(
                c.dst,
                [r[0] - at[0], r[1] - at[1], r[2], r[3]],
                "{inputs:?} in {held:?} reads its copy elsewhere"
            );
            assert!(
                c.dst[0] >= 0
                    && c.dst[1] >= 0
                    && (c.dst[0] + c.dst[2]) as u32 <= copy.width
                    && (c.dst[1] + c.dst[3]) as u32 <= copy.height,
                "{inputs:?} in {held:?} copies past the {copy:?} copy: {:?}",
                c.dst
            );
        }
        let i = match cover.iter().position(|(i, _, _)| *i == inputs) {
            Some(i) => i,
            None => {
                let n = vec![0u32; (DISPLAY.width * DISPLAY.height) as usize];
                cover.push((inputs, n, Vec::new()));
                cover.len() - 1
            }
        };
        let (_, n, reached) = &mut cover[i];
        if !reached.contains(&held) {
            reached.push(held);
        }
        for r in &inside {
            for y in r[1]..r[1] + r[3] {
                for x in r[0]..r[0] + r[2] {
                    let (fx, fy) = (x as u32 + held.x, y as u32 + held.y);
                    n[(fy * DISPLAY.width + fx) as usize] += 1;
                }
            }
        }
    }
    let arrow = g.renderer.upright_arrow();
    let (hx, hy) = arrow.hot();
    let pointer = Rect {
        x: 66 - hx,
        y: 66 - hy,
        width: arrow.width(),
        height: arrow.height(),
    };
    let rect = |x, y, width, height| Rect {
        x,
        y,
        width,
        height,
    };
    for (inputs, want) in [
        (&PICTURE_OVER_INPUTS[..], rect(40, 32, 32, 48)),
        (&ARROW_INPUTS[..], pointer),
    ] {
        let (_, n, reached) = cover
            .iter()
            .find(|(i, _, _)| *i == inputs)
            .unwrap_or_else(|| panic!("no {inputs:?} draw over a copy"));
        assert_eq!(reached.len(), 4, "{inputs:?} reaches {reached:?}");
        for y in 0..DISPLAY.height {
            for x in 0..DISPLAY.width {
                let inside = x >= want.x
                    && x < want.x + want.width
                    && y >= want.y
                    && y < want.y + want.height;
                let k = n[(y * DISPLAY.width + x) as usize];
                assert_eq!(k, u32::from(inside), "{inputs:?} at {x},{y}");
            }
        }
    }
    // the text layers of cells 5 to 8 of rows 3 and 4, in four tiles
    let (_, n, reached) = cover
        .iter()
        .find(|(i, _, _)| *i == &LAYER_INPUTS[..])
        .expect("no text layer drawn over a copy");
    assert_eq!(reached.len(), 4, "the text layers reach {reached:?}");
    for y in 48..80 {
        for x in 40..72 {
            assert_eq!(
                n[(y * DISPLAY.width + x) as usize],
                1,
                "a text layer at {x},{y}"
            );
        }
    }
}

// ADR-1300 D7: a picture that is not opaque goes over the pixels beneath
// it in linear light through the CPU path's own tables. The first frame
// that shows one uploads them once, as a 64x22 texture of their bytes
// one after another, lowest byte first: the reciprocals from byte 0, the
// linear light from byte 1,024 and the sRGB bytes from byte 1,536. Every
// draw over the pixels beneath samples that one texture, a later frame
// uploads nothing more, and a frame of opaque pictures alone uploads none.
#[test]
fn a_picture_that_is_not_opaque_blends_through_the_cpu_paths_tables() {
    let mut g = Gpu::new();
    g.frame(&placements(&[pic(1, (16, 16), (0, 0), (2, 1))]), true);
    assert_eq!(g.made(), [Size::new(16, 16)], "an opaque picture's tables");
    let glass = || Pic {
        alpha: 0x80,
        ..pic(2, (24, 24), (2, 0), (3, 2))
    };
    let tables_filled = |g: &Gpu| {
        g.calls()
            .iter()
            .filter(|c| matches!(c, Call::FillTexture(r) if (r.width, r.height) == (64, 22)))
            .count()
    };
    g.frame(&placements(&[glass()]), true);
    assert!(g.made().contains(&Size::new(64, 22)), "{:?}", g.made());
    assert_eq!(tables_filled(&g), 1);
    let tables: Vec<u32> =
        g.gl.seen()
            .iter()
            .filter_map(|s| s.textures.iter().find(|(n, _)| *n == "tables"))
            .map(|&(_, t)| t)
            .collect();
    assert!(!tables.is_empty(), "no draw read the tables");
    assert!(tables.iter().all(|&t| t == tables[0]), "{tables:?}");
    let (format, size, bytes) = g.gl.texture_pixels(tables[0]).unwrap();
    assert_eq!((format, size), (Format::Rgba8, Size::new(64, 22)));
    assert_eq!(bytes.len(), 5632);
    let u32_at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let u16_at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]);
    // RECIPROCAL: 0 for alpha 0, (255 * 65536 + 8) / 17 for 17, 255 * 257
    // for 255, rounded from 65,535.5
    assert_eq!(u32_at(0), 0);
    assert_eq!(u32_at(4 * 17), 983_040);
    assert_eq!(u32_at(4 * 255), 65_536);
    // TO_LINEAR: black, the 210 of D7's example, and full brightness
    assert_eq!(u16_at(1024), 0);
    assert_eq!(u16_at(1024 + 2 * 210), 42_226);
    assert_eq!(u16_at(1024 + 2 * 255), 65_520);
    // TO_SRGB: black, step 176 of D7's example, and white
    assert_eq!(bytes[1536], 0);
    assert_eq!(bytes[1536 + 176], 58);
    assert_eq!(bytes[1536 + 4095], 255);
    g.frame(&placements(&[glass()]), true);
    assert!(!g.made().contains(&Size::new(64, 22)), "{:?}", g.made());
    assert_eq!(
        tables_filled(&g),
        0,
        "a later frame uploads the tables again"
    );
}

// A picture below backgrounds lies under each cell's background, and a
// cell whose own background is not the default hides it. Such a cell draws
// as it does with no picture there, through the cell program alone: its
// pixels match the CPU path's, partly covered text pixels included, and
// the frame draws no picture and no text layer over a copy. A selection
// over such a cell draws as over any selected cell, with no tint.
#[test]
fn a_cell_whose_background_hides_the_picture_draws_as_with_no_picture() {
    use common::{Shade, style};
    use vtium_font::Font;
    use vtium_render::Canvas;
    let mut s = Screen::new(COLS, ROWS, rgb("c0c0c0"), rgb("000000"));
    let st = style(rgb("d0d0d0"), rgb("2050a0"));
    s.text(0, 1, "ab", st);
    let mut under = st;
    under
        .attrs
        .set_underline(vtium_term::UnderlineStyle::Single);
    s.text(2, 1, "c", under);
    let state = DrawState {
        background: s.palette.bg(),
        ..DrawState::default()
    };
    let size = (DISPLAY.width, DISPLAY.height);
    for selection in [Vec::new(), vec![0..0, 0..3]] {
        let mut cpu = Renderer::new(Font::new(Shade), size.0, size.1, Config::default());
        let mut canvas = Canvas::new(size.0, size.1, 0);
        let plain = s.frame(Age::NEVER).with_selection(selection.clone());
        cpu.draw(&plain, &mut canvas, 0, &state);
        let hidden = Pic {
            z: i32::MIN,
            ..pic(1, (24, 16), (0, 1), (3, 1))
        };
        let mut gl = StandIn::new();
        let mut pipeline = Pipeline::new(&mut gl, DISPLAY, GpuConfig::default()).unwrap();
        let buffer = gl.import_buffer(&DISPLAY).unwrap();
        let mut gpu = Renderer::new(Font::new(Shade), size.0, size.1, Config::default());
        let frame = s
            .frame(Age::NEVER)
            .with_placements(placements(&[hidden]))
            .with_selection(selection.clone());
        gpu.draw_gpu(&mut gl, &mut pipeline, &frame, &buffer, 0, &state, &[])
            .unwrap();
        let drawn_with = |inputs: &[&str]| {
            gl.calls()
                .iter()
                .filter(|c| matches!(c, Call::Draw { inputs: i, .. } if i == inputs))
                .count()
        };
        assert_eq!(
            drawn_with(&PICTURE_INPUTS),
            0,
            "a picture draw {selection:?}"
        );
        assert_eq!(
            drawn_with(&LAYER_INPUTS),
            0,
            "a text layer over a copy {selection:?}"
        );
        let upright = gl
            .frame_names()
            .iter()
            .rev()
            .find_map(|&n| gl.frame_pixels(n).filter(|(f, _)| *f == DISPLAY))
            .unwrap()
            .1;
        let differ: Vec<(u32, u32, u32, u32)> = (0..size.1)
            .flat_map(|y| (0..size.0).map(move |x| (x, y)))
            .filter_map(|(x, y)| {
                let c = canvas.pixel(x, y)?;
                let p = upright[(y * size.0 + x) as usize];
                (c != p).then_some((x, y, c, p))
            })
            .collect();
        assert!(
            differ.is_empty(),
            "{selection:?}: {} pixels differ from the CPU path's, the first (x, y, cpu, gpu) {:x?}",
            differ.len(),
            differ.first()
        );
    }
}

/// The quads of the frame's draws through the program of `inputs`, of
/// every draw.
fn quads_of(g: &Gpu, inputs: &[&str]) -> Vec<Quad> {
    g.draws(inputs).into_iter().flat_map(|(q, _)| q).collect()
}

/// Whether the quad lies inside the display pixels of the cells from
/// `col`, `row`, `cols` wide and `rows` high.
fn inside(q: &Quad, (col, row): (i32, i32), (cols, rows): (i32, i32)) -> bool {
    let [x, y, w, h] = q.dst;
    x >= col * 8 && y >= row * 16 && x + w <= (col + cols) * 8 && y + h <= (row + rows) * 16
}

/// A screen whose every cell holds a letter, white on a background of its
/// own.
fn lettered(g: &mut Gpu) {
    let st = common::style(rgb("ffffff"), rgb("203040"));
    for row in 0..ROWS {
        g.screen.text(0, row, "the quick brown fox ", st);
    }
}

// ADR-1100 D4: a cell whose pixels are all one opaque picture's, with
// nothing drawn over it, draws nothing of its own on the GPU path, as on
// the CPU path: under an opaque picture above the text over cells of
// text, and under an opaque picture below the text over blank cells, the
// frame queues no quad of the cell program and no text layer for those
// cells, and the picture draws each row's run of cells as one part.
// covers: image.compositor
#[test]
fn cells_under_an_opaque_picture_queue_no_quads_and_each_run_draws_once() {
    for (text, z) in [(true, 1), (false, -5)] {
        let mut g = Gpu::new();
        if text {
            lettered(&mut g);
        }
        let p = Pic {
            z,
            ..pic(1, (48, 48), (2, 1), (6, 3))
        };
        g.frame(&placements(&[p]), true);
        let cells = quads_of(&g, &CELL_INPUTS);
        let under: Vec<&Quad> = cells.iter().filter(|q| inside(q, (2, 1), (6, 3))).collect();
        assert!(under.is_empty(), "text {text}: cell quads {under:?}");
        assert_eq!(
            cells.len(),
            COLS * ROWS - 18,
            "text {text}: the other cells"
        );
        assert!(
            g.draws(&LAYER_INPUTS).is_empty(),
            "text {text}: a text layer"
        );
        assert_eq!(g.copies_made(), 0, "text {text}: a copy of the pixels");
        let parts: Vec<[i32; 4]> = quads_of(&g, &PICTURE_INPUTS)
            .iter()
            .map(|q| q.dst)
            .collect();
        assert_eq!(
            parts,
            [[16, 16, 48, 16], [16, 32, 48, 16], [16, 48, 48, 16]],
            "text {text}"
        );
    }
}

// ADR-1100 D4: the cells under a picture still draw what shows of them: a
// picture that is not opaque goes over each cell's background and text;
// the text goes over an opaque picture below the text; and the cursor
// draws over an opaque picture above the text, a block cursor as the
// cell with no picture, a bar over the cell's picture and an underline
// cursor as vtium's mark.
// covers: image.compositor
#[test]
fn cells_under_a_picture_with_alpha_or_text_above_or_the_cursor_still_draw() {
    let under = |g: &Gpu, inputs: &[&str]| {
        quads_of(g, inputs)
            .iter()
            .filter(|q| inside(q, (2, 1), (6, 3)))
            .count()
    };
    // a picture that is not opaque
    let mut g = Gpu::new();
    lettered(&mut g);
    let glass = Pic {
        alpha: 0x80,
        ..pic(1, (48, 48), (2, 1), (6, 3))
    };
    g.frame(&placements(&[glass]), true);
    assert_eq!(under(&g, &CELL_INPUTS), 18, "backgrounds under glass");
    assert_eq!(under(&g, &LAYER_INPUTS), 18, "text under glass");
    assert_eq!(under(&g, &PICTURE_OVER_INPUTS), 18, "glass over each cell");
    // an opaque picture below the text
    let mut g = Gpu::new();
    lettered(&mut g);
    let below = Pic {
        z: -5,
        ..pic(1, (48, 48), (2, 1), (6, 3))
    };
    g.frame(&placements(&[below]), true);
    assert_eq!(under(&g, &LAYER_INPUTS), 18, "text over the picture");
    assert_eq!(under(&g, &PICTURE_INPUTS), 18, "the picture under the text");
    // the cursor over an opaque picture above the text
    for shape in [
        vtium_term::CursorShape::Block,
        vtium_term::CursorShape::Bar,
        vtium_term::CursorShape::Underline,
    ] {
        let mut g = Gpu::new();
        lettered(&mut g);
        g.screen.cursor.visible = true;
        g.screen.cursor.shape = shape;
        (g.screen.cursor.col, g.screen.cursor.row) = (4, 2);
        let state = DrawState {
            cursor_on: true,
            ..DrawState::default()
        };
        g.frame_in(&placements(&[pic(1, (48, 48), (2, 1), (6, 3))]), &state);
        let cursor = |q: &Quad| inside(q, (4, 2), (1, 1));
        let cells = quads_of(&g, &CELL_INPUTS);
        let marks = quads_of(&g, &LAYER_INPUTS);
        let pictures = quads_of(&g, &PICTURE_INPUTS);
        let (cell, mark, part) = (
            cells.iter().filter(|q| cursor(q)).count(),
            marks.iter().filter(|q| cursor(q)).count(),
            pictures.iter().filter(|q| cursor(q)).count(),
        );
        let want = match shape {
            // the block cursor's cell, with no picture
            vtium_term::CursorShape::Block => (1, 0, 0),
            // the background, the picture, and the bar over them
            vtium_term::CursorShape::Bar => (2, 1, 1),
            // the background, the picture, the text layer and the mark
            vtium_term::CursorShape::Underline => (1, 2, 1),
        };
        assert_eq!((cell, mark, part), want, "{shape:?}");
        // the cursor's row: a run each side of the cursor, and the
        // cursor's own part of the picture where it lies over it
        let mut row: Vec<[i32; 4]> = pictures
            .iter()
            .map(|q| q.dst)
            .filter(|d| d[1] == 32)
            .collect();
        row.sort_unstable();
        let own: &[[i32; 4]] = if part == 1 { &[[32, 32, 8, 16]] } else { &[] };
        let want: Vec<[i32; 4]> = [[16, 32, 16, 16]]
            .iter()
            .chain(own)
            .chain(&[[40, 32, 24, 16]])
            .copied()
            .collect();
        assert_eq!(row, want, "{shape:?}");
        // the cells beside the cursor are still the picture's alone
        assert_eq!(
            cells.iter().filter(|q| inside(q, (2, 1), (6, 3))).count(),
            cell,
            "{shape:?}"
        );
    }
}

// ADR-1303 D3: the pointer's arrow is drawn again over every pixel a
// frame draws, and the pixels a picture alone draws count: when the
// picture under the arrow changes, the arrow is drawn over it again.
#[test]
fn the_arrow_is_drawn_again_over_a_picture_that_changes_under_it() {
    let mut g = Gpu::new();
    lettered(&mut g);
    let state = DrawState {
        pointer: Some((40, 40)),
        ..DrawState::default()
    };
    g.frame_in(&placements(&[pic(1, (48, 48), (2, 1), (6, 3))]), &state);
    assert!(
        !g.draws(&ARROW_INPUTS).is_empty(),
        "the first frame's arrow"
    );
    // another picture in the same cells: its own pixels, drawn at
    // another size
    g.frame_in(&placements(&[pic(2, (96, 96), (2, 1), (6, 3))]), &state);
    assert!(
        !quads_of(&g, &PICTURE_INPUTS).is_empty(),
        "the new picture is drawn"
    );
    assert!(
        quads_of(&g, &CELL_INPUTS).is_empty(),
        "a cell outside the picture is drawn: {:?}",
        quads_of(&g, &CELL_INPUTS)
    );
    assert!(
        !g.draws(&ARROW_INPUTS).is_empty(),
        "the arrow over the new picture"
    );
}
