//! What a session gives its head's displays at each pass of drawing, as a
//! [`Present`], and what the session's own timers do at each turn of the
//! loop ([`Local::tick`]).
//!
//! A present says whether a synchronized update (mode 2026) holds the
//! screen back, so that each display keeps the frame it last drew. It
//! counts the keys sent to the program and the keys its output answered,
//! which a display needs for a key's window and for the time from a key to
//! the frame that shows its echo. It also carries the pointer's shape and
//! the rows of history above the screen that the displays ask for. The
//! screen itself is a [`Snapshot`], taken once for each pass at the first
//! display that draws, and shared by every display of the head. The
//! displays give back what they presented: each key's echo time, when
//! each draw ended, and whether a display still owes the finished frame
//! of a synchronized update.
//!
//! The session's timers are the hold of a synchronized update, the rapid
//! blink of SGR 6, the coalescing of the program's output within a turn,
//! and in a build with images the frames of animated pictures. The
//! compositor keeps the blink timers of the cursor and of SGR 5's text,
//! which only change what a display draws.
//!
//! In a vtium that runs as one process, a present reads the session's
//! terminal in memory. Once each session runs in a process of its own, a
//! frame message carries the same values.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": what crosses between a session and the compositor.
//! - ADR-1400 D4, the note of 2026-12-02 on a frame: a frame is the order to present.
//! - ADR-1401 D2: a key's window, the hold of a synchronized update, and when a display draws.

use std::process::ExitStatus;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use vtium_platform::pty::Pty;
use vtium_term::{Age, Frame, PointerShape, Rgb};

use super::{Clock, EchoFigures, Local, Snapshot, Term};
use crate::blink::Timer;
use crate::sync::{Action, Draw, Wait};

/// What a session gives its head's displays for one pass of drawing. It
/// borrows the session's terminal for the pass, so nothing parses the
/// program's output while the displays draw.
pub struct Present<'a> {
    term: &'a mut Term,
    /// The screen the displays of this pass draw, with the terminal's
    /// checkpoint after it, once the first display took it.
    frame: Option<(Arc<Snapshot>, Age)>,
}

/// Shows `clock` the placements a frame holds, `screen` on the screen and
/// `above` above it, and puts each animated picture among them on the
/// frame the clock chose. The clock plays the images it was shown last and
/// stops playing each one the list leaves out, so it is shown both lists
/// as one: a frame that holds no rows above the screen has an empty
/// `above`, which alone would stop every animation.
///
/// References:
/// - ADR-1102 D3: the clock plays the images the last snapshot listed.
#[cfg(feature = "images")]
pub(crate) fn show_animated(
    clock: &mut crate::animation::AnimationClock,
    screen: &mut Vec<vtium_image::FramePlacement>,
    above: &mut Vec<vtium_image::FramePlacement>,
    frames: &impl crate::animation::Frames,
) {
    let on_screen = screen.len();
    screen.append(above);
    clock.show(screen, frames);
    *above = screen.split_off(on_screen);
}

impl Present<'_> {
    /// Whether a synchronized update holds the screen back, so each
    /// display keeps the frame it last drew.
    pub fn held(&self) -> bool {
        let term = &self.term;
        term.sync.holding(&term.terminal)
    }

    /// Whether a synchronized update ended or its time ran out since the
    /// last pass, which asks every display to present. Reading it ends it.
    pub fn take_frame_end(&mut self) -> bool {
        std::mem::take(&mut self.term.present)
    }

    /// The keys sent to the program since the start. A display keeps the
    /// count from its last completed flip, and while the two differ, a
    /// key's window is open on it.
    pub fn keys(&self) -> u64 {
        self.term.keys()
    }

    /// The pointer's shape, which a program sets with OSC 22.
    pub fn pointer(&self) -> PointerShape {
        self.term.terminal.pointer_shape()
    }

    /// The screen's columns and rows.
    #[cfg(feature = "scroll-pan")]
    pub fn grid(&self) -> (usize, usize) {
        let screen = self.term.terminal.screen();
        (screen.cols(), screen.rows())
    }

    /// Notes the count of rows above the screen that a display asks its
    /// frames to hold, which the display keeps up to date in `ask`. The
    /// frame holds the most that any display still asks for.
    #[cfg(feature = "scroll-pan")]
    pub fn ask_rows_above(&mut self, ask: &Rc<std::cell::Cell<usize>>) {
        self.term.ask_rows_above(ask);
    }

    /// When a display whose `wait` this is draws the output of this turn:
    /// `None` when the output changed nothing on the screen. `holding` is
    /// [`Present::held`], `after_key` says whether a key's window is open
    /// on the display, and `refresh` is the display's refresh interval.
    pub fn draw_after_output(
        &self,
        holding: bool,
        wait: &mut Wait,
        after_key: bool,
        now: Instant,
        refresh: Option<Duration>,
    ) -> Option<Draw> {
        let term = &self.term;
        term.changed.then(|| {
            term.coalesce
                .decide(holding, wait, term.unparsed, after_key, now, refresh)
        })
    }

    /// The screen this pass draws, with the terminal's checkpoint after
    /// it: taken at the first call, with the rows above the screen that
    /// the displays ask for, each animated picture on the frame its clock
    /// chose, and shared by every later call of the pass.
    pub fn frame(&mut self) -> (Arc<Snapshot>, Age) {
        let term = &mut self.term;
        let (snapshot, upto) = self.frame.get_or_insert_with(|| {
            #[cfg(feature = "scroll-pan")]
            #[cfg_attr(not(feature = "images"), expect(unused_mut, reason = "no pictures"))]
            let mut taken = {
                let above = term.rows_above();
                let reach = vtium_term::Reach {
                    above,
                    ..vtium_term::Reach::default()
                };
                term.terminal.screen_mut().set_reach(reach);
                Snapshot::take_reaching(&term.terminal, above)
            };
            #[cfg(not(feature = "scroll-pan"))]
            #[cfg_attr(not(feature = "images"), expect(unused_mut, reason = "no pictures"))]
            let mut taken = Snapshot::take(&term.terminal);
            // Each animated picture shows the frame the clock chose.
            #[cfg(feature = "images")]
            {
                #[cfg(feature = "scroll-pan")]
                let above = &mut taken.above.placements;
                #[cfg(not(feature = "scroll-pan"))]
                let above = &mut Vec::new();
                show_animated(
                    &mut term.animation,
                    &mut taken.placements,
                    above,
                    term.terminal.screen().images(),
                );
            }
            (Arc::new(taken), term.terminal.screen_mut().checkpoint())
        });
        (Arc::clone(snapshot), *upto)
    }

    /// The keys the program's output has answered: a frame taken now
    /// carries the echo of each.
    pub fn answered(&self) -> u64 {
        self.term.answered
    }

    /// When the oldest key was sent after key number `seen` that the
    /// output has answered, while the session still keeps its time.
    pub fn first_key_after(&self, seen: u64) -> Option<Instant> {
        self.term.first_key_after(seen)
    }

    /// The clock the session reads.
    pub fn clock(&self) -> Clock {
        Rc::clone(&self.term.clock)
    }

    /// A display presented a frame that carries the echo of a key sent
    /// at `key`, now as `clock` reads it: the session counts the time in
    /// between among its key-to-present times.
    pub fn echoed(&mut self, key: Option<Instant>, clock: &dyn Fn() -> Instant) {
        super::echoed(self.term, key, clock);
    }

    /// A display whose `wait` this is drew from `start` to `end`, and
    /// `presented` says whether it queued a frame. It ends the display's
    /// wait, and the session's coalescing counts the draw as busy time.
    pub fn drawn(&mut self, wait: &mut Wait, start: Instant, end: Instant, presented: bool) {
        self.term.coalesce.drawn(wait, start, end, presented);
    }

    /// The pass ended, and `owed` says whether a display of the head still
    /// owes the finished frame of a synchronized update. Once none does,
    /// the session takes its program's output again.
    pub fn finish(self, owed: bool) {
        self.term.drawn(owed);
    }
}

/// What a session's timers did at a turn of the loop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tick {
    /// The displays draw again, because the rapid blink's phase changed.
    pub draw: bool,
    /// A synchronized update ran out of time before its end. Its frame
    /// presents at the next pass ([`Present::take_frame_end`]).
    pub expired: bool,
}

/// The phases a display draws the session's screen in: the cursor's and
/// the blinking text's, and the background color of the margin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Phases {
    /// The cursor is drawn: it does not blink, or its blink is shown.
    pub cursor_on: bool,
    /// The text SGR 5 marks is in its hidden phase.
    pub blink_hidden: bool,
    /// The text SGR 6 marks is in its hidden phase.
    pub rapid_hidden: bool,
    /// The background a blank cell takes now, which the margin around the
    /// grid takes too: the palette's, or its foreground under DECSCNM.
    pub background: Rgb,
}

impl Term {
    /// What the terminal gives the displays for one pass of drawing.
    pub(crate) fn present(&mut self) -> Present<'_> {
        Present {
            term: self,
            frame: None,
        }
    }
}

/// The frame, the timers, and the life of the program the session runs.
impl Local {
    /// What the session gives its head's displays for one pass of drawing.
    pub fn present(&mut self) -> Present<'_> {
        self.term.present()
    }

    /// The keys sent to the program since the start ([`Present::keys`]).
    pub fn keys(&self) -> u64 {
        self.term.keys()
    }

    /// Whether the program's output changed the screen this turn.
    pub fn changed(&self) -> bool {
        self.term.changed
    }

    /// The session's timers at `now`, while its terminal is `awake`:
    /// SGR 6's rapid blink, which runs while a shown cell carries it and
    /// is looked for again where the screen changed or `redraw` says the
    /// displays draw anyway, and the time limit of a synchronized update.
    pub fn tick(&mut self, now: Instant, awake: bool, redraw: bool) -> Tick {
        let term = &mut self.term;
        if term.changed || redraw {
            term.blink
                .rapid_seen(crate::blink::rapid_on_screen(&term.terminal));
        }
        let mut tick = Tick {
            draw: term.blink.rapid_turn(now, awake),
            expired: false,
        };
        if term.sync.deadline().is_some_and(|d| d <= now) {
            let action = term.sync.timer(&mut term.terminal, now, term.unparsed);
            term.act(action);
            tick.expired = action == Action::Expired;
        }
        tick
    }

    /// The animated pictures' clock at `now`: it plays while the console
    /// is `shown` on a lit display, and otherwise only answers its
    /// program's commands. Returns whether a frame changed on screen.
    ///
    /// References:
    /// - ADR-1102 D3: when the clock plays.
    #[cfg(feature = "images")]
    pub fn animate(&mut self, now: Instant, shown: bool) -> bool {
        let term = &mut self.term;
        term.animation
            .turn(term.terminal.screen().images(), now, shown)
    }

    /// The earliest of the session's timers: the rapid blink, the time
    /// limit of a synchronized update and, in a build with images, the
    /// next frame of an animated picture.
    pub fn due(&self) -> Option<Instant> {
        let term = &self.term;
        #[cfg(feature = "images")]
        let animation = term.animation.due(term.terminal.screen().images());
        #[cfg(not(feature = "images"))]
        let animation = None;
        [term.blink.rapid_due(), term.sync.deadline(), animation]
            .into_iter()
            .flatten()
            .min()
    }

    /// The turn ended. The next turn's output starts another count for the
    /// coalescing. A console that no display `drawn` this turn, hidden or
    /// on a VT that is not shown, owes no finished frame, so it takes its
    /// program's output again at once.
    pub fn turn_end(&mut self, drawn: bool) {
        self.term.coalesce.turn_end();
        self.term.changed = false;
        if !drawn {
            self.term.unshown = false;
        }
    }

    /// Whether the pty holds output that the terminal takes now, so the
    /// loop feeds it at once.
    pub fn feed_owed(&self) -> bool {
        self.term.takes_input() && self.pty.as_ref().is_some_and(Pty::feed_owed)
    }

    /// The blink timer `timer` of the compositor fired while the terminal
    /// is `awake`. Returns whether every display redraws.
    pub fn blink_fired(&mut self, timer: Timer, awake: bool) -> bool {
        self.term.blink.fired(timer, awake)
    }

    /// Whether the cursor's blink runs while the terminal is `awake`, and
    /// the length of each of its phases. A cursor that stops blinking
    /// shows.
    pub fn cursor_blink(&mut self, awake: bool) -> (bool, Duration) {
        let term = &mut self.term;
        let every = crate::blink::cursor_period(&term.terminal);
        let blinks = term.terminal.cursor_blinks();
        (term.blink.cursor_runs(blinks, awake), every)
    }

    /// The rapid blink stops, its phase shown, as when the terminals stop
    /// drawing.
    pub fn stop_rapid(&mut self) {
        self.term.blink.rapid_stop();
    }

    /// The phases the displays draw the screen in now.
    pub fn phases(&self) -> Phases {
        let term = &self.term;
        Phases {
            cursor_on: !term.terminal.cursor_blinks() || term.blink.cursor_shown(),
            blink_hidden: !term.blink.text_shown(),
            rapid_hidden: !term.blink.rapid_shown(),
            background: term.terminal.blank_background(),
        }
    }

    /// The key-to-present figures since the log's last line, which the
    /// head's frame times line takes.
    pub fn echo_figures(&mut self) -> &mut EchoFigures {
        self.term.echo_figures()
    }

    /// Whether the session holds a setBackground or setForeground that the
    /// seat has not taken yet.
    pub fn display_requested(&self) -> bool {
        self.term.terminal.display_requested()
    }

    /// The frame of the screen that the displays show, scrolled back or
    /// not, which the head reads to ask the font helper for the glyphs its
    /// displays draw. In a build with `scroll-pan` the frame holds the rows
    /// of history above the screen that the displays asked their last
    /// frames to hold: the rows the spare lines above the grid and the
    /// overscan draw. A display asks for them as it takes its frame, so the
    /// glyphs of a row that output moves above the screen are asked for in
    /// the turn before the frame that draws it.
    ///
    /// References:
    /// - ADR-1310 D2 and D10: the rows above the screen that a display asks for.
    pub fn frame_shown(&self) -> Frame<'_> {
        let term = &self.term;
        let palette = term.terminal.palette();
        let screen = term.terminal.screen();
        #[cfg(feature = "scroll-pan")]
        return screen.frame_reaching(
            palette,
            Age::NEVER,
            vtium_term::Reach {
                above: term.rows_above(),
                ..vtium_term::Reach::default()
            },
        );
        #[cfg(not(feature = "scroll-pan"))]
        return screen.frame(palette, Age::NEVER);
    }

    /// The colors the terminal draws in now: the palette the session was
    /// configured with, with each color a program set since.
    pub fn palette(&self) -> &vtium_term::Palette {
        self.term.terminal.palette()
    }

    /// How wide the terminal makes a cluster: the cells the font helper
    /// places it in.
    pub fn cluster_width(&self) -> vtium_term::ClusterWidth {
        self.term.terminal.screen().cluster_width()
    }

    /// Parses `bytes` as the host's own output, before any program runs,
    /// as the notice screen hides its cursor.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.term.terminal.input(bytes);
    }

    /// The pty and the terminal its output feeds, while a program runs,
    /// for the loop's watch on the pty.
    pub(crate) fn watched(&mut self) -> Option<(&mut Pty, &mut Term)> {
        let term = &mut self.term;
        self.pty.as_mut().map(|pty| (pty, term))
    }

    /// The program on the pty ended with `status`: the pty's last output
    /// goes to the terminal, and the exit waits for [`Local::take_exit`].
    pub fn pty_ended(&mut self, status: ExitStatus) {
        if let Some(pty) = &mut self.pty {
            pty.ended(status, &mut self.term);
        }
    }

    /// How the program ended, once its last output was read.
    pub fn take_exit(&mut self) -> Option<ExitStatus> {
        self.term.exited.take()
    }

    /// The session's program ended, and `restart` says whether another
    /// starts on the console. A text area request whose search waits for
    /// the font helper, an OSC 50 request and an XTWINOPS 8 request the
    /// console still holds go with the session that made them, so none
    /// holds the next session's output or changes its font or grid. A
    /// session that starts again begins from a hard reset (RIS), with
    /// nothing of the last session's output left, and takes the keys that
    /// wait for a console's next session from the last settings record,
    /// so a reload's values reach it.
    ///
    /// References:
    /// - ADR-1201 D11: a request a hidden console holds ends with its session.
    /// - ADR-1406 D3, its edit of 2026-12-02: the keys that wait reach the console's next session at the reset that starts it.
    pub fn end_session(&mut self, restart: bool) {
        let term = &mut self.term;
        term.sizing = None;
        term.terminal.take_font_request();
        term.terminal.take_grid_request();
        if restart {
            term.terminal.input(b"\x1bc");
            term.terminal.take_replies();
            term.unparsed = false;
            if let Some(settings) = &self.settings {
                settings.next_session(term);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Instant;

    use vtium_term::Terminal;

    use crate::blink::Blink;
    use crate::sync::Sync;
    use crate::term::{Local, Term};

    /// A session on a terminal of 4 columns and 2 rows whose clock reads
    /// `now`, and whose synchronized updates wait at most 100 ms.
    fn session(now: &Rc<Cell<Instant>>) -> Local {
        let mut terminal = Terminal::new(4, 2, 0);
        terminal.set_sync_enabled(true);
        let sync = Sync::new(
            std::time::Duration::from_millis(100),
            terminal.sync_frames(),
        );
        let now = Rc::clone(now);
        let term = Term::new(
            terminal,
            sync,
            Blink::new(false),
            Rc::new(move || now.get()),
        );
        Local::new(term)
    }

    /// The session's terminal parses `bytes` whole, as its pty reads them.
    fn feed(session: &mut Local, bytes: &[u8]) {
        assert_eq!(session.term.parse(bytes, &mut |_| {}), bytes.len());
    }

    // A synchronized update that runs out of time ends at the session's
    // tick: the screen it held shows, and every display presents at the
    // next pass.
    //
    // References:
    // - ADR-1401 D2: the hold of a synchronized update and its time limit.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        clippy::panic,
        reason = "a test's clock starts at the host's, and a test fails by panicking"
    )]
    fn a_synchronized_update_that_runs_out_of_time_presents_at_the_next_pass() {
        let start = Instant::now();
        let now = Rc::new(Cell::new(start));
        let mut session = session(&now);
        feed(&mut session, b"\x1b[?2026hab");
        assert!(session.present().held(), "the update holds the screen");
        let early = session.tick(start, true, false);
        assert!(!early.expired, "the update has time left");
        assert!(session.present().held());
        let Some(due) = session.due() else {
            panic!("the update's time limit is due");
        };
        now.set(due);
        assert!(
            session.tick(due, true, false).expired,
            "the update ran out of time"
        );
        let mut present = session.present();
        assert!(!present.held(), "the screen shows again");
        assert!(present.take_frame_end(), "every display presents");
    }

    // The output after a synchronized update's end waits until no display
    // of the head owes the finished frame, and the pass that drew tells
    // the session so.
    //
    // References:
    // - ADR-1401 D2, the note of 2026-11-17: the parser stops at a frame's end.
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn the_output_after_an_update_waits_until_no_display_owes_its_frame() {
        let now = Rc::new(Cell::new(Instant::now()));
        let mut session = session(&now);
        feed(&mut session, b"\x1b[?2026hab\x1b[?2026l");
        assert!(!session.term.takes_input(), "the finished frame waits");
        let mut present = session.present();
        assert!(present.take_frame_end(), "the update's end presents");
        present.finish(true);
        assert!(
            !session.term.takes_input(),
            "a display still owes the frame"
        );
        session.present().finish(false);
        assert!(session.term.takes_input(), "every display took the frame");
    }

    // An animation plays in a frame that holds no rows above the screen,
    // as where no display asks for any: the clock is shown the picture the
    // screen places, and an empty list of the placements above the screen
    // does not stop it, so its next frame is due at the root frame's gap.
    //
    // References:
    // - ADR-1102 D3: the clock plays the images the last snapshot listed, and the loop wakes for its next frame.
    #[cfg(all(feature = "images", feature = "scroll-pan"))]
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "a test's clock starts at the host's"
    )]
    fn an_animation_plays_in_a_frame_that_holds_no_rows_above_the_screen() {
        let start = Instant::now();
        let now = Rc::new(Cell::new(start));
        let mut session = session(&now);
        let terminal = &mut session.term.terminal;
        terminal.set_image_handler(
            vtium_term::ImageString::Kitty,
            Some(Box::new(vtium_image::Kitty::default())),
        );
        terminal.screen_mut().set_image_limit(1 << 20);
        terminal.set_image_switches(vtium_image::Switches {
            sixel: false,
            kitty: true,
            iterm2: false,
        });
        // a red pixel, then a blue frame, 50 ms each, played for ever
        feed(
            &mut session,
            concat!(
                "\x1b_Ga=T,i=1,q=2,f=24,s=1,v=1;/wAA\x1b\\",
                "\x1b_Ga=f,i=1,q=2,f=24,s=1,v=1,z=50;AAD/\x1b\\",
                "\x1b_Ga=a,i=1,q=2,r=1,z=50\x1b\\",
                "\x1b_Ga=a,i=1,q=2,s=3,v=1\x1b\\",
            )
            .as_bytes(),
        );
        session.animate(start, true);
        let (snapshot, _) = session.present().frame();
        assert_eq!(
            snapshot.placements.len(),
            1,
            "the screen places the picture"
        );
        assert_eq!(snapshot.above.placements.len(), 0, "no rows above");
        assert_eq!(
            session.due(),
            Some(start + std::time::Duration::from_millis(50)),
            "the clock plays the picture"
        );
    }
}
