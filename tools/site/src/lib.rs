//! The documentation site's menu, read from `zensical.toml`, checked against
//! the pages under `docs/` (ADR-1502 D3).
//!
//! Zensical's strict build fails on a link to a missing page or anchor, but
//! it builds a page that the menu leaves out without a warning, and it says
//! nothing of a menu entry that names a missing file. The check in `menu`
//! finds both:
//! a markdown page under `docs/` that `exclude_docs` keeps and that is
//! neither in `nav` nor matched by `not_in_nav`, and a `nav` entry that names
//! no page.
//!
//! `exclude_docs` and `not_in_nav` hold patterns written as a `.gitignore`'s
//! lines are, which is how Zensical reads them. [`Pattern`] reads the part of
//! that syntax the site uses: `*`, `?` and `**`, a leading `/` or a `/` inside
//! the pattern that anchors it at `docs/`, and a trailing `/` that matches
//! only a directory. It refuses a negation (`!`), a character class (`[`) and
//! an escape (`\`), so a pattern it cannot read fails the test instead of
//! being read wrong.
//!
//! The crate also checks the two index pages ADR-1508 adds, in `api` for
//! the crates' interfaces and in [`release`] for the releases, and, in
//! `social`, the social card in each built page's head, the preview a
//! shared link to the site shows. The checks are tests, so
//! `cargo test -p vtium-site` runs them, and their code is built only for
//! the tests. The social card's check reads the built site, so its test is
//! ignored by default and `make docs` runs it after the build. [`release::for_github`] writes a release's
//! GitHub notes from its page, which the `release-notes` command runs.

#[cfg(test)]
mod api;
#[cfg(test)]
mod menu;
pub mod release;
#[cfg(test)]
mod social;

/// One line of `exclude_docs` or `not_in_nav`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    /// The pattern's path segments, with `**` for any number of segments.
    segments: Vec<String>,
    /// A trailing `/`: the pattern matches a directory, and so every file
    /// under it, and never a file of that name.
    dir_only: bool,
}

impl Pattern {
    /// Reads one pattern line. A blank line or a `#` comment gives `None`.
    pub fn parse(line: &str) -> Result<Option<Pattern>, String> {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return Ok(None);
        }
        if line.starts_with('!') || line.contains('[') || line.contains('\\') {
            return Err(format!(
                "the pattern `{line}` uses a negation, a character class or an escape, which this check does not read"
            ));
        }
        let dir_only = line.ends_with('/');
        let body = line.trim_end_matches('/');
        // A `/` at the start or inside the pattern anchors it at docs/;
        // without one, it matches at any depth.
        let anchored = body.contains('/');
        let body = body.trim_start_matches('/');
        if body.is_empty() {
            return Err(format!("the pattern `{line}` names nothing"));
        }
        let mut segments: Vec<String> = Vec::new();
        if !anchored {
            segments.push("**".to_owned());
        }
        segments.extend(body.split('/').map(str::to_owned));
        Ok(Some(Pattern { segments, dir_only }))
    }
}

/// Every pattern of a multiline `exclude_docs` or `not_in_nav` value.
pub fn patterns(text: &str) -> Result<Vec<Pattern>, String> {
    let mut out = Vec::new();
    for line in text.lines() {
        if let Some(p) = Pattern::parse(line)? {
            out.push(p);
        }
    }
    Ok(out)
}

/// What the check reads from `zensical.toml`.
#[derive(Debug)]
pub struct Site {
    /// Every page `nav` names, as written, outside addresses left out.
    pub nav: Vec<String>,
    pub exclude_docs: Vec<Pattern>,
    pub not_in_nav: Vec<Pattern>,
    /// The site's address, `site_url`, which ends in `/`.
    pub site_url: Option<String>,
}

impl Site {
    /// Reads the text of a `zensical.toml`, whose settings sit under
    /// `[project]`.
    pub fn parse(text: &str) -> Result<Site, String> {
        let table: toml::Table = text.parse().map_err(|e| format!("zensical.toml: {e}"))?;
        let project = table
            .get("project")
            .and_then(toml::Value::as_table)
            .ok_or("zensical.toml has no [project] table")?;
        let mut nav = Vec::new();
        collect_nav(
            project
                .get("nav")
                .ok_or("zensical.toml's [project] has no nav")?,
            &mut nav,
        )?;
        let multiline = |key: &str| -> Result<Vec<Pattern>, String> {
            match project.get(key) {
                None => Ok(Vec::new()),
                Some(toml::Value::String(s)) => patterns(s).map_err(|e| format!("{key}: {e}")),
                Some(_) => Err(format!("zensical.toml's {key} is not a string")),
            }
        };
        Ok(Site {
            nav,
            exclude_docs: multiline("exclude_docs")?,
            not_in_nav: multiline("not_in_nav")?,
            site_url: match project.get("site_url") {
                None => None,
                Some(toml::Value::String(s)) if s.ends_with('/') => Some(s.clone()),
                Some(_) => {
                    return Err("zensical.toml's site_url is not an address that ends in /".into());
                }
            },
        })
    }
}

/// Every page a `nav` value names: a string is a page or an address, an
/// array a list of entries, and a table a title over a page or a section.
fn collect_nav(value: &toml::Value, out: &mut Vec<String>) -> Result<(), String> {
    match value {
        toml::Value::String(s) => {
            if !(s.starts_with("https://") || s.starts_with("http://")) {
                out.push(s.clone());
            }
            Ok(())
        }
        toml::Value::Array(items) => items.iter().try_for_each(|v| collect_nav(v, out)),
        toml::Value::Table(t) => t.values().try_for_each(|v| collect_nav(v, out)),
        other => Err(format!(
            "zensical.toml's nav holds {other}, which is neither a page, a list nor a titled entry"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_lines_and_comments_are_no_patterns() {
        assert_eq!(Pattern::parse("   ").unwrap(), None);
        assert_eq!(Pattern::parse("# a note").unwrap(), None);
    }

    #[test]
    fn syntax_this_check_does_not_read_is_refused() {
        for line in ["!keep.md", "page[12].md", "a\\#b.md", "/"] {
            assert!(Pattern::parse(line).is_err(), "{line}");
        }
    }

    #[test]
    fn nav_gives_every_page_and_leaves_out_addresses() {
        let site = Site::parse(
            r#"
[project]
nav = [
  { "Home" = ["index.md", { "Showcase" = "showcase/README.md" }] },
  "plain.md",
  { "Out" = "https://github.com/vtium/vtium/blob/main/AGENTS.md" },
]
"#,
        )
        .unwrap();
        assert_eq!(site.nav, ["index.md", "showcase/README.md", "plain.md"]);
    }
}
