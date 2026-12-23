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
//! - ADR-1401 D12, the control socket's table: `trial` and `preview` and their answers, from root alone.
//! - ADR-1406 D2, D7: a reload during a trial answers `trial-running` and changes nothing.
//! - ADR-1401 D12, "A closed candidate tried under an open policy goes back by a restart": exit status 100, and `no-supervisor` before anything applies.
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
use vtium_platform::input::{InputEvent, KeyEvent, Mods};
use vtium_term::Palette;

use super::conf_trial::{Back, TRIAL_LIMIT};
use super::reload_tests::{TWO, ask_over_socket, both, color, conf, ids, seat_on};
use super::{App, Exit};
use crate::config;
use crate::config::keys;
use crate::control::Who;
use crate::scratch::Scratch;
use crate::survive::supervisor::Supervisor;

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
pub(super) fn stage(app: &mut App, dir: &Path, text: &str) -> std::path::PathBuf {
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

// SIGHUP during a trial changes nothing, and systemd still hears the
// reload begin and end, as for any other reload: `RELOADING=1` with the
// time, then `READY=1`, so a `Type=notify-reload` unit's reload ends at
// once rather than at its timeout. The candidate goes on running.
#[test]
fn sighup_during_a_trial_tells_systemd_the_reload_began_and_ended() {
    use std::os::unix::net::UnixDatagram;
    let dir = Scratch::new("conf-trial-sighup");
    let (_lp, mut app) = seat_on(&dir, &running(), &[(1, "A"), (2, "B")]);
    let path = dir.join("notify");
    let systemd = UnixDatagram::bind(&path).unwrap();
    systemd.set_nonblocking(true).unwrap();
    let env = [(OsString::from("NOTIFY_SOCKET"), path.into_os_string())];
    app.set_notifier(crate::survive::notify::Notifier::from_env(&env).unwrap());
    let trial = stage(&mut app, &dir, &candidate());
    let loaded = app.read_candidate(&trial).unwrap();
    assert!(app.try_candidate(loaded, None).is_ok());
    let monotonic = || {
        let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
        let secs = u64::try_from(now.tv_sec).unwrap();
        let nanos = u64::try_from(now.tv_nsec).unwrap();
        secs.saturating_mul(1_000_000).saturating_add(nanos / 1_000)
    };
    let asked = monotonic();
    app.ask_reload();
    app.reload_turn(Instant::now());
    let mut words = Vec::new();
    let mut buf = [0_u8; 256];
    while let Ok(n) = systemd.recv(&mut buf) {
        words.push(String::from_utf8_lossy(&buf[..n]).into_owned());
    }
    let [begun, ended] = words.as_slice() else {
        panic!("two words: {words:?}");
    };
    let usec = begun
        .strip_prefix("RELOADING=1\nMONOTONIC_USEC=")
        .and_then(|t| t.strip_suffix('\n'))
        .and_then(|t| t.parse::<u64>().ok());
    assert!(usec.is_some_and(|u| u >= asked), "{words:?}");
    assert_eq!(ended, "READY=1\n");
    assert!(app.trial_runs(), "the trial still runs");
    assert_eq!(app.config.text(&keys::PALETTE), Some("nord"));
}

/// A seat with the configuration [`running`] and a candidate staged in
/// `dir`'s `trial/`, `dir` standing in for the VT's run directory, which
/// the test's user owns in root's place. Its control socket counts the
/// test's user as root where `root`, and otherwise only as a user logged
/// in on one of its consoles.
fn served(dir: &Path, root: bool) -> (Loop<App>, App, PathBuf) {
    let (lp, app, path) = serve(dir, root, &running(), &candidate());
    (lp, app, path)
}

/// [`served`] by root, with `running` as the seat's vtium.conf and
/// `candidate` staged.
fn served_with(dir: &Path, running: &str, candidate: &str) -> (Loop<App>, App, PathBuf) {
    serve(dir, true, running, candidate)
}

/// [`served`], with `running` as the seat's vtium.conf and `candidate`
/// staged.
pub(super) fn serve(
    dir: &Path,
    root: bool,
    running: &str,
    candidate: &str,
) -> (Loop<App>, App, PathBuf) {
    let (lp, mut app) = seat_on(dir, running, &[(1, "A"), (2, "B")]);
    let me = rustix::process::geteuid().as_raw();
    let who = Who::with(me.wrapping_add(1), Path::new("/proc"));
    let who = if root { who.root_is(me) } else { who };
    let path = dir.join("control");
    app.listen_control_for(crate::control::bind_at(&path).unwrap(), who);
    stage(&mut app, dir, candidate);
    app.set_run_dir(dir.to_path_buf(), me);
    (lp, app, path)
}

/// A connection to the control socket at `path` that has sent `line`.
pub(super) fn ask(path: &Path, line: &str) -> OwnedFd {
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
pub(super) fn say(conn: &OwnedFd, line: &str) {
    rustix::net::send(conn, line.as_bytes(), SendFlags::empty()).unwrap();
}

/// Turns the seat's loop until `conn` holds a packet, each turn's end at
/// `now`, and returns it as text; empty once vtium has closed it.
pub(super) fn heard(lp: &mut Loop<App>, app: &mut App, conn: &OwnedFd, now: Instant) -> String {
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
pub(super) fn turns(lp: &mut Loop<App>, app: &mut App, now: Instant) {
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
    // The close reaches the loop as a hangup on the connection; under load
    // it can take more than one round of turns, so wait for it, bounded.
    let bound = Instant::now() + Duration::from_secs(5);
    while app.trial_runs() && Instant::now() < bound {
        turns(&mut lp, &mut app, Instant::now());
    }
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

// `revert` is no request: on a connection of its own it gets `error
// unknown-request` whether a trial runs or not, and on a trial's own
// connection it gets the same and the trial goes on. A connection that
// closes, or any other key than `k`, goes back.
#[test]
fn revert_is_no_request_and_the_trial_goes_on() {
    let dir = Scratch::new("conf-trial-revert");
    let (mut lp, mut app, path) = served(&dir, true);
    let legacy = Palette::named("legacy").unwrap();
    let nord = Palette::named("nord").unwrap();
    let revert = ask(&path, "revert");
    assert_eq!(
        heard(&mut lp, &mut app, &revert, Instant::now()),
        "error unknown-request"
    );
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, Instant::now()), "ok");
    let revert = ask(&path, "revert");
    assert_eq!(
        heard(&mut lp, &mut app, &revert, Instant::now()),
        "error unknown-request"
    );
    say(&trial, "revert");
    assert_eq!(
        heard(&mut lp, &mut app, &trial, Instant::now()),
        "error unknown-request"
    );
    assert!(app.trial_runs(), "the trial goes on");
    assert_eq!(drawn(&app), nord.color(1));
    assert!(app.trial_answered(false), "another key");
    assert_eq!(
        heard(&mut lp, &mut app, &trial, Instant::now()),
        "error reverted"
    );
    assert_eq!(drawn(&app), legacy.color(1));
}

// A `trial` whose candidate changes nothing that runs answers `runs`, and
// vtium tries nothing: no trial runs, no banner shows, and the connection
// closes. A look that no head draws runs nowhere, so a candidate that
// adds one or changes one runs already too. A candidate that changes a
// key that runs, or a look a head draws, is tried as before, and so is a
// preview of a candidate that changes nothing.
//
// References:
// - The UI spec's rules on every screen, rule 5: Save installs with no trial when the session already runs every change.
#[test]
fn a_trial_of_a_candidate_that_changes_nothing_that_runs_answers_runs() {
    let unused = "[look spare]\npalette = nord\n";
    for (candidate, answer) in [
        (running(), "runs"),
        (format!("{}{unused}", running()), "runs"),
        (
            format!("{}[look spare]\npalette = vga\n", running()),
            "runs",
        ),
        (candidate(), "ok"),
        (
            format!("{}[look spare]\npalette = nord\n", running())
                .replace("[display-group a]\n", "[display-group a]\nlook = spare\n"),
            "ok",
        ),
    ] {
        let dir = Scratch::new("conf-trial-runs");
        let (mut lp, mut app, path) =
            serve(&dir, true, &format!("{}{unused}", running()), &candidate);
        let trial = ask(&path, "trial");
        assert_eq!(
            heard(&mut lp, &mut app, &trial, Instant::now()),
            answer,
            "{candidate}"
        );
        if answer == "runs" {
            assert!(!app.trial_runs(), "{candidate}");
            assert!(
                app.heads.iter().all(|h| h.notice().is_none()),
                "{candidate}"
            );
            assert_eq!(
                heard(&mut lp, &mut app, &trial, Instant::now()),
                "",
                "closed"
            );
        } else {
            assert!(app.trial_runs(), "{candidate}");
        }
    }
    let dir = Scratch::new("conf-trial-runs-preview");
    let (mut lp, mut app, path) = serve(&dir, true, &running(), &running());
    let _preview = ask(&path, &preview_for(&app, "a"));
    turns(&mut lp, &mut app, Instant::now());
    assert!(app.trial_runs(), "a preview runs whatever it changes");
}

/// Writes `text` to `path`, readable by everyone and written by its owner
/// alone, as the trust rule asks.
fn write(path: &Path, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644)).unwrap();
}

/// A batch file's text that activates the file `name` in `dir`.
fn activates(dir: &Path, name: &str) -> String {
    format!("{}\n", dir.join(name).display())
}

/// [`serve`] by root, with `candidate` staged, where vtium reads its batch
/// from `dir`'s `batch.conf`, which holds `applied`, and trusts the test's
/// user's files below `dir`, so that the staged batch counts as root's.
/// Returns the installed batch file too.
fn batched(dir: &Path, candidate: &str, applied: &str) -> (Loop<App>, App, PathBuf, PathBuf) {
    use vtium_settings::Trust;
    use vtium_settings::batch::Places;
    use vtium_settings::cullet::Rule;
    let (lp, mut app, path) = serve(dir, true, &running(), candidate);
    let me = rustix::process::geteuid().as_raw();
    app.set_font_sources(crate::font::Sources {
        trust: Trust::owner(me).below(dir),
        ..super::tests::no_fonts()
    });
    let installed = dir.join("batch.conf");
    write(&installed, applied);
    app.set_batch_places(
        Places {
            file: installed.clone(),
            vconsole_conf: PathBuf::from("/dev/null"),
            cmdline: PathBuf::from("/dev/null"),
            ..Places::system()
        },
        Rule::new(Trust::owner(me)).below(dir),
    );
    (lp, app, path, installed)
}

// vtium answers `runs` only for the batch it applied, not for the batch
// file on disk now. Root can write a batch file that vtium has not read:
// by hand, with no reload, or by an apply whose batch file was written
// and whose vtium.conf write then failed, so the trial went back. A
// candidate that stages that new batch, or stages none and so runs the
// installed file's, changes what runs, and is tried.
#[test]
fn a_batch_file_vtium_has_not_applied_is_tried() {
    for staged in [true, false] {
        let dir = Scratch::new("conf-trial-runs-unread");
        let applied = activates(&dir, "applied.palette");
        let (mut lp, mut app, path, installed) = batched(&dir, &running(), &applied);
        let new = activates(&dir, "new.palette");
        // root's batch file, which vtium has not read
        write(&installed, &new);
        if staged {
            write(&dir.join("trial").join("batch.conf"), &new);
        }
        let trial = ask(&path, "trial");
        assert_eq!(
            heard(&mut lp, &mut app, &trial, Instant::now()),
            "ok",
            "a staged batch: {staged}"
        );
        assert!(app.trial_runs(), "a staged batch: {staged}");
    }
}

// Each part of a candidate that runs is checked on its own: a candidate
// that changes only its staged batch, only a head rule, or only the
// policy is tried, though every key it sets runs. A staged batch that is
// the one vtium applied, with nothing else changed, runs already.
#[test]
fn a_candidate_that_changes_only_its_batch_a_rule_or_the_policy_is_tried() {
    let rule = running().replace("[rules]\n", "[rules]\ndisplay connector:mem/B -> a\n");
    let policy = running().replace("version = 1\n", "version = 1\npolicy = closed\n");
    for (what, candidate, staged, answer) in [
        ("nothing", running(), "applied.palette", "runs"),
        ("the batch", running(), "other.palette", "ok"),
        ("a rule", rule, "applied.palette", "ok"),
        ("the policy", policy, "applied.palette", "ok"),
    ] {
        let dir = Scratch::new("conf-trial-runs-parts");
        let applied = activates(&dir, "applied.palette");
        let (mut lp, mut app, path, _) = batched(&dir, &candidate, &applied);
        // a closed policy is tried only where something starts vtium again
        app.set_supervisor(Supervisor::Systemd);
        write(
            &dir.join("trial").join("batch.conf"),
            &activates(&dir, staged),
        );
        let trial = ask(&path, "trial");
        assert_eq!(
            heard(&mut lp, &mut app, &trial, Instant::now()),
            answer,
            "{what}"
        );
        assert_eq!(app.trial_runs(), answer == "ok", "{what}");
    }
}

// vtium counts the trial's countdown itself: a trial that nothing ends
// goes back by itself 10 s after its first `ok`, when its notice's count
// ends, and answers `error timed-out`, apart from a trial that a key sent
// back.
#[test]
fn a_trial_nothing_ends_times_out_at_the_end_of_its_count() {
    let dir = Scratch::new("conf-trial-limit");
    let (mut lp, mut app, path) = served(&dir, true);
    let start = Instant::now();
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "ok");
    turns(&mut lp, &mut app, start + Duration::from_millis(9900));
    assert!(app.trial_runs(), "within its count");
    assert_eq!(
        heard(&mut lp, &mut app, &trial, start + Duration::from_secs(10)),
        "error timed-out"
    );
    assert!(!app.trial_runs());
    assert_eq!(app.config.text(&keys::PALETTE), Some("legacy"));
}

// Once `k` kept a trial, the count no longer ends it: vtium runs the
// candidate while vtium-config installs it, until `installed`, and goes
// back only 30 s after the notice was drawn, the recovery limit for an
// install that never ends, with `error reverted`.
#[test]
fn a_kept_trial_waits_for_installed_past_its_count() {
    let dir = Scratch::new("conf-trial-kept-wait");
    let (mut lp, mut app, path) = served(&dir, true);
    let start = Instant::now();
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "ok");
    assert!(app.trial_answered(true), "k");
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "kept");
    turns(&mut lp, &mut app, start + Duration::from_secs(20));
    assert!(app.trial_runs(), "past the count, the candidate runs");
    assert_eq!(
        heard(&mut lp, &mut app, &trial, start + TRIAL_LIMIT),
        "error reverted"
    );
    assert!(!app.trial_runs());
}

/// The line that asks for a preview for the session shown on head `name`.
fn preview_for(app: &App, name: &str) -> String {
    let a = super::reload_tests::at(app, name);
    format!("preview {name} {}", app.heads[a].console.id)
}

// A preview answers once, at its end. After 10 s with no key, and on any
// other key than `k`, it goes back and answers `error reverted`; a preview
// whose connection closes goes back at once. It shows the preview's
// countdown and takes the keyboards' keys as a trial does. `k` answers
// `ok`, and the candidate goes on running for the session that asked: a
// reload keeps it, and once that session ends, vtium runs the installed
// configuration again, which a reload then keeps.
//
// References:
// - The UI spec's rules on every screen, rule 4: a confirmed route lasts as long as a confirmed look, until the person logs out of that VT, through a reload.
#[test]
fn k_on_a_preview_keeps_the_candidate_until_the_session_that_asked_ends() {
    use crate::head::chord::HeadChord;
    // the seat runs on past its 10 s with no display drawn anew, so it
    // waits for a display for ever
    const WAITS: &str = "display-wait = forever\n";
    let dir = Scratch::new("conf-trial-preview");
    let (mut lp, mut app, path) = served_with(
        &dir,
        &format!("{WAITS}{}", running()),
        &format!("{WAITS}{}", candidate()),
    );
    let node = keyboard(&mut app);
    let (nord, legacy) = (
        Palette::named("nord").unwrap(),
        Palette::named("legacy").unwrap(),
    );
    let start = Instant::now();
    let a = super::reload_tests::at(&app, "a");
    assert!(app.open_console(a, start), "a second console on a");
    turns(&mut lp, &mut app, start);
    let preview = ask(&path, &preview_for(&app, "a"));
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs());
    assert!(app.trial_counts(), "its count runs from the drawn notice");
    assert_eq!(drawn(&app), nord.color(1), "the previewed color scheme");
    let shown = crate::notice::words::preview(10);
    assert!(
        app.heads
            .iter()
            .filter(|h| !h.views.is_empty())
            .all(|h| h.notice() == Some(shown.as_str())),
        "the preview's countdown"
    );
    assert_eq!(
        heard(&mut lp, &mut app, &preview, start + Duration::from_secs(10)),
        "error reverted"
    );
    assert_eq!(app.config.text(&keys::PALETTE), Some("legacy"));
    // the preview's connection closes: it goes back with no answer
    let preview = ask(&path, &preview_for(&app, "a"));
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs());
    rustix::net::shutdown(&preview, rustix::net::Shutdown::Write).unwrap();
    assert_eq!(heard(&mut lp, &mut app, &preview, start), "");
    assert!(!app.trial_runs());
    assert_eq!(drawn(&app), legacy.color(1));
    // k keeps the candidate
    let preview = ask(&path, &preview_for(&app, "a"));
    turns(&mut lp, &mut app, start);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    assert_eq!(heard(&mut lp, &mut app, &preview, start), "ok");
    assert!(!app.trial_runs());
    assert_eq!(drawn(&app), nord.color(1), "kept");
    assert_eq!(app.reload(), Ok(Vec::new()), "a reload");
    turns(&mut lp, &mut app, start);
    assert_eq!(drawn(&app), nord.color(1), "the reload kept it");
    assert!(ids(&app, "a").contains(&2), "and the candidate's rule");
    app.chord(Some(a), HeadChord::CloseConsole, false, start);
    turns(&mut lp, &mut app, start);
    assert_eq!(drawn(&app), legacy.color(1), "it went with its session");
    assert!(!ids(&app, "a").contains(&2));
    assert_eq!(app.reload(), Ok(Vec::new()), "a reload");
    turns(&mut lp, &mut app, start);
    assert_eq!(drawn(&app), legacy.color(1), "and the reload keeps that");
}

// Both groups have a console 1. When b logs out, the installed file puts a first again. Only b gets a new login.
//
// References:
// - ADR-1406 D3: a rebuilt display group keeps each session by group name and console id.
// - The UI spec's rules on every screen, rule 4: a confirmed route lasts until logout.
#[test]
fn logout_after_a_preview_reorders_groups_restarts_only_the_session_that_ended() {
    use super::reload_tests::at;
    let dir = Scratch::new("conf-preview-reorder");
    let reversed = TWO.replace(
        "[display-group a]\n[display-group b]",
        "[display-group b]\n[display-group a]",
    );
    let (mut lp, mut app, path) = served_with(&dir, TWO, &reversed);
    let node = keyboard(&mut app);
    let start = Instant::now();
    let before = both(&mut app);
    assert_eq!(before[0].0, before[1].0);
    let (_, (Some(pid), _)) = before[1] else {
        panic!("b has no session");
    };
    assert_eq!(at(&app, "a"), 0);
    let preview = ask(&path, &preview_for(&app, "b"));
    turns(&mut lp, &mut app, start);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    assert_eq!(heard(&mut lp, &mut app, &preview, start), "ok");
    assert_eq!(at(&app, "b"), 0);
    assert_eq!(both(&mut app), before);

    rustix::process::kill_process(
        rustix::process::Pid::from_raw(i32::try_from(pid).unwrap()).unwrap(),
        rustix::process::Signal::KILL,
    )
    .unwrap();
    for _ in 0..1000 {
        if at(&app, "a") == 0 {
            break;
        }
        lp.dispatch(Some(Duration::from_millis(10)), &mut app)
            .unwrap();
        app.turn(start);
    }
    assert_eq!(at(&app, "a"), 0, "logout restores the installed order");
    let after = both(&mut app);
    assert_eq!(after[0], before[0], "a keeps its session and text");
    let (_, (next, _)) = after[1];
    assert!(next.is_some_and(|p| p != pid), "b starts a new login");
}

// A session that kept a preview logs out while another session's preview
// counts down. `k` then keeps that other preview whole: the console draws
// its candidate and its keys of the top level, over the installed file,
// and the configuration the first session kept does not come back, at a
// reload or once the second session ends.
//
// References:
// - The UI spec's rules on every screen, rule 4: a confirmed route lasts as long as a confirmed look, until the person logs out of that VT.
#[test]
fn k_on_a_preview_while_a_kept_preview_s_session_ends_keeps_the_new_one() {
    use crate::head::chord::HeadChord;
    const WAITS: &str = "display-wait = forever\n";
    let dir = Scratch::new("conf-trial-preview-ended");
    // a's candidate adds a rule for a display that is not there, so no
    // display moves between the heads
    let rule = "display connector:mem/C -> a\n";
    let (mut lp, mut app, path) = served_with(
        &dir,
        &format!("{WAITS}{}", running()),
        &format!("{WAITS}palette = nord\n{TWO}").replace("[rules]\n", &format!("[rules]\n{rule}")),
    );
    let runs_rule = |app: &App| String::from_utf8_lossy(&app.running_file).contains(rule);
    let node = keyboard(&mut app);
    let (nord, legacy, solarized) = (
        Palette::named("nord").unwrap(),
        Palette::named("legacy").unwrap(),
        Palette::named("solarized").unwrap(),
    );
    let on_b = |app: &App| {
        let b = super::reload_tests::at(app, "b");
        app.heads[b]
            .console
            .session
            .term()
            .terminal
            .palette()
            .color(1)
    };
    let start = Instant::now();
    let a = super::reload_tests::at(&app, "a");
    assert!(app.open_console(a, start), "a second console on a");
    turns(&mut lp, &mut app, start);
    // the session on a keeps its preview
    let preview = ask(&path, &preview_for(&app, "a"));
    turns(&mut lp, &mut app, start);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    assert_eq!(heard(&mut lp, &mut app, &preview, start), "ok");
    assert_eq!(drawn(&app), nord.color(1));
    assert!(runs_rule(&app));
    // the session on b previews its own candidate, made from the installed
    // file, and the session on a logs out during its count
    conf(
        &dir.join("trial"),
        &format!("{WAITS}palette = solarized\n{TWO}"),
    );
    let b = super::reload_tests::at(&app, "b");
    let preview = ask(&path, &preview_for(&app, "b"));
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs());
    app.chord(Some(a), HeadChord::CloseConsole, false, start);
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "the preview of b still runs");
    app.device_input(node, press(0x6b, Mods::empty()), start);
    assert_eq!(heard(&mut lp, &mut app, &preview, start), "ok");
    turns(&mut lp, &mut app, start);
    assert_eq!(on_b(&app), solarized.color(1), "b's candidate runs");
    assert_eq!(app.config.text(&keys::PALETTE), Some("solarized"));
    assert!(!runs_rule(&app), "a's rule went with a");
    assert_eq!(app.reload(), Ok(Vec::new()), "a reload");
    turns(&mut lp, &mut app, start);
    assert_eq!(on_b(&app), solarized.color(1), "the reload kept b's");
    assert_eq!(app.config.text(&keys::PALETTE), Some("solarized"));
    assert!(!runs_rule(&app), "and a's did not come back");
    // the session on b logs out
    let id = app.heads[b].console.id;
    app.look_session_ended(b, id, start);
    turns(&mut lp, &mut app, start);
    assert_eq!(on_b(&app), legacy.color(1), "b's went with its session");
    assert_eq!(app.config.text(&keys::PALETTE), Some("legacy"));
    assert!(!runs_rule(&app), "and a's did not come back");
}

/// A seat whose session on head `a` kept a preview of [`candidate`],
/// which changed `palette` and the rules, over the installed
/// [`running`]; with its loop, the control socket's path, and the
/// keyboard.
fn kept_preview(dir: &Path) -> (Loop<App>, App, PathBuf, &'static Path) {
    let (mut lp, mut app, path) = served(dir, true);
    let node = keyboard(&mut app);
    let start = Instant::now();
    let preview = ask(&path, &preview_for(&app, "a"));
    turns(&mut lp, &mut app, start);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    assert_eq!(heard(&mut lp, &mut app, &preview, start), "ok");
    assert_eq!(drawn(&app), Palette::named("nord").unwrap().color(1));
    (lp, app, path, node)
}

// The newer file wins over a kept preview. A Save of another route after
// a preview was kept tries that route: the trial's file changed the
// rules and `palette` since the kept candidate's base, so it keeps its
// own, and the trial runs, in place of answering `runs` for the kept
// candidate laid over it.
//
// References:
// - The UI spec's rules on every screen, rule 5: Save installs with no trial only when the session already runs every change.
#[test]
fn a_save_of_another_route_after_a_kept_preview_tries_that_route() {
    let dir = Scratch::new("conf-trial-kept-then-save");
    let (mut lp, mut app, path, _) = kept_preview(&dir);
    let other = "display connector:mem/C -> a\n";
    let saved = format!("palette = nord\n{TWO}").replace("[rules]\n", &format!("[rules]\n{other}"));
    conf(&dir.join("trial"), &saved);
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, Instant::now()), "ok");
    assert!(app.trial_runs(), "the saved route is tried");
    let runs = String::from_utf8_lossy(&app.running_file).into_owned();
    assert!(runs.contains(other), "{runs}");
    assert!(!runs.contains("mem/B -> a"), "{runs}");
}

// The newer file wins over a kept preview. Root removes a display group
// that the kept candidate's rules name, with the rules that name it: a
// reload applies root's file, since it changed the rules since the kept
// candidate's base. The rules stay root's once root puts them back, since
// they changed after `k`, and the kept color scheme stays.
#[test]
fn a_reload_that_removes_a_display_group_the_kept_rules_name_applies() {
    let dir = Scratch::new("conf-trial-kept-group-gone");
    let (mut lp, mut app, _, _) = kept_preview(&dir);
    conf(
        &dir,
        "palette = legacy\nversion = 1\n[display-group a]\n[rules]\ndisplay connector:mem/A -> a\n",
    );
    // the display group goes once its sessions end
    let ends = vec![(super::reload::Waits::SessionsEnd, "b".to_owned())];
    assert_eq!(app.reload(), Ok(ends), "root's file applies");
    turns(&mut lp, &mut app, Instant::now());
    let runs = String::from_utf8_lossy(&app.running_file).into_owned();
    assert!(!runs.contains("[display-group b]"), "{runs}");
    assert!(!ids(&app, "a").contains(&2), "the kept rule went");
    assert_eq!(drawn(&app), Palette::named("nord").unwrap().color(1));
    conf(&dir, &running());
    assert_eq!(app.reload(), Ok(Vec::new()), "root's first file again");
    turns(&mut lp, &mut app, Instant::now());
    assert_eq!((ids(&app, "a"), ids(&app, "b")), (vec![1], vec![2]));
    assert_eq!(drawn(&app), Palette::named("nord").unwrap().color(1));
}

// A reload that leaves the kept candidate's parts as its base has them
// keeps the candidate: its color scheme and its rule stay, beside the
// reload's own change.
#[test]
fn a_reload_of_other_parts_keeps_the_kept_preview() {
    let dir = Scratch::new("conf-trial-kept-other");
    let (mut lp, mut app, _, _) = kept_preview(&dir);
    conf(&dir, &format!("{}[look big]\nfont-size = 20\n", running()));
    assert_eq!(app.reload(), Ok(Vec::new()), "a reload");
    turns(&mut lp, &mut app, Instant::now());
    assert_eq!(drawn(&app), Palette::named("nord").unwrap().color(1));
    assert!(ids(&app, "a").contains(&2), "the kept rule stays");
    let runs = String::from_utf8_lossy(&app.running_file).into_owned();
    assert!(runs.contains("[look big]"), "{runs}");
}

/// The installed file of [`kept_route_of_c`]: [`TWO`] with a third
/// display group, `c`, that no rule names.
const THREE: &str = "palette = legacy\nversion = 1\n[display-group a]\n[display-group b]\n[display-group c]\n[rules]\ndisplay connector:mem/A -> a\ndisplay connector:mem/B -> b\n";

/// The rule that the route kept in [`kept_route_of_c`] adds: display C,
/// which is not there, goes to `c`.
const TO_C: &str = "display connector:mem/C -> c\n";

/// A seat that runs [`THREE`], whose session on head `a` kept a preview
/// that sets the nord color scheme and sends display C to `c`; with its
/// loop.
fn kept_route_of_c(dir: &Path) -> (Loop<App>, App) {
    let candidate = THREE
        .replace("legacy", "nord")
        .replace("[rules]\n", &format!("[rules]\n{TO_C}"));
    let (mut lp, mut app, path) = served_with(dir, THREE, &candidate);
    let node = keyboard(&mut app);
    let start = Instant::now();
    let preview = ask(&path, &preview_for(&app, "a"));
    turns(&mut lp, &mut app, start);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    assert_eq!(heard(&mut lp, &mut app, &preview, start), "ok");
    assert_eq!(drawn(&app), Palette::named("nord").unwrap().color(1));
    (lp, app)
}

// A kept route yields to an installed file that it no longer fits. Root
// removes display group `c`, which only the kept rules name, and leaves
// the rules as the kept route's base has them. Laid over root's file, the
// kept rules would name a display group that is not there, and every
// reload would be refused until the session ends. So the reload applies
// root's file without the route, and the log says so in one line. The
// route does not come back at the next reload.
//
// References:
// - The UI spec's rules on every screen, rule 4: a confirmed route lasts as long as a confirmed look, through a reload.
#[test]
fn a_reload_the_kept_route_no_longer_fits_runs_the_installed_file() {
    let dir = Scratch::new("conf-trial-kept-unfit");
    let (mut lp, mut app) = kept_route_of_c(&dir);
    let console = app.heads[super::reload_tests::at(&app, "a")].console.id;
    crate::getty::tests::logged();
    let root = THREE.replace("[display-group c]\n", "");
    conf(&dir, &root);
    assert!(app.reload().is_ok(), "root's file applies");
    turns(&mut lp, &mut app, Instant::now());
    assert_eq!(
        String::from_utf8_lossy(&app.running_file),
        root,
        "root's file runs, without the route"
    );
    assert_eq!(app.config.text(&keys::PALETTE), Some("legacy"));
    assert_eq!(drawn(&app), Palette::named("legacy").unwrap().color(1));
    let yielded = super::words::route_yielded("a", console);
    assert_eq!(
        crate::getty::tests::logged()
            .iter()
            .filter(|l| **l == yielded)
            .count(),
        1,
        "one line says the route went"
    );
    assert_eq!(app.reload(), Ok(Vec::new()), "the next reload");
    turns(&mut lp, &mut app, Instant::now());
    assert_eq!(String::from_utf8_lossy(&app.running_file), root);
}

// Under the split, the root process checks root's file alone, which
// applies, and orders the reload. The drawing process, which holds the
// kept route, applies root's file without the route and answers that the
// reload applied, so both processes run one file.
#[cfg(feature = "split")]
#[test]
fn under_the_split_a_reload_the_kept_route_no_longer_fits_applies() {
    use std::os::fd::AsFd;
    use std::rc::Rc;
    use vtium_broker_protocol::{ConfFile, Courier, Got, Link, Order, Reloaded, Request};
    let dir = Scratch::new("conf-trial-kept-unfit-split");
    let (mut lp, mut app) = kept_route_of_c(&dir);
    let (root, theirs) = Link::pair().unwrap();
    app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
        .unwrap();
    let file = THREE.replace("[display-group c]\n", "");
    conf(&dir, &file);
    let (conf, fd) = ConfFile::file(file.as_bytes()).unwrap().unwrap();
    root.order(&Order::Reload(conf), Some(fd.as_fd())).unwrap();
    let mut answer = None;
    for _ in 0..1000 {
        lp.dispatch(Some(Duration::from_millis(10)), &mut app)
            .unwrap();
        while let Got::Message(Ok(request)) = root.next_request().unwrap() {
            if let Request::Reloaded(reloaded) = request {
                answer = Some(reloaded);
            }
        }
        if answer.is_some() {
            break;
        }
    }
    assert!(
        matches!(answer, Some(Reloaded::Applied { .. })),
        "{answer:?}"
    );
    assert_eq!(String::from_utf8_lossy(&app.running_file), file);
}

// A file that does not apply without the kept route either is refused as
// before, and the route stays, since the route is not what refused it:
// root's rules name a display group that is not there. The next file
// that applies keeps the route.
#[test]
fn a_file_refused_without_the_kept_route_keeps_the_route() {
    let dir = Scratch::new("conf-trial-kept-refused");
    let (mut lp, mut app) = kept_route_of_c(&dir);
    crate::getty::tests::logged();
    let refused = THREE.replace("[rules]\n", "[rules]\ndisplay connector:mem/D -> d\n");
    conf(&dir, &refused);
    assert_eq!(app.reload(), Err(super::reload::Refused::Invalid));
    turns(&mut lp, &mut app, Instant::now());
    assert!(String::from_utf8_lossy(&app.running_file).contains(TO_C));
    assert_eq!(drawn(&app), Palette::named("nord").unwrap().color(1));
    conf(&dir, &format!("{THREE}[look big]\nfont-size = 20\n"));
    assert_eq!(app.reload(), Ok(Vec::new()), "a file that applies");
    turns(&mut lp, &mut app, Instant::now());
    assert!(
        String::from_utf8_lossy(&app.running_file).contains(TO_C),
        "the route stays"
    );
}

/// The candidate of a Save that removes display group `c`, which only the
/// rules that [`kept_route_of_c`] kept name: [`THREE`] without `c`.
fn without_c() -> String {
    THREE.replace("[display-group c]\n", "")
}

/// How many lines of the log since the last call say that the route of
/// [`kept_route_of_c`] went at a kept trial.
fn yields_logged(app: &App) -> usize {
    let console = app.heads[super::reload_tests::at(app, "a")].console.id;
    let yielded = super::words::route_yielded_to_trial("a", console);
    crate::getty::tests::logged()
        .iter()
        .filter(|l| **l == yielded)
        .count()
}

// A Save's trial that the kept route no longer fits runs the candidate on
// its own. The candidate removes display group `c`, which only the kept
// rules name: laid over it, the kept rules would name a display group
// that is not there, and the Save could not be tried until the session
// ends. `k` keeps the candidate, and once vtium-config has installed it,
// the route goes, which the log says in one line. A reload of the
// installed candidate does not bring the route back.
//
// References:
// - The UI spec's rules on every screen, rule 4: a confirmed route lasts as long as a confirmed look, through a reload.
// - The UI spec's rules on every screen, rule 5: a Save is tried, and `k` keeps it.
#[test]
fn a_save_the_kept_route_no_longer_fits_is_tried_and_k_drops_the_route() {
    let dir = Scratch::new("conf-trial-kept-unfit-save");
    let (mut lp, mut app) = kept_route_of_c(&dir);
    let saved = without_c();
    conf(&dir.join("trial"), &saved);
    yields_logged(&app);
    let trial = ask(&dir.join("control"), "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, Instant::now()), "ok");
    assert_eq!(
        String::from_utf8_lossy(&app.running_file),
        saved,
        "the candidate runs on its own"
    );
    assert_eq!(drawn(&app), Palette::named("legacy").unwrap().color(1));
    assert!(app.trial_answered(true), "k");
    assert_eq!(heard(&mut lp, &mut app, &trial, Instant::now()), "kept");
    say(&trial, "installed");
    assert_eq!(
        heard(&mut lp, &mut app, &trial, Instant::now()),
        "",
        "closed"
    );
    assert!(!app.trial_runs());
    assert_eq!(yields_logged(&app), 1, "one line says the route went");
    conf(&dir, &saved);
    assert_eq!(
        app.reload(),
        Ok(Vec::new()),
        "a reload of the installed file"
    );
    turns(&mut lp, &mut app, Instant::now());
    assert_eq!(String::from_utf8_lossy(&app.running_file), saved);
    assert_eq!(drawn(&app), Palette::named("legacy").unwrap().color(1));
}

// A Save's trial that ran without the kept route goes back to what ran
// before, the route included, on any key other than `k` and at the end
// of its count. The route then lasts through a reload as before, and no
// line says it went.
#[test]
fn a_save_the_kept_route_no_longer_fits_goes_back_with_the_route() {
    let dir = Scratch::new("conf-trial-kept-unfit-back");
    let (mut lp, mut app) = kept_route_of_c(&dir);
    let saved = without_c();
    conf(&dir.join("trial"), &saved);
    yields_logged(&app);
    let runs_route = |app: &App| {
        let runs = String::from_utf8_lossy(&app.running_file).into_owned();
        runs.contains(TO_C) && runs.contains("[display-group c]")
    };
    let nord = Palette::named("nord").unwrap().color(1);
    let trial = ask(&dir.join("control"), "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, Instant::now()), "ok");
    assert!(!runs_route(&app), "the candidate runs on its own");
    assert!(app.trial_answered(false), "another key");
    assert_eq!(
        heard(&mut lp, &mut app, &trial, Instant::now()),
        "error reverted"
    );
    assert!(runs_route(&app), "the route runs again");
    assert_eq!(drawn(&app), nord);
    let start = Instant::now();
    let trial = ask(&dir.join("control"), "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "ok");
    assert!(!runs_route(&app), "the candidate runs on its own");
    assert_eq!(
        heard(&mut lp, &mut app, &trial, start + Duration::from_secs(10)),
        "error timed-out"
    );
    assert!(runs_route(&app), "the route runs again");
    assert_eq!(drawn(&app), nord);
    assert_eq!(app.reload(), Ok(Vec::new()), "a reload");
    turns(&mut lp, &mut app, Instant::now());
    assert!(runs_route(&app), "the route stays");
    assert_eq!(yields_logged(&app), 0, "no line says the route went");
}

// A Save's candidate that is refused on its own, as well as with the kept
// route laid over it, is refused as before, and the route stays, since
// the route is not what refused it: root's rules name a display group
// that is not there. The next file that applies keeps the route.
#[test]
fn a_save_refused_without_the_kept_route_is_refused() {
    let dir = Scratch::new("conf-trial-kept-unfit-refused");
    let (mut lp, mut app) = kept_route_of_c(&dir);
    let refused = without_c().replace("[rules]\n", "[rules]\ndisplay connector:mem/D -> d\n");
    conf(&dir.join("trial"), &refused);
    yields_logged(&app);
    let trial = ask(&dir.join("control"), "trial");
    assert_eq!(
        heard(&mut lp, &mut app, &trial, Instant::now()),
        "error candidate-invalid"
    );
    assert!(!app.trial_runs());
    assert!(String::from_utf8_lossy(&app.running_file).contains(TO_C));
    assert_eq!(drawn(&app), Palette::named("nord").unwrap().color(1));
    assert_eq!(yields_logged(&app), 0, "no line says the route went");
    conf(&dir, &format!("{THREE}[look big]\nfont-size = 20\n"));
    assert_eq!(app.reload(), Ok(Vec::new()), "a file that applies");
    turns(&mut lp, &mut app, Instant::now());
    assert!(
        String::from_utf8_lossy(&app.running_file).contains(TO_C),
        "the route stays"
    );
}

// Under the split, the root process checks a Save's candidate on its own,
// which applies, and orders its trial. The drawing process, which holds
// the kept route, decides the route's fate as vtium in one process does:
// it tries the candidate on its own and answers that it applied, so both
// processes run one file. The order to go back brings the route back; a
// candidate refused on its own as well is not tried; and the order to
// keep the candidate drops the route, with one line in the log.
#[cfg(feature = "split")]
#[test]
fn under_the_split_a_save_the_kept_route_no_longer_fits_is_tried_on_its_own() {
    use std::os::fd::AsFd;
    use std::rc::Rc;
    use vtium_broker_protocol::{
        Candidate, ConfFile, Courier, Got, Link, NotTried, Order, Request, TrialAnswer, TrialKind,
    };
    let dir = Scratch::new("conf-trial-kept-unfit-save-split");
    let (mut lp, mut app) = kept_route_of_c(&dir);
    let (root, theirs) = Link::pair().unwrap();
    app.set_broker(Rc::new(Courier::new(Link::passed(theirs).unwrap())))
        .unwrap();
    yields_logged(&app);
    let order = |trial: u32, text: &str| {
        conf(&dir.join("trial"), text);
        let (conf, fd) = ConfFile::file(text.as_bytes()).unwrap().unwrap();
        let order = Order::Trial(Candidate {
            trial,
            kind: TrialKind::Trial,
            conf,
            batch: false,
            session: None,
        });
        root.order(&order, Some(fd.as_fd())).unwrap();
    };
    let answer = |lp: &mut Loop<App>, app: &mut App| {
        for _ in 0..100 {
            lp.dispatch(Some(Duration::from_millis(10)), app).unwrap();
            app.turn(Instant::now());
            while let Got::Message(Ok(request)) = root.next_request().unwrap() {
                if let Request::TrialAnswer { answer, .. } = request {
                    return Some(answer);
                }
            }
        }
        None
    };
    let runs = |app: &App| String::from_utf8_lossy(&app.running_file).into_owned();
    let saved = without_c();
    order(1, &saved);
    let applied = answer(&mut lp, &mut app);
    assert!(
        matches!(applied, Some(TrialAnswer::Ok { .. })),
        "{applied:?}"
    );
    assert_eq!(runs(&app), saved, "the candidate runs on its own");
    root.order(&Order::GoBack, None).unwrap();
    assert_eq!(answer(&mut lp, &mut app), Some(TrialAnswer::Reverted));
    assert!(runs(&app).contains(TO_C), "the route runs again");
    order(
        2,
        &saved.replace("[rules]\n", "[rules]\ndisplay connector:mem/D -> d\n"),
    );
    assert_eq!(
        answer(&mut lp, &mut app),
        Some(TrialAnswer::NotTried(NotTried::CandidateInvalid))
    );
    assert!(runs(&app).contains(TO_C), "the route stays");
    order(3, &saved);
    let applied = answer(&mut lp, &mut app);
    assert!(
        matches!(applied, Some(TrialAnswer::Ok { .. })),
        "{applied:?}"
    );
    assert!(app.trial_answered(true), "k");
    assert_eq!(answer(&mut lp, &mut app), Some(TrialAnswer::Kept));
    root.order(&Order::Keep, None).unwrap();
    turns(&mut lp, &mut app, Instant::now());
    assert!(!app.trial_runs(), "kept");
    assert_eq!(runs(&app), saved);
    assert_eq!(yields_logged(&app), 1, "one line says the route went");
}

// A preview names the session that asked for it, by its display group
// and its console. A preview that names none, or a session vtium does not
// run, gets `error no-session`, and nothing is tried.
#[test]
fn a_preview_for_a_session_vtium_does_not_run_gets_no_session() {
    let dir = Scratch::new("conf-trial-preview-session");
    let (mut lp, mut app, path) = served(&dir, true);
    let id = app.heads[super::reload_tests::at(&app, "a")].console.id;
    for line in [
        "preview".to_owned(),
        format!("preview a {}", id.wrapping_add(7)),
        format!("preview c {id}"),
    ] {
        let conn = ask(&path, &line);
        assert_eq!(
            heard(&mut lp, &mut app, &conn, Instant::now()),
            "error no-session",
            "{line}"
        );
        assert!(!app.trial_runs(), "{line}");
    }
}

// A preview of a candidate that closes the open policy gets `error
// closes-policy` before anything applies, wherever a supervisor would
// start vtium again: a kept closed policy would refuse every reload until
// a restart.
#[test]
fn a_preview_that_closes_the_policy_gets_closes_policy() {
    let dir = Scratch::new("conf-trial-preview-closes");
    let (mut lp, mut app, path) = served_with(&dir, &running(), &closed());
    app.set_supervisor(Supervisor::Init);
    let conn = ask(&path, &preview_for(&app, "a"));
    assert_eq!(
        heard(&mut lp, &mut app, &conn, Instant::now()),
        "error closes-policy"
    );
    assert!(!app.trial_runs());
    assert_eq!(app.outcome.policy, vtium_settings::Policy::Open);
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

/// A press of the key whose keysym is `sym`, with `mods` held, as a
/// keyboard sends it.
pub(super) fn press(sym: u32, mods: Mods) -> InputEvent {
    InputEvent::Key(KeyEvent {
        keycode: 30,
        ascii: 0,
        unshifted: 0,
        shifted: 0,
        base: None,
        mods,
        keysyms: vec![sym],
        codepoints: vec![char::from_u32(sym).filter(|_| sym < 0x100)],
        repeat: false,
    })
}

/// The keyboard every test below types on, which roams under the open
/// policy, so its keys reach the active head.
pub(super) fn keyboard(app: &mut App) -> &'static Path {
    let node = Path::new("/dev/input/event7");
    let identity = vtium_settings::Identity::input().with_class(vtium_settings::Class::Keyboard);
    app.add_input(node, identity);
    node
}

/// The keys every console's program has been sent, and whether the line
/// discipline of a console's pty echoed `ch` onto its screen after a few
/// turns: a byte that reached a pty comes back as its echo.
fn reached(lp: &mut Loop<App>, app: &mut App, ch: char, now: Instant) -> (u64, bool) {
    turns(lp, app, now);
    let keys = app
        .heads
        .iter()
        .flat_map(crate::head::Head::consoles)
        .map(|c| c.session.keys())
        .sum();
    let echoed = (0..app.heads.len()).any(|h| {
        super::reload_tests::kept_of(app, h)
            .1
            .iter()
            .any(|line| line.contains(ch))
    });
    (keys, echoed)
}

/// A trial over the socket whose notice the seat's displays have drawn:
/// its connection, which heard the first `ok`, at `start`.
fn counting(lp: &mut Loop<App>, app: &mut App, path: &Path, start: Instant) -> OwnedFd {
    let trial = ask(path, "trial");
    assert_eq!(heard(lp, app, &trial, start), "ok");
    assert!(app.trial_counts(), "the count runs");
    trial
}

// During a trial's countdown, `k` on a keyboard keeps the trial: vtium
// answers `kept` on the trial's connection, and the key reaches no
// session, so no byte goes to a pty. Once kept, the keys reach the
// sessions again.
#[test]
fn k_on_a_keyboard_answers_kept_and_reaches_no_session() {
    let dir = Scratch::new("conf-trial-k");
    let (mut lp, mut app, path) = served(&dir, true);
    let node = keyboard(&mut app);
    let start = Instant::now();
    let (before, _) = reached(&mut lp, &mut app, 'k', start);
    let trial = counting(&mut lp, &mut app, &path, start);
    app.device_input(node, press(0x6b, Mods::empty()), start);
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "kept");
    assert_eq!(
        reached(&mut lp, &mut app, 'k', start),
        (before, false),
        "k reached no session"
    );
    assert!(app.trial_runs(), "the candidate runs until installed");
    app.device_input(node, press(0x71, Mods::empty()), start);
    assert_eq!(
        reached(&mut lp, &mut app, 'q', start),
        (before + 1, true),
        "after k, a key reaches the session"
    );
}

// During a trial's countdown, any other key than `k` goes back: vtium
// answers `error reverted` on the trial's connection, the color scheme
// that ran before the trial draws again, and the key reaches no session.
#[test]
fn another_key_answers_reverted_and_restores_the_palette() {
    let dir = Scratch::new("conf-trial-x");
    let (mut lp, mut app, path) = served(&dir, true);
    let node = keyboard(&mut app);
    let start = Instant::now();
    let (before, _) = reached(&mut lp, &mut app, 'x', start);
    let trial = counting(&mut lp, &mut app, &path, start);
    assert_eq!(drawn(&app), Palette::named("nord").unwrap().color(1));
    app.device_input(node, press(0x78, Mods::empty()), start);
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "error reverted");
    assert!(!app.trial_runs());
    assert_eq!(drawn(&app), Palette::named("legacy").unwrap().color(1));
    assert_eq!(app.config.text(&keys::PALETTE), Some("legacy"));
    assert_eq!(
        reached(&mut lp, &mut app, 'x', start),
        (before, false),
        "x reached no session"
    );
}

// Shift pressed alone answers nothing, and the trial goes on, so Shift+k,
// which reads as `K` in the candidate's layout, keeps the trial.
#[test]
fn shift_alone_answers_nothing_and_shift_k_keeps_the_trial() {
    const SHIFT_L: u32 = 0xffe1;
    let dir = Scratch::new("conf-trial-shift");
    let (mut lp, mut app, path) = served(&dir, true);
    let node = keyboard(&mut app);
    let start = Instant::now();
    let trial = counting(&mut lp, &mut app, &path, start);
    app.device_input(node, press(SHIFT_L, Mods::SHIFT), start);
    turns(&mut lp, &mut app, start);
    let mut bytes = [0_u8; 64];
    assert!(
        rustix::net::recv(&trial, &mut bytes, RecvFlags::DONTWAIT).is_err(),
        "Shift alone sent no answer"
    );
    assert!(app.trial_counts(), "the count goes on");
    app.device_input(node, press(0x4b, Mods::SHIFT), start);
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "kept");
}

// The countdown's notice shows on every lit display while the count
// runs, the first `ok` waits until the displays draw it, and the notice
// goes once `k` keeps the trial.
#[test]
fn the_notice_shows_on_every_display_until_k() {
    let dir = Scratch::new("conf-trial-notice");
    let (mut lp, mut app, path) = served(&dir, true);
    let start = Instant::now();
    let trial = counting(&mut lp, &mut app, &path, start);
    let lit: Vec<_> = app.heads.iter().filter(|h| !h.views.is_empty()).collect();
    assert!(!lit.is_empty());
    let shown = crate::notice::words::trial(10);
    for head in &lit {
        assert_eq!(head.notice(), Some(shown.as_str()), "{}", head.name());
    }
    turns(&mut lp, &mut app, start + Duration::from_millis(1500));
    let later = crate::notice::words::trial(9);
    assert!(
        app.heads
            .iter()
            .filter(|h| !h.views.is_empty())
            .all(|h| h.notice() == Some(later.as_str())),
        "the count goes down"
    );
    assert!(app.trial_answered(true));
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "kept");
    assert!(app.heads.iter().all(|h| h.notice().is_none()), "k ends it");
}

// The first `ok` waits for vtium's VT: while another VT is shown, the
// trial applies and draws nothing, so it answers nothing, and the count
// starts once the VT is shown again and the notice drawn. During the
// count, the VT's own key switches the VT and answers nothing, and so
// does a key pressed while another VT is shown.
#[test]
fn the_first_ok_waits_until_the_vt_is_shown() {
    let dir = Scratch::new("conf-trial-vt");
    let (mut lp, mut app, path) = served(&dir, true);
    let start = Instant::now();
    // the fake VT's own switch key, Ctrl+Super+F12, gives the VT up
    const F12: u32 = 0xffc9;
    app.input_event(press(F12, Mods::CTRL.union(Mods::LOGO)), start);
    turns(&mut lp, &mut app, start);
    // past the bound by which the displays let go of the VT
    turns(&mut lp, &mut app, start + Duration::from_secs(10));
    assert!(!app.vt.is_active());
    let trial = ask(&path, "trial");
    turns(&mut lp, &mut app, start);
    assert!(app.trial_runs(), "the candidate applies");
    assert!(!app.trial_counts(), "the count waits");
    let mut bytes = [0_u8; 64];
    assert!(
        rustix::net::recv(&trial, &mut bytes, RecvFlags::DONTWAIT).is_err(),
        "no answer yet"
    );
    let back = start + Duration::from_secs(60);
    super::tests::shown_at(&mut app, back);
    assert_eq!(heard(&mut lp, &mut app, &trial, back), "ok");
    // during the count the VT's own key switches the VT as always and
    // answers nothing, and a key while another VT is shown answers nothing
    app.input_event(press(F12, Mods::CTRL.union(Mods::LOGO)), back);
    turns(&mut lp, &mut app, back + Duration::from_secs(5));
    assert!(!app.vt.is_active(), "the VT key switched");
    app.input_event(press(0x78, Mods::empty()), back + Duration::from_secs(5));
    turns(&mut lp, &mut app, back + Duration::from_secs(5));
    assert!(
        rustix::net::recv(&trial, &mut bytes, RecvFlags::DONTWAIT).is_err(),
        "neither key answered"
    );
    assert!(app.trial_runs());
    super::tests::shown_at(&mut app, back + Duration::from_secs(6));
    turns(&mut lp, &mut app, back + Duration::from_millis(9900));
    assert!(app.trial_runs(), "its count runs from the notice");
    assert_eq!(
        heard(&mut lp, &mut app, &trial, back + Duration::from_secs(10)),
        "error timed-out",
        "its count of 10 s from the notice"
    );
}

// The loop wakes by itself for the trial: on a seat where nothing else is
// due, no blink, a steady cursor, the built-in font and no blank, the loop
// wakes as the notice's seconds change, and at the end of the count, 10 s
// after the notice was drawn, when the trial goes back.
#[test]
fn the_loop_wakes_for_the_trials_bound() {
    const QUIET: &str =
        "no-blink\ndisplay-wait = forever\ndpms-timeout = 0\nfont-name = vtium-builtin\n";
    let dir = Scratch::new("conf-trial-wake");
    let (mut lp, mut app, path) = served_with(
        &dir,
        &format!("{QUIET}{}", running()),
        &format!("{QUIET}{}", candidate()),
    );
    for head in &mut app.heads {
        head.console
            .session
            .term_mut()
            .parse(b"\x1b[2 q", &mut |_| {});
    }
    // past the start's own timers, such as the notice that no keyboard
    // is connected
    let t = Instant::now() + Duration::from_secs(60);
    turns(&mut lp, &mut app, t);
    let quiet = app.next_wake(t);
    assert!(
        quiet.is_none_or(|w| w > Duration::from_secs(31)),
        "nothing else is due: {quiet:?}"
    );
    let _trial = counting(&mut lp, &mut app, &path, t);
    let late = t + Duration::from_millis(9700);
    turns(&mut lp, &mut app, late);
    assert!(app.trial_runs());
    assert_eq!(
        app.next_wake(late),
        Some(Duration::from_millis(300)),
        "the loop wakes at the end of the count"
    );
    turns(&mut lp, &mut app, t + Duration::from_secs(10));
    assert!(!app.trial_runs(), "the count ended the trial");
}

// A trial wakes every display and holds off the blank until it ends: a
// trial asked for while the displays are blanked wakes them and draws
// its notice, the blank's timeout passes with no blank, and a blank asked
// for from outside is dropped. Once the trial has ended, the blank comes
// again after its timeout.
#[test]
fn a_trial_wakes_the_displays_and_holds_off_the_blank() {
    // the displays blank after 5 s, and vtium waits for a display for
    // ever, since a blanked display presents nothing; the candidate
    // changes the color scheme alone, so every display stays where it is
    const BLANKS: &str = "dpms-timeout = 5\ndisplay-wait = forever\n";
    let dir = Scratch::new("conf-trial-blank");
    let (mut lp, mut app, path) = served_with(
        &dir,
        &format!("{BLANKS}{}", running()),
        &format!("{BLANKS}palette = nord\n{TWO}"),
    );
    let t = Instant::now() + Duration::from_secs(60);
    turns(&mut lp, &mut app, t);
    assert!(app.blank.blanked(), "the displays blanked");
    assert!(!app.awake);
    let trial = ask(&path, "trial");
    assert_eq!(
        heard(&mut lp, &mut app, &trial, t),
        "ok",
        "the notice drawn"
    );
    assert!(
        !app.blank.blanked() && app.awake,
        "the trial woke the displays"
    );
    turns(&mut lp, &mut app, t + Duration::from_secs(8));
    assert!(!app.blank.blanked(), "no blank after its timeout");
    let powered_down = |app: &mut App| {
        let video = app.videos.get_mut(Path::new("/dev/mem0")).unwrap();
        let still = video.as_any().downcast_mut::<super::tests::Still>();
        still.unwrap().powered_down
    };
    let before = powered_down(&mut app);
    app.order = Some(crate::blank::Order::Blank);
    turns(&mut lp, &mut app, t + Duration::from_millis(8500));
    assert!(!app.blank.blanked(), "no blank from outside");
    assert_eq!(powered_down(&mut app), before, "no display went off");
    rustix::net::shutdown(&trial, rustix::net::Shutdown::Write).unwrap();
    assert_eq!(
        heard(&mut lp, &mut app, &trial, t + Duration::from_secs(9)),
        ""
    );
    turns(&mut lp, &mut app, t + Duration::from_secs(15));
    assert!(app.blank.blanked(), "the blank after the trial");
}

/// A candidate that closes the policy: [`candidate`] under `policy =
/// closed`.
fn closed() -> String {
    candidate().replace("version = 1\n", "version = 1\npolicy = closed\n")
}

// A trial of a candidate that closes the open policy, asked for where
// vtium found no supervisor at its start, gets `error no-supervisor`
// before anything applies: the color scheme and the policy that ran stay,
// and no trial runs. Under init, the same trial applies. A preview of it
// gets `error closes-policy` (below).
#[test]
fn a_closed_candidate_under_open_with_no_supervisor_gets_no_supervisor() {
    let dir = Scratch::new("conf-trial-no-supervisor");
    let (mut lp, mut app, path) = served_with(&dir, &running(), &closed());
    let legacy = Palette::named("legacy").unwrap();
    {
        let request = "trial";
        let conn = ask(&path, request);
        assert_eq!(
            heard(&mut lp, &mut app, &conn, Instant::now()),
            "error no-supervisor",
            "{request}"
        );
        assert!(!app.trial_runs(), "{request}");
        assert_eq!(drawn(&app), legacy.color(1), "{request}");
        assert_eq!(app.outcome.policy, vtium_settings::Policy::Open);
        assert_eq!(app.exit, None);
    }
    app.set_supervisor(Supervisor::Init);
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, Instant::now()), "ok");
    assert_eq!(drawn(&app), Palette::named("nord").unwrap().color(1));
    assert_eq!(app.outcome.policy, vtium_settings::Policy::Closed);
}

// A trial of a candidate that closes the open policy, which nothing ends,
// goes back at the end of its count by a restart: the trial's connection
// hears `error timed-out`, and vtium exits with the status 100, for its supervisor to
// start it again. Until it has left, no reload or other trial begins. It
// leaves as at a stop: each session its keeper holds, here vtium's holder,
// runs on for the next vtium.
#[test]
fn a_closed_candidate_under_open_with_no_k_goes_back_by_exit_100() {
    use crate::survive::{Keeper, hold};
    let dir = Scratch::new("conf-trial-restart");
    let (mut lp, mut app, path) = served_with(&dir, &running(), &closed());
    app.set_supervisor(Supervisor::Systemd);
    let socket = hold::socket_path(&dir);
    let listener = rustix::net::socket_with(
        rustix::net::AddressFamily::UNIX,
        rustix::net::SocketType::SEQPACKET,
        rustix::net::SocketFlags::CLOEXEC,
        None,
    )
    .unwrap();
    rustix::net::bind(&listener, &SocketAddrUnix::new(&socket).unwrap()).unwrap();
    rustix::net::listen(&listener, 4).unwrap();
    let holder = std::thread::spawn(move || hold::serve(listener));
    app.set_survival(
        Keeper::Hold(hold::Client::connect(&socket).unwrap()),
        Vec::new(),
    );
    let start = Instant::now();
    turns(&mut lp, &mut app, start);
    let leaders: Vec<u32> = both(&mut app)
        .into_iter()
        .map(|(_, (pid, _))| pid.unwrap())
        .collect();
    let trial = ask(&path, "trial");
    assert_eq!(heard(&mut lp, &mut app, &trial, start), "ok");
    assert_eq!(app.outcome.policy, vtium_settings::Policy::Closed);
    assert_eq!(app.exit, None, "the trial runs");
    let limit = start + Duration::from_secs(10);
    assert_eq!(heard(&mut lp, &mut app, &trial, limit), "error timed-out");
    assert_eq!(app.exit, Some(Exit::Restart));
    assert_eq!(Exit::Restart.status(), 100);
    assert_eq!(
        app.go_back(),
        Some(Back::Restart),
        "only a restart goes back"
    );
    let reload = ask(&path, "reload");
    assert_eq!(
        heard(&mut lp, &mut app, &reload, limit),
        "error trial-running"
    );
    let left = limit + Duration::from_secs(1);
    turns(&mut lp, &mut app, left);
    assert_eq!(app.finished(), Some(Exit::Restart));
    app.release_sessions();
    drop(app);
    drop(lp);
    let alive = |raw: u32| {
        let pid = rustix::process::Pid::from_raw(raw.cast_signed()).unwrap();
        rustix::process::test_kill_process(pid).is_ok()
            && rustix::process::waitpid(Some(pid), rustix::process::WaitOptions::NOHANG)
                .unwrap()
                .is_none()
    };
    for &leader in &leaders {
        assert!(alive(leader), "session {leader} runs on after vtium's exit");
    }
    let next = hold::Client::connect(&socket).unwrap();
    let kept = crate::survive::Kept::new(next.take().unwrap());
    assert_eq!(
        (kept.consoles("a"), kept.consoles("b")),
        (vec![1], vec![1]),
        "the holder keeps each session for the next vtium"
    );
    for head in ["a", "b"] {
        next.forget(&crate::survive::Name::new(head, 1).encode())
            .unwrap();
    }
    drop(next);
    assert!(holder.join().unwrap().is_ok());
    for leader in leaders {
        let pid = rustix::process::Pid::from_raw(leader.cast_signed()).unwrap();
        let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
        let _ = rustix::process::waitpid(Some(pid), rustix::process::WaitOptions::empty());
    }
}
