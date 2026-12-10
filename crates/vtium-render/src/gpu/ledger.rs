//! The [`Ledger`]: one context's live handles, and the checks every [`Gl`]
//! implementation makes before a call reaches GL.
//!
//! The stand-in GL and the binary's adapter over vtium-platform's GL both
//! keep a ledger and route each call through it, so the two refuse the same
//! calls with the same errors (crates/AGENTS.md: a stand-in checks what the real
//! part checks). Each method that makes, uses or frees a handle takes the
//! GL work as a closure, which the ledger runs only once the call's
//! arguments have passed, and hands it the implementation's own name for
//! each object, a `u32` such as a GL object name.
//!
//! [`Gl`]: super::Gl

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

use super::gl::{
    ContextId, DesktopDraw, DesktopProgram, Draw, DrawTarget, Error, ErrorKind, Fence, Filter,
    Format, Handle, InputKind, Limits, Program, Size, Source, Texture, VOLUME_SIDE_MAX, Value,
};
use crate::gpu::words;
use crate::target::Rect;

/// The next context's id. Ids only tell contexts apart, and never reach a
/// pixel.
static NEXT_CONTEXT: AtomicU64 = AtomicU64::new(1);

/// A live texture, as the ledger knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureInfo {
    /// The implementation's name for it.
    pub name: u32,
    pub format: Format,
    /// Its first two sides; a volume's third side is its first.
    pub size: Size,
    /// Whether it is a 3D texture, which [`Ledger::create_volume`] made.
    pub volume: bool,
}

/// A live target, as the ledger knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetInfo {
    /// The implementation's name for it.
    pub name: u32,
    pub size: Size,
    /// The serial of the texture it draws into, for the upright frame;
    /// `None` for a display buffer or a buffer in GL's memory.
    texture: Option<u64>,
}

#[derive(Clone, Debug)]
struct ProgramInfo {
    name: u32,
    /// Each input's name and kind, as the program's source listed them.
    inputs: Vec<(String, InputKind)>,
}

/// A value of a draw's input with its texture resolved to the
/// implementation's name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Resolved {
    Texture(u32, Filter),
    Volume(u32, Filter),
    Float(f32),
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
    Int(i32),
    Bool(bool),
    IVec4([i32; 4]),
    UVec4([u32; 4]),
}

/// A draw whose handles have all passed, with the implementation's names.
#[derive(Clone, Debug, PartialEq)]
pub struct Checked<'a> {
    pub target: TargetInfo,
    pub program: u32,
    /// Each input's name and value, in the order the draw gave them.
    pub inputs: Vec<(&'a str, Resolved)>,
}

/// A desktop draw whose handles have all passed, with the
/// implementation's names.
#[derive(Clone, Debug, PartialEq)]
pub struct DesktopChecked<'a> {
    /// The frame drawn into.
    pub target: TargetInfo,
    /// The name of the texture the frame draws into.
    pub output: u32,
    pub program: u32,
    /// The input's sampler, the name of its texture, and its filter.
    pub input: (&'a str, u32, Filter),
    /// Each other uniform's name and value, in the order the draw gave
    /// them.
    pub values: Vec<(&'a str, Resolved)>,
}

/// One context's live handles and limits.
#[derive(Debug)]
pub struct Ledger {
    context: ContextId,
    limits: Limits,
    next: u64,
    lost: bool,
    textures: BTreeMap<u64, TextureInfo>,
    targets: BTreeMap<u64, TargetInfo>,
    programs: BTreeMap<u64, ProgramInfo>,
    /// The desktop context's programs, with the implementation's names.
    desktop: BTreeMap<u64, u32>,
    /// Each fence not yet waited on, with the implementation's name for it.
    fences: BTreeMap<u64, u32>,
}

fn misuse(detail: impl Into<String>) -> Error {
    Error::new(ErrorKind::Misuse, detail)
}

impl Ledger {
    /// A ledger for a new context with `limits`.
    pub fn new(limits: Limits) -> Ledger {
        Ledger {
            context: ContextId(NEXT_CONTEXT.fetch_add(1, Ordering::Relaxed)),
            limits,
            next: 1,
            lost: false,
            textures: BTreeMap::new(),
            targets: BTreeMap::new(),
            programs: BTreeMap::new(),
            desktop: BTreeMap::new(),
            fences: BTreeMap::new(),
        }
    }

    pub fn context(&self) -> ContextId {
        self.context
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// Marks the context lost: every later call fails with
    /// [`ErrorKind::ContextLost`]. The implementation calls it when GL
    /// reports the loss.
    pub fn lose(&mut self) {
        self.lost = true;
    }

    /// How many textures, targets and programs are live, the desktop
    /// context's programs among the programs.
    pub fn live(&self) -> (usize, usize, usize) {
        (
            self.textures.len(),
            self.targets.len(),
            self.programs.len().saturating_add(self.desktop.len()),
        )
    }

    /// How many fences are given out and not yet waited on.
    pub fn fences(&self) -> usize {
        self.fences.len()
    }

    /// Checks that `target` is live and this context's, and on success runs
    /// `submit`, which sends the frame's commands and makes a fence after
    /// them, and gives its name.
    pub fn submit(
        &mut self,
        target: &DrawTarget,
        submit: impl FnOnce(TargetInfo) -> Result<u32, Error>,
    ) -> Result<Fence, Error> {
        let info = self.target(target)?;
        let name = submit(info)?;
        let h = self.handle();
        self.fences.insert(h.serial, name);
        Ok(Fence(h))
    }

    /// Checks that `fence` is this context's and not yet waited on, and on
    /// success runs `wait` with its name and forgets it. A wait that fails
    /// forgets it too: the implementation frees the fence either way.
    pub fn wait(
        &mut self,
        fence: Fence,
        wait: impl FnOnce(u32) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let serial = self.own(&fence.0, "fence")?;
        let name = self
            .fences
            .remove(&serial)
            .ok_or_else(|| Error::new(ErrorKind::Handle, words::FENCE_WAITED))?;
        wait(name)
    }

    /// Fails once the context is lost.
    pub fn alive(&self) -> Result<(), Error> {
        if self.lost {
            return Err(Error::new(ErrorKind::ContextLost, words::CONTEXT_LOST));
        }
        Ok(())
    }

    fn handle(&mut self) -> Handle {
        let serial = self.next;
        self.next = self.next.saturating_add(1);
        Handle {
            context: self.context,
            serial,
        }
    }

    /// The serial of `h`, when this context made it.
    fn own(&self, h: &Handle, what: &str) -> Result<u64, Error> {
        self.alive()?;
        if h.context != self.context {
            return Err(Error::new(
                ErrorKind::Handle,
                words::what_belongs_another_context(what),
            ));
        }
        Ok(h.serial)
    }

    fn texture_info(&self, texture: &Texture) -> Result<TextureInfo, Error> {
        let serial = self.own(&texture.0, "texture")?;
        self.textures
            .get(&serial)
            .copied()
            .ok_or_else(|| Error::new(ErrorKind::Handle, words::TEXTURE_FREED))
    }

    /// Checks a 2D texture of `format` and `size`, and on success runs
    /// `make`, which makes it and gives its name. [`Format::Rgba16f`] is
    /// refused: only a 3D texture holds it.
    pub fn create_texture(
        &mut self,
        format: Format,
        size: Size,
        make: impl FnOnce() -> Result<u32, Error>,
    ) -> Result<Texture, Error> {
        self.alive()?;
        if format == Format::Rgba16f {
            return Err(misuse(words::RGBA16F_TEXTURE_3D_TEXTURE_WHICH_CREATE));
        }
        if !self.limits.fits_texture(size) {
            return Err(Error::new(
                ErrorKind::Limit,
                words::texture_too_large(size.width, size.height, self.limits.texture),
            ));
        }
        let name = make()?;
        let h = self.handle();
        self.textures.insert(
            h.serial,
            TextureInfo {
                name,
                format,
                size,
                volume: false,
            },
        );
        Ok(Texture(h))
    }

    /// Checks a 3D texture of [`Format::Rgba16f`], `side` texels along each
    /// axis, filled from `len` bytes, and on success runs `make`, which
    /// makes and fills it and gives its name. The side runs from 1 to
    /// [`VOLUME_SIDE_MAX`], and `len` is exactly its texels' bytes.
    pub fn create_volume(
        &mut self,
        side: u32,
        len: usize,
        make: impl FnOnce() -> Result<u32, Error>,
    ) -> Result<Texture, Error> {
        self.alive()?;
        if !(1..=VOLUME_SIDE_MAX).contains(&side) {
            return Err(Error::new(
                ErrorKind::Limit,
                words::n3d_texture_side_side_passes_largest(side, VOLUME_SIDE_MAX),
            ));
        }
        let need = u64::from(side)
            .pow(3)
            .saturating_mul(Format::Rgba16f.bytes() as u64);
        if u64::try_from(len).ok() != Some(need) {
            return Err(misuse(words::n3d_texture_side_side_takes_need(
                side, need, len,
            )));
        }
        let name = make()?;
        let h = self.handle();
        self.textures.insert(
            h.serial,
            TextureInfo {
                name,
                format: Format::Rgba16f,
                size: Size::new(side, side),
                volume: true,
            },
        );
        Ok(Texture(h))
    }

    /// Checks an upload of `len` bytes, rows `stride` apart, into `rect` of
    /// `texture`, and on success runs `fill` with the texture.
    pub fn fill_texture<T>(
        &self,
        texture: &Texture,
        rect: Rect,
        len: usize,
        stride: usize,
        fill: impl FnOnce(TextureInfo) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let info = self.texture_info(texture)?;
        if info.volume {
            return Err(misuse(words::N3D_TEXTURE_TAKES_NO_UPLOAD_AFTER));
        }
        if !info.size.holds(rect) {
            return Err(misuse(words::upload_past_texture(
                rect,
                info.size.width,
                info.size.height,
            )));
        }
        let bpp = info.format.bytes();
        let row = usize::try_from(rect.width)
            .ok()
            .and_then(|w| w.checked_mul(bpp))
            .ok_or_else(|| misuse(words::UPLOAD_ROW_TOO_LONG))?;
        if stride < row || stride.checked_rem(bpp) != Some(0) {
            return Err(misuse(words::stride_stride_bytes_does_hold_whole(
                stride, row,
            )));
        }
        let need = match usize::try_from(rect.height).unwrap_or(usize::MAX) {
            0 => 0,
            h => h
                .saturating_sub(1)
                .checked_mul(stride)
                .and_then(|n| n.checked_add(row))
                .unwrap_or(usize::MAX),
        };
        if len < need {
            return Err(misuse(words::upload_len_bytes_short_need_rectang(
                len, need,
            )));
        }
        fill(info)
    }

    /// Checks that `texture` is live and this context's, and on success runs
    /// `free` with it and forgets it.
    pub fn free_texture(
        &mut self,
        texture: Texture,
        free: impl FnOnce(TextureInfo) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let info = self.texture_info(&texture)?;
        free(info)?;
        self.textures.remove(&texture.0.serial);
        Ok(())
    }

    /// Checks an upright frame of `size` against the largest texture and
    /// viewport, and on success runs `make`, which makes its texture and its
    /// target and gives their names.
    pub fn create_frame(
        &mut self,
        size: Size,
        make: impl FnOnce() -> Result<(u32, u32), Error>,
    ) -> Result<DrawTarget, Error> {
        self.alive()?;
        if !self.limits.fits_texture(size) || !self.limits.fits_viewport(size) {
            return Err(Error::new(
                ErrorKind::Limit,
                words::frame_too_large(size.width, size.height),
            ));
        }
        let (texture, target) = make()?;
        let t = self.handle();
        self.textures.insert(
            t.serial,
            TextureInfo {
                name: texture,
                format: Format::Rgba8,
                size,
                volume: false,
            },
        );
        let h = self.handle();
        self.targets.insert(
            h.serial,
            TargetInfo {
                name: target,
                size,
                texture: Some(t.serial),
            },
        );
        Ok(DrawTarget {
            handle: h,
            size,
            texture: Some(Texture(t)),
        })
    }

    /// Checks a buffer of `size`, an imported display buffer or a buffer in
    /// GL's memory, against the largest renderbuffer and viewport, and on
    /// success runs `make` and records it as a target with no texture. The
    /// largest texture does not bound it.
    pub fn buffer(
        &mut self,
        size: Size,
        make: impl FnOnce() -> Result<u32, Error>,
    ) -> Result<DrawTarget, Error> {
        self.alive()?;
        if !self.limits.fits_buffer(size) {
            return Err(Error::new(
                ErrorKind::Limit,
                words::buffer_too_large(size.width, size.height),
            ));
        }
        let name = make()?;
        let h = self.handle();
        self.targets.insert(
            h.serial,
            TargetInfo {
                name,
                size,
                texture: None,
            },
        );
        Ok(DrawTarget {
            handle: h,
            size,
            texture: None,
        })
    }

    /// The live target `target`.
    pub fn target(&self, target: &DrawTarget) -> Result<TargetInfo, Error> {
        let serial = self.own(&target.handle, "target")?;
        self.targets
            .get(&serial)
            .copied()
            .ok_or_else(|| Error::new(ErrorKind::Handle, words::TARGET_FREED))
    }

    /// Checks `target` and on success runs `free` with it and the upright
    /// frame's texture, and forgets both.
    pub fn free_target(
        &mut self,
        target: DrawTarget,
        free: impl FnOnce(TargetInfo, Option<TextureInfo>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let info = self.target(&target)?;
        let texture = target
            .texture
            .as_ref()
            .map(|t| self.texture_info(t))
            .transpose()?;
        free(info, texture)?;
        self.targets.remove(&target.handle.serial);
        if let Some(t) = &target.texture {
            self.textures.remove(&t.0.serial);
        }
        Ok(())
    }

    /// Checks that each of `source`'s inputs is listed once and declared as
    /// a uniform of its kind, not an array, in one of its shaders, and that
    /// the GPU has `highp` in fragment shaders, and on success runs
    /// `compile`.
    pub fn compile(
        &mut self,
        source: &Source<'_>,
        compile: impl FnOnce() -> Result<u32, Error>,
    ) -> Result<Program, Error> {
        self.alive()?;
        if !self.limits.fragment_highp {
            return Err(Error::new(
                ErrorKind::Limit,
                words::FRAGMENT_SHADERS_LACK_HIGHP_WHICH_EVERY,
            ));
        }
        let declared = uniforms(&source.vertex_text())
            .into_iter()
            .chain(uniforms(&source.fragment_text()))
            .collect::<Vec<_>>();
        for (i, input) in source.inputs.iter().enumerate() {
            let Some(uniform) = declared.iter().find(|d| d.name == input.name) else {
                return Err(misuse(words::no_uniform(input.name)));
            };
            if uniform.array {
                return Err(misuse(words::uniform_is_array(input.name)));
            }
            if !glsl_types(input.kind).contains(&uniform.ty.as_str()) {
                return Err(misuse(words::uniform_type(
                    input.name,
                    &uniform.ty,
                    input.kind,
                )));
            }
            if source
                .inputs
                .get(..i)
                .is_some_and(|before| before.iter().any(|b| b.name == input.name))
            {
                return Err(misuse(words::input_twice(input.name)));
            }
        }
        let name = compile()?;
        let h = self.handle();
        self.programs.insert(
            h.serial,
            ProgramInfo {
                name,
                inputs: source
                    .inputs
                    .iter()
                    .map(|i| (i.name.to_owned(), i.kind))
                    .collect(),
            },
        );
        Ok(Program(h))
    }

    fn program_info(&self, program: &Program) -> Result<&ProgramInfo, Error> {
        let serial = self.own(&program.0, "program")?;
        self.programs
            .get(&serial)
            .ok_or_else(|| Error::new(ErrorKind::Handle, words::PROGRAM_FREED))
    }

    /// Checks `program` and on success runs `free` with its name and forgets
    /// it.
    pub fn free_program(
        &mut self,
        program: Program,
        free: impl FnOnce(u32) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let name = self.program_info(&program)?.name;
        free(name)?;
        self.programs.remove(&program.0.serial);
        Ok(())
    }

    /// Checks `draw`: its target and program live and this context's, a
    /// value of the right kind for each of the program's inputs and for
    /// nothing else, each texture live and this context's and none the
    /// target draws into. On success it gives the draw with each handle
    /// resolved.
    pub fn draw<'a>(&self, draw: &Draw<'a>) -> Result<Checked<'a>, Error> {
        let target = self.target(draw.target)?;
        let program = self.program_info(draw.program)?;
        for (input, _) in &program.inputs {
            if !draw.inputs.iter().any(|(n, _)| n == input) {
                return Err(misuse(words::draw_gives_no_value_input(input)));
            }
        }
        let mut inputs = Vec::with_capacity(draw.inputs.len());
        for (i, (name, value)) in draw.inputs.iter().enumerate() {
            let Some((_, kind)) = program.inputs.iter().find(|(p, _)| p == name) else {
                return Err(misuse(words::program_no_input_name(name)));
            };
            if *kind != value.kind() {
                return Err(misuse(words::value_kind(name, kind, value.kind())));
            }
            if draw
                .inputs
                .get(..i)
                .is_some_and(|before| before.iter().any(|(b, _)| b == name))
            {
                return Err(misuse(words::name_given_twice(name)));
            }
            inputs.push((*name, self.resolve(value, &target)?));
        }
        Ok(Checked {
            target,
            program: program.name,
            inputs,
        })
    }

    fn resolve(&self, value: &Value<'_>, target: &TargetInfo) -> Result<Resolved, Error> {
        Ok(match *value {
            Value::Texture(t, filter) => {
                let info = self.texture_info(t)?;
                if info.volume {
                    return Err(misuse(words::N2D_SAMPLER_GIVEN_3D_TEXTURE));
                }
                if target.texture == Some(t.0.serial) {
                    return Err(misuse(words::DRAW));
                }
                Resolved::Texture(info.name, filter)
            }
            Value::Volume(t, filter) => {
                let info = self.texture_info(t)?;
                if !info.volume {
                    return Err(misuse(words::N3D_SAMPLER_GIVEN_2D_TEXTURE));
                }
                Resolved::Volume(info.name, filter)
            }
            Value::Float(v) => Resolved::Float(v),
            Value::Vec2(v) => Resolved::Vec2(v),
            Value::Vec3(v) => Resolved::Vec3(v),
            Value::Vec4(v) => Resolved::Vec4(v),
            Value::Int(v) => Resolved::Int(v),
            Value::Bool(v) => Resolved::Bool(v),
            Value::IVec4(v) => Resolved::IVec4(v),
            Value::UVec4(v) => Resolved::UVec4(v),
        })
    }

    /// Runs `compile`, which compiles a program in the desktop context and
    /// gives its name with what the linked program reads, and records the
    /// program.
    pub fn desktop_compile<T>(
        &mut self,
        compile: impl FnOnce() -> Result<(u32, T), Error>,
    ) -> Result<(DesktopProgram, T), Error> {
        self.alive()?;
        let (name, reads) = compile()?;
        let h = self.handle();
        self.desktop.insert(h.serial, name);
        Ok((DesktopProgram(h), reads))
    }

    fn desktop_name(&self, program: &DesktopProgram) -> Result<u32, Error> {
        let serial = self.own(&program.0, "program")?;
        self.desktop
            .get(&serial)
            .copied()
            .ok_or_else(|| Error::new(ErrorKind::Handle, words::PROGRAM_FREED))
    }

    /// Checks `program`, a desktop program, and on success runs `free` with
    /// its name and forgets it.
    pub fn free_desktop_program(
        &mut self,
        program: DesktopProgram,
        free: impl FnOnce(u32) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let name = self.desktop_name(&program)?;
        free(name)?;
        self.desktop.remove(&program.0.serial);
        Ok(())
    }

    /// Checks `draw`: its program live and this context's, its target an
    /// upright or intermediate frame, which holds a texture, its input a
    /// live 2D texture that is not the one the target draws into, and each
    /// other value neither a texture nor a volume and named once. On
    /// success it gives the draw with each handle resolved.
    pub fn desktop_draw<'a>(&self, draw: &DesktopDraw<'a>) -> Result<DesktopChecked<'a>, Error> {
        let program = self.desktop_name(draw.program)?;
        let target = self.target(draw.target)?;
        let output = match &draw.target.texture {
            Some(t) => self.texture_info(t)?.name,
            None => return Err(misuse(words::DESKTOP_DRAWS_INTO_FRAME)),
        };
        let (sampler, texture, filter) = draw.input;
        let input = match self.resolve(&Value::Texture(texture, filter), &target)? {
            Resolved::Texture(name, filter) => (sampler, name, filter),
            _ => return Err(misuse(words::N2D_SAMPLER_GIVEN_3D_TEXTURE)),
        };
        let mut values = Vec::with_capacity(draw.values.len());
        for (i, (name, value)) in draw.values.iter().enumerate() {
            if matches!(value, Value::Texture(..) | Value::Volume(..)) {
                return Err(misuse(words::desktop_texture_value(name)));
            }
            let twice = *name == sampler
                || draw
                    .values
                    .get(..i)
                    .is_some_and(|before| before.iter().any(|(b, _)| b == name));
            if twice {
                return Err(misuse(words::name_given_twice(name)));
            }
            values.push((*name, self.resolve(value, &target)?));
        }
        Ok(DesktopChecked {
            target,
            output,
            program,
            input,
            values,
        })
    }

    /// Checks a copy of `src` of the upright frame `from` into the upright
    /// frame `to` at `at`: both live, this context's and made by
    /// [`Ledger::create_frame`], two frames and not one, and the rectangle
    /// wholly inside each. On success it gives the target `from` and the
    /// name of its texture, and the target `to`.
    pub fn copy_rect(
        &self,
        from: &DrawTarget,
        src: Rect,
        to: &DrawTarget,
        (x, y): (u32, u32),
    ) -> Result<(TargetInfo, u32, TargetInfo), Error> {
        let source = self.target(from)?;
        let dest = self.target(to)?;
        let texture = match (&from.texture, dest.texture) {
            (Some(t), Some(_)) => self.texture_info(t)?.name,
            _ => return Err(misuse(words::COPY_GOES_ONE_UPRIGHT_FRAME_ANOTHER)),
        };
        if from.handle.serial == to.handle.serial {
            return Err(misuse(words::COPY));
        }
        let put = Rect {
            x,
            y,
            width: src.width,
            height: src.height,
        };
        if src.area() == 0 || !source.size.holds(src) || !dest.size.holds(put) {
            return Err(misuse(words::copy_src_put_passes_one_frames(src, put)));
        }
        Ok((source, texture, dest))
    }

    /// Checks a read of `rect` of `target` into `len` bytes of RGBA8.
    pub fn read(&self, target: &DrawTarget, rect: Rect, len: usize) -> Result<TargetInfo, Error> {
        let info = self.target(target)?;
        if !info.size.holds(rect) {
            return Err(misuse(words::read_rect_passes_target(rect)));
        }
        let need = usize::try_from(rect.area().saturating_mul(4)).unwrap_or(usize::MAX);
        if len != need {
            return Err(misuse(words::read_need_bytes_given_len_bytes(need, len)));
        }
        Ok(info)
    }
}

/// The GLSL types an input of `kind` fills.
fn glsl_types(kind: InputKind) -> &'static [&'static str] {
    match kind {
        InputKind::Texture => &["sampler2D", "isampler2D", "usampler2D"],
        InputKind::Volume => &["sampler3D"],
        InputKind::Float => &["float"],
        InputKind::Vec2 => &["vec2"],
        InputKind::Vec3 => &["vec3"],
        InputKind::Vec4 => &["vec4"],
        InputKind::Int => &["int"],
        InputKind::Bool => &["bool"],
        InputKind::IVec4 => &["ivec4"],
        InputKind::UVec4 => &["uvec4"],
    }
}

/// A uniform a shader declares.
#[derive(Debug, PartialEq, Eq)]
struct Uniform {
    ty: String,
    name: String,
    array: bool,
}

/// `glsl` with each comment replaced by a space.
pub(super) fn without_comments(glsl: &str) -> String {
    let mut out = String::with_capacity(glsl.len());
    let mut rest = glsl;
    loop {
        let (at, line) = match (rest.find("//"), rest.find("/*")) {
            (None, None) => {
                out.push_str(rest);
                return out;
            }
            (Some(l), Some(b)) => (l.min(b), l < b),
            (Some(l), None) => (l, true),
            (None, Some(b)) => (b, false),
        };
        let (before, after) = rest.split_at(at);
        out.push_str(before);
        out.push(' ');
        rest = if line {
            after.find('\n').map_or("", |n| after.split_at(n).1)
        } else {
            after
                .get(2..)
                .and_then(|a| a.split_once("*/"))
                .map_or("", |(_, r)| r)
        };
    }
}

/// The uniforms `glsl` declares: each statement that starts with `uniform`,
/// outside a block, read up to its `;` with the comments and preprocessor
/// lines left out. A statement may declare several names, separated by
/// commas, and a name may be an array.
fn uniforms(glsl: &str) -> Vec<Uniform> {
    let text = without_comments(glsl);
    let mut found = Vec::new();
    for statement in text.split(';') {
        // a statement after a function's body starts after its last brace
        let statement = statement.rsplit('}').next().unwrap_or("");
        let decl = statement
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join(" ");
        let mut words = decl.split_whitespace();
        if words.next() != Some("uniform") || decl.contains('{') {
            continue;
        }
        let Some(ty) = words.find(|w| !matches!(*w, "highp" | "mediump" | "lowp")) else {
            continue;
        };
        let names: String = words.collect();
        for name in names.split(',') {
            let (name, array) = match name.split_once('[') {
                Some((n, _)) => (n, true),
                None => (name, false),
            };
            if !name.is_empty() {
                found.push(Uniform {
                    ty: ty.to_owned(),
                    name: name.to_owned(),
                    array,
                });
            }
        }
    }
    found
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;
    use crate::gpu::StandIn;

    /// The handle a caller would hold had it kept a copy: the types forbid
    /// one outside this crate, and the ledger refuses it all the same.
    fn copy(h: &Handle) -> Handle {
        Handle {
            context: h.context,
            serial: h.serial,
        }
    }

    #[test]
    fn a_freed_handle_is_refused_and_its_serial_never_comes_back() {
        let mut ledger = Ledger::new(StandIn::LIMITS);
        let size = Size::new(4, 4);
        let t = ledger.create_texture(Format::R8, size, || Ok(7)).unwrap();
        let kept = Texture(copy(&t.0));
        ledger.free_texture(t, |_| Ok(())).unwrap();
        // a new texture takes GL's freed name, never the freed serial
        let newer = ledger.create_texture(Format::R8, size, || Ok(7)).unwrap();
        assert_ne!(newer.0.serial, kept.0.serial);
        let rect = size.rect();
        let e = ledger
            .fill_texture(&kept, rect, 16, 4, |_| Ok(()))
            .unwrap_err();
        assert_eq!(e.kind, ErrorKind::Handle);
        assert_eq!(
            ledger.free_texture(kept, |_| Ok(())).unwrap_err().kind,
            ErrorKind::Handle
        );

        let target = ledger.buffer(size, || Ok(3)).unwrap();
        let kept = DrawTarget {
            handle: copy(&target.handle),
            size,
            texture: None,
        };
        ledger.free_target(target, |_, _| Ok(())).unwrap();
        assert_eq!(ledger.target(&kept).unwrap_err().kind, ErrorKind::Handle);
    }

    #[test]
    fn uniforms_are_read_from_each_kind_of_declaration() {
        let glsl = "#version 300 es\n\
            // uniform vec4 commented;\n\
            /* uniform vec4 also_commented; */\n\
            uniform highp sampler2D frame; // the upright frame\n\
            uniform vec2 a, b;\n\
            uniform vec4 palette[16];\n\
            uniform Colors { vec4 inside; };\n\
            vec4 f(vec4 c) { return c; }\n\
            uniform\n  uvec4 split_over_lines;\n";
        let found = uniforms(glsl);
        let got: Vec<(&str, &str, bool)> = found
            .iter()
            .map(|u| (u.ty.as_str(), u.name.as_str(), u.array))
            .collect();
        assert_eq!(
            got,
            [
                ("sampler2D", "frame", false),
                ("vec2", "a", false),
                ("vec2", "b", false),
                ("vec4", "palette", true),
                ("uvec4", "split_over_lines", false),
            ]
        );
    }

    #[test]
    fn a_failed_call_leaves_the_ledger_as_it_was() {
        let mut ledger = Ledger::new(StandIn::LIMITS);
        let gl_error = || Error::new(ErrorKind::OutOfMemory, "planted");
        let size = Size::new(4, 4);
        assert!(
            ledger
                .create_texture(Format::R8, size, || Err(gl_error()))
                .is_err()
        );
        assert!(ledger.create_frame(size, || Err(gl_error())).is_err());
        let t = ledger.create_texture(Format::R8, size, || Ok(1)).unwrap();
        // GL refused the free: the texture stays live, and the ledger with it
        let kept = Texture(copy(&t.0));
        assert!(ledger.free_texture(t, |_| Err(gl_error())).is_err());
        assert!(ledger.texture_info(&kept).is_ok());
        assert_eq!(ledger.live(), (1, 0, 0));
    }
}
