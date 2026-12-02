//! The session's half of the pointer: the reports to a program that
//! tracks the pointer, and vtium's selection on the screen. The
//! compositor keeps the other half: the pointer's place in pixels and
//! its shape, which button's press is vtium's or the program's, the
//! clicks and the drag, the wheel's zoom, and the seat's one selection
//! that a copy fills. It reads the program's mouse modes from the
//! session to choose, and sends the session each event in cells and
//! pixels as an [`Input`](super::Input).
//!
//! References:
//! - ADR-1400 D4, "One process for each session": the pointer crosses the seam in cells and pixels.
//! - ADR-1400 D4, the note of 2026-12-02 on the selection and the links: the session keeps the selected cells.

use vtium_term::{Mods, MouseButton, MouseEvent, MouseTracking};

use super::Local;

/// A pointer event for a program that tracks the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    /// The cell under the pointer, as a column and a row.
    pub cell: (usize, usize),
    /// The pointer, in the grid's pixels, for the pixel reports (mode
    /// 1016).
    pub pixel: (u32, u32),
    pub button: MouseButton,
    pub event: MouseEvent,
    pub mods: Mods,
}

/// A change to vtium's selection, at a column and a row of the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Select {
    /// A selection of characters starts at the cell.
    Start(usize, usize),
    /// The selection extends to the cell.
    To(usize, usize),
    /// The word at the cell is selected.
    Word(usize, usize),
    /// The line at the cell is selected.
    Line(usize, usize),
    /// The output of the command at the cell, as OSC 133 marked it, is
    /// selected as whole lines. It takes effect on a line of a command's
    /// output; anywhere else the selection clears.
    Output(usize, usize),
    /// The selection clears.
    Clear,
}

impl Local {
    /// The mouse tracking the program asked for.
    pub fn mouse_tracking(&self) -> MouseTracking {
        self.term().terminal.mouse_tracking()
    }

    /// Whether the program asked with XTSHIFTESCAPE 1 that Shift reach it,
    /// so Shift no longer makes a pointer event vtium's.
    pub fn mouse_captures_shift(&self) -> bool {
        self.term().terminal.mouse_captures_shift()
    }

    /// Reports `report` to the program.
    pub(super) fn report(&mut self, report: Report) {
        let (col, row) = report.cell;
        let (x, y) = report.pixel;
        self.term_mut()
            .terminal
            .mouse(col, row, x, y, report.button, report.event, report.mods);
    }

    /// Changes the selection as `select` asks. Returns whether a command's
    /// output was selected.
    pub(super) fn select(&mut self, select: Select) -> bool {
        let screen = self.term_mut().terminal.screen_mut();
        match select {
            Select::Start(col, row) => screen.select_start(col, row),
            Select::To(col, row) => screen.select_to(col, row),
            Select::Word(col, row) => screen.select_word(col, row),
            Select::Line(col, row) => screen.select_line(col, row),
            Select::Output(col, row) => {
                if screen.select_output(col, row) {
                    return true;
                }
                screen.clear_selection();
            }
            Select::Clear => screen.clear_selection(),
        }
        false
    }
}
