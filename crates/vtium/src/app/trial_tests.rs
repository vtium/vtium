//! vtium-config's live trial on the console: the trial's font set's helper
//! reads the active fonts as a trial's while the trial runs, and the batch
//! alone again once it ends; the trial's size, and the size it gives back.
//!
//! References:
//! - ADR-1201 D4, its note of 2026-11-28: Try live sends the font and the size, and its three forms.
//! - ADR-1205 D4, its note of 2026-11-28: during a live trial the font helper may open trusted fonts the batch does not list yet.
#![expect(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    reason = "a test's clock is the host's, and a test fails by panicking"
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use vtium_platform::event_loop::Loop;
use vtium_settings::Trust;
use vtium_settings::batch::Places;
use vtium_settings::cullet::Rule;

use super::App;
use super::tests::{Still, no_fonts, seat_with, shown_at};
use super::trial::TRIAL_MAX;
use crate::font;
use crate::scratch::Scratch;

/// The files the stand-in helpers wrote what they read to, one for each
/// helper started, each read whole.
fn reads(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out: Vec<(PathBuf, Vec<u8>)> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| (e.path(), std::fs::read(e.path()).unwrap_or_default()))
        .collect();
    out.sort();
    out
}

/// Sends `OSC 50 ; pt ST` from the shown console and runs a turn at `t`.
fn osc50(app: &mut App, pt: &str, t: Instant) {
    let request = format!("\x1b]50;{pt}\x07");
    app.term_mut()
        .unwrap()
        .parse(request.as_bytes(), &mut |_| {});
    app.turn(t);
}

/// What the shown console answers vtium-config's `trial:?`.
fn trial_answer(app: &mut App) -> String {
    let mut out = Vec::new();
    app.term_mut()
        .unwrap()
        .parse(b"\x1b]50;trial:?\x07", &mut |r| out.extend_from_slice(r));
    String::from_utf8(out).unwrap()
}

/// Serves the loop until a helper started since `seen` has read a request
/// that starts with `first` and holds more after it, an ask, and returns
/// whether one did.
fn helper_reads_first(
    lp: &mut Loop<App>,
    app: &mut App,
    read: &Path,
    seen: &[PathBuf],
    first: &[u8],
) -> bool {
    let found = |read: &Path| {
        reads(read).into_iter().any(|(path, bytes)| {
            !seen.contains(&path) && bytes.starts_with(first) && bytes.len() > first.len()
        })
    };
    for _ in 0..1000 {
        if found(read) {
            return true;
        }
        lp.dispatch(Some(Duration::from_millis(10)), app).unwrap();
    }
    found(read)
}

/// A seat whose head draws the font set `t` from the scratch folder it
/// returns, whose stand-in font helper writes each request it reads to a
/// file of its own in the folder `read`. The batch lists one font file,
/// under the rule of the account the test runs as, below the folder. The
/// VT is shown at the time it returns.
fn trial_seat() -> (Scratch, Loop<App>, App, PathBuf, Instant) {
    let dir = Scratch::new("trial-helper");
    std::fs::set_permissions(&*dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(dir.join("t.vtfrit"), "source=builtin:unifont\n").unwrap();
    let read = dir.join("read");
    std::fs::create_dir_all(&read).unwrap();
    let file = dir.join("batch.conf");
    std::fs::write(&file, "/usr/share/fonts/trial-1.bdf\n").unwrap();
    let me = rustix::process::geteuid().as_raw();
    let fonts = font::Sources {
        frits: dir.to_path_buf(),
        trust: Trust::owner(me).below(&dir),
        helper: Some(crate::helper::Command {
            program: crate::helper::stand_in_shell().to_path_buf(),
            args: vec![
                "-c".into(),
                "exec cat >\"$1/$$\"".into(),
                "stand-in".into(),
                read.clone().into(),
            ],
            account: None,
        }),
        ..no_fonts()
    };
    let (lp, mut app) = seat_with(&["--font-name=t"], None, fonts);
    app.add_video(
        PathBuf::from("/dev/mem0"),
        Box::new(Still::new(&[(1, "A")])),
    );
    app.set_batch_places(
        Places {
            file,
            vconsole_conf: PathBuf::from("/dev/null"),
            cmdline: PathBuf::from("/dev/null"),
            ..Places::system()
        },
        Rule::new(Trust::owner(me)).below(&dir),
    );
    let t = Instant::now();
    shown_at(&mut app, t);
    (dir, lp, app, read, t)
}

/// What the helper of the font set `t` was last told the active fonts
/// are, and how many times it was started afresh.
fn helper_of_t(app: &App) -> (Vec<u8>, u32) {
    let helper = app.frits.get("t").unwrap().helper.as_ref().unwrap();
    (helper.active_request().unwrap().to_vec(), helper.begun())
}

// A trial of the font set the console already draws, at another size,
// goes ahead, and the console answers `trial:?` with it while it runs,
// drawing at the trial's size. The font set's helper reads the active
// fonts alone the whole time, and is never started afresh: a trial draws
// only what the batch makes active. `back:` ends the trial, and the
// console draws at its size from before. A trial that vtium-config never
// ends ends by itself after TRIAL_MAX, keeping the font and the size.
//
// References:
// - ADR-1205 D4, its note of 2026-11-29: a trial draws active fonts only.
#[test]
fn a_trial_draws_the_active_fonts_alone_until_it_ends() {
    let (_dir, mut lp, mut app, read, t) = trial_seat();
    let active = app.active_fonts_request().unwrap();
    assert!(helper_reads_first(&mut lp, &mut app, &read, &[], &active));
    let before = app.heads.first().unwrap().fit();
    assert_eq!(trial_answer(&mut app), "\x1b]50;trial:\x07", "no trial yet");
    // a font set the console cannot draw ends its trial at once, and the
    // console says no trial runs
    osc50(&mut app, "trial:11:missing", t);
    assert_eq!(app.heads.first().unwrap().trial, None);
    assert_eq!(trial_answer(&mut app), "\x1b]50;trial:\x07");
    // the trial of the font set drawn, at 11 pt, which the console reports
    osc50(&mut app, "trial:11:t", t);
    let head = app.heads.first().unwrap();
    assert_eq!(head.trial.as_ref().map(|t| t.font.as_str()), Some("t"));
    assert_eq!(head.points, Some(11), "the trial's size");
    assert_eq!(trial_answer(&mut app), "\x1b]50;trial:11:t\x07");
    assert_eq!(
        helper_of_t(&app),
        (active.clone(), 0),
        "the font set's helper reads the batch alone"
    );
    // back: the size before
    osc50(&mut app, "back:t", t);
    let head = app.heads.first().unwrap();
    assert_eq!(head.trial, None);
    assert_eq!(head.fit(), before, "the size before the trial");
    assert_eq!(
        trial_answer(&mut app),
        "\x1b]50;trial:\x07",
        "the trial ended"
    );
    // a trial nobody ends ends by itself, and keeps the font and the size
    osc50(&mut app, "trial:12:t", t);
    assert_eq!(trial_answer(&mut app), "\x1b]50;trial:12:t\x07");
    app.turn(t + TRIAL_MAX - Duration::from_secs(1));
    assert!(app.heads.first().unwrap().trial.is_some());
    app.turn(t + TRIAL_MAX);
    let head = app.heads.first().unwrap();
    assert_eq!(head.trial, None);
    assert_eq!(head.points, Some(12));
    assert_eq!(head.kept_size, Some(before));
    assert_eq!(helper_of_t(&app), (active, 0), "never started afresh");
    assert_eq!(trial_answer(&mut app), "\x1b]50;trial:\x07");
    // the next plain switch, as vtium-config's leaving, gives the size back
    osc50(&mut app, "t", t + TRIAL_MAX);
    let head = app.heads.first().unwrap();
    assert_eq!(head.kept_size, None);
    assert_eq!(head.fit(), before);
}

// A trial of a font file that root installed and trusts, but that the
// batch does not list, is refused as a plain switch to it is: the console
// keeps the font it draws and says no trial runs. A trial of the font
// file the batch lists goes ahead.
//
// References:
// - ADR-1205 D4, its note of 2026-11-29: a trial draws active fonts only.
// - ADR-1200 D5, "A qualifying font": the batch lists the file.
#[test]
fn a_trial_of_a_trusted_font_the_batch_does_not_list_is_refused() {
    let dir = Scratch::new("trial-inactive-path");
    let (_lp, mut app, listed) = super::tests::with_a_font_path(&dir);
    let unlisted = dir.join("fonts/sub/b.bdf");
    std::fs::write(&unlisted, "a font").unwrap();
    let unlisted = unlisted.display().to_string();
    let t = Instant::now();
    osc50(&mut app, &format!("trial::{unlisted}"), t);
    let head = app.heads.first().unwrap();
    assert_eq!(head.frit(), Some("a"), "the console keeps its font");
    assert_eq!(head.trial, None);
    assert_eq!(trial_answer(&mut app), "\x1b]50;trial:\x07");
    osc50(&mut app, &format!("trial::{listed}"), t);
    let head = app.heads.first().unwrap();
    assert_eq!(head.frit(), Some(listed.as_str()), "the active file");
    assert!(head.trial.is_some());
}

// A program that sends the same trial over and over does not make the
// console start the font set's helper afresh at each one: the helper and
// the glyphs it drew stay.
#[test]
fn a_flood_of_the_same_trial_starts_no_font_helper_afresh() {
    let (_dir, mut lp, mut app, read, t) = trial_seat();
    let active = app.active_fonts_request().unwrap();
    assert!(helper_reads_first(&mut lp, &mut app, &read, &[], &active));
    for _ in 0..5 {
        osc50(&mut app, "trial::t", t);
    }
    assert!(app.heads.first().unwrap().trial.is_some());
    assert_eq!(
        helper_of_t(&app).1,
        0,
        "the helper was never started afresh"
    );
}

// A trial of a font the console refuses, sent while another trial runs,
// leaves the console drawing the first trial's font at its size, and
// keeps the size from before the first trial as a kept trial's: the next
// plain switch, as vtium-config's leaving, gives it back.
#[test]
fn a_refused_trial_after_another_keeps_the_size_to_give_back() {
    let (_dir, _lp, mut app, _read, t) = trial_seat();
    let before = app.heads.first().unwrap().fit();
    osc50(&mut app, "trial:11:t", t);
    osc50(&mut app, "trial:12:missing", t);
    let head = app.heads.first().unwrap();
    assert_eq!(head.trial, None, "the refused trial ended");
    assert_eq!(head.points, Some(11), "the first trial's size stays");
    assert_eq!(head.kept_size, Some(before), "the size to give back");
    osc50(&mut app, "t", t);
    assert_eq!(app.heads.first().unwrap().fit(), before);
}

// A kept trial's size belongs to the session it ran in. When that session
// ends, the console forgets it, so a plain switch in the next session
// gives back nothing from the session before.
//
// References:
// - ADR-1201 D11: what the end of a session returns, the font and the size.
#[test]
fn a_kept_trial_s_size_ends_with_its_session() {
    let (_dir, _lp, mut app, _read, t) = trial_seat();
    let before = app.heads.first().unwrap().fit();
    osc50(&mut app, "trial:11:t", t);
    osc50(&mut app, "keep:t", t);
    assert_eq!(app.heads.first().unwrap().kept_size, Some(before));
    let id = app.heads.first().unwrap().console.id;
    app.return_font(0, id);
    let head = app.heads.first().unwrap();
    assert_eq!(head.kept_size, None, "the session's kept size is gone");
}

// The loop wakes by itself when a trial reaches TRIAL_MAX, so a trial
// ends on a console where nothing else is due, as when vtium-config was
// killed during its countdown and no key is pressed: no blink, a steady
// cursor and a built-in font, which needs no font helper.
#[test]
fn the_loop_wakes_when_a_trial_is_due_to_end() {
    let (_lp, mut app) = seat_with(
        &[
            "--font-name=unscii-8",
            "--no-blink",
            "--display-wait=forever",
        ],
        None,
        no_fonts(),
    );
    app.add_video(
        PathBuf::from("/dev/mem0"),
        Box::new(Still::new(&[(1, "A")])),
    );
    let t = Instant::now();
    shown_at(&mut app, t);
    app.term_mut().unwrap().parse(b"\x1b[2 q", &mut |_| {});
    // past the start's own timers, such as the notice that no keyboard
    // is connected
    let t = t + Duration::from_secs(60);
    app.turn(t);
    let late = t + TRIAL_MAX - Duration::from_secs(1);
    let quiet = app.next_wake(late);
    assert!(
        quiet.is_none_or(|w| w > Duration::from_secs(1)),
        "nothing else is due by then: {quiet:?}"
    );
    osc50(&mut app, "trial:12:unifont", t);
    assert!(app.heads.first().unwrap().trial.is_some());
    assert_eq!(
        app.next_wake(late),
        Some(Duration::from_secs(1)),
        "the loop wakes at the trial's end"
    );
}
