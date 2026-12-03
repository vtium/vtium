//! The screens drawn while the grid slides on the CPU path (ADR-1310 D6):
//! the pan's frames, which the copy's must equal, match tier 2's model of
//! the slide, built from the CPU path's drawings of the screen at rest. The
//! same frames drawn with no lag fail the model.

use vtium_tier2::draw::{self, Screen};
use vtium_tier2::ppm::Image;
use vtium_tier2::screens::{CASES, Slide, SlideStep};
use vtium_tier2::slide;

/// The screen drawn while the grid slides on the CPU path named `name`, and
/// its slide.
fn case(name: &str) -> (Screen, &'static Slide) {
    let c = CASES
        .iter()
        .find(|c| c.screen.name == name)
        .unwrap_or_else(|| panic!("no screen {name}"));
    let slide = c.screen.slide.unwrap_or_else(|| panic!("{name} slides"));
    (c.screen, slide)
}

/// How many pixels of `a` and `b` differ.
fn differing(a: &Image, b: &Image) -> usize {
    assert_eq!(
        (a.width(), a.height()),
        (b.width(), b.height()),
        "the sizes"
    );
    a.rgb()
        .chunks(3)
        .zip(b.rgb().chunks(3))
        .filter(|(p, q)| p != q)
        .count()
}

#[test]
fn half_a_row_into_a_line_s_slide_on_the_cpu_path_matches_the_model() {
    let (screen, slide) = case("slide-half-row-cpu");
    let drawn = draw::draw(&screen).expect("the pan and the copy draw the slide alike");
    let model = slide::expected(&screen, slide).expect("the model");
    assert_eq!(
        differing(&drawn, &model),
        0,
        "pixels that differ from the model"
    );
}

#[test]
fn the_same_frames_on_the_cpu_path_with_no_lag_fail_the_model() {
    let (screen, slide) = case("slide-half-row-cpu");
    let still: Vec<SlideStep> = slide
        .steps
        .iter()
        .map(|s| SlideStep { lag: 0, ..*s })
        .collect();
    assert_ne!(&still[..], slide.steps, "the slide has a lag");
    let still: &'static Slide = Box::leak(Box::new(Slide {
        steps: Box::leak(still.into_boxed_slice()),
    }));
    let drawn = draw::draw(&Screen {
        slide: Some(still),
        ..screen
    })
    .expect("the frames");
    let model = slide::expected(&screen, slide).expect("the model");
    assert_ne!(
        differing(&drawn, &model),
        0,
        "frames with no lag match the model"
    );
}
