//! A host over passed sockets, against the real helper and against a
//! stand-in that speaks the wire and then hangs up.

use std::os::fd::{AsFd, OwnedFd};
use std::path::Path;

use rustix::net::{AddressFamily, RecvFlags, SendFlags, SocketFlags, SocketType};
use vtium_image::decode::wire::{self, Hello, ReplyHeader, Status};
use vtium_image::decode::{Medium, Payload, Reply, Request};

use super::Passed;
use crate::bounds::IMAGE_CRASHES_MAX;
use crate::image_helper::identity::{Account, Session};
use crate::image_helper::start::{Program, start};
use crate::image_helper::{ImageHost, without_helper};

/// A PNG of two opaque pixels, red and then green.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0xf4, 0x22, 0x7f,
    0x8a, 0x00, 0x00, 0x00, 0x0e, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0,
    0x1f, 0x04, 0x01, 0x10, 0xf8, 0x03, 0xfd, 0x4e, 0x95, 0xc1, 0x6f, 0x00, 0x00, 0x00, 0x00, 0x49,
    0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// An inline PNG, which only the helper decodes.
fn png() -> Request {
    Request {
        medium: Medium::Direct(PNG.to_vec()),
        offset: 0,
        max: 0,
        min: 0,
        inflate: false,
        png: true,
        exact: false,
        discard: false,
        any_image: false,
        frames: None,
        pixels: None,
        largest: (100, 100),
        largest_bytes: 1 << 20,
        fit: None,
    }
}

/// The session a session process gives its host: it cannot read its pty's
/// owner, which its filter refuses.
fn session() -> Session {
    Session {
        child: None,
        pty_owner: Err("a session process reads no pty's owner".to_owned()),
    }
}

/// The real helper, as the workspace's build leaves it beside the test
/// binaries.
fn real_helper() -> Program {
    let exe = std::env::current_exe().unwrap();
    let path = exe
        .parent()
        .and_then(Path::parent)
        .unwrap()
        .join("vtium-image");
    assert!(
        path.exists(),
        "{} is not built: cargo build -p vtium-image-helper",
        path.display()
    );
    Program::open(&path).unwrap()
}

/// Waits for the reply to the request out, bounded so the test fails
/// instead of hanging.
fn reply(host: &mut ImageHost) -> Reply {
    use rustix::event::{PollFd, PollFlags, Timespec};
    let wake = host.wake().unwrap();
    for _ in 0..100 {
        let mut fds = [PollFd::new(&wake, PollFlags::IN)];
        let tick = Timespec {
            tv_sec: 0,
            tv_nsec: 50_000_000,
        };
        let _ = rustix::event::poll(&mut fds, Some(&tick));
        if let Some(reply) = host.readable() {
            return reply;
        }
    }
    panic!("no reply came");
}

/// A stand-in helper's end of a socket pair, and the host's end.
fn pair() -> (OwnedFd, OwnedFd) {
    rustix::net::socketpair(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    )
    .unwrap()
}

/// The stand-in sends its hello.
fn hello(helper: &OwnedFd) {
    let hello = wire::encode_hello(&Hello {
        version: wire::VERSION,
        landlock: 6,
        seccomp: true,
        no_seccomp: None,
        no_landlock: None,
    });
    rustix::net::send(helper, &hello, SendFlags::empty()).unwrap();
}

/// The stand-in reads one request, and gives its id.
fn read_request(helper: &OwnedFd) -> u64 {
    let mut bytes = vec![0u8; wire::PACKET_MAX];
    let got = rustix::net::recv(helper, &mut bytes, RecvFlags::empty()).unwrap();
    wire::decode_request(bytes.get(..got.0).unwrap()).unwrap().0
}

/// The stand-in answers request `id` that its PNG does not decode.
fn corrupt(helper: &OwnedFd, id: u64) {
    answer_corrupt(helper, id, false);
}

/// The stand-in answers request `id` that its PNG does not decode, and
/// says that it ends once the reply is out when `ends`, as the real helper
/// does after a decoder panicked on the file.
fn answer_corrupt(helper: &OwnedFd, id: u64, ends: bool) {
    let reply = wire::encode_reply(&ReplyHeader {
        status: Status::Corrupt,
        id,
        width: 0,
        height: 0,
        ignored: 0,
        pooled: false,
        ends,
        delays: Vec::new(),
        loops: None,
        reason: Vec::new(),
    });
    rustix::net::send(helper, &reply, SendFlags::empty()).unwrap();
}

// ADR-1400 D4, "One process for each session": a session process talks to
// its console's image helper over the socket the compositor passed it. The
// host speaks the same wire over that socket as over one it started, and a
// PNG that only the helper decodes comes back in the store's format.
#[test]
fn a_picture_decodes_through_a_passed_socket_to_the_real_helper() {
    if let Some(why) = vtium_testscript::qemu_without_seccomp() {
        eprintln!("skipped: {why}");
        return;
    }
    let me = Account {
        uid: rustix::process::getuid().as_raw(),
        gid: rustix::process::getgid().as_raw(),
        groups: None,
    };
    let started = start(&real_helper(), &me, 1 << 20, 1 << 20, None).unwrap();
    let passed = Passed::new();
    let mut host = passed.host();
    assert!(passed.needs(), "a host with no socket yet needs one");
    passed.give(Some(started.socket));
    assert!(!passed.needs());
    assert!(host.available());
    host.send(&png(), &session()).unwrap();
    let Reply::Ok(Payload::File {
        width,
        height,
        file,
    }) = reply(&mut host)
    else {
        panic!("the helper did not decode the PNG");
    };
    assert_eq!((width, height), (2, 1));
    let mut pixels = Vec::new();
    assert!(file.read(&mut |run| pixels.extend_from_slice(run)));
    assert_eq!(pixels, [255, 0, 0, 255, 0, 255, 0, 255]);
    assert!(host.hello().is_some_and(|h| h.version == wire::VERSION));
    assert!(!passed.needs(), "the helper still runs");
    // the helper ends when its socket closes, and the root process that
    // started it reaps it
    drop(host);
    assert!(passed.needs());
    let options = rustix::process::WaitIdOptions::EXITED;
    let status = rustix::process::waitid(
        rustix::process::WaitId::PidFd(started.pidfd.as_fd()),
        options,
    )
    .unwrap()
    .unwrap();
    assert_eq!(status.exit_status(), Some(0));
}

// A passed helper whose reply says it ends, as the real helper's does after
// a decoder panicked on the file, is let go as soon as the reply is read,
// before it has hung up: the host says it needs a socket, so the session
// process asks for a new helper before its next request, which that helper
// serves, and no crash is counted.
//
// References:
// - ADR-1101 D8: a helper that ends after a decoder's panic counts no crash.
#[test]
fn a_helper_whose_reply_says_it_ends_leaves_the_host_asking_for_a_socket() {
    let passed = Passed::new();
    let mut host = passed.host();
    let (ours, theirs) = pair();
    passed.give(Some(ours));
    hello(&theirs);
    host.send(&png(), &session()).unwrap();
    let id = read_request(&theirs);
    answer_corrupt(&theirs, id, true);
    assert_eq!(reply(&mut host), Reply::Corrupt);
    assert!(passed.needs(), "the ending helper is let go");
    assert_eq!(host.crashes(), 0);
    drop(theirs);
    let (ours, theirs) = pair();
    passed.give(Some(ours));
    hello(&theirs);
    host.send(&png(), &session()).unwrap();
    let id = read_request(&theirs);
    corrupt(&theirs, id);
    assert_eq!(reply(&mut host), Reply::Corrupt);
    assert!(!passed.needs(), "the new helper serves");
    assert_eq!(host.crashes(), 0);
}

// A passed helper serves each request while it runs, a larger one too. A
// helper that hangs up its socket with no request out idled out, and
// counts no crash. The host then has no helper: a request with no new
// socket fails as a failed start does, and the host says it needs a
// socket, so the session process asks for one. The next socket serves.
//
// References:
// - ADR-1101 D8: a helper that idles out counts no crash.
#[test]
fn a_helper_that_idles_out_leaves_the_host_asking_for_a_socket() {
    let passed = Passed::new();
    let mut host = passed.host();
    let (ours, theirs) = pair();
    passed.give(Some(ours));
    hello(&theirs);
    host.send(&png(), &session()).unwrap();
    let id = read_request(&theirs);
    corrupt(&theirs, id);
    assert_eq!(reply(&mut host), Reply::Corrupt);
    // a larger request goes to the same helper, whose caps the root
    // process set, since the host can start no other
    let larger = Request {
        largest_bytes: 1 << 24,
        ..png()
    };
    host.send(&larger, &session()).unwrap();
    let id = read_request(&theirs);
    corrupt(&theirs, id);
    assert_eq!(reply(&mut host), Reply::Corrupt);
    assert!(!passed.needs(), "the helper still runs");
    drop(theirs);
    assert!(passed.needs(), "the helper hung up, and a socket is needed");
    assert_eq!(host.send(&png(), &session()), Err(Reply::Unreadable));
    assert_eq!(host.crashes(), 0);
    assert!(host.available());
    let (ours, theirs) = pair();
    passed.give(Some(ours));
    assert!(!passed.needs());
    hello(&theirs);
    host.send(&png(), &session()).unwrap();
    let id = read_request(&theirs);
    corrupt(&theirs, id);
    assert_eq!(reply(&mut host), Reply::Corrupt);
}

// The root process alone learns a passed helper's exit status, so a helper
// that hangs up with a request out counts a crash, as an honest helper
// never does that. After the crash limit, the host answers every request
// as without a helper, as NoHelper did, and asks for no socket.
//
// References:
// - ADR-1101 D8: the crash limit.
#[test]
fn a_helper_that_hangs_up_with_a_request_out_counts_a_crash() {
    let passed = Passed::new();
    let mut host = passed.host();
    for crash in 1..=IMAGE_CRASHES_MAX {
        let (ours, theirs) = pair();
        passed.give(Some(ours));
        host.send(&png(), &session()).unwrap();
        read_request(&theirs);
        drop(theirs);
        assert_eq!(reply(&mut host), Reply::Failed);
        assert_eq!(host.crashes(), crash);
    }
    assert!(!host.available());
    let (ours, _theirs) = pair();
    passed.give(Some(ours));
    assert_eq!(host.send(&png(), &session()), Err(without_helper(&png())));
}

// The compositor answers that no helper started: the host answers every
// request as without a helper, and the session process asks no more.
//
// References:
// - ADR-1400 D4, the later note of 2026-12-02 on the compositor's messages: `ImageHelper` without a socket.
#[test]
fn once_none_can_start_every_request_is_answered_without_a_helper() {
    let passed = Passed::new();
    let mut host = passed.host();
    assert!(host.available());
    passed.give(None);
    assert!(!passed.needs());
    assert!(!host.available());
    assert_eq!(host.send(&png(), &session()), Err(without_helper(&png())));
    assert_eq!(host.crashes(), 0);
}
