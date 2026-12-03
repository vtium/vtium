//! The trial of a candidate configuration in one process: a candidate
//! applies as a reload applies a file, going back restores what ran, and
//! a reload during the trial changes nothing. Each seat runs a real
//! session on a pty, as the reload's tests do, so that every session,
//! screen and scrollback can be checked through the trial.
//!
//! References:
//! - ADR-1401 D12: the candidate applies live, and vtium goes back to the configuration it ran before.
//! - ADR-1406 D2, D7: a reload during a trial answers `trial-running` and changes nothing.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]

use std::ffi::OsString;
use std::path::Path;

use vtium_term::Palette;

use super::App;
use super::conf_trial::Back;
use super::reload_tests::{TWO, ask_over_socket, both, color, conf, ids, seat_on};
use crate::config;
use crate::config::keys;
use crate::control::Who;
use crate::scratch::Scratch;

/// The configuration that runs before each trial: two heads, each on its
/// own display, and the legacy color scheme.
fn running() -> String {
    format!("palette = legacy\n{TWO}")
}

/// The candidate: the nord color scheme, and a rule ahead of the others
/// that sends display B to head `a`.
fn candidate() -> String {
    format!("palette = nord\n{TWO}").replace("[rules]\n", "[rules]\ndisplay connector:mem/B -> a\n")
}

/// Stages `text` as the vtium.conf of `dir`'s `trial` directory, and
/// gives `app` a reader of a directory's vtium.conf with `check-config`'s
/// reader, which skips the ownership check, as the reload's tests do.
/// Returns the trial directory.
fn stage(app: &mut App, dir: &Path, text: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let trial = dir.join("trial");
    std::fs::create_dir_all(&trial).unwrap();
    std::fs::set_permissions(&trial, std::fs::Permissions::from_mode(0o755)).unwrap();
    conf(&trial, text);
    app.set_candidate_reader(Box::new(|dir: &Path| {
        let configdir = format!("--configdir={}", dir.display());
        let args: Vec<OsString> = [configdir.as_str(), "--login", "--", "/bin/true"]
            .iter()
            .map(OsString::from)
            .collect();
        config::load(&args, &mut config::read_bytes)
    }));
    trial
}

// A candidate that changes `palette` and adds a head rule applies at
// once, as a reload would apply it: the console draws the new color
// scheme, and display B moves to head `a`. Going back restores both, and
// through the trial and its end every console keeps its id, its session,
// its screen and its scrollback.
#[test]
fn a_candidate_applies_and_going_back_restores_its_palette_and_rules_with_every_session_kept() {
    let dir = Scratch::new("conf-trial");
    let (_lp, mut app) = seat_on(&dir, &running(), &[(1, "A"), (2, "B")]);
    let before = both(&mut app);
    assert!(
        before
            .iter()
            .all(|(_, (pid, text))| pid.is_some() && text.len() == 40)
    );
    let legacy = Palette::named("legacy").unwrap();
    let nord = Palette::named("nord").unwrap();
    let trial = stage(&mut app, &dir, &candidate());
    let loaded = app.read_candidate(&trial).unwrap();
    assert_eq!(loaded.reports, [], "the candidate's configuration");
    assert_eq!(app.try_candidate(loaded, None), Ok(Vec::new()));
    assert!(app.trial_runs());
    let a = super::reload_tests::at(&app, "a");
    let drawn = |app: &App, h: usize| {
        app.heads[h]
            .console
            .session
            .term()
            .terminal
            .palette()
            .color(1)
    };
    assert_eq!(
        drawn(&app, a),
        nord.color(1),
        "the candidate's color scheme"
    );
    assert_eq!((ids(&app, "a"), ids(&app, "b")), (vec![1, 2], vec![]));
    assert_eq!(both(&mut app), before, "through the trial");
    assert_eq!(app.go_back(), Some(Back::Went));
    assert!(!app.trial_runs());
    assert_eq!(drawn(&app, a), legacy.color(1), "the color scheme that ran");
    assert_eq!(app.config.text(&keys::PALETTE), Some("legacy"));
    assert_eq!((ids(&app, "a"), ids(&app, "b")), (vec![1], vec![2]));
    assert_eq!(both(&mut app), before, "after going back");
    assert_eq!(app.go_back(), None, "no trial runs");
}

// While a trial runs, a request to reload on the control socket gets
// `error trial-running`, and nothing reloads, though the installed
// vtium.conf changed: the candidate still runs, and going back returns
// to the configuration that ran before the trial, not to the changed
// file. Once the trial has ended, a reload reads the installed file
// again.
#[test]
fn a_reload_during_a_trial_answers_trial_running_and_changes_nothing() {
    let dir = Scratch::new("conf-trial-reload");
    let (mut lp, mut app) = seat_on(&dir, &running(), &[(1, "A"), (2, "B")]);
    let path = dir.join("control");
    let me = rustix::process::geteuid().as_raw();
    let who = Who::with(me.wrapping_add(1), Path::new("/proc"));
    app.listen_control_for(crate::control::bind_at(&path).unwrap(), who);
    let trial = stage(&mut app, &dir, &candidate());
    let loaded = app.read_candidate(&trial).unwrap();
    assert!(app.try_candidate(loaded, None).is_ok());
    conf(&dir, &format!("palette = solarized\n{TWO}"));
    assert_eq!(
        ask_over_socket(&mut lp, &mut app, &path),
        "error trial-running"
    );
    let nord = Palette::named("nord").unwrap();
    assert_eq!(color(&app, 1), nord.color(1), "the candidate still runs");
    assert_eq!(app.config.text(&keys::PALETTE), Some("nord"));
    // a second trial is refused too
    let again = app.read_candidate(&trial).unwrap();
    assert_eq!(
        app.try_candidate(again, None),
        Err(super::conf_trial::NotTried::Running)
    );
    assert_eq!(app.go_back(), Some(Back::Went));
    assert_eq!(app.config.text(&keys::PALETTE), Some("legacy"));
    assert_eq!(
        ask_over_socket(&mut lp, &mut app, &path),
        "ok",
        "the reload after the trial"
    );
    assert_eq!(app.config.text(&keys::PALETTE), Some("solarized"));
}
