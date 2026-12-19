//! The trial a program asks for in the terminal: OSC 50's `trial:look:`
//! carries a look as vtium.conf text, and vtium tries it on the display
//! group of the console that asked, with the banner, the countdown and
//! the keys of every trial. `k` keeps the look for that session, through
//! a reload, until the session ends; any other key, and the end of the
//! count, put the session back. `trial:?` reads the outcome back.
//!
//! References:
//! - The UI spec's rules on every screen, rule 4: Use tries a change in the person's own session, needs no sudo, and a confirmed Use lasts until the person logs out of that VT; allow-font-ops stops no trial.
//! - The UI spec's fonts and looks page, decision 1: Use draws a font that is installed for everyone and trusted but not active yet.
//! - The UI spec's rules on every screen, rule 5: one trial whichever program asks, vtium counts it, and `trial:?` reads its outcome.
//! - ADR-1205 D4: the batch lists the active resources.
#![expect(
    clippy::arithmetic_side_effects,
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test's numbers are small, its clock is the host's, and a test fails by panicking"
)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use vtium_platform::event_loop::Loop;
use vtium_platform::input::Mods;
use vtium_settings::Trust;
use vtium_settings::batch::Places;
use vtium_settings::cullet::Rule;
use vtium_term::Palette;

use super::App;
use super::conf_trial_tests::{heard, keyboard, press, turns};
use super::reload_tests::{TWO, at, seat_on};
use crate::font;
use crate::scratch::Scratch;

/// The look every test tries: the nord color scheme.
const WARM: &str = "[look warm]\npalette = nord\n";

/// `text` in base64 (RFC 4648, section 4), as OSC 50's trial form carries
/// it.
fn base64(text: &str) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in text.as_bytes().chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                let index = usize::try_from((n >> (18 - 6 * i)) & 63).unwrap();
                out.push(char::from(ALPHABET[index]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The running configuration: heads `a` and `b`, each on its own
/// display, and the legacy color scheme, with `top` above it.
fn running(top: &str) -> String {
    format!("{top}palette = legacy\n{TWO}")
}

/// Head `name`'s shown console parses `bytes`, as its program writes
/// them, and returns the replies.
fn write(app: &mut App, name: &str, bytes: &[u8]) -> Vec<u8> {
    let h = at(app, name);
    let mut out = Vec::new();
    app.heads[h]
        .console
        .session
        .term_mut()
        .parse(bytes, &mut |r| out.extend_from_slice(r));
    out
}

/// The program on head `name`'s shown console asks for a trial of the
/// look `text`.
fn ask_trial(app: &mut App, name: &str, text: &str) {
    let request = format!("\x1b]50;trial:look:{}\x07", base64(text));
    write(app, name, request.as_bytes());
}

/// What head `name`'s shown console answers `trial:?`.
fn outcome(app: &mut App, name: &str) -> String {
    let reply = write(app, name, b"\x1b]50;trial:?\x07");
    String::from_utf8(reply).unwrap()
}

/// The reply `OSC 50 ; trial:WORD:NAME BEL`.
fn said(word: &str, name: &str) -> String {
    format!("\x1b]50;trial:{word}:{name}\x07")
}

/// The color 1 that head `name`'s shown console draws.
fn red(app: &App, name: &str) -> vtium_term::Rgb {
    app.heads[at(app, name)]
        .console
        .session
        .term()
        .terminal
        .palette()
        .color(1)
}

fn nord() -> vtium_term::Rgb {
    Palette::named("nord").unwrap().color(1)
}

fn legacy() -> vtium_term::Rgb {
    Palette::named("legacy").unwrap().color(1)
}

/// The seat of two heads under `running(top)`, with the trial of
/// [`WARM`] asked for on head `a` and its notice drawn at `start`.
fn tried(dir: &Scratch, top: &str, start: Instant) -> (Loop<App>, App) {
    let (mut lp, mut app) = seat_on(dir, &running(top), &[(1, "A"), (2, "B")]);
    ask_trial(&mut app, "a", WARM);
    turns(&mut lp, &mut app, start);
    (lp, app)
}

// A program asks for the trial of a look in its terminal, as the user who
// runs it: vtium tries the look on the display group of the console that
// asked, and on no other. The banner of every trial shows across that
// display group's displays, with vtium's countdown, and `trial:?` says
// that the trial of the look runs.
#[test]
fn a_look_asked_for_in_the_terminal_runs_one_trial_on_its_display_group() {
    let dir = Scratch::new("look-trial-runs");
    let start = Instant::now();
    let (_lp, mut app) = tried(&dir, "", start);
    assert!(app.trial_runs(), "the trial runs");
    assert!(app.trial_counts(), "its count runs");
    assert_eq!(red(&app, "a"), nord(), "the look's color scheme on a");
    assert_eq!(red(&app, "b"), legacy(), "b draws what it drew");
    let banner = crate::notice::words::trial(10);
    assert_eq!(app.heads[at(&app, "a")].notice(), Some(banner.as_str()));
    assert_eq!(app.heads[at(&app, "b")].notice(), None, "no banner on b");
    assert_eq!(outcome(&mut app, "a"), said("running", "warm"));
}

// `k` keeps the look for the session that asked: the trial ends, the
// display group goes on drawing the look, and `trial:?` says it was
// kept. A reload, which reads the installed vtium.conf again, keeps it.
// When the session in that console ends, the person has logged out, and
// the display group draws the installed configuration again.
#[test]
fn k_keeps_the_look_through_a_reload_until_the_session_ends() {
    let dir = Scratch::new("look-trial-kept");
    let start = Instant::now();
    let conf = running("").replace("[display-group a]", "[display-group a]\ndisplay-dpi = 69");
    let (mut lp, mut app) = seat_on(&dir, &conf, &[(1, "A"), (2, "B")]);
    let density = |app: &App| {
        app.head_config(at(app, "a"))
            .number(&vtium_settings::keys::DISPLAY_DPI)
    };
    ask_trial(&mut app, "a", &format!("{WARM}display-dpi = 142\n"));
    turns(&mut lp, &mut app, start);
    assert_eq!(density(&app), Some(142));
    let node = keyboard(&mut app);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert!(!app.trial_runs(), "k ended the trial");
    assert_eq!(red(&app, "a"), nord(), "the look stays");
    assert_eq!(outcome(&mut app, "a"), said("kept", "warm"));
    assert_eq!(app.reload(), Ok(Vec::new()), "a reload");
    turns(&mut lp, &mut app, start);
    assert_eq!(red(&app, "a"), nord(), "the reload kept the look");
    assert_eq!(red(&app, "b"), legacy());
    assert_eq!(density(&app), Some(142), "reload keeps the trial density");
    let a = at(&app, "a");
    let id = app.heads[a].console.id;
    app.return_font(a, id);
    turns(&mut lp, &mut app, start);
    assert_eq!(red(&app, "a"), legacy(), "the session's end dropped it");
    assert_eq!(density(&app), Some(69), "logout restores the group setting");
}

// The draft removes display-dpi from the top level. Both displays report 72 DPI.
#[test]
fn a_trial_without_a_density_uses_the_display_measurement_only_on_its_group() {
    let dir = Scratch::new("look-trial-measured");
    let start = Instant::now();
    let (mut lp, mut app) = tried(&dir, "display-dpi = 96\n", start);
    let densities = |app: &App| (app.dpi(at(app, "a")), app.dpi(at(app, "b")));
    assert_eq!(densities(&app), (72.0, 96.0));
    let node = keyboard(&mut app);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert_eq!(outcome(&mut app, "a"), said("kept", "warm"));
    assert_eq!(app.reload(), Ok(Vec::new()));
    turns(&mut lp, &mut app, start);
    assert_eq!(densities(&app), (72.0, 96.0));
    let a = at(&app, "a");
    app.return_font(a, app.heads[a].console.id);
    turns(&mut lp, &mut app, start);
    assert_eq!(densities(&app), (96.0, 96.0));
}

// Any key other than `k` puts the session back at once, and so does the
// end of vtium's count of 10 s, with no program counting. `trial:?` tells
// the two apart.
#[test]
fn another_key_or_the_end_of_the_count_puts_the_session_back() {
    let dir = Scratch::new("look-trial-back");
    let start = Instant::now();
    let (mut lp, mut app) = tried(&dir, "", start);
    let node = keyboard(&mut app);
    app.device_input(node, press(0x78, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert!(!app.trial_runs());
    assert_eq!(red(&app, "a"), legacy(), "x put the session back");
    assert_eq!(outcome(&mut app, "a"), said("reverted", "warm"));
    ask_trial(&mut app, "a", WARM);
    turns(&mut lp, &mut app, start);
    assert_eq!(outcome(&mut app, "a"), said("running", "warm"));
    turns(&mut lp, &mut app, start + Duration::from_millis(9900));
    assert!(app.trial_runs(), "within its count");
    turns(&mut lp, &mut app, start + Duration::from_secs(10));
    assert!(!app.trial_runs(), "the count ended it");
    assert_eq!(red(&app, "a"), legacy());
    assert_eq!(outcome(&mut app, "a"), said("timed-out", "warm"));
}

// Only a keyboard that types into the display group answers its trial: a
// key typed into another display group goes on to its session, and the
// trial goes on.
#[test]
fn a_key_typed_into_another_display_group_answers_no_trial() {
    let dir = Scratch::new("look-trial-other-group");
    let start = Instant::now();
    let (mut lp, mut app) = tried(&dir, "", start);
    let node = keyboard(&mut app);
    assert_eq!(
        app.head_active("b"),
        vtium_settings::control::HeadAnswer::Ok
    );
    app.device_input(node, press(0x78, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "x typed into b answered nothing");
    assert_eq!(
        app.head_active("a"),
        vtium_settings::control::HeadAnswer::Ok
    );
    app.device_input(node, press(0x6b, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert!(!app.trial_runs());
    assert_eq!(outcome(&mut app, "a"), said("kept", "warm"));
}

// allow-font-ops keeps programs from switching the font unasked, and a
// trial lasts only when the person presses `k`, so the setting stops no
// trial.
#[test]
fn allow_font_ops_off_stops_no_trial() {
    let dir = Scratch::new("look-trial-font-ops");
    let start = Instant::now();
    let (_lp, mut app) = tried(&dir, "no-allow-font-ops\n", start);
    assert!(app.trial_runs());
    assert_eq!(red(&app, "a"), nord());
    assert_eq!(outcome(&mut app, "a"), said("running", "warm"));
}

// A request that is no look vtium takes, such as text that holds a
// display group or a key a look does not take, is refused, and so is a
// request while another trial runs. Nothing changes, and `trial:?` reads
// the refusal back on the console that asked.
#[test]
fn a_request_vtium_cannot_try_is_refused_and_the_refusal_reads_back() {
    let dir = Scratch::new("look-trial-refused");
    let (mut lp, mut app) = seat_on(&dir, &running(""), &[(1, "A"), (2, "B")]);
    let start = Instant::now();
    for text in [
        "[look warm]\npalette = nord\n[display-group a]\nlook = warm\n",
        "[look warm]\nlogin = /bin/sh\n",
        "palette = nord\n",
    ] {
        ask_trial(&mut app, "a", text);
        turns(&mut lp, &mut app, start);
        assert!(!app.trial_runs(), "{text:?}");
        assert_eq!(red(&app, "a"), legacy(), "{text:?}");
        assert!(
            outcome(&mut app, "a").starts_with("\x1b]50;trial:invalid:"),
            "{text:?}"
        );
    }
    ask_trial(&mut app, "a", WARM);
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs());
    ask_trial(&mut app, "b", "[look cool]\npalette = nord\n");
    turns(&mut lp, &mut app, start);
    assert_eq!(red(&app, "b"), legacy(), "b's request changed nothing");
    assert_eq!(outcome(&mut app, "b"), said("busy", "cool"));
    assert_eq!(outcome(&mut app, "a"), said("running", "warm"));
}

/// A seat of one head whose batch lists one font file, with the font set
/// `t` in its folder of font sets, which names only the built-in Unifont,
/// and the font set `u`, which names a font file the batch does not list.
/// Returns the seat and when its head was shown.
fn batch_seat(dir: &Scratch) -> (Loop<App>, App, Instant) {
    batch_seat_with(dir, None)
}

/// [`batch_seat`], running the head file `heads` where one is given.
fn batch_seat_with(dir: &Scratch, heads: Option<&str>) -> (Loop<App>, App, Instant) {
    std::fs::set_permissions(&**dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(dir.join("t.vtfrit"), "source=builtin:unifont\n").unwrap();
    let off = dir.join("u.bdf");
    std::fs::write(&off, "STARTFONT 2.1\n").unwrap();
    std::fs::set_permissions(&off, std::fs::Permissions::from_mode(0o644)).unwrap();
    std::fs::write(
        dir.join("u.vtfrit"),
        format!("source=bdf:{}\n", off.display()),
    )
    .unwrap();
    let file = dir.join("batch.conf");
    std::fs::write(&file, "/usr/share/fonts/trial-1.bdf\n").unwrap();
    let me = rustix::process::geteuid().as_raw();
    let fonts = font::Sources {
        frits: dir.to_path_buf(),
        trust: Trust::owner(me).below(dir),
        helper: None,
    };
    let (lp, mut app) = super::tests::seat_with(&["--font-name=t"], heads, fonts);
    app.add_video(
        PathBuf::from("/dev/mem0"),
        Box::new(super::tests::Still::new(&[(1, "A")])),
    );
    app.set_batch_places(
        Places {
            file,
            vconsole_conf: PathBuf::from("/dev/null"),
            cmdline: PathBuf::from("/dev/null"),
            ..Places::system()
        },
        Rule::new(Trust::owner(me)).below(dir),
    );
    let start = Instant::now();
    super::tests::shown_at(&mut app, start);
    (lp, app, start)
}

/// The program on the shown console asks for the trial of the look
/// `text`.
fn ask(app: &mut App, text: &str) {
    let request = format!("\x1b]50;trial:look:{}\x07", base64(text));
    app.term_mut()
        .unwrap()
        .parse(request.as_bytes(), &mut |_| {});
}

/// What the shown console answers `trial:?`.
fn answer(app: &mut App) -> String {
    let mut out = Vec::new();
    app.term_mut()
        .unwrap()
        .parse(b"\x1b]50;trial:?\x07", &mut |r| out.extend_from_slice(r));
    String::from_utf8(out).unwrap()
}

// A trial draws the fonts the batch makes active, and a font installed
// for everyone that is not active yet: a look whose font set names a font
// file the batch does not list, outside every font folder, is refused,
// nothing changes, and `trial:?` says why. A look whose fonts are active
// runs.
#[test]
fn a_look_that_needs_a_font_that_is_not_active_is_refused() {
    let dir = Scratch::new("look-trial-inactive");
    let (mut lp, mut app, start) = batch_seat(&dir);
    ask(&mut app, "[look big]\nfont-name = u\n");
    turns(&mut lp, &mut app, start);
    assert!(!app.trial_runs(), "a font that is not active");
    assert_eq!(answer(&mut app), said("inactive", "big"));
    ask(&mut app, "[look small]\nfont-name = t\n");
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "a font set whose fonts are active");
    assert_eq!(answer(&mut app), said("running", "small"));
}

// A trial of a built-in look draws what that look draws installed: the
// top level names the font set t, which `default` and a look a person
// wrote take, while `vt-console` and `builtin` draw their own fonts. The
// trial lays the look under a section of its own, `trial.HEAD`, and still
// draws the built-in look's own font, not the top level's.
//
// References:
// - ADR-1204 D16: `vt-console` and `builtin` win over the top level's `font-name`.
#[test]
fn a_trial_of_a_built_in_look_draws_that_look_s_own_font() {
    for look in ["vt-console", "builtin"] {
        let dir = Scratch::new("look-trial-own-font");
        let installed = format!(
            "version = 1\n[display-group console]\nlook = {look}\n[rules]\ndisplay * -> console\n"
        );
        let (mut lp, mut app, start) = batch_seat_with(&dir, Some(&installed));
        turns(&mut lp, &mut app, start);
        let own = app.font_name().to_owned();
        assert_ne!(own, "t", "{look} installed draws its own font");
        let dir = Scratch::new("look-trial-own-font-trial");
        let (mut lp, mut app, start) = batch_seat(&dir);
        turns(&mut lp, &mut app, start);
        assert_eq!(app.font_name(), "t", "default takes the top level's font");
        ask(&mut app, &format!("[look {look}]\npalette = nord\n"));
        turns(&mut lp, &mut app, start);
        assert!(app.trial_runs(), "{look}");
        assert_eq!(app.font_name(), own, "the trial of {look}");
    }
}

// A look that names a font file by a path the batch does not list is
// refused the same way whether anything exists at the path or not, so a
// program learns nothing of the paths that exist: vtium refuses it before
// it looks at the path at all.
//
// References:
// - ADR-1205 D4: the gate opens only what the batch lists.
#[test]
fn a_font_path_the_batch_does_not_list_is_refused_whether_it_exists_or_not() {
    let dir = Scratch::new("look-trial-unlisted-path");
    let (mut lp, mut app, start) = batch_seat(&dir);
    let there = dir.join("u.bdf");
    let not_there = dir.join("none.bdf");
    assert!(there.exists() && !not_there.exists());
    for path in [&there, &not_there] {
        ask(
            &mut app,
            &format!("[look big]\nfont-name = {}\n", path.display()),
        );
        turns(&mut lp, &mut app, start);
        assert!(!app.trial_runs(), "{}", path.display());
        assert_eq!(
            answer(&mut app),
            said("inactive", "big"),
            "{}",
            path.display()
        );
    }
}

// A look whose pointer file the batch does not list is refused before the
// trial starts, as a look whose font is not active is: a trial draws only
// active resources.
//
// References:
// - ADR-1205 D4, D6: the batch lists the active resources, a pointer theme by its folder.
#[test]
fn a_look_whose_pointer_file_is_not_active_is_refused() {
    let dir = Scratch::new("look-trial-pointer");
    let (mut lp, mut app, start) = batch_seat(&dir);
    let svg = dir.join("p.svg");
    std::fs::write(&svg, "<svg/>").unwrap();
    ask(
        &mut app,
        &format!("[look pt]\npointer-theme = {}\n", svg.display()),
    );
    turns(&mut lp, &mut app, start);
    assert!(!app.trial_runs());
    assert_eq!(answer(&mut app), said("inactive", "pt"));
}

// A look whose vtlook names a shader file that is installed but not
// active is refused before the trial starts: its head would draw the
// built-in vtlook in its place.
//
// References:
// - ADR-1304 D15: a shader file is read only when the batch lists it.
#[cfg(feature = "filters")]
#[test]
fn a_look_whose_vtlook_needs_a_shader_that_is_not_active_is_refused() {
    let dir = Scratch::new("look-trial-vtlook");
    let (mut lp, mut app, start) = batch_seat(&dir);
    std::fs::write(dir.join("glow.vtlook"), "version = 1\n[spatial glow]\n").unwrap();
    std::fs::write(dir.join("glow.vtshader"), "not read\n").unwrap();
    let me = rustix::process::geteuid().as_raw();
    crate::head::look::read_from(Some((dir.to_path_buf(), Trust::owner(me).below(&dir))));
    ask(&mut app, "[look fx]\nvtlook = glow\n");
    turns(&mut lp, &mut app, start);
    crate::head::look::read_from(None);
    assert!(!app.trial_runs());
    assert_eq!(answer(&mut app), said("inactive", "fx"));
}

// The trial's look takes no login picture: the picture shows only at a
// login prompt, which a session's trial never shows, and vtium opens the
// file as the process that holds the seat. A look that sets one is no
// look the trial takes.
#[test]
fn a_look_that_sets_a_login_picture_is_refused() {
    let dir = Scratch::new("look-trial-login-image");
    let (mut lp, mut app, start) = batch_seat(&dir);
    ask(&mut app, "[look pic]\nlogin-image = /root/picture.png\n");
    turns(&mut lp, &mut app, start);
    assert!(!app.trial_runs());
    assert!(answer(&mut app).starts_with("\x1b]50;trial:invalid:"));
}

/// What a head shows that another display group's trial must not change:
/// its color 1, its grid, the look it draws, and the keys its sections
/// set, each by its name and value.
type Own = (
    vtium_term::Rgb,
    (usize, usize),
    String,
    Vec<(String, String)>,
);

/// What head `name` shows, as [`Own`] says.
fn own(app: &App, name: &str) -> Own {
    let head = &app.heads[at(app, name)];
    let keys = head
        .settings
        .iter()
        .map(|s| (s.key.name.to_owned(), s.value.clone()))
        .collect();
    (
        red(app, name),
        head.grid(),
        format!("{:?}", head.drawing),
        keys,
    )
}

/// The keys of the look section `name` that the running configuration
/// has, each by its name and value.
fn installed(app: &App, name: &str) -> Vec<(String, String)> {
    app.rules
        .looks
        .iter()
        .find(|l| l.name == name)
        .map(|l| {
            l.settings
                .iter()
                .map(|s| (s.key.name.to_owned(), s.value.clone()))
                .collect()
        })
        .unwrap_or_default()
}

// A trial changes only the display group that asked for it. Display group
// b draws a look of the name that a's program asks to try: `warm`, which
// both name with `look =`, and `default`, which each draws that names no
// look. b's colors, grid, look and keys stay as they were through a's
// trial, after `k` keeps the look for a's session, and after a reload,
// and the installed section of that name keeps the keys the file gives
// it.
//
// References:
// - The UI spec's rules on every screen, rule 4: Use changes only the person's own display group.
#[test]
fn a_trial_and_a_kept_look_reach_no_other_display_group() {
    let rules = "[rules]\ndisplay connector:mem/A -> a\ndisplay connector:mem/B -> b\n";
    for (look, file) in [
        (
            "warm",
            format!(
                "version = 1\npalette = legacy\n[look warm]\npalette = legacy\n[display-group a]\nlook = warm\n[display-group b]\nlook = warm\n{rules}"
            ),
        ),
        (
            "default",
            format!(
                "version = 1\npalette = legacy\n[look default]\npalette = legacy\n[display-group a]\n[display-group b]\n{rules}"
            ),
        ),
    ] {
        let dir = Scratch::new("look-trial-own-group");
        let (mut lp, mut app) = seat_on(&dir, &file, &[(1, "A"), (2, "B")]);
        let start = Instant::now();
        turns(&mut lp, &mut app, start);
        let b = own(&app, "b");
        let admin = installed(&app, look);
        assert_eq!(admin, [("palette".to_owned(), "legacy".to_owned())]);
        ask_trial(&mut app, "a", &format!("[look {look}]\npalette = nord\n"));
        turns(&mut lp, &mut app, start);
        assert!(app.trial_runs(), "{look}");
        assert_eq!(red(&app, "a"), nord(), "a tries the look: {look}");
        assert_eq!(own(&app, "b"), b, "b during a's trial: {look}");
        assert_eq!(installed(&app, look), admin, "{look}");
        let node = keyboard(&mut app);
        app.device_input(node, press(0x6b, Mods::empty()), start);
        turns(&mut lp, &mut app, start);
        assert_eq!(outcome(&mut app, "a"), said("kept", look));
        assert_eq!(own(&app, "b"), b, "b after a kept it: {look}");
        assert_eq!(app.reload(), Ok(Vec::new()), "a reload: {look}");
        turns(&mut lp, &mut app, start);
        assert_eq!(red(&app, "a"), nord(), "the reload kept a's look: {look}");
        assert_eq!(own(&app, "b"), b, "b after a reload: {look}");
        assert_eq!(installed(&app, look), admin, "{look}");
    }
}

// A look that bears a built-in look's name draws as that built-in look,
// adjusted by the request's keys as a section of its name adjusts it,
// though vtium lays it under a section of its own: through the trial,
// after `k`, and after a reload.
//
// References:
// - ADR-1204 D16: a section with a built-in look's name adjusts that look.
#[test]
fn a_look_with_a_built_in_look_s_name_draws_that_built_in_look() {
    use crate::font::Drawing;
    use vtium_settings::looks::BuiltinLook;
    let dir = Scratch::new("look-trial-built-in");
    let start = Instant::now();
    let (mut lp, mut app) = seat_on(&dir, &running(""), &[(1, "A"), (2, "B")]);
    ask_trial(&mut app, "a", "[look vt-console]\npalette = nord\n");
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs());
    let drawing = |app: &App| app.heads[at(app, "a")].drawing.clone();
    assert_eq!(drawing(&app), Drawing::Builtin(BuiltinLook::VtConsole));
    assert_eq!(red(&app, "a"), nord());
    let node = keyboard(&mut app);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert_eq!(app.reload(), Ok(Vec::new()), "a reload");
    turns(&mut lp, &mut app, start);
    assert_eq!(drawing(&app), Drawing::Builtin(BuiltinLook::VtConsole));
    assert_eq!(red(&app, "a"), nord());
}

// The close key ends the session of the console it closes, as a logout
// does: the look that session kept goes, and stays gone through a reload,
// and a trial that session asked for goes back.
//
// References:
// - The UI spec's rules on every screen, rule 4: a confirmed Use lasts until the person logs out of that VT.
#[test]
fn closing_the_console_ends_its_trial_and_drops_its_kept_look() {
    use crate::head::chord::HeadChord;
    let dir = Scratch::new("look-trial-closed");
    let start = Instant::now();
    let (mut lp, mut app) = seat_on(&dir, &running(""), &[(1, "A"), (2, "B")]);
    let node = keyboard(&mut app);
    let a = at(&app, "a");
    assert!(app.open_console(a, start), "a second console on a");
    turns(&mut lp, &mut app, start);
    ask_trial(&mut app, "a", WARM);
    turns(&mut lp, &mut app, start);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert_eq!(red(&app, "a"), nord(), "kept");
    app.chord(Some(a), HeadChord::CloseConsole, false, start);
    turns(&mut lp, &mut app, start);
    assert_eq!(
        red(&app, "a"),
        legacy(),
        "the kept look went with its session"
    );
    assert_eq!(app.reload(), Ok(Vec::new()), "a reload");
    turns(&mut lp, &mut app, start);
    assert_eq!(
        red(&app, "a"),
        legacy(),
        "and a reload does not bring it back"
    );
    assert!(app.open_console(a, start), "a second console again");
    turns(&mut lp, &mut app, start);
    ask_trial(&mut app, "a", WARM);
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs());
    app.chord(Some(a), HeadChord::CloseConsole, false, start);
    turns(&mut lp, &mut app, start);
    assert!(!app.trial_runs(), "the trial went back with its session");
    assert_eq!(red(&app, "a"), legacy());
}

// After a person kept a look with `k`, the trial of a configuration that
// gives that look to the display group, as Save installs it after a
// confirmed Use, answers `runs`: the session runs every change already,
// so vtium tries nothing and the look stays. The kept look lies over the
// configuration's own look of that name until the session ends, so a
// configuration that gives the look other keys changes nothing that runs
// either. A configuration that changes what another display group draws
// is tried as before.
//
// References:
// - The UI spec's rules on every screen, rule 5: Save installs with no trial when the session already runs every change.
#[test]
fn a_configuration_that_gives_the_kept_look_runs_with_no_trial() {
    let dir = Scratch::new("look-trial-runs-kept");
    let start = Instant::now();
    let (mut lp, mut app, path) = super::conf_trial_tests::serve(&dir, true, &running(""), "");
    keep_warm(&mut lp, &mut app, start);
    let given = format!("{}{WARM}", running(""))
        .replace("[display-group a]\n", "[display-group a]\nlook = warm\n");
    for (candidate, answer) in [
        (given.clone(), "runs"),
        (given.replace("palette = nord", "palette = vga"), "runs"),
        (
            given.replace("palette = legacy", "palette = solarized"),
            "ok",
        ),
        (
            given.replace("[display-group b]\n", "[display-group b]\nlook = warm\n"),
            "ok",
        ),
    ] {
        super::conf_trial_tests::stage(&mut app, &dir, &candidate);
        let conn = super::conf_trial_tests::ask(&path, "trial");
        assert_eq!(
            heard(&mut lp, &mut app, &conn, start),
            answer,
            "{candidate}"
        );
        if answer == "ok" {
            rustix::net::shutdown(&conn, rustix::net::Shutdown::Write).unwrap();
            turns(&mut lp, &mut app, start);
        }
        assert!(!app.trial_runs(), "{candidate}");
        assert_eq!(red(&app, "a"), nord(), "the kept look stays: {candidate}");
        assert_eq!(red(&app, "b"), legacy(), "{candidate}");
    }
}

/// Keeps the look [`WARM`] on head `a`: its trial, asked for by `a`'s
/// shown console, and `k`.
fn keep_warm(lp: &mut Loop<App>, app: &mut App, start: Instant) {
    ask_trial(app, "a", WARM);
    turns(lp, app, start);
    assert!(app.trial_runs(), "the trial of the look");
    let node = keyboard(app);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    turns(lp, app, start);
    assert_eq!(outcome(app, "a"), said("kept", "warm"));
}

/// The session in head `name`'s shown console ends, as at a logout.
fn log_out(lp: &mut Loop<App>, app: &mut App, name: &str, start: Instant) {
    let h = at(app, name);
    let id = app.heads[h].console.id;
    app.return_font(h, id);
    turns(lp, app, start);
}

// A reload that vtium refuses changes nothing, the looks that sessions
// keep included: here vtium.conf has lost display group a, which the
// kept look has no place without, and has a value no key takes, or is
// not UTF-8. The look stays on a, and vtium still knows it is kept, so
// the session's end takes it away.
//
// References:
// - The UI spec's rules on every screen, rule 4: a confirmed Use lasts until the person logs out of that VT.
#[test]
fn a_refused_reload_leaves_the_kept_look_until_the_session_ends() {
    let dir = Scratch::new("look-trial-refused-reload");
    let start = Instant::now();
    let (mut lp, mut app) = seat_on(&dir, &running(""), &[(1, "A"), (2, "B")]);
    keep_warm(&mut lp, &mut app, start);
    let kept = app.kept_looks.clone();
    assert_eq!(kept.len(), 1);
    let no_a = format!("font-size = banana\n{}", running("")).replace("[display-group a]\n", "");
    let not_utf8 = [running("").as_bytes(), b"font-size = banana\n# \xff\n"].concat();
    for bytes in [no_a.into_bytes(), not_utf8] {
        std::fs::write(dir.join("vtium.conf"), &bytes).unwrap();
        let refused = String::from_utf8_lossy(&bytes);
        assert!(app.reload().is_err(), "{refused:?}");
        turns(&mut lp, &mut app, start);
        assert_eq!(red(&app, "a"), nord(), "the look stays: {refused:?}");
        assert_eq!(app.kept_looks, kept, "{refused:?}");
    }
    log_out(&mut lp, &mut app, "a", start);
    assert_eq!(red(&app, "a"), legacy(), "the session's end took the look");
    assert_eq!(app.kept_looks, []);
}

// A preview and a trial whose connection closes before a key go back:
// what ran before runs again, the looks that sessions keep and
// the sections they lie under included, even where the candidate held no
// place for a kept look, or gave a kept look's section name to a look of
// its own. The session's end still takes the look away.
#[test]
fn a_configuration_s_trial_that_goes_back_leaves_the_kept_looks_as_they_were() {
    let dir = Scratch::new("look-trial-preview-back");
    let start = Instant::now();
    let (mut lp, mut app, path) = super::conf_trial_tests::serve(&dir, true, &running(""), "");
    keep_warm(&mut lp, &mut app, start);
    let kept = app.kept_looks.clone();
    assert_eq!(kept.len(), 1);
    let taken = format!(
        "{}[look {}]\npalette = solarized\n",
        running(""),
        kept[0].section
    );
    let no_a = "version = 1\npalette = legacy\n[display-group b]\n[rules]\ndisplay * -> b\n";
    for candidate in [taken.as_str(), no_a] {
        super::conf_trial_tests::stage(&mut app, &dir, candidate);
        let console = app.heads[at(&app, "a")].console.id;
        for request in [format!("preview a {console}"), "trial".to_owned()] {
            let conn = super::conf_trial_tests::ask(&path, &request);
            turns(&mut lp, &mut app, start);
            assert!(app.trial_runs(), "{request}: {candidate}");
            rustix::net::shutdown(&conn, rustix::net::Shutdown::Write).unwrap();
            turns(&mut lp, &mut app, start);
            assert!(!app.trial_runs(), "{request}: {candidate}");
            assert_eq!(app.kept_looks, kept, "{request}: {candidate}");
            assert_eq!(red(&app, "a"), nord(), "{request}: {candidate}");
        }
    }
    log_out(&mut lp, &mut app, "a", start);
    assert_eq!(red(&app, "a"), legacy(), "the session's end took the look");
}

// While the trial of a configuration runs, the session that kept a look
// ends: vtium changes nothing until the trial ends, and then the look is
// gone, whether the trial goes back or the candidate is kept.
//
// References:
// - The UI spec's rules on every screen, rule 4: a confirmed Use lasts until the person logs out of that VT.
#[test]
fn a_look_whose_session_ends_during_a_configuration_s_trial_goes_once_it_ends() {
    use super::conf_trial_tests::{ask, say};
    let dir = Scratch::new("look-trial-ends-in-trial");
    let start = Instant::now();
    let candidate = format!("palette = solarized\n{TWO}");
    let (mut lp, mut app, path) =
        super::conf_trial_tests::serve(&dir, true, &running(""), &candidate);
    let solarized = Palette::named("solarized").unwrap().color(1);
    let node = keyboard(&mut app);
    // the trial goes back
    keep_warm(&mut lp, &mut app, start);
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "ok");
    assert_eq!(red(&app, "a"), nord(), "the kept look over the candidate");
    assert_eq!(red(&app, "b"), solarized, "the candidate");
    log_out(&mut lp, &mut app, "a", start);
    assert!(app.trial_runs());
    rustix::net::shutdown(&trial, rustix::net::Shutdown::Write).unwrap();
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "");
    assert!(!app.trial_runs());
    assert_eq!(
        red(&app, "a"),
        legacy(),
        "the look went when the trial went back"
    );
    assert_eq!(app.kept_looks, []);
    // the candidate is kept
    keep_warm(&mut lp, &mut app, start);
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "ok");
    app.device_input(node, press(0x6b, Mods::empty()), start);
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "kept");
    log_out(&mut lp, &mut app, "a", start);
    assert_eq!(
        red(&app, "a"),
        nord(),
        "nothing changes while the trial runs"
    );
    say(&trial, "installed");
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "", "closed");
    assert!(!app.trial_runs());
    assert_eq!(
        red(&app, "a"),
        solarized,
        "the look went once the trial was kept"
    );
    assert_eq!(app.kept_looks, []);
}

// A head whose session keeps a look tries another, which vtium lays under
// the kept look's section: the head draws the built-in look the tried one
// stands for, or the look the request wrote, through the trial, and the
// kept look's own again once the trial goes back. A built-in look first,
// then a written one, and the other way round.
//
// References:
// - ADR-1204 D16: a section with a built-in look's name adjusts that look.
#[test]
fn a_second_trial_on_a_head_that_keeps_a_look_draws_the_look_it_tries() {
    use crate::font::Drawing;
    use vtium_settings::looks::BuiltinLook;
    let console = "[look vt-console]\npalette = nord\n";
    let builtin = Drawing::Builtin(BuiltinLook::VtConsole);
    for (kept, tried) in [(console, WARM), (WARM, console)] {
        let dir = Scratch::new("look-trial-second");
        let start = Instant::now();
        let (mut lp, mut app) = seat_on(&dir, &running(""), &[(1, "A"), (2, "B")]);
        let node = keyboard(&mut app);
        ask_trial(&mut app, "a", kept);
        turns(&mut lp, &mut app, start);
        app.device_input(node, press(0x6b, Mods::empty()), start);
        turns(&mut lp, &mut app, start);
        let section = app.kept_looks[0].section.clone();
        let written = Drawing::Written(section);
        let drawing = |app: &App| app.heads[at(app, "a")].drawing.clone();
        let (keeps, tries) = if kept == console {
            (&builtin, &written)
        } else {
            (&written, &builtin)
        };
        assert_eq!(&drawing(&app), keeps, "kept {kept:?}");
        ask_trial(&mut app, "a", tried);
        turns(&mut lp, &mut app, start);
        assert!(app.trial_runs(), "{tried:?}");
        assert_eq!(&drawing(&app), tries, "tries {tried:?} over {kept:?}");
        app.device_input(node, press(0x78, Mods::empty()), start);
        turns(&mut lp, &mut app, start);
        assert!(!app.trial_runs());
        assert_eq!(&drawing(&app), keeps, "back to {kept:?}");
        ask_trial(&mut app, "a", tried);
        turns(&mut lp, &mut app, start);
        app.device_input(node, press(0x6b, Mods::empty()), start);
        turns(&mut lp, &mut app, start);
        assert_eq!(&drawing(&app), tries, "keeps {tried:?}");
        assert_eq!(app.reload(), Ok(Vec::new()), "a reload");
        turns(&mut lp, &mut app, start);
        assert_eq!(&drawing(&app), tries, "{tried:?} after a reload");
        let before = scans(&mut app);
        assert_eq!(
            app.reload(),
            Ok(Vec::new()),
            "a reload that changes nothing"
        );
        turns(&mut lp, &mut app, start);
        assert_eq!(scans(&mut app), before, "{tried:?}: no head starts again");
    }
}

/// The scans the card has run: each start of the heads again runs one.
fn scans(app: &mut App) -> u32 {
    app.videos
        .get_mut(std::path::Path::new("/dev/mem0"))
        .and_then(|v| v.as_any().downcast_mut::<super::tests::Still>())
        .unwrap()
        .hotplugs
}

// On VT 1, head a draws the look warm and its session runs. A reload of a
// file that moves a to VT 2, drawing vt-console there, keeps a on VT 1
// for its session, drawing warm. From then on, a reload that changes
// nothing, and the trial of a configuration that keeps the heads as they
// are, its start and its going back, start no head again: the head the
// file declares on VT 2 is not the one that runs on VT 1.
//
// References:
// - ADR-1406 D6: a head kept for its sessions runs as it was.
#[test]
fn a_head_kept_for_its_session_after_the_file_moved_it_starts_no_head_again() {
    use super::conf_trial_tests::{ask, stage};
    use crate::control::Who;
    let dir = Scratch::new("look-trial-kept-head");
    let start = Instant::now();
    let on_1 = running("").replace(
        "[display-group a]\n[display-group b]\n",
        &format!("{WARM}[display-group a]\nvt = 1\nlook = warm\n[display-group b]\nvt = 1\n"),
    );
    let moved = on_1.replace("vt = 1\nlook = warm", "vt = 2\nlook = vt-console");
    assert_ne!(on_1, moved);
    let (mut lp, mut app) =
        super::reload_tests::seat_on_vt(&dir, &on_1, &[(1, "A"), (2, "B")], Some(1));
    let drawing = |app: &App| app.heads[at(app, "a")].drawing.clone();
    let warm = drawing(&app);
    assert_eq!(red(&app, "a"), nord());
    std::fs::write(dir.join("vtium.conf"), &moved).unwrap();
    let kept = vec![(super::reload::Waits::SessionsEnd, "a".to_owned())];
    assert_eq!(app.reload(), Ok(kept), "a runs on for its session");
    turns(&mut lp, &mut app, start);
    assert!(app.heads[at(&app, "a")].kept_for_sessions);
    assert_eq!(drawing(&app), warm);
    let before = scans(&mut app);
    assert_eq!(
        app.reload(),
        Ok(Vec::new()),
        "a reload that changes nothing"
    );
    turns(&mut lp, &mut app, start);
    assert_eq!(scans(&mut app), before, "the reload");
    // the trial of a configuration that changes a color alone
    let me = rustix::process::geteuid().as_raw();
    let who = Who::with(me.wrapping_add(1), std::path::Path::new("/proc")).root_is(me);
    let path = dir.join("control");
    app.listen_control_for(crate::control::bind_at(&path).unwrap(), who);
    stage(
        &mut app,
        &dir,
        &moved.replace("palette = legacy", "palette = solarized"),
    );
    app.set_run_dir(dir.to_path_buf(), me);
    let solarized = Palette::named("solarized").unwrap().color(1);
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "ok");
    assert_eq!(red(&app, "b"), solarized, "the candidate runs");
    assert_eq!(scans(&mut app), before, "the trial's start");
    rustix::net::shutdown(&trial, rustix::net::Shutdown::Write).unwrap();
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "");
    assert!(!app.trial_runs());
    assert_eq!(red(&app, "b"), legacy(), "the trial went back");
    assert_eq!(scans(&mut app), before, "the trial's going back");
    assert_eq!(drawing(&app), warm);
}

/// A seat of one head whose font folder is `fonts` under `dir`
/// ([`font_seat_on`]), which draws the font set `font`. Returns the seat,
/// when its head was shown, and the font folder.
fn font_seat(dir: &Scratch, font: &str) -> (Loop<App>, App, Instant, PathBuf) {
    font_seat_on(dir, font, None, &[(1, "A")])
}

/// A seat that runs the head file `heads`, where one is given, on the
/// displays `displays`, and draws the font set `font`. Its font folder is
/// `fonts` under `dir`, which holds `w.bdf`, which the batch does not
/// list, `x.bdf`, which the batch file turns off with a `-` line, `p.bdf`,
/// which a package's list names and root's empty list of the same name
/// turns off, and the outline files `Wide-Regular.ttf`, `Wide-Bold.ttf`
/// and `Wider-Regular.ttf`. The font sets lie in `dir`: `t` (the built-in
/// Unifont), `w`, `x` and `p`, each naming its file, `f`, which names the
/// families Wide and Wide Bold, `r`, which names Wide alone, and `o`,
/// which names `dir/o.bdf`, a file outside the font folder. The font
/// helper is a stand-in that reads its requests and draws nothing.
fn font_seat_on(
    dir: &Scratch,
    font: &str,
    heads: Option<&str>,
    displays: &[(u32, &'static str)],
) -> (Loop<App>, App, Instant, PathBuf) {
    let mode = |p: &std::path::Path, m: u32| {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).unwrap();
    };
    mode(dir, 0o755);
    let fonts = dir.join("fonts");
    for folder in ["fonts", "pkg", "pkg/fonts", "pkg/batch.d", "batch.d"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
        mode(&dir.join(folder), 0o755);
    }
    for file in [
        "w.bdf",
        "x.bdf",
        "p.bdf",
        "Wide-Regular.ttf",
        "Wide-Bold.ttf",
        "Wider-Regular.ttf",
    ] {
        std::fs::write(fonts.join(file), "STARTFONT 2.1\n").unwrap();
        mode(&fonts.join(file), 0o644);
    }
    std::fs::write(dir.join("o.bdf"), "STARTFONT 2.1\n").unwrap();
    mode(&dir.join("o.bdf"), 0o644);
    std::fs::write(dir.join("t.vtfrit"), "source=builtin:unifont\n").unwrap();
    for (set, sources) in [
        (
            "w",
            format!("source=bdf:{}\n", fonts.join("w.bdf").display()),
        ),
        (
            "x",
            format!("source=bdf:{}\n", fonts.join("x.bdf").display()),
        ),
        (
            "p",
            format!("source=bdf:{}\n", fonts.join("p.bdf").display()),
        ),
        ("o", format!("source=bdf:{}\n", dir.join("o.bdf").display())),
        (
            "f",
            "source=font:Wide\nsource=font:Wide Bold\nstyle=bold\n".to_owned(),
        ),
        ("r", "source=font:Wide\n".to_owned()),
    ] {
        std::fs::write(dir.join(format!("{set}.vtfrit")), sources).unwrap();
    }
    let file = dir.join("batch.conf");
    std::fs::write(&file, format!("-{}\n", fonts.join("x.bdf").display())).unwrap();
    let list = dir.join("pkg/batch.d/fonts.conf");
    std::fs::write(&list, format!("{}\n", fonts.join("p.bdf").display())).unwrap();
    mode(&list, 0o644);
    let mask = dir.join("batch.d/fonts.conf");
    std::fs::write(&mask, "").unwrap();
    mode(&mask, 0o644);
    let read = dir.join("read");
    std::fs::create_dir_all(&read).unwrap();
    let me = rustix::process::geteuid().as_raw();
    let sources = font::Sources {
        frits: dir.to_path_buf(),
        trust: Trust::owner(me).below(dir),
        helper: Some(crate::helper::Command {
            program: crate::helper::stand_in_shell().to_path_buf(),
            args: vec![
                "-c".into(),
                "exec cat >\"$1/$$\"".into(),
                "stand-in".into(),
                read.into(),
            ],
            account: None,
        }),
    };
    let paths = format!("--font-paths={}", fonts.display());
    let font = format!("--font-name={font}");
    let (lp, mut app) = super::tests::seat_with(&[&font, &paths], heads, sources);
    app.add_video(
        PathBuf::from("/dev/mem0"),
        Box::new(super::tests::Still::new(displays)),
    );
    app.set_batch_places(
        Places {
            file,
            vconsole_conf: PathBuf::from("/dev/null"),
            cmdline: PathBuf::from("/dev/null"),
            fonts: dir.join("pkg/fonts"),
            ..Places::system()
        },
        Rule::new(Trust::owner(me)).below(dir),
    );
    let start = Instant::now();
    super::tests::shown_at(&mut app, start);
    (lp, app, start, fonts)
}

/// The font set head `h` draws, as its frit's key among the frits in use.
fn key(app: &App, h: usize) -> String {
    app.heads[h].frit().unwrap().to_owned()
}

/// Whether the running helper of the font set head `h` draws is told the
/// file `path` among its active fonts.
fn told(app: &App, h: usize, path: &std::path::Path) -> bool {
    let path = path.as_os_str().as_encoded_bytes();
    let names = |request: &[u8]| request.windows(path.len()).any(|w| w == path);
    let helper = app.frits.get(&key(app, h)).and_then(|f| f.helper.as_ref());
    helper.is_some_and(|h| h.active().is_some_and(names))
}

/// The lines of the font set head `h` draws, as its helper is told them.
fn drawn(app: &App, h: usize) -> String {
    app.frits[&key(app, h)].frit.text.clone()
}

/// Each font set in use, by its key, and how many times its helper was
/// started again.
fn helpers(app: &App) -> Vec<(String, u32)> {
    app.frits
        .iter()
        .map(|(k, f)| (k.clone(), f.helper.as_ref().map_or(0, |h| h.begun())))
        .collect()
}

// A font that root installed for everyone and that the batch does not
// list yet draws in the trial of a look: it lies in a font folder and
// passes the trust rule. The helper of the font set tried is told it
// beside the batch while the trial runs, and none is once the trial goes
// back. `k` keeps it with the look until the session ends.
//
// References:
// - The UI spec's fonts and looks page, decision 1: Use draws a font that is installed for everyone and trusted but not active yet, and the trial lasts only when the person presses k.
#[test]
fn a_trial_draws_a_font_installed_for_everyone_that_is_not_active_yet() {
    let dir = Scratch::new("look-trial-not-active-yet");
    let (mut lp, mut app, start, fonts) = font_seat(&dir, "t");
    let w = fonts.join("w.bdf");
    ask(&mut app, "[look big]\nfont-name = w\n");
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "the trial runs");
    assert_eq!(answer(&mut app), said("running", "big"));
    assert_eq!(app.font_name(), "w");
    assert!(told(&app, 0, &w), "during the trial");
    let node = keyboard(&mut app);
    app.device_input(node, press(0x78, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert!(!app.trial_runs());
    assert_eq!(app.font_name(), "t", "after it went back");
    assert!(
        !app.frits.keys().any(|k| k.starts_with('w')),
        "{:?}",
        helpers(&app)
    );
    ask(&mut app, "[look big]\nfont-name = w\n");
    turns(&mut lp, &mut app, start);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert_eq!(answer(&mut app), said("kept", "big"));
    assert!(told(&app, 0, &w), "kept for the session");
    let id = app.heads[0].console.id;
    app.return_font(0, id);
    turns(&mut lp, &mut app, start);
    assert!(
        !app.frits.keys().any(|k| k.contains('\0')),
        "{:?}",
        helpers(&app)
    );
}

// A font set that names a family draws, of the family's files that the
// batch does not list, those the font helper takes by their names: a
// file named for the family, alone or with Regular after it. A style
// that the set draws from a file of its own names the style in its
// family, so `Wide Bold` draws `Wide-Bold.ttf` and `Wide` does not, and
// neither draws a family whose name only begins the same.
//
// References:
// - ADR-1500 D8: how a `font:` source finds its file.
#[test]
fn a_trial_draws_the_files_named_for_a_family_that_are_not_active_yet() {
    for (set, bold) in [("f", true), ("r", false)] {
        let dir = Scratch::new("look-trial-family-not-active");
        let (mut lp, mut app, start, fonts) = font_seat(&dir, "t");
        ask(&mut app, &format!("[look big]\nfont-name = {set}\n"));
        turns(&mut lp, &mut app, start);
        assert!(app.trial_runs(), "the trial of {set} runs");
        for (file, drawn) in [
            ("Wide-Regular.ttf", true),
            ("Wide-Bold.ttf", bold),
            ("Wider-Regular.ttf", false),
        ] {
            assert_eq!(told(&app, 0, &fonts.join(file)), drawn, "{set}: {file}");
        }
    }
}

// The trust rule otherwise holds: a font file that the batch file turns
// off stays off in a trial, so does a font of a package's list that root
// turned off with an empty list of the same name, and a file outside
// every font folder that the batch does not list is refused before vtium
// looks at it. Each look is refused, and nothing changes.
//
// References:
// - ADR-1205 D4: a font root turned off stays off, a list root turned off is turned off on purpose, and the trust rule.
#[test]
fn a_trial_refuses_a_font_turned_off_or_outside_the_font_folders() {
    let dir = Scratch::new("look-trial-off-or-outside");
    let (mut lp, mut app, start, _) = font_seat(&dir, "t");
    for set in ["x", "p", "o"] {
        ask(&mut app, &format!("[look big]\nfont-name = {set}\n"));
        turns(&mut lp, &mut app, start);
        assert!(!app.trial_runs(), "{set}");
        assert_eq!(answer(&mut app), said("inactive", "big"), "{set}");
        assert_eq!(app.font_name(), "t", "{set}");
    }
}

// vtium looks for a family's files only once every other check of the
// look passes: a look that needs a pointer file the batch does not list
// is refused before vtium reads a font folder, so a program that asks
// again and again for a refused trial makes vtium read none.
#[test]
fn a_refused_trial_reads_no_font_folder() {
    let dir = Scratch::new("look-trial-refused-no-walk");
    let (mut lp, mut app, start, _) = font_seat(&dir, "t");
    let before = super::look_fonts::walks();
    ask(
        &mut app,
        "[look big]\nfont-name = f\npointer-theme = /nonexistent/vtium-pointers.svg\n",
    );
    turns(&mut lp, &mut app, start);
    assert_eq!(answer(&mut app), said("inactive", "big"));
    assert_eq!(super::look_fonts::walks(), before, "no folder was read");
    ask(&mut app, "[look big]\nfont-name = f\n");
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs());
    assert_eq!(
        super::look_fonts::walks(),
        before + 1,
        "one walk for the trial"
    );
}

/// Two heads, `a` and `b`, each on a display of its own.
const PAIR: &str = "version = 1\n[display-group a]\n[display-group b]\n[rules]\ndisplay connector:mem/A -> a\ndisplay connector:mem/B -> b\n";

// The head that tries a look draws from a helper of its own, keyed by the
// font set and the files the trial adds, while the trial runs and while
// its session keeps the look. Another head that draws the same font set
// keeps the shared helper, which is never told the added files and never
// starts again for the trial. The trying head's helper goes when the
// trial goes back, when the session that kept the look ends, and when a
// second trial on the head tries another look.
//
// References:
// - The UI spec's fonts and looks page, decision 1: Use draws a font that is installed for everyone and trusted but not active yet.
// - The UI spec's rules on every screen, rule 4: Use changes only the person's own display group.
#[test]
fn the_head_that_tries_a_look_draws_from_a_helper_of_its_own() {
    let dir = Scratch::new("look-trial-own-helper");
    let (mut lp, mut app, start, fonts) =
        font_seat_on(&dir, "w", Some(PAIR), &[(1, "A"), (2, "B")]);
    turns(&mut lp, &mut app, start);
    let w = fonts.join("w.bdf");
    let (a, b) = (at(&app, "a"), at(&app, "b"));
    let shared = || vec![("w".to_owned(), 0)];
    assert_eq!(helpers(&app), shared(), "before the trial");
    // the look draws the font set a draws already, at the same size, so
    // a keeps its font and changes only the helper it draws from
    ask_trial(&mut app, "a", "[look same]\nfont-name = w\n");
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "the trial runs");
    assert_ne!(key(&app, a), "w", "a draws from a helper of its own");
    assert_eq!(key(&app, b), "w", "b keeps the shared helper");
    assert!(told(&app, a, &w), "a's helper draws the added file");
    assert!(!told(&app, b, &w), "b's helper is not told it");
    let tried = key(&app, a);
    assert_eq!(helpers(&app), [("w".to_owned(), 0), (tried.clone(), 0)]);
    let node = keyboard(&mut app);
    app.device_input(node, press(0x78, Mods::empty()), start);
    assert!(!app.trial_runs());
    assert!(
        !app.frits.contains_key(&tried),
        "the trial's helper goes as the trial goes back"
    );
    turns(&mut lp, &mut app, start);
    assert_eq!(helpers(&app), shared(), "after the trial went back");
    assert_eq!(key(&app, a), "w");

    ask_trial(&mut app, "a", "[look big]\nfont-name = w\nfont-size = 20\n");
    turns(&mut lp, &mut app, start);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert_eq!(outcome(&mut app, "a"), said("kept", "big"));
    assert_eq!(key(&app, a), tried, "the kept look keeps a's helper");
    assert_eq!(helpers(&app), [("w".to_owned(), 0), (tried.clone(), 0)]);
    ask_trial(&mut app, "a", "[look small]\nfont-name = f\n");
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "a second trial runs");
    assert!(
        !app.frits.contains_key(&tried),
        "the second trial drops the first's helper: {:?}",
        helpers(&app)
    );
    assert_eq!(key(&app, b), "w");
    app.device_input(node, press(0x78, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert_eq!(key(&app, a), tried, "the kept look's helper again");
    let id = app.heads[a].console.id;
    app.return_font(a, id);
    turns(&mut lp, &mut app, start);
    assert_eq!(helpers(&app), shared(), "after the session ended");
}

// The helper of a font set that the console draws before the trial, and
// draws again after it, draws from the batch alone after the trial: the
// trial's own helper went with it.
#[test]
fn a_set_drawn_before_and_after_the_trial_draws_from_the_batch_alone_after_it() {
    let dir = Scratch::new("look-trial-set-drawn-after");
    let (mut lp, mut app, start, fonts) = font_seat(&dir, "w");
    let w = fonts.join("w.bdf");
    assert_eq!(app.font_name(), "w");
    ask(&mut app, "[look big]\nfont-name = w\nfont-size = 20\n");
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "the trial runs");
    assert!(told(&app, 0, &w), "during the trial");
    let node = keyboard(&mut app);
    app.device_input(node, press(0x78, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert_eq!(app.font_name(), "w", "the set is drawn again");
    assert_eq!(key(&app, 0), "w");
    assert!(!told(&app, 0, &w), "after it went back");
}

/// The text of the trial of the look `look`, whose font set `set` the
/// request carries with the lines `lines`, as vtium-config writes it when
/// the set exists only in its draft.
fn carrying(look: &str, set: &str, lines: &str) -> String {
    vtium_settings::trial::with_set(&format!("[look {look}]\nfont-name = {set}\n"), set, lines)
        .unwrap()
}

// A font set that exists only in the client's draft draws in the trial
// that carries it: the set's file is in no frits' directory, and its font
// is installed for everyone and not active yet. The head draws it from a
// helper of its own, keyed apart from any set of the frits' directory of
// that name, and the set goes with the trial's helper when the trial goes
// back, and when the session that kept it ends. A family the carried set
// names draws its files named for the family, as an installed set's does.
//
// References:
// - The UI spec's fonts and looks page, the task "How do I switch my console to a font I name?", step 4: the console draws the look at once, though the pick made its font set in the draft.
// - The UI spec's fonts and looks page, decision 1: Use draws a font that is installed for everyone and trusted but not active yet.
#[test]
fn a_trial_draws_a_font_set_that_exists_only_in_the_draft() {
    let dir = Scratch::new("look-trial-carried-set");
    let (mut lp, mut app, start, fonts) = font_seat(&dir, "t");
    let w = fonts.join("w.bdf");
    let lines = format!("# made in a draft\nsource=bdf:{}\n", w.display());
    ask(&mut app, &carrying("big", "made", &lines));
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "the trial runs");
    assert_eq!(answer(&mut app), said("running", "big"));
    assert_eq!(app.font_name(), "made");
    assert!(key(&app, 0).starts_with("made\0set"), "{:?}", key(&app, 0));
    assert!(drawn(&app, 0).starts_with(&lines), "{}", drawn(&app, 0));
    assert!(told(&app, 0, &w), "the helper draws the set's font");
    let node = keyboard(&mut app);
    app.device_input(node, press(0x78, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert_eq!(app.font_name(), "t", "after it went back");
    assert!(
        !app.frits.keys().any(|k| k.starts_with("made")),
        "{:?}",
        helpers(&app)
    );

    ask(&mut app, &carrying("big", "made", "source=font:Wide\n"));
    turns(&mut lp, &mut app, start);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert_eq!(answer(&mut app), said("kept", "big"));
    assert_eq!(app.font_name(), "made", "kept for the session");
    assert!(told(&app, 0, &fonts.join("Wide-Regular.ttf")));
    assert!(!told(&app, 0, &fonts.join("Wider-Regular.ttf")));
    let id = app.heads[0].console.id;
    app.return_font(0, id);
    turns(&mut lp, &mut app, start);
    assert!(
        !app.frits.keys().any(|k| k.starts_with("made")),
        "the set goes with the session: {:?}",
        helpers(&app)
    );
}

// A carried font set bears the name of a set of the frits' directory and
// other lines: the head that tries it draws the carried set from a helper
// of its own, and another head that draws the directory's set keeps the
// shared helper, which never draws the carried set's font.
#[test]
fn a_carried_set_never_shares_the_helper_of_a_set_of_its_name() {
    let dir = Scratch::new("look-trial-carried-own-helper");
    let (mut lp, mut app, start, fonts) =
        font_seat_on(&dir, "t", Some(PAIR), &[(1, "A"), (2, "B")]);
    turns(&mut lp, &mut app, start);
    let (a, b) = (at(&app, "a"), at(&app, "b"));
    // a set that adds no file beside the batch
    ask_trial(
        &mut app,
        "a",
        &carrying("big", "t", "source=builtin:unifont\nline-spacing=2\n"),
    );
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "the trial runs");
    assert_eq!(key(&app, b), "t", "b keeps the set of the frits' directory");
    assert_ne!(key(&app, a), "t", "a draws the carried set");
    assert!(
        drawn(&app, a).contains("line-spacing=2"),
        "{}",
        drawn(&app, a)
    );
    assert!(!drawn(&app, b).contains("line-spacing=2"));
    let node = keyboard(&mut app);
    app.device_input(node, press(0x78, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert_eq!(helpers(&app), [("t".to_owned(), 0)], "after it went back");
    // a set whose font the trial adds beside the batch
    let w = fonts.join("w.bdf");
    let lines = format!("source=bdf:{}\n", w.display());
    ask_trial(&mut app, "a", &carrying("big", "t", &lines));
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "the second trial runs");
    assert_eq!(key(&app, b), "t");
    assert!(told(&app, a, &w));
    assert!(!told(&app, b, &w));
}

// A carried font set's sources pass the rule an installed set's do: a
// file root turned off, one of a package's list that root turned off, and
// one outside every font folder each refuse the trial, as for a set of
// the frits' directory, and nothing changes.
//
// References:
// - ADR-1205 D4: a font root turned off stays off, a list root turned off is turned off on purpose, and the trust rule.
#[test]
fn a_carried_set_whose_font_is_turned_off_or_outside_the_font_folders_is_refused() {
    let dir = Scratch::new("look-trial-carried-refused");
    let (mut lp, mut app, start, fonts) = font_seat(&dir, "t");
    for file in [fonts.join("x.bdf"), fonts.join("p.bdf"), dir.join("o.bdf")] {
        let lines = format!("source=bdf:{}\n", file.display());
        ask(&mut app, &carrying("big", "made", &lines));
        turns(&mut lp, &mut app, start);
        assert!(!app.trial_runs(), "{}", file.display());
        assert_eq!(answer(&mut app), said("inactive", "big"));
        assert_eq!(app.font_name(), "t");
    }
}

// A request whose carried font set is not the one its look names, whose
// name is no font set's, or one of whose lines vtium cannot read, is no
// trial vtium takes, and nothing changes.
#[test]
fn a_carried_set_the_look_does_not_name_or_that_does_not_read_is_invalid() {
    let dir = Scratch::new("look-trial-carried-invalid");
    let (mut lp, mut app, start, fonts) = font_seat(&dir, "t");
    let source = format!("source=bdf:{}\n", fonts.join("w.bdf").display());
    let other = vtium_settings::trial::with_set("[look big]\nfont-name = made\n", "other", &source)
        .unwrap();
    for text in [
        other,
        carrying("big", ".made", &source),
        carrying("big", "made", &format!("{source}cell=0x0\n")),
    ] {
        ask(&mut app, &text);
        turns(&mut lp, &mut app, start);
        assert!(!app.trial_runs(), "{text}");
        assert_eq!(answer(&mut app), said("invalid", "big"), "{text}");
        assert_eq!(app.font_name(), "t");
    }
}

// A carried font set names a file by its path on more lines than
// `source=`: a unimap by its path, a kbd console font by its path, and a
// strike or a script source by either. vtium judges each by the rule it
// judges a font file by, under every name the font helper would take the
// file by, a kbd suffix after the name included. One outside every font
// folder refuses the trial, and nothing changes. A unimap in a font
// folder that the batch does not list is one the trial draws beside it.
//
// References:
// - ADR-1205 D4: the console reads a file a person names by its path only when it passes the gate.
#[test]
fn a_carried_set_whose_unimap_or_kbd_font_lies_outside_the_font_folders_is_refused() {
    let dir = Scratch::new("look-trial-carried-paths");
    let (mut lp, mut app, start, fonts) = font_seat(&dir, "t");
    let w = fonts.join("w.bdf");
    for (file, bytes) in [
        (dir.join("u.uni"), "0x41 U+0041\n"),
        (dir.join("k.psf"), "font"),
        (fonts.join("m.uni"), "0x41 U+0041\n"),
    ] {
        std::fs::write(&file, bytes).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    let (out, bare) = (dir.join("u.uni"), dir.join("u"));
    let kbd = dir.join("k");
    let absent = dir.join("absent");
    for lines in [
        format!("source=file:{}\nunimap={}\n", w.display(), absent.display()),
        format!("source=kbd:{}\n", absent.display()),
        format!("source=file:{}\nunimap={}\n", w.display(), out.display()),
        format!("source=file:{}\nunimap={}\n", w.display(), bare.display()),
        format!("source=kbd:{}\n", kbd.display()),
        format!(
            "source=file:{}\nstrike=kbd:{}\n",
            w.display(),
            kbd.display()
        ),
        format!(
            "source=file:{}\nscript-source=kbd:{}\n",
            w.display(),
            kbd.display()
        ),
    ] {
        ask(&mut app, &carrying("big", "made", &lines));
        turns(&mut lp, &mut app, start);
        assert!(!app.trial_runs(), "{lines}");
        assert_eq!(answer(&mut app), said("inactive", "big"), "{lines}");
        assert_eq!(app.font_name(), "t");
    }
    let unimap = fonts.join("m.uni");
    let lines = format!("source=file:{}\nunimap={}\n", w.display(), unimap.display());
    ask(&mut app, &carrying("big", "made", &lines));
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "a unimap in a font folder");
    assert!(told(&app, 0, &unimap), "the helper reads the unimap");

    // The batch can list a file outside the font folders by its full name.
    let node = keyboard(&mut app);
    app.device_input(node, press(0x78, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert!(!app.trial_runs());
    let listed = dir.join("k.psf");
    std::fs::write(dir.join("batch.conf"), format!("{}\n", listed.display())).unwrap();
    app.reread_batch(None);
    let lines = format!("source=kbd:{}\n", kbd.display());
    ask(&mut app, &carrying("big", "made", &lines));
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "the batch lists k.psf for k");
}

// Each trial that carries a font set draws the lines it carries: a second
// Use of a set the person edited in the draft draws the edited lines, not
// the first trial's, though the set keeps its name.
//
// References:
// - The UI spec's fonts and looks page, the task "How do I switch my console to a font I name?", step 4: the console draws the look at once.
#[test]
fn a_second_use_of_an_edited_carried_set_draws_its_new_lines() {
    let dir = Scratch::new("look-trial-carried-edited");
    let (mut lp, mut app, start, _) = font_seat(&dir, "t");
    let node = keyboard(&mut app);
    ask(
        &mut app,
        &carrying("big", "made", "source=builtin:unifont\nline-spacing=1\n"),
    );
    turns(&mut lp, &mut app, start);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert_eq!(answer(&mut app), said("kept", "big"));
    assert!(
        drawn(&app, 0).contains("line-spacing=1"),
        "{}",
        drawn(&app, 0)
    );
    ask(
        &mut app,
        &carrying("big", "made", "source=builtin:unifont\nline-spacing=2\n"),
    );
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "the second trial runs");
    assert!(
        drawn(&app, 0).contains("line-spacing=2"),
        "{}",
        drawn(&app, 0)
    );
    app.device_input(node, press(0x6b, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert!(
        drawn(&app, 0).contains("line-spacing=2"),
        "kept: {}",
        drawn(&app, 0)
    );
}

// A carried font set belongs to the head that tried it: another head
// that tries a set of the same name and the same lines draws it from a
// helper of its own, and the first head's session ending leaves the
// second head's helper in place.
#[test]
fn a_carried_set_is_never_shared_between_heads() {
    let dir = Scratch::new("look-trial-carried-heads");
    let (mut lp, mut app, start, _) = font_seat_on(&dir, "t", Some(PAIR), &[(1, "A"), (2, "B")]);
    turns(&mut lp, &mut app, start);
    let (a, b) = (at(&app, "a"), at(&app, "b"));
    let text = carrying("big", "made", "source=builtin:unifont\nline-spacing=1\n");
    let node = keyboard(&mut app);
    ask_trial(&mut app, "a", &text);
    turns(&mut lp, &mut app, start);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert_eq!(outcome(&mut app, "a"), said("kept", "big"));
    ask_trial(&mut app, "b", &text);
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "b's trial runs");
    assert!(key(&app, b).starts_with("made\0"), "{:?}", key(&app, b));
    assert_ne!(key(&app, a), key(&app, b));
    let id = app.heads[a].console.id;
    app.return_font(a, id);
    turns(&mut lp, &mut app, start);
    assert!(app.frits.contains_key(&key(&app, b)), "{:?}", helpers(&app));
}

// A carried font set names layers that the layers' folder does not hold:
// vtium logs one line for the trial, whatever the number of notes, and
// none of them through the boot's budget of layer notes, which a program
// asking for trials could spend.
#[test]
fn a_carried_set_s_layer_notes_log_one_line() {
    let dir = Scratch::new("look-trial-carried-notes");
    let (mut lp, mut app, start, _) = font_seat(&dir, "t");
    crate::getty::tests::logged();
    let lines = "source=builtin:unifont\nlayer=absent-one\nlayer=absent-two\nlayer=absent-three\n";
    ask(&mut app, &carrying("big", "made", lines));
    turns(&mut lp, &mut app, start);
    let notes: Vec<String> = crate::getty::tests::logged()
        .into_iter()
        .filter(|line| line.contains("absent-"))
        .collect();
    assert_eq!(notes.len(), 1, "{notes:#?}");
}

// A carried font set with more `source=` lines than a font set holds, or
// more lines that may name a file than vtium judges, is no trial vtium
// takes, and vtium judges none of its files: each set below names a file
// outside every font folder on each such line, and the trial is refused
// as invalid, not for the file.
#[test]
fn a_carried_set_with_too_many_sources_is_invalid_before_any_is_judged() {
    let dir = Scratch::new("look-trial-carried-many");
    let (mut lp, mut app, start, _) = font_seat(&dir, "t");
    let source = format!("source=bdf:{}\n", dir.join("o.bdf").display());
    let most = vtium_font::set::layer::SET_SOURCES_MAX;
    let smaller = |n: usize| -> String {
        (0..n)
            .map(|i| format!("script-source=bdf:/s{i}.bdf\n"))
            .collect()
    };
    let files = super::look_trial::CARRIED_FILES_MAX;
    for (lines, over) in [
        (source.repeat(most), false),
        (source.repeat(most + 1), true),
        (format!("{source}{}", smaller(files - 1)), false),
        (format!("{source}{}", smaller(files)), true),
    ] {
        ask(&mut app, &carrying("big", "made", &lines));
        turns(&mut lp, &mut app, start);
        assert!(!app.trial_runs());
        let word = if over { "invalid" } else { "inactive" };
        assert_eq!(answer(&mut app), said(word, "big"), "{lines}");
    }
}

// The display group already draws an installed look whose section names a
// font set. The trial of a look that names another font set, carried or
// from the frits' directory, draws that set, as does the look its session
// keeps once `k` keeps it, and the group's own set comes back when the
// trial goes back.
//
// References:
// - The UI spec's fonts and looks page, the task "How do I switch my console to a font I name?", step 4: the console draws the look at once, though the pick made its font set in the draft.
#[test]
fn a_trial_on_a_group_whose_look_names_a_font_set_draws_the_set_it_tries() {
    let dir = Scratch::new("look-trial-over-a-look-s-set");
    let heads = "version = 1\n[look mine]\nfont-name = w\n[display-group a]\nlook = mine\n[rules]\ndisplay connector:mem/A -> a\n";
    let (mut lp, mut app, start, fonts) = font_seat_on(&dir, "t", Some(heads), &[(1, "A")]);
    turns(&mut lp, &mut app, start);
    assert_eq!(key(&app, 0), "w", "before the trial");
    let node = keyboard(&mut app);
    // a set of the frits' directory, which the trial goes back from
    ask_trial(
        &mut app,
        "a",
        "[look mine]\nfont-size = 14\nfont-name = t\n",
    );
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "the trial runs");
    assert_eq!(key(&app, 0), "t", "the trial draws the set it tries");
    app.device_input(node, press(0x78, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert_eq!(key(&app, 0), "w", "after it went back");
    // a set only the draft holds, which k keeps
    let lines = format!("source=bdf:{}\n", fonts.join("w.bdf").display());
    ask_trial(&mut app, "a", &carrying("mine", "made", &lines));
    turns(&mut lp, &mut app, start);
    assert!(key(&app, 0).starts_with("made\0set"), "{:?}", key(&app, 0));
    app.device_input(node, press(0x6b, Mods::empty()), start);
    turns(&mut lp, &mut app, start);
    assert_eq!(outcome(&mut app, "a"), said("kept", "mine"));
    assert!(
        key(&app, 0).starts_with("made\0set"),
        "kept: {:?}",
        key(&app, 0)
    );
}
