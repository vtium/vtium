//! What vtium finds of the font a head draws on each of its displays, by
//! the rule checker's table, which `vtium check-config` prints from too.
//!
//! The console knows each display as it draws it: its depth, its size,
//! the way it is turned and the character cell it draws in. It hands
//! those to [`vtium_settings::rules::check`] with the font set the head
//! draws, and logs each finding once for each display ([`View::untold`]).
//! A warning goes to the log as a warning and a note as information.
//!
//! The font helper's own line already says when it cannot start, for each
//! font of a look's chain that it then leaves out, so the head counts the
//! font helper as one that starts here. A head whose font helper cannot
//! start draws the built-in font, which no rule finds fault with.
//!
//! References:
//! - ADR-1301 D8: vtium checks the font set it draws against each display it reads, and logs each finding once.

use vtium_settings::rules::{self, Facts, Finding, Frit, Size, Supplied};

use super::Head;
use super::view::View;
use crate::font::{self, Chosen};

impl Head {
    /// The rule checker's findings on the font the head draws, on the
    /// display named `name` that `view` draws.
    pub(crate) fn rule_findings(&self, name: &str, view: &View) -> Vec<Finding> {
        let display = view.rule_display(name);
        let cell = view.cell();
        let Chosen::Frit {
            name: shown,
            frit,
            heights,
            outline,
            ..
        } = self.chosen()
        else {
            return Vec::new();
        };
        // a layer's role is read from its file only where a rule asks for
        // it: on a display that shows no color
        let emoji = (display.depth != rules::Depth::Color)
            .then(|| font::emoji_layer(&self.frits, &frit.text, &font::trust()))
            .flatten();
        let stated = font::frit_cell(&frit.text)
            .ok()
            .flatten()
            .map(|c| (c.width, c.height));
        let size = self.points.map(|points| {
            let pixels = self.font_size;
            let supplied = match heights.get(&pixels) {
                Some(drawn) if !outline => Supplied::Height(drawn.height),
                _ => Supplied::Any,
            };
            Size {
                points,
                pixels,
                supplied,
            }
        });
        rules::check(&Facts {
            look: Some(self.drawing.name()),
            frit: Some(Frit {
                name: shown,
                text: &frit.text,
                cell: stated,
                emoji: emoji.as_deref(),
            }),
            helper: true,
            display: Some(display),
            cell: Some((cell.width, cell.height)),
            size,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use vtium_font::{Font, Unifont};
    use vtium_platform::display::DisplayId;
    use vtium_render::{Config as RenderConfig, Depth};
    use vtium_settings::rules::{CELL_FIT, COLOR_FALLBACK, words};

    use crate::font::{Chosen, DisplayFace};
    use crate::head::Head;
    use crate::head::view::View;
    use crate::helper::FritText;
    use crate::pointer_file::Store as PointerFile;
    use crate::scratch::Scratch;

    /// A view of unifont's 8x16 cell on a 640x480 display at `depth`.
    fn view(depth: Depth) -> View {
        let face: DisplayFace = Box::new(Unifont::new(16));
        View::new(
            DisplayId(1),
            Font::new(face),
            (640, 480),
            None,
            RenderConfig {
                depth,
                ..RenderConfig::default()
            },
            false,
            PointerFile::default(),
        )
    }

    /// The texts of the findings of `rule` among `found`.
    fn of(
        found: &[vtium_settings::rules::Finding],
        rule: vtium_settings::rules::Rule,
    ) -> Vec<String> {
        found
            .iter()
            .filter(|f| f.rule == rule)
            .map(|f| f.text.clone())
            .collect()
    }

    // The console and check-config hand the same font set to the one table
    // and find the same things: the cell-fit warning word for word, and on
    // a black and white display the color-fallback note naming the same
    // characters, for display DP-1 at the console and for every display,
    // as display-depth sets, in check-config. The console logs each
    // finding once for the display.
    //
    // References:
    // - ADR-1301 D8: one table serves vtium's log and vtium check-config.
    #[test]
    #[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn the_console_and_check_config_find_the_same_things() {
        let dir = Scratch::new("rules-console");
        let layers = dir.join("layers");
        std::fs::create_dir_all(&layers).unwrap();
        std::fs::write(
            layers.join("noto-emoji.vtlayer"),
            "role=emoji\nsource=font:Noto Color Emoji\ncover=U+1F600-U+1F64F\n",
        )
        .unwrap();
        let trust = crate::font::trust().below(&dir);
        let read = |name: &str, text: &str| FritText {
            name: name.to_owned(),
            text: crate::font::with_layers(name, &dir, text, &trust).0,
        };
        let small = read("small", "cell=8x12\nsource=builtin:unifont\n");
        let emoji = read("emoji", "cell=8x16\nsource=font:A\nlayer=noto-emoji\n");
        let args: Vec<OsString> = ["--font-frits", dir.to_str().unwrap(), "--display-depth=1"]
            .iter()
            .map(OsString::from)
            .collect();
        let config = crate::config::load(&args, &mut |_: &std::path::Path| Ok(None)).config;
        let clock: crate::head::Clock = std::rc::Rc::new(std::time::Instant::now);
        let mut head = Head::new(
            "h",
            &config,
            Vec::new(),
            crate::head::terminal(&config, (0, 0), 0, clock),
        );
        let settings = crate::check::Settings::of(&config, &dir, trust.clone());
        let console = |head: &mut Head, frit: &FritText| {
            head.font = Some(Chosen::frit(frit.clone(), false, None).unwrap());
            head.rule_findings("DP-1", &view(Depth::One))
        };
        let checked = |frit: &FritText| crate::check::rule_findings(None, frit, None, &settings);

        let (at_console, in_check) = (console(&mut head, &small), checked(&small));
        assert_eq!(
            of(&at_console, CELL_FIT),
            [words::font_set_source_does_not_fit(
                "small",
                2,
                "builtin:unifont",
                8,
                16,
                8,
                12
            )]
        );
        assert_eq!(of(&at_console, CELL_FIT), of(&in_check, CELL_FIT));

        let (at_console, in_check) = (console(&mut head, &emoji), checked(&emoji));
        let left = words::emoji_named("noto-emoji", "U+1F600-U+1F64F");
        assert_eq!(
            of(&at_console, COLOR_FALLBACK),
            [words::color_on_one_bit("emoji", "display DP-1", &left)]
        );
        assert_eq!(
            of(&in_check, COLOR_FALLBACK),
            [words::color_on_one_bit(
                "emoji",
                words::DISPLAYS_DEPTH_SETS,
                &left
            )]
        );

        // each finding is logged once for the display
        let v = view(Depth::One);
        let first = v.untold(head.rule_findings("DP-1", &v));
        assert_eq!(of(&first, COLOR_FALLBACK).len(), 1);
        assert!(v.untold(head.rule_findings("DP-1", &v)).is_empty());
    }
}
