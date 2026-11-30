//! The selection: text the user marks with the pointer to copy, on the
//! screen and in the scrollback, which the host drives.
//!
//! The selection holds each end by its line's [`LineId`] and a column, so
//! it moves with its text as the screen scrolls, and a resize that rewraps
//! the text carries each end to the cell now holding it (ADR-1003). A line the screen discards
//! (IL, DL, SD, RI, a scroll on the alternate screen, a scroll with no
//! room in the scrollback, the hidden rows a taller screen drops) takes the
//! selection with it, so a copy never reaches into other text. Only an end
//! whose line left the scrollback (dropped when it was full, or emptied by
//! ED 3) leaves the selection standing: copying then starts at the oldest
//! line.
//! A line selection's copy ends with a line end, as xterm's does with
//! `cutNewline`, its default.
//! A line that wrapped is one line to the selection, as in xterm: a word
//! goes on across the wrap, a line selection takes each row of it, and the
//! copy has no line end where it wrapped. The alternate screen's first row
//! does not continue the scrollback, which holds the main screen's lines.
//! Changing the selection marks everything, since its cells draw inverted.
//!
//! On a line of double size the pointer is over the doubled character
//! drawn there, so a column of the screen is half a column of the line
//! (`Screen::character_col`). A pair of double-height lines draws one line
//! of tall characters, and the selection treats it as one line: an end on
//! the bottom line holds the top line's column, both lines show the same
//! columns selected, and a copy takes the pair's text once, from its top
//! line.
//!
//! A sized run, the block of cells one OSC 66 sequence writes, is one unit
//! to the selection. A selection that touches any cell of a run selects the
//! whole run, on every row of it, and a copy gives the run's text once,
//! from its top row; the run's other cells copy as nothing. On each row the
//! selection covers one stretch of columns, from its first selected cell to
//! its last, so a run that the selection reaches from another row also
//! selects the cells between the run and the rest of that row's selection.
//!
//! References:
//! - ADR-1308 D1, "Selection on a double-size line follows the cursor's
//!   rule": the half-width columns, both halves highlighted, and the pair's
//!   text copied once from its top line.
//! - ADR-1308 D6, "Selection and copy": a run selected whole, and its text
//!   copied once from its top row.

use core::ops::Range;

use super::Screen;
use crate::cell::Width;
use crate::frame::pair_of;
use crate::line::{Glyph, Line, LineFlags, LineId, LineSize};

/// A sized run that the selection touches: the place of its top line in
/// reading order, how many rows it takes, and its columns.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TouchedRun {
    top: usize,
    rows: usize,
    span: Range<usize>,
}

/// The selection's first and last cells, each as its line's place in
/// reading order and a column.
type Span = ((usize, usize), (usize, usize));

/// One end of the selection: a column of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Anchor {
    pub(super) line: LineId,
    pub(super) x: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Selection {
    active: bool,
    /// Where the pointer started.
    begin: Option<Anchor>,
    /// The first and last cells, in reading order.
    start: Option<Anchor>,
    end: Option<Anchor>,
    /// A whole line, whose copy ends with a line end.
    line: bool,
}

impl Selection {
    pub(super) fn is_active(&self) -> bool {
        self.active
    }

    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Where the selection started and its ends, while it is active.
    pub(super) fn anchors(&self) -> Vec<Anchor> {
        if !self.active {
            return Vec::new();
        }
        let mut anchors: Vec<Anchor> = Vec::with_capacity(3);
        for a in [self.begin, self.start, self.end].into_iter().flatten() {
            if !anchors.contains(&a) {
                anchors.push(a);
            }
        }
        anchors
    }

    /// Moves each anchor of `moved` to where a rewrap carried it; one whose
    /// cell went takes the selection with it.
    pub(super) fn carry(&mut self, moved: &[(Anchor, Option<Anchor>)]) {
        let mut gone = false;
        for end in [&mut self.begin, &mut self.start, &mut self.end] {
            let Some(a) = *end else {
                continue;
            };
            if let Some(&(_, to)) = moved.iter().find(|(from, _)| *from == a) {
                *end = to;
                gone |= to.is_none();
            }
        }
        if gone {
            self.reset();
        }
    }

    /// Whether an end of the selection, or where it started, is on one of
    /// `lines`.
    fn holds_any(&self, lines: &[Line]) -> bool {
        self.active
            && [self.begin, self.start, self.end]
                .into_iter()
                .flatten()
                .any(|a| lines.iter().any(|l| l.id() == a.line))
    }
}

impl Screen {
    /// Drops lines the screen discards; one that holds the selection takes
    /// it with it.
    pub(super) fn discard_lines(&mut self, lines: Vec<Line>) {
        self.images_free(&lines);
        if self.selection.holds_any(&lines) {
            self.selection.reset();
            self.damage.mark_all();
        }
    }

    /// Starts a selection at column `x` of view row `y`.
    pub fn select_start(&mut self, x: usize, y: usize) {
        let x = self.character_col(x, y);
        let Some(anchor) = self.anchor(x, y) else {
            return;
        };
        self.selection = Selection {
            active: true,
            begin: Some(anchor),
            start: Some(anchor),
            end: Some(anchor),
            line: false,
        };
        self.damage.mark_all();
    }

    /// Extends the selection from where it started to column `x` of view
    /// row `y`, whichever comes first in reading order.
    pub fn select_to(&mut self, x: usize, y: usize) {
        let x = self.character_col(x, y);
        if !self.selection.active {
            return;
        }
        let Some(target) = self.anchor(x, y) else {
            return;
        };
        let begin = self.selection.begin;
        let (start, end) = if begin.is_some_and(|b| self.before(b, target)) {
            (begin, Some(target))
        } else {
            (Some(target), begin)
        };
        self.selection.start = start;
        self.selection.end = end;
        self.damage.mark_all();
    }

    /// Selects the word at column `x` of view row `y`: the run of cells
    /// around it up to a space or an empty cell, or nothing on a space or
    /// an empty cell. An empty cell is one no character was written to;
    /// a wide character's second column is not one, so a wide character
    /// is one cell of a word. A word that reaches the end of a wrapped row
    /// goes on at the start of the next, past the empty cells a wide
    /// character that wrapped whole leaves there.
    pub fn select_word(&mut self, x: usize, y: usize) {
        let x = self.character_col(x, y);
        let Some(anchor) = self.anchor(x, y) else {
            return;
        };
        self.damage.mark_all();
        let at = self.pair_top(self.view_place(y));
        let Some(line) = self.line_at(at) else {
            return;
        };
        if x >= line.len() || ends_word(line, x) {
            self.selection.reset();
            return;
        }
        let (first, start) = self.word_start(at, x);
        let (last, end) = self.word_end(at, x);
        self.selection = Selection {
            active: true,
            begin: Some(anchor),
            start: self.anchor_at(first, start),
            end: self.anchor_at(last, end),
            line: false,
        };
    }

    /// Where the word holding column `x` of the line at `at` starts: after
    /// the space or empty cell before it, on this row or a row it wrapped
    /// from. A wrapped row's empty cells at its end are passed over, as
    /// `word_end` passes them, and a wrapped row with no text ends the
    /// word, as it does going forward.
    fn word_start(&self, mut at: usize, x: usize) -> (usize, usize) {
        let Some(line) = self.line_at(at) else {
            return (at, x);
        };
        if let Some(c) = (0..=x).rev().find(|&c| ends_word(line, c)) {
            return (at, c.saturating_add(1));
        }
        while let Some(prev) = at.checked_sub(1).filter(|&p| self.continues(p)) {
            let Some(line) = self.line_at(prev) else {
                break;
            };
            let len = text_len(line).min(self.cols);
            match (0..len).rev().find(|&c| ends_word(line, c)) {
                _ if len == 0 => break,
                Some(c) if c.saturating_add(1) == len => break,
                Some(c) => return (prev, c.saturating_add(1)),
                None => at = prev,
            }
        }
        (at, 0)
    }

    /// Where the word holding column `x` of the line at `at` ends: before
    /// the space or empty cell after it, on this row or a row it wrapped
    /// onto. A wrapped row's empty cells at its end, which a wide character
    /// that wrapped whole leaves, do not end the word.
    fn word_end(&self, mut at: usize, mut x: usize) -> (usize, usize) {
        loop {
            let Some(line) = self.line_at(at) else {
                return (at, x);
            };
            let len = line.len().min(self.cols);
            let stop = (x..len).find(|&c| ends_word(line, c));
            let runs_on = self.continues(at)
                && stop.is_none_or(|c| (c..len).all(|c| line.glyph(line.cell(c)) == Glyph::Empty))
                && self
                    .line_at(at.saturating_add(1))
                    .is_some_and(|next| !ends_word(next, 0));
            if !runs_on {
                let end = stop.map_or(len, |c| c.max(x.saturating_add(1)));
                return (at, end.saturating_sub(1));
            }
            at = at.saturating_add(1);
            x = 0;
        }
    }

    /// Selects the whole line at view row `y`, `x` any column of it: each
    /// row of it, when it wrapped.
    pub fn select_line(&mut self, x: usize, y: usize) {
        let x = self.character_col(x, y);
        let Some(anchor) = self.anchor(x, y) else {
            return;
        };
        let at = self.pair_top(self.view_place(y));
        let mut first = at;
        while let Some(prev) = first.checked_sub(1).filter(|&p| self.continues(p)) {
            first = prev;
        }
        let mut last = at;
        while self.continues(last) {
            last = last.saturating_add(1);
        }
        self.selection = Selection {
            active: true,
            begin: Some(anchor),
            start: self.anchor_at(first, 0),
            end: self.anchor_at(last, self.cols.saturating_sub(1)),
            line: true,
        };
        self.damage.mark_all();
    }

    /// Selects, as whole lines, the output of the command at view row `y`,
    /// `x` any column of it: from the nearest line at or above it that
    /// OSC 133 C marked to the line before the next prompt, or to the last
    /// line written, the cursor's or the last before it that holds text
    /// (ADR-1002, "What the marks are for"). A row inside no command's
    /// output, a prompt's or its input's, selects nothing, nor does the
    /// alternate screen. Returns whether it selected.
    pub fn select_output(&mut self, x: usize, y: usize) -> bool {
        let x = self.character_col(x, y);
        let Some(anchor) = self.anchor(x, y).filter(|_| !self.flags.alternate) else {
            return false;
        };
        let mut start = self.pair_top(self.view_place(y));
        loop {
            let Some(flags) = self.line_at(start).map(Line::flags) else {
                return false;
            };
            if flags.contains(LineFlags::OUTPUT) {
                break;
            }
            if flags.contains(LineFlags::PROMPT) || flags.contains(LineFlags::INPUT) {
                return false;
            }
            let Some(above) = start.checked_sub(1) else {
                return false;
            };
            start = above;
        }
        let written = self.scrollback.len().saturating_add(self.cursor_y);
        let mut end = start;
        while end < written
            && self
                .line_at(end.saturating_add(1))
                .is_some_and(|l| !l.flags().contains(LineFlags::PROMPT))
        {
            end = end.saturating_add(1);
        }
        while end > start && self.line_at(end).is_some_and(|l| text_len(l) == 0) {
            end = end.saturating_sub(1);
        }
        self.selection = Selection {
            active: true,
            begin: Some(anchor),
            start: self.anchor_at(start, 0),
            end: self.anchor_at(end, self.cols.saturating_sub(1)),
            line: true,
        };
        self.damage.mark_all();
        true
    }

    /// Whether anything is selected.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn has_selection(&self) -> bool {
        self.selection.active
    }

    /// Clears the selection; with none, nothing changes.
    pub fn clear_selection(&mut self) {
        if self.selection.active {
            self.selection.reset();
            self.damage.mark_all();
        }
    }

    /// The selected text, each line ended by a newline but a row that
    /// wrapped and the last of a selection of characters, each cell's whole
    /// cluster, an empty cell a space, and nothing for the tail of a wide
    /// character; the bottom line of a double-height pair whose top line is
    /// selected gives nothing, so the pair's text comes once; a sized run
    /// gives its text once, from its top row, even when the selection
    /// touches only a lower row of it; `None` when nothing is selected.
    pub fn selection_text(&self) -> Option<String> {
        let span = self.selected_span()?;
        let ((first, _), (to, _)) = span;
        let runs = self.touched_runs(span);
        let first = runs.iter().map(|r| r.top).fold(first, usize::min);
        let last = runs
            .iter()
            .map(|r| r.top.saturating_add(r.rows).saturating_sub(1))
            .fold(to, usize::max);
        let mut texts: Vec<(usize, String)> = Vec::new();
        for (i, line) in self
            .all_lines()
            .enumerate()
            .take(last.saturating_add(1))
            .skip(first)
        {
            // the bottom line of a pair whose top line the selection
            // covers copies nothing: the top line holds the pair's text
            if i > first && self.pair_place(i).is_some_and(|top| top < i) {
                continue;
            }
            let cols = self.selected_on(i, span, &runs);
            if cols.is_empty() {
                continue;
            }
            if let Some(text) = self.line_text(line, cols.start, cols.end) {
                texts.push((i, text));
            }
        }
        // the lower rows of a run below the selection's last line copy
        // nothing, and add no empty line to the copy
        while texts.last().is_some_and(|(i, t)| *i > to && t.is_empty()) {
            texts.pop();
        }
        let end = texts.last().map_or(to, |&(i, _)| i);
        let mut out = String::new();
        for (i, text) in texts {
            out.push_str(&text);
            if i == end || !self.continues(i) {
                out.push('\n');
            }
        }
        if !self.selection.line && out.ends_with('\n') {
            out.pop();
        }
        Some(out)
    }

    /// The text of `line` from column `start` to before `end`, up to its
    /// last cell that holds something; `None` when `start` is past that.
    /// A sized run gives its text at the first cell of its top row, and
    /// its other cells give nothing.
    fn line_text(&self, line: &Line, start: usize, end: usize) -> Option<String> {
        let len = text_len(line).min(self.cols);
        if start > len {
            return None;
        }
        let mut text = String::new();
        for col in start..end.min(len) {
            let cell = line.cell(col);
            if cell.in_run()
                && line
                    .run_at(col)
                    .is_none_or(|r| r.row() > 0 || r.col() != col)
            {
                continue;
            }
            match line.glyph(cell) {
                Glyph::Empty if cell.width() == Width::WideTail => {}
                Glyph::Empty => text.push(' '),
                Glyph::Char(c) => text.push(c),
                Glyph::Cluster(s) => text.push_str(s),
            }
        }
        Some(text)
    }

    /// The columns of the line at `place` that the stream of the selection
    /// covers, from its first cell to its last in reading order.
    fn stream_on(&self, place: usize, ((from, start), (to, end)): Span) -> Range<usize> {
        if place < from || place > to {
            return 0..0;
        }
        let start = if place == from { start } else { 0 };
        let end = if place == to {
            end.saturating_add(1)
        } else {
            self.cols
        };
        start..end.min(self.cols)
    }

    /// The sized runs that the stream of the selection touches on any of
    /// their rows. Each run is listed once, by its top line.
    fn touched_runs(&self, span: Span) -> Vec<TouchedRun> {
        let ((from, _), (to, _)) = span;
        let mut runs: Vec<TouchedRun> = Vec::new();
        for place in from..=to {
            let Some(line) = self.line_at(place) else {
                break;
            };
            let cols = self.stream_on(place, span);
            for run in line.runs() {
                let run_span = run.span();
                if run_span.start < cols.end && cols.start < run_span.end {
                    let touched = TouchedRun {
                        top: place.saturating_sub(run.row()),
                        rows: run.rows(),
                        span: run_span,
                    };
                    if !runs.contains(&touched) {
                        runs.push(touched);
                    }
                }
            }
        }
        runs
    }

    /// The columns of the line at `place` in the selection, the stretch
    /// from the first to the last of the cells of its stream and of `runs`
    /// on that line. A run counts on a line only when the line holds the
    /// run's row there, so a run whose top rows left the scrollback marks
    /// no other line.
    fn selected_on(&self, place: usize, span: Span, runs: &[TouchedRun]) -> Range<usize> {
        let mut cols = self.stream_on(place, span);
        let Some(line) = self.line_at(place) else {
            return cols;
        };
        for run in runs {
            let Some(row) = place.checked_sub(run.top).filter(|&r| r < run.rows) else {
                continue;
            };
            if !line
                .runs()
                .iter()
                .any(|r| r.span() == run.span && r.row() == row)
            {
                continue;
            }
            cols = if cols.is_empty() {
                run.span.clone()
            } else {
                cols.start.min(run.span.start)..cols.end.max(run.span.end)
            };
        }
        cols.start..cols.end.min(self.cols)
    }

    /// The columns of each view row the selection covers, for the frame,
    /// each sized run it touches whole on every row of it.
    /// Both lines of a double-height pair get the same columns: the top
    /// line's when the selection covers the top line, and the bottom
    /// line's otherwise. So a selected doubled character shows both its
    /// halves selected, even when the view shows only one line of its
    /// pair.
    pub(super) fn selected_columns(&self, view: &[&Line]) -> Vec<Range<usize>> {
        let Some(span) = self.selected_span() else {
            return Vec::new();
        };
        let runs = self.touched_runs(span);
        let base = self
            .scrollback
            .view_index()
            .unwrap_or(self.scrollback.len());
        let covered = |i: usize| self.selected_on(i, span, &runs);
        (0..view.len())
            .map(|row| {
                let i = base.saturating_add(row);
                let Some(other) = self.pair_place(i) else {
                    return covered(i);
                };
                let (top, bottom) = (i.min(other), i.max(other));
                Some(covered(top))
                    .filter(|r| !r.is_empty())
                    .unwrap_or_else(|| covered(bottom))
            })
            .collect()
    }

    /// The columns the selection covers in each line at `places` in
    /// reading order, by the rule of
    /// [`selected_columns`](Self::selected_columns): each sized run it
    /// touches whole, and both lines of a double-height pair alike. The
    /// frame's capture of the rows beyond the screen reads the selection
    /// of those rows through this. Empty while nothing is selected.
    ///
    /// References:
    /// - ADR-1310 D2, "What a row beyond the screen carries": the row's
    ///   selection.
    #[cfg(feature = "rows-beyond")]
    pub(super) fn selected_columns_at(&self, places: Range<usize>) -> Vec<Range<usize>> {
        let Some(span) = self.selected_span() else {
            return Vec::new();
        };
        let runs = self.touched_runs(span);
        let covered = |i: usize| self.selected_on(i, span, &runs);
        places
            .map(|i| {
                let Some(other) = self.pair_place(i) else {
                    return covered(i);
                };
                let (top, bottom) = (i.min(other), i.max(other));
                Some(covered(top))
                    .filter(|r| !r.is_empty())
                    .unwrap_or_else(|| covered(bottom))
            })
            .collect()
    }

    /// The selection's first and last cells, each as its line's place in
    /// reading order and a column. A first cell whose line has gone is the
    /// oldest line's first; a last cell whose line has gone is the end of
    /// the screen.
    fn selected_span(&self) -> Option<Span> {
        let sel = &self.selection;
        if !sel.active {
            return None;
        }
        let place = |a: Option<Anchor>| a.and_then(|a| Some((self.place(a.line)?, a.x)));
        let (start, end) = (place(sel.start), place(sel.end));
        if start.is_none() && end.is_none() {
            return None;
        }
        let last = self
            .scrollback
            .len()
            .saturating_add(self.rows)
            .saturating_sub(1);
        Some((start.unwrap_or((0, 0)), end.unwrap_or((last, self.cols))))
    }

    /// The scrollback's lines, then the screen's, in reading order.
    fn all_lines(&self) -> impl Iterator<Item = &Line> + '_ {
        self.scrollback.lines().chain(self.lines())
    }

    /// The line at `place` in reading order.
    pub(super) fn line_at(&self, place: usize) -> Option<&Line> {
        match place.checked_sub(self.scrollback.len()) {
            None => self.scrollback.get(place),
            Some(row) => self.lines().get(row),
        }
    }

    /// The place in reading order of view row `y`.
    pub(super) fn view_place(&self, y: usize) -> usize {
        self.scrollback
            .view_index()
            .unwrap_or(self.scrollback.len())
            .saturating_add(y)
    }

    /// Whether the line at `place` in reading order continues on the next:
    /// it wrapped, and the next is not the alternate screen's first row.
    pub(super) fn continues(&self, place: usize) -> bool {
        let next = place.saturating_add(1);
        let wrapped = self
            .line_at(place)
            .is_some_and(|l| l.flags().contains(LineFlags::WRAPPED));
        wrapped
            && self.line_at(next).is_some()
            && !(self.flags.alternate && next == self.scrollback.len())
    }

    /// Column `x` of the line at `place` in reading order.
    fn anchor_at(&self, place: usize, x: usize) -> Option<Anchor> {
        let line = self.line_at(place)?;
        Some(Anchor { line: line.id(), x })
    }

    /// The place of the line `id` in reading order.
    fn place(&self, id: LineId) -> Option<usize> {
        self.all_lines().position(|l| l.id() == id)
    }

    /// Whether `a` comes before `b` in reading order.
    fn before(&self, a: Anchor, b: Anchor) -> bool {
        if a.line == b.line {
            return a.x < b.x;
        }
        match (self.place(a.line), self.place(b.line)) {
            (Some(pa), Some(pb)) => pa < pb,
            _ => true,
        }
    }

    /// Column `x` of view row `y`, inside the screen. On the bottom line
    /// of a double-height pair it is column `x` of the pair's top line,
    /// since the pair draws one line of tall characters and its top line
    /// holds their text.
    fn anchor(&self, x: usize, y: usize) -> Option<Anchor> {
        if x >= self.cols || y >= self.rows {
            return None;
        }
        self.view_line(y)?;
        self.anchor_at(self.pair_top(self.view_place(y)), x)
    }

    /// The place in reading order of the other line of the double-height
    /// pair that the line at `place` belongs to, by the rule the frame
    /// pairs its rows with. On the alternate screen the scrollback's last
    /// line and the screen's first row are not neighbours, so they never
    /// pair.
    fn pair_place(&self, place: usize) -> Option<usize> {
        let size = |p: usize| {
            self.line_at(p)
                .map_or(LineSize::Single, |l| l.flags().size())
        };
        let other = pair_of(place, size)?;
        let split = self.flags.alternate && place.max(other) == self.scrollback.len();
        (!split).then_some(other)
    }

    /// The place of the top line of the double-height pair that the line
    /// at `place` belongs to, or `place` itself when it belongs to none.
    fn pair_top(&self, place: usize) -> usize {
        self.pair_place(place)
            .map_or(place, |other| other.min(place))
    }
}

/// The cells of `line` up to its last that holds something.
fn text_len(line: &Line) -> usize {
    line.cells()
        .iter()
        .rposition(|c| line.glyph(*c) != Glyph::Empty)
        .map_or(0, |i| i.saturating_add(1))
}

/// Whether column `x` of `line` holds a space.
fn is_space(line: &Line, x: usize) -> bool {
    line.glyph(line.cell(x)) == Glyph::Char(' ')
}

/// Whether column `x` of `line` ends a word: a space, or an empty cell
/// that is not a wide character's second column.
fn ends_word(line: &Line, x: usize) -> bool {
    let cell = line.cell(x);
    is_space(line, x) || (line.glyph(cell) == Glyph::Empty && cell.width() != Width::WideTail)
}
