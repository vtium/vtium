//! The runner: every case of tier 1's case list replayed through vtium
//! and judged against its baselines.
//!
//! A case passes when vtium's output equals its baseline, after the masking
//! INTERFACE.md's "Comparing with the baselines" asks for. Any difference
//! fails, unless the unapproved list ([`unapproved`]) names the case, whose
//! baseline then judges nothing until the maintainer reviews it.
//! [`testcases`] judges the test repository's test cases the same way,
//! against their state baselines in the test repository.

pub mod chunking;
pub mod testcases;
pub mod unapproved;

use std::path::{Path, PathBuf};

use crate::replay::{self, Input};
use crate::view::View;

/// The views vtium owes, with the baseline directory of each.
pub const VIEWS: [(View, &str, &str); 2] = [
    (View::Screen, "screen", "baselines"),
    (View::Frame, "frame", "baselines-frame"),
];

/// The display view of a build with the bidi feature, with its baseline
/// directory, which holds a baseline only for the cases judged in it.
#[cfg(feature = "bidi")]
pub const DISPLAY: (View, &str, &str) = (View::Display, "display", "baselines-display");

/// A case of `cases.list`: its name and the screen it starts with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    pub name: String,
    pub cols: usize,
    pub rows: usize,
}

/// The size a test case fits in (ADR-1503 D11): 40 columns and up to 25
/// rows. A line of `cases.list` with a larger size gives its reason after
/// `# size:`.
pub const FIT: (usize, usize) = (40, 25);

/// Tier 1's case list: `cases.list`, `cases/` and the baselines.
#[derive(Debug)]
pub struct Corpus {
    pub root: PathBuf,
    pub cases: Vec<Case>,
}

impl Corpus {
    /// Reads `cases.list` under `root`.
    pub fn open(root: &Path) -> Result<Self, String> {
        let path = root.join("cases.list");
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut cases = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let (line, comment) = line.split_once('#').unwrap_or((line, ""));
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split_whitespace().collect();
            let case = match fields[..] {
                [name, cols, rows] => replay::size(cols, replay::COLS_MAX)
                    .zip(replay::size(rows, replay::ROWS_MAX))
                    .map(|(cols, rows)| Case {
                        name: name.to_owned(),
                        cols,
                        rows,
                    }),
                _ => None,
            };
            let at = format!("{}:{}", path.display(), n.saturating_add(1));
            let case = case.ok_or_else(|| format!("{at}: want NAME COLS ROWS"))?;
            let reason = comment.trim().strip_prefix("size:").unwrap_or_default();
            if (case.cols > FIT.0 || case.rows > FIT.1) && reason.trim().is_empty() {
                return Err(format!(
                    "{at}: {} is {} by {}, larger than a test case's {} by {} (ADR-1503 D11). Write the case to fit, or give the reason for its size after `# size:` on its line.",
                    case.name, case.cols, case.rows, FIT.0, FIT.1
                ));
            }
            cases.push(case);
        }
        if cases.is_empty() {
            return Err(format!(
                "{}: no cases; refusing to report a pass",
                path.display()
            ));
        }
        Ok(Self {
            root: root.to_owned(),
            cases,
        })
    }

    /// The replay input of `case` in `view`, its cuts included. A case is
    /// a stream, `cases/NAME.bin` with its cuts in `cases/NAME.cuts`, or a
    /// readable case, `cases/NAME.case`, whose stream and cuts the scenario
    /// language's compiler builds here, so no stream of it is kept.
    pub fn input(&self, case: &Case, view: View) -> Result<Input, String> {
        let file = self.root.join("cases").join(format!("{}.bin", case.name));
        let source = self.root.join("cases").join(format!("{}.case", case.name));
        let (data, cuts) = if source.exists() {
            if file.exists() {
                return Err(format!(
                    "{}: This case has both a stream and a readable case. Keep one of {} and {}.",
                    case.name,
                    file.display(),
                    source.display()
                ));
            }
            readable(case, &source)?
        } else {
            let data = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let cuts_file = self.root.join("cases").join(format!("{}.cuts", case.name));
            let cuts = match std::fs::read(&cuts_file) {
                Ok(text) => replay::cuts(&text, data.len()).map_err(|f| f.message)?,
                Err(_) => Vec::new(),
            };
            (data, cuts)
        };
        Ok(Input {
            view,
            cols: case.cols,
            rows: case.rows,
            data,
            cuts,
            fixtures: Input::fixtures_for(&file),
        })
    }

    /// Writes `case`'s replay input into `dir` as the files vtium-replay
    /// reads, so a person can run the case by hand: the stream as
    /// `NAME.bin`, its cuts as `NAME.cuts`, one offset a line, and its
    /// fixtures in `NAME.files/`, where vtium-replay looks for them. The
    /// files hold the input [`Corpus::input`] gives the runner, a readable
    /// case compiled as the runner compiles it.
    pub fn write_input(&self, case: &Case, dir: &Path) -> Result<Written, String> {
        let input = self.input(case, View::Screen)?;
        let at = |path: &Path| {
            let path = path.display().to_string();
            move |e: std::io::Error| format!("{path}: {e}")
        };
        std::fs::create_dir_all(dir).map_err(at(dir))?;
        let bin = dir.join(format!("{}.bin", case.name));
        let cuts = dir.join(format!("{}.cuts", case.name));
        std::fs::write(&bin, &input.data).map_err(at(&bin))?;
        let offsets: String = input.cuts.iter().map(|c| format!("{c}\n")).collect();
        std::fs::write(&cuts, offsets).map_err(at(&cuts))?;
        let fixtures = if input.fixtures.is_dir() {
            let to = Input::fixtures_for(&bin);
            std::fs::create_dir_all(&to).map_err(at(&to))?;
            for entry in std::fs::read_dir(&input.fixtures).map_err(at(&input.fixtures))? {
                let from = entry.map_err(at(&input.fixtures))?.path();
                let name = from.file_name().unwrap_or_default();
                std::fs::copy(&from, to.join(name)).map_err(at(&from))?;
            }
            Some(to)
        } else {
            None
        };
        Ok(Written {
            bin,
            cuts,
            fixtures,
        })
    }

    /// The case named `name`. The refusal says where the names are, and
    /// names the command for a behaviour scenario, which has no line in
    /// `cases.list`.
    pub fn find(&self, name: &str) -> Result<&Case, String> {
        self.cases.iter().find(|c| c.name == name).ok_or_else(|| {
            format!(
                "No case is named {name}. A case's name is the first word of its line in {}. For a behaviour scenario, run `conformance scenarios --bin NAME DIR` instead.",
                self.root.join("cases.list").display()
            )
        })
    }

    pub fn baseline(&self, case: &Case, baseline_dir: &str) -> Result<String, String> {
        let path = self
            .root
            .join(baseline_dir)
            .join(format!("{}.txt", case.name));
        std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The files [`Corpus::write_input`] writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// The stream, `NAME.bin`.
    pub bin: PathBuf,
    /// The cuts, `NAME.cuts`.
    pub cuts: PathBuf,
    /// The fixture directory, `NAME.files`, when the case has fixtures.
    pub fixtures: Option<PathBuf>,
}

/// The stream and cuts of a readable case, compiled from the scenario
/// language, at the size `cases.list` gives the case.
fn readable(case: &Case, source: &Path) -> Result<(Vec<u8>, Vec<usize>), String> {
    let text = std::fs::read_to_string(source).map_err(|e| format!("{}: {e}", source.display()))?;
    let s = crate::scenario::parse_case(&case.name, &source.display().to_string(), &text)?;
    if (s.cols, s.rows) != (case.cols, case.rows) {
        return Err(format!(
            "{}: This case's `size` is {} by {}, and cases.list gives it {} by {}. The two must agree.",
            source.display(),
            s.cols,
            s.rows,
            case.cols,
            case.rows
        ));
    }
    let compiled = s.compile();
    Ok((compiled.data, compiled.cuts))
}

/// The counts INTERFACE.md lets an implementation draw differently, masked
/// on both sides: a nonzero `changed N` or `frame-since` count becomes the
/// letter N, and a placement's ` changed` flag goes.
pub fn mask(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        out.push_str(&mask_line(line));
        out.push('\n');
    }
    out
}

/// One line of [`mask`].
pub fn mask_line(line: &str) -> String {
    match line.rsplit_once(' ') {
        Some((head, n))
            if (head == "changed" || is_frame_since(head))
                && n.bytes().all(|b| b.is_ascii_digit())
                && n != "0" =>
        {
            format!("{head} N")
        }
        _ if line.starts_with("placement ") => {
            line.strip_suffix(" changed").unwrap_or(line).to_owned()
        }
        _ => line.to_owned(),
    }
}

fn is_frame_since(head: &str) -> bool {
    head.strip_prefix("test frame-since ")
        .and_then(|rest| rest.strip_suffix(" changed"))
        .is_some_and(|k| k.len() == 1 && k.bytes().all(|b| b.is_ascii_digit()))
}

/// A case's verdict in one view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The output matches the baseline.
    Pass,
    /// Anything else, with why.
    Fail(String),
}

/// Judges vtium's output, or its failure, against the baseline.
pub fn judge(got: &Result<String, crate::Failure>, baseline: &str) -> Verdict {
    let baseline = mask(baseline);
    match got {
        Ok(out) if mask(out) == baseline => Verdict::Pass,
        Ok(out) => Verdict::Fail(format!(
            "differs from the baseline\n{}",
            diff(&baseline, &mask(out))
        )),
        Err(f) => Verdict::Fail(format!("exits {}: {}", f.code, f.message)),
    }
}

/// The first lines where `got` differs from `want`, with a line of context.
pub fn diff(want: &str, got: &str) -> String {
    let (w, g): (Vec<&str>, Vec<&str>) = (want.lines().collect(), got.lines().collect());
    let first = w
        .iter()
        .zip(&g)
        .position(|(a, b)| a != b)
        .unwrap_or(w.len().min(g.len()));
    let from = first.saturating_sub(1);
    let mut out = String::new();
    for (sign, lines) in [("-", &w), ("+", &g)] {
        for line in lines.iter().skip(from).take(6) {
            out.push_str(&format!("    {sign} {line}\n"));
        }
    }
    out
}
