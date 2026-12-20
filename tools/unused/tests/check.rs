//! The unused-code check on a small tree of its own: a library crate `a`,
//! a binary crate `b` whose code and tests use `a`, and the exemption
//! table. Each test reads the findings of that tree, or of the tree with
//! one change, and checks one rule of what counts as a use.
//!
//! References:
//! - ADR-1515 D2: what counts as a use.
//! - ADR-1515 D3 and D4: what is never dead, and the exemption table.

use std::fs;
use std::path::{Path, PathBuf};

use vtium_unused::check;

const A_MANIFEST: &str = "[package]\nname = \"a\"\nversion = \"0.1.0\"\n";

const A_LIB: &str = r#"//! The library the tree checks.

pub mod inner;
pub use inner::Reexported;

/// Nothing names it.
pub fn unused_fn() {}

/// b's code calls it.
pub fn used_by_b() {}

/// Only b's tests call it.
pub fn used_by_b_tests() {}

/// b calls it under another name.
pub fn aliased() {}

/// A function that only calls itself.
pub fn recursive(n: u32) -> u32 {
    if n == 0 { 0 } else { recursive(n - 1) }
}

pub struct Thing;

impl Thing {
    pub fn used_method(&self) {}
    pub fn unused_method(&self) {}
}

pub trait Shape {
    fn area(&self) -> u32;
}

impl Shape for Thing {
    fn area(&self) -> u32 {
        1
    }
}

/// A limit that the README documents.
pub const LIMIT: usize = 4;

#[allow(dead_code)]
fn private() {}

#[cfg(test)]
mod tests {
    #[test]
    fn calls() {
        super::unused_fn();
        super::Thing.unused_method();
    }
}
"#;

const A_INNER: &str = "/// b names it through a's root.\npub struct Reexported;\n";

const B_MANIFEST: &str =
    "[package]\nname = \"b\"\nversion = \"0.1.0\"\n\n[dependencies]\na = { path = \"../a\" }\n";

const B_MAIN: &str = r#"use a::aliased as renamed;

fn main() {
    a::used_by_b();
    renamed();
    let thing = a::Thing;
    thing.used_method();
    let _ = a::Reexported;
    let _ = a::recursive(1);
}
"#;

const B_TEST: &str = "#[test]\nfn t() {\n    a::used_by_b_tests();\n}\n";

const EXEMPT: &str = "# What the check never reports.\npath\tname\treason\ncrates/a/src/lib.rs\tLIMIT\ta named limit that the README documents\n";

/// Writes the tree under a folder named for the test, with `change`
/// applied to its files first.
fn tree(test: &str, change: impl Fn(&mut Vec<(&'static str, String)>)) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("unused")
        .join(test);
    let _ = fs::remove_dir_all(&root);
    let mut files: Vec<(&'static str, String)> = vec![
        ("crates/a/Cargo.toml", A_MANIFEST.into()),
        ("crates/a/src/lib.rs", A_LIB.into()),
        ("crates/a/src/inner.rs", A_INNER.into()),
        ("crates/b/Cargo.toml", B_MANIFEST.into()),
        ("crates/b/src/main.rs", B_MAIN.into()),
        ("crates/b/tests/t.rs", B_TEST.into()),
        ("tools/unused/exempt.tsv", EXEMPT.into()),
    ];
    change(&mut files);
    for (path, text) in &files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    root
}

/// The findings of a tree, as `kind: name`.
fn findings(root: &Path) -> Vec<String> {
    check(root)
        .unwrap()
        .findings
        .iter()
        .map(|f| format!("{}: {}", f.kind, f.name))
        .collect()
}

fn edit(files: &mut [(&'static str, String)], path: &str, from: &str, to: &str) {
    let file = files.iter_mut().find(|(p, _)| *p == path).unwrap();
    assert!(file.1.contains(from), "{path} holds {from:?}");
    file.1 = file.1.replace(from, to);
}

#[test]
fn the_tree_finds_exactly_its_unused_items() {
    let root = tree("whole", |_| {});
    assert_eq!(
        findings(&root),
        [
            "fn: unused_fn",
            "fn: used_by_b_tests",
            "method: Thing::unused_method",
            "allow(dead_code): fn private",
        ]
    );
    let f = &check(&root).unwrap().findings[0];
    assert_eq!(f.to_string(), "crates/a/src/lib.rs:7: fn: unused_fn");
}

#[test]
fn an_unused_pub_fn_is_found_and_a_use_in_its_own_tests_does_not_count() {
    let found = findings(&tree("unused-fn", |_| {}));
    assert!(found.contains(&"fn: unused_fn".to_owned()), "{found:?}");
}

#[test]
fn a_fn_that_only_calls_itself_is_found() {
    let found = findings(&tree("recursive", |files| {
        edit(
            files,
            "crates/b/src/main.rs",
            "    let _ = a::recursive(1);\n",
            "",
        );
    }));
    assert!(found.contains(&"fn: recursive".to_owned()), "{found:?}");
}

#[test]
fn a_fn_used_from_another_crate_s_code_is_not_found() {
    let found = findings(&tree("used", |_| {}));
    assert!(!found.contains(&"fn: used_by_b".to_owned()), "{found:?}");
    assert!(!found.contains(&"fn: recursive".to_owned()), "{found:?}");
    let found = findings(&tree("used-removed", |files| {
        edit(files, "crates/b/src/main.rs", "    a::used_by_b();\n", "");
    }));
    assert!(found.contains(&"fn: used_by_b".to_owned()), "{found:?}");
}

#[test]
fn a_use_from_a_crate_that_cannot_name_the_item_does_not_count() {
    let found = findings(&tree("no-dependency", |files| {
        edit(
            files,
            "crates/b/Cargo.toml",
            "a = { path = \"../a\" }\n",
            "",
        );
    }));
    assert!(found.contains(&"fn: used_by_b".to_owned()), "{found:?}");
}

#[test]
fn a_fn_used_only_from_another_crate_s_tests_is_found() {
    let found = findings(&tree("tests-only", |_| {}));
    assert!(
        found.contains(&"fn: used_by_b_tests".to_owned()),
        "{found:?}"
    );
}

#[test]
fn a_use_from_tests_counts_for_a_crate_only_tests_use() {
    let found = findings(&tree("test-support", |files| {
        edit(
            files,
            "crates/b/Cargo.toml",
            "[dependencies]\n",
            "[dev-dependencies]\n",
        );
        edit(files, "crates/b/src/main.rs", B_MAIN, "fn main() {}\n");
    }));
    assert!(
        !found.contains(&"fn: used_by_b_tests".to_owned()),
        "{found:?}"
    );
    assert!(found.contains(&"fn: used_by_b".to_owned()), "{found:?}");
}

#[test]
fn an_item_reached_through_a_re_export_or_an_alias_is_not_found() {
    let found = findings(&tree("reexport", |_| {}));
    assert!(
        !found.contains(&"struct: Reexported".to_owned()),
        "{found:?}"
    );
    assert!(!found.contains(&"fn: aliased".to_owned()), "{found:?}");
    let found = findings(&tree("reexport-removed", |files| {
        edit(files, "crates/b/src/main.rs", "    renamed();\n", "");
        edit(
            files,
            "crates/b/src/main.rs",
            "    let _ = a::Reexported;\n",
            "",
        );
    }));
    assert!(
        found.contains(&"struct: Reexported".to_owned()),
        "{found:?}"
    );
    assert!(found.contains(&"fn: aliased".to_owned()), "{found:?}");
}

#[test]
fn a_method_is_used_through_a_dot_and_a_trait_impl_s_methods_are_never_found() {
    let found = findings(&tree("methods", |_| {}));
    assert!(
        !found.contains(&"method: Thing::used_method".to_owned()),
        "{found:?}"
    );
    assert!(!found.iter().any(|f| f.contains("area")), "{found:?}");
    assert!(!found.contains(&"trait: Shape".to_owned()), "{found:?}");
}

#[test]
fn a_call_on_self_can_reach_another_type_through_deref() {
    let found = findings(&tree("self", |files| {
        edit(
            files,
            "crates/a/src/lib.rs",
            "pub fn used_method(&self) {}",
            r#"pub fn used_method(&self) { self.draw(); Self::erase(self); Self::clear(); self.paint(); }
    pub fn draw(&self) {}
    pub fn erase(&self) {}
    pub fn clear() {}
    fn paint() {}"#,
        );
        edit(
            files,
            "crates/a/src/inner.rs",
            "pub struct Reexported;",
            r#"pub struct Reexported;
impl Reexported {
    pub fn draw(&self) {}
    pub fn erase(&self) {}
    pub fn clear(&self) {}
    pub fn paint(&self) {}
}
impl std::ops::Deref for super::Thing {
    type Target = Reexported;
    fn deref(&self) -> &Reexported { &Reexported }
}"#,
        );
    }));
    for method in ["draw", "erase", "clear"] {
        assert!(
            found.contains(&format!("method: Reexported::{method}")),
            "{found:?}"
        );
        assert!(
            !found.contains(&format!("method: Thing::{method}")),
            "{found:?}"
        );
    }
    assert!(
        !found.contains(&"method: Reexported::paint".to_owned()),
        "{found:?}"
    );
}

#[test]
fn an_exempted_item_is_not_found_and_a_stale_exemption_is() {
    let found = findings(&tree("exempt", |_| {}));
    assert!(!found.contains(&"const: LIMIT".to_owned()), "{found:?}");
    let found = findings(&tree("exempt-removed", |files| {
        edit(
            files,
            "tools/unused/exempt.tsv",
            "crates/a/src/lib.rs\tLIMIT\ta named limit that the README documents\n",
            "",
        );
    }));
    assert!(found.contains(&"const: LIMIT".to_owned()), "{found:?}");
    let found = findings(&tree("exempt-stale", |files| {
        edit(
            files,
            "crates/a/src/lib.rs",
            "pub const LIMIT",
            "pub const RENAMED",
        );
    }));
    assert!(
        found.contains(&"stale exemption: LIMIT in crates/a/src/lib.rs".to_owned()),
        "{found:?}"
    );
    // a row for an item that code now uses excuses nothing, so it is stale
    let found = findings(&tree("exempt-now-used", |files| {
        edit(
            files,
            "crates/b/src/main.rs",
            "fn main() {",
            "fn main() {\n    let _ = a::LIMIT;",
        );
    }));
    assert!(
        found.contains(&"stale exemption: LIMIT in crates/a/src/lib.rs".to_owned()),
        "{found:?}"
    );
    let found = findings(&tree("exempt-opt-out", |files| {
        edit(
            files,
            "tools/unused/exempt.tsv",
            "the README documents\n",
            "the README documents\ncrates/a/src/lib.rs\tfn private\ta function kept for a reason\n",
        );
    }));
    assert!(!found.iter().any(|f| f.contains("private")), "{found:?}");
}

#[test]
fn an_exemption_without_a_reason_is_an_error() {
    let root = tree("exempt-no-reason", |files| {
        edit(
            files,
            "tools/unused/exempt.tsv",
            "\ta named limit that the README documents",
            "\t",
        );
    });
    let err = check(&root).unwrap_err();
    assert!(err.contains("exempt.tsv: line 3"), "{err}");
}

#[test]
fn the_real_exemption_table_reads() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = fs::read_to_string(root.join("exempt.tsv")).unwrap();
    let rows = vtium_unused::check::read_exemptions(&text).unwrap();
    assert!(rows.iter().all(|r| !r.reason.is_empty()));
}

#[test]
fn a_test_hook_behind_cfg_test_or_the_test_hooks_feature_is_no_finding() {
    let found = findings(&tree("test-hooks", |files| {
        edit(
            files,
            "crates/a/src/lib.rs",
            "/// Only b's tests call it.\npub fn used_by_b_tests() {}",
            "/// Only b's tests call it.\n#[cfg(any(test, feature = \"test-hooks\"))]\npub fn used_by_b_tests() {}",
        );
        edit(
            files,
            "crates/a/src/lib.rs",
            "/// Nothing names it.\npub fn unused_fn() {}",
            "/// Nothing names it.\n#[cfg(feature = \"test-hooks\")]\npub fn unused_fn() {}",
        );
    }));
    assert!(
        !found.contains(&"fn: used_by_b_tests".to_owned()),
        "{found:?}"
    );
    assert!(!found.contains(&"fn: unused_fn".to_owned()), "{found:?}");
    assert!(
        found.contains(&"method: Thing::unused_method".to_owned()),
        "{found:?}"
    );
}

#[test]
fn a_const_named_as_an_inline_format_argument_is_used() {
    let found = findings(&tree("format-arg", |files| {
        edit(
            files,
            "crates/a/src/lib.rs",
            "/// A limit that the README documents.",
            "/// Says the limit.\npub fn say() -> String {\n    format!(\"at most {LIMIT_SAID} and {{literal}}\")\n}\n\n/// Named only in say's format string.\npub const LIMIT_SAID: usize = 4;\n\n/// A limit that the README documents.",
        );
        edit(
            files,
            "crates/b/src/main.rs",
            "fn main() {",
            "fn main() {\n    let _ = a::say();",
        );
    }));
    assert!(
        !found.contains(&"const: LIMIT_SAID".to_owned()),
        "{found:?}"
    );
    assert!(!found.contains(&"fn: say".to_owned()), "{found:?}");
}

#[test]
fn a_fn_returning_impl_trait_with_an_equals_ends_at_its_body() {
    let found = findings(&tree("impl-eq", |files| {
        edit(
            files,
            "crates/a/src/lib.rs",
            "/// A limit that the README documents.",
            "/// Its characters.\npub fn chars() -> impl Iterator<Item = char> {\n    \"ab\".chars()\n}\n\n/// b calls it; it calls chars.\npub fn count() -> usize {\n    chars().count()\n}\n\n/// A limit that the README documents.",
        );
        edit(
            files,
            "crates/b/src/main.rs",
            "fn main() {",
            "fn main() {\n    let _ = a::count();",
        );
    }));
    assert!(!found.contains(&"fn: chars".to_owned()), "{found:?}");
    assert!(!found.contains(&"fn: count".to_owned()), "{found:?}");
}
