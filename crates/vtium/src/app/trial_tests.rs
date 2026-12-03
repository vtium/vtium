//! vtium-config's live trial on the console: a trial draws the active
//! fonts alone unless root granted it, a granted trial's font set helper
//! reads the granted fonts while the trial runs and after `keep:`, the
//! grant ends at `back:`, at a switch to another font, at the recovery
//! limit and at the session's end, and the trial's size and the size it
//! gives back.
//!
//! References:
//! - ADR-1201 D4, its note of 2026-11-28: Try live sends the font and the size, and its three forms.
//! - ADR-1205 D4, its note of 2026-11-29: a trial draws active fonts only.
//! - ADR-1205 D4, its note of 2026-11-30: root's grant of a trial of a font that is not active, its end, and a kept trial keeping it for the session.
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
            "--font-name=vtium-builtin",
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
    osc50(&mut app, "trial:12:vtium-builtin", t);
    assert!(app.heads.first().unwrap().trial.is_some());
    assert_eq!(
        app.next_wake(late),
        Some(Duration::from_secs(1)),
        "the loop wakes at the trial's end"
    );
}

/// A run directory under `dir` that holds root's grant of a trial of
/// `font`, which may draw `paths` beyond the batch: owned by the account
/// the test runs as, which the console then takes as root, mode 0755 and
/// the grant 0644, as root writes them.
fn grant(dir: &Path, font: &str, paths: &[&str]) -> PathBuf {
    let run = dir.join("run/tty3");
    std::fs::create_dir_all(&run).unwrap();
    std::fs::set_permissions(dir.join("run"), std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o755)).unwrap();
    let text = vtium_settings::grant::Grant {
        font: font.to_owned(),
        paths: paths.iter().map(PathBuf::from).collect(),
    }
    .encode();
    let file = run.join(vtium_settings::grant::FILE);
    std::fs::write(&file, text).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    run
}

/// The account the test runs as, which stands for root in its grants.
fn me() -> u32 {
    rustix::process::geteuid().as_raw()
}

/// A console that draws the font file the batch lists, beside a trusted
/// font file the batch does not list, which it returns.
fn with_an_unlisted_font(name: &str) -> (Scratch, Loop<App>, App, String) {
    let dir = Scratch::new(name);
    let (lp, app, _listed) = super::tests::with_a_font_path(&dir);
    let unlisted = dir.join("fonts/sub/b.bdf");
    std::fs::write(&unlisted, "a font").unwrap();
    let unlisted = unlisted.display().to_string();
    (dir, lp, app, unlisted)
}

// Root's grant of a trial of a font file the batch does not list lets
// that trial run: the console draws the file while the trial runs. `back:`
// ends the trial and drops the grant, so the same trial is refused
// afterwards, as it is with no grant.
//
// References:
// - ADR-1205 D4, its note of 2026-11-30: root grants a trial of a font that is not active, and back: ends the grant.
#[test]
fn a_granted_trial_of_a_font_the_batch_does_not_list_runs_until_back() {
    let (dir, _lp, mut app, unlisted) = with_an_unlisted_font("grant-file-back");
    let run = grant(&dir, &unlisted, &[&unlisted]);
    app.set_grants(run.clone(), me());
    let t = Instant::now();
    osc50(&mut app, &format!("trial::{unlisted}"), t);
    let head = app.heads.first().unwrap();
    assert_eq!(head.frit(), Some(unlisted.as_str()), "the granted file");
    assert!(head.trial.is_some());
    assert_eq!(
        trial_answer(&mut app),
        format!("\x1b]50;trial:16:{unlisted}\x07")
    );
    osc50(&mut app, "back:a", t);
    assert_eq!(app.heads.first().unwrap().frit(), Some("a"));
    assert!(
        !run.join(vtium_settings::grant::FILE).exists(),
        "the grant is gone"
    );
    osc50(&mut app, &format!("trial::{unlisted}"), t);
    let head = app.heads.first().unwrap();
    assert_eq!(head.frit(), Some("a"), "no grant, no trial");
    assert_eq!(head.trial, None);
}

// A grant that names another font, that another account than root owns,
// or that the group or others can write, grants nothing: the trial is
// refused, as with no grant at all.
#[test]
fn a_trial_without_root_s_grant_for_that_font_is_refused() {
    let (dir, _lp, mut app, unlisted) = with_an_unlisted_font("grant-refused");
    let t = Instant::now();
    let refused = |app: &mut App, why: &str| {
        osc50(app, &format!("trial::{unlisted}"), t);
        let head = app.heads.first().unwrap();
        assert_eq!(head.frit(), Some("a"), "{why}");
        assert_eq!(head.trial, None, "{why}");
    };
    refused(&mut app, "no grant");
    let other = dir.join("fonts/sub/c.bdf").display().to_string();
    let run = grant(&dir, &other, &[&unlisted]);
    app.set_grants(run.clone(), me());
    refused(&mut app, "a grant of another font");
    let run = grant(&dir, &unlisted, &[&unlisted]);
    app.set_grants(run.clone(), me().wrapping_add(1));
    refused(&mut app, "a grant another account owns");
    app.set_grants(run.clone(), me());
    let file = run.join(vtium_settings::grant::FILE);
    for mode in [0o664, 0o646] {
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(mode)).unwrap();
        refused(&mut app, &format!("a grant of mode {mode:o}"));
    }
}

// A grant draws no font file that the batch turns off with a `-` line, in
// itself or by a folder above it, even where root's grant names it.
#[test]
fn a_grant_draws_no_font_the_batch_turns_off() {
    let (dir, _lp, mut app, unlisted) = with_an_unlisted_font("grant-turned-off");
    let listed = dir.join("fonts/sub/a.bdf").display().to_string();
    let folder = dir.join("fonts/sub").display().to_string();
    for off in [unlisted.clone(), folder] {
        std::fs::write(dir.join("batch.conf"), format!("{listed}\n-{off}\n")).unwrap();
        app.return_font(0, app.heads.first().unwrap().console.id);
        let run = grant(&dir, &unlisted, &[&unlisted]);
        app.set_grants(run, me());
        osc50(&mut app, &format!("trial::{unlisted}"), Instant::now());
        let head = app.heads.first().unwrap();
        assert_eq!(head.trial, None, "-{off}");
        assert_ne!(head.frit(), Some(unlisted.as_str()), "-{off}");
    }
}

// A trial's grant ends when the trial reaches the recovery limit with no
// keep: or back:, and when the console's session ends, whether or not a
// trial took it.
#[test]
fn a_grant_ends_at_the_recovery_limit_and_the_session_s_end() {
    let (dir, _lp, mut app, unlisted) = with_an_unlisted_font("grant-ends");
    let file = |run: &Path| run.join(vtium_settings::grant::FILE);
    let t = Instant::now();
    // the recovery limit
    let run = grant(&dir, &unlisted, &[&unlisted]);
    app.set_grants(run.clone(), me());
    osc50(&mut app, &format!("trial::{unlisted}"), t);
    assert!(app.heads.first().unwrap().trial.is_some());
    app.turn(t + TRIAL_MAX - Duration::from_secs(1));
    assert!(file(&run).exists(), "the trial still runs");
    app.turn(t + TRIAL_MAX);
    assert_eq!(app.heads.first().unwrap().trial, None);
    assert!(!file(&run).exists(), "the recovery limit ends the grant");
    // the session's end, during a trial and with no trial
    for during in [true, false] {
        let run = grant(&dir, &unlisted, &[&unlisted]);
        if during {
            osc50(&mut app, &format!("trial::{unlisted}"), t);
            assert!(app.heads.first().unwrap().trial.is_some());
        }
        let id = app.heads.first().unwrap().console.id;
        app.return_font(0, id);
        assert!(!file(&run).exists(), "the session's end ends the grant");
    }
}

// A granted trial of a font set tells the font set's helper the granted
// font files beside the batch's while the trial runs, and the batch alone
// again once it ends. A grant that names the font set the console draws
// tells its running helper once, however often the trial comes.
#[test]
fn a_granted_trial_s_font_set_helper_reads_the_granted_fonts_until_it_ends() {
    let (dir, mut lp, mut app, read, t) = trial_seat();
    let active = app.active_fonts_request().unwrap();
    assert!(helper_reads_first(&mut lp, &mut app, &read, &[], &active));
    let granted = "/usr/share/fonts/granted-1.ttf";
    let run = grant(&dir, "t", &[granted]);
    app.set_grants(run, me());
    let seen: Vec<PathBuf> = reads(&read).into_iter().map(|(p, _)| p).collect();
    for _ in 0..3 {
        osc50(&mut app, "trial:11:t", t);
    }
    assert!(app.heads.first().unwrap().trial.is_some());
    let (told, begun) = helper_of_t(&app);
    let needle = granted.as_bytes();
    assert!(
        told.windows(needle.len()).any(|w| w == needle),
        "the helper is told the granted font"
    );
    assert_eq!(begun, 1, "started afresh once");
    assert!(helper_reads_first(&mut lp, &mut app, &read, &seen, &told));
    osc50(&mut app, "back:t", t);
    assert_eq!(helper_of_t(&app), (active, 2), "the batch alone again");
}

/// Serves the loop until a stand-in helper that read a request starting
/// with `first` has read more than it had in `before`, as when the console
/// asks it for another glyph, and returns whether one did.
fn asks_grow(
    lp: &mut Loop<App>,
    app: &mut App,
    read: &Path,
    before: &[(PathBuf, Vec<u8>)],
    first: &[u8],
) -> bool {
    let grew = |read: &Path| {
        reads(read).into_iter().any(|(path, bytes)| {
            let had = before
                .iter()
                .find(|(p, _)| *p == path)
                .map_or(0, |(_, b)| b.len());
            bytes.starts_with(first) && had > 0 && bytes.len() > had
        })
    };
    for _ in 0..1000 {
        if grew(read) {
            return true;
        }
        lp.dispatch(Some(Duration::from_millis(10)), app).unwrap();
    }
    grew(read)
}

/// Whether the console takes a trial of `font` now, which it does only
/// under root's grant; the console draws `a` again afterwards.
fn takes_a_trial(app: &mut App, font: &str, t: Instant) -> bool {
    osc50(app, &format!("trial::{font}"), t);
    let taken = app.heads.first().unwrap().trial.is_some();
    osc50(app, "back:a", t);
    taken
}

// A kept trial keeps its grant for the session: after keep:, the console
// goes on drawing the granted file, a plain switch to the same font or a
// trial of it that back: ends keeps the grant, and a plain switch to
// another font, a trial of another font, or the session's end ends it.
// back: of a trial that keep: never answered still ends the grant, as
// a_granted_trial_of_a_font_the_batch_does_not_list_runs_until_back shows.
//
// References:
// - ADR-1205 D4, its note of 2026-11-30: a kept trial keeps root's grant for the session.
#[test]
fn a_kept_trial_keeps_its_grant_until_a_switch_to_another_font() {
    let (dir, _lp, mut app, unlisted) = with_an_unlisted_font("grant-kept");
    let file = |run: &Path| run.join(vtium_settings::grant::FILE);
    let t = Instant::now();
    let keep = |app: &mut App| {
        osc50(app, &format!("trial::{unlisted}"), t);
        assert!(app.heads.first().unwrap().trial.is_some());
        osc50(app, &format!("keep:{unlisted}"), t);
        let head = app.heads.first().unwrap();
        assert_eq!(head.trial, None);
        assert_eq!(head.frit(), Some(unlisted.as_str()), "the kept file");
    };
    let run = grant(&dir, &unlisted, &[&unlisted]);
    app.set_grants(run.clone(), me());
    keep(&mut app);
    assert!(file(&run).exists(), "keep: keeps the grant");
    osc50(&mut app, &unlisted, t);
    osc50(&mut app, &format!("trial:20:{unlisted}"), t);
    assert!(app.heads.first().unwrap().trial.is_some(), "the same grant");
    osc50(&mut app, &format!("back:{unlisted}"), t);
    assert_eq!(app.heads.first().unwrap().frit(), Some(unlisted.as_str()));
    assert!(file(&run).exists(), "the same font keeps the grant");
    // a plain switch to another font
    osc50(&mut app, "a", t);
    assert_eq!(app.heads.first().unwrap().frit(), Some("a"));
    assert!(!file(&run).exists(), "a switch to another font ends it");
    assert!(!takes_a_trial(&mut app, &unlisted, t), "and it is spent");
    // a trial of another font
    let run = grant(&dir, &unlisted, &[&unlisted]);
    keep(&mut app);
    osc50(&mut app, "trial::a", t);
    assert_eq!(app.heads.first().unwrap().frit(), Some("a"));
    assert!(!file(&run).exists(), "a trial of another font ends it");
    osc50(&mut app, "back:a", t);
    assert!(!takes_a_trial(&mut app, &unlisted, t), "and it is spent");
    // the session's end
    let run = grant(&dir, &unlisted, &[&unlisted]);
    keep(&mut app);
    let id = app.heads.first().unwrap().console.id;
    app.return_font(0, id);
    assert!(!file(&run).exists(), "the session's end ends it");
    assert_eq!(app.heads.first().unwrap().kept_grant, None);
}

// A kept trial of a font set leaves the font set's helper reading the
// granted font file, so glyphs the font set draws after keep: still come
// from it, and the helper is not started afresh. A switch to another font
// set ends the grant, and the font set's helper is then told the batch
// alone; so is it after the session's end.
//
// References:
// - ADR-1205 D4, its note of 2026-11-30: a kept trial keeps root's grant for the session.
#[test]
fn a_kept_trial_s_font_set_helper_goes_on_reading_the_granted_fonts() {
    let (dir, mut lp, mut app, read, t) = trial_seat();
    std::fs::write(dir.join("u.vtfrit"), "source=builtin:unifont\n").unwrap();
    let active = app.active_fonts_request().unwrap();
    assert!(helper_reads_first(&mut lp, &mut app, &read, &[], &active));
    let granted = "/usr/share/fonts/granted-1.ttf";
    let needle = granted.as_bytes();
    let lists = |told: &[u8]| told.windows(needle.len()).any(|w| w == needle);
    for (end, drawn) in [("a switch", "\u{2603}"), ("the session's end", "\u{2602}")] {
        let run = grant(&dir, "t", &[granted]);
        app.set_grants(run.clone(), me());
        osc50(&mut app, "trial:11:t", t);
        let (told, begun) = helper_of_t(&app);
        assert!(lists(&told), "the helper is told the granted font");
        osc50(&mut app, "keep:t", t);
        assert_eq!(helper_of_t(&app), (told.clone(), begun), "{end}: kept");
        assert!(run.join(vtium_settings::grant::FILE).exists(), "{end}");
        let before = reads(&read);
        app.term_mut().unwrap().parse(drawn.as_bytes(), &mut |_| {});
        app.turn(t);
        assert!(
            asks_grow(&mut lp, &mut app, &read, &before, &told),
            "{end}: a glyph drawn after keep: is asked of the helper told the granted font"
        );
        if end == "a switch" {
            osc50(&mut app, "u", t);
            assert_eq!(app.heads.first().unwrap().frit(), Some("u"));
        } else {
            let id = app.heads.first().unwrap().console.id;
            app.return_font(0, id);
        }
        let launcher = app.launcher_for("t").unwrap();
        assert_eq!(
            launcher.active(),
            Some(active.as_slice()),
            "{end}: the batch alone"
        );
        assert!(!run.join(vtium_settings::grant::FILE).exists(), "{end}");
        osc50(&mut app, "t", t);
    }
}
