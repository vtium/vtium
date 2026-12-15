//! Each screen names the requirements it verifies and the reasons it
//! narrows its test configurations, and the check refuses a screen that
//! states neither, a narrowed axis with no reason and a reason for an axis
//! the screen keeps at its default.
//!
//! References:
//! - ADR-1503 D11: each test case traces to a requirement, and runs in every test configuration unless it states a reason.

use std::path::PathBuf;

use vtium_render::{Depth, Orientation};
use vtium_tier2::draw::Screen;
use vtium_tier2::screens::{CASES, Case, GPU_ONLY};
use vtium_tier2::trace::{self, Requirement};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The screen of `CASES` named `name`.
fn screen(name: &str) -> Screen {
    CASES
        .iter()
        .find(|c| c.screen.name == name)
        .unwrap_or_else(|| panic!("no screen {name}"))
        .screen
}

/// The refusals of the check over `CASES` and `GPU_ONLY` with `changed`
/// in place of the screen of its name.
fn refusals(changed: Screen) -> Vec<String> {
    let cases: Vec<Case> = CASES
        .iter()
        .map(|c| {
            if c.screen.name == changed.name {
                Case { screen: changed }
            } else {
                *c
            }
        })
        .collect();
    trace::check(&root(), &cases, GPU_ONLY).expect_err("the check refuses")
}

#[test]
fn every_screen_names_its_requirement_and_its_reasons() {
    let orphans = match trace::check(&root(), CASES, GPU_ONLY) {
        Ok(o) => o,
        Err(e) => panic!("{}", e.join("\n")),
    };
    for name in &orphans {
        assert_eq!(screen(name).requirement(), Requirement::Orphan);
    }
    let traced = CASES
        .iter()
        .map(|c| c.screen)
        .chain(GPU_ONLY.iter().map(|c| c.screen))
        .filter(|s| matches!(s.requirement(), Requirement::Verifies(_)))
        .count();
    assert_eq!(traced + orphans.len(), CASES.len() + GPU_ONLY.len());
}

#[test]
fn a_screen_with_no_row_is_refused() {
    let unnamed = Screen::new("no-row", "a screen no row names", b"x", 4, 1);
    let cases = [CASES, &[Case { screen: unnamed }]].concat();
    let errors = trace::check(&root(), &cases, GPU_ONLY).expect_err("the check refuses");
    assert_eq!(
        errors,
        [
            "no-row states no requirement: give it a row in src/screens/traces.rs, an orphan's included"
        ]
    );
}

#[test]
fn a_narrowed_axis_with_no_reason_is_refused() {
    // erase-pen keeps every axis at its default
    let one_bit = Screen {
        depth: Depth::One,
        ..screen("erase-pen")
    };
    assert_eq!(
        refusals(one_bit),
        ["erase-pen narrows its display and states no reason"]
    );
    let wide = Screen {
        cols: 41,
        ..screen("erase-pen")
    };
    assert_eq!(
        refusals(wide),
        ["erase-pen narrows its size and states no reason"]
    );
}

#[test]
fn a_reason_for_an_axis_at_its_default_is_refused() {
    // edges states why it draws on a display of its own
    let plain = Screen {
        display: None,
        orientation: Orientation::Normal,
        ..screen("edges-right")
    };
    assert_eq!(
        refusals(plain),
        ["edges-right states a reason for its display, which it does not narrow"]
    );
}
