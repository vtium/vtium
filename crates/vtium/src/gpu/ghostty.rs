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
//! refuses to compile is dropped the same way. Either way the head logs
//! one warning that names the shader and carries the pipeline's reason.
//!
//! Once a chain links, the head logs that each shader loaded on the
//! desktop context, and its translation report: a line for each uniform
//! the linked program reads that Ghostty gives a value and vtium leaves at
//! 0, each uniform of the shader's own, and each sampler other than
//! `iChannel0`, which reads black. A name Ghostty itself leaves at 0 makes
//! no line.
//!
//! References:
//! - ADR-1304 D20, "the translation": vtium translates at every load and keeps no cache of translations.
//! - ADR-1304 D20, "the translation report": its lines for the uniforms and samplers, and the short form logged once each time vtium loads the shader.
//! - ADR-1304 D20, "desktop GL syntax compiled as desktop GLSL": the version line comes from the desktop context the driver gives, and only a look that holds a Ghostty shader makes that context.
//! - ADR-1304 D20, its note of 2026-12-07: alpha.15 builds the desktop path alone, so a GPU that offers OpenGL ES alone draws the built-in vtlook.
//! - ADR-1304 D6: a refused compile drops the whole stack of the vtlook's filters, with one log line.

use std::sync::Arc;

use vtium_render::Orientation;
use vtium_render::gpu::{
    Chain, Config, DesktopGl, Error, ErrorKind, Gl, InputKind, Piece, Pipeline, Size, Spatial,
};
use vtium_settings::vtlook::{self, Active, Options, Version};

use super::words;

/// A line the head logs about one shader in Ghostty's dialect, at its
/// level: `shader` is the filter's name, which the loop turns into the
/// vtlook, the filter's place and the shader's file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub shader: String,
    pub level: log::Level,
    pub text: String,
}

/// Sets up a pipeline at `size`, turned as `orientation` says, with the
/// chain `spatial`, each shader in Ghostty's dialect in it translated for
/// `gl`'s desktop context, and gives the lines the head logs about those
/// shaders. A chain with no such shader sets up as it is, with no line.
/// An error is the set-up's own, as [`Pipeline::turned`] gives it.
pub fn pipeline<G: Gl>(
    gl: &mut G,
    size: Size,
    orientation: Orientation,
    spatial: &Spatial,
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
        let warn = |text| Line {
            shader: first.clone(),
            level: log::Level::Warn,
            text,
        };
        let notes = pipeline.take_notes();
        let lines = match &context {
            Ok(_) => notes
                .iter()
                .map(|note| warn(words::ghostty_refused(note)))
                .collect(),
            // the pipeline's note gives the same refusal at one remove
            Err(e) => vec![warn(words::ghostty_needs_desktop(&e.detail))],
        };
        return Ok((pipeline, lines));
    }
    let version = context.map(|c| c.version).unwrap_or_default();
    let mut lines = Vec::new();
    for (shader, report) in report(&pipeline) {
        lines.push(Line {
            shader: shader.clone(),
            level: log::Level::Info,
            text: words::ghostty_loaded(&version, report.len()),
        });
        lines.extend(report.into_iter().map(|text| Line {
            shader: shader.clone(),
            level: log::Level::Info,
            text,
        }));
    }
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

/// The translation report of each shader in Ghostty's dialect that
/// `pipeline` draws, by the filter's name, from the uniforms its linked
/// program reads: a line for each name Ghostty gives a value and vtium
/// leaves at 0, each uniform of the shader's own, and each sampler other
/// than `iChannel0`.
///
/// References:
/// - ADR-1304 D20, "the translation report": the lines come from the linked program's active uniforms, never from reading the code.
pub fn report(pipeline: &Pipeline) -> Vec<(String, Vec<String>)> {
    pipeline
        .desktop_uniforms()
        .into_iter()
        .map(|(shader, active)| {
            let lines = active
                .iter()
                .filter_map(|a| {
                    let sampler = a.kind == Some(InputKind::Texture);
                    match vtlook::active_uniform(&a.name, sampler) {
                        Active::Ghostty(u) if u.given.reported() => {
                            Some(words::uniform_not_provided(u.name))
                        }
                        Active::Own(name) => Some(words::uniform_of_its_own(name)),
                        Active::Sampler(name) => Some(words::sampler_reads_black(name)),
                        Active::Input | Active::Ghostty(_) => None,
                    }
                })
                .collect();
            (shader.to_owned(), lines)
        })
        .collect()
}
