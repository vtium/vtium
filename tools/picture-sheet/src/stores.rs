//! Where every baseline the sheet shows lives, and the unapproved list that
//! names it: one table, [`STORES`], so that a store that moves changes one
//! row here.
//!
//! A store's baselines are the files that one of its patterns matches. A
//! pattern is a path in which `*` stands for any run of characters inside
//! one folder's name and `**` for any number of folders. Each store has
//! one unapproved list, at a path of its own or beside each baseline, and
//! a row of that list names a baseline by its key: its file's name without
//! the extension, its variant and screen, or its profile.
//!
//! Tier 2's two stores also name where `make tier2` writes today's drawing
//! of each baseline, `Store::today`. The sheet compares an unapproved
//! baseline with it, so that an approval is always of what vtium draws now.
//! The other stores have none: tier 1 compares text, the render tests write
//! a drawing only when one fails, the specimens and tier 3 redraw into
//! their own trees, and the TUI screens, the snapshots and the acceptance
//! test cases' screen baselines are drawn from the stored text itself, which
//! the bless run of their tests writes.
//!
//! References:
//! - ADR-1503 D11: baselines and unapproved baselines, in standard testing
//!   terms, in one test repository.
//! - ADR-1518 D2, "The whole screen": each acceptance test case's state
//!   baseline of its screen after a step, reviewed as a state baseline.

/// Where a baseline comes from. The page's groups follow this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// Tier 1's state baselines and scenario transcripts.
    Tier1,
    Tier2,
    /// vtium-render's picture tests.
    Render,
    Specimens,
    Tier3,
    /// vtium-config's TUI screens, `tests/screens/`, and the acceptance
    /// test cases' screen baselines, `tests/acceptance/baselines/`.
    Screens,
    /// The snapshots of vtium-config's tab crates and of its walk.
    Snapshots,
}

impl Source {
    /// The source that `name` names, as `--only` takes it.
    pub fn parse(name: &str) -> Result<Source, String> {
        Ok(match name {
            "tier1" => Source::Tier1,
            "tier2" => Source::Tier2,
            "render" => Source::Render,
            "specimens" => Source::Specimens,
            "tier3" => Source::Tier3,
            "screens" => Source::Screens,
            "snapshots" => Source::Snapshots,
            _ => {
                return Err(format!(
                    "{name} is not tier1, tier2, render, specimens, tier3, screens or snapshots"
                ));
            }
        })
    }
}

/// How a store's baselines are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A PPM or PNG picture, shown as it is.
    Image,
    /// Text screens of vtium-config's TUI, each drawn by vtium's renderer.
    Screen,
    /// Text shown as it is, such as tier 1's state dumps.
    Text,
}

/// How an unapproved list's row names a baseline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// The file's name without its extension.
    Stem,
    /// The path under the store's root without its extension, as tier 3's
    /// `VARIANT/SCREEN`.
    Below,
    /// The last folder's name, as the specimens' profile.
    Profile,
    /// The path under the store's first folder below its root, without
    /// its extension: a test case's id, as tier 1's `VIEW/ID` baselines of
    /// the test cases name it, so one row names the test case in each
    /// view.
    Case,
}

/// Where a store's unapproved list is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    /// One list at this path.
    At(&'static str),
    /// An `unapproved.tsv` in each baseline's own folder.
    Beside,
}

/// One store of baselines.
#[derive(Debug)]
pub struct Store {
    pub source: Source,
    pub kind: Kind,
    /// The folder the store's names start from.
    pub root: &'static str,
    /// The patterns of its baselines' paths.
    pub patterns: &'static [&'static str],
    pub list: List,
    pub key: Key,
    /// The folder, under the checkout's root, where tier 2's last run wrote
    /// what it draws today for this store's baselines, as `KEY.ppm`; none
    /// for a store that no run redraws into a folder.
    pub today: Option<&'static str>,
}

/// The file name every unapproved list has.
pub const UNAPPROVED: &str = "unapproved.tsv";

/// Every store the sheet reads.
pub static STORES: &[Store] = &[
    Store {
        source: Source::Tier1,
        kind: Kind::Text,
        root: "tools/conformance/",
        patterns: &["tools/conformance/corpus/baselines*/*.txt"],
        list: List::At("tools/conformance/unapproved.tsv"),
        key: Key::Stem,
        today: None,
    },
    Store {
        source: Source::Tier1,
        kind: Kind::Text,
        root: "tools/conformance/",
        patterns: &["tools/conformance/scenarios/*.transcript"],
        list: List::At("tools/conformance/unapproved.tsv"),
        key: Key::Stem,
        today: None,
    },
    Store {
        source: Source::Tier1,
        kind: Kind::Text,
        root: "tools/testcases/baselines/tier1/",
        patterns: &["tools/testcases/baselines/tier1/*/**/*.txt"],
        list: List::At("tools/testcases/baselines/tier1/unapproved.tsv"),
        key: Key::Case,
        today: None,
    },
    Store {
        source: Source::Tier2,
        kind: Kind::Image,
        root: "tools/tier2/baselines/",
        patterns: &["tools/tier2/baselines/*.ppm", "tools/tier2/baselines/*.png"],
        list: List::At("tools/tier2/unapproved.tsv"),
        key: Key::Stem,
        today: Some("tools/tier2/out/actual/"),
    },
    Store {
        source: Source::Tier2,
        kind: Kind::Image,
        root: "tools/testcases/baselines/tier2/",
        patterns: &["tools/testcases/baselines/tier2/**/*.ppm"],
        list: List::At("tools/testcases/baselines/tier2/unapproved.tsv"),
        key: Key::Below,
        today: Some("tools/tier2/out/testcases/actual/"),
    },
    Store {
        source: Source::Render,
        kind: Kind::Image,
        root: "crates/vtium-render/tests/pictures/",
        patterns: &[
            "crates/vtium-render/tests/pictures/*.ppm",
            "crates/vtium-render/tests/pictures/*.png",
        ],
        list: List::At("crates/vtium-render/tests/pictures/unapproved.tsv"),
        key: Key::Stem,
        today: None,
    },
    Store {
        source: Source::Specimens,
        kind: Kind::Image,
        root: "docs/specimens/",
        patterns: &["docs/specimens/**/*.png", "docs/specimens/**/*.ppm"],
        list: List::At("docs/specimens/unapproved.tsv"),
        key: Key::Profile,
        today: None,
    },
    Store {
        source: Source::Tier3,
        kind: Kind::Image,
        root: "tools/tier3/baselines/",
        patterns: &["tools/tier3/baselines/*/*.png"],
        list: List::At("tools/tier3/unapproved.tsv"),
        key: Key::Below,
        today: None,
    },
    Store {
        source: Source::Screens,
        kind: Kind::Screen,
        root: "crates/vtium-config/tests/screens/",
        patterns: &["crates/vtium-config/tests/screens/*.txt"],
        list: List::At("crates/vtium-config/tests/screens/unapproved.tsv"),
        key: Key::Stem,
        today: None,
    },
    Store {
        source: Source::Screens,
        kind: Kind::Screen,
        root: "crates/vtium-config/tests/acceptance/baselines/",
        patterns: &["crates/vtium-config/tests/acceptance/baselines/**/*.txt"],
        list: List::At("crates/vtium-config/tests/acceptance/baselines/unapproved.tsv"),
        key: Key::Below,
        today: None,
    },
    Store {
        source: Source::Snapshots,
        kind: Kind::Screen,
        root: "crates/",
        patterns: &[
            "crates/*/tests/snapshots/*.txt",
            "crates/vtium-config/tests/scenarios/snapshots/*.txt",
        ],
        list: List::Beside,
        key: Key::Stem,
        today: None,
    },
];

impl Store {
    /// Whether `path` is one of this store's baselines. A specimens'
    /// collage only gathers its profile's screens, so it is none.
    pub fn holds(&self, path: &str) -> bool {
        let file = path.rsplit('/').next().unwrap_or(path);
        self.patterns.iter().any(|p| glob(p, path)) && !file.contains("collage")
    }

    /// The path of the unapproved list that would name the baseline at
    /// `path`.
    pub fn list_of(&self, path: &str) -> String {
        match self.list {
            List::At(list) => list.to_string(),
            List::Beside => match path.rsplit_once('/') {
                Some((dir, _)) => format!("{dir}/{UNAPPROVED}"),
                None => UNAPPROVED.to_string(),
            },
        }
    }

    /// The name that a row of the list gives the baseline at `path`.
    pub fn key_of(&self, path: &str) -> String {
        let rest = path.strip_prefix(self.root).unwrap_or(path);
        let stem = |s: &str| {
            let (dir, file) = s.rsplit_once('/').map_or(("", s), |(d, f)| (d, f));
            let file = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
            (dir.to_string(), file.to_string())
        };
        match self.key {
            Key::Stem => stem(rest).1,
            Key::Below => {
                let (dir, file) = stem(rest);
                if dir.is_empty() {
                    file
                } else {
                    format!("{dir}/{file}")
                }
            }
            Key::Profile => {
                let (dir, _) = stem(rest);
                dir.rsplit('/').next().unwrap_or("").to_string()
            }
            Key::Case => {
                let (dir, file) = stem(rest);
                match dir.split_once('/') {
                    Some((_, below)) => format!("{below}/{file}"),
                    None => file,
                }
            }
        }
    }
}

/// The store that holds `path`, if any.
pub fn store_of(path: &str) -> Option<&'static Store> {
    STORES.iter().find(|s| s.holds(path))
}

/// Whether `path` matches `pattern`, folder by folder: `*` stands for any
/// run of characters inside one name, and a `**` folder for any number of
/// folders, none included.
pub fn glob(pattern: &str, path: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    match_parts(&pattern, &path)
}

fn match_parts(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => (0..=path.len()).any(|skip| match_parts(rest, &path[skip..])),
        Some((first, rest)) => match path.split_first() {
            Some((name, path_rest)) => match_name(first, name) && match_parts(rest, path_rest),
            None => false,
        },
    }
}

/// Whether one folder's or file's `name` matches `pattern`, where `*`
/// stands for any run of characters.
fn match_name(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or("");
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else {
        // no `*`: the whole name is the pattern
        return rest.is_empty();
    };
    for part in middle {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    rest.len() >= last.len() && rest.ends_with(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_star_stays_inside_one_name_and_two_stars_cross_folders() {
        assert!(glob(
            "crates/*/tests/snapshots/*.txt",
            "crates/a/tests/snapshots/b.txt"
        ));
        assert!(!glob(
            "crates/*/tests/snapshots/*.txt",
            "crates/a/b/tests/snapshots/c.txt"
        ));
        assert!(!glob(
            "crates/*/tests/snapshots/*.txt",
            "crates/a/tests/snapshots/b.tsv"
        ));
        assert!(glob(
            "docs/specimens/**/*.png",
            "docs/specimens/640x480/screen-1.png"
        ));
        assert!(glob(
            "docs/specimens/**/*.png",
            "docs/specimens/simulated/320x240/a.png"
        ));
        assert!(glob("docs/specimens/**/*.png", "docs/specimens/a.png"));
        assert!(glob(
            "tools/conformance/corpus/baselines*/*.txt",
            "tools/conformance/corpus/baselines-frame/x.txt"
        ));
        assert!(!glob(
            "tools/conformance/corpus/baselines*/*.txt",
            "tools/conformance/corpus/cases/x.txt"
        ));
        assert!(match_name("a*b*c", "aXbYc"));
        assert!(!match_name("a*b*c", "aXcYb"));
        assert!(match_name("*.txt", ".txt"));
    }

    #[test]
    fn each_store_names_its_baselines_as_its_list_does() {
        let key = |path: &str| {
            let store = store_of(path).expect("a store");
            (store.source, store.list_of(path), store.key_of(path))
        };
        assert_eq!(
            key("tools/tier3/baselines/2d-1280x800/sgr.png"),
            (
                Source::Tier3,
                "tools/tier3/unapproved.tsv".into(),
                "2d-1280x800/sgr".into()
            )
        );
        assert_eq!(
            key("docs/specimens/simulated/320x240-gray4/screen-1.png"),
            (
                Source::Specimens,
                "docs/specimens/unapproved.tsv".into(),
                "320x240-gray4".into()
            )
        );
        assert_eq!(
            key("crates/vtium-config-tab-looks/tests/snapshots/looks-card.txt"),
            (
                Source::Snapshots,
                "crates/vtium-config-tab-looks/tests/snapshots/unapproved.tsv".into(),
                "looks-card".into()
            )
        );
        assert_eq!(
            key("tools/conformance/corpus/baselines-frame/autowrap.txt"),
            (
                Source::Tier1,
                "tools/conformance/unapproved.tsv".into(),
                "autowrap".into()
            )
        );
        assert_eq!(key("tools/tier2/baselines/edges.ppm").2, "edges");
        assert_eq!(
            key(
                "crates/vtium-config/tests/acceptance/baselines/looks/create-a-new-look/step-8.txt"
            ),
            (
                Source::Screens,
                "crates/vtium-config/tests/acceptance/baselines/unapproved.tsv".into(),
                "looks/create-a-new-look/step-8".into()
            )
        );
        assert_eq!(
            key("tools/testcases/baselines/tier2/tier3-text-19/attributes/strike.ppm"),
            (
                Source::Tier2,
                "tools/testcases/baselines/tier2/unapproved.tsv".into(),
                "tier3-text-19/attributes/strike".into()
            )
        );
        assert_eq!(
            key("tools/testcases/baselines/tier1/frame/attributes/strike.txt"),
            (
                Source::Tier1,
                "tools/testcases/baselines/tier1/unapproved.tsv".into(),
                "attributes/strike".into()
            )
        );
        assert_eq!(
            key("tools/testcases/baselines/tier1/display/languages/hindi.txt").2,
            "languages/hindi"
        );
        assert!(store_of("tools/testcases/baselines/tier1/unapproved.tsv").is_none());
        assert!(store_of("tools/testcases/baselines/tier2/unapproved.tsv").is_none());
        assert!(store_of("tools/testcases/cases/text/ascii.testcase").is_none());
        assert!(store_of("docs/specimens/640x480/collage.png").is_none());
        assert!(store_of("tools/tier2/baselines/README.md").is_none());
    }
}
