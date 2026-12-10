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

    /// Takes `input` as [`Local::input`] does, and gives too whether it
    /// changed what a frame shows, so a session process sends a frame for
    /// it.
    #[cfg(feature = "session-processes")]
    pub fn input_changed(&mut self, input: Input<'_>) -> (Answer, bool) {
        let before = self.shown();
        let answer = self.input(input);
        (answer, self.changed_since(&before))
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

/// How the inputs fold onto the compositor's messages to a session
/// process, one for one, and back. Each input has one message, apart
/// from the console's size: [`Input::Size`] and [`Input::Resize`]
/// together make the message `Size`, which carries the grid and the
/// cell, and `DisplaySize`, which carries the size in pixels and comes
/// first.
///
/// References:
/// - ADR-1400 D4, the later note of 2026-12-02 on the input: the message each input crosses in.
#[cfg(feature = "session-processes")]
mod fold {
    use super::super::words;
    use vtium_session_protocol as protocol;
    use vtium_term::{Key, KeyEvent, Mods, MouseButton, MouseEvent};

    use super::{Hints, Input, Report, Select};

    /// The eight modifier flags, in the order of the bits a key's `mods`
    /// carries them in.
    const MODS: [Mods; 8] = [
        Mods::SHIFT,
        Mods::LOCK,
        Mods::CTRL,
        Mods::ALT,
        Mods::LOGO,
        Mods::NUM,
        Mods::HYPER,
        Mods::META,
    ];

    fn mods_to(mods: Mods) -> u8 {
        MODS.iter()
            .zip(0u8..)
            .filter(|(m, _)| mods.contains(**m))
            .fold(0, |bits, (_, i)| bits | 1 << i)
    }

    /// A key in the message's form.
    pub(super) fn key_to(key: &Key) -> protocol::Key {
        protocol::Key {
            event: match key.event {
                KeyEvent::Press => protocol::KeyEvent::Press,
                KeyEvent::Repeat => protocol::KeyEvent::Repeat,
                KeyEvent::Release => protocol::KeyEvent::Release,
            },
            keysym: key.keysym,
            unshifted: key.unshifted,
            shifted: key.shifted,
            base: key.base,
            ascii: key.ascii,
            text: key.text,
            mods: mods_to(key.mods),
        }
    }

    /// The key a message carries.
    pub(super) fn key_from(key: &protocol::Key) -> Key {
        Key {
            event: match key.event {
                protocol::KeyEvent::Press => KeyEvent::Press,
                protocol::KeyEvent::Repeat => KeyEvent::Repeat,
                protocol::KeyEvent::Release => KeyEvent::Release,
            },
            keysym: key.keysym,
            unshifted: key.unshifted,
            shifted: key.shifted,
            base: key.base,
            ascii: key.ascii,
            text: key.text,
            mods: Mods::from_bits(key.mods),
        }
    }

    fn n16(n: usize) -> Option<u16> {
        u16::try_from(n).ok()
    }

    fn cell_to((col, row): (usize, usize)) -> Option<(u16, u16)> {
        Some((n16(col)?, n16(row)?))
    }

    fn cell_from((col, row): (u16, u16)) -> (usize, usize) {
        (usize::from(col), usize::from(row))
    }

    fn report_to(r: &Report) -> Option<protocol::Pointer> {
        let (col, row) = cell_to(r.cell)?;
        Some(protocol::Pointer {
            action: match r.event {
                MouseEvent::Press => protocol::PointerAction::Press,
                MouseEvent::Release => protocol::PointerAction::Release,
                MouseEvent::Move => protocol::PointerAction::Motion,
            },
            button: match r.button {
                MouseButton::None => protocol::PointerButton::None,
                MouseButton::Left => protocol::PointerButton::Left,
                MouseButton::Middle => protocol::PointerButton::Middle,
                MouseButton::Right => protocol::PointerButton::Right,
                MouseButton::WheelUp => protocol::PointerButton::WheelUp,
                MouseButton::WheelDown => protocol::PointerButton::WheelDown,
            },
            col,
            row,
            x: r.pixel.0,
            y: r.pixel.1,
            mods: mods_to(r.mods),
        })
    }

    fn report_from(p: &protocol::Pointer) -> Report {
        Report {
            cell: cell_from((p.col, p.row)),
            pixel: (p.x, p.y),
            button: match p.button {
                protocol::PointerButton::None => MouseButton::None,
                protocol::PointerButton::Left => MouseButton::Left,
                protocol::PointerButton::Middle => MouseButton::Middle,
                protocol::PointerButton::Right => MouseButton::Right,
                protocol::PointerButton::WheelUp => MouseButton::WheelUp,
                protocol::PointerButton::WheelDown => MouseButton::WheelDown,
            },
            event: match p.action {
                protocol::PointerAction::Press => MouseEvent::Press,
                protocol::PointerAction::Release => MouseEvent::Release,
                protocol::PointerAction::Motion => MouseEvent::Move,
            },
            mods: Mods::from_bits(p.mods),
        }
    }

    fn select_to(s: Select) -> Option<protocol::Select> {
        let at = |c, r| cell_to((c, r));
        Some(match s {
            Select::Start(c, r) => at(c, r).map(|(c, r)| protocol::Select::Start(c, r))?,
            Select::To(c, r) => at(c, r).map(|(c, r)| protocol::Select::To(c, r))?,
            Select::Word(c, r) => at(c, r).map(|(c, r)| protocol::Select::Word(c, r))?,
            Select::Line(c, r) => at(c, r).map(|(c, r)| protocol::Select::Line(c, r))?,
            Select::Output(c, r) => at(c, r).map(|(c, r)| protocol::Select::Output(c, r))?,
            Select::Clear => protocol::Select::Clear,
        })
    }

    fn select_from(s: protocol::Select) -> Select {
        let n = usize::from;
        match s {
            protocol::Select::Start(c, r) => Select::Start(n(c), n(r)),
            protocol::Select::To(c, r) => Select::To(n(c), n(r)),
            protocol::Select::Word(c, r) => Select::Word(n(c), n(r)),
            protocol::Select::Line(c, r) => Select::Line(n(c), n(r)),
            protocol::Select::Output(c, r) => Select::Output(n(c), n(r)),
            protocol::Select::Clear => Select::Clear,
        }
    }

    /// A signed count of lines, up when negative, as `ScrollView` and
    /// `Wheel` carry it.
    fn lines_to(up: bool, lines: usize) -> Option<i32> {
        let n = i32::try_from(lines).ok()?;
        let max = i32::try_from(protocol::VIEW_SCROLL_MAX).ok()?;
        (n <= max).then_some(if up { n.saturating_neg() } else { n })
    }

    fn lines_from(lines: i32) -> (bool, usize) {
        (
            lines < 0,
            usize::try_from(lines.unsigned_abs()).unwrap_or(usize::MAX),
        )
    }

    /// The message that carries an input whose value fits it, and the
    /// bytes of the sealed memory file that goes with it.
    pub(super) type Message = (protocol::ToSession, Option<Vec<u8>>);

    impl super::Copy {
        /// The copy that the message `Copy` names.
        pub fn from_what(what: protocol::CopyWhat) -> super::Copy {
            match what {
                protocol::CopyWhat::Selection => super::Copy::Selection,
                protocol::CopyWhat::Link(n) => {
                    super::Copy::Link(vtium_term::LinkId::new(u32::from(n)))
                }
            }
        }
    }

    impl Input<'_> {
        /// The compositor's message that carries this input to a session
        /// process, with the text of the sealed memory file that goes with
        /// it. `None` for a value past the protocol's bounds, which no
        /// console reaches, and for [`Input::Resize`], whose grid crosses
        /// with the cell in the message `Size`.
        /// [`Input::Size`] gives `DisplaySize`, the size in pixels, which
        /// the compositor sends before that `Size`.
        pub fn message(&self) -> Option<Message> {
            use protocol::ToSession as M;
            let plain = |m: M| Some((m, None));
            match self {
                Input::Key(key) => plain(M::Key(key_to(key))),
                Input::Paste(text) => {
                    let bytes = u32::try_from(text.len()).ok()?;
                    Some((M::Paste { bytes }, (bytes != 0).then(|| text.to_vec())))
                }
                Input::Focus(focused) => plain(M::Focus(*focused)),
                Input::Shown(shown) => plain(M::Shown(*shown)),
                Input::Size { display, .. } => plain(M::DisplaySize {
                    width: display.0,
                    height: display.1,
                }),
                Input::Resize { .. } => None,
                Input::Reset => plain(M::Reset),
                Input::Report(report) => plain(M::Pointer(report_to(report)?)),
                Input::Hover { at, ctrl } => plain(M::Hover(protocol::Hover {
                    at: match at {
                        Some(at) => Some(cell_to(*at)?),
                        None => None,
                    },
                    ctrl: *ctrl,
                })),
                Input::Select(select) => plain(M::Select(select_to(*select)?)),
                Input::Wheel { up, lines } => plain(M::Wheel {
                    lines: lines_to(*up, *lines)?,
                }),
                Input::Scroll { up, lines } => plain(M::ScrollView {
                    lines: lines_to(*up, *lines)?,
                }),
                Input::Prompt { up } => plain(M::Prompt { up: *up }),
                Input::Hints(step) => plain(M::Hints(match step {
                    Hints::Start => protocol::HintStep::Start,
                    Hints::Show(typed) => protocol::HintStep::Show(protocol::Letters::new(typed)?),
                    Hints::End => protocol::HintStep::End,
                })),
                Input::Note(note) => {
                    let text = note.as_deref().unwrap_or_default().as_bytes();
                    let bytes = u32::try_from(text.len()).ok()?;
                    Some((M::Note { bytes }, (bytes != 0).then(|| text.to_vec())))
                }
            }
        }

        /// The messages that carry a console's size to its session
        /// process, in the order the compositor sends them: the size in
        /// pixels of the display the grid fills, then the grid and the
        /// character cell. `None` for a value past the protocol's bounds.
        /// The tests send a console's size with it, as `Remote` sends it.
        #[cfg(test)]
        pub fn size_messages(
            grid: (usize, usize),
            cell: (u32, u32),
            display: (u32, u32),
        ) -> Option<[protocol::ToSession; 2]> {
            Some([
                protocol::ToSession::DisplaySize {
                    width: display.0,
                    height: display.1,
                },
                protocol::ToSession::Size(protocol::Grid {
                    cols: n16(grid.0)?,
                    rows: n16(grid.1)?,
                    cell_width: cell.0,
                    cell_height: cell.1,
                }),
            ])
        }

        /// Folds `message`, a message from the compositor, onto the inputs
        /// it carries, and passes each to `take`. `text` holds the sealed
        /// memory file's bytes that came with it, and `display` the size
        /// in pixels the last `DisplaySize` gave, which the next `Size`
        /// carries to the terminal. `grid` is the console's grid, as the
        /// last `Size` set it, or the pty's grid before any `Size`. Gives
        /// whether `message` carries an input, or why the session refuses
        /// it: a note that is not UTF-8, or a pointer report, a hovered
        /// cell or a change to the selection at a cell outside `grid`.
        ///
        /// The message `Size` gives two inputs: [`Input::Size`] with the
        /// cell and the size in pixels, and [`Input::Resize`] with the
        /// grid. Before any `DisplaySize`, the size in pixels is the grid
        /// at the cell. `DisplaySize` gives none itself.
        ///
        /// The protocol's reader holds a cell only to the largest grid any
        /// console can have, so a cell can lie past a smaller console's
        /// grid. The session refuses such a message whole, instead of
        /// moving its cell to the grid's edge: a program would otherwise
        /// get a mouse report at a cell the pointer never reached.
        pub fn fold(
            message: &protocol::ToSession,
            text: &[u8],
            display: &mut Option<(u32, u32)>,
            grid: &protocol::Grid,
            take: &mut dyn FnMut(Input<'_>),
        ) -> Result<bool, &'static str> {
            use protocol::ToSession as M;
            let within = match *message {
                M::Pointer(ref pointer) => pointer.within(grid),
                M::Hover(ref hover) => hover.within(grid),
                M::Select(ref select) => select.within(grid),
                _ => true,
            };
            if !within {
                return Err(words::CELL_PAST_GRID);
            }
            match *message {
                M::Key(ref key) => take(Input::Key(&key_from(key))),
                M::Paste { .. } => take(Input::Paste(text)),
                M::Focus(focused) => take(Input::Focus(focused)),
                M::Shown(shown) => take(Input::Shown(shown)),
                M::DisplaySize { width, height } => *display = Some((width, height)),
                M::Size(grid) => {
                    let cell = (grid.cell_width, grid.cell_height);
                    let pixels = display.unwrap_or((
                        u32::from(grid.cols).saturating_mul(cell.0),
                        u32::from(grid.rows).saturating_mul(cell.1),
                    ));
                    take(Input::Size {
                        cell,
                        display: pixels,
                    });
                    take(Input::Resize {
                        cols: usize::from(grid.cols),
                        rows: usize::from(grid.rows),
                    });
                }
                M::Reset => take(Input::Reset),
                M::Pointer(ref pointer) => take(Input::Report(report_from(pointer))),
                M::Hover(hover) => take(Input::Hover {
                    at: hover.at.map(cell_from),
                    ctrl: hover.ctrl,
                }),
                M::Select(select) => take(Input::Select(select_from(select))),
                M::Wheel { lines } => {
                    let (up, lines) = lines_from(lines);
                    take(Input::Wheel { up, lines });
                }
                M::ScrollView { lines } => {
                    let (up, lines) = lines_from(lines);
                    take(Input::Scroll { up, lines });
                }
                M::Prompt { up } => take(Input::Prompt { up }),
                M::Hints(step) => match step {
                    protocol::HintStep::Start => take(Input::Hints(Hints::Start)),
                    protocol::HintStep::Show(letters) => {
                        take(Input::Hints(Hints::Show(letters.as_str())));
                    }
                    protocol::HintStep::End => take(Input::Hints(Hints::End)),
                },
                M::Note { bytes } => {
                    let note = match bytes {
                        0 => None,
                        _ => Some(
                            std::str::from_utf8(text)
                                .map_err(|_| words::NOTE_UTF)?
                                .to_owned(),
                        ),
                    };
                    take(Input::Note(note));
                }
                _ => return Ok(false),
            }
            Ok(true)
        }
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

    // Each input folds onto one message of the compositor's and back to
    // the same input, and the console's size onto `DisplaySize` and
    // `Size`, which give the size and the grid again.
    //
    // References:
    // - ADR-1400 D4, the later note of 2026-12-02 on the input: the message each input crosses in.
    #[cfg(feature = "session-processes")]
    #[test]
    #[expect(
        clippy::unwrap_used,
        clippy::panic,
        reason = "a test fails by panicking"
    )]
    fn each_input_crosses_in_its_message_and_back() {
        use vtium_term::{MouseButton, MouseEvent};

        use super::Report;
        let key = Key {
            event: KeyEvent::Repeat,
            unshifted: 0x61,
            shifted: 0x41,
            base: Some('a'),
            ..Key::press(0x41, 0x61, Mods::SHIFT.union(Mods::NUM), Some('A'))
        };
        let inputs = [
            Input::Key(&key),
            Input::Paste(b"pasted"),
            Input::Paste(b""),
            Input::Focus(true),
            Input::Shown(false),
            Input::Reset,
            Input::Report(Report {
                cell: (3, 1),
                pixel: (30, 20),
                button: MouseButton::WheelDown,
                event: MouseEvent::Move,
                mods: Mods::CTRL,
            }),
            Input::Hover {
                at: Some((4, 2)),
                ctrl: true,
            },
            Input::Hover {
                at: None,
                ctrl: false,
            },
            Input::Select(Select::Start(1, 2)),
            Input::Select(Select::To(3, 4)),
            Input::Select(Select::Word(5, 6)),
            Input::Select(Select::Line(7, 8)),
            Input::Select(Select::Output(9, 0)),
            Input::Select(Select::Clear),
            Input::Wheel { up: true, lines: 3 },
            Input::Scroll {
                up: false,
                lines: 40,
            },
            Input::Prompt { up: true },
            Input::Hints(Hints::Start),
            Input::Hints(Hints::Show("ab")),
            Input::Hints(Hints::End),
            Input::Note(Some("Copied: x:a".to_owned())),
            Input::Note(None),
        ];
        for input in &inputs {
            let Some((message, text)) = input.message() else {
                panic!("{input:?} has no message");
            };
            let mut got = Vec::new();
            let text = text.unwrap_or_default();
            let folded = Input::fold(&message, &text, &mut None, &GRID, &mut |i| {
                got.push(format!("{i:?}"));
            });
            assert_eq!(folded, Ok(true), "{input:?}");
            assert_eq!(got, [format!("{input:?}")], "{message:?}");
        }
        let [display, size] = Input::size_messages((80, 24), (8, 16), (700, 400)).unwrap();
        let mut sizes = None;
        let mut got = Vec::new();
        for message in [display, size] {
            Input::fold(&message, &[], &mut sizes, &GRID, &mut |i| {
                got.push(format!("{i:?}"))
            })
            .unwrap();
        }
        let want = [
            Input::Size {
                cell: (8, 16),
                display: (700, 400),
            },
            Input::Resize { cols: 80, rows: 24 },
        ]
        .map(|i| format!("{i:?}"));
        assert_eq!(got, want);
        // a copy names the selection or a link's number
        assert_eq!(
            Copy::from_what(vtium_session_protocol::CopyWhat::Selection),
            Copy::Selection
        );
        assert_eq!(
            Copy::from_what(vtium_session_protocol::CopyWhat::Link(9)),
            Copy::Link(vtium_term::LinkId::new(9))
        );
    }

    /// A grid of 80 columns and 24 rows of 8x16 cells, the grid the
    /// round trip folds its inputs at.
    #[cfg(feature = "session-processes")]
    const GRID: vtium_session_protocol::Grid = vtium_session_protocol::Grid {
        cols: 80,
        rows: 24,
        cell_width: 8,
        cell_height: 16,
    };

    // A pointer report, a hovered cell or a change to the selection at a
    // cell past the console's grid is refused whole, and the same message
    // at the grid's last cell is kept. The protocol's reader holds a cell
    // only to the largest grid, so a smaller console's session checks its
    // own. A hover over no cell and a clear name no cell, so they are kept.
    #[cfg(feature = "session-processes")]
    #[test]
    fn a_cell_past_the_grid_is_refused_and_one_inside_is_kept() {
        use vtium_session_protocol::{
            Hover, Pointer, PointerAction, PointerButton, Select as S, ToSession as M,
        };

        use super::super::words;
        let grid = vtium_session_protocol::Grid {
            cols: 10,
            rows: 2,
            cell_width: 8,
            cell_height: 16,
        };
        let pointer = |col, row| {
            M::Pointer(Pointer {
                action: PointerAction::Press,
                button: PointerButton::Left,
                col,
                row,
                x: 0,
                y: 0,
                mods: 0,
            })
        };
        let hover = |at| M::Hover(Hover { at, ctrl: false });
        let fold = |message: &M| {
            let mut took = 0;
            let folded = Input::fold(message, &[], &mut None, &grid, &mut |_| took += 1);
            (folded, took)
        };
        let past = [
            pointer(10, 0),
            pointer(0, 2),
            hover(Some((10, 1))),
            hover(Some((9, 2))),
            M::Select(S::Start(10, 0)),
            M::Select(S::To(0, 2)),
            M::Select(S::Word(10, 1)),
            M::Select(S::Line(0, 2)),
            M::Select(S::Output(10, 2)),
        ];
        for message in &past {
            assert_eq!(
                fold(message),
                (Err(words::CELL_PAST_GRID), 0),
                "{message:?}"
            );
        }
        let inside = [
            pointer(9, 1),
            hover(Some((9, 1))),
            hover(None),
            M::Select(S::Start(9, 1)),
            M::Select(S::To(0, 0)),
            M::Select(S::Word(9, 0)),
            M::Select(S::Line(0, 1)),
            M::Select(S::Output(9, 1)),
            M::Select(S::Clear),
        ];
        for message in &inside {
            assert_eq!(fold(message), (Ok(true), 1), "{message:?}");
        }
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
