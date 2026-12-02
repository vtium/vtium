//! Lines and drawing orders taken apart and built again, as a process that
//! holds no terminal builds the rows it draws from what crosses to it
//! (ADR-1400 D4, "One process for each session").
//!
//! Every line the conformance corpus ends with, every line of a set of
//! streams that reach each part of a line, and every line of streams from
//! the grammar comes back from its parts: it draws the same cells, and its
//! parts are the parts it was built from. A frame drawn from the rebuilt
//! lines, and in a build with the bidi feature from the rebuilt order,
//! draws every cell as the terminal's own frame does. Each check
//! `Line::from_parts`, `Order::from_parts` and `SizedRun::from_parts` make
//! has a case that only it refuses.
mod common;

use common::{Rng, grammar_stream};
use vtium_term::{
    Age, COLUMNS_MAX, Cell, ClusterOffset, Content, Frame, Line, LineFlags, LineId, LineParts,
    LinkIndex, PartsError, SizedRun, StyleIndex, Terminal, TextSize, Width,
};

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
/// others are skipped. The replies are taken as they come. A stream that
/// waits on the image helper, which this test does not play, stops there.
fn play(t: &mut Terminal, mut data: &[u8]) {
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
fn feed(t: &mut Terminal, mut data: &[u8]) -> bool {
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
fn command(t: &mut Terminal, text: &[u8]) {
    let text = String::from_utf8_lossy(text);
    let mut fields = text.split(';');
    let name = fields.next().unwrap_or_default();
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

/// Checks that `back`, built from `line`'s parts, draws the cells `line`
/// draws, past its end too, with its runs, size, wrap flag and fill, and
/// counts the cluster bytes `line` counts in no more memory.
fn same_cells(line: &Line, back: &Line, cols: usize, what: &str) {
    assert_eq!(back.id(), line.id(), "{what}");
    assert_eq!(back.len(), line.len(), "{what}");
    assert_eq!(back.flags().size(), line.flags().size(), "{what}");
    assert_eq!(
        back.flags().contains(LineFlags::WRAPPED),
        line.flags().contains(LineFlags::WRAPPED),
        "{what}"
    );
    assert_eq!(back.fill(), line.fill(), "{what}");
    assert_eq!(back.runs(), line.runs(), "{what}");
    assert_eq!(back.cluster_bytes(), line.cluster_bytes(), "{what}");
    assert!(back.heap_bytes() <= line.heap_bytes(), "{what}");
    fn drawn(l: &Line, col: usize) -> impl PartialEq + core::fmt::Debug + '_ {
        let c = l.cell(col);
        (
            l.glyph(c),
            c.width(),
            l.style(c),
            l.link(c),
            c.in_run(),
            l.run_at(col),
        )
    }
    for col in 0..cols.max(line.len()) {
        assert_eq!(drawn(back, col), drawn(line, col), "{what}: column {col}");
    }
}

/// Every line of `t`'s scrollback and screen comes back from its parts,
/// and the frame drawn from the rebuilt lines and order draws every cell
/// as `t`'s frame does.
fn check(t: &Terminal, what: &str) {
    let screen = t.screen();
    for (i, line) in screen.scrollback().chain(screen.lines()).enumerate() {
        let parts = line.to_parts();
        let back = Line::from_parts(line.id(), parts.clone())
            .unwrap_or_else(|e| panic!("{what}: line {i} refused: {e}"));
        assert_eq!(back.to_parts(), parts, "{what}: line {i}");
        same_cells(line, &back, screen.cols(), &format!("{what}: line {i}"));
    }
    let frame = screen.frame(t.palette(), Age::NEVER);
    let lines: Vec<Line> = (0..frame.rows())
        .filter_map(|r| frame.line(r))
        .map(|l| Line::from_parts(l.id(), l.to_parts()).expect("a frame's line"))
        .collect();
    let rebuilt = Frame::new(
        lines.iter().collect(),
        screen.damage(),
        t.palette(),
        Age::NEVER,
        frame.cursor(),
        frame.reverse(),
    )
    .with_selection(frame.selection().to_vec());
    #[cfg(feature = "bidi")]
    let rebuilt = {
        let order = vtium_term::Order::from_parts(frame.order().to_parts(), frame.cols())
            .unwrap_or_else(|e| panic!("{what}: order refused: {e}"));
        assert_eq!(&order, frame.order(), "{what}");
        rebuilt.with_order(order)
    };
    for row in 0..frame.rows() {
        assert!(
            rebuilt.cells(row).eq(frame.cells(row)),
            "{what}: frame row {row} draws differently"
        );
    }
}

#[test]
fn every_line_the_corpus_ends_with_comes_back_from_its_parts() {
    let list = std::fs::read_to_string(format!("{CORPUS}/cases.list")).expect("cases.list");
    let mut cases = 0;
    for entry in list.lines().filter(|l| !l.starts_with('#')) {
        let [name, cols, rows] = entry.split_whitespace().collect::<Vec<_>>()[..] else {
            continue;
        };
        // A case kept as a `.case` file is generated, and has no stream.
        let Ok(bytes) = std::fs::read(format!("{CORPUS}/cases/{name}.bin")) else {
            continue;
        };
        let mut t = Terminal::new(cols.parse().unwrap(), rows.parse().unwrap(), 1000);
        play(&mut t, &bytes);
        check(&t, name);
        cases += 1;
    }
    assert!(cases > 150, "the corpus lists {cases} cases");
}

/// Streams that reach each part of a line: styles and links, clusters and
/// wide characters, sized runs, the line sizes, a fill kept in the
/// scrollback, right-to-left text and kitty's placeholders.
const STREAMS: &[(&str, &str)] = &[
    (
        "styles and links",
        "\x1b[1;31mred\x1b[0m \x1b]8;;https://a.example\x1b\\link\x1b]8;;\x1b\\ \x1b[4:3;58;5;2mcurl\x1b[0m \x1b[44mblue\x1b[K",
    ),
    (
        "clusters and wide characters",
        "e\u{301}\u{302} \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} \u{4E2D}\u{6587}\u{2764}\u{FE0F}\u{1F1FA}\u{1F1F8}",
    ),
    (
        "sized runs",
        "a\x1b]66;s=2;AB\x1b\\b\x1b]66;w=3;xyz\x1b\\\x1b]66;s=3:w=2;Q\x1b\\\x1b]66;n=1:d=2:v=2:h=1;h\x1b\\",
    ),
    (
        "line sizes",
        "\x1b#6wide\r\n\x1b#3top\r\n\x1b#4top\r\n\x1b#5single\x1b]66;w=2;ab\x1b\\",
    ),
    (
        "fill kept in the scrollback",
        "\x1b[41m\x1b[Kone\r\n\x1b[42mtwo\x1b[K\r\n\x1b[0m\x1b]8;;x\x1b\\three\x1b]8;;\x1b\\\r\n\r\n\r\n\r\n\r\n",
    ),
    (
        "right-to-left text",
        "abc \u{5E9}\u{5DC}\u{5D5}\u{5DD} (1) def\r\n\u{645}\u{631}\u{62D}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}\r\n\x1b[?2501h\u{5D0}\u{5D1} ab\r\n\x1b[2 k\x1b[?2500h\u{250C}\u{2500}\u{2510} \u{5D0}",
    ),
    (
        "placeholders",
        "\x1b[38;5;42m\u{10EEEE}\u{305}\u{305}\u{10EEEE}\u{305}\u{30D}\u{10EEEE}\u{30D}\u{305}\u{30E}\x1b[0m",
    ),
];

#[test]
fn every_part_of_a_line_comes_back_from_its_parts() {
    for &(name, stream) in STREAMS {
        for (cols, rows) in [(24, 4), (9, 3), (80, 6)] {
            let mut t = Terminal::new(cols, rows, 100);
            play(&mut t, stream.as_bytes());
            check(&t, &format!("{name} at {cols}x{rows}"));
            // A rewrap to another width, and back, builds rows from rows.
            t.resize(cols / 2 + 1, rows);
            check(&t, &format!("{name} rewrapped narrower"));
            t.resize(cols + 7, rows + 1);
            check(&t, &format!("{name} rewrapped wider"));
        }
    }
}

#[test]
fn every_line_of_streams_from_the_grammar_comes_back_from_its_parts() {
    for seed in 0..common::seeds(300) {
        let mut rng = Rng(seed);
        let len = 1 + rng.below(600);
        let stream = grammar_stream(&mut rng, len);
        let mut t = Terminal::new(13, 5, 40);
        let cut = rng.below(stream.len() + 1);
        play(&mut t, &stream[..cut]);
        check(&t, &format!("seed {seed}, before the resize"));
        t.resize(1 + rng.below(20), 1 + rng.below(6));
        play(&mut t, &stream[cut..]);
        check(&t, &format!("seed {seed}"));
    }
}

#[test]
fn a_sized_run_from_its_parts_is_the_run_the_terminal_made() {
    for &(_, stream) in STREAMS {
        let mut t = Terminal::new(30, 6, 10);
        play(&mut t, stream.as_bytes());
        for line in t.screen().lines() {
            for &run in line.runs() {
                assert_eq!(
                    SizedRun::from_parts(run.col(), run.cols(), run.row(), run.size()),
                    Some(run)
                );
            }
        }
    }
}

/// A line that holds a style, a link, a cluster, a wide character and a
/// sized run, and its parts.
fn sample() -> (Line, LineParts) {
    let mut t = Terminal::new(12, 3, 0);
    t.input("\x1b[31ma\x1b]8;;https://a.example\x1b\\b\x1b]8;;\x1b\\e\u{301}\u{4E2D}\x1b]66;s=2;Z\x1b\\".as_bytes());
    let line = t.screen().lines()[0].clone();
    let parts = line.to_parts();
    assert!(!parts.styles.is_empty() && !parts.links.is_empty() && !parts.arena.is_empty());
    assert!(parts.cells.iter().any(|c| c.width() == Width::Wide));
    assert_eq!(parts.runs.len(), 1);
    (line, parts)
}

/// `from_parts` of the sample's parts after `plant`.
fn planted(plant: impl FnOnce(&mut LineParts)) -> Result<Line, PartsError> {
    let (_, mut parts) = sample();
    plant(&mut parts);
    Line::from_parts(LineId::new(1), parts)
}

/// The column of the sample's first cell that holds a cluster, and its
/// offset.
fn cluster_cell(parts: &LineParts) -> (usize, u32) {
    parts
        .cells
        .iter()
        .enumerate()
        .find_map(|(col, c)| match c.content() {
            Content::Cluster(o) if !c.in_run() => Some((col, o.get())),
            _ => None,
        })
        .expect("a cluster")
}

/// `cell` with its content, style or link replaced.
fn with(cell: Cell, content: Content, width: Width, style: u16, link: u16) -> Cell {
    Cell::from_parts(
        content,
        width,
        StyleIndex::new(style),
        LinkIndex::new(link),
        cell.in_run(),
    )
}

#[test]
fn the_sample_comes_back_from_its_parts() {
    let (line, parts) = sample();
    let back = Line::from_parts(line.id(), parts).unwrap();
    same_cells(&line, &back, 12, "the sample");
}

#[test]
fn a_line_wider_than_a_screen_is_refused() {
    let parts = LineParts {
        cells: vec![Cell::BLANK; COLUMNS_MAX + 1],
        ..LineParts::default()
    };
    assert_eq!(
        Line::from_parts(LineId::new(0), parts).err(),
        Some(PartsError::Cells)
    );
    let parts = LineParts {
        cells: vec![Cell::BLANK; COLUMNS_MAX],
        ..LineParts::default()
    };
    assert!(Line::from_parts(LineId::new(0), parts).is_ok());
}

#[test]
fn tables_larger_than_the_cells_can_name_are_refused() {
    assert_eq!(
        planted(|p| {
            let extra = p.cells.len() + 2 - p.styles.len();
            p.styles.extend(vec![p.styles[0]; extra]);
        })
        .err(),
        Some(PartsError::Styles)
    );
    assert!(
        planted(|p| {
            let extra = p.cells.len() + 1 - p.styles.len();
            p.styles.extend(vec![p.styles[0]; extra]);
        })
        .is_ok()
    );
    assert_eq!(
        planted(|p| {
            let extra = p.cells.len() + 1 - p.links.len();
            p.links.extend(vec![7; extra]);
        })
        .err(),
        Some(PartsError::Links)
    );
}

#[test]
fn an_index_past_its_table_is_refused() {
    assert_eq!(
        planted(|p| {
            let past = p.styles.len() as u16 + 1;
            p.cells[0] = with(p.cells[0], Content::Char('a'), Width::Narrow, past, 0);
        })
        .err(),
        Some(PartsError::StyleIndex)
    );
    assert_eq!(
        planted(|p| p.fill = StyleIndex::new(p.styles.len() as u16 + 1)).err(),
        Some(PartsError::StyleIndex)
    );
    assert!(planted(|p| p.fill = StyleIndex::new(p.styles.len() as u16)).is_ok());
    assert_eq!(
        planted(|p| {
            let past = p.links.len() as u16 + 1;
            p.cells[0] = with(p.cells[0], Content::Char('a'), Width::Narrow, 0, past);
        })
        .err(),
        Some(PartsError::LinkIndex)
    );
}

#[test]
fn an_arena_that_is_not_a_chain_of_clusters_is_refused() {
    assert_eq!(
        planted(|p| {
            p.arena.pop();
        })
        .err(),
        Some(PartsError::Arena)
    );
    assert_eq!(
        planted(|p| {
            let (_, o) = cluster_cell(p);
            p.arena[o as usize + 1] = 0xff;
        })
        .err(),
        Some(PartsError::Arena)
    );
    assert_eq!(planted(|p| p.arena.push(0)).err(), Some(PartsError::Arena));
}

#[test]
fn a_cluster_named_by_no_cell_or_by_two_is_refused() {
    // an offset inside a cluster
    assert_eq!(
        planted(|p| {
            let (col, o) = cluster_cell(p);
            let inside = Content::Cluster(ClusterOffset::new(o + 1).unwrap());
            p.cells[col] = with(p.cells[col], inside, Width::Narrow, 0, 0);
        })
        .err(),
        Some(PartsError::ClusterOffset)
    );
    // two cells naming one cluster
    assert_eq!(
        planted(|p| {
            let (col, o) = cluster_cell(p);
            let named = Content::Cluster(ClusterOffset::new(o).unwrap());
            let other = if col == 0 { 1 } else { 0 };
            p.cells[other] = with(p.cells[other], named, Width::Narrow, 0, 0);
        })
        .err(),
        Some(PartsError::ClusterOffset)
    );
    // a cluster no cell names
    assert_eq!(
        planted(|p| p.arena.extend_from_slice(b"\x03e\xcc\x81")).err(),
        Some(PartsError::ClusterOffset)
    );
}

#[test]
fn a_cluster_longer_than_a_cell_keeps_is_refused() {
    let cluster = |marks: usize| {
        let mut s = String::from("e");
        s.extend(std::iter::repeat_n('\u{301}', marks));
        s
    };
    let line = |s: &str| {
        let mut arena = vec![s.len() as u8];
        arena.extend_from_slice(s.as_bytes());
        let cell = Cell::from_parts(
            Content::Cluster(ClusterOffset::new(0).unwrap()),
            Width::Narrow,
            StyleIndex::new(0),
            LinkIndex::new(0),
            false,
        );
        let parts = LineParts {
            cells: vec![cell],
            arena,
            ..LineParts::default()
        };
        Line::from_parts(LineId::new(0), parts)
    };
    let most = cluster(vtium_term::CLUSTER_MAX - 1);
    assert_eq!(
        line(&most).map(|l| l.glyph(l.cell(0)) == vtium_term::Glyph::Cluster(&most)),
        Ok(true)
    );
    assert_eq!(
        line(&cluster(vtium_term::CLUSTER_MAX)).err(),
        Some(PartsError::ClusterLength)
    );
    #[cfg(feature = "images")]
    {
        let head = "\u{10EEEE}\u{305}\u{305}\u{305}";
        assert!(line(head).is_ok());
        assert_eq!(
            line(&format!("{head}\u{305}")).err(),
            Some(PartsError::ClusterLength)
        );
    }
}

#[test]
fn a_wide_characters_cells_apart_are_refused() {
    let wide_at = |p: &LineParts| {
        p.cells
            .iter()
            .position(|c| c.width() == Width::Wide)
            .unwrap()
    };
    assert_eq!(
        planted(|p| {
            let at = wide_at(p) + 1;
            p.cells[at] = with(p.cells[at], Content::Empty, Width::Narrow, 0, 0);
        })
        .err(),
        Some(PartsError::Wide)
    );
    assert_eq!(
        planted(|p| {
            let at = wide_at(p);
            p.cells[at] = with(p.cells[at], Content::Char('x'), Width::Narrow, 0, 0);
        })
        .err(),
        Some(PartsError::Wide)
    );
}

#[test]
fn runs_out_of_order_overlapping_or_past_the_cells_are_refused() {
    let size = |s: u8| TextSize {
        scale: s,
        ..TextSize::NORMAL
    };
    assert_eq!(
        planted(|p| {
            let run = p.runs[0];
            p.runs.insert(0, run);
        })
        .err(),
        Some(PartsError::Runs)
    );
    assert_eq!(
        planted(|p| p.runs[0] = SizedRun::from_parts(p.cells.len() - 1, 2, 0, size(2)).unwrap())
            .err(),
        Some(PartsError::Runs)
    );
    assert_eq!(
        planted(|p| {
            let run = p.runs[0];
            let before = SizedRun::from_parts(run.col() + 1, 2, 0, size(2)).unwrap();
            p.runs.push(before);
        })
        .err(),
        Some(PartsError::Runs)
    );
}

#[test]
fn run_marks_out_of_step_with_the_runs_are_refused() {
    assert_eq!(
        planted(|p| {
            let col = p.runs[0].col();
            let c = p.cells[col];
            p.cells[col] = Cell::from_parts(c.content(), c.width(), c.style(), c.link(), false);
        })
        .err(),
        Some(PartsError::RunMarks)
    );
    assert_eq!(
        planted(|p| {
            let c = p.cells[0];
            p.cells[0] = Cell::from_parts(c.content(), c.width(), c.style(), c.link(), true);
        })
        .err(),
        Some(PartsError::RunMarks)
    );
    assert_eq!(
        planted(|p| p.runs.clear()).err(),
        Some(PartsError::RunMarks)
    );
}

#[test]
fn a_sized_run_osc_66_never_writes_is_refused() {
    let ok = TextSize {
        scale: 2,
        ..TextSize::NORMAL
    };
    assert!(SizedRun::from_parts(0, 2, 1, ok).is_some());
    assert!(SizedRun::from_parts(0, 4, 0, ok).is_some());
    let refused = [
        (0, 2, 2, ok),
        (0, 3, 0, ok),
        (0, 6, 0, ok),
        (COLUMNS_MAX - 1, 2, 0, ok),
        (0, 1, 0, TextSize::NORMAL),
        (0, 0, 0, TextSize { scale: 0, ..ok }),
        (0, 16, 0, TextSize { scale: 8, ..ok }),
        (0, 16, 0, TextSize { width: 8, ..ok }),
        (0, 6, 0, TextSize { width: 3, ..ok }.with_keys(16, 0, 0, 0)),
        (0, 2, 0, ok.with_keys(0, 16, 0, 0)),
        (0, 2, 0, ok.with_keys(3, 3, 0, 0)),
        (0, 2, 0, ok.with_keys(0, 0, 3, 0)),
        (0, 2, 0, ok.with_keys(0, 0, 0, 3)),
    ];
    for (col, cols, row, size) in refused {
        assert_eq!(
            SizedRun::from_parts(col, cols, row, size),
            None,
            "{col} {cols} {row} {size:?}"
        );
    }
    let set = TextSize { width: 3, ..ok };
    assert!(SizedRun::from_parts(0, 6, 0, set).is_some());
    assert!(SizedRun::from_parts(0, 4, 0, set).is_none());
}

/// A size with the fraction and the alignment keys set.
trait Keys {
    fn with_keys(self, n: u8, d: u8, v: u8, h: u8) -> Self;
}

impl Keys for TextSize {
    fn with_keys(self, n: u8, d: u8, v: u8, h: u8) -> Self {
        TextSize {
            numerator: n,
            denominator: d,
            vertical: v,
            horizontal: h,
            ..self
        }
    }
}

#[test]
fn a_cluster_offset_past_what_a_cell_holds_is_refused() {
    assert_eq!(
        ClusterOffset::new((1 << 21) - 1).map(ClusterOffset::get),
        Some((1 << 21) - 1)
    );
    assert_eq!(ClusterOffset::new(1 << 21), None);
}

#[cfg(feature = "bidi")]
mod order {
    use vtium_term::{ColumnMarks, Joins, Order, PartsError, RowOrderParts};

    /// A row of three columns drawn reversed, its paragraph rows 0 and 1.
    fn row() -> RowOrderParts {
        RowOrderParts {
            visual: vec![2, 1, 0],
            marks: vec![
                ColumnMarks {
                    rtl: true,
                    joins: Joins {
                        before: true,
                        after: false,
                    },
                };
                3
            ],
            rtl: true,
            box_mirror: false,
            paragraph: 0..2,
        }
    }

    fn order(plant: impl FnOnce(&mut RowOrderParts)) -> Result<Order, PartsError> {
        let mut r = row();
        plant(&mut r);
        Order::from_parts(vec![Some(r), Some(row()), None], 4)
    }

    #[test]
    fn an_order_comes_back_from_its_parts() {
        let o = order(|_| {}).unwrap();
        assert_eq!(o.to_parts(), vec![Some(row()), Some(row()), None]);
    }

    #[test]
    fn an_order_that_is_not_a_permutation_is_refused() {
        assert_eq!(
            order(|r| r.visual = vec![2, 2, 0]).err(),
            Some(PartsError::Permutation)
        );
        assert_eq!(
            order(|r| r.visual = vec![3, 1, 0]).err(),
            Some(PartsError::Permutation)
        );
    }

    #[test]
    fn an_order_wider_than_its_row_or_its_marks_is_refused() {
        assert_eq!(
            order(|r| {
                r.visual = vec![4, 3, 2, 1, 0];
                r.marks = vec![ColumnMarks::default(); 5];
            })
            .err(),
            Some(PartsError::OrderWidth)
        );
        assert_eq!(
            order(|r| {
                r.marks.pop();
            })
            .err(),
            Some(PartsError::OrderWidth)
        );
    }

    #[test]
    fn a_paragraph_that_does_not_hold_its_row_is_refused() {
        assert_eq!(
            order(|r| r.paragraph = 1..2).err(),
            Some(PartsError::Paragraph)
        );
        assert_eq!(
            order(|r| r.paragraph = 0..4).err(),
            Some(PartsError::Paragraph)
        );
        let backwards = core::ops::Range { start: 2, end: 1 };
        assert_eq!(
            order(|r| r.paragraph = backwards).err(),
            Some(PartsError::Paragraph)
        );
        assert!(order(|r| r.paragraph = 0..0).is_ok());
    }
}
