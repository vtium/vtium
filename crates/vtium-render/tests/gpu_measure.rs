//! The frame-rate floor's run on the stand-in GL, with GPU times the tests
//! give (ADR-1304 D16, ADR-1305 D4). Each draw costs what a test says, and
//! only a finish moves the test's clock on by the work queued before it, so
//! the run's rate follows the times given and a frame timed without a
//! finish after it is timed short.
//!
//! References:
//! - ADR-1304 D16: the floor met and missed by the median frame, `any`, `refresh` against the display's own rate, the higher of the two floors, the run off-screen, and the log line.
//! - ADR-1305 D4 and Verification, "The floor with a history": the run's ticks, and a feedback look's run in sequence from an empty history, freed when the display misses its floor.
#![cfg(all(feature = "gpu", feature = "filters"))]

use std::num::NonZeroU16;
use std::sync::Arc;
use std::time::Duration;

use vtium_render::gpu::measure::{self, Floor, Judged, Ticks};
use vtium_render::gpu::{
    Call, Chain, Config, DrawTarget, ErrorKind, Gl, GpuClock, Op, Piece, Pipeline, Seen, Size,
    Spatial, StandIn, Tick, Work,
};

const DISPLAY: Size = Size::new(64, 32);
const BORDER: u32 = 0x0010_2030;

/// A 60 Hz display's refresh interval.
const HZ_60: Duration = Duration::from_nanos(16_666_667);

const MS: Duration = Duration::from_millis(1);

fn fps(n: u16) -> Floor {
    Floor::PerSecond(NonZeroU16::new(n).unwrap())
}

fn idle() -> Work<'static> {
    Work::new(BORDER, &[], &[])
}

/// A filter that reads the pixel to its right: one pass, present's.
fn reader() -> Spatial {
    let piece = Piece::new(
        "sharpen",
        Arc::from("vec4 apply(vec2 at) { return SPATIAL_IN(at + vec2(1.0, 0.0)); }\n"),
        1,
        1,
        Vec::new(),
    )
    .unwrap();
    Spatial::Chain(Chain::new(vec![piece]).unwrap())
}

/// A filter that reads the time.
fn roll() -> Spatial {
    let piece = Piece::new(
        "roll",
        Arc::from("vec4 apply(vec2 at) { return SPATIAL_IN(at) * fract(vtTime); }\n"),
        0,
        1,
        Vec::new(),
    )
    .unwrap()
    .with_time(true);
    Spatial::Chain(Chain::new(vec![piece]).unwrap())
}

/// An afterglow: a pass that writes the history, and present's with no
/// piece, which reads it.
fn afterglow() -> Spatial {
    let piece = Piece::new(
        "afterglow",
        Arc::from("vec4 apply(vec2 at) { return max(SPATIAL_IN(at), SPATIAL_PREV()); }\n"),
        0,
        1,
        Vec::new(),
    )
    .unwrap()
    .with_feedback(true);
    Spatial::Chain(Chain::new(vec![piece]).unwrap())
}

/// A display under `spatial` that has drawn one frame into its buffer, so
/// its upright frame holds what the head shows, with its GPU time costing
/// `cost` for each draw from now on.
fn display(
    spatial: Spatial,
    cost: impl FnMut(&Seen) -> Duration + Send + 'static,
) -> (StandIn, Pipeline, DrawTarget, GpuClock) {
    let mut gl = StandIn::new();
    let config = Config {
        spatial,
        ..Config::default()
    };
    let mut p = Pipeline::new(&mut gl, DISPLAY, config).unwrap();
    let buffer = gl.import_buffer(&DISPLAY).unwrap();
    p.frame(&mut gl, &idle(), &buffer, 0).unwrap();
    let clock = gl.time_gpu(cost);
    gl.clear_calls();
    (gl, p, buffer, clock)
}

/// Every draw costs `each`.
fn flat(each: Duration) -> impl FnMut(&Seen) -> Duration + Send + 'static {
    move |_| each
}

/// The run of `p` against `floor` at a refresh of `refresh`.
fn run(
    gl: &mut StandIn,
    clock: &mut GpuClock,
    p: &mut Pipeline,
    floor: Floor,
    refresh: Duration,
    ticks: Ticks,
) -> Judged {
    measure::run(gl, clock, p, floor, refresh, ticks).unwrap()
}

// A floor met and a floor missed, by the median frame's time. A chain of
// one pass draws once a frame, so a draw of 10 ms makes 100 frames a
// second, which meets 60 and misses 120, and a draw of 1/41 s makes 41,
// which misses a 60 Hz refresh with the log line of ADR-1304 D16. The rate
// is one second over the median frame, so one slow frame of 8 does not
// miss the floor, and five do.
#[test]
fn a_display_meets_or_misses_its_floor_by_the_median_frame() {
    let (mut gl, mut p, _, mut clock) = display(reader(), flat(10 * MS));
    let met = run(&mut gl, &mut clock, &mut p, fps(60), HZ_60, Ticks::Refresh);
    assert!(met.met(), "{met:?}");
    let m = met.measured().unwrap();
    assert_eq!(m.frames(), [10 * MS; 8]);
    assert_eq!(
        (m.median(), m.millihertz(), m.size()),
        (10 * MS, 100_000, DISPLAY)
    );
    assert_eq!(met.missed(), None);

    let missed = run(&mut gl, &mut clock, &mut p, fps(120), HZ_60, Ticks::Refresh);
    assert!(!missed.met());
    assert_eq!(
        missed.missed().as_deref(),
        Some("measured 100 fps at 64x32, needs 120")
    );

    let (mut gl, mut p, _, mut clock) =
        display(reader(), flat(Duration::from_nanos(1_000_000_000 / 41)));
    let film = run(
        &mut gl,
        &mut clock,
        &mut p,
        Floor::Refresh,
        HZ_60,
        Ticks::Refresh,
    );
    assert_eq!(
        film.missed().as_deref(),
        Some("measured 41 fps at 64x32, needs 60 (refresh)")
    );

    // the second frame of each run takes a second
    let mut n = 0u32;
    let (mut gl, mut p, _, mut clock) = display(reader(), move |_| {
        n += 1;
        if n % 8 == 2 {
            Duration::from_secs(1)
        } else {
            10 * MS
        }
    });
    let one_slow = run(&mut gl, &mut clock, &mut p, fps(60), HZ_60, Ticks::Refresh);
    assert!(one_slow.met(), "{one_slow:?}");
    assert_eq!(
        one_slow.measured().unwrap().frames()[1],
        Duration::from_secs(1)
    );

    // frames 3 to 7 of each run take 20 ms: the median is 20 ms
    let mut n = 0u32;
    let (mut gl, mut p, _, mut clock) = display(reader(), move |_| {
        n += 1;
        if (3..8).contains(&(n % 8)) {
            20 * MS
        } else {
            10 * MS
        }
    });
    let five_slow = run(&mut gl, &mut clock, &mut p, fps(60), HZ_60, Ticks::Refresh);
    assert_eq!(five_slow.measured().unwrap().median(), 20 * MS);
    assert_eq!(
        five_slow.missed().as_deref(),
        Some("measured 50 fps at 64x32, needs 60")
    );
}

// `refresh` is judged against the display's own rate: a frame of 20 ms
// misses a 60 Hz display and meets a 30 Hz one, and a frame of 16.68 ms
// meets a 59.94 Hz display and misses a 60 Hz one, whose line rounds the
// refresh rate to 60 and the measured rate down to 59.
#[test]
fn refresh_is_judged_against_the_displays_own_rate() {
    let (mut gl, mut p, _, mut clock) = display(reader(), flat(20 * MS));
    let at_60 = run(
        &mut gl,
        &mut clock,
        &mut p,
        Floor::Refresh,
        HZ_60,
        Ticks::Refresh,
    );
    assert_eq!(
        at_60.missed().as_deref(),
        Some("measured 50 fps at 64x32, needs 60 (refresh)")
    );
    let hz_30 = Duration::from_nanos(33_333_333);
    let at_30 = run(
        &mut gl,
        &mut clock,
        &mut p,
        Floor::Refresh,
        hz_30,
        Ticks::Refresh,
    );
    assert!(at_30.met(), "{at_30:?}");

    let (mut gl, mut p, _, mut clock) = display(reader(), flat(Duration::from_nanos(16_680_000)));
    let hz_59_94 = Duration::from_nanos(16_683_350);
    let ntsc = run(
        &mut gl,
        &mut clock,
        &mut p,
        Floor::Refresh,
        hz_59_94,
        Ticks::Refresh,
    );
    assert!(ntsc.met(), "{ntsc:?}");
    let at_60 = run(
        &mut gl,
        &mut clock,
        &mut p,
        Floor::Refresh,
        HZ_60,
        Ticks::Refresh,
    );
    assert_eq!(
        at_60.missed().as_deref(),
        Some("measured 59 fps at 64x32, needs 60 (refresh)")
    );
}

// `any` asks for no rate: the run draws nothing, makes no call and reads
// no time, however slow the GPU, and the display keeps its vtlook. Only
// the machine's `any` with the vtlook's leaves no floor.
#[test]
fn any_is_always_met_and_measures_nothing() {
    let (mut gl, mut p, _, mut clock) = display(reader(), flat(Duration::from_secs(10)));
    let floor = Floor::Any.higher(Floor::Any, HZ_60);
    assert_eq!(floor, Floor::Any);
    let judged = run(&mut gl, &mut clock, &mut p, floor, HZ_60, Ticks::Refresh);
    assert_eq!(judged, Judged::Unmeasured);
    assert!(judged.met() && judged.measured().is_none() && judged.missed().is_none());
    assert_eq!(gl.calls(), []);
    assert_eq!(clock.now(), Duration::ZERO);
    assert_eq!(Floor::Any.budget(HZ_60), None);
}

// The floor a display meets is the higher of the machine's and the
// vtlook's: a vtlook's 30 does not lower a machine's 60, its 90 raises it,
// and its `any` adds nothing, while under the machine's `any` the
// vtlook's own floor counts. `refresh` compares by the display's rate.
#[test]
fn the_higher_of_the_machines_floor_and_the_vtlooks_counts() {
    let hz_75 = Duration::from_nanos(13_333_333);
    assert_eq!(fps(60).higher(fps(30), HZ_60), fps(60));
    assert_eq!(fps(60).higher(fps(90), HZ_60), fps(90));
    assert_eq!(fps(60).higher(Floor::Any, HZ_60), fps(60));
    assert_eq!(Floor::Any.higher(fps(30), HZ_60), fps(30));
    assert_eq!(Floor::Refresh.higher(fps(30), HZ_60), Floor::Refresh);
    assert_eq!(Floor::Refresh.higher(fps(90), HZ_60), fps(90));
    assert_eq!(fps(60).higher(Floor::Refresh, hz_75), Floor::Refresh);
    assert_eq!(fps(75).higher(Floor::Refresh, HZ_60), fps(75));

    // a display that draws 41 frames a second
    let (mut gl, mut p, _, mut clock) =
        display(reader(), flat(Duration::from_nanos(1_000_000_000 / 41)));
    let low = Floor::Any.higher(fps(30), HZ_60);
    assert!(run(&mut gl, &mut clock, &mut p, low, HZ_60, Ticks::Refresh).met());
    let kept = fps(60).higher(fps(30), HZ_60);
    assert!(!run(&mut gl, &mut clock, &mut p, kept, HZ_60, Ticks::Refresh).met());
}

/// The calls since they were last forgotten, cut into the run's frames at
/// each finish: the calls between a frame's two finishes.
fn frames_between_finishes(gl: &StandIn) -> Vec<Vec<Call>> {
    let mut frames = Vec::new();
    let mut open: Option<Vec<Call>> = None;
    for c in gl.calls() {
        match (c, open.take()) {
            (Call::Finish, None) => open = Some(Vec::new()),
            (Call::Finish, Some(f)) => frames.push(f),
            (c, Some(mut f)) => {
                f.push(c.clone());
                open = Some(f);
            }
            (_, None) => {}
        }
    }
    frames
}

// Each of the run's 8 frames lies between a finish before it and a finish
// after it, and each holds one whole frame drawn and waited on: present
// over the whole display into a buffer of the display's size that the run
// made, and which it frees. The display's buffer is drawn into by no
// frame of the run, and the display's next frame composes and presents
// whole.
#[test]
fn each_frame_is_timed_between_two_finishes_off_screen() {
    let (mut gl, mut p, buffer, mut clock) = display(reader(), flat(10 * MS));
    let live = gl.live();
    run(&mut gl, &mut clock, &mut p, fps(60), HZ_60, Ticks::Refresh);
    assert_eq!(gl.calls().first(), Some(&Call::CreateBuffer(DISPLAY)));
    assert_eq!(gl.calls().last(), Some(&Call::FreeTarget));
    assert_eq!(gl.live(), live);

    let frames = frames_between_finishes(&gl);
    assert_eq!(frames.len(), 8, "{:?}", gl.calls());
    for f in &frames {
        let ends: Vec<&Call> = f
            .iter()
            .filter(|c| matches!(c, Call::Submit | Call::Wait))
            .collect();
        assert_eq!(ends, [&Call::Submit, &Call::Wait], "{f:?}");
        let presents: Vec<&Call> = f
            .iter()
            .filter(|c| matches!(c, Call::Draw { .. }))
            .collect();
        assert_eq!(presents.len(), 1, "{f:?}");
        let Call::Draw { quads, .. } = presents[0] else {
            unreachable!()
        };
        assert_eq!(quads.len(), 1);
        assert_eq!(quads[0].dst, [0, 0, 64, 32]);
    }
    let run_targets: Vec<u32> = gl.seen().iter().map(|s| s.target).collect();
    assert_eq!(clock.now(), 80 * MS);
    // the frame after the run composes whole and presents the whole
    // display's buffer, though a frame before the run already drew it
    gl.clear_calls();
    let damage = p.frame(&mut gl, &idle(), &buffer, 1).unwrap();
    assert_eq!(damage, [DISPLAY.rect()]);
    assert!(gl.calls().contains(&Call::Clear(DISPLAY.rect(), BORDER)));
    // every draw of the run went to the run's buffer, never the display's
    let shown = gl.seen().last().unwrap().target;
    assert!(
        run_targets
            .iter()
            .all(|&t| t == run_targets[0] && t != shown),
        "{run_targets:?} {shown}"
    );
}

/// The tick each of present's draws since the calls were last forgotten
/// gave: `vtClockTime`, the time and the delta, and the frame count.
fn ticks_seen(gl: &StandIn) -> Vec<([f32; 2], u32)> {
    gl.seen()
        .iter()
        .filter_map(|s| {
            let time = s.vec2.iter().find(|(n, _)| *n == "vtClockTime")?.1;
            let frame = s.uvec4.iter().find(|(n, _)| *n == "vtClockFrame")?.1;
            Some((time, frame[0]))
        })
        .collect()
}

// The run gives a shader that reads the time the ticks of drawing at the
// display's refresh from time 0: frame 0 at time 0 with a delta of 0, then
// one refresh apart. Under `look-clock=off` every frame reads time 0 and
// frame 0. The display's own tick comes back after the run.
#[test]
fn the_run_gives_the_ticks_of_the_displays_refresh_from_time_0() {
    let hz_50 = Duration::from_millis(20);
    let (mut gl, mut p, buffer, mut clock) = display(roll(), flat(MS));
    p.set_tick(&mut gl, Some(Tick::first(7_000_000_000)))
        .unwrap();
    run(&mut gl, &mut clock, &mut p, fps(60), hz_50, Ticks::Refresh);
    let ticks = ticks_seen(&gl);
    let want: Vec<([f32; 2], u32)> = (0..8u32)
        .map(|n| {
            let delta = if n == 0 { 0.0 } else { 0.02 };
            ([n as f32 * 0.02, delta], n)
        })
        .collect();
    assert_eq!(ticks.len(), 8);
    for (got, want) in ticks.iter().zip(&want) {
        assert!(
            (got.0[0] - want.0[0]).abs() < 1e-6 && (got.0[1] - want.0[1]).abs() < 1e-6,
            "{ticks:?}"
        );
        assert_eq!(got.1, want.1, "{ticks:?}");
    }
    gl.clear_calls();
    p.frame(&mut gl, &idle(), &buffer, 1).unwrap();
    assert_eq!(ticks_seen(&gl), [([7.0, 0.0], 0)]);

    gl.clear_calls();
    run(&mut gl, &mut clock, &mut p, fps(60), hz_50, Ticks::Still);
    assert_eq!(ticks_seen(&gl), [([0.0, 0.0], 0); 8]);
}

/// One draw of the pass that ends at the afterglow: the history texture
/// it read, the target it wrote, and whether it was told the history is
/// empty.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fed {
    read: u32,
    write: u32,
    empty: bool,
}

/// The afterglow pass's draws since the calls were last forgotten.
fn fed(gl: &StandIn) -> Vec<Fed> {
    gl.seen()
        .iter()
        .filter_map(|s| {
            let empty = s.bools.iter().find(|(n, _)| *n == "vtHistoryEmpty")?.1;
            let read = s.textures.iter().find(|(n, _)| *n == "vtHistory")?.1;
            Some(Fed {
                read,
                write: s.target,
                empty,
            })
        })
        .collect()
}

/// The afterglow pass's draw costs 10 ms, present's 1 ms.
fn history_costs(s: &Seen) -> Duration {
    if s.bools.iter().any(|(n, _)| *n == "vtHistoryEmpty") {
        10 * MS
    } else {
        MS
    }
}

// The floor with a history: a display that draws the afterglow on the
// clock, with a history of its own, is measured from a new, empty history,
// and the run's 8 frames read it in sequence, each the texture the frame
// before wrote. The history's draw counts in each frame's time, 11 ms. A
// display that meets its floor keeps the run's history, and its next clock
// frame reads what the run's last frame wrote; one that misses frees the
// history the run made, and its next clock frame starts from an empty one.
#[test]
fn a_feedback_look_runs_in_sequence_from_an_empty_history() {
    let (mut gl, mut p, buffer, mut clock) = display(afterglow(), history_costs);
    for n in 0..3u32 {
        p.set_tick(&mut gl, Some(Tick::new(u64::from(n) * 16_666_667, n, 0)))
            .unwrap();
        p.frame(&mut gl, &idle(), &buffer, 1).unwrap();
    }
    let upright = gl.live_frames()[0];
    let old: Vec<u32> = gl.live_frames()[1..].to_vec();
    assert_eq!(old.len(), 2);
    gl.clear_calls();
    let met = run(&mut gl, &mut clock, &mut p, fps(60), HZ_60, Ticks::Refresh);
    let m = met.measured().unwrap();
    assert!(met.met(), "{met:?}");
    assert_eq!((m.median(), m.millihertz()), (11 * MS, 90_909));

    let feds = fed(&gl);
    assert_eq!(feds.len(), 8, "{:?}", gl.calls());
    assert!(feds[0].empty, "{feds:?}");
    assert!(!old.contains(&feds[0].read) && !old.contains(&feds[0].write));
    for w in feds.windows(2) {
        assert!(!w[1].empty, "{feds:?}");
        assert_eq!((w[1].read, w[1].write), (w[0].write, w[0].read), "{feds:?}");
    }
    // met: the run's history stays, and the next clock frame reads it
    let last = feds[7].write;
    let mut kept = gl.live_frames();
    kept.sort_unstable();
    let mut want = vec![upright, feds[0].read, feds[0].write];
    want.sort_unstable();
    assert_eq!(kept, want);
    p.set_tick(&mut gl, Some(Tick::new(50_000_000, 3, 0)))
        .unwrap();
    gl.clear_calls();
    p.frame(&mut gl, &idle(), &buffer, 1).unwrap();
    let next = fed(&gl);
    assert_eq!((next[0].read, next[0].empty), (last, false), "{next:?}");

    // missed: the history the run made is freed at once
    gl.clear_calls();
    let missed = run(&mut gl, &mut clock, &mut p, fps(120), HZ_60, Ticks::Refresh);
    assert!(!missed.met(), "{missed:?}");
    assert_eq!(fed(&gl).len(), 8);
    assert_eq!(gl.live_frames(), [upright]);
    gl.clear_calls();
    p.frame(&mut gl, &idle(), &buffer, 1).unwrap();
    assert!(fed(&gl)[0].empty);
}

// A display off the clock under the afterglow is measured on the clock's
// ticks, with a history the run makes in place of the afterglow pass's
// intermediate frame, which a miss frees at once; the display's next frame
// makes the intermediate frame again. Under `look-clock=off` the run makes
// no history, and each frame reads the afterglow's own input.
#[test]
fn a_feedback_look_off_the_clock_runs_with_a_history_only_on_the_ticks() {
    let (mut gl, mut p, buffer, mut clock) = display(afterglow(), history_costs);
    let frames = gl.live_frames();
    assert_eq!(
        frames.len(),
        2,
        "the upright frame and an intermediate frame"
    );
    let missed = run(&mut gl, &mut clock, &mut p, fps(120), HZ_60, Ticks::Refresh);
    assert!(!missed.met());
    let feds = fed(&gl);
    assert!(
        feds[0].empty && feds[1..].iter().all(|f| !f.empty),
        "{feds:?}"
    );
    assert!(feds.iter().all(|f| !frames.contains(&f.write)), "{feds:?}");
    assert_eq!(gl.live_frames(), frames[..1]);
    p.frame(&mut gl, &idle(), &buffer, 1).unwrap();
    let again = gl.live_frames();
    assert_eq!(again.len(), 2);

    gl.clear_calls();
    let still = run(&mut gl, &mut clock, &mut p, fps(60), HZ_60, Ticks::Still);
    assert!(still.met());
    let feds = fed(&gl);
    assert!(feds.len() == 8 && feds.iter().all(|f| f.empty), "{feds:?}");
    assert_eq!(gl.live_frames(), again);
}

// A GL error in the run ends it with the error, and frees the buffer it
// made and the history: after the display's next frame, which makes the
// afterglow pass's intermediate frame again, the stand-in holds what it
// held before the run.
#[test]
fn an_error_in_the_run_frees_what_it_made() {
    let (mut gl, mut p, buffer, mut clock) = display(afterglow(), history_costs);
    let live = gl.live();
    gl.fail_after(Op::Wait, 3, ErrorKind::Gl);
    let e = measure::run(&mut gl, &mut clock, &mut p, fps(60), HZ_60, Ticks::Refresh).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Gl);
    p.frame(&mut gl, &idle(), &buffer, 1).unwrap();
    assert_eq!(gl.live(), live);
}
