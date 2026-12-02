//! A console's program's output that waits for the font helper's answer
//! about a character cell: after a font switch whose new cell is late, the
//! console holds its replies, and a text area request holds the output
//! until the cell at each height it tries is known. A program never sees a
//! grid that is about to change. While such a wait lasts, the font set's
//! helper answers within its short bound, and once it has lasted a second
//! the head says why the output paused.
//!
//! References:
//! - Decision 185 of 2026-11-30 (vtium/vtium#477): the short bound and the
//!   notice.
//! - ADR-1200 D17: the cell that comes after the wait.

use std::time::Instant;

use super::App;

impl App {
    /// Whether head `h`'s shown console holds its program's output for the
    /// font helper's answer about a character cell: a text area request
    /// waits for the cell at a height ([`App::request_grid`]), or the
    /// console holds its replies until the cell of the font set it switched
    /// to comes ([`App::waits_for_cell`]).
    fn holds_for_cell(&self, h: usize) -> bool {
        let Some(head) = self.heads.get(h) else {
            return false;
        };
        let term = head.console.session.term();
        term.sizing.is_some() || (term.terminal.replies_held() && self.waits_for_cell(h))
    }

    /// Tells each font set's helper at `now` whether a console's output
    /// waits for its answer, so a hung helper is ended within the short
    /// bound ([`crate::helper::CELL_ANSWER_MS`]), and each head whether its
    /// shown console's output waits, for the notice that says why. The
    /// state alone sets both, at each turn that takes the helpers' answers.
    pub(super) fn output_holds(&mut self, now: Instant) {
        let held: Vec<bool> = (0..self.heads.len())
            .map(|h| self.holds_for_cell(h))
            .collect();
        let heads = &self.heads;
        for (name, frit) in &mut self.frits {
            let holds = heads
                .iter()
                .zip(&held)
                .any(|(head, &held)| held && head.frit() == Some(name.as_str()));
            if let Some(helper) = &mut frit.helper {
                helper.holds_output(holds, now);
            }
        }
        for (head, held) in self.heads.iter_mut().zip(held) {
            head.output_held(held, now);
        }
    }
}
