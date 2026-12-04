//! The terminal of a console's session: the terminal state the child's
//! output drives, when it presents (mode 2026 and coalescing), the blink
//! phases, and the times from a key to the frame that shows its echo.
//!
//! This module is the session side of the seam between the terminal and
//! the drawing. A console holds its session as one [`Local`], the
//! terminal with the pty its program runs on, and the head and the loop
//! reach the terminal only through the session's methods and the values
//! that cross the seam. The displays draw from a [`Present`], which
//! carries the screen as a [`Snapshot`], and give back plain values:
//! whether a display still owes the finished frame of a synchronized
//! update, how many rows of history above the screen their frames hold,
//! and when a frame that carries a key's echo was presented. The module
//! names nothing of the drawing side, so that the session can later run
//! in a process of its own.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": what crosses between a session and the compositor.
//! - ADR-1513 D4: the card that keeps the session side apart from the drawing side.

use std::process::ExitStatus;
use std::rc::Rc;
use std::time::Instant;

use vtium_platform::pty::{Consumer, Replies};
use vtium_term::{Age, CursorStyle, GridRequest, Terminal};

use crate::blink::Blink;
use crate::sync::{Action, Coalesce, Sync};

mod input;
mod local;
mod pictures;
mod pointer;
mod present;
#[cfg(feature = "session-processes")]
mod process;
pub mod requests;
mod settings;
mod snapshot;
#[cfg(feature = "session-processes")]
pub mod wire;

pub use input::{Answer, Copy, Hints, Input, Report, Select};
pub use local::Local;
#[cfg(feature = "images")]
pub use pictures::{Helper, Offer, PictureInput, PictureRequest, Pictures, REPLY_TIMEOUT, iterm2};
pub use present::{Phases, Present, Tick};
pub use snapshot::Snapshot;

pub(crate) use settings::{Recolor, Scrollback, Settings};
#[cfg(all(feature = "session-processes", feature = "scroll-pan"))]
pub(crate) use snapshot::Above;

/// The clock the terminal reads while it parses: the loop's, or a test's.
pub type Clock = Rc<dyn Fn() -> Instant>;

/// A session's terminal and the rules for when it presents.
pub struct Term {
    pub terminal: Terminal,
    pub sync: Sync,
    pub coalesce: Coalesce,
    pub blink: Blink,
    /// Which frame each animated picture of the console shows (ADR-1102
    /// D3).
    #[cfg(feature = "images")]
    pub animation: crate::animation::AnimationClock,
    pub(crate) clock: Clock,
    /// The pty holds output the last input call left.
    pub unparsed: bool,
    /// Output changed the screen this turn: a cell, a picture or the
    /// cursor. Output that changes none of them, such as a sixel picture's
    /// data before its end, asks no display to draw.
    pub changed: bool,
    /// A frame end or a timeout asks every display of the head to present.
    pub present: bool,
    /// A synchronized update ended, and a display of the head has not yet
    /// taken the finished frame to draw. Until each has, the terminal
    /// takes no more of the child's output, so the start of the next
    /// update cannot hide the finished frame. A display whose draw waits
    /// for its flip in flight takes the frame when the flip ends.
    ///
    /// References:
    /// - ADR-1401 D2, the note of 2026-11-17: the parser stops at a
    ///   frame's end, and vtium keeps no copy of the finished frame.
    pub unshown: bool,
    /// The text area that the console's program asked for with XTWINOPS 8,
    /// while vtium still searches for the height that meets it, because
    /// the font helper has yet to answer at a height the search needs.
    /// Until the search ends and the console is resized, the terminal
    /// takes no more of the child's output, so a size report that follows
    /// the request answers the new size. A console hidden meanwhile keeps
    /// the request, and vtium carries the search on once it is shown, as
    /// with a request the console still holds. The request ends with the
    /// session that asked for it.
    pub sizing: Option<GridRequest>,
    /// The child exited and its output has been read.
    pub exited: Option<ExitStatus>,
    /// Bytes of the child's output parsed since the start.
    pub parsed: u64,
    /// The keys sent to the program since the start ([`Term::key_sent`]).
    keys: u64,
    /// When each of the last [`KEYS_KEPT`] keys was sent, at the key's
    /// number modulo [`KEYS_KEPT`].
    sent_at: [Option<Instant>; KEYS_KEPT],
    /// The keys sent to the program when its output last changed the
    /// screen. The output parsed after a key answers that key, so a frame
    /// that carries the output carries the key's echo.
    pub(crate) answered: u64,
    /// The time from each key to the present of the frame that carries its
    /// echo.
    echoes: Echoes,
    /// How many rows of history above the screen each view of this term
    /// asks its frames to hold: the overscan's, or the rows the spare lines
    /// above its grid show. Each view keeps its own count and the term
    /// holds a weak reference to it, so the count of a view that goes away
    /// no longer counts. The frames taken for every view hold the most any
    /// view still asks for.
    #[cfg(feature = "scroll-pan")]
    asks: Vec<std::rc::Weak<std::cell::Cell<usize>>>,
}

/// How many keys' send times a term keeps. A display whose last frame
/// carried an older key's echo measures its next echo from the oldest key
/// kept that the program's output has answered, and measures none when
/// the output answered only keys older than those kept.
const KEYS_KEPT: usize = 8;

/// The key-to-present times a term's displays measured: the time from a
/// key vtium sent to the program until a display presents the first frame
/// that carries output the program wrote after that key. When several
/// keys wait for their echo, the frame that carries the echo answers the
/// oldest of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Echoes {
    /// The frames presented since the start that carried a key's echo,
    /// one for each display that presented one.
    pub count: u64,
    /// The key-to-present time of the last such frame.
    pub last: Option<std::time::Duration>,
    /// The figures since the log's last line took them.
    pub figures: EchoFigures,
}

/// The key-to-present times measured since the log's last line: how many,
/// their sum and the largest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EchoFigures {
    pub count: u32,
    pub sum: std::time::Duration,
    pub max: std::time::Duration,
}

impl Echoes {
    fn add(&mut self, time: std::time::Duration) {
        self.count = self.count.saturating_add(1);
        self.last = Some(time);
        let f = &mut self.figures;
        f.count = f.count.saturating_add(1);
        f.sum = f.sum.saturating_add(time);
        f.max = f.max.max(time);
    }
}

impl Term {
    pub fn new(terminal: Terminal, sync: Sync, blink: Blink, clock: Clock) -> Term {
        Term {
            terminal,
            sync,
            coalesce: Coalesce::default(),
            blink,
            #[cfg(feature = "images")]
            animation: crate::animation::AnimationClock::default(),
            clock,
            unparsed: false,
            changed: false,
            present: false,
            unshown: false,
            sizing: None,
            exited: None,
            parsed: 0,
            keys: 0,
            sent_at: [None; KEYS_KEPT],
            answered: 0,
            echoes: Echoes::default(),
            #[cfg(feature = "scroll-pan")]
            asks: Vec::new(),
        }
    }

    /// The palette the terminal draws in.
    pub(crate) fn palette(&self) -> &vtium_term::Palette {
        self.terminal.palette()
    }

    /// Notes the count of rows above the screen that a view asks its
    /// frames to hold, which the view keeps up to date in `ask`.
    #[cfg(feature = "scroll-pan")]
    pub(crate) fn ask_rows_above(&mut self, ask: &Rc<std::cell::Cell<usize>>) {
        self.asks.retain(|w| w.strong_count() > 0);
        if !self
            .asks
            .iter()
            .any(|w| std::ptr::eq(w.as_ptr(), Rc::as_ptr(ask)))
        {
            self.asks.push(Rc::downgrade(ask));
        }
    }

    /// The most rows above the screen that a view of this term still asks
    /// its frames to hold. The count goes down when the view that asked for
    /// the most goes away or asks for fewer.
    #[cfg(feature = "scroll-pan")]
    pub(crate) fn rows_above(&self) -> usize {
        self.asks
            .iter()
            .filter_map(std::rc::Weak::upgrade)
            .map(|a| a.get())
            .max()
            .unwrap_or(0)
    }

    /// A key went to the program. It opens a key's window on each display:
    /// every change the program's output makes to the screen draws at once
    /// until the display's next flip completes, which each display tells
    /// from [`Term::keys`].
    ///
    /// The term also notes when the key was sent, so the display that
    /// presents the key's echo can measure the time in between
    /// ([`Term::echoes`]).
    ///
    /// References:
    /// - ADR-1401 D2: a key's window, and when it closes.
    pub fn key_sent(&mut self) {
        self.keys = self.keys.wrapping_add(1);
        let at = (self.clock)();
        if let Some(slot) = self.sent_at.get_mut(kept_slot(self.keys)) {
            *slot = Some(at);
        }
    }

    /// When the oldest key was sent that came after key number `seen`,
    /// that the program's output has answered, and that the term still
    /// keeps. `None` when no such key exists: the output answered no key
    /// after `seen`, or every key it answered is older than the keys kept.
    /// A key sent after the last answer is never returned, because a frame
    /// taken now does not carry its echo.
    pub(crate) fn first_key_after(&self, seen: u64) -> Option<Instant> {
        // Key numbers wrap, so each test measures a distance from `seen`.
        let answered = self.answered.wrapping_sub(seen);
        if answered == 0 {
            return None;
        }
        let back = self.keys.wrapping_sub(seen).min(KEYS_KEPT as u64);
        let first = self.keys.wrapping_sub(back).wrapping_add(1);
        if first.wrapping_sub(seen) > answered {
            return None;
        }
        self.sent_at.get(kept_slot(first)).copied().flatten()
    }

    /// The key-to-present times the term's displays measured.
    pub fn echoes(&self) -> &Echoes {
        &self.echoes
    }

    /// The key-to-present figures since the log's last line, which the
    /// head's frame times line takes.
    pub(crate) fn echo_figures(&mut self) -> &mut EchoFigures {
        &mut self.echoes.figures
    }

    /// The keys sent to the program since the start. A view keeps the
    /// count from when its display's last flip completed, and while the
    /// two differ, a key's window is open on that display.
    pub fn keys(&self) -> u64 {
        self.keys
    }

    /// What a hold's rules asked for.
    pub fn act(&mut self, action: Action) {
        match action {
            Action::Present | Action::Expired => {
                self.present = true;
                self.unshown = true;
            }
            Action::None | Action::Arm => {}
        }
    }

    /// Whether the terminal takes the child's output now: no finished
    /// frame waits for a display, no request waits for the turn that
    /// carries it out or for the font helper's answers ([`Term::sizing`]),
    /// and the replies the console holds for a late cell
    /// have not reached the bound on waiting replies. While the pty holds
    /// output and this is true, the loop turns again at once. A full hold
    /// stops the reading until the release, since the held replies reach
    /// no pty and so nothing else stops the loop from turning at once.
    pub fn takes_input(&self) -> bool {
        !(self.unshown
            || self.sizing.is_some()
            || self.terminal.font_requested()
            || self.terminal.grid_requested()
            || self.terminal.display_requested()
            || (self.terminal.replies_held() && self.terminal.replies_full()))
    }

    /// The turn drew what it could of the head's displays, and `owed` says
    /// whether any of them still owes the finished frame of a synchronized
    /// update. Once none does, the terminal takes the child's output again.
    pub fn drawn(&mut self, owed: bool) {
        if self.unshown {
            self.unshown = owed;
        }
    }

    /// Parses what the terminal takes of `output`, the child's output, and
    /// passes the terminal's replies to `reply`. Returns the bytes taken,
    /// as [`Consumer::output`] does, which reads the pty through it.
    pub(crate) fn parse(&mut self, output: &[u8], reply: &mut dyn FnMut(&[u8])) -> usize {
        // The output after a synchronized update's end waits until each
        // display has taken the finished frame. The output after an OSC 50
        // request waits for the turn that switches the font, so a query
        // that follows names the new set, the output after an XTWINOPS 8
        // request for the turn that resizes, so a size report that follows
        // answers the new size, and the output after setBackground or
        // setForeground for the turn that takes it, so the seat takes each
        // in order.
        if !self.takes_input() {
            return 0;
        }
        let start = (self.clock)();
        let before = Shown::now(&mut self.terminal);
        let taken = self.terminal.input(output);
        let out = self.terminal.take_replies();
        if !out.is_empty() {
            reply(&out);
        }
        let end = (self.clock)();
        self.coalesce.input(start, end, taken);
        self.unparsed = taken < output.len();
        if before.changed(&self.terminal) {
            self.changed = true;
            // This output answers every key sent so far.
            self.answered = self.keys;
        }
        self.parsed = self
            .parsed
            .saturating_add(u64::try_from(taken).unwrap_or(u64::MAX));
        let action = self.sync.input(&mut self.terminal, end, self.unparsed);
        self.act(action);
        taken
    }
}

/// A frame that carries the echo of a key sent at `key` was presented
/// now, as `clock` reads it: `term` records the time in between.
pub(crate) fn echoed(term: &mut Term, key: Option<Instant>, clock: &dyn Fn() -> Instant) {
    if let Some(key) = key {
        term.echoes.add(clock().saturating_duration_since(key));
    }
}

/// Where a term keeps key number `key`'s send time.
fn kept_slot(key: u64) -> usize {
    usize::try_from(key.checked_rem(KEYS_KEPT as u64).unwrap_or(0)).unwrap_or(0)
}

/// What a frame shows of the screen before an input call or a key, to
/// tell whether the call or the key changed it.
pub(crate) struct Shown {
    /// A checkpoint of the cells' damage: a cell marked after it changed,
    /// written, erased, scrolled, or under a picture added, moved or
    /// removed, or every cell at once, as a resize, a palette change or a
    /// switch of screens marks them.
    since: Age,
    /// The cursor's place, DECTCEM and DECSCUSR. A frame carries the
    /// cursor, and moving it marks no cell, so a cursor change changes the
    /// screen without any cell's damage. OSC 12's color is the palette's,
    /// and a palette change marks every cell.
    cursor: ((usize, usize), bool, CursorStyle),
    /// The pointer's shape, OSC 22's. A new shape draws the pointer again
    /// and marks no cell, as a cursor change does.
    pointer: vtium_term::PointerShape,
}

impl Shown {
    pub(crate) fn now(terminal: &mut Terminal) -> Shown {
        Shown {
            since: terminal.screen_mut().checkpoint(),
            cursor: Shown::cursor(terminal),
            pointer: terminal.pointer_shape(),
        }
    }

    fn cursor(terminal: &Terminal) -> ((usize, usize), bool, CursorStyle) {
        let screen = terminal.screen();
        (
            screen.cursor(),
            screen.cursor_visible(),
            terminal.cursor_style(),
        )
    }

    /// Whether `terminal`'s screen changed since: a cell, the cursor or
    /// the pointer's shape.
    pub(crate) fn changed(&self, terminal: &Terminal) -> bool {
        let damage = terminal.screen().damage();
        self.cursor != Shown::cursor(terminal)
            || self.pointer != terminal.pointer_shape()
            || (0..damage.rows()).any(|row| damage.row_changed(row, self.since))
    }
}

impl Consumer for Term {
    fn output(&mut self, output: &[u8], replies: &mut Replies<'_>) -> usize {
        self.parse(output, &mut |reply| replies.write(reply))
    }

    fn exited(&mut self, status: ExitStatus) {
        // the next session starts with no picture upload left open
        self.terminal.session_ended();
        self.exited = Some(status);
    }
}

#[cfg(test)]
mod tests;
mod words;
