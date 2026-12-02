//! One row of a console's screen as it crosses in the screen file: its
//! cells, the styles and links its cells name, and the arena of its
//! grapheme clusters, with the checks the compositor makes before it
//! draws the row.
//!
//! A row's record starts with 16 bytes: the cells (a `u16`), the styles
//! (a `u16`), the links (a `u16`), the line's size (a `u8`: 0 single,
//! 1 double width, 2 the top half of double height, 3 its bottom half),
//! whether the row wraps into the next (a `u8`), the arena's bytes (a
//! `u32`), and the selected columns as a start and an end (two `u16`s).
//! Then come the cells, 8 bytes each: the content word, the style's
//! number and the link's number. Then the styles, 16 bytes each, the
//! links' numbers, 2 bytes each, and the arena.
//!
//! The content word keeps vtium-term's layout: bits 0 to 20 hold a
//! codepoint, or a cluster's offset in the arena when bit 21 is set, and
//! bits 22 and 23 hold the width. Bits 24 to 31 are zero. In the arena,
//! each cluster is a length byte and its codepoints in UTF-8.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": each line fits the grid the compositor set, and each cluster stays within its bound.

use std::ops::Range;

use crate::wire::{In, Out};
use crate::{ARENA_BYTES_PER_CELL, CLUSTER_MAX, COLUMNS_MAX, Refusal, Style};

/// How many columns a cell's content takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Width {
    /// One column.
    #[default]
    Narrow,
    /// The first of two columns; the next cell is its tail.
    Wide,
    /// The second column of a wide cell.
    WideTail,
    /// The last column of a wrapped row, left empty where a wide
    /// character did not fit.
    Pad,
}

/// What a cell shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Content {
    /// Nothing written, or erased.
    #[default]
    Empty,
    /// One codepoint.
    Char(char),
    /// A cluster at this offset in the row's arena.
    Cluster(u32),
}

/// One cell of a row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub content: Content,
    pub width: Width,
    /// 0 for the default style, or 1 to the row's styles, naming the
    /// style at one less.
    pub style: u16,
    /// 0 for no link, or 1 to the row's links, naming the link at one
    /// less.
    pub link: u16,
}

/// A line's size, DECDWL and DECDHL.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineSize {
    #[default]
    Single,
    DoubleWidth,
    DoubleTop,
    DoubleBottom,
}

/// One row of the screen, as the screen file carries it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    /// Exactly as many as the screen's columns.
    pub cells: Vec<Cell>,
    /// At most as many as the cells.
    pub styles: Vec<Style>,
    /// Each link's number in the session's link store, at most as many as
    /// the cells.
    pub links: Vec<u16>,
    /// The clusters, at most [`ARENA_BYTES_PER_CELL`] bytes for each cell.
    pub arena: Vec<u8>,
    pub size: LineSize,
    /// The row wraps into the next.
    pub wrapped: bool,
    /// The selected columns, within the cells.
    pub selection: Range<u16>,
}

const HEADER: usize = 16;
const CELL: usize = 8;
const LINK: usize = 2;

const VALUE: u32 = (1 << 21) - 1;
const CLUSTER: u32 = 1 << 21;
const WIDTH_SHIFT: u32 = 22;

impl Row {
    /// The bytes a row's slot in the screen file takes for a screen of
    /// `cols` columns: room for the record of the largest row.
    pub fn slot_bytes(cols: u16) -> usize {
        let per_cell = CELL + Style::BYTES + LINK + ARENA_BYTES_PER_CELL;
        HEADER.saturating_add(usize::from(cols).saturating_mul(per_cell))
    }

    /// The cluster at `offset` in the arena, once [`Row::decode`] has
    /// checked it.
    pub fn cluster(&self, offset: u32) -> Option<&str> {
        cluster_at(&self.arena, offset).ok()
    }

    /// The row's record, or `None` when its tables are larger than its
    /// cells allow, or it has more cells than a screen, so the record
    /// would not fit its slot.
    pub fn encode(&self) -> Option<Vec<u8>> {
        let cells = self.cells.len();
        let fits = cells <= usize::from(COLUMNS_MAX)
            && self.styles.len() <= cells
            && self.links.len() <= cells
            && self.arena.len() <= cells.saturating_mul(ARENA_BYTES_PER_CELL);
        if !fits {
            return None;
        }
        let count = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
        let mut o = Out::plain(Row::slot_bytes(count(cells)));
        o.u16(count(cells));
        o.u16(count(self.styles.len()));
        o.u16(count(self.links.len()));
        o.u8(match self.size {
            LineSize::Single => 0,
            LineSize::DoubleWidth => 1,
            LineSize::DoubleTop => 2,
            LineSize::DoubleBottom => 3,
        });
        o.bool(self.wrapped);
        o.u32(u32::try_from(self.arena.len()).unwrap_or(u32::MAX));
        o.u16(self.selection.start);
        o.u16(self.selection.end);
        for cell in &self.cells {
            let width = match cell.width {
                Width::Narrow => 0,
                Width::Wide => 1,
                Width::WideTail => 2,
                Width::Pad => 3,
            };
            let value = match cell.content {
                Content::Empty => 0,
                Content::Char(c) => u32::from(c),
                Content::Cluster(offset) => CLUSTER | (offset & VALUE),
            };
            o.u32(value | (width << WIDTH_SHIFT));
            o.u16(cell.style);
            o.u16(cell.link);
        }
        for style in &self.styles {
            style.write(&mut o);
        }
        for link in &self.links {
            o.u16(*link);
        }
        o.put(&self.arena);
        Some(o.bytes)
    }

    /// The row whose record starts `bytes`, for a screen of `cols`
    /// columns, once every field is checked: the row has exactly `cols`
    /// cells, each cell's style and link are in its row's tables, each
    /// cluster lies inside the arena and holds 1 to [`CLUSTER_MAX`]
    /// codepoints of UTF-8, each wide cell has its tail beside it, and the
    /// selection lies inside the row. Bytes past the record are not read.
    pub fn decode(bytes: &[u8], cols: u16) -> Result<Row, Refusal> {
        let mut r = In::plain(bytes);
        let cells = r.u16("row's cells")?;
        if cells != cols {
            return Err(Refusal::Field("row's cells"));
        }
        let styles = r.u16_in(0, cells, "row's styles")?;
        let links = r.u16_in(0, cells, "row's links")?;
        let size = match r.u8("line size")? {
            0 => LineSize::Single,
            1 => LineSize::DoubleWidth,
            2 => LineSize::DoubleTop,
            3 => LineSize::DoubleBottom,
            _ => return Err(Refusal::Field("line size")),
        };
        let wrapped = r.bool("wrapped")?;
        let per_cell = u32::try_from(ARENA_BYTES_PER_CELL).unwrap_or(u32::MAX);
        let arena_max = u32::from(cells).saturating_mul(per_cell);
        let arena = r.u32_in(0, arena_max, "row's arena")?;
        let start = r.u16_in(0, cells, "selection start")?;
        let end = r.u16_in(start, cells, "selection end")?;

        let mut words = Vec::with_capacity(usize::from(cells));
        for _ in 0..cells {
            words.push((
                r.u32("cell")?,
                r.u16("cell's style")?,
                r.u16("cell's link")?,
            ));
        }
        let mut row_styles = Vec::with_capacity(usize::from(styles));
        for _ in 0..styles {
            row_styles.push(Style::read(&mut r)?);
        }
        let mut row_links = Vec::with_capacity(usize::from(links));
        for _ in 0..links {
            row_links.push(r.u16("link")?);
        }
        let arena_bytes = usize::try_from(arena).map_err(|_| Refusal::Field("row's arena"))?;
        let row_arena = r.take(arena_bytes, "row's arena")?.to_vec();

        let mut row_cells = Vec::with_capacity(words.len());
        for &(word, style, link) in &words {
            if word >> 24 != 0 {
                return Err(Refusal::Field("cell"));
            }
            let value = word & VALUE;
            let content = match (word & CLUSTER != 0, value) {
                (true, offset) => {
                    cluster_at(&row_arena, offset)?;
                    Content::Cluster(offset)
                }
                (false, 0) => Content::Empty,
                (false, c) => Content::Char(char::from_u32(c).ok_or(Refusal::Field("cell"))?),
            };
            let width = match (word >> WIDTH_SHIFT) & 0b11 {
                0 => Width::Narrow,
                1 => Width::Wide,
                2 => Width::WideTail,
                _ => Width::Pad,
            };
            if style > styles {
                return Err(Refusal::Field("cell's style"));
            }
            if link > links {
                return Err(Refusal::Field("cell's link"));
            }
            row_cells.push(Cell {
                content,
                width,
                style,
                link,
            });
        }
        let widths = row_cells.iter().map(|c| c.width);
        let next = row_cells
            .iter()
            .map(|c| Some(c.width))
            .skip(1)
            .chain([None]);
        let mut before = None;
        for (width, after) in widths.zip(next) {
            let paired = match width {
                Width::Wide => after == Some(Width::WideTail),
                Width::WideTail => before == Some(Width::Wide),
                Width::Narrow | Width::Pad => true,
            };
            if !paired {
                return Err(Refusal::Field("wide cell"));
            }
            before = Some(width);
        }
        Ok(Row {
            cells: row_cells,
            styles: row_styles,
            links: row_links,
            arena: row_arena,
            size,
            wrapped,
            selection: start..end,
        })
    }
}

/// The cluster at `offset` in `arena`: a length byte, then that many bytes
/// of UTF-8 inside the arena, holding 1 to [`CLUSTER_MAX`] codepoints.
fn cluster_at(arena: &[u8], offset: u32) -> Result<&str, Refusal> {
    let at = usize::try_from(offset).map_err(|_| Refusal::Field("cluster"))?;
    let len = usize::from(*arena.get(at).ok_or(Refusal::Field("cluster"))?);
    let start = at.saturating_add(1);
    let bytes = arena
        .get(start..start.saturating_add(len))
        .ok_or(Refusal::Field("cluster"))?;
    let text = std::str::from_utf8(bytes).map_err(|_| Refusal::Field("cluster"))?;
    match text.chars().count() {
        1..=CLUSTER_MAX => Ok(text),
        _ => Err(Refusal::Field("cluster")),
    }
}
