//! `vtium identify` against real control sockets in a scratch run
//! directory, each served by a thread that answers one request, a
//! stand-in for `/proc` that lists the processes the state files name,
//! and the VT on screen given as a test chooses.
//!
//! References:
//! - ADR-1401 D12, "`vtium identify` asks the vtium on the shown VT": which vtium it asks, and its sentences.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use rustix::net::{RecvFlags, SendFlags, SocketFlags, accept_with, recv, send};
use vtium_settings::state::State;

use super::bind_at;
use super::identify::{Host, Parsed, identify, parse};
use super::words;
use crate::scratch::Scratch;

/// How long a test waits for an answer that a thread sends at once, so a
/// lost packet fails the test instead of hanging it.
const BOUND: Duration = Duration::from_secs(10);

/// The run directory and the stand-in for `/proc` in `dir`: VT 2 and VT 5
/// run vtium, as their state files and the processes they name say, and
/// VT 3's state file names a process that runs a shell now.
fn host(dir: &Path) -> (PathBuf, PathBuf) {
    let (run, proc) = (dir.join("run"), dir.join("proc"));
    for (vt, pid, comm) in [(2, 812, "vtium"), (3, 813, "bash"), (5, 815, "vtium")] {
        let state = State {
            tty: format!("tty{vt}"),
            pid,
            supervisor: "systemd".into(),
            policy: "open".into(),
            runs: "file".into(),
            ..State::default()
        };
        std::fs::create_dir_all(run.join(format!("tty{vt}"))).unwrap();
        std::fs::write(vtium_settings::state::path(&run, vt), state.json()).unwrap();
        let pdir = proc.join(pid.to_string());
        std::fs::create_dir_all(&pdir).unwrap();
        std::fs::write(pdir.join("comm"), format!("{comm}\n")).unwrap();
        std::fs::write(pdir.join("status"), "Uid:\t0\t0\t0\t0\n").unwrap();
    }
    std::fs::create_dir_all(run.join("tty1")).unwrap();
    (run, proc)
}

/// Serves one connection on VT `vt`'s control socket under `run` from a
/// thread: reads the request, which must be `identify`, and answers
/// `answer`, or closes the connection with no answer when it is `None`.
fn answering(run: &Path, vt: u16, answer: Option<&'static str>) -> thread::JoinHandle<()> {
    let socket = bind_at(&super::socket_path(run, vt)).unwrap();
    rustix::io::ioctl_fionbio(&socket, false).unwrap();
    thread::spawn(move || {
        let conn = accept_with(&socket, SocketFlags::CLOEXEC).unwrap();
        let mut bytes = [0_u8; 64];
        let (got, _) = recv(&conn, &mut bytes, RecvFlags::empty()).unwrap();
        assert_eq!(&bytes[..got], b"identify");
        if let Some(answer) = answer {
            send(&conn, answer.as_bytes(), SendFlags::empty()).unwrap();
        }
        // a connect from here on is refused, as at the end of a vtium
        rustix::net::shutdown(&socket, rustix::net::Shutdown::Both).unwrap();
    })
}

/// What `vtium identify` says and its exit status, asking `asked` or the
/// VT on screen, `shown`, under `run` and `proc`.
fn said(run: &Path, proc: &Path, shown: io::Result<u16>, asked: Option<u16>) -> (String, i32) {
    let host = Host { run, proc, shown };
    identify(&host, asked, BOUND)
}

// Without `--vt`, `vtium identify` asks the vtium on the VT on screen,
// says in a sentence that it labels its displays, and exits 0.
#[test]
fn vtium_identify_asks_the_vtium_on_the_vt_on_screen() {
    let dir = Scratch::new("identify-shown");
    let (run, proc) = host(&dir);
    let server = answering(&run, 5, Some("ok"));
    assert_eq!(said(&run, &proc, Ok(5), None), (words::identified(5), 0));
    server.join().unwrap();
}

// With `--vt N` it asks VT N's vtium, and when VT N is not on screen it
// says that the labels show once VT N is.
#[test]
fn vtium_identify_with_a_vt_not_on_screen_says_the_labels_wait_for_it() {
    let dir = Scratch::new("identify-vt");
    let (run, proc) = host(&dir);
    let server = answering(&run, 2, Some("ok"));
    assert_eq!(
        said(&run, &proc, Ok(5), Some(2)),
        (words::identified_once_shown(2, 5), 0)
    );
    server.join().unwrap();
    let server = answering(&run, 2, Some("ok"));
    assert_eq!(
        said(&run, &proc, Ok(2), Some(2)),
        (words::identified(2), 0),
        "VT 2 is on screen"
    );
    server.join().unwrap();
    // a VT on screen it cannot read does not stop a request with --vt
    let server = answering(&run, 2, Some("ok"));
    let unread = Err(io::Error::from(io::ErrorKind::NotFound));
    assert_eq!(
        said(&run, &proc, unread, Some(2)),
        (words::identified(2), 0)
    );
    server.join().unwrap();
}

// When no vtium runs on the VT on screen, as when a desktop is in front,
// `vtium identify` asks no other vtium: it names the VTs that run vtium
// and `--vt N`, and exits 1. VT 3's state file names a process that is
// no vtium, so VT 3 is not named.
#[test]
fn with_no_vtium_on_the_vt_on_screen_it_names_the_vts_that_run_vtium() {
    let dir = Scratch::new("identify-none");
    let (run, proc) = host(&dir);
    assert_eq!(
        said(&run, &proc, Ok(1), None),
        (words::identify_none_on_screen(1, "VT 2, VT 5"), 1)
    );
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    assert_eq!(
        said(&empty, &proc, Ok(1), None),
        (words::identify_none_anywhere(1), 1)
    );
    let unread = io::Error::from(io::ErrorKind::NotFound);
    let want = words::identify_shown_unknown(&unread);
    assert_eq!(said(&run, &proc, Err(unread), None), (want, 1));
    assert_eq!(
        said(&run, &proc, Ok(1), Some(3)),
        (
            words::identify_no_socket(3, &super::socket_path(&run, 3).display().to_string()),
            1
        ),
        "--vt names a VT where no vtium answers"
    );
}

// Each answer other than `ok` is said in a sentence of its own, and the
// exit status is 1.
#[test]
fn vtium_identify_says_each_answer_in_a_sentence() {
    let dir = Scratch::new("identify-answers");
    let (run, proc) = host(&dir);
    for (answer, want) in [
        (Some("error osd-off"), words::identify_osd_off(5)),
        (Some("error not-allowed"), words::identify_not_allowed(5)),
        (Some("error unknown-request"), words::identify_unknown(5)),
        (Some("error later"), words::answered(5, "error later")),
        (None, words::identify_closed(5)),
    ] {
        let server = answering(&run, 5, answer);
        assert_eq!(said(&run, &proc, Ok(5), None), (want, 1), "{answer:?}");
        server.join().unwrap();
    }
}

// `vtium identify` takes `--vt N` in each form and `--help`, and refuses
// any other word.
#[test]
fn vtium_identify_takes_the_vt_and_help() {
    let args = |w: &[&str]| w.iter().map(OsString::from).collect::<Vec<_>>();
    let run = |vt| Some(Ok(Parsed::Run { vt }));
    assert_eq!(parse(&args(&["identify"])), run(None));
    assert_eq!(parse(&args(&["identify", "--vt", "3"])), run(Some(3)));
    assert_eq!(parse(&args(&["identify", "--vt=tty2"])), run(Some(2)));
    assert_eq!(parse(&args(&["identify", "-h"])), Some(Ok(Parsed::Help)));
    for bad in [
        &["identify", "--vt"][..],
        &["identify", "--vt=64"],
        &["identify", "--vt=1", "--vt=2"],
        &["identify", "now"],
    ] {
        assert!(matches!(parse(&args(bad)), Some(Err(_))), "{bad:?}");
    }
    assert_eq!(parse(&args(&["status"])), None);
}
