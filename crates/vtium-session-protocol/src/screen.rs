//! The screen file: the memory file through which one console's screen
//! crosses from its session process to the compositor. The session
//! process makes the file, writes it and keeps writing it. The compositor
//! only reads it, copying out what each frame names before it checks it.
//!
//! The file has seven areas, laid out by the screen's columns and rows
//! alone, so its size is known before it is read. A [`Frame`] names how
//! much of each table and of the rows above is in use:
//!
//! - the palette, at the start, in [`Palette::BYTES`];
//! - the table of the pictures' placements on the screen,
//!   [`PLACEMENTS_MAX`] slots of [`Placement::BYTES`];
//! - the table of the pictures' placements on the rows above the screen,
//!   of the same size;
//! - the table of the labels of link hints, [`HINTS_MAX`] slots of
//!   [`Hint::BYTES`];
//! - the table of the moves of rows since the last frame: the span of
//!   the rows that changed in place once the lines moved, in
//!   [`MoveTable::HEAD_BYTES`], then [`MOVES_MAX`] slots of
//!   [`Move::BYTES`];
//! - [`ABOVE_MAX`] slots for the rows of history above the screen, of
//!   [`Row::slot_bytes`];
//! - one slot for each row of the screen, of [`Row::slot_bytes`].
//!
//! A frame's rows take only the bytes they use. The session process
//! writes the records of the rows a frame names one after another, from
//! the slot of the first, and the frame names how many bytes they take.
//! The compositor copies exactly those bytes with one read, and refuses
//! the rows unless their records take exactly those bytes. A slot holds
//! the largest record a row of the screen's width can have, so the rows
//! of a span always fit the span's slots, however long each row's record
//! is. The file keeps room for the largest rows, and a frame of short
//! rows copies and checks only what they hold.
//!
//! The rows above take the same area whatever a frame holds, so a change
//! in how many rows above the compositor asks for needs no new file. Most
//! of the area stays unwritten, and a memory file takes memory only for
//! the pages written.
//!
//! The session process seals the file against a change of size before it
//! sends it, so the compositor's reads never run past its end. It leaves
//! the file writable, since it writes each frame's rows into it.
//!
//! References:
//! - ADR-1400 D4, "The third slice's design": the memory file made once for each console's screen, the changed rows written into it, and the copy before the check.
//! - ADR-1400 D4, the note of 2026-12-02 on what the protocol does not carry yet: the rows of history above the screen and the labels of the link hints cross too.
//! - ADR-1400 D4, the later note of 2026-12-02 on the budget: a frame of plain text copies and checks only the bytes its rows use.
//! - ADR-1310 D2: the rows above the screen that a frame holds.
//! - ADR-1002, section 7: the labels of link hints, each placed where its link first appears in the view.
//! - ADR-1310 D2, "A scroll record in every build" and "Moves of a range of rows": the moves of rows that cross with each frame.

use std::io::{self, IoSlice};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};

use rustix::fs::{MemfdFlags, SealFlags};

use crate::sealed::{held, read_at};
use crate::wire::{In, Out};
use crate::words;
use crate::{
    ABOVE_MAX, CELL_MAX, COLUMNS_MAX, Frame, HINTS_MAX, LABEL_BYTES_MAX, MOVES_MAX,
    PICTURE_SIDE_MAX, PLACEMENTS_MAX, ROWS_MAX, Refusal, Rgb, Row,
};

/// The grid a screen file is laid out for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// 1 to [`COLUMNS_MAX`].
    pub cols: u16,
    /// 1 to [`ROWS_MAX`].
    pub rows: u16,
}

impl Layout {
    pub(crate) fn read(r: &mut In<'_>) -> Result<Layout, Refusal> {
        Ok(Layout {
            cols: r.u16_in(1, COLUMNS_MAX, "columns")?,
            rows: r.u16_in(1, ROWS_MAX, "rows")?,
        })
    }

    const PLACEMENTS_AT: u64 = Palette::BYTES as u64;
    const TABLE: u64 = PLACEMENTS_MAX as u64 * Placement::BYTES as u64;
    const ABOVE_PLACEMENTS_AT: u64 = Self::PLACEMENTS_AT + Self::TABLE;
    const HINTS_AT: u64 = Self::ABOVE_PLACEMENTS_AT + Self::TABLE;
    const MOVES_AT: u64 = Self::HINTS_AT + HINTS_MAX as u64 * Hint::BYTES as u64;
    const ABOVE_AT: u64 =
        Self::MOVES_AT + MoveTable::HEAD_BYTES as u64 + MOVES_MAX as u64 * Move::BYTES as u64;

    fn slot(&self) -> u64 {
        u64::try_from(Row::slot_bytes(self.cols)).unwrap_or(u64::MAX)
    }

    /// The bytes the slots of `rows` rows take: the most that the records
    /// of a span of so many rows take.
    pub(crate) fn span_bytes(&self, rows: u16) -> u64 {
        u64::from(rows).saturating_mul(self.slot())
    }

    /// Where the slot of row `row` above the screen starts, counted from
    /// the top of the rows the frame holds above it.
    fn above_at(&self, row: u16) -> u64 {
        Self::ABOVE_AT.saturating_add(u64::from(row).saturating_mul(self.slot()))
    }

    fn row_at(&self, row: u16) -> u64 {
        self.above_at(ABOVE_MAX)
            .saturating_add(u64::from(row).saturating_mul(self.slot()))
    }

    /// The bytes the screen file holds. Most of them stay unwritten, and a
    /// memory file takes memory only for the pages written.
    pub fn bytes(&self) -> u64 {
        self.row_at(self.rows)
    }
}

/// The palette: the 256 indexed colors, the default foreground and
/// background, and the five colors of OSC 12 to 19 that vtium keeps,
/// each unset or set. Each takes four bytes, its red, green and blue and
/// a fourth byte, 1 for a set color of the five and 0 otherwise. Four
/// zero bytes end the area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub colors: [Rgb; 256],
    pub fg: Rgb,
    pub bg: Rgb,
    pub special: [Option<Rgb>; 5],
}

impl Default for Palette {
    fn default() -> Palette {
        Palette {
            colors: [Rgb::default(); 256],
            fg: Rgb::default(),
            bg: Rgb::default(),
            special: [None; 5],
        }
    }
}

impl Palette {
    /// The bytes the palette's area takes.
    pub const BYTES: usize = (256 + 2 + 5) * 4 + 4;

    /// The palette's bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut o = Out::plain(Self::BYTES);
        for c in self.colors.iter().chain([&self.fg, &self.bg]) {
            o.rgb(*c);
            o.u8(0);
        }
        for c in &self.special {
            o.rgb(c.unwrap_or_default());
            o.bool(c.is_some());
        }
        o.u32(0);
        o.bytes
    }

    /// The palette in `bytes`, exactly [`Palette::BYTES`] of them, once
    /// every entry is checked.
    pub fn decode(bytes: &[u8]) -> Result<Palette, Refusal> {
        if bytes.len() != Self::BYTES {
            return Err(Refusal::Size(bytes.len()));
        }
        let mut r = In::plain(bytes);
        let mut palette = Palette::default();
        let plain = |r: &mut In<'_>| -> Result<Rgb, Refusal> {
            let c = r.rgb("palette")?;
            match r.u8("palette")? {
                0 => Ok(c),
                _ => Err(Refusal::Field("palette")),
            }
        };
        for c in &mut palette.colors {
            *c = plain(&mut r)?;
        }
        palette.fg = plain(&mut r)?;
        palette.bg = plain(&mut r)?;
        for slot in &mut palette.special {
            let c = r.rgb("palette")?;
            *slot = match r.bool("palette")? {
                true => Some(c),
                false if c == Rgb::default() => None,
                false => return Err(Refusal::Field("palette")),
            };
        }
        r.end(palette)
    }
}

/// Where a picture's placement draws: below the cells' backgrounds, below
/// the text, or above it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlacementLayer {
    BelowBackground,
    BelowText,
    #[default]
    AboveText,
}

/// One picture's placement in a frame, as vtium-image hands a frame its
/// placements. Every pixel figure past the box's own is in the pixels of
/// the cell the placement was made in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Placement {
    /// The picture's id, one the compositor holds.
    pub picture: u32,
    /// The view row of the box's top, negative when it is above the view.
    pub row: i32,
    pub col: u16,
    /// The box in cells.
    pub cols: u16,
    pub rows: u16,
    pub layer: PlacementLayer,
    /// The picture's visible part: `width` by `height` pixels at `x`, `y`
    /// from the box's top left, inside the box.
    pub visible: [u32; 4],
    /// The picture's pixels under the visible part, inside the picture.
    pub source: [u32; 4],
    /// The whole placement's crop of the picture, inside the picture.
    pub crop: [u32; 4],
    /// The whole drawn picture's top left from the box's top left.
    pub offset_x: i32,
    pub offset_y: i32,
    /// The whole drawn picture's size.
    pub drawn_width: u32,
    pub drawn_height: u32,
    /// The cell the placement was made in, 1 to [`CELL_MAX`] pixels.
    pub cell_width: u32,
    pub cell_height: u32,
    pub z: i32,
}

/// The largest drawn picture, on either side: the widest box at the
/// largest cell.
const DRAWN_MAX: u32 = 65_535 * 1024;
const _: () = assert!(DRAWN_MAX as u64 == u16::MAX as u64 * CELL_MAX as u64);

/// The highest a box's top row lies above the view: the tallest box.
const ROW_ABOVE_MIN: i32 = -65_535;

impl Placement {
    /// The bytes one placement takes in the table.
    pub const BYTES: usize = 96;

    /// The placement's bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut o = Out::plain(Self::BYTES);
        o.u32(self.picture);
        o.i32(self.row);
        o.u16(self.col);
        o.u16(self.cols);
        o.u16(self.rows);
        o.u8(match self.layer {
            PlacementLayer::BelowBackground => 0,
            PlacementLayer::BelowText => 1,
            PlacementLayer::AboveText => 2,
        });
        o.u8(0);
        for v in self.visible.iter().chain(&self.source).chain(&self.crop) {
            o.u32(*v);
        }
        o.i32(self.offset_x);
        o.i32(self.offset_y);
        o.u32(self.drawn_width);
        o.u32(self.drawn_height);
        o.u32(self.cell_width);
        o.u32(self.cell_height);
        o.i32(self.z);
        o.u32(0);
        o.bytes
    }

    /// The placement in `bytes`, exactly [`Placement::BYTES`] of them,
    /// once every field is checked: `picture`
    /// gives the width and height of each picture the compositor holds,
    /// and `None` for an id it does not, which refuses the placement.
    pub fn decode(
        bytes: &[u8],
        picture: impl Fn(u32) -> Option<(u32, u32)>,
    ) -> Result<Placement, Refusal> {
        if bytes.len() != Self::BYTES {
            return Err(Refusal::Size(bytes.len()));
        }
        let mut r = In::plain(bytes);
        let id = r.id("picture")?;
        let (pw, ph) = picture(id).ok_or(Refusal::Field("picture"))?;
        let row = r.i32(words::PLACEMENT_ROW)?;
        if !(ROW_ABOVE_MIN..i32::from(ROWS_MAX)).contains(&row) {
            return Err(Refusal::Field(words::PLACEMENT_ROW));
        }
        let col = r.u16_in(0, COLUMNS_MAX - 1, words::PLACEMENT_COLUMN)?;
        let cols = r.u16_in(1, u16::MAX, words::PLACEMENT_COLUMNS)?;
        let rows = r.u16_in(1, u16::MAX, words::PLACEMENT_ROWS)?;
        let layer = match r.u8("layer")? {
            0 => PlacementLayer::BelowBackground,
            1 => PlacementLayer::BelowText,
            2 => PlacementLayer::AboveText,
            _ => return Err(Refusal::Field("layer")),
        };
        if r.u8("layer")? != 0 {
            return Err(Refusal::Padding);
        }
        let mut rect = |field| -> Result<[u32; 4], Refusal> {
            Ok([r.u32(field)?, r.u32(field)?, r.u32(field)?, r.u32(field)?])
        };
        let (visible, source, crop) = (rect("visible")?, rect("source")?, rect("crop")?);
        let offset_x = r.i32("offset")?;
        let offset_y = r.i32("offset")?;
        let drawn_width = r.u32_in(0, DRAWN_MAX, words::DRAWN_SIZE)?;
        let drawn_height = r.u32_in(0, DRAWN_MAX, words::DRAWN_SIZE)?;
        let cell_width = r.u32_in(1, CELL_MAX, words::CELL_WIDTH)?;
        let cell_height = r.u32_in(1, CELL_MAX, words::CELL_HEIGHT)?;
        let z = r.i32("z")?;
        if r.u32("placement")? != 0 {
            return Err(Refusal::Padding);
        }
        if [offset_x, offset_y]
            .iter()
            .any(|v| v.unsigned_abs() > DRAWN_MAX)
        {
            return Err(Refusal::Field("offset"));
        }
        let box_w = u32::from(cols).saturating_mul(cell_width);
        let box_h = u32::from(rows).saturating_mul(cell_height);
        let inside = |[x, y, w, h]: [u32; 4], width: u32, height: u32| {
            u64::from(x).saturating_add(u64::from(w)) <= u64::from(width)
                && u64::from(y).saturating_add(u64::from(h)) <= u64::from(height)
        };
        if !inside(visible, box_w, box_h) {
            return Err(Refusal::Field("visible"));
        }
        if pw > PICTURE_SIDE_MAX || ph > PICTURE_SIDE_MAX || !inside(source, pw, ph) {
            return Err(Refusal::Field("source"));
        }
        if !inside(crop, pw, ph) {
            return Err(Refusal::Field("crop"));
        }
        r.end(Placement {
            picture: id,
            row,
            col,
            cols,
            rows,
            layer,
            visible,
            source,
            crop,
            offset_x,
            offset_y,
            drawn_width,
            drawn_height,
            cell_width,
            cell_height,
            z,
        })
    }
}

/// One label of link hints: letters drawn over the first cells of a link
/// where it first appears in the view, as vtium-term places them. Its 16
/// bytes are the link (a `u16`), the column and the row it starts at (two
/// `u16`s), whether it shows (a `u8`), how many letters it has (a `u8`),
/// and [`LABEL_BYTES_MAX`] bytes of letters, zero past its own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hint {
    /// The link's number, as a row's link table names it.
    pub link: u16,
    /// 1 to [`LABEL_BYTES_MAX`] lowercase letters.
    pub label: String,
    /// The label begins with the letters typed so far, so it draws.
    pub shown: bool,
    /// Where the label starts in the view: a column and a row of the
    /// screen.
    pub col: u16,
    pub row: u16,
}

impl Hint {
    /// The bytes one label takes in the table.
    pub const BYTES: usize = 16;

    /// The label's bytes. Letters past [`LABEL_BYTES_MAX`] are not
    /// written, and the reader refuses the label they leave.
    pub fn encode(&self) -> Vec<u8> {
        let letters = self.label.as_bytes();
        let letters = letters.get(..LABEL_BYTES_MAX).unwrap_or(letters);
        let mut o = Out::plain(Self::BYTES);
        o.u16(self.link);
        o.u16(self.col);
        o.u16(self.row);
        o.bool(self.shown);
        o.u8(u8::try_from(self.label.len()).unwrap_or(u8::MAX));
        o.put(letters);
        o.bytes.resize(Self::BYTES, 0);
        o.bytes
    }

    /// The label in `bytes`, exactly [`Hint::BYTES`] of them, once every
    /// field is checked: it starts inside `layout`'s grid, and has 1 to
    /// [`LABEL_BYTES_MAX`] lowercase letters.
    pub fn decode(bytes: &[u8], layout: &Layout) -> Result<Hint, Refusal> {
        if bytes.len() != Self::BYTES {
            return Err(Refusal::Size(bytes.len()));
        }
        let mut r = In::plain(bytes);
        let link = r.u16(words::HINTS_LINK)?;
        let col = r.u16_in(0, layout.cols.saturating_sub(1), words::HINTS_COLUMN)?;
        let row = r.u16_in(0, layout.rows.saturating_sub(1), words::HINTS_ROW)?;
        let shown = r.bool(words::HINT_SHOWN)?;
        let len = usize::from(r.u8(words::HINTS_LABEL)?);
        if !(1..=LABEL_BYTES_MAX).contains(&len) {
            return Err(Refusal::Field(words::HINTS_LABEL));
        }
        let letters = r.take(len, words::HINTS_LABEL)?;
        if !letters.iter().all(u8::is_ascii_lowercase) {
            return Err(Refusal::Field(words::HINTS_LABEL));
        }
        let label = letters.iter().copied().map(char::from).collect();
        r.end(Hint {
            link,
            label,
            shown,
            col,
            row,
        })
    }
}

/// One move of rows since the last frame, as vtium-term's scroll record
/// keeps it: the rows from `top` to `bottom` moved `rows` rows up, or
/// down, while the rows outside them stayed. The `rows` rows that came in
/// at the range's other edge are new. A move by the range's height
/// replaces every row in it. Its 8 bytes are `top`, `bottom` and `rows`
/// (three `u16`s), then `up` and `counted` (a byte each).
///
/// References:
/// - ADR-1310 D2, "Moves of a range of rows": the move's top row, bottom row and count of rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Move {
    /// The range's first row, counted from the screen's first row.
    pub top: u16,
    /// The range's last row, from `top` to the screen's last row.
    pub bottom: u16,
    /// How many rows the range moved, 1 to its height.
    pub rows: u16,
    /// The range moved up, as a line feed on its bottom row moves it.
    pub up: bool,
    /// The move is one of the whole main screen, which the record counts
    /// as a scroll: its range is every row of the screen.
    pub counted: bool,
}

impl Move {
    /// The bytes one move takes in the table.
    pub const BYTES: usize = 8;

    /// The move's bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut o = Out::plain(Self::BYTES);
        o.u16(self.top);
        o.u16(self.bottom);
        o.u16(self.rows);
        o.bool(self.up);
        o.bool(self.counted);
        o.bytes
    }

    /// The move in `bytes`, exactly [`Move::BYTES`] of them, once every
    /// field is checked against `layout`'s grid: its range lies on the
    /// screen, it moves 1 row to the range's height, and a move the record
    /// counts covers every row.
    pub fn decode(bytes: &[u8], layout: &Layout) -> Result<Move, Refusal> {
        if bytes.len() != Self::BYTES {
            return Err(Refusal::Size(bytes.len()));
        }
        let last = layout.rows.saturating_sub(1);
        let mut r = In::plain(bytes);
        let top = r.u16_in(0, last, words::MOVE_TOP)?;
        let bottom = r.u16_in(top, last, words::MOVE_BOTTOM)?;
        let height = bottom.saturating_sub(top).saturating_add(1);
        let rows = r.u16_in(1, height, words::MOVE_ROWS)?;
        let up = r.bool(words::MOVE_UP)?;
        let counted = r.bool(words::MOVE_OF_THE_SCREEN)?;
        if counted && (top, bottom) != (0, last) {
            return Err(Refusal::Field(words::MOVE_OF_THE_SCREEN));
        }
        r.end(Move {
            top,
            bottom,
            rows,
            up,
            counted,
        })
    }
}

/// What the table of moves holds for one frame: the moves of rows since
/// the last frame, oldest first, and the span of the rows that still
/// changed once the lines moved by them. Its head, 4 bytes, is the span's
/// first row and the row after its last (two `u16`s), and the moves
/// follow it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MoveTable {
    /// The rows that changed in place, inside the rows the frame sends;
    /// an empty span when every row it sends only moved. A session process
    /// whose record cannot say where its lines went names no move and
    /// every row it sends.
    pub in_place: std::ops::Range<u16>,
    /// At most [`MOVES_MAX`].
    pub moves: Vec<Move>,
}

impl MoveTable {
    /// The bytes the table's head takes.
    pub const HEAD_BYTES: usize = 4;
}

/// The compositor's side of a screen file: the file, checked against its
/// layout, and the reads that copy a frame's parts out of it.
#[derive(Debug)]
pub struct ScreenFile {
    file: OwnedFd,
    layout: Layout,
}

impl ScreenFile {
    /// The screen file that came with [`crate::FromSession::Screen`], once
    /// it is checked: first that it is sealed against a change of size,
    /// and only then that it holds exactly the bytes `layout` names.
    pub fn open(file: OwnedFd, layout: Layout) -> Result<ScreenFile, Refusal> {
        held(&file, SealFlags::SHRINK | SealFlags::GROW, layout.bytes())?;
        Ok(ScreenFile { file, layout })
    }

    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// The rows that `frame` names, copied out of the file and then
    /// checked. The frame must fit the file's layout, its rows' bytes
    /// within the slots of its span.
    pub fn rows(&self, frame: &Frame) -> Result<Vec<Row>, Refusal> {
        let mut copy = Vec::new();
        self.copy_rows(frame, &mut copy)?;
        let rows = frame.end.saturating_sub(frame.first);
        self.read_rows(&copy, rows, words::ROW_BYTES)
    }

    /// The rows above the screen that changed, as `frame` names them,
    /// copied out of the file and then checked. Their bytes lie within
    /// the slots of their span.
    pub fn rows_above(&self, frame: &Frame) -> Result<Vec<Row>, Refusal> {
        let mut copy = Vec::new();
        self.copy_rows_above(frame, &mut copy)?;
        let rows = frame.above_end.saturating_sub(frame.above_first);
        self.read_rows(&copy, rows, words::ROWS_ABOVES_BYTES)
    }

    /// Copies the records of the rows that `frame` names out of the file
    /// into `into`, which then holds exactly them, with one read: the
    /// frame's `bytes` from the slot of its first row. The frame must fit
    /// the file's layout, its rows' bytes within the slots of its span.
    /// `into` keeps its room from frame to frame. Nothing in the records
    /// is checked yet: [`ScreenFile::read_row`] checks each, and the
    /// records must take every byte copied.
    pub fn copy_rows(&self, frame: &Frame, into: &mut Vec<u8>) -> Result<(), Refusal> {
        if !frame.fits(&self.layout) {
            return Err(Refusal::Field("frame"));
        }
        self.copy(self.layout.row_at(frame.first), frame.bytes, into)
    }

    /// Copies the records of the rows above the screen that changed, as
    /// `frame` names them, out of the file into `into` with one read, and
    /// checks them no further, as [`ScreenFile::copy_rows`] says. Their
    /// bytes lie within the slots of their span.
    fn copy_rows_above(&self, frame: &Frame, into: &mut Vec<u8>) -> Result<(), Refusal> {
        let (first, end) = (frame.above_first, frame.above_end);
        if first > end || end > frame.above || frame.above > ABOVE_MAX {
            return Err(Refusal::Field(words::ROWS_ABOVE_CHANGED));
        }
        let slots = self.layout.span_bytes(end.saturating_sub(first));
        if u64::from(frame.above_bytes) > slots {
            return Err(Refusal::Field(words::ROWS_ABOVE_CHANGED));
        }
        self.copy(self.layout.above_at(first), frame.above_bytes, into)
    }

    /// Copies the `bytes` bytes at `at` out of the file into `into` with
    /// one read. Only room `into` did not hold yet is zeroed first.
    fn copy(&self, at: u64, bytes: u32, into: &mut Vec<u8>) -> Result<(), Refusal> {
        let len = usize::try_from(bytes).map_err(|_| Refusal::FileSize(u64::from(bytes)))?;
        into.resize(len, 0);
        read_at(&self.file, into, at)
    }

    /// The row whose record starts `bytes`, a copy of the file's bytes,
    /// once it is checked as [`Row::decode`] checks it, against the
    /// file's layout, and the bytes its record takes. An order's paragraph
    /// lies among the screen's rows.
    pub fn read_row(&self, bytes: &[u8]) -> Result<(Row, usize), Refusal> {
        let mut r = In::plain(bytes);
        let row = Row::read(&mut r, self.layout.cols)?;
        if row
            .order
            .as_ref()
            .is_some_and(|o| o.paragraph.end > self.layout.rows)
        {
            return Err(Refusal::Field(words::ORDERS_PARAGRAPH));
        }
        Ok((row, r.taken()))
    }

    /// The `rows` rows whose records lie one after another in `copy`,
    /// each checked. The records must take exactly those bytes, or the
    /// rows are refused as `field`.
    fn read_rows(&self, copy: &[u8], rows: u16, field: &'static str) -> Result<Vec<Row>, Refusal> {
        let mut read = Vec::with_capacity(usize::from(rows));
        let mut at = 0usize;
        for _ in 0..rows {
            let (row, len) = self.read_row(copy.get(at..).unwrap_or_default())?;
            at = at.saturating_add(len);
            read.push(row);
        }
        match at == copy.len() {
            true => Ok(read),
            false => Err(Refusal::Field(field)),
        }
    }

    /// The palette, copied out of the file and then checked.
    pub fn palette(&self) -> Result<Palette, Refusal> {
        let mut bytes = [0u8; Palette::BYTES];
        read_at(&self.file, &mut bytes, 0)?;
        Palette::decode(&bytes)
    }

    /// The first `count` placements of the table, copied out of the file
    /// and then checked, each against `picture` as [`Placement::decode`]
    /// says.
    pub fn placements(
        &self,
        count: u16,
        picture: impl Fn(u32) -> Option<(u32, u32)>,
    ) -> Result<Vec<Placement>, Refusal> {
        self.placements_at(Layout::PLACEMENTS_AT, count, "placements", picture)
    }

    /// The placements on the rows above the screen, as many as `frame`
    /// names, copied out of the file and then checked, each against
    /// `picture` as [`Placement::decode`] says.
    pub fn placements_above(
        &self,
        frame: &Frame,
        picture: impl Fn(u32) -> Option<(u32, u32)>,
    ) -> Result<Vec<Placement>, Refusal> {
        self.placements_at(
            Layout::ABOVE_PLACEMENTS_AT,
            frame.above_placements,
            words::PLACEMENTS_ABOVE,
            picture,
        )
    }

    fn placements_at(
        &self,
        at: u64,
        count: u16,
        field: &'static str,
        picture: impl Fn(u32) -> Option<(u32, u32)>,
    ) -> Result<Vec<Placement>, Refusal> {
        if count > PLACEMENTS_MAX {
            return Err(Refusal::Field(field));
        }
        let mut bytes = vec![0u8; Placement::BYTES.saturating_mul(usize::from(count))];
        read_at(&self.file, &mut bytes, at)?;
        bytes
            .chunks(Placement::BYTES)
            .map(|record| Placement::decode(record, &picture))
            .collect()
    }

    /// The labels of link hints, as many as `frame` names, copied out of
    /// the file and then checked, each against the file's layout.
    pub fn hints(&self, frame: &Frame) -> Result<Vec<Hint>, Refusal> {
        if frame.hints > HINTS_MAX {
            return Err(Refusal::Field(words::LINK_HINTS));
        }
        let mut bytes = vec![0u8; Hint::BYTES.saturating_mul(usize::from(frame.hints))];
        read_at(&self.file, &mut bytes, Layout::HINTS_AT)?;
        bytes
            .chunks(Hint::BYTES)
            .map(|record| Hint::decode(record, &self.layout))
            .collect()
    }

    /// The table of moves, with as many moves as `frame` names, copied
    /// out of the file and then checked: the span of the rows changed in
    /// place lies inside the rows the frame sends, and each move inside
    /// the file's layout.
    pub fn moves(&self, frame: &Frame) -> Result<MoveTable, Refusal> {
        if frame.moves > MOVES_MAX {
            return Err(Refusal::Field("moves"));
        }
        let entries = Move::BYTES.saturating_mul(usize::from(frame.moves));
        let mut bytes = vec![0u8; MoveTable::HEAD_BYTES.saturating_add(entries)];
        read_at(&self.file, &mut bytes, Layout::MOVES_AT)?;
        let (head, entries) = bytes.split_at(MoveTable::HEAD_BYTES.min(bytes.len()));
        let mut r = In::plain(head);
        let first = r.u16_in(frame.first, frame.end, words::ROWS_IN_PLACE)?;
        let end = r.u16_in(first, frame.end, words::ROWS_IN_PLACE)?;
        let moves = entries
            .chunks(Move::BYTES)
            .map(|record| Move::decode(record, &self.layout))
            .collect::<Result<_, _>>()?;
        r.end(MoveTable {
            in_place: first..end,
            moves,
        })
    }
}

/// The session process's side of a screen file: the file it makes for
/// one layout, and the writes of a frame's parts.
#[derive(Debug)]
pub struct ScreenWriter {
    file: OwnedFd,
    layout: Layout,
    /// The records of the span being written, kept from frame to frame
    /// for its room.
    span: Vec<u8>,
}

/// The rows of one span being written: each row pushed is the next row of
/// the span, its record after the record before it. [`Span::finish`]
/// writes them into the file with one write and gives the bytes that the
/// frame names.
#[derive(Debug)]
pub struct Span<'a> {
    writer: &'a mut ScreenWriter,
    /// Where the span's first record goes.
    at: u64,
    /// The rows pushed so far, and the most the area takes from the
    /// span's first row.
    rows: u16,
    room: u16,
}

/// The most buffers one vectored write takes, as Linux bounds it.
const IOV_MAX: usize = 1024;

fn unfit() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, words::ROW_UNFIT)
}

impl Span<'_> {
    /// Adds `row` as the span's next row. A row past the area's rows, or
    /// one with more cells or order entries than the layout's columns, is
    /// not added, and the span is as it was.
    pub fn push(&mut self, row: &Row) -> io::Result<()> {
        let cols = usize::from(self.writer.layout.cols);
        let entries = row.order.as_ref().map_or(0, |o| o.visual.len());
        let fits = self.rows < self.room && row.cells.len() <= cols && entries <= cols;
        if !fits || !row.encode_into(&mut self.writer.span) {
            return Err(unfit());
        }
        self.rows = self.rows.saturating_add(1);
        Ok(())
    }

    /// Writes the span's records into the file, and gives the bytes they
    /// take. Each record fits a slot, so the records fit the slots of the
    /// span's rows.
    pub fn finish(self) -> io::Result<u32> {
        let bytes = u32::try_from(self.writer.span.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, words::SPAN_TOO_LONG))?;
        self.writer.write_at(&self.writer.span, self.at)?;
        Ok(bytes)
    }
}

impl ScreenWriter {
    /// A new screen file for `layout`, of [`Layout::bytes`], sealed
    /// against a change of size and against any further seal.
    pub fn new(layout: Layout) -> io::Result<ScreenWriter> {
        let file = rustix::fs::memfd_create(
            "vtium-screen",
            MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING,
        )?;
        rustix::fs::ftruncate(&file, layout.bytes())?;
        rustix::fs::fcntl_add_seals(&file, SealFlags::SHRINK | SealFlags::GROW | SealFlags::SEAL)?;
        Ok(ScreenWriter {
            file,
            layout,
            span: Vec::new(),
        })
    }

    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// The span of the screen's rows from row `first`, for a frame whose
    /// `first` is `first`: the rows pushed into it are the frame's rows
    /// in order.
    pub fn span(&mut self, first: u16) -> Span<'_> {
        let at = self.layout.row_at(first);
        let room = self.layout.rows.saturating_sub(first);
        self.span.clear();
        Span {
            writer: self,
            at,
            rows: 0,
            room,
        }
    }

    /// The span of the rows above the screen from row `first`, counted
    /// from the top of the rows the frame holds above it, for a frame
    /// whose `above_first` is `first`.
    pub fn span_above(&mut self, first: u16) -> Span<'_> {
        let at = self.layout.above_at(first);
        let room = ABOVE_MAX.saturating_sub(first);
        self.span.clear();
        Span {
            writer: self,
            at,
            rows: 0,
            room,
        }
    }

    /// Writes `records`, each the record [`Row::encode_into`] gave for a
    /// row of the layout's width, as the span of the screen's rows from
    /// row `first`, one after another with one vectored write, and gives
    /// the bytes they take, which the frame names. A session process that
    /// keeps each row's record writes them again so, with no second
    /// encoding and no copy. Records past the screen's rows, or one longer
    /// than a slot, are not written. The compositor checks each record as
    /// it checks every other.
    pub fn write_records(&self, first: u16, records: &[&[u8]]) -> io::Result<u32> {
        let slot = Row::slot_bytes(self.layout.cols);
        let room = usize::from(self.layout.rows.saturating_sub(first));
        if records.len() > room || records.iter().any(|r| r.len() > slot) {
            return Err(unfit());
        }
        let mut at = self.layout.row_at(first);
        for batch in records.chunks(IOV_MAX) {
            let slices: Vec<IoSlice<'_>> = batch.iter().map(|r| IoSlice::new(r)).collect();
            let total = batch
                .iter()
                .map(|r| r.len())
                .fold(0usize, usize::saturating_add);
            let wrote = rustix::io::pwritev(&self.file, &slices, at)?;
            // a write cut short goes on from where it stopped
            let mut skip = wrote;
            let mut rest_at = at.saturating_add(u64::try_from(wrote).unwrap_or(u64::MAX));
            for record in batch {
                let rest = record.get(skip..).unwrap_or_default();
                skip = skip.saturating_sub(record.len());
                self.write_at(rest, rest_at)?;
                rest_at = rest_at.saturating_add(u64::try_from(rest.len()).unwrap_or(u64::MAX));
            }
            at = at.saturating_add(u64::try_from(total).unwrap_or(u64::MAX));
        }
        let bytes = self.layout.row_at(first).abs_diff(at);
        u32::try_from(bytes).map_err(|_| unfit())
    }

    /// Writes the palette.
    pub fn write_palette(&self, palette: &Palette) -> io::Result<()> {
        self.write_at(&palette.encode(), 0)
    }

    /// Writes `placements` at the start of the table. At most
    /// [`PLACEMENTS_MAX`] are written, and the count written is what the
    /// frame names.
    pub fn write_placements(&self, placements: &[Placement]) -> io::Result<u16> {
        self.write_table(
            placements,
            PLACEMENTS_MAX,
            Layout::PLACEMENTS_AT,
            Placement::encode,
        )
    }

    /// Writes `placements`, those on the rows above the screen, at the
    /// start of their table. At most [`PLACEMENTS_MAX`] are written, and
    /// the count written is what the frame's `above_placements` names.
    pub fn write_placements_above(&self, placements: &[Placement]) -> io::Result<u16> {
        self.write_table(
            placements,
            PLACEMENTS_MAX,
            Layout::ABOVE_PLACEMENTS_AT,
            Placement::encode,
        )
    }

    /// Writes `hints`, the labels of link hints, at the start of their
    /// table. At most [`HINTS_MAX`] are written, and the count written is
    /// what the frame's `hints` names.
    pub fn write_hints(&self, hints: &[Hint]) -> io::Result<u16> {
        self.write_table(hints, HINTS_MAX, Layout::HINTS_AT, Hint::encode)
    }

    /// Writes `table`, the moves of rows since the last frame and the
    /// rows that changed in place once the lines moved, and gives how
    /// many moves it wrote, which the frame's `moves` names. A table of
    /// more than [`MOVES_MAX`] moves is not written.
    pub fn write_moves(&self, table: &MoveTable) -> io::Result<u8> {
        let count = u8::try_from(table.moves.len())
            .ok()
            .filter(|&n| n <= MOVES_MAX)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, words::TOO_MANY_MOVES))?;
        let mut o = Out::plain(
            MoveTable::HEAD_BYTES.saturating_add(Move::BYTES.saturating_mul(table.moves.len())),
        );
        o.u16(table.in_place.start);
        o.u16(table.in_place.end);
        for m in &table.moves {
            o.put(&m.encode());
        }
        self.write_at(&o.bytes, Layout::MOVES_AT)?;
        Ok(count)
    }

    /// Writes the first `max` of `items` at `at`, and gives how many it
    /// wrote.
    fn write_table<T>(
        &self,
        items: &[T],
        max: u16,
        at: u64,
        encode: impl Fn(&T) -> Vec<u8>,
    ) -> io::Result<u16> {
        let written = items.get(..usize::from(max)).unwrap_or(items);
        let bytes: Vec<u8> = written.iter().flat_map(encode).collect();
        self.write_at(&bytes, at)?;
        Ok(u16::try_from(written.len()).unwrap_or(max))
    }

    fn write_at(&self, bytes: &[u8], offset: u64) -> io::Result<()> {
        let mut done = 0usize;
        while let Some(rest) = bytes.get(done..).filter(|r| !r.is_empty()) {
            let at = offset.saturating_add(u64::try_from(done).unwrap_or(u64::MAX));
            done = done.saturating_add(rustix::io::pwrite(&self.file, rest, at)?);
        }
        Ok(())
    }
}

impl AsFd for ScreenWriter {
    /// The file, to send with [`crate::FromSession::Screen`].
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.file.as_fd()
    }
}
