//! A console whose session runs in a session process, against the
//! stand-in session process of the remote's tests: what the head draws,
//! sends and shows through [`Session`] once its remote is attached.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use vtium_session_protocol::{self as protocol, FromSession, ToSession};
use vtium_term::{Age, Key, KeyEvent, Mods};

use super::*;
use crate::head::Head;
use crate::head::remote::tests::{CELL, Stand, assert_draws_alike, feed, stand};

/// The grid of every test, 80 by 64 pixels in `CELL`.
const GRID: (usize, usize) = (10, 4);

/// A session on a terminal of the default configuration, of `GRID`,
/// whose program has not started.
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn session() -> Session {
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let term = crate::head::terminal(&config, GRID, 0, Rc::new(Instant::now));
    let mut session = Session::new(Local::new(term));
    session.input(Input::Size {
        cell: CELL,
        display: (80, 64),
    });
    session.input(Input::Resize {
        cols: GRID.0,
        rows: GRID.1,
    });
    session
}

/// A head of the default configuration whose shown console's session
/// runs in the stand-in session process that comes with it.
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn remote_head() -> (Head, Stand) {
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let term = crate::head::terminal(&config, GRID, 0, Rc::new(Instant::now));
    let mut head = Head::new("h", &config, Vec::new(), term);
    head.console.session.input(Input::Resize {
        cols: GRID.0,
        rows: GRID.1,
    });
    let (stand, link) = stand(GRID.0, GRID.1, 0);
    head.console.session.attach(Remote::new(link));
    (head, stand)
}

/// The stand-in's screen file and a frame of its terminal, which `session`
/// reads.
fn sends_frame(stand: &mut Stand, session: &mut Session, answered: u64) {
    stand.screen();
    stand.frame(answered);
    let read = session.read_remote().unwrap();
    assert_eq!((read.frames, read.refused), (1, 0), "the frame is taken");
}

// The head draws a console whose session runs in a session process from
// the frames that process sends, as it draws a console whose terminal
// runs in this process from the same bytes. The process is first sent
// the console's settings, and only then its grid, as it takes nothing
// before them; a frame read marks the screen changed for the turn, and
// the turn's end tells the process that the frame was drawn.
//
// References:
// - ADR-1400 D4, "One process for each session": the compositor draws what the session process sends.
#[test]
fn a_remote_console_draws_what_a_local_console_draws_for_the_same_bytes() {
    let bytes = "\x1b[1;31mred\x1b[0m \u{4e2d}\r\n\x1b]8;;x:a\x1b\\link\x1b]8;;\x1b\\\r\n\x1b[7mrev\x1b[2;5H";
    let mut local = session();
    feed(&mut local.term_mut().terminal, bytes);
    let mut remote = session();
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let settings = crate::head::terminal_settings(
        &config,
        crate::term::Scrollback::default(),
        vtium_term::Palette::default(),
    );
    remote.take_settings(settings, Recolor::Now);
    let (mut stand, link) = stand(GRID.0, GRID.1, 0);
    remote.attach(Remote::new(link));
    let told = stand.told();
    assert!(
        matches!(told.first(), Some(ToSession::Settings { .. })),
        "the settings come first: {told:?}"
    );
    assert!(
        told.contains(&ToSession::Size(protocol::Grid {
            cols: 10,
            rows: 4,
            cell_width: CELL.0,
            cell_height: CELL.1,
        })),
        "the grid follows: {told:?}"
    );
    assert!(!remote.changed(), "nothing came yet");
    feed(&mut stand.terminal, bytes);
    sends_frame(&mut stand, &mut remote, 0);
    assert!(remote.changed(), "the frame changed the screen");
    let (want, _) = local.present().frame();
    let mut pass = remote.present();
    let (got, _) = pass.frame();
    pass.finish(false);
    assert_draws_alike(&want, &got, "the frame");
    assert_eq!(got.cursor.row, 1, "the cursor");
    assert_eq!(got.cursor.col, 4, "the cursor");
    remote.turn_end(true);
    assert_eq!(stand.told(), [ToSession::Drawn { owed: false }]);
    assert!(!remote.changed(), "the turn ended");
    // a frame the glyph asks read is the one the displays draw
    let shown = remote.frame_shown();
    assert_eq!(
        shown.cells(0).count(),
        want.frame(Age::NEVER).cells(0).count()
    );
}

// A key typed at the head crosses to the session process as its key
// message, and the head counts it as taken at once: the key's window
// opens and the cursor's blink starts again. Its release crosses too,
// and is not counted.
//
// References:
// - ADR-1400 D4, the later note of 2026-12-02 on the input: a key crosses after the keymap.
#[test]
fn a_key_typed_at_the_head_reaches_the_session_process() {
    let (mut head, stand) = remote_head();
    let _ = stand.told();
    let press = Key::press(0x61, 0x61, Mods::empty(), Some('a'));
    let answer = head.console.session.input(Input::Key(&press));
    assert!(answer.took, "the compositor takes the key it sends");
    assert_eq!(head.console.session.keys(), 1, "the key's window opens");
    let release = Key {
        event: KeyEvent::Release,
        ..press
    };
    assert!(!head.console.session.input(Input::Key(&release)).took);
    assert_eq!(head.console.session.keys(), 1, "a release opens no window");
    let keys: Vec<_> = stand
        .told()
        .into_iter()
        .filter_map(|m| match m {
            ToSession::Key(key) => Some(key),
            _ => None,
        })
        .collect();
    assert_eq!(keys.len(), 2, "the press and the release cross: {keys:?}");
    assert_eq!(keys[0].text, Some('a'));
}

// A notice the session process's message raises shows on the head: a
// picture past the protocol's bound is refused, and the person who sent
// it is told.
//
// References:
// - ADR-1400 D4, the note of 2026-12-02 on the protocol's bounds: each refusal with a notice.
#[test]
fn a_notice_the_session_process_raises_shows_on_the_head() {
    let (mut head, stand) = remote_head();
    let file = protocol::write_sealed("picture", &[0; 4]).unwrap();
    let past = FromSession::Picture {
        id: 1,
        width: 16384,
        height: 8193,
    };
    stand.send(&past, Some(std::os::fd::AsFd::as_fd(&file)));
    let read = head.console.session.read_remote().unwrap();
    assert_eq!(read.refused, 1);
    let mut selection = None;
    head.session_answers(&mut selection);
    assert_eq!(head.notice(), Some(crate::notice::words::PICTURE_TOO_LARGE));
}

// A copy the head asks of a session process is answered later, and the
// answer goes to the seat's selection buffer; an empty answer copies
// nothing.
//
// References:
// - ADR-1400 D4, "One process for each session": a copy crosses as `Copy`, and its text comes back.
#[test]
fn a_copy_s_answer_reaches_the_selection_buffer() {
    let (mut head, stand) = remote_head();
    let _ = stand.told();
    assert_eq!(head.console.session.copy(Copy::Selection), None);
    let Some(ToSession::Copy { id, .. }) = stand.told().into_iter().last() else {
        panic!("the copy crosses");
    };
    stand.text(protocol::TextKind::Copied(id), b"copied");
    head.console.session.read_remote();
    let mut selection = Some(b"before".to_vec());
    head.session_answers(&mut selection);
    assert_eq!(selection.as_deref(), Some(&b"copied"[..]));
    head.console.session.copy(Copy::Selection);
    let Some(ToSession::Copy { id, .. }) = stand.told().into_iter().last() else {
        panic!("the copy crosses");
    };
    stand.text(protocol::TextKind::Copied(id), b"");
    head.console.session.read_remote();
    head.session_answers(&mut selection);
    assert_eq!(selection.as_deref(), Some(&b"copied"[..]), "nothing copied");
}

/// Acts on what the compositor sent the stand-in, as a session process
/// acts on it: the pointer, vtium's note and the steps of link hints
/// reach its terminal, and a copy of a link is answered with the link's
/// address.
fn serve(stand: &mut Stand) {
    for (message, fd) in stand.messages() {
        let screen = stand.terminal.screen_mut();
        match message {
            ToSession::Hover(hover) => {
                let at = hover.at.map(|(c, r)| (usize::from(c), usize::from(r)));
                screen.set_pointer(at, hover.ctrl);
            }
            ToSession::Note { bytes } => {
                let note = fd.map(|f| protocol::read_sealed(f, u64::from(bytes)).unwrap());
                screen.set_overlay_note(note.map(|n| String::from_utf8(n).unwrap()));
            }
            ToSession::Hints(protocol::HintStep::Start) => {
                let links = screen.view_links();
                let labels = crate::hints::labels(links.len());
                screen.set_link_hints(links.into_iter().zip(labels).collect());
            }
            ToSession::Hints(protocol::HintStep::End) => screen.set_link_hints(Vec::new()),
            ToSession::Copy {
                id,
                what: protocol::CopyWhat::Link(link),
            } => {
                let link = vtium_term::LinkId::new(u32::from(link));
                let address = screen.link_uri(link).unwrap_or_default().to_owned();
                stand.text(protocol::TextKind::Copied(id), address.as_bytes());
            }
            _ => {}
        }
    }
}

/// A console in this process and one in the stand-in session process,
/// both fed `bytes`, and the stand-in.
fn both(bytes: &str) -> (Session, Session, Stand) {
    let mut local = session();
    feed(&mut local.term_mut().terminal, bytes);
    let mut remote = session();
    let (mut stand, link) = stand(GRID.0, GRID.1, 0);
    remote.attach(Remote::new(link));
    feed(&mut stand.terminal, bytes);
    serve(&mut stand);
    sends_frame(&mut stand, &mut remote, 0);
    (local, remote, stand)
}

/// The overlay row the displays draw for `session`, and its text.
fn overlay_of(session: &mut Session) -> Option<(usize, String)> {
    let mut pass = session.present();
    let (snapshot, _) = pass.frame();
    pass.finish(false);
    snapshot.overlay.clone()
}

/// Gives each console the inputs `inputs` makes, lets the stand-in and
/// the compositor answer each other for a few rounds, and checks that
/// both consoles draw the overlay row `want`.
fn step(
    consoles: &mut (Session, Session, Stand),
    inputs: &dyn Fn() -> Vec<Input<'static>>,
    want: Option<(usize, &str)>,
) {
    let (local, remote, stand) = consoles;
    for input in inputs() {
        local.input(input);
    }
    for input in inputs() {
        remote.input(input);
    }
    for _ in 0..3 {
        serve(stand);
        stand.frame(0);
        remote.read_remote().unwrap();
    }
    let want = want.map(|(row, text)| (row, text.to_owned()));
    assert_eq!(overlay_of(local), want, "the local console's row");
    assert_eq!(overlay_of(remote), want, "the remote console's row");
}

fn hover(col: usize, row: usize, ctrl: bool) -> Vec<Input<'static>> {
    vec![Input::Hover {
        at: Some((col, row)),
        ctrl,
    }]
}

// A console in a session process draws the overlay row that a console in
// this process draws for the same bytes and the same pointer. While Ctrl
// is held over a link, the link's address shows on the bottom row, or on
// the top row while the pointer is on the bottom row. vtium's note shows
// in place of an address, and while link hints are on, it goes where no
// label lies, or nowhere when labels lie on both the top and the bottom
// rows. The compositor makes the row itself, since a frame carries none.
//
// References:
// - ADR-1002, section 4: the overlay row and the pointer.
// - ADR-1002, section 7: where the line of link hints goes.
// - ADR-1400 D4, the later note of 2026-12-02 on the overlay row and the blink: the compositor makes the row.
#[test]
fn a_remote_console_draws_the_overlay_row_a_local_console_draws() {
    // a link on the top row and one on the bottom row
    let bytes =
        "\x1b]8;;x:one\x1b\\one\x1b]8;;\x1b\\\r\nplain\r\n\r\n\x1b]8;;x:two\x1b\\two\x1b]8;;\x1b\\";
    let consoles = &mut both(bytes);
    step(consoles, &|| hover(1, 0, false), None);
    step(consoles, &|| hover(1, 0, true), Some((3, "x:one")));
    step(consoles, &|| hover(1, 3, true), Some((0, "x:two")));
    step(consoles, &|| hover(5, 1, true), None);
    step(consoles, &|| hover(1, 0, true), Some((3, "x:one")));
    let note = || vec![Input::Note(Some("a note".to_owned()))];
    step(consoles, &note, Some((3, "a note")));
    step(consoles, &|| hover(5, 3, true), Some((0, "a note")));
    step(consoles, &|| vec![Input::Note(None)], None);
    // labels on the top and the bottom rows leave the hint line no row
    let hints = || {
        vec![
            Input::Hints(Hints::Start),
            Input::Note(Some(crate::notice::words::LINK_HINTS.to_owned())),
        ]
    };
    step(consoles, &hints, None);
    let end = || vec![Input::Hints(Hints::End), Input::Note(None)];
    step(consoles, &end, None);
    step(consoles, &|| hover(0, 3, true), Some((0, "x:two")));
    // a label on the bottom row alone puts the hint line on the top row
    let consoles = &mut both("plain\r\n\r\n\r\n\x1b]8;;x:low\x1b\\low\x1b]8;;\x1b\\");
    step(
        consoles,
        &hints,
        Some((0, crate::notice::words::LINK_HINTS)),
    );
    step(consoles, &end, None);
}

// The overlay row of a console in a session process draws as soon as
// what it shows is known: vtium's note at once, and a link's address when
// the copy's answer comes, after the frame that names the link. Until
// then it shows no address, not even the last link's.
//
// References:
// - ADR-1400 D4, the later note of 2026-12-02 on the overlay row and the blink: the compositor makes the row.
#[test]
fn a_remote_console_s_overlay_row_draws_once_it_is_known() {
    let bytes = "\x1b]8;;x:one\x1b\\one\x1b]8;;\x1b\\ \x1b]8;;x:two\x1b\\two\x1b]8;;\x1b\\";
    let (_, mut remote, mut stand) = both(bytes);
    remote.turn_end(true);
    remote.input(Input::Hover {
        at: Some((1, 0)),
        ctrl: true,
    });
    serve(&mut stand);
    stand.frame(0);
    remote.read_remote().unwrap();
    assert_eq!(
        overlay_of(&mut remote),
        None,
        "the address is not known yet"
    );
    remote.turn_end(true);
    serve(&mut stand);
    let read = remote.read_remote().unwrap();
    assert_eq!(read.frames, 0, "only the copy's answer came");
    assert!(remote.changed(), "the address draws the screen again");
    assert_eq!(overlay_of(&mut remote), Some((3, "x:one".to_owned())));
    // over another link, the old address goes with the frame that names
    // the new link, and the new address shows once it comes
    remote.input(Input::Hover {
        at: Some((5, 0)),
        ctrl: true,
    });
    serve(&mut stand);
    stand.frame(0);
    remote.read_remote().unwrap();
    assert_eq!(overlay_of(&mut remote), None, "no other link's address");
    serve(&mut stand);
    remote.read_remote().unwrap();
    assert_eq!(overlay_of(&mut remote), Some((3, "x:two".to_owned())));
    remote.turn_end(true);
    remote.input(Input::Note(Some("now".to_owned())));
    assert!(remote.changed(), "the note draws the screen again");
    assert_eq!(overlay_of(&mut remote), Some((3, "now".to_owned())));
}

// A program's `CSI 16 ; n ]` sets the cursor's blink interval of a
// console in a session process, as it sets it in this process: the frame
// carries the interval, and the compositor's cursor timer, the timers it
// arms when the console activates and a key's restart of the blink take
// it. A reset returns it to the `blink` key's 500 ms.
//
// References:
// - ADR-1400 D4, the later note of 2026-12-02 on the overlay row and the blink: a frame carries the interval.
#[test]
fn a_programs_blink_interval_reaches_a_remote_console() {
    let (mut local, mut remote, mut stand) = both("\x1b[?12h");
    let ms = Duration::from_millis;
    assert_eq!(remote.cursor_blink(true).1, ms(500), "the blink key's pace");
    let cursor = |s: &Session| s.blink_timers().find(|(t, _)| *t == Timer::Cursor);
    for bytes in ["\x1b[16;250]", "\x1b[16;1000]", "\x1bc\x1b[?12h"] {
        feed(&mut local.term_mut().terminal, bytes);
        feed(&mut stand.terminal, bytes);
        stand.frame(0);
        remote.read_remote().unwrap();
        let want = local.cursor_blink(true);
        assert_eq!(remote.cursor_blink(true), want, "after {bytes:?}");
        assert_eq!(cursor(&remote), cursor(&local), "after {bytes:?}");
        let press = Key::press(0x61, 0x61, Mods::empty(), Some('a'));
        let blink = remote.input(Input::Key(&press)).blink;
        assert!(blink.is_some(), "the cursor blinks after {bytes:?}");
        assert_eq!(
            blink,
            local.input(Input::Key(&press)).blink,
            "after {bytes:?}"
        );
    }
    assert_eq!(remote.cursor_blink(true).1, ms(500), "a reset");
}

// A console whose session ended and starts again starts a new session
// process, which is sent the last settings record the console took, so
// a reload's keys that wait for the next session reach it: its terminal
// is made from that record. The compositor's own terminal, which
// measures clusters as the session's does, takes them at the reset too.
//
// References:
// - ADR-1406 D3, its edit of 2026-12-02: the keys that wait reach each console's next session, at the reset that starts it.
// - ADR-1400 D4, the note of 2026-12-02: the compositor sends a session process its settings at start and after each reload.
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn a_session_process_that_starts_again_takes_the_reloaded_record() {
    use vtium_term::ClusterWidth;
    let record = |args: &[&str]| {
        let args: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
        let config = crate::config::load(&args, &mut |_: &std::path::Path| Ok(None)).config;
        crate::head::terminal_settings(
            &config,
            crate::term::Scrollback::default(),
            config.palette(),
        )
    };
    let first = record(&["--term=kmscon", "--blink", "--cluster-width=double"]);
    let later = record(&[
        "--no-backspace-delete",
        "--term=xterm-256color",
        "--no-blink",
        "--cluster-width=single",
        "--text-direction=rtl",
    ]);
    let mut session = session();
    session.take_settings(first, Recolor::Now);
    let (old, link) = stand(GRID.0, GRID.1, 0);
    session.attach(Remote::new(link));
    drop(old.told());
    // the reload's record reaches the running session process, which
    // keeps the keys that wait
    session.take_settings(later, Recolor::Now);
    assert_eq!(
        session.local.term().terminal.screen().cluster_width(),
        ClusterWidth::Double
    );
    // its program ends, and starts again in a new session process
    session.end_session(true);
    assert_eq!(
        session.local.term().terminal.screen().cluster_width(),
        ClusterWidth::Single,
        "the compositor's terminal measures by the reloaded rule"
    );
    let (new, link) = stand(GRID.0, GRID.1, 0);
    session.attach(Remote::new(link));
    let messages = new.messages();
    let Some((ToSession::Settings { bytes, .. }, Some(file))) = messages.first() else {
        panic!("the settings come first, with their record");
    };
    let sent = protocol::read_sealed(file, u64::from(*bytes)).unwrap();
    let sent = protocol::Settings::decode(&sent).unwrap();
    assert!(!sent.backspace_delete);
    assert!(!sent.blink);
    assert_eq!(sent.term, "xterm-256color");
    assert_eq!(sent.cluster_width, protocol::ClusterWidth::Single);
    #[cfg(feature = "bidi")]
    assert_eq!(sent.text_direction, protocol::TextDirection::Rtl);
    let mut started = Local::from_record(&sent, GRID, Rc::new(Instant::now));
    let terminal = &mut started.term_mut().terminal;
    assert_eq!(terminal.screen().cluster_width(), ClusterWidth::Single);
    assert!(!terminal.cursor_blinks());
    terminal.take_replies();
    terminal.key(&Key::press(0xff08, 0, Mods::empty(), None));
    assert_eq!(terminal.take_replies(), [0x08]);
}

/// Whether the screen the displays draw for `session` slides its scrolls,
/// as its DECSCLM says.
#[cfg(feature = "smooth-scroll")]
fn slides(session: &mut Session) -> bool {
    let mut pass = session.present();
    let (snapshot, _) = pass.frame();
    pass.finish(false);
    snapshot.smooth
}

// A console whose session runs in a session process slides its scrolls
// by the DECSCLM the process's frames carry, as a console in this process
// slides by its terminal's. Both terminals are made from one settings
// record whose `smooth-scroll` is on, so both start set. `CSI ? 4 l` asks
// for jump scroll and `CSI ? 4 h` for smooth scroll again, and RIS returns
// to the record's state. The display's slide reads this state from the
// screen it draws.
//
// References:
// - ADR-1310 D8: DECSCLM changes whether a scroll slides, after the key sets its start.
// - ADR-1400 D4, "One process for each session": the compositor decides from the modes the frames carry.
// covers: DEC-4
#[cfg(feature = "smooth-scroll")]
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn decsclm_in_a_session_process_reaches_the_screen_the_head_slides() {
    let args = [std::ffi::OsString::from("--smooth-scroll=on")];
    let config = crate::config::load(&args, &mut |_: &std::path::Path| Ok(None)).config;
    let settings = crate::head::terminal_settings(
        &config,
        crate::term::Scrollback::default(),
        config.palette(),
    );
    let mut remote = session();
    remote.take_settings(settings, Recolor::Now);
    let (mut stand, link) = stand(GRID.0, GRID.1, 0);
    remote.attach(Remote::new(link));
    let messages = stand.messages();
    let Some((ToSession::Settings { bytes, .. }, Some(file))) = messages.first() else {
        panic!("the settings come first, with their record");
    };
    let record = protocol::read_sealed(file, u64::from(*bytes)).unwrap();
    let record = protocol::Settings::decode(&record).unwrap();
    let mut made = Local::from_record(&record, GRID, Rc::new(Instant::now));
    stand.terminal = std::mem::replace(
        &mut made.term_mut().terminal,
        vtium_term::Terminal::new(1, 1, 0),
    );
    let mut local = Session::new(Local::from_record(&record, GRID, Rc::new(Instant::now)));
    sends_frame(&mut stand, &mut remote, 0);
    assert!(slides(&mut local), "the record's smooth-scroll is on");
    assert!(slides(&mut remote), "the session process starts set");
    for (bytes, want) in [
        ("\x1b[?4l", false),
        ("\x1b[?4h", true),
        ("\x1b[?4l\x1bc", true),
    ] {
        feed(&mut local.term_mut().terminal, bytes);
        feed(&mut stand.terminal, bytes);
        stand.frame(0);
        remote.read_remote().unwrap();
        assert_eq!(
            slides(&mut local),
            want,
            "the local console after {bytes:?}"
        );
        assert_eq!(
            slides(&mut remote),
            want,
            "the remote console after {bytes:?}"
        );
    }
}

/// The process that started a session, standing in for the root process:
/// it counts each hang-up.
struct Starter(Rc<std::cell::Cell<u32>>);

impl vtium_platform::pty::Remote for Starter {
    fn hang_up(&self) {
        self.0.set(self.0.get().saturating_add(1));
    }
}

// The root process gave up on a console's session process, which kept
// ending: the console's session ends as at its program's exit. The head
// reads the end as an exit, the session process's status standing in for
// the program's, which the root process does not report once it closes
// the session. The session's end hangs the program up through the process
// that started it, the console's session no longer runs, and no key goes
// to the session process that is gone.
//
// References:
// - ADR-1400, open question 5: the console's session ends, with a notice, once the root process stops starting its session process again.
#[test]
fn a_session_whose_session_process_the_root_gave_up_on_ends() {
    use std::os::unix::process::ExitStatusExt;
    let (mut head, stand) = remote_head();
    let hung = Rc::new(std::cell::Cell::new(0));
    head.console
        .session
        .runs_elsewhere(Box::new(Starter(Rc::clone(&hung))));
    drop(stand);
    let read = head.console.session.read_remote().unwrap();
    assert!(read.closed, "the session process is gone");
    let status = std::process::ExitStatus::from_raw(11);
    head.console.session.session_process_ended(status);
    assert_eq!(head.console.session.take_exit(), Some(status));
    let id = head.console.id;
    head.exited(id, Duration::from_secs(60), false);
    assert_eq!(hung.get(), 1, "the session was hung up");
    assert!(!head.console.session.runs(), "the session still runs");
    assert!(
        head.console.session.remote().is_none(),
        "keys still go to the session process that is gone"
    );
}

/// How many times `session`'s mirror copied its screen.
fn snapshots(session: &mut Session) -> usize {
    session.remote.as_mut().unwrap().mirror().snapshots
}

// A frame the session process sends is copied out of the mirror once,
// by the pass that draws it, and not again by the read that took it:
// every display of the pass draws that one copy, and the glyph asks read
// the mirror in place.
//
// References:
// - ADR-1400 D4, the later note of 2026-12-02 on the routing: the displays draw the mirror.
#[test]
fn a_read_and_its_pass_copy_the_screen_once() {
    let (_, mut remote, _stand) = both("one\r\ntwo");
    let shown = remote.frame_shown().cells(1).count();
    let mut pass = remote.present();
    let (first, _) = pass.frame();
    let (second, _) = pass.frame();
    pass.finish(false);
    remote.turn_end(true);
    assert!(
        Arc::ptr_eq(&first, &second),
        "each display draws the pass's copy"
    );
    assert_eq!(
        snapshots(&mut remote),
        1,
        "one copy for the read and its pass"
    );
    assert_eq!(
        shown,
        first.frame(Age::NEVER).cells(1).count(),
        "the glyph asks read what the pass draws"
    );
}

// A hidden console's session process goes on sending frames, which the
// compositor reads into the mirror and copies nowhere until a display
// draws them.
#[test]
fn a_hidden_console_s_frames_take_no_copy() {
    let (_, mut remote, mut stand) = both("one");
    remote.turn_end(false);
    feed(&mut stand.terminal, "\r\ntwo");
    sends_frame(&mut stand, &mut remote, 0);
    remote.turn_end(false);
    assert_eq!(snapshots(&mut remote), 0, "no display drew a frame");
}

// A link copy whose answer comes after the person switched to another
// console clears the selection of the console it was asked on, which is
// hidden now, and leaves the shown console's selection and overlay row
// alone: vtium's note belongs to the console shown, and a switch ends it.
// The selection buffer takes the address.
//
// References:
// - ADR-1400 D4, "One process for each session": a copy crosses as `Copy`, and its text comes back.
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn a_link_copy_answered_for_a_hidden_console_clears_that_console_s_selection() {
    let (mut head, first) = remote_head();
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let term = crate::head::terminal(&config, GRID, 0, Rc::new(Instant::now));
    let mut other = crate::head::console::Console::new(2, term, head.fresh_fit());
    let (second, link) = stand(GRID.0, GRID.1, 0);
    other.session.attach(Remote::new(link));
    head.hidden.push(other);
    head.console
        .session
        .copy(Copy::Link(vtium_term::LinkId::new(1)));
    let Some(ToSession::Copy { id, .. }) = first.told().into_iter().last() else {
        panic!("the copy crosses");
    };
    head.show(1, false);
    let _ = (first.told(), second.told());
    first.text(protocol::TextKind::Copied(id), b"x:a");
    head.hidden[0].session.read_remote();
    let mut selection = None;
    head.session_answers(&mut selection);
    assert_eq!(
        selection.as_deref(),
        Some(&b"x:a"[..]),
        "the buffer takes it"
    );
    assert_eq!(
        first.told(),
        [ToSession::Select(protocol::Select::Clear)],
        "the console it was asked on"
    );
    assert_eq!(second.told(), [], "the shown console keeps its selection");
    assert!(!head.note_shows, "no note for a console that is not shown");
}
