//! Runs the stores' steps: one thread for each build, side by side. The
//! stores whose baselines tests write share one cargo-nextest run, which
//! builds each test binary once and runs the tests in parallel. The stores
//! of one other build run one after another. Each build writes what its
//! commands print to a log of its own.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use vtium_unapproved::stores::{Step, Store};

/// The variable that makes a store's tests write their baselines.
const BLESS: &str = "VTIUM_CONFIG_BLESS";

/// What one store's step came to: none when it ran to its end, or why it
/// failed.
pub type Outcome<'a> = (&'a Store, Option<String>);

/// Runs the steps of `stores` in the tree at `root`, each build's output
/// in `logs`, and gives each store's outcome in the order of `stores`; a
/// store with no step has nothing that fails.
pub fn run<'a>(root: &Path, logs: &Path, stores: &[&'a Store]) -> Vec<Outcome<'a>> {
    let mut builds: BTreeMap<&str, Vec<&Store>> = BTreeMap::new();
    for s in stores {
        if let Some(build) = s.build() {
            builds.entry(build).or_default().push(s);
        }
    }
    let done: Vec<Outcome<'_>> = std::thread::scope(|scope| {
        let threads: Vec<_> = builds
            .into_iter()
            .map(|(build, stores)| {
                let log = logs.join(format!("{build}.log"));
                scope.spawn(move || {
                    if build == "tests" {
                        tests(root, &log, &stores)
                    } else {
                        steps(root, &log, &stores)
                    }
                })
            })
            .collect();
        threads
            .into_iter()
            .flat_map(|t| t.join().unwrap_or_default())
            .collect()
    });
    stores
        .iter()
        .map(|s| {
            let failed = done
                .iter()
                .find(|(d, _)| std::ptr::eq(*d, *s))
                .and_then(|(_, f)| f.clone());
            (*s, failed)
        })
        .collect()
}

/// Runs `command` from `root` with its output in the log `log`, which it
/// starts or adds to, and says whether it exited 0.
fn command(root: &Path, log: &Path, command: &mut Command) -> Result<(), String> {
    let shown = format!("{command:?}");
    println!("bless: {shown}, its output in {}", log.display());
    let file = File::options()
        .create(true)
        .append(true)
        .open(log)
        .map_err(|e| format!("cannot write {}: {e}", log.display()))?;
    let err = file
        .try_clone()
        .map_err(|e| format!("cannot write {}: {e}", log.display()))?;
    let status = command
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(file)
        .stderr(err)
        .status()
        .map_err(|e| format!("cannot run {shown}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{shown} failed; see {}", log.display()))
    }
}

/// The stores of one build, one after another.
fn steps<'a>(root: &Path, log: &Path, stores: &[&'a Store]) -> Vec<Outcome<'a>> {
    let _ = std::fs::remove_file(log);
    stores
        .iter()
        .map(|s| {
            let failed = match &s.step {
                Step::Make { targets, .. } => targets
                    .iter()
                    .try_for_each(|t| command(root, log, Command::new("make").arg(t)))
                    .err(),
                Step::Transcripts { .. } => match unwritten_transcripts(root) {
                    Ok(names) if names.is_empty() => None,
                    Ok(names) => command(
                        root,
                        log,
                        Command::new("make")
                            .arg("conformance-scenarios-write")
                            .arg(format!("NAMES={}", names.join(" "))),
                    )
                    .err(),
                    Err(e) => Some(e),
                },
                Step::Tests { .. } | Step::None(_) => None,
            };
            (*s, failed)
        })
        .collect()
}

/// The stores whose tests write their baselines, in one cargo-nextest run
/// with `VTIUM_CONFIG_BLESS` set.
fn tests<'a>(root: &Path, log: &Path, stores: &[&'a Store]) -> Vec<Outcome<'a>> {
    let _ = std::fs::remove_file(log);
    let mut packages: Vec<&str> = Vec::new();
    let mut filters: Vec<String> = Vec::new();
    for s in stores {
        if let Step::Tests {
            package,
            binary,
            test,
            with,
        } = &s.step
        {
            for p in std::iter::once(package).chain(with) {
                if !packages.contains(&p.as_str()) {
                    packages.push(p);
                }
            }
            let mut filter = format!("package(={package})");
            if let Some(b) = binary {
                filter.push_str(&format!(" & binary(={b})"));
            }
            if let Some(t) = test {
                filter.push_str(&format!(" & test({t})"));
            }
            filters.push(format!("({filter})"));
        }
    }
    let mut nextest = Command::new("cargo");
    nextest
        .args(["nextest", "run", "--no-fail-fast", "--no-tests=pass"])
        .args(packages.iter().flat_map(|p| ["-p", p]))
        .args(["-E", &filters.join(" | ")])
        .env(BLESS, "1");
    let ran = command(root, log, &mut nextest);
    let printed = std::fs::read_to_string(log).unwrap_or_default();
    let failed = failures(&printed, &packages);
    stores
        .iter()
        .map(|s| {
            let mine: Vec<String> = failed
                .iter()
                .filter(|(pkg, bin, test)| runs(s, pkg, bin.as_deref(), test))
                .map(|(pkg, bin, test)| match bin {
                    Some(bin) => format!("{pkg}::{bin} {test}"),
                    None => format!("{pkg} {test}"),
                })
                .collect();
            let why = match (&ran, mine.is_empty(), failed.is_empty()) {
                (Ok(()), _, _) | (Err(_), true, false) => None,
                (Err(e), true, true) => Some(format!(
                    "cargo-nextest stopped before a test failed, as when a test binary does not build: {e}"
                )),
                (Err(_), false, _) => Some(format!(
                    "{} failed; see {}",
                    mine.join(", "),
                    log.display()
                )),
            };
            (*s, why)
        })
        .collect()
}

/// Whether the store `s` runs the test `test` of the binary `bin` of the
/// package `pkg`; `bin` is none for a library's own tests.
fn runs(s: &Store, pkg: &str, bin: Option<&str>, test: &str) -> bool {
    match &s.step {
        Step::Tests {
            package,
            binary,
            test: wanted,
            ..
        } => {
            package == pkg
                && binary.as_deref().is_none_or(|b| bin == Some(b))
                && wanted.as_ref().is_none_or(|w| test.contains(w.as_str()))
        }
        _ => false,
    }
}

/// The tests that cargo-nextest's output `printed` reports as failed, each
/// as its package, its binary and its test's name, once each. A line of
/// a failed test starts with its status, such as `FAIL` or `SIGSEGV`, and
/// names the binary as `package::binary`, or as `package` alone for a
/// library's own tests, followed by the test.
fn failures(printed: &str, packages: &[&str]) -> Vec<(String, Option<String>, String)> {
    const FAILED: &[&str] = &["FAIL", "TIMEOUT", "ABORT", "LEAK-FAIL"];
    let mut out: Vec<(String, Option<String>, String)> = Vec::new();
    for line in printed.lines() {
        let line = line.trim_start();
        let status = line.split_whitespace().next().unwrap_or("");
        if !(FAILED.contains(&status) || status.starts_with("SIG")) || !line.contains('[') {
            continue;
        }
        let mut words = line.split_whitespace();
        let Some((pkg, bin)) = words.find_map(|w| {
            let (pkg, bin) = w.split_once("::").map_or((w, None), |(p, b)| (p, Some(b)));
            packages.contains(&pkg).then_some((pkg, bin))
        }) else {
            continue;
        };
        let Some(test) = words.next() else {
            continue;
        };
        let found = (pkg.to_owned(), bin.map(str::to_owned), test.to_owned());
        if !out.contains(&found) {
            out.push(found);
        }
    }
    out
}

/// Each behaviour scenario of tier 1, `tools/conformance/scenarios/
/// NAME.scenario`, that has no transcript beside it. A scenario that
/// declares a capability is judged by its assertions and has none; its
/// file carries the capability's name, the first word of a line of
/// `capabilities.list`.
pub fn unwritten_transcripts(root: &Path) -> Result<Vec<String>, String> {
    let tool = root.join("tools/conformance");
    let read = |p: PathBuf| {
        std::fs::read_to_string(&p).map_err(|e| format!("cannot read {}: {e}", p.display()))
    };
    let capabilities = read(tool.join("capabilities.list"))?;
    let capabilities: Vec<&str> = capabilities
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_whitespace().next())
        .collect();
    let dir = tool.join("scenarios");
    let entries =
        std::fs::read_dir(&dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            name.strip_suffix(".scenario").map(str::to_owned)
        })
        .filter(|n| !capabilities.contains(&n.as_str()))
        .filter(|n| !dir.join(format!("{n}.transcript")).exists())
        .collect();
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vtium_unapproved::stores::Stores;

    /// The stores of a crate `app` with a tab of its own, as its
    /// declaration would hold them.
    fn stores() -> Vec<Store> {
        let store = |name: &str, step: &str| {
            format!(
                "[{name}]\nsource = snapshots\nkind = screen\nkey = name\nbaselines = {name}/*.txt\nlist = {name}/unapproved.tsv\nwrite = tests\n{step}\n"
            )
        };
        let text = [
            store("tab-flow", "package = app-tab-flow"),
            store("scenarios", "package = app\nbinary = scenarios"),
            store("screens", "package = app\nbinary = screens"),
            store(
                "acceptance",
                "package = app\nbinary = scenarios\ntest = every_use_case",
            ),
        ]
        .concat();
        Stores::read(vec!["app/baseline-stores.conf".to_owned()], |_| {
            Ok(text.clone())
        })
        .expect("the declaration reads")
        .stores
    }

    #[test]
    fn a_failed_test_is_read_from_nextest_s_lines_once_and_given_to_its_store() {
        let printed = "\
    Starting 40 tests across 9 binaries
        PASS [   0.004s] (1/40) app-tab-flow::paths shows_paths
        FAIL [   0.010s] (2/40) app-tab-flow tests::a_unit_test
     SIGSEGV [   1.000s] (3/40) app::scenarios every_use_case_does_what_the_person_asked
        FAIL [   0.200s] (4/40) app::screens each_screen_at_its_sizes
     Summary [   9.000s] 40 tests run: 37 passed, 3 failed
        FAIL [   0.010s] (2/40) app-tab-flow tests::a_unit_test
        FAIL [   0.010s] (5/40) some-other-crate::x y
";
        let stores = stores();
        let packages = ["app-tab-flow", "app"];
        let failed = failures(printed, &packages);
        let names: Vec<String> = failed
            .iter()
            .map(|(p, b, t)| format!("{p} {b:?} {t}"))
            .collect();
        assert_eq!(
            names,
            [
                "app-tab-flow None tests::a_unit_test",
                "app Some(\"scenarios\") every_use_case_does_what_the_person_asked",
                "app Some(\"screens\") each_screen_at_its_sizes",
            ]
        );
        let store_of = |(p, b, t): &(String, Option<String>, String)| {
            stores
                .iter()
                .filter(|s| runs(s, p, b.as_deref(), t))
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(store_of(&failed[0]), ["tab-flow"]);
        assert_eq!(store_of(&failed[1]), ["scenarios", "acceptance"]);
        assert_eq!(store_of(&failed[2]), ["screens"]);
        let scenarios = &stores[1];
        assert!(runs(
            scenarios,
            "app",
            Some("scenarios"),
            "every_screen_fits_works_at_80x25_and_reads_without_color"
        ));
        assert!(runs(
            scenarios,
            "app",
            Some("scenarios"),
            "every_key_in_every_state_keeps_the_rules"
        ));
        assert!(!runs(scenarios, "app", Some("screens"), "map"));
    }

    #[test]
    fn a_behaviour_scenario_without_a_transcript_is_unwritten() {
        let root =
            std::env::temp_dir().join(format!("vtium-bless-transcripts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("tools/conformance/scenarios");
        std::fs::create_dir_all(&dir).expect("the folder is made");
        std::fs::write(
            root.join("tools/conformance/capabilities.list"),
            "# NAME STATUS\nbidi works -\n",
        )
        .expect("written");
        for f in [
            "bidi.scenario",
            "key-new.scenario",
            "key-old.scenario",
            "key-old.transcript",
            "README.md",
        ] {
            std::fs::write(dir.join(f), "").expect("written");
        }
        assert_eq!(
            unwritten_transcripts(&root).expect("the folder reads"),
            ["key-new"]
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
