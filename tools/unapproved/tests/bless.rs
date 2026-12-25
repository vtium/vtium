//! bless on a repository that is not vtium: it works on the checkout it
//! runs in, with the stores that checkout declares. vtium-config's
//! repository runs vtium's bless on its own baselines this way.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A git repository of one store, whose make target writes `new` to both of
/// its baselines, one of which holds `new` already.
fn repository() -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("bless-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, text) in [
        (
            "baseline-stores.conf",
            "[screens]\nsource = screens\nkind = screen\nbaselines = baselines/*.txt\nlist = baselines/unapproved.tsv\nkey = name\nwrite = make\nbuild = screens\ntargets = screens\nrows = bless\n",
        ),
        (
            "Makefile",
            "screens:\n\techo new >baselines/moves.txt\n\techo new >baselines/stays.txt\n",
        ),
        ("baselines/moves.txt", "old\n"),
        ("baselines/stays.txt", "new\n"),
        ("baselines/unapproved.tsv", "# waits\n"),
        (".gitignore", "/target\n"),
    ] {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder is made");
        std::fs::write(path, text).expect("written");
    }
    for args in [
        &["init", "-q"][..],
        &["add", "."],
        &["commit", "-q", "-m", "a throwaway tree for the test"],
    ] {
        let ran = in_repository("git", &root)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .status()
            .expect("git runs");
        assert!(ran.success(), "git {args:?}");
    }
    root
}

/// `program`, to run in the folder `root`, with no repository named by a git
/// hook that runs the tests.
fn in_repository(program: &str, root: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    command
}

#[test]
fn bless_writes_the_stores_of_the_checkout_it_runs_in() {
    let root = repository();
    let out = in_repository(env!("CARGO_BIN_EXE_bless"), &root)
        .args(["--date", "2026-12-25", "--reason", "a new word"])
        .output()
        .expect("bless runs");
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        said.contains("screens: 1 file moved, 1 row added"),
        "{said}"
    );
    let list = std::fs::read_to_string(root.join("baselines/unapproved.tsv")).expect("the list");
    assert_eq!(
        list,
        "# waits\nmoves\tunapproved since 2026-12-25: a new word\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn bless_outside_a_checkout_says_that_it_needs_one() {
    let out = in_repository(env!("CARGO_BIN_EXE_bless"), Path::new("/"))
        .args(["--date", "2026-12-25"])
        .output()
        .expect("bless runs");
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "make bless: make bless runs in a git checkout\n"
    );
}
