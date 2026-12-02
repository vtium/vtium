//! A line taken apart into what it holds, and built again from those parts
//! with every check a line's own edits rely on.
//!
//! A process that holds no terminal draws a line it received from the one
//! that does. The parts are what crosses: the cells, the styles and links
//! the cells name, the arena of their grapheme clusters, the shares of
//! sized runs, the fill, the line size and the wrap flag. The receiver
//! trusts none of it, so [`Line::from_parts`] refuses parts that no line
//! of vtium-term could hold, and the line it builds keeps every bound and
//! every agreement between its cells and its tables that a written line
//! keeps.
//!
//! [`Line::to_parts`] gives the parts in their compact form: the tables
//! hold only what the cells name, in the order the cells first name it,
//! and each cluster sits in the arena once for each cell that names it.
//! [`Line::from_parts`] takes that form: each table holds at most one
//! entry for each cell, the style table one more for the fill, and every
//! cluster in the arena is named by exactly one cell.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": the compositor checks
//!   each line a session process sends against the bounds of a line.

use core::fmt;

use super::tables::{ClusterArena, RunTable, Tables, cluster_at};
use super::{Line, LineFlags, LineId, LineSize, SizedRun, is_placeholder, width_of};
use crate::bounds::{CLUSTER_BYTES_PER_CELL, CLUSTER_MAX, COLUMNS_MAX, PLACEHOLDER_MARKS};
use crate::cell::{Cell, ClusterOffset, Content, LinkIndex, StyleIndex, Width};
use crate::style::Style;

/// What a line holds, apart from its id, in the compact form
/// [`Line::to_parts`] gives and [`Line::from_parts`] takes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineParts {
    /// The line's cells, at most [`COLUMNS_MAX`](crate::COLUMNS_MAX).
    pub cells: Vec<Cell>,
    /// The styles the cells and the fill name: index `i` names entry
    /// `i - 1`, and index 0 the default style. At most one more than the
    /// cells.
    pub styles: Vec<Style>,
    /// The numbers, in the terminal's link store, of the links the cells
    /// name: index `i` names entry `i - 1`, and index 0 no link. At most
    /// as many as the cells.
    pub links: Vec<u16>,
    /// The cells' grapheme clusters, each as a length byte and its
    /// codepoints in UTF-8, one after another. Each cell that holds a
    /// cluster names the offset of its own, and every cluster here is one
    /// that a cell names.
    pub arena: Vec<u8>,
    /// The line's share of each sized run that crosses it, ordered by
    /// column, the runs apart from each other and inside the cells.
    pub runs: Vec<SizedRun>,
    /// The style of the cells past the line's end.
    pub fill: StyleIndex,
    /// DECDWL, DECDHL and DECSWL's size.
    pub size: LineSize,
    /// The line's text continues on the next line.
    pub wrapped: bool,
}

/// Why [`Line::from_parts`], or with the `bidi` feature a drawing order's
/// `from_parts`, refused the parts it was given: the first check they
/// failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PartsError {
    /// The line has more cells than [`COLUMNS_MAX`](crate::COLUMNS_MAX).
    Cells,
    /// The style table has more entries than the cells and the fill can
    /// name.
    Styles,
    /// The link table has more entries than the cells can name.
    Links,
    /// A cell or the fill names a style past the style table.
    StyleIndex,
    /// A cell names a link past the link table.
    LinkIndex,
    /// The arena is not a chain of clusters, each a length byte above 0
    /// and that many bytes of UTF-8.
    Arena,
    /// A cell names an offset where no cluster starts, two cells name
    /// one cluster, or the arena holds a cluster that no cell names.
    ClusterOffset,
    /// A cell outside a sized run names a cluster of more codepoints than
    /// a cell keeps, or a placeholder cluster with more marks than a cell
    /// keeps after the placeholder.
    ClusterLength,
    /// A wide cell is not followed by its tail, or a tail does not follow
    /// a wide cell.
    Wide,
    /// The shares of sized runs are out of order, overlap, or reach past
    /// the cells.
    Runs,
    /// A cell's mark as part of a sized run disagrees with the run table.
    RunMarks,
    /// A row's drawing order is not a permutation of its columns.
    Permutation,
    /// A row's drawing order is wider than the screen, or names marks for
    /// a different number of columns.
    OrderWidth,
    /// A row's paragraph lies outside the rows, or does not hold the row.
    Paragraph,
}

impl fmt::Display for PartsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Cells => "the line has more cells than a screen is wide",
            Self::Styles => "the style table is larger than the cells can name",
            Self::Links => "the link table is larger than the cells can name",
            Self::StyleIndex => "a cell names a style past the style table",
            Self::LinkIndex => "a cell names a link past the link table",
            Self::Arena => "the cluster arena is not a chain of UTF-8 clusters",
            Self::ClusterOffset => "a cluster is named by no cell or by more than one",
            Self::ClusterLength => "a cluster holds more codepoints than a cell keeps",
            Self::Wide => "a wide character's two cells are apart",
            Self::Runs => "the sized runs overlap or lie outside the cells",
            Self::RunMarks => "the cells' sized run marks disagree with the runs",
            Self::Permutation => "a row's drawing order is not a permutation",
            Self::OrderWidth => "a row's drawing order is wider than its row",
            Self::Paragraph => "a row's paragraph does not hold the row",
        })
    }
}

impl std::error::Error for PartsError {}

impl Line {
    /// The line's parts in their compact form: the styles, the links and
    /// the clusters its cells name, renumbered in the order the cells
    /// first name them, with the fill's style and its runs, size and wrap
    /// flag. [`from_parts`](Self::from_parts) builds a line from them that
    /// draws as this one does.
    pub fn to_parts(&self) -> LineParts {
        let tables = self.tables.as_deref();
        let (old_styles, old_links) =
            tables.map_or((&[][..], &[][..]), |t| (&t.styles[..], &t.links[..]));
        let mut style_map = vec![0u16; old_styles.len()];
        let mut link_map = vec![0u16; old_links.len()];
        let mut parts = LineParts {
            cells: Vec::with_capacity(self.cells.len()),
            runs: self.runs().to_vec(),
            size: self.flags.size(),
            wrapped: self.flags.contains(LineFlags::WRAPPED),
            ..LineParts::default()
        };
        for &cell in &self.cells {
            let style = renumber(
                &mut style_map,
                cell.style().0,
                old_styles,
                &mut parts.styles,
            );
            let link = renumber(&mut link_map, cell.link().0, old_links, &mut parts.links);
            let content = match cell.content() {
                Content::Cluster(ClusterOffset(o)) => tables
                    .and_then(|t| t.cluster(o))
                    .and_then(|s| {
                        let len = u8::try_from(s.len()).ok()?;
                        let at = ClusterOffset::new(u32::try_from(parts.arena.len()).ok()?)?;
                        parts.arena.push(len);
                        parts.arena.extend_from_slice(s.as_bytes());
                        Some(Content::Cluster(at))
                    })
                    .unwrap_or(Content::Empty),
                other => other,
            };
            parts.cells.push(
                Cell::new(content, cell.width(), StyleIndex(style), LinkIndex(link))
                    .with_run(cell.in_run()),
            );
        }
        parts.fill = StyleIndex(renumber(
            &mut style_map,
            self.fill,
            old_styles,
            &mut parts.styles,
        ));
        parts
    }

    /// The line with id `id` that holds `parts`, or why the parts are not
    /// a line's. The checks are those each [`PartsError`] names: the
    /// tables within what the cells can name, every index inside its
    /// table, the arena a chain of clusters each named by one cell, each
    /// cluster within what a cell keeps, each wide character's two cells
    /// together, and the sized runs in order, apart, inside the cells and
    /// in step with the cells' marks. The line counts as written at its
    /// own width, or wider when its clusters need more of the budget, as
    /// a row a rewrap built from wider rows may.
    pub fn from_parts(id: LineId, parts: LineParts) -> Result<Self, PartsError> {
        let LineParts {
            mut cells,
            mut styles,
            mut links,
            arena,
            mut runs,
            fill,
            size,
            wrapped,
        } = parts;
        let n = cells.len();
        if n > COLUMNS_MAX {
            return Err(PartsError::Cells);
        }
        if styles.len() > n.saturating_add(1) {
            return Err(PartsError::Styles);
        }
        if links.len() > n {
            return Err(PartsError::Links);
        }
        if usize::from(fill.0) > styles.len() {
            return Err(PartsError::StyleIndex);
        }
        let starts = cluster_starts(&arena).ok_or(PartsError::Arena)?;
        // Whether each cluster, by its place in `starts`, is named yet.
        let mut named = vec![false; starts.len()];
        let (mut live, mut placeholders) = (0usize, 0u16);
        let mut wide = false;
        for (col, &cell) in cells.iter().enumerate() {
            if usize::from(cell.style().0) > styles.len() {
                return Err(PartsError::StyleIndex);
            }
            if usize::from(cell.link().0) > links.len() {
                return Err(PartsError::LinkIndex);
            }
            let next = cells.get(col.saturating_add(1)).map(|c| c.width());
            let before = col
                .checked_sub(1)
                .and_then(|b| cells.get(b))
                .map(|c| c.width());
            let paired = match cell.width() {
                Width::Wide => next == Some(Width::WideTail),
                Width::WideTail => before == Some(Width::Wide),
                Width::Narrow | Width::Pad => true,
            };
            if !paired {
                return Err(PartsError::Wide);
            }
            wide |= cell.width() == Width::Wide;
            let Content::Cluster(ClusterOffset(o)) = cell.content() else {
                continue;
            };
            let at = usize::try_from(o).unwrap_or(usize::MAX);
            let slot = starts
                .binary_search(&at)
                .ok()
                .and_then(|i| named.get_mut(i))
                .filter(|seen| !**seen)
                .ok_or(PartsError::ClusterOffset)?;
            *slot = true;
            let s = cluster_at(&arena, o).ok_or(PartsError::Arena)?;
            let placeholder = is_placeholder(s);
            let within = if cell.in_run() {
                true
            } else if placeholder {
                s.chars().count() <= PLACEHOLDER_MARKS.saturating_add(1)
            } else {
                s.chars().count() <= CLUSTER_MAX
            };
            if !within {
                return Err(PartsError::ClusterLength);
            }
            if placeholder {
                placeholders = placeholders.saturating_add(1);
            } else {
                live = live.saturating_add(s.len()).saturating_add(1);
            }
        }
        if named.contains(&false) {
            return Err(PartsError::ClusterOffset);
        }
        check_runs(&cells, &runs)?;
        wide |= !runs.is_empty();

        let mut flags = LineFlags::empty();
        flags.set_size(size);
        if wrapped {
            flags.insert(LineFlags::WRAPPED);
        }
        cells.shrink_to_fit();
        styles.shrink_to_fit();
        links.shrink_to_fit();
        runs.shrink_to_fit();
        let tables = Tables {
            styles,
            links,
            runs: RunTable((!runs.is_empty()).then(|| Box::new(runs))),
            clusters: ClusterArena::from_bytes(arena, live, placeholders),
        };
        let written_at = width_of(n.max(live.div_ceil(CLUSTER_BYTES_PER_CELL)));
        Ok(Self {
            cells,
            tables: (!tables.is_empty()).then(|| Box::new(tables)),
            id,
            flags,
            fill: fill.0,
            wide,
            written_at,
        })
    }
}

/// The new 1-based index of old index `i`, copying its entry from `old`
/// into `new` the first time it is named. `map` holds the new index of
/// each old entry, 0 until it is copied. An index past `old` becomes 0.
fn renumber<T: Copy>(map: &mut [u16], i: u16, old: &[T], new: &mut Vec<T>) -> u16 {
    let Some(at) = usize::from(i).checked_sub(1) else {
        return 0;
    };
    let (Some(slot), Some(value)) = (map.get_mut(at), old.get(at)) else {
        return 0;
    };
    if *slot == 0 {
        new.push(*value);
        *slot = u16::try_from(new.len()).unwrap_or(u16::MAX);
    }
    *slot
}

/// The offset of each cluster in `arena`, in order, or `None` when the
/// arena is not a chain of clusters: each a length byte above 0 and that
/// many bytes, the last one ending where the arena ends. The caller reads
/// each cluster a cell names as UTF-8, and refuses a cluster no cell
/// names.
fn cluster_starts(arena: &[u8]) -> Option<Vec<usize>> {
    let mut starts = Vec::new();
    let mut at = 0usize;
    while let Some(&len) = arena.get(at) {
        let text = at.checked_add(1)?;
        if len == 0 {
            return None;
        }
        let end = text.checked_add(usize::from(len))?;
        arena.get(text..end)?;
        starts.push(at);
        at = end;
    }
    Some(starts)
}

/// Checks the shares of sized runs `runs` against `cells`: ordered by
/// column, apart from each other and inside the cells, with a cell marked
/// as part of a run exactly where a share lies.
fn check_runs(cells: &[Cell], runs: &[SizedRun]) -> Result<(), PartsError> {
    let mut end = 0usize;
    for run in runs {
        if run.col() < end || run.span().end > cells.len() {
            return Err(PartsError::Runs);
        }
        end = run.span().end;
    }
    let mut shares = runs.iter().peekable();
    for (col, cell) in cells.iter().enumerate() {
        while shares.next_if(|r| r.span().end <= col).is_some() {}
        let inside = shares.peek().is_some_and(|r| r.span().contains(&col));
        if cell.in_run() != inside {
            return Err(PartsError::RunMarks);
        }
    }
    Ok(())
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;
    use crate::line::Glyph;

    /// `e` and `marks` combining acute accents.
    fn accented(marks: usize) -> String {
        core::iter::once('e')
            .chain(core::iter::repeat_n('\u{301}', marks))
            .collect()
    }

    /// The counts a line keeps beside its cells: the budget's bytes its
    /// clusters take, its placeholder clusters, and the width it counts
    /// as written at.
    fn counts(line: &Line) -> (usize, usize, u16) {
        let t = line.tables.as_deref().unwrap();
        (
            t.clusters.live(),
            t.clusters.placeholders(),
            line.written_at,
        )
    }

    // A line built from parts counts what the line it came from counts, so
    // an edit after it keeps of a cluster what the same edit keeps on that
    // line.
    #[test]
    fn a_rebuilt_line_counts_what_its_line_counts() {
        let mut line = Line::new(LineId::new(3), 10);
        line.write(
            0,
            Glyph::Cluster(&accented(3)),
            Width::Narrow,
            &Style::DEFAULT,
            None,
        );
        line.write(
            1,
            Glyph::Cluster("\u{10EEEE}\u{305}\u{30D}"),
            Width::Narrow,
            &Style::DEFAULT,
            None,
        );
        line.write(
            2,
            Glyph::Cluster(&accented(5)),
            Width::Narrow,
            &Style::DEFAULT,
            None,
        );
        let mut back = Line::from_parts(line.id(), line.to_parts()).unwrap();
        assert_eq!(counts(&back), counts(&line));
        assert_eq!(counts(&back).1, usize::from(cfg!(feature = "images")));
        let long = accented(30);
        line.write(
            5,
            Glyph::Cluster(&long),
            Width::Narrow,
            &Style::DEFAULT,
            None,
        );
        back.write(
            5,
            Glyph::Cluster(&long),
            Width::Narrow,
            &Style::DEFAULT,
            None,
        );
        assert_eq!(back.glyph(back.cell(5)), line.glyph(line.cell(5)));
        assert_ne!(back.glyph(back.cell(5)), Glyph::Cluster(&long));
    }

    // A row a rewrap built from wider rows may name more of the budget
    // than its own width gives; built from parts, it counts as written as
    // wide as its clusters need.
    #[test]
    fn a_line_whose_clusters_pass_its_budget_counts_as_written_wider() {
        let s = accented(30);
        let mut arena = vec![u8::try_from(s.len()).unwrap()];
        arena.extend_from_slice(s.as_bytes());
        let cell = Cell::new(
            Content::Cluster(ClusterOffset(0)),
            Width::Narrow,
            StyleIndex(0),
            LinkIndex(0),
        );
        let parts = LineParts {
            cells: vec![cell, Cell::BLANK],
            arena,
            ..LineParts::default()
        };
        let line = Line::from_parts(LineId::new(0), parts).unwrap();
        let live = s.len() + 1;
        assert_eq!(
            counts(&line),
            (live, 0, width_of(live.div_ceil(CLUSTER_BYTES_PER_CELL)))
        );
    }
}
