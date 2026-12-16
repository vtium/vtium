//! How vtium.conf reaches the built-in looks: a head's `look =` that names
//! one, a `[look NAME]` section that adjusts one, and a look's `min-cell`.
//!
//! References:
//! - ADR-1204 D16: the protected names, and a section that adjusts the
//!   built-in look and never replaces it.
//! - ADR-1304 D7: `min-cell`, and a malformed one drops the look's section.
//! - ADR-1403 D5: a value out of bounds in a look drops the section.

use vtium_settings::keys::{self, Level, MIN_CELL, Scope};
use vtium_settings::looks::{BuiltinLook, MinCell};
use vtium_settings::{Drawn, Drops, Problem, Reading, Warning, sections};

fn read(text: &str) -> Reading {
    sections(text.as_bytes()).expect("the file holds a flow")
}

/// `text` as an error quotes it: the quote an unknown key of that name
/// gets.
fn q(text: &str) -> vtium_settings::Quoted {
    let r = read(&format!("version = 1\n[display-group h]\n{text} = 1\n"));
    match r.errors.errors.into_iter().next().map(|e| e.problem) {
        Some(Problem::UnknownKey(q)) => q,
        other => panic!("{text:?}: {other:?}"),
    }
}

/// The look head `head` of `text` draws, as its name, the built-in look's
/// name where it draws one, and the line of the section that adjusts it or
/// that it draws.
fn drawn(text: &str, head: &str) -> (Option<&'static str>, Option<usize>) {
    let r = read(text);
    let c = &r.parsed.config;
    let h = c.head(head).expect("the head");
    match c.drawn(h) {
        Drawn::Builtin { look, section } => (Some(look.name()), section.map(|s| s.line)),
        Drawn::Written(look) => (None, Some(look.line)),
    }
}

#[test]
fn a_head_names_a_built_in_look_with_no_section_and_no_warning() {
    let text = "version = 1\n[display-group a]\nlook = vt-console\n[display-group b]\nlook = builtin\n[display-group c]\nlook = default\n[display-group d]\n";
    let r = read(text);
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert!(r.parsed.warnings.is_empty(), "{:?}", r.parsed.warnings);
    assert_eq!(drawn(text, "a"), (Some("vt-console"), None));
    assert_eq!(drawn(text, "b"), (Some("builtin"), None));
    assert_eq!(drawn(text, "c"), (Some("default"), None));
    assert_eq!(drawn(text, "d"), (Some("default"), None));
}

#[test]
fn a_head_whose_look_has_no_section_draws_default_and_is_warned() {
    let text = "version = 1\n[display-group h]\nlook = classic\n";
    let r = read(text);
    assert_eq!(
        r.parsed.warnings,
        [Warning::NoLook {
            line: 3,
            head: q("h"),
            look: q("classic"),
        }]
    );
    assert_eq!(drawn(text, "h"), (Some("default"), None));
}

#[test]
fn a_section_with_a_built_in_look_s_name_adjusts_that_look() {
    let text = "version = 1\n[look vt-console]\nfont-size = 9\n[look default]\npalette = solarized\n[display-group a]\nlook = vt-console\n[display-group b]\n";
    let r = read(text);
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert_eq!(drawn(text, "a"), (Some("vt-console"), Some(2)));
    assert_eq!(drawn(text, "b"), (Some("default"), Some(4)));
    // the section's keys still sit over the top level's for the head
    let c = &r.parsed.config;
    let a = c.head("a").expect("a");
    let set: Vec<_> = c
        .settings(a)
        .into_iter()
        .map(|(level, s)| (level, s.key.name, s.value.as_str()))
        .collect();
    assert_eq!(set, [(Level::Look, "font-size", "9")]);
}

#[test]
fn an_error_that_drops_a_built_in_look_s_section_leaves_the_look_as_compiled() {
    let text = "version = 1\n[look builtin]\nfont-size = 9999\n[display-group a]\nlook = builtin\n";
    let r = read(text);
    assert_eq!(r.errors.errors.len(), 1, "{:?}", r.errors);
    assert!(r.parsed.config.looks.is_empty());
    assert!(r.parsed.warnings.is_empty(), "{:?}", r.parsed.warnings);
    assert_eq!(drawn(text, "a"), (Some("builtin"), None));
    // a written look that an error drops leaves its head on default
    let text = "version = 1\n[look big]\nfont-size = 9999\n[display-group a]\nlook = big\n";
    assert_eq!(drawn(text, "a"), (Some("default"), None));
}

#[test]
fn a_written_look_is_drawn_as_its_section_says() {
    let text = "version = 1\n[look big]\nfont-name = fira-code\n[display-group a]\nlook = big\n";
    assert_eq!(drawn(text, "a"), (None, Some(2)));
    let r = read(text);
    let c = &r.parsed.config;
    let a = c.head("a").expect("a");
    assert_eq!(c.drawn(a).builtin(), None);
    assert_eq!(c.drawn(a).section().map(|l| l.name.as_str()), Some("big"));
    let text = "version = 1\n[look vt-console]\n[display-group a]\nlook = vt-console\n";
    let r = read(text);
    let c = &r.parsed.config;
    let a = c.head("a").expect("a");
    assert_eq!(c.drawn(a).builtin(), Some(BuiltinLook::VtConsole));
    assert_eq!(
        c.drawn(a).section().map(|l| l.name.as_str()),
        Some("vt-console")
    );
}

#[test]
fn min_cell_is_a_look_s_key_alone() {
    assert_eq!(keys::find("min-cell"), Some(&MIN_CELL));
    assert_eq!(MIN_CELL.scope, Scope::Section);
    assert!(MIN_CELL.levels.contains(Level::Look));
    assert!(!MIN_CELL.levels.contains(Level::Top));
    assert!(!MIN_CELL.levels.contains(Level::Head));
}

#[test]
fn a_look_s_min_cell_is_any_or_a_cell_and_any_when_left_out() {
    let look = |line: &str| {
        let r = read(&format!(
            "version = 1\n[look big]\n{line}\n[display-group h]\nlook = big\n"
        ));
        assert!(r.errors.is_empty(), "{line}: {:?}", r.errors);
        r.parsed
            .config
            .looks
            .first()
            .map(vtium_settings::Look::min_cell)
    };
    assert_eq!(
        look("min-cell = 8x16"),
        Some(MinCell::At {
            width: 8,
            height: 16
        })
    );
    assert_eq!(look("min-cell = any"), Some(MinCell::Any));
    assert_eq!(look("font-size = 12"), Some(MinCell::Any));
}

#[test]
fn a_malformed_min_cell_drops_the_look_s_section() {
    for bad in ["8x", "big", "0x16", "8X16", "8x16x2", "-8x16"] {
        let text =
            format!("version = 1\n[look big]\nmin-cell = {bad}\n[display-group h]\nlook = big\n");
        let r = read(&text);
        let errors: Vec<_> = r
            .errors
            .errors
            .iter()
            .map(|e| (e.line, e.problem.clone(), e.drops))
            .collect();
        assert_eq!(
            errors,
            [(
                Some(3),
                Problem::BadValue {
                    key: "min-cell",
                    value: q(bad),
                },
                Some(Drops::Section)
            )],
            "{bad}"
        );
        assert!(r.parsed.config.looks.is_empty(), "{bad}");
        // the report says what the key takes, beginning with `any`
        let said = r.errors.errors.first().map(|e| e.problem.to_string());
        let said = said.unwrap_or_default();
        assert!(said.contains("`any`"), "{said}");
        assert!(said.contains("8x16"), "{said}");
    }
    // a malformed `min-cell` in `[look default]` leaves default as compiled
    let text = "version = 1\n[look default]\nmin-cell = 8\n[display-group h]\n";
    assert_eq!(drawn(text, "h"), (Some("default"), None));
}

#[test]
fn a_malformed_cell_says_what_a_cell_takes() {
    let r = read("version = 1\n[look big]\ncell = 5x16\n[display-group h]\nlook = big\n");
    let said = r.errors.errors.first().map(|e| e.problem.to_string());
    let said = said.unwrap_or_default();
    assert!(said.contains("6 to 96"), "{said}");
    assert!(!said.contains("`any`"), "{said}");
}
