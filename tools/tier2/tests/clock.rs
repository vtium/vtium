//! The screens drawn on the frame clock (ADR-1305, Verification, "Tier
//! 2"): on Mesa's llvmpipe, roll at its three ticks and afterglow through
//! its eight frames match tier 2's own Rust versions of their formulas, and
//! drawing them again gives the same pixels. A roll that reads the time in
//! milliseconds fails, and so does an afterglow that ignores the frame
//! before. A shader that draws only its previous frame shows that an empty
//! history reads as the current frame, and one that reads zero there
//! fails.
#![cfg(feature = "gpu")]

use std::path::PathBuf;

use vtium_tier2::clock;
use vtium_tier2::compare::{Verdict, compare};
use vtium_tier2::gpu::{self, OnlyJudged, SHADERS};
use vtium_tier2::screens::{Clock, GPU_ONLY, GpuOnly, Judge};
use vtium_tier2::tol::Tolerance;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The screen drawn on the frame clock named `name`.
fn case(name: &str) -> &'static GpuOnly {
    GPU_ONLY
        .iter()
        .find(|c| c.screen.name == name)
        .unwrap_or_else(|| panic!("no screen {name}"))
}

/// The packaged shader files, with `name`'s text changed by `edit`.
fn shaders_with(name: &str, edit: impl Fn(&str) -> String) -> Vec<(&'static str, &'static str)> {
    SHADERS
        .iter()
        .map(|&(n, text)| {
            if n != name {
                return (n, text);
            }
            let changed = edit(text);
            assert_ne!(changed, text, "the edit changes {name}");
            (n, &*Box::leak(changed.into_boxed_str()))
        })
        .collect()
}

/// `case`'s frames drawn with `shaders`, judged against tier 2's Rust
/// version of the packaged shader's formula within its sidecar.
fn formula(case: &GpuOnly, shaders: &[(&'static str, &'static str)]) -> Verdict {
    let mut gl = gpu::llvmpipe().expect("llvmpipe");
    match gpu::judge_only(case, &root(), &mut gl, shaders) {
        Ok(OnlyJudged::Clock { formula, .. }) => formula.comparison.verdict,
        other => panic!("judged as a screen on the clock: {other:?}"),
    }
}

#[test]
fn roll_matches_its_formula_at_each_tick_and_one_that_reads_milliseconds_fails() {
    let c = case("clock-roll");
    assert_eq!(formula(c, SHADERS), Verdict::Pass);
    // the time in milliseconds puts the bar elsewhere at 0.5 s and at
    // 3599.9 s
    let millis = shaders_with("roll", |t| {
        t.replace("fract(vtTime / period)", "fract(vtTime * 1000.0 / period)")
    });
    assert_eq!(formula(c, &millis), Verdict::Fail);
}

#[test]
fn afterglow_matches_its_formula_through_its_frames_and_one_that_ignores_the_frame_before_fails() {
    let c = case("clock-afterglow");
    assert_eq!(formula(c, SHADERS), Verdict::Pass);
    let forgets = shaders_with("afterglow", |t| {
        t.replace("vec4 prev = SPATIAL_PREV();", "vec4 prev = c;")
    });
    assert_eq!(formula(c, &forgets), Verdict::Fail);
}

#[test]
fn the_frames_on_the_clock_repeat() {
    let mut gl = gpu::llvmpipe().expect("llvmpipe");
    for name in ["clock-roll", "clock-afterglow"] {
        let c = case(name);
        let once = gpu::draw_only(c, &mut gl, SHADERS, None).unwrap();
        let again = gpu::draw_only(c, &mut gl, SHADERS, None).unwrap();
        assert!(
            once == again,
            "{name} drew different pixels the second time"
        );
    }
}

/// A shader that reads its previous frame and draws only that.
const ECHO: &str = concat!(
    "#pragma vtium shader 1\n",
    "#pragma vtium help \"Draws the frame before.\"\n",
    "#pragma vtium license MIT\n",
    "#pragma vtium reach 0\n",
    "#pragma vtium reads 1\n",
    "#pragma vtium feedback\n",
    "vec4 apply(vec2 at) {\n",
    "    vec4 c = SPATIAL_IN(at);\n",
    "    return vec4(SPATIAL_PREV().rgb, c.a);\n",
    "}\n",
);

#[test]
fn an_empty_history_reads_as_the_current_frame_and_one_that_reads_zero_fails() {
    // afterglow takes the larger of its input and its faded history, so
    // its frames are the same whether an empty history reads the input or
    // zero; a shader that draws only its history shows which: from an
    // empty history every frame shows the first frame's input, the line,
    // and never black (ADR-1305 D2)
    let glow = case("clock-afterglow");
    let Judge::Clock(ticks) = glow.judge else {
        panic!("clock-afterglow is drawn on the clock")
    };
    let echo = GpuOnly {
        judge: Judge::Clock(Box::leak(Box::new(Clock {
            shader: "echo",
            ticks: ticks.ticks,
        }))),
        ..*glow
    };
    let first = clock::inputs(&echo.screen, ticks).unwrap().remove(0);
    let frames: Vec<_> = ticks.ticks.iter().map(|_| first.clone()).collect();
    let want = clock::stack(&frames).unwrap();
    let draw = |text: &'static str| {
        let mut shaders = SHADERS.to_vec();
        shaders.push(("echo", text));
        let mut gl = gpu::llvmpipe().expect("llvmpipe");
        let img = gpu::draw_only(&echo, &mut gl, &shaders, None).unwrap();
        compare(&want, &img, &Tolerance::default()).unwrap().verdict
    };
    assert_eq!(draw(ECHO), Verdict::Pass);
    let zero: &'static str = Box::leak(
        ECHO.replace(
            "SPATIAL_PREV().rgb",
            "(vtHistoryEmpty ? vec4(0.0) : SPATIAL_PREV()).rgb",
        )
        .into_boxed_str(),
    );
    assert_eq!(draw(zero), Verdict::Fail);
}
