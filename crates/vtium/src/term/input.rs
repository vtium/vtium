//! What the compositor sends a session: its keys, the pointer, paste,
//! focus, whether the console is shown, its size, the reset key, the
//! view's scroll and the link hints, each as an [`Input`] value, and the
//! request to copy, as a [`Copy`]. The compositor reads
//! the keymap, the chords and the pointer's place in pixels, and sends
//! the session only what reaches its terminal. In a vtium that runs as
//! one process, the console passes each value by a method call to its
//! [`Local`]. Once each session runs in a process of its own, the same
//! values cross the socket.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": what crosses from the compositor to a session.
//! - ADR-1400 D4, the note of 2026-12-02 on the selection and the links: the copy and its answer.

use vtium_term::{Key, KeyEvent, LinkHint, LinkId};

use crate::blink::Arm;

pub use super::pointer::{Report, Select};
use super::{Local, Shown};

/// One thing the compositor sends a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input<'a> {
    /// A key after the keymap: pressed, repeated or let go. The session
    /// turns it into the bytes its terminal's modes ask for, and drops a
    /// repeat while the program turned auto-repeat (DECARM) off. A key
    /// that reaches the program returns the view from the scrollback.
    Key(&'a Key),
    /// Pasted text, which the terminal filters, and brackets while the
    /// program asks for that.
    Paste(&'a [u8]),
    /// Whether a keyboard delivers to the console, which mode 1004
    /// reports to a program that asked for it.
    Focus(bool),
    /// Whether the console is potentially visible: shown on a display of
    /// a VT that is shown, and not blanked. Mode 2033 reports it to a
    /// program that asked for it.
    Shown(bool),
    /// The size of a character cell and of the text area in pixels,
    /// which the size reports in pixels answer.
    Size {
        cell: (u32, u32),
        display: (u32, u32),
    },
    /// The console's grid in columns and rows. Mode 2048 reports the
    /// resize to a program that asked for it.
    Resize { cols: usize, rows: usize },
    /// The reset key: the terminal resets as RIS resets it.
    Reset,
    /// A pointer event reported to a program that tracks the pointer.
    Report(Report),
    /// The cell the pointer is over, or none, and whether Ctrl is held,
    /// which shows the hovered link's address on the overlay row.
    Hover {
        at: Option<(usize, usize)>,
        ctrl: bool,
    },
    /// A change to vtium's selection.
    Select(Select),
    /// A wheel step that no program takes as a report: on the alternate
    /// screen it becomes cursor keys while the program asks for that
    /// (mode 1007), and otherwise it scrolls the view by `lines`.
    Wheel { up: bool, lines: usize },
    /// The view scrolls by `lines` through the scrollback.
    Scroll { up: bool, lines: usize },
    /// The view jumps to the prompt above or below the one at its top.
    Prompt { up: bool },
    /// A step of the link hints.
    Hints(Hints<'a>),
    /// vtium's note on the overlay row, or none.
    Note(Option<String>),
}

/// A step of the link hints, which the session's screen labels and
/// places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hints<'a> {
    /// Labels each link in the view. It takes effect when the view holds a
    /// link.
    Start,
    /// Shows only the labels that begin with the letters typed so far.
    Show(&'a str),
    /// Takes every label away.
    End,
}

/// What the compositor asks a session to copy, which the session answers
/// with the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copy {
    /// The selected text.
    Selection,
    /// The address of a link, by its id.
    Link(LinkId),
    /// The address of the link at a column and a row of the view.
    LinkAt(usize, usize),
}

/// What a session tells the compositor about an input it took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    /// The input took effect: the program was sent a key, the pointer
    /// selected a command's output, or the link hints labelled a link.
    pub took: bool,
    /// A key pressed or repeated showed the cursor again, and its blink
    /// starts again on this timer.
    pub blink: Option<Arm>,
}

impl Local {
    /// Takes `input` from the compositor, and sends the program the
    /// replies it makes at once. A report of the pointer's motion is sent
    /// so that motion the program has not read yet may be coalesced. A
    /// press, a release, a wheel step, a key or a paste is sent whole.
    pub fn input(&mut self, input: Input<'_>) -> Answer {
        let motion = matches!(
            input,
            Input::Report(Report {
                event: vtium_term::MouseEvent::Move,
                ..
            })
        );
        let answer = self.take(input);
        let (term, pty) = self.parts_mut();
        let bytes = term.terminal.take_replies();
        if let Some(pty) = pty.filter(|_| !bytes.is_empty()) {
            if motion {
                pty.write_motion(&bytes);
            } else {
                pty.write(&bytes);
            }
        }
        answer
    }

    /// What `input` does to the terminal.
    fn take(&mut self, input: Input<'_>) -> Answer {
        let term = self.term_mut();
        let mut answer = Answer::default();
        match input {
            Input::Key(key) => {
                if key.event == KeyEvent::Repeat && !term.terminal.auto_repeat() {
                    return answer;
                }
                answer.took = term.terminal.key(key);
                if key.event == KeyEvent::Release {
                    return answer;
                }
                if answer.took {
                    // The key opens a window on each display: the
                    // program's output draws at once until the display's
                    // next flip completes.
                    //
                    // References:
                    // - ADR-1401 D2: the key's window and when it closes.
                    term.key_sent();
                    term.terminal.screen_mut().reset_view();
                }
                let rate = crate::blink::cursor_period(&term.terminal);
                answer.blink = term.blink.key(rate, term.terminal.cursor_blinks());
            }
            Input::Paste(text) => term.terminal.paste(text),
            Input::Focus(focused) => answer.took = term.terminal.focus(focused),
            Input::Shown(shown) => term.terminal.set_visible(shown),
            Input::Size { cell, display } => {
                term.terminal.set_cell_size(cell.0, cell.1);
                term.terminal.set_display_size(display.0, display.1);
            }
            Input::Resize { cols, rows } => term.terminal.resize(cols, rows),
            Input::Reset => term.terminal.reset(),
            Input::Report(report) => self.report(report),
            Input::Hover { at, ctrl } => term.terminal.screen_mut().set_pointer(at, ctrl),
            Input::Select(select) => answer.took = self.select(select),
            Input::Wheel { up, lines } => {
                if !term.terminal.alternate_scroll(up, lines) {
                    scroll(term.terminal.screen_mut(), up, lines);
                }
            }
            Input::Scroll { up, lines } => scroll(term.terminal.screen_mut(), up, lines),
            Input::Prompt { up } => {
                term.terminal.screen_mut().jump_to_prompt(up);
            }
            Input::Hints(step) => answer.took = self.hints(step),
            Input::Note(note) => term.terminal.screen_mut().set_overlay_note(note),
        }
        answer
    }

    /// A step of the link hints. Returns whether hints started.
    fn hints(&mut self, step: Hints<'_>) -> bool {
        let screen = self.term_mut().terminal.screen_mut();
        match step {
            Hints::Start => {
                let links = screen.view_links();
                if links.is_empty() {
                    return false;
                }
                let labels = crate::hints::labels(links.len());
                screen.set_link_hints(links.into_iter().zip(labels).collect());
                true
            }
            Hints::Show(typed) => {
                screen.show_link_hints(|label| crate::hints::shows(label, typed));
                false
            }
            Hints::End => {
                screen.set_link_hints(Vec::new());
                false
            }
        }
    }

    /// The text that `what` names, which the compositor puts in the
    /// seat's one selection. `None` when it names nothing: no text is
    /// selected, or no link is there.
    pub fn copy(&self, what: Copy) -> Option<String> {
        let screen = self.term().terminal.screen();
        match what {
            Copy::Selection => screen.selection_text().filter(|t| !t.is_empty()),
            Copy::Link(link) => screen.link_uri(link).map(str::to_owned),
            Copy::LinkAt(col, row) => screen
                .link_at(col, row)
                .and_then(|link| screen.link_uri(link))
                .map(str::to_owned),
        }
    }

    /// Whether the alternate screen shows, where the scroll keys and the
    /// prompt jumps reach the program.
    pub fn alternate(&self) -> bool {
        self.term().terminal.screen().alternate()
    }

    /// The labels of the link hints, each with its link.
    pub fn link_hints(&self) -> &[LinkHint] {
        self.term().terminal.screen().link_hints()
    }

    /// What a frame shows of the screen now, to tell later whether an
    /// input changed it.
    pub(crate) fn shown(&mut self) -> Shown {
        Shown::now(&mut self.term_mut().terminal)
    }

    /// Whether the screen changed since `shown`: a cell, the cursor or the
    /// pointer's shape.
    pub(crate) fn changed_since(&self, shown: &Shown) -> bool {
        shown.changed(&self.term().terminal)
    }

    /// Whether the cursor is in the shown phase of its blink.
    pub fn cursor_shown(&self) -> bool {
        self.term().blink.cursor_shown()
    }
}

/// Scrolls the view of `screen` by `lines`, up into the scrollback or
/// back down.
fn scroll(screen: &mut vtium_term::Screen, up: bool, lines: usize) {
    if up {
        screen.scroll_view_up(lines);
    } else {
        screen.scroll_view_down(lines);
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use vtium_term::{Key, KeyEvent, Mods, Terminal};

    use super::{Copy, Hints, Input, Select};
    use crate::blink::Blink;
    use crate::sync::Sync;
    use crate::term::{Local, Term};

    /// A session on a terminal of 10 columns and 2 rows that has read
    /// `output`, with no program.
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn session_after(output: &[u8]) -> Local {
        let mut terminal = Terminal::new(10, 2, 0);
        terminal.input(output);
        let clock: crate::term::Clock = Rc::new(Instant::now);
        let term = Term::new(
            terminal,
            Sync::new(Duration::ZERO, 0),
            Blink::new(false),
            clock,
        );
        Local::new(term)
    }

    // A key crosses the seam as it is, and the session drops a repeat
    // while the program turned auto-repeat (DECARM) off. A dropped repeat
    // restarts no blink, as a key vtium never sends restarts none.
    #[test]
    fn a_repeat_reaches_the_program_only_while_auto_repeat_is_on() {
        let mut session = session_after(b"");
        let press = Key::press(u32::from('a'), u32::from('a'), Mods::empty(), Some('a'));
        let repeat = Key {
            event: KeyEvent::Repeat,
            ..press
        };
        assert!(session.input(Input::Key(&press)).took);
        assert!(session.input(Input::Key(&repeat)).took, "DECARM is on");
        session.term_mut().terminal.input(b"\x1b[?8l");
        let dropped = session.input(Input::Key(&repeat));
        assert!(!dropped.took, "DECARM is off");
        assert_eq!(dropped.blink, None);
        assert!(session.input(Input::Key(&press)).took, "a press still goes");
    }

    // The console's size crosses as values: the size of a character cell
    // and of the display the grid fills, in pixels, which the size
    // reports XTWINOPS 14, 15 and 16 answer.
    #[test]
    fn the_consoles_size_in_pixels_reaches_the_size_reports() {
        let mut session = session_after(b"");
        session.input(Input::Size {
            cell: (8, 16),
            display: (100, 40),
        });
        session
            .term_mut()
            .terminal
            .input(b"\x1b[14t\x1b[15t\x1b[16t");
        assert_eq!(
            session.term_mut().terminal.take_replies(),
            b"\x1b[4;32;80t\x1b[5;40;100t\x1b[6;16;8t"
        );
    }

    // Link hints cross as steps: the session labels the view's links,
    // copies a link's address by its id or its cell, and takes the labels
    // away at the end. A view with no link starts no hints.
    #[test]
    fn link_hints_label_copy_and_end_through_the_session() {
        let mut session = session_after(b"  \x1b]8;;x:a\x1b\\link\x1b]8;;\x1b\\");
        assert!(session.input(Input::Hints(Hints::Start)).took);
        let labels: Vec<_> = session
            .link_hints()
            .iter()
            .map(|h| (h.label.clone(), h.shown))
            .collect();
        assert_eq!(labels, [("a".to_owned(), true)]);
        session.input(Input::Hints(Hints::Show("s")));
        assert!(
            session.link_hints().iter().all(|h| !h.shown),
            "no label begins with s"
        );
        let link = session.link_hints().first().map(|h| h.link);
        assert_eq!(
            link.and_then(|l| session.copy(Copy::Link(l))).as_deref(),
            Some("x:a")
        );
        assert_eq!(session.copy(Copy::LinkAt(3, 0)).as_deref(), Some("x:a"));
        assert_eq!(session.copy(Copy::LinkAt(0, 0)), None, "no link there");
        session.input(Input::Hints(Hints::End));
        assert!(session.link_hints().is_empty());
        let mut plain = session_after(b"no link");
        assert!(!plain.input(Input::Hints(Hints::Start)).took);
    }

    // The selection crosses as changes at a cell, and the copy reads it
    // back. A selection of a command's output on a line that is no
    // command's output clears the selection.
    #[test]
    fn the_selection_changes_through_the_session_and_copies_back() {
        let mut session = session_after(b"hello world");
        session.input(Input::Select(Select::Word(1, 0)));
        assert_eq!(session.copy(Copy::Selection).as_deref(), Some("hello"));
        let output = session.input(Input::Select(Select::Output(1, 0)));
        assert!(!output.took, "no command's output");
        assert_eq!(session.copy(Copy::Selection), None, "the selection cleared");
    }

    /// The files of the compositor whose reach into a console's terminal
    /// goes through the session's inputs, its copies and its plain reads.
    const THROUGH_INPUT: [(&str, &str); 3] = [
        ("app/key_order.rs", include_str!("../app/key_order.rs")),
        ("app/input.rs", include_str!("../app/input.rs")),
        ("head/pointer.rs", include_str!("../head/pointer.rs")),
    ];

    // The keys, the pointer, paste, focus, the view's scroll and the link
    // hints reach a console's terminal only as `Input` values: the files
    // that handle them name neither the terminal nor the session's
    // accessors to the terminal and the pty, so the same values can later
    // cross a socket to a session process.
    //
    // References:
    // - ADR-1400 D4, "One process for each session": what crosses from the compositor to a session.
    #[test]
    fn keys_and_the_pointer_reach_the_terminal_only_through_input() {
        let mut named = Vec::new();
        for (file, text) in THROUGH_INPUT {
            for reach in [
                ".terminal",
                ".term()",
                ".term_mut()",
                ".parts_mut()",
                ".pty_mut()",
            ] {
                if text.contains(reach) {
                    named.push(format!("{file}: {reach}"));
                }
            }
        }
        assert_eq!(named, Vec::<String>::new(), "these reach past the inputs");
    }
}
