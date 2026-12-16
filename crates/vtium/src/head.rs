//! Heads (ADR-1401 D1): a terminal for one or more displays, each holding
//! its own session, its pty, its screen and scrollback, and its own grid,
//! laid out over its own displays by the scaled rule ([`crate::layout`])
//! at its own density, zoom and rotation.
//!
//! [`vtium_devices`] maps vtium-platform's identities of a display and of an
//! input into the head file's, which the rules walk. The app holds the
//! heads, places each display in one, and drives each head's session as
//! it drove the seat's one session before heads: each head is one
//! terminal with its own grid.

pub mod chord;
pub mod console;
#[cfg(feature = "images")]
mod image_turn;
pub mod images;
pub(crate) mod look;
#[cfg(feature = "session-processes")]
pub mod mirror;
mod overlays;
pub(crate) mod pointer;
#[cfg(feature = "session-processes")]
pub mod remote;
pub(crate) mod route;
mod rules;
pub(crate) mod session;
mod start;
pub mod view;
pub(crate) mod vt;

use vtium_settings::WhenDisplayLost;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use vtium_font::Font;
use vtium_platform::display::DisplayId;
use vtium_platform::pty::{Pty, Size};
use vtium_render::{
    Config as RenderConfig, DecorationColors, DrawState, Orientation, PointerShape, Profile,
};
use vtium_term::MouseTracking;

use crate::blink::Blink;
use crate::config::{Config, keys};
use crate::deferred::Shown;
use crate::font::{self, Chosen, DisplayFace};
use crate::head::console::{Console, Fit};
use crate::layout::Zoom;
use crate::painter::{Figures, Painter};
use crate::term::requests::Answer;
use crate::term::{Clock, Input, Recolor, Scrollback, Settings as TermSettings, Term};

use pointer::Pointer;
pub(crate) use start::{Frit, place_display};
pub use start::{Start, outcome_notice, rules};
use view::View;

/// The grid before any display is known.
pub const GRID: (usize, usize) = (80, 24);

/// The base font's cell before any font is chosen.
const CELL: (u32, u32) = (8, 16);

/// How long a notice shows with no key reaching its head (ADR-1401 D7,
/// probe 5).
pub const NOTICE_SHOWN: Duration = Duration::from_secs(30);
/// How long a console's program's output waits for the font helper's
/// answer about a character cell before the head says why it paused
/// ([`crate::words::OUTPUT_PAUSED`]).
///
/// References:
/// - Decision 185 of 2026-11-30 (vtium/vtium#477): a notice when a hold
///   lasts past 1 s.
pub const PAUSE_NOTICE_AFTER: Duration = Duration::from_secs(1);

/// The most notices a head shows at once, the newest: an invalid head
/// file's, no keyboard found, the anti-lockout guard's and a rescue.
pub const NOTICES_MAX: usize = 4;

/// How long the kernel's messages show, from the first frame that draws
/// the newest, unless a key reaches their head first (ADR-1401 D15). The
/// box's last line counts it down a second at a time.
pub const KERNEL_SHOWN: Duration = Duration::from_secs(15);

/// The most kernel messages a head shows at once, the newest
/// (ADR-1401 D15).
pub const KERNEL_MAX: usize = 5;

/// The most errors the panic screen lists, the file's first (ADR-1401
/// D7); it counts the rest. `vtium check-config` lists them all.
pub const PANIC_ERRORS_MAX: usize = 3;

/// Whether a head has a display to draw on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Attached {
    /// None yet since the start.
    NotYet,
    Yes,
    /// The last one went.
    Gone,
}

/// One head: its consoles, one shown, its displays, and the shown
/// console's grid.
pub struct Head {
    name: String,
    /// The console shown.
    pub(crate) console: Console,
    /// The other consoles in the ring's order, the shown one's place among
    /// them at [`Head::at`].
    pub(crate) hidden: Vec<Console>,
    /// The shown console's place in the ring.
    pub(crate) at: usize,
    /// The next console's id: a head numbers its consoles from 1 as it
    /// opens them and never reuses a number (ADR-1401 D5).
    next_id: u64,
    /// A new console's `font-size`, as configured: in points, or `0`.
    configured: (Option<u32>, bool),
    /// The consoles the head opens at its start, its file's `consoles`
    /// within the caps.
    pub(crate) wanted: usize,
    /// The configuration its consoles' command is read from, where the
    /// head's section sets its own `login`: the top level's with the
    /// head's sections over it.
    pub(crate) login: Option<Config>,
    /// What the head shows while its shown console's session has ended,
    /// from the catalog: the roaming chord's keys while no other console of
    /// the head runs, else the console chord's.
    ended_notice: String,
    ended_notice_console: String,
    /// vtium.conf sets `osd = silent`: the head draws none of vtium's
    /// ordinary notices, the ended session's included. The caller logs
    /// each one, and the kernel's messages still show.
    silent: bool,
    /// vtium's notices to the head (ADR-1401 D7), each once and at most
    /// [`NOTICES_MAX`], the oldest going first, until a key reaches the
    /// head or [`NOTICE_SHOWN`] after they are first drawn, when they end.
    notices: Vec<String>,
    /// The countdown's notice of a trial of a new configuration (ADR-1401
    /// D12), above everything else the head shows, while the countdown
    /// runs. A key does not end it, and `osd = silent` does not hide it.
    trial_notice: Option<String>,
    /// When the shown console's program's output began to wait for the
    /// font helper's answer about a character cell, while it waits.
    held_since: Option<Instant>,
    /// The head shows [`crate::words::OUTPUT_PAUSED`]: the output has
    /// waited past [`PAUSE_NOTICE_AFTER`].
    paused: bool,
    /// The kernel's messages the head shows (ADR-1401 D15), oldest first,
    /// at most [`KERNEL_MAX`]. A key reaching the head ends them with its
    /// notices.
    kernel: Vec<String>,
    /// When the kernel's messages go: [`KERNEL_SHOWN`] after the first
    /// frame that draws the newest, armed at that frame.
    kernel_due: Option<Instant>,
    /// The seconds left that the box's last line shows.
    kernel_left: u64,
    /// What the head shows of its own as one text, a line each: that the
    /// shown console's session ended, above the notices, above the
    /// kernel's messages and the line that says a key hides them.
    shown: String,
    /// When the notices end, armed at their first frame; an ended head's
    /// notice keeps no time.
    pub(crate) notice_due: Option<Instant>,
    /// The on-screen display shows (ADR-1401 D5): since a change, until
    /// its time runs out.
    pub(crate) osd_shown: bool,
    /// When the on-screen display goes, armed at its first frame.
    pub(crate) osd_due: Option<Instant>,
    /// The shown console's id and the number of consoles at the last
    /// frame: a difference is a change the on-screen display shows.
    pub(crate) osd_seen: Option<(u64, usize)>,
    /// The on-screen display's dot, while it shows under `osd = minimal`.
    pub(crate) mark: Option<vtium_render::Mark>,
    /// The on-screen display's line, while it shows under `osd = full`,
    /// or its brief line while that shows.
    pub(crate) status: Option<String>,
    /// The on-screen display's brief line, which answers one press of the
    /// open chord at a cap, until `brief_due` (ADR-1401 D5). Only
    /// [`Head::show_brief`] sets it, which sets none under `osd = off` or
    /// `osd = silent`.
    brief: Option<String>,
    /// When the brief line goes, armed at its first frame.
    brief_due: Option<Instant>,
    /// The colors of the notices and the on-screen display, which
    /// vtium.conf sets for every head (ADR-1401 D5).
    overlay_colors: view::OverlayColors,
    /// What the head does when it loses its last display (ADR-1401 D8).
    pub(crate) when_display_lost: WhenDisplayLost,
    /// How the head's displays draw a scroll, as `scroll-draw` asks.
    pub(crate) scroll_draw: view::ScrollDraw,
    /// When its sessions hang up, while it has no display.
    pub(crate) hangup_due: Option<Instant>,
    pub(crate) views: BTreeMap<(PathBuf, DisplayId), View>,
    /// The label `identify` shows on each display of the head, `Left
    /// monitor · desk`, by the display, and when it goes, armed at the
    /// first frame that draws it. A display whose view is made again, as
    /// at a VT's acquire, keeps its label (`app/identify.rs`).
    pub(crate) labels: BTreeMap<(PathBuf, DisplayId), (String, Option<Instant>)>,
    /// What each console's running program was told about 24-bit color
    /// when it started, which [`session::Colorterm`] keeps.
    colorterm: session::Colorterm,
    pub(crate) attached: Attached,
    /// Every display of the head draws at once at the end of the turn.
    pub(crate) draw_now: bool,
    pub(crate) text_due: Option<Instant>,
    pub(crate) cursor_due: Option<(Instant, Duration)>,
    pub(crate) pointer: Pointer,
    /// A keyboard delivers to the head: its terminal has mode 1004's
    /// focus.
    pub(crate) focused: bool,
    /// The mouse tracking the program asked for, last seen: a change
    /// clears the selection.
    tracking: MouseTracking,
    /// The frit the head's look names with `font-name` (ADR-1403 D5),
    /// `None` for the top level's own choice.
    pub(crate) font_name: Option<String>,
    /// The look the head draws, built in or written, which gives the head
    /// its chain of text fonts: `default` for a head made otherwise than
    /// from vtium.conf's heads.
    ///
    /// References:
    /// - ADR-1204 D16: which look a head draws.
    pub(crate) drawing: crate::font::Drawing,
    /// The chain of text fonts the head draws from, built when the head's
    /// font is chosen ([`crate::font::chain`]); `None` while no font is
    /// chosen, and where the head draws the built-in font with no chain.
    pub(crate) chain: Option<crate::font::Chain>,
    /// The keys the head's sections set over the top level, each once at
    /// the most specific level that sets it (ADR-1403 D5), which
    /// [`Config::for_head`] lays over the configuration wherever the
    /// console reads a key a section may set.
    pub(crate) settings: Vec<vtium_settings::Setting>,
    /// The vtlook the head draws with, chosen when vtium makes the head
    /// from the head file ([`crate::head::session::heads`]), and again at
    /// the head's first session end after the batch changed. A head made
    /// otherwise draws the built-in vtlook.
    pub(crate) vtlook: look::Chosen,
    /// How many times the console had found the batch changed when the
    /// head last caught up with it, at the head's making or at a session
    /// end. A head behind the console's count resolves its font and
    /// chooses its vtlook again at its next session end.
    pub(crate) batch: u64,
    /// The settings record the head gives each console it opens, which
    /// vtium.conf gives a console's terminal. Its palette is the head's
    /// configured palette: the one its look's `palette` names, else the
    /// top level's. Each console of the head starts with it, and the color
    /// resets return its colors to it: OSC 104, OSC 110 to 114, 117 and
    /// 119, OSC 21's resets, DECSTR and RIS.
    ///
    /// References:
    /// - ADR-1205 D10: the look's palette is the head's configured palette.
    pub(crate) term_settings: TermSettings,
    /// The base font's height; each display may draw larger
    /// ([`crate::layout::layout`]).
    pub(crate) font_size: u32,
    /// `font-size` in points: the base height follows the displays'
    /// density, until a zoom.
    pub(crate) points: Option<u32>,
    /// `font-size=0`: the base height follows the smallest display, until
    /// a zoom.
    pub(crate) auto_size: bool,
    /// The grid, in columns and rows, that a program asked for with
    /// XTWINOPS 8 (`app/window_ops.rs`), which the shown console keeps
    /// until a zoom or its session's end; `None` while the grid fills the
    /// displays.
    pub(crate) asked: Option<(usize, usize)>,
    /// A zoom whose step through a font set's strikes waits for a late
    /// answer from the font helper, in the direction it was asked. vtium
    /// takes the step at the turn that takes the answer
    /// (`app/window_ops.rs`); `None` while no zoom waits. A text area
    /// request that waits is the console's own ([`Term::sizing`]).
    pub(crate) zoom_waits: Option<Zoom>,
    /// The height at which the log last said that a zoom out stops at the
    /// font's smallest height, so a key held there logs the stop once.
    pub(crate) zoom_stop_logged: Option<u32>,
    /// A `font-size` other than 0 is configured, and the head's look
    /// states no cell.
    sized: bool,
    /// The cell the head's look states, `cell`, which the frit the head
    /// draws takes over its own `cell=` (ADR-1403 D5).
    look_cell: Option<vtium_font::Cell>,
    /// The frits' directory, `font-frits`, whose layers' roles the rule
    /// checker reads ([`Head::rule_findings`]).
    frits: std::path::PathBuf,
    /// `font-line-spacing`, vtium.conf's or the head's look's, which
    /// overrides the frit's `line-spacing=` (ADR-1302 D13); `None` when
    /// neither sets it.
    pub(crate) line_spacing: Option<u32>,
    /// `font-ligatures`, vtium.conf's or the head's look's: whether a run
    /// of ASCII symbols draws as the font's ligature.
    ///
    /// References:
    /// - ADR-1308 D8: the programming ligatures and their setting.
    ligatures: bool,
    /// Where the grid sits on the head's displays, from the head's
    /// configured `smooth-scroll` and `partial-row` ([`placement`]).
    placement: vtium_render::Placement,
    /// The pacing of smooth scrolling, from the head's configuration
    /// ([`pacing`]), which a display's slide takes while its console's
    /// DECSCLM asks for smooth scroll.
    #[cfg(feature = "smooth-scroll")]
    pub(crate) pacing: crate::slide::Pacing,
    /// The moves of the view through the scrollback that the person asked
    /// for, counted since the head started. A display that slides tells
    /// the person's scroll from the program's output, and a jump to a
    /// prompt from a scroll, by these counts' change between its frames.
    #[cfg(feature = "smooth-scroll")]
    pub(crate) view_moves: crate::head::view::ViewMoves,
    /// The lag of the picture on the head's first display that slides, in
    /// the pixels of the base cell, which the pointer maps through: 0
    /// while no display slides.
    ///
    /// References:
    /// - ADR-1310 D11: the pointer names the cell the display shows under it.
    #[cfg(feature = "smooth-scroll")]
    pub(crate) lag: i64,
    /// The base font was found once: a later failure keeps it.
    pub(crate) has_font: bool,
    /// The base font's size step, which a zoom takes.
    pub(crate) step: u32,
    /// The base font's cell, the grid's and the pty's.
    pub(crate) cell: (u32, u32),
    /// The font set, chosen at the head's first display and switched by
    /// OSC 50; a frit's store is the one every head drawing it shares
    /// ([`Frit`]).
    pub(crate) font: Option<Chosen>,
    /// The frit vtium made on the fly for the font the configuration
    /// gives the head, where no frit bears its name (ADR-1200 D9): kept
    /// while the head draws another font, so that OSC 50 switches back to
    /// it by the name its query reported (D5).
    pub(crate) made: Option<crate::helper::FritText>,
    /// The name of the font on screen, as [`Head::name_font`] last gave
    /// it to the shown console; `None` until the head first lays out its
    /// font. A console the head opens later takes it too.
    named: Option<String>,
    /// The font changed: every display's renderer is rebuilt.
    pub(crate) refont: bool,
    /// Link hints while they are on, on the shown console: the letters
    /// typed so far ([`crate::hints`]).
    pub(crate) hints: Option<crate::hints::Hints>,
    /// vtium's note on the overlay row shows, that no link is on the
    /// screen or what a link hint copied, until the next key press or
    /// pointer movement.
    note_shows: bool,
    /// OSC 50's refusals since its last switch: only the first is logged.
    pub(crate) font_refused: u64,
    /// The console the last OSC 50 switch came from, while the head draws
    /// the font it chose: the end of that console's session, or of the
    /// session in the head's only console, returns the head to its
    /// configured font (ADR-1201 D11).
    pub(crate) switched: Option<u64>,
    /// vtium-config's live trial on the shown console, while it runs.
    pub(crate) trial: Option<crate::app::trial::Trial>,
    /// The size the head drew before the first trial that `k` kept, which
    /// the next plain OSC 50 switch gives back, as when vtium-config
    /// leaves; `None` while no kept trial changed the size, and again once
    /// the session it was kept in ends.
    pub(crate) kept_size: Option<Fit>,
    /// Root's grant that a kept trial left the head drawing under, while
    /// the head draws its font; `None` again once the head switches to
    /// another font or the session it was kept in ends.
    pub(crate) kept_grant: Option<crate::app::trial::KeptGrant>,
    pub(crate) orientation: Orientation,
    pub(crate) grid: (usize, usize),
    /// Runs before each of the head's frames is composed: a test's
    /// stand-in for a slow draw.
    pub(crate) draw_hook: Option<DrawHook>,
    /// The head's render thread, started at its first frame; `None` after
    /// it could not start, when the loop composes the head's frames.
    pub(crate) painter: Option<Painter>,
    pub(crate) painter_refused: bool,
    pub(crate) figures: Figures,
    /// The head's frame clock, which says which of its displays ask for a
    /// clock frame and the tick each takes, under the `look-clock` the
    /// head's configuration gave it.
    ///
    /// References:
    /// - ADR-1305 D1: one clock for each head.
    #[cfg(all(feature = "gpu", feature = "filters"))]
    pub(crate) frame_clock: crate::frame_clock::FrameClock<(PathBuf, DisplayId)>,
    /// `look-clock` from the head's configuration, which the loop gives
    /// the frame clock at each turn.
    #[cfg(all(feature = "gpu", feature = "filters"))]
    pub(crate) look_clock: crate::config::LookClock,
    /// The head's vtlook changed since the loop last told the frame clock,
    /// which then starts every animation again from time 0.
    #[cfg(all(feature = "gpu", feature = "filters"))]
    pub(crate) look_changed: bool,
    /// The screen the display guard lights for a notice alone under the
    /// closed policy ([`Head::notice_screen`]).
    pub(crate) notice_only: bool,
    /// A reload removed or renamed the head while it held sessions: it
    /// keeps its displays, its inputs, its consoles and the configuration
    /// it ran until its last session ends, and a console whose session
    /// ends closes rather than starting a new one.
    ///
    /// References:
    /// - ADR-1406 D6: a change that would end sessions.
    pub(crate) kept_for_sessions: bool,
    /// The report the notice screen shows, the panic screen's.
    report: Option<vtium_render::NoticeReport>,
    /// The font set, cell, grid and palette that vtium last logged for
    /// the head ([`crate::app::head_line`]); `None` until the head's first
    /// line.
    pub(crate) said: Option<crate::app::head_line::Said>,
    /// What the image keys give the head's consoles (ADR-1100 D11).
    #[cfg(feature = "images")]
    pub(crate) image_settings: images::Settings,
    /// The login picture the head's look or the top level names.
    ///
    /// References:
    /// - ADR-1100 D17, "The keys": the picture's keys are look keys and
    ///   top-level keys.
    #[cfg(feature = "images")]
    pub(crate) login_image: images::Login,
}

/// A console's terminal for `config`, on [`GRID`], made from the settings
/// record [`terminal_settings`] reads, with the top level's palette and
/// the scrollback bounds [`scrollback`] gives for `lines` and `bytes`.
pub(crate) fn terminal(config: &Config, lines: (usize, usize), bytes: usize, clock: Clock) -> Term {
    let settings = terminal_settings(config, scrollback(config, lines, bytes), config.palette());
    settings.terminal(GRID, clock)
}

/// A console's scrollback bounds under `config`: the cap and the length
/// `lines` gives, and `bytes`, the scrollback memory when the
/// configuration sets `sb-memory`. Left to its default, the budget follows
/// the console's grid, as vtium-term works it out at each resize, and
/// `bytes` is the most it may be.
pub(crate) fn scrollback(config: &Config, lines: (usize, usize), bytes: usize) -> Scrollback {
    Scrollback {
        cap: lines.0,
        lines: lines.1,
        bytes,
        memory_set: crate::config::budget::sb_memory_set(config),
    }
}

/// The settings record a console's terminal takes from `config`, with the
/// scrollback bounds `scrollback` and the palette `palette`. Every build
/// reads `text-direction` and the image keys. A build without right-to-left
/// text does nothing with the direction, and a build without images does
/// nothing with the image keys.
///
/// References:
/// - ADR-1004 D13: `text-direction`, and the build without bidi.
/// - ADR-1006 D8: `cluster-width`, what a syllable with a spacing vowel sign or a virama conjunct takes.
pub(crate) fn terminal_settings(
    config: &Config,
    scrollback: Scrollback,
    palette: vtium_term::Palette,
) -> TermSettings {
    let direction = config.text(&keys::TEXT_DIRECTION);
    #[cfg(not(feature = "bidi"))]
    let _ = direction;
    let pictures = images::Settings::read(config);
    #[cfg(not(feature = "images"))]
    let _ = pictures;
    TermSettings {
        scrollback,
        backspace_delete: config.switch(&keys::BACKSPACE_DELETE),
        cursor_blink: config.switch(&keys::BLINK),
        blink: Blink::configured(config),
        blink_full: crate::blink::text_blink(config).style == vtium_render::BlinkStyle::Full,
        palette,
        font_ops: config.switch(&keys::ALLOW_FONT_OPS),
        window_ops: config.switch(&keys::ALLOW_WINDOW_OPS),
        display_ops: config.switch(&keys::ALLOW_DISPLAY_OPS),
        #[cfg(feature = "bidi")]
        text_direction: match direction {
            Some("rtl") => vtium_term::TextDirection::Rtl,
            Some("auto") => vtium_term::TextDirection::Auto,
            _ => vtium_term::TextDirection::Ltr,
        },
        cluster_width: match config.text(&keys::CLUSTER_WIDTH) {
            Some("single") => vtium_term::ClusterWidth::Single,
            _ => vtium_term::ClusterWidth::Double,
        },
        term: config.text(&keys::TERM).unwrap_or_default().to_owned(),
        #[cfg(feature = "smooth-scroll")]
        smooth_scroll: config.text(&keys::SMOOTH_SCROLL) == Some("on"),
        sync_timeout: Duration::from_millis(config.number(&keys::SYNC_TIMEOUT).unwrap_or(200)),
        #[cfg(feature = "images")]
        image_limits: images::limits(&pictures),
    }
}

/// The scrollback memory each console takes (ADR-1401 D10): `sb-memory`,
/// at most `cap`, the most `sb-memory` may be on the machine, shared
/// among the most consoles every head may hold: `consoles`, or the
/// `heads` when more, since each head keeps its first console. All of
/// them together stay within `cap`.
pub(crate) fn console_scrollback(
    sb_memory: usize,
    cap: u64,
    consoles: usize,
    heads: usize,
) -> usize {
    let most = u64::try_from(consoles.max(heads)).unwrap_or(u64::MAX);
    let share = cap.checked_div(most).unwrap_or(cap);
    sb_memory.min(usize::try_from(share).unwrap_or(usize::MAX))
}

/// The bytes each frit's glyph store holds: `store`, the machine's store
/// limit, shared among the `heads`, since a head draws one frit at a
/// time, so every frit's store together stays within `store`.
pub(crate) fn frit_store(store: u64, heads: usize) -> u64 {
    store
        .checked_div(u64::try_from(heads).unwrap_or(u64::MAX))
        .unwrap_or(store)
}

/// A pty's size for `grid` in cells of `cell` pixels.
fn pty_size(grid: (usize, usize), cell: (u32, u32)) -> Size {
    Size {
        cols: u16::try_from(grid.0).unwrap_or(u16::MAX),
        rows: u16::try_from(grid.1).unwrap_or(u16::MAX),
        cell_width: cell.0,
        cell_height: cell.1,
    }
}

/// The text of `console`'s screen rows.
#[cfg(any(test, feature = "test-hooks"))]
fn screen_text(console: &Console) -> Vec<String> {
    use vtium_term::Content;
    console
        .session
        .term()
        .terminal
        .screen()
        .lines()
        .iter()
        .map(|line| {
            line.cells()
                .iter()
                .map(|c| match c.content() {
                    Content::Char(ch) => ch,
                    Content::Empty | Content::Cluster(_) => ' ',
                })
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

/// The size a console of a head draws at, from the `font-size` of the
/// head's configuration `config`, the one [`Config::for_head`] gives, so
/// its look's size wins over the top level's (ADR-1403 D5): in points,
/// unless `font-size=0` or unset picks it from the displays; and whether
/// a `font-size` other than 0 is configured. A cell the head's look
/// states wins over the top level's `font-size`, since the look is the
/// more specific level (ADR-1200 D16): the head then draws at that cell's
/// height, as at `font-size=0` with a frit that states a cell, and counts
/// as sized by none. [`Config::for_head`] has already dropped a look's
/// cell where the same look sets a `font-size`.
pub(crate) fn configured_size(config: &Config) -> (Option<u32>, bool, bool) {
    if look_cell(config).is_some() {
        return (None, true, false);
    }
    let size = config.number(&keys::FONT_SIZE);
    let points = size
        .filter(|&n| n != 0)
        .map(|n| u32::try_from(n).unwrap_or(u32::MAX));
    let auto_size = size.unwrap_or(0) == 0;
    (points, auto_size, !auto_size)
}

/// Where the grid sits on a display of a head whose configuration is
/// `config`. Smooth scrolling is on for the head when its `smooth-scroll`,
/// from its own section, its look's or the top level, is `on` in a build
/// with the `smooth-scroll` feature. The grid then sits at the bottom, and
/// the spare lines above it show what `partial-row` says. Otherwise vtium
/// centres the grid on both axes. A program that switches DECSCLM changes
/// only whether a scroll slides, so the layout never moves with it.
///
/// References:
/// - ADR-1310 D7: `smooth-scroll` at three levels, the head's winning, and `partial-row`.
/// - ADR-1310 D10, "Every build": the configured key sets the placement, and DECSCLM does not.
/// - ADR-1310 D12, "With smooth scrolling off": the grid centred on both axes.
pub(crate) fn placement(config: &Config) -> vtium_render::Placement {
    use vtium_render::{PartialRow, Placement};
    let partial = match config.text(&keys::PARTIAL_ROW) {
        Some("blank") => PartialRow::Blank,
        Some("fade") => PartialRow::Fade,
        _ => PartialRow::History,
    };
    let on = config.text(&keys::SMOOTH_SCROLL) == Some("on");
    match cfg!(feature = "smooth-scroll") && on {
        true => Placement::Bottom(partial),
        false => Placement::Centred,
    }
}

/// The pacing of smooth scrolling for the head whose configuration is
/// `config`: the catch-up time, the minimum speed and the maximum delay
/// from `smooth-scroll-catch-up`, `smooth-scroll-min-speed` and
/// `smooth-scroll-max-delay`. The head keeps it whether its
/// `smooth-scroll` is on or off, since a program can ask for smooth scroll
/// with DECSCLM on a console whose key is off.
///
/// References:
/// - ADR-1310 D7: the three keys, at the top level and for each head.
/// - ADR-1310 D8: DECSCLM switches the slide after the key sets its start.
#[cfg(feature = "smooth-scroll")]
pub(crate) fn pacing(config: &Config) -> crate::slide::Pacing {
    let default = crate::slide::Pacing::default();
    let ms = |key: &vtium_settings::keys::Key, or: Duration| {
        config.number(key).map_or(or, Duration::from_millis)
    };
    crate::slide::Pacing {
        catch_up: ms(&keys::SMOOTH_SCROLL_CATCH_UP, default.catch_up),
        min_speed: config
            .number(&keys::SMOOTH_SCROLL_MIN_SPEED)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(default.min_speed),
        max_delay: ms(&keys::SMOOTH_SCROLL_MAX_DELAY, default.max_delay),
    }
}

/// The cell the head's look states, from the head's configuration
/// `config`, the one [`Config::for_head`] gives.
pub(crate) fn look_cell(config: &Config) -> Option<vtium_font::Cell> {
    config
        .size(&keys::CELL)
        .map(|(width, height)| vtium_font::Cell { width, height })
}

/// What [`Head`]'s `draw_hook` runs.
pub type DrawHook = std::sync::Arc<dyn Fn() + Send + std::marker::Sync>;

impl Head {
    /// The head `name` for its configuration `config`, the one
    /// [`Config::for_head`] gives for the keys `settings` its sections set,
    /// its one console's terminal `term`: it draws at `config`'s
    /// `font-size`, its look's where its look sets one (ADR-1401 D3,
    /// ADR-1403 D5), and its session starts at its first display. The
    /// settings record the head gives its consoles names no scrollback,
    /// as for a terminal made with none, which a notice screen and the
    /// tests make; [`Head::with_scrollback`] names it.
    pub(crate) fn new(
        name: &str,
        config: &Config,
        settings: Vec<vtium_settings::Setting>,
        term: Term,
    ) -> Head {
        Head::with_scrollback(name, config, settings, term, Scrollback::default())
    }

    /// [`Head::new`], whose consoles' terminals are made with the
    /// scrollback bounds `scrollback`, which the settings record the head
    /// gives its consoles carries.
    pub(crate) fn with_scrollback(
        name: &str,
        config: &Config,
        settings: Vec<vtium_settings::Setting>,
        term: Term,
        scrollback: Scrollback,
    ) -> Head {
        let own = |key: &keys::Key| {
            settings
                .iter()
                .find(|s| s.key.name == key.name)
                .map(|s| s.value.clone())
        };
        let font_name = own(&keys::FONT_NAME);
        #[cfg(not(feature = "images"))]
        images::login_unsupported(config);
        let bindings = crate::grab::Bindings::of(config);
        let (points, auto_size, sized) = configured_size(config);
        let fit = Fit {
            grid: GRID,
            font_size: 0,
            cell: CELL,
            points,
            auto_size,
            asked: None,
        };
        let palette = look::palette(config, term.palette().clone());
        let term_settings = terminal_settings(config, scrollback, palette);
        let mut console = Console::new(1, term, fit);
        console
            .session
            .take_settings(term_settings.clone(), Recolor::Now);
        Head {
            name: name.to_owned(),
            console,
            hidden: Vec::new(),
            at: 0,
            next_id: 2,
            configured: (points, auto_size),
            wanted: 1,
            login: None,
            ended_notice: crate::notice::words::session_ended(&bindings),
            ended_notice_console: crate::notice::words::session_ended_console(&bindings),
            silent: crate::osd::silent(config),
            notices: Vec::new(),
            trial_notice: None,
            held_since: None,
            paused: false,
            kernel: Vec::new(),
            kernel_due: None,
            kernel_left: KERNEL_SHOWN.as_secs(),
            shown: String::new(),
            notice_due: None,
            osd_shown: false,
            osd_due: None,
            osd_seen: None,
            mark: None,
            status: None,
            brief: None,
            brief_due: None,
            overlay_colors: view::OverlayColors::configured(config),
            when_display_lost: WhenDisplayLost::Keep,
            scroll_draw: view::ScrollDraw::configured(config),
            hangup_due: None,
            views: BTreeMap::new(),
            labels: BTreeMap::new(),
            colorterm: session::Colorterm::default(),
            attached: Attached::NotYet,
            draw_now: false,
            text_due: None,
            cursor_due: None,
            pointer: Pointer::default(),
            focused: false,
            tracking: MouseTracking::Off,
            font_name,
            drawing: crate::font::Drawing::default(),
            chain: None,
            vtlook: look::Chosen::default(),
            batch: 0,
            term_settings,
            settings,
            font_size: 0,
            points,
            auto_size,
            asked: None,
            zoom_waits: None,
            zoom_stop_logged: None,
            sized,
            look_cell: look_cell(config),
            frits: crate::font::frits(config),
            line_spacing: config.font_line_spacing().map(u32::from),
            ligatures: config.font_ligatures(),
            placement: placement(config),
            #[cfg(feature = "smooth-scroll")]
            pacing: pacing(config),
            #[cfg(feature = "smooth-scroll")]
            view_moves: crate::head::view::ViewMoves::default(),
            #[cfg(feature = "smooth-scroll")]
            lag: 0,
            has_font: false,
            step: 16,
            cell: CELL,
            font: None,
            made: None,
            named: None,
            refont: false,
            hints: None,
            note_shows: false,
            font_refused: 0,
            switched: None,
            trial: None,
            kept_size: None,
            kept_grant: None,
            orientation: Orientation::Normal,
            kept_for_sessions: false,
            grid: GRID,
            draw_hook: None,
            painter: None,
            painter_refused: false,
            figures: Figures::default(),
            #[cfg(all(feature = "gpu", feature = "filters"))]
            frame_clock: crate::frame_clock::FrameClock::new(config.look_clock()),
            #[cfg(all(feature = "gpu", feature = "filters"))]
            look_clock: config.look_clock(),
            #[cfg(all(feature = "gpu", feature = "filters"))]
            look_changed: false,
            notice_only: false,
            report: None,
            said: None,
            #[cfg(feature = "images")]
            image_settings: images::Settings::read(config),
            #[cfg(feature = "images")]
            login_image: images::Login::read(config, images::Settings::read(config).graphic),
        }
    }

    /// The head's name, as its `[display-group NAME]` gives it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Drops each of the head's displays that `gone` names, and tells the
    /// render thread, whose GPU path frees what it kept for each one.
    /// Gives whether any went.
    pub(crate) fn drop_views(&mut self, gone: impl Fn(&(PathBuf, DisplayId)) -> bool) -> bool {
        let keys: Vec<_> = self.views.keys().filter(|k| gone(k)).cloned().collect();
        for key in &keys {
            self.views.remove(key);
        }
        if let Some(painter) = &mut self.painter {
            for key in &keys {
                painter.forget(key.clone());
            }
        }
        !keys.is_empty()
    }

    /// Whether the head has a display.
    pub(crate) fn has_display(&self) -> bool {
        !self.views.is_empty()
    }

    /// Stops the head for good: every console's pty closed, every display
    /// dropped, no hang-up waiting, and no display attached since.
    pub(crate) fn stop(&mut self) {
        for console in self.consoles_mut() {
            console.session.set_pty(None);
        }
        self.drop_views(|_| true);
        self.hangup_due = None;
        self.attached = Attached::NotYet;
    }

    /// The line of the head's frame times and key-to-present times, once
    /// it is due at `now`.
    pub(crate) fn figures_line(&mut self, now: std::time::Instant) -> Option<String> {
        let echoes = self.console.session.echo_figures();
        self.figures.line(&self.name, echoes, now)
    }

    /// The head's grid.
    pub fn grid(&self) -> (usize, usize) {
        self.grid
    }

    /// Each display's font cell, in the order of the head's displays.
    pub fn cells(&self) -> Vec<(u32, u32)> {
        self.views
            .values()
            .map(|v| {
                let c = v.cell();
                (c.width, c.height)
            })
            .collect()
    }

    /// The shown console's terminal, for tests.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn term(&self) -> &Term {
        self.console.session.term()
    }

    /// The shown console's pty, while its command runs.
    pub fn pty(&self) -> Option<&Pty> {
        self.console.session.pty()
    }

    /// Whether a console's command has started.
    pub fn started(&self) -> bool {
        self.consoles().any(Console::started)
    }

    /// Whether every console's program ended under `oneshot`, so the head
    /// runs no session any more (ADR-1401 D1).
    pub(crate) fn ended(&self) -> bool {
        self.consoles().all(|c| c.ended)
    }

    /// The head's consoles, the shown one first.
    pub(crate) fn consoles(&self) -> impl Iterator<Item = &Console> {
        std::iter::once(&self.console).chain(&self.hidden)
    }

    /// The head's consoles, the shown one first.
    pub(crate) fn consoles_mut(&mut self) -> impl Iterator<Item = &mut Console> {
        std::iter::once(&mut self.console).chain(&mut self.hidden)
    }

    /// The console `id`, shown or hidden.
    pub(crate) fn console_mut(&mut self, id: u64) -> Option<&mut Console> {
        self.consoles_mut().find(|c| c.id == id)
    }

    /// How many consoles the head has.
    pub fn console_count(&self) -> usize {
        self.hidden.len().saturating_add(1)
    }

    /// The shown console's place among the head's, in the order they were
    /// opened.
    pub fn shown_console(&self) -> usize {
        self.at
    }

    /// Whether a console of the head, shown or hidden, holds a
    /// setBackground or setForeground that the seat has not taken yet.
    pub fn display_requested(&self) -> bool {
        self.consoles().any(|c| c.session.display_requested())
    }

    /// Where the pointer is on the head's grid, in its pixels, while shown.
    pub fn pointer(&self) -> Option<(u32, u32)> {
        self.pointer
            .visible
            .then_some((self.pointer.x, self.pointer.y))
    }

    /// How the shown console fits the displays.
    pub(crate) fn fit(&self) -> Fit {
        Fit {
            grid: self.grid,
            font_size: self.font_size,
            cell: self.cell,
            points: self.points,
            auto_size: self.auto_size,
            asked: self.asked,
        }
    }

    /// A new console's fit: the shown one's grid, at the configured
    /// `font-size`, filling the displays.
    pub(crate) fn fresh_fit(&self) -> Fit {
        let (points, auto_size) = self.configured;
        Fit {
            points,
            auto_size,
            asked: None,
            ..self.fit()
        }
    }

    /// A new console `id` of the head, on the terminal `term`, at a
    /// [`Head::fresh_fit`]. Its session takes the head's settings record,
    /// with the head's palette as the one it is configured with. Once the
    /// head has laid out its font, the terminal also takes the name of the
    /// font on screen and the cell and display size of the fit it starts
    /// in. A console that the head opens hidden then answers OSC 50's query
    /// and the size reports in pixels before it is first shown, and the
    /// name and the cell describe the same font.
    pub(crate) fn fresh_console(&self, id: u64, term: Term) -> Console {
        let fit = self.fresh_fit();
        let mut console = Console::new(id, term, fit);
        console
            .session
            .take_settings(self.term_settings.clone(), Recolor::Now);
        if let Some(name) = &self.named {
            let session = &mut console.session;
            session.answer(Answer::FontName(name));
            session.input(Input::Size {
                cell: fit.cell,
                display: self.pixels(fit.grid),
            });
        }
        console
    }

    /// Gives each console of the head the head's settings record again,
    /// after the record changed. A palette that changed reaches the colors
    /// a running program draws in as `recolor` says.
    pub(crate) fn resettle(&mut self, recolor: Recolor) {
        let settings = self.term_settings.clone();
        for console in self.consoles_mut() {
            console.session.take_settings(settings.clone(), recolor);
        }
    }

    /// Names the font `name` that the head draws on the shown console and
    /// on each console the head opens later. OSC 50's query reports the
    /// font by a name OSC 50 takes, or by no name, as for a font file's
    /// path or a family.
    ///
    /// A hidden console keeps the grid and the cell it last drew in, so it
    /// keeps that font's name too, and its OSC 50 query and its cell-size
    /// reports describe the same font. Every switch of the console shown
    /// lays the head out again, which names the font on the console that
    /// the switch shows, so its name and its cell change together.
    ///
    /// References:
    /// - ADR-1200 D5: the name OSC 50's query reports.
    /// - ADR-1401 D1: a hidden console keeps its own grid and cell.
    pub(crate) fn name_font(&mut self, name: &str) {
        self.console.session.answer(Answer::FontName(name));
        self.named = Some(name.to_owned());
    }

    /// The next console's id.
    pub(crate) fn next_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = id.saturating_add(1);
        id
    }

    /// Shows `new` in place of the console shown, which is returned: the
    /// head takes `new`'s fit, and the old keeps the head's. While
    /// `visible`, the new one is potentially visible (mode 2033), and it
    /// takes mode 1004's focus from the old while a keyboard delivers to
    /// the head; an old console that is `closing` is told nothing, since
    /// its pty is closing and no program reads a focus-out. Every display
    /// draws the new one whole, since what each display last drew belongs
    /// to the old console.
    fn swap_shown(&mut self, new: Console, visible: bool, closing: bool) -> Console {
        // Link hints and vtium's note belong to the console shown, and end
        // with the switch.
        self.end_link_hints();
        self.end_note();
        let fit = self.fit();
        self.grid = new.fit.grid;
        self.font_size = new.fit.font_size;
        self.cell = new.fit.cell;
        self.points = new.fit.points;
        self.auto_size = new.fit.auto_size;
        self.asked = new.fit.asked;
        let mut old = std::mem::replace(&mut self.console, new);
        old.fit = fit;
        self.console.session.input(Input::Shown(visible));
        if self.focused {
            self.console.session.input(Input::Focus(true));
        }
        // The pointer is over the shown console alone: the hidden one
        // hovers nothing, and the caller sets the shown one's hover once
        // its grid is laid out ([`Head::hover`]).
        if !closing {
            old.session.input(Input::Shown(false));
            if self.focused {
                old.session.input(Input::Focus(false));
            }
            old.session.input(Input::Hover {
                at: None,
                ctrl: false,
            });
        }
        self.pointer.drag = None;
        for v in self.views.values_mut() {
            v.show_another();
        }
        // A renderer draws the pictures of one console's store, whose keys
        // another console's store reuses, so each display draws the new
        // console with a new renderer, which the relayout that follows
        // every switch makes (vtium-render's README, "One image store for
        // each renderer").
        #[cfg(feature = "images")]
        {
            self.refont = true;
        }
        self.draw_now = true;
        old
    }

    /// Shows the console at ring position `to`.
    pub(crate) fn show(&mut self, to: usize, visible: bool) {
        let k = console::hidden_index(to, self.at);
        if to == self.at || k >= self.hidden.len() {
            return;
        }
        let new = self.hidden.remove(k);
        let old = self.swap_shown(new, visible, false);
        let back = console::hidden_index(self.at, to).min(self.hidden.len());
        self.hidden.insert(back, old);
        self.at = to;
        self.compose_notices();
    }

    /// The text of the shown console's screen rows, for tests.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn screen_text(&self) -> Vec<String> {
        screen_text(&self.console)
    }

    /// The URI of the link each console's screen hovers, in the ring's
    /// order, for tests.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn consoles_hovered(&self) -> Vec<Option<String>> {
        let hovered = |c: &Console| {
            let screen = c.session.term().terminal.screen();
            screen
                .hovered_link()
                .and_then(|l| screen.link_uri(l))
                .map(str::to_owned)
        };
        let mut all: Vec<Option<String>> = self.hidden.iter().map(hovered).collect();
        all.insert(self.at.min(all.len()), hovered(&self.console));
        all
    }

    /// How many of the head's displays have a frame composing on its
    /// render thread, for tests: none, and the next frame a display shows
    /// is one composed after it.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn frames_out(&self) -> usize {
        self.views.values().filter(|v| v.away()).count()
    }

    /// The refresh interval that paces each of the head's displays'
    /// frames, in the order of their nodes and ids, for tests.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn refresh_intervals(&self) -> Vec<Option<Duration>> {
        self.views.values().map(|v| v.refresh).collect()
    }

    /// The URI the shown console's overlay row shows, for tests.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn link_overlay(&self) -> Option<String> {
        let terminal = &self.console.session.term().terminal;
        let frame = terminal
            .screen()
            .frame(terminal.palette(), vtium_term::Age::NEVER);
        frame.overlay().map(|o| o.uri.to_owned())
    }

    /// The text of each console's screen rows, in the ring's order, for
    /// tests.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn consoles_text(&self) -> Vec<Vec<String>> {
        let mut all: Vec<Vec<String>> = self.hidden.iter().map(screen_text).collect();
        all.insert(self.at.min(all.len()), self.screen_text());
        all
    }

    /// Whether the head's `font-size` is configured, vtium.conf's or its
    /// own, which wins over a frit's cell (ADR-1200 D16); `font-size=0`
    /// is the automatic size.
    pub(crate) fn sized(&self) -> bool {
        self.sized
    }

    /// The cell the head's look states, which the frit it draws takes.
    pub(crate) fn look_cell(&self) -> Option<vtium_font::Cell> {
        self.look_cell
    }

    /// The font set in use, the built-ins before one is chosen.
    pub(crate) fn chosen(&self) -> &Chosen {
        self.font.as_ref().unwrap_or(&Chosen::BUILTINS)
    }

    /// The font set's face at `height`, its cell taller by the head's
    /// line spacing where that applies (ADR-1302 D13).
    pub(crate) fn face(&self, height: u32, locale: &str) -> Result<DisplayFace, String> {
        let chosen = self.chosen();
        chosen
            .face_spaced(height, locale, self.line_spacing)
            .ok_or_else(|| words::font_set_has_characters(chosen.name(height, locale), height))
    }

    /// The font at `height`, with the frit's sprite policy and the
    /// configuration's over it, and the missing glyph.
    pub(crate) fn font_at(&self, face: DisplayFace, config: &Config) -> Font<DisplayFace> {
        let font = Font::new(face);
        let own = match self.chosen() {
            Chosen::Frit { frit, .. } => font::frit_policy(&frit.text, font.policy()),
            Chosen::Builtin { .. } => font.policy(),
        };
        let policy = font::policy(config, own);
        font.with_policy(policy).with_missing(font::missing(config))
    }

    pub(crate) fn render_config(&self, config: &Config) -> RenderConfig {
        let profile = match config.text(&keys::GLYPH_CACHE) {
            Some("performance") => Profile::Performance,
            Some("minspec") => Profile::Minspec,
            _ => Profile::default(),
        };
        RenderConfig {
            profile,
            orientation: self.orientation,
            blink: crate::blink::text_blink(config),
            decorations: DecorationColors {
                underline: config.deco_color(&keys::UNDERLINE_COLOR),
                strike: config.deco_color(&keys::STRIKE_COLOR),
                force: config.switch(&keys::FORCE_DECORATION_COLORS),
            },
            pointer: config
                .char(&keys::POINTER_CHAR)
                .map_or(PointerShape::Arrow, PointerShape::Glyph),
            ligatures: self.ligatures,
            placement: self.placement,
            ..RenderConfig::default()
        }
    }

    /// The shown console's pty size: the head's grid and cell.
    pub(crate) fn pty_size(&self) -> Size {
        pty_size(self.grid, self.cell)
    }

    /// The pty size of console `id`: the shown console's, or a hidden
    /// one's own grid and cell, which its zoom may have set apart from the
    /// shown console's.
    pub(crate) fn console_pty_size(&self, id: u64) -> Option<Size> {
        if self.console.id == id {
            return Some(self.pty_size());
        }
        self.hidden
            .iter()
            .find(|c| c.id == id)
            .map(|c| pty_size(c.fit.grid, c.fit.cell))
    }

    /// The shown console resets as RIS resets it (ADR-1005 D10), through
    /// vtium-term's `Terminal::reset`: its screen and its scrollback are
    /// cleared, every mode a program set, the keyboard's among them,
    /// returns to its start, the replies queued for its program are
    /// dropped, and an image request out is abandoned. The console's side
    /// of that request ends too, so its pty, paused while the request was
    /// out, takes output again. The other consoles are left as they are.
    pub(crate) fn reset_shown(&mut self) {
        let console = &mut self.console;
        console.session.input(Input::Reset);
        #[cfg(feature = "images")]
        console.pictures.end_request(&mut console.session);
        self.draw_now = true;
    }

    /// The shown console is potentially visible while it draws: not while
    /// the VT is another's or the displays are blanked. Mode 2033's report
    /// goes out at once, to a program that may be waiting in a read.
    pub(crate) fn set_visible(&mut self, visible: bool) {
        // A switch to another VT ends link hints.
        if !visible {
            self.end_link_hints();
        }
        self.console.session.input(Input::Shown(visible));
    }

    /// The shown console's terminal and pty at `grid`, the pointer's last
    /// pixel the grid's.
    pub(crate) fn resize(&mut self, grid: (usize, usize)) {
        // A new grid, zoom or rotation puts the labels elsewhere, so link
        // hints end.
        self.end_link_hints();
        let cell = self.cell;
        let display = self.pixels(grid);
        self.console.session.input(Input::Size { cell, display });
        // The cell pictures are placed in too, so a picture that arrives
        // before the next image turn takes the new cell.
        #[cfg(feature = "images")]
        self.console
            .pictures
            .give_cell(&mut self.console.session, cell);
        for v in self.views.values_mut() {
            v.lost = true;
        }
        self.draw_now = true;
        if grid != self.grid {
            self.grid = grid;
            let size = self.pty_size();
            // A session process sizes the pty it reads itself.
            #[cfg(feature = "session-processes")]
            let own = self.console.session.remote().is_none();
            #[cfg(not(feature = "session-processes"))]
            let own = true;
            if own
                && let Some(pty) = self.console.session.pty_mut()
                && let Err(e) = pty.resize(size)
            {
                words::cannot_resize_pty(&e, crate::log_to::warn(module_path!()));
            }
        }
        // Last, so mode 2048 reports the resize once it is complete, a new
        // font on the same grid included; the report goes out at once.
        self.console.session.input(Input::Resize {
            cols: grid.0,
            rows: grid.1,
        });
        // A new cell or grid puts another cell under the pointer: the
        // overlay and a Ctrl+click name the same link.
        self.hover(self.pointer.ctrl);
    }

    /// `grid` in the base cell's pixels.
    pub(crate) fn pixels(&self, grid: (usize, usize)) -> (u32, u32) {
        let px = |n: usize, c: u32| u32::try_from(n).unwrap_or(u32::MAX).saturating_mul(c);
        (px(grid.0, self.cell.0), px(grid.1, self.cell.1))
    }

    /// What the displays show, read from the view each buffer draws,
    /// scrolled back or not (#149), with the rows of history above the
    /// screen that the displays draw in a build with `scroll-pan`
    /// ([`crate::term::Local::frame_shown`]). It is read as
    /// [`crate::deferred::read_shown`] reads it: in each variant a cell
    /// draws its glyph in, the characters and the clusters, each sorted and
    /// once. The regular normal variant comes first, shown or not, and each
    /// other variant only where a cell shows it.
    pub(crate) fn visible(&self) -> Vec<Shown> {
        let frame = self.console.session.frame_shown();
        let mut all = vec![Shown::default()];
        #[cfg(feature = "bidi")]
        crate::deferred::read_shown(&frame, &mut all, self.ligatures);
        #[cfg(not(feature = "bidi"))]
        crate::deferred::read_shown(&frame, &mut all);
        crate::deferred::settle(&mut all);
        // the helper places the clusters in the cells this terminal gives
        // them (ADR-1006 D8)
        let rule = self.console.session.cluster_width();
        for shown in &mut all {
            shown.cluster_width = rule;
        }
        all
    }

    /// What the next frame draws beyond the terminal's state. A cursor
    /// that blinks follows the blink timer's phase, and a steady one
    /// (DECSCUSR 2, 4 and 6, mode 12 reset, or the starting block with
    /// `blink` off) is drawn in every phase.
    pub(crate) fn draw_state(&self) -> DrawState {
        let phases = self.console.session.phases();
        DrawState {
            cursor_on: phases.cursor_on,
            blink_hidden: phases.blink_hidden,
            rapid_hidden: phases.rapid_hidden,
            background: phases.background,
            pointer: self
                .pointer
                .visible
                .then_some((self.pointer.x, self.pointer.y)),
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(all(test, feature = "smooth-scroll"))]
mod slide_tests;
pub(crate) mod words;

// The margin around the grid is the strip of pixels left when the display
// is not a whole number of cells. It takes the color a blank cell shows now,
// so under DECSCNM the reversed screen fills the display to its edges, on
// the CPU path as on the GPU path, and the normal background returns when
// the mode is reset.
//
// References:
// - ADR-1000, DECSCNM (mode 5): the whole screen in reverse video.
#[cfg(test)]
mod margin_tests {
    use vtium_font::Unifont;
    use vtium_render::{Canvas, Config as RenderConfig, Renderer};
    use vtium_term::Age;

    use crate::term::Local;

    use super::*;

    /// The display, three pixels wider and taller than the grid of 8 by 16
    /// pixel cells, which leaves a margin.
    const DISPLAY: (u32, u32) = (643, 387);

    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn clock() -> Clock {
        std::rc::Rc::new(Instant::now)
    }

    /// The display's corner pixel, in the margin, and a pixel of a blank
    /// cell, after the terminal takes `bytes`, and the phases' background.
    fn corner(term: &mut Local, bytes: &[u8]) -> (Option<u32>, Option<u32>, vtium_term::Rgb) {
        let _ = term.term_mut().terminal.input(bytes);
        let phases = term.phases();
        let (w, h) = (DISPLAY.0, DISPLAY.1);
        let mut renderer =
            Renderer::new(Font::new(Unifont::new(16)), w, h, RenderConfig::default());
        let mut canvas = Canvas::new(w, h, 0);
        let state = DrawState {
            background: phases.background,
            ..DrawState::default()
        };
        let terminal = &term.term().terminal;
        let frame = terminal.screen().frame(terminal.palette(), Age::NEVER);
        renderer.draw(&frame, &mut canvas, 0, &state);
        (
            canvas.pixel(0, 0),
            canvas.pixel(w / 2, h / 2),
            phases.background,
        )
    }

    #[test]
    fn reverse_video_for_the_screen_colors_the_margin_like_a_blank_cell() {
        let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
        let mut term = Local::new(terminal(&config, (4000, 300), 1 << 20, clock()));
        let normal = term.term().terminal.palette().bg();
        let reversed = term.term().terminal.palette().fg();
        assert_ne!(normal, reversed);
        let (pixel, blank, phase) = corner(&mut term, b"");
        assert_eq!((phase, pixel), (normal, blank));
        let plain = pixel;
        // DECSCNM set: the margin, the phases and a blank cell agree
        let (pixel, blank, phase) = corner(&mut term, b"\x1b[?5h");
        assert_eq!(phase, reversed, "the phases' background under DECSCNM");
        assert_eq!(pixel, blank, "the margin and a blank cell, reversed");
        assert_ne!(
            pixel, plain,
            "the margin's pixel moved off the normal background"
        );
        // DECSCNM reset: the normal background returns
        let (back, _, phase) = corner(&mut term, b"\x1b[?5l");
        assert_eq!(phase, normal, "the phases' background after reset");
        assert_eq!(back, plain, "the margin's pixel is the normal one again");
    }
}

/// The settings record a console's terminal takes. Each test sets one key
/// away from its default and checks that the key reaches two terminals
/// alike: the one [`terminal`] makes from the record, and the one a
/// session holds that started on the defaults' terminal and then took the
/// record as its first. The value read must differ from the defaults'
/// terminal's, so a key the record or the session drops fails its test.
#[cfg(test)]
mod settings_tests {
    use std::fmt::Debug;

    use vtium_term::{ClusterWidth, Key, Mods};

    use super::*;
    use crate::blink::Timer;
    use crate::term::Local;

    const LINES: (usize, usize) = (4000, 300);
    const BYTES: usize = 1 << 20;

    fn config(args: &[&str]) -> Config {
        let args: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
        crate::config::load(&args, &mut |_: &std::path::Path| Ok(None)).config
    }

    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn clock() -> Clock {
        std::rc::Rc::new(Instant::now)
    }

    /// The record `config` gives a console, with the top level's palette.
    fn record(config: &Config) -> TermSettings {
        terminal_settings(config, scrollback(config, LINES, BYTES), config.palette())
    }

    /// A session on the defaults' terminal that took `config`'s record
    /// first.
    fn session(config: &Config) -> Local {
        let mut session = Local::new(terminal(&self::config(&[]), LINES, BYTES, clock()));
        session.take_settings(record(config), Recolor::Now);
        session
    }

    /// Checks that `args` reach both terminals as `read` reads them, and
    /// that they change what it reads from the defaults' terminal.
    fn reaches<T: PartialEq + Debug>(args: &[&str], read: impl Fn(&mut Term) -> T) {
        let config = config(args);
        let want = read(&mut terminal(&config, LINES, BYTES, clock()));
        let plain = read(&mut terminal(&self::config(&[]), LINES, BYTES, clock()));
        assert_ne!(want, plain, "{args:?} changes the terminal");
        let mut session = session(&config);
        assert_eq!(read(session.term_mut()), want, "{args:?} reach the session");
    }

    /// The replies the terminal makes to `bytes`.
    fn replies(term: &mut Term, bytes: &[u8]) -> Vec<u8> {
        term.terminal.take_replies();
        let _ = term.terminal.input(bytes);
        term.terminal.take_replies()
    }

    #[test]
    fn backspace_delete_reaches_the_terminal() {
        reaches(&["--no-backspace-delete"], |t| {
            t.terminal.take_replies();
            t.terminal.key(&Key::press(0xff08, 0, Mods::empty(), None));
            t.terminal.take_replies()
        });
    }

    #[test]
    fn blink_reaches_the_cursor_and_the_phases() {
        reaches(&["--no-blink"], |t| t.terminal.cursor_blinks());
        reaches(&["--no-blink"], |t| t.blink);
    }

    #[test]
    fn blink_text_reaches_the_phases() {
        reaches(&["--blink-text=off"], |t| t.blink);
    }

    #[test]
    fn the_palette_reaches_the_terminal() {
        reaches(&["--palette=nord"], |t| t.terminal.palette().clone());
    }

    #[test]
    fn allow_font_ops_reaches_the_terminal() {
        reaches(&["--no-allow-font-ops"], |t| {
            let _ = t.terminal.input(b"\x1b]50;Terminus\x07");
            t.terminal.take_font_request()
        });
    }

    #[test]
    fn allow_window_ops_reaches_the_terminal() {
        reaches(&["--allow-window-ops"], |t| {
            let _ = t.terminal.input(b"\x1b[8;10;20t");
            t.terminal.take_grid_request()
        });
    }

    #[test]
    fn allow_display_ops_reaches_the_terminal() {
        reaches(&["--no-allow-display-ops"], |t| {
            let _ = t.terminal.input(b"\x1b]setBackground\x07");
            t.terminal.take_display_request()
        });
    }

    #[cfg(feature = "bidi")]
    #[test]
    fn text_direction_reaches_the_terminal() {
        reaches(&["--text-direction=rtl"], |t| {
            t.terminal.screen().paragraph()
        });
    }

    // DECRQM for DECSCLM answers 1, smooth scroll, on a console whose
    // `smooth-scroll` is on, where the defaults' console answers 2.
    //
    // References:
    // - ADR-1310 D8: vtium.conf sets the state each console starts in.
    #[cfg(feature = "smooth-scroll")]
    #[test]
    fn smooth_scroll_reaches_decsclm() {
        reaches(&["--smooth-scroll=on"], |t| replies(t, b"\x1b[?4$p"));
        let on = config(&["--smooth-scroll=on"]);
        let mut term = terminal(&on, LINES, BYTES, clock());
        assert_eq!(replies(&mut term, b"\x1b[?4$p"), b"\x1b[?4;1$y");
    }

    #[test]
    fn cluster_width_reaches_the_terminal() {
        reaches(&["--cluster-width=single"], |t| {
            t.terminal.screen().cluster_width()
        });
    }

    // XTGETTCAP for TN, the terminal's name, answers from the table TERM
    // names.
    #[test]
    fn term_reaches_the_terminal() {
        reaches(&["--term=kmscon"], |t| replies(t, b"\x1bP+q544e\x1b\\"));
    }

    // DECRQM for mode 2026 answers 0 while `sync-timeout` is 0, which
    // offers no synchronized output.
    #[test]
    fn sync_timeout_reaches_the_terminal() {
        reaches(&["--sync-timeout=0"], |t| replies(t, b"\x1b[?2026$p"));
        reaches(&["--sync-timeout=500"], |t| t.sync);
    }

    #[cfg(feature = "images")]
    #[test]
    fn the_image_limits_reach_the_terminal() {
        reaches(
            &[
                "--max-graphic-size=640x480",
                "--num-color-registers=16",
                "--no-private-color-registers",
            ],
            |t| t.terminal.image_limits(),
        );
    }

    // The scrollback's bounds are the record's, which the terminal takes
    // when it is made: the most lines, and the most bytes where the
    // configuration sets `sb-memory`.
    #[test]
    fn the_scrollback_bounds_reach_the_terminal() {
        let bytes = 64 << 20;
        let set = config(&["--sb-memory=67108864"]);
        let term = terminal(&set, LINES, bytes, clock());
        assert_eq!(term.terminal.screen().scrollback_max(), LINES.1);
        assert_eq!(term.terminal.screen().scrollback_memory(), bytes);
        // left to its default, the budget follows the grid, below the most
        let follows = terminal(&config(&[]), LINES, bytes, clock());
        assert!(follows.terminal.screen().scrollback_memory() < bytes);
    }

    // A later record changes what a reload changes at once: the switches,
    // the hold of mode 2026, and the blink phases, which start again when
    // `blink-text` changes. The keys that wait for the next session, such
    // as `backspace-delete`, `cluster-width` and the cursor's blink, stay
    // as the terminal started.
    #[test]
    fn a_later_record_changes_what_a_reload_changes_at_once() {
        let mut session = session(&config(&["--blink-text=partial"]));
        session.term_mut().blink.fired(Timer::Cursor, true);
        assert!(!session.term().blink.cursor_shown());
        let later = config(&[
            "--no-allow-font-ops",
            "--allow-window-ops",
            "--no-allow-display-ops",
            "--sync-timeout=0",
            "--blink-text=full",
            "--no-backspace-delete",
            "--cluster-width=single",
            "--term=kmscon",
        ]);
        session.take_settings(record(&later), Recolor::Now);
        let t = session.term_mut();
        let _ = t.terminal.input(b"\x1b]50;Terminus\x07\x1b[8;10;20t");
        assert_eq!(t.terminal.take_font_request(), None);
        assert!(t.terminal.take_grid_request().is_some());
        assert!(!t.sync.enabled());
        assert!(t.blink.cursor_shown(), "the phases start again");
        assert_eq!(t.terminal.screen().cluster_width(), ClusterWidth::Double);
        let plain = replies(
            &mut terminal(&config(&[]), LINES, BYTES, clock()),
            b"\x1bP+q544e\x1b\\",
        );
        assert_eq!(replies(t, b"\x1bP+q544e\x1b\\"), plain);
        t.terminal.take_replies();
        t.terminal.key(&Key::press(0xff08, 0, Mods::empty(), None));
        assert_eq!(t.terminal.take_replies(), [0x7f]);
    }

    // The keys that wait for the next session reach the console at the
    // reset that starts its next session, from the last record it took:
    // `backspace-delete`, `TERM`'s table, `text-direction`, `cluster-width`,
    // the cursor's blink and a scrollback bound that fell. Until then the
    // running session keeps the values it started with. A `TERM` with no table of vtium's leaves
    // XTGETTCAP no table to answer from, as at a start under it.
    //
    // References:
    // - ADR-1406 D3, its edit of 2026-12-02: the keys that wait reach each console's next session, at the reset that starts it.
    #[test]
    fn the_next_session_takes_the_keys_that_wait_from_the_last_record() {
        let first = config(&["--term=kmscon", "--blink"]);
        let mut session = session(&first);
        let mut later = record(&config(&[
            "--no-backspace-delete",
            "--cluster-width=single",
            "--term=xterm-256color",
            "--no-blink",
            #[cfg(feature = "bidi")]
            "--text-direction=rtl",
        ]));
        later.scrollback.lines = LINES.1 / 2;
        session.take_settings(later.clone(), Recolor::Now);
        let read = |session: &mut Local| {
            let t = session.term_mut();
            t.terminal.take_replies();
            t.terminal.key(&Key::press(0xff08, 0, Mods::empty(), None));
            let backspace = t.terminal.take_replies();
            let tn = replies(t, b"\x1bP+q544e\x1b\\");
            #[cfg(feature = "bidi")]
            let direction = Some(t.terminal.screen().paragraph());
            #[cfg(not(feature = "bidi"))]
            let direction: Option<()> = None;
            (
                backspace,
                t.terminal.screen().cluster_width(),
                tn,
                t.terminal.cursor_blinks(),
                direction,
                t.terminal.screen().scrollback_max(),
            )
        };
        let started = read(&mut session_of(record(&first)));
        let wanted = read(&mut session_of(later.clone()));
        assert_ne!(started.0, wanted.0, "backspace-delete differs");
        assert_ne!(started.2, wanted.2, "TERM's table differs");
        assert_ne!(started.3, wanted.3, "the cursor's blink differs");
        assert_ne!(started.5, wanted.5, "the scrollback's bound differs");
        #[cfg(feature = "bidi")]
        assert_ne!(started.4, wanted.4, "text-direction differs");
        assert_eq!(
            read(&mut session),
            started,
            "the running session keeps its values"
        );
        session.end_session(true);
        assert_eq!(
            read(&mut session),
            wanted,
            "the next session takes the record's"
        );
        // a session that ends for good starts nothing, and takes nothing
        let mut ended = self::session(&first);
        ended.take_settings(later, Recolor::Now);
        ended.end_session(false);
        assert_eq!(read(&mut ended), started);
    }

    /// A session on the defaults' terminal that took `record` first and
    /// ran a program, whose session then ended and started again from the
    /// same record, so it reads as a console's next session reads under
    /// `record`.
    fn session_of(record: TermSettings) -> Local {
        let mut session = Local::new(terminal(&config(&[]), LINES, BYTES, clock()));
        session.take_settings(record, Recolor::Now);
        session.end_session(true);
        session
    }

    // A later record raises the scrollback's bounds, and a record that
    // keeps them or lowers them leaves the scrollback as it is.
    #[test]
    fn a_later_record_raises_the_scrollback() {
        let mut session = session(&config(&[]));
        let mut raised = record(&config(&[]));
        raised.scrollback.lines = 900;
        session.take_settings(raised.clone(), Recolor::Now);
        assert_eq!(session.term().terminal.screen().scrollback_max(), 900);
        session
            .term_mut()
            .terminal
            .screen_mut()
            .set_scrollback_max(50);
        session.take_settings(raised.clone(), Recolor::Now);
        assert_eq!(session.term().terminal.screen().scrollback_max(), 50);
        raised.scrollback.lines = 600;
        session.take_settings(raised, Recolor::Now);
        assert_eq!(
            session.term().terminal.screen().scrollback_max(),
            50,
            "a lowered bound waits"
        );
    }
}
