//! The start set's turn: once a display has shown its first frame, the
//! first turn of the loop that finds the display's drawing here makes the
//! start set in the display's renderer. A full-screen program started a
//! second later, such as `vtium-config tui`, then finds the glyphs of its
//! boxes, arrows and bold text made, and its first frame draws them from
//! the cache instead of from the font (vtium/vtium#471).
//!
//! The set is made on the loop, at the end of a turn, after the turn's
//! input and draw. The console's first frame waits for none of it, and a
//! key that comes meanwhile waits for it once, at most the time the set
//! takes: about 2.5 ms on a desktop CPU. The set is made whole in that turn,
//! so no later turn is owed and the loop waits for its events as before.
//! A display whose frame is composing is passed over, and its frame's
//! return wakes the loop for a turn that makes the set. A frit's arrival
//! that replaces glyphs of the set makes them owed again, and the next
//! turn makes those alone.

use super::App;

impl App {
    /// Makes the start set in each display that has shown a frame and has
    /// none composing, while the VT is shown and the displays are awake.
    /// The notice screen draws in the built-in font alone and makes none.
    pub(super) fn start_glyphs(&mut self) {
        if !self.awake {
            return;
        }
        for head in self.heads.iter_mut().filter(|h| !h.notice_only) {
            for view in head.views.values_mut() {
                view.make_start_glyphs();
            }
        }
    }

    /// Whether every display of every head has made the start set, for
    /// the tests that wait for it.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn start_glyphs_done(&self) -> bool {
        self.heads
            .iter()
            .filter(|h| !h.notice_only)
            .flat_map(|h| h.views.values())
            .all(|v| !v.lost && v.start_glyphs_made().is_some() && !v.owes_start_glyphs())
    }

    /// How many glyphs of the start set the font has drawn for each
    /// display of every head, `None` for a display whose frame is
    /// composing.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn start_glyphs_drawn(&self) -> Vec<Option<u64>> {
        self.heads
            .iter()
            .flat_map(|h| h.views.values())
            .map(crate::head::view::View::start_glyphs_made)
            .collect()
    }

    /// The glyphs each display's frames drew from the font since this was
    /// last asked, as the render timer counts them: none where
    /// `render-timer` is off.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn take_glyph_misses(&mut self) -> u32 {
        let mut misses = 0u32;
        for head in &mut self.heads {
            for view in head.views.values_mut() {
                let px = u64::from(view.size.0).saturating_mul(u64::from(view.size.1));
                let report = view
                    .timer
                    .as_mut()
                    .and_then(|t| t.report(std::time::Duration::from_secs(1), px));
                misses = misses.saturating_add(report.map_or(0, |r| r.misses));
            }
        }
        misses
    }
}
