//! The words check on a throwaway git repository of its own. The base
//! commit holds a TUI's screens, a tab's snapshot, a test case's
//! state baselines in two views, a tier 2 picture, a chapter of the design
//! notes book, and their unapproved lists. The head commit rewords some
//! texts, as a bulk rewording and its bless would, and changes others by
//! hand. The tests check each baseline's class, that the approvals file
//! holds the rows of the words-only baselines and no other, and that the
//! sample is the same for the same seed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use vtium_picture_sheet::apply;
use vtium_picture_sheet::rewording::{self, Class, Options, Review};

mod declared;

/// A git repository in a folder of its own under cargo's temporary folder.
struct Repo {
    root: PathBuf,
}

impl Repo {
    fn new(name: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("words-check-{name}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let repo = Repo { root };
        repo.git(&["init", "-q", "-b", "main"]);
        repo
    }

    /// Runs git in the repository with no global or system configuration,
    /// so that the user's settings do not reach the test.
    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    fn put(&self, path: &str, text: &str) {
        let file = self.root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    fn commit(&self, subject: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", subject]);
        self.git(&["rev-parse", "HEAD"])
    }
}

const SCREENS: &str = "crates/app/tests/screens/";
const SCREENS_LIST: &str = "crates/app/tests/screens/unapproved.tsv";
const SNAPSHOTS: &str = "crates/app-tab-x/tests/snapshots/";
const CASES: &str = "tools/testcases/baselines/tier1/";
const CASES_LIST: &str = "tools/testcases/baselines/tier1/unapproved.tsv";

/// A screen of 24×5 with `body` on its second and third rows, under a
/// rule and a row of key hints.
fn screen(body: [&str; 2]) -> String {
    format!(
        " Fonts\n {:<23}\n {:<23}\n────────────────────────\n [Esc] Back  [q] Quit\n",
        body[0], body[1]
    )
}

/// The base and head commits of a rewording, and the CSV of its texts.
fn rewording(repo: &Repo) -> (String, String, PathBuf) {
    let put_all = |head: bool| {
        let pick = |old: &'static str, new: &'static str| if head { new } else { old };
        // a word changes inside its line
        repo.put(
            &format!("{SCREENS}words-24x5.txt"),
            &screen([pick("No font set is active.", "No font set is in use."), ""]),
        );
        // the new text wraps to one more line of its block
        repo.put(
            &format!("{SCREENS}wraps-24x5.txt"),
            &if head {
                screen(["Pick the font set that", "vtium draws with."])
            } else {
                screen(["Pick a font set.", ""])
            },
        );
        // a change that no imported text explains
        repo.put(
            &format!("{SCREENS}by-hand-24x5.txt"),
            &screen([pick("Press [a] to add.", "Press [n] to add."), ""]),
        );
        // words-only, but its list holds no row for it
        repo.put(
            &format!("{SCREENS}no-row-24x5.txt"),
            &screen([
                pick("No font set is active.", "No font set is in use."),
                "x",
            ]),
        );
        repo.put(
            &format!("{SNAPSHOTS}fonts-list.txt"),
            &format!(
                "== map 24x5 ==\n{}",
                screen([pick("Size: 16", "Cell height: 16"), ""])
            ),
        );
        // one test case in two views: one view moves words-only, the other
        // by hand
        repo.put(
            &format!("{CASES}frame/text/case.txt"),
            pick("No font set is active.\n", "No font set is in use.\n"),
        );
        repo.put(
            &format!("{CASES}screen/text/case.txt"),
            pick("cursor 1 1\n", "cursor 1 2\n"),
        );
        repo.put(
            "tools/tier2/baselines/notice.ppm",
            pick("P6\n1 1\n255\n\0\0\0", "P6\n1 1\n255\n\x01\0\0"),
        );
        repo.put(
            "docs/design-notes/app/01-first-run.md",
            &format!(
                "# First run\n\n```text\n{}```\n",
                screen([pick("No font set is active.", "No font set is in use."), ""])
            ),
        );
    };
    put_all(false);
    repo.put(
        declared::TOOLS,
        &String::from_utf8(declared::tools(&["testcases-tier1", "tier2"])).unwrap(),
    );
    // app's screens and its tab's snapshots, and its book
    let walk = declared::APP_STORES.find("[walk]").unwrap();
    let tab = declared::APP_STORES.find("[tab-x]").unwrap();
    repo.put(
        declared::APP,
        &format!(
            "{}{}",
            &declared::APP_STORES[..walk],
            &declared::APP_STORES[tab..]
        ),
    );
    repo.put(
        SCREENS_LIST,
        "words-24x5\tnew\nwraps-24x5\tnew\nby-hand-24x5\tnew\n",
    );
    repo.put(&format!("{SNAPSHOTS}unapproved.tsv"), "fonts-list\tnew\n");
    repo.put(CASES_LIST, "text/case\tnew\n");
    repo.put("tools/tier2/unapproved.tsv", "notice\tnew\n");
    let base = repo.commit("base");
    put_all(true);
    let head = repo.commit("the rewording, blessed");
    let csv = repo.root.join("strings.csv");
    fs::write(
        &csv,
        "identifier,describes,text,replacement,criteria,where\r\n\
         a::NONE,x,No font set is active.,No font set is in use.,,a.rs:1\r\n\
         a::PICK,x,Pick a font set.,Pick the font set that vtium draws with.,,a.rs:2\r\n\
         a::SIZE,x,Size: {n},Cell height: {n},,a.rs:3\r\n\
         a::ADD,x,Press [a] to add.,,,a.rs:4\r\n",
    )
    .unwrap();
    (base, head, csv)
}

fn review(repo: &Repo, base: &str, head: &str, csv: &Path, seed: Option<u64>) -> Review {
    rewording::gather(&Options {
        root: repo.root.clone(),
        base: base.to_owned(),
        head: head.to_owned(),
        words: Some(csv.to_path_buf()),
        seed,
    })
    .expect("the review gathers")
}

fn class_of(review: &Review, path: &str) -> Class {
    review
        .entries
        .iter()
        .find(|e| e.path == path)
        .unwrap_or_else(|| panic!("{path} is not in the review"))
        .class
}

#[test]
fn each_moved_baseline_gets_its_class() {
    let repo = Repo::new("classes");
    let (base, head, csv) = rewording(&repo);
    let r = review(&repo, &base, &head, &csv, Some(1));
    let class = |p: &str| class_of(&r, p);
    assert_eq!(class(&format!("{SCREENS}words-24x5.txt")), Class::WordsOnly);
    assert_eq!(class(&format!("{SCREENS}wraps-24x5.txt")), Class::Flagged);
    assert_eq!(
        class(&format!("{SCREENS}by-hand-24x5.txt")),
        Class::NotWordsOnly
    );
    assert_eq!(
        class(&format!("{SNAPSHOTS}fonts-list.txt")),
        Class::WordsOnly
    );
    assert_eq!(
        class(&format!("{CASES}frame/text/case.txt")),
        Class::WordsOnly
    );
    assert_eq!(
        class(&format!("{CASES}screen/text/case.txt")),
        Class::NotWordsOnly
    );
    assert_eq!(class("tools/tier2/baselines/notice.ppm"), Class::NeedsEyes);
    assert_eq!(
        class("docs/design-notes/app/01-first-run.md"),
        Class::WordsOnly
    );
    let wraps = r
        .entries
        .iter()
        .find(|e| e.path.ends_with("wraps-24x5.txt"))
        .unwrap();
    let flags: Vec<&str> = wraps.check.flags.iter().map(|(_, f)| f.name()).collect();
    assert!(flags.contains(&"block"), "{flags:?}");
}

#[test]
fn the_approvals_file_holds_only_the_rows_of_unflagged_words_only_baselines() {
    let repo = Repo::new("approvals");
    let (base, head, csv) = rewording(&repo);
    let r = review(&repo, &base, &head, &csv, Some(1));
    let snapshots_list = format!("{SNAPSHOTS}unapproved.tsv");
    let expected = vec![
        (SCREENS_LIST.to_owned(), "words-24x5".to_owned()),
        (snapshots_list.clone(), "fonts-list".to_owned()),
    ];
    let mut got = r.approvals.clone();
    got.sort();
    let mut want = expected.clone();
    want.sort();
    assert_eq!(got, want);
    // the file reads back as the apply step reads it
    let text = rewording::approvals_text(&r);
    let rows = apply::read(&text).expect("the file reads");
    assert_eq!(rows.get(SCREENS_LIST), Some(&vec!["words-24x5".to_owned()]));
    assert_eq!(
        rows.get(&snapshots_list),
        Some(&vec!["fonts-list".to_owned()])
    );
    assert_eq!(rows.len(), 2, "{text}");
    // the words-only baselines it holds back, and why
    let held: Vec<&str> = r.held.iter().map(|(row, _)| row.as_str()).collect();
    assert_eq!(held, [format!("{CASES_LIST}\ttext/case").as_str()]);
    // and the one whose list holds no row, which has nothing to apply
    assert_eq!(r.unlisted, [format!("{SCREENS}no-row-24x5.txt")]);
    // and with no CSV, nothing is approved
    let none = rewording::gather(&Options {
        root: repo.root.clone(),
        base: base.clone(),
        head: head.clone(),
        words: None,
        seed: Some(1),
    })
    .unwrap();
    assert!(none.approvals.is_empty());
    assert_eq!(none.count(Class::WordsOnly), 0);
}

#[test]
fn the_sample_is_the_same_for_a_seed_and_holds_words_only_baselines() {
    let repo = Repo::new("sample");
    let (base, head, csv) = rewording(&repo);
    let a = review(&repo, &base, &head, &csv, Some(7));
    let b = review(&repo, &base, &head, &csv, Some(7));
    assert_eq!(a.sample, b.sample);
    assert_eq!(
        a.sample.len(),
        a.count(Class::WordsOnly).min(rewording::SAMPLE)
    );
    assert!(
        a.sample
            .iter()
            .all(|&i| a.entries[i].class == Class::WordsOnly)
    );
    // without a seed, HEAD's hash gives it, and the report prints it
    let c = review(&repo, &base, &head, &csv, None);
    assert_eq!(c.seed, u64::from_str_radix(&head[..16], 16).unwrap());
    assert!(rewording::report_text(&c).contains(&format!("seed {}", c.seed)));
    let out = repo.root.join("out");
    let written = rewording::write(&c, &out).expect("written");
    assert_eq!(written.len(), 4);
    let page = fs::read_to_string(out.join("index.html")).unwrap();
    assert!(
        page.contains("wraps-24x5.txt"),
        "the flagged screen is on the page"
    );
    assert!(page.contains("block: the block at line"), "{page}");
}
