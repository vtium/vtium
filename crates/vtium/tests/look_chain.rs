//! The look `default` on a 640×480 or an 800×480 display, with no font
//! named: the automatic size gives 16-pixel rows, where Cullet Mono's cell
//! is 7×16, under its `min-cell` of 8×16. So vtium draws Terminus's 8×16
//! strike, and Han from GNU Unifont, whose glyphs fit that cell, not as
//! hollow boxes. A zoom to 18 pixels judges the chain again from its first
//! font, and Cullet Mono draws there in its 8×18 cell. The minspec build
//! puts Terminus first, so it draws Terminus at both heights.
//!
//! The font helper is vtium-config's real serve mode. The package's font
//! folder is the test's own, holding a font of each name the package
//! installs: an outline font whose cell is 0.46 times as wide as it is
//! high, as Cullet Mono's is, Terminus's 16- and 18-pixel strikes, whose
//! letter A fills its cell, and a Unifont whose one glyph, 中, fills its
//! 16×16 cell. So the ink that vtium draws shows which font drew each
//! character.
//!
//! References:
//! - ADR-1204 D16: the 640×480 result, the chain of `default`, and the
//!   minspec builds' order.
//! - ADR-1304 D7: `min-cell`, judged at the head's size, again from the
//!   first font at a zoom, with one log line for each miss.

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
use vtium::font::{DEFAULT_SETS, Sources};
use vtium::video::Video;
use vtium_platform::display::{DisplayId, Dpms, Event, Rect, SwapError, Swapped, Token};
use vtium_platform::event_loop::Loop;
use vtium_platform::input::{InputEvent, KeyEvent, Mods};
use vtium_platform::vt::FakeVt;
use vtium_testfont::ttf;

use scratch::Scratch;
use stand_in::real_helper;

const ID: DisplayId = DisplayId(1);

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

/// A display in memory of `w` by `h` pixels at 96 DPI, which wakes when
/// the seat starts and takes every frame.
struct Memory {
    w: u32,
    h: u32,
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
        Some((self.w, self.h))
    }
    fn refresh_mhz(&self, _: DisplayId) -> Option<u32> {
        Some(60_000)
    }
    fn dpi(&self, _: DisplayId) -> Option<(f64, f64)> {
        Some((96.0, 96.0))
    }
    fn lend(&mut self, id: DisplayId) -> Option<Token> {
        if !self.ready_for_frame(id) {
            return None;
        }
        let memory = self.drawn.clone();
        Some(Token::new(id, (self.w, self.h), self.w * 4, 0, memory))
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
        *self.drawn.lock().expect("the frame") = vec![0; (self.w * self.h * 4) as usize];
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

/// A BDF font of `width`×`height` cells whose letter A lights every pixel
/// of its cell, its baseline one row above the cell's bottom.
fn full_bdf(width: u32, height: u32) -> String {
    let bytes = width.div_ceil(8);
    let lit = (1u64 << width) - 1;
    let row = format!(
        "{:0digits$X}\n",
        lit << (bytes * 8 - width),
        digits = (bytes * 2) as usize
    );
    format!(
        "STARTFONT 2.1\nFONT -test-\nFONTBOUNDINGBOX {width} {height} 0 -1\n\
         STARTPROPERTIES 3\nFONT_ASCENT {}\nFONT_DESCENT 1\n\
         CHARSET_REGISTRY \"ISO10646\"\nENDPROPERTIES\nCHARS 1\n\
         STARTCHAR A\nENCODING 65\nDWIDTH {width} 0\nBBX {width} {height} 0 -1\nBITMAP\n{}ENDCHAR\nENDFONT\n",
        height - 1,
        row.repeat(height as usize)
    )
}

/// An outline font whose advance is 0.46 of its height, ascent and
/// descent together, as Cullet Mono's is: 7 pixels wide at 16 pixels,
/// and 8 at 18. Each printable ASCII character is a bar narrower than the
/// advance.
fn narrow_outline() -> Vec<u8> {
    ttf::Font {
        family: "Narrow Test".to_owned(),
        upem: 1000,
        ascent: 800,
        descent: -200,
        glyphs: vec![
            ttf::Glyph::empty(460),
            ttf::Glyph::empty(460),
            ttf::Glyph::rect(460, 100, 0, 360, 700),
        ],
        // every printable ASCII character advances alike, so the face is
        // monospaced, and its W gives the cell's width
        cmap: std::iter::once((0x20, 1))
            .chain((0x21..0x7f).map(|c| (c, 2)))
            .collect(),
        colr: Vec::new(),
        palette: Vec::new(),
        cbdt: None,
        gsub: Vec::new(),
        gpos: Vec::new(),
        underline: None,
        os2: None,
        empty_gpos: false,
    }
    .build()
}

/// The package's font folder in `dir`: the stand-ins for Cullet Mono's two
/// faces, Terminus's 16- and 18-pixel strikes in both weights, and a
/// Unifont whose one glyph, 中, fills its 16×16 cell. It is put in place
/// of the package's for this thread, and its files are made active, as
/// the list of a fresh install makes the package's.
fn package(dir: &Scratch) {
    let fonts = dir.join("fonts");
    std::fs::create_dir_all(&fonts).expect("the fonts' folder");
    let outline = narrow_outline();
    for face in ["CulletMono-Regular.ttf", "CulletMono-Bold.ttf"] {
        std::fs::write(fonts.join(face), &outline).expect("the face");
    }
    // the reader knows a compressed font by its first bytes, so a plain
    // BDF under the package's name reads
    for (h, w) in [(16, 8), (18, 10)] {
        for weight in ["n", "b"] {
            std::fs::write(
                fonts.join(format!("ter-u{h}{weight}.bdf.gz")),
                full_bdf(w, h),
            )
            .expect("the strike");
        }
    }
    std::fs::write(
        fonts.join("unifont_all-17.0.03.hex"),
        format!("4E2D:{}\n", "FF".repeat(32)),
    )
    .expect("Unifont");
    vtium::font::put_package_fonts(&fonts);
    let trust = vtium::font::trust().below(dir);
    let places = vtium_settings::batch::Places {
        file: dir.join("batch.conf"),
        vconsole_conf: dir.join("vconsole.conf"),
        cmdline: PathBuf::from("/dev/null"),
        fonts,
        ..vtium_settings::batch::Places::system()
    };
    vtium::font::load_batch(
        &places,
        &trust,
        vtium_settings::cullet::Rule::new(trust.clone()),
        &[],
    );
}

struct Seat {
    lp: Loop<App>,
    app: App,
    w: u32,
    h: u32,
    _dir: Scratch,
}

impl Seat {
    /// The seat on a display of `w` by `h`, with no font named and no font
    /// set installed, its session printing A and 中 at the top left. Its
    /// first turn has run.
    fn boot(test: &str, w: u32, h: u32) -> Seat {
        let dir = Scratch::new(test);
        package(&dir);
        let frits = dir.join("frits");
        std::fs::create_dir_all(&frits).expect("the frits' directory");
        let fonts = Sources {
            frits,
            trust: vtium::font::trust().below(&dir),
            helper: Some(real_helper(&dir.join("kinds"), None)),
        };
        let args: Vec<OsString> = [
            "--login",
            "--",
            "/bin/sh",
            "-c",
            "printf 'A\\344\\270\\255'; exec sleep 30",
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
            w,
            h,
            drawn: Arc::default(),
            events: Vec::new(),
            awake: false,
        };
        app.add_video(PathBuf::from("/dev/mem0"), Box::new(memory));
        app.vt.activate().expect("the fake VT");
        app.start();
        app.turn(now());
        Seat {
            lp,
            app,
            w,
            h,
            _dir: dir,
        }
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

    /// How many pixels of the box `x`, `y`, `w` by `h` are lit, of the
    /// display's frame, against the paper of the display's bottom-right
    /// pixel, which no text reaches.
    fn lit(&mut self, (x, y, w, h): (u32, u32, u32, u32)) -> u32 {
        let width = self.w;
        let height = self.h;
        let memory = self
            .app
            .videos
            .get_mut(Path::new("/dev/mem0"))
            .and_then(|v| v.as_any().downcast_mut::<Memory>())
            .expect("the memory device");
        let drawn = memory.drawn.lock().expect("the frame");
        let pixel = |x: u32, y: u32| {
            let at = ((y * width + x) * 4) as usize;
            drawn.get(at..at + 4).map(<[u8]>::to_vec)
        };
        let paper = pixel(width - 1, height - 1);
        (y..y + h)
            .flat_map(|row| (x..x + w).map(move |col| (col, row)))
            .filter(|&(col, row)| pixel(col, row) != paper)
            .count() as u32
    }

    /// Waits until the head draws the frit `font` in `cell`, its grid's top
    /// left cell centred on the display, and fails naming what it drew.
    fn draws(&mut self, font: &str, cell: (u32, u32), what: &str) {
        let mut seen = (String::new(), Vec::new());
        let drawn = self.until(|s| {
            seen = (s.app.font_name().to_owned(), s.app.cells());
            seen.0 == font && seen.1 == [cell]
        });
        assert!(drawn, "{what}: want {font} in {cell:?}, got {seen:?}");
    }

    /// The top left corner of the grid of cells `cell`, centred on the
    /// display.
    fn origin(&self, cell: (u32, u32)) -> (u32, u32) {
        ((self.w % cell.0) / 2, (self.h % cell.1) / 2)
    }
}

/// The key Ctrl-=, which zooms in.
fn zoom_in() -> InputEvent {
    InputEvent::Key(KeyEvent {
        keycode: 0,
        ascii: 0,
        unshifted: 0,
        shifted: 0,
        base: None,
        mods: Mods::CTRL,
        keysyms: vec![u32::from('=')],
        codepoints: vec![None],
        repeat: false,
    })
}

/// On 640×480 and 800×480, with no font named, the look `default` draws
/// Terminus's 8×16 strike and 中 from Unifont: the letter A fills its 8×16
/// cell, and 中 fills the inside of its 16×16 wide cell, which a hollow
/// box would leave empty. Where Cullet Mono comes first, vtium logs one line for
/// its miss of `min-cell`. A zoom to 18 pixels draws Cullet Mono in its
/// 8×18 cell, or in the minspec build Terminus's 10×18 strike.
#[test]
fn on_640x480_and_800x480_default_draws_terminus_and_unifont_s_han() {
    for (w, h) in [(640, 480), (800, 480)] {
        logged();
        let mut s = Seat::boot(&format!("look-chain-{w}x{h}"), w, h);
        let what = format!("{w}x{h} at the automatic size");
        s.draws("default.terminus", (8, 16), &what);
        let (x, y) = s.origin((8, 16));
        // a hollow box lights its edge alone, and Unifont's glyph fills
        // the cell inside it, a row of it below Terminus's baseline aside
        let mut seen = (0, 0);
        let inked = s.until(|s| {
            seen = (s.lit((x, y, 8, 16)), s.lit((x + 10, y + 2, 12, 12)));
            seen == (8 * 16, 12 * 12)
        });
        assert!(
            inked,
            "{what}: A from Terminus and 中 from Unifont fill their cells, lit {seen:?}"
        );
        let lines = logged();
        let miss = "look default: terminus draws in place of cullet-mono because the 7x16 character cell of cullet-mono is smaller than min-cell 8x16.";
        let misses = lines.iter().filter(|l| *l == miss).count();
        let cullet_first = DEFAULT_SETS[0] == "cullet-mono";
        assert_eq!(misses, usize::from(cullet_first), "{what}: {lines:?}");
        s.app.input_event(zoom_in(), now());
        match cullet_first {
            true => s.draws("default.cullet-mono", (8, 18), &format!("{w}x{h} at 18")),
            false => s.draws("default.terminus", (10, 18), &format!("{w}x{h} at 18")),
        }
    }
}

/// The log lines this thread wrote since the last call.
fn logged() -> Vec<String> {
    use std::cell::RefCell;
    use std::sync::Once;
    thread_local! {
        static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }
    struct Capture;
    impl log::Log for Capture {
        fn enabled(&self, _: &log::Metadata<'_>) -> bool {
            true
        }
        fn log(&self, record: &log::Record<'_>) {
            LINES.with(|l| l.borrow_mut().push(record.args().to_string()));
        }
        fn flush(&self) {}
    }
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        log::set_logger(&Capture).expect("the tests' logger");
        log::set_max_level(log::LevelFilter::Info);
    });
    LINES.with(|l| std::mem::take(&mut *l.borrow_mut()))
}
