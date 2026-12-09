//! One display drawing a session's terminal: the view, which takes each
//! frame with the buffer token its display lends, the job a head's render
//! thread composes into that buffer, and the swap that presents it.
//!
//! A view's frame is drawn in three steps: the loop takes it, with the
//! buffer token the display lends ([`View::prepare`]); the head's render
//! thread composes it straight into that buffer, writing only
//! ([`Job::compose`]); and the loop gives the token back to the display,
//! which presents the buffer with the frame's damage ([`View::present`]).
//! The display's device, its buffers and its flips stay with the loop, and no view keeps a copy of its display's frame.
//!
//! The view is on the drawing side of the seam between the terminal and
//! the drawing. It draws from the [`Present`] the console's session gives
//! each pass: the screen as a [`Snapshot`], whether a synchronized update
//! holds it back, the keys sent and answered, and the pointer's shape. It
//! gives back what it presented: the echo of each key, and when it drew.
//!
//! References:
//! - ADR-1401 D2: the three steps of a frame, and when a display draws.
//! - ADR-1400 D4, "One process for each session": what crosses the seam.

use std::path::PathBuf;
#[cfg(feature = "scroll-pan")]
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use vtium_font::{Font, Missing, SpritePolicy};
use vtium_platform::display::{DisplayId, Rect as DisplayRect, SwapError, Swapped, Token};
use vtium_render::{
    Config as RenderConfig, Depth, DrawState, Mapped, Orientation, Rect as RenderRect, RenderTimer,
    Renderer, Stats,
};
use vtium_term::Age;

use crate::font::DisplayFace;
use crate::head::DrawHook;
use crate::pointer_file::Store as PointerFile;
use crate::sync::{Draw, Wait};
use crate::term::{Clock, Present, Snapshot};
use crate::video::Video;

/// What a view reads and tells of a pass of drawing: a session's
/// [`Present`], or in a build with `session-processes` the pass over the
/// screen a session process sent. Each method does what [`Present`]'s of
/// the same name does.
pub trait Presenting {
    fn held(&self) -> bool;
    fn keys(&self) -> u64;
    fn pointer(&self) -> vtium_term::PointerShape;
    #[cfg(feature = "scroll-pan")]
    fn grid(&self) -> (usize, usize);
    #[cfg(feature = "scroll-pan")]
    fn ask_rows_above(&mut self, ask: &Rc<std::cell::Cell<usize>>);
    fn draw_after_output(
        &self,
        holding: bool,
        wait: &mut Wait,
        after_key: bool,
        now: Instant,
        refresh: Option<Duration>,
    ) -> Option<Draw>;
    fn frame(&mut self) -> (Arc<Snapshot>, Age);
    fn answered(&self) -> u64;
    fn first_key_after(&self, seen: u64) -> Option<Instant>;
    fn clock(&self) -> Clock;
    fn echoed(&mut self, key: Option<Instant>, clock: &dyn Fn() -> Instant);
    fn drawn(&mut self, wait: &mut Wait, start: Instant, end: Instant, presented: bool);
}

/// Implements [`Presenting`] for `$pass` through its own methods.
macro_rules! presenting {
    ($pass:ty) => {
        impl Presenting for $pass {
            fn held(&self) -> bool {
                <$pass>::held(self)
            }
            fn keys(&self) -> u64 {
                <$pass>::keys(self)
            }
            fn pointer(&self) -> vtium_term::PointerShape {
                <$pass>::pointer(self)
            }
            #[cfg(feature = "scroll-pan")]
            fn grid(&self) -> (usize, usize) {
                <$pass>::grid(self)
            }
            #[cfg(feature = "scroll-pan")]
            fn ask_rows_above(&mut self, ask: &Rc<std::cell::Cell<usize>>) {
                <$pass>::ask_rows_above(self, ask);
            }
            fn draw_after_output(
                &self,
                holding: bool,
                wait: &mut Wait,
                after_key: bool,
                now: Instant,
                refresh: Option<Duration>,
            ) -> Option<Draw> {
                <$pass>::draw_after_output(self, holding, wait, after_key, now, refresh)
            }
            fn frame(&mut self) -> (Arc<Snapshot>, Age) {
                <$pass>::frame(self)
            }
            fn answered(&self) -> u64 {
                <$pass>::answered(self)
            }
            fn first_key_after(&self, seen: u64) -> Option<Instant> {
                <$pass>::first_key_after(self, seen)
            }
            fn clock(&self) -> Clock {
                <$pass>::clock(self)
            }
            fn echoed(&mut self, key: Option<Instant>, clock: &dyn Fn() -> Instant) {
                <$pass>::echoed(self, key, clock);
            }
            fn drawn(&mut self, wait: &mut Wait, start: Instant, end: Instant, presented: bool) {
                <$pass>::drawn(self, wait, start, end, presented);
            }
        }
    };
}

presenting!(Present<'_>);
#[cfg(feature = "session-processes")]
presenting!(crate::head::console::Pass<'_>);

mod overlay;
mod scroll;
#[cfg(feature = "smooth-scroll")]
mod slide;

pub use overlay::{Overlay, OverlayColors, box_lines};
pub use scroll::ScrollDraw;
#[cfg(feature = "smooth-scroll")]
pub use slide::{SlideInput, ViewMoves};

use scroll::Way;
#[cfg(feature = "scroll-pan")]
use scroll::tall_for;

/// What a display's frames are drawn with: its renderer, which keeps the
/// history of each cell, so it knows what a buffer of any age lacks. The
/// view holds it between frames, and the head's render thread while it
/// composes one.
pub struct Drawing {
    pub renderer: Renderer<DisplayFace>,
    /// The way the renderer drew its last frame: a frame drawn another way
    /// first makes the renderer forget what it drew, since each way keeps
    /// its own record of what each buffer holds.
    way: Option<Way>,
    /// The chain of spatial filters the display's pipeline on the GPU path
    /// draws with, at the display's size; `Spatial::None` for none.
    #[cfg(feature = "gpu")]
    spatial: Arc<vtium_render::gpu::Spatial>,
}

/// The renderer's rectangle of the display's rectangle `r`.
fn render_rect(r: &DisplayRect) -> RenderRect {
    RenderRect {
        x: r.x,
        y: r.y,
        width: r.width,
        height: r.height,
    }
}

/// The display's rectangle of the renderer's rectangle `r`.
#[cfg(any(feature = "scroll-pan", feature = "gpu"))]
fn display_rect(r: &RenderRect) -> DisplayRect {
    DisplayRect {
        x: r.x,
        y: r.y,
        width: r.width,
        height: r.height,
    }
}

/// A frame for a head's render thread to compose: a display's drawing,
/// the token of the display's buffer it is drawn into, the screen and what
/// the frame shows beyond it.
pub struct Job {
    pub key: (PathBuf, DisplayId),
    generation: u64,
    drawing: Box<Drawing>,
    token: Token,
    snapshot: Arc<Snapshot>,
    since: Age,
    state: DrawState,
    hook: Option<DrawHook>,
    overlay: Overlay,
    orientation: Orientation,
    /// The areas the overlay last covered, where it changed since: the
    /// renderer draws them again in every buffer.
    gone: Vec<DisplayRect>,
    /// The display lost its picture: the frame is drawn whole, whatever
    /// the buffer's age.
    whole: bool,
    /// When the oldest key whose echo this frame carries was sent.
    echo: Option<Instant>,
    /// How the frame draws a scroll.
    scroll: ScrollDraw,
    /// The tick the frame's shaders read while the display draws on the
    /// frame clock, `None` while it does not.
    #[cfg(all(feature = "gpu", feature = "filters"))]
    tick: Option<vtium_render::gpu::Tick>,
    /// The frame-rate floor's run the GPU path makes after the frame, as
    /// the view asks for it until an answer comes back.
    #[cfg(all(feature = "gpu", feature = "filters"))]
    floor: Option<crate::gpu::head::FloorRun>,
    /// The slide's lag the frame shows, in the display's pixels along the
    /// rows, while the display slides; `None` while it does not
    /// ([`View::slide_frame`]). The GPU path's row slot draws it, and on the
    /// CPU path the pan and the copy move their window by it.
    #[cfg(feature = "smooth-scroll")]
    slide: Option<i64>,
    /// The view's slide and what its last frame saw, from before this
    /// frame took its step, which a frame the render thread refuses puts
    /// back, so that the next frame counts the same rows once.
    #[cfg(feature = "smooth-scroll")]
    slid_from: Option<(Option<crate::slide::Slide>, Option<slide::Seen>)>,
}

impl Job {
    /// Gives the frame `tick`, the tick the head's frame clock gave it,
    /// for its shaders to read: the display draws on the clock.
    ///
    /// References:
    /// - ADR-1305 D5: the loop puts the tick in the job beside the screen's snapshot.
    #[cfg(all(feature = "gpu", feature = "filters"))]
    pub fn set_tick(&mut self, tick: vtium_render::gpu::Tick) {
        self.tick = Some(tick);
    }

    /// Composes the frame straight into the token's buffer, writing only:
    /// the renderer draws the cells the buffer lacks at its age, the whole
    /// picture at age 0, and the overlay goes over them. With `gpu`, the
    /// head's GPU path, the frame is drawn through the display's pipeline
    /// and what the buffer lacks is read back into it; a frame the GPU path
    /// fails, or does not draw, is drawn on the CPU path whole. A token
    /// that lends the display's own buffer as a dma-buf has no memory for
    /// the CPU to write: the GPU path draws the frame straight into it,
    /// the overlay with it, and a frame the GPU path does not draw there
    /// goes back undrawn.
    pub fn compose(self, gpu: OnGpu<'_>) -> Composed {
        #[cfg(not(feature = "gpu"))]
        let _ = gpu;
        #[cfg(all(feature = "gpu", feature = "filters"))]
        let mut gpu = gpu;
        #[cfg(all(feature = "gpu", feature = "filters"))]
        if let Some(g) = gpu.as_deref_mut() {
            g.give_tick(self.tick);
            g.give_floor(self.floor);
        }
        if let Some(hook) = &self.hook {
            hook();
        }
        let mut drawing = self.drawing;
        // the GPU path's row slot draws the grid moved by the slide's lag
        #[cfg(all(feature = "gpu", feature = "smooth-scroll"))]
        drawing.renderer.set_slide(self.slide);
        let mut token = self.token;
        for r in &self.gone {
            drawing.renderer.redraw_area(render_rect(r));
        }
        let frame = self.snapshot.frame(self.since);
        let grid = (frame.cols(), frame.rows());
        let (size, screen) = (token.size(), token.screen());
        let (way, unfit) = Way::of(self.scroll, &token, &drawing.renderer, self.orientation);
        // each way keeps its own record of what a buffer holds
        if drawing.way.is_some_and(|w| w != way) {
            drawing.renderer.forget_history();
        }
        // the pan and the copy draw the rows at rest and move the window
        // shown by the slide's lag
        #[cfg(all(feature = "scroll-pan", feature = "smooth-scroll"))]
        drawing.renderer.set_ring_lag(self.slide);
        drawing.way = Some(way);
        // the GPU path draws only into a buffer the screen's size, the
        // `redraw` way
        #[cfg(feature = "gpu")]
        let gpu = gpu.filter(|_| way == Way::Redraw && !unfit);
        // the count of rows the screen moved, as the frame's scroll record
        // states it; a frame drawn whole puts the pan's window at rest
        #[cfg(feature = "scroll-pan")]
        let (scrolled, rest) = {
            let scrolled = frame.scrolled();
            let rest = self.whole || scrolled.is_none();
            (
                scrolled.and_then(|n| i64::try_from(n).ok()).unwrap_or(0),
                rest,
            )
        };
        #[cfg(feature = "gpu")]
        if token.dma_buf().is_some() {
            return Job::compose_straight(Straight {
                key: self.key,
                generation: self.generation,
                drawing,
                token,
                frame: &frame,
                grid,
                gpu,
                state: &self.state,
                overlay: &self.overlay,
                orientation: self.orientation,
                whole: self.whole,
                echo: self.echo,
            });
        }
        let mut failed_gpu = None;
        let mut refused_gpu = None;
        #[cfg(feature = "gpu")]
        let mut straight = None;
        let drawn = token
            .draw(|canvas| {
                let stride = usize::try_from(canvas.stride).ok()?;
                // the pan draws over the whole buffer, and every other way
                // into the window at the buffer's start
                let mapped = if way == Way::Redraw { screen } else { size };
                let mut target = Mapped::new(canvas.pixels, mapped.0, mapped.1, stride)?;
                let age = if self.whole || unfit { 0 } else { canvas.age };
                #[cfg(feature = "gpu")]
                let on_gpu = gpu.and_then(|g| {
                    g.draw(
                        &self.key,
                        (&mut drawing.renderer, &drawing.spatial),
                        &frame,
                        (crate::gpu::head::Lent::Memory(&mut target), size),
                        self.orientation,
                        age,
                        &self.state,
                    )
                });
                #[cfg(not(feature = "gpu"))]
                let on_gpu: Option<OnGpuFrame> = None;
                #[cfg_attr(not(feature = "scroll-pan"), expect(unused_mut, reason = "no pan"))]
                let mut window: Option<u32> = None;
                let (rects, stats) = match (way, on_gpu) {
                    #[cfg(feature = "scroll-pan")]
                    (Way::Pan, _) => {
                        let (drawn, src) = drawing.renderer.draw_pan(
                            &frame,
                            &mut target,
                            age,
                            &self.state,
                            scrolled,
                            rest,
                        );
                        window = Some(src);
                        (drawn.damage.to_vec(), drawn.stats)
                    }
                    #[cfg(feature = "scroll-pan")]
                    (Way::Copy, _) => {
                        let drawn = drawing.renderer.draw_copy(
                            &frame,
                            &mut target,
                            age,
                            &self.state,
                            scrolled,
                            rest,
                        );
                        (drawn.damage.to_vec(), drawn.stats)
                    }
                    (Way::Redraw, Some(OnGpuFrame::Drawn(damage, stats))) => {
                        #[cfg(feature = "gpu")]
                        {
                            straight = Some(false);
                        }
                        (damage, stats)
                    }
                    (Way::Redraw, other) => {
                        match other {
                            // after a failed GPU frame the buffer may hold
                            // part of it, and the renderer may have recorded
                            // it as drawn: the renderer forgets its history,
                            // so the CPU path draws the frame whole at any age
                            Some(OnGpuFrame::Failed(why)) => {
                                failed_gpu = Some(why);
                                drawing.renderer.forget_history();
                            }
                            Some(OnGpuFrame::Refused(why)) => refused_gpu = Some(why),
                            Some(OnGpuFrame::Drawn(..)) | None => {}
                            // only a buffer lent as a dma-buf is imported
                            #[cfg(feature = "gpu")]
                            Some(OnGpuFrame::Unimported(_)) => {}
                        }
                        let drawn = drawing.renderer.draw(&frame, &mut target, age, &self.state);
                        (drawn.damage.to_vec(), drawn.stats)
                    }
                };
                let mut damage: Vec<DisplayRect> = rects
                    .iter()
                    .map(|r| DisplayRect {
                        x: r.x,
                        y: r.y,
                        width: r.width,
                        height: r.height,
                    })
                    .collect();
                let (most_cols, most_rows) = drawing.renderer.grid_size();
                let grid = (grid.0.min(most_cols), grid.1.min(most_rows));
                let overlaid = match window {
                    // over the pan, the overlay lands where the window shows
                    // each place of the screen, on both copies of a line;
                    // its damage in the buffer comes at the swap
                    #[cfg(feature = "scroll-pan")]
                    Some(_) => {
                        let mut over = drawing.renderer.pan_overlay(&mut target);
                        let overlaid = self.overlay.draw_over(
                            &mut drawing.renderer,
                            grid,
                            self.orientation,
                            screen,
                            &mut over,
                        );
                        // the overlay's pixels lie on lines that a scroll
                        // moves, so the cells under it are drawn again at
                        // the next frame, wherever their lines went; while
                        // the window shown slides, those cells lie where the
                        // window at rest shows them
                        for r in &overlaid {
                            if let Some(under) = drawing.renderer.pan_rows_under(render_rect(r)) {
                                drawing.renderer.redraw_area(under);
                            }
                        }
                        overlaid
                    }
                    _ => {
                        let overlaid = self.overlay.draw_over(
                            &mut drawing.renderer,
                            grid,
                            self.orientation,
                            screen,
                            &mut target,
                        );
                        damage.extend_from_slice(&overlaid);
                        overlaid
                    }
                };
                Some((damage, overlaid, stats, window))
            })
            .flatten();
        let (damage, overlaid, stats, window) = drawn.unwrap_or_default();
        #[cfg(feature = "scroll-pan")]
        let panned = match window {
            // the window the frame's rows are drawn for; a buffer the ring
            // fits always holds it, so a refusal never happens, and would
            // only make the next frame draw whole
            Some(src) => {
                if !token.set_window(src) {
                    drawing.renderer.forget_history();
                }
                true
            }
            // a tall buffer drawn the `redraw` way shows its first screen
            None if unfit => {
                token.set_window(0);
                false
            }
            None => false,
        };
        #[cfg(not(feature = "scroll-pan"))]
        let panned = window.is_some();
        Composed {
            key: self.key,
            generation: self.generation,
            drawing,
            token,
            damage,
            overlaid,
            panned,
            stats,
            failed_gpu,
            refused_gpu,
            back_on_gpu: false,
            left_gpu: None,
            #[cfg(feature = "gpu")]
            unimported: None,
            #[cfg(feature = "gpu")]
            straight,
            #[cfg(feature = "gpu")]
            dropped: false,
            echo: self.echo,
            #[cfg(all(feature = "gpu", feature = "filters"))]
            clocked: false,
            #[cfg(all(feature = "gpu", feature = "filters"))]
            floor: None,
        }
    }

    /// Composes the frame on the GPU path straight into the display's own
    /// buffer, which the token lends as a dma-buf, the overlay composed
    /// over the terminal upright, as the GPU path composes everything it
    /// draws. A frame the GPU path does not draw there goes back undrawn,
    /// since the CPU path has no memory to write: a frame that failed, as
    /// a token that came back too late, and the next frame is drawn whole;
    /// a buffer the GPU path cannot import, and the loop asks the display
    /// for buffers in memory; a head the GPU path no longer draws, whose
    /// displays the loop asks for buffers in memory too.
    ///
    /// References:
    /// - ADR-1401 D2, "The GPU path keeps no shadow either": the render thread draws straight into the display's GBM buffer.
    /// - ADR-1303 D9: a GL error drops the frame, and a buffer the render thread cannot import reaches its display through a staging copy.
    #[cfg(feature = "gpu")]
    fn compose_straight(job: Straight<'_, '_>) -> Composed {
        let Straight {
            key,
            generation,
            mut drawing,
            token,
            frame,
            grid,
            gpu,
            state,
            overlay,
            orientation,
            whole,
            echo,
        } = job;
        let (most_cols, most_rows) = drawing.renderer.grid_size();
        let grid = (grid.0.min(most_cols), grid.1.min(most_rows));
        let screen = token.screen();
        let overlays = overlay.upright(&drawing.renderer, grid, orientation, screen);
        let age = if whole { 0 } else { token.age() };
        let on_gpu = match token.dma_buf() {
            Some(buffer) => {
                let lent = crate::gpu::head::Lent::DmaBuf(crate::gpu::head::Straight {
                    buffer,
                    lease: token.lease(),
                    index: token.buffer(),
                    overlays: &overlays,
                });
                // a buffer the screen's size is the `redraw` way's alone,
                // and the drawing learns it, so a later buffer in memory
                // drawn another way starts its record anew
                drawing.way = Some(Way::Redraw);
                gpu.and_then(|g| {
                    g.draw(
                        &key,
                        (&mut drawing.renderer, &drawing.spatial),
                        frame,
                        (lent, token.size()),
                        orientation,
                        age,
                        state,
                    )
                })
            }
            None => None,
        };
        let mut composed = Composed {
            key,
            generation,
            drawing,
            token,
            damage: Vec::new(),
            overlaid: Vec::new(),
            panned: false,
            stats: Stats::default(),
            failed_gpu: None,
            refused_gpu: None,
            back_on_gpu: false,
            left_gpu: None,
            unimported: None,
            straight: None,
            dropped: true,
            echo,
            #[cfg(feature = "filters")]
            clocked: false,
            #[cfg(feature = "filters")]
            floor: None,
        };
        match on_gpu {
            Some(OnGpuFrame::Drawn(damage, stats)) => {
                composed.damage = damage.iter().map(display_rect).collect();
                composed.stats = stats;
                composed.straight = Some(true);
                composed.dropped = false;
            }
            // the GPU may have drawn part of the frame, and the renderer
            // may have recorded it as drawn: it forgets its history, and
            // the loop draws the next frame whole
            Some(OnGpuFrame::Failed(why)) => {
                composed.drawing.renderer.forget_history();
                composed.failed_gpu = Some(why);
            }
            Some(OnGpuFrame::Refused(why)) => composed.refused_gpu = Some(why),
            Some(OnGpuFrame::Unimported(why)) => composed.unimported = Some(why),
            None => {}
        }
        composed
    }
}

/// A frame for the GPU path to draw straight into the display's own
/// buffer: the parts of a [`Job`] that [`Job::compose_straight`] takes,
/// with the frame taken of the screen and its grid.
#[cfg(feature = "gpu")]
struct Straight<'f, 's> {
    key: (PathBuf, DisplayId),
    generation: u64,
    drawing: Box<Drawing>,
    token: Token,
    frame: &'f vtium_term::Frame<'s>,
    grid: (usize, usize),
    gpu: OnGpu<'f>,
    state: &'f DrawState,
    overlay: &'f Overlay,
    orientation: Orientation,
    whole: bool,
    echo: Option<Instant>,
}

/// What the head's GPU path did with a display's frame (ADR-1303 D9).
pub enum OnGpuFrame {
    /// It drew the frame into the display's buffer: the damage and the
    /// figures.
    Drawn(Vec<RenderRect>, Stats),
    /// The frame failed, for this reason, and the CPU path draws it.
    Failed(String),
    /// The display's set-up failed at its size, for this reason, and the
    /// CPU path draws the whole head while the display keeps that size.
    Refused(String),
    /// The display's own buffer, lent as a dma-buf, cannot be imported,
    /// for this reason: the frame draws nothing, and the display takes
    /// buffers in memory, which the GPU path draws through its staging
    /// copy.
    #[cfg(feature = "gpu")]
    Unimported(String),
}

/// The head's GPU path, which a frame is drawn through when there is one.
#[cfg(feature = "gpu")]
pub type OnGpu<'a> = Option<&'a mut crate::gpu::head::HeadGpu>;

/// A build without `gpu` has no GPU path: always `None`.
#[cfg(not(feature = "gpu"))]
pub type OnGpu<'a> = Option<&'a mut std::convert::Infallible>;

/// A frame composed, back from the render thread with its token.
pub struct Composed {
    pub key: (PathBuf, DisplayId),
    generation: u64,
    drawing: Box<Drawing>,
    token: Token,
    damage: Vec<DisplayRect>,
    /// The areas the overlay drew over.
    overlaid: Vec<DisplayRect>,
    /// The frame was drawn over the pan, so the overlay's damage in the
    /// buffer comes from the renderer at the swap.
    panned: bool,
    pub stats: Stats,
    /// Why the GPU path failed this frame, which the CPU path drew
    /// instead (ADR-1303 D9).
    pub failed_gpu: Option<String>,
    /// Why the GPU path could not set up the display at this frame's size:
    /// the CPU path draws the whole head until the display's size changes
    /// or it leaves the head (ADR-1303 D9).
    pub refused_gpu: Option<String>,
    /// The head draws on the GPU path again from this frame, since no
    /// display of it is at a size the GPU path could not set up (ADR-1303
    /// D9).
    pub back_on_gpu: bool,
    /// Why the head's GPU path ended with this frame: the head draws on
    /// the CPU path from now on (ADR-1303 D9).
    pub left_gpu: Option<String>,
    /// Why the GPU path cannot import the display's own buffer, which the
    /// token lent as a dma-buf: the display takes buffers in memory again
    /// (ADR-1303 D9).
    #[cfg(feature = "gpu")]
    pub unimported: Option<String>,
    /// How the GPU path drew the frame: `true` straight into the display's
    /// own buffer, `false` through its staging copy. `None` for a frame it
    /// did not draw.
    #[cfg(feature = "gpu")]
    pub straight: Option<bool>,
    /// The frame went back undrawn: the token lent the display's own
    /// buffer, which only the GPU path draws into, and it did not draw
    /// this frame there. The view gives the token back unused and draws
    /// the next frame whole.
    #[cfg(feature = "gpu")]
    dropped: bool,
    /// When the oldest key whose echo this frame carries was sent.
    echo: Option<Instant>,
    /// The display's pipeline draws on the frame clock while the head
    /// gives it ticks: its chain holds a filter that declares the time or
    /// its previous frame, or a shader in Ghostty's dialect whose linked
    /// program reads the time. A pipeline that dropped its chain, as when
    /// the driver refused to compile it, draws the built-in vtlook and
    /// does not.
    #[cfg(all(feature = "gpu", feature = "filters"))]
    pub clocked: bool,
    /// What the frame-rate floor's run the frame carried found, with the
    /// run's number, when the GPU path made it after the frame.
    #[cfg(all(feature = "gpu", feature = "filters"))]
    pub floor: Option<(u64, vtium_render::gpu::measure::Judged)>,
}

impl Composed {
    /// Whether the frame went back undrawn: the token lent the display's
    /// own buffer, and the GPU path did not draw this frame there. Never
    /// in a build without `gpu`, whose displays lend only memory.
    pub fn dropped(&self) -> bool {
        #[cfg(feature = "gpu")]
        return self.dropped;
        #[cfg(not(feature = "gpu"))]
        false
    }
}

/// What [`View::prepare`] made of a draw.
pub enum Prepared {
    /// A hold, a display that lends no token now or a frame in flight
    /// keeps it for later.
    Later,
    /// The display's buffer does not fit the view, which is made again.
    Nothing,
    Job(Box<Job>),
}

/// What [`View::present`] did with a frame composed, or
/// [`View::send_kept`] with a frame the display kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Presented {
    /// A frame was queued.
    pub queued: bool,
    /// The time the frames queued took to compose: the frame, with the
    /// frame kept from a busy swap that it was drawn over.
    pub compose: std::time::Duration,
}

/// What a frame cost to compose, as the render timer counts it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Cost {
    cpu: std::time::Duration,
    damage_px: u64,
    misses: u32,
    /// When the oldest key whose echo the frame carries was sent.
    echo: Option<Instant>,
}

impl Cost {
    /// This cost with `kept`'s, the cost of a frame the display kept from
    /// a busy swap, which the frame now swapped was drawn over and carries.
    fn with(self, kept: Option<Cost>) -> Cost {
        let Some(kept) = kept else {
            return self;
        };
        Cost {
            cpu: self.cpu.saturating_add(kept.cpu),
            damage_px: self.damage_px.saturating_add(kept.damage_px),
            misses: self.misses.saturating_add(kept.misses),
            echo: earliest(self.echo, kept.echo),
        }
    }
}

/// The interval between a display's refreshes at `refresh_mhz`, `None`
/// where the display reports no rate.
fn refresh(refresh_mhz: Option<u32>) -> Option<std::time::Duration> {
    refresh_mhz
        .filter(|&m| m > 0)
        .and_then(|m| 1_000_000_000_000_u64.checked_div(u64::from(m)))
        .map(std::time::Duration::from_nanos)
}

/// The number the next drawing any view makes takes. Numbering every
/// drawing apart, across views, keeps a frame composing for a view that
/// is gone from being shown by the view made after it for the same
/// display, as when a monitor swapped on its connector is removed and
/// added in one turn.
static NEXT_DRAWING: AtomicU64 = AtomicU64::new(1);

/// One display drawing the terminal.
pub struct View {
    pub id: DisplayId,
    /// Here between frames; `None` while the render thread composes one.
    drawing: Option<Box<Drawing>>,
    /// The number of the drawing the view draws with, which no other
    /// drawing has: a frame composed with another is dropped.
    generation: u64,
    /// The terminal's checkpoint after this view's last frame was taken.
    since: Age,
    pub wait: Wait,
    /// The session's [`Present::keys`] when the display's last flip completed,
    /// or `None` after a switch to another console's term until the next
    /// flip completes. While the term has counted a key since, a key's
    /// window is open on this display ([`View::flipped`], ADR-1401 D2).
    flipped_keys: Option<u64>,
    /// The session's answered keys ([`Present::answered`]) when this view's last
    /// frame was taken, or `None` before the view's first frame and after a
    /// switch to another console's term, until the next frame is taken. A frame taken while the term has
    /// answered more keys carries the echo of the first of them.
    answered: Option<u64>,
    /// When the oldest key was sent whose echo a frame carried that the
    /// display has not presented yet, as a frame the render thread could
    /// not take or one the display dropped and draws again.
    echo_owed: Option<Instant>,
    /// A draw waits for the display to take a frame, as after its flip in
    /// flight, or for the frame composing.
    pub pending: bool,
    /// The cost of the frame the display refused as busy while a flip was
    /// in flight. The display keeps that frame, and the view sends it once
    /// the flip ends ([`View::send_kept`]), unless a newer frame is drawn
    /// over it first and carries it.
    kept: Option<Cost>,
    /// A draw waits for the hold's end.
    pub owed: bool,
    /// A synchronized update ended, and this display has not yet taken the
    /// finished frame to draw ([`Present::finish`]).
    pub unshown: bool,
    /// The display lost its picture and draws whole, through a hold.
    pub lost: bool,
    /// How the view draws a scroll, which its head sets.
    pub scroll: ScrollDraw,
    /// The buffers the view last asked its display for: `None` before the
    /// first ask, and then a buffer taller than the screen or, as `None`
    /// within, one the screen's size.
    #[cfg(feature = "scroll-pan")]
    asked: Option<Option<vtium_platform::display::Tall>>,
    /// How much longer than the screen the ring may grow within the
    /// buffers the view asks for: [`scroll::RING_MARGIN`].
    #[cfg(feature = "scroll-pan")]
    ring_margin: u32,
    /// The way of drawing a scroll the log last said this view takes, and
    /// the way `scroll-draw` asked for then.
    #[cfg(feature = "scroll-pan")]
    told: Option<(ScrollDraw, ScrollDraw)>,
    /// How many rows of history above the screen this view asks its
    /// frames to hold, which the term reads through a weak reference
    /// ([`Present::ask_rows_above`]).
    #[cfg(feature = "scroll-pan")]
    rows_above: Rc<std::cell::Cell<usize>>,
    /// The columns and rows the log last said fit on the display, and the
    /// pixels left over, so a layout that does not change logs nothing
    /// more ([`View::fit_changed`]).
    fit_told: std::cell::Cell<Option<vtium_settings::fit::Fit>>,
    /// The rule checker's findings the log has said for this display, so
    /// each is logged once here ([`View::untold`]).
    rules_told: std::cell::RefCell<Vec<String>>,
    /// The picture's slide on this display while smooth scrolling is on
    /// for its head and its path draws the row slot; `None` otherwise
    /// ([`View::slide_frame`]).
    #[cfg(feature = "smooth-scroll")]
    slide: Option<crate::slide::Slide>,
    /// What the view's last frame saw of the view's place in the
    /// scrollback, the person's moves of it and the keys sent, which tell
    /// what moved the rows the next frame counts.
    #[cfg(feature = "smooth-scroll")]
    seen: Option<slide::Seen>,
    /// The display's path is the GPU path, whose composition draws the row
    /// slot, the step that moves the grid's rows by the slide's offset
    /// ([`View::set_row_slot`]). On the CPU path, a frame drawn by the pan
    /// or the copy draws the row slot too, by moving its window.
    #[cfg(feature = "smooth-scroll")]
    row_slot: bool,
    /// A test lets the display slide as a path that draws the row slot
    /// does, whatever path the head draws on ([`View::draw_row_slot`]).
    #[cfg(all(test, feature = "smooth-scroll"))]
    row_slot_kept: bool,
    /// The log said once that the GPU path failed one of the display's
    /// frames.
    pub gpu_failure_logged: bool,
    /// Whether the loop last asked the display for buffers the GPU draws
    /// into, `true`, or for buffers in memory, `false`; `None` before it
    /// asked.
    #[cfg(feature = "gpu")]
    pub gpu_buffers_asked: Option<bool>,
    /// The GPU path could not import the display's own buffers, so the
    /// display keeps buffers in memory while the view lasts, which the GPU
    /// path draws through its staging copy (ADR-1303 D9).
    #[cfg(feature = "gpu")]
    pub gpu_buffers_refused: bool,
    /// The log said that the GPU path draws straight into the display's
    /// own buffers, and has not said since that it draws through a copy.
    #[cfg(feature = "gpu")]
    pub told_straight: bool,
    pub timer: Option<RenderTimer>,
    /// The render timer's line for the display, which the console draws
    /// in the on-screen display's box under `render-timer=osd` or `both`:
    /// the figures of the last second the timer reported.
    pub timer_line: Option<String>,
    pub size: (u32, u32),
    pub refresh: Option<std::time::Duration>,
    /// The height the display's font was asked for.
    pub height: u32,
    pub orientation: vtium_render::Orientation,
    /// The console's pointer file store: the pictures the pointer draws in
    /// place of vtium's own, and where it asks for its cell height.
    pointer_file: PointerFile,
    /// The drawing's font cell, the rows line spacing adds to it, depth
    /// and font policy, read while the render thread holds it.
    cell: vtium_font::Cell,
    band: vtium_font::spacing::Band,
    depth: Depth,
    policy: (SpritePolicy, Missing),
    /// The glyphs to forget, and those that arrived, while the drawing
    /// was away.
    forgotten: Vec<char>,
    arrived: Vec<char>,
    /// The areas the overlay covered in the last frame composed.
    overlaid: Vec<DisplayRect>,
    /// When the frame composing was taken.
    sent: Option<Instant>,
    /// What vtium draws over the next frame.
    pub overlay: Overlay,
    /// The overlay the last frame took, `None` when unknown.
    overlay_sent: Option<Overlay>,
    /// The color table of the head's vtlook that this display draws with,
    /// `None` for the built-in vtlook ([`View::set_colors`]).
    #[cfg(feature = "filters")]
    colors: Option<Arc<vtium_render::filter::Table>>,
    /// The spatial filters of the head's vtlook that this display draws
    /// on the CPU path, in the vtlook's order, empty for none
    /// ([`View::set_spatial_cpu`]).
    #[cfg(feature = "filters")]
    spatial_cpu: Vec<vtium_render::filter::CpuSpatial>,
    /// The drawing's renderer holds `colors` and `spatial_cpu` already.
    #[cfg(feature = "filters")]
    colors_held: bool,
    /// The chain of the head's spatial filters that this display draws
    /// with on the GPU path ([`View::set_spatial`]).
    #[cfg(all(feature = "filters", feature = "gpu"))]
    spatial: Arc<vtium_render::gpu::Spatial>,
    /// The line that says which requirement of the head's vtlook this
    /// display does not meet, `None` while it meets them all.
    #[cfg(feature = "filters")]
    unmet: Option<String>,
    /// The display's pipeline, set up with `spatial`, draws on the frame
    /// clock, as the last frame back from the render thread said; false
    /// from each new chain until a frame drawn with it comes back, and for
    /// a chain the pipeline dropped, as when the driver refused to compile
    /// it.
    #[cfg(all(feature = "filters", feature = "gpu"))]
    clocked: bool,
    /// The frame-rate floor's run the view asks the GPU path for, with
    /// each frame until its answer comes back, and the start of the line
    /// vtium logs if the display misses its floor ([`View::ask_floor`]).
    #[cfg(all(feature = "filters", feature = "gpu"))]
    floor: Option<(crate::gpu::head::FloorRun, String)>,
    /// The display missed its frame-rate floor at its last run, and draws
    /// the built-in vtlook until it is checked again.
    #[cfg(all(feature = "filters", feature = "gpu"))]
    floor_missed: bool,
}

impl View {
    pub fn new(
        id: DisplayId,
        font: Font<DisplayFace>,
        size: (u32, u32),
        refresh_mhz: Option<u32>,
        config: RenderConfig,
        measure: bool,
        pointer_file: PointerFile,
    ) -> View {
        let renderer = Renderer::new(font, size.0, size.1, config);
        let mut view = View {
            id,
            height: 0,
            orientation: config.orientation,
            cell: renderer.font().cell(),
            band: renderer.font().face().band(),
            depth: renderer.depth(),
            policy: (renderer.font().policy(), renderer.font().missing()),
            drawing: None,
            generation: 0,
            since: Age::NEVER,
            wait: Wait::default(),
            flipped_keys: Some(0),
            // A display that joins while vtium runs starts from the keys
            // the term has already answered, so its first frame times no
            // key sent before it joined.
            answered: None,
            echo_owed: None,
            pending: false,
            kept: None,
            owed: false,
            unshown: false,
            lost: true,
            scroll: ScrollDraw::default(),
            #[cfg(feature = "scroll-pan")]
            asked: None,
            #[cfg(feature = "scroll-pan")]
            ring_margin: scroll::RING_MARGIN,
            #[cfg(feature = "scroll-pan")]
            told: None,
            #[cfg(feature = "scroll-pan")]
            rows_above: Rc::default(),
            fit_told: std::cell::Cell::new(None),
            rules_told: std::cell::RefCell::default(),
            #[cfg(feature = "smooth-scroll")]
            slide: None,
            #[cfg(feature = "smooth-scroll")]
            seen: None,
            #[cfg(feature = "smooth-scroll")]
            row_slot: false,
            #[cfg(all(test, feature = "smooth-scroll"))]
            row_slot_kept: false,
            gpu_failure_logged: false,
            #[cfg(feature = "gpu")]
            gpu_buffers_asked: None,
            #[cfg(feature = "gpu")]
            gpu_buffers_refused: false,
            #[cfg(feature = "gpu")]
            told_straight: false,
            timer: measure.then(RenderTimer::new),
            timer_line: None,
            size,
            refresh: refresh(refresh_mhz),
            pointer_file,
            forgotten: Vec::new(),
            arrived: Vec::new(),
            overlaid: Vec::new(),
            sent: None,
            overlay: Overlay::default(),
            overlay_sent: None,
            #[cfg(feature = "filters")]
            colors: None,
            #[cfg(feature = "filters")]
            spatial_cpu: Vec::new(),
            #[cfg(feature = "filters")]
            colors_held: true,
            #[cfg(all(feature = "filters", feature = "gpu"))]
            spatial: Arc::default(),
            #[cfg(feature = "filters")]
            unmet: None,
            #[cfg(all(feature = "filters", feature = "gpu"))]
            clocked: false,
            #[cfg(all(feature = "filters", feature = "gpu"))]
            floor: None,
            #[cfg(all(feature = "filters", feature = "gpu"))]
            floor_missed: false,
        };
        view.install(renderer);
        view
    }

    /// The columns and rows of the drawing's cell that fit on the display,
    /// and the pixels left over on each axis, when they differ from what
    /// the log last said for this view; `None` when they do not. The view
    /// then remembers them, so each layout is told once.
    ///
    /// References:
    /// - ADR-1310 D12, "vtium logs it": once whenever the display's layout changes.
    pub fn fit_changed(&self) -> Option<vtium_settings::fit::Fit> {
        let cell = (self.cell.width, self.cell.height);
        let fit = vtium_settings::fit::Fit::of(
            self.size,
            cell,
            matches!(
                self.orientation,
                vtium_render::Orientation::Left | vtium_render::Orientation::Right
            ),
        );
        (self.fit_told.replace(Some(fit)) != Some(fit)).then_some(fit)
    }

    /// The display this view draws, named `name`, as the rule checker
    /// reads it: its depth, its size and whether it is turned on its side.
    pub fn rule_display<'a>(&self, name: &'a str) -> vtium_settings::rules::Display<'a> {
        use vtium_settings::rules::Depth as RuleDepth;
        vtium_settings::rules::Display {
            name: Some(name),
            depth: match self.depth {
                Depth::Color => RuleDepth::Color,
                Depth::Gray(_) => RuleDepth::Gray,
                Depth::One => RuleDepth::One,
            },
            size: Some(self.size),
            turned: matches!(
                self.orientation,
                vtium_render::Orientation::Left | vtium_render::Orientation::Right
            ),
        }
    }

    /// Of `findings`, those the log has not said for this display yet,
    /// which the view then remembers, so each finding is logged once for
    /// each display.
    ///
    /// References:
    /// - ADR-1301 D8: vtium logs each finding of the rule checker once.
    pub fn untold(
        &self,
        findings: Vec<vtium_settings::rules::Finding>,
    ) -> Vec<vtium_settings::rules::Finding> {
        let mut told = self.rules_told.borrow_mut();
        findings
            .into_iter()
            .filter(|f| {
                let new = !told.contains(&f.text);
                if new {
                    told.push(f.text.clone());
                }
                new
            })
            .collect()
    }

    /// The drawing's renderer, the one frames are drawn with from now on.
    fn install(&mut self, renderer: Renderer<DisplayFace>) {
        self.cell = renderer.font().cell();
        self.band = renderer.font().face().band();
        self.depth = renderer.depth();
        self.policy = (renderer.font().policy(), renderer.font().missing());
        self.drawing = Some(Box::new(Drawing {
            renderer,
            way: None,
            #[cfg(all(feature = "gpu", feature = "filters"))]
            spatial: Arc::clone(&self.spatial),
            #[cfg(all(feature = "gpu", not(feature = "filters")))]
            spatial: Arc::default(),
        }));
        self.generation = NEXT_DRAWING.fetch_add(1, Ordering::Relaxed);
        self.forgotten.clear();
        self.arrived.clear();
        self.overlaid.clear();
        self.overlay_sent = None;
        #[cfg(feature = "filters")]
        {
            self.colors_held = self.colors.is_none() && self.spatial_cpu.is_empty();
        }
        self.drop_kept();
    }

    /// Draws with `font`, asked for at `height`, turned as `config` says,
    /// from here on: a new renderer, which draws the next frame whole. A
    /// frame composing with the renderer before is dropped.
    pub fn rebuild(&mut self, font: Font<DisplayFace>, height: u32, config: RenderConfig) {
        let config = RenderConfig {
            depth: self.depth,
            ..config
        };
        self.install(Renderer::new(font, self.size.0, self.size.1, config));
        self.height = height;
        self.orientation = config.orientation;
        self.since = Age::NEVER;
        self.lost = true;
    }

    /// The display's new size, which a modeset set in place on the same
    /// connector: the view takes `size` and draws from here on with a new
    /// renderer at that size, with `font` at the height it had, so the
    /// next frame is drawn whole. The view's size is always its
    /// renderer's: it changes only with the renderer.
    pub fn resize(&mut self, font: Font<DisplayFace>, size: (u32, u32), config: RenderConfig) {
        self.size = size;
        self.rebuild(font, self.height, config);
    }

    /// The display's refresh rate, `refresh_mhz`, read again at a set-up
    /// that may have given it a new mode: the view's frames are paced at
    /// its interval.
    pub fn set_refresh(&mut self, refresh_mhz: Option<u32>) {
        self.refresh = refresh(refresh_mhz);
    }

    /// Draws another screen from the next frame, as a console switch
    /// shows: the checkpoint the view kept is the other screen's history,
    /// so the next frame draws every cell, in every buffer.
    pub fn show_another(&mut self) {
        self.since = Age::NEVER;
        self.lost = true;
        self.drop_kept();
        // The other screen's term counts its own keys.
        self.flipped_keys = None;
        self.answered = None;
        self.echo_owed = None;
    }

    /// The display's flip completed, as its flip event says, while the
    /// session it shows had been sent `keys` keys. A key opens a window on
    /// each display, and the window closes at the first flip of that
    /// display that completes after the key was sent: this one. A key sent
    /// while the window is open closes with it (ADR-1401 D2).
    pub fn flipped(&mut self, keys: u64) {
        self.flipped_keys = Some(keys);
        #[cfg(feature = "smooth-scroll")]
        if let Some(slide) = &mut self.slide {
            slide.flipped();
        }
    }

    /// Whether a key's window is open on the display, whose session has
    /// been sent `keys` keys: a key went to the program since the display's
    /// last flip completed. Inside the window, every change of the screen
    /// draws at once.
    pub(crate) fn after_key(&self, keys: u64) -> bool {
        self.flipped_keys != Some(keys)
    }

    /// Whether the view's renderer draws pictures, which a head needs of
    /// every display before it offers sixel and kitty graphics (ADR-1100
    /// D10): the CPU compositor draws them in a build with images.
    pub fn draws_placements(&self) -> bool {
        vtium_render::DRAWS_PLACEMENTS
    }

    /// The font's cell.
    pub fn cell(&self) -> vtium_font::Cell {
        self.cell
    }

    /// The rows line spacing adds to the font's cell above and below its
    /// text band (ADR-1302 D13).
    pub fn band(&self) -> vtium_font::spacing::Band {
        self.band
    }

    /// The font's cell with the rows line spacing adds to it: what a
    /// frit's glyphs for this view are asked for and held by.
    pub fn spaced(&self) -> vtium_font::spacing::SpacedCell {
        vtium_font::spacing::SpacedCell {
            cell: self.cell,
            band: self.band,
        }
    }

    /// Draws the pointer from the pointer file `store` from now on, as a
    /// reload that changes the head's pointer theme or its size gives it.
    pub(crate) fn set_pointer_file(&mut self, store: PointerFile) {
        self.pointer_file = store;
    }

    pub fn depth(&self) -> Depth {
        self.depth
    }

    /// The font's sprite policy and missing glyph.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn font_policy(&self) -> (SpritePolicy, Missing) {
        self.policy
    }

    /// Draws with `colors`, the color table of the head's vtlook as this
    /// display takes it, or with none for the built-in vtlook. The
    /// renderer takes it at the next draw, while a frame is composing
    /// too, and each renderer a zoom, turn or font change makes takes it
    /// as well. The table the view draws with already changes nothing, so
    /// a check that gives the same answer again draws no frame whole.
    ///
    /// References:
    /// - ADR-1304 D2: every display of the head draws through the head's table.
    #[cfg(feature = "filters")]
    pub fn set_colors(&mut self, colors: Option<Arc<vtium_render::filter::Table>>) {
        let same = match (&self.colors, &colors) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if !same {
            self.colors = colors;
            self.colors_held = false;
        }
    }

    /// Draws on the GPU path with `spatial`, the chain of the head's
    /// spatial filters built at this display's size, or with none. The
    /// drawing takes it at the next draw, and the GPU path sets the
    /// display's pipeline up again with it, which draws the next frame
    /// whole. The chain the view draws with already changes nothing.
    ///
    /// References:
    /// - ADR-1304 D3: a change of the spatial filters makes the upright frame anew and compiles present again.
    #[cfg(all(feature = "filters", feature = "gpu"))]
    pub fn set_spatial(&mut self, spatial: vtium_render::gpu::Spatial) {
        if *self.spatial != spatial {
            self.spatial = Arc::new(spatial);
            self.colors_held = false;
            self.clocked = false;
        }
    }

    /// Takes whether the display's pipeline, set up with the chain the
    /// view gave it, draws on the frame clock, as a frame back from the
    /// render thread says. A pipeline that dropped the chain does not.
    #[cfg(all(feature = "filters", feature = "gpu"))]
    pub fn set_clocked(&mut self, clocked: bool) {
        self.clocked = clocked;
    }

    /// Asks for the frame-rate floor's run `ask`, its run and the start of
    /// the line vtium logs if the display misses its floor, or for none.
    /// The view sends the run with each frame until a frame brings back
    /// its answer, so a frame that fails or goes back undrawn does not
    /// lose it. A new question replaces the one before, whose answer then
    /// counts for nothing.
    ///
    /// References:
    /// - ADR-1304 D16: the run at a load and at each change of the display's mode.
    #[cfg(all(feature = "filters", feature = "gpu"))]
    pub fn ask_floor(&mut self, ask: Option<(crate::gpu::head::FloorRun, String)>) {
        self.floor = ask;
        self.floor_missed = false;
    }

    /// Whether the display missed its frame-rate floor at its last run,
    /// and draws the built-in vtlook for it.
    #[cfg(all(feature = "filters", feature = "gpu"))]
    pub fn floor_missed(&self) -> bool {
        self.floor_missed
    }

    /// Takes the answer `judged` to the frame-rate floor's run numbered
    /// `number`. An answer to a run the view no longer asks for changes
    /// nothing. A display that missed its floor draws the built-in
    /// vtlook from its next frame: no color table and no chain, so it
    /// also leaves the frame clock. Gives the line vtium logs for a
    /// display that missed, or `None`.
    ///
    /// References:
    /// - ADR-1304 D16: a display that misses its floor draws the built-in vtlook alone, and one line names the display, the measured rate and the floor.
    #[cfg(all(feature = "filters", feature = "gpu"))]
    pub fn floor_judged(
        &mut self,
        number: u64,
        judged: &vtium_render::gpu::measure::Judged,
    ) -> Option<String> {
        if self
            .floor
            .as_ref()
            .is_none_or(|(run, _)| run.number != number)
        {
            return None;
        }
        let (_, start) = self.floor.take()?;
        let missed = judged.missed()?;
        self.floor_missed = true;
        self.set_colors(None);
        self.set_spatial(vtium_render::gpu::Spatial::None);
        Some(format!("{start}{missed}"))
    }

    /// Whether the display draws a chain that reads the time or its
    /// previous frame, as its pipeline last said: the head's vtlook gave it
    /// a chain on the GPU path, and the linked programs of that chain read
    /// the time, or one of its filters declares the time or its previous
    /// frame. A chain the view gave since does not, until a frame drawn
    /// with it comes back.
    ///
    /// So a new chain draws its first frame before the clock starts, at
    /// time 0 and frame 0, as a pipeline draws without a tick. That holds
    /// for a chain in vtium's own dialect too, whose filter declares the
    /// time in its header: the clock starts with the frame after the render
    /// thread says that the chain reads the time, because only the linked
    /// program of a shader in Ghostty's dialect can say so.
    ///
    /// References:
    /// - ADR-1305 D3: a display draws on the clock only while the look in force on it holds such a filter.
    /// - ADR-1304 D20, "what the linked program says the shader uses": a Ghostty shader's display draws on the clock only when its linked program reads `iTime`, `iTimeDelta`, `iFrame` or `iTimeCursorChange`.
    #[cfg(all(feature = "filters", feature = "gpu"))]
    pub fn draws_clocked(&self) -> bool {
        self.clocked
    }

    /// Whether the display keeps a frame from a busy swap, which it sends
    /// once its flip ends.
    #[cfg(all(feature = "filters", feature = "gpu"))]
    pub fn keeps_frame(&self) -> bool {
        self.kept.is_some()
    }

    /// Draws on the CPU path with `filters`, the head's spatial filters
    /// that the CPU path draws, in the vtlook's order, or with none. The
    /// renderer takes them at the next draw with the color table, and each
    /// renderer a zoom, turn or font change makes takes them as well. The
    /// filters the view draws with already change nothing. Returns whether
    /// the filters changed, so that the display draws a frame with them.
    ///
    /// References:
    /// - ADR-1304 D3, the maintainer's decision of 2026-11-30: the CPU path draws the package's scanlines and mask, in the vtlook's order.
    #[cfg(feature = "filters")]
    pub fn set_spatial_cpu(&mut self, filters: Vec<vtium_render::filter::CpuSpatial>) -> bool {
        let changed = self.spatial_cpu != filters;
        if changed {
            self.spatial_cpu = filters;
            self.colors_held = false;
        }
        changed
    }

    /// The spatial filters the drawing's renderer draws on the CPU path,
    /// for the tests.
    #[cfg(all(test, feature = "filters", feature = "gpu"))]
    pub(crate) fn renderer_spatial_cpu(&self) -> Option<Vec<vtium_render::filter::CpuSpatial>> {
        Some(self.drawing.as_ref()?.renderer.spatial_cpu().to_vec())
    }

    /// The chain of spatial filters this display draws with, for the
    /// tests.
    #[cfg(all(test, feature = "filters", feature = "gpu"))]
    pub(crate) fn spatial(&self) -> &vtium_render::gpu::Spatial {
        &self.spatial
    }

    /// Records `unmet`, the line that says which requirement of the head's
    /// vtlook the display does not meet, or `None` when it meets them all.
    /// Returns the line before when `unmet` differs from it, so that vtium
    /// logs each new answer once, and not again at each check that gives
    /// the same answer.
    #[cfg(feature = "filters")]
    pub fn set_unmet(&mut self, unmet: Option<String>) -> Option<Option<String>> {
        (self.unmet != unmet).then(|| std::mem::replace(&mut self.unmet, unmet))
    }

    /// The color table this display draws with, for the tests.
    #[cfg(all(test, feature = "filters"))]
    pub(crate) fn colors(&self) -> Option<&Arc<vtium_render::filter::Table>> {
        self.colors.as_ref()
    }

    /// Hands the drawing's renderer the display's color table and its
    /// spatial filters for the CPU path, and the drawing the display's
    /// chain of spatial filters for the GPU path, when it does not hold
    /// them yet. A renderer that cannot take the table for want of
    /// memory keeps the table it had, and vtium logs why, naming the
    /// display by its connector on `video`.
    #[cfg(feature = "filters")]
    fn hand_colors(&mut self, video: &dyn Video) {
        if self.colors_held {
            return;
        }
        let Some(drawing) = self.drawing.as_mut() else {
            return;
        };
        self.colors_held = true;
        #[cfg(feature = "gpu")]
        if !Arc::ptr_eq(&drawing.spatial, &self.spatial) {
            drawing.spatial = Arc::clone(&self.spatial);
        }
        drawing.renderer.set_spatial_cpu(&self.spatial_cpu);
        if let Err(e) = drawing.renderer.set_color_table(self.colors.as_deref()) {
            words::display_keeps_previous_colors(
                video.name(self.id),
                &e,
                crate::log_to::warn("look"),
            );
        }
    }

    /// Whether a frame of this view is composing.
    pub fn away(&self) -> bool {
        self.drawing.is_none()
    }

    /// Forgets the glyphs cached for `chars`, now or when the drawing
    /// comes back.
    pub fn forget_glyphs(&mut self, chars: &[char]) {
        match &mut self.drawing {
            Some(d) => d.renderer.forget_glyphs(chars),
            None => self.forgotten.extend_from_slice(chars),
        }
    }

    /// Whether the next frame draws again cells that showed the font's
    /// missing glyph after an arrival ([`Renderer::redraws_missing`]).
    /// While a frame is composing, whether an arrival waits to reach the
    /// drawing, which may have such cells.
    pub fn redraws_missing(&self) -> bool {
        match &self.drawing {
            Some(d) => d.renderer.redraws_missing(),
            None => !self.forgotten.is_empty() || !self.arrived.is_empty(),
        }
    }

    /// The glyphs of `chars` arrived: the cells showing them draw again,
    /// now or when the drawing comes back.
    pub fn glyphs_changed(&mut self, chars: &[char]) {
        match &mut self.drawing {
            Some(d) => d.renderer.glyphs_changed(chars),
            None => self.arrived.extend_from_slice(chars),
        }
    }

    /// Makes the start set in the display's renderer
    /// ([`Renderer::make_start_glyphs`]), once the display has taken a
    /// frame since it last lost its picture and while its drawing is here.
    /// A renderer that has made it makes nothing.
    pub fn make_start_glyphs(&mut self) {
        if self.lost {
            return;
        }
        if let Some(d) = &mut self.drawing {
            d.renderer.make_start_glyphs(usize::MAX);
        }
    }

    /// Whether the display owes glyphs of the start set: it has taken a
    /// frame since it last lost its picture, its drawing is here, and the
    /// renderer has not made the set, for the tests that wait for it.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn owes_start_glyphs(&self) -> bool {
        !self.lost
            && self
                .drawing
                .as_ref()
                .is_some_and(|d| d.renderer.owes_start_glyphs())
    }

    /// How many glyphs of the start set the font has drawn for the
    /// display's renderer, while its drawing is here: the tests' check
    /// that the set is made once.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn start_glyphs_made(&self) -> Option<u64> {
        self.drawing
            .as_ref()
            .map(|d| d.renderer.start_glyphs_made())
    }

    /// Lets go of the finished frame this view owes when its display
    /// cannot take a frame by itself. A display takes the frame on its own
    /// when it is ready for a frame, when its flip ends, or when the frame
    /// it is composing comes back. A display that is none of these waits
    /// for something outside the terminal: its card was handed to another
    /// program, the device sleeps and cannot wake while another program
    /// holds DRM master, the display is blanked, or its connector went
    /// offline. Such a display would hold the head's terminal stopped for
    /// as long as that lasts, so it owes no frame, and the display draws
    /// the screen as it is when it comes back. `video` is `None` when the
    /// display's device is gone.
    ///
    /// References:
    /// - ADR-1401 D2, the note of 2026-11-17: the parser stops at a
    ///   frame's end only until the displays that can draw take the frame.
    pub fn settle(&mut self, video: Option<&dyn Video>) {
        if !self.unshown {
            return;
        }
        let takes = video
            .is_some_and(|v| v.ready_for_frame(self.id) || v.is_flipping(self.id) || self.away());
        if !takes {
            self.unshown = false;
        }
    }

    /// Whether the loop's pass at `now` draws this view of `term` on
    /// `video`. `asked`: vtium asks this display to draw at once for
    /// something other than the program's output: every display of the
    /// head, for a key, the pointer, a paste, a blink timer, glyphs that
    /// arrived for a font, an animated picture's next frame, a notice or
    /// the on-screen display, or this display alone, for the head's frame
    /// clock; `frame_end`: a synchronized update ended, or its timeout ended the
    /// hold; `holding`: a hold keeps the last frame.
    ///
    /// vtium draws output that no key caused at most once a refresh, and
    /// anything a key caused as soon as it can (ADR-1401 D2). A draw that
    /// cannot wait goes ahead at once: the display lost its picture,
    /// vtium asked, the output came inside a key's window, or the
    /// display takes a frame that such a draw waited for. With three
    /// buffers it composes into the third while a flip is in flight. A key
    /// opens a window on each display, which closes at the first flip of
    /// the display that completes after the key was sent ([`View::flipped`]).
    /// Inside the window, every change of the screen draws at once: a short
    /// write, the end of a synchronized update and the draw a hold owed.
    /// Outside it they go ahead as a draw the coalescing paces during a
    /// flood does at its deadline: at once, unless the display's flip is
    /// in flight and the display keeps two or three buffers, and then the
    /// draw waits for the flip to end and composes nothing. A frame
    /// composed during the flip could not reach the screen before the flip
    /// ends, and the next change could draw over it before it got there. A
    /// paced draw that waited for the display to take a frame, as for a
    /// frame composing, waits for the flip in flight too. With two buffers
    /// the display lends no buffer while it flips, so a paced draw waited
    /// for the flip already; with one buffer, or on a framebuffer, no draw
    /// waits for a flip. Inside a hold, no draw asked at once makes a
    /// waiting draw go ahead at once, since the hold's end decides how its
    /// owed draw goes. A synchronized update that waits stays whole: a hold
    /// in force when the flip ends keeps the frame for its own end.
    pub fn draws(
        &mut self,
        present: &impl Presenting,
        video: &dyn Video,
        asked: bool,
        frame_end: bool,
        holding: bool,
        now: Instant,
    ) -> bool {
        let due = self.wait.due().is_some_and(|d| d <= now);
        if due {
            self.wait.end();
        }
        self.unshown |= frame_end;
        // A pending view waits for its display to take a frame, so a
        // display that lends no token never turns the loop.
        let taken = self.pending && video.ready_for_frame(self.id);
        let after_key = self.after_key(present.keys());
        // A synchronized update ended, or a hold that owed a draw is over.
        let ended = frame_end || (self.owed && !holding);
        // A hold's draw is owed and decided at the hold's end, so a draw
        // asked inside the hold leaves a waiting draw paced.
        let held = holding && !self.lost;
        if asked || self.lost || (ended && after_key) || (taken && !self.wait.paced()) {
            if !held {
                self.wait.ask(false);
            }
            return true;
        }
        let mut paced = due || taken || ended || self.wait.for_flip();
        match present.draw_after_output(holding, &mut self.wait, after_key, now, self.refresh) {
            Some(Draw::Now) => {
                if !held {
                    self.wait.ask(false);
                }
                return true;
            }
            Some(Draw::Paced) => paced = true,
            Some(Draw::Later(_)) | None => {}
        }
        if !paced {
            return false;
        }
        if video.is_flipping(self.id) && video.paced_draw_waits_for_flip(self.id) {
            self.wait.wait_for_flip();
            return false;
        }
        self.wait.ask(true);
        true
    }

    /// The prepare step: takes a frame of `present` for the render thread,
    /// with the token of the display's buffer it is drawn into, unless a
    /// hold keeps the last frame, the display takes no frame now or a frame
    /// is composing. The renderer draws the pointer into the frame, before
    /// the vtlook's filters run, on every display. The head's frames share
    /// the present's snapshot, taken at the first that needs it.
    ///
    /// References:
    /// - ADR-1304 D7: the arrow is in the frame on every display, and no cursor plane is set up.
    pub fn prepare(
        &mut self,
        key: &(PathBuf, DisplayId),
        present: &mut impl Presenting,
        video: &mut dyn Video,
        state: &DrawState,
        hook: Option<&DrawHook>,
        clock: &dyn Fn() -> Instant,
    ) -> Prepared {
        if present.held() && !self.lost {
            self.owed = true;
            return Prepared::Later;
        }
        if self.away() {
            self.pending = true;
            return Prepared::Later;
        }
        #[cfg(feature = "scroll-pan")]
        self.ask_buffers(video);
        // The display lends a token only while it is ready for a frame.
        let Some(token) = video.lend(self.id) else {
            self.pending = true;
            return Prepared::Later;
        };
        #[cfg(feature = "scroll-pan")]
        self.tell_way(&token, video);
        // A buffer can be taller than the screen; the window shown is the
        // screen's size.
        if token.screen() != self.size {
            // The view is made again at the display's new size.
            video.give_back(token);
            self.lost = true;
            self.pending = true;
            return Prepared::Nothing;
        }
        #[cfg(feature = "filters")]
        self.hand_colors(video);
        if let Some(drawing) = self.drawing.as_mut() {
            crate::pointer::follow(&mut drawing.renderer, present.pointer(), &self.pointer_file);
        }
        let state = *state;
        let Some(drawing) = self.drawing.take() else {
            video.give_back(token);
            return Prepared::Nothing;
        };
        // The frames hold the rows of history above the screen that this
        // view's spare lines show, or the overscan's, and as many as any
        // other view of the term asks for, since one snapshot serves them
        // all. The screen learns the reach before the snapshot is taken,
        // so a change of width rewraps the rows the capture holds.
        #[cfg(feature = "scroll-pan")]
        let asked = {
            let asked = drawing.renderer.rows_above_asked(present.grid());
            self.rows_above.set(asked);
            present.ask_rows_above(&self.rows_above);
            asked
        };
        let (snapshot, upto) = present.frame();
        // A view that asks for more rows above than another view of the
        // pass took the snapshot with draws this frame with the rows the
        // snapshot holds, and draws again in the next pass, whose snapshot
        // holds the rows it asks for.
        #[cfg(feature = "scroll-pan")]
        let short = asked > snapshot.above.asked;
        let since = std::mem::replace(&mut self.since, upto);
        let whole = self.lost;
        if whole {
            self.drop_kept();
        }
        self.pending = false;
        #[cfg(feature = "scroll-pan")]
        if short {
            self.pending = true;
        }
        self.wait.taken();
        self.owed = false;
        self.unshown = false;
        self.lost = false;
        let echo = self.take_echo(present);
        self.sent = Some(clock());
        // An overlay that changed leaves its old areas to the renderer.
        let gone = if self.overlay_sent.as_ref() == Some(&self.overlay) {
            Vec::new()
        } else {
            std::mem::take(&mut self.overlaid)
        };
        self.overlay_sent = Some(self.overlay.clone());
        Prepared::Job(Box::new(Job {
            key: key.clone(),
            generation: self.generation,
            drawing,
            token,
            snapshot,
            since,
            state,
            hook: hook.cloned(),
            overlay: self.overlay.clone(),
            orientation: self.orientation,
            gone,
            whole,
            echo,
            scroll: self.scroll,
            #[cfg(all(feature = "gpu", feature = "filters"))]
            tick: None,
            #[cfg(all(feature = "gpu", feature = "filters"))]
            floor: self.floor.as_ref().map(|(run, _)| *run),
            #[cfg(feature = "smooth-scroll")]
            slide: None,
            #[cfg(feature = "smooth-scroll")]
            slid_from: None,
        }))
    }

    /// Logs, once for each change, how the display shows a scroll under
    /// `auto`, `pan` or `copy`, as the buffer `token` lends says: by moving
    /// its window over a buffer taller than the screen, or by copying. A
    /// display that copies under `pan`, because its driver refused the pan,
    /// logs a warning, since the key asked for the pan; under `auto` the
    /// copy is one of the two ways the key allows, and the line is
    /// information.
    ///
    /// References:
    /// - ADR-1310 D6, "Where the driver allows it": vtium logs once when
    ///   the driver refuses an asked-for pan, and copies.
    #[cfg(feature = "scroll-pan")]
    fn tell_way(&mut self, token: &Token, video: &dyn Video) {
        let way = match self.scroll {
            ScrollDraw::Redraw => return,
            ScrollDraw::Copy => ScrollDraw::Copy,
            ScrollDraw::Auto | ScrollDraw::Pan if token.size() != token.screen() => ScrollDraw::Pan,
            ScrollDraw::Auto | ScrollDraw::Pan => ScrollDraw::Copy,
        };
        let told = (way, self.scroll);
        if self.told.replace(told) == Some(told) {
            return;
        }
        let name = video.name(self.id);
        match told {
            (ScrollDraw::Pan, _) => log::info!(
                "Display {name} scrolls by panning: its buffers are taller than the screen, and a scroll moves the part that the screen shows."
            ),
            (_, ScrollDraw::Pan) => {
                words::display_cannot_pan_because(&name, crate::log_to::warn(module_path!()))
            }
            _ => log::info!(
                "Display {name} scrolls by copying: vtium keeps the drawn lines in memory and copies the part that the screen shows."
            ),
        }
    }

    /// Asks the display for the buffers the view's way of drawing a scroll
    /// needs, once for each change of what it needs: a new renderer, as
    /// for a new font, needs a ring of another size, and a head that moves
    /// to the GPU path needs buffers the screen's size again. The display
    /// that cannot pan keeps buffers the screen's size, and the view then
    /// copies.
    ///
    /// References:
    /// - ADR-1310 D6, "Where the driver allows it": the pan, and the copy
    ///   where the driver refuses it.
    #[cfg(feature = "scroll-pan")]
    fn ask_buffers(&mut self, video: &mut dyn Video) {
        let Some(drawing) = &self.drawing else {
            return;
        };
        let wanted = tall_for(
            self.scroll,
            &drawing.renderer,
            (self.size, self.ring_margin),
            self.orientation,
        );
        if self.asked == Some(wanted) {
            return;
        }
        self.asked = Some(wanted);
        if let Err(e) = video.set_tall(self.id, wanted) {
            words::cannot_set_up_buffers(
                video.name(self.id),
                &e,
                crate::log_to::warn(module_path!()),
            );
        }
    }

    /// When the oldest key was sent whose echo the frame taken now carries:
    /// a key the term's output answered since this view's last frame was
    /// taken, or one whose echo the display still owes. The view then
    /// remembers the keys this frame answers.
    fn take_echo(&mut self, present: &impl Presenting) -> Option<Instant> {
        let seen = self.answered.replace(present.answered());
        let new = seen.and_then(|a| present.first_key_after(a));
        earliest(self.echo_owed.take(), new)
    }

    /// A job the render thread could not take: its token goes back to
    /// `video` unused, its drawing comes back, and the frame waits for the
    /// next draw.
    pub fn refused(&mut self, job: Job, video: &mut dyn Video) {
        video.give_back(job.token);
        if job.generation == self.generation {
            self.drawing = Some(job.drawing);
            self.since = job.since;
            self.pending = true;
            self.lost |= job.whole;
            self.overlaid.extend(job.gone);
            self.overlay_sent = None;
            self.echo_owed = earliest(self.echo_owed, job.echo);
            // the slide goes back to where it was before the frame's step,
            // as the age it drew from does, so the next frame counts the
            // same rows once
            #[cfg(feature = "smooth-scroll")]
            if let Some((slide, seen)) = job.slid_from {
                self.slide = slide;
                self.seen = seen;
                return;
            }
        }
        // the frame is not on its way, so no flip ends it
        #[cfg(feature = "smooth-scroll")]
        if let Some(slide) = &mut self.slide {
            slide.flipped();
        }
    }

    /// The swap: takes back the drawing of `composed` and gives its token
    /// back to `video` with the frame's damage, so the display presents
    /// the buffer the frame was drawn into. A frame composed with a drawing
    /// the view no longer uses goes back unshown, and so does one that
    /// comes back after the VT was let go (`awake` false), which the
    /// display drops.
    pub fn present(
        &mut self,
        composed: Composed,
        present: &mut impl Presenting,
        video: &mut dyn Video,
        awake: bool,
        clock: &dyn Fn() -> Instant,
    ) -> Presented {
        #[cfg(feature = "gpu")]
        let dropped = composed.dropped();
        let Composed {
            generation,
            mut drawing,
            token,
            #[cfg_attr(not(feature = "scroll-pan"), expect(unused_mut, reason = "no pan"))]
            mut damage,
            overlaid,
            panned,
            stats,
            echo,
            ..
        } = composed;
        if generation != self.generation {
            // A new renderer draws every buffer whole at first, so the
            // buffer the old one drew into needs no damage. The new
            // renderer's first frame carries the echo instead.
            video.give_back(token);
            self.echo_owed = earliest(self.echo_owed, echo);
            return Presented::default();
        }
        if !self.forgotten.is_empty() {
            drawing
                .renderer
                .forget_glyphs(&std::mem::take(&mut self.forgotten));
        }
        if !self.arrived.is_empty() {
            drawing
                .renderer
                .glyphs_changed(&std::mem::take(&mut self.arrived));
        }
        self.drawing = Some(drawing);
        #[cfg(feature = "gpu")]
        if dropped {
            // nothing was drawn into the buffer: it goes back unused, and
            // the next frame draws whole, the overlay with it
            video.give_back(token);
            self.lost = true;
            self.pending = true;
            self.overlay_sent = None;
            self.echo_owed = earliest(self.echo_owed, echo);
            return Presented::default();
        }
        self.overlaid = overlaid;
        if !awake {
            self.lost = true;
            self.drop_kept();
            let _ = video.swap(token, &damage);
            return Presented::default();
        }
        // Over the pan, the overlay's pixels lie where the window shows its
        // places, and the renderer counts a frame the display presents for
        // the overlay alone.
        #[cfg(feature = "scroll-pan")]
        if panned && let Some(d) = self.drawing.as_mut() {
            for r in &self.overlaid {
                damage.extend(
                    d.renderer
                        .pan_damage(render_rect(r))
                        .iter()
                        .map(display_rect),
                );
            }
        }
        #[cfg(not(feature = "scroll-pan"))]
        let _ = panned;
        // The frame is drawn over any frame the display kept, and goes out
        // in its place.
        let cost = Cost {
            cpu: stats.cpu,
            damage_px: stats.damage_px,
            misses: stats.misses,
            echo,
        }
        .with(self.kept.take());
        let queued = match video.swap(token, &damage) {
            Ok(Swapped::Frame) => true,
            Ok(Swapped::Nothing) => false,
            // The display keeps the frame and sends it when the flip ends:
            // nothing composes it again.
            Err(SwapError::Busy) => {
                self.kept = Some(cost);
                false
            }
            // The display draws the frame whole once it is ready again,
            // and that frame carries the echo.
            Err(SwapError::Dropped) => {
                self.pending = true;
                self.echo_owed = earliest(self.echo_owed, cost.echo);
                false
            }
            Err(SwapError::Off) => false,
            Err(SwapError::Failed(e)) => {
                words::cannot_swap_display(
                    video.name(self.id),
                    &e,
                    crate::log_to::warn(module_path!()),
                );
                false
            }
        };
        if queued {
            present.echoed(cost.echo, clock);
        }
        // A frame kept is counted when it goes out.
        if self.kept.is_none()
            && let Some(timer) = &mut self.timer
        {
            timer.frame(cost.cpu, queued, cost.damage_px, cost.misses);
        }
        let end = clock();
        let start = self.sent.take().unwrap_or(end);
        present.drawn(&mut self.wait, start, end, queued);
        Presented {
            queued,
            compose: if queued { cost.cpu } else { Default::default() },
        }
    }

    /// Lets go of the frame the display kept from a busy swap, which no
    /// longer shows what the view shows: the view lost its picture, as at
    /// a resize, a mode change, a wake-up after the VT came back or a
    /// switch to another screen, or the VT was let go. The frame is counted
    /// as a pass that presented nothing, and the next frame is drawn whole
    /// over it, so the display sends none of its damage on its own.
    fn drop_kept(&mut self) {
        if let Some(cost) = self.kept.take()
            && let Some(timer) = &mut self.timer
        {
            timer.frame(cost.cpu, false, cost.damage_px, cost.misses);
        }
    }

    /// Sends the frame the display kept from a busy swap, once the flip it
    /// waited for has ended, so a draw that composes no newer frame shows
    /// it without composing it again. A frame that is still waiting stays
    /// kept, and so does one while a newer frame is composing, which is
    /// drawn over it and carries it. A commit that sends nothing leaves a
    /// draw pending, so the swap of that draw sends whatever the display
    /// still holds and no frame is lost. A kept frame that carries a key's echo
    /// presents the echo when the commit sends it, which `present` records.
    pub fn send_kept(&mut self, present: &mut impl Presenting, video: &mut dyn Video) -> Presented {
        if self.lost {
            self.drop_kept();
        }
        let Some(cost) = self.kept else {
            return Presented::default();
        };
        if self.away() || video.is_flipping(self.id) {
            return Presented::default();
        }
        let queued = match video.commit(self.id) {
            Ok(Swapped::Frame) => true,
            // The display still waits, as for the vblank after a commit the
            // card refused as busy.
            Err(SwapError::Busy) => return Presented::default(),
            Ok(Swapped::Nothing) | Err(SwapError::Off | SwapError::Dropped) => false,
            Err(SwapError::Failed(e)) => {
                words::cannot_swap_display(
                    video.name(self.id),
                    &e,
                    crate::log_to::warn(module_path!()),
                );
                false
            }
        };
        self.kept = None;
        self.pending |= !queued;
        if queued {
            let clock = present.clock();
            present.echoed(cost.echo, &*clock);
        }
        if let Some(timer) = &mut self.timer {
            timer.frame(cost.cpu, queued, cost.damage_px, cost.misses);
        }
        Presented {
            queued,
            compose: if queued { cost.cpu } else { Default::default() },
        }
    }

    /// Draws `present` into the buffer `video` lends and presents it at once,
    /// the frame composed on the calling thread: [`View::prepare`],
    /// [`Job::compose`] and [`View::present`] in a row. Returns whether a
    /// frame was queued.
    pub fn draw(
        &mut self,
        present: &mut impl Presenting,
        video: &mut dyn Video,
        state: &DrawState,
        clock: &dyn Fn() -> Instant,
    ) -> bool {
        let key = (PathBuf::new(), self.id);
        match self.prepare(&key, present, video, state, None, clock) {
            Prepared::Job(job) => {
                self.present(job.compose(None), present, video, true, clock)
                    .queued
            }
            Prepared::Later | Prepared::Nothing => false,
        }
    }
}

/// The earlier of two send times, either of which may be missing.
fn earliest(a: Option<Instant>, b: Option<Instant>) -> Option<Instant> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// Why a display draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The child's output changed the screen: coalescing may wait.
    Output,
    /// A key, the blink, the pointer or a frame end: at once.
    Now,
}

#[cfg(all(test, feature = "scroll-pan"))]
mod pan_tests;

#[cfg(test)]
#[expect(
    clippy::arithmetic_side_effects,
    clippy::disallowed_methods,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test's sizes are small, its clock is the host's, and a test fails by panicking"
)]
mod tests;
mod words;
