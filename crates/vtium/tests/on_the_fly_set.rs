//! A font set vtium makes on the fly, here for a PSF console font that
//! `font-name` names by its path, ends in the `unifont` layer where the
//! layer's file is installed, then in the built-in font. The PSF font
//! holds the letter A alone, which fills its whole 8×16 cell. The layer's
//! font stands in for GNU Unifont: a `.hex` file, read as Unifont's file
//! is, that holds U+4E2D 中 alone, which fills its whole 16×16 glyph. The
//! session prints 中A. With the layer installed, 中 draws from the
//! layer's font. Without it, 中 draws as the built-in font's hollow box,
//! as wide as its two cells. The helper is vtium-config's real serve
//! mode.
//!
//! References:
//! - ADR-1204 D2: the set's own sources, then GNU Unifont, then the
//!   built-in font, then the hollow box, in a set vtium makes on the fly
//!   as in a catalog set.
//! - ADR-1204 D5: the `unifont` layer, in the layers' folder of the
//!   frits' directory.

#[path = "common/scratch.rs"]
mod scratch;
#[path = "common/helper.rs"]
mod stand_in;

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
use vtium_platform::display::{DisplayId, Dpms, Event, Rect, SwapError, Swapped, Token};
use vtium_platform::event_loop::Loop;
use vtium_platform::vt::FakeVt;

use scratch::Scratch;
use stand_in::real_helper;

const ID: DisplayId = DisplayId(1);
const WIDTH: u32 = 640;
const HEIGHT: u32 = 480;
/// The PSF font's cell, which the set made on the fly draws in.
const CELL: (u32, u32) = (8, 16);

/// How long a wait on the helper's answers and the render thread's frames
/// may run before the test fails instead of hanging.
const BOUND: Duration = Duration::from_secs(60);

#[expect(
    clippy::disallowed_methods,
    reason = "the harness runs the loop in real time"
)]
fn now() -> Instant {
    Instant::now()
}

/// A display in memory of [`WIDTH`] by [`HEIGHT`] pixels at 72 DPI, which
/// wakes when the seat starts and takes every frame.
struct Memory {
    drawn: Arc<Mutex<Vec<u8>>>,
    events: Vec<Event>,
    awake: bool,
}

impl Video for Memory {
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
        Some((WIDTH, HEIGHT))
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
        let memory = self.drawn.clone();
        Some(Token::new(id, (WIDTH, HEIGHT), WIDTH * 4, 0, memory))
    }
    fn give_back(&mut self, _: Token) {}
    fn swap(&mut self, _: Token, _: &[Rect]) -> Result<Swapped, SwapError> {
        Ok(Swapped::Frame)
    }
    fn is_flipping(&self, _: DisplayId) -> bool {
        false
    }
    fn ready_for_frame(&self, _: DisplayId) -> bool {
        self.awake && Arc::strong_count(&self.drawn) == 1
    }
    fn set_dpms(&mut self, _: DisplayId, _: Dpms) -> io::Result<()> {
        Ok(())
    }
    fn sleep(&mut self) {
        self.awake = false;
    }
    fn wake_up(&mut self) -> io::Result<()> {
        *self.drawn.lock().expect("the frame") = vec![0; (WIDTH * HEIGHT * 4) as usize];
        self.awake = true;
        self.events.extend([Event::Added(ID), Event::Awake]);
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

/// A PSF2 font of one 8×16 glyph, the letter A, whose every pixel is lit.
fn psf_a() -> Vec<u8> {
    let mut font = vec![0x72, 0xb5, 0x4a, 0x86];
    // version, header size, flags (a Unicode table), glyphs, bytes per
    // glyph, height and width
    for field in [0u32, 32, 1, 1, 16, 16, 8] {
        font.extend(field.to_le_bytes());
    }
    font.extend([0xff; 16]);
    font.extend([b'A', 0xff]);
    font
}

/// A frits' directory holding the PSF font, and with `layer`, the
/// `unifont` layer, as the catalog's layer is written, which names the
/// `.hex` font that holds 中 alone.
fn frits(name: &str, layer: bool) -> Scratch {
    let dir = Scratch::new(name);
    std::fs::write(dir.join("a.psf"), psf_a()).expect("the PSF font");
    if layer {
        let hex = dir.join("unifont.hex");
        std::fs::write(&hex, format!("4E2D:{}\n", "F".repeat(64))).expect("the hex font");
        std::fs::create_dir_all(dir.join("layers")).expect("the layers' folder");
        std::fs::write(
            dir.join("layers/unifont.vtlayer"),
            format!(
                "role=fallback\nsource=hex:{}\ncover=U+0000-U+DFFF\ncover=U+F900-U+EFFFF\n",
                hex.display()
            ),
        )
        .expect("the layer");
    }
    dir
}

struct Seat {
    lp: Loop<App>,
    app: App,
}

impl Seat {
    /// The seat drawing the PSF font in `dir`, named by its path, its
    /// session printing 中A at the top left. Its first turn has run.
    fn boot(dir: &Scratch) -> Seat {
        let fonts = Sources {
            frits: dir.to_path_buf(),
            trust: vtium::font::trust().below(dir),
            helper: Some(real_helper(&dir.join("kinds"), None)),
            vconsole_conf: PathBuf::from("/dev/null"),
            kernel_cmdline: PathBuf::from("/dev/null"),
        };
        let name = format!("--font-name={}", dir.join("a.psf").display());
        let args: Vec<OsString> = [
            name.as_str(),
            "--login",
            "--",
            "/bin/sh",
            "-c",
            "printf '\\344\\270\\255A'; exec sleep 30",
        ]
        .iter()
        .map(OsString::from)
        .collect();
        let loaded = config::load(&args, &mut |_: &Path| Ok(None));
        assert_eq!(loaded.reports, [], "the seat's command line");
        let lp: Loop<App> = Loop::new().expect("a loop");
        let env = vec![(OsString::from("PATH"), OsString::from("/usr/bin:/bin"))];
        let mut app = App::new(
            loaded.config,
            Box::new(FakeVt::new()),
            lp.handle(),
            Rc::new(now),
            env,
        );
        app.set_font_sources(fonts);
        let memory = Memory {
            drawn: Arc::default(),
            events: Vec::new(),
            awake: false,
        };
        app.add_video(PathBuf::from("/dev/mem0"), Box::new(memory));
        app.vt.activate().expect("the fake VT");
        app.start();
        app.turn(now());
        Seat { lp, app }
    }

    /// Turns the loop until `done` holds, at most [`BOUND`].
    fn until(&mut self, mut done: impl FnMut(&mut Seat) -> bool) -> bool {
        let end = now() + BOUND;
        while now() < end {
            if done(self) {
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
        done(self)
    }

    /// Which pixels of the `cells` cells from column `column` of the top
    /// row are lit, row by row, the background being the display's
    /// bottom-right pixel, which no text reaches.
    fn lit(&mut self, column: u32, cells: u32) -> Vec<Vec<bool>> {
        let memory = self
            .app
            .videos
            .get_mut(Path::new("/dev/mem0"))
            .and_then(|v| v.as_any().downcast_mut::<Memory>())
            .expect("the memory device");
        let drawn = memory.drawn.lock().expect("the frame");
        let pixel = |x: u32, y: u32| {
            let at = ((y * WIDTH + x) * 4) as usize;
            drawn.get(at..at + 4).map(<[u8]>::to_vec)
        };
        let paper = pixel(WIDTH - 1, HEIGHT - 1);
        (0..CELL.1)
            .map(|y| {
                (column * CELL.0..(column + cells) * CELL.0)
                    .map(|x| pixel(x, y) != paper)
                    .collect()
            })
            .collect()
    }

    /// Waits until the head draws in the PSF font's cell and its letter A,
    /// in the third column, fills that cell, which only the helper's glyph
    /// does: the built-in font's A does not. The helper answers the
    /// screen's characters in one ask, so 中's answer has come too.
    fn draws_the_psf_a(&mut self) {
        let drawn =
            self.until(|s| s.app.cells() == [CELL] && s.lit(2, 1).iter().flatten().all(|&on| on));
        assert!(drawn, "the PSF font's A, in its {CELL:?} cell");
    }
}

/// With the `unifont` layer installed, the set made on the fly for the
/// PSF font draws 中, which the PSF font lacks, from the layer's font:
/// its solid 16×16 glyph across its two cells, whose middle row is lit
/// from edge to edge where the hollow box's is not. The glyph stands on
/// the PSF font's baseline, the cell's bottom row, so its top two rows
/// fall below the cell and are cut off.
#[test]
fn a_set_made_on_the_fly_draws_what_its_font_lacks_from_the_unifont_layer() {
    let dir = frits("on-the-fly-unifont", true);
    let mut s = Seat::boot(&dir);
    s.draws_the_psf_a();
    let solid = |s: &mut Seat| {
        let lit = s.lit(0, 2);
        lit.get(8).is_some_and(|row| row.iter().all(|&on| on))
    };
    let drawn = s.until(solid);
    assert!(drawn, "中 from the layer's font: {:?}", s.lit(0, 2));
}

/// With no `unifont` layer installed, the set made on the fly for the PSF
/// font ends in the built-in font, which lacks 中 too, so 中 draws as the
/// hollow box across its two cells: an outline with its middle unlit.
#[test]
fn without_the_unifont_layer_a_set_made_on_the_fly_draws_a_hollow_box() {
    let dir = frits("on-the-fly-no-unifont", false);
    let mut s = Seat::boot(&dir);
    s.draws_the_psf_a();
    let lit = s.lit(0, 2);
    let middle = lit.get(8).and_then(|row| row.get(8)).copied();
    assert!(
        lit.iter().flatten().any(|&on| on) && middle == Some(false),
        "a hollow box: {lit:?}"
    );
}
