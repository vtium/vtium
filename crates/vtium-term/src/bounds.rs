//! The terminal state's bounds: one source for the constants the code uses
//! and for the table in this crate's README.
//!
//! Each bound is a [`Bound`] row holding its value, what happens past it,
//! and where it comes from; the public constant takes its value from the
//! row. The README table is generated from `BOUNDS`, which only a test
//! build holds, and `readme_table_matches_bounds` fails when the committed
//! copy differs. `VTIUM_TERM_BLESS=1 cargo test -p vtium-term readme_table`
//! rewrites it.

/// One bound and its account, a row of the README table.
pub(crate) struct Bound {
    value: usize,
    #[cfg(test)]
    name: &'static str,
    #[cfg(test)]
    what: &'static str,
    #[cfg(test)]
    past: &'static str,
    #[cfg(test)]
    cite: &'static str,
}

/// A [`Bound`] row, written in the README table's order. Only the test
/// that checks the README reads the name and the text, so a build outside
/// tests keeps the value alone.
macro_rules! bound {
    (
        name: $name:expr,
        value: $value:expr,
        what: $what:expr,
        past: $past:expr,
        cite: $cite:expr $(,)?
    ) => {
        Bound {
            value: $value,
            #[cfg(test)]
            name: $name,
            #[cfg(test)]
            what: $what,
            #[cfg(test)]
            past: $past,
            #[cfg(test)]
            cite: $cite,
        }
    };
}

const COLUMNS: Bound = bound! {
    name: "COLUMNS_MAX",
    value: 8192,
    what: "Cells a line holds, and columns a screen and its damage have",
    past: "A line is made or widened to at most this many cells, and a screen and its damage to at most this many columns; the grid's width comes from the display and the font, never from the stream",
    cite: "vtium's own: a line's style and link tables are indexed in 16 bits and compact at one and a half times the line's cells, which this keeps inside 65535; a 15360-pixel display in a 4-pixel font is 3840 columns",
};

const ROWS: Bound = bound! {
    name: "ROWS_MAX",
    value: 2048,
    what: "Rows a screen and its damage have",
    past: "A screen and its damage are made or resized to at most this many rows",
    cite: "vtium's own: an 8640-pixel display in a 6-pixel font is 1440 rows; the bound keeps a resize from the stream (vtium/vtium#44) from allocating without limit",
};

const CLUSTER: Bound = bound! {
    name: "CLUSTER_MAX",
    value: 32,
    what: "Codepoints one grapheme cluster keeps",
    past: "Codepoints past it are dropped, and the cluster keeps its first 32",
    cite: "ADR-1001, \"The line\": a cluster keeps at most 32 codepoints, its extenders past them dropped",
};

const CLUSTER_BYTES: Bound = bound! {
    name: "CLUSTER_BYTES_PER_CELL",
    value: 6,
    what: "Bytes of grapheme clusters a line keeps, per cell of the width it was written at (a line trimmed for the scrollback keeps what its cells name): each cluster's codepoints in UTF-8 and a length byte, so a base and two combining marks a cell on average",
    past: "A cluster that would pass it keeps the longest run of its first codepoints that fits, and at least its first codepoint",
    cite: "vtium's own: it bounds the worst a row can cost, which `sb-memory`'s default holds inside the minspec peak (ADR-1001, \"Memory\")",
};

const PLACEHOLDER: Bound = bound! {
    name: "PLACEHOLDER_MARKS",
    value: 3,
    what: "Codepoints a cluster that starts with U+10EEEE, the kitty graphics protocol's Unicode placeholder, keeps after it whatever the line's cluster budget, in a build with images: its picture row, its picture column and the top byte of its image id. A build without images keeps such a cluster within the budget, as any other",
    past: "Codepoints past the third are dropped, so the cluster takes at most 17 bytes of its line's arena with its length byte; the line's budget of `CLUSTER_BYTES_PER_CELL` counts every other cluster",
    cite: "ADR-1001, \"Placeholder cells\" (the maintainer, 2026-11-02); ADR-1100, D13",
};

const SB_SMALL: Bound = bound! {
    name: "SB_SIZE_CAP_SMALL",
    value: 10_000,
    what: "Scrollback lines `sb-size` may ask for on a machine with less than 2 GiB of memory",
    past: "`sb-size` is clamped to the cap",
    cite: "The operator's caps, vtium/vtium#10 (2026-10-26)",
};

const SB_MEDIUM: Bound = bound! {
    name: "SB_SIZE_CAP_MEDIUM",
    value: 30_000,
    what: "Scrollback lines `sb-size` may ask for with 2 GiB of memory to less than 4 GiB",
    past: "`sb-size` is clamped to the cap",
    cite: "The operator's caps, vtium/vtium#10 (2026-10-26)",
};

const SB_LARGE: Bound = bound! {
    name: "SB_SIZE_CAP_LARGE",
    value: 100_000,
    what: "Scrollback lines `sb-size` may ask for with 4 GiB of memory or more",
    past: "`sb-size` is clamped to the cap",
    cite: "The operator's caps, vtium/vtium#10 (2026-10-26)",
};

const SB_MAX: Bound = bound! {
    name: "SB_SIZE_MAX",
    value: 100_000,
    what: "Scrollback lines any cap may allow, the configured override included",
    past: "A configured cap is clamped to it",
    cite: "vtium's own: the largest of the operator's caps, where the worst case a program can write is 531 MiB (ADR-1001, \"Memory\"); the operator asked for the cap to be configurable (2026-10-26)",
};

const SB_MEMORY_MIN_BOUND: Bound = bound! {
    name: "SB_MEMORY_MIN",
    value: 1 << 20,
    what: "The least byte budget `sb-memory` sets the scrollback",
    past: "A smaller `sb-memory` is clamped up to it, with a warning",
    cite: "The operator's fence, vtium/vtium#131 (2026-10-28): about 138 rows at the 7,560-byte worst case of a build without images (about 100 at the 10,450-byte worst case of a build with images), a screen of hostile rows on a minspec display, and thousands of plain lines",
};

const SB_MEMORY_MAX_BOUND: Bound = bound! {
    name: "SB_MEMORY_MAX",
    value: 1 << 30,
    what: "The most byte budget `sb-memory` may set the scrollback; a quarter of the machine's memory caps it lower, and never below `SB_MEMORY_MIN`",
    past: "A larger `sb-memory` is clamped to the lesser of it and a quarter of the machine's memory, with a warning",
    cite: "The operator's fence, vtium/vtium#131 (2026-10-28): 128 MiB on the 512 MB minspec board, scaled by memory as `sb_size_cap` scales lines",
};

const REPLIES_PENDING: Bound = bound! {
    name: "REPLIES_PENDING_MAX",
    value: 65_536,
    what: "Bytes of replies and input reports the terminal holds before the host takes them, with the replies the host holds, each held XTWINOPS size report at 48 bytes",
    past: "The input call returns after the byte whose reply reached it, and takes nothing until the host has released and taken the replies, so a program that queries without reading, or during a hold, cannot grow them",
    cite: "vtium's own, at vtium-platform's `REPLY_HIGH` (64 KiB), past which vtium stops reading a program that queries without reading",
};

const VERSION: Bound = bound! {
    name: "VERSION_MAX",
    value: 64,
    what: "Bytes of the text XTVERSION replies, which the host sets",
    past: "`Terminal::set_version` refuses the text, and the reply keeps the one before",
    cite: "vtium's own: XTVERSION's text is a program's name and version, which 64 bytes hold with room to spare",
};

const TERMCAP_ENTRIES: Bound = bound! {
    name: "TERMCAP_ENTRIES_MAX",
    value: 1024,
    what: "Capabilities in the table XTGETTCAP answers from",
    past: "`Termcap::new` refuses the table",
    cite: "vtium's own: over five times the 182 names XTGETTCAP answers from vtium's terminfo entry",
};

const TERMCAP_NAME: Bound = bound! {
    name: "TERMCAP_NAME_MAX",
    value: 32,
    what: "Bytes of a capability's name, in the table and in a request",
    past: "`Termcap::new` refuses the table; a requested name past it ends the reply's list",
    cite: "vtium's own: the longest name in vtium's terminfo entry takes 7 bytes",
};

const TERMCAP_VALUE: Bound = bound! {
    name: "TERMCAP_VALUE_MAX",
    value: 256,
    what: "Bytes of a capability's value",
    past: "`Termcap::new` refuses the table",
    cite: "vtium's own: the longest value in vtium's terminfo entry, `initc`'s, takes 93 bytes",
};

const XTGETTCAP_NAMES_BOUND: Bound = bound! {
    name: "XTGETTCAP_NAMES",
    value: 16,
    what: "Names one XTGETTCAP request is answered for",
    past: "The reply's list ends after the sixteenth, with the `;` before the seventeenth",
    cite: "vtium's own: vtium-parse's `XTGETTCAP_MAX` holds sixteen names of `TERMCAP_NAME_MAX` bytes",
};

const XTGETTCAP_REPLY: Bound = bound! {
    name: "XTGETTCAP_REPLY_MAX",
    value: 4096,
    what: "Bytes of one XTGETTCAP reply, its DCS and ST included",
    past: "The list ends before the pair that would pass it; a reply of exactly this many bytes is sent",
    cite: "vtium's own: a page of memory, which holds sixteen of the longest pairs vtium's entry has",
};

const CLIPBOARD: Bound = bound! {
    name: "CLIPBOARD_MAX",
    value: 512 * 1024,
    what: "Bytes of the text one OSC 52 sets, decoded from base64 and with each ill-formed UTF-8 sequence replaced by U+FFFD, which the terminal holds until the host takes them; a later set replaces one the host has not taken",
    past: "The set is dropped whole, and the selection keeps what it held",
    cite: "vtium's own: the largest power of two whose base64, 699,052 bytes, fits vtium-parse's `OSC_MAX` with its `52;` and targets, so one byte over still reaches the check; tmux drops a sequence past 1 MiB, its `input-buffer-size` (`tmux.h:3509` at `df302c5`), and Ghostty an OSC 52 past 8 MiB (`src/terminal/osc.zig:365` at `a732580`)",
};

const LOOK_TRIAL: Bound = bound! {
    name: "LOOK_TRIAL_MAX",
    value: 5120,
    what: "Bytes of the vtium.conf text one OSC 50 `trial:look:` request carries, decoded from base64, with the font set it carries where that set exists only in a client's draft, which the terminal holds until the host takes them; a later request replaces one the host has not taken",
    past: "The request is dropped whole, and no trial starts",
    cite: "vtium's own: 4 KiB for the look, a page of memory, since one look's section of vtium.conf sets each of the 19 keys a look takes on a line of its own in well under 2 KiB, and 1 KiB for the font set that vtium-config makes when a person picks a font, which holds its heading, a comment, its name, one source, a `check=` line and three layers, with the font's name and path each well under 256 bytes",
};

const SGR_STACK: Bound = bound! {
    name: "SGR_STACK_MAX",
    value: 10,
    what: "Pens XTPUSHSGR keeps",
    past: "A push keeps nothing and is counted, and the pop that pairs with it restores nothing, so pushes and pops still pair",
    cite: "ctlseqs, XTPUSHSGR: \"The stack is limited to 10 levels\"; `MAX_SAVED_SGR` and `xtermPushSGR` in xterm 412's `ptyx.h` and `misc.c`",
};

const COLOR_STACK: Bound = bound! {
    name: "COLOR_STACK_MAX",
    value: 10,
    what: "Palettes XTPUSHCOLORS and kitty's OSC 30001 keep, in one stack",
    past: "A push with the stack full keeps nothing and moves nothing, and a parameter past it names no entry",
    cite: "ctlseqs, XTPUSHCOLORS: entries 1 through 10; `MAX_SAVED_SGR` and `xtermPushColors` in xterm 412's `ptyx.h` and `misc.c`. kitty's `color-stack` gives no depth",
};

const KEYS_HELD: Bound = bound! {
    name: "KEYS_HELD_MAX",
    value: 16,
    what: "Keys held whose release the kitty keyboard protocol owes the program",
    past: "A press with the record full drops the oldest key held, which then gets no release",
    cite: "ADR-1005, D7: a key pressed under flag 2 whose press was sent gets its release; the host reports a release only for a key it reported pressed, so the record holds the keys held at once",
};

const KEYBOARD_FLAGS: Bound = bound! {
    name: "KEYBOARD_FLAGS_MAX",
    value: 8,
    what: "Sets of kitty keyboard protocol flags each screen keeps: the set in force and the sets pushed under it",
    past: "A push with the stack full drops the oldest saved set, as the specification requires",
    cite: "ADR-1005, D3; kitty's keyboard protocol specification, \"Progressive enhancement\": terminals limit the stack and evict the oldest entry. kitty 0.49.2, run as a program, and foot keep eight",
};

const LINKS_BYTES: Bound = bound! {
    name: "LINKS_BYTES_MAX",
    value: 256 * 1024,
    what: "Bytes the link store charges for the OSC 8 links it holds, each distinct link once: its id and URI bytes and 64 for its slot, its index entry and allocation",
    past: "The store sweeps the links no line names; with less than a quarter of the bound then free, the scrollback's oldest lines lose their links until a quarter is; when the screens alone hold the bound, the open is refused and the text prints unlinked",
    cite: "ADR-1002, \"Link storage\": about 2,300 links of 50-byte URIs, which keeps the worst default scrollback under the minspec peak; VTE caps a screen at 2^20-2 links (`src/vtedefines.hh:101-119` at `5d75dcf`)",
};

#[cfg(any(test, feature = "images"))]
const INPUT_WORK: Bound = bound! {
    name: "INPUT_WORK_MAX",
    value: 1 << 24,
    what: "Image work one input call does, in a build with images: each placement or image a scroll, an ED 2, an eviction or a handler's search visits, and each pixel a handler decodes",
    past: "The input call stops after the byte that passed the bound and returns how many bytes it took; the next call takes the rest, and the resulting state is the same. That byte may lie inside a run of sixel or kitty string data, because an image handler takes a run only as far as the bound allows",
    cite: "ADR-1100, D5: 2^24 a call, so one input call's image work stays bounded however much image data one read brings",
};

#[cfg(any(test, feature = "images"))]
const IMAGE_NOTE_REASONS: Bound = bound! {
    name: "IMAGE_NOTE_REASONS_MAX",
    value: 64,
    what: "Reasons, each with its protocol, that a terminal in a build with images counts the notes of, where an image handler says why it dropped what a program sent",
    past: "A note with a new reason is counted nowhere and reaches no log; the reasons already counted keep their counts",
    cite: "vtium's own: vtium-image's handlers write about 30 fixed reasons, so they never reach it; it keeps a handler that writes reasons of its own from growing the table",
};

#[cfg(any(test, feature = "images"))]
const IMAGE_NOTE_BYTES: Bound = bound! {
    name: "IMAGE_NOTE_BYTES_MAX",
    value: 160,
    what: "Bytes of one note's reason the terminal keeps, in a build with images",
    past: "The reason is cut at the last character boundary at or before it",
    cite: "vtium's own: vtium-image's handlers write no reason longer than 70 bytes",
};

#[cfg(any(test, feature = "bidi"))]
const BIDI_PARAGRAPH_ROWS: Bound = bound! {
    name: "BIDI_PARAGRAPH_ROWS_MAX",
    value: 500,
    what: "Rows of one paragraph the bidirectional algorithm reads when a frame is drawn, in a build with the bidi feature",
    past: "A longer paragraph is drawn as in explicit mode, each row as written in a left-to-right paragraph and reversed in a right-to-left one, so the work a frame does for one paragraph is bounded",
    cite: "ADR-1004 D3, after the Terminal Working Group's BiDi recommendation, which suggests 500 rows",
};

const SCROLL_LOG_BOUND: Bound = bound! {
    name: "SCROLL_LOG",
    value: 32,
    what: "Checkpoints the scroll record remembers the count of moved rows at, one entry for each checkpoint taken after the count changed",
    past: "The oldest entry goes; a display whose buffer is older than the oldest entry reads no count, and its frame marks every moved row changed, as without the record",
    cite: "vtium's own: 32 entries hold the ages of several displays with three buffers each through a steady stream of short scrolls; ADR-1310 D2 asks for a log of fixed size",
};

const MOVE_LOG_BOUND: Bound = bound! {
    name: "MOVE_LOG",
    value: 64,
    what: "Moves of rows the scroll record keeps, oldest first: the scrolls of the whole view, the scrolls inside margins and on the alternate screen, and the inserts and deletes of lines, with each run of one range moving one way between two checkpoints taking one entry",
    past: "The oldest move goes; a display whose buffer is older than that move reads no moves, and its frame marks every moved row changed, as without the record",
    cite: "vtium's own: a program that scrolls one region takes an entry or two between frames, so 64 entries hold two kinds of move at each of the scroll log's 32 checkpoints; ADR-1310 D2, \"Moves of a range of rows\", asks for the log beside the count",
};

/// Every bound, in the README table's order.
#[cfg(test)]
pub(crate) const BOUNDS: [Bound; 31] = [
    COLUMNS,
    ROWS,
    CLUSTER,
    CLUSTER_BYTES,
    PLACEHOLDER,
    SB_SMALL,
    SB_MEDIUM,
    SB_LARGE,
    SB_MAX,
    SB_MEMORY_MIN_BOUND,
    SB_MEMORY_MAX_BOUND,
    REPLIES_PENDING,
    VERSION,
    TERMCAP_ENTRIES,
    TERMCAP_NAME,
    TERMCAP_VALUE,
    XTGETTCAP_NAMES_BOUND,
    XTGETTCAP_REPLY,
    CLIPBOARD,
    LOOK_TRIAL,
    LINKS_BYTES,
    SGR_STACK,
    COLOR_STACK,
    KEYBOARD_FLAGS,
    KEYS_HELD,
    INPUT_WORK,
    IMAGE_NOTE_REASONS,
    IMAGE_NOTE_BYTES,
    BIDI_PARAGRAPH_ROWS,
    SCROLL_LOG_BOUND,
    MOVE_LOG_BOUND,
];

/// Cells a line holds, and columns a screen and its damage have. The
/// grid's width comes from the display and the font, so no program reaches
/// this bound.
pub const COLUMNS_MAX: usize = COLUMNS.value;

/// Rows a screen and its damage have.
pub const ROWS_MAX: usize = ROWS.value;

/// Codepoints one grapheme cluster keeps; those past it are dropped.
pub const CLUSTER_MAX: usize = CLUSTER.value;

/// Bytes of grapheme clusters a line keeps per cell of the width it was
/// written at, length bytes included.
pub const CLUSTER_BYTES_PER_CELL: usize = CLUSTER_BYTES.value;

/// The bytes one cluster takes in its line's arena at most: a length byte
/// and [`CLUSTER_MAX`] codepoints of four UTF-8 bytes.
pub(crate) const CLUSTER_BYTES_MAX: usize = 1 + CLUSTER_MAX * 4;

/// Codepoints a placeholder cluster, one that starts with U+10EEEE, keeps
/// after the placeholder whatever its line's cluster budget.
pub(crate) const PLACEHOLDER_MARKS: usize = PLACEHOLDER.value;

/// The bytes a placeholder cluster takes in its line's arena at most: a
/// length byte, the placeholder's 4 UTF-8 bytes and [`PLACEHOLDER_MARKS`]
/// codepoints of up to 4 bytes each.
pub(crate) const PLACEHOLDER_BYTES_MAX: usize = 1 + 4 + PLACEHOLDER_MARKS * 4;

/// The most a line's table holds before the line compacts it, for a
/// table whose entries the line's cells can name `n` of: one and a half
/// times `n`, rounded up. For the style and link tables `n` is the line's
/// cells, and for the cluster arena it is the bytes the cells may name.
///
/// References:
/// - ADR-1009 D3: the tables compact at one and a half times what the
///   line's cells can name, where they compacted at twice.
pub(crate) const fn compaction_limit(n: usize) -> usize {
    n.saturating_add(n.div_ceil(2))
}

/// The most entries a line of `cells` cells holds in its style table, and
/// in its link table, before it compacts the table: one and a half times
/// its cells, and at least two more than its cells. Right after a
/// compaction a table may still hold an entry for each cell and one for
/// the line's fill, and the write that compacted it adds one more.
///
/// References:
/// - ADR-1009 D3: the floor of two more than the cells.
pub(crate) const fn table_limit(cells: usize) -> usize {
    let limit = compaction_limit(cells);
    let floor = cells.saturating_add(2);
    if limit > floor { limit } else { floor }
}

// A style or link index is 16 bits, 0 reserved: a full table at the widest
// line must fit.
const _: () = assert!(table_limit(COLUMNS_MAX) < u16::MAX as usize);
// A cluster's offset in its line's arena is 21 bits of the cell: a full
// arena at the widest line, plus the cluster that triggers compaction,
// must fit.
// A line of placeholder cells names up to `PLACEHOLDER_BYTES_MAX` a cell
// beside its budget (ADR-1001, "Placeholder cells"): 282,753 bytes at the
// widest line.
const _: () = assert!(
    compaction_limit(COLUMNS_MAX * (CLUSTER_BYTES_PER_CELL + PLACEHOLDER_BYTES_MAX))
        + CLUSTER_BYTES_MAX
        < 1 << 21
);
// A cluster's length fits its length byte.
const _: () = assert!(CLUSTER_BYTES_MAX - 1 <= u8::MAX as usize);

/// The most scrollback lines below 2 GiB of memory.
pub const SB_SIZE_CAP_SMALL: usize = SB_SMALL.value;

/// The most scrollback lines from 2 GiB to below 4 GiB.
pub const SB_SIZE_CAP_MEDIUM: usize = SB_MEDIUM.value;

/// The most scrollback lines from 4 GiB.
pub const SB_SIZE_CAP_LARGE: usize = SB_LARGE.value;

/// The most scrollback lines any cap allows, a configured one included.
pub const SB_SIZE_MAX: usize = SB_MAX.value;

/// The least byte budget `sb-memory` sets the scrollback.
pub const SB_MEMORY_MIN: usize = SB_MEMORY_MIN_BOUND.value;

/// The most byte budget `sb-memory` may set the scrollback, before a
/// quarter of the machine's memory caps it.
pub const SB_MEMORY_MAX: usize = SB_MEMORY_MAX_BOUND.value;

/// The most bytes of replies held before the host takes them.
pub const REPLIES_PENDING_MAX: usize = REPLIES_PENDING.value;

/// Image work an input call does before it stops, in a build with images.
#[cfg(feature = "images")]
pub(crate) const INPUT_WORK_MAX: u64 = INPUT_WORK.value as u64;

/// Reasons a terminal counts the image handlers' notes of, in a build with
/// images.
#[cfg(feature = "images")]
pub(crate) const IMAGE_NOTE_REASONS_MAX: usize = IMAGE_NOTE_REASONS.value;

/// Bytes of one image note's reason a terminal keeps, in a build with
/// images.
#[cfg(feature = "images")]
pub(crate) const IMAGE_NOTE_BYTES_MAX: usize = IMAGE_NOTE_BYTES.value;

/// Rows of one paragraph the bidirectional algorithm reads, in a build with
/// the bidi feature; a longer paragraph is drawn as in explicit mode
/// (ADR-1004 D3).
#[cfg(feature = "bidi")]
pub(crate) const BIDI_PARAGRAPH_ROWS_MAX: usize = BIDI_PARAGRAPH_ROWS.value;

/// The checkpoints the scroll record remembers the count at. A checkpoint
/// takes an entry only when the count changed since the previous entry,
/// so checkpoints taken while nothing scrolls cost none. 32 entries hold
/// the ages of several displays with three buffers each through a steady
/// stream of short scrolls. An age older than the oldest entry reads no
/// count, and its display redraws every moved row, as without the record.
pub(crate) const SCROLL_LOG: usize = SCROLL_LOG_BOUND.value;

/// The moves of rows the scroll record keeps. Moves of one range in one
/// direction between two checkpoints share an entry, so a program that
/// scrolls one region takes an entry or two for each frame. A display
/// older than the oldest move kept reads no moves, and redraws every
/// moved row, as without the record.
pub(crate) const MOVE_LOG: usize = MOVE_LOG_BOUND.value;

/// The most bytes of XTVERSION's text.
pub const VERSION_MAX: usize = VERSION.value;

/// The most capabilities in XTGETTCAP's table.
pub const TERMCAP_ENTRIES_MAX: usize = TERMCAP_ENTRIES.value;

/// The most bytes of a capability's name.
pub const TERMCAP_NAME_MAX: usize = TERMCAP_NAME.value;

/// The most bytes of a capability's value.
pub const TERMCAP_VALUE_MAX: usize = TERMCAP_VALUE.value;

/// The most names one XTGETTCAP request is answered for.
pub const XTGETTCAP_NAMES: usize = XTGETTCAP_NAMES_BOUND.value;

/// The most bytes of one XTGETTCAP reply.
pub const XTGETTCAP_REPLY_MAX: usize = XTGETTCAP_REPLY.value;

/// The most bytes of selection one OSC 52 sets, decoded: 512 KiB.
pub const CLIPBOARD_MAX: usize = CLIPBOARD.value;

/// The most bytes of vtium.conf text one OSC 50 trial of a look carries,
/// decoded: 4 KiB.
pub const LOOK_TRIAL_MAX: usize = LOOK_TRIAL.value;

/// Bytes the link store charges for the OSC 8 links it holds.
pub const LINKS_BYTES_MAX: usize = LINKS_BYTES.value;

/// The most pens XTPUSHSGR keeps.
pub const SGR_STACK_MAX: usize = SGR_STACK.value;

/// The most palettes XTPUSHCOLORS and OSC 30001 keep.
pub const COLOR_STACK_MAX: usize = COLOR_STACK.value;

/// The most sets of kitty keyboard protocol flags each screen keeps, the
/// set in force included.
pub const KEYBOARD_FLAGS_MAX: usize = KEYBOARD_FLAGS.value;

/// The most keys held whose release the kitty keyboard protocol owes.
pub const KEYS_HELD_MAX: usize = KEYS_HELD.value;

#[cfg(test)]
#[expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]
mod tests {
    use super::*;

    const BEGIN: &str = "<!-- bounds table: generated from src/bounds.rs -->\n";
    const END: &str = "<!-- end of bounds table -->\n";

    /// The README table, generated from [`BOUNDS`].
    fn table() -> String {
        let mut t = String::from(
            "| Bound | Value | What it bounds | Past it | Citation |\n|---|---|---|---|---|\n",
        );
        for b in &BOUNDS {
            t += &format!(
                "| `{}` | {} | {} | {} | {} |\n",
                b.name, b.value, b.what, b.past, b.cite
            );
        }
        t
    }

    #[test]
    fn readme_table_matches_bounds() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/README.md");
        let readme = std::fs::read_to_string(path).expect("README.md");
        let start = readme
            .find(BEGIN)
            .expect("README.md lacks the begin marker")
            + BEGIN.len();
        let end = readme.find(END).expect("README.md lacks the end marker");
        let want = table();
        if readme[start..end] == want {
            return;
        }
        if std::env::var_os("VTIUM_TERM_BLESS").is_some() {
            let fresh = format!("{}{want}{}", &readme[..start], &readme[end..]);
            std::fs::write(path, fresh).expect("rewrite README.md");
            return;
        }
        panic!(
            "README.md's bounds table differs from src/bounds.rs; \
             rerun with VTIUM_TERM_BLESS=1 to rewrite it. Generated:\n{want}"
        );
    }
}
