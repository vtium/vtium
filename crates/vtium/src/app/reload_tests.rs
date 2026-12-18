//! The reload in one process: a console's session, screen and scrollback
//! stay through a reload, the keys that apply at once change what the head
//! draws, what a program chose stays, and a key that waits changes
//! nothing. Each seat runs a real session, `sleep`, on a pty, so that a
//! console counts as running, and the tests count turns, never the clock.
//!
//! References:
//! - ADR-1406 D1: what systemd is told while a reload runs.
//! - ADR-1406 D2 to D5: what a reload reads and applies, the classes, and what a program chose.
#![expect(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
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
use crate::control::Who;
use crate::scratch::Scratch;

/// Writes `text` as `dir`'s vtium.conf, readable by everyone and written
/// by its owner alone, as the ownership check asks.
pub(super) fn conf(dir: &Path, text: &str) {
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
    seat_on(dir, text, &[(1, "A")])
}

/// [`seat`] on a video device with the displays `ids`, by their ids and
/// names, each head's console running `sleep` and holding its own
/// numbered lines.
pub(super) fn seat_on(dir: &Path, text: &str, ids: &[(u32, &'static str)]) -> (Loop<App>, App) {
    seat_on_vt(dir, text, ids, None)
}

/// [`seat_on`] on VT `vt`, which builds the heads that run there, or with
/// no VT, where every head runs.
pub(super) fn seat_on_vt(
    dir: &Path,
    text: &str,
    ids: &[(u32, &'static str)],
    vt: Option<u16>,
) -> (Loop<App>, App) {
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
        Box::new(vt.map_or_else(FakeVt::new, FakeVt::with_number)),
        lp.handle(),
        Rc::new(Instant::now),
        vec![("PATH".into(), "/usr/bin:/bin".into())],
    );
    app.set_font_sources(no_fonts());
    app.set_heads(crate::head::rules(&loaded.path, &loaded.file).on_vt(vt));
    app.set_config_reader(Box::new(move || {
        config::load(&args, &mut config::read_bytes)
    }));
    app.add_video(
        std::path::PathBuf::from("/dev/mem0"),
        Box::new(Still::new(ids)),
    );
    shown_at(&mut app, Instant::now());
    app.start();
    let running = |app: &App| {
        app.heads
            .iter()
            .filter(|h| !h.notice_only && !h.views.is_empty())
            .all(|h| h.pty().is_some())
    };
    for _ in 0..1000 {
        if running(&app) {
            break;
        }
        lp.dispatch(Some(Duration::from_millis(10)), &mut app)
            .unwrap();
        app.turn(Instant::now());
    }
    assert!(app.pty().is_some() && running(&app), "the sessions run");
    for head in app.heads.iter_mut().filter(|h| h.pty().is_some()) {
        let name = head.name().to_owned();
        let lines: String = (0..40).map(|n| format!("{name} {n}\r\n")).collect();
        head.console
            .session
            .term_mut()
            .parse(lines.as_bytes(), &mut |_| {});
    }
    app.turn(Instant::now());
    (lp, app)
}

/// What a reload answers when `list` waits, each item with what it waits
/// for.
fn waits(list: &[(Waits, &str)]) -> super::reload::Reloaded {
    Ok(list.iter().map(|&(w, k)| (w, k.to_owned())).collect())
}

/// What a reload must keep of the shown console: its session's process,
/// and every line of text it holds, its scrollback's and then its
/// screen's, empty lines left out, since a grid that shrinks moves lines
/// from the screen into the scrollback. The scrollback's rows that still
/// wait to be rewrapped at a new width are rewrapped first, so that they
/// are read too.
fn kept(app: &mut App) -> Kept {
    let h = app.focus.unwrap_or(0);
    kept_of(app, h)
}

/// A console's session's process and its text, as [`kept`] reads them.
pub(super) type Kept = (Option<u32>, Vec<String>);

/// [`kept`] for head `h`'s shown console.
pub(super) fn kept_of(app: &mut App, h: usize) -> Kept {
    use vtium_term::Content;
    let head = app.heads.get_mut(h).unwrap();
    head.console
        .session
        .term_mut()
        .terminal
        .screen_mut()
        .rewrap_scrollback();
    let pid = head.pty().and_then(|p| p.child_id());
    let screen = head.console.session.term().terminal.screen();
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
pub(super) fn color(app: &App, i: u8) -> Rgb {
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
    let before = kept(&mut app);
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
    assert_eq!(kept(&mut app), before, "the session, screen and scrollback");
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
// changed.
#[test]
fn a_font_a_program_switched_to_stays_through_a_reload() {
    let dir = Scratch::new("reload-osc50");
    let (_lp, mut app) = seat(&dir, "font-size = 16\nallow-font-ops\n");
    let t = Instant::now();
    app.term_mut()
        .unwrap()
        .parse(b"\x1b]50;vtium-builtin\x07", &mut |_| {});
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
        "font-name = vtium-builtin\nfont-size = 16\nallow-font-ops\n",
    );
    assert_eq!(app.reload(), Ok(Vec::new()));
    let head = app.heads.first().unwrap();
    assert!(head.switched.is_none(), "the switch ends");
    assert_eq!(head.chosen().name(size, "C"), font.name(size, "C"));
    assert_eq!(head.font_size, size);
}

// A key that only a restart changes, and a key that each console takes at
// its next session, are each named once with what they wait for, and the
// restart's key keeps its running value. A second reload of the same file
// names nothing, since nothing changed since the first.
#[test]
fn a_key_that_waits_is_named_once_and_keeps_its_running_value() {
    let dir = Scratch::new("reload-waits");
    let (_lp, mut app) = seat(&dir, "display-wait = 5\nterm = xterm-256color\n");
    conf(&dir, "display-wait = 9\nterm = vtium\n");
    assert_eq!(
        app.reload(),
        waits(&[
            (Waits::Restart, "display-wait"),
            (Waits::NextSession, "term")
        ])
    );
    assert_eq!(app.config.number(&keys::DISPLAY_WAIT), Some(5));
    assert_eq!(app.config.text(&keys::TERM), Some("vtium"));
    assert_eq!(app.reload(), Ok(Vec::new()), "named once");
}

/// What the shown console's terminal does with the keys that wait for a
/// console's next session: the bytes Backspace sends, the width rule of
/// a syllable, the answer to XTGETTCAP for TN, whether the cursor a
/// session starts with blinks, and in a build with right-to-left text the
/// direction of a paragraph nobody wrote yet.
fn next_session_keys(app: &mut App) -> (Vec<u8>, vtium_term::ClusterWidth, Vec<u8>, bool, String) {
    use vtium_term::{Key, Mods};
    let term = app.term_mut().unwrap();
    term.terminal.take_replies();
    term.terminal
        .key(&Key::press(0xff08, 0, Mods::empty(), None));
    let backspace = term.terminal.take_replies();
    let _ = term.terminal.input(b"\x1bP+q544e\x1b\\");
    let tn = term.terminal.take_replies();
    #[cfg(feature = "bidi")]
    let direction = format!("{:?}", term.terminal.screen().paragraph());
    #[cfg(not(feature = "bidi"))]
    let direction = String::new();
    (
        backspace,
        term.terminal.screen().cluster_width(),
        tn,
        term.terminal.cursor_blinks(),
        direction,
    )
}

// After a reload, each key that waits for a console's next session is
// named so, and the running session keeps the values it started with.
// When its program ends, the console starts it again from a reset that
// takes the reloaded values: `backspace-delete`, `TERM`'s table,
// `text-direction`, `cluster-width` and the cursor's blink. A key only a
// restart changes keeps its running value through the new session too.
//
// References:
// - ADR-1406 D3, its edit of 2026-12-02: the keys that wait reach each console's next session, at the reset that starts it.
#[test]
fn a_reload_reaches_the_next_session_a_console_starts_again() {
    let dir = Scratch::new("reload-respawn");
    let (mut lp, mut app) = seat(
        &dir,
        "no-backspace-delete\ncluster-width = double\nterm = kmscon\nblink\ntext-direction = ltr\ndisplay-wait = 5\n",
    );
    let started = next_session_keys(&mut app);
    conf(
        &dir,
        "backspace-delete\ncluster-width = single\nterm = xterm-vtium\nno-blink\ntext-direction = rtl\ndisplay-wait = 9\n",
    );
    let mut named = app.reload().unwrap();
    named.sort_by(|a, b| (a.0.code(), &a.1).cmp(&(b.0.code(), &b.1)));
    assert_eq!(
        named,
        [
            (Waits::NextSession, "backspace-delete".to_owned()),
            (Waits::NextSession, "cluster-width".to_owned()),
            (Waits::NextSession, "term".to_owned()),
            (Waits::NextSession, "text-direction".to_owned()),
            (Waits::Restart, "display-wait".to_owned()),
        ]
    );
    app.turn(Instant::now());
    assert_eq!(
        next_session_keys(&mut app),
        started,
        "the running session keeps its values"
    );
    let pid = app.pty().and_then(|p| p.child_id()).unwrap();
    let _ = rustix::process::kill_process(
        rustix::process::Pid::from_raw(i32::try_from(pid).unwrap()).unwrap(),
        rustix::process::Signal::KILL,
    );
    let again = |app: &App| {
        app.pty()
            .and_then(|p| p.child_id())
            .is_some_and(|p| p != pid)
    };
    for _ in 0..1000 {
        if again(&app) {
            break;
        }
        lp.dispatch(Some(Duration::from_millis(10)), &mut app)
            .unwrap();
        app.turn(Instant::now());
    }
    assert!(again(&app), "the console's program starts again");
    let (backspace, width, tn, blinks, direction) = next_session_keys(&mut app);
    assert_eq!(backspace, [0x7f], "backspace-delete");
    assert_eq!(width, vtium_term::ClusterWidth::Single, "cluster-width");
    assert_ne!(tn, started.2, "TERM's table");
    assert!(!blinks, "the cursor's blink");
    #[cfg(feature = "bidi")]
    assert_ne!(direction, started.4, "text-direction");
    #[cfg(not(feature = "bidi"))]
    let _ = direction;
    assert_eq!(app.config.number(&keys::DISPLAY_WAIT), Some(5));
}

/// Sends `reload` on a new connection to the control socket at `path`
/// and turns the seat until the answer comes, at most 100 turns.
pub(super) fn ask_over_socket(lp: &mut Loop<App>, app: &mut App, path: &Path) -> String {
    send_over_socket(lp, app, path, b"reload")
}

/// Sends the request `line` as [`ask_over_socket`] sends `reload`.
fn send_over_socket(lp: &mut Loop<App>, app: &mut App, path: &Path, line: &[u8]) -> String {
    use rustix::net::{RecvFlags, SendFlags, SocketAddrUnix};
    let conn = rustix::net::socket(
        rustix::net::AddressFamily::UNIX,
        rustix::net::SocketType::SEQPACKET,
        None,
    )
    .unwrap();
    rustix::net::connect(&conn, &SocketAddrUnix::new(path).unwrap()).unwrap();
    rustix::net::send(&conn, line, SendFlags::empty()).unwrap();
    let mut bytes = [0_u8; 256];
    for _ in 0..100 {
        lp.dispatch(Some(Duration::from_millis(10)), app).unwrap();
        app.turn(Instant::now());
        if let Ok((got, _)) = rustix::net::recv(&conn, &mut bytes, RecvFlags::DONTWAIT) {
            return String::from_utf8_lossy(bytes.get(..got).unwrap()).into_owned();
        }
    }
    panic!("no answer on the control socket");
}

// A request on the control socket from a user logged in on one of the
// console's consoles reloads vtium.conf at the turn's end and gets that
// reload's answer: `ok` and each changed key that waits. The color scheme
// applies at once. The test's user stands in for that user: the vtium
// runs as another user, and the test's user owns the session's `sleep`,
// whose controlling terminal is the console's pty.
#[test]
fn a_request_on_the_control_socket_reloads_and_gets_the_keys_that_wait() {
    let dir = Scratch::new("reload-control");
    let (mut lp, mut app) = seat(
        &dir,
        "palette = legacy
term = xterm-256color
",
    );
    let path = dir.join("control");
    let me = rustix::process::geteuid().as_raw();
    let who = Who::with(me.wrapping_add(1), Path::new("/proc"));
    app.listen_control_for(crate::control::bind_at(&path).unwrap(), who);
    conf(
        &dir,
        "palette = nord
term = vtium
",
    );
    assert_eq!(
        ask_over_socket(&mut lp, &mut app, &path),
        "ok next-session=term"
    );
    let nord = Palette::named("nord").unwrap();
    assert_eq!(color(&app, 1), nord.color(1), "the color scheme");
    assert_eq!(app.config.text(&keys::TERM), Some("vtium"));
}

// `next-session` says that a new vtium.conf is installed and waits: vtium
// answers `ok` and changes nothing while the session runs. When the
// session ends, vtium reads the file as a reload does before the console's
// next session starts, so that login draws the new color scheme and takes
// the keys that wait for a console's next session.
//
// References:
// - The UI spec's Fonts and looks, decision 2: away from the console, the next login on a VT takes the change.
#[test]
fn a_file_that_waits_for_the_next_session_applies_when_a_session_ends() {
    let dir = Scratch::new("reload-next-session");
    let (mut lp, mut app) = seat(&dir, "palette = legacy\nno-backspace-delete\n");
    let path = dir.join("control");
    let me = rustix::process::geteuid().as_raw();
    let who = Who::with(me.wrapping_add(1), Path::new("/proc"));
    app.listen_control_for(crate::control::bind_at(&path).unwrap(), who);
    let legacy = color(&app, 1);
    conf(&dir, "palette = nord\nbackspace-delete\n");
    assert_eq!(
        send_over_socket(&mut lp, &mut app, &path, b"next-session"),
        "ok"
    );
    for _ in 0..10 {
        lp.dispatch(Some(Duration::from_millis(10)), &mut app)
            .unwrap();
        app.turn(Instant::now());
    }
    assert_eq!(color(&app, 1), legacy, "the running session keeps its look");
    let pid = app.pty().and_then(|p| p.child_id()).unwrap();
    let _ = rustix::process::kill_process(
        rustix::process::Pid::from_raw(i32::try_from(pid).unwrap()).unwrap(),
        rustix::process::Signal::KILL,
    );
    let again = |app: &App| {
        app.pty()
            .and_then(|p| p.child_id())
            .is_some_and(|p| p != pid)
    };
    for _ in 0..1000 {
        if again(&app) {
            break;
        }
        lp.dispatch(Some(Duration::from_millis(10)), &mut app)
            .unwrap();
        app.turn(Instant::now());
    }
    assert!(again(&app), "the console's program starts again");
    let nord = Palette::named("nord").unwrap();
    assert_eq!(color(&app, 1), nord.color(1), "the color scheme");
    let (backspace, ..) = next_session_keys(&mut app);
    assert_eq!(backspace, [0x7f], "the next session's backspace-delete");
    // the file applied once: a second session's end reads nothing again
    conf(&dir, "palette = legacy\nbackspace-delete\n");
    let pid = app.pty().and_then(|p| p.child_id()).unwrap();
    let _ = rustix::process::kill_process(
        rustix::process::Pid::from_raw(i32::try_from(pid).unwrap()).unwrap(),
        rustix::process::Signal::KILL,
    );
    let again = |app: &App| {
        app.pty()
            .and_then(|p| p.child_id())
            .is_some_and(|p| p != pid)
    };
    for _ in 0..1000 {
        if again(&app) {
            break;
        }
        lp.dispatch(Some(Duration::from_millis(10)), &mut app)
            .unwrap();
        app.turn(Instant::now());
    }
    assert!(again(&app), "the console's program starts again");
    assert_eq!(color(&app, 1), nord.color(1), "no second reload");
}

// A request from a user who is neither root, the user vtium runs as, nor
// logged in on one of its consoles gets `error not-allowed`, and nothing
// reloads. The vtium runs as another user here and sees no process on its
// consoles, so the test's user is refused, unless it is root.
#[test]
fn a_request_from_a_refused_user_reloads_nothing() {
    if rustix::process::geteuid().is_root() {
        eprintln!("the test runs as root, whom vtium always takes, so it refuses no one");
        return;
    }
    let dir = Scratch::new("reload-refused");
    let (mut lp, mut app) = seat(
        &dir,
        "palette = legacy
",
    );
    let path = dir.join("control");
    let me = rustix::process::geteuid().as_raw();
    let who = Who::with(me.wrapping_add(1), Path::new("/nonexistent"));
    app.listen_control_for(crate::control::bind_at(&path).unwrap(), who);
    conf(
        &dir,
        "palette = nord
",
    );
    assert_eq!(
        ask_over_socket(&mut lp, &mut app, &path),
        "error not-allowed"
    );
    let legacy = Palette::named("legacy").unwrap();
    assert_eq!(color(&app, 1), legacy.color(1), "the color scheme moved");
    assert_eq!(app.config.text(&keys::PALETTE), Some("legacy"));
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

// The key repeat and the pointer's hide time that a reload changes reach
// the seat's running input, and the session keeps running.
#[test]
fn a_reload_gives_the_input_its_new_repeat_and_pointer_hide_time() {
    use vtium_platform::input::{Direct, Input, InputConfig, Keymap};
    let dir = Scratch::new("reload-input");
    let (_lp, mut app) = seat(
        &dir,
        "xkb-repeat-delay = 300\nxkb-repeat-rate = 40\npointer-hide-timeout = 10\n",
    );
    let started = InputConfig::new(300, 40, true).with_pointer_hide(Some(Duration::from_secs(10)));
    app.set_input(Input::new(Direct, Keymap::fallback().unwrap(), started));
    let before = kept(&mut app);
    conf(
        &dir,
        "xkb-repeat-delay = 500\nxkb-repeat-rate = 20\npointer-hide-timeout = 0\n",
    );
    assert_eq!(app.reload(), Ok(Vec::new()), "no key waits");
    assert_eq!(
        app.input.as_ref().unwrap().config(),
        InputConfig::new(500, 20, true).with_pointer_hide(None)
    );
    assert_eq!(kept(&mut app), before, "the session, screen and scrollback");
}

/// A stand-in kernel for which Plymouth runs, whose records a test queues.
struct UnderPlymouth(Rc<std::cell::RefCell<Vec<Vec<u8>>>>);

impl crate::kernel::Kernel for UnderPlymouth {
    fn drain(&mut self) -> std::io::Result<Vec<Vec<u8>>> {
        Ok(std::mem::take(&mut *self.0.borrow_mut()))
    }
    fn console_level(&self) -> u8 {
        7
    }
    fn plymouth_runs(&self) -> bool {
        true
    }
}

// While Plymouth runs, a kernel warning stays off the screen under
// `kernel-messages = after-plymouth`, and a reload to `always` shows the
// next one at once.
#[test]
fn a_reload_of_kernel_messages_changes_who_shows_them() {
    let dir = Scratch::new("reload-kernel");
    let (_lp, mut app) = seat(&dir, "kernel-messages = after-plymouth\n");
    let queued: Rc<std::cell::RefCell<Vec<Vec<u8>>>> = Rc::default();
    app.set_kernel(Box::new(UnderPlymouth(Rc::clone(&queued))));
    let warn = |text: &str| {
        queued
            .borrow_mut()
            .push(format!("4,1,2,-;{text}\n").into_bytes());
    };
    let shown = |app: &App| -> Vec<String> {
        app.heads
            .first()
            .unwrap()
            .kernel_messages()
            .map(str::to_owned)
            .collect()
    };
    warn("held back");
    assert!(app.kernel_ready());
    assert_eq!(shown(&app), Vec::<String>::new(), "Plymouth shows it");
    conf(&dir, "kernel-messages = always\n");
    assert_eq!(app.reload(), Ok(Vec::new()), "no key waits");
    warn("shown");
    assert!(app.kernel_ready());
    assert_eq!(shown(&app), ["shown"]);
}

// `soft-cursor` no longer chooses anything: vtium still accepts it, and
// logs once for each run that it has no effect, whether the first
// vtium.conf or a reload sets it. A reload that sets it again, or sets it
// off and on, logs nothing more.
#[test]
fn soft_cursor_is_logged_once_as_having_no_effect() {
    let line = (
        log::Level::Info,
        "soft-cursor changes nothing, because vtium always draws the mouse pointer into the picture"
            .to_owned(),
    );
    let dir = Scratch::new("reload-soft");
    crate::pointer::said();
    let (_lp, mut app) = seat(&dir, "no-soft-cursor\n");
    assert_eq!(crate::pointer::said(), [], "off, it says nothing");
    conf(&dir, "soft-cursor\n");
    assert_eq!(app.reload(), Ok(Vec::new()), "no key waits");
    assert_eq!(crate::pointer::said(), std::slice::from_ref(&line));
    for text in ["no-soft-cursor\n", "soft-cursor\n"] {
        conf(&dir, text);
        assert_eq!(app.reload(), Ok(Vec::new()));
    }
    assert_eq!(crate::pointer::said(), [], "once for the run");
    let other = Scratch::new("reload-soft-start");
    let (_lp, _app) = seat(&other, "soft-cursor\n");
    assert_eq!(crate::pointer::said(), [line], "set at the start");
}

// A key of the class that applies at once which a running vtium cannot
// change yet is named once, as waiting for a restart, and keeps its
// running value: the font folders, and a raised `sb-size-cap`, since a
// running console keeps the cap its scrollback was made with.
#[test]
fn an_in_place_key_that_cannot_apply_yet_is_named_once_as_waiting() {
    let dir = Scratch::new("reload-not-yet");
    let (_lp, mut app) = seat(
        &dir,
        "font-frits = /nonexistent/vtium-frits-a\nsb-size-cap = 2000\n",
    );
    conf(
        &dir,
        "font-frits = /nonexistent/vtium-frits-b\nsb-size-cap = 3000\n",
    );
    assert_eq!(
        app.reload(),
        waits(&[
            (Waits::Restart, "font-frits"),
            (Waits::Restart, "sb-size-cap")
        ])
    );
    assert_eq!(
        app.config.text(&keys::FONT_FRITS),
        Some("/nonexistent/vtium-frits-a")
    );
    assert_eq!(app.config.number(&keys::SB_SIZE_CAP), Some(2000));
    assert_eq!(app.reload(), Ok(Vec::new()), "named once");
}

// A reload to a font twice the size halves the grid both ways, and the
// console keeps every line of its scrollback, the rows still waiting to
// be rewrapped at the new width included. Under an `sb-size` that the
// smaller screen's lines pass, only the oldest lines past it go.
#[test]
fn a_larger_font_keeps_every_scrollback_line_under_the_cap() {
    let dir = Scratch::new("reload-larger");
    let (_lp, mut app) = seat(&dir, "font-size = 16\n");
    let grid = |app: &App| {
        let screen = app.term().unwrap().terminal.screen();
        (screen.cols(), screen.rows())
    };
    let (cols, rows) = grid(&app);
    let held = app.term().unwrap().terminal.screen().scrollback_lines();
    let before = kept(&mut app);
    conf(&dir, "font-size = 32\n");
    assert_eq!(app.reload(), Ok(Vec::new()));
    app.turn(Instant::now());
    assert_eq!(grid(&app), (cols / 2, rows / 2), "the grid shrank");
    assert_eq!(kept(&mut app), before, "every line");
    // the same with a cap: the scrollback holds every line before the
    // reload, and the rows the smaller screen moves into it pass the cap
    let dir = Scratch::new("reload-larger-cap");
    let cap = held + 2;
    let (_lp, mut app) = seat(&dir, &format!("font-size = 16\nsb-size = {cap}\n"));
    let before = kept(&mut app);
    assert_eq!(before.1.len(), 40, "every line fits under the cap");
    conf(&dir, &format!("font-size = 32\nsb-size = {cap}\n"));
    assert_eq!(app.reload(), Ok(Vec::new()));
    app.turn(Instant::now());
    let after = kept(&mut app);
    let moved = rows - rows / 2;
    let dropped = moved - 2;
    assert_eq!(
        app.term().unwrap().terminal.screen().scrollback_lines(),
        cap,
        "the scrollback is full to its cap"
    );
    assert_eq!(
        after.1,
        before.1.get(dropped..).unwrap(),
        "only the oldest lines past the cap go"
    );
}

// A process that runs under systemd tells its notification socket that
// a reload begins, with `RELOADING=1` and the monotonic clock's time, and
// that it ended, with `READY=1`, for a file that applies and for one that
// does not. The time is no earlier than the moment the reload was asked
// for, since systemd, which notes the clock as it sends SIGHUP under
// `Type=notify-reload`, ignores a `RELOADING=1` from before its signal.
#[test]
fn systemd_hears_reloading_then_ready_for_each_reload() {
    use std::os::unix::net::UnixDatagram;
    let dir = Scratch::new("reload-notify");
    let (_lp, mut app) = seat(&dir, "font-size = 16\n");
    let path = dir.join("notify");
    let systemd = UnixDatagram::bind(&path).unwrap();
    systemd.set_nonblocking(true).unwrap();
    let env = [(OsString::from("NOTIFY_SOCKET"), path.into_os_string())];
    app.set_notifier(crate::survive::notify::Notifier::from_env(&env).unwrap());
    let heard = || -> Vec<String> {
        let mut out = Vec::new();
        let mut buf = [0_u8; 256];
        while let Ok(n) = systemd.recv(&mut buf) {
            out.push(String::from_utf8_lossy(buf.get(..n).unwrap()).into_owned());
        }
        out
    };
    let now = || {
        let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
        let secs = u64::try_from(now.tv_sec).unwrap();
        let nanos = u64::try_from(now.tv_nsec).unwrap();
        secs.saturating_mul(1_000_000).saturating_add(nanos / 1_000)
    };
    let mut asked = now();
    let reloading = |text: &str, asked: u64| {
        text.strip_prefix("RELOADING=1\nMONOTONIC_USEC=")
            .and_then(|t| t.strip_suffix('\n'))
            .is_some_and(|usec| usec.parse::<u64>().is_ok_and(|u| u >= asked))
    };
    conf(&dir, "font-size = 8\n");
    assert_eq!(app.reload(), Ok(Vec::new()));
    let words = heard();
    let [begun, ended] = words.as_slice() else {
        panic!("two words: {words:?}");
    };
    assert!(reloading(begun, asked), "{words:?}");
    assert_eq!(ended, "READY=1\n");
    conf(&dir, "font-size = big\n");
    asked = now();
    assert_eq!(app.reload(), Err(Refused::Invalid));
    let words = heard();
    let [begun, ended] = words.as_slice() else {
        panic!("two words: {words:?}");
    };
    assert!(reloading(begun, asked), "{words:?}");
    assert_eq!(ended, "READY=1\n");
}

// The largest picture and the color registers that a reload changes reach
// the running console's terminal at once.
#[cfg(feature = "images")]
#[test]
fn a_reload_gives_a_running_console_its_new_picture_limits() {
    let dir = Scratch::new("reload-images");
    let (_lp, mut app) = seat(
        &dir,
        "max-graphic-size = 800x600\nnum-color-registers = 256\n",
    );
    conf(
        &dir,
        "max-graphic-size = 1000x700\nnum-color-registers = 64\n",
    );
    assert_eq!(app.reload(), Ok(Vec::new()), "no key waits");
    let limits = app.term().unwrap().terminal.image_limits();
    assert_eq!((limits.graphic, limits.registers), ((1000, 700), 64));
}

/// Two heads, `a` and `b`, each on its own display.
pub(super) const TWO: &str = "version = 1\n[display-group a]\n[display-group b]\n[rules]\ndisplay connector:mem/A -> a\ndisplay connector:mem/B -> b\n";

/// The index of the head named `name`.
pub(super) fn at(app: &App, name: &str) -> usize {
    app.heads.iter().position(|h| h.name() == name).unwrap()
}

/// The ids of the displays the head named `name` draws on.
pub(super) fn ids(app: &App, name: &str) -> Vec<u32> {
    app.heads[at(app, name)]
        .views
        .keys()
        .map(|(_, id)| id.0)
        .collect()
}

/// What a start of the heads again must keep of heads `a` and `b`: each
/// shown console's id, session and text.
pub(super) fn both(app: &mut App) -> Vec<(u64, Kept)> {
    ["a", "b"]
        .iter()
        .map(|name| {
            let h = at(app, name);
            (app.heads[h].console.id, kept_of(app, h))
        })
        .collect()
}

// A reload that changes a rule starts the heads again in place: the
// display moves to the head the rule names now, and every console of
// both heads keeps its id, its session, its screen and its scrollback.
#[test]
fn a_rule_change_moves_a_display_and_keeps_every_session_screen_and_scrollback() {
    let dir = Scratch::new("reheads-rules");
    let (_lp, mut app) = seat_on(&dir, TWO, &[(1, "A"), (2, "B")]);
    let before = both(&mut app);
    assert!(
        before
            .iter()
            .all(|(_, (pid, text))| pid.is_some() && text.len() == 40)
    );
    assert_eq!((ids(&app, "a"), ids(&app, "b")), (vec![1], vec![2]));
    conf(&dir, &TWO.replace("mem/B -> b", "mem/B -> a"));
    assert_eq!(app.reload(), waits(&[]), "nothing waits");
    assert_eq!((ids(&app, "a"), ids(&app, "b")), (vec![1, 2], vec![]));
    assert_eq!(both(&mut app), before);
    // the rule back where it was moves the display back
    conf(&dir, TWO);
    assert_eq!(app.reload(), waits(&[]));
    assert_eq!((ids(&app, "a"), ids(&app, "b")), (vec![1], vec![2]));
    assert_eq!(both(&mut app), before);
}

// A reload that changes `look-clock` and `look-min-fps`, at the top level
// and in a head's section, applies them at once: nothing waits, each head
// reads its new values from its configuration, a head's own over the top
// level's, and every console keeps its session, its screen and its
// scrollback.
//
// References:
// - ADR-1406 D3: the two keys are in the in-place class.
// - ADR-1305 D4 and ADR-1304 D16: a head sets each key for itself.
#[test]
fn a_reload_applies_the_frame_clock_keys_at_once_for_each_head() {
    use crate::config::{LookClock, MinFps};
    use std::num::NonZeroU16;
    let rate = |n| NonZeroU16::new(n).unwrap();
    let dir = Scratch::new("reload-frame-keys");
    let first = format!(
        "look-clock = 30\n{}",
        TWO.replace("[display-group b]", "[display-group b]\nlook-min-fps = any")
    );
    let (_lp, mut app) = seat_on(&dir, &first, &[(1, "A"), (2, "B")]);
    let clocks = |app: &App| {
        ["a", "b"].map(|name| {
            let config = app.head_config(at(app, name));
            (config.look_clock(), config.look_min_fps())
        })
    };
    assert_eq!(
        clocks(&app),
        [
            (LookClock::PerSecond(rate(30)), MinFps::Refresh),
            (LookClock::PerSecond(rate(30)), MinFps::Any)
        ]
    );
    let before = both(&mut app);
    let second = format!(
        "look-clock = off\nlook-min-fps = 50\n{}",
        TWO.replace(
            "[display-group a]",
            "[display-group a]\nlook-clock = 120\nlook-min-fps = any"
        )
    );
    conf(&dir, &second);
    assert_eq!(app.reload(), waits(&[]), "nothing waits");
    assert_eq!(
        clocks(&app),
        [
            (LookClock::PerSecond(rate(120)), MinFps::Any),
            (LookClock::Off, MinFps::PerSecond(rate(50)))
        ]
    );
    // each head's frame clock takes its new rate at the next turn
    #[cfg(all(feature = "gpu", feature = "filters"))]
    assert_eq!(
        ["a", "b"].map(|name| app.heads[at(&app, name)].look_clock),
        [LookClock::PerSecond(rate(120)), LookClock::Off]
    );
    assert_eq!(
        both(&mut app),
        before,
        "every session, screen and scrollback"
    );
}

// A reload that changes `mode` gives the card its new mode policy and
// scans it, so the card sets each display's mode again under the master
// it holds, and the console keeps its session, screen and scrollback.
#[test]
fn a_mode_change_sets_the_modes_again_and_keeps_the_screen() {
    let dir = Scratch::new("reheads-mode");
    let (_lp, mut app) = seat(&dir, "");
    let before = kept(&mut app);
    let still = |app: &mut App| {
        let video = app.videos.get_mut(Path::new("/dev/mem0")).unwrap();
        let still = video.as_any().downcast_mut::<Still>().unwrap();
        (still.policies.clone(), still.hotplugs)
    };
    let (policies, scans) = still(&mut app);
    assert_eq!(policies, []);
    conf(&dir, "mode = 1024x768\n");
    assert_eq!(app.reload(), waits(&[]), "nothing waits");
    let (policies, rescans) = still(&mut app);
    assert_eq!(policies, [(vec![("A", Some((1024, 768)))], false)]);
    assert!(rescans > scans, "the card scans again");
    assert_eq!(kept(&mut app), before);
    assert_eq!(app.heads[0].views.len(), 1, "the display draws again");
}

// A reload that removes a head while it holds a session keeps the head
// running as it was, with its display and its console, and the answer
// names it. Once its last session ends the head goes, and its display
// walks the reloaded rules to the head they name.
#[test]
fn a_removed_head_keeps_its_session_until_it_ends_then_its_display_follows_the_rules() {
    let dir = Scratch::new("reheads-removed");
    let (mut lp, mut app) = seat_on(&dir, TWO, &[(1, "A"), (2, "B")]);
    let h = at(&app, "b");
    let b = kept_of(&mut app, h);
    conf(
        &dir,
        "version = 1\n[display-group a]\n[rules]\ndisplay * -> a\n",
    );
    assert_eq!(app.reload(), waits(&[(Waits::SessionsEnd, "b")]));
    assert_eq!(
        crate::control::answer(&waits(&[(Waits::SessionsEnd, "b")])),
        "ok sessions-end=head:b"
    );
    assert_eq!((ids(&app, "a"), ids(&app, "b")), (vec![1], vec![2]));
    assert!(app.heads[at(&app, "b")].kept_for_sessions);
    let h = at(&app, "b");
    assert_eq!(kept_of(&mut app, h), b, "its session runs");
    // a reload that changes nothing still names the head that waits
    assert_eq!(app.reload(), waits(&[]));
    let pid = b.0.unwrap();
    let _ = rustix::process::kill_process(
        rustix::process::Pid::from_raw(i32::try_from(pid).unwrap()).unwrap(),
        rustix::process::Signal::KILL,
    );
    for _ in 0..1000 {
        if app.heads.iter().all(|h| h.name() != "b") {
            break;
        }
        lp.dispatch(Some(Duration::from_millis(10)), &mut app)
            .unwrap();
        app.turn(Instant::now());
    }
    assert!(app.heads.iter().all(|h| h.name() != "b"), "head b goes");
    assert_eq!(ids(&app, "a"), [1, 2]);
    assert!(app.heads[at(&app, "a")].pty().is_some(), "a's session runs");
}

// Under the split, the drawing process names each head the root
// process's reload order kept for its sessions, then answers with their
// count, so the root process's answer can carry `sessions-end=head:b`.
#[cfg(feature = "split")]
#[test]
fn under_the_split_the_answer_names_a_removed_head_that_holds_a_session() {
    use std::os::fd::AsFd;
    use vtium_broker_protocol::Request;
    use vtium_broker_protocol::{ConfFile, Courier, Got, Head, KeySet, Link, Order, Reloaded};
    let dir = Scratch::new("reheads-removed-split");
    let (mut lp, mut app) = seat_on(&dir, TWO, &[(1, "A"), (2, "B")]);
    let (root, theirs) = Link::pair().unwrap();
    app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
        .unwrap();
    let removed = "version = 1\n[display-group a]\n[rules]\ndisplay * -> a\n";
    conf(&dir, removed);
    let (file, fd) = ConfFile::file(removed.as_bytes()).unwrap().unwrap();
    root.order(&Order::Reload(file), Some(fd.as_fd())).unwrap();
    let mut seen = Vec::new();
    for _ in 0..1000 {
        lp.dispatch(Some(Duration::from_millis(10)), &mut app)
            .unwrap();
        while let Got::Message(Ok(request)) = root.next_request().unwrap() {
            seen.push(request);
        }
        if seen.iter().any(|r| matches!(r, Request::Reloaded(_))) {
            break;
        }
    }
    let answer: Vec<&Request> = seen
        .iter()
        .filter(|r| matches!(r, Request::Reloaded(_) | Request::SessionsEnd { .. }))
        .collect();
    assert_eq!(
        answer,
        [
            &Request::SessionsEnd {
                head: Head::new("b").unwrap()
            },
            &Request::Reloaded(Reloaded::Applied {
                next_session: KeySet::default(),
                restart: KeySet::default(),
                sessions_end: 1,
            }),
        ]
    );
    assert!(app.heads[at(&app, "b")].kept_for_sessions);
}

// A reload that lowers `display-group-consoles-max` below the consoles a head has
// open closes none of them, and no console opens past the new cap.
#[test]
fn a_lowered_cap_closes_no_console_and_opens_none_past_it() {
    let dir = Scratch::new("reheads-cap");
    let file = "version = 1\n[display-group a]\nconsoles = 2\n[rules]\ndisplay * -> a\n";
    let (_lp, mut app) = seat(&dir, file);
    assert_eq!(app.heads[0].console_count(), 2);
    let before = kept(&mut app);
    conf(&dir, &format!("display-group-consoles-max = 1\n{file}"));
    assert_eq!(app.reload(), waits(&[]), "the cap applies");
    assert_eq!(app.heads[0].console_count(), 2, "no console closes");
    assert!(
        !app.open_console(0, Instant::now()),
        "none opens past the cap"
    );
    assert_eq!(app.heads[0].console_count(), 2);
    assert_eq!(kept(&mut app), before);
}

// A reload while another VT shows applies at once what applies at once,
// and starts the heads again only when vtium's VT is shown again.
#[test]
fn a_rebuild_while_another_vt_shows_waits_for_vtiums_vt() {
    let dir = Scratch::new("reheads-hidden");
    let (_lp, mut app) = seat_on(&dir, TWO, &[(1, "A"), (2, "B")]);
    let before = both(&mut app);
    app.vt.leave().unwrap();
    app.turn(Instant::now());
    let video = app.videos.get_mut(Path::new("/dev/mem0")).unwrap();
    video
        .as_any()
        .downcast_mut::<Still>()
        .unwrap()
        .events
        .push(vtium_platform::display::Event::Asleep);
    app.turn(Instant::now());
    assert!(!app.awake && !app.vt.is_active(), "the VT is let go");
    conf(&dir, &TWO.replace("mem/B -> b", "mem/B -> a"));
    assert_eq!(app.reload(), waits(&[]));
    assert_eq!(
        (ids(&app, "a"), ids(&app, "b")),
        (vec![1], vec![2]),
        "it waits"
    );
    app.turn(Instant::now());
    assert_eq!(ids(&app, "b"), [2], "it still waits");
    shown_at(&mut app, Instant::now());
    assert_eq!((ids(&app, "a"), ids(&app, "b")), (vec![1, 2], vec![]));
    assert_eq!(both(&mut app), before);
}

// On VT 1, a reload that moves head b to VT 2 and adds head c there
// builds the heads of VT 1 alone: b keeps running for its session, which
// the answer names, and c is not built. A reload that changes nothing
// leaves b as it runs and still builds no head of VT 2.
//
// References:
// - ADR-1401 D2: the vtium on one VT builds the heads that run there.
// - ADR-1406 D6: a head kept for its sessions.
#[test]
fn a_reload_on_a_vt_builds_the_heads_of_that_vt_alone() {
    let dir = Scratch::new("reheads-own-vt");
    let on_1 = TWO.replace("[display-group b]", "[display-group b]\nvt = 1");
    let moved = format!(
        "{}[display-group c]\nvt = 2\n",
        TWO.replace("[display-group b]", "[display-group b]\nvt = 2")
    );
    let (_lp, mut app) = seat_on_vt(&dir, &on_1, &[(1, "A"), (2, "B")], Some(1));
    let names = |app: &App| -> Vec<(String, bool)> {
        app.heads
            .iter()
            .filter(|h| !h.notice_only)
            .map(|h| (h.name().to_owned(), h.kept_for_sessions))
            .collect()
    };
    let built = |list: &[(&str, bool)]| -> Vec<(String, bool)> {
        list.iter().map(|&(n, k)| (n.to_owned(), k)).collect()
    };
    assert_eq!(names(&app), built(&[("a", false), ("b", false)]));
    conf(&dir, &moved);
    assert_eq!(app.reload(), waits(&[(Waits::SessionsEnd, "b")]));
    assert_eq!(names(&app), built(&[("a", false), ("b", true)]));
    assert_eq!(app.reload(), waits(&[]), "a reload that changes nothing");
    assert_eq!(names(&app), built(&[("a", false), ("b", true)]));
}

// `mouse` applies by starting the heads again: a pointer that roamed to
// the focus goes to the input rules' tail, which ignores it, and back.
#[test]
fn a_mouse_change_takes_effect_on_the_rebuilt_head() {
    use vtium_settings::{Class, Identity};
    let dir = Scratch::new("reheads-mouse");
    let (_lp, mut app) = seat(&dir, "mouse\n");
    let node = Path::new("/dev/input/event9");
    app.add_input(node, Identity::input().with_class(Class::Mouse));
    let reaches = |app: &App| app.routes.head(&app.vt_heads, Some(node), app.focus);
    assert_eq!(reaches(&app), Some(0));
    conf(&dir, "no-mouse\n");
    assert_eq!(app.reload(), waits(&[]), "nothing waits");
    assert_eq!(reaches(&app), None, "the pointer is ignored");
    conf(&dir, "mouse\n");
    assert_eq!(app.reload(), waits(&[]));
    assert_eq!(reaches(&app), Some(0));
}
