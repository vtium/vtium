//! The menu's check, which the tests below run: every markdown page under
//! `docs/` that `exclude_docs` keeps is in `nav` or matched by
//! `not_in_nav`, and every `nav` entry names a page (ADR-1502 D3).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::{Pattern, Site};

impl Pattern {
    /// Whether the pattern matches `path`, a file's path under `docs/` with
    /// `/` between its segments. As in a `.gitignore`, a pattern that matches
    /// a directory matches every file under it.
    pub(crate) fn matches(&self, path: &str) -> bool {
        let parts: Vec<&str> = path.split('/').collect();
        (1..=parts.len()).any(|k| {
            let is_dir = k < parts.len();
            (is_dir || !self.dir_only) && segments_match(&self.segments, &parts[..k])
        })
    }
}

fn segments_match(pattern: &[String], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((first, rest)) if first == "**" => {
            (0..=path.len()).any(|skip| segments_match(rest, &path[skip..]))
        }
        Some((first, rest)) => match path.split_first() {
            Some((seg, path_rest)) => {
                wildcard(first.as_bytes(), seg.as_bytes()) && segments_match(rest, path_rest)
            }
            None => false,
        },
    }
}

/// `*` matches any run of bytes within one segment, `?` any one byte.
fn wildcard(pattern: &[u8], text: &[u8]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some((b'*', rest)) => (0..=text.len()).any(|skip| wildcard(rest, &text[skip..])),
        Some((b'?', rest)) => !text.is_empty() && wildcard(rest, &text[1..]),
        Some((c, rest)) => text.first() == Some(c) && wildcard(rest, &text[1..]),
    }
}

/// Every markdown page under `docs`, as paths under it with `/` between
/// their segments, in sorted order.
fn pages(docs: &Path) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    walk(docs, "", &mut out)?;
    out.sort();
    Ok(out)
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|n| format!("{}: a name that is not UTF-8: {n:?}", dir.display()))?;
        let rel = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        let kind = entry.file_type().map_err(|e| format!("{rel}: {e}"))?;
        if kind.is_dir() {
            walk(&entry.path(), &rel, out)?;
        } else if name.ends_with(".md") {
            out.push(rel);
        }
    }
    Ok(())
}

/// Each fault of the menu against the pages under `docs`, one sentence each:
/// a `nav` entry that names no page, or names one `exclude_docs` leaves out,
/// and a page that is neither in `nav` nor matched by `not_in_nav`.
fn faults(site: &Site, docs: &Path) -> Result<Vec<String>, String> {
    let excluded = |p: &str| site.exclude_docs.iter().any(|pat| pat.matches(p));
    let mut out = Vec::new();
    for entry in &site.nav {
        if entry
            .split('/')
            .any(|s| s == ".." || s == "." || s.is_empty())
        {
            out.push(format!(
                "nav names `{entry}`, which is not a plain path under docs/"
            ));
        } else if !docs.join(entry).is_file() {
            out.push(format!(
                "nav names `{entry}`, which is not a file under docs/"
            ));
        } else if excluded(entry) {
            out.push(format!(
                "nav names `{entry}`, which exclude_docs leaves out of the site"
            ));
        }
    }
    let in_nav: BTreeSet<&str> = site.nav.iter().map(String::as_str).collect();
    for page in pages(docs)? {
        if excluded(&page) || in_nav.contains(page.as_str()) {
            continue;
        }
        if !site.not_in_nav.iter().any(|pat| pat.matches(&page)) {
            out.push(format!(
                "docs/{page} is in neither nav nor not_in_nav: give it a place in zensical.toml's menu, or list it in not_in_nav when a page links it"
            ));
        }
    }
    Ok(out)
}

fn pat(s: &str) -> Pattern {
    Pattern::parse(s).unwrap().unwrap()
}

#[test]
fn an_anchored_directory_pattern_matches_only_under_that_directory_at_the_top() {
    let p = pat("/scripts/");
    assert!(p.matches("scripts/adr"));
    assert!(p.matches("scripts/sub/x.md"));
    assert!(!p.matches("scripts"));
    assert!(!p.matches("heads/scripts/x.md"));
}

#[test]
fn a_pattern_with_no_slash_matches_at_any_depth() {
    let p = pat("*.tsv");
    assert!(p.matches("modes.tsv"));
    assert!(p.matches("architecture/term/ADR-1000-modes.tsv"));
    assert!(!p.matches("modes.md"));
    assert!(!p.matches("modes.tsv.md"));
}

#[test]
fn a_slash_inside_a_pattern_anchors_it_at_the_top() {
    let p = pat("figures/README.md");
    assert!(p.matches("figures/README.md"));
    assert!(!p.matches("architecture/term/figures/README.md"));
}

#[test]
fn a_double_star_matches_any_number_of_directories() {
    let p = pat("**/figures/README.md");
    assert!(p.matches("figures/README.md"));
    assert!(p.matches("architecture/term/figures/README.md"));
    assert!(!p.matches("figures/notes.md"));
}

#[test]
fn a_star_stays_within_one_segment() {
    let p = pat("/architecture/*/ADR-*.md");
    assert!(p.matches("architecture/term/ADR-1000-the-modes.md"));
    assert!(!p.matches("architecture/INDEX.md"));
    assert!(!p.matches("architecture/term/old/ADR-1000-x.md"));
    assert!(!p.matches("architecture/term/README.md"));
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn every_page_under_docs_is_in_the_menu_and_every_entry_is_a_page() {
    let text = std::fs::read_to_string(root().join("zensical.toml")).unwrap();
    let site = Site::parse(&text).unwrap();
    let found = faults(&site, &root().join("docs")).unwrap();
    assert!(found.is_empty(), "the site's menu:\n{}", found.join("\n"));
}

/// A small docs tree of its own, with a page the menu leaves out and an
/// entry that names a missing page, so the check is seen to catch both.
#[test]
fn a_page_left_out_and_an_entry_with_no_page_are_both_faults() {
    let docs = std::env::temp_dir().join(format!("vtium-site-menu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&docs);
    for page in [
        "index.md",
        "stray.md",
        "architecture/INDEX.md",
        "architecture/term/ADR-1000-x.md",
        "scripts/notes.md",
        "figures/README.md",
    ] {
        let path = docs.join(page);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "# A page\n").unwrap();
    }
    let site = Site::parse(
        r#"
[project]
nav = [
  { "Home" = ["index.md"] },
  { "Gone" = "missing.md" },
  { "Hidden" = "scripts/notes.md" },
  { "Decisions" = "architecture/INDEX.md" },
  { "Out" = "https://github.com/vtium/vtium" },
]
exclude_docs = """
/scripts/
**/figures/README.md
"""
not_in_nav = """
/architecture/*/ADR-*.md
"""
"#,
    )
    .unwrap();
    let found = faults(&site, &docs).unwrap();
    let _ = std::fs::remove_dir_all(&docs);
    assert_eq!(
        found,
        [
            "nav names `missing.md`, which is not a file under docs/",
            "nav names `scripts/notes.md`, which exclude_docs leaves out of the site",
            "docs/stray.md is in neither nav nor not_in_nav: give it a place in zensical.toml's menu, or list it in not_in_nav when a page links it",
        ]
    );
}
