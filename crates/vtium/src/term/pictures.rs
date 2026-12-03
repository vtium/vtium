//! A session's pictures: what its terminal's picture store was last
//! given, its exchange with the image helper, and the login picture
//! placed in its store. The compositor reaches them only through values:
//! it offers the budget, the protocols and the cell size as an
//! [`Offer`], hands the session the image helper it asks for, and gives
//! it the login picture, each as a [`PictureInput`]. The session asks for
//! its image helper with a [`PictureRequest`].
//!
//! A handler that needs the image helper, for a file, shared memory, PNG
//! or zlib, leaves a request on its terminal, and the terminal stops
//! reading output after the string that made the request. The session
//! sends the request to its helper. When the helper answers at once, the
//! answer goes straight back to the terminal and the pty never pauses.
//! Otherwise the session pauses its pty and starts the reply timer,
//! [`REPLY_TIMEOUT`]. The reply, its sizes checked against the request,
//! or `FAILED` once the timer fires, goes back to the terminal, the
//! replies the terminal writes go to the program, and the pty resumes.
//! The host stops its helper itself on a failed reply and counts the
//! crash; on the timer the session stops the helper and nothing is
//! counted.
//!
//! While a request is out, the loop watches the helper's socket so that
//! it wakes when the reply arrives. In a vtium that runs as one process,
//! that loop is the compositor's, and the session keeps the guard the
//! loop gives it until the request ends. Once each session runs in a
//! process of its own, the session process watches the socket in its
//! own loop.
//!
//! References:
//! - ADR-1100 D7: the image helper's requests, the reply and what the program reads.
//! - ADR-1100 D17: the login picture, placed as a host event before the session's program starts.
//! - ADR-1101 D2, D4 and D8: the session each request is sent with, one host for as long as the console lives, and the reply timer.
//! - ADR-1400 D4, "One process for each session": a session process keeps its picture store and talks to its image helper.

#![cfg(feature = "images")]

use std::os::fd::OwnedFd;
use std::time::{Duration, Instant};

use vtium_image::decode::{Reply, Request};
use vtium_image::login::Made;
use vtium_image::{Cause, Switches};
use vtium_platform::image_helper::{ImageHost, Session};
use vtium_platform::pty::Pty;

use super::{Local, Term};

/// How long the image helper has to answer a request before the request
/// fails: 2,000 ms. It is the one place time enters the image pipeline.
///
/// References:
/// - ADR-1100 D7 and ADR-1101 D8: the reply timer.
pub const REPLY_TIMEOUT: Duration = Duration::from_millis(2000);

/// One console's image helper host, vtium-platform's [`ImageHost`] or a
/// test's stand-in, which lasts as long as the console. It takes one
/// request at a time, and the session asks it for the reply at each turn
/// while one is out. The host checks every reply before it reads a pixel,
/// and the terminal checks a reply's sizes against the request again
/// ([`vtium_image::decode::Reply::checked`]).
///
/// References:
/// - ADR-1101: the image helper and its host.
pub trait Helper {
    /// Sends `request` for the console whose session is `session`;
    /// `Err` holds the reply when the host answers at once.
    fn send(&mut self, request: &Request, session: &Session) -> Result<(), Reply>;
    /// The reply to the request out, once it has come. A failed one
    /// means the host has stopped its helper and counted the crash.
    fn reply(&mut self) -> Option<Reply>;
    /// The reply timer fired: the request out is dropped and the
    /// helper stopped, with no crash counted.
    fn stop(&mut self);
    /// The console's session ended: the request out is dropped, the
    /// helper stopped, and the crash count cleared.
    fn session_ended(&mut self);
    /// While a request is out, a descriptor that becomes readable when
    /// the reply may have come.
    fn wake(&self) -> Option<OwnedFd>;
    /// Whether the host can start a helper: it has a program and is
    /// not past the crash limit.
    fn available(&self) -> bool;
}

impl Helper for ImageHost {
    fn send(&mut self, request: &Request, session: &Session) -> Result<(), Reply> {
        ImageHost::send(self, request, session)
    }
    fn reply(&mut self) -> Option<Reply> {
        self.readable()
    }
    fn stop(&mut self) {
        ImageHost::stop(self);
    }
    fn session_ended(&mut self) {
        ImageHost::session_ended(self);
    }
    fn wake(&self) -> Option<OwnedFd> {
        ImageHost::wake(self)
    }
    fn available(&self) -> bool {
        ImageHost::available(self)
    }
}

/// What the compositor offers a session's pictures: what its displays
/// allow, and the cell size the pictures are placed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    /// The budget, in bytes. vtium-term offers no protocol while it is 0.
    pub limit: u64,
    /// The protocols the head's displays can draw. The session turns
    /// iTerm2's on itself, since only it knows whether its image helper
    /// can start ([`iterm2`]).
    pub switches: Switches,
    /// The cell size pictures are placed in.
    pub cell: (u32, u32),
}

/// What the compositor gives a session's pictures.
pub enum PictureInput<'a> {
    /// The budget, the protocols and the cell size, at each image turn
    /// and before the login picture is placed.
    Offer(Offer),
    /// The image helper's host the session asked for, which then lasts
    /// as long as the console.
    ImageHelper(Box<dyn Helper>),
    /// The login picture, placed in the session's store as a host event
    /// before the session's program starts. For a banner the session
    /// also moves the cursor to the row where the login prompt starts.
    LoginPicture(&'a Made),
}

/// What a session asks of the compositor for its pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureRequest {
    /// The session has no image helper's host yet. The compositor answers
    /// with [`PictureInput::ImageHelper`], and under the privilege split
    /// asks vtium's root process to start the helper.
    ImageHelper,
}

/// What a session's terminal was last given for its pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Given {
    /// The budget, in bytes.
    limit: u64,
    switches: Switches,
    /// The cell size pictures are placed in.
    cell: (u32, u32),
    /// The session's host can start a helper.
    helper: bool,
}

/// `switches` with iTerm2's turned on while sixel is offered, the budget
/// is above 0 and the console's host can start a helper, and off
/// otherwise: iTerm2's pictures follow sixel's rules and decode only in
/// the helper. Turned off, the handler abandons a transfer in parts it
/// holds.
///
/// References:
/// - ADR-1103 D1: iTerm2's pictures, offered with sixel and decoded in the helper.
pub fn iterm2(switches: Switches, limit: u64, helper: bool) -> Switches {
    Switches {
        iterm2: switches.sixel && limit > 0 && helper,
        ..switches
    }
}

/// The session of the console whose pty is `pty`, as the image host
/// reads it before each request: the login child and the pty's owner.
fn session(pty: Option<&Pty>) -> Session {
    Session {
        child: pty.and_then(Pty::child_id),
        pty_owner: match pty {
            Some(pty) => pty.slave_owner().map_err(|e| e.to_string()),
            None => Err("the console has no pty".to_owned()),
        },
    }
}

/// One console's side of the image pipeline: what its terminal was last
/// given, its host, the request out, and the guard of type `W` that the
/// loop watching the host's socket gave while the request is out.
pub struct Pictures<W> {
    given: Option<Given>,
    host: Option<Box<dyn Helper>>,
    /// The request out, and when it fails unanswered.
    out: Option<(Request, Instant)>,
    /// The loop's watch on the host's socket while the request is out.
    /// Dropping it ends the watch.
    watch: Option<W>,
}

impl<W> Default for Pictures<W> {
    fn default() -> Self {
        Pictures {
            given: None,
            host: None,
            out: None,
            watch: None,
        }
    }
}

impl<W> Pictures<W> {
    /// What the session asks for: its image helper, while it has none.
    pub fn request(&self) -> Option<PictureRequest> {
        self.host.is_none().then_some(PictureRequest::ImageHelper)
    }

    /// Takes `input` from the compositor into `session`. Returns whether
    /// it took effect: an image helper is taken only while the session
    /// has none, and the login picture only while the store can hold it.
    pub fn input(&mut self, session: &mut Local, input: PictureInput<'_>) -> bool {
        match input {
            PictureInput::Offer(offer) => {
                let helper = self.host.as_ref().is_some_and(|h| h.available());
                self.give(
                    session.term_mut(),
                    Given {
                        limit: offer.limit,
                        switches: iterm2(offer.switches, offer.limit, helper),
                        cell: offer.cell,
                        helper,
                    },
                );
                true
            }
            PictureInput::ImageHelper(host) => {
                if self.host.is_some() {
                    return false;
                }
                self.host = Some(host);
                true
            }
            PictureInput::LoginPicture(made) => place_login(session.term_mut(), made),
        }
    }

    /// The image turn of `session` at `now`: the request its terminal
    /// made goes to its host, or the reply comes back. When a request
    /// goes out and the host is not done at once, `watch` turns the
    /// host's socket into the guard the session keeps until the request
    /// ends. Returns whether a reply was handed back.
    pub fn turn(
        &mut self,
        session: &mut Local,
        now: Instant,
        watch: impl FnOnce(OwnedFd) -> Option<W>,
    ) -> bool {
        let (term, pty) = session.parts_mut();
        self.route(term, pty, now, watch)
    }

    /// Gives `session`'s terminal the cell `cell` for its pictures at
    /// once, as a resize gives the cell size, before the next image turn.
    pub fn give_cell(&mut self, session: &mut Local, cell: (u32, u32)) {
        if let Some(given) = self.given {
            self.give(session.term_mut(), Given { cell, ..given });
        }
    }

    /// Gives `term` what `given` holds, where it changed.
    fn give(&mut self, term: &mut Term, given: Given) {
        let old = self.given.replace(given);
        if old == Some(given) {
            return;
        }
        let terminal = &mut term.terminal;
        if old.is_none_or(|o| o.cell != given.cell) {
            let (w, h) = given.cell;
            if terminal.screen_mut().set_image_cell(w, h).is_err() {
                log::warn!("images cannot be shown with character cells of {w}x{h}");
            }
        }
        if old.is_none_or(|o| o.limit != given.limit) {
            terminal.screen_mut().set_image_limit(given.limit);
        }
        if old.is_none_or(|o| o.switches != given.switches) {
            terminal.set_image_switches(given.switches);
        }
        if old.is_none_or(|o| o.helper != given.helper) {
            terminal.set_image_helper(given.helper);
        }
    }

    /// Sends the request `term` made to the console's host, pausing
    /// `pty` and keeping the guard `watch` makes of the host's socket
    /// unless the host answers at once, and hands back the reply once it
    /// came or the timer fired at `now`. Returns whether a reply was
    /// handed back.
    fn route(
        &mut self,
        term: &mut Term,
        mut pty: Option<&mut Pty>,
        now: Instant,
        watch: impl FnOnce(OwnedFd) -> Option<W>,
    ) -> bool {
        if let Some(request) = term.terminal.take_image_request() {
            let Some(host) = &mut self.host else {
                // A terminal told no helper runs makes no request.
                return self.answer(term, pty, Reply::Failed);
            };
            if let Err(reply) = host.send(&request, &session(pty.as_deref())) {
                return self.answer(term, pty, reply);
            }
            self.watch = host.wake().and_then(watch);
            self.out = Some((request, now.checked_add(REPLY_TIMEOUT).unwrap_or(now)));
            if let Some(pty) = pty.as_deref_mut() {
                pty.pause();
            }
        }
        let (Some((request, due)), Some(host)) = (&self.out, &mut self.host) else {
            return false;
        };
        let reply = match host.reply() {
            Some(reply) => {
                let failed = reply == Reply::Failed;
                // Checked against the request, as the terminal checks
                // it again. The host's own checks are wider, so a
                // reply it passed fails here only through a defect,
                // and the helper that sent it is stopped.
                let reply = reply.checked(request);
                if reply == Reply::Failed && !failed {
                    host.stop();
                }
                reply
            }
            None if now >= *due => {
                host.stop();
                Reply::Failed
            }
            None => return false,
        };
        self.answer(term, pty, reply)
    }

    /// Ends the request out, if any, hands `reply` to `term`, writes the
    /// replies it makes to the program and resumes `pty`.
    fn answer(&mut self, term: &mut Term, pty: Option<&mut Pty>, reply: Reply) -> bool {
        self.out = None;
        self.watch = None;
        term.terminal.image_reply(reply);
        let bytes = term.terminal.take_replies();
        if let Some(pty) = pty {
            if !bytes.is_empty() {
                pty.reply(&bytes);
            }
            pty.resume();
        }
        true
    }

    /// The console's session ended: the request out is dropped with no
    /// reply, and the host stops its helper and clears its crash count,
    /// so the next session starts with none out and no crash counted.
    ///
    /// References:
    /// - ADR-1101 D8: the crash count lasts as long as the session.
    pub(crate) fn end_session(&mut self, session: &mut Local) {
        let term = session.term_mut();
        if let Some(host) = &mut self.host {
            host.session_ended();
        }
        self.watch = None;
        if self.out.take().is_some() {
            term.terminal.abandon_image_request();
            // what the ended program would have read goes nowhere
            term.terminal.take_replies();
        }
    }

    /// The request out, if any, ends as when its time runs out: the
    /// host's helper stops, so its late answer is never read, and the
    /// pty, paused while the request was out, takes output again. The
    /// reset key calls this after `Terminal::reset` has abandoned the
    /// terminal's side of the request.
    ///
    /// References:
    /// - ADR-1005 D10: the reset key, as RIS resets the console.
    pub(crate) fn end_request(&mut self, session: &mut Local) {
        if self.out.is_none() {
            return;
        }
        let (term, pty) = session.parts_mut();
        if let Some(host) = &mut self.host {
            host.stop();
        }
        self.answer(term, pty, Reply::Failed);
    }

    /// When the request out fails unanswered.
    pub fn due(&self) -> Option<Instant> {
        self.out.as_ref().map(|(_, due)| *due)
    }
}

/// Places the login picture `made` in `term`'s store, and for a banner
/// moves the cursor to the first column of the row where the login prompt
/// starts: the row below a banner at the top, or the first row above a
/// banner at the bottom. The cursor moves by the terminal reading the
/// bytes of a cursor position, before the session's program starts.
/// Returns `false`, and moves nothing, when the store cannot hold the
/// picture.
fn place_login(term: &mut Term, made: &Made) -> bool {
    let screen = term.terminal.screen_mut();
    let placed = screen
        .add_shared_image(made.image(), made.pixels.clone())
        .and_then(|key| screen.place_image(key, made.place));
    if placed.is_err() {
        return false;
    }
    if let Some(row) = made.prompt_row {
        let row = row.saturating_add(1);
        term.terminal.input(format!("\x1b[{row};1H").as_bytes());
    }
    true
}

impl Local {
    /// Writes the notes that the image handlers left on the terminal of
    /// console `id` of head `head` to vtium's log, a line each: at info
    /// level when the operator can act on the reason, and at debug level
    /// when only the program's author can. vtium-term leaves a note the
    /// first time each protocol's reason comes, and again each time its
    /// count reaches a power of ten.
    ///
    /// References:
    /// - ADR-1103 D1: a picture that is dropped without a word to the program is logged.
    pub(crate) fn log_picture_notes(&mut self, head: &str, id: u64) {
        for note in self.term_mut().terminal.take_image_notes() {
            let level = match note.cause {
                Cause::Console => log::Level::Info,
                Cause::Program => log::Level::Debug,
            };
            let name = note.protocol.name();
            let why = &note.why;
            match note.count {
                1 => say(
                    level,
                    format_args!("head {head}: console {id}: {name}: {why}"),
                ),
                n => say(
                    level,
                    format_args!("head {head}: console {id}: {name}: {why} ({n} times)"),
                ),
            }
        }
    }
}

/// Writes a line of the image log at `level`. Under test it also keeps
/// the line, for the tests to read back.
fn say(level: log::Level, line: std::fmt::Arguments<'_>) {
    log::log!(target: "image", level, "{line}");
    #[cfg(test)]
    SAID.with(|s| s.borrow_mut().push((level, line.to_string())));
}

/// How the pictures' inputs and request fold onto the messages between a
/// session process and the compositor, one for one, and back.
///
/// References:
/// - ADR-1400 D4, the later note of 2026-12-02 on the compositor's messages: `Offer`, `ImageHelper` and `LoginPicture`.
#[cfg(feature = "session-processes")]
mod fold {
    use vtium_image::login::Made;
    use vtium_image::{Pixels, Place, Switches};
    use vtium_session_protocol as protocol;

    use super::{Helper, Offer, PictureInput, PictureRequest};

    impl Offer {
        /// The compositor's message that carries this offer. The session
        /// turns iTerm2's pictures on itself, so the message carries sixel
        /// and kitty alone.
        pub fn message(&self) -> protocol::ToSession {
            protocol::ToSession::Offer(protocol::Offer {
                limit: self.limit,
                sixel: self.switches.sixel,
                kitty: self.switches.kitty,
                cell_width: self.cell.0,
                cell_height: self.cell.1,
            })
        }
    }

    /// The login picture a message carries, with `bytes`, its pixels'
    /// bytes. The session places it as vtium-image's login code places
    /// it: at its cell, in its box, at the lowest depth.
    fn login_from(picture: &protocol::LoginPicture, bytes: &[u8]) -> Made {
        let pixels = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_le_bytes(*p))
            .collect();
        Made {
            width: picture.width,
            height: picture.height,
            pixels: Pixels::new(pixels),
            opaque: picture.opaque,
            place: Place {
                col: u32::from(picture.col),
                row: u32::from(picture.row),
                cols: u32::from(picture.cols),
                rows: u32::from(picture.rows),
                z: vtium_image::login::Z,
                ..Place::default()
            },
            prompt_row: picture.prompt_row.map(u32::from),
        }
    }

    impl PictureRequest {
        /// The session process's message that carries this request.
        pub fn message(&self) -> protocol::FromSession {
            match self {
                PictureRequest::ImageHelper => protocol::FromSession::ImageHelper,
            }
        }
    }

    impl PictureInput<'_> {
        /// The login picture's message, and its pixels' bytes for the sealed
        /// memory file that goes with it: each premultiplied ARGB pixel as
        /// four bytes, little-endian. `None` for a picture past the
        /// protocol's bounds, whose place no screen holds.
        pub fn login_message(made: &Made) -> Option<(protocol::ToSession, Vec<u8>)> {
            let n16 = |n: u32| u16::try_from(n).ok();
            let picture = protocol::LoginPicture {
                width: made.width,
                height: made.height,
                opaque: made.opaque,
                col: n16(made.place.col)?,
                row: n16(made.place.row)?,
                cols: n16(made.place.cols)?,
                rows: n16(made.place.rows)?,
                prompt_row: match made.prompt_row {
                    Some(row) => Some(n16(row)?),
                    None => None,
                },
            };
            let bytes = made
                .pixels
                .as_slice()
                .iter()
                .flat_map(|p| p.to_le_bytes())
                .collect();
            Some((protocol::ToSession::LoginPicture(picture), bytes))
        }

        /// Folds `message`, from the compositor, onto the picture input it
        /// carries, and passes it to `take`. `bytes` holds the sealed
        /// memory file's bytes that came with it, and `helper` makes the
        /// image helper's host from the socket that came with
        /// `ImageHelper`, or from none when the broker started no helper.
        /// Gives whether `message` carries a picture input.
        pub fn fold(
            message: &protocol::ToSession,
            bytes: &[u8],
            helper: &mut dyn FnMut(Option<std::os::fd::OwnedFd>) -> Box<dyn Helper>,
            socket: Option<std::os::fd::OwnedFd>,
            take: &mut dyn FnMut(PictureInput<'_>),
        ) -> bool {
            use protocol::ToSession as M;
            match *message {
                M::Offer(offer) => take(PictureInput::Offer(Offer {
                    limit: offer.limit,
                    switches: Switches {
                        sixel: offer.sixel,
                        kitty: offer.kitty,
                        iterm2: false,
                    },
                    cell: (offer.cell_width, offer.cell_height),
                })),
                M::ImageHelper { started, .. } => {
                    take(PictureInput::ImageHelper(helper(
                        socket.filter(|_| started),
                    )));
                }
                M::LoginPicture(ref picture) => {
                    take(PictureInput::LoginPicture(&login_from(picture, bytes)));
                }
                _ => return false,
            }
            true
        }
    }
}

#[cfg(test)]
thread_local! {
    /// The lines the image log wrote on this thread, with their level.
    static SAID: std::cell::RefCell<Vec<(log::Level, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
#[expect(clippy::expect_used, reason = "a test fails by panicking")]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use vtium_image::{Iterm2, Kitty, Sixel};
    use vtium_term::{ImageString, Terminal};

    use super::*;

    /// The lines the image log wrote on this thread since the last call,
    /// with their level.
    fn said() -> Vec<(log::Level, String)> {
        SAID.with(|s| std::mem::take(&mut *s.borrow_mut()))
    }

    /// A console's session with the three handlers, every protocol on,
    /// and an image helper when `helper`.
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn console(helper: bool) -> Local {
        let clock: crate::term::Clock = Rc::new(Instant::now);
        let mut terminal = Terminal::new(8, 4, 0);
        terminal.set_image_handler(ImageString::Sixel, Some(Box::new(Sixel::default())));
        terminal.set_image_handler(ImageString::Kitty, Some(Box::new(Kitty::default())));
        terminal.set_image_handler(ImageString::Iterm2, Some(Box::new(Iterm2::default())));
        terminal.screen_mut().set_image_limit(1 << 20);
        terminal.set_image_helper(helper);
        terminal.set_image_switches(Switches {
            sixel: true,
            kitty: true,
            iterm2: true,
        });
        Local::new(Term::new(
            terminal,
            crate::sync::Sync::new(Duration::ZERO, 0),
            crate::blink::Blink::new(false),
            clock,
        ))
    }

    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn now() -> Instant {
        Instant::now()
    }

    /// An image helper that holds each request out until a test hands it
    /// the reply, and keeps every request it was sent.
    struct StandIn {
        sent: Rc<RefCell<Vec<Request>>>,
        reply: Rc<RefCell<Option<Reply>>>,
    }

    impl Helper for StandIn {
        fn send(&mut self, request: &Request, _: &Session) -> Result<(), Reply> {
            self.sent.borrow_mut().push(request.clone());
            Ok(())
        }
        fn reply(&mut self) -> Option<Reply> {
            self.reply.borrow_mut().take()
        }
        fn stop(&mut self) {}
        fn session_ended(&mut self) {}
        fn wake(&self) -> Option<OwnedFd> {
            None
        }
        fn available(&self) -> bool {
            true
        }
    }

    /// The compositor's offer at a turn: 1 MiB, sixel and kitty, and
    /// cells of 8×16.
    const OFFER: Offer = Offer {
        limit: 1 << 20,
        switches: Switches {
            sixel: true,
            kitty: true,
            iterm2: false,
        },
        cell: (8, 16),
    };

    // The image helper's start crosses the seam as a request and an
    // input: the session asks for its helper until it has one, and the
    // compositor's offer turns iTerm2 on only once the session's helper
    // can start. A kitty PNG then goes out to the helper the session was
    // given, and its reply comes back through the session's turn.
    //
    // References:
    // - ADR-1400 D4, "One process for each session": the session talks to its image helper.
    #[test]
    fn the_image_helper_is_asked_for_given_and_used_through_the_values() {
        let mut session = console(false);
        let mut pictures = Pictures::<()>::default();
        assert_eq!(pictures.request(), Some(PictureRequest::ImageHelper));
        pictures.input(&mut session, PictureInput::Offer(OFFER));
        assert!(
            pictures
                .given
                .is_some_and(|g| !g.switches.iterm2 && !g.helper),
            "no helper yet"
        );
        let sent = Rc::new(RefCell::new(Vec::new()));
        let reply = Rc::new(RefCell::new(None));
        let host = StandIn {
            sent: Rc::clone(&sent),
            reply: Rc::clone(&reply),
        };
        assert!(pictures.input(&mut session, PictureInput::ImageHelper(Box::new(host))));
        assert_eq!(pictures.request(), None, "the session has its helper");
        let again = StandIn {
            sent: Rc::clone(&sent),
            reply: Rc::clone(&reply),
        };
        assert!(
            !pictures.input(&mut session, PictureInput::ImageHelper(Box::new(again))),
            "one helper for as long as the console lives"
        );
        pictures.input(&mut session, PictureInput::Offer(OFFER));
        assert!(
            pictures
                .given
                .is_some_and(|g| g.switches.iterm2 && g.helper)
        );
        session
            .term_mut()
            .terminal
            .input(b"\x1b_Ga=t,f=100,i=1;iVBORw0KGgo=\x1b\\");
        let start = now();
        let mut watched = 0;
        assert!(!pictures.turn(&mut session, start, |_| {
            watched += 1;
            Some(())
        }));
        assert_eq!(sent.borrow().len(), 1, "the request went to the helper");
        assert_eq!(pictures.due(), Some(start + REPLY_TIMEOUT));
        *reply.borrow_mut() = Some(Reply::Corrupt);
        assert!(pictures.turn(&mut session, start, |_| Some(())));
        assert_eq!(pictures.due(), None, "the reply ended the request");
        assert!(
            !session.term().terminal.image_request_pending(),
            "the terminal took the reply"
        );
    }

    // A picture a protocol answers nothing for is dropped without a word
    // to the program, and its reason goes to vtium's log. A string that
    // breaks the protocol is the program's to fix, so it goes out at debug
    // level.
    //
    // References:
    // - ADR-1103 D1: a refused picture's note.
    #[test]
    fn a_refused_pictures_note_reaches_the_log_once_and_repeats_do_not_flood_it() {
        let mut session = console(true);
        let _ = said();
        let refused = b"\x1b]1337;File=size=3:QUJD\x07";
        session.term_mut().terminal.input(refused);
        session.log_picture_notes("main", 3);
        let why = "head main: console 3: iTerm2: an iTerm2 picture without inline=1";
        assert_eq!(said(), [(log::Level::Debug, why.to_owned())]);
        session.log_picture_notes("main", 3);
        assert_eq!(said(), [], "logged once");
        // 1,000 refusals, a turn each, log at the 10th, 100th and 1,000th
        for _ in 1..1000 {
            session.term_mut().terminal.input(refused);
            session.log_picture_notes("main", 3);
        }
        let lines: Vec<_> = said().into_iter().map(|(_, line)| line).collect();
        assert_eq!(
            lines,
            [
                format!("{why} (10 times)"),
                format!("{why} (100 times)"),
                format!("{why} (1000 times)"),
            ]
        );
    }

    // A picture the console refuses never draws, and the operator can
    // act on why, so the note goes out at info level, which vtium shows
    // by default, even when the program asked for no answer: here a
    // kitty PNG with `q=2` on a console with no image helper.
    #[test]
    fn a_picture_the_console_refuses_is_logged_where_the_operator_sees_it() {
        let mut session = console(false);
        let _ = said();
        session
            .term_mut()
            .terminal
            .input(b"\x1b_Ga=T,f=100,i=1,q=2;iVBORw0KGgo=\x1b\\");
        assert_eq!(session.term_mut().terminal.take_replies(), b"");
        session.log_picture_notes("main", 3);
        assert_eq!(
            said(),
            [(
                log::Level::Info,
                "head main: console 3: kitty graphics: no image helper reads a kitty \
                 picture's file, PNG or zlib payload"
                    .to_owned()
            )]
        );
    }

    // A session that ends with a request out drops it with no reply:
    // the helper did not fail, so nothing reaches the log, where a
    // handed-back FAILED would log "the image helper fails" at info.
    #[test]
    fn a_session_that_ends_with_a_request_out_logs_nothing() {
        let mut session = console(true);
        session
            .term_mut()
            .terminal
            .input(b"\x1b_Ga=t,f=100,i=1,q=2;iVBORw0KGgo=\x1b\\");
        let request = session.term_mut().terminal.take_image_request();
        assert!(request.is_some(), "a request is out");
        let mut pictures = Pictures::<()> {
            out: request.map(|r| (r, now())),
            ..Pictures::default()
        };
        let _ = said();
        pictures.end_session(&mut session);
        assert!(!session.term().terminal.image_request_pending());
        session.log_picture_notes("main", 3);
        assert_eq!(said(), []);
    }

    // The login picture crosses as a value, and the session places it as
    // the console's store allows: a store with room takes it, and one
    // too small takes nothing and keeps the cursor where it was.
    #[test]
    fn the_login_picture_is_placed_where_the_store_has_room() {
        let made = vtium_image::login::place(
            &vtium_image::login::Fitting {
                form: vtium_image::login::Form {
                    fit: vtium_image::login::Fit::Banner,
                    rows: None,
                    position: None,
                    scale: vtium_image::login::SCALE_FULL,
                },
                geometry: vtium_image::login::Geometry {
                    display: (64, 64),
                    cell: (8, 16),
                    grid: (8, 4),
                    origin: (0, 0),
                },
            },
            (16, 16),
        )
        .and_then(|spot| {
            let pixels = vec![0xff00_00ff_u32; 256];
            spot.made((16, 16), pixels, true)
        })
        .expect("a banner of 16×16");
        let mut pictures = Pictures::<()>::default();
        let mut roomy = console(false);
        roomy
            .term_mut()
            .terminal
            .screen_mut()
            .set_image_cell(8, 16)
            .expect("cell");
        assert!(pictures.input(&mut roomy, PictureInput::LoginPicture(&made)));
        let screen = roomy.term().terminal.screen();
        assert_eq!(screen.images().placement_count(), 1);
        assert_eq!(
            screen.cursor(),
            (0, 1),
            "the prompt starts below the banner"
        );
        let mut small = console(false);
        small
            .term_mut()
            .terminal
            .screen_mut()
            .set_image_cell(8, 16)
            .expect("cell");
        small.term_mut().terminal.screen_mut().set_image_limit(16);
        assert!(!pictures.input(&mut small, PictureInput::LoginPicture(&made)));
        let screen = small.term().terminal.screen();
        assert_eq!(screen.images().placement_count(), 0);
        assert_eq!(screen.cursor(), (0, 0), "the cursor stays");
    }
}
