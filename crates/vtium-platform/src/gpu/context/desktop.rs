//! The second, desktop OpenGL context, which compiles and draws a shader in
//! Ghostty's dialect beside the ES context.
//!
//! A Ghostty shader is desktop GLSL, which an OpenGL ES 3.0 context refuses
//! in 11 of 37 surveyed shaders, so the context's display gets a second
//! context of desktop OpenGL 3.3 core or later, made only at the first
//! compile of such a shader. The two share no objects. The ES context's
//! textures reach the desktop context as EGL images, each made once while
//! the ES context is current and kept until the ES context frees the
//! texture, and the desktop context binds each image to a texture of its
//! own. A draw hands over in two fences: the ES context makes one after the
//! commands that drew the input, and the desktop context's commands wait
//! for it on the GPU; the desktop context makes one after its draw, and the
//! ES context's next commands wait for it.
//!
//! The shader runs as its author wrote it for OpenGL, and the draw turns
//! vtium's frames to OpenGL's order and back around it: vtium's frames hold
//! their top row first, while OpenGL counts a texture's rows and
//! `gl_FragCoord` from the bottom. A draw takes three steps:
//!
//! 1. A blit copies the input into an SRGB8_ALPHA8 texture of its own,
//!    with the source's rows reversed, so the copy holds the frame's bottom
//!    row first. The blit converts nothing while `GL_FRAMEBUFFER_SRGB` is
//!    off, and the program samples the copy with a filter that reads no
//!    mipmap, so the GPU decodes each pixel to linear light before it
//!    blends four.
//! 2. The program's one triangle covers an RGBA8 texture of the output's
//!    size, one fragment a pixel, with `gl_FragCoord` counted from the
//!    bottom left. What the program writes lands in that texture as it is,
//!    since `GL_FRAMEBUFFER_SRGB` is off: the shader encodes its color
//!    itself.
//! 3. A second blit copies that texture into the output with its rows
//!    reversed again, so the output holds its top row first, as every other
//!    frame of vtium's does.
//!
//! The reversed rows cost nothing in the first blit, which the decode
//! needs anyway. The second blit is the one step the orientation adds.
//!
//! References:
//! - ADR-1304 D20, "desktop GL syntax compiled as desktop GLSL": the second context, and the versions whose GLSL takes Ghostty's.
//! - ADR-1304 D20, "the handoff between the two contexts": EGL images of the renderer's textures made while the ES context is current, and a fence each way waited on with `eglWaitSync`.
//! - ADR-1304 D20, "where the decode happens": the shader reads an SRGB8_ALPHA8 copy of its input, so the GPU decodes before it blends.
//! - ADR-1304 D20, its note of 2026-12-08: vtium does not intercept the shader's reads, so the GL side hands the input over bottom row first and turns the output upright.

use std::collections::BTreeMap;
use std::ffi::c_void;

use glow::HasContext;
use khronos_egl as egl;

use super::{Context, Egl, Filter, Uniform, int, misuse, param};
use crate::gpu::words;
use crate::gpu::{Error, ErrorKind};

type ImageTargetTexture = unsafe extern "system" fn(u32, *const c_void);

/// The texture unit of the input's sRGB copy.
const INPUT_UNIT: u32 = 0;
/// The texture unit of a texture of one black pixel, (0, 0, 0, 1), which
/// every other sampler the program reads samples: `texture` reads it
/// anywhere, and `texelFetch` at (0, 0). Mesa's desktop GL reads an
/// incomplete texture as (0, 0, 0, 0) through `texelFetch`, so the unit
/// holds a whole texture instead. A `texelFetch` past the one pixel reads
/// what the driver gives for a read out of range: 0 where the desktop
/// context has robust access, which vtium asks for, and whatever the
/// driver gives where it was made without.
const EMPTY_UNIT: u32 = 1;
/// The one pixel of that texture.
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// The kind of a uniform a desktop program reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveKind {
    /// A `sampler2D`.
    Sampler2D,
    Float,
    Vec2,
    Vec3,
    Vec4,
    Int,
    Bool,
    IVec4,
    UVec4,
    /// Any other type, such as a matrix or another kind of sampler, which
    /// vtium never sets.
    Other,
}

impl ActiveKind {
    fn of(ty: u32) -> ActiveKind {
        match ty {
            glow::SAMPLER_2D => ActiveKind::Sampler2D,
            glow::FLOAT => ActiveKind::Float,
            glow::FLOAT_VEC2 => ActiveKind::Vec2,
            glow::FLOAT_VEC3 => ActiveKind::Vec3,
            glow::FLOAT_VEC4 => ActiveKind::Vec4,
            glow::INT => ActiveKind::Int,
            glow::BOOL => ActiveKind::Bool,
            glow::INT_VEC4 => ActiveKind::IVec4,
            glow::UNSIGNED_INT_VEC4 => ActiveKind::UVec4,
            _ => ActiveKind::Other,
        }
    }

    /// Whether `value` is of this kind.
    fn takes(self, value: &Uniform) -> bool {
        matches!(
            (self, value),
            (ActiveKind::Float, Uniform::Float(_))
                | (ActiveKind::Vec2, Uniform::Vec2(_))
                | (ActiveKind::Vec3, Uniform::Vec3(_))
                | (ActiveKind::Vec4, Uniform::Vec4(_))
                | (ActiveKind::Int, Uniform::Int(_))
                | (ActiveKind::Bool, Uniform::Bool(_))
                | (ActiveKind::IVec4, Uniform::IVec4(_))
                | (ActiveKind::UVec4, Uniform::UVec4(_))
        )
    }
}

/// A uniform a desktop program reads, as its linked program lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Active {
    /// Its name, without the `[0]` GL adds to an array's.
    pub name: String,
    pub kind: ActiveKind,
    /// 1, or an array's length.
    pub count: u32,
}

/// A program that [`Context::desktop_compile`] compiled and linked in the
/// desktop context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Linked {
    /// The program's name, which a draw and
    /// [`Context::free_desktop_program`] take.
    pub program: u32,
    /// The uniforms the linked program reads.
    pub actives: Vec<Active>,
    /// The driver's info log of the fragment shader's compile, which on a
    /// compile that succeeds holds the compiler's warnings, as the driver
    /// words them; empty when the driver gives none. Mesa skips the
    /// compile of a text its disk cache of shaders already holds, and then
    /// gives an empty log, so a caller that needs the warnings compiles a
    /// text no earlier compile held: vtium's translation report ends the
    /// shader's text in a comment no cache has seen.
    pub log: String,
}

/// The desktop context's OpenGL, from which a translation chooses its
/// `#version` line. A context that [`Context::desktop_version`] gives
/// always compiles one of the versions Ghostty's GLSL needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopGl {
    /// `GL_VERSION`, such as "4.6 (Core Profile) Mesa 26.2.6".
    pub version: String,
    pub major: u32,
    pub minor: u32,
    /// Whether the context offers `GL_ARB_shading_language_420pack`, which
    /// brings GLSL 4.20's syntax to a context of 3.3 to 4.1.
    pub pack_420: bool,
}

/// One draw of a desktop program over the whole of an ES texture.
#[derive(Clone, Copy, Debug)]
pub struct DesktopCall<'a> {
    pub program: u32,
    /// The ES context's texture drawn into, and its size.
    pub output: (u32, (u32, u32)),
    /// The sampler that reads the input, the ES context's texture, and its
    /// filter.
    pub input: (&'a str, u32, Filter),
    /// The other uniforms' values; a texture among them is refused.
    pub values: &'a [(&'a str, Uniform)],
}

/// A desktop program and where each uniform it reads is.
struct Program {
    program: glow::NativeProgram,
    uniforms: Vec<(Active, Option<glow::NativeUniformLocation>)>,
}

/// A draw's program and what it sets, found before the draw reaches GL:
/// each value at its uniform's place, and each sampler the program reads
/// with whether it is the input's.
struct Prepared {
    program: glow::NativeProgram,
    values: Vec<(Option<glow::NativeUniformLocation>, Uniform)>,
    samplers: Vec<(bool, Option<glow::NativeUniformLocation>)>,
}

/// The desktop context: its GL, what it made, and the images of the ES
/// context's textures it reads and draws into.
pub(super) struct Desktop {
    context: egl::Context,
    gl: glow::Context,
    info: DesktopGl,
    image_target: ImageTargetTexture,
    vao: glow::NativeVertexArray,
    /// The framebuffer a draw and the copy's blit draw into, and the one
    /// the blit reads.
    draw_fb: glow::NativeFramebuffer,
    read_fb: glow::NativeFramebuffer,
    /// The samplers for [`Filter::Nearest`] and [`Filter::Linear`].
    samplers: [glow::NativeSampler; 2],
    /// A texture of one black pixel, which reads black wherever a draw
    /// reads it.
    empty: glow::NativeTexture,
    /// Each ES texture shared with this context, by its name: its image and
    /// this context's texture over it.
    images: BTreeMap<u32, (egl::Image, glow::NativeTexture)>,
    /// The input's sRGB copy, bottom row first, and its size.
    srgb: Option<(glow::NativeTexture, (u32, u32))>,
    /// The texture the program draws into, bottom row first, and its size.
    drawn: Option<(glow::NativeTexture, (u32, u32))>,
    programs: BTreeMap<u32, Program>,
}

/// Whether a desktop context of `major`.`minor` compiles Ghostty's GLSL:
/// 4.2 or later, or 3.3 to 4.1 with `GL_ARB_shading_language_420pack` when
/// `pack` holds. A context that does not is of no use, and the GPU counts
/// as one that offers OpenGL ES alone.
///
/// References:
/// - ADR-1304 D20, "desktop GL syntax compiled as desktop GLSL": `#version 430 core` from 4.3, `#version 420 core` at 4.2, or `#version 330 core` with `GL_ARB_shading_language_420pack`; a GPU that meets none counts as one that offers OpenGL ES alone.
pub(super) fn fits(major: u32, minor: u32, pack: bool) -> bool {
    match (major, minor) {
        (5.., _) | (4, 2..) => true,
        (4, _) | (3, 3..) => pack,
        _ => false,
    }
}

/// The major and minor version of a desktop `GL_VERSION`, which reads
/// "4.6 (Core Profile) Mesa 26.2.6".
pub(super) fn desktop_version(version: &str) -> Option<(u32, u32)> {
    let number = version.split(' ').next()?;
    let mut parts = number.split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

fn compile_error(detail: impl Into<String>) -> Error {
    Error::new(ErrorKind::Compile, detail)
}

impl Context {
    /// Makes the desktop context at the first call, and gives it current
    /// with the display. A display that offers no desktop OpenGL, or lacks
    /// what the handoff needs, refuses it as a compile error, at every
    /// call: the refusal is kept.
    fn desktop(&mut self) -> Result<(&Egl, &mut Desktop), Error> {
        if self.desktop.is_none() {
            let made = Desktop::new(self).map(Box::new);
            self.desktop = Some(made);
        }
        if matches!(self.desktop, Some(Ok(_))) {
            self.fault()?;
        }
        match &mut self.desktop {
            Some(Ok(d)) => {
                self.egl
                    .make_current(d.context)
                    .map_err(|e| Error::new(ErrorKind::ContextLost, e))?;
                Ok((&self.egl, d))
            }
            Some(Err(e)) => Err(compile_error(e.clone())),
            None => Err(compile_error(words::NO_DESKTOP_CONTEXT)),
        }
    }

    /// The desktop context's version, from which a caller chooses the
    /// `#version` line of each shader it compiles there. The first call
    /// makes the context. A display that offers no desktop OpenGL, or one
    /// whose GLSL does not take Ghostty's, or that lacks what the handoff
    /// needs, refuses it as a compile error, at every call.
    pub fn desktop_version(&mut self) -> Result<DesktopGl, Error> {
        let (_, d) = self.desktop()?;
        Ok(d.info.clone())
    }

    /// Compiles `vertex` and `fragment`, each a whole shader with its
    /// `#version` line, in the desktop context, and links them. Gives the
    /// program, the uniforms it reads and the driver's log of the fragment
    /// shader's compile, which holds the compiler's warnings. A GPU without
    /// the desktop context, a shader that does not compile and a program
    /// that does not link are errors of kind [`ErrorKind::Compile`], the
    /// last two with the driver's log.
    ///
    /// References:
    /// - ADR-1304 D20, "the translation report": each warning the compiler gives is a line of the report, so the log of a compile that succeeds reaches the caller too.
    pub fn desktop_compile(&mut self, vertex: &str, fragment: &str) -> Result<Linked, Error> {
        let (_, d) = self.desktop()?;
        // SAFETY: GL calls on the current desktop context, each string
        // passed with its length.
        #[expect(
            unsafe_code,
            reason = "compiling, linking and listing a desktop program"
        )]
        unsafe {
            let gl = &d.gl;
            let mut shaders = Vec::new();
            let mut logs = Vec::new();
            let mut warnings = String::new();
            for (kind, label, text) in [
                (glow::VERTEX_SHADER, "vertex", vertex),
                (glow::FRAGMENT_SHADER, "fragment", fragment),
            ] {
                let shader = match gl.create_shader(kind) {
                    Ok(shader) => shader,
                    Err(e) => {
                        logs.push(words::label_shader_cannot_made_e(label, &e));
                        break;
                    }
                };
                gl.shader_source(shader, text);
                gl.compile_shader(shader);
                let log = gl.get_shader_info_log(shader);
                if !gl.get_shader_compile_status(shader) {
                    logs.push(words::label_shader_does_compile(label, log.trim_end()));
                } else if kind == glow::FRAGMENT_SHADER {
                    warnings = log;
                }
                shaders.push(shader);
            }
            let program = if logs.is_empty() {
                gl.create_program().map_err(compile_error)
            } else {
                Err(compile_error(logs.join("; ")))
            };
            if let Ok(p) = program {
                for &s in &shaders {
                    gl.attach_shader(p, s);
                }
                gl.link_program(p);
                for &s in &shaders {
                    gl.detach_shader(p, s);
                }
            }
            for s in shaders {
                gl.delete_shader(s);
            }
            let p = program?;
            if !gl.get_program_link_status(p) {
                let log = gl.get_program_info_log(p);
                gl.delete_program(p);
                return Err(compile_error(words::program_does_link(log.trim_end())));
            }
            let mut uniforms = Vec::new();
            for index in 0..gl.get_active_uniforms(p) {
                let Some(u) = gl.get_active_uniform(p, index) else {
                    continue;
                };
                let name = u.name.strip_suffix("[0]").unwrap_or(&u.name).to_owned();
                // a member of a block has no location, and vtium sets none
                let location = gl.get_uniform_location(p, &name);
                let active = Active {
                    name,
                    kind: ActiveKind::of(u.utype),
                    count: u32::try_from(u.size).unwrap_or(0),
                };
                uniforms.push((active, location));
            }
            let actives = uniforms.iter().map(|(a, _)| a.clone()).collect();
            d.programs.insert(
                p.0.get(),
                Program {
                    program: p,
                    uniforms,
                },
            );
            Ok(Linked {
                program: p.0.get(),
                actives,
                log: warnings,
            })
        }
    }

    /// Frees `program`, a desktop program.
    pub fn free_desktop_program(&mut self, program: u32) -> Result<(), Error> {
        let refused = || misuse(words::program_program_desktop(program));
        if !matches!(&self.desktop, Some(Ok(d)) if d.programs.contains_key(&program)) {
            return Err(refused());
        }
        let (_, d) = self.desktop()?;
        let p = d.programs.remove(&program).ok_or_else(refused)?;
        // SAFETY: a GL call on the current desktop context with no pointer.
        #[expect(unsafe_code, reason = "glDeleteProgram")]
        unsafe {
            d.gl.delete_program(p.program);
        }
        Ok(())
    }

    /// Draws `call` in the desktop context: the input's sRGB copy, then the
    /// program over the whole output, between the two fences of the
    /// handoff. Refused, reaching no GL, unless the program is the desktop
    /// context's, both textures are 2D textures this context made and
    /// keeps, two and not one, of the format the frame takes, and each value
    /// is of the kind of the uniform it sets. A value of a name the program
    /// does not read is skipped. The GL errors the draw raises in the
    /// desktop context are read once the draw is queued, and given as the
    /// draw's error, while those an earlier call left are dropped; the ES
    /// context's wait is queued either way, and each fence of the handoff
    /// is destroyed whatever the outcome.
    pub fn desktop_draw(&mut self, call: &DesktopCall<'_>) -> Result<(), Error> {
        let (sampler, input, filter) = call.input;
        let (output, size) = call.output;
        if input == output {
            return Err(misuse(words::DESKTOP_READS_ITS_OUTPUT));
        }
        for texture in [input, output] {
            match self.textures.get(&texture) {
                Some(t) if t.format == super::TextureFormat::Rgba8 => {}
                _ => return Err(misuse(words::texture_texture_context(texture))),
            }
        }
        let input_size = self
            .textures
            .get(&input)
            .map(|t| (t.width, t.height))
            .unwrap_or_default();
        if self.textures.get(&output).map(|t| (t.width, t.height)) != Some(size) {
            return Err(misuse(words::texture_texture_context(output)));
        }
        let program = {
            let Some(Ok(d)) = &self.desktop else {
                return Err(misuse(words::NO_DESKTOP_CONTEXT));
            };
            let Some(p) = d.programs.get(&call.program) else {
                return Err(misuse(words::program_program_desktop(call.program)));
            };
            let mut set = Vec::with_capacity(call.values.len());
            for (n, value) in call.values {
                if matches!(value, Uniform::Texture(..) | Uniform::Volume(..)) {
                    return Err(misuse(words::desktop_value_texture(n)));
                }
                let Some((active, location)) = p.uniforms.iter().find(|(a, _)| a.name == *n) else {
                    continue;
                };
                if !active.kind.takes(value) {
                    return Err(misuse(words::desktop_value_kind(n)));
                }
                set.push((*location, *value));
            }
            let samplers: Vec<(bool, Option<glow::NativeUniformLocation>)> = p
                .uniforms
                .iter()
                .filter(|(a, _)| a.kind == ActiveKind::Sampler2D)
                .map(|(a, l)| (a.name == sampler, *l))
                .collect();
            Prepared {
                program: p.program,
                values: set,
                samplers,
            }
        };
        // the ES context: an image of each texture, and a fence after the
        // commands that drew the input
        let inputs = self.share(input)?;
        let outputs = self.share(output)?;
        let fence = self.handoff()?;
        // from here on, each fence is waited on or destroyed on every path,
        // since nothing else holds it
        let (egl, d) = match self.desktop() {
            Ok(both) => both,
            Err(e) => {
                self.egl.destroy_sync(fence);
                return Err(e);
            }
        };
        egl.wait_on(fence)
            .map_err(|e| Error::new(ErrorKind::Gl(0), e.to_string()))?;
        let drawn = d.draw(inputs, input_size, outputs, size, filter, &program);
        // the desktop context: a fence after the draw, which the ES
        // context's next commands wait for
        let back = egl
            .fence()
            .map_err(|e| Error::new(ErrorKind::Gl(0), e.to_string()));
        // SAFETY: glFlush, which takes no argument, on the current context.
        #[expect(unsafe_code, reason = "glFlush")]
        unsafe {
            d.gl.flush();
        }
        let back = back?;
        if let Err(e) = self.current() {
            self.egl.destroy_sync(back);
            return Err(e);
        }
        self.egl
            .wait_on(back)
            .map_err(|e| Error::new(ErrorKind::Gl(0), e.to_string()))?;
        drawn
    }

    /// Shares `texture`, the ES context's, with the desktop context: an EGL
    /// image of it, made while the ES context is current, and a texture of
    /// the desktop context bound to the image. Made once, and kept until
    /// the ES context frees the texture. Gives the desktop context's
    /// texture, and leaves the ES context current, whether it made the
    /// image now or found it made, so that the handoff's fence that follows
    /// goes into the ES context's commands.
    fn share(&mut self, texture: u32) -> Result<glow::NativeTexture, Error> {
        let shared = self.image_of(texture);
        let es = self
            .egl
            .current()
            .map_err(|e| Error::new(ErrorKind::ContextLost, e));
        let t = shared?;
        es?;
        Ok(t)
    }

    /// The desktop context's texture over the image of `texture`, made at
    /// the first call. A call that makes it leaves the desktop context
    /// current.
    fn image_of(&mut self, texture: u32) -> Result<glow::NativeTexture, Error> {
        if let Some(Ok(d)) = &self.desktop
            && let Some((_, t)) = d.images.get(&texture)
        {
            return Ok(*t);
        }
        let image = self
            .egl
            .texture_image(texture)
            .map_err(|e| Error::new(ErrorKind::Gl(0), e))?;
        let egl = &self.egl;
        let Some(Ok(d)) = &mut self.desktop else {
            egl.destroy_image(image);
            return Err(compile_error(words::NO_DESKTOP_CONTEXT));
        };
        let bound = egl
            .make_current(d.context)
            .map_err(|e| Error::new(ErrorKind::ContextLost, e))
            .and_then(|()| {
                // SAFETY: GL calls on the current desktop context; the
                // image target is glEGLImageTargetTexture2DOES, given an
                // image of this display.
                #[expect(unsafe_code, reason = "a desktop texture over an EGL image")]
                unsafe {
                    Desktop::drain(&d.gl);
                    let t =
                        d.gl.create_texture()
                            .map_err(|e| Error::new(ErrorKind::Gl(0), e))?;
                    d.gl.bind_texture(glow::TEXTURE_2D, Some(t));
                    (d.image_target)(glow::TEXTURE_2D, image.as_ptr());
                    for (p, v) in [
                        (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
                        (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
                    ] {
                        d.gl.tex_parameter_i32(glow::TEXTURE_2D, p, param(v));
                    }
                    d.gl.bind_texture(glow::TEXTURE_2D, None);
                    match d.gl.get_error() {
                        glow::NO_ERROR => Ok(t),
                        e => {
                            d.gl.delete_texture(t);
                            Err(Error::new(ErrorKind::Gl(e), words::desktop_image_bind(e)))
                        }
                    }
                }
            });
        match bound {
            Ok(t) => {
                d.images.insert(texture, (image, t));
                Ok(t)
            }
            Err(e) => {
                egl.destroy_image(image);
                Err(e)
            }
        }
    }

    /// A fence after the ES context's commands, which it makes current
    /// first, and flushes so that the desktop context's wait can end.
    fn handoff(&mut self) -> Result<egl::Sync, Error> {
        self.current()?;
        let fence = self
            .egl
            .fence()
            .map_err(|e| Error::new(ErrorKind::Gl(0), e.to_string()))?;
        // SAFETY: glFlush, which takes no argument, on the current context.
        #[expect(unsafe_code, reason = "glFlush")]
        unsafe {
            self.gl.flush();
        }
        Ok(fence)
    }

    /// Forgets the image of `texture`, which the ES context is about to
    /// free, and the desktop context's texture over it.
    pub(super) fn unshare(&mut self, texture: u32) {
        let egl = &self.egl;
        let Some(Ok(d)) = &mut self.desktop else {
            return;
        };
        let Some((image, t)) = d.images.remove(&texture) else {
            return;
        };
        if egl.make_current(d.context).is_ok() {
            // SAFETY: a GL call on the current desktop context with no
            // pointer.
            #[expect(unsafe_code, reason = "glDeleteTextures")]
            unsafe {
                d.gl.delete_texture(t);
            }
        }
        egl.destroy_image(image);
    }

    /// Frees the desktop context and all it holds: at the ES context's own
    /// end.
    pub(super) fn drop_desktop(&mut self) {
        if let Some(Ok(d)) = self.desktop.take() {
            d.free(&self.egl);
        }
    }
}

impl Desktop {
    /// Makes the desktop context on `es`'s display, and makes the ES
    /// context current again before it returns.
    fn new(es: &Context) -> Result<Desktop, String> {
        let context = es.egl.desktop()?;
        let made = Desktop::set_up(es, context);
        if made.is_err() {
            es.egl.destroy_context(context);
        }
        let _ = es.egl.current();
        made
    }

    fn set_up(es: &Context, context: egl::Context) -> Result<Desktop, String> {
        es.egl.make_current(context)?;
        // SAFETY: the context is current on this thread, and each name
        // eglGetProcAddress resolves is the GL function of that name.
        #[expect(unsafe_code, reason = "loading the desktop context's function table")]
        let gl = unsafe {
            glow::Context::from_loader_function(|name| {
                es.egl
                    .proc_address(name)
                    .map_or(std::ptr::null(), |f| f as *const c_void)
            })
        };
        // SAFETY: glGetString on the current context.
        #[expect(unsafe_code, reason = "GL_VERSION")]
        let version = unsafe { gl.get_parameter_string(glow::VERSION) };
        let extensions = gl.supported_extensions();
        let pack_420 = extensions.contains("GL_ARB_shading_language_420pack");
        let (major, minor) = desktop_version(&version)
            .filter(|&(major, minor)| fits(major, minor, pack_420))
            .ok_or_else(|| words::desktop_too_old(&version))?;
        let info = DesktopGl {
            version,
            major,
            minor,
            pack_420,
        };
        if !extensions.contains("GL_OES_EGL_image") {
            return Err(words::DESKTOP_LACKS_OES_EGL_IMAGE.to_owned());
        }
        let image_target = es
            .egl
            .proc_address("glEGLImageTargetTexture2DOES")
            .ok_or_else(|| words::DESKTOP_LACKS_OES_EGL_IMAGE.to_owned())?;
        // SAFETY: the pointer is glEGLImageTargetTexture2DOES, which
        // GL_OES_EGL_image declares with this signature.
        #[expect(unsafe_code, reason = "a GL extension function loaded by name")]
        let image_target = unsafe {
            std::mem::transmute::<extern "system" fn(), ImageTargetTexture>(image_target)
        };
        // SAFETY: GL calls on the current desktop context; the one upload
        // reads `BLACK`, a whole pixel, with no buffer bound for pixel
        // transfers.
        #[expect(unsafe_code, reason = "the desktop context's objects for every draw")]
        let objects = unsafe {
            (|| -> Result<_, String> {
                let vao = gl.create_vertex_array()?;
                let draw_fb = gl.create_framebuffer()?;
                let read_fb = gl.create_framebuffer()?;
                // the desktop context binds no buffer for pixel transfers,
                // so the upload reads its four bytes from `BLACK`
                let empty = gl.create_texture()?;
                gl.bind_texture(glow::TEXTURE_2D, Some(empty));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    param(glow::RGBA8),
                    1,
                    1,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&BLACK)),
                );
                for p in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, p, param(glow::NEAREST));
                }
                gl.bind_texture(glow::TEXTURE_2D, None);
                let mut samplers = Vec::new();
                for filter in [glow::NEAREST, glow::LINEAR] {
                    let s = gl.create_sampler()?;
                    gl.sampler_parameter_i32(s, glow::TEXTURE_MIN_FILTER, param(filter));
                    gl.sampler_parameter_i32(s, glow::TEXTURE_MAG_FILTER, param(filter));
                    gl.sampler_parameter_i32(s, glow::TEXTURE_WRAP_S, param(glow::CLAMP_TO_EDGE));
                    gl.sampler_parameter_i32(s, glow::TEXTURE_WRAP_T, param(glow::CLAMP_TO_EDGE));
                    samplers.push(s);
                }
                gl.disable(glow::FRAMEBUFFER_SRGB);
                gl.disable(glow::DITHER);
                Ok((vao, draw_fb, read_fb, empty, samplers))
            })()
        }?;
        let (vao, draw_fb, read_fb, empty, samplers) = objects;
        let [nearest, linear] =
            <[_; 2]>::try_from(samplers).map_err(|_| words::TWO_SAMPLERS.to_owned())?;
        Ok(Desktop {
            context,
            gl,
            info,
            image_target,
            vao,
            draw_fb,
            read_fb,
            samplers: [nearest, linear],
            empty,
            images: BTreeMap::new(),
            srgb: None,
            drawn: None,
            programs: BTreeMap::new(),
        })
    }

    /// The texture `slot` holds, of `format` and `size` with one level,
    /// made anew when the size changes: the input's sRGB copy, or the
    /// texture the program draws into.
    fn sized(
        gl: &glow::Context,
        slot: &mut Option<(glow::NativeTexture, (u32, u32))>,
        format: u32,
        (width, height): (u32, u32),
    ) -> Result<glow::NativeTexture, Error> {
        if let Some((t, s)) = *slot
            && s == (width, height)
        {
            return Ok(t);
        }
        let (w, h) = (int(width)?, int(height)?);
        // SAFETY: GL calls on the current desktop context with no pointer.
        #[expect(unsafe_code, reason = "glTexStorage2D of a texture of the draw's own")]
        unsafe {
            if let Some((t, _)) = slot.take() {
                gl.delete_texture(t);
            }
            let t = gl
                .create_texture()
                .map_err(|e| Error::new(ErrorKind::Gl(0), e))?;
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, format, w, h);
            gl.bind_texture(glow::TEXTURE_2D, None);
            *slot = Some((t, (width, height)));
            Ok(t)
        }
    }

    /// Reads and drops the error flags the desktop context holds, which an
    /// earlier call raised, such as a compile, so the call about to read its
    /// own reads no other. The desktop context has no check of its own to
    /// set them aside for, unlike the ES context. Its callers make the
    /// desktop context current first.
    fn drain(gl: &glow::Context) {
        // SAFETY: glGetError, which takes no argument.
        #[expect(unsafe_code, reason = "glGetError")]
        unsafe {
            for _ in 0..super::ERRORS_MAX {
                if gl.get_error() == glow::NO_ERROR {
                    break;
                }
            }
        }
    }

    /// Attaches `texture` to the framebuffer bound at `target`.
    ///
    /// # Safety
    ///
    /// The desktop context is current, and `target` is a framebuffer
    /// target with a framebuffer of this context bound.
    #[expect(unsafe_code, reason = "glFramebufferTexture2D")]
    unsafe fn attach(gl: &glow::Context, target: u32, texture: glow::NativeTexture) {
        // SAFETY: the caller's promise, and a call with no pointer.
        unsafe {
            gl.framebuffer_texture_2d(
                target,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(texture),
                0,
            );
        }
    }

    /// The draw itself, on the current desktop context: the input's bytes
    /// blitted into the sRGB copy, turned over so its bottom row comes
    /// first; the program's one triangle over the texture it draws into,
    /// the input's sampler on the copy and every other sampler on the black
    /// pixel; and that texture blitted into the output, turned back. Gives
    /// the first GL error it raised.
    fn draw(
        &mut self,
        input: glow::NativeTexture,
        input_size: (u32, u32),
        output: glow::NativeTexture,
        (width, height): (u32, u32),
        filter: Filter,
        prepared: &Prepared,
    ) -> Result<(), Error> {
        let Prepared {
            program,
            values,
            samplers,
        } = prepared;
        Desktop::drain(&self.gl);
        let copy = Desktop::sized(&self.gl, &mut self.srgb, glow::SRGB8_ALPHA8, input_size)?;
        let drawn = Desktop::sized(&self.gl, &mut self.drawn, glow::RGBA8, (width, height))?;
        let (iw, ih) = (int(input_size.0)?, int(input_size.1)?);
        let (w, h) = (int(width)?, int(height)?);
        let unit = |u: u32| i32::try_from(u).unwrap_or(0);
        let sampler = match filter {
            Filter::Nearest => self.samplers[0],
            Filter::Linear => self.samplers[1],
        };
        let gl = &self.gl;
        // SAFETY: GL calls on the current desktop context, with its own
        // framebuffers bound before each attach; each uniform is set at a
        // location the program gave, with a value of its kind.
        #[expect(unsafe_code, reason = "the desktop context's copies and draw")]
        unsafe {
            // the input, turned over: a blit whose destination runs from
            // row ih to row 0 writes the source's first row last
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.read_fb));
            Desktop::attach(gl, glow::READ_FRAMEBUFFER, input);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.draw_fb));
            Desktop::attach(gl, glow::DRAW_FRAMEBUFFER, copy);
            gl.blit_framebuffer(
                0,
                0,
                iw,
                ih,
                0,
                ih,
                iw,
                0,
                glow::COLOR_BUFFER_BIT,
                glow::NEAREST,
            );
            Desktop::attach(gl, glow::DRAW_FRAMEBUFFER, drawn);
            gl.viewport(0, 0, w, h);
            gl.disable(glow::BLEND);
            gl.disable(glow::SCISSOR_TEST);
            gl.use_program(Some(*program));
            gl.active_texture(glow::TEXTURE0 + INPUT_UNIT);
            gl.bind_texture(glow::TEXTURE_2D, Some(copy));
            gl.bind_sampler(INPUT_UNIT, Some(sampler));
            gl.active_texture(glow::TEXTURE0 + EMPTY_UNIT);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.empty));
            gl.bind_sampler(EMPTY_UNIT, None);
            for (input, location) in samplers {
                let u = if *input { INPUT_UNIT } else { EMPTY_UNIT };
                gl.uniform_1_i32(location.as_ref(), unit(u));
            }
            for (location, value) in values {
                let l = location.as_ref();
                match *value {
                    Uniform::Float(v) => gl.uniform_1_f32(l, v),
                    Uniform::Vec2([x, y]) => gl.uniform_2_f32(l, x, y),
                    Uniform::Vec3([x, y, z]) => gl.uniform_3_f32(l, x, y, z),
                    Uniform::Vec4([x, y, z, a]) => gl.uniform_4_f32(l, x, y, z, a),
                    Uniform::Int(v) => gl.uniform_1_i32(l, v),
                    Uniform::Bool(v) => gl.uniform_1_i32(l, i32::from(v)),
                    Uniform::IVec4([x, y, z, a]) => gl.uniform_4_i32(l, x, y, z, a),
                    Uniform::UVec4([x, y, z, a]) => gl.uniform_4_u32(l, x, y, z, a),
                    Uniform::Texture(..) | Uniform::Volume(..) => {}
                }
            }
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.bind_vertex_array(None);
            gl.use_program(None);
            // the program's output, turned back into vtium's order
            Desktop::attach(gl, glow::READ_FRAMEBUFFER, drawn);
            Desktop::attach(gl, glow::DRAW_FRAMEBUFFER, output);
            gl.blit_framebuffer(
                0,
                0,
                w,
                h,
                0,
                h,
                w,
                0,
                glow::COLOR_BUFFER_BIT,
                glow::NEAREST,
            );
            let mut errors = Vec::new();
            for _ in 0..super::ERRORS_MAX {
                match gl.get_error() {
                    glow::NO_ERROR => break,
                    e => errors.push(e),
                }
            }
            super::sort(&errors, glow::NO_ERROR)
        }
    }

    /// Frees what the context holds, the images included, and the context.
    fn free(self, egl: &Egl) {
        if egl.make_current(self.context).is_ok() {
            // SAFETY: GL calls on the current desktop context with no
            // pointer.
            #[expect(unsafe_code, reason = "deleting the desktop context's objects")]
            unsafe {
                for p in self.programs.values() {
                    self.gl.delete_program(p.program);
                }
                for (_, t) in self.images.values() {
                    self.gl.delete_texture(*t);
                }
                for (t, _) in self.srgb.into_iter().chain(self.drawn) {
                    self.gl.delete_texture(t);
                }
                self.gl.delete_texture(self.empty);
                self.gl.delete_vertex_array(self.vao);
                self.gl.delete_framebuffer(self.draw_fb);
                self.gl.delete_framebuffer(self.read_fb);
                for s in self.samplers {
                    self.gl.delete_sampler(s);
                }
            }
        }
        for (image, _) in self.images.into_values() {
            egl.destroy_image(image);
        }
        egl.destroy_context(self.context);
        let _ = egl.current();
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]
mod tests {
    use super::*;

    fn software() -> Context {
        Context::software().unwrap_or_else(|e| panic!("{e}: Mesa's llvmpipe and EGL are needed"))
    }

    // A display older than EGL 1.5, whose core holds the handoff's fence,
    // wait and image calls, offers OpenGL ES alone: the desktop context is
    // refused as a compile error, at every call, before any is made.
    #[test]
    fn a_display_older_than_egl_1_5_offers_opengl_es_alone() {
        let mut gl = software();
        gl.egl.pretend_version((1, 4));
        for _ in 0..2 {
            let e = gl.desktop_version().unwrap_err();
            assert_eq!(e.kind, ErrorKind::Compile);
            assert_eq!(e.detail, words::egl_too_old_handoff(1, 4));
        }
    }

    // The desktop context runs shaders a person wrote, so it has robust
    // access and is lost on a GPU reset, as the ES context is, where the
    // driver gives both, as llvmpipe does.
    #[test]
    fn the_desktop_context_has_robust_access_on_llvmpipe() {
        let mut gl = software();
        let (_, d) = gl.desktop().unwrap();
        // SAFETY: glGetIntegerv of two integers on the current desktop
        // context.
        #[expect(unsafe_code, reason = "GL_CONTEXT_FLAGS and the reset strategy")]
        let (flags, strategy) = unsafe {
            (
                d.gl.get_parameter_i32(glow::CONTEXT_FLAGS),
                d.gl.get_parameter_i32(glow::RESET_NOTIFICATION_STRATEGY),
            )
        };
        let robust = u32::try_from(flags).unwrap_or(0) & glow::CONTEXT_FLAG_ROBUST_ACCESS_BIT;
        assert_ne!(robust, 0, "{flags:#x}");
        assert_eq!(
            u32::try_from(strategy).ok(),
            Some(glow::LOSE_CONTEXT_ON_RESET)
        );
    }

    /// A vertex shader of the desktop context that covers nothing, for a
    /// test that only compiles.
    const POINT: &str = "#version 420 core
void main() { gl_Position = vec4(0.0, 0.0, 0.0, 1.0); }
";

    /// A comment no earlier compile's text held, for the end of a shader
    /// whose compile a test needs to run: Mesa skips the compile of a text
    /// its disk cache of shaders already holds, and gives an empty log.
    fn unseen(context: &str) -> String {
        use std::hash::BuildHasher;
        let random = std::hash::RandomState::new().hash_one(context);
        format!("// {context} {random:016x}\n")
    }

    // A fragment shader that asks with `warn` for an extension no driver
    // offers compiles, and the driver's log of the compile comes back with
    // the program: GLSL 4.60's section 3.3 has the compiler warn on such
    // a directive, so every conforming driver gives a warning there. The
    // same shader without the directive gives an empty log. Each render
    // node that makes a desktop context gives the same, its warning naming
    // line 2, the directive's. Each text ends in a comment no earlier run
    // compiled, so that the driver compiles it.
    #[test]
    fn a_compile_that_succeeds_gives_the_drivers_warnings() {
        let warned = "#version 420 core
#extension GL_VTIUM_no_such_extension : warn
out vec4 color;
void main() { color = vec4(1.0); }
";
        let clean = "#version 420 core
out vec4 color;
void main() { color = vec4(1.0); }
";
        let mut contexts = vec![("llvmpipe".to_owned(), software())];
        for n in 128..136 {
            let node = format!("/dev/dri/renderD{n}");
            if let Ok(gl) = Context::on_render_node(node.as_ref()) {
                contexts.push((node, gl));
            }
        }
        for (name, mut gl) in contexts {
            let linked = gl
                .desktop_compile(POINT, &format!("{warned}{}", unseen(&name)))
                .unwrap();
            let lines: Vec<&str> = linked.log.lines().collect();
            assert!(
                matches!(lines.as_slice(), [line] if line.contains("warning") && line.contains("GL_VTIUM_no_such_extension")),
                "{name}: {:?}",
                linked.log
            );
            if gl.desktop_version().unwrap().version.contains("Mesa") {
                assert_eq!(
                    linked.log,
                    "0:2(12): warning: extension `GL_VTIUM_no_such_extension' unsupported in fragment shader\n",
                    "{name}"
                );
            }
            gl.free_desktop_program(linked.program).unwrap();
            let linked = gl
                .desktop_compile(POINT, &format!("{clean}{}", unseen(&name)))
                .unwrap();
            assert_eq!(linked.log, "", "{name}");
            gl.free_desktop_program(linked.program).unwrap();
        }
    }

    #[test]
    fn a_desktop_version_reads_its_major_and_minor_and_fits_ghosttys_glsl() {
        assert_eq!(
            desktop_version("4.6 (Core Profile) Mesa 26.2.6"),
            Some((4, 6))
        );
        assert_eq!(desktop_version("3.3.0 NVIDIA 620.73.04"), Some((3, 3)));
        assert_eq!(desktop_version("OpenGL ES 3.2 Mesa"), None);
        for (major, minor, pack, fit) in [
            (4, 6, false, true),
            (4, 3, false, true),
            (4, 2, false, true),
            (5, 0, false, true),
            (4, 1, false, false),
            (4, 1, true, true),
            (3, 3, true, true),
            (3, 3, false, false),
            (3, 2, true, false),
        ] {
            assert_eq!(fits(major, minor, pack), fit, "{major}.{minor} {pack}");
        }
    }
}
