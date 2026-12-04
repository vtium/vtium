//! Smooth scrolling's pacing: how far the picture on one display lags
//! the terminal's newest frame while the text slides, and how each frame
//! of a slide closes that lag.
//!
//! The lag is the distance, in pixels, between where the picture shows
//! the text and where the terminal's newest frame puts it. It counts down
//! the screen: positive while new output slides the text up, so the
//! picture shows the text lower than the terminal puts it, and negative
//! while the view slides back through the scrollback. A slide is the time
//! during which the lag is not zero. Output that scrolls the whole screen
//! up adds a row's height to the lag for each row that leaves the screen,
//! and a move of the view adds the distance it moved, in its own
//! direction. A move against the lag in progress drops it, and the new
//! move's lag starts alone, so a scroll back during an output slide
//! leaves only the view's lag.
//!
//! At each frame of a slide the display moves the picture toward the
//! text by a step, under three rules:
//!
//! 1. The speed. The step is the lag times the time since the display's
//!    previous frame, over the catch-up time, so a lag closes in about
//!    that time. It is at least the minimum speed's distance in that
//!    time, so the last pixels do not crawl, and at most the lag, so the
//!    picture never moves past the text. At a slide's first frame the
//!    display may not have drawn for a long while, so the time is then
//!    the display's refresh interval.
//! 2. Whole rows when the output outruns the frames. When the lag that
//!    output and the person's scrolling added during the last catch-up
//!    time grows the lag by a row's height or more a frame, the picture
//!    moves by all the whole rows of the lag. The fraction of a row left
//!    over slides under rule 1 once the output slows.
//! 3. The bounded delay. When the picture shows a state of the terminal
//!    older than the maximum delay, or the lag passes the overscan's rows,
//!    the picture moves by all the whole rows of the lag at once. Rule 3
//!    moves whole rows only, so it does not apply to a lag of less than a
//!    row: that fraction slides to its end under rule 1.
//!
//! More rows than the screen holds arriving between two frames skip the
//! slide: the display shows the newest frame with the lag at zero. So do
//! the changes that are not a move of the whole screen, as a clear, a
//! resize or a switch of screens, which [`Slide::jump`] takes.
//!
//! While a program holds updates (mode 2026), the loop takes no frame of a
//! display that has its picture, so a slide in progress pauses until the
//! hold ends, and the rows the hold kept arrive at the first frame after
//! it as one move, which slides as any other or skips the slide past a
//! screen. [`Slide::hold`] keeps output from starting a slide during a
//! hold, for a caller that takes frames during one; the loop takes none,
//! so the rows it would keep back are already counted at the hold's end.
//!
//! A display that slides asks for its next frame once its last frame's
//! flip completes, and never has two frames on their way. A display whose
//! flip does not come asks again one refresh interval after its frame was
//! taken.
//!
//! The pacing takes every time as an argument and reads no clock, so its
//! tests drive it with given times and count frames. The time decides
//! only what a display shows, never the terminal's state.
//!
//! The lag is kept in 1/1024ths of a pixel, so that the steps of a slide
//! add up exactly and no rounding stretches a slide by a frame. The
//! minimum speed's step rounds up for the same reason.
//!
//! References:
//! - ADR-1310 D1: the two kinds of scroll that slide, and the changes that jump.
//! - ADR-1310 D2, "The offset is the renderer's": the lag is the binary's state for each display, read in the turn that takes the snapshot.
//! - ADR-1310 D3: the three rules, the burst of more than a screen, the pacing by flips, the person's scroll and the hold.
//! - ADR-1310 D7: the catch-up time, the minimum speed and the maximum delay, and the overscan's K rows.
//! - ADR-1310 D11: the sign of the lag, which the pointer's mapping reads.
//! - ADR-1305 D4: a display paced by its flips asks again when its flip is overdue.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Subpixels in a pixel: the lag's unit.
const SUB: i64 = 1024;

/// The most entries each of the slide's two records of added lag keeps;
/// a further entry merges the two oldest, keeping the older time.
const RECORD: usize = 32;

/// The refresh interval a slide's first frame takes on a display whose
/// mode gives no rate: 60 Hz.
const UNKNOWN_REFRESH: Duration = Duration::from_nanos(16_666_667);

/// The pacing's three figures, as vtium.conf's keys give them.
///
/// References:
/// - ADR-1310 D7: `smooth-scroll-catch-up`, `smooth-scroll-min-speed` and `smooth-scroll-max-delay`, and their defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pacing {
    /// The catch-up time c: a lag closes in about this time.
    pub catch_up: Duration,
    /// The minimum speed v, in rows a second.
    pub min_speed: u32,
    /// The longest the picture may show an older state of the terminal.
    pub max_delay: Duration,
}

impl Default for Pacing {
    fn default() -> Pacing {
        Pacing {
            catch_up: Duration::from_millis(80),
            min_speed: 20,
            max_delay: Duration::from_millis(200),
        }
    }
}

/// What moved the rows that a frame of the terminal counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The program's output scrolled the whole screen.
    Output,
    /// The person moved the view through the scrollback.
    View,
}

/// Which rule moved the picture at a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Rule 1: a step of the lag over the catch-up time, at least the
    /// minimum speed's.
    Speed,
    /// Rule 2: all the whole rows of the lag, since the output outran
    /// the frames.
    Rows,
    /// Rule 3: all the whole rows of the lag, since the picture fell
    /// behind by more than the maximum delay or the overscan's rows.
    Delay,
}

/// What one frame of a display shows of a slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    /// The rule that moved the picture at this frame; `None` with no
    /// slide.
    pub rule: Option<Rule>,
    /// The lag the frame shows, in whole pixels.
    pub lag: i64,
}

/// The pacing of one display's slide.
#[derive(Clone, Debug)]
pub struct Slide {
    pacing: Pacing,
    /// A row's height, in subpixels.
    row: i64,
    /// The rows the screen holds: more arriving at once skip the slide.
    screen: usize,
    /// The overscan's rows on each side, K.
    overscan: i64,
    /// The display's refresh interval.
    refresh: Duration,
    /// The lag, in subpixels, positive down the screen.
    lag: i64,
    /// The lag added to the slide during about the last catch-up time,
    /// whichever way it closed since, with the time it was added: how fast
    /// the lag grows, for rule 2.
    added: VecDeque<(Instant, i64)>,
    /// The lag the picture has not shown yet, oldest first, with the time
    /// each part was added: how old the state the picture shows is, for
    /// rule 3.
    unshown: VecDeque<(Instant, i64)>,
    /// The time of the display's previous frame.
    last: Option<Instant>,
    /// The slide in progress has taken a frame since it started.
    started: bool,
    /// A program holds updates.
    held: bool,
    /// The rows of output that arrived during the hold, which slide once
    /// it ends.
    deferred: isize,
    /// The display's last frame of a slide is on its way, and when it was
    /// taken.
    on_its_way: Option<Instant>,
}

impl Slide {
    /// A display's slide under `pacing`, for rows `row` pixels high, a
    /// screen `screen` rows high, `overscan` rows kept on each side, and
    /// the display's refresh interval `refresh`, where its mode gives one.
    pub fn new(
        pacing: Pacing,
        row: u32,
        screen: usize,
        overscan: usize,
        refresh: Option<Duration>,
    ) -> Slide {
        Slide {
            pacing,
            row: i64::from(row.max(1)).saturating_mul(SUB),
            screen,
            overscan: i64::try_from(overscan).unwrap_or(i64::MAX),
            refresh: refresh.unwrap_or(UNKNOWN_REFRESH),
            lag: 0,
            added: VecDeque::new(),
            unshown: VecDeque::new(),
            last: None,
            started: false,
            held: false,
            deferred: 0,
            on_its_way: None,
        }
    }

    /// The pacing, as a reload changes it; the slide in progress goes on
    /// under the new figures.
    pub fn set_pacing(&mut self, pacing: Pacing) {
        self.pacing = pacing;
    }

    /// The display's rows are now `row` pixels high, its screen `screen`
    /// rows high, and its refresh interval `refresh`. A change of any of
    /// them, as at a resize or a change of font, ends the slide in
    /// progress.
    pub fn fit(&mut self, row: u32, screen: usize, refresh: Option<Duration>) {
        let row = i64::from(row.max(1)).saturating_mul(SUB);
        let refresh = refresh.unwrap_or(UNKNOWN_REFRESH);
        if (row, screen, refresh) != (self.row, self.screen, self.refresh) {
            (self.row, self.screen, self.refresh) = (row, screen, refresh);
            self.jump();
        }
    }

    /// The lag, in whole pixels, rounded to the nearest: 0 with no slide.
    pub fn lag(&self) -> i64 {
        let near = |lag: i64| lag.saturating_add(SUB >> 1).checked_div(SUB).unwrap_or(0);
        match self.lag >= 0 {
            true => near(self.lag),
            false => 0i64.saturating_sub(near(self.lag.saturating_neg())),
        }
    }

    /// Whether a slide is in progress, for the tests: a lag of less than
    /// half a pixel slides too, though [`Slide::lag`] gives 0.
    #[cfg(test)]
    pub(crate) fn sliding(&self) -> bool {
        self.lag != 0
    }

    /// `rows` rows of the terminal moved, up counting positive and down
    /// negative, moved by `source`, at `now`. A move against the lag in
    /// progress drops it, and more rows than the screen holds skip the
    /// slide. Output during a hold waits for the hold's end.
    pub fn moved(&mut self, rows: isize, source: Source, now: Instant) {
        if rows == 0 {
            return;
        }
        if source == Source::Output && self.held {
            self.deferred = self.deferred.saturating_add(rows);
            return;
        }
        if rows.unsigned_abs() > self.screen {
            self.jump();
            return;
        }
        let px = i64::try_from(rows)
            .unwrap_or(i64::MAX)
            .saturating_mul(self.row);
        if self.lag != 0 && (self.lag > 0) != (px > 0) {
            self.drop_lag();
            self.added.clear();
        }
        if self.lag == 0 {
            self.started = false;
        }
        self.lag = self.lag.saturating_add(px);
        record(&mut self.unshown, now, px.saturating_abs());
        record(&mut self.added, now, px.saturating_abs());
    }

    /// A change that is not a move of the whole screen, as a clear, a
    /// resize or a switch of screens: the display shows the newest frame
    /// at once, with the lag at zero, and the output a hold kept back is
    /// shown with it.
    pub fn jump(&mut self) {
        self.drop_lag();
        self.added.clear();
        self.deferred = 0;
    }

    /// A program starts or stops holding updates, at `now`. At the hold's
    /// end, the output that arrived during it starts its slide.
    pub fn hold(&mut self, held: bool, now: Instant) {
        if self.held == held {
            return;
        }
        self.held = held;
        if !held {
            let rows = std::mem::take(&mut self.deferred);
            self.moved(rows, Source::Output, now);
        }
    }

    /// The display takes a frame at `now`, the turn's time: the picture
    /// moves by the step the rules give, and the frame shows the lag
    /// left. The frame is then on its way, until its flip completes.
    pub fn frame(&mut self, now: Instant) -> Step {
        let last = self.last.replace(now);
        if self.lag == 0 {
            return Step { rule: None, lag: 0 };
        }
        self.on_its_way = Some(now);
        let t = match (self.started, last) {
            (true, Some(last)) => now.saturating_duration_since(last),
            _ => self.refresh,
        };
        self.started = true;
        let horizon = now.checked_sub(self.pacing.catch_up);
        self.added.retain(|&(at, _)| horizon.is_none_or(|h| at > h));
        let rule = if self.outruns(t) {
            self.whole_rows();
            Rule::Rows
        } else if self.too_far(now) && self.lag.saturating_abs() >= self.row {
            self.whole_rows();
            Rule::Delay
        } else {
            self.speed(t);
            Rule::Speed
        };
        if self.lag == 0 {
            self.drop_lag();
        }
        Step {
            rule: Some(rule),
            lag: self.lag(),
        }
    }

    /// The flip of the display's last frame completed.
    pub fn flipped(&mut self) {
        self.on_its_way = None;
    }

    /// Whether the display asks for a frame of its slide at `now`: while
    /// the lag is not zero, once its last frame's flip completed, or once
    /// that flip is a refresh interval overdue.
    pub fn asks(&self, now: Instant) -> bool {
        self.lag != 0 && self.overdue_at().is_none_or(|at| at <= now)
    }

    /// The time after `now` at which the display asks for a frame of its
    /// slide with no flip having completed: one refresh interval after its
    /// last frame was taken. `None` with no slide, or when it asks at
    /// `now` already.
    pub fn due(&self, now: Instant) -> Option<Instant> {
        match self.lag != 0 {
            true => self.overdue_at().filter(|&at| at > now),
            false => None,
        }
    }

    /// When the display's frame on its way becomes overdue.
    fn overdue_at(&self) -> Option<Instant> {
        self.on_its_way
            .map(|taken| taken.checked_add(self.refresh).unwrap_or(taken))
    }

    /// Rule 2's test: the lag added during the last catch-up time grows
    /// the lag by a row's height or more over a frame of `t`.
    fn outruns(&self, t: Duration) -> bool {
        let added: i64 = self
            .added
            .iter()
            .fold(0, |sum, &(_, px)| sum.saturating_add(px));
        let pace = scale(added, t, self.pacing.catch_up);
        pace >= self.row
    }

    /// Rule 3's test: the picture shows a state older than the maximum
    /// delay at `now`, or the lag passes the overscan's rows.
    fn too_far(&self, now: Instant) -> bool {
        let past = self.lag.saturating_abs() > self.overscan.saturating_mul(self.row);
        let old = self
            .unshown
            .front()
            .is_some_and(|&(at, _)| now.saturating_duration_since(at) > self.pacing.max_delay);
        past || old
    }

    /// Rules 2 and 3: the picture moves by all the whole rows of the lag.
    fn whole_rows(&mut self) {
        let lag = self.lag.saturating_abs();
        let whole = lag.saturating_sub(lag.checked_rem(self.row).unwrap_or(0));
        self.close(whole);
    }

    /// Rule 1: a step of the lag over the catch-up time in `t`, at least
    /// the minimum speed's distance in `t`, at most the lag.
    fn speed(&mut self, t: Duration) {
        let lag = self.lag.saturating_abs();
        let step = scale(lag, t, self.pacing.catch_up);
        let rows = i64::from(self.pacing.min_speed).saturating_mul(self.row);
        let least = scale_up(rows, t, Duration::from_secs(1));
        self.close(step.max(least).min(lag));
    }

    /// Moves the picture `by` subpixels toward the text, and counts them
    /// shown, oldest first.
    fn close(&mut self, by: i64) {
        let by = by.min(self.lag.saturating_abs());
        self.lag = match self.lag > 0 {
            true => self.lag.saturating_sub(by),
            false => self.lag.saturating_add(by),
        };
        let mut left = by;
        while left > 0 {
            let Some(front) = self.unshown.front_mut() else {
                break;
            };
            match front.1 <= left {
                true => {
                    left = left.saturating_sub(front.1);
                    self.unshown.pop_front();
                }
                false => {
                    front.1 = front.1.saturating_sub(left);
                    left = 0;
                }
            }
        }
    }

    /// Ends the slide in progress: the lag at zero, and the next slide
    /// starts with a refresh interval's step.
    fn drop_lag(&mut self) {
        self.lag = 0;
        self.unshown.clear();
        self.started = false;
        self.on_its_way = None;
    }
}

/// Adds `px` at `at` to `record`, merging the two oldest entries once it
/// holds [`RECORD`], so the record stays bounded whatever arrives.
fn record(record: &mut VecDeque<(Instant, i64)>, at: Instant, px: i64) {
    if record.len() >= RECORD
        && let Some((_, oldest)) = record.pop_front()
        && let Some(next) = record.front_mut()
    {
        next.1 = next.1.saturating_add(oldest);
    }
    record.push_back((at, px));
}

/// `amount` times `t` over `per`, rounded down; 0 when `per` is zero.
fn scale(amount: i64, t: Duration, per: Duration) -> i64 {
    let (t, per) = (t.as_nanos(), per.as_nanos());
    let amount = i128::from(amount);
    let scaled = amount
        .saturating_mul(i128::try_from(t).unwrap_or(i128::MAX))
        .checked_div(i128::try_from(per).unwrap_or(i128::MAX))
        .unwrap_or(0);
    i64::try_from(scaled).unwrap_or(i64::MAX)
}

/// `amount` times `t` over `per`, rounded up, so that steps of it add up
/// to at least the whole; 0 when `per` is zero.
fn scale_up(amount: i64, t: Duration, per: Duration) -> i64 {
    let (t, per) = (t.as_nanos(), per.as_nanos());
    let per = i128::try_from(per).unwrap_or(i128::MAX);
    if per == 0 {
        return 0;
    }
    let product = i128::from(amount).saturating_mul(i128::try_from(t).unwrap_or(i128::MAX));
    let scaled = product
        .saturating_add(per.saturating_sub(1))
        .checked_div(per)
        .unwrap_or(0);
    i64::try_from(scaled).unwrap_or(i64::MAX)
}

/// The terminal row under the pointer while the picture lags by `lag`
/// pixels: the row t = ⌊(y − lag) / h⌋, for the pointer's pixel line `y`
/// along the axis the rows run down, counted from the grid's first row
/// at rest, and rows `h` pixels high. A row below 0 or past the grid's
/// last row names a line outside the rows the terminal shows. With no
/// slide the lag is 0, and the row is the one under the pointer today.
///
/// References:
/// - ADR-1310 D11: the pointer maps through the picture the display shows.
pub fn row_under(y: u32, lag: i64, h: u32) -> i64 {
    let h = i64::from(h.max(1));
    i64::from(y).saturating_sub(lag).div_euclid(h)
}

#[cfg(test)]
mod tests;
