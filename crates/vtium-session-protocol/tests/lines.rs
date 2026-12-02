//! Every line vtium-term holds crosses the screen file whole: the session
//! process's writer takes it, the compositor's reader accepts it, and the
//! row it reads back holds the parts vtium-term's `Line::from_parts` builds
//! the same line from (ADR-1400 D4, "One process for each session").
//!
//! The lines come from vtium-term itself: every case of the conformance
//! corpus, streams that reach each part of a line, and streams from the
//! grammar with a resize partway through. Each frame's screen rows and the
//! rows above the screen it holds go through `ScreenWriter` and come back
//! through `ScreenFile`, with their sized runs, their fill, their order and
//! their selection. So a bound of the protocol that refuses or drops what
//! vtium-term really makes fails here. vtium-term is a dev-dependency only,
//! so the crate itself still depends on std and rustix alone.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]

// The seeded generator and the grammar of what programs write, shared with
// vtium-term's own tests. It names vtium-term's feature `images`, which
// this crate does not have.
#[allow(unexpected_cfgs, reason = "the module names vtium-term's features")]
#[path = "../../vtium-term/tests/common/mod.rs"]
mod common;

use std::ops::Range;
use std::os::fd::AsFd;

use common::{Rng, grammar_stream};
use vtium_session_protocol as wire;
use vtium_term as term;
use wire::{Extras, Layout, ScreenFile, ScreenWriter};

/// The conformance corpus: its list of cases and their streams.
const CORPUS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tools/conformance/corpus"
);

/// The start and the end of one of the replay interface's test commands.
const COMMAND: &[u8] = b"\x1b_tsm-test;";
const END: &[u8] = b"\x1b\\";

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Feeds `data` to `t` as the replay interface plays a case: the test
/// commands that change the grid or the scrollback's view run, and the
/// others are skipped. A stream that waits on the image helper, which this
/// test does not play, stops there.
fn play(t: &mut term::Terminal, mut data: &[u8]) {
    while let Some(start) = find(data, COMMAND) {
        let (before, rest) = data.split_at(start);
        if !feed(t, before) {
            return;
        }
        let text = &rest[COMMAND.len()..];
        let Some(end) = find(text, END) else {
            return;
        };
        command(t, &text[..end]);
        data = &text[end + END.len()..];
    }
    feed(t, data);
}

/// Feeds `data`, taking the replies; false when the terminal stopped with
/// no reply out.
fn feed(t: &mut term::Terminal, mut data: &[u8]) -> bool {
    while !data.is_empty() {
        let taken = t.input(data);
        let replied = !t.take_replies().is_empty();
        if taken == 0 && !replied {
            return false;
        }
        data = &data[taken..];
    }
    true
}

/// Runs the test commands `resize`, `sb-max`, `sb-up` and `sb-reset`.
fn command(t: &mut term::Terminal, text: &[u8]) {
    let text = String::from_utf8_lossy(text);
    let name = text.split(';').next().unwrap_or_default();
    let value = |key: &str| -> Option<usize> {
        text.split(';')
            .filter_map(|f| f.split_once('='))
            .find(|(k, _)| *k == key)
            .and_then(|(_, v)| v.parse().ok())
    };
    match name {
        "resize" => {
            if let (Some(c), Some(r)) = (value("c"), value("r")) {
                t.resize(c, r);
            }
        }
        "sb-max" => t.screen_mut().set_scrollback_max(value("n").unwrap_or(0)),
        "sb-up" => t.screen_mut().scroll_view_up(value("n").unwrap_or(1)),
        "sb-reset" => t.screen_mut().reset_view(),
        _ => {}
    }
}

// --- vtium-term's parts and the protocol's row --------------------------

fn n16(n: usize) -> u16 {
    u16::try_from(n).unwrap()
}

fn color_to(c: term::Color) -> wire::Color {
    match c {
        term::Color::Default => wire::Color::Default,
        term::Color::Indexed(i) => wire::Color::Indexed(i),
        term::Color::Rgb(term::Rgb { r, g, b }) => wire::Color::Rgb(wire::Rgb { r, g, b }),
    }
}

fn color_from(c: wire::Color) -> term::Color {
    match c {
        wire::Color::Default => term::Color::Default,
        wire::Color::Indexed(i) => term::Color::Indexed(i),
        wire::Color::Rgb(wire::Rgb { r, g, b }) => term::Color::Rgb(term::Rgb { r, g, b }),
    }
}

/// vtium-term's ten attribute flags, in the order of their bits.
const FLAGS: [term::Attrs; 10] = [
    term::Attrs::BOLD,
    term::Attrs::DIM,
    term::Attrs::ITALIC,
    term::Attrs::BLINK,
    term::Attrs::RAPID_BLINK,
    term::Attrs::INVERSE,
    term::Attrs::CONCEAL,
    term::Attrs::STRIKE,
    term::Attrs::OVERLINE,
    term::Attrs::PROTECTED,
];

const UNDERLINES: [term::UnderlineStyle; 6] = [
    term::UnderlineStyle::None,
    term::UnderlineStyle::Single,
    term::UnderlineStyle::Double,
    term::UnderlineStyle::Curly,
    term::UnderlineStyle::Dotted,
    term::UnderlineStyle::Dashed,
];

const SCRIPTS: [term::Script; 3] = [
    term::Script::Baseline,
    term::Script::Super,
    term::Script::Sub,
];

fn style_to(s: &term::Style) -> wire::Style {
    let flags = FLAGS
        .iter()
        .enumerate()
        .filter(|(_, f)| s.attrs.contains(**f))
        .fold(0u16, |bits, (i, _)| bits | 1 << i);
    let underline = UNDERLINES
        .iter()
        .position(|u| *u == s.attrs.underline())
        .unwrap();
    let script = SCRIPTS.iter().position(|x| *x == s.attrs.script()).unwrap();
    wire::Style {
        fg: color_to(s.fg),
        bg: color_to(s.bg),
        underline: color_to(s.underline_color),
        attrs: flags | n16(underline) << 10 | n16(script) << 13,
    }
}

fn style_from(s: &wire::Style) -> term::Style {
    let mut attrs = term::Attrs::empty();
    for (i, f) in FLAGS.iter().enumerate() {
        if s.attrs & 1 << i != 0 {
            attrs.insert(*f);
        }
    }
    attrs.set_underline(UNDERLINES[usize::from(s.attrs >> 10 & 0b111)]);
    attrs.set_script(SCRIPTS[usize::from(s.attrs >> 13 & 0b11)]);
    term::Style {
        fg: color_from(s.fg),
        bg: color_from(s.bg),
        underline_color: color_from(s.underline),
        attrs,
    }
}

fn width_to(w: term::Width) -> wire::Width {
    match w {
        term::Width::Narrow => wire::Width::Narrow,
        term::Width::Wide => wire::Width::Wide,
        term::Width::WideTail => wire::Width::WideTail,
        term::Width::Pad => wire::Width::Pad,
    }
}

fn width_from(w: wire::Width) -> term::Width {
    match w {
        wire::Width::Narrow => term::Width::Narrow,
        wire::Width::Wide => term::Width::Wide,
        wire::Width::WideTail => term::Width::WideTail,
        wire::Width::Pad => term::Width::Pad,
    }
}

fn size_to(s: term::LineSize) -> wire::LineSize {
    match s {
        term::LineSize::Single => wire::LineSize::Single,
        term::LineSize::DoubleWidth => wire::LineSize::DoubleWidth,
        term::LineSize::DoubleHeightTop => wire::LineSize::DoubleTop,
        term::LineSize::DoubleHeightBottom => wire::LineSize::DoubleBottom,
    }
}

fn size_from(s: wire::LineSize) -> term::LineSize {
    match s {
        wire::LineSize::Single => term::LineSize::Single,
        wire::LineSize::DoubleWidth => term::LineSize::DoubleWidth,
        wire::LineSize::DoubleTop => term::LineSize::DoubleHeightTop,
        wire::LineSize::DoubleBottom => term::LineSize::DoubleHeightBottom,
    }
}

fn cell_to(c: term::Cell) -> wire::Cell {
    wire::Cell {
        content: match c.content() {
            term::Content::Empty => wire::Content::Empty,
            term::Content::Char(ch) => wire::Content::Char(ch),
            term::Content::Cluster(o) => wire::Content::Cluster(o.get()),
        },
        width: width_to(c.width()),
        style: c.style().get(),
        link: c.link().get(),
        run: c.in_run(),
    }
}

fn cell_from(c: &wire::Cell) -> term::Cell {
    let content = match c.content {
        wire::Content::Empty => term::Content::Empty,
        wire::Content::Char(ch) => term::Content::Char(ch),
        wire::Content::Cluster(o) => term::Content::Cluster(term::ClusterOffset::new(o).unwrap()),
    };
    term::Cell::from_parts(
        content,
        width_from(c.width),
        term::StyleIndex::new(c.style),
        term::LinkIndex::new(c.link),
        c.run,
    )
}

fn run_to(r: term::SizedRun) -> wire::SizedRun {
    let s = r.size();
    wire::SizedRun {
        col: n16(r.col()),
        cols: u8::try_from(r.cols()).unwrap(),
        row: u8::try_from(r.row()).unwrap(),
        scale: s.scale,
        width: s.width,
        numerator: s.numerator,
        denominator: s.denominator,
        vertical: s.vertical,
        horizontal: s.horizontal,
    }
}

fn run_from(r: &wire::SizedRun) -> term::SizedRun {
    let size = term::TextSize {
        scale: r.scale,
        width: r.width,
        numerator: r.numerator,
        denominator: r.denominator,
        vertical: r.vertical,
        horizontal: r.horizontal,
    };
    term::SizedRun::from_parts(
        usize::from(r.col),
        usize::from(r.cols),
        usize::from(r.row),
        size,
    )
    .unwrap()
}

fn order_to(o: &term::RowOrderParts) -> wire::RowOrder {
    let marks = o
        .marks
        .iter()
        .map(|m| {
            let mut bits = 0;
            if m.rtl {
                bits |= wire::RowOrder::RTL;
            }
            if m.joins.before {
                bits |= wire::RowOrder::JOINS_BEFORE;
            }
            if m.joins.after {
                bits |= wire::RowOrder::JOINS_AFTER;
            }
            bits
        })
        .collect();
    wire::RowOrder {
        visual: o.visual.clone(),
        marks,
        rtl: o.rtl,
        box_mirror: o.box_mirror,
        paragraph: n16(o.paragraph.start)..n16(o.paragraph.end),
    }
}

fn order_from(o: &wire::RowOrder) -> term::RowOrderParts {
    term::RowOrderParts {
        visual: o.visual.clone(),
        marks: o
            .marks
            .iter()
            .map(|&m| term::ColumnMarks {
                rtl: m & wire::RowOrder::RTL != 0,
                joins: term::Joins {
                    before: m & wire::RowOrder::JOINS_BEFORE != 0,
                    after: m & wire::RowOrder::JOINS_AFTER != 0,
                },
            })
            .collect(),
        rtl: o.rtl,
        box_mirror: o.box_mirror,
        paragraph: usize::from(o.paragraph.start)..usize::from(o.paragraph.end),
    }
}

/// The protocol's row for `parts`, with its order and its selection.
fn row_to(
    parts: &term::LineParts,
    order: Option<&term::RowOrderParts>,
    selection: Range<usize>,
) -> wire::Row {
    wire::Row {
        cells: parts.cells.iter().copied().map(cell_to).collect(),
        styles: parts.styles.iter().map(style_to).collect(),
        links: parts.links.clone(),
        runs: parts.runs.iter().copied().map(run_to).collect(),
        order: order.map(order_to),
        arena: parts.arena.clone(),
        fill: parts.fill.get(),
        size: size_to(parts.size),
        wrapped: parts.wrapped,
        selection: n16(selection.start)..n16(selection.end),
    }
}

/// vtium-term's parts for `row`.
fn parts_from(row: &wire::Row) -> term::LineParts {
    term::LineParts {
        cells: row.cells.iter().map(cell_from).collect(),
        styles: row.styles.iter().map(style_from).collect(),
        links: row.links.clone(),
        arena: row.arena.clone(),
        runs: row.runs.iter().map(run_from).collect(),
        fill: term::StyleIndex::new(row.fill),
        size: size_from(row.size),
        wrapped: row.wrapped,
    }
}

// --- the crossing ------------------------------------------------------

/// What [`cross`] saw of the cases this card is about, so a test can show
/// that its streams reach each of them.
#[derive(Default, Debug)]
struct Seen {
    /// A sized run's text holds the most codepoints a cluster keeps.
    long_run_text: bool,
    /// A row's arena holds more than 17 bytes for each of its cells.
    dense_arena: bool,
    /// A row's arena holds the most bytes its cells allow.
    full_arena: bool,
    /// A row of fewer cells than the screen has a fill other than the
    /// default style.
    fill: bool,
    /// A cell is marked as part of a sized run.
    run_mark: bool,
    /// A row has fewer cells than the screen.
    short_row: bool,
    /// A row has an order.
    order: bool,
    /// A row above the screen is selected.
    selected_above: bool,
    /// A row's selection reaches past its cells.
    selected_past_cells: bool,
    /// A row's order has more entries than the row has cells.
    order_past_cells: bool,
}

impl Seen {
    fn note(&mut self, row: &wire::Row, cols: usize, above: bool) {
        for cell in &row.cells {
            self.run_mark |= cell.run;
            if let (true, wire::Content::Cluster(o)) = (cell.run, cell.content) {
                let n = row.cluster(o).map_or(0, |s| s.chars().count());
                self.long_run_text |= n == wire::CLUSTER_MAX;
            }
        }
        self.dense_arena |= row.arena.len() > 17 * row.cells.len();
        self.full_arena |= !row.cells.is_empty()
            && row.arena.len() == wire::ARENA_BYTES_PER_CELL * row.cells.len();
        self.fill |= row.cells.len() < cols && row.fill != 0;
        self.short_row |= row.cells.len() < cols;
        self.order |= row.order.is_some();
        self.selected_above |= above && !row.selection.is_empty();
        self.selected_past_cells |= usize::from(row.selection.end) > row.cells.len();
        self.order_past_cells |= row
            .order
            .as_ref()
            .is_some_and(|o| o.visual.len() > row.cells.len());
    }
}

/// The screen's rows and the rows above it of `t`'s frame go through a
/// screen file and come back as they went: the rows the reader gives equal
/// the rows the writer took, and each holds the parts of its line and its
/// order, which vtium-term builds a line and an order from again.
fn cross(t: &term::Terminal, what: &str, seen: &mut Seen) {
    let screen = t.screen();
    let reach = term::Reach {
        above: term::ROWS_MAX,
        ..term::Reach::default()
    };
    let frame = screen.frame_reaching(t.palette(), term::Age::NEVER, reach);
    let (cols, rows) = (frame.cols(), frame.rows());
    let layout = Layout {
        cols: n16(cols),
        rows: n16(rows),
    };
    let writer = ScreenWriter::new(layout).unwrap();

    let order = frame.order().to_parts();
    let mut screen_rows = Vec::new();
    for y in 0..rows {
        let line = frame.line(y).unwrap();
        let selection = frame.selection().get(y).cloned().unwrap_or(0..0);
        let row_order = order.get(y).cloned().flatten();
        let row = row_to(&line.to_parts(), row_order.as_ref(), selection);
        writer
            .write_row(n16(y), &row)
            .unwrap_or_else(|e| panic!("{what}: row {y} not written: {e}"));
        seen.note(&row, cols, false);
        screen_rows.push((line, row_order, row));
    }

    let above = frame.lines_above();
    let (selection_above, _) = frame.selection_beyond();
    let (order_above, _) = frame.order_beyond();
    let order_above = order_above.to_parts();
    let mut above_rows = Vec::new();
    for (i, line) in above.iter().enumerate() {
        let selection = selection_above.get(i).cloned().unwrap_or(0..0);
        let row_order = order_above.get(i).cloned().flatten();
        let row = row_to(&line.to_parts(), row_order.as_ref(), selection);
        writer
            .write_row_above(n16(i), &row)
            .unwrap_or_else(|e| panic!("{what}: row {i} above not written: {e}"));
        seen.note(&row, cols, true);
        above_rows.push((*line, row_order, row));
    }
    let n = n16(above.len());
    writer
        .write_extras(&Extras {
            above: n,
            above_changed: 0..n,
            above_placements: 0,
            hints: 0,
        })
        .unwrap();

    let file = ScreenFile::open(writer.as_fd().try_clone_to_owned().unwrap(), layout).unwrap();
    let message = wire::Frame {
        first: 0,
        end: n16(rows),
        cursor: wire::Cursor::default(),
        reverse: false,
        palette: false,
        placements: 0,
        hovered: None,
    };
    let read = file
        .rows(&message)
        .unwrap_or_else(|e| panic!("{what}: the screen's rows refused: {e}"));
    let extras = file.extras().unwrap();
    let read_above = file
        .rows_above(&extras)
        .unwrap_or_else(|e| panic!("{what}: the rows above refused: {e}"));

    let all = screen_rows.iter().zip(read).map(|(w, r)| (w, r, "row"));
    let all_above = above_rows
        .iter()
        .zip(read_above)
        .map(|(w, r)| (w, r, "row above"));
    for (i, ((line, row_order, written), read, place)) in all.chain(all_above).enumerate() {
        let what = format!("{what}: {place} {i}");
        assert_eq!(&read, written, "{what}");
        let parts = parts_from(&read);
        assert_eq!(parts, line.to_parts(), "{what}");
        term::Line::from_parts(line.id(), parts)
            .unwrap_or_else(|e| panic!("{what}: vtium-term refused it: {e}"));
        assert_eq!(read.order.as_ref().map(order_from), *row_order, "{what}");
    }
}

/// A terminal of `cols` by `rows` that keeps 1000 lines of scrollback.
fn terminal(cols: usize, rows: usize) -> term::Terminal {
    let mut t = term::Terminal::new(cols, rows, 1000);
    t.screen_mut().set_scrollback_max(1000);
    t
}

/// Selects from the top of the view `up` lines back to the bottom of the
/// screen, so the rows above the screen carry a selection.
fn select_back(t: &mut term::Terminal, up: usize) {
    let screen = t.screen_mut();
    let (cols, rows) = (screen.cols(), screen.rows());
    screen.scroll_view_up(up);
    screen.select_start(0, 0);
    screen.reset_view();
    screen.select_to(cols.saturating_sub(1), rows.saturating_sub(1));
}

// --- the tests ---------------------------------------------------------

#[test]
fn every_line_the_corpus_ends_with_crosses_the_screen_file() {
    let list = std::fs::read_to_string(format!("{CORPUS}/cases.list")).expect("cases.list");
    let mut seen = Seen::default();
    let mut cases = 0;
    for entry in list.lines().filter(|l| !l.starts_with('#')) {
        let [name, cols, rows] = entry.split_whitespace().collect::<Vec<_>>()[..] else {
            continue;
        };
        // A case kept as a `.case` file is generated, and has no stream.
        let Ok(bytes) = std::fs::read(format!("{CORPUS}/cases/{name}.bin")) else {
            continue;
        };
        let mut t = terminal(cols.parse().unwrap(), rows.parse().unwrap());
        play(&mut t, &bytes);
        cross(&t, name, &mut seen);
        cases += 1;
    }
    assert!(cases > 150, "the corpus lists {cases} cases");
}

/// `n` codepoints of `a`: one run's text of `n` clusters.
fn letters(n: usize) -> String {
    "a".repeat(n)
}

/// `e` and 31 combining marks: a cluster of the most codepoints a cell
/// keeps, 63 bytes.
fn long_cluster() -> String {
    core::iter::once('e')
        .chain(core::iter::repeat_n('\u{301}', 31))
        .collect()
}

/// An emoji and 31 variation selectors of 4 bytes each: a cluster of the
/// most bytes a cell keeps, 128 and its length byte.
fn widest_cluster() -> String {
    core::iter::once('\u{1F600}')
        .chain(core::iter::repeat_n('\u{E0100}', 31))
        .collect()
}

/// Streams that make each case this card is about, and the parts of a
/// line vtium-term's own parts test reaches.
fn streams() -> Vec<(&'static str, String)> {
    let long = long_cluster();
    vec![
        (
            "long text in sized runs",
            format!(
                "\x1b]66;n=1:d=2:w=7;{}\x1b\\\r\n\x1b]66;n=1:d=2:w=1;{}\x1b\\\r\n\x1b]66;n=1:d=2:w=1;{}\x1b\\\r\n\x1b]66;s=2:w=3;{}\x1b\\\r\n\r\n\r\n\r\n\r\n",
                letters(255),
                long,
                widest_cluster(),
                letters(200),
            ),
        ),
        (
            "long clusters rewrapped",
            format!(
                "{}{}\r\n{}\r\n{}\r\n\r\n\r\n\r\n",
                long.repeat(7),
                letters(150),
                long.repeat(5),
                widest_cluster().repeat(3),
            ),
        ),
        (
            "a fill kept in the scrollback",
            "\x1b[41m\x1b[Kone\r\n\x1b[42mtwo\x1b[K\r\n\x1b[0m\x1b]8;;x\x1b\\three\x1b]8;;\x1b\\\r\n\r\n\r\n\r\n\r\n"
                .to_owned(),
        ),
        (
            "sized runs",
            "a\x1b]66;s=2;AB\x1b\\b\x1b]66;w=3;xyz\x1b\\\x1b]66;s=3:w=2;Q\x1b\\\x1b]66;n=1:d=2:v=2:h=1;h\x1b\\\r\n\r\n\r\n\r\n\r\n\r\n"
                .to_owned(),
        ),
        (
            "styles and links",
            "\x1b[1;31mred\x1b[0m \x1b]8;;https://a.example\x1b\\link\x1b]8;;\x1b\\ \x1b[4:3;58;5;2mcurl\x1b[0m \x1b[44mblue\x1b[K"
                .to_owned(),
        ),
        (
            "clusters and wide characters",
            "e\u{301}\u{302} \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} \u{4E2D}\u{6587}\u{2764}\u{FE0F}\u{1F1FA}\u{1F1F8}\r\n\r\n\r\n\r\n"
                .to_owned(),
        ),
        (
            "line sizes",
            "\x1b#6wide\r\n\x1b#3top\r\n\x1b#4top\r\n\x1b#5single\x1b]66;w=2;ab\x1b\\\r\n\r\n\r\n\r\n"
                .to_owned(),
        ),
        (
            "right-to-left text",
            "abc \u{5E9}\u{5DC}\u{5D5}\u{5DD} (1) def\r\n\u{645}\u{631}\u{62D}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}\r\n\x1b[?2501h\u{5D0}\u{5D1} ab\r\n\x1b[2 k\x1b[?2500h\u{250C}\u{2500}\u{2510} \u{5D0}\r\n\r\n\r\n\r\n"
                .to_owned(),
        ),
        (
            "placeholders",
            format!(
                "{}\x1b[38;5;42m\u{10EEEE}\u{305}\u{305}\u{10EEEE}\u{305}\u{30D}\u{10EEEE}\u{30D}\u{305}\u{30E}\x1b[0m\r\n\r\n\r\n\r\n",
                long
            ),
        ),
    ]
}

#[test]
fn every_part_of_a_line_crosses_the_screen_file() {
    let mut seen = Seen::default();
    for (name, stream) in streams() {
        for (cols, rows) in [(80, 4), (24, 4), (9, 3)] {
            let mut t = terminal(cols, rows);
            play(&mut t, stream.as_bytes());
            cross(&t, &format!("{name} at {cols}x{rows}"), &mut seen);
            select_back(&mut t, 3);
            cross(&t, &format!("{name} selected"), &mut seen);
            // A rewrap to another width, and back, builds rows from rows.
            t.resize(cols / 2 + 1, rows);
            cross(&t, &format!("{name} rewrapped narrower"), &mut seen);
            t.resize(cols + 7, rows + 1);
            cross(&t, &format!("{name} rewrapped wider"), &mut seen);
        }
    }
    // The streams reach every case the protocol once refused or dropped.
    assert!(seen.long_run_text, "{seen:?}");
    assert!(seen.dense_arena, "{seen:?}");
    assert!(seen.full_arena, "{seen:?}");
    assert!(seen.fill, "{seen:?}");
    assert!(seen.run_mark, "{seen:?}");
    assert!(seen.short_row, "{seen:?}");
    assert!(seen.order, "{seen:?}");
    assert!(seen.selected_above, "{seen:?}");
    assert!(seen.selected_past_cells, "{seen:?}");
    assert!(seen.order_past_cells, "{seen:?}");
}

#[test]
fn every_line_of_streams_from_the_grammar_crosses_the_screen_file() {
    let mut seen = Seen::default();
    for seed in 0..common::seeds(300) {
        let mut rng = Rng(seed);
        let len = 1 + rng.below(600);
        let stream = grammar_stream(&mut rng, len);
        let mut t = terminal(13, 5);
        t.screen_mut().set_scrollback_max(40);
        let cut = rng.below(stream.len() + 1);
        play(&mut t, &stream[..cut]);
        cross(&t, &format!("seed {seed}, before the resize"), &mut seen);
        t.resize(1 + rng.below(20), 1 + rng.below(6));
        play(&mut t, &stream[cut..]);
        cross(&t, &format!("seed {seed}"), &mut seen);
    }
}
