//! The start set on a booted console: once a display has shown its first
//! frame, the loop makes the glyphs of the start set while the display has
//! nothing to draw, and a TUI started afterwards draws its first frame from
//! the glyph cache (vtium/vtium#471).
//!
//! The TUI is `vtium-config tui`'s first screen, the Flow tab, at 100 by
//! 30 cells: `tests/fixtures/tui-first-screen-100x30.bin` holds every byte
//! the TUI wrote to reach it. The bytes were captured on a pty at 100x30,
//! as `crates/vtium-config/tests/tui_pty.rs` runs the TUI against its
//! fixture's configuration, until the screen showed the action bar's
//! `[q] Quit`; the host's name in the top row was replaced by `host1`.
//! The test writes them into the console's terminal, as the pty's output
//! does, and counts the glyphs the frame that shows them draws from the
//! font, as the render timer counts them.
//!
//! The seat draws in the built-in font, 8 by 16 pixels a cell, on a display
//! in memory of 800 by 480 pixels, so the console's grid is the TUI's.

use std::any::Any;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use vtium::app::App;
use vtium::config;
use vtium::font::Sources;
use vtium::video::Video;
use vtium_platform::display::{
    DisplayId, Dpms, Event, Memory as Shared, Rect, SwapError, Swapped, Token,
};
use vtium_platform::event_loop::Loop;
use vtium_platform::vt::FakeVt;

const ID: DisplayId = DisplayId(3);

/// The TUI's first screen, as it wrote it.
const TUI: &[u8] = include_bytes!("fixtures/tui-first-screen-100x30.bin");

/// How long a wait on a state another thread or process brings may run
/// before the test fails: only a bound, since each wait ends at the state
/// it waits for.
const BOUND: Duration = Duration::from_secs(60);

/// The real time, which bounds every wait.
#[expect(
    clippy::disallowed_methods,
    reason = "a wait on the render thread and the program is bounded in real time"
)]
fn now() -> Instant {
    Instant::now()
}

/// A display in memory with two buffers, which it lends in turn, each as
/// old as the frames drawn since it was last drawn into. A swap with
/// damage shows the frame at once and reports its flip.
struct Display {
    size: (u32, u32),
    buffers: [Arc<Mutex<Vec<u8>>>; 2],
    drawn: [Option<u32>; 2],
    back: usize,
    frames: u32,
    lent: bool,
    awake: bool,
    events: Vec<Event>,
}

impl Display {
    fn new(size: (u32, u32)) -> Display {
        let len = usize::try_from(size.0 * size.1 * 4).expect("a display's bytes");
        Display {
            size,
            buffers: [
                Arc::new(Mutex::new(vec![0; len])),
                Arc::new(Mutex::new(vec![0; len])),
            ],
            drawn: [None; 2],
            back: 0,
            frames: 0,
            lent: false,
            awake: false,
            events: Vec::new(),
        }
    }
}

impl Video for Display {
    fn backend(&self) -> &'static str {
        "memory"
    }
    fn events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }
    fn displays(&self) -> Vec<DisplayId> {
        if self.awake { vec![ID] } else { Vec::new() }
    }
    fn name(&self, _: DisplayId) -> String {
        "MEM-1".into()
    }
    fn size(&self, _: DisplayId) -> Option<(u32, u32)> {
        Some(self.size)
    }
    fn refresh_mhz(&self, _: DisplayId) -> Option<u32> {
        Some(60_000)
    }
    fn dpi(&self, _: DisplayId) -> Option<(f64, f64)> {
        Some((72.0, 72.0))
    }
    fn lend(&mut self, id: DisplayId) -> Option<Token> {
        if !self.ready_for_frame(id) {
            return None;
        }
        self.lent = true;
        let age = self.drawn[self.back].map_or(0, |d| self.frames - d + 1);
        let memory: Arc<Shared> = self.buffers[self.back].clone();
        Some(Token::new(id, self.size, self.size.0 * 4, age, memory))
    }
    fn give_back(&mut self, _: Token) {
        self.lent = false;
    }
    fn swap(&mut self, token: Token, damage: &[Rect]) -> Result<Swapped, SwapError> {
        self.lent = false;
        drop(token);
        if damage.is_empty() {
            return Ok(Swapped::Nothing);
        }
        self.frames += 1;
        self.drawn[self.back] = Some(self.frames);
        self.back = 1 - self.back;
        self.events.push(Event::Flipped(ID));
        Ok(Swapped::Frame)
    }
    fn is_flipping(&self, _: DisplayId) -> bool {
        false
    }
    fn ready_for_frame(&self, _: DisplayId) -> bool {
        self.awake && !self.lent
    }
    fn set_dpms(&mut self, _: DisplayId, _: Dpms) -> io::Result<()> {
        Ok(())
    }
    fn sleep(&mut self) {
        self.awake = false;
        self.events.push(Event::Asleep);
    }
    fn wake_up(&mut self) -> io::Result<()> {
        let first = !self.awake && self.frames == 0;
        self.awake = true;
        self.drawn = [None; 2];
        self.events.push(if first {
            Event::Added(ID)
        } else {
            Event::Redraw(ID)
        });
        self.events.push(Event::Awake);
        Ok(())
    }
    fn unblank(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn input(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn hotplug(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}

/// The program on the pty: it reads the terminal's answers to the TUI's
/// queries and shows nothing of them, and says it is ready.
const QUIET: &str = "stty raw -echo; printf ready; exec cat >/dev/null";

/// The seat and its loop, and on the GPU path the test's GPU, which
/// counts the frames it draws.
struct Seat {
    lp: Loop<App>,
    app: App,
    #[cfg(feature = "gpu")]
    gpu: Option<Arc<vtium::painter::TestGpu>>,
}

impl Seat {
    /// The seat on the fake VT, drawing the built-in font on a display of
    /// 800 by 480 pixels with the render timer on, once its program is
    /// ready and its first frame is shown: on the CPU path, or with `gpu`
    /// on the GPU path through Mesa's llvmpipe.
    fn new(gpu: bool) -> Seat {
        let options: &[&str] = if gpu { &["--hwaccel"] } else { &[] };
        let args: Vec<OsString> = ["--font-size=16", "--render-timer=log"]
            .iter()
            .chain(options)
            .chain(&["--login", "--", "/bin/sh", "-c", QUIET])
            .map(OsString::from)
            .collect();
        let loaded = config::load(&args, &mut |_: &Path| Ok(None));
        let lp: Loop<App> = Loop::new().expect("a loop");
        let env = vec![(OsString::from("PATH"), OsString::from("/usr/bin:/bin"))];
        let clock: vtium::term::Clock = Rc::new(now);
        let mut app = App::new(
            loaded.config,
            Box::new(FakeVt::new()),
            lp.handle(),
            clock,
            env,
        );
        app.set_font_sources(Sources {
            frits: PathBuf::from("/nonexistent/vtium-test-frits"),
            trust: vtium::font::trust(),
            helper: None,
            vconsole_conf: PathBuf::from("/dev/null"),
            kernel_cmdline: PathBuf::from("/dev/null"),
        });
        #[cfg(feature = "gpu")]
        let gpu = gpu.then(|| Arc::new(vtium::painter::TestGpu::default()));
        #[cfg(feature = "gpu")]
        if let Some(gpu) = &gpu {
            app.set_gpu_source(vtium::painter::GpuSource::Test(Arc::clone(gpu)));
        }
        #[cfg(not(feature = "gpu"))]
        assert!(!gpu, "a build without gpu has no GPU path");
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Display::new((800, 480))),
        );
        app.vt.activate().expect("the fake VT");
        app.start();
        app.turn(now());
        let mut seat = Seat {
            lp,
            app,
            #[cfg(feature = "gpu")]
            gpu,
        };
        assert!(
            seat.until(|a| a.screen_text().iter().any(|l| l.contains("ready"))),
            "the program is ready: {:?}",
            seat.app.screen_text()
        );
        seat
    }

    /// Turns the loop as `main` does until `done` holds, at most
    /// [`BOUND`].
    fn until(&mut self, mut done: impl FnMut(&App) -> bool) -> bool {
        let end = now() + BOUND;
        while now() < end {
            if done(&self.app) {
                return true;
            }
            let wait = self
                .app
                .next_wake(now())
                .unwrap_or(Duration::from_millis(20))
                .min(Duration::from_millis(20));
            self.lp
                .dispatch(Some(wait), &mut self.app)
                .expect("dispatch");
            self.app.turn(now());
        }
        done(&self.app)
    }

    /// Turns the loop until no frame is composing.
    fn settle(&mut self) {
        assert!(
            self.until(|a| a.heads().iter().all(|h| h.frames_out() == 0)),
            "no frame composing"
        );
        self.app.turn(now());
    }

    /// Writes `bytes` into the console's terminal as the pty's output
    /// does, and turns the loop until the frame that shows them is drawn.
    fn show(&mut self, bytes: &[u8]) {
        let term = self.app.term_mut().expect("a shown head");
        let mut rest = bytes;
        while !rest.is_empty() {
            let taken = term.terminal.input(rest);
            assert!(taken > 0, "the terminal takes the output");
            rest = &rest[taken..];
        }
        term.changed = true;
        self.app.turn(now());
        self.settle();
    }

    /// Shows the TUI's first screen and gives the glyphs its frames drew
    /// from the font.
    fn tui(&mut self) -> u32 {
        self.app.take_glyph_misses();
        #[cfg(feature = "gpu")]
        let drawn = |s: &Seat| {
            s.gpu
                .as_ref()
                .map(|g| g.drawn.load(std::sync::atomic::Ordering::SeqCst))
        };
        #[cfg(feature = "gpu")]
        let before = drawn(self);
        self.show(TUI);
        #[cfg(feature = "gpu")]
        assert!(
            drawn(self) > before || before.is_none(),
            "the TUI's frame was drawn on the GPU path"
        );
        assert!(
            self.app
                .screen_text()
                .iter()
                .any(|l| l.contains("[q] Quit")),
            "the TUI's screen shows: {:?}",
            self.app.screen_text()
        );
        self.app.take_glyph_misses()
    }
}

impl Drop for Seat {
    /// Waits for the render threads the seat went on without, so none is
    /// still running when the test binary exits.
    fn drop(&mut self) {
        let _ = vtium::painter::wait_for_left(BOUND, &now);
    }
}

/// A TUI started once the console has made the start set draws no glyph of
/// its first screen from the font but the two it lacks: every box-drawing,
/// block and arrow character, the geometric shapes the built-in font holds
/// and the bold text are in the set. The built-in font, which the seat
/// draws in, lacks ▶ and ▾, so the frame draws each as the hollow box,
/// which the set does not make.
///
/// References:
/// - ADR-1204 D1: the built-in font's list, and the hollow box for every
///   other character.
fn a_tui_after_the_start_set_draws_its_first_frame_from_the_cache(mut seat: Seat) {
    assert!(
        seat.until(App::start_glyphs_done),
        "the display made the start set after its first frame"
    );
    seat.settle();
    assert!(
        !vtium_font::set::own::holds('\u{25b6}') && !vtium_font::set::own::holds('\u{25be}'),
        "the built-in font lacks ▶ and ▾"
    );
    assert_eq!(
        seat.tui(),
        2,
        "the TUI's first frame drew glyphs from the font other than ▶ and ▾"
    );
}

// A TUI started a second after the console finds the glyphs of its first
// screen made, on the CPU path.
#[test]
fn a_tui_after_the_start_set_draws_no_glyph_from_the_font() {
    a_tui_after_the_start_set_draws_its_first_frame_from_the_cache(Seat::new(false));
}

// The same on the GPU path, which takes each glyph the CPU path made in
// place of asking the font for it.
#[cfg(feature = "gpu")]
#[test]
fn on_the_gpu_path_a_tui_after_the_start_set_draws_no_glyph_from_the_font() {
    a_tui_after_the_start_set_draws_its_first_frame_from_the_cache(Seat::new(true));
}

// The set is made once for the display: the frames and the turns after it
// make none of it again, and the loop goes back to waiting for its events.
#[test]
fn the_start_set_is_made_once() {
    let mut seat = Seat::new(false);
    assert!(seat.until(App::start_glyphs_done), "the set is made");
    seat.settle();
    let made = seat.app.start_glyphs_drawn();
    assert!(
        made.iter().all(|m| m.is_some_and(|n| n > 0)),
        "each display made the set: {made:?}"
    );
    for k in 0..5 {
        seat.show(format!("\x1b[2J\x1b[Hframe {k} \u{2500}\u{2502}\u{2588}").as_bytes());
        assert!(seat.until(App::start_glyphs_done), "nothing is owed");
    }
    seat.show(TUI);
    assert_eq!(
        seat.app.start_glyphs_drawn(),
        made,
        "a later frame made glyphs of the set again"
    );
    // with nothing owed, the loop waits for its timers: the cursor's blink
    let wait = seat.app.next_wake(now());
    assert!(
        wait.is_none_or(|w| w > Duration::ZERO),
        "the loop spins with the set made: {wait:?}"
    );
}
