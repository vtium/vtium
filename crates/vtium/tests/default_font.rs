//! The font vtium draws with no font named: the built-in look `default`,
//! compiled into vtium, whose chain is Cullet Mono and then Terminus, or
//! Terminus and then Cullet Mono in the minspec build, then the built-in
//! font, each font drawn from the package's font folder with no font set
//! file installed; the built-in font on a small display at the automatic
//! height; and one log line for each font of the chain whose file is
//! missing. Which look a head draws decides its chain: `vt-console` and
//! `builtin` win over the top level's `font-name`, and a font a person
//! chose falls to Terminus. vconsole's console font is not in the order.
//! Each test boots the seat on the fake VT with one display in memory,
//! with a silent helper unless the test needs family lookup. It expects its
//! build's order, `vtium::font::DEFAULT_SETS`. With no font helper at
//! all, every font of a chain counts as missing, and the built-in font
//! draws alone.
//!
//! References:
//! - ADR-1204 D16: the built-in looks, their chains, which look a head
//!   draws, and where a font a person chose falls.
//! - ADR-1204 D2, amended 2026-12-02: vconsole's font left out of the
//!   order, and the built-in font's 8×8 strike on a display where the
//!   small-display rule picks 8-pixel rows.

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

/// The frits' directory in `dir`, which holds no font set, so every font
/// a built-in look draws comes from the texts compiled into vtium, and
/// the font helper `helper`, where there is one.
fn sources(dir: &Path, helper: Option<vtium::helper::Command>) -> Sources {
    let frits = dir.join("frits");
    std::fs::create_dir_all(&frits).expect("the frits' directory");
    Sources {
        trust: vtium::font::trust().below(dir),
        frits,
        helper,
    }
}

/// A font helper that vtium can start, which answers nothing: the chain
/// a head draws is judged with no cell known, and each font stays.
fn silent_helper() -> vtium::helper::Command {
    vtium::helper::Command {
        program: stand_in::stand_in_shell().to_path_buf(),
        args: ["-c", "exec sleep 30"]
            .into_iter()
            .map(OsString::from)
            .collect(),
        account: None,
    }
}

/// The seat booted with no font named on a display of `w` by `h`, the
/// package's fonts in `dir`, and the lines it logged while it started,
/// with a font helper that answers nothing ([`silent_helper`]).
fn boot(w: u32, h: u32, dir: &Path) -> (Loop<App>, App, Vec<String>) {
    boot_with(w, h, dir, &[], None)
}

/// [`boot`], with the options `more` on the command line and the heads and
/// looks of `heads`, a vtium.conf's sections, where given.
fn boot_with(
    w: u32,
    h: u32,
    dir: &Path,
    more: &[&str],
    heads: Option<&str>,
) -> (Loop<App>, App, Vec<String>) {
    boot_helped(w, h, dir, more, heads, Some(silent_helper()))
}

/// [`boot_with`], with the font helper `helper`. With none, the font
/// helper is a path where none is, so no helper can start.
fn boot_helped(
    w: u32,
    h: u32,
    dir: &Path,
    more: &[&str],
    heads: Option<&str>,
    helper: Option<vtium::helper::Command>,
) -> (Loop<App>, App, Vec<String>) {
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
    app.set_font_sources(sources(dir, helper));
    if let Some(heads) = heads {
        app.set_heads(vtium::head::Start::trusted(
            Path::new("vtium.conf"),
            heads.as_bytes(),
        ));
    }
    app.add_video(PathBuf::from("/dev/mem0"), Box::new(Memory::sized(w, h)));
    app.vt.activate().expect("the fake VT");
    app.start();
    #[expect(clippy::disallowed_methods, reason = "one turn of the seat")]
    app.turn(Instant::now());
    let lines = logged();
    (lp, app, lines)
}

/// The package's font folder in `dir`, holding a file of each name in
/// `files`, put in place of the package's for this thread and made active.
fn package(dir: &Scratch, files: &[&str]) {
    let fonts = dir.join("fonts");
    std::fs::create_dir_all(&fonts).expect("the fonts' folder");
    for file in files {
        std::fs::write(fonts.join(file), b"a font").expect("the font");
    }
    vtium::font::put_package_fonts(&fonts);
    activate(dir);
}

/// Every font file the built-in looks' fonts name by their own lines, and
/// Unifont, as the package installs them.
const PACKAGED: [&str; 5] = [
    "CulletMono-Regular.ttf",
    "CulletMono-Bold.ttf",
    "ter-u16n.bdf.gz",
    "ter-u16b.bdf.gz",
    "unifont_all-17.0.03.hex",
];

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

/// The lines about a look's chain.
fn about_chain(lines: &[String]) -> Vec<&String> {
    lines.iter().filter(|l| l.starts_with("look ")).collect()
}

/// The name of the frit `default` draws for its font `font`.
fn default_font(font: &str) -> String {
    format!("default.{font}")
}

/// On a display of ordinary size, with no font named and no font set
/// installed, vtium draws the first font of the look `default`'s chain
/// from the package's font folder: Cullet Mono, whose faces are there and
/// active, or Terminus in the minspec build. It logs nothing about the
/// chain.
#[test]
fn with_no_font_named_an_ordinary_display_draws_the_default_look_s_first_font() {
    let dir = Scratch::new("default-font-ordinary");
    package(&dir, &PACKAGED);
    let (_lp, app, lines) = boot(1920, 1080, &dir);
    assert_eq!(app.font_name(), default_font(DEFAULT_SETS[0]));
    assert_eq!(about_chain(&lines), Vec::<&String>::new(), "{lines:?}");
}

/// With no font named and Cullet Mono's bold face missing, vtium logs one
/// line that says so and draws Terminus. The minspec build draws Terminus
/// first, and never gets to Cullet Mono.
#[test]
fn with_a_face_of_cullet_mono_missing_vtium_falls_back_to_terminus() {
    let dir = Scratch::new("default-font-fallback");
    package(&dir, &[PACKAGED[0], PACKAGED[2], PACKAGED[3]]);
    let (_lp, app, lines) = boot(1920, 1080, &dir);
    assert_eq!(app.font_name(), default_font("terminus"));
    let expected: Vec<String> = (DEFAULT_SETS[0] == "cullet-mono")
        .then(|| {
            format!(
                "look default: using terminus instead of cullet-mono because the font file {}/CulletMono-Bold.ttf is missing.",
                dir.join("fonts").display()
            )
        })
        .into_iter()
        .collect();
    assert_eq!(about_chain(&lines), expected.iter().collect::<Vec<_>>());
}

/// On a display where the small-display rule picks 8-pixel rows, such as
/// a 320×240 panel, vtium draws the built-in font's 8×8 strike, even with
/// the look's fonts installed.
#[test]
fn with_no_font_named_a_small_display_draws_the_built_in_8x8_strike() {
    let dir = Scratch::new("default-font-small");
    package(&dir, &PACKAGED);
    let (_lp, app, lines) = boot(320, 240, &dir);
    assert_eq!(app.font_name(), "vtium-builtin");
    assert_eq!(app.cells(), [(8, 8)]);
    assert_eq!(about_chain(&lines), Vec::<&String>::new(), "{lines:?}");
}

/// The built-in font's 8×8 strike stands in for the chain only at the
/// automatic height. With `font-size=16` on the same 320×240 panel, the
/// head draws 16-pixel rows, so vtium draws the chain's first font.
#[test]
fn with_a_font_size_a_small_display_draws_the_default_look_s_first_font() {
    let dir = Scratch::new("default-font-small-sized");
    package(&dir, &PACKAGED);
    let (_lp, app, _) = boot_with(320, 240, &dir, &["--font-size=16"], None);
    assert_eq!(app.font_name(), default_font(DEFAULT_SETS[0]));
}

/// With no font file installed, vtium logs one line for each font of the
/// chain, which names the file it misses, and draws its built-in font:
/// the look loads with the binary alone.
#[test]
fn with_no_font_file_installed_vtium_logs_why_and_draws_the_built_in_font() {
    let dir = Scratch::new("default-font-none");
    package(&dir, &[]);
    let (_lp, app, lines) = boot(640, 480, &dir);
    assert_eq!(app.font_name(), "vtium-builtin");
    let fonts = dir.join("fonts");
    let missing = |font: &str| {
        let file = match font {
            "cullet-mono" => "CulletMono-Regular.ttf",
            _ => "ter-u16n.bdf.gz",
        };
        format!(
            "look default: using the built-in font instead of {font} because the font file {}/{file} is missing.",
            fonts.display()
        )
    };
    let expected: Vec<String> = DEFAULT_SETS.iter().map(|f| missing(f)).collect();
    assert_eq!(
        about_chain(&lines),
        expected.iter().collect::<Vec<_>>(),
        "{lines:?}"
    );
}

/// With every font file installed and active but no font helper to read
/// them, vtium draws its built-in font alone, in its own cell, and logs
/// one line for each font of the chain, which says that the helper cannot
/// start. The built-in font's 8×16 strike is cut from Terminus, but its
/// cell is its own, not one that Terminus's files give.
///
/// References:
/// - ADR-1204 D16: where a layer's font file is missing, the next layer or
///   the built-in font draws; a font vtium cannot read draws no glyph.
/// - ADR-1204 D1: the built-in font draws without the font helper.
#[test]
fn with_no_font_helper_vtium_draws_the_built_in_font_alone() {
    let dir = Scratch::new("default-font-no-helper");
    package(&dir, &PACKAGED);
    let (_lp, app, lines) = boot_helped(1920, 1080, &dir, &[], None, None);
    assert_eq!(app.font_name(), "vtium-builtin");
    let chain = about_chain(&lines);
    assert_eq!(chain.len(), DEFAULT_SETS.len(), "{lines:?}");
    for (line, font) in chain.iter().zip(DEFAULT_SETS) {
        let start = format!(
            "look default: using the built-in font instead of {font}. vtium cannot start the font helper, which reads every font file: "
        );
        assert!(line.starts_with(&start), "{line}");
        assert!(line.contains("/nonexistent/vtium-config"), "{line}");
    }
    // a look's section and the top level's font fall the same way
    let heads = "version = 1\n[display-group desk]\nlook = vt-console\n[rules]\ndisplay * -> desk\ninput * -> desk\n";
    let (_lp, app, _) = boot_helped(1920, 1080, &dir, &[], Some(heads), None);
    assert_eq!(app.font_name(), "vtium-builtin");
    let (_lp, app, _) = boot_helped(1920, 1080, &dir, &["--font-name=ter-v16n"], None, None);
    assert_eq!(app.font_name(), "vtium-builtin");
}

/// With no text font installed and Unifont installed, the built-in font
/// draws the text with the look's layers behind it, as the frit
/// `default.builtin`: the built-in font draws the text, and Unifont each
/// character the built-in font lacks. The name is not the built-in font's,
/// which means the font compiled in alone.
///
/// References:
/// - ADR-1204 D16: the layers after the chain serve whichever text font
///   draws, the built-in font included.
#[test]
fn with_no_text_font_installed_the_look_s_layers_back_the_built_in_font() {
    let dir = Scratch::new("default-font-unifont");
    package(&dir, &["unifont_all-17.0.03.hex"]);
    let (_lp, app, lines) = boot(640, 480, &dir);
    assert_eq!(app.font_name(), "default.builtin");
    assert_eq!(about_chain(&lines).len(), 2, "{lines:?}");
}

/// With vconsole.conf naming the console font `ter-124n` and no font
/// named, vtium draws the chain's first font, Cullet Mono, or Terminus in
/// the minspec build: vconsole's font is not part of the order.
///
/// References:
/// - ADR-1204 D2, amended 2026-12-02: vconsole's `FONT=` leaves the order.
#[test]
fn with_vconsoles_font_set_and_no_font_named_vtium_draws_the_default_look() {
    let dir = Scratch::new("default-font-vconsole");
    package(&dir, &PACKAGED);
    with_vconsole_font(&dir);
    let (_lp, app, lines) = boot(1920, 1080, &dir);
    assert_eq!(app.font_name(), default_font(DEFAULT_SETS[0]));
    assert_eq!(about_chain(&lines), Vec::<&String>::new(), "{lines:?}");
}

/// With vconsole.conf naming `ter-124n`, no font named and Cullet Mono's
/// faces missing, vtium draws Terminus, not vconsole's font.
#[test]
fn with_vconsoles_font_set_and_cullet_mono_missing_vtium_draws_terminus() {
    let dir = Scratch::new("default-font-vconsole-terminus");
    package(&dir, &PACKAGED[2..]);
    with_vconsole_font(&dir);
    let (_lp, app, _) = boot(1920, 1080, &dir);
    assert_eq!(app.font_name(), default_font("terminus"));
}

/// With vconsole.conf naming `ter-124n`, no font named and no font file
/// installed, vtium draws its built-in font, not vconsole's.
#[test]
fn with_vconsoles_font_set_and_no_font_files_vtium_draws_its_built_in_font() {
    let dir = Scratch::new("default-font-vconsole-none");
    package(&dir, &[]);
    with_vconsole_font(&dir);
    let (_lp, app, _) = boot(640, 480, &dir);
    assert_eq!(app.font_name(), "vtium-builtin");
}

/// A head whose look is `vt-console` draws that look's Terminus, and one
/// whose look is `builtin` the built-in font, each over the top level's
/// `font-name`. A head with no look, or whose look has no section, draws
/// `default`, which takes the top level's `font-name`.
///
/// References:
/// - ADR-1204 D16: which look a head draws, and the names of the built-in
///   looks reaching them with no section.
#[test]
fn a_head_s_built_in_look_wins_over_the_top_level_s_font() {
    let dir = Scratch::new("default-font-looks");
    package(&dir, &PACKAGED);
    for (look, drawn) in [
        ("vt-console", "vt-console.terminus"),
        ("builtin", "vtium-builtin"),
        ("default", "ter-v16n"),
        ("gone", "ter-v16n"),
    ] {
        let heads = format!(
            "version = 1\n[display-group desk]\nlook = {look}\n[rules]\ndisplay * -> desk\ninput * -> desk\n"
        );
        let (_lp, app, lines) =
            boot_with(1920, 1080, &dir, &["--font-name=ter-v16n"], Some(&heads));
        assert_eq!(app.font_name(), drawn, "look {look}: {lines:?}");
    }
}

/// A look a person writes whose font file is missing falls to the end of
/// `default`'s chain, Terminus, and logs one line that names the file;
/// the top level's `font-name` under `default` falls the same way. A
/// `[look vt-console]` section's font heads that look's own chain.
///
/// References:
/// - ADR-1204 D16: where a look that a person writes falls, the top
///   level's `font-name` falling the same way, and a section that adjusts
///   a built-in look.
#[test]
fn a_font_a_person_chose_whose_file_is_missing_falls_to_terminus() {
    let dir = Scratch::new("default-font-chosen");
    package(&dir, &PACKAGED);
    let gone = dir.join("Gone.ttf");
    std::fs::create_dir_all(dir.join("frits")).expect("the frits' directory");
    std::fs::write(
        dir.join("frits/mine.vtfrit"),
        format!("source=outline:{}\n", gone.display()),
    )
    .expect("the set");
    let line = |look: &str| {
        format!(
            "look {look}: using terminus instead of mine because the font file {} is missing.",
            gone.display()
        )
    };
    let written = "version = 1\n[look own]\nfont-name = mine\n[display-group desk]\nlook = own\n[rules]\ndisplay * -> desk\ninput * -> desk\n";
    let (_lp, app, lines) = boot_with(1920, 1080, &dir, &[], Some(written));
    assert_eq!(app.font_name(), "mine.terminus");
    assert!(about_chain(&lines).contains(&&line("own")), "{lines:?}");
    let (_lp, app, lines) = boot_with(1920, 1080, &dir, &["--font-name=mine"], None);
    assert_eq!(app.font_name(), "mine.terminus");
    assert!(about_chain(&lines).contains(&&line("default")), "{lines:?}");
    let adjusted = "version = 1\n[look vt-console]\nfont-name = mine\n[display-group desk]\nlook = vt-console\n[rules]\ndisplay * -> desk\ninput * -> desk\n";
    let (_lp, app, lines) = boot_with(1920, 1080, &dir, &[], Some(adjusted));
    assert_eq!(app.font_name(), "vt-console.terminus");
    assert!(
        about_chain(&lines).contains(&&line("vt-console")),
        "{lines:?}"
    );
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

#[test]
fn a_missing_text_family_falls_to_terminus() {
    let dir = Scratch::new("missing-family");
    package(&dir, &PACKAGED);
    std::fs::create_dir_all(dir.join("frits")).expect("the frits' directory");
    std::fs::write(
        dir.join("frits/mine.vtfrit"),
        format!(
            "cell=8x16\nsource=outline:{}\nstyle=bold\nsource=font:VT420 Missing\n",
            dir.join("fonts/CulletMono-Bold.ttf").display()
        ),
    )
    .expect("the set");
    // Silence is no evidence that the family is missing.
    let (_lp, app, _) = boot_with(1920, 1080, &dir, &["--font-name=mine"], None);
    assert_eq!(app.font_name(), "mine");
    let _wait = vtium::helper::CellWait::new(std::time::Duration::from_secs(30));
    let helper = stand_in::real_helper(&dir.join("requests"), None);
    let (_lp, app, lines) =
        boot_helped(1920, 1080, &dir, &["--font-name=mine"], None, Some(helper));
    assert_eq!(app.font_name(), "mine.terminus", "{lines:?}");
}

/// A set with a stated cell and a family that the font helper cannot find.
fn family_set(name: &str, text: &str) -> Scratch {
    let dir = Scratch::new(name);
    let fonts = dir.join("fonts");
    std::fs::create_dir_all(&fonts).expect("the fonts' folder");
    let terminus = include_bytes!("../../vtium-font/data/ter-u16n.bdf");
    for name in ["ter-u16n.bdf.gz", "ter-u16b.bdf.gz"] {
        std::fs::write(fonts.join(name), terminus).expect("Terminus");
    }
    package(&dir, &[]);
    std::fs::create_dir_all(dir.join("frits")).expect("the frits' directory");
    std::fs::write(dir.join("frits/mine.vtfrit"), text).expect("the set");
    dir
}

#[test]
fn a_larger_bitmap_refuses_only_the_cell_even_with_a_missing_family() {
    let dir = family_set(
        "mixed-bitmap",
        "cell=8x16\nsource=builtin:unscii-8\nsource=builtin:unifont\nsource=font:VT420 Missing\n",
    );
    let _wait = vtium::helper::CellWait::new(std::time::Duration::from_secs(30));
    let helper = stand_in::real_helper(&dir.join("requests"), None);
    let (_lp, app, lines) =
        boot_helped(1920, 1080, &dir, &["--font-name=mine"], None, Some(helper));
    assert_eq!(app.font_name(), "mine", "{lines:?}");
    assert_eq!(app.cells(), [(8, 16)]);
    assert!(
        lines.iter().any(|l| l.contains("does not fit")),
        "{lines:?}"
    );
}

#[test]
fn a_stated_cell_below_the_minimum_skips_the_font_even_on_timeout() {
    let dir = family_set("small-cell", "cell=8x16\nsource=font:Example\n");
    let written = "version = 1\n[look own]\nfont-name = mine\nmin-cell = 10x20\n[display-group desk]\nlook = own\n[rules]\ndisplay * -> desk\ninput * -> desk\n";
    let (_lp, app, lines) = boot_with(1920, 1080, &dir, &[], Some(written));
    assert_eq!(app.font_name(), "mine.terminus", "{lines:?}");
    assert!(
        about_chain(&lines)
            .iter()
            .any(|l| l.contains("min-cell 10x20")),
        "{lines:?}"
    );
}

#[test]
fn a_missing_text_family_with_a_later_source_does_not_promise_the_built_in_font() {
    let dir = family_set(
        "missing-first",
        "cell=10x20\nsource=font:VT420 Missing\nsource=builtin:unscii-8\n",
    );
    let _wait = vtium::helper::CellWait::new(std::time::Duration::from_secs(30));
    let helper = stand_in::real_helper(&dir.join("requests"), None);
    let (_lp, app, lines) =
        boot_helped(1920, 1080, &dir, &["--font-name=mine"], None, Some(helper));
    assert_eq!(app.font_name(), "mine.terminus", "{lines:?}");
    let warning = lines
        .iter()
        .find(|line| line.contains("source=font:VT420 Missing"))
        .expect("the reason");
    assert!(!warning.contains("built-in font"), "{warning}");
}
