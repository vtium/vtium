//! Shaders in Ghostty's dialect on a display's pipeline: the set-up that
//! translates each one for the GPU's desktop context, and the translation
//! report it gives once the program links.
//!
//! A shader in Ghostty's dialect reaches the render thread as the author
//! wrote it, a piece of the display's chain that holds the file's text.
//! At each set-up of the display's pipeline the head asks its GL for the
//! desktop context's version, which makes that context the first time,
//! and puts Ghostty's environment around each such file for that version,
//! with an output encoded as sRGB, since the pass draws into a frame of
//! encoded color. vtium keeps no translation: the next set-up translates
//! the file again. While no chain holds such a shader, nothing asks for
//! the desktop context, so it is never made.
//!
//! A GPU that offers no desktop OpenGL refuses the version, and the head
//! gives the pipeline the chain untranslated: the pipeline's own compile
//! in the desktop context meets the same refusal and drops the vtlook's
//! filters on that display, the color table with them. A file the driver
//! refuses to compile is dropped the same way, and so is a chain on a
//! display whose upright frame needs more than one tile, which a shader
//! that reads the whole frame cannot span. Each time the head logs one
//! warning that names the shader and words the cause: a GPU without
//! desktop OpenGL; a refused file, whose warning says that the file must
//! define `mainImage`; or a display too large, whose warning says that a
//! tuned `.vtshader` with a smaller reach can run there. When the driver
//! refuses a piece in vtium's own dialect instead, the warning is the
//! pipeline's, about that piece, as for a chain without a Ghostty shader.
//!
//! Once a chain links, the head logs one line at information for each
//! shader on each display: that the shader loaded on the desktop context,
//! and how many lines its translation report holds of each kind. The
//! report's lines go to the debug log beside it: a line for each uniform
//! the linked program reads that Ghostty gives a value and vtium leaves at
//! 0, each uniform of the shader's own, and each sampler other than
//! `iChannel0`, which reads black, and a line for each warning the
//! compiler gives, with the line of the shader's file it names. A name
//! Ghostty itself leaves at 0 makes no line.
//!
//! The driver words its warnings only when it compiles a shader, and a
//! driver with a disk cache of compiled shaders, as Mesa has, skips the
//! compile of a text its cache already holds and gives no warning. So the
//! program that draws, compiled through the cache to keep each load fast,
//! cannot be trusted for the warnings. The whole report is asked for when
//! vtium logs at debug, where its lines go: the head then compiles each
//! shader once more, its text ended by a comment no cache has seen, takes
//! the warnings from that compile and frees its program. A load at
//! information compiles nothing more, and its line counts the uniforms
//! and samplers and says that the debug log lists the compiler's warnings.
//!
//! References:
//! - ADR-1304 D20, "the translation": vtium translates at every load and keeps no cache of translations.
//! - ADR-1304 D20, "the translation report": its lines for the uniforms, the samplers and the compiler's warnings, and the short form, with the count of each kind of line, logged once each time vtium loads the shader.
//! - ADR-1304 D20, its note of 2026-12-08: the report's own compile of the shader, as text no cache has seen, gives the warnings, and an ordinary load keeps the driver's cache.
//! - ADR-1304 D20, "the reach on a tiled frame": a display whose frame needs more than one tile draws the built-in vtlook, with a log line that names the shader and the tuned `.vtshader`.
//! - ADR-1304 D20, "desktop GL syntax compiled as desktop GLSL": the version line comes from the desktop context the driver gives, and only a look that holds a Ghostty shader makes that context.
//! - ADR-1304 D20, its note of 2026-12-07: alpha.15 builds the desktop path alone, so a GPU that offers OpenGL ES alone draws the built-in vtlook.
//! - ADR-1304 D6: a refused compile drops the whole stack of the vtlook's filters, with one log line.

use std::sync::Arc;

use vtium_render::Orientation;
use vtium_render::gpu::{
    Chain, Config, DesktopGl, Error, ErrorKind, Gl, InputKind, Linked, Piece, Pipeline, Size,
    Spatial,
};
use vtium_settings::vtlook::{self, Active, Options, Version};

use super::words;

/// A line the head logs about one shader in Ghostty's dialect, at its
/// level: `shader` is the filter's name, which the loop turns into the
/// vtlook, the filter's place and the shader's file. `report` holds the
/// lines of the shader's translation report, which the loop logs at
/// debug after the line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub shader: String,
    pub level: log::Level,
    pub text: String,
    pub report: Vec<String>,
}

/// Sets up a pipeline at `size`, turned as `orientation` says, with the
/// chain `spatial`, each shader in Ghostty's dialect in it translated for
/// `gl`'s desktop context, and gives the lines the head logs about those
/// shaders. With `whole_report`, each such shader that loaded is compiled
/// once more as text no shader cache holds, so that its report lists the
/// compiler's warnings; without it, nothing more is compiled and the
/// report leaves the warnings out. A chain with no such shader sets up as
/// it is, with no line. An error is the set-up's own, as
/// [`Pipeline::turned`] gives it.
pub fn pipeline<G: Gl>(
    gl: &mut G,
    size: Size,
    orientation: Orientation,
    spatial: &Spatial,
    whole_report: bool,
) -> Result<(Pipeline, Vec<Line>), Error> {
    let set_up = |gl: &mut G, spatial: Spatial| {
        let config = Config {
            spatial,
            ..Config::default()
        };
        Pipeline::turned(gl, size, orientation, config)
    };
    let Some((chain, first)) = first_desktop(spatial) else {
        return Ok((set_up(gl, spatial.clone())?, Vec::new()));
    };
    // a GL that refuses the version refuses the pipeline's desktop
    // compile too, which drops the vtlook's filters
    let (translated, context) = match translated(gl, chain) {
        Ok((t, c)) => (t, Ok(c)),
        Err(e) => (spatial.clone(), Err(e)),
    };
    let mut pipeline = set_up(gl, translated)?;
    if *pipeline.spatial() == Spatial::None {
        let warn = |shader: &str, text| Line {
            shader: shader.to_owned(),
            level: log::Level::Warn,
            text,
            report: Vec::new(),
        };
        let refused = pipeline.refused_ghostty().map(str::to_owned);
        let lines = match (&context, refused) {
            // the pipeline's note gives the same refusal at one remove
            (Err(e), _) => {
                pipeline.take_notes();
                vec![warn(&first, words::ghostty_needs_desktop(&e.detail))]
            }
            // the shader's file is at fault, and the driver's log gives
            // the file's own lines
            (Ok(_), Some(shader)) => pipeline
                .take_notes()
                .iter()
                .map(|note| warn(&shader, words::ghostty_refused(note)))
                .collect(),
            // the file is fine, and the note says that a tuned .vtshader
            // with a smaller reach can run on this display
            (Ok(_), None) if pipeline.unspanned() => pipeline
                .take_notes()
                .into_iter()
                .map(|note| warn(&first, note))
                .collect(),
            // a piece in vtium's own dialect is at fault: the head logs
            // the pipeline's note for the display, as for any chain
            (Ok(_), None) => Vec::new(),
        };
        return Ok((pipeline, lines));
    }
    let version = context.map(|c| c.version).unwrap_or_default();
    // a compile that fails here, as on a context lost since the set-up,
    // leaves the report with the drawing program's log
    let recompiled = whole_report.then(|| pipeline.desktop_recompiled(gl).unwrap_or_default());
    let lines = report(&pipeline, recompiled.as_deref())
        .into_iter()
        .map(|(shader, report)| Line {
            shader,
            level: log::Level::Info,
            text: words::ghostty_loaded(
                &version,
                report.uniforms,
                report.samplers,
                report.warnings,
            ),
            report: report.lines,
        })
        .collect();
    Ok((pipeline, lines))
}

/// The chain of `spatial`, with the name of its first shader in
/// Ghostty's dialect, when it holds one.
fn first_desktop(spatial: &Spatial) -> Option<(&Chain, String)> {
    let Spatial::Chain(chain) = spatial else {
        return None;
    };
    let first = chain.pieces().iter().find(|p| p.desktop())?;
    Some((chain, first.name().to_owned()))
}

/// `chain` with each shader in Ghostty's dialect translated for `gl`'s
/// desktop context, with its output encoded, and the context's version.
/// The GL's refusal of the version is the error, as is a version whose
/// GLSL does not take Ghostty's.
fn translated<G: Gl>(gl: &mut G, chain: &Chain) -> Result<(Spatial, DesktopGl), Error> {
    let desktop = gl.desktop_version()?;
    let version =
        Version::for_context(desktop.major, desktop.minor, desktop.pack_420).ok_or_else(|| {
            Error::new(
                ErrorKind::Compile,
                words::desktop_gl_too_old(&desktop.version),
            )
        })?;
    let options = Options {
        version,
        encode: true,
    };
    let refused = |e: vtium_render::gpu::Refused| Error::new(ErrorKind::Compile, e.to_string());
    let pieces = chain
        .pieces()
        .iter()
        .map(|p| match p.desktop() {
            true => {
                let source = vtlook::translate(p.code(), options).source;
                Piece::ghostty(p.name(), Arc::from(source)).map_err(refused)
            }
            false => Ok(p.clone()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let chain = Chain::new(pieces).map_err(refused)?;
    Ok((Spatial::Chain(chain), desktop))
}

/// A shader's translation report: its lines, and how many of them are
/// about a uniform that reads 0, about a sampler that reads black and
/// about a compiler warning. The count of warnings is `None` when the
/// report was not asked for whole, so that no compile gave the warnings.
#[derive(Default)]
struct Report {
    uniforms: usize,
    samplers: usize,
    warnings: Option<usize>,
    lines: Vec<String>,
}

/// The translation report of each shader in Ghostty's dialect that
/// `pipeline` draws, by the filter's name. From the uniforms its linked
/// program reads, a line for each name Ghostty gives a value and vtium
/// leaves at 0, each uniform of the shader's own, and each sampler other
/// than `iChannel0`. When the whole report is asked for, `recompiled`
/// holds each shader compiled once more as text no shader cache holds,
/// in the order of `pipeline`'s, and its driver's log gives a line for
/// each compiler warning; a shader missing there takes the log of the
/// program that draws. With `recompiled` `None`, the report holds no
/// warning.
///
/// References:
/// - ADR-1304 D20, "the translation report": the lines come from the linked program's active uniforms and from the compiler's log, never from reading the code.
/// - ADR-1304 D20, its note of 2026-12-08: the warnings come from the report's own compile, which no cache skips.
fn report(pipeline: &Pipeline, recompiled: Option<&[(&str, Linked)]>) -> Vec<(String, Report)> {
    pipeline
        .desktop_linked()
        .into_iter()
        .enumerate()
        .map(|(i, (shader, linked))| {
            let mut report = Report::default();
            for a in &linked.actives {
                let sampler = a.kind == Some(InputKind::Texture);
                let (count, line) = match vtlook::active_uniform(&a.name, sampler) {
                    Active::Ghostty(u) if u.given.reported() => {
                        (&mut report.uniforms, words::uniform_not_provided(u.name))
                    }
                    Active::Own(name) => (&mut report.uniforms, words::uniform_of_its_own(name)),
                    Active::Sampler(name) => {
                        (&mut report.samplers, words::sampler_reads_black(name))
                    }
                    Active::Input | Active::Ghostty(_) => continue,
                };
                *count = count.saturating_add(1);
                report.lines.push(line);
            }
            if let Some(recompiled) = recompiled {
                let log = recompiled.get(i).map_or(&linked.log, |(_, l)| &l.log);
                let mut count = 0_usize;
                for (line, message) in warnings(log) {
                    count = count.saturating_add(1);
                    report.lines.push(words::compiler_warning(line, message));
                }
                report.warnings = Some(count);
            }
            (shader.to_owned(), report)
        })
        .collect()
}

/// The compiler's warnings in `log`, the driver's log of a compile that
/// succeeded, one for each line of the log that holds text: the line of
/// the shader's file that the warning names, when the log's line starts
/// with a place in Mesa's form, `0:27(5): `, or in NVIDIA's, `0(27) : `,
/// and the driver's message after that place and the word `warning`. A
/// line in another form is the message whole, with no line of the file.
/// The translation's `#line 1` directive makes the compiler count the
/// lines of the author's file.
///
/// References:
/// - ADR-1304 D20, "the translation report": each warning the driver gives is a line, with the line of the `.glsl` file that the `#line 1` directive gives it.
pub(super) fn warnings(log: &str) -> impl Iterator<Item = (Option<u32>, &str)> {
    log.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| match place(l) {
            Some((line, rest)) => {
                let rest = rest.trim_start();
                let message = rest
                    .strip_prefix("warning")
                    .map_or(rest, |m| m.trim_start_matches(':').trim_start());
                (Some(line), message)
            }
            None => (None, l),
        })
}

/// The line of the shader's file that a line of a compiler's log names at
/// its start, in Mesa's form `0:27(5):` or NVIDIA's `0(27) :`, with the
/// rest of the log's line after the place.
fn place(l: &str) -> Option<(u32, &str)> {
    let (source, rest) = l.split_at(l.find(|c: char| !c.is_ascii_digit())?);
    if source.is_empty() {
        return None;
    }
    let (number, rest) = if let Some(rest) = rest.strip_prefix(':') {
        // Mesa: source:line(column):
        let (number, rest) = rest.split_once('(')?;
        let (column, rest) = rest.split_once("):")?;
        column.parse::<u32>().ok()?;
        (number, rest)
    } else {
        // NVIDIA: source(line) :
        let (number, rest) = rest.strip_prefix('(')?.split_once(')')?;
        (number, rest.trim_start().strip_prefix(':')?)
    };
    Some((number.parse().ok()?, rest))
}
