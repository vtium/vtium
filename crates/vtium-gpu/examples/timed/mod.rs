//! A GL that the GPU benchmarks wrap around the platform's: it times each
//! call it passes on, which on llvmpipe is where the drawing happens, and
//! counts the draws and the quads they send. `boing_bench` and
//! `scroll_bench` share it.

use std::time::{Duration, Instant};

use vtium_render::Rect;
use vtium_render::gpu::{
    Batch, Draw, DrawTarget, Error, Fence, Format, Gl, Limits, Program, Size, Source, Texture,
};

/// A GL that times each call it passes on to `gl`, and counts the draws
/// and the quads they send.
pub struct Timed<G> {
    gl: G,
    spent: Duration,
    draws: usize,
    quads: usize,
}

impl<G: Gl> Timed<G> {
    /// Wraps `gl`, with nothing timed or counted yet.
    pub fn new(gl: G) -> Self {
        Self {
            gl,
            spent: Duration::ZERO,
            draws: 0,
            quads: 0,
        }
    }

    fn timed<T>(&mut self, call: impl FnOnce(&mut G) -> T) -> T {
        let start = Instant::now();
        let out = call(&mut self.gl);
        self.spent += start.elapsed();
        out
    }

    /// The time spent in calls, the draws and the quads since the last
    /// take.
    pub fn take(&mut self) -> (Duration, usize, usize) {
        let taken = (self.spent, self.draws, self.quads);
        (self.spent, self.draws, self.quads) = (Duration::ZERO, 0, 0);
        taken
    }
}

impl<G: Gl> Gl for Timed<G> {
    type Buffer = G::Buffer;

    fn limits(&self) -> Limits {
        self.gl.limits()
    }

    fn create_texture(&mut self, format: Format, size: Size) -> Result<Texture, Error> {
        self.timed(|gl| gl.create_texture(format, size))
    }

    fn fill_texture(
        &mut self,
        texture: &Texture,
        rect: Rect,
        pixels: &[u8],
        stride: usize,
    ) -> Result<(), Error> {
        self.timed(|gl| gl.fill_texture(texture, rect, pixels, stride))
    }

    fn create_volume(&mut self, side: u32, texels: &[u8]) -> Result<Texture, Error> {
        self.timed(|gl| gl.create_volume(side, texels))
    }

    fn free_texture(&mut self, texture: Texture) -> Result<(), Error> {
        self.timed(|gl| gl.free_texture(texture))
    }

    fn create_frame(&mut self, size: Size) -> Result<DrawTarget, Error> {
        self.timed(|gl| gl.create_frame(size))
    }

    fn import_buffer(&mut self, buffer: &Self::Buffer) -> Result<DrawTarget, Error> {
        self.timed(|gl| gl.import_buffer(buffer))
    }

    fn create_buffer(&mut self, size: Size) -> Result<DrawTarget, Error> {
        self.timed(|gl| gl.create_buffer(size))
    }

    fn free_target(&mut self, target: DrawTarget) -> Result<(), Error> {
        self.timed(|gl| gl.free_target(target))
    }

    fn compile(&mut self, source: &Source<'_>) -> Result<Program, Error> {
        self.timed(|gl| gl.compile(source))
    }

    fn free_program(&mut self, program: Program) -> Result<(), Error> {
        self.timed(|gl| gl.free_program(program))
    }

    fn clear(&mut self, target: &DrawTarget, rect: Rect, color: u32) -> Result<(), Error> {
        self.timed(|gl| gl.clear(target, rect, color))
    }

    fn draw(&mut self, draw: &Draw<'_>) -> Result<(), Error> {
        self.draws += 1;
        self.quads += draw.quads.len();
        self.timed(|gl| gl.draw(draw))
    }

    /// A copy counts as a draw of one quad, which it is on the adapter.
    fn copy_rect(
        &mut self,
        from: &DrawTarget,
        src: Rect,
        to: &DrawTarget,
        at: (u32, u32),
    ) -> Result<(), Error> {
        self.draws += 1;
        self.quads += 1;
        self.timed(|gl| gl.copy_rect(from, src, to, at))
    }

    fn submit(&mut self, target: &DrawTarget) -> Result<Fence, Error> {
        self.timed(|gl| gl.submit(target))
    }

    fn wait(&mut self, fence: Fence) -> Result<(), Error> {
        self.timed(|gl| gl.wait(fence))
    }

    fn check(&mut self, batch: Batch) -> Result<(), Error> {
        self.timed(|gl| gl.check(batch))
    }

    fn read(&mut self, target: &DrawTarget, rect: Rect, out: &mut [u8]) -> Result<(), Error> {
        self.timed(|gl| gl.read(target, rect, out))
    }
}
