//! A vtlook's spatial filters on the GPU path: each filter's GLSL piece
//! with the parameters the vtlook sets, joined in the vtlook's order into
//! one [`Chain`] that present runs before the display's turn and the color
//! step.
//!
//! A piece is the code of the filter's shader file. It defines
//! `vec4 apply(vec2 at)`, which gives the color of the pixel whose center
//! is `at`, and reads its input only through `SPATIAL_IN(place)`. Before
//! each piece the chain writes a few lines of its own that define what the
//! piece names: its parameters by their bare names, `apply`, and
//! `SPATIAL_IN`. After the piece it takes them back, so two pieces never
//! meet each other's names and an author writes `strength`, not
//! `mask_strength`.
//!
//! The first piece's `SPATIAL_IN` reads the upright frame. Each later
//! piece's `SPATIAL_IN` runs the piece before it at the place asked for,
//! so the chain is one function of the frame. Each `SPATIAL_IN` clamps the
//! place it is asked for to within the piece's reach of the pixel the
//! piece writes, so no piece reads further than it declares, whatever its
//! code does. A piece that reaches further draws a wrong effect, the same
//! in every tile, and never a seam.
//!
//! Each parameter reaches its piece as a uniform named `<filter>_<param>`,
//! with `-` written `_`, and the bare name reads it as its kind's GLSL
//! type: a number as a `float`, an integer and a choice's place in its
//! list as an `int`, on/off as a `bool`, a color as a `vec3` from 0 to 1.
//! The uniform behind an integer, a choice or on/off is an `ivec4` and the
//! one behind a color a `vec4`, of which the bare name reads the first
//! one or three components, because the GL adapter sets those types.
//!
//! References:
//! - ADR-1304 D1: a parameter reaches its piece as the uniform `<filter>_<param>`, which the ledger checks.
//! - ADR-1304 D3: the chain, `SPATIAL_IN`, its clamp, the reach and reads of a chain, and the caps.
//! - ADR-1304 D15: `apply` and each parameter defined before a piece and undefined after it.

use std::fmt::Write as _;
use std::sync::Arc;

use super::gl::{Input, InputKind, Value};
use super::words;
use crate::bounds::{SPATIAL_REACH_MAX, SPATIAL_READS_MAX};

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
            Param::Color(_) => InputKind::Vec4,
            Param::Integer(_) | Param::Choice(_) | Param::Switch(_) => InputKind::IVec4,
        }
    }

    /// The uniform's GLSL type, and how the bare name reads the uniform
    /// `u`.
    fn glsl(self, u: &str) -> (&'static str, String) {
        match self {
            Param::Number(_) => ("float", format!("({u})")),
            Param::Color(_) => ("vec4", format!("({u}.rgb)")),
            Param::Integer(_) | Param::Choice(_) => ("ivec4", format!("({u}.x)")),
            Param::Switch(_) => ("ivec4", format!("({u}.x != 0)")),
        }
    }

    /// The value the uniform takes.
    fn value(self) -> Value<'static> {
        match self {
            Param::Number(v) => Value::Float(v),
            Param::Integer(v) => Value::IVec4([v, 0, 0, 0]),
            Param::Choice(v) => Value::IVec4([i32::try_from(v).unwrap_or(i32::MAX), 0, 0, 0]),
            Param::Switch(v) => Value::IVec4([i32::from(v), 0, 0, 0]),
            Param::Color(c) => {
                let [r, g, b] = c.map(|v| f32::from(v) / 255.0);
                Value::Vec4([r, g, b, 1.0])
            }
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

/// One spatial filter: its piece of GLSL, its reach and reads at one
/// display's size, and the values the vtlook sets for its parameters.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    name: String,
    code: Arc<str>,
    reach: u32,
    reads: u32,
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
            code,
            reach,
            reads,
            params,
        })
    }

    /// The filter's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// How many pixels from the pixel it writes the piece reads.
    pub fn reach(&self) -> u32 {
        self.reach
    }

    /// How many pixels the piece reads for each pixel it writes.
    pub fn reads(&self) -> u32 {
        self.reads
    }

    /// The uniform that carries the parameter `param`.
    fn uniform(&self, param: &str) -> String {
        format!("{}_{}", glsl_name(&self.name), glsl_name(param))
    }
}

/// A vtlook's spatial filters in its order, joined into one function of
/// the upright frame that present runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    pieces: Vec<Piece>,
    /// The GLSL that joins the pieces, after the prelude.
    glsl: String,
    /// Each parameter's uniform, its kind and its value, piece by piece.
    uniforms: Vec<(String, Param)>,
}

impl Chain {
    /// Joins `pieces` in their order. A chain with no piece, one that
    /// names a filter twice, and one past the caps are refused: the
    /// pieces' reaches together at most the bounds table's
    /// `SPATIAL_REACH_MAX`, and their reads multiplied at most
    /// `SPATIAL_READS_MAX`, since the pieces of one pass read through each
    /// other.
    ///
    /// References:
    /// - ADR-1304 D3: a chain's reach is the sum of its filters', a pass's reads the product of its filters', and the caps of 256 pixels and 25 reads.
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
        let reads = pieces
            .iter()
            .try_fold(1u64, |n, p| n.checked_mul(u64::from(p.reads)))
            .unwrap_or(u64::MAX);
        if reads > u64::from(SPATIAL_READS_MAX) {
            return Err(Refused(words::reads_past_cap(reads, SPATIAL_READS_MAX)));
        }
        let uniforms = pieces
            .iter()
            .flat_map(|p| p.params.iter().map(|(n, v)| (p.uniform(n), *v)))
            .collect();
        let glsl = join(&pieces);
        Ok(Chain {
            pieces,
            glsl,
            uniforms,
        })
    }

    /// The pieces, in their order.
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// How far the chain reads from the pixel it writes: its pieces'
    /// reaches together, since each reads through the one before.
    pub fn reach(&self) -> u32 {
        self.pieces
            .iter()
            .fold(0u32, |r, p| r.saturating_add(p.reach))
    }

    /// How many pixels of the frame the chain reads for each pixel it
    /// writes: its pieces' reads multiplied.
    pub fn reads(&self) -> u32 {
        self.pieces
            .iter()
            .fold(1u32, |r, p| r.saturating_mul(p.reads))
    }

    /// The GLSL that follows the prelude in present: each piece between
    /// the lines that define and undefine its names, and `spatial_step`.
    pub(crate) fn glsl(&self) -> &str {
        &self.glsl
    }

    /// The uniforms of the pieces' parameters, as present's inputs.
    pub(crate) fn inputs(&self) -> impl Iterator<Item = Input<'_>> {
        self.uniforms.iter().map(|(name, p)| Input {
            name,
            kind: p.kind(),
        })
    }

    /// The value of each of the pieces' uniforms, for a draw.
    pub(crate) fn values(&self) -> impl Iterator<Item = (&str, Value<'static>)> {
        self.uniforms
            .iter()
            .map(|(name, p)| (name.as_str(), p.value()))
    }
}

/// The GLSL that joins `pieces` after the prelude.
///
/// Before the piece of the filter `N`, the parameters' uniforms, `apply`
/// defined as `N_apply`, each parameter's bare name defined as its
/// uniform, and `SPATIAL_IN` defined as the input read at a place within
/// the piece's reach of `spatial_at_N`, the center of the pixel it
/// writes. A `#line` directive numbers the piece's lines from 1, as in its
/// file, with the piece's place in the chain as the source number, so a
/// driver's log names the line of the file. After the piece, the names are
/// undefined, and `spatial_piece_N` sets the center and runs the piece,
/// which the next piece's `SPATIAL_IN` calls. `spatial_step` runs the last
/// piece at the center of the upright frame's pixel present writes.
fn join(pieces: &[Piece]) -> String {
    let mut out = String::new();
    let mut input = String::from("spatial_frame");
    for (k, p) in pieces.iter().enumerate() {
        let n = glsl_name(&p.name);
        // writing into a String cannot fail
        let _ = writeln!(out, "// spatial filter {}, {}", k.saturating_add(1), p.name);
        for (param, v) in &p.params {
            let u = p.uniform(param);
            let (ty, read) = v.glsl(&u);
            let _ = writeln!(out, "uniform {ty} {u};");
            let _ = writeln!(out, "#define {} {read}", glsl_name(param));
        }
        let _ = writeln!(out, "vec2 spatial_at_{n};");
        let _ = writeln!(out, "#define apply {n}_apply");
        let _ = writeln!(
            out,
            "#define SPATIAL_IN(p) {input}(clamp((p), spatial_at_{n} - {r}.0, spatial_at_{n} + {r}.0))",
            r = p.reach,
        );
        let _ = writeln!(out, "#line 1 {}", k.saturating_add(1));
        out.push_str(&p.code);
        if !p.code.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("#undef SPATIAL_IN\n#undef apply\n");
        for (param, _) in &p.params {
            let _ = writeln!(out, "#undef {}", glsl_name(param));
        }
        let _ = writeln!(
            out,
            "vec4 spatial_piece_{n}(vec2 at) {{\n    spatial_at_{n} = at;\n    return {n}_apply(at);\n}}"
        );
        input = format!("spatial_piece_{n}");
    }
    let _ = writeln!(
        out,
        "vec4 spatial_step(ivec2 t) {{\n    return {input}(vec2(t + spatial_tile.xy) + 0.5);\n}}"
    );
    out
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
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

    #[test]
    fn a_chain_sums_the_reach_multiplies_the_reads_and_holds_the_caps() {
        // scanlines then sharpen: reach 1 pixel, read 5
        let c = Chain::new(vec![piece("scanlines", 0, 1), piece("sharpen", 1, 5)]).unwrap();
        assert_eq!((c.reach(), c.reads()), (1, 5));
        assert!(Chain::new(vec![piece("a", 128, 1), piece("b", 128, 1)]).is_ok());
        assert!(Chain::new(vec![piece("a", 128, 1), piece("b", 129, 1)]).is_err());
        assert!(Chain::new(vec![piece("a", 0, 5), piece("b", 0, 5)]).is_ok());
        assert!(Chain::new(vec![piece("a", 0, 5), piece("b", 0, 6)]).is_err());
        assert!(Chain::new(vec![piece("a", u32::MAX, 1), piece("b", u32::MAX, 1)]).is_err());
        assert!(Chain::new(Vec::new()).is_err());
        assert!(Chain::new(vec![piece("a", 0, 1), piece("a", 0, 1)]).is_err());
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
        let inputs: Vec<(&str, InputKind)> = c.inputs().map(|i| (i.name, i.kind)).collect();
        assert_eq!(
            inputs,
            [
                ("crt_mask_strength", InputKind::Float),
                ("crt_mask_pitch_x", InputKind::IVec4),
                ("crt_mask_kind", InputKind::IVec4),
                ("crt_mask_lit", InputKind::IVec4),
                ("crt_mask_tint", InputKind::Vec4),
            ]
        );
        let glsl = c.glsl();
        for line in [
            "uniform float crt_mask_strength;",
            "#define strength (crt_mask_strength)",
            "uniform ivec4 crt_mask_pitch_x;",
            "#define pitch_x (crt_mask_pitch_x.x)",
            "#define lit (crt_mask_lit.x != 0)",
            "uniform vec4 crt_mask_tint;",
            "#define tint (crt_mask_tint.rgb)",
            "#define apply crt_mask_apply",
            "#undef strength",
            "#undef apply",
        ] {
            assert!(glsl.lines().any(|l| l == line), "{line} in\n{glsl}");
        }
        let values: Vec<String> = c.values().map(|(n, v)| format!("{n} {v:?}")).collect();
        assert_eq!(values[1], "crt_mask_pitch_x IVec4([3, 0, 0, 0])");
        assert_eq!(values[3], "crt_mask_lit IVec4([1, 0, 0, 0])");
        assert_eq!(values[4], "crt_mask_tint Vec4([1.0, 0.0, 0.2, 1.0])");
    }

    #[test]
    fn each_piece_reads_the_one_before_within_its_own_reach() {
        let c = Chain::new(vec![piece("first", 2, 1), piece("second", 0, 1)]).unwrap();
        let glsl = c.glsl();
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
    }
}
