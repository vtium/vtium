//! The frame-rate floor in the loop, on llvmpipe: each display of a head
//! on the GPU path is measured against its floor when its vtlook loads and
//! when its mode changes, and a display that misses draws the built-in
//! vtlook while the head's other displays keep the vtlook. The test's GPU
//! gives every frame of the floor's run the time the test sets, so no test
//! reads the wall clock.
//!
//! References:
//! - ADR-1304 D16: the floor, its fallback for one display and its log line, and the run at a load and at each change of a display's mode.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use vtium_platform::display::{DisplayId, Event};
use vtium_platform::event_loop::Loop;
use vtium_render::gpu::Spatial;

use super::App;
use super::tests::{Still, no_fonts, seat_with, settle, shown_at};
use crate::painter::{GpuSource, TestGpu};
use crate::scratch::Scratch;

/// Head `a` with two displays: `A` on the device at `/dev/mem0`, and `B`
/// on the one at `/dev/mem1`.
const TWO_DISPLAYS: &str = "version = 1\n[display-group a]\n[rules]\ndisplay connector:mem/A -> a\ndisplay connector:mem/B -> a\n";

/// The vtlook the tests measure: one spatial filter and a color filter,
/// so a display that keeps it holds both a chain and a color table.
const FILM: &str = "version = 1\n[spatial invert]\n[color tint]\ncolor = 255,176,0\n";

/// A shader that inverts each pixel.
const INVERT: &str = r#"// invert.vtshader: each color inverted, for the floor's tests.
#pragma vtium shader 1
#pragma vtium help "Inverts each color."
#pragma vtium license MIT
#pragma vtium reach 0
#pragma vtium reads 1

vec4 apply(vec2 at) {
    vec4 c = SPATIAL_IN(at);
    return vec4(1.0 - c.rgb, c.a);
}
"#;

/// A frame of 1/41 s, which runs at 41 frames a second.
const FPS41: Duration = Duration::from_nanos(1_000_000_000 / 41);

/// A seat whose head `a` draws on the GPU path, on llvmpipe, under the
/// vtlook `film` with `requires` as its `[requires]` lines, with `options`
/// on the command line. Each frame of the floor's run takes `frame` on
/// the test's GPU. Display `A` refreshes at `a_mhz` millihertz and `B` at
/// `b_mhz`; `B` joins only when `b_mhz` is given. The seat is shown at `t`
/// and settled.
fn seat(
    dir: &Path,
    options: &[&str],
    requires: &str,
    frame: Duration,
    a_mhz: u32,
    b_mhz: Option<u32>,
    t: Instant,
) -> (Loop<App>, App, Arc<TestGpu>) {
    use std::os::unix::fs::PermissionsExt;
    let options: Vec<&str> = ["--font-size=16", "--hwaccel", "--blink-text=off"]
        .into_iter()
        .chain(options.iter().copied())
        .collect();
    let (mut lp, mut app) = seat_with(&options, Some(TWO_DISPLAYS), no_fonts());
    let gpu = Arc::new(TestGpu::default());
    *gpu.frame_time.lock().unwrap() = frame;
    app.set_gpu_source(GpuSource::Test(Arc::clone(&gpu)));
    let write = |file: &Path, text: &str| {
        std::fs::write(file, text).unwrap();
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o644)).unwrap();
    };
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let shader = dir.join("invert.vtshader");
    write(&shader, INVERT);
    let text = match requires {
        "" => FILM.to_owned(),
        lines => format!("{FILM}[requires]\n{lines}\n"),
    };
    write(&dir.join("film.vtlook"), &text);
    let (chosen, said) =
        crate::head::look::read_test_vtlook("a", "film", (&[dir], &[dir]), dir, &[shader]);
    assert_eq!(said, None);
    app.heads.first_mut().unwrap().vtlook = chosen;
    let mut a = Still::new(&[(1, "A")]);
    a.refresh_mhz = Some(a_mhz);
    app.add_video(PathBuf::from("/dev/mem0"), Box::new(a));
    if let Some(mhz) = b_mhz {
        let mut b = Still::new(&[(2, "B")]);
        b.refresh_mhz = Some(mhz);
        app.add_video(PathBuf::from("/dev/mem1"), Box::new(b));
    }
    shown_at(&mut app, t);
    settle(&mut lp, &mut app, t);
    (lp, app, gpu)
}

/// For each display of head `a`, in the order of their devices, whether
/// it draws the vtlook: its color table and its chain of spatial filters.
fn keeps(app: &App) -> Vec<(bool, bool)> {
    app.heads
        .first()
        .unwrap()
        .views
        .values()
        .map(|v| (v.colors().is_some(), *v.spatial() != Spatial::None))
        .collect()
}

/// The floor's runs the head's GPU path made so far.
fn runs(gpu: &TestGpu) -> usize {
    gpu.floor_runs.load(Ordering::SeqCst)
}

/// Frames drawn on every display of head `a`, `n` times over.
fn draw(lp: &mut Loop<App>, app: &mut App, t: Instant, n: usize) {
    for _ in 0..n {
        app.heads.first_mut().unwrap().draw_now = true;
        app.turn(t);
        settle(lp, app, t);
    }
}

/// The lines vtium logged about a display that missed its floor.
fn missed(logged: &[String]) -> Vec<&String> {
    logged
        .iter()
        .filter(|l| l.contains(": measuring: "))
        .collect()
}

// A head whose filters run at 41 frames a second keeps its vtlook on a
// 30 Hz display and draws the built-in vtlook on a 60 Hz one, with one
// line that names the display, the measured rate and the floor. Each
// display is measured once when the vtlook loads, and not again at its
// frames. A mode change measures the display again: at 30 Hz the display
// that missed meets its floor and draws the vtlook again, and the other
// display, which nothing changed, is not measured.
#[test]
fn a_display_that_misses_its_floor_draws_the_built_in_vtlook_alone() {
    let t = Instant::now();
    let dir = Scratch::new("floor-one-display");
    crate::getty::tests::logged();
    let (mut lp, mut app, gpu) = seat(&dir, &[], "", FPS41, 60_000, Some(30_000), t);
    draw(&mut lp, &mut app, t, 2);
    assert_eq!(
        keeps(&app),
        [(false, false), (true, true)],
        "A at 60 Hz misses"
    );
    let logged = crate::getty::tests::logged();
    assert_eq!(
        missed(&logged),
        [
            "vtlook film: display A (320x160, 24 bits) draws the built-in vtlook: measuring: measured 41 fps at 320x160, needs 60 (refresh)"
        ],
        "{logged:#?}"
    );
    assert_eq!(runs(&gpu), 2, "one run for each display");
    draw(&mut lp, &mut app, t, 3);
    assert_eq!(runs(&gpu), 2, "no run at a frame");
    assert_eq!(keeps(&app), [(false, false), (true, true)]);
    // A's mode changes to 30 Hz
    let a = app
        .videos
        .get_mut(Path::new("/dev/mem0"))
        .and_then(|v| v.as_any().downcast_mut::<Still>())
        .unwrap();
    a.refresh_mhz = Some(30_000);
    a.events.push(Event::Redraw(DisplayId(1)));
    app.turn(t);
    settle(&mut lp, &mut app, t);
    draw(&mut lp, &mut app, t, 2);
    assert_eq!(runs(&gpu), 3, "A measured again at its mode change");
    assert_eq!(
        keeps(&app),
        [(true, true), (true, true)],
        "A at 30 Hz meets"
    );
    assert!(missed(&crate::getty::tests::logged()).is_empty());
}

// The floor is the higher of `look-min-fps` and the vtlook's own
// `min-fps`: at 41 frames a second, a vtlook's 30 does not lower the
// machine's 60, a vtlook's 50 raises the machine's 30, and the machine's
// `any` with the vtlook's `any` measures nothing, however slow a frame.
#[test]
fn the_floor_is_the_higher_of_the_machine_s_and_the_vtlook_s() {
    let t = Instant::now();
    for (options, requires, frame, measured, kept) in [
        (&["--look-min-fps=60"][..], "min-fps = 30", FPS41, 1, false),
        (&["--look-min-fps=30"][..], "", FPS41, 1, true),
        (&["--look-min-fps=30"][..], "min-fps = 50", FPS41, 1, false),
        (&["--look-min-fps=any"][..], "min-fps = 30", FPS41, 1, true),
        (
            &["--look-min-fps=any"][..],
            "",
            Duration::from_secs(10),
            0,
            true,
        ),
    ] {
        let dir = Scratch::new("floor-higher");
        let (mut lp, mut app, gpu) = seat(&dir, options, requires, frame, 120_000, None, t);
        draw(&mut lp, &mut app, t, 2);
        let case = format!("{options:?} with {requires:?}");
        assert_eq!(runs(&gpu), measured, "{case}");
        assert_eq!(keeps(&app), [(kept, kept)], "{case}");
    }
}
