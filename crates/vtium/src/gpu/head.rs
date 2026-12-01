//! A head's GPU path on its render thread (ADR-1303 D9, D11 part 6).
//!
//! A head whose `hwaccel` is on makes one GL context on its render thread,
//! on the render node of the card that drives its first display, and keeps
//! a [`Pipeline`] for each of its displays. Each frame is drawn through the
//! pipeline into a frame of the display's size kept in GL, the staging
//! frame, and the part of it the display's buffer lacks at its age is read
//! back into that buffer, which the display lent in memory, as the CPU
//! path's buffer is. That read is the staging copy ADR-1401 D2 names for a
//! display whose buffer the context does not import; every display takes
//! it until the displays lend their buffers as dma-bufs. The staging frame
//! is a renderbuffer, which the GPU's largest renderbuffer bounds as it
//! bounds a display's own buffer, so a display wider or taller than the
//! GPU's largest texture draws on the GPU path, its upright frame in tiles
//! (ADR-1303 D3).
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
//! GL, its glyph and picture textures, its upright frame and its staging
//! frame, and keeps the context and the compiled programs, so a console in
//! the background or on the CPU path holds no textures. The next frame on
//! the GPU path makes them again and draws whole.

use std::collections::BTreeMap;
use std::path::PathBuf;

use vtium_platform::display::DisplayId;
use vtium_platform::gpu as platform;
use vtium_render::gpu::{
    Config, DrawTarget, Error, ErrorKind, Gl, Limits, Pipeline, Size, Spatial,
};
use vtium_render::{Depth, DrawState, Mapped, Orientation, Rect, Renderer, Stats, Target};
use vtium_term::Frame;

use super::PlatformGl;
use super::flap::{Hold, TRIPS_BACK, TripsBack, Window};
use crate::font::DisplayFace;
use crate::head::view::OnGpuFrame;
#[cfg(any(test, feature = "test-hooks"))]
use crate::painter::{Fault, SetUpFault, TestGpu};
use crate::painter::{GpuSource, Note};

/// One display's frames on the GPU path: its pipeline, and the frame in GL
/// that each frame is presented into and read back from.
struct Display {
    pipeline: Pipeline,
    /// The chain of spatial filters the pipeline was set up with. The
    /// pipeline drops it when the driver refuses it, and keeps no copy, so
    /// the display remembers what it asked for: a refused chain is not set
    /// up again until the head's vtlook changes it.
    spatial: std::sync::Arc<Spatial>,
    /// The buffer in GL's memory that each frame is presented into and
    /// read back from, made at the display's set-up and again at the first
    /// frame after a release.
    staging: Option<DrawTarget>,
}

impl Display {
    /// Frees the pipeline, with its upright frame and glyph pools, and the
    /// staging frame. An error freeing them is the driver's to report at
    /// the next check.
    fn free(self, gl: &mut PlatformGl) {
        let _ = self.pipeline.free(gl);
        if let Some(staging) = self.staging {
            let _ = gl.free_target(staging);
        }
    }

    /// Gives back the display's textures and frames and keeps its
    /// programs. An error is the driver's to report at the next frame,
    /// which makes them again.
    fn release(&mut self, gl: &mut PlatformGl) {
        let _ = self.pipeline.release(gl);
        if let Some(staging) = self.staging.take() {
            let _ = gl.free_target(staging);
        }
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

    /// Draws `frame` for the display `key` through its pipeline, and reads
    /// what `target`, the display's buffer `age` frames old, lacks back into
    /// it, and says how that went. `None` is a frame the GPU path does not
    /// draw: a 1-bit display's, whose depth present does not reduce yet
    /// (ADR-1303 D6), any frame while a display of the head is at a size
    /// the GPU path could not set up (D9), and any frame once the GPU path
    /// ended. A display refused at one size is set up again at its next.
    /// A frame that fails may leave part of it in the buffer, when its read
    /// back fails partway. A lost context, an out-of-memory error, GL
    /// errors in as many of the display's frames as its `Window` allows,
    /// or a refusal once the head has taken its trips back ends the GPU
    /// path.
    #[expect(
        clippy::too_many_arguments,
        reason = "the display, its renderer and frame, its buffer and age, and the frame's state"
    )]
    pub fn draw(
        &mut self,
        key: &(PathBuf, DisplayId),
        (renderer, spatial): (&mut Renderer<DisplayFace>, &std::sync::Arc<Spatial>),
        frame: &Frame<'_>,
        (target, size): (&mut Mapped<'_>, (u32, u32)),
        orientation: Orientation,
        age: u32,
        state: &DrawState,
    ) -> Option<OnGpuFrame> {
        let size = Size::new(size.0, size.1);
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
        if let Err(e) = self.set_up(key, size, orientation, spatial) {
            let said = match e.kind {
                ErrorKind::Gl | ErrorKind::OutOfMemory | ErrorKind::ContextLost => {
                    Some(self.failed(key, &e))
                }
                // the same size meets these again
                ErrorKind::Limit | ErrorKind::Compile | ErrorKind::Misuse | ErrorKind::Handle => {
                    self.hold(key, size, &e)
                }
                // set_up imports no buffer, so it never meets this; D9 sends
                // a buffer the context cannot import to the staging copy,
                // which every display takes already
                ErrorKind::Import => self.hold(key, size, &e),
            };
            self.count();
            return said;
        }
        #[cfg(any(test, feature = "test-hooks"))]
        let lose_at_read = self.raise_a_queued_fault(key);
        #[cfg(not(any(test, feature = "test-hooks")))]
        let lose_at_read = false;
        let drawn = self.draw_through(key, renderer, frame, target, age, state, lose_at_read);
        self.take_pipeline_notes();
        self.count();
        match drawn {
            Ok((damage, stats)) => {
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
                self.lost = Some(format!(
                    "a display refused it again after {TRIPS_BACK} trips back to it in this run, the last {e}"
                ));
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
            self.lost = Some(format!("{end}, the last {e}"));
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
                return Err(Error::new(
                    ErrorKind::Limit,
                    "the test's GPU is too small for the display",
                ));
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

    /// Makes the display `key`'s pipeline and staging frame at `size` and
    /// `orientation` with the chain of spatial filters `spatial`, unless it
    /// has them at that size with that chain; a display whose size or chain
    /// changed gives up its old ones first, and a display that gave its
    /// frames back makes its staging frame again. A new chain changes the
    /// reach, so the upright frame is made anew, present is compiled again
    /// and the next frame is drawn whole. A display whose buffer
    /// passes the GPU's largest renderbuffer or viewport is refused before
    /// anything is made (ADR-1303 D9). The staging frame is a buffer in GL's
    /// memory, held to the same limits, so the GPU's largest texture refuses
    /// no display: the pipeline holds the upright frame in tiles.
    fn set_up(
        &mut self,
        key: &(PathBuf, DisplayId),
        size: Size,
        orientation: Orientation,
        spatial: &std::sync::Arc<Spatial>,
    ) -> Result<(), Error> {
        match self.displays.get_mut(key) {
            Some(d)
                if d.pipeline.size() == size
                    && (std::sync::Arc::ptr_eq(&d.spatial, spatial) || d.spatial == *spatial) =>
            {
                // the same chain in another Arc: compare by address next time
                d.spatial = std::sync::Arc::clone(spatial);
                if d.staging.is_none() {
                    d.staging = Some(self.gl.create_buffer(size)?);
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
                format!(
                    "its {}x{} buffer passes the GPU's largest renderbuffer, {}, or its largest viewport, {}x{}",
                    size.width,
                    size.height,
                    limits.renderbuffer,
                    limits.viewport.width,
                    limits.viewport.height
                ),
            ));
        }
        #[cfg(any(test, feature = "test-hooks"))]
        self.raise_a_set_up_fault(key)?;
        let gl = &mut self.gl;
        let config = Config {
            spatial: Spatial::clone(spatial),
            ..Config::default()
        };
        let pipeline = Pipeline::turned(gl, size, orientation, config)?;
        let staging = match gl.create_buffer(size) {
            Ok(t) => t,
            Err(err) => {
                let _ = pipeline.free(gl);
                return Err(err);
            }
        };
        self.displays.insert(
            key.clone(),
            Display {
                pipeline,
                spatial: std::sync::Arc::clone(spatial),
                staging: Some(staging),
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
                "a display drawn before its set-up",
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
        Ok((damage, stats))
    }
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
