//! Tier 1's pass over the test repository, on a store of state baselines
//! written here for a test case written here, so the verdicts run without
//! the checked-in baselines.

use vtium_conformance::runner::testcases::{Item, Outcome, Store, VIEWS, WRITE, recorded};
use vtium_conformance::view::View;

#[path = "common/scratch.rs"]
mod scratch;
use scratch::Scratch;

/// vtium's screen view of `ab` written at the top left of a 4 by 1
/// terminal, written out by hand.
const AB: &str = "size 4x1\ncursor 2,0\nflags AUTO_WRAP\nrow 0 |ab|\n";

/// The test case `group/ab`, whose fixture writes `ab` on its one row.
fn item() -> Item {
    Item {
        id: "group/ab".to_owned(),
        cols: 4,
        rows: 1,
        data: b"\x1b[1;1Hab\x1b[m".to_vec(),
    }
}

/// A store in a directory of its own, holding the screen baseline `screen`
/// of `group/ab` and the unapproved list `list`.
fn store(name: &str, screen: Option<&str>, list: &str) -> (Scratch, Store) {
    let root = Scratch::new(&format!("testcases-{name}"));
    if let Some(text) = screen {
        let path = root.join("screen/group/ab.txt");
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(&root));
        let _ = std::fs::write(path, text);
    }
    let _ = std::fs::write(root.join("unapproved.tsv"), list);
    let store = Store::open(&root, vec![item()]).unwrap_or_else(|e| panic!("{e}"));
    (root, store)
}

fn screen(store: &Store, reason: Option<&str>) -> Outcome {
    store.judge(&store.items[0], View::Screen, "screen", reason)
}

#[test]
fn a_test_case_that_matches_its_baseline_passes() {
    let (_dir, s) = store("match", Some(AB), "");
    assert_eq!(screen(&s, None), Outcome::Pass);
}

// A planted byte in an approved baseline fails the run.
#[test]
fn a_changed_byte_in_an_approved_baseline_fails() {
    let (_dir, s) = store("plant", Some(&AB.replace("|ab|", "|aB|")), "");
    assert!(
        matches!(screen(&s, None), Outcome::Fail(ref why) if why.contains("|aB|")),
        "{:?}",
        screen(&s, None)
    );
}

// The same byte in a baseline the unapproved list names is reported, and
// fails nothing.
#[test]
fn a_changed_byte_in_an_unapproved_baseline_is_reported() {
    let (_dir, s) = store(
        "drift",
        Some(&AB.replace("|ab|", "|aB|")),
        "group/ab\tnew\n",
    );
    let list = s.unapproved().unwrap_or_else(|e| panic!("{e}"));
    let reason = list.get("group/ab").map(String::as_str);
    assert_eq!(reason, Some("new"));
    assert!(matches!(screen(&s, reason), Outcome::Unapproved(_)));
}

#[test]
fn a_missing_baseline_fails_and_names_the_command_that_writes_it() {
    let (_dir, s) = store("missing", None, "");
    let Outcome::Fail(why) = screen(&s, None) else {
        panic!("a missing baseline passed")
    };
    assert!(why.contains(&format!("{WRITE}group/ab")), "{why}");
}

#[test]
fn the_unapproved_list_names_only_test_cases() {
    let (_dir, s) = store("unknown", Some(AB), "group/gone\tnew\n");
    let refused = s.unapproved();
    assert!(
        matches!(&refused, Err(e) if e.contains("group/gone")),
        "{refused:?}"
    );
}

#[test]
fn a_baseline_of_no_test_case_is_a_stray() {
    let (dir, s) = store("stray", Some(AB), "");
    let _ = std::fs::write(dir.join("screen/group/gone.txt"), AB);
    let _ = std::fs::write(dir.join("screen/group/ab.txt.bak"), AB);
    assert_eq!(
        s.strays(&["screen"]),
        vec![dir.join("screen/group/gone.txt")]
    );
}

// The write path records each view, lists the new test case once, and
// refuses to rewrite a baseline unless it is asked to replace it.
#[test]
fn a_written_baseline_is_listed_and_then_judges() {
    let (dir, s) = store("write", None, "# ID\tREASON\n");
    let reason = recorded("2026-12-14");
    let (written, listed) = s
        .write(&s.items[0], false, &reason)
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(listed);
    let want: Vec<_> = VIEWS.iter().map(|(_, d)| s.path(&s.items[0], d)).collect();
    assert_eq!(written, want);
    assert_eq!(
        std::fs::read_to_string(dir.join("screen/group/ab.txt")).ok(),
        Some(AB.to_owned())
    );
    let list = s.unapproved().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(list.get("group/ab"), Some(&reason));
    for (view, d) in VIEWS {
        assert_eq!(
            s.judge(&s.items[0], view, d, None),
            Outcome::Pass,
            "{d} differs from what was written"
        );
    }
    let again = s.write(&s.items[0], false, &reason);
    assert!(
        matches!(&again, Err(e) if e.contains("REPLACE=1")),
        "{again:?}"
    );
    let replaced = s.write(&s.items[0], true, &reason);
    assert!(matches!(replaced, Ok((_, false))), "{replaced:?}");
    assert_eq!(s.unapproved().map(|l| l.len()), Ok(1));
}

#[test]
fn the_repository_gives_every_test_case_at_its_own_size() {
    let items = Item::repository();
    assert_eq!(items.len(), vtium_testcases::cases().len());
    assert!(items.len() >= 38);
    for (item, case) in items.iter().zip(vtium_testcases::cases()) {
        assert_eq!(item.id, case.id);
        assert_eq!((item.cols, item.rows), (case.size.cols, case.size.rows));
        assert!(item.data.starts_with(b"\x1b["), "{}", item.id);
    }
    assert!(Store::open(std::path::Path::new("."), Vec::new()).is_err());
}
