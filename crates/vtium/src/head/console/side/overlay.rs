//! The overlay row of a console whose session runs in a session process.
//!
//! In a vtium that runs as one process, the session's terminal decides
//! the overlay row, and its frame carries the row and its text. A session
//! process's frame carries no overlay row, so the compositor makes the
//! row itself from what it has. That is the cell under the pointer and
//! whether Ctrl is held, as the head last sent them, and vtium's note,
//! which the head keeps. It also reads the link that the newest frame
//! names under the pointer, the labels of link hints, and the hovered
//! link's address. The address comes from a copy that names the link,
//! as a Ctrl+click copies it. The row follows the terminal's rules:
//!
//! - While vtium's note is set, the note shows. With no link hints on, it
//!   goes on the bottom row, or on the top row while the pointer is on
//!   the bottom row. While link hints are on, it goes on the bottom row,
//!   on the top row while a label lies on the bottom row, and on no row
//!   while labels lie on both.
//! - Otherwise, while Ctrl is held and the pointer is over a link, the
//!   link's address shows, on the bottom row, or on the top row while
//!   the pointer is on the bottom row. The link is the one the newest
//!   frame names, so the address changes to another link's with the
//!   frame that underlines that link. Until the copy's answer comes, no
//!   address shows.
//!
//! A frame may renumber the links, as the session's link store renumbers
//! the links it keeps when it frees room. So the compositor asks for the
//! address again after each frame while the row shows one, with at most
//! one copy out at a time.
//!
//! References:
//! - ADR-1002, section 4: the overlay row and the pointer.
//! - ADR-1002, section 7: where the line of link hints goes.
//! - ADR-1400 D4, the note of 2026-12-02 on the selection and the links: the compositor draws the address from a copy's answer, and the overlay itself does not cross.

use vtium_term::LinkId;

use crate::head::remote::Remote;
use crate::term::Copy;

/// What the compositor keeps to make a console's overlay row while a
/// session process runs its terminal.
#[derive(Default)]
pub(super) struct Overlay {
    /// The cell under the pointer, a column and a row, as the head last
    /// sent it.
    pointer: Option<(usize, usize)>,
    /// Ctrl is held, as the head last sent it.
    ctrl: bool,
    /// vtium's note, which shows in place of an address.
    note: Option<String>,
    /// A link's address, by the number a frame gives the link, as a copy
    /// answered it; empty when the link holds none.
    address: Option<(u16, String)>,
    /// The copy of an address that waits for its answer: the copy's id
    /// and the link's number.
    asking: Option<(u32, u16)>,
    /// A frame came while the copy waited, so the address is asked for
    /// again once the answer comes.
    again: bool,
}

impl Overlay {
    /// The head sent the cell under the pointer, and whether Ctrl is held.
    pub(super) fn hover(&mut self, at: Option<(usize, usize)>, ctrl: bool) {
        self.pointer = at;
        self.ctrl = ctrl;
    }

    /// The cell under the pointer and whether Ctrl is held, once the head
    /// sent a cell, for a session process that starts later.
    pub(super) fn pointer(&self) -> Option<((usize, usize), bool)> {
        self.pointer.map(|at| (at, self.ctrl))
    }

    /// The head set vtium's note, or took it away.
    pub(super) fn note(&mut self, note: Option<String>) {
        self.note = note;
    }

    /// Forgets the addresses an older session process gave, whose links'
    /// numbers mean nothing to a new one.
    pub(super) fn forget(&mut self) {
        self.address = None;
        self.asking = None;
        self.again = false;
    }

    /// Takes the answer to the copy `id` when it is the address asked
    /// for, and says whether it was.
    pub(super) fn answered(&mut self, id: u32, text: &str) -> bool {
        match self.asking {
            Some((asked, link)) if asked == id => {
                self.asking = None;
                self.address = Some((link, text.to_owned()));
                true
            }
            _ => false,
        }
    }

    /// Makes `remote`'s overlay row again, and asks the session process
    /// for the address the row needs. `frame` says that a frame came
    /// since the last time, which may have renumbered the links. Returns
    /// whether the row changed.
    pub(super) fn update(&mut self, remote: &mut Remote, frame: bool) -> bool {
        if let Some(link) = self.wanted(remote.hovered()) {
            match self.asking {
                Some((_, asked)) if asked == link => self.again |= frame,
                _ => {
                    let known = self.address.as_ref().is_some_and(|(l, _)| *l == link);
                    if !known || frame || self.again {
                        self.ask(remote, link);
                    }
                }
            }
        }
        let row = self.row(remote);
        if remote.overlay() == row.as_ref() {
            return false;
        }
        remote.set_overlay(row);
        true
    }

    /// Asks the session process for the address of link `link`.
    fn ask(&mut self, remote: &mut Remote, link: u16) {
        self.again = false;
        self.asking = remote
            .copy(Copy::Link(LinkId::new(u32::from(link))))
            .map(|id| (id, link));
    }

    /// The link whose address the row shows: the one the newest frame
    /// names under the pointer, while Ctrl is held and no note shows.
    fn wanted(&self, hovered: Option<u16>) -> Option<u16> {
        hovered.filter(|_| self.ctrl && self.pointer.is_some() && self.note.is_none())
    }

    /// The overlay row and its text, as the module's comment lists the
    /// rules, or none.
    fn row(&self, remote: &Remote) -> Option<(usize, String)> {
        let screen = remote.screen();
        let rows = usize::from(screen.layout().rows);
        let last = rows.saturating_sub(1);
        // the bottom row, or the top one while the pointer is on the bottom
        let away = |y: usize| if y == last && last > 0 { 0 } else { last };
        if let Some(note) = &self.note {
            let hints = screen.link_hints();
            let label_on = |row: usize| hints.iter().any(|h| h.at.1 == row);
            let row = match (hints.is_empty(), label_on(0), label_on(last)) {
                (true, ..) => Some(self.pointer.map_or(last, |(_, y)| away(y))),
                (false, true, true) => None,
                (false, false, true) => Some(0),
                (false, ..) => Some(last),
            };
            return row.map(|row| (row, note.clone()));
        }
        let link = self.wanted(remote.hovered())?;
        let (_, address) = self
            .address
            .as_ref()
            .filter(|(l, address)| *l == link && !address.is_empty())?;
        let (_, y) = self.pointer?;
        Some((away(y), address.clone()))
    }
}
