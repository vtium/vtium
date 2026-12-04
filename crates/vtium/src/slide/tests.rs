#![expect(
    clippy::arithmetic_side_effects,
    clippy::disallowed_methods,
    clippy::unwrap_used,
    reason = "a test's times and rows are small, its clock starts at the host's, and a test fails by panicking"
)]
//! The pacing driven by given times. Each test takes one origin from the
//! host's clock and gives every time as the origin plus a whole number of
//! nanoseconds, so what a test checks never depends on the time it runs
//! at. The tests count frames and pixels, never wall time.

use super::*;

/// A 60 Hz display's refresh interval, in whole nanoseconds.
const HZ60: u64 = 16_666_667;

const MS: u64 = 1_000_000;

const SECOND: u64 = 1_000_000_000;

/// Rows 20 pixels high, as ADR-1310 D3's example takes them.
const ROW: u32 = 20;

/// `t0` and `nanos` nanoseconds.
fn at(t0: Instant, nanos: u64) -> Instant {
    t0 + Duration::from_nanos(nanos)
}

/// A slide on a 60 Hz display, 48 rows high, under `pacing`.
fn slide(pacing: Pacing) -> Slide {
    Slide::new(pacing, ROW, 48, 4, Some(Duration::from_nanos(HZ60)))
}

/// What a frame of a display under a stream of output saw: the rows that
/// arrived since the frame before, and the step.
#[derive(Clone, Copy, Debug)]
struct Seen {
    rows: isize,
    step: Step,
    /// How far the picture moved at this frame, in subpixels.
    moved: i64,
    /// The lag left after the frame, in subpixels.
    lag: i64,
    /// How old the oldest part of the lag the picture has not shown is.
    behind: Duration,
}

/// Drives `s` through `frames` frames of a 60 Hz display from `t0`, the
/// first at `t0`, while the program prints `per_second` lines a second
/// from `t0` on, as the loop does: at each frame the rows the terminal
/// counted since the display's previous frame reach the slide, and then
/// the frame takes its step.
fn stream(s: &mut Slide, t0: Instant, per_second: u64, frames: u64) -> Vec<Seen> {
    let mut seen = Vec::new();
    let mut printed = 0;
    for k in 0..frames {
        let now = k * HZ60;
        let lines = now as u128 * u128::from(per_second) / u128::from(SECOND);
        let rows = lines as isize - printed;
        printed = lines as isize;
        let before = s.lag + rows as i64 * i64::from(ROW) * SUB;
        s.moved(rows, Source::Output, at(t0, now));
        let step = s.frame(at(t0, now));
        s.flipped();
        let behind = s.unshown.front().map_or(Duration::ZERO, |&(since, _)| {
            at(t0, now).duration_since(since)
        });
        seen.push(Seen {
            rows,
            step,
            moved: before - s.lag,
            lag: s.lag,
            behind,
        });
    }
    seen
}

// One new line at 60 Hz with the defaults slides over 3 frames: the
// minimum speed, 20 rows a second, sets each step at 6.7 pixels, and the
// lag falls from 20 to 13.3, 6.7 and 0 pixels. The display drew nothing
// for a second before the line, and the slide's first frame still takes
// a refresh interval's step, not the second's, which would close the line
// in one frame.
//
// References:
// - ADR-1310 D3, rule 1 and the example; the first frame's time.
// - ADR-1310, Verification, "The pacing, on given times".
#[test]
fn one_new_line_slides_over_three_frames_also_after_a_pause() {
    let t0 = Instant::now();
    let mut s = slide(Pacing::default());
    // a frame with nothing to slide, then a second of nothing
    assert_eq!(s.frame(at(t0, 0)), Step { rule: None, lag: 0 });
    let start = SECOND;
    s.moved(1, Source::Output, at(t0, start));
    let lags: Vec<Step> = (0..4)
        .map(|k| {
            let step = s.frame(at(t0, start + k * HZ60));
            s.flipped();
            step
        })
        .collect();
    let speed = Some(Rule::Speed);
    assert_eq!(
        lags,
        [
            Step {
                rule: speed,
                lag: 13
            },
            Step {
                rule: speed,
                lag: 7
            },
            Step {
                rule: speed,
                lag: 0
            },
            Step { rule: None, lag: 0 },
        ]
    );
    assert!(!s.sliding());
}

// A burst of three lines in one frame slides too: its pace, about 0.6 of
// a row a frame, stays under a row, and three rows are within the
// overscan.
//
// References:
// - ADR-1310 D3, the example: "A burst of three lines slides too".
#[test]
fn a_burst_of_three_lines_slides() {
    let t0 = Instant::now();
    let mut s = slide(Pacing::default());
    s.moved(3, Source::Output, t0);
    let mut frames = 0;
    while s.sliding() {
        let step = s.frame(at(t0, frames * HZ60));
        s.flipped();
        assert_eq!(step.rule, Some(Rule::Speed), "frame {frames}");
        frames += 1;
        assert!(frames < 60, "the slide ends");
    }
    assert!(
        frames > 3,
        "three lines take more frames than one: {frames}"
    );
}

// Twenty lines a second slide continuously. The picture runs at most the
// catch-up time behind, never as far as the maximum delay, and never more
// than a row; every frame moves by rule 1.
//
// References:
// - ADR-1310 D3, the example: "Twenty lines a second slide continuously".
#[test]
fn twenty_lines_a_second_slide_about_the_catch_up_time_behind() {
    let t0 = Instant::now();
    let mut s = slide(Pacing::default());
    let seen = stream(&mut s, t0, 20, 120);
    for (k, f) in seen.iter().enumerate() {
        assert_ne!(f.step.rule, Some(Rule::Rows), "frame {k}");
        assert_ne!(f.step.rule, Some(Rule::Delay), "frame {k}");
        assert!(f.lag <= i64::from(ROW) * SUB, "frame {k}: {f:?}");
    }
    let oldest = seen.iter().map(|f| f.behind).max().unwrap();
    // the minimum speed is the stream's own pace, so each line closes in
    // its 3 frames and the picture runs a frame behind at most
    assert!(
        oldest <= Pacing::default().catch_up,
        "the picture ran {oldest:?} behind"
    );
    assert!(
        oldest >= Duration::from_nanos(HZ60),
        "the picture ran {oldest:?} behind"
    );
}

// At 120 lines a second the output adds two rows a frame. Once the
// catch-up time has passed, rule 2 moves the text by exactly 2 rows a
// frame, as vtium scrolls without smooth scrolling, and rule 3 never
// fires. A pacing without rule 2 lets the lag reach the overscan's 4 rows
// and jump by 4 rows; this test fails on it.
//
// References:
// - ADR-1310 D3, rule 2 and the example's 120 lines a second.
#[test]
fn a_hundred_and_twenty_lines_a_second_move_two_rows_a_frame_by_rule_two() {
    let t0 = Instant::now();
    let mut s = slide(Pacing::default());
    let seen = stream(&mut s, t0, 120, 120);
    let row = i64::from(ROW) * SUB;
    for (k, f) in seen.iter().enumerate() {
        assert_ne!(f.step.rule, Some(Rule::Delay), "frame {k}: {f:?}");
    }
    // the catch-up time is about 5 frames at 60 Hz
    for (k, f) in seen.iter().enumerate().skip(6) {
        assert_eq!(f.rows, 2, "frame {k}");
        assert_eq!(f.step.rule, Some(Rule::Rows), "frame {k}");
        assert_eq!(f.moved, 2 * row, "frame {k}");
    }
}

// At 300 lines a second every step is a whole number of rows, five a
// frame, and the lag never passes the overscan's rows.
//
// References:
// - ADR-1310 D3, the example's 300 lines a second.
#[test]
fn three_hundred_lines_a_second_move_by_whole_rows() {
    let t0 = Instant::now();
    let mut s = slide(Pacing::default());
    let row = i64::from(ROW) * SUB;
    for (k, f) in stream(&mut s, t0, 300, 120).iter().enumerate().skip(1) {
        assert_eq!(f.moved % row, 0, "frame {k}: {f:?}");
        assert!(f.moved > 0, "frame {k}: {f:?}");
        assert!(f.lag < row, "frame {k}: {f:?}");
    }
}

// Under a slow pacing, the longest catch-up time and the lowest minimum
// speed, thirty lines a second grow the lag by half a row a frame, which
// rule 2 leaves alone and rule 1 closes only past 15 rows. Rule 3 keeps
// the picture within the overscan's 4 rows behind, jumping the text now
// and then. A pacing without rule 3 lets the lag grow past 4 rows under
// this stream; this test fails on it.
//
// References:
// - ADR-1310 D3, rule 3: the picture is never more than K rows behind.
#[test]
fn a_steady_stream_never_leaves_the_lag_past_the_overscan() {
    let t0 = Instant::now();
    let pacing = Pacing {
        catch_up: Duration::from_millis(500),
        min_speed: 1,
        max_delay: Duration::from_millis(1_000),
    };
    let mut s = slide(pacing);
    let seen = stream(&mut s, t0, 30, 600);
    assert!(
        seen.iter().any(|f| f.step.rule == Some(Rule::Delay)),
        "rule 3 fires"
    );
    assert!(seen.iter().all(|f| f.step.rule != Some(Rule::Rows)));
    for (k, f) in seen.iter().enumerate() {
        assert!(f.lag <= 4 * i64::from(ROW) * SUB, "frame {k}: {f:?}");
    }
}

// A lag past the overscan's rows moves at once by all its whole rows,
// leaving less than a row, even where its pace is under a row a frame,
// as on a 144 Hz display.
//
// References:
// - ADR-1310 D3, rule 3: the lag never passes K rows.
#[test]
fn a_lag_past_the_overscan_jumps_at_once() {
    let t0 = Instant::now();
    let refresh = Duration::from_nanos(SECOND / 144);
    let mut s = Slide::new(Pacing::default(), ROW, 48, 4, Some(refresh));
    s.moved(5, Source::Output, t0);
    let step = s.frame(t0);
    assert_eq!(
        step,
        Step {
            rule: Some(Rule::Delay),
            lag: 0
        }
    );
    // four rows are within the overscan, and slide
    s.moved(4, Source::Output, at(t0, SECOND));
    let step = s.frame(at(t0, SECOND));
    assert_eq!(step.rule, Some(Rule::Speed));
    assert!(step.lag > 3 * i64::from(ROW), "{step:?}");
}

// A lag whose oldest part is older than the maximum delay jumps in the
// next frame by its whole rows, leaving less than a row. A slow pacing,
// the longest catch-up time and the lowest minimum speed, keeps three
// rows sliding past 200 ms.
//
// References:
// - ADR-1310 D3, rule 3: the picture is never more than the maximum delay behind.
#[test]
fn a_lag_older_than_the_maximum_delay_jumps_in_the_next_frame() {
    let t0 = Instant::now();
    let pacing = Pacing {
        catch_up: Duration::from_millis(500),
        min_speed: 1,
        max_delay: Duration::from_millis(200),
    };
    let mut s = slide(pacing);
    s.moved(3, Source::Output, t0);
    let mut k = 0;
    loop {
        let now = k * HZ60;
        let step = s.frame(at(t0, now));
        s.flipped();
        if now <= 200 * MS {
            assert_eq!(step.rule, Some(Rule::Speed), "frame {k}: {step:?}");
            assert!(step.lag > i64::from(ROW), "frame {k}: {step:?}");
        } else {
            assert_eq!(step.rule, Some(Rule::Delay), "frame {k}: {step:?}");
            assert!(s.lag < i64::from(ROW) * SUB, "frame {k}: {step:?}");
            break;
        }
        k += 1;
    }
    assert_eq!(k, 12, "the first frame past 200 ms");
    // the fraction of a row that rule 3 left slides on under rule 1 and
    // ends: rule 3 moves whole rows only, so it cannot close that fraction
    let mut frames = 0;
    while s.sliding() {
        k += 1;
        frames += 1;
        assert!(frames <= 600, "the slide never ends: {s:?}");
        let step = s.frame(at(t0, k * HZ60));
        s.flipped();
        assert_eq!(step.rule, Some(Rule::Speed), "frame {k}: {step:?}");
    }
    assert!(!s.asks(at(t0, (k + 1) * HZ60)));
}

// A short maximum delay meets a slide of four rows while it still has a
// fraction of a row to go: rule 3 moves the whole rows, and the fraction
// left slides under rule 1 to its end, so the display stops asking for
// frames instead of redrawing at the refresh rate with the text off its
// place.
//
// References:
// - ADR-1310 D3, rule 3: the picture moves by all the whole rows of the lag.
#[test]
fn a_fraction_left_by_the_maximum_delay_slides_to_its_end() {
    let t0 = Instant::now();
    let pacing = Pacing {
        max_delay: Duration::from_millis(50),
        ..Pacing::default()
    };
    let mut s = slide(pacing);
    s.moved(4, Source::Output, t0);
    let mut rules = Vec::new();
    let mut k = 0;
    while s.sliding() {
        assert!(k < 60, "the slide never ends: {rules:?}");
        let step = s.frame(at(t0, k * HZ60));
        s.flipped();
        rules.push(step.rule);
        k += 1;
    }
    assert!(rules.contains(&Some(Rule::Delay)), "{rules:?}");
    assert_eq!(rules.last(), Some(&Some(Rule::Speed)), "{rules:?}");
    assert!(!s.asks(at(t0, k * HZ60)));
}

// More rows than the screen holds between two frames skip the slide: the
// display shows the newest frame at once, with the lag at zero.
//
// References:
// - ADR-1310 D3: a burst of more than a screen of output skips the slide.
#[test]
fn more_than_a_screen_of_output_skips_the_slide() {
    let t0 = Instant::now();
    let mut s = slide(Pacing::default());
    s.moved(2, Source::Output, t0);
    s.moved(49, Source::Output, t0);
    assert!(!s.sliding());
    assert_eq!(s.frame(t0), Step { rule: None, lag: 0 });
    // a screen's worth exactly does not skip, and moves by whole rows at
    // once
    s.moved(48, Source::Output, t0);
    assert!(s.sliding());
    assert_eq!(
        s.frame(t0),
        Step {
            rule: Some(Rule::Rows),
            lag: 0
        }
    );
}

// A change that is not a move of the whole screen, as a clear, a resize,
// a switch of screens or a reset, leaves the lag at zero in the next
// frame, and the next slide starts afresh with a refresh interval's step.
//
// References:
// - ADR-1310 D1: every other change jumps and ends the slide in progress.
#[test]
fn a_jump_ends_the_slide() {
    let t0 = Instant::now();
    let mut s = slide(Pacing::default());
    s.moved(3, Source::Output, t0);
    assert!(s.frame(t0).lag > 0);
    s.jump();
    assert_eq!(s.frame(at(t0, HZ60)), Step { rule: None, lag: 0 });
    // the next slide's first frame takes a refresh interval, a second on
    s.moved(1, Source::Output, at(t0, SECOND));
    assert_eq!(s.frame(at(t0, SECOND)).lag, 13);
}

// A wheel step or a key that moves the view adds to the lag in its own
// direction: back through the scrollback, the picture shows the text
// higher than the terminal puts it. A scroll back during an output slide
// drops the output's lag, and the view's lag starts alone.
//
// References:
// - ADR-1310 D3, "The person's scroll".
// - ADR-1310 D11: the lag is negative while the view slides back.
#[test]
fn a_scroll_back_during_an_output_slide_drops_the_output_s_lag() {
    let t0 = Instant::now();
    let mut s = slide(Pacing::default());
    s.moved(2, Source::Output, t0);
    assert_eq!(s.frame(t0).lag, 32);
    s.moved(-3, Source::View, at(t0, HZ60));
    assert_eq!(s.lag(), -60);
    // a second wheel step the same way adds to it
    s.moved(-1, Source::View, at(t0, HZ60));
    assert_eq!(s.lag(), -80);
    let step = s.frame(at(t0, HZ60));
    assert_eq!(step.rule, Some(Rule::Speed));
    assert!(step.lag < 0 && step.lag > -80, "{step:?}");
}

// While a program holds updates, a slide in progress goes on toward the
// frame the hold kept and stops there, output during the hold starts no
// slide until the hold ends, and the person's scroll through the
// scrollback slides during the hold.
//
// References:
// - ADR-1310 D3, "Synchronized output (DEC mode 2026)".
// - ADR-1310, Verification, "The hold".
#[test]
fn a_hold_keeps_output_from_sliding_until_it_ends() {
    let t0 = Instant::now();
    let mut s = slide(Pacing::default());
    s.moved(1, Source::Output, t0);
    s.frame(t0);
    s.flipped();
    s.hold(true, at(t0, HZ60));
    s.moved(2, Source::Output, at(t0, HZ60));
    let mut k = 1;
    while s.sliding() {
        s.frame(at(t0, k * HZ60));
        s.flipped();
        k += 1;
    }
    assert_eq!(k, 3, "the line's slide ends as without the hold");
    assert_eq!(s.frame(at(t0, k * HZ60)), Step { rule: None, lag: 0 });
    // the person's scroll slides during the hold
    s.moved(-1, Source::View, at(t0, 10 * HZ60));
    assert_eq!(s.frame(at(t0, 10 * HZ60)).lag, -13);
    s.jump();
    s.hold(true, at(t0, 11 * HZ60));
    // the hold's end starts the output's slide
    s.hold(false, at(t0, 12 * HZ60));
    assert!(!s.sliding(), "a jump during the hold drops its output");
    s.hold(true, at(t0, 13 * HZ60));
    s.moved(2, Source::Output, at(t0, 13 * HZ60));
    assert!(!s.sliding());
    s.hold(false, at(t0, 14 * HZ60));
    assert_eq!(s.lag(), 40);
    assert_eq!(s.frame(at(t0, 14 * HZ60)).rule, Some(Rule::Speed));
}

// A display that slides asks for its next frame once its last frame's
// flip completes, never while a frame is on its way, and again a refresh
// interval after its frame was taken when the flip does not come. With
// no slide it asks for nothing.
//
// References:
// - ADR-1310 D3, "Pacing by flips".
// - ADR-1305 D4: a flip that is overdue.
#[test]
fn a_slide_asks_for_a_frame_once_the_flip_completes() {
    let t0 = Instant::now();
    let mut s = slide(Pacing::default());
    assert!(!s.asks(t0));
    assert_eq!(s.due(t0), None);
    s.moved(1, Source::Output, t0);
    assert!(s.asks(t0));
    s.frame(t0);
    assert!(!s.asks(at(t0, 1)));
    assert_eq!(s.due(at(t0, 1)), Some(at(t0, HZ60)));
    s.flipped();
    assert!(s.asks(at(t0, 1)));
    s.frame(at(t0, HZ60));
    // the flip does not come: overdue a refresh after the frame
    assert!(!s.asks(at(t0, 2 * HZ60 - 1)));
    assert!(s.asks(at(t0, 2 * HZ60)));
    s.frame(at(t0, 2 * HZ60));
    assert!(!s.sliding());
    assert!(!s.asks(at(t0, 3 * HZ60)));
}

// The records of added lag stay bounded whatever arrives, and keep its
// sum.
#[test]
fn the_records_of_added_lag_stay_bounded() {
    let t0 = Instant::now();
    let mut s = Slide::new(Pacing::default(), ROW, 10_000, 10_000, None);
    for k in 0..1_000 {
        s.moved(1, Source::Output, at(t0, k));
    }
    assert!(s.unshown.len() <= RECORD && s.added.len() <= RECORD);
    let sum: i64 = s.unshown.iter().map(|&(_, px)| px).sum();
    assert_eq!(sum, 1_000 * i64::from(ROW) * SUB);
}

// The pointer maps through the picture: with rows 20 pixels high and 13
// pixels of lag left, a pointer 50 pixels past the grid's top is over
// terminal row 1, the floor of 37 over 20, and at rest over row 2. A lag
// that moves the text down past the pointer names the line above the
// screen, row -1, and one back through the scrollback names a row lower.
//
// References:
// - ADR-1310 D11: t = ⌊(y − grid_top − D) / h⌋, and its figure.
#[test]
fn the_pointer_names_the_row_the_picture_shows_under_it() {
    assert_eq!(row_under(50, 13, 20), 1);
    assert_eq!(row_under(50, 0, 20), 2);
    assert_eq!(row_under(5, 13, 20), -1);
    assert_eq!(row_under(50, -13, 20), 3);
    assert_eq!(row_under(0, 0, 0), 0);
}
