//! What vtium-term says: why a line's parts do not make a line, which a
//! reader of a row from another process logs when it refuses the row.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.

/// Why a line's parts were refused: the line has more cells than a screen
/// is wide.
pub const TOO_MANY_CELLS: &str = "the line contains more cells than the screen width allows";

/// Why a line's parts were refused: the style table is larger than a cell's
/// style index can name.
pub const STYLE_TABLE_TOO_LARGE: &str = "the style table exceeds the range of a cell's style index";

/// Why a line's parts were refused: the link table is larger than a cell's
/// link index can name.
pub const LINK_TABLE_TOO_LARGE: &str = "the link table exceeds the range of a cell's link index";

/// Why a line's parts were refused: a cell names a style past the style
/// table.
pub const STYLE_PAST_TABLE: &str = "a cell's style index is out of range";

/// Why a line's parts were refused: a cell names a link past the link
/// table.
pub const LINK_PAST_TABLE: &str = "a cell's link index is out of range";

/// Why a line's parts were refused: the cluster arena is not a chain of
/// UTF-8 clusters.
pub const ARENA_NOT_CLUSTERS: &str = "the cluster arena is not a chain of UTF-8 clusters";

/// Why a line's parts were refused: a cluster is named by no cell, or by
/// more than one.
pub const CLUSTER_NOT_NAMED_ONCE: &str = "each cluster must be referenced by exactly one cell";

/// Why a line's parts were refused: a cluster holds more codepoints than a
/// cell keeps.
pub const CLUSTER_TOO_LONG: &str = "a cluster contains more code points than a cell can store";

/// Why a line's parts were refused: a wide character's two cells are apart.
pub const WIDE_APART: &str = "the two cells of a wide character are not adjacent";

/// Why a line's parts were refused: the sized runs overlap or lie outside
/// the cells.
pub const RUNS_OVERLAP: &str = "the sized runs overlap or lie outside the cells";

/// Why a line's parts were refused: the cells' marks of a sized run
/// disagree with the runs.
pub const RUN_MARKS_DISAGREE: &str = "the cells' sized run marks disagree with the runs";

/// Why a line's parts were refused: a row's drawing order is not a
/// permutation of its columns.
pub const ORDER_NOT_PERMUTATION: &str = "a row's drawing order is not a permutation";

/// Why a line's parts were refused: a row's drawing order is wider than its
/// row.
pub const ORDER_TOO_WIDE: &str = "a row's drawing order is wider than its row";

/// Why a line's parts were refused: a row's paragraph does not hold the
/// row.
pub const PARAGRAPH_OUTSIDE: &str = "a row's paragraph does not hold the row";
