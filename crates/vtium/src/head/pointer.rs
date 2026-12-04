//! The pointer on a head: what each pointer event does, as a report to
//! a program that tracks the pointer or as vtium's own selection, copy,
//! paste and scroll, the link under the pointer, and the link hints that
//! copy a link's address from the keyboard.
//!
//! The head keeps the pointer's place in pixels, which button's press is
//! vtium's, the clicks and the drag, the zoom and the seat's selection
//! buffer. It reaches the console's terminal only through the session's
//! [`Input`] values, its copies and its mouse modes, so the session's
//! half can run in a process of its own.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": the pointer crosses the seam in cells and pixels.
//! - ADR-1002, "What a link does" and "What the marks are for": Ctrl with a click on a link or on a command's output.
//! - ADR-1002, section 7: the link hints.

use vtium_platform::input::{Button, PointerEvent};
use vtium_term::{Mods, MouseButton, MouseEvent, MouseTracking};

use crate::layout::Zoom;
use crate::term::{Copy, Hints, Input, Report, Select};

use super::Head;

/// The lines of scrollback a wheel event scrolls.
const WHEEL_LINES: usize = 3;

/// The hit test: the cell of a grid `grid` cells across and down, each
/// `cell` pixels, under the grid's pixel `at`, or the grid's nearest cell
/// when `at` is in the strip a display leaves past the grid.
///
/// The pointer's place is in the grid's pixels, which are the upright
/// frame's before any filter runs, and the arrow is drawn there. A spatial
/// filter that moves pixels, as curvature does, moves the arrow's tip
/// with the cell under it, so the cell the person sees under the tip is
/// this one, and the test reads no map of the warp. Every display draws
/// the arrow into the frame, with any look or none.
///
/// References:
/// - ADR-1303 D5: a step that bends the picture bends the pointer with the cell it selects.
/// - ADR-1304 D7: the arrow is in the frame on every display, so every filter reaches it.
pub(crate) fn cell_at(at: (u32, u32), cell: (u32, u32), grid: (usize, usize)) -> (usize, usize) {
    let one = |p: u32, size: u32, cells: usize| {
        usize::try_from(p.checked_div(size).unwrap_or(0))
            .unwrap_or(0)
            .min(cells.saturating_sub(1))
    };
    (one(at.0, cell.0, grid.0), one(at.1, cell.1, grid.1))
}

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
        let session = &self.console.session;
        let tracking = session.mouse_tracking() != MouseTracking::Off;
        let shift = mods.contains(Mods::SHIFT) && !session.mouse_captures_shift();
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
                        .input(Input::Select(Select::To(col, row)));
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
                        #[cfg(feature = "smooth-scroll")]
                        {
                            self.view_moves.scrolls = self.view_moves.scrolls.wrapping_add(1);
                        }
                        self.console.session.input(Input::Wheel {
                            up,
                            lines: WHEEL_LINES,
                        });
                    }
                }
            }
            PointerEvent::Sync => {}
            // Hiding the pointer clears the selection.
            PointerEvent::Hide => {
                self.pointer.visible = false;
                self.console.session.input(Input::Select(Select::Clear));
            }
        }
        self.hover(mods.contains(Mods::CTRL));
        self.draw_now = true;
        zoom
    }

    /// A change of the mouse tracking the program asked for clears the
    /// selection.
    pub(crate) fn tracking_changed(&mut self) {
        let tracking = self.console.session.mouse_tracking();
        if tracking != self.tracking {
            self.tracking = tracking;
            self.pointer.drag = None;
            self.console.session.input(Input::Select(Select::Clear));
        }
    }

    /// The cell under the pointer, or the grid's nearest when the pointer
    /// is in the strip a display leaves past the grid, so a click there
    /// still selects ([`cell_at`]). While the text slides, the row is the
    /// one the display shows under the pointer ([`Head::pointer_row`]),
    /// and a line the slide shows outside the terminal's rows gives the
    /// grid's nearest row.
    fn pointer_cell(&self) -> (usize, usize) {
        let (col, row) = cell_at((self.pointer.x, self.pointer.y), self.cell, self.grid);
        #[cfg(feature = "smooth-scroll")]
        let row = match self.lag {
            0 => row,
            _ => {
                let last = self.grid.1.saturating_sub(1);
                usize::try_from(self.pointer_row().max(0)).map_or(last, |r| r.min(last))
            }
        };
        (col, row)
    }

    /// The terminal row under the pointer in the picture the display
    /// shows: while the text slides, the picture shows each row `lag`
    /// pixels lower than the terminal puts it, so the row under the
    /// pointer is the one drawn there. A row below 0 or past the grid's
    /// last row is a line outside the rows the terminal shows.
    ///
    /// References:
    /// - ADR-1310 D11: t = ⌊(y − grid_top − D) / h⌋.
    #[cfg(feature = "smooth-scroll")]
    fn pointer_row(&self) -> i64 {
        crate::slide::row_under(self.pointer.y, self.lag, self.cell.1)
    }

    /// The display's frame changed the lag of the picture: the head takes
    /// the lag of its first display that slides, in the base cell's
    /// pixels, and tells the shown console again which cell the pointer is
    /// over, so a hover follows the line that slides under the still
    /// pointer.
    ///
    /// References:
    /// - ADR-1310 D11: the pointer is mapped again at each frame of a slide.
    #[cfg(feature = "smooth-scroll")]
    pub(crate) fn slide_moved(&mut self) {
        let base = i64::from(self.cell.1);
        self.lag = self
            .views
            .values()
            .find(|v| v.slide_lag() != 0)
            .map_or(0, |v| {
                let height = i64::from(v.cell().height.max(1));
                v.slide_lag()
                    .saturating_mul(base)
                    .checked_div(height)
                    .unwrap_or(0)
            });
        self.hover(self.pointer.ctrl);
    }

    /// Tells the shown console's screen which cell the pointer is over,
    /// and whether `ctrl` is held, which shows the hovered link's URI on an
    /// overlay row (ADR-1002, "What a link does"). A pointer that hides,
    /// or that is in the strip a display leaves past the grid, is over no
    /// cell, so it hovers no link.
    pub(crate) fn hover(&mut self, ctrl: bool) {
        self.pointer.ctrl = ctrl;
        let at = self.pointer_over();
        self.console.session.input(Input::Hover { at, ctrl });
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
    /// While the text slides, the row is the one the display shows under
    /// the pointer, and a line the slide shows outside the terminal's rows
    /// is under no cell.
    pub(crate) fn pointer_over(&self) -> Option<(usize, usize)> {
        if !self.pointer.visible {
            return None;
        }
        let col = usize::try_from(self.pointer.x.checked_div(self.cell.0)?).ok()?;
        #[cfg(feature = "smooth-scroll")]
        let row = usize::try_from(self.pointer_row()).ok()?;
        #[cfg(not(feature = "smooth-scroll"))]
        let row = usize::try_from(self.pointer.y.checked_div(self.cell.1)?).ok()?;
        (col < self.grid.0 && row < self.grid.1).then_some((col, row))
    }

    /// Reports a pointer event at the pointer to the program. While the
    /// text slides, the report names the terminal row of the line the
    /// display shows under the pointer, and its pixel lies that far up, in
    /// that line's cell. A pointer over a line the terminal has already
    /// moved off the screen sends no report.
    ///
    /// References:
    /// - ADR-1310 D11: a report names the line's terminal row, a press on a line moved off the screen sends none, and SGR-Pixels reports the place less the lag.
    fn report_pointer(&mut self, button: MouseButton, event: MouseEvent, mods: Mods) {
        if let Some(report) = self.pointer_report(button, event, mods) {
            self.console.session.input(Input::Report(report));
        }
    }

    /// The report of a pointer event at the pointer that
    /// [`Head::report_pointer`] sends, `None` when it sends none.
    pub(crate) fn pointer_report(
        &self,
        button: MouseButton,
        event: MouseEvent,
        mods: Mods,
    ) -> Option<Report> {
        let (x, y) = (self.pointer.x, self.pointer.y);
        #[cfg(feature = "smooth-scroll")]
        let y = {
            let off = usize::try_from(self.pointer_row()).map_or(true, |r| r >= self.grid.1);
            if self.lag != 0 && off {
                return None;
            }
            u32::try_from(i64::from(y).saturating_sub(self.lag).max(0)).unwrap_or(y)
        };
        Some(Report {
            cell: self.pointer_cell(),
            pixel: (x, y),
            button,
            event,
            mods,
        })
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
                let output = Input::Select(Select::Output(col, row));
                self.pointer.output = self.console.session.input(output).took;
                if self.pointer.output {
                    self.copy(selection);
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
                let select = match self.pointer.clicks {
                    1 => {
                        self.pointer.drag = Some(Drag {
                            from: (col, row),
                            moved: false,
                        });
                        Select::Start(col, row)
                    }
                    2 => Select::Word(col, row),
                    _ => Select::Line(col, row),
                };
                self.console.session.input(Input::Select(select));
                if self.pointer.clicks > 1 {
                    self.copy(selection);
                }
            }
            (Button::Left, false) => match self.pointer.drag.take() {
                Some(Drag { moved: true, .. }) => self.copy(selection),
                Some(Drag { moved: false, .. }) => {
                    self.console.session.input(Input::Select(Select::Clear));
                }
                None => {}
            },
            (Button::Middle, true) => {}
            (Button::Middle, false) => {
                self.paste(selection.as_deref());
                self.console.session.input(Input::Select(Select::Clear));
            }
            (Button::Right, _) => {
                self.pointer.drag = None;
                self.console.session.input(Input::Select(Select::Clear));
            }
        }
    }

    /// Copies the URI of the link under the pointer into the selection
    /// buffer and clears the selection. Returns false, changing nothing,
    /// when the pointer is over no link.
    fn copy_link(&mut self, selection: &mut Option<Vec<u8>>) -> bool {
        let over = self.pointer_over();
        let session = &mut self.console.session;
        let Some(uri) = over.and_then(|(x, y)| session.copy(Copy::LinkAt(x, y))) else {
            return false;
        };
        *selection = Some(uri.into_bytes());
        session.input(Input::Select(Select::Clear));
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
        let session = &mut self.console.session;
        if !session.input(Input::Hints(Hints::Start)).took {
            session.input(Input::Note(Some(crate::notice::words::NO_LINKS.to_owned())));
            self.note_shows = true;
            return;
        }
        session.input(Input::Note(Some(
            crate::notice::words::LINK_HINTS.to_owned(),
        )));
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
        let session = &mut self.console.session;
        let labelled: Vec<_> = session
            .link_hints()
            .iter()
            .map(|h| (h.link, h.label.clone()))
            .collect();
        match hints.key(&labelled, crate::hints::hint_key(keysyms, command)) {
            crate::hints::Step::Typed => {
                session.input(Input::Hints(Hints::Show(hints.typed())));
            }
            crate::hints::Step::Ignored => {}
            crate::hints::Step::Picked(link) => {
                let uri = session.copy(Copy::Link(link));
                self.end_link_hints();
                if let Some(uri) = uri {
                    let session = &mut self.console.session;
                    session.input(Input::Select(Select::Clear));
                    let note = crate::notice::words::link_copied(&uri);
                    session.input(Input::Note(Some(note)));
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
            let session = &mut self.console.session;
            session.input(Input::Hints(Hints::End));
            session.input(Input::Note(None));
            self.draw_now = true;
        }
    }

    /// Ends vtium's note on the overlay row, if one shows after link
    /// hints: at a key press or a pointer movement.
    pub(crate) fn end_note(&mut self) {
        if std::mem::take(&mut self.note_shows) {
            self.console.session.input(Input::Note(None));
            self.draw_now = true;
        }
    }

    /// Copies the selected text into the selection buffer; with nothing
    /// selected the buffer keeps what it holds.
    fn copy(&mut self, selection: &mut Option<Vec<u8>>) {
        if let Some(text) = self.console.session.copy(Copy::Selection) {
            *selection = Some(text.into_bytes());
        }
    }

    /// Pastes the selection buffer to the program, filtered, and
    /// bracketed while it asks, and sends it at once.
    pub(crate) fn paste(&mut self, selection: Option<&[u8]>) {
        if let Some(text) = selection {
            self.console.session.input(Input::Paste(text));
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
