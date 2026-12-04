//! The settings a session's terminal takes from vtium.conf, as one record:
//! the palette, the switches of the font, window and display operations,
//! `backspace-delete`, `blink`, `text-direction`, `cluster-width`, `TERM`,
//! `sync-timeout`, the scrollback's bounds and the image limits. A session
//! reads no file, so the compositor reads vtium.conf, makes the record and
//! gives it to the session: at the session's start, at each reload, when a
//! login changes the head's palette, and when the head takes the keys a
//! reload applies at once. In a vtium that runs as one process, the head
//! hands the record to the console's [`Local`](super::Local) by a method
//! call.
//!
//! The first record a session takes sets the whole terminal. A later
//! record changes only what a reload changes at once: the three switches,
//! the blink phases, the hold of mode 2026, the image limits, the palette
//! and the scrollback's bounds where they rose. The keys that wait for a
//! console's next session ride in the record too: `backspace-delete`,
//! `TERM`'s table, `text-direction`, `cluster-width`, the cursor's blink
//! and the state DECSCLM starts in, and a scrollback bound that fell. The running session keeps the
//! values it started with, and the reset that starts the console's next
//! session gives the terminal the last record's values. A session process starts with each session, so
//! its terminal is made from the newest record.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": a session process opens no file of its own.
//! - ADR-1406 D3: the keys a reload applies at once, on every console, and those that wait for a console's next session, its edit of 2026-12-02.
//! - ADR-1406 D4: at a reload the palette applies at once, and a program's own colors stay.
//! - ADR-1310 D8: `smooth-scroll` sets DECSCLM's start, as `blink` sets the cursor's.

use std::time::Duration;

use vtium_term::{ClusterWidth, Palette, Special, Terminal};

use super::{Clock, Term};
use crate::blink::Blink;
use crate::sync::Sync;

/// A console's scrollback bounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Scrollback {
    /// The most lines the scrollback can ever hold, which the terminal
    /// takes once, when it is made.
    pub(crate) cap: usize,
    /// The most lines it holds, `sb-size` within the cap.
    pub(crate) lines: usize,
    /// The most bytes its lines hold: `sb-memory` when the configuration
    /// sets it, else the most that the budget which follows the grid may
    /// be.
    pub(crate) bytes: usize,
    /// The configuration sets `sb-memory`, so the budget stays at `bytes`
    /// through every resize.
    pub(crate) memory_set: bool,
}

/// What a session's terminal takes from vtium.conf.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Settings {
    pub(crate) scrollback: Scrollback,
    /// `backspace-delete`: Backspace sends DEL rather than BS.
    pub(crate) backspace_delete: bool,
    /// `blink`: the cursor a session starts with blinks. A style a
    /// program chooses later blinks as it says.
    pub(crate) cursor_blink: bool,
    /// The blink phases that `blink` and `blink-text` ask for, both
    /// shown.
    pub(crate) blink: Blink,
    /// `blink-text` is `full`. The phases hold whether `blink-text` is
    /// `off`, and this holds the rest of it, so a change between `full`
    /// and `partial` starts the phases again, as any change of `blink` or
    /// `blink-text` does.
    pub(crate) blink_full: bool,
    /// The head's configured palette: its look's, else the top level's.
    pub(crate) palette: Palette,
    /// `allow-font-ops`.
    pub(crate) font_ops: bool,
    /// `allow-window-ops`.
    pub(crate) window_ops: bool,
    /// `allow-display-ops`.
    pub(crate) display_ops: bool,
    /// `text-direction`, which only a build with right-to-left text
    /// reads into the terminal.
    #[cfg(feature = "bidi")]
    pub(crate) text_direction: vtium_term::TextDirection,
    /// `cluster-width`.
    pub(crate) cluster_width: ClusterWidth,
    /// `TERM`, whose table answers XTGETTCAP where vtium has one.
    pub(crate) term: String,
    /// `smooth-scroll`: the state DECSCLM starts in, set for smooth
    /// scroll, which only RIS returns to; DECSTR keeps the state the
    /// program set. A program changes it afterwards.
    ///
    /// References:
    /// - ADR-1310 D8, its note of 2026-12-03: DECSTR keeps DECSCLM, and RIS returns it to the key.
    #[cfg(feature = "smooth-scroll")]
    pub(crate) smooth_scroll: bool,
    /// `sync-timeout`: how long mode 2026 holds an update; 0 offers no
    /// mode 2026.
    pub(crate) sync_timeout: Duration,
    /// The largest picture and the color registers.
    #[cfg(feature = "images")]
    pub(crate) image_limits: vtium_image::Limits,
}

/// When a palette that changed reaches the colors a running program
/// draws in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Recolor {
    /// At once, as at a reload: each color the program set itself stays.
    Now,
    /// At the program's next color reset or the next session, as when a
    /// login changes the head's palette.
    Later,
}

impl Settings {
    /// A terminal of `grid` that takes these settings, reading `clock`. A
    /// build with images gives it the handlers of sixel, the kitty
    /// graphics protocol and iTerm2's inline images, and tells it that no
    /// image helper runs until its session has one.
    pub(crate) fn terminal(&self, grid: (usize, usize), clock: Clock) -> Term {
        let mut terminal = Terminal::new(grid.0, grid.1, self.scrollback.cap);
        self.bound_scrollback(&mut terminal);
        #[cfg(feature = "images")]
        {
            use vtium_term::ImageString;
            terminal.set_image_handler(
                ImageString::Sixel,
                Some(Box::new(vtium_image::Sixel::default())),
            );
            terminal.set_image_handler(
                ImageString::Kitty,
                Some(Box::new(vtium_image::Kitty::default())),
            );
            terminal.set_image_handler(
                ImageString::Iterm2,
                Some(Box::new(vtium_image::Iterm2::default())),
            );
            terminal.set_image_helper(false);
        }
        let sync = Sync::new(self.sync_timeout, terminal.sync_frames());
        let mut term = Term::new(terminal, sync, self.blink, clock);
        self.apply(&mut term);
        term
    }

    /// Gives `term` every setting but the scrollback's, which the terminal
    /// takes when it is made.
    pub(super) fn apply(&self, term: &mut Term) {
        self.start_keys(term);
        let terminal = &mut term.terminal;
        terminal.set_palette(self.palette.clone());
        terminal.set_font_ops(self.font_ops);
        terminal.set_window_ops(self.window_ops);
        terminal.set_display_ops(self.display_ops);
        terminal.set_sync_enabled(!self.sync_timeout.is_zero());
        #[cfg(feature = "images")]
        terminal.set_image_limits(self.image_limits);
        term.sync = Sync::new(self.sync_timeout, term.terminal.sync_frames());
        term.blink = self.blink;
    }

    /// Gives `term` what waits for a console's next session, at the reset
    /// that starts it: the keys a session takes as it starts, and the
    /// most lines and bytes the scrollback holds, so a bound that fell
    /// takes effect on the scrollback the reset emptied.
    pub(super) fn next_session(&self, term: &mut Term) {
        self.start_keys(term);
        self.bound_scrollback(&mut term.terminal);
    }

    /// Gives `terminal` the most lines and bytes its scrollback holds: the
    /// bytes `sb-memory` sets, or else the budget that follows the grid.
    fn bound_scrollback(&self, terminal: &mut Terminal) {
        let Scrollback {
            lines,
            bytes,
            memory_set,
            ..
        } = self.scrollback;
        let screen = terminal.screen_mut();
        screen.set_scrollback_max(lines);
        if memory_set {
            screen.set_scrollback_memory(bytes);
        } else {
            screen.set_scrollback_memory_from_grid(bytes);
        }
    }

    /// Gives `term` the keys a session takes as it starts, which a reload
    /// leaves until the console's next session: `backspace-delete`, the
    /// cursor's blink, DECSCLM's start from `smooth-scroll`,
    /// `text-direction`, `cluster-width` and the table
    /// that XTGETTCAP answers from for `TERM`, which is empty for a `TERM`
    /// vtium has no table for.
    fn start_keys(&self, term: &mut Term) {
        let terminal = &mut term.terminal;
        terminal.set_backspace_sends_delete(self.backspace_delete);
        terminal.set_cursor_blink(self.cursor_blink);
        #[cfg(feature = "bidi")]
        terminal.set_text_direction(self.text_direction);
        terminal.set_cluster_width(self.cluster_width);
        #[cfg(feature = "smooth-scroll")]
        terminal.set_smooth_scroll(self.smooth_scroll);
        terminal.set_termcap(
            crate::termcap::for_term(&self.term)
                .and_then(Result::ok)
                .unwrap_or_default(),
        );
    }

    /// Gives `term`, which took `old` last, what a reload changes at once.
    /// The three switches and the image limits are set again, which
    /// changes nothing where they stay as they were. The blink phases
    /// start again only where `blink` or `blink-text` changed. A new
    /// `sync-timeout` waits while mode 2026 holds an update, until a later
    /// record changes it again. A new palette reaches a terminal whose
    /// program is not `running` at once, and else as `recolor` says. The
    /// scrollback takes the most lines and the most bytes where they rose
    /// above `old`'s; a lower bound waits for the console's next session.
    pub(super) fn change(&self, old: &Settings, term: &mut Term, running: bool, recolor: Recolor) {
        let terminal = &mut term.terminal;
        terminal.set_font_ops(self.font_ops);
        terminal.set_window_ops(self.window_ops);
        terminal.set_display_ops(self.display_ops);
        // vtium-term keeps a program's color registers and modes where the
        // limits stay as they were
        #[cfg(feature = "images")]
        terminal.set_image_limits(self.image_limits);
        if self.palette != old.palette {
            if !running {
                terminal.set_palette(self.palette.clone());
            } else if recolor == Recolor::Now {
                terminal.set_palette(kept(terminal.palette(), &old.palette, &self.palette));
                terminal.set_reset_palette(self.palette.clone());
            } else {
                terminal.set_reset_palette(self.palette.clone());
            }
        }
        let screen = terminal.screen_mut();
        if self.scrollback.lines > old.scrollback.lines {
            screen.set_scrollback_max(self.scrollback.lines);
        }
        if self.scrollback.bytes > old.scrollback.bytes && self.scrollback.memory_set {
            screen.set_scrollback_memory(self.scrollback.bytes);
        }
        if (self.blink, self.blink_full) != (old.blink, old.blink_full) {
            term.blink = self.blink;
        }
        if self.sync_timeout != old.sync_timeout && term.sync.deadline().is_none() {
            term.terminal.set_sync_enabled(!self.sync_timeout.is_zero());
            term.sync = Sync::new(self.sync_timeout, term.terminal.sync_frames());
        }
    }
}

/// The colors a console draws in, `drawn`, once its configured palette
/// moves from `old` to `new`: each color that `drawn` holds as `old` has
/// it takes `new`'s, and each other color, one the program set itself,
/// stays. A program that set a color to the very value the old palette
/// gave it has nothing on screen that tells the two apart, so that color
/// follows the new palette.
fn kept(drawn: &Palette, old: &Palette, new: &Palette) -> Palette {
    let mut out = drawn.clone();
    for i in 0..=u8::MAX {
        if drawn.color(i) == old.color(i) {
            out.set_color(i, new.color(i));
        }
    }
    if drawn.fg() == old.fg() {
        out.set_fg(new.fg());
    }
    if drawn.bg() == old.bg() {
        out.set_bg(new.bg());
    }
    for s in Special::ALL {
        if drawn.special(s) == old.special(s) {
            out.set_special(s, new.special(s));
        }
    }
    out
}
