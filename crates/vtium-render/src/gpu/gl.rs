//! The `Gl` trait: what the GPU path asks of a GL context, in the
//! renderer's terms (ADR-1303 D7).
//!
//! vtium-render forbids unsafe code, so it never calls GL itself. It draws
//! through this trait. The binary implements it with an adapter over
//! vtium-platform's safe GL type, and the renderer's tests implement it with
//! `StandIn`, which records the calls and draws nothing.
//! Both check every call through one [`Ledger`](super::Ledger). The crate's
//! README lists what the ledger refuses, and what only a real driver can
//! refuse, which the stand-in cannot see.
//!
//! Every handle the trait gives out, a [`Texture`], a [`DrawTarget`], a
//! [`Program`] or a [`Fence`], is an owned value that names the context that made it. It
//! cannot be copied, and freeing it consumes it. A call with a handle that
//! was freed, or that another context made, returns an error of kind
//! [`ErrorKind::Handle`], so nothing the renderer does through the trait is
//! undefined behaviour.
//!
//! GL reports most of its own errors late, through an error flag. The
//! renderer reads that flag only at the batch boundaries D7 names, through
//! [`Gl::check`]: once after a batch of allocations and uploads, once after
//! a batch of draws and once at the end of a frame. A check after every call
//! would make a threaded driver wait for the GPU each time. The arguments of
//! each call are checked at once, before the call reaches GL.

use std::fmt;

use crate::gpu::words;
use crate::target::Rect;

/// A width and a height in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    pub const fn new(width: u32, height: u32) -> Size {
        Size { width, height }
    }

    /// The whole of it as a rectangle at the origin.
    pub fn rect(self) -> Rect {
        Rect {
            x: 0,
            y: 0,
            width: self.width,
            height: self.height,
        }
    }

    /// Whether `rect` lies wholly inside it.
    pub fn holds(self, rect: Rect) -> bool {
        rect.x
            .checked_add(rect.width)
            .is_some_and(|r| r <= self.width)
            && rect
                .y
                .checked_add(rect.height)
                .is_some_and(|b| b <= self.height)
    }
}

/// The pixel format of a texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// One 8-bit channel a pixel: a glyph's coverage mask (ADR-1300 D6).
    R8,
    /// Four 8-bit channels a pixel, red, green, blue and alpha in that
    /// order in memory: a picture, and the upright frame.
    Rgba8,
    /// Four half-precision floats a texel, red, green, blue and alpha in
    /// that order in memory, each little-endian: the head's color table,
    /// a 3D texture that [`Gl::create_volume`] makes.
    Rgba16f,
}

impl Format {
    /// Bytes each pixel takes.
    pub const fn bytes(self) -> usize {
        match self {
            Format::R8 => 1,
            Format::Rgba8 => 4,
            Format::Rgba16f => 8,
        }
    }
}

/// The largest side of a 3D texture that every OpenGL ES 3.0 context
/// takes: the least `GL_MAX_3D_TEXTURE_SIZE` the specification allows.
/// The color table, 33 a side, is well within it, so the renderer never
/// asks a context for its own figure.
pub const VOLUME_SIDE_MAX: u32 = 256;

/// The GPU's limits, which a context reports once when it is made.
///
/// Each is a fixed width or height that more memory does not lift
/// (ADR-1303 D3). OpenGL ES 3.0 guarantees a largest texture of at least
/// 2048 pixels a side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The largest side of a texture, `GL_MAX_TEXTURE_SIZE`.
    pub texture: u32,
    /// The largest side of a renderbuffer, `GL_MAX_RENDERBUFFER_SIZE`,
    /// which bounds an imported display buffer and a buffer in GL's memory.
    pub renderbuffer: u32,
    /// The largest viewport, `GL_MAX_VIEWPORT_DIMS`, which bounds every
    /// target the renderer draws into.
    pub viewport: Size,
    /// Whether fragment shaders have `highp` floats and integers. OpenGL ES
    /// 3.0 requires it, so a context of that version always reports true;
    /// the renderer compiles no program without it (ADR-1300 D6).
    pub fragment_highp: bool,
}

impl Limits {
    /// Whether a texture of `size` fits the largest texture.
    pub fn fits_texture(&self, size: Size) -> bool {
        (1..=self.texture).contains(&size.width) && (1..=self.texture).contains(&size.height)
    }

    /// Whether a target of `size` fits the largest viewport.
    pub fn fits_viewport(&self, size: Size) -> bool {
        (1..=self.viewport.width).contains(&size.width)
            && (1..=self.viewport.height).contains(&size.height)
    }

    /// Whether the GPU can draw into a display buffer of `size`, or a buffer
    /// in GL's memory: within the largest renderbuffer and the largest
    /// viewport. A display whose buffer does not fit draws on the CPU path
    /// while its size lasts (ADR-1303 D9).
    pub fn fits_buffer(&self, size: Size) -> bool {
        (1..=self.renderbuffer).contains(&size.width)
            && (1..=self.renderbuffer).contains(&size.height)
            && self.fits_viewport(size)
    }
}

/// Which context made a handle. Each [`Ledger`](super::Ledger) takes a new
/// one, so two contexts never share an id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContextId(pub(super) u64);

/// One handle's identity: its context, and a serial the context never gives
/// out twice, so a freed handle's serial never names a newer object.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Handle {
    pub(super) context: ContextId,
    pub(super) serial: u64,
}

/// A texture, owned by the renderer until it is freed.
#[derive(Debug, PartialEq, Eq)]
pub struct Texture(pub(super) Handle);

/// Something the renderer draws into: the upright frame, which holds its
/// own texture, a display buffer the context imported, or a buffer in GL's
/// memory that the frame is read back from.
#[derive(Debug, PartialEq, Eq)]
pub struct DrawTarget {
    pub(super) handle: Handle,
    pub(super) size: Size,
    pub(super) texture: Option<Texture>,
}

impl DrawTarget {
    /// Its size in pixels.
    pub fn size(&self) -> Size {
        self.size
    }

    /// The texture it draws into, for the upright frame, which a later pass
    /// reads; `None` for a display buffer or a buffer in GL's memory.
    pub fn texture(&self) -> Option<&Texture> {
        self.texture.as_ref()
    }
}

/// A program compiled from the renderer's own shader source.
#[derive(Debug, PartialEq, Eq)]
pub struct Program(pub(super) Handle);

/// A program that the second, desktop OpenGL context compiled, from a
/// shader in Ghostty's dialect.
///
/// The renderer draws everything else in its OpenGL ES 3.0 context. A
/// Ghostty shader is desktop GLSL, which an OpenGL ES context refuses in
/// 11 of 37 surveyed shaders, so a second context of desktop OpenGL on the
/// same display compiles and draws it, and the two contexts hand each
/// other the frame through EGL images of the renderer's own textures.
///
/// References:
/// - ADR-1304 D20, "desktop GL syntax compiled as desktop GLSL": the second context, made only where the GPU offers desktop OpenGL.
/// - ADR-1304 D20, "the handoff between the two contexts": EGL images of the renderer's textures, and a fence each way.
#[derive(Debug, PartialEq, Eq)]
pub struct DesktopProgram(pub(super) Handle);

/// A uniform that a program of the desktop context reads, as the linked
/// program lists it. A uniform the code never reads is not listed, so the
/// list says what a Ghostty shader uses without vtium reading its code.
///
/// References:
/// - ADR-1304 D20, "what the linked program says the shader uses": the active uniforms decide the clock and the translation report's lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Active {
    /// Its name, without the `[0]` that GL adds to an array's.
    pub name: String,
    /// The kind of value vtium can set on it, `InputKind::Texture` for a
    /// 2D sampler, and `None` for any other type, such as a matrix or
    /// another kind of sampler.
    pub kind: Option<InputKind>,
    /// How many elements it has: 1, or an array's length.
    pub count: u32,
}

/// What a program of the desktop context gives once it links: the
/// uniforms it reads, and the driver's log of its fragment shader's
/// compile, whose lines on a compile that succeeds are the compiler's
/// warnings. Both feed a Ghostty shader's translation report.
///
/// References:
/// - ADR-1304 D20, "the translation report": its lines come from the linked program's active uniforms and from the compiler's log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Linked {
    /// The uniforms the linked program reads.
    pub actives: Vec<Active>,
    /// The driver's log of the fragment shader's compile, as the driver
    /// gives it; empty when it gives none, as when the driver's cache of
    /// compiled shaders held the text and it skipped the compile.
    pub log: String,
}

/// The desktop context's OpenGL, from which a shader's translation chooses
/// its `#version` line. The context compiles one of the versions Ghostty's
/// GLSL needs: OpenGL 4.2 or later, or 3.3 to 4.1 with `pack_420`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopGl {
    /// `GL_VERSION`, such as "4.6 (Core Profile) Mesa 26.2.6", for the log.
    pub version: String,
    pub major: u32,
    pub minor: u32,
    /// Whether the context offers `GL_ARB_shading_language_420pack`.
    pub pack_420: bool,
}

/// One draw of a desktop program over the whole of an upright or
/// intermediate frame, `target`, reading the texture `input`.
///
/// The program sees Ghostty's contract: it reads `input` through the
/// sampler named `input.0` with its bottom row first, as OpenGL orders a
/// texture, and `gl_FragCoord` counts from the bottom left. vtium's frames
/// hold their top row first, so the draw hands the input over turned and
/// turns the program's output back. The program reads the input as linear
/// light: the desktop context reads an sRGB copy of it, so the GPU decodes
/// each pixel before it blends four of them, and the copy has one level,
/// so a filter reads no mipmap whatever level a read asks for. The program
/// draws encoded color, which the frame holds as it is. Each value of
/// `values` is set on the uniform of its name when the program reads that
/// uniform, and is skipped when it does not. Every other sampler the
/// program reads samples a texture of one black pixel.
///
/// References:
/// - ADR-1304 D20, its note of 2026-12-08: vtium intercepts nothing of a Ghostty shader's code, so the draw, not the shader, turns the frame over and back.
/// - ADR-1304 D20, "the handoff between the two contexts": the desktop context reads and draws the ES context's textures through EGL images.
/// - ADR-1304 D20, "the color" and "where the decode happens": a shader in Ghostty's dialect reads an SRGB8_ALPHA8 copy of its input.
/// - ADR-1304 D20, "the names": vtium sets each name it supports, leaves the rest at 0, and a sampler other than `iChannel0` reads black.
#[derive(Clone, Copy, Debug)]
pub struct DesktopDraw<'a> {
    pub target: &'a DrawTarget,
    pub program: &'a DesktopProgram,
    /// The sampler's name, the texture and its filter.
    pub input: (&'a str, &'a Texture, Filter),
    /// The other uniforms' values. A texture or a volume is refused here.
    pub values: &'a [(&'a str, Value<'a>)],
}

/// A point in a context's commands that the GPU passes once it has done
/// every command before it: the end of a frame, which [`Gl::submit`] gives
/// and [`Gl::wait`] waits on and frees.
#[derive(Debug, PartialEq, Eq)]
#[must_use = "a frame's fence is waited on before the display shows the buffer"]
pub struct Fence(pub(super) Handle);

/// The kind of a program's named input, a uniform of its source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    /// A sampler: a texture and how it is filtered.
    Texture,
    /// A `sampler3D`: a 3D texture that [`Gl::create_volume`] made, and how
    /// it is filtered.
    Volume,
    Float,
    Vec2,
    Vec3,
    Vec4,
    Int,
    Bool,
    IVec4,
    UVec4,
}

/// A named input of a program, which its source declares as a uniform.
/// The renderer's own inputs have names fixed in its source; a spatial
/// filter's parameters have names made from the filter's and the
/// parameter's, so a name is borrowed for as long as the source is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input<'a> {
    pub name: &'a str,
    pub kind: InputKind,
}

/// A program's source: the vertex and fragment shaders, each pieces of GLSL
/// joined in order, and the inputs the program takes.
///
/// Joining pieces is how the present pass folds in the color and spatial
/// steps that are switched on. Every piece is vtium-render's own GLSL but
/// a spatial filter's, which comes from its shader file, and which the
/// pipeline wraps in a prelude of its own.
///
/// References:
/// - ADR-1303 D6: present folds the color and spatial steps into its pass.
/// - ADR-1304 D3: a spatial filter's piece joins present after a prelude.
#[derive(Clone, Copy, Debug)]
pub struct Source<'a> {
    pub vertex: &'a [&'a str],
    pub fragment: &'a [&'a str],
    pub inputs: &'a [Input<'a>],
}

impl Source<'_> {
    /// The vertex shader's text.
    pub fn vertex_text(&self) -> String {
        self.vertex.concat()
    }

    /// The fragment shader's text.
    pub fn fragment_text(&self) -> String {
        self.fragment.concat()
    }
}

/// How a texture input is sampled where a texel does not meet a pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Nearest,
    Linear,
}

/// A value bound to a program's input for one draw.
#[derive(Clone, Copy, Debug)]
pub enum Value<'a> {
    Texture(&'a Texture, Filter),
    /// A 3D texture that [`Gl::create_volume`] made.
    Volume(&'a Texture, Filter),
    Float(f32),
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
    Int(i32),
    Bool(bool),
    IVec4([i32; 4]),
    UVec4([u32; 4]),
}

impl Value<'_> {
    /// The kind of input it fills.
    pub fn kind(&self) -> InputKind {
        match self {
            Value::Texture(..) => InputKind::Texture,
            Value::Volume(..) => InputKind::Volume,
            Value::Float(_) => InputKind::Float,
            Value::Vec2(_) => InputKind::Vec2,
            Value::Vec3(_) => InputKind::Vec3,
            Value::Vec4(_) => InputKind::Vec4,
            Value::Int(_) => InputKind::Int,
            Value::Bool(_) => InputKind::Bool,
            Value::IVec4(_) => InputKind::IVec4,
            Value::UVec4(_) => InputKind::UVec4,
        }
    }
}

/// One quad of a batch.
///
/// The adapter hands a batch to the vertex shader as instances of a strip
/// of four vertices, each quad's fields at fixed attribute locations: `dst`
/// at 0 as an `ivec4`, `src` at 1 and `params` at 2 as `uvec4`s. The vertex
/// shader takes the corner from `gl_VertexID` (`quad.vert`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quad {
    /// Where it draws in the target: x, y, width and height in the
    /// target's pixels, row 0 at the top. It may reach past the target's
    /// edges, and GL clips it.
    pub dst: [i32; 4],
    /// What it samples: x, y, width and height in texels.
    pub src: [u32; 4],
    /// Four values the program reads as it likes, such as a cell's colors.
    pub params: [u32; 4],
}

/// How a draw's pixels meet what the target holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    /// The draw's pixels replace the target's.
    Replace,
    /// Premultiplied over: `src + dst * (1 - src.a)`, GL's `GL_ONE`,
    /// `GL_ONE_MINUS_SRC_ALPHA`.
    Over,
}

/// One draw: a batch of quads through one program into one target.
#[derive(Clone, Copy, Debug)]
pub struct Draw<'a> {
    pub target: &'a DrawTarget,
    pub program: &'a Program,
    /// A value for each of the program's inputs, each named once.
    pub inputs: &'a [(&'a str, Value<'a>)],
    pub quads: &'a [Quad],
    pub blend: Blend,
    /// The rectangle the draw is cut to, in the target's pixels.
    pub scissor: Option<Rect>,
}

/// The batch whose GL errors a [`Gl::check`] reads (ADR-1303 D7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Batch {
    /// Allocations and uploads: textures made, filled or freed, targets
    /// made and programs compiled.
    Uploads,
    /// A slot's draws within a frame.
    Draws,
    /// The end of a frame.
    Frame,
}

/// What went wrong, sorted so that the head can decide what to do about it
/// (ADR-1303 D9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// The driver ran out of memory, `GL_OUT_OF_MEMORY`. GL's state is
    /// undefined afterwards.
    OutOfMemory,
    /// The context was lost. Every later call fails the same way.
    ContextLost,
    /// Any other error GL reported.
    Gl,
    /// A handle that was freed, or that another context made.
    Handle,
    /// A size past the GPU's limits.
    Limit,
    /// A call the trait's contract refuses: an upload outside its texture,
    /// an input the program lacks, a draw that reads its own target.
    Misuse,
    /// A shader that did not compile or a program that did not link.
    Compile,
    /// A display buffer the context could not import (ADR-1303 D9's first
    /// kind of failure, which a staging copy answers).
    Import,
}

/// An error from a [`Gl`] call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    /// The batch whose check found it, for an error GL reported late.
    pub batch: Option<Batch>,
    /// What happened, for the log.
    pub detail: String,
}

impl Error {
    pub fn new(kind: ErrorKind, detail: impl Into<String>) -> Error {
        Error {
            kind,
            batch: None,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.batch {
            Some(b) => words::gl_error_after(f, self.kind, b, &self.detail),
            None => write!(f, "{:?}: {}", self.kind, self.detail),
        }
    }
}

impl std::error::Error for Error {}

/// A GL context, as the renderer sees it.
///
/// Each call's arguments are checked when it is made, and a call that
/// fails the check reaches no GL. GL's own errors wait for [`Gl::check`].
pub trait Gl {
    /// A display buffer the display lent, as the implementation names it.
    type Buffer;

    /// The GPU's limits.
    fn limits(&self) -> Limits;

    /// Makes a texture of `format` and `size`, its contents undefined.
    fn create_texture(&mut self, format: Format, size: Size) -> Result<Texture, Error>;

    /// Fills `rect` of `texture` from `pixels`, rows `stride` bytes apart,
    /// each pixel in the texture's format.
    fn fill_texture(
        &mut self,
        texture: &Texture,
        rect: Rect,
        pixels: &[u8],
        stride: usize,
    ) -> Result<(), Error>;

    /// Makes a 3D texture of [`Format::Rgba16f`], `side` texels along each
    /// axis, and fills it from `texels`: `side`³ texels of 8 bytes, the
    /// first axis's index the fastest, then the second's, then the
    /// third's. A draw samples it through an input of kind
    /// [`InputKind::Volume`], clamped at its edges. Its side is at most
    /// [`VOLUME_SIDE_MAX`], and `texels` holds exactly its texels. A
    /// volume takes no later upload, so [`Gl::fill_texture`] refuses it;
    /// [`Gl::free_texture`] frees it. A call that fails leaves nothing
    /// made.
    fn create_volume(&mut self, side: u32, texels: &[u8]) -> Result<Texture, Error>;

    /// Frees `texture`.
    fn free_texture(&mut self, texture: Texture) -> Result<(), Error>;

    /// Makes an upright frame of `size`: a target that draws into a
    /// [`Format::Rgba8`] texture of its own, within the largest texture and
    /// viewport. A call that fails leaves nothing made.
    fn create_frame(&mut self, size: Size) -> Result<DrawTarget, Error>;

    /// A target that draws into the display buffer `buffer`, which must fit
    /// the largest renderbuffer and viewport.
    fn import_buffer(&mut self, buffer: &Self::Buffer) -> Result<DrawTarget, Error>;

    /// Makes a buffer of `size` in GL's memory, its contents undefined: a
    /// target that no pass samples, which [`Gl::read`] copies to memory. A
    /// head draws each frame into one for the staging copy, and reads it
    /// back into a display buffer the context does not import (ADR-1303
    /// D9, ADR-1401 D2). It must fit the largest renderbuffer and viewport,
    /// as a display buffer must, and the largest texture does not bound
    /// it. A call that fails leaves nothing made.
    fn create_buffer(&mut self, size: Size) -> Result<DrawTarget, Error>;

    /// Frees `target`, and the upright frame's texture with it.
    fn free_target(&mut self, target: DrawTarget) -> Result<(), Error>;

    /// Compiles and links `source`. Each of its inputs must be declared as
    /// a uniform in one of its shaders.
    fn compile(&mut self, source: &Source<'_>) -> Result<Program, Error>;

    /// Frees `program`.
    fn free_program(&mut self, program: Program) -> Result<(), Error>;

    /// Fills `rect` of `target` with `color`, `0x00RRGGBB`, opaque.
    fn clear(&mut self, target: &DrawTarget, rect: Rect, color: u32) -> Result<(), Error>;

    /// Draws a batch of quads.
    fn draw(&mut self, draw: &Draw<'_>) -> Result<(), Error>;

    /// Copies `src`, a rectangle of the upright frame `from`, into the
    /// upright frame `to`, its top left pixel at `at`, pixel for pixel.
    /// Both are targets that [`Gl::create_frame`] made, and the copied
    /// rectangle lies wholly inside each.
    ///
    /// `from` and `to` are two frames. GL leaves undefined a pass that
    /// reads the texture it draws into, so a move of pixels inside one
    /// frame goes through a scratch frame in two copies: out of the frame
    /// into the scratch, and back into the frame at its new place. Each
    /// copy reads what lay in its source before it, since GL runs one
    /// context's commands in order.
    ///
    /// References:
    /// - ADR-1310 D5, "The move pass": one draw shifts the rows the upright frame already holds, through a scratch strip.
    fn copy_rect(
        &mut self,
        from: &DrawTarget,
        src: Rect,
        to: &DrawTarget,
        at: (u32, u32),
    ) -> Result<(), Error>;

    /// Ends the frame drawn into `target`: sends its queued commands to the
    /// GPU and gives a fence after them, which [`Gl::wait`] waits on before
    /// the display shows the buffer.
    fn submit(&mut self, target: &DrawTarget) -> Result<Fence, Error>;

    /// Waits until the GPU has passed `fence`, so that every command before
    /// it is done, and frees it. The render thread waits before it gives
    /// the buffer back to the display, which then flips to a finished
    /// frame.
    fn wait(&mut self, fence: Fence) -> Result<(), Error>;

    /// Waits until the GPU has done every command sent before it, as
    /// `glFinish` does. The frame-rate floor's run times each of its frames
    /// on the CPU's clock between a finish before the frame and a finish
    /// after it, on every driver, and never through GL's timer queries,
    /// which a driver can report short.
    ///
    /// A context that cannot finish refuses the call, and the default does
    /// so, so a GL that does not implement it never times a frame short.
    ///
    /// References:
    /// - ADR-1304 D16: the run of 8 frames is timed with `glFinish` around each frame on every driver, because llvmpipe's timer query reported 8.7 ms for a frame that `glFinish` timed at 57.5 ms.
    fn finish(&mut self) -> Result<(), Error> {
        Err(Error::new(
            ErrorKind::Misuse,
            words::GL_CANNOT_WAIT_GPU_FINISH_COMMANDS,
        ))
    }

    /// The second, desktop OpenGL context's version, making the context at
    /// the first call; while no look holds a Ghostty shader, no call is
    /// made and no second context exists. A shader's translation chooses
    /// its `#version` line from it. A GPU that offers no desktop OpenGL, or
    /// none whose GLSL takes Ghostty's, or that lacks what the handoff
    /// needs, refuses the call as a compile error; the default refuses
    /// every call.
    fn desktop_version(&mut self) -> Result<DesktopGl, Error> {
        Err(Error::new(ErrorKind::Compile, words::NO_DESKTOP_GL))
    }

    /// Compiles and links a program in the second, desktop OpenGL context,
    /// and gives it with the uniforms it reads and the driver's log of its
    /// fragment shader's compile, making the context at the first call as
    /// [`Gl::desktop_version`] does. `vertex` and `fragment` are whole
    /// shaders, each with its `#version` line.
    ///
    /// A GPU that offers no desktop OpenGL, or lacks what the handoff
    /// needs, refuses the call as a compile error, which puts the display
    /// on the built-in vtlook; so does a shader the driver refuses, whose
    /// log the error carries. The default refuses every call, so a GL that
    /// has no second context draws without the shader.
    ///
    /// References:
    /// - ADR-1304 D20, "desktop GL syntax compiled as desktop GLSL": the version lines, and a GPU whose desktop OpenGL meets none of them.
    /// - ADR-1304 D6: a refused compile puts the head on the built-in vtlook.
    fn desktop_compile(
        &mut self,
        vertex: &str,
        fragment: &str,
    ) -> Result<(DesktopProgram, Linked), Error> {
        let _ = (vertex, fragment);
        Err(Error::new(ErrorKind::Compile, words::NO_DESKTOP_GL))
    }

    /// Draws `draw` in the desktop context: the context waits for the
    /// commands this context sent before, draws, and this context waits
    /// for the draw before its next command reads the target.
    fn desktop_draw(&mut self, draw: &DesktopDraw<'_>) -> Result<(), Error> {
        let _ = draw;
        Err(Error::new(ErrorKind::Misuse, words::NO_DESKTOP_GL))
    }

    /// Frees `program`, a program of the desktop context.
    fn free_desktop_program(&mut self, program: DesktopProgram) -> Result<(), Error> {
        let _ = program;
        Err(Error::new(ErrorKind::Handle, words::NO_DESKTOP_GL))
    }

    /// Reads GL's errors since the last check, for the batch that just
    /// ended. The error names the batch.
    fn check(&mut self, batch: Batch) -> Result<(), Error>;

    /// Reads `rect` of `target` into `out`, RGBA8 rows with no gap between
    /// them. For tests: a read makes the CPU wait for the GPU.
    fn read(&mut self, target: &DrawTarget, rect: Rect, out: &mut [u8]) -> Result<(), Error>;
}
