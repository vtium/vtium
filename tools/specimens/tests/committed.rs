//! The committed specimens against a fresh drawing of them, so `cargo test`
//! fails on a change that moves an accepted profile until the moved files
//! are committed. A provisional profile's drift is printed and fails
//! nothing.
//!
//! `cargo test` fetches no fonts, so it generates no glyphs for the
//! profiles drawn from them: those a default install draws in the built-in
//! look default, 640x480, 640x480-gray16, 800x480 and 1366x768; the outline
//! profiles 1920x1080 and 2560x1440; and 320x240-tiny5. It names CI's
//! specimens job, which runs `make specimens-fonts` and then `make
//! specimens-check`, as the job that draws and judges those seven, and
//! `check` skips them here for that reason. It still judges their
//! text files. The second test fails if CI's workflow stops running that
//! job wherever it runs `cargo test`, or lets it pass without judging, so
//! the name this test gives is always a job that judges.
//!
//! CI skips a change to pages alone, files under `docs/` among them. The
//! second test checks that such a change never edits what the job judges:
//! both triggers carry one list of paths, so the job runs wherever `cargo
//! test` runs, and `tools/ci/pages.tsv` marks every file under
//! `docs/specimens/` but `provisional.tsv` as generated, so the Docs
//! workflow fails a change to pages alone that edits one.

use std::path::Path;

use vtium_specimens::draw::{Absent, Sources};

/// The id, in `.github/workflows/ci.yml`, of the job that draws and judges
/// the profiles this test cannot draw. A macro, so that `JUDGE` is built
/// from it and renaming the job on either side fails the second test.
macro_rules! job {
    () => {
        "specimens"
    };
}

/// The job that draws and judges the profiles this test cannot draw.
const JUDGE: &str = concat!("`make specimens-check` in CI's ", job!(), " job");

#[test]
fn every_accepted_specimen_matches_its_drawing() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/specimens");
    let sources = Sources {
        default: Err(Absent::JudgedBy(JUDGE)),
        desktop: Err(Absent::JudgedBy(JUDGE)),
        tiny5: Err(Absent::JudgedBy(JUDGE)),
    };
    let faults = vtium_specimens::check::check(&dir, &sources).unwrap();
    for s in &faults.skipped {
        println!("skipped {s}");
    }
    for d in &faults.drift {
        println!("drift in a provisional profile: {d}");
    }
    assert!(
        !faults.failed(),
        "specimens: {:?}\nsimulations: {:?}\n`make specimens` redraws them",
        faults.goldens,
        faults.simulations
    );
}

/// The lines of the block that `header` opens in `lines`: the header and
/// each line after it up to the next line, not blank and not a comment,
/// indented no deeper than the header, without the blank lines and
/// comments at its end. `None` when no line is `header`.
fn block<'a>(lines: &[&'a str], header: &str) -> Option<Vec<&'a str>> {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let at = lines.iter().position(|l| *l == header)?;
    let depth = indent(header);
    let body = lines[at + 1..].iter().take_while(|l| {
        let t = l.trim();
        t.is_empty() || t.starts_with('#') || indent(l) > depth
    });
    let mut block: Vec<&str> = std::iter::once(lines[at]).chain(body.copied()).collect();
    while block.len() > 1
        && block
            .last()
            .is_some_and(|l| l.trim().is_empty() || l.trim().starts_with('#'))
    {
        block.pop();
    }
    Some(block)
}

/// The keys a line of a block sets, a list item's included.
fn key(line: &str) -> &str {
    let t = line.trim_start();
    t.strip_prefix("- ").unwrap_or(t)
}

// The job the first test names runs in CI on every pull request and on each
// push to main that reaches more than the pages, as the other jobs do, and
// a change to pages alone cannot edit a specimen. In its own steps the job
// fetches the pinned fonts and then runs the check, and nothing in it skips
// the job or a step or lets either fail without failing the workflow.
#[test]
fn ci_runs_the_job_that_judges_what_cargo_test_skips() {
    let ci = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/ci.yml");
    let ci = std::fs::read_to_string(&ci).unwrap();
    let lines: Vec<&str> = ci.lines().collect();
    let on = block(&lines, "on:").expect("ci.yml has no `on:` block");
    let pull = block(&on, "  pull_request:").expect("ci.yml must run on pull requests");
    let push = block(&on, "  push:").expect("ci.yml must run on pushes to main");
    assert!(
        push.get(1) == Some(&"    branches: [main]") && push[2..] == pull[1..],
        "ci.yml must run on each push to main and each pull request, with one list of paths: {on:?}"
    );
    let pages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ci/pages.tsv");
    let pages = std::fs::read_to_string(&pages).unwrap();
    let rows: Vec<Vec<&str>> = pages
        .lines()
        .skip(1)
        .map(|l| l.split('\t').collect())
        .collect();
    let generated = rows
        .iter()
        .any(|r| r.get(..2) == Some(&["docs/specimens/**", "generated"][..]));
    // tools/ci/pages lets a row that names a file exactly set aside the
    // generated row; only the hand-written list may be such a file.
    let named: Vec<&str> = rows
        .iter()
        .map(|r| r[0])
        .filter(|p| p.starts_with("docs/specimens/") && !p.contains('*'))
        .collect();
    assert!(
        generated && named.iter().all(|p| *p == "docs/specimens/provisional.tsv"),
        "tools/ci/pages.tsv must mark every file under docs/specimens/ but provisional.tsv as generated, \
         so a change to pages alone, which CI skips, cannot edit a specimen: generated row {generated}, \
         rows naming a file there {named:?}"
    );
    let jobs = block(&lines, "jobs:").expect("ci.yml has no `jobs:` block");
    let header = concat!("  ", job!(), ":");
    let job = block(&jobs, header).unwrap_or_else(|| panic!("ci.yml has no job {header}"));
    for line in &job {
        let k = key(line);
        assert!(
            !k.starts_with("if:") && !k.starts_with("continue-on-error:"),
            "the job {} must not skip or excuse itself or a step: {line}",
            job!()
        );
    }
    let runs: Vec<&str> = job
        .iter()
        .filter_map(|l| key(l).strip_prefix("run: "))
        .collect();
    let at = |cmd: &str| runs.iter().position(|r| *r == cmd);
    let fonts = at("make specimens-fonts");
    let check = at("make specimens-check");
    assert!(
        fonts.is_some() && check.is_some() && fonts < check,
        "the job {} must run `make specimens-fonts` and then `make specimens-check`: {runs:?}",
        job!()
    );
}
