//! Words of `gpu`: the log lines, errors and texts that its
//! files show a person.

use std::fmt;

/// How `End::fmt` writes a `End` as text.
pub const GL_ERROR_TWO_DISPLAYS: &str = "a GL error in two of a display's frames in a row";

/// How `End::fmt` writes a `End` as text.
pub fn gl_error_displays_last<R>(
    failed_in_window: impl fmt::Display,
    window: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "a GL error in {failed_in_window} of a display's last {window} frames"
    ))
}

/// An error that `Result::target` gives.
pub const IMPORT_KEPT_LOST: &str = "an import kept and lost";

/// Text that `HeadGpu::hold` shows or passes on.
pub fn display_refused_again_after(trips_back: impl fmt::Display, e: impl fmt::Display) -> String {
    format!(
        "a display refused the GPU path again after {trips_back} trips back to the GPU path in this run, the last {e}"
    )
}

/// Text that `HeadGpu::failed` shows or passes on.
pub fn the_last(end: impl fmt::Display, e: impl fmt::Display) -> String {
    format!("{end}, the last {e}")
}

/// An error that `HeadGpu::raise_a_set_up_fault` gives.
#[cfg(any(test, feature = "test-hooks"))]
pub const TESTS_GPU_TOO_SMALL: &str = "the test's GPU is too small for the display";

/// An error that `HeadGpu::set_up` gives.
pub fn x_buffer_passes_gpus(
    width: impl fmt::Display,
    height: impl fmt::Display,
    renderbuffer: impl fmt::Display,
    width2: impl fmt::Display,
    height2: impl fmt::Display,
) -> String {
    format!(
        "the display's {width}x{height} buffer is larger than the GPU's largest renderbuffer, {renderbuffer}, or its largest viewport, {width2}x{height2}"
    )
}

/// An error that `HeadGpu::draw_through` gives.
pub const DISPLAY_DRAWN_BEFORE_SET: &str = "a display drawn before its set-up";

/// The warning that a display draws the built-in vtlook because the
/// shader in Ghostty's dialect that its chain holds did not load on the
/// desktop context, `note` the pipeline's own reason, which carries the
/// driver's log. `ghostty::pipeline` gives it, and the loop logs it with
/// the shader's vtlook and file before it.
#[cfg(feature = "filters")]
pub fn ghostty_refused(note: impl fmt::Display) -> String {
    format!(
        "{note}. A shader in Ghostty's dialect must define Ghostty's function mainImage(out vec4 fragColor, in vec2 fragCoord)."
    )
}

/// The warning that a display draws the built-in vtlook because its chain
/// holds a shader in Ghostty's dialect and the GPU gives no desktop OpenGL
/// context that compiles it, `why` the GPU's reason. `ghostty::pipeline`
/// gives it, and the loop logs it with the shader's vtlook and file
/// before it.
#[cfg(feature = "filters")]
pub fn ghostty_needs_desktop(why: impl fmt::Display) -> String {
    format!(
        "vtium draws this display without the effects of the vtlook, because a shader in Ghostty's dialect cannot run on this GPU: {why}"
    )
}

/// The reason a GPU's desktop OpenGL context, `version` as the driver
/// names it, cannot compile a shader in Ghostty's dialect. The warning
/// that the display draws the built-in vtlook carries it.
#[cfg(feature = "filters")]
pub fn desktop_gl_too_old(version: impl fmt::Display) -> String {
    format!(
        "the GPU's desktop OpenGL, {version}, cannot compile Ghostty's GLSL, because that version is older than 4.2 and has no GL_ARB_shading_language_420pack"
    )
}

/// The line, at info, that a shader in Ghostty's dialect loaded on the
/// desktop OpenGL context `version`, with the count of each kind of line
/// in its translation report: `uniforms` lines about a uniform that reads
/// 0, `samplers` about a sampler that reads black, and `warnings` about a
/// compiler warning. `warnings` is `None` when vtium does not log at
/// debug, so that no compile gave the warnings: the line then counts the
/// rest and says that the debug setting logs the whole report.
/// `ghostty::pipeline` gives it once at each set-up of a display's
/// pipeline.
#[cfg(feature = "filters")]
pub fn ghostty_loaded(
    version: impl fmt::Display,
    uniforms: usize,
    samplers: usize,
    warnings: Option<usize>,
) -> String {
    let counts = [
        (uniforms > 0).then(|| uniforms_set_to_0(uniforms)),
        (samplers > 0).then(|| samplers_read_black(samplers)),
        warnings.filter(|&w| w > 0).map(compiler_warnings),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ");
    let lines = uniforms.saturating_add(samplers);
    match (warnings, lines.saturating_add(warnings.unwrap_or(0))) {
        (Some(_), 0) => format!(
            "loaded in Ghostty's dialect on the desktop OpenGL context {version}. The translation report is empty."
        ),
        (Some(_), 1) => format!(
            "loaded in Ghostty's dialect on the desktop OpenGL context {version}. The translation report has 1 line: {counts}. vtium's debug log lists the line."
        ),
        (Some(_), n) => format!(
            "loaded in Ghostty's dialect on the desktop OpenGL context {version}. The translation report has {n} lines: {counts}. vtium's debug log lists the lines."
        ),
        (None, 0) => format!(
            "loaded in Ghostty's dialect on the desktop OpenGL context {version}. The translation report names no uniform or sampler. With the debug setting on, vtium logs the whole report and the compiler's warnings."
        ),
        (None, 1) => format!(
            "loaded in Ghostty's dialect on the desktop OpenGL context {version}. The translation report has 1 line, without the compiler's warnings: {counts}. With the debug setting on, vtium logs the whole report and the compiler's warnings."
        ),
        (None, n) => format!(
            "loaded in Ghostty's dialect on the desktop OpenGL context {version}. The translation report has {n} lines, without the compiler's warnings: {counts}. With the debug setting on, vtium logs the whole report and the compiler's warnings."
        ),
    }
}

/// How [`ghostty_loaded`] counts `n` lines of a translation report about a
/// uniform that reads 0.
#[cfg(feature = "filters")]
fn uniforms_set_to_0(n: usize) -> String {
    match n {
        1 => "1 uniform set to 0".to_owned(),
        n => format!("{n} uniforms set to 0"),
    }
}

/// How [`ghostty_loaded`] counts `n` lines of a translation report about a
/// sampler that reads black.
#[cfg(feature = "filters")]
fn samplers_read_black(n: usize) -> String {
    match n {
        1 => "1 sampler that reads black".to_owned(),
        n => format!("{n} samplers that read black"),
    }
}

/// How [`ghostty_loaded`] counts `n` lines of a translation report about a
/// compiler warning.
#[cfg(feature = "filters")]
fn compiler_warnings(n: usize) -> String {
    match n {
        1 => "1 compiler warning".to_owned(),
        n => format!("{n} compiler warnings"),
    }
}

/// A line of a translation report: the shader reads `name`, which Ghostty
/// gives a value and vtium does not yet.
#[cfg(feature = "filters")]
pub fn uniform_not_provided(name: impl fmt::Display) -> String {
    format!("uniform {name}: the uniform reads as 0, because vtium does not set the uniform")
}

/// A line of a translation report: the shader reads `name`, a uniform it
/// declares itself, which nothing sets.
#[cfg(feature = "filters")]
pub fn uniform_of_its_own(name: impl fmt::Display) -> String {
    format!(
        "uniform {name}: the uniform reads as 0. The shader declares the uniform itself, and vtium does not set the uniform."
    )
}

/// A line of a translation report: the shader reads the sampler `name`,
/// which is not `iChannel0` and samples a texture of one black pixel.
#[cfg(feature = "filters")]
pub fn sampler_reads_black(name: impl fmt::Display) -> String {
    format!(
        "sampler {name}: each read of the sampler returns black, because vtium gives only iChannel0"
    )
}

/// A line of a translation report: the compiler warned `message`, as the
/// driver words it, about the line `line` of the shader's file, or about
/// no line the driver's log names.
#[cfg(feature = "filters")]
pub fn compiler_warning(line: Option<u32>, message: impl fmt::Display) -> String {
    match line {
        Some(line) => format!("line {line}: compiler warning: {message}"),
        None => format!("compiler warning: {message}"),
    }
}
