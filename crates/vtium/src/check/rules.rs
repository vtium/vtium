//! What check-config finds of each font set a look draws, by the rule
//! checker's table.
//!
//! check-config gathers what it knows of the machine without opening a
//! display: the depth `display-depth` states for every display, whether
//! the font helper starts, the density `display-dpi` states, else 96 DPI,
//! and the sizes the font helper says the font set draws at. It hands
//! them to [`vtium_settings::rules::check`], the table vtium also logs its
//! findings by, so a file checked here and a console that draws it find
//! the same things. A warning counts against the file, as the other
//! warnings on a font set do, and a note does not.
//!
//! References:
//! - ADR-1301 D8: `vtium check-config` prints the rule checker's findings without starting a session.
//! - ADR-1205 D7: check-config warns when a look's fonts cannot supply its `font-size`.

use vtium_settings::rules::{self, Depth, Display, Facts, Finding, Frit, Severity, Size, Supplied};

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

/// What the configuration states of every display: the depth
/// `display-depth` gives them all, where it gives one other than color,
/// the density sizes convert at, and the top level's `font-size` in
/// points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stated {
    pub depth: Option<Depth>,
    pub dpi: u32,
    pub points: Option<u32>,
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
    /// What `config` states.
    pub fn of(config: &Config) -> Stated {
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

/// The rule checker's findings on the font set `frit`, with its layers in
/// place, that the look `look` draws, or the top level where `look` is
/// `None`, at `points`, its `font-size`, on the machine `settings`
/// describes.
pub(crate) fn findings(
    look: Option<&str>,
    frit: &helper::FritText,
    points: Option<u32>,
    settings: &Settings<'_>,
) -> Vec<Finding> {
    let stated = settings.stated;
    let emoji = stated
        .depth
        .and_then(|_| font::emoji_layer(settings.frits, &frit.text, &settings.trust));
    let cell = font::frit_cell(&frit.text)
        .ok()
        .flatten()
        .map(|c| (c.width, c.height));
    let size = points.map(|points| {
        let pixels = font::points_to_pixels(points, f64::from(stated.dpi));
        Size {
            points,
            pixels,
            supplied: supplied(settings.cells.map(|c| c.ask), frit, pixels),
        }
    });
    rules::check(&Facts {
        look,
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
        size,
    })
}

/// The rule checker's findings on the font set the top level's
/// `font-name` names, at the top level's `font-size`, split as
/// [`by_severity`] splits them; none when `font-name` names no font set or
/// its font set cannot be read, which [`super::frits`] reports.
pub(super) fn font_name(config: &Config, settings: &Settings<'_>) -> (Vec<String>, Vec<String>) {
    let Some((_, found)) = super::frits::named_frit(config, settings.frits, &settings.draft) else {
        return (Vec::new(), Vec::new());
    };
    match helper::FritText::read_noting(&found.file, settings.frits, &settings.trust) {
        Ok((frit, _)) => by_severity(findings(None, &frit, settings.stated.points, settings)),
        Err(_) => (Vec::new(), Vec::new()),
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

/// `findings` split into the warnings, which count against the file, and
/// the notes, which do not.
pub(super) fn by_severity(findings: Vec<Finding>) -> (Vec<String>, Vec<String>) {
    let (warnings, notes): (Vec<Finding>, Vec<Finding>) = findings
        .into_iter()
        .partition(|f| f.rule.severity == Severity::Warning);
    (
        warnings.into_iter().map(|f| f.text).collect(),
        notes.into_iter().map(|f| f.text).collect(),
    )
}
