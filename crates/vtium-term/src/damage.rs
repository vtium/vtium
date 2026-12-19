//! Change tracking: what a display must redraw since it last drew.
//!
//! Damage is kept by screen position, not in cells or lines: a renderer
//! redraws positions, and a line that moves has changed at every position
//! it passes through. The scrollback therefore carries no ages, and a cell
//! costs none.
//!
//! Each mark stamps the current age. A display takes a [`Age`] from
//! [`Damage::checkpoint`] when it draws, and a position has changed for
//! it when its stamp is newer. Several displays each keep their own age,
//! so one display drawing never hides a change from another.
//!
//! What marks what (the screen applies the rule):
//!
//! - writing or erasing cells marks those cells;
//! - scrolling marks the rows that moved: inside margins, the region's
//!   rows only; the whole screen, every row;
//! - a resize, a palette change, reverse video (DECSCNM), switching
//!   between the main and alternate screens, and a move of the view
//!   through the scrollback that the scroll record cannot state mark
//!   everything;
//! - an image placement that is added, moved, clipped or removed, or whose
//!   image changes, marks the cells under its old and its new box;
//! - moving the cursor marks nothing: the frame carries the cursor, and a
//!   renderer redraws the cells it left and the cells it covers;
//! - a pen change alone (SGR) marks nothing: no stored cell changed, and
//!   cells past a line's end read in the default style, never the pen.
//!
//! # The scroll record
//!
//! Beside the marks, the damage keeps a scroll record: a signed count of
//! the rows the whole view moved, up counting positive. A display that
//! kept the pixels it drew can move them by the count and then redraw
//! only what changed in place, which [`Damage::changed_in_place`] and
//! [`Damage::row_changed_in_place`] tell it. [`Damage::scrolled`] gives
//! the count since a display's own age.
//!
//! The record also keeps each move of a range of rows, the rows from a
//! top row to a bottom row moving up or down while the rows outside stay:
//! a scroll inside the top and bottom margins, a scroll on the alternate
//! screen, and an insert or delete of lines. The move log holds them in
//! the order they happened, with the moves of the whole view among them,
//! and [`Damage::moves`] gives a display the moves since its own age. A
//! display that applies every move to what it drew redraws only what
//! `Damage::changed_after_moves` and `Damage::row_changed_after_moves`
//! tell it. The count keeps its meaning, a move of the whole main screen,
//! so a display that reads only the count sees each row a range move
//! carried as changed in place, as before the move log.
//!
//! The ages are kept for the content, not for the position. A table maps
//! each screen row to the slot that holds its row's and its cells' ages,
//! and every move turns the table's entries with the lines, so a cell
//! written on row 66 before a line feed keeps its age on row 65 after it.
//! The rows that come in are stamped as changed in place. A move also
//! stamps the rows it carried, which [`Damage::changed`] and
//! [`Damage::row_changed`] read, so a renderer that ignores the record
//! still redraws every row that moved. Turning the table costs two bytes
//! a row, where moving every cell's age would cost a copy of the whole
//! table of cells on each line feed.
//!
//! References:
//! - ADR-1310 D2, "A scroll record in every build": what the count
//!   holds, in both directions, and that the record adds to the damage and
//!   replaces none of it.
//! - ADR-1310 D2, "Moves of a range of rows": the moves the log holds, and
//!   that the ages move with their lines.

use core::ops::Range;

use crate::bounds::{COLUMNS_MAX, MOVE_LOG, ROWS_MAX, SCROLL_LOG};

/// A point in a screen's change history. [`Age::NEVER`] is older than
/// every mark, so a display that has never drawn sees everything changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Age(u64);

impl Age {
    pub const NEVER: Self = Self(0);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RowAge {
    /// The whole row changed in place: it was cleared whole, it came into
    /// view, or it moved in a scroll the record cannot state.
    whole: u64,
    /// The newest stamp of any one cell in the row.
    any: u64,
    /// The last move of a range of rows that carried the row's line. A
    /// display that reads only the count reads the row as changed in
    /// place after it; one that applies the moves does not.
    carried: u64,
}

/// One move of a range of rows: the rows from `top` to `bottom`, both
/// counted from the screen's first row, moved `n` rows, up counting
/// positive and down negative. The `n` rows that came in at the range's
/// other edge are new, and the rows outside the range stay where they
/// were. A move by the range's height or more replaces every row in it.
///
/// References:
/// - ADR-1310 D2, "Moves of a range of rows": the move's top row, bottom
///   row and count of rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub top: usize,
    pub bottom: usize,
    pub n: isize,
    /// Whether the move is a move of the whole main screen, which
    /// [`Damage::scrolled`] counts as well.
    pub counted: bool,
}

impl Move {
    /// The rows the move covers.
    pub fn rows(&self) -> Range<usize> {
        self.top..self.bottom.saturating_add(1)
    }
}

/// One entry of the scroll log: the count at a checkpoint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Logged {
    age: u64,
    count: i64,
}

/// One entry of the move log: a move and the stamp it took. A screen has
/// at most [`ROWS_MAX`] rows, so a row and a count of rows fit 16 bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct LoggedMove {
    age: u64,
    top: u16,
    bottom: u16,
    n: i16,
    counted: bool,
}

impl LoggedMove {
    fn get(self) -> Move {
        Move {
            top: usize::from(self.top),
            bottom: usize::from(self.bottom),
            n: isize::from(self.n),
            counted: self.counted,
        }
    }
}

/// The change ages of one screen's positions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Damage {
    cols: usize,
    rows: usize,
    /// The stamp the next mark takes; always newer than every checkpoint.
    now: u64,
    all: u64,
    /// The stamp of the last scroll of the whole view, which every row
    /// reads as changed by position, though not in place.
    moved: u64,
    /// The rows the whole view moved since the damage was made, up
    /// counting positive.
    count: i64,
    /// The count at the last checkpoints, oldest first from `log_head`.
    log: [Logged; SCROLL_LOG],
    log_head: usize,
    log_len: usize,
    /// The moves since the oldest that is kept, oldest first from
    /// `moves_head`.
    moves: [LoggedMove; MOVE_LOG],
    moves_head: usize,
    moves_len: usize,
    /// The stamp of the newest move the log let go of: a display older
    /// than it cannot read the moves since its age.
    moves_lost: u64,
    /// For each screen row, the slot of `row_ages` and of the rows of
    /// `cell_ages` that holds its ages. Every move turns these entries
    /// with the lines, so the ages move with what they date.
    slots: Vec<u16>,
    row_ages: Vec<RowAge>,
    cell_ages: Vec<u64>,
}

/// The slots of a screen of `rows` rows, each row at its own.
fn slots_for(rows: usize) -> Vec<u16> {
    (0..rows)
        .map(|r| u16::try_from(r).unwrap_or(u16::MAX))
        .collect()
}

impl Damage {
    /// Damage for a `cols` by `rows` screen, at most [`COLUMNS_MAX`] by
    /// [`ROWS_MAX`], everything changed.
    pub fn new(cols: usize, rows: usize) -> Self {
        let (cols, rows) = (cols.min(COLUMNS_MAX), rows.min(ROWS_MAX));
        Self {
            cols,
            rows,
            now: 1,
            all: 1,
            moved: 0,
            count: 0,
            log: [Logged::default(); SCROLL_LOG],
            log_head: 0,
            log_len: 0,
            moves: [LoggedMove::default(); MOVE_LOG],
            moves_head: 0,
            moves_len: 0,
            moves_lost: 0,
            slots: slots_for(rows),
            row_ages: vec![RowAge::default(); rows],
            cell_ages: vec![0; cols.saturating_mul(rows)],
        }
    }

    /// The bytes [`new`](Self::new)`(cols, rows)` holds on the heap, as
    /// [`heap_bytes`](Self::heap_bytes) counts them; a resize holds the
    /// same for its new size. The scroll record and the move log hold
    /// nothing on the heap.
    pub const fn heap_bytes_for(cols: usize, rows: usize) -> usize {
        let cols = if cols < COLUMNS_MAX {
            cols
        } else {
            COLUMNS_MAX
        };
        let rows = if rows < ROWS_MAX { rows } else { ROWS_MAX };
        let row_ages = rows.saturating_mul(size_of::<RowAge>().saturating_add(size_of::<u16>()));
        row_ages.saturating_add(cols.saturating_mul(rows).saturating_mul(size_of::<u64>()))
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    /// The age a display keeps after drawing: later marks are newer. The
    /// scroll log takes the count at this age when the count changed since
    /// its newest entry, dropping its oldest entry when it is full.
    pub fn checkpoint(&mut self) -> Age {
        let age = Age(self.now);
        let newest = self.log_len.checked_sub(1).and_then(|i| self.logged(i));
        if newest.is_none_or(|e| e.count != self.count) {
            let entry = Logged {
                age: self.now,
                count: self.count,
            };
            if self.log_len < SCROLL_LOG {
                let i = self.log_head.wrapping_add(self.log_len) % SCROLL_LOG;
                self.log_len = self.log_len.saturating_add(1);
                if let Some(slot) = self.log.get_mut(i) {
                    *slot = entry;
                }
            } else {
                if let Some(slot) = self.log.get_mut(self.log_head) {
                    *slot = entry;
                }
                self.log_head = self.log_head.wrapping_add(1) % SCROLL_LOG;
            }
        }
        self.now = self.now.saturating_add(1);
        age
    }

    /// The log's entry `i`, counted from its oldest.
    fn logged(&self, i: usize) -> Option<Logged> {
        if i >= self.log_len {
            return None;
        }
        self.log
            .get(self.log_head.wrapping_add(i) % SCROLL_LOG)
            .copied()
    }

    /// The move log's entry `i`, counted from its oldest.
    fn logged_move(&self, i: usize) -> Option<LoggedMove> {
        if i >= self.moves_len {
            return None;
        }
        self.moves
            .get(self.moves_head.wrapping_add(i) % MOVE_LOG)
            .copied()
    }

    /// The slot that holds view row `row`'s ages; `None` outside the
    /// screen.
    fn slot(&self, row: usize) -> Option<usize> {
        self.slots.get(row).map(|&s| usize::from(s))
    }

    #[cfg(any(test, feature = "test-hooks"))]
    pub fn mark_cell(&mut self, row: usize, col: usize) {
        self.mark_cells(row, col..col.saturating_add(1));
    }

    /// Marks the cells of `cols` in `row`, clipped to the screen.
    pub fn mark_cells(&mut self, row: usize, cols: Range<usize>) {
        let end = cols.end.min(self.cols);
        if cols.start >= end {
            return;
        }
        let Some(slot) = self.slot(row) else {
            return;
        };
        let Some(base) = slot.checked_mul(self.cols) else {
            return;
        };
        let (Some(start), Some(stop)) = (base.checked_add(cols.start), base.checked_add(end))
        else {
            return;
        };
        let (Some(cells), Some(r)) = (
            self.cell_ages.get_mut(start..stop),
            self.row_ages.get_mut(slot),
        ) else {
            return;
        };
        cells.fill(self.now);
        r.any = self.now;
    }

    /// Marks every cell of the rows in `rows`, clipped to the screen.
    pub fn mark_rows(&mut self, rows: Range<usize>) {
        self.stamp(rows, |r, now| r.whole = now);
    }

    /// Stamps the ages of each row of `rows` that lies on the screen.
    fn stamp(&mut self, rows: Range<usize>, set: impl Fn(&mut RowAge, u64)) {
        let now = self.now;
        let end = rows.end.min(self.rows);
        for &slot in self.slots.get(rows.start..end).unwrap_or_default() {
            if let Some(r) = self.row_ages.get_mut(usize::from(slot)) {
                set(r, now);
            }
        }
    }

    pub fn mark_all(&mut self) {
        self.all = self.now;
    }

    /// The whole view moved `n` rows up, as a line feed on the bottom row
    /// or SU with the margins at the screen's edges moves it, or as the
    /// view moving toward newer output does. The count goes up by `n`,
    /// the ages move up with the rows, the `n` rows that come in at the
    /// bottom are changed in place, and every row is marked by position.
    pub fn scroll_up(&mut self, n: usize) {
        self.scroll(n, true);
    }

    /// The whole view moved `n` rows down, as the view moving back through
    /// the scrollback does. A reverse index on the top row and SD with the
    /// margins at the screen's edges are moves of a range of rows instead,
    /// since they take no line out of the scrollback. The count goes
    /// down by `n`, the ages move down with the rows, the `n` rows that
    /// come in at the top are changed in place, and every row is marked by
    /// position.
    pub fn scroll_down(&mut self, n: usize) {
        self.scroll(n, false);
    }

    fn scroll(&mut self, n: usize, up: bool) {
        let Some(n) = self.turn(0..self.rows, n, up) else {
            return;
        };
        let by = i64::try_from(n).unwrap_or(i64::MAX);
        let by = if up { by } else { by.saturating_neg() };
        self.count = self.count.saturating_add(by);
        self.moved = self.now;
        self.log_move(0..self.rows, n, up, true);
    }

    /// The rows in `rows` moved `n` rows up, or down, while the rows
    /// outside them stayed: a scroll inside the top and bottom margins, a
    /// scroll on the alternate screen, or an insert or delete of lines.
    /// The ages move with the rows, the `n` rows that come in at the
    /// range's other edge are changed in place, the rows the range carried
    /// are changed in place for a display that reads only the count, and
    /// every row of the range is marked by position. The count stays.
    ///
    /// References:
    /// - ADR-1310 D2, "Moves of a range of rows": the moves the log holds
    ///   beside the count.
    pub fn move_rows(&mut self, rows: Range<usize>, n: usize, up: bool) {
        let rows = rows.start..rows.end.min(self.rows);
        let Some(n) = self.turn(rows.clone(), n, up) else {
            return;
        };
        self.stamp(rows.clone(), |r, now| r.carried = now);
        self.log_move(rows, n, up, false);
    }

    /// Turns the slots of `rows` `n` rows up, or down, with their lines,
    /// and stamps the rows that came in as changed whole. Returns the rows
    /// moved, at most the range's height, or `None` when nothing moved.
    fn turn(&mut self, rows: Range<usize>, n: usize, up: bool) -> Option<usize> {
        let slots = self.slots.get_mut(rows.clone())?;
        let n = n.min(slots.len());
        if n == 0 {
            return None;
        }
        let came = if up {
            slots.rotate_left(n);
            rows.end.saturating_sub(n)..rows.end
        } else {
            slots.rotate_right(n);
            rows.start..rows.start.saturating_add(n)
        };
        self.mark_rows(came);
        Some(n)
    }

    /// Adds a move of `rows` by `n` to the move log. A move that repeats
    /// the newest entry's range and direction before the next checkpoint
    /// joins it, so a stream of line feeds between two frames takes one
    /// entry. When the log is full, its oldest entry goes.
    fn log_move(&mut self, rows: Range<usize>, n: usize, up: bool, counted: bool) {
        let height = rows.len();
        let (Ok(top), Ok(bottom), Ok(n)) = (
            u16::try_from(rows.start),
            u16::try_from(rows.end.saturating_sub(1)),
            i16::try_from(n),
        ) else {
            return;
        };
        let n = if up { n } else { n.saturating_neg() };
        let max = i16::try_from(height).unwrap_or(i16::MAX);
        let newest = self
            .moves_len
            .checked_sub(1)
            .map(|i| self.moves_head.wrapping_add(i) % MOVE_LOG);
        if let Some(last) = newest.and_then(|i| self.moves.get_mut(i)) {
            let same = last.age == self.now
                && (last.top, last.bottom, last.counted) == (top, bottom, counted)
                && (last.n > 0) == (n > 0);
            if same {
                last.n = last.n.saturating_add(n).clamp(max.saturating_neg(), max);
                return;
            }
        }
        let entry = LoggedMove {
            age: self.now,
            top,
            bottom,
            n,
            counted,
        };
        if self.moves_len < MOVE_LOG {
            let i = self.moves_head.wrapping_add(self.moves_len) % MOVE_LOG;
            self.moves_len = self.moves_len.saturating_add(1);
            if let Some(slot) = self.moves.get_mut(i) {
                *slot = entry;
            }
        } else if let Some(slot) = self.moves.get_mut(self.moves_head) {
            self.moves_lost = self.moves_lost.max(slot.age);
            *slot = entry;
            self.moves_head = self.moves_head.wrapping_add(1) % MOVE_LOG;
        }
    }

    /// Resizes to `cols` by `rows`, at most [`COLUMNS_MAX`] by
    /// [`ROWS_MAX`], and marks everything.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        let (cols, rows) = (cols.min(COLUMNS_MAX), rows.min(ROWS_MAX));
        self.cols = cols;
        self.rows = rows;
        self.slots = slots_for(rows);
        self.row_ages = vec![RowAge::default(); rows];
        self.cell_ages = vec![0; cols.saturating_mul(rows)];
        self.mark_all();
    }

    /// The bytes the ages hold on the heap, by capacity.
    pub fn heap_bytes(&self) -> usize {
        let slots = self.slots.capacity().saturating_mul(size_of::<u16>());
        let rows = self.row_ages.capacity().saturating_mul(size_of::<RowAge>());
        let cells = self.cell_ages.capacity().saturating_mul(size_of::<u64>());
        slots.saturating_add(rows).saturating_add(cells)
    }

    /// The rows the whole view moved after `since`, up counting positive
    /// and down negative, for a display that keeps what it drew at
    /// `since`. `None` when the record cannot say: the display never drew,
    /// its age is older than the scroll log's oldest entry, or everything
    /// changed after it, as a resize or a switch of screens marks it. The
    /// display then redraws what [`changed`](Self::changed) marks.
    pub fn scrolled(&self, since: Age) -> Option<isize> {
        if since == Age::NEVER || self.all > since.0 {
            return None;
        }
        let oldest = self.logged(0)?;
        if since.0 < oldest.age {
            return None;
        }
        let mut at = oldest.count;
        for i in 1..self.log_len {
            match self.logged(i) {
                Some(e) if e.age <= since.0 => at = e.count,
                _ => break,
            }
        }
        isize::try_from(self.count.saturating_sub(at)).ok()
    }

    /// Every move of rows after `since`, oldest first: the moves of the
    /// whole main screen that [`scrolled`](Self::scrolled) counts and the
    /// moves of a range of rows, in the order they happened. A display
    /// that applies each of them to what it drew at `since` redraws only
    /// what `changed_after_moves` marks. `None` when
    /// [`scrolled`](Self::scrolled) cannot say, or when the
    /// move log let go of a move after `since`; the display then redraws
    /// what [`changed`](Self::changed) marks.
    ///
    /// References:
    /// - ADR-1310 D2, "Moves of a range of rows": a display older than the
    ///   log reads every moved row as marked.
    pub fn moves(&self, since: Age) -> Option<Moves<'_>> {
        self.scrolled(since)?;
        if self.moves_lost > since.0 {
            return None;
        }
        let first = (0..self.moves_len)
            .find(|&i| self.logged_move(i).is_some_and(|m| m.age > since.0))
            .unwrap_or(self.moves_len);
        Some(Moves {
            damage: self,
            next: first,
        })
    }

    /// The cell's own age and its row's, by the slot of view row `row`;
    /// `None` outside the screen.
    fn ages(&self, row: usize, col: usize) -> Option<(RowAge, u64)> {
        let slot = self.slot(row)?;
        let r = *self.row_ages.get(slot)?;
        let cell = slot
            .checked_mul(self.cols)
            .and_then(|i| i.checked_add(col))
            .filter(|_| col < self.cols)
            .and_then(|i| self.cell_ages.get(i))
            .copied()
            .unwrap_or(0);
        Some((r, cell))
    }

    /// Whether the cell at `row`, `col` changed after `since`, by
    /// position: a cell that moved has changed.
    pub fn changed(&self, row: usize, col: usize, since: Age) -> bool {
        self.ages(row, col).is_some_and(|(r, cell)| {
            self.all
                .max(self.moved)
                .max(r.carried)
                .max(r.whole)
                .max(cell)
                > since.0
        })
    }

    /// Whether any cell of `row` changed after `since`, by position.
    pub fn row_changed(&self, row: usize, since: Age) -> bool {
        self.ages(row, 0).is_some_and(|(r, _)| {
            self.all
                .max(self.moved)
                .max(r.carried)
                .max(r.whole)
                .max(r.any)
                > since.0
        })
    }

    /// Whether the cell at `row`, `col` changed in place after `since`:
    /// once a display moved what it drew at `since` by
    /// [`scrolled`](Self::scrolled), the cell still differs. A row that a
    /// move of a range of rows carried reads as changed.
    pub fn changed_in_place(&self, row: usize, col: usize, since: Age) -> bool {
        self.ages(row, col)
            .is_some_and(|(r, cell)| self.all.max(r.carried).max(r.whole).max(cell) > since.0)
    }

    /// Whether any cell of `row` changed in place after `since`.
    pub fn row_changed_in_place(&self, row: usize, since: Age) -> bool {
        self.ages(row, 0)
            .is_some_and(|(r, _)| self.all.max(r.carried).max(r.whole).max(r.any) > since.0)
    }

    /// Whether the cell at `row`, `col` changed after `since` once a
    /// display applied every one of [`moves`](Self::moves) to what it drew
    /// at `since`: it changed in place, or its row came in with a move.
    /// It holds only while [`moves`](Self::moves) can say; a display reads
    /// [`changed`](Self::changed) otherwise. The CPU path's copy reads it
    /// once it applied the moves inside its ring.
    pub fn changed_after_moves(&self, row: usize, col: usize, since: Age) -> bool {
        self.ages(row, col)
            .is_some_and(|(r, cell)| self.all.max(r.whole).max(cell) > since.0)
    }

    /// Whether any cell of `row` changed after `since` once a display
    /// applied every one of [`moves`](Self::moves).
    pub fn row_changed_after_moves(&self, row: usize, since: Age) -> bool {
        self.ages(row, 0)
            .is_some_and(|(r, _)| self.all.max(r.whole).max(r.any) > since.0)
    }
}

/// The moves of rows after a display's age, oldest first, from
/// [`Damage::moves`].
#[derive(Clone, Debug)]
pub struct Moves<'a> {
    damage: &'a Damage,
    next: usize,
}

impl Iterator for Moves<'_> {
    type Item = Move;

    fn next(&mut self) -> Option<Move> {
        let m = self.damage.logged_move(self.next)?;
        self.next = self.next.saturating_add(1);
        Some(m.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed_cells(d: &Damage, since: Age) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for row in 0..d.rows() {
            for col in 0..d.cols() {
                if d.changed(row, col, since) {
                    out.push((row, col));
                }
            }
        }
        out
    }

    #[test]
    fn a_display_that_never_drew_sees_everything() {
        let d = Damage::new(4, 3);
        assert_eq!(changed_cells(&d, Age::NEVER).len(), 12);
    }

    #[test]
    fn after_a_checkpoint_nothing_has_changed() {
        let mut d = Damage::new(4, 3);
        let seen = d.checkpoint();
        assert!(changed_cells(&d, seen).is_empty());
        assert!((0..3).all(|r| !d.row_changed(r, seen)));
    }

    #[test]
    fn a_write_marks_its_cells_only() {
        let mut d = Damage::new(4, 3);
        let seen = d.checkpoint();
        d.mark_cells(1, 1..3);
        assert_eq!(changed_cells(&d, seen), vec![(1, 1), (1, 2)]);
        assert!(d.row_changed(1, seen));
        assert!(!d.row_changed(0, seen));
    }

    // A region scroll marks the rows that moved, and the rows outside the
    // region stay unchanged.
    #[test]
    fn a_region_scroll_marks_only_the_region() {
        let mut d = Damage::new(4, 6);
        let seen = d.checkpoint();
        d.mark_rows(2..5);
        let changed = changed_cells(&d, seen);
        assert_eq!(changed.len(), 12);
        assert!(changed.iter().all(|&(r, _)| (2..5).contains(&r)));
        assert!(!d.row_changed(0, seen));
        assert!(!d.row_changed(5, seen));
    }

    #[test]
    fn marks_clip_to_the_screen() {
        let mut d = Damage::new(4, 3);
        let seen = d.checkpoint();
        d.mark_cells(1, 3..100);
        d.mark_cells(7, 0..4);
        d.mark_rows(2..100);
        d.mark_cell(usize::MAX, usize::MAX);
        assert_eq!(
            changed_cells(&d, seen),
            vec![(1, 3), (2, 0), (2, 1), (2, 2), (2, 3)]
        );
        assert!(!d.changed(9, 9, Age::NEVER));
    }

    #[test]
    fn sizes_clamp_to_the_bounds() {
        let mut d = Damage::new(usize::MAX, usize::MAX);
        assert_eq!((d.cols(), d.rows()), (COLUMNS_MAX, ROWS_MAX));
        d.resize(4, 3);
        d.resize(COLUMNS_MAX + 1, usize::MAX);
        assert_eq!((d.cols(), d.rows()), (COLUMNS_MAX, ROWS_MAX));
    }

    #[test]
    fn a_resize_marks_everything() {
        let mut d = Damage::new(4, 3);
        let seen = d.checkpoint();
        d.resize(5, 2);
        assert_eq!(changed_cells(&d, seen).len(), 10);
    }

    fn changed_in_place(d: &Damage, since: Age) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for row in 0..d.rows() {
            for col in 0..d.cols() {
                if d.changed_in_place(row, col, since) {
                    out.push((row, col));
                }
            }
        }
        out
    }

    // A scroll of the whole view up by one moves every age up a row with
    // its line: a cell written after the display drew is still changed in
    // place one row higher, the row that came in is changed in place
    // whole, and by position every row is changed.
    #[test]
    fn a_scroll_up_moves_the_ages_with_the_rows() {
        let mut d = Damage::new(4, 3);
        d.checkpoint();
        d.mark_cell(2, 1);
        let seen = d.checkpoint();
        d.mark_cell(2, 3);
        d.scroll_up(1);
        assert_eq!(d.scrolled(seen), Some(1));
        assert_eq!(
            changed_in_place(&d, seen),
            vec![(1, 3), (2, 0), (2, 1), (2, 2), (2, 3)]
        );
        assert!(d.row_changed_in_place(1, seen));
        assert!(!d.row_changed_in_place(0, seen));
        assert_eq!(changed_cells(&d, seen).len(), 12);
    }

    // A scroll down counts down, and the row that came in at the top is
    // the one changed in place.
    #[test]
    fn a_scroll_down_counts_down() {
        let mut d = Damage::new(4, 3);
        let seen = d.checkpoint();
        d.mark_cell(0, 2);
        d.scroll_down(2);
        assert_eq!(d.scrolled(seen), Some(-2));
        let mut want: Vec<_> = (0..2).flat_map(|r| (0..4).map(move |c| (r, c))).collect();
        want.push((2, 2));
        assert_eq!(changed_in_place(&d, seen), want);
    }

    // Each display reads the count since its own age from the log.
    #[test]
    fn two_displays_read_their_own_counts() {
        let mut d = Damage::new(4, 5);
        let a = d.checkpoint();
        d.scroll_up(1);
        let b = d.checkpoint();
        d.scroll_up(2);
        d.scroll_down(1);
        assert_eq!(d.scrolled(a), Some(2));
        assert_eq!(d.scrolled(b), Some(1));
        let c = d.checkpoint();
        assert_eq!(d.scrolled(c), Some(0));
    }

    // The record says nothing to a display that never drew, nor after
    // everything was marked, as a resize marks it.
    #[test]
    fn the_record_is_silent_after_everything_changed() {
        let mut d = Damage::new(4, 3);
        assert_eq!(d.scrolled(Age::NEVER), None);
        let seen = d.checkpoint();
        d.scroll_up(1);
        d.mark_all();
        assert_eq!(d.scrolled(seen), None);
        assert_eq!(changed_in_place(&d, seen).len(), 12);
        let seen = d.checkpoint();
        d.resize(5, 2);
        assert_eq!(d.scrolled(seen), None);
    }

    // The log keeps the count at its last SCROLL_LOG checkpoints and no
    // more: an older age reads no count, however long the stream runs,
    // and the damage's size does not grow with it.
    #[test]
    fn the_scroll_log_is_bounded() {
        let mut d = Damage::new(4, 3);
        let first = d.checkpoint();
        let heap = d.heap_bytes();
        let mut ages = Vec::new();
        for _ in 0..10_000 {
            d.scroll_up(1);
            ages.push(d.checkpoint());
        }
        assert_eq!(d.scrolled(first), None);
        let kept = ages.len().saturating_sub(SCROLL_LOG);
        for (i, &age) in ages.iter().enumerate() {
            let newer = ages.len().saturating_sub(i).saturating_sub(1);
            let want = (i >= kept).then(|| isize::try_from(newer).unwrap_or(isize::MAX));
            assert_eq!(d.scrolled(age), want, "the age of checkpoint {i}");
        }
        assert_eq!(d.heap_bytes(), heap);
    }

    // Checkpoints while nothing scrolls take no entry, so they push no
    // older age out of the log.
    #[test]
    fn checkpoints_without_a_scroll_take_no_entry() {
        let mut d = Damage::new(4, 3);
        let a = d.checkpoint();
        d.scroll_up(1);
        for _ in 0..10_000 {
            d.mark_cell(0, 0);
            d.checkpoint();
        }
        assert_eq!(d.scrolled(a), Some(1));
    }

    fn changed_after_moves(d: &Damage, since: Age) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for row in 0..d.rows() {
            for col in 0..d.cols() {
                if d.changed_after_moves(row, col, since) {
                    out.push((row, col));
                }
            }
        }
        out
    }

    fn moves(d: &Damage, since: Age) -> Option<Vec<Move>> {
        d.moves(since).map(Iterator::collect)
    }

    fn range(top: usize, bottom: usize, n: isize) -> Move {
        Move {
            top,
            bottom,
            n,
            counted: false,
        }
    }

    // A move of rows 2 to 4 up by one carries the ages of its rows with
    // their lines: a cell written on row 3 after the display drew is still
    // changed one row higher, and the row that came in at the bottom of the
    // range is changed whole. The rows outside the range keep their ages,
    // the count stays, and the log holds the move. A display that reads
    // only the count sees every row of the range changed in place.
    #[test]
    fn a_range_move_moves_the_ages_with_its_rows() {
        let mut d = Damage::new(4, 6);
        d.checkpoint();
        d.mark_cell(4, 0);
        let seen = d.checkpoint();
        d.mark_cell(0, 0);
        d.mark_cell(3, 2);
        d.mark_cell(5, 1);
        d.move_rows(2..5, 1, true);
        assert_eq!(d.scrolled(seen), Some(0));
        assert_eq!(moves(&d, seen), Some(vec![range(2, 4, 1)]));
        let mut want = vec![(0, 0), (2, 2)];
        want.extend((0..4).map(|c| (4, c)));
        want.push((5, 1));
        assert_eq!(changed_after_moves(&d, seen), want);
        assert!(!d.row_changed_after_moves(3, seen));
        assert!(d.row_changed_after_moves(2, seen));
        let mut by_count = vec![(0, 0)];
        by_count.extend((2..5).flat_map(|r| (0..4).map(move |c| (r, c))));
        by_count.push((5, 1));
        assert_eq!(changed_in_place(&d, seen), by_count);
        assert_eq!(changed_cells(&d, seen), by_count);
    }

    // A move down brings its new rows in at the range's top, and the rows
    // below the range keep theirs.
    #[test]
    fn a_range_move_down_brings_rows_in_at_its_top() {
        let mut d = Damage::new(3, 5);
        let seen = d.checkpoint();
        d.mark_cell(1, 1);
        d.mark_cell(4, 2);
        d.move_rows(1..4, 2, false);
        assert_eq!(moves(&d, seen), Some(vec![range(1, 3, -2)]));
        let mut want: Vec<_> = (1..3).flat_map(|r| (0..3).map(move |c| (r, c))).collect();
        want.extend([(3, 1), (4, 2)]);
        assert_eq!(changed_after_moves(&d, seen), want);
    }

    // The log holds the moves of the whole view too, in the order they
    // happened among the moves of a range, and marks them as counted.
    #[test]
    fn the_log_holds_every_move_in_order() {
        let mut d = Damage::new(4, 5);
        let seen = d.checkpoint();
        d.scroll_up(1);
        d.move_rows(0..3, 1, false);
        d.scroll_down(2);
        let whole = |n| Move {
            top: 0,
            bottom: 4,
            n,
            counted: true,
        };
        assert_eq!(
            moves(&d, seen),
            Some(vec![whole(1), range(0, 2, -1), whole(-2)])
        );
        assert_eq!(d.scrolled(seen), Some(-1));
        let after = d.checkpoint();
        assert_eq!(moves(&d, after), Some(Vec::new()));
    }

    // Moves of one range in one direction before the next checkpoint take
    // one entry, at most the range's height; a move the other way, or
    // after a checkpoint, takes its own.
    #[test]
    fn moves_of_one_range_join_until_a_checkpoint() {
        let mut d = Damage::new(4, 6);
        let seen = d.checkpoint();
        d.move_rows(1..4, 1, true);
        d.move_rows(1..4, 1, true);
        assert_eq!(moves(&d, seen), Some(vec![range(1, 3, 2)]));
        d.move_rows(1..4, 5, true);
        assert_eq!(moves(&d, seen), Some(vec![range(1, 3, 3)]));
        d.move_rows(1..4, 1, false);
        let mid = d.checkpoint();
        d.move_rows(1..4, 1, false);
        assert_eq!(
            moves(&d, seen),
            Some(vec![range(1, 3, 3), range(1, 3, -1), range(1, 3, -1)])
        );
        assert_eq!(moves(&d, mid), Some(vec![range(1, 3, -1)]));
    }

    // The move log keeps its last MOVE_LOG moves and no more: a display
    // older than the oldest move kept reads no moves, however long the
    // stream runs, though the count still reads, and the damage's size
    // does not grow.
    #[test]
    fn the_move_log_is_bounded() {
        let mut d = Damage::new(4, 6);
        let first = d.checkpoint();
        let heap = d.heap_bytes();
        let mut ages = Vec::new();
        for i in 0..10_000 {
            d.move_rows(i % 3..6, 1, i % 2 == 0);
            ages.push(d.checkpoint());
        }
        assert_eq!(d.scrolled(first), Some(0));
        assert_eq!(moves(&d, first), None);
        let kept = ages.len().saturating_sub(MOVE_LOG).saturating_sub(1);
        for (i, &age) in ages.iter().enumerate() {
            let newer = ages.len().saturating_sub(i).saturating_sub(1);
            let got = moves(&d, age).map(|m| m.len());
            assert_eq!(
                got,
                (i >= kept).then_some(newer),
                "the age of checkpoint {i}"
            );
        }
        assert_eq!(d.heap_bytes(), heap);
    }

    // A move that clips to nothing, or of no rows, logs nothing.
    #[test]
    fn an_empty_move_logs_nothing() {
        let mut d = Damage::new(4, 3);
        let seen = d.checkpoint();
        d.move_rows(1..3, 0, true);
        d.move_rows(5..9, 1, true);
        d.move_rows(2..2, 1, false);
        assert_eq!(moves(&d, seen), Some(Vec::new()));
        assert!(changed_cells(&d, seen).is_empty());
    }

    #[test]
    fn each_display_keeps_its_own_age() {
        let mut d = Damage::new(4, 3);
        let a = d.checkpoint();
        d.mark_cell(0, 0);
        let b = d.checkpoint();
        d.mark_cell(2, 3);
        assert_eq!(changed_cells(&d, a), vec![(0, 0), (2, 3)]);
        assert_eq!(changed_cells(&d, b), vec![(2, 3)]);
    }
}
