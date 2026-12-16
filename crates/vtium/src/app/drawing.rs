//! The render threads and the frames: each head's painter, the frames the
//! loop takes from each display, the GPU path and the fallback to the CPU,
//! and the render timer's log lines.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

use vtium_platform::display::{DisplayId, Dpms};
use vtium_render::{DrawState, Orientation};

use crate::config::keys;
use crate::head::Head;
use crate::head::view::{Prepared, ScrollDraw, View};
use crate::osd::{self, Osd};
use crate::painter::{Note, Painter};
use crate::video::Video;

use super::words;
use super::{App, BRIEF_NEVER, after, scale};

/// How a head draws on its displays, as [`App::layout_of`] records it for
/// [`App::layout_moved`] to compare with after a layout: the head's grid,
/// and the character cell and the orientation of each display.
pub(super) struct Layout {
    grid: (usize, usize),
    displays: Vec<((PathBuf, DisplayId), vtium_font::Cell, Orientation)>,
}

impl App {
    /// How head `h` draws on each of its displays now.
    pub(super) fn layout_of(&self, h: usize) -> Layout {
        let Some(head) = self.heads.get(h) else {
            return Layout {
                grid: (0, 0),
                displays: Vec::new(),
            };
        };
        Layout {
            grid: head.grid,
            displays: head
                .views
                .iter()
                .map(|(key, view)| (key.clone(), view.cell(), view.orientation))
                .collect(),
        }
    }

    /// Logs the display line again for each display in `before` that head
    /// `h` now draws differently: on another grid, in another character
    /// cell, turned another way, or with other pixels left over. A new mode
    /// can keep the grid and the cell and still change the pixels left
    /// over, as 1366×768 and 1360×768 both hold 170×48 cells of 8×16. A
    /// display that left the head logs nothing, and one that joined it logs
    /// its own line. So after a turn, a new mode, a display that comes or
    /// goes, or a change of font or size, the log says how each display
    /// draws now. Each display in `before` that the head still draws is
    /// judged again by the rule checker, moved or not, since its size, its
    /// turn and the font can each change what the rules find: the log says
    /// each finding it has not said for the display yet. While the head's
    /// render thread has not yet said which path draws it, vtium logs
    /// nothing here, since every display line of the head, and the findings
    /// after it, follow once the thread has said so.
    ///
    /// References:
    /// - ADR-1303 D10: the display line names the path that draws the display.
    /// - ADR-1310 D12, "vtium logs it": the line on the pixels left over, again at a mode change.
    /// - ADR-1301 D8: vtium checks the font set it draws against each display it reads, and logs each finding once.
    pub(super) fn layout_moved(&self, h: usize, before: &Layout) {
        let Some((head, path)) = self.told_path(h) else {
            return;
        };
        let regrid = head.grid != before.grid;
        for (key, cell, orientation) in &before.displays {
            let Some(view) = head.views.get(key) else {
                continue;
            };
            let fit = view.fit_changed();
            let Some(video) = self.videos.get(&key.0) else {
                continue;
            };
            let name = video.name(key.1);
            if regrid || fit.is_some() || view.cell() != *cell || view.orientation != *orientation {
                display_line_fit(&name, video.backend(), path, view, fit);
            }
            rule_lines(head, &name, view);
        }
    }

    /// Logs the display line again for each of head `h`'s displays,
    /// whether or not the last layout moved it. A font set's cell that
    /// comes after the wait is logged by the cell or the strike the font
    /// gives, which is not always the cell a display draws in: Terminus's
    /// 16x32 strike draws in a 16x40 cell at 40 pixels, the cell the
    /// built-in font drew in while the console waited. So the display line
    /// follows the late answer's line and names the cell each display
    /// draws in from the next frame, as it follows the line of an answer
    /// that came in time. While the head's render thread has not yet said
    /// which path draws it, vtium logs nothing here, as
    /// [`App::layout_moved`] does not.
    ///
    /// References:
    /// - ADR-1200 D17: an answer that comes after the wait, and its line.
    /// - ADR-1303 D10: the display line names the path that draws the display.
    pub(super) fn layout_told(&self, h: usize) {
        let Some((head, _)) = self.told_path(h) else {
            return;
        };
        display_lines(head, &self.videos);
    }

    /// Head `h` and the path that draws it, once its render thread has
    /// said which path that is, or the loop draws it.
    fn told_path(&self, h: usize) -> Option<(&Head, crate::painter::Path)> {
        let head = self.heads.get(h)?;
        let path = match &head.painter {
            Some(p) if !p.known() => return None,
            Some(p) => p.path(),
            None => crate::painter::Path::default(),
        };
        Some((head, path))
    }

    /// What `render-timer` asks for: whether the console writes each
    /// display's figures to the log, and whether it draws them on screen.
    /// The figures describe the state of the system, which `osd = silent`
    /// hides from whoever is at the screen, so under `silent` they go to
    /// the log alone, or nowhere under `render-timer = osd`.
    ///
    /// References:
    /// - ADR-1401 D5, "The key `osd` and the render timer".
    pub(super) fn render_timer(&self) -> (bool, bool) {
        let (log, screen) = match self.config.text(&keys::RENDER_TIMER) {
            Some("log") => (true, false),
            Some("osd") => (false, true),
            Some("both") => (true, true),
            _ => (false, false),
        };
        (log, screen && !self.osd.silent())
    }

    /// Whether the console measures each display's frames, for the log,
    /// the screen or both.
    pub(super) fn measure(&self) -> bool {
        let (log, osd) = self.render_timer();
        log || osd
    }

    pub(super) fn draw(&mut self, now: Instant) {
        self.osd(now);
        self.notice_cycle(now);
        for h in 0..self.heads.len() {
            self.painter(h);
        }
        let App {
            heads,
            videos,
            clock,
            ..
        } = self;
        for head in heads.iter_mut() {
            draw_head(head, videos, &**clock, now);
        }
    }

    /// Each head's on-screen display for this turn's frames (ADR-1401 D5):
    /// under `osd = full` it shows after a change to the shown console or
    /// the number of consoles once the head's sessions have started, which
    /// `minimal`'s dot does not draw. It shows for `osd-timeout` from the
    /// first frame that draws it, or always under `never`.
    fn osd(&mut self, now: Instant) {
        let Osd { mode, timeout } = self.osd;
        let draws = self.osd.draws_status();
        let changes = mode == osd::Mode::Full && self.osd.shows_on_change();
        // the notice screen is no head, and shows no status
        for (h, head) in self
            .heads
            .iter_mut()
            .enumerate()
            .filter(|(_, h)| !h.notice_only)
        {
            // A head opens its other consoles as it starts, which is no
            // change to show.
            let seen = head
                .started()
                .then(|| (head.console.id, head.console_count()));
            let was = std::mem::replace(&mut head.osd_seen, seen);
            if changes && was.is_some_and(|was| Some(was) != seen) {
                head.show_osd();
            }
            let shown = draws && (timeout.is_none() || head.osd_shown);
            if let Some(time) = timeout.filter(|_| shown && head.osd_due.is_none())
                && !head.views.is_empty()
            {
                head.osd_due = Some(after(now, time));
            }
            let active = self.focus == Some(h);
            let mark = (shown && mode == osd::Mode::Minimal).then_some(if active {
                vtium_render::Mark::Focus
            } else {
                vtium_render::Mark::NoFocus
            });
            let full = (shown && mode == osd::Mode::Full).then(|| {
                let at = head.shown_console().saturating_add(1);
                crate::notice::words::osd_line(active, head.name(), at, head.console_count())
            });
            // The brief line answers one press at a cap: for `osd-timeout`,
            // or 3 s under `never`, from its first frame, in place of the
            // full line. [`Head::show_brief`] sets none under `off` or
            // `silent`.
            head.arm_brief(after(now, timeout.unwrap_or(BRIEF_NEVER)));
            let status = head.brief().map(str::to_owned).or(full);
            if head.mark != mark || head.status != status {
                head.mark = mark;
                head.status = status;
                head.draw_now = true;
            }
        }
    }

    /// Lets go of every head's render thread at once, as at a head file
    /// reload and at vtium's exit: heads whose GPU driver hangs hold the loop
    /// [`crate::painter::LET_GO_MS`] in all (ADR-1303 D9).
    pub(super) fn let_go_of_painters(&mut self) {
        let clock = Rc::clone(&self.clock);
        crate::painter::let_go(
            self.heads.iter_mut().filter_map(|h| h.painter.take()),
            &*clock,
        );
    }

    /// Starts head `h`'s render thread at its first frame (ADR-1401 D2),
    /// with a wake-up into the loop for each frame it composes. One that
    /// cannot start is logged once, and the loop composes the head's
    /// frames.
    pub(super) fn painter(&mut self, h: usize) {
        let Some(head) = self.heads.get(h) else {
            return;
        };
        if head.painter.is_some() || head.painter_refused || head.views.is_empty() {
            return;
        }
        let gpu = self.gpu_source(h).unwrap_or_else(|why| {
            log::warn!("{why}");
            None
        });
        let Some(head) = self.heads.get(h) else {
            return;
        };
        let started = vtium_platform::calloop::ping::make_ping()
            .map_err(|e| words::cannot_make_wake_up(&e))
            .and_then(|(ping, source)| {
                self.handle
                    .insert_source(source, |(), (), _: &mut App| {})
                    .map_err(|e| words::cannot_watch_wake_up(&e))?;
                Painter::start(head.name(), gpu, move || ping.ping()).map_err(|e| e.to_string())
            });
        let Some(head) = self.heads.get_mut(h) else {
            return;
        };
        match started {
            Ok(painter) => head.painter = Some(painter),
            Err(why) => {
                words::head_render_thread_cannot(
                    head.name(),
                    &why,
                    crate::log_to::warn(module_path!()),
                );
                head.painter_refused = true;
                // The head draws on the CPU path, which a vtlook that
                // requires the GPU path does not accept.
                #[cfg(feature = "filters")]
                self.give_colors_again(h);
            }
        }
    }

    /// Where head `h`'s render thread makes its GL context: nowhere unless
    /// `hwaccel` is on in a build with `gpu`; a test's GPU where one is
    /// set; else the render node of the card that drives the head's first
    /// display. A card with no render node, such as a framebuffer, leaves
    /// the head on the CPU path, and the error is the line that says so,
    /// for the caller that starts the render thread to log once. The
    /// function itself logs nothing, so a check that only asks which path
    /// the head draws on can call it as often as it needs.
    ///
    /// References:
    /// - ADR-1303 D9: `hwaccel` and the `gpu` feature decide whether a head draws on the GPU path.
    pub(super) fn gpu_source(&self, h: usize) -> Result<Option<crate::painter::GpuSource>, String> {
        if !self.config.switch(&keys::HWACCEL) || !cfg!(feature = "gpu") {
            return Ok(None);
        }
        if let Some(source) = &self.gpu_source {
            return Ok(Some(source.clone()));
        }
        let Some(head) = self.heads.get(h) else {
            return Ok(None);
        };
        let Some((node, _)) = head.views.keys().next() else {
            return Ok(None);
        };
        #[cfg(feature = "gpu")]
        return match vtium_platform::gpu::render_node(node) {
            Ok(render) => Ok(Some(crate::painter::GpuSource::RenderNode(render))),
            Err(e) => Err(words::head_has_render_node(head.name(), node.display(), &e)),
        };
        #[cfg(not(feature = "gpu"))]
        {
            let _ = node;
            Ok(None)
        }
    }

    /// Takes the frames each head's render thread composed: each display
    /// gets its drawing back and, while the VT is ours and awake, shows
    /// its frame.
    pub(super) fn frames(&mut self, now: Instant) {
        // whether each head draws on the GPU path, as its vtlook judges it
        #[cfg(feature = "filters")]
        let on_gpu: Vec<bool> = (0..self.heads.len())
            .map(|h| self.draws_on_gpu(h))
            .collect();
        let App {
            heads,
            videos,
            clock,
            awake,
            ..
        } = self;
        let mut moved = Vec::new();
        for (h, head) in heads.iter_mut().enumerate() {
            let Some(painter) = &mut head.painter else {
                continue;
            };
            let path = |p: &Painter| (p.known(), p.path());
            let before = path(painter);
            let frames = painter.take();
            let notes = painter.take_notes();
            // the render thread told the loop which path draws the head
            if painter.take_known() {
                display_lines(head, videos);
            }
            gpu_notes(head, videos, notes);
            for mut composed in frames {
                #[cfg(all(feature = "gpu", feature = "filters"))]
                let composed_key = composed.key.clone();
                if let Some(why) = composed.left_gpu.take() {
                    left_gpu(head, videos, &why);
                }
                if let Some(why) = composed.refused_gpu.take() {
                    refused_gpu_display(head, videos, &composed.key, &why);
                }
                if composed.back_on_gpu {
                    back_on_gpu(head, videos);
                }
                let (Some(view), Some(video)) = (
                    head.views.get_mut(&composed.key),
                    videos.get_mut(&composed.key.0),
                ) else {
                    continue;
                };
                if let Some(why) = composed.failed_gpu.take() {
                    failed_gpu_frame(
                        view,
                        video.as_ref(),
                        composed.key.1,
                        &why,
                        composed.dropped(),
                    );
                }
                #[cfg(feature = "gpu")]
                if let Some(why) = composed.unimported.take() {
                    unimported(view, video.as_ref(), composed.key.1, &why);
                }
                #[cfg(feature = "gpu")]
                if let Some(straight) = composed.straight {
                    tell_straight(view, video.as_ref(), composed.key.1, straight);
                }
                // The display's pipeline says whether it draws on the
                // clock: a chain it dropped draws the built-in vtlook and
                // stops asking for clock frames.
                #[cfg(all(feature = "gpu", feature = "filters"))]
                view.set_clocked(composed.clocked);
                // A display that missed its frame-rate floor draws the
                // built-in vtlook from its next frame.
                #[cfg(all(feature = "gpu", feature = "filters"))]
                let missed = match composed.floor.take() {
                    Some((number, judged)) => floor_judged(view, number, &judged),
                    None => false,
                };
                let shown = view.present(
                    composed,
                    &mut head.console.session.present(),
                    video.as_mut(),
                    *awake,
                    &**clock,
                );
                if shown.queued {
                    head.figures.frame(shown.compose, now);
                }
                #[cfg(all(feature = "gpu", feature = "filters"))]
                if missed {
                    head.draw_now = true;
                }
                // A frame that queued no flip and that the display does not
                // keep for later gets no flip event, so the frame clock
                // stops waiting for one.
                #[cfg(all(feature = "gpu", feature = "filters"))]
                if !shown.queued && !view.keeps_frame() {
                    head.frame_clock.flipped(composed_key.clone());
                }
            }
            if head.painter.as_ref().map(path) != Some(before) {
                moved.push(h);
            }
        }
        // A head that moved between the GPU path and the CPU path, as its
        // vtlook judges it, has its displays checked against the `gpu`
        // requirement of its vtlook. Its render thread's first word on
        // which path draws it moves nothing when the path is the one the
        // head was judged on, so the displays' floors are not measured
        // again.
        #[cfg(feature = "filters")]
        for h in moved {
            if on_gpu.get(h) != Some(&self.draws_on_gpu(h)) {
                self.give_colors_again(h);
            }
        }
        #[cfg(not(feature = "filters"))]
        let _ = moved;
    }
}

/// Takes into `view` the answer `judged` to its frame-rate floor's run
/// numbered `number`, and logs the line for a display that missed its
/// floor. Gives whether the display missed, so that it draws the built-in
/// vtlook at once.
///
/// References:
/// - ADR-1304 D16: one log line names the display, the measured rate and the floor, and the display's miss is not an error.
#[cfg(all(feature = "gpu", feature = "filters"))]
fn floor_judged(
    view: &mut crate::head::view::View,
    number: u64,
    judged: &vtium_render::gpu::measure::Judged,
) -> bool {
    match view.floor_judged(number, judged) {
        Some(said) => {
            log::info!(target: "look", "{said}");
            true
        }
        None => {
            if let Some(measured) = judged.measured() {
                log::debug!(
                    target: "look",
                    "display {}: the vtlook's filters measured {} mHz at {}x{}",
                    view.id.0,
                    measured.millihertz(),
                    measured.size().width,
                    measured.size().height
                );
            }
            false
        }
    }
}

/// Draws each of `head`'s displays that something asks to: its render
/// thread composes the frame, or the loop where the thread could not
/// start.
fn draw_head(
    head: &mut Head,
    videos: &mut BTreeMap<PathBuf, Box<dyn Video>>,
    clock: &dyn Fn() -> Instant,
    now: Instant,
) {
    let state = head.draw_state();
    // each display draws its own label and render timer's line in the box
    let overlays: Vec<crate::head::view::Overlay> = head
        .views
        .iter()
        .map(|(k, v)| {
            let label = head.labels.get(k).map(|(text, _)| text.as_str());
            head.overlay(label, v.timer_line.as_deref())
        })
        .collect();
    // The notice screen's notice stays for as long as it is lit (D7).
    if head.has_notices()
        && head.notice_due.is_none()
        && !head.views.is_empty()
        && !head.notice_only
    {
        head.notice_due = Some(after(now, crate::head::NOTICE_SHOWN));
    }
    head.arm_kernel(now);
    let mut present = head.console.session.present();
    let frame_end = present.take_frame_end();
    let now_all = std::mem::take(&mut head.draw_now);
    let holding = present.held();
    let base = head.cell;
    // A head that holds a GPU path draws every scroll again, into buffers
    // the screen's size, even while a display holds it on the CPU path for
    // now: the GPU path then sees each frame, and takes the head back once
    // it can set the display up. Until its render thread says which path
    // draws it, each view keeps the way it has.
    let scroll = match &head.painter {
        Some(p) if !p.known() => None,
        Some(p) if p.may_hold_gpu() => Some(ScrollDraw::Redraw),
        _ => Some(head.scroll_draw),
    };
    // the displays the head's frame clock asks for a frame
    #[cfg(all(feature = "gpu", feature = "filters"))]
    let clock_asks = head.frame_clock.asks(now);
    // what the head gives each frame of a display that may slide, and
    // whether a display's lag changed, which maps the pointer again
    #[cfg(feature = "smooth-scroll")]
    let slide_input = crate::head::view::SlideInput {
        pacing: head.pacing,
        moves: head.view_moves,
        keys: present.keys(),
    };
    #[cfg(feature = "smooth-scroll")]
    let mut slid = false;
    for ((key, view), overlay) in head.views.iter_mut().zip(&overlays) {
        let Some(video) = videos.get_mut(&key.0) else {
            continue;
        };
        #[cfg(all(feature = "gpu", feature = "filters"))]
        let asked = now_all || clock_asks.contains(key);
        #[cfg(not(all(feature = "gpu", feature = "filters")))]
        let asked = now_all;
        // a display that slides asks for its next frame once its last
        // frame's flip completes
        #[cfg(feature = "smooth-scroll")]
        let asked = asked || view.slide_asks(now);
        let draws = view.draws(&present, video.as_ref(), asked, frame_end, holding, now);
        // A frame the display kept from a busy swap goes out once its flip
        // ends, unless this pass composes a newer frame, which is drawn
        // over it and carries it.
        if !draws || (holding && !view.lost) {
            let sent = view.send_kept(&mut present, video.as_mut());
            if sent.queued {
                head.figures.frame(sent.compose, now);
            }
        }
        if !draws {
            continue;
        }
        if holding && !view.lost {
            if !view.owed
                && let Some(t) = &mut view.timer
            {
                t.held();
            }
            view.owed = true;
            continue;
        }
        // The pointer is kept in the base cell's pixels; a display
        // drawing larger cells draws it where its own cells put it.
        let c = view.cell();
        let state = DrawState {
            pointer: state
                .pointer
                .map(|(x, y)| (scale(x, c.width, base.0), scale(y, c.height, base.1))),
            ..state
        };
        let hook = head.draw_hook.as_ref();
        view.overlay.clone_from(overlay);
        // a label of `identify` shows for its time from this, its first
        // frame
        if let Some((_, due @ None)) = head.labels.get_mut(key) {
            *due = Some(after(now, super::identify::LABEL_SHOWN));
        }
        if let Some(way) = scroll {
            view.scroll = way;
        }
        #[cfg(feature = "gpu")]
        ask_gpu_buffers(head.painter.as_ref(), view, video.as_mut(), key.1);
        // a display on the GPU path draws the row slot, which slides; a
        // head with no render thread draws on the CPU path
        #[cfg(all(feature = "gpu", feature = "smooth-scroll"))]
        if let Some(p) = head.painter.as_ref().filter(|p| p.known()) {
            view.set_row_slot(p.path() == crate::painter::Path::Gpu);
        }
        #[cfg_attr(
            not(any(feature = "smooth-scroll", all(feature = "gpu", feature = "filters"))),
            expect(unused_mut, reason = "no frame clock and no slide")
        )]
        let Prepared::Job(mut job) =
            view.prepare(key, &mut present, video.as_mut(), &state, hook, clock)
        else {
            continue;
        };
        #[cfg(feature = "smooth-scroll")]
        {
            slid |= view.slide_frame(&mut job, slide_input, now);
        }
        // Every frame of a display on the clock takes the clock's tick,
        // whatever asked for it.
        #[cfg(all(feature = "gpu", feature = "filters"))]
        if head.frame_clock.runs(key.clone()) {
            job.set_tick(head.frame_clock.take(key.clone(), now));
        }
        match &mut head.painter {
            Some(painter) => {
                if let Some(job) = painter.send(job) {
                    view.refused(*job, video.as_mut());
                    // the frame is not on its way, so no flip ends it
                    #[cfg(all(feature = "gpu", feature = "filters"))]
                    head.frame_clock.flipped(key.clone());
                }
            }
            None => {
                let composed = job.compose(None);
                let shown = view.present(composed, &mut present, video.as_mut(), true, clock);
                if shown.queued {
                    head.figures.frame(shown.compose, now);
                }
            }
        }
    }
    // The output after a synchronized update's end goes on once every
    // display that can draw has taken the finished frame. A display that
    // waits for its flip takes the frame at the flip's end. A display that
    // cannot take a frame by itself, such as one on a card handed to
    // another program, owes none.
    for (key, view) in &mut head.views {
        view.settle(videos.get(&key.0).map(|v| &**v));
    }
    present.finish(head.views.values().any(|v| v.unshown));
    // The pointer stays still while the text slides under it, so a frame
    // that changed the lag maps it again, and a hover follows the line
    // that slides under it.
    #[cfg(feature = "smooth-scroll")]
    if slid {
        head.slide_moved();
    }
}

/// Head `head`'s GPU path ended during the run, for `why`: it draws on the
/// CPU path until vtium restarts, which the log says once, with each of its
/// displays' lines again naming the path (ADR-1303 D9, D10).
fn left_gpu(head: &mut Head, videos: &BTreeMap<PathBuf, Box<dyn Video>>, why: &str) {
    words::head_gpu_path_failed(head.name(), why, crate::log_to::warn(module_path!()));
    let Some(painter) = &mut head.painter else {
        return;
    };
    painter.left_gpu();
    display_lines(head, videos);
}

/// The GPU path failed a frame of `view`, the display `id` of `video`,
/// for `why`, and the CPU path drew it instead, or, where the display lent
/// its own buffer, which only the GPU draws into, the frame was `dropped`
/// and the next is drawn whole (ADR-1303 D9). The log says so for the
/// display's first such frame, naming its connector, and is silent for the
/// rest.
fn failed_gpu_frame(view: &mut View, video: &dyn Video, id: DisplayId, why: &str, dropped: bool) {
    if view.gpu_failure_logged {
        return;
    }
    view.gpu_failure_logged = true;
    #[cfg(feature = "gpu")]
    if dropped {
        log::warn!("{}", crate::words::gpu_frame_dropped(&video.name(id), why));
        return;
    }
    #[cfg(not(feature = "gpu"))]
    let _ = dropped;
    words::display_frame_failed_gpu(video.name(id), why, crate::log_to::warn(module_path!()));
}

/// Asks the display `id` of `video`, which `view` draws, for the buffers
/// its head's path draws into, once for each change: buffers the GPU
/// draws into while `painter`'s head draws on the GPU path, so each frame
/// is drawn straight into the buffer shown, and buffers in memory while it
/// draws on the CPU path, whether held there for now or for the rest of
/// the run. Until the head's render thread says which path draws it, the
/// display keeps the buffers it has, and a frame on the path the thread
/// chooses draws into them or goes back undrawn. A 1-bit display, which only the CPU path draws, and a display whose
/// buffers the GPU path could not import keep buffers in memory. A device
/// that cannot make the buffers asked for keeps those it has, and each
/// token it lends says which it holds.
///
/// References:
/// - ADR-1401 D2, "The GPU path keeps no shadow either": the display's GBM buffers, which the render thread draws into.
/// - ADR-1303 D9: a head on the CPU path has its displays take dumb buffers through a modeset, and a buffer the render thread cannot import reaches its display through a staging copy.
#[cfg(feature = "gpu")]
fn ask_gpu_buffers(
    painter: Option<&Painter>,
    view: &mut View,
    video: &mut dyn Video,
    id: DisplayId,
) {
    if painter.is_some_and(|p| !p.known()) {
        return;
    }
    let on_gpu = painter.is_some_and(|p| p.path() == crate::painter::Path::Gpu);
    let want = on_gpu && view.depth() != vtium_render::Depth::One && !view.gpu_buffers_refused;
    if view.gpu_buffers_asked == Some(want) {
        return;
    }
    view.gpu_buffers_asked = Some(want);
    if let Err(e) = video.set_gpu_buffers(id, want) {
        log::warn!(
            "{}",
            crate::words::gpu_buffers_unchanged(&video.name(id), &e.to_string())
        );
    }
}

/// The GPU path cannot import the own buffers of `view`'s display, the
/// display `id` of `video`, for `why`: the display keeps buffers in
/// memory while the view lasts, which the next draw asks it for, and the
/// GPU path draws its frames through its staging copy (ADR-1303 D9). The
/// log says so.
#[cfg(feature = "gpu")]
fn unimported(view: &mut View, video: &dyn Video, id: DisplayId, why: &str) {
    view.gpu_buffers_refused = true;
    log::warn!("{}", crate::words::gpu_cannot_import(&video.name(id), why));
}

/// Logs that the GPU path draws `view`'s display, the display `id` of
/// `video`, straight into the buffers it shows, when it first does, and
/// that it draws through a copy again, when `straight` says it went back
/// to one.
#[cfg(feature = "gpu")]
fn tell_straight(view: &mut View, video: &dyn Video, id: DisplayId, straight: bool) {
    if view.told_straight == straight {
        return;
    }
    view.told_straight = straight;
    let name = video.name(id);
    if straight {
        log::info!(
            "Display {name} draws on the GPU straight into the buffers it shows, with no copy"
        );
    } else {
        log::info!("Display {name} draws on the GPU through a copy into the buffers it shows");
    }
}

/// Logs the GPU path's `notes` about the displays of `head`, each under
/// its display's connector, so that on a head of several displays the log
/// says which display a note is about, and at the note's level, followed
/// by its detail at debug. A note about a shader in Ghostty's dialect
/// starts with the shader's vtlook, its place among the vtlook's spatial
/// filters and its file.
fn gpu_notes(head: &Head, videos: &BTreeMap<PathBuf, Box<dyn Video>>, notes: Vec<Note>) {
    for note in notes {
        let (node, id) = &note.display;
        let name = videos.get(node).map(|v| v.name(*id)).unwrap_or_default();
        #[cfg(feature = "filters")]
        let about = note
            .shader
            .as_deref()
            .and_then(|shader| head.vtlook.about_shader(shader));
        #[cfg(not(feature = "filters"))]
        let about: Option<String> = None;
        let lines = std::iter::once((note.level, &note.text))
            .chain(note.detail.iter().map(|text| (log::Level::Debug, text)));
        for (level, text) in lines {
            let out = crate::log_to::at(level, module_path!());
            match &about {
                Some(about) => words::shader_on_display(about, head.name(), &name, text, out),
                None => words::head_display(head.name(), &name, text, out),
            }
        }
    }
}

/// The GPU path could not set up the display `key` of `head` at its size,
/// for `why`: the whole head draws on the CPU path until that display's
/// size changes or it leaves the head (ADR-1303 D9). The log says so once,
/// naming the display's connector, and gives each of the head's display
/// lines again, naming `cpu`.
fn refused_gpu_display(
    head: &mut Head,
    videos: &BTreeMap<PathBuf, Box<dyn Video>>,
    key: &(PathBuf, DisplayId),
    why: &str,
) {
    let name = videos
        .get(&key.0)
        .map(|v| v.name(key.1))
        .unwrap_or_default();
    let (w, h) = head.views.get(key).map(|v| v.size).unwrap_or_default();
    words::display_gpu_path_cannot(
        &name,
        w,
        h,
        why,
        head.name(),
        crate::log_to::warn(module_path!()),
    );
    if let Some(painter) = &mut head.painter {
        painter.hold_on_cpu(true);
    }
    display_lines(head, videos);
}

/// No display of `head` is at a size the GPU path could not set up any
/// more: the head draws on the GPU path again (ADR-1303 D9). The log says
/// so and gives each of the head's display lines again, naming the path
/// that draws it.
fn back_on_gpu(head: &mut Head, videos: &BTreeMap<PathBuf, Box<dyn Video>>) {
    log::info!(
        "display-group {}: the GPU path can set up each of its displays again: it draws on the GPU path",
        head.name()
    );
    if let Some(painter) = &mut head.painter {
        painter.hold_on_cpu(false);
    }
    display_lines(head, videos);
}

/// Each of `head`'s display lines, naming the path that draws each one
/// now (ADR-1303 D10).
fn display_lines(head: &Head, videos: &BTreeMap<PathBuf, Box<dyn Video>>) {
    let path = head.painter.as_ref().map(Painter::path).unwrap_or_default();
    for ((node, id), view) in &head.views {
        if let Some(video) = videos.get(node) {
            let name = video.name(*id);
            display_line(&name, video.backend(), path, view);
            rule_lines(head, &name, view);
        }
    }
}

/// The rule checker's findings on the font `head` draws on the display
/// named `name` that `view` draws, each logged once for the display: a
/// warning as a warning, and a note as information.
///
/// References:
/// - ADR-1301 D8: vtium logs each finding once.
pub(super) fn rule_lines(head: &Head, name: &str, view: &View) {
    for found in view.untold(head.rule_findings(name, view)) {
        match found.rule.severity {
            vtium_settings::rules::Severity::Warning => log::warn!("{}", found.text),
            vtium_settings::rules::Severity::Note => log::info!("{}", found.text),
        }
    }
}

/// The line vtium logs for `view`, a display it draws on a head on
/// `path`, naming the path that draws the display. When the display's
/// layout changed since the log last said, and it leaves pixels over on
/// either axis, an informational line follows that names the columns and
/// rows that fit and the pixels left over.
///
/// References:
/// - ADR-1303 D10: the display line names the path that draws the display.
/// - ADR-1310 D12, "vtium logs it": the line on the pixels left over, never a warning.
pub(super) fn display_line(name: &str, backend: &str, path: crate::painter::Path, view: &View) {
    display_line_fit(name, backend, path, view, view.fit_changed());
}

/// [`display_line`], with the columns and rows that fit given as `fit`
/// when they changed since the log last said, or `None` when they did not.
fn display_line_fit(
    name: &str,
    backend: &str,
    path: crate::painter::Path,
    view: &View,
    fit: Option<vtium_settings::fit::Fit>,
) {
    let cell = view.cell();
    log::info!(
        "Display {name} with backend [{backend}] text renderer [{}], cell size {}x{}",
        path.for_depth(view.depth()).name(),
        cell.width,
        cell.height
    );
    if let Some(line) = fit.and_then(|f| f.line(name)) {
        log::info!("{line}");
    }
}

/// Powers every display of `video` down.
pub(super) fn power_down(video: &mut dyn Video) {
    for id in video.displays() {
        if let Err(e) = video.set_dpms(id, Dpms::Off) {
            words::cannot_blank_display(&e, crate::log_to::warn(module_path!()));
        }
    }
}

/// The render timer's log text for a display, after the `terminal:`
/// target: the figures, then `display=NODE[ID]` (tier 3's `t3_bench.py`
/// reads each `key=value`).
pub fn render_timer_line(report: &vtium_render::Report, node: &Path, id: DisplayId) -> String {
    words::display_report(report, node.display(), id.0)
}

#[cfg(test)]
#[expect(
    clippy::arithmetic_side_effects,
    clippy::disallowed_methods,
    clippy::unwrap_used,
    reason = "a test's clock is the host's, and a test fails by panicking"
)]
mod rule_tests;

#[cfg(test)]
mod tests {
    use vtium_font::{Font, Unifont};
    use vtium_platform::display::DisplayId;
    use vtium_render::{Config as RenderConfig, Orientation};

    use super::display_line;
    use crate::app::App;
    use crate::font::DisplayFace;
    use crate::getty::tests::logged;
    use crate::head::view::View;
    use crate::pointer_file::Store as PointerFile;

    /// A view of unifont's 8×16 cell on a display of `size`, turned as
    /// `orientation` says.
    fn view(size: (u32, u32), orientation: Orientation) -> View {
        let face: DisplayFace = Box::new(Unifont::new(16));
        let config = RenderConfig {
            orientation,
            ..RenderConfig::default()
        };
        View::new(
            DisplayId(1),
            Font::new(face),
            size,
            None,
            config,
            false,
            PointerFile::default(),
        )
    }

    /// The lines on the pixels left over that the log wrote since the last
    /// call.
    fn fit_lines() -> Vec<String> {
        logged()
            .into_iter()
            .filter(|l| l.contains("left over"))
            .collect()
    }

    fn unifont() -> Font<DisplayFace> {
        let face: DisplayFace = Box::new(Unifont::new(16));
        Font::new(face)
    }

    // The display line is followed by one informational line whenever the
    // display's layout leaves pixels over: it names the axes that do not
    // divide evenly, with the cells that fit and the pixels left over. The
    // same layout logs nothing more, a display that divides evenly logs
    // nothing, and a change of size to one that leaves pixels over logs
    // again. A display turned on its side counts its rows along its width.
    // Every build logs the line, and so does a console with smooth
    // scrolling off.
    //
    // References:
    // - ADR-1310 D12, "vtium logs it": the line, once for each layout, on both axes.
    #[test]
    fn a_display_that_leaves_pixels_over_logs_them_once_for_each_layout() {
        let path = crate::painter::Path::default();
        let _ = logged();
        let mut v = view((1366, 768), Orientation::Normal);
        display_line("HDMI-A-1", "drm", path, &v);
        assert_eq!(
            fit_lines(),
            [
                "Display HDMI-A-1 is 1366×768 and holds 170 columns of 8 pixels, so 6 pixel columns are left over."
            ]
        );
        display_line("HDMI-A-1", "drm", path, &v);
        assert_eq!(
            fit_lines(),
            Vec::<String>::new(),
            "the same layout logs nothing more"
        );
        v.resize(unifont(), (1024, 768), RenderConfig::default());
        display_line("HDMI-A-1", "drm", path, &v);
        assert_eq!(fit_lines(), Vec::<String>::new(), "1024×768 divides evenly");
        v.resize(unifont(), (1366, 770), RenderConfig::default());
        display_line("HDMI-A-1", "drm", path, &v);
        assert_eq!(
            fit_lines(),
            [
                "Display HDMI-A-1 is 1366×770 and holds 170 columns of 8 pixels and 48 rows of 16 pixels, so 6 pixel columns and 2 pixel lines are left over."
            ]
        );
        let turned = view((770, 1366), Orientation::Right);
        display_line("DSI-1", "drm", path, &turned);
        assert_eq!(
            fit_lines(),
            [
                "Display DSI-1 is 770×1366 and holds 170 columns of 8 pixels and 48 rows of 16 pixels, so 6 pixel columns and 2 pixel lines are left over."
            ]
        );
    }

    // A new mode that keeps the head's grid and the display's cell still
    // logs the display line again when it changes the pixels left over.
    // With an 8×16 cell, 316×160 and 312×160 both hold 39 columns and 10
    // rows. At 312×160 the line says the display draws with nothing left
    // over, and back at 316×160 the line on the 4 pixel columns follows.
    //
    // References:
    // - ADR-1310 D12, "vtium logs it": the line again at a mode change.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        clippy::unwrap_used,
        reason = "a test's clock is the host's, and a test fails by panicking"
    )]
    fn a_new_mode_with_the_same_grid_logs_the_pixels_left_over_again() {
        use std::path::{Path, PathBuf};
        use std::time::Instant;

        use vtium_platform::display::Event;

        use crate::app::tests::{Still, no_fonts, seat, shown};

        // installs the log's capture before anything logs
        let _ = logged();
        let (_lp, mut app) = seat(None, no_fonts());
        let mut s = Still::new(&[(1, "A")]);
        s.size = (316, 160);
        app.add_video(PathBuf::from("/dev/mem0"), Box::new(s));
        shown(&mut app);
        // The display's first lines follow once the head's render thread
        // has told the loop which path draws it. The bound on the wait only
        // keeps the test from hanging when the thread never tells.
        let end = Instant::now() + std::time::Duration::from_secs(10);
        let mut first = Vec::new();
        while !first
            .iter()
            .any(|l: &String| l.starts_with("Display A is 316×160"))
            && Instant::now() < end
        {
            std::thread::yield_now();
            app.turn(Instant::now());
            first.extend(logged());
        }
        assert!(
            first.iter().any(|l| l.starts_with("Display A is 316×160")),
            "the display's first lines: {first:?}"
        );
        let grid = app.heads.first().map(|h| h.grid);
        assert_eq!(grid, Some((39, 10)), "316×160 in 8×16 cells");
        let moved = |app: &mut App, size| {
            let _ = logged();
            let video = app.videos.get_mut(Path::new("/dev/mem0")).unwrap();
            let s = video.as_any().downcast_mut::<Still>().unwrap();
            s.size = size;
            s.events.push(Event::Redraw(DisplayId(1)));
            app.turn(Instant::now());
            assert_eq!(app.heads.first().map(|h| h.grid), grid, "at {size:?}");
            logged()
                .into_iter()
                .filter(|l| l.contains(" with backend ") || l.contains("left over"))
                .collect::<Vec<_>>()
        };
        let line = "Display A with backend [still] text renderer [cpu], cell size 8x16";
        assert_eq!(
            moved(&mut app, (312, 160)),
            [line],
            "at 312×160 nothing is left over"
        );
        assert_eq!(
            moved(&mut app, (316, 160)),
            [
                line,
                "Display A is 316×160 and holds 39 columns of 8 pixels, so 4 pixel columns are left over."
            ]
        );
    }
}
