//! The GPU path's screens (ADR-1303 D1, "How the GPU path is judged"; D11
//! part 3).
//!
//! Each screen the GPU path draws is drawn through `Renderer::draw_gpu` on
//! a GL, presented into buffers the GL makes in memory and read back, and
//! judged against the CPU path's drawing of the same screen. The CPU path
//! is the standard, judged exactly against the screen's baseline by the run;
//! the GPU path is judged within its own sidecar, `gpu/<screen>.tol` in
//! this tree, never the baseline's, and no mask hides a GPU difference. The
//! sidecars are exact for now, the maintainer's decision of 2026-11-03,
//! since every screen measured no difference on llvmpipe.
//!
//! The GPU path draws every orientation in color. A 1-bit screen waits for
//! present's depth reduction; [`waits`] says so.
//!
//! The GL is any [`Gl`]: Mesa's llvmpipe in every run, through
//! vtium-platform's software context and the binary's adapter ([`llvmpipe`]),
//! and the tests' stand-in, which draws nothing, in some self-tests.
//!
//! A screen whose vtlook holds spatial filters draws through the chain of
//! the packaged shader files, [`SHADERS`], built as the console builds a
//! display's chain. Scanlines and the mask draw on the CPU path too, so
//! their screens are judged as the others are. The screens only the GPU
//! path draws, [`GpuOnly`], are judged by [`only_reports`]: against tier
//! 2's own Rust version of the formula ([`crate::reference`]), against a
//! baseline of their own, or against their drawing in one tile. A screen
//! drawn on the frame clock draws its frames at the ticks its
//! [`Clock`] gives, set on the pipeline as the head sets them, and is
//! judged against its baseline and against tier 2's Rust version of its
//! shader's formula ([`crate::clock`]). A screen drawn while the grid
//! slides sets each frame's lag on the renderer through
//! `Renderer::set_slide`, as the head sets it, and is judged against its
//! baseline and against tier 2's model of the slide ([`crate::slide`]). A
//! screen of a shader in Ghostty's dialect sets its display's pipeline up
//! through the console's own set-up of such a shader
//! (`vtium::gpu::ghostty::pipeline`), which translates the author's file
//! for the desktop OpenGL context, and is judged against its baseline.
//!
//! References:
//! - ADR-1304 D3: the spatial filters' chain, and scanlines and the mask on the CPU path.
//! - ADR-1304, Verification, "Tier 2 judges each filter" and "The reach holds across tiles".
//! - ADR-1305 D5: the head sets each frame's tick on the pipeline.
//! - ADR-1305, Verification, "Tier 2": roll at fixed ticks and afterglow through a fixed sequence of frames.
//! - ADR-1310 D5: the row slot on the GPU path, and the lag the head hands the renderer each frame.
//! - ADR-1304 D20: a shader in Ghostty's dialect, translated at every set-up and drawn on the desktop OpenGL context.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use vtium_font::{Face, Font};
use vtium_render::gpu::{
    Batch, Chain, Config as GpuConfig, Draw, DrawTarget, Error, Fence, Format, Gl, Limits,
    PictureStep, Piece, Pipeline, Program, Size, Source, Spatial, Texture, Tick,
};
use vtium_render::{Canvas, Config, Depth, Orientation, Picture, Placed, Rect, Renderer, Surface};
use vtium_term::Age;

use crate::compare::{Comparison, Verdict, compare, diff_image};
use crate::draw::{self, Paint, Screen};
use crate::ppm::Image;
use crate::report::{CaseReport, Status};
use crate::runner::{self, Judged as BaselineJudged};
use crate::screens::{
    Clock, ClockTick, Ghostty, GpuOnly, Judge, Slide, formula_name, gpu_only_name, model_name,
};
use crate::tol::Tolerance;

/// The shader files vtium ships, in `crates/vtium/install/shaders`, by
/// their filter's name, with their text: what a vtlook's spatial filters
/// draw with on the GPU path.
pub const SHADERS: &[(&str, &str)] = &[
    (
        "scanlines",
        include_str!("../../../crates/vtium/install/shaders/scanlines.vtshader"),
    ),
    (
        "sharpen",
        include_str!("../../../crates/vtium/install/shaders/sharpen.vtshader"),
    ),
    (
        "mask",
        include_str!("../../../crates/vtium/install/shaders/mask.vtshader"),
    ),
    (
        "curvature",
        include_str!("../../../crates/vtium/install/shaders/curvature.vtshader"),
    ),
    (
        "glow",
        include_str!("../../../crates/vtium/install/shaders/glow.vtshader"),
    ),
    (
        "roll",
        include_str!("../../../crates/vtium/install/shaders/roll.vtshader"),
    ),
    (
        "afterglow",
        include_str!("../../../crates/vtium/install/shaders/afterglow.vtshader"),
    ),
];

/// The chain of spatial filters `screen`'s vtlook draws with on a display
/// whose upright frame is `width` by `height`: each filter read from its
/// text in `shaders` by vtium-settings's shader reader, as vtium reads it
/// from the package's shader folder, and joined by vtium-gpu's `chain`, as
/// the console joins a display's chain. `Spatial::None` for a screen whose
/// vtlook holds no spatial filter, or that has no vtlook. A filter with no
/// text in `shaders` is an error, never left out.
pub fn spatial(
    screen: &Screen,
    shaders: &[(&str, &str)],
    (width, height): (u32, u32),
) -> Result<Spatial, String> {
    use vtium_settings::vtlook::{PACKAGE_SHADERS, SHADER_SUFFIX, read_shader};
    let Some(mut look) = draw::vtlook(screen)? else {
        return Ok(Spatial::None);
    };
    // the reader with no shader folder reads each spatial filter against
    // the declaration of its name; its shader file joins it here
    let named = std::mem::take(&mut look.spatial)
        .into_iter()
        .chain(std::mem::take(&mut look.planned));
    for mut f in named {
        let name = f.declaration.name;
        let text = shaders
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| *t)
            .ok_or_else(|| format!("the vtlook names {name}, which has no shader file"))?;
        let file = Path::new(PACKAGE_SHADERS).join(format!("{name}{SHADER_SUFFIX}"));
        let shader = read_shader(name, &file, text.as_bytes())
            .map_err(|faults| format!("{}: {faults:?}", file.display()))?;
        f.declaration = shader.declaration();
        f.shader = Some(Arc::new(shader));
        look.spatial.push(f);
    }
    vtium_gpu::chain(&look, width, height)
        .map_err(|failure| format!("the vtlook's chain at {width}x{height}: {failure:?}"))
}

/// The chain of a screen drawn on `clock`, on a display whose upright
/// frame is `width` by `height`: the clock's one shader, at its defaults,
/// joined by vtium-gpu's `chain` as the console joins a display's chain.
pub fn clock_spatial(
    clock: &Clock,
    shaders: &[(&str, &str)],
    (width, height): (u32, u32),
) -> Result<Spatial, String> {
    let look = crate::clock::look(clock, shaders)?;
    vtium_gpu::chain(&look, width, height)
        .map_err(|failure| format!("the clock's chain at {width}x{height}: {failure:?}"))
}

/// The chain of a display that draws the shader in Ghostty's dialect
/// `ghostty`: one piece that holds the author's file as it was read, as
/// the console's vtlook gives such a shader to the render thread.
pub fn ghostty_spatial(ghostty: &Ghostty) -> Result<Spatial, String> {
    let piece = Piece::ghostty(ghostty.name, Arc::from(ghostty.code))
        .map_err(|e| format!("{}.glsl: {e}", ghostty.name))?;
    Chain::new(vec![piece])
        .map(Spatial::Chain)
        .map_err(|e| format!("{}.glsl: {e}", ghostty.name))
}

/// A display's pipeline at `size`, turned as `orientation` says, whose
/// chain `chain` holds the shader in Ghostty's dialect `ghostty`, set up
/// as the console sets it up: translated for `gl`'s desktop OpenGL
/// context and linked; with the lines of the shader's translation report.
/// An error, with the pipeline freed, when the set-up logs a warning,
/// which means the display draws the built-in vtlook, or when it logs no
/// line that the shader loaded.
fn ghostty_pipeline<G: Gl>(
    gl: &mut G,
    ghostty: &Ghostty,
    (size, orientation): (Size, Orientation),
    chain: &Spatial,
) -> Result<(Pipeline, Vec<String>), String> {
    let (pipeline, lines) = vtium::gpu::ghostty::pipeline(gl, size, orientation, chain, true)
        .map_err(|e| format!("the GPU path: {e}"))?;
    let loaded: Vec<_> = lines
        .iter()
        .filter(|l| l.shader == ghostty.name && l.level == log::Level::Info)
        .collect();
    let report = match loaded.as_slice() {
        _ if lines.iter().any(|l| l.level != log::Level::Info) => Err(format!(
            "the set-up warned: {}",
            lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("; ")
        )),
        [line] => Ok(line.report.clone()),
        _ => Err(format!(
            "{}.glsl logged {} lines that it loaded, not one",
            ghostty.name,
            loaded.len()
        )),
    };
    match report {
        Ok(report) => Ok((pipeline, report)),
        Err(fault) => {
            let _ = pipeline.free(gl);
            Err(fault)
        }
    }
}

/// The translation report of the shader in Ghostty's dialect `ghostty` on
/// `gl`, set up as the console sets it up on a display of the shader
/// card's size, 432x224; an error when the set-up warns.
pub fn ghostty_report<G: Gl>(gl: &mut G, ghostty: &Ghostty) -> Result<Vec<String>, String> {
    let chain = ghostty_spatial(ghostty)?;
    let size = (Size::new(432, 224), Orientation::Normal);
    let (pipeline, report) = ghostty_pipeline(gl, ghostty, size, &chain)?;
    pipeline
        .free(gl)
        .map_err(|e| format!("the GPU path: {e}"))?;
    Ok(report)
}

/// The size of the upright frame of a display of `width` by `height`
/// turned as `orientation` says: its sides swap at a quarter turn.
fn upright(orientation: Orientation, (width, height): (u32, u32)) -> (u32, u32) {
    match orientation {
        Orientation::Right | Orientation::Left => (height, width),
        Orientation::Normal | Orientation::UpsideDown => (width, height),
    }
}

/// Why the GPU path does not draw `screen` yet, or `None` when it does.
pub fn waits(screen: &Screen) -> Option<&'static str> {
    if screen.depth == Depth::One {
        return Some("a 1-bit display waits for present's depth reduction (ADR-1301)");
    }
    // the CPU path draws the rows of history above a grid placed at the
    // bottom into the spare lines, and the GPU path still draws the
    // border's color there; a centred grid draws no row of history
    if screen.scrollback > 0 && screen.placement != vtium_render::Placement::Centred {
        return Some(
            "the GPU path waits for the rows of history above the screen in the spare lines (ADR-1310 D10)",
        );
    }
    None
}

/// The GPU path on the GL `gl`, drawing pictures at another size by
/// `step`, and a vtlook's spatial filters with the shader files `shaders`.
/// With a `clock`, it draws the screen's frames on the frame clock instead,
/// through the clock's shader, and gives them stacked. With a `slide`, it
/// draws the screen's frames at the slide's lags, and gives them stacked.
/// With a `ghostty`, it draws the screen through that shader in Ghostty's
/// dialect, set up as the console sets it up, at its ticks when it has
/// them, and gives them stacked.
pub struct Gpu<'g, G: Gl> {
    pub gl: &'g mut G,
    pub step: PictureStep,
    pub shaders: &'g [(&'static str, &'static str)],
    pub clock: Option<&'static Clock>,
    pub slide: Option<&'static Slide>,
    pub ghostty: Option<&'static Ghostty>,
}

/// A display of two buffers the GL made, each knowing the frame it holds,
/// as `draw`'s display does.
struct Buffers {
    targets: [DrawTarget; 2],
    shown: [Option<u64>; 2],
    back: usize,
    swaps: u64,
}

impl Buffers {
    fn age(&self) -> u32 {
        self.shown[self.back].map_or(0, |n| u32::try_from(self.swaps - n + 1).unwrap_or(u32::MAX))
    }

    fn swap(&mut self) {
        self.swaps += 1;
        self.shown[self.back] = Some(self.swaps);
        self.back ^= 1;
    }
}

/// One frame of the terminal's screen through the GPU path into the back
/// buffer, swapped when it drew anything, as a display swaps. With the
/// wire option, the frame crosses the screen's codec first.
fn frame<G: Gl, F: Face>(
    gl: &mut G,
    pipeline: &mut Pipeline,
    r: &mut Renderer<F>,
    buffers: &mut Buffers,
    (session, since, phase, arrow): (
        &mut draw::Session,
        &mut Age,
        draw::Phase,
        Option<(u32, u32)>,
    ),
    overlays: &[Placed],
) -> Result<(), String> {
    #[cfg(feature = "wire")]
    if let Some((snapshot, upto, pointer)) = session.crossed(0)? {
        r.set_pointer_shape(pointer);
        let frame = snapshot.frame(*since);
        let state = vtium_render::DrawState {
            pointer: arrow,
            ..phase.state(frame.palette().bg())
        };
        let age = buffers.age();
        let target = &buffers.targets[buffers.back];
        let drew = !r
            .draw_gpu(gl, pipeline, &frame, target, age, &state, overlays)
            .map_err(|e| format!("the GPU path: {e}"))?
            .damage
            .is_empty();
        *since = upto;
        if drew {
            buffers.swap();
        }
        return Ok(());
    }
    let term = &mut session.term;
    r.set_pointer_shape(term.pointer_shape());
    let state = vtium_render::DrawState {
        pointer: arrow,
        ..phase.state(term.palette().bg())
    };
    let age = buffers.age();
    let drew = {
        let frame = term.screen().frame(term.palette(), *since);
        let target = &buffers.targets[buffers.back];
        !r.draw_gpu(gl, pipeline, &frame, target, age, &state, overlays)
            .map_err(|e| format!("the GPU path: {e}"))?
            .damage
            .is_empty()
    };
    *since = term.screen_mut().checkpoint();
    if drew {
        buffers.swap();
    }
    Ok(())
}

/// What the console draws over `screen`, as the GPU path takes it: each
/// area the overlay covers, read back from the CPU path's drawing of it
/// alone, notice first and mark after.
fn overlays<F: Face>(
    screen: &Screen,
    r: &Renderer<F>,
    (w, h): (u32, u32),
) -> Result<Vec<Placed>, String> {
    let Some(overlay) = draw::console_overlay(screen)? else {
        return Ok(Vec::new());
    };
    let mut canvas = Canvas::new(w, h, 0);
    let areas = overlay.draw(
        r,
        (screen.cols, screen.rows),
        screen.orientation,
        &mut canvas,
    );
    if areas.is_empty() {
        return Err("the overlay drew nothing".to_owned());
    }
    // the GPU path takes the overlay upright, in the text's view: each
    // area is mapped back into the view, and each of its pixels read from
    // the display pixel the CPU path turned it to
    let surface = Surface {
        width: w,
        height: h,
        orientation: screen.orientation,
        depth: r.depth(),
    };
    areas
        .iter()
        .map(|a| {
            let v = surface.view_area(Rect {
                x: a.x,
                y: a.y,
                width: a.width,
                height: a.height,
            });
            let pixels = (v.y..v.y + v.height)
                .flat_map(|y| (v.x..v.x + v.width).map(move |x| (x, y)))
                .map(|(x, y)| {
                    let (dx, dy) = surface.place(x, y);
                    canvas.pixel(dx, dy).ok_or_else(|| {
                        format!("the overlay's view pixel {x},{y} turns to {dx},{dy}, past the {w}x{h} display")
                    })
                })
                .collect::<Result<Vec<u32>, String>>()?;
            let picture = Picture::from_pixels(v.width, v.height, pixels)
                .ok_or("an overlay's area past the display")?;
            Ok(Placed {
                x: v.x,
                y: v.y,
                picture,
            })
        })
        .collect()
}

/// Reads `target` back as an image.
fn read<G: Gl>(gl: &mut G, target: &DrawTarget) -> Result<Image, String> {
    let size = target.size();
    let mut rgba = vec![0u8; size.width as usize * size.height as usize * 4];
    gl.read(target, size.rect(), &mut rgba)
        .map_err(|e| format!("reading the buffer back: {e}"))?;
    let rgb = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, _]| [r, g, b])
        .collect();
    Image::new(size.width, size.height, rgb).ok_or_else(|| "an empty buffer".to_owned())
}

impl<G: Gl> Gpu<'_, G> {
    fn draw<F: Face>(
        &mut self,
        screen: &Screen,
        make_font: &impl Fn() -> Font<F>,
        config: Config,
        pipeline: &mut Pipeline,
        buffers: &mut Buffers,
    ) -> Result<Image, String> {
        let ticks = self
            .clock
            .map(|c| c.ticks)
            .or(self.ghostty.and_then(|g| g.ticks));
        if let Some(ticks) = ticks {
            return self.draw_clock(screen, ticks, make_font, config, pipeline, buffers);
        }
        if let Some(slide) = self.slide.or(screen.slide) {
            return self.draw_slide(screen, slide, make_font, config, pipeline, buffers);
        }
        let gl = &mut *self.gl;
        let font = make_font();
        let made = draw::picture_cell(screen, font.cell());
        let (term, w, h) = draw::prepare(screen, &font)?;
        let mut term = draw::Session::new(term)?;
        let mut r = draw::renderer(screen, font, (w, h), draw::screen_config(screen, config))?;
        // the GPU path draws the vtlook's spatial filters in its chain, so
        // the CPU path's own versions stay off, as on a head drawn there
        r.set_spatial_cpu(&[]);
        let mut since = Age::NEVER;
        let mut step = |gl: &mut G, r: &mut Renderer<F>, term: &mut draw::Session, o: &[Placed]| {
            frame(
                gl,
                pipeline,
                r,
                buffers,
                (term, &mut since, screen.phase, screen.arrow),
                o,
            )
        };
        step(gl, &mut r, &mut term, &[])?;
        if let Some(next) = screen.next {
            draw::later(screen, &mut term.term, 1, made)?;
            step(gl, &mut r, &mut term, &[])?;
            draw::feed_next(&mut term.term, next)?;
            draw::later(screen, &mut term.term, 2, made)?;
            step(gl, &mut r, &mut term, &[])?;
            draw::later(screen, &mut term.term, 3, made)?;
            step(gl, &mut r, &mut term, &[])?;
        }
        // the console's drawing over the last frame, in a frame of its own
        let over = overlays(screen, &r, (w, h))?;
        if !over.is_empty() {
            step(gl, &mut r, &mut term, &over)?;
        }
        if screen.next.is_some() && over.is_empty() {
            let back = read(gl, &buffers.targets[buffers.back])?;
            let front = read(gl, &buffers.targets[buffers.back ^ 1])?;
            if back != front {
                return Err("the two buffers differ after the last frame".to_owned());
            }
        }
        read(gl, &buffers.targets[buffers.back ^ 1])
    }

    /// Draws `screen`'s frames on the frame clock, one at each of
    /// `ticks`, set on the pipeline before the frame as the head
    /// sets them, and gives the picture shown after each, stacked from the
    /// top by `clock::stack`. The screen's second part is fed before the frame that says so.
    /// The clock stops after the last frame, which frees the history.
    fn draw_clock<F: Face>(
        &mut self,
        screen: &Screen,
        ticks: &[ClockTick],
        make_font: &impl Fn() -> Font<F>,
        config: Config,
        pipeline: &mut Pipeline,
        buffers: &mut Buffers,
    ) -> Result<Image, String> {
        let gl = &mut *self.gl;
        let font = make_font();
        let (term, w, h) = draw::prepare(screen, &font)?;
        let mut term = draw::Session::new(term)?;
        let mut r = draw::renderer(screen, font, (w, h), draw::screen_config(screen, config))?;
        r.set_spatial_cpu(&[]);
        let mut since = Age::NEVER;
        let mut before: Option<u64> = None;
        let mut drawn = Vec::with_capacity(ticks.len());
        for t in ticks {
            if t.next {
                let next = screen.next.ok_or("a frame feeds a second part, and none")?;
                draw::feed_next(&mut term.term, next)?;
            }
            // the delta is the time since the frame before, 0 on the first
            let delta = before.map_or(0, |b| t.nanos.saturating_sub(b));
            before = Some(t.nanos);
            pipeline
                .set_tick(gl, Some(Tick::new(t.nanos, t.frame, delta)))
                .map_err(|e| format!("the GPU path: {e}"))?;
            let shown = buffers.swaps;
            frame(
                gl,
                pipeline,
                &mut r,
                buffers,
                (&mut term, &mut since, screen.phase, screen.arrow),
                &[],
            )?;
            // every frame on the clock presents the whole buffer, an idle
            // screen's included
            if buffers.swaps == shown {
                return Err(format!(
                    "the frame at {} ns, frame {}, presented nothing",
                    t.nanos, t.frame
                ));
            }
            drawn.push(read(gl, &buffers.targets[buffers.back ^ 1])?);
        }
        pipeline
            .set_tick(gl, None)
            .map_err(|e| format!("the GPU path: {e}"))?;
        crate::clock::stack(&drawn)
    }

    /// Draws `screen`'s frames while its grid slides, one at each of
    /// `slide`'s steps, the step's lag set on the renderer before the frame
    /// as the head sets it, and gives the picture shown after each, stacked
    /// from the top by `clock::stack`. The screen's second part is fed
    /// before the frame that says so. Every frame presents something: a
    /// frame whose lag changed draws the grid's band again.
    fn draw_slide<F: Face>(
        &mut self,
        screen: &Screen,
        slide: &Slide,
        make_font: &impl Fn() -> Font<F>,
        config: Config,
        pipeline: &mut Pipeline,
        buffers: &mut Buffers,
    ) -> Result<Image, String> {
        let gl = &mut *self.gl;
        let font = make_font();
        let (term, w, h) = draw::prepare(screen, &font)?;
        let mut term = draw::Session::new(term)?;
        let mut r = draw::renderer(screen, font, (w, h), draw::screen_config(screen, config))?;
        r.set_spatial_cpu(&[]);
        let mut since = Age::NEVER;
        let mut drawn = Vec::with_capacity(slide.steps.len());
        for s in slide.steps {
            if s.next {
                let next = screen.next.ok_or("a frame feeds a second part, and none")?;
                draw::feed_next(&mut term.term, next)?;
            }
            r.set_slide(Some(s.lag));
            let shown = buffers.swaps;
            frame(
                gl,
                pipeline,
                &mut r,
                buffers,
                (&mut term, &mut since, screen.phase, screen.arrow),
                &[],
            )?;
            if buffers.swaps == shown {
                return Err(format!("the frame at a lag of {} presented nothing", s.lag));
            }
            drawn.push(read(gl, &buffers.targets[buffers.back ^ 1])?);
        }
        crate::clock::stack(&drawn)
    }
}

impl<G: Gl> Paint for Gpu<'_, G> {
    fn paint<F: Face, M: Fn() -> Font<F>>(
        &mut self,
        screen: &Screen,
        make_font: &M,
        config: Config,
    ) -> Result<Image, String> {
        let (w, h) = {
            let (_, w, h) = draw::prepare(screen, &make_font())?;
            (w, h)
        };
        let size = Size::new(w, h);
        let size_upright = upright(screen.orientation, (w, h));
        let chain = match (self.ghostty, self.clock) {
            (Some(ghostty), _) => ghostty_spatial(ghostty)?,
            (None, Some(clock)) => clock_spatial(clock, self.shaders, size_upright)?,
            (None, None) => spatial(screen, self.shaders, size_upright)?,
        };
        let gl = &mut *self.gl;
        let mut pipeline = match self.ghostty {
            Some(ghostty) => {
                let (pipeline, report) =
                    ghostty_pipeline(gl, ghostty, (size, screen.orientation), &chain)?;
                if report != ghostty.report {
                    let _ = pipeline.free(gl);
                    return Err(format!(
                        "{}.glsl's translation report is {report:?}, not {:?}",
                        ghostty.name, ghostty.report
                    ));
                }
                pipeline
            }
            None => {
                let slots = GpuConfig {
                    spatial: chain.clone(),
                    ..GpuConfig::default()
                };
                Pipeline::new(gl, size, slots).map_err(|e| format!("the GPU path: {e}"))?
            }
        };
        pipeline.set_picture_step(self.step);
        pipeline.limit_picture_textures(screen.largest_texture);
        let made = (gl.create_frame(size), gl.create_frame(size));
        let (a, b) = match made {
            (Ok(a), Ok(b)) => (a, b),
            (a, b) => {
                for t in [a, b].into_iter().flatten() {
                    let _ = gl.free_target(t);
                }
                let _ = pipeline.free(gl);
                return Err("the GPU path: no buffer".to_owned());
            }
        };
        let mut buffers = Buffers {
            targets: [a, b],
            shown: [None; 2],
            back: 0,
            swaps: 0,
        };
        let drawn = self
            .draw(screen, make_font, config, &mut pipeline, &mut buffers)
            .and_then(|img| {
                // a vtlook whose filters the driver refused draws the
                // built-in vtlook, which no screen of a vtlook may pass as;
                // a Ghostty shader's chain is its translation
                let notes = pipeline.take_notes();
                let kept = match self.ghostty {
                    Some(_) => matches!(pipeline.spatial(), Spatial::Chain(_)),
                    None => pipeline.spatial() == &chain,
                };
                if !kept || !notes.is_empty() {
                    return Err(format!(
                        "the pipeline dropped the vtlook's filters: {}",
                        notes.join("; ")
                    ));
                }
                Ok(img)
            });
        let gl = &mut *self.gl;
        let [a, b] = buffers.targets;
        let freed = gl
            .free_target(a)
            .and(gl.free_target(b))
            .and(pipeline.free(gl));
        let img = drawn?;
        freed.map_err(|e| format!("the GPU path: {e}"))?;
        Ok(img)
    }
}

/// One screen's GPU case: the comparison of the GPU path's drawing with the
/// CPU path's, or why it was not judged.
#[derive(Debug)]
pub struct GpuCase {
    pub name: &'static str,
    pub judged: Result<Judged, String>,
}

/// A judged GPU case.
#[derive(Debug)]
pub struct Judged {
    pub comparison: Comparison,
    /// The sidecar that judged it.
    pub tolerance: Tolerance,
    /// The GPU path's drawing.
    pub image: Image,
    /// The screen's pixels.
    pub area: u64,
}

impl Judged {
    /// The share of the screen's pixels that differ, in per cent.
    pub fn share(&self) -> f64 {
        self.comparison.pixels as f64 * 100.0 / self.area as f64
    }
}

/// The GPU path's sidecar for `name` under `root`, `gpu/<name>.tol`.
pub fn sidecar(root: &Path, name: &str) -> Result<Tolerance, String> {
    let path = root.join("gpu").join(format!("{name}.tol"));
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    Tolerance::parse(&text, &path.display().to_string())
}

/// Draws `screen` on the GPU path on `gl` and judges it against the CPU
/// path's drawing, within its sidecar under `root`.
pub fn judge<G: Gl>(screen: &Screen, root: &Path, gl: &mut G) -> Result<Judged, String> {
    let tolerance = sidecar(root, screen.name)?;
    judge_by(screen, gl, PictureStep::Scale, tolerance)
}

/// Draws a picture screen on the GPU path on `gl` with each picture at
/// another size drawn from the CPU path's copy, and judges it exactly
/// against the CPU path's drawing, with no sidecar: the copy step's
/// textures hold the CPU path's pixels, so it differs in none (ADR-1303
/// D1, D2).
pub fn judge_copy<G: Gl>(screen: &Screen, gl: &mut G) -> Result<Judged, String> {
    judge_by(screen, gl, PictureStep::Copy, Tolerance::default())
}

fn judge_by<G: Gl>(
    screen: &Screen,
    gl: &mut G,
    step: PictureStep,
    tolerance: Tolerance,
) -> Result<Judged, String> {
    let cpu = draw::draw(screen)?;
    let image = draw::draw_on(
        screen,
        &mut Gpu {
            gl,
            step,
            shaders: SHADERS,
            clock: None,
            slide: None,
            ghostty: None,
        },
    )?;
    let comparison = compare(&cpu, &image, &tolerance)?;
    Ok(Judged {
        comparison,
        tolerance,
        image,
        area: u64::from(cpu.width()) * u64::from(cpu.height()),
    })
}

/// Judges each of `screens` the GPU path draws, on `gl`.
pub fn cases<G: Gl>(screens: &[Screen], root: &Path, gl: &mut G) -> Vec<GpuCase> {
    screens
        .iter()
        .filter(|s| waits(s).is_none())
        .map(|s| GpuCase {
            name: s.name,
            judged: judge(s, root, gl),
        })
        .collect()
}

/// A GPU case's name in the report: its screen's, with `@gpu` after it.
pub fn case_name(screen: &str) -> String {
    format!("{screen}@gpu")
}

/// A picture screen's case of the CPU copy step: its screen's name, with
/// `@gpu-copy` after it.
pub fn copy_case_name(screen: &str) -> String {
    format!("{screen}@gpu-copy")
}

/// The report's case for each of `screens` on the GPU path, judged on
/// `gl`: pass, near or fail as the GPU path's sidecar says, an error when
/// the screen did not draw, and pending, with the reason, for a screen the
/// GPU path does not draw yet. Each drawing is written to `actual_dir`, and
/// each difference to `diff_dir`, under the case's name.
pub fn reports<G: Gl>(
    screens: &[Screen],
    root: &Path,
    gl: &mut G,
    (actual_dir, diff_dir): (&Path, &Path),
) -> Vec<CaseReport> {
    let mut out = Vec::new();
    for s in screens {
        let name = case_name(s.name);
        if let Some(why) = waits(s) {
            let mut r = CaseReport::new(&name, Status::Pending);
            r.note = Some(why.to_owned());
            out.push(r);
            continue;
        }
        out.push(report(
            &name,
            format!(
                "the GPU path's drawing of {}, judged against the CPU path's",
                s.name
            ),
            judge(s, root, gl),
            (actual_dir, diff_dir),
        ));
        if s.pictures.is_some() {
            out.push(report(
                &copy_case_name(s.name),
                format!(
                    "the GPU path's drawing of {} with its pictures from the CPU path's copies, judged exactly against the CPU path's",
                    s.name
                ),
                judge_copy(s, gl),
                (actual_dir, diff_dir),
            ));
        }
    }
    out
}

/// The report's case `name` for a judgement of the GPU path.
fn report(
    name: &str,
    description: String,
    judged: Result<Judged, String>,
    (actual_dir, diff_dir): (&Path, &Path),
) -> CaseReport {
    let mut r = CaseReport::new(name, Status::Error);
    r.description = Some(description);
    {
        match judged {
            Err(e) => r.note = Some(format!("not judged: {e}")),
            Ok(j) => {
                let c = &j.comparison;
                r.status = match c.verdict {
                    Verdict::Pass => Status::Pass,
                    Verdict::Near => Status::Near,
                    Verdict::Fail => Status::Fail,
                };
                r.tolerance = Some(j.tolerance.clone());
                r.pixels = c.pixels;
                r.max_delta = c.max_delta;
                r.regions = c.regions.clone();
                r.note = Some(format!(
                    "{:.3}% of the screen's pixels differ, by at most {}",
                    j.share(),
                    c.max_delta
                ));
                let actual = actual_dir.join(format!("{name}.ppm"));
                if fs::write(&actual, j.image.to_ppm()).is_ok() {
                    r.actual = Some(actual.display().to_string());
                }
                if c.pixels > 0 && c.size_mismatch.is_none() {
                    let diff = diff_dir.join(format!("{name}.ppm"));
                    let img = diff_image(&j.image, &j.tolerance, &c.points);
                    if fs::write(&diff, img.to_ppm()).is_ok() {
                        r.diff = Some(diff.display().to_string());
                    }
                }
            }
        }
    }
    r
}

/// A GL that passes every call to `gl` and reports a largest texture of
/// `texture` pixels a side, or `gl`'s own when that is smaller: the
/// pipeline then draws the upright frame, and each pass's intermediate
/// frame, in tiles that small, as on a GPU whose textures are smaller than
/// the display. The display's own buffers are still `gl`'s to make.
pub struct Limited<'g, G: Gl> {
    pub gl: &'g mut G,
    pub texture: u32,
}

impl<G: Gl> Gl for Limited<'_, G> {
    type Buffer = G::Buffer;

    fn limits(&self) -> Limits {
        let l = self.gl.limits();
        Limits {
            texture: l.texture.min(self.texture),
            ..l
        }
    }

    fn create_texture(&mut self, format: Format, size: Size) -> Result<Texture, Error> {
        self.gl.create_texture(format, size)
    }

    fn fill_texture(
        &mut self,
        texture: &Texture,
        rect: Rect,
        pixels: &[u8],
        stride: usize,
    ) -> Result<(), Error> {
        self.gl.fill_texture(texture, rect, pixels, stride)
    }

    fn create_volume(&mut self, side: u32, texels: &[u8]) -> Result<Texture, Error> {
        self.gl.create_volume(side, texels)
    }

    fn free_texture(&mut self, texture: Texture) -> Result<(), Error> {
        self.gl.free_texture(texture)
    }

    fn create_frame(&mut self, size: Size) -> Result<DrawTarget, Error> {
        self.gl.create_frame(size)
    }

    fn import_buffer(&mut self, buffer: &Self::Buffer) -> Result<DrawTarget, Error> {
        self.gl.import_buffer(buffer)
    }

    fn create_buffer(&mut self, size: Size) -> Result<DrawTarget, Error> {
        self.gl.create_buffer(size)
    }

    fn free_target(&mut self, target: DrawTarget) -> Result<(), Error> {
        self.gl.free_target(target)
    }

    fn compile(&mut self, source: &Source<'_>) -> Result<Program, Error> {
        self.gl.compile(source)
    }

    fn free_program(&mut self, program: Program) -> Result<(), Error> {
        self.gl.free_program(program)
    }

    fn clear(&mut self, target: &DrawTarget, rect: Rect, color: u32) -> Result<(), Error> {
        self.gl.clear(target, rect, color)
    }

    fn draw(&mut self, draw: &Draw<'_>) -> Result<(), Error> {
        self.gl.draw(draw)
    }

    fn copy_rect(
        &mut self,
        from: &DrawTarget,
        src: Rect,
        to: &DrawTarget,
        at: (u32, u32),
    ) -> Result<(), Error> {
        self.gl.copy_rect(from, src, to, at)
    }

    fn submit(&mut self, target: &DrawTarget) -> Result<Fence, Error> {
        self.gl.submit(target)
    }

    fn wait(&mut self, fence: Fence) -> Result<(), Error> {
        self.gl.wait(fence)
    }

    fn check(&mut self, batch: Batch) -> Result<(), Error> {
        self.gl.check(batch)
    }

    fn read(&mut self, target: &DrawTarget, rect: Rect, out: &mut [u8]) -> Result<(), Error> {
        self.gl.read(target, rect, out)
    }
}

/// Draws the screen only the GPU path draws, `case`'s, on `gl` with the
/// shader files `shaders`, with the largest texture held to `largest`
/// pixels a side when it is set. A screen drawn on the frame clock gives
/// its frames stacked from the top.
pub fn draw_only<G: Gl>(
    case: &GpuOnly,
    gl: &mut G,
    shaders: &[(&'static str, &'static str)],
    largest: Option<u32>,
) -> Result<Image, String> {
    let step = PictureStep::Scale;
    let screen = &case.screen;
    let (clock, slide, ghostty) = match case.judge {
        Judge::Clock(clock) => (Some(clock), None, None),
        Judge::Slide(slide) => (None, Some(slide), None),
        Judge::Ghostty(ghostty) => (None, None, Some(ghostty)),
        Judge::Reference | Judge::Baseline | Judge::OneTile { .. } => (None, None, None),
    };
    match largest {
        None => draw::draw_on(
            screen,
            &mut Gpu {
                gl,
                step,
                shaders,
                clock,
                slide,
                ghostty,
            },
        ),
        Some(texture) => {
            let mut limited = Limited { gl, texture };
            draw::draw_on(
                screen,
                &mut Gpu {
                    gl: &mut limited,
                    step,
                    shaders,
                    clock,
                    slide,
                    ghostty,
                },
            )
        }
    }
}

/// What a [`GpuOnly`] screen's drawing was judged against, and how it
/// compared.
#[derive(Debug)]
pub enum OnlyJudged {
    /// Against a picture this run drew: the Rust reference, or the frame
    /// drawn in one tile, within the sidecar.
    Drawn(Judged),
    /// Against its baseline, which [`only_reports`] judges as the run
    /// judges every baseline.
    Baseline(Image),
    /// A screen drawn on the frame clock: against its baseline, which
    /// [`only_reports`] judges, and against tier 2's Rust version of its
    /// shader's formula, within the sidecar.
    Clock { baseline: Image, formula: Judged },
    /// A screen drawn while the grid slides: against its baseline, which
    /// [`only_reports`] judges, and against tier 2's model of the slide,
    /// within the sidecar.
    Slide { baseline: Image, model: Judged },
}

/// Draws `case` on `gl` with the shader files `shaders` and judges it as
/// its [`Judge`] says, each sidecar read under `root`.
pub fn judge_only<G: Gl>(
    case: &GpuOnly,
    root: &Path,
    gl: &mut G,
    shaders: &[(&'static str, &'static str)],
) -> Result<OnlyJudged, String> {
    let screen = &case.screen;
    let (want, largest) = match case.judge {
        Judge::Baseline | Judge::Ghostty(_) => {
            return draw_only(case, gl, shaders, None).map(OnlyJudged::Baseline);
        }
        Judge::Clock(clock) => {
            if screen.orientation != Orientation::Normal {
                return Err("a Rust reference of a turned display".to_owned());
            }
            let want = crate::clock::expected(screen, clock, shaders)?;
            let tolerance = sidecar(root, screen.name)?;
            let image = draw_only(case, gl, shaders, None)?;
            let comparison = compare(&want, &image, &tolerance)?;
            let formula = Judged {
                comparison,
                tolerance,
                image: image.clone(),
                area: u64::from(want.width()) * u64::from(want.height()),
            };
            return Ok(OnlyJudged::Clock {
                baseline: image,
                formula,
            });
        }
        Judge::Slide(slide) => {
            let want = crate::slide::expected(screen, slide)?;
            let tolerance = sidecar(root, screen.name)?;
            let image = draw_only(case, gl, shaders, None)?;
            let comparison = compare(&want, &image, &tolerance)?;
            let model = Judged {
                comparison,
                tolerance,
                image: image.clone(),
                area: u64::from(want.width()) * u64::from(want.height()),
            };
            return Ok(OnlyJudged::Slide {
                baseline: image,
                model,
            });
        }
        Judge::Reference => {
            if screen.orientation != Orientation::Normal {
                return Err("a Rust reference of a turned display".to_owned());
            }
            let look = draw::vtlook(screen)?.ok_or("a Rust reference of no vtlook")?;
            let plain = draw::draw(&Screen {
                vtlook: None,
                ..*screen
            })?;
            (crate::reference::apply(&look, &plain)?, None)
        }
        Judge::OneTile { largest } => (draw_only(case, gl, shaders, None)?, Some(largest)),
    };
    let tolerance = sidecar(root, screen.name)?;
    let image = draw_only(case, gl, shaders, largest)?;
    let comparison = compare(&want, &image, &tolerance)?;
    Ok(OnlyJudged::Drawn(Judged {
        comparison,
        tolerance,
        image,
        area: u64::from(want.width()) * u64::from(want.height()),
    }))
}

/// Where [`only_reports`] reads the baselines and writes the drawings: the
/// tool's root, where `gpu/` holds the sidecars; the baselines and those
/// not yet reviewed; the drawings' and the differences' folders; and what
/// the report's paths are relative to.
pub struct OnlyRun<'a> {
    pub root: &'a Path,
    pub baselines: &'a Path,
    pub unapproved: &'a [String],
    pub actual_dir: &'a Path,
    pub diff_dir: &'a Path,
    pub rel: &'a Path,
}

/// The report's case for each screen only the GPU path draws, `cases`,
/// drawn on `gl` with the shader files `shaders`: pass, near or fail
/// against its Rust reference or its drawing in one tile, as its sidecar
/// says; against its baseline as the run judges every baseline, unapproved
/// until reviewed; an error when it did not draw. A screen drawn on the
/// frame clock gives two cases: its frames against its baseline, then the
/// same frames against its Rust reference; a screen drawn while the grid
/// slides gives its frames against its baseline, then the same frames
/// against tier 2's model of the slide. With no GL, `gl` is the
/// reason, and each case is not run, never a pass.
pub fn only_reports<G: Gl>(
    cases: &[GpuOnly],
    gl: Result<&mut G, String>,
    shaders: &[(&'static str, &'static str)],
    run: &OnlyRun<'_>,
) -> Vec<CaseReport> {
    let gl = match gl {
        Ok(gl) => gl,
        Err(why) => return runner::not_run(cases, &why),
    };
    let mut out = Vec::new();
    for c in cases {
        let name = gpu_only_name(c.screen.name);
        let description = format!(
            "{} Drawn on the GPU path alone and judged {}.",
            c.screen.desc,
            c.judge.name()
        );
        match judge_only(c, run.root, gl, shaders) {
            Ok(OnlyJudged::Baseline(img)) => {
                out.push(baseline_report(c, &name, description, &img, run))
            }
            Ok(OnlyJudged::Clock { baseline, formula }) => {
                out.push(baseline_report(
                    c,
                    &name,
                    description.clone(),
                    &baseline,
                    run,
                ));
                out.push(report(
                    &formula_name(c.screen.name),
                    description,
                    Ok(formula),
                    (run.actual_dir, run.diff_dir),
                ));
            }
            Ok(OnlyJudged::Slide { baseline, model }) => {
                out.push(baseline_report(
                    c,
                    &name,
                    description.clone(),
                    &baseline,
                    run,
                ));
                out.push(report(
                    &model_name(c.screen.name),
                    description,
                    Ok(model),
                    (run.actual_dir, run.diff_dir),
                ));
            }
            Ok(OnlyJudged::Drawn(j)) => {
                out.push(report(
                    &name,
                    description,
                    Ok(j),
                    (run.actual_dir, run.diff_dir),
                ));
            }
            Err(e) => {
                for n in crate::screens::gpu_only_names(c) {
                    out.push(report(
                        &n,
                        description.clone(),
                        Err(e.clone()),
                        (run.actual_dir, run.diff_dir),
                    ));
                }
            }
        }
    }
    out
}

/// The report's case `name` for `case`'s drawing `img`, judged against
/// its baseline as the run judges every baseline, unapproved until reviewed.
fn baseline_report(
    case: &GpuOnly,
    name: &str,
    description: String,
    img: &Image,
    run: &OnlyRun<'_>,
) -> CaseReport {
    let mut r = CaseReport::new(name, Status::Error);
    r.description = Some(description);
    let baseline = run.baselines.join(format!("{}.ppm", case.screen.name));
    r.baseline = Some(baseline.display().to_string());
    let actual = run.actual_dir.join(format!("{name}.ppm"));
    if fs::write(&actual, img.to_ppm()).is_ok() {
        r.actual = Some(actual.display().to_string());
    }
    if baseline.exists() {
        let judged = BaselineJudged {
            screen: case.screen.name,
            baseline: &baseline,
            unapproved: run.unapproved,
            diff_dir: run.diff_dir,
            root: run.rel,
        };
        runner::judge_baseline(&mut r, &judged, img);
    } else {
        r.status = Status::Missing;
        r.note = Some("no baseline".to_owned());
    }
    r
}

/// vtium's GL on Mesa's llvmpipe, which needs no device: the context
/// tier 2 draws the GPU path's screens on, through the binary's adapter.
pub fn llvmpipe() -> Result<vtium::gpu::PlatformGl, String> {
    let context = vtium_platform::gpu::Context::software()
        .map_err(|e| format!("no llvmpipe context: {e}"))?;
    Ok(vtium::gpu::PlatformGl::new(context))
}
