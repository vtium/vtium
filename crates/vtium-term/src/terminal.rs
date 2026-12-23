//! The terminal: the bytes a program writes, parsed by `vtium-parse`, and
//! their actions applied to the screen, with the modes, SGR and the
//! replies; and what the terminal sends the program for keys, the pointer,
//! focus and pastes.
//!
//! The dispatch here carries the printing, the C0 and C1 controls, and the
//! control functions. The modes go through the mode table (`modes.rs`),
//! SGR through `sgr.rs`, the replies through `reply.rs`, the character
//! sets through `charset.rs`, OSC 52 through `clipboard.rs`, the color
//! OSC strings through `color.rs`, OSC 8's links and OSC 133's marks
//! through the screen, the in-band reports through
//! `inband.rs`, the Linux console's blank sequences through `blank.rs`,
//! the line size sequences (DECDWL, DECDHL, DECSWL) through `line_size.rs`,
//! OSC 22's pointer shapes through `pointer.rs`, and the keys, the
//! pointer, focus and pastes through `input.rs`.
//!
//! A control function is matched by its final byte, its private marker and
//! its intermediates exactly, as `vtium-parse`'s README asks: `CSI ? 5 A`
//! is not CUU.

#[cfg(test)]
mod ascii_runs;
#[cfg(feature = "bidi")]
mod bidi;
mod blank;
mod charset;
mod clipboard;
mod color;
mod display;
mod font;
#[cfg(feature = "images")]
mod images;
mod inband;
mod input;
mod kitty_keyboard;
mod line_size;
mod modes;
mod pointer;
mod rect;
mod reply;
#[cfg(test)]
mod sequences;
mod sgr;
mod text_size;
mod window;

use vtium_parse::{Chunk, Consumer, InputMode, Intermediates, Params, Parser, StringEnd};

use crate::bounds::REPLIES_PENDING_MAX;
use crate::frame::CursorShape;
use crate::palette::Palette;
use crate::screen::{Erase, Screen, WidthMethod};
use crate::style::{Attrs, Style};
use crate::termcap::Termcap;

pub use blank::{BlankRequest, BlankTimeout};
pub use clipboard::clipboard_len;
pub use display::DisplayRequest;
pub use font::TrialOutcome;
pub use input::{Key, KeyEvent, Mods, MouseButton, MouseEvent};
pub use modes::MouseTracking;
pub use pointer::{POINTER_QUERY_NAMES_MAX, POINTER_STACK_MAX, PointerShape};
pub use reply::VersionError;
pub use window::{Extent, GridRequest};

use charset::{Charset, Charsets};
use inband::Inband;
use modes::{Modes, SavedModes};
use reply::Query;

#[cfg(feature = "bidi")]
pub use bidi::TextDirection;
#[cfg(feature = "images")]
pub use images::{ImageNote, ImageString};

/// The cursor's styles: the host's style, which a session starts with, or a
/// shape that DECSCUSR chooses, which blinks or stays steady.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorStyle {
    /// The host's style, which a session starts with and RIS, DECSTR and
    /// DECSCUSR 7 return to: a block, blinking as the host says.
    #[default]
    Default,
    BlockBlink,
    BlockSteady,
    UnderlineBlink,
    UnderlineSteady,
    BarBlink,
    BarSteady,
}

impl CursorStyle {
    /// DECSCUSR's style for `Ps`. The VT510 manual and ctlseqs make 0,
    /// like 1, a blinking block, and 2 to 6 the other shapes. 7 is the
    /// style the host configured, which ctlseqs gives as "Ps = 7 ⇒ initial
    /// resources". A value past 7 names no style, and the cursor keeps the
    /// one it has.
    fn from_param(ps: u32) -> Option<Self> {
        Some(match ps {
            7 => Self::Default,
            0 | 1 => Self::BlockBlink,
            2 => Self::BlockSteady,
            3 => Self::UnderlineBlink,
            4 => Self::UnderlineSteady,
            5 => Self::BarBlink,
            6 => Self::BarSteady,
            _ => return None,
        })
    }

    /// DECSCUSR's `Ps` for the style the console shows. The default style
    /// is a block that blinks as the host says (`host_blink`), so it reads
    /// as 1, a blinking block, or 2, a steady one. A program that sends the
    /// answer back to DECSCUSR then gets the cursor it saw.
    fn param(self, host_blink: bool) -> u8 {
        match self {
            Self::Default if host_blink => 1,
            Self::Default => 2,
            Self::BlockBlink => 1,
            Self::BlockSteady => 2,
            Self::UnderlineBlink => 3,
            Self::UnderlineSteady => 4,
            Self::BarBlink => 5,
            Self::BarSteady => 6,
        }
    }
}

/// Why the terminal returned control to the host. A pause can coincide
/// with the final byte of the input buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum InputStop {
    /// The terminal read the entire buffer without pausing.
    Complete,
    /// Pending output reached [`REPLIES_PENDING_MAX`](crate::REPLIES_PENDING_MAX).
    /// Drain the output. If the host holds replies, it may need to settle
    /// the size and release the hold first.
    RepliesFull,
    /// A synchronized update ended. The host can present the frame.
    SyncEnd,
    /// Take the font request with [`Terminal::take_font_request`].
    Font,
    /// Take the trial request with [`Terminal::take_look_trial`].
    LookTrial,
    /// Take the size request with [`Terminal::take_grid_request`].
    Grid,
    /// Take the display request with [`Terminal::take_display_request`].
    Display,
    /// The terminal awaits an answer to an image request.
    #[cfg(feature = "images")]
    ImageRequest,
    /// The call reached its image work limit. The host can yield before
    /// continuing with a fresh budget.
    #[cfg(feature = "images")]
    ImageWork,
}

/// The result of one call to [`Terminal::input_step`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputStep {
    /// Bytes consumed from the start of the supplied buffer.
    pub consumed: usize,
    /// The event or condition that ended the call.
    pub stop: InputStop,
}

/// A terminal: a parser and the state it drives.
#[derive(Clone)]
pub struct Terminal {
    parser: Parser,
    state: State,
}

/// What DECSC saves and DECRC restores (VT510, DECSC): the cursor, the
/// wrap pending at it, the pen, the autowrap and origin modes, and the
/// character sets.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Saved {
    /// The column is the screen's width while a wrap is pending.
    x: usize,
    y: usize,
    /// A pending wrap at a right margin before the screen's last column,
    /// where the column is the margin's.
    margin_wrap: bool,
    pen: Style,
    auto_wrap: bool,
    origin: bool,
    /// `None` until DECSC; DECRC then returns the sets to the default
    /// mapping, as xterm does.
    charsets: Option<Charsets>,
}

impl Saved {
    /// What DECRC restores when nothing was saved, or after a reset: home,
    /// the default pen, autowrap on, origin mode off and the default
    /// mapping.
    const HOME: Self = Self {
        x: 0,
        y: 0,
        margin_wrap: false,
        pen: Style::DEFAULT,
        auto_wrap: true,
        origin: false,
        charsets: None,
    };
}

/// The host's settings: what the program embedding the terminal chose.
#[derive(Clone, Debug, PartialEq)]
struct HostSettings {
    /// The default cursor style blinks; mode 12's initial state.
    cursor_blink: bool,
    /// Mode 2027's initial state.
    width_method: WidthMethod,
    /// The host presents frames by mode 2026.
    sync_enabled: bool,
    /// BackSpace sends DEL in place of BS.
    backspace_delete: bool,
    /// XTVERSION's text.
    version: String,
    /// XTGETTCAP's table.
    termcap: Termcap,
    /// A cell's width and height in pixels, once the host knows them.
    cell: Option<(u32, u32)>,
    /// The display the grid fills, in pixels, once the host knows it.
    display: Option<(u32, u32)>,
    /// The palette the host configured, which the color resets return
    /// to.
    palette: Palette,
    /// OSC 50 is taken: the host's `allow-font-ops`.
    font_ops: bool,
    /// The font set in use, as OSC 50's query reports it.
    font_name: Option<String>,
    /// What `trial:?` reports after `trial:`: `OUTCOME:NAME`, the last
    /// trial of a look's outcome and the look it tried, once the host has
    /// said it.
    trial_outcome: Option<String>,
    /// XTWINOPS 8 is taken: the host's `allow-window-ops`.
    window_ops: bool,
    /// setBackground and setForeground are taken: the host's
    /// `allow-display-ops`.
    display_ops: bool,
    /// vtium.conf's `text-direction`: the paragraph properties DECSTR and
    /// RIS return to, and mode 2501's initial state.
    #[cfg(feature = "bidi")]
    text_direction: TextDirection,
    /// vtium.conf's `smooth-scroll`: DECSCLM's initial state, which RIS
    /// returns to.
    #[cfg(feature = "smooth-scroll")]
    smooth_scroll: bool,
}

/// A DCS string being collected.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Dcs {
    /// One the terminal does not act on.
    Ignored,
    /// DECRQSS, `DCS $ q Pt ST`: the request's first bytes, and whether it
    /// was longer than any vtium answers.
    Decrqss {
        text: [u8; 2],
        len: usize,
        over: bool,
    },
    /// `DCS = Ps s`, a synchronized update's begin (1) or end (2).
    SyncUpdate(u32),
    /// A string the image router sent to a handler.
    #[cfg(feature = "images")]
    Image,
}

/// What the parser drives: the screen, the bytes waiting for the program,
/// the modes, and the terminal's own settings.
#[derive(Clone, Debug, PartialEq)]
struct State {
    screen: Screen,
    /// Bytes the terminal writes to the program, in order: replies, and
    /// what keys, the pointer, focus and pastes send.
    out: reply::Queue,
    /// The replies the host holds, until it releases them.
    hold: Option<reply::Hold>,
    modes: Modes,
    host: HostSettings,
    /// The configured palette with the colors the program set: what
    /// frames draw through and the color queries answer from.
    colors: Palette,
    cursor_style: CursorStyle,
    /// DECSC's slots, the main screen's and the alternate screen's, as
    /// xterm keeps them.
    saved: [Saved; 2],
    /// How bytes are decoded: UTF-8 unless DECSCL chose 7-bit or 8-bit.
    input_mode: InputMode,
    /// The level DECSCL set, 61 to 64; 62, DA1's, until one is set.
    conformance: u8,
    charsets: Charsets,
    /// xterm's modifyOtherKeys level, 0 to 2.
    modify_other_keys: u8,
    /// The kitty keyboard protocol's flags, a stack for each screen.
    keyboard: kitty_keyboard::Keyboard,
    /// XTSHIFTESCAPE 1: the program asks that Shift reach its mouse
    /// reports.
    shift_escape: bool,
    /// What XTSAVE saved.
    xtsave: SavedModes,
    /// A BEL arrived while mode 1042 was set, until the host takes it.
    bell: bool,
    /// The cell the pointer was last reported in, for motion reports.
    mouse_last: Option<(usize, usize)>,
    /// Mode 2026 holds that have ended, by any cause.
    sync_frames: u64,
    /// An event the host can handle before the next input call.
    pause: Option<InputStop>,
    dcs: Dcs,
    /// The cursor's blink interval, `CSI 16 ; Pn ]` (the Linux console's).
    cursor_blink_ms: Option<u32>,
    /// What the Linux console's blank sequences asked, until the host
    /// takes it.
    blank: BlankRequest,
    /// The selection OSC 52 set last, until the host takes it.
    clipboard: Option<clipboard::Selection>,
    /// The set OSC 50 asked for last, until the host takes it.
    font_request: Option<String>,
    /// The vtium.conf text of the look OSC 50's `trial:look:` asked to
    /// try last, until the host takes it.
    look_trial: Option<String>,
    /// The text area XTWINOPS 8 asked for last, until the host takes it.
    grid_request: Option<GridRequest>,
    /// setBackground or setForeground, until the host takes it.
    display_request: Option<DisplayRequest>,
    /// The text area and the visibility the in-band reports compare with.
    inband: Inband,
    /// XTPUSHSGR's pens, and the palettes XTPUSHCOLORS and OSC 30001 keep.
    sgr_stack: sgr::Stack,
    color_stack: color::Stack,
    /// OSC 22's shape stacks, the main screen's and the alternate
    /// screen's (`terminal/pointer.rs`).
    pointer: pointer::Stacks,
    /// The image protocols' router (ADR-1100).
    #[cfg(feature = "images")]
    images: images::Router,
    /// The queries answered, in order, for the reply rule's test.
    #[cfg(test)]
    answered: Vec<Query>,
}

impl Terminal {
    /// A terminal of `cols` by `rows` whose scrollback may be set to at most
    /// `scrollback_cap` lines (see [`Screen::new`]).
    pub fn new(cols: usize, rows: usize, scrollback_cap: usize) -> Self {
        let mut state = State {
            screen: Screen::new(cols, rows, scrollback_cap),
            out: reply::Queue::default(),
            hold: None,
            modes: Modes::INITIAL,
            host: HostSettings {
                cursor_blink: true,
                width_method: WidthMethod::Unicode,
                sync_enabled: false,
                backspace_delete: false,
                version: reply::DEFAULT_VERSION.into(),
                termcap: Termcap::default(),
                cell: None,
                display: None,
                palette: Palette::default(),
                font_ops: false,
                font_name: None,
                trial_outcome: None,
                window_ops: false,
                display_ops: false,
                #[cfg(feature = "bidi")]
                text_direction: TextDirection::Ltr,
                #[cfg(feature = "smooth-scroll")]
                smooth_scroll: false,
            },
            colors: Palette::default(),
            cursor_style: CursorStyle::Default,
            saved: [Saved::HOME; 2],
            input_mode: InputMode::Utf8,
            conformance: 62,
            charsets: Charsets::initial(false),
            modify_other_keys: 0,
            keyboard: kitty_keyboard::Keyboard::default(),
            shift_escape: false,
            xtsave: SavedModes::default(),
            bell: false,
            mouse_last: None,
            sync_frames: 0,
            pause: None,
            dcs: Dcs::Ignored,
            cursor_blink_ms: None,
            blank: BlankRequest::default(),
            clipboard: None,
            font_request: None,
            look_trial: None,
            grid_request: None,
            display_request: None,
            inband: Inband::new(cols, rows),
            sgr_stack: sgr::Stack::default(),
            color_stack: color::Stack::default(),
            pointer: pointer::Stacks::default(),
            #[cfg(feature = "images")]
            images: images::Router::default(),
            #[cfg(test)]
            answered: Vec::new(),
        };
        state.set_cursor_style(CursorStyle::Default);
        Self {
            parser: Parser::new(),
            state,
        }
    }

    /// Feeds bytes from the program and returns how many the parser took.
    /// Use [`input_step`](Self::input_step) to learn why it stopped.
    pub fn input(&mut self, bytes: &[u8]) -> usize {
        self.input_step(bytes).consumed
    }

    /// Feed a buffer from the program. Keep the suffix after the consumed
    /// bytes and handle the stop even when the suffix is empty. A request
    /// or frame gives the host a chance to act before the next byte.
    /// [`input_blocked`](Self::input_blocked) reports what must clear
    /// before the terminal can read more input.
    ///
    /// References:
    /// - ADR-1100 D5: the limit on image work per input call.
    /// - ADR-1100 D7: input waits for the helper to answer an image request.
    pub fn input_step(&mut self, bytes: &[u8]) -> InputStep {
        if let Some(stop) = self.input_blocked() {
            return InputStep { consumed: 0, stop };
        }
        self.state.pause = None;
        #[cfg(feature = "images")]
        self.state.screen.take_image_work();
        let consumed = self.parser.advance(&mut self.state, bytes);
        self.state.screen.refresh_hover();
        let stop = match self.state.pause.or_else(|| self.input_blocked()) {
            Some(reason) => reason,
            #[cfg(feature = "images")]
            None if self.state.images_paused() => InputStop::ImageWork,
            None => InputStop::Complete,
        };
        InputStep { consumed, stop }
    }

    /// What would keep the next call from consuming a byte. Check again
    /// after draining output or answering an image request. Other stops
    /// apply only to the call that reported them.
    pub fn input_blocked(&self) -> Option<InputStop> {
        if self.replies_full() {
            return Some(InputStop::RepliesFull);
        }
        #[cfg(feature = "images")]
        if self.image_request_pending() {
            return Some(InputStop::ImageRequest);
        }
        None
    }

    /// The host resets the terminal as RIS does: the screen and the
    /// scrollback cleared, every mode, the pen and the character sets at
    /// their start, and the kitty keyboard protocol's flag stacks of both
    /// screens emptied (ADR-1005 D10, the reset key). The replies already
    /// queued for the host are dropped, since the program that asked for
    /// them is being reset, and so are the replies the host holds, which
    /// it goes on holding. A request out to the image helper is
    /// abandoned, as `abandon_image_request`
    /// abandons it, so the terminal takes the program's output again at
    /// once; the host drops the helper's answer. The parser returns to its
    /// ground state, so a sequence the program had half written is
    /// dropped, as the ESC that starts RIS would drop it.
    pub fn reset(&mut self) {
        #[cfg(feature = "images")]
        self.abandon_image_request();
        self.parser = Parser::new();
        self.state.hard_reset();
        self.state.out = reply::Queue::default();
        if self.state.hold.is_some() {
            self.state.hold = Some(reply::Hold::default());
        }
        self.state.screen.refresh_hover();
    }

    pub fn screen(&self) -> &Screen {
        &self.state.screen
    }

    pub fn screen_mut(&mut self) -> &mut Screen {
        &mut self.state.screen
    }

    /// Bytes ready to send to the program, in order.
    pub fn replies(&self) -> &[u8] {
        self.state.out.ready()
    }

    /// Take up to `limit` bytes from the front of [`replies`](Self::replies).
    /// A drain can split a reply. Keep any unwritten bytes ahead of the
    /// next drain. Held replies stay in the hold, so a full queue can
    /// yield no bytes until [`release_replies`](Self::release_replies).
    pub fn drain_replies(&mut self, limit: usize) -> Vec<u8> {
        self.state.out.drain(limit)
    }

    /// Take all bytes ready to send to the program.
    pub fn take_replies(&mut self) -> Vec<u8> {
        self.drain_replies(usize::MAX)
    }

    /// Holds the replies to the program's queries until
    /// [`release_replies`](Self::release_replies), while the terminal goes
    /// on parsing the program's output and drawing it. The host holds them
    /// while a size the replies report is about to change, such as the
    /// cell of a font set whose size the host learns late. XTWINOPS 14, 16,
    /// 18 and 19 are answered at the release from the sizes the terminal
    /// has then, and every other reply as it was when the program asked.
    /// What keys, the pointer, focus and pastes send does not wait. The
    /// held replies count toward
    /// [`REPLIES_PENDING_MAX`](crate::REPLIES_PENDING_MAX), each size
    /// report at 48 bytes, so a program that queries in a loop during the
    /// hold stops the input call at the bound, as one that does not read
    /// its replies does.
    pub fn hold_replies(&mut self) {
        if self.state.hold.is_none() {
            self.state.hold = Some(reply::Hold::default());
        }
    }

    /// Whether the host holds the replies.
    pub fn replies_held(&self) -> bool {
        self.state.hold.is_some()
    }

    /// Whether the replies waiting for the host, the held ones included,
    /// reach [`REPLIES_PENDING_MAX`](crate::REPLIES_PENDING_MAX), so that
    /// [`input`](Self::input) takes nothing. While the host holds the
    /// replies, only the release makes room, so the host stops feeding
    /// the terminal until then.
    pub fn replies_full(&self) -> bool {
        self.state.pending() >= REPLIES_PENDING_MAX
    }

    /// Ends the hold: the held replies join the bytes that
    /// [`take_replies`](Self::take_replies) returns, after what keys and
    /// the pointer sent during the hold, in the order the program asked.
    /// Replies go to the program at once again.
    pub fn release_replies(&mut self) {
        self.state.release_replies();
    }

    /// The session on this terminal ended. Each picture handler drops what
    /// it holds open between its strings, such as a kitty upload in chunks,
    /// with no answer, so the next session starts with none open
    /// (ADR-1100, D16). The replies the host holds are dropped too, since
    /// the program that asked for them is gone and the next session would
    /// read them as typed input. The host goes on holding, so the next
    /// session's replies wait for the same release.
    pub fn session_ended(&mut self) {
        #[cfg(feature = "images")]
        self.state.images_withdraw();
        if self.state.hold.is_some() {
            self.state.hold = Some(reply::Hold::default());
        }
    }

    /// The selection a program set with OSC 52 since the last call, decoded,
    /// as UTF-8 text with each ill-formed sequence replaced by U+FFFD, at
    /// most [`CLIPBOARD_MAX`](crate::CLIPBOARD_MAX) bytes; a later set
    /// replaced an earlier one. The host puts it in its selection buffer, or
    /// drops it when its configuration turns copy-out off.
    pub fn take_clipboard_write(&mut self) -> Option<Vec<u8>> {
        self.state.clipboard.take().map(|s| s.0)
    }

    /// Takes OSC 50 while `on`, both a set asked for and the query; off,
    /// as until the host first turns it on, both are ignored, while the
    /// trial of a look and `trial:?` are taken either way
    /// (`terminal/font.rs`).
    pub fn set_font_ops(&mut self, on: bool) {
        self.state.host.font_ops = on;
        if !on {
            self.state.font_request = None;
        }
    }

    /// Names the font set in use, which OSC 50's query reports: a set's
    /// name, the name of the outline family the host made a set of, or
    /// the absolute path of the font file the host made a set of, in its
    /// plain form (`terminal/font.rs` gives each rule). It returns false,
    /// keeping the name before, for any other `name`.
    pub fn set_font_name(&mut self, name: &str) -> bool {
        let ok = font::is_set_name(name.as_bytes())
            || font::is_family(name)
            || font::is_reported_path(name);
        if ok {
            self.state.host.font_name = Some(name.to_owned());
        }
        ok
    }

    /// Says that the font in use has no name OSC 50's query can report:
    /// the query then reports no name, so it never names a set that is no
    /// longer shown.
    pub fn clear_font_name(&mut self) {
        self.state.host.font_name = None;
    }

    /// Says how the last trial of the look `name` went, which OSC 50's
    /// `trial:?` then reports as `trial:OUTCOME:NAME` until the host says
    /// otherwise. `name` is empty where the request named no look the
    /// host could read. It returns false, keeping what it reported
    /// before, for a `name` that no look can have.
    pub fn set_trial_outcome(&mut self, outcome: TrialOutcome, name: &str) -> bool {
        let ok = name.is_empty() || font::is_set_name(name.as_bytes());
        if ok {
            self.state.host.trial_outcome = Some(format!("{}:{name}", outcome.word()));
        }
        ok
    }

    /// A set asked for with OSC 50, or the trial of a look, waits for the
    /// host to take it.
    pub fn font_requested(&self) -> bool {
        self.state.font_request.is_some() || self.state.look_trial.is_some()
    }

    /// The vtium.conf text of the look a program asked to try with OSC
    /// 50's `trial:look:` since the last call, UTF-8 of at most
    /// [`LOOK_TRIAL_MAX`](crate::LOOK_TRIAL_MAX) bytes; a later request
    /// replaced an earlier one. The host reads the look and tries it, and
    /// says how the trial goes with
    /// [`set_trial_outcome`](Self::set_trial_outcome).
    pub fn take_look_trial(&mut self) -> Option<String> {
        self.state.look_trial.take()
    }

    /// The set a program asked for with OSC 50 since the last call, a name
    /// a set can take; a later request replaced an earlier one. The host
    /// switches to it when it is built, and names the set in use with
    /// [`set_font_name`](Self::set_font_name).
    pub fn take_font_request(&mut self) -> Option<String> {
        self.state.font_request.take()
    }

    /// Takes XTWINOPS 8 while `on`; off, as until the host first turns it
    /// on, a program's request for a text area is ignored
    /// (`terminal/window.rs`).
    pub fn set_window_ops(&mut self, on: bool) {
        self.state.host.window_ops = on;
        if !on {
            self.state.grid_request = None;
        }
    }

    /// A text area asked for with XTWINOPS 8 waits for the host to take it.
    pub fn grid_requested(&self) -> bool {
        self.state.grid_request.is_some()
    }

    /// The text area a program asked for with XTWINOPS 8 since the last
    /// call; a later request replaced an earlier one. The host makes the
    /// new grid, resizes the pty and then calls [`resize`](Self::resize),
    /// so that a size report answers the new size.
    pub fn take_grid_request(&mut self) -> Option<GridRequest> {
        self.state.grid_request.take()
    }

    /// Takes setBackground and setForeground while `on`; off, as until
    /// the host first turns it on, both are ignored
    /// (`terminal/display.rs`).
    pub fn set_display_ops(&mut self, on: bool) {
        self.state.host.display_ops = on;
        if !on {
            self.state.display_request = None;
        }
    }

    /// setBackground or setForeground waits for the host to take it.
    pub fn display_requested(&self) -> bool {
        self.state.display_request.is_some()
    }

    /// setBackground or setForeground, sent since the last call. The
    /// input call returns after each one, so the host takes each request
    /// before the terminal parses another.
    pub fn take_display_request(&mut self) -> Option<DisplayRequest> {
        self.state.display_request.take()
    }

    /// What a program asked of the screen blank with the Linux console's
    /// sequences since the last call, if anything (`terminal/blank.rs`).
    pub fn take_blank_request(&mut self) -> Option<BlankRequest> {
        let request = core::mem::take(&mut self.state.blank);
        (request != BlankRequest::default()).then_some(request)
    }

    /// DECSCUSR's style.
    pub fn cursor_style(&self) -> CursorStyle {
        self.state.cursor_style
    }

    /// Whether the cursor blinks, which DECRQM reports for mode 12: a
    /// style DECSCUSR chose blinks as its number says, and the default
    /// style blinks as the host's cursor blink says.
    pub fn cursor_blinks(&self) -> bool {
        self.state.cursor_blinks()
    }

    /// The host's cursor blink: whether the default cursor style blinks,
    /// mode 12's initial state.
    pub fn set_cursor_blink(&mut self, on: bool) {
        self.state.host.cursor_blink = on;
        let style = self.state.cursor_style;
        self.state.set_cursor_style(style);
    }

    /// The length of each phase of the cursor's blink, in milliseconds, as
    /// a program set it with the Linux console's `CSI 16 ; Pn ]`
    /// (console_codes(4)): 50 to 65535. `None` means the default, the
    /// host's own interval, which RIS and an interval outside that range
    /// return to (`terminal/blank.rs`).
    pub fn cursor_blink_ms(&self) -> Option<u32> {
        self.state.cursor_blink_ms
    }

    /// The width method RIS and DECSTR return mode 2027 to.
    pub fn set_default_width_method(&mut self, method: WidthMethod) {
        self.state.host.width_method = method;
    }

    /// vtium.conf's `cluster-width`: what a cluster with a spacing mark or
    /// a virama conjunct takes while mode 2027 is set (ADR-1006 D8). The
    /// host sets it when the terminal starts, and RIS and DECSTR keep it.
    pub fn set_cluster_width(&mut self, rule: crate::ClusterWidth) {
        self.state.screen.set_cluster_width(rule);
    }

    /// DECARM: whether the host repeats a held key.
    pub fn auto_repeat(&self) -> bool {
        self.state.modes.auto_repeat()
    }

    /// Which pointer events the program asked for.
    pub fn mouse_tracking(&self) -> MouseTracking {
        self.state.modes.tracking()
    }

    /// Whether a BEL arrived since the last call while mode 1042 was set;
    /// several count as one. The host rings the VT's bell when its own
    /// bell setting is on.
    pub fn take_bell(&mut self) -> bool {
        core::mem::take(&mut self.state.bell)
    }

    /// Whether the program asked with XTSHIFTESCAPE 1 that Shift reach its
    /// mouse reports. While it has not, the host may take a pointer event
    /// with Shift held for its own selection, as xterm does.
    pub fn mouse_captures_shift(&self) -> bool {
        self.state.shift_escape
    }

    /// Whether the host presents frames by mode 2026; turning it off ends a
    /// hold.
    pub fn set_sync_enabled(&mut self, on: bool) {
        self.state.host.sync_enabled = on;
        if !on {
            self.state.end_sync();
        }
    }

    /// Whether a synchronized update is holding frames.
    pub fn synchronized(&self) -> bool {
        self.state.modes.synchronized()
    }

    /// Ends a synchronized update, as the host's timeout does.
    pub fn end_sync(&mut self) {
        self.state.end_sync();
    }

    /// The synchronized updates that have ended, by any cause.
    pub fn sync_frames(&self) -> u64 {
        self.state.sync_frames
    }

    /// Sets the text XTVERSION replies: at most
    /// [`VERSION_MAX`](crate::VERSION_MAX) bytes, each printable ASCII.
    pub fn set_version(&mut self, text: &str) -> Result<(), VersionError> {
        self.state.host.version = reply::checked_version(text)?.into();
        Ok(())
    }

    /// Sets the table XTGETTCAP answers from.
    pub fn set_termcap(&mut self, termcap: Termcap) {
        self.state.host.termcap = termcap;
    }

    /// The keysym an arrow key sends in place of `keysym`: in a build with
    /// the bidi feature, Left and Right swap, the keypad's included, while
    /// mode 1243 is set and the cursor's paragraph resolves right to left
    /// (ADR-1004 D11). Every other key is itself, and so is every key in a
    /// build without the feature. [`key`](Self::key) applies it before it
    /// encodes a key.
    pub fn arrow_keysym(&self, keysym: u32) -> u32 {
        #[cfg(feature = "bidi")]
        return self.state.swapped_arrow(keysym);
        #[cfg(not(feature = "bidi"))]
        keysym
    }

    /// The cell and pixel column a pointer report names for the pointer
    /// over view cell `col`, `row` at pixel column `px`: in a build with
    /// the bidi feature, in a row drawn in another order than it was
    /// written, the logical cell drawn there and that cell's left edge plus
    /// the pointer's offset inside its cell (ADR-1004 D10); otherwise the
    /// cell and pixel as given. [`mouse`](Self::mouse) applies it before it
    /// reports.
    pub fn pointer_cell(&self, col: usize, row: usize, px: u32) -> (usize, u32) {
        #[cfg(feature = "bidi")]
        return self.state.logical_pointer(col, row, px);
        #[cfg(not(feature = "bidi"))]
        {
            let _ = row;
            (col, px)
        }
    }

    /// The cell's size in pixels, which XTWINOPS 14 and 16 report, and
    /// mode 2048 at the next [`resize`](Self::resize).
    pub fn set_cell_size(&mut self, width: u32, height: u32) {
        self.state.host.cell = Some((width, height));
    }

    /// The display the grid fills, in pixels, which XTWINOPS 15 reports.
    pub fn set_display_size(&mut self, width: u32, height: u32) {
        self.state.host.display = Some((width, height));
    }

    /// The palette frames draw through and the color queries answer
    /// from: the configured one with the colors the program set (OSC 4,
    /// 10 to 19 and 21). The host draws the pointer in its
    /// [`pointer`](Palette::pointer) colors.
    pub fn palette(&self) -> &Palette {
        &self.state.colors
    }

    /// The background a blank cell takes on the screen now, which the
    /// margin around the grid takes too. Under DECSCNM it is the
    /// palette's foreground.
    pub fn blank_background(&self) -> crate::style::Rgb {
        crate::frame::blank_background(&self.state.colors, self.screen().reverse_video())
    }

    /// The palette the host configured: a named one or a custom one
    /// ([`Palette::named`], [`Palette::custom`]). It replaces the colors
    /// the program set, and is what the color resets and RIS return to. A
    /// palette that differs from the one drawn recolors every cell, so
    /// every cell is marked changed, and may change mode 2031's scheme.
    pub fn set_palette(&mut self, palette: Palette) {
        let scheme = self.state.scheme();
        if self.state.colors != palette {
            self.state.colors = palette.clone();
            self.state.screen.recolor();
            #[cfg(feature = "images")]
            self.state.recolor_images();
        }
        self.state.host.palette = palette;
        self.state.report_scheme_change(scheme);
    }

    /// The palette the color resets and RIS return to, configured while
    /// the program runs: the colors drawn stay as they are, including those
    /// the program set, and no cell is marked changed. The host configures
    /// a running session's palette this way, so the colors change at the
    /// next reset or the next session rather than under the program.
    pub fn set_reset_palette(&mut self, palette: Palette) {
        self.state.host.palette = palette;
    }

    /// Whether BackSpace sends DEL (0x7F) in place of BS (0x08).
    pub fn set_backspace_sends_delete(&mut self, on: bool) {
        self.state.host.backspace_delete = on;
    }

    /// Writes bytes for the program from the keyboard, the pointer, focus
    /// or a paste. With SRM reset they are also shown, as local echo; a
    /// reply the echo provokes goes to the program and is not echoed.
    fn send(&mut self, bytes: &[u8]) {
        self.state.out.extend_from_slice(bytes);
        if self.state.modes.send_receive() {
            return;
        }
        let mut rest = bytes;
        while !rest.is_empty() {
            self.state.pause = None;
            let taken = self.parser.advance(&mut self.state, rest);
            if taken == 0 {
                // The replies are at their bound: the rest of the echo is
                // not shown.
                break;
            }
            rest = rest.get(taken..).unwrap_or_default();
        }
        self.state.screen.refresh_hover();
    }
}

impl core::fmt::Debug for Terminal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Terminal")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl State {
    /// The default mapping for the input: DEC supplemental graphics in GR
    /// only in 8-bit input, where GR is reachable.
    fn default_charsets(&self) -> Charsets {
        Charsets::initial(self.input_mode == InputMode::EightBit)
    }

    /// A control function's count: an omitted parameter or 0 is 1.
    fn count(params: &Params, i: usize) -> usize {
        params
            .get(i)
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(0)
            .max(1)
    }

    /// A parameter as a number, 0 when omitted.
    fn param(params: &Params, i: usize) -> usize {
        params
            .get(i)
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(0)
    }

    /// Whether the cursor blinks: a style DECSCUSR chose blinks as its
    /// number says, and the default style blinks as the host says.
    fn cursor_blinks(&self) -> bool {
        match self.cursor_style {
            CursorStyle::Default => self.host.cursor_blink,
            style => style.blinks(),
        }
    }

    /// Sets DECSCUSR's style, and draws it: the default style is a block
    /// that blinks as the host says.
    fn set_cursor_style(&mut self, style: CursorStyle) {
        self.cursor_style = style;
        let (shape, blink) = match style {
            CursorStyle::Default => (CursorShape::Block, self.host.cursor_blink),
            CursorStyle::BlockBlink => (CursorShape::Block, true),
            CursorStyle::BlockSteady => (CursorShape::Block, false),
            CursorStyle::UnderlineBlink => (CursorShape::Underline, true),
            CursorStyle::UnderlineSteady => (CursorShape::Underline, false),
            CursorStyle::BarBlink => (CursorShape::Bar, true),
            CursorStyle::BarSteady => (CursorShape::Bar, false),
        };
        self.screen.set_cursor_style(shape, blink);
    }

    /// DECSC, into the slot of the screen in use.
    fn save_cursor(&mut self) {
        let (x, y) = self.screen.cursor();
        let slot = usize::from(self.screen.alternate());
        if let Some(saved) = self.saved.get_mut(slot) {
            *saved = Saved {
                x,
                y,
                margin_wrap: self.screen.margin_wrap(),
                pen: *self.screen.pen(),
                auto_wrap: self.screen.auto_wrap(),
                origin: self.screen.origin_mode(),
                charsets: Some(self.charsets),
            };
        }
    }

    /// DECRC, from the slot of the screen in use: the modes go through the
    /// mode table, then the cursor returns to where it was on the screen,
    /// its pending wrap included.
    fn restore_cursor(&mut self) {
        let slot = usize::from(self.screen.alternate());
        let saved = self.saved.get(slot).copied().unwrap_or(Saved::HOME);
        self.charsets = saved.charsets.unwrap_or_else(|| self.default_charsets());
        self.screen.set_pen(saved.pen);
        modes::set(self, true, 7, saved.auto_wrap);
        modes::set(self, true, 6, saved.origin);
        self.screen.restore_cursor(saved.x, saved.y);
        if saved.margin_wrap {
            self.screen.restore_margin_wrap();
        }
    }

    /// DECSTR, and the first half of RIS: the modes, the pen, the cursor
    /// style, the character sets, modifyOtherKeys and both screens' kitty
    /// keyboard flags, the saved cursors, the top and bottom margins, the
    /// 256 palette colors and, in a build with the bidi feature, the
    /// current paragraph properties, and those of the cursor's paragraph
    /// when the cursor stands at its first position, return to their
    /// initial state; the text, the cursor, the tab stops, mode 69 and the
    /// left and right margins, the colors OSC 10 to 19 set, what XTSAVE
    /// saved and XTSHIFTESCAPE stay, as Ghostty keeps the last two. The
    /// VT510 manual's table of what DECSTR resets leaves out the tab
    /// stops, DECLRMM and DECSLRM.
    fn soft_reset(&mut self) {
        self.screen.reset();
        self.screen.set_pen(Style::DEFAULT);
        self.set_cursor_style(CursorStyle::Default);
        self.input_mode = InputMode::Utf8;
        self.conformance = 62;
        self.charsets = self.default_charsets();
        self.modify_other_keys = 0;
        self.reset_keyboard_flags();
        self.dcs = Dcs::Ignored;
        modes::reset(self, false);
        #[cfg(feature = "bidi")]
        self.reset_paragraph();
        self.saved = [Saved::HOME; 2];
        self.reset_colors(false);
    }

    /// RIS: DECSTR's reset, the modes only RIS resets (mode 69 among them,
    /// which returns the left and right margins to the whole width), a tab
    /// stop every eighth column, every color the
    /// program set, the SGR and color stacks emptied, what XTSAVE saved
    /// cleared and XTSHIFTESCAPE 0, the open link ended, the screen and the
    /// scrollback erased, which gives every row the initial paragraph
    /// properties in a build with the bidi feature, the cursor home, the
    /// blank timeout the host's again, the cursor's blink interval the
    /// default again, OSC 22's shape stacks emptied, and an OSC 50 or
    /// XTWINOPS 8 request the host has not taken dropped.
    fn hard_reset(&mut self) {
        self.soft_reset();
        self.screen.reset_tabs();
        self.xtsave = SavedModes::default();
        self.shift_escape = false;
        self.screen.close_link();
        self.reset_colors(true);
        self.sgr_stack = sgr::Stack::default();
        self.color_stack = color::Stack::default();
        self.screen.erase_screen(Erase::All);
        self.screen.clear_scrollback();
        #[cfg(feature = "images")]
        {
            self.images_reset();
            self.screen.reset_images();
        }
        self.screen
            .set_attribute_extent(crate::screen::Extent::Stream);
        modes::reset(self, true);
        self.screen.move_to(0, 0);
        self.reset_blank_timeout();
        self.reset_cursor_blink_interval();
        self.reset_pointer();
        // A font set or a text area asked for and not yet taken goes with
        // the program that asked, so the host acts on neither after a reset.
        self.font_request = None;
        self.look_trial = None;
        self.grid_request = None;
    }

    /// DECSCL, `CSI Pl ; Pc " p`: a soft reset, then 7-bit input for a
    /// VT100 level (61) and 8-bit input for VT200 to VT400 (62 to 64), with
    /// the input's default mapping.
    fn set_conformance(&mut self, level: Option<u32>) {
        self.soft_reset();
        self.input_mode = match level {
            Some(61) => InputMode::SevenBit,
            Some(62..=64) => InputMode::EightBit,
            _ => InputMode::Utf8,
        };
        if let Some(level @ 61..=64) = level {
            self.conformance = u8::try_from(level).unwrap_or(62);
        }
        self.charsets = self.default_charsets();
    }

    /// BS and CUB: `n` columns left, wrapping back into the row above
    /// while mode 45 and DECAWM are both set.
    fn cursor_back(&mut self, n: usize) {
        if self.modes.reverse_wrap() && self.screen.auto_wrap() {
            self.screen.move_left_reverse_wrap(n);
        } else {
            self.screen.move_left(n);
        }
    }

    /// DECALN, `ESC # 8`, as xterm runs it: origin mode off, the margins
    /// the whole screen, every cell an `E` in the default style, the cursor
    /// home with no pending wrap. The pen keeps its colors and DECSCA's
    /// protection, as xterm's `resetRendition` keeps them, and loses its
    /// other attributes and its underline color, which xterm does not have
    /// and Ghostty drops.
    fn screen_alignment(&mut self) {
        modes::set(self, true, 6, false);
        self.screen.align();
        let pen = *self.screen.pen();
        let mut attrs = Attrs::empty();
        if pen.attrs.contains(Attrs::PROTECTED) {
            attrs.insert(Attrs::PROTECTED);
        }
        self.screen.set_pen(Style {
            fg: pen.fg,
            bg: pen.bg,
            attrs,
            ..Style::DEFAULT
        });
        self.screen.move_to(0, 0);
    }

    /// XTSAVE and XTRESTORE, `CSI ? Pm s` and `CSI ? Pm r`, of each
    /// parameter in order; with every parameter omitted, kitty's empty
    /// list, of every mode.
    fn save_modes(&mut self, params: &Params, save: bool) {
        let run = if save { modes::save } else { modes::restore };
        let listed: Vec<u32> = (0..params.count()).filter_map(|i| params.get(i)).collect();
        if listed.is_empty() {
            return run(self, None);
        }
        for n in listed {
            run(self, Some(n));
        }
    }

    /// XTSHIFTESCAPE, `CSI > Ps s`: 1 asks that Shift reach the program's
    /// mouse reports, and 0 or an omitted `Ps` lets the host take Shift for
    /// itself; another value does nothing, as xterm takes it.
    fn set_shift_escape(&mut self, params: &Params) {
        match params.get(0).unwrap_or(0) {
            0 => self.shift_escape = false,
            1 => self.shift_escape = true,
            _ => {}
        }
    }

    /// SM or RM of each parameter, in order.
    fn set_modes(&mut self, params: &Params, dec: bool, on: bool) {
        for i in 0..params.count() {
            if let Some(n) = params.get(i) {
                modes::set(self, dec, n, on);
            }
        }
    }

    /// The control functions with no private marker and no intermediates.
    fn csi_plain(&mut self, params: &Params, final_byte: u8) {
        let s = &mut self.screen;
        let n = Self::count(params, 0);
        match final_byte {
            b'A' => s.move_up(n, false),
            b'B' => s.move_down(n, false),
            b'C' | b'a' => s.move_right(n),
            b'D' => self.cursor_back(n),
            b'E' => {
                s.move_down(n, false);
                s.move_line_home();
            }
            b'F' => {
                s.move_up(n, false);
                s.move_line_home();
            }
            b'G' | b'`' => s.move_to_column(n.saturating_sub(1)),
            b'd' => s.move_to_row(n.saturating_sub(1)),
            b'e' => s.move_rows_down(n),
            b'H' | b'f' => {
                let col = Self::count(params, 1);
                s.move_to(col.saturating_sub(1), n.saturating_sub(1));
            }
            b'J' | b'K' => self.erase(params, final_byte, Erase::All),
            b'X' => s.erase_chars(n),
            b'@' => s.insert_chars(n),
            b'P' => s.delete_chars(n),
            b'L' => s.insert_lines(n),
            b'M' => s.delete_lines(n),
            b'S' => s.scroll_up(n),
            // XTHIMOUSE takes five parameters, and is refused (ADR-1000).
            b'T' if params.count() == 1 => s.scroll_down(n),
            b'I' => s.tab_right(n),
            b'Z' => s.tab_left(n),
            b'b' => s.repeat(n),
            b'g' => match Self::param(params, 0) {
                0 => s.clear_tab_stop(),
                3 => s.clear_tab_stops(),
                _ => {}
            },
            b'r' => s.set_margins(Self::param(params, 0), Self::param(params, 1)),
            // `CSI s` is DECSLRM while DECLRMM is set, with no parameter
            // the whole width; while it is reset, `CSI s` with no parameter
            // is SCOSC, and `CSI u` with no parameter is always SCORC,
            // saving and restoring the cursor as DECSC and DECRC do
            // (ctlseqs).
            b's' if s.lr_margin_mode() => {
                s.set_lr_margins(Self::param(params, 0), Self::param(params, 1));
            }
            b's' if params.count() == 1 && params.get(0).is_none() => self.save_cursor(),
            b'u' if params.count() == 1 && params.get(0).is_none() => self.restore_cursor(),
            b'h' => self.set_modes(params, false, true),
            b'l' => self.set_modes(params, false, false),
            b'm' => sgr::apply(&mut self.screen, params),
            b'c' if params.get(0).unwrap_or(0) == 0 => self.reply_da1(),
            b'n' => self.reply_dsr(params),
            b't' if params.get(0) == Some(8) => self.request_grid(params),
            b't' => self.reply_window(params),
            b']' => self.console_private(params),
            // DECLL: a console's LEDs are the keyboard's, and stay as the
            // user set them (ADR-1000, ctl.decll).
            _ => {}
        }
    }

    /// The ESC sequences with no intermediates.
    fn esc_plain(&mut self, final_byte: u8) {
        let s = &mut self.screen;
        match final_byte {
            b'D' => s.move_down(1, true),
            b'E' => s.newline(),
            b'H' => s.set_tab_stop(),
            b'M' => s.move_up(1, true),
            b'N' => self.charsets.single_shift(2),
            b'O' => self.charsets.single_shift(3),
            b'n' => self.charsets.lock_left(2),
            b'o' => self.charsets.lock_left(3),
            b'~' => self.charsets.lock_right(1),
            b'}' => self.charsets.lock_right(2),
            b'|' => self.charsets.lock_right(3),
            b'6' => s.back_index(),
            b'7' => self.save_cursor(),
            b'8' => self.restore_cursor(),
            b'9' => s.forward_index(),
            // DECKPAM and DECKPNM set and reset DECNKM's state.
            b'=' => modes::set(self, true, 66, true),
            b'>' => modes::set(self, true, 66, false),
            b'Z' => self.reply_da1(),
            b'c' => self.hard_reset(),
            _ => {}
        }
    }

    /// ED and EL, and with `Erase::Unprotected` DECSED and DECSEL.
    fn erase(&mut self, params: &Params, final_byte: u8, which: Erase) {
        let s = &mut self.screen;
        match (final_byte, Self::param(params, 0)) {
            (b'J', 0) => s.erase_below(which),
            (b'J', 1) => s.erase_above(which),
            (b'J', 2) => s.erase_screen(which),
            (b'J', 3) => s.clear_scrollback(),
            (b'K', 0) => s.erase_line_right(which),
            (b'K', 1) => s.erase_line_left(which),
            (b'K', 2) => s.erase_line(which),
            _ => {}
        }
    }

    /// XTMODKEYS, `CSI > Pp ; Pv m`, for modifyOtherKeys (Pp 4): levels 0
    /// to 2 are taken and Pv omitted is 0; `CSI > m` returns every
    /// resource to its initial value, level 0. The other resources are
    /// xterm's alone and ignored.
    fn set_modify_other_keys(&mut self, params: &Params) {
        match (params.count(), params.get(0), params.get(1)) {
            (1, None, _) | (_, Some(4), None) => self.modify_other_keys = 0,
            (_, Some(4), Some(level @ 0..=2)) => {
                self.modify_other_keys = u8::try_from(level).unwrap_or(0);
            }
            _ => {}
        }
    }
}

impl Consumer for State {
    fn print(&mut self, c: char) {
        let eight_bit = self.input_mode == InputMode::EightBit;
        if let Some(c) = self.charsets.map(c, eight_bit) {
            self.screen.print(c);
        }
    }

    /// Prints a run of printable ASCII as a [`print`](Self::print) of each
    /// byte would, writing as much of it as the screen allows in one step.
    /// Each byte that the step does not take goes through `print`, which
    /// wraps, maps the byte through the character sets and joins a cluster
    /// as it does for any character. The step itself starts only where the
    /// character sets print ASCII as itself.
    ///
    /// Of what pauses the terminal, a print changes only the image work,
    /// which a write of text counts when it cuts a picture. The step
    /// therefore runs only while the screen in use holds no picture that
    /// text cuts. The run stops after any print that leaves the terminal
    /// paused, at the byte where the parser would have stopped if each byte
    /// came alone.
    fn print_ascii(&mut self, run: &[u8]) -> usize {
        let mut taken: usize = 0;
        while let Some(&b) = run.get(taken) {
            self.print(char::from(b));
            taken = taken.saturating_add(1);
            if self.paused() {
                break;
            }
            #[cfg(feature = "images")]
            if self.screen.images().has_cuttable() {
                continue;
            }
            if self.charsets.prints_ascii_as_itself() {
                let rest = run.get(taken..).unwrap_or_default();
                taken = taken.saturating_add(self.screen.print_ascii(rest));
            }
        }
        taken
    }

    fn execute(&mut self, control: u8) {
        // an 8-bit ST runs here after the string it ends, and is no other
        // output between two image strings
        // Text after a control starts a cell of its own.
        if control != 0 {
            self.screen.break_cluster();
        }
        let s = &mut self.screen;
        match control {
            // ENQ answers an empty answerback (ADR-1000), so nothing.
            0x05 => {}
            0x07 if self.modes.bell() => self.bell = true,
            0x08 => self.cursor_back(1),
            0x09 => s.tab_right(1),
            0x0a..=0x0c if self.modes.newline() => s.newline(),
            0x0a..=0x0c => s.move_down(1, true),
            0x0d => s.move_line_home(),
            0x0e => self.charsets.lock_left(1),
            0x0f => self.charsets.lock_left(0),
            // SUB cancels a sequence and shows its error character.
            0x1a => s.print('\u{BF}'),
            0x84 => s.move_down(1, true),
            0x85 => s.newline(),
            0x88 => s.set_tab_stop(),
            0x8d => s.move_up(1, true),
            0x8e => self.charsets.single_shift(2),
            0x8f => self.charsets.single_shift(3),
            0x9a => self.reply_da1(),
            _ => {}
        }
    }

    fn esc_dispatch(&mut self, intermediates: Intermediates, final_byte: u8) {
        // so does the `\` of `ESC \`
        // SCS for a 94-character set: ESC (, ), * or + designates G0 to G3.
        let slot = match intermediates.as_bytes() {
            [] => return self.esc_plain(final_byte),
            [b'#'] if final_byte == b'8' => return self.screen_alignment(),
            [b'#'] => return self.line_size(final_byte),
            [b'('] => 0,
            [b')'] => 1,
            [b'*'] => 2,
            [b'+'] => 3,
            // S7C1T and S8C1T (ESC SP F, ESC SP G) are taken and change
            // nothing: replies stay 7-bit, since a program reading UTF-8
            // takes an 8-bit C1 control for ill-formed text.
            _ => return,
        };
        let eight_bit = self.input_mode == InputMode::EightBit;
        if let Some(set) = Charset::from_final(final_byte, eight_bit) {
            self.charsets.designate(slot, set);
        }
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: Intermediates, final_byte: u8) {
        // Only SGR and DECCARA read sub-parameters; any other sequence
        // carrying them does nothing.
        let reads_subparams = matches!(
            (intermediates.as_bytes(), final_byte),
            (_, b'm') | ([b'$'], b'r')
        );
        if !reads_subparams && params.has_subparams() {
            return;
        }
        match (params.marker(), intermediates.as_bytes(), final_byte) {
            (None, [], _) => self.csi_plain(params, final_byte),
            (Some(b'?'), [], b'J' | b'K') => self.erase(params, final_byte, Erase::Unprotected),
            (Some(b'?'), [], b'h') => self.set_modes(params, true, true),
            (Some(b'?'), [], b'l') => self.set_modes(params, true, false),
            (Some(b'?'), [], b's') => self.save_modes(params, true),
            (Some(b'?'), [], b'r') => self.save_modes(params, false),
            (Some(b'>'), [], b's') => self.set_shift_escape(params),
            (None, [b'$'], b'p') => self.reply_mode(params, false),
            (Some(b'?'), [b'$'], b'p') => self.reply_mode(params, true),
            (None, [b'!'], b'p') => self.soft_reset(),
            (None, [b'"'], b'p') => self.set_conformance(params.get(0)),
            (None, [b'"'], b'q') => self.set_protection(params),
            (None, [b'$'], b'r' | b't' | b'v' | b'x' | b'z' | b'{') => {
                self.rect_op(params, final_byte);
            }
            (None, [b'*'], b'x') => self.set_attribute_extent(params),
            (None, [b'\''], b'}') => self.screen.insert_columns(Self::count(params, 0)),
            (None, [b'\''], b'~') => self.screen.delete_columns(Self::count(params, 0)),
            (None, [b' '], b'q') => {
                if let Some(style) = CursorStyle::from_param(params.get(0).unwrap_or(0)) {
                    self.set_cursor_style(style);
                }
            }
            #[cfg(feature = "bidi")]
            (None, [b' '], b'k') => self.select_path(params),
            #[cfg(feature = "bidi")]
            (None, [b' '], b'S') => self.select_presentation_direction(params),
            (Some(b'>'), [], b'q') if params.get(0).unwrap_or(0) == 0 => self.reply_version(),
            (Some(b'>'), [], b'c') if params.get(0).unwrap_or(0) == 0 => self.reply_da2(),
            (Some(b'='), [], b'c') if params.get(0).unwrap_or(0) == 0 => self.reply_da3(),
            (Some(b'?'), [], b'n') if params.get(0) == Some(6) => self.reply_cursor(true),
            (Some(b'?'), [], b'n') if params.get(0) == Some(996) => self.reply_scheme(),
            (Some(b'?'), [], b'n') if params.get(0) == Some(998) => self.reply_visibility(),
            (Some(b'?'), [], b'S') => self.reply_xtsmgraphics(params),
            (Some(b'>'), [], b'm') if !params.has_subparams() => {
                self.set_modify_other_keys(params);
            }
            (Some(b'?'), [], b'm') if params.get(0) == Some(4) && !params.has_subparams() => {
                self.reply_modify_other_keys();
            }
            (Some(b'>'), [], b'n') if params.get(0) == Some(4) => self.modify_other_keys = 0,
            // The kitty keyboard protocol's flags (ADR-1005, D3 and D5).
            (Some(b'>'), [], b'u') => self.push_keyboard_flags(params),
            (Some(b'<'), [], b'u') => self.pop_keyboard_flags(params),
            (Some(b'='), [], b'u') => self.set_keyboard_flags(params),
            (Some(b'?'), [], b'u') => self.reply_keyboard_flags(),
            (None, [b'#'], b'{' | b'p') => self.push_sgr(params),
            (None, [b'#'], b'}' | b'q') => self.pop_sgr(),
            (None, [b'#'], b'P') => self.push_colors_params(params),
            (None, [b'#'], b'Q') => {
                let scheme = self.scheme();
                self.pop_colors_params(params);
                self.report_scheme_change(scheme);
            }
            (None, [b'#'], b'R') => self.reply_color_stack(),
            _ => {}
        }
    }

    /// A truncated string is dropped whole, as vtium-parse's README asks.
    fn osc_end(&mut self, data: &[u8], truncated: bool, end: StringEnd) {
        if !end.is_complete() || truncated {
            #[cfg(feature = "images")]
            self.image_osc_dropped(data);
            return;
        }
        if let Some(args) = data.strip_prefix(b"52;") {
            self.set_clipboard(args);
        } else if let Some(args) = data.strip_prefix(b"8;") {
            self.screen.set_hyperlink(args);
        } else if let Some(args) = data.strip_prefix(b"133;") {
            self.screen.shell_mark(args);
        } else if let Some(args) = data.strip_prefix(b"66;") {
            self.text_size(args);
        } else if let Some(pt) = data.strip_prefix(b"50;") {
            self.osc_font(pt, end);
        } else if let Some(pt) = data.strip_prefix(b"22;") {
            self.osc_pointer(pt, end);
        } else if !self.osc_display(data) {
            #[cfg(feature = "images")]
            if self.image_osc(data) {
                return;
            }
            let scheme = self.scheme();
            self.osc_color(data, end);
            self.report_scheme_change(scheme);
        }
    }

    fn dcs_hook(&mut self, params: &Params, intermediates: Intermediates, final_byte: u8) {
        #[cfg(feature = "images")]
        if self.image_dcs_hook(params, intermediates, final_byte) {
            self.dcs = Dcs::Image;
            return;
        }
        self.dcs = match (params.marker(), intermediates.as_bytes(), final_byte) {
            (None, [b'$'], b'q') if params.count() == 1 && params.get(0).is_none() => {
                Dcs::Decrqss {
                    text: [0; 2],
                    len: 0,
                    over: false,
                }
            }
            (Some(b'='), [], b's') if params.count() == 1 => match params.get(0) {
                Some(n @ (1 | 2)) => Dcs::SyncUpdate(n),
                _ => Dcs::Ignored,
            },
            _ => Dcs::Ignored,
        };
    }

    fn dcs_put_run(&mut self, run: &[u8]) -> usize {
        #[cfg(feature = "images")]
        if self.dcs == Dcs::Image {
            return self.image_put_run(run);
        }
        self.dcs_put(Chunk::Bytes(run));
        run.len()
    }

    fn dcs_put(&mut self, data: Chunk<'_>) {
        #[cfg(feature = "images")]
        if self.dcs == Dcs::Image {
            self.image_put(data);
            return;
        }
        if let Dcs::Decrqss { text, len, over } = &mut self.dcs {
            match data {
                Chunk::Bytes(bytes) => {
                    for &b in bytes {
                        match text.get_mut(*len) {
                            Some(slot) => {
                                *slot = b;
                                *len = len.saturating_add(1);
                            }
                            None => *over = true,
                        }
                    }
                }
                Chunk::Char(_) => *over = true,
            }
        }
    }

    fn dcs_unhook(&mut self, end: StringEnd) {
        let dcs = core::mem::replace(&mut self.dcs, Dcs::Ignored);
        #[cfg(feature = "images")]
        if dcs == Dcs::Image {
            self.image_end(end);
            return;
        }
        if !end.is_complete() {
            return;
        }
        match dcs {
            Dcs::Decrqss { text, len, over } => {
                let request = if over { None } else { text.get(..len) };
                self.reply_status(request);
            }
            // The same hold as mode 2026, through the mode table.
            Dcs::SyncUpdate(n) => modes::set(self, true, 2026, n == 1),
            Dcs::Ignored => {}
            #[cfg(feature = "images")]
            Dcs::Image => {}
        }
    }

    fn apc_start(&mut self) {
        #[cfg(feature = "images")]
        self.image_apc_start();
    }

    fn apc_put(&mut self, data: Chunk<'_>) {
        #[cfg(feature = "images")]
        self.image_apc_put(data);
        #[cfg(not(feature = "images"))]
        let _ = data;
    }

    fn apc_put_run(&mut self, run: &[u8]) -> usize {
        #[cfg(feature = "images")]
        return self.image_apc_put_run(run);
        #[cfg(not(feature = "images"))]
        run.len()
    }

    fn apc_end(&mut self, end: StringEnd) {
        #[cfg(feature = "images")]
        self.image_apc_end(end);
        #[cfg(not(feature = "images"))]
        let _ = end;
    }

    fn xtgettcap(&mut self, payload: Option<&[u8]>) {
        let reply = self.host.termcap.answer(payload);
        self.reply(Query::Xtgettcap, &reply);
    }

    fn input_mode(&self) -> InputMode {
        self.input_mode
    }

    fn paused(&self) -> bool {
        #[cfg(feature = "images")]
        if self.images_paused() {
            return true;
        }
        self.pause.is_some() || self.pending() >= REPLIES_PENDING_MAX
    }
}
