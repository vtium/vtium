//! The font vtium draws when no font is named: the first default set it
//! can use, `cullet-mono` and then `terminus`, or `terminus` and then
//! `cullet-mono` in the minspec build, where it is installed, whatever
//! console font vconsole.conf names; the built-in font on a small display
//! at the automatic height; and the built-in font with one log line for
//! each default set where none is installed. Each test boots the seat on
//! the fake VT with one display in memory, with no vtium.conf and no
//! kernel command line. A test runs in each build, and expects that
//! build's default sets, `vtium::font::DEFAULT_SETS`.
//!
//! References:
//! - ADR-1204 D2, amended 2026-12-02: the order in which vtium chooses a
//!   font, with the default sets straight after `font-name` and before
//!   the built-in font, vconsole's font left out, the fallback from one
//!   default set to the other, and the built-in font's 8×8 strike on a
//!   display where the small-display rule picks 8-pixel rows.

#[path = "common/scratch.rs"]
mod scratch;

use std::any::Any;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use vtium::app::App;
use vtium::config;
use vtium::font::{DEFAULT_SETS, Sources};
use vtium::video::Video;
use vtium_platform::display::{DisplayId, Dpms, Event, Rect, SwapError, Swapped, Token};
use vtium_platform::event_loop::Loop;
use vtium_platform::vt::FakeVt;

use scratch::Scratch;

const ID: DisplayId = DisplayId(1);

/// A display in memory of `w` by `h` pixels, which wakes when the seat
/// starts and takes every frame.
struct Memory {
    w: u32,
    h: u32,
    drawn: Arc<Mutex<Vec<u8>>>,
    events: Vec<Event>,
    awake: bool,
}

impl Memory {
    fn sized(w: u32, h: u32) -> Memory {
        Memory {
            w,
            h,
            drawn: Arc::default(),
            events: Vec::new(),
            awake: false,
        }
    }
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
        *self.drawn.lock().unwrap() = vec![0; (self.w * self.h * 4) as usize];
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

/// The font sets in `frits`.
fn sources(frits: &Path) -> Sources {
    Sources {
        frits: frits.to_path_buf(),
        trust: vtium::font::trust().below(frits),
        helper: None,
    }
}

/// The seat booted with no font named on a display of `w` by `h`, its font
/// sets in `frits`, and the lines it logged while it started. The font
/// helper is a path where none is, so no helper starts.
fn boot(w: u32, h: u32, frits: &Path) -> (Loop<App>, App, Vec<String>) {
    boot_with(w, h, frits, &[])
}

/// [`boot`], with the options `more` on the command line.
fn boot_with(w: u32, h: u32, frits: &Path, more: &[&str]) -> (Loop<App>, App, Vec<String>) {
    logged();
    let args: Vec<OsString> = ["--font-helper=/nonexistent/vtium-config"]
        .iter()
        .chain(more)
        .chain(&["--login", "--", "/bin/true"])
        .map(OsString::from)
        .collect();
    let loaded = config::load(&args, &mut |_: &Path| Ok(None));
    let lp: Loop<App> = Loop::new().expect("a loop");
    #[expect(
        clippy::disallowed_methods,
        reason = "the seat's clock; nothing here waits on it"
    )]
    let clock = Rc::new(Instant::now);
    let mut app = App::new(
        loaded.config,
        Box::new(FakeVt::new()),
        lp.handle(),
        clock,
        Vec::new(),
    );
    app.set_font_sources(sources(frits));
    app.add_video(PathBuf::from("/dev/mem0"), Box::new(Memory::sized(w, h)));
    app.vt.activate().expect("the fake VT");
    app.start();
    #[expect(clippy::disallowed_methods, reason = "one turn of the seat")]
    app.turn(Instant::now());
    let lines = logged();
    (lp, app, lines)
}

/// A frits' directory holding the catalog's `terminus` set, which names
/// one font file in the directory's `fonts` folder, written there and
/// active.
fn with_terminus(name: &str) -> Scratch {
    let dir = Scratch::new(name);
    std::fs::create_dir_all(dir.join("console")).expect("the folder");
    let fonts = dir.join("fonts");
    std::fs::create_dir_all(&fonts).expect("the fonts' folder");
    std::fs::write(fonts.join("ter-u16n.bdf.gz"), b"a font").expect("the font");
    std::fs::write(
        dir.join("console/terminus.vtfrit"),
        format!("source=bdf:{}/ter-u16n.bdf.gz\n", fonts.display()),
    )
    .expect("the set");
    activate(&dir);
    dir
}

/// Loads the console's gate from the list of a fresh install, with
/// `dir`'s `fonts` folder as the package's fonts and `dir`'s
/// `vconsole.conf` as the system's, so each font file in that folder is
/// active, and so is the console font vconsole.conf names.
fn activate(dir: &Scratch) {
    let trust = vtium::font::trust().below(dir);
    let places = vtium_settings::batch::Places {
        file: dir.join("batch.conf"),
        vconsole_conf: dir.join("vconsole.conf"),
        cmdline: PathBuf::from("/dev/null"),
        fonts: dir.join("fonts"),
        ..vtium_settings::batch::Places::system()
    };
    vtium::font::load_batch(
        &places,
        &trust,
        vtium_settings::cullet::Rule::new(trust.clone()),
    );
}

/// Writes `dir`'s vconsole.conf, which names the console font `ter-124n`
/// as a system's `/etc/vconsole.conf` does, and activates it.
fn with_vconsole_font(dir: &Scratch) {
    std::fs::write(dir.join("vconsole.conf"), "FONT=ter-124n\n").expect("vconsole.conf");
    activate(dir);
}

/// Adds to `dir` the catalog's `cullet-mono` set, which names Cullet
/// Mono's two faces in `dir`'s `fonts` folder, and writes the faces named
/// in `faces` there. The console's gate reads the list of a fresh install
/// with that folder as the package's fonts, so a face that is there is
/// active.
fn with_cullet_mono(dir: &Scratch, faces: &[&str]) {
    let fonts = dir.join("fonts");
    std::fs::create_dir_all(&fonts).expect("the fonts' folder");
    for face in faces {
        std::fs::write(fonts.join(face), b"a face").expect("the face");
    }
    std::fs::write(
        dir.join("console/cullet-mono.vtfrit"),
        format!(
            "source=outline:{0}/CulletMono-Regular.ttf\nsource=outline:{0}/CulletMono-Bold.ttf\nstyle=bold\nlayer=noto-emoji\n",
            fonts.display()
        ),
    )
    .expect("the set");
    activate(dir);
}

/// The lines that name a default set.
fn about_default(lines: &[String]) -> Vec<&String> {
    lines
        .iter()
        .filter(|l| l.contains("default font set"))
        .collect()
}

/// On a display of ordinary size, with no font named, vtium draws the
/// first default set from the catalog's console folder: `cullet-mono`,
/// whose faces are there and active, or `terminus` in the minspec build.
#[test]
fn with_no_font_named_an_ordinary_display_draws_the_first_default_set() {
    let dir = with_terminus("default-font-ordinary");
    with_cullet_mono(&dir, &["CulletMono-Regular.ttf", "CulletMono-Bold.ttf"]);
    let (_lp, app, lines) = boot(640, 480, &dir);
    assert_eq!(app.font_name(), DEFAULT_SETS[0]);
    assert_eq!(about_default(&lines), Vec::<&String>::new(), "{lines:?}");
}

/// With no font named, and a `cullet-mono` set whose bold face is
/// missing, vtium logs one line that says so and draws `terminus`. The
/// minspec build draws `terminus` first, and never gets to
/// `cullet-mono`.
#[test]
fn with_a_face_of_cullet_mono_missing_vtium_falls_back_to_terminus() {
    let dir = with_terminus("default-font-fallback");
    with_cullet_mono(&dir, &["CulletMono-Regular.ttf"]);
    let (_lp, app, lines) = boot(640, 480, &dir);
    assert_eq!(app.font_name(), "terminus");
    let expected: Vec<String> = (DEFAULT_SETS[0] == "cullet-mono")
        .then(|| {
            format!(
                "No font is named, and the default font set cullet-mono cannot be used: its font file {}/CulletMono-Bold.ttf is missing. vtium uses the font set terminus instead.",
                dir.join("fonts").display()
            )
        })
        .into_iter()
        .collect();
    assert_eq!(about_default(&lines), expected.iter().collect::<Vec<_>>());
}

/// On a display where the small-display rule picks 8-pixel rows, such as
/// a 320×240 panel, vtium draws the built-in font's 8×8 strike, even with
/// the default sets installed.
#[test]
fn with_no_font_named_a_small_display_draws_the_built_in_8x8_strike() {
    let dir = with_terminus("default-font-small");
    with_cullet_mono(&dir, &["CulletMono-Regular.ttf", "CulletMono-Bold.ttf"]);
    let (_lp, app, lines) = boot(320, 240, &dir);
    assert_eq!(app.font_name(), "vtium-builtin");
    assert_eq!(about_default(&lines), Vec::<&String>::new(), "{lines:?}");
}

/// The built-in font's 8×8 strike stands in for the default sets only at
/// the automatic height. With `font-size=16` on the same 320×240 panel,
/// the head draws 16-pixel rows, so vtium draws the first default set.
#[test]
fn with_a_font_size_a_small_display_draws_the_first_default_set() {
    let dir = with_terminus("default-font-small-sized");
    with_cullet_mono(&dir, &["CulletMono-Regular.ttf", "CulletMono-Bold.ttf"]);
    let (_lp, app, _) = boot_with(320, 240, &dir, &["--font-size=16"]);
    assert_eq!(app.font_name(), DEFAULT_SETS[0]);
}

/// With no default set installed, vtium logs one line for each default set
/// that says so, and draws its built-in font.
#[test]
fn with_no_default_set_installed_vtium_logs_why_and_draws_the_built_in_font() {
    let dir = Scratch::new("default-font-none");
    let (_lp, app, lines) = boot(640, 480, &dir);
    assert_eq!(app.font_name(), "vtium-builtin");
    let [first, last] = DEFAULT_SETS else {
        panic!("two default sets: {DEFAULT_SETS:?}");
    };
    let expected = [
        format!(
            "No font is named, and the default font set {first} is not installed. vtium uses the font set {last} instead."
        ),
        format!(
            "No font is named, and the default font set {last} is not installed. vtium draws its built-in font instead."
        ),
    ];
    assert_eq!(about_default(&lines), expected.each_ref(), "{lines:?}");
}

/// With no default set installed and the `unifont` layer installed, vtium
/// logs the same lines, the last ending in GNU Unifont: the built-in font
/// draws the text, and Unifont each character the built-in font lacks.
/// The font is the set `vtium-builtin+unifont`, which the line names, and
/// not the built-in font, whose name means the font compiled in alone.
///
/// References:
/// - ADR-1204 D2: Unifont, then the built-in font, where no set can be
///   used.
#[test]
fn with_no_default_set_installed_the_unifont_layer_backs_the_built_in_font() {
    let dir = Scratch::new("default-font-unifont");
    std::fs::create_dir_all(dir.join("layers")).expect("the layers' folder");
    std::fs::write(
        dir.join("layers/unifont.vtlayer"),
        "role=fallback\nsource=hex:/nonexistent/unifont.hex\n",
    )
    .expect("the layer");
    let (_lp, app, lines) = boot(640, 480, &dir);
    assert_eq!(app.font_name(), "vtium-builtin+unifont");
    let [first, last] = DEFAULT_SETS else {
        panic!("two default sets: {DEFAULT_SETS:?}");
    };
    let expected = [
        format!(
            "No font is named, and the default font set {first} is not installed. vtium uses the font set {last} instead."
        ),
        format!(
            "No font is named, and the default font set {last} is not installed. vtium draws its built-in font instead, and GNU Unifont for the characters the built-in font lacks, as the font set vtium-builtin+unifont."
        ),
    ];
    assert_eq!(about_default(&lines), expected.each_ref(), "{lines:?}");
}

/// With vconsole.conf naming the console font `ter-124n` and no font
/// named, vtium draws the first default set, `cullet-mono`, or `terminus`
/// in the minspec build: vconsole's font is not part of the order.
///
/// References:
/// - ADR-1204 D2, amended 2026-12-02: vconsole's `FONT=` leaves the order.
#[test]
fn with_vconsoles_font_set_and_no_font_named_vtium_draws_the_first_default_set() {
    let dir = with_terminus("default-font-vconsole");
    with_cullet_mono(&dir, &["CulletMono-Regular.ttf", "CulletMono-Bold.ttf"]);
    with_vconsole_font(&dir);
    let (_lp, app, lines) = boot(640, 480, &dir);
    assert_eq!(app.font_name(), DEFAULT_SETS[0]);
    assert_eq!(about_default(&lines), Vec::<&String>::new(), "{lines:?}");
}

/// With vconsole.conf naming `ter-124n`, no font named and Cullet Mono's
/// faces missing, vtium draws `terminus`, not vconsole's font.
#[test]
fn with_vconsoles_font_set_and_cullet_mono_missing_vtium_draws_terminus() {
    let dir = with_terminus("default-font-vconsole-terminus");
    with_cullet_mono(&dir, &[]);
    with_vconsole_font(&dir);
    let (_lp, app, _) = boot(640, 480, &dir);
    assert_eq!(app.font_name(), "terminus");
}

/// With vconsole.conf naming `ter-124n`, no font named and no font set or
/// font file installed, vtium draws its built-in font, not vconsole's.
#[test]
fn with_vconsoles_font_set_and_no_font_files_vtium_draws_its_built_in_font() {
    let dir = Scratch::new("default-font-vconsole-none");
    with_vconsole_font(&dir);
    let (_lp, app, _) = boot(640, 480, &dir);
    assert_eq!(app.font_name(), "vtium-builtin");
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
