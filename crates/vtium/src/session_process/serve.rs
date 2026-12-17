//! The session process's loop: it runs its console's terminal. It reads
//! the compositor's messages, feeds the pty's output to the terminal,
//! writes each frame into the screen file and sends it, and sends the
//! requests the program makes.
//!
//! The loop has two sources, the socket to the compositor and the pty
//! master, and the session's timers bound its wait. It stays idle until
//! the compositor's first settings record, which the session's terminal
//! is made from: until then it reads no output from the pty, so a drawing
//! process that still reads the pty itself never shares it. It makes its
//! first screen file at the compositor's first `Size`, for that grid, and
//! a new one at each `Size` after it. At each turn
//! it runs the session's timers, sends the requests the program made, and
//! sends a frame when the screen changed, a synchronized update ended,
//! or the program changed a flag the frame carries, such as mouse
//! tracking or the cursor's blink interval.
//! It writes the screen file only for a frame and sends one frame at a
//! time: after a frame it writes no row again until the compositor's
//! `Drawn` says the compositor copied the rows out, and the changes in
//! between go with the next frame. While a synchronized update holds the
//! screen back it sends no frame. The frame that ends the update says so,
//! and the process then parses none of the program's output and sends no
//! frame until the compositor's `Drawn` says that no display owes it.
//!
//! A request for a font, a grid or the display's colors keeps the
//! program's output back until the compositor's `Answered` for it, so a
//! query that follows is answered after the compositor carried the
//! request out.
//!
//! With images, a picture that only the image helper decodes goes to a
//! helper whose socket the compositor passed on, which the process asks
//! for when such a picture needs one (`Pictures`).
//!
//! References:
//! - ADR-1400 D4, "One process for each session": what a session process does, and what crosses each way.
//! - ADR-1400 D4, the note of 2026-12-02 on a frame: a frame is the order to present, and none is sent while mode 2026 holds an update back.
//! - ADR-1400 D4, the later note of 2026-12-02 on the compositor's messages: `Drawn`, and the pause until `Answered`.
//! - ADR-1401 D2, the later note of 2026-12-03: the stop at a frame's end lasts until no display owes the frame.

use std::os::fd::{AsFd, OwnedFd};
use std::rc::Rc;
use std::time::{Duration, Instant};

use vtium::term::requests::{Answer, Kind, Request};
use vtium::term::wire::{Encoder, Flags};
use vtium::term::{Clock, Copy, Input, Local};
use vtium_platform::calloop::generic::Generic;
use vtium_platform::calloop::{EventLoop, Interest, LoopHandle, Mode, PostAction};
use vtium_session_protocol::{
    Asked, COLUMNS_MAX, FromSession, Got, Grid, Layout, Link, ROWS_MAX, TextKind, ToSession,
    read_sealed, write_sealed,
};

/// The kinds of request, in the order a turn sends them, as the
/// compositor of a vtium that runs as one process takes them.
const KINDS: [Kind; 6] = [
    Kind::Clipboard,
    Kind::Bell,
    Kind::Font,
    Kind::Grid,
    Kind::Display,
    Kind::Blank,
];

/// The session process's state in its loop.
pub(super) struct Serve {
    link: Rc<Link>,
    handle: LoopHandle<'static, Serve>,
    clock: Clock,
    /// The pty master, until the first settings record starts the
    /// session on it.
    master: Option<OwnedFd>,
    /// The console's session, from the first settings record on.
    session: Option<Local>,
    /// The newest screen file, from the compositor's first `Size` on.
    /// The process sends no frame before it, since the compositor refuses
    /// a screen file laid out for any grid but the one it set.
    screen: Option<Encoder>,
    /// The console's grid and cell, as the newest `Size` set them, or the
    /// pty's grid at the start.
    grid: Grid,
    /// The size in pixels the last `DisplaySize` gave, which the next
    /// `Size` carries to the terminal.
    display: Option<(u32, u32)>,
    shown: bool,
    focused: bool,
    /// A frame was sent and the compositor has not said `Drawn` yet.
    in_flight: bool,
    /// What a frame shows changed since the last frame.
    dirty: bool,
    /// The flags the last frame carried.
    flags_sent: Flags,
    /// The requests sent whose `Answered` has not come, which keep the
    /// program's output back.
    waits: Vec<Asked>,
    #[cfg(feature = "images")]
    pictures: pictures::Pictures,
    /// The rows above the screen the compositor's `Reach` asks each frame
    /// to hold.
    #[cfg(feature = "scroll-pan")]
    reach: usize,
    /// The socket closed: the process ends.
    closed: bool,
    /// Why the process stops, once something failed.
    failed: Option<String>,
}

/// Runs the loop on `link`, the socket to the compositor, for the console
/// whose pty master is `master`, until the socket closes.
pub(super) fn serve(link: Link, master: OwnedFd, clock: Clock) -> Result<(), String> {
    let size =
        vtium_platform::pty::size(master.as_fd()).map_err(|e| words::cannot_read_ptys_size(&e))?;
    let mut event_loop: EventLoop<'static, Serve> =
        EventLoop::try_new().map_err(|e| words::cannot_make_loop(&e))?;
    let link = Rc::new(link);
    let grid = Grid {
        cols: size.cols.clamp(1, COLUMNS_MAX),
        rows: size.rows.clamp(1, ROWS_MAX),
        cell_width: size.cell_width.max(1),
        cell_height: size.cell_height.max(1),
    };
    let mut serve = Serve {
        link: Rc::clone(&link),
        handle: event_loop.handle(),
        clock,
        master: Some(master),
        session: None,
        screen: None,
        grid,
        display: None,
        shown: false,
        focused: false,
        in_flight: false,
        dirty: true,
        flags_sent: Flags::default(),
        waits: Vec::new(),
        #[cfg(feature = "images")]
        pictures: pictures::Pictures::default(),
        #[cfg(feature = "scroll-pan")]
        reach: 0,
        closed: false,
        failed: None,
    };
    event_loop
        .handle()
        .insert_source(
            Generic::new(link, Interest::READ, Mode::Level),
            |_, _, serve: &mut Serve| {
                serve.read();
                Ok(PostAction::Continue)
            },
        )
        .map_err(|e| words::cannot_watch_socket(&e))?;
    loop {
        let wait = serve.wait();
        event_loop
            .dispatch(wait, &mut serve)
            .map_err(|e| words::loop_failed(&e))?;
        serve.turn();
        if let Some(why) = serve.failed.take() {
            return Err(why);
        }
        if serve.closed {
            return Ok(());
        }
    }
}

/// Makes the screen file for `grid` and sends it.
fn new_screen(link: &Link, grid: &Grid) -> Result<Encoder, String> {
    let layout = Layout {
        cols: grid.cols,
        rows: grid.rows,
    };
    let screen = Encoder::new(layout).map_err(|e| words::cannot_make_screen_file(&e))?;
    link.send_from_session(&FromSession::Screen { layout }, Some(screen.as_fd()))
        .map_err(|e| words::cannot_send_screen_file(&e))?;
    Ok(screen)
}

/// The bytes of the sealed memory file that comes with `message`, which
/// the message names, or `None` when its descriptor is no sealed file of
/// bytes.
fn sealed_bytes(message: &ToSession) -> Option<u64> {
    match *message {
        ToSession::Paste { bytes }
        | ToSession::Settings { bytes, .. }
        | ToSession::FontName { bytes }
        | ToSession::Trial { bytes, .. }
        | ToSession::Outcome { bytes, .. }
        | ToSession::Note { bytes } => Some(u64::from(bytes)),
        ToSession::LoginPicture(picture) => Some(picture.bytes()),
        _ => None,
    }
}

impl Serve {
    /// How long the loop waits: not at all while the pty holds output the
    /// terminal takes now, else until the session's next timer.
    fn wait(&self) -> Option<Duration> {
        let session = self.session.as_ref()?;
        if session.feed_owed() {
            return Some(Duration::ZERO);
        }
        #[cfg(feature = "images")]
        let pictures = self.pictures.due();
        #[cfg(not(feature = "images"))]
        let pictures = None;
        let now = (self.clock)();
        [session.due(), pictures]
            .into_iter()
            .flatten()
            .min()
            .map(|due| due.saturating_duration_since(now))
    }

    fn fail(&mut self, why: String) {
        self.failed.get_or_insert(why);
    }

    /// Sends `message`, with a sealed memory file of `text` when it
    /// carries one.
    fn send(&mut self, message: &FromSession, text: Option<&[u8]>) {
        let sent = match text {
            Some(text) => write_sealed("vtium-session-text", text)
                .and_then(|file| self.link.send_from_session(message, Some(file.as_fd()))),
            None => self.link.send_from_session(message, None),
        };
        if let Err(e) = sent {
            self.fail(words::cannot_send_compositor(&e));
        }
    }

    /// Reads every message that waits on the socket.
    fn read(&mut self) {
        loop {
            match self.link.next_to_session() {
                Ok(Got::Nothing) => return,
                Ok(Got::Closed) => {
                    self.closed = true;
                    return;
                }
                Ok(Got::Message(Ok((message, fd)))) => self.message(message, fd),
                Ok(Got::Message(Err(refused))) => {
                    log::debug!(target: "session", "vtium's session process refuses a message: {}", refused.why);
                }
                Err(e) => {
                    self.fail(words::cannot_read_socket(&e));
                    return;
                }
            }
        }
    }

    /// Takes one message from the compositor, with the descriptor that
    /// came with it.
    fn message(&mut self, message: ToSession, fd: Option<OwnedFd>) {
        let text = match (sealed_bytes(&message), &fd) {
            (Some(bytes), Some(file)) => match read_sealed(file, bytes) {
                Ok(text) => text,
                Err(why) => {
                    log::debug!(target: "session", "vtium's session process refuses a message's file: {why}");
                    return;
                }
            },
            _ => Vec::new(),
        };
        match message {
            ToSession::Settings { recolor, .. } => {
                match vtium_session_protocol::Settings::decode(&text) {
                    Ok(record) => match &mut self.session {
                        Some(session) => {
                            session.take_record(&record, recolor);
                            self.dirty = true;
                        }
                        None => self.start(&record),
                    },
                    Err(why) => {
                        log::debug!(target: "session", "vtium's session process refuses a settings record: {why}");
                    }
                }
            }
            ToSession::DisplaySize { width, height } => self.display = Some((width, height)),
            ToSession::Size(grid) => self.size(grid),
            ToSession::Shown(shown) => {
                self.shown = shown;
                self.take(&message, &text, fd);
            }
            ToSession::Focus(focused) => {
                self.focused = focused;
                self.take(&message, &text, fd);
            }
            ToSession::Drawn { owed } => {
                self.in_flight = false;
                // A synchronized update's end that waits for the frame in
                // flight still owes its own frame, so the `Drawn` of the
                // frame before it lets no output through.
                if let Some(session) = &mut self.session
                    && !session.term().present
                {
                    session.present().finish(owed);
                }
            }
            ToSession::Reach { above } => {
                #[cfg(feature = "scroll-pan")]
                {
                    self.reach = usize::from(above);
                    if let Some(screen) = &mut self.screen {
                        screen.reach(self.reach);
                    }
                    self.dirty = true;
                }
                #[cfg(not(feature = "scroll-pan"))]
                let _ = above;
            }
            ToSession::Copy { id, what } => self.copy(id, Copy::from_what(what)),
            ToSession::Answered(asked) => {
                self.waits.retain(|&w| w != asked);
                if asked == Asked::Grid {
                    self.take(&message, &text, fd);
                }
                self.hold();
            }
            ToSession::Pty => {
                log::debug!(target: "session", "vtium's session process refuses a second pty");
            }
            _ => self.take(&message, &text, fd),
        }
    }

    /// Takes a message that carries an input, an answer or a picture
    /// input into the session. Before the session starts, the process
    /// keeps only what the start needs: the grid, the size in pixels,
    /// whether the console is shown and whether it has the focus.
    fn take(&mut self, message: &ToSession, text: &[u8], fd: Option<OwnedFd>) {
        let Some(session) = &mut self.session else {
            return;
        };
        let mut changed = false;
        let input = Input::fold(message, text, &mut self.display, &self.grid, &mut |input| {
            changed |= session.input_changed(input).1;
        });
        let answer = Answer::fold(message, text, &mut |answer| session.answer(answer));
        #[cfg(feature = "images")]
        let picture = self.pictures.fold(session, message, text, fd);
        #[cfg(not(feature = "images"))]
        let picture = {
            drop(fd);
            false
        };
        self.dirty |= changed || picture;
        match (input, answer) {
            (Err(why), _) | (_, Err(why)) => {
                log::debug!(target: "session", "vtium's session process refuses {why}");
            }
            (Ok(false), Ok(false)) if !picture => {
                log::debug!(target: "session", "vtium's session process takes nothing from {message:?}");
            }
            _ => {}
        }
    }

    /// Starts the session from the first settings record: makes its
    /// terminal at the console's grid, gives it the size, whether the
    /// console is shown and has the focus, and runs it on the pty.
    fn start(&mut self, record: &vtium_session_protocol::Settings) {
        let Some(master) = self.master.take() else {
            return;
        };
        let grid = self.grid;
        let mut session = Local::from_record(
            record,
            (usize::from(grid.cols), usize::from(grid.rows)),
            Rc::clone(&self.clock),
        );
        let size = ToSession::Size(grid);
        Input::fold(&size, &[], &mut self.display, &grid, &mut |input| {
            session.input(input);
        })
        .ok();
        session.input(Input::Shown(self.shown));
        session.input(Input::Focus(self.focused));
        #[cfg(feature = "images")]
        self.pictures.begin(&mut session);
        let pty = pty_size(&grid);
        self.session = Some(session);
        let started = match &mut self.session {
            Some(session) => session.run_on(master, pty, &self.handle, |serve: &mut Serve| {
                serve.session.as_mut()
            }),
            None => return,
        };
        if let Err(e) = started {
            self.fail(words::cannot_run_consoles_pty(&e));
        }
        self.dirty = true;
    }

    /// Takes the console's new grid and cell: the session's terminal takes
    /// them, the pty takes the grid, and a new screen file for the grid
    /// goes to the compositor.
    fn size(&mut self, grid: Grid) {
        self.grid = grid;
        if let Some(session) = &mut self.session {
            let message = ToSession::Size(grid);
            Input::fold(&message, &[], &mut self.display, &grid, &mut |input| {
                session.input(input);
            })
            .ok();
            if let Some(pty) = session.pty_mut()
                && let Err(e) = pty.resize(pty_size(&grid))
            {
                words::session_process_cannot_set(&e, vtium::log_to::warn("session"));
            }
            #[cfg(feature = "images")]
            self.pictures
                .give_cell(session, (grid.cell_width, grid.cell_height));
        }
        match new_screen(&self.link, &grid) {
            Ok(screen) => {
                #[cfg(feature = "scroll-pan")]
                let mut screen = screen;
                #[cfg(feature = "scroll-pan")]
                screen.reach(self.reach);
                self.screen = Some(screen);
                self.dirty = true;
            }
            Err(why) => self.fail(why),
        }
    }

    /// Answers the compositor's copy `id` with the text `what` names, or
    /// with no text when it names none.
    fn copy(&mut self, id: u32, what: Copy) {
        let text = self
            .session
            .as_ref()
            .and_then(|s| s.copy(what))
            .unwrap_or_default();
        let kind = TextKind::Copied(id);
        let text = match u32::try_from(text.len()) {
            Ok(n) if n <= kind.bytes_max() => text,
            _ => {
                log::debug!(target: "session", "vtium's session process copies nothing: the text is past the bound on a copy");
                String::new()
            }
        };
        let bytes = u32::try_from(text.len()).unwrap_or(0);
        let message = FromSession::Text { kind, bytes };
        self.send(&message, (bytes != 0).then_some(text.as_bytes()));
    }

    /// Keeps the program's output back while a request waits for its
    /// `Answered`, and lets it go once none waits.
    fn hold(&mut self) {
        let waits = !self.waits.is_empty();
        if let Some(pty) = self.session.as_mut().and_then(Local::pty_mut) {
            if waits {
                pty.pause();
            } else {
                pty.resume();
            }
        }
    }

    /// One turn after the loop's dispatch: the session's timers, its
    /// requests, and a frame when one is due.
    fn turn(&mut self) {
        if self.session.is_none() || self.failed.is_some() {
            return;
        }
        let now = (self.clock)();
        self.timers(now);
        self.requests();
        self.frame();
        if let Some(session) = &mut self.session {
            session.turn_end(true);
        }
    }

    /// The session's timers at `now`: SGR 6's rapid blink and the time
    /// limit of a synchronized update, and with images the image turn and
    /// the animated pictures' clock.
    fn timers(&mut self, now: Instant) {
        let shown = self.shown;
        let Some(session) = &mut self.session else {
            return;
        };
        let tick = session.tick(now, shown, false);
        self.dirty |= tick.draw;
        #[cfg(feature = "images")]
        {
            // a reply handed back placed a picture or wrote an answer
            self.dirty |= self.pictures.turn(session, now, &self.handle);
            self.dirty |= session.animate(now, shown);
        }
        // the image turn resumes the pty when its reply came
        self.hold();
    }

    /// Sends each request the program made, in the order of [`KINDS`].
    /// While the console is hidden, a font, a grid or a blank request
    /// waits in the session. A font, grid or display request sent keeps
    /// the program's output back until its `Answered`.
    fn requests(&mut self) {
        let shown = self.shown;
        let mut sent = Vec::new();
        if let Some(session) = &mut self.session {
            for kind in KINDS {
                let Some(request) = session.request(kind, shown) else {
                    continue;
                };
                let asked = match &request {
                    // the trial of a look waits as a font does, so a
                    // `trial:?` after it reads the trial it started
                    Request::Font(_) | Request::Look(_) => Some(Asked::Font),
                    Request::Grid(grid) => {
                        session.answer(Answer::GridWaits(*grid));
                        Some(Asked::Grid)
                    }
                    Request::Display(_) => Some(Asked::Display),
                    _ => None,
                };
                match request.message() {
                    Some(message) => sent.push((message, asked)),
                    None => {
                        log::debug!(target: "session", "vtium's session process drops a request past the protocol's bounds");
                        if asked == Some(Asked::Grid) {
                            session.answer(Answer::GridDone);
                        }
                    }
                }
            }
        }
        #[cfg(feature = "images")]
        if let Some(message) = self.pictures.ask() {
            self.send(&message, None);
        }
        for ((message, text), asked) in sent {
            self.send(&message, text.as_deref());
            self.waits.extend(asked);
        }
        self.hold();
    }

    /// Writes a frame into the screen file and sends it, when the screen
    /// changed or a synchronized update ended, no frame waits for the
    /// compositor's `Drawn`, no display owes the finished frame of an
    /// update, and no synchronized update holds the screen back. The frame
    /// that ends an update says so, and the program's output waits until
    /// the compositor's `Drawn` says that no display owes it. Nothing is
    /// written meanwhile, so the frame a display waits to draw stays the
    /// one the compositor holds, and each `Drawn` answers a frame.
    ///
    /// References:
    /// - ADR-1401 D2, the later note of 2026-12-03: every finished frame of a
    ///   synchronized update is drawn under session processes too.
    fn frame(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        // the turn's end forgets that the output changed the screen, so
        // a change made while a frame waits is kept for the next
        self.dirty |= session.changed();
        // a mode such as mouse tracking or `CSI 16 ; n ]` changes no
        // cell, and the next frame carries it
        let flags = Flags::of(&session.term().terminal);
        self.dirty |= flags != self.flags_sent;
        let term = session.term();
        if self.in_flight || (term.unshown && !term.present) {
            return;
        }
        let mut present = session.present();
        if present.held() {
            return;
        }
        let ended = present.take_frame_end();
        let answered = present.answered();
        drop(present);
        if !(self.dirty || ended) {
            return;
        }
        let Some(screen) = &mut self.screen else {
            return;
        };
        #[cfg(feature = "images")]
        let written = self.pictures.write(screen, session.term_mut(), &self.link);
        #[cfg(not(feature = "images"))]
        let written = screen.write(&mut session.term_mut().terminal);
        let mut frame = match written {
            Ok(frame) => frame,
            Err(e) => return self.fail(words::cannot_write_screen_file(&e)),
        };
        frame.answered = answered;
        frame.ended = ended;
        self.send(&FromSession::Frame(frame), None);
        #[cfg(feature = "images")]
        for gone in self.pictures.gone() {
            self.send(&gone, None);
        }
        self.in_flight = true;
        self.dirty = false;
        self.flags_sent = flags;
    }
}

/// The pty's size for `grid`.
fn pty_size(grid: &Grid) -> vtium_platform::pty::Size {
    vtium_platform::pty::Size {
        cols: grid.cols,
        rows: grid.rows,
        cell_width: grid.cell_width,
        cell_height: grid.cell_height,
    }
}

#[cfg(feature = "images")]
mod granted;

/// The session's pictures in a session process: its side of the image
/// pipeline, and the pictures its frames place, each sent once under an
/// id of the process's own.
#[cfg(feature = "images")]
mod pictures {
    use std::collections::BTreeMap;

    use super::granted::Granted;
    use super::*;
    use vtium::term::{PictureInput, PictureRequest, REPLY_TIMEOUT};
    use vtium_image::FramePlacement;
    use vtium_platform::calloop::RegistrationToken;

    /// The loop's watch on the image helper's socket while a request is
    /// out; dropping it ends the watch.
    pub(super) struct Watch {
        handle: LoopHandle<'static, Serve>,
        token: RegistrationToken,
    }

    impl Drop for Watch {
        fn drop(&mut self) {
            self.handle.remove(self.token);
        }
    }

    /// The key that names one picture's pixels: the image, the frame
    /// shown and that frame's pixel revision.
    type Key = (vtium_image::ImageKey, u32, u64);

    /// The session's picture store and its image helper's host, which
    /// holds the helper's socket the compositor passed on.
    ///
    /// The session process starts no helper and cannot ask vtium's root
    /// process for one, so the host takes each helper's socket as the
    /// compositor passes it on. When the terminal makes a request that only
    /// a helper carries out and the host has none, the request waits, and
    /// the process asks the compositor with `ImageHelper`, the message a
    /// session sends when it has no helper. The compositor answers with
    /// the socket of a helper that vtium's root process started and
    /// whether it may read files, or says that none started; a picture
    /// that reads a file is refused on a helper for inline bytes alone
    /// ([`Granted`]). The compositor has [`REPLY_TIMEOUT`] to answer,
    /// as a helper has to answer a request; past it, the request goes to
    /// the host, which has no helper and fails it as a failed start.
    ///
    /// A helper idles out after a minute without a request, and the host
    /// gives up its socket at the reply timer, so the process asks again at
    /// the next request that needs a helper. Once the compositor says that
    /// none started, or the helper crashed as often as a console allows, the
    /// host answers every request as without a helper, and the terminal
    /// offers no picture that only the helper decodes.
    ///
    /// References:
    /// - ADR-1400 D4, "One process for each session": a session process
    ///   talks to its console's image helper.
    /// - ADR-1101 D8: the reply timer and the crash limit.
    #[derive(Default)]
    pub(super) struct Pictures {
        store: vtium::term::Pictures<Watch>,
        /// The sockets the compositor passes on, with what each helper
        /// was granted, which the store's host takes.
        passed: Granted,
        /// When the ask for a helper's socket stops waiting for the
        /// compositor's answer, while it waits.
        asked: Option<Instant>,
        /// The ask goes out with this turn's requests.
        ask: bool,
        /// The pictures the compositor holds, by key, with their ids.
        sent: BTreeMap<Key, u32>,
        /// The ids the last frame placed.
        placed: Vec<u32>,
        /// The ids that the newest frame no longer places.
        gone: Vec<u32>,
        next_id: u32,
    }

    impl Pictures {
        /// When the request out fails unanswered, or the ask for a
        /// helper's socket stops waiting.
        pub(super) fn due(&self) -> Option<Instant> {
            [self.store.due(), self.asked].into_iter().flatten().min()
        }

        /// Gives the session, as it starts, the host of the helpers whose
        /// sockets the compositor passes on, so the terminal offers the
        /// pictures that only a helper decodes.
        pub(super) fn begin(&mut self, session: &mut Local) {
            let host = Box::new(self.passed.host());
            self.store.input(session, PictureInput::ImageHelper(host));
        }

        pub(super) fn give_cell(&mut self, session: &mut Local, cell: (u32, u32)) {
            self.store.give_cell(session, cell);
        }

        /// Folds a message onto the picture input it carries, into
        /// `session`. Gives whether it carried one.
        pub(super) fn fold(
            &mut self,
            session: &mut Local,
            message: &ToSession,
            bytes: &[u8],
            socket: Option<OwnedFd>,
        ) -> bool {
            // the answer to an ask goes to the host the session holds
            if let ToSession::ImageHelper { started, files } = *message {
                self.passed.give(socket.filter(|_| started), files);
                self.asked = None;
                return true;
            }
            let (store, passed) = (&mut self.store, &self.passed);
            PictureInput::fold(
                message,
                bytes,
                // a host is made only for `ImageHelper`, answered above
                &mut |_| Box::new(passed.host()),
                socket,
                &mut |input| {
                    store.input(session, input);
                },
            )
        }

        /// The ask for a helper's socket, once for each request that waits
        /// for one.
        pub(super) fn ask(&mut self) -> Option<FromSession> {
            std::mem::take(&mut self.ask).then(|| PictureRequest::ImageHelper.message())
        }

        /// Whether the request the terminal made waits for a helper's
        /// socket at `now`: the store has not sent it, the host has no
        /// helper for it, and the compositor's time to answer the ask has
        /// not run out. The first turn that finds it waiting asks.
        fn waits(&mut self, session: &Local, now: Instant) -> bool {
            let made =
                session.term().terminal.image_request_pending() && self.store.due().is_none();
            if !made || !self.passed.needs() {
                self.asked = None;
                return false;
            }
            match self.asked {
                None => {
                    self.asked = Some(now.checked_add(REPLY_TIMEOUT).unwrap_or(now));
                    self.ask = true;
                    true
                }
                Some(due) if now < due => true,
                Some(_) => {
                    log::debug!(target: "session", "vtium's session process had no image helper's socket in time");
                    self.asked = None;
                    false
                }
            }
        }

        /// The image turn at `now`, unless the terminal's request waits
        /// for a helper's socket. Returns whether a reply was handed back.
        pub(super) fn turn(
            &mut self,
            session: &mut Local,
            now: Instant,
            handle: &LoopHandle<'static, Serve>,
        ) -> bool {
            if self.waits(session, now) {
                return false;
            }
            let handle = handle.clone();
            self.store.turn(session, now, move |fd| {
                let token = handle
                    .insert_source(
                        Generic::new(fd, Interest::READ, Mode::Level),
                        |_, _, _: &mut Serve| Ok(PostAction::Continue),
                    )
                    .ok()?;
                Some(Watch { handle, token })
            })
        }

        /// The id of the picture `p` shows, sending its pixels first when
        /// the compositor does not hold them.
        fn id(&mut self, p: &FramePlacement, link: &Link) -> u32 {
            let key = (p.image, p.frame, p.pixel_revision);
            if let Some(&id) = self.sent.get(&key) {
                self.placed.push(id);
                return id;
            }
            self.next_id = self.next_id.checked_add(1).unwrap_or(1);
            let id = self.next_id;
            let bytes: Vec<u8> = p
                .pixels
                .as_slice()
                .iter()
                .flat_map(|px| px.to_le_bytes())
                .collect();
            let message = FromSession::Picture {
                id,
                width: p.image_width,
                height: p.image_height,
            };
            let sent = write_sealed("vtium-picture", &bytes)
                .and_then(|file| link.send_from_session(&message, Some(file.as_fd())));
            if let Err(e) = sent {
                log::debug!(target: "session", "vtium's session process cannot send a picture: {e}");
            }
            self.sent.insert(key, id);
            self.placed.push(id);
            id
        }

        /// Writes the frame of `term`'s terminal into `screen`, each
        /// animated picture on the frame `term`'s clock chose, and sends
        /// each picture it places that the compositor does not hold. A
        /// frame of an animation that moved on is another picture, sent
        /// once and dropped once no frame places it.
        pub(super) fn write(
            &mut self,
            screen: &mut Encoder,
            term: &mut vtium::term::Term,
            link: &Link,
        ) -> std::io::Result<vtium_session_protocol::Frame> {
            self.placed.clear();
            let frame = screen.write(&mut term.terminal, Some(&mut term.animation), &mut |p| {
                self.id(p, link)
            })?;
            let placed = &self.placed;
            let mut gone = Vec::new();
            self.sent.retain(|_, id| {
                let keep = placed.contains(id);
                if !keep {
                    gone.push(*id);
                }
                keep
            });
            self.gone = gone;
            Ok(frame)
        }

        /// The messages that drop the pictures the newest frame no longer
        /// places.
        pub(super) fn gone(&mut self) -> Vec<FromSession> {
            std::mem::take(&mut self.gone)
                .into_iter()
                .map(|id| FromSession::PictureGone { id })
                .collect()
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
mod words;
