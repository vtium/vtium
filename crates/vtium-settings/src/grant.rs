//! The grant of a live trial: the file in which root lets one console try
//! one font that the batch does not make active.
//!
//! vtium-config's Use draws a look on the console at once. The console
//! takes a trial only of the fonts the batch makes active, unless root has
//! written a grant for that console. vtium-config asks root for one
//! through `sudo vtium-config apply DIR`, and root writes it as
//! [`FILE`] in the console's run directory, `/run/vtium/ttyN/`, which only
//! root may write. The grant names the one font file or font set the
//! trial tries, as OSC 50 names it, and each font file that trial may draw
//! beyond the batch.
//!
//! The grant is a text file of lines, each a word, a tab and a value. The
//! first line is `font` and the font's name. Each line after it is `path`
//! and a font file's absolute path, at most [`PATHS_MAX`] of them. The
//! whole file is at most [`GRANT_MAX`] bytes. A grant in any other form
//! grants nothing. The console reads it only where root owns the file and
//! its folder and no one else can write either, and it drops the grant
//! when the trial ends.
//!
//! References:
//! - ADR-1205 D4, its note of 2026-11-30: root grants a trial of a font that is not active, under /run/vtium/<tty>/, for as long as the trial runs.

use std::path::{Path, PathBuf};

use crate::fontpath;

/// The folder that holds each VT's run directory, `/run/vtium/ttyN/`.
pub const RUN_DIR: &str = "/run/vtium";

/// The grant's file name in a VT's run directory.
pub const FILE: &str = "trial-grant";

/// The most bytes a grant holds.
pub const GRANT_MAX: usize = 64 * 1024;

/// The most font files a grant names.
pub const PATHS_MAX: usize = 64;

/// The longest name of a font a grant names, as OSC 50 names it: a path's
/// longest, `PATH_MAX`.
const NAME_MAX: usize = 4096;

/// A grant: the font the trial tries, and the font files it may draw that
/// the batch does not list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    /// The font file or font set, as OSC 50 names it.
    pub font: String,
    /// The font files the trial may draw beyond the batch, each an
    /// absolute path in its plain form.
    pub paths: Vec<PathBuf>,
}

/// The run directory of the VT `tty`, as `tty3`, under `run`: `None` where
/// `tty` is not the name of a VT, `tty` and a number from 1 to 63.
pub fn tty_dir(run: &Path, tty: &str) -> Option<PathBuf> {
    valid_tty(tty).then(|| run.join(tty))
}

/// Whether `tty` names a VT: `tty` and a number from 1 to 63, written with
/// no leading zero.
pub fn valid_tty(tty: &str) -> bool {
    tty.strip_prefix("tty")
        .filter(|n| !n.starts_with('0'))
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=63).contains(&n))
}

/// Whether `font` is a name a grant may hold: not empty, at most
/// `NAME_MAX` bytes, with no control character and no space at either
/// end. A name holding `/` is a font file's path, which must be plain
/// ([`fontpath::plain`]).
pub fn valid_font(font: &str) -> bool {
    !font.is_empty()
        && font.len() <= NAME_MAX
        && !font.chars().any(char::is_control)
        && font.trim() == font
        && (!font.contains('/') || fontpath::plain(font))
}

impl Grant {
    /// The grant's text, as root writes it.
    pub fn encode(&self) -> String {
        let mut out = format!("font\t{}\n", self.font);
        for path in &self.paths {
            out.push_str(&format!("path\t{}\n", path.display()));
        }
        out
    }

    /// The grant `bytes` hold, `None` where they hold no grant in the form
    /// this module gives: more than [`GRANT_MAX`] bytes, text that is not
    /// UTF-8, a first line other than `font` and a valid name, a line
    /// other than `path` and a plain absolute path after it, or more than
    /// [`PATHS_MAX`] paths.
    pub fn parse(bytes: &[u8]) -> Option<Grant> {
        if bytes.len() > GRANT_MAX {
            return None;
        }
        let text = std::str::from_utf8(bytes).ok()?;
        let mut lines = text.lines();
        let font = lines.next()?.strip_prefix("font\t")?;
        if !valid_font(font) {
            return None;
        }
        let mut paths = Vec::new();
        for line in lines {
            let path = line.strip_prefix("path\t")?;
            if !fontpath::plain(path) || paths.len() >= PATHS_MAX {
                return None;
            }
            paths.push(PathBuf::from(path));
        }
        Some(Grant {
            font: font.to_owned(),
            paths,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grant_reads_back_as_it_was_written() {
        let grant = Grant {
            font: "evening".to_owned(),
            paths: vec![
                "/usr/share/fonts/a.ttf".into(),
                "/usr/share/fonts/b.ttf".into(),
            ],
        };
        assert_eq!(Grant::parse(grant.encode().as_bytes()), Some(grant));
    }

    #[test]
    fn a_grant_in_another_form_grants_nothing() {
        for text in [
            "",
            "path\t/a.ttf\n",
            "font\t\n",
            "font\tx\x1b]2;y\n",
            "font\t/a/../b.ttf\n",
            "font\tx\npath\trelative.ttf\n",
            "font\tx\npath\t/a/../b.ttf\n",
            "font\tx\nfont\ty\n",
            "font\tx\n\n",
        ] {
            assert_eq!(Grant::parse(text.as_bytes()), None, "{text:?}");
        }
        let many: String = std::iter::once("font\tx\n".to_owned())
            .chain((0..=PATHS_MAX).map(|n| format!("path\t/f/{n}.ttf\n")))
            .collect();
        assert_eq!(Grant::parse(many.as_bytes()), None, "too many paths");
        assert_eq!(Grant::parse(&vec![b'a'; GRANT_MAX + 1]), None);
    }

    #[test]
    fn only_a_vt_s_name_has_a_run_directory() {
        let run = Path::new("/run/vtium");
        assert_eq!(tty_dir(run, "tty3"), Some(PathBuf::from("/run/vtium/tty3")));
        for tty in [
            "tty0", "tty64", "tty03", "pts/1", "tty", "tty3/..", "../tty3",
        ] {
            assert_eq!(tty_dir(run, tty), None, "{tty}");
        }
    }
}
