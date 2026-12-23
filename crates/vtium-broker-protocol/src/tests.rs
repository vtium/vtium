use std::io::IoSlice;
use std::mem::MaybeUninit;
use std::os::fd::AsFd;

use rustix::net::{
    AddressFamily, SendAncillaryBuffer, SendAncillaryMessage, SendFlags, SocketFlags, SocketType,
};

use super::*;
use crate::words;

fn console() -> ConsoleRef {
    ConsoleRef {
        head: Head::new("main").unwrap(),
        console: 7,
    }
}

/// The longest head name vtium.conf allows, so each message is tried
/// at its largest.
fn long_console() -> ConsoleRef {
    ConsoleRef {
        head: Head::new(&"h".repeat(NAME_MAX)).unwrap(),
        console: u64::MAX,
    }
}

fn grid() -> Grid {
    Grid {
        cols: 80,
        rows: 25,
        cell_width: 8,
        cell_height: 16,
    }
}

/// Every request, at its largest.
fn requests() -> Vec<Request> {
    vec![
        Request::OpenDevice {
            device: u32::MAX,
            path: DevicePath::new(&format!("/dev/{}", "d".repeat(PATH_MAX - 5))).unwrap(),
        },
        Request::OpenDevice {
            device: 1,
            path: DevicePath::new("/dev/input/event12").unwrap(),
        },
        Request::CloseDevice { device: 3 },
        Request::TakeMaster { device: 4 },
        Request::DropMaster { device: 4 },
        Request::Released,
        Request::SwitchVt { vt: 1 },
        Request::SwitchVt { vt: VT_MAX },
        Request::RestoreVt,
        Request::OpenSession {
            console: long_console(),
            grid: Grid {
                cols: u16::MAX,
                rows: u16::MAX,
                cell_width: CELL_MAX,
                cell_height: CELL_MAX,
            },
            display: Display::Fbdev,
            truecolor: true,
        },
        Request::OpenSession {
            console: console(),
            grid: grid(),
            display: Display::Kms,
            truecolor: false,
        },
        Request::CloseSession {
            console: long_console(),
        },
        Request::Winch { console: console() },
        Request::StartHelper {
            helper: 9,
            kind: Helper::Image {
                console: long_console(),
                max_bytes: IMAGE_BYTES_MAX,
                largest_file: IMAGE_BYTES_MAX,
                file: true,
            },
        },
        Request::StartHelper {
            helper: 11,
            kind: Helper::Image {
                console: console(),
                max_bytes: 1,
                largest_file: 1,
                file: false,
            },
        },
        Request::StartHelper {
            helper: 10,
            kind: Helper::Font,
        },
        Request::StartHelper {
            helper: 12,
            kind: Helper::LoginPicture {
                head: long_console().head,
            },
        },
        Request::StopHelper { helper: 9 },
        Request::Power {
            key: PowerKey::Reboot,
        },
        Request::Power {
            key: PowerKey::PowerOff,
        },
        Request::Power {
            key: PowerKey::Suspend,
        },
        Request::Ready,
        Request::Reloaded(Reloaded::Applied {
            next_session: every_key(),
            restart: every_key(),
            sessions_end: SESSIONS_END_MAX,
        }),
        Request::Reloaded(Reloaded::Applied {
            next_session: KeySet::default(),
            restart: keys(&[0, 9, KEYS_MAX - 1]),
            sessions_end: 0,
        }),
        Request::SessionsEnd {
            head: long_console().head,
        },
        Request::SessionsEnd {
            head: Head::new("b").unwrap(),
        },
        Request::Reloaded(Reloaded::NotApplied(NotApplied::Invalid)),
        Request::Reloaded(Reloaded::NotApplied(NotApplied::Untrusted)),
        Request::Reloaded(Reloaded::NotApplied(NotApplied::Missing)),
        Request::Reloaded(Reloaded::NotApplied(NotApplied::ClosedPolicy)),
        Request::StartSessionProcess {
            console: long_console(),
        },
        Request::StartSessionProcess { console: console() },
        Request::TrialAnswer {
            trial: u32::MAX,
            answer: TrialAnswer::Ok {
                next_session: every_key(),
                restart: every_key(),
                sessions_end: SESSIONS_END_MAX,
            },
        },
        Request::TrialAnswer {
            trial: 1,
            answer: TrialAnswer::Ok {
                next_session: keys(&[3]),
                restart: KeySet::default(),
                sessions_end: 0,
            },
        },
        Request::TrialAnswer {
            trial: 2,
            answer: TrialAnswer::Kept,
        },
        Request::TrialAnswer {
            trial: 2,
            answer: TrialAnswer::Reverted,
        },
        Request::TrialAnswer {
            trial: 2,
            answer: TrialAnswer::TimedOut,
        },
        Request::TrialAnswer {
            trial: 3,
            answer: TrialAnswer::NotTried(NotTried::NoCandidate),
        },
        Request::TrialAnswer {
            trial: 3,
            answer: TrialAnswer::NotTried(NotTried::CandidateInvalid),
        },
        Request::TrialAnswer {
            trial: 3,
            answer: TrialAnswer::NotTried(NotTried::TrialRunning),
        },
        Request::TrialAnswer {
            trial: 3,
            answer: TrialAnswer::NotTried(NotTried::NoSupervisor),
        },
        Request::TrialAnswer {
            trial: 9,
            answer: TrialAnswer::NotTried(NotTried::Runs),
        },
        Request::TrialAnswer {
            trial: 3,
            answer: TrialAnswer::NotTried(NotTried::NoSession),
        },
        Request::TrialAnswer {
            trial: 3,
            answer: TrialAnswer::NotTried(NotTried::ClosesPolicy),
        },
        Request::StatePart { bytes: vec![b'{'] },
        Request::StatePart {
            bytes: vec![0xff; STATE_PART_MAX],
        },
        Request::StateEnd,
        Request::HeadActive {
            answer: HeadActive::Ok,
        },
        Request::HeadActive {
            answer: HeadActive::NoSuchHead,
        },
        Request::HeadActive {
            answer: HeadActive::Isolated,
        },
        Request::LookTrial { trial: 1 },
        Request::LookTrialEnd { trial: u32::MAX },
        Request::Identify {
            answer: Identified::Ok,
        },
        Request::Identify {
            answer: Identified::OsdOff,
        },
    ]
}

/// The set of the key numbers `numbers`.
fn keys(numbers: &[u16]) -> KeySet {
    let mut set = KeySet::default();
    for &n in numbers {
        assert!(set.insert(n), "{n}");
    }
    set
}

/// The set of every key number a set holds.
fn every_key() -> KeySet {
    let all: Vec<u16> = (0..KEYS_MAX).collect();
    keys(&all)
}

/// Every order, at its largest.
fn orders() -> Vec<Order> {
    vec![
        Order::Device {
            device: 2,
            opened: Ok(()),
        },
        Order::Device {
            device: u32::MAX,
            opened: Err(Errno(ERRNO_MAX)),
        },
        Order::Master {
            device: 2,
            taken: true,
        },
        Order::Master {
            device: 2,
            taken: false,
        },
        Order::Release,
        Order::Back,
        Order::Pty {
            console: long_console(),
            opened: Ok(()),
            master: true,
        },
        Order::Pty {
            console: console(),
            opened: Ok(()),
            master: false,
        },
        Order::Pty {
            console: console(),
            opened: Err(Errno(1)),
            master: false,
        },
        Order::Helper {
            helper: 9,
            started: Ok(()),
        },
        Order::Helper {
            helper: 9,
            started: Err(Errno(13)),
        },
        Order::SessionExit {
            console: long_console(),
            status: Status::Code(255),
        },
        Order::SessionExit {
            console: console(),
            status: Status::Signal(SIGNAL_MAX),
        },
        Order::HelperExit {
            helper: 9,
            status: Status::Code(0),
        },
        Order::HelperExit {
            helper: 9,
            status: Status::Signal(1),
        },
        Order::Blank,
        Order::Wake,
        Order::Stop,
        Order::Kmsg,
        Order::Font(KernelFont {
            width: FONT_WIDTH_MAX,
            height: FONT_HEIGHT_MAX,
            glyphs: FONT_GLYPHS_MAX,
            pairs: u16::MAX,
        }),
        Order::Font(KernelFont {
            width: 1,
            height: 1,
            glyphs: 1,
            pairs: 0,
        }),
        Order::Kept {
            console: long_console(),
        },
        Order::Kept {
            console: ConsoleRef {
                head: Head::new("a").unwrap(),
                console: 0,
            },
        },
        Order::KeptEnd,
        Order::Reload(ConfFile {
            bytes: CONF_BYTES_MAX,
        }),
        Order::Reload(ConfFile { bytes: 0 }),
        Order::SessionProcess {
            console: long_console(),
            started: Ok(()),
        },
        Order::SessionProcess {
            console: console(),
            started: Err(Errno(ERRNO_MAX)),
        },
        Order::SessionProcessEnd {
            console: long_console(),
            status: Status::Code(255),
        },
        Order::SessionProcessEnd {
            console: console(),
            status: Status::Signal(SIGNAL_MAX),
        },
        Order::Trial(Candidate {
            trial: u32::MAX,
            kind: TrialKind::Preview,
            conf: ConfFile {
                bytes: CONF_BYTES_MAX,
            },
            batch: true,
            session: Some(console()),
        }),
        Order::Trial(Candidate {
            trial: 1,
            kind: TrialKind::Trial,
            conf: ConfFile { bytes: 0 },
            batch: false,
            session: None,
        }),
        Order::GoBack,
        Order::Keep,
        Order::HeadActive {
            head: Head::new("desk").unwrap(),
        },
        Order::Identify,
        Order::LookTrial {
            trial: 1,
            allowed: true,
        },
        Order::LookTrial {
            trial: u32::MAX,
            allowed: false,
        },
    ]
}

/// Each request and each order encodes to [`SIZE`] bytes and decodes
/// back to itself, the largest of each kind included, so no kind's
/// fields run past the message's end.
#[test]
fn every_message_goes_round_and_comes_back_the_same() {
    for request in requests() {
        let bytes = request.encode();
        assert_eq!(Request::decode(&bytes), Ok(request.clone()), "{request:?}");
        assert!(
            Order::decode(&bytes).is_err(),
            "a request is never an order: {request:?}"
        );
    }
    for order in orders() {
        let bytes = order.encode();
        assert_eq!(Order::decode(&bytes), Ok(order.clone()), "{order:?}");
        assert!(
            Request::decode(&bytes).is_err(),
            "an order is never a request: {order:?}"
        );
    }
}

/// `bytes` with the little-endian `value` written at `at`.
fn with(bytes: [u8; SIZE], at: usize, value: &[u8]) -> [u8; SIZE] {
    let mut b = bytes;
    b[at..at + value.len()].copy_from_slice(value);
    b
}

/// Where a console's fields start, after the 4-byte header, and where
/// the console's id starts after the head's length byte and its room.
const BODY: usize = 4;
const AFTER_HEAD: usize = BODY + 1 + NAME_MAX;

/// Each field of each request is refused outside its range, by the
/// field's own name.
#[test]
fn each_request_field_is_refused_out_of_range() {
    let open = Request::OpenDevice {
        device: 1,
        path: DevicePath::new("/dev/dri/card0").unwrap(),
    }
    .encode();
    let session = Request::OpenSession {
        console: console(),
        grid: grid(),
        display: Display::Kms,
        truecolor: false,
    }
    .encode();
    // the grid follows the console: columns, rows, cell width, cell
    // height, then the display and truecolor
    let g = AFTER_HEAD + 8;
    let helper = Request::StartHelper {
        helper: 1,
        kind: Helper::Image {
            console: console(),
            max_bytes: 4096,
            largest_file: 4096,
            file: false,
        },
    }
    .encode();
    let login_picture = Request::StartHelper {
        helper: 1,
        kind: Helper::LoginPicture {
            head: Head::new("a").unwrap(),
        },
    }
    .encode();
    let path = |p: &[u8]| {
        let mut b = with(open, BODY + 4, &[u8::try_from(p.len()).unwrap()]);
        b[BODY + 5..BODY + 5 + PATH_MAX].fill(0);
        b[BODY + 5..BODY + 5 + p.len()].copy_from_slice(p);
        b
    };
    let head = |name: &[u8]| {
        let mut b = with(session, BODY, &[u8::try_from(name.len()).unwrap()]);
        b[BODY + 1..AFTER_HEAD].fill(0);
        let n = name.len().min(NAME_MAX);
        b[BODY + 1..BODY + 1 + n].copy_from_slice(&name[..n]);
        b
    };
    let cases: Vec<([u8; SIZE], Refusal)> = vec![
        (
            with(open, BODY, &0u32.to_le_bytes()),
            Refusal::Field("device"),
        ),
        (path(b"/etc/shadow"), Refusal::Field("path")),
        (path(b"/dev/../etc/shadow"), Refusal::Field("path")),
        (path(b"/dev/dri//card0"), Refusal::Field("path")),
        (path(b"/dev/dri/"), Refusal::Field("path")),
        (path(b"/dev/a b"), Refusal::Field("path")),
        (path(b""), Refusal::Field("path")),
        // a length past the field's room
        (with(open, BODY + 4, &[64]), Refusal::Field("path")),
        // a byte after the path's end
        (
            with(path(b"/dev/fb0"), BODY + 5 + 9, b"x"),
            Refusal::Field("path"),
        ),
        (
            with(Request::CloseDevice { device: 1 }.encode(), BODY, &[0; 4]),
            Refusal::Field("device"),
        ),
        (
            with(Request::TakeMaster { device: 1 }.encode(), BODY, &[0; 4]),
            Refusal::Field("device"),
        ),
        (
            with(Request::DropMaster { device: 1 }.encode(), BODY, &[0; 4]),
            Refusal::Field("device"),
        ),
        (
            with(Request::SwitchVt { vt: 1 }.encode(), BODY, &[0]),
            Refusal::Field("vt"),
        ),
        (
            with(Request::SwitchVt { vt: 1 }.encode(), BODY, &[VT_MAX + 1]),
            Refusal::Field("vt"),
        ),
        (head(b""), Refusal::Field("head")),
        (head(b"a/b"), Refusal::Field("head")),
        (head(&[0xff]), Refusal::Field("head")),
        (with(session, BODY, &[65]), Refusal::Field("head")),
        (
            with(session, g, &0u16.to_le_bytes()),
            Refusal::Field("columns"),
        ),
        (
            with(session, g + 2, &0u16.to_le_bytes()),
            Refusal::Field("rows"),
        ),
        (
            with(session, g + 4, &0u32.to_le_bytes()),
            Refusal::Field(words::CELL_WIDTH),
        ),
        (
            with(session, g + 4, &(CELL_MAX + 1).to_le_bytes()),
            Refusal::Field(words::CELL_WIDTH),
        ),
        (
            with(session, g + 8, &0u32.to_le_bytes()),
            Refusal::Field(words::CELL_HEIGHT),
        ),
        (
            with(session, g + 8, &(CELL_MAX + 1).to_le_bytes()),
            Refusal::Field(words::CELL_HEIGHT),
        ),
        (with(session, g + 12, &[0]), Refusal::Field("display")),
        (with(session, g + 12, &[3]), Refusal::Field("display")),
        (with(session, g + 13, &[2]), Refusal::Field("truecolor")),
        (
            with(
                Request::CloseSession { console: console() }.encode(),
                BODY,
                &[0],
            ),
            Refusal::Field("head"),
        ),
        (
            with(Request::Winch { console: console() }.encode(), BODY, &[0]),
            Refusal::Field("head"),
        ),
        (with(helper, BODY, &[0; 4]), Refusal::Field("helper")),
        (
            with(helper, BODY + 4, &[0]),
            Refusal::Field(words::HELPER_KIND),
        ),
        (
            with(helper, BODY + 4, &[4]),
            Refusal::Field(words::HELPER_KIND),
        ),
        // a login picture's helper names a head vtium.conf allows
        (with(login_picture, BODY + 6, b"/"), Refusal::Field("head")),
        (with(login_picture, BODY + 5, &[0]), Refusal::Field("head")),
        // and nothing past its head
        (with(login_picture, AFTER_HEAD + 5, &[1]), Refusal::Padding),
        // the image's budget, its largest file and whether it reads a
        // file follow the console
        (
            with(helper, AFTER_HEAD + 13, &0u64.to_le_bytes()),
            Refusal::Field(words::MAX_BYTES),
        ),
        (
            with(
                helper,
                AFTER_HEAD + 13,
                &(IMAGE_BYTES_MAX + 1).to_le_bytes(),
            ),
            Refusal::Field(words::MAX_BYTES),
        ),
        (
            with(helper, AFTER_HEAD + 21, &0u64.to_le_bytes()),
            Refusal::Field(words::LARGEST_FILE),
        ),
        (
            with(
                helper,
                AFTER_HEAD + 21,
                &(IMAGE_BYTES_MAX + 1).to_le_bytes(),
            ),
            Refusal::Field(words::LARGEST_FILE),
        ),
        (with(helper, AFTER_HEAD + 29, &[2]), Refusal::Field("file")),
        (with(helper, BODY + 5, &[0]), Refusal::Field("head")),
        (
            with(Request::StopHelper { helper: 1 }.encode(), BODY, &[0; 4]),
            Refusal::Field("helper"),
        ),
        (
            with(
                Request::Power {
                    key: PowerKey::Reboot,
                }
                .encode(),
                BODY,
                &[0],
            ),
            Refusal::Field(words::POWER_KEY),
        ),
        (
            with(
                Request::Power {
                    key: PowerKey::Reboot,
                }
                .encode(),
                BODY,
                &[4],
            ),
            Refusal::Field(words::POWER_KEY),
        ),
    ];
    let reloaded = Request::Reloaded(Reloaded::NotApplied(NotApplied::Missing)).encode();
    let applied = Request::Reloaded(Reloaded::Applied {
        next_session: KeySet::default(),
        restart: KeySet::default(),
        sessions_end: 0,
    })
    .encode();
    let sessions_end = Request::SessionsEnd {
        head: Head::new("b").unwrap(),
    }
    .encode();
    let mut cases = cases;
    cases.extend([
        (
            with(reloaded, BODY, &[5]),
            Refusal::Field(words::RELOADS_OUTCOME),
        ),
        (
            with(reloaded, BODY, &[u8::MAX]),
            Refusal::Field(words::RELOADS_OUTCOME),
        ),
        // a reason carries no keys
        (with(reloaded, BODY + 1, &[1]), Refusal::Padding),
        (
            with(applied, BODY + 1 + 64, &[SESSIONS_END_MAX + 1]),
            Refusal::Field(words::HEADS_KEPT),
        ),
        (
            with(applied, BODY + 1 + 64, &[u8::MAX]),
            Refusal::Field(words::HEADS_KEPT),
        ),
        (with(applied, BODY + 1 + 64 + 1, &[1]), Refusal::Padding),
        (with(sessions_end, BODY, &[0]), Refusal::Field("head")),
        (with(sessions_end, BODY + 1, b"/"), Refusal::Field("head")),
        (
            with(sessions_end, BODY, &[u8::try_from(NAME_MAX + 1).unwrap()]),
            Refusal::Field("head"),
        ),
        (with(sessions_end, AFTER_HEAD, &[1]), Refusal::Padding),
    ]);
    for request in [
        Request::LookTrial { trial: 0 },
        Request::LookTrialEnd { trial: 0 },
    ] {
        cases.push((request.encode(), Refusal::Field(words::TRIAL)));
    }
    let kept = Request::TrialAnswer {
        trial: 1,
        answer: TrialAnswer::Kept,
    }
    .encode();
    let shown = Request::TrialAnswer {
        trial: 1,
        answer: TrialAnswer::Ok {
            next_session: KeySet::default(),
            restart: KeySet::default(),
            sessions_end: 0,
        },
    }
    .encode();
    cases.extend([
        (with(kept, BODY, &[0; 4]), Refusal::Field(words::TRIAL)),
        (
            with(kept, BODY + 4, &[11]),
            Refusal::Field(words::TRIAL_ANSWER),
        ),
        (
            with(kept, BODY + 4, &[u8::MAX]),
            Refusal::Field(words::TRIAL_ANSWER),
        ),
        // a word with no keys carries none
        (with(kept, BODY + 5, &[1]), Refusal::Padding),
        (
            with(shown, BODY + 5 + 64, &[SESSIONS_END_MAX + 1]),
            Refusal::Field(words::HEADS_KEPT),
        ),
        (with(shown, BODY + 5 + 64 + 1, &[1]), Refusal::Padding),
    ]);
    for (bytes, refusal) in cases {
        assert_eq!(Request::decode(&bytes), Err(refusal), "{bytes:?}");
    }
}

/// Each field of each order is refused outside its range, by the
/// field's own name.
#[test]
fn each_order_field_is_refused_out_of_range() {
    let look = Order::LookTrial {
        trial: 1,
        allowed: true,
    }
    .encode();
    assert_eq!(
        Order::decode(&with(look, BODY, &[0; 4])),
        Err(Refusal::Field(words::TRIAL))
    );
    assert_eq!(
        Order::decode(&with(look, BODY + 4, &[2])),
        Err(Refusal::Field(words::TRIAL_ANSWER))
    );
    let device = Order::Device {
        device: 1,
        opened: Ok(()),
    }
    .encode();
    let exit = Order::SessionExit {
        console: console(),
        status: Status::Code(0),
    }
    .encode();
    let helper_exit = Order::HelperExit {
        helper: 1,
        status: Status::Code(0),
    }
    .encode();
    let pty = Order::Pty {
        console: console(),
        opened: Ok(()),
        master: true,
    }
    .encode();
    let helper = Order::Helper {
        helper: 1,
        started: Ok(()),
    }
    .encode();
    let master = Order::Master {
        device: 1,
        taken: true,
    }
    .encode();
    let font = Order::Font(KernelFont {
        width: 8,
        height: 16,
        glyphs: 256,
        pairs: 0,
    })
    .encode();
    let kept = Order::Kept { console: console() }.encode();
    let errno = (ERRNO_MAX + 1).to_le_bytes();
    let cases: Vec<([u8; SIZE], Refusal)> = vec![
        (with(font, BODY, &[0]), Refusal::Field(words::FONT_WIDTH)),
        (
            with(font, BODY, &[FONT_WIDTH_MAX + 1]),
            Refusal::Field(words::FONT_WIDTH),
        ),
        (
            with(font, BODY + 1, &[0]),
            Refusal::Field(words::FONT_HEIGHT),
        ),
        (
            with(font, BODY + 1, &[FONT_HEIGHT_MAX + 1]),
            Refusal::Field(words::FONT_HEIGHT),
        ),
        (
            with(font, BODY + 2, &0u16.to_le_bytes()),
            Refusal::Field("glyphs"),
        ),
        (
            with(font, BODY + 2, &(FONT_GLYPHS_MAX + 1).to_le_bytes()),
            Refusal::Field("glyphs"),
        ),
        (with(device, BODY, &[0; 4]), Refusal::Field("device")),
        (with(device, BODY + 4, &errno), Refusal::Field("errno")),
        (with(master, BODY, &[0; 4]), Refusal::Field("device")),
        (with(master, BODY + 4, &[2]), Refusal::Field("taken")),
        (with(pty, BODY, &[0]), Refusal::Field("head")),
        (with(pty, AFTER_HEAD + 8, &errno), Refusal::Field("errno")),
        (with(pty, AFTER_HEAD + 10, &[2]), Refusal::Field("master")),
        (
            with(pty, AFTER_HEAD + 8, &[1, 0, 1]),
            Refusal::Field("master"),
        ),
        (with(pty, AFTER_HEAD + 11, &[1]), Refusal::Padding),
        (with(helper, BODY, &[0; 4]), Refusal::Field("helper")),
        (with(helper, BODY + 4, &errno), Refusal::Field("errno")),
        (with(exit, BODY, &[0]), Refusal::Field("head")),
        (with(exit, AFTER_HEAD + 8, &[0]), Refusal::Field("status")),
        (with(exit, AFTER_HEAD + 8, &[3]), Refusal::Field("status")),
        (
            with(exit, AFTER_HEAD + 8, &[2, 0]),
            Refusal::Field("signal"),
        ),
        (
            with(exit, AFTER_HEAD + 8, &[2, SIGNAL_MAX + 1]),
            Refusal::Field("signal"),
        ),
        (with(helper_exit, BODY, &[0; 4]), Refusal::Field("helper")),
        (with(helper_exit, BODY + 4, &[0]), Refusal::Field("status")),
        (
            with(helper_exit, BODY + 4, &[2, 0]),
            Refusal::Field("signal"),
        ),
        (with(kept, BODY, &[0]), Refusal::Field("head")),
        (with(kept, BODY, &[2, b'a', b'/']), Refusal::Field("head")),
        (
            with(kept, BODY, &[u8::try_from(NAME_MAX + 1).unwrap()]),
            Refusal::Field("head"),
        ),
        (with(kept, AFTER_HEAD + 8, &[1]), Refusal::Padding),
        (with(Order::KeptEnd.encode(), BODY, &[1]), Refusal::Padding),
    ];
    let reload = Order::Reload(ConfFile { bytes: 1 }).encode();
    let mut cases = cases;
    cases.extend([
        (
            with(reload, BODY, &(CONF_BYTES_MAX + 1).to_le_bytes()),
            Refusal::Field(words::CONF_BYTES),
        ),
        (
            with(reload, BODY, &u32::MAX.to_le_bytes()),
            Refusal::Field(words::CONF_BYTES),
        ),
        (with(reload, BODY + 4, &[1]), Refusal::Padding),
    ]);
    let trial = Order::Trial(Candidate {
        trial: 1,
        kind: TrialKind::Trial,
        conf: ConfFile { bytes: 1 },
        batch: false,
        session: None,
    })
    .encode();
    cases.extend([
        (with(trial, BODY, &[0; 4]), Refusal::Field(words::TRIAL)),
        (
            with(trial, BODY + 4, &[0]),
            Refusal::Field(words::TRIAL_KIND),
        ),
        (
            with(trial, BODY + 4, &[3]),
            Refusal::Field(words::TRIAL_KIND),
        ),
        (
            with(trial, BODY + 5, &(CONF_BYTES_MAX + 1).to_le_bytes()),
            Refusal::Field(words::CONF_BYTES),
        ),
        (with(trial, BODY + 9, &[2]), Refusal::Field("batch")),
        (with(trial, BODY + 10, &[2]), Refusal::Field("session")),
        (with(trial, BODY + 11, &[1]), Refusal::Padding),
        (with(Order::GoBack.encode(), BODY, &[1]), Refusal::Padding),
        (with(Order::Keep.encode(), BODY, &[1]), Refusal::Padding),
    ]);
    for (bytes, refusal) in cases {
        assert_eq!(Order::decode(&bytes), Err(refusal), "{bytes:?}");
    }
}

/// A message of another size, an unknown kind, a reserved byte set, or
/// a byte set past a message's fields refuses the whole message.
#[test]
fn the_frame_around_the_fields_is_checked() {
    let ready = Request::Ready.encode();
    assert_eq!(
        Request::decode(&ready[..SIZE - 1]),
        Err(Refusal::Size(SIZE - 1))
    );
    assert_eq!(Request::decode(&[]), Err(Refusal::Size(0)));
    let mut longer = ready.to_vec();
    longer.push(0);
    assert_eq!(Request::decode(&longer), Err(Refusal::Size(SIZE + 1)));
    assert_eq!(
        Request::decode(&with(ready, 0, &[0, 0])),
        Err(Refusal::Kind(0))
    );
    assert_eq!(
        Request::decode(&with(ready, 0, &[25, 0])),
        Err(Refusal::Kind(25))
    );
    assert_eq!(
        Order::decode(&with(ready, 0, &[0x19, 1])),
        Err(Refusal::Kind(0x119))
    );
    assert_eq!(
        Request::decode(&with(ready, 2, &[1])),
        Err(Refusal::Padding)
    );
    assert_eq!(
        Request::decode(&with(ready, 3, &[1])),
        Err(Refusal::Padding)
    );
    assert_eq!(
        Request::decode(&with(ready, SIZE - 1, &[1])),
        Err(Refusal::Padding)
    );
    let close = Request::CloseDevice { device: 1 }.encode();
    assert_eq!(
        Request::decode(&with(close, 8, &[1])),
        Err(Refusal::Padding)
    );
    // a font helper's request carries no console
    let font = Request::StartHelper {
        helper: 1,
        kind: Helper::Font,
    }
    .encode();
    assert_eq!(Request::decode(&with(font, 9, &[1])), Err(Refusal::Padding));
    assert_eq!(
        Order::decode(&with(Order::Stop.encode(), 4, &[1])),
        Err(Refusal::Padding)
    );
}

/// A part of the state file carries one byte at least and at most
/// [`STATE_PART_MAX`], with zeros after them, and an answer to `head
/// active` is one of three.
#[test]
fn a_state_part_and_a_head_active_answer_are_refused_out_of_range() {
    let part = Request::StatePart { bytes: vec![b'x'] }.encode();
    let max = u8::try_from(STATE_PART_MAX).unwrap();
    for (at, value) in [(4, 0), (4, max + 1), (4, u8::MAX), (6, b'y'), (SIZE - 1, 1)] {
        assert_eq!(
            Request::decode(&with(part, at, &[value])),
            Err(Refusal::Field(words::STATE_PART)),
            "{at} {value}"
        );
    }
    let full = Request::StatePart {
        bytes: vec![b'x'; STATE_PART_MAX],
    }
    .encode();
    assert!(Request::decode(&with(full, 4, &[max])).is_ok());
    let answer = Request::HeadActive {
        answer: HeadActive::Ok,
    }
    .encode();
    assert_eq!(
        Request::decode(&with(answer, 4, &[3])),
        Err(Refusal::Field(words::HEAD_ACTIVE))
    );
    let order = Order::HeadActive {
        head: Head::new("desk").unwrap(),
    }
    .encode();
    assert_eq!(
        Order::decode(&with(order, 6, b" ")),
        Err(Refusal::Field("head"))
    );
}

/// An answer to `identify` is one of two, and the order to identify
/// carries no field, so a byte after its kind is refused.
#[test]
fn an_identify_answer_is_refused_out_of_range() {
    let answer = Request::Identify {
        answer: Identified::OsdOff,
    }
    .encode();
    for value in [2, u8::MAX] {
        assert_eq!(
            Request::decode(&with(answer, 4, &[value])),
            Err(Refusal::Field(words::IDENTIFY)),
            "{value}"
        );
    }
    let order = Order::Identify.encode();
    assert_eq!(Order::decode(&with(order, 4, &[1])), Err(Refusal::Padding));
}

/// Every descriptor that comes with a request reaches the broker, so
/// that the broker closes each one itself, off its loop. A request
/// with eight descriptors is refused with all eight handed back,
/// where room for fewer would leave the kernel to close the rest
/// inside the broker's read.
#[test]
fn a_request_hands_back_every_descriptor_that_came_with_it() {
    let (broker, theirs) = Link::pair().unwrap();
    let drawer = Link::passed(theirs).unwrap();
    let (file, _keep) = Link::pair().unwrap();
    let fds = [file.as_fd(); 8];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(8))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    assert!(control.push(SendAncillaryMessage::ScmRights(&fds)));
    rustix::net::sendmsg(
        &drawer,
        &[IoSlice::new(&Request::Ready.encode())],
        &mut control,
        SendFlags::empty(),
    )
    .unwrap();
    match broker.next_request().unwrap() {
        Got::Message(Err(Refused {
            why: Refusal::Descriptors(8),
            answer: None,
            descriptors,
        })) => assert_eq!(descriptors.len(), 8),
        other => panic!("{other:?}"),
    }
}

/// Over a real socket pair: a request arrives whole and checked; an
/// order and its descriptor arrive together; a request that comes
/// with a descriptor, an order without the descriptor it carries, a
/// short message, a long one and an empty one are each refused; and
/// the end of the other side reads as closed.
#[test]
fn the_socket_carries_messages_and_descriptors_and_refuses_the_rest() {
    let (broker, theirs) = Link::pair().unwrap();
    let drawer = Link::passed(theirs).unwrap();
    assert!(matches!(broker.next_request().unwrap(), Got::Nothing));
    drawer.request(&Request::Ready).unwrap();
    assert!(matches!(
        broker.next_request().unwrap(),
        Got::Message(Ok(Request::Ready))
    ));

    let (file, _keep) = Link::pair().unwrap();
    let device = Order::Device {
        device: 5,
        opened: Ok(()),
    };
    broker.order(&device, Some(file.as_fd())).unwrap();
    match drawer.next_order().unwrap() {
        Got::Message(Ok((order, Some(_fd)))) => assert_eq!(order, device),
        other => panic!("{other:?}"),
    }
    assert!(broker.order(&device, None).is_err());
    assert!(broker.order(&Order::Stop, Some(file.as_fd())).is_err());

    // what a hostile drawer could send: a descriptor with a request
    drawer
        .send(&Request::Ready.encode(), Some(file.as_fd()))
        .unwrap();
    assert!(matches!(
        broker.next_request().unwrap(),
        Got::Message(Err(Refused {
            why: Refusal::Descriptors(1),
            answer: None,
            ref descriptors,
        })) if descriptors.len() == 1
    ));
    // and an order whose descriptor is missing
    broker.send(&device.encode(), None).unwrap();
    assert!(matches!(
        drawer.next_order().unwrap(),
        Got::Message(Err(Refusal::Descriptors(0)))
    ));
    rustix::net::send(&drawer, &[1u8; 5], SendFlags::empty()).unwrap();
    assert!(matches!(
        broker.next_request().unwrap(),
        Got::Message(Err(Refused {
            why: Refusal::Size(5),
            answer: None,
            ..
        }))
    ));
    rustix::net::send(&drawer, &[0u8; SIZE + 1], SendFlags::empty()).unwrap();
    assert!(matches!(
        broker.next_request().unwrap(),
        Got::Message(Err(Refused {
            why: Refusal::Truncated,
            answer: None,
            ..
        }))
    ));
    // A SOCK_SEQPACKET socket carries an empty message, which reads 0
    // bytes as a closed socket does. While the drawer's end stays open,
    // it is a message of the wrong size, and the socket still works.
    rustix::net::send(&drawer, &[], SendFlags::empty()).unwrap();
    assert!(matches!(
        broker.next_request().unwrap(),
        Got::Message(Err(Refused {
            why: Refusal::Size(0),
            answer: None,
            ..
        }))
    ));
    drawer.request(&Request::Ready).unwrap();
    assert!(matches!(
        broker.next_request().unwrap(),
        Got::Message(Ok(Request::Ready))
    ));
    drop(drawer);
    broker.wait_for_close();
    assert!(matches!(broker.next_request().unwrap(), Got::Closed));
}

/// Over a real socket pair: a side that sends its last message and closes
/// with the other side's messages unread leaves a reset, which Linux
/// reports in front of that last message. The request and the order are
/// still read, and then the end.
#[test]
fn the_last_message_in_front_of_a_close_is_read() {
    let (broker, theirs) = Link::pair().unwrap();
    let drawer = Link::passed(theirs).unwrap();
    broker.order(&Order::Stop, None).unwrap();
    drawer.request(&Request::Ready).unwrap();
    drop(drawer);
    broker.wait_for_close();
    assert!(matches!(
        broker.next_request().unwrap(),
        Got::Message(Ok(Request::Ready))
    ));
    assert!(matches!(broker.next_request().unwrap(), Got::Closed));

    let (broker, theirs) = Link::pair().unwrap();
    let drawer = Link::passed(theirs).unwrap();
    drawer.request(&Request::Ready).unwrap();
    broker.order(&Order::Stop, None).unwrap();
    drop(broker);
    drawer.wait_for_close();
    assert!(matches!(
        drawer.next_order().unwrap(),
        Got::Message(Ok((Order::Stop, None)))
    ));
    assert!(matches!(drawer.next_order().unwrap(), Got::Closed));
}

/// A console's session opened under session processes comes without
/// the pty's master: the order carries no descriptor, the writer refuses
/// to send one with it, and the reader refuses one that came. The same
/// order with the master needs it.
#[test]
fn a_session_opened_without_its_master_carries_no_descriptor() {
    let (broker, theirs) = Link::pair().unwrap();
    let drawer = Link::passed(theirs).unwrap();
    let (file, _keep) = Link::pair().unwrap();
    let alone = Order::Pty {
        console: console(),
        opened: Ok(()),
        master: false,
    };
    assert!(!alone.carries_descriptor());
    assert!(broker.order(&alone, Some(file.as_fd())).is_err());
    broker.order(&alone, None).unwrap();
    match drawer.next_order().unwrap() {
        Got::Message(Ok((order, None))) => assert_eq!(order, alone),
        other => panic!("{other:?}"),
    }
    broker.send(&alone.encode(), Some(file.as_fd())).unwrap();
    assert!(matches!(
        drawer.next_order().unwrap(),
        Got::Message(Err(Refusal::Descriptors(1)))
    ));
    let passed = Order::Pty {
        console: console(),
        opened: Ok(()),
        master: true,
    };
    assert!(passed.carries_descriptor());
    assert!(broker.order(&passed, None).is_err());
    broker.send(&passed.encode(), None).unwrap();
    assert!(matches!(
        drawer.next_order().unwrap(),
        Got::Message(Err(Refusal::Descriptors(0)))
    ));
}

/// A refused request whose kind waits for an answer gets one, with
/// the request's own id and `EINVAL`, whichever field the reader
/// refused and even over a socket that cut the message short. A
/// request whose id is out of range, or whose kind waits for no
/// answer, gets none.
#[test]
fn a_refused_request_that_waits_for_an_answer_gets_an_error() {
    assert_eq!(i32::from(EINVAL), libc::EINVAL);
    let einval = Err(Errno(EINVAL));
    let console = ConsoleRef {
        head: Head::new("left").unwrap(),
        console: 7,
    };
    let path = DevicePath::new("/dev/dri/card0").unwrap();
    let cases = [
        (
            Request::OpenDevice {
                device: 3,
                path: path.clone(),
            },
            Order::Device {
                device: 3,
                opened: einval,
            },
        ),
        (
            Request::LookTrial { trial: 5 },
            Order::LookTrial {
                trial: 5,
                allowed: false,
            },
        ),
        (
            Request::TakeMaster { device: 4 },
            Order::Master {
                device: 4,
                taken: false,
            },
        ),
        (
            Request::OpenSession {
                console: console.clone(),
                grid: Grid {
                    cols: 80,
                    rows: 24,
                    cell_width: 8,
                    cell_height: 16,
                },
                display: Display::Kms,
                truecolor: true,
            },
            Order::Pty {
                console: console.clone(),
                opened: einval,
                master: false,
            },
        ),
        (
            Request::StartHelper {
                helper: 6,
                kind: Helper::Font,
            },
            Order::Helper {
                helper: 6,
                started: einval,
            },
        ),
        (
            Request::StartSessionProcess {
                console: console.clone(),
            },
            Order::SessionProcess {
                console: console.clone(),
                started: einval,
            },
        ),
    ];
    for (request, answer) in cases {
        let mut bytes = request.encode();
        // a byte set past the fields
        bytes[SIZE - 1] = 1;
        assert_eq!(Request::decode(&bytes), Err(Refusal::Padding));
        assert_eq!(Request::refused_answer(&bytes), Some(answer.clone()));
        // the kind and the id only, as from a message cut short
        let short = &request.encode()[..12];
        if !matches!(
            request,
            Request::OpenSession { .. } | Request::StartSessionProcess { .. }
        ) {
            assert_eq!(Request::refused_answer(short), Some(answer));
        }
    }
    // an id of 0, which the drawer never chooses
    let mut zero = Request::TakeMaster { device: 1 }.encode();
    zero[4] = 0;
    assert_eq!(Request::refused_answer(&zero), None);
    // a session whose head name vtium.conf does not allow
    let session = Request::OpenSession {
        console: console.clone(),
        grid: Grid {
            cols: 80,
            rows: 24,
            cell_width: 8,
            cell_height: 16,
        },
        display: Display::Kms,
        truecolor: true,
    };
    let mut bad_head = session.encode();
    bad_head[5] = b'/';
    assert_eq!(Request::decode(&bad_head), Err(Refusal::Field("head")));
    assert_eq!(Request::refused_answer(&bad_head), None);
    // kinds that wait for no answer, and an unknown kind
    let mut vt = Request::SwitchVt { vt: 1 }.encode();
    vt[4] = 0;
    assert_eq!(Request::refused_answer(&vt), None);
    assert_eq!(Request::refused_answer(&[0xff; SIZE]), None);
    assert_eq!(Request::refused_answer(&[]), None);
    // the broker's reader hands the answer on with the refusal
    let (broker, theirs) = Link::pair().unwrap();
    let drawer = Link::passed(theirs).unwrap();
    let mut bytes = Request::OpenDevice { device: 3, path }.encode();
    bytes[9] = b'e';
    rustix::net::send(&drawer, &bytes, SendFlags::empty()).unwrap();
    match broker.next_request().unwrap() {
        Got::Message(Err(refused)) => {
            assert_eq!(refused.why, Refusal::Field("path"));
            assert_eq!(
                refused.answer,
                Some(Order::Device {
                    device: 3,
                    opened: einval
                })
            );
        }
        other => panic!("{other:?}"),
    }
}

/// The kernel's log, its font, and the vtium.conf of a reload and of a
/// trial each come with their descriptor, and the reader refuses each
/// without one.
#[test]
fn the_kernels_log_and_font_and_a_reloads_file_come_with_a_descriptor() {
    let (broker, theirs) = Link::pair().unwrap();
    let drawer = Link::passed(theirs).unwrap();
    let (file, _other) = rustix::pipe::pipe().unwrap();
    let font = Order::Font(KernelFont {
        width: 8,
        height: 16,
        glyphs: 256,
        pairs: 3,
    });
    if let Order::Font(f) = &font {
        assert_eq!(f.bytes(), 16 * 256 + 3 * 4);
    }
    let trial = Order::Trial(Candidate {
        trial: 4,
        kind: TrialKind::Trial,
        conf: ConfFile { bytes: 1 },
        batch: true,
        session: None,
    });
    for order in [
        Order::Kmsg,
        font,
        Order::Reload(ConfFile { bytes: 1 }),
        trial,
    ] {
        assert!(order.carries_descriptor(), "{order:?}");
        assert!(
            broker.order(&order, None).is_err(),
            "{order:?} went without its descriptor"
        );
        broker.order(&order, Some(file.as_fd())).unwrap();
        match drawer.next_order().unwrap() {
            Got::Message(Ok((got, Some(_)))) => assert_eq!(got, order),
            other => panic!("{other:?}"),
        }
        // sent bare past the writer's check, the reader refuses it
        broker.send(&order.encode(), None).unwrap();
        assert!(matches!(
            drawer.next_order().unwrap(),
            Got::Message(Err(Refusal::Descriptors(0)))
        ));
    }
}

/// The kernel's font goes through its sealed file whole, and a file
/// that is not sealed, or does not hold the font the order names, is
/// refused.
#[test]
fn the_kernels_font_goes_through_a_sealed_file() {
    let glyphs: Vec<u8> = (0..16 * 256)
        .map(|i| u8::try_from(i % 251).unwrap())
        .collect();
    let pairs = [(0x41, 65), (0x2500, 196), (0xfffd, 0)];
    let (font, file) = KernelFont::file(8, 16, &glyphs, &pairs).unwrap().unwrap();
    assert_eq!(
        font,
        KernelFont {
            width: 8,
            height: 16,
            glyphs: 256,
            pairs: 3
        }
    );
    assert_eq!(font.read(&file).unwrap(), (glyphs.clone(), pairs.to_vec()));
    assert!(
        rustix::io::write(&file, b"x").is_err(),
        "the file takes writes"
    );
    let other = KernelFont { pairs: 2, ..font };
    assert!(
        other.read(&file).is_err(),
        "a file of another size is taken"
    );
    let open = rustix::fs::memfd_create("open", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
    rustix::io::write(&open, &vec![0u8; font.bytes()]).unwrap();
    assert!(
        font.read(&open).is_err(),
        "a file that is not sealed is taken"
    );
    // shapes outside the bounds, and glyphs that fill no whole glyph
    assert!(KernelFont::file(33, 16, &glyphs, &[]).unwrap().is_none());
    assert!(KernelFont::file(8, 65, &glyphs, &[]).unwrap().is_none());
    assert!(
        KernelFont::file(8, 16, &glyphs[1..], &[])
            .unwrap()
            .is_none()
    );
    assert!(KernelFont::file(8, 16, &[], &[]).unwrap().is_none());
    let many = vec![0u8; 16 * 513];
    assert!(KernelFont::file(8, 16, &many, &[]).unwrap().is_none());
}

/// vtium.conf goes through its sealed file whole, empty or at the
/// order's bound, and a file that is not sealed, or does not hold the
/// bytes the order names, is refused. A vtium.conf past the bound gets no
/// file.
#[test]
fn vtium_conf_goes_through_a_sealed_file() {
    let text = b"palette = solarized\n[display-group left]\nmode = 1920x1080\n".to_vec();
    let (conf, file) = ConfFile::file(&text).unwrap().unwrap();
    assert_eq!(
        conf,
        ConfFile {
            bytes: u32::try_from(text.len()).unwrap()
        }
    );
    assert_eq!(conf.read(&file).unwrap(), text);
    assert!(
        rustix::io::write(&file, b"x").is_err(),
        "the file takes writes"
    );
    let shorter = ConfFile {
        bytes: conf.bytes - 1,
    };
    assert!(
        shorter.read(&file).is_err(),
        "a file of another size is taken"
    );
    let open = rustix::fs::memfd_create("open", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
    rustix::io::write(&open, &text).unwrap();
    assert!(
        conf.read(&open).is_err(),
        "a file that is not sealed is taken"
    );
    let (empty, file) = ConfFile::file(&[]).unwrap().unwrap();
    assert_eq!(empty.read(&file).unwrap(), Vec::<u8>::new());
    let most = vec![b'#'; usize::try_from(CONF_BYTES_MAX).unwrap()];
    let (full, file) = ConfFile::file(&most).unwrap().unwrap();
    assert_eq!(full.read(&file).unwrap(), most);
    let past = vec![b'#'; usize::try_from(CONF_BYTES_MAX).unwrap() + 1];
    assert!(ConfFile::file(&past).unwrap().is_none());
}

/// A set of keys holds the numbers below [`KEYS_MAX`] put in it, and
/// takes none at or past the bound.
#[test]
fn a_set_of_keys_holds_the_numbers_below_its_bound() {
    let mut set = KeySet::default();
    assert!(set.is_empty());
    for n in [0, 7, 8, 143, KEYS_MAX - 1] {
        assert!(set.insert(n));
    }
    assert!(!set.insert(KEYS_MAX));
    assert!(!set.insert(u16::MAX));
    assert!(!set.is_empty());
    assert_eq!(set.iter().collect::<Vec<_>>(), [0, 7, 8, 143, KEYS_MAX - 1]);
    assert!(set.contains(143) && !set.contains(142) && !set.contains(KEYS_MAX));
}

/// Each seed of the fuzz target is a message one reader accepts, so a
/// run starts from whole messages of every layout the seeds cover.
#[test]
fn the_fuzz_seeds_are_accepted_messages() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/seeds/protocol");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        assert!(
            Request::decode(&bytes).is_ok() || Order::decode(&bytes).is_ok(),
            "{bytes:?}"
        );
        seen += 1;
    }
    assert_eq!(seen, 55);
}

/// Each kind of message that either reader takes has a fuzz seed of its
/// own, so a run starts from every layout, and a kind added later fails
/// here until it has a seed. A kind counts as taken when a message of
/// that kind and zero fields is refused for anything but its kind.
#[test]
fn each_kind_of_message_has_a_fuzz_seed() {
    use std::collections::BTreeSet;
    let taken = |kind: u16| {
        let mut bytes = [0_u8; SIZE];
        bytes[..2].copy_from_slice(&kind.to_le_bytes());
        !matches!(Request::decode(&bytes), Err(Refusal::Kind(_)))
            || !matches!(Order::decode(&bytes), Err(Refusal::Kind(_)))
    };
    let kinds: BTreeSet<u16> = (0..=u16::MAX).filter(|k| taken(*k)).collect();
    // the first request and the last order, which the readers know
    assert!(kinds.contains(&1) && kinds.contains(&0x118), "{kinds:x?}");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/seeds/protocol");
    let seeded: BTreeSet<u16> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| {
            let bytes = std::fs::read(entry.unwrap().path()).unwrap();
            u16::from_le_bytes([bytes[0], bytes[1]])
        })
        .collect();
    let unseeded: Vec<_> = kinds.difference(&seeded).collect();
    assert!(unseeded.is_empty(), "kinds with no seed: {unseeded:x?}");
}

/// The drawer takes descriptor 3 only when it is a Unix
/// `SOCK_SEQPACKET` socket.
#[test]
fn the_drawer_takes_only_a_seqpacket_socket() {
    let (a, _b) = rustix::net::socketpair(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC,
        None,
    )
    .unwrap();
    assert!(Link::passed(a).is_err());
    let file = std::fs::File::open("/dev/null").unwrap();
    assert!(Link::passed(file.into()).is_err());
}
