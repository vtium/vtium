//! A console's session side as one value: its terminal and the pty its
//! program runs on. The head keeps one for each console. The head and the
//! loop reach the terminal only through the session's methods and the
//! values that cross the seam, so the two sides meet in one place.
//!
//! In a vtium that runs as one process, the console holds this value
//! itself. Once each session runs in a process of its own, the session
//! process holds it, and the compositor keeps only what crosses the
//! seam.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": the two sides, and the one seam between them.

use vtium_platform::pty::Pty;
use vtium_term::GridRequest;

use super::Term;
use super::requests::{Answer, Kind, Request};
use super::settings::{Recolor, Settings};
use crate::blink::{Arm, Timer};

/// A console's session: its terminal and, while its program runs, the
/// pty that joins the terminal to the program.
pub struct Local {
    pub(super) term: Term,
    pub(super) pty: Option<Pty>,
    /// The settings record the session took last; `None` until its first.
    pub(super) settings: Option<Settings>,
}

impl Local {
    /// A session with `term` and no program yet.
    pub(crate) fn new(term: Term) -> Local {
        Local {
            term,
            pty: None,
            settings: None,
        }
    }

    /// The session's terminal, which the session's own modules and the
    /// tests read. The head and the loop never reach it.
    pub fn term(&self) -> &Term {
        &self.term
    }

    /// The session's terminal, to change, as [`Local::term`].
    pub fn term_mut(&mut self) -> &mut Term {
        &mut self.term
    }

    /// The pty its program runs on, while the program runs.
    pub fn pty(&self) -> Option<&Pty> {
        self.pty.as_ref()
    }

    /// The pty its program runs on, to write to or resize.
    pub fn pty_mut(&mut self) -> Option<&mut Pty> {
        self.pty.as_mut()
    }

    /// The terminal and the pty at once, for work that feeds one from the
    /// other.
    pub(crate) fn parts_mut(&mut self) -> (&mut Term, Option<&mut Pty>) {
        (&mut self.term, self.pty.as_mut())
    }

    /// Gives the session the pty its program runs on, or with `None`
    /// closes the pty it had.
    pub(crate) fn set_pty(&mut self, pty: Option<Pty>) {
        self.pty = pty;
    }

    /// Takes the pty out of the session, which then runs no program.
    pub(crate) fn take_pty(&mut self) -> Option<Pty> {
        self.pty.take()
    }

    /// Ends the terminal's hold of the replies and sends them to the
    /// program as replies, which count against the pty's bound on replies.
    /// Without a pty they wait in the terminal.
    pub(crate) fn send_held_replies(&mut self) {
        if !self.term.terminal.replies_held() {
            return;
        }
        self.term.terminal.release_replies();
        if let Some(pty) = &mut self.pty {
            let bytes = self.term.terminal.take_replies();
            if !bytes.is_empty() {
                pty.reply(&bytes);
            }
        }
    }
}

/// What the session asks of the compositor, and the compositor's answers.
impl Local {
    /// Takes the session's request of `kind`, if it made one. The
    /// compositor takes each kind at its own point of its turn, and a
    /// request of a kind it does not take stays in the session. While the
    /// console is hidden, `shown` false, a kind that
    /// [`Kind::waits_until_shown`] gives nothing and stays too, and a font
    /// or a grid request that stays keeps the program's output back.
    pub fn request(&mut self, kind: Kind, shown: bool) -> Option<Request> {
        if !shown && kind.waits_until_shown() {
            return None;
        }
        let terminal = &mut self.term.terminal;
        match kind {
            Kind::Bell => terminal.take_bell().then_some(Request::Bell),
            Kind::Clipboard => terminal.take_clipboard_write().map(Request::Clipboard),
            Kind::Font => terminal
                .take_font_switch()
                .map(Request::Font)
                .or_else(|| terminal.take_look_trial().map(Request::Look)),
            Kind::Grid => terminal.take_grid_request().map(Request::Grid),
            Kind::Display => terminal.take_display_request().map(Request::Display),
            Kind::Blank => terminal.take_blank_request().map(Request::Blank),
        }
    }

    /// Takes the compositor's `answer`.
    pub fn answer(&mut self, answer: Answer<'_>) {
        let terminal = &mut self.term.terminal;
        match answer {
            Answer::HoldReplies => terminal.hold_replies(),
            Answer::SendHeldReplies => self.send_held_replies(),
            Answer::Trial { name, points } => {
                terminal.set_font_trial(name, points);
            }
            Answer::NoTrial => terminal.clear_font_trial(),
            Answer::TrialOutcome { outcome, name } => {
                terminal.set_trial_outcome(outcome, name);
            }
            Answer::FontName(name) => {
                if !terminal.set_font_name(name) {
                    terminal.clear_font_name();
                }
            }
            Answer::GridWaits(request) => self.term.sizing = Some(request),
            Answer::GridDone => self.term.sizing = None,
        }
    }

    /// Whether the session holds its replies ([`Answer::HoldReplies`]).
    pub fn replies_held(&self) -> bool {
        self.term.terminal.replies_held()
    }

    /// The text area whose search waits ([`Answer::GridWaits`]).
    pub fn grid_waits(&self) -> Option<GridRequest> {
        self.term.sizing
    }

    /// The blink timers to arm when the terminal activates: the text's, and
    /// the cursor's at the interval its program set.
    pub(crate) fn blink_timers(&self) -> impl Iterator<Item = (Timer, Arm)> + use<> {
        let terminal = &self.term.terminal;
        let cursor = crate::blink::cursor_period(terminal);
        self.term.blink.activate(cursor, terminal.cursor_blinks())
    }
}

/// The settings the compositor reads from vtium.conf for the session.
impl Local {
    /// Takes `settings`. The first record sets every setting the terminal
    /// takes after it is made. A later record changes only what a reload
    /// changes at once, and a palette that changed reaches the colors a
    /// running program draws in as `recolor` says.
    pub(crate) fn take_settings(&mut self, settings: Settings, recolor: Recolor) {
        match &self.settings {
            None => settings.apply(&mut self.term),
            Some(old) => settings.change(old, &mut self.term, self.pty.is_some(), recolor),
        }
        self.settings = Some(settings);
    }
}
