//! The screens drawn while the grid slides (ADR-1310 D5): on Mesa's
//! llvmpipe, the frame half a row into a line feed's slide and the frames
//! at rest around it match tier 2's model of the slide, built from the CPU
//! path's drawings, and drawing them again gives the same pixels. The same
//! frames drawn with no lag fail the model.
#![cfg(feature = "gpu")]

use std::path::PathBuf;

use vtium_tier2::compare::{Verdict, compare};
use vtium_tier2::gpu::{self, OnlyJudged, SHADERS};
use vtium_tier2::screens::{GPU_ONLY, GpuOnly, Judge, Slide, SlideStep};
use vtium_tier2::slide;
use vtium_tier2::tol::Tolerance;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The screen drawn while the grid slides named `name`, and its slide.
fn case(name: &str) -> (&'static GpuOnly, &'static Slide) {
    let c = GPU_ONLY
        .iter()
        .find(|c| c.screen.name == name)
        .unwrap_or_else(|| panic!("no screen {name}"));
    let Judge::Slide(slide) = c.judge else {
        panic!("{name} is drawn while the grid slides")
    };
    (c, slide)
}

#[test]
fn half_a_row_into_a_line_s_slide_matches_the_model() {
    let (c, _) = case("slide-half-row");
    let mut gl = gpu::llvmpipe().expect("llvmpipe");
    match gpu::judge_only(c, &root(), &mut gl, SHADERS) {
        Ok(OnlyJudged::Slide { model, .. }) => {
            assert_eq!(
                model.comparison.verdict,
                Verdict::Pass,
                "{} pixels differ, by at most {}",
                model.comparison.pixels,
                model.comparison.max_delta
            );
        }
        other => panic!("judged as a screen drawn while the grid slides: {other:?}"),
    }
}

#[test]
fn the_same_frames_with_no_lag_fail_the_model() {
    let (c, slide) = case("slide-half-row");
    let still: Vec<SlideStep> = slide
        .steps
        .iter()
        .map(|s| SlideStep { lag: 0, ..*s })
        .collect();
    assert_ne!(&still[..], slide.steps, "the slide has a lag");
    let still = GpuOnly {
        judge: Judge::Slide(Box::leak(Box::new(Slide {
            steps: Box::leak(still.into_boxed_slice()),
        }))),
        ..*c
    };
    let want = slide::expected(&c.screen, slide).unwrap();
    let mut gl = gpu::llvmpipe().expect("llvmpipe");
    let drawn = gpu::draw_only(&still, &mut gl, SHADERS, None).unwrap();
    let verdict = compare(&want, &drawn, &Tolerance::default())
        .unwrap()
        .verdict;
    assert_eq!(verdict, Verdict::Fail);
}

#[test]
fn the_frames_of_a_slide_repeat() {
    let (c, _) = case("slide-half-row");
    let mut gl = gpu::llvmpipe().expect("llvmpipe");
    let once = gpu::draw_only(c, &mut gl, SHADERS, None).unwrap();
    let again = gpu::draw_only(c, &mut gl, SHADERS, None).unwrap();
    assert!(
        once == again,
        "the slide drew different pixels the second time"
    );
}
