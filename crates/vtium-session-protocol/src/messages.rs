//! The session process's messages and the compositor's: what each one
//! says, the number of each kind, how each is written into a message, and
//! how each is read back, every field checked.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": what crosses from a session process to the compositor, and back.
//! - ADR-1400 D4, "The third slice's design": one fixed-size message for each frame.

use crate::wire::{In, Out};
use crate::{
    Blank, COLUMNS_MAX, CopyWhat, Cursor, Grid, Key, Layout, PASTE_BYTES_MAX, PICTURE_BYTES_MAX,
    PICTURE_SIDE_MAX, PLACEMENTS_MAX, Pointer, ROWS_MAX, Refusal, SIZE, TextKind, VIEW_SCROLL_MAX,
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
    /// XTWINOPS 8: a program asks for a grid of `cols` by `rows`, where 0
    /// keeps the grid's current size on that side.
    Resize { cols: u16, rows: u16 },
    /// The blank sequences.
    Blank(Blank),
}

/// One frame, in one message: the changed rows, the cursor, and what of
/// the screen file's other areas to read again.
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
}

impl Frame {
    /// Whether the frame fits `layout`, the layout of the newest screen
    /// file: its rows and its cursor inside the grid. The reader checks
    /// only the largest grid, so the compositor checks this before it
    /// reads a row.
    pub fn fits(&self, layout: &Layout) -> bool {
        self.first <= self.end
            && self.end <= layout.rows
            && self.cursor.row < layout.rows
            && self.cursor.col < layout.cols
    }
}

/// What the compositor sends a session process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToSession {
    /// The console's grid and character cell.
    Size(Grid),
    /// A key, after the keymap.
    Key(Key),
    /// A pointer event, in cells and in pixels.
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

const SIZE_KIND: u16 = 0x101;
const KEY: u16 = 0x102;
const POINTER: u16 = 0x103;
const PASTE: u16 = 0x104;
const FOCUS: u16 = 0x105;
const SHOWN: u16 = 0x106;
const SCROLL_VIEW: u16 = 0x107;
const COPY: u16 = 0x108;
const PTY: u16 = 0x109;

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
                o.u16(*cols);
                o.u16(*rows);
            }
            FromSession::Blank(b) => {
                o = Out::message(BLANK);
                b.write(&mut o);
            }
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
                let first = r.u16_in(0, ROWS_MAX, "first row")?;
                let end = r.u16_in(first, ROWS_MAX, "end row")?;
                let cursor = Cursor::read(&mut r)?;
                let reverse = r.bool("reverse video")?;
                let palette = r.bool("palette changed")?;
                let placements = r.u16_in(0, PLACEMENTS_MAX, "placements")?;
                let hovering = r.bool("hovered link")?;
                let link = r.u16("hovered link")?;
                let hovered = match hovering {
                    true => Some(link),
                    false if link == 0 => None,
                    false => return Err(Refusal::Field("hovered link")),
                };
                FromSession::Frame(Frame {
                    first,
                    end,
                    cursor,
                    reverse,
                    palette,
                    placements,
                    hovered,
                })
            }
            PICTURE => {
                let id = r.id("picture")?;
                let width = r.u32_in(1, PICTURE_SIDE_MAX, "picture width")?;
                let height = r.u32_in(1, PICTURE_SIDE_MAX, "picture height")?;
                let bytes = u64::from(width)
                    .saturating_mul(u64::from(height))
                    .saturating_mul(4);
                if bytes > PICTURE_BYTES_MAX {
                    return Err(Refusal::Field("picture size"));
                }
                FromSession::Picture { id, width, height }
            }
            PICTURE_GONE => FromSession::PictureGone {
                id: r.id("picture")?,
            },
            BELL => FromSession::Bell,
            TEXT => {
                let kind = TextKind::read(&mut r)?;
                let bytes = r.u32_in(0, kind.bytes_max(), "text bytes")?;
                FromSession::Text { kind, bytes }
            }
            RESIZE => FromSession::Resize {
                cols: r.u16_in(0, COLUMNS_MAX, "columns")?,
                rows: r.u16_in(0, ROWS_MAX, "rows")?,
            },
            BLANK => FromSession::Blank(Blank::read(&mut r)?),
            other => return Err(Refusal::Kind(other)),
        };
        r.end(message)
    }
}

impl ToSession {
    /// Whether the message carries a descriptor.
    pub fn carries_descriptor(&self) -> bool {
        matches!(self, ToSession::Paste { bytes } if *bytes != 0) || *self == ToSession::Pty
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
            ToSession::Copy { id, what } => {
                o = Out::message(COPY);
                o.u32(*id);
                what.write(&mut o);
            }
            ToSession::Pty => o = Out::message(PTY),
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
                bytes: r.u32_in(0, PASTE_BYTES_MAX, "paste bytes")?,
            },
            FOCUS => ToSession::Focus(r.bool("focus")?),
            SHOWN => ToSession::Shown(r.bool("shown")?),
            SCROLL_VIEW => {
                let lines = r.i32("view scroll")?;
                if lines.unsigned_abs() > VIEW_SCROLL_MAX {
                    return Err(Refusal::Field("view scroll"));
                }
                ToSession::ScrollView { lines }
            }
            COPY => ToSession::Copy {
                id: r.id("copy id")?,
                what: CopyWhat::read(&mut r)?,
            },
            PTY => ToSession::Pty,
            other => return Err(Refusal::Kind(other)),
        };
        r.end(message)
    }
}
