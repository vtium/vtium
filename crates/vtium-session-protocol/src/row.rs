//! One row of a console's screen as it crosses in the screen file: its
//! cells, the styles and links its cells name, its fill, its sized runs,
//! the order it is drawn in, and the arena of its grapheme clusters, with
//! the checks the compositor makes before it draws the row.
//!
//! A row holds the cells of its line, at most as many as the screen's
//! columns. A line of the scrollback, above the screen or on it while the
//! view is scrolled back, is trimmed of its empty end and may hold fewer.
//! The row draws its fill past its cells.
//!
//! A row's record starts with 28 bytes: the cells (a `u16`), the styles
//! (a `u16`), the links (a `u16`), the line's size (a `u8`: 0 single,
//! 1 double width, 2 the top half of double height, 3 its bottom half),
//! whether the row wraps into the next (a `u8`), the arena's bytes (a
//! `u32`), the selected columns as a start and an end (two `u16`s), the
//! sized runs (a `u16`), the order's entries (a `u16`), the order's flags
//! (a `u8`) and a zero byte, the order's paragraph as a first and an end
//! row (two `u16`s), and the fill's style (a `u16`). Then come the cells,
//! 8 bytes each: the content word, the style's number and the link's
//! number. Then the styles, 16 bytes each, the links' numbers, 2 bytes
//! each, the sized runs, 6 bytes each, the order's entries, 2 bytes each,
//! and the arena.
//!
//! The content word keeps vtium-term's layout: bits 0 to 20 hold a
//! codepoint, or a cluster's offset in the arena when bit 21 is set, bits
//! 22 and 23 hold the width, and bit 24 marks a cell of a sized run, set
//! exactly on the cells the row's runs cover. Bits 25 to 31 are zero. In
//! the arena, each cluster is a length byte and 1 to [`CLUSTER_MAX`]
//! codepoints in UTF-8. The first cell of a sized run holds the run's
//! text, whole grapheme clusters within the same bound.
//!
//! A sized run's entry keeps vtium-term's layout of its run table: the
//! run's first column (a `u16`), then 27 bits of a `u32`. They hold the
//! run's columns in 6 bits, the run's row this line holds in 3, and
//! OSC 66's keys s, w, n, d, v and h in 3, 3, 4, 4, 2 and 2 bits. Bits 27
//! to 31 are zero.
//!
//! A row drawn in another order than it was written has one entry for
//! each column it shows, from the left. Each entry holds the logical
//! column drawn there in bits 0 to 12, and in bits 13 to 15 what that
//! logical column resolves to: right to left, joined to the letter read
//! before it, and joined to the letter read after it. The order's flags
//! say that the paragraph runs right to left (bit 0) and that mode 2500
//! mirrors its box drawing (bit 1). A row drawn in logical order has no
//! entries, and its flags and paragraph are zero.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": each line fits the grid the compositor set, and each cluster stays within its bound.
//! - ADR-1400 D4, the note of 2026-12-02 on the protocol's bounds, and its later note: a row's arena holds at most 129 bytes for each of its cells.
//! - ADR-1308 D3, "The text's bound": a run's text keeps whole grapheme clusters, at most 32 codepoints, in the first cell of each row of the run.
//! - ADR-1400 D4, the note of 2026-12-02 on what the protocol does not carry yet: each right-to-left row's order crosses with the row, and the compositor checks that it is a permutation of the row's cells.
//! - ADR-1308 D2 and D3: OSC 66's keys and their ranges, and a line's run table.
//! - ADR-1004 D8: the order each row is drawn in, built with the frame.

use std::ops::Range;

use crate::wire::{In, Out};
use crate::words;
use crate::{ARENA_BYTES_PER_CELL, CLUSTER_MAX, COLUMNS_MAX, ROWS_MAX, Refusal, Style};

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
    /// The cell is one of the cells of a sized run, as vtium-term marks
    /// it. A run of the row covers exactly the cells marked.
    pub run: bool,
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

impl LineSize {
    /// The columns a row of this size shows on a screen `cols` wide: all
    /// of them at single size, and half of them, at least one, on a row
    /// of double size, as vtium-term counts them.
    pub fn shown(self, cols: u16) -> u16 {
        match self {
            LineSize::Single => cols,
            _ => (cols / 2).max(1),
        }
    }
}

/// One row's share of a sized run: the block of cells that one OSC 66
/// sequence writes, with the keys it was written with, as vtium-term's run
/// table holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SizedRun {
    /// The run's first column.
    pub col: u16,
    /// The columns the run takes, 1 to 49.
    pub cols: u8,
    /// Which row of the run the row holds, 0 for its top, below `scale`.
    pub row: u8,
    /// `s`, 1 to 7.
    pub scale: u8,
    /// `w`, 0 to 7.
    pub width: u8,
    /// `n`, 0 to 15.
    pub numerator: u8,
    /// `d`, 0 to 15: 0, or above the numerator.
    pub denominator: u8,
    /// `v`, 0 to 2.
    pub vertical: u8,
    /// `h`, 0 to 2.
    pub horizontal: u8,
}

impl SizedRun {
    /// The bytes one run takes in a row.
    const BYTES: usize = 6;

    /// The most columns one run takes: 7 rows high and 7 cells wide.
    const COLUMNS_MAX: u8 = 49;

    /// The bit each packed field starts at and its width in bits, in the
    /// order of [`SizedRun::fields`], as vtium-term packs them.
    const FIELDS: [(u32, u32); 8] = [
        (0, 6),
        (6, 3),
        (9, 3),
        (12, 3),
        (15, 4),
        (19, 4),
        (23, 2),
        (25, 2),
    ];

    fn fields(&self) -> [u8; 8] {
        [
            self.cols,
            self.row,
            self.scale,
            self.width,
            self.numerator,
            self.denominator,
            self.vertical,
            self.horizontal,
        ]
    }

    fn write(&self, o: &mut Out) {
        let mut bits = 0u32;
        for ((shift, width), value) in Self::FIELDS.into_iter().zip(self.fields()) {
            let max = (1u32 << width).saturating_sub(1);
            bits |= (u32::from(value) & max) << shift;
        }
        o.u16(self.col);
        o.u32(bits);
    }

    fn read(r: &mut In<'_>) -> Result<SizedRun, Refusal> {
        const FIELD: &str = words::SIZED_RUN;
        let col = r.u16(FIELD)?;
        let bits = r.u32(FIELD)?;
        if bits >> 27 != 0 {
            return Err(Refusal::Field(FIELD));
        }
        let [
            cols,
            row,
            scale,
            width,
            numerator,
            denominator,
            vertical,
            horizontal,
        ] = Self::FIELDS.map(|(shift, width)| {
            let max = (1u32 << width).saturating_sub(1);
            u8::try_from((bits >> shift) & max).unwrap_or(u8::MAX)
        });
        let run = SizedRun {
            col,
            cols,
            row,
            scale,
            width,
            numerator,
            denominator,
            vertical,
            horizontal,
        };
        // the width and the numerator take every value their bits hold,
        // and the scale every value but 0, which the row below it rules out
        let fits = (1..=Self::COLUMNS_MAX).contains(&cols)
            && row < scale
            && (denominator == 0 || denominator > numerator)
            && vertical <= 2
            && horizontal <= 2;
        fits.then_some(run).ok_or(Refusal::Field(FIELD))
    }

    /// The columns the run takes.
    fn span(&self) -> Range<u32> {
        let start = u32::from(self.col);
        start..start.saturating_add(u32::from(self.cols))
    }
}

/// The order a row is drawn in, when it is not the order the program
/// wrote it in, as vtium-term's frame builds it for a right-to-left or
/// joining paragraph.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowOrder {
    /// The logical column drawn at each visual column, from the left: a
    /// permutation of the columns the row shows.
    pub visual: Vec<u16>,
    /// What each logical column resolves to: [`RowOrder::RTL`],
    /// [`RowOrder::JOINS_BEFORE`] and [`RowOrder::JOINS_AFTER`].
    pub marks: Vec<u8>,
    /// The paragraph runs right to left.
    pub rtl: bool,
    /// Mode 2500 is set on the paragraph.
    pub box_mirror: bool,
    /// The view rows of the paragraph, which change together.
    pub paragraph: Range<u16>,
}

impl RowOrder {
    /// The logical column resolves right to left.
    pub const RTL: u8 = 1 << 0;
    /// The logical column joins the letter read before it.
    pub const JOINS_BEFORE: u8 = 1 << 1;
    /// The logical column joins the letter read after it.
    pub const JOINS_AFTER: u8 = 1 << 2;

    /// The bits of an entry that hold its logical column.
    const COLUMN: u16 = (1 << 13) - 1;
    const MARKS_SHIFT: u16 = 13;
}

/// One row of the screen, or of the scrollback above it, as the screen
/// file carries it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    /// At most as many as the screen's columns.
    pub cells: Vec<Cell>,
    /// At most one more than the cells, for the fill.
    pub styles: Vec<Style>,
    /// Each link's number in the session's link store, at most as many as
    /// the cells.
    pub links: Vec<u16>,
    /// The row's shares of sized runs, ordered by column, apart and inside
    /// the row, so at most as many as the cells.
    pub runs: Vec<SizedRun>,
    /// The order the row is drawn in, or `None` for logical order.
    pub order: Option<RowOrder>,
    /// The clusters, at most [`ARENA_BYTES_PER_CELL`] bytes for each cell.
    pub arena: Vec<u8>,
    /// The style of the columns past the cells: 0 for the default style,
    /// or 1 to the row's styles, naming the style at one less.
    pub fill: u16,
    pub size: LineSize,
    /// The row wraps into the next.
    pub wrapped: bool,
    /// The selected columns, within the screen's columns.
    pub selection: Range<u16>,
}

const HEADER: usize = 28;
const CELL: usize = 8;
const LINK: usize = 2;
const ORDER: usize = 2;

const VALUE: u32 = (1 << 21) - 1;
const CLUSTER: u32 = 1 << 21;
const WIDTH_SHIFT: u32 = 22;
const RUN: u32 = 1 << 24;

const ORDER_RTL: u8 = 1 << 0;
const ORDER_BOX_MIRROR: u8 = 1 << 1;

impl Row {
    /// The bytes a row's slot in the screen file takes for a screen of
    /// `cols` columns: room for the record of the largest row, whose
    /// style table holds one style for each cell and one for the fill.
    pub fn slot_bytes(cols: u16) -> usize {
        let per_cell = CELL + Style::BYTES + LINK + SizedRun::BYTES + ORDER + ARENA_BYTES_PER_CELL;
        (HEADER + Style::BYTES).saturating_add(usize::from(cols).saturating_mul(per_cell))
    }

    /// The cluster at `offset` in the arena, once [`Row::decode`] has
    /// checked it.
    pub fn cluster(&self, offset: u32) -> Option<&str> {
        cluster_at(&self.arena, offset).ok()
    }

    /// The bytes of the row's record: its header, its cells, its tables
    /// and its arena, with nothing past them.
    pub(crate) fn record_bytes(&self) -> usize {
        let entries = self.order.as_ref().map_or(0, |o| o.visual.len());
        let tables = [
            self.cells.len().saturating_mul(CELL),
            self.styles.len().saturating_mul(Style::BYTES),
            self.links.len().saturating_mul(LINK),
            self.runs.len().saturating_mul(SizedRun::BYTES),
            entries.saturating_mul(ORDER),
            self.arena.len(),
        ];
        tables.into_iter().fold(HEADER, usize::saturating_add)
    }

    /// The row's record, or `None` when its tables are larger than its
    /// cells allow, or it has more cells or order entries than a screen
    /// has columns, so the record would not fit the slot of the widest
    /// screen. A writer checks the row's cells and entries against its
    /// own screen's columns.
    pub fn encode(&self) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        self.encode_into(&mut bytes).then_some(bytes)
    }

    /// Appends the row's record to `bytes`, as [`Row::encode`] gives it,
    /// or appends nothing and gives false where that gives `None`.
    pub fn encode_into(&self, bytes: &mut Vec<u8>) -> bool {
        let cells = self.cells.len();
        let order = self.order.as_ref();
        let entries = order.map_or(0, |o| o.visual.len());
        let fits = cells <= usize::from(COLUMNS_MAX)
            && self.styles.len() <= cells.saturating_add(1)
            && self.links.len() <= cells
            && self.runs.len() <= cells
            && entries <= usize::from(COLUMNS_MAX)
            && self.arena.len() <= cells.saturating_mul(ARENA_BYTES_PER_CELL);
        if !fits {
            return false;
        }
        let count = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
        let mut o = Out {
            bytes: std::mem::take(bytes),
        };
        o.bytes.reserve(self.record_bytes());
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
        o.u16(count(self.runs.len()));
        o.u16(count(entries));
        let flags = order.map_or(0, |o| {
            (if o.rtl { ORDER_RTL } else { 0 }) | (if o.box_mirror { ORDER_BOX_MIRROR } else { 0 })
        });
        o.u8(flags);
        o.u8(0);
        let paragraph = order.map_or(0..0, |o| o.paragraph.clone());
        o.u16(paragraph.start);
        o.u16(paragraph.end);
        o.u16(self.fill);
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
            let run = if cell.run { RUN } else { 0 };
            let [w0, w1, w2, w3] = (value | (width << WIDTH_SHIFT) | run).to_le_bytes();
            let [s0, s1] = cell.style.to_le_bytes();
            let [l0, l1] = cell.link.to_le_bytes();
            o.put(&[w0, w1, w2, w3, s0, s1, l0, l1]);
        }
        for style in &self.styles {
            style.write(&mut o);
        }
        for link in &self.links {
            o.u16(*link);
        }
        for run in &self.runs {
            run.write(&mut o);
        }
        if let Some(order) = order {
            for &logical in &order.visual {
                let marks = order.marks.get(usize::from(logical)).copied().unwrap_or(0);
                let marks = u16::from(marks & 0b111) << RowOrder::MARKS_SHIFT;
                o.u16((logical & RowOrder::COLUMN) | marks);
            }
        }
        o.put(&self.arena);
        *bytes = o.bytes;
        true
    }

    /// The row whose record starts `bytes`, for a screen of `cols`
    /// columns, once every field is checked: the row has at most `cols`
    /// cells, each cell's style and link and the fill's style are in its
    /// row's tables, each cluster lies inside the arena and holds 1 to
    /// [`CLUSTER_MAX`] codepoints of UTF-8, each wide cell has its tail
    /// beside it, and the selection lies inside the screen's columns.
    /// Each sized run lies inside the row, after the run before it, with
    /// its keys in their ranges, and covers exactly the cells marked as a
    /// run's. An order has one entry for each column the row shows on the
    /// screen, and its entries are a permutation of those columns. Bytes
    /// past the record are not read.
    pub fn decode(bytes: &[u8], cols: u16) -> Result<Row, Refusal> {
        Row::read(&mut In::plain(bytes), cols)
    }

    /// The row whose record `r` reads next, checked as [`Row::decode`]
    /// says, with `r` left just past the record.
    pub(crate) fn read(r: &mut In<'_>, cols: u16) -> Result<Row, Refusal> {
        let cells = r.u16_in(0, cols, words::ROWS_CELLS)?;
        let styles = r.u16_in(0, cells.saturating_add(1), words::ROWS_STYLES)?;
        let links = r.u16_in(0, cells, words::ROWS_LINKS)?;
        let size = match r.u8(words::LINE_SIZE)? {
            0 => LineSize::Single,
            1 => LineSize::DoubleWidth,
            2 => LineSize::DoubleTop,
            3 => LineSize::DoubleBottom,
            _ => return Err(Refusal::Field(words::LINE_SIZE)),
        };
        let wrapped = r.bool("wrapped")?;
        let per_cell = u32::try_from(ARENA_BYTES_PER_CELL).unwrap_or(u32::MAX);
        let arena_max = u32::from(cells).saturating_mul(per_cell);
        let arena = r.u32_in(0, arena_max, words::ROWS_ARENA)?;
        let start = r.u16_in(0, cols, words::SELECTION_START)?;
        let end = r.u16_in(start, cols, words::SELECTION_END)?;
        let runs = r.u16_in(0, cells, words::ROWS_RUNS)?;
        let entries = r.u16(words::ROWS_ORDER)?;
        // a screen of no columns shows none, whatever the row's size
        if entries != 0 && entries != size.shown(cols).min(cols) {
            return Err(Refusal::Field(words::ROWS_ORDER));
        }
        let flags = r.u8(words::ORDERS_FLAGS)?;
        if flags & !(ORDER_RTL | ORDER_BOX_MIRROR) != 0 || (entries == 0 && flags != 0) {
            return Err(Refusal::Field(words::ORDERS_FLAGS));
        }
        if r.u8(words::ORDERS_FLAGS)? != 0 {
            return Err(Refusal::Padding);
        }
        let first = r.u16_in(0, ROWS_MAX, words::ORDERS_PARAGRAPH)?;
        let last = r.u16_in(first, ROWS_MAX, words::ORDERS_PARAGRAPH)?;
        if entries == 0 && (first, last) != (0, 0) {
            return Err(Refusal::Field(words::ORDERS_PARAGRAPH));
        }
        let fill = r.u16_in(0, styles, words::ROWS_FILL)?;

        // the cells are read in one pass below, once the tables and the
        // arena they name are read
        let words = r.take(usize::from(cells).saturating_mul(CELL), "cell")?;
        let mut row_styles = Vec::with_capacity(usize::from(styles));
        for _ in 0..styles {
            row_styles.push(Style::read(r)?);
        }
        let row_links = r
            .take(usize::from(links).saturating_mul(LINK), "link")?
            .as_chunks::<LINK>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes(*b))
            .collect();
        let mut row_runs: Vec<SizedRun> = Vec::with_capacity(usize::from(runs));
        for _ in 0..runs {
            let run = SizedRun::read(r)?;
            let after = row_runs.last().map_or(0, |before| before.span().end);
            if u32::from(run.col) < after || run.span().end > u32::from(cells) {
                return Err(Refusal::Field(words::SIZED_RUN));
            }
            row_runs.push(run);
        }
        let order = match entries {
            0 => None,
            n => Some(read_order(r, n, flags, first..last)?),
        };
        let arena_bytes = usize::try_from(arena).map_err(|_| Refusal::Field(words::ROWS_ARENA))?;
        let row_arena = r.take(arena_bytes, words::ROWS_ARENA)?.to_vec();

        let mut row_cells = Vec::with_capacity(usize::from(cells));
        let mut covering = row_runs.iter().peekable();
        // the cell before is a wide cell, so this one must be its tail
        let mut tail_due = false;
        for (col, raw) in (0u32..).zip(words.as_chunks::<CELL>().0) {
            let [w0, w1, w2, w3, s0, s1, l0, l1] = *raw;
            let word = u32::from_le_bytes([w0, w1, w2, w3]);
            let style = u16::from_le_bytes([s0, s1]);
            let link = u16::from_le_bytes([l0, l1]);
            if word >> 25 != 0 {
                return Err(Refusal::Field("cell"));
            }
            // the runs lie apart in order, so the one that covers this
            // column, if any, is the first that does not end before it
            let run = !row_runs.is_empty() && {
                while covering.next_if(|r| r.span().end <= col).is_some() {}
                covering.peek().is_some_and(|r| r.span().contains(&col))
            };
            if (word & RUN != 0) != run {
                return Err(Refusal::Field(words::CELLS_RUN_MARK));
            }
            // a wide cell's tail follows it, and only it
            let width = (word >> WIDTH_SHIFT) & 0b11;
            if (width == 2) != tail_due {
                return Err(Refusal::Field(words::WIDE_CELL));
            }
            tail_due = width == 1;
            if style > styles {
                return Err(Refusal::Field(words::CELLS_STYLE));
            }
            if link > links {
                return Err(Refusal::Field(words::CELLS_LINK));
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
            row_cells.push(Cell {
                content,
                width: match width {
                    0 => Width::Narrow,
                    1 => Width::Wide,
                    2 => Width::WideTail,
                    _ => Width::Pad,
                },
                style,
                link,
                run,
            });
        }
        // nor does a row end on a wide cell without its tail
        if tail_due {
            return Err(Refusal::Field(words::WIDE_CELL));
        }
        Ok(Row {
            cells: row_cells,
            styles: row_styles,
            links: row_links,
            runs: row_runs,
            order,
            arena: row_arena,
            fill,
            size,
            wrapped,
            selection: start..end,
        })
    }
}

/// A row's order of `n` entries, once each entry is checked: every logical
/// column below `n`, and none twice, so the entries are a permutation of
/// the columns the row shows.
fn read_order(
    r: &mut In<'_>,
    n: u16,
    flags: u8,
    paragraph: Range<u16>,
) -> Result<RowOrder, Refusal> {
    let len = usize::from(n);
    let mut visual = Vec::with_capacity(len);
    let mut marks = vec![0u8; len];
    let mut seen = vec![false; len];
    for _ in 0..n {
        let entry = r.u16(words::ROWS_ORDER)?;
        let logical = entry & RowOrder::COLUMN;
        let slot = seen
            .get_mut(usize::from(logical))
            .filter(|seen| !**seen)
            .ok_or(Refusal::Field(words::ROWS_ORDER))?;
        *slot = true;
        if let Some(m) = marks.get_mut(usize::from(logical)) {
            *m = u8::try_from(entry >> RowOrder::MARKS_SHIFT).unwrap_or(0);
        }
        visual.push(logical);
    }
    Ok(RowOrder {
        visual,
        marks,
        rtl: flags & ORDER_RTL != 0,
        box_mirror: flags & ORDER_BOX_MIRROR != 0,
        paragraph,
    })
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
