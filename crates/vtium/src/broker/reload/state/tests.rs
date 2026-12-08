//! The root process's side of the state file, against a control socket
//! in a scratch folder, which stands in for the VT's run directory and
//! which the test's user owns in root's place.

use std::path::{Path, PathBuf};

use vtium::control::Who;
use vtium_platform::event_loop::Loop;
use vtium_settings::state::{self, Device, State};

use super::super::super::Jobs;
use super::super::super::watch::Seen;
use super::super::tests::{Scratch, VT, heads, reloads, started};

/// A root process that started with `policy` and listens on a control
/// socket in `scratch` through `lp`, with the VT's run directory made.
/// Returns its jobs and the path of the state file it writes.
fn listening(scratch: &Scratch, policy: &str, lp: &Loop<Seen>) -> (Jobs, PathBuf) {
    let (mut jobs, _, _) = started(scratch, &heads(policy), "sleep 1000");
    let me = rustix::process::geteuid().as_raw();
    let who = Who::with(me.wrapping_add(1), Path::new("/proc")).root_is(me);
    let socket = vtium::control::bind_at(&scratch.0.join("control")).unwrap();
    reloads(&mut jobs).listen_control(socket, who, lp);
    std::fs::create_dir_all(scratch.run().join(format!("tty{VT}"))).unwrap();
    (jobs, state::path(&scratch.run(), VT))
}

/// Sends `text` as the state file's text, in parts as the drawing process
/// does, and ends it.
fn send(jobs: &mut Jobs, text: &str) {
    let reloads = reloads(jobs);
    for part in text.as_bytes().chunks(4096) {
        reloads.state_part(part);
    }
    reloads.state_end();
}

// The policy, what runs of vtium.conf and the console line a start shows
// are the root process's own, since it read vtium.conf itself: a drawing
// process that claims the open policy, the built-in configuration and a
// line of its own while the root process runs vtium.conf's closed policy
// writes a file that says closed, the file and no line.
#[test]
fn the_root_process_writes_its_own_policy_runs_and_line() {
    let scratch = Scratch::new("state-own");
    let lp: Loop<Seen> = Loop::new().unwrap();
    let (mut jobs, path) = listening(&scratch, "closed", &lp);
    let claimed = State {
        tty: "tty9".into(),
        pid: 1,
        supervisor: "none".into(),
        policy: "open".into(),
        runs: "builtin".into(),
        line: Some("the drawing process's own line".into()),
        ..State::default()
    };
    send(&mut jobs, &claimed.json());
    let written = State::read(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(written.policy, "closed");
    assert_eq!(written.runs, "file");
    assert_eq!(written.line, None);
    assert_eq!(written.tty, format!("tty{VT}"));
    assert_eq!(written.pid, std::process::id());
}

// A text within the file's bound whose file would be far past it once
// read and written again, a list of empty devices that each grow to every
// key of a device, writes nothing, and the last file stays.
#[test]
fn the_root_process_writes_no_file_past_the_bound() {
    let scratch = Scratch::new("state-bound");
    let lp: Loop<Seen> = Loop::new().unwrap();
    let (mut jobs, path) = listening(&scratch, "open", &lp);
    let small = State {
        displays: vec![Device {
            name: "DP-1".into(),
            ..Device::default()
        }],
        ..State::default()
    };
    send(&mut jobs, &small.json());
    let first = std::fs::read_to_string(&path).unwrap();
    let empty = vec!["{}"; 20_000].join(",");
    let grows = format!(
        "{{\"version\":1,\"tty\":\"\",\"pid\":0,\"supervisor\":\"\",\"policy\":\"\",\"runs\":\"\",\"displays\":[{empty}]}}"
    );
    assert!(grows.len() <= state::BYTES_MAX, "{}", grows.len());
    assert!(State::read(&grows).unwrap().json().len() > state::BYTES_MAX);
    send(&mut jobs, &grows);
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.len() <= state::BYTES_MAX, "{}", after.len());
    assert_eq!(after, first, "the last file stays");
}
