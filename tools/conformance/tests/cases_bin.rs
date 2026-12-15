//! `conformance cases --bin`: the files it writes for vtium-replay are the
//! input the runner replays for that case, so a case run by hand and the
//! case the runner judges cannot drift apart.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use vtium_conformance::replay;
use vtium_conformance::runner::{self, Corpus};
use vtium_conformance::view::View;

#[path = "common/scratch.rs"]
mod scratch;
use scratch::Scratch;

const TOOL: &str = env!("CARGO_MANIFEST_DIR");

/// Tier 1's case list, as the runner opens it.
fn corpus() -> Corpus {
    Corpus::open(&Path::new(TOOL).join("corpus")).unwrap_or_else(|e| panic!("corpus: {e}"))
}

/// Each file of a fixture directory, by name, with its bytes.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return BTreeMap::new();
    };
    entries
        .map(|e| {
            let path = e
                .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
                .path();
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            (name, bytes)
        })
        .collect()
}

/// The views the runner judges a case in: the display view too in a build
/// with bidi, when the case has a baseline of it.
fn views(set: &Corpus, case: &runner::Case) -> Vec<(View, &'static str)> {
    let both = [(View::Screen, ""), (View::Frame, "--frame")];
    #[cfg(feature = "bidi")]
    if set
        .root
        .join("baselines-display")
        .join(format!("{}.txt", case.name))
        .is_file()
    {
        return both
            .into_iter()
            .chain([(View::Display, "--display")])
            .collect();
    }
    let _ = (set, case);
    both.to_vec()
}

// Every case of tier 1's case list, readable or a stream, is written as the stream, cuts and fixtures the runner feeds the
// replay. vtium-replay, given the written files on its command line,
// prints in each view what the runner's replay of that case prints.
#[test]
fn each_case_written_for_vtium_replay_is_the_input_the_runner_replays() {
    let out = Scratch::new("cases-bin-each");
    let mut readable = 0usize;
    let mut fixtures = 0usize;
    let set = &corpus();
    for case in &set.cases {
        let want = set
            .input(case, View::Screen)
            .unwrap_or_else(|e| panic!("{e}"));
        let written = set
            .write_input(case, &out)
            .unwrap_or_else(|e| panic!("{}: {e}", case.name));
        assert_eq!(written.bin, out.join(format!("{}.bin", case.name)));
        assert_eq!(written.cuts, out.join(format!("{}.cuts", case.name)));
        let data = std::fs::read(&written.bin).unwrap_or_else(|e| panic!("{e}"));
        assert!(
            data == want.data,
            "{}: the written stream differs from the stream the runner replays",
            case.name
        );
        let cuts = std::fs::read(&written.cuts).unwrap_or_else(|e| panic!("{e}"));
        let cuts = replay::cuts(&cuts, data.len())
            .unwrap_or_else(|f| panic!("{}: {}", case.name, f.message));
        assert_eq!(cuts, want.cuts, "{}: the written cuts", case.name);
        let theirs = files(&want.fixtures);
        assert_eq!(
            files(&replay::Input::fixtures_for(&written.bin)),
            theirs,
            "{}: the written fixtures",
            case.name
        );
        if !theirs.is_empty() {
            fixtures += 1;
        }
        if set
            .root
            .join("cases")
            .join(format!("{}.case", case.name))
            .is_file()
        {
            readable += 1;
        }
        for (view, flag) in views(set, case) {
            let mut args: Vec<String> = flag
                .split_whitespace()
                .map(str::to_owned)
                .chain([case.cols.to_string(), case.rows.to_string()])
                .collect();
            args.push(written.bin.display().to_string());
            args.push(written.cuts.display().to_string());
            let by_hand = vtium_conformance::main(&args);
            let runner = replay::run(&set.input(case, view).unwrap_or_else(|e| panic!("{e}")));
            assert!(
                by_hand == runner,
                "{} in the view {view:?}: vtium-replay {} prints what the runner's replay does not",
                case.name,
                args.join(" ")
            );
        }
    }
    // the readable cases and the cases with fixtures all went through the
    // check above
    assert!(readable > 100, "{readable} readable cases");
    assert!(fixtures > 10, "{fixtures} cases with fixtures");
}

// A name that no cases.list holds is refused with where the names are, and
// with the command for a behaviour scenario, whose name is often meant.
#[test]
fn an_unknown_case_name_says_where_the_case_names_are() {
    let corpus = corpus();
    let Err(why) = corpus.find("key-no-such-case") else {
        panic!("key-no-such-case is found");
    };
    assert!(
        why.starts_with("No case is named key-no-such-case."),
        "{why}"
    );
    for want in ["corpus/cases.list", "conformance scenarios --bin"] {
        assert!(why.contains(want), "{want:?} is not in {why:?}");
    }
    let case = corpus.find("alt-bce").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(case.name, "alt-bce");
}

// The command line: `conformance cases --bin NAME DIR` writes the files
// and prints the vtium-replay line of each view the runner judges; an
// unknown name exits 2 with the reason.
#[test]
fn conformance_cases_bin_writes_the_files_and_prints_how_to_play_them() {
    let out = Scratch::new("cases-bin-command");
    let run = |name: &str| {
        Command::new(env!("CARGO_BIN_EXE_conformance"))
            .args(["cases", "--bin", name])
            .arg(&*out)
            .output()
            .unwrap_or_else(|e| panic!("conformance: {e}"))
    };
    let done = run("kitty-upload-file");
    let stdout = String::from_utf8_lossy(&done.stdout);
    assert!(
        done.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&done.stderr)
    );
    let bin = out.join("kitty-upload-file.bin");
    let cuts = out.join("kitty-upload-file.cuts");
    assert!(bin.is_file() && cuts.is_file(), "{stdout}");
    assert!(
        out.join("kitty-upload-file.files").is_dir(),
        "the fixtures are not written:\n{stdout}"
    );
    let case = corpus()
        .find("kitty-upload-file")
        .unwrap_or_else(|e| panic!("{e}"))
        .clone();
    for flag in ["", "--frame "] {
        let line = format!(
            "vtium-replay {flag}{} {} {} {}",
            case.cols,
            case.rows,
            bin.display(),
            cuts.display()
        );
        assert!(
            stdout.lines().any(|l| l == line),
            "no line {line:?} in:\n{stdout}"
        );
    }
    assert!(
        stdout.contains("corpus/baselines/kitty-upload-file.txt"),
        "{stdout}"
    );

    let refused = run("key-no-such-case");
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.starts_with("conformance: No case is named key-no-such-case."),
        "{stderr}"
    );
}
