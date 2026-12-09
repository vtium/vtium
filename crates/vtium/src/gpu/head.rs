//! A head's GPU path on its render thread (ADR-1303 D9, D11 part 6).
//!
//! A head whose `hwaccel` is on makes one GL context on its render thread,
//! on the render node of the card that drives its first display, and keeps
//! a [`Pipeline`] for each of its displays. A display that lends its own
//! buffer as a dma-buf has each frame drawn straight into that buffer: the
//! head imports it once for each buffer of the display's lease, presents
//! the pipeline into it at the buffer's age, and waits on the frame's fence
//! before the buffer goes back, with no copy and nothing read back. A
//! display that lends its buffer in memory, as the CPU path's buffer is,
//! has each frame drawn into a frame of the display's size kept in GL, the
//! staging frame, and the part of it the buffer lacks at its age is read
//! back into the buffer. That read is the staging copy, which a display
//! takes until its buffers are dma-bufs, and again when the head cannot
//! import them. The staging frame is a renderbuffer, which the GPU's
//! largest renderbuffer bounds as it bounds a display's own buffer, so a
//! display wider or taller than the GPU's largest texture draws on the GPU
//! path, its upright frame in tiles (ADR-1303 D3).
//!
//! A buffer the head cannot import is no failure of the GPU path: the frame
//! goes back undrawn, and the loop asks the display for buffers in memory,
//! which the staging copy serves. A frame that fails on a display's own
//! buffer cannot be drawn on the CPU path, which has no memory to write, so
//! it is dropped, and the next frame is drawn whole.
//!
//! A set-up that fails at any step leaves the head on the CPU path, and the
//! loop logs the step. During a run the failures are sorted by their kind
//! (ADR-1303 D9): a frame a GL error fails is dropped from the GPU path and
//! drawn on the CPU path whole, and the next frame on the GPU path draws
//! whole too; a GL error in two of one display's frames in a row, or in
//! three of its last 60, an out-of-memory error or a lost context ends the
//! GPU path for the head until vtium restarts, since GL's state cannot be
//! trusted after them (`Window`). A display's set-up counts the same way.
//! A display the GPU path cannot set up at its size for any other reason,
//! such as a size past the GPU's limits or a shader that does not compile,
//! holds the whole head on the CPU path while the display keeps that size:
//! the head keeps its context and each other display's pipeline with its
//! programs, gives back every display's textures and frames as at a VT
//! release, and draws on the GPU path again once the display takes a size
//! the GPU path sets up or leaves the head. The hold clears every display's
//! window of frames.
//! After three trips back in a run, the next hold ends the GPU path for the
//! head until vtium restarts (`TripsBack`).
//!
//! A display is past the GPU's limits when its buffer is wider or taller
//! than the GPU's largest renderbuffer, `GL_MAX_RENDERBUFFER_SIZE`, or its
//! largest viewport, `GL_MAX_VIEWPORT_DIMS`. The head checks it before it
//! sets the display up: when the display appears and at each change of its
//! size, since a mode change that keeps the size meets the same limits.
//!
//! When the head's VT is released ([`HeadGpu::release`]), and when a display
//! holds the head on the CPU path, each display gives back what it holds in
//! GL, its glyph and picture textures, its upright frame, its staging frame
//! and its imported buffers, and keeps the context and the compiled
//! programs, so a console in the background or on the CPU path holds no
//! textures. The next frame on the GPU path makes them again and draws
//! whole.
//!
//! References:
//! - ADR-1401 D2, "The GPU path keeps no shadow either": the display's GBM buffer, imported as an EGL image and drawn into.
//! - ADR-1303 D9: a buffer the render thread cannot import reaches its display through a staging copy, and a GL error drops the frame.
//! - ADR-1303 D11 part 6: the displays lending their buffers as dma-bufs.

use super::words;
use std::collections::BTreeMap;
use std::path::PathBuf;
#[cfg(feature = "filters")]
use std::time::Duration;

use vtium_platform::display::{DisplayId, DmaBuf};
use vtium_platform::gpu as platform;
#[cfg(not(feature = "filters"))]
use vtium_render::gpu::Config;
#[cfg(feature = "filters")]
use vtium_render::gpu::measure::{self, Floor, Judged, Ticks};
use vtium_render::gpu::{DrawTarget, Error, ErrorKind, Gl, Limits, Pipeline, Size, Spatial};
use vtium_render::{Depth, DrawState, Mapped, Orientation, Placed, Rect, Renderer, Stats, Target};
use vtium_term::Frame;

use super::PlatformGl;
use super::flap::{Hold, TRIPS_BACK, TripsBack, Window};
use crate::font::DisplayFace;
use crate::head::view::OnGpuFrame;
#[cfg(any(test, feature = "test-hooks"))]
use crate::painter::{Fault, SetUpFault, TestGpu};
use crate::painter::{GpuSource, Note};

/// A frame-rate floor's run that the loop asks the GPU path to make on a
/// display, after the display's next frame: the floor to judge the run
/// against, the display's refresh interval, and the ticks the run gives a
/// shader that reads the time. The number comes back with what the run
/// found, so the loop can tell the answer to its latest question apart
/// from the answer to one it asked before.
///
/// References:
/// - ADR-1304 D16: the floor, judged against the display's refresh rate.
/// - ADR-1305 D4: the run's ticks, from time 0 a refresh apart, or time 0 under `look-clock=off`.
#[cfg(feature = "filters")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloorRun {
    pub number: u64,
    pub floor: Floor,
    pub refresh: Duration,
    pub ticks: Ticks,
}

/// A test's clock for the frame-rate floor's run: each reading is `step`
/// after the one before, so each frame of the run takes `step`, the time
/// the test gives.
#[cfg(all(feature = "filters", any(test, feature = "test-hooks")))]
struct Given {
    at: Duration,
    step: Duration,
}

#[cfg(all(feature = "filters", any(test, feature = "test-hooks")))]
impl measure::Clock for Given {
    fn now(&mut self) -> Duration {
        self.at = self.at.saturating_add(self.step);
        self.at
    }
}

/// One display's frames on the GPU path: its pipeline, and the buffer in
/// GL that each frame is presented into: the display's own buffers,
/// imported, or the staging frame, read back from.
struct Display {
    pipeline: Pipeline,
    /// The chain of spatial filters the pipeline was set up with. The
    /// pipeline drops it when the driver refuses it, and keeps no copy, so
    /// the display remembers what it asked for: a refused chain is not set
    /// up again until the head's vtlook changes it.
    spatial: std::sync::Arc<Spatial>,
    /// The buffer in GL's memory that each frame is presented into and
    /// read back from, while the display lends its buffers in memory: made
    /// at the display's set-up, and again at the first frame after a
    /// release or after the display lent its own buffers.
    staging: Option<DrawTarget>,
    /// The display's own buffers, imported, while it lends them as
    /// dma-bufs.
    imports: Imports,
}

/// A display's own buffers, imported for one lease of them, each by its
/// index among the display's buffers. A display given new buffers takes a
/// new lease, so the imports of the old lease are freed at the first token
/// of the new one: the head keeps no import past the buffers it was made
/// for, and never the dma-buf itself.
#[derive(Default)]
struct Imports {
    lease: u64,
    targets: Vec<(usize, DrawTarget)>,
}

impl Imports {
    /// Frees each import. An error freeing one is the driver's to report at
    /// the next check.
    fn free(&mut self, gl: &mut PlatformGl) {
        for (_, target) in self.targets.drain(..) {
            let _ = gl.free_target(target);
        }
    }

    /// The import of the buffer `lent` names, made with `import` when the
    /// lease has none of it yet. A new lease frees the imports of the old.
    fn target(
        &mut self,
        gl: &mut PlatformGl,
        lent: &Straight<'_>,
        import: impl FnOnce(&mut PlatformGl, &DmaBuf) -> Result<DrawTarget, Error>,
    ) -> Result<&DrawTarget, Error> {
        if self.lease != lent.lease {
            self.free(gl);
            self.lease = lent.lease;
        }
        let at = match self.targets.iter().position(|(i, _)| *i == lent.index) {
            Some(at) => at,
            None => {
                let target = import(gl, lent.buffer)?;
                self.targets.push((lent.index, target));
                self.targets.len().saturating_sub(1)
            }
        };
        self.targets
            .get(at)
            .map(|(_, t)| t)
            .ok_or_else(|| Error::new(ErrorKind::Misuse, words::IMPORT_KEPT_LOST))
    }
}

/// The buffer a display lent for a frame on the GPU path.
pub enum Lent<'a, 'm> {
    /// A buffer in memory, which the CPU writes: the frame is drawn into
    /// the staging frame, and what the buffer lacks is read back into it.
    Memory(&'a mut Mapped<'m>),
    /// The display's own buffer as a dma-buf, which the frame is drawn
    /// straight into.
    DmaBuf(Straight<'a>),
}

/// A display's own buffer, lent as a dma-buf for one frame, and what the
/// frame draws over the terminal there.
pub struct Straight<'a> {
    pub buffer: &'a DmaBuf,
    /// The lease of the display's buffers when it lent this one.
    pub lease: u64,
    /// Its index among the display's buffers.
    pub index: usize,
    /// What vtium draws of its own over the frame, upright: the frame
    /// composes it on the GPU, since no CPU writes this buffer.
    pub overlays: &'a [Placed],
}

impl Display {
    /// Frees the pipeline, with its upright frame and glyph pools, the
    /// staging frame and the imports. An error freeing them is the
    /// driver's to report at the next check.
    fn free(mut self, gl: &mut PlatformGl) {
        let _ = self.pipeline.free(gl);
        if let Some(staging) = self.staging {
            let _ = gl.free_target(staging);
        }
        self.imports.free(gl);
    }

    /// Gives back the display's textures, frames and imports and keeps its
    /// programs. An error is the driver's to report at the next frame,
    /// which makes them again.
    fn release(&mut self, gl: &mut PlatformGl) {
        let _ = self.pipeline.release(gl);
        if let Some(staging) = self.staging.take() {
            let _ = gl.free_target(staging);
        }
        self.imports.free(gl);
    }
}

/// A head's GL context and its displays' pipelines, on its render thread.
pub struct HeadGpu {
    gl: PlatformGl,
    displays: BTreeMap<(PathBuf, DisplayId), Display>,
    /// A rectangle read back, RGBA8.
    read: Vec<u8>,
    /// One row as display pixels, `0x00RRGGBB`.
    pixels: Vec<u32>,
    /// Each display's last frames on the GPU path, its set-ups included.
    /// A hold on the CPU path clears them, since the CPU path draws the
    /// frames in between.
    frames: BTreeMap<(PathBuf, DisplayId), Window>,
    /// The display whose set-up failed for a reason the same size meets
    /// again, and that size: while it holds, the whole head draws on the
    /// CPU path (ADR-1303 D9). One display at most holds the head, since no
    /// other display is set up while it does.
    refused: Option<((PathBuf, DisplayId), Size)>,
    /// The head came back to the GPU path, as the refused display took a
    /// new size or left, and the loop has not been told.
    back: bool,
    /// The times the head came back to the GPU path in this run.
    trips: TripsBack,
    /// Why the GPU path ended, once a failure ended it.
    lost: Option<String>,
    /// The pipelines' notes for the log, which the loop has not taken,
    /// each with the display it is about.
    notes: Vec<Note>,
    /// The tick of the frame [`HeadGpu::draw`] draws next, which the
    /// frame's job gave, `None` for a frame off the frame clock.
    #[cfg(feature = "filters")]
    tick: Option<vtium_render::gpu::Tick>,
    /// The frame-rate floor's run to make after the frame [`HeadGpu::draw`]
    /// draws next, which the frame's job asked for.
    #[cfg(feature = "filters")]
    floor: Option<FloorRun>,
    /// What the last run found, for its display, until the render thread
    /// sends it back with the frame.
    #[cfg(feature = "filters")]
    judged: Option<((PathBuf, DisplayId), u64, Judged)>,
    /// The test watching the GPU path, which queues its faults and reads
    /// how many displays it keeps. Only tests set it, so the shipped build
    /// leaves it and each read of it out.
    ///
    /// References:
    /// - ADR-1515: code that only tests name stays out of the shipped build.
    #[cfg(any(test, feature = "test-hooks"))]
    test: Option<std::sync::Arc<TestGpu>>,
}

#[cfg(any(test, feature = "test-hooks"))]
impl Drop for HeadGpu {
    /// Waits while a test holds the drop, standing in for a driver that
    /// hangs as its context is destroyed.
    fn drop(&mut self) {
        if let Some(test) = &self.test {
            let _held = test.hold_drop.lock();
        }
    }
}

impl HeadGpu {
    /// The head's GL context from `source`, or what failed, for the log.
    pub fn new(source: &GpuSource) -> Result<HeadGpu, String> {
        #[cfg(any(test, feature = "test-hooks"))]
        let test = match source {
            GpuSource::Test(t) => Some(std::sync::Arc::clone(t)),
            _ => None,
        };
        #[cfg(any(test, feature = "test-hooks"))]
        wait_at_set_up(test.as_deref());
        let made = match source {
            GpuSource::RenderNode(node) => platform::Context::on_render_node(node),
            GpuSource::Software => platform::Context::software(),
            #[cfg(any(test, feature = "test-hooks"))]
            GpuSource::Test(_) => platform::Context::software(),
        };
        let context = made.map_err(|e| e.to_string())?;
        #[cfg(any(test, feature = "test-hooks"))]
        let largest_texture = test
            .as_ref()
            .and_then(|t| t.largest_texture.lock().ok().and_then(|side| *side))
            .unwrap_or(u32::MAX);
        #[cfg(not(any(test, feature = "test-hooks")))]
        let largest_texture = u32::MAX;
        Ok(HeadGpu {
            gl: PlatformGl::with_largest_texture(context, largest_texture),
            displays: BTreeMap::new(),
            read: Vec::new(),
            pixels: Vec::new(),
            frames: BTreeMap::new(),
            refused: None,
            back: false,
            trips: TripsBack::default(),
            lost: None,
            notes: Vec::new(),
            #[cfg(feature = "filters")]
            tick: None,
            #[cfg(feature = "filters")]
            floor: None,
            #[cfg(feature = "filters")]
            judged: None,
            #[cfg(any(test, feature = "test-hooks"))]
            test,
        })
    }

    /// The driver's name for the GPU, for the log.
    pub fn renderer(&self) -> &str {
        self.gl.context().renderer()
    }

    /// Why a failure ended the GPU path, once one did: the head draws on
    /// the CPU path until vtium restarts.
    pub fn lost(&self) -> Option<&str> {
        self.lost.as_deref()
    }

    /// The display `key` left the head: what the GPU path kept for it is
    /// freed, and a display that comes back with the same key starts anew.
    /// A head the display held on the CPU path draws on the GPU path
    /// again.
    pub fn forget(&mut self, key: &(PathBuf, DisplayId)) {
        if let Some(display) = self.displays.remove(key) {
            display.free(&mut self.gl);
        }
        self.frames.remove(key);
        self.let_go(key);
        self.count();
    }

    /// The head's VT was released: each display gives back its glyph and
    /// picture textures, its upright frame and its staging frame, and keeps
    /// its compiled programs and the context, so the head holds no textures
    /// while another session has the VT (ADR-1303 D9). The next frame of
    /// each display makes them again and draws whole.
    pub fn release(&mut self) {
        self.give_back();
        // The counts go out before the release does: a test that sees the
        // release then reads the counts it left, never the ones before it.
        self.count();
        #[cfg(any(test, feature = "test-hooks"))]
        if let Some(test) = &self.test {
            test.releases
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// Each display gives back its textures and frames and keeps its
    /// programs, as at a VT release, and the read back's memory goes too.
    fn give_back(&mut self) {
        for display in self.displays.values_mut() {
            display.release(&mut self.gl);
        }
        self.read = Vec::new();
        self.pixels = Vec::new();
        self.take_pipeline_notes();
    }

    /// Gives the next frame [`HeadGpu::draw`] draws the tick `tick`, its
    /// job's: `Some` while its display draws on the frame clock, and
    /// `None` for a frame off the clock.
    #[cfg(feature = "filters")]
    pub fn give_tick(&mut self, tick: Option<vtium_render::gpu::Tick>) {
        self.tick = tick;
    }

    /// Asks for the frame-rate floor's run `run` after the next frame
    /// [`HeadGpu::draw`] draws, its job's: `None` for a frame that asks
    /// for none.
    #[cfg(feature = "filters")]
    pub fn give_floor(&mut self, run: Option<FloorRun>) {
        self.floor = run;
    }

    /// What the frame-rate floor's run found for the display `key`, with
    /// the number of the run the loop asked for, once a frame of the
    /// display made the run.
    #[cfg(feature = "filters")]
    pub fn take_judged(&mut self, key: &(PathBuf, DisplayId)) -> Option<(u64, Judged)> {
        if self.judged.as_ref().is_some_and(|(k, _, _)| k == key) {
            return self.judged.take().map(|(_, n, judged)| (n, judged));
        }
        None
    }

    /// Makes the frame-rate floor's run `run` on the pipeline of the
    /// display `key`, which just drew a frame, and keeps what it found
    /// for [`HeadGpu::take_judged`]. The run reads the CPU's monotonic
    /// clock, or, on a test's GPU, a clock on which each frame takes the
    /// time the test gives, so no test reads the wall clock. An error is
    /// GL's, which fails the frame as any GL error does.
    ///
    /// References:
    /// - ADR-1304 D16: the run of 8 frames off-screen at the display's size, over the frame the head shows, timed between two `glFinish` calls.
    #[cfg(feature = "filters")]
    fn measure(&mut self, key: &(PathBuf, DisplayId), run: FloorRun) -> Result<(), Error> {
        let Some(display) = self.displays.get_mut(key) else {
            return Ok(());
        };
        #[cfg(any(test, feature = "test-hooks"))]
        if let Some(test) = &self.test {
            test.floor_runs
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let step = test.frame_time.lock().map(|t| *t).unwrap_or_default();
            let judged = measure::run(
                &mut self.gl,
                &mut Given {
                    at: Duration::ZERO,
                    step,
                },
                &mut display.pipeline,
                run.floor,
                run.refresh,
                run.ticks,
            )?;
            self.judged = Some((key.clone(), run.number, judged));
            return Ok(());
        }
        let judged = measure::run(
            &mut self.gl,
            &mut measure::Monotonic::new(),
            &mut display.pipeline,
            run.floor,
            run.refresh,
            run.ticks,
        )?;
        self.judged = Some((key.clone(), run.number, judged));
        Ok(())
    }

    /// The display `key` stopped drawing on the frame clock: its pipeline
    /// frees its history at once, and the frame after draws whole at time
    /// 0. An error freeing the history is the driver's to report at the
    /// next check, as any free's.
    ///
    /// References:
    /// - ADR-1305 D3: a display that stops drawing on the clock frees its history, and starts again with an empty one.
    #[cfg(feature = "filters")]
    pub fn stop_clock(&mut self, key: &(PathBuf, DisplayId)) {
        if let Some(display) = self.displays.get_mut(key) {
            let _ = display.pipeline.set_tick(&mut self.gl, None);
        }
        self.count();
    }

    /// Whether the display `key` draws on the frame clock while the head
    /// gives it ticks, as its pipeline says: its chain holds a filter that
    /// declares the time or its previous frame, or a shader in Ghostty's
    /// dialect whose linked program reads the time. A display the GPU path
    /// has not set up does not.
    ///
    /// References:
    /// - ADR-1304 D20, "what the linked program says the shader uses": the linked program, not a search of the code, puts a Ghostty shader's display on the clock.
    #[cfg(feature = "filters")]
    pub fn clocked(&self, key: &(PathBuf, DisplayId)) -> bool {
        self.displays.get(key).is_some_and(|d| d.pipeline.clocked())
    }

    /// The notes for the log since the last call: the pipelines' notes,
    /// such as glyph textures at their ceiling.
    pub fn take_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }

    fn take_pipeline_notes(&mut self) {
        for (key, display) in &mut self.displays {
            self.notes
                .extend(display.pipeline.take_notes().into_iter().map(|text| Note {
                    display: key.clone(),
                    text,
                    level: log::Level::Warn,
                    shader: None,
                    detail: Vec::new(),
                }));
        }
    }

    /// The GPU's limits, as the context reports them, or as a test sets
    /// its GPU's largest renderbuffer.
    fn limits(&self) -> Limits {
        let limits = self.gl.limits();
        #[cfg(any(test, feature = "test-hooks"))]
        let limits = Limits {
            renderbuffer: self
                .test
                .as_ref()
                .and_then(|t| t.widest.lock().ok().and_then(|w| *w))
                .unwrap_or(limits.renderbuffer),
            ..limits
        };
        limits
    }

    /// The display `key` no longer holds the head on the CPU path, if it
    /// did.
    fn let_go(&mut self, key: &(PathBuf, DisplayId)) {
        if self.refused.as_ref().is_some_and(|(k, _)| k == key) {
            self.refused = None;
            self.back = true;
        }
    }

    /// Whether the head came back to the GPU path since the last call, so
    /// the loop logs its displays' lines again (ADR-1303 D10). Each time it
    /// did is one of the head's trips back.
    pub fn take_back(&mut self) -> bool {
        let back = std::mem::take(&mut self.back);
        if back {
            self.trips.back();
        }
        back
    }

    /// Draws `frame` for the display `key` through its pipeline into
    /// `target`, the display's buffer `age` frames old, and says how that
    /// went: straight into the buffer where the display lent it as a
    /// dma-buf, and else into the staging frame, with what the buffer
    /// lacks read back into it. `None` is a frame the GPU path does not
    /// draw: a 1-bit display's, whose depth present does not reduce yet
    /// (ADR-1303 D6), any frame while a display of the head is at a size
    /// the GPU path could not set up (D9), and any frame once the GPU path
    /// ended. A display refused at one size is set up again at its next.
    /// A frame that fails may leave part of it in the buffer, when its read
    /// back fails partway or the GPU drew part of it. A lost context, an
    /// out-of-memory error, GL errors in as many of the display's frames as
    /// its `Window` allows, or a refusal once the head has taken its trips
    /// back ends the GPU path. A dma-buf the context cannot import is
    /// neither: the frame says so, and draws nothing.
    #[expect(
        clippy::too_many_arguments,
        reason = "the display, its renderer and frame, its buffer and age, and the frame's state"
    )]
    pub fn draw(
        &mut self,
        key: &(PathBuf, DisplayId),
        (renderer, spatial): (&mut Renderer<DisplayFace>, &std::sync::Arc<Spatial>),
        frame: &Frame<'_>,
        (target, size): (Lent<'_, '_>, (u32, u32)),
        orientation: Orientation,
        age: u32,
        state: &DrawState,
    ) -> Option<OnGpuFrame> {
        let size = Size::new(size.0, size.1);
        #[cfg(feature = "filters")]
        let tick = self.tick.take();
        #[cfg(feature = "filters")]
        let floor = self.floor.take();
        if renderer.depth() == Depth::One || self.lost.is_some() {
            return None;
        }
        if self
            .refused
            .as_ref()
            .is_some_and(|(k, at)| k == key && *at != size)
        {
            self.let_go(key);
        }
        if self.refused.is_some() {
            return None;
        }
        let staging = matches!(target, Lent::Memory(_));
        if let Err(e) = self.set_up(key, size, orientation, spatial, staging) {
            let said = match e.kind {
                ErrorKind::Gl | ErrorKind::OutOfMemory | ErrorKind::ContextLost => {
                    Some(self.failed(key, &e))
                }
                // the same size meets these again
                ErrorKind::Limit | ErrorKind::Compile | ErrorKind::Misuse | ErrorKind::Handle => {
                    self.hold(key, size, &e)
                }
                // set_up imports no buffer, so it never meets this
                ErrorKind::Import => self.hold(key, size, &e),
            };
            self.count();
            return said;
        }
        // The tick before the frame: a clock frame draws whole at its
        // time, and one off the clock frees the history and reads time 0.
        #[cfg(feature = "filters")]
        if let Some(display) = self.displays.get_mut(key)
            && let Err(e) = display.pipeline.set_tick(&mut self.gl, tick)
        {
            let said = self.failed(key, &e);
            self.count();
            return Some(said);
        }
        #[cfg(any(test, feature = "test-hooks"))]
        let lose_at_read = self.raise_a_queued_fault(key);
        #[cfg(not(any(test, feature = "test-hooks")))]
        let lose_at_read = false;
        let drawn = match target {
            Lent::Memory(target) => {
                self.draw_through(key, renderer, frame, target, age, state, lose_at_read)
            }
            Lent::DmaBuf(lent) => self.draw_straight(key, renderer, frame, &lent, age, state),
        };
        self.take_pipeline_notes();
        self.count();
        match drawn {
            // ADR-1303 D9: a buffer the context cannot import is no failed
            // frame; the display takes buffers in memory instead
            Err(e) if e.kind == ErrorKind::Import => Some(OnGpuFrame::Unimported(e.to_string())),
            Ok((damage, stats)) => {
                // The floor's run after the frame, over what the frame
                // composed: its frames draw into a buffer no display
                // shows.
                #[cfg(feature = "filters")]
                if let Some(run) = floor
                    && let Err(e) = self.measure(key, run)
                {
                    let said = self.failed(key, &e);
                    self.count();
                    return Some(said);
                }
                self.frames.entry(key.clone()).or_default().frame(false);
                #[cfg(any(test, feature = "test-hooks"))]
                self.tell_drawn();
                Some(OnGpuFrame::Drawn(damage, stats))
            }
            Err(e) => Some(self.failed(key, &e)),
        }
    }

    /// The display `key` cannot be set up at `size`, for `e`: it holds the
    /// whole head on the CPU path while it keeps that size, and the frame
    /// says so. The CPU path draws the frames in between, so the hold
    /// clears every display's window of frames, and every display gives
    /// back its textures and frames and keeps its programs, so the head
    /// holds no textures while the CPU path draws (ADR-1303 D9). Once the
    /// head has taken its trips back, the hold instead ends the GPU path,
    /// and the frame says nothing: the loop logs only why the path ended.
    fn hold(&mut self, key: &(PathBuf, DisplayId), size: Size, e: &Error) -> Option<OnGpuFrame> {
        self.back = false;
        self.frames.clear();
        match self.trips.held() {
            Hold::WhileItsSizeLasts => {
                self.refused = Some((key.clone(), size));
                self.give_back();
                Some(OnGpuFrame::Refused(e.to_string()))
            }
            Hold::UntilRestart => {
                self.lost = Some(words::display_refused_again_after(TRIPS_BACK, e));
                None
            }
        }
    }

    /// A frame of the display `key`, or its set-up, failed with `e`: a lost
    /// context, an out-of-memory error, or a GL error that breaks a rule of
    /// the display's window of frames ends the GPU path.
    fn failed(&mut self, key: &(PathBuf, DisplayId), e: &Error) -> OnGpuFrame {
        let end = self.frames.entry(key.clone()).or_default().frame(true);
        if matches!(e.kind, ErrorKind::OutOfMemory | ErrorKind::ContextLost) {
            self.lost = Some(e.to_string());
        } else if let Some(end) = end {
            self.lost = Some(words::the_last(end, e));
        }
        if self.lost.is_some() {
            // a head that leaves the GPU path does not come back to it
            self.back = false;
        }
        OnGpuFrame::Failed(e.to_string())
    }

    /// Tells a test watching how many displays the GPU path keeps frames
    /// for.
    fn count(&self) {
        #[cfg(any(test, feature = "test-hooks"))]
        if let Some(test) = &self.test {
            test.kept
                .store(self.displays.len(), std::sync::atomic::Ordering::SeqCst);
            if let Ok(mut live) = test.live.lock() {
                *live = self.gl.ledger().live();
            }
        }
    }

    /// Makes the context fail the frame's next call with the fault a test
    /// queued first, if any. Gives whether that fault is a lost context at
    /// the frame's read back, which this frame alone meets.
    #[cfg(any(test, feature = "test-hooks"))]
    fn raise_a_queued_fault(&mut self, key: &(PathBuf, DisplayId)) -> bool {
        let Some(fault) = self
            .test
            .as_ref()
            .filter(|t| {
                t.faulty_display
                    .lock()
                    .is_ok_and(|d| d.is_none_or(|id| id == key.1))
            })
            .and_then(|t| t.faults.lock().ok().and_then(|mut q| q.pop_front()))
        else {
            return false;
        };
        self.gl.raise(match fault {
            Fault::Gl => platform::ErrorKind::Gl(0x0502),
            Fault::OutOfMemory => platform::ErrorKind::OutOfMemory,
            Fault::ContextLost => platform::ErrorKind::ContextLost,
            Fault::LostAtRead => return true,
        });
        false
    }

    /// Makes the display `key`'s set-up meet the failure a test queued
    /// first, if any: a display past the test GPU's limits is refused here,
    /// and any other failure fails the set-up's first call to GL.
    #[cfg(any(test, feature = "test-hooks"))]
    fn raise_a_set_up_fault(&mut self, key: &(PathBuf, DisplayId)) -> Result<(), Error> {
        let Some(test) = &self.test else {
            return Ok(());
        };
        let fault = if test.refuse_set_up.lock().is_ok_and(|r| r.contains(&key.1)) {
            Some(SetUpFault::Limit)
        } else {
            test.set_up_faults
                .lock()
                .ok()
                .and_then(|mut q| q.pop_front())
        };
        let gl = &mut self.gl;
        match fault {
            None => {}
            Some(SetUpFault::Limit) => {
                return Err(Error::new(ErrorKind::Limit, words::TESTS_GPU_TOO_SMALL));
            }
            // the set-up's first call to GL fails with it
            Some(SetUpFault::Compile) => gl.raise(platform::ErrorKind::Compile),
            Some(SetUpFault::Gl) => gl.raise(platform::ErrorKind::Gl(0x0502)),
            Some(SetUpFault::OutOfMemory) => gl.raise(platform::ErrorKind::OutOfMemory),
            Some(SetUpFault::ContextLost) => gl.raise(platform::ErrorKind::ContextLost),
        }
        Ok(())
    }

    /// Tells a test watching the GPU path that it drew a frame into a
    /// display's buffer.
    #[cfg(any(test, feature = "test-hooks"))]
    fn tell_drawn(&self) {
        if let Some(test) = &self.test {
            test.drawn.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// Tells a test watching the GPU path that it tried to set up the
    /// display `key`.
    #[cfg(any(test, feature = "test-hooks"))]
    fn tell_set_up(&self, key: &(PathBuf, DisplayId)) {
        if let Some(test) = &self.test
            && let Ok(mut tries) = test.set_ups.lock()
        {
            tries.push(key.clone());
        }
    }

    /// Makes the display `key`'s pipeline at `size` and `orientation` with
    /// the chain of spatial filters `spatial`, and its staging frame where
    /// `staging` says the display lends its buffers in memory, unless it
    /// has them at that size with that chain; a display whose size or chain
    /// changed gives up its old ones first, and a display that gave its
    /// frames back makes its staging frame again. A display that lends its
    /// own buffers frees its staging frame, and one that lends memory
    /// frees its imports. A new chain changes the reach, so the upright
    /// frame is made anew, present is compiled again and the next frame is
    /// drawn whole. A display whose buffer passes the GPU's largest
    /// renderbuffer or viewport is refused before anything is made
    /// (ADR-1303 D9): the check is of the display's own buffer, which an
    /// import draws into, and the staging frame is a buffer in GL's memory
    /// of the same size, held to the same limits. So the GPU's largest
    /// texture refuses no display: the pipeline holds the upright frame in
    /// tiles.
    fn set_up(
        &mut self,
        key: &(PathBuf, DisplayId),
        size: Size,
        orientation: Orientation,
        spatial: &std::sync::Arc<Spatial>,
        staging: bool,
    ) -> Result<(), Error> {
        match self.displays.get_mut(key) {
            Some(d)
                if d.pipeline.size() == size
                    && (std::sync::Arc::ptr_eq(&d.spatial, spatial) || d.spatial == *spatial) =>
            {
                // the same chain in another Arc: compare by address next time
                d.spatial = std::sync::Arc::clone(spatial);
                if staging {
                    d.imports.free(&mut self.gl);
                    if d.staging.is_none() {
                        d.staging = Some(self.gl.create_buffer(size)?);
                    }
                } else if let Some(t) = d.staging.take() {
                    let _ = self.gl.free_target(t);
                }
                return Ok(());
            }
            Some(_) => {
                // a display whose size or chain changed: its frame goes, and
                // the next is made at the new size with the new chain
                if let Some(old) = self.displays.remove(key) {
                    old.free(&mut self.gl);
                }
            }
            None => {}
        }
        let limits = self.limits();
        #[cfg(any(test, feature = "test-hooks"))]
        self.tell_set_up(key);
        if !limits.fits_buffer(size) {
            return Err(Error::new(
                ErrorKind::Limit,
                words::x_buffer_passes_gpus(
                    size.width,
                    size.height,
                    limits.renderbuffer,
                    limits.viewport.width,
                    limits.viewport.height,
                ),
            ));
        }
        #[cfg(any(test, feature = "test-hooks"))]
        self.raise_a_set_up_fault(key)?;
        let gl = &mut self.gl;
        // the whole translation report, the compiler's warnings with it,
        // goes to the debug log, so it is asked for only when vtium logs
        // at debug: its compile of each Ghostty shader costs the time the
        // driver's cache saves
        #[cfg(feature = "filters")]
        let whole_report = log::log_enabled!(log::Level::Debug);
        #[cfg(feature = "filters")]
        let (pipeline, lines) =
            super::ghostty::pipeline(gl, size, orientation, spatial, whole_report)?;
        #[cfg(not(feature = "filters"))]
        let pipeline = {
            let config = Config {
                spatial: Spatial::clone(spatial),
                ..Config::default()
            };
            Pipeline::turned(gl, size, orientation, config)?
        };
        let staging = match staging.then(|| gl.create_buffer(size)).transpose() {
            Ok(t) => t,
            Err(err) => {
                let _ = pipeline.free(gl);
                return Err(err);
            }
        };
        #[cfg(feature = "filters")]
        self.notes.extend(lines.into_iter().map(|line| Note {
            display: key.clone(),
            text: line.text,
            level: line.level,
            shader: Some(line.shader),
            detail: line.report,
        }));
        self.displays.insert(
            key.clone(),
            Display {
                pipeline,
                spatial: std::sync::Arc::clone(spatial),
                staging,
                imports: Imports::default(),
            },
        );
        Ok(())
    }

    /// Draws the frame through the display's pipeline and reads it back;
    /// `lose_at_read` is a test's lost context at the read back.
    #[expect(clippy::too_many_arguments, reason = "as draw's, and the test's fault")]
    fn draw_through(
        &mut self,
        key: &(PathBuf, DisplayId),
        renderer: &mut Renderer<DisplayFace>,
        frame: &Frame<'_>,
        target: &mut Mapped<'_>,
        age: u32,
        state: &DrawState,
        lose_at_read: bool,
    ) -> Result<(Vec<Rect>, Stats), Error> {
        let gl = &mut self.gl;
        let Some((pipeline, Some(staging))) = self
            .displays
            .get_mut(key)
            .map(|d| (&mut d.pipeline, d.staging.as_ref()))
        else {
            return Err(Error::new(
                ErrorKind::Misuse,
                words::DISPLAY_DRAWN_BEFORE_SET,
            ));
        };
        // A pipeline is made at the display's orientation, and draw_gpu
        // turns it to the renderer's as each frame starts, which is the
        // view's: the view takes both from one configuration.
        // The staging frame holds every frame drawn, so it lacks only what
        // this frame composes; present still gives what a buffer `age`
        // frames old lacks, which is what the read copies.
        let drawn = renderer.draw_gpu(gl, pipeline, frame, staging, age, state, &[])?;
        let stats = drawn.stats;
        let damage = drawn.damage.to_vec();
        if lose_at_read {
            gl.raise(platform::ErrorKind::ContextLost);
        }
        for r in &damage {
            read_into(gl, staging, *r, (&mut self.read, &mut self.pixels), target)?;
        }
        #[cfg(any(test, feature = "test-hooks"))]
        if let Some(test) = &self.test {
            test.reads
                .fetch_add(damage.len(), std::sync::atomic::Ordering::SeqCst);
        }
        Ok((damage, stats))
    }

    /// Draws the frame through the display's pipeline straight into the
    /// display's own buffer, which `lent` names, imported once for each
    /// buffer of the display's lease, and presented at its age. The
    /// pipeline waits on the frame's fence before it gives back the
    /// damage, so the buffer holds the frame once the token goes back.
    fn draw_straight(
        &mut self,
        key: &(PathBuf, DisplayId),
        renderer: &mut Renderer<DisplayFace>,
        frame: &Frame<'_>,
        lent: &Straight<'_>,
        age: u32,
        state: &DrawState,
    ) -> Result<(Vec<Rect>, Stats), Error> {
        let gl = &mut self.gl;
        #[cfg(any(test, feature = "test-hooks"))]
        let test = self.test.as_deref();
        let Some(Display {
            pipeline, imports, ..
        }) = self.displays.get_mut(key)
        else {
            return Err(Error::new(
                ErrorKind::Misuse,
                words::DISPLAY_DRAWN_BEFORE_SET,
            ));
        };
        let target = imports.target(gl, lent, |gl, buffer| {
            import(
                gl,
                #[cfg(any(test, feature = "test-hooks"))]
                test,
                buffer,
            )
        })?;
        let drawn = renderer.draw_gpu(gl, pipeline, frame, target, age, state, lent.overlays)?;
        let stats = drawn.stats;
        let damage = drawn.damage.to_vec();
        #[cfg(any(test, feature = "test-hooks"))]
        if let Some(test) = test {
            show_the_test(gl, test, target)?;
        }
        Ok((damage, stats))
    }
}

/// Imports `buffer`, a display's own buffer, as a target the context draws
/// into. A test's GPU stands a buffer in GL's memory of the dma-buf's size
/// in for it, through the same checks of its size, since llvmpipe imports
/// no display's buffer: the stand-in fails as a real import fails when the
/// test asks.
fn import(
    gl: &mut PlatformGl,
    #[cfg(any(test, feature = "test-hooks"))] test: Option<&TestGpu>,
    buffer: &DmaBuf,
) -> Result<DrawTarget, Error> {
    #[cfg(any(test, feature = "test-hooks"))]
    if let Some(test) = test {
        if test.refuse_import.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(Error::new(
                ErrorKind::Import,
                "the test's GPU cannot import the display's buffer",
            ));
        }
        let (width, height) = buffer.size();
        let made = gl.create_buffer(Size::new(width, height))?;
        test.imports
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        return Ok(made);
    }
    gl.import_buffer(buffer)
}

/// Reads the whole of `target`, a test's stand-in for a display's own
/// buffer, into what the test sees the display show.
#[cfg(any(test, feature = "test-hooks"))]
fn show_the_test(gl: &mut PlatformGl, test: &TestGpu, target: &DrawTarget) -> Result<(), Error> {
    let size = target.size();
    let mut out = vec![
        0u8;
        usize::try_from(size.rect().area())
            .unwrap_or(0)
            .saturating_mul(4)
    ];
    gl.read(target, size.rect(), &mut out)?;
    if let Ok(mut shown) = test.straight.lock() {
        *shown = out;
    }
    Ok(())
}

/// Waits while a test holds the set-up's gate, standing in for a driver
/// that hangs making the context. The first set-up takes the gate, so a
/// later head's set-up does not wait.
#[cfg(any(test, feature = "test-hooks"))]
fn wait_at_set_up(test: Option<&TestGpu>) {
    let gate = test.and_then(|t| t.set_up_gate.lock().ok().and_then(|mut g| g.take()));
    if let Some(gate) = &gate {
        let _held = gate.lock();
    }
}

/// Reads `r` of `staging` back, in one read, and writes it into `target`
/// a row at a time, as display pixels.
fn read_into(
    gl: &mut PlatformGl,
    staging: &DrawTarget,
    r: Rect,
    (read, pixels): (&mut Vec<u8>, &mut Vec<u32>),
    target: &mut Mapped<'_>,
) -> Result<(), Error> {
    let width = usize::try_from(r.width).unwrap_or(0);
    let height = usize::try_from(r.height).unwrap_or(0);
    read.resize(width.saturating_mul(height).saturating_mul(4), 0);
    gl.read(staging, r, read)?;
    for (y, line) in (r.y..).zip(read.chunks_exact(width.saturating_mul(4).max(1))) {
        pixels.clear();
        pixels.extend(
            line.as_chunks::<4>()
                .0
                .iter()
                .map(|&[red, green, blue, _]| {
                    u32::from(red) << 16 | u32::from(green) << 8 | u32::from(blue)
                }),
        );
        target.write(r.x, y, pixels);
    }
    Ok(())
}
