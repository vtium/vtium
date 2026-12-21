//! tier2: draw the screens and judge them, draw them only, or compare two
//! images.
//!
//! ```text
//! tier2 run [--out DIR] [--wire]
//! tier2 render [--out DIR] [--wire]
//! tier2 record --reason TEXT
//! tier2 compare BASELINE ACTUAL [--tol FILE] [--diff OUT.ppm]
//! tier2 fetch-fonts
//! tier2 ghostty FILE.glsl... [--out DIR]
//! ```
//!
//! `record` draws the baseline of each test case of the test repository
//! in each test configuration it runs in that has none, writes it under
//! `tools/testcases/baselines/tier2/`, and lists it in that folder's
//! `unapproved.tsv` with the reason `--reason` gives (`testcases`). It
//! keeps every baseline that exists as it is, and exits 0 when every
//! missing baseline was drawn and 1 when one was not.
//!
//! `ghostty` draws each shader written for Ghostty's `custom-shader` over
//! the shader card on Mesa's llvmpipe, as the Ghostty screens draw theirs,
//! at time 0, through the console's own set-up of such a shader. It prints
//! whether each file loaded and the lines of its translation report, and
//! writes each drawing to `out/ghostty/NAME.ppm`, or under `--out`. It
//! judges nothing, and exits 0 when every file loaded and drew and 1 when
//! one did not. It needs the `gpu` feature.
//!
//! `fetch-fonts` fetches the outline fonts the outline screens draw with
//! into their cache and checks each against its SHA-256 (`fonts`). It also
//! fetches the pinned cursor file that a pointer file screen draws
//! (`pointers`). It exits 0 when every file is in place and 1 when one is
//! not.
//!
//! `render` draws every screen on the CPU path, and in a build with the
//! `gpu` feature each screen only the GPU path draws on Mesa's llvmpipe,
//! judging nothing.
//!
//! With `--wire`, or `T2_WIRE=1` in the environment, as `T2_WIRE=1 make
//! tier2` runs it, each frame of each screen crosses the screen's codec
//! before it draws: the session process's encoder writes it into a screen
//! file, and the compositor's mirror reads it back (`wire`). The screens
//! are judged against the same baselines.
//!
//! `run` first checks that each screen names the requirements it verifies
//! and why it narrows its test configurations (`trace`), refusing to run
//! when one does not, and names the orphans. After the screens, it draws
//! each test case of the test repository in each test configuration of
//! `configurations.tsv` and judges it against its baseline in
//! `tools/testcases/baselines/tier2/`, the GPU path's drawing against the
//! CPU path's, and counts those cases apart from the screens'.
//!
//! `run` exits 0 when every case passes, 1 when one does not and 2 when it
//! refuses to run; `compare` exits 0 on pass or near, 1 on fail and 2 on
//! an input it refuses.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use vtium_tier2::compare;
use vtium_tier2::draw;
use vtium_tier2::ppm;
use vtium_tier2::report::{CaseReport, Status};
use vtium_tier2::runner::{self, Run};
use vtium_tier2::screens::{CASES, GPU_ONLY, WAITING};
use vtium_tier2::testcases;
use vtium_tier2::tol::Tolerance;
use vtium_tier2::trace;

const HERE: &str = env!("CARGO_MANIFEST_DIR");

fn usage() -> ExitCode {
    eprintln!(
        "usage: tier2 run [--out DIR] [--wire]\n       tier2 render [--out DIR] [--wire]\n       \
         tier2 record --reason TEXT\n       \
         tier2 compare BASELINE ACTUAL [--tol FILE] [--diff OUT.ppm]\n       \
         tier2 fetch-fonts\n       tier2 ghostty FILE.glsl... [--out DIR]"
    );
    ExitCode::from(2)
}

/// Each `--flag` given with its value.
type Opts = Vec<(String, String)>;

/// The value of each `--flag VALUE` in `args`, and the other arguments.
fn split(args: &[String], flags: &[&str]) -> Option<(Opts, Vec<String>)> {
    let (mut opts, mut rest) = (Vec::new(), Vec::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if flags.contains(&a.as_str()) {
            opts.push((a.clone(), it.next()?.clone()));
        } else if a.starts_with("--") {
            return None;
        } else {
            rest.push(a.clone());
        }
    }
    Some((opts, rest))
}

fn opt(opts: &[(String, String)], flag: &str) -> Option<PathBuf> {
    opts.iter()
        .rev()
        .find(|(f, _)| f == flag)
        .map(|(_, v)| PathBuf::from(v))
}

fn refuse(e: impl std::fmt::Display) -> ExitCode {
    eprintln!("tier2: {e}");
    ExitCode::from(2)
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn run(opts: &[(String, String)]) -> ExitCode {
    let here = Path::new(HERE);
    let root = here.join("../..");
    let out = opt(opts, "--out").unwrap_or_else(|| here.join("out"));
    let report = out.join("report.json");
    // a stale report never stands in for this run's
    if report.exists()
        && let Err(e) = std::fs::remove_file(&report)
    {
        return refuse(format!("{}: {e}", report.display()));
    }
    let lists = match runner::load(&root) {
        Ok(x) => x,
        Err(e) => return refuse(e),
    };
    let (configs, case_unapproved) = match testcases::load(&root) {
        Ok(x) => x,
        Err(e) => return refuse(e),
    };
    let planned = testcases::plan(vtium_testcases::cases(), &configs);
    let case_baselines = testcases::baselines(&root);
    let store = testcases::Store {
        baselines: &case_baselines,
        unapproved: &case_unapproved,
        out: &out,
        root: &out,
    };
    if let Err(e) = testcases::check_lists(&planned, &store) {
        return refuse(e);
    }
    let baselines = here.join("baselines");
    let r = Run {
        cases: CASES,
        gpu_only: GPU_ONLY,
        baselines: &baselines,
        pending: &lists.pending,
        unapproved: &lists.unapproved,
        out: &out,
        root: &out,
    };
    if let Err(e) = r.check_lists() {
        return refuse(e);
    }
    match trace::check(&root, CASES, GPU_ONLY) {
        Ok(orphans) => println!(
            "tier2: {} screen(s) trace to a requirement, {} orphan(s): {}",
            CASES.len() + GPU_ONLY.len() - orphans.len(),
            orphans.len(),
            orphans.join(", ")
        ),
        Err(errors) => return refuse(errors.join("\n")),
    }
    let mut cases = match r.cases() {
        Ok(c) => c,
        Err(e) => return refuse(e),
    };
    #[cfg(feature = "gpu")]
    cases.extend(gpu_cases(here, &out, &baselines, &lists.unapproved));
    #[cfg(not(feature = "gpu"))]
    {
        println!(
            "GPU path not built: no @gpu cases, and the screens only the GPU path draws are not run (make tier2 builds tier 2 with --features gpu)"
        );
        cases.extend(runner::not_run(
            GPU_ONLY,
            "tier 2 is built without its gpu feature, which draws on Mesa's llvmpipe",
        ));
    }
    // the test cases, after every screen, counted apart
    let screens = cases.len();
    match testcases::run(&planned, &store) {
        Ok(c) => cases.extend(c),
        Err(e) => return refuse(e),
    }
    #[cfg(feature = "gpu")]
    cases.extend(testcase_gpu_cases(&planned, &store));
    for c in &cases {
        let mut line = format!("{:<11} {}", c.status.name(), c.name);
        if c.pixels > 0 {
            line.push_str(&format!(
                ": {} pixel(s) differ, max channel delta {}",
                c.pixels, c.max_delta
            ));
        }
        if let Some(n) = &c.note {
            line.push_str(&format!(" ({n})"));
        }
        println!("{line}");
    }
    // vtium's commit, as `make tier2` passes it; a run started by hand
    // records none
    let tools: Vec<(&str, String)> = std::env::var("T2_VTIUM_REV")
        .ok()
        .filter(|rev| !rev.is_empty())
        .map(|rev| ("vtium", rev))
        .into_iter()
        .collect();
    if let Err(e) = runner::write_report(&report, &tools, &cases) {
        return refuse(e);
    }
    let (screen_cases, case_cases) = cases.split_at(screens);
    let bad = |cases: &[CaseReport]| cases.iter().filter(|c| !c.status.passes()).count();
    let count = |cases: &[CaseReport], st: Status| cases.iter().filter(|c| c.status == st).count();
    let (pending, unapproved) = (
        count(screen_cases, Status::Pending),
        count(screen_cases, Status::Unapproved),
    );
    let not_run = count(screen_cases, Status::NotRun);
    println!(
        "tier2: {} case(s) judged, {unapproved} unapproved, {pending} pending, {not_run} not run, {} not passing; report {}",
        screen_cases.len() - pending - unapproved - not_run,
        bad(screen_cases),
        report.display()
    );
    let (unapproved, skipped) = (
        count(case_cases, Status::Unapproved),
        count(case_cases, Status::Skip),
    );
    println!(
        "tier2: test cases: {} case(s) in {} configuration(s) judged, {unapproved} unapproved, {skipped} skipped, {} not passing",
        case_cases.len() - unapproved - skipped,
        configs.len(),
        bad(case_cases),
    );
    let undrawn = testcases::undrawn(vtium_testcases::cases(), &configs);
    println!(
        "tier2: test cases: {} drawn in none of the configurations",
        undrawn.len()
    );
    for (case, why) in &undrawn {
        println!("tier2:   {}: {why}", case.id);
    }
    if bad(&cases) > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// Each screen's case on the GPU path, drawn on Mesa's llvmpipe, then
/// each case of the screens only the GPU path draws. When llvmpipe cannot
/// be set up, one error case, which fails the run, and each screen only
/// the GPU path draws is not run, with the reason.
#[cfg(feature = "gpu")]
fn gpu_cases(here: &Path, out: &Path, baselines: &Path, unapproved: &[String]) -> Vec<CaseReport> {
    use vtium_tier2::gpu;
    let screens: Vec<_> = CASES.iter().map(|c| c.screen).collect();
    let (actual_dir, diff_dir) = (out.join("actual"), out.join("diff"));
    let only = gpu::OnlyRun {
        root: here,
        baselines,
        unapproved,
        actual_dir: &actual_dir,
        diff_dir: &diff_dir,
        rel: out,
    };
    match gpu::llvmpipe() {
        Ok(mut gl) => {
            let mut cases = gpu::reports(&screens, here, &mut gl, (&actual_dir, &diff_dir));
            cases.extend(gpu::only_reports(
                GPU_ONLY,
                Ok(&mut gl),
                gpu::SHADERS,
                &only,
            ));
            cases
        }
        Err(e) => {
            let mut r = CaseReport::new(&gpu::case_name("*"), Status::Error);
            r.note = Some(e.clone());
            let mut cases = vec![r];
            cases.extend(gpu::only_reports::<vtium::gpu::PlatformGl>(
                GPU_ONLY,
                Err(e),
                gpu::SHADERS,
                &only,
            ));
            cases
        }
    }
}

/// The GPU path's case of each test case drawn in a configuration the
/// GPU path draws, on Mesa's llvmpipe. When llvmpipe cannot be set up, one
/// error case, which fails the run.
#[cfg(feature = "gpu")]
fn testcase_gpu_cases(
    planned: &[testcases::Planned<'_>],
    store: &testcases::Store<'_>,
) -> Vec<CaseReport> {
    use vtium_tier2::gpu;
    if !planned.iter().any(|p| p.config.gpu) {
        return Vec::new();
    }
    match gpu::llvmpipe() {
        Ok(mut gl) => testcases::gpu_reports(planned, store, &mut gl),
        Err(e) => {
            let mut r = CaseReport::new(&gpu::case_name("*/*"), Status::Error);
            r.note = Some(e);
            vec![r]
        }
    }
}

/// Draws each test case's missing baseline in each configuration it runs
/// in, and lists it as unapproved with `--reason`.
fn record(opts: &[(String, String)]) -> ExitCode {
    let Some(reason) = opts
        .iter()
        .rev()
        .find(|(f, _)| f == "--reason")
        .map(|(_, v)| v.clone())
    else {
        return usage();
    };
    let root = Path::new(HERE).join("../..");
    let configs = match testcases::load_configurations(&root) {
        Ok(x) => x,
        Err(e) => return refuse(e),
    };
    let planned = testcases::plan(vtium_testcases::cases(), &configs);
    let baselines = testcases::baselines(&root);
    match testcases::record(&planned, &baselines, &reason) {
        Ok(written) => {
            for name in &written {
                println!("{}", baselines.join(format!("{name}.ppm")).display());
            }
            println!(
                "tier2: {} baseline(s) drawn and listed as unapproved in {}",
                written.len(),
                baselines.join("unapproved.tsv").display()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("tier2: {e}");
            ExitCode::FAILURE
        }
    }
}

fn render(opts: &[(String, String)]) -> ExitCode {
    let out = opt(opts, "--out").unwrap_or_else(|| Path::new(HERE).join("out/render"));
    if let Err(e) = std::fs::create_dir_all(&out) {
        return refuse(format!("{}: {e}", out.display()));
    }
    let mut failed = false;
    // the screens that wait on a defect's fix draw too, so it can be seen
    for case in CASES.iter().chain(WAITING) {
        let s = &case.screen;
        match draw::draw(s) {
            Ok(img) => {
                let path = out.join(format!("{}.ppm", s.name));
                if let Err(e) = std::fs::write(&path, img.to_ppm()) {
                    return refuse(format!("{}: {e}", path.display()));
                }
                println!("{}", path.display());
            }
            Err(e) => {
                eprintln!("tier2: {}: {e}", s.name);
                failed = true;
            }
        }
    }
    #[cfg(feature = "gpu")]
    if let Err(e) = render_gpu_only(&out) {
        eprintln!("tier2: {e}");
        failed = true;
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// Draws each screen only the GPU path draws on Mesa's llvmpipe into
/// `out`, under the screen's own name, as its baseline would hold it: a
/// screen drawn on the frame clock as its frames stacked from the top.
#[cfg(feature = "gpu")]
fn render_gpu_only(out: &Path) -> Result<(), String> {
    use vtium_tier2::gpu;
    let mut gl = gpu::llvmpipe()?;
    let mut failed = Vec::new();
    for case in GPU_ONLY {
        let s = &case.screen;
        match gpu::draw_only(case, &mut gl, gpu::SHADERS, None) {
            Ok(img) => {
                let path = out.join(format!("{}.ppm", s.name));
                std::fs::write(&path, img.to_ppm())
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                println!("{}", path.display());
            }
            Err(e) => failed.push(format!("{}: {e}", s.name)),
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed.join("; "))
    }
}

/// Draws each shader in Ghostty's dialect `files` names over the shader
/// card on Mesa's llvmpipe, printing whether it loaded and its translation
/// report, and writes each drawing under `--out`.
#[cfg(feature = "gpu")]
fn ghostty(opts: &[(String, String)], files: &[String]) -> ExitCode {
    use vtium_tier2::gpu;
    use vtium_tier2::screens::{Ghostty, GpuOnly, Judge, ghostty};
    // a name and a file live as long as the command, as the screens' do
    fn kept(text: String) -> &'static str {
        Box::leak(text.into_boxed_str())
    }
    let out = opt(opts, "--out").unwrap_or_else(|| Path::new(HERE).join("out").join("ghostty"));
    if let Err(e) = std::fs::create_dir_all(&out) {
        return refuse(format!("{}: {e}", out.display()));
    }
    let mut gl = match gpu::llvmpipe() {
        Ok(gl) => gl,
        Err(e) => return refuse(e),
    };
    let mut failed = false;
    for file in files {
        let mut drawn = || -> Result<PathBuf, String> {
            let path = Path::new(file);
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_suffix(".glsl"))
                .ok_or("not a .glsl file")?;
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            let mut shader = Ghostty {
                name: kept(name.to_owned()),
                code: kept(String::from_utf8_lossy(&bytes).into_owned()),
                ticks: None,
                report: &[],
            };
            let report = gpu::ghostty_report(&mut gl, &shader)?;
            println!(
                "{file}: loaded, {} line(s) in its translation report",
                report.len()
            );
            for line in &report {
                println!("  {line}");
            }
            let report: Vec<&'static str> = report.into_iter().map(kept).collect();
            shader.report = Box::leak(report.into_boxed_slice());
            let case = GpuOnly {
                screen: ghostty::screen(shader.name),
                judge: Judge::Ghostty(Box::leak(Box::new(shader))),
            };
            let img = gpu::draw_only(&case, &mut gl, gpu::SHADERS, None)?;
            let to = out.join(format!("{}.ppm", case.screen.name));
            std::fs::write(&to, img.to_ppm()).map_err(|e| format!("{}: {e}", to.display()))?;
            Ok(to)
        };
        match drawn() {
            Ok(to) => println!("  drawn: {}", to.display()),
            Err(e) => {
                println!("{file}: {e}");
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(not(feature = "gpu"))]
fn ghostty(_opts: &[(String, String)], _files: &[String]) -> ExitCode {
    refuse("tier 2 is built without its gpu feature, which draws on Mesa's llvmpipe")
}

fn compare_cmd(opts: &[(String, String)], files: &[String]) -> ExitCode {
    let [baseline, actual] = files else {
        return usage();
    };
    let load = |p: &str| -> Result<ppm::Image, String> {
        let bytes = std::fs::read(p).map_err(|e| format!("{p}: {e}"))?;
        ppm::parse(&bytes).map_err(|e| format!("{p}: {e}"))
    };
    let result = || -> Result<_, String> {
        let tol = match opt(opts, "--tol") {
            Some(p) => Tolerance::parse(&read(&p)?, &p.display().to_string())?,
            None => Tolerance::default(),
        };
        let (g, a) = (load(baseline)?, load(actual)?);
        let c = compare::compare(&g, &a, &tol)?;
        if let Some(d) = opt(opts, "--diff")
            && c.pixels > 0
            && c.size_mismatch.is_none()
        {
            std::fs::write(&d, compare::diff_image(&a, &tol, &c.points).to_ppm())
                .map_err(|e| format!("{}: {e}", d.display()))?;
        }
        Ok(c)
    };
    let c = match result() {
        Ok(c) => c,
        Err(e) => return refuse(e),
    };
    println!(
        "{}: {} pixel(s) differ, max channel delta {}",
        c.verdict.name(),
        c.pixels,
        c.max_delta
    );
    if let Some(((gw, gh), (aw, ah))) = c.size_mismatch {
        println!("  size differs: baseline {gw}x{gh}, actual {aw}x{ah}");
    }
    for b in &c.regions {
        println!("  region x={}..{} y={}..{}", b.x0, b.x1, b.y0, b.y1);
    }
    if c.verdict == compare::Verdict::Fail {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn fetch_fonts() -> ExitCode {
    let dir = vtium_tier2::fonts::cache_dir();
    let fonts = vtium_tier2::fonts::FONTS
        .iter()
        .chain(&vtium_tier2::fonts::SCRIPT_FONTS)
        .chain(&vtium_tier2::fonts::SHIPPED_FONTS)
        .chain([&vtium_tier2::fonts::VGA])
        .chain(&vtium_tier2::fonts::LAYER_FONTS)
        .copied()
        .collect::<Vec<_>>();
    let pointers = vtium_tier2::pointers::cache_dir();
    let fetched = vtium_tier2::fonts::fetch(&dir, &fonts)
        .and_then(|()| vtium_tier2::pointers::fetch(&pointers));
    match fetched {
        Ok(()) => {
            println!("tier2: the outline fonts are in {}", dir.display());
            println!(
                "tier2: the pinned pointer file is in {}",
                pointers.display()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("tier2: {e}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((cmd, rest)) = args.split_first() else {
        return usage();
    };
    // the wire option, for run and render alone
    let draws = matches!(cmd.as_str(), "run" | "render");
    let flagged = rest.iter().any(|a| a == "--wire");
    if flagged && !draws {
        return usage();
    }
    let rest: Vec<String> = rest.iter().filter(|a| *a != "--wire").cloned().collect();
    let wire = flagged || (draws && std::env::var("T2_WIRE").is_ok_and(|v| v == "1"));
    if let Err(e) = draw::set_wire(wire) {
        return refuse(e);
    }
    if wire {
        println!("wire option: each frame crosses the screen's codec before it draws");
    }
    let flags: &[&str] = match cmd.as_str() {
        "run" => &["--out"],
        "render" => &["--out"],
        "record" => &["--reason"],
        "compare" => &["--tol", "--diff"],
        "fetch-fonts" => &[],
        "ghostty" => &["--out"],
        _ => return usage(),
    };
    let Some((opts, files)) = split(&rest, flags) else {
        return usage();
    };
    match cmd.as_str() {
        "run" if files.is_empty() => run(&opts),
        "render" if files.is_empty() => render(&opts),
        "record" if files.is_empty() => record(&opts),
        "compare" => compare_cmd(&opts, &files),
        "fetch-fonts" if files.is_empty() => fetch_fonts(),
        "ghostty" if !files.is_empty() => ghostty(&opts, &files),
        _ => usage(),
    }
}
