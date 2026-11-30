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
pub mod images;
pub(crate) mod look;
pub(crate) mod route;
pub(crate) mod session;
pub(crate) mod vt;

use vtium_settings::{By, Place, WhenDisplayLost};

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use vtium_font::Font;
use vtium_platform::display::DisplayId;
use vtium_platform::input::{Button, PointerEvent};
use vtium_platform::pty::{Pty, Size};
use vtium_render::{
    Config as RenderConfig, DecorationColors, DrawState, Orientation, PointerShape, Profile,
};
use vtium_term::{Mods, MouseButton, MouseEvent, MouseTracking, Terminal};

use crate::blink::Blink;
use crate::config::{Config, keys};
use crate::deferred::Shown;
use crate::font::{self, Chosen, DisplayFace};
use crate::head::console::{Console, Fit};
use crate::layout::Zoom;
use crate::painter::{Figures, Painter};
use crate::sync::Sync;
use crate::term::{Clock, Term, View};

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

/// The lines of scrollback a wheel event scrolls.
const WHEEL_LINES: usize = 3;

/// Whether a head has a display to draw on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Attached {
    /// None yet since the start.
    NotYet,
    Yes,
    /// The last one went.
    Gone,
}

/// The pointer, in the grid's pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pointer {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) visible: bool,
    held: Option<Button>,
    /// The held button selects or pastes, until its release, rather than
    /// being reported: its press came while the program did not track the
    /// pointer, or with Shift.
    ours: bool,
    /// The left button's drag extends the selection.
    pub(crate) drag: Option<Drag>,
    /// Left presses in a row, each soon after the last: one selects
    /// characters, two a word, three a line, and a fourth starts again.
    clicks: u8,
    /// The right button's press, with Ctrl, selected a command's output,
    /// which its release keeps (ADR-1002, "What the marks are for").
    output: bool,
    /// Ctrl was held at the last pointer event or key, which the hover a
    /// relayout finds again keeps.
    ctrl: bool,
}

/// A drag that extends the selection from the cell it started in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Drag {
    from: (usize, usize),
    /// It left that cell.
    moved: bool,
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
    overlay_colors: crate::term::OverlayColors,
    /// What the head does when it loses its last display (ADR-1401 D8).
    pub(crate) when_display_lost: WhenDisplayLost,
    /// How the head's displays draw a scroll, as `scroll-draw` asks.
    pub(crate) scroll_draw: crate::term::ScrollDraw,
    /// When its sessions hang up, while it has no display.
    pub(crate) hangup_due: Option<Instant>,
    pub(crate) views: BTreeMap<(PathBuf, DisplayId), View>,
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
    /// The head's configured palette: the one its look's `palette` names,
    /// else the top level's. Each console of the head starts with it, and
    /// the color resets return its colors to it: OSC 104, OSC 110 to 114,
    /// 117 and 119, OSC 21's resets, DECSTR and RIS.
    ///
    /// References:
    /// - ADR-1205 D10: the look's palette is the head's configured palette.
    palette: vtium_term::Palette,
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
    /// The screen the display guard lights for a notice alone under the
    /// closed policy ([`Head::notice_screen`]).
    pub(crate) notice_only: bool,
    /// The report the notice screen shows, the panic screen's.
    report: Option<vtium_render::NoticeReport>,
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

/// A console's terminal for `config`, on [`GRID`] with the scrollback cap
/// and length `scrollback`. `bytes` is the console's scrollback memory
/// when the configuration sets `sb-memory`; left to its default, the
/// budget follows the console's grid, as vtium-term works it out at each
/// resize, and `bytes` is the most it may be.
pub(crate) fn terminal(
    config: &Config,
    scrollback: (usize, usize),
    bytes: usize,
    clock: Clock,
) -> Term {
    let (cap, lines) = scrollback;
    let mut terminal = Terminal::new(GRID.0, GRID.1, cap);
    terminal.screen_mut().set_scrollback_max(lines);
    if crate::config::budget::sb_memory_set(config) {
        terminal.screen_mut().set_scrollback_memory(bytes);
    } else {
        terminal.screen_mut().set_scrollback_memory_from_grid(bytes);
    }
    terminal.set_backspace_sends_delete(config.switch(&keys::BACKSPACE_DELETE));
    // `blink` sets the cursor a session starts with: a block that blinks or
    // stays steady. A style a program chooses later blinks as it says.
    terminal.set_cursor_blink(config.switch(&keys::BLINK));
    terminal.set_palette(config.palette());
    terminal.set_font_ops(config.switch(&keys::ALLOW_FONT_OPS));
    terminal.set_window_ops(config.switch(&keys::ALLOW_WINDOW_OPS));
    terminal.set_display_ops(config.switch(&keys::ALLOW_DISPLAY_OPS));
    // Every build reads `text-direction`; a build without the bidi
    // feature does nothing with it (ADR-1004 D13).
    let direction = config.text(&keys::TEXT_DIRECTION);
    #[cfg(feature = "bidi")]
    terminal.set_text_direction(match direction {
        Some("rtl") => vtium_term::TextDirection::Rtl,
        Some("auto") => vtium_term::TextDirection::Auto,
        _ => vtium_term::TextDirection::Ltr,
    });
    #[cfg(not(feature = "bidi"))]
    let _ = direction;
    // `cluster-width`: what a syllable with a spacing vowel sign or a
    // virama conjunct takes (ADR-1006 D8)
    terminal.set_cluster_width(match config.text(&keys::CLUSTER_WIDTH) {
        Some("single") => vtium_term::ClusterWidth::Single,
        _ => vtium_term::ClusterWidth::Double,
    });
    if let Some(Ok(table)) = crate::termcap::for_term(config.text(&keys::TERM).unwrap_or_default())
    {
        terminal.set_termcap(table);
    }
    let timeout = Duration::from_millis(config.number(&keys::SYNC_TIMEOUT).unwrap_or(200));
    terminal.set_sync_enabled(!timeout.is_zero());
    let sync = Sync::new(timeout, terminal.sync_frames());
    // Every build reads the image keys; a build with images gives the
    // terminal its handlers and their limits.
    let pictures = images::Settings::read(config);
    #[cfg(feature = "images")]
    images::install(&mut terminal, &pictures);
    #[cfg(not(feature = "images"))]
    let _ = pictures;
    Term::new(terminal, sync, Blink::configured(config), clock)
}

/// Gives `terminal` the font `name` that its OSC 50 query reports, or no
/// name where `name` is not one OSC 50 takes.
fn name_terminal(terminal: &mut Terminal, name: &str) {
    if !terminal.set_font_name(name) {
        terminal.clear_font_name();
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
        .term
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
    /// ADR-1403 D5), and its session starts at its first display.
    pub(crate) fn new(
        name: &str,
        config: &Config,
        settings: Vec<vtium_settings::Setting>,
        mut term: Term,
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
        let palette = look::palette(config, &mut term);
        Head {
            name: name.to_owned(),
            console: Console::new(1, term, fit),
            hidden: Vec::new(),
            at: 0,
            next_id: 2,
            configured: (points, auto_size),
            wanted: 1,
            login: None,
            ended_notice: crate::notice::session_ended(&bindings),
            ended_notice_console: crate::notice::session_ended_console(&bindings),
            silent: crate::osd::silent(config),
            notices: Vec::new(),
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
            overlay_colors: crate::term::OverlayColors::configured(config),
            when_display_lost: WhenDisplayLost::Keep,
            scroll_draw: crate::term::ScrollDraw::configured(config),
            hangup_due: None,
            views: BTreeMap::new(),
            colorterm: session::Colorterm::default(),
            attached: Attached::NotYet,
            draw_now: false,
            text_due: None,
            cursor_due: None,
            pointer: Pointer::default(),
            focused: false,
            tracking: MouseTracking::Off,
            font_name,
            vtlook: look::Chosen::default(),
            batch: 0,
            palette,
            settings,
            font_size: 0,
            points,
            auto_size,
            asked: None,
            zoom_waits: None,
            zoom_stop_logged: None,
            sized,
            look_cell: look_cell(config),
            line_spacing: config.font_line_spacing().map(u32::from),
            ligatures: config.font_ligatures(),
            placement: placement(config),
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
            grid: GRID,
            draw_hook: None,
            painter: None,
            painter_refused: false,
            figures: Figures::default(),
            notice_only: false,
            report: None,
            #[cfg(feature = "images")]
            image_settings: images::Settings::read(config),
            #[cfg(feature = "images")]
            login_image: images::Login::read(config, images::Settings::read(config).graphic),
        }
    }

    /// The screen the display guard lights on the boot display for a
    /// notice alone, under the closed policy (ADR-1401 D9): a head the file
    /// does not declare, with no name and no session, which no input
    /// reaches. Its notice stays for as long as it is lit (D7), on a
    /// screen with no cursor.
    pub(crate) fn notice_screen(config: &Config, term: Term) -> Head {
        let mut head = Head::new("", config, Vec::new(), term);
        head.notice_only = true;
        head.console.term.terminal.input(b"\x1b[?25l");
        head
    }

    /// Shows `text` alone as the notice screen's notice.
    pub(crate) fn set_notice(&mut self, text: &str) {
        self.report = None;
        self.notices.clear();
        self.notices.push(text.to_owned());
        self.compose_notices();
    }

    /// Shows `report` alone as the notice screen's notice, the panic
    /// screen's, which keeps its count and its next step on a display too
    /// small for all of it.
    pub(crate) fn set_report(&mut self, report: vtium_render::NoticeReport) {
        self.set_notice(&report.text());
        self.report = Some(report);
    }

    /// The head's name, as its `[head NAME]` gives it.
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

    /// The line of the head's frame times and key-to-present times, once
    /// it is due at `now`.
    pub(crate) fn figures_line(&mut self, now: std::time::Instant) -> Option<String> {
        let echoes = self.console.term.echo_figures();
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

    /// The shown console's terminal.
    pub fn term(&self) -> &Term {
        &self.console.term
    }

    /// The shown console's pty, while its command runs.
    pub fn pty(&self) -> Option<&Pty> {
        self.console.pty.as_ref()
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
        self.consoles().any(|c| c.term.terminal.display_requested())
    }

    /// Where the pointer is on the head's grid, in its pixels, while shown.
    pub fn pointer(&self) -> Option<(u32, u32)> {
        self.pointer
            .visible
            .then_some((self.pointer.x, self.pointer.y))
    }

    /// What vtium shows on the head of its own: that the shown console's
    /// session ended for good, above its notices, then the kernel's
    /// messages. Under `osd = silent` only the kernel's messages show.
    ///
    /// References:
    /// - ADR-1401 D5: the notices every level but `silent` shows.
    pub fn notice(&self) -> Option<&str> {
        (!self.shown.is_empty()).then_some(self.shown.as_str())
    }

    /// Writes what the head shows of its own again, after its notices,
    /// its shown console or a console's session changed.
    pub(crate) fn compose_notices(&mut self) {
        let ended = (self.console.ended && !self.silent).then(|| {
            if self.hidden.iter().any(|c| !c.ended) {
                &self.ended_notice_console
            } else {
                &self.ended_notice
            }
        });
        let hint = (!self.kernel.is_empty()).then(|| {
            crate::notice::esc_dismisses(
                self.notices.len().saturating_add(self.kernel.len()),
                self.kernel_left,
            )
        });
        let paused = (self.paused && !self.silent).then(|| crate::words::OUTPUT_PAUSED.to_owned());
        let text = ended
            .into_iter()
            .chain(&paused)
            .chain(&self.notices)
            .map(String::as_str)
            .chain(self.kernel.iter().map(String::as_str))
            .chain(hint.as_deref())
            .collect::<Vec<_>>()
            .join("\n");
        if text != self.shown {
            self.shown = text;
            self.draw_now = true;
        }
    }

    /// The on-screen display's dot, while it shows.
    pub fn mark(&self) -> Option<vtium_render::Mark> {
        self.mark
    }

    /// The on-screen display's line, while it shows.
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    /// Whether the head shows its on-screen display, or is to show it at
    /// its next frame (ADR-1401 D5).
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn shows_osd(&self) -> bool {
        self.osd_shown
    }

    /// The on-screen display shows `line` as its brief line from the
    /// head's next frame, which answers one press. Under `osd = off` and
    /// `osd = silent`, which `osd` gives, vtium shows no brief line, so the
    /// press leaves the screen as it was and draws no frame.
    ///
    /// References:
    /// - ADR-1401 D5: the brief line at a console cap.
    pub(crate) fn show_brief(&mut self, line: String, osd: crate::osd::Osd) {
        if !osd.draws_status() {
            return;
        }
        self.brief = Some(line);
        self.brief_due = None;
        self.draw_now = true;
    }

    /// The brief line, while it shows.
    pub(crate) fn brief(&self) -> Option<&str> {
        self.brief.as_deref()
    }

    /// When the brief line goes.
    pub(crate) fn brief_due(&self) -> Option<Instant> {
        self.brief_due
    }

    /// The brief line's time starts at its first frame, to end at `due`:
    /// once, while the head has a display to draw it on.
    pub(crate) fn arm_brief(&mut self, due: Instant) {
        if self.brief.is_some() && self.brief_due.is_none() && !self.views.is_empty() {
            self.brief_due = Some(due);
        }
    }

    /// The brief line goes once its time has passed at `now`.
    pub(crate) fn brief_turn(&mut self, now: Instant) {
        if self.brief_due.is_some_and(|d| d <= now) {
            self.brief_due = None;
            self.brief = None;
        }
    }

    /// The on-screen display shows from the head's next frame, its time
    /// afresh (ADR-1401 D5).
    pub(crate) fn show_osd(&mut self) {
        self.osd_shown = true;
        self.osd_due = None;
        self.draw_now = true;
    }

    /// The on-screen display the head showed, or was to show, is dropped:
    /// its last display went (ADR-1401 D5).
    pub(crate) fn drop_osd(&mut self) {
        self.osd_shown = false;
        self.osd_due = None;
    }

    /// Adds `text` to the head's notices, which show from its next frame
    /// for [`NOTICE_SHOWN`] afresh; a notice the head already shows is
    /// left as it is, its time with it. Under `osd = silent` the head adds
    /// nothing, and the caller's log line is all that holds the notice.
    ///
    /// References:
    /// - ADR-1401 D5, "Notices that only `osd = silent` hides".
    pub(crate) fn add_notice(&mut self, text: &str) {
        if self.silent || self.notices.iter().any(|n| n == text) {
            return;
        }
        if self.notices.len() >= NOTICES_MAX {
            self.notices.remove(0);
        }
        self.notices.push(text.to_owned());
        self.notice_due = None;
        self.compose_notices();
    }

    /// The shown console's program's output waits for the font helper's
    /// answer about a character cell when `held`, at `now`. Once it has
    /// waited [`PAUSE_NOTICE_AFTER`], the head shows a one-line notice that
    /// says why the output paused, above its other notices, and the notice
    /// goes when the output flows again. Under `osd = silent` the head
    /// shows no notice. A key does not end it, since the wait goes on.
    ///
    /// References:
    /// - Decision 185 of 2026-11-30 (vtium/vtium#477): a notice when a hold
    ///   lasts past 1 s.
    pub(crate) fn output_held(&mut self, held: bool, now: Instant) {
        let paused = if held {
            let since = *self.held_since.get_or_insert(now);
            now.saturating_duration_since(since) >= PAUSE_NOTICE_AFTER
        } else {
            self.held_since = None;
            false
        };
        if paused != self.paused {
            self.paused = paused;
            self.compose_notices();
        }
    }

    /// When the notice of a paused output is due, while the output waits
    /// and the notice does not show yet.
    pub(crate) fn pause_notice_due(&self) -> Option<Instant> {
        self.held_since
            .filter(|_| !self.paused)
            .and_then(|since| since.checked_add(PAUSE_NOTICE_AFTER))
    }

    /// Whether the head has notices that end.
    pub(crate) fn has_notices(&self) -> bool {
        !self.notices.is_empty()
    }

    /// The head's notices end: their time ran out.
    pub(crate) fn notices_timed_out(&mut self) {
        self.notice_due = None;
        self.notices.clear();
        self.compose_notices();
    }

    /// The head's notices and the kernel's messages on it end: a key
    /// reached it.
    pub(crate) fn end_notices(&mut self) {
        self.kernel.clear();
        self.kernel_due = None;
        self.notices_timed_out();
    }

    /// Adds the kernel's message `text` to the head (ADR-1401 D15), which
    /// shows it from the head's next frame; the oldest goes once the head
    /// shows [`KERNEL_MAX`]. The count starts again from [`KERNEL_SHOWN`].
    pub(crate) fn add_kernel(&mut self, text: &str) {
        if self.kernel.len() >= KERNEL_MAX {
            self.kernel.remove(0);
        }
        self.kernel.push(text.to_owned());
        self.kernel_due = None;
        self.kernel_left = KERNEL_SHOWN.as_secs();
        self.compose_notices();
    }

    /// Whether the head shows the kernel's messages.
    pub(crate) fn has_kernel(&self) -> bool {
        !self.kernel.is_empty()
    }

    /// The kernel's messages the head shows, oldest first.
    #[cfg(test)]
    pub fn kernel_messages(&self) -> impl Iterator<Item = &str> {
        self.kernel.iter().map(String::as_str)
    }

    /// The kernel's messages' time starts at `now`, the first frame that
    /// draws the newest on a display of the head.
    pub(crate) fn arm_kernel(&mut self, now: Instant) {
        if self.kernel.is_empty() || self.kernel_due.is_some() || self.views.is_empty() {
            return;
        }
        self.kernel_due = Some(now.checked_add(KERNEL_SHOWN).unwrap_or(now));
    }

    /// At `now`, the box's last line shows the whole seconds left, and the
    /// kernel's messages go once none is left.
    pub(crate) fn kernel_turn(&mut self, now: Instant) {
        let Some(due) = self.kernel_due else {
            return;
        };
        let left = due.saturating_duration_since(now);
        if left.is_zero() {
            self.kernel.clear();
            self.kernel_due = None;
            self.compose_notices();
            return;
        }
        // a part of a second counts as a whole one, so the line reads 15
        // for the first second and 1 for the last
        let secs = left
            .as_secs()
            .saturating_add(u64::from(left.subsec_nanos() > 0));
        if secs != self.kernel_left {
            self.kernel_left = secs;
            self.compose_notices();
        }
    }

    /// When the box's count next changes: the next whole second before the
    /// kernel's messages go, or their going.
    pub(crate) fn kernel_due(&self) -> Option<Instant> {
        let due = self.kernel_due?;
        let ahead = Duration::from_secs(self.kernel_left.saturating_sub(1));
        Some(due.checked_sub(ahead).unwrap_or(due))
    }

    /// What vtium draws over a display of the head: one box at the top
    /// holding the on-screen display's line, the display's render timer
    /// line `timer` under it, and the notices beneath them, a problem
    /// while a notice is in it, and the on-screen display's dot, in the
    /// colors vtium.conf sets. The notice screen draws its notice alone,
    /// its report as a report.
    pub(crate) fn overlay(&self, timer: Option<&str>) -> crate::term::Overlay {
        if let Some(text) = self.notice().filter(|_| self.notice_only) {
            let notice = match &self.report {
                Some(report) => vtium_render::Notice::report(report.clone()),
                None => vtium_render::Notice::new(text),
            };
            return crate::term::Overlay::alone(notice, self.overlay_colors);
        }
        let notices: Vec<&str> = self.notice().into_iter().collect();
        let lines: Vec<&str> = self.status.as_deref().into_iter().chain(timer).collect();
        let status = (!lines.is_empty()).then(|| lines.join("\n"));
        crate::term::Overlay::new(status.as_deref(), &notices, self.mark, self.overlay_colors)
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
    /// [`Head::fresh_fit`]. Its terminal takes the head's palette as the
    /// one it is configured with. Once the head has laid out its font, the
    /// terminal also takes the name of the font on screen and the cell and
    /// display size of the fit it starts in. A console that the head opens
    /// hidden then answers OSC 50's query and the size reports in pixels
    /// before it is first shown, and the name and the cell describe the
    /// same font.
    pub(crate) fn fresh_console(&self, id: u64, mut term: Term) -> Console {
        term.terminal.set_palette(self.palette.clone());
        let fit = self.fresh_fit();
        if let Some(name) = &self.named {
            name_terminal(&mut term.terminal, name);
            let (w, h) = self.pixels(fit.grid);
            term.terminal.set_cell_size(fit.cell.0, fit.cell.1);
            term.terminal.set_display_size(w, h);
        }
        Console::new(id, term, fit)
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
        name_terminal(&mut self.console.term.terminal, name);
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
        self.console.term.terminal.set_visible(visible);
        if self.focused {
            self.console.term.terminal.focus(true);
        }
        if !closing {
            old.term.terminal.set_visible(false);
            if self.focused {
                old.term.terminal.focus(false);
            }
            old.send_replies();
        }
        self.send_user_bytes();
        self.pointer.drag = None;
        // The pointer is over the shown console alone: the hidden one
        // hovers nothing, and the caller sets the shown one's hover once
        // its grid is laid out ([`Head::hover`]).
        old.term.terminal.screen_mut().set_pointer(None, false);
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
            let screen = c.term.terminal.screen();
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
        let terminal = &self.console.term.terminal;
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
            .ok_or_else(|| {
                format!(
                    "font set {} has no characters at {height} pixels high",
                    chosen.name(height, locale)
                )
            })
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

    /// The shown console's replies go to its program.
    pub(crate) fn send_user_bytes(&mut self) {
        self.console.send_replies();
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
        console.term.terminal.reset();
        #[cfg(feature = "images")]
        console
            .pictures
            .end_request(&mut console.term, console.pty.as_mut());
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
        self.console.term.terminal.set_visible(visible);
        self.send_user_bytes();
    }

    /// The shown console's terminal and pty at `grid`, the pointer's last
    /// pixel the grid's.
    pub(crate) fn resize(&mut self, grid: (usize, usize)) {
        // A new grid, zoom or rotation puts the labels elsewhere, so link
        // hints end.
        self.end_link_hints();
        let (cw, ch) = self.cell;
        let (w, h) = self.pixels(grid);
        self.console.term.terminal.set_cell_size(cw, ch);
        // The cell pictures are placed in too, so a picture that arrives
        // before the next image turn takes the new cell.
        #[cfg(feature = "images")]
        self.console
            .pictures
            .give_cell(&mut self.console.term, (cw, ch));
        self.console.term.terminal.set_display_size(w, h);
        for v in self.views.values_mut() {
            v.lost = true;
        }
        self.draw_now = true;
        if grid != self.grid {
            self.grid = grid;
            let size = self.pty_size();
            if let Some(pty) = &mut self.console.pty
                && let Err(e) = pty.resize(size)
            {
                log::warn!("cannot resize the pty: {e}");
            }
        }
        // Last, so mode 2048 reports the resize once it is complete, a new
        // font on the same grid included; the report goes out at once.
        self.console.term.terminal.resize(grid.0, grid.1);
        self.send_user_bytes();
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
    /// ([`crate::deferred::frame_shown`]). It is read as
    /// [`crate::deferred::read_shown`] reads it: in each variant a cell
    /// draws its glyph in, the characters and the clusters, each sorted and
    /// once. The regular normal variant comes first, shown or not, and each
    /// other variant only where a cell shows it.
    pub(crate) fn visible(&self) -> Vec<Shown> {
        let frame = crate::deferred::frame_shown(&self.console.term);
        let mut all = vec![Shown::default()];
        #[cfg(feature = "bidi")]
        crate::deferred::read_shown(&frame, &mut all, self.ligatures);
        #[cfg(not(feature = "bidi"))]
        crate::deferred::read_shown(&frame, &mut all);
        crate::deferred::settle(&mut all);
        // the helper places the clusters in the cells this terminal gives
        // them (ADR-1006 D8)
        let rule = self.console.term.terminal.screen().cluster_width();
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
        let terminal = &self.console.term.terminal;
        let palette = terminal.palette();
        let blinks = terminal.cursor_blinks();
        DrawState {
            cursor_on: !blinks || self.console.term.blink.cursor_shown(),
            blink_hidden: !self.console.term.blink.text_shown(),
            rapid_hidden: !self.console.term.blink.rapid_shown(),
            background: palette.bg(),
            pointer: self
                .pointer
                .visible
                .then_some((self.pointer.x, self.pointer.y)),
        }
    }

    /// A pointer event: reported to a program that tracks the pointer,
    /// unless Shift is held, as xterm's `ShiftOverride` lets it select,
    /// paste and scroll (`button.c`); otherwise it selects, copies, pastes
    /// and scrolls through the seat's `selection` buffer. A program that
    /// asked with XTSHIFTESCAPE 1 that Shift reach it takes Shift as any
    /// modifier, so then Shift selects nothing. A wheel step vtium does
    /// not report goes to the program as cursor keys while mode 1007 asks
    /// on the alternate screen, and scrolls the view otherwise. A button keeps
    /// to the side its press took until its release, whatever Shift does
    /// meanwhile. Under `natural` scrolling the wheel scrolls and reports
    /// the other way. Returns the zoom a wheel with Ctrl asks for.
    pub(crate) fn pointer_event(
        &mut self,
        event: PointerEvent,
        mods: Mods,
        natural: bool,
        selection: &mut Option<Vec<u8>>,
    ) -> Option<Zoom> {
        let tracking = self.console.term.terminal.mouse_tracking() != MouseTracking::Off;
        let terminal = &self.console.term.terminal;
        let shift = mods.contains(Mods::SHIFT) && !terminal.mouse_captures_shift();
        let moved = matches!(event, PointerEvent::Moved { .. });
        // A click or a scroll ends link hints, and a movement ends vtium's
        // note.
        match event {
            PointerEvent::Button { pressed: true, .. } | PointerEvent::Wheel(_) => {
                self.end_link_hints();
            }
            PointerEvent::Moved { .. } => self.end_note(),
            _ => {}
        }
        let mut zoom = None;
        match event {
            PointerEvent::Moved { x, y, held } => {
                self.pointer.x = u32::try_from(x).unwrap_or(0);
                self.pointer.y = u32::try_from(y).unwrap_or(0);
                self.pointer.visible = true;
                self.pointer.held = held;
                // A drag whose release was lost ends with the left button
                // no longer held.
                if held != Some(Button::Left) {
                    self.pointer.drag = None;
                }
                let (col, row) = self.pointer_cell();
                if let Some(drag) = &mut self.pointer.drag {
                    drag.moved |= (col, row) != drag.from;
                    self.console.term.terminal.screen_mut().select_to(col, row);
                } else if tracking
                    && if held.is_some() {
                        !self.pointer.ours
                    } else {
                        !shift
                    }
                {
                    let button = held.map_or(MouseButton::None, mouse_button);
                    self.report_pointer(button, MouseEvent::Move, mods);
                }
            }
            PointerEvent::Button {
                button,
                pressed,
                double_click,
            } => {
                if pressed {
                    self.pointer.ours = !tracking || shift;
                }
                if self.pointer.ours {
                    let ctrl = mods.contains(Mods::CTRL);
                    self.select_button(button, pressed, double_click, ctrl, selection);
                } else {
                    self.pointer.clicks = 0;
                    let event = if pressed {
                        MouseEvent::Press
                    } else {
                        MouseEvent::Release
                    };
                    self.report_pointer(mouse_button(button), event, mods);
                }
            }
            PointerEvent::Wheel(steps) => {
                let ctrl = mods.contains(Mods::CTRL);
                match wheel(steps, natural, tracking && !shift, ctrl) {
                    Wheel::Report(button) => self.report_pointer(button, MouseEvent::Press, mods),
                    Wheel::Zoom(dir) => zoom = Some(dir),
                    Wheel::Scroll { up } => {
                        let terminal = &mut self.console.term.terminal;
                        if !terminal.alternate_scroll(up, WHEEL_LINES) {
                            let screen = terminal.screen_mut();
                            if up {
                                screen.scroll_view_up(WHEEL_LINES);
                            } else {
                                screen.scroll_view_down(WHEEL_LINES);
                            }
                        }
                    }
                }
            }
            PointerEvent::Sync => {}
            // Hiding the pointer clears the selection.
            PointerEvent::Hide => {
                self.pointer.visible = false;
                self.console.term.terminal.screen_mut().clear_selection();
            }
        }
        self.hover(mods.contains(Mods::CTRL));
        // Only motion may be coalesced while the child does not read; a
        // press, a release, a wheel report or a paste is queued whole.
        let bytes = self.console.term.terminal.take_replies();
        if let Some(pty) = self.console.pty.as_mut().filter(|_| !bytes.is_empty()) {
            if moved {
                pty.write_motion(&bytes);
            } else {
                pty.write(&bytes);
            }
        }
        self.draw_now = true;
        zoom
    }

    /// A change of the mouse tracking the program asked for clears the
    /// selection.
    pub(crate) fn tracking_changed(&mut self) {
        let tracking = self.console.term.terminal.mouse_tracking();
        if tracking != self.tracking {
            self.tracking = tracking;
            self.pointer.drag = None;
            self.console.term.terminal.screen_mut().clear_selection();
        }
    }

    /// The cell under the pointer, or the grid's nearest when the pointer
    /// is in the strip a display leaves past the grid, so a click there
    /// still selects.
    fn pointer_cell(&self) -> (usize, usize) {
        let cell = |p: u32, size: u32, cells: usize| {
            usize::try_from(p.checked_div(size).unwrap_or(0))
                .unwrap_or(0)
                .min(cells.saturating_sub(1))
        };
        (
            cell(self.pointer.x, self.cell.0, self.grid.0),
            cell(self.pointer.y, self.cell.1, self.grid.1),
        )
    }

    /// Tells the shown console's screen which cell the pointer is over,
    /// and whether `ctrl` is held, which shows the hovered link's URI on an
    /// overlay row (ADR-1002, "What a link does"). A pointer that hides,
    /// or that is in the strip a display leaves past the grid, is over no
    /// cell, so it hovers no link.
    pub(crate) fn hover(&mut self, ctrl: bool) {
        self.pointer.ctrl = ctrl;
        let at = self.pointer_over();
        self.console
            .term
            .terminal
            .screen_mut()
            .set_pointer(at, ctrl);
    }

    /// [`Head::hover`] with `ctrl` as the head's keyboards hold it now,
    /// drawing the head again when that shows or hides the overlay.
    pub(crate) fn rehover(&mut self, ctrl: bool) {
        self.draw_now |= ctrl != self.pointer.ctrl;
        self.hover(ctrl);
    }

    /// Hides the pointer, as `pointer-hide-while-typing` does at a key:
    /// it hovers nothing from then on.
    pub(crate) fn hide_pointer(&mut self) {
        self.pointer.visible = false;
        self.hover(self.pointer.ctrl);
    }

    /// The cell under the pointer while it shows and is inside the grid.
    fn pointer_over(&self) -> Option<(usize, usize)> {
        if !self.pointer.visible {
            return None;
        }
        let col = usize::try_from(self.pointer.x.checked_div(self.cell.0)?).ok()?;
        let row = usize::try_from(self.pointer.y.checked_div(self.cell.1)?).ok()?;
        (col < self.grid.0 && row < self.grid.1).then_some((col, row))
    }

    /// Reports a pointer event at the pointer to the program.
    fn report_pointer(&mut self, button: MouseButton, event: MouseEvent, mods: Mods) {
        let (col, row) = self.pointer_cell();
        let (x, y) = (self.pointer.x, self.pointer.y);
        self.console
            .term
            .terminal
            .mouse(col, row, x, y, button, event, mods);
    }

    /// A button that selects or pastes: the left button
    /// starts a selection that its drag extends and its release copies, a
    /// double click selects and copies a word, and a triple click a line,
    /// as xterm's does; the middle button pastes at its release, as
    /// xterm's does, and the right clears the selection. A release that
    /// ends no drag clears the selection and leaves the buffer as it was,
    /// as xterm takes no empty selection.
    ///
    /// With `ctrl` held (ADR-1002, "What a link does" and "What the marks
    /// are for"), the left button on a link copies its URI into the
    /// buffer, replacing what it held, and clears the selection; nothing
    /// is opened and nothing is sent to the program. The right button on a
    /// line of a command's output, as OSC 133 marked it, selects that
    /// output as whole lines and copies it, and its release keeps the
    /// selection. Anywhere else the buttons do what they do without Ctrl.
    fn select_button(
        &mut self,
        button: Button,
        pressed: bool,
        double_click: bool,
        ctrl: bool,
        selection: &mut Option<Vec<u8>>,
    ) {
        let (col, row) = self.pointer_cell();
        match (button, pressed) {
            (Button::Left, true) if ctrl && self.copy_link(selection) => {
                self.pointer.clicks = 0;
                self.pointer.drag = None;
            }
            (Button::Right, true) if ctrl => {
                self.pointer.drag = None;
                let screen = self.console.term.terminal.screen_mut();
                self.pointer.output = screen.select_output(col, row);
                if self.pointer.output {
                    self.copy(selection);
                } else {
                    screen.clear_selection();
                }
            }
            (Button::Right, false) if std::mem::take(&mut self.pointer.output) => {}
            (Button::Left, true) => {
                self.pointer.clicks = match self.pointer.clicks {
                    1 if double_click => 2,
                    2 if double_click => 3,
                    _ => 1,
                };
                self.pointer.drag = None;
                let screen = self.console.term.terminal.screen_mut();
                match self.pointer.clicks {
                    1 => {
                        screen.select_start(col, row);
                        self.pointer.drag = Some(Drag {
                            from: (col, row),
                            moved: false,
                        });
                    }
                    2 => {
                        screen.select_word(col, row);
                        self.copy(selection);
                    }
                    _ => {
                        screen.select_line(col, row);
                        self.copy(selection);
                    }
                }
            }
            (Button::Left, false) => match self.pointer.drag.take() {
                Some(Drag { moved: true, .. }) => self.copy(selection),
                Some(Drag { moved: false, .. }) => {
                    self.console.term.terminal.screen_mut().clear_selection();
                }
                None => {}
            },
            (Button::Middle, true) => {}
            (Button::Middle, false) => {
                self.paste(selection.as_deref());
                self.console.term.terminal.screen_mut().clear_selection();
            }
            (Button::Right, _) => {
                self.pointer.drag = None;
                self.console.term.terminal.screen_mut().clear_selection();
            }
        }
    }

    /// Copies the URI of the link under the pointer into the selection
    /// buffer and clears the selection. Returns false, changing nothing,
    /// when the pointer is over no link.
    fn copy_link(&mut self, selection: &mut Option<Vec<u8>>) -> bool {
        let over = self.pointer_over();
        let screen = self.console.term.terminal.screen_mut();
        let Some(uri) = over
            .and_then(|(x, y)| screen.link_at(x, y))
            .and_then(|link| screen.link_uri(link))
        else {
            return false;
        };
        *selection = Some(uri.as_bytes().to_vec());
        screen.clear_selection();
        true
    }

    /// The link hints key (`key-link-hints`): labels each link in the
    /// shown console's view with letters and shows how to pick one on the
    /// overlay row, or ends link hints while they are on. With no link in
    /// the view, no hints start, and the overlay row says so until the next
    /// key press or pointer movement.
    ///
    /// References:
    /// - ADR-1002, section 7: the key, the labels, and the screen with no
    ///   links.
    pub(crate) fn link_hints_key(&mut self) {
        self.draw_now = true;
        if self.hints.is_some() {
            self.end_link_hints();
            return;
        }
        let screen = self.console.term.terminal.screen_mut();
        let links = screen.view_links();
        if links.is_empty() {
            screen.set_overlay_note(Some(crate::notice::NO_LINKS.to_owned()));
            self.note_shows = true;
            return;
        }
        let labels = crate::hints::labels(links.len());
        screen.set_link_hints(links.into_iter().zip(labels).collect());
        screen.set_overlay_note(Some(crate::notice::LINK_HINTS.to_owned()));
        self.note_shows = false;
        self.hints = Some(crate::hints::Hints::default());
    }

    /// A key press while link hints are on, with the keysyms `keysyms`
    /// and with Ctrl, Alt or Super held when `command`: a letter narrows
    /// the labels, Backspace takes one back, a whole label copies its
    /// link's address into the seat's `selection` buffer, and any other key
    /// ends hints. vtium takes the key, so none reaches the program.
    /// Returns false, taking nothing, while hints are off.
    ///
    /// References:
    /// - ADR-1002, section 7: typing a label, the copy, and how hints end.
    pub(crate) fn hint_key(
        &mut self,
        keysyms: &[u32],
        command: bool,
        selection: &mut Option<Vec<u8>>,
    ) -> bool {
        let Some(hints) = self.hints.as_mut() else {
            return false;
        };
        self.draw_now = true;
        let screen = self.console.term.terminal.screen_mut();
        let labelled: Vec<_> = screen
            .link_hints()
            .iter()
            .map(|h| (h.link, h.label.clone()))
            .collect();
        match hints.key(&labelled, crate::hints::hint_key(keysyms, command)) {
            crate::hints::Step::Typed => {
                let hints = hints.clone();
                screen.show_link_hints(|label| hints.shows(label));
            }
            crate::hints::Step::Ignored => {}
            crate::hints::Step::Picked(link) => {
                let uri = screen.link_uri(link).map(str::to_owned);
                self.end_link_hints();
                if let Some(uri) = uri {
                    let screen = self.console.term.terminal.screen_mut();
                    screen.clear_selection();
                    let note = crate::notice::link_copied(&uri);
                    screen.set_overlay_note(Some(note));
                    self.note_shows = true;
                    *selection = Some(uri.into_bytes());
                }
            }
            crate::hints::Step::End => self.end_link_hints(),
        }
        true
    }

    /// Ends link hints, if they are on: the labels and the overlay row's
    /// line go.
    pub(crate) fn end_link_hints(&mut self) {
        if self.hints.take().is_some() {
            let screen = self.console.term.terminal.screen_mut();
            screen.set_link_hints(Vec::new());
            screen.set_overlay_note(None);
            self.draw_now = true;
        }
    }

    /// Ends vtium's note on the overlay row, if one shows after link
    /// hints: at a key press or a pointer movement.
    pub(crate) fn end_note(&mut self) {
        if std::mem::take(&mut self.note_shows) {
            self.console
                .term
                .terminal
                .screen_mut()
                .set_overlay_note(None);
            self.draw_now = true;
        }
    }

    /// Copies the selected text into the selection buffer; with nothing
    /// selected the buffer keeps what it holds.
    fn copy(&self, selection: &mut Option<Vec<u8>>) {
        if let Some(text) = self
            .console
            .term
            .terminal
            .screen()
            .selection_text()
            .filter(|t| !t.is_empty())
        {
            *selection = Some(text.into_bytes());
        }
    }

    /// Pastes the selection buffer to the program, filtered, and
    /// bracketed while it asks (`Terminal::paste`).
    pub(crate) fn paste(&mut self, selection: Option<&[u8]>) {
        if let Some(text) = selection {
            self.console.term.terminal.paste(text);
        }
    }
}

/// One frit in use, shared by every head that draws it (ADR-1401 D1):
/// one glyph helper for each frit, started on the first need (ADR-1301
/// D2), the store its glyphs go into, the cells it was asked for, and its
/// fonts' own cell once asked.
pub(crate) struct Frit {
    pub(crate) frit: crate::helper::FritText,
    pub(crate) generated: crate::deferred::Shared,
    pub(crate) helper: Option<crate::helper::Helper>,
    /// The helper cannot start: logged once, and the built-in font draws.
    pub(crate) refused: bool,
    /// The cells whose glyphs the helper was asked for, over every head
    /// drawing the frit.
    pub(crate) asked: Vec<vtium_font::spacing::SpacedCell>,
    /// The helper's answer to each cell query, or why there was none, by
    /// the height asked at.
    pub(crate) own: BTreeMap<u32, Result<crate::helper::OwnCell, crate::helper::NoCell>>,
}

impl Frit {
    /// The answer that holds at `height` for a frit whose text guesses it
    /// is `outline`, by what the console knows of it now. The answers, and
    /// not the guess, say which kind the frit is: one outline cell held at
    /// any height makes it an outline frit. A bitmap first source's own
    /// cell holds at every height. So does a failure to answer a bitmap
    /// frit's query, since a bitmap frit asks, and may wait, only at its
    /// first frame and at an OSC 50 switch (ADR-1200 D17): a refusal that
    /// came in time holds before a query that had no answer in time. An
    /// outline frit's answer holds at the height it was asked at alone.
    pub(crate) fn answer_at(
        &self,
        height: u32,
        outline: bool,
    ) -> Option<Result<crate::helper::OwnCell, crate::helper::NoCell>> {
        let outline = outline
            || self
                .own
                .values()
                .any(|a| matches!(a, Ok(crate::helper::OwnCell::Outline(_))));
        let failed = |late: bool| {
            self.own
                .values()
                .find(move |a| a.as_ref().is_err_and(|no| no.late == late))
        };
        let bitmap = self
            .own
            .values()
            .find(|a| matches!(a, Ok(crate::helper::OwnCell::Bitmap(_))));
        let any = (!outline)
            .then(|| failed(false).or_else(|| failed(true)))
            .flatten();
        bitmap.or(any).or_else(|| self.own.get(&height)).cloned()
    }
}

impl Head {
    /// The name of the frit the head draws, a frit's as it was given.
    pub(crate) fn frit(&self) -> Option<&str> {
        match &self.font {
            Some(Chosen::Frit { name, .. }) => Some(name),
            _ => None,
        }
    }
}

/// What the start runs for vtium.conf's sections, the flow (ADR-1401 D7,
/// ADR-1403 D3): the outcome their three levels resolve to, and the rules
/// that outcome runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub outcome: vtium_settings::Outcome,
    /// The file's own rules, what survives of them, the compiled-in
    /// configuration, or, for a run of nothing, no rule under the closed
    /// policy, so no input is delivered and the display guard lights the
    /// boot display for the notice alone.
    pub rules: vtium_settings::Config,
    /// The panic screen's report, for a broken closed file (ADR-1401 D7).
    pub(crate) report: Option<vtium_render::NoticeReport>,
    /// The VT vtium runs on, whose heads it builds (ADR-1401 D2): `None`
    /// without a kernel VT, where every head runs.
    pub(crate) vt: Option<u16>,
}

impl Start {
    /// The start of a trusted vtium.conf at `path` whose bytes are
    /// `bytes`: each error, warning and note of its sections logged with
    /// its line. A file with no flow, one with no section and no policy
    /// line, runs the compiled-in flow, as a missing file does.
    pub fn trusted(path: &std::path::Path, bytes: &[u8]) -> Start {
        use vtium_settings::at;
        let Some(reading) = vtium_settings::sections(bytes) else {
            return Start::of(
                &vtium_settings::Read::Missing,
                vtium_settings::Config::builtin(),
            );
        };
        for e in &reading.errors.errors {
            log::error!("{}", at(path, e.line(), e));
        }
        if reading.errors.more > 0 {
            let more = crate::notice::more_errors(reading.errors.more);
            log::error!("{}", at(path, None, more));
        }
        for w in &reading.parsed.warnings {
            log::warn!("{}", at(path, Some(w.line()), w));
        }
        for n in &reading.parsed.notes {
            log::info!("{}", at(path, Some(n.line()), n));
        }
        let read = vtium_settings::Read::Trusted(reading.trusted());
        let mut start = Start::of(&read, reading.parsed.config);
        if start.outcome.line == Some(vtium_settings::Line::ClosedOff) {
            // a policy line vtium cannot read is why the file is closed and
            // broken, so its error comes first, then the rest in their order
            let unreadable = |e: &&vtium_settings::Error| {
                matches!(e.problem, vtium_settings::Problem::UnreadablePolicy(_))
            };
            let errors = &reading.errors.errors;
            let first: Vec<String> = errors
                .iter()
                .filter(unreadable)
                .chain(errors.iter().filter(|e| !unreadable(e)))
                .take(PANIC_ERRORS_MAX)
                .map(|e| at(path, e.line(), e).to_string())
                .collect();
            let more = errors
                .len()
                .saturating_sub(first.len())
                .saturating_add(reading.errors.more);
            start.report = Some(crate::notice::panic(path, first, more));
        }
        start
    }

    /// The start on the path `read`, `file` being what survives of a
    /// trusted file.
    fn of(read: &vtium_settings::Read, file: vtium_settings::Config) -> Start {
        use vtium_settings::Runs;
        let outcome = vtium_settings::resolve(read);
        let rules = match outcome.runs {
            Runs::File | Runs::NoHead | Runs::Survivors => file,
            Runs::Builtin => vtium_settings::Config::builtin(),
            Runs::Off => vtium_settings::Config {
                policy: vtium_settings::Policy::Closed,
                survivors: true,
                ..vtium_settings::Config::default()
            },
        };
        Start {
            outcome,
            rules,
            report: None,
            vt: None,
        }
    }

    /// The start on VT `vt`, which builds the heads that run there
    /// (ADR-1401 D2): `None` without a kernel VT, where every head runs.
    #[must_use]
    pub fn on_vt(self, vt: Option<u16>) -> Start {
        Start { vt, ..self }
    }

    /// The VT the start builds the heads of, `None` for every head.
    pub fn vt(&self) -> Option<u16> {
        self.vt
    }

    /// The console line the start shows, from the catalog: `None` for a
    /// silent start.
    pub fn line(&self) -> Option<&'static str> {
        self.outcome.line.map(vtium_settings::Line::text)
    }

    /// The notice the start shows: its console line and the next step,
    /// or for a broken closed file the panic screen's report, `None` for a
    /// silent start.
    pub fn notice(&self) -> Option<String> {
        self.report
            .as_ref()
            .map(vtium_render::NoticeReport::text)
            .or_else(|| self.outcome.line.map(outcome_notice))
    }

    /// The panic screen's report, for a broken closed file (ADR-1401 D7).
    pub fn report(&self) -> Option<&vtium_render::NoticeReport> {
        self.report.as_ref()
    }
}

/// The notice of an outcome's console line `line` (ADR-1401 D7): the line
/// as the catalog words it, then what to do next about the installed
/// vtium.conf.
pub fn outcome_notice(line: vtium_settings::Line) -> String {
    let next = line.next(std::path::Path::new(vtium_settings::CONF_FILE));
    format!("{}\n{next}", line.text())
}

/// The flow the start runs (ADR-1401 D3, D7; ADR-1403 D3): vtium.conf's
/// sections as [`crate::config::load`] found the file at `path`, resolved
/// at their three levels. A missing file, and one with no flow, runs the
/// compiled-in flow, silently; a file that fails the ownership check, or
/// that cannot be read as a file, is never read and runs the shipped
/// rules, `load` having reported why; a trusted file runs what its policy
/// and its errors leave ([`vtium_settings::resolve`]). Each error is
/// logged with its line, and the file is never written.
pub fn rules(path: &std::path::Path, file: &crate::config::File) -> Start {
    use crate::config::File;
    use vtium_settings::Read;
    let builtin = vtium_settings::Config::builtin;
    match file {
        File::Missing => Start::of(&Read::Missing, builtin()),
        File::Read(bytes) => Start::trusted(path, bytes),
        File::Untrusted(_) => Start::of(&Read::Untrusted, builtin()),
        File::Inaccessible => Start::of(&Read::Inaccessible, builtin()),
    }
}

/// The head a display joins on the VT of `heads`: the one the first rule
/// that places `display` there names (ADR-1401 D3), by its index among the
/// heads vtium built. A display a rule sends `off`, one that stays with a
/// head on another VT, and one that no rule claims join none: the error is
/// the display's log line. For a display no rule claims, the line carries
/// the rule that would give it the first head of this VT, ready to paste,
/// or, when no head runs here, says to declare one first and writes the
/// rule for it.
pub(crate) fn place_display(
    rules: &vtium_settings::Config,
    heads: &vt::VtHeads,
    display: &vtium_settings::Identity,
) -> Result<usize, String> {
    let placed = heads.walk(rules, display);
    let name = display.connector.as_deref().unwrap_or("?").escape_debug();
    if let Some(h) = heads.head(placed.place) {
        return Ok(h);
    }
    match (placed.place, placed.by) {
        (Place::Elsewhere(other), By::Rule(line)) => {
            let other = rules.heads.get(other).map_or("?", |h| h.name.as_str());
            let vt = heads
                .vt()
                .map_or_else(String::new, |vt| format!(" on VT {vt}"));
            Err(format!(
                "display {name} stays dark{vt}: the rule on line {line} of vtium.conf gives it to head {other}, which runs on other VTs"
            ))
        }
        (_, By::Rule(line)) => Err(format!(
            "display {name} stays off: the rule on line {line} of vtium.conf sends it to off"
        )),
        _ => {
            let unclaimed = format!("display {name} stays off: no rule in vtium.conf matches it");
            // with no head declared, the rule is written for the head the
            // person declares first, NAME standing for its name
            let first = heads
                .place(0)
                .and_then(|p| match p {
                    Place::Head(i) => rules.heads.get(i),
                    _ => None,
                })
                .map(|h| h.name.as_str());
            let Some(rule) = vtium_settings::rule_for(display, first.unwrap_or("NAME")) else {
                return Err(format!(
                    "{unclaimed}. {}",
                    vtium_devices::why_unnamed(
                        display,
                        vtium_devices::udev_daemon_runs(std::path::Path::new(
                            vtium_devices::UDEV_CONTROL,
                        ))
                    )
                ));
            };
            Err(match first {
                Some(_) => format!("{unclaimed}; add the rule `{rule}` to give it a head"),
                None if !rules.heads.is_empty() => format!(
                    "{unclaimed}, and no head of vtium.conf runs on this VT to give it. Name this VT in a head's `vt` key first, then add the rule `{rule}`."
                ),
                None => format!(
                    "{unclaimed}, and vtium.conf declares no head to give it. Declare a head first with a `[head NAME]` section, then add the rule `{rule}`."
                ),
            })
        }
    }
}

/// What a wheel event does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wheel {
    /// A report of the wheel's button to the program tracking the pointer.
    Report(MouseButton),
    Zoom(Zoom),
    /// [`WHEEL_LINES`] of scrollback.
    Scroll {
        up: bool,
    },
}

/// What a wheel event of `steps` does: one report while the program
/// tracks the pointer, else a zoom with Ctrl, else a scroll, whatever
/// the number of steps. Under `natural` scrolling the report and the
/// scroll go the other way, and the zoom keeps the wheel's own direction.
fn wheel(steps: i32, natural: bool, tracking: bool, ctrl: bool) -> Wheel {
    let up = (steps > 0) != natural;
    if tracking {
        Wheel::Report(if up {
            MouseButton::WheelUp
        } else {
            MouseButton::WheelDown
        })
    } else if ctrl {
        Wheel::Zoom(if steps > 0 { Zoom::In } else { Zoom::Out })
    } else {
        Wheel::Scroll { up }
    }
}

fn mouse_button(b: Button) -> MouseButton {
    match b {
        Button::Left => MouseButton::Left,
        Button::Middle => MouseButton::Middle,
        Button::Right => MouseButton::Right,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The panic screen of [`a_broken_closed_files_start_shows_the_panic_screens_report`]'s file.
    const PANIC: &str = concat!(
        "vtium.conf has errors and counts as closed: all input is off.\n",
        "No display head can run because of the errors in /etc/vtium/vtium.conf, listed below.\n",
        "/etc/vtium/vtium.conf:4: `consoles` cannot be \"0\": it takes 1 or more.\n",
        "/etc/vtium/vtium.conf:5: `isolated` cannot be \"maybe\". Change it to one of `yes`, `no`.\n",
        "/etc/vtium/vtium.conf:7: This rule sends devices to head \"k\\u{202e}x\", but the file has no head of that name. Correct the name, or add a `[head NAME]` section for it.\n",
        "More errors: 2\n",
        "This console takes no input. For the full report, run vtium check-config /etc/vtium/vtium.conf over ssh or from other boot media.",
    );

    // ADR-1401 D7, ADR-1403 D3: the start runs vtium.conf's sections, the
    // compiled-in flow for a file with none and for no file, what survives
    // of a partly broken one with its console line, and the shipped rules,
    // with the skipped line, for a file the ownership check fails
    #[test]
    fn the_start_runs_vtium_conf_s_sections_else_the_shipped_rules() {
        use crate::config::File;
        let path = std::path::Path::new("/etc/vtium/vtium.conf");
        let read = |text: &str| rules(path, &File::Read(text.as_bytes().to_vec()));
        let valid = "font-size=12\nversion = 1\n[head desk]\n[rules]\ndisplay * -> desk\n";
        let ran = read(valid);
        assert_eq!(ran.line(), None);
        assert_eq!(
            ran.rules
                .heads
                .iter()
                .map(|h| h.name.as_str())
                .collect::<Vec<_>>(),
            ["desk"]
        );
        let builtin = (vtium_settings::Config::builtin(), None);
        for no_flow in ["font-size=12\nmouse\n", ""] {
            let ran = read(no_flow);
            assert_eq!((ran.rules, ran.outcome.line), builtin, "{no_flow:?}");
        }
        let ran = rules(path, &File::Missing);
        assert_eq!((ran.rules, ran.outcome.line), builtin);
        let partly = "font-size=12\nversion = 1\n[head desk]\n[rules]\ndisplay * -> desc\ndisplay * -> desk\n";
        let ran = read(partly);
        assert_eq!(ran.outcome.runs, vtium_settings::Runs::Survivors);
        assert_eq!(
            ran.line(),
            Some("vtium.conf has errors: running the parts without errors.")
        );
        // the rule keeps its line in the whole file
        assert_eq!(
            ran.rules.rules.iter().map(|r| r.line).collect::<Vec<_>>(),
            [6]
        );
        let why = vtium_settings::Untrusted::Owner {
            path: vtium_settings::Quoted::path(path),
            uid: 1000,
        };
        let ran = rules(path, &File::Untrusted(why));
        assert_eq!(ran.rules, vtium_settings::Config::builtin());
        assert_eq!(
            ran.notice().as_deref(),
            Some(
                "vtium.conf not used: running the built-in configuration.\nTo see why, run vtium check-config /etc/vtium/vtium.conf."
            )
        );
        let ran = rules(path, &File::Inaccessible);
        assert_eq!(
            ran.line(),
            Some("vtium.conf not used: running the built-in configuration.")
        );
    }

    // ADR-1403 D3: the start never judges the complete route, since
    // missing hardware never makes a file invalid at start: a closed file
    // whose rules send no keyboard to its head runs as written, silently
    // covers: platform.heads.policy
    #[test]
    fn a_file_with_no_complete_route_runs_at_start() {
        let text = "version = 1\npolicy = closed\n[head desk]\n[rules]\ndisplay * -> desk\n";
        let start = Start::trusted(
            std::path::Path::new("/etc/vtium/vtium.conf"),
            text.as_bytes(),
        );
        assert_eq!(start.outcome.runs, vtium_settings::Runs::File);
        assert_eq!(start.notice(), None);
        assert_eq!(
            start
                .rules
                .heads
                .iter()
                .map(|h| h.name.as_str())
                .collect::<Vec<_>>(),
            ["desk"]
        );
    }

    // ADR-1401 D7: a broken closed file's start shows the panic screen:
    // its console line, that no head is left, its first errors with their
    // file and line, escaped, the count of the rest, and what to do next
    // covers: platform.heads.policy
    #[test]
    fn a_broken_closed_files_start_shows_the_panic_screens_report() {
        let text = "version = 1\npolicy = closed\n[head kiosk]\nconsoles = 0\nisolated = maybe\n[rules]\ndisplay * -> k\u{202e}x\ninput * -> desc\ninput * -> nowhere\n";
        let start = Start::trusted(
            std::path::Path::new("/etc/vtium/vtium.conf"),
            text.as_bytes(),
        );
        assert_eq!(start.outcome.line, Some(vtium_settings::Line::ClosedOff));
        let shown = start.notice().unwrap_or_default();
        assert_eq!(shown, PANIC);
        assert!(
            !shown
                .chars()
                .any(|c| c != '\n' && (c.is_control() || c == '\u{202e}')),
            "escaped: {shown:?}"
        );
        // any other start shows its console line and next step alone
        let partly = "version = 1\npolicy = closed\n[head desk]\n[head kiosk]\nconsoles = 0\n[rules]\ndisplay * -> desk\n";
        let start = Start::trusted(
            std::path::Path::new("/etc/vtium/vtium.conf"),
            partly.as_bytes(),
        );
        assert_eq!(
            start.notice(),
            Some(outcome_notice(vtium_settings::Line::Partly))
        );
    }

    // ADR-1401 D7: when a policy line vtium cannot read is why the file is
    // closed and broken, the panic screen lists that line's error first,
    // ahead of the errors that name no line and sort first otherwise, and
    // then the rest in their order
    // covers: platform.heads.policy
    #[test]
    fn the_panic_screen_lists_an_unreadable_policy_lines_error_first() {
        // past the file bound, with a section and no `version`: the two
        // errors that name no line would sort ahead of it
        let mut text = String::from("junk\npolicy = opne\n[head a]\n");
        while text.len() <= vtium_settings::FILE_MAX {
            text.push_str("# padding past the bound\n");
        }
        let start = Start::trusted(
            std::path::Path::new("/etc/vtium/vtium.conf"),
            text.as_bytes(),
        );
        assert_eq!(start.outcome.line, Some(vtium_settings::Line::ClosedOff));
        let items = start.report().map(|r| r.items.clone()).unwrap_or_default();
        assert_eq!(items.len(), PANIC_ERRORS_MAX, "{items:?}");
        assert!(
            items.first().is_some_and(
                |i| i.starts_with("/etc/vtium/vtium.conf:2: `policy` cannot be \"opne\"")
            ),
            "{items:?}"
        );
        // the others follow in their order: the two errors with no line
        assert!(
            items
                .get(1)
                .is_some_and(|i| i.starts_with("/etc/vtium/vtium.conf: This file is too long")),
            "{items:?}"
        );
        assert!(
            items.get(2).is_some_and(
                |i| i.starts_with("/etc/vtium/vtium.conf: `version = 1` must be at the top")
            ),
            "{items:?}"
        );
        assert_eq!(start.report().map(|r| r.more), Some(0));
    }

    // ADR-1004 D6: a row of Arabic asks the helper for each letter's
    // joined form, keyed with U+200D on the sides it joins, for lam and
    // alef as their ligature, and for the presentation form each of those
    // draws where no font holds the joined form. Beh, lam and alef make
    // beh's initial form, lam's medial and alef's final, and lam-alef's
    // final ligature
    // covers: text.bidi
    #[cfg(feature = "bidi")]
    #[test]
    #[expect(
        clippy::disallowed_methods,
        clippy::panic,
        reason = "a test's clock is the host's, and a test fails by panicking"
    )]
    fn a_row_of_arabic_asks_for_its_joined_forms() {
        const ZWJ: char = '\u{200d}';
        let (beh, lam, alef) = ('\u{628}', '\u{644}', '\u{627}');
        let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
        let clock: Clock = std::rc::Rc::new(Instant::now);
        let mut head = Head::new(
            "h",
            &config,
            Vec::new(),
            terminal(&config, (0, 0), 0, clock),
        );
        head.console.term.terminal.input("بلا".as_bytes());
        let shown = head.visible();
        let Some(regular) = shown.first() else {
            panic!("no style shown");
        };
        for key in [
            vec![beh, ZWJ],
            vec![ZWJ, lam, ZWJ],
            vec![ZWJ, alef],
            vec![ZWJ, lam, alef],
        ] {
            assert!(regular.clusters.contains(&key), "{key:?}: {regular:?}");
        }
        for form in ['\u{fe91}', '\u{fee0}', '\u{fe8e}', '\u{fefc}'] {
            assert!(regular.chars.contains(&form), "{form:?}: {regular:?}");
        }
        assert!(
            !regular.chars.contains(&ZWJ),
            "U+200D is asked for in keys alone"
        );
    }

    // `smooth-scroll` sets where a head's grid sits: a head's own value wins
    // over its look's, and both win over the top level's. Smooth scrolling
    // on puts the grid at the bottom, with the spare lines as `partial-row`
    // says, from the look or else the top level. Off, by default or by any
    // level, centres the grid. A build without the `smooth-scroll` feature
    // centres it on every head.
    //
    // References:
    // - ADR-1310 D7: the three levels of `smooth-scroll`, the head's winning.
    // - ADR-1310 D12, "With smooth scrolling off": the grid centred whatever `partial-row` says.
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn smooth_scroll_from_the_head_its_look_or_the_top_level_places_the_grid() {
        use vtium_render::{PartialRow, Placement};
        let path = std::path::Path::new("/etc/vtium/vtium.conf");
        let text = "version = 1\nsmooth-scroll = off\npartial-row = fade\n\
                    [look on]\nsmooth-scroll = on\npartial-row = blank\n\
                    [look off]\nsmooth-scroll = off\n\
                    [head a]\nlook = on\n[head b]\nlook = off\nsmooth-scroll = on\n\
                    [head c]\nlook = on\nsmooth-scroll = off\n[head d]\n";
        let top = crate::config::load(&[], &mut |p: &std::path::Path| {
            Ok((p == path).then(|| text.as_bytes().to_vec()))
        })
        .config;
        let rules = vtium_settings::sections(text.as_bytes())
            .map(|s| s.parsed.config)
            .unwrap_or_default();
        let under = |name: &str| {
            let settings: Vec<vtium_settings::Setting> = rules
                .head(name)
                .map(|h| {
                    rules
                        .settings(h)
                        .into_iter()
                        .map(|(_, s)| s.clone())
                        .collect()
                })
                .unwrap_or_default();
            top.for_head(path, &settings).0
        };
        let none = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
        let built = |p: Placement| match cfg!(feature = "smooth-scroll") {
            true => p,
            false => Placement::Centred,
        };
        for (config, want, what) in [
            (
                under("a"),
                built(Placement::Bottom(PartialRow::Blank)),
                "on in the look, over the top level's off",
            ),
            (
                under("b"),
                built(Placement::Bottom(PartialRow::Fade)),
                "on in the head, over its look's off",
            ),
            (
                under("c"),
                Placement::Centred,
                "off in the head, over its look's on",
            ),
            (under("d"), Placement::Centred, "off at the top level"),
            (none, Placement::Centred, "unset"),
        ] {
            let clock: Clock = std::rc::Rc::new(Instant::now);
            let head = Head::new(
                "h",
                &config,
                Vec::new(),
                terminal(&config, (0, 0), 0, clock),
            );
            assert_eq!(head.render_config(&config).placement, want, "{what}");
        }
    }

    // ADR-1308 D8: `font-ligatures` in vtium.conf reaches the console. With
    // it on, the head's renderer draws ligatures and the glyphs the head
    // asks the helper for hold both pieces of `->`. Off, by default or
    // under a look that turns it off, the head asks for no piece
    // covers: text.ligatures
    #[test]
    #[cfg(feature = "bidi")]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn font_ligatures_reaches_the_renderer_and_the_glyphs_asked_for() {
        let path = std::path::Path::new("/etc/vtium/vtium.conf");
        let text = "version = 1\nfont-ligatures = on\n[look plain]\nfont-ligatures = off\n\
                    [head a]\nlook = plain\n[head b]\n";
        let top = crate::config::load(&[], &mut |p: &std::path::Path| {
            Ok((p == path).then(|| text.as_bytes().to_vec()))
        })
        .config;
        let rules = vtium_settings::sections(text.as_bytes())
            .map(|s| s.parsed.config)
            .unwrap_or_default();
        let under = |name: &str| {
            let settings: Vec<vtium_settings::Setting> = rules
                .head(name)
                .map(|h| {
                    rules
                        .settings(h)
                        .into_iter()
                        .map(|(_, s)| s.clone())
                        .collect()
                })
                .unwrap_or_default();
            top.for_head(path, &settings).0
        };
        let none = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
        let arrow = ['-', '>'];
        let pieces: Vec<Vec<char>> = (0..2u8)
            .filter_map(|start| {
                let mut key = Vec::new();
                vtium_font::syllable::Piece::new(start, 1, 2)?.key(&arrow, &mut key);
                Some(key)
            })
            .collect();
        assert_eq!(pieces.len(), 2);
        for (config, on, what) in [
            (under("b"), true, "on in vtium.conf"),
            (under("a"), false, "off in the head's look"),
            (none, false, "unset"),
        ] {
            let clock: Clock = std::rc::Rc::new(Instant::now);
            let mut head = Head::new(
                "h",
                &config,
                Vec::new(),
                terminal(&config, (0, 0), 0, clock),
            );
            head.console.term.terminal.input(b"a -> b");
            assert_eq!(head.render_config(&config).ligatures, on, "{what}");
            let shown = head.visible();
            let asked = shown
                .first()
                .map(|s| s.clusters.clone())
                .unwrap_or_default();
            for key in &pieces {
                assert_eq!(asked.contains(key), on, "{what}: {key:?} in {asked:?}");
            }
        }
    }

    // ADR-1006 D8: what a head shows carries its terminal's cluster width,
    // so the helper places each cluster in the cells the terminal gives it
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn what_a_head_shows_carries_its_cluster_width() {
        for (text, want) in [
            ("", vtium_term::ClusterWidth::Double),
            ("cluster-width = single\n", vtium_term::ClusterWidth::Single),
        ] {
            let config = crate::config::load(&[], &mut |p: &std::path::Path| {
                Ok((p == std::path::Path::new("/etc/vtium/vtium.conf"))
                    .then(|| text.as_bytes().to_vec()))
            })
            .config;
            let clock: Clock = std::rc::Rc::new(Instant::now);
            let mut head = Head::new(
                "h",
                &config,
                Vec::new(),
                terminal(&config, (0, 0), 0, clock),
            );
            head.console.term.terminal.input("\x1b[1mक्ष".as_bytes());
            let shown = head.visible();
            assert!(shown.len() >= 2, "{shown:?}");
            assert!(shown.iter().all(|s| s.cluster_width == want), "{text:?}");
        }
    }

    // ADR-1401 D7, D9: the screen the display guard lights for a notice
    // alone draws it as a report, which keeps its next step on a display
    // too small for all of it; a head draws its notices as they come
    // covers: platform.heads.guards
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn the_notice_screen_draws_its_notice_as_a_report() {
        let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
        let clock: Clock = std::rc::Rc::new(Instant::now);
        let term = || terminal(&config, (0, 0), 0, std::rc::Rc::clone(&clock));
        let report = crate::notice::panic(
            std::path::Path::new("vtium.conf"),
            vec!["vtium.conf:4: an error".to_owned()],
            0,
        );
        let mut screen = Head::notice_screen(&config, term());
        assert_eq!(screen.overlay(None).notice, None, "nothing yet");
        screen.set_report(report.clone());
        assert_eq!(screen.notice(), Some(report.text().as_str()));
        let overlay = screen.overlay(None);
        assert_eq!(
            overlay.notice,
            Some(vtium_render::Notice::report(report.clone()))
        );
        assert!(overlay.problem);
        // a notice that is no report draws as it is, and replaces the report
        screen.set_notice("No head has a connected display.");
        assert_eq!(
            screen.overlay(None).notice,
            Some(vtium_render::Notice::new(
                "No head has a connected display."
            ))
        );
        let mut head = Head::new("h", &config, Vec::new(), term());
        head.add_notice(&report.text());
        assert_eq!(
            head.overlay(None).notice,
            Some(vtium_render::Notice::new(report.text()))
        );
    }

    // A console shown on a head with no display takes its own cell with
    // its grid, since no relayout runs to set it until a display comes, so
    // its pty's size is its own (ADR-1401 D8, `when-display-lost = keep`).
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn a_console_shown_on_an_unlit_head_brings_its_own_cell() {
        let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
        let clock: Clock = std::rc::Rc::new(Instant::now);
        let term = || terminal(&config, (0, 0), 0, std::rc::Rc::clone(&clock));
        let mut head = Head::new("h", &config, Vec::new(), term());
        let zoomed = Fit {
            grid: (40, 10),
            font_size: 32,
            cell: (16, 32),
            points: None,
            auto_size: false,
            asked: None,
        };
        head.hidden.push(Console::new(2, term(), zoomed));
        assert!(head.views.is_empty(), "unlit");
        head.show(1, false);
        assert_eq!(head.console.id, 2);
        let size = head.pty_size();
        assert_eq!(
            (size.cols, size.rows, size.cell_width, size.cell_height),
            (40, 10, 16, 32)
        );
        head.show(0, false);
        assert_eq!(head.pty_size().cell_width, CELL.0, "the first's own again");
    }

    // ADR-1201 D11: where the configured font draws nothing at its size,
    // the return at a session's end puts back all it changed: the font and
    // the switch that chose it, the shown console's size, the ended hidden
    // console's fit, and the configured size, so the next console opens
    // and the next session ends as before.
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn a_return_that_cannot_draw_puts_back_all_it_changed() {
        let load = |args: &[&str]| {
            let args: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
            crate::config::load(&args, &mut |_: &std::path::Path| Ok(None)).config
        };
        let config = load(&["--font-size=0"]);
        let clock: Clock = std::rc::Rc::new(Instant::now);
        let term = || terminal(&config, (0, 0), 0, std::rc::Rc::clone(&clock));
        let mut head = Head::new("h", &config, Vec::new(), term());
        let zoomed = Fit {
            grid: (20, 5),
            font_size: 32,
            cell: (16, 32),
            points: None,
            auto_size: false,
            asked: None,
        };
        head.hidden.push(Console::new(2, term(), zoomed));
        head.font = Some(Chosen::Builtin {
            name: Some("unscii-8"),
            cell: None,
        });
        head.switched = Some(2);
        (head.points, head.auto_size, head.font_size) = (None, false, 24);
        let before = |h: &Head| {
            (
                h.fresh_fit(),
                h.sized(),
                h.switched,
                (h.points, h.auto_size, h.font_size),
                h.hidden.first().map(|c| c.fit),
                h.chosen().name(16, "C").to_owned(),
            )
        };
        let was = before(&head);
        let mut kept = head.keep(2);
        head.reconfigure(&load(&["--font-size=12"]));
        head.switched = None;
        kept.font = Some(head.font.replace(Chosen::Builtin {
            name: Some("unifont"),
            cell: None,
        }));
        let fresh = head.fresh_fit();
        head.configured_size(
            2,
            Fit {
                grid: (40, 10),
                ..fresh
            },
        );
        head.configured_size(1, fresh);
        head.font_size = 16;
        assert_ne!(before(&head), was, "the return changed each");
        head.refont = false;
        head.put_back(kept);
        assert_eq!(before(&head), was);
        assert!(head.refont, "every renderer is rebuilt");
    }

    // ADR-1401 D5: the console the close chord closes is told nothing: no
    // focus-out joins what it owed its program, and nothing it owed is
    // sent; the console shown next gains the focus.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        clippy::unwrap_used,
        reason = "a test's clock is the host's, and a test fails by panicking"
    )]
    fn the_console_the_close_chord_closes_is_told_nothing() {
        let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
        let clock: Clock = std::rc::Rc::new(Instant::now);
        let term = || terminal(&config, (0, 0), 0, std::rc::Rc::clone(&clock));
        let mut head = Head::new("h", &config, Vec::new(), term());
        head.hidden.push(Console::new(2, term(), head.fresh_fit()));
        head.focused = true;
        for console in head.consoles_mut() {
            console.term.terminal.input(b"\x1b[?1004h");
        }
        // a status report the closing console owes its program
        head.console.term.terminal.input(b"\x1b[5n");
        let mut closed = head.close_shown(false).unwrap();
        assert_eq!(closed.id, 1);
        assert_eq!(
            closed.term.terminal.take_replies(),
            b"\x1b[0n",
            "no focus-out joined, and nothing owed was sent"
        );
        // the console shown next is console 2; its focus-in goes to its
        // pty, which closing_a_console_gives_the_console_shown_next_the_focus
        // reads through a real session
        assert_eq!(head.console.id, 2);
        assert!(head.close_shown(false).is_none(), "the last never closes");
    }

    // ADR-1401 D15: the kernel's messages come under the notices, the
    // newest KERNEL_MAX, and the line under them says that Esc dismisses
    // them and counts the seconds left, for one message or for several.
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn the_kernel_messages_end_with_the_line_esc_dismisses_them() {
        let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
        let term = terminal(&config, (0, 0), 0, std::rc::Rc::new(Instant::now));
        let mut head = Head::new("h", &config, Vec::new(), term);
        head.add_kernel("k0");
        assert_eq!(
            head.notice(),
            Some("k0\nPress Esc to dismiss this message (15)")
        );
        head.add_notice("No keyboard found. Connect one to type.");
        for n in 1..=KERNEL_MAX {
            head.add_kernel(&format!("k{n}"));
        }
        assert_eq!(
            head.notice(),
            Some(
                "No keyboard found. Connect one to type.\nk1\nk2\nk3\nk4\nk5\nPress Esc to dismiss these messages (15)"
            )
        );
        head.end_notices();
        assert_eq!(head.notice(), None, "no line is left once they end");
        head.add_notice("n");
        assert_eq!(
            head.notice(),
            Some("n"),
            "vtium's notices alone carry no line"
        );
    }

    // A head shows each notice once and the newest NOTICES_MAX; an ended
    // console's notice stands above them and stays when they end.
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn a_head_keeps_each_notice_once_and_the_newest_few() {
        let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
        let term = terminal(&config, (0, 0), 0, std::rc::Rc::new(Instant::now));
        let mut head = Head::new("h", &config, Vec::new(), term);
        for n in 0..6 {
            head.add_notice(&format!("n{n}"));
            head.add_notice(&format!("n{n}"));
        }
        assert_eq!(head.notice(), Some("n2\nn3\nn4\nn5"));
        head.console.ended = true;
        head.compose_notices();
        let ended = crate::notice::session_ended(&crate::grab::Bindings::default());
        assert_eq!(
            head.notice(),
            Some(format!("{ended}\nn2\nn3\nn4\nn5").as_str()),
            "the ended session's notice above the others"
        );
        head.notice_due = Some(Instant::now());
        head.end_notices();
        assert_eq!(
            (head.notice(), head.notice_due),
            (
                Some(crate::notice::session_ended(&crate::grab::Bindings::default()).as_str()),
                None
            )
        );
        assert!(!head.has_notices());
    }

    /// The colors a head built from the command line `args` draws its
    /// overlay in, each read off a 320x96 display in unifont, 40 by 6
    /// cells: a notice's text, box and edge; the full line's text, box and
    /// edge; and the minimal dot's circle and the cell behind it.
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn overlay_colors(args: &[&str]) -> [[u8; 3]; 8] {
        let args: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
        let loaded = crate::config::load(&args, &mut |_: &std::path::Path| Ok(None));
        assert_eq!(loaded.reports, [], "{args:?}");
        let config = loaded.config;
        let term = terminal(&config, (0, 0), 0, std::rc::Rc::new(Instant::now));
        let mut head = Head::new("h", &config, Vec::new(), term);
        let draw = |head: &Head| {
            let face: DisplayFace = Box::new(vtium_font::Unifont::new(16));
            let renderer =
                vtium_render::Renderer::new(Font::new(face), 320, 96, RenderConfig::default());
            let mut canvas = vtium_render::Canvas::new(320, 96, 0);
            head.overlay(None)
                .draw(&renderer, (40, 6), Orientation::Normal, &mut canvas);
            canvas
        };
        let rgb = |p: Option<u32>| {
            let [_, r, g, b] = p.unwrap_or_default().to_be_bytes();
            [r, g, b]
        };
        // the edge at the box's corner, the box inside the edge and above
        // the text, and the first pixel of the text's row that is neither
        let boxed = |c: &vtium_render::Canvas| {
            let (edge, paper) = (c.pixel(0, 0), c.pixel(3, 3));
            let ink = (6..22)
                .flat_map(|y| (6..300).map(move |x| (x, y)))
                .map(|(x, y)| c.pixel(x, y))
                .find(|&p| p != paper && p != edge);
            [rgb(ink.flatten()), rgb(paper), rgb(edge)]
        };
        head.add_notice("No keyboard was found.");
        let [n_ink, n_paper, n_edge] = boxed(&draw(&head));
        head.end_notices();
        head.status = Some("desk · console 1 of 1".to_owned());
        let [o_ink, o_paper, o_edge] = boxed(&draw(&head));
        head.status = None;
        head.mark = Some(vtium_render::Mark::Focus);
        let dot = draw(&head);
        let paper = dot.pixel(312, 0);
        let ink = (0..16)
            .flat_map(|y| (312..320).map(move |x| (x, y)))
            .map(|(x, y)| dot.pixel(x, y))
            .find(|&p| p != paper);
        [
            n_ink,
            n_paper,
            n_edge,
            o_ink,
            o_paper,
            o_edge,
            rgb(ink.flatten()),
            rgb(paper),
        ]
    }

    // ADR-1401 D5: with no color key set, a head draws the colors vtium
    // drew before the keys, but for the dot, which takes the on-screen
    // display's colors where it took the notice's.
    #[test]
    fn unset_color_keys_draw_vtiums_own_colors() {
        assert_eq!(
            overlay_colors(&[]),
            [
                [0x1f, 0x29, 0x33],
                [0xfe, 0xe2, 0xe2],
                [0xb9, 0x1c, 0x1c],
                [0xe5, 0xe7, 0xeb],
                [0x1f, 0x29, 0x33],
                [0x61, 0x6e, 0x7c],
                [0xe5, 0xe7, 0xeb],
                [0x1f, 0x29, 0x33],
            ]
        );
    }

    // ADR-1401 D5: each of the six color keys sets its own part of what a
    // head draws and no other: the notice's three, the full line's three,
    // and the dot in the on-screen display's text and box.
    #[test]
    fn each_color_key_sets_its_part_of_what_a_head_draws() {
        let unset = overlay_colors(&[]);
        let parts: [(&crate::config::keys::Key, &[usize]); 6] = [
            (&keys::NOTICE_FOREGROUND, &[0]),
            (&keys::NOTICE_BACKGROUND, &[1]),
            (&keys::NOTICE_BORDER, &[2]),
            (&keys::OSD_FOREGROUND, &[3, 6]),
            (&keys::OSD_BACKGROUND, &[4, 7]),
            (&keys::OSD_BORDER, &[5]),
        ];
        for (key, at) in parts {
            let mut want = unset;
            for (i, part) in want.iter_mut().enumerate() {
                if at.contains(&i) {
                    *part = [1, 2, 3];
                }
            }
            let arg = format!("--{}=1,2,3", key.name);
            assert_eq!(overlay_colors(&[&arg]), want, "{}", key.name);
        }
    }

    #[test]
    fn a_display_left_dark_is_logged_and_one_no_rule_claims_with_the_rule_to_paste() {
        let rules = vtium_settings::parse(
            "version = 1\n[head desk]\n[rules]\ndisplay connector:pci-0000:03:00.0/DP-1 -> off\ndisplay connector:pci-0000:03:00.0/DP-2 -> desk\n",
        )
        .map(|p| p.config)
        .unwrap_or_default();
        let display = |connector: &str| vtium_settings::Identity {
            connector: Some(connector.to_owned()),
            card: Some("pci-0000:03:00.0".to_owned()),
            ..vtium_settings::Identity::display()
        };
        assert_eq!(
            place_display(&rules, &vt::VtHeads::new(&rules, None), &display("DP-2")),
            Ok(0)
        );
        assert_eq!(
            place_display(&rules, &vt::VtHeads::new(&rules, None), &display("DP-1")),
            Err(
                "display DP-1 stays off: the rule on line 4 of vtium.conf sends it to off"
                    .to_owned()
            )
        );
        assert_eq!(
            place_display(&rules, &vt::VtHeads::new(&rules, None), &display("HDMI-A-1")),
            Err("display HDMI-A-1 stays off: no rule in vtium.conf matches it; add the rule `display connector:pci-0000:03:00.0/HDMI-A-1 -> desk` to give it a head".to_owned())
        );
        let bare = vtium_settings::Identity {
            connector: Some("fb\u{1b}".to_owned()),
            ..vtium_settings::Identity::display()
        };
        // the reason's last part depends on whether this host runs a udev
        // daemon; vtium-devices tests each reason
        let line = place_display(&rules, &vt::VtHeads::new(&rules, None), &bare);
        assert!(
            line.as_ref().is_err_and(|l| l.starts_with("display fb\\u{1b} stays off: no rule in vtium.conf matches it. vtium cannot write a rule that names this display, because its monitor reports no EDID, and ")),
            "{line:?}"
        );
    }

    // ADR-1401 D3 step 4 and ADR-1403 D7 path test 6: on VT 4, a display
    // whose only head runs on VT 3 joins no head, and its log line names
    // the rule and the head it stays with
    #[test]
    fn a_display_tied_to_a_head_on_another_vt_stays_dark_with_its_rule() {
        let rules = vtium_settings::parse(
            "version = 1\n[head desk]\nvt = 3\n[head here]\nvt = 4\n[rules]\ndisplay connector:pci-0000:03:00.0/DP-1 -> desk\n",
        )
        .map(|p| p.config)
        .unwrap_or_default();
        let display = vtium_settings::Identity {
            connector: Some("DP-1".to_owned()),
            card: Some("pci-0000:03:00.0".to_owned()),
            ..vtium_settings::Identity::display()
        };
        let on = |n| vt::VtHeads::new(&rules, Some(n));
        assert_eq!(place_display(&rules, &on(3), &display), Ok(0), "desk");
        assert_eq!(
            place_display(&rules, &on(4), &display),
            Err("display DP-1 stays dark on VT 4: the rule on line 7 of vtium.conf gives it to head desk, which runs on other VTs".to_owned())
        );
    }

    // #189: a display no rule claims, under a vtium.conf that declares no
    // head or whose every head an error dropped, is told to declare a head
    // first, and its rule names no head the file lacks
    #[test]
    fn a_display_no_rule_claims_with_no_head_declared_is_told_to_declare_one() {
        let path = std::path::Path::new("/etc/vtium/vtium.conf");
        let off = include_str!("../../../docs/heads/off.conf");
        let broken = "version = 1\npolicy = closed\n[head desk]\nconsoles = 0\n[rules]\ndisplay connector:pci-0000:03:00.0/DP-2 -> desk\n";
        let display = vtium_settings::Identity {
            connector: Some("HDMI-A-1".to_owned()),
            card: Some("pci-0000:03:00.0".to_owned()),
            ..vtium_settings::Identity::display()
        };
        for text in [off, broken] {
            let start = Start::trusted(path, text.as_bytes());
            assert!(start.rules.heads.is_empty(), "{text}");
            assert_eq!(
                place_display(&start.rules, &vt::VtHeads::new(&start.rules, None), &display),
                Err("display HDMI-A-1 stays off: no rule in vtium.conf matches it, and vtium.conf declares no head to give it. Declare a head first with a `[head NAME]` section, then add the rule `display connector:pci-0000:03:00.0/HDMI-A-1 -> NAME`.".to_owned()),
                "{text}"
            );
        }
    }

    // ADR-1001, "Memory": left to its default, a console's scrollback
    // budget follows its grid, what the 16 MiB minspec peak leaves after
    // its two screens, so the 170 by 48 minspec grid gets less than a
    // 640x480 display's 80 by 30; under the console's share, and an
    // explicit `sb-memory` keeps its value through every resize.
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn a_consoles_scrollback_budget_follows_its_grid_unless_set() {
        let budget = |args: &[&str], share: usize, grid: (usize, usize)| {
            let args: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
            let loaded = crate::config::load(&args, &mut |_: &std::path::Path| Ok(None));
            assert_eq!(loaded.reports, [], "{args:?}");
            let mut term = terminal(
                &loaded.config,
                (1000, 1000),
                share,
                std::rc::Rc::new(Instant::now),
            );
            term.terminal.resize(grid.0, grid.1);
            term.terminal.screen().scrollback_memory()
        };
        let share = 128 << 20;
        let minspec = budget(&[], share, (170, 48));
        let small = budget(&[], share, (80, 30));
        assert_eq!(minspec, vtium_term::sb_memory_default(170, 48));
        assert_eq!(small, vtium_term::sb_memory_default(80, 30));
        assert!(minspec < small);
        assert_eq!(budget(&[], 2 << 20, (80, 30)), 2 << 20);
        for grid in [(170, 48), (80, 30)] {
            assert_eq!(budget(&["--sb-memory=6M"], 6 << 20, grid), 6 << 20);
        }
    }

    // ADR-1401 D10: every console's scrollback together stays within the
    // most `sb-memory` may be on the machine, and every frit's store within
    // the machine's store limit.
    #[test]
    fn the_memory_of_every_console_and_frit_together_is_bounded() {
        const MIB: u64 = 1 << 20;
        // 512 MiB: `sb-memory` may be 128 MiB. The default at the minspec
        // grid, 5,242,880 bytes, fits 8 times; 50 consoles take 2,684,354
        // bytes each.
        assert_eq!(console_scrollback(5_242_880, 128 * MIB, 8, 1), 5_242_880);
        assert_eq!(console_scrollback(5_242_880, 128 * MIB, 50, 1), 2_684_354);
        assert_eq!(console_scrollback(64 << 20, 128 * MIB, 8, 1), 16 << 20);
        assert_eq!(console_scrollback(5_242_880, 128 * MIB, 0, 0), 5_242_880);
        // 9 heads past `consoles-max`'s 8 each keep a console: 9 shares.
        assert_eq!(console_scrollback(64 << 20, 128 * MIB, 8, 9), 14_913_080);
        assert_eq!(frit_store(16 * MIB, 1), 16 * MIB);
        assert_eq!(frit_store(16 * MIB, 16), MIB);
        assert_eq!(frit_store(16 * MIB, 0), 16 * MIB);
    }

    #[test]
    fn a_wheel_event_is_one_report_a_zoom_or_a_scroll_whatever_its_steps() {
        for steps in [1, 7, i32::MAX] {
            assert_eq!(
                wheel(steps, false, true, true),
                Wheel::Report(MouseButton::WheelUp)
            );
            assert_eq!(wheel(steps, false, false, true), Wheel::Zoom(Zoom::In));
            assert_eq!(
                wheel(steps, false, false, false),
                Wheel::Scroll { up: true }
            );
        }
        for steps in [-1, -7, i32::MIN] {
            assert_eq!(
                wheel(steps, false, true, false),
                Wheel::Report(MouseButton::WheelDown)
            );
            assert_eq!(wheel(steps, false, false, true), Wheel::Zoom(Zoom::Out));
            assert_eq!(
                wheel(steps, false, false, false),
                Wheel::Scroll { up: false }
            );
        }
    }

    // vtium/vtium#203: natural scrolling turns the report and the scroll
    // around, and leaves the zoom as the wheel turns
    #[test]
    fn natural_scrolling_turns_the_report_and_the_scroll_but_not_the_zoom() {
        assert_eq!(
            wheel(1, true, true, false),
            Wheel::Report(MouseButton::WheelDown)
        );
        assert_eq!(
            wheel(-1, true, true, false),
            Wheel::Report(MouseButton::WheelUp)
        );
        assert_eq!(wheel(1, true, false, false), Wheel::Scroll { up: false });
        assert_eq!(wheel(-1, true, false, false), Wheel::Scroll { up: true });
        assert_eq!(wheel(1, true, false, true), Wheel::Zoom(Zoom::In));
        assert_eq!(wheel(-1, true, false, true), Wheel::Zoom(Zoom::Out));
    }

    // Each wheel event that scrolls moves the view through the scrollback
    // by three whole lines, whatever count of notches the event carries:
    // one notch, 120 (the units a high-resolution wheel counts for one
    // notch), several events before a frame, and the way back, which stops
    // at the newest output.
    //
    // References:
    // - ADR-1310 D1: the wheel moves the view through the scrollback.
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn a_wheel_event_moves_the_view_three_whole_lines_whatever_its_notches() {
        let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
        let clock: Clock = std::rc::Rc::new(Instant::now);
        let mut head = Head::new(
            "h",
            &config,
            Vec::new(),
            terminal(&config, (1000, 1000), 1 << 20, clock),
        );
        for n in 0..100 {
            head.console
                .term
                .terminal
                .input(format!("\r\nline {n}").as_bytes());
        }
        let mut back = Vec::new();
        for steps in [1, 120, 1, 1, 1, -1, -7, -1, -1, -1, -1] {
            let zoom =
                head.pointer_event(PointerEvent::Wheel(steps), Mods::empty(), false, &mut None);
            assert_eq!(zoom, None);
            back.push(head.console.term.terminal.screen().scrolled_back());
        }
        assert_eq!(back, [3, 6, 9, 12, 15, 12, 9, 6, 3, 0, 0]);
    }

    // A steady cursor (DECSCUSR 2, 4 and 6, or a blinking style that mode
    // 12 resets) is drawn in the blink timer's off phase, and a blinking
    // one is not.
    // covers: DEC-12
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn a_steady_cursor_is_drawn_in_the_blink_timers_off_phase() {
        use crate::blink::Timer;
        let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
        let clock: Clock = std::rc::Rc::new(Instant::now);
        let term = terminal(&config, (0, 0), 0, std::rc::Rc::clone(&clock));
        let mut head = Head::new("h", &config, Vec::new(), term);
        head.console.term.blink = Blink::new(true);
        assert!(head.console.term.blink.fired(Timer::Cursor, true));
        assert!(!head.console.term.blink.cursor_shown(), "the off phase");
        let cases: [(&[u8], bool); 11] = [
            (b"\x1b[0 q", false),
            (b"\x1b[1 q", false),
            (b"\x1b[2 q", true),
            (b"\x1b[3 q", false),
            (b"\x1b[4 q", true),
            (b"\x1b[5 q", false),
            (b"\x1b[6 q", true),
            (b"\x1b[3 q\x1b[?12l", true),
            (b"\x1b[4 q\x1b[?12h", false),
            (b"\x1b[5 q\x1b[?12l", true),
            (b"\x1b[0 q\x1b[?12l", true),
        ];
        for (bytes, on) in cases {
            head.console.term.terminal.input(bytes);
            assert_eq!(
                head.draw_state().cursor_on,
                on,
                "{}",
                String::from_utf8_lossy(bytes).escape_debug()
            );
        }
        // the on phase draws every style
        assert!(head.console.term.blink.fired(Timer::Cursor, true));
        head.console.term.terminal.input(b"\x1b[1 q");
        assert!(head.draw_state().cursor_on);
    }

    // The `blink` key sets the cursor a session starts with: a block that
    // blinks while the key is on and stays steady while it is off. DECRQM
    // reports mode 12 as the console shows it, and DECRQSS reports the
    // starting cursor as the DECSCUSR style it is.
    // covers: DEC-12
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn the_blink_key_sets_the_starting_cursor() {
        for (args, blinks, decrqm, decrqss) in [
            (
                &[][..],
                true,
                &b"\x1b[?12;1$y"[..],
                &b"\x1bP1$r1 q\x1b\\"[..],
            ),
            (
                &["--no-blink"][..],
                false,
                b"\x1b[?12;2$y",
                b"\x1bP1$r2 q\x1b\\",
            ),
        ] {
            let args: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
            let config = crate::config::load(&args, &mut |_: &std::path::Path| Ok(None)).config;
            let clock: Clock = std::rc::Rc::new(Instant::now);
            let mut term = terminal(&config, (0, 0), 0, clock);
            let t = &mut term.terminal;
            assert_eq!(t.cursor_blinks(), blinks, "{args:?}");
            t.take_replies();
            t.input(b"\x1b[?12$p");
            assert_eq!(t.take_replies(), decrqm, "{args:?}");
            t.input(b"\x1bP$q q\x1b\\");
            assert_eq!(t.take_replies(), decrqss, "{args:?}");
        }
    }

    /// A head whose shown console prints three links, `x:a`, `x:b` and
    /// `x:a` again, and has a second console hidden.
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn linked_head() -> Head {
        let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
        let clock: Clock = std::rc::Rc::new(Instant::now);
        let term = || terminal(&config, (0, 0), 0, std::rc::Rc::clone(&clock));
        let mut head = Head::new("h", &config, Vec::new(), term());
        head.hidden.push(Console::new(2, term(), head.fresh_fit()));
        let link = |uri: &str, text: &str| format!("\x1b]8;;{uri}\x1b\\{text}\x1b]8;;\x1b\\");
        let bytes = format!(
            "{} {}\r\n{}",
            link("x:a", "one"),
            link("x:b", "two"),
            link("x:a", "one again")
        );
        head.console.term.terminal.input(bytes.as_bytes());
        head
    }

    /// The letters and shown flags of the shown console's labels.
    fn labels(head: &Head) -> Vec<(String, bool)> {
        let screen = head.console.term.terminal.screen();
        let hints = screen.link_hints();
        hints.iter().map(|h| (h.label.clone(), h.shown)).collect()
    }

    /// The keysym of `c`.
    fn sym(c: char) -> Vec<u32> {
        vec![u32::from(c)]
    }

    // ADR-1002, section 7: the key labels each link once, the overlay row
    // says how to pick one, and typing a label copies its address, which
    // the overlay row then shows.
    #[test]
    fn typing_a_label_copies_its_links_address() {
        let mut head = linked_head();
        let mut selection = Some(b"old".to_vec());
        head.console.term.terminal.screen_mut().select_word(0, 0);
        head.link_hints_key();
        assert!(head.hints.is_some());
        assert_eq!(labels(&head), [("a".into(), true), ("s".into(), true)]);
        assert_eq!(
            head.link_overlay().as_deref(),
            Some(crate::notice::LINK_HINTS)
        );
        assert!(
            head.hint_key(&sym('m'), false, &mut selection),
            "taken, ignored"
        );
        assert!(head.hints.is_some());
        assert!(head.hint_key(&sym('s'), false, &mut selection));
        assert_eq!(selection.as_deref(), Some(&b"x:b"[..]));
        assert!(head.hints.is_none());
        assert!(labels(&head).is_empty());
        assert_eq!(head.link_overlay().as_deref(), Some("Copied: x:b"));
        let screen = head.console.term.terminal.screen();
        assert_eq!(screen.selection_text(), None, "the selection is cleared");
        assert!(
            !head.hint_key(&sym('a'), false, &mut selection),
            "hints are off"
        );
        head.end_note();
        assert_eq!(head.link_overlay(), None);
    }

    // ADR-1002, section 7: with no link in the view no hints start, and the
    // overlay row says so until the next key press or pointer movement.
    #[test]
    fn a_screen_with_no_links_starts_no_hints() {
        let mut head = linked_head();
        head.console.term.terminal.input(b"\x1b[2J");
        head.link_hints_key();
        assert!(head.hints.is_none());
        assert_eq!(
            head.link_overlay().as_deref(),
            Some(crate::notice::NO_LINKS)
        );
        head.pointer_event(
            PointerEvent::Moved {
                x: 1,
                y: 1,
                held: None,
            },
            Mods::empty(),
            false,
            &mut None,
        );
        assert_eq!(head.link_overlay(), None, "a movement ends the note");
    }

    // ADR-1002, section 7: Escape ends hints with no copy, and so do the
    // hints key again, a pointer click and a switch to another VT.
    #[test]
    fn hints_end_without_a_copy() {
        let mut head = linked_head();
        let mut selection = None;
        type End<'a> = &'a dyn Fn(&mut Head, &mut Option<Vec<u8>>);
        let ends: [End<'_>; 5] = [
            &|h, sel| {
                h.hint_key(&[0xff1b], false, sel);
            },
            &|h, sel| {
                h.hint_key(&sym('a'), true, sel);
            },
            &|h, _| h.link_hints_key(),
            &|h, sel| {
                let click = PointerEvent::Button {
                    button: Button::Right,
                    pressed: true,
                    double_click: false,
                };
                h.pointer_event(click, Mods::empty(), false, sel);
            },
            &|h, _| h.set_visible(false),
        ];
        for (i, end) in ends.iter().enumerate() {
            head.link_hints_key();
            assert!(head.hints.is_some(), "end {i}: hints on");
            end(&mut head, &mut selection);
            assert!(head.hints.is_none(), "end {i}");
            assert!(labels(&head).is_empty(), "end {i}: the labels go");
            assert_eq!(head.link_overlay(), None, "end {i}: the row's line goes");
        }
        assert_eq!(selection, None, "nothing copied");
    }

    // ADR-1002, section 7: a switch to another console ends hints, and the
    // console left keeps no label.
    #[test]
    fn a_console_switch_ends_hints() {
        let mut head = linked_head();
        head.link_hints_key();
        head.show(1, true);
        assert!(head.hints.is_none());
        let left = head.hidden.first().map(|c| c.term.terminal.screen());
        assert!(left.is_some_and(|s| s.link_hints().is_empty()));
        assert!(left.is_some_and(|s| {
            s.frame(&vtium_term::Palette::default(), vtium_term::Age::NEVER)
                .overlay()
                .is_none()
        }));
    }

    // ADR-1002, section 7: a new grid, zoom or rotation ends hints.
    #[test]
    fn a_relayout_ends_hints() {
        let mut head = linked_head();
        head.link_hints_key();
        head.resize((40, 12));
        assert!(head.hints.is_none());
        assert!(labels(&head).is_empty());
        assert_eq!(head.link_overlay(), None);
    }

    // ADR-1002, section 7: a letter narrows the labels shown, and Backspace
    // takes it back.
    #[test]
    fn letters_narrow_the_labels_and_backspace_takes_one_back() {
        let mut head = linked_head();
        let mut bytes = Vec::new();
        for i in 0..30 {
            bytes.extend(format!("\x1b]8;;x:{i}\x1b\\{i}\x1b]8;;\x1b\\ ").bytes());
        }
        head.console.term.terminal.input(b"\x1b[2J\x1b[H");
        head.console.term.terminal.input(&bytes);
        head.link_hints_key();
        let mut selection = None;
        head.hint_key(&sym('s'), false, &mut selection);
        let shown: Vec<String> = labels(&head)
            .into_iter()
            .filter(|(_, s)| *s)
            .map(|(l, _)| l)
            .collect();
        assert_eq!(shown, ["sa", "ss", "sd", "sf"]);
        head.hint_key(&[0xff08], false, &mut selection);
        assert!(labels(&head).iter().all(|(_, s)| *s));
        assert_eq!(selection, None);
    }

    // ADR-1002, section 7: hints end when the shown console's session
    // ends, under oneshot as well as at a restart.
    #[test]
    fn the_sessions_end_ends_hints() {
        for oneshot in [false, true] {
            let mut head = linked_head();
            head.link_hints_key();
            let id = head.console.id;
            head.exited(id, Duration::from_secs(60), oneshot);
            assert!(head.hints.is_none(), "oneshot {oneshot}");
            assert!(labels(&head).is_empty(), "oneshot {oneshot}");
            assert_eq!(head.link_overlay(), None, "oneshot {oneshot}");
        }
    }
}
