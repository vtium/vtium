//! The trial of a candidate configuration in one process: a candidate
//! applies as a reload applies a file, going back restores what ran, and
//! a reload during the trial changes nothing. Each seat runs a real
//! session on a pty, as the reload's tests do, so that every session,
//! screen and scrollback can be checked through the trial.
//!
//! The trial over the control socket, too: who may ask, the candidate's
//! check, the answers on the trial's connection, and each way it ends.
//!
//! References:
//! - ADR-1401 D12: the candidate applies live, and vtium goes back to the configuration it ran before.
//! - ADR-1401 D12, the control socket's table: `trial`, `preview` and `revert` and their answers, from root alone.
//! - ADR-1406 D2, D7: a reload during a trial answers `trial-running` and changes nothing.
#![expect(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test's clock is the host's, and a test fails by panicking"
)]

use std::ffi::OsString;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustix::net::{RecvFlags, SendFlags, SocketAddrUnix};
use vtium_platform::event_loop::Loop;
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

/// A seat with the configuration [`running`] and a candidate staged in
/// `dir`'s `trial/`, `dir` standing in for the VT's run directory, which
/// the test's user owns in root's place. Its control socket counts the
/// test's user as root where `root`, and otherwise only as a user logged
/// in on one of its consoles.
fn served(dir: &Path, root: bool) -> (Loop<App>, App, PathBuf) {
    let (lp, mut app) = seat_on(dir, &running(), &[(1, "A"), (2, "B")]);
    let me = rustix::process::geteuid().as_raw();
    let who = Who::with(me.wrapping_add(1), Path::new("/proc"));
    let who = if root { who.root_is(me) } else { who };
    let path = dir.join("control");
    app.listen_control_for(crate::control::bind_at(&path).unwrap(), who);
    stage(&mut app, dir, &candidate());
    app.set_grants(dir.to_path_buf(), me);
    (lp, app, path)
}

/// A connection to the control socket at `path` that has sent `line`.
fn ask(path: &Path, line: &str) -> OwnedFd {
    let conn = rustix::net::socket(
        rustix::net::AddressFamily::UNIX,
        rustix::net::SocketType::SEQPACKET,
        None,
    )
    .unwrap();
    rustix::net::connect(&conn, &SocketAddrUnix::new(path).unwrap()).unwrap();
    say(&conn, line);
    conn
}

/// Sends `line` on `conn`.
fn say(conn: &OwnedFd, line: &str) {
    rustix::net::send(conn, line.as_bytes(), SendFlags::empty()).unwrap();
}

/// Turns the seat's loop until `conn` holds a packet, each turn's end at
/// `now`, and returns it as text; empty once vtium has closed it.
fn heard(lp: &mut Loop<App>, app: &mut App, conn: &OwnedFd, now: Instant) -> String {
    let mut bytes = [0_u8; 256];
    for _ in 0..100 {
        lp.dispatch(Some(Duration::from_millis(10)), app).unwrap();
        app.turn(now);
        if let Ok((got, _)) = rustix::net::recv(conn, &mut bytes, RecvFlags::DONTWAIT) {
            return String::from_utf8_lossy(&bytes[..got]).into_owned();
        }
    }
    panic!("no answer on the control socket");
}

/// Turns the seat's loop a few times, each turn's end at `now`.
fn turns(lp: &mut Loop<App>, app: &mut App, now: Instant) {
    for _ in 0..5 {
        lp.dispatch(Some(Duration::from_millis(10)), app).unwrap();
        app.turn(now);
    }
}

/// The color the first console of head `a` draws as color 1.
fn drawn(app: &App) -> vtium_term::Rgb {
    let a = super::reload_tests::at(app, "a");
    app.heads[a]
        .console
        .session
        .term()
        .terminal
        .palette()
        .color(1)
}

// `trial` over the control socket, from root, applies the candidate staged
// in the run directory's `trial/` and answers `ok`, holding the
// connection. While it runs, a `reload` gets `error trial-running`. When
// the trial's connection closes before `installed`, vtium goes back by
// itself to the color scheme and the rules that ran.
#[test]
fn a_trial_over_the_socket_applies_and_its_connections_close_goes_back() {
    let dir = Scratch::new("conf-trial-serve");
    let (mut lp, mut app, path) = served(&dir, true);
    let legacy = Palette::named("legacy").unwrap();
    let nord = Palette::named("nord").unwrap();
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, Instant::now()), "ok");
    assert!(app.trial_runs());
    assert_eq!(drawn(&app), nord.color(1), "the candidate's color scheme");
    assert_eq!((ids(&app, "a"), ids(&app, "b")), (vec![1, 2], vec![]));
    let reload = ask(&path, "reload");
    assert_eq!(
        heard(&mut lp, &mut app, &reload, Instant::now()),
        "error trial-running"
    );
    assert_eq!(drawn(&app), nord.color(1), "the candidate still runs");
    drop(trial);
    turns(&mut lp, &mut app, Instant::now());
    assert!(!app.trial_runs(), "the trial ended with its connection");
    assert_eq!(drawn(&app), legacy.color(1), "the color scheme that ran");
    assert_eq!((ids(&app, "a"), ids(&app, "b")), (vec![1], vec![2]));
}

// `k` answers `kept` on the trial's connection, and `installed` then ends
// the trial with the candidate kept: vtium closes the connection, and the
// candidate goes on running.
#[test]
fn installed_after_kept_keeps_the_candidate() {
    let dir = Scratch::new("conf-trial-installed");
    let (mut lp, mut app, path) = served(&dir, true);
    let nord = Palette::named("nord").unwrap();
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, Instant::now()), "ok");
    // `installed` before `k` confirms nothing
    say(&trial, "installed");
    assert_eq!(
        heard(&mut lp, &mut app, &trial, Instant::now()),
        "error unknown-request"
    );
    assert!(app.trial_answered(true), "k");
    assert_eq!(heard(&mut lp, &mut app, &trial, Instant::now()), "kept");
    assert!(!app.trial_answered(true), "a key after k");
    say(&trial, "installed");
    assert_eq!(
        heard(&mut lp, &mut app, &trial, Instant::now()),
        "",
        "closed"
    );
    assert!(!app.trial_runs());
    assert_eq!(drawn(&app), nord.color(1), "the candidate is kept");
    assert_eq!(app.config.text(&keys::PALETTE), Some("nord"));
}

// `revert` with no trial running answers `error no-trial`. During a trial,
// `revert` from a user logged in on a console, on a connection of its
// own, goes back and answers `ok`, and the trial's connection hears
// `error reverted`. Any other key than `k` goes back too.
#[test]
fn revert_goes_back_and_with_no_trial_answers_no_trial() {
    let dir = Scratch::new("conf-trial-revert");
    let (mut lp, mut app, path) = served(&dir, true);
    let legacy = Palette::named("legacy").unwrap();
    let revert = ask(&path, "revert");
    assert_eq!(
        heard(&mut lp, &mut app, &revert, Instant::now()),
        "error no-trial"
    );
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, Instant::now()), "ok");
    let revert = ask(&path, "revert");
    assert_eq!(heard(&mut lp, &mut app, &revert, Instant::now()), "ok");
    assert!(!app.trial_runs());
    assert_eq!(drawn(&app), legacy.color(1));
    assert_eq!(
        heard(&mut lp, &mut app, &trial, Instant::now()),
        "error reverted"
    );
    // on the trial's own connection, and by a key
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, Instant::now()), "ok");
    say(&trial, "revert");
    assert_eq!(heard(&mut lp, &mut app, &trial, Instant::now()), "ok");
    assert!(!app.trial_runs());
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, Instant::now()), "ok");
    assert!(app.trial_answered(false), "another key");
    assert_eq!(
        heard(&mut lp, &mut app, &trial, Instant::now()),
        "error reverted"
    );
    assert_eq!(drawn(&app), legacy.color(1));
}

// A trial that nothing ends goes back by itself 30 s after its first `ok`,
// and answers `error reverted`.
#[test]
fn a_trial_nothing_ends_goes_back_after_thirty_seconds() {
    let dir = Scratch::new("conf-trial-limit");
    let (mut lp, mut app, path) = served(&dir, true);
    let start = Instant::now();
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "ok");
    turns(&mut lp, &mut app, start + Duration::from_secs(29));
    assert!(app.trial_runs(), "within its 30 s");
    assert_eq!(
        heard(&mut lp, &mut app, &trial, start + Duration::from_secs(30)),
        "error reverted"
    );
    assert!(!app.trial_runs());
    assert_eq!(app.config.text(&keys::PALETTE), Some("legacy"));
}

// A preview answers once, at its end, and always goes back: after 10 s
// with `error reverted`, and on `k` with `ok`.
#[test]
fn a_preview_always_goes_back_and_k_answers_ok() {
    let dir = Scratch::new("conf-trial-preview");
    let (mut lp, mut app, path) = served(&dir, true);
    let nord = Palette::named("nord").unwrap();
    let start = Instant::now();
    let preview = ask(&path, "preview");
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs());
    assert_eq!(drawn(&app), nord.color(1), "the previewed color scheme");
    assert_eq!(
        heard(&mut lp, &mut app, &preview, start + Duration::from_secs(10)),
        "error reverted"
    );
    assert_eq!(app.config.text(&keys::PALETTE), Some("legacy"));
    let preview = ask(&path, "preview");
    turns(&mut lp, &mut app, start);
    assert!(app.trial_answered(true), "k");
    assert_eq!(heard(&mut lp, &mut app, &preview, start), "ok");
    assert!(!app.trial_runs());
    assert_eq!(app.config.text(&keys::PALETTE), Some("legacy"));
}

// vtium tries a candidate only where root owns it and no one else can
// write it: a staged vtium.conf or `trial/` that the group or others can
// write, or no `trial/` at all, gets `error no-candidate`, and nothing
// changes. A candidate that would not apply as a reload gets `error
// candidate-invalid`.
#[test]
fn a_candidate_others_can_write_or_none_gets_no_candidate() {
    use std::os::unix::fs::PermissionsExt;
    let dir = Scratch::new("conf-trial-unowned");
    let (mut lp, mut app, path) = served(&dir, true);
    let trial = dir.join("trial");
    let mode = |p: &Path, m: u32| {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).unwrap();
    };
    for (place, unsafe_mode, safe_mode) in [
        (trial.join("vtium.conf"), 0o646, 0o644),
        (trial.join("vtium.conf"), 0o664, 0o644),
        (trial.clone(), 0o757, 0o755),
        (dir.to_path_buf(), 0o775, 0o755),
    ] {
        mode(&place, unsafe_mode);
        let conn = ask(&path, "trial");
        assert_eq!(
            heard(&mut lp, &mut app, &conn, Instant::now()),
            "error no-candidate",
            "{} {unsafe_mode:o}",
            place.display()
        );
        mode(&place, safe_mode);
    }
    // a batch file that others can write spoils the candidate too
    std::fs::write(trial.join("batch.conf"), "").unwrap();
    mode(&trial.join("batch.conf"), 0o666);
    let conn = ask(&path, "trial");
    assert_eq!(
        heard(&mut lp, &mut app, &conn, Instant::now()),
        "error no-candidate",
        "the batch"
    );
    std::fs::remove_file(trial.join("batch.conf")).unwrap();
    conf(&trial, &format!("font-size = banana\n{}", candidate()));
    let conn = ask(&path, "trial");
    assert_eq!(
        heard(&mut lp, &mut app, &conn, Instant::now()),
        "error candidate-invalid"
    );
    std::fs::remove_dir_all(&trial).unwrap();
    let conn = ask(&path, "trial");
    assert_eq!(
        heard(&mut lp, &mut app, &conn, Instant::now()),
        "error no-candidate",
        "no trial folder"
    );
    assert!(!app.trial_runs());
    assert_eq!(app.config.text(&keys::PALETTE), Some("legacy"));
}

// vtium takes `trial` and `preview` from root alone: a user logged in on
// one of its consoles, who may reload, gets `error not-allowed`, and
// nothing changes.
#[test]
fn a_trial_from_a_user_other_than_root_is_not_allowed() {
    if rustix::process::geteuid().is_root() {
        eprintln!("the test runs as root, who may ask for a trial");
        return;
    }
    let dir = Scratch::new("conf-trial-not-root");
    let (mut lp, mut app, path) = served(&dir, false);
    for request in ["trial", "preview"] {
        let conn = ask(&path, request);
        assert_eq!(
            heard(&mut lp, &mut app, &conn, Instant::now()),
            "error not-allowed",
            "{request}"
        );
    }
    assert!(!app.trial_runs());
    let reload = ask(&path, "reload");
    assert_eq!(heard(&mut lp, &mut app, &reload, Instant::now()), "ok");
}
