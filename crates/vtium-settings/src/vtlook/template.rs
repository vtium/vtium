//! The built-in vtlook's text, a template generated from the filters'
//! declarations.
//!
//! The template holds `version = 1`, a `[requires]` section with every key
//! at `any`, and, commented out, a section for each filter with each
//! parameter at its default and its help beside it. The spatial filters
//! vtium knows by name come first, then the color filters. A file written
//! from it changes no pixel until someone uncomments a filter's section or
//! sets a requirement.
//! vtium-config writes it out to start a new vtlook. The committed file,
//! `templates/default.vtlook`, is compiled in, and a test fails when it
//! differs from what the declarations give.
//!
//! References:
//! - ADR-1304 D4: the template, its generation and its check.
//! - ADR-1304 D14: the template's text, the spatial filters' sections before the color filters'.
//! - ADR-1304 D14, its note of 2026-11-30: sections for `glow` and `levels`, and parameters for `curvature`.
//! - ADR-1304 D8: `crt` stays planned, so a vtlook that names it reads and does nothing with it yet.

use vtium_render::filter::{Declaration, Given, Kind};

use super::requires::list;

/// The committed template: the built-in vtlook's text.
pub const TEMPLATE: &str = include_str!("../../templates/default.vtlook");

/// The template's opening, through its `[requires]` section.
const HEAD: &str = "\
# default.vtlook: a pure passthrough vtlook, which changes no pixel.
# vtium's built-in vtlook: a look that names no vtlook draws it. To make a
# vtlook of your own, copy this file under another name, uncomment the
# sections you want and set their values. Within a layer, filters run in the
# order of their sections.
version = 1

# Display requirements. A display that misses one draws the default vtlook;
# the head's other displays keep this vtlook. any is no constraint.
[requires]
min-depth = any     # any, 1, 8, 16 or 24 (32 reads as 24): bits a pixel
max-depth = any
min-size = any      # any, or WxH: the mode's own pixels
max-size = any
min-dpi = any       # any, or 1 to 1000: the density fonts are sized at
max-dpi = any
min-fps = any       # any, refresh or 1 to 1000: the frame rate to keep
gpu = any           # any; yes for the GPU path only; no for the CPU path only
"; // not on screen: the text of the built-in vtlook file, templates/default.vtlook, which a test compares

/// The paragraph that opens the spatial filters' sections.
const SPATIAL: &str = "\
# Spatial filters run on the GPU path only, before the turn. Each is the
# shader file of its name in /etc/vtium/shaders or /usr/share/vtium/shaders.
# crt has no shader file yet, so vtium reads its section and checks its
# values, and does nothing with it.
"; // not on screen: the text of the built-in vtlook file, templates/default.vtlook, which a test compares

/// The paragraph that opens the color filters' sections.
const COLOR: &str = "\
# Color filters run on both paths, merged into one table, after the turn.
"; // not on screen: the text of the built-in vtlook file, templates/default.vtlook, which a test compares

/// The column a parameter's comment starts at, unless a line is longer.
const COMMENT_COLUMN: usize = 20;

/// The template for the color filters `color` and the spatial filters
/// `spatial`. vtium's own are [`vtium_render::filter::COLOR`] and
/// [`vtium_render::filter::SPATIAL`].
pub fn template(color: &[&Declaration], spatial: &[&Declaration]) -> String {
    let mut out = String::from(HEAD);
    for (paragraph, list) in [(SPATIAL, spatial), (COLOR, color)] {
        if !list.is_empty() {
            out.push('\n');
            out.push_str(paragraph);
        }
        for d in list {
            section(&mut out, d);
        }
    }
    out
}

/// One filter's commented section: its heading, its help, and each
/// parameter at its default with its kind, range and help.
fn section(out: &mut String, d: &Declaration) {
    out.push_str(&format!(
        "\n# [{} {}]\n# {}\n",
        d.layer.word(),
        d.name,
        d.help
    ));
    let lines: Vec<(String, String)> = d
        .params
        .iter()
        .map(|p| {
            let value = p.default.map(written).unwrap_or_default();
            let set = format!("# {} = {value}", p.name);
            (
                set.trim_end().to_owned(),
                format!("{}: {}", kind(p.kind), p.help),
            )
        })
        .collect();
    let width = lines
        .iter()
        .map(|(set, _)| set.chars().count().saturating_add(1))
        .max()
        .unwrap_or(0)
        .max(COMMENT_COLUMN);
    for (set, about) in lines {
        out.push_str(&format!("{set:<width$}# {about}\n"));
    }
}

/// A default as a vtlook writes it. A number keeps a digit after the point,
/// so that it reads as a number.
fn written(g: Given) -> String {
    match g {
        Given::Number(n) => {
            let s = n.to_string();
            if s.contains('.') { s } else { format!("{s}.0") }
        }
        Given::Integer(n) => n.to_string(),
        Given::Color([r, g, b]) => format!("{r},{g},{b}"),
        Given::Choice(w) => w.to_owned(),
        Given::Switch(b) => if b { "yes" } else { "no" }.to_owned(),
    }
}

/// A kind and its range, as the template's comment gives them.
fn kind(k: Kind) -> String {
    match k {
        Kind::Number { min, max } => format!("number, {min} to {max}"), // not on screen: the text of the built-in vtlook file, templates/default.vtlook, which a test compares
        Kind::Integer { min, max } => format!("integer, {min} to {max}"), // not on screen: the text of the built-in vtlook file, templates/default.vtlook, which a test compares
        Kind::Color => "color, r,g,b".to_owned(), // not on screen: the text of the built-in vtlook file, templates/default.vtlook, which a test compares
        Kind::Choice(words) => list(words),
        Kind::Switch => "yes or no".to_owned(), // not on screen: the text of the built-in vtlook file, templates/default.vtlook, which a test compares
        Kind::File(suffixes) => format!("file, a {} file, no path", list(suffixes)), // not on screen: the text of the built-in vtlook file, templates/default.vtlook, which a test compares
    }
}

#[cfg(test)]
#[expect(clippy::panic, reason = "a test fails by panicking")]
mod tests {
    use super::*;
    use crate::vtlook::read_text_with;
    use std::path::Path;
    use vtium_render::filter::{Fixed, Layer, Param};

    /// The color filters the template is generated from: vtium's own.
    fn declared() -> &'static [&'static Declaration] {
        vtium_render::filter::COLOR
    }

    /// The spatial filters the template is generated from: vtium's own.
    fn spatial() -> &'static [&'static Declaration] {
        vtium_render::filter::SPATIAL
    }

    // The committed template is what the declarations give, so a
    // declaration added without its section in the template fails here.
    // `VTIUM_SETTINGS_BLESS=1` rewrites the committed file.
    #[test]
    fn the_committed_template_is_what_the_declarations_give() {
        let generated = template(declared(), spatial());
        if std::env::var_os("VTIUM_SETTINGS_BLESS").is_some() {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/templates/default.vtlook");
            std::fs::write(path, &generated).unwrap_or_default();
            return;
        }
        if TEMPLATE != generated {
            panic!(
                "templates/default.vtlook differs from the declarations; run VTIUM_SETTINGS_BLESS=1 cargo test -p vtium-settings --features filters template\n--- generated\n{generated}"
            );
        }
    }

    // People read the template in a terminal editor, so its lines wrap at
    // 78 columns, as vtium.conf's example does.
    #[test]
    fn the_template_s_lines_fit_78_columns() {
        for line in TEMPLATE.lines() {
            assert!(
                line.chars().count() <= 78,
                "{} columns: {line}",
                line.chars().count()
            );
        }
    }

    // The template reads cleanly as a vtlook, holds every requirement key
    // at any, and holds no filter, planned or drawn, so it changes no
    // pixel.
    #[test]
    fn the_template_reads_as_a_passthrough_with_every_requirement_key() {
        let read = read_text_with(
            "default",
            Path::new("default.vtlook"),
            TEMPLATE.as_bytes(),
            declared(),
        );
        let Ok(look) = read else {
            panic!("{read:?}");
        };
        assert!(!look.holds_filters());
        assert!(look.planned.is_empty());
        for key in super::super::requires::KEYS {
            assert!(
                TEMPLATE
                    .lines()
                    .any(|l| l.starts_with(&format!("{key} = any"))),
                "{key}"
            );
        }
    }

    // A section for each filter, with each parameter at its default, its
    // kind, range and help; uncommented, the section reads cleanly.
    #[test]
    fn each_filter_has_a_commented_section_with_its_defaults() {
        const SCAN: Declaration = Declaration {
            name: "tint",
            layer: Layer::Color,
            help: vtium_render::filter::words::TINT,
            params: &[
                Param {
                    name: "color",
                    kind: Kind::Color,
                    default: Some(Given::Color([255, 176, 0])),
                    help: vtium_render::filter::words::TINT_COLOR,
                },
                Param {
                    name: "amount",
                    kind: Kind::Number {
                        min: Fixed::of(0, 0),
                        max: Fixed::of(1, 0),
                    },
                    default: Some(Given::Number(Fixed::of(1, 0))),
                    help: vtium_render::filter::words::TINT_AMOUNT,
                },
            ],
        };
        let text = template(&[&SCAN], &[]);
        let tail = text.strip_prefix(HEAD).unwrap_or_default();
        assert_eq!(
            tail,
            "\n# Color filters run on both paths, merged into one table, after the turn.\n\n# [color tint]\n# Turns the screen toward one color, as a single-color phosphor.\n# color = 255,176,0 # color, r,g,b: the phosphor's color\n# amount = 1.0      # number, 0 to 1: how far toward it\n"
        );
        let uncommented: String = text
            .lines()
            .map(|l| {
                l.strip_prefix("# [")
                    .map_or(l.to_owned(), |h| format!("[{h}"))
            })
            .map(|l| {
                l.strip_prefix("# color =")
                    .or_else(|| l.strip_prefix("# amount ="))
                    .map_or(l.clone(), |_| l.trim_start_matches("# ").to_owned())
            })
            .collect::<Vec<_>>()
            .join("\n");
        let read = read_text_with("t", Path::new("t.vtlook"), uncommented.as_bytes(), &[&SCAN]);
        assert!(read.is_ok_and(|l| l.color.len() == 1));
    }

    // Each spatial filter has its section before the color filters', with
    // its help line, and, uncommented, each section reads with its
    // defaults. Read without the shader folders, as here, each reads as a
    // filter vtium draws nothing for.
    #[test]
    fn each_spatial_filter_has_a_section_before_the_color_filters() {
        let at = |needle: &str| TEMPLATE.find(needle).unwrap_or(usize::MAX);
        assert!(at("# [spatial scanlines]") < at("# [color gamma]"));
        assert!(
            TEMPLATE.contains(
                "# [spatial scanlines]\n# Darkens the last row of every period rows of the picture.\n"
            ),
            "{TEMPLATE}"
        );
        for d in spatial() {
            assert!(
                TEMPLATE.contains(&format!("# [spatial {}]\n# {}\n", d.name, d.help)),
                "{}",
                d.name
            );
        }
        // the spatial sections, uncommented: every line between the
        // spatial filters' paragraph and the color filters'
        let start = at("# [spatial scanlines]");
        let end = at("# Color filters run");
        let spatial = TEMPLATE.get(start..end).unwrap_or_default();
        let uncommented: String = spatial
            .lines()
            .filter(|l| l.starts_with("# [") || l.contains(" = "))
            .map(|l| {
                let l = l.trim_start_matches("# ");
                l.split_once(" #").map_or(l, |(set, _)| set).trim_end()
            })
            .collect::<Vec<_>>()
            .join("\n");
        let text = format!("version = 1\n{uncommented}\n");
        let read = read_text_with("all", Path::new("all.vtlook"), text.as_bytes(), declared());
        let Ok(look) = read else {
            panic!("{read:?}\n{text}");
        };
        let names: Vec<&str> = look.planned.iter().map(|f| f.declaration.name).collect();
        assert_eq!(
            names,
            ["scanlines", "sharpen", "mask", "curvature", "glow", "crt"]
        );
        let curvature = look
            .planned
            .iter()
            .find(|f| f.declaration.name == "curvature");
        assert_eq!(curvature.map(|f| f.values.len()), Some(3));
        assert!(!look.holds_filters());
    }
}
