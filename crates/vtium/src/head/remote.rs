//! The compositor's side of a console whose session runs in a session
//! process of its own: the socket to that process, the screen file it
//! writes, the compositor's mirror of its screen, its pictures as the
//! compositor copied them, and what it asked for.
//!
//! A [`Remote`] answers the head as the console's [`Local`](crate::term::Local) does in a
//! vtium that runs as one process. The head takes the same requests
//! from it, gives it the same answers, inputs and settings, and draws
//! from the snapshot its mirror builds. The values cross the socket as
//! the session protocol's messages instead of by method calls.
//!
//! Everything a session process sends is untrusted. A session process
//! that crafted output has taken over may send anything, so the remote
//! checks each message before it acts on it, beyond the protocol's own
//! checks of each field:
//!
//! - a screen file is laid out for the grid the compositor set last, and
//!   carries its seals;
//! - a frame comes after a screen file, fits it, and answers no more
//!   keys than the compositor sent; the mirror checks every row;
//! - a picture fits the console's budget, its memory file is sealed and
//!   holds exactly its pixels;
//! - a text is sealed, holds its bytes and is UTF-8, and a copied text
//!   answers a copy the compositor asked for, a link's address within
//!   the bound of one;
//! - a picture the session drops is one the compositor holds.
//!
//! A message that fails a check changes nothing. A refused picture or
//! copy shows a notice, and so does a paste too large to send, since the
//! person who asked for each sees nothing happen otherwise. The other
//! refusals go to the journal.
//!
//! When the broker starts the console's session process again, the
//! remote takes the new socket, empties the mirror, and sends the new
//! process everything the compositor sent the old one that sets its
//! state: the settings, the font's name and trial, the picture offer,
//! the rows above, the display's size, the grid, focus, whether the
//! console shows and the cell under the pointer.
//!
//! The compositor keeps a copy of each picture's pixels on its own heap,
//! as the session process keeps one in its store, so a console's
//! pictures take their memory twice under the split.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": what crosses each way, and the compositor's checks of every message.
//! - ADR-1400 D4, "When the drawer dies": a session process that dies loses only its console's screen, and its new process starts with an empty one.
//! - ADR-1400 D4, the note of 2026-12-02 on the protocol's bounds: a picture's 512 MiB and a copy's or a paste's 16 MiB, each refusal with a notice.
//! - ADR-1400 D4, the later notes of 2026-12-02 on the compositor's messages and on the input: what the compositor sends, and the `Answered` that ends a request.

use std::collections::VecDeque;
use std::io;
use std::os::fd::{AsFd, OwnedFd};

use vtium_session_protocol::{self as protocol, FromSession, Got, Link, Refusal, ToSession};
use vtium_term::{BlankRequest, BlankTimeout, FontRequest, GridRequest, Key, LinkId, Mods};

use super::mirror::{Mirror, ScreenFile};
use super::words;
use crate::notice;
use crate::term::requests::{Answer, Kind, Request};
use crate::term::{Copy, Hints, Input, Recolor, Report, Select, Settings};

/// The most messages one [`Remote::read`] takes, so that a session
/// process that sends without pause cannot hold the compositor's loop.
/// The rest wait on the socket for the next read.
pub const READ_MAX: usize = 64;

/// The most copies that wait for their answer. A copy past it drops the
/// oldest, whose answer the remote then refuses.
const COPIES_MAX: usize = 16;

/// The compositor's side of one console's session process.
pub struct Remote {
    link: Link,
    /// The newest screen file, once the session process sent one for the
    /// grid the compositor set.
    screen: Option<ScreenFile>,
    mirror: Mirror,
    #[cfg(feature = "images")]
    pictures: Held,
    asked: Asks,
    /// The copies sent that wait for their answer: each one's id and what
    /// it asked for.
    copies: VecDeque<(u32, protocol::CopyWhat)>,
    /// The answers to copies, in the order they came.
    copied: VecDeque<Copied>,
    next_copy: u32,
    /// The keys sent the session process, which no frame may answer more
    /// of.
    keys: u64,
    /// The keys the newest frame answers.
    answered: u64,
    /// The link under the pointer in the newest frame, by the number the
    /// rows' link tables give it.
    hovered: Option<u16>,
    /// What the newest frame says of the program's modes.
    modes: Modes,
    /// A frame came since the last `Drawn`.
    undrawn: bool,
    /// A frame that ends a synchronized update came, and no pass of
    /// drawing has taken that end yet ([`Remote::take_frame_end`]).
    frame_end: bool,
    /// A frame that ends a synchronized update came, and no `Drawn` has
    /// said yet that no display owes it: the session process takes none
    /// of its program's output meanwhile.
    ending: bool,
    /// A display owes the finished frame of a synchronized update.
    owed: bool,
    /// What the compositor sent that sets the session's state, which a
    /// new session process is sent again.
    sent: Sent,
    notices: Vec<&'static str>,
    /// The session process closed its socket.
    closed: bool,
}

/// What the session process asked for that the head has not taken yet,
/// one of each kind, the newest kept, as a session's terminal keeps
/// them; and which asks wait for their `Answered`.
#[derive(Default)]
struct Asks {
    bell: bool,
    clipboard: Option<Vec<u8>>,
    font: Option<FontRequest>,
    /// The vtium.conf text of the look that OSC 50's `trial:look:` asked
    /// to try.
    look: Option<String>,
    grid: Option<GridRequest>,
    display: Option<vtium_term::DisplayRequest>,
    blank: Option<BlankRequest>,
    image_helper: bool,
    /// The kinds the head took, whose `Answered` the session process
    /// waits for: sent at the turn's end, after the messages that carried
    /// them out.
    owed: Vec<protocol::Asked>,
    /// A grid request was taken and its `Answered` not yet sent.
    grid_out: bool,
    /// The text area whose search waits for the font helper.
    grid_waits: Option<GridRequest>,
    /// The replies are held.
    replies_held: bool,
}

/// What the compositor sent last that sets the session's state.
#[derive(Default)]
struct Sent {
    settings: Option<protocol::Settings>,
    font_name: Option<String>,
    /// The live trial's font and size; `None` when no trial runs.
    trial: Option<(String, Option<u32>)>,
    /// How the last trial of a look that the console asked for went, and
    /// the look's name; `None` before one was asked for.
    outcome: Option<(vtium_term::TrialOutcome, String)>,
    #[cfg(feature = "images")]
    offer: Option<protocol::Offer>,
    reach: u16,
    display: Option<(u32, u32)>,
    /// The cell a size in pixels gave, until a grid goes with it.
    cell: (u32, u32),
    size: Option<protocol::Grid>,
    focus: Option<bool>,
    shown: Option<bool>,
    /// The cell under the pointer and Ctrl, as the head last sent them.
    hover: Option<protocol::Hover>,
    overlay: Option<(usize, String)>,
}

/// What the newest frame says of the program's modes, which the
/// compositor decides its own gestures by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modes {
    /// The alternate screen shows.
    pub alternate: bool,
    /// The pointer events the program asked to be reported.
    pub tracking: vtium_term::MouseTracking,
    /// The program asked that Shift reach its mouse reports.
    pub captures_shift: bool,
    /// The length of each phase of the cursor's blink that the program
    /// set with `CSI 16 ; n ]`, in milliseconds, or none.
    pub cursor_blink_ms: Option<u16>,
}

/// The answer to a copy: what it asked for and the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copied {
    pub id: u32,
    pub what: protocol::CopyWhat,
    pub text: String,
}

/// What one [`Remote::read`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Read {
    /// The frames the mirror took, each of which the displays draw.
    pub frames: usize,
    /// The messages refused, for the protocol's checks or the remote's.
    pub refused: usize,
    /// More messages may wait: the read stopped at [`READ_MAX`].
    pub more: bool,
    /// The session process closed its socket.
    pub closed: bool,
}

/// Why the remote refused a message, for the journal.
type Why = String;

impl Remote {
    /// The compositor's side of a session process on `link`, with an
    /// empty screen until its first screen file.
    pub fn new(link: Link) -> Remote {
        Remote {
            link,
            screen: None,
            mirror: Mirror::new(protocol::Layout { cols: 1, rows: 1 }),
            #[cfg(feature = "images")]
            pictures: Held::default(),
            asked: Asks::default(),
            copies: VecDeque::new(),
            copied: VecDeque::new(),
            next_copy: 1,
            keys: 0,
            answered: 0,
            hovered: None,
            modes: Modes::default(),
            undrawn: false,
            frame_end: false,
            ending: false,
            owed: false,
            sent: Sent::default(),
            notices: Vec::new(),
            closed: false,
        }
    }

    /// The broker started the console's session process again, on
    /// `link`. Everything the old process sent is dropped: its screen,
    /// its pictures, its asks and the copies it did not answer. The
    /// mirror shows an empty screen of the console's grid, and the new
    /// process is sent the state the compositor set.
    pub fn restart(&mut self, link: Link) {
        let layout = self
            .sent
            .size
            .map_or(protocol::Layout { cols: 1, rows: 1 }, |g| {
                protocol::Layout {
                    cols: g.cols,
                    rows: g.rows,
                }
            });
        self.link = link;
        self.screen = None;
        self.new_mirror(layout);
        #[cfg(feature = "images")]
        {
            self.pictures = Held::default();
        }
        self.asked = Asks::default();
        self.copies.clear();
        self.copied.clear();
        self.keys = 0;
        self.answered = 0;
        self.hovered = None;
        self.modes = Modes::default();
        self.undrawn = false;
        self.frame_end = false;
        self.ending = false;
        self.owed = false;
        self.closed = false;
        self.send_state();
    }

    /// Sends the session process everything in [`Sent`], in the order a
    /// session's start sends it: the settings, the font's name and trial,
    /// the picture offer, the rows above, the display's size before the
    /// grid it goes with, then focus and whether the console shows, and
    /// the cell under the pointer, so the new process names the link
    /// there.
    fn send_state(&mut self) {
        if let Some(record) = self.sent.settings.clone() {
            self.send_settings(&record, Recolor::Now);
        }
        if let Some(name) = self.sent.font_name.clone() {
            self.send_text(ToSession::FontName { bytes: len(&name) }, name.as_bytes());
        }
        if let Some((name, points)) = self.sent.trial.clone() {
            self.send_text(
                ToSession::Trial {
                    bytes: len(&name),
                    points,
                },
                name.as_bytes(),
            );
        }
        if let Some((outcome, name)) = self.sent.outcome.clone() {
            self.send_outcome(outcome, &name);
        }
        #[cfg(feature = "images")]
        if let Some(offer) = self.sent.offer {
            self.send(&ToSession::Offer(offer));
        }
        if self.sent.reach != 0 {
            self.send(&ToSession::Reach {
                above: self.sent.reach,
            });
        }
        if let Some((width, height)) = self.sent.display {
            self.send(&ToSession::DisplaySize { width, height });
        }
        if let Some(grid) = self.sent.size {
            self.send(&ToSession::Size(grid));
        }
        if let Some(focus) = self.sent.focus {
            self.send(&ToSession::Focus(focus));
        }
        if let Some(shown) = self.sent.shown {
            self.send(&ToSession::Shown(shown));
        }
        if let Some(hover) = self.sent.hover {
            self.send(&ToSession::Hover(hover));
        }
    }

    /// An empty mirror for `layout`, which keeps the rows above the
    /// displays ask for and the compositor's overlay row. The mirror
    /// starts again on its own damage clock, so every display that drew
    /// the old screen reads each position as changed and draws the new
    /// screen whole.
    fn new_mirror(&mut self, layout: protocol::Layout) {
        self.mirror.start_again(layout);
        #[cfg(feature = "scroll-pan")]
        self.mirror.ask_rows_above(usize::from(self.sent.reach));
        self.mirror.set_overlay(self.sent.overlay.clone());
    }

    /// The compositor's copy of the console's screen.
    pub fn mirror(&mut self) -> &mut Mirror {
        &mut self.mirror
    }

    /// The compositor's copy of the console's screen, to read.
    pub fn screen(&self) -> &Mirror {
        &self.mirror
    }

    /// What the newest frame says of the program's modes.
    pub fn modes(&self) -> Modes {
        self.modes
    }

    /// The socket to the session process, which the loop watches.
    pub fn socket(&self) -> std::os::fd::BorrowedFd<'_> {
        self.link.as_fd()
    }

    /// Whether the session process asked for setBackground or
    /// setForeground, and the head has not taken it yet.
    pub fn display_requested(&self) -> bool {
        self.asked.display.is_some()
    }

    /// The keys the newest frame answers.
    pub fn answered(&self) -> u64 {
        self.answered
    }

    /// The number of the link under the pointer in the newest frame, by
    /// which a copy names it.
    pub fn hovered(&self) -> Option<u16> {
        self.hovered
    }

    /// The notices the remote's refusals show, each once.
    pub fn take_notices(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.notices)
    }

    /// Whether the session process closed its socket.
    pub fn closed(&self) -> bool {
        self.closed
    }
}

/// Reading what the session process sent.
impl Remote {
    /// Takes up to [`READ_MAX`] messages that wait on the socket, each
    /// checked, and says how many frames the mirror took.
    pub fn read(&mut self) -> Read {
        let mut read = Read::default();
        for _ in 0..READ_MAX {
            match self.link.next_from_session() {
                Ok(Got::Nothing) => return read,
                Ok(Got::Closed) => {
                    self.closed = true;
                    read.closed = true;
                    return read;
                }
                Err(e) => {
                    if ended(&e) {
                        log::debug!(target: "session", "a console's session process has ended, so vtium stops reading it: {e}");
                    } else {
                        words::cannot_read_consoles_session(&e, crate::log_to::warn("session"));
                    }
                    self.closed = true;
                    read.closed = true;
                    return read;
                }
                // the descriptors that came with it close as it drops
                Ok(Got::Message(Err(refused))) => {
                    read.refused = read.refused.saturating_add(1);
                    self.refused(refused.why);
                }
                Ok(Got::Message(Ok((message, fd)))) => {
                    let frame = matches!(message, FromSession::Frame(_));
                    match self.take(message, fd) {
                        Ok(()) if frame => read.frames = read.frames.saturating_add(1),
                        Ok(()) => {}
                        Err(why) => {
                            read.refused = read.refused.saturating_add(1);
                            words::ignores_message_consoles_session(
                                &why,
                                crate::log_to::warn("session"),
                            )
                        }
                    }
                }
            }
        }
        read.more = true;
        read
    }

    /// A message the protocol's reader refused. A picture or a copied
    /// text too large for the protocol shows its notice.
    fn refused(&mut self, why: Refusal) {
        words::ignores_message_consoles_session(why, crate::log_to::warn("session"));
        match why {
            Refusal::Field(words::PICTURE_SIZE | words::PICTURE_WIDTH | words::PICTURE_HEIGHT) => {
                self.notices.push(notice::words::PICTURE_TOO_LARGE);
            }
            // only a copy's text reaches 16 MiB, and its answer is lost
            Refusal::Field(words::TEXT_BYTES) if !self.copies.is_empty() => {
                self.copies.pop_front();
                self.notices.push(notice::words::COPY_TOO_LARGE);
            }
            _ => {}
        }
    }

    /// Acts on `message`, which came with `fd` when its kind carries one,
    /// once it passes the remote's checks.
    fn take(&mut self, message: FromSession, fd: Option<OwnedFd>) -> Result<(), Why> {
        match message {
            FromSession::Screen { layout } => self.take_screen(layout, fd),
            FromSession::Frame(frame) => self.take_frame(&frame),
            FromSession::Picture { id, width, height } => self.take_picture(id, width, height, fd),
            FromSession::PictureGone { id } => self.drop_picture(id),
            FromSession::Bell => {
                self.asked.bell = true;
                Ok(())
            }
            FromSession::Text { kind, bytes } => self.take_text(kind, bytes, fd),
            FromSession::Resize { cols, rows } => {
                self.asked.grid = Some(GridRequest {
                    rows: extent(rows),
                    cols: extent(cols),
                });
                Ok(())
            }
            FromSession::Blank(blank) => {
                self.asked.blank = Some(BlankRequest {
                    timeout: blank.timeout.map(|t| match t {
                        None => BlankTimeout::Configured,
                        Some(minutes) => BlankTimeout::Minutes(minutes),
                    }),
                    wake: blank.wake,
                });
                Ok(())
            }
            FromSession::Display(display) => {
                self.asked.display = Some(match display {
                    protocol::DisplayRequest::Background => vtium_term::DisplayRequest::Background,
                    protocol::DisplayRequest::Foreground => vtium_term::DisplayRequest::Foreground,
                });
                Ok(())
            }
            FromSession::ImageHelper => {
                self.asked.image_helper = true;
                Ok(())
            }
        }
    }

    /// A new screen file, which must be laid out for the grid the
    /// compositor set last. The mirror starts again for it, every
    /// position changed, and the frames that follow read it.
    fn take_screen(&mut self, layout: protocol::Layout, fd: Option<OwnedFd>) -> Result<(), Why> {
        let set = self.sent.size.map(|g| (g.cols, g.rows));
        if set != Some((layout.cols, layout.rows)) {
            return Err(words::screen_file_laid_out(layout.cols, layout.rows));
        }
        let fd = fd.ok_or(words::SCREEN_FILE_CAME_WITHOUT)?;
        let file = ScreenFile::open(fd, layout).map_err(words::screen_file)?;
        self.screen = Some(file);
        self.new_mirror(layout);
        Ok(())
    }

    /// A frame: the mirror copies its rows out of the newest screen file,
    /// checks every part and takes it whole, or keeps the frame before.
    /// Either way the session process may write its file again at the
    /// turn's end, since the rows were read.
    fn take_frame(&mut self, frame: &protocol::Frame) -> Result<(), Why> {
        self.undrawn = true;
        let screen = self.screen.as_ref().ok_or(words::FRAME_CAME_BEFORE_ANY)?;
        if !frame.answers(self.keys) {
            return Err(words::frame_answers_keys_sent(frame.answered, self.keys));
        }
        self.mirror
            .read(
                screen,
                frame,
                #[cfg(feature = "images")]
                &self.pictures,
            )
            .map_err(words::a_frame)?;
        self.answered = frame.answered;
        self.hovered = frame.hovered;
        self.frame_end |= frame.ended;
        self.ending |= frame.ended;
        self.modes = Modes {
            alternate: frame.alternate,
            tracking: tracking_from(frame.tracking),
            captures_shift: frame.captures_shift,
            cursor_blink_ms: frame.cursor_blink_ms,
        };
        Ok(())
    }

    #[cfg(not(feature = "images"))]
    fn take_picture(&mut self, _: u32, _: u32, _: u32, _: Option<OwnedFd>) -> Result<(), Why> {
        Err(words::SHOWS_PICTURES.to_owned())
    }

    /// A picture's pixels: within the console's budget, then copied out
    /// of a sealed memory file that holds exactly them. A picture of an id
    /// the compositor holds replaces it. A refused picture shows a notice.
    #[cfg(feature = "images")]
    fn take_picture(
        &mut self,
        id: u32,
        width: u32,
        height: u32,
        fd: Option<OwnedFd>,
    ) -> Result<(), Why> {
        let bytes = u64::from(width)
            .saturating_mul(u64::from(height))
            .saturating_mul(4);
        let limit = self.sent.offer.map_or(0, |o| o.limit);
        if self.pictures.bytes_without(id).saturating_add(bytes) > limit {
            self.notices.push(notice::words::PICTURE_OVER_BUDGET);
            return Err(words::picture_bytes_past_consoles(bytes, limit));
        }
        let pixels = fd
            .ok_or(Refusal::Descriptors(0))
            .and_then(|fd| protocol::read_sealed(fd, bytes))
            .map_err(|r| {
                self.notices.push(notice::words::PICTURE_REFUSED);
                words::a_picture(r)
            })?;
        self.pictures.add(id, width, height, &pixels);
        Ok(())
    }

    #[cfg(not(feature = "images"))]
    fn drop_picture(&mut self, _: u32) -> Result<(), Why> {
        Err(words::HOLDS_PICTURES.to_owned())
    }

    #[cfg(feature = "images")]
    fn drop_picture(&mut self, id: u32) -> Result<(), Why> {
        match self.pictures.remove(id) {
            true => Ok(()),
            false => Err(words::picture_one_holds(id)),
        }
    }

    /// A text: the clipboard's, a font's name or a copy's answer, read out
    /// of its sealed memory file and checked as UTF-8.
    fn take_text(
        &mut self,
        kind: protocol::TextKind,
        bytes: u32,
        fd: Option<OwnedFd>,
    ) -> Result<(), Why> {
        let read = match (bytes, fd) {
            (0, _) => Ok(Vec::new()),
            (_, None) => Err(Refusal::Descriptors(0)),
            (n, Some(fd)) => protocol::read_sealed(fd, u64::from(n)),
        };
        let text = read
            .map_err(words::a_text)
            .and_then(|b| String::from_utf8(b).map_err(|_| words::TEXT_UTF.to_owned()));
        match kind {
            protocol::TextKind::Clipboard => {
                self.asked.clipboard = Some(text?.into_bytes());
            }
            protocol::TextKind::Font(trial) => {
                self.asked.font = Some(FontRequest {
                    name: text?,
                    trial: trial.map(|t| match t {
                        protocol::FontTrial::Start { points } => {
                            vtium_term::FontTrial::Start { points }
                        }
                        protocol::FontTrial::Keep => vtium_term::FontTrial::Keep,
                        protocol::FontTrial::Back => vtium_term::FontTrial::Back,
                    }),
                });
            }
            protocol::TextKind::Copied(id) => self.take_copy_answer(id, bytes, text)?,
            protocol::TextKind::Look => self.asked.look = Some(text?),
        }
        Ok(())
    }

    /// The answer to the copy `id`, which must be one that waits. A link's
    /// address holds at most the bytes of one. A refused answer shows a
    /// notice, since nothing was copied.
    fn take_copy_answer(
        &mut self,
        id: u32,
        bytes: u32,
        text: Result<String, Why>,
    ) -> Result<(), Why> {
        let at = self
            .copies
            .iter()
            .position(|(c, _)| *c == id)
            .ok_or_else(|| words::copy_one_asked(id))?;
        let (_, what) = self.copies.remove(at).ok_or(words::COPY_WAITS_MORE)?;
        let link = matches!(what, protocol::CopyWhat::Link(_));
        if link && bytes > protocol::ADDRESS_BYTES_MAX {
            self.notices.push(notice::words::COPY_REFUSED);
            return Err(words::links_address_bytes(bytes));
        }
        let text = text.inspect_err(|_| self.notices.push(notice::words::COPY_REFUSED))?;
        self.copied.push_back(Copied { id, what, text });
        Ok(())
    }
}

/// What the session process asks of the compositor, and the answers.
impl Remote {
    /// Takes the session's request of `kind`, as [`Local::request`]
    /// does: while the console is hidden a kind that waits until it is
    /// shown gives nothing and stays. A font, grid or display request the
    /// head takes is owed its `Answered`, which [`Remote::turn_end`]
    /// sends.
    ///
    /// [`Local::request`]: crate::term::Local::request
    pub fn request(&mut self, kind: Kind, shown: bool) -> Option<Request> {
        if !shown && kind.waits_until_shown() {
            return None;
        }
        let asked = &mut self.asked;
        let (request, owes) = match kind {
            Kind::Bell => (
                std::mem::take(&mut asked.bell).then_some(Request::Bell),
                None,
            ),
            Kind::Clipboard => (asked.clipboard.take().map(Request::Clipboard), None),
            // the trial of a look waits for its `Answered` as a font does,
            // so a `trial:?` after it reads the trial it started
            Kind::Font => (
                asked
                    .font
                    .take()
                    .map(Request::Font)
                    .or_else(|| asked.look.take().map(Request::Look)),
                Some(protocol::Asked::Font),
            ),
            Kind::Grid => (
                asked.grid.take().map(Request::Grid),
                Some(protocol::Asked::Grid),
            ),
            Kind::Display => (
                asked.display.take().map(Request::Display),
                Some(protocol::Asked::Display),
            ),
            Kind::Blank => (asked.blank.take().map(Request::Blank), None),
        };
        if let (Some(_), Some(owes)) = (&request, owes) {
            asked.owe(owes);
            asked.grid_out |= owes == protocol::Asked::Grid;
        }
        request
    }

    /// Takes the session's ask for an image helper.
    pub fn take_image_helper_ask(&mut self) -> bool {
        std::mem::take(&mut self.asked.image_helper)
    }

    /// Takes the compositor's `answer`, as [`Local::answer`] does, as the
    /// message the session process acts on.
    ///
    /// [`Local::answer`]: crate::term::Local::answer
    pub fn answer(&mut self, answer: Answer<'_>) {
        match answer {
            Answer::HoldReplies => {
                self.asked.replies_held = true;
                self.send(&ToSession::HoldReplies(true));
            }
            Answer::SendHeldReplies => {
                if std::mem::take(&mut self.asked.replies_held) {
                    self.send(&ToSession::HoldReplies(false));
                }
            }
            Answer::Trial { name, points } => {
                self.sent.trial = Some((name.to_owned(), points));
                let message = ToSession::Trial {
                    bytes: len(name),
                    points,
                };
                self.send_text(message, name.as_bytes());
            }
            Answer::NoTrial => {
                self.sent.trial = None;
                self.send(&ToSession::Trial {
                    bytes: 0,
                    points: None,
                });
            }
            Answer::TrialOutcome { outcome, name } => {
                self.sent.outcome = Some((outcome, name.to_owned()));
                self.send_outcome(outcome, name);
            }
            Answer::FontName(name) => {
                self.sent.font_name = Some(name.to_owned());
                self.send_text(ToSession::FontName { bytes: len(name) }, name.as_bytes());
            }
            Answer::GridWaits(request) => {
                self.asked.grid_waits = Some(request);
                self.asked.owed.retain(|a| *a != protocol::Asked::Grid);
            }
            Answer::GridDone => {
                self.asked.grid_waits = None;
                if self.asked.grid_out {
                    self.asked.owe(protocol::Asked::Grid);
                }
            }
        }
    }

    /// Whether the session holds its replies ([`Answer::HoldReplies`]).
    pub fn replies_held(&self) -> bool {
        self.asked.replies_held
    }

    /// The text area whose search waits ([`Answer::GridWaits`]).
    pub fn grid_waits(&self) -> Option<GridRequest> {
        self.asked.grid_waits
    }

    /// Whether a frame that ends a synchronized update came since the
    /// last pass of drawing took one, as [`Present::take_frame_end`]
    /// says of a session in this process. Reading it ends it.
    ///
    /// [`Present::take_frame_end`]: crate::term::Present::take_frame_end
    pub fn take_frame_end(&mut self) -> bool {
        std::mem::take(&mut self.frame_end)
    }

    /// Ends the compositor's turn for the console: sends the `Answered`
    /// owed for each request the head carried out, after the messages that
    /// carried it out, and `Drawn` once a frame was read since the last,
    /// or once no display owes a synchronized update's frame any more.
    /// `owed` says whether a display still owes one. Only a frame that
    /// this session process sent to end an update is owed, so a frame
    /// the displays owe from before the process started again, or from
    /// the console's terminal in this process, holds nothing back.
    pub fn turn_end(&mut self, owed: bool) {
        for asked in std::mem::take(&mut self.asked.owed) {
            if asked == protocol::Asked::Grid {
                self.asked.grid_out = false;
            }
            self.send(&ToSession::Answered(asked));
        }
        let owed = owed && self.ending;
        let fell = self.owed && !owed;
        self.owed = owed;
        if std::mem::take(&mut self.undrawn) || fell {
            self.send(&ToSession::Drawn { owed });
            self.ending = owed;
        }
    }
}

impl Asks {
    fn owe(&mut self, asked: protocol::Asked) {
        if !self.owed.contains(&asked) {
            self.owed.push(asked);
        }
    }
}

/// What the compositor sends the session process.
impl Remote {
    /// Takes `input` from the compositor, as [`Local::input`] does, as
    /// the message the session process acts on. The answer is the
    /// session's to give, and comes back in later frames, so this gives
    /// the default one. A paste too large for the protocol is not sent,
    /// and shows a notice.
    ///
    /// [`Local::input`]: crate::term::Local::input
    pub fn input(&mut self, input: Input<'_>) -> crate::term::Answer {
        match input {
            Input::Key(key) => {
                self.keys = self.keys.saturating_add(1);
                self.send(&ToSession::Key(key_to(key)));
            }
            Input::Paste(bytes) => self.paste(bytes),
            Input::Focus(focus) => {
                self.sent.focus = Some(focus);
                self.send(&ToSession::Focus(focus));
            }
            Input::Shown(shown) => {
                self.sent.shown = Some(shown);
                self.send(&ToSession::Shown(shown));
            }
            Input::Size { cell, display } => {
                self.sent.cell = cell;
                let wide = u32::from(protocol::COLUMNS_MAX).saturating_mul(protocol::CELL_MAX);
                let tall = u32::from(protocol::ROWS_MAX).saturating_mul(protocol::CELL_MAX);
                let (width, height) = (display.0.clamp(1, wide), display.1.clamp(1, tall));
                self.sent.display = Some((width, height));
                self.send(&ToSession::DisplaySize { width, height });
            }
            Input::Resize { cols, rows } => {
                let grid = protocol::Grid {
                    cols: n16(cols).clamp(1, protocol::COLUMNS_MAX),
                    rows: n16(rows).clamp(1, protocol::ROWS_MAX),
                    cell_width: self.sent.cell.0.clamp(1, protocol::CELL_MAX),
                    cell_height: self.sent.cell.1.clamp(1, protocol::CELL_MAX),
                };
                self.sent.size = Some(grid);
                self.send(&ToSession::Size(grid));
            }
            Input::Reset => self.send(&ToSession::Reset),
            Input::Report(report) => self.send(&ToSession::Pointer(pointer_to(&report))),
            Input::Hover { at, ctrl } => {
                let at = at.map(|(c, r)| (n16(c), n16(r)));
                let hover = protocol::Hover { at, ctrl };
                self.sent.hover = Some(hover);
                self.send(&ToSession::Hover(hover));
            }
            Input::Select(select) => self.send(&ToSession::Select(select_to(select))),
            Input::Wheel { up, lines } => self.send(&ToSession::Wheel {
                lines: lines_to(up, lines),
            }),
            Input::Scroll { up, lines } => self.send(&ToSession::ScrollView {
                lines: lines_to(up, lines),
            }),
            Input::Prompt { up } => self.send(&ToSession::Prompt { up }),
            Input::Hints(hints) => {
                let step = match hints {
                    Hints::Start => Some(protocol::HintStep::Start),
                    Hints::Show(typed) => {
                        protocol::Letters::new(typed).map(protocol::HintStep::Show)
                    }
                    Hints::End => Some(protocol::HintStep::End),
                };
                match step {
                    Some(step) => self.send(&ToSession::Hints(step)),
                    None => {
                        log::debug!(target: "session", "vtium sends no hint letters it cannot label: {hints:?}")
                    }
                }
            }
            Input::Note(note) => {
                let text = note.unwrap_or_default();
                let text = cut(&text, protocol::NOTE_BYTES_MAX);
                self.send_text(ToSession::Note { bytes: len(text) }, text.as_bytes());
            }
        }
        crate::term::Answer::default()
    }

    /// Sends a paste, or shows that it is too large to send.
    fn paste(&mut self, bytes: &[u8]) {
        let max = usize::try_from(protocol::PASTE_BYTES_MAX).unwrap_or(usize::MAX);
        if bytes.len() > max {
            self.notices.push(notice::words::PASTE_TOO_LARGE);
            words::pastes_nothing_bytes_past(bytes.len(), crate::log_to::warn("session"));
            return;
        }
        let n = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        self.send_text(ToSession::Paste { bytes: n }, bytes);
    }

    /// Asks the session process to copy `what`, and gives the copy's id,
    /// under which [`Remote::take_copied`] gives the answer. A link the
    /// rows cannot number, or a link at a cell while no link is hovered,
    /// asks nothing.
    pub fn copy(&mut self, what: Copy) -> Option<u32> {
        let what = match what {
            Copy::Selection => protocol::CopyWhat::Selection,
            Copy::Link(link) => protocol::CopyWhat::Link(link_to(link)?),
            // the newest frame names the link under the pointer
            Copy::LinkAt(..) => protocol::CopyWhat::Link(self.hovered?),
        };
        let id = self.next_copy;
        // ids are never 0, and wrap only after 2^32 copies
        self.next_copy = id.checked_add(1).unwrap_or(1);
        if self.copies.len() >= COPIES_MAX {
            self.copies.pop_front();
        }
        self.copies.push_back((id, what));
        self.send(&ToSession::Copy { id, what });
        Some(id)
    }

    /// The next answer to a copy, in the order they came.
    pub fn take_copied(&mut self) -> Option<Copied> {
        self.copied.pop_front()
    }

    /// Takes `settings`, as [`Local`]'s does, as one sealed record. The
    /// record is kept for a new session process.
    ///
    /// [`Local`]: crate::term::Local
    pub(crate) fn take_settings(&mut self, settings: &Settings, recolor: Recolor) {
        let record = record(settings);
        self.send_settings(&record, recolor);
        self.sent.settings = Some(record);
    }

    fn send_settings(&mut self, record: &protocol::Settings, recolor: Recolor) {
        let bytes = record.encode();
        let message = ToSession::Settings {
            bytes: u32::try_from(bytes.len()).unwrap_or(u32::MAX),
            recolor: match recolor {
                Recolor::Now => protocol::Recolor::Now,
                Recolor::Later => protocol::Recolor::Later,
            },
        };
        self.send_text(message, &bytes);
    }

    /// The rows above the screen the displays ask each frame to hold.
    pub fn reach(&mut self, above: usize) {
        let above = n16(above).min(protocol::ROWS_MAX);
        if above == self.sent.reach {
            return;
        }
        self.sent.reach = above;
        #[cfg(feature = "scroll-pan")]
        self.mirror.ask_rows_above(usize::from(above));
        self.send(&ToSession::Reach { above });
    }

    /// Shows `overlay`, a row and its text, over the screen, or none.
    pub fn set_overlay(&mut self, overlay: Option<(usize, String)>) {
        self.sent.overlay.clone_from(&overlay);
        self.mirror.set_overlay(overlay);
    }

    /// The overlay row the screen shows, and its text.
    pub fn overlay(&self) -> Option<&(usize, String)> {
        self.sent.overlay.as_ref()
    }

    /// What the head's displays allow the console's pictures, and the
    /// budget the remote holds their copies to.
    /// The head gives it at each image turn, and only an offer that
    /// differs from the last crosses.
    #[cfg(feature = "images")]
    pub fn offer(&mut self, offer: &crate::term::Offer) {
        let offer = protocol::Offer {
            limit: offer.limit.min(protocol::IMAGE_BUDGET_MAX),
            sixel: offer.switches.sixel,
            kitty: offer.switches.kitty,
            cell_width: offer.cell.0.clamp(1, protocol::CELL_MAX),
            cell_height: offer.cell.1.clamp(1, protocol::CELL_MAX),
        };
        if self.sent.offer == Some(offer) {
            return;
        }
        self.sent.offer = Some(offer);
        self.send(&ToSession::Offer(offer));
    }

    /// The budget of the console's pictures, as the newest offer gives
    /// it: 0 before any.
    #[cfg(feature = "images")]
    pub fn budget(&self) -> u64 {
        self.sent.offer.map_or(0, |o| o.limit)
    }

    /// Hands the session process the socket of the image helper the
    /// broker started for it, and whether the helper may read a file that
    /// a picture names (`files`), or says that none started.
    #[cfg(feature = "images")]
    pub fn image_helper(&mut self, socket: Option<OwnedFd>, files: bool) {
        let message = ToSession::ImageHelper {
            started: socket.is_some(),
            files: files && socket.is_some(),
        };
        self.send_with(&message, socket.as_ref().map(AsFd::as_fd));
    }

    /// Gives the session process the login picture, to place before its
    /// program starts.
    #[cfg(feature = "images")]
    pub fn login_picture(&mut self, made: &vtium_image::login::Made) {
        let picture = protocol::LoginPicture {
            width: made.width,
            height: made.height,
            opaque: made.opaque,
            col: w16(made.place.col).min(protocol::COLUMNS_MAX.saturating_sub(1)),
            row: w16(made.place.row).min(protocol::ROWS_MAX.saturating_sub(1)),
            cols: w16(made.place.cols).min(protocol::COLUMNS_MAX),
            rows: w16(made.place.rows).min(protocol::ROWS_MAX),
            prompt_row: made
                .prompt_row
                .map(|r| w16(r).min(protocol::ROWS_MAX.saturating_sub(1))),
        };
        let bytes = pixel_bytes(made.pixels.as_slice());
        match protocol::write_sealed("vtium-login-picture", &bytes) {
            Ok(fd) => self.send_with(&ToSession::LoginPicture(picture), Some(fd.as_fd())),
            Err(e) => words::cannot_pass_login_picture(&e, crate::log_to::warn("session")),
        }
    }

    /// Sends `message`, which carries no descriptor.
    fn send(&mut self, message: &ToSession) {
        self.send_with(message, None);
    }

    /// Sends `message` with the text `bytes` in a sealed memory file, or
    /// with no file when `bytes` is empty.
    /// Sends the outcome `outcome` of the trial of the look `name`, which
    /// the session's `trial:?` then reports. A name past the protocol's
    /// bound, which no look can have, is not sent.
    fn send_outcome(&mut self, outcome: vtium_term::TrialOutcome, name: &str) {
        let answer = Answer::TrialOutcome { outcome, name };
        if let Some((message, text)) = answer.message() {
            self.send_text(message, text.as_deref().unwrap_or_default());
        }
    }

    fn send_text(&mut self, message: ToSession, bytes: &[u8]) {
        if bytes.is_empty() {
            return self.send(&message);
        }
        match protocol::write_sealed("vtium-text", bytes) {
            Ok(fd) => self.send_with(&message, Some(fd.as_fd())),
            Err(e) => words::cannot_make_memory_file(&e, crate::log_to::warn("session")),
        }
    }

    /// Sends `message` with `fd`. The socket never blocks, so a session
    /// process that reads nothing loses the message, which the journal
    /// records.
    ///
    /// A send that finds the session process ended ([`ended`]) counts the
    /// socket closed, and the remote sends nothing more.
    fn send_with(&mut self, message: &ToSession, fd: Option<std::os::fd::BorrowedFd<'_>>) {
        if self.closed {
            return;
        }
        if let Err(e) = self.link.send_to_session(message, fd) {
            match e.kind() {
                io::ErrorKind::WouldBlock => {
                    log::warn!(target: "session", "{}", words::CONSOLES_SESSION_PROCESS_READS)
                }
                _ if ended(&e) => {
                    log::debug!(target: "session", "a console's session process has ended, so vtium sends it nothing more: {e}");
                    self.closed = true;
                }
                _ => {
                    words::cannot_send_consoles_session(&e, crate::log_to::warn("session"));
                }
            }
        }
    }
}

/// Whether `e`, from the socket to a session process, says the process
/// has ended: the socket's other end closed, with or without messages it
/// never read. vtium's root process ends a session process when the
/// console's program exits, and reports that exit to the compositor a
/// moment later, so the compositor may still send or read in between; and
/// when a session process dies, the root process logs its end and starts
/// it again. So the remote leaves no line in the journal for it.
fn ended(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
    )
}

/// The record of the terminal's settings that crosses the socket.
fn record(settings: &Settings) -> protocol::Settings {
    let n32 = |n: usize, max: u32| u32::try_from(n).unwrap_or(u32::MAX).min(max);
    let scrollback = settings.scrollback;
    let cap = n32(scrollback.cap, protocol::SCROLLBACK_LINES_MAX);
    // `Blink` keeps whether `blink-text` is off only in its phases: they
    // are a fresh `blink`'s exactly when the text blinks
    let text = settings.blink == crate::blink::Blink::new(settings.cursor_blink);
    let palette = palette_to(&settings.palette);
    #[cfg(feature = "images")]
    let limits = settings.image_limits;
    #[cfg(not(feature = "images"))]
    let limits = Limits::default();
    protocol::Settings {
        scrollback_cap: cap,
        scrollback_lines: n32(scrollback.lines, cap),
        scrollback_bytes: n32(scrollback.bytes, protocol::SCROLLBACK_BYTES_MAX),
        scrollback_bytes_set: scrollback.memory_set,
        backspace_delete: settings.backspace_delete,
        blink: settings.cursor_blink,
        blink_text: match (text, settings.blink_full) {
            (false, _) => protocol::BlinkText::Off,
            (true, true) => protocol::BlinkText::Full,
            (true, false) => protocol::BlinkText::Partial,
        },
        font_ops: settings.font_ops,
        window_ops: settings.window_ops,
        display_ops: settings.display_ops,
        #[cfg(feature = "bidi")]
        text_direction: match settings.text_direction {
            vtium_term::TextDirection::Ltr => protocol::TextDirection::Ltr,
            vtium_term::TextDirection::Rtl => protocol::TextDirection::Rtl,
            vtium_term::TextDirection::Auto => protocol::TextDirection::Auto,
        },
        #[cfg(not(feature = "bidi"))]
        text_direction: protocol::TextDirection::Ltr,
        cluster_width: match settings.cluster_width {
            vtium_term::ClusterWidth::Single => protocol::ClusterWidth::Single,
            vtium_term::ClusterWidth::Double => protocol::ClusterWidth::Double,
        },
        sync_timeout_ms: u16::try_from(settings.sync_timeout.as_millis())
            .unwrap_or(u16::MAX)
            .min(protocol::SYNC_TIMEOUT_MS_MAX),
        graphic_width: limits.graphic.0.clamp(1, protocol::PICTURE_SIDE_MAX),
        graphic_height: limits.graphic.1.clamp(1, protocol::PICTURE_SIDE_MAX),
        registers: limits
            .registers
            .clamp(protocol::COLOR_REGISTERS_MIN, protocol::COLOR_REGISTERS_MAX),
        private_registers: limits.private_registers,
        #[cfg(feature = "smooth-scroll")]
        smooth_scroll: settings.smooth_scroll,
        #[cfg(not(feature = "smooth-scroll"))]
        smooth_scroll: false,
        palette,
        term: cut(
            &settings.term,
            u32::try_from(protocol::TERM_BYTES_MAX).unwrap_or(0),
        )
        .to_owned(),
    }
}

/// The image limits a build without images sends: the configuration's
/// defaults, which its session process never reads.
#[cfg(not(feature = "images"))]
struct Limits {
    graphic: (u32, u32),
    registers: u32,
    private_registers: bool,
}

#[cfg(not(feature = "images"))]
impl Default for Limits {
    fn default() -> Limits {
        Limits {
            graphic: (10_000, 10_000),
            registers: 1024,
            private_registers: true,
        }
    }
}

fn palette_to(p: &vtium_term::Palette) -> protocol::Palette {
    let rgb = |c: vtium_term::Rgb| protocol::Rgb {
        r: c.r,
        g: c.g,
        b: c.b,
    };
    let mut wire = protocol::Palette {
        fg: rgb(p.fg()),
        bg: rgb(p.bg()),
        ..protocol::Palette::default()
    };
    for (i, c) in (0..=u8::MAX).zip(wire.colors.iter_mut()) {
        *c = rgb(p.color(i));
    }
    for (which, c) in vtium_term::Special::ALL.iter().zip(wire.special.iter_mut()) {
        *c = p.special(*which).map(rgb);
    }
    wire
}

/// `n`, or the largest `u16` past it.
fn n16(n: usize) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX)
}

/// `n`, or the largest `u16` past it.
#[cfg(feature = "images")]
fn w16(n: u32) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX)
}

/// The bytes of `text`, as a message counts them.
fn len(text: &str) -> u32 {
    u32::try_from(text.len()).unwrap_or(u32::MAX)
}

/// `text` cut to at most `max` bytes, at a character's start.
fn cut(text: &str, max: u32) -> &str {
    let max = usize::try_from(max).unwrap_or(usize::MAX);
    if text.len() <= max {
        return text;
    }
    let end = (0..=max)
        .rev()
        .find(|&i| text.is_char_boundary(i))
        .unwrap_or(0);
    text.get(..end).unwrap_or_default()
}

/// A count of lines, up when `up`, as a message's signed count.
fn lines_to(up: bool, lines: usize) -> i32 {
    let max = i32::try_from(protocol::VIEW_SCROLL_MAX).unwrap_or(i32::MAX);
    let n = i32::try_from(lines).unwrap_or(i32::MAX).min(max);
    if up { n.saturating_neg() } else { n }
}

fn extent(e: protocol::Extent) -> vtium_term::Extent {
    match e {
        protocol::Extent::Keep => vtium_term::Extent::Keep,
        protocol::Extent::Display => vtium_term::Extent::Display,
        protocol::Extent::Cells(n) => vtium_term::Extent::Cells(usize::from(n)),
    }
}

/// vtium-term's modifiers as their eight bits.
fn mods_to(mods: Mods) -> u8 {
    [
        (Mods::SHIFT, 1),
        (Mods::LOCK, 2),
        (Mods::CTRL, 4),
        (Mods::ALT, 8),
        (Mods::LOGO, 16),
        (Mods::NUM, 32),
        (Mods::HYPER, 64),
        (Mods::META, 128),
    ]
    .into_iter()
    .filter(|(m, _)| mods.contains(*m))
    .fold(0, |bits, (_, b)| bits | b)
}

fn key_to(key: &Key) -> protocol::Key {
    protocol::Key {
        event: match key.event {
            vtium_term::KeyEvent::Press => protocol::KeyEvent::Press,
            vtium_term::KeyEvent::Repeat => protocol::KeyEvent::Repeat,
            vtium_term::KeyEvent::Release => protocol::KeyEvent::Release,
        },
        keysym: key.keysym,
        unshifted: key.unshifted,
        shifted: key.shifted,
        base: key.base,
        ascii: key.ascii,
        text: key.text,
        mods: mods_to(key.mods),
    }
}

fn pointer_to(report: &Report) -> protocol::Pointer {
    use vtium_term::{MouseButton, MouseEvent};
    protocol::Pointer {
        action: match report.event {
            MouseEvent::Press => protocol::PointerAction::Press,
            MouseEvent::Release => protocol::PointerAction::Release,
            MouseEvent::Move => protocol::PointerAction::Motion,
        },
        button: match report.button {
            MouseButton::None => protocol::PointerButton::None,
            MouseButton::Left => protocol::PointerButton::Left,
            MouseButton::Middle => protocol::PointerButton::Middle,
            MouseButton::Right => protocol::PointerButton::Right,
            MouseButton::WheelUp => protocol::PointerButton::WheelUp,
            MouseButton::WheelDown => protocol::PointerButton::WheelDown,
        },
        col: n16(report.cell.0),
        row: n16(report.cell.1),
        x: report.pixel.0,
        y: report.pixel.1,
        mods: mods_to(report.mods),
    }
}

fn select_to(select: Select) -> protocol::Select {
    let at = |c: usize, r: usize| (n16(c), n16(r));
    match select {
        Select::Start(c, r) => {
            let (c, r) = at(c, r);
            protocol::Select::Start(c, r)
        }
        Select::To(c, r) => {
            let (c, r) = at(c, r);
            protocol::Select::To(c, r)
        }
        Select::Word(c, r) => {
            let (c, r) = at(c, r);
            protocol::Select::Word(c, r)
        }
        Select::Line(c, r) => {
            let (c, r) = at(c, r);
            protocol::Select::Line(c, r)
        }
        Select::Output(c, r) => {
            let (c, r) = at(c, r);
            protocol::Select::Output(c, r)
        }
        Select::Clear => protocol::Select::Clear,
    }
}

/// The number a row's link table gives `link`, which the rows carry in
/// 16 bits.
fn tracking_from(t: protocol::MouseTracking) -> vtium_term::MouseTracking {
    use protocol::MouseTracking as P;
    use vtium_term::MouseTracking as T;
    match t {
        P::Off => T::Off,
        P::X10 => T::X10,
        P::Normal => T::Normal,
        P::Button => T::Button,
        P::Any => T::Any,
    }
}

fn link_to(link: LinkId) -> Option<u16> {
    u16::try_from(link.get()).ok()
}

/// `pixels`, four bytes each, little-endian: the bytes of a picture's
/// memory file.
#[cfg(feature = "images")]
fn pixel_bytes(pixels: &[u32]) -> Vec<u8> {
    pixels.iter().flat_map(|p| p.to_le_bytes()).collect()
}

/// The pictures the compositor copied from the session process, each a
/// placement the mirror sets each frame's geometry on, and the bytes
/// they hold.
#[cfg(feature = "images")]
#[derive(Default)]
struct Held {
    pictures: std::collections::BTreeMap<u32, (vtium_image::FramePlacement, u64)>,
    bytes: u64,
    /// The key the next picture takes, never reused for the console.
    next_key: u64,
}

#[cfg(feature = "images")]
impl Held {
    /// The bytes held, less those of picture `id`, which a new picture of
    /// that id replaces.
    fn bytes_without(&self, id: u32) -> u64 {
        let replaced = self.pictures.get(&id).map_or(0, |(_, b)| *b);
        self.bytes.saturating_sub(replaced)
    }

    /// Holds picture `id` of `width` by `height` pixels, from `bytes`,
    /// four a pixel, little-endian premultiplied ARGB.
    fn add(&mut self, id: u32, width: u32, height: u32, bytes: &[u8]) {
        let pixels: Vec<u32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_le_bytes(*p))
            .collect();
        let opaque = pixels.iter().all(|p| p >> 24 == 0xff);
        let key = self.next_key;
        self.next_key = self.next_key.saturating_add(1);
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        let placement = vtium_image::FramePlacement {
            key: vtium_image::PlacementKey::new(key),
            image: vtium_image::ImageKey::new(key),
            row: 0,
            col: 0,
            cols: 0,
            rows: 0,
            x: 0,
            y: 0,
            width,
            height,
            src_x: 0,
            src_y: 0,
            src_width: width,
            src_height: height,
            crop_x: 0,
            crop_y: 0,
            crop_width: width,
            crop_height: height,
            offset_x: 0,
            offset_y: 0,
            drawn_width: u64::from(width),
            drawn_height: u64::from(height),
            cell_width: 1,
            cell_height: 1,
            z: 0,
            layer: vtium_image::Layer::AboveText,
            kind: "picture",
            image_width: width,
            image_height: height,
            opaque,
            pixels: vtium_image::Pixels::new(pixels),
            revision: key,
            frame: 1,
            pixel_revision: key,
            animation: None,
            relative: false,
        };
        self.bytes = self.bytes_without(id).saturating_add(size);
        self.pictures.insert(id, (placement, size));
    }

    /// Drops picture `id`; `false` when it holds none of that id.
    fn remove(&mut self, id: u32) -> bool {
        match self.pictures.remove(&id) {
            Some((_, size)) => {
                self.bytes = self.bytes.saturating_sub(size);
                true
            }
            None => false,
        }
    }
}

#[cfg(feature = "images")]
impl super::mirror::Pictures for Held {
    fn picture(&self, id: u32) -> Option<&vtium_image::FramePlacement> {
        self.pictures.get(&id).map(|(p, _)| p)
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "a test fails by panicking"
)]
pub(crate) mod tests;
