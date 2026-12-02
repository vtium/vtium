use vtium_term::{Age, Terminal};

use super::*;

// The snapshot holds the rows of history above the screen that its
// views ask for, and one more for the ink of the row above the last,
// each with its text; none before the screen has history, and none on
// the alternate screen.
//
// References:
// - ADR-1310 D2, "What the capture holds under `scroll-pan`": the K+1 rows above, where they exist.
#[cfg(feature = "scroll-pan")]
#[test]
fn a_snapshot_holds_the_rows_above_the_screen_that_its_views_ask_for() {
    let mut t = Terminal::new(4, 3, 1000);
    t.screen_mut().set_scrollback_max(100);
    let held = |t: &Terminal| {
        let s = Snapshot::take_reaching(t, 4);
        let frame = s.frame(Age::NEVER);
        let text = |row: isize| -> String {
            (0..2)
                .filter_map(|c| frame.cell_at(row, c))
                .map(|c| match c.glyph {
                    vtium_term::Glyph::Char(c) => c,
                    _ => ' ',
                })
                .collect()
        };
        (frame.rows_above(), text(-1), text(-5))
    };
    assert_eq!(held(&t).0, 0, "no history yet");
    for i in 0..20 {
        t.input(format!("{i:02}\r\n").as_bytes());
    }
    // the screen shows 18, 19 and the cursor's empty line
    assert_eq!(held(&t), (5, "17".into(), "13".into()));
    assert_eq!(Snapshot::take(&t).frame(Age::NEVER).rows_above(), 0);
    t.input(b"\x1b[?1049h");
    assert_eq!(held(&t).0, 0, "the alternate screen");
}

// ADR-1002, section 7: the frame a head's render thread draws from the
// snapshot carries the labels of link hints and vtium's note on the
// overlay row.
#[test]
fn a_snapshot_carries_the_labels_of_link_hints() {
    let mut terminal = Terminal::new(10, 2, 0);
    terminal.input(b"  \x1b]8;;x:a\x1b\\link\x1b]8;;\x1b\\");
    let links = terminal.screen().view_links();
    let screen = terminal.screen_mut();
    screen.set_link_hints(links.into_iter().map(|l| (l, "a".to_owned())).collect());
    screen.set_overlay_note(Some("pick".to_owned()));
    let snapshot = Snapshot::take(&terminal);
    let frame = snapshot.frame(Age::NEVER);
    let placed: Vec<_> = frame
        .link_hints()
        .iter()
        .map(|h| (h.label.as_str(), h.at))
        .collect();
    assert_eq!(placed, [("a", (2, 0))]);
    assert_eq!(frame.overlay().map(|o| (o.row, o.uri)), Some((1, "pick")));
}

// ADR-1004 D8 to D10: the frame a head's render thread draws from the
// snapshot shows a mixed line in the order vtium-term draws it, the
// cursor on the cell its logical cell is drawn in, and the selection
// on the logical cells it holds, wherever they are drawn.
#[cfg(feature = "bidi")]
#[test]
fn a_snapshot_draws_a_mixed_line_in_its_drawn_order() {
    // abc, shalom, (1), def; the cursor back on the shin, logical
    // column 4, which the row draws at column 11
    let mut terminal = Terminal::new(20, 1, 0);
    terminal.input("abc \u{5E9}\u{5DC}\u{5D5}\u{5DD} (1) def\x1b[5G".as_bytes());
    // a drag from the drawn 1 (logical 10) to the drawn shin (logical 4)
    terminal.screen_mut().select_start(5, 0);
    terminal.screen_mut().select_to(11, 0);
    let snapshot = Snapshot::take(&terminal);
    let frame = snapshot.frame(Age::NEVER);
    let row: String = frame
        .cells(0)
        .map(|c| match c.glyph {
            vtium_term::Glyph::Char(ch) => ch,
            _ => '.',
        })
        .collect();
    assert_eq!(row, "abc (1) \u{5DD}\u{5D5}\u{5DC}\u{5E9} def....");
    let cursor = frame.cursor();
    assert_eq!((cursor.col, cursor.rtl), (11, true));
    let selected: String = frame
        .cells(0)
        .map(|c| if c.selected { '#' } else { '.' })
        .collect();
    assert_eq!(selected, ".....#######........");
}

/// The files of the session side, each with the drawing side's types it
/// may name: the terminal, its snapshot, the session that holds the
/// terminal and its pty, the modules of what crosses the seam, a console,
/// and the console's pictures with the login picture, which name none;
/// and the loop's start and end of each console's session, which reaches
/// the consoles through the head that holds them, `Head`, and names
/// nothing else of the drawing side.
const SESSION_SIDE: [(&str, &str, &[&str]); 12] = [
    ("term.rs", include_str!("../term.rs"), &[]),
    ("term/snapshot.rs", include_str!("snapshot.rs"), &[]),
    ("term/local.rs", include_str!("local.rs"), &[]),
    ("term/input.rs", include_str!("input.rs"), &[]),
    ("term/requests.rs", include_str!("requests.rs"), &[]),
    ("term/settings.rs", include_str!("settings.rs"), &[]),
    ("term/pointer.rs", include_str!("pointer.rs"), &[]),
    ("term/pictures.rs", include_str!("pictures.rs"), &[]),
    ("head/console.rs", include_str!("../head/console.rs"), &[]),
    ("head/images.rs", include_str!("../head/images.rs"), &[]),
    (
        "head/images/login.rs",
        include_str!("../head/images/login.rs"),
        &[],
    ),
    (
        "app/sessions.rs",
        include_str!("../app/sessions.rs"),
        &["Head"],
    ),
];

/// The files of the drawing side whose types the session side must not
/// name: the view with its frames, overlay and scroll, and the head that
/// holds the displays.
const DRAWING_SIDE: [&str; 4] = [
    include_str!("../head/view.rs"),
    include_str!("../head/view/overlay.rs"),
    include_str!("../head/view/scroll.rs"),
    include_str!("../head.rs"),
];

/// The paths of the drawing side that the session side must not name:
/// the view's module, the painter, the GPU path, the fonts, the renderer,
/// the head's image turn, and the field that holds a head's views.
const DRAWING_PATHS: [&str; 7] = [
    "head::view",
    "crate::painter",
    "crate::gpu",
    "crate::font",
    "vtium_render",
    "image_turn",
    ".views",
];

/// The paths that the terminal's own files, `term.rs` and those under
/// `term/`, must not name: the head and the loop. A console and its
/// pictures still live under the head, so only the terminal's files are
/// held to these.
const HOST_PATHS: [&str; 2] = ["crate::head", "crate::app"];

/// The names of the types `text` declares, whatever their visibility.
fn types_declared(text: &str) -> Vec<&str> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let line = match line.strip_prefix("pub") {
                Some(rest) if rest.starts_with('(') => rest.split_once(") ")?.1,
                Some(rest) => rest.strip_prefix(' ')?,
                None => line,
            };
            ["struct ", "enum ", "type ", "trait "]
                .iter()
                .find_map(|kind| line.strip_prefix(kind))
        })
        .filter_map(|rest| {
            rest.split(|c: char| !c.is_alphanumeric() && c != '_')
                .next()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

/// Each identifier in `text`, a path taken apart at its `::`.
fn identifiers(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|word| !word.is_empty())
}

// The session side names nothing of the drawing side: none of its files,
// their comments included, names a type the view, the overlay, the
// scroll or the head declares, or a path into the view, the painter, the
// GPU path, the fonts, the renderer or a head's views. The loop's file
// of sessions names the head alone, through which it reaches the
// consoles, and asks the head whether it has a display. The terminal's
// own files name neither the head nor the loop. What a session gives the
// drawing is the screen as a `Snapshot` and plain values, so the session
// can later run in a process of its own.
//
// References:
// - ADR-1400 D4, "One process for each session": the two sides, and what crosses between them.
// - ADR-1513 D4: the card that keeps the two sides apart.
#[test]
fn the_session_side_names_nothing_of_the_drawing_side() {
    let types: Vec<&str> = DRAWING_SIDE
        .iter()
        .flat_map(|t| types_declared(t))
        .collect();
    for name in ["View", "Overlay", "Job", "Head", "ScrollDraw", "DrawHook"] {
        assert!(types.contains(&name), "the drawing side declares {name}");
    }
    let mut named = Vec::new();
    for (file, text, may) in SESSION_SIDE {
        for word in identifiers(text).filter(|w| types.contains(w) && !may.contains(w)) {
            named.push(format!("{file}: {word}"));
        }
        for path in DRAWING_PATHS.iter().filter(|p| text.contains(**p)) {
            named.push(format!("{file}: {path}"));
        }
        if file.starts_with("term") {
            for path in HOST_PATHS.iter().filter(|p| text.contains(**p)) {
                named.push(format!("{file}: {path}"));
            }
        }
    }
    assert_eq!(named, Vec::<String>::new(), "the session side names these");
}
