//! Smooth scrolling's pacing wired into the loop: a display that slides
//! takes the rows the terminal moved at each frame, asks for its next
//! frame once its flip completes or is overdue, and the head's pointer
//! maps through the lag the display shows. Each test takes one origin
//! from the host's clock and gives every turn's time as the origin plus a
//! whole number of nanoseconds, and counts frames, never wall time.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use vtium_platform::display::{DisplayId, Event};
use vtium_platform::event_loop::Loop;

use super::App;
use super::tests::{Still, no_fonts, seat_with, settle, shown_at};

const ONE_HEAD: &str = "version = 1\n[head a]\n[rules]\ndisplay connector:mem/A -> a\n";

/// A 60 Hz display's refresh interval, in whole nanoseconds.
const HZ60: u64 = 16_666_667;

/// `t0` and `nanos` nanoseconds.
fn at(t0: Instant, nanos: u64) -> Instant {
    t0 + Duration::from_nanos(nanos)
}

/// A seat whose head `a` smooth scrolls on one 60 Hz display, shown at
/// `t0` and settled, its screen full of lines so that the next line
/// scrolls it, and drawn once. With `row_slot`, the display draws the
/// row slot, as a path that shows the slide does.
fn seat(t0: Instant, row_slot: bool) -> (Loop<App>, App) {
    let (mut lp, mut app) = seat_with(
        &["--smooth-scroll=on", "--blink-text=off"],
        Some(ONE_HEAD),
        no_fonts(),
    );
    let mut video = Still::new(&[(1, "A")]);
    video.refresh_mhz = Some(60_000);
    app.add_video(PathBuf::from("/dev/mem0"), Box::new(video));
    shown_at(&mut app, t0);
    settle(&mut lp, &mut app, t0);
    let head = app.heads.first_mut().unwrap();
    if row_slot {
        for view in head.views.values_mut() {
            view.draw_row_slot();
        }
    }
    let text: String = (0..100).map(|n| format!("\r\nline {n}")).collect();
    head.console
        .session
        .term_mut()
        .terminal
        .input(text.as_bytes());
    head.draw_now = true;
    step(&mut lp, &mut app, t0);
    flip(&mut app);
    (lp, app)
}

/// The Still at `/dev/mem0` of `app`.
fn still(app: &mut App) -> &mut Still {
    let video = app.videos.get_mut(Path::new("/dev/mem0")).unwrap();
    video.as_any().downcast_mut::<Still>().unwrap()
}

/// The frames the display took so far.
fn frames(app: &mut App) -> usize {
    still(app).damage.len()
}

/// The flip of the display's last frame completes.
fn flip(app: &mut App) {
    still(app).events.push(Event::Flipped(DisplayId(1)));
}

/// A turn at `t`, then the turns at `t` that take back what the render
/// thread composed.
fn step(lp: &mut Loop<App>, app: &mut App, t: Instant) {
    app.turn(t);
    settle(lp, app, t);
}

/// The lag head `a`'s display shows, and the lag its pointer maps
/// through.
fn lags(app: &App) -> (i64, i64) {
    let head = app.heads.first().unwrap();
    let view = head.views.values().next().unwrap();
    (view.slide_lag(), head.lag)
}

/// The height of a row on head `a`'s display, in pixels.
fn row(app: &App) -> u32 {
    let head = app.heads.first().unwrap();
    head.views.values().next().unwrap().cell().height
}

/// Whether head `a`'s display asks for a frame of its slide at `t`.
fn asks(app: &App, t: Instant) -> bool {
    let head = app.heads.first().unwrap();
    head.views.values().next().unwrap().slide_asks(t)
}

/// The program prints a line on the bottom row, which scrolls the screen
/// by one row.
fn print_line(app: &mut App) {
    let head = app.heads.first_mut().unwrap();
    head.console
        .session
        .term_mut()
        .terminal
        .input(b"\r\nthe next line");
    head.draw_now = true;
}

// One new line slides over three frames of a 60 Hz display, each frame
// after the first taken at the turn after the last frame's flip, and the
// slide asks for no frame while a flip is in flight. The head's pointer
// maps through the lag of each frame. Rows of the built-in font on this
// small display are 8 pixels high, so the lag falls from 8 to 5, 3 and 0
// pixels. A frame the loop takes for another reason at the same turn,
// as for the output, moves the picture by nothing more.
//
// References:
// - ADR-1310 D3, rule 1 and "Pacing by flips".
// - ADR-1310 D11: the pointer is mapped again at each frame of a slide.
#[test]
fn a_new_line_slides_over_three_frames_each_after_a_flip() {
    let t0 = Instant::now();
    let (mut lp, mut app) = seat(t0, true);
    let start = HZ60 * 60;
    assert_eq!(row(&app), 8);
    print_line(&mut app);
    step(&mut lp, &mut app, at(t0, start));
    let taken = frames(&mut app);
    assert_eq!(lags(&app), (5, 5));
    // the flip is in flight: no frame
    assert!(!asks(&app, at(t0, start + HZ60 / 2)));
    step(&mut lp, &mut app, at(t0, start + HZ60 / 2));
    assert_eq!(frames(&mut app), taken);
    flip(&mut app);
    step(&mut lp, &mut app, at(t0, start + HZ60));
    assert_eq!(lags(&app), (3, 3));
    assert_eq!(frames(&mut app), taken + 1);
    flip(&mut app);
    step(&mut lp, &mut app, at(t0, start + 2 * HZ60));
    assert_eq!(lags(&app), (0, 0));
    assert_eq!(frames(&mut app), taken + 2);
    // the slide ended, so a flip asks for no frame more
    flip(&mut app);
    step(&mut lp, &mut app, at(t0, start + 3 * HZ60));
    assert_eq!(frames(&mut app), taken + 2);
}

// A flip that does not come leaves the display asking again a refresh
// interval after its frame was taken, and the loop's wait ends then.
//
// References:
// - ADR-1305 D4: a display whose flip is overdue asks again.
#[test]
fn a_slide_whose_flip_does_not_come_asks_again_a_refresh_later() {
    let t0 = Instant::now();
    let (mut lp, mut app) = seat(t0, true);
    let start = HZ60 * 60;
    print_line(&mut app);
    step(&mut lp, &mut app, at(t0, start));
    let taken = frames(&mut app);
    let wait = app.next_wake(at(t0, start + 1));
    assert!(
        wait.is_some_and(|w| w <= Duration::from_nanos(HZ60 - 1)),
        "the loop wakes at the overdue flip: {wait:?}"
    );
    step(&mut lp, &mut app, at(t0, start + HZ60));
    assert_eq!(frames(&mut app), taken + 1);
    assert_eq!(lags(&app), (3, 3));
}

// A display whose path does not draw the row slot does not slide: the
// new line shows at once, as with smooth scrolling off, the pointer maps
// as at rest, and the display asks for no frame of a slide.
//
// References:
// - ADR-1310 D4, "Proposed, requirements": a display whose path does not support an effect draws without it.
#[test]
fn a_display_without_the_row_slot_does_not_slide() {
    let t0 = Instant::now();
    let (mut lp, mut app) = seat(t0, false);
    let start = HZ60 * 60;
    print_line(&mut app);
    step(&mut lp, &mut app, at(t0, start));
    let taken = frames(&mut app);
    assert_eq!(lags(&app), (0, 0));
    flip(&mut app);
    step(&mut lp, &mut app, at(t0, start + HZ60));
    assert_eq!(frames(&mut app), taken);
}

// A change that is not a move of the whole screen ends the slide in
// progress with the lag at zero in the next frame: a screen clear, a
// switch to the alternate screen, a reset (RIS), a resize, and a scroll
// inside margins narrower than the screen.
//
// References:
// - ADR-1310 D1: every other change jumps, and ends any slide in progress.
// - ADR-1310, Verification, "Jumps end slides".
#[test]
fn a_clear_a_switch_of_screens_a_reset_a_resize_or_a_scroll_in_margins_ends_the_slide() {
    type Change = fn(&mut vtium_term::Terminal);
    let changes: [(&str, Change); 5] = [
        ("clear", |t| {
            t.input(b"\x1b[2J");
        }),
        ("alternate screen", |t| {
            t.input(b"\x1b[?1049h");
        }),
        ("reset", |t| {
            t.input(b"\x1bc");
        }),
        ("resize", |t| t.resize(30, 10)),
        ("margins", |t| {
            t.input(b"\x1b[2;10r\x1b[10;1H\n");
        }),
    ];
    for (what, change) in changes {
        let t0 = Instant::now();
        let (mut lp, mut app) = seat(t0, true);
        let start = HZ60 * 60;
        print_line(&mut app);
        step(&mut lp, &mut app, at(t0, start));
        assert_eq!(lags(&app), (5, 5), "{what}");
        flip(&mut app);
        let head = app.heads.first_mut().unwrap();
        change(&mut head.console.session.term_mut().terminal);
        head.draw_now = true;
        step(&mut lp, &mut app, at(t0, start + HZ60));
        assert_eq!(lags(&app), (0, 0), "{what}");
    }
}

// A wheel step back through the scrollback slides the picture the other
// way, as the person's scroll, and drops the output's lag in progress. A
// key the program receives then returns the view to the newest output,
// which jumps. A view that took that return for a scroll forward would
// slide it, and this test fails on it.
//
// References:
// - ADR-1310 D3, "The person's scroll".
// - ADR-1310 D1: the end of a view through the scrollback by a key the program receives jumps.
#[test]
fn the_wheel_slides_back_and_a_key_that_returns_the_view_jumps() {
    use vtium_platform::input::PointerEvent;
    use vtium_term::{Key, Mods};

    use crate::term::Input;
    let t0 = Instant::now();
    let (mut lp, mut app) = seat(t0, true);
    let start = HZ60 * 60;
    print_line(&mut app);
    step(&mut lp, &mut app, at(t0, start));
    assert_eq!(lags(&app), (5, 5));
    flip(&mut app);
    let head = app.heads.first_mut().unwrap();
    head.pointer_event(PointerEvent::Wheel(1), Mods::empty(), false, &mut None);
    step(&mut lp, &mut app, at(t0, start + HZ60));
    let (lag, pointer) = lags(&app);
    assert!(lag < 0 && lag > -24, "{lag}");
    assert_eq!(pointer, lag);
    flip(&mut app);
    let head = app.heads.first_mut().unwrap();
    let key = Key::press(0x61, 0x61, Mods::empty(), Some('a'));
    assert!(head.console.session.input(Input::Key(&key)).took);
    head.draw_now = true;
    step(&mut lp, &mut app, at(t0, start + 2 * HZ60));
    assert_eq!(lags(&app), (0, 0));
}

/// A seat whose head `a` smooth scrolls on one 60 Hz display on the GPU
/// path, on llvmpipe, shown at `t0` and settled with the head's render
/// thread started and its path known, its screen full of lines with the
/// cursor hidden, and drawn once.
#[cfg(feature = "gpu")]
fn seat_on_gpu(t0: Instant) -> (Loop<App>, App) {
    use std::sync::Arc;

    use crate::painter::{GpuSource, TestGpu};

    let (mut lp, mut app) = seat_with(
        &["--smooth-scroll=on", "--blink-text=off", "--hwaccel"],
        Some(ONE_HEAD),
        no_fonts(),
    );
    app.set_gpu_source(GpuSource::Test(Arc::new(TestGpu::default())));
    let mut video = Still::new(&[(1, "A")]);
    video.refresh_mhz = Some(60_000);
    app.add_video(PathBuf::from("/dev/mem0"), Box::new(video));
    shown_at(&mut app, t0);
    settle(&mut lp, &mut app, t0);
    // the turn after the render thread said the head draws on the GPU
    // path draws on it
    for _ in 0..2 {
        app.heads.first_mut().unwrap().draw_now = true;
        step(&mut lp, &mut app, t0);
        flip(&mut app);
    }
    let text: String = (0..100).map(|n| format!("\r\nline {n}")).collect();
    let head = app.heads.first_mut().unwrap();
    head.console
        .session
        .term_mut()
        .terminal
        .input(format!("\x1b[?25l{text}").as_bytes());
    head.draw_now = true;
    step(&mut lp, &mut app, t0);
    flip(&mut app);
    (lp, app)
}

// A display on the GPU path draws the row slot, so a new line slides
// there with no help from the test: the frame in the middle of the slide
// shows the screen as it shows at rest, moved down by the lag, and the
// line that left the top in the lines above. The display is 320x160 with
// rows 8 pixels high, so the grid fills it.
//
// References:
// - ADR-1310 D5: the row slot on the GPU path.
// - ADR-1310 D4, "Proposed, requirements": smooth scrolling runs where its path draws it.
#[cfg(feature = "gpu")]
#[test]
#[expect(clippy::indexing_slicing, reason = "a test fails by panicking")]
fn a_new_line_slides_on_the_gpu_path() {
    let t0 = Instant::now();
    let (mut lp, mut app) = seat_on_gpu(t0);
    let start = HZ60 * 60;
    assert_eq!(row(&app), 8);
    let before = still(&mut app).held();
    let line = before.len() / 160;
    print_line(&mut app);
    step(&mut lp, &mut app, at(t0, start));
    let (lag, _) = lags(&app);
    assert_eq!(lag, 5, "the display slides");
    let slid = still(&mut app).held();
    for n in 1..4u64 {
        flip(&mut app);
        step(&mut lp, &mut app, at(t0, start + n * HZ60));
    }
    assert_eq!(lags(&app), (0, 0));
    let rest = still(&mut app).held();
    assert_ne!(rest, before, "the line came in");
    let lag = usize::try_from(lag).unwrap();
    // every line of the frame in the middle of the slide is the line `lag`
    // lines above it at rest
    assert!(
        slid[lag * line..] == rest[..rest.len() - lag * line],
        "the screen moved down by the lag"
    );
    // above it, the bottom of the line that left the top
    assert!(
        slid[..lag * line] == before[(8 - lag) * line..8 * line],
        "the line that left the screen"
    );
}
