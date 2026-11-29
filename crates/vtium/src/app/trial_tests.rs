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

// A trial of the font set the console already draws, at another size,
// goes ahead, and the console answers `trial:?` with it while it runs: the font set's helper starts again and reads the active
// fonts as a trial's before any ask, and the console draws at the trial's
// size. `back:` ends the trial: the helper starts again with the batch
// alone, and the console draws at its size from before. A trial that
// vtium-config never ends ends by itself after TRIAL_MAX, keeping the font
// and the size, and its helper reads the batch alone again.
#[test]
fn a_trial_widens_its_font_set_s_helper_until_it_ends() {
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
    let t = Instant::now();
    let (mut lp, mut app) = seat_with(&["--font-name=t"], None, fonts);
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
    shown_at(&mut app, t);
    let active = app.active_fonts_request().unwrap();
    let trial = app.trial_fonts_request().unwrap();
    assert_ne!(active, trial);
    assert!(helper_reads_first(&mut lp, &mut app, &read, &[], &active));
    let before = app.heads.first().unwrap().fit();
    assert_eq!(trial_answer(&mut app), "\x1b]50;trial:\x07", "no trial yet");
    // a font set the console cannot draw ends its trial at once, and the
    // console says no trial runs
    osc50(&mut app, "trial:11:missing", t);
    assert_eq!(app.heads.first().unwrap().trial, None);
    assert_eq!(trial_answer(&mut app), "\x1b]50;trial:\x07");
    // the trial of the font set drawn, at 11 pt, which the console reports
    let seen: Vec<PathBuf> = reads(&read).into_iter().map(|r| r.0).collect();
    osc50(&mut app, "trial:11:t", t);
    let head = app.heads.first().unwrap();
    assert_eq!(head.trial.as_ref().map(|t| t.font.as_str()), Some("t"));
    assert_eq!(head.points, Some(11), "the trial's size");
    assert_eq!(trial_answer(&mut app), "\x1b]50;trial:11:t\x07");
    assert!(
        helper_reads_first(&mut lp, &mut app, &read, &seen, &trial),
        "the font set's helper reads the trial's fonts"
    );
    // back: the batch alone, and the size before
    let seen: Vec<PathBuf> = reads(&read).into_iter().map(|r| r.0).collect();
    osc50(&mut app, "back:t", t);
    let head = app.heads.first().unwrap();
    assert_eq!(head.trial, None);
    assert_eq!(head.fit(), before, "the size before the trial");
    assert_eq!(
        trial_answer(&mut app),
        "\x1b]50;trial:\x07",
        "the trial ended"
    );
    assert!(
        helper_reads_first(&mut lp, &mut app, &read, &seen, &active),
        "after the trial the helper reads the batch alone"
    );
    // a trial nobody ends ends by itself, and keeps the font and the size
    let helper_sends = |app: &App| {
        let frit = app.frits.get("t").unwrap();
        frit.helper
            .as_ref()
            .unwrap()
            .active_request()
            .unwrap()
            .to_vec()
    };
    osc50(&mut app, "trial:12:t", t);
    assert_eq!(helper_sends(&app), trial);
    assert_eq!(trial_answer(&mut app), "\x1b]50;trial:12:t\x07");
    app.turn(t + TRIAL_MAX - Duration::from_secs(1));
    assert!(app.heads.first().unwrap().trial.is_some());
    app.turn(t + TRIAL_MAX);
    let head = app.heads.first().unwrap();
    assert_eq!(head.trial, None);
    assert_eq!(head.points, Some(12));
    assert_eq!(head.kept_size, Some(before));
    assert_eq!(helper_sends(&app), active, "the batch alone again");
    assert_eq!(trial_answer(&mut app), "\x1b]50;trial:\x07");
    // the next plain switch, as vtium-config's leaving, gives the size back
    osc50(&mut app, "t", t + TRIAL_MAX);
    let head = app.heads.first().unwrap();
    assert_eq!(head.kept_size, None);
    assert_eq!(head.fit(), before);
}
