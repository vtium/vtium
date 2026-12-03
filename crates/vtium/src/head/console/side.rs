//! A console's session as the head reaches it in a vtium built with
//! `session-processes`: the session's terminal in this process, until
//! the console's session process takes it over, and then the
//! compositor's side of that process.
//!
//! [`Session`] answers the head with the methods of [`Local`], so the
//! head calls the same methods whichever side runs the terminal. While
//! no session process runs, each call goes to the local terminal, as in
//! a vtium built without `session-processes`. Once the console's session
//! process starts, the head attaches its [`Remote`], and each input,
//! request, answer and setting goes to the session process instead. The
//! displays then draw the screen the remote's mirror holds.
//!
//! The local value's terminal takes the settings, so it measures clusters
//! as the session's does, but no output: the session process reads the
//! pty, and the drawer never writes to it. Under the broker, the drawer
//! holds no pty of a console in a session process. It holds instead the
//! process that started the session, the broker, which hangs the session
//! up when the console lets it go, as a pty's drop does, and which marks
//! that the session runs. What the compositor keeps of the console beside
//! the remote's mirror is its own: the blink phases of the cursor and the
//! text, the coalescing of frames, the count of keys and their times for
//! the key-to-present figure, the rows above the screen that the displays
//! ask for, and how the program ended. The compositor reaches no part of
//! the local terminal for them, so the two sides stay as apart as they
//! are once the drawer holds no pty.
//!
//! The session process answers some inputs only in a later frame, so the
//! head reads those answers then:
//!
//! - A key is taken when the compositor sends it, as a press or a repeat,
//!   so `pointer-hide-while-typing` hides the pointer at once. The
//!   session process still drops a repeat while its program turned
//!   auto-repeat off.
//! - The cursor's blink starts again at each key from the compositor's
//!   own phases, which follow whether the newest frame's cursor blinks.
//!   The interval a program sets with `CSI 16 ; n ]` does not cross, so
//!   the cursor blinks at the `blink` key's interval.
//! - A copy is asked for and answered later: the head puts the text in
//!   the seat's selection once it comes, and an empty answer copies
//!   nothing. The right button's copy of a command's output is taken at
//!   once, and its empty answer leaves the selection buffer as it was.
//! - Link hints start at once, and the next frame's labels say whether
//!   any link had one: with none, the head ends the hints and says so.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": the two sides, and what crosses between them.
//! - ADR-1400 D4, the later note of 2026-12-02 on the routing: what the compositor keeps, and the answers it gives itself.

use std::collections::VecDeque;
use std::os::fd::BorrowedFd;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use std::process::ExitStatus;

use vtium_platform::pty::{Pty, Remote as Starter};
use vtium_term::{Age, Attrs, Frame, GridRequest, KeyEvent, LinkHint, MouseTracking, PointerShape};

use crate::blink::{Arm, Blink, TEXT_PERIOD, Timer};
use crate::head::remote::{Read, Remote};
use crate::sync::{Coalesce, Draw, Wait};
use crate::term::requests::{self, Kind, Request};
use crate::term::{
    Answer, Clock, Copy, EchoFigures, Hints, Input, Local, Phases, Present, Recolor, Select,
    Settings, Snapshot, Term, Tick,
};

/// How many keys' send times the compositor keeps for the key-to-present
/// figure, as a session's terminal keeps them.
const KEYS_KEPT: usize = 8;

/// A console's session: its terminal in this process, or the
/// compositor's side of its session process.
pub struct Session {
    local: Local,
    remote: Option<Remote>,
    /// What the compositor keeps of the console while a session process
    /// runs its terminal.
    own: Option<Own>,
    /// Counts the sockets the console's session process came on, so the
    /// loop's watch of an older one ends.
    generation: u64,
    /// What the head gave the session that sets its state, which a
    /// session process that starts later is sent.
    kept: Kept,
    /// The copies asked of the session process, each with what the head
    /// does with its answer.
    copies: VecDeque<(u32, Copying)>,
    /// The answers that came, for the head to take.
    copied: Vec<(Copying, String)>,
    /// The newest screen the mirror holds, taken once each read that
    /// brought a frame.
    shown: Option<(Arc<Snapshot>, Age)>,
    /// Link hints started, and no frame has shown their labels yet.
    hints_asked: bool,
    /// A frame after the start of link hints labelled no link.
    no_links: bool,
    /// The process that started the session, while it runs in its
    /// session process and this process holds no pty.
    elsewhere: Option<Elsewhere>,
}

/// The process that started a session whose pty this process does not
/// hold: dropping it hangs the session up, as a passed pty's drop does,
/// unless it was let go.
///
/// References:
/// - ADR-1400 D4, "One process for each session": the session process
///   holds the pty master, and the compositor none.
struct Elsewhere(Option<Box<dyn Starter>>);

impl Drop for Elsewhere {
    fn drop(&mut self) {
        if let Some(starter) = self.0.take() {
            starter.hang_up();
        }
    }
}

/// What the head gave the session last that sets its state.
#[derive(Default)]
struct Kept {
    settings: Option<Settings>,
    font_name: Option<String>,
    trial: Option<(String, Option<u32>)>,
    size: Option<((u32, u32), (u32, u32))>,
    grid: Option<(usize, usize)>,
    focus: Option<bool>,
    shown: Option<bool>,
}

/// What the compositor keeps of a console whose terminal a session
/// process runs, which the local terminal keeps of one in this process.
struct Own {
    blink: Blink,
    pacing: Coalesce,
    clock: Clock,
    /// The keys sent, and when the newest of them were.
    keys: u64,
    sent: VecDeque<(u64, Instant)>,
    /// The keys the newest frame answers.
    answered: u64,
    figures: EchoFigures,
    /// What each view asks of the rows above the screen.
    #[cfg(feature = "scroll-pan")]
    rows_asked: Vec<std::rc::Weak<std::cell::Cell<usize>>>,
    /// A frame came this turn.
    changed: bool,
    /// How the program ended, once the root process reported it.
    exit: Option<ExitStatus>,
}

impl Own {
    fn new(blink: Blink, clock: Clock) -> Own {
        Own {
            blink,
            pacing: Coalesce::default(),
            clock,
            keys: 0,
            sent: VecDeque::new(),
            answered: 0,
            figures: EchoFigures::default(),
            #[cfg(feature = "scroll-pan")]
            rows_asked: Vec::new(),
            changed: false,
            exit: None,
        }
    }

    /// A key went to the session process, now.
    fn key_sent(&mut self) {
        self.keys = self.keys.wrapping_add(1);
        if self.sent.len() >= KEYS_KEPT {
            self.sent.pop_front();
        }
        self.sent.push_back((self.keys, (self.clock)()));
    }

    /// When the oldest key kept was sent that came after key number
    /// `seen` and that the newest frame answers.
    fn first_key_after(&self, seen: u64) -> Option<Instant> {
        let answered = self.answered.wrapping_sub(seen);
        self.sent
            .iter()
            .find(|(n, _)| (1..=answered).contains(&n.wrapping_sub(seen)))
            .map(|(_, at)| *at)
    }

    /// The most rows above the screen that a view still asks for.
    #[cfg(feature = "scroll-pan")]
    fn rows_above(&mut self, ask: &Rc<std::cell::Cell<usize>>) -> usize {
        self.rows_asked.retain(|w| w.strong_count() > 0);
        if !self
            .rows_asked
            .iter()
            .any(|w| std::ptr::eq(w.as_ptr(), Rc::as_ptr(ask)))
        {
            self.rows_asked.push(Rc::downgrade(ask));
        }
        self.rows_asked
            .iter()
            .filter_map(std::rc::Weak::upgrade)
            .map(|a| a.get())
            .max()
            .unwrap_or(0)
    }
}

/// What the head does with the answer to a copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copying {
    /// The selection, which goes to the seat's selection buffer.
    Selection,
    /// A link's address, which goes to the selection buffer and clears
    /// the selection. `picked` says that a link hint picked it, which
    /// the overlay row then names.
    Link { picked: bool },
}

impl std::ops::Deref for Session {
    type Target = Local;

    fn deref(&self) -> &Local {
        &self.local
    }
}

impl std::ops::DerefMut for Session {
    fn deref_mut(&mut self) -> &mut Local {
        &mut self.local
    }
}

impl Session {
    /// A session whose terminal runs in this process.
    pub(crate) fn new(local: Local) -> Session {
        Session {
            local,
            remote: None,
            own: None,
            generation: 0,
            kept: Kept::default(),
            copies: VecDeque::new(),
            copied: Vec::new(),
            shown: None,
            hints_asked: false,
            no_links: false,
            elsewhere: None,
        }
    }

    /// The session runs in its session process, which holds its pty
    /// alone, and `starter` started it: dropping the console, or closing
    /// its session with [`Session::set_pty`], hangs it up through
    /// `starter`.
    pub(crate) fn runs_elsewhere(&mut self, starter: Box<dyn Starter>) {
        self.elsewhere = Some(Elsewhere(Some(starter)));
    }

    /// Whether the session runs: this process holds its pty, or the
    /// session runs in its session process.
    pub(crate) fn runs(&self) -> bool {
        self.elsewhere.is_some() || self.local.pty().is_some()
    }

    /// Gives the session the pty its program runs on, or with `None`
    /// ends the session: the pty closes, and a session in its session
    /// process is hung up through the process that started it.
    pub(crate) fn set_pty(&mut self, pty: Option<Pty>) {
        if pty.is_none() {
            self.elsewhere = None;
        }
        self.local.set_pty(pty);
    }

    /// Lets go of a session in its session process without hanging it
    /// up, as vtium exits and its broker keeps the session for the next
    /// vtium. Returns whether the session ran there.
    pub(crate) fn let_go_elsewhere(&mut self) -> bool {
        self.elsewhere
            .take()
            .is_some_and(|mut e| e.0.take().is_some())
    }

    /// The compositor's side of the console's session process, once it
    /// runs.
    pub fn remote(&self) -> Option<&Remote> {
        self.remote.as_ref()
    }

    /// The compositor's side of the console's session process, to change.
    pub fn remote_mut(&mut self) -> Option<&mut Remote> {
        self.remote.as_mut()
    }

    /// Hands the session over to its session process, whose compositor's
    /// side is `remote`. The process is sent what the head gave the
    /// session that sets its state, the settings first, since a session
    /// process takes no other input before them. The pty stays with the
    /// console for the session's end, and the loop reads it no more.
    pub fn attach(&mut self, remote: Remote) {
        let blink = self
            .kept
            .settings
            .as_ref()
            .map_or_else(|| Blink::new(false), |s| s.blink);
        let clock = self.local.present().clock();
        self.own = Some(Own::new(blink, clock));
        self.remote = Some(remote);
        self.generation = self.generation.wrapping_add(1);
        self.copies.clear();
        self.shown = None;
        self.send_kept();
    }

    /// The console's session process started again on a new socket,
    /// which `restart` gives its remote.
    pub fn restarted(&mut self, restart: impl FnOnce(&mut Remote)) {
        if let Some(remote) = &mut self.remote {
            restart(remote);
            self.generation = self.generation.wrapping_add(1);
            self.copies.clear();
            self.shown = None;
        }
    }

    /// Which socket the console's session process runs on now: the
    /// loop's watch of an older one ends.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The socket of the console's session process, for the loop to
    /// watch.
    pub fn remote_socket(&self) -> Option<BorrowedFd<'_>> {
        self.remote.as_ref().map(Remote::socket)
    }

    /// Sends the session process what [`Kept`] holds, in the order a
    /// session's start gives it.
    fn send_kept(&mut self) {
        let Some(remote) = &mut self.remote else {
            return;
        };
        let kept = &self.kept;
        if let Some(settings) = &kept.settings {
            remote.take_settings(settings, Recolor::Now);
        }
        if let Some(name) = &kept.font_name {
            remote.answer(requests::Answer::FontName(name));
        }
        if let Some((name, points)) = &kept.trial {
            remote.answer(requests::Answer::Trial {
                name,
                points: *points,
            });
        }
        if let Some((cell, display)) = kept.size {
            remote.input(Input::Size { cell, display });
        }
        let (cols, rows) = kept.grid.unwrap_or_else(|| {
            let frame = self.local.frame_shown();
            (frame.cols(), frame.rows())
        });
        remote.input(Input::Resize { cols, rows });
        if let Some(focus) = kept.focus {
            remote.input(Input::Focus(focus));
        }
        if let Some(shown) = kept.shown {
            remote.input(Input::Shown(shown));
        }
    }

    /// Reads what the console's session process sent, if it runs in one.
    /// A frame marks the screen changed for the turn and gives the keys
    /// it answers; the answers to copies wait for [`Session::take_copied`],
    /// and the notices for [`Session::take_notices`].
    pub fn read_remote(&mut self) -> Option<Read> {
        let remote = self.remote.as_mut()?;
        let read = remote.read();
        if read.frames > 0
            && let Some(own) = &mut self.own
        {
            own.changed = true;
            own.answered = remote.answered();
            self.shown = Some(remote.mirror().snapshot());
            if std::mem::take(&mut self.hints_asked) {
                self.no_links = remote.screen().link_hints().is_empty();
            }
        }
        while let Some(copied) = remote.take_copied() {
            let at = self.copies.iter().position(|(id, _)| *id == copied.id);
            if let Some((_, copying)) = at.and_then(|at| self.copies.remove(at))
                && !copied.text.is_empty()
            {
                self.copied.push((copying, copied.text));
            }
        }
        Some(read)
    }

    /// The notices the session process's refusals raised, each once.
    pub fn take_notices(&mut self) -> Vec<&'static str> {
        self.remote
            .as_mut()
            .map(Remote::take_notices)
            .unwrap_or_default()
    }

    /// The answers to copies that came, each with what the head does
    /// with it.
    pub fn take_copied(&mut self) -> Vec<(Copying, String)> {
        std::mem::take(&mut self.copied)
    }

    /// Whether link hints that started found no link to label, which the
    /// head then ends.
    pub fn take_no_links(&mut self) -> bool {
        std::mem::take(&mut self.no_links)
    }

    /// The cursor of the newest frame blinks.
    fn remote_cursor_blinks(&self) -> bool {
        self.shown.as_ref().is_some_and(|(s, _)| s.cursor.blink)
    }
}

/// The calls whose meaning differs once a session process runs the
/// terminal. Each goes to the local terminal while none does.
impl Session {
    /// Takes `input`, as [`Local::input`] does. See the module's comment
    /// for the answer a session process's input gives.
    pub fn input(&mut self, input: Input<'_>) -> Answer {
        match input {
            Input::Size { cell, display } => self.kept.size = Some((cell, display)),
            Input::Resize { cols, rows } => self.kept.grid = Some((cols, rows)),
            Input::Focus(focus) => self.kept.focus = Some(focus),
            Input::Shown(shown) => self.kept.shown = Some(shown),
            _ => {}
        }
        let blinks = self.remote_cursor_blinks();
        let (Some(remote), Some(own)) = (&mut self.remote, &mut self.own) else {
            return self.local.input(input);
        };
        let mut answer = Answer::default();
        match &input {
            Input::Key(key) if key.event != KeyEvent::Release => {
                answer.took = true;
                own.key_sent();
                answer.blink = own.blink.key(TEXT_PERIOD, blinks);
            }
            Input::Select(Select::Output(..)) => answer.took = true,
            Input::Hints(Hints::Start) => {
                answer.took = true;
                self.hints_asked = true;
            }
            _ => {}
        }
        remote.input(input);
        answer
    }

    /// Copies `what`. From the local terminal the text comes at once.
    /// From a session process it comes later, and the head reads it with
    /// [`Session::take_copied`]. A link hint picks a link by its number,
    /// and Ctrl and the left button by the cell under the pointer.
    pub fn copy(&mut self, what: Copy) -> Option<String> {
        let Some(remote) = &mut self.remote else {
            return self.local.copy(what);
        };
        let copying = match what {
            Copy::Selection => Copying::Selection,
            Copy::Link(_) => Copying::Link { picked: true },
            Copy::LinkAt(..) => Copying::Link { picked: false },
        };
        if let Some(id) = remote.copy(what) {
            self.copies.push_back((id, copying));
        }
        None
    }

    /// Takes the session's request of `kind`, as [`Local::request`] does.
    pub fn request(&mut self, kind: Kind, shown: bool) -> Option<Request> {
        match &mut self.remote {
            Some(remote) => remote.request(kind, shown),
            None => self.local.request(kind, shown),
        }
    }

    /// Takes the compositor's `answer`, as [`Local::answer`] does.
    pub fn answer(&mut self, answer: requests::Answer<'_>) {
        match answer {
            requests::Answer::FontName(name) => self.kept.font_name = Some(name.to_owned()),
            requests::Answer::Trial { name, points } => {
                self.kept.trial = Some((name.to_owned(), points));
            }
            requests::Answer::NoTrial => self.kept.trial = None,
            _ => {}
        }
        match &mut self.remote {
            Some(remote) => remote.answer(answer),
            None => self.local.answer(answer),
        }
    }

    /// Whether the session holds its replies.
    pub fn replies_held(&self) -> bool {
        match &self.remote {
            Some(remote) => remote.replies_held(),
            None => self.local.replies_held(),
        }
    }

    /// The text area whose search waits.
    pub fn grid_waits(&self) -> Option<GridRequest> {
        match &self.remote {
            Some(remote) => remote.grid_waits(),
            None => self.local.grid_waits(),
        }
    }

    /// Takes `settings`, as [`Local`]'s does. The local terminal takes
    /// them too, so it measures clusters as the session process does.
    pub(crate) fn take_settings(&mut self, settings: Settings, recolor: Recolor) {
        if let Some(remote) = &mut self.remote {
            remote.take_settings(&settings, recolor);
        }
        if let Some(own) = &mut self.own {
            own.blink = settings.blink;
        }
        self.kept.settings = Some(settings.clone());
        self.local.take_settings(settings, recolor);
    }

    /// What the session gives its head's displays for one pass of
    /// drawing.
    pub fn present(&mut self) -> Pass<'_> {
        match (&mut self.remote, &mut self.own) {
            (Some(remote), Some(own)) => Pass::Remote(RemotePass {
                own,
                remote,
                shown: &mut self.shown,
                frame: None,
            }),
            _ => Pass::Local(self.local.present()),
        }
    }

    /// The session's timers at `now`, as [`Local::tick`] runs them. A
    /// session process keeps the time limit of a synchronized update, so
    /// the compositor runs only the rapid blink, from the newest frame.
    pub fn tick(&mut self, now: Instant, awake: bool, redraw: bool) -> Tick {
        let Some(own) = &mut self.own else {
            return self.local.tick(now, awake, redraw);
        };
        if own.changed || redraw {
            let rapid = self
                .shown
                .as_ref()
                .is_some_and(|(s, _)| rapid_in(&s.frame(Age::NEVER)));
            own.blink.rapid_seen(rapid);
        }
        Tick {
            draw: own.blink.rapid_turn(now, awake),
            expired: false,
        }
    }

    /// The turn ended. A session process is told that the screen it sent
    /// was drawn, and whether a display still owes a synchronized update's
    /// frame.
    pub fn turn_end(&mut self, drawn: bool) {
        match (&mut self.remote, &mut self.own) {
            (Some(remote), Some(own)) => {
                remote.turn_end(false);
                own.pacing.turn_end();
                own.changed = false;
            }
            _ => self.local.turn_end(drawn),
        }
    }

    /// Whether the session process's output changed the screen this turn.
    pub fn changed(&self) -> bool {
        match &self.own {
            Some(own) => own.changed,
            None => self.local.changed(),
        }
    }

    /// The keys sent to the program since the start.
    pub fn keys(&self) -> u64 {
        match &self.own {
            Some(own) => own.keys,
            None => self.local.keys(),
        }
    }

    /// The earliest of the session's timers. A session process keeps its
    /// own, and the compositor runs only the rapid blink.
    pub fn due(&self) -> Option<Instant> {
        match &self.own {
            Some(own) => own.blink.rapid_due(),
            None => self.local.due(),
        }
    }

    /// The blink timer `timer` fired while the terminal is `awake`.
    pub fn blink_fired(&mut self, timer: Timer, awake: bool) -> bool {
        match &mut self.own {
            Some(own) => own.blink.fired(timer, awake),
            None => self.local.blink_fired(timer, awake),
        }
    }

    /// The rapid blink stops, its phase shown.
    pub fn stop_rapid(&mut self) {
        match &mut self.own {
            Some(own) => own.blink.rapid_stop(),
            None => self.local.stop_rapid(),
        }
    }

    /// Whether the cursor is in the shown phase of its blink.
    pub fn cursor_shown(&self) -> bool {
        match &self.own {
            Some(own) => own.blink.cursor_shown(),
            None => self.local.cursor_shown(),
        }
    }

    /// The key-to-present figures since the log's last line.
    pub fn echo_figures(&mut self) -> &mut EchoFigures {
        match &mut self.own {
            Some(own) => &mut own.figures,
            None => self.local.echo_figures(),
        }
    }

    /// How the program ended, once its end was reported.
    pub fn take_exit(&mut self) -> Option<ExitStatus> {
        match &mut self.own {
            Some(own) => own.exit.take(),
            None => self.local.take_exit(),
        }
    }

    /// Whether the pty holds output that the terminal takes now. The
    /// session process reads the pty once it runs.
    pub fn feed_owed(&self) -> bool {
        self.remote.is_none() && self.local.feed_owed()
    }

    /// Whether the cursor's blink runs, and the length of each phase.
    pub fn cursor_blink(&mut self, awake: bool) -> (bool, Duration) {
        let blinks = self.remote_cursor_blinks();
        match &mut self.own {
            Some(own) => (own.blink.cursor_runs(blinks, awake), TEXT_PERIOD),
            None => self.local.cursor_blink(awake),
        }
    }

    /// The blink timers to arm when the terminal activates.
    pub(crate) fn blink_timers(&self) -> impl Iterator<Item = (Timer, Arm)> + use<> {
        let blinks = self.remote_cursor_blinks();
        let timers: Vec<(Timer, Arm)> = match &self.own {
            Some(own) => own.blink.activate(TEXT_PERIOD, blinks).collect(),
            None => self.local.blink_timers().collect(),
        };
        timers.into_iter()
    }

    /// The phases the displays draw the screen in now.
    pub fn phases(&self) -> Phases {
        let (Some(own), Some((shown, _))) = (&self.own, &self.shown) else {
            return self.local.phases();
        };
        let blink = &own.blink;
        Phases {
            cursor_on: !shown.cursor.blink || blink.cursor_shown(),
            blink_hidden: !blink.text_shown(),
            rapid_hidden: !blink.rapid_shown(),
            background: shown.palette.bg(),
        }
    }

    /// Whether the session holds a setBackground or setForeground that
    /// the seat has not taken yet.
    pub fn display_requested(&self) -> bool {
        match &self.remote {
            Some(remote) => remote.display_requested(),
            None => self.local.display_requested(),
        }
    }

    /// The frame of the screen that the displays show, which the head
    /// reads to ask the font helper for the glyphs its displays draw.
    pub fn frame_shown(&self) -> Frame<'_> {
        match self.remote.as_ref().and(self.shown.as_ref()) {
            Some((shown, _)) => shown.frame(Age::NEVER),
            None => self.local.frame_shown(),
        }
    }

    /// The pty and the terminal its output feeds, for the loop's watch on
    /// the pty: none once the session process reads the pty.
    pub(crate) fn watched(&mut self) -> Option<(&mut Pty, &mut Term)> {
        match self.remote {
            Some(_) => None,
            None => self.local.watched(),
        }
    }

    /// The program on the pty ended with `status`. Once the session
    /// process reads the pty, the last output is its own to read, so the
    /// exit is only noted.
    pub fn pty_ended(&mut self, status: std::process::ExitStatus) {
        match &mut self.own {
            Some(own) => own.exit = Some(status),
            None => self.local.pty_ended(status),
        }
    }

    /// The session's program ended, as [`Local::end_session`] says. Its
    /// session process ends with it, as the socket closes.
    pub fn end_session(&mut self, restart: bool) {
        self.remote = None;
        self.own = None;
        self.copies.clear();
        self.shown = None;
        self.hints_asked = false;
        self.local.end_session(restart);
    }

    /// Whether the alternate screen shows.
    pub fn alternate(&self) -> bool {
        match &self.remote {
            Some(remote) => remote.modes().alternate,
            None => self.local.alternate(),
        }
    }

    /// The pointer events the program asked to be reported.
    pub fn mouse_tracking(&self) -> MouseTracking {
        match &self.remote {
            Some(remote) => remote.modes().tracking,
            None => self.local.mouse_tracking(),
        }
    }

    /// Whether the program asked that Shift reach its mouse reports.
    pub fn mouse_captures_shift(&self) -> bool {
        match &self.remote {
            Some(remote) => remote.modes().captures_shift,
            None => self.local.mouse_captures_shift(),
        }
    }

    /// The labels of link hints, while they are on.
    pub fn link_hints(&self) -> &[LinkHint] {
        match &self.remote {
            Some(remote) => remote.screen().link_hints(),
            None => self.local.link_hints(),
        }
    }
}

impl crate::head::Head {
    /// Takes what each console's session process answered since the last
    /// turn: the notices of what the compositor refused, the copies,
    /// which go to the seat's `selection` buffer, and whether link hints
    /// found a link to label.
    pub(crate) fn session_answers(&mut self, selection: &mut Option<Vec<u8>>) {
        let mut notices = Vec::new();
        for console in self.consoles_mut() {
            notices.extend(console.session.take_notices());
        }
        for text in notices {
            self.add_notice(text);
        }
        let mut copied = self.console.session.take_copied();
        for console in &mut self.hidden {
            copied.extend(console.session.take_copied());
        }
        for (copying, text) in copied {
            if let Copying::Link { picked } = copying {
                let session = &mut self.console.session;
                session.input(Input::Select(Select::Clear));
                if picked {
                    session.input(Input::Note(Some(crate::notice::link_copied(&text))));
                    self.note_shows = true;
                }
            }
            *selection = Some(text.into_bytes());
            self.draw_now = true;
        }
        if self.console.session.take_no_links() && self.hints.is_some() {
            self.end_link_hints();
            let note = crate::notice::NO_LINKS.to_owned();
            self.console.session.input(Input::Note(Some(note)));
            self.note_shows = true;
        }
    }
}

/// Whether any shown cell of `frame` carries SGR 6's rapid blink.
fn rapid_in(frame: &Frame<'_>) -> bool {
    let cols = frame.cols();
    (0..frame.rows()).filter_map(|r| frame.line(r)).any(|line| {
        line.cells()
            .iter()
            .take(cols)
            .any(|&cell| line.style(cell).attrs.contains(Attrs::RAPID_BLINK))
    })
}

/// What a session gives its head's displays for one pass of drawing:
/// its terminal's [`Present`], or the screen its session process sent.
pub enum Pass<'a> {
    Local(Present<'a>),
    Remote(RemotePass<'a>),
}

/// A pass of drawing over the screen a session process sent: the
/// mirror's screen, with what the compositor keeps of the console.
pub struct RemotePass<'a> {
    own: &'a mut Own,
    remote: &'a mut Remote,
    /// The session's newest screen, which the pass's frame replaces.
    shown: &'a mut Option<(Arc<Snapshot>, Age)>,
    /// The screen this pass draws, once the first display took it.
    frame: Option<(Arc<Snapshot>, Age)>,
}

/// The methods of [`Present`], whose comments say what each gives. A
/// session process holds a synchronized update itself and sends no frame
/// until it ends, so its screen is never held and its end asks nothing
/// more of the displays.
impl Pass<'_> {
    pub fn held(&self) -> bool {
        match self {
            Pass::Local(p) => p.held(),
            Pass::Remote(_) => false,
        }
    }

    pub fn take_frame_end(&mut self) -> bool {
        match self {
            Pass::Local(p) => p.take_frame_end(),
            Pass::Remote(_) => false,
        }
    }

    pub fn keys(&self) -> u64 {
        match self {
            Pass::Local(p) => p.keys(),
            Pass::Remote(r) => r.own.keys,
        }
    }

    pub fn pointer(&self) -> PointerShape {
        match self {
            Pass::Local(p) => p.pointer(),
            Pass::Remote(r) => r.remote.screen().pointer(),
        }
    }

    #[cfg(feature = "scroll-pan")]
    pub fn grid(&self) -> (usize, usize) {
        match self {
            Pass::Local(p) => p.grid(),
            Pass::Remote(r) => {
                let layout = r.remote.screen().layout();
                (usize::from(layout.cols), usize::from(layout.rows))
            }
        }
    }

    /// Notes the rows above the screen a display asks for. A session
    /// process is asked for the most that any display asks for.
    #[cfg(feature = "scroll-pan")]
    pub fn ask_rows_above(&mut self, ask: &Rc<std::cell::Cell<usize>>) {
        match self {
            Pass::Local(p) => p.ask_rows_above(ask),
            Pass::Remote(r) => {
                let above = r.own.rows_above(ask);
                r.remote.reach(above);
            }
        }
    }

    pub fn draw_after_output(
        &self,
        holding: bool,
        wait: &mut Wait,
        after_key: bool,
        now: Instant,
        refresh: Option<Duration>,
    ) -> Option<Draw> {
        match self {
            Pass::Local(p) => p.draw_after_output(holding, wait, after_key, now, refresh),
            Pass::Remote(r) => r.own.changed.then(|| {
                r.own
                    .pacing
                    .decide(holding, wait, false, after_key, now, refresh)
            }),
        }
    }

    pub fn frame(&mut self) -> (Arc<Snapshot>, Age) {
        match self {
            Pass::Local(p) => p.frame(),
            Pass::Remote(r) => {
                let (remote, shown) = (&mut *r.remote, &mut *r.shown);
                let (snapshot, age) = r.frame.get_or_insert_with(|| {
                    let taken = remote.mirror().snapshot();
                    *shown = Some((Arc::clone(&taken.0), taken.1));
                    taken
                });
                (Arc::clone(snapshot), *age)
            }
        }
    }

    pub fn answered(&self) -> u64 {
        match self {
            Pass::Local(p) => p.answered(),
            Pass::Remote(r) => r.own.answered,
        }
    }

    pub fn first_key_after(&self, seen: u64) -> Option<Instant> {
        match self {
            Pass::Local(p) => p.first_key_after(seen),
            Pass::Remote(r) => r.own.first_key_after(seen),
        }
    }

    pub fn clock(&self) -> Clock {
        match self {
            Pass::Local(p) => p.clock(),
            Pass::Remote(r) => Rc::clone(&r.own.clock),
        }
    }

    pub fn echoed(&mut self, key: Option<Instant>, clock: &dyn Fn() -> Instant) {
        match self {
            Pass::Local(p) => p.echoed(key, clock),
            Pass::Remote(r) => {
                if let Some(key) = key {
                    let time = clock().saturating_duration_since(key);
                    let f = &mut r.own.figures;
                    f.count = f.count.saturating_add(1);
                    f.sum = f.sum.saturating_add(time);
                    f.max = f.max.max(time);
                }
            }
        }
    }

    pub fn drawn(&mut self, wait: &mut Wait, start: Instant, end: Instant, presented: bool) {
        match self {
            Pass::Local(p) => p.drawn(wait, start, end, presented),
            Pass::Remote(r) => r.own.pacing.drawn(wait, start, end, presented),
        }
    }

    pub fn finish(self, owed: bool) {
        match self {
            Pass::Local(p) => p.finish(owed),
            Pass::Remote(_) => {}
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]
mod tests;
