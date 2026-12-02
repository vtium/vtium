//! The screen: the lines a program writes, the cursor, the margins and tab
//! stops, the alternate screen, the scrollback and the selection.
//!
//! The screen is what the terminal's dispatch drives: printing, cursor
//! movement, erasing, inserting and deleting, scrolling and resizing. The
//! modes that change how it behaves (insert, autowrap, origin, reverse
//! video, the cursor's visibility, the alternate screen, how printed text
//! is cut into cells) are plain accessors here; the mode table that maps
//! SM, RM and DECRQM onto them is the terminal's (vtium/vtium#12).
//!
//! Every change marks what it changed in the screen's [`Damage`], by the
//! rule `damage.rs` states, and [`Screen::frame`] gives a renderer the view
//! with each cell marked changed or not for it.
//!
//! The cursor's column may equal the screen's width: the next printed
//! character wraps first (the pending wrap). Every other position is
//! inside the screen. A pending wrap at a right margin before the screen's
//! last column leaves the cursor on the margin's column, and a flag holds
//! the wrap.
//!
//! The left and right margins (DECSLRM) are set only while mode 69
//! (DECLRMM) is set, and are the screen's first and last columns while it
//! is reset. With the top and bottom margins they bound the region the
//! scrolling and editing functions work in, as xterm's ctlseqs and the
//! VT510 manual define them; `edit.rs` and `print.rs` say how each function
//! honours them.
//!
//! A resize that changes the column count rewraps the main screen and its
//! scrollback (`reflow.rs`, ADR-1003); no line keeps a cell past the right
//! margin.

mod edit;
mod hints;
mod images;
mod links;
mod marks;
#[cfg(feature = "bidi")]
pub(crate) mod paragraph;
mod print;
mod rect;
pub(crate) mod reflow;
#[cfg(test)]
mod rows_beyond;
mod selection;

use core::ops::Range;

use crate::Cell;
use crate::bounds::{COLUMNS_MAX, ROWS_MAX, SB_MEMORY_MAX, SB_MEMORY_MIN};
use crate::damage::{Age, Damage};
use crate::frame::{Cursor, CursorShape, Frame};
use crate::line::{Line, LineFlags, LineId, LinkId};
use crate::links::LinkStore;
use crate::palette::Palette;
use crate::scrollback::{Scrollback, lines_bytes_max, sb_memory_held};
use crate::style::Style;
use crate::unicode::{ClusterWidth, Segmenter};

pub use edit::Erase;
use links::Hover;
pub(crate) use rect::{Extent, Rect};
use selection::Selection;

/// How printed text is cut into cells: mode 2027.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WidthMethod {
    /// Grapheme clusters by UAX #29, one cell or two each, a VS16 widening
    /// an emoji-style base (mode 2027 set).
    #[default]
    Unicode,
    /// Each codepoint of positive width starts a cell, as wcwidth counts
    /// it; a codepoint of no width joins the cell before (mode 2027 reset).
    Wcwidth,
}

/// The screen's flags, as the replay interface names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Flags {
    insert: bool,
    auto_wrap: bool,
    origin: bool,
    reverse: bool,
    cursor_hidden: bool,
    alternate: bool,
    /// Mode 2028: printed rows rewrap at a resize.
    reflow: bool,
    /// Mode 69, DECLRMM: DECSLRM may set left and right margins.
    lr_margins: bool,
}

impl Flags {
    /// After a reset: autowrap and reflow on, as the terminal's reset
    /// leaves them, and everything else off.
    const RESET: Self = Self {
        insert: false,
        auto_wrap: true,
        origin: false,
        reverse: false,
        cursor_hidden: false,
        alternate: false,
        reflow: true,
        lr_margins: false,
    };
}

/// The cluster the last print wrote, which the next print may join.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Segment {
    x: usize,
    y: usize,
    /// The cell as the print left it: anything else there now means the
    /// cluster is gone.
    cell: Cell,
    state: Segmenter,
}

/// What a frame asks to capture beyond the screen, for
/// [`Screen::frame_reaching`]: the rows it always holds on each side where
/// they exist, the rows drawn ahead and behind that it holds only while a
/// scroll can show them, and the age since which a move of the view
/// counts.
///
/// References:
/// - ADR-1310 D2, "What the capture holds under `scroll-pan`": the K+1
///   rows above always, and the spare rows only while the view is scrolled
///   back or the scroll record counted a move.
/// - ADR-1310 D6: the spare rows drawn ahead and behind, up to one screen.
/// - ADR-1310 D10, "A strip taller than a row": as many rows above as the
///   spare pixel lines above the grid show.
#[cfg(feature = "rows-beyond")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reach {
    /// The rows above the screen that the capture always holds where they
    /// exist: the overscan's K, or more where the spare pixel lines above
    /// the grid show more rows of the scrollback.
    pub above: usize,
    /// The rows below the screen that the capture always holds where they
    /// exist, which is only while the view is scrolled back.
    pub below: usize,
    /// The rows drawn ahead and behind on each side of the screen, counted
    /// from the screen's edge, as `above` and `below` are. The capture
    /// holds them only while the view is scrolled back, or when the scroll
    /// record counted a move of the view since `moved_since`. Each side
    /// then holds the larger of `spare` and its own count, not their sum.
    pub spare: usize,
    /// The age since which a move of the view counts: the oldest age among
    /// the displays that read the capture.
    pub moved_since: Age,
}

/// A terminal screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    cols: usize,
    rows: usize,
    /// The main and alternate screens' lines, each `cols` cells. Each holds
    /// at least `rows` lines: lines below the screen after it shrank keep
    /// their text and come back when it grows again.
    main: Vec<Line>,
    alt: Vec<Line>,
    flags: Flags,
    cursor_x: usize,
    cursor_y: usize,
    /// The scroll region, `top..=bottom`.
    top: usize,
    bottom: usize,
    /// The left and right margins, `left..=right`: the screen's first and
    /// last columns while DECLRMM is reset.
    left: usize,
    right: usize,
    /// A pending wrap at the right margin, which stands before the screen's
    /// last column: the cursor is on the margin's column, and the next
    /// printed character wraps first. Every cursor movement ends it.
    margin_wrap: bool,
    /// Whether OSC 66 has written a sized run on this screen since it was
    /// made. It never goes back to false, so while it is false no line of
    /// either screen or the scrollback holds a run, and the run checks of
    /// printing and editing stop at it without reading a line.
    ///
    /// References:
    /// - ADR-1009 D9: a line with no run pays no time for runs.
    sized_runs: bool,
    tabs: Vec<bool>,
    scrollback: Scrollback,
    /// While `sb-memory` follows the grid, the most it may be; `None` once
    /// [`set_scrollback_memory`](Self::set_scrollback_memory) fixes it.
    sb_memory_cap: Option<usize>,
    damage: Damage,
    pen: Style,
    /// The open OSC 8 link printed text takes.
    link: Option<LinkId>,
    /// The links the lines' link tables name, on both screens and in the
    /// scrollback.
    links: LinkStore,
    hover: Hover,
    next_id: u64,
    segment: Option<Segment>,
    /// The codepoint that started the last printed cell, which REP repeats.
    last_printed: Option<char>,
    width_method: WidthMethod,
    /// vtium.conf's `cluster-width`: what a cluster with a spacing mark or
    /// a virama conjunct takes while mode 2027 is set (ADR-1006 D8).
    cluster_width: ClusterWidth,
    selection: Selection,
    cursor_shape: CursorShape,
    cursor_blink: bool,
    /// DECSACE's extent for DECCARA and DECRARA.
    extent: Extent,
    /// The images and placements of both screens (ADR-1100).
    #[cfg(feature = "images")]
    images: vtium_image::Store,
    /// The current values of the paragraph properties, which each new row
    /// takes (ADR-1004 D2; `paragraph.rs`).
    #[cfg(feature = "bidi")]
    paragraph: LineFlags,
    /// The reach of the last capture its holder asked for, which sets how
    /// many rows of the scrollback above the screen a change of width
    /// rewraps at once; `None` until the holder tells it.
    #[cfg(feature = "rows-beyond")]
    reach: Option<Reach>,
}

impl Screen {
    /// A blank screen of `cols` by `rows`, each at least 1 and at most
    /// [`COLUMNS_MAX`] by [`ROWS_MAX`], whose scrollback may be set to at
    /// most `scrollback_cap` lines. The binary passes `sb_size_cap` for
    /// the machine, and the scrollback starts empty, holding no lines until
    /// [`set_scrollback_max`](Self::set_scrollback_max) sets `sb-size`.
    pub fn new(cols: usize, rows: usize, scrollback_cap: usize) -> Self {
        let cols = cols.clamp(1, COLUMNS_MAX);
        let rows = rows.clamp(1, ROWS_MAX);
        let mut screen = Self {
            cols,
            rows,
            main: Vec::with_capacity(rows),
            alt: Vec::with_capacity(rows),
            flags: Flags::RESET,
            cursor_x: 0,
            cursor_y: 0,
            top: 0,
            bottom: rows.saturating_sub(1),
            left: 0,
            right: cols.saturating_sub(1),
            margin_wrap: false,
            sized_runs: false,
            tabs: default_tabs(cols),
            scrollback: Scrollback::new(scrollback_cap),
            sb_memory_cap: Some(SB_MEMORY_MAX),
            damage: Damage::new(cols, rows),
            pen: Style::DEFAULT,
            link: None,
            links: LinkStore::default(),
            hover: Hover::default(),
            next_id: 0,
            segment: None,
            last_printed: None,
            width_method: WidthMethod::default(),
            cluster_width: ClusterWidth::default(),
            selection: Selection::default(),
            cursor_shape: CursorShape::default(),
            cursor_blink: true,
            extent: Extent::Stream,
            #[cfg(feature = "images")]
            images: vtium_image::Store::new(),
            #[cfg(feature = "bidi")]
            paragraph: LineFlags::empty(),
            #[cfg(feature = "rows-beyond")]
            reach: None,
        };
        for _ in 0..rows {
            let line = screen.new_line(cols, &Style::DEFAULT);
            screen.main.push(line);
            let line = screen.new_line(cols, &Style::DEFAULT);
            screen.alt.push(line);
        }
        screen.follow_grid();
        screen
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    /// The cursor's column and row. The column equals [`cols`](Self::cols)
    /// while a wrap is pending.
    pub fn cursor(&self) -> (usize, usize) {
        (self.cursor_x, self.cursor_y)
    }

    /// The scroll region's first and last rows (DECSTBM).
    pub fn margins(&self) -> (usize, usize) {
        (self.top, self.bottom)
    }

    /// The left and right margins' columns (DECSLRM): the screen's first
    /// and last while DECLRMM is reset.
    pub fn lr_margins(&self) -> (usize, usize) {
        (self.left, self.right)
    }

    /// Whether a pending wrap waits at a right margin that stands before
    /// the screen's last column, with the cursor on the margin's column.
    pub fn margin_wrap(&self) -> bool {
        self.margin_wrap
    }

    /// Mode 69, DECLRMM: DECSLRM may set left and right margins.
    pub fn lr_margin_mode(&self) -> bool {
        self.flags.lr_margins
    }

    /// Sets DECLRMM. Setting it returns every line to single size, as the
    /// VT510 manual's DECLRMM says (`single_size_all`). Resetting it
    /// returns the left and right margins to the screen's first and last
    /// columns, as xterm's `set_left_right_margin_mode` does; the cursor
    /// stays.
    pub fn set_lr_margin_mode(&mut self, on: bool) {
        self.flags.lr_margins = on;
        if on {
            self.single_size_all();
        } else {
            self.reset_lr_margins();
        }
    }

    /// The left and right margins become the screen's first and last
    /// columns.
    pub(super) fn reset_lr_margins(&mut self) {
        self.left = 0;
        self.right = self.cols.saturating_sub(1);
        self.margin_wrap = false;
    }

    /// DECSLRM, while DECLRMM is set: the left and right margins at
    /// columns `left` and `right`, counted from 1, 0 standing for an
    /// omitted parameter: the first column and the last. A right margin
    /// past the screen is its last column. Margins that leave fewer than
    /// two columns between them, or are inverted, are ignored, as xterm
    /// ignores them; otherwise the cursor goes home, the region's top left
    /// corner in origin mode (ctlseqs, DECSLRM; VT510 manual, DECSLRM).
    pub fn set_lr_margins(&mut self, left: usize, right: usize) {
        if !self.flags.lr_margins {
            return;
        }
        let left = left.max(1);
        let right = if right == 0 || right > self.cols {
            self.cols
        } else {
            right
        };
        if right <= left {
            return;
        }
        self.left = left.saturating_sub(1);
        self.right = right.saturating_sub(1);
        self.move_to(0, 0);
    }

    /// Whether the left and right margins are the screen's first and last
    /// columns, so whole lines move when the region scrolls.
    pub(crate) fn full_width(&self) -> bool {
        self.left == 0 && self.right.saturating_add(1) >= self.cols
    }

    /// Whether column `x` is inside the left and right margins. A pending
    /// wrap at the screen's width stands on the last column.
    pub(crate) fn in_lr_margins(&self, x: usize) -> bool {
        let x = x.min(self.cols.saturating_sub(1));
        x >= self.left && x <= self.right
    }

    /// The last column the cursor at column `x` prints to before it wraps,
    /// and that CUF stops at: the right margin, or the screen's last
    /// column when `x` is past the right margin (xterm's `dotext` and
    /// `CursorForward`).
    pub(crate) fn right_edge(&self, x: usize) -> usize {
        if x > self.right {
            self.cols.saturating_sub(1)
        } else {
            self.right
        }
    }

    /// The line at `row` of the screen in use, main or alternate.
    pub fn line(&self, row: usize) -> Option<&Line> {
        self.active().get(row).filter(|_| row < self.rows)
    }

    /// The lines of the screen in use, top to bottom.
    pub fn lines(&self) -> &[Line] {
        self.active().get(..self.rows).unwrap_or_default()
    }

    /// The scrollback's rows at the current width, oldest first. After a
    /// resize that changed the width, the oldest rows may still wait to be
    /// rewrapped, and are not among them until something reaches them.
    pub fn scrollback(&self) -> impl ExactSizeIterator<Item = &Line> + '_ {
        self.scrollback.lines()
    }

    /// Rewraps every scrollback row still waiting since the width changed:
    /// the scrollback then holds the rows rewrapping it all at the resize
    /// would have made.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn rewrap_scrollback(&mut self) {
        self.scrollback.rewrap_all();
        self.images_dropped();
    }

    /// The rows the scrollback holds, the rows still waiting to be
    /// rewrapped since the width changed counted at the current width.
    pub fn scrollback_lines(&self) -> usize {
        self.scrollback.total()
    }

    /// The most lines the scrollback keeps: as the host last set it, at
    /// most the cap the screen was made with.
    pub fn scrollback_max(&self) -> usize {
        self.scrollback.max()
    }

    /// How many lines the view is scrolled back: 0 shows the screen.
    pub fn scrolled_back(&self) -> usize {
        self.scrollback.offset()
    }

    /// The pen: the style printed text takes. SGR sets it
    /// (vtium/vtium#12).
    pub fn pen(&self) -> &Style {
        &self.pen
    }

    pub fn set_pen(&mut self, pen: Style) {
        self.pen = pen;
    }

    /// The hyperlink printed text takes: the link OSC 8 opened
    /// ([`set_hyperlink`](Self::set_hyperlink)).
    pub fn link(&self) -> Option<LinkId> {
        self.link
    }

    /// The style erased, inserted and scrolled-in cells take: the pen's
    /// background and nothing else of it (background color erase). SGR 7
    /// is not applied: the cell takes the background as set.
    fn blank_style(&self) -> Style {
        Style {
            bg: self.pen.bg,
            ..Style::DEFAULT
        }
    }

    /// IRM: printed text moves the rest of the line right.
    pub fn insert_mode(&self) -> bool {
        self.flags.insert
    }

    pub fn set_insert_mode(&mut self, on: bool) {
        self.flags.insert = on;
    }

    /// DECAWM: printing past the last column wraps to the next line.
    pub fn auto_wrap(&self) -> bool {
        self.flags.auto_wrap
    }

    pub fn set_auto_wrap(&mut self, on: bool) {
        self.flags.auto_wrap = on;
    }

    /// Mode 2028: rows printed while it is set rewrap at a resize.
    pub fn reflow(&self) -> bool {
        self.flags.reflow
    }

    /// Sets mode 2028, which marks the cursor's row from it.
    pub fn set_reflow(&mut self, on: bool) {
        self.flags.reflow = on;
        self.mark_reflow(self.cursor_y);
    }

    /// Marks row `y` as rewrapping at a resize or not, from mode 2028.
    fn mark_reflow(&mut self, y: usize) {
        let fixed = !self.flags.reflow;
        if let Some(line) = self.line_mut(y) {
            if fixed {
                line.flags_mut().insert(crate::LineFlags::FIXED);
            } else {
                line.flags_mut().remove(crate::LineFlags::FIXED);
            }
        }
    }

    /// DECOM: cursor addressing is relative to the scroll region.
    pub fn origin_mode(&self) -> bool {
        self.flags.origin
    }

    pub fn set_origin_mode(&mut self, on: bool) {
        self.flags.origin = on;
    }

    /// DECSCNM: the whole screen in reverse video.
    pub fn reverse_video(&self) -> bool {
        self.flags.reverse
    }

    /// Marks everything: a new palette recolors every cell.
    pub(crate) fn recolor(&mut self) {
        self.damage.mark_all();
    }

    /// Marks everything when it changes: every cell draws differently.
    pub fn set_reverse_video(&mut self, on: bool) {
        if self.flags.reverse != on {
            self.flags.reverse = on;
            self.damage.mark_all();
        }
    }

    /// DECTCEM.
    pub fn cursor_visible(&self) -> bool {
        !self.flags.cursor_hidden
    }

    pub fn set_cursor_visible(&mut self, on: bool) {
        self.flags.cursor_hidden = !on;
    }

    /// DECSCUSR's shape and blink.
    pub fn set_cursor_style(&mut self, shape: CursorShape, blink: bool) {
        self.cursor_shape = shape;
        self.cursor_blink = blink;
    }

    /// Whether the alternate screen is in use (modes 47, 1047, 1049).
    pub fn alternate(&self) -> bool {
        self.flags.alternate
    }

    /// Switches between the main and the alternate screen. Neither is
    /// cleared and the cursor stays: the modes that switch decide that.
    /// The open link ends, the selection goes, the view returns to the
    /// screen, and everything is marked.
    pub fn set_alternate(&mut self, on: bool) {
        if self.flags.alternate == on {
            return;
        }
        self.flags.alternate = on;
        self.images_alternate(on);
        self.segment = None;
        self.close_link();
        self.selection.reset();
        self.scrollback.reset_view();
        self.damage.mark_all();
        self.refresh_hover();
    }

    pub fn width_method(&self) -> WidthMethod {
        self.width_method
    }

    /// Sets how printed text is cut into cells (mode 2027). Text printed
    /// after the change starts a cell of its own.
    pub fn set_width_method(&mut self, method: WidthMethod) {
        self.width_method = method;
        self.segment = None;
    }

    /// vtium.conf's `cluster-width` (ADR-1006 D8).
    pub fn cluster_width(&self) -> ClusterWidth {
        self.cluster_width
    }

    /// Sets what a cluster with a spacing mark or a virama conjunct takes
    /// while mode 2027 is set: two cells under [`ClusterWidth::Double`],
    /// its first character's under [`ClusterWidth::Single`] (ADR-1006 D8).
    /// The host sets it when the terminal starts. Text already on the
    /// screen keeps its cells, and text printed after the change starts a
    /// cell of its own.
    pub fn set_cluster_width(&mut self, rule: ClusterWidth) {
        self.cluster_width = rule;
        self.segment = None;
    }

    /// Ends the cluster the last print wrote, so the next print starts a
    /// cell: a control character does this.
    pub fn break_cluster(&mut self) {
        self.segment = None;
    }

    /// Returns the screen to its state after creation, as RIS and DECSTR
    /// need it: the flags, the top and bottom margins, the main screen in
    /// use, no selection and the view on the screen. The text, the cursor,
    /// the pen, the tab stops, mode 69 (DECLRMM) and the left and right
    /// margins stay, since the VT510 manual's DECSTR table leaves out the
    /// last three; the terminal's reset clears and moves the text and the
    /// cursor, RIS calls `reset_tabs`, and the mode table resets mode 69,
    /// and with it the margins, on RIS only. Mode 2028 stays as well: the
    /// mode table sets it on RIS only.
    pub fn reset(&mut self) {
        if self.flags.alternate {
            self.images_alternate(false);
        }
        self.segment = None;
        self.last_printed = None;
        self.flags = Flags {
            reflow: self.flags.reflow,
            lr_margins: self.flags.lr_margins,
            ..Flags::RESET
        };
        self.top = 0;
        self.bottom = self.rows.saturating_sub(1);
        self.selection.reset();
        self.scrollback.reset_view();
        self.damage.mark_all();
    }

    /// Sets a tab stop every eighth column and clears the others, as RIS
    /// does. DECSTR keeps the tab stops, since the VT510 manual's table of
    /// what DECSTR resets leaves them out.
    pub fn reset_tabs(&mut self) {
        self.tabs = default_tabs(self.cols);
    }

    /// The age a display keeps after drawing a frame: changes after it are
    /// newer.
    pub fn checkpoint(&mut self) -> Age {
        self.damage.checkpoint()
    }

    pub fn damage(&self) -> &Damage {
        &self.damage
    }

    /// The view, as the display that last drew at `since` reads it: the
    /// screen, or the scrollback and the screen while scrolled back, with
    /// the cursor in the palette's cursor color, the selection, the
    /// hovered link, the overlay row and the labels of link hints.
    pub fn frame<'a>(&'a self, palette: &'a Palette, since: Age) -> Frame<'a> {
        let lines = self.view();
        let offset = self.scrollback.offset();
        let row = self.cursor_y.saturating_add(offset);
        let col = self.cursor_x.min(self.cols.saturating_sub(1));
        // the cursor stays on its logical cell and is drawn where that
        // cell is (ADR-1004 D9)
        #[cfg(feature = "bidi")]
        let order = self.order();
        #[cfg(feature = "bidi")]
        let drawn = order.row(row);
        let cursor = Cursor {
            row,
            #[cfg(feature = "bidi")]
            col: drawn.map_or(col, |r| r.visual_at(col)),
            #[cfg(not(feature = "bidi"))]
            col,
            visible: !self.flags.cursor_hidden && row < self.rows,
            shape: self.cursor_shape,
            blink: self.cursor_blink,
            color: palette.cursor(),
            #[cfg(feature = "bidi")]
            rtl: drawn.is_some_and(|r| r.rtl_at(col)),
        };
        let selected = self.selected_columns(&lines);
        #[cfg(all(feature = "images", feature = "bidi"))]
        let placements = self.placements_in(&order);
        #[cfg(all(feature = "images", not(feature = "bidi")))]
        let placements = self.placements();
        let frame = Frame::new(
            lines,
            &self.damage,
            palette,
            since,
            cursor,
            self.flags.reverse,
        )
        .with_selection(selected)
        .with_hover(self.hover.link, self.hover.overlay.zip(self.overlay_text()))
        .with_link_hints(&self.hover.hints, self.labelled_links());
        #[cfg(feature = "images")]
        let frame = frame.with_placements(placements);
        #[cfg(feature = "bidi")]
        let frame = frame.with_order(order);
        frame
    }

    /// The lines the view shows, top to bottom: from the scrollback while
    /// scrolled back, then the screen.
    fn view(&self) -> Vec<&Line> {
        let screen = self.lines().iter();
        self.scrollback
            .in_view()
            .chain(screen)
            .take(self.rows)
            .collect()
    }

    /// The view as [`frame`](Self::frame) gives it, with the rows beyond
    /// the screen that `reach` asks for, each with its line id, its cells
    /// and styles, its line size, its selection, the pictures on it, and in
    /// a build with the bidi feature its order.
    ///
    /// Each side holds one row past the farthest row asked for, because the
    /// renderer composes each row with the ink of the rows next to it. A
    /// side holds only rows that exist. Nothing lies above the oldest line
    /// of the scrollback or above the alternate screen, and nothing lies
    /// below the screen while the view shows the newest output. A change
    /// of width rewraps at once the newest ROWS_MAX + 1 rows of the
    /// scrollback above the rows the screen needs, so every row a side can
    /// hold exists at the screen's width; older rows may still wait to be
    /// rewrapped. A side asks for at most [`ROWS_MAX`] rows.
    ///
    /// References:
    /// - ADR-1310 D2, "The snapshot asks for them": which rows exist, and
    ///   that the capture counts its rows on each side.
    /// - ADR-1306: each row takes ink from the rows next to it, so the
    ///   capture holds one row more on each side.
    #[cfg(feature = "rows-beyond")]
    pub fn frame_reaching<'a>(
        &'a self,
        palette: &'a Palette,
        since: Age,
        reach: Reach,
    ) -> Frame<'a> {
        let (above, below) = self.rows_reached(reach);
        let top = self.view_place(0);
        let rows = self.view().len();
        let end = top.saturating_add(rows);
        let above = top.saturating_sub(above)..top;
        let below = end..end.saturating_add(below);
        let lines = |places: Range<usize>| -> Vec<&Line> {
            places.filter_map(|p| self.line_at(p)).collect()
        };
        let frame = self
            .frame(palette, since)
            .with_rows_beyond(lines(above.clone()), lines(below.clone()))
            .with_selection_beyond(
                self.selected_columns_at(above.clone()),
                self.selected_columns_at(below.clone()),
            );
        #[cfg(feature = "bidi")]
        let orders = |places: Range<usize>| -> Vec<Option<crate::order::RowOrder>> {
            places.map(|p| self.place_order(p)).collect()
        };
        #[cfg(feature = "bidi")]
        let (order_above, order_below) = (orders(above.clone()), orders(below.clone()));
        #[cfg(feature = "images")]
        let frame = {
            let captured = lines(above.start..below.end);
            #[cfg(feature = "bidi")]
            let order = {
                let screen = frame.order();
                let all = order_above
                    .iter()
                    .cloned()
                    .chain((0..rows).map(|y| screen.row(y).cloned()))
                    .chain(order_below.iter().cloned())
                    .collect();
                crate::order::Order::new(all)
            };
            frame.with_placements_beyond(self.placements_over(
                &captured,
                above.start,
                above.len(),
                #[cfg(feature = "bidi")]
                &order,
            ))
        };
        #[cfg(feature = "bidi")]
        let frame = frame.with_order_beyond(
            crate::order::Order::new(order_above),
            crate::order::Order::new(order_below),
        );
        frame
    }

    /// The holder of the frames tells the screen the reach it asks
    /// [`frame_reaching`](Self::frame_reaching) for. A change of width then
    /// rewraps at once only the rows of the scrollback above the screen
    /// that such a capture can hold, one row past the farthest it asks for
    /// on a side, instead of [`ROWS_MAX`] + 1 rows. A capture that asks for
    /// more than the reach told last may find fewer rows above the screen
    /// until the view moves, so the holder tells the reach before it takes
    /// the frame.
    ///
    /// References:
    /// - ADR-1310 D2, "What the capture holds under `scroll-pan`": the rows above that the capture always holds.
    #[cfg(feature = "rows-beyond")]
    pub fn set_reach(&mut self, reach: Reach) {
        self.reach = Some(reach);
    }

    /// How many rows of the scrollback above the screen a change of width
    /// rewraps at once for a capture: one past the farthest row the reach
    /// told last asks for on a side, or [`ROWS_MAX`] + 1 before the holder
    /// told one.
    #[cfg(feature = "rows-beyond")]
    pub(super) fn reach_margin(&self) -> usize {
        self.reach
            .map_or(ROWS_MAX, |r| {
                r.above.max(r.below).max(r.spare).min(ROWS_MAX)
            })
            .saturating_add(1)
    }

    /// How many rows [`frame_reaching`](Self::frame_reaching) captures
    /// above and below the screen for `reach`.
    #[cfg(feature = "rows-beyond")]
    pub fn rows_reached(&self, reach: Reach) -> (usize, usize) {
        if self.flags.alternate {
            return (0, 0);
        }
        let offset = self.scrollback.offset();
        let moved = self
            .damage
            .scrolled(reach.moved_since)
            .is_some_and(|n| n != 0);
        let spare = if offset > 0 || moved { reach.spare } else { 0 };
        // the rewrapped rows of the scrollback above the view's top row,
        // and the rows between the view's bottom and the screen's
        let exist_above = self.view_place(0);
        let side = |asked: usize, exist: usize| {
            if asked == 0 {
                return 0;
            }
            asked.min(ROWS_MAX).saturating_add(1).min(exist)
        };
        (
            side(reach.above.max(spare), exist_above),
            side(reach.below.max(spare), offset),
        )
    }

    /// Marks everything changed when a line that a frame can capture
    /// beyond the view matches `changed`: one of the ROWS_MAX + 1 lines
    /// above the view's top row, or, while the view is scrolled back, of
    /// those below its bottom row. A row beyond the screen keeps no damage
    /// of its own, and a display keeps its pixels by line id, so a change
    /// of look that reaches such a line, a hover or a label of link hints,
    /// has the whole frame read as drawn whole.
    ///
    /// References:
    /// - ADR-1310 D2, "What the capture holds under `scroll-pan`": a row
    ///   beyond the screen reads as changed only in a frame drawn whole.
    #[cfg(feature = "rows-beyond")]
    pub(super) fn mark_all_if_beyond(&mut self, changed: impl Fn(&Line) -> bool) {
        if self.flags.alternate {
            return;
        }
        let side = ROWS_MAX.saturating_add(1);
        let top = self.view_place(0);
        let end = top.saturating_add(self.rows);
        let below = end..end.saturating_add(side.min(self.scrollback.offset()));
        let beyond = (top.saturating_sub(side)..top)
            .chain(below)
            .filter_map(|p| self.line_at(p))
            .any(changed);
        if beyond {
            self.damage.mark_all();
        }
    }

    /// The line the view shows at row `y`.
    fn view_line(&self, y: usize) -> Option<&Line> {
        let screen = self.lines().iter();
        self.scrollback
            .in_view()
            .chain(screen)
            .take(self.rows)
            .nth(y)
    }

    /// Sets how many lines the scrollback keeps, at most the cap the screen
    /// was made with; the oldest lines past it go.
    pub fn set_scrollback_max(&mut self, lines: usize) {
        self.scrollback.set_max(lines);
        self.images_dropped();
        self.damage.mark_all();
    }

    /// Sets the most bytes the scrollback holds, `sb-memory`, which
    /// [`sb_memory`](crate::sb_memory) fences; the oldest lines past it go.
    /// A line that alone passes it does not enter. The budget stays fixed
    /// through every resize, as a configured `sb-memory` is.
    pub fn set_scrollback_memory(&mut self, bytes: usize) {
        self.sb_memory_cap = None;
        self.apply_scrollback_memory(bytes);
    }

    /// Makes `sb-memory` follow the grid, as it does when the configuration
    /// does not set it, and as a new screen starts: the budget is what the
    /// minspec peak leaves after the rest of the process, the rows the two
    /// screens hold at their worst and a full link store, never less than
    /// [`SB_MEMORY_DEFAULT`](crate::SB_MEMORY_DEFAULT), the value at the
    /// minspec grid, and at most `cap`. Each resize works it out again, and the oldest lines
    /// past a lower budget go.
    pub fn set_scrollback_memory_from_grid(&mut self, cap: usize) {
        self.sb_memory_cap = Some(cap);
        self.follow_grid();
    }

    /// The scrollback's budget for the grid, while it follows the grid.
    /// The rows priced are those the screens hold: each screen holds at
    /// least its rows, and keeps lines below them after it shrank.
    fn follow_grid(&mut self) {
        let Some(cap) = self.sb_memory_cap else {
            return;
        };
        let lines = self
            .main
            .len()
            .max(self.rows)
            .saturating_add(self.alt.len().max(self.rows));
        let screens = lines_bytes_max(self.cols, self.rows, lines);
        self.apply_scrollback_memory(sb_memory_held(screens).max(SB_MEMORY_MIN).min(cap));
    }

    fn apply_scrollback_memory(&mut self, bytes: usize) {
        self.scrollback.set_bytes_max(bytes);
        self.images_dropped();
        self.damage.mark_all();
    }

    /// The most bytes the scrollback holds, `sb-memory`: as set, or as the
    /// grid gives it while it follows the grid.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn scrollback_memory(&self) -> usize {
        self.scrollback.bytes_max()
    }

    /// The bytes the scrollback's lines hold: each line's struct and its
    /// heap, by capacity, counted against `sb-memory`.
    pub fn scrollback_bytes(&self) -> usize {
        self.scrollback.bytes()
    }

    /// The rows the scrollback has read to find its oldest logical line
    /// waiting to be rewrapped, as each drop past `sb-memory` does. Tests
    /// read it to check that a drop reads each row a bounded number of
    /// times.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn scrollback_rows_read(&self) -> usize {
        self.scrollback.rows_read()
    }

    /// Empties the scrollback (ED 3).
    pub fn clear_scrollback(&mut self) {
        self.images_clear_scrollback();
        self.scrollback.clear();
        self.damage.mark_all();
    }

    /// Scrolls the view `n` lines back into the scrollback. The scroll
    /// record counts the rows the view moved, down while it goes back and
    /// up while it goes forward, unless the move is one the record leaves
    /// out, which marks everything.
    pub fn scroll_view_up(&mut self, n: usize) {
        let was = (self.scrollback.offset(), self.scrollback.len());
        self.scrollback.view_up(n);
        self.view_moved(was);
        self.images_dropped();
        self.refresh_hover();
    }

    /// Scrolls the view `n` lines forward, towards the screen.
    pub fn scroll_view_down(&mut self, n: usize) {
        let was = (self.scrollback.offset(), self.scrollback.len());
        self.scrollback.view_down(n);
        self.view_moved(was);
        self.refresh_hover();
    }

    /// Returns the view to the screen.
    pub fn reset_view(&mut self) {
        if self.scrollback.offset() != 0 {
            let was = (self.scrollback.offset(), self.scrollback.len());
            self.scrollback.reset_view();
            self.view_moved(was);
            self.refresh_hover();
        }
    }

    /// Marks a move of the view through the scrollback, from the offset and
    /// the scrollback's length in `was`. Every line in view moved by the
    /// offset's change, so the scroll record counts it: down while the view
    /// goes back, up while it goes forward. Everything is marked instead
    /// when the record cannot state the move as every row moving by one
    /// count: the scrollback rewrapped lines as the view reached them, so
    /// lines changed as well as moved, the alternate screen is shown, or
    /// the screen is in a state that [`records_moves`](Self::records_moves)
    /// leaves out.
    fn view_moved(&mut self, was: (usize, usize)) {
        let now = self.scrollback.offset();
        if self.scrollback.len() != was.1 || self.flags.alternate || !self.records_moves() {
            self.damage.mark_all();
        } else if now > was.0 {
            self.damage.scroll_down(now.saturating_sub(was.0));
        } else {
            self.damage.scroll_up(was.0.saturating_sub(now));
        }
    }

    /// Whether a move of rows can go into the scroll record. It cannot
    /// while a selection, the link's overlay row or the labels of link
    /// hints are shown, since those stay where they are while the rows
    /// move, or change with them.
    ///
    /// References:
    /// - ADR-1310 D2, "A scroll record in every build": the scrolls the
    ///   record leaves out and marks as before.
    fn records_moves(&self) -> bool {
        !self.selection.is_active()
            && self.hover.overlay.is_none()
            && self.hover.hints.is_empty()
            && self.damage.rows() == self.rows
    }

    /// Resizes the screen to `cols` by `rows`, as
    /// [`resize_carrying`](Self::resize_carrying) does with the saved
    /// cursor home, whose new place goes.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        self.resize_carrying(cols, rows, &mut (0, 0));
    }

    /// Resizes the screen to `cols` by `rows`, each at least 1 and at most
    /// [`COLUMNS_MAX`] by [`ROWS_MAX`]. The margins go, DECLRMM staying as
    /// it is, and the tab stops return to every eighth column.
    ///
    /// A change in the column count rewraps the main screen and its
    /// scrollback, keeping the cursor at its place in the text, and cuts
    /// the alternate screen's lines at the new width (ADR-1003, `reflow`).
    /// `saved` is the main screen's saved cursor, a column and a row, the
    /// column the width while a wrap is pending: it is carried as the
    /// cursor is, and while the alternate screen is shown the main screen
    /// rewraps around it.
    ///
    /// Then a shorter main screen pushes its top lines into the scrollback,
    /// keeping the cursor's line on the screen; with nothing in the
    /// scrollback, or on the alternate screen, it scrolls only as far as
    /// the cursor needs. A taller main screen pulls lines back from the
    /// scrollback. Last, each sized run that the screen's new last row
    /// cuts is erased, on both screens: a shorter screen, or a rewrap that
    /// moved lines down, can leave part of a run below the screen. A host
    /// resizes through
    /// [`Terminal::resize`](crate::Terminal::resize), which carries the
    /// saved cursor and reports the resize to a program that set mode
    /// 2048.
    pub fn resize_carrying(&mut self, cols: usize, rows: usize, saved: &mut (usize, usize)) {
        let cols = cols.clamp(1, COLUMNS_MAX);
        let rows = rows.clamp(1, ROWS_MAX);
        if (cols, rows) == (self.cols, self.rows) {
            return;
        }
        self.segment = None;
        if cols != self.cols {
            self.rewrap(cols, saved);
        }
        self.main
            .reserve_exact(rows.saturating_sub(self.main.len()));
        self.alt.reserve_exact(rows.saturating_sub(self.alt.len()));
        while self.main.len() < rows {
            let line = self.new_line(cols, &Style::DEFAULT);
            self.main.push(line);
        }
        while self.alt.len() < rows {
            let line = self.new_line(cols, &Style::DEFAULT);
            self.alt.push(line);
        }
        self.damage.resize(cols, rows);
        self.top = 0;
        self.bottom = self.rows.saturating_sub(1);
        self.left = 0;
        self.right = cols.saturating_sub(1);
        self.margin_wrap = false;
        self.tabs = default_tabs(cols);
        if rows < self.rows {
            if self.scrollback.is_empty() || self.flags.alternate {
                if self.cursor_y >= rows {
                    let diff = self.cursor_y.saturating_sub(rows).saturating_add(1);
                    self.scroll_up(diff);
                    self.move_cursor(self.cursor_x, rows.saturating_sub(1));
                }
            } else {
                let diff = self.rows.saturating_sub(rows);
                self.scroll_up(diff);
                self.move_cursor(self.cursor_x, self.cursor_y.saturating_sub(diff));
            }
        } else if rows > self.rows && !self.flags.alternate {
            let diff = rows.saturating_sub(self.rows).min(self.scrollback.total());
            if diff > 0 {
                self.rows = rows;
                self.bottom = rows.saturating_sub(1);
                // The rows that come back from the scrollback push the
                // screen's lines down, and the lines that would come into
                // view at the bottom go instead: a run with a row on those
                // lines goes whole first, its rows below them included.
                for y in rows.saturating_sub(diff)..rows {
                    self.erase_runs_in(y, 0..cols);
                }
                self.rotate_down(diff);
                self.pull_from_scrollback(diff);
                self.move_cursor(self.cursor_x, self.cursor_y.saturating_add(diff));
            }
        }
        self.rows = rows;
        self.bottom = rows.saturating_sub(1);
        self.erase_runs_past(rows);
        if self.cursor_y >= rows {
            self.move_cursor(self.cursor_x, rows.saturating_sub(1));
        }
        self.follow_grid();
        self.refresh_hover();
    }

    /// Replaces the top `n` lines with the newest `n` of the scrollback,
    /// the newest at the bottom of them, painted to the screen's width.
    fn pull_from_scrollback(&mut self, n: usize) {
        let cols = self.cols;
        #[cfg(feature = "images")]
        let mut gone = Vec::new();
        for row in (0..n).rev() {
            let Some(mut line) = self.scrollback.pop_newest() else {
                self.images_dropped();
                #[cfg(feature = "images")]
                self.discard_lines(gone);
                return;
            };
            self.images_dropped();
            line.paint(cols);
            // The line replaced is one `rotate_down` just made, which holds
            // no selection and no placement; with images it goes as every
            // replaced line does, so the store hears of it.
            if let Some(slot) = self.main.get_mut(row) {
                #[cfg(feature = "images")]
                gone.push(core::mem::replace(slot, line));
                #[cfg(not(feature = "images"))]
                {
                    *slot = line;
                }
            }
        }
        #[cfg(feature = "images")]
        self.discard_lines(gone);
    }

    // Cursor movement.

    /// Moves the cursor, which ends the cluster the last print wrote and a
    /// pending wrap at the right margin. On a line of double size, which
    /// holds half the screen's columns, the cursor goes no further right
    /// than the line's last column, so every movement onto or along such a
    /// line stops there: CUF, CUP, CHA, HPA, HT and a move from another
    /// row (VT100 User Guide, DECDWL: the cursor "is moved to the right
    /// margin" when it would be to the right of it).
    fn move_cursor(&mut self, x: usize, y: usize) {
        self.segment = None;
        self.margin_wrap = false;
        let last = self.line_last(y);
        self.cursor_x = if last.saturating_add(1) < self.cols {
            x.min(last)
        } else {
            x
        };
        self.cursor_y = y;
    }

    /// The last column of row `y`. A line of single size ends at the
    /// screen's last column. A line of double size draws each character
    /// over two screen columns, so only half as many characters fit across
    /// the screen, and the line ends at the last of those: column 39 on a
    /// screen 80 columns wide. The cursor, printing and the edits all stop
    /// there, because a character past it would fall off the screen.
    ///
    /// References:
    /// - VT100 User Guide, chapter 3, DECDWL and DECDHL: "The use of
    ///   double-width characters reduces the number of characters per line
    ///   by half."
    fn line_last(&self, y: usize) -> usize {
        self.line_cols(y).saturating_sub(1)
    }

    /// The first and last columns the cursor may be addressed to: the
    /// screen's, or the left and right margins' in origin mode.
    pub(super) fn origin_cols(&self) -> (usize, usize) {
        if self.flags.origin {
            (self.left, self.right)
        } else {
            (0, self.cols.saturating_sub(1))
        }
    }

    /// CUP: to column `x`, row `y`, counted from the region's top left
    /// corner in origin mode, and kept inside the screen, or the region:
    /// the rows between the top and bottom margins and the columns between
    /// the left and right margins (xterm's `CursorSet`).
    pub fn move_to(&mut self, x: usize, y: usize) {
        let (y, last) = if self.flags.origin {
            (self.top.saturating_add(y), self.bottom)
        } else {
            (y, self.rows.saturating_sub(1))
        };
        let (first_col, last_col) = self.origin_cols();
        let x = first_col.saturating_add(x).min(last_col);
        self.move_cursor(x, y.min(last));
    }

    /// The cursor's column as CUP counts it: from the left margin in
    /// origin mode, a pending wrap counting as the last column (xterm's
    /// `CursorCol`).
    pub fn origin_col(&self) -> usize {
        let x = self.cursor_x.min(self.cols.saturating_sub(1));
        x.saturating_sub(self.origin_cols().0)
    }

    /// VPA: to row `y`, counted as CUP counts it, keeping the column as
    /// CUP counts it.
    pub fn move_to_row(&mut self, y: usize) {
        self.move_to(self.origin_col(), y);
    }

    /// DECRC: to column `x`, row `y` of the screen, whatever the origin
    /// mode, kept inside the screen. A column at the screen's width is the
    /// pending wrap DECSC saved, kept while autowrap is on.
    pub fn restore_cursor(&mut self, x: usize, y: usize) {
        let last = if self.flags.auto_wrap {
            self.cols
        } else {
            self.cols.saturating_sub(1)
        };
        self.move_cursor(x.min(last), y.min(self.rows.saturating_sub(1)));
    }

    /// DECRC of a pending wrap at the right margin: kept while autowrap is
    /// on and the cursor stands on a right margin before the screen's last
    /// column, as DECSC saves the wrap (VT510 manual, DECSC).
    pub fn restore_margin_wrap(&mut self) {
        let edge = self.right.min(self.line_last(self.cursor_y));
        self.margin_wrap =
            self.flags.auto_wrap && self.cursor_x == edge && edge.saturating_add(1) < self.cols;
    }

    /// CHA and HPA: to column `x` of the cursor's row, counted from the
    /// left margin and kept inside the margins in origin mode.
    pub fn move_to_column(&mut self, x: usize) {
        let (first, last) = self.origin_cols();
        self.move_cursor(first.saturating_add(x).min(last), self.cursor_y);
    }

    /// VPR: `n` rows down, kept inside the screen, or the region in origin
    /// mode, with no scrolling. The column leaves a pending wrap.
    pub fn move_rows_down(&mut self, n: usize) {
        let last = if self.flags.origin {
            self.bottom
        } else {
            self.rows.saturating_sub(1)
        };
        let y = self.cursor_y.saturating_add(n).min(last);
        self.move_cursor(self.cursor_x.min(self.cols.saturating_sub(1)), y);
    }

    /// CUU, and RI with `scroll`: `n` rows up, stopping at the top margin
    /// when the cursor is inside the region, and scrolling the region down
    /// by what is left when `scroll` is set. Above the region the cursor
    /// stops at the screen's first row and nothing scrolls, and outside
    /// the left and right margins nothing scrolls either (xterm's
    /// `RevIndex`).
    pub fn move_up(&mut self, n: usize, scroll: bool) {
        if n == 0 {
            return;
        }
        let scroll = scroll && self.in_lr_margins(self.cursor_x);
        let stop = if self.cursor_y >= self.top {
            self.top
        } else {
            0
        };
        let room = self.cursor_y.saturating_sub(stop);
        if n > room {
            if scroll && self.cursor_y >= self.top {
                self.scroll_down(n.saturating_sub(room));
            }
            self.move_cursor(self.cursor_x, stop);
        } else {
            self.move_cursor(self.cursor_x, self.cursor_y.saturating_sub(n));
        }
    }

    /// CUD, and IND and LF with `scroll`: `n` rows down, stopping at the
    /// bottom margin when the cursor is inside the region, and scrolling the
    /// region up by what is left when `scroll` is set. Below the region the
    /// cursor stops at the screen's last row and nothing scrolls, and
    /// outside the left and right margins nothing scrolls either (xterm's
    /// `xtermIndex`).
    pub fn move_down(&mut self, n: usize, scroll: bool) {
        if n == 0 {
            return;
        }
        let scroll = scroll && self.in_lr_margins(self.cursor_x);
        let end = if self.cursor_y <= self.bottom {
            self.bottom.saturating_add(1)
        } else {
            self.rows
        };
        let room = end.saturating_sub(self.cursor_y).saturating_sub(1);
        // A line feed (LF, IND, NEL) that moves the cursor or scrolls takes
        // it into the next row's paragraph (ADR-1004 D2).
        #[cfg(feature = "bidi")]
        let moves = scroll && n == 1 && (room > 0 || self.cursor_y <= self.bottom);
        if n > room {
            if scroll && self.cursor_y <= self.bottom {
                self.scroll_up(n.saturating_sub(room));
            }
            self.move_cursor(self.cursor_x, end.saturating_sub(1));
        } else {
            self.move_cursor(self.cursor_x, self.cursor_y.saturating_add(n));
        }
        #[cfg(feature = "bidi")]
        if moves {
            self.line_fed(self.cursor_y);
        }
    }

    /// The column CUB, BS and CR stop at from column `x`: the left
    /// margin, or the screen's first column when `x` is left of the margin
    /// (xterm's `CursorBack` and `CarriageReturn`).
    fn left_edge(&self, x: usize) -> usize {
        if x >= self.left { self.left } else { 0 }
    }

    /// CUB and BS: `n` columns left, stopping at the left margin, or at the
    /// first column when the cursor starts left of the margin.
    pub fn move_left(&mut self, n: usize) {
        if n == 0 {
            return;
        }
        let x = self.cursor_x.min(self.cols.saturating_sub(1));
        let stop = self.left_edge(x);
        self.move_cursor(x.saturating_sub(n).max(stop), self.cursor_y);
    }

    /// CUB and BS with reverse wraparound (mode 45, with autowrap on), as
    /// xterm's XTREVWRAP moves: `n` columns left, where a pending wrap
    /// takes the first step without moving, and from the left margin the
    /// cursor goes on from the right margin of the row above when printing
    /// wrapped from that row into this one. It stops at the left margin of
    /// a row the row above did not wrap into, and of the screen's first
    /// row. A cursor left of the left margin takes the first column for
    /// it, as xterm's `CursorBack` does. Printing marks a row wrapped only
    /// where it wraps from the row's last column to the next row's first
    /// (`print.rs`), so inside narrower margins the cursor stops at the
    /// left margin. A line of double size holds half the screen's columns,
    /// so a row above of double size takes the cursor to its own last
    /// column.
    ///
    /// References:
    /// - ctlseqs, DECSET 45, "Reverse-wraparound mode (XTREVWRAP)", as
    ///   ADR-1000's DEC-45 row states it: while DECAWM is set, BS and CUB
    ///   go on from the first column to the last column of the row above
    ///   when printing wrapped from that row.
    /// - VT100 User Guide, chapter 3, DECDWL and DECDHL: a line of double
    ///   size holds half as many characters.
    pub fn move_left_reverse_wrap(&mut self, n: usize) {
        if n == 0 {
            return;
        }
        let last = self.cols.saturating_sub(1);
        let (mut x, mut y) = (self.cursor_x, self.cursor_y);
        let mut left = n;
        if x > last || self.margin_wrap {
            x = x.min(last);
            left = left.saturating_sub(1);
        }
        let stop = self.left_edge(x);
        while left > 0 {
            if x > stop {
                let step = left.min(x.saturating_sub(stop));
                x = x.saturating_sub(step);
                left = left.saturating_sub(step);
                continue;
            }
            let wrapped = y
                .checked_sub(1)
                .and_then(|above| self.line(above))
                .is_some_and(|line| line.flags().contains(LineFlags::WRAPPED));
            if !wrapped {
                break;
            }
            y = y.saturating_sub(1);
            x = self.right.min(self.line_last(y));
            left = left.saturating_sub(1);
        }
        self.move_cursor(x, y);
    }

    /// CUF and HPR: `n` columns right, stopping at the right margin, or at
    /// the last column when the cursor starts right of the margin.
    pub fn move_right(&mut self, n: usize) {
        if n == 0 {
            return;
        }
        let stop = self.right_edge(self.cursor_x);
        let x = self.cursor_x.saturating_add(n.min(self.cols)).min(stop);
        self.move_cursor(x, self.cursor_y);
    }

    /// CR: to the left margin, or to the first column when the cursor is
    /// left of the margin outside origin mode (VT510 manual, CR; xterm's
    /// `CarriageReturn`).
    pub fn move_line_home(&mut self) {
        let x = if self.flags.origin {
            self.left
        } else {
            self.left_edge(self.cursor_x)
        };
        self.move_cursor(x, self.cursor_y);
    }

    /// NEL, and LF in newline mode: the next row, scrolling at the bottom
    /// margin, then CR.
    pub fn newline(&mut self) {
        self.move_down(1, true);
        self.move_line_home();
    }

    /// HT and CHT: to the `n`th tab stop right, no further than the right
    /// margin, or to the right margin when no stop is left before it
    /// (VT510 manual, HT). From right of the right margin, the cursor goes
    /// back to the margin, as xterm's `TabToNextStop` moves it. A tab never
    /// leaves a pending wrap.
    pub fn tab_right(&mut self, n: usize) {
        if n == 0 {
            return;
        }
        let stop = self.right;
        let end = stop.saturating_add(1);
        let mut x = self.cursor_x;
        for _ in 0..n {
            let from = x.saturating_add(1);
            x = (from..end)
                .find(|&c| self.tabs.get(c).copied().unwrap_or(false))
                .unwrap_or(end);
            if x.saturating_add(1) >= end {
                break;
            }
        }
        self.move_cursor(x.min(stop), self.cursor_y);
    }

    /// CBT: to the `n`th tab stop left, or the first column, or in origin
    /// mode no further left than the left margin (xterm's
    /// `TabToPrevStop`).
    pub fn tab_left(&mut self, n: usize) {
        if n == 0 {
            return;
        }
        let mut x = self.cursor_x.min(self.cols);
        for _ in 0..n {
            match (1..x)
                .rev()
                .find(|&c| self.tabs.get(c).copied().unwrap_or(false))
            {
                Some(c) => x = c,
                None => {
                    x = 0;
                    break;
                }
            }
        }
        if self.flags.origin {
            x = x.max(self.left);
        }
        self.move_cursor(x, self.cursor_y);
    }

    /// HTS: a tab stop at the cursor's column.
    pub fn set_tab_stop(&mut self) {
        if let Some(t) = self.tabs.get_mut(self.cursor_x) {
            *t = true;
        }
    }

    /// TBC 0: clears the tab stop at the cursor's column.
    pub fn clear_tab_stop(&mut self) {
        if let Some(t) = self.tabs.get_mut(self.cursor_x) {
            *t = false;
        }
    }

    /// TBC 3: clears every tab stop.
    pub fn clear_tab_stops(&mut self) {
        self.tabs.fill(false);
    }

    /// The tab stops, a flag for each column.
    pub fn tab_stops(&self) -> &[bool] {
        &self.tabs
    }

    /// DECSTBM: the scroll region from row `top` to row `bottom`, counted
    /// from 1, 0 standing for an omitted parameter: the first row and the
    /// last. A bottom past the screen is its last row. A region of one row,
    /// or an inverted one, is ignored, as xterm ignores it; otherwise the
    /// cursor goes home, the region's top in origin mode.
    pub fn set_margins(&mut self, top: usize, bottom: usize) {
        let top = top.clamp(1, self.rows);
        let bottom = if bottom == 0 {
            self.rows
        } else {
            bottom.min(self.rows)
        };
        if bottom <= top {
            return;
        }
        self.top = top.saturating_sub(1);
        self.bottom = bottom.saturating_sub(1);
        self.move_to(0, 0);
    }

    // Lines and damage.

    fn active(&self) -> &Vec<Line> {
        if self.flags.alternate {
            &self.alt
        } else {
            &self.main
        }
    }

    fn active_mut(&mut self) -> &mut Vec<Line> {
        if self.flags.alternate {
            &mut self.alt
        } else {
            &mut self.main
        }
    }

    fn line_mut(&mut self, row: usize) -> Option<&mut Line> {
        let rows = self.rows;
        self.active_mut().get_mut(row).filter(|_| row < rows)
    }

    /// A new line of `cols` cells of `style`, with an identity no other
    /// line of this screen has had, holding the current paragraph
    /// properties.
    fn new_line(&mut self, cols: usize, style: &Style) -> Line {
        let mut line = Line::new(LineId::new(self.next_id), cols);
        self.next_id = self.next_id.wrapping_add(1);
        #[cfg(feature = "bidi")]
        line.flags_mut().insert(self.paragraph);
        if *style != Style::DEFAULT {
            line.erase(0..cols, style);
        }
        line
    }

    /// The logical column view row `y` shows at its own column `x`: the
    /// cell a selection or a link's hover takes once
    /// [`character_col`](Self::character_col) has halved a column of a
    /// line of double size, and the cell a mouse report takes on a line of
    /// single size. In a build with the bidi feature a row drawn in another
    /// order than it was written shows another column there (ADR-1004
    /// D10); otherwise every column shows itself.
    pub(crate) fn pointer_col(&self, x: usize, y: usize) -> usize {
        #[cfg(feature = "bidi")]
        if let Some(r) = self.row_order(y) {
            return r.logical_at(x);
        }
        let _ = y;
        x
    }

    /// The logical column of the character the pointer is over at screen
    /// column `x` of view row `y`, which a selection and a link's hover
    /// take. A line of double size draws each of its characters across two
    /// of the screen's columns, so screen column `x` shows the line's own
    /// column `x / 2`, and a click on either half of a doubled character
    /// lands on that character. That column then goes through
    /// [`pointer_col`](Self::pointer_col) for a row drawn in another order.
    ///
    /// References:
    /// - ADR-1308 D1, "Selection on a double-size line follows the
    ///   cursor's rule": the pointer maps a click or a drag on a
    ///   double-size line to the line's own columns.
    pub(crate) fn character_col(&self, x: usize, y: usize) -> usize {
        let double = self
            .view_line(y)
            .is_some_and(|l| l.flags().size().is_double());
        self.pointer_col(if double { x / 2 } else { x }, y)
    }

    /// The screen column a mouse report names for the pointer at screen
    /// column `x` of view row `y`. A line of single size reports the
    /// logical column drawn there, as [`pointer_col`](Self::pointer_col)
    /// gives it. A line of double size draws each of its characters across
    /// two screen columns, and a reordered one draws them in another order,
    /// so vtium finds the character drawn under the pointer and reports the
    /// screen column where that character's half under the pointer stands
    /// in written order. On a line drawn in written order this is `x`
    /// itself.
    ///
    /// References:
    /// - ADR-1004 D10: a mouse report carries the logical column.
    /// - ADR-1308 D1, "Selection on a double-size line follows the
    ///   cursor's rule": mouse reports name screen cells, not the line's
    ///   own columns.
    #[cfg(feature = "bidi")]
    pub(crate) fn report_col(&self, x: usize, y: usize) -> usize {
        let double = self
            .view_line(y)
            .is_some_and(|l| l.flags().size().is_double());
        if !double {
            return self.pointer_col(x, y);
        }
        self.pointer_col(x / 2, y)
            .saturating_mul(2)
            .saturating_add(x % 2)
    }

    /// Marks cells of `row` changed. While the view is scrolled back, the
    /// screen's rows are not where the view shows them, so everything is.
    fn mark_cells(&mut self, row: usize, cols: Range<usize>) {
        if self.scrollback.offset() != 0 {
            self.damage.mark_all();
        } else {
            self.damage.mark_cells(row, cols);
        }
    }

    /// Marks whole rows changed, as `mark_cells` does. Rows move only when
    /// lines do, and a selection spans lines in their order, so while one
    /// is active any row outside the moved ones may have left or entered
    /// it: everything is marked.
    fn mark_rows(&mut self, rows: Range<usize>) {
        if self.scrollback.offset() != 0 || self.selection.is_active() {
            self.damage.mark_all();
        } else {
            self.damage.mark_rows(rows);
        }
    }

    /// Marks the rows in `rows` after their lines moved `n` rows, up or
    /// down, as SU, SD, a line feed and a reverse index move them. A move
    /// up of every row on the main screen, with the view on the screen,
    /// goes into the scroll record's count, which keeps each row's ages
    /// with its line and marks every row by position: the lines that leave
    /// the top go into the scrollback, so the rows above the screen move
    /// with the rest. Every other move goes into the record as a move of a
    /// range of rows, as [`mark_range_moved`](Self::mark_range_moved)
    /// says: a move of a region between the top and bottom margins, any
    /// move on the alternate screen, and a move down of every row, as a
    /// reverse index on the top row or SD makes. A move down takes no line
    /// out of the scrollback, so the rows above the screen stay where they
    /// are, and counting it would tell a display that they moved down too.
    ///
    /// References:
    /// - ADR-1310 D2, "A scroll record in every build": which scrolls the
    ///   count holds, and the note on a reverse index on the top row.
    fn mark_moved(&mut self, rows: Range<usize>, n: usize, up: bool) {
        let whole = rows.start == 0 && rows.end == self.rows;
        if up
            && whole
            && !self.flags.alternate
            && self.scrollback.offset() == 0
            && self.records_moves()
        {
            self.damage.scroll_up(n);
        } else {
            self.mark_range_moved(rows, n, up);
        }
    }

    /// Marks the rows in `rows` after their lines moved `n` rows, up or
    /// down, while the rows outside them stayed: a region's scroll, any
    /// scroll on the alternate screen, and IL and DL, which move the rows
    /// from the cursor's row to the bottom margin. With the view on the
    /// screen, the move goes into the scroll record, which moves each
    /// row's ages with its line and marks the range's rows by position;
    /// the count stays. While the view is back in the scrollback, or in a
    /// state that [`records_moves`](Self::records_moves) leaves out, the
    /// rows are marked whole instead, as `mark_rows` marks them.
    ///
    /// References:
    /// - ADR-1310 D2, "Moves of a range of rows": the moves the record
    ///   holds beside the count, IL and DL among them.
    fn mark_range_moved(&mut self, rows: Range<usize>, n: usize, up: bool) {
        if self.scrollback.offset() == 0 && self.records_moves() {
            self.damage.move_rows(rows, n, up);
        } else {
            self.mark_rows(rows);
        }
    }
}

/// A tab stop every eighth column, from the first.
fn default_tabs(cols: usize) -> Vec<bool> {
    (0..cols).map(|c| c & 7 == 0).collect()
}

#[cfg(all(test, feature = "rows-beyond"))]
mod reach_told {
    use super::Reach;
    use crate::{Age, Palette, Terminal};

    // ADR-1310 D2: once the holder of the frames tells the screen the
    // reach it asks for, a change of width rewraps at once only the rows
    // above the screen that such a capture holds, and the capture still
    // holds them all; before the holder tells one, every row a capture can
    // ask for is rewrapped.
    #[test]
    fn a_change_of_width_rewraps_the_rows_the_told_reach_asks_for() {
        let palette = Palette::default();
        let told = Reach {
            above: 2,
            ..Reach::default()
        };
        let more = Reach {
            above: 10,
            ..Reach::default()
        };
        let lines = |t: &mut Terminal| {
            t.screen_mut().set_scrollback_max(100);
            for i in 0..20 {
                t.input(format!("{i:02}xx\r\n").as_bytes());
            }
        };
        let mut t = Terminal::new(4, 3, 1000);
        lines(&mut t);
        t.screen_mut().set_reach(told);
        t.screen_mut().resize(8, 3);
        let frame = t.screen().frame_reaching(&palette, Age::NEVER, told);
        assert_eq!(frame.rows_above(), 3, "the told reach's rows and one more");
        // the scrollback rewraps the screen's 3 rows, which a taller screen
        // would take back, and the told reach's 3 rows: none past them
        let frame = t.screen().frame_reaching(&palette, Age::NEVER, more);
        assert_eq!(frame.rows_above(), 6, "no row past them is rewrapped yet");
        let mut t = Terminal::new(4, 3, 1000);
        lines(&mut t);
        t.screen_mut().resize(8, 3);
        let frame = t.screen().frame_reaching(&palette, Age::NEVER, more);
        assert_eq!(
            frame.rows_above(),
            11,
            "with no reach told, every row asked"
        );
    }
}
