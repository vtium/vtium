//! [`PlatformGl`], vtium-render's `Gl` trait over vtium-platform's GL
//! context.
//!
//! Every call goes through a [`Ledger`], the same checks vtium-render's
//! stand-in GL makes, before the call reaches the context, so a handle
//! that was freed or that another context made, a size past the GPU's
//! limits or an input the program lacks is refused here as it is in the
//! renderer's tests. vtium-platform's context checks on its own what keeps
//! its unsafe calls sound.
//!
//! The adapter also keeps each program's uniforms where the driver put
//! them, so a draw sets its inputs without asking the driver each time. A
//! uniform the driver dropped, because nothing reads it, has no place, and
//! a draw sets it as a no-op.
//!
//! Every error the context reports passes through one place,
//! `PlatformGl::fail`. A lost context and an out-of-memory error both mark
//! the ledger's context lost there, so every later call is refused before
//! it reaches GL.
//!
//! References:
//! - ADR-1303 D7: vtium-render draws through the `Gl` trait, vtium-platform holds every unsafe call to GL, and an adapter outside both joins them.
//! - ADR-1303 D9: a lost context and an out-of-memory error end the GPU path for the head.

use std::collections::BTreeMap;

use vtium_platform::display::{DmaBuf, Rect as PlatformRect};
use vtium_platform::gpu as platform;
use vtium_render::Rect;
use vtium_render::gpu::{
    Active, Batch, Blend, COPY, DesktopDraw, DesktopGl, DesktopProgram, Draw, DrawTarget, Error,
    ErrorKind, Fence, Filter, Format, Gl, InputKind, Ledger, Limits, Linked, Program, Resolved,
    Size, Source, Texture,
};

use crate::words;

/// vtium-render's `Gl` over a vtium-platform context.
#[derive(Debug)]
pub struct PlatformGl {
    gl: platform::Context,
    ledger: Ledger,
    /// Each program's inputs, by the program's GL name, with the place the
    /// driver gave each.
    uniforms: BTreeMap<u32, Vec<(String, Option<platform::Location>)>>,
    /// The program that [`Gl::copy_rect`] draws with, compiled at the first
    /// copy, with the places of its two inputs: the target's size and the
    /// frame it reads. It is the adapter's own, so the ledger does not
    /// count it, and it goes with the context.
    copier: Option<Copier>,
}

/// The copy's program and the places of its inputs.
#[derive(Debug, Clone, Copy)]
struct Copier {
    program: u32,
    target_size: Option<platform::Location>,
    from: Option<platform::Location>,
}

/// The kind of a platform error, as vtium-render sorts it.
fn kind(k: platform::ErrorKind) -> ErrorKind {
    match k {
        platform::ErrorKind::OutOfMemory => ErrorKind::OutOfMemory,
        platform::ErrorKind::ContextLost => ErrorKind::ContextLost,
        platform::ErrorKind::Gl(_) => ErrorKind::Gl,
        platform::ErrorKind::Compile => ErrorKind::Compile,
        platform::ErrorKind::Import => ErrorKind::Import,
        platform::ErrorKind::Misuse => ErrorKind::Misuse,
    }
}

/// A platform error met inside one of the ledger's calls. The ledger is
/// borrowed while its closure runs, so the closure keeps the error here and
/// gives the ledger a copy, and the adapter passes the kept error to
/// [`PlatformGl::fail`] once the ledger's call has returned.
#[derive(Default)]
struct Met(Option<platform::Error>);

impl Met {
    fn keep(&mut self, e: platform::Error) -> Error {
        let copy = Error::new(kind(e.kind), e.detail.clone());
        self.0 = Some(e);
        copy
    }
}

fn rect(r: Rect) -> PlatformRect {
    PlatformRect {
        x: r.x,
        y: r.y,
        width: r.width,
        height: r.height,
    }
}

/// vtium-platform's 2D format of `f`; `None` for RGBA16F, which only a 3D
/// texture holds, and which the ledger refuses before a 2D texture is made.
fn format(f: Format) -> Option<platform::TextureFormat> {
    match f {
        Format::R8 => Some(platform::TextureFormat::R8),
        Format::Rgba8 => Some(platform::TextureFormat::Rgba8),
        Format::Rgba16f => None,
    }
}

/// vtium-platform's value of `value`.
fn uniform(value: Resolved) -> platform::Uniform {
    match value {
        Resolved::Texture(t, f) => platform::Uniform::Texture(t, filter(f)),
        Resolved::Volume(t, f) => platform::Uniform::Volume(t, filter(f)),
        Resolved::Float(v) => platform::Uniform::Float(v),
        Resolved::Vec2(v) => platform::Uniform::Vec2(v),
        Resolved::Vec3(v) => platform::Uniform::Vec3(v),
        Resolved::Vec4(v) => platform::Uniform::Vec4(v),
        Resolved::Int(v) => platform::Uniform::Int(v),
        Resolved::Bool(v) => platform::Uniform::Bool(v),
        Resolved::IVec4(v) => platform::Uniform::IVec4(v),
        Resolved::UVec4(v) => platform::Uniform::UVec4(v),
    }
}

/// A uniform a desktop program reads, as vtium-render names its kind:
/// `None` for a type vtium never sets.
fn active(a: platform::Active) -> Active {
    let kind = match a.kind {
        platform::ActiveKind::Sampler2D => Some(InputKind::Texture),
        platform::ActiveKind::Float => Some(InputKind::Float),
        platform::ActiveKind::Vec2 => Some(InputKind::Vec2),
        platform::ActiveKind::Vec3 => Some(InputKind::Vec3),
        platform::ActiveKind::Vec4 => Some(InputKind::Vec4),
        platform::ActiveKind::Int => Some(InputKind::Int),
        platform::ActiveKind::Bool => Some(InputKind::Bool),
        platform::ActiveKind::IVec4 => Some(InputKind::IVec4),
        platform::ActiveKind::UVec4 => Some(InputKind::UVec4),
        platform::ActiveKind::Other => None,
    };
    Active {
        name: a.name,
        kind,
        count: a.count,
    }
}

fn filter(f: Filter) -> platform::Filter {
    match f {
        Filter::Nearest => platform::Filter::Nearest,
        Filter::Linear => platform::Filter::Linear,
    }
}

impl PlatformGl {
    /// The adapter over `gl`, with a new ledger of its limits.
    pub fn new(gl: platform::Context) -> PlatformGl {
        PlatformGl::with_largest_texture(gl, u32::MAX)
    }

    /// The adapter over `gl`, its largest texture held to `side` pixels
    /// where the context's own is larger: for the tests of a display wider
    /// than the GPU's largest texture, which no GPU at hand reports. The
    /// ledger then refuses a larger texture before it reaches GL, as the
    /// context's own limit is refused.
    ///
    /// The limit holds every texture, not only the upright frame's tiles:
    /// the glyph pools, the decoration sprites and the ink textures too. At
    /// a small `side` a frame can differ from the CPU path, or fail, because
    /// one of those no longer fits, and the tiling is not the cause. A
    /// review saw a frame differ at 90 pixels on an 84x50 display, and the
    /// decoration sprites of an 8x16 cell need 64 pixels. OpenGL ES 3.0
    /// guarantees a largest texture of at least 2048 pixels, so no
    /// conformant GPU reaches these sizes. A test that holds the limit
    /// small enough to tile a small display checks that the frame it draws
    /// still matches the CPU path, as the console's test of a display past
    /// the largest texture does at 64.
    ///
    /// References:
    /// - ADR-1303 D3 and D9: an upright frame past the largest texture is tiled, and a texture past it is refused before it reaches GL.
    pub fn with_largest_texture(gl: platform::Context, side: u32) -> PlatformGl {
        let l = gl.limits();
        let limits = Limits {
            texture: l.texture.min(side),
            renderbuffer: l.renderbuffer,
            viewport: Size::new(l.viewport.0, l.viewport.1),
            fragment_highp: l.fragment_highp,
        };
        PlatformGl {
            gl,
            ledger: Ledger::new(limits),
            uniforms: BTreeMap::new(),
            copier: None,
        }
    }

    /// Makes the context fail its next call with `kind`, as a driver would:
    /// for the tests of what a head does with each kind of failure.
    #[doc(hidden)]
    pub fn raise(&mut self, kind: platform::ErrorKind) {
        self.gl.raise(kind);
    }

    /// Lets `calls` steps that make one of the context's two GL contexts
    /// current go through, and makes the one after fail with `kind`: for
    /// the tests of a call that fails part way.
    #[doc(hidden)]
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn raise_after(&mut self, calls: u32, kind: platform::ErrorKind) {
        self.gl.raise_after(calls, kind);
    }

    /// The ledger of what the context holds, for the tests of what a head
    /// gives back at a VT release and of the fences a frame leaves. Only
    /// tests read it, so the shipped build leaves it out.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    /// The context, for its renderer's name.
    pub fn context(&self) -> &platform::Context {
        &self.gl
    }

    /// Every error the context reports passes here, to become vtium-render's.
    /// A lost context and an out-of-memory error mark the ledger's context
    /// lost, so every later call fails with [`ErrorKind::ContextLost`] and
    /// reaches no GL: after `GL_OUT_OF_MEMORY` GL's state is undefined, and
    /// the head leaves the GPU path for either.
    fn fail(&mut self, e: platform::Error) -> Error {
        let error = Error::new(kind(e.kind), e.detail);
        if matches!(error.kind, ErrorKind::ContextLost | ErrorKind::OutOfMemory) {
            self.ledger.lose();
        }
        error
    }

    /// The copy's program, compiled from vtium-render's [`COPY`] on the
    /// first call.
    fn copier(&mut self) -> Result<Copier, Error> {
        if let Some(c) = self.copier {
            return Ok(c);
        }
        let made = (|| {
            let program = self
                .gl
                .compile(&COPY.vertex_text(), &COPY.fragment_text())?;
            let place = |gl: &mut platform::Context, name| {
                gl.uniform_location(program, name).inspect_err(|_| {
                    let _ = gl.free_program(program);
                })
            };
            let target_size = place(&mut self.gl, "target_size")?;
            let from = place(&mut self.gl, "from")?;
            Ok(Copier {
                program,
                target_size,
                from,
            })
        })();
        let copier = made.map_err(|e| self.fail(e))?;
        self.copier = Some(copier);
        Ok(copier)
    }

    /// The result of one of the ledger's calls, whose closure kept in `met`
    /// any error the context reported.
    fn settle<T>(&mut self, result: Result<T, Error>, met: Met) -> Result<T, Error> {
        match met.0 {
            Some(e) => Err(self.fail(e)),
            None => result,
        }
    }
}

impl Gl for PlatformGl {
    type Buffer = DmaBuf;

    fn limits(&self) -> Limits {
        self.ledger.limits()
    }

    fn create_texture(&mut self, f: Format, size: Size) -> Result<Texture, Error> {
        let (gl, mut met) = (&mut self.gl, Met::default());
        let made = self.ledger.create_texture(f, size, || {
            let f = format(f).ok_or_else(|| Error::new(ErrorKind::Misuse, words::RGBA16F_IS_3D))?;
            gl.create_texture(f, size.width, size.height)
                .map_err(|e| met.keep(e))
        });
        self.settle(made, met)
    }

    fn create_volume(&mut self, side: u32, texels: &[u8]) -> Result<Texture, Error> {
        let (gl, mut met) = (&mut self.gl, Met::default());
        let made = self.ledger.create_volume(side, texels.len(), || {
            gl.create_volume(side, texels).map_err(|e| met.keep(e))
        });
        self.settle(made, met)
    }

    fn fill_texture(
        &mut self,
        texture: &Texture,
        r: Rect,
        pixels: &[u8],
        stride: usize,
    ) -> Result<(), Error> {
        let (gl, mut met) = (&mut self.gl, Met::default());
        let filled = self
            .ledger
            .fill_texture(texture, r, pixels.len(), stride, |info| {
                gl.fill_texture(info.name, rect(r), pixels, stride)
                    .map_err(|e| met.keep(e))
            });
        self.settle(filled, met)
    }

    fn free_texture(&mut self, texture: Texture) -> Result<(), Error> {
        let (gl, mut met) = (&mut self.gl, Met::default());
        let freed = self.ledger.free_texture(texture, |info| {
            gl.free_texture(info.name).map_err(|e| met.keep(e))
        });
        self.settle(freed, met)
    }

    fn create_frame(&mut self, size: Size) -> Result<DrawTarget, Error> {
        let (gl, mut met) = (&mut self.gl, Met::default());
        let made = self.ledger.create_frame(size, || {
            gl.create_frame(size.width, size.height)
                .map_err(|e| met.keep(e))
        });
        self.settle(made, met)
    }

    fn import_buffer(&mut self, buffer: &DmaBuf) -> Result<DrawTarget, Error> {
        let (width, height) = buffer.size();
        let (gl, mut met) = (&mut self.gl, Met::default());
        let made = self.ledger.buffer(Size::new(width, height), || {
            gl.import(buffer).map_err(|e| met.keep(e))
        });
        self.settle(made, met)
    }

    /// An RGBA8 renderbuffer in the context's memory, with its framebuffer
    /// (vtium-platform's `Context::create_buffer`).
    fn create_buffer(&mut self, size: Size) -> Result<DrawTarget, Error> {
        let (gl, mut met) = (&mut self.gl, Met::default());
        let made = self.ledger.buffer(size, || {
            gl.create_buffer(size.width, size.height)
                .map_err(|e| met.keep(e))
        });
        self.settle(made, met)
    }

    fn free_target(&mut self, target: DrawTarget) -> Result<(), Error> {
        let (gl, mut met) = (&mut self.gl, Met::default());
        let freed = self.ledger.free_target(target, |info, texture| {
            match texture {
                Some(t) => gl.free_frame(info.name, t.name),
                None => gl.free_buffer(info.name),
            }
            .map_err(|e| met.keep(e))
        });
        self.settle(freed, met)
    }

    fn compile(&mut self, source: &Source<'_>) -> Result<Program, Error> {
        let (gl, mut met) = (&mut self.gl, Met::default());
        let uniforms = &mut self.uniforms;
        let made = self.ledger.compile(source, || {
            let program = gl
                .compile(&source.vertex_text(), &source.fragment_text())
                .map_err(|e| met.keep(e))?;
            let mut places = Vec::with_capacity(source.inputs.len());
            for input in source.inputs {
                match gl.uniform_location(program, input.name) {
                    Ok(at) => places.push((input.name.to_owned(), at)),
                    Err(e) => {
                        let _ = gl.free_program(program);
                        return Err(met.keep(e));
                    }
                }
            }
            uniforms.insert(program, places);
            Ok(program)
        });
        self.settle(made, met)
    }

    fn free_program(&mut self, program: Program) -> Result<(), Error> {
        let (gl, mut met) = (&mut self.gl, Met::default());
        let uniforms = &mut self.uniforms;
        let freed = self.ledger.free_program(program, |name| {
            gl.free_program(name).map_err(|e| met.keep(e))?;
            uniforms.remove(&name);
            Ok(())
        });
        self.settle(freed, met)
    }

    fn clear(&mut self, target: &DrawTarget, r: Rect, color: u32) -> Result<(), Error> {
        let info = self.ledger.target(target)?;
        self.gl
            .clear(
                info.name,
                (info.size.width, info.size.height),
                rect(r),
                color,
            )
            .map_err(|e| self.fail(e))
    }

    fn draw(&mut self, draw: &Draw<'_>) -> Result<(), Error> {
        let checked = self.ledger.draw(draw)?;
        let places = self.uniforms.get(&checked.program);
        let place = |name: &str| {
            places
                .and_then(|p| p.iter().find(|(n, _)| *n == name))
                .and_then(|(_, at)| *at)
        };
        let uniforms: Vec<(Option<platform::Location>, platform::Uniform)> = checked
            .inputs
            .iter()
            .map(|&(name, value)| (place(name), uniform(value)))
            .collect();
        let instances: Vec<platform::Instance> = draw
            .quads
            .iter()
            .map(|q| platform::Instance {
                dst: q.dst,
                src: q.src,
                params: q.params,
            })
            .collect();
        let size = checked.target.size;
        self.gl
            .draw(&platform::DrawCall {
                framebuffer: checked.target.name,
                size: (size.width, size.height),
                program: checked.program,
                uniforms: &uniforms,
                instances: &instances,
                blend: match draw.blend {
                    Blend::Replace => platform::Blend::Replace,
                    Blend::Over => platform::Blend::Over,
                },
                scissor: draw.scissor.map(rect),
            })
            .map_err(|e| self.fail(e))
    }

    /// One draw of a quad through the adapter's copy program, which reads
    /// each texel of `src` with `texelFetch` and writes it at its place
    /// in `to`, blending nothing. vtium-platform's context has no copy of
    /// its own, such as `glBlitFramebuffer`.
    fn copy_rect(
        &mut self,
        from: &DrawTarget,
        src: Rect,
        to: &DrawTarget,
        at: (u32, u32),
    ) -> Result<(), Error> {
        let (_, texture, dest) = self.ledger.copy_rect(from, src, to, at)?;
        let copier = self.copier()?;
        let side = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
        let size = dest.size;
        #[expect(
            clippy::cast_precision_loss,
            reason = "a frame's side is far below 2^24, where an f32 holds it exactly"
        )]
        let target_size = [size.width as f32, size.height as f32];
        self.gl
            .draw(&platform::DrawCall {
                framebuffer: dest.name,
                size: (size.width, size.height),
                program: copier.program,
                uniforms: &[
                    (copier.target_size, platform::Uniform::Vec2(target_size)),
                    (
                        copier.from,
                        platform::Uniform::Texture(texture, platform::Filter::Nearest),
                    ),
                ],
                instances: &[platform::Instance {
                    dst: [side(at.0), side(at.1), side(src.width), side(src.height)],
                    src: [src.x, src.y, 0, 0],
                    params: [0; 4],
                }],
                blend: platform::Blend::Replace,
                scissor: None,
            })
            .map_err(|e| self.fail(e))
    }

    /// An EGL fence sync after the frame's commands, or `glFinish` where
    /// the context makes none (vtium-platform's `Context::submit`).
    fn submit(&mut self, target: &DrawTarget) -> Result<Fence, Error> {
        let (gl, mut met) = (&mut self.gl, Met::default());
        let made = self
            .ledger
            .submit(target, |_| gl.submit().map_err(|e| met.keep(e)));
        self.settle(made, met)
    }

    /// `eglClientWaitSync` on the frame's fence, before the render thread
    /// gives the buffer back to the display.
    fn wait(&mut self, fence: Fence) -> Result<(), Error> {
        let (gl, mut met) = (&mut self.gl, Met::default());
        let waited = self
            .ledger
            .wait(fence, |name| gl.wait(name).map_err(|e| met.keep(e)));
        self.settle(waited, met)
    }

    /// `glFinish` (vtium-platform's `Context::finish`): it returns once
    /// the GPU has done every command sent before it.
    fn finish(&mut self) -> Result<(), Error> {
        self.ledger.alive()?;
        self.gl.finish().map_err(|e| self.fail(e))
    }

    /// A program of vtium-platform's desktop context, which the first call
    /// makes (`Context::desktop_compile`).
    fn desktop_compile(
        &mut self,
        vertex: &str,
        fragment: &str,
    ) -> Result<(DesktopProgram, Linked), Error> {
        let (gl, mut met) = (&mut self.gl, Met::default());
        let made = self.ledger.desktop_compile(|| {
            let linked = gl
                .desktop_compile(vertex, fragment)
                .map_err(|e| met.keep(e))?;
            let actives = linked.actives.into_iter().map(active).collect();
            Ok((
                linked.program,
                Linked {
                    actives,
                    log: linked.log,
                },
            ))
        });
        self.settle(made, met)
    }

    /// The desktop context's draw between the handoff's two fences
    /// (`Context::desktop_draw`).
    fn desktop_draw(&mut self, draw: &DesktopDraw<'_>) -> Result<(), Error> {
        let checked = self.ledger.desktop_draw(draw)?;
        let values: Vec<(&str, platform::Uniform)> = checked
            .values
            .iter()
            .map(|&(name, value)| (name, uniform(value)))
            .collect();
        let (sampler, input, f) = checked.input;
        let size = checked.target.size;
        self.gl
            .desktop_draw(&platform::DesktopCall {
                program: checked.program,
                output: (checked.output, (size.width, size.height)),
                input: (sampler, input, filter(f)),
                values: &values,
            })
            .map_err(|e| self.fail(e))
    }

    fn free_desktop_program(&mut self, program: DesktopProgram) -> Result<(), Error> {
        let (gl, mut met) = (&mut self.gl, Met::default());
        let freed = self.ledger.free_desktop_program(program, |name| {
            gl.free_desktop_program(name).map_err(|e| met.keep(e))
        });
        self.settle(freed, met)
    }

    /// The desktop context's OpenGL (`Context::desktop_version`), which the
    /// first call makes.
    fn desktop_version(&mut self) -> Result<DesktopGl, Error> {
        self.ledger.alive()?;
        let gl = self.gl.desktop_version().map_err(|e| self.fail(e))?;
        Ok(DesktopGl {
            version: gl.version,
            major: gl.major,
            minor: gl.minor,
            pack_420: gl.pack_420,
        })
    }

    fn check(&mut self, batch: Batch) -> Result<(), Error> {
        self.ledger.alive()?;
        self.gl.check().map_err(|e| Error {
            batch: Some(batch),
            ..self.fail(e)
        })
    }

    fn read(&mut self, target: &DrawTarget, r: Rect, out: &mut [u8]) -> Result<(), Error> {
        let info = self.ledger.read(target, r, out.len())?;
        self.gl
            .read(info.name, rect(r), out)
            .map_err(|e| self.fail(e))
    }
}

#[cfg(test)]
mod tests;
