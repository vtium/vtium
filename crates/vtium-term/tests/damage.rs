//! Change tracking, as a property: after any change, every cell a display
//! would draw differently is marked changed for it.
//!
//! Each step takes the frame a display drew, makes one change through the
//! byte stream or the screen's own calls (the pen, the modes, resizing,
//! the view, the selection), and compares the frame after it cell by cell.
//! A cell that differs and is not marked fails the test, which prints the
//! seed, the step and the change. A region scroll marks only the region,
//! so the marks may spare rows, and this test checks that every row they
//! spare draws the same. Displays that drew a few steps earlier check the
//! scroll record too: once one moves its picture by the count, or applies
//! every move the record holds, each cell that still differs is marked.

mod common;

use common::{Rng, SEQUENCES, TEXT};
use vtium_term::{
    Attrs, Color, CursorShape, Glyph, LineId, Move, Palette, Rgb, Screen, Style, Terminal,
    UnderlineStyle, Width, WidthMethod,
};

/// One cell as a display draws it.
#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    glyph: String,
    width: Width,
    fg: Rgb,
    bg: Rgb,
    underline: Option<Rgb>,
    attrs: Attrs,
    default_bg: bool,
    /// The link's URI: a sweep of the link store may renumber it.
    link: Option<String>,
    hovered: bool,
    /// The URI the overlay shows over this cell's row.
    overlay: Option<String>,
    selected: bool,
}

fn palette() -> Palette {
    let mut colors = [Rgb::default(); 256];
    for (i, c) in colors.iter_mut().enumerate() {
        let i = i as u8;
        *c = Rgb::new(i, i.wrapping_mul(3), i.wrapping_mul(7));
    }
    Palette::new(colors, Rgb::new(0xe5, 0xe5, 0xe5), Rgb::new(0, 0, 0))
}

/// The view as a display draws it, and which cells the frame marks
/// changed since `since`.
fn draw(screen: &Screen, since: vtium_term::Age) -> Vec<Vec<(Drawn, bool)>> {
    let palette = palette();
    let frame = screen.frame(&palette, since);
    (0..frame.rows())
        .map(|r| {
            (0..frame.cols())
                .map(|c| {
                    let cell = frame.cell(r, c).unwrap();
                    let glyph = match cell.glyph {
                        Glyph::Empty => String::new(),
                        Glyph::Char(ch) => ch.into(),
                        Glyph::Cluster(s) => s.into(),
                    };
                    let drawn = Drawn {
                        glyph,
                        width: cell.width,
                        fg: cell.fg,
                        bg: cell.bg,
                        underline: cell.underline_color,
                        attrs: cell.attrs,
                        default_bg: cell.default_bg,
                        link: cell.link.and_then(|l| screen.link_uri(l)).map(String::from),
                        hovered: cell.hovered,
                        overlay: frame.overlay().filter(|o| o.row == r).map(|o| o.uri.into()),
                        selected: cell.selected,
                    };
                    (drawn, cell.changed)
                })
                .collect()
        })
        .collect()
}

fn random_style(rng: &mut Rng) -> Style {
    let color = |rng: &mut Rng| match rng.below(3) {
        0 => Color::Default,
        1 => Color::Indexed(rng.next() as u8),
        _ => Color::Rgb(Rgb::new(rng.next() as u8, 1, 2)),
    };
    let mut style = Style {
        fg: color(rng),
        bg: color(rng),
        underline_color: color(rng),
        ..Style::DEFAULT
    };
    for flag in [Attrs::BOLD, Attrs::INVERSE, Attrs::PROTECTED, Attrs::STRIKE] {
        if rng.below(3) == 0 {
            style.attrs.insert(flag);
        }
    }
    if rng.below(4) == 0 {
        style.attrs.set_underline(UnderlineStyle::Curly);
    }
    style
}

/// One change, described for a failure's message.
fn change(t: &mut Terminal, rng: &mut Rng, text: &[&str]) -> String {
    let s = t.screen_mut();
    let (cols, rows) = (s.cols(), s.rows());
    match rng.below(24) {
        0 => {
            s.set_pen(random_style(rng));
            "pen".into()
        }
        1 => {
            let link = match rng.below(5) {
                4 => String::new(),
                n => format!("https://{n}.example/"),
            };
            s.set_hyperlink(format!(";{link}").as_bytes());
            format!("link {link:?}")
        }
        2 => {
            let on = rng.below(2) == 0;
            s.set_reverse_video(on);
            format!("reverse {on}")
        }
        3 => {
            let on = rng.below(2) == 0;
            s.set_alternate(on);
            format!("alternate {on}")
        }
        4 => {
            let (c, r) = (1 + rng.below(12), 1 + rng.below(8));
            s.resize(c, r);
            format!("resize {c}x{r}")
        }
        5 => {
            let n = rng.below(4);
            s.scroll_view_up(n);
            format!("view up {n}")
        }
        6 => {
            let n = rng.below(4);
            s.scroll_view_down(n);
            format!("view down {n}")
        }
        7 => {
            s.reset_view();
            "view reset".into()
        }
        8 => {
            let (x, y) = (rng.below(cols), rng.below(rows));
            s.select_start(x, y);
            format!("select start {x},{y}")
        }
        9 => {
            let (x, y) = (rng.below(cols), rng.below(rows));
            s.select_to(x, y);
            format!("select to {x},{y}")
        }
        10 => {
            let (x, y) = (rng.below(cols), rng.below(rows));
            s.select_word(x, y);
            format!("select word {x},{y}")
        }
        11 => {
            s.clear_selection();
            "select clear".into()
        }
        12 => {
            let on = rng.below(2) == 0;
            s.set_insert_mode(on);
            format!("insert {on}")
        }
        13 => {
            let on = rng.below(2) == 0;
            s.set_auto_wrap(on);
            format!("autowrap {on}")
        }
        14 => {
            let on = rng.below(2) == 0;
            s.set_origin_mode(on);
            format!("origin {on}")
        }
        15 => {
            let m = if rng.below(2) == 0 {
                WidthMethod::Unicode
            } else {
                WidthMethod::Wcwidth
            };
            s.set_width_method(m);
            format!("width {m:?}")
        }
        16 => {
            let n = rng.below(4);
            s.set_scrollback_max(n);
            format!("scrollback {n}")
        }
        17 => {
            s.set_cursor_style(CursorShape::Bar, false);
            s.set_cursor_visible(rng.below(2) == 0);
            "cursor".into()
        }
        18 => {
            let at = (rng.below(4) != 0).then(|| (rng.below(cols), rng.below(rows)));
            let ctrl = rng.below(2) == 0;
            s.set_pointer(at, ctrl);
            format!("pointer {at:?} ctrl {ctrl}")
        }
        _ => {
            let mut bytes = Vec::new();
            for _ in 0..1 + rng.below(3) {
                let piece = if rng.below(2) == 0 {
                    rng.pick(SEQUENCES)
                } else {
                    rng.pick(text)
                };
                bytes.extend_from_slice(piece.as_bytes());
            }
            t.input(&bytes);
            format!("bytes {:?}", String::from_utf8_lossy(&bytes))
        }
    }
}

// The frame's changed set covers every cell that differs, through every
// kind of change.
#[test]
fn a_frames_changed_set_covers_every_cell_that_differs() {
    for seed in 0..common::seeds(80) {
        covers_every_change(seed, TEXT);
    }
}

/// The text pieces with Hebrew, Arabic and the sequences that set a
/// paragraph's direction, for a build with the bidi feature.
#[cfg(feature = "bidi")]
const BIDI_TEXT: &[&str] = &[
    "a",
    " ",
    "1",
    "(",
    ")",
    "\u{05D0}",
    "\u{05E9}\u{05DC}\u{05D5}\u{05DD}",
    "\u{0628}\u{0628}",
    "\u{0627}",
    "\u{0661}",
    "\u{2500}\u{250C}",
    "\x1b[2 k",
    "\x1b[1 k",
    "\x1b[?2501h",
    "\x1b[?2501l",
    "\x1b[?2500h",
    "\x1b[8l",
    "\x1b[8h",
    "\x1b[X",
    "\x1b[K",
    "\x1b[1;1H",
];

// ADR-1004 D8: with right-to-left text, the frame's changed set still
// covers every cell that is drawn differently, through every kind of
// change, reordered paragraphs, split paragraphs and property changes
// among them.
#[cfg(feature = "bidi")]
#[test]
fn a_frames_changed_set_covers_every_cell_of_right_to_left_text() {
    for seed in 0..common::seeds(80) {
        covers_every_change(seed, BIDI_TEXT);
    }
}

// Seed 218 found an edit that ends a row's wrap, IL here, turning the pad
// in its last column into an empty narrow cell unmarked (ADR-1003).
#[test]
fn an_ended_wrap_marks_the_pad_it_empties() {
    covers_every_change(218, TEXT);
}

/// A frame as one display drew it: each cell, and whether it was marked.
type Drawing = Vec<Vec<(Drawn, bool)>>;

/// The displays the property keeps at once: each drew a step older than
/// the one before it.
const HELD: usize = 5;

/// The cells of the view that the scroll record marks changed in place
/// for a display at `since`, with the rows it says the view moved.
fn in_place(screen: &Screen, since: vtium_term::Age) -> (Option<isize>, Vec<Vec<bool>>) {
    let palette = palette();
    let frame = screen.frame(&palette, since);
    let marks = (0..frame.rows())
        .map(|r| {
            (0..frame.cols())
                .map(|c| frame.changed_in_place(r, c))
                .collect()
        })
        .collect();
    (frame.scrolled(), marks)
}

/// Checks the scroll record for a display that drew `before` at `since`:
/// once the display moves its picture by the rows the record gives, every
/// cell that differs from `after` is marked changed in place, and so is
/// every cell of a row that came into view.
fn moved_picture_matches(
    screen: &Screen,
    since: vtium_term::Age,
    before: &[Vec<(Drawn, bool)>],
    after: &[Vec<(Drawn, bool)>],
    at: &str,
) {
    let (Some(by), marks) = in_place(screen, since) else {
        return;
    };
    if before.len() != after.len() || before.first().map(Vec::len) != after.first().map(Vec::len) {
        panic!("{at}: the record moved the rows by {by} across a resize");
    }
    for (r, (now, marked)) in after.iter().zip(&marks).enumerate() {
        let from = isize::try_from(r)
            .ok()
            .and_then(|r| r.checked_add(by))
            .and_then(|r| usize::try_from(r).ok())
            .and_then(|r| before.get(r));
        for (c, ((now, _), &marked)) in now.iter().zip(marked).enumerate() {
            let was = from.and_then(|row| row.get(c)).map(|(was, _)| was);
            assert!(
                marked || was == Some(now),
                "{at}: after moving by {by}, cell {r},{c} went from {was:?} to {now:?} unmarked in place"
            );
        }
    }
}

/// The moves of rows the frame gives a display at `since`, and the cells
/// of the view it marks changed once the display applied them.
fn after_moves(screen: &Screen, since: vtium_term::Age) -> (Option<Vec<Move>>, Vec<Vec<bool>>) {
    let palette = palette();
    let frame = screen.frame(&palette, since);
    let marks = (0..frame.rows())
        .map(|r| {
            (0..frame.cols())
                .map(|c| frame.changed_after_moves(r, c))
                .collect()
        })
        .collect();
    (frame.moves().map(Iterator::collect), marks)
}

/// Where each row of the view came from once `moves` are applied in turn
/// to a picture of `rows` rows: the row of the picture it shows, or
/// `None` for a row that came in with a move.
fn apply_moves(rows: usize, moves: &[Move]) -> Vec<Option<usize>> {
    let mut from: Vec<Option<usize>> = (0..rows).map(Some).collect();
    for m in moves {
        let Some(range) = from.get_mut(m.rows()) else {
            panic!("a move of rows {:?} on a view of {rows} rows", m.rows());
        };
        let n = m.n.unsigned_abs().min(range.len());
        if m.n > 0 {
            range.rotate_left(n);
            let len = range.len();
            range[len - n..].fill(None);
        } else {
            range.rotate_right(n);
            range[..n].fill(None);
        }
    }
    from
}

/// Checks the move log for a display that drew `before` at `since`: once
/// the display applies every move the frame gives to its picture, every
/// cell that differs from `after` is marked changed after the moves, and
/// so is every cell of a row that came in with a move.
fn applied_moves_match(
    screen: &Screen,
    since: vtium_term::Age,
    before: &[Vec<(Drawn, bool)>],
    after: &[Vec<(Drawn, bool)>],
    at: &str,
) {
    let (Some(moves), marks) = after_moves(screen, since) else {
        return;
    };
    if before.len() != after.len() || before.first().map(Vec::len) != after.first().map(Vec::len) {
        panic!("{at}: the record gave the moves {moves:?} across a resize");
    }
    let from = apply_moves(after.len(), &moves);
    for (r, (now, marked)) in after.iter().zip(&marks).enumerate() {
        let src = from.get(r).copied().flatten().and_then(|f| before.get(f));
        for (c, ((now, _), &marked)) in now.iter().zip(marked).enumerate() {
            let was = src.and_then(|row| row.get(c)).map(|(was, _)| was);
            assert!(
                marked || was == Some(now),
                "{at}: after the moves {moves:?}, cell {r},{c} went from {was:?} to {now:?} unmarked"
            );
        }
    }
}

/// Runs the property's 100 random changes from `seed`, the text it writes
/// picked from `text`. Beside the display that drew just before each
/// change, it keeps displays that drew up to [`HELD`] steps before it, and
/// checks the scroll record for each of them.
fn covers_every_change(seed: u64, text: &[&str]) {
    {
        let mut rng = Rng(seed);
        let mut t = Terminal::new(1 + rng.below(12), 1 + rng.below(8), 6);
        t.screen_mut().set_scrollback_max(rng.below(6));
        let mut held: Vec<(vtium_term::Age, Drawing)> = Vec::new();
        for step in 0..100 {
            let seen = t.screen_mut().checkpoint();
            let before = draw(t.screen(), seen);
            held.insert(0, (seen, before.clone()));
            held.truncate(HELD);
            let what = change(&mut t, &mut rng, text);
            let after = draw(t.screen(), seen);
            for (i, (age, drew)) in held.iter().enumerate() {
                let at = format!("seed {seed}, step {step}, {what}, a display {i} steps older");
                moved_picture_matches(t.screen(), *age, drew, &after, &at);
                applied_moves_match(t.screen(), *age, drew, &after, &at);
            }
            if before.len() != after.len()
                || before.first().map(Vec::len) != after.first().map(Vec::len)
            {
                let all = after.iter().flatten().all(|&(_, changed)| changed);
                assert!(
                    all,
                    "seed {seed}, step {step}, {what}: a resize left cells unmarked"
                );
                continue;
            }
            for (r, (b, a)) in before.iter().zip(&after).enumerate() {
                for (c, ((was, _), (now, changed))) in b.iter().zip(a).enumerate() {
                    assert!(
                        was == now || *changed,
                        "seed {seed}, step {step}, {what}: cell {r},{c} went from {was:?} to {now:?} unmarked"
                    );
                }
            }
        }
    }
}

// A change that alters nothing visible may mark cells, but a display that
// drew after it sees nothing changed until the next change.
#[test]
fn after_a_checkpoint_nothing_is_changed() {
    let mut t = Terminal::new(8, 4, 10);
    t.input("ab\u{4E2D}\x1b[2;3r\n\n\n".as_bytes());
    let seen = t.screen_mut().checkpoint();
    assert!(draw(t.screen(), seen).iter().flatten().all(|&(_, c)| !c));
    // Moving the cursor and changing the pen mark nothing (ADR-1001).
    t.input(b"\x1b[3;3H\x1b[A\x1b[2C");
    t.screen_mut().set_pen(Style {
        bg: Color::Indexed(2),
        ..Style::DEFAULT
    });
    assert!(draw(t.screen(), seen).iter().flatten().all(|&(_, c)| !c));
}

// Clearing the selection marks every cell, since its cells drew inverted;
// with none to clear it marks nothing, as the host clears it at each key.
#[test]
fn clearing_no_selection_marks_nothing() {
    let mut t = Terminal::new(8, 4, 10);
    t.input(b"ab");
    let seen = t.screen_mut().checkpoint();
    t.screen_mut().clear_selection();
    assert!(draw(t.screen(), seen).iter().flatten().all(|&(_, c)| !c));
    t.screen_mut().select_start(0, 0);
    let seen = t.screen_mut().checkpoint();
    t.screen_mut().clear_selection();
    assert!(draw(t.screen(), seen).iter().flatten().all(|&(_, c)| c));
}

// A palette the host sets while text is on screen recolors every cell, so
// a display that drew before it sees every cell changed.
#[test]
fn a_new_palette_marks_every_cell() {
    let mut t = Terminal::new(8, 4, 10);
    t.input(b"ab\x1b[31mcd");
    let seen = t.screen_mut().checkpoint();
    let mut changed = palette();
    changed.set_color(1, Rgb::new(1, 2, 3));
    t.set_palette(changed.clone());
    assert!(draw(t.screen(), seen).iter().flatten().all(|&(_, c)| c));
    // The same palette again changes nothing a display draws.
    let seen = t.screen_mut().checkpoint();
    t.set_palette(changed);
    assert!(draw(t.screen(), seen).iter().flatten().all(|&(_, c)| !c));
}

/// The rows the scroll record says the view moved for a display at
/// `since`, and the cells it marks changed in place, row by row.
fn record(t: &Terminal, since: vtium_term::Age) -> (Option<isize>, Vec<(usize, usize)>) {
    let (by, marks) = in_place(t.screen(), since);
    let cells = marks
        .iter()
        .enumerate()
        .flat_map(|(r, row)| {
            row.iter()
                .enumerate()
                .filter(|&(_, &m)| m)
                .map(move |(c, _)| (r, c))
        })
        .collect();
    (by, cells)
}

/// Every cell of the rows in `rows` on a screen `cols` wide.
fn rows_of(rows: core::ops::Range<usize>, cols: usize) -> Vec<(usize, usize)> {
    rows.flat_map(|r| (0..cols).map(move |c| (r, c))).collect()
}

// One line feed on the bottom row moves the view up a row. The cell
// written there before the line feed is changed in place one row higher,
// the new bottom row is changed in place, and nothing else is, though by
// position every row is changed.
#[test]
fn a_line_feed_moves_the_ages_with_the_rows() {
    let mut t = Terminal::new(6, 4, 10);
    t.input(b"one\r\ntwo\r\nsix\r\nten");
    let seen = t.screen_mut().checkpoint();
    t.input(b"\x1b[4;2HX\n");
    let (by, cells) = record(&t, seen);
    assert_eq!(by, Some(1));
    let mut want = vec![(2, 1)];
    want.extend(rows_of(3..4, 6));
    assert_eq!(cells, want);
    let palette = palette();
    let frame = t.screen().frame(&palette, seen);
    let rows: Vec<bool> = (0..4).map(|r| frame.row_changed_in_place(r)).collect();
    assert_eq!(rows, [false, false, true, true]);
    assert!((0..4).all(|r| frame.row_changed(r)));
    let drawn = draw(t.screen(), seen);
    assert!(drawn.iter().flatten().all(|&(_, changed)| changed));
}

// SU with the margins at the screen's edges moves every row up and puts
// the lines that leave the top into the scrollback, so the count holds it,
// as it holds a line feed on the bottom row.
#[test]
fn su_with_the_whole_screen_as_margins_counts_up() {
    let mut t = Terminal::new(6, 4, 10);
    t.input(b"one\r\ntwo\r\nsix\r\nten");
    let seen = t.screen_mut().checkpoint();
    t.input(b"\x1b[3S");
    assert_eq!(record(&t, seen), (Some(3), rows_of(1..4, 6)));
}

// A reverse index on the top row and SD with the margins at the screen's
// edges move every row down, but take no line out of the scrollback, so
// the rows above the screen stay where they are. The record holds each as
// a move of the range of every row, and the count stays: `X`, written on
// the third row after the display drew, is changed one row lower, and the
// rows that came in at the top are changed whole.
//
// References:
// - ADR-1310 D2, "A scroll record in every build": the note on a reverse
//   index on the top row.
#[test]
fn a_reverse_index_on_the_top_row_is_a_move_of_a_range() {
    let mut t = Terminal::new(6, 4, 10);
    t.input(b"one\r\ntwo\r\nsix\r\nten");
    let seen = t.screen_mut().checkpoint();
    t.input(b"\x1b[3;2HX\x1b[1;1H\x1bM");
    assert_eq!(record(&t, seen).0, Some(0), "RI");
    let mut want = rows_of(0..1, 6);
    want.push((3, 1));
    assert_eq!(
        moves_record(&t, seen),
        (Some(vec![range(0, 3, -1)]), want),
        "RI"
    );
    let seen = t.screen_mut().checkpoint();
    t.input(b"\x1b[2T");
    assert_eq!(record(&t, seen).0, Some(0), "SD");
    assert_eq!(
        moves_record(&t, seen),
        (Some(vec![range(0, 3, -2)]), rows_of(0..2, 6)),
        "SD"
    );
}

/// The ids of the `above` newest lines of the scrollback, oldest first,
/// then of the screen's lines: the rows a display with `above` rows of
/// history over the screen holds.
fn held_ids(t: &Terminal, above: usize) -> Vec<LineId> {
    let screen = t.screen();
    let history: Vec<LineId> = screen.scrollback().map(|l| l.id()).collect();
    let first = history.len().saturating_sub(above);
    let mut ids = history.get(first..).unwrap_or_default().to_vec();
    ids.extend(screen.lines().iter().map(|l| l.id()));
    ids
}

/// The rows of a picture of `held` after the moves in turn: a counted
/// move shifts every row, the rows of history above the screen with the
/// screen's, as a display moves its window over the history; a move of a
/// range shifts only the screen's rows from its top to its bottom, below
/// `above` rows of history. `None` is a row that came in with a move.
fn moved_ids(held: &[LineId], above: usize, moves: &[Move]) -> Vec<Option<LineId>> {
    let mut rows: Vec<Option<LineId>> = held.iter().copied().map(Some).collect();
    for m in moves {
        let slice = if m.counted {
            &mut rows[..]
        } else {
            &mut rows[above + m.top..=above + m.bottom]
        };
        let n = m.n.unsigned_abs().min(slice.len());
        let len = slice.len();
        if m.n > 0 {
            slice.rotate_left(n);
            slice[len - n..].fill(None);
        } else {
            slice.rotate_right(n);
            slice[..n].fill(None);
        }
    }
    rows
}

// A line feed on the bottom row and a reverse index on the top row in one
// frame put one line into the scrollback and move the screen's rows back
// down. A display that moves its window over the history by the count
// then holds that line just above the screen, where the scrollback holds
// it, and every row of the screen that does not hold its old line is
// marked. Applying every move the record holds, in turn, shows the same.
// Had the reverse index taken one from the count, the count would be 0,
// and the display would keep the scrollback's older line above the screen.
//
// References:
// - ADR-1310 D2, "A scroll record in every build": the note on a reverse
//   index on the top row.
// - ADR-1310 D10: the spare lines above the grid show the bottom of the
//   scrollback's newest line.
#[test]
fn a_line_feed_and_a_reverse_index_in_one_frame_leave_no_stale_line() {
    const ABOVE: usize = 2;
    let mut t = Terminal::new(6, 4, 10);
    t.screen_mut().set_scrollback_max(10);
    t.input(b"1\r\n2\r\n3\r\n4\r\n5\r\n6");
    let seen = t.screen_mut().checkpoint();
    let before = held_ids(&t, ABOVE);
    t.input(b"\n\x1b[1;1H\x1bM");
    let after = held_ids(&t, ABOVE);
    let history: Vec<Option<LineId>> = after[..ABOVE].iter().copied().map(Some).collect();
    let palette = palette();
    let frame = t.screen().frame(&palette, seen);
    // the window moves over the history by the count
    let by = frame.scrolled().expect("the log holds the count");
    let shifted: Vec<Option<LineId>> = (0..before.len())
        .map(|i| {
            let from = isize::try_from(i).ok()?.checked_add(by)?;
            before.get(usize::try_from(from).ok()?).copied()
        })
        .collect();
    assert_eq!(shifted[..ABOVE], history[..], "the history by the count");
    assert_eq!(by, 1);
    for r in 0..4 {
        let same = shifted[ABOVE + r] == Some(after[ABOVE + r]);
        assert!(
            same || frame.row_changed_in_place(r),
            "row {r} by the count"
        );
    }
    // every move the record holds, applied in turn
    let moves: Vec<Move> = frame.moves().expect("the log holds the moves").collect();
    let applied = moved_ids(&before, ABOVE, &moves);
    assert_eq!(applied[..ABOVE], history[..], "the history after the moves");
    let whole = Move {
        top: 0,
        bottom: 3,
        n: 1,
        counted: true,
    };
    assert_eq!(moves, [whole, range(0, 3, -1)]);
    for r in 0..4 {
        let same = applied[ABOVE + r] == Some(after[ABOVE + r]);
        assert!(
            same || frame.row_changed_after_moves(r),
            "row {r} after the moves"
        );
    }
    let marked: Vec<bool> = (0..4).map(|r| frame.row_changed_after_moves(r)).collect();
    assert_eq!(marked, [true, false, false, false]);
}

// Two displays that drew at different ages read the count each since its
// own age.
#[test]
fn two_displays_at_different_ages_read_different_counts() {
    let mut t = Terminal::new(6, 4, 10);
    t.input(b"\x1b[4;1H");
    let old = t.screen_mut().checkpoint();
    t.input(b"a\n");
    let new = t.screen_mut().checkpoint();
    t.input(b"b\n\n");
    let frame_old = record(&t, old);
    let frame_new = record(&t, new);
    assert_eq!(frame_old.0, Some(3));
    assert_eq!(frame_new.0, Some(2));
    // `a` sits on the top row and `b` one row and column below it, since a
    // line feed keeps the column. Both were written after the old display
    // drew, and only `b` after the new one drew.
    let mut want_old = vec![(0, 0)];
    want_old.extend(rows_of(1..4, 6));
    let mut want_new = vec![(1, 1)];
    want_new.extend(rows_of(2..4, 6));
    assert_eq!(frame_old.1, want_old);
    assert_eq!(frame_new.1, want_new);
}

// Moving the view back through the scrollback counts down by the rows it
// moved, and forward counts up; a move past the scrollback's end counts
// only the rows the view moved.
#[test]
fn moving_the_view_counts_its_rows() {
    let mut t = Terminal::new(6, 4, 10);
    t.screen_mut().set_scrollback_max(10);
    t.input(b"1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7");
    let seen = t.screen_mut().checkpoint();
    t.screen_mut().scroll_view_up(2);
    assert_eq!(record(&t, seen), (Some(-2), rows_of(0..2, 6)));
    let back = t.screen_mut().checkpoint();
    t.screen_mut().scroll_view_up(100);
    assert_eq!(record(&t, back).0, Some(-1));
    let top = t.screen_mut().checkpoint();
    t.screen_mut().scroll_view_down(1);
    t.screen_mut().reset_view();
    assert_eq!(record(&t, top), (Some(3), rows_of(1..4, 6)));
    assert_eq!(record(&t, seen).0, Some(0));
}

// The scrolls the count cannot state as every row moving by one count
// mark every row they touch changed in place for a display that reads
// only the count, as they did before the record: a scroll inside margins
// narrower than the screen, a scroll on the alternate screen, a scroll
// while a selection is shown, a scroll while the view is back in the
// scrollback, and a move of the view while a selection is shown.
#[test]
fn the_scrolls_the_record_cannot_state_mark_every_row_they_touch() {
    let text = b"one\r\ntwo\r\nsix\r\nten";

    let mut t = Terminal::new(6, 4, 10);
    t.input(text);
    t.input(b"\x1b[2;3r\x1b[3;1H");
    let seen = t.screen_mut().checkpoint();
    t.input(b"\n");
    assert_eq!(record(&t, seen), (Some(0), rows_of(1..3, 6)), "margins");

    let mut t = Terminal::new(6, 4, 10);
    t.input(b"\x1b[?1049h");
    t.input(text);
    let seen = t.screen_mut().checkpoint();
    t.input(b"\n");
    assert_eq!(record(&t, seen), (Some(0), rows_of(0..4, 6)), "alternate");

    let mut t = Terminal::new(6, 4, 10);
    t.input(text);
    t.screen_mut().select_start(0, 0);
    t.screen_mut().select_to(2, 1);
    let seen = t.screen_mut().checkpoint();
    t.input(b"\n");
    assert_eq!(record(&t, seen), (None, rows_of(0..4, 6)), "selection");

    let mut t = Terminal::new(6, 4, 10);
    t.screen_mut().set_scrollback_max(10);
    t.input(b"1\r\n2\r\n3\r\n4\r\n5\r\n6");
    t.screen_mut().scroll_view_up(1);
    let seen = t.screen_mut().checkpoint();
    t.input(b"\n");
    assert_eq!(record(&t, seen), (None, rows_of(0..4, 6)), "view back");

    let mut t = Terminal::new(6, 4, 10);
    t.screen_mut().set_scrollback_max(10);
    t.input(b"1\r\n2\r\n3\r\n4\r\n5\r\n6");
    t.screen_mut().select_start(0, 0);
    t.screen_mut().select_to(2, 1);
    let seen = t.screen_mut().checkpoint();
    t.screen_mut().scroll_view_up(1);
    assert_eq!(record(&t, seen), (None, rows_of(0..4, 6)), "view move");
}

// While the labels of link hints are shown, a line feed on the bottom row
// moves the rows, and the screen then places each label again where its
// link now first appears. The record cannot state that as one move, so it
// counts none, and every row is marked changed in place.
#[test]
fn a_line_feed_under_link_hints_marks_every_row() {
    let mut t = Terminal::new(6, 4, 10);
    t.input(b"\x1b]8;;x:a\x1b\\one\x1b]8;;\x1b\\\r\ntwo\r\nsix\r\nten");
    let links = t.screen().view_links();
    assert_eq!(links.len(), 1);
    let hints = links.into_iter().map(|l| (l, "a".to_owned())).collect();
    t.screen_mut().set_link_hints(hints);
    let seen = t.screen_mut().checkpoint();
    t.input(b"\n");
    assert_eq!(record(&t, seen), (Some(0), rows_of(0..4, 6)));
}

// A display older than the scroll log's oldest entry reads no count, and
// its frame's changes in place are its changes by position, which cover
// every row that moved.
#[test]
fn a_display_older_than_the_log_reads_every_moved_row() {
    let mut t = Terminal::new(6, 4, 10);
    t.input(b"\x1b[4;1H");
    let old = t.screen_mut().checkpoint();
    // more checkpoints with a scroll than the log keeps
    for _ in 0..1000 {
        t.input(b"\n");
        t.screen_mut().checkpoint();
    }
    assert_eq!(record(&t, old), (None, rows_of(0..4, 6)));
}

// A scroll that drops the first line of a right-to-left paragraph leaves
// the rest of it in a paragraph of its own, drawn in another order: the
// record marks those rows changed in place, though they only moved.
#[cfg(feature = "bidi")]
#[test]
fn a_scroll_that_drops_a_paragraphs_first_line_marks_the_rest() {
    let mut t = Terminal::new(4, 3, 10);
    t.screen_mut().set_scrollback_max(0);
    t.input("\x1b[?2501h\u{05D0}\u{05D1}\u{05D2}\u{05D3}12 3".as_bytes());
    let seen = t.screen_mut().checkpoint();
    let before = draw(t.screen(), seen);
    t.input(b"\x1b[S");
    let after = draw(t.screen(), seen);
    // "3 12" was drawn on the second row and moves to the first as "12 3"
    assert_ne!(
        before[1].iter().map(|(d, _)| &d.glyph).collect::<Vec<_>>(),
        after[0].iter().map(|(d, _)| &d.glyph).collect::<Vec<_>>()
    );
    let mut want = rows_of(0..1, 4);
    want.extend(rows_of(2..3, 4));
    assert_eq!(record(&t, seen), (Some(1), want));
}

// Seed 4783 found IL cutting a right-to-left paragraph at the cursor's row
// and leaving the paragraph's row above it, drawn in another order without
// its tail, unmarked by position.
//
// References:
// - ADR-1004 D8: a row of a reordered paragraph changes whenever its
//   paragraph does.
#[cfg(feature = "bidi")]
#[test]
fn an_insert_that_cuts_a_paragraph_marks_its_rows_above() {
    covers_every_change(4783, BIDI_TEXT);
}

// Seed 3856 found SD dropping the tail of a right-to-left paragraph at the
// bottom and leaving the rest of it, moved down a row and drawn in another
// order, unmarked in place.
#[cfg(feature = "bidi")]
#[test]
fn a_scroll_down_that_drops_a_paragraphs_tail_marks_the_rest() {
    covers_every_change(3856, BIDI_TEXT);
}

// Seed 13658 found SU with full margins cutting a right-to-left paragraph
// that runs into the region's top row, and leaving the paragraph's row
// above the region, drawn in another order without its tail, unmarked.
#[cfg(feature = "bidi")]
#[test]
fn a_scroll_up_that_cuts_a_paragraph_marks_its_rows_above() {
    covers_every_change(13658, BIDI_TEXT);
}

/// Applies `edit` and checks that every cell drawn differently than before
/// is marked changed, by position and in place, for a display that drew
/// just before it. Fails as well when row `row` is drawn the same, since
/// the case then checks nothing.
#[cfg(feature = "bidi")]
fn marks_the_reordered_row(t: &mut Terminal, edit: &[u8], row: usize, at: &str) {
    let seen = t.screen_mut().checkpoint();
    let before = draw(t.screen(), seen);
    t.input(edit);
    let after = draw(t.screen(), seen);
    let glyphs = |d: &Drawing| {
        d.get(row)
            .map(|r| r.iter().map(|(d, _)| d.glyph.clone()).collect::<Vec<_>>())
    };
    assert_ne!(
        glyphs(&before),
        glyphs(&after),
        "{at}: row {row} is drawn the same"
    );
    for (r, (b, a)) in before.iter().zip(&after).enumerate() {
        for (c, ((was, _), (now, changed))) in b.iter().zip(a).enumerate() {
            assert!(
                was == now || *changed,
                "{at}: cell {r},{c} went from {was:?} to {now:?} unmarked"
            );
        }
    }
    moved_picture_matches(t.screen(), seen, &before, &after, at);
    applied_moves_match(t.screen(), seen, &before, &after, at);
}

// DL at a row that a right-to-left paragraph runs into from the row above
// takes the paragraph's tail away, and the row above then draws in the
// order it was written: "3 12" becomes "12 3". DL at the bottom margin,
// where a paragraph runs on below the margin, takes the paragraph's head
// away, and the row below the margin changes the same way.
#[cfg(feature = "bidi")]
#[test]
fn a_delete_that_cuts_a_paragraph_marks_its_rows_outside_the_region() {
    let hebrew = "\u{05D0}\u{05D1}\u{05D2}\u{05D3}";

    let mut t = Terminal::new(4, 3, 10);
    t.input(format!("\x1b[?2501h12 3{hebrew}").as_bytes());
    marks_the_reordered_row(&mut t, b"\x1b[2;1H\x1b[M", 0, "the row above");

    let mut t = Terminal::new(4, 3, 10);
    t.input(format!("\x1b[?2501h\x1b[2;1H{hebrew}12 3\x1b[1;2r\x1b[2;1H").as_bytes());
    marks_the_reordered_row(&mut t, b"\x1b[M", 2, "the row below the margin");
}

// SD in a region that a right-to-left paragraph runs into from the row
// above the top margin takes the paragraph's tail away, and the row above
// then draws in the order it was written. SD in a region whose bottom row
// runs on below the margin drops the paragraph's head, and the row below
// the margin changes the same way.
#[cfg(feature = "bidi")]
#[test]
fn a_scroll_down_that_cuts_a_paragraph_marks_its_rows_outside_the_region() {
    let hebrew = "\u{05D0}\u{05D1}\u{05D2}\u{05D3}";

    let mut t = Terminal::new(4, 3, 10);
    t.input(format!("\x1b[?2501h12 3{hebrew}\x1b[2;3r").as_bytes());
    marks_the_reordered_row(&mut t, b"\x1b[T", 0, "the row above the margin");

    let mut t = Terminal::new(4, 3, 10);
    t.input(format!("\x1b[?2501h\x1b[2;1H{hebrew}12 3\x1b[1;2r").as_bytes());
    marks_the_reordered_row(&mut t, b"\x1b[T", 2, "the row below the margin");
}

/// The moves the record gives a display at `since`, and the cells it
/// marks changed once the display applied them.
fn moves_record(t: &Terminal, since: vtium_term::Age) -> (Option<Vec<Move>>, Vec<(usize, usize)>) {
    let (moves, marks) = after_moves(t.screen(), since);
    let cells = marks
        .iter()
        .enumerate()
        .flat_map(|(r, row)| {
            row.iter()
                .enumerate()
                .filter(|&(_, &m)| m)
                .map(move |(c, _)| (r, c))
        })
        .collect();
    (moves, cells)
}

/// A move of rows `top` to `bottom` by `n` that the count leaves out.
fn range(top: usize, bottom: usize, n: isize) -> Move {
    Move {
        top,
        bottom,
        n,
        counted: false,
    }
}

const FIVE: &[u8] = b"one\r\ntwo\r\nsix\r\nten\r\nend";

// A line feed on the bottom margin moves the region's rows up one and
// leaves the rows outside it in place. The record holds the move, and the
// count stays: `X`, written on the region's second row after the display
// drew, is changed one row higher, the row that came in is changed whole,
// and `Y` outside the region stays where it was written.
//
// References:
// - ADR-1310 D2, "Moves of a range of rows": a scroll inside the margins.
#[test]
fn a_scroll_inside_margins_moves_the_ages_with_its_rows() {
    let mut t = Terminal::new(6, 5, 10);
    t.input(FIVE);
    t.input(b"\x1b[2;4r");
    let seen = t.screen_mut().checkpoint();
    t.input(b"\x1b[3;2HX\x1b[1;1HY\x1b[4;1H\n");
    assert_eq!(record(&t, seen).0, Some(0));
    let mut want = vec![(0, 0), (1, 1)];
    want.extend(rows_of(3..4, 6));
    assert_eq!(moves_record(&t, seen), (Some(vec![range(1, 3, 1)]), want));
    let palette = palette();
    let frame = t.screen().frame(&palette, seen);
    let rows: Vec<bool> = (0..5).map(|r| frame.row_changed_after_moves(r)).collect();
    assert_eq!(rows, [true, true, false, true, false]);
}

// A line feed on the alternate screen's bottom row moves every row, but
// the count holds only the main screen's moves: the record holds it as a
// move of a range of rows.
#[test]
fn a_scroll_on_the_alternate_screen_is_a_move_of_a_range() {
    let mut t = Terminal::new(6, 4, 10);
    t.input(b"\x1b[?1049h");
    t.input(b"one\r\ntwo\r\nsix\r\nten");
    let seen = t.screen_mut().checkpoint();
    t.input(b"\x1b[4;2HX\n");
    assert_eq!(record(&t, seen).0, Some(0));
    let mut want = vec![(2, 1)];
    want.extend(rows_of(3..4, 6));
    assert_eq!(moves_record(&t, seen), (Some(vec![range(0, 3, 1)]), want));
}

// IL moves the rows from the cursor's row to the bottom margin down, and
// DL moves them up; the rows above the cursor and below the margin stay.
// IL on the top row with the whole screen as margins is a move of a range
// too, since no line goes into the scrollback.
//
// References:
// - ADR-1310 D2, "Moves of a range of rows": the note on IL and DL.
#[test]
fn insert_and_delete_lines_move_the_rows_from_the_cursor_to_the_bottom_margin() {
    let mut t = Terminal::new(6, 5, 10);
    t.input(FIVE);
    let seen = t.screen_mut().checkpoint();
    t.input(b"\x1b[4;3HX\x1b[2;1H\x1b[L");
    assert_eq!(record(&t, seen).0, Some(0));
    let mut want = rows_of(1..2, 6);
    want.push((4, 2));
    assert_eq!(moves_record(&t, seen), (Some(vec![range(1, 4, -1)]), want));

    let mut t = Terminal::new(6, 5, 10);
    t.input(FIVE);
    t.input(b"\x1b[1;4r");
    let seen = t.screen_mut().checkpoint();
    t.input(b"\x1b[4;3HX\x1b[2;1H\x1b[2M");
    assert_eq!(record(&t, seen).0, Some(0));
    let mut want = vec![(1, 2)];
    want.extend(rows_of(2..4, 6));
    assert_eq!(moves_record(&t, seen), (Some(vec![range(1, 3, 2)]), want));

    let mut t = Terminal::new(6, 5, 10);
    t.input(FIVE);
    let seen = t.screen_mut().checkpoint();
    t.input(b"\x1b[1;1H\x1b[L");
    assert_eq!(record(&t, seen).0, Some(0));
    assert_eq!(
        moves_record(&t, seen),
        (Some(vec![range(0, 4, -1)]), rows_of(0..1, 6))
    );
}

// A line feed on the main screen's bottom row with the whole screen as
// margins is a move the count holds, and the log holds it too.
#[test]
fn a_line_feed_on_the_main_screen_is_a_counted_move() {
    let mut t = Terminal::new(6, 5, 10);
    t.input(FIVE);
    let seen = t.screen_mut().checkpoint();
    t.input(b"\n");
    assert_eq!(record(&t, seen).0, Some(1));
    let whole = Move {
        top: 0,
        bottom: 4,
        n: 1,
        counted: true,
    };
    assert_eq!(
        moves_record(&t, seen),
        (Some(vec![whole]), rows_of(4..5, 6))
    );
}

// While a selection is shown, a region's scroll marks everything, even
// with the selection outside the region, and while the labels of link
// hints are shown it marks the region's rows whole. Left and right
// margins narrower than the screen move only the cells between them,
// which are marked. None of them takes a move.
//
// References:
// - ADR-1310 D2, "A scroll record in every build": the scrolls that still
//   mark rows whole.
#[test]
fn a_selection_link_hints_and_side_margins_still_mark_rows() {
    let mut t = Terminal::new(6, 5, 10);
    t.input(FIVE);
    t.input(b"\x1b[2;4r");
    // the selection lies above the region, on a line the scroll leaves
    t.screen_mut().select_start(0, 0);
    t.screen_mut().select_to(2, 0);
    let seen = t.screen_mut().checkpoint();
    t.input(b"\x1b[4;1H\n");
    assert_eq!(
        moves_record(&t, seen),
        (None, rows_of(0..5, 6)),
        "selection"
    );

    let mut t = Terminal::new(6, 5, 10);
    t.input(b"\x1b]8;;x:a\x1b\\one\x1b]8;;\x1b\\\r\ntwo\r\nsix\r\nten\r\nend");
    let links = t.screen().view_links();
    let hints = links.into_iter().map(|l| (l, "a".to_owned())).collect();
    t.screen_mut().set_link_hints(hints);
    t.input(b"\x1b[2;4r");
    let seen = t.screen_mut().checkpoint();
    t.input(b"\x1b[4;1H\n");
    assert_eq!(
        moves_record(&t, seen),
        (Some(Vec::new()), rows_of(1..4, 6)),
        "link hints"
    );

    let mut t = Terminal::new(6, 5, 10);
    t.input(FIVE);
    t.input(b"\x1b[?69h\x1b[2;4s\x1b[2;4r");
    let seen = t.screen_mut().checkpoint();
    t.input(b"\x1b[4;2H\n");
    let want: Vec<_> = (1..4).flat_map(|r| (1..4).map(move |c| (r, c))).collect();
    assert_eq!(
        moves_record(&t, seen),
        (Some(Vec::new()), want),
        "side margins"
    );
}

// A display older than the move log's oldest move reads no moves, though
// the count still reads, and its frame marks every row that moved.
//
// References:
// - ADR-1310 D2, "Moves of a range of rows": a display older than the log
//   reads every moved row as marked.
#[test]
fn a_display_older_than_the_move_log_reads_every_moved_row() {
    let mut t = Terminal::new(6, 5, 10);
    t.input(FIVE);
    t.input(b"\x1b[2;4r");
    let old = t.screen_mut().checkpoint();
    // more checkpoints with a move than the log keeps
    for i in 0..200 {
        let step: &[u8] = if i % 2 == 0 {
            b"\x1b[4;1H\n"
        } else {
            b"\x1b[2;1H\x1bM"
        };
        t.input(step);
        t.screen_mut().checkpoint();
    }
    assert_eq!(record(&t, old).0, Some(0));
    assert_eq!(moves_record(&t, old), (None, rows_of(1..4, 6)));
}
