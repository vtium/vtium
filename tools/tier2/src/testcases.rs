//! The test repository's test cases, each drawn in every test
//! configuration and judged against its image baseline.
//!
//! The test configurations are the rows of `configurations.tsv`: a font at
//! a height, a display's depth, and whether the GPU path draws too. Each
//! test case of `tools/testcases/` runs in every one of them, unless its
//! file narrows its configurations with a reason, and then it is skipped
//! in the others with that reason. A test case draws on a fresh terminal of
//! its fixture's own size, its bytes `Fixture::placed(0, 0)`, so a test
//! case that changes the whole screen leaves nothing to the next.
//!
//! The baselines live in the test repository, as
//! `tools/testcases/baselines/tier2/<configuration>/<id>.ppm`, each with an
//! optional tolerance sidecar beside it as tier 2's own baselines have, and
//! the list of those not yet approved is `unapproved.tsv` beside the
//! configurations' folders. A case with no baseline is `missing`, with the
//! command that records it. [`record`] draws each missing baseline and lists
//! it as unapproved, and never writes over a baseline that exists. The GPU
//! path's drawing of a test case is judged exactly against the CPU path's,
//! as every screen's is today.
//!
//! References:
//! - ADR-1503 D11: tier 2 draws each test case in each test configuration and judges the drawing by image comparison against its image baseline; every test case runs in every test configuration unless it narrows them with a stated reason.
//! - ADR-1503 D10: a new image baseline stays unapproved until the maintainer approves it by eye.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use vtium_render::Depth;
use vtium_testcases::TestCase;

use crate::draw::{self, FontKind, Screen};
use crate::report::{CaseReport, Status};
use crate::runner::{self, Judged};

/// The command that draws a missing baseline, which a missing case names.
pub const RECORD: &str = "make tier2-record";

/// The font a test configuration draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    /// GNU Unifont, the tree's file that every build installs, at a whole
    /// multiple of 16 pixels, through the console's own face.
    Unifont,
    /// Tier 2's test font set of outline fonts at 16 pixels, ended by the
    /// layers every catalog font set ends with: Nerd Fonts' icons, color
    /// emoji and GNU Unifont.
    Outline,
    /// Tier 3's font set `tier3-text`.
    Tier3Text,
    /// The VT review's font set of the configuration's name, in
    /// `tools/vt/sections/frits/`, its files tier 2's pinned copies.
    VtFrit,
}

/// One test configuration, a row of `configurations.tsv`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Configuration {
    pub name: String,
    pub font: Font,
    /// The font's height in pixels.
    pub height: u32,
    pub depth: Depth,
    /// Whether the GPU path draws each test case too.
    pub gpu: bool,
    /// The tier 3 variants whose font and cell it draws.
    pub tier3: Vec<String>,
}

impl Configuration {
    /// The font a screen of this configuration draws with.
    pub fn font_kind(&self) -> FontKind {
        match self.font {
            // the console's own face, which draws a joined Arabic letter
            // as the console does
            Font::Unifont => FontKind::Builtin(self.height / 16),
            Font::Outline => FontKind::OutlineLayers,
            Font::Tier3Text => FontKind::Tier3Text {
                height: self.height,
            },
            // a screen's font lives as long as the run, as its text does
            Font::VtFrit => FontKind::VtFrit {
                name: Box::leak(self.name.clone().into_boxed_str()),
                height: self.height,
            },
        }
    }
}

/// Reads `configurations.tsv`: `NAME FONT HEIGHT DEPTH PATHS TIER3` a line.
pub fn configurations(text: &str) -> Result<Vec<Configuration>, String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let at = |why: String| format!("configurations.tsv:{}: {why}", i + 1);
        let [name, font, height, depth, paths, tier3] = line.split('\t').collect::<Vec<_>>()[..]
        else {
            return Err(at(
                "want NAME, FONT, HEIGHT, DEPTH, PATHS and TIER3".to_owned()
            ));
        };
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(at(format!(
                "{name:?} is not a name of lowercase letters, digits and hyphens"
            )));
        }
        if !seen.insert(name) {
            return Err(at(format!("{name} is listed twice")));
        }
        let height: u32 = height
            .parse()
            .map_err(|_| at(format!("{height:?} is not a height in pixels")))?;
        let font = match font {
            "unifont" if height > 0 && height.is_multiple_of(16) => Font::Unifont,
            "unifont" => {
                return Err(at(format!(
                    "unifont draws at a multiple of 16, not {height}"
                )));
            }
            "outline" if height == crate::fonts::HEIGHT => Font::Outline,
            "outline" => {
                return Err(at(format!(
                    "the test font set draws at {} pixels, not {height}",
                    crate::fonts::HEIGHT
                )));
            }
            "tier3-text" if height > 0 => Font::Tier3Text,
            "vt-frit" if height > 0 => Font::VtFrit,
            _ => {
                return Err(at(format!(
                    "{font:?} at {height} is not unifont, outline, tier3-text or vt-frit"
                )));
            }
        };
        let depth = match depth {
            "color" => Depth::Color,
            "1-bit" => Depth::One,
            _ => return Err(at(format!("{depth:?} is not color or 1-bit"))),
        };
        let gpu = match paths {
            "cpu" => false,
            "cpu,gpu" if depth == Depth::One => {
                return Err(at(
                    "a 1-bit display waits for present's depth reduction on the GPU path"
                        .to_owned(),
                ));
            }
            "cpu,gpu" => true,
            _ => return Err(at(format!("{paths:?} is not cpu or cpu,gpu"))),
        };
        let tier3 = match tier3 {
            "-" => Vec::new(),
            list => list.split(',').map(str::to_owned).collect(),
        };
        out.push(Configuration {
            name: name.to_owned(),
            font,
            height,
            depth,
            gpu,
            tier3,
        });
    }
    if out.is_empty() {
        return Err("configurations.tsv lists no configuration".to_owned());
    }
    Ok(out)
}

/// Where the test cases' baselines are, under the tree at `root`.
pub fn baselines(root: &Path) -> PathBuf {
    root.join("tools/testcases/baselines/tier2")
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The test configurations of the tree at `root`. A `vt-frit`
/// configuration's name must be a font set of the VT review whose every
/// file tier 2 pins a copy of.
pub fn load_configurations(root: &Path) -> Result<Vec<Configuration>, String> {
    let configs = configurations(&read(&root.join("tools/tier2/configurations.tsv"))?)?;
    for c in configs.iter().filter(|c| c.font == Font::VtFrit) {
        let path = root.join(format!("tools/vt/sections/frits/{}.vtfrit", c.name));
        let text = read(&path).map_err(|e| format!("configurations.tsv: {}: {e}", c.name))?;
        crate::fonts::vt_frit_text(&text, Path::new("."))
            .map_err(|e| format!("configurations.tsv: {}: {e}", c.name))?;
    }
    Ok(configs)
}

/// The test configurations and the unapproved list of the tree at `root`.
pub fn load(root: &Path) -> Result<(Vec<Configuration>, Vec<String>), String> {
    let configs = load_configurations(root)?;
    let unapproved = runner::unapproved(&read(&baselines(root).join("unapproved.tsv"))?)?;
    Ok((configs, unapproved))
}

/// A test case in one test configuration: drawn there, or skipped there
/// with the test case's reason.
#[derive(Clone, Debug)]
pub struct Planned<'a> {
    pub case: &'a TestCase,
    pub config: &'a Configuration,
    /// Why the test case does not run in the configuration.
    pub skip: Option<String>,
}

impl Planned<'_> {
    /// The case's name in the report and in the unapproved list, and its
    /// baseline's path under the baselines' folder without `.ppm`:
    /// `<configuration>/<id>`.
    pub fn name(&self) -> String {
        format!("{}/{}", self.config.name, self.case.id)
    }

    /// The screen that draws the test case in its configuration: its
    /// fixture placed at the top left of a grid of its own size, on a
    /// display of that size, with sixel and kitty graphics on and their
    /// pictures made in the font's cell, as the console starts a terminal.
    pub fn screen(&self) -> Screen {
        // a screen's text lives as long as the run, as the screens' do
        fn kept(text: String) -> &'static str {
            Box::leak(text.into_boxed_str())
        }
        let bytes: &'static [u8] = Box::leak(self.case.fixture.placed(0, 0).into_boxed_slice());
        let desc = format!("{}: {}", self.case.title, self.case.expected);
        let mut s = Screen::new(
            kept(self.name()),
            kept(desc),
            bytes,
            self.case.size.cols,
            self.case.size.rows,
        );
        s.font = self.config.font_kind();
        s.depth = self.config.depth;
        s.graphics = true;
        s
    }
}

/// Each of `cases` in each of `configs`, configuration by configuration,
/// each test case in the repository's order: skipped where the test case
/// narrows its configurations and does not name the configuration.
pub fn plan<'a>(cases: &'a [TestCase], configs: &'a [Configuration]) -> Vec<Planned<'a>> {
    let known: BTreeSet<&str> = configs.iter().map(|c| c.name.as_str()).collect();
    configs
        .iter()
        .flat_map(|config| {
            let known = &known;
            cases.iter().map(move |case| {
                let skip = case.configurations.as_ref().and_then(|n| {
                    if n.names.contains(&config.name) {
                        return None;
                    }
                    let mine: Vec<&str> = n
                        .names
                        .iter()
                        .map(String::as_str)
                        .filter(|name| known.contains(name))
                        .collect();
                    let runs = match mine.as_slice() {
                        [] => "in none of tier 2's configurations".to_owned(),
                        names => format!("only in {}", names.join(", ")),
                    };
                    Some(format!("the test case runs {runs}: {}", n.reason))
                });
                Planned { case, config, skip }
            })
        })
        .collect()
}

/// Each of `cases` that runs in none of `configs`, because it narrows its
/// configurations to names none of them has, with why: the names it runs
/// in and its reason. A run names each in its summary, so no test case
/// goes undrawn unseen.
pub fn undrawn<'a>(
    cases: &'a [TestCase],
    configs: &[Configuration],
) -> Vec<(&'a TestCase, String)> {
    cases
        .iter()
        .filter_map(|case| {
            let n = case.configurations.as_ref()?;
            let drawn = configs.iter().any(|c| n.names.contains(&c.name));
            (!drawn).then(|| {
                (
                    case,
                    format!("it runs only in {}: {}", n.names.join(", "), n.reason),
                )
            })
        })
        .collect()
}

/// What a run of the test cases reads and where it writes.
pub struct Store<'a> {
    /// `tools/testcases/baselines/tier2`, or a test's own.
    pub baselines: &'a Path,
    /// The cases whose baselines are not yet approved, by name.
    pub unapproved: &'a [String],
    /// Where `actual/` and `diff/` go.
    pub out: &'a Path,
    /// What report paths are relative to.
    pub root: &'a Path,
}

/// The baselines under `dir`, by their path below it without `.ppm`.
fn baselines_in(dir: &Path) -> Result<BTreeSet<String>, String> {
    fn walk(dir: &Path, below: &str, out: &mut BTreeSet<String>) -> Result<(), String> {
        let entries = match fs::read_dir(dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("{}: {e}", dir.display())),
        };
        for e in entries {
            let path = e.map_err(|e| format!("{}: {e}", dir.display()))?.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let key = match below {
                "" => name.to_owned(),
                _ => format!("{below}/{name}"),
            };
            if path.is_dir() {
                walk(&path, &key, out)?;
            } else if let Some(stem) = key.strip_suffix(".ppm") {
                out.insert(stem.to_owned());
            }
        }
        Ok(())
    }
    let mut out = BTreeSet::new();
    walk(dir, "", &mut out)?;
    Ok(out)
}

/// Checks the unapproved list against the plan before any case runs: each
/// row names a test case drawn in that configuration.
pub fn check_lists(planned: &[Planned<'_>], store: &Store<'_>) -> Result<(), String> {
    let drawn: BTreeSet<String> = planned
        .iter()
        .filter(|p| p.skip.is_none())
        .map(Planned::name)
        .collect();
    for name in store.unapproved {
        if !drawn.contains(name) {
            return Err(format!(
                "{}: lists {name}, which no test case draws in that configuration",
                store.baselines.join("unapproved.tsv").display()
            ));
        }
    }
    Ok(())
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).display().to_string()
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// The folder the CPU path's drawings go in, and the one their
/// differences go in.
fn out_dirs(out: &Path) -> (PathBuf, PathBuf) {
    let dir = out.join("testcases");
    (dir.join("actual"), dir.join("diff"))
}

/// Draws each planned case on the CPU path, writes its drawing, and judges
/// it against its baseline; then reports each baseline that no planned
/// case draws as missing. The cases are spread over the machine's cores,
/// and the reports keep the plan's order.
pub fn run(planned: &[Planned<'_>], store: &Store<'_>) -> Result<Vec<CaseReport>, String> {
    let (actual_dir, diff_dir) = out_dirs(store.out);
    for d in [&actual_dir, &diff_dir] {
        if d.exists() {
            fs::remove_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let mut out = each(planned, |p| one(p, store, &actual_dir, &diff_dir))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let drawn: BTreeSet<String> = planned
        .iter()
        .filter(|p| p.skip.is_none())
        .map(Planned::name)
        .collect();
    for name in baselines_in(store.baselines)? {
        if !drawn.contains(&name) {
            let mut r = CaseReport::new(&name, Status::Missing);
            r.baseline = Some(rel(
                store.root,
                &store.baselines.join(format!("{name}.ppm")),
            ));
            r.note = Some("a baseline that no test case draws in that configuration".to_owned());
            out.push(r);
        }
    }
    Ok(out)
}

/// `f` of each of `planned` on up to as many threads as the machine has
/// cores, in the plan's order.
fn each<T: Send>(planned: &[Planned<'_>], f: impl Fn(&Planned<'_>) -> T + Sync) -> Vec<T> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .clamp(1, planned.len().max(1));
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, T)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(p) = planned.get(i) else {
                            return mine;
                        };
                        mine.push((i, f(p)));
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
    done.into_iter().map(|(_, t)| t).collect()
}

/// Why the planned case may not be drawn in its configuration: the
/// characters it writes that no font of the configuration draws, each
/// named by its codepoint ([`draw::glyphless`]); `None` when its font
/// draws every one. The test case shows its text in full in each
/// configuration it runs in, or narrows its configurations with why.
pub fn glyphless(p: &Planned<'_>) -> Result<Option<String>, String> {
    let lacking = draw::glyphless(&p.screen())?;
    if lacking.is_empty() {
        return Ok(None);
    }
    let named: Vec<String> = lacking
        .iter()
        .map(|&c| format!("U+{:04X}", u32::from(c)))
        .collect();
    Ok(Some(format!(
        "it writes {} that no font of {} draws: give the configuration a font that does, \
         or narrow the test case's configurations with why",
        named.join(" "),
        p.config.name
    )))
}

/// One planned case's report: skipped with its reason, or drawn and judged.
/// A case that writes a character its configuration's fonts do not draw
/// fails, whatever its baseline ([`glyphless`]).
fn one(
    p: &Planned<'_>,
    store: &Store<'_>,
    actual_dir: &Path,
    diff_dir: &Path,
) -> Result<CaseReport, String> {
    let name = p.name();
    if let Some(why) = &p.skip {
        let mut r = CaseReport::new(&name, Status::Skip);
        r.description = Some(p.case.title.clone());
        r.note = Some(format!("skipped: {why}"));
        return Ok(r);
    }
    let screen = p.screen();
    let mut r = CaseReport::new(&name, Status::Error);
    r.description = Some(screen.desc.to_owned());
    let baseline = store.baselines.join(format!("{name}.ppm"));
    r.baseline = Some(rel(store.root, &baseline));
    let lacking = match glyphless(p) {
        Ok(lacking) => lacking,
        Err(e) => {
            r.note = Some(format!("its glyphs not checked: {e}"));
            return Ok(r);
        }
    };
    match draw::draw(&screen) {
        Ok(img) => {
            let actual = actual_dir.join(format!("{name}.ppm"));
            write(&actual, &img.to_ppm())?;
            r.actual = Some(rel(store.root, &actual));
            if baseline.exists() {
                if let Some(dir) = diff_dir.join(&name).parent() {
                    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                }
                let judged = Judged {
                    screen: &name,
                    baseline: &baseline,
                    unapproved: store.unapproved,
                    diff_dir,
                    root: store.root,
                };
                runner::judge_baseline(&mut r, &judged, &img);
            } else {
                r.status = Status::Missing;
                r.note = Some(format!("no baseline: `{RECORD}` draws it, unapproved"));
            }
        }
        Err(e) => r.note = Some(format!("not drawn: {e}")),
    }
    // drawn, so the drawing shows the boxes, and failed whatever its
    // baseline
    if let Some(why) = lacking {
        r.status = Status::Fail;
        r.note = Some(why);
    }
    Ok(r)
}

/// The GPU path's case for each planned case drawn in a configuration
/// the GPU path draws: its drawing on `gl` judged exactly against the CPU
/// path's drawing that [`run`] wrote, named `<configuration>/<id>@gpu`.
#[cfg(feature = "gpu")]
pub fn gpu_reports<G: vtium_render::gpu::Gl>(
    planned: &[Planned<'_>],
    store: &Store<'_>,
    gl: &mut G,
) -> Vec<CaseReport> {
    use vtium_render::gpu::PictureStep;
    let (actual_dir, diff_dir) = out_dirs(store.out);
    let mut out = Vec::new();
    for p in planned.iter().filter(|p| p.config.gpu && p.skip.is_none()) {
        let screen = p.screen();
        let name = crate::gpu::case_name(screen.name);
        if let Some(dir) = diff_dir.join(&name).parent()
            && let Err(e) = fs::create_dir_all(dir)
        {
            let mut r = CaseReport::new(&name, Status::Error);
            r.note = Some(format!("{}: {e}", dir.display()));
            out.push(r);
            continue;
        }
        let cpu_path = actual_dir.join(format!("{}.ppm", p.name()));
        let judged = fs::read(&cpu_path)
            .map_err(|e| format!("the CPU path's drawing {}: {e}", cpu_path.display()))
            .and_then(|bytes| crate::ppm::parse(&bytes).map_err(|e| e.to_string()))
            .and_then(|cpu| {
                crate::gpu::judge_against(
                    &screen,
                    &cpu,
                    gl,
                    PictureStep::Scale,
                    crate::tol::Tolerance::default(),
                )
            });
        out.push(crate::gpu::report(
            &name,
            format!(
                "the GPU path's drawing of {}, judged exactly against the CPU path's",
                p.name()
            ),
            judged,
            (&actual_dir, &diff_dir),
        ));
    }
    out
}

/// Draws the baseline of each planned case that has none, writes it under
/// `baselines`, and adds its row to `baselines/unapproved.tsv` with
/// `reason`. A baseline that exists is kept as it is, and a case that
/// writes a character its configuration's fonts do not draw is not
/// recorded ([`glyphless`]). Returns the names of the baselines written.
pub fn record(
    planned: &[Planned<'_>],
    baselines: &Path,
    reason: &str,
) -> Result<Vec<String>, String> {
    if reason.trim().is_empty() || reason.contains(['\t', '\n']) {
        return Err("the reason is one line of text, with no tab".to_owned());
    }
    let wanted: Vec<&Planned<'_>> = planned
        .iter()
        .filter(|p| p.skip.is_none())
        .filter(|p| !baselines.join(format!("{}.ppm", p.name())).exists())
        .collect();
    let drawn = each(
        &wanted.iter().map(|p| (*p).clone()).collect::<Vec<_>>(),
        |p| match glyphless(p) {
            Ok(None) => draw::draw(&p.screen()).map_err(|e| format!("{}: {e}", p.name())),
            Ok(Some(why)) => Err(format!("{}: not recorded: {why}", p.name())),
            Err(e) => Err(format!("{}: {e}", p.name())),
        },
    );
    let list = baselines.join("unapproved.tsv");
    if !list.exists() {
        write(&list, UNAPPROVED_HEAD.as_bytes())?;
    }
    let mut written = Vec::new();
    for (p, img) in wanted.iter().zip(drawn) {
        let name = p.name();
        write(&baselines.join(format!("{name}.ppm")), &img?.to_ppm())?;
        let mut f = fs::OpenOptions::new()
            .append(true)
            .open(&list)
            .map_err(|e| format!("{}: {e}", list.display()))?;
        writeln!(f, "{name}\t{reason}").map_err(|e| format!("{}: {e}", list.display()))?;
        written.push(name);
    }
    Ok(written)
}

/// The head of a new unapproved list.
const UNAPPROVED_HEAD: &str = "# The test cases' tier 2 baselines the maintainer has not approved:\n# CONFIGURATION/ID and why. An unapproved case is drawn and compared,\n# and a difference is noted but fails no run; the row goes when the\n# maintainer approves the baseline on the approval page.\n";
