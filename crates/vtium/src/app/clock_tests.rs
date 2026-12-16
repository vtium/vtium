//! The frame clock wired into the loop, on llvmpipe: a head whose vtlook
//! holds a shader that reads the time draws a clock frame at each flip of
//! its display, the hold, the blank and a VT release stop the frames, and
//! the clock starts again from time 0. Each test takes one origin from the
//! host's clock and gives every turn's time as the origin plus a whole
//! number of nanoseconds, and counts frames and flips, never wall time.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use vtium_platform::display::{DisplayId, Event, Rect};
use vtium_platform::event_loop::Loop;
use vtium_render::gpu::Tick;

use super::App;
use super::tests::{Still, no_fonts, seat_with, settle, shown_at};
use crate::blank::Order;
use crate::painter::{GpuSource, TestGpu};
use crate::scratch::Scratch;

const ONE_HEAD: &str = "version = 1\n[display-group a]\n[rules]\ndisplay connector:mem/A -> a\n";

/// A 60 Hz display's refresh interval, in whole nanoseconds.
const HZ60: u64 = 16_666_667;

/// A shader that reads the time: it darkens the picture by the time's
/// fraction. `TIME` stands for its time line, and `FEEDBACK` for its
/// feedback line.
const ROLL: &str = r#"// roll.vtshader: the time as a shade, for the clock's tests.
#pragma vtium shader 1
#pragma vtium help "Darkens the picture by the time's fraction."
#pragma vtium license MIT
#pragma vtium reach 0
#pragma vtium reads 1
TIME
FEEDBACK

vec4 apply(vec2 at) {
    vec4 c = SPATIAL_IN(at);
    return vec4(c.rgb * (1.0 - 0.5 * fract(BODY)), c.a);
}
"#;

/// The shader `roll` with its time line, reading `vtTime`.
fn roll() -> String {
    ROLL.replace("TIME", "#pragma vtium time")
        .replace("FEEDBACK", "")
        .replace("BODY", "vtTime")
}

/// The shader `roll` with its time and feedback lines, blending its
/// previous frame into the time's shade.
fn afterglow() -> String {
    ROLL.replace("TIME", "#pragma vtium time")
        .replace("FEEDBACK", "#pragma vtium feedback")
        .replace("BODY", "vtTime + SPATIAL_PREV().r")
}

/// The shader `roll` with no time line, reading no time.
fn still_roll() -> String {
    ROLL.replace("TIME", "")
        .replace("FEEDBACK", "")
        .replace("BODY", "0.25")
}

/// The shader `roll` with its time line, which the driver refuses to
/// compile, since it calls a function nothing defines.
fn refused() -> String {
    ROLL.replace("TIME", "#pragma vtium time")
        .replace("FEEDBACK", "")
        .replace("BODY", "vtTime + nothing_defines_this(at)")
}

/// The display the tests draw: `A` on the device at `/dev/mem0`.
fn key() -> (PathBuf, DisplayId) {
    (PathBuf::from("/dev/mem0"), DisplayId(1))
}

/// `t0` and `nanos` nanoseconds.
fn at(t0: Instant, nanos: u64) -> Instant {
    t0 + Duration::from_nanos(nanos)
}

/// A seat whose head `a` draws on the GPU path, on llvmpipe, under the
/// vtlook `roll`, whose one spatial filter is the shader `shader`, shown
/// at `t0` on one display and settled, with the head's render thread
/// started and its path known. The test's GPU counts what the head's
/// context holds.
fn seat(dir: &Path, shader: &str, t0: Instant) -> (Loop<App>, App, Arc<TestGpu>) {
    use std::os::unix::fs::PermissionsExt;
    // the text's blink, which draws every 500 ms, is off, so that every
    // frame a test counts is a clock frame
    let (mut lp, mut app) = seat_with(
        &["--font-size=16", "--hwaccel", "--blink-text=off"],
        Some(ONE_HEAD),
        no_fonts(),
    );
    let gpu = Arc::new(TestGpu::default());
    app.set_gpu_source(GpuSource::Test(Arc::clone(&gpu)));
    let write = |file: &Path, text: &str| {
        std::fs::write(file, text).unwrap();
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o644)).unwrap();
    };
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let file = dir.join("roll.vtshader");
    write(&file, shader);
    write(&dir.join("roll.vtlook"), "version = 1\n[spatial roll]\n");
    let (chosen, said) =
        crate::head::look::read_test_vtlook("a", "roll", (&[dir], &[dir]), dir, &[file]);
    assert_eq!(said, None);
    app.heads.first_mut().unwrap().vtlook = chosen;
    // a display of two buffers draws into each only what the last two
    // frames changed, so a frame that changed nothing presents nothing
    let mut video = Still::new(&[(1, "A")]);
    video.buffers = 2;
    app.add_video(PathBuf::from("/dev/mem0"), Box::new(video));
    shown_at(&mut app, t0);
    settle(&mut lp, &mut app, t0);
    // the turn after the render thread said the head draws on the GPU
    // path gives the display its chain, and the one after starts its clock
    for _ in 0..2 {
        app.heads.first_mut().unwrap().draw_now = true;
        app.turn(t0);
        settle(&mut lp, &mut app, t0);
    }
    (lp, app, gpu)
}

/// The Still at `/dev/mem0` of `app`.
fn still(app: &mut App) -> &mut Still {
    let video = app.videos.get_mut(Path::new("/dev/mem0")).unwrap();
    video.as_any().downcast_mut::<Still>().unwrap()
}

/// The swaps the display took so far, each a frame queued.
fn swaps(app: &mut App) -> usize {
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

/// Whether head `a`'s display draws on the clock.
fn runs(app: &App) -> bool {
    app.heads.first().unwrap().frame_clock.runs(key())
}

/// The tick of the display's last clock frame since its clock started.
fn last(app: &App) -> Option<Tick> {
    app.heads.first().unwrap().frame_clock.last(key())
}

/// The whole display, as the damage of a clock frame covers it.
fn whole() -> Vec<Rect> {
    vec![Rect {
        x: 0,
        y: 0,
        width: 320,
        height: 160,
    }]
}

/// Writes `bytes` to the shown console's terminal, as the pty's output
/// does, and gives the replies the terminal made to them.
fn output(app: &mut App, bytes: &[u8]) -> Vec<u8> {
    let term = app.term_mut().unwrap();
    let mut replies = Vec::new();
    assert_eq!(
        term.parse(bytes, &mut |r| replies.extend_from_slice(r)),
        bytes.len()
    );
    replies
}

// An idle head whose vtlook reads the time queues one clock frame at each
// flip of its display, and none while the last one's flip has not come.
// Each clock frame presents the whole display, though nothing in the
// terminal changed, and takes the turn's time and the next frame count.
//
// References:
// - ADR-1305 D4: under `refresh` a display draws its next clock frame as soon as its last frame's flip completes, and never has two on their way.
// - ADR-1305 D6: every clock frame presents whole and queues a flip, an idle screen's included.
#[test]
fn an_idle_head_with_a_time_look_queues_one_frame_at_each_flip() {
    let t0 = Instant::now();
    let dir = Scratch::new("clock-idle");
    let (mut lp, mut app, _) = seat(&dir, &roll(), t0);
    assert!(runs(&app), "the display draws on the clock");
    // a steady cursor, whose blink would draw frames of its own
    output(&mut app, b"\x1b[2 q");
    flip(&mut app);
    step(&mut lp, &mut app, t0);
    let first = last(&app).unwrap();
    let mut prev = first;
    let before = swaps(&mut app);
    for n in 1..=100_u32 {
        let t = at(t0, u64::from(n) * HZ60);
        // no flip yet: the last frame is still on its way
        step(&mut lp, &mut app, t);
        let queued = before + n as usize - 1;
        assert_eq!(swaps(&mut app), queued, "no frame before the flip {n}");
        flip(&mut app);
        step(&mut lp, &mut app, t);
        assert_eq!(swaps(&mut app), queued + 1, "one frame at the flip {n}");
        assert_eq!(still(&mut app).damage.last(), Some(&whole()), "whole");
        let tick = last(&app).unwrap();
        assert_eq!(tick.frame(), first.frame() + n, "the frame count");
        assert_eq!(tick, prev.next(u64::from(n) * HZ60));
        prev = tick;
        // the tick a turn at `t` gives, from the clock's start at `t0`
        assert!((tick.time() - (f64::from(n) * HZ60 as f64 / 1e9) as f32).abs() < 1e-4);
    }
}

// A synchronized-output hold, a blank and a VT release each stop the
// display's clock frames: a flip asks for none while they last. The end of
// the hold draws the frame the hold owed and the clock goes on; the wake
// and the VT's return start the head's clock again from time 0 and
// frame 0.
//
// References:
// - ADR-1305 D3: a hold defers a clock frame as it defers any draw; a VT switch and a blank stop the clock, and a start begins again at 0.
// - ADR-1305 D1: each start of the head's clock begins at time 0 and frame 0.
#[test]
fn a_hold_a_blank_or_a_vt_release_stops_the_frames_and_a_start_begins_at_0() {
    let t0 = Instant::now();
    let dir = Scratch::new("clock-stops");
    let (mut lp, mut app, _) = seat(&dir, &roll(), t0);
    assert!(runs(&app));
    let mut n = 0_u64;
    let mut next = |app: &mut App, lp: &mut Loop<App>| {
        n += 1;
        let t = at(t0, n * HZ60);
        flip(app);
        step(lp, app, t);
        t
    };
    // the hold: the flips ask for no frame
    output(&mut app, b"\x1b[?2026h");
    next(&mut app, &mut lp);
    let held = swaps(&mut app);
    for _ in 0..3 {
        next(&mut app, &mut lp);
    }
    assert_eq!(swaps(&mut app), held, "no frame while the hold lasts");
    output(&mut app, b"\x1b[?2026l");
    let t = next(&mut app, &mut lp);
    assert!(swaps(&mut app) > held, "the hold's end draws");
    assert!(runs(&app), "a hold does not stop the clock");
    // the blank
    app.outside_order(Order::Blank, t);
    step(&mut lp, &mut app, t);
    assert!(!runs(&app), "the blank stops the clock");
    let blanked = swaps(&mut app);
    for _ in 0..3 {
        let t = next(&mut app, &mut lp);
        let clock = &app.heads.first().unwrap().frame_clock;
        assert!(clock.asks(t).is_empty(), "no display asks while blanked");
        assert_eq!(clock.due(t), None, "nor will");
    }
    assert_eq!(swaps(&mut app), blanked, "no frame while blanked");
    let woken = next(&mut app, &mut lp);
    app.outside_order(Order::Wake, woken);
    step(&mut lp, &mut app, woken);
    assert!(runs(&app), "the wake starts the clock");
    assert_eq!(last(&app), Some(Tick::first(0)), "again from time 0");
    next(&mut app, &mut lp);
    assert_eq!(last(&app).map(|t| t.frame()), Some(1), "and counts on");
    // the VT goes to another program, once the device let go
    app.vt.leave().unwrap();
    let t = next(&mut app, &mut lp);
    still(&mut app).events.push(Event::Asleep);
    step(&mut lp, &mut app, t);
    assert!(!app.vt.is_active(), "the VT is let go");
    assert!(!runs(&app), "a VT release stops the clock");
    let released = swaps(&mut app);
    for _ in 0..3 {
        next(&mut app, &mut lp);
    }
    assert_eq!(
        swaps(&mut app),
        released,
        "no frame while the VT is another's"
    );
    // the device sets its displays up again, and the head's render thread
    // draws them, before the clock starts
    app.vt.activate().unwrap();
    for _ in 0..10 {
        if last(&app).is_some() {
            break;
        }
        next(&mut app, &mut lp);
    }
    assert!(runs(&app), "the VT's return starts the clock");
    assert_eq!(last(&app), Some(Tick::first(0)), "again from time 0");
}

// A display whose chain the driver refuses to compile draws the built-in
// vtlook and stops asking for clock frames: its flips queue no frame, and
// the log says once that it draws without the vtlook's filters.
//
// References:
// - ADR-1305 D3: a display that its look's requirements or its floor put on the default look does not draw on the clock.
// - ADR-1304 D6: a shader the driver refuses leaves the display on the built-in vtlook, which the log says.
#[test]
fn a_display_whose_chain_the_driver_refused_stops_asking() {
    let t0 = Instant::now();
    let dir = Scratch::new("clock-refused");
    crate::getty::tests::logged();
    let (mut lp, mut app, _) = seat(&dir, &refused(), t0);
    let before = swaps(&mut app);
    for n in 1..=20_u64 {
        flip(&mut app);
        step(&mut lp, &mut app, at(t0, n * HZ60));
        assert!(!runs(&app), "the display does not draw on the clock");
    }
    assert_eq!(swaps(&mut app), before, "no frame at the flips");
    let notes: Vec<String> = crate::getty::tests::logged()
        .into_iter()
        .filter(|l| l.contains("without the vtlook's filters"))
        .collect();
    assert_eq!(notes.len(), 1, "{notes:#?}");
}

// A vtlook whose shader reads no time draws as it did before the clock:
// its display never draws on the clock, a flip queues no frame, and a
// change of one character presents only the cells it changed.
//
// References:
// - ADR-1305 D3: a display draws on the clock only while its look holds a filter that reads the time or its previous frame.
// - ADR-1305 D6: a look that reads neither keeps damage tracking.
#[test]
fn a_look_that_reads_no_time_draws_as_before() {
    let t0 = Instant::now();
    let dir = Scratch::new("clock-none");
    let (mut lp, mut app, _) = seat(&dir, &still_roll(), t0);
    let before = swaps(&mut app);
    for n in 1..=20_u64 {
        flip(&mut app);
        step(&mut lp, &mut app, at(t0, n * HZ60));
    }
    assert!(!runs(&app));
    assert_eq!(last(&app), None, "no frame took a tick");
    assert_eq!(swaps(&mut app), before, "no frame at the flips");
    output(&mut app, b"x");
    step(&mut lp, &mut app, at(t0, 21 * HZ60));
    assert_eq!(swaps(&mut app), before + 1, "the change draws");
    let damage = still(&mut app).damage.last().cloned().unwrap();
    assert!(!damage.is_empty() && damage != whole(), "{damage:?}");
}

/// The text of `line`, a character for each cell.
fn text(line: &vtium_term::Line) -> String {
    line.cells()
        .iter()
        .map(|c| match c.content() {
            vtium_term::Content::Char(ch) => ch,
            _ => ' ',
        })
        .collect()
}

/// What a terminal holds that a program can see: the screen's text, the
/// scrollback's, and the cursor's place.
type State = (Vec<String>, Vec<String>, (usize, usize));

/// The [`State`] of the shown console's terminal.
fn state(app: &mut App) -> State {
    let term = app.term_mut().unwrap();
    let screen = term.terminal.screen();
    (
        screen.lines().iter().map(text).collect(),
        screen.scrollback().map(text).collect(),
        screen.cursor(),
    )
}

/// A stream a program writes in parts: lines enough to scroll, colors,
/// modes set and asked for, and requests for the cursor's place and the
/// terminal's attributes, whose replies follow the modes.
const PARTS: [&[u8]; 6] = [
    b"\x1b[?7l\x1b[?2004h\x1b[31mred\x1b[0m\r\n",
    b"line 1\r\nline 2\r\nline 3\r\nline 4\r\nline 5\r\nline 6\r\n",
    b"\x1b[?7$p\x1b[?2004$p\x1b[6n",
    b"line 7\r\nline 8\r\nline 9\r\nline 10\r\nline 11\r\nline 12\r\n",
    b"\x1b[?7h\x1b[?7$p\x1b[c",
    b"\x1b[3;5Hend\x1b[6n",
];

/// Feeds [`PARTS`] to a head whose vtlook reads the time and its previous
/// frame, a part at each of `schedule`'s times, in nanoseconds from the
/// clock's start, with a flip and a turn between, and gives what the
/// terminal holds, its replies, and the tick of the last clock frame.
fn run(schedule: &[u64]) -> (State, Vec<u8>, Tick) {
    let t0 = Instant::now();
    let dir = Scratch::new("clock-schedule");
    let (mut lp, mut app, _) = seat(&dir, &afterglow(), t0);
    assert!(runs(&app));
    let mut replies = Vec::new();
    for (part, &nanos) in PARTS.iter().zip(schedule) {
        replies.extend(output(&mut app, part));
        flip(&mut app);
        step(&mut lp, &mut app, at(t0, nanos));
        flip(&mut app);
        step(&mut lp, &mut app, at(t0, nanos + HZ60 / 3));
    }
    (state(&mut app), replies, last(&app).unwrap())
}

// The time and the previous frame stay out of the terminal's state: one
// stream fed to a head whose vtlook reads both, under two schedules of
// given times, leaves the same text, scrollback, cursor and modes, and
// the same replies, while the frames took different ticks.
//
// References:
// - ADR-1305 D5: the tick and the history reach only present's pass, never the terminal's state.
#[test]
fn two_time_schedules_give_the_same_text_scrollback_modes_and_replies() {
    let steady: Vec<u64> = (1..=6).map(|n| n * HZ60).collect();
    let uneven = [
        5_000_000,
        90_000_000,
        91_000_000,
        1_500_000_000,
        2_000_000_000,
        7_300_000_000,
    ];
    let (a, a_replies, a_tick) = run(&steady);
    let (b, b_replies, b_tick) = run(&uneven);
    assert_eq!(a, b, "the text, the scrollback and the cursor");
    assert_eq!(
        a_replies, b_replies,
        "the replies and the modes they report"
    );
    assert!(!a_replies.is_empty());
    assert!(!a.1.is_empty(), "the stream scrolled");
    assert_ne!(a_tick.time(), b_tick.time(), "the frames took other times");
}

// A display that stops drawing on the clock under a vtlook that reads its
// previous frame frees its history at once: the blank leaves the head's
// context holding fewer textures, though no frame is drawn while blanked.
// The wake's first clock frame makes the history again, empty, and the
// context holds as many textures as before the blank.
//
// References:
// - ADR-1305 D2: the history is freed whenever the display stops, a blank included, and made again, empty, when it starts.
#[test]
fn a_blank_frees_the_history_and_the_wake_makes_it_again() {
    let t0 = Instant::now();
    let dir = Scratch::new("clock-history");
    let (mut lp, mut app, gpu) = seat(&dir, &afterglow(), t0);
    let live = || gpu.live.lock().unwrap().0;
    flip(&mut app);
    step(&mut lp, &mut app, at(t0, HZ60));
    assert!(runs(&app));
    let running = live();
    app.outside_order(Order::Blank, at(t0, HZ60));
    step(&mut lp, &mut app, at(t0, 2 * HZ60));
    assert!(!runs(&app));
    // the render thread frees it after the frames sent before; the wait
    // is bounded only so that the test fails instead of hanging
    for _ in 0..500 {
        if live() < running {
            break;
        }
        lp.dispatch(Some(Duration::from_millis(10)), &mut app)
            .unwrap();
    }
    assert!(
        live() < running,
        "the history goes at the blank: {} of {running}",
        live()
    );
    app.outside_order(Order::Wake, at(t0, 3 * HZ60));
    step(&mut lp, &mut app, at(t0, 3 * HZ60));
    assert!(runs(&app));
    assert_eq!(live(), running, "the wake makes it again");
}

// A change of the head's vtlook starts the head's clock again from time
// 0 and frame 0, and the head's move to the CPU path stops it: the CPU
// path draws no shader that reads the time.
//
// References:
// - ADR-1305 D1: a change of look restarts every animation from zero.
// - ADR-1305 D3 and D7: a head on the CPU path never draws on the clock.
#[test]
fn a_change_of_look_starts_again_at_0_and_the_cpu_path_stops_the_clock() {
    use crate::painter::Fault;
    let t0 = Instant::now();
    let dir = Scratch::new("clock-look");
    let (mut lp, mut app, gpu) = seat(&dir, &roll(), t0);
    for n in 1..=5 {
        flip(&mut app);
        step(&mut lp, &mut app, at(t0, n * HZ60));
    }
    assert!(
        last(&app).is_some_and(|t| t.frame() >= 5),
        "{:?}",
        last(&app)
    );
    // the head takes another vtlook, as a reload or a login after the
    // batch changed gives it
    std::fs::write(dir.join("roll.vtshader"), afterglow()).unwrap();
    let file = dir.join("roll.vtshader");
    let (chosen, said) =
        crate::head::look::read_test_vtlook("a", "roll", (&[&dir], &[&dir]), &dir, &[file]);
    assert_eq!(said, None);
    let head = app.heads.first_mut().unwrap();
    assert_ne!(head.vtlook, chosen);
    head.vtlook = chosen;
    head.look_changed = true;
    app.give_colors_again(0);
    let t = at(t0, 6 * HZ60);
    flip(&mut app);
    step(&mut lp, &mut app, t);
    assert!(runs(&app));
    assert_eq!(last(&app), Some(Tick::first(0)), "again from time 0");
    // the GPU path ends, and the head draws on the CPU path
    gpu.faults.lock().unwrap().push_back(Fault::ContextLost);
    for n in 7..=9 {
        app.heads.first_mut().unwrap().draw_now = true;
        flip(&mut app);
        step(&mut lp, &mut app, at(t0, n * HZ60));
    }
    assert!(!runs(&app), "the CPU path draws no clock frame");
}
