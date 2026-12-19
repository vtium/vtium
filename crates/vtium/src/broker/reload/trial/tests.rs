//! The root process's trials against a real control socket, a stand-in
//! drawing process at the other end of a real socket, a vtium.conf and a
//! candidate in a scratch folder, and real sessions on ptys. The scratch
//! folder stands in for the VT's run directory, which the test's user
//! owns in root's place, and the test's user counts as root on the
//! control socket. vtium.conf and the candidate are read without the
//! ownership check, as the reload's tests read them.

use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use vtium::control::Who;
use vtium::survive::supervisor::Supervisor;
use vtium_platform::event_loop::Loop;

use super::super::super::outbox::Outbox;
use super::super::super::protocol::{
    Candidate, Display, Got, KeySet, Link, NotTried, Order, Request, TrialAnswer, TrialKind,
};
use super::super::super::sessions::tests::{GRID, console, read_until};
use super::super::super::watch::Seen;
use super::super::super::{Jobs, Serve};
use super::super::tests::{
    Scratch, VT, answer_on, ask, ask_for, heads, reloads, say, started, turn,
};

/// The next order the drawing process's end has, with the bytes of the
/// sealed file that came with it; `None` when no order waits.
fn next(drawer: &Link) -> Option<(Order, Option<Vec<u8>>)> {
    match drawer.next_order().unwrap() {
        Got::Message(Ok((order, file))) => {
            let bytes = match (&order, file) {
                (Order::Reload(conf), Some(file)) => Some(conf.read(&file).unwrap()),
                (Order::Trial(c), Some(file)) => Some(c.conf.read(&file).unwrap()),
                (_, None) => None,
                (order, Some(_)) => panic!("{order:?} came with a file"),
            };
            Some((order, bytes))
        }
        Got::Nothing => None,
        other => panic!("{other:?}"),
    }
}

/// The VT's run directory in `scratch`, made with no one but the test's
/// user able to write it.
fn run_dir(scratch: &Scratch) -> PathBuf {
    let run = scratch.run().join(format!("tty{VT}"));
    std::fs::create_dir_all(&run).unwrap();
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o755)).unwrap();
    run
}

/// Stages `text` as the candidate's vtium.conf in the VT's run directory
/// in `scratch`, and returns the trial's folder.
fn stage(scratch: &Scratch, text: &str) -> PathBuf {
    let trial = run_dir(scratch).join("trial");
    std::fs::create_dir_all(&trial).unwrap();
    std::fs::set_permissions(&trial, std::fs::Permissions::from_mode(0o755)).unwrap();
    let conf = trial.join("vtium.conf");
    std::fs::write(&conf, text).unwrap();
    std::fs::set_permissions(&conf, std::fs::Permissions::from_mode(0o644)).unwrap();
    trial
}

/// The root process's reloads in `jobs` listen on a control socket in
/// `scratch` through `lp`, taking every request from the test's user, who
/// counts as root, and finding the candidates in the VT's run directory
/// in `scratch`, which the test's user owns. The root process runs under
/// systemd, as the unit runs it.
fn listen(jobs: &mut Jobs, scratch: &Scratch, lp: &Loop<Seen>) -> PathBuf {
    let path = scratch.0.join("control");
    let me = rustix::process::geteuid().as_raw();
    let who = Who::with(me.wrapping_add(1), Path::new("/proc")).root_is(me);
    let reloads = reloads(jobs);
    reloads.listen_control(vtium::control::bind_at(&path).unwrap(), who, lp);
    reloads.stage_trials_in(run_dir(scratch), me);
    reloads.watched_by(Supervisor::Systemd);
    path
}

/// The answer on `conn`, as [`answer_on`] gives it, after the root
/// process's loop has taken what came on the control socket; empty once
/// the root process has closed the connection.
fn heard(
    jobs: &mut Jobs,
    lp: &mut Loop<Seen>,
    out: &mut Outbox<'_>,
    conn: &OwnedFd,
) -> Option<String> {
    turn(jobs, lp, out);
    answer_on(conn)
}

/// A child forked by another test can hold the peer's descriptor
/// until exec. Check that the broker closes without another reply.
fn assert_closed(conn: &OwnedFd) {
    Link::passed(conn.try_clone().unwrap())
        .unwrap()
        .wait_for_close();
    assert_eq!(answer_on(conn).as_deref(), Some(""));
}

/// The stand-in drawing process tells the root process `answer` about
/// trial `trial`.
fn tell(jobs: &mut Jobs, out: &mut Outbox<'_>, trial: u32, answer: TrialAnswer) {
    jobs.serve(Request::TrialAnswer { trial, answer }, out)
        .unwrap();
}

/// The drawing process's answer that its notice is drawn, with the keys
/// `next_session` waiting for the next session.
fn shown(next_session: KeySet) -> TrialAnswer {
    TrialAnswer::Ok {
        next_session,
        restart: KeySet::default(),
        sessions_end: 0,
    }
}

/// The number of key `name` in vtium's key table.
fn key(name: &str) -> u16 {
    let n = vtium::config::KEYS
        .iter()
        .position(|k| k.name == name)
        .unwrap();
    u16::try_from(n).unwrap()
}

// A look trial that begins in the drawer excludes a reload or a control
// socket trial before the broker changes the policy or the session keys.
// A reload already sent to the drawer excludes the look trial too.
//
// References:
// - ADR-1406 D2, D7, D8: a reload during a trial changes nothing, and the root process owns the reload.
#[test]
fn a_look_trial_and_a_reload_exclude_each_other() {
    let scratch = Scratch::new("look-trial");
    let (mut jobs, broker, drawer) =
        started(&scratch, &heads("open"), "echo FIRST-LOGIN; sleep 1000");
    let mut lp: Loop<Seen> = Loop::new().unwrap();
    let mut out = Outbox::new(&broker);
    let path = listen(&mut jobs, &scratch, &lp);
    let closed = heads("closed");
    scratch.conf(&closed);
    stage(&scratch, &closed);
    jobs.serve(Request::LookTrial { trial: 1 }, &mut out)
        .unwrap();
    assert_eq!(
        next(&drawer),
        Some((
            Order::LookTrial {
                trial: 1,
                allowed: true
            },
            None
        ))
    );
    jobs.serve(Request::LookTrialEnd { trial: 2 }, &mut out)
        .unwrap();
    for request in ["reload", "trial", "preview left 1"] {
        let conn = ask_for(&path, request);
        assert_eq!(
            heard(&mut jobs, &mut lp, &mut out, &conn).as_deref(),
            Some("error trial-running"),
            "{request}"
        );
    }
    reloads(&mut jobs).ask();
    turn(&mut jobs, &mut lp, &mut out);
    assert_eq!(next(&drawer), None);
    assert!(!scratch.marker().exists());
    let session = jobs
        .processes
        .sessions
        .open(&console("left", 1), &GRID, Display::Kms, true)
        .unwrap();
    assert!(read_until(&session, "LOGIN").contains("FIRST-LOGIN"));

    jobs.serve(Request::LookTrialEnd { trial: 1 }, &mut out)
        .unwrap();
    let _conn = ask(&path);
    turn(&mut jobs, &mut lp, &mut out);
    assert!(
        matches!(next(&drawer), Some((Order::Reload(_), Some(bytes))) if bytes == closed.as_bytes())
    );
    assert!(scratch.marker().is_file());
    jobs.serve(Request::LookTrial { trial: 3 }, &mut out)
        .unwrap();
    assert_eq!(
        next(&drawer),
        Some((
            Order::LookTrial {
                trial: 3,
                allowed: false
            },
            None
        ))
    );
}

// A grant that never reaches the drawer leaves the broker free to reload.
#[test]
fn a_look_trial_that_cannot_be_sent_releases_the_broker() {
    let scratch = Scratch::new("look-trial-failed");
    let (mut jobs, broker, drawer) = started(&scratch, "", "sleep 1000");
    let mut out = Outbox::new(&broker);
    rustix::net::shutdown(&drawer, rustix::net::Shutdown::Both).unwrap();
    assert!(
        jobs.serve(Request::LookTrial { trial: 1 }, &mut out)
            .is_err()
    );
    assert!(!reloads(&mut jobs).trial_runs());
}

// `trial` on the control socket makes the root process read the candidate
// staged in the VT's run directory and order the drawing process to try
// it, with the candidate's bytes in the order's sealed file. The trial's
// connection hears nothing until the drawing process says its notice is
// drawn, then `ok` with the keys that wait, and `installed` before `k`
// confirms nothing. The connection hears `kept` once the drawing process
// says `k` kept the candidate. `installed` on the connection then
// orders the drawing process to keep the candidate and closes the
// connection. An answer about another trial reaches no connection.
#[test]
fn a_trial_orders_the_candidates_bytes_and_the_drawers_kept_reaches_the_socket() {
    let scratch = Scratch::new("trial-kept");
    let (mut jobs, broker, drawer) = started(&scratch, "palette = legacy\n", "sleep 1000");
    let mut lp: Loop<Seen> = Loop::new().unwrap();
    let mut out = Outbox::new(&broker);
    let path = listen(&mut jobs, &scratch, &lp);
    let candidate = "palette = nord\nterm = vtium\n";
    stage(&scratch, candidate);
    let conn = ask_for(&path, "trial");
    assert_eq!(heard(&mut jobs, &mut lp, &mut out, &conn), None);
    let Some((Order::Trial(c), Some(bytes))) = next(&drawer) else {
        panic!("no trial order");
    };
    assert_eq!(bytes, candidate.as_bytes(), "the candidate's bytes");
    assert_eq!((c.kind, c.batch), (TrialKind::Trial, false));
    assert_ne!(c.trial, 0);
    tell(
        &mut jobs,
        &mut out,
        c.trial.wrapping_add(1),
        TrialAnswer::Reverted,
    );
    assert_eq!(answer_on(&conn), None, "another trial's answer");
    assert!(reloads(&mut jobs).trial_runs(), "another trial's answer");
    let mut waits = KeySet::default();
    waits.insert(key("term"));
    tell(&mut jobs, &mut out, c.trial, shown(waits));
    assert_eq!(answer_on(&conn).as_deref(), Some("ok next-session=term"));
    // `installed` before `k` confirms nothing
    say(&conn, "installed");
    assert_eq!(
        heard(&mut jobs, &mut lp, &mut out, &conn).as_deref(),
        Some("error unknown-request")
    );
    tell(&mut jobs, &mut out, c.trial, TrialAnswer::Kept);
    assert_eq!(answer_on(&conn).as_deref(), Some("kept"));
    say(&conn, "installed");
    turn(&mut jobs, &mut lp, &mut out);
    assert!(matches!(next(&drawer), Some((Order::Keep, None))));
    assert_closed(&conn);
    assert!(!reloads(&mut jobs).trial_runs());
}

// The drawing process went back at its 30 s limit after `k`, while
// vtium-config wrote the candidate to the installed folder and sent
// `installed`, which reached the root process first, so the root process
// kept the candidate. The drawing process's `error reverted` for that
// trial then comes too late to end it. The installed folder holds the
// candidate now, so the root process reloads, and the order brings the
// drawing process back onto what the installed folder holds. An answer
// about another trial that ended starts nothing.
//
// References:
// - ADR-1401 D12, "After `k`, the candidate runs until `/etc/vtium` holds it": vtium never runs a configuration that `/etc/vtium` does not hold.
#[test]
fn a_revert_after_the_kept_trial_ended_reloads_what_the_installed_folder_holds() {
    let scratch = Scratch::new("trial-kept-late-revert");
    let (mut jobs, broker, drawer) = started(&scratch, "palette = legacy\n", "sleep 1000");
    let mut lp: Loop<Seen> = Loop::new().unwrap();
    let mut out = Outbox::new(&broker);
    let path = listen(&mut jobs, &scratch, &lp);
    let candidate = "palette = nord\n";
    stage(&scratch, candidate);
    let conn = ask_for(&path, "trial");
    turn(&mut jobs, &mut lp, &mut out);
    let Some((Order::Trial(c), Some(_))) = next(&drawer) else {
        panic!("no trial order");
    };
    tell(&mut jobs, &mut out, c.trial, shown(KeySet::default()));
    assert_eq!(answer_on(&conn).as_deref(), Some("ok"));
    tell(&mut jobs, &mut out, c.trial, TrialAnswer::Kept);
    assert_eq!(answer_on(&conn).as_deref(), Some("kept"));
    scratch.conf(candidate);
    say(&conn, "installed");
    turn(&mut jobs, &mut lp, &mut out);
    assert!(matches!(next(&drawer), Some((Order::Keep, None))));
    assert_closed(&conn);
    // the drawing process's own end of an older trial starts nothing
    tell(
        &mut jobs,
        &mut out,
        c.trial.wrapping_sub(1),
        TrialAnswer::Reverted,
    );
    turn(&mut jobs, &mut lp, &mut out);
    assert!(next(&drawer).is_none(), "an older trial's answer");
    tell(&mut jobs, &mut out, c.trial, TrialAnswer::Reverted);
    turn(&mut jobs, &mut lp, &mut out);
    let Some((Order::Reload(_), Some(bytes))) = next(&drawer) else {
        panic!("no reload after the drawing process went back");
    };
    assert_eq!(bytes, candidate.as_bytes(), "the installed folder's bytes");
    // a second answer for the same trial starts no second reload
    tell(&mut jobs, &mut out, c.trial, TrialAnswer::Reverted);
    turn(&mut jobs, &mut lp, &mut out);
    assert!(next(&drawer).is_none(), "a second reload");
}

// A trial's connection that closes before `installed` makes the root
// process order the drawing process to go back, and the root process
// puts back what it runs itself: the candidate's closed policy wrote the
// marker, which goes again, and the next session runs the login command
// that ran before the trial, not the candidate's.
#[test]
fn a_closed_connection_sends_the_go_back_order_and_puts_the_root_processs_own_state_back() {
    let scratch = Scratch::new("trial-closed");
    let (mut jobs, broker, drawer) = started(&scratch, "", "echo FIRST-LOGIN; sleep 1000");
    let mut lp: Loop<Seen> = Loop::new().unwrap();
    let mut out = Outbox::new(&broker);
    let path = listen(&mut jobs, &scratch, &lp);
    let script = scratch.0.join("new-login");
    vtium_testscript::executable(&script, "#!/bin/sh\necho NEW-LOGIN\nexec sleep 1000\n");
    stage(
        &scratch,
        &format!("login = {}\n{}", script.display(), heads("closed")),
    );
    let conn = ask_for(&path, "trial");
    turn(&mut jobs, &mut lp, &mut out);
    let Some((Order::Trial(c), Some(_))) = next(&drawer) else {
        panic!("no trial order");
    };
    assert!(scratch.marker().is_file(), "the candidate's closed policy");
    let open = |jobs: &mut Jobs, id| {
        jobs.processes
            .sessions
            .open(&console("left", id), &GRID, Display::Kms, true)
            .unwrap()
    };
    let during = open(&mut jobs, 1);
    assert!(read_until(&during, "LOGIN").contains("NEW-LOGIN"));
    tell(&mut jobs, &mut out, c.trial, shown(KeySet::default()));
    assert_eq!(answer_on(&conn).as_deref(), Some("ok"));
    // a shutdown ends the connection at once, where a copy of the
    // descriptor that a test's child inherited would keep a drop open
    rustix::net::shutdown(&conn, rustix::net::Shutdown::Write).unwrap();
    turn(&mut jobs, &mut lp, &mut out);
    assert!(matches!(next(&drawer), Some((Order::GoBack, None))));
    assert!(reloads(&mut jobs).restarts(), "the closed policy went back");
    assert!(!scratch.marker().exists(), "the marker went back");
    let after = open(&mut jobs, 2);
    assert!(read_until(&after, "LOGIN").contains("FIRST-LOGIN"));
    // an answer the drawing process sent before it went back changes
    // nothing
    tell(&mut jobs, &mut out, c.trial, TrialAnswer::Kept);
    turn(&mut jobs, &mut lp, &mut out);
    assert_eq!(next(&drawer).map(|(o, _)| o), None);
    for id in [1, 2] {
        jobs.processes.sessions.close(&console("left", id));
    }
}

// The image budget the root process holds each image helper to follows
// the trial: the candidate's `image-storage-limit = 0` runs no image
// helper while the trial runs, and the budget that ran before comes back
// when the trial goes back. A kept candidate keeps its budget.
#[cfg(feature = "images")]
#[test]
fn the_image_budget_follows_a_trial_its_going_back_and_its_keep() {
    use super::super::super::helpers::Helpers;
    use super::super::super::helpers::tests::sleeping_images;
    use super::super::super::protocol::{Errno, Helper};
    use super::super::super::sessions::tests::watching;
    let scratch = Scratch::new("trial-image-budget");
    let (mut jobs, broker, drawer) = started(&scratch, "image-storage-limit = 64M\n", "sleep 1000");
    let (_watched, wake) = watching();
    jobs.processes.helpers = Helpers::new(None, Some(sleeping_images(64 << 20)), wake);
    let mut lp: Loop<Seen> = Loop::new().unwrap();
    let mut out = Outbox::new(&broker);
    let path = listen(&mut jobs, &scratch, &lp);
    let _master = jobs
        .processes
        .sessions
        .open(&console("left", 1), &GRID, Display::Kms, true)
        .unwrap();
    let mut helper = 0;
    // whether an image helper starts for the console now, which it stops
    let starts = |jobs: &mut Jobs, out: &mut Outbox<'_>, helper: &mut u32| {
        *helper += 1;
        let start = Request::StartHelper {
            helper: *helper,
            kind: Helper::Image {
                console: console("left", 1),
                max_bytes: 1 << 20,
                largest_file: 1 << 20,
                file: false,
            },
        };
        jobs.serve(start, out).unwrap();
        // the exit of a helper stopped before may come first
        let started = loop {
            match drawer.next_order().unwrap() {
                Got::Message(Ok((Order::HelperExit { .. }, _))) => {}
                Got::Message(Ok((Order::Helper { started, .. }, _))) => break started,
                _ => panic!("no answer to the helper's start"),
            }
        };
        if started.is_ok() {
            jobs.serve(Request::StopHelper { helper: *helper }, out)
                .unwrap();
        }
        started
    };
    // the next order but the exits of the helpers it stopped
    let ordered = || {
        std::iter::from_fn(|| next(&drawer)).find(|(o, _)| !matches!(o, Order::HelperExit { .. }))
    };
    let none = Err(Errno(u16::try_from(libc::ENOEXEC).unwrap()));
    assert_eq!(starts(&mut jobs, &mut out, &mut helper), Ok(()));
    stage(&scratch, "image-storage-limit = 0\n");
    let conn = ask_for(&path, "trial");
    turn(&mut jobs, &mut lp, &mut out);
    assert!(matches!(ordered(), Some((Order::Trial(_), Some(_)))));
    assert_eq!(
        starts(&mut jobs, &mut out, &mut helper),
        none,
        "the candidate's"
    );
    // a shutdown ends the connection at once, where a copy of the
    // descriptor that a test's child inherited would keep a drop open
    rustix::net::shutdown(&conn, rustix::net::Shutdown::Write).unwrap();
    turn(&mut jobs, &mut lp, &mut out);
    assert!(matches!(ordered(), Some((Order::GoBack, None))));
    assert_eq!(
        starts(&mut jobs, &mut out, &mut helper),
        Ok(()),
        "gone back"
    );
    // kept
    let conn = ask_for(&path, "trial");
    turn(&mut jobs, &mut lp, &mut out);
    let Some((Order::Trial(c), Some(_))) = ordered() else {
        panic!("no trial order");
    };
    tell(&mut jobs, &mut out, c.trial, shown(KeySet::default()));
    tell(&mut jobs, &mut out, c.trial, TrialAnswer::Kept);
    say(&conn, "installed");
    turn(&mut jobs, &mut lp, &mut out);
    assert!(matches!(ordered(), Some((Order::Keep, None))));
    assert_eq!(starts(&mut jobs, &mut out, &mut helper), none, "kept");
    jobs.processes.sessions.close(&console("left", 1));
}

// While a trial runs, a request to reload gets `error trial-running` and
// the root process orders no reload, nor does SIGHUP, and a second trial
// gets `error trial-running` too. `revert` is no request, so it gets
// `error unknown-request`, and the trial goes on. The trial's connection
// that closes orders the drawing process to go back. A reload after the
// trial reads the installed file again.
#[test]
fn a_reload_during_a_trial_gets_trial_running_and_a_close_goes_back() {
    let scratch = Scratch::new("trial-reload");
    let (mut jobs, broker, drawer) = started(&scratch, "", "sleep 1000");
    let mut lp: Loop<Seen> = Loop::new().unwrap();
    let mut out = Outbox::new(&broker);
    let path = listen(&mut jobs, &scratch, &lp);
    stage(&scratch, "palette = nord\n");
    let revert = ask_for(&path, "revert");
    assert_eq!(
        heard(&mut jobs, &mut lp, &mut out, &revert).as_deref(),
        Some("error unknown-request")
    );
    let trial = ask_for(&path, "trial");
    turn(&mut jobs, &mut lp, &mut out);
    assert!(matches!(next(&drawer), Some((Order::Trial(_), _))));
    let reload = ask(&path);
    assert_eq!(
        heard(&mut jobs, &mut lp, &mut out, &reload).as_deref(),
        Some("error trial-running")
    );
    reloads(&mut jobs).ask();
    turn(&mut jobs, &mut lp, &mut out);
    let second = ask_for(&path, "trial");
    assert_eq!(
        heard(&mut jobs, &mut lp, &mut out, &second).as_deref(),
        Some("error trial-running")
    );
    assert_eq!(next(&drawer).map(|(o, _)| o), None, "no reload, no trial");
    let revert = ask_for(&path, "revert");
    assert_eq!(
        heard(&mut jobs, &mut lp, &mut out, &revert).as_deref(),
        Some("error unknown-request")
    );
    assert!(reloads(&mut jobs).trial_runs(), "the trial goes on");
    rustix::net::shutdown(&trial, rustix::net::Shutdown::Write).unwrap();
    turn(&mut jobs, &mut lp, &mut out);
    assert!(matches!(next(&drawer), Some((Order::GoBack, None))));
    scratch.conf("term = vtium\n");
    let reload = ask(&path);
    turn(&mut jobs, &mut lp, &mut out);
    assert_eq!(
        next(&drawer).and_then(|(_, bytes)| bytes).as_deref(),
        Some(b"term = vtium\n".as_slice()),
        "the reload after the trial"
    );
    assert_eq!(answer_on(&reload), None);
}

// `revert` on a trial's or a preview's own connection is no request: it
// answers `error unknown-request`, and the trial goes on. The connection
// that closes then orders the drawing process to go back. A trial ends
// there; a preview ends at the drawing process's answer, since the
// drawing process alone decides whether `k` kept it first.
//
// References:
// - ADR-1401 D12, the control socket's table: the trial's connection, which goes back when it closes.
#[test]
fn revert_on_its_own_connection_is_no_request_and_a_close_goes_back() {
    for request in ["trial", "preview a 1"] {
        let preview = request != "trial";
        let scratch = Scratch::new(&format!("trial-own-revert-{preview}"));
        let (mut jobs, broker, drawer) = started(&scratch, "", "sleep 1000");
        let mut lp: Loop<Seen> = Loop::new().unwrap();
        let mut out = Outbox::new(&broker);
        let path = listen(&mut jobs, &scratch, &lp);
        stage(&scratch, "palette = nord\n");
        let conn = ask_for(&path, request);
        turn(&mut jobs, &mut lp, &mut out);
        assert!(matches!(next(&drawer), Some((Order::Trial(_), Some(_)))));
        say(&conn, "revert");
        assert_eq!(
            heard(&mut jobs, &mut lp, &mut out, &conn).as_deref(),
            Some("error unknown-request"),
            "{request}"
        );
        assert!(
            reloads(&mut jobs).trial_runs(),
            "{request}: the trial goes on"
        );
        rustix::net::shutdown(&conn, rustix::net::Shutdown::Write).unwrap();
        turn(&mut jobs, &mut lp, &mut out);
        assert!(
            matches!(next(&drawer), Some((Order::GoBack, None))),
            "{request}"
        );
        assert_eq!(reloads(&mut jobs).trial_runs(), preview, "{request}");
        if preview {
            let Some(trial) = reloads(&mut jobs).trials.running.as_ref().map(|r| r.trial) else {
                panic!("the preview runs");
            };
            tell(&mut jobs, &mut out, trial, TrialAnswer::Reverted);
            turn(&mut jobs, &mut lp, &mut out);
            assert_eq!(next(&drawer).map(|(o, _)| o), None, "one order");
            assert!(!reloads(&mut jobs).trial_runs(), "{request}");
        }
    }
}

// A preview names the session that asked for it: a preview that names
// none gets `error no-session` at once, and the root process orders
// nothing. A preview's `k`, which the drawing process answers `ok`, keeps
// the candidate in the drawing process for that session: the root
// process orders nothing, passes `ok` on, and puts its own state back,
// since every new session starts from the installed configuration.
#[test]
fn a_preview_names_its_session_and_the_drawers_ok_keeps_it() {
    let scratch = Scratch::new("trial-preview-kept");
    let (mut jobs, broker, drawer) = started(&scratch, "palette = legacy\n", "sleep 1000");
    let mut lp: Loop<Seen> = Loop::new().unwrap();
    let mut out = Outbox::new(&broker);
    let path = listen(&mut jobs, &scratch, &lp);
    stage(&scratch, "palette = nord\n");
    let conn = ask_for(&path, "preview");
    assert_eq!(
        heard(&mut jobs, &mut lp, &mut out, &conn).as_deref(),
        Some("error no-session")
    );
    assert_eq!(next(&drawer).map(|(o, _)| o), None);
    let conn = ask_for(&path, "preview left 1");
    turn(&mut jobs, &mut lp, &mut out);
    let Some((Order::Trial(c), _)) = next(&drawer) else {
        panic!("no preview order");
    };
    let session = c.session.as_ref().map(|s| (s.head.as_str(), s.console));
    assert_eq!((c.kind, session), (TrialKind::Preview, Some(("left", 1))));
    tell(&mut jobs, &mut out, c.trial, shown(KeySet::default()));
    assert_eq!(answer_on(&conn).as_deref(), Some("ok"));
    turn(&mut jobs, &mut lp, &mut out);
    assert_eq!(next(&drawer).map(|(o, _)| o), None, "an order");
    assert!(!reloads(&mut jobs).trial_runs());
}

// The drawing process ends a trial by itself: another key goes back and
// the trial's connection hears `error reverted`, a candidate it did not
// try gets the drawing process's code, `runs` among them. The root process
// orders no going back for any of them,
// since the drawing process went back already, and puts its own state
// back. The candidate closes the open policy, so a trial the drawing
// process tried goes back by a restart, and one it did not try changes
// nothing that needs one.
#[test]
fn the_drawers_own_ends_reach_the_socket_without_an_order() {
    let cases = [
        ("trial", TrialAnswer::Reverted, "error reverted", true),
        ("trial", TrialAnswer::TimedOut, "error timed-out", true),
        (
            "trial",
            TrialAnswer::NotTried(NotTried::NoSupervisor),
            "error no-supervisor",
            false,
        ),
        // a trial the drawing process could not relay
        (
            "trial",
            TrialAnswer::NotTried(NotTried::NoCandidate),
            "error no-candidate",
            false,
        ),
        // the drawing process runs every change of the candidate already
        (
            "trial",
            TrialAnswer::NotTried(NotTried::Runs),
            "runs",
            false,
        ),
    ];
    for (n, (request, answer, line, restarts)) in cases.into_iter().enumerate() {
        let scratch = Scratch::new(&format!("trial-drawer-ends-{n}"));
        let (mut jobs, broker, drawer) = started(&scratch, "", "sleep 1000");
        let mut lp: Loop<Seen> = Loop::new().unwrap();
        let mut out = Outbox::new(&broker);
        let path = listen(&mut jobs, &scratch, &lp);
        stage(&scratch, &heads("closed"));
        let conn = ask_for(&path, request);
        turn(&mut jobs, &mut lp, &mut out);
        let Some((Order::Trial(c), _)) = next(&drawer) else {
            panic!("{request}: no trial order");
        };
        assert!(scratch.marker().is_file(), "{request}: the marker");
        tell(&mut jobs, &mut out, c.trial, answer);
        assert_eq!(answer_on(&conn).as_deref(), Some(line), "{request}");
        turn(&mut jobs, &mut lp, &mut out);
        assert_eq!(next(&drawer).map(|(o, _)| o), None, "{request}: an order");
        assert!(!scratch.marker().exists(), "{request}: the marker stays");
        assert_eq!(reloads(&mut jobs).restarts(), restarts, "{request} {line}");
        assert_eq!(jobs.restarts(), restarts, "{request} {line}");
        assert_eq!(
            reloads(&mut jobs).trial_runs(),
            restarts,
            "{request} {line}"
        );
    }
}

// A trial of a candidate that closes the open policy, where the root
// process found no supervisor at its start, gets `error no-supervisor`
// before anything applies, and a preview of it `error closes-policy`,
// which it gets wherever a supervisor would start vtium again: the root
// process orders nothing, writes no marker, and the next session runs the
// login command that runs. An open candidate is still tried.
#[test]
fn with_no_supervisor_a_closed_candidate_under_open_is_refused_before_anything_applies() {
    let scratch = Scratch::new("trial-no-supervisor");
    let (mut jobs, broker, drawer) = started(&scratch, "", "echo FIRST-LOGIN; sleep 1000");
    let mut lp: Loop<Seen> = Loop::new().unwrap();
    let mut out = Outbox::new(&broker);
    let path = listen(&mut jobs, &scratch, &lp);
    reloads(&mut jobs).watched_by(Supervisor::Unwatched);
    let script = scratch.0.join("new-login");
    vtium_testscript::executable(&script, "#!/bin/sh\necho NEW-LOGIN\nexec sleep 1000\n");
    stage(
        &scratch,
        &format!("login = {}\n{}", script.display(), heads("closed")),
    );
    for (request, answer) in [
        ("trial", "error no-supervisor"),
        ("preview left 1", "error closes-policy"),
    ] {
        let conn = ask_for(&path, request);
        assert_eq!(
            heard(&mut jobs, &mut lp, &mut out, &conn).as_deref(),
            Some(answer),
            "{request}"
        );
        assert_eq!(next(&drawer).map(|(o, _)| o), None, "{request}: an order");
        assert!(!scratch.marker().exists(), "{request}: the marker");
        assert!(!reloads(&mut jobs).trial_runs(), "{request}");
        assert!(!reloads(&mut jobs).restarts(), "{request}");
    }
    let session = jobs
        .processes
        .sessions
        .open(&console("left", 1), &GRID, Display::Kms, true)
        .unwrap();
    assert!(read_until(&session, "LOGIN").contains("FIRST-LOGIN"));
    jobs.processes.sessions.close(&console("left", 1));
    stage(&scratch, &heads("open"));
    let _conn = ask_for(&path, "trial");
    turn(&mut jobs, &mut lp, &mut out);
    assert!(
        matches!(next(&drawer), Some((Order::Trial(_), Some(_)))),
        "an open candidate"
    );
}

// Where systemd starts vtium again, a candidate that closes the open
// policy is tried: the root process orders it and writes the marker.
// The trial's connection that closes then orders the drawing process to
// go back, puts the root process's own state back, and asks the root
// process to leave by a restart, with the status 100. Until it has left,
// a reload and another trial get `error trial-running`.
#[test]
fn with_systemd_a_closed_candidate_under_open_is_tried_and_its_close_asks_for_exit_100() {
    let scratch = Scratch::new("trial-restart");
    let (mut jobs, broker, drawer) = started(&scratch, "", "sleep 1000");
    let mut lp: Loop<Seen> = Loop::new().unwrap();
    let mut out = Outbox::new(&broker);
    let path = listen(&mut jobs, &scratch, &lp);
    stage(&scratch, &heads("closed"));
    let trial = ask_for(&path, "trial");
    turn(&mut jobs, &mut lp, &mut out);
    let Some((Order::Trial(c), Some(_))) = next(&drawer) else {
        panic!("no trial order");
    };
    assert!(scratch.marker().is_file(), "the candidate's closed policy");
    assert!(!jobs.restarts(), "the trial runs");
    tell(&mut jobs, &mut out, c.trial, shown(KeySet::default()));
    assert_eq!(answer_on(&trial).as_deref(), Some("ok"));
    rustix::net::shutdown(&trial, rustix::net::Shutdown::Write).unwrap();
    turn(&mut jobs, &mut lp, &mut out);
    assert!(matches!(next(&drawer), Some((Order::GoBack, None))));
    assert!(!scratch.marker().exists(), "the marker went back");
    assert!(jobs.restarts(), "the root process leaves by a restart");
    for request in ["reload", "trial"] {
        let conn = ask_for(&path, request);
        assert_eq!(
            heard(&mut jobs, &mut lp, &mut out, &conn).as_deref(),
            Some("error trial-running"),
            "{request}"
        );
    }
    assert_eq!(next(&drawer).map(|(o, _)| o), None, "no reload, no trial");
}

// A trial with no candidate staged gets `error no-candidate`, as does one
// whose vtium.conf others can write, and one that would not apply as a
// reload gets `error candidate-invalid`. None of them orders anything.
// A staged batch is named in the order.
#[test]
fn a_candidate_that_is_missing_unsafe_or_invalid_is_refused_at_once() {
    let scratch = Scratch::new("trial-refused");
    let (mut jobs, broker, drawer) = started(&scratch, "", "sleep 1000");
    let mut lp: Loop<Seen> = Loop::new().unwrap();
    let mut out = Outbox::new(&broker);
    let path = listen(&mut jobs, &scratch, &lp);
    let conn = ask_for(&path, "trial");
    assert_eq!(
        heard(&mut jobs, &mut lp, &mut out, &conn).as_deref(),
        Some("error no-candidate"),
        "nothing staged"
    );
    let trial = stage(&scratch, "palette = nord\n");
    let conf = trial.join("vtium.conf");
    std::fs::set_permissions(&conf, std::fs::Permissions::from_mode(0o666)).unwrap();
    let conn = ask_for(&path, "trial");
    assert_eq!(
        heard(&mut jobs, &mut lp, &mut out, &conn).as_deref(),
        Some("error no-candidate"),
        "a candidate others can write"
    );
    stage(&scratch, "bell = maybe\n");
    let conn = ask_for(&path, "preview left 1");
    assert_eq!(
        heard(&mut jobs, &mut lp, &mut out, &conn).as_deref(),
        Some("error candidate-invalid")
    );
    assert_eq!(next(&drawer).map(|(o, _)| o), None);
    assert!(!reloads(&mut jobs).trial_runs());
    let batch = trial.join("batch.conf");
    std::fs::write(&batch, "").unwrap();
    std::fs::set_permissions(&batch, std::fs::Permissions::from_mode(0o644)).unwrap();
    stage(&scratch, "palette = nord\n");
    let _conn = ask_for(&path, "trial");
    turn(&mut jobs, &mut lp, &mut out);
    assert!(
        matches!(
            next(&drawer),
            Some((
                Order::Trial(Candidate {
                    kind: TrialKind::Trial,
                    batch: true,
                    ..
                }),
                Some(_)
            ))
        ),
        "the staged batch"
    );
}
