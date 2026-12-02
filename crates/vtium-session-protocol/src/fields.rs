//! The field types that the messages and rows carry: colors and styles,
//! the cursor, a console's grid, a key, a pointer event, a blank request,
//! and what a memory file of text holds. Each type writes and reads its
//! own bytes, and the reader checks the range of every field.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": what crosses each way.

use crate::wire::{In, Out};
use crate::{
    BLANK_MINUTES_MAX, BUTTON_MAX, CELL_MAX, CLIPBOARD_BYTES_MAX, COLUMNS_MAX, COPY_BYTES_MAX,
    FONT_NAME_BYTES_MAX, ROWS_MAX, Refusal,
};

/// A direct color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// A cell's foreground, background or underline color, in four bytes:
/// a tag in the last byte, 0 for the default, 1 for an entry of the
/// palette in the first byte, and 2 for a direct color in the first
/// three. Every byte the tag does not use is zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Color {
    #[default]
    Default,
    Indexed(u8),
    Rgb(Rgb),
}

impl Color {
    pub(crate) fn write(self, o: &mut Out) {
        o.put(&match self {
            Color::Default => [0, 0, 0, 0],
            Color::Indexed(i) => [i, 0, 0, 1],
            Color::Rgb(Rgb { r, g, b }) => [r, g, b, 2],
        });
    }

    pub(crate) fn read(r: &mut In<'_>, field: &'static str) -> Result<Color, Refusal> {
        match r.u32(field)?.to_le_bytes() {
            [0, 0, 0, 0] => Ok(Color::Default),
            [i, 0, 0, 1] => Ok(Color::Indexed(i)),
            [r, g, b, 2] => Ok(Color::Rgb(Rgb { r, g, b })),
            _ => Err(Refusal::Field(field)),
        }
    }
}

/// A cell's style, in 16 bytes: the three colors, then the attributes in
/// two bytes as vtium-term keeps them, then two zero bytes. The
/// attributes hold ten flags in bits 0 to 9, the underline style in bits
/// 10 to 12, 0 to 5, and the script in bits 13 and 14, 0 to 2. Bit 15 is
/// zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub fg: Color,
    pub bg: Color,
    pub underline: Color,
    pub attrs: u16,
}

impl Style {
    /// The bytes one style takes in a row.
    pub(crate) const BYTES: usize = 16;

    const UNDERLINE_MAX: u16 = 5;
    const SCRIPT_MAX: u16 = 2;

    pub(crate) fn write(&self, o: &mut Out) {
        self.fg.write(o);
        self.bg.write(o);
        self.underline.write(o);
        o.u16(self.attrs);
        o.u16(0);
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<Style, Refusal> {
        let style = Style {
            fg: Color::read(r, "foreground")?,
            bg: Color::read(r, "background")?,
            underline: Color::read(r, "underline color")?,
            attrs: r.u16("attributes")?,
        };
        let underline = (style.attrs >> 10) & 0b111;
        let script = (style.attrs >> 13) & 0b11;
        if style.attrs & (1 << 15) != 0
            || underline > Self::UNDERLINE_MAX
            || script > Self::SCRIPT_MAX
        {
            return Err(Refusal::Field("attributes"));
        }
        if r.u16("style")? != 0 {
            return Err(Refusal::Padding);
        }
        Ok(style)
    }
}

/// The cursor's shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorShape {
    #[default]
    Block,
    Underline,
    Bar,
}

/// The cursor as a frame shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    /// The row, below the screen's rows.
    pub row: u16,
    /// The column, below the screen's columns.
    pub col: u16,
    /// DECTCEM.
    pub visible: bool,
    pub shape: CursorShape,
    pub blink: bool,
    /// OSC 12's color, or `None` to draw the cell under it inverted.
    pub color: Option<Rgb>,
    /// The character under the cursor resolves right to left.
    pub rtl: bool,
}

impl Cursor {
    pub(crate) fn write(&self, o: &mut Out) {
        o.u16(self.row);
        o.u16(self.col);
        o.bool(self.visible);
        o.u8(match self.shape {
            CursorShape::Block => 1,
            CursorShape::Underline => 2,
            CursorShape::Bar => 3,
        });
        o.bool(self.blink);
        o.bool(self.color.is_some());
        o.rgb(self.color.unwrap_or_default());
        o.bool(self.rtl);
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<Cursor, Refusal> {
        let row = r.u16_in(0, ROWS_MAX - 1, "cursor row")?;
        let col = r.u16_in(0, COLUMNS_MAX - 1, "cursor column")?;
        let visible = r.bool("cursor visible")?;
        let shape = match r.u8("cursor shape")? {
            1 => CursorShape::Block,
            2 => CursorShape::Underline,
            3 => CursorShape::Bar,
            _ => return Err(Refusal::Field("cursor shape")),
        };
        let blink = r.bool("cursor blink")?;
        let colored = r.bool("cursor color")?;
        let rgb = r.rgb("cursor color")?;
        let color = match colored {
            true => Some(rgb),
            false if rgb == Rgb::default() => None,
            false => return Err(Refusal::Field("cursor color")),
        };
        Ok(Cursor {
            row,
            col,
            visible,
            shape,
            blink,
            color,
            rtl: r.bool("cursor direction")?,
        })
    }
}

/// A console's grid and character cell, which the compositor sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    /// 1 to [`COLUMNS_MAX`].
    pub cols: u16,
    /// 1 to [`ROWS_MAX`].
    pub rows: u16,
    /// 1 to [`CELL_MAX`] pixels.
    pub cell_width: u32,
    /// 1 to [`CELL_MAX`] pixels.
    pub cell_height: u32,
}

impl Grid {
    pub(crate) fn write(&self, o: &mut Out) {
        o.u16(self.cols);
        o.u16(self.rows);
        o.u32(self.cell_width);
        o.u32(self.cell_height);
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<Grid, Refusal> {
        Ok(Grid {
            cols: r.u16_in(1, COLUMNS_MAX, "columns")?,
            rows: r.u16_in(1, ROWS_MAX, "rows")?,
            cell_width: r.u32_in(1, CELL_MAX, "cell width")?,
            cell_height: r.u32_in(1, CELL_MAX, "cell height")?,
        })
    }
}

/// Whether a key was pressed, repeated or released.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyEvent {
    Press,
    Repeat,
    Release,
}

/// A key after the compositor's keymap, as vtium-term's key encoder
/// takes it. Each keysym is any 32-bit value, 0 where the compositor
/// knows none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub event: KeyEvent,
    /// The keysym the key makes with the modifiers held.
    pub keysym: u32,
    /// The keysym the key makes with no modifier.
    pub unshifted: u32,
    /// The keysym the key makes at its Shift level.
    pub shifted: u32,
    /// The character the key types on the US PC-101 layout.
    pub base: Option<char>,
    /// The keysym an ASCII layout gives the same key.
    pub ascii: u32,
    /// The character the key makes, after compose.
    pub text: Option<char>,
    /// The modifiers held, as vtium-term's eight bits.
    pub mods: u8,
}

impl Key {
    pub(crate) fn write(&self, o: &mut Out) {
        o.u8(match self.event {
            KeyEvent::Press => 1,
            KeyEvent::Repeat => 2,
            KeyEvent::Release => 3,
        });
        o.u32(self.keysym);
        o.u32(self.unshifted);
        o.u32(self.shifted);
        o.u32(self.base.map_or(0, u32::from));
        o.u32(self.ascii);
        o.u32(self.text.map_or(0, u32::from));
        o.u8(self.mods);
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<Key, Refusal> {
        Ok(Key {
            event: match r.u8("key event")? {
                1 => KeyEvent::Press,
                2 => KeyEvent::Repeat,
                3 => KeyEvent::Release,
                _ => return Err(Refusal::Field("key event")),
            },
            keysym: r.u32("keysym")?,
            unshifted: r.u32("unshifted keysym")?,
            shifted: r.u32("shifted keysym")?,
            base: r.char("base key")?,
            ascii: r.u32("ascii keysym")?,
            text: r.char("key text")?,
            mods: r.u8("modifiers")?,
        })
    }
}

/// What a pointer event does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerAction {
    Press,
    Release,
    Motion,
}

/// A pointer event over a console, in cells and in pixels from the
/// grid's top left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pointer {
    pub action: PointerAction,
    /// 0 for none, 1 to [`BUTTON_MAX`].
    pub button: u8,
    /// Below the console's columns.
    pub col: u16,
    /// Below the console's rows.
    pub row: u16,
    /// Below the grid's width in pixels.
    pub x: u32,
    /// Below the grid's height in pixels.
    pub y: u32,
    pub mods: u8,
}

impl Pointer {
    pub(crate) fn write(&self, o: &mut Out) {
        o.u8(match self.action {
            PointerAction::Press => 1,
            PointerAction::Release => 2,
            PointerAction::Motion => 3,
        });
        o.u8(self.button);
        o.u16(self.col);
        o.u16(self.row);
        o.u32(self.x);
        o.u32(self.y);
        o.u8(self.mods);
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<Pointer, Refusal> {
        let wide = u32::from(COLUMNS_MAX).saturating_mul(CELL_MAX);
        let tall = u32::from(ROWS_MAX).saturating_mul(CELL_MAX);
        Ok(Pointer {
            action: match r.u8("pointer action")? {
                1 => PointerAction::Press,
                2 => PointerAction::Release,
                3 => PointerAction::Motion,
                _ => return Err(Refusal::Field("pointer action")),
            },
            button: match r.u8("button")? {
                b @ 0..=BUTTON_MAX => b,
                _ => return Err(Refusal::Field("button")),
            },
            col: r.u16_in(0, COLUMNS_MAX - 1, "pointer column")?,
            row: r.u16_in(0, ROWS_MAX - 1, "pointer row")?,
            x: r.u32_in(0, wide.saturating_sub(1), "pointer x")?,
            y: r.u32_in(0, tall.saturating_sub(1), "pointer y")?,
            mods: r.u8("modifiers")?,
        })
    }

    /// Whether the event falls inside `grid`, the grid the compositor set
    /// last. The reader checks only the largest grid, so the session
    /// process checks this against its own before it acts.
    pub fn within(&self, grid: &Grid) -> bool {
        let wide = u32::from(grid.cols).saturating_mul(grid.cell_width);
        let tall = u32::from(grid.rows).saturating_mul(grid.cell_height);
        self.col < grid.cols && self.row < grid.rows && self.x < wide && self.y < tall
    }
}

/// What a program asked of the screen blank since the session process
/// last sent it: `CSI 9 ; n ]` sets a timeout of 0 to
/// [`BLANK_MINUTES_MAX`] minutes, RIS the configured one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blank {
    /// `None`, no timeout set; `Some(None)`, the configured timeout;
    /// `Some(Some(n))`, n minutes.
    pub timeout: Option<Option<u8>>,
    /// The screen is to wake.
    pub wake: bool,
}

impl Blank {
    pub(crate) fn write(&self, o: &mut Out) {
        let (tag, minutes) = match self.timeout {
            None => (0, 0),
            Some(None) => (1, 0),
            Some(Some(n)) => (2, n),
        };
        o.u8(tag);
        o.u8(minutes);
        o.bool(self.wake);
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<Blank, Refusal> {
        let timeout = match (r.u8("blank timeout")?, r.u8("blank minutes")?) {
            (0, 0) => None,
            (1, 0) => Some(None),
            (2, n @ 0..=BLANK_MINUTES_MAX) => Some(Some(n)),
            _ => return Err(Refusal::Field("blank timeout")),
        };
        Ok(Blank {
            timeout,
            wake: r.bool("blank wake")?,
        })
    }
}

/// What a memory file of text from a session process holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextKind {
    /// The text one OSC 52 puts in the clipboard.
    Clipboard,
    /// The font one OSC 50 asks for, by name.
    Font,
    /// The answer to [`crate::ToSession::Copy`] with this id.
    Copied(u32),
}

impl TextKind {
    /// The most bytes a text of this kind holds. A copied link's address
    /// is bounded tighter, by [`crate::ADDRESS_BYTES_MAX`], which the compositor
    /// checks against what it asked for.
    pub fn bytes_max(self) -> u32 {
        match self {
            TextKind::Clipboard => CLIPBOARD_BYTES_MAX,
            TextKind::Font => FONT_NAME_BYTES_MAX,
            TextKind::Copied(_) => COPY_BYTES_MAX,
        }
    }

    pub(crate) fn write(self, o: &mut Out) {
        let (tag, id) = match self {
            TextKind::Clipboard => (1, 0),
            TextKind::Font => (2, 0),
            TextKind::Copied(id) => (3, id),
        };
        o.u8(tag);
        o.u32(id);
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<TextKind, Refusal> {
        match (r.u8("text kind")?, r.u32("copy id")?) {
            (1, 0) => Ok(TextKind::Clipboard),
            (2, 0) => Ok(TextKind::Font),
            (3, id @ 1..) => Ok(TextKind::Copied(id)),
            (1..=3, _) => Err(Refusal::Field("copy id")),
            _ => Err(Refusal::Field("text kind")),
        }
    }
}

/// What the compositor asks a session process to copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyWhat {
    /// The selected text.
    Selection,
    /// The address of the link with this number, which a row's link table
    /// names; its answer holds at most [`crate::ADDRESS_BYTES_MAX`] bytes.
    Link(u16),
}

impl CopyWhat {
    pub(crate) fn write(self, o: &mut Out) {
        let (tag, link) = match self {
            CopyWhat::Selection => (1, 0),
            CopyWhat::Link(n) => (2, n),
        };
        o.u8(tag);
        o.u16(link);
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<CopyWhat, Refusal> {
        match (r.u8("copy target")?, r.u16("link number")?) {
            (1, 0) => Ok(CopyWhat::Selection),
            (1, _) => Err(Refusal::Field("link number")),
            (2, n) => Ok(CopyWhat::Link(n)),
            _ => Err(Refusal::Field("copy target")),
        }
    }
}
