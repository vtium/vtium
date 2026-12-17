//! Every store of baselines that keeps an unapproved list, and the step
//! that writes its baselines again: one table, [`STORES`]. A test holds the
//! table to the lists that git tracks, so a new store cannot be left out.

/// How a store's baselines are written again from vtium's output.
#[derive(Debug)]
pub enum Step {
    /// Tests that write the store's baselines when `VTIUM_CONFIG_BLESS` is
    /// set: those of `package`, narrowed to the test binary `binary` and
    /// to the tests whose names hold `test`. `with` names the packages the
    /// tests need built beside them. Every store of this kind runs in one
    /// cargo-nextest run, which builds each test binary once.
    Tests {
        package: &'static str,
        binary: Option<&'static str>,
        test: Option<&'static str>,
        with: &'static [&'static str],
    },
    /// Make targets, run one after another. Stores whose steps share the
    /// build `build` run one after another, after the stores before them
    /// in the table.
    Make {
        build: &'static str,
        targets: &'static [&'static str],
    },
    /// `make conformance-scenarios-write` for each behaviour scenario of
    /// tier 1 that has no transcript yet, in the build `build`.
    Transcripts { build: &'static str },
    /// No tool writes the store's baselines. The text says how they change.
    None(&'static str),
}

/// How make bless names a baseline it moved in a store whose own step
/// lists none, as the store's list names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// A file with this extension directly in the store's folder, named
    /// by its name without the extension.
    Stem(&'static str),
    /// A file in a folder below the store's folder, named by its folder's
    /// name: a profile of the specimens.
    Profile,
}

/// One store of baselines.
#[derive(Debug)]
pub struct Store {
    /// The name that `STORES=` gives.
    pub name: &'static str,
    /// The store's unapproved list.
    pub list: &'static str,
    /// Where its baselines are: each path starts with one of these.
    pub holds: &'static [&'static str],
    pub step: Step,
    /// Why make bless runs the store only when `STORES=` names it, when
    /// its step needs the network, a GPU or a virtual machine.
    pub asked: Option<&'static str>,
    /// How make bless lists a baseline it moved, when the store's step
    /// writes baselines and lists none of them itself.
    pub key: Option<Key>,
}

/// A snapshot store of one of vtium-config's crates, whose tests write
/// `tests/snapshots/NAME.txt` and list nothing.
macro_rules! snapshots {
    ($name:literal, $package:literal) => {
        Store {
            name: $name,
            list: concat!("crates/", $package, "/tests/snapshots/unapproved.tsv"),
            holds: &[concat!("crates/", $package, "/tests/snapshots/")],
            step: Step::Tests {
                package: $package,
                binary: None,
                test: None,
                with: &[],
            },
            asked: None,
            key: Some(Key::Stem("txt")),
        }
    };
}

/// Every store, in the order make bless reports them.
pub static STORES: &[Store] = &[
    snapshots!("tab-effects", "vtium-config-tab-effects"),
    snapshots!("tab-flow", "vtium-config-tab-flow"),
    snapshots!("tab-fonts", "vtium-config-tab-fonts"),
    snapshots!("tab-help", "vtium-config-tab-help"),
    snapshots!("tab-looks", "vtium-config-tab-looks"),
    snapshots!("tab-settings", "vtium-config-tab-settings"),
    snapshots!("tui", "vtium-config-tui"),
    snapshots!("widgets", "vtium-config-widgets"),
    // the whole binary, because the walk's test
    // (every_key_in_every_state_keeps_the_rules) writes the walk's maps,
    // map-*.tsv, beside the snapshots
    Store {
        name: "scenarios",
        list: "crates/vtium-config/tests/scenarios/snapshots/unapproved.tsv",
        holds: &["crates/vtium-config/tests/scenarios/snapshots/"],
        step: Step::Tests {
            package: "vtium-config",
            binary: Some("scenarios"),
            test: None,
            with: &[],
        },
        asked: None,
        key: Some(Key::Stem("txt")),
    },
    // the test writes only a baseline that the list names, and fails on an
    // approved one that moved
    Store {
        name: "screens",
        list: "crates/vtium-config/tests/screens/unapproved.tsv",
        holds: &["crates/vtium-config/tests/screens/"],
        step: Step::Tests {
            package: "vtium-config",
            binary: Some("screens"),
            test: None,
            with: &[],
        },
        asked: None,
        key: None,
    },
    // the use-case reader lists each baseline it writes
    Store {
        name: "acceptance",
        list: "crates/vtium-config/tests/acceptance/baselines/unapproved.tsv",
        holds: &["crates/vtium-config/tests/acceptance/baselines/"],
        step: Step::Tests {
            package: "vtium-config",
            binary: Some("scenarios"),
            test: Some("every_use_case"),
            with: &["vtium-font-helper"],
        },
        asked: None,
        key: None,
    },
    Store {
        name: "render",
        list: "crates/vtium-render/tests/pictures/unapproved.tsv",
        holds: &["crates/vtium-render/tests/pictures/"],
        step: Step::None(
            "no tool writes these baselines. cargo test -p vtium-render --features images writes each drawing to the test's target directory, and a baseline is that drawing copied into crates/vtium-render/tests/pictures/ in a commit of its own.",
        ),
        asked: None,
        key: None,
    },
    // the conformance tool lists each transcript it writes
    Store {
        name: "conformance",
        list: "tools/conformance/unapproved.tsv",
        holds: &[
            "tools/conformance/corpus/baselines",
            "tools/conformance/scenarios/",
        ],
        step: Step::Transcripts {
            build: "conformance",
        },
        asked: None,
        key: None,
    },
    // writes only a missing baseline, and lists it
    Store {
        name: "testcases-tier1",
        list: "tools/testcases/baselines/tier1/unapproved.tsv",
        holds: &["tools/testcases/baselines/tier1/"],
        step: Step::Make {
            build: "conformance",
            targets: &["conformance-testcases-write"],
        },
        asked: None,
        key: None,
    },
    // writes only a missing baseline, and lists it
    Store {
        name: "testcases-tier2",
        list: "tools/testcases/baselines/tier2/unapproved.tsv",
        holds: &["tools/testcases/baselines/tier2/"],
        step: Step::Make {
            build: "tier2",
            targets: &["tier2-record"],
        },
        asked: Some(
            "it fetches tier 2's pinned fonts the first time, and draws only a baseline that is missing",
        ),
        key: None,
    },
    Store {
        name: "tier2",
        list: "tools/tier2/unapproved.tsv",
        holds: &["tools/tier2/baselines/"],
        step: Step::None(
            "no tool writes these baselines. make tier2 writes each drawing to tools/tier2/out/actual/, and a baseline is that drawing copied into tools/tier2/baselines/ in a commit of its own.",
        ),
        asked: None,
        key: None,
    },
    Store {
        name: "specimens",
        list: "docs/specimens/unapproved.tsv",
        holds: &["docs/specimens/"],
        step: Step::Make {
            build: "specimens",
            targets: &["specimens-fonts", "specimens"],
        },
        asked: Some("it fetches the profiles' pinned fonts the first time"),
        key: Some(Key::Profile),
    },
    Store {
        name: "tier3",
        list: "tools/tier3/unapproved.tsv",
        holds: &["tools/tier3/baselines/"],
        step: Step::None(
            "no tool writes these baselines. make tier3 captures each screen in tier 3's virtual machine, and a baseline is a capture from its report copied into tools/tier3/baselines/ in a commit of its own.",
        ),
        asked: None,
        key: None,
    },
];

impl Store {
    /// Whether `path` is one of the store's files, its list aside.
    pub fn has(&self, path: &str) -> bool {
        path != self.list && self.holds.iter().any(|h| path.starts_with(h))
    }

    /// The key that the store's list gives the baseline at `path`, when
    /// make bless lists the store's baselines and `path` is one.
    pub fn key_of(&self, path: &str) -> Option<String> {
        let rest = self.holds.iter().find_map(|h| path.strip_prefix(h))?;
        match self.key? {
            Key::Stem(ext) => {
                let stem = rest.strip_suffix(ext)?.strip_suffix('.')?;
                (!stem.is_empty() && !stem.contains('/')).then(|| stem.to_owned())
            }
            Key::Profile => {
                let (folder, _) = rest.rsplit_once('/')?;
                folder.rsplit('/').next().map(str::to_owned)
            }
        }
    }

    /// The build the store's step runs in: stores of one build run one
    /// after another, and builds run side by side.
    pub fn build(&self) -> Option<&'static str> {
        match self.step {
            Step::Tests { .. } => Some("tests"),
            Step::Make { build, .. } | Step::Transcripts { build } => Some(build),
            Step::None(_) => None,
        }
    }
}

/// The store named `name`.
pub fn named(name: &str) -> Option<&'static Store> {
    STORES.iter().find(|s| s.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_names_each_unapproved_list_that_git_tracks_once() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let out = std::process::Command::new("git")
            .args(["-C", root, "ls-files", "*unapproved.tsv"])
            .output()
            .expect("git runs");
        let tracked: std::collections::BTreeSet<String> = String::from_utf8(out.stdout)
            .expect("git prints UTF-8")
            .lines()
            .map(str::to_owned)
            .collect();
        assert!(tracked.len() >= 18, "git lists the lists: {tracked:?}");
        let listed: Vec<&str> = STORES.iter().map(|s| s.list).collect();
        let named: std::collections::BTreeSet<String> =
            listed.iter().map(|l| (*l).to_owned()).collect();
        assert_eq!(named.len(), listed.len(), "a list is named twice");
        assert_eq!(named, tracked);
        let names: std::collections::BTreeSet<&str> = STORES.iter().map(|s| s.name).collect();
        assert_eq!(names.len(), STORES.len(), "a name is given twice");
    }

    #[test]
    fn a_snapshot_is_named_by_its_file_and_a_specimen_by_its_profile() {
        let flow = named("tab-flow").expect("the Flow tab's store");
        let snap = "crates/vtium-config-tab-flow/tests/snapshots/paths-100x30.txt";
        assert!(flow.has(snap));
        assert_eq!(flow.key_of(snap).as_deref(), Some("paths-100x30"));
        assert!(!flow.has("crates/vtium-config-tab-flow/tests/snapshots/unapproved.tsv"));
        assert_eq!(
            flow.key_of("crates/vtium-config-tab-flow/tests/snapshots/x/y.txt"),
            None
        );
        assert_eq!(
            flow.key_of("crates/vtium-config-tab-flow/tests/snapshots/notes.md"),
            None
        );
        let scenarios = named("scenarios").expect("the walk's store");
        assert_eq!(
            scenarios
                .key_of("crates/vtium-config/tests/scenarios/snapshots/flow.new-card.txt")
                .as_deref(),
            Some("flow.new-card")
        );
        let specimens = named("specimens").expect("the specimens");
        assert_eq!(
            specimens
                .key_of("docs/specimens/640x480/screen-1.png")
                .as_deref(),
            Some("640x480")
        );
        assert_eq!(
            specimens
                .key_of("docs/specimens/simulated/320x240-gray4/screen-1.png")
                .as_deref(),
            Some("320x240-gray4")
        );
        assert_eq!(specimens.key_of("docs/specimens/README.md"), None);
        let tier1 = named("testcases-tier1").expect("tier 1's test cases");
        assert_eq!(
            tier1.key_of("tools/testcases/baselines/tier1/screen/a/b.txt"),
            None,
            "a store whose step lists its own baselines gets no row from make bless"
        );
    }
}
