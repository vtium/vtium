//! The GPU path's frame: five slots in a fixed order (ADR-1303 D1).
//!
//! 1. Pictures at another size: the textures the composition samples for
//!    each picture, by GPU scaling or the CPU copy
//!    (`super::pictures::Pictures`, in a build with `images`).
//! 2. [`Composition`] draws what changed into the upright frame, a texture
//!    the size of the whole display that outlives a frame.
//! 3. [`Color`] maps each pixel's color to a new one.
//! 4. [`Spatial`] reads the upright frame around a pixel.
//! 5. [`Present`] turns the upright frame into the display's buffer, with
//!    the color and spatial steps that are switched on folded into its
//!    pass. A chain of spatial filters that reads other pixels in more than
//!    one filter draws its earlier passes into intermediate frames first,
//!    and present runs the last.
//!
//! The slots never change and a configuration changes only what a slot
//! holds. A slot with nothing to do holds a no-op that makes no GL call,
//! joins no shader source and changes no pixel. In a build with `filters`
//! the color slot holds the head's color table ([`Pipeline::set_color_table`]),
//! and the spatial slot the chain of a vtlook's spatial filters that the
//! pipeline was set up with, with the programs and intermediate frames of
//! its passes before present's.
//!
//! A vtlook's filters stand or fall together. When the driver refuses
//! present or a pass with the spatial filters joined, or GL refuses the
//! color table, the pipeline drops both slots' steps, compiles present
//! without them, and leaves a note for the log: the display then draws the
//! built-in vtlook, which has no filters, until the pipeline is set up
//! again.
//!
//! GL's errors are read at the batch boundaries D7 names: after the set-up's
//! allocations, after the composition's draws and at the end of the frame,
//! and only when the batch made a call. A frame that drew ends with
//! [`Gl::submit`] and waits on the fence it gives ([`Gl::wait`]), so the
//! buffer the display shows next holds a finished frame.
//!
//! A turn of the display changes present's quads alone, and keeps every
//! texture and program: the upright frame is made anew only where a quarter
//! turn swaps its sides.
//!
//! In a build with `filters`, a chain whose shaders read the time or their
//! previous frame draws on the frame clock while the head gives the
//! pipeline a tick for each frame (`Pipeline::set_tick`). Every present
//! under a tick draws the whole buffer, even on a frame that composed
//! nothing, since each pixel may change with the time; the composition
//! still draws only what changed. Without a tick, a shader that reads the
//! time reads time 0 and frame 0, and damage works as for any chain.
//!
//! A chain with a filter that reads its previous frame keeps a history
//! while it draws on the clock: the first clock frame makes it, empty, at
//! the upright frame's tiles, each frame's pass that ends at that filter
//! reads it and writes its other texture, and the two swap once the frame
//! succeeds. The history goes when the clock stops, at a release, when the
//! vtlook's filters are dropped and at a turn, and a display that draws
//! any other chain, or draws off the clock, holds none.
//!
//! [`Pipeline::release`] gives back the glyph and picture textures and the
//! upright frame, as a head does when its VT is released, keeping the
//! programs and the context, and the next frame makes the frame again and
//! draws whole (ADR-1303 D9).
//!
//! References:
//! - ADR-1304 D6: any error in a vtlook's filters puts the display on the built-in vtlook, and a refused compile compiles present again without the filters.
//! - ADR-1305 D6: while a display draws on the clock every present is whole and queues a flip, and the composition still draws only what changed.
//! - ADR-1305 D2: the history's two textures a tile, made when the display starts drawing on the clock under a feedback look, freed whenever it stops, and made again empty after a turn.

use std::collections::VecDeque;

use super::compose::{CELL_VERT, Composition, TARGET_SIZE, Work};
use super::gl::{
    Batch, Blend, Draw, DrawTarget, Error, ErrorKind, Filter, Gl, Input, InputKind, Program, Quad,
    Size, Source, Texture, Value,
};
use super::glyphs::{Glyphs, Spec};
#[cfg(feature = "filters")]
use super::history::History;
#[cfg(feature = "filters")]
use super::passes::{Passes, SPATIAL_PRELUDE, SPATIAL_TILE, filter, tile_place};
use super::region;
#[cfg(feature = "filters")]
use super::spatial::{Chain, Pass};
#[cfg(feature = "filters")]
use super::tick::Tick;
use super::tile::{Tile, meet};
use super::turn::{Turn, upright};
use super::words;
#[cfg(feature = "filters")]
use crate::bounds::COMPILE_LOG_MAX;
use crate::bounds::PRESENT_HISTORY;
use crate::notice::Placed;
use crate::target::{Orientation, Rect};

const PRESENT_HEAD: &str = include_str!("glsl/present_head.frag");
const PRESENT_MAIN: &str = include_str!("glsl/present_main.frag");
#[cfg(feature = "filters")]
const PRESENT_COLOR: &str = include_str!("glsl/present_color.frag");

/// The color step's input: the color table as a 3D texture.
#[cfg(feature = "filters")]
const COLOR_TABLE: Input = Input {
    name: "color_table",
    kind: InputKind::Volume,
};

/// Present's own inputs, before those of the steps folded into it.
const PRESENT_INPUTS: [Input; 2] = [
    TARGET_SIZE,
    Input {
        name: "frame",
        kind: InputKind::Texture,
    },
];

/// Slot 3: a step that maps each pixel's color to a new one. Its no-op is
/// the identity, which present leaves out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Color {
    /// No color step.
    #[default]
    None,
    /// The head's color table, which present samples with linear
    /// filtering. A pipeline set up with it and no table yet samples the
    /// identity table, which changes no color.
    ///
    /// References:
    /// - ADR-1304 D2: the GPU path's color step.
    #[cfg(feature = "filters")]
    Table,
}

impl Color {
    /// The GLSL it joins into present's fragment shader: the macro
    /// `COLOR_STEP` and `vec4 color_step(vec4)`.
    fn source(self) -> &'static [&'static str] {
        match self {
            Color::None => &[],
            #[cfg(feature = "filters")]
            Color::Table => &[PRESENT_COLOR],
        }
    }

    /// The inputs it adds to present's.
    fn inputs(self) -> &'static [Input<'static>] {
        match self {
            Color::None => &[],
            #[cfg(feature = "filters")]
            Color::Table => &[COLOR_TABLE],
        }
    }
}

/// Slot 4: a step that reads the upright frame around a pixel, such as a
/// CRT look. Its no-op is the identity, which present leaves out.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub enum Spatial {
    /// No spatial step.
    #[default]
    None,
    /// A vtlook's spatial filters, in passes: each pass but the last draws
    /// into an intermediate frame, and the last joins present after the
    /// prelude, before the turn and the color step.
    ///
    /// References:
    /// - ADR-1304 D3: the spatial layer, a chain of pieces in passes that ends in present.
    #[cfg(feature = "filters")]
    Chain(Chain),
}

impl Spatial {
    /// The chain's last pass, which present runs.
    #[cfg(feature = "filters")]
    fn last(&self) -> Option<&Pass> {
        match self {
            Spatial::None => None,
            Spatial::Chain(c) => c.last(),
        }
    }

    /// The GLSL it joins into present's fragment shader: the macro
    /// `SPATIAL_STEP` and `vec4 spatial_step(ivec2)`, which takes the
    /// texel of the pass's input in the tile present draws from.
    fn source(&self) -> Vec<&str> {
        match self {
            Spatial::None => Vec::new(),
            #[cfg(feature = "filters")]
            Spatial::Chain(c) => vec![SPATIAL_PRELUDE, c.last().map_or("", Pass::glsl)],
        }
    }

    /// The inputs it adds to present's.
    fn inputs(&self) -> Vec<Input<'_>> {
        match self {
            Spatial::None => Vec::new(),
            #[cfg(feature = "filters")]
            Spatial::Chain(c) => [SPATIAL_TILE]
                .into_iter()
                .chain(c.last().into_iter().flat_map(Pass::inputs))
                .collect(),
        }
    }

    /// The values of its inputs for a draw from `tile` of an upright frame
    /// of `size`, at `tick`.
    #[cfg_attr(
        not(feature = "filters"),
        expect(unused_variables, reason = "no spatial step")
    )]
    fn values(
        &self,
        tile: &Tile,
        size: Size,
        #[cfg(feature = "filters")] tick: Tick,
    ) -> Vec<(&str, Value<'static>)> {
        match self {
            Spatial::None => Vec::new(),
            #[cfg(feature = "filters")]
            Spatial::Chain(c) => [("spatial_tile", tile_place(tile, size))]
                .into_iter()
                .chain(c.last().into_iter().flat_map(|p| p.values(tick)))
                .collect(),
        }
    }

    /// How present samples its input: through the GPU's linear filter when
    /// the last pass's first piece reads smoothly, and texel by texel
    /// otherwise.
    fn filter(&self) -> Filter {
        #[cfg(feature = "filters")]
        if let Some(pass) = self.last() {
            return filter(pass);
        }
        Filter::Nearest
    }

    /// How many pixels from the pixel it writes the step reads, on each
    /// side. The upright frame's tiles overlap by twice it, so that every
    /// pixel a tile owns has its neighbours in that tile (ADR-1303 D3).
    pub fn reach(&self) -> u32 {
        match self {
            Spatial::None => 0,
            #[cfg(feature = "filters")]
            Spatial::Chain(c) => c.reach(),
        }
    }

    /// Whether `e`, from compiling present with this step joined, is the
    /// vtlook's failure and not the GPU path's: a chain whose code the
    /// driver refuses, or whose uniforms the ledger finds unlike its
    /// parameters.
    #[cfg(feature = "filters")]
    fn refused(&self, e: &Error) -> bool {
        matches!(self, Spatial::Chain(_))
            && matches!(e.kind, ErrorKind::Compile | ErrorKind::Misuse)
    }

    /// Whether every present draws the whole buffer because the step reads
    /// other pixels than the one it writes. A chain whose filters all read
    /// only their own pixel leaves present drawing only what changed. A
    /// step that reads the time makes every present whole only while the
    /// pipeline draws on the clock, which [`Pipeline::presents_whole`]
    /// adds.
    ///
    /// A shader in Ghostty's dialect reaches the whole frame, so a chain
    /// that holds one makes every present whole too.
    ///
    /// References:
    /// - ADR-1304 D3: a filter that reads only the pixel it writes keeps damage tracking, and one that reads any other makes every present whole.
    /// - ADR-1304 D20, "a chain": a translated shader reaches the whole frame, so every present under it is whole.
    pub fn presents_whole(&self) -> bool {
        match self {
            Spatial::None => false,
            #[cfg(feature = "filters")]
            Spatial::Chain(c) => c.reach() > 0 || c.desktop(),
        }
    }

    /// Whether the step holds a filter that reads the time or its previous
    /// frame, so that a display drawing it draws on the frame clock.
    pub fn clocked(&self) -> bool {
        match self {
            Spatial::None => false,
            #[cfg(feature = "filters")]
            Spatial::Chain(c) => c.clocked(),
        }
    }

    /// Whether the step holds a filter that reads its previous frame, so
    /// that a display drawing it on the clock holds a history.
    #[cfg(feature = "filters")]
    fn feedback(&self) -> bool {
        match self {
            Spatial::None => false,
            Spatial::Chain(c) => c.feedback(),
        }
    }
}

/// What the configuration puts in each slot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Config {
    pub color: Color,
    pub spatial: Spatial,
}

/// Slot 1, pictures at another size, in a build with `images`.
#[cfg(feature = "images")]
use super::pictures::Pictures;

/// Slot 1 in a build without `images`, which draws no picture.
#[cfg(not(feature = "images"))]
#[derive(Debug)]
struct Pictures;

#[cfg(not(feature = "images"))]
impl Pictures {
    fn new() -> Pictures {
        Pictures
    }

    fn release<G: Gl>(&mut self, _gl: &mut G) -> Result<(), Error> {
        Ok(())
    }
}

/// Slot 5, present.
#[derive(Debug)]
struct Present {
    program: Program,
    /// The rectangles each recent frame composed, newest first.
    history: VecDeque<Vec<Rect>>,
}

impl Present {
    /// Compiles present's program, with the steps of `color` and `spatial`
    /// joined in.
    fn new<G: Gl>(gl: &mut G, color: Color, spatial: &Spatial) -> Result<Present, Error> {
        let fragment: Vec<&str> = [PRESENT_HEAD]
            .into_iter()
            .chain(spatial.source())
            .chain(color.source().iter().copied())
            .chain([PRESENT_MAIN])
            .collect();
        let inputs: Vec<Input<'_>> = PRESENT_INPUTS
            .iter()
            .copied()
            .chain(spatial.inputs())
            .chain(color.inputs().iter().copied())
            .collect();
        let program = gl.compile(&Source {
            vertex: &[CELL_VERT],
            fragment: &fragment,
            inputs: &inputs,
        })?;
        Ok(Present {
            program,
            history: VecDeque::with_capacity(PRESENT_HISTORY),
        })
    }

    /// Turns into `target`, a buffer `age` frames old, what it lacks: the
    /// union of the upright frame's rectangles composed over its age,
    /// `composed` the newest, or the whole buffer at age 0 or past the
    /// history; the whole buffer too when the spatial step presents whole
    /// and it lacks anything, or when what it lacks includes the whole. A
    /// clock frame, `clock`, draws the whole buffer even when it lacks
    /// nothing, and counts for the ages that follow; its chain's pieces
    /// that read the time read `tick`.
    /// Each tile of the upright frame draws the part it owns. Gives the
    /// rectangles of the buffer it drew, the frame's damage, which do not
    /// overlap, so the display reads back and commits each damaged pixel
    /// once however many of the frames composed it. A buffer that lacks
    /// nothing is not drawn, and the frame does not count for the ages that
    /// follow, as on the CPU path.
    ///
    /// Under a chain of several passes, each tile present draws in first
    /// runs the passes before present's, and present reads the last
    /// texture they drew in place of the upright frame: an intermediate
    /// frame, or the tile's history, `history`, which the pass that ends at
    /// a filter reading its previous frame writes.
    #[expect(
        clippy::too_many_arguments,
        reason = "the frame, the buffer and its age, what the frame composed, the clock, and the steps' inputs"
    )]
    fn draw<G: Gl>(
        &mut self,
        gl: &mut G,
        composition: &Composition,
        turn: Turn,
        target: &DrawTarget,
        age: u32,
        composed: Vec<Rect>,
        clock: bool,
        spatial: &Spatial,
        #[cfg(feature = "filters")] passes: &Passes,
        #[cfg(feature = "filters")] history: Option<&History>,
        #[cfg(feature = "filters")] tick: Tick,
        table: Option<&Texture>,
    ) -> Result<Vec<Rect>, Error> {
        let whole = clock || spatial.presents_whole();
        self.history.push_front(composed);
        let age = usize::try_from(age).unwrap_or(usize::MAX);
        // The history holds every frame composed since the pipeline was
        // made or last forgot its buffers, newest first, this frame's
        // included, and the first of those frames composed the whole
        // upright frame. A buffer `age` frames old lacks the newest `age`
        // of them; at an age equal to the history's length, that includes
        // the whole first one, as the CPU path's held serial does.
        let unknown = age == 0 || age > self.history.len().min(PRESENT_HISTORY);
        let lacking: Vec<Rect> = if unknown {
            Vec::new()
        } else {
            region::union(self.history.iter().take(age).flatten().copied())
        };
        if !unknown && lacking.is_empty() && !clock {
            self.history.pop_front();
            return Ok(lacking);
        }
        self.history.truncate(PRESENT_HISTORY);
        let size = target.size();
        let all = composition.size().rect();
        let rects = if unknown || whole || lacking.iter().any(|&r| meet(r, all) == Some(all)) {
            vec![all]
        } else {
            lacking
        };
        #[cfg_attr(
            not(feature = "filters"),
            expect(unused_variables, reason = "no passes before present")
        )]
        for (k, (tile, frame)) in composition.tiles().enumerate() {
            let frame = frame.ok_or_else(|| Error::new(ErrorKind::Misuse, words::PRESENT))?;
            let quads: Vec<Quad> = rects
                .iter()
                .filter_map(|&r| meet(r, tile.owned))
                .map(|r| quad(r, tile, turn))
                .collect();
            if quads.is_empty() {
                continue;
            }
            #[cfg(feature = "filters")]
            let frame = match spatial {
                Spatial::Chain(c) => {
                    let past = match history {
                        Some(h) => {
                            let (read, write) = h.tile(k, tile.held)?;
                            Some((read, write, h.empty()))
                        }
                        None => None,
                    };
                    passes.draw(gl, c, k, tile, frame, past, composition.size(), turn, tick)?
                }
                Spatial::None => frame,
            };
            let inputs: Vec<(&str, Value<'_>)> = [
                (
                    "target_size",
                    Value::Vec2([size.width as f32, size.height as f32]),
                ),
                ("frame", Value::Texture(frame, spatial.filter())),
            ]
            .into_iter()
            .chain(table.map(|t| ("color_table", Value::Volume(t, Filter::Linear))))
            .chain(spatial.values(
                tile,
                composition.size(),
                #[cfg(feature = "filters")]
                tick,
            ))
            .collect();
            gl.draw(&Draw {
                target,
                program: &self.program,
                inputs: &inputs,
                quads: &quads,
                blend: Blend::Replace,
                scissor: None,
            })?;
        }
        Ok(rects.into_iter().map(|r| turn.down(r)).collect())
    }

    /// Forgets what the buffers hold, so the next present draws whole.
    fn forget(&mut self) {
        self.history.clear();
    }
}

/// The programs of slots 3 and 4: present's, with the steps joined in,
/// and in a build with `filters` each pass of the spatial chain before
/// present's. They compile together, and a vtlook whose chain the driver
/// refuses in any of them draws without its filters.
#[derive(Debug)]
struct Steps {
    present: Present,
    #[cfg(feature = "filters")]
    passes: Passes,
}

impl Steps {
    /// Compiles the passes of `spatial` before present's, then present's
    /// program with the steps of `color` and `spatial` joined in. A
    /// compile that fails frees what compiled before it. Its error comes
    /// with the place of the failed pass among the passes before
    /// present's, counted from 0, or `None` when present's own compile
    /// failed.
    fn new<G: Gl>(
        gl: &mut G,
        color: Color,
        spatial: &Spatial,
    ) -> Result<Steps, (Option<usize>, Error)> {
        #[cfg(feature = "filters")]
        let passes = match spatial {
            Spatial::Chain(c) => Passes::compile(gl, c).map_err(|(i, e)| (Some(i), e))?,
            Spatial::None => Passes::default(),
        };
        match Present::new(gl, color, spatial) {
            Ok(present) => Ok(Steps {
                present,
                #[cfg(feature = "filters")]
                passes,
            }),
            Err(e) => {
                // the error that matters is the compile's
                #[cfg(feature = "filters")]
                let _ = passes.free(gl);
                Err((None, e))
            }
        }
    }

    /// Frees the programs.
    fn free<G: Gl>(self, gl: &mut G) -> Result<(), Error> {
        let present = gl.free_program(self.present.program);
        #[cfg(feature = "filters")]
        let present = present.and(self.passes.free(gl));
        present
    }
}

/// A quad that turns `r` of the upright frame, which `tile` holds, onto
/// the display: `dst` the display's rectangle it draws, `src` the tile's
/// texels under `r`, and the turn's code in its first parameter, which
/// present's shader reads as `params.x`.
fn quad(r: Rect, tile: &Tile, turn: Turn) -> Quad {
    let i = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
    let d = turn.down(r);
    Quad {
        dst: [i(d.x), i(d.y), i(d.width), i(d.height)],
        src: [
            r.x.saturating_sub(tile.held.x),
            r.y.saturating_sub(tile.held.y),
            r.width,
            r.height,
        ],
        params: [turn.code(), 0, 0, 0],
    }
}

/// What [`Pipeline::begin`] decided for a frame.
#[derive(Debug)]
pub(crate) struct Begun {
    /// The composition draws the whole upright frame.
    pub(crate) whole: bool,
    /// Where the last frame's notices were that this one no longer draws.
    pub(crate) gone: Vec<Rect>,
}

/// The GPU path's frame for one display, through its five slots.
#[derive(Debug)]
pub struct Pipeline {
    /// The display's turn and size, which every buffer it lends has.
    turn: Turn,
    pictures: Pictures,
    composition: Composition,
    color: Color,
    /// The color table present samples while `color` is [`Color::Table`],
    /// and the id of the table it holds, `None` for the identity a
    /// pipeline set up with the color step starts from.
    table: Option<(Texture, Option<u64>)>,
    /// The id of the last table that failed to go in, which the pipeline
    /// does not try again. Only the color filters hand a pipeline a table,
    /// so the field exists only with them.
    #[cfg(feature = "filters")]
    failed: Option<u64>,
    spatial: Spatial,
    /// The passes of the spatial chain before present's, and their
    /// intermediate frames.
    #[cfg(feature = "filters")]
    passes: Passes,
    /// Whether the vtlook's filters failed on this display after a chain
    /// of spatial filters was set up: the display draws the built-in
    /// vtlook, and the color slot stays empty whatever table the renderer
    /// hands over, until the pipeline is set up again.
    #[cfg(feature = "filters")]
    dropped: bool,
    /// Why the set-up dropped the vtlook's filters, when it did.
    #[cfg(feature = "filters")]
    refusal: Option<Refusal>,
    /// The tick of the frame the pipeline draws next while its display
    /// draws on the frame clock, and `None` while it does not.
    #[cfg(feature = "filters")]
    tick: Option<Tick>,
    /// The display's history while it draws on the clock a chain with a
    /// filter that reads its previous frame, and `None` otherwise.
    #[cfg(feature = "filters")]
    history: Option<History>,
    present: Present,
    /// The pipeline's own notes for the log, beside the composition's.
    notes: Vec<String>,
}

impl Pipeline {
    /// Sets up the frame for an upright display of `size`:
    /// [`Pipeline::turned`] with [`Orientation::Normal`].
    pub fn new<G: Gl>(gl: &mut G, size: Size, config: Config) -> Result<Pipeline, Error> {
        Pipeline::turned(gl, size, Orientation::Normal, config)
    }

    /// Sets up the frame for a display of `size` turned as `orientation`
    /// says: the upright frame in tiles, overlapping by twice the spatial
    /// step's reach, the composition's programs, and present's program with
    /// the configured steps joined in. Its allocations are one batch,
    /// checked once. A chain of spatial filters in several passes also
    /// compiles a program for each pass before present's and makes their
    /// intermediate frames, in the same batch.
    ///
    /// When the driver refuses present or a pass with a chain of spatial
    /// filters joined, or the ledger finds a piece's uniforms unlike its
    /// parameters, the vtlook's filters fail: present is compiled again
    /// with neither step, the display draws the built-in vtlook, and a note
    /// for the log carries the driver's log on one line. So does a chain
    /// with a shader in Ghostty's dialect where the GL has no desktop
    /// context, or where the upright frame needs more than one tile, which
    /// the shader's reach of the whole frame cannot span. The pipeline
    /// remembers which of these dropped the filters, which
    /// `Pipeline::refused_ghostty` and `Pipeline::unspanned` give with the
    /// `filters` feature, so that the head can word its warning for the
    /// cause. The set-up fails
    /// only when present does not compile even without the steps, as a
    /// failure of the GPU path itself. The upright frame keeps the overlap
    /// it was made with.
    ///
    /// References:
    /// - ADR-1304 D6: a refused compile puts the head on the built-in vtlook, present is compiled again without filter pieces, and only a compile that fails without them counts as a failed set-up.
    pub fn turned<G: Gl>(
        gl: &mut G,
        size: Size,
        orientation: Orientation,
        config: Config,
    ) -> Result<Pipeline, Error> {
        let overlap = config.spatial.reach().saturating_mul(2);
        let turn = Turn::new(orientation, size);
        let composition = Composition::new(gl, turn.upright(), overlap)?;
        let Config { color, spatial } = config;
        // a shader in Ghostty's dialect reads the whole frame, which only
        // an upright frame of one tile holds
        #[cfg(feature = "filters")]
        let spans = match &spatial {
            Spatial::Chain(c) if c.desktop() && composition.tiles().nth(1).is_some() => Err(
                Error::new(ErrorKind::Compile, words::desktop_tiles(turn.upright())),
            ),
            _ => Ok(()),
        };
        #[cfg(not(feature = "filters"))]
        let spans: Result<(), Error> = Ok(());
        #[cfg(feature = "filters")]
        let unspanned = spans.is_err();
        // the notes for the log: why the vtlook's filters were dropped
        let compiled = spans
            .map_err(|e| (None, e))
            .and_then(|()| Steps::new(gl, color, &spatial));
        #[cfg(feature = "filters")]
        let mut refusal = None;
        let (steps, color, spatial, notes) = match compiled {
            Ok(p) => (p, color, spatial, Vec::new()),
            #[cfg(feature = "filters")]
            Err((pass, e)) if spatial.refused(&e) => {
                match Steps::new(gl, Color::None, &Spatial::None) {
                    Ok(p) => {
                        let (why, r) = match pass.and_then(|i| desktop_piece(&spatial, i)) {
                            _ if unspanned => (e.detail, Refusal::Tiles),
                            Some(name) => (
                                words::compiling_ghostty(&name, &one_line(&e.detail)),
                                Refusal::Ghostty(name),
                            ),
                            None => (
                                words::compiling_spatial(&places(&spatial), &one_line(&e.detail)),
                                Refusal::Own,
                            ),
                        };
                        refusal = Some(r);
                        (p, Color::None, Spatial::None, vec![words::dropped(&why)])
                    }
                    Err((_, e)) => {
                        // the error that matters is the compile's
                        let _ = composition.free(gl);
                        return Err(e);
                    }
                }
            }
            Err((_, e)) => {
                // the error that matters is the compile's
                let _ = composition.free(gl);
                return Err(e);
            }
        };
        #[cfg(feature = "filters")]
        let dropped = !notes.is_empty();
        let table = match identity(gl, color) {
            Ok(t) => t,
            Err(e) => {
                // the error that matters is the upload's
                let _ = composition.free(gl);
                let _ = steps.free(gl);
                return Err(e);
            }
        };
        let Steps {
            present,
            #[cfg(feature = "filters")]
            passes,
        } = steps;
        let mut pipeline = Pipeline {
            turn,
            pictures: Pictures::new(),
            composition,
            color,
            table: table.map(|t| (t, None)),
            #[cfg(feature = "filters")]
            failed: None,
            spatial,
            #[cfg(feature = "filters")]
            passes,
            #[cfg(feature = "filters")]
            dropped,
            #[cfg(feature = "filters")]
            refusal,
            #[cfg(feature = "filters")]
            tick: None,
            #[cfg(feature = "filters")]
            history: None,
            present,
            notes,
        };
        // the intermediate frames are allocations of the same batch
        if let Err(e) = pipeline
            .ready_passes(gl)
            .and_then(|_| gl.check(Batch::Uploads))
        {
            // the error that matters is the check's
            let _ = pipeline.free(gl);
            return Err(e);
        }
        Ok(pipeline)
    }

    /// Draws one frame into `target`, the display's buffer `age` frames
    /// old (0 when its contents are unknown), and gives the rectangles of
    /// the buffer it drew: the frame's damage. A frame that composes nothing
    /// into a buffer that lacks nothing makes no call and gives no damage,
    /// and the display does not swap it. A buffer of another size than the
    /// display's is refused.
    ///
    /// A frame that fails leaves the upright frame and the buffers unknown,
    /// so the next frame composes and presents whole (ADR-1303 D3, D9).
    pub fn frame<G: Gl>(
        &mut self,
        gl: &mut G,
        work: &Work<'_>,
        target: &DrawTarget,
        age: u32,
    ) -> Result<Vec<Rect>, Error> {
        if target.size() != self.turn.display {
            return Err(Error::new(ErrorKind::Misuse, words::BUFFER_SIZE_DISPLAY));
        }
        let drawn = self.slots(gl, work, target, age);
        if drawn.is_err() {
            self.redraw_whole();
        }
        drawn
    }

    fn slots<G: Gl>(
        &mut self,
        gl: &mut G,
        work: &Work<'_>,
        target: &DrawTarget,
        age: u32,
    ) -> Result<Vec<Rect>, Error> {
        // a frame after a release makes the upright frame again first, then
        // the history of a clock frame under a chain that reads its previous
        // frame, and the intermediate frames of a chain of passes, at its
        // tiles
        let restored = self.composition.restore(gl)?;
        let restored = restored
            .saturating_add(self.ready_history(gl)?)
            .saturating_add(self.ready_passes(gl)?);
        #[cfg(feature = "images")]
        let pictures = self
            .pictures
            .prepare(gl, work.pictures, self.composition.size())?;
        #[cfg(not(feature = "images"))]
        let pictures = 0usize;
        let uploads = pictures
            .saturating_add(restored)
            .saturating_add(work.uploads)
            .saturating_add(self.composition.prepare(gl, work)?);
        if uploads > 0 {
            gl.check(Batch::Uploads)?;
        }
        let composed = self.composition.draw(
            gl,
            work,
            #[cfg(feature = "images")]
            &self.pictures,
        )?;
        self.composition.end_frame(gl, !work.shifts.is_empty())?;
        if !composed.is_empty() {
            gl.check(Batch::Draws)?;
        }
        // slots 3 and 4 run in present's pass, after a chain's passes
        // before it
        let clock = self.on_clock();
        let damage = self.present.draw(
            gl,
            &self.composition,
            self.turn,
            target,
            age,
            composed,
            clock,
            &self.spatial,
            #[cfg(feature = "filters")]
            &self.passes,
            #[cfg(feature = "filters")]
            self.history.as_ref(),
            #[cfg(feature = "filters")]
            self.tick.unwrap_or(Tick::STILL),
            self.table.as_ref().map(|(t, _)| t),
        )?;
        if damage.is_empty() {
            return Ok(damage);
        }
        gl.check(Batch::Frame)?;
        let fence = gl.submit(target)?;
        gl.wait(fence)?;
        // the frame succeeded: what it wrote is what the next one reads
        #[cfg(feature = "filters")]
        if let Some(h) = &mut self.history {
            h.swap();
        }
        Ok(damage)
    }

    /// Gives back the glyph and picture textures, the upright frame, the
    /// intermediate frames of a chain's passes and the history, keeping
    /// the compiled programs and the context, as a head does when its VT is
    /// released (ADR-1303 D9). The next frame makes the upright frame and
    /// the intermediate frames again at the display's size, makes the
    /// glyphs again, uploads the pictures it draws, and composes and
    /// presents whole. The next clock frame makes the history again, empty.
    ///
    /// References:
    /// - ADR-1305 D2: a VT release frees the history with the glyph and picture textures.
    pub fn release<G: Gl>(&mut self, gl: &mut G) -> Result<(), Error> {
        let pictures = self.pictures.release(gl);
        let composition = self.composition.release(gl);
        #[cfg(feature = "filters")]
        let composition = composition
            .and(self.passes.release(gl))
            .and(self.free_history(gl));
        self.present.forget();
        pictures.and(composition)
    }

    /// Makes the intermediate frames of a chain of several passes at the
    /// upright frame's tiles, where they do not stand yet: at set-up, after
    /// a release, and after a turn that reshaped the upright frame. Gives
    /// how many it made.
    #[cfg_attr(
        not(feature = "filters"),
        expect(
            clippy::unnecessary_wraps,
            clippy::unused_self,
            unused_variables,
            reason = "no passes"
        )
    )]
    fn ready_passes<G: Gl>(&mut self, gl: &mut G) -> Result<usize, Error> {
        #[cfg(feature = "filters")]
        {
            let held: Vec<Rect> = self.composition.tiles().map(|(t, _)| t.held).collect();
            self.passes.ready(gl, &held, self.history.is_some())
        }
        #[cfg(not(feature = "filters"))]
        Ok(0)
    }

    /// Makes the history, empty, at the upright frame's tiles when the
    /// display draws on the clock a chain with a filter that reads its
    /// previous frame and holds no history; frees it when the display draws
    /// any other way. Only a turn reshapes the tiles, and a turn frees the
    /// history first. Gives how many textures it made, each a call of the
    /// frame's batch of uploads. An error making it, out of memory
    /// included, is the frame's.
    ///
    /// References:
    /// - ADR-1305 D2: the history is made when the display starts drawing on the clock under a feedback look, at the upright frame's tiles, and an out-of-memory error while making it is the GPU path's like any other.
    #[cfg_attr(
        not(feature = "filters"),
        expect(
            clippy::unnecessary_wraps,
            clippy::unused_self,
            unused_variables,
            reason = "no history"
        )
    )]
    fn ready_history<G: Gl>(&mut self, gl: &mut G) -> Result<usize, Error> {
        #[cfg(feature = "filters")]
        {
            if !(self.on_clock() && self.spatial.feedback()) {
                return self.free_history(gl).map(|()| 0);
            }
            if self.history.is_some() {
                return Ok(0);
            }
            let held: Vec<Rect> = self.composition.tiles().map(|(t, _)| t.held).collect();
            let history = History::make(gl, &held)?;
            let made = history.textures();
            self.history = Some(history);
            Ok(made)
        }
        #[cfg(not(feature = "filters"))]
        Ok(0)
    }

    /// Frees the history, where the pipeline holds one.
    #[cfg(feature = "filters")]
    fn free_history<G: Gl>(&mut self, gl: &mut G) -> Result<(), Error> {
        self.history.take().map_or(Ok(()), |h| h.free(gl))
    }

    /// Chooses the step that draws pictures at another size: GPU scaling,
    /// the default, or the CPU copy, which tests choose to check a
    /// picture's pixels exactly (ADR-1303 D2). No key of vtium.conf sets
    /// it. A picture already uploaded keeps its textures while they last.
    #[cfg(feature = "images")]
    pub fn set_picture_step(&mut self, step: super::PictureStep) {
        self.pictures.set_step(step);
    }

    /// Holds the picture textures to `side` pixels a side, or the GPU's
    /// largest texture with `None`, so a test can tile a picture with no
    /// GPU of a small limit.
    #[cfg(feature = "images")]
    pub fn limit_picture_textures(&mut self, side: Option<u32>) {
        self.pictures.set_largest(side);
    }

    /// What the picture textures did and hold, counted as the CPU path
    /// counts its copies: textures made and kept, pictures drawn from the
    /// scratch texture, evictions, and the bytes held.
    #[cfg(feature = "images")]
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn picture_counts(&self) -> crate::picture::PictureCounts {
        self.pictures.counts()
    }

    /// The notes for the log since the last call, which the head writes
    /// to its log: today only that glyphs were drawn blank past the glyph
    /// textures' ceiling, given at most once in `GPU_IDLE_FRAMES` frames.
    pub fn take_notes(&mut self) -> Vec<String> {
        let mut notes = core::mem::take(&mut self.notes);
        notes.extend(self.composition.take_notes());
        notes
    }

    /// Bytes the GPU glyph pools' and sprites' textures hold, while the
    /// pipeline holds glyphs, at most the bounds table's
    /// `GLYPH_TEXTURE_CEILING`.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn glyph_texture_bytes(&self) -> Option<u64> {
        self.composition.glyph_bytes()
    }

    /// Makes the next frame compose the whole upright frame and present the
    /// whole buffer.
    pub fn redraw_whole(&mut self) {
        self.composition.redraw_whole();
        self.present.forget();
    }

    /// The display's size.
    pub fn size(&self) -> Size {
        self.turn.display
    }

    /// How the display is turned.
    pub fn orientation(&self) -> Orientation {
        self.turn.orientation
    }

    /// Turns the display as `orientation` says (ADR-1303 D3, D9). The next
    /// frame composes the upright frame whole, since the grid's place in it
    /// moves, and presents the whole buffer turned. A turn compiles nothing
    /// and keeps the glyphs and the arrow. Only a quarter turn of a display
    /// that is not square makes the upright frame anew, its sides swapped,
    /// a batch of allocations checked before the old frame goes. A turn
    /// whose allocation or check fails leaves the pipeline as it was, the
    /// orientation and the frame's shape together, so a later turn to
    /// either orientation finds them in step. A turn that takes frees the
    /// history, and the next clock frame makes it again for the new tiles,
    /// empty, since the grid's place in the upright frame moved.
    ///
    /// References:
    /// - ADR-1305 D2: a turn frees the history and makes it again for the new tiles, empty.
    pub fn turn<G: Gl>(&mut self, gl: &mut G, orientation: Orientation) -> Result<(), Error> {
        let size = upright(orientation, self.turn.display);
        if orientation == self.turn.orientation && size == self.composition.size() {
            return Ok(());
        }
        let reshaped = if size == self.composition.size() {
            Ok(())
        } else {
            self.composition.reshape(gl, size)
        };
        // the orientation follows the frame's shape: a reshape that failed
        // before its new tiles stood left both as they were
        if self.composition.size() == size {
            self.turn.orientation = orientation;
            self.redraw_whole();
            #[cfg(feature = "filters")]
            return reshaped.and(self.free_history(gl));
        }
        reshaped
    }

    /// Starts a frame of the renderer `spec` names: its glyphs, made anew
    /// when the pipeline holds another renderer's, which composes the frame
    /// whole. Gives whether the composition draws the whole upright frame,
    /// so the renderer draws the whole picture, and the areas of the last
    /// frame's notices and focus mark that `overlays` no longer draws as
    /// they were, whose cells the renderer draws again. A start that fails
    /// leaves the pipeline with no glyphs, so the next start makes them and
    /// composes whole.
    pub(crate) fn begin<G: Gl>(
        &mut self,
        gl: &mut G,
        spec: &Spec<'_>,
        border: u32,
        overlays: &[Placed],
    ) -> Result<Begun, Error> {
        self.composition.glyphs(gl, spec)?;
        Ok(Begun {
            whole: self.composition.needs_whole(border),
            gone: self.composition.overlays_gone(overlays),
        })
    }

    /// Whether the upright frame can move the rows it already holds, which
    /// a frame's moves of rows then shift instead of composing them again:
    /// it lies in one tile.
    pub(crate) fn moves_rows(&self) -> bool {
        self.composition.moves_rows()
    }

    /// Readies the row slot for `slot`, the row slot's work of the frame
    /// about to begin, `None` while smooth scrolling is off for the
    /// display: a ring the composition must make anew composes the frame
    /// whole.
    #[cfg(feature = "smooth-scroll")]
    pub(crate) fn ready_slot(&mut self, slot: Option<&super::compose::Slot>) {
        self.composition.ready_slot(slot);
    }

    /// The areas of the upright frame where the last frame drew notices
    /// and the focus mark, which a move of rows carries with the rows.
    pub(crate) fn overlays_drawn(&self) -> Vec<Rect> {
        self.composition.overlays_drawn()
    }

    /// The glyphs [`Pipeline::begin`] made ready, for the renderer's back end.
    pub(crate) fn glyphs(&mut self) -> Result<&mut Glyphs, Error> {
        self.composition.held_glyphs()
    }

    /// Frees what the pipeline holds in GL.
    pub fn free<G: Gl>(mut self, gl: &mut G) -> Result<(), Error> {
        let pictures = self.pictures.release(gl);
        #[cfg(feature = "filters")]
        let pictures = pictures.and(self.free_history(gl));
        let program = gl.free_program(self.present.program);
        #[cfg(feature = "filters")]
        let program = program.and(self.passes.free(gl));
        let table = self.table.map_or(Ok(()), |(t, _)| gl.free_texture(t));
        self.composition
            .free(gl)
            .and(program)
            .and(pictures)
            .and(table)
    }

    /// What the color slot holds.
    pub fn color(&self) -> Color {
        self.color
    }

    /// What the spatial slot holds: the chain the pipeline was set up with,
    /// or no step once the vtlook's filters failed on this display.
    pub fn spatial(&self) -> &Spatial {
        &self.spatial
    }

    /// Whether the display draws on the frame clock while the head gives
    /// it ticks: the spatial slot's chain holds a filter that declares the
    /// time or its previous frame, or a shader in Ghostty's dialect whose
    /// linked program reads `iTime`, `iTimeDelta`, `iFrame` or
    /// `iTimeCursorChange`.
    ///
    /// References:
    /// - ADR-1304 D20, "what the linked program says the shader uses": the linked program, not a search of the code, puts a Ghostty shader's display on the clock.
    #[cfg(feature = "filters")]
    pub fn clocked(&self) -> bool {
        self.spatial.clocked() || self.passes.reads_time()
    }

    /// Each shader in Ghostty's dialect in the spatial slot's chain, by its
    /// filter's name, with the uniforms its linked program reads and the
    /// driver's log of its compile, from which the head writes the
    /// shader's translation report. Empty once the vtlook's filters failed
    /// on this display.
    ///
    /// References:
    /// - ADR-1304 D20, "the translation report": its lines come from the linked program's active uniforms and from the compiler's log.
    #[cfg(feature = "filters")]
    pub fn desktop_linked(&self) -> Vec<(&str, &super::Linked)> {
        match &self.spatial {
            Spatial::Chain(c) => self.passes.desktop(c),
            Spatial::None => Vec::new(),
        }
    }

    /// Each shader in Ghostty's dialect in the spatial slot's chain, by its
    /// filter's name, compiled once more in `gl`'s desktop context as text
    /// no shader cache holds, with the uniforms that program reads and the
    /// driver's log of its compile, which then always holds the compiler's
    /// warnings. The head asks for it when it writes the whole translation
    /// report. Each such program is freed at once, and the programs that
    /// draw, which the set-up compiled through the driver's cache, stay as
    /// they are. Empty once the vtlook's filters failed on this display; an
    /// error is the first compile's that fails.
    ///
    /// References:
    /// - ADR-1304 D20, "the translation report": each warning the compiler gives is a line, so the report's compile runs even when the driver's cache holds the shader.
    #[cfg(feature = "filters")]
    pub fn desktop_recompiled<G: Gl>(
        &self,
        gl: &mut G,
    ) -> Result<Vec<(&str, super::Linked)>, Error> {
        match &self.spatial {
            Spatial::Chain(c) => Passes::desktop_again(gl, c),
            Spatial::None => Ok(Vec::new()),
        }
    }

    /// The name of the shader in Ghostty's dialect whose compile the
    /// desktop context refused at the set-up, which dropped the vtlook's
    /// filters on this display. The note for the log then carries the
    /// driver's log, whose lines are the lines of the shader's own file.
    /// `None` when the set-up dropped the filters for another reason, or
    /// kept them.
    #[cfg(feature = "filters")]
    pub fn refused_ghostty(&self) -> Option<&str> {
        match &self.refusal {
            Some(Refusal::Ghostty(name)) => Some(name),
            _ => None,
        }
    }

    /// Whether the set-up dropped the vtlook's filters because the chain
    /// holds a shader in Ghostty's dialect, which reads the whole frame,
    /// and the upright frame needs more than one tile. The shader's file
    /// is not at fault, and the note for the log says that a tuned
    /// `.vtshader` with a smaller reach can run on this display.
    ///
    /// References:
    /// - ADR-1304 D20, "the reach on a tiled frame": such a display draws the built-in vtlook, and the log line names the shader and the tuned `.vtshader`.
    #[cfg(feature = "filters")]
    pub fn unspanned(&self) -> bool {
        self.refusal == Some(Refusal::Tiles)
    }

    /// Gives the pipeline the tick of the next frame while its display
    /// draws on the frame clock, or `None` once it stops. While the
    /// spatial slot holds a chain that reads the time or its previous
    /// frame and a tick is given, every frame presents the whole buffer
    /// and its shaders read the tick. Without a tick they read time 0 and
    /// frame 0, and present draws only what changed, as for a chain that
    /// reads neither. The frame after the clock stops presents whole once,
    /// since every pixel's time went back to 0. A chain the pipeline
    /// dropped for a refused compile reads no time, so a tick changes
    /// nothing for it.
    ///
    /// When the clock stops the history goes at once, and a filter that
    /// reads its previous frame reads its own input from then on. The first
    /// clock frame after the clock starts again makes a new history, empty.
    /// An error freeing the history is the driver's, as any free's.
    ///
    /// References:
    /// - ADR-1305 D5: the tick is vtium-render's, and the head sets it on the pipeline for each frame its display draws on the clock.
    /// - ADR-1305 D6: every present on the clock is whole, an idle screen's included, and composes only what changed.
    /// - ADR-1305 D4: under `look-clock=off` a shader reads time 0 and frame 0, `SPATIAL_PREV()` reads the shader's own input, and damage works as for a look that reads neither.
    /// - ADR-1305 D2 and D3: a display that stops drawing on the clock frees its history, and starts again with an empty one.
    #[cfg(feature = "filters")]
    pub fn set_tick<G: Gl>(&mut self, gl: &mut G, tick: Option<Tick>) -> Result<(), Error> {
        if self.tick.is_some() && tick.is_none() && self.spatial.clocked() {
            self.redraw_whole();
        }
        self.tick = tick;
        if tick.is_none() {
            return self.free_history(gl);
        }
        Ok(())
    }

    /// Readies the pipeline for the frame-rate floor's run: frees the
    /// history, so that a chain with a filter that reads its previous
    /// frame runs from an empty one, and gives the tick the display drew
    /// with, which [`Pipeline::end_run`] gives back.
    ///
    /// References:
    /// - ADR-1305 D4: the run starts a feedback look's history empty and draws its frames in sequence.
    #[cfg(feature = "filters")]
    pub(crate) fn start_run<G: Gl>(&mut self, gl: &mut G) -> Result<Option<Tick>, Error> {
        let tick = self.tick;
        self.free_history(gl).map(|()| tick)
    }

    /// Draws one frame of the frame-rate floor's run into `target`, a
    /// buffer of the display's size that no display shows, at `tick`, or
    /// at time 0 with no history under `None`. The frame composes no cell
    /// into the upright frame, which holds what the head shows, and runs
    /// every pass of the chain and present over the whole of it. A chain
    /// with a filter that reads its previous frame makes its history on the
    /// first frame at a tick, and each frame after reads what the frame
    /// before wrote.
    #[cfg(feature = "filters")]
    pub(crate) fn run_frame<G: Gl>(
        &mut self,
        gl: &mut G,
        target: &DrawTarget,
        tick: Option<Tick>,
    ) -> Result<(), Error> {
        self.tick = tick;
        let border = self.composition.border().unwrap_or(0);
        self.frame(gl, &Work::new(border, &[], &[]), target, 0)
            .map(drop)
    }

    /// Ends the frame-rate floor's run: gives back `tick`, the tick the
    /// display drew with, and keeps the history the run made only when
    /// `keep` says the display met its floor. The next frame composes and
    /// presents whole, since the run's frames drew into no buffer the
    /// display shows, and the composition forgot the notices it drew.
    ///
    /// References:
    /// - ADR-1305 D4: the run frees the history it made if the display misses its floor.
    #[cfg(feature = "filters")]
    pub(crate) fn end_run<G: Gl>(
        &mut self,
        gl: &mut G,
        tick: Option<Tick>,
        keep: bool,
    ) -> Result<(), Error> {
        self.tick = tick;
        self.redraw_whole();
        if keep { Ok(()) } else { self.free_history(gl) }
    }

    /// Whether every present draws the whole buffer: the spatial step reads
    /// other pixels than the one it writes, or it reads the time or its
    /// previous frame and the pipeline has a tick, so the display draws
    /// on the clock.
    ///
    /// References:
    /// - ADR-1303 D5: a step that reads other pixels or the time makes every present whole.
    /// - ADR-1305 D6: while the display draws on the clock every present is whole.
    pub fn presents_whole(&self) -> bool {
        self.on_clock() || self.spatial.presents_whole()
    }

    /// Whether the display draws on the frame clock: a tick is given and
    /// the spatial slot holds a chain that reads the time or its previous
    /// frame.
    fn on_clock(&self) -> bool {
        #[cfg(feature = "filters")]
        return self.tick.is_some() && self.clocked();
        #[cfg(not(feature = "filters"))]
        false
    }

    /// Puts `table`, a head's color table with the id its renderer gave
    /// it, in the color slot, or empties the slot with `None`. A table of
    /// the id the slot holds already changes nothing, so a renderer can
    /// hand its table over before every frame. Anything else uploads the
    /// table as a 3D texture, in a batch of its own that is checked at
    /// once, compiles present again when the step comes or goes, and makes
    /// the next frame compose and present whole.
    ///
    /// A failure that the look causes, an upload GL refuses or a present
    /// the driver will not compile with the step joined, drops the
    /// vtlook's filters, the spatial chain with the table, so the display
    /// draws the built-in vtlook, and gives a note for the log. Only GL
    /// running out of memory, a lost context and a present that does not
    /// compile even without the steps fail the call, as failures of the GPU
    /// path itself. The pipeline remembers the id of a table that failed
    /// and does not try that table again: the renderer hands its table
    /// over before every frame, and a driver that refused it once refuses
    /// it each time, so each attempt would cost an upload or a compile, a
    /// note and a whole present at every frame. Once the vtlook's filters
    /// failed with a spatial chain in force, no table goes in until the
    /// pipeline is set up again, which a head does when its vtlook changes.
    ///
    /// References:
    /// - ADR-1304 D2: the GPU path uploads the table as an RGBA16F 3D texture and presents whole after a change.
    /// - ADR-1304 D6: any layer that fails fails the whole stack, a filter's failure is never the GPU path's failure, the log line is written once and never once a frame, and vtium never retries a failed look within a run.
    #[cfg(feature = "filters")]
    pub fn set_color_table<G: Gl>(
        &mut self,
        gl: &mut G,
        table: Option<(u64, &crate::filter::Table)>,
    ) -> Result<(), Error> {
        if self.dropped {
            return Ok(());
        }
        let held = self.table.as_ref().and_then(|(_, id)| *id);
        if held == table.map(|(id, _)| id) && (table.is_some() || self.color == Color::None) {
            return Ok(());
        }
        let Some((id, table)) = table else {
            return self.empty_color(gl);
        };
        if self.failed == Some(id) {
            return Ok(());
        }
        let texels = match table.rgba16f() {
            Ok(t) => t,
            Err(e) => {
                return self.drop_look(gl, id, words::building_table(&e.to_string()));
            }
        };
        let texture = match upload(gl, &texels) {
            Ok(t) => t,
            Err(e) if serious(&e) => return Err(e),
            Err(e) => {
                return self.drop_look(gl, id, words::uploading_table(&e.to_string()));
            }
        };
        if self.color != Color::Table
            && let Err(e) = self.recompile(gl, Color::Table)
        {
            let _ = gl.free_texture(texture);
            if e.kind == ErrorKind::Compile {
                return self.drop_look(gl, id, words::compiling_color(&e.to_string()));
            }
            return Err(e);
        }
        if let Some((old, _)) = self.table.replace((texture, Some(id))) {
            gl.free_texture(old)?;
        }
        // every pixel changes: the history's rectangles say nothing now
        self.redraw_whole();
        Ok(())
    }

    /// Drops the vtlook's filters after the table of `id` failed for a
    /// reason the look caused: the color slot is emptied, a chain of
    /// spatial filters goes with it, and a note for the log says what
    /// failed. The pipeline remembers the id so that the table is not tried
    /// again. The head that logs the note names the display it is about.
    #[cfg(feature = "filters")]
    fn drop_look<G: Gl>(&mut self, gl: &mut G, id: u64, why: String) -> Result<(), Error> {
        self.failed = Some(id);
        self.notes.push(words::dropped(&why));
        if self.spatial != Spatial::None {
            self.spatial = Spatial::None;
            self.dropped = true;
            core::mem::take(&mut self.passes).free(gl)?;
            self.free_history(gl)?;
            self.recompile(gl, Color::None)?;
        }
        self.empty_color(gl)
    }

    /// Empties the color slot: present is compiled again without the color
    /// step, the table's texture is freed, and the next frame presents
    /// whole.
    #[cfg(feature = "filters")]
    fn empty_color<G: Gl>(&mut self, gl: &mut G) -> Result<(), Error> {
        if self.color != Color::None {
            self.recompile(gl, Color::None)?;
        }
        if let Some((old, _)) = self.table.take() {
            gl.free_texture(old)?;
        }
        self.redraw_whole();
        Ok(())
    }

    /// Compiles present again with `color` and the spatial slot's step,
    /// keeping what it knows of the buffers. A compile that fails changes
    /// nothing.
    #[cfg(feature = "filters")]
    fn recompile<G: Gl>(&mut self, gl: &mut G, color: Color) -> Result<(), Error> {
        let present = Present::new(gl, color, &self.spatial)?;
        let old = core::mem::replace(&mut self.present, present);
        self.present.history = old.history;
        self.color = color;
        gl.free_program(old.program)
    }
}

/// Why a pipeline's set-up dropped the vtlook's filters.
#[cfg(feature = "filters")]
#[derive(Debug, PartialEq, Eq)]
enum Refusal {
    /// The chain holds a shader in Ghostty's dialect, which reads the
    /// whole frame, and the upright frame needs more than one tile.
    Tiles,
    /// The desktop context refused to compile the shader in Ghostty's
    /// dialect of this name.
    Ghostty(String),
    /// The driver refused present or a pass of the pieces in vtium's own
    /// dialect, or the ledger found a piece's uniforms unlike its
    /// parameters.
    Own,
}

/// The name of the shader in Ghostty's dialect that the pass `pass` of
/// `spatial`'s chain draws, counted from 0 among the passes before
/// present's, or `None` when that pass holds pieces in vtium's own
/// dialect. Each such shader is a pass of its own, so the pass is the
/// shader that comes as many shaders in Ghostty's dialect into the chain
/// as passes of theirs come before it.
#[cfg(feature = "filters")]
fn desktop_piece(spatial: &Spatial, pass: usize) -> Option<String> {
    let Spatial::Chain(c) = spatial else {
        return None;
    };
    let before = c.before();
    before.get(pass)?.desktop()?;
    let earlier = before
        .get(..pass)?
        .iter()
        .filter(|p| p.desktop().is_some())
        .count();
    c.pieces()
        .iter()
        .filter(|p| p.desktop())
        .nth(earlier)
        .map(|p| p.name().to_owned())
}

/// The filters of `spatial`'s chain in vtium's own dialect by their places
/// in the chain, as the compiler's log numbers each such filter's lines:
/// `1 scanlines, 2 mask`. A shader in Ghostty's dialect is left out,
/// since the desktop context compiles it apart from the others.
#[cfg(feature = "filters")]
fn places(spatial: &Spatial) -> String {
    let Spatial::Chain(c) = spatial else {
        return String::new();
    };
    c.pieces()
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.desktop())
        .map(|(i, p)| format!("{} {}", i.saturating_add(1), p.name()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A driver's compile log on one line, for the log: each line break
/// written as `\n`, and cut at the bounds table's `COMPILE_LOG_MAX` bytes
/// with the cut marked.
///
/// References:
/// - ADR-1304 D6: a compile log in the log line, its line breaks written as `\n` and cut at 4 KiB.
#[cfg(feature = "filters")]
fn one_line(log: &str) -> String {
    let flat = log.trim_end().replace("\r\n", "\n").replace('\n', "\\n");
    if flat.len() <= COMPILE_LOG_MAX {
        return flat;
    }
    let mut cut = COMPILE_LOG_MAX;
    while !flat.is_char_boundary(cut) {
        cut = cut.saturating_sub(1);
    }
    format!("{}{}", flat.get(..cut).unwrap_or_default(), words::LOG_CUT)
}

/// Whether `e` is a failure of the GPU path itself, whatever the look: GL
/// out of memory, or a lost context. After either, nothing the context
/// holds can be trusted.
///
/// References:
/// - ADR-1303 D9: these two kinds are always the GPU path's failures, which it sorts.
#[cfg(feature = "filters")]
fn serious(e: &Error) -> bool {
    matches!(e.kind, ErrorKind::OutOfMemory | ErrorKind::ContextLost)
}

/// Uploads `texels`, a color table's RGBA16F texels, as a 3D texture, and
/// checks the upload's batch at once, so that an error GL raises is traced
/// to the table. A texture GL refused is freed.
#[cfg(feature = "filters")]
fn upload<G: Gl>(gl: &mut G, texels: &[u8]) -> Result<Texture, Error> {
    let side = u32::try_from(crate::filter::Table::side()).unwrap_or(u32::MAX);
    let texture = gl.create_volume(side, texels)?;
    if let Err(e) = gl.check(Batch::Uploads) {
        // the error that matters is the check's
        let _ = gl.free_texture(texture);
        return Err(e);
    }
    Ok(texture)
}

/// The identity table's texture, for a pipeline set up with the color
/// step and no table yet; `None` with no color step.
#[cfg_attr(
    not(feature = "filters"),
    expect(unused_variables, reason = "no color step")
)]
fn identity<G: Gl>(gl: &mut G, color: Color) -> Result<Option<Texture>, Error> {
    match color {
        Color::None => Ok(None),
        #[cfg(feature = "filters")]
        Color::Table => {
            let table = crate::filter::Table::build(&[])
                .map_err(|e| Error::new(ErrorKind::OutOfMemory, e.to_string()))?;
            let texels = table
                .rgba16f()
                .map_err(|e| Error::new(ErrorKind::OutOfMemory, e.to_string()))?;
            gl.create_volume(
                u32::try_from(crate::filter::Table::side()).unwrap_or(u32::MAX),
                &texels,
            )
            .map(Some)
        }
    }
}

#[cfg(all(test, feature = "filters"))]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    #[test]
    fn a_compile_log_is_one_line_cut_at_its_bound() {
        assert_eq!(
            one_line("0:3(5): error: `nowhere' undeclared\r\n0:3(5): error: type mismatch\n"),
            "0:3(5): error: `nowhere' undeclared\\n0:3(5): error: type mismatch"
        );
        // a log past the bound, with a character of two bytes across it
        let long = format!("{}é{}", "x".repeat(COMPILE_LOG_MAX - 1), "\ny".repeat(100));
        let cut = one_line(&long);
        assert!(cut.ends_with(words::LOG_CUT), "{cut}");
        assert_eq!(cut.len(), COMPILE_LOG_MAX - 1 + words::LOG_CUT.len());
        assert!(!cut.contains('\n'));
    }

    /// A chain of a shader in Ghostty's dialect, `bloom`, between two
    /// pieces of vtium's own, `scanlines` and `mask`: three passes, the
    /// last present's.
    fn mixed() -> Spatial {
        let own = |name| {
            let code = std::sync::Arc::from("vec4 apply(vec2 at) { return SPATIAL_IN(at); }\n");
            crate::gpu::Piece::new(name, code, 0, 1, Vec::new()).unwrap()
        };
        let code =
            std::sync::Arc::from("void mainImage(out vec4 c, in vec2 p) { c = vec4(1.0); }\n");
        Spatial::Chain(
            Chain::new(vec![
                own("scanlines"),
                crate::gpu::Piece::ghostty("bloom", code).unwrap(),
                own("mask"),
            ])
            .unwrap(),
        )
    }

    /// The pipeline `gl` sets up for a display of 64 by 32 pixels with
    /// `spatial`, with its notes.
    fn set_up(gl: &mut crate::gpu::StandIn, spatial: Spatial) -> (Pipeline, Vec<String>) {
        let config = Config {
            spatial,
            ..Config::default()
        };
        let mut p = Pipeline::new(gl, Size::new(64, 32), config).unwrap();
        let notes = p.take_notes();
        (p, notes)
    }

    // The set-up says why it dropped the vtlook's filters, so that the
    // head words its warning for the cause. The stand-in has no desktop
    // context, so it refuses the shader in Ghostty's dialect: the pipeline
    // names that shader, and its note says that the log's lines are the
    // lines of the shader's own file, not places in the chain.
    #[test]
    fn a_refused_ghostty_shader_is_named_and_its_log_is_the_file_s_lines() {
        let mut gl = crate::gpu::StandIn::new();
        let (p, notes) = set_up(&mut gl, mixed());
        assert_eq!(p.spatial(), &Spatial::None);
        assert_eq!((p.refused_ghostty(), p.unspanned()), (Some("bloom"), false));
        let log = one_line(crate::gpu::words::NO_DESKTOP_GL);
        assert_eq!(
            notes,
            [words::dropped(&words::compiling_ghostty("bloom", &log))]
        );
        p.free(&mut gl).unwrap();
    }

    // A frame of several tiles drops a chain with a shader in Ghostty's
    // dialect before any compile, and the pipeline says so: no shader was
    // refused.
    #[test]
    fn a_frame_of_several_tiles_is_its_own_cause() {
        let mut gl = crate::gpu::StandIn::with_limits(super::super::Limits {
            texture: 48,
            ..crate::gpu::StandIn::LIMITS
        });
        let (p, notes) = set_up(&mut gl, mixed());
        assert_eq!(p.spatial(), &Spatial::None);
        assert_eq!((p.refused_ghostty(), p.unspanned()), (None, true));
        assert_eq!(
            notes,
            [words::dropped(&words::desktop_tiles(Size::new(64, 32)))]
        );
        p.free(&mut gl).unwrap();
    }

    // A pass of pieces in vtium's own dialect that the driver refuses is
    // neither cause: the note numbers the pieces in vtium's own dialect by
    // their places in the chain, which the compiler's log numbers them
    // with, and leaves out the shader in Ghostty's dialect, which the
    // desktop context compiles apart.
    #[test]
    fn a_refused_piece_of_vtium_s_own_dialect_names_its_places() {
        let programs = {
            let mut gl = crate::gpu::StandIn::new();
            let p = Pipeline::new(&mut gl, Size::new(64, 32), Config::default()).unwrap();
            p.free(&mut gl).unwrap();
            gl.calls()
                .iter()
                .filter(|c| matches!(c, crate::gpu::Call::Compile(_)))
                .count()
                .saturating_sub(1)
        };
        let mut gl = crate::gpu::StandIn::new();
        gl.fail_after(crate::gpu::Op::Compile, programs, ErrorKind::Compile);
        let (p, notes) = set_up(&mut gl, mixed());
        assert_eq!(p.spatial(), &Spatial::None);
        assert_eq!((p.refused_ghostty(), p.unspanned()), (None, false));
        let start = words::dropped(&words::compiling_spatial("1 scanlines, 3 mask", ""));
        assert!(
            matches!(notes.as_slice(), [note] if note.starts_with(&start)),
            "{notes:?}"
        );
        p.free(&mut gl).unwrap();
    }
}
