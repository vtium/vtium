//! What each screen verifies, and why it narrows its test configurations.
//!
//! Each screen traces to the requirements it verifies: rows of ADR-1000's
//! tables, such as `sgr.strike` or `DEC-1049`, and numbered decisions of
//! the records, such as `ADR-1310 D10`, the ids tier 1's covers tags
//! name. A screen whose requirement is not found is an orphan, stated as
//! one. A screen draws in one test configuration of its own: its display,
//! its font and its size. Where it narrows one of them from the default,
//! unifont's 8x16 cells on a color display sized to a grid of at most 40
//! by 25 cells, it states why. Where the GPU path does not draw a screen
//! yet, [`gpu_waits`] gives the reason, and a screen only the GPU path
//! draws says why in its [`GpuOnly`] kind.
//! `screens::traces` holds each screen's requirement and reasons, which
//! the screen reads by its name ([`Screen::requirement`],
//! [`Screen::narrowing`]); [`check`] refuses a screen
//! that states neither, a reason for an axis the screen does not narrow,
//! a narrowed axis with no reason, and an id that names no row or
//! decision, and names the orphans.
//!
//! References:
//! - ADR-1503 D11: each test case traces to a requirement, a check reports an orphan test, and a test case runs in every test configuration unless it states a reason.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use vtium_render::{Depth, Orientation, Placement};

use crate::draw::{FontKind, Screen};
use crate::screens::{Case, GpuOnly, traces};

/// The requirements a screen verifies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Requirement {
    /// No row of `screens::traces` names the screen, which [`check`]
    /// refuses.
    Unstated,
    /// An orphan test: the screen's comments, name and records name no
    /// requirement.
    Orphan,
    /// The ids of the rows of ADR-1000's tables and of the numbered
    /// decisions the screen verifies, as tier 1's covers tags name rows:
    /// `sgr.strike`, `DEC-1049`, `ADR-1310 D10`.
    Verifies(&'static [&'static str]),
}

/// Why a screen draws in a test configuration of its own, an axis at a
/// time; `None` where it keeps the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Narrowing {
    /// Why the screen draws on a display of its own: a size in pixels set
    /// apart from its grid's, turned, or 1-bit.
    pub display: Option<&'static str>,
    /// Why the screen draws in a font other than unifont at 16 pixels.
    pub font: Option<&'static str>,
    /// Why the screen's grid is wider than 40 columns or taller than 25
    /// rows.
    pub size: Option<&'static str>,
}

impl Narrowing {
    /// Every axis at its default.
    pub const NONE: Narrowing = Narrowing {
        display: None,
        font: None,
        size: None,
    };
}

/// An axis of the test configurations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Display,
    Font,
    Size,
}

impl Axis {
    fn name(self) -> &'static str {
        match self {
            Axis::Display => "display",
            Axis::Font => "font",
            Axis::Size => "size",
        }
    }
}

/// The widest and tallest grid a screen draws at without a reason.
const COLS: usize = 40;
const ROWS: usize = 25;

/// Each axis, whether `screen` narrows it, and the reason it states.
fn axes(screen: &Screen) -> [(Axis, bool, Option<&'static str>); 3] {
    let n = screen.narrowing();
    [
        (
            Axis::Display,
            screen.display.is_some()
                || screen.orientation != Orientation::Normal
                || screen.depth != Depth::Color,
            n.display,
        ),
        (Axis::Font, screen.font != FontKind::Unifont, n.font),
        (Axis::Size, screen.cols > COLS || screen.rows > ROWS, n.size),
    ]
}

/// Why the GPU path does not draw `screen` yet, or `None` when it does.
pub fn gpu_waits(screen: &Screen) -> Option<&'static str> {
    if screen.depth == Depth::One {
        return Some("a 1-bit display waits for present's depth reduction (ADR-1301)");
    }
    // the CPU path draws the rows of history above a grid placed at the
    // bottom into the spare lines, and the GPU path still draws the
    // border's color there; a centred grid draws no row of history
    if screen.scrollback > 0 && screen.placement != Placement::Centred {
        return Some(
            "the GPU path waits for the rows of history above the screen in the spare lines (ADR-1310 D10)",
        );
    }
    None
}

/// The ids a requirement may name: the rows of ADR-1000's tables and the
/// numbered decisions of the records under `docs/architecture`.
struct Known {
    rows: BTreeSet<String>,
    decisions: BTreeMap<String, BTreeSet<String>>,
}

impl Known {
    fn read(root: &Path) -> Result<Known, String> {
        let term = root.join("docs/architecture/term");
        let mut rows = BTreeSet::new();
        for table in ["ADR-1000-modes.tsv", "ADR-1000-features.tsv"] {
            let path = term.join(table);
            let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            rows.extend(
                text.lines()
                    .skip(1)
                    .filter_map(|l| l.split('\t').next())
                    .filter(|id| !id.is_empty())
                    .map(str::to_owned),
            );
        }
        let mut decisions = BTreeMap::new();
        let records = root.join("docs/architecture");
        let domains = fs::read_dir(&records).map_err(|e| format!("{}: {e}", records.display()))?;
        for domain in domains {
            let dir = domain
                .map_err(|e| format!("{}: {e}", records.display()))?
                .path();
            let Ok(files) = fs::read_dir(&dir) else {
                continue;
            };
            for file in files {
                let path = file.map_err(|e| format!("{}: {e}", dir.display()))?.path();
                let Some(stem) = path.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                if !(stem.starts_with("ADR-") && stem.ends_with(".md")) {
                    continue;
                }
                let number = stem[4..].split('-').next().unwrap_or_default();
                let text =
                    fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                let heads = text
                    .lines()
                    .filter_map(|l| l.strip_prefix("### "))
                    // Decision headings use both `D1: Title` and `D1. Title`.
                    .map(|l| l.split_once(". ").map_or(l, |(head, _)| head))
                    .filter_map(|l| l.split(':').next())
                    .filter(|d| d.starts_with('D') && d[1..].parse::<u32>().is_ok())
                    .map(str::to_owned)
                    .collect();
                decisions.insert(format!("ADR-{number}"), heads);
            }
        }
        Ok(Known { rows, decisions })
    }

    /// Why `id` names no row or decision, or `None` when it names one.
    fn refuses(&self, id: &str) -> Option<String> {
        if self.rows.contains(id) {
            return None;
        }
        let Some((record, decision)) = id.split_once(' ') else {
            return Some(format!("`{id}` is no row of ADR-1000's tables"));
        };
        match self.decisions.get(record) {
            None => Some(format!("`{id}` names {record}, which no record is")),
            Some(heads) if !heads.contains(decision) => {
                Some(format!("`{id}`: {record} has no decision {decision}"))
            }
            Some(_) => None,
        }
    }
}

/// Checks every screen of `cases` and `gpu_only` against the records at
/// `root`, and gives the names of the orphans, or every refusal.
pub fn check(
    root: &Path,
    cases: &[Case],
    gpu_only: &[GpuOnly],
) -> Result<Vec<&'static str>, Vec<String>> {
    let known = Known::read(root).map_err(|e| vec![e])?;
    let screens: Vec<&Screen> = cases
        .iter()
        .map(|c| &c.screen)
        .chain(gpu_only.iter().map(|c| &c.screen))
        .collect();
    let mut errors = Vec::new();
    let mut orphans = Vec::new();
    for s in &screens {
        match s.requirement() {
            Requirement::Unstated => errors.push(format!(
                "{} states no requirement: give it a row in src/screens/traces.rs, an orphan's included",
                s.name
            )),
            Requirement::Orphan => orphans.push(s.name),
            Requirement::Verifies([]) => errors.push(format!(
                "{} verifies an empty list: write an orphan as Requirement::Orphan",
                s.name
            )),
            Requirement::Verifies(ids) => {
                errors.extend(ids.iter().filter_map(|id| known.refuses(id)).map(|e| format!("{}: {e}", s.name)));
            }
        }
        for (axis, narrows, why) in axes(s) {
            match (narrows, why) {
                (true, None) => errors.push(format!(
                    "{} narrows its {} and states no reason",
                    s.name,
                    axis.name()
                )),
                (false, Some(_)) => errors.push(format!(
                    "{} states a reason for its {}, which it does not narrow",
                    s.name,
                    axis.name()
                )),
                (_, Some(why)) if why.trim().is_empty() => errors.push(format!(
                    "{} states an empty reason for its {}",
                    s.name,
                    axis.name()
                )),
                _ => {}
            }
        }
    }
    let names: BTreeSet<&str> = screens.iter().map(|s| s.name).collect();
    errors.extend(
        traces::names()
            .filter(|n| !names.contains(n))
            .map(|n| format!("src/screens/traces.rs: {n} names no screen")),
    );
    if errors.is_empty() {
        Ok(orphans)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::Known;

    #[test]
    fn an_id_names_a_row_of_adr_1000_or_a_numbered_decision() {
        let known = Known::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        for id in [
            "sgr.strike",
            "DEC-1049",
            "ADR-1310 D10",
            "ADR-1004 D14",
            "ADR-1011 D1",
        ] {
            assert_eq!(known.refuses(id), None, "{id}");
        }
        for (id, why) in [
            (
                "sgr.strikethrough",
                "`sgr.strikethrough` is no row of ADR-1000's tables",
            ),
            (
                "ADR-1310 D99",
                "`ADR-1310 D99`: ADR-1310 has no decision D99",
            ),
            ("ADR-1310", "`ADR-1310` is no row of ADR-1000's tables"),
            // a record number no record has, split so the citation check
            // does not read it as a citation
            (
                concat!("ADR", "-9999 D1"),
                concat!("`ADR", "-9999 D1` names ADR", "-9999, which no record is"),
            ),
        ] {
            assert_eq!(known.refuses(id).as_deref(), Some(why), "{id}");
        }
    }
}
