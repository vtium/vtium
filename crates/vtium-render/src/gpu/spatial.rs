//! A vtlook's spatial filters on the GPU path: each filter's GLSL piece
//! with the parameters the vtlook sets, joined in the vtlook's order into
//! a [`Chain`] of passes, which runs before the display's turn and the
//! color step.
//!
//! A piece is the code of the filter's shader file. It defines
//! `vec4 apply(vec2 at)`, which gives the color of the pixel whose center
//! is `at`, and reads its input through `SPATIAL_IN(place)`, and, as the
//! first piece of its pass, through `SPATIAL_SMOOTH(place)`. Before each
//! piece the chain writes a few lines of its own that define what the
//! piece names: its parameters by their bare names, `apply`, and the
//! reads. After the piece it takes them back, so two pieces never meet
//! each other's names and an author writes `strength`, not
//! `mask_strength`.
//!
//! A filter that reads pixels other than its own begins a pass of its own,
//! but the first such filter of the chain, and so does a filter that reads
//! through `SPATIAL_SMOOTH`, but the chain's first. A filter that reads
//! only its own pixel joins the pass before it. Each pass but the last
//! draws into an intermediate frame, and the last is present's own. So
//! scanlines then sharpen is one pass, and crt then bloom is two.
//!
//! A filter whose shader declares that it reads its previous frame ends
//! its pass, so nothing in its pass runs it at another pixel, and the
//! filter after it begins the next. That pass draws into the display's
//! history while the display draws on the frame clock, and into an
//! intermediate frame otherwise. Such a filter last in the chain leaves
//! present a pass with no piece, which reads the history as it is. Before
//! that filter alone the chain defines `SPATIAL_PREV()`, the filter's own
//! output from the previous frame at the pixel it writes, or its own input
//! there while the history is empty. The macro takes no place, so no
//! filter reads the history at another pixel.
//!
//! Within a pass, the first piece's `SPATIAL_IN` reads the pass's input:
//! the upright frame for the first pass, and the frame the pass before
//! drew for each later one. Each later piece's `SPATIAL_IN` runs the piece
//! before it at the place asked for, so the pass is one function of its
//! input. Each `SPATIAL_IN` clamps the place it is asked for to within the
//! piece's reach of the pixel the piece writes, so no piece reads further
//! than it declares, whatever its code does. A piece that reaches further
//! draws a wrong effect, the same in every tile, and never a seam.
//! `SPATIAL_SMOOTH` is the GPU's linear blend of the pass's input, with its
//! place clamped to the reach less half a pixel, so the blend's pixels
//! stay within the reach too.
//!
//! Each parameter reaches its piece as a uniform named `<filter>_<param>`,
//! with `-` written `_`, of its kind's GLSL type, which the bare name
//! reads: a number as a `float`, an integer and a choice's place in its
//! list as an `int`, on/off as a `bool`, a color as a `vec3` from 0 to 1.
//!
//! A piece whose shader declares that it reads the time gets `vtTime`,
//! `vtTimeDelta` and `vtFrame`, defined before it from two uniforms of the
//! pass's own and undefined after it, as its parameters are. A pass
//! declares those uniforms only when one of its pieces reads the time, so
//! a chain that reads no time compiles as it did before the frame clock,
//! and a piece that uses the names without declaring the time does not
//! compile, whatever the other pieces of its pass declare. A piece whose
//! shader declares that it reads its previous frame is marked too, and a
//! chain with a piece of either kind is [`Chain::clocked`]: a display that
//! draws it draws on the frame clock.
//!
//! References:
//! - ADR-1305 D1: the time, the frame count and the delta a shader that declares the time reads.
//! - ADR-1305 D2: a shader declares that it reads the time or its previous frame, the names exist only for a shader that declares them, and either declaration puts its display on the clock; `SPATIAL_PREV()` reads only the pixel being written, one frame back, and an empty history reads as the shader's own input.
//! - ADR-1304 D1: a parameter reaches its piece as the uniform `<filter>_<param>`, of its kind's type, which the ledger checks.
//! - ADR-1304 D3: the chain, its passes, `SPATIAL_IN`, its clamp, the reach and reads of a chain, and the caps.
//! - ADR-1304 D15: `apply` and each parameter defined before a piece and undefined after it.
//! - ADR-1304 D18: `SPATIAL_SMOOTH` and its clamp.

use std::fmt::Write as _;
use std::sync::Arc;

use super::gl::{Input, InputKind, Value};
use super::ledger::without_comments;
use super::tick::Tick;
use super::words;
use crate::bounds::{SPATIAL_REACH_MAX, SPATIAL_READS_MAX};

/// The time's part of the prelude: the uniforms that carry a tick, which
/// a pass declares only when one of its pieces reads the time.
const SPATIAL_TIME: &str = include_str!("glsl/spatial_time.frag");

/// The inputs that carry a tick to a pass whose pieces read the time: the
/// time and the delta, and the frame count.
const TIME_INPUTS: [Input<'static>; 2] = [
    Input {
        name: "vtClockTime",
        kind: InputKind::Vec2,
    },
    Input {
        name: "vtClockFrame",
        kind: InputKind::UVec4,
    },
];

/// The previous frame's part of the prelude: the history a pass that ends
/// at a feedback piece reads, and whether it is empty.
const SPATIAL_FEEDBACK: &str = include_str!("glsl/spatial_feedback.frag");

/// The inputs of a pass that ends at a feedback piece: the history's
/// texture it reads, and whether the history is empty.
const HISTORY_INPUTS: [Input<'static>; 2] = [
    Input {
        name: "vtHistory",
        kind: InputKind::Texture,
    },
    Input {
        name: "vtHistoryEmpty",
        kind: InputKind::Bool,
    },
];

/// The values of [`TIME_INPUTS`] for a draw at `tick`.
fn time_values(tick: Tick) -> [(&'static str, Value<'static>); 2] {
    [
        ("vtClockTime", Value::Vec2([tick.time(), tick.delta()])),
        ("vtClockFrame", Value::UVec4([tick.frame(), 0, 0, 0])),
    ]
}

/// A parameter's value, as a vtlook sets it, of one of the kinds a
/// spatial filter's parameter takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Param {
    /// A number, read as a `float`.
    Number(f32),
    /// A whole number, read as an `int`.
    Integer(i32),
    /// A color, red, green and blue from 0 to 255, read as a `vec3` with
    /// each channel divided by 255.
    Color([u8; 3]),
    /// A choice, by its word's place in the declared list, read as an
    /// `int`.
    Choice(u32),
    /// On or off, read as a `bool`.
    Switch(bool),
}

impl Param {
    /// The kind of uniform that carries it.
    fn kind(self) -> InputKind {
        match self {
            Param::Number(_) => InputKind::Float,
            Param::Integer(_) | Param::Choice(_) => InputKind::Int,
            Param::Switch(_) => InputKind::Bool,
            Param::Color(_) => InputKind::Vec3,
        }
    }

    /// The uniform's GLSL type.
    fn glsl(self) -> &'static str {
        match self {
            Param::Number(_) => "float",
            Param::Integer(_) | Param::Choice(_) => "int",
            Param::Switch(_) => "bool",
            Param::Color(_) => "vec3",
        }
    }

    /// The value the uniform takes.
    fn value(self) -> Value<'static> {
        match self {
            Param::Number(v) => Value::Float(v),
            Param::Integer(v) => Value::Int(v),
            Param::Choice(v) => Value::Int(i32::try_from(v).unwrap_or(i32::MAX)),
            Param::Switch(v) => Value::Bool(v),
            Param::Color(c) => Value::Vec3(c.map(|v| f32::from(v) / 255.0)),
        }
    }
}

/// Why a piece or a chain is refused. Its text says what is wrong, in the
/// words of the vtlook's error report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

/// Whether `name` makes a name in GLSL once each `-` is written `_`:
/// lowercase letters and digits, starting with a letter, words joined by
/// single dashes, and not starting `gl-`, since GLSL keeps names that
/// start `gl_` and that hold `__` for itself.
fn makes_a_name(name: &str) -> bool {
    let starts = name.chars().next().is_some_and(|c| c.is_ascii_lowercase());
    let words = name.split('-').all(|w| {
        !w.is_empty()
            && w.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    });
    starts && words && !name.starts_with("gl-")
}

/// The GLSL name a filter or a parameter takes: `-` written `_`.
fn glsl_name(name: &str) -> String {
    name.replace('-', "_")
}

/// Whether `code` reads through `SPATIAL_SMOOTH`: the name as a word of
/// its own, outside the comments.
fn smooths(code: &str) -> bool {
    const NAME: &str = "SPATIAL_SMOOTH";
    let text = without_comments(code);
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(NAME).any(|(at, _)| {
        let before = text.get(..at).and_then(|b| b.chars().next_back());
        let after = text
            .get(at.saturating_add(NAME.len())..)
            .and_then(|a| a.chars().next());
        !before.is_some_and(word) && !after.is_some_and(word)
    })
}

/// One spatial filter: its piece of GLSL, its reach and reads at one
/// display's size, and the values the vtlook sets for its parameters.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    name: String,
    code: Arc<str>,
    reach: u32,
    reads: u32,
    /// Whether its code reads through `SPATIAL_SMOOTH`.
    smooth: bool,
    /// Whether its shader declares that it reads the time.
    time: bool,
    /// Whether its shader declares that it reads its previous frame.
    feedback: bool,
    /// Whether it is a shader in Ghostty's dialect, whose code is a whole
    /// fragment shader that the desktop context compiles.
    desktop: bool,
    params: Vec<(String, Param)>,
}

impl Piece {
    /// The filter `name`, whose shader file holds `code`, which reaches
    /// `reach` pixels from the pixel it writes and reads `reads` pixels for
    /// each, with `params` set. The reach is the header's expression worked
    /// out for the display the chain draws on. A name of the filter or a
    /// parameter that makes no name in GLSL, a parameter set twice and no
    /// reads are refused.
    pub fn new(
        name: &str,
        code: Arc<str>,
        reach: u32,
        reads: u32,
        params: Vec<(String, Param)>,
    ) -> Result<Piece, Refused> {
        if !makes_a_name(name) {
            return Err(Refused(words::bad_name(name)));
        }
        for (i, (p, _)) in params.iter().enumerate() {
            if !makes_a_name(p) {
                return Err(Refused(words::bad_name(p)));
            }
            if params
                .get(..i)
                .is_some_and(|b| b.iter().any(|(q, _)| q == p))
            {
                return Err(Refused(words::param_twice(name, p)));
            }
        }
        if reads == 0 {
            return Err(Refused(words::no_reads(name)));
        }
        Ok(Piece {
            name: name.to_owned(),
            smooth: smooths(&code),
            code,
            reach,
            reads,
            time: false,
            feedback: false,
            desktop: false,
            params,
        })
    }

    /// The shader `name` in Ghostty's dialect, `code` its translation: a
    /// whole fragment shader of desktop GLSL, which the desktop context
    /// compiles and draws as a pass of its own. Its `#version` line is
    /// the one the desktop context's version calls for, which
    /// [`Gl::desktop_version`](super::Gl::desktop_version) gives.
    ///
    /// The pass keeps Ghostty's contract, so the translation adds nothing
    /// to the author's code: `iChannel0` holds the pass's input with its
    /// bottom row first and reads it as linear light, through a linear
    /// filter that reads no mipmap, and `gl_FragCoord` counts from the
    /// bottom left, one fragment a pixel. The pass turns its output upright
    /// before the next pass reads it. The pass draws into an RGBA8 texture
    /// and stores what the program writes as it is, so the translation's
    /// `main()` must encode the shader's linear light as sRGB: vtium-settings'
    /// `Options::encode` is true.
    ///
    /// It reaches the whole frame, so every present under it is whole, and
    /// it runs only on a display whose upright frame is one tile. Its
    /// reach counts 0 toward the chain's cap and its reads 1, since vtium
    /// counts no reads for it, and its name is any name the chain holds
    /// once, since no GLSL name is made from it. The linked program, not a
    /// line of a header, says whether it reads the time.
    ///
    /// References:
    /// - ADR-1304 D20, "the translation": the shader reaches the whole frame and runs as a pass of its own.
    /// - ADR-1304 D20, "the names": the output is encoded before the pass writes it.
    /// - ADR-1304 D20, its note of 2026-12-08: vtium does not intercept the shader's reads, so the pass hands the input over bottom row first and turns the output upright.
    /// - ADR-1304 D20, "the reach on a tiled frame": a display whose upright frame needs more than one tile draws the built-in vtlook.
    /// - ADR-1304 D20, "no count of reads": vtium counts no reads for a shader in Ghostty's dialect.
    pub fn ghostty(name: &str, code: Arc<str>) -> Result<Piece, Refused> {
        if name.is_empty() {
            return Err(Refused(words::bad_name(name)));
        }
        Ok(Piece {
            name: name.to_owned(),
            code,
            reach: 0,
            reads: 1,
            smooth: false,
            time: false,
            feedback: false,
            desktop: true,
            params: Vec::new(),
        })
    }

    /// The piece, marked as reading the time when `time` says so, as its
    /// shader's `#pragma vtium time` line declares. Only a piece so marked
    /// can use `vtTime`, `vtTimeDelta` and `vtFrame`.
    #[must_use]
    pub fn with_time(mut self, time: bool) -> Piece {
        self.time = time;
        self
    }

    /// The piece, marked as reading its previous frame when `feedback`
    /// says so, as its shader's `#pragma vtium feedback` line declares.
    #[must_use]
    pub fn with_feedback(mut self, feedback: bool) -> Piece {
        self.feedback = feedback;
        self
    }

    /// Whether the piece reads the time.
    pub fn time(&self) -> bool {
        self.time
    }

    /// Whether the piece reads its previous frame.
    pub fn feedback(&self) -> bool {
        self.feedback
    }

    /// Whether the piece is a shader in Ghostty's dialect, which the
    /// desktop context draws.
    pub fn desktop(&self) -> bool {
        self.desktop
    }

    /// The filter's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The piece's code, as it was given: its piece of GLSL, or for a
    /// shader in Ghostty's dialect the whole fragment shader. A caller that
    /// gives a Ghostty piece the author's file reads it back here to
    /// translate it once the desktop context's version is known.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// How many pixels from the pixel it writes the piece reads.
    pub fn reach(&self) -> u32 {
        self.reach
    }

    /// How many pixels the piece reads for each pixel it writes.
    pub fn reads(&self) -> u32 {
        self.reads
    }

    /// Whether the piece reads its input through `SPATIAL_SMOOTH`, the
    /// GPU's linear blend of four pixels.
    pub fn smooth(&self) -> bool {
        self.smooth
    }

    /// The uniform that carries the parameter `param`.
    fn uniform(&self, param: &str) -> String {
        format!("{}_{}", glsl_name(&self.name), glsl_name(param))
    }
}

/// One pass of a chain: a run of its pieces that one draw runs for each
/// pixel, the first reading the pass's input and each later one the piece
/// before it. Every pass but the last draws into an intermediate frame,
/// and the last is present's own.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pass {
    /// The GLSL that follows the prelude in the pass's fragment shader:
    /// each piece between the lines that define and undefine its names,
    /// and `spatial_step`.
    glsl: String,
    /// Each parameter's uniform and its value, piece by piece.
    uniforms: Vec<(String, Param)>,
    /// Whether its first piece reads through `SPATIAL_SMOOTH`, so that the
    /// pass samples its input with the GPU's linear filter.
    smooth: bool,
    /// Its pieces' reads multiplied.
    reads: u32,
    /// Whether one of its pieces reads the time, so that the pass declares
    /// the uniforms that carry a tick.
    time: bool,
    /// Whether its last piece reads its previous frame, so that the pass
    /// reads the history and its output is the history's next frame.
    feedback: bool,
    /// The code of its one piece when that piece is in Ghostty's dialect:
    /// the pass is the desktop context's draw of it, and has no GLSL of
    /// the chain's own.
    desktop: Option<Arc<str>>,
}

impl Pass {
    /// The GLSL that follows the prelude.
    pub(crate) fn glsl(&self) -> &str {
        &self.glsl
    }

    /// Whether the pass samples its input with the GPU's linear filter.
    pub(crate) fn smooth(&self) -> bool {
        self.smooth
    }

    /// The fragment shader of the pass's one piece when that piece is in
    /// Ghostty's dialect, which the desktop context draws.
    pub(crate) fn desktop(&self) -> Option<&str> {
        self.desktop.as_deref()
    }

    /// Whether its last piece reads its previous frame: the pass reads the
    /// history, `vtHistory`, which `vtHistoryEmpty` says is empty, and
    /// what it draws is the history's next frame.
    pub(crate) fn feedback(&self) -> bool {
        self.feedback
    }

    /// The uniforms of the pieces' parameters, the tick's where a piece
    /// reads the time, and the history's where the pass ends at a piece
    /// that reads its previous frame, as the pass's inputs.
    pub(crate) fn inputs(&self) -> impl Iterator<Item = Input<'_>> {
        self.uniforms
            .iter()
            .map(|(name, p)| Input {
                name,
                kind: p.kind(),
            })
            .chain(TIME_INPUTS.into_iter().filter(|_| self.time))
            .chain(HISTORY_INPUTS.into_iter().filter(|_| self.feedback))
    }

    /// The value of each of the pass's uniforms, for a draw at `tick`. The
    /// history's two inputs are the drawing pass's to give.
    pub(crate) fn values(&self, tick: Tick) -> impl Iterator<Item = (&str, Value<'static>)> {
        self.uniforms
            .iter()
            .map(|(name, p)| (name.as_str(), p.value()))
            .chain(time_values(tick).into_iter().filter(|_| self.time))
    }
}

/// Where each pass of `pieces` starts: at the first piece; at each piece
/// that reads other pixels, its reach past 0, but the first such piece of
/// the chain; at each piece that reads through `SPATIAL_SMOOTH`, since
/// the GPU's filter blends the pass's input texture and cannot blend what
/// a piece before it in the same pass gives; after each piece that reads
/// its previous frame, whose output the history keeps; and at and after
/// each piece in Ghostty's dialect, which the desktop context draws alone.
/// After such a piece last in the chain, a pass with no piece starts at
/// the end, so present reads the history or the desktop context's output.
///
/// References:
/// - ADR-1305 D2: the filters up to and including the feedback shader run in a draw of their own, and present's filters after it read that draw's output.
/// - ADR-1304 D20, "a chain": a shader in Ghostty's dialect always runs as a pass of its own.
fn starts(pieces: &[Piece]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut read_others = false;
    let mut after_end = false;
    for (i, p) in pieces.iter().enumerate() {
        if i == 0 || after_end || p.smooth || p.desktop || (p.reach > 0 && read_others) {
            out.push(i);
        }
        read_others |= p.reach > 0;
        after_end = p.feedback || p.desktop;
    }
    if after_end {
        out.push(pieces.len());
    }
    out
}

/// A vtlook's spatial filters in its order, joined into passes: one for
/// each filter that reads pixels other than its own, which draws into an
/// intermediate frame the next pass reads, and present's own at the end.
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    pieces: Vec<Piece>,
    passes: Vec<Pass>,
}

impl Chain {
    /// Joins `pieces` in their order, in passes. A chain with no piece, one
    /// that names a filter twice, and one past the caps are refused: the
    /// pieces' reaches together at most the bounds table's
    /// `SPATIAL_REACH_MAX`, and each pass's reads, its pieces' reads
    /// multiplied since they read through each other, at most
    /// `SPATIAL_READS_MAX`.
    ///
    /// References:
    /// - ADR-1304 D3: a pass for each filter that reads other pixels, a chain's reach the sum of its filters', a pass's reads the product of its filters', the caps of 256 pixels and of 25 reads a pass.
    /// - ADR-1304 D18: a filter that reads through `SPATIAL_SMOOTH` begins a pass unless it is the chain's first.
    pub fn new(pieces: Vec<Piece>) -> Result<Chain, Refused> {
        if pieces.is_empty() {
            return Err(Refused(words::EMPTY_CHAIN.to_owned()));
        }
        for (i, p) in pieces.iter().enumerate() {
            if pieces
                .get(..i)
                .is_some_and(|b| b.iter().any(|q| q.name == p.name))
            {
                return Err(Refused(words::filter_twice(&p.name)));
            }
        }
        let reach: u64 = pieces.iter().map(|p| u64::from(p.reach)).sum();
        if reach > u64::from(SPATIAL_REACH_MAX) {
            return Err(Refused(words::reach_past_cap(reach, SPATIAL_REACH_MAX)));
        }
        let starts = starts(&pieces);
        let mut passes = Vec::with_capacity(starts.len());
        for (k, &first) in starts.iter().enumerate() {
            let end = starts
                .get(k.saturating_add(1))
                .copied()
                .unwrap_or(pieces.len());
            let run = pieces.get(first..end).unwrap_or_default();
            let reads = run
                .iter()
                .try_fold(1u64, |n, p| n.checked_mul(u64::from(p.reads)))
                .unwrap_or(u64::MAX);
            if reads > u64::from(SPATIAL_READS_MAX) {
                return Err(Refused(words::reads_past_cap(reads, SPATIAL_READS_MAX)));
            }
            let desktop = match run {
                [p] if p.desktop => Some(Arc::clone(&p.code)),
                _ => None,
            };
            passes.push(Pass {
                glsl: if desktop.is_some() {
                    String::new()
                } else {
                    join(run, first)
                },
                uniforms: run
                    .iter()
                    .flat_map(|p| p.params.iter().map(|(n, v)| (p.uniform(n), *v)))
                    .collect(),
                smooth: run.first().is_some_and(|p| p.smooth),
                reads: u32::try_from(reads).unwrap_or(u32::MAX),
                time: run.iter().any(|p| p.time),
                feedback: run.last().is_some_and(|p| p.feedback),
                desktop,
            });
        }
        Ok(Chain { pieces, passes })
    }

    /// The pieces, in their order.
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// Whether a piece of the chain reads the time or its previous frame,
    /// so that a display drawing the chain draws on the frame clock.
    ///
    /// References:
    /// - ADR-1305 D2: a shader that reads its previous frame puts its display on the clock, with or without the time line.
    /// - ADR-1305 D3: a display draws on the clock only while its look holds such a filter.
    pub fn clocked(&self) -> bool {
        self.pieces.iter().any(|p| p.time || p.feedback)
    }

    /// Whether a piece of the chain is in Ghostty's dialect, which reaches
    /// the whole frame: every present under the chain is whole, and the
    /// chain runs only on an upright frame of one tile.
    pub fn desktop(&self) -> bool {
        self.pieces.iter().any(|p| p.desktop)
    }

    /// Whether a piece of the chain reads its previous frame, so that a
    /// display drawing the chain on the frame clock holds a history.
    pub(crate) fn feedback(&self) -> bool {
        self.pieces.iter().any(|p| p.feedback)
    }

    /// How many passes the chain draws: the passes before present's, each
    /// drawing into an intermediate frame or the history, and present's.
    pub fn passes(&self) -> usize {
        self.passes.len()
    }

    /// How far the chain reads from the pixel it writes: its pieces'
    /// reaches together, since each reads through the one before.
    pub fn reach(&self) -> u32 {
        self.pieces
            .iter()
            .fold(0u32, |r, p| r.saturating_add(p.reach))
    }

    /// How many pixels the chain reads for each pixel it writes: each
    /// pass's reads, its pieces' reads multiplied, added together.
    pub fn reads(&self) -> u32 {
        self.passes
            .iter()
            .fold(0u32, |r, p| r.saturating_add(p.reads))
    }

    /// The passes before present's, in their order: each draws into an
    /// intermediate frame.
    pub(crate) fn before(&self) -> &[Pass] {
        self.passes.split_last().map_or(&[], |(_, b)| b)
    }

    /// The last pass, which present runs.
    pub(crate) fn last(&self) -> Option<&Pass> {
        self.passes.last()
    }
}

/// The names a piece that reads the time uses, defined from the tick's
/// uniforms.
const TIME_NAMES: &str = "#define vtTime vtClockTime.x\n#define vtTimeDelta vtClockTime.y\n#define vtFrame vtClockFrame.x\n"; // not on screen: GLSL source that the GPU compiles

/// The GLSL of a pass of the pieces `run`, the first of which is the
/// chain's piece number `first`, counted from 0.
///
/// Before the piece of the filter `N`, the parameters' uniforms, `apply`
/// defined as `N_apply`, each parameter's bare name defined as its
/// uniform, and `SPATIAL_IN` defined as the input read at a place within
/// the piece's reach of `spatial_at_N`, the center of the pixel it
/// writes, and for a piece that reads the time, `vtTime`, `vtTimeDelta`
/// and `vtFrame` as the parts of the tick's uniforms, which the pass
/// declares first. Before a piece that reads its previous frame,
/// `SPATIAL_PREV()` is the history at that center, or the piece's own
/// `SPATIAL_IN` there while the history is empty; the pass declares the
/// history first. Before the pass's first piece alone, `SPATIAL_SMOOTH` is the
/// GPU's linear blend of the pass's input at a place within the reach less
/// half a pixel of that center, along each axis, so that every pixel the
/// blend touches lies within the reach; at a reach of 0 it reads the
/// pixel itself. A `#line` directive numbers the piece's lines from 1, as
/// in its file, with the piece's place in the chain as the source number,
/// so a driver's log names the line of the file. After the piece, the
/// names are undefined, and `spatial_piece_N` sets the center and runs
/// the piece, which the next piece's `SPATIAL_IN` calls. `spatial_step`
/// runs the last piece at the center of the upright frame's pixel the
/// pass writes.
///
/// References:
/// - ADR-1304 D18: the smooth read through GL_LINEAR, its clamp at the reach less half a pixel, and a plain read of the pixel at a reach of 0.
/// - ADR-1305 D2: `SPATIAL_PREV()` takes no place and is defined before the feedback shader's piece alone, and an empty history reads as the shader's own input.
fn join(run: &[Piece], first: usize) -> String {
    let mut out = String::new();
    if run.iter().any(|p| p.time) {
        out.push_str(SPATIAL_TIME);
    }
    if run.iter().any(|p| p.feedback) {
        out.push_str(SPATIAL_FEEDBACK);
    }
    let mut input = String::from("spatial_frame");
    for (k, p) in run.iter().enumerate() {
        let n = glsl_name(&p.name);
        let place = first.saturating_add(k).saturating_add(1);
        // writing into a String cannot fail
        let _ = writeln!(out, "// spatial filter {place}, {}", p.name); // not on screen: GLSL source that the GPU compiles
        for (param, v) in &p.params {
            let u = p.uniform(param);
            let _ = writeln!(out, "uniform {} {u};", v.glsl()); // not on screen: GLSL source that the GPU compiles
            let _ = writeln!(out, "#define {} {u}", glsl_name(param)); // not on screen: GLSL source that the GPU compiles
        }
        if p.time {
            out.push_str(TIME_NAMES);
        }
        let _ = writeln!(out, "vec2 spatial_at_{n};");
        let _ = writeln!(out, "#define apply {n}_apply"); // not on screen: GLSL source that the GPU compiles
        let _ = writeln!(
            out,
            "#define SPATIAL_IN(p) {input}(clamp((p), spatial_at_{n} - {r}.0, spatial_at_{n} + {r}.0))", // not on screen: GLSL source that the GPU compiles
            r = p.reach,
        );
        if p.feedback {
            let _ = writeln!(
                out,
                "#define SPATIAL_PREV() (vtHistoryEmpty ? SPATIAL_IN(spatial_at_{n}) : spatial_prev(spatial_at_{n}))" // not on screen: GLSL source that the GPU compiles
            );
        }
        if k == 0 {
            match p.reach.checked_sub(1) {
                None => {
                    let _ = writeln!(
                        out,
                        "#define SPATIAL_SMOOTH(p) spatial_frame(spatial_at_{n})" // not on screen: GLSL source that the GPU compiles
                    );
                }
                Some(r) => {
                    let _ = writeln!(
                        out,
                        "#define SPATIAL_SMOOTH(p) spatial_smooth(clamp((p), spatial_at_{n} - {r}.5, spatial_at_{n} + {r}.5))" // not on screen: GLSL source that the GPU compiles
                    );
                }
            }
        }
        let _ = writeln!(out, "#line 1 {place}");
        out.push_str(&p.code);
        if !p.code.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("#undef SPATIAL_IN\n#undef apply\n"); // not on screen: GLSL source that the GPU compiles
        if k == 0 {
            out.push_str("#undef SPATIAL_SMOOTH\n"); // not on screen: GLSL source that the GPU compiles
        }
        for (param, _) in &p.params {
            let _ = writeln!(out, "#undef {}", glsl_name(param)); // not on screen: GLSL source that the GPU compiles
        }
        if p.time {
            out.push_str("#undef vtTime\n#undef vtTimeDelta\n#undef vtFrame\n"); // not on screen: GLSL source that the GPU compiles
        }
        if p.feedback {
            out.push_str("#undef SPATIAL_PREV\n"); // not on screen: GLSL source that the GPU compiles
        }
        let _ = writeln!(
            out,
            "vec4 spatial_piece_{n}(vec2 at) {{\n    spatial_at_{n} = at;\n    return {n}_apply(at);\n}}" // not on screen: GLSL source that the GPU compiles
        );
        input = format!("spatial_piece_{n}");
    }
    let _ = writeln!(
        out,
        "vec4 spatial_step(ivec2 t) {{\n    return {input}(vec2(t + spatial_tile.xy) + 0.5);\n}}" // not on screen: GLSL source that the GPU compiles
    );
    out
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "a test fails by panicking"
)]
mod tests {
    use super::*;

    fn piece(name: &str, reach: u32, reads: u32) -> Piece {
        Piece::new(
            name,
            Arc::from("vec4 apply(vec2 at) { return SPATIAL_IN(at); }"),
            reach,
            reads,
            Vec::new(),
        )
        .unwrap()
    }

    #[test]
    fn a_name_that_makes_no_glsl_name_is_refused() {
        for good in ["mask", "crt-2", "a1-b2-c3"] {
            assert!(makes_a_name(good), "{good}");
        }
        // a leading digit, a doubled or trailing dash (GLSL keeps `__`),
        // a capital, an underscore, and GL's own prefix
        for bad in ["", "2x", "a--b", "a-", "-a", "Mask", "a_b", "gl-x", "a b"] {
            assert!(!makes_a_name(bad), "{bad}");
            assert!(
                Piece::new(bad, Arc::from(""), 0, 1, Vec::new()).is_err(),
                "{bad}"
            );
        }
        let params = vec![("Strength".to_owned(), Param::Number(1.0))];
        assert!(Piece::new("mask", Arc::from(""), 0, 1, params).is_err());
    }

    #[test]
    fn a_parameter_set_twice_and_no_reads_are_refused() {
        let twice = vec![
            ("size".to_owned(), Param::Integer(1)),
            ("size".to_owned(), Param::Integer(2)),
        ];
        assert!(Piece::new("mask", Arc::from(""), 0, 1, twice).is_err());
        assert!(Piece::new("mask", Arc::from(""), 0, 0, Vec::new()).is_err());
    }

    /// A piece named `name` that reaches `reach` pixels, reads `reads`
    /// pixels, and reads through `SPATIAL_SMOOTH` when `smooth` says so.
    fn smooth_piece(name: &str, reach: u32, reads: u32) -> Piece {
        Piece::new(
            name,
            Arc::from("vec4 apply(vec2 at) { return SPATIAL_SMOOTH(at); }"),
            reach,
            reads,
            Vec::new(),
        )
        .unwrap()
    }

    /// The names of each pass's pieces.
    fn passes(c: &Chain) -> Vec<Vec<&str>> {
        let starts = starts(c.pieces());
        starts
            .iter()
            .enumerate()
            .map(|(k, &a)| {
                let b = starts.get(k + 1).copied().unwrap_or(c.pieces().len());
                c.pieces()[a..b].iter().map(Piece::name).collect()
            })
            .collect()
    }

    #[test]
    fn a_chain_sums_the_reach_adds_its_passes_reads_and_holds_the_caps() {
        // scanlines then sharpen: one pass, reach 1 pixel, read 5
        let c = Chain::new(vec![piece("scanlines", 0, 1), piece("sharpen", 1, 5)]).unwrap();
        assert_eq!((c.passes(), c.reach(), c.reads()), (1, 1, 5));
        assert!(Chain::new(vec![piece("a", 128, 1), piece("b", 128, 1)]).is_ok());
        assert!(Chain::new(vec![piece("a", 128, 1), piece("b", 129, 1)]).is_err());
        // two filters that read only their own pixel share a pass, so their
        // reads multiply under the cap
        assert!(Chain::new(vec![piece("a", 0, 5), piece("b", 0, 5)]).is_ok());
        assert!(Chain::new(vec![piece("a", 0, 5), piece("b", 0, 6)]).is_err());
        assert!(Chain::new(vec![piece("a", 1, 5), piece("b", 0, 6)]).is_err());
        // crt then bloom: two passes, 8 and then 25 reads, 33 in all
        let c = Chain::new(vec![piece("crt", 2, 8), piece("bloom", 4, 25)]).unwrap();
        assert_eq!((c.passes(), c.reach(), c.reads()), (2, 6, 33));
        assert!(Chain::new(vec![piece("crt", 2, 8), piece("bloom", 4, 26)]).is_err());
        assert!(Chain::new(vec![piece("a", u32::MAX, 1), piece("b", u32::MAX, 1)]).is_err());
        assert!(Chain::new(Vec::new()).is_err());
        assert!(Chain::new(vec![piece("a", 0, 1), piece("a", 0, 1)]).is_err());
    }

    #[test]
    fn a_pass_begins_at_each_filter_that_reads_others_but_the_first_and_at_each_smooth_read() {
        // the crt preset: scanlines alone, then curvature, which reads
        // smoothly, then glow with the mask in present
        let crt = Chain::new(vec![
            piece("scanlines", 0, 1),
            smooth_piece("curvature", 40, 1),
            smooth_piece("glow", 8, 25),
            piece("mask", 0, 1),
        ])
        .unwrap();
        assert_eq!(
            passes(&crt),
            [vec!["scanlines"], vec!["curvature"], vec!["glow", "mask"]]
        );
        assert_eq!((crt.before().len(), crt.reads()), (2, 27));
        // a filter that reads others first in the chain begins no pass of
        // its own, and one that reads smoothly first in the chain neither
        let c = Chain::new(vec![piece("a", 0, 1), piece("b", 1, 1), piece("c", 0, 1)]).unwrap();
        assert_eq!(passes(&c), [vec!["a", "b", "c"]]);
        let c = Chain::new(vec![smooth_piece("a", 1, 1), piece("b", 0, 1)]).unwrap();
        assert_eq!(passes(&c), [vec!["a", "b"]]);
        assert!(c.last().unwrap().smooth());
        // a smooth read of reach 0 still begins a pass
        let c = Chain::new(vec![piece("a", 0, 1), smooth_piece("b", 0, 1)]).unwrap();
        assert_eq!(passes(&c), [vec!["a"], vec!["b"]]);
        assert!(!c.before()[0].smooth() && c.last().unwrap().smooth());
        // each pass carries its own pieces' uniforms alone
        let params = vec![("amount".to_owned(), Param::Number(0.5))];
        let sharpen = Piece::new(
            "sharpen",
            Arc::from("vec4 apply(vec2 at) { return SPATIAL_IN(at); }"),
            1,
            5,
            params,
        )
        .unwrap();
        let c = Chain::new(vec![piece("blur", 1, 9), sharpen]).unwrap();
        assert_eq!(c.before()[0].inputs().count(), 0);
        let last: Vec<&str> = c.last().unwrap().inputs().map(|i| i.name).collect();
        assert_eq!(last, ["sharpen_amount"]);
    }

    #[test]
    fn a_smooth_read_is_found_in_the_code_and_not_in_its_comments() {
        assert!(smooths(
            "vec4 apply(vec2 at) { return SPATIAL_SMOOTH(at); }"
        ));
        assert!(smooths("x=SPATIAL_SMOOTH (at)"));
        for not in [
            "// SPATIAL_SMOOTH(at)\nvec4 apply(vec2 at) { return SPATIAL_IN(at); }",
            "/* SPATIAL_SMOOTH */ vec4 apply(vec2 at) { return SPATIAL_IN(at); }",
            "vec4 MY_SPATIAL_SMOOTH(vec2 at);",
            "vec4 SPATIAL_SMOOTHER(vec2 at);",
        ] {
            assert!(!smooths(not), "{not}");
        }
    }

    #[test]
    fn a_smooth_read_is_clamped_to_the_reach_less_half_a_pixel_and_reads_the_pixel_at_reach_0() {
        let c = Chain::new(vec![smooth_piece("warp", 3, 1), piece("mask", 0, 1)]).unwrap();
        let glsl = c.last().unwrap().glsl();
        let smooth: Vec<&str> = glsl
            .lines()
            .filter(|l| l.starts_with("#define SPATIAL_SMOOTH"))
            .collect();
        assert_eq!(
            smooth,
            [
                "#define SPATIAL_SMOOTH(p) spatial_smooth(clamp((p), spatial_at_warp - 2.5, spatial_at_warp + 2.5))"
            ]
        );
        assert!(glsl.lines().any(|l| l == "#undef SPATIAL_SMOOTH"));
        let c = Chain::new(vec![smooth_piece("still", 0, 1)]).unwrap();
        assert!(
            c.last()
                .unwrap()
                .glsl()
                .lines()
                .any(|l| l == "#define SPATIAL_SMOOTH(p) spatial_frame(spatial_at_still)")
        );
    }

    #[test]
    fn each_parameter_is_a_uniform_named_for_its_filter_and_read_by_its_bare_name() {
        let params = vec![
            ("strength".to_owned(), Param::Number(0.3)),
            ("pitch-x".to_owned(), Param::Integer(3)),
            ("kind".to_owned(), Param::Choice(2)),
            ("lit".to_owned(), Param::Switch(true)),
            ("tint".to_owned(), Param::Color([255, 0, 51])),
        ];
        let p = Piece::new(
            "crt-mask",
            Arc::from("vec4 apply(vec2 at) { return SPATIAL_IN(at); }"),
            0,
            1,
            params,
        )
        .unwrap();
        let c = Chain::new(vec![p]).unwrap();
        let pass = c.last().unwrap();
        let inputs: Vec<(&str, InputKind)> = pass.inputs().map(|i| (i.name, i.kind)).collect();
        assert_eq!(
            inputs,
            [
                ("crt_mask_strength", InputKind::Float),
                ("crt_mask_pitch_x", InputKind::Int),
                ("crt_mask_kind", InputKind::Int),
                ("crt_mask_lit", InputKind::Bool),
                ("crt_mask_tint", InputKind::Vec3),
            ]
        );
        let glsl = pass.glsl();
        for line in [
            "uniform float crt_mask_strength;",
            "#define strength crt_mask_strength",
            "uniform int crt_mask_pitch_x;",
            "#define pitch_x crt_mask_pitch_x",
            "uniform int crt_mask_kind;",
            "uniform bool crt_mask_lit;",
            "#define lit crt_mask_lit",
            "uniform vec3 crt_mask_tint;",
            "#define tint crt_mask_tint",
            "#define apply crt_mask_apply",
            "#undef strength",
            "#undef apply",
        ] {
            assert!(glsl.lines().any(|l| l == line), "{line} in\n{glsl}");
        }
        let values: Vec<String> = pass
            .values(Tick::STILL)
            .map(|(n, v)| format!("{n} {v:?}"))
            .collect();
        assert_eq!(values[1], "crt_mask_pitch_x Int(3)");
        assert_eq!(values[2], "crt_mask_kind Int(2)");
        assert_eq!(values[3], "crt_mask_lit Bool(true)");
        assert_eq!(values[4], "crt_mask_tint Vec3([1.0, 0.0, 0.2])");
    }

    /// The lines of `glsl` from the one that starts the piece `name` to the
    /// one that runs it.
    fn piece_lines<'a>(glsl: &'a str, name: &str) -> Vec<&'a str> {
        let start = "// spatial filter ";
        let lines: Vec<&str> = glsl.lines().collect();
        let first = lines
            .iter()
            .position(|l| l.starts_with(start) && l.ends_with(&format!(", {name}")))
            .unwrap();
        let last = lines
            .iter()
            .position(|l| l.starts_with(&format!("vec4 spatial_piece_{name}(")))
            .unwrap();
        lines[first..last].to_vec()
    }

    // A pass declares the tick's uniforms only when one of its pieces reads
    // the time, and defines the names a shader reads only around such a
    // piece, so a piece beside it that does not declare the time cannot
    // use them. A chain that reads no time joins no line of it.
    #[test]
    fn the_time_is_declared_only_in_a_pass_that_reads_it_and_named_only_around_its_piece() {
        let names = [
            "#define vtTime vtClockTime.x",
            "#define vtTimeDelta vtClockTime.y",
            "#define vtFrame vtClockFrame.x",
        ];
        let undefs = ["#undef vtTime", "#undef vtTimeDelta", "#undef vtFrame"];
        let plain = Chain::new(vec![piece("mask", 0, 1), piece("sharpen", 1, 5)]).unwrap();
        let glsl = plain.last().unwrap().glsl();
        assert!(
            !glsl.contains("vtClock") && !glsl.contains("vtTime"),
            "{glsl}"
        );
        assert_eq!(plain.last().unwrap().inputs().count(), 0);
        assert!(!plain.clocked());

        // a roll that reads the time, then a mask that does not, in one pass
        let roll = piece("roll", 0, 1).with_time(true);
        let c = Chain::new(vec![roll, piece("mask", 0, 1)]).unwrap();
        assert!(c.clocked());
        let pass = c.last().unwrap();
        let glsl = pass.glsl();
        assert!(glsl.starts_with(SPATIAL_TIME), "{glsl}");
        let roll = piece_lines(glsl, "roll");
        for line in names.iter().chain(&undefs) {
            assert!(roll.contains(line), "{line} in {roll:#?}");
        }
        let mask = piece_lines(glsl, "mask");
        assert!(
            !mask
                .iter()
                .any(|l| l.contains("vtTime") || l.contains("vtFrame")),
            "{mask:#?}"
        );
        let inputs: Vec<(&str, InputKind)> = pass.inputs().map(|i| (i.name, i.kind)).collect();
        assert_eq!(
            inputs,
            [
                ("vtClockTime", InputKind::Vec2),
                ("vtClockFrame", InputKind::UVec4)
            ]
        );
        let tick = Tick::new(1_500_000_000, 90, 16_000_000);
        let values: Vec<String> = pass
            .values(tick)
            .map(|(n, v)| format!("{n} {v:?}"))
            .collect();
        assert_eq!(
            values,
            [
                "vtClockTime Vec2([1.5, 0.016])",
                "vtClockFrame UVec4([90, 0, 0, 0])"
            ]
        );

        // in a chain of two passes, only the pass that holds the time piece
        // declares it
        let warp = smooth_piece("warp", 2, 1);
        let c = Chain::new(vec![piece("roll", 0, 1).with_time(true), warp]).unwrap();
        assert_eq!(c.passes(), 2);
        assert!(c.before()[0].glsl().starts_with(SPATIAL_TIME));
        assert_eq!(c.before()[0].inputs().count(), 2);
        assert!(!c.last().unwrap().glsl().contains("vtClock"));
        assert_eq!(c.last().unwrap().inputs().count(), 0);
    }

    // A piece that reads its previous frame puts its chain on the clock,
    // with or without the time, and gets no time it did not declare.
    #[test]
    fn a_piece_that_reads_its_previous_frame_clocks_its_chain_without_the_time() {
        let glow = piece("afterglow", 0, 1).with_feedback(true);
        assert!(glow.feedback() && !glow.time());
        let c = Chain::new(vec![glow]).unwrap();
        assert!(c.clocked());
        assert!(!c.last().unwrap().glsl().contains("vtClock"));
        assert_eq!(c.last().unwrap().inputs().count(), 0);
    }

    // A piece that reads its previous frame ends its pass, so the piece
    // after it begins the next even where it would have joined, and one
    // last in the chain leaves present a pass with no piece, which reads
    // what the feedback pass drew. The feedback pass alone declares the
    // history and lists it among its inputs, and only its feedback piece
    // sees `SPATIAL_PREV()`.
    #[test]
    fn a_piece_that_reads_its_previous_frame_ends_its_pass_and_alone_reads_the_history() {
        let glow = || {
            Piece::new(
                "afterglow",
                Arc::from("vec4 apply(vec2 at) { return max(SPATIAL_IN(at), SPATIAL_PREV()); }"),
                0,
                1,
                Vec::new(),
            )
            .unwrap()
            .with_feedback(true)
        };
        // crt with the afterglow after scanlines: no pass more than crt's
        let c = Chain::new(vec![
            piece("scanlines", 0, 1),
            glow(),
            smooth_piece("curvature", 40, 1),
            smooth_piece("glow", 8, 25),
            piece("mask", 0, 1),
        ])
        .unwrap();
        assert!(c.feedback() && c.clocked());
        assert_eq!(
            passes(&c),
            [
                vec!["scanlines", "afterglow"],
                vec!["curvature"],
                vec!["glow", "mask"]
            ]
        );
        let feedback: Vec<bool> = c.before().iter().map(Pass::feedback).collect();
        assert_eq!(feedback, [true, false]);
        assert!(!c.last().unwrap().feedback());

        // a piece that reads only its own pixel after it begins a pass
        let c = Chain::new(vec![piece("a", 0, 1), glow(), piece("b", 0, 1)]).unwrap();
        assert_eq!(passes(&c), [vec!["a", "afterglow"], vec!["b"]]);

        // last in the chain, it leaves present a pass with no piece, which
        // reads its input at the pixel present writes
        let c = Chain::new(vec![glow()]).unwrap();
        assert_eq!(passes(&c), [vec!["afterglow"], vec![]]);
        assert_eq!(c.passes(), 2);
        let last = c.last().unwrap();
        assert_eq!(last.inputs().count(), 0);
        assert_eq!(
            last.glsl(),
            "vec4 spatial_step(ivec2 t) {\n    return spatial_frame(vec2(t + spatial_tile.xy) + 0.5);\n}\n"
        );

        // the feedback pass declares the history and the flag, and lists
        // them among its inputs after the parameters and the tick
        let roll = piece("roll", 0, 1).with_time(true);
        let c = Chain::new(vec![roll, glow(), piece("mask", 0, 1)]).unwrap();
        let pass = &c.before()[0];
        assert!(pass.feedback());
        let inputs: Vec<(&str, InputKind)> = pass.inputs().map(|i| (i.name, i.kind)).collect();
        assert_eq!(
            inputs,
            [
                ("vtClockTime", InputKind::Vec2),
                ("vtClockFrame", InputKind::UVec4),
                ("vtHistory", InputKind::Texture),
                ("vtHistoryEmpty", InputKind::Bool),
            ]
        );
        let glsl = pass.glsl();
        assert!(glsl.contains(SPATIAL_FEEDBACK), "{glsl}");
        let afterglow = piece_lines(glsl, "afterglow");
        for line in [
            "#define SPATIAL_PREV() (vtHistoryEmpty ? SPATIAL_IN(spatial_at_afterglow) : spatial_prev(spatial_at_afterglow))",
            "#undef SPATIAL_PREV",
        ] {
            assert!(afterglow.contains(&line), "{line} in {afterglow:#?}");
        }
        let roll = piece_lines(glsl, "roll");
        assert!(
            !roll.iter().any(|l| l.contains("SPATIAL_PREV")),
            "{roll:#?}"
        );
        // the pass after it knows nothing of the history
        let after = c.last().unwrap();
        assert!(!after.glsl().contains("vtHistory") && after.inputs().count() == 0);

        // a chain with no such piece declares no history anywhere
        let plain = Chain::new(vec![piece("mask", 0, 1), piece("sharpen", 1, 5)]).unwrap();
        assert!(!plain.feedback());
        assert!(!plain.last().unwrap().glsl().contains("vtHistory"));
    }

    #[test]
    fn a_shader_in_ghosttys_dialect_is_a_pass_of_its_own_that_the_desktop_context_draws() {
        let code = "void mainImage(out vec4 c, in vec2 p) { c = vec4(1.0); }";
        let ghostty = |name: &str| Piece::ghostty(name, Arc::from(code)).unwrap();
        // between two pieces that would share a pass, it splits them, and
        // its pass holds no GLSL of the chain's own
        let c = Chain::new(vec![
            piece("scanlines", 0, 1),
            ghostty("Bloom_2"),
            piece("mask", 0, 1),
        ])
        .unwrap();
        assert_eq!(
            passes(&c),
            [vec!["scanlines"], vec!["Bloom_2"], vec!["mask"]]
        );
        let desktop: Vec<Option<&str>> = c.before().iter().map(Pass::desktop).collect();
        assert_eq!(desktop, [None, Some(code)]);
        assert_eq!(c.before()[1].glsl(), "");
        assert_eq!(c.before()[1].inputs().count(), 0);
        assert!(c.last().unwrap().desktop().is_none());
        // its reach of the whole frame adds nothing to the cap, and every
        // present under it is whole; the linked program decides the clock
        assert_eq!((c.reach(), c.reads()), (0, 3));
        assert!(c.desktop() && !c.clocked());
        assert!(crate::gpu::Spatial::Chain(c).presents_whole());

        // last in the chain, it leaves present a pass with no piece
        let c = Chain::new(vec![ghostty("crt")]).unwrap();
        assert_eq!(c.passes(), 2);
        assert!(c.before()[0].desktop().is_some());
        assert_eq!(passes(&c), [vec!["crt"], vec![]]);
        // two in a row are two passes
        let c = Chain::new(vec![ghostty("a"), ghostty("b")]).unwrap();
        assert_eq!(c.passes(), 3);
        // its name makes no GLSL name, so any name but none goes, once
        assert!(Piece::ghostty("", Arc::from(code)).is_err());
        assert!(Chain::new(vec![ghostty("a"), ghostty("a")]).is_err());
        // a chain without one is not the desktop context's
        assert!(!Chain::new(vec![piece("mask", 0, 1)]).unwrap().desktop());
    }

    #[test]
    fn each_piece_reads_the_one_before_within_its_own_reach() {
        let c = Chain::new(vec![piece("first", 2, 1), piece("second", 0, 1)]).unwrap();
        let glsl = c.last().unwrap().glsl();
        let defines: Vec<&str> = glsl
            .lines()
            .filter(|l| l.starts_with("#define SPATIAL_IN"))
            .collect();
        assert_eq!(
            defines,
            [
                "#define SPATIAL_IN(p) spatial_frame(clamp((p), spatial_at_first - 2.0, spatial_at_first + 2.0))",
                "#define SPATIAL_IN(p) spatial_piece_first(clamp((p), spatial_at_second - 0.0, spatial_at_second + 0.0))",
            ]
        );
        assert!(glsl.contains("return spatial_piece_second(vec2(t + spatial_tile.xy) + 0.5);"));
        // each piece's lines are numbered from 1 under its place in the chain
        assert!(glsl.lines().any(|l| l == "#line 1 1"));
        assert!(glsl.lines().any(|l| l == "#line 1 2"));
        // and the first piece of a later pass reads that pass's input,
        // numbered by its place in the whole chain
        let c = Chain::new(vec![piece("first", 2, 1), piece("second", 1, 1)]).unwrap();
        let glsl = c.last().unwrap().glsl();
        assert!(glsl.lines().any(|l| l == "#line 1 2"), "{glsl}");
        assert!(
            glsl.contains("#define SPATIAL_IN(p) spatial_frame(clamp((p), spatial_at_second - 1.0")
        );
        assert!(!glsl.contains("spatial_piece_first"));
    }
}
