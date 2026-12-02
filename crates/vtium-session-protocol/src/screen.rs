//! The screen file: the memory file through which one console's screen
//! crosses from its session process to the compositor. The session
//! process makes the file, writes it and keeps writing it. The compositor
//! only reads it, copying out what each frame names before it checks it.
//!
//! The file has three areas, laid out by the screen's columns and rows
//! alone, so its size is known before it is read:
//!
//! - the palette, at the start, in [`Palette::BYTES`];
//! - the table of the pictures' placements, [`PLACEMENTS_MAX`] slots of
//!   [`Placement::BYTES`], of which a frame names how many are in use;
//! - one slot for each row, of [`Row::slot_bytes`].
//!
//! The session process seals the file against a change of size before it
//! sends it, so the compositor's reads never run past its end. It leaves
//! the file writable, since it writes each frame's rows into it.
//!
//! References:
//! - ADR-1400 D4, "The third slice's design": the memory file made once for each console's screen, the changed rows written into it, and the copy before the check.

use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};

use rustix::fs::{MemfdFlags, SealFlags};

use crate::sealed::{held, read_at};
use crate::wire::{In, Out};
use crate::{
    CELL_MAX, COLUMNS_MAX, Frame, PICTURE_SIDE_MAX, PLACEMENTS_MAX, ROWS_MAX, Refusal, Rgb, Row,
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

    fn rows_at() -> u64 {
        let table = u64::from(PLACEMENTS_MAX).saturating_mul(Placement::BYTES as u64);
        Self::PLACEMENTS_AT.saturating_add(table)
    }

    fn slot(&self) -> u64 {
        u64::try_from(Row::slot_bytes(self.cols)).unwrap_or(u64::MAX)
    }

    fn row_at(&self, row: u16) -> u64 {
        Self::rows_at().saturating_add(u64::from(row).saturating_mul(self.slot()))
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
        let slot = Row::slot_bytes(self.layout.cols);
        let count = usize::from(frame.end.saturating_sub(frame.first));
        let mut bytes = vec![0u8; slot.saturating_mul(count)];
        read_at(&self.file, &mut bytes, self.layout.row_at(frame.first))?;
        bytes
            .chunks(slot.max(1))
            .map(|record| Row::decode(record, self.layout.cols))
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
        if count > PLACEMENTS_MAX {
            return Err(Refusal::Field("placements"));
        }
        let mut bytes = vec![0u8; Placement::BYTES.saturating_mul(usize::from(count))];
        read_at(&self.file, &mut bytes, Layout::PLACEMENTS_AT)?;
        bytes
            .chunks(Placement::BYTES)
            .map(|record| Placement::decode(record, &picture))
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
    /// rows, or one that has not as many cells as the layout's columns,
    /// is not written.
    pub fn write_row(&self, index: u16, row: &Row) -> io::Result<()> {
        let fits = index < self.layout.rows && row.cells.len() == usize::from(self.layout.cols);
        let record = row.encode().filter(|_| fits).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "the row does not fit the screen file",
            )
        })?;
        self.write_at(&record, self.layout.row_at(index))
    }

    /// Writes the palette.
    pub fn write_palette(&self, palette: &Palette) -> io::Result<()> {
        self.write_at(&palette.encode(), 0)
    }

    /// Writes `placements` at the start of the table. At most
    /// [`PLACEMENTS_MAX`] are written, and the count written is what the
    /// frame names.
    pub fn write_placements(&self, placements: &[Placement]) -> io::Result<u16> {
        let shown = placements
            .get(..usize::from(PLACEMENTS_MAX))
            .unwrap_or(placements);
        let bytes: Vec<u8> = shown.iter().flat_map(Placement::encode).collect();
        self.write_at(&bytes, Layout::PLACEMENTS_AT)?;
        Ok(u16::try_from(shown.len()).unwrap_or(PLACEMENTS_MAX))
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
