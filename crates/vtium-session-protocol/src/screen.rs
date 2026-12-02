//! The screen file: the memory file through which one console's screen
//! crosses from its session process to the compositor. The session
//! process makes the file, writes it and keeps writing it. The compositor
//! only reads it, copying out what each frame names before it checks it.
//!
//! The file has seven areas, laid out by the screen's columns and rows
//! alone, so its size is known before it is read:
//!
//! - the palette, at the start, in [`Palette::BYTES`];
//! - the table of the pictures' placements on the screen,
//!   [`PLACEMENTS_MAX`] slots of [`Placement::BYTES`], of which a frame
//!   names how many are in use;
//! - the table of the pictures' placements on the rows above the screen,
//!   of the same size, of which the frame's [`Extras`] name how many are
//!   in use;
//! - the frame's [`Extras`], in [`Extras::BYTES`]: what the frame holds
//!   beside the screen's rows;
//! - the table of the labels of link hints, [`HINTS_MAX`] slots of
//!   [`Hint::BYTES`];
//! - [`ABOVE_MAX`] slots for the rows of history above the screen, of
//!   [`Row::slot_bytes`], of which the frame's [`Extras`] name how many
//!   are in use;
//! - one slot for each row of the screen, of [`Row::slot_bytes`].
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
//! - ADR-1310 D2: the rows above the screen that a frame holds.
//! - ADR-1002, section 7: the labels of link hints, each placed where its link first appears in the view.

use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};

use rustix::fs::{MemfdFlags, SealFlags};

use std::ops::Range;

use crate::sealed::{held, read_at};
use crate::wire::{In, Out};
use crate::{
    ABOVE_MAX, CELL_MAX, COLUMNS_MAX, Frame, HINTS_MAX, LABEL_BYTES_MAX, PICTURE_SIDE_MAX,
    PLACEMENTS_MAX, ROWS_MAX, Refusal, Rgb, Row,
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
    const EXTRAS_AT: u64 = Self::ABOVE_PLACEMENTS_AT + Self::TABLE;
    const HINTS_AT: u64 = Self::EXTRAS_AT + Extras::BYTES as u64;
    const ABOVE_AT: u64 = Self::HINTS_AT + HINTS_MAX as u64 * Hint::BYTES as u64;

    fn slot(&self) -> u64 {
        u64::try_from(Row::slot_bytes(self.cols)).unwrap_or(u64::MAX)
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
        let row = r.i32("placement row")?;
        if !(ROW_ABOVE_MIN..i32::from(ROWS_MAX)).contains(&row) {
            return Err(Refusal::Field("placement row"));
        }
        let col = r.u16_in(0, COLUMNS_MAX - 1, "placement column")?;
        let cols = r.u16_in(1, u16::MAX, "placement columns")?;
        let rows = r.u16_in(1, u16::MAX, "placement rows")?;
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
        let drawn_width = r.u32_in(0, DRAWN_MAX, "drawn size")?;
        let drawn_height = r.u32_in(0, DRAWN_MAX, "drawn size")?;
        let cell_width = r.u32_in(1, CELL_MAX, "cell width")?;
        let cell_height = r.u32_in(1, CELL_MAX, "cell height")?;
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

/// What a frame holds beside the screen's rows, in the screen file's
/// area of its own, which the session process writes before it sends the
/// frame: the rows of history above the screen, their placements, and the
/// labels of link hints. Its 12 bytes are the rows above (a `u16`), the
/// span of them that changed (two `u16`s), their placements (a `u16`), the
/// labels (a `u16`), and two zero bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Extras {
    /// How many rows above the screen the frame holds, 0 to
    /// [`ABOVE_MAX`], top to bottom from the area's first slot.
    pub above: u16,
    /// The rows above that changed since the last frame, inside `above`.
    pub above_changed: Range<u16>,
    /// How many placements the table of the rows above holds, 0 to
    /// [`PLACEMENTS_MAX`].
    pub above_placements: u16,
    /// How many labels of link hints the frame holds, 0 to
    /// [`HINTS_MAX`]; 0 while link hints are off.
    pub hints: u16,
}

impl Extras {
    /// The bytes the area takes.
    pub const BYTES: usize = 12;

    /// The area's bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut o = Out::plain(Self::BYTES);
        o.u16(self.above);
        o.u16(self.above_changed.start);
        o.u16(self.above_changed.end);
        o.u16(self.above_placements);
        o.u16(self.hints);
        o.u16(0);
        o.bytes
    }

    /// The area in `bytes`, exactly [`Extras::BYTES`] of them, once every
    /// field is checked.
    pub fn decode(bytes: &[u8]) -> Result<Extras, Refusal> {
        if bytes.len() != Self::BYTES {
            return Err(Refusal::Size(bytes.len()));
        }
        let mut r = In::plain(bytes);
        let above = r.u16_in(0, ABOVE_MAX, "rows above")?;
        // the span lies inside the rows above, so its end bounds its start
        let first = r.u16("rows above changed")?;
        let end = r.u16_in(first, above, "rows above changed")?;
        let extras = Extras {
            above,
            above_changed: first..end,
            above_placements: r.u16_in(0, PLACEMENTS_MAX, "placements above")?,
            hints: r.u16_in(0, HINTS_MAX, "link hints")?,
        };
        r.end(extras)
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
        let link = r.u16("hint's link")?;
        let col = r.u16_in(0, layout.cols.saturating_sub(1), "hint's column")?;
        let row = r.u16_in(0, layout.rows.saturating_sub(1), "hint's row")?;
        let shown = r.bool("hint shown")?;
        let len = usize::from(r.u8("hint's label")?);
        if !(1..=LABEL_BYTES_MAX).contains(&len) {
            return Err(Refusal::Field("hint's label"));
        }
        let letters = r.take(len, "hint's label")?;
        if !letters.iter().all(u8::is_ascii_lowercase) {
            return Err(Refusal::Field("hint's label"));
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
    /// checked. The frame must fit the file's layout.
    pub fn rows(&self, frame: &Frame) -> Result<Vec<Row>, Refusal> {
        if !frame.fits(&self.layout) {
            return Err(Refusal::Field("frame"));
        }
        self.rows_at(self.layout.row_at(frame.first), frame.first..frame.end)
    }

    /// The frame's [`Extras`], copied out of the file and then checked.
    pub fn extras(&self) -> Result<Extras, Refusal> {
        let mut bytes = [0u8; Extras::BYTES];
        read_at(&self.file, &mut bytes, Layout::EXTRAS_AT)?;
        Extras::decode(&bytes)
    }

    /// The rows above the screen that changed, as `extras` names them,
    /// copied out of the file and then checked.
    pub fn rows_above(&self, extras: &Extras) -> Result<Vec<Row>, Refusal> {
        let changed = &extras.above_changed;
        if changed.start > changed.end || changed.end > extras.above || extras.above > ABOVE_MAX {
            return Err(Refusal::Field("rows above changed"));
        }
        self.rows_at(self.layout.above_at(changed.start), changed.clone())
    }

    /// The rows `rows` of the area that starts at `at`, copied out of the
    /// file with one read and then checked, each against the layout.
    fn rows_at(&self, at: u64, rows: Range<u16>) -> Result<Vec<Row>, Refusal> {
        let slot = Row::slot_bytes(self.layout.cols);
        let count = usize::from(rows.end.saturating_sub(rows.start));
        let mut bytes = vec![0u8; slot.saturating_mul(count)];
        read_at(&self.file, &mut bytes, at)?;
        bytes
            .chunks(slot.max(1))
            .map(|record| {
                let row = Row::decode(record, self.layout.cols)?;
                // an order's paragraph lies among the screen's rows
                match &row.order {
                    Some(o) if o.paragraph.end > self.layout.rows => {
                        Err(Refusal::Field("order's paragraph"))
                    }
                    _ => Ok(row),
                }
            })
            .collect()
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

    /// The placements on the rows above the screen, as many as `extras`
    /// names, copied out of the file and then checked, each against
    /// `picture` as [`Placement::decode`] says.
    pub fn placements_above(
        &self,
        extras: &Extras,
        picture: impl Fn(u32) -> Option<(u32, u32)>,
    ) -> Result<Vec<Placement>, Refusal> {
        self.placements_at(
            Layout::ABOVE_PLACEMENTS_AT,
            extras.above_placements,
            "placements above",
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

    /// The labels of link hints, as many as `extras` names, copied out of
    /// the file and then checked, each against the file's layout.
    pub fn hints(&self, extras: &Extras) -> Result<Vec<Hint>, Refusal> {
        if extras.hints > HINTS_MAX {
            return Err(Refusal::Field("link hints"));
        }
        let mut bytes = vec![0u8; Hint::BYTES.saturating_mul(usize::from(extras.hints))];
        read_at(&self.file, &mut bytes, Layout::HINTS_AT)?;
        bytes
            .chunks(Hint::BYTES)
            .map(|record| Hint::decode(record, &self.layout))
            .collect()
    }
}

/// The session process's side of a screen file: the file it makes for
/// one layout, and the writes of a frame's parts.
#[derive(Debug)]
pub struct ScreenWriter {
    file: OwnedFd,
    layout: Layout,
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
        Ok(ScreenWriter { file, layout })
    }

    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// Writes `row` into the slot of row `index`. A row past the layout's
    /// rows, or one with more cells or order entries than the layout's
    /// columns, is not written.
    pub fn write_row(&self, index: u16, row: &Row) -> io::Result<()> {
        self.write_slot(index < self.layout.rows, row, self.layout.row_at(index))
    }

    /// Writes `row` into the slot of row `index` above the screen, counted
    /// from the top of the rows the frame holds above it. A row past
    /// [`ABOVE_MAX`], or one with more cells or order entries than the
    /// layout's columns, is not written.
    pub fn write_row_above(&self, index: u16, row: &Row) -> io::Result<()> {
        self.write_slot(index < ABOVE_MAX, row, self.layout.above_at(index))
    }

    /// Writes `row`'s record at `at` when its slot is in the file (`in_file`)
    /// and its cells and order fit the layout's columns, so the record fits
    /// its slot.
    fn write_slot(&self, in_file: bool, row: &Row, at: u64) -> io::Result<()> {
        let cols = usize::from(self.layout.cols);
        let entries = row.order.as_ref().map_or(0, |o| o.visual.len());
        let fits = in_file && row.cells.len() <= cols && entries <= cols;
        let record = row.encode().filter(|_| fits).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "the row does not fit the screen file",
            )
        })?;
        self.write_at(&record, at)
    }

    /// Writes the frame's [`Extras`].
    pub fn write_extras(&self, extras: &Extras) -> io::Result<()> {
        self.write_at(&extras.encode(), Layout::EXTRAS_AT)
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
    /// the count written is what the frame's [`Extras`] name.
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
    /// what the frame's [`Extras`] name.
    pub fn write_hints(&self, hints: &[Hint]) -> io::Result<u16> {
        self.write_table(hints, HINTS_MAX, Layout::HINTS_AT, Hint::encode)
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
