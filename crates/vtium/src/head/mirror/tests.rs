//! The codec as the two processes use it: the session's encoder writes a
//! terminal's frame into a screen file, the frame message crosses as its
//! 64 bytes, and the compositor's mirror reads it back. Each test holds
//! the mirror's snapshot to the one the terminal itself takes in a vtium
//! that runs as one process.

use std::os::fd::AsFd;

use vtium_session_protocol as protocol;
use vtium_term::{Age, Terminal};

use super::{Mirror, Refused, ScreenFile};
use crate::term::Snapshot;
use crate::term::wire::Encoder;

/// The compositor's store of pictures, as a stand-in: one entry for each
/// placement of a picture the session names, so each placement keeps its
/// own key, and the session's id for it is its number in the store.
#[cfg(feature = "images")]
#[derive(Default)]
struct Store(Vec<vtium_image::FramePlacement>);

#[cfg(feature = "images")]
impl Store {
    fn id(&mut self, p: &vtium_image::FramePlacement) -> u32 {
        let same = |q: &vtium_image::FramePlacement| {
            (q.key, q.image, q.frame, q.pixel_revision)
                == (p.key, p.image, p.frame, p.pixel_revision)
        };
        let at = match self.0.iter().position(same) {
            Some(at) => at,
            None => {
                self.0.push(p.clone());
                self.0.len() - 1
            }
        };
        u32::try_from(at + 1).unwrap()
    }
}

#[cfg(feature = "images")]
impl super::Pictures for Store {
    fn picture(&self, id: u32) -> Option<&vtium_image::FramePlacement> {
        self.0.get(usize::try_from(id).ok()?.checked_sub(1)?)
    }
}

/// One session's screen file, both ends of it, and the compositor's
/// mirror.
struct Link {
    encoder: Encoder,
    file: ScreenFile,
    mirror: Mirror,
    #[cfg(feature = "images")]
    store: Store,
}

impl Link {
    fn new(term: &Terminal) -> Link {
        let screen = term.screen();
        let layout = protocol::Layout {
            cols: u16::try_from(screen.cols()).unwrap(),
            rows: u16::try_from(screen.rows()).unwrap(),
        };
        let encoder = Encoder::new(layout).unwrap();
        let fd = encoder.as_fd().try_clone_to_owned().unwrap();
        Link {
            encoder,
            file: ScreenFile::open(fd, layout).unwrap(),
            mirror: Mirror::new(layout),
            #[cfg(feature = "images")]
            store: Store::default(),
        }
    }

    /// Asks each frame for `above` rows above the screen, on both sides.
    #[cfg(feature = "scroll-pan")]
    fn reach(&mut self, above: usize) {
        self.encoder.reach(above);
        self.mirror.ask_rows_above(above);
    }

    /// Writes `term`'s frame and sends its message as bytes.
    fn write(&mut self, term: &mut Terminal) -> protocol::Frame {
        #[cfg(feature = "images")]
        let store = &mut self.store;
        let frame = self
            .encoder
            .write(
                term,
                #[cfg(feature = "images")]
                None,
                #[cfg(feature = "images")]
                &mut |p| store.id(p),
            )
            .unwrap();
        let bytes = protocol::FromSession::Frame(frame).encode();
        let protocol::FromSession::Frame(frame) = protocol::FromSession::decode(&bytes).unwrap()
        else {
            panic!("a frame reads back as a frame");
        };
        frame
    }

    /// Writes `term`'s frame, sends its message as bytes, and has the
    /// mirror read it.
    fn cross(&mut self, term: &mut Terminal) -> Result<protocol::Frame, Refused> {
        let frame = self.write(term);
        self.read(&frame)?;
        Ok(frame)
    }

    /// Has the mirror read `frame`.
    fn read(&mut self, frame: &protocol::Frame) -> Result<(), Refused> {
        self.mirror.read(
            &self.file,
            frame,
            #[cfg(feature = "images")]
            &self.store,
        )
    }
}

/// What `term` shows, as a session's terminal takes it in one process,
/// with `above` rows above the screen.
fn taken(term: &mut Terminal, #[cfg(feature = "scroll-pan")] above: usize) -> Snapshot {
    #[cfg(feature = "scroll-pan")]
    {
        let reach = vtium_term::Reach {
            above,
            ..vtium_term::Reach::default()
        };
        term.screen_mut().set_reach(reach);
        match above {
            0 => Snapshot::take(term),
            _ => Snapshot::take_reaching(term, above),
        }
    }
    #[cfg(not(feature = "scroll-pan"))]
    Snapshot::take(term)
}

/// Holds the frame the mirror's snapshot gives to the one the terminal's
/// gives: every cell the renderer reads, on the screen and above it, and
/// each value of the frame beside the cells.
fn assert_draws_alike(want: &Snapshot, got: &Snapshot, what: &str) {
    let (want, got) = (want.frame(Age::NEVER), got.frame(Age::NEVER));
    assert_eq!(want.rows(), got.rows(), "{what}: rows");
    #[cfg(feature = "scroll-pan")]
    {
        assert_eq!(want.captured(), got.captured(), "{what}: rows held");
        assert_eq!(
            want.selection_beyond().0,
            got.selection_beyond().0,
            "{what}: the selection above"
        );
        for row in want.captured() {
            let (a, b): (Vec<_>, Vec<_>) =
                (want.cells_at(row).collect(), got.cells_at(row).collect());
            assert_eq!(a, b, "{what}: row {row}'s cells");
            assert_eq!(
                want.size_at(row),
                got.size_at(row),
                "{what}: row {row}'s size"
            );
        }
    }
    for row in 0..want.rows() {
        let (a, b): (Vec<_>, Vec<_>) = (want.cells(row).collect(), got.cells(row).collect());
        assert_eq!(a, b, "{what}: row {row}'s cells");
        assert_eq!(want.size(row), got.size(row), "{what}: row {row}'s size");
        assert_eq!(
            want.sized_runs(row),
            got.sized_runs(row),
            "{what}: row {row}'s runs"
        );
    }
    // a row past the list has no selection, so the lists compare row
    // for row
    let selected = |f: &vtium_term::Frame<'_>| -> Vec<std::ops::Range<usize>> {
        (0..f.rows())
            .map(|r| f.selection().get(r).cloned().unwrap_or(0..0))
            .collect()
    };
    assert_eq!(selected(&want), selected(&got), "{what}: selection");
    // a display draws no hidden cursor, wherever it lies
    let shown = |f: &vtium_term::Frame<'_>| {
        let c = f.cursor();
        c.visible.then_some(c)
    };
    assert_eq!(shown(&want), shown(&got), "{what}: cursor");
    assert_eq!(want.reverse(), got.reverse(), "{what}: reverse video");
    assert_eq!(want.palette(), got.palette(), "{what}: palette");
    assert_eq!(want.hovered(), got.hovered(), "{what}: hovered link");
    assert_eq!(want.link_hints(), got.link_hints(), "{what}: link hints");
    assert_eq!(
        want.labelled_links(),
        got.labelled_links(),
        "{what}: labelled links"
    );
    assert_eq!(want.overlay(), got.overlay(), "{what}: overlay");
    #[cfg(feature = "images")]
    assert_eq!(want.placements(), got.placements(), "{what}: placements");
    #[cfg(all(feature = "images", feature = "scroll-pan"))]
    assert_eq!(
        want.placements_beyond(),
        got.placements_beyond(),
        "{what}: placements above"
    );
}

fn feed(term: &mut Terminal, bytes: &str) {
    let mut bytes = bytes.as_bytes();
    while !bytes.is_empty() {
        let taken = term.input(bytes);
        let replied = !term.take_replies().is_empty();
        assert!(taken > 0 || replied, "the terminal takes its input");
        bytes = &bytes[taken..];
    }
}

/// Streams that reach each part of a frame: styles, links and a palette
/// of the program's own, clusters and wide characters, sized runs and the
/// line sizes, a fill on rows the scrollback trimmed, reverse video and
/// the cursor's shape and color.
const STREAMS: &[(&str, &str)] = &[
    (
        "styles, links and the palette",
        "\x1b]4;1;rgb:12/34/56\x1b\\\x1b]11;rgb:01/02/03\x1b\\\x1b[1;31mred\x1b[0m \x1b]8;;https://a.example\x1b\\link\x1b]8;;\x1b\\ \x1b[4:3;58;5;2mcurl\x1b[0m \x1b[2;3;5;7;9;53mall\x1b[0m \x1b[44mblue\x1b[K",
    ),
    (
        "clusters and wide characters",
        "e\u{301}\u{302} \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} \u{4E2D}\u{6587}\u{2764}\u{FE0F}\u{1F1FA}\u{1F1F8}",
    ),
    (
        "sized runs and line sizes",
        "a\x1b]66;s=2;AB\x1b\\b\x1b]66;w=3;xyz\x1b\\\r\n\r\n\x1b#6wide\r\n\x1b#3top\r\n\x1b#4top",
    ),
    (
        "fill kept in the scrollback",
        "\x1b[41m\x1b[Kone\r\n\x1b[42mtwo\x1b[K\r\n\x1b[0mthree\r\n\r\n\r\n\r\n\r\n\r\n\r\n",
    ),
    (
        "reverse video and the cursor",
        "\x1b[?5h\x1b]12;rgb:ff/00/80\x1b\\\x1b[5 qtext",
    ),
    (
        "right-to-left text",
        "abc \u{5E9}\u{5DC}\u{5D5}\u{5DD} (1) def\r\n\u{645}\u{631}\u{62D}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}\r\n\x1b[?2501h\u{5D0}\u{5D1} ab\r\n\x1b[2 k\x1b[?2500h\u{250C}\u{2500}\u{2510} \u{5D0}",
    ),
];

// Every part of a frame the renderer reads crosses the screen file and
// comes back as the terminal holds it, on the screen and, with the view
// scrolled back, on the rows the scrollback trimmed.
#[test]
fn a_frame_read_back_draws_as_the_terminal_s_own() {
    for &(name, stream) in STREAMS {
        let mut term = Terminal::new(24, 5, 100);
        term.screen_mut().set_scrollback_max(100);
        let mut link = Link::new(&term);
        feed(&mut term, stream);
        link.cross(&mut term).unwrap();
        let (got, _) = link.mirror.snapshot();
        let want = taken(
            &mut term,
            #[cfg(feature = "scroll-pan")]
            0,
        );
        assert_draws_alike(&want, &got, name);
        // the view scrolled back shows the rows the scrollback trimmed,
        // with a selection that reaches past their cells
        term.screen_mut().scroll_view_up(5);
        term.screen_mut().select_start(2, 0);
        term.screen_mut().select_to(20, 2);
        link.cross(&mut term).unwrap();
        let (got, _) = link.mirror.snapshot();
        let want = taken(
            &mut term,
            #[cfg(feature = "scroll-pan")]
            0,
        );
        assert_draws_alike(&want, &got, &format!("{name}, scrolled back"));
        if name == "fill kept in the scrollback" {
            let f = want.frame(Age::NEVER);
            let filled = (0..f.rows()).filter_map(|r| f.line(r)).any(|l| {
                let p = l.to_parts();
                p.cells.len() < 24 && p.fill.get() != 0
            });
            assert!(filled, "the view shows a trimmed row with a fill");
        }
    }
}

// The link under the pointer and the labels of link hints cross; the
// overlay row is the compositor's own.
#[test]
fn the_hovered_link_and_the_labels_of_link_hints_cross() {
    let mut term = Terminal::new(30, 4, 0);
    let mut link = Link::new(&term);
    feed(
        &mut term,
        "\x1b]8;;https://a.example\x1b\\one\x1b]8;;\x1b\\ \x1b]8;;https://b.example\x1b\\two\x1b]8;;\x1b\\",
    );
    let screen = term.screen_mut();
    screen.set_pointer(Some((1, 0)), true);
    let links = screen.view_links();
    let labels = crate::hints::labels(links.len());
    screen.set_link_hints(links.into_iter().zip(labels).collect());
    screen.show_link_hints(|label| label.starts_with('a'));
    let frame = link.cross(&mut term).unwrap();
    assert!(frame.hovered.is_some(), "a link is hovered");
    assert_eq!(frame.hints, 2, "two labels");
    let want = taken(
        &mut term,
        #[cfg(feature = "scroll-pan")]
        0,
    );
    let overlay = {
        let f = want.frame(Age::NEVER);
        f.overlay().map(|o| (o.row, o.uri.to_owned()))
    };
    assert!(overlay.is_some(), "Ctrl over a link shows its address");
    link.mirror.set_overlay(overlay);
    let (got, _) = link.mirror.snapshot();
    assert_draws_alike(&want, &got, "hover and hints");
}

// The rows of history above the screen that the displays ask for cross,
// with their order and selection.
#[cfg(feature = "scroll-pan")]
#[test]
fn the_rows_above_the_screen_cross() {
    let mut term = Terminal::new(20, 3, 100);
    term.screen_mut().set_scrollback_max(100);
    let mut link = Link::new(&term);
    link.reach(4);
    feed(
        &mut term,
        "\x1b[41m\x1b[Kfirst\r\n\x1b[0mtwo\u{4E2D}\r\n\x1b]66;s=2;S\x1b\\\r\n\r\n\u{5E9}\u{5DC}\u{5D5}\u{5DD} ab\r\nsix\r\nseven\r\neight",
    );
    term.screen_mut().select_start(1, 0);
    term.screen_mut().select_to(4, 1);
    let frame = link.cross(&mut term).unwrap();
    assert_eq!(frame.above, 5, "the four rows asked for, and one more");
    let (got, _) = link.mirror.snapshot();
    let want = taken(&mut term, 4);
    assert_draws_alike(&want, &got, "the rows above");
    // more output scrolls new rows above the screen
    feed(&mut term, "\r\nnine\r\nten");
    link.cross(&mut term).unwrap();
    let (got, _) = link.mirror.snapshot();
    let want = taken(&mut term, 4);
    assert_draws_alike(&want, &got, "rows above after a scroll");
}

// A picture's placement crosses with its geometry; the picture itself is
// the compositor's store's.
#[cfg(feature = "images")]
#[test]
fn a_picture_s_placement_crosses() {
    use vtium_term::ImageString;
    use vtium_term::images::{Kitty, Sixel, Switches};
    let mut term = Terminal::new(20, 6, 0);
    term.screen_mut().set_image_limit(1 << 26);
    term.set_image_switches(Switches {
        sixel: true,
        kitty: true,
        iterm2: false,
    });
    term.set_image_handler(ImageString::Sixel, Some(Box::new(Sixel::default())));
    term.set_image_handler(ImageString::Kitty, Some(Box::new(Kitty::default())));
    term.screen_mut().set_image_cell(8, 16).unwrap();
    let mut link = Link::new(&term);
    feed(&mut term, "ab\x1bP0;1;0q#1;2;100;0;0#1!20~-!20~\x1b\\cd");
    let frame = link.cross(&mut term).unwrap();
    assert_eq!(frame.placements, 1, "one placement");
    let (got, _) = link.mirror.snapshot();
    let want = taken(
        &mut term,
        #[cfg(feature = "scroll-pan")]
        0,
    );
    assert_draws_alike(&want, &got, "a sixel");
}

// The mirror's damage marks the rows a frame sent, so a display that drew
// the frame before redraws those rows and no other.
#[test]
fn the_mirror_marks_the_rows_a_frame_sends() {
    let mut term = Terminal::new(10, 5, 0);
    let mut link = Link::new(&term);
    feed(&mut term, "one\r\ntwo\r\nthree\r\nfour");
    link.cross(&mut term).unwrap();
    let (_, drawn) = link.mirror.snapshot();
    feed(&mut term, "\x1b[2;1Hxx");
    let frame = link.cross(&mut term).unwrap();
    assert_eq!((frame.first, frame.end), (1, 2), "only the row written");
    let (got, _) = link.mirror.snapshot();
    let f = got.frame(drawn);
    let changed: Vec<usize> = (0..5).filter(|&r| f.row_changed(r)).collect();
    assert_eq!(changed, [1]);
    // a frame that moves only the cursor sends no row and marks none
    let (_, drawn) = link.mirror.snapshot();
    feed(&mut term, "\x1b[4;2H");
    let frame = link.cross(&mut term).unwrap();
    assert_eq!(frame.first, frame.end, "no row");
    let (got, _) = link.mirror.snapshot();
    let f = got.frame(drawn);
    assert!((0..5).all(|r| !f.row_changed(r)), "nothing to redraw");
    assert_eq!((f.cursor().row, f.cursor().col), (3, 1));
}

/// Writes `row` as the screen's row 0 and has the mirror read a frame
/// that names it.
fn read_row(link: &mut Link, row: &protocol::Row) -> Result<(), Refused> {
    let layout = link.mirror.layout();
    // a file of its own, written as a session process that crafted its
    // rows would
    let mut raw = protocol::ScreenWriter::new(layout).unwrap();
    let mut span = raw.span(0);
    span.push(row).unwrap();
    let bytes = span.finish().unwrap();
    let file = ScreenFile::open(raw.as_fd().try_clone_to_owned().unwrap(), layout).unwrap();
    let frame = protocol::Frame {
        first: 0,
        end: 1,
        bytes,
        ..protocol::Frame::default()
    };
    link.mirror.read(
        &file,
        &frame,
        #[cfg(feature = "images")]
        &link.store,
    )
}

/// A row of `n` narrow cells holding `a`, `b`, and on.
fn letters(n: u16) -> protocol::Row {
    protocol::Row {
        cells: (0..n)
            .map(|i| protocol::Cell {
                content: protocol::Content::Char(char::from(b'a' + u8::try_from(i).unwrap())),
                ..protocol::Cell::default()
            })
            .collect(),
        selection: 0..0,
        ..protocol::Row::default()
    }
}

// A row whose order is not a permutation of its columns is refused, and
// the mirror keeps the frame before it.
#[test]
fn an_order_that_is_not_a_permutation_is_refused() {
    let mut term = Terminal::new(4, 2, 0);
    let mut link = Link::new(&term);
    feed(&mut term, "keep");
    link.cross(&mut term).unwrap();
    let (before, _) = link.mirror.snapshot();
    let mut row = letters(4);
    row.order = Some(protocol::RowOrder {
        visual: vec![3, 2, 2, 0],
        marks: vec![protocol::RowOrder::RTL; 4],
        rtl: true,
        paragraph: 0..1,
        ..protocol::RowOrder::default()
    });
    // the field's name is vtium-session-protocol's own words, which its
    // words module keeps to itself
    assert!(matches!(
        read_row(&mut link, &row),
        Err(Refused::Protocol(protocol::Refusal::Field(_)))
    ));
    let (after, _) = link.mirror.snapshot();
    assert_draws_alike(&before, &after, "after a refused order");
    // the same row in a true permutation is taken, in a build that draws
    // right-to-left text
    row.order.as_mut().unwrap().visual = vec![3, 2, 1, 0];
    #[cfg(feature = "bidi")]
    assert_eq!(read_row(&mut link, &row), Ok(()));
    #[cfg(not(feature = "bidi"))]
    assert_eq!(read_row(&mut link, &row), Err(Refused::Field("order")));
}

// A row whose parts are not a line vtium-term keeps, here two cells that
// name one cluster, is refused whole, though the protocol's own checks
// pass.
#[test]
fn a_row_vtium_term_would_not_build_is_refused() {
    let mut term = Terminal::new(4, 2, 0);
    let mut link = Link::new(&term);
    feed(&mut term, "keep");
    link.cross(&mut term).unwrap();
    let (before, _) = link.mirror.snapshot();
    let mut row = letters(4);
    row.arena = vec![3, b'e', 0xcc, 0x81];
    row.cells[0].content = protocol::Content::Cluster(0);
    row.cells[1].content = protocol::Content::Cluster(0);
    assert!(matches!(read_row(&mut link, &row), Err(Refused::Parts(_))));
    let (after, _) = link.mirror.snapshot();
    assert_draws_alike(&before, &after, "after a refused row");
}

/// Steps that move the screen's lines and change some of them between
/// two frames, each with what it does: a session keeps the record of each
/// row, and the mirror the record of each line it built, and each must
/// write or take again only what is still the same.
const MOVES: &[(&str, &str)] = &[
    (
        "a row written as the row below it",
        "\x1b[3;1Hfour\x1b[K\x1b[5;1Hz\x1b[K\x1b[6;1H",
    ),
    ("one row up", "\r\n\x1b[32mnew row one\x1b[0m"),
    (
        "three rows up",
        "\r\nx\r\n\x1b[1mbold\x1b[0m\r\n\u{4E2D}\u{6587} wide",
    ),
    ("a row up and a row edited", "\r\nlast\x1b[3;2Hedited"),
    (
        "a row edited and a row up",
        "\x1b[2;1Hchanged\x1b[6;1H\r\nafter",
    ),
    ("one row down", "\x1b[1;1H\x1bMtop row"),
    ("two rows down", "\x1b[1;1H\x1bM\x1bMtop\r\nsecond"),
    (
        "more rows up than the screen",
        "\r\n1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7\x1b[6;1H",
    ),
    (
        "the same text on every row",
        "\r\nsame\r\nsame\r\nsame\r\nsame\r\nsame\r\nsame",
    ),
    ("the same rows one up", "\r\nsame"),
    (
        "a row of the same rows changed",
        "\x1b[3;1Hx\x1b[K\x1b[6;1H",
    ),
    (
        "the row the same as the others again",
        "\x1b[3;1Hsame\x1b[6;1H",
    ),
    (
        "a row up inside margins",
        "\x1b[2;5r\x1b[5;1H\r\ninside\x1b[r\x1b[6;1H",
    ),
    (
        "clusters one up",
        "\r\ne\u{301} \u{1F468}\u{200D}\u{1F469} \x1b]66;s=2;S\x1b\\",
    ),
    ("the alternate screen", "\x1b[?1049halt\r\nscreen"),
    ("the main screen again", "\x1b[?1049l"),
    (
        "right-to-left one up",
        "\r\n\u{5E9}\u{5DC}\u{5D5}\u{5DD} ab\r\nend",
    ),
];

// Each frame of a screen whose lines move and change draws as the
// terminal's own, though the session writes again the record it kept for
// a line that only moved, and the mirror takes again the line it built
// from the same record. The view scrolled back, and a selection that
// moves with its lines and then changes, draw so too.
#[test]
fn lines_that_moved_cross_from_the_records_kept_for_them() {
    let mut term = Terminal::new(20, 6, 100);
    term.screen_mut().set_scrollback_max(100);
    let mut link = Link::new(&term);
    feed(
        &mut term,
        "\x1b[31mone\r\n\x1b[42mtwo\x1b[K\r\n\x1b[0mthree\r\nfour\r\nfive\r\nsix",
    );
    let check = |link: &mut Link, term: &mut Terminal, what: &str| {
        link.cross(term).unwrap();
        let (got, _) = link.mirror.snapshot();
        let want = taken(
            term,
            #[cfg(feature = "scroll-pan")]
            0,
        );
        assert_draws_alike(&want, &got, what);
    };
    check(&mut link, &mut term, "the first frame");
    for &(what, step) in MOVES {
        feed(&mut term, step);
        check(&mut link, &mut term, what);
    }
    // a selection moves with its lines, and changes on the same lines
    term.screen_mut().select_start(1, 2);
    term.screen_mut().select_to(6, 3);
    check(&mut link, &mut term, "a selection");
    feed(&mut term, "\r\nselected one up");
    check(&mut link, &mut term, "a selection one up");
    term.screen_mut().select_to(3, 2);
    check(&mut link, &mut term, "a selection changed");
    term.screen_mut().clear_selection();
    check(&mut link, &mut term, "no selection");
    // the view scrolled back and forth moves the lines it shows
    for (what, up) in [("the view up two", 2), ("the view up one more", 1)] {
        term.screen_mut().scroll_view_up(up);
        check(&mut link, &mut term, what);
    }
    term.screen_mut().scroll_view_down(3);
    check(&mut link, &mut term, "the view back down");
}

// The records of a frame's rows take exactly the bytes its message names,
// whether the mirror built their lines before or builds them now.
#[test]
fn rows_whose_records_take_other_bytes_are_refused() {
    let mut term = Terminal::new(12, 4, 100);
    term.screen_mut().set_scrollback_max(100);
    let mut link = Link::new(&term);
    feed(&mut term, "one\r\ntwo\r\nthree\r\nfour");
    let first = link.cross(&mut term).unwrap();
    let (before, _) = link.mirror.snapshot();
    // the same frame again: every record is one the mirror holds
    for bytes in [first.bytes - 1, first.bytes + 1] {
        let other = protocol::Frame { bytes, ..first };
        let got = link.mirror.read(
            &link.file,
            &other,
            #[cfg(feature = "images")]
            &link.store,
        );
        assert!(got.is_err(), "{bytes} of {} bytes", first.bytes);
        let (after, _) = link.mirror.snapshot();
        assert_draws_alike(&before, &after, "after a refused frame");
    }
    // a frame of rows that only moved, and one new row
    feed(&mut term, "\r\nfive");
    let moved = link.cross(&mut term).unwrap();
    assert_eq!((moved.first, moved.end), (0, 4), "every row moved");
    let (before, _) = link.mirror.snapshot();
    let more = protocol::Frame {
        bytes: moved.bytes + 1,
        ..moved
    };
    let got = link.mirror.read(
        &link.file,
        &more,
        #[cfg(feature = "images")]
        &link.store,
    );
    assert_eq!(
        got,
        Err(Refused::Protocol(protocol::Refusal::Field(
            crate::head::words::ROW_BYTES
        )))
    );
    let (after, _) = link.mirror.snapshot();
    assert_draws_alike(&before, &after, "after a frame of a byte more");
}

// A frame after a scroll converts, and the mirror builds, only the rows
// whose lines are new or changed in place: every other row crosses as the
// record kept for its line, on both sides.
#[test]
fn a_scroll_converts_and_builds_only_its_new_rows() {
    let mut term = Terminal::new(20, 6, 100);
    term.screen_mut().set_scrollback_max(100);
    let mut link = Link::new(&term);
    feed(&mut term, "one\r\ntwo\r\nthree\r\nfour\r\nfive\r\nsix");
    link.cross(&mut term).unwrap();
    assert_eq!((link.encoder.converted, link.mirror.built), (6, 6));
    for (what, step, new) in [
        ("one row up", "\r\nseven", 1),
        ("three rows up", "\r\n8\r\n9\r\n10", 3),
        ("one row down", "\x1b[1;1H\x1bMtop", 1),
        (
            "a row edited and one up",
            "\x1b[3;1Hedit\x1b[6;1H\r\nend",
            2,
        ),
        ("a row edited in place", "\x1b[2;1Hx", 1),
        (
            "a row up inside margins",
            "\x1b[2;4r\x1b[4;1H\r\nin\x1b[r\x1b[6;1H",
            1,
        ),
        ("a line deleted", "\x1b[2;1H\x1b[M\x1b[6;1H", 1),
        ("a line inserted", "\x1b[3;1H\x1b[Lnew\x1b[6;1H", 1),
        (
            "more rows up than the screen",
            "\r\n1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7",
            6,
        ),
    ] {
        let before = (link.encoder.converted, link.mirror.built);
        feed(&mut term, step);
        link.cross(&mut term).unwrap();
        let after = (link.encoder.converted, link.mirror.built);
        assert_eq!(
            (after.0 - before.0, after.1 - before.1),
            (new, new),
            "{what}"
        );
        let (got, _) = link.mirror.snapshot();
        let want = taken(
            &mut term,
            #[cfg(feature = "scroll-pan")]
            0,
        );
        assert_draws_alike(&want, &got, what);
    }
}

/// The rows from the first to the last of `rows`, both kept, as the
/// frame's span of the rows changed in place names them.
fn hull(rows: &[usize]) -> Vec<usize> {
    match (rows.first(), rows.last()) {
        (Some(&first), Some(&last)) => (first..=last).collect(),
        _ => Vec::new(),
    }
}

// A display that draws a console in a session process reads the scroll
// record from the mirror's damage as a display in one process reads it
// from the terminal's: the same count of rows the whole screen moved,
// the same moves of a range of rows, and as changed once the moves are
// applied the rows from the first to the last that changed in the
// terminal. A change the terminal's record cannot state, as a switch of
// screens, marks every row the frame sends, and a burst of more rows
// than the screen replaces every row, in both. The slide reads the count
// and the rows changed in place, and the CPU path's copy and the GPU
// path's ring read the moves and the rows changed after them.
//
// References:
// - ADR-1310 D2, "A scroll record in every build" and "Moves of a range of rows": the count and the moves a display reads.
// - ADR-1400 D4, the note of 2026-12-03 on the scroll record: each frame names its moves and the rows that changed in place.
#[test]
fn a_scroll_in_the_session_reaches_the_mirror_as_a_scroll() {
    let mut term = Terminal::new(20, 6, 100);
    term.screen_mut().set_scrollback_max(100);
    let mut link = Link::new(&term);
    feed(
        &mut term,
        "\x1b[31mone\r\n\x1b[42mtwo\x1b[K\r\n\x1b[0mthree\r\nfour\r\nfive\r\nsix",
    );
    link.cross(&mut term).unwrap();
    let mut slid = 0;
    let steps = MOVES
        .iter()
        .copied()
        .chain([("the view up two", ""), ("the view back down", "")]);
    for (what, step) in steps {
        let (_, drawn) = link.mirror.snapshot();
        let seen = term.screen_mut().checkpoint();
        match what {
            "the view up two" => term.screen_mut().scroll_view_up(2),
            "the view back down" => term.screen_mut().scroll_view_down(2),
            _ => feed(&mut term, step),
        }
        link.cross(&mut term).unwrap();
        let want = taken(
            &mut term,
            #[cfg(feature = "scroll-pan")]
            0,
        );
        let (got, _) = link.mirror.snapshot();
        let (want, got) = (want.frame(seen), got.frame(drawn));
        let rows = |f: &vtium_term::Frame<'_>,
                    test: &dyn Fn(&vtium_term::Frame<'_>, usize) -> bool| {
            (0..6).filter(|&r| test(f, r)).collect::<Vec<usize>>()
        };
        let after = |f: &vtium_term::Frame<'_>, r| f.row_changed_after_moves(r);
        let in_place = |f: &vtium_term::Frame<'_>, r| f.row_changed_in_place(r);
        let changed = |f: &vtium_term::Frame<'_>, r| f.row_changed(r);
        let replaced = rows(&want, &in_place).len() == 6;
        if want.moves().is_none() {
            assert_eq!(rows(&got, &after), hull(&rows(&want, &changed)), "{what}");
        } else if replaced {
            assert_eq!(rows(&got, &in_place).len(), 6, "{what}: every row replaced");
        } else {
            assert_eq!(got.scrolled(), want.scrolled(), "{what}: the count");
            let moves = |f: &vtium_term::Frame<'_>| f.moves().map(Iterator::collect::<Vec<_>>);
            assert_eq!(moves(&got), moves(&want), "{what}: the moves");
            assert_eq!(
                rows(&got, &after),
                hull(&rows(&want, &after)),
                "{what}: the rows changed once the lines moved"
            );
            if want.scrolled().is_some_and(|n| n != 0) {
                slid += 1;
            }
        }
    }
    assert!(slid >= 6, "the steps scroll the whole screen: {slid}");
}

// The mirror's damage holds to the lines it took, whatever moves a frame
// names: a frame that names none of the moves its lines made, as a
// session process that leaves them out sends it, still marks each row
// whose line is not the one there before, so a display draws every line
// the mirror holds.
#[test]
fn a_row_whose_line_the_moves_do_not_bring_is_marked() {
    let mut term = Terminal::new(20, 6, 100);
    term.screen_mut().set_scrollback_max(100);
    let mut link = Link::new(&term);
    feed(&mut term, "one\r\ntwo\r\nthree\r\nfour\r\nfive\r\nsix");
    link.cross(&mut term).unwrap();
    let (_, drawn) = link.mirror.snapshot();
    feed(&mut term, "\r\nseven");
    let frame = link.write(&mut term);
    assert_eq!(frame.moves, 1, "the line feed");
    link.read(&protocol::Frame { moves: 0, ..frame }).unwrap();
    let (got, _) = link.mirror.snapshot();
    let f = got.frame(drawn);
    assert_eq!(f.scrolled(), Some(0), "no move named");
    let changed: Vec<usize> = (0..6).filter(|&r| f.row_changed_after_moves(r)).collect();
    assert_eq!(changed, [0, 1, 2, 3, 4, 5], "every line moved");
}
