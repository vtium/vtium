//! The pointer on a head: what each pointer event does, as a report to
//! a program that tracks the pointer or as vtium's own selection, copy,
//! paste and scroll, the link under the pointer, and the link hints that
//! copy a link's address from the keyboard.
//!
//! References:
//! - ADR-1002, "What a link does" and "What the marks are for": Ctrl with a click on a link or on a command's output.
//! - ADR-1002, section 7: the link hints.

use vtium_platform::input::{Button, PointerEvent};
use vtium_term::{Mods, MouseButton, MouseEvent, MouseTracking};

use crate::layout::Zoom;

use super::Head;

/// The lines of scrollback a wheel event scrolls.
const WHEEL_LINES: usize = 3;

/// The pointer, in the grid's pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pointer {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) visible: bool,
    held: Option<Button>,
    /// The held button selects or pastes, until its release, rather than
    /// being reported: its press came while the program did not track the
    /// pointer, or with Shift.
    ours: bool,
    /// The left button's drag extends the selection.
    pub(crate) drag: Option<Drag>,
    /// Left presses in a row, each soon after the last: one selects
    /// characters, two a word, three a line, and a fourth starts again.
    clicks: u8,
    /// The right button's press, with Ctrl, selected a command's output,
    /// which its release keeps (ADR-1002, "What the marks are for").
    output: bool,
    /// Ctrl was held at the last pointer event or key, which the hover a
    /// relayout finds again keeps.
    pub(super) ctrl: bool,
}

/// A drag that extends the selection from the cell it started in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Drag {
    from: (usize, usize),
    /// It left that cell.
    moved: bool,
}

impl Head {
    /// A pointer event: reported to a program that tracks the pointer,
    /// unless Shift is held, as xterm's `ShiftOverride` lets it select,
    /// paste and scroll (`button.c`); otherwise it selects, copies, pastes
    /// and scrolls through the seat's `selection` buffer. A program that
    /// asked with XTSHIFTESCAPE 1 that Shift reach it takes Shift as any
    /// modifier, so then Shift selects nothing. A wheel step vtium does
    /// not report goes to the program as cursor keys while mode 1007 asks
    /// on the alternate screen, and scrolls the view otherwise. A button keeps
    /// to the side its press took until its release, whatever Shift does
    /// meanwhile. Under `natural` scrolling the wheel scrolls and reports
    /// the other way. Returns the zoom a wheel with Ctrl asks for.
    pub(crate) fn pointer_event(
        &mut self,
        event: PointerEvent,
        mods: Mods,
        natural: bool,
        selection: &mut Option<Vec<u8>>,
    ) -> Option<Zoom> {
        let tracking = self.console.session.term().terminal.mouse_tracking() != MouseTracking::Off;
        let terminal = &self.console.session.term().terminal;
        let shift = mods.contains(Mods::SHIFT) && !terminal.mouse_captures_shift();
        let moved = matches!(event, PointerEvent::Moved { .. });
        // A click or a scroll ends link hints, and a movement ends vtium's
        // note.
        match event {
            PointerEvent::Button { pressed: true, .. } | PointerEvent::Wheel(_) => {
                self.end_link_hints();
            }
            PointerEvent::Moved { .. } => self.end_note(),
            _ => {}
        }
        let mut zoom = None;
        match event {
            PointerEvent::Moved { x, y, held } => {
                self.pointer.x = u32::try_from(x).unwrap_or(0);
                self.pointer.y = u32::try_from(y).unwrap_or(0);
                self.pointer.visible = true;
                self.pointer.held = held;
                // A drag whose release was lost ends with the left button
                // no longer held.
                if held != Some(Button::Left) {
                    self.pointer.drag = None;
                }
                let (col, row) = self.pointer_cell();
                if let Some(drag) = &mut self.pointer.drag {
                    drag.moved |= (col, row) != drag.from;
                    self.console
                        .session
                        .term_mut()
                        .terminal
                        .screen_mut()
                        .select_to(col, row);
                } else if tracking
                    && if held.is_some() {
                        !self.pointer.ours
                    } else {
                        !shift
                    }
                {
                    let button = held.map_or(MouseButton::None, mouse_button);
                    self.report_pointer(button, MouseEvent::Move, mods);
                }
            }
            PointerEvent::Button {
                button,
                pressed,
                double_click,
            } => {
                if pressed {
                    self.pointer.ours = !tracking || shift;
                }
                if self.pointer.ours {
                    let ctrl = mods.contains(Mods::CTRL);
                    self.select_button(button, pressed, double_click, ctrl, selection);
                } else {
                    self.pointer.clicks = 0;
                    let event = if pressed {
                        MouseEvent::Press
                    } else {
                        MouseEvent::Release
                    };
                    self.report_pointer(mouse_button(button), event, mods);
                }
            }
            PointerEvent::Wheel(steps) => {
                let ctrl = mods.contains(Mods::CTRL);
                match wheel(steps, natural, tracking && !shift, ctrl) {
                    Wheel::Report(button) => self.report_pointer(button, MouseEvent::Press, mods),
                    Wheel::Zoom(dir) => zoom = Some(dir),
                    Wheel::Scroll { up } => {
                        let terminal = &mut self.console.session.term_mut().terminal;
                        if !terminal.alternate_scroll(up, WHEEL_LINES) {
                            let screen = terminal.screen_mut();
                            if up {
                                screen.scroll_view_up(WHEEL_LINES);
                            } else {
                                screen.scroll_view_down(WHEEL_LINES);
                            }
                        }
                    }
                }
            }
            PointerEvent::Sync => {}
            // Hiding the pointer clears the selection.
            PointerEvent::Hide => {
                self.pointer.visible = false;
                self.console
                    .session
                    .term_mut()
                    .terminal
                    .screen_mut()
                    .clear_selection();
            }
        }
        self.hover(mods.contains(Mods::CTRL));
        // Only motion may be coalesced while the child does not read; a
        // press, a release, a wheel report or a paste is queued whole.
        let bytes = self.console.session.term_mut().terminal.take_replies();
        if let Some(pty) = self.console.session.pty_mut().filter(|_| !bytes.is_empty()) {
            if moved {
                pty.write_motion(&bytes);
            } else {
                pty.write(&bytes);
            }
        }
        self.draw_now = true;
        zoom
    }

    /// A change of the mouse tracking the program asked for clears the
    /// selection.
    pub(crate) fn tracking_changed(&mut self) {
        let tracking = self.console.session.term().terminal.mouse_tracking();
        if tracking != self.tracking {
            self.tracking = tracking;
            self.pointer.drag = None;
            self.console
                .session
                .term_mut()
                .terminal
                .screen_mut()
                .clear_selection();
        }
    }

    /// The cell under the pointer, or the grid's nearest when the pointer
    /// is in the strip a display leaves past the grid, so a click there
    /// still selects.
    fn pointer_cell(&self) -> (usize, usize) {
        let cell = |p: u32, size: u32, cells: usize| {
            usize::try_from(p.checked_div(size).unwrap_or(0))
                .unwrap_or(0)
                .min(cells.saturating_sub(1))
        };
        (
            cell(self.pointer.x, self.cell.0, self.grid.0),
            cell(self.pointer.y, self.cell.1, self.grid.1),
        )
    }

    /// Tells the shown console's screen which cell the pointer is over,
    /// and whether `ctrl` is held, which shows the hovered link's URI on an
    /// overlay row (ADR-1002, "What a link does"). A pointer that hides,
    /// or that is in the strip a display leaves past the grid, is over no
    /// cell, so it hovers no link.
    pub(crate) fn hover(&mut self, ctrl: bool) {
        self.pointer.ctrl = ctrl;
        let at = self.pointer_over();
        self.console
            .session
            .term_mut()
            .terminal
            .screen_mut()
            .set_pointer(at, ctrl);
    }

    /// [`Head::hover`] with `ctrl` as the head's keyboards hold it now,
    /// drawing the head again when that shows or hides the overlay.
    pub(crate) fn rehover(&mut self, ctrl: bool) {
        self.draw_now |= ctrl != self.pointer.ctrl;
        self.hover(ctrl);
    }

    /// Hides the pointer, as `pointer-hide-while-typing` does at a key:
    /// it hovers nothing from then on.
    pub(crate) fn hide_pointer(&mut self) {
        self.pointer.visible = false;
        self.hover(self.pointer.ctrl);
    }

    /// The cell under the pointer while it shows and is inside the grid.
    fn pointer_over(&self) -> Option<(usize, usize)> {
        if !self.pointer.visible {
            return None;
        }
        let col = usize::try_from(self.pointer.x.checked_div(self.cell.0)?).ok()?;
        let row = usize::try_from(self.pointer.y.checked_div(self.cell.1)?).ok()?;
        (col < self.grid.0 && row < self.grid.1).then_some((col, row))
    }

    /// Reports a pointer event at the pointer to the program.
    fn report_pointer(&mut self, button: MouseButton, event: MouseEvent, mods: Mods) {
        let (col, row) = self.pointer_cell();
        let (x, y) = (self.pointer.x, self.pointer.y);
        self.console
            .session
            .term_mut()
            .terminal
            .mouse(col, row, x, y, button, event, mods);
    }

    /// A button that selects or pastes: the left button
    /// starts a selection that its drag extends and its release copies, a
    /// double click selects and copies a word, and a triple click a line,
    /// as xterm's does; the middle button pastes at its release, as
    /// xterm's does, and the right clears the selection. A release that
    /// ends no drag clears the selection and leaves the buffer as it was,
    /// as xterm takes no empty selection.
    ///
    /// With `ctrl` held (ADR-1002, "What a link does" and "What the marks
    /// are for"), the left button on a link copies its URI into the
    /// buffer, replacing what it held, and clears the selection; nothing
    /// is opened and nothing is sent to the program. The right button on a
    /// line of a command's output, as OSC 133 marked it, selects that
    /// output as whole lines and copies it, and its release keeps the
    /// selection. Anywhere else the buttons do what they do without Ctrl.
    fn select_button(
        &mut self,
        button: Button,
        pressed: bool,
        double_click: bool,
        ctrl: bool,
        selection: &mut Option<Vec<u8>>,
    ) {
        let (col, row) = self.pointer_cell();
        match (button, pressed) {
            (Button::Left, true) if ctrl && self.copy_link(selection) => {
                self.pointer.clicks = 0;
                self.pointer.drag = None;
            }
            (Button::Right, true) if ctrl => {
                self.pointer.drag = None;
                let screen = self.console.session.term_mut().terminal.screen_mut();
                self.pointer.output = screen.select_output(col, row);
                if self.pointer.output {
                    self.copy(selection);
                } else {
                    screen.clear_selection();
                }
            }
            (Button::Right, false) if std::mem::take(&mut self.pointer.output) => {}
            (Button::Left, true) => {
                self.pointer.clicks = match self.pointer.clicks {
                    1 if double_click => 2,
                    2 if double_click => 3,
                    _ => 1,
                };
                self.pointer.drag = None;
                let screen = self.console.session.term_mut().terminal.screen_mut();
                match self.pointer.clicks {
                    1 => {
                        screen.select_start(col, row);
                        self.pointer.drag = Some(Drag {
                            from: (col, row),
                            moved: false,
                        });
                    }
                    2 => {
                        screen.select_word(col, row);
                        self.copy(selection);
                    }
                    _ => {
                        screen.select_line(col, row);
                        self.copy(selection);
                    }
                }
            }
            (Button::Left, false) => match self.pointer.drag.take() {
                Some(Drag { moved: true, .. }) => self.copy(selection),
                Some(Drag { moved: false, .. }) => {
                    self.console
                        .session
                        .term_mut()
                        .terminal
                        .screen_mut()
                        .clear_selection();
                }
                None => {}
            },
            (Button::Middle, true) => {}
            (Button::Middle, false) => {
                self.paste(selection.as_deref());
                self.console
                    .session
                    .term_mut()
                    .terminal
                    .screen_mut()
                    .clear_selection();
            }
            (Button::Right, _) => {
                self.pointer.drag = None;
                self.console
                    .session
                    .term_mut()
                    .terminal
                    .screen_mut()
                    .clear_selection();
            }
        }
    }

    /// Copies the URI of the link under the pointer into the selection
    /// buffer and clears the selection. Returns false, changing nothing,
    /// when the pointer is over no link.
    fn copy_link(&mut self, selection: &mut Option<Vec<u8>>) -> bool {
        let over = self.pointer_over();
        let screen = self.console.session.term_mut().terminal.screen_mut();
        let Some(uri) = over
            .and_then(|(x, y)| screen.link_at(x, y))
            .and_then(|link| screen.link_uri(link))
        else {
            return false;
        };
        *selection = Some(uri.as_bytes().to_vec());
        screen.clear_selection();
        true
    }

    /// The link hints key (`key-link-hints`): labels each link in the
    /// shown console's view with letters and shows how to pick one on the
    /// overlay row, or ends link hints while they are on. With no link in
    /// the view, no hints start, and the overlay row says so until the next
    /// key press or pointer movement.
    ///
    /// References:
    /// - ADR-1002, section 7: the key, the labels, and the screen with no
    ///   links.
    pub(crate) fn link_hints_key(&mut self) {
        self.draw_now = true;
        if self.hints.is_some() {
            self.end_link_hints();
            return;
        }
        let screen = self.console.session.term_mut().terminal.screen_mut();
        let links = screen.view_links();
        if links.is_empty() {
            screen.set_overlay_note(Some(crate::notice::NO_LINKS.to_owned()));
            self.note_shows = true;
            return;
        }
        let labels = crate::hints::labels(links.len());
        screen.set_link_hints(links.into_iter().zip(labels).collect());
        screen.set_overlay_note(Some(crate::notice::LINK_HINTS.to_owned()));
        self.note_shows = false;
        self.hints = Some(crate::hints::Hints::default());
    }

    /// A key press while link hints are on, with the keysyms `keysyms`
    /// and with Ctrl, Alt or Super held when `command`: a letter narrows
    /// the labels, Backspace takes one back, a whole label copies its
    /// link's address into the seat's `selection` buffer, and any other key
    /// ends hints. vtium takes the key, so none reaches the program.
    /// Returns false, taking nothing, while hints are off.
    ///
    /// References:
    /// - ADR-1002, section 7: typing a label, the copy, and how hints end.
    pub(crate) fn hint_key(
        &mut self,
        keysyms: &[u32],
        command: bool,
        selection: &mut Option<Vec<u8>>,
    ) -> bool {
        let Some(hints) = self.hints.as_mut() else {
            return false;
        };
        self.draw_now = true;
        let screen = self.console.session.term_mut().terminal.screen_mut();
        let labelled: Vec<_> = screen
            .link_hints()
            .iter()
            .map(|h| (h.link, h.label.clone()))
            .collect();
        match hints.key(&labelled, crate::hints::hint_key(keysyms, command)) {
            crate::hints::Step::Typed => {
                let hints = hints.clone();
                screen.show_link_hints(|label| hints.shows(label));
            }
            crate::hints::Step::Ignored => {}
            crate::hints::Step::Picked(link) => {
                let uri = screen.link_uri(link).map(str::to_owned);
                self.end_link_hints();
                if let Some(uri) = uri {
                    let screen = self.console.session.term_mut().terminal.screen_mut();
                    screen.clear_selection();
                    let note = crate::notice::link_copied(&uri);
                    screen.set_overlay_note(Some(note));
                    self.note_shows = true;
                    *selection = Some(uri.into_bytes());
                }
            }
            crate::hints::Step::End => self.end_link_hints(),
        }
        true
    }

    /// Ends link hints, if they are on: the labels and the overlay row's
    /// line go.
    pub(crate) fn end_link_hints(&mut self) {
        if self.hints.take().is_some() {
            let screen = self.console.session.term_mut().terminal.screen_mut();
            screen.set_link_hints(Vec::new());
            screen.set_overlay_note(None);
            self.draw_now = true;
        }
    }

    /// Ends vtium's note on the overlay row, if one shows after link
    /// hints: at a key press or a pointer movement.
    pub(crate) fn end_note(&mut self) {
        if std::mem::take(&mut self.note_shows) {
            self.console
                .session
                .term_mut()
                .terminal
                .screen_mut()
                .set_overlay_note(None);
            self.draw_now = true;
        }
    }

    /// Copies the selected text into the selection buffer; with nothing
    /// selected the buffer keeps what it holds.
    fn copy(&self, selection: &mut Option<Vec<u8>>) {
        if let Some(text) = self
            .console
            .session
            .term()
            .terminal
            .screen()
            .selection_text()
            .filter(|t| !t.is_empty())
        {
            *selection = Some(text.into_bytes());
        }
    }

    /// Pastes the selection buffer to the program, filtered, and
    /// bracketed while it asks (`Terminal::paste`).
    pub(crate) fn paste(&mut self, selection: Option<&[u8]>) {
        if let Some(text) = selection {
            self.console.session.term_mut().terminal.paste(text);
        }
    }
}

/// What a wheel event does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wheel {
    /// A report of the wheel's button to the program tracking the pointer.
    Report(MouseButton),
    Zoom(Zoom),
    /// [`WHEEL_LINES`] of scrollback.
    Scroll {
        up: bool,
    },
}

/// What a wheel event of `steps` does: one report while the program
/// tracks the pointer, else a zoom with Ctrl, else a scroll, whatever
/// the number of steps. Under `natural` scrolling the report and the
/// scroll go the other way, and the zoom keeps the wheel's own direction.
pub(super) fn wheel(steps: i32, natural: bool, tracking: bool, ctrl: bool) -> Wheel {
    let up = (steps > 0) != natural;
    if tracking {
        Wheel::Report(if up {
            MouseButton::WheelUp
        } else {
            MouseButton::WheelDown
        })
    } else if ctrl {
        Wheel::Zoom(if steps > 0 { Zoom::In } else { Zoom::Out })
    } else {
        Wheel::Scroll { up }
    }
}

fn mouse_button(b: Button) -> MouseButton {
    match b {
        Button::Left => MouseButton::Left,
        Button::Middle => MouseButton::Middle,
        Button::Right => MouseButton::Right,
    }
}
