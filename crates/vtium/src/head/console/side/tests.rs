//! A console whose session runs in a session process, against the
//! stand-in session process of the remote's tests: what the head draws,
//! sends and shows through [`Session`] once its remote is attached.

use std::rc::Rc;
use std::time::Instant;

use vtium_session_protocol::{self as protocol, FromSession, ToSession};
use vtium_term::{Key, KeyEvent, Mods};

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
    assert_eq!(head.notice(), Some(crate::notice::PICTURE_TOO_LARGE));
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
