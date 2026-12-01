//! What the heads start from: the frits the heads share, the flow the
//! start runs for vtium.conf's sections, and the head each display joins
//! by the first rule that places it.
//!
//! References:
//! - ADR-1401 D1: one frit shared by every head that draws it.
//! - ADR-1401 D3: the rules that place a display in a head.
//! - ADR-1401 D7 and ADR-1403 D3: the outcome of vtium.conf's sections and the rules it runs.

use std::collections::BTreeMap;

use vtium_settings::{By, Place};

use crate::font::Chosen;

use super::{Head, PANIC_ERRORS_MAX, vt};

/// One frit in use, shared by every head that draws it (ADR-1401 D1):
/// one glyph helper for each frit, started on the first need (ADR-1301
/// D2), the store its glyphs go into, the cells it was asked for, and its
/// fonts' own cell once asked.
pub(crate) struct Frit {
    pub(crate) frit: crate::helper::FritText,
    pub(crate) generated: crate::deferred::Shared,
    pub(crate) helper: Option<crate::helper::Helper>,
    /// The helper cannot start: logged once, and the built-in font draws.
    pub(crate) refused: bool,
    /// The cells whose glyphs the helper was asked for, over every head
    /// drawing the frit.
    pub(crate) asked: Vec<vtium_font::spacing::SpacedCell>,
    /// The helper's answer to each cell query, or why there was none, by
    /// the height asked at.
    pub(crate) own: BTreeMap<u32, Result<crate::helper::OwnCell, crate::helper::NoCell>>,
}

impl Frit {
    /// The answer that holds at `height` for a frit whose text guesses it
    /// is `outline`, by what the console knows of it now. The answers, and
    /// not the guess, say which kind the frit is: one outline cell held at
    /// any height makes it an outline frit. A bitmap first source's own
    /// cell holds at every height. So does a failure to answer a bitmap
    /// frit's query, since a bitmap frit asks, and may wait, only at its
    /// first frame and at an OSC 50 switch (ADR-1200 D17): a refusal that
    /// came in time holds before a query that had no answer in time. An
    /// outline frit's answer holds at the height it was asked at alone.
    pub(crate) fn answer_at(
        &self,
        height: u32,
        outline: bool,
    ) -> Option<Result<crate::helper::OwnCell, crate::helper::NoCell>> {
        let outline = outline
            || self
                .own
                .values()
                .any(|a| matches!(a, Ok(crate::helper::OwnCell::Outline(_))));
        let failed = |late: bool| {
            self.own
                .values()
                .find(move |a| a.as_ref().is_err_and(|no| no.late == late))
        };
        let bitmap = self
            .own
            .values()
            .find(|a| matches!(a, Ok(crate::helper::OwnCell::Bitmap(_))));
        let any = (!outline)
            .then(|| failed(false).or_else(|| failed(true)))
            .flatten();
        bitmap.or(any).or_else(|| self.own.get(&height)).cloned()
    }
}

impl Head {
    /// The name of the frit the head draws, a frit's as it was given.
    pub(crate) fn frit(&self) -> Option<&str> {
        match &self.font {
            Some(Chosen::Frit { name, .. }) => Some(name),
            _ => None,
        }
    }
}

/// What the start runs for vtium.conf's sections, the flow (ADR-1401 D7,
/// ADR-1403 D3): the outcome their three levels resolve to, and the rules
/// that outcome runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub outcome: vtium_settings::Outcome,
    /// The file's own rules, what survives of them, the compiled-in
    /// configuration, or, for a run of nothing, no rule under the closed
    /// policy, so no input is delivered and the display guard lights the
    /// boot display for the notice alone.
    pub rules: vtium_settings::Config,
    /// The panic screen's report, for a broken closed file (ADR-1401 D7).
    pub(crate) report: Option<vtium_render::NoticeReport>,
    /// The VT vtium runs on, whose heads it builds (ADR-1401 D2): `None`
    /// without a kernel VT, where every head runs.
    pub(crate) vt: Option<u16>,
    /// What vtium found reading the file: trusted with its policy and its
    /// errors, missing, untrusted or unreadable.
    read: vtium_settings::Read,
    /// The file's bytes, where vtium read it; empty otherwise.
    pub(crate) bytes: Vec<u8>,
}

impl Start {
    /// The start of a trusted vtium.conf at `path` whose bytes are
    /// `bytes`: each error, warning and note of its sections logged with
    /// its line. A file with no flow, one with no section and no policy
    /// line, runs the compiled-in flow, as a missing file does.
    pub fn trusted(path: &std::path::Path, bytes: &[u8]) -> Start {
        use vtium_settings::at;
        let Some(reading) = vtium_settings::sections(bytes) else {
            return Start {
                bytes: bytes.to_vec(),
                ..Start::of(
                    &vtium_settings::Read::Missing,
                    vtium_settings::Config::builtin(),
                )
            };
        };
        for e in &reading.errors.errors {
            log::error!("{}", at(path, e.line(), e));
        }
        if reading.errors.more > 0 {
            let more = crate::notice::more_errors(reading.errors.more);
            log::error!("{}", at(path, None, more));
        }
        for w in &reading.parsed.warnings {
            log::warn!("{}", at(path, Some(w.line()), w));
        }
        for n in &reading.parsed.notes {
            log::info!("{}", at(path, Some(n.line()), n));
        }
        let read = vtium_settings::Read::Trusted(reading.trusted());
        let mut start = Start {
            bytes: bytes.to_vec(),
            ..Start::of(&read, reading.parsed.config)
        };
        if start.outcome.line == Some(vtium_settings::Line::ClosedOff) {
            // a policy line vtium cannot read is why the file is closed and
            // broken, so its error comes first, then the rest in their order
            let unreadable = |e: &&vtium_settings::Error| {
                matches!(e.problem, vtium_settings::Problem::UnreadablePolicy(_))
            };
            let errors = &reading.errors.errors;
            let first: Vec<String> = errors
                .iter()
                .filter(unreadable)
                .chain(errors.iter().filter(|e| !unreadable(e)))
                .take(PANIC_ERRORS_MAX)
                .map(|e| at(path, e.line(), e).to_string())
                .collect();
            let more = errors
                .len()
                .saturating_sub(first.len())
                .saturating_add(reading.errors.more);
            start.report = Some(crate::notice::panic(path, first, more));
        }
        start
    }

    /// The start on the path `read`, `file` being what survives of a
    /// trusted file.
    fn of(read: &vtium_settings::Read, file: vtium_settings::Config) -> Start {
        use vtium_settings::Runs;
        let outcome = vtium_settings::resolve(read);
        let rules = match outcome.runs {
            Runs::File | Runs::NoHead | Runs::Survivors => file,
            Runs::Builtin => vtium_settings::Config::builtin(),
            Runs::Off => vtium_settings::Config {
                policy: vtium_settings::Policy::Closed,
                survivors: true,
                ..vtium_settings::Config::default()
            },
        };
        Start {
            outcome,
            rules,
            report: None,
            vt: None,
            read: *read,
            bytes: Vec::new(),
        }
    }

    /// The start on VT `vt`, which builds the heads that run there
    /// (ADR-1401 D2): `None` without a kernel VT, where every head runs.
    #[must_use]
    pub fn on_vt(self, vt: Option<u16>) -> Start {
        Start { vt, ..self }
    }

    /// What vtium found reading the file, which a reload judges by.
    pub fn read(&self) -> vtium_settings::Read {
        self.read
    }

    /// The VT the start builds the heads of, `None` for every head.
    pub fn vt(&self) -> Option<u16> {
        self.vt
    }

    /// The console line the start shows, from the catalog: `None` for a
    /// silent start.
    pub fn line(&self) -> Option<&'static str> {
        self.outcome.line.map(vtium_settings::Line::text)
    }

    /// The notice the start shows: its console line and the next step,
    /// or for a broken closed file the panic screen's report, `None` for a
    /// silent start.
    pub fn notice(&self) -> Option<String> {
        self.report
            .as_ref()
            .map(vtium_render::NoticeReport::text)
            .or_else(|| self.outcome.line.map(outcome_notice))
    }

    /// The panic screen's report, for a broken closed file (ADR-1401 D7).
    pub fn report(&self) -> Option<&vtium_render::NoticeReport> {
        self.report.as_ref()
    }
}

/// The notice of an outcome's console line `line` (ADR-1401 D7): the line
/// as the catalog words it, then what to do next about the installed
/// vtium.conf.
pub fn outcome_notice(line: vtium_settings::Line) -> String {
    let next = line.next(std::path::Path::new(vtium_settings::CONF_FILE));
    format!("{}\n{next}", line.text())
}

/// The flow the start runs (ADR-1401 D3, D7; ADR-1403 D3): vtium.conf's
/// sections as [`crate::config::load`] found the file at `path`, resolved
/// at their three levels. A missing file, and one with no flow, runs the
/// compiled-in flow, silently; a file that fails the ownership check, or
/// that cannot be read as a file, is never read and runs the shipped
/// rules, `load` having reported why; a trusted file runs what its policy
/// and its errors leave ([`vtium_settings::resolve`]). Each error is
/// logged with its line, and the file is never written.
pub fn rules(path: &std::path::Path, file: &crate::config::File) -> Start {
    use crate::config::File;
    use vtium_settings::Read;
    let builtin = vtium_settings::Config::builtin;
    match file {
        File::Missing => Start::of(&Read::Missing, builtin()),
        File::Read(bytes) => Start::trusted(path, bytes),
        File::Untrusted(_) => Start::of(&Read::Untrusted, builtin()),
        File::Inaccessible => Start::of(&Read::Inaccessible, builtin()),
    }
}

/// The head a display joins on the VT of `heads`: the one the first rule
/// that places `display` there names (ADR-1401 D3), by its index among the
/// heads vtium built. A display a rule sends `off`, one that stays with a
/// head on another VT, and one that no rule claims join none: the error is
/// the display's log line. For a display no rule claims, the line carries
/// the rule that would give it the first head of this VT, ready to paste,
/// or, when no head runs here, says to declare one first and writes the
/// rule for it.
pub(crate) fn place_display(
    rules: &vtium_settings::Config,
    heads: &vt::VtHeads,
    display: &vtium_settings::Identity,
) -> Result<usize, String> {
    let placed = heads.walk(rules, display);
    let name = display.connector.as_deref().unwrap_or("?").escape_debug();
    if let Some(h) = heads.head(placed.place) {
        return Ok(h);
    }
    match (placed.place, placed.by) {
        (Place::Elsewhere(other), By::Rule(line)) => {
            let other = rules.heads.get(other).map_or("?", |h| h.name.as_str());
            let vt = heads
                .vt()
                .map_or_else(String::new, |vt| format!(" on VT {vt}"));
            Err(format!(
                "display {name} stays dark{vt}: the rule on line {line} of vtium.conf gives it to head {other}, which runs on other VTs"
            ))
        }
        (_, By::Rule(line)) => Err(format!(
            "display {name} stays off: the rule on line {line} of vtium.conf sends it to off"
        )),
        _ => {
            let unclaimed = format!("display {name} stays off: no rule in vtium.conf matches it");
            // with no head declared, the rule is written for the head the
            // person declares first, NAME standing for its name
            let first = heads
                .place(0)
                .and_then(|p| match p {
                    Place::Head(i) => rules.heads.get(i),
                    _ => None,
                })
                .map(|h| h.name.as_str());
            let Some(rule) = vtium_settings::rule_for(display, first.unwrap_or("NAME")) else {
                return Err(format!(
                    "{unclaimed}. {}",
                    vtium_devices::why_unnamed(
                        display,
                        vtium_devices::udev_daemon_runs(std::path::Path::new(
                            vtium_devices::UDEV_CONTROL,
                        ))
                    )
                ));
            };
            Err(match first {
                Some(_) => format!("{unclaimed}; add the rule `{rule}` to give it a head"),
                None if !rules.heads.is_empty() => format!(
                    "{unclaimed}, and no head of vtium.conf runs on this VT to give it. Name this VT in a head's `vt` key first, then add the rule `{rule}`."
                ),
                None => format!(
                    "{unclaimed}, and vtium.conf declares no head to give it. Declare a head first with a `[head NAME]` section, then add the rule `{rule}`."
                ),
            })
        }
    }
}
