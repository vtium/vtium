//! The run: each screen drawn and judged against its baseline in
//! `baselines/`, and the report.
//!
//! Every row of `pending.tsv` is a case that no screen draws yet, with the
//! issue that owes it. A baseline that no screen draws is `missing`. A
//! difference from a baseline past its sidecar's tolerance is a failure.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::compare::{self, Verdict};
use crate::draw;
use crate::ppm::{self, Image};
use crate::report::{self, CaseReport, Status};
use crate::screens::{Case, GpuOnly};
use crate::tol::Tolerance;

/// The non-comment lines of a TSV, numbered from 1, split at tabs.
fn rows(text: &str) -> impl Iterator<Item = (usize, Vec<&str>)> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|(i, l)| (i + 1, l.split('\t').collect()))
}

/// A screen that tier 2 owes and that no screen draws yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub baseline: String,
    pub issue: String,
    pub why: String,
}

/// Reads `pending.tsv`: `BASELINE ISSUE WHY` a line.
pub fn pending(text: &str) -> Result<Vec<Pending>, String> {
    let mut seen = BTreeSet::new();
    rows(text)
        .map(|(n, f)| match f[..] {
            [baseline, issue, why] if issue.starts_with("vtium/vtium#") => {
                if !seen.insert(baseline) {
                    return Err(format!("pending.tsv:{n}: {baseline} is listed twice"));
                }
                Ok(Pending {
                    baseline: baseline.to_owned(),
                    issue: issue.to_owned(),
                    why: why.to_owned(),
                })
            }
            _ => Err(format!(
                "pending.tsv:{n}: want BASELINE, ISSUE (vtium/vtium#N) and WHY"
            )),
        })
        .collect()
}

/// Reads `unapproved.tsv`: `NAME WHY` a line, each a baseline of vtium's
/// the operator has not reviewed.
pub fn unapproved(text: &str) -> Result<Vec<String>, String> {
    let mut seen = BTreeSet::new();
    rows(text)
        .map(|(n, f)| match f[..] {
            [name, why] if !why.trim().is_empty() => {
                if !seen.insert(name) {
                    return Err(format!("unapproved.tsv:{n}: {name} is listed twice"));
                }
                Ok(name.to_owned())
            }
            _ => Err(format!("unapproved.tsv:{n}: want NAME and WHY")),
        })
        .collect()
}

/// What a run reads besides the baselines.
#[derive(Clone, Debug)]
pub struct Lists {
    pub pending: Vec<Pending>,
    pub unapproved: Vec<String>,
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Reads the lists of the tool at `root`'s `tools/tier2`.
pub fn load(root: &Path) -> Result<Lists, String> {
    let tool = root.join("tools/tier2");
    Ok(Lists {
        pending: pending(&read(&tool.join("pending.tsv"))?)?,
        unapproved: unapproved(&read(&tool.join("unapproved.tsv"))?)?,
    })
}

/// The names of the `.ppm` files in `dir`.
fn baselines_in(dir: &Path) -> Result<BTreeSet<String>, String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut out = BTreeSet::new();
    for e in entries {
        let path = e.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if path.extension().is_some_and(|x| x == "ppm")
            && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
        {
            out.insert(stem.to_owned());
        }
    }
    Ok(out)
}

/// The report's case for each of `cases`, which the run could not draw,
/// as not run with the reason `why`: no GPU path built, or no GL to draw
/// on. A case not run never counts as a pass.
pub fn not_run(cases: &[GpuOnly], why: &str) -> Vec<CaseReport> {
    cases
        .iter()
        .flat_map(|c| {
            crate::screens::gpu_only_names(c).into_iter().map(|name| {
                let mut r = CaseReport::new(&name, Status::NotRun);
                r.description = Some(c.screen.desc.to_owned());
                r.note = Some(format!("not run: {why}"));
                r
            })
        })
        .collect()
}

/// What a run reads and where it writes.
pub struct Run<'a> {
    /// The screens, `screens::CASES` but in the runner's tests.
    pub cases: &'a [Case],
    /// The screens only the GPU path draws, `screens::GPU_ONLY` but in the
    /// runner's tests. The run lists their names with the others' and
    /// knows their baselines; the GPU path judges them (`crate::gpu`).
    pub gpu_only: &'a [GpuOnly],
    /// The baselines, `tools/tier2/baselines`.
    pub baselines: &'a Path,
    pub pending: &'a [Pending],
    /// vtium's baselines the operator has not reviewed.
    pub unapproved: &'a [String],
    /// Where `actual/` and `diff/` go.
    pub out: &'a Path,
    /// What report paths are relative to.
    pub root: &'a Path,
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).display().to_string()
}

impl Run<'_> {
    /// Whether a screen of either kind is named `name`.
    fn draws(&self, name: &str) -> bool {
        self.cases.iter().any(|c| c.screen.name == name)
            || self.gpu_only.iter().any(|c| c.screen.name == name)
    }

    /// Checks the lists against the baselines, before any case runs.
    pub fn check_lists(&self) -> Result<(), String> {
        let baselines = baselines_in(self.baselines)?;
        let mut names = BTreeSet::new();
        let screens = self
            .cases
            .iter()
            .map(|c| c.screen.name)
            .chain(self.gpu_only.iter().map(|c| c.screen.name));
        for name in screens {
            if !names.insert(name) {
                return Err(format!("two screens are named {name}"));
            }
        }
        // a baseline that judges nothing would read as reviewed; a missing
        // one is the case's own `missing`
        for c in self.gpu_only {
            if baselines.contains(c.screen.name) && !c.judge.by_baseline() {
                return Err(format!(
                    "{} is judged {}, and baselines/ holds a baseline of its name",
                    c.screen.name,
                    c.judge.name()
                ));
            }
        }
        for p in self.pending {
            if self.draws(&p.baseline) {
                return Err(format!(
                    "pending.tsv lists {}, which a screen draws",
                    p.baseline
                ));
            }
            if baselines.contains(&p.baseline) {
                return Err(format!(
                    "pending.tsv lists {}, which has a baseline: a screen draws it, or the baseline goes",
                    p.baseline
                ));
            }
        }
        for p in self.unapproved {
            if !self.draws(p) {
                return Err(format!("unapproved.tsv lists {p}, which no screen draws"));
            }
        }
        Ok(())
    }

    /// Draws and judges every case, writing the images; returns the cases'
    /// reports.
    pub fn cases(&self) -> Result<Vec<CaseReport>, String> {
        let actual_dir = self.out.join("actual");
        let diff_dir = self.out.join("diff");
        for d in [&actual_dir, &diff_dir] {
            if d.exists() {
                fs::remove_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
            }
            fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        // Each screen draws and is judged on its own, so the screens are
        // spread over the machine's cores; the reports keep the cases'
        // order, and the first error in that order stops the run as it
        // would on one thread.
        let mut out = Vec::new();
        for r in self.each_case(&actual_dir, &diff_dir) {
            out.push(r?);
        }
        // the screens tier 2 owes, and baselines no screen draws
        let mut pending = self.pending.to_vec();
        pending.sort_by(|a, b| a.baseline.cmp(&b.baseline));
        for p in pending {
            let mut r = CaseReport::new(&p.baseline, Status::Pending);
            r.note = Some(format!("{}: {}", p.issue, p.why));
            out.push(r);
        }
        for name in baselines_in(self.baselines)? {
            if !self.draws(&name) {
                let mut r = CaseReport::new(&name, Status::Missing);
                r.baseline = Some(rel(self.root, &self.baselines.join(format!("{name}.ppm"))));
                r.note = Some("a baseline that no screen draws".to_owned());
                out.push(r);
            }
        }
        Ok(out)
    }

    /// Draws and judges each case on up to as many threads as the machine
    /// has cores, and returns the results in the cases' order.
    fn each_case(&self, actual_dir: &Path, diff_dir: &Path) -> Vec<Result<CaseReport, String>> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let threads = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .clamp(1, self.cases.len().max(1));
        let next = AtomicUsize::new(0);
        let mut done: Vec<(usize, Result<CaseReport, String>)> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    scope.spawn(|| {
                        let mut mine = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(case) = self.cases.get(i) else {
                                return mine;
                            };
                            mine.push((i, self.one_case(case, actual_dir, diff_dir)));
                        }
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().expect("a tier 2 drawing thread"))
                .collect()
        });
        done.sort_by_key(|(i, _)| *i);
        done.into_iter().map(|(_, r)| r).collect()
    }

    /// Draws one case, writes its drawing, and judges it against its
    /// baseline.
    fn one_case(
        &self,
        case: &Case,
        actual_dir: &Path,
        diff_dir: &Path,
    ) -> Result<CaseReport, String> {
        let s = &case.screen;
        let mut r = CaseReport::new(s.name, Status::Error);
        r.description = Some(s.desc.to_owned());
        let baseline = self.baselines.join(format!("{}.ppm", s.name));
        r.baseline = Some(rel(self.root, &baseline));
        let actual = actual_dir.join(format!("{}.ppm", s.name));
        match draw::draw(s) {
            Ok(img) => {
                write(&actual, &img.to_ppm())?;
                write(
                    &actual_dir.join(format!("{}.txt", s.name)),
                    format!("{}\n", s.desc).as_bytes(),
                )?;
                r.actual = Some(rel(self.root, &actual));
                if baseline.exists() {
                    self.judge(&mut r, &baseline, &img, diff_dir);
                } else {
                    r.status = Status::Missing;
                    r.note = Some("no baseline".to_owned());
                }
            }
            Err(e) => r.note = Some(format!("not drawn: {e}")),
        }
        Ok(r)
    }

    /// Judges `img` against the baseline at `baseline`, with its sidecar.
    fn judge(&self, r: &mut CaseReport, baseline: &Path, img: &Image, diff_dir: &Path) {
        let name = r.name.clone();
        let judged = Judged {
            screen: &name,
            baseline,
            unapproved: self.unapproved,
            diff_dir,
            root: self.root,
        };
        judge_baseline(r, &judged, img);
    }
}

/// What judges a drawing against a baseline: the screen, its baseline, the
/// baselines not yet reviewed, where the difference goes, and what the
/// report's paths are relative to.
pub struct Judged<'a> {
    pub screen: &'a str,
    pub baseline: &'a Path,
    pub unapproved: &'a [String],
    pub diff_dir: &'a Path,
    pub root: &'a Path,
}

/// Judges `img` against the baseline `judged` names, with its sidecar,
/// into `r`: pass, near or fail, or unapproved for a baseline not yet
/// reviewed, with the difference written under the case's name.
pub fn judge_baseline(r: &mut CaseReport, judged: &Judged<'_>, img: &Image) {
    let read = || -> Result<(Image, Tolerance), String> {
        let bytes =
            fs::read(judged.baseline).map_err(|e| format!("{}: {e}", judged.baseline.display()))?;
        let g = ppm::parse(&bytes)
            .map_err(|e| format!("baseline {}: {e}", judged.baseline.display()))?;
        let tol_path = judged.baseline.with_extension("tol");
        let tol = if tol_path.exists() {
            let text = fs::read_to_string(&tol_path)
                .map_err(|e| format!("{}: {e}", tol_path.display()))?;
            Tolerance::parse(&text, &tol_path.display().to_string())?
        } else {
            Tolerance::default()
        };
        Ok((g, tol))
    };
    let (g, tol) = match read() {
        Ok(x) => x,
        Err(e) => {
            r.status = Status::Error;
            r.note = Some(e);
            return;
        }
    };
    let c = match compare::compare(&g, img, &tol) {
        Ok(c) => c,
        Err(e) => {
            r.status = Status::Error;
            r.note = Some(e);
            return;
        }
    };
    if !tol.is_exact() {
        r.tolerance = Some(tol.clone());
    }
    r.pixels = c.pixels;
    r.regions = c.regions.clone();
    r.max_delta = c.max_delta;
    let mut notes = Vec::new();
    if let Some(((gw, gh), (aw, ah))) = c.size_mismatch {
        notes.push(format!(
            "size differs: baseline {gw}x{gh}, actual {aw}x{ah}"
        ));
    }
    for (m, n) in tol.masks.iter().zip(&c.masked) {
        if *n == 0 {
            notes.push(format!("mask {m} hides no difference"));
        }
    }
    r.status = match c.verdict {
        Verdict::Pass => Status::Pass,
        Verdict::Near => Status::Near,
        Verdict::Fail => Status::Fail,
    };
    if judged.unapproved.iter().any(|p| p == judged.screen) {
        notes.push(format!(
            "unapproved: not yet reviewed, so not judged; judged, it would be {}",
            r.status.name()
        ));
        r.status = Status::Unapproved;
    }
    if c.pixels > 0 && c.size_mismatch.is_none() {
        let diff = judged.diff_dir.join(format!("{}.ppm", r.name));
        if write(&diff, &compare::diff_image(img, &tol, &c.points).to_ppm()).is_ok() {
            r.diff = Some(rel(judged.root, &diff));
        }
    }
    if !notes.is_empty() {
        r.note = Some(notes.join("; "));
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// A fresh id for a run, so a comparison can tell two runs from one run
/// saved twice.
#[expect(
    clippy::disallowed_methods,
    reason = "a run's id is the report's, never reaches what is drawn"
)]
pub fn run_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("{:016x}{:08x}", nanos as u64, std::process::id())
}

/// The report's JSON, written to `path` after removing any stale one.
pub fn write_report(
    path: &Path,
    tools: &[(&str, String)],
    cases: &[CaseReport],
) -> Result<(), String> {
    write(path, report::json(&run_id(), tools, cases).as_bytes())
}
