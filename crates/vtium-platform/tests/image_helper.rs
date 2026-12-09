//! The image helper's host against stand-in helpers (ADR-1101 D3, D7,
//! D8): the child's setup, the start from the opened program, the
//! stop the binary's timer asks for, the crash limit, and each check of a
//! reply.
//!
//! A stand-in is this binary run again, from the program file the host
//! opened, with `--stand-in ROLE` before the host's own `--tmpdir`
//! argument. It speaks the real wire through vtium-image's encoding and
//! refuses what the real helper refuses: it exits on any request that
//! `decode_request` refuses, as `vtium-image` does. It has its own
//! `main`, so a stand-in has the one thread a helper has.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic,
    clippy::cast_possible_truncation,
    reason = "a test fails by panicking"
)]

// The helper that writes the stand-in programs, shared by every crate
// whose tests run a program they made.
use vtium_testscript as script;

use std::io::{IoSlice, IoSliceMut};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use rustix::event::{PollFd, PollFlags, Timespec};
use rustix::fs::{MemfdFlags, SealFlags};
use rustix::net::{
    RecvAncillaryBuffer, RecvFlags, SendAncillaryBuffer, SendAncillaryMessage, SendFlags,
};
use vtium_image::decode::wire::{self, Hello, ReplyHeader, Status};
use vtium_image::decode::{Alpha, Description, Layout, Medium, Payload, Reply, Request};
use vtium_platform::image_helper::{ImageHost, Program, Session, memory_cap};

// ---- the count of large allocations ----

/// The size from which an allocation counts as one of a picture's
/// buffers: the 256 by 256 picture of the one-copy case, 4 bytes a pixel.
const BIG: usize = 256 * 256 * 4;

/// How many allocations of at least [`BIG`] bytes this process made,
/// grown ones included.
static BIGS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The system allocator, counting the allocations of a picture's size.
struct Counting;

#[expect(
    unsafe_code,
    reason = "a global allocator that counts, over the system's"
)]
// SAFETY: every call goes to the system allocator with the arguments it
// was given; the count is all this adds.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        if layout.size() >= BIG {
            BIGS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        // SAFETY: the caller's layout, passed on.
        unsafe { std::alloc::System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: std::alloc::Layout) -> *mut u8 {
        if layout.size() >= BIG {
            BIGS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        // SAFETY: the caller's layout, passed on.
        unsafe { std::alloc::System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        // SAFETY: the caller's pointer and layout, passed on.
        unsafe { std::alloc::System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: std::alloc::Layout, size: usize) -> *mut u8 {
        if size >= BIG {
            BIGS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        // SAFETY: the caller's pointer, layout and size, passed on.
        unsafe { std::alloc::System.realloc(ptr, layout, size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

// ---- the stand-in's side ----

fn stand_in(role: &str, tmpdir: Option<&str>) -> ! {
    #[expect(unsafe_code, reason = "the socket the host put on descriptor 3")]
    // SAFETY: the host starts a stand-in with its socket on descriptor 3,
    // which nothing else in this process owns.
    let socket = unsafe { OwnedFd::from_raw_fd(3) };
    if role == "report" {
        report(tmpdir.map(Path::new).expect("a --tmpdir for the report"));
    }
    if role != "no-hello" {
        let hello = Hello {
            // a helper of another build, which speaks the wire before frames
            version: if role == "old-hello" {
                1
            } else {
                wire::VERSION
            },
            landlock: 0,
            seccomp: false,
            no_seccomp: Some(wire::NoSeccomp::NoTable),
            no_landlock: Some(wire::NoLandlock::NotBuilt),
        };
        send(&socket, &wire::encode_hello(&hello), None);
    }
    // as the real helper does when it idles out just as a request comes:
    // the request is there, unread, and the helper exits 0
    if role == "idle" {
        let mut fds = [PollFd::new(&socket, PollFlags::IN)];
        let _ = rustix::event::poll(&mut fds, None);
        std::process::exit(0);
    }
    loop {
        let mut buf = vec![0u8; wire::PACKET_MAX + 1];
        let mut space = [MaybeUninit::<u8>::uninit(); rustix::cmsg_space!(ScmRights(4))];
        let mut control = RecvAncillaryBuffer::new(&mut space);
        let got = rustix::net::recvmsg(
            &socket,
            &mut [IoSliceMut::new(&mut buf)],
            &mut control,
            RecvFlags::CMSG_CLOEXEC,
        );
        let Ok(got) = got else { std::process::exit(1) };
        if got.bytes == 0 {
            std::process::exit(0);
        }
        // the real helper exits on every request it refuses
        let Ok((id, request)) = wire::decode_request(&buf[..got.bytes]) else {
            std::process::exit(2);
        };
        match role {
            "hang" => {
                if let Some(dir) = tmpdir {
                    // a worker-like child in the helper's process group
                    let child = std::process::Command::new("/bin/sleep")
                        .arg("100")
                        .spawn()
                        .unwrap();
                    std::fs::write(Path::new(dir).join("worker"), child.id().to_string()).unwrap();
                    std::mem::forget(child);
                }
                loop {
                    let _ = rustix::event::poll(&mut [], None);
                }
            }
            // as the real helper does when a worker is killed by a signal
            "crash" => std::process::exit(1),
            "once" => {
                answer(&socket, role, id, &request);
                std::process::exit(0);
            }
            // as the real helper does after a decoder panicked on the
            // file: the reply says the helper ends; "ends" then holds on
            // without reading, as a helper that has not exited yet does,
            // and "ends-exit" exits 0 at once
            "ends" => {
                answer(&socket, role, id, &request);
                loop {
                    let _ = rustix::event::poll(&mut [], None);
                }
            }
            "ends-exit" => {
                answer(&socket, role, id, &request);
                std::process::exit(0);
            }
            // as the real helper does when its worker is killed by a
            // signal after its outcome is in
            "once-fail" => {
                answer(&socket, role, id, &request);
                std::process::exit(1);
            }
            _ => answer(&socket, role, id, &request),
        }
    }
}

/// The reply a role gives `request`: a picture of its described size, or
/// one pixel for PNG, made wrong in the way the role names.
fn answer(socket: &OwnedFd, role: &str, id: u64, request: &Request) {
    let (w, h) = request.pixels.map_or((1, 1), |d| (d.width, d.height));
    let mut header = ReplyHeader {
        status: Status::Ok,
        id: if role == "lie-id" { id + 1 } else { id },
        width: if role == "lie-big" { 101 } else { w },
        height: h,
        ignored: 0,
        pooled: role.starts_with("pooled"),
        ends: role.starts_with("ends"),
        delays: Vec::new(),
        loops: None,
        reason: Vec::new(),
    };
    if request.discard {
        send(socket, &wire::encode_reply(&header), None);
        return;
    }
    header.delays = match role {
        // two frames for a request that asked for one picture
        "lie-frames" => vec![0, 0],
        // a picture that counts no frame
        "lie-no-frames" => Vec::new(),
        _ => vec![0],
    };
    let fd = rustix::fs::memfd_create("stand-in", MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING)
        .unwrap();
    let mut len = u64::from(w * h * 4);
    if role == "lie-size" {
        len += 4;
    }
    rustix::fs::ftruncate(&fd, len).unwrap();
    rustix::io::pwrite(&fd, &vec![0x10; len as usize], 0).unwrap();
    let seals = match role {
        "lie-unsealed" | "pooled-unsealed" => SealFlags::empty(),
        "lie-future-write" => SealFlags::SHRINK | SealFlags::GROW | SealFlags::FUTURE_WRITE,
        r if r.starts_with("pooled") => SealFlags::SHRINK | SealFlags::GROW,
        _ => SealFlags::SHRINK | SealFlags::GROW | SealFlags::WRITE,
    };
    if !seals.is_empty() {
        rustix::fs::fcntl_add_seals(&fd, seals).unwrap();
    }
    if role == "lie-fd" {
        header.status = Status::Corrupt;
        header.width = 0;
        header.height = 0;
    }
    if role == "lie-ignored" {
        header.ignored = 1;
        header.status = Status::Unreadable;
        header.width = 0;
        header.height = 0;
        send(socket, &wire::encode_reply(&header), None);
        return;
    }
    send(socket, &wire::encode_reply(&header), Some(fd.as_fd()));
}

fn send(socket: &OwnedFd, bytes: &[u8], fd: Option<BorrowedFd<'_>>) {
    let mut space = [MaybeUninit::<u8>::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    let fds: Vec<BorrowedFd<'_>> = fd.into_iter().collect();
    if !fds.is_empty() {
        assert!(control.push(SendAncillaryMessage::ScmRights(&fds)));
    }
    rustix::net::sendmsg(
        socket,
        &[IoSlice::new(bytes)],
        &mut control,
        SendFlags::NOSIGNAL,
    )
    .unwrap();
}

/// What the stand-in started as, written to `dir/report`, one fact a
/// line.
fn report(dir: &Path) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let field = |name: &str| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(name))
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let limits = std::fs::read_to_string("/proc/self/limits").unwrap();
    let limit = |name: &str| {
        limits
            .lines()
            .find(|l| l.starts_with(name))
            .and_then(|l| l[name.len()..].split_whitespace().next().map(str::to_owned))
            .unwrap_or_default()
    };
    // the hard limit is the column after the soft one
    let hard = |name: &str| {
        limits
            .lines()
            .find(|l| l.starts_with(name))
            .and_then(|l| l[name.len()..].split_whitespace().nth(1).map(str::to_owned))
            .unwrap_or_default()
    };
    let mut fds: Vec<i32> = std::fs::read_dir("/proc/self/fd")
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
        .collect();
    fds.sort_unstable();
    // the listing's own descriptor is the highest
    fds.pop();
    let pid = rustix::process::getpid();
    let sid = rustix::process::getsid(None).unwrap();
    let tty = std::fs::File::open("/dev/tty").is_ok();
    let exe = std::fs::metadata("/proc/self/exe")
        .map(|m| std::os::unix::fs::MetadataExt::ino(&m))
        .unwrap_or(0);
    let lines = [
        format!("uid {}", field("Uid:")),
        format!("gid {}", field("Gid:")),
        format!("nnp {}", field("NoNewPrivs:")),
        format!("capamb {}", field("CapAmb:")),
        format!("capprm {}", field("CapPrm:")),
        format!("capeff {}", field("CapEff:")),
        format!("capinh {}", field("CapInh:")),
        format!("sigblk {}", field("SigBlk:")),
        format!("leader {}", pid == sid),
        format!("tty {tty}"),
        format!("cwd {}", std::env::current_dir().unwrap().display()),
        format!("env {}", std::env::vars_os().count()),
        format!("fds {fds:?}"),
        format!("as {}", limit("Max address space")),
        format!("core {}", limit("Max core file size")),
        format!("fsize {}", limit("Max file size")),
        format!("nofile {}", limit("Max open files")),
        format!("nofile-hard {}", hard("Max open files")),
        format!("argv0 {}", std::env::args().next().unwrap_or_default()),
        format!("exe {exe}"),
        format!(
            "exelink {}",
            std::fs::read_link("/proc/self/exe")
                .unwrap_or_default()
                .display()
        ),
    ];
    std::fs::write(dir.join("report"), lines.join("\n")).unwrap();
}

// ---- the host's side ----

/// This run's scratch: under the build's own temporary directory, on disk,
/// since each case copies this binary, and removed when the run ends.
fn run_dir() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("vtium-image-host-{}", std::process::id()))
}

/// Removes this run's scratch when the run ends, whether every case
/// passes or one panics.
struct RunDir;

impl Drop for RunDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(run_dir());
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = run_dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A copy of this test binary in `dir`, its mode 0755, which the host's
/// program checks take, opened to start `role`.
fn program(dir: &Path, role: &str) -> Program {
    let path = dir.join("vtium-image");
    if !path.exists() {
        script::executable_copy(&std::env::current_exe().unwrap(), &path);
    }
    Program::open_with(&path, vec!["--stand-in".into(), role.into()]).unwrap()
}

fn me() -> u32 {
    rustix::process::geteuid().as_raw()
}

fn session() -> Session {
    Session {
        child: None,
        pty_owner: Ok(me()),
    }
}

fn host(dir: &Path, role: &str) -> ImageHost {
    ImageHost::new(Some(program(dir, role)), Some(dir.to_owned()))
}

fn raw(medium: Medium) -> Request {
    Request {
        medium,
        offset: 0,
        max: 0,
        min: 12,
        inflate: false,
        png: false,
        exact: false,
        discard: false,
        any_image: false,
        frames: None,
        pixels: Some(Description {
            layout: Layout::Rgb,
            alpha: Alpha::Straight,
            width: 2,
            height: 2,
            compressed: false,
        }),
        largest: (100, 100),
        largest_bytes: 1 << 20,
        fit: None,
    }
}

fn file() -> Request {
    raw(Medium::File(b"/x".to_vec()))
}

/// Waits for the reply at most ten seconds a packet; `None` when nothing
/// came.
fn wait(host: &mut ImageHost) -> Option<Reply> {
    for _ in 0..3 {
        let socket = host.wake()?;
        let mut fds = [PollFd::new(&socket, PollFlags::IN)];
        let ten = Timespec {
            tv_sec: 10,
            tv_nsec: 0,
        };
        if rustix::event::poll(&mut fds, Some(&ten)).unwrap() == 0 {
            return None;
        }
        if let Some(reply) = host.readable() {
            return Some(reply);
        }
    }
    None
}

fn ask(host: &mut ImageHost, request: &Request) -> Reply {
    match host.send(request, &session()) {
        Err(answer) => answer,
        Ok(()) => wait(host).expect("a reply in ten seconds"),
    }
}

/// A reply's picture and its bytes, read out of its file.
fn bytes(reply: &Reply) -> Option<(u32, u32, Vec<u8>)> {
    match reply {
        Reply::Ok(Payload::File {
            width,
            height,
            file,
        }) => {
            let mut out = Vec::new();
            file.read(&mut |run| out.extend_from_slice(run))
                .then_some((*width, *height, out))
        }
        _ => None,
    }
}

fn gone(pid: u32) -> bool {
    !Path::new(&format!("/proc/{pid}")).exists()
}

fn the_child_starts_alone_as_the_account_with_its_cap_and_nothing_else() {
    let dir = scratch("setup");
    let mut host = host(&dir, "report");
    let picture = ask(&mut host, &file());
    assert!(
        matches!(
            picture,
            Reply::Ok(Payload::File {
                width: 2,
                height: 2,
                ..
            })
        ),
        "{picture:?}"
    );
    let report = std::fs::read_to_string(dir.join("report")).unwrap();
    let line = |key: &str| {
        report
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{key} ")))
            .unwrap_or_default()
            .to_owned()
    };
    let uid = me().to_string();
    assert_eq!(
        line("uid"),
        [uid.as_str(); 4].join(" "),
        "real, effective, saved and fs ids"
    );
    let gid = rustix::process::getegid().as_raw().to_string();
    assert_eq!(line("gid"), [gid.as_str(); 4].join(" "));
    assert_eq!(line("nnp"), "1", "no new privileges");
    for set in ["capamb", "capprm", "capeff", "capinh"] {
        assert_eq!(line(set), "0000000000000000", "no capability in {set}");
    }
    assert_eq!(line("sigblk"), "0000000000000000", "no blocked signal");
    assert_eq!(line("leader"), "true", "a session of its own");
    assert_eq!(line("tty"), "false", "no controlling terminal");
    assert_eq!(line("cwd"), "/");
    assert_eq!(line("env"), "0", "an empty environment");
    assert_eq!(line("fds"), "[0, 1, 2, 3]", "stdio and its socket only");
    // qemu-user keeps RLIMIT_AS to itself, because the limit would bind
    // qemu's own mappings, so under qemu the helper shows no limit. The
    // check still runs on x86 and on real ARM (tools/arm/README.md).
    match std::env::var_os("VTIUM_QEMU_USER") {
        Some(qemu) if line("as") == "unlimited" => eprintln!(
            "skipped: {} does not pass RLIMIT_AS on to the kernel",
            qemu.to_string_lossy()
        ),
        _ => assert_eq!(
            line("as"),
            memory_cap(1 << 20).to_string(),
            "its memory cap"
        ),
    }
    assert_eq!(line("core"), "0");
    assert_eq!(
        line("fsize"),
        (1u64 << 20).to_string(),
        "no file larger than the budget, memory files included"
    );
    assert_eq!(
        (line("nofile"), line("nofile-hard")),
        ("64".to_owned(), "64".to_owned()),
        "at most 64 descriptors, which it cannot raise"
    );
    assert_eq!(line("argv0"), dir.join("vtium-image").display().to_string());
    println!("test the_child_starts_alone_as_the_account_with_its_cap_and_nothing_else ... ok");
}

fn every_helper_starts_from_the_program_opened_at_start() {
    let dir = scratch("opened");
    let mut host = host(&dir, "report");
    let path = dir.join("vtium-image");
    let old = std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(&path).unwrap());
    // an upgrade renames a new program into place
    let new = dir.join("vtium-image.new");
    script::executable_copy(&path, &new);
    std::fs::rename(&new, &path).unwrap();
    ask(&mut host, &file());
    let report = std::fs::read_to_string(dir.join("report")).unwrap();
    // qemu-user answers a readlink of /proc/self/exe with the program it
    // runs, but a stat of /proc/self/exe reaches the kernel, which names
    // qemu, so under qemu the child's inode is qemu's, as this process's
    // is. There the link shows which program ran: the opened one, which
    // the upgrade has unlinked, reads as deleted (tools/arm/README.md).
    let qemu = std::fs::metadata("/proc/self/exe")
        .map(|m| std::os::unix::fs::MetadataExt::ino(&m).to_string())
        .unwrap_or_default();
    match std::env::var_os("VTIUM_QEMU_USER") {
        Some(_) if report.lines().any(|l| l == format!("exe {qemu}")) => assert!(
            report
                .lines()
                .any(|l| l == format!("exelink {} (deleted)", path.display())),
            "the old program ran: {report}"
        ),
        _ => assert!(
            report.lines().any(|l| l == format!("exe {old}")),
            "the old program ran: {report}"
        ),
    }
    println!("test every_helper_starts_from_the_program_opened_at_start ... ok");
}

fn a_stop_kills_the_helpers_group_and_counts_no_crash() {
    let dir = scratch("deadline");
    let mut host = host(&dir, "hang");
    host.send(&file(), &session()).unwrap();
    let helper = host.pid().unwrap();
    // the hello comes; the reply never does
    assert_eq!(host.readable(), None);
    assert!(
        host.wake().is_some(),
        "the loop watches the socket while the request is out"
    );
    // the stand-in's worker-like child has started
    let worker_file = dir.join("worker");
    for _ in 0..1000 {
        if worker_file.exists() {
            break;
        }
        let _ = rustix::event::poll(
            &mut [],
            Some(&Timespec {
                tv_sec: 0,
                tv_nsec: 10_000_000,
            }),
        );
    }
    let worker: u32 = std::fs::read_to_string(&worker_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    // the binary's timer fires and asks for the stop
    host.stop();
    assert!(!host.busy());
    assert!(host.wake().is_none());
    assert_eq!(host.crashes(), 0, "a timeout is no crash");
    assert!(host.available());
    // the group is killed, the helper reaped; the worker, which the
    // helper never reaps, is gone once init reaps it
    for _ in 0..1000 {
        if gone(helper)
            && std::fs::read_to_string(format!("/proc/{worker}/stat"))
                .map_or(true, |s| s.contains(") Z "))
        {
            break;
        }
        let _ = rustix::event::poll(
            &mut [],
            Some(&Timespec {
                tv_sec: 0,
                tv_nsec: 10_000_000,
            }),
        );
    }
    assert!(gone(helper), "the helper is reaped");
    let worker_state = std::fs::read_to_string(format!("/proc/{worker}/stat")).unwrap_or_default();
    assert!(
        worker_state.is_empty() || worker_state.contains(") Z "),
        "the worker was killed: {worker_state}"
    );
    println!("test a_stop_kills_the_helpers_group_and_counts_no_crash ... ok");
}

fn three_crashes_stop_the_consoles_helpers_until_its_session_ends() {
    let dir = scratch("crashes");
    let mut host = host(&dir, "crash");
    for n in 1..=3 {
        assert_eq!(ask(&mut host, &file()), Reply::Failed, "crash {n}");
        assert_eq!(host.crashes(), n);
    }
    assert!(!host.available());
    // answered as without a helper, and none started
    assert_eq!(host.send(&file(), &session()), Err(Reply::Unreadable));
    let inline = Request {
        inflate: true,
        pixels: Some(Description {
            compressed: true,
            ..file().pixels.unwrap()
        }),
        ..raw(Medium::Direct(vec![1]))
    };
    assert_eq!(host.send(&inline, &session()), Err(Reply::Corrupt));
    assert_eq!(host.pid(), None);
    host.session_ended();
    assert!(host.available());
    assert_eq!(host.crashes(), 0);
    assert!(
        host.send(&file(), &session()).is_ok(),
        "the next session starts a helper"
    );
    println!("test three_crashes_stop_the_consoles_helpers_until_its_session_ends ... ok");
}

fn each_reply_that_fails_a_check_fails_the_request_as_a_crash() {
    let dir = scratch("checks");
    for role in [
        "lie-id",
        "lie-unsealed",
        "lie-future-write",
        "lie-size",
        "lie-big",
        "lie-fd",
        "lie-ignored",
        "lie-frames",
        "lie-no-frames",
        "old-hello",
        "pooled-unsealed",
        "no-hello",
    ] {
        let mut host = host(&dir, role);
        assert_eq!(ask(&mut host, &file()), Reply::Failed, "{role}");
        assert_eq!(host.crashes(), 1, "{role}");
        assert!(!host.busy(), "{role}");
    }
    // a pooled file sealed against shrinking and growing is read
    let mut host = host(&dir, "pooled");
    let reply = ask(&mut host, &file());
    assert_eq!(bytes(&reply), Some((2, 2, vec![0x10; 16])));
    // and a discard is answered with nothing
    let discard = Request {
        discard: true,
        min: 0,
        pixels: None,
        ..raw(Medium::TempFile(b"/tmp/tty-graphics-protocol-x".to_vec()))
    };
    assert_eq!(ask(&mut host, &discard), Reply::Ok(Payload::Discarded));
    assert_eq!(host.crashes(), 0);
    println!("test each_reply_that_fails_a_check_fails_the_request_as_a_crash ... ok");
}

fn a_request_no_account_may_read_starts_no_helper() {
    let dir = scratch("refused");
    let mut host = host(&dir, "answer");
    let other = Session {
        child: None,
        pty_owner: Ok(me() + 1),
    };
    assert_eq!(host.send(&file(), &other), Err(Reply::Unreadable));
    assert_eq!(host.pid(), None);
    // more bytes needed than the budget is answered without the helper
    let poor = Request {
        largest_bytes: 11,
        ..file()
    };
    assert_eq!(host.send(&poor, &session()), Err(Reply::OverBudget));
    assert_eq!(host.pid(), None);
    // and with no program at all
    let mut none = ImageHost::new(None, None);
    assert!(!none.available());
    assert_eq!(none.send(&file(), &session()), Err(Reply::Unreadable));
    println!("test a_request_no_account_may_read_starts_no_helper ... ok");
}

fn a_session_that_ends_drops_its_request_and_its_helper() {
    let dir = scratch("ended");
    let mut host = host(&dir, "hang");
    host.send(&file(), &session()).unwrap();
    let helper = host.pid().unwrap();
    host.session_ended();
    assert!(!host.busy());
    assert_eq!(host.pid(), None);
    for _ in 0..1000 {
        if gone(helper) {
            break;
        }
        let _ = rustix::event::poll(
            &mut [],
            Some(&Timespec {
                tv_sec: 0,
                tv_nsec: 10_000_000,
            }),
        );
    }
    assert!(gone(helper));
    println!("test a_session_that_ends_drops_its_request_and_its_helper ... ok");
}

/// The program is opened above descriptor 3 even while 3 is free, since
/// the child puts its socket there before it starts the program. This
/// binary runs again with descriptor 3 closed, opens a stand-in and asks
/// it for a picture.
fn the_program_never_lies_on_the_childs_socket_descriptor() {
    let mut again = std::process::Command::new(std::env::current_exe().unwrap());
    again.arg("--fd-three");
    #[expect(unsafe_code, reason = "closing descriptor 3 between fork and exec")]
    // SAFETY: close(2) touches no memory; the child's descriptor 3, if it
    // has one, is its own copy, which nothing in the child uses.
    unsafe {
        std::os::unix::process::CommandExt::pre_exec(&mut again, || {
            libc::close(3);
            Ok(())
        });
    }
    let status = again.status().unwrap();
    assert!(status.success(), "{status}");
    println!("test the_program_never_lies_on_the_childs_socket_descriptor ... ok");
}

/// The run with descriptor 3 free and stdin closed, so the program's
/// first descriptor takes 0 and its move above stdio could land on 3.
fn with_three_free() -> ! {
    let run = RunDir;
    let dir = scratch("three");
    let path = dir.join("vtium-image");
    script::executable_copy(&std::env::current_exe().unwrap(), &path);
    let probe = std::fs::File::open("/dev/null").unwrap();
    assert_eq!(
        std::os::fd::AsRawFd::as_raw_fd(&probe),
        3,
        "descriptor 3 is free"
    );
    drop(probe);
    #[expect(
        unsafe_code,
        reason = "freeing descriptor 0 so the program's open takes it"
    )]
    // SAFETY: nothing in this run reads stdin, and std's handle to it is
    // never used after this.
    unsafe {
        libc::close(0);
    }
    let program = Program::open_with(&path, vec!["--stand-in".into(), "answer".into()]).unwrap();
    let mut host = ImageHost::new(Some(program), Some(dir));
    let reply = ask(&mut host, &file());
    assert!(matches!(reply, Reply::Ok(_)), "{reply:?}");
    drop(host);
    drop(run);
    std::process::exit(0);
}

/// Waits, at most ten seconds, until the helper `pid` has exited and
/// waits to be reaped.
fn until_exited(pid: u32) {
    for _ in 0..1000 {
        let state = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        if state.contains(") Z ") {
            return;
        }
        let _ = rustix::event::poll(
            &mut [],
            Some(&Timespec {
                tv_sec: 0,
                tv_nsec: 10_000_000,
            }),
        );
    }
    panic!("helper {pid} has not exited in ten seconds");
}

/// A helper that has exited on its own with status 0, as one does after
/// its idle interval, is replaced at the next request, and no crash is
/// counted; nor is one when the loop reads its closed socket.
fn a_helper_that_exited_idle_is_replaced_at_the_next_request() {
    let dir = scratch("idle");
    let mut host = host(&dir, "once");
    assert!(matches!(ask(&mut host, &file()), Reply::Ok(_)));
    let first = host.pid().unwrap();
    until_exited(first);
    assert!(matches!(ask(&mut host, &file()), Reply::Ok(_)));
    assert_ne!(host.pid().unwrap(), first);
    assert!(gone(first), "the exited helper is reaped");
    assert_eq!(host.crashes(), 0);
    let second = host.pid().unwrap();
    until_exited(second);
    assert_eq!(host.readable(), None, "nothing was asked of it");
    assert!(gone(second), "the exited helper is reaped");
    assert_eq!(host.crashes(), 0);
    println!("test a_helper_that_exited_idle_is_replaced_at_the_next_request ... ok");
}

/// A helper that answers and then exits with another status than 0, as
/// the real helper does when its worker is killed by a signal after its
/// outcome is in, counts a crash once the host finds it gone: at the next
/// request, or when the loop reads its closed socket. Otherwise a hostile
/// picture that crashed the worker just after its outcome could retry
/// without bound.
fn a_helper_that_fails_after_its_reply_counts_a_crash() {
    let dir = scratch("after");
    let mut at_next = host(&dir, "once-fail");
    assert!(matches!(ask(&mut at_next, &file()), Reply::Ok(_)));
    let first = at_next.pid().unwrap();
    until_exited(first);
    assert_eq!(at_next.crashes(), 0, "the exit is not seen yet");
    assert!(matches!(ask(&mut at_next, &file()), Reply::Ok(_)));
    assert!(gone(first), "the failed helper is reaped");
    assert_eq!(at_next.crashes(), 1, "seen at the next request");

    let mut on_close = host(&dir, "once-fail");
    assert!(matches!(ask(&mut on_close, &file()), Reply::Ok(_)));
    let helper = on_close.pid().unwrap();
    until_exited(helper);
    assert_eq!(on_close.readable(), None);
    assert!(gone(helper), "the failed helper is reaped");
    assert_eq!(on_close.crashes(), 1, "seen when its socket closes");
    assert_eq!(on_close.pid(), None);
    println!("test a_helper_that_fails_after_its_reply_counts_a_crash ... ok");
}

/// Waits, at most ten seconds, until the helper `pid` is killed and
/// reaped, which the host may do on a thread of its own.
fn until_gone(pid: u32) {
    for _ in 0..1000 {
        if gone(pid) {
            return;
        }
        let _ = rustix::event::poll(
            &mut [],
            Some(&Timespec {
                tv_sec: 0,
                tv_nsec: 10_000_000,
            }),
        );
    }
    panic!("helper {pid} is not killed and reaped in ten seconds");
}

/// A helper whose reply says it ends, as the real helper's does after a
/// decoder panicked on the file, is stopped as soon as the reply is read,
/// whether it has exited by then or not, and counts no crash. The next
/// request starts a new helper and is answered, so none is lost to the
/// helper that is ending.
fn a_helper_whose_reply_says_it_ends_is_replaced_and_no_request_is_lost() {
    for role in ["ends", "ends-exit"] {
        let dir = scratch(role);
        let mut host = host(&dir, role);
        let mut helpers = Vec::new();
        for n in 1..=3 {
            host.send(&file(), &session()).unwrap();
            helpers.push(host.pid().unwrap());
            let reply = wait(&mut host);
            assert!(
                matches!(reply, Some(Reply::Ok(_))),
                "{role}, request {n}: {reply:?}"
            );
            assert_eq!(
                host.pid(),
                None,
                "{role}, request {n}: the helper is stopped"
            );
            assert!(!host.busy(), "{role}, request {n}");
            assert_eq!(host.crashes(), 0, "{role}, request {n}");
        }
        let distinct: std::collections::BTreeSet<u32> = helpers.iter().copied().collect();
        assert_eq!(distinct.len(), 3, "{role}: a new helper for each request");
        for pid in helpers {
            until_gone(pid);
        }
        assert!(host.available(), "{role}");
    }
    println!("test a_helper_whose_reply_says_it_ends_is_replaced_and_no_request_is_lost ... ok");
}

/// A helper that idles out just as a request goes out exits 0 with the
/// request unread: the request fails, and no crash is counted, since an
/// honest helper exits 0 only before it reads a request. One that exits
/// with another status while a request is out counts a crash.
fn a_helper_that_idles_out_as_a_request_goes_out_counts_no_crash() {
    let dir = scratch("idle-race");
    let mut idle = host(&dir, "idle");
    for n in 1..=3 {
        assert_eq!(ask(&mut idle, &file()), Reply::Failed, "request {n}");
        assert_eq!(idle.crashes(), 0, "after request {n}");
        assert_eq!(idle.pid(), None, "the helper is reaped");
    }
    assert!(idle.available());
    let mut failed = host(&dir, "crash");
    assert_eq!(ask(&mut failed, &file()), Reply::Failed);
    assert_eq!(failed.crashes(), 1);
    println!("test a_helper_that_idles_out_as_a_request_goes_out_counts_no_crash ... ok");
}

fn a_program_others_may_change_is_refused() {
    let dir = scratch("program");
    let path = dir.join("vtium-image");
    script::executable_copy(&std::env::current_exe().unwrap(), &path);
    std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o757)).unwrap();
    let why = Program::open(&path).unwrap_err();
    assert!(
        why.contains("may be written by its group or by others"),
        "{why}"
    );
    let why = Program::open(Path::new("relative/vtium-image")).unwrap_err();
    assert!(why.contains("not absolute"), "{why}");
    println!("test a_program_others_may_change_is_refused ... ok");
}

/// The kitty handler's context over one store, for the one-copy case: it
/// keeps the request the handler makes and the replies it writes, and
/// edits the store over a screen of four fixed lines.
struct Console {
    store: vtium_image::Store,
    screen: Vec<vtium_image::LineKey>,
    requests: Vec<Request>,
    replies: Vec<u8>,
}

impl vtium_image::Context for Console {
    fn store(&self) -> &vtium_image::Store {
        &self.store
    }

    fn edit_store(&mut self, f: &mut dyn FnMut(&mut vtium_image::Edit<'_>)) {
        let screens = vtium_image::Screens {
            main: vtium_image::Rows {
                screen: &self.screen,
                above: &[],
            },
            alt: vtium_image::Rows::default(),
        };
        f(&mut vtium_image::Edit::new(&mut self.store, screens, 12));
        self.store.settle_event(screens);
    }

    fn helper(&self) -> bool {
        true
    }

    fn request(&mut self, request: Request) {
        self.requests.push(request);
    }

    fn cell_size(&self) -> (u32, u32) {
        self.store.cell()
    }

    fn grid(&self) -> (usize, usize) {
        (12, 4)
    }

    fn cursor(&self) -> (usize, usize) {
        (0, 0)
    }

    fn move_cursor(&mut self, _: usize, _: usize) {}

    fn margins(&self) -> vtium_image::Margins {
        vtium_image::Margins {
            top: 0,
            bottom: 3,
            left: 0,
            right: 11,
        }
    }

    fn index(&mut self, _: usize) {}

    fn scroll_up(&mut self, _: usize) {}

    fn sixel(&self) -> vtium_image::SixelState {
        vtium_image::SixelState {
            display: false,
            private_registers: true,
            cursor_right: false,
            registers: 1024,
        }
    }

    fn reply(&mut self, _: vtium_image::ReplyKind, bytes: &[u8]) {
        self.replies.extend_from_slice(bytes);
    }

    fn switches(&self) -> vtium_image::Switches {
        vtium_image::Switches {
            sixel: false,
            kitty: true,
            iterm2: false,
        }
    }

    fn limits(&self) -> vtium_image::Limits {
        vtium_image::Limits::default()
    }

    fn add_work(&mut self, _: u64) {}
}

/// Sends a kitty transmission of a 256 by 256 RGBA picture from the file
/// `/x`, image id `id`, through `kitty`, and returns the request it makes.
fn transmit(kitty: &mut vtium_image::Kitty, console: &mut Console, id: u32) -> Request {
    use vtium_image::Handler;
    kitty.start(console, vtium_image::Intro::String);
    let keys = format!("a=t,t=f,f=32,s=256,v=256,i={id};L3g=");
    kitty.feed_some(console, keys.as_bytes(), u64::MAX);
    kitty.finish(console);
    console.requests.pop().expect("a request for the helper")
}

fn a_reply_is_copied_once_into_a_buffer_the_budget_granted_first() {
    use vtium_image::Handler;
    let dir = scratch("one-copy");
    let mut host = host(&dir, "answer");
    let mut kitty = vtium_image::Kitty::default();
    let mut store = vtium_image::Store::new();
    store.set_limit(1 << 22);
    let mut console = Console {
        store,
        screen: (0..4).map(vtium_image::LineKey::new).collect(),
        requests: Vec::new(),
        replies: Vec::new(),
    };
    let order = Ordering::Relaxed;
    // the helper's reply, and the handler's copy of it into the store:
    // the picture's bytes come into memory the console holds once, into
    // the buffer the handler reserved
    let request = transmit(&mut kitty, &mut console, 1);
    host.send(&request, &session()).unwrap();
    BIGS.store(0, order);
    let reply = wait(&mut host).expect("a reply in ten seconds");
    kitty.decoded(&mut console, reply);
    assert_eq!(BIGS.load(order), 1, "the picture's bytes were copied once");
    assert_eq!(
        String::from_utf8_lossy(&console.replies),
        "\x1b_Gi=1;OK\x1b\\"
    );
    assert_eq!(console.store.image_count(), 1);
    // the budget, lowered while the request is out, refuses the next
    // picture before any buffer of its size is made
    console.replies.clear();
    let request = transmit(&mut kitty, &mut console, 2);
    host.send(&request, &session()).unwrap();
    console.store.set_limit(1 << 10);
    BIGS.store(0, order);
    let reply = wait(&mut host).expect("a reply in ten seconds");
    kitty.decoded(&mut console, reply);
    assert_eq!(BIGS.load(order), 0, "the refusal came before any copy");
    assert_eq!(
        String::from_utf8_lossy(&console.replies),
        "\x1b_Gi=2;ENOSPC:image storage is full\x1b\\"
    );
    println!("test a_reply_is_copied_once_into_a_buffer_the_budget_granted_first ... ok");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `--list --format terse` lists this binary as one test named main,
    // the way libtest lists a test, so that cargo-nextest finds the binary
    // and runs it whole. No test is ignored, so the list of ignored tests
    // is empty.
    if args.iter().any(|a| a == "--list") {
        if !args.iter().any(|a| a == "--ignored") {
            println!("main: test");
        }
        return;
    }
    if args.first().map(String::as_str) == Some("--fd-three") {
        with_three_free();
    }
    if args.first().map(String::as_str) == Some("--stand-in") {
        let role = args.get(1).cloned().unwrap_or_default();
        let tmpdir = args.iter().find_map(|a| a.strip_prefix("--tmpdir="));
        stand_in(&role, tmpdir);
    }
    let run = RunDir;
    the_program_never_lies_on_the_childs_socket_descriptor();
    the_child_starts_alone_as_the_account_with_its_cap_and_nothing_else();
    every_helper_starts_from_the_program_opened_at_start();
    a_stop_kills_the_helpers_group_and_counts_no_crash();
    three_crashes_stop_the_consoles_helpers_until_its_session_ends();
    each_reply_that_fails_a_check_fails_the_request_as_a_crash();
    a_reply_is_copied_once_into_a_buffer_the_budget_granted_first();
    a_request_no_account_may_read_starts_no_helper();
    a_session_that_ends_drops_its_request_and_its_helper();
    a_helper_that_exited_idle_is_replaced_at_the_next_request();
    a_helper_that_fails_after_its_reply_counts_a_crash();
    a_helper_that_idles_out_as_a_request_goes_out_counts_no_crash();
    a_helper_whose_reply_says_it_ends_is_replaced_and_no_request_is_lost();
    a_program_others_may_change_is_refused();
    drop(run);
}
