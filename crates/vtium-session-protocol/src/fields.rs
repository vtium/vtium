//! The field types that the messages and rows carry: colors and styles,
//! the cursor, a console's grid, a key, a pointer event, a blank request,
//! what a memory file of text holds, and what a session's requests and
//! the compositor's answers name. Each type writes and reads its own
//! bytes, and the reader checks the range of every field.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": what crosses each way.

use crate::wire::{In, Out};
use crate::{
    BLANK_MINUTES_MAX, BUTTON_MAX, CELL_MAX, CLIPBOARD_BYTES_MAX, COLUMNS_MAX, COPY_BYTES_MAX,
    FONT_NAME_BYTES_MAX, IMAGE_BUDGET_MAX, LABEL_BYTES_MAX, PICTURE_BYTES_MAX, PICTURE_SIDE_MAX,
    ROWS_MAX, Refusal, TRIAL_POINTS_MAX,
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
    /// The font one OSC 50 asks for, by name, and what the request does
    /// to vtium-config's live trial: `None` for a plain request.
    Font(Option<FontTrial>),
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
            TextKind::Font(_) => FONT_NAME_BYTES_MAX,
            TextKind::Copied(_) => COPY_BYTES_MAX,
        }
    }

    /// Nine bytes: the kind, the copy's id, and the font request's trial.
    pub(crate) fn write(self, o: &mut Out) {
        let (tag, id, trial) = match self {
            TextKind::Clipboard => (1, 0, None),
            TextKind::Font(trial) => (2, 0, trial),
            TextKind::Copied(id) => (3, id, None),
        };
        o.u8(tag);
        o.u32(id);
        FontTrial::write(trial, o);
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<TextKind, Refusal> {
        let kind = match (r.u8("text kind")?, r.u32("copy id")?) {
            (1, 0) => TextKind::Clipboard,
            (2, 0) => TextKind::Font(None),
            (3, id @ 1..) => TextKind::Copied(id),
            (1..=3, _) => return Err(Refusal::Field("copy id")),
            _ => return Err(Refusal::Field("text kind")),
        };
        match (kind, FontTrial::read(r)?) {
            (TextKind::Font(_), trial) => Ok(TextKind::Font(trial)),
            (kind, None) => Ok(kind),
            (_, Some(_)) => Err(Refusal::Field("font trial")),
        }
    }
}

/// What an OSC 50 request of vtium-config's live trial does to the trial,
/// as vtium-term's `FontTrial` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontTrial {
    /// `trial:SIZE:NAME`: starts a trial of the font at `points`, `None`
    /// for the size in use and `Some(0)` for the automatic size, 0 to
    /// [`TRIAL_POINTS_MAX`].
    Start { points: Option<u32> },
    /// `keep:NAME`: ends the trial, and the font and the size stay.
    Keep,
    /// `back:NAME`: ends the trial and puts back the font and the size
    /// from before it.
    Back,
}

impl FontTrial {
    /// Four bytes: 0 for no trial, 1 to 3 for start, keep and back, then
    /// a start's size as [`write_points`] writes it.
    fn write(trial: Option<FontTrial>, o: &mut Out) {
        let (tag, points) = match trial {
            None => (0, None),
            Some(FontTrial::Start { points }) => (1, points),
            Some(FontTrial::Keep) => (2, None),
            Some(FontTrial::Back) => (3, None),
        };
        o.u8(tag);
        write_points(points, o);
    }

    fn read(r: &mut In<'_>) -> Result<Option<FontTrial>, Refusal> {
        let tag = r.u8("font trial")?;
        let points = read_points(r, "trial size")?;
        match (tag, points) {
            (0, None) => Ok(None),
            (1, points) => Ok(Some(FontTrial::Start { points })),
            (2, None) => Ok(Some(FontTrial::Keep)),
            (3, None) => Ok(Some(FontTrial::Back)),
            (0 | 2 | 3, Some(_)) => Err(Refusal::Field("trial size")),
            _ => Err(Refusal::Field("font trial")),
        }
    }
}

/// Writes a font's size in three bytes: whether it is set, then the
/// points as a `u16`. A size past [`TRIAL_POINTS_MAX`] writes a value the
/// reader refuses.
pub(crate) fn write_points(points: Option<u32>, o: &mut Out) {
    o.bool(points.is_some());
    o.u16(points.map_or(0, |p| u16::try_from(p).unwrap_or(u16::MAX)));
}

/// A font's size as [`write_points`] writes it: 0 to [`TRIAL_POINTS_MAX`]
/// points, and zero bytes when it is not set.
pub(crate) fn read_points(r: &mut In<'_>, field: &'static str) -> Result<Option<u32>, Refusal> {
    let set = r.bool(field)?;
    let points = u32::from(r.u16(field)?);
    match set {
        true if points <= TRIAL_POINTS_MAX => Ok(Some(points)),
        false if points == 0 => Ok(None),
        _ => Err(Refusal::Field(field)),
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

/// The pointer's shape, which a program sets with OSC 22, as vtium-term's
/// `PointerShape` names the shapes. A frame carries it in one byte, from
/// 0 for the default arrow to 9.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointerShape {
    #[default]
    Default,
    Text,
    Pointer,
    Crosshair,
    Wait,
    Progress,
    NotAllowed,
    Move,
    EwResize,
    NsResize,
}

impl PointerShape {
    /// Every shape, in the order of its byte.
    pub const ALL: [PointerShape; 10] = [
        PointerShape::Default,
        PointerShape::Text,
        PointerShape::Pointer,
        PointerShape::Crosshair,
        PointerShape::Wait,
        PointerShape::Progress,
        PointerShape::NotAllowed,
        PointerShape::Move,
        PointerShape::EwResize,
        PointerShape::NsResize,
    ];

    pub(crate) fn write(self, o: &mut Out) {
        let at = Self::ALL.iter().position(|&s| s == self).unwrap_or(0);
        o.u8(u8::try_from(at).unwrap_or(0));
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<PointerShape, Refusal> {
        Self::ALL
            .get(usize::from(r.u8("pointer shape")?))
            .copied()
            .ok_or(Refusal::Field("pointer shape"))
    }
}

/// Which pointer events a program asked to be reported, as vtium-term's
/// `MouseTracking` says: modes 9, 1000, 1002 and 1003, one at a time. A
/// frame carries it in one byte, from 0 for none to 4.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseTracking {
    #[default]
    Off,
    /// Mode 9: presses.
    X10,
    /// Mode 1000: presses and releases.
    Normal,
    /// Mode 1002: presses, releases and motion with a button held.
    Button,
    /// Mode 1003: every event, motion included.
    Any,
}

impl MouseTracking {
    const ALL: [MouseTracking; 5] = [
        MouseTracking::Off,
        MouseTracking::X10,
        MouseTracking::Normal,
        MouseTracking::Button,
        MouseTracking::Any,
    ];

    pub(crate) fn write(self, o: &mut Out) {
        let at = Self::ALL.iter().position(|&m| m == self).unwrap_or(0);
        o.u8(u8::try_from(at).unwrap_or(0));
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<MouseTracking, Refusal> {
        Self::ALL
            .get(usize::from(r.u8("mouse tracking")?))
            .copied()
            .ok_or(Refusal::Field("mouse tracking"))
    }
}

/// One side of the text area that XTWINOPS 8 asks for, as vtium-term's
/// `Extent` says. A side takes three bytes: 0 to keep it, 1 for the
/// display's length, or 2 and a count of cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extent {
    /// The parameter was omitted: the side keeps its length.
    Keep,
    /// The parameter was 0: the side takes the display's length.
    Display,
    /// That many character cells: 1 to [`COLUMNS_MAX`] columns, or 1 to
    /// [`ROWS_MAX`] rows. The session process asks for at most those, as
    /// no grid holds more.
    Cells(u16),
}

impl Extent {
    pub(crate) fn write(self, o: &mut Out) {
        let (tag, cells) = match self {
            Extent::Keep => (0, 0),
            Extent::Display => (1, 0),
            Extent::Cells(n) => (2, n),
        };
        o.u8(tag);
        o.u16(cells);
    }

    pub(crate) fn read(r: &mut In<'_>, max: u16, field: &'static str) -> Result<Extent, Refusal> {
        match (r.u8(field)?, r.u16(field)?) {
            (0, 0) => Ok(Extent::Keep),
            (1, 0) => Ok(Extent::Display),
            (2, n) if (1..=max).contains(&n) => Ok(Extent::Cells(n)),
            _ => Err(Refusal::Field(field)),
        }
    }
}

/// setBackground or setForeground, as vtium-term's `DisplayRequest` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayRequest {
    /// setBackground: the program hands the display to a graphical
    /// program.
    Background,
    /// setForeground: the program takes the display back.
    Foreground,
}

impl DisplayRequest {
    pub(crate) fn write(self, o: &mut Out) {
        o.u8(match self {
            DisplayRequest::Background => 1,
            DisplayRequest::Foreground => 2,
        });
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<DisplayRequest, Refusal> {
        match r.u8("display request")? {
            1 => Ok(DisplayRequest::Background),
            2 => Ok(DisplayRequest::Foreground),
            _ => Err(Refusal::Field("display request")),
        }
    }
}

/// A request after which a session's terminal takes none of its
/// program's output until the compositor answers that it carried it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// OSC 50's font, so a query that follows names the new set.
    Font,
    /// XTWINOPS 8's grid, so a size report that follows answers the new
    /// size.
    Grid,
    /// setBackground or setForeground, so the seat takes each in order.
    Display,
}

impl Asked {
    pub(crate) fn write(self, o: &mut Out) {
        o.u8(match self {
            Asked::Font => 1,
            Asked::Grid => 2,
            Asked::Display => 3,
        });
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<Asked, Refusal> {
        match r.u8("request answered")? {
            1 => Ok(Asked::Font),
            2 => Ok(Asked::Grid),
            3 => Ok(Asked::Display),
            _ => Err(Refusal::Field("request answered")),
        }
    }
}

/// When a palette that changed reaches the colors a running program
/// draws in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recolor {
    /// At once, as at a reload: each color the program set itself stays.
    Now,
    /// At the program's next color reset or the next session, as when a
    /// login changes the head's palette.
    Later,
}

impl Recolor {
    pub(crate) fn write(self, o: &mut Out) {
        o.u8(match self {
            Recolor::Now => 1,
            Recolor::Later => 2,
        });
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<Recolor, Refusal> {
        match r.u8("recolor")? {
            1 => Ok(Recolor::Now),
            2 => Ok(Recolor::Later),
            _ => Err(Refusal::Field("recolor")),
        }
    }
}

/// The letters typed so far toward a label of link hints: 0 to
/// [`LABEL_BYTES_MAX`] lowercase letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Letters {
    len: u8,
    bytes: [u8; LABEL_BYTES_MAX],
}

impl Letters {
    /// The letters of `typed`, or `None` when it holds more than
    /// [`LABEL_BYTES_MAX`] or a byte that is not a lowercase letter.
    pub fn new(typed: &str) -> Option<Letters> {
        let given = typed.as_bytes();
        if !given.iter().all(u8::is_ascii_lowercase) {
            return None;
        }
        // more letters than the array holds find no room
        let mut bytes = [0; LABEL_BYTES_MAX];
        bytes.get_mut(..given.len())?.copy_from_slice(given);
        Some(Letters {
            len: u8::try_from(given.len()).ok()?,
            bytes,
        })
    }

    /// The letters.
    pub fn as_str(&self) -> &str {
        let letters = self.bytes.get(..usize::from(self.len)).unwrap_or_default();
        std::str::from_utf8(letters).unwrap_or_default()
    }
}

/// A step of the link hints, which the session process's screen labels
/// and places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HintStep {
    /// Labels each link in the view.
    Start,
    /// Shows only the labels that begin with the letters typed so far.
    Show(Letters),
    /// Takes every label away.
    End,
}

impl HintStep {
    /// Ten bytes: the step, from 1 to 3, the count of letters, and
    /// [`LABEL_BYTES_MAX`] bytes of letters, zero past the count.
    pub(crate) fn write(self, o: &mut Out) {
        let (tag, letters) = match self {
            HintStep::Start => (1, Letters::default()),
            HintStep::Show(letters) => (2, letters),
            HintStep::End => (3, Letters::default()),
        };
        o.u8(tag);
        o.u8(letters.len);
        o.put(&letters.bytes);
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<HintStep, Refusal> {
        let tag = r.u8("hint step")?;
        let len = usize::from(r.u8("typed letters")?);
        let bytes = r.take(LABEL_BYTES_MAX, "typed letters")?;
        let (typed, past) = bytes
            .split_at_checked(len)
            .ok_or(Refusal::Field("typed letters"))?;
        if past.iter().any(|&b| b != 0) {
            return Err(Refusal::Padding);
        }
        let letters = std::str::from_utf8(typed)
            .ok()
            .and_then(Letters::new)
            .ok_or(Refusal::Field("typed letters"))?;
        match (tag, letters.len) {
            (1, 0) => Ok(HintStep::Start),
            (2, _) => Ok(HintStep::Show(letters)),
            (3, 0) => Ok(HintStep::End),
            (1 | 3, _) => Err(Refusal::Field("typed letters")),
            _ => Err(Refusal::Field("hint step")),
        }
    }
}

/// What the head's displays allow a console's pictures: the budget, the
/// protocols they can draw, and the cell pictures are placed in. The
/// session process turns iTerm2's inline images on itself, since only it
/// knows whether its image helper can start, so their switch does not
/// cross.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    /// The budget in bytes, 0 to [`IMAGE_BUDGET_MAX`]. vtium-term offers
    /// no protocol while it is 0.
    pub limit: u64,
    pub sixel: bool,
    pub kitty: bool,
    /// 1 to [`CELL_MAX`] pixels.
    pub cell_width: u32,
    /// 1 to [`CELL_MAX`] pixels.
    pub cell_height: u32,
}

impl Offer {
    pub(crate) fn write(&self, o: &mut Out) {
        o.u64(self.limit);
        o.bool(self.sixel);
        o.bool(self.kitty);
        o.u32(self.cell_width);
        o.u32(self.cell_height);
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<Offer, Refusal> {
        Ok(Offer {
            limit: r.u64_in(0, IMAGE_BUDGET_MAX, "picture budget")?,
            sixel: r.bool("sixel")?,
            kitty: r.bool("kitty")?,
            cell_width: r.u32_in(1, CELL_MAX, "cell width")?,
            cell_height: r.u32_in(1, CELL_MAX, "cell height")?,
        })
    }
}

/// The login picture, whose pixels come in a sealed memory file, four
/// bytes a pixel, premultiplied ARGB. The session process places it in
/// its store as a host event before its program starts, at the lowest
/// depth, and for a banner moves the cursor to the row below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoginPicture {
    /// 1 to [`PICTURE_SIDE_MAX`] pixels, and at most
    /// [`PICTURE_BYTES_MAX`] bytes with `height`.
    pub width: u32,
    /// 1 to [`PICTURE_SIDE_MAX`] pixels.
    pub height: u32,
    /// Every pixel is opaque.
    pub opaque: bool,
    /// The cell of the box's top left: below [`COLUMNS_MAX`].
    pub col: u16,
    /// Below [`ROWS_MAX`].
    pub row: u16,
    /// The box in cells, 0 to [`COLUMNS_MAX`]: both 0 for the picture at
    /// its pixel size, both given for the picture fitted in the box.
    pub cols: u16,
    /// 0 to [`ROWS_MAX`].
    pub rows: u16,
    /// For a banner, the row the login prompt starts on, below
    /// [`ROWS_MAX`]; `None` for a background.
    pub prompt_row: Option<u16>,
}

impl LoginPicture {
    /// The bytes of its pixels, which its memory file holds.
    pub fn bytes(&self) -> u64 {
        u64::from(self.width)
            .saturating_mul(u64::from(self.height))
            .saturating_mul(4)
    }

    pub(crate) fn write(&self, o: &mut Out) {
        o.u32(self.width);
        o.u32(self.height);
        o.bool(self.opaque);
        o.u16(self.col);
        o.u16(self.row);
        o.u16(self.cols);
        o.u16(self.rows);
        o.bool(self.prompt_row.is_some());
        o.u16(self.prompt_row.unwrap_or(0));
    }

    pub(crate) fn read(r: &mut In<'_>) -> Result<LoginPicture, Refusal> {
        let picture = LoginPicture {
            width: r.u32_in(1, PICTURE_SIDE_MAX, "picture width")?,
            height: r.u32_in(1, PICTURE_SIDE_MAX, "picture height")?,
            opaque: r.bool("opaque")?,
            col: r.u16_in(0, COLUMNS_MAX - 1, "picture column")?,
            row: r.u16_in(0, ROWS_MAX - 1, "picture row")?,
            cols: r.u16_in(0, COLUMNS_MAX, "picture columns")?,
            rows: r.u16_in(0, ROWS_MAX, "picture rows")?,
            prompt_row: {
                let banner = r.bool("prompt row")?;
                let row = r.u16_in(0, ROWS_MAX - 1, "prompt row")?;
                match banner {
                    true => Some(row),
                    false if row == 0 => None,
                    false => return Err(Refusal::Field("prompt row")),
                }
            },
        };
        if picture.bytes() > PICTURE_BYTES_MAX {
            return Err(Refusal::Field("picture size"));
        }
        Ok(picture)
    }
}
