//! Shaders in Ghostty's dialect: a `NAME.glsl` file read as its author
//! wrote it, the names Ghostty gives such a shader, and the translation
//! that puts Ghostty's environment around the file for a desktop OpenGL
//! compiler.
//!
//! Ghostty, a terminal emulator, runs custom shaders written for it in the
//! style of Shadertoy: the file defines
//! `void mainImage(out vec4 fragColor, in vec2 fragCoord)`, reads the
//! screen through `iChannel0`, and reads the time, the resolution and the
//! cursor from uniforms named `iTime`, `iResolution` and so on. vtium runs
//! such a file without changing it. A `.glsl` file in a shader folder is in
//! Ghostty's dialect by its suffix, and a vtlook names it as it names any
//! shader, `[spatial NAME]`.
//!
//! vtium gives the shader its environment and never reads its code. The
//! translation joins strings and parses nothing: a version line, a prelude
//! that declares each of Ghostty's names, a `#line 1` directive, the
//! author's file untouched, and a `main()` that calls `mainImage`. The GPU
//! driver's compiler is the only parser of the author's code, so a name
//! inside a branch that the preprocessor removes costs nothing, and a
//! compile error names the line of the `.glsl` file. A file that defines
//! no `mainImage` fails to compile, because `main()` calls it.
//!
//! The author's code runs with nothing intercepted. The prelude defines
//! no function or macro that the code calls, so `texture`, `texelFetch`,
//! `textureLod`, `textureGrad` and every other read is GLSL's own, and
//! `main()` hands `mainImage` the pixel's `gl_FragCoord` unchanged. The
//! shader therefore sees Ghostty's contract: `iChannel0` in OpenGL's own
//! order, bottom row first, and places counted from the bottom left. The
//! GL side that draws the pass keeps that contract. It hands the frame
//! over with its bottom row first, and turns the pass's output upright
//! again, because vtium's frames hold their top row first.
//!
//! The names are a table, [`UNIFORMS`], which says for each name what
//! vtium gives it: a value vtium sets before each draw, or 0, the value
//! every uniform holds once its program links. After linking, the
//! program's active uniforms say which of the names the shader reads, and
//! [`active_uniform`] says what each of them is, for the translation
//! report and for the decision to draw on the clock.
//!
//! References:
//! - ADR-1304 D20: the file and its lookup, the translation, the names and their table, the encoding of the output, the version line of each desktop context, and the active uniforms that say what the shader uses.
//! - ADR-1304 D20, its note of 2026-12-08: vtium does not intercept the shader's reads, and the GL side supplies `iChannel0` bottom row first and turns the output upright.
//! - ADR-1304 D20, its notes of 2026-12-07: `iFocus` is always 1 and `iTimeFocus` always 0, and the cursor's names wait for the cursor input.
//! - ADR-1304 D15: a shader file's name, its folders and its gate.

use std::fmt::Write as _;
use std::path::Path;

use super::requires::Requires;
use super::shader::{Dialect, Reach, Shader};
use crate::split::BOM;

/// The suffix of a shader file's name in Ghostty's dialect.
pub const GHOSTTY_SUFFIX: &str = ".glsl";

/// The part of the prelude that the table does not write: the cursor
/// styles, `iChannel0` and the output.
const PRELUDE: &str = include_str!("ghostty/prelude.glsl");

/// The GLSL version a translated shader declares, which follows from the
/// desktop OpenGL context that compiles it.
///
/// References:
/// - ADR-1304 D20: `#version 430 core` in a context of OpenGL 4.3 or later, as Ghostty's own preamble uses; `420 core` in a 4.2 context; `330 core` with `GL_ARB_shading_language_420pack` in a 3.3 context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    /// `#version 430 core`.
    Core430,
    /// `#version 420 core`.
    Core420,
    /// `#version 330 core`, with `GL_ARB_shading_language_420pack`
    /// enabled, which brings the `{}` initializers that some of Ghostty's
    /// shaders write.
    Core330,
}

impl Version {
    /// The version for a desktop OpenGL context of version `major`.`minor`,
    /// which offers `GL_ARB_shading_language_420pack` when `pack_420`
    /// holds. `None` for a context below 3.3, or below 4.2 without the
    /// extension: vtium then treats the GPU as one that offers OpenGL ES
    /// alone.
    ///
    /// A context of 4.0 or 4.1 compiles GLSL 3.30 too, so with the
    /// extension it takes [`Version::Core330`], as a 3.3 context does.
    pub fn for_context(major: u32, minor: u32, pack_420: bool) -> Option<Version> {
        match (major, minor) {
            (5.., _) | (4, 3..) => Some(Version::Core430),
            (4, 2) => Some(Version::Core420),
            (4, _) | (3, 3..) if pack_420 => Some(Version::Core330),
            _ => None,
        }
    }

    /// The lines that start the source: the version line, and the
    /// extension line it needs.
    fn lines(self) -> &'static str {
        match self {
            Version::Core430 => "#version 430 core\n", // not on screen: GLSL source that the GPU compiles
            Version::Core420 => "#version 420 core\n", // not on screen: GLSL source that the GPU compiles
            Version::Core330 => {
                "#version 330 core\n#extension GL_ARB_shading_language_420pack : enable\n" // not on screen: GLSL source that the GPU compiles
            }
        }
    }
}

/// How to translate a shader: for which context, and what its output
/// holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// The version the desktop context compiles, from
    /// [`Version::for_context`].
    pub version: Version,
    /// Whether `main()` encodes the shader's linear light as sRGB before
    /// it writes the pixel. This holds when the pass draws into a texture
    /// of encoded color, as vtium's frames are. A pass that draws into an
    /// sRGB texture, which the GPU encodes as it writes, writes linear
    /// light instead.
    pub encode: bool,
}

/// A translated shader: the source a desktop OpenGL context compiles as a
/// fragment shader, and what the translation did to get it.
///
/// The source expects its draw to cover the frame one fragment a pixel,
/// and `gl_FragCoord` is then the pixel's center counted from the bottom
/// left, as Ghostty counts it. `iChannel0` is the pass's input, a texture
/// of the same size that holds the frame's bottom row first, as OpenGL
/// orders a texture, read with linear filtering. vtium's frames hold their
/// top row first, so the caller hands the input over flipped and flips
/// the output back. Each name of [`UNIFORMS`] is a uniform of the default
/// block under its own name, which the caller sets as [`Uniform::given`]
/// says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Translation {
    /// The whole source, ready for `glShaderSource`.
    pub source: String,
    /// The version the source declares.
    pub version: Version,
    /// The line of `source`, counted from 1, that holds the file's first
    /// line. The `#line 1` directive before it makes the compiler number
    /// the file's lines from 1, so a driver's log already names the
    /// file's own lines; this line lets a caller map one that does not.
    pub first_line: usize,
    /// How many lines of the file `source` holds.
    pub file_lines: usize,
    /// Whether the file's last line had no line end, so the translation
    /// added one. Without it, a file that ends in a `//` comment would
    /// hide `main()` inside the comment.
    pub newline_added: bool,
}

/// Puts Ghostty's environment around `code`, a shader file's text as its
/// author wrote it, for a desktop OpenGL context that compiles
/// `options.version`.
///
/// The source holds, in order: the version line; a uniform for each name
/// of [`UNIFORMS`]; the prelude, which defines the cursor styles,
/// `iChannel0` and the output; `#line 1`; `code` unchanged, with a line
/// end added after its last line when it has none; and a `main()` that
/// calls `mainImage` with `gl_FragCoord.xy` and writes what it returns,
/// encoded as sRGB when `options.encode` asks.
///
/// The author's code runs unchanged, with nothing intercepted: every read
/// it writes is GLSL's own, and `gl_FragCoord` is OpenGL's. So the caller
/// must supply `iChannel0` with the frame's bottom row first, and flip
/// the pass's output back to vtium's order, top row first.
///
/// References:
/// - ADR-1304 D20: the translation joins strings and parses nothing, and the prelude's own code reads none of the time and cursor names.
/// - ADR-1304 D20, "the names": `fragColor` is encoded before the pass writes it.
/// - ADR-1304 D20, its note of 2026-12-08: vtium does not intercept the shader's reads, and the GL side flips the input and the output.
pub fn translate(code: &str, options: Options) -> Translation {
    let mut source = String::from(options.version.lines());
    for u in UNIFORMS {
        // writing into a String cannot fail
        let _ = match u.array {
            Some(n) => writeln!(source, "uniform {} {}[{n}];", u.glsl, u.name), // not on screen: GLSL source that the GPU compiles
            None => writeln!(source, "uniform {} {};", u.glsl, u.name), // not on screen: GLSL source that the GPU compiles
        };
    }
    source.push_str(PRELUDE);
    source.push_str("#line 1\n"); // not on screen: GLSL source that the GPU compiles
    let first_line = source.lines().count().saturating_add(1);
    source.push_str(code);
    let newline_added = !code.is_empty() && !code.ends_with('\n');
    if newline_added {
        source.push('\n');
    }
    source.push_str(if options.encode {
        MAIN_ENCODED
    } else {
        MAIN_LINEAR
    });
    Translation {
        source,
        version: options.version,
        first_line,
        file_lines: code.lines().count(),
        newline_added,
    }
}

/// The `main()` of a pass that draws into a texture of encoded color,
/// after the sRGB standard's encoding from linear light, which only it
/// calls.
const MAIN_ENCODED: &str = include_str!("ghostty/main-encoded.glsl");

/// The `main()` of a pass that draws into an sRGB texture, which the GPU
/// encodes as it writes.
const MAIN_LINEAR: &str = include_str!("ghostty/main-linear.glsl");

/// What vtium gives one of Ghostty's names.
///
/// References:
/// - ADR-1304 D20, its table of names.
/// - ADR-1305 D1: the time, its delta and the frame count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Given {
    /// (width, height, 1.0) of the upright frame.
    Resolution,
    /// The frame clock's time, in seconds.
    Time,
    /// The time since the frame before, in seconds.
    TimeDelta,
    /// The frame count as an `int` that keeps the count's bits, so it
    /// turns negative after 2^31 frames.
    Frame,
    /// Always 1: a console draws only while its VT is shown and its
    /// displays are vtium's, so the shader always runs with the focus.
    Focus,
    /// Always 0: the focus has been held since the head's clock started.
    TimeFocus,
    /// One of the cursor's names, which read 0 until vtium gives a shader
    /// the cursor. Until then each one the program reads is a line of the
    /// translation report.
    Cursor,
    /// Always 0, where Ghostty gives a value and vtium does not yet, so
    /// each one the program reads is a line of the translation report.
    Unset,
    /// Always 0, as Ghostty leaves it.
    Zero,
}

impl Given {
    /// Whether a name given this way is a line of the translation report
    /// when the linked program reads it: Ghostty gives it a value, and
    /// vtium leaves it at 0.
    pub fn reported(self) -> bool {
        matches!(self, Given::Cursor | Given::Unset)
    }
}

/// One of Ghostty's names, declared as a uniform of the default block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uniform {
    pub name: &'static str,
    /// Its GLSL type.
    pub glsl: &'static str,
    /// Its length, for an array.
    pub array: Option<u16>,
    pub given: Given,
    /// Whether a display whose shader reads it draws on the frame clock.
    pub clock: bool,
}

const fn name(name: &'static str, glsl: &'static str, given: Given) -> Uniform {
    Uniform {
        name,
        glsl,
        array: None,
        given,
        clock: false,
    }
}

const fn array(name: &'static str, glsl: &'static str, n: u16, given: Given) -> Uniform {
    Uniform {
        array: Some(n),
        ..self::name(name, glsl, given)
    }
}

const fn clocked(name: &'static str, glsl: &'static str, given: Given) -> Uniform {
    Uniform {
        clock: true,
        ..self::name(name, glsl, given)
    }
}

/// Ghostty's uniforms, with their types as Ghostty's own prelude declares
/// them, and what vtium gives each one.
///
/// References:
/// - ADR-1304 D20: the table of names, and the four names whose reading puts the display on the clock: `iTime`, `iTimeDelta`, `iFrame` and `iTimeCursorChange`.
/// - ADR-1304 D20, its note of 2026-12-07: the cursor's names wait for the cursor input, and `iFocus` is 1 and `iTimeFocus` 0.
pub const UNIFORMS: &[Uniform] = &[
    name("iResolution", "vec3", Given::Resolution),
    clocked("iTime", "float", Given::Time),
    clocked("iTimeDelta", "float", Given::TimeDelta),
    name("iFrameRate", "float", Given::Zero),
    clocked("iFrame", "int", Given::Frame),
    array("iChannelTime", "float", 4, Given::Zero),
    array("iChannelResolution", "vec3", 4, Given::Zero),
    name("iMouse", "vec4", Given::Zero),
    name("iDate", "vec4", Given::Zero),
    name("iSampleRate", "float", Given::Zero),
    name("iCurrentCursor", "vec4", Given::Cursor),
    name("iPreviousCursor", "vec4", Given::Cursor),
    name("iCurrentCursorColor", "vec4", Given::Cursor),
    name("iPreviousCursorColor", "vec4", Given::Cursor),
    name("iCurrentCursorStyle", "int", Given::Cursor),
    name("iPreviousCursorStyle", "int", Given::Cursor),
    name("iCursorVisible", "int", Given::Cursor),
    clocked("iTimeCursorChange", "float", Given::Cursor),
    name("iTimeFocus", "float", Given::TimeFocus),
    name("iFocus", "int", Given::Focus),
    array("iPalette", "vec3", 256, Given::Unset),
    name("iBackgroundColor", "vec3", Given::Unset),
    name("iForegroundColor", "vec3", Given::Unset),
    name("iCursorColor", "vec3", Given::Unset),
    name("iCursorText", "vec3", Given::Unset),
    name("iSelectionForegroundColor", "vec3", Given::Unset),
    name("iSelectionBackgroundColor", "vec3", Given::Unset),
];

/// The sampler that reads the pass's input.
const CHANNEL: &str = "iChannel0";

/// What an active uniform of a linked Ghostty shader is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Active<'a> {
    /// `iChannel0`, the pass's input.
    Input,
    /// One of Ghostty's names, which vtium sets as [`Uniform::given`]
    /// says.
    Ghostty(&'static Uniform),
    /// A uniform of the shader's own, by its name. vtium does not set it,
    /// so it reads 0, and it is a line of the translation report.
    Own(&'a str),
    /// A sampler other than `iChannel0`, by its name. vtium binds it to a
    /// unit that holds no texture, so each read returns black, and it is
    /// a line of the translation report.
    Sampler(&'a str),
}

/// What the active uniform `name` of a linked Ghostty shader is, as
/// `glGetActiveUniform` names it, and `sampler` when its type is a
/// sampler. An array's name loses the `[0]` that OpenGL puts after it.
///
/// References:
/// - ADR-1304 D20, "the translation report": each active name vtium leaves at 0 though Ghostty gives it, each uniform of the shader's own, and each sampler other than `iChannel0`, is a line; a name Ghostty itself leaves at 0 is not.
pub fn active_uniform(name: &str, sampler: bool) -> Active<'_> {
    let name = name.strip_suffix("[0]").unwrap_or(name);
    if sampler {
        return if name == CHANNEL {
            Active::Input
        } else {
            Active::Sampler(name)
        };
    }
    match UNIFORMS.iter().find(|u| u.name == name) {
        Some(u) => Active::Ghostty(u),
        None => Active::Own(name),
    }
}

/// The shader file `file`, whose bytes are `bytes`, read as a shader in
/// Ghostty's dialect named `name`.
///
/// Nothing in the file can fail: vtium reads none of its code, and the
/// GPU driver's compiler finds what is wrong with it. The shader declares
/// no parameter and no requirement, reaches the whole frame, and counts
/// no reads. Whether it reads the time is for its linked program to say,
/// so `time` and `feedback` are false. A byte-order mark before the
/// first line is dropped, and a byte that is not UTF-8 becomes U+FFFD, as
/// the reader of vtium's own shader files does.
///
/// References:
/// - ADR-1304 D20: a `.glsl` file is in Ghostty's dialect by its name, needs no header, reaches the whole frame as `reach max(width, height)` would say, and has no count of reads.
pub(super) fn read_ghostty(name: &str, file: &Path, bytes: &[u8]) -> Shader {
    let bytes = bytes.strip_prefix(BOM).unwrap_or(bytes);
    Shader {
        name: name.to_owned(),
        file: file.to_path_buf(),
        help: String::new(),
        license: None,
        reach: Reach::whole_frame(),
        reads: 0,
        requires: Requires::default(),
        params: Vec::new(),
        time: false,
        feedback: false,
        source: String::from_utf8_lossy(bytes).into_owned(),
        dialect: Dialect::Ghostty,
    }
}

#[cfg(test)]
#[expect(
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]
mod tests;
