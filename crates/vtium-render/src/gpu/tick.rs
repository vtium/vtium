//! A frame's tick: the time and the frame count that a spatial shader
//! which reads the time gets in present's pass.
//!
//! The frame clock in the binary takes the event loop's time at the turn
//! that takes a frame and gives each frame a tick, counted from the start
//! of its head's clock. A tick holds that time in whole nanoseconds, the
//! frame count, and the nanoseconds since the tick of the frame before. A
//! shader reads three values made from it:
//!
//! - `vtTime`, the seconds since the clock started, wrapped back to 0
//!   every hour. The wrap is taken on the whole nanoseconds, before the
//!   value becomes a float, so the time stays exact at any length of run.
//!   A `highp float` below 4096 resolves a quarter of a millisecond, while
//!   a day's worth of seconds would resolve only 7.8 ms.
//! - `vtFrame`, the frames the display has presented since the clock
//!   started, the first being 0, wrapping after 4,294,967,295 as a GLSL
//!   `uint` does.
//! - `vtTimeDelta`, the seconds since the previous frame's tick, taken
//!   from the whole nanoseconds before the hour's wrap, so a frame across
//!   the wrap gets the true interval. It is 0 on the first frame.
//!
//! The still tick, time 0, frame 0 and delta 0, is what a shader reads
//! while no clock runs.
//!
//! References:
//! - ADR-1305 D1: the three values, their types, the hour's wrap taken on whole nanoseconds, the frame count's wrap, and the delta that is 0 on the first frame and never wraps.
//! - ADR-1305 D4: under `look-clock=off` every present gives time 0 and frame 0.

use crate::bounds::TIME_WRAP_SECONDS;

/// Nanoseconds in a second.
const NANOS_PER_SECOND: u64 = 1_000_000_000;

/// Nanoseconds after which the time wraps back to 0.
const WRAP_NANOS: u64 = TIME_WRAP_SECONDS.saturating_mul(NANOS_PER_SECOND);

/// The time and the frame count of one frame on a head's clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tick {
    /// Nanoseconds from the start of the head's clock to the turn of the
    /// event loop that took the frame.
    nanos: u64,
    /// Frames the display presented since the clock started, before this
    /// one.
    frame: u32,
    /// Nanoseconds since the previous frame's tick; 0 on the first.
    delta: u64,
}

impl Tick {
    /// Time 0, frame 0 and delta 0: what a shader reads while no clock
    /// runs.
    pub const STILL: Tick = Tick {
        nanos: 0,
        frame: 0,
        delta: 0,
    };

    /// A tick `nanos` nanoseconds after the clock started, at frame
    /// `frame`, `delta` nanoseconds after the tick before it. A test or a
    /// measured run gives its frames such ticks.
    pub fn new(nanos: u64, frame: u32, delta: u64) -> Tick {
        Tick {
            nanos,
            frame,
            delta,
        }
    }

    /// A display's first tick, `nanos` nanoseconds after its head's clock
    /// started: frame 0, with a delta of 0. A display that joins a head
    /// whose clock runs starts here, at the head's time.
    pub fn first(nanos: u64) -> Tick {
        Tick::new(nanos, 0, 0)
    }

    /// The tick of the frame after this one, `nanos` nanoseconds after the
    /// clock started: the next frame count, wrapping after `u32::MAX`, and
    /// the nanoseconds between the two ticks as its delta. A time before
    /// this tick's, which the loop's monotonic clock never gives, makes a
    /// delta of 0.
    #[must_use]
    pub fn next(self, nanos: u64) -> Tick {
        Tick::new(
            nanos,
            self.frame.wrapping_add(1),
            nanos.saturating_sub(self.nanos),
        )
    }

    /// `vtTime`: the seconds since the clock started, wrapped every hour on
    /// the whole nanoseconds before the value becomes a float.
    pub fn time(&self) -> f32 {
        seconds(self.nanos.checked_rem(WRAP_NANOS).unwrap_or(0))
    }

    /// `vtFrame`: the frames presented since the clock started.
    pub fn frame(&self) -> u32 {
        self.frame
    }

    /// `vtTimeDelta`: the seconds since the previous frame's tick, 0 on the
    /// first frame.
    pub fn delta(&self) -> f32 {
        seconds(self.delta)
    }
}

/// `nanos` nanoseconds in seconds, as the nearest `f32`. The division is
/// made in `f64`, which holds every count of nanoseconds below an hour
/// exactly, so the one rounding is the last.
fn seconds(nanos: u64) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "below an hour the nanoseconds fit an f64 exactly, and the f32 is the shader's"
    )]
    let s = (nanos as f64 / NANOS_PER_SECOND as f64) as f32;
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: u64 = 1_000_000;
    const SECOND: u64 = 1_000 * MS;
    const HOUR: u64 = 3_600 * SECOND;

    // The time is worked out from whole nanoseconds and wrapped before it
    // becomes a float: exact just before the hour, 0 at the hour, and
    // exact after a day, where a float of the whole time holds only
    // 2^-7 s.
    #[test]
    fn the_time_wraps_every_hour_on_whole_nanoseconds() {
        assert_eq!(Tick::first(3_599_999 * MS).time(), 3599.999);
        assert_eq!(Tick::first(HOUR).time(), 0.0);
        assert_eq!(Tick::first(24 * HOUR + 500 * MS).time(), 0.5);
        assert_eq!(Tick::first(24 * HOUR + MS).time(), 0.001);
        assert_eq!(
            Tick::first(u64::MAX).time(),
            Tick::first(u64::MAX % HOUR).time()
        );
        assert_eq!(Tick::STILL.time(), 0.0);
        assert_eq!(Tick::default(), Tick::STILL);
    }

    // The frame count starts at 0 and wraps after u32::MAX, as GLSL's uint
    // arithmetic does.
    #[test]
    fn the_frame_count_starts_at_0_and_wraps_as_a_uint() {
        let t = Tick::first(0);
        assert_eq!((t.frame(), t.next(1).frame()), (0, 1));
        assert_eq!(Tick::new(0, u32::MAX, 0).next(1).frame(), 0);
    }

    // The delta is 0 on the first frame and the interval between two
    // ticks after it, taken from the nanoseconds before the hour's wrap,
    // so a frame 10 ms past the wrap after one 6.67 ms before it gets
    // about 16.7 ms and not a negative number.
    #[test]
    fn the_delta_is_0_first_and_the_true_interval_across_the_wrap() {
        let first = Tick::first(5 * SECOND);
        assert_eq!(first.delta(), 0.0);
        let second = first.next(5 * SECOND + 16_666_667);
        assert_eq!(second.delta(), 0.016_666_667);
        let before = Tick::first(HOUR - 6_666_667);
        let after = before.next(HOUR + 10 * MS);
        assert!(after.time() < before.time());
        assert!(
            (after.delta() - 0.016_666_667).abs() < 1e-6,
            "{}",
            after.delta()
        );
        // a time before the last, which the loop never gives, is no
        // negative interval
        assert_eq!(second.next(SECOND).delta(), 0.0);
    }
}
