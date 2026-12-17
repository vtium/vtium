//! The session process's messages and the compositor's: what each one
//! says, the number of each kind, how each is written into a message, and
//! how each is read back, every field checked.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": what crosses from a session process to the compositor, and back.
//! - ADR-1400 D4, "The third slice's design": one fixed-size message for each frame.

use crate::fields::{read_points, write_points};
use crate::wire::{In, Out};
use crate::words;
use crate::{
    ABOVE_MAX, Asked, Blank, CELL_MAX, COLUMNS_MAX, CURSOR_BLINK_MS_MIN, CopyWhat, Cursor,
    DisplayRequest, Extent, FONT_NAME_BYTES_MAX, Grid, HINTS_MAX, HintStep, Hover, Key,
    LOOK_NAME_BYTES_MAX, Layout, LoginPicture, MOVES_MAX, MouseTracking, NOTE_BYTES_MAX, Offer,
    PASTE_BYTES_MAX, PICTURE_BYTES_MAX, PICTURE_SIDE_MAX, PLACEMENTS_MAX, Pointer, PointerShape,
    ROWS_MAX, Recolor, Refusal, SIZE, Select, Settings, TextKind, TrialOutcome, VIEW_SCROLL_MAX,
};

/// What a session process sends the compositor. The compositor trusts no
/// field of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FromSession {
    /// The console's screen file, which comes with the message, laid out
    /// for `layout`. The session process sends one when it starts and one
    /// for each grid the compositor sets, and every later frame reads the
    /// newest.
    Screen { layout: Layout },
    /// Present a frame: the rows from `first` to before `end` changed in
    /// the screen file, and the rest of the frame is in this message.
    Frame(Frame),
    /// A picture's pixels, four bytes a pixel, in a sealed memory file
    /// that comes with the message. The session process names each
    /// picture by an id it chooses, never 0.
    Picture { id: u32, width: u32, height: u32 },
    /// The picture is no longer placed, and the compositor drops it.
    PictureGone { id: u32 },
    /// The bell.
    Bell,
    /// Text in a sealed memory file of `bytes` bytes, which comes with the
    /// message when `bytes` is not 0.
    Text { kind: TextKind, bytes: u32 },
    /// XTWINOPS 8: a program asks for a grid of `cols` by `rows`, each
    /// side kept, the display's length or a count of cells.
    Resize { cols: Extent, rows: Extent },
    /// The blank sequences.
    Blank(Blank),
    /// setBackground or setForeground.
    Display(DisplayRequest),
    /// The session process has no image helper, and a program sent a
    /// picture that only the helper decodes. The compositor answers with
    /// [`ToSession::ImageHelper`].
    ImageHelper,
}

/// One frame, in one message: the changed rows, the cursor, what of the
/// screen file's other areas to read again, and what the compositor
/// decides from the program's modes. Its bytes past the kind are:
/// `first` and `end` (two `u16`s), the cursor (12 bytes), `reverse`,
/// `palette`, `placements` (a `u16`), `hovered` (a flag and a `u16`),
/// `pointer`, `tracking`, `captures_shift`, `alternate` (a byte each),
/// `answered` (a `u64`), then `above`, `above_first`, `above_end`,
/// `above_placements` and `hints` (five `u16`s), then `bytes` and
/// `above_bytes` (two `u32`s), then `cursor_blink_ms` (a `u16`, 0 for
/// none), `smooth_scroll`, `moves` and `ended` (a byte each). That makes
/// 58 bytes past the kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    /// The first changed row.
    pub first: u16,
    /// The row after the last changed one; equal to `first` when no row
    /// changed, as when only the cursor moved.
    pub end: u16,
    pub cursor: Cursor,
    /// DECSCNM, reverse video.
    pub reverse: bool,
    /// The palette changed, so the compositor reads it again.
    pub palette: bool,
    /// How many placements the screen file's table holds, 0 to
    /// [`PLACEMENTS_MAX`].
    pub placements: u16,
    /// The number of the link under the pointer, as a row's link table
    /// names it.
    pub hovered: Option<u16>,
    /// The pointer's shape, which a program sets with OSC 22.
    pub pointer: PointerShape,
    /// Which pointer events the program asked to be reported.
    pub tracking: MouseTracking,
    /// The program asked with XTSHIFTESCAPE 1 that Shift reach its mouse
    /// reports. While it has not, the compositor may take a pointer event
    /// with Shift held for its own selection.
    pub captures_shift: bool,
    /// The alternate screen shows, where the compositor takes none of
    /// the grabs it takes only on the main screen.
    pub alternate: bool,
    /// How many of the keys the compositor sent the program's output has
    /// answered: the frame carries the echo of each, which the
    /// key-to-present time counts. The compositor checks it with
    /// [`Frame::answers`].
    pub answered: u64,
    /// How many rows of history above the screen the frame holds, 0 to
    /// [`ABOVE_MAX`], top to bottom from the first slot of the screen
    /// file's area for them.
    pub above: u16,
    /// The first of the rows above that changed since the last frame.
    pub above_first: u16,
    /// The row above after the last one that changed, from `above_first`
    /// to `above`; equal to `above_first` when none changed.
    pub above_end: u16,
    /// How many placements the screen file's table for the rows above
    /// holds, 0 to [`PLACEMENTS_MAX`].
    pub above_placements: u16,
    /// How many labels of link hints the screen file's table holds, 0 to
    /// [`HINTS_MAX`]; 0 while link hints are off.
    pub hints: u16,
    /// The bytes the records of the changed rows take, one after another
    /// from the slot of row `first`: at most the slots of the rows from
    /// `first` to `end`. 0 when no row changed.
    pub bytes: u32,
    /// The bytes the records of the changed rows above take, one after
    /// another from the slot of row `above_first` above the screen: at
    /// most the slots of the rows from `above_first` to `above_end`.
    pub above_bytes: u32,
    /// The length of each phase of the cursor's blink that the program
    /// set with the Linux console's `CSI 16 ; n ]`, in milliseconds, from
    /// [`CURSOR_BLINK_MS_MIN`] to 65535; `None` while it set none, and
    /// the cursor blinks at the `blink` key's pace.
    pub cursor_blink_ms: Option<u16>,
    /// DECSCLM is set: the console's scrolls slide. The compositor slides
    /// the frames by it, and the session's terminal starts it as the
    /// settings record's `smooth_scroll` says.
    pub smooth_scroll: bool,
    /// How many moves of rows the screen file's table of moves holds, 0
    /// to [`MOVES_MAX`]: the moves of the whole screen and of a range of
    /// its rows since the last frame, oldest first, as the terminal's
    /// scroll record keeps them. The table also names the rows that
    /// changed in place once the lines moved. The compositor moves its
    /// own copy's change ages by them, so that a display reads a scroll
    /// as a scroll.
    pub moves: u8,
    /// The frame ends a synchronized update, or the update's time limit
    /// ran out. Each display of the console draws it, and the session
    /// process takes none of its program's output until the compositor's
    /// [`ToSession::Drawn`] says that no display owes it.
    pub ended: bool,
}

/// The most bytes the records of `rows` rows take: as many slots of the
/// widest screen. The reader holds a frame to these, and the compositor
/// to the slots of its own screen file's width with [`Frame::fits`] and
/// [`crate::ScreenFile::rows_above`].
fn span_max(rows: u16) -> u64 {
    let slot = u64::try_from(crate::Row::slot_bytes(COLUMNS_MAX)).unwrap_or(u64::MAX);
    u64::from(rows).saturating_mul(slot)
}

impl Frame {
    /// Whether the frame fits `layout`, the layout of the newest screen
    /// file: its rows and its cursor inside the grid, and its rows' bytes
    /// within the slots of its rows. The reader checks only the largest
    /// grid, so the compositor checks this before it reads a row.
    pub fn fits(&self, layout: &Layout) -> bool {
        self.first <= self.end
            && self.end <= layout.rows
            && self.cursor.row < layout.rows
            && self.cursor.col < layout.cols
            && u64::from(self.bytes) <= layout.span_bytes(self.end.saturating_sub(self.first))
    }

    /// Whether the frame answers no more keys than `sent`, the keys the
    /// compositor has sent the console. The reader cannot know how many
    /// that is, so the compositor checks this before it counts a key's
    /// echo.
    pub fn answers(&self, sent: u64) -> bool {
        self.answered <= sent
    }
}

/// What the compositor sends a session process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToSession {
    /// The console's grid and character cell.
    Size(Grid),
    /// A key, after the keymap.
    Key(Key),
    /// A pointer event reported to a program that tracks the pointer, in
    /// cells and in pixels.
    Pointer(Pointer),
    /// Pasted text in a sealed memory file of `bytes` bytes, which comes
    /// with the message when `bytes` is not 0.
    Paste { bytes: u32 },
    /// The console has the keyboard's focus, or lost it.
    Focus(bool),
    /// The console is shown on a display, or no longer is.
    Shown(bool),
    /// Scroll the view by `lines`: up when negative, down when positive.
    ScrollView { lines: i32 },
    /// Copy what `what` names, and answer with
    /// [`TextKind::Copied`] under `id`, never 0.
    Copy { id: u32, what: CopyWhat },
    /// The console's pty master, which comes with the message. The broker
    /// sends it as the first message on a new session process's socket,
    /// before the compositor holds its end, and a session process takes
    /// its pty from that first message alone.
    Pty,
    /// The terminal's settings, a [`Settings`] record of `bytes` bytes in
    /// a sealed memory file that comes with the message. The compositor
    /// sends one at the session's start and again after each reload, look
    /// or trial. The first sets the whole terminal; a later one changes
    /// what a reload changes at once, and a palette that changed reaches
    /// a running program's colors as `recolor` says.
    Settings { bytes: u32, recolor: Recolor },
    /// The compositor copied the rows of the newest frame out of the
    /// screen file, so the session process may write the file again.
    /// `owed` says whether a display still owes the finished frame of a
    /// synchronized update; while one does, the session's terminal takes
    /// none of its program's output, and another `Drawn` follows once
    /// none does.
    Drawn { owed: bool },
    /// The rows above the screen that the displays ask each frame to
    /// hold, 0 to [`ROWS_MAX`]: the most that any display asks for.
    Reach { above: u16 },
    /// A step of the link hints.
    Hints(HintStep),
    /// Hold the replies to the program's queries, because the cell of the
    /// font the head switched to is still to come, and a size report must
    /// describe the new cell; or, when false, end the hold and send the
    /// held replies.
    HoldReplies(bool),
    /// The compositor carried out the request the session sent last of
    /// this kind, after the messages that carry it out, such as the
    /// grid's `Size` or the font's `FontName`. The session's terminal
    /// takes its program's output again.
    Answered(Asked),
    /// The font the head draws the console in, which OSC 50's query
    /// reports, as text in a sealed memory file of `bytes` bytes, which
    /// comes with the message when `bytes` is not 0. 0 bytes is a name
    /// that OSC 50 does not take, such as a font file's path, which is
    /// reported as no name.
    FontName { bytes: u32 },
    /// vtium-config's live trial of the font named in a sealed memory
    /// file of `bytes` bytes runs, drawn at `points`: 0 for the automatic
    /// size and `None` for a size in pixels. 0 bytes, which comes with no
    /// file and no size, says that no trial runs.
    Trial { bytes: u32, points: Option<u32> },
    /// How the last trial of a look that the console asked for went, and
    /// the look's name, in a sealed memory file of `bytes` bytes, which
    /// comes with the message when `bytes` is not 0. 0 bytes is a request
    /// that named no look vtium could read.
    Outcome { outcome: TrialOutcome, bytes: u32 },
    /// What the head's displays allow the console's pictures, at each
    /// image turn and before the login picture.
    Offer(Offer),
    /// The answer to [`FromSession::ImageHelper`]: the socket of the
    /// image helper the broker started for the console, which comes with
    /// the message when `started`. Not started, no helper can start, and
    /// the session process offers no picture that only the helper decodes.
    /// `files` says whether the helper may read a file that a picture
    /// names: the broker starts it for files once someone has logged in,
    /// and for inline bytes alone before, as vtium in one process refuses
    /// a file before login. A session process refuses a picture that
    /// reads a file on a helper started for inline bytes alone. `files`
    /// is false when no helper started.
    ImageHelper { started: bool, files: bool },
    /// The login picture, whose pixels come with the message in a sealed
    /// memory file of [`LoginPicture::bytes`] bytes.
    LoginPicture(LoginPicture),
    /// The reset key: the terminal resets as RIS resets it.
    Reset,
    /// The view jumps to the prompt above or below the one at its top.
    Prompt { up: bool },
    /// A change to vtium's selection, which the compositor's gesture made.
    Select(Select),
    /// The cell the pointer is over, and whether Ctrl is held.
    Hover(Hover),
    /// A wheel step that no program takes as a report, of `lines`: up
    /// when negative, down when positive. On the alternate screen it
    /// becomes cursor keys while the program asks for that (mode 1007),
    /// and otherwise it scrolls the view as [`ToSession::ScrollView`]
    /// does.
    Wheel { lines: i32 },
    /// vtium's note on the overlay row, as UTF-8 text in a sealed memory
    /// file of `bytes` bytes, which comes with the message when `bytes`
    /// is not 0. 0 bytes takes the note away.
    Note { bytes: u32 },
    /// The size in pixels of the display the grid fills, which XTWINOPS
    /// 15 reports. The compositor sends it before the `Size` it goes
    /// with. Each side is at least 1 pixel, and at most the largest
    /// grid's: [`COLUMNS_MAX`] or [`ROWS_MAX`] cells of [`CELL_MAX`]
    /// pixels.
    DisplaySize { width: u32, height: u32 },
}

// The kinds. The compositor's start at 0x100, so a message read the wrong
// way is refused as an unknown kind.
const SCREEN: u16 = 1;
const FRAME: u16 = 2;
const PICTURE: u16 = 3;
const PICTURE_GONE: u16 = 4;
const BELL: u16 = 5;
const TEXT: u16 = 6;
const RESIZE: u16 = 7;
const BLANK: u16 = 8;
const DISPLAY: u16 = 9;
const IMAGE_HELPER_ASK: u16 = 10;

const SIZE_KIND: u16 = 0x101;
const KEY: u16 = 0x102;
const POINTER: u16 = 0x103;
const PASTE: u16 = 0x104;
const FOCUS: u16 = 0x105;
const SHOWN: u16 = 0x106;
const SCROLL_VIEW: u16 = 0x107;
const COPY: u16 = 0x108;
const PTY: u16 = 0x109;
const SETTINGS: u16 = 0x10a;
const DRAWN: u16 = 0x10b;
const REACH: u16 = 0x10c;
const HINTS: u16 = 0x10d;
const HOLD_REPLIES: u16 = 0x10e;
const ANSWERED: u16 = 0x10f;
const FONT_NAME: u16 = 0x110;
const TRIAL: u16 = 0x111;
const OFFER: u16 = 0x112;
const IMAGE_HELPER: u16 = 0x113;
const LOGIN_PICTURE: u16 = 0x114;
const RESET: u16 = 0x115;
const PROMPT: u16 = 0x116;
const SELECT: u16 = 0x117;
const HOVER: u16 = 0x118;
const WHEEL: u16 = 0x119;
const NOTE: u16 = 0x11a;
const DISPLAY_SIZE: u16 = 0x11b;
const OUTCOME: u16 = 0x11c;

impl FromSession {
    /// Whether the message carries a descriptor.
    pub fn carries_descriptor(&self) -> bool {
        match self {
            FromSession::Screen { .. } | FromSession::Picture { .. } => true,
            FromSession::Text { bytes, .. } => *bytes != 0,
            _ => false,
        }
    }

    /// The message's bytes.
    pub fn encode(&self) -> [u8; SIZE] {
        let mut o;
        match self {
            FromSession::Screen { layout } => {
                o = Out::message(SCREEN);
                o.u16(layout.cols);
                o.u16(layout.rows);
            }
            FromSession::Frame(f) => {
                o = Out::message(FRAME);
                o.u16(f.first);
                o.u16(f.end);
                f.cursor.write(&mut o);
                o.bool(f.reverse);
                o.bool(f.palette);
                o.u16(f.placements);
                o.bool(f.hovered.is_some());
                o.u16(f.hovered.unwrap_or(0));
                f.pointer.write(&mut o);
                f.tracking.write(&mut o);
                o.bool(f.captures_shift);
                o.bool(f.alternate);
                o.u64(f.answered);
                o.u16(f.above);
                o.u16(f.above_first);
                o.u16(f.above_end);
                o.u16(f.above_placements);
                o.u16(f.hints);
                o.u32(f.bytes);
                o.u32(f.above_bytes);
                o.u16(f.cursor_blink_ms.unwrap_or(0));
                o.bool(f.smooth_scroll);
                o.u8(f.moves);
                o.bool(f.ended);
            }
            FromSession::Picture { id, width, height } => {
                o = Out::message(PICTURE);
                o.u32(*id);
                o.u32(*width);
                o.u32(*height);
            }
            FromSession::PictureGone { id } => {
                o = Out::message(PICTURE_GONE);
                o.u32(*id);
            }
            FromSession::Bell => o = Out::message(BELL),
            FromSession::Text { kind, bytes } => {
                o = Out::message(TEXT);
                kind.write(&mut o);
                o.u32(*bytes);
            }
            FromSession::Resize { cols, rows } => {
                o = Out::message(RESIZE);
                cols.write(&mut o);
                rows.write(&mut o);
            }
            FromSession::Blank(b) => {
                o = Out::message(BLANK);
                b.write(&mut o);
            }
            FromSession::Display(d) => {
                o = Out::message(DISPLAY);
                d.write(&mut o);
            }
            FromSession::ImageHelper => o = Out::message(IMAGE_HELPER_ASK),
        }
        o.finish()
    }

    /// The message in `bytes`, once every field is checked. The caller
    /// checks the descriptors against [`FromSession::carries_descriptor`],
    /// and a frame against the newest layout with [`Frame::fits`].
    pub fn decode(bytes: &[u8]) -> Result<FromSession, Refusal> {
        let (mut r, kind) = In::message(bytes)?;
        let message = match kind {
            SCREEN => FromSession::Screen {
                layout: Layout::read(&mut r)?,
            },
            FRAME => {
                let first = r.u16_in(0, ROWS_MAX, words::FIRST_ROW)?;
                let end = r.u16_in(first, ROWS_MAX, words::END_ROW)?;
                let cursor = Cursor::read(&mut r)?;
                let reverse = r.bool(words::REVERSE_VIDEO)?;
                let palette = r.bool(words::PALETTE_CHANGED)?;
                let placements = r.u16_in(0, PLACEMENTS_MAX, "placements")?;
                let hovering = r.bool(words::HOVERED_LINK)?;
                let link = r.u16(words::HOVERED_LINK)?;
                let hovered = match hovering {
                    true => Some(link),
                    false if link == 0 => None,
                    false => return Err(Refusal::Field(words::HOVERED_LINK)),
                };
                let pointer = PointerShape::read(&mut r)?;
                let tracking = MouseTracking::read(&mut r)?;
                let captures_shift = r.bool(words::CAPTURES_SHIFT)?;
                let alternate = r.bool(words::ALTERNATE_SCREEN)?;
                let answered = r.u64(words::ANSWERED_KEYS)?;
                let above = r.u16_in(0, ABOVE_MAX, words::ROWS_ABOVE)?;
                // the span lies inside the rows above, so its end bounds
                // its start
                let above_first = r.u16(words::ROWS_ABOVE_CHANGED)?;
                let above_end = r.u16_in(above_first, above, words::ROWS_ABOVE_CHANGED)?;
                let above_placements = r.u16_in(0, PLACEMENTS_MAX, words::PLACEMENTS_ABOVE)?;
                let hints = r.u16_in(0, HINTS_MAX, words::LINK_HINTS)?;
                // each span's records fit as many slots of the widest
                // screen
                let bytes = r.u32(words::ROW_BYTES)?;
                if u64::from(bytes) > span_max(end.saturating_sub(first)) {
                    return Err(Refusal::Field(words::ROW_BYTES));
                }
                let above_bytes = r.u32(words::ROWS_ABOVES_BYTES)?;
                if u64::from(above_bytes) > span_max(above_end.saturating_sub(above_first)) {
                    return Err(Refusal::Field(words::ROWS_ABOVES_BYTES));
                }
                // 0 says the program set no interval
                let cursor_blink_ms = match r.u16(words::CURSOR_BLINK_INTERVAL)? {
                    0 => None,
                    ms if ms >= CURSOR_BLINK_MS_MIN => Some(ms),
                    _ => return Err(Refusal::Field(words::CURSOR_BLINK_INTERVAL)),
                };
                let smooth_scroll = r.bool(words::SMOOTH_SCROLL)?;
                let moves = r.u8("moves")?;
                if moves > MOVES_MAX {
                    return Err(Refusal::Field("moves"));
                }
                let ended = r.bool(words::FRAME_END)?;
                FromSession::Frame(Frame {
                    first,
                    end,
                    cursor,
                    reverse,
                    palette,
                    placements,
                    hovered,
                    pointer,
                    tracking,
                    captures_shift,
                    alternate,
                    answered,
                    above,
                    above_first,
                    above_end,
                    above_placements,
                    hints,
                    bytes,
                    above_bytes,
                    cursor_blink_ms,
                    smooth_scroll,
                    moves,
                    ended,
                })
            }
            PICTURE => {
                let id = r.id("picture")?;
                let width = r.u32_in(1, PICTURE_SIDE_MAX, words::PICTURE_WIDTH)?;
                let height = r.u32_in(1, PICTURE_SIDE_MAX, words::PICTURE_HEIGHT)?;
                let bytes = u64::from(width)
                    .saturating_mul(u64::from(height))
                    .saturating_mul(4);
                if bytes > PICTURE_BYTES_MAX {
                    return Err(Refusal::Field(words::PICTURE_SIZE));
                }
                FromSession::Picture { id, width, height }
            }
            PICTURE_GONE => FromSession::PictureGone {
                id: r.id("picture")?,
            },
            BELL => FromSession::Bell,
            TEXT => {
                let kind = TextKind::read(&mut r)?;
                let bytes = r.u32_in(0, kind.bytes_max(), words::TEXT_BYTES)?;
                FromSession::Text { kind, bytes }
            }
            RESIZE => FromSession::Resize {
                cols: Extent::read(&mut r, COLUMNS_MAX, "columns")?,
                rows: Extent::read(&mut r, ROWS_MAX, "rows")?,
            },
            BLANK => FromSession::Blank(Blank::read(&mut r)?),
            DISPLAY => FromSession::Display(DisplayRequest::read(&mut r)?),
            IMAGE_HELPER_ASK => FromSession::ImageHelper,
            other => return Err(Refusal::Kind(other)),
        };
        r.end(message)
    }
}

impl ToSession {
    /// Whether the message carries a descriptor.
    pub fn carries_descriptor(&self) -> bool {
        match self {
            ToSession::Pty
            | ToSession::Settings { .. }
            | ToSession::LoginPicture(_)
            | ToSession::ImageHelper { started: true, .. } => true,
            ToSession::Paste { bytes }
            | ToSession::FontName { bytes }
            | ToSession::Trial { bytes, .. }
            | ToSession::Outcome { bytes, .. }
            | ToSession::Note { bytes } => *bytes != 0,
            _ => false,
        }
    }

    /// The message's bytes.
    pub fn encode(&self) -> [u8; SIZE] {
        let mut o;
        match self {
            ToSession::Size(grid) => {
                o = Out::message(SIZE_KIND);
                grid.write(&mut o);
            }
            ToSession::Key(key) => {
                o = Out::message(KEY);
                key.write(&mut o);
            }
            ToSession::Pointer(p) => {
                o = Out::message(POINTER);
                p.write(&mut o);
            }
            ToSession::Paste { bytes } => {
                o = Out::message(PASTE);
                o.u32(*bytes);
            }
            ToSession::Focus(on) => {
                o = Out::message(FOCUS);
                o.bool(*on);
            }
            ToSession::Shown(on) => {
                o = Out::message(SHOWN);
                o.bool(*on);
            }
            ToSession::ScrollView { lines } => {
                o = Out::message(SCROLL_VIEW);
                o.i32(*lines);
            }
            ToSession::Wheel { lines } => {
                o = Out::message(WHEEL);
                o.i32(*lines);
            }
            ToSession::Copy { id, what } => {
                o = Out::message(COPY);
                o.u32(*id);
                what.write(&mut o);
            }
            ToSession::Pty => o = Out::message(PTY),
            ToSession::Settings { bytes, recolor } => {
                o = Out::message(SETTINGS);
                o.u32(*bytes);
                recolor.write(&mut o);
            }
            ToSession::Drawn { owed } => {
                o = Out::message(DRAWN);
                o.bool(*owed);
            }
            ToSession::Reach { above } => {
                o = Out::message(REACH);
                o.u16(*above);
            }
            ToSession::Hints(step) => {
                o = Out::message(HINTS);
                step.write(&mut o);
            }
            ToSession::HoldReplies(hold) => {
                o = Out::message(HOLD_REPLIES);
                o.bool(*hold);
            }
            ToSession::Answered(asked) => {
                o = Out::message(ANSWERED);
                asked.write(&mut o);
            }
            ToSession::FontName { bytes } => {
                o = Out::message(FONT_NAME);
                o.u32(*bytes);
            }
            ToSession::Trial { bytes, points } => {
                o = Out::message(TRIAL);
                o.u32(*bytes);
                write_points(*points, &mut o);
            }
            ToSession::Outcome { outcome, bytes } => {
                o = Out::message(OUTCOME);
                outcome.write(&mut o);
                o.u32(*bytes);
            }
            ToSession::Offer(offer) => {
                o = Out::message(OFFER);
                offer.write(&mut o);
            }
            ToSession::ImageHelper { started, files } => {
                o = Out::message(IMAGE_HELPER);
                o.bool(*started);
                o.bool(*files);
            }
            ToSession::LoginPicture(picture) => {
                o = Out::message(LOGIN_PICTURE);
                picture.write(&mut o);
            }
            ToSession::Reset => o = Out::message(RESET),
            ToSession::Prompt { up } => {
                o = Out::message(PROMPT);
                o.bool(*up);
            }
            ToSession::Select(select) => {
                o = Out::message(SELECT);
                select.write(&mut o);
            }
            ToSession::Hover(hover) => {
                o = Out::message(HOVER);
                hover.write(&mut o);
            }
            ToSession::Note { bytes } => {
                o = Out::message(NOTE);
                o.u32(*bytes);
            }
            ToSession::DisplaySize { width, height } => {
                o = Out::message(DISPLAY_SIZE);
                o.u32(*width);
                o.u32(*height);
            }
        }
        o.finish()
    }

    /// The message in `bytes`, once every field is checked. The caller
    /// checks the descriptors against [`ToSession::carries_descriptor`],
    /// and a pointer event against its grid with [`Pointer::within`].
    pub fn decode(bytes: &[u8]) -> Result<ToSession, Refusal> {
        let (mut r, kind) = In::message(bytes)?;
        let message = match kind {
            SIZE_KIND => ToSession::Size(Grid::read(&mut r)?),
            KEY => ToSession::Key(Key::read(&mut r)?),
            POINTER => ToSession::Pointer(Pointer::read(&mut r)?),
            PASTE => ToSession::Paste {
                bytes: r.u32_in(0, PASTE_BYTES_MAX, words::PASTE_BYTES)?,
            },
            FOCUS => ToSession::Focus(r.bool("focus")?),
            SHOWN => ToSession::Shown(r.bool("shown")?),
            SCROLL_VIEW => ToSession::ScrollView {
                lines: read_lines(&mut r, words::VIEW_SCROLL)?,
            },
            COPY => ToSession::Copy {
                id: r.id(words::COPY_ID)?,
                what: CopyWhat::read(&mut r)?,
            },
            PTY => ToSession::Pty,
            SETTINGS => ToSession::Settings {
                bytes: r.u32_in(
                    u32::try_from(Settings::FIXED_BYTES).unwrap_or(u32::MAX),
                    u32::try_from(Settings::BYTES_MAX).unwrap_or(u32::MAX),
                    words::SETTINGS_BYTES,
                )?,
                recolor: Recolor::read(&mut r)?,
            },
            DRAWN => ToSession::Drawn {
                owed: r.bool("owed")?,
            },
            REACH => ToSession::Reach {
                above: r.u16_in(0, ROWS_MAX, words::ROWS_ABOVE)?,
            },
            HINTS => ToSession::Hints(HintStep::read(&mut r)?),
            HOLD_REPLIES => ToSession::HoldReplies(r.bool(words::HOLD_REPLIES)?),
            ANSWERED => ToSession::Answered(Asked::read(&mut r)?),
            FONT_NAME => ToSession::FontName {
                bytes: r.u32_in(0, FONT_NAME_BYTES_MAX, words::FONT_NAME_BYTES)?,
            },
            TRIAL => {
                let bytes = r.u32_in(0, FONT_NAME_BYTES_MAX, words::FONT_NAME_BYTES)?;
                let points = read_points(&mut r, words::TRIAL_SIZE)?;
                if bytes == 0 && points.is_some() {
                    return Err(Refusal::Field(words::TRIAL_SIZE));
                }
                ToSession::Trial { bytes, points }
            }
            OUTCOME => ToSession::Outcome {
                outcome: TrialOutcome::read(&mut r)?,
                bytes: r.u32_in(0, LOOK_NAME_BYTES_MAX, words::LOOK_NAME_BYTES)?,
            },
            OFFER => ToSession::Offer(Offer::read(&mut r)?),
            IMAGE_HELPER => {
                let started = r.bool(words::IMAGE_HELPER_STARTED)?;
                let files = r.bool(words::IMAGE_HELPER_FILES)?;
                if files && !started {
                    return Err(Refusal::Field(words::IMAGE_HELPER_FILES));
                }
                ToSession::ImageHelper { started, files }
            }
            LOGIN_PICTURE => ToSession::LoginPicture(LoginPicture::read(&mut r)?),
            RESET => ToSession::Reset,
            PROMPT => ToSession::Prompt {
                up: r.bool(words::PROMPT_UP)?,
            },
            SELECT => ToSession::Select(Select::read(&mut r)?),
            HOVER => ToSession::Hover(Hover::read(&mut r)?),
            WHEEL => ToSession::Wheel {
                lines: read_lines(&mut r, words::WHEEL_LINES)?,
            },
            NOTE => ToSession::Note {
                bytes: r.u32_in(0, NOTE_BYTES_MAX, words::NOTE_BYTES)?,
            },
            DISPLAY_SIZE => {
                let wide = u32::from(COLUMNS_MAX).saturating_mul(CELL_MAX);
                let tall = u32::from(ROWS_MAX).saturating_mul(CELL_MAX);
                ToSession::DisplaySize {
                    width: r.u32_in(1, wide, words::DISPLAY_WIDTH)?,
                    height: r.u32_in(1, tall, words::DISPLAY_HEIGHT)?,
                }
            }
            other => return Err(Refusal::Kind(other)),
        };
        r.end(message)
    }
}

/// A count of lines to scroll, up when negative: at most
/// [`VIEW_SCROLL_MAX`] either way.
fn read_lines(r: &mut In<'_>, field: &'static str) -> Result<i32, Refusal> {
    let lines = r.i32(field)?;
    if lines.unsigned_abs() > VIEW_SCROLL_MAX {
        return Err(Refusal::Field(field));
    }
    Ok(lines)
}
