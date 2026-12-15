//! Tier 1 for vtium: the case list and the behaviour scenarios replayed
//! through vtium and judged against their baselines; and the capability
//! list judged through the capability scenarios. The crate's README gives
//! the commands.

#[path = "conformance/scenarios.rs"]
mod scenarios;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use vtium_conformance::generate::{self, Inputs};
use vtium_conformance::interface;
use vtium_conformance::issues;
use vtium_conformance::runner::testcases::{self, Item, Outcome, Store};
use vtium_conformance::runner::{self, Corpus, VIEWS, Verdict, chunking, unapproved};
use vtium_conformance::scenario::capability;
use vtium_conformance::scenario::run::Runner;
use vtium_conformance::spec::Spec;
use vtium_conformance::view::View;

const TOOL: &str = env!("CARGO_MANIFEST_DIR");
/// Tier 1's cases: `cases.list`, the streams and readable cases in
/// `cases/`, and their baselines.
const CORPUS: &str = "corpus";
/// Tier 1's state baselines of the test repository's test cases, with
/// their unapproved list, from the folder that holds this tool.
const TESTCASES: &str = "testcases/baselines/tier1";
/// The interface's documents, each a later version of the one before.
const INTERFACE: [&str; 2] = ["corpus/INTERFACE.md", "INTERFACE-vtium.md"];
/// The build features the capability list names, each with whether this
/// build of vtium-replay has it. `-Dimages` names the image pipeline with
/// the sixel and kitty handlers (#48, #49), and `-Dbidi` right-to-left text
/// (ADR-1004); make conformance-probes builds vtium-replay with both, so
/// the capabilities that need them are judged as working there and as
/// absent in a build without them.
const BUILD: [(&str, bool); 2] = [
    ("images", cfg!(feature = "images")),
    ("bidi", cfg!(feature = "bidi")),
];
/// Features interface 1 lets an implementation without images, or
/// without the draw2 view, leave out.
const OPTIONAL: [&str; 8] = [
    "view-draw2",
    "damage-exact",
    "images",
    "sixel",
    "kitty-graphics",
    "image-host",
    "kitty-animation",
    "bidi",
];
/// Features vtium's additions describe and vtium-replay does not offer
/// yet: the issue INTERFACE-vtium.md names adds each one. `--describe` need
/// not declare them, and a scenario that needs one fails as absent. A
/// `--describe` that declares one is refused, so the change that adds the
/// feature also takes it off this list.
const OWED: [&str; 0] = [];

const USAGE: &str = "usage: conformance [run] [--seed N] [--rounds N]
       conformance generate DIR
       conformance interface
       conformance probes
       conformance issues
       conformance scenarios [NAME...]
       conformance scenarios --write [--replace] NAME...
       conformance scenarios --play NAME...
       conformance scenarios --bin NAME DIR
       conformance cases --bin NAME DIR
       conformance testcases --write [--replace] --date YYYY-MM-DD [ID...]";

struct Options {
    seed: u64,
    rounds: usize,
    rest: Vec<String>,
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        // a CI run takes its own seed, so each run tries other cuts
        seed: std::env::var("GITHUB_RUN_ID")
            .ok()
            .and_then(|id| id.parse().ok())
            .unwrap_or(1),
        rounds: 2,
        rest: Vec::new(),
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{arg} needs a value"))
        };
        match arg.as_str() {
            "--seed" => o.seed = value()?.parse().map_err(|_| "--seed takes a number")?,
            "--rounds" => o.rounds = value()?.parse().map_err(|_| "--rounds takes a number")?,
            a if a.starts_with("--") => return Err(format!("unknown option {a}\n{USAGE}")),
            _ => o.rest.push(arg.clone()),
        }
    }
    Ok(o)
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn corpus() -> Result<Corpus, String> {
    Corpus::open(&Path::new(TOOL).join(CORPUS))
}

/// The interface's documents: 1.0 as the corpus holds it, and vtium's
/// additions.
fn texts() -> Result<Vec<String>, String> {
    INTERFACE
        .iter()
        .map(|file| read(&Path::new(TOOL).join(file)))
        .collect()
}

/// The interface, read from its documents.
fn spec() -> Result<Spec, String> {
    Spec::read(&texts()?.iter().map(String::as_str).collect::<Vec<_>>())
}

/// vtium-replay's `--describe` against the interface's `describe` blocks:
/// the same major version, its lines in the blocks' order, every feature
/// the interface makes mandatory, and none of the owed features.
fn check_describe(spec: &Spec) -> Result<(), String> {
    let ours = vtium_conformance::describe();
    let major = ours
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("interface "))
        .and_then(|v| v.split('.').next());
    if major != Some(spec.major.as_str()) {
        return Err(format!(
            "the interface is {:?}, vtium-replay {major:?}",
            spec.major
        ));
    }
    let mut theirs = spec.describe.iter().skip(1);
    for line in ours.lines().skip(1) {
        if !theirs.any(|l| l == line) {
            return Err(format!(
                "--describe line {line:?} is not in the describe block, or out of its order"
            ));
        }
    }
    for feature in OWED {
        if ours.lines().any(|l| l == format!("feature {feature}")) {
            return Err(format!(
                "--describe declares the feature {feature}, which the runner lists as owed. Take it off OWED in src/bin/conformance.rs, and raise the interface's version."
            ));
        }
    }
    for feature in &spec.features {
        if !OPTIONAL.contains(&feature.as_str())
            && !OWED.contains(&feature.as_str())
            && !ours.lines().any(|l| l == format!("feature {feature}"))
        {
            return Err(format!("--describe lacks the mandatory feature {feature}"));
        }
    }
    Ok(())
}

/// The interface check (`vtium_conformance::interface`): the baselines
/// under the grammar, the worked examples, the palettes, the refusals and
/// the grammar's controls. Prints each fault, or one line when all hold.
fn check_interface(spec: &Spec, corpus: &Corpus) -> Result<bool, String> {
    let texts = texts()?;
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let check = interface::check(spec, &texts, corpus, &vtium_conformance::describe());
    let mut faults = check.faults();
    let all = scenarios::all()?;
    faults.extend(scenarios::faults(spec, &all));
    for fault in &faults {
        println!("FAIL replay-interface: {fault}");
    }
    if faults.is_empty() {
        println!(
            "{}; {} scenarios' assertions and transcripts parse",
            check.summary(),
            all.len()
        );
    }
    Ok(faults.is_empty())
}

/// `--describe` and the interface check alone.
fn interface() -> Result<bool, String> {
    let spec = spec()?;
    check_describe(&spec)?;
    check_interface(&spec, &corpus()?)
}

/// The unapproved list, `unapproved.tsv`: the cases of `corpus` and the
/// behaviour scenarios whose baselines wait for the maintainer's review,
/// each name checked to be one of them.
fn unapproved(
    corpus: &Corpus,
    scenarios: &[vtium_conformance::scenario::Scenario],
) -> Result<BTreeMap<String, String>, String> {
    let list = unapproved::parse(&read(&Path::new(TOOL).join(unapproved::FILE))?)?;
    unapproved::check(
        &list,
        |name| corpus.cases.iter().any(|c| c.name == name),
        |name| scenarios::behaviour(scenarios, name),
    )?;
    Ok(list)
}

/// Judges every case of `set` in each view against its baseline, and prints
/// each failure and each unapproved baseline that differs. Returns whether
/// every verdict holds.
fn judge_cases(set: &Corpus, unapproved: &BTreeMap<String, String>) -> Result<bool, String> {
    let mut ok = true;
    for (view, name, baseline_dir) in views(set) {
        let (mut pass, mut drift, mut fail) = (0, 0, 0);
        let cases: Vec<&runner::Case> = set
            .cases
            .iter()
            .filter(|c| view_has_baseline(set, c, baseline_dir))
            .collect();
        for case in cases.iter().copied() {
            let got = vtium_conformance::replay::run(&set.input(case, view)?);
            let baseline = set.baseline(case, baseline_dir)?;
            match (runner::judge(&got, &baseline), unapproved.get(&case.name)) {
                (Verdict::Pass, _) => pass += 1,
                (Verdict::Fail(_), Some(reason)) => {
                    drift += 1;
                    println!(
                        "unapproved {name} {}: differs from its baseline, which judges nothing until it is reviewed ({reason})",
                        case.name
                    );
                }
                (Verdict::Fail(why), None) => {
                    fail += 1;
                    ok = false;
                    println!("FAIL {name} {}: {why}", case.name);
                }
            }
        }
        let listed = cases
            .iter()
            .filter(|c| unapproved.contains_key(&c.name))
            .count();
        println!(
            "{name}: {} cases, {pass} match their baselines, {fail} FAIL, {listed} unapproved, {drift} differ from an unapproved baseline",
            cases.len()
        );
    }
    Ok(ok)
}

/// The views `set`'s cases are judged in: the screen and frame views, and
/// in a build with the bidi feature the display view, for the cases that
/// have a baseline of it.
fn views(set: &Corpus) -> Vec<(View, &'static str, &'static str)> {
    let _ = set;
    #[cfg(feature = "bidi")]
    return VIEWS.into_iter().chain([runner::DISPLAY]).collect();
    #[cfg(not(feature = "bidi"))]
    VIEWS.to_vec()
}

/// Whether `case` is judged in the view whose baselines are in `baseline_dir`:
/// every case is in the screen and frame views, and a case is in the
/// display view when `baselines-display/` holds its baseline.
fn view_has_baseline(set: &Corpus, case: &runner::Case, baseline_dir: &str) -> bool {
    VIEWS.iter().any(|(_, _, d)| *d == baseline_dir)
        || set
            .root
            .join(baseline_dir)
            .join(format!("{}.txt", case.name))
            .is_file()
}

fn run(o: &Options) -> Result<bool, String> {
    // the baselines hold what vtium-replay built with images, bidi and
    // smooth-scroll prints
    if !vtium_conformance::command::IMAGES
        || !vtium_conformance::BIDI
        || !vtium_conformance::SMOOTH_SCROLL
    {
        return Err(
            "conformance run judges vtium-replay built with images, bidi and smooth-scroll: build with --features images,bidi,smooth-scroll, as make conformance does"
                .to_owned(),
        );
    }
    let corpus = corpus()?;
    let all = scenarios::all()?;
    let unapproved = unapproved(&corpus, &all)?;
    let spec = spec()?;
    check_describe(&spec)?;
    println!("conformance: {} cases", corpus.cases.len());
    let mut ok = check_interface(&spec, &corpus)?;
    ok &= judge_cases(&corpus, &unapproved)?;
    println!(
        "chunking: seed {}, {} rounds of extra cuts",
        o.seed, o.rounds
    );
    for (view, name, baseline_dir) in views(&corpus) {
        let mut chunked = 0;
        for case in &corpus.cases {
            if !view_has_baseline(&corpus, case, baseline_dir) {
                continue;
            }
            let input = corpus.input(case, view)?;
            match chunking::check(&input, o.seed, o.rounds) {
                Ok(()) => chunked += 1,
                // the replay refuses the case: the verdicts above judged
                // the refusal
                Err(why) if why.starts_with("exits ") => {}
                Err(why) => {
                    ok = false;
                    println!("FAIL chunking {name} {}: {why}", case.name);
                }
            }
        }
        println!("chunking {name}: {chunked} cases unchanged");
    }
    let runner = runner(&spec)?;
    ok &= scenarios::judge(&runner, &all, &unapproved, o.seed, o.rounds);
    ok &= judge_testcases(&spec, o)?;
    Ok(ok)
}

/// The store of the test cases' state baselines.
fn store() -> Result<Store, String> {
    let tools = Path::new(TOOL).parent().unwrap_or(Path::new(TOOL));
    Store::open(&tools.join(TESTCASES), Item::repository())
}

/// The views a test case is judged in, each with its directory in the
/// store: the screen and frame views, and in a build with the bidi feature
/// the display view, for the test cases whose baseline of it is kept.
fn testcase_views() -> Vec<(View, &'static str)> {
    #[cfg(feature = "bidi")]
    return testcases::VIEWS
        .into_iter()
        .chain([testcases::DISPLAY])
        .collect();
    #[cfg(not(feature = "bidi"))]
    testcases::VIEWS.to_vec()
}

/// Judges every test case of the test repository in each view against its
/// state baseline, and puts each through the chunking check. Prints each
/// failure, each unapproved baseline that differs, and a summary of each
/// view apart from the corpus's. Returns whether every verdict holds.
fn judge_testcases(spec: &Spec, o: &Options) -> Result<bool, String> {
    let store = store()?;
    let list = store.unapproved()?;
    let views = testcase_views();
    println!(
        "testcases: {} test cases of tools/testcases/, in tier 1's state baselines under tools/testcases/baselines/tier1/",
        store.items.len()
    );
    let mut ok = true;
    let dirs: Vec<&str> = views.iter().map(|(_, d)| *d).collect();
    for stray in store.strays(&dirs) {
        ok = false;
        println!(
            "FAIL testcases {}: a baseline of no test case of tools/testcases/cases/cases.list. Remove it, or restore its test case.",
            stray.display()
        );
    }
    for (view, dir) in views {
        let (mut pass, mut drift, mut fail, mut chunked) = (0, 0, 0, 0);
        let required = testcases::VIEWS.iter().any(|(_, d)| *d == dir);
        let items: Vec<&Item> = store
            .items
            .iter()
            .filter(|i| required || store.path(i, dir).is_file())
            .collect();
        for item in items.iter().copied() {
            let reason = list.get(&item.id).map(String::as_str);
            let grammar = store.baseline(item, dir).ok().and_then(|text| {
                interface::check_output(spec, dir, &text, item.cols, item.rows, false)
            });
            match (store.judge(item, view, dir, reason), grammar) {
                (_, Some(fault)) => {
                    fail += 1;
                    ok = false;
                    println!(
                        "FAIL testcases {dir} {}: its baseline breaks the interface's grammar: {fault}",
                        item.id
                    );
                }
                (Outcome::Pass, None) => pass += 1,
                (Outcome::Unapproved(_), None) => {
                    drift += 1;
                    println!(
                        "unapproved testcases {dir} {}: differs from its baseline, which judges nothing until it is reviewed ({})",
                        item.id,
                        reason.unwrap_or_default()
                    );
                }
                (Outcome::Fail(why), None) => {
                    fail += 1;
                    ok = false;
                    println!("FAIL testcases {dir} {}: {why}", item.id);
                }
            }
            match chunking::check(&store.input(item, view), o.seed, o.rounds) {
                Ok(()) => chunked += 1,
                // the replay refuses the test case: the verdict above
                // judged the refusal
                Err(why) if why.starts_with("exits ") => {}
                Err(why) => {
                    ok = false;
                    println!("FAIL chunking testcases {dir} {}: {why}", item.id);
                }
            }
        }
        let listed = items.iter().filter(|i| list.contains_key(&i.id)).count();
        println!(
            "testcases {dir}: {} test cases, {pass} match their baselines, {fail} FAIL, {listed} unapproved, {drift} differ from an unapproved baseline; {chunked} unchanged by extra cuts",
            items.len()
        );
    }
    Ok(ok)
}

/// `conformance testcases --write [--replace] --date DATE [ID...]`: writes the state
/// baselines of the test cases named, or of every test case with no
/// baseline when none is named, from vtium-replay built as make
/// conformance builds it. A new baseline goes on the store's unapproved
/// list, with DATE in its reason. `--replace` rewrites existing
/// baselines, and needs the test cases named.
fn testcases_command(args: &[String]) -> Result<bool, String> {
    if !vtium_conformance::command::IMAGES
        || !vtium_conformance::BIDI
        || !vtium_conformance::SMOOTH_SCROLL
    {
        return Err(
            "conformance testcases writes what vtium-replay built with images, bidi and smooth-scroll prints: build with --features images,bidi,smooth-scroll, as make conformance-testcases-write does"
                .to_owned(),
        );
    }
    let [flag, rest @ ..] = args else {
        return Err(USAGE.to_owned());
    };
    if flag != "--write" {
        return Err(USAGE.to_owned());
    }
    let (mut replace, mut date, mut ids) = (false, None, Vec::new());
    let mut it = rest.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--replace" => replace = true,
            "--date" => date = it.next(),
            a if a.starts_with("--") => return Err(format!("unknown option {a}\n{USAGE}")),
            id => ids.push(id.to_owned()),
        }
    }
    // the day goes into each new line of the unapproved list; the tool
    // reads no clock, so make conformance-testcases-write passes it
    let date = date
        .filter(|d| {
            d.len() == 10
                && d.bytes().enumerate().all(|(i, b)| {
                    if i == 4 || i == 7 {
                        b == b'-'
                    } else {
                        b.is_ascii_digit()
                    }
                })
        })
        .ok_or("`--write` takes the day the baselines are written, as --date YYYY-MM-DD")?;
    if replace && ids.is_empty() {
        return Err("`--write --replace` rewrites the baselines of the test cases it names, and names none.".to_owned());
    }
    let store = store()?;
    let items: Vec<&Item> = if ids.is_empty() {
        store
            .items
            .iter()
            .filter(|i| !store.path(i, testcases::VIEWS[0].1).exists())
            .collect()
    } else {
        ids.iter()
            .map(|id| {
                store.items.iter().find(|i| &i.id == id).ok_or_else(|| {
                    format!("No test case is named {id}. A test case's id is its line in tools/testcases/cases/cases.list.")
                })
            })
            .collect::<Result<_, _>>()?
    };
    let reason = testcases::recorded(date);
    for item in &items {
        let (written, listed) = store.write(item, replace, &reason)?;
        for path in written {
            println!("wrote {}", path.display());
        }
        if listed {
            println!("listed {} in {}", item.id, unapproved::FILE);
        }
    }
    println!("{} test cases written", items.len());
    Ok(true)
}

/// vtium-replay's code as the scenarios meet it, with the fixtures in
/// `fixtures/`.
fn runner(spec: &Spec) -> Result<Runner<'_>, String> {
    Runner::new(
        spec,
        &vtium_conformance::describe(),
        Path::new(TOOL).join("fixtures"),
    )
}

/// `conformance scenarios ...`, which plays the scenarios through
/// vtium-replay built with images, the build their transcripts hold.
fn scenario_command(args: &[String]) -> Result<bool, String> {
    if !vtium_conformance::command::IMAGES {
        return Err(
            "conformance scenarios plays vtium-replay built with images: build with --features images, as make conformance does"
                .to_owned(),
        );
    }
    let spec = spec()?;
    let o = options(&[])?;
    scenarios::command(&runner(&spec)?, args, o.seed, o.rounds)
}

/// Writes every synthetic case under the directory named, from the
/// generator's recipes and its inputs under `generator/`, and prints the
/// lines `cases.list` takes.
fn write_cases(o: &Options) -> Result<bool, String> {
    let [dir] = &o.rest[..] else {
        return Err(USAGE.to_owned());
    };
    let inputs = Inputs::read(&Path::new(TOOL).join("generator"))?;
    print!(
        "{}",
        generate::write(Path::new(dir), &generate::cases(&inputs))?
    );
    Ok(true)
}

/// `conformance cases --bin NAME DIR`: writes the replay input of the
/// case NAME of `corpus/cases.list` into DIR as the files
/// vtium-replay reads (`Corpus::write_input`), and prints the command line
/// of each view the runner judges the case in, with the baseline it judges
/// that view by.
fn cases_command(args: &[String]) -> Result<bool, String> {
    let [flag, name, dir] = args else {
        return Err(format!(
            "`conformance cases --bin` takes a case's name and a directory.\n{USAGE}"
        ));
    };
    if flag != "--bin" {
        return Err(format!("unknown option {flag}\n{USAGE}"));
    }
    let set = corpus()?;
    let case = set.find(name)?;
    let written = set.write_input(case, Path::new(dir))?;
    let (bin, cuts) = (written.bin.display(), written.cuts.display());
    match &written.fixtures {
        Some(files) => println!(
            "wrote {bin} and {cuts}, with the fixtures in {}",
            files.display()
        ),
        None => println!("wrote {bin} and {cuts}"),
    }
    println!(
        "Each line below plays the case in one view. Build vtium-replay as make conformance does, with --features images,bidi,smooth-scroll, so that it prints what the baselines hold."
    );
    for (flag, view, baseline_dir) in [
        ("", "screen", "baselines"),
        ("--frame ", "frame", "baselines-frame"),
        ("--display ", "display", "baselines-display"),
    ] {
        let baseline = set
            .root
            .join(baseline_dir)
            .join(format!("{}.txt", case.name));
        if baseline.is_file() {
            println!(
                "The {view} view, which the runner judges against {}:\nvtium-replay {flag}{} {} {bin} {cuts}",
                baseline.display(),
                case.cols,
                case.rows
            );
        }
    }
    println!(
        "The runner masks each nonzero changed count and each placement's changed flag before it compares. Those can differ from the baseline and still pass."
    );
    Ok(true)
}

/// The capability list judged through the capability scenarios under
/// `scenarios/` (ADR-1504 D4): a scenario whose capability the list does
/// not name, a name no scenario declares, and a verdict that disagrees
/// with the list each fail the run.
fn probes() -> Result<bool, String> {
    let spec = spec()?;
    let caps = vtium_conformance::coverage::capabilities(&read(
        &Path::new(TOOL).join("capabilities.list"),
    )?)?;
    let report = capability::judge(&caps, &scenarios::all()?, &runner(&spec)?, &BUILD)?;
    for line in &report.lines {
        println!("{line}");
    }
    let count = |s: &str| caps.iter().filter(|c| c.status == s).count();
    println!(
        "{} capabilities, each judged by its scenario under {}/: {} work, {} missing; {} disagree with the list",
        caps.len(),
        scenarios::DIR,
        count("works"),
        count("missing"),
        report.failures
    );
    Ok(report.failures == 0)
}

/// The repository whose issues the capability list and ADR-1000 name.
const REPO: &str = "vtium/vtium";

/// Runs `gh` with these arguments and returns each line it prints.
fn gh(args: &[&str]) -> Result<Vec<String>, String> {
    let out = std::process::Command::new("gh")
        .args(args)
        .args(["--repo", REPO])
        .output()
        .map_err(|e| format!("cannot start gh: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "gh {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect())
}

/// The state of every issue on vtium/vtium, in one `gh` call, and the
/// numbers of its pull requests, in a second one made only when a number
/// is not an issue.
fn issue_states(
    named: impl IntoIterator<Item = u32>,
) -> Result<impl Fn(u32) -> issues::State, String> {
    use issues::State;
    let mut states: BTreeMap<u32, State> = BTreeMap::new();
    let lines = gh(&[
        "issue",
        "list",
        "--state",
        "all",
        "--limit",
        "100000",
        "--json",
        "number,state",
        "--jq",
        r#".[] | "\(.number) \(.state)""#,
    ])?;
    for line in &lines {
        let (number, state) = line
            .split_once(' ')
            .and_then(|(n, s)| Some((n.parse::<u32>().ok()?, s)))
            .ok_or_else(|| format!("gh issue list printed {line:?}"))?;
        let state = if state == "OPEN" {
            State::Open
        } else {
            State::Closed
        };
        states.insert(number, state);
    }
    if states.is_empty() {
        return Err(format!("gh issue list found no issue on {REPO}"));
    }
    if named.into_iter().any(|n| !states.contains_key(&n)) {
        let lines = gh(&[
            "pr",
            "list",
            "--state",
            "all",
            "--limit",
            "100000",
            "--json",
            "number",
            "--jq",
            ".[].number",
        ])?;
        for line in &lines {
            let n = line
                .parse::<u32>()
                .map_err(|_| format!("gh pr list printed {line:?}"))?;
            states.insert(n, State::PullRequest);
        }
    }
    Ok(move |n| states.get(&n).copied().unwrap_or(State::Missing))
}

/// Holds the capability list and ADR-1000's issue column to GitHub. Every
/// issue that a missing capability names must be open, since the issue's
/// work makes the capability work. ADR-1000's rows must agree with the
/// issues they name, by the rules in `issues`.
fn issues() -> Result<bool, String> {
    let caps = vtium_conformance::coverage::capabilities(&read(
        &Path::new(TOOL).join("capabilities.list"),
    )?)?;
    let mut owed: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for cap in caps.iter().filter(|c| c.status == "missing") {
        let n = cap
            .issue
            .strip_prefix('#')
            .and_then(|n| n.parse::<u32>().ok())
            .ok_or_else(|| {
                format!(
                    "capabilities.list: the missing capability {} names {:?}, which is not an issue written as #N",
                    cap.name, cap.issue
                )
            })?;
        owed.entry(n).or_default().push(cap.name.clone());
    }
    let adr = Path::new(TOOL).join("../../docs/architecture/term");
    let mut rows = Vec::new();
    for name in ["ADR-1000-features.tsv", "ADR-1000-modes.tsv"] {
        rows.extend(issues::rows(name, &read(&adr.join(name))?)?);
    }
    let named: Vec<u32> = owed
        .keys()
        .copied()
        .chain(rows.iter().flat_map(|r| r.issues.iter().copied()))
        .collect();
    let state = issue_states(named)?;
    let mut failures = 0usize;
    for (n, names) in &owed {
        if state(*n) != issues::State::Open {
            failures = failures.saturating_add(1);
            println!(
                "FAIL Issue #{n} is not open, and capabilities.list still says it owes {}. Set each capability that works to works, or name the open issue that owes it.",
                names.join(", ")
            );
        }
    }
    for message in issues::check(&rows, &state) {
        failures = failures.saturating_add(1);
        println!("FAIL {message}");
    }
    let to_close = issues::to_close(&rows, &state);
    for message in &to_close {
        println!("CLOSE {message}");
    }
    println!(
        "issues: {} named by capabilities.list, {} ADR-1000 rows read, {failures} failed, {} for the next stage to close",
        owed.len(),
        rows.len(),
        to_close.len()
    );
    Ok(failures == 0)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = if args.first().is_some_and(|a| a == "scenarios") {
        scenario_command(args.get(1..).unwrap_or_default())
    } else if args.first().is_some_and(|a| a == "cases") {
        cases_command(args.get(1..).unwrap_or_default())
    } else if args.first().is_some_and(|a| a == "testcases") {
        testcases_command(args.get(1..).unwrap_or_default())
    } else {
        options(&args).and_then(|mut o| {
            let command = if o.rest.is_empty() {
                "run".to_owned()
            } else {
                o.rest.remove(0)
            };
            match command.as_str() {
                "run" if o.rest.is_empty() => run(&o),
                "generate" => write_cases(&o),
                "interface" if o.rest.is_empty() => interface(),
                "probes" if o.rest.is_empty() => probes(),
                "issues" if o.rest.is_empty() => issues(),
                _ => Err(USAGE.to_owned()),
            }
        })
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(why) => {
            eprintln!("conformance: {why}");
            ExitCode::from(2)
        }
    }
}
