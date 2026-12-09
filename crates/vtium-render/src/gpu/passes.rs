//! The passes a chain of spatial filters draws before present, and the
//! intermediate frames they draw into.
//!
//! A chain of one pass runs inside present and needs nothing here. A chain
//! of more passes draws each pass but the last into an intermediate frame,
//! which the next pass reads: one frame for two passes, and two for
//! longer chains, which their passes write in turn. An intermediate frame
//! is RGBA8, the upright frame's own format, so a pass reads its input as
//! the first pass reads the upright frame, and the GPU's linear filter can
//! blend it. It is tiled as the upright frame is, with the same tiles and
//! overlaps, and each pass draws a tile from the same tile of its input.
//! A pass's output is right only farther than its reach from a tile's
//! inner edge, and the next pass reads up to its own reach into that
//! border, so the overlap of twice the chain's reach, its passes' reaches
//! together, covers every pass.
//!
//! Each pass draws the whole of a tile at every present that draws in that
//! tile, and keeps nothing from one present to the next. The frames exist
//! only while a chain of several passes is in force, and a release gives
//! them back with the upright frame.
//!
//! The pass that ends at a filter reading its previous frame is the one
//! exception. While the display holds a history, that pass reads the
//! tile's history the frame before wrote and draws into the tile's other
//! history texture, which the next pass reads in place of an intermediate
//! frame, so the pass needs no intermediate frame of its own. It draws the
//! whole tile, the overlap included: the passes after it read into the
//! overlap, and the filter reads its history only at the pixel it writes,
//! so a tile's history is wrong only in the outer band of its overlap,
//! which no pixel the tile owns reads, now or in a later frame. Without a
//! history the pass draws into an intermediate frame as any other does,
//! and is told that the history is empty.
//!
//! A pass of a shader in Ghostty's dialect is the desktop context's draw.
//! It reads its input as the other passes do, from the same tile, and
//! draws into an intermediate frame, which the next pass reads; only an
//! upright frame of one tile runs such a pass. Before each draw it gets
//! the values of Ghostty's names that vtium supports, and the program
//! sets those it reads.
//!
//! References:
//! - ADR-1304 D20, "the names": the values vtium gives Ghostty's names, and `iFocus` always 1.
//! - ADR-1304 D3: a pass for each filter that reads others, RGBA8 intermediate frames tiled as the upright frame, one or two of them, and the overlap at twice the chain's reach.
//! - ADR-1304 D18: a pass whose first piece reads smoothly samples its input with GL_LINEAR.
//! - ADR-1305 D2: a draw for each tile before present writes the history, the filters after the feedback shader read it, and the overlap of twice the reach serves it unchanged.

use super::compose::{CELL_VERT, TARGET_SIZE};
use super::gl::{
    Blend, DesktopDraw, DesktopProgram, Draw, DrawTarget, Error, ErrorKind, Filter, Gl, Input,
    InputKind, Linked, Program, Quad, Size, Source, Texture, Value,
};
use super::spatial::{Chain, Pass};
use super::tick::Tick;
use super::tile::Tile;
use super::turn::Turn;
use crate::bounds::SPATIAL_FRAMES;
use crate::gpu::words;
use crate::target::Rect;

/// The prelude every pass joins after its head, before its pieces.
pub(super) const SPATIAL_PRELUDE: &str = include_str!("glsl/spatial_prelude.frag");
const PASS_HEAD: &str = include_str!("glsl/spatial_pass_head.frag");
const PASS_MAIN: &str = include_str!("glsl/spatial_pass_main.frag");
/// The vertex shader of a pass in the desktop context.
const DESKTOP_VERT: &str = include_str!("glsl/desktop.vert");

/// A comment for the end of a shader's code that no earlier compile's text
/// held, on a line of its own: a number from a hasher whose keys are
/// random, which differs at each call and from one run to the next. A
/// driver's cache of compiled shaders, keyed by the text, then never holds
/// the text, so the driver compiles it.
fn unseen() -> String {
    use std::hash::BuildHasher;
    let random = std::hash::RandomState::new().hash_one(0_u8);
    format!("\n// vtium {random:016x}\n") // not on screen: a comment only the driver reads
}

/// The sampler through which a shader in Ghostty's dialect reads its input.
const CHANNEL: &str = "iChannel0";

/// The names of Ghostty's that read the time: a shader whose linked program
/// reads one of them draws on the frame clock.
///
/// References:
/// - ADR-1304 D20, "what the linked program says the shader uses": `iTime`, `iTimeDelta`, `iFrame` and `iTimeCursorChange` put the display on the clock.
const GHOSTTY_TIME: [&str; 4] = ["iTime", "iTimeDelta", "iFrame", "iTimeCursorChange"];

/// The values of Ghostty's names that vtium gives a pass of a frame of
/// `size` at `tick`. `iFrame` keeps the frame count's bits, so it turns
/// negative after 2^31 frames. Every other name keeps the 0 that linking
/// gives it.
///
/// References:
/// - ADR-1304 D20, "the names": `iResolution`, `iTime`, `iTimeDelta`, `iFrame`, and `iFocus` always 1 since a console draws only while its VT is shown.
fn ghostty_values(size: Size, tick: Tick) -> [(&'static str, Value<'static>); 5] {
    [
        (
            "iResolution",
            Value::Vec3([size.width as f32, size.height as f32, 1.0]),
        ),
        ("iTime", Value::Float(tick.time())),
        ("iTimeDelta", Value::Float(tick.delta())),
        (
            "iFrame",
            Value::Int(i32::from_ne_bytes(tick.frame().to_ne_bytes())),
        ),
        ("iFocus", Value::Int(1)),
    ]
}

/// A pass's program: the ES context's, compiled from the chain's GLSL, or
/// the desktop context's, with the uniforms its linked program reads and
/// the driver's log of its compile.
#[derive(Debug)]
enum Step {
    Own(Program),
    Desktop(DesktopProgram, Linked),
}

impl Step {
    fn free<G: Gl>(self, gl: &mut G) -> Result<(), Error> {
        match self {
            Step::Own(p) => gl.free_program(p),
            Step::Desktop(p, _) => gl.free_desktop_program(p),
        }
    }
}

/// A pass's own input: the place of the tile a draw reads, and the
/// upright frame's size.
pub(super) const SPATIAL_TILE: Input = Input {
    name: "spatial_tile",
    kind: InputKind::IVec4,
};

/// The input a pass reads, present's and every earlier pass's alike.
const FRAME: Input = Input {
    name: "frame",
    kind: InputKind::Texture,
};

/// The filter a pass samples its input with: the GPU's linear blend when
/// its first piece reads through `SPATIAL_SMOOTH`, and none otherwise.
/// `SPATIAL_IN` reads through `texelFetch`, which no filter touches.
pub(super) fn filter(pass: &Pass) -> Filter {
    if pass.smooth() {
        Filter::Linear
    } else {
        Filter::Nearest
    }
}

/// The value of `spatial_tile` for a draw from `tile` of an upright frame
/// of `size`.
pub(super) fn tile_place(tile: &Tile, size: Size) -> Value<'static> {
    let i = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
    Value::IVec4([
        i(tile.held.x),
        i(tile.held.y),
        i(size.width),
        i(size.height),
    ])
}

/// The passes of a chain before present's: a program for each, and the
/// intermediate frames of each tile.
#[derive(Debug, Default)]
pub(crate) struct Passes {
    programs: Vec<Step>,
    /// Whether one of the passes ends at a piece that reads its previous
    /// frame, which draws into the history while the display holds one.
    feedback: bool,
    /// For each tile of the upright frame, in its order, the part of the
    /// frame the tile holds and the intermediate frames drawn for it.
    frames: Vec<(Rect, Vec<DrawTarget>)>,
}

/// One tile's history for a pass that ends at a piece reading its previous
/// frame: the texture the frame before wrote, the target this frame
/// writes, and whether the history is empty.
pub(crate) type Past<'a> = (&'a Texture, &'a DrawTarget, bool);

impl Passes {
    /// Compiles a program for each pass of `chain` before present's: in
    /// the desktop context for a pass in Ghostty's dialect, and in the ES
    /// context for every other. A compile that fails frees the programs
    /// compiled before it, and its error comes with the failed pass's place
    /// among the passes before present's, counted from 0, so that the
    /// pipeline can say which filter the driver refused.
    pub(crate) fn compile<G: Gl>(gl: &mut G, chain: &Chain) -> Result<Passes, (usize, Error)> {
        let mut programs = Vec::with_capacity(chain.before().len());
        for (i, pass) in chain.before().iter().enumerate() {
            let compiled = match pass.desktop() {
                Some(code) => gl
                    .desktop_compile(DESKTOP_VERT, code)
                    .map(|(p, linked)| Step::Desktop(p, linked)),
                None => {
                    let fragment = [PASS_HEAD, SPATIAL_PRELUDE, pass.glsl(), PASS_MAIN];
                    let inputs: Vec<Input<'_>> = [TARGET_SIZE, FRAME, SPATIAL_TILE]
                        .into_iter()
                        .chain(pass.inputs())
                        .collect();
                    gl.compile(&Source {
                        vertex: &[CELL_VERT],
                        fragment: &fragment,
                        inputs: &inputs,
                    })
                    .map(Step::Own)
                }
            };
            match compiled {
                Ok(p) => programs.push(p),
                Err(e) => {
                    // the error that matters is the compile's
                    for p in programs {
                        let _ = p.free(gl);
                    }
                    return Err((i, e));
                }
            }
        }
        Ok(Passes {
            programs,
            feedback: chain.before().iter().any(Pass::feedback),
            frames: Vec::new(),
        })
    }

    /// Each pass in Ghostty's dialect, by its piece's name in `chain`, with
    /// the uniforms its linked program reads and the driver's log of its
    /// compile: what the translation report lists.
    pub(crate) fn desktop<'a>(&'a self, chain: &'a Chain) -> Vec<(&'a str, &'a Linked)> {
        let names = chain
            .pieces()
            .iter()
            .filter(|p| p.desktop())
            .map(|p| p.name());
        let actives = self.programs.iter().filter_map(|s| match s {
            Step::Desktop(_, linked) => Some(linked),
            Step::Own(_) => None,
        });
        names.zip(actives).collect()
    }

    /// Each pass in Ghostty's dialect of `chain`, by its piece's name,
    /// compiled once more in the desktop context, with what that compile
    /// gives: the uniforms the linked program reads and the driver's log,
    /// which holds the compiler's warnings. A driver that keeps a cache of
    /// compiled shaders on disk, as Mesa does, skips the compile of a text
    /// its cache already holds and then gives an empty log, so this compile
    /// ends the pass's code in a comment no cache has seen, and the driver
    /// compiles the code and words its warnings. Each program this makes is
    /// freed at once: the passes' own programs, which [`Passes::compile`]
    /// compiled from the code alone and so through the cache, go on
    /// drawing. The first compile that fails ends the work with its error.
    ///
    /// References:
    /// - ADR-1304 D20, "the translation report": each warning the compiler gives is a line, so the report asks the driver to compile the shader even when its cache holds it.
    pub(crate) fn desktop_again<'a, G: Gl>(
        gl: &mut G,
        chain: &'a Chain,
    ) -> Result<Vec<(&'a str, Linked)>, Error> {
        let names = chain
            .pieces()
            .iter()
            .filter(|p| p.desktop())
            .map(|p| p.name());
        let codes = chain.before().iter().filter_map(Pass::desktop);
        names
            .zip(codes)
            .map(|(name, code)| {
                let text = format!("{code}{}", unseen());
                let (program, linked) = gl.desktop_compile(DESKTOP_VERT, &text)?;
                gl.free_desktop_program(program)?;
                Ok((name, linked))
            })
            .collect()
    }

    /// Whether a pass in Ghostty's dialect reads the time, as its linked
    /// program lists it, so that its display draws on the frame clock. A
    /// name in a branch the preprocessor removes is not read.
    pub(crate) fn reads_time(&self) -> bool {
        self.programs.iter().any(|s| match s {
            Step::Desktop(_, linked) => linked
                .actives
                .iter()
                .any(|a| GHOSTTY_TIME.contains(&a.name.as_str())),
            Step::Own(_) => false,
        })
    }

    /// How many intermediate frames each tile holds: one for each pass
    /// before present's that draws into one, and at most the bounds table's
    /// `SPATIAL_FRAMES`, which longer chains write in turn. While the
    /// display holds a history, `history`, the pass that ends at a piece
    /// reading its previous frame draws into the history instead.
    fn count(&self, history: bool) -> usize {
        let into_history = usize::from(history && self.feedback);
        self.programs
            .len()
            .saturating_sub(into_history)
            .min(SPATIAL_FRAMES)
    }

    /// Makes the intermediate frames for the upright frame's tiles, which
    /// hold the parts `held` of it, unless the frames already stand for
    /// those tiles, as many as the passes need with or without a history,
    /// `history`. Frames for other tiles, after a turn that reshaped the
    /// upright frame, or of another count, after the history came or went,
    /// are freed first. Gives how many frames it made, each a call of the
    /// frame's batch of uploads; a call that fails frees what it made.
    pub(crate) fn ready<G: Gl>(
        &mut self,
        gl: &mut G,
        held: &[Rect],
        history: bool,
    ) -> Result<usize, Error> {
        let count = self.count(history);
        let wanted = if count == 0 { &[][..] } else { held };
        if self
            .frames
            .iter()
            .map(|(r, f)| (*r, f.len()))
            .eq(wanted.iter().map(|&r| (r, count)))
        {
            return Ok(0);
        }
        self.release(gl)?;
        if count == 0 {
            return Ok(0);
        }
        let mut made: Vec<(Rect, Vec<DrawTarget>)> = Vec::with_capacity(held.len());
        for &r in held {
            let mut frames = Vec::with_capacity(count);
            for _ in 0..count {
                match gl.create_frame(Size::new(r.width, r.height)) {
                    Ok(t) => frames.push(t),
                    Err(e) => {
                        // the error that matters is the allocation's
                        for t in made.into_iter().flat_map(|(_, f)| f).chain(frames) {
                            let _ = gl.free_target(t);
                        }
                        return Err(e);
                    }
                }
            }
            made.push((r, frames));
        }
        self.frames = made;
        Ok(held.len().saturating_mul(count))
    }

    /// Gives back the intermediate frames, keeping the programs: a head
    /// whose VT is released gives back the upright frame too, and the next
    /// frame makes them again.
    pub(crate) fn release<G: Gl>(&mut self, gl: &mut G) -> Result<(), Error> {
        let mut out = Ok(());
        for t in self.frames.drain(..).flat_map(|(_, f)| f) {
            out = out.and(gl.free_target(t));
        }
        out
    }

    /// Frees what it holds in GL.
    pub(crate) fn free<G: Gl>(mut self, gl: &mut G) -> Result<(), Error> {
        let mut out = self.release(gl);
        for p in self.programs {
            out = out.and(p.free(gl));
        }
        out
    }

    /// Draws `chain`'s passes before present's for the `k`-th tile of the
    /// upright frame, `tile`, whose texture is `upright`: the first pass
    /// reads that texture, and each later pass the texture the one before
    /// drew, in the same tile. Gives the texture present reads: the last
    /// texture drawn, or the upright frame's with no pass before present's.
    /// Each pass draws the whole tile, its quad carrying the display's turn
    /// for the prelude, and a pass whose pieces read the time gets `tick`.
    /// The pass that ends at a piece reading its previous frame reads the
    /// tile's history, `past`, and draws into it; without a history it
    /// draws into an intermediate frame and is told the history is empty.
    #[expect(
        clippy::too_many_arguments,
        reason = "the chain, the tile and its texture and history, the frame's size, the turn and the tick"
    )]
    pub(crate) fn draw<'a, G: Gl>(
        &'a self,
        gl: &mut G,
        chain: &Chain,
        k: usize,
        tile: &Tile,
        upright: &'a Texture,
        past: Option<Past<'a>>,
        size: Size,
        turn: Turn,
        tick: Tick,
    ) -> Result<&'a Texture, Error> {
        let mut input = upright;
        if self.programs.is_empty() {
            return Ok(input);
        }
        let frames = self
            .frames
            .get(k)
            .filter(|(r, _)| *r == tile.held)
            .map_or(&[][..], |(_, f)| f.as_slice());
        let (w, h) = (tile.held.width, tile.held.height);
        let i = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
        let quad = Quad {
            dst: [0, 0, i(w), i(h)],
            src: [0, 0, w, h],
            params: [turn.code(), 0, 0, 0],
        };
        // the passes that draw into an intermediate frame write the frames
        // in turn
        let mut drawn = 0usize;
        for (program, pass) in self.programs.iter().zip(chain.before()) {
            let (target, history) = match past.filter(|_| pass.feedback()) {
                Some((read, write, empty)) => (write, Some((read, empty))),
                None => {
                    let target = drawn
                        .checked_rem(frames.len())
                        .and_then(|n| frames.get(n))
                        .ok_or_else(|| Error::new(ErrorKind::Misuse, words::PASS_NO_FRAME_DRAW))?;
                    drawn = drawn.saturating_add(1);
                    // without a history the pass reads its own input there
                    (target, pass.feedback().then_some((input, true)))
                }
            };
            let program = match program {
                Step::Own(p) => p,
                Step::Desktop(p, _) => {
                    gl.desktop_draw(&DesktopDraw {
                        target,
                        program: p,
                        input: (CHANNEL, input, Filter::Linear),
                        values: &ghostty_values(Size::new(w, h), tick),
                    })?;
                    input = target.texture().ok_or_else(|| {
                        Error::new(ErrorKind::Misuse, words::PASS_FRAME_NO_TEXTURE)
                    })?;
                    continue;
                }
            };
            let mut inputs: Vec<(&str, Value<'_>)> = vec![
                ("target_size", Value::Vec2([w as f32, h as f32])),
                ("frame", Value::Texture(input, filter(pass))),
                ("spatial_tile", tile_place(tile, size)),
            ];
            // each value's own lifetime shortens to the texture's here
            for (name, value) in pass.values(tick) {
                inputs.push((name, value));
            }
            if let Some((read, empty)) = history {
                inputs.push(("vtHistory", Value::Texture(read, Filter::Nearest)));
                inputs.push(("vtHistoryEmpty", Value::Bool(empty)));
            }
            gl.draw(&Draw {
                target,
                program,
                inputs: &inputs,
                quads: &[quad],
                blend: Blend::Replace,
                scissor: None,
            })?;
            input = target
                .texture()
                .ok_or_else(|| Error::new(ErrorKind::Misuse, words::PASS_FRAME_NO_TEXTURE))?;
        }
        Ok(input)
    }
}
