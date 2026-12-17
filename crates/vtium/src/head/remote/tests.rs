//! The compositor's side of a session process, against a stand-in for
//! the session process built on the session's own codec: a terminal, the
//! encoder of term/wire.rs and the other end of the socket. Each test
//! sends what a session process sends, crafted where it checks a
//! refusal, and reads back what the compositor sends.

use std::os::fd::{AsFd, OwnedFd};

use vtium_session_protocol::{self as protocol, FromSession, Got, Link, ToSession};
use vtium_term::{Age, Glyph, Terminal};

use super::*;
use crate::term::wire::Encoder;
use crate::term::{Local, Snapshot};

/// The cell every test's grid is drawn in.
pub(crate) const CELL: (u32, u32) = (8, 16);

/// A stand-in for a console's session process: its terminal, the
/// encoder that writes its screen file, and its end of the socket.
pub(crate) struct Stand {
    pub(crate) link: Link,
    pub(crate) terminal: Terminal,
    encoder: Option<Encoder>,
    /// The pictures sent, by the store's names for them: the id each was
    /// sent under is its place in the list, from 1.
    #[cfg(feature = "images")]
    sent: Vec<(u64, u32, u64)>,
}

/// A session process of `cols` by `rows` that keeps `scrollback` lines,
/// and the compositor's side of it, which has sent it the grid.
fn pair(cols: usize, rows: usize, scrollback: usize) -> (Stand, Remote) {
    let (stand, compositor) = stand(cols, rows, scrollback);
    let mut remote = Remote::new(compositor);
    remote.input(Input::Size {
        cell: CELL,
        display: (
            u32::try_from(cols).unwrap() * CELL.0,
            u32::try_from(rows).unwrap() * CELL.1,
        ),
    });
    remote.input(Input::Resize { cols, rows });
    (stand, remote)
}

/// A session process of `cols` by `rows` that keeps `scrollback` lines,
/// and the compositor's end of its socket.
pub(crate) fn stand(cols: usize, rows: usize, scrollback: usize) -> (Stand, Link) {
    let (compositor, session) = Link::pair().unwrap();
    let mut terminal = Terminal::new(cols, rows, scrollback);
    terminal.screen_mut().set_scrollback_max(scrollback);
    let stand = Stand {
        link: session,
        terminal,
        encoder: None,
        #[cfg(feature = "images")]
        sent: Vec::new(),
    };
    (stand, compositor)
}

impl Stand {
    /// The messages the compositor sent, each with its descriptor.
    pub(crate) fn messages(&self) -> Vec<(ToSession, Option<OwnedFd>)> {
        let mut out = Vec::new();
        loop {
            match self.link.next_to_session().unwrap() {
                Got::Message(m) => out.push(m.unwrap()),
                Got::Nothing | Got::Closed => return out,
            }
        }
    }

    /// The messages the compositor sent, without their descriptors.
    pub(crate) fn told(&self) -> Vec<ToSession> {
        self.messages().into_iter().map(|(m, _)| m).collect()
    }

    pub(crate) fn send(&self, message: &FromSession, fd: Option<std::os::fd::BorrowedFd<'_>>) {
        self.link.send_from_session(message, fd).unwrap();
    }

    /// A new screen file for the terminal's grid, sent as the first
    /// message after a size.
    pub(crate) fn screen(&mut self) {
        let s = self.terminal.screen();
        let layout = protocol::Layout {
            cols: u16::try_from(s.cols()).unwrap(),
            rows: u16::try_from(s.rows()).unwrap(),
        };
        let encoder = Encoder::new(layout).unwrap();
        self.send(&FromSession::Screen { layout }, Some(encoder.as_fd()));
        self.encoder = Some(encoder);
    }

    /// The terminal's frame, written into the screen file and sent, after
    /// the pixels of each picture it places that was not sent yet.
    pub(crate) fn frame(&mut self, answered: u64) -> protocol::Frame {
        self.frame_ending(answered, false)
    }

    /// [`Stand::frame`], which with `ended` says that it ends a
    /// synchronized update.
    pub(crate) fn frame_ending(&mut self, answered: u64, ended: bool) -> protocol::Frame {
        let encoder = self.encoder.as_mut().unwrap();
        #[cfg(feature = "images")]
        let mut new = Vec::new();
        #[cfg(feature = "images")]
        let sent = &mut self.sent;
        let mut frame = encoder
            .write(
                &mut self.terminal,
                #[cfg(feature = "images")]
                None,
                #[cfg(feature = "images")]
                &mut |p| {
                    let name = (p.image.get(), p.frame, p.pixel_revision);
                    let at = match sent.iter().position(|n| *n == name) {
                        Some(at) => at,
                        None => {
                            sent.push(name);
                            new.push((sent.len(), p.clone()));
                            sent.len() - 1
                        }
                    };
                    u32::try_from(at + 1).unwrap()
                },
            )
            .unwrap();
        #[cfg(feature = "images")]
        for (id, p) in new {
            let bytes = pixel_bytes(p.pixels.as_slice());
            let file = protocol::write_sealed("picture", &bytes).unwrap();
            let message = FromSession::Picture {
                id: u32::try_from(id).unwrap(),
                width: p.image_width,
                height: p.image_height,
            };
            self.send(&message, Some(file.as_fd()));
        }
        frame.answered = answered;
        frame.ended = ended;
        self.send(&FromSession::Frame(frame), None);
        frame
    }

    /// Sends a text of `kind` in a sealed memory file.
    pub(crate) fn text(&self, kind: protocol::TextKind, bytes: &[u8]) {
        let message = FromSession::Text {
            kind,
            bytes: u32::try_from(bytes.len()).unwrap(),
        };
        match bytes.is_empty() {
            true => self.send(&message, None),
            false => {
                let file = protocol::write_sealed("text", bytes).unwrap();
                self.send(&message, Some(file.as_fd()));
            }
        }
    }
}

/// Reads what waits, and gives the frames taken and the messages refused.
fn read(remote: &mut Remote) -> (usize, usize) {
    let read = remote.read();
    assert!(!read.more && !read.closed);
    (read.frames, read.refused)
}

/// Feeds `bytes` to `term` as its program's output.
pub(crate) fn feed(term: &mut Terminal, bytes: &str) {
    let mut bytes = bytes.as_bytes();
    while !bytes.is_empty() {
        let taken = term.input(bytes);
        let replied = !term.take_replies().is_empty();
        assert!(taken > 0 || replied, "the terminal takes its input");
        bytes = &bytes[taken..];
    }
}

/// A placement as the renderer draws it: its keys and revisions are
/// each store's own names, which differ between the session's store and
/// the compositor's copies.
#[cfg(feature = "images")]
fn drawn(p: &vtium_image::FramePlacement) -> vtium_image::FramePlacement {
    vtium_image::FramePlacement {
        key: vtium_image::PlacementKey::new(0),
        image: vtium_image::ImageKey::new(0),
        revision: 0,
        pixel_revision: 0,
        kind: "",
        ..p.clone()
    }
}

/// Holds the frame `got` gives to the one `want` gives: every cell the
/// renderer reads, and each value of the frame beside the cells.
pub(crate) fn assert_draws_alike(want: &Snapshot, got: &Snapshot, what: &str) {
    let (want, got) = (want.frame(Age::NEVER), got.frame(Age::NEVER));
    assert_eq!(want.rows(), got.rows(), "{what}: rows");
    for row in 0..want.rows() {
        let (a, b): (Vec<_>, Vec<_>) = (want.cells(row).collect(), got.cells(row).collect());
        assert_eq!(a, b, "{what}: row {row}'s cells");
        assert_eq!(want.size(row), got.size(row), "{what}: row {row}'s size");
        assert_eq!(
            want.sized_runs(row),
            got.sized_runs(row),
            "{what}: row {row}'s runs"
        );
    }
    #[cfg(feature = "scroll-pan")]
    for row in want.captured() {
        let (a, b): (Vec<_>, Vec<_>) = (want.cells_at(row).collect(), got.cells_at(row).collect());
        assert_eq!(a, b, "{what}: row {row} above's cells");
    }
    let selected = |f: &vtium_term::Frame<'_>| -> Vec<std::ops::Range<usize>> {
        (0..f.rows())
            .map(|r| f.selection().get(r).cloned().unwrap_or(0..0))
            .collect()
    };
    assert_eq!(selected(&want), selected(&got), "{what}: selection");
    let shown = |f: &vtium_term::Frame<'_>| {
        let c = f.cursor();
        c.visible.then_some(c)
    };
    assert_eq!(shown(&want), shown(&got), "{what}: cursor");
    assert_eq!(want.reverse(), got.reverse(), "{what}: reverse video");
    assert_eq!(want.palette(), got.palette(), "{what}: palette");
    assert_eq!(want.hovered(), got.hovered(), "{what}: hovered link");
    assert_eq!(want.link_hints(), got.link_hints(), "{what}: link hints");
    #[cfg(feature = "images")]
    {
        let placed =
            |f: &vtium_term::Frame<'_>| -> Vec<_> { f.placements().iter().map(drawn).collect() };
        assert_eq!(placed(&want), placed(&got), "{what}: placements");
    }
}

/// A session's terminal in one process, for the same script.
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn local(cols: usize, rows: usize, scrollback: usize) -> Local {
    let mut terminal = Terminal::new(cols, rows, scrollback);
    terminal.screen_mut().set_scrollback_max(scrollback);
    let sync = crate::sync::Sync::new(std::time::Duration::ZERO, terminal.sync_frames());
    let clock: crate::term::Clock = std::rc::Rc::new(std::time::Instant::now);
    Local::new(crate::term::Term::new(
        terminal,
        sync,
        crate::blink::Blink::new(false),
        clock,
    ))
}

/// Turns on sixel and kitty pictures in `terminal`, at the test's cell.
#[cfg(feature = "images")]
fn pictures_on(terminal: &mut Terminal) {
    use vtium_term::ImageString;
    use vtium_term::images::{Kitty, Sixel, Switches};
    terminal.screen_mut().set_image_limit(1 << 26);
    terminal.set_image_switches(Switches {
        sixel: true,
        kitty: true,
        iterm2: false,
    });
    terminal.set_image_handler(ImageString::Sixel, Some(Box::new(Sixel::default())));
    terminal.set_image_handler(ImageString::Kitty, Some(Box::new(Kitty::default())));
    terminal
        .screen_mut()
        .set_image_cell(CELL.0, CELL.1)
        .unwrap();
}

/// The compositor's offer of pictures: a budget of `limit` bytes.
#[cfg(feature = "images")]
fn offer(remote: &mut Remote, limit: u64) {
    remote.offer(&crate::term::Offer {
        limit,
        switches: vtium_image::Switches {
            sixel: true,
            kitty: true,
            iterm2: false,
        },
        cell: CELL,
    });
}

/// The script, in the parts each frame ends: styles and links, clusters,
/// sized runs and line sizes, scrolling into the scrollback, reverse
/// video and the cursor, right-to-left text, a picture, and a view
/// scrolled back.
const SCRIPT: &[&str] = &[
    "\x1b]4;1;rgb:12/34/56\x1b\\\x1b[1;31mred\x1b[0m \x1b]8;;https://a.example\x1b\\link\x1b]8;;\x1b\\ \x1b[4:3;58;5;2mcurl\x1b[0m",
    "\r\ne\u{301}\u{302} \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} \u{4E2D}\u{6587}",
    "\r\na\x1b]66;s=2;AB\x1b\\b\r\n\r\n\x1b#6wide",
    "\r\n\x1b[42mfill\x1b[K\x1b[0m\r\none\r\ntwo\r\nthree\r\nfour",
    "\x1b[?5h\x1b]12;rgb:ff/00/80\x1b\\\x1b[5 q",
    "\r\nabc \u{5E9}\u{5DC}\u{5D5}\u{5DD} (1) def",
    "\r\nxy\x1bP0;1;0q#1;2;100;0;0#1!20~-!20~\x1b\\z",
    "\x1b[?5l\x1b[2J\x1b[Hlast",
];

// The compositor draws a console whose session runs in a session process
// as the console draws in one process, frame after frame of the same
// script: each frame crosses the socket and the screen file, its pictures
// cross whole, and the compositor tells the session process when it may
// write again.
//
// References:
// - ADR-1400 D4, "The third slice's design": the session side in one process and the split draw through the same values.
#[test]
fn the_compositor_draws_what_local_draws_for_the_same_script() {
    let (mut stand, mut remote) = pair(24, 6, 50);
    let mut local = local(24, 6, 50);
    #[cfg(feature = "images")]
    {
        pictures_on(&mut stand.terminal);
        pictures_on(&mut local.term_mut().terminal);
        offer(&mut remote, 1 << 26);
    }
    stand.messages();
    stand.screen();
    for (i, part) in SCRIPT.iter().enumerate() {
        feed(&mut stand.terminal, part);
        feed(&mut local.term_mut().terminal, part);
        stand.frame(0);
        assert_eq!(read(&mut remote), (1, 0), "part {i}: the frame is taken");
        remote.turn_end(false);
        assert_eq!(
            stand.told(),
            [ToSession::Drawn { owed: false }],
            "part {i}: the session may write again"
        );
        let (got, _) = remote.mirror().snapshot();
        let want = Snapshot::take(&local.term().terminal);
        assert_draws_alike(&want, &got, &format!("part {i}"));
        #[cfg(feature = "images")]
        if part.contains("\x1bP") {
            assert_eq!(
                got.frame(Age::NEVER).placements().len(),
                1,
                "the sixel shows"
            );
        }
    }
    // the view scrolled back, with a selection
    for term in [&mut stand.terminal, &mut local.term_mut().terminal] {
        term.screen_mut().scroll_view_up(3);
        term.screen_mut().select_start(2, 0);
        term.screen_mut().select_to(10, 2);
    }
    stand.frame(0);
    assert_eq!(read(&mut remote), (1, 0));
    let (got, _) = remote.mirror().snapshot();
    let want = Snapshot::take(&local.term().terminal);
    assert_draws_alike(&want, &got, "scrolled back");
    assert!(remote.take_notices().is_empty(), "nothing was refused");
}

// A picture past 512 MiB, the most the protocol carries, shows its
// notice; so does one of 512 MiB past the console's budget, which the
// compositor refuses before it reads a byte of it.
//
// References:
// - ADR-1400 D4, the note of 2026-12-02 on the protocol's bounds: a picture's bytes are capped at 512 MiB, and each refusal shows a notice.
#[cfg(feature = "images")]
#[test]
fn a_picture_past_its_bounds_shows_its_notice() {
    assert_eq!(
        protocol::PICTURE_BYTES_MAX,
        512 << 20,
        "the notice's figure"
    );
    let (stand, mut remote) = pair(10, 4, 0);
    offer(&mut remote, 192 << 20);
    let file = protocol::write_sealed("picture", &[0; 4]).unwrap();
    // 16384 by 8193 pixels: one row past 512 MiB
    let past = FromSession::Picture {
        id: 1,
        width: 16384,
        height: 8193,
    };
    stand.send(&past, Some(file.as_fd()));
    assert_eq!(read(&mut remote), (0, 1));
    assert_eq!(remote.take_notices(), [notice::words::PICTURE_TOO_LARGE]);
    // 16384 by 8192 pixels: 512 MiB, which the protocol carries
    let at = FromSession::Picture {
        id: 1,
        width: 16384,
        height: 8192,
    };
    stand.send(&at, Some(file.as_fd()));
    assert_eq!(read(&mut remote), (0, 1));
    assert_eq!(remote.take_notices(), [notice::words::PICTURE_OVER_BUDGET]);
    assert_eq!(remote.pictures.bytes, 0, "nothing is held");
}

// A paste past 16 MiB is not sent and shows its notice; a paste of
// 16 MiB crosses whole, in a sealed memory file.
//
// References:
// - ADR-1400 D4, the note of 2026-12-02 on the protocol's bounds: pasted text is capped at 16 MiB, and the refusal shows a notice.
#[test]
fn a_paste_past_16_mib_shows_its_notice() {
    assert_eq!(protocol::PASTE_BYTES_MAX, 16 << 20, "the notice's figure");
    let (stand, mut remote) = pair(10, 4, 0);
    stand.messages();
    let paste = vec![b'a'; (16 << 20) + 1];
    remote.input(Input::Paste(&paste));
    assert_eq!(remote.take_notices(), [notice::words::PASTE_TOO_LARGE]);
    assert!(stand.messages().is_empty(), "nothing is sent");
    remote.input(Input::Paste(&paste[1..]));
    assert!(remote.take_notices().is_empty());
    let messages = stand.messages();
    let [(ToSession::Paste { bytes }, Some(file))] = messages.as_slice() else {
        panic!("one paste with its file: {messages:?}");
    };
    assert_eq!(*bytes, 16 << 20);
    let text = protocol::read_sealed(file, u64::from(*bytes)).unwrap();
    assert_eq!(text, paste[1..]);
}

// A copy's answer past 16 MiB shows its notice. So does one that is not
// UTF-8, and a link's address past the bound of one. An answer to a copy
// the compositor did not ask for is dropped, and the answer to the copy
// asked for comes through.
//
// References:
// - ADR-1400 D4, the note of 2026-12-02 on the protocol's bounds: copied text is capped at 16 MiB, and the refusal shows a notice.
// - ADR-1400 D4, the note of 2026-12-02 on the selection and the links: a link's address holds at most 2083 bytes.
#[test]
fn a_copy_past_its_bounds_shows_its_notice() {
    assert_eq!(protocol::COPY_BYTES_MAX, 16 << 20, "the notice's figure");
    let (stand, mut remote) = pair(10, 4, 0);
    stand.messages();
    let id = remote.copy(Copy::Selection).unwrap();
    assert_eq!(
        stand.told(),
        [ToSession::Copy {
            id,
            what: protocol::CopyWhat::Selection
        }]
    );
    // the reader refuses the length before it reads the file
    let file = protocol::write_sealed("text", b"x").unwrap();
    let past = FromSession::Text {
        kind: protocol::TextKind::Copied(id),
        bytes: (16 << 20) + 1,
    };
    stand.send(&past, Some(file.as_fd()));
    assert_eq!(read(&mut remote), (0, 1));
    assert_eq!(remote.take_notices(), [notice::words::COPY_TOO_LARGE]);
    assert_eq!(remote.take_copied(), None);
    // not UTF-8
    let id = remote.copy(Copy::Selection).unwrap();
    stand.text(protocol::TextKind::Copied(id), b"\xff\xfe");
    assert_eq!(read(&mut remote), (0, 1));
    assert_eq!(remote.take_notices(), [notice::words::COPY_REFUSED]);
    // a link's address past 2083 bytes
    let id = remote.copy(Copy::Link(LinkId::new(1))).unwrap();
    stand.text(protocol::TextKind::Copied(id), &[b'a'; 2084]);
    assert_eq!(read(&mut remote), (0, 1));
    assert_eq!(remote.take_notices(), [notice::words::COPY_REFUSED]);
    assert_eq!(remote.take_copied(), None);
    // an answer nobody asked for, then the one asked for
    let id = remote.copy(Copy::Selection).unwrap();
    stand.text(protocol::TextKind::Copied(id + 7), b"other");
    stand.text(protocol::TextKind::Copied(id), b"asked");
    assert_eq!(read(&mut remote), (0, 1), "the stray answer is refused");
    assert!(remote.take_notices().is_empty());
    assert_eq!(
        remote.take_copied(),
        Some(Copied {
            id,
            what: protocol::CopyWhat::Selection,
            text: "asked".to_owned()
        })
    );
    assert_eq!(remote.take_copied(), None, "the stray answer is dropped");
    // an empty selection answers with no file
    let id = remote.copy(Copy::Selection).unwrap();
    stand.text(protocol::TextKind::Copied(id), b"");
    assert_eq!(read(&mut remote), (0, 0));
    assert_eq!(remote.take_copied().map(|c| c.text), Some(String::new()));
}

// A session process that the broker starts again gets the state the
// compositor set: the settings, the display's size before the grid, the
// grid, focus, whether the console shows and the cell under the pointer,
// so Ctrl still shows the address of the link there; and the mirror shows an
// empty screen of the console's grid until the new process's first frame.
//
// References:
// - ADR-1400 D4, "When the drawer dies": a new session process shows an empty screen.
#[test]
fn a_restarted_session_process_gets_its_state_and_an_empty_screen() {
    let (mut stand, mut remote) = pair(12, 3, 0);
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let settings = crate::head::terminal_settings(
        &config,
        crate::head::scrollback(&config, (1000, 100), 1 << 20),
        config.palette(),
    );
    remote.take_settings(&settings, Recolor::Now);
    remote.input(Input::Focus(true));
    remote.input(Input::Shown(true));
    remote.input(Input::Hover {
        at: Some((2, 1)),
        ctrl: true,
    });
    stand.messages();
    stand.screen();
    feed(&mut stand.terminal, "before the restart");
    stand.frame(0);
    remote.read();
    let (shown, _) = remote.mirror().snapshot();
    assert!(
        shown
            .frame(Age::NEVER)
            .cells(0)
            .any(|c| matches!(c.glyph, Glyph::Char('b'))),
        "the old process's screen shows"
    );
    // the new process
    let (compositor, session) = Link::pair().unwrap();
    remote.restart(compositor);
    let stand = Stand {
        link: session,
        terminal: Terminal::new(12, 3, 0),
        encoder: None,
        #[cfg(feature = "images")]
        sent: Vec::new(),
    };
    let messages = stand.messages();
    let kinds: Vec<_> = messages.iter().map(|(m, _)| m).collect();
    let grid = protocol::Grid {
        cols: 12,
        rows: 3,
        cell_width: CELL.0,
        cell_height: CELL.1,
    };
    assert!(
        matches!(
            kinds.as_slice(),
            [
                ToSession::Settings { .. },
                ToSession::DisplaySize {
                    width: 96,
                    height: 48
                },
                ToSession::Size(g),
                ToSession::Focus(true),
                ToSession::Shown(true),
                ToSession::Hover(protocol::Hover {
                    at: Some((2, 1)),
                    ctrl: true
                }),
            ] if *g == grid
        ),
        "{kinds:?}"
    );
    let (ToSession::Settings { bytes, .. }, Some(file)) = &messages[0] else {
        panic!("the settings come with their record");
    };
    let record = protocol::read_sealed(file, u64::from(*bytes)).unwrap();
    let record = protocol::Settings::decode(&record).unwrap();
    assert_eq!(record, super::record(&settings), "the same record again");
    let (empty, _) = remote.mirror().snapshot();
    let f = empty.frame(Age::NEVER);
    assert_eq!(f.rows(), 3, "laid out for the console's grid");
    assert!(
        (0..3).all(|r| f
            .cells(r)
            .all(|c| matches!(c.glyph, Glyph::Empty | Glyph::Char(' ')))),
        "an empty screen"
    );
}

// A session process that has ended, as vtium's root process ends it when
// the console's program exits, leaves the compositor a socket whose other
// end is closed. The first send that finds it so counts the socket closed,
// and the remote sends nothing more. A read that finds it closed with
// messages the process never read stops reading. Neither leaves a line in
// the journal, since the root process logs a session process that dies.
//
// References:
// - ADR-1400 D4, the later note of 2026-12-02 on a restarted session process: a send to an ended session process.
#[test]
fn a_session_process_that_ended_counts_its_socket_closed_and_leaves_no_line() {
    let (stand, mut remote) = pair(10, 4, 0);
    crate::getty::tests::logged();
    assert!(!remote.closed());
    drop(stand);
    remote.input(Input::Focus(true));
    assert!(remote.closed(), "the send found the socket closed");
    // a process that ended with messages it never read
    let (stand, mut remote) = pair(10, 4, 0);
    drop(stand);
    assert!(remote.read().closed, "the read found the socket closed");
    assert_eq!(crate::getty::tests::logged(), Vec::<String>::new());
}

// Each check the compositor makes of a session process's messages
// refuses the message it fails, and changes nothing: a screen file for
// another grid or without its seals, a frame before any screen file or
// answering more keys than were sent, a frame whose rows lie past the
// grid, a picture whose file is unsealed or of another size, a picture
// dropped that the compositor does not hold, and a clipboard text that is
// not UTF-8. The session process may still write again after a refused
// frame.
#[test]
fn each_check_refuses_what_fails_it() {
    let (mut stand, mut remote) = pair(10, 4, 0);
    stand.messages();
    // a frame before any screen file
    let frame = protocol::Frame::default();
    stand.send(&FromSession::Frame(frame), None);
    assert_eq!(read(&mut remote), (0, 1), "no screen file yet");
    remote.turn_end(false);
    assert_eq!(stand.told(), [ToSession::Drawn { owed: false }]);
    // a screen file for another grid
    let other = protocol::Layout { cols: 9, rows: 4 };
    let writer = protocol::ScreenWriter::new(other).unwrap();
    stand.send(&FromSession::Screen { layout: other }, Some(writer.as_fd()));
    stand.send(&FromSession::Frame(frame), None);
    assert_eq!(read(&mut remote), (0, 2), "a screen of another grid");
    // a screen file without its seals
    let layout = protocol::Layout { cols: 10, rows: 4 };
    let bare = rustix::fs::memfd_create("screen", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
    rustix::fs::ftruncate(&bare, layout.bytes()).unwrap();
    stand.send(&FromSession::Screen { layout }, Some(bare.as_fd()));
    stand.send(&FromSession::Frame(frame), None);
    assert_eq!(read(&mut remote), (0, 2), "an unsealed screen file");
    // the right screen file, and a frame that answers more keys than
    // were sent
    stand.screen();
    remote.input(Input::Key(&vtium_term::Key::press(
        0x61,
        0x61,
        vtium_term::Mods::empty(),
        Some('a'),
    )));
    stand.messages();
    feed(&mut stand.terminal, "seen");
    stand.frame(2);
    assert_eq!(read(&mut remote), (0, 1), "a key never sent");
    // the session's encoder counts the refused frame's rows as sent, so
    // they cross again only once they change
    feed(&mut stand.terminal, "\rseen");
    stand.frame(1);
    assert_eq!(read(&mut remote), (1, 0), "one key sent, one answered");
    assert_eq!(remote.answered(), 1);
    // a frame whose rows lie past the grid
    let past = protocol::Frame {
        first: 0,
        end: 5,
        ..frame
    };
    stand.send(&FromSession::Frame(past), None);
    assert_eq!(read(&mut remote), (0, 1), "rows past the grid");
    let (kept, _) = remote.mirror().snapshot();
    assert!(
        kept.frame(Age::NEVER)
            .cells(0)
            .any(|c| matches!(c.glyph, Glyph::Char('s'))),
        "the frame before stays"
    );
    // a clipboard text that is not UTF-8
    stand.text(protocol::TextKind::Clipboard, b"\xff");
    assert_eq!(read(&mut remote), (0, 1));
    assert_eq!(
        remote.request(Kind::Clipboard, true),
        None,
        "a text that is not UTF-8"
    );
    stand.text(protocol::TextKind::Clipboard, b"hi");
    assert_eq!(read(&mut remote), (0, 0));
    assert_eq!(
        remote.request(Kind::Clipboard, true),
        Some(Request::Clipboard(b"hi".to_vec()))
    );
    #[cfg(feature = "images")]
    {
        offer(&mut remote, 1 << 20);
        let picture = FromSession::Picture {
            id: 3,
            width: 2,
            height: 2,
        };
        // a picture whose file can still be written
        let open = rustix::fs::memfd_create("picture", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
        rustix::fs::ftruncate(&open, 16).unwrap();
        stand.send(&picture, Some(open.as_fd()));
        assert_eq!(read(&mut remote), (0, 1));
        assert_eq!(remote.take_notices(), [notice::words::PICTURE_REFUSED]);
        // a picture whose file holds another size
        let short = protocol::write_sealed("picture", &[0xff; 12]).unwrap();
        stand.send(&picture, Some(short.as_fd()));
        assert_eq!(read(&mut remote), (0, 1));
        assert_eq!(remote.take_notices(), [notice::words::PICTURE_REFUSED]);
        assert_eq!(remote.pictures.bytes, 0, "nothing is held");
        // the right one is held, within the budget
        let whole = protocol::write_sealed("picture", &[0xff; 16]).unwrap();
        stand.send(&picture, Some(whole.as_fd()));
        assert_eq!(read(&mut remote), (0, 0));
        assert!(remote.take_notices().is_empty());
        assert_eq!(remote.pictures.bytes, 16);
        // a picture dropped that the compositor does not hold
        stand.send(&FromSession::PictureGone { id: 4 }, None);
        assert_eq!(read(&mut remote), (0, 1), "picture 4 is not held");
        assert_eq!(remote.pictures.bytes, 16, "picture 3 stays");
        stand.send(&FromSession::PictureGone { id: 3 }, None);
        assert_eq!(read(&mut remote), (0, 0));
        assert_eq!(remote.pictures.bytes, 0, "picture 3 is dropped");
    }
}

// A session's trial of a look reaches the head as a font request does:
// it waits while the console is hidden, and the head that takes it owes
// its `Answered`. The head's outcome crosses back with the look's name,
// before that `Answered`, for the session's `trial:?`.
//
// References:
// - The UI spec's rules on every screen, rule 5: `trial:?` reads the trial's outcome.
// - ADR-1400 D4, the later note of 2026-12-02 on the compositor's messages: a session process stays paused until its `Answered` arrives.
#[test]
fn a_look_s_trial_reaches_the_head_and_its_outcome_crosses_back() {
    let (stand, mut remote) = pair(10, 4, 0);
    stand.messages();
    let look = "[look warm]\npalette = nord\n";
    stand.text(protocol::TextKind::Look, look.as_bytes());
    remote.read();
    assert_eq!(remote.request(Kind::Font, false), None, "hidden, it waits");
    assert_eq!(
        remote.request(Kind::Font, true),
        Some(Request::Look(look.to_owned()))
    );
    remote.answer(Answer::TrialOutcome {
        outcome: vtium_term::TrialOutcome::Running,
        name: "warm",
    });
    remote.turn_end(false);
    let messages = stand.messages();
    let [
        (
            ToSession::Outcome {
                outcome: protocol::TrialOutcome::Running,
                bytes: 4,
            },
            Some(file),
        ),
        (ToSession::Answered(protocol::Asked::Font), None),
    ] = messages.as_slice()
    else {
        panic!("the outcome, then the request's answer: {messages:?}");
    };
    assert_eq!(protocol::read_sealed(file, 4).unwrap(), b"warm");
}

// The session's requests reach the head as a console's in one process
// does, a hidden console's font, grid and blank waiting until it is
// shown. A font, grid or display request the head takes is owed its
// `Answered`, sent at the turn's end after the messages that carried it
// out; a grid request whose search waits for the font helper is answered
// once the search ends.
//
// References:
// - ADR-1400 D4, the later note of 2026-12-02 on the compositor's messages: a session process stays paused until its `Answered` arrives.
#[test]
fn the_session_s_requests_reach_the_head_and_are_answered() {
    let (stand, mut remote) = pair(10, 4, 0);
    stand.messages();
    stand.send(&FromSession::Bell, None);
    stand.text(
        protocol::TextKind::Font(Some(protocol::FontTrial::Start { points: Some(12) })),
        b"unscii-8",
    );
    stand.send(
        &FromSession::Resize {
            cols: protocol::Extent::Cells(30),
            rows: protocol::Extent::Keep,
        },
        None,
    );
    stand.send(
        &FromSession::Display(protocol::DisplayRequest::Background),
        None,
    );
    stand.send(
        &FromSession::Blank(protocol::Blank {
            timeout: Some(Some(5)),
            wake: true,
        }),
        None,
    );
    stand.send(&FromSession::ImageHelper, None);
    remote.read();
    // hidden: the head's kinds wait
    assert_eq!(remote.request(Kind::Font, false), None);
    assert_eq!(remote.request(Kind::Grid, false), None);
    assert_eq!(remote.request(Kind::Blank, false), None);
    assert_eq!(remote.request(Kind::Bell, false), Some(Request::Bell));
    assert_eq!(remote.request(Kind::Bell, false), None, "taken once");
    assert_eq!(
        remote.request(Kind::Display, false),
        Some(Request::Display(vtium_term::DisplayRequest::Background))
    );
    assert!(remote.take_image_helper_ask());
    // shown
    assert_eq!(
        remote.request(Kind::Font, true),
        Some(Request::Font(FontRequest {
            name: "unscii-8".to_owned(),
            trial: Some(vtium_term::FontTrial::Start { points: Some(12) }),
        }))
    );
    assert_eq!(
        remote.request(Kind::Grid, true),
        Some(Request::Grid(GridRequest {
            rows: vtium_term::Extent::Keep,
            cols: vtium_term::Extent::Cells(30),
        }))
    );
    assert_eq!(
        remote.request(Kind::Blank, true),
        Some(Request::Blank(BlankRequest {
            timeout: Some(BlankTimeout::Minutes(5)),
            wake: true,
        }))
    );
    // the head carries the font out, and the grid's search waits
    remote.answer(Answer::FontName("unscii-8"));
    remote.answer(Answer::GridWaits(GridRequest {
        rows: vtium_term::Extent::Keep,
        cols: vtium_term::Extent::Cells(30),
    }));
    remote.turn_end(false);
    let told = stand.told();
    assert_eq!(
        told,
        [
            ToSession::FontName { bytes: 8 },
            ToSession::Answered(protocol::Asked::Display),
            ToSession::Answered(protocol::Asked::Font),
        ],
        "the font is answered after its name, and the grid waits"
    );
    assert!(remote.grid_waits().is_some());
    remote.answer(Answer::GridDone);
    remote.turn_end(false);
    assert_eq!(
        stand.told(),
        [ToSession::Answered(protocol::Asked::Grid)],
        "the grid is answered once its search ends"
    );
    remote.answer(Answer::GridDone);
    remote.turn_end(false);
    assert!(stand.told().is_empty(), "each request is answered once");
}

// Each input the compositor gives a console reaches its session process
// as the message of the same meaning.
#[test]
fn each_input_crosses_as_its_message() {
    let (stand, mut remote) = pair(10, 4, 0);
    stand.messages();
    let key = vtium_term::Key::press(
        0x61,
        0x61,
        vtium_term::Mods::CTRL.union(vtium_term::Mods::NUM),
        Some('a'),
    );
    remote.input(Input::Key(&key));
    remote.input(Input::Report(Report {
        cell: (3, 2),
        pixel: (30, 40),
        button: vtium_term::MouseButton::Right,
        event: vtium_term::MouseEvent::Release,
        mods: vtium_term::Mods::SHIFT,
    }));
    remote.input(Input::Hover {
        at: Some((1, 2)),
        ctrl: true,
    });
    remote.input(Input::Select(Select::Word(4, 1)));
    remote.input(Input::Wheel { up: true, lines: 3 });
    remote.input(Input::Scroll {
        up: false,
        lines: 7,
    });
    remote.input(Input::Prompt { up: true });
    remote.input(Input::Hints(Hints::Show("ab")));
    remote.input(Input::Reset);
    remote.reach(4);
    remote.answer(Answer::HoldReplies);
    remote.answer(Answer::SendHeldReplies);
    remote.answer(Answer::NoTrial);
    let told = stand.told();
    assert_eq!(
        told,
        [
            ToSession::Key(protocol::Key {
                event: protocol::KeyEvent::Press,
                keysym: 0x61,
                unshifted: 0,
                shifted: 0,
                base: None,
                ascii: 0x61,
                text: Some('a'),
                mods: 4 | 32,
            }),
            ToSession::Pointer(protocol::Pointer {
                action: protocol::PointerAction::Release,
                button: protocol::PointerButton::Right,
                col: 3,
                row: 2,
                x: 30,
                y: 40,
                mods: 1,
            }),
            ToSession::Hover(protocol::Hover {
                at: Some((1, 2)),
                ctrl: true,
            }),
            ToSession::Select(protocol::Select::Word(4, 1)),
            ToSession::Wheel { lines: -3 },
            ToSession::ScrollView { lines: 7 },
            ToSession::Prompt { up: true },
            ToSession::Hints(protocol::HintStep::Show(
                protocol::Letters::new("ab").unwrap()
            )),
            ToSession::Reset,
            ToSession::Reach { above: 4 },
            ToSession::HoldReplies(true),
            ToSession::HoldReplies(false),
            ToSession::Trial {
                bytes: 0,
                points: None
            },
        ]
    );
    // a note crosses as text
    remote.input(Input::Note(Some("Copied".to_owned())));
    let messages = stand.messages();
    let [(ToSession::Note { bytes: 6 }, Some(file))] = messages.as_slice() else {
        panic!("a note with its text: {messages:?}");
    };
    assert_eq!(protocol::read_sealed(file, 6).unwrap(), b"Copied");
}

// The settings record carries what the console's terminal takes from
// vtium.conf, `blink-text` among them, which the record reads back from
// the blink phases, and `smooth-scroll`, DECSCLM's start, in a build that
// slides.
//
// References:
// - ADR-1310 D8: `smooth-scroll` sets DECSCLM's start.
#[test]
fn the_settings_record_carries_the_configuration() {
    let config = |args: &[&str]| {
        let args: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
        crate::config::load(&args, &mut |_: &std::path::Path| Ok(None)).config
    };
    let settings = |args: &[&str]| {
        let config = config(args);
        crate::head::terminal_settings(
            &config,
            crate::head::scrollback(&config, (1000, 100), 1 << 20),
            config.palette(),
        )
    };
    let plain = record(&settings(&[]));
    assert_eq!(plain.blink_text, protocol::BlinkText::Partial);
    assert!(plain.blink);
    let off = record(&settings(&["--blink-text=off"]));
    assert_eq!(off.blink_text, protocol::BlinkText::Off);
    let full = record(&settings(&["--blink-text=full"]));
    assert_eq!(full.blink_text, protocol::BlinkText::Full);
    let ops = record(&settings(&["--allow-window-ops", "--no-backspace-delete"]));
    assert!(ops.window_ops && !ops.backspace_delete);
    assert!(!plain.window_ops && plain.backspace_delete);
    let term = record(&settings(&["--term=vtium-test"]));
    assert_eq!(term.term, "vtium-test");
    let smooth = record(&settings(&["--smooth-scroll=on"]));
    assert!(!plain.smooth_scroll);
    assert_eq!(smooth.smooth_scroll, cfg!(feature = "smooth-scroll"));
    // the record reads back as the protocol's reader checks it
    let bytes = plain.encode();
    assert_eq!(protocol::Settings::decode(&bytes).unwrap(), plain);
}

// Only a frame that ends a synchronized update is owed: the session
// process waits for the displays only after such a frame, so a display
// that still owes a frame from elsewhere, as from before the process
// started again, says nothing to it. A frame that ends an update says so
// to one pass of drawing, and the compositor says that it is owed until
// the displays take it, then once that none owes it.
//
// References:
// - ADR-1401 D2, the later note of 2026-12-03: every finished frame of a synchronized update is drawn under session processes too.
#[test]
fn only_a_frame_that_ends_an_update_is_owed() {
    let (mut stand, mut remote) = pair(10, 4, 0);
    stand.messages();
    stand.screen();
    feed(&mut stand.terminal, "a");
    stand.frame(0);
    assert_eq!(read(&mut remote), (1, 0));
    assert!(!remote.take_frame_end(), "the frame ends no update");
    remote.turn_end(true);
    assert_eq!(
        stand.told(),
        [ToSession::Drawn { owed: false }],
        "a frame that ends no update is not owed"
    );
    remote.turn_end(false);
    assert_eq!(stand.told(), [], "nothing more follows");
    feed(&mut stand.terminal, "b");
    stand.frame_ending(0, true);
    assert_eq!(read(&mut remote), (1, 0));
    assert!(remote.take_frame_end(), "the frame ends an update");
    assert!(!remote.take_frame_end(), "one pass takes the end");
    remote.turn_end(true);
    assert_eq!(stand.told(), [ToSession::Drawn { owed: true }]);
    remote.turn_end(true);
    assert_eq!(stand.told(), [], "nothing more while it is owed");
    remote.turn_end(false);
    assert_eq!(
        stand.told(),
        [ToSession::Drawn { owed: false }],
        "the displays took it"
    );
    remote.turn_end(true);
    assert_eq!(stand.told(), [], "the end is not owed again");
}
