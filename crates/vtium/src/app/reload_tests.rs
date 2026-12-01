//! The reload in one process: a console's session, screen and scrollback
//! stay through a reload, the keys that apply at once change what the head
//! draws, what a program chose stays, and a key that waits changes
//! nothing. Each seat runs a real session, `sleep`, on a pty, so that a
//! console counts as running, and the tests count turns, never the clock.
//!
//! References:
//! - ADR-1406 D2 to D5: what a reload reads and applies, the classes, and what a program chose.
#![expect(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    reason = "a test's clock is the host's, and a test fails by panicking"
)]

use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use vtium_platform::event_loop::Loop;
use vtium_platform::vt::FakeVt;
use vtium_term::{Palette, Rgb};

use super::App;
use super::reload::{Refused, Waits};
use super::tests::{Still, no_fonts, shown_at};
use crate::config;
use crate::config::keys;
use crate::scratch::Scratch;

/// Writes `text` as `dir`'s vtium.conf, readable by everyone and written
/// by its owner alone, as the ownership check asks.
fn conf(dir: &Path, text: &str) {
    let path = dir.join("vtium.conf");
    std::fs::write(&path, text).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
}

/// The seat on one display, its configuration read from `dir`'s vtium.conf
/// holding `text` with `check-config`'s reader, which skips the ownership
/// check, since the system's temporary directory, where a unit test's
/// scratch directory is, is writable by everyone. The ownership check
/// itself is the start's, and `tests/reload_signal.rs` reloads through
/// it. The seat is shown, its console running
/// `sleep` on a pty, with a screen of numbered lines and some of them in
/// its scrollback.
fn seat(dir: &Path, text: &str) -> (Loop<App>, App) {
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    conf(dir, text);
    let configdir = format!("--configdir={}", dir.display());
    let args: Vec<OsString> = [
        configdir.as_str(),
        "--login",
        "--",
        "/bin/sh",
        "-c",
        "exec sleep 30",
    ]
    .iter()
    .map(OsString::from)
    .collect();
    let loaded = config::load(&args, &mut config::read_bytes);
    assert_eq!(loaded.reports, [], "the seat's configuration");
    let mut lp: Loop<App> = Loop::new().unwrap();
    let mut app = App::new(
        loaded.config,
        Box::new(FakeVt::new()),
        lp.handle(),
        Rc::new(Instant::now),
        vec![("PATH".into(), "/usr/bin:/bin".into())],
    );
    app.set_font_sources(no_fonts());
    app.set_heads(crate::head::rules(&loaded.path, &loaded.file));
    app.set_config_reader(Box::new(move || {
        config::load(&args, &mut config::read_bytes)
    }));
    app.add_video(
        std::path::PathBuf::from("/dev/mem0"),
        Box::new(Still::new(&[(1, "A")])),
    );
    shown_at(&mut app, Instant::now());
    app.start();
    for _ in 0..1000 {
        if app.pty().is_some() {
            break;
        }
        lp.dispatch(Some(Duration::from_millis(10)), &mut app)
            .unwrap();
        app.turn(Instant::now());
    }
    assert!(app.pty().is_some(), "the session runs");
    let lines: String = (0..40).map(|n| format!("line {n}\r\n")).collect();
    app.term_mut().unwrap().parse(lines.as_bytes(), &mut |_| {});
    app.turn(Instant::now());
    (lp, app)
}

/// What a reload must keep of the shown console: its session's process,
/// and every line of text it holds, its scrollback's and then its
/// screen's, empty lines left out, since a grid that shrinks moves lines
/// from the screen into the scrollback.
fn kept(app: &App) -> (Option<u32>, Vec<String>) {
    use vtium_term::Content;
    let pid = app.pty().and_then(|p| p.child_id());
    let screen = app.term().unwrap().terminal.screen();
    let text = screen
        .scrollback()
        .chain(screen.lines().iter())
        .map(|line| {
            line.cells()
                .iter()
                .map(|c| match c.content() {
                    Content::Char(ch) => ch,
                    Content::Empty | Content::Cluster(_) => ' ',
                })
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .filter(|l| !l.is_empty())
        .collect();
    (pid, text)
}

/// The color `i` the shown console draws.
fn color(app: &App, i: u8) -> Rgb {
    app.term().unwrap().terminal.palette().color(i)
}

// A reload of a vtium.conf that changes keys that apply at once changes
// what the head draws and how the seat behaves, while the console keeps
// its session, its screen and its scrollback. The font's size, the color
// scheme, the bell, the switches a program's sequences need, the blank's
// timeout, the notices' setting and the pointer theme all take their new
// values, and no key waits.
#[test]
fn a_reload_applies_the_keys_that_apply_at_once_and_keeps_the_session() {
    let dir = Scratch::new("reload-live");
    let (mut lp, mut app) = seat(
        &dir,
        "font-size = 16\npalette = legacy\nbell\nno-program-blank\nno-clipboard-write\ndpms-timeout = 0\nallow-font-ops\nosd = minimal\n",
    );
    let before = kept(&app);
    assert!(
        app.term().unwrap().terminal.screen().scrollback_lines() > 0,
        "some lines are in the scrollback"
    );
    assert_eq!(before.1.len(), 40, "every line written");
    let cells = app.cells();
    conf(
        &dir,
        "font-size = 8\npalette = nord\nno-bell\nprogram-blank\nclipboard-write\ndpms-timeout = 600\nno-allow-font-ops\nosd = off\npointer-theme = /nonexistent/vtium-reload.svg\n",
    );
    assert_eq!(app.reload(), Ok(Vec::new()), "no key waits");
    // the new pointer theme's store takes the heights its displays ask
    // for, as an SVG pointer file's does
    app.pointer_store(0).take_heights();
    app.turn(Instant::now());
    assert_eq!(kept(&app), before, "the session, screen and scrollback");
    assert_ne!(app.cells(), cells, "the font's size");
    let nord = Palette::named("nord").unwrap();
    assert_eq!(color(&app, 1), nord.color(1), "the color scheme");
    assert_eq!(app.term().unwrap().terminal.palette().bg(), nord.bg());
    assert!(!app.bell);
    assert!(app.program_blank);
    assert!(app.clipboard_write);
    assert_eq!(app.dpms_timeout, Some(Duration::from_secs(600)));
    assert!(app.blank.deadline().is_some(), "the blank's timer runs");
    assert_eq!(app.config.text(&keys::OSD), Some("off"));
    // the frame drawn after the reload draws the pointer from the new
    // theme's store, which the display asks for its height
    let t = Instant::now();
    super::tests::settle(&mut lp, &mut app, t);
    assert!(
        !app.pointer_store(0).asked().is_empty(),
        "the display draws the new pointer theme's store"
    );
}

// A program's own colors stay through a reload that changes the color
// scheme: color 1, which the program set with OSC 4, keeps the program's
// value, while every other color takes the new scheme's at once. OSC 104
// then returns color 1 to the new scheme's.
#[test]
fn a_color_a_program_set_stays_until_the_program_resets_it() {
    let dir = Scratch::new("reload-osc4");
    let (_lp, mut app) = seat(&dir, "palette = legacy\n");
    app.term_mut()
        .unwrap()
        .parse(b"\x1b]4;1;rgb:12/34/56\x07", &mut |_| {});
    let own = Rgb::new(0x12, 0x34, 0x56);
    assert_eq!(color(&app, 1), own);
    conf(&dir, "palette = nord\n");
    assert_eq!(app.reload(), Ok(Vec::new()));
    let nord = Palette::named("nord").unwrap();
    assert_eq!(color(&app, 1), own, "the program's color");
    assert_eq!(color(&app, 2), nord.color(2), "the new scheme's color");
    app.term_mut()
        .unwrap()
        .parse(b"\x1b]104;1\x07", &mut |_| {});
    assert_eq!(color(&app, 1), nord.color(1), "reset to the new scheme");
}

// A font a program switched to with OSC 50 stays through a reload that
// changes the configured font size, and a reload that configures the font
// and the size the switch shows ends the switch with nothing on screen
// changed. A font trial that runs is left as it is, even by a reload that
// configures the font and the size it shows.
#[test]
fn a_font_a_program_switched_to_and_a_trial_stay_through_a_reload() {
    let dir = Scratch::new("reload-osc50");
    let (_lp, mut app) = seat(&dir, "font-size = 16\nallow-font-ops\n");
    let t = Instant::now();
    app.term_mut()
        .unwrap()
        .parse(b"\x1b]50;unscii-8\x07", &mut |_| {});
    app.turn(t);
    let head = app.heads.first().unwrap();
    assert!(head.switched.is_some(), "the program switched the font");
    let (font, size) = (head.chosen().clone(), head.font_size);
    conf(&dir, "font-size = 24\nallow-font-ops\n");
    assert_eq!(app.reload(), Ok(Vec::new()));
    let head = app.heads.first().unwrap();
    assert!(head.switched.is_some(), "the switch stays");
    assert_eq!(head.chosen().name(size, "C"), font.name(size, "C"));
    assert_eq!(head.font_size, size);
    // a reload that configures the font and the size the switch shows
    // ends the switch, and the font on screen stays
    conf(
        &dir,
        "font-name = unscii-8\nfont-size = 16\nallow-font-ops\n",
    );
    assert_eq!(app.reload(), Ok(Vec::new()));
    let head = app.heads.first().unwrap();
    assert!(head.switched.is_none(), "the switch ends");
    assert_eq!(head.chosen().name(size, "C"), font.name(size, "C"));
    assert_eq!(head.font_size, size);
    // a trial runs, and a reload leaves it as it is
    app.term_mut()
        .unwrap()
        .parse(b"\x1b]50;trial:20:unifont\x07", &mut |_| {});
    app.turn(t);
    let head = app.heads.first().unwrap();
    assert!(head.trial.is_some(), "the trial runs");
    let tried = (head.chosen().name(20, "C").to_owned(), head.font_size);
    // the reload configures the font and the size the trial shows, which
    // would end a plain switch, and the trial goes on as it was
    conf(
        &dir,
        "font-name = unifont\nfont-size = 20\nallow-font-ops\n",
    );
    assert_eq!(app.reload(), Ok(Vec::new()));
    let head = app.heads.first().unwrap();
    assert!(head.trial.is_some(), "the trial still runs");
    assert!(head.switched.is_some(), "the trial's switch stays");
    assert_eq!(
        (head.chosen().name(20, "C").to_owned(), head.font_size),
        tried
    );
}

// A key that only a restart changes, and a key that each console takes at
// its next session, are each named once with what they wait for, and the
// restart's key keeps its running value. A second reload of the same file
// names nothing, since nothing changed since the first.
#[test]
fn a_key_that_waits_is_named_once_and_keeps_its_running_value() {
    let dir = Scratch::new("reload-waits");
    let (_lp, mut app) = seat(&dir, "cluster-width = double\nterm = xterm-256color\n");
    conf(&dir, "cluster-width = single\nterm = vtium\n");
    assert_eq!(
        app.reload(),
        Ok(vec![
            (Waits::Restart, "cluster-width"),
            (Waits::NextSession, "term"),
        ])
    );
    assert_eq!(app.config.text(&keys::CLUSTER_WIDTH), Some("double"));
    assert_eq!(app.config.text(&keys::TERM), Some("vtium"));
    assert_eq!(app.reload(), Ok(Vec::new()), "named once");
}

// A reload that cannot read vtium.conf, because a directory stands at its
// path, changes nothing: the running configuration stays, and the reload
// says why. A file with a value a key cannot take changes nothing either.
#[test]
fn a_vtium_conf_that_cannot_be_read_or_has_an_error_changes_nothing() {
    let dir = Scratch::new("reload-unread");
    let (_lp, mut app) = seat(&dir, "font-size = 16\npalette = legacy\n");
    let cells = app.cells();
    let path = dir.join("vtium.conf");
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert_eq!(app.reload(), Err(Refused::Untrusted));
    std::fs::remove_dir(&path).unwrap();
    assert_eq!(app.reload(), Err(Refused::Missing));
    conf(&dir, "font-size = big\npalette = nord\n");
    assert_eq!(app.reload(), Err(Refused::Invalid));
    assert_eq!(app.config.number(&keys::FONT_SIZE), Some(16));
    assert_eq!(app.config.text(&keys::PALETTE), Some("legacy"));
    assert_eq!(app.cells(), cells);
    let legacy = Palette::named("legacy").unwrap();
    assert_eq!(color(&app, 1), legacy.color(1));
}
