#![expect(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::disallowed_methods,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "a test's times are small, its clock starts at the host's, and a test fails by panicking"
)]
//! The frame clock driven by given times and events. Each test takes one
//! origin from the host's clock and gives every time as the origin plus a
//! whole number of nanoseconds, so what a test checks never depends on
//! the time it runs at. The tests count frames and flips, never wall time.

use std::num::NonZeroU16;

use super::*;

const A: DisplayId = DisplayId(1);
const B: DisplayId = DisplayId(2);

/// A 60 Hz display's refresh interval, in whole nanoseconds.
const HZ60: u64 = 16_666_667;

const SECOND: u64 = 1_000_000_000;

/// The interval of a 60 Hz display.
fn hz60() -> Option<Duration> {
    Some(Duration::from_nanos(HZ60))
}

/// `t0` and `nanos` nanoseconds.
fn at(t0: Instant, nanos: u64) -> Instant {
    t0 + Duration::from_nanos(nanos)
}

fn per_second(n: u16) -> LookClock {
    LookClock::PerSecond(NonZeroU16::new(n).unwrap())
}

/// A head's clock under `rate`, its VT active at `t0`, with display A at
/// 60 Hz drawing a look that reads the time.
fn running(rate: LookClock, t0: Instant) -> FrameClock {
    let mut c = FrameClock::new(rate);
    c.set_display(A, true, hz60(), t0);
    c.activate(t0);
    c
}

/// Drives display A through `refreshes` refreshes of a 60 Hz display from
/// `t0`, the first at `t0`, as the loop would: at each turn it takes a frame for each display
/// that asks, a frame taken flips at the next refresh, and the loop turns
/// at each refresh and at the clock's due time. Checks at every turn that
/// no display with a frame on its way asks again. Returns each frame's
/// time and tick.
fn drive(c: &mut FrameClock, t0: Instant, refreshes: u64) -> Vec<(u64, Tick)> {
    let mut frames = Vec::new();
    let mut on_its_way = false;
    let mut now = 0;
    let mut refresh = 0;
    loop {
        for id in c.asks(at(t0, now)) {
            assert!(!on_its_way, "a second frame asked at {now} before the flip");
            frames.push((now, c.take(id, at(t0, now))));
            on_its_way = true;
        }
        let vblank = (refresh + 1) * HZ60;
        let next = c
            .due(at(t0, now))
            .map(|d| d.duration_since(t0).as_nanos() as u64)
            .filter(|&d| d < vblank)
            .unwrap_or(vblank);
        if next == vblank {
            refresh += 1;
            if refresh == refreshes {
                return frames;
            }
            if std::mem::take(&mut on_its_way) {
                c.flipped(A);
            }
        }
        now = next;
    }
}

// Activation starts the head's clock at time 0 and frame 0 under a look
// that reads the time; before it the display asks for nothing and a frame
// takes the still tick.
#[test]
fn activation_starts_the_clock_at_0() {
    let t0 = Instant::now();
    let mut c = FrameClock::new(LookClock::Refresh);
    c.set_display(A, true, hz60(), t0);
    assert!(!c.runs(A));
    assert!(c.asks(at(t0, SECOND)).is_empty());
    assert_eq!(c.take(A, at(t0, SECOND)), Tick::STILL);
    c.activate(at(t0, 5 * SECOND));
    assert!(c.runs(A));
    assert_eq!(c.asks(at(t0, 5 * SECOND)), [A]);
    assert_eq!(c.take(A, at(t0, 5 * SECOND)), Tick::first(0));
    c.flipped(A);
    assert_eq!(
        c.take(A, at(t0, 5 * SECOND + HZ60)),
        Tick::new(HZ60, 1, HZ60)
    );
}

// Deactivation, a blank, `look-clock=off`, the display's move to the CPU
// path or its fall to the default look each stop the clock: the display
// asks for nothing, wakes the loop at no time, and takes the still tick.
// Whatever starts it again starts it at 0.
#[test]
fn each_stop_stops_the_clock_and_the_next_start_begins_at_0() {
    type Event = fn(&mut FrameClock, Instant);
    let cases: [(&str, Event, Event); 4] = [
        ("deactivation", |c, t| c.deactivate(t), |c, t| c.activate(t)),
        ("a blank", |c, t| c.blank(t), |c, t| c.wake(t)),
        (
            "look-clock=off",
            |c, t| c.set_rate(LookClock::Off, t),
            |c, t| c.set_rate(LookClock::Refresh, t),
        ),
        (
            "the CPU path or the default look",
            |c, t| c.set_display(A, false, hz60(), t),
            |c, t| c.set_display(A, true, hz60(), t),
        ),
    ];
    for (name, stop, start) in cases {
        let t0 = Instant::now();
        let mut c = running(LookClock::Refresh, t0);
        drive(&mut c, t0, 10);
        stop(&mut c, at(t0, SECOND));
        assert!(!c.runs(A), "{name}");
        for later in [SECOND, 2 * SECOND, 60 * SECOND] {
            assert!(c.asks(at(t0, later)).is_empty(), "{name}");
            assert_eq!(c.due(at(t0, later)), None, "{name}");
        }
        assert_eq!(c.take(A, at(t0, 2 * SECOND)), Tick::STILL, "{name}");
        c.flipped(A);
        assert!(c.asks(at(t0, 3 * SECOND)).is_empty(), "{name}");
        start(&mut c, at(t0, 7 * SECOND));
        assert_eq!(c.asks(at(t0, 7 * SECOND)), [A], "{name}");
        assert_eq!(c.take(A, at(t0, 7 * SECOND)), Tick::first(0), "{name}");
    }
}

// A blank stops the clock even while the VT stays active, and a wake
// starts it again at 0.
#[test]
fn a_blank_stops_the_clock_and_a_wake_restarts_it() {
    let t0 = Instant::now();
    let mut c = running(LookClock::Refresh, t0);
    drive(&mut c, t0, 3);
    c.blank(at(t0, SECOND));
    for n in 0..1000 {
        let now = at(t0, SECOND + n * HZ60);
        c.flipped(A);
        assert!(c.asks(now).is_empty());
        assert_eq!(c.take(A, now), Tick::STILL);
    }
    c.wake(at(t0, 30 * SECOND));
    assert_eq!(c.take(A, at(t0, 30 * SECOND)), Tick::first(0));
}

// A look without a filter that reads the time or its previous frame asks
// for no frame over a thousand flips; one with such a filter asks for one
// at each flip.
#[test]
fn only_a_look_that_reads_the_time_asks_for_frames() {
    let t0 = Instant::now();
    let mut still = FrameClock::new(LookClock::Refresh);
    still.set_display(A, false, hz60(), t0);
    still.activate(t0);
    for n in 0..1000 {
        still.flipped(A);
        assert!(still.asks(at(t0, n * HZ60)).is_empty());
        assert_eq!(still.due(at(t0, n * HZ60)), None);
    }
    let mut c = running(LookClock::Refresh, t0);
    let frames = drive(&mut c, t0, 1000);
    assert_eq!(frames.len(), 1000);
    assert_eq!(frames.last().unwrap().1.frame(), 999);
}

// Under `refresh` a display asks for one frame at each flip and none
// while a frame is on its way, so it never has two on their way; each
// frame's tick is the next frame count, one refresh later.
#[test]
fn refresh_asks_for_one_frame_at_each_flip() {
    let t0 = Instant::now();
    let mut c = running(LookClock::Refresh, t0);
    for n in 0..1000 {
        let now = at(t0, n * HZ60);
        if n > 0 {
            c.flipped(A);
        }
        assert_eq!(c.asks(now), [A], "refresh {n}");
        let tick = c.take(A, now);
        assert_eq!(tick.frame(), n as u32);
        assert_eq!(
            tick,
            Tick::new(n * HZ60, n as u32, if n == 0 { 0 } else { HZ60 })
        );
        assert!(c.asks(now).is_empty(), "refresh {n}");
        assert!(
            c.asks(at(t0, n * HZ60 + HZ60 - 1)).is_empty(),
            "refresh {n}"
        );
    }
}

// Under a number below the refresh rate, no frame is asked before its due
// time, the next frame is due that long after the last was taken, and the
// display draws that many frames a second: after its first frame, 30 more
// in the next 60 refreshes of a 60 Hz display, each tick a thirtieth of a
// second after the one before.
#[test]
fn a_number_paces_at_that_rate() {
    let t0 = Instant::now();
    let mut c = running(per_second(30), t0);
    let frames = drive(&mut c, t0, 61);
    let after_the_first = frames.iter().filter(|(t, _)| (1..=60 * HZ60).contains(t));
    assert_eq!(after_the_first.count(), 30);
    for pair in frames.windows(2) {
        let ((before, _), (after, tick)) = (pair[0], pair[1]);
        assert!(after - before >= SECOND / 30, "{before} then {after}");
        assert!((tick.delta() - 1.0 / 30.0).abs() < 1e-6, "{}", tick.delta());
    }
    // between two frames the loop wakes at the due time, not before
    let mut c = running(per_second(30), t0);
    c.take(A, t0);
    c.flipped(A);
    assert!(c.asks(at(t0, HZ60)).is_empty());
    assert_eq!(c.due(at(t0, HZ60)), Some(at(t0, SECOND / 30)));
    assert!(c.asks(at(t0, SECOND / 30 - 1)).is_empty());
    assert_eq!(c.asks(at(t0, SECOND / 30)), [A]);
}

// A number at or above the display's refresh rate paces by flips, as
// `refresh` does.
#[test]
fn a_number_above_the_refresh_rate_draws_as_refresh() {
    let t0 = Instant::now();
    let mut refresh = running(LookClock::Refresh, t0);
    let want = drive(&mut refresh, t0, 120);
    for n in [60, 120, 1000] {
        let mut c = running(per_second(n), t0);
        assert_eq!(drive(&mut c, t0, 120), want, "look-clock={n}");
    }
}

// Under `refresh`, a display whose last frame has seen no flip for one
// refresh interval asks again, and goes on asking at that interval only
// while the flip is overdue. Once a flip completes it paces by flips
// again. A frame whose flip is still to come within the interval asks for
// nothing.
#[test]
fn the_fallback_asks_only_while_a_flip_is_overdue() {
    let t0 = Instant::now();
    let mut c = running(LookClock::Refresh, t0);
    c.take(A, t0);
    assert!(
        c.asks(at(t0, HZ60 - 1)).is_empty(),
        "the flip is not overdue yet"
    );
    assert_eq!(c.due(t0), Some(at(t0, HZ60)));
    assert_eq!(c.asks(at(t0, HZ60)), [A], "the flip is overdue");
    assert_eq!(c.take(A, at(t0, HZ60)), Tick::new(HZ60, 1, HZ60));
    assert!(c.asks(at(t0, 2 * HZ60 - 1)).is_empty());
    assert_eq!(c.due(at(t0, HZ60)), Some(at(t0, 2 * HZ60)));
    assert_eq!(c.asks(at(t0, 2 * HZ60)), [A]);
    c.take(A, at(t0, 2 * HZ60));
    // a flip comes: the next frame follows it, and the fallback waits for
    // the next overdue flip
    c.flipped(A);
    let now = at(t0, 2 * HZ60 + 1000);
    assert_eq!(c.asks(now), [A]);
    c.take(A, now);
    assert!(c.asks(at(t0, 3 * HZ60 + 999)).is_empty());
    assert_eq!(c.asks(at(t0, 3 * HZ60 + 1000)), [A]);
}

// The fallback covers `refresh` alone, and a display that reports no
// refresh rate has no interval to fall back at: both wait for the flip.
#[test]
fn a_cap_or_an_unknown_rate_waits_for_the_flip() {
    let t0 = Instant::now();
    let mut capped = running(per_second(30), t0);
    capped.take(A, t0);
    let mut unknown = FrameClock::new(LookClock::Refresh);
    unknown.set_display(A, true, None, t0);
    unknown.activate(t0);
    unknown.take(A, t0);
    for c in [&capped, &unknown] {
        for later in [HZ60, SECOND, 60 * SECOND] {
            assert!(c.asks(at(t0, later)).is_empty());
        }
        assert_eq!(c.due(t0), None);
    }
}

// Mirrored displays of one head read the same time in the same turn. A
// display that joins a minute later reads the head's time, and counts
// its own frames from 0.
#[test]
fn mirrored_displays_read_the_same_time() {
    let t0 = Instant::now();
    let mut c = FrameClock::new(LookClock::Refresh);
    c.set_display(A, true, hz60(), t0);
    c.set_display(B, true, hz60(), t0);
    c.activate(t0);
    assert_eq!(c.asks(t0), [A, B]);
    let (a, b) = (c.take(A, t0), c.take(B, t0));
    assert_eq!((a, b), (Tick::first(0), Tick::first(0)));
    c.flipped(A);
    c.flipped(B);
    let now = at(t0, HZ60);
    assert_eq!(c.take(A, now).time(), c.take(B, now).time());

    let mut c = running(LookClock::Refresh, t0);
    let frames = drive(&mut c, t0, 3600);
    let minute = 60 * SECOND;
    c.flipped(A);
    c.set_display(B, true, hz60(), at(t0, minute));
    assert_eq!(c.asks(at(t0, minute)), [A, B]);
    let (a, b) = (c.take(A, at(t0, minute)), c.take(B, at(t0, minute)));
    assert_eq!(a.time(), b.time());
    assert_eq!(b, Tick::first(minute));
    assert_eq!(a.frame(), frames.len() as u32);
}

// The head's clock runs while any of its displays runs: a display that
// stops leaves the other's time running, and only when the last stops
// does the next start begin at 0 again.
#[test]
fn the_heads_clock_stops_with_its_last_display() {
    let t0 = Instant::now();
    let mut c = FrameClock::new(LookClock::Refresh);
    c.set_display(A, true, hz60(), t0);
    c.set_display(B, true, hz60(), t0);
    c.activate(t0);
    c.take(A, t0);
    c.take(B, t0);
    c.set_display(A, false, hz60(), at(t0, SECOND));
    c.flipped(B);
    assert_eq!(c.take(B, at(t0, 2 * SECOND)).time(), 2.0);
    c.set_display(A, true, hz60(), at(t0, 3 * SECOND));
    assert_eq!(c.take(A, at(t0, 3 * SECOND)), Tick::first(3 * SECOND));
    c.remove(B, at(t0, 4 * SECOND));
    c.set_display(A, false, hz60(), at(t0, 4 * SECOND));
    c.set_display(A, true, hz60(), at(t0, 9 * SECOND));
    assert_eq!(c.take(A, at(t0, 9 * SECOND)), Tick::first(0));
}

// A change of look restarts every display and the head's clock at 0. A
// reload that changes the rate between two that run keeps both the time
// and the counts.
#[test]
fn a_change_of_look_restarts_the_clock_and_a_rate_change_does_not() {
    let t0 = Instant::now();
    let mut c = running(LookClock::Refresh, t0);
    let frames = drive(&mut c, t0, 60);
    c.flipped(A);
    c.set_rate(per_second(30), at(t0, 2 * SECOND));
    let tick = c.take(A, at(t0, 2 * SECOND));
    assert_eq!(tick, frames.last().unwrap().1.next(2 * SECOND));
    c.flipped(A);
    c.new_look(at(t0, 3 * SECOND));
    assert_eq!(c.asks(at(t0, 3 * SECOND)), [A]);
    assert_eq!(c.take(A, at(t0, 3 * SECOND)), Tick::first(0));
}
