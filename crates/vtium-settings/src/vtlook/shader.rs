//! The shader file reader: a spatial filter's `NAME.vtshader` file, its
//! header read into the filter's declaration, and the lookup that finds
//! the file a vtlook's `[spatial NAME]` section names.
//!
//! A spatial filter is a piece of GLSL ES 3.00 in a file of its own,
//! whose name is the filter's name: `mask.vtshader` is `[spatial mask]`
//! in a vtlook. The file starts with a header, every line before the
//! first line of code. Besides blank lines and `//` comments, each header
//! line is a `#pragma vtium` line or libretro's `#pragma parameter` line,
//! and the GLSL compiler ignores both, so the file stays plain GLSL. The
//! header says, in this order of importance:
//!
//! - `#pragma vtium shader 1`, the format's version, which comes first;
//! - `#pragma vtium help "TEXT"` and `#pragma vtium license ID`, each at
//!   most once;
//! - `#pragma vtium reach EXPR`, how many pixels away from the pixel it
//!   writes the shader reads, as an expression of whole numbers, the
//!   parameters, `width` and `height`, with `+ - * /`, parentheses, `min`
//!   and `max`;
//! - `#pragma vtium reads N`, how many texels it reads for each pixel,
//!   from 1 to 25;
//! - `#pragma vtium requires KEY VALUE`, a display requirement of the
//!   kind a vtlook's `[requires]` section sets;
//! - `#pragma vtium param NAME KIND RANGE DEFAULT "HELP"`, a parameter of
//!   the kinds a vtlook sets: `number MIN MAX`, `integer MIN MAX`,
//!   `color`, `choice A,B,C` or `on/off`, with `-` for no default;
//! - `#pragma parameter ID "LABEL" DEFAULT MIN MAX [STEP]`, libretro's
//!   line as written, a number parameter named ID in lower case with `_`
//!   written `-`;
//! - `#pragma vtium time` and `#pragma vtium feedback`, each at most once
//!   and with no argument, for a shader that reads the time or its
//!   previous frame.
//!
//! The code defines `vec4 apply(vec2 at)`. The reader makes three checks
//! of the code by its words alone, before the GPU's compiler sees it: the
//! code defines `apply`, it calls `SPATIAL_IN` and `SPATIAL_SMOOTH` no
//! more often than the declared reads, and each `for` loop it holds is
//! bounded by a constant, with no `while` or `do` loop. These checks see
//! only what the text spells out: a call inside a loop or a helper
//! counts once, and a macro can hide a call. They refuse what is plainly
//! wrong, and the checker that parses a shader and counts its reads
//! through every loop and call comes later, in a process of its own.
//!
//! The reader reads every line whatever comes before it, so a check names
//! every fault the file holds, each with the line it is on and what the
//! reader found there and needs. Each is an error of the checking stage.
//!
//! vtium looks a shader up in two folders, the administrator's,
//! [`SHADERS`](super::SHADERS), and then the package's, [`PACKAGE_SHADERS`](super::PACKAGE_SHADERS).
//! In each folder it looks for `NAME.vtshader` and then `NAME.glsl`, a
//! shader written for the terminal Ghostty, which [`super::ghostty`]
//! reads without a header and without a check. vtium reads a file only
//! when it is active: the batch lists it, and it passes the trust
//! rule every resource passes, which [`crate::cullet`] checks on the
//! descriptor vtium then reads from. A file the batch does not list is no
//! candidate, so an inactive copy in the administrator's folder leaves the
//! package's file in use. A listed file that fails the trust rule, is
//! larger than [`SHADER_FILE_MAX`](crate::vtlook::SHADER_FILE_MAX) or
//! cannot be read is an error of the reading stage.
//!
//! References:
//! - ADR-1304 D14: the shader file's grammar, and the report of each fault.
//! - ADR-1304 D15: the folders, the administrator's first, the name taken from the file's name, the header's lines, and the checks of reach and reads.
//! - ADR-1304 D15, the maintainer's decision of 2026-11-30: both folders are read, under the trust rule a font passes, and the batch lists the shader.
//! - ADR-1304 D1: a spatial filter's declaration comes from its shader file's header.
//! - ADR-1304 D3: the caps of 25 reads and of a reach of 256 pixels.
//! - ADR-1205 D4: the trust rule and the batch, one gate for every resource.
//! - ADR-1304 D20: `NAME.glsl`, a shader in Ghostty's dialect, after `NAME.vtshader` in each folder.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use vtium_render::filter::{self, Declaration, Fixed, Given, Kind, Layer, Param};

use super::cube::{Fault, Faults};
use super::ghostty::{GHOSTTY_SUFFIX, read_ghostty};
use super::read::{Value, integer, number};
use super::report::quoted;
use super::requires::{KEYS, Requires, list, needs as requires_needs};
use crate::bounds::{ERRORS_MAX, SHADER_FILE_MAX};

mod words;
use crate::cullet::Check;
use crate::cullet::Gate;
use crate::split::BOM;

/// The suffix of a shader file's name in vtium's own format.
pub const SHADER_SUFFIX: &str = ".vtshader";

/// The most texels a shader may read for each pixel it writes, D3's cap
/// on one pass.
///
/// References:
/// - ADR-1304 D3: the cap of 25 reads a pass, a starting value the maintainer revisits.
const READS_MAX: u32 = 25;

/// The most words, numbers and signs a reach expression may hold. The
/// reach of the first filters takes about 20, and the bound keeps the
/// expression's tree, which is evaluated by recursion, shallow.
const REACH_TOKENS_MAX: usize = 64;

/// The keywords a `#pragma vtium` line may hold, in the order a fault
/// lists them.
const KEYWORDS: [&str; 9] = [
    "shader", "help", "license", "reach", "reads", "requires", "param", "time", "feedback",
];

/// The kind of a shader's parameter, with its range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParamKind {
    /// A decimal with at most four digits after the point, from `min` to
    /// `max` inclusive.
    Number { min: Fixed, max: Fixed },
    /// A whole number from `min` to `max` inclusive.
    Integer { min: i64, max: i64 },
    /// A color, `r,g,b`.
    Color,
    /// One word of the list, which the shader reads as its place in the
    /// list.
    Choice(Vec<String>),
    /// `yes` or `no`.
    Switch,
}

/// A shader's parameter's default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamDefault {
    Number(Fixed),
    Integer(i64),
    Color([u8; 3]),
    /// The place of the word in the choice's list, from 0.
    Choice(usize),
    Switch(bool),
}

/// One parameter a shader's header declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShaderParam {
    /// Lowercase letters, digits and `-`, unique in the file.
    pub name: String,
    pub kind: ParamKind,
    /// `None` when a vtlook must set it.
    pub default: Option<ParamDefault>,
    pub help: String,
    /// A libretro parameter's step, a hint for an editor.
    pub step: Option<Fixed>,
    /// The header line that declares it.
    pub line: usize,
}

/// The language a shader file is written in, which its suffix says.
///
/// References:
/// - ADR-1304 D20: a `.glsl` file is in Ghostty's dialect, and a `.vtshader` file in vtium's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    /// vtium's own, a `.vtshader` file: GLSL ES 3.00 that defines
    /// `apply`, after a header of `#pragma vtium` lines.
    Vtium,
    /// Ghostty's, a `.glsl` file: GLSL that defines `mainImage`, which
    /// vtium compiles after the translation of [`super::translate`].
    Ghostty,
}

/// A shader file that reads cleanly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shader {
    /// The filter's name, the file's name without its suffix.
    pub name: String,
    pub file: PathBuf,
    /// The line of help, empty when the header gives none.
    pub help: String,
    /// The SPDX identifier the header names, `None` for a shader of
    /// unknown license.
    pub license: Option<String>,
    pub reach: Reach,
    /// How many texels it reads for each pixel it writes, from 1 to 25,
    /// or 0 for a shader in Ghostty's dialect, whose reads vtium does not
    /// count.
    pub reads: u32,
    /// The display requirements the shader adds to a vtlook that names
    /// it.
    pub requires: Requires,
    pub params: Vec<ShaderParam>,
    /// Whether its header declares that it reads the time. For a shader
    /// in Ghostty's dialect, false: its linked program's active uniforms
    /// say whether it reads the time.
    pub time: bool,
    /// Whether it reads its previous frame.
    pub feedback: bool,
    /// The whole file, header included, which the GLSL compiler reads as
    /// it is in vtium's dialect, and after the translation in Ghostty's.
    pub source: String,
    pub dialect: Dialect,
}

/// A shader's reach: how many pixels away from the pixel it writes it
/// reads, which may depend on its parameters and the frame's size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reach(Expr);

/// A reach expression's tree.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Expr {
    Whole(i128),
    /// A parameter, by its name.
    Name(String),
    Width,
    Height,
    /// `+`, `-`, `*`, `/`, `min` or `max` of two expressions.
    Op(char, Box<Expr>, Box<Expr>),
}

/// An exact fraction, `n / d` with `d` above 0, which a reach is worked
/// out in so that every machine gives the same whole pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ratio {
    n: i128,
    d: i128,
}

impl Ratio {
    fn new(n: i128, d: i128) -> Option<Ratio> {
        if d == 0 {
            return None;
        }
        let (n, d) = if d < 0 {
            (n.checked_neg()?, d.checked_neg()?)
        } else {
            (n, d)
        };
        let g = gcd(n.unsigned_abs(), d.unsigned_abs()).max(1);
        let g = i128::try_from(g).ok()?;
        Some(Ratio {
            n: n.checked_div(g)?,
            d: d.checked_div(g)?,
        })
    }

    fn whole(n: i128) -> Ratio {
        Ratio { n, d: 1 }
    }

    /// Whether `self` is less than `other`.
    fn less(self, other: Ratio) -> Option<bool> {
        Some(self.n.checked_mul(other.d)? < other.n.checked_mul(self.d)?)
    }

    fn apply(self, op: char, other: Ratio) -> Option<Ratio> {
        match op {
            '+' => Ratio::new(
                self.n
                    .checked_mul(other.d)?
                    .checked_add(other.n.checked_mul(self.d)?)?,
                self.d.checked_mul(other.d)?,
            ),
            '-' => Ratio::new(
                self.n
                    .checked_mul(other.d)?
                    .checked_sub(other.n.checked_mul(self.d)?)?,
                self.d.checked_mul(other.d)?,
            ),
            '*' => Ratio::new(self.n.checked_mul(other.n)?, self.d.checked_mul(other.d)?),
            '/' => Ratio::new(self.n.checked_mul(other.d)?, self.d.checked_mul(other.n)?),
            'm' => Some(if self.less(other)? { self } else { other }),
            'M' => Some(if self.less(other)? { other } else { self }),
            _ => None,
        }
    }
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a.checked_rem(b).unwrap_or(0);
        a = b;
        b = r;
    }
    a
}

impl Reach {
    /// The reach of the whole frame, `max(width, height)`, which lets a
    /// shader read any pixel of it.
    pub(super) fn whole_frame() -> Reach {
        Reach(Expr::Op('M', Box::new(Expr::Width), Box::new(Expr::Height)))
    }

    /// The reach in whole pixels, rounded up, for a frame `width` by
    /// `height` and the parameters' `values`, as a vtlook's filter holds
    /// them. `None` when the expression divides by zero, is negative, or
    /// passes what a `u32` holds, or names a value `values` lacks.
    pub fn pixels(&self, values: &[(&str, Value)], width: u32, height: u32) -> Option<u32> {
        let r = eval(&self.0, values, width, height)?;
        if r.n < 0 {
            return None;
        }
        let up = r.n.checked_add(r.d.checked_sub(1)?)?.checked_div(r.d)?;
        u32::try_from(up).ok()
    }
}

fn eval(e: &Expr, values: &[(&str, Value)], width: u32, height: u32) -> Option<Ratio> {
    match e {
        Expr::Whole(n) => Some(Ratio::whole(*n)),
        Expr::Width => Some(Ratio::whole(i128::from(width))),
        Expr::Height => Some(Ratio::whole(i128::from(height))),
        Expr::Name(name) => match values.iter().find(|(n, _)| n == name).map(|(_, v)| v)? {
            Value::Number(f) => Ratio::new(i128::from(f.0), i128::from(Fixed::ONE)),
            Value::Integer(i) => Some(Ratio::whole(i128::from(*i))),
            _ => None,
        },
        Expr::Op(op, a, b) => {
            eval(a, values, width, height)?.apply(*op, eval(b, values, width, height)?)
        }
    }
}

/// One word, number or sign of a reach expression.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Whole(i128),
    Name(String),
    Sign(char),
}

/// The tokens of a reach expression, `None` when it holds a character no
/// token has. A name is a letter followed by letters, digits, `-` and
/// `_`, with `_` read as `-`, so `pitch-x` and `pitch_x` are one name and
/// a subtraction needs spaces around its sign.
fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c == ' ' || c == '\t' {
            chars.next();
        } else if c.is_ascii_digit() {
            let mut n: i128 = 0;
            while let Some(d) = chars.peek().and_then(|c| c.to_digit(10)) {
                n = n.checked_mul(10)?.checked_add(i128::from(d))?;
                chars.next();
            }
            out.push(Token::Whole(n));
        } else if c.is_ascii_lowercase() {
            let mut name = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_' {
                    name.push(if c == '_' { '-' } else { c });
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(Token::Name(name));
        } else if "+-*/(),".contains(c) {
            out.push(Token::Sign(c));
            chars.next();
        } else {
            return None;
        }
    }
    Some(out)
}

/// A reach expression's parser, by recursive descent over its tokens.
struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn next(&mut self) -> Option<&Token> {
        let t = self.tokens.get(self.at);
        self.at = self.at.saturating_add(1);
        t
    }

    fn sign(&mut self, c: char) -> Option<()> {
        (self.next()? == &Token::Sign(c)).then_some(())
    }

    fn sum(&mut self) -> Option<Expr> {
        let mut e = self.product()?;
        while let Some(Token::Sign(op @ ('+' | '-'))) = self.peek() {
            let op = *op;
            self.next();
            e = Expr::Op(op, Box::new(e), Box::new(self.product()?));
        }
        Some(e)
    }

    fn product(&mut self) -> Option<Expr> {
        let mut e = self.factor()?;
        while let Some(Token::Sign(op @ ('*' | '/'))) = self.peek() {
            let op = *op;
            self.next();
            e = Expr::Op(op, Box::new(e), Box::new(self.factor()?));
        }
        Some(e)
    }

    fn factor(&mut self) -> Option<Expr> {
        match self.next()?.clone() {
            Token::Whole(n) => Some(Expr::Whole(n)),
            Token::Sign('(') => {
                let e = self.sum()?;
                self.sign(')')?;
                Some(e)
            }
            Token::Name(name) if (name == "min" || name == "max") => {
                self.sign('(')?;
                let a = self.sum()?;
                self.sign(',')?;
                let b = self.sum()?;
                self.sign(')')?;
                let op = if name == "min" { 'm' } else { 'M' };
                Some(Expr::Op(op, Box::new(a), Box::new(b)))
            }
            Token::Name(name) if name == "width" => Some(Expr::Width),
            Token::Name(name) if name == "height" => Some(Expr::Height),
            Token::Name(name) => Some(Expr::Name(name)),
            Token::Sign(_) => None,
        }
    }
}

/// The names of parameters a reach expression reads.
fn names(e: &Expr, out: &mut Vec<String>) {
    match e {
        Expr::Name(n) if !out.contains(n) => out.push(n.clone()),
        Expr::Op(_, a, b) => {
            names(a, out);
            names(b, out);
        }
        _ => {}
    }
}

/// The header's state while the reader reads it.
#[derive(Default)]
struct Header {
    /// The line of `#pragma vtium shader`, once read.
    shader: Option<usize>,
    /// Whether a known pragma line has come, so the version line's place
    /// is judged once.
    pragma: bool,
    /// Whether a pragma line came before the version line, a fault that
    /// also names the missing version line.
    before: bool,
    help: Option<(usize, String)>,
    license: Option<(usize, String)>,
    /// The reach's line, its text and its tree.
    reach: Option<(usize, String, Option<Expr>)>,
    reads: Option<(usize, u32)>,
    requires: Requires,
    /// Each requirement key read, with its line.
    required: Vec<(&'static str, usize)>,
    params: Vec<ShaderParam>,
    time: Option<usize>,
    feedback: Option<usize>,
    /// The header's last line.
    end: usize,
}

/// The reader's state while it reads one shader file.
#[derive(Default)]
struct Reader {
    faults: Vec<Fault>,
}

impl Reader {
    fn fault(&mut self, line: Option<usize>, message: String) {
        self.faults.push(Fault { line, message });
    }

    /// The faults in line order, the first [`ERRORS_MAX`] kept and the
    /// rest counted, a fault about the file as a whole first.
    fn faults(mut self) -> Faults {
        self.faults.sort_by_key(|f| f.line.unwrap_or(0));
        let more = self.faults.len().saturating_sub(ERRORS_MAX);
        self.faults.truncate(ERRORS_MAX);
        Faults {
            faults: self.faults,
            more,
        }
    }
}

/// A pragma line's word and the text after it: `#pragma vtium reach 1`
/// gives `("vtium", "reach 1")`. `None` for any other line.
fn pragma(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix('#')?.trim_start_matches([' ', '\t']);
    let rest = rest.strip_prefix("pragma")?;
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    let rest = rest.trim_matches([' ', '\t']);
    let (word, after) = rest.split_once([' ', '\t']).unwrap_or((rest, ""));
    Some((word, after.trim_matches([' ', '\t'])))
}

/// A quoted string at the start of `text`, `"..."` holding `\"` and `\\`,
/// and the text after it. `None` when `text` holds no well-formed string.
fn string(text: &str) -> Option<(String, &str)> {
    let mut chars = text.strip_prefix('"')?.char_indices();
    let mut out = String::new();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((out, text.get(i.saturating_add(2)..)?)),
            '\\' => match chars.next()?.1 {
                e @ ('"' | '\\') => out.push(e),
                _ => return None,
            },
            _ => out.push(c),
        }
    }
    None
}

/// Whether `text` is an SPDX license identifier or expression: one or
/// more words of letters, digits, `.`, `+`, `-` and parentheses.
fn spdx(text: &str) -> bool {
    !text.is_empty()
        && text.chars().any(|c| c.is_ascii_alphanumeric())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".+-() ".contains(c))
}

/// Reads the shader `name`'s file `file`, whose bytes are `bytes`. `Err`
/// holds the first faults in the file's order and counts the rest.
pub fn read_shader(name: &str, file: &Path, bytes: &[u8]) -> Result<Shader, Faults> {
    let mut r = Reader::default();
    let mut h = Header::default();
    let bytes = bytes.strip_prefix(BOM).unwrap_or(bytes);
    // the lines of code, numbered, with every header line taken out
    let mut code: Vec<(usize, &str)> = Vec::new();
    let mut last = 0_usize;
    let mut pieces = bytes.split(|&b| b == b'\n').peekable();
    while let Some(raw) = pieces.next() {
        // the empty piece after the last line's newline is no line
        if raw.is_empty() && pieces.peek().is_none() {
            break;
        }
        last = last.saturating_add(1);
        let n = last;
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        let Ok(text) = std::str::from_utf8(raw) else {
            r.fault(Some(n), words::LINE_NOT_UTF8.to_owned());
            continue;
        };
        if text.chars().any(|c| c.is_control() && c != '\t') {
            r.fault(Some(n), words::LINE_CONTROL.to_owned());
            continue;
        }
        if !code.is_empty() {
            code.push((n, text));
            continue;
        }
        let line = text.trim_matches([' ', '\t']);
        if line.is_empty() || line.starts_with("//") {
            h.end = n;
            continue;
        }
        match pragma(line) {
            Some(("vtium", rest)) => {
                h.end = n;
                header_line(&mut r, &mut h, n, rest);
            }
            Some(("parameter", rest)) => {
                h.end = n;
                if !h.pragma {
                    before_version(&mut r, &mut h, n, "#pragma parameter"); // not on screen: the file's own syntax, which a message quotes
                }
                libretro(&mut r, &mut h, n, rest);
            }
            _ => code.push((n, text)),
        }
    }
    header_end(&mut r, &h);
    let source = String::from_utf8_lossy(bytes).into_owned();
    let reach = match &h.reach {
        Some((_, _, Some(e))) => Some(Reach(e.clone())),
        _ => None,
    };
    code_checks(&mut r, &h, &code);
    match (r.faults.is_empty(), reach, h.reads) {
        (true, Some(reach), Some((_, reads))) => Ok(Shader {
            name: name.to_owned(),
            file: file.to_path_buf(),
            help: h.help.map(|(_, s)| s).unwrap_or_default(),
            license: h.license.map(|(_, s)| s),
            reach,
            reads,
            requires: h.requires,
            params: h.params,
            time: h.time.is_some(),
            feedback: h.feedback.is_some(),
            source,
            dialect: Dialect::Vtium,
        }),
        _ => {
            if r.faults.is_empty() {
                // the faults above name every way a reach or reads can be
                // missing, so this is never reached
                r.fault(None, words::SHADER_NO_REACH_OR_READS.to_owned());
            }
            Err(r.faults())
        }
    }
}

/// The fault of the first pragma line when it is not the version line,
/// named by `what`.
fn before_version(r: &mut Reader, h: &mut Header, n: usize, what: &str) {
    h.pragma = true;
    h.before = true;
    r.fault(Some(n), words::before_shader_line(quoted(what)));
}

/// The fault of a keyword written a second time.
fn again(r: &mut Reader, n: usize, what: &str, first: usize) {
    r.fault(Some(n), words::keyword_again(what, first));
}

/// Reads the `#pragma vtium` line `n`, whose text after `vtium` is `rest`.
fn header_line(r: &mut Reader, h: &mut Header, n: usize, rest: &str) {
    let (word, arg) = rest.split_once([' ', '\t']).unwrap_or((rest, ""));
    let arg = arg.trim_matches([' ', '\t']);
    let Some(&keyword) = KEYWORDS.iter().find(|k| **k == word) else {
        let found = if word.is_empty() {
            words::PRAGMA_EMPTY.to_owned()
        } else {
            format!("#pragma vtium {}", quoted(word)) // not on screen: the file's own syntax, which a message quotes
        };
        r.fault(Some(n), words::unknown_pragma(found, list(&KEYWORDS)));
        return;
    };
    if !h.pragma {
        if keyword == "shader" {
            h.pragma = true;
        } else {
            before_version(r, h, n, &format!("#pragma vtium {keyword}")); // not on screen: the file's own syntax, which a message quotes
        }
    }
    match keyword {
        "shader" => match h.shader {
            Some(first) => again(r, n, "#pragma vtium shader", first), // not on screen: the file's own syntax, which a message quotes
            None => {
                h.shader = Some(n);
                if arg != "1" {
                    r.fault(Some(n), words::bad_shader_version(quoted(arg)));
                }
            }
        },
        "help" => match (&h.help, string(arg)) {
            (Some((first, _)), _) => again(r, n, "#pragma vtium help", *first), // not on screen: the file's own syntax, which a message quotes
            (None, Some((text, after))) if after.trim_matches([' ', '\t']).is_empty() => {
                h.help = Some((n, text));
            }
            (None, _) => r.fault(Some(n), words::bad_help(quoted(arg))),
        },
        "license" => match &h.license {
            Some((first, _)) => again(r, n, "#pragma vtium license", *first), // not on screen: the file's own syntax, which a message quotes
            None if spdx(arg) => h.license = Some((n, arg.to_owned())),
            None => r.fault(Some(n), words::bad_license(quoted(arg))),
        },
        "reach" => match &h.reach {
            Some((first, _, _)) => again(r, n, "#pragma vtium reach", *first), // not on screen: the file's own syntax, which a message quotes
            None => {
                let tree = reach_tree(r, n, arg);
                h.reach = Some((n, arg.to_owned(), tree));
            }
        },
        "reads" => match h.reads {
            Some((first, _)) => again(r, n, "#pragma vtium reads", first), // not on screen: the file's own syntax, which a message quotes
            None => match integer(arg)
                .filter(|_| !arg.starts_with(['+', '-']))
                .and_then(|v| u32::try_from(v).ok())
                .filter(|v| (1..=READS_MAX).contains(v))
            {
                Some(v) => h.reads = Some((n, v)),
                None => {
                    // a reads line that is wrong still counts as given, so
                    // the header's end does not also call it missing
                    h.reads = Some((n, 1));
                    r.fault(Some(n), words::bad_reads(quoted(arg), READS_MAX));
                }
            },
        },
        "requires" => requires_line(r, h, n, arg),
        "param" => {
            if let Some(p) = param_line(r, h, n, arg) {
                h.params.push(p);
            }
        }
        _ => {
            // time and feedback: once, and with no argument
            let seen = if keyword == "time" {
                &mut h.time
            } else {
                &mut h.feedback
            };
            match *seen {
                Some(first) => again(r, n, &format!("#pragma vtium {keyword}"), first), // not on screen: the file's own syntax, which a message quotes
                None => {
                    *seen = Some(n);
                    if !arg.is_empty() {
                        r.fault(Some(n), words::pragma_takes_nothing(keyword, quoted(arg)));
                    }
                }
            }
        }
    }
}

/// The tree of the reach expression `text` on line `n`, `None` with a
/// fault when it does not parse.
fn reach_tree(r: &mut Reader, n: usize, text: &str) -> Option<Expr> {
    let bad = |r: &mut Reader| {
        r.fault(Some(n), words::bad_reach(quoted(text)));
    };
    let Some(tokens) = tokens(text) else {
        bad(r);
        return None;
    };
    if tokens.len() > REACH_TOKENS_MAX {
        r.fault(
            Some(n),
            words::reach_too_long(tokens.len(), REACH_TOKENS_MAX),
        );
        return None;
    }
    let mut p = Parser {
        tokens: &tokens,
        at: 0,
    };
    match p.sum() {
        Some(e) if p.at == tokens.len() => Some(e),
        _ => {
            bad(r);
            None
        }
    }
}

/// Reads a `#pragma vtium requires KEY VALUE` line.
fn requires_line(r: &mut Reader, h: &mut Header, n: usize, arg: &str) {
    let words: Vec<&str> = arg.split([' ', '\t']).filter(|w| !w.is_empty()).collect();
    let [key, value] = words.as_slice() else {
        r.fault(Some(n), words::bad_requires(quoted(arg)));
        return;
    };
    let Some(&key) = KEYS.iter().find(|k| *k == key) else {
        r.fault(Some(n), words::unknown_requires(quoted(key), list(&KEYS)));
        return;
    };
    if let Some((_, first)) = h.required.iter().find(|(k, _)| *k == key) {
        again(r, n, &format!("requires {key}"), *first); // not on screen: the file's own syntax, which a message quotes
        return;
    }
    match h.requires.set(key, value) {
        Ok(()) => h.required.push((key, n)),
        Err(_) => r.fault(
            Some(n),
            words::bad_requires_value(key, quoted(value), requires_needs(key)),
        ),
    }
}

/// Reads a `#pragma vtium param` line's text after `param`, `arg`.
fn param_line(r: &mut Reader, h: &Header, n: usize, arg: &str) -> Option<ShaderParam> {
    let (spec, help) = match arg.find('"') {
        Some(at) => (
            arg.get(..at).unwrap_or_default(),
            arg.get(at..).unwrap_or_default(),
        ),
        None => (arg, ""),
    };
    let spec = spec.trim_matches([' ', '\t']);
    let found = format!("param {}", quoted(spec)); // not on screen: the file's own syntax, which a message quotes
    let shape = |r: &mut Reader| {
        r.fault(Some(n), words::bad_param(&found));
    };
    let Some((help, after)) = string(help) else {
        shape(r);
        return None;
    };
    if !after.trim_matches([' ', '\t']).is_empty() {
        shape(r);
        return None;
    }
    let words: Vec<&str> = spec.split([' ', '\t']).filter(|w| !w.is_empty()).collect();
    let (name, kind, range, default) = match words.as_slice() {
        [name, kind @ ("number" | "integer"), min, max, default] => {
            (*name, *kind, vec![*min, *max], *default)
        }
        [name, "choice", choices, default] => (*name, "choice", vec![*choices], *default),
        [name, kind @ ("color" | "on/off"), default] => (*name, *kind, Vec::new(), *default),
        [_, kind, ..] if !["number", "integer", "choice", "color", "on/off"].contains(kind) => {
            r.fault(Some(n), words::bad_param_kind(found, quoted(kind)));
            return None;
        }
        _ => {
            shape(r);
            return None;
        }
    };
    if !named(r, h, n, &found, name) {
        return None;
    }
    let kind = match (kind, range.as_slice()) {
        ("number", [min, max]) => match (number(min), number(max)) {
            (Some(min), Some(max)) if min <= max => ParamKind::Number { min, max },
            (Some(_), Some(_)) => return out_of_order(r, n, &found),
            _ => {
                r.fault(Some(n), words::bad_number_range(found));
                return None;
            }
        },
        ("integer", [min, max]) => match (integer(min), integer(max)) {
            (Some(min), Some(max)) if min <= max => ParamKind::Integer { min, max },
            (Some(_), Some(_)) => return out_of_order(r, n, &found),
            _ => {
                r.fault(Some(n), words::bad_integer_range(found));
                return None;
            }
        },
        ("choice", [choices]) => {
            let words: Vec<&str> = choices.split(',').collect();
            let unique = words
                .iter()
                .enumerate()
                .all(|(i, w)| !words.iter().take(i).any(|v| v == w));
            if !words.iter().all(|w| filter::good_name(w)) || !unique {
                r.fault(Some(n), words::bad_choices(found));
                return None;
            }
            ParamKind::Choice(words.iter().map(|w| (*w).to_owned()).collect())
        }
        ("color", _) => ParamKind::Color,
        _ => ParamKind::Switch,
    };
    let default = if default == "-" {
        None
    } else {
        let Some(given) = default_of(&kind, default) else {
            r.fault(
                Some(n),
                words::bad_param_default(found, default_needs(&kind)),
            );
            return None;
        };
        Some(given)
    };
    Some(ShaderParam {
        name: name.to_owned(),
        kind,
        default,
        help,
        step: None,
        line: n,
    })
}

/// Whether `name`, on line `n`, is a parameter's name the header has not
/// declared yet, with a fault when it is not.
fn named(r: &mut Reader, h: &Header, n: usize, found: &str, name: &str) -> bool {
    if !filter::good_name(name) {
        r.fault(Some(n), words::bad_param_name(found));
        return false;
    }
    if let Some(first) = h.params.iter().find(|p| p.name == name) {
        r.fault(Some(n), words::param_again(quoted(name), first.line));
        return false;
    }
    true
}

fn out_of_order<T>(r: &mut Reader, n: usize, found: &str) -> Option<T> {
    r.fault(Some(n), words::param_min_past_max(found));
    None
}

/// The default `text` of a parameter of kind `kind`, `None` when it is
/// not of the kind or lies outside its range.
fn default_of(kind: &ParamKind, text: &str) -> Option<ParamDefault> {
    match kind {
        ParamKind::Number { min, max } => number(text)
            .filter(|v| (min..=max).contains(&v))
            .map(ParamDefault::Number),
        ParamKind::Integer { min, max } => integer(text)
            .filter(|v| (min..=max).contains(&v))
            .map(ParamDefault::Integer),
        ParamKind::Color => {
            let mut channels = text.split(',').map(|c| {
                c.bytes()
                    .all(|b| b.is_ascii_digit())
                    .then(|| c.parse::<u8>().ok())
                    .flatten()
            });
            let rgb = [channels.next()??, channels.next()??, channels.next()??];
            channels
                .next()
                .is_none()
                .then_some(ParamDefault::Color(rgb))
        }
        ParamKind::Choice(words) => words
            .iter()
            .position(|w| w == text)
            .map(ParamDefault::Choice),
        ParamKind::Switch => match text {
            "yes" => Some(ParamDefault::Switch(true)),
            "no" => Some(ParamDefault::Switch(false)),
            _ => None,
        },
    }
}

/// What a default of kind `kind` needs, as a fault says it.
fn default_needs(kind: &ParamKind) -> String {
    match kind {
        ParamKind::Number { min, max } => words::default_number(min, max),
        ParamKind::Integer { min, max } => words::default_integer(min, max),
        ParamKind::Color => words::DEFAULT_COLOR.to_owned(),
        ParamKind::Choice(words) => {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            words::default_choice(list(&words))
        }
        ParamKind::Switch => words::DEFAULT_SWITCH.to_owned(),
    }
}

/// Reads libretro's `#pragma parameter` line's text after `parameter`.
fn libretro(r: &mut Reader, h: &mut Header, n: usize, arg: &str) {
    let found = format!("#pragma parameter {}", quoted(arg)); // not on screen: the file's own syntax, which a message quotes
    let shape = |r: &mut Reader| {
        r.fault(Some(n), words::bad_libretro(&found));
    };
    let (id, rest) = arg.split_once([' ', '\t']).unwrap_or((arg, ""));
    let Some((label, rest)) = string(rest.trim_start_matches([' ', '\t'])) else {
        shape(r);
        return;
    };
    let numbers: Vec<&str> = rest.split([' ', '\t']).filter(|w| !w.is_empty()).collect();
    let (default, min, max, step) = match numbers.as_slice() {
        [default, min, max] => (*default, *min, *max, None),
        [default, min, max, step] => (*default, *min, *max, Some(*step)),
        _ => {
            shape(r);
            return;
        }
    };
    let name = id.to_ascii_lowercase().replace('_', "-");
    if !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        r.fault(Some(n), words::bad_libretro_id(found));
        return;
    }
    if !named(r, h, n, &found, &name) {
        return;
    }
    let (Some(default), Some(min), Some(max)) = (number(default), number(min), number(max)) else {
        r.fault(Some(n), words::bad_libretro_numbers(found));
        return;
    };
    let step = match step.map(number) {
        Some(Some(s)) => Some(s),
        Some(None) => {
            r.fault(Some(n), words::bad_libretro_step(found));
            return;
        }
        None => None,
    };
    if min > max {
        r.fault(Some(n), words::libretro_min_past_max(found));
        return;
    }
    if !(min..=max).contains(&default) {
        r.fault(Some(n), words::libretro_default_range(found, min, max));
        return;
    }
    h.params.push(ShaderParam {
        name,
        kind: ParamKind::Number { min, max },
        default: Some(ParamDefault::Number(default)),
        help: label,
        step,
        line: n,
    });
}

/// The faults the header's end shows: a missing version line, reach or
/// reads, and a reach that names something it may not.
fn header_end(r: &mut Reader, h: &Header) {
    let end = Some(h.end.max(1));
    if h.shader.is_none() && !h.before {
        r.fault(end, words::NO_SHADER_LINE.to_owned());
    }
    match &h.reach {
        None => r.fault(end, words::NO_REACH_LINE.to_owned()),
        Some((n, text, Some(tree))) => {
            let mut read = Vec::new();
            names(tree, &mut read);
            for name in read {
                match h.params.iter().find(|p| p.name == name) {
                    None => r.fault(
                        Some(*n),
                        words::reach_names_choice(quoted(text), quoted(&name)),
                    ),
                    Some(p)
                        if !matches!(
                            p.kind,
                            ParamKind::Number { .. } | ParamKind::Integer { .. }
                        ) =>
                    {
                        r.fault(
                            Some(*n),
                            words::reach_names_other(quoted(text), quoted(&name)),
                        );
                    }
                    Some(_) => {}
                }
            }
        }
        Some(_) => {}
    }
    if h.reads.is_none() {
        r.fault(end, words::NO_READS_LINE.to_owned());
    }
}

/// One word, number or sign of the code, with its line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Word<'a> {
    Name(&'a str),
    Number(&'a str),
    Sign(char),
}

/// The words of the code's lines, each with its line, comments left out.
fn words<'a>(code: &[(usize, &'a str)]) -> Vec<(usize, Word<'a>)> {
    let mut out = Vec::new();
    let mut in_comment = false;
    for &(n, text) in code {
        let mut rest = text;
        loop {
            if in_comment {
                match rest.find("*/") {
                    Some(at) => {
                        rest = rest.get(at.saturating_add(2)..).unwrap_or_default();
                        in_comment = false;
                    }
                    None => break,
                }
            }
            rest = rest.trim_start();
            let Some(c) = rest.chars().next() else {
                break;
            };
            if rest.starts_with("//") {
                break;
            }
            if rest.starts_with("/*") {
                in_comment = true;
                rest = rest.get(2..).unwrap_or_default();
                continue;
            }
            let len = if c.is_ascii_alphabetic() || c == '_' {
                rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(rest.len())
            } else if c.is_ascii_digit()
                || (c == '.'
                    && rest
                        .get(1..2)
                        .is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit())))
            {
                rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
                    .unwrap_or(rest.len())
            } else {
                c.len_utf8()
            };
            let word = rest.get(..len).unwrap_or_default();
            rest = rest.get(len..).unwrap_or_default();
            let w = if c.is_ascii_alphabetic() || c == '_' {
                Word::Name(word)
            } else if c.is_ascii_digit() || c == '.' && word.len() > 1 {
                Word::Number(word)
            } else {
                Word::Sign(c)
            };
            out.push((n, w));
        }
    }
    out
}

/// The checks of the code by its words: a `#pragma vtium` or `#pragma
/// parameter` line after the header, the `apply` function, the reads,
/// and the loops.
fn code_checks(r: &mut Reader, h: &Header, code: &[(usize, &str)]) {
    let words = words(code);
    let at = |i: usize| words.get(i).map(|(_, w)| *w);
    let line_of = |i: usize| words.get(i).map(|(n, _)| *n);
    // a directive is a # that starts its line
    let mut apply = false;
    let mut calls = 0_u32;
    let mut past: Option<usize> = None;
    let mut smooth = false;
    let mut doing = 0_usize;
    let constants = constants(&words);
    for (i, &(n, w)) in words.iter().enumerate() {
        let first_on_line = i == 0 || line_of(i.saturating_sub(1)) != Some(n);
        match w {
            Word::Sign('#') if first_on_line => {
                if let (
                    Some(Word::Name("pragma")),
                    Some(Word::Name(which @ ("vtium" | "parameter"))),
                ) = (at(i.saturating_add(1)), at(i.saturating_add(2)))
                {
                    let what = match (which, at(i.saturating_add(3))) {
                        ("vtium", Some(Word::Name(k))) => format!("#pragma vtium {}", quoted(k)), // not on screen: the file's own syntax, which a message quotes
                        _ => format!("#pragma {which}"), // not on screen: the file's own syntax, which a message quotes
                    };
                    r.fault(Some(n), words::pragma_after_code(what));
                }
            }
            Word::Name("apply")
                if !apply
                    && i > 0
                    && at(i.saturating_sub(1)) == Some(Word::Name("vec4"))
                    && apply_args(&words, i.saturating_add(1)) =>
            {
                apply = true;
            }
            Word::Name(name @ ("SPATIAL_IN" | "SPATIAL_SMOOTH"))
                if at(i.saturating_add(1)) == Some(Word::Sign('(')) =>
            {
                calls = calls.saturating_add(1);
                smooth |= name == "SPATIAL_SMOOTH";
                if past.is_none() && h.reads.is_some_and(|(_, reads)| calls > reads) {
                    past = Some(n);
                }
            }
            Word::Name("for") if at(i.saturating_add(1)) == Some(Word::Sign('(')) => {
                if let Some(bound) = for_bound(&words, i.saturating_add(1), &constants) {
                    r.fault(Some(n), words::loop_unbounded(bound));
                }
            }
            Word::Name("do") => {
                doing = doing.saturating_add(1);
                r.fault(Some(n), words::DO_LOOP.to_owned());
            }
            Word::Name("while") => {
                if doing > 0 && i > 0 && at(i.saturating_sub(1)) == Some(Word::Sign('}')) {
                    // the end of a do loop, already named
                    doing = doing.saturating_sub(1);
                } else {
                    r.fault(Some(n), words::WHILE_LOOP.to_owned());
                }
            }
            _ => {}
        }
    }
    if let (Some(line), Some((_, reads))) = (past, h.reads) {
        let what = if smooth {
            words::CALLS_IN_AND_SMOOTH
        } else {
            words::CALLS_IN
        };
        r.fault(Some(line), words::too_many_reads(calls, what, reads));
    }
    if !apply {
        r.fault(Some(h.end.max(1)), words::NO_APPLY.to_owned());
    }
}

/// The precision qualifiers a parameter's type may carry.
const PRECISION: [&str; 3] = ["highp", "mediump", "lowp"];

/// Whether the words from `i` are `(vec2 NAME) {`, with an optional `in`
/// and precision qualifier before `vec2`: the parameters and body of
/// `apply`'s definition.
fn apply_args(words: &[(usize, Word)], i: usize) -> bool {
    let mut rest = words.iter().skip(i).map(|(_, w)| *w);
    if rest.next() != Some(Word::Sign('(')) {
        return false;
    }
    let mut w = rest.next();
    if w == Some(Word::Name("in")) {
        w = rest.next();
    }
    if matches!(w, Some(Word::Name(p)) if PRECISION.contains(&p)) {
        w = rest.next();
    }
    w == Some(Word::Name("vec2"))
        && matches!(rest.next(), Some(Word::Name(_)))
        && rest.next() == Some(Word::Sign(')'))
        && rest.next() == Some(Word::Sign('{'))
}

/// The names the code declares as constants: `const TYPE NAME =`, with an
/// optional precision qualifier, and `#define NAME NUMBER`.
fn constants<'a>(words: &[(usize, Word<'a>)]) -> Vec<&'a str> {
    let mut out = Vec::new();
    let w: Vec<Word> = words.iter().map(|(_, w)| *w).collect();
    for (i, pair) in w.windows(2).enumerate() {
        match pair {
            [Word::Name("const"), _] => {
                let mut rest = w.iter().skip(i.saturating_add(1));
                let mut ty = rest.next();
                if matches!(ty, Some(Word::Name(p)) if PRECISION.contains(p)) {
                    ty = rest.next();
                }
                if let (Some(Word::Name(_)), Some(Word::Name(name)), Some(Word::Sign('='))) =
                    (ty, rest.next(), rest.next())
                {
                    out.push(*name);
                }
            }
            [Word::Sign('#'), Word::Name("define")] => {
                let same = |k: usize| words.get(k).map(|(n, _)| *n);
                let line = same(i);
                if let (Some(Word::Name(name)), Some(Word::Number(_))) =
                    (w.get(i.saturating_add(2)), w.get(i.saturating_add(3)))
                    && same(i.saturating_add(3)) == line
                    && same(i.saturating_add(4)) != line
                {
                    out.push(*name);
                }
            }
            _ => {}
        }
    }
    out
}

/// The type names a bound may convert a constant with, as `float(4)`.
const CONVERSIONS: [&str; 3] = ["int", "uint", "float"];

/// What bounds the `for` loop whose `(` is the word at `i` when it is not
/// a constant, as a fault names it: the first name in its condition that
/// is neither the loop's own counter nor a constant, or the condition as
/// written. `None` when a constant bounds it.
fn for_bound(words: &[(usize, Word)], i: usize, constants: &[&str]) -> Option<String> {
    // the words between the parentheses, split at the semicolons
    let mut parts: Vec<Vec<Word>> = vec![Vec::new()];
    let mut depth = 0_usize;
    for (_, w) in words.iter().skip(i.saturating_add(1)) {
        match w {
            Word::Sign('(') => depth = depth.saturating_add(1),
            Word::Sign(')') if depth == 0 => break,
            Word::Sign(')') => depth = depth.saturating_sub(1),
            Word::Sign(';') if depth == 0 => {
                parts.push(Vec::new());
                continue;
            }
            _ => {}
        }
        if let Some(part) = parts.last_mut() {
            part.push(*w);
        }
    }
    let written = |ws: &[Word]| {
        let text: Vec<String> = ws
            .iter()
            .map(|w| match w {
                Word::Name(s) | Word::Number(s) => (*s).to_owned(),
                Word::Sign(c) => c.to_string(),
            })
            .collect();
        quoted(&text.join(" "))
    };
    let [init, cond, _step] = parts.as_slice() else {
        return Some(words::NO_CONDITION.to_owned());
    };
    if cond.is_empty() {
        return Some(words::NO_CONDITION.to_owned());
    }
    // the counter: the last name before the first = of the start
    let counter = init
        .iter()
        .take_while(|w| **w != Word::Sign('='))
        .filter_map(|w| match w {
            Word::Name(s) => Some(*s),
            _ => None,
        })
        .last();
    let other = cond.iter().find_map(|w| match w {
        Word::Name(s)
            if Some(*s) != counter && !constants.contains(s) && !CONVERSIONS.contains(s) =>
        {
            Some(*s)
        }
        _ => None,
    });
    if let Some(name) = other {
        return Some(quoted(name));
    }
    let compares = cond
        .iter()
        .any(|w| matches!(w, Word::Sign('<' | '>' | '=' | '!')));
    let counted = counter.is_some_and(|c| cond.contains(&Word::Name(c)));
    (!compares || !counted).then(|| written(cond))
}

/// The declarations a shader's header has given, each kept for the rest
/// of the process by its whole text, so that every read of one header
/// gives the same declaration and a header read again costs nothing.
///
/// A vtlook's filter holds its declaration as `&'static`, as the color
/// filters' declarations built into vtium are, so the declaration of a
/// shader is kept for as long as vtium runs. It is small, its strings
/// bounded by the file's bound, and only a header vtium has not read
/// before adds one: a console reads its shaders at start and when its
/// configuration changes.
static KEPT: Mutex<BTreeMap<String, &'static Declaration>> = Mutex::new(BTreeMap::new());

impl Shader {
    /// The filter's declaration, which the vtlook reader checks a
    /// `[spatial NAME]` section's values against: the shader's name, its
    /// help and its parameters.
    pub fn declaration(&self) -> &'static Declaration {
        // the key holds every field, each apart by a character no field
        // holds, since a quoted string and a name hold no control
        // character
        let mut key = format!("{}\u{1f}{}", self.name, self.help);
        for p in &self.params {
            key.push_str(&format!(
                "\u{1e}{}\u{1f}{:?}\u{1f}{:?}\u{1f}{}",
                p.name, p.kind, p.default, p.help
            ));
        }
        let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(d) = kept.get(&key) {
            return d;
        }
        let d: &'static Declaration = Box::leak(Box::new(Declaration {
            name: leak(&self.name),
            layer: Layer::Spatial,
            help: leak(&self.help),
            params: Box::leak(
                self.params
                    .iter()
                    .map(param)
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
            ),
        }));
        kept.insert(key, d);
        d
    }
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_owned().into_boxed_str())
}

/// A shader's parameter as a declaration's parameter.
fn param(p: &ShaderParam) -> Param {
    let (kind, words) = match &p.kind {
        ParamKind::Number { min, max } => (
            Kind::Number {
                min: *min,
                max: *max,
            },
            &[][..],
        ),
        ParamKind::Integer { min, max } => (
            Kind::Integer {
                min: *min,
                max: *max,
            },
            &[][..],
        ),
        ParamKind::Color => (Kind::Color, &[][..]),
        ParamKind::Switch => (Kind::Switch, &[][..]),
        ParamKind::Choice(words) => {
            let words: &'static [&'static str] = Box::leak(
                words
                    .iter()
                    .map(|w| leak(w))
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
            );
            (Kind::Choice(words), words)
        }
    };
    let default = p.default.and_then(|d| match d {
        ParamDefault::Number(n) => Some(Given::Number(n)),
        ParamDefault::Integer(n) => Some(Given::Integer(n)),
        ParamDefault::Color(c) => Some(Given::Color(c)),
        ParamDefault::Choice(i) => words.get(i).map(|w| Given::Choice(w)),
        ParamDefault::Switch(b) => Some(Given::Switch(b)),
    });
    Param {
        name: leak(&p.name),
        kind,
        default,
        help: leak(&p.help),
    }
}

/// Where vtium looks for the shader files a vtlook names, and the gate a
/// shader file passes before vtium reads it: the folders, in the order
/// vtium looks in them, and the gate every resource passes, the batch and
/// the trust rule. vtium passes [`SHADERS`](super::SHADERS) and [`PACKAGE_SHADERS`](super::PACKAGE_SHADERS), and
/// the gate it read at the last login. A test passes fixtures of its own.
#[derive(Clone, Copy, Debug)]
pub struct Shaders<'a> {
    pub folders: &'a [&'a Path],
    pub gate: &'a Gate,
}

/// What looking up a shader found.
pub(super) enum Found {
    /// The shader read cleanly.
    Shader(Shader),
    /// A listed file vtium does not read: an error of the reading stage
    /// about the file `file`.
    Unread { file: PathBuf, message: String },
    /// A listed file that holds faults, of the checking stage.
    Faults { file: PathBuf, faults: Faults },
    /// A folder holds a file of that name that the batch does not list:
    /// the first such file, which the error names with the command that
    /// activates it.
    Inactive(PathBuf),
    /// A folder holds a file of that name that the batch lists and that
    /// fails the trust rule: the refusal, which names the file and the
    /// check it failed.
    Refused(String),
    /// No folder holds a file of that name. The message says so, for a
    /// name that no planned filter has.
    Nowhere(String),
    /// The name cannot be a shader file's, an error of the checking
    /// stage.
    Unnamed(String),
}

/// Looks up the shader `name` in `shaders`' folders, in order, among the
/// files the batch lists, and reads the first it finds. In each folder,
/// vtium looks for `NAME.vtshader` and then `NAME.glsl`, a shader in
/// Ghostty's dialect, so a `.vtshader` tuned from a Ghostty shader takes
/// the place of the `.glsl` beside it, and taking it out of the batch
/// brings the `.glsl` back. The administrator's `.glsl` still comes before the package's
/// `.vtshader`, as every file of the administrator's folder does.
///
/// References:
/// - ADR-1304 D20, "the file" and "a tuned override": `NAME.vtshader` first and `NAME.glsl` second in each folder, and the administrator's folder before the package's.
pub(super) fn find_shader(name: &str, shaders: &Shaders) -> Found {
    let file = format!("{name}{SHADER_SUFFIX}");
    let glsl = format!("{name}{GHOSTTY_SUFFIX}");
    if !filter::good_name(name) {
        return Found::Unnamed(words::bad_shader_name(quoted(name)));
    }
    let paths: Vec<PathBuf> = shaders
        .folders
        .iter()
        .flat_map(|d| [d.join(&file), d.join(&glsl)])
        .collect();
    if let Some(path) = paths.iter().find(|p| shaders.gate.holds(p)) {
        let ghostty = path.ends_with(&glsl);
        return match load(path, shaders.gate) {
            Ok(bytes) if ghostty => Found::Shader(read_ghostty(name, path, &bytes)),
            Ok(bytes) => match read_shader(name, path, &bytes) {
                Ok(shader) => Found::Shader(shader),
                Err(faults) => Found::Faults {
                    file: path.clone(),
                    faults,
                },
            },
            Err(message) => Found::Unread {
                file: path.clone(),
                message,
            },
        };
    }
    // a file that is there and not active is named, so the person knows
    // what to activate, and a filter is planned only where no folder
    // holds a file of its name
    if let Some(path) = paths.iter().find(|p| p.symlink_metadata().is_ok()) {
        return match shaders.gate.open(path) {
            Err(refused) if refused.check == Check::Inactive => Found::Inactive(path.clone()),
            Err(refused) => Found::Refused(refused.to_string()),
            // the gate opens only a file the batch lists, and the search
            // above has read such a file already
            Ok(_) => Found::Inactive(path.clone()),
        };
    }
    let names: Vec<String> = shaders
        .folders
        .iter()
        .map(|d| d.display().to_string())
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let within = if names.is_empty() {
        words::NO_FOLDER.to_owned()
    } else {
        list(&names)
    };
    Found::Nowhere(words::no_shader_file(file, glsl, within))
}

/// The bytes of the shader file `file`, read through `gate`, which the
/// caller has found the batch to list.
fn load(file: &Path, gate: &Gate) -> Result<Vec<u8>, String> {
    let missing = |why: String| Err(words::missing_because(why));
    let opened = match gate.open(file) {
        Ok(opened) => opened,
        Err(refused) => return missing(refused.check.to_string()),
    };
    let too_large = || {
        missing(words::shader_too_large(
            SHADER_FILE_MAX >> 10,
            SHADER_FILE_MAX,
        ))
    };
    if opened.meta.len() > u64::try_from(SHADER_FILE_MAX).unwrap_or(u64::MAX) {
        return too_large();
    }
    let mut bytes = Vec::new();
    let bound = u64::try_from(SHADER_FILE_MAX)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    if let Err(e) = opened.file.take(bound).read_to_end(&mut bytes) {
        return missing(words::cannot_read_it(e.kind()));
    }
    if bytes.len() > SHADER_FILE_MAX {
        // the file grew after vtium looked at its size
        return too_large();
    }
    Ok(bytes)
}

#[cfg(test)]
#[expect(clippy::panic, reason = "a test fails by panicking")]
mod tests {
    use super::*;
    use crate::cullet::Rule;
    use crate::vtlook::{Failure, Vtlook, find_with, log_line};

    /// The packaged `mask` shader whole, as ADR-1304 D14 gives it.
    const MASK: &str = r#"// mask.vtshader: CRT phosphor masks tiled on the panel's own pixels.
// From hunterk's subpixel_masks.h (public domain) and Timothy Lottes's CRTS (Unlicense).
#pragma vtium shader 1
#pragma vtium help "Multiplies the picture by a CRT phosphor pattern."
#pragma vtium license Unlicense
#pragma vtium reach 0
#pragma vtium reads 1
#pragma vtium requires min-depth 16
#pragma vtium param kind choice grille,grille-lite,slot,shadow grille "The phosphor layout."
#pragma vtium param strength number 0 1 0.3 "How dark the gaps between phosphors are."
#pragma vtium param size integer 1 4 1 "Display pixels for each phosphor stripe."

vec4 apply(vec2 at) {
    vec4 c = SPATIAL_IN(at);
    // The panel's own pixel, so the stripes follow its subpixel columns
    // whichever way the display is turned.
    ivec2 p = ivec2(SPATIAL_PANEL(at)) / size;
    vec3 m = vec3(1.0 - strength);
    int column = p.x % 3;
    if (kind == 0 || kind == 1) {
        // grille and grille-lite: red, green and blue stripes.
        m[column] = 1.0;
        if (kind == 1) m = mix(m, vec3(1.0), 0.5);
    } else if (kind == 2) {
        // slot: the stripes broken every fourth row, offset in each triad.
        int shift = ((p.x / 3) % 2) * 2;
        if ((p.y + shift) % 4 != 0) m[column] = 1.0;
    } else {
        // shadow: triads staggered from row to row.
        m[(p.x + p.y * 2) % 3] = 1.0;
    }
    return vec4(c.rgb * m, c.a);
}
"#;

    /// The afterglow of ADR-1304 D14, a shader that reads its previous
    /// frame.
    const AFTERGLOW: &str = r#"// afterglow.vtshader: lit pixels fade out over a few frames.
#pragma vtium shader 1
#pragma vtium help "Lit pixels fade out slowly, as a phosphor's afterglow."
#pragma vtium license MIT
#pragma vtium reach 0
#pragma vtium reads 1
#pragma vtium feedback
#pragma vtium param decay number 0 0.95 0.6 "How much of the last frame's light remains each frame."

vec4 apply(vec2 at) {
    vec4 c = SPATIAL_IN(at);
    vec4 prev = SPATIAL_PREV();
    // Subtract a little as well, so an 8-bit history cannot stall above black.
    vec3 faded = max(prev.rgb * decay - 1.0 / 255.0, 0.0);
    return vec4(max(c.rgb, faded), c.a);
}
"#;

    /// `MASK` with its line `n`, from 1, replaced by `with`, or taken out
    /// when `with` is `None`.
    fn mask_with(n: usize, with: Option<&str>) -> String {
        let mut out = String::new();
        for (i, line) in MASK.lines().enumerate() {
            if i.saturating_add(1) == n {
                if let Some(w) = with {
                    out.push_str(w);
                    out.push('\n');
                }
            } else {
                out.push_str(line);
                out.push('\n');
            }
        }
        out
    }

    /// `MASK` with `line` put in before its line `n`.
    fn mask_before(n: usize, line: &str) -> String {
        let mut out = String::new();
        for (i, l) in MASK.lines().enumerate() {
            if i.saturating_add(1) == n {
                out.push_str(line);
                out.push('\n');
            }
            out.push_str(l);
            out.push('\n');
        }
        out
    }

    /// The faults of `text` as a check prints them, line first.
    fn faults(text: &str) -> Vec<String> {
        match read_shader(
            "mask",
            Path::new("/etc/vtium/shaders/mask.vtshader"),
            text.as_bytes(),
        ) {
            Ok(_) => Vec::new(),
            Err(f) => f
                .faults
                .iter()
                .map(|f| format!("{}: {}", f.line.unwrap_or(0), f.message))
                .collect(),
        }
    }

    fn read(text: &str) -> Shader {
        read_shader(
            "mask",
            Path::new("/etc/vtium/shaders/mask.vtshader"),
            text.as_bytes(),
        )
        .unwrap_or_else(|e| panic!("{e:?}"))
    }

    /// A root folder of the test's own, its own user trusted below it,
    /// with an administrator's shader folder, a package's and a looks
    /// folder, and the running system's mount table.
    struct Fixture {
        root: crate::scratch::Scratch,
        uid: u32,
        mounts: crate::mounts::Mounts,
    }

    impl Fixture {
        fn new(name: &str) -> Fixture {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            let root = crate::scratch::Scratch::new(name);
            for dir in ["", "etc", "share", "looks"] {
                let dir = root.join(dir);
                std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
                std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755))
                    .unwrap_or_else(|e| panic!("{e}"));
            }
            let uid = std::fs::metadata(&*root)
                .map(|m| m.uid())
                .unwrap_or_else(|e| panic!("{e}"));
            let mounts = crate::mounts::Mounts::system().unwrap_or_else(|e| panic!("{e}"));
            Fixture { root, uid, mounts }
        }

        fn etc(&self) -> PathBuf {
            self.root.join("etc")
        }

        fn share(&self) -> PathBuf {
            self.root.join("share")
        }

        /// Writes `name` under the root with mode `mode`.
        fn write(&self, name: &str, text: &str, mode: u32) -> PathBuf {
            use std::os::unix::fs::PermissionsExt;
            let path = self.root.join(name);
            let _ = std::fs::remove_file(&path);
            std::fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))
                .unwrap_or_else(|e| panic!("{e}"));
            path
        }

        /// The gate whose batch lists the files `active` under the root.
        fn gate(&self, active: &[&str]) -> Gate {
            let batch = crate::batch::Batch::new(
                active
                    .iter()
                    .map(|n| crate::batch::Entry::Path(self.root.join(n)))
                    .collect(),
            );
            let rule = Rule::new(crate::Trust::owner(self.uid)).below(&self.root);
            Gate::new(rule, Some(self.mounts.clone()), batch)
        }

        /// The vtlook `name`, whose text is `text`, read with the shader
        /// files `active` active.
        fn look(&self, name: &str, text: &str, active: &[&str]) -> Result<Vtlook, Failure> {
            self.write(&format!("looks/{name}.vtlook"), text, 0o644);
            let gate = self.gate(active);
            let (etc, share) = (self.etc(), self.share());
            let folders = [etc.as_path(), share.as_path()];
            let shaders = Shaders {
                folders: &folders,
                gate: &gate,
            };
            let looks = self.root.join("looks");
            let trust = crate::Trust::owner(self.uid).below(&self.root);
            find_with(name, &[looks.as_path()], &trust, &shaders)
        }

        /// The log line of the vtlook `crt`, which names `mask`, when
        /// `etc/mask.vtshader` holds `text`.
        fn crt_log(&self, text: &str) -> String {
            self.write("etc/mask.vtshader", text, 0o644);
            match self.look(
                "crt",
                "version = 1\n[spatial mask]\n",
                &["etc/mask.vtshader"],
            ) {
                Ok(_) => "reads".to_owned(),
                Err(failure) => log_line(&failure, "console").unwrap_or_default(),
            }
        }
    }

    // The packaged mask of ADR-1304 D14 reads, and its header is its
    // declaration: the name from the file's name, the help, each
    // parameter with its kind, range and default, the reach, the reads,
    // the license and the display requirement.
    #[test]
    fn the_packaged_mask_reads_and_its_header_is_its_declaration() {
        let mask = read(MASK);
        assert_eq!(mask.name, "mask");
        assert_eq!(
            mask.help,
            "Multiplies the picture by a CRT phosphor pattern."
        );
        assert_eq!(mask.license.as_deref(), Some("Unlicense"));
        assert_eq!(mask.reads, 1);
        assert_eq!(mask.reach.pixels(&[], 3840, 2160), Some(0));
        assert_eq!(mask.requires.min_depth, Some(super::super::Depth::Sixteen));
        assert!(!mask.time && !mask.feedback);
        assert_eq!(mask.source, MASK);
        let d = mask.declaration();
        assert_eq!(d.name, "mask");
        assert_eq!(d.layer, Layer::Spatial);
        assert_eq!(filter::fault(d), None);
        let params: Vec<(&str, Kind, Option<Given>)> = d
            .params
            .iter()
            .map(|p| (p.name, p.kind, p.default))
            .collect();
        assert_eq!(
            params,
            [
                (
                    "kind",
                    Kind::Choice(&["grille", "grille-lite", "slot", "shadow"]),
                    Some(Given::Choice("grille"))
                ),
                (
                    "strength",
                    Kind::Number {
                        min: Fixed::of(0, 0),
                        max: Fixed::of(1, 0)
                    },
                    Some(Given::Number(Fixed::of(0, 3000)))
                ),
                (
                    "size",
                    Kind::Integer { min: 1, max: 4 },
                    Some(Given::Integer(1))
                ),
            ]
        );
        // a header read again gives the same declaration, kept once
        assert!(std::ptr::eq(d, read(MASK).declaration()));
        // a CRLF file and a byte-order mark read the same
        let crlf = format!("\u{feff}{}", MASK.replace('\n', "\r\n"));
        assert_eq!(read(&crlf).params, mask.params);
    }

    // Each fault row of ADR-1304 D14's table gives the log line the table
    // shows, for a vtlook crt whose one spatial filter is mask, with
    // mask.vtshader in the administrator's folder.
    #[test]
    fn each_fault_of_the_shader_file_gives_the_report_d14_shows() {
        let f = Fixture::new("shader-d14");
        let file = f.etc().join("mask.vtshader");
        let line = |n: usize, said: &str| {
            format!(
                "vtlook crt ({}:{n}): spatial filter 1 of 1, mask: checking: {said}; display group console draws the built-in vtlook instead",
                file.display()
            )
        };
        assert_eq!(f.crt_log(MASK), "reads");
        let rows = [
            (
                "No version line",
                mask_with(3, None),
                line(3, &words::before_shader_line("#pragma vtium help")),
            ),
            (
                "A keyword vtium does not read",
                mask_before(6, "#pragma vtium blend"),
                line(
                    6,
                    &words::unknown_pragma(
                        "#pragma vtium blend",
                        "shader, help, license, reach, reads, requires, param, time or feedback",
                    ),
                ),
            ),
            (
                "A default outside its range",
                mask_with(
                    10,
                    Some(
                        "#pragma vtium param strength number 0 1 1.5 \"How dark the gaps between phosphors are.\"",
                    ),
                ),
                line(
                    10,
                    &words::bad_param_default(
                        "param strength number 0 1 1.5",
                        words::default_number(0, 1),
                    ),
                ),
            ),
            (
                "No reach",
                mask_with(6, None),
                line(11, crate::vtlook::shader::words::NO_REACH_LINE),
            ),
            (
                "A reach naming no parameter",
                mask_with(6, Some("#pragma vtium reach 2 * pitch")),
                line(
                    6,
                    "found reach 2 * pitch, needs parameters, width or height in a reach, and pitch is none of them",
                ),
            ),
            (
                "Reads past what the code does",
                mask_with(
                    14,
                    Some(
                        "    vec4 c = SPATIAL_IN(at) + SPATIAL_IN(at + vec2(1.0, 0.0)) + SPATIAL_IN(at - vec2(1.0, 0.0));",
                    ),
                ),
                line(
                    14,
                    "found 3 calls to SPATIAL_IN, needs at most the declared reads, 1",
                ),
            ),
            (
                "A loop with no constant bound",
                mask_with(
                    18,
                    Some(
                        "    vec3 m = vec3(1.0 - strength); for (int i = 0; i < size; i++) { m *= 0.99; }",
                    ),
                ),
                line(
                    18,
                    "found a for loop bounded by size, needs a constant bound",
                ),
            ),
            (
                "No apply function",
                mask_with(13, Some("vec4 phosphor(vec2 at) {")),
                line(12, crate::vtlook::shader::words::NO_APPLY),
            ),
        ];
        for (fault, text, want) in rows {
            assert_eq!(f.crt_log(&text), want, "{fault}");
        }
    }

    // A planned filter's name with no shader file still reads as planned,
    // with its values checked against the planned declaration, and a
    // name that is neither a shader file's nor a planned filter's fails at
    // the reading stage, naming both files it looked for and both folders.
    #[test]
    fn a_planned_name_with_no_file_still_reads_as_planned() {
        let f = Fixture::new("shader-planned");
        let look = f
            .look(
                "plan",
                "version = 1\n[spatial sharpen]\namount = 1.5\n",
                &[],
            )
            .unwrap_or_else(|e| panic!("{e:?}"));
        assert!(look.spatial.is_empty());
        let planned: Vec<&str> = look.planned.iter().map(|p| p.declaration.name).collect();
        assert_eq!(planned, ["sharpen"]);
        assert!(look.planned.iter().all(|p| p.shader.is_none()));
        let Err(failure) = f.look("plan", "version = 1\n[spatial bloom]\n", &[]) else {
            panic!("bloom read");
        };
        let said: Vec<String> = failure
            .reports
            .iter()
            .map(|r| format!("{}: {r}", r.at()))
            .collect();
        assert_eq!(
            said,
            [format!(
                "{}:2: spatial filter 1 of 1, bloom: reading: There is no shader file bloom.vtshader or bloom.glsl in {} or {}.",
                f.root.join("looks/plan.vtlook").display(),
                f.etc().display(),
                f.share().display()
            )]
        );
        // a name no shader file can take is an error of the checking stage
        let Err(failure) = f.look("plan", "version = 1\n[spatial ../Glow]\n", &[]) else {
            panic!("../Glow read");
        };
        let said: Vec<String> = failure.reports.iter().map(ToString::to_string).collect();
        assert_eq!(
            said,
            [format!(
                "spatial filter 1 of 1, ../Glow: checking: {}",
                words::bad_shader_name("../Glow")
            )]
        );
        // a file that is there and not active is named, with the command
        // that activates it
        f.write("share/bloom.vtshader", MASK, 0o644);
        let Err(failure) = f.look("plan", "version = 1\n[spatial bloom]\n", &[]) else {
            panic!("bloom read");
        };
        let said = failure
            .reports
            .first()
            .map(|r| r.message.clone())
            .unwrap_or_default();
        let file = f.share().join("bloom.vtshader").display().to_string();
        assert_eq!(said, super::super::words::inactive_shader(&file));
    }

    // In each folder vtium looks for `NAME.vtshader` and then `NAME.glsl`,
    // and the administrator's folder comes first: a `.glsl` alone reads in
    // Ghostty's dialect as its author wrote it, a `.vtshader` beside it
    // takes its place, and removing that brings the `.glsl` back. A
    // `.glsl` declares no parameter, so a value in its section is an
    // error, and an inactive `.glsl` is named as any inactive shader is.
    #[test]
    fn a_glsl_file_comes_after_the_vtshader_of_its_folder() {
        const GLOW: &str = "void mainImage(out vec4 fragColor, in vec2 fragCoord) {\n    fragColor = texture(iChannel0, fragCoord / iResolution.xy);\n}\n";
        let f = Fixture::new("shader-ghostty");
        let text = "version = 1\n[spatial glow]\n";
        let found = |active: &[&str]| {
            let look = f
                .look("bright", text, active)
                .unwrap_or_else(|e| panic!("{e:?}"));
            assert!(look.planned.is_empty());
            let shader = look
                .spatial
                .first()
                .and_then(|g| g.shader.clone())
                .unwrap_or_else(|| panic!("no glow"));
            (shader.file.clone(), shader.dialect, shader.source.clone())
        };
        f.write("etc/glow.glsl", GLOW, 0o644);
        assert_eq!(
            found(&["etc/glow.glsl"]),
            (f.etc().join("glow.glsl"), Dialect::Ghostty, GLOW.to_owned())
        );
        // a tuned .vtshader beside it takes its place
        f.write("etc/glow.vtshader", MASK, 0o644);
        assert_eq!(
            found(&["etc/glow.glsl", "etc/glow.vtshader"]),
            (
                f.etc().join("glow.vtshader"),
                Dialect::Vtium,
                MASK.to_owned()
            )
        );
        // and taking it out of the batch, or removing it as well, brings
        // the .glsl back
        assert_eq!(found(&["etc/glow.glsl"]).0, f.etc().join("glow.glsl"));
        std::fs::remove_file(f.etc().join("glow.vtshader")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(found(&["etc/glow.glsl"]).0, f.etc().join("glow.glsl"));
        // the administrator's .glsl comes before the package's .vtshader,
        // and the administrator's .vtshader before the package's .glsl
        f.write("share/glow.vtshader", MASK, 0o644);
        assert_eq!(
            found(&["etc/glow.glsl", "share/glow.vtshader"]).0,
            f.etc().join("glow.glsl")
        );
        std::fs::remove_file(f.etc().join("glow.glsl")).unwrap_or_else(|e| panic!("{e}"));
        f.write("etc/glow.vtshader", MASK, 0o644);
        f.write("share/glow.glsl", GLOW, 0o644);
        assert_eq!(
            found(&["etc/glow.vtshader", "share/glow.glsl"]).0,
            f.etc().join("glow.vtshader")
        );
        assert_eq!(
            found(&["share/glow.vtshader", "share/glow.glsl"]).0,
            f.share().join("glow.vtshader")
        );
        assert_eq!(found(&["share/glow.glsl"]).1, Dialect::Ghostty);
        // a Ghostty shader declares no parameter
        let Err(failure) = f.look(
            "bright",
            "version = 1\n[spatial glow]\nstrength = 1\n",
            &["share/glow.glsl"],
        ) else {
            panic!("a value for a Ghostty shader read");
        };
        let said: Vec<String> = failure.reports.iter().map(ToString::to_string).collect();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said.iter()
                .all(|l| l.starts_with("spatial filter 1 of 1, glow: checking: ")
                    && l.contains("strength")),
            "{said:?}"
        );
        // an inactive .glsl is named with the command that activates it
        std::fs::remove_file(f.etc().join("glow.vtshader")).unwrap_or_else(|e| panic!("{e}"));
        std::fs::remove_file(f.share().join("glow.vtshader")).unwrap_or_else(|e| panic!("{e}"));
        let Err(failure) = f.look("bright", text, &[]) else {
            panic!("an inactive glow read");
        };
        let file = f.share().join("glow.glsl").display().to_string();
        assert_eq!(
            failure.reports.first().map(|r| r.message.clone()),
            Some(super::super::words::inactive_shader(&file))
        );
    }

    // A planned filter's name whose shader file is installed and not
    // active is an error that names the file and the command that
    // activates it, and is not read as planned, so vtium does not say the
    // filter does nothing yet. Once the batch lists the file, the filter
    // reads from it.
    #[test]
    fn an_installed_shader_that_is_not_active_says_so_and_is_not_planned() {
        let f = Fixture::new("shader-inactive");
        f.write("share/sharpen.vtshader", MASK, 0o644);
        let text = "version = 1\n[spatial sharpen]\n";
        let Err(failure) = f.look("plan", text, &[]) else {
            panic!("an inactive sharpen read");
        };
        let file = f.share().join("sharpen.vtshader").display().to_string();
        let said: Vec<String> = failure
            .reports
            .iter()
            .map(|r| format!("{}: {r}", r.at()))
            .collect();
        assert_eq!(
            said,
            [format!(
                "{}:2: spatial filter 1 of 1, sharpen: reading: {}",
                f.root.join("looks/plan.vtlook").display(),
                super::super::words::inactive_shader(&file)
            )]
        );
        assert!(
            said.iter()
                .any(|l| l.contains(&format!("vtium-config activate {file} --install")))
        );
        let look = f
            .look("plan", text, &["share/sharpen.vtshader"])
            .unwrap_or_else(|e| panic!("{e:?}"));
        assert!(look.planned.is_empty());
        assert_eq!(look.spatial.len(), 1);
    }

    // A vtlook's spatial section takes the header's parameters: a value
    // reads into the filter, a value out of the header's range is an
    // error that names it, and the filter carries its shader.
    #[test]
    fn a_spatial_section_is_checked_against_the_shader_s_header() {
        let f = Fixture::new("shader-section");
        f.write("share/mask.vtshader", MASK, 0o644);
        let text = "version = 1\n[spatial mask]\nkind = slot\nstrength = 0.5\n[color gamma]\n";
        let look = f
            .look("crt", text, &["share/mask.vtshader"])
            .unwrap_or_else(|e| panic!("{e:?}"));
        assert!(look.planned.is_empty());
        let mask = look.spatial.first().unwrap_or_else(|| panic!("no mask"));
        assert_eq!(
            mask.values,
            [
                ("kind", Value::Choice("slot")),
                ("strength", Value::Number(Fixed::of(0, 5000))),
                ("size", Value::Integer(1)),
            ]
        );
        assert_eq!(
            mask.shader.as_ref().map(|s| s.file.clone()),
            Some(f.share().join("mask.vtshader"))
        );
        let Err(failure) = f.look(
            "crt",
            "version = 1\n[spatial mask]\nstrength = 2\nkind = dots\n",
            &["share/mask.vtshader"],
        ) else {
            panic!("read");
        };
        let said: Vec<String> = failure.reports.iter().map(ToString::to_string).collect();
        assert_eq!(
            said,
            [
                format!(
                    "spatial filter 1 of 1, mask: checking: {}",
                    crate::vtlook::words::bad_parameter("strength", 2, "a number from 0 to 1")
                ),
                format!(
                    "spatial filter 1 of 1, mask: checking: {}",
                    crate::vtlook::words::bad_parameter(
                        "kind",
                        "dots",
                        "one of grille, grille-lite, slot or shadow"
                    )
                ),
            ]
        );
    }

    // The administrator's active shader wins over the package's of the
    // same name; an inactive one is no candidate, so the package's is
    // used; and an active one that fails the trust rule is an error of
    // the reading stage, and the package's is not drawn in its place.
    #[test]
    fn the_trust_rule_and_the_batch_choose_the_file() {
        let f = Fixture::new("shader-trust");
        let local = MASK.replace(
            "Multiplies the picture",
            "The local mask multiplies the picture",
        );
        f.write("etc/mask.vtshader", &local, 0o644);
        f.write("share/mask.vtshader", MASK, 0o644);
        let help = |active: &[&str]| {
            f.look("crt", "version = 1\n[spatial mask]\n", active)
                .map(|l| {
                    l.spatial
                        .first()
                        .and_then(|m| m.shader.as_ref().map(|s| s.help.clone()))
                        .unwrap_or_default()
                })
        };
        let both = ["etc/mask.vtshader", "share/mask.vtshader"];
        assert_eq!(
            help(&both).ok().as_deref(),
            Some("The local mask multiplies the picture by a CRT phosphor pattern.")
        );
        assert_eq!(
            help(&["share/mask.vtshader"]).ok().as_deref(),
            Some("Multiplies the picture by a CRT phosphor pattern.")
        );
        let refused = |active: &[&str]| {
            help(active)
                .err()
                .and_then(|e| {
                    e.reports
                        .first()
                        .map(|r| (r.file.clone(), r.stage, r.message.clone()))
                })
                .unwrap_or_else(|| panic!("read"))
        };
        // others may write it
        f.write("etc/mask.vtshader", &local, 0o666);
        let (file, stage, said) = refused(&both);
        assert_eq!(
            (file, stage),
            (f.etc().join("mask.vtshader"), super::super::Stage::Reading)
        );
        assert!(
            said.starts_with(&words::missing_because("other users can change")),
            "{said}"
        );
        // a symbolic link
        let _ = std::fs::remove_file(f.etc().join("mask.vtshader"));
        std::os::unix::fs::symlink(
            f.share().join("mask.vtshader"),
            f.etc().join("mask.vtshader"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let (_, _, said) = refused(&both);
        assert!(said.contains("is a symbolic link"), "{said}");
        // a file past the bound
        let _ = std::fs::remove_file(f.etc().join("mask.vtshader"));
        f.write(
            "etc/mask.vtshader",
            &" ".repeat(SHADER_FILE_MAX.saturating_add(1)),
            0o644,
        );
        let (_, _, said) = refused(&both);
        assert_eq!(
            said,
            words::missing_because(words::shader_too_large(256, 262144))
        );
    }

    // A vtlook holds at most one shader that reads its previous frame,
    // and the error names both.
    #[test]
    fn a_vtlook_holds_one_shader_that_reads_its_previous_frame() {
        let f = Fixture::new("shader-feedback");
        f.write("etc/afterglow.vtshader", AFTERGLOW, 0o644);
        f.write("etc/trail.vtshader", AFTERGLOW, 0o644);
        let active = ["etc/afterglow.vtshader", "etc/trail.vtshader"];
        let one = f.look("ghost", "version = 1\n[spatial afterglow]\n", &active);
        assert!(one.is_ok_and(|l| {
            l.spatial
                .iter()
                .all(|s| s.shader.as_ref().is_some_and(|s| s.feedback))
        }));
        let text = "version = 1\n\n[spatial afterglow]\ndecay = 0.5\n\n[color gamma]\n\n\n[spatial trail]\n";
        let Err(failure) = f.look("ghost", text, &active) else {
            panic!("read");
        };
        assert_eq!(
            log_line(&failure, "console"),
            Some(format!(
                "vtlook ghost ({}:9): spatial filters 1 and 2, afterglow and trail: checking: found two shaders that read their previous frame, needs at most one; display group console draws the built-in vtlook instead",
                f.root.join("looks/ghost.vtlook").display()
            ))
        );
    }

    // The header's other faults, each with its line: the version, a
    // keyword written twice, the time line with an argument, a string,
    // a parameter's name, kind, range and default, a requirement, and a
    // pragma line after the code starts.
    #[test]
    fn every_header_fault_names_its_line() {
        assert_eq!(
            faults(&mask_with(3, Some("#pragma vtium shader 2"))),
            ["3: found #pragma vtium shader 2, needs #pragma vtium shader 1"]
        );
        assert_eq!(
            faults(&mask_before(5, "#pragma vtium help \"again\"")),
            ["5: found #pragma vtium help again, needs it once; the first is on line 4"]
        );
        assert_eq!(
            faults(&mask_before(5, "#pragma vtium time 2")),
            ["5: found #pragma vtium time 2, needs #pragma vtium time with no argument"]
        );
        assert_eq!(
            faults(&mask_before(
                5,
                "#pragma vtium feedback\n#pragma vtium feedback"
            )),
            ["6: found #pragma vtium feedback again, needs it once; the first is on line 5"]
        );
        assert_eq!(
            faults(&mask_with(4, Some("#pragma vtium help \"a \\n b\""))),
            [
                "4: found help \"a \\\\n b\", needs help \"TEXT\", with \\\" for a quote and \\\\ for a backslash"
            ]
        );
        assert_eq!(
            faults(&mask_with(7, Some("#pragma vtium reads 26"))),
            ["7: found reads 26, needs a whole number from 1 to 25"]
        );
        assert_eq!(
            faults(&mask_with(8, Some("#pragma vtium requires min-depth 12"))),
            ["8: found requires min-depth 12, needs any, 1, 8, 16 or 24"]
        );
        assert_eq!(
            faults(&mask_before(
                9,
                "#pragma vtium param Size integer 1 4 1 \"x\""
            )),
            [format!(
                "9: {}",
                words::bad_param_name("param Size integer 1 4 1")
            )]
        );
        assert_eq!(
            faults(&mask_before(
                12,
                "#pragma vtium param size integer 1 4 1 \"x\""
            )),
            [format!("12: {}", words::param_again("size", 11))]
        );
        assert_eq!(
            faults(&mask_before(
                9,
                "#pragma vtium param warp float 0 1 0 \"x\""
            )),
            [format!(
                "9: {}",
                words::bad_param_kind("param warp float 0 1 0", "float")
            )]
        );
        assert_eq!(
            faults(&mask_before(
                9,
                "#pragma vtium param warp integer 4 1 2 \"x\""
            )),
            [format!(
                "9: {}",
                words::param_min_past_max("param warp integer 4 1 2")
            )]
        );
        assert_eq!(
            faults(&mask_with(
                9,
                Some("#pragma vtium param kind choice grille,slot dots \"x\"")
            )),
            [format!(
                "9: {}",
                words::bad_param_default(
                    "param kind choice grille,slot dots",
                    words::default_choice("grille or slot")
                )
            )]
        );
        assert_eq!(
            faults(&mask_before(9, "#pragma vtium param warp number 0 1 0.5")),
            [format!(
                "9: {}",
                words::bad_param("param warp number 0 1 0.5")
            )]
        );
        assert_eq!(
            faults(&mask_before(14, "#pragma vtium reach 1")),
            [
                "14: found #pragma vtium reach after the first line of code, needs every #pragma vtium and #pragma parameter line in the header"
            ]
        );
        // a plain GLSL file has no header at all
        assert_eq!(
            faults("vec4 apply(vec2 at) {\n    return SPATIAL_IN(at);\n}\n"),
            [
                "1: found the header's end with no #pragma vtium shader 1, needs #pragma vtium shader 1 first",
                "1: found the header's end with no #pragma vtium reach, needs a reach",
                "1: found the header's end with no #pragma vtium reads, needs the reads",
            ]
        );
        assert_eq!(
            faults(&mask_with(1, Some("// \u{1b}[2J"))),
            ["1: found a control character, needs a line with none but tab"]
        );
    }

    // libretro's #pragma parameter line reads as a number parameter, its
    // ID in lower case with _ written -, its label as its help and its
    // step kept as a hint.
    #[test]
    fn libretro_s_parameter_line_is_a_number_parameter() {
        let text = mask_before(
            12,
            "#pragma parameter CRT_GAMMA \"Gamma of the tube\" 2.4 1.0 3.0 0.05",
        );
        let shader = read(&text);
        let gamma = shader
            .params
            .last()
            .unwrap_or_else(|| panic!("no parameter"));
        assert_eq!(
            gamma,
            &ShaderParam {
                name: "crt-gamma".to_owned(),
                kind: ParamKind::Number {
                    min: Fixed::of(1, 0),
                    max: Fixed::of(3, 0)
                },
                default: Some(ParamDefault::Number(Fixed::of(2, 4000))),
                help: "Gamma of the tube".to_owned(),
                step: Some(Fixed::of(0, 500)),
                line: 12,
            }
        );
        assert_eq!(
            faults(&mask_before(
                12,
                "#pragma parameter CRT_GAMMA \"Gamma\" 4.0 1.0 3.0"
            )),
            [format!(
                "12: {}",
                words::libretro_default_range(
                    "#pragma parameter CRT_GAMMA \"Gamma\" 4.0 1.0 3.0",
                    1,
                    3
                )
            )]
        );
        assert_eq!(
            faults(&mask_before(
                3,
                "#pragma parameter CRT_GAMMA \"Gamma\" 2.0 1.0 3.0"
            )),
            [format!(
                "3: {}",
                words::before_shader_line("#pragma parameter")
            )]
        );
    }

    // The reach is worked out exactly and rounded up: curvature's reach
    // at its defaults is 61 pixels at 3840x2160, as ADR-1304 D8 says. A
    // division by zero or a negative reach gives none.
    #[test]
    fn the_reach_is_worked_out_exactly_and_rounded_up() {
        let text = mask_with(6, Some("#pragma vtium reach max(horizontal * width, vertical * height) / 2 + 1"))
            .replace(
                "#pragma vtium reads 1\n",
                "#pragma vtium reads 1\n#pragma vtium param horizontal number 0 0.1 0.031 \"h\"\n#pragma vtium param vertical number 0 0.1 0.042 \"v\"\n",
            );
        let shader = read(&text);
        let values = [
            ("horizontal", Value::Number(Fixed::of(0, 310))),
            ("vertical", Value::Number(Fixed::of(0, 420))),
        ];
        assert_eq!(shader.reach.pixels(&values, 3840, 2160), Some(61));
        assert_eq!(shader.reach.pixels(&values, 1920, 1080), Some(31));
        let at = |reach: &str, values: &[(&str, Value)]| {
            read(&mask_with(6, Some(&format!("#pragma vtium reach {reach}"))))
                .reach
                .pixels(values, 100, 50)
        };
        let size = [("size", Value::Integer(3))];
        assert_eq!(at("min(width, height) / 3", &[]), Some(17));
        assert_eq!(at("(size + 1) * 2 - size", &size), Some(5));
        assert_eq!(at("width / (size - 3)", &size), None);
        assert_eq!(at("1 - width", &[]), None);
        // a name the values lack gives none
        assert_eq!(at("size", &[]), None);
        assert_eq!(
            faults(&mask_with(6, Some("#pragma vtium reach 2 +"))),
            [
                "6: found reach 2 +, needs whole numbers, parameters, width and height joined by + - * /, parentheses, min and max"
            ]
        );
        assert_eq!(
            faults(&mask_with(6, Some("#pragma vtium reach kind"))),
            [
                "6: found reach kind, needs number and integer parameters in a reach, and kind is neither"
            ]
        );
        let long = format!("#pragma vtium reach {}1", "1 + ".repeat(40));
        assert_eq!(
            faults(&mask_with(6, Some(&long))),
            ["6: found a reach of 81 words, numbers and signs, needs at most 64"]
        );
    }

    // The checks of the code accept loops bounded by a constant, a
    // literal or a name declared const or defined as a number, and refuse
    // a while loop, a do loop and a loop with no condition.
    #[test]
    fn a_loop_bounded_by_a_constant_reads() {
        let with = |code: &str| {
            mask_with(
                18,
                Some(&format!("    vec3 m = vec3(1.0 - strength);\n{code}")),
            )
        };
        let good = "    const int N = 2;\n    for (int i = -N; i <= N; i++) { m *= 0.99; }\n    for (int j = 0; j < 5; ++j) { m *= 0.99; }\n    for (int k = 0; float(k) < 2.0; k++) { m *= 0.99; }\n";
        assert_eq!(faults(&with(good)), Vec::<String>::new());
        let defined = mask_before(13, "#define TAPS 4").replace(
            "    int column",
            "    for (int t = 0; t < TAPS; t++) { m *= 0.99; }\n    int column",
        );
        assert_eq!(faults(&defined), Vec::<String>::new());
        assert_eq!(
            faults(&with("    while (m.r > 0.5) { m *= 0.5; }\n")),
            ["19: found a while loop, needs a for loop with a constant bound"]
        );
        assert_eq!(
            faults(&with("    do { m *= 0.5; } while (m.r > 0.5);\n")),
            ["19: found a do loop, needs a for loop with a constant bound"]
        );
        assert_eq!(
            faults(&with("    for (;;) { m *= 0.5; }\n")),
            ["19: found a for loop bounded by no condition, needs a constant bound"]
        );
        assert_eq!(
            faults(&with("    for (int i = 0; true; i++) { m *= 0.5; }\n")),
            ["19: found a for loop bounded by true, needs a constant bound"]
        );
        // a loop or a call inside a comment is no loop or call
        assert_eq!(
            faults(&with(
                "    /* for (;;) SPATIAL_IN(at);\n    while (1) */ // do\n"
            )),
            Vec::<String>::new()
        );
        // a smooth read counts among the reads
        assert_eq!(
            faults(&with("    m *= SPATIAL_SMOOTH(at).rgb;\n")),
            [
                "19: found 2 calls to SPATIAL_IN and SPATIAL_SMOOTH, needs at most the declared reads, 1"
            ]
        );
    }
}
