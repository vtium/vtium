//! The layout rules of every screen, checked over every text baseline of a
//! TUI's screens in this checkout: a screen that breaks a rule fails here
//! unless `tools/picture-sheet/layout-exempt.tsv` names it, and a row of
//! that list that names no break fails too.
//!
//! References:
//! - docs/design-notes/vtium-config/ui-spec/every-screen.md, rules 15 to
//!   18: the layout of every screen.

use std::path::Path;

use vtium_picture_sheet::rules;

#[test]
fn every_screen_keeps_the_layout_rules() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(
        !rules::baselines(&root).unwrap().is_empty(),
        "no screen was read"
    );
    let failures = rules::check(&root).unwrap();
    assert!(
        failures.is_empty(),
        "{} breaks of the layout rules:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
