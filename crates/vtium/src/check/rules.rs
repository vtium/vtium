//! What check-config finds of each font set a look draws, by the rule
//! checker's table.
//!
//! check-config gathers what it knows of the machine without opening a
//! display: the depth `display-depth` states for every display, whether
//! the font helper starts, the density `display-dpi` states, else 96 DPI,
//! and the sizes the font helper says the font set draws at. A look's own
//! `display-depth`, `display-dpi` and `font-size` win over the top level's,
//! and a display group's density wins over its look's. It hands
//! them to [`vtium_settings::rules::check`], the table vtium also logs its
//! findings by, so a file checked here and a console that draws it find
//! the same things.
//!
//! check-config prints every finding on standard output, outside its exit
//! status, a warning as a note is. A finding says what will draw badly on
//! this machine, and vtium draws the font set anyway, so a finding never
//! fails the check, and vtium-config installs a file whose check finds
//! one.
//!
//! References:
//! - ADR-1301 D8: `vtium check-config` prints the rule checker's findings without starting a session, and a combination never refuses a font set.
//! - ADR-1205 D7: check-config warns when a look's fonts cannot supply its `font-size`.
//! - ADR-1403 D5: a display group's density wins over the look's, which wins over the top level.

use vtium_settings::rules::{self, Depth, Display, Facts, Finding, Frit, Size, Supplied};

use std::path::Path;

use crate::config::{Config, keys};
use crate::font;
use crate::helper;

use super::conf::Settings;

/// The density sizes convert at where `display-dpi` states none, the one
/// vtium assumes for a display that reports no size.
const DPI: u32 = 96;

/// The question check-config asks the font helper of a font set: the cell
/// its fonts give at a height in pixels ([`helper::Helper::own_cell`]).
pub type AskCell<'a> =
    &'a dyn Fn(&helper::FritText, u32) -> Result<Result<helper::OwnCell, helper::NoCell>, String>;

/// What check-config knows of the font helper: whether it starts, as the
/// console's start judges it, and how to ask it for a font set's cell.
#[derive(Clone, Copy)]
pub struct Cells<'a> {
    pub starts: bool,
    pub ask: AskCell<'a>,
}

impl std::fmt::Debug for Cells<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cells")
            .field("starts", &self.starts)
            .finish_non_exhaustive()
    }
}

/// What a configuration states of every display: the depth
/// `display-depth` gives them all, where it gives one other than color,
/// the density sizes convert at, and its `font-size` in points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stated {
    depth: Option<Depth>,
    dpi: u32,
    points: Option<u32>,
}

impl Default for Stated {
    /// What a configuration that states none of it gives: no depth, the
    /// assumed density, and the automatic size.
    fn default() -> Stated {
        Stated {
            depth: None,
            dpi: DPI,
            points: None,
        }
    }
}

impl Stated {
    /// What `config` states, with the `font-size` a start reads from it
    /// ([`crate::head::configured_size`]).
    fn of(config: &Config) -> Stated {
        let depth = match config.text(&keys::DISPLAY_DEPTH) {
            Some("1") => Some(Depth::One),
            Some("gray4" | "gray16") => Some(Depth::Gray),
            _ => None,
        };
        let dpi = config
            .number(&keys::DISPLAY_DPI)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|&n| n > 0)
            .unwrap_or(DPI);
        Stated {
            depth,
            dpi,
            points: crate::head::configured_size(config).0,
        }
    }
}

type Look<'a> = (
    &'a Path,
    &'a vtium_settings::Look,
    &'a [vtium_settings::Head],
);

/// Check each height once, even when several display groups use the
/// same look. A look that no group uses keeps its own density.
fn heights(look: Option<Look<'_>>, points: u32, dpi: u32) -> Vec<u32> {
    let pixels = |d| font::points_to_pixels(points, f64::from(d));
    let mut heights = Vec::new();
    if let Some((_, look, heads)) = look {
        for head in heads.iter().filter(|h| h.look == look.name) {
            let density = head
                .settings
                .iter()
                .find(|s| s.key.name == keys::DISPLAY_DPI.name)
                .and_then(|s| s.value.parse().ok())
                .unwrap_or(dpi);
            let height = pixels(density);
            if !heights.contains(&height) {
                heights.push(height);
            }
        }
    }
    if heights.is_empty() {
        heights.push(pixels(dpi));
    }
    heights
}

/// The rule checker's findings on the font set `frit`, with its layers in
/// place, that the look `look` of the file at its path draws, or the top
/// level where `look` is `None`, on the machine `settings` describes.
pub(crate) fn findings(
    look: Option<Look<'_>>,
    frit: &helper::FritText,
    settings: &Settings<'_>,
) -> Vec<Finding> {
    let stated = match (settings.config, look) {
        (None, _) => Stated::default(),
        (Some(top), None) => Stated::of(top),
        (Some(top), Some((path, look, _))) => Stated::of(&top.for_head(path, &look.settings).0),
    };
    let emoji = stated
        .depth
        .and_then(|_| font::emoji_layer(settings.frits, &frit.text, &settings.trust));
    let cell = font::frit_cell(&frit.text)
        .ok()
        .flatten()
        .map(|c| (c.width, c.height));
    let mut facts = Facts {
        look: look.map(|(_, l, _)| l.name.as_str()),
        frit: Some(Frit {
            name: &frit.name,
            text: &frit.text,
            cell,
            emoji: emoji.as_deref(),
        }),
        helper: settings.cells.is_none_or(|c| c.starts),
        display: stated.depth.map(|depth| Display {
            name: None,
            depth,
            size: None,
            turned: false,
        }),
        cell,
        size: None,
    };
    let Some(points) = stated.points else {
        return rules::check(&facts);
    };
    let mut found = Vec::new();
    for pixels in heights(look, points, stated.dpi) {
        facts.size = Some(Size {
            points,
            pixels,
            supplied: supplied(settings.cells.map(|c| c.ask), frit, pixels),
        });
        for finding in rules::check(&facts) {
            if !found.contains(&finding) {
                found.push(finding);
            }
        }
    }
    found
}

/// The rule checker's findings on the font set the top level's
/// `font-name` names, at the top level's `font-size`, as check-config
/// prints them; none when `font-name` names no font set or its font set
/// cannot be read, which [`super::frits`] reports.
pub(super) fn font_name(config: &Config, settings: &Settings<'_>) -> Vec<String> {
    let Some((_, found)) = super::frits::named_frit(config, settings.frits, &settings.draft) else {
        return Vec::new();
    };
    match helper::FritText::read_noting(&found.file, settings.frits, &settings.trust) {
        Ok((frit, _)) => texts(findings(None, &frit, settings)),
        Err(_) => Vec::new(),
    }
}

/// What the fonts of `frit` supply at `pixels`, as the font helper `ask`
/// answers: an outline font any size, a bitmap font the height of the
/// strike it draws there, and nothing below its shortest strike. Where
/// nobody is asked, or the font helper does not answer, check-config
/// cannot tell, and finds nothing.
fn supplied(ask: Option<AskCell<'_>>, frit: &helper::FritText, pixels: u32) -> Supplied {
    match ask.map(|ask| ask(frit, pixels)) {
        Some(Ok(Ok(helper::OwnCell::Bitmap(cell)))) => Supplied::Height(cell.height),
        Some(Ok(Err(no))) if no.from_frit => Supplied::Nothing,
        _ => Supplied::Any,
    }
}

/// The words of `findings`, in the table's order.
pub(super) fn texts(findings: Vec<Finding>) -> Vec<String> {
    findings.into_iter().map(|f| f.text).collect()
}
