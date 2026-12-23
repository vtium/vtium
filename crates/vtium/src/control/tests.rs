//! The control socket against real sockets in a scratch directory, a loop
//! that turns only when a test dispatches it, and a stand-in for `/proc`
//! where a test needs another user's processes.

use std::thread;

use vtium_platform::event_loop::Loop;

use super::*;
use crate::app::reload::Refused;
use crate::scratch::Scratch;

/// How long a test lets the loop wait for a packet that a test has sent
/// already, so a lost packet fails the test instead of hanging it.
const BOUND: Duration = Duration::from_secs(10);

/// A listener on `dir`'s control socket in a loop of its own, allowing
/// whoever `who` allows.
struct Served {
    lp: Loop<()>,
    listener: Listener,
    who: Who,
    path: PathBuf,
}

impl Served {
    fn new(dir: &Path, who: Who) -> Served {
        let path = dir.join("control");
        let lp: Loop<()> = Loop::new().unwrap();
        let listener = Listener::watch(bind_at(&path).unwrap(), &lp.handle()).unwrap();
        Served {
            lp,
            listener,
            who,
            path,
        }
    }

    /// Turns the loop once, waiting at most [`BOUND`] for a source.
    fn turn(&mut self) {
        self.lp.dispatch(Some(BOUND), &mut ()).unwrap();
    }

    /// Turns the loop without waiting.
    fn poll(&mut self) {
        self.lp.dispatch(Some(Duration::ZERO), &mut ()).unwrap();
    }

    /// The requests to reload taken since the last call.
    fn reloads(&self) -> Vec<Asked> {
        self.listener
            .requests(&self.who, &[])
            .into_iter()
            .filter(|(request, _)| *request == Request::Reload)
            .map(|(_, asked)| asked)
            .collect()
    }

    /// A connection to the socket, as `vtium reload` makes one.
    fn connect(&self) -> OwnedFd {
        let conn = seqpacket(SocketFlags::CLOEXEC).unwrap();
        connect(&conn, &SocketAddrUnix::new(&self.path).unwrap()).unwrap();
        sockopt::set_socket_timeout(&conn, sockopt::Timeout::Recv, Some(BOUND)).unwrap();
        conn
    }
}

/// Who may ask a vtium that runs as this test's user, with no user on a
/// console.
fn me() -> Who {
    Who::with(
        rustix::process::geteuid().as_raw(),
        Path::new("/nonexistent"),
    )
}

/// Who may ask a vtium that runs as a user other than this test's, so the
/// test's own connection speaks for a user it refuses, unless the user is
/// root.
fn someone_else() -> Who {
    let uid = rustix::process::geteuid().as_raw();
    Who::with(uid.wrapping_add(1), Path::new("/nonexistent"))
}

/// The next packet on `conn`, as text; empty once the peer has closed.
fn heard(conn: &OwnedFd) -> String {
    let mut bytes = [0_u8; 256];
    // A receive with a timeout is not restarted after a signal that a
    // handler takes, and other tests in this process take signals, so an
    // interrupted receive is made again, as `ask` makes it.
    let got = loop {
        match recv(conn, &mut bytes, RecvFlags::empty()) {
            Err(Errno::INTR) => {}
            got => break got.unwrap().0,
        }
    };
    String::from_utf8_lossy(&bytes[..got]).into_owned()
}

// A request to reload from the user vtium runs as is taken, and its
// connection waits for the reload's answer, which reaches the asker once
// it is given.
#[test]
fn a_request_to_reload_from_an_allowed_user_is_answered_once_the_reload_has_applied() {
    let dir = Scratch::new("control-allowed");
    let mut served = Served::new(&dir, me());
    let conn = served.connect();
    send(&conn, b"reload", SendFlags::empty()).unwrap();
    served.turn();
    let mut asked = served.reloads();
    assert_eq!(asked.len(), 1);
    assert_eq!(served.reloads().len(), 0, "a request taken twice");
    let line = answer(&Ok(vec![(Waits::NextSession, "login".to_owned())]));
    asked.pop().unwrap().answer(&line);
    assert_eq!(heard(&conn), "ok next-session=login");
}

// A request from a user who is neither root, vtium's own user nor logged
// in on one of its consoles gets `error not-allowed`, and no reload is
// asked for. The test's user is that other user here, unless it is root,
// whom vtium always takes.
#[test]
fn a_refused_user_gets_not_allowed_and_nothing_reloads() {
    if rustix::process::geteuid().is_root() {
        eprintln!("the test runs as root, whom vtium always takes, so it refuses no one");
        return;
    }
    let dir = Scratch::new("control-refused");
    let mut served = Served::new(&dir, someone_else());
    let conn = served.connect();
    send(&conn, b"reload", SendFlags::empty()).unwrap();
    served.turn();
    assert_eq!(served.reloads().len(), 0, "a refused user's reload");
    assert_eq!(heard(&conn), "error not-allowed");
    // a request vtium does not know gets the same refusal, so a refused
    // user learns nothing of what vtium takes
    let conn = served.connect();
    send(&conn, b"frobnicate", SendFlags::empty()).unwrap();
    served.turn();
    assert_eq!(served.reloads().len(), 0);
    assert_eq!(heard(&conn), "error not-allowed");
}

// Requests that are not `reload` get `error unknown-request`: a word
// vtium does not know, a packet past the longest request, bytes that are
// not text, and a second line. vtium goes on serving after each, and the
// next `reload` is taken, with a line's end after it.
#[test]
fn a_malformed_request_gets_its_code_and_the_listener_keeps_serving() {
    let dir = Scratch::new("control-malformed");
    let mut served = Served::new(&dir, me());
    let long = [b'r'; REQUEST_MAX + 1];
    let cases: [&[u8]; 5] = [
        b"frobnicate",
        &long,
        b"rel\xffoad",
        b"reload\nreload",
        b"reload now",
    ];
    for bytes in cases {
        let conn = served.connect();
        send(&conn, bytes, SendFlags::empty()).unwrap();
        served.turn();
        assert_eq!(served.reloads().len(), 0, "{bytes:?}");
        assert_eq!(heard(&conn), "error unknown-request", "{bytes:?}");
    }
    let conn = served.connect();
    send(&conn, b"reload\n", SendFlags::empty()).unwrap();
    served.turn();
    assert_eq!(served.reloads().len(), 1);
}

// A connection that sends its request only after vtium took it is read
// when the request comes. A peer that connects and closes, or sends
// nothing, asks for nothing, and past the most such silent connections
// the one that waited longest is closed, so silent peers cannot keep a
// request out.
#[test]
fn a_request_that_comes_late_is_read_and_silent_connections_cannot_crowd_one_out() {
    let dir = Scratch::new("control-late");
    let mut served = Served::new(&dir, me());
    let late = served.connect();
    served.turn();
    assert_eq!(served.reloads().len(), 0);
    send(&late, b"reload", SendFlags::empty()).unwrap();
    served.turn();
    assert_eq!(served.reloads().len(), 1, "the late request");

    let closed = served.connect();
    drop(closed);
    served.turn();
    let silent: Vec<OwnedFd> = (0..=SILENT_MAX).map(|_| served.connect()).collect();
    served.turn();
    served.poll();
    assert_eq!(served.reloads().len(), 0);
    assert_eq!(
        heard(&silent[0]),
        "",
        "the oldest silent connection was not closed"
    );
    for conn in &silent[1..] {
        let mut bytes = [0_u8; 8];
        assert_eq!(
            recv(conn, &mut bytes, RecvFlags::DONTWAIT).map(|(n, _)| n),
            Err(Errno::AGAIN),
            "a newer silent connection was closed"
        );
    }
    let conn = served.connect();
    send(&conn, b"reload", SendFlags::empty()).unwrap();
    served.turn();
    assert_eq!(
        served.reloads().len(),
        1,
        "the request past the silent ones"
    );
}

// A socket that a crashed vtium left is replaced, so a new vtium listens
// there and answers, and so is anything else that stood at the path. A
// socket where a vtium still answers is kept, and the second bind fails.
#[test]
fn a_stale_socket_is_replaced_and_a_live_one_is_kept() {
    let dir = Scratch::new("control-stale");
    let path = dir.join("control");
    // A crash leaves the file behind with nothing listening.
    stop_listening(bind_at(&path).unwrap());
    assert!(path.exists());
    let mut served = Served::new(&dir, me());
    let conn = served.connect();
    send(&conn, b"reload", SendFlags::empty()).unwrap();
    served.turn();
    assert_eq!(served.reloads().len(), 1, "the new vtium does not answer");

    let live = bind_at(&path).map(|_| ());
    assert_eq!(live.map_err(|e| e.kind()), Err(io::ErrorKind::AddrInUse));
    // the live vtium still answers
    let conn = served.connect();
    send(&conn, b"reload", SendFlags::empty()).unwrap();
    served.turn();
    assert_eq!(served.reloads().len(), 1);

    let other = Scratch::new("control-file");
    let path = other.join("control");
    std::fs::write(&path, "not a socket").unwrap();
    let _socket = bind_at(&path).unwrap();
    let conn = seqpacket(SocketFlags::CLOEXEC).unwrap();
    connect(&conn, &SocketAddrUnix::new(&path).unwrap()).unwrap();
    let names: Vec<OsString> = std::fs::read_dir(&*other)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, [OsString::from("control")], "a name left behind");
}

/// A stand-in /proc under `dir`, with the processes `procs`: each with its
/// id, its command's name, its controlling terminal's `tty_nr`, and its
/// real user.
fn fake_proc(dir: &Path, procs: &[(u32, &str, u32, u32)]) -> PathBuf {
    let proc = dir.join("proc");
    std::fs::create_dir_all(proc.join("self")).unwrap();
    for (pid, comm, tty, uid) in procs {
        let d = proc.join(pid.to_string());
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("stat"),
            format!("{pid} ({comm}) S 1 {pid} {pid} {tty} {pid} 4194560 0 0\n"),
        )
        .unwrap();
        std::fs::write(
            d.join("status"),
            format!("Name:\t{comm}\nUid:\t{uid}\t0\t0\t0\nGid:\t{uid}\t{uid}\t{uid}\t{uid}\n"),
        )
        .unwrap();
    }
    proc
}

/// The `tty_nr` of `/dev/pts/n`, as the kernel packs its major number,
/// 136, and its minor number, n.
fn pts_tty(n: u32) -> u32 {
    (n & 0xff) | (136 << 8) | ((n & !0xff) << 12)
}

// vtium takes requests from root, from its own user, and from a user who
// owns a process whose controlling terminal is one of its consoles' ptys.
// A user whose process is on another pty, a user with no process there,
// and a process owned by another user on a console's pty do not count.
#[test]
fn root_vtiums_own_user_and_a_user_on_one_of_its_consoles_may_ask() {
    let dir = Scratch::new("control-who");
    let proc = fake_proc(
        &dir,
        &[
            // a shell on pty 7, with a command's name that fools a reader
            // that splits at the first parenthesis
            (100, "sh) R 1 2 3 34823 (x", pts_tty(7), 1000),
            // a login on pty 300, whose minor number needs more than 8 bits
            (101, "bash", pts_tty(300), 1001),
            // a process on the VT itself, which is no console's pty
            (102, "agetty", 4 << 8 | 2, 1002),
            // no controlling terminal
            (103, "sleep", 0, 1003),
        ],
    );
    let who = Who::with(500, &proc);
    assert!(who.allows(0, &[]), "root");
    assert!(who.allows(500, &[]), "vtium's own user");
    assert!(who.allows(1000, &[7]), "a user on a console");
    assert!(who.allows(1001, &[300]), "a user on a console past pty 255");
    assert!(!who.allows(1000, &[8]), "a user on another pty");
    assert!(!who.allows(1002, &[2]), "a user on a VT");
    assert!(!who.allows(1003, &[0, 7]), "a user with no terminal");
    assert!(
        !who.allows(1001, &[7]),
        "another user's process on a console"
    );
    assert!(!who.allows(4242, &[7, 300]), "a user with no process");

    // the number of a real pty, as the console reads it from its master
    let master =
        rustix::pty::openpt(rustix::pty::OpenptFlags::RDWR | rustix::pty::OpenptFlags::NOCTTY)
            .unwrap();
    rustix::pty::grantpt(&master).unwrap();
    rustix::pty::unlockpt(&master).unwrap();
    let name = rustix::pty::ptsname(&master, Vec::new()).unwrap();
    let n: u32 = name
        .to_str()
        .unwrap()
        .strip_prefix("/dev/pts/")
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(pts_number(master.as_fd()), Some(n));
}

// `ok` lists the keys that wait for each console's next session, then
// those that wait for a restart, then the heads kept for their sessions,
// whatever order the reload found them in; a file that does not apply
// answers `error not-applied` and its reason.
#[test]
fn the_answer_is_ok_with_the_keys_that_wait_or_the_reason() {
    let waits = [
        (Waits::SessionsEnd, "desk"),
        (Waits::Restart, "cluster-width"),
        (Waits::NextSession, "login"),
        (Waits::NextSession, "term"),
    ]
    .map(|(w, k)| (w, k.to_owned()))
    .to_vec();
    assert_eq!(
        answer(&Ok(waits)),
        "ok next-session=login next-session=term restart=cluster-width sessions-end=head:desk"
    );
    assert_eq!(answer(&Ok(Vec::new())), "ok");
    for (why, code) in [
        (Refused::Invalid, "invalid"),
        (Refused::Untrusted, "untrusted"),
        (Refused::Missing, "missing"),
        (Refused::ClosedPolicy, "closed-policy"),
    ] {
        assert_eq!(answer(&Err(why)), format!("error not-applied {code}"));
    }
}

// `vtium reload` says each answer in sentences, and only `ok` counts as
// applied.
#[test]
fn vtium_reload_says_each_answer_in_words() {
    let (lines, ok) = said(
        5,
        "ok next-session=login restart=cluster-width sessions-end=head:desk later=x",
    );
    assert!(ok);
    assert_eq!(
        lines.lines().collect::<Vec<_>>(),
        [
            words::reloaded(5),
            words::waits_for_next_session("login"),
            words::waits_for_restart("cluster-width"),
            words::waits_for_sessions_end("desk"),
            words::also_said("later=x"),
        ]
    );
    for (answer, want) in [
        ("error not-allowed", words::not_allowed(5)),
        ("error not-applied invalid", words::invalid(5)),
        ("error not-applied untrusted", words::untrusted(5)),
        ("error not-applied missing", words::missing(5)),
        ("error not-applied closed-policy", words::closed_policy(5)),
        ("error trial-running", words::trial_running(5)),
        ("error unknown-request", words::unknown_request(5)),
        (
            "error no-such-thing",
            words::answered(5, "error no-such-thing"),
        ),
        ("okay", words::answered(5, "okay")),
        ("kept", words::kept(5)),
        ("error no-candidate", words::no_candidate(5)),
        ("error candidate-invalid", words::candidate_invalid(5)),
        ("runs", words::runs(5)),
        ("error no-supervisor", words::no_supervisor(5)),
        ("error no-session", words::no_session(5)),
        ("error closes-policy", words::closes_policy(5)),
        ("error reverted", words::reverted(5)),
    ] {
        assert_eq!(said(5, answer), (want, false), "{answer}");
    }
}

// Each answer the control socket's protocol knows has a sentence of its
// own in vtium reload, and none is shown as it came.
#[test]
fn vtium_reload_has_a_sentence_for_each_answer_the_protocol_knows() {
    for answer in vtium_settings::control::ANSWERS {
        let (line, _) = said(5, answer);
        assert_ne!(line, words::answered(5, answer), "{answer}");
    }
}

// `vtium reload --vt N` takes the VT as the unit's `--vt=%I` gives it,
// and refuses words it does not take.
#[test]
fn vtium_reload_takes_the_vt_in_each_form() {
    let words = |w: &[&str]| -> Vec<OsString> { w.iter().map(OsString::from).collect() };
    assert_eq!(
        parse(&words(&["reload", "--vt=tty5"])),
        Some(Ok(Parsed::Run(5)))
    );
    assert_eq!(
        parse(&words(&["reload", "--vt", "7"])),
        Some(Ok(Parsed::Run(7)))
    );
    assert_eq!(parse(&words(&["reload", "--help"])), Some(Ok(Parsed::Help)));
    assert!(matches!(parse(&words(&["reload"])), Some(Err(_))));
    assert!(matches!(
        parse(&words(&["reload", "--vt=64"])),
        Some(Err(_))
    ));
    assert!(matches!(
        parse(&words(&["reload", "--vt=1", "--vt=2"])),
        Some(Err(_))
    ));
    assert!(matches!(parse(&words(&["reload", "--now"])), Some(Err(_))));
    assert_eq!(parse(&words(&["blank", "--vt=5"])), None);
}

/// Serves one connection on `path` from a thread: reads the request,
/// which must be `reload`, and answers `answer`, or closes the connection
/// with no answer when it is `None`.
fn answering(path: &Path, answer: Option<&'static str>) -> thread::JoinHandle<()> {
    let socket = bind_at(path).unwrap();
    rustix::io::ioctl_fionbio(&socket, false).unwrap();
    thread::spawn(move || {
        let conn = accept_with(&socket, SocketFlags::CLOEXEC).unwrap();
        let mut bytes = [0_u8; 64];
        let (got, _) = recv(&conn, &mut bytes, RecvFlags::empty()).unwrap();
        assert_eq!(&bytes[..got], b"reload");
        if let Some(answer) = answer {
            send(&conn, answer.as_bytes(), SendFlags::empty()).unwrap();
        }
        stop_listening(socket);
    })
}

/// Ends `socket`'s listening as the end of its process would, so a connect
/// to it is refused from here on. Dropping the descriptor alone leaves the
/// socket listening while a child that another test forks still holds a
/// copy of it, until that child execs or exits, and the next bind at the
/// same path would then find a vtium answering there.
fn stop_listening(socket: OwnedFd) {
    rustix::net::shutdown(&socket, rustix::net::Shutdown::Both).unwrap();
}

// `vtium reload` exits 0 when the console answers `ok`, and 1 when it
// refuses, when the file does not apply, when no console listens on the
// VT, and when the console closes the connection without an answer.
#[test]
fn vtium_reloads_exit_status_follows_the_answer() {
    let dir = Scratch::new("control-run");
    let path = dir.join("control");
    for (answer, status) in [
        (Some("ok restart=cluster-width"), 0),
        (Some("error not-allowed"), 1),
        (Some("error not-applied invalid"), 1),
        (None, 1),
    ] {
        let server = answering(&path, answer);
        assert_eq!(run(&path, 5, BOUND), status, "{answer:?}");
        server.join().unwrap();
    }
    let server = answering(&path, None);
    assert!(matches!(
        ask(&path, &Request::Reload, BOUND),
        Err(Unanswered::Closed)
    ));
    server.join().unwrap();
    assert!(matches!(
        ask(&path, &Request::Reload, BOUND),
        Err(Unanswered::NoSocket)
    ));
    // a console that keeps the connection and never answers
    let server = bind_at(&path).unwrap();
    rustix::io::ioctl_fionbio(&server, false).unwrap();
    let conn = thread::spawn(move || accept_with(&server, SocketFlags::CLOEXEC).unwrap());
    let late = ask(&path, &Request::Reload, Duration::from_millis(1));
    let _held = conn.join().unwrap();
    assert!(matches!(late, Err(Unanswered::Late)), "{late:?}");
    assert_eq!(run(&dir.join("gone"), 5, BOUND), 1);
}

/// What [`past_the_end`] finds where the reads give `reads` in turn, and
/// how many of them it made.
fn found(reads: &[rustix::io::Result<usize>]) -> (rustix::io::Result<usize>, usize) {
    let mut made = 0;
    let got = past_the_end(&mut || {
        let read = reads[made];
        made = made.saturating_add(1);
        read
    });
    (got, made)
}

// A client's last packet, which Linux can report behind the end when the
// client sends it and closes at once, or behind the reset that a close
// with vtium's packets unread leaves, or behind both, is still read; and
// so is vtium's answer to `ask`. An end with no packet behind it stays the
// end it was.
#[test]
fn a_packet_queued_in_front_of_the_end_is_read() {
    let reset = Err(Errno::CONNRESET);
    assert_eq!(found(&[Ok(0), Ok(6)]), (Ok(6), 2));
    assert_eq!(found(&[reset, Ok(6)]), (Ok(6), 2));
    assert_eq!(found(&[Ok(0), reset, Ok(6)]), (Ok(6), 3));
    assert_eq!(found(&[Ok(6)]), (Ok(6), 1));
    assert_eq!(found(&[Err(Errno::AGAIN)]), (Err(Errno::AGAIN), 1));
    assert_eq!(found(&[Ok(0), Ok(0)]), (Ok(0), 2));
    assert_eq!(found(&[Ok(0), reset, Ok(0)]), (Ok(0), 3));
    assert_eq!(found(&[reset, Ok(0)]), (reset, 2));
}

// Over a real socket pair: a client that sends its request and closes
// with an answer of vtium's unread leaves a reset, which Linux reports in
// front of the request. The request is still read, and then the end.
#[test]
fn a_request_in_front_of_the_client_s_close_is_read() {
    let (vtium, client) = rustix::net::socketpair(
        rustix::net::AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    )
    .unwrap();
    send(&vtium, b"ok", SendFlags::empty()).unwrap();
    send(&client, b"reload", SendFlags::empty()).unwrap();
    drop(client);
    assert!(matches!(read(vtium.as_fd()), Read::Request(Some(_))));
    assert!(matches!(read(vtium.as_fd()), Read::Closed));
}
