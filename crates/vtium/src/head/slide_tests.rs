#![expect(
    clippy::disallowed_methods,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "a test's clock is the host's, and a test fails by panicking"
)]
//! The pointer while the text slides: it names the cell the display shows
//! under it. Each test sets the lag the head's display shows, as the
//! loop's frame of a slide sets it, and presses at a still pointer.

use std::rc::Rc;
use std::time::Instant;

use vtium_platform::input::{Button, PointerEvent};
use vtium_render::Orientation;
use vtium_term::{Mods, MouseButton, MouseEvent};

use super::*;
use crate::term::{Clock, Snapshot};

/// A head whose rows are 20 pixels high and 10 wide, whose screen holds
/// lines of text, with the pointer showing 15 pixels across and 50 down
/// the grid, in the cell of column 1 and row 2 at rest.
fn head() -> Head {
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let clock: Clock = Rc::new(Instant::now);
    let mut head = Head::new(
        "h",
        &config,
        Vec::new(),
        terminal(&config, (0, 0), 0, clock),
    );
    let text: String = (0..40).map(|n| format!("line{n}\r\n")).collect();
    head.console
        .session
        .term_mut()
        .terminal
        .input(text.as_bytes());
    let screen = head.console.session.term().terminal.screen();
    head.grid = (screen.cols(), screen.rows());
    head.cell = (10, 20);
    head.pointer.x = 15;
    head.pointer.y = 50;
    head.pointer.visible = true;
    head
}

/// A press of the left button's report at the pointer, as the program
/// would get it.
fn press(head: &Head) -> Option<crate::term::Report> {
    head.pointer_report(MouseButton::Left, MouseEvent::Press, Mods::empty())
}

/// The rows of the shown console's screen that hold the selection.
fn selected(head: &Head) -> Vec<usize> {
    let snapshot = Snapshot::take(&head.console.session.term().terminal);
    (0..snapshot.selection.len())
        .filter(|&r| !snapshot.selection[r].is_empty())
        .collect()
}

// With rows 20 pixels high and 13 pixels of lag left, the pointer 50
// pixels past the grid's top is over the line drawn there, terminal row
// 1, and a report names it, with its pixel 13 pixels up, inside that
// cell. The same press at rest names row 2. The pointer's place is in the
// grid's pixels, so the mapping holds at all four turns. A mapping that
// ignores the lag names row 2 in the middle of the slide, and fails.
//
// References:
// - ADR-1310 D11: t = ⌊(y − grid_top − D) / h⌋, and its figure.
// - ADR-1310, Verification, "The pointer during a slide".
#[test]
fn a_press_in_the_middle_of_a_slide_names_the_line_drawn_under_the_pointer() {
    let mut head = head();
    for turn in [
        Orientation::Normal,
        Orientation::Right,
        Orientation::UpsideDown,
        Orientation::Left,
    ] {
        head.orientation = turn;
        head.lag = 13;
        let report = press(&head).unwrap();
        assert_eq!((report.cell, report.pixel), ((1, 1), (15, 37)), "{turn:?}");
        assert_eq!(head.pointer_over(), Some((1, 1)), "{turn:?}");
        head.lag = 0;
        let report = press(&head).unwrap();
        assert_eq!((report.cell, report.pixel), ((1, 2), (15, 50)), "{turn:?}");
        assert_eq!(head.pointer_over(), Some((1, 2)), "{turn:?}");
    }
}

// A press over a line that the terminal has already moved off the screen
// sends the program no report, and the pointer hovers no cell there: the
// line above the screen while new output slides the text up, and the
// line below it while the view slides back through the scrollback.
//
// References:
// - ADR-1310 D11: a press on a line already moved off the screen sends no report.
#[test]
fn a_press_on_a_line_moved_off_the_screen_sends_no_report() {
    let mut head = head();
    head.lag = 13;
    head.pointer.y = 5;
    assert_eq!(press(&head), None);
    assert_eq!(head.pointer_over(), None);
    let bottom = u32::try_from(head.grid.1).unwrap() * 20;
    head.lag = -13;
    head.pointer.y = bottom - 5;
    assert_eq!(press(&head), None);
    assert_eq!(head.pointer_over(), None);
    head.lag = 0;
    assert!(press(&head).is_some());
}

// A selection started in the middle of a slide lands on the line the
// person sees under the pointer, and stays on that line as the slide
// ends, since the slide moves only the picture.
//
// References:
// - ADR-1310 D11: a selection follows its line as it slides.
#[test]
fn a_selection_started_in_the_middle_of_a_slide_stays_on_its_line() {
    let mut head = head();
    head.lag = 13;
    let click = |head: &mut Head, double_click: bool| {
        for pressed in [true, false] {
            let event = PointerEvent::Button {
                button: Button::Left,
                pressed,
                double_click,
            };
            head.pointer_event(event, Mods::empty(), false, &mut None);
        }
    };
    click(&mut head, false);
    click(&mut head, true);
    assert_eq!(selected(&head), [1]);
    // the slide ends: no display slides
    head.slide_moved();
    assert_eq!(head.lag, 0);
    assert_eq!(selected(&head), [1]);
}
