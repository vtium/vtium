//! A head's consoles (ADR-1401 D1): each a session with its own pty,
//! screen, scrollback and grid, one shown at a time on every display of
//! the head. The consoles keep their order, a ring the console chords
//! walk; under an open policy a console the chord opens joins the ring
//! just after the one shown, and the one shown leaves it when the chord
//! closes it.

use crate::respawn::Respawn;
use crate::term::{Local, Term};

#[cfg(feature = "session-processes")]
mod side;
#[cfg(feature = "session-processes")]
pub use side::{Copying, Pass, RemotePass, Session};

/// A console's session: in a vtium built without `session-processes`,
/// always its terminal in this process.
#[cfg(not(feature = "session-processes"))]
pub type Session = Local;

/// What a session gives its head's displays for one pass of drawing.
#[cfg(not(feature = "session-processes"))]
pub type Pass<'a> = crate::term::Present<'a>;

/// One console: its session, which holds its terminal and pty, and how
/// the head shows it.
pub struct Console {
    /// Never reused within the head: the pty's watch finds its console by
    /// it.
    pub(crate) id: u64,
    /// Its session's terminal and pty, which the head reaches only
    /// through the session's accessors. In a build with
    /// `session-processes`, the compositor's side of its session process
    /// once one runs it.
    pub(crate) session: Session,
    /// The id the seat gave the session's pty when it opened it or took it back,
    /// which it never gives another pty in a run: the keeper of the
    /// sessions' masters learns by it which master is kept under the
    /// console's name (ADR-1401 D13).
    pub(crate) pty_id: Option<u64>,
    /// Its command's starts and quick exits, once it has started: each
    /// console counts its own (the operator's answer on vtium/vtium#156).
    pub(crate) respawn: Option<Respawn>,
    /// Its program ended under `oneshot`, so it runs no session any more
    /// and keeps its place, showing that its session ended (ADR-1401 D1).
    pub(crate) ended: bool,
    /// How the console fits the head's displays while it is hidden; the
    /// head holds the shown console's.
    pub(crate) fit: Fit,
    /// What its terminal was last given for pictures, its image helper and
    /// the request out (ADR-1100 D7).
    #[cfg(feature = "images")]
    pub(crate) pictures: crate::head::images::Pictures,
}

/// How a console fits its head's displays: its grid, the base font height
/// it draws at and that font's cell, which a zoom changes for the console
/// shown alone. A hidden console's program starts again at its own grid
/// and cell (ADR-1401 D1), so it sees no resize when it is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Fit {
    pub(crate) grid: (usize, usize),
    pub(crate) font_size: u32,
    /// The base font's cell at `font_size`, in pixels.
    pub(crate) cell: (u32, u32),
    /// `font-size` in points, until a zoom.
    pub(crate) points: Option<u32>,
    /// `font-size=0`, until a zoom.
    pub(crate) auto_size: bool,
    /// The grid, in columns and rows, that a program asked for with
    /// XTWINOPS 8, until a zoom; `None` while the grid fills the displays.
    pub(crate) asked: Option<(usize, usize)>,
}

impl Console {
    pub(crate) fn new(id: u64, term: Term, fit: Fit) -> Console {
        Console {
            id,
            #[cfg(not(feature = "session-processes"))]
            session: Local::new(term),
            #[cfg(feature = "session-processes")]
            session: Session::new(Local::new(term)),
            pty_id: None,
            respawn: None,
            ended: false,
            fit,
            #[cfg(feature = "images")]
            pictures: crate::head::images::Pictures::default(),
        }
    }

    /// Whether its command has started.
    pub(crate) fn started(&self) -> bool {
        self.respawn.is_some()
    }

    /// Whether its session runs: its program started and has not exited,
    /// so its pty is open, in this process or, under the broker, in its
    /// session process.
    pub(crate) fn running(&self) -> bool {
        #[cfg(feature = "session-processes")]
        return self.session.runs();
        #[cfg(not(feature = "session-processes"))]
        self.session.pty().is_some()
    }
}

/// The ring position after `at`, or before it going `back`, of `len`.
pub(crate) fn step(at: usize, len: usize, back: bool) -> usize {
    if len == 0 {
        return 0;
    }
    if back {
        at.checked_sub(1).unwrap_or(len.saturating_sub(1))
    } else {
        at.saturating_add(1).checked_rem(len).unwrap_or(0)
    }
}

/// The index in the hidden list, beside the shown console at ring
/// position `at`, of the console at ring position `to`.
pub(crate) fn hidden_index(to: usize, at: usize) -> usize {
    if to < at { to } else { to.saturating_sub(1) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_wraps_both_ways() {
        assert_eq!(step(0, 3, false), 1);
        assert_eq!(step(2, 3, false), 0);
        assert_eq!(step(0, 3, true), 2);
        assert_eq!(step(2, 3, true), 1);
        assert_eq!(step(0, 1, false), 0);
        assert_eq!(step(0, 0, true), 0);
    }

    #[test]
    fn a_ring_position_maps_into_the_hidden_list_around_the_shown() {
        // The ring a b C d, C shown at 2: a and b keep their index, d is 2.
        assert_eq!(hidden_index(0, 2), 0);
        assert_eq!(hidden_index(1, 2), 1);
        assert_eq!(hidden_index(3, 2), 2);
    }
}
