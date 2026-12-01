//! SIGHUP reloads vtium's configuration in a process with no root
//! process: the seat booted with no hardware, as `main` runs it, takes
//! the signal through its loop, and the end of the next turn reloads
//! vtium.conf. Under the privilege split the drawing process takes the
//! signal and reloads nothing, since its root process orders the reload.
//! Each test raises the signal in its own thread, which the loop's
//! signalfd blocks and reads; no other process is signalled.
//!
//! References:
//! - ADR-1406 D1: SIGHUP reloads vtium, between two turns of the loop.
//! - ADR-1406 D8: the drawing process ignores SIGHUP.

use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use vtium::app::App;
use vtium::config::{self, keys};
use vtium_platform::event_loop::Loop;
use vtium_platform::vt::FakeVt;

#[path = "common/scratch.rs"]
mod scratch;
use scratch::Scratch;

#[expect(clippy::disallowed_methods, reason = "the seat runs in real time")]
fn now() -> Instant {
    Instant::now()
}

/// Writes `text` as `dir`'s vtium.conf, which the ownership check trusts.
fn conf(dir: &Path, text: &str) {
    let path = dir.join("vtium.conf");
    std::fs::write(&path, text).expect("vtium.conf");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).expect("its mode");
}

/// The seat reading `dir`'s vtium.conf, holding `palette = legacy`, with
/// the start's reader, its loop taking SIGHUP as `main`'s does in a
/// process whose root process owns the reload, with `split`, or in one
/// process.
fn seat(dir: &Path, split: bool) -> (Loop<App>, App) {
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).expect("0755");
    conf(dir, "palette = legacy\n");
    let configdir = format!("--configdir={}", dir.display());
    let args: Vec<OsString> = [configdir.as_str(), "--login", "--", "/bin/true"]
        .iter()
        .map(OsString::from)
        .collect();
    let loaded = config::load(&args, &mut config::read_file);
    assert_eq!(loaded.reports, [], "the seat's configuration");
    let mut lp: Loop<App> = Loop::new().expect("a loop");
    vtium::app::reload::listen(&mut lp, split).expect("SIGHUP taken");
    let mut app = App::new(
        loaded.config,
        Box::new(FakeVt::new()),
        lp.handle(),
        Rc::new(now),
        Vec::new(),
    );
    app.set_heads(vtium::head::rules(&loaded.path, &loaded.file));
    app.set_config_reader(Box::new(move || {
        config::load(&args, &mut config::read_file)
    }));
    (lp, app)
}

/// Raises SIGHUP in this thread, where the loop's signalfd reads it, and
/// turns the loop once, as `main` does.
fn hang_up(lp: &mut Loop<App>, app: &mut App) {
    #[expect(unsafe_code, reason = "libc's pthread_kill takes a raw thread handle")]
    // SAFETY: pthread_self is this live thread; pthread_kill touches no
    // memory and returns an error number.
    let raised = unsafe { libc::pthread_kill(libc::pthread_self(), libc::SIGHUP) };
    assert_eq!(raised, 0, "SIGHUP raised");
    lp.dispatch(Some(Duration::from_secs(5)), app)
        .expect("dispatch");
    app.turn(now());
}

#[test]
fn sighup_reloads_vtium_conf_in_one_process() {
    let dir = Scratch::new("reload-sighup-one");
    let (mut lp, mut app) = seat(&dir, false);
    conf(&dir, "palette = nord\n");
    hang_up(&mut lp, &mut app);
    assert_eq!(app.config().text(&keys::PALETTE), Some("nord"), "reloaded");
}

#[test]
fn the_drawing_process_takes_sighup_and_reloads_nothing() {
    let dir = Scratch::new("reload-sighup-split");
    let (mut lp, mut app) = seat(&dir, true);
    conf(&dir, "palette = nord\n");
    hang_up(&mut lp, &mut app);
    assert_eq!(
        app.config().text(&keys::PALETTE),
        Some("legacy"),
        "not reloaded"
    );
}
