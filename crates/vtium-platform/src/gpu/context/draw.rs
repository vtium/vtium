//! A context's draws, clears, submits, waits and reads.
//!
//! A frame ends with a submit, which gives a fence, and a wait on it before
//! the display shows the buffer. The display flips to the buffer through
//! its dma-buf, and the kernel waits on the dma-buf's implicit fence only
//! once the driver has sent it the frame's work; a driver that queues GL
//! calls to a worker thread, as Mesa's glthread does, may return from
//! `glFlush` before then. So the render thread waits for the GPU itself:
//! an EGL fence sync made after the frame's commands and waited on with
//! `eglClientWaitSync`, or `glFinish` where the display or GL makes no
//! fence sync. Passing a fence's descriptor with an atomic commit as the
//! plane's `IN_FENCE_FD` would let the kernel wait instead, but a card
//! without atomic commits flips through the legacy page flip, which takes
//! no fence, and the wait on the render thread serves both and keeps the
//! descriptor out of the buffer's token.
//!
//! A draw is one instanced draw of a strip of four vertices per quad: each
//! quad's `dst` at attribute location 0 as an `ivec4` and its `src` and
//! `params` at 1 and 2 as `uvec4`s, each advancing once an instance. Its
//! textures take units in the order the draw lists them, each sampled with
//! the draw's filter through a sampler object.

use glow::HasContext;

use khronos_egl as egl;

use super::{Context, INSTANCE_BYTES, WaitFault, int, ints, misuse, name};
use crate::display::Rect;
use crate::gpu::words;
use crate::gpu::{Error, ErrorKind};

/// An EGL error as the context's: out of memory and a lost context keep
/// their kinds, which leave the GPU path (ADR-1303 D9), and any other is
/// an error of its EGL code.
fn egl_error(call: &str, e: egl::Error) -> Error {
    let kind = match e {
        egl::Error::BadAlloc => ErrorKind::OutOfMemory,
        egl::Error::ContextLost => ErrorKind::ContextLost,
        other => ErrorKind::Gl(egl::Int::from(other).unsigned_abs()),
    };
    Error::new(kind, format!("{call}: {e}"))
}

/// How a texture is sampled where a texel does not meet a pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Nearest,
    Linear,
}

/// How a draw's pixels meet what the target holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    /// Blending off: the draw's pixels replace the target's.
    Replace,
    /// Premultiplied over: `GL_ONE`, `GL_ONE_MINUS_SRC_ALPHA`.
    Over,
}

/// Where a program's uniform is, which [`Context::uniform_location`] gives
/// for a uniform the driver kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location(pub(super) u32);

/// A value set on a uniform for one draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Uniform {
    /// A texture, by name, and its filter.
    Texture(u32, Filter),
    /// A 3D texture that [`Context::create_volume`] made, by name, and its
    /// filter.
    Volume(u32, Filter),
    Float(f32),
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
    Int(i32),
    /// A `bool`, which GL sets as an integer, 1 for true.
    Bool(bool),
    IVec4([i32; 4]),
    UVec4([u32; 4]),
}

/// One quad's attributes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Instance {
    pub dst: [i32; 4],
    pub src: [u32; 4],
    pub params: [u32; 4],
}

/// One instanced draw.
#[derive(Clone, Copy, Debug)]
pub struct DrawCall<'a> {
    /// The framebuffer drawn into.
    pub framebuffer: u32,
    /// Its size, the viewport.
    pub size: (u32, u32),
    pub program: u32,
    /// Each uniform's value, at its location; a uniform the driver dropped,
    /// whose location is `None`, is not set.
    pub uniforms: &'a [(Option<Location>, Uniform)],
    pub instances: &'a [Instance],
    pub blend: Blend,
    /// The rectangle the draw is cut to.
    pub scissor: Option<Rect>,
}

impl Context {
    /// Binds `framebuffer` for drawing with a viewport of `size`. Its
    /// callers make the context current first.
    fn target(&self, framebuffer: u32, (width, height): (u32, u32)) -> Result<(), Error> {
        let fb = glow::NativeFramebuffer(name(framebuffer)?);
        let (w, h) = (int(width)?, int(height)?);
        // SAFETY: GL calls with no pointer.
        #[expect(unsafe_code, reason = "glBindFramebuffer and glViewport")]
        unsafe {
            self.gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(fb));
            self.gl.viewport(0, 0, w, h);
        }
        Ok(())
    }

    /// Fills `rect` of `framebuffer`, of `size`, with `color`, `0x00RRGGBB`,
    /// opaque.
    pub fn clear(
        &mut self,
        framebuffer: u32,
        size: (u32, u32),
        rect: Rect,
        color: u32,
    ) -> Result<(), Error> {
        let [x, y, w, h] = ints(rect)?;
        self.current()?;
        let [_, r, g, b] = color.to_be_bytes();
        let channel = |c: u8| f32::from(c) / 255.0;
        // SAFETY: GL calls on the current context with no pointer.
        #[expect(unsafe_code, reason = "glClear within a scissor")]
        unsafe {
            self.target(framebuffer, size)?;
            self.gl.enable(glow::SCISSOR_TEST);
            self.gl.scissor(x, y, w, h);
            self.gl.color_mask(true, true, true, true);
            self.gl.clear_color(channel(r), channel(g), channel(b), 1.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
        Ok(())
    }

    /// One instanced draw: four vertices a quad, in a strip, for each of
    /// `draw.instances`.
    pub fn draw(&mut self, draw: &DrawCall<'_>) -> Result<(), Error> {
        let count =
            i32::try_from(draw.instances.len()).map_err(|_| misuse(words::TOO_MANY_QUADS))?;
        if count == 0 {
            return Ok(());
        }
        let textures = draw
            .uniforms
            .iter()
            .filter(|(_, u)| matches!(u, Uniform::Texture(..) | Uniform::Volume(..)))
            .count();
        if u32::try_from(textures).map_or(true, |n| n > self.limits.texture_units) {
            return Err(misuse(words::draw_textures_textures_passes_gpu_units(
                textures,
                self.limits.texture_units,
            )));
        }
        for (_, u) in draw.uniforms {
            if let Uniform::Volume(texture, _) = u
                && !self.volumes.contains_key(texture)
            {
                return Err(misuse(words::texture_texture_no_3d_texture_context(
                    texture,
                )));
            }
        }
        let program = glow::NativeProgram(name(draw.program)?);
        let scissor = draw.scissor.map(ints).transpose()?;
        let mut bytes = Vec::with_capacity(draw.instances.len().saturating_mul(INSTANCE_BYTES));
        for q in draw.instances {
            for v in q.dst {
                bytes.extend(v.to_ne_bytes());
            }
            for v in q.src.iter().chain(&q.params) {
                bytes.extend(v.to_ne_bytes());
            }
        }
        self.current()?;
        // SAFETY: GL calls on the current context. The vertex array reads
        // three 16-byte vectors at offsets 0, 16 and 32 of each 48-byte
        // instance of the instance buffer, which holds exactly `count`
        // instances once `bytes` fills it. No other attribute is enabled.
        #[expect(
            unsafe_code,
            reason = "an instanced draw of the instances uploaded here"
        )]
        unsafe {
            let gl = &self.gl;
            self.target(draw.framebuffer, draw.size)?;
            match scissor {
                Some([x, y, w, h]) => {
                    gl.enable(glow::SCISSOR_TEST);
                    gl.scissor(x, y, w, h);
                }
                None => gl.disable(glow::SCISSOR_TEST),
            }
            gl.use_program(Some(program));
            let mut unit = 0u32;
            for &(location, value) in draw.uniforms {
                let at = location.map(|l| glow::NativeUniformLocation(l.0));
                let at = at.as_ref();
                match value {
                    Uniform::Texture(texture, filter) => {
                        let texture = glow::NativeTexture(name(texture)?);
                        let [nearest, linear] = self.samplers;
                        let sampler = match filter {
                            Filter::Nearest => nearest,
                            Filter::Linear => linear,
                        };
                        gl.active_texture(glow::TEXTURE0.saturating_add(unit));
                        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                        gl.bind_sampler(unit, Some(sampler));
                        gl.uniform_1_i32(at, int(unit)?);
                        unit = unit.saturating_add(1);
                    }
                    Uniform::Volume(texture, filter) => {
                        // The context's sampler objects clamp only two
                        // axes, so a volume samples through its own
                        // parameters, which clamp all three, with the
                        // draw's filter set on it here.
                        let texture = glow::NativeTexture(name(texture)?);
                        let filter = match filter {
                            Filter::Nearest => glow::NEAREST,
                            Filter::Linear => glow::LINEAR,
                        };
                        gl.active_texture(glow::TEXTURE0.saturating_add(unit));
                        gl.bind_texture(glow::TEXTURE_3D, Some(texture));
                        gl.bind_sampler(unit, None);
                        for p in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                            gl.tex_parameter_i32(glow::TEXTURE_3D, p, super::param(filter));
                        }
                        gl.uniform_1_i32(at, int(unit)?);
                        unit = unit.saturating_add(1);
                    }
                    Uniform::Float(v) => gl.uniform_1_f32(at, v),
                    Uniform::Vec2([a, b]) => gl.uniform_2_f32(at, a, b),
                    Uniform::Vec3([a, b, c]) => gl.uniform_3_f32(at, a, b, c),
                    Uniform::Int(v) => gl.uniform_1_i32(at, v),
                    Uniform::Bool(v) => gl.uniform_1_i32(at, i32::from(v)),
                    Uniform::Vec4([a, b, c, d]) => gl.uniform_4_f32(at, a, b, c, d),
                    Uniform::IVec4([a, b, c, d]) => gl.uniform_4_i32(at, a, b, c, d),
                    Uniform::UVec4([a, b, c, d]) => gl.uniform_4_u32(at, a, b, c, d),
                }
            }
            match draw.blend {
                Blend::Replace => gl.disable(glow::BLEND),
                Blend::Over => {
                    gl.enable(glow::BLEND);
                    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                }
            }
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.instances));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STREAM_DRAW);
            gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, count);
            gl.bind_vertex_array(None);
        }
        Ok(())
    }

    /// Ends a frame: makes a fence after the queued commands, and gives
    /// its name for [`Context::wait`], which sends the commands to the GPU
    /// and waits.
    /// Where the context makes no fence sync, `glFinish` waits for the GPU
    /// here, and the wait finds the frame finished.
    pub fn submit(&mut self) -> Result<u32, Error> {
        self.current()?;
        let sync = if self.fence_sync {
            Some(
                self.egl
                    .fence()
                    .map_err(|e| egl_error("eglCreateSync", e))?,
            )
        } else {
            // SAFETY: a GL call on the current context.
            #[expect(unsafe_code, reason = "glFinish")]
            unsafe {
                self.gl.finish();
            }
            None
        };
        self.last_fence = self.last_fence.wrapping_add(1).max(1);
        self.fences.insert(self.last_fence, sync);
        Ok(self.last_fence)
    }

    /// Waits until the GPU has done every command sent before it, with
    /// `glFinish`, on every driver. The frame-rate floor's run times each
    /// frame on the CPU's clock between a finish before it and a finish
    /// after it, so the time holds all the work the GPU did for the frame.
    /// GL's timer queries would be cheaper, but a driver can report them
    /// short.
    ///
    /// References:
    /// - ADR-1304 D16: the run of 8 frames is timed with `glFinish` around each frame on every driver, never with timer queries.
    pub fn finish(&mut self) -> Result<(), Error> {
        self.current()?;
        // SAFETY: a GL call on the current context.
        #[expect(unsafe_code, reason = "glFinish")]
        unsafe {
            self.gl.finish();
        }
        Ok(())
    }

    /// Waits until the GPU has done every command before the fence
    /// `fence` that [`Context::submit`] gave, and forgets it. Refused,
    /// reaching no EGL, for a name no submit gave or a wait already took.
    /// A GPU that has not passed the fence within `GPU_FENCE_WAIT_MS`, or
    /// that was reset meanwhile, fails it as a lost context, so the frame
    /// never reaches the screen and the head leaves the GPU path (ADR-1303
    /// D9). A test's fault for the wait ends with it, whichever way it
    /// returns.
    pub fn wait(&mut self, fence: u32) -> Result<(), Error> {
        let fault = self.wait_fault.take();
        let sync = self
            .fences
            .remove(&fence)
            .ok_or_else(|| misuse(words::no_fence_fence_waits(fence)))?;
        let Some(sync) = sync else {
            return Ok(());
        };
        if let Err(e) = self.current() {
            self.egl.destroy_sync(sync);
            return Err(e);
        }
        let ms = crate::bounds::GPU_FENCE_WAIT_MS;
        let ns = u64::try_from(ms)
            .unwrap_or(u64::MAX)
            .saturating_mul(1_000_000);
        let signalled = self
            .egl
            .wait(sync, ns)
            .map_err(|e| egl_error("eglClientWaitSync", e))?
            && fault != Some(WaitFault::TimedOut);
        if !signalled {
            return Err(Error::new(
                ErrorKind::ContextLost,
                words::gpu_did_finish_frame_within_ms(ms),
            ));
        }
        // a reset that killed the frame shows in the reset status, not the
        // fence
        if self.reset() != glow::NO_ERROR || fault == Some(WaitFault::Reset) {
            return Err(Error::new(ErrorKind::ContextLost, words::GPU_RESET));
        }
        Ok(())
    }

    // How many fences a submit gave and no wait has taken: for the tests
    // that a frame's fence is waited on.
    #[doc(hidden)]
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn pending_fences(&self) -> usize {
        self.fences.len()
    }

    // Whether the GPU has passed the fence `fence` that a submit gave,
    // asked without waiting and without sending the context's queued
    // commands, and kept for its wait: for the test that a finish returns
    // only once the GPU has done the work sent before it. A fence that
    // `glFinish` already finished has passed.
    #[doc(hidden)]
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn passed(&self, fence: u32) -> Result<bool, Error> {
        let sync = self
            .fences
            .get(&fence)
            .ok_or_else(|| misuse(words::no_fence_fence_waits(fence)))?;
        match sync {
            Some(sync) => self
                .egl
                .passed(*sync)
                .map_err(|e| egl_error("eglClientWaitSync", e)),
            None => Ok(true),
        }
    }

    // The count of EGL fences made and not destroyed, which outlives the
    // context: for the tests that each fence is destroyed.
    #[doc(hidden)]
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn live_syncs(&self) -> std::rc::Rc<std::cell::Cell<usize>> {
        self.egl.syncs()
    }

    // For each EGL fence made since the last call, whether the ES context
    // was current when it was made, as opposed to the desktop context: for
    // the test that each fence of a desktop draw's handoff goes into the
    // commands of the context it follows.
    #[doc(hidden)]
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn fences_in_es(&self) -> Vec<bool> {
        self.egl.fenced()
    }

    // Makes the next wait find its fence not passed within the bound, after
    // it has waited: for the test of what a wait that times out gives.
    #[doc(hidden)]
    #[cfg(test)]
    pub fn time_out_next_wait(&mut self) {
        self.wait_fault = Some(WaitFault::TimedOut);
    }

    // Makes the next wait find the GPU reset once its fence passed: for the
    // test of what a wait that finds a reset gives.
    #[doc(hidden)]
    #[cfg(test)]
    pub fn reset_in_next_wait(&mut self) {
        self.wait_fault = Some(WaitFault::Reset);
    }

    // Ends every frame with glFinish in place of a fence sync, as on a
    // display or GL that makes none: for the test of that path.
    #[doc(hidden)]
    #[cfg(test)]
    pub fn force_finish(&mut self) {
        self.fence_sync = false;
    }

    /// Reads `rect` of `framebuffer` into `out`, RGBA8 rows with no gap
    /// between them. Refused, reaching no GL, unless `out` is exactly the
    /// rectangle's size.
    pub fn read(&mut self, framebuffer: u32, rect: Rect, out: &mut [u8]) -> Result<(), Error> {
        let fb = glow::NativeFramebuffer(name(framebuffer)?);
        let [x, y, w, h] = ints(rect)?;
        let need = u64::from(rect.width)
            .checked_mul(u64::from(rect.height))
            .and_then(|n| n.checked_mul(4))
            .and_then(|n| usize::try_from(n).ok());
        if need != Some(out.len()) {
            return Err(misuse(words::read_x_pixels_given_bytes(
                rect.width,
                rect.height,
                out.len(),
            )));
        }
        if out.is_empty() {
            return Ok(());
        }
        self.current()?;
        // SAFETY: with no buffer bound for packing, an alignment of 1, no
        // row length and no skipped pixels or rows, GL writes `w * h * 4`
        // bytes of RGBA8, which is `out`'s length.
        #[expect(unsafe_code, reason = "glReadPixels into a slice checked above")]
        unsafe {
            self.gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
            self.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            self.gl.pixel_store_i32(glow::PACK_ROW_LENGTH, 0);
            self.gl.pixel_store_i32(glow::PACK_SKIP_PIXELS, 0);
            self.gl.pixel_store_i32(glow::PACK_SKIP_ROWS, 0);
            self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fb));
            self.gl.read_pixels(
                x,
                y,
                w,
                h,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(out)),
            );
        }
        Ok(())
    }
}
