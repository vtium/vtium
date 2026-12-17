//! The font files that the trial of a look draws though the batch does
//! not list them.
//!
//! The trial of a look draws a font that root installed for everyone and
//! that is not active yet. Such a file lies in one of the font folders
//! (`font-paths`, the package's fonts and kbd's console fonts), passes
//! the trust rule on the file vtium opens, and is not turned off by a
//! `-` line of the batch file, for the file itself or a folder above it.
//! The person keeps the trial only with `k` at the machine, and the
//! activation lasts past the next login only once the configuration that
//! activates it is installed. A file elsewhere that the batch does not
//! list is refused before vtium looks at it, whether anything is there or
//! not, so a program learns nothing of the paths that exist and no mount
//! wakes for it.
//!
//! The font set's helper draws only the files it is told are active. So
//! while a trial runs, and while its session keeps the look, the helper of
//! the font set it tries is told those files beside the batch's
//! ([`App::launcher_for`]), and it starts again with the batch alone once
//! the trial goes back or the session ends. A font set names a font by
//! its family too, and the console reads no font file to learn its
//! family, so the files of a family are found by their names, as the font
//! helper finds a family's file to name it as not active: a kbd console
//! font named for the family, and the outline files named for the family
//! and one of its four styles. The helper then reads each of those files
//! and takes the faces whose family matches.
//!
//! References:
//! - The UI spec's fonts and looks page, decision 1 (docs/design-notes/vtium-config/ui-spec/fonts-and-looks.md): Use draws a font that is installed for everyone and trusted but not active yet; the trial lasts only when the person presses k at the machine, and the activation installs with Save.
//! - ADR-1205 D4: the trust rule on the file opened, a `-PATH` line turns a file off, and a path the batch does not list is refused before vtium looks at it.
//! - The fonts and looks page, decision 4: a font set's text font draws in Regular, Bold, Italic and Bold Italic.

use std::path::{Path, PathBuf};

use vtium_settings::batch::{Batch, COMPRESSED, CONSOLE_FONT_FOLDERS, Entry, FONT_SUFFIXES};
use vtium_settings::cullet::{Check, Gate, Refused};

use super::App;
use crate::helper::Launcher;

/// The most entries vtium reads in one folder of fonts while it looks
/// for a family's files, as the font helper bounds its own walk.
const ENTRIES_MAX: usize = 65536;

/// How many folders deep below a font folder vtium looks for a family's
/// files: `/usr/share/fonts/TTF/x.ttf` is one deep.
const DEPTH_MAX: usize = 8;

/// The file name extensions of an outline font file.
const OUTLINE: [&str; 4] = ["ttf", "otf", "ttc", "otc"];

/// The four styles a family's files are named for after the family,
/// besides the family's name alone.
const STYLES: [&str; 5] = ["regular", "bold", "italic", "bolditalic", "oblique"];

/// Where the font file at `path`, which a look's trial needs, stands.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Stands {
    /// The batch lists it, or nothing is at the path, which the font set
    /// draws past as a missing font.
    Drawn,
    /// The trial draws it beside the batch.
    Added,
    /// vtium refuses it.
    Refused,
}

/// Whether the batch `batch` turns `path` off with a `-` line, for the
/// file or a folder above it.
fn turned_off(batch: &Batch, path: &Path) -> bool {
    path.ancestors().any(|p| batch.turns_off(p))
}

/// The trust rule on the file at `path` alone, as vtium judges a file the
/// batch lists, through `gate`'s rule and mount table.
fn trusted(gate: &Gate, path: &Path) -> Result<(), Refused> {
    match &gate.mounts {
        Some(mounts) => vtium_settings::cullet::check(path, &gate.rule, mounts),
        None => {
            let mounts = vtium_settings::mounts::Mounts::system().unwrap_or_default();
            vtium_settings::cullet::check(path, &gate.rule, &mounts)
        }
    }
}

/// Where the font file at `path` stands for a look's trial, with `gate`
/// the console's and `folders` the font folders.
pub(super) fn stands(gate: &Gate, folders: &[PathBuf], path: &Path) -> Stands {
    let missing = |r: &Refused| r.check == Check::Missing;
    if gate.holds(path) {
        return match gate.open(path) {
            Err(r) if !missing(&r) => Stands::Refused,
            _ => Stands::Drawn,
        };
    }
    // refused before vtium looks at the path
    if !vtium_settings::fontpath::inside(path, folders) || turned_off(&gate.batch, path) {
        return Stands::Refused;
    }
    match trusted(gate, path) {
        Ok(()) => Stands::Added,
        Err(r) if missing(&r) => Stands::Drawn,
        Err(_) => Stands::Refused,
    }
}

/// `name` lowercased, with blanks, `-` and `_` left out, as the font
/// helper compares a family with a file's name.
fn key(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

/// `name` less a compression's suffix and then a kbd font's suffix.
fn console_stem(name: &str) -> &str {
    let name = COMPRESSED
        .iter()
        .filter(|z| !z.is_empty())
        .find_map(|z| name.strip_suffix(z))
        .unwrap_or(name);
    FONT_SUFFIXES
        .iter()
        .filter(|s| !s.is_empty())
        .find_map(|s| name.strip_suffix(s))
        .unwrap_or(name)
}

/// Whether the file named `name` is a file of the family whose key is
/// `family`: a kbd console font named for the family, in a folder of
/// kbd's, or an outline font named for the family, alone or with one of
/// its styles after it.
fn of_family(name: &str, family: &str, console: bool) -> bool {
    if console {
        return key(console_stem(name)) == family;
    }
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    if !OUTLINE.iter().any(|o| o.eq_ignore_ascii_case(ext)) {
        return false;
    }
    let stem = key(stem);
    stem.strip_prefix(family)
        .is_some_and(|rest| rest.is_empty() || STYLES.contains(&rest))
}

/// The files under `folders` named for the font family `family`, found by
/// their names alone: no file is opened. Each folder is read
/// [`DEPTH_MAX`] folders deep, and at most [`ENTRIES_MAX`] entries of
/// each folder.
pub(super) fn family_files(family: &str, folders: &[PathBuf]) -> Vec<PathBuf> {
    let family = key(family);
    let mut found = Vec::new();
    if family.is_empty() {
        return found;
    }
    for root in folders {
        let console = CONSOLE_FONT_FOLDERS.iter().any(|c| Path::new(c) == root);
        let mut pending = vec![(root.clone(), 0usize)];
        while let Some((dir, depth)) = pending.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten().take(ENTRIES_MAX) {
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                let path = entry.path();
                if kind.is_dir() {
                    if depth < DEPTH_MAX {
                        pending.push((path, depth.saturating_add(1)));
                    }
                } else if entry
                    .file_name()
                    .to_str()
                    .is_some_and(|n| of_family(n, &family, console))
                {
                    found.push(path);
                }
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// The batch of `batch`'s entries, with each of `added` that it does not
/// hold after them.
fn with_added(batch: &Batch, added: &[PathBuf]) -> Batch {
    let mut entries = batch.entries().to_vec();
    for path in added {
        if !batch.holds(path) && !turned_off(batch, path) {
            entries.push(Entry::Path(path.clone()));
        }
    }
    Batch::new(entries)
}

impl App {
    /// The font files that the trials of looks and the looks that
    /// sessions keep draw with the font set `name` beside the batch, in
    /// order, each once.
    fn tried_fonts(&self, name: &str) -> Vec<PathBuf> {
        let trying = self.served().and_then(|s| match &s.asker {
            super::conf_trial::Asker::Console(laid) => Some(laid),
            super::conf_trial::Asker::Socket(_) => None,
        });
        let kept = self
            .ran
            .as_ref()
            .and_then(|r| r.kept.as_ref())
            .map_or(&[][..], |k| k.looks());
        let mut fonts: Vec<PathBuf> = self
            .laying
            .iter()
            .chain(trying)
            .chain(&self.kept_looks)
            .chain(kept)
            .filter(|laid| laid.set.as_deref() == Some(name))
            .flat_map(|laid| laid.fonts.iter().cloned())
            .collect();
        fonts.sort();
        fonts.dedup();
        fonts
    }

    /// The launcher the helper of the font set `name` starts from: the
    /// console's, whose active fonts also hold the files a trial of a
    /// look, or a look a session keeps, draws with that set beside the
    /// batch.
    pub(super) fn launcher_for(&self, name: &str) -> Result<Launcher, String> {
        let launcher = self.launcher.clone()?;
        let added = self.tried_fonts(name);
        if added.is_empty() {
            return Ok(launcher);
        }
        let owner = launcher.owner();
        let batch = with_added(&crate::font::gate().batch, &added);
        Ok(launcher.with_active(owner, &batch))
    }

    /// Starts again each font helper whose active fonts are not those
    /// [`App::launcher_for`] gives its font set now, as when a trial of a
    /// look starts, goes back or is kept, or a session that kept a look
    /// ends: the helper draws the set's glyphs again from the files it is
    /// told, and each head that draws the set asks for its glyphs again.
    pub(super) fn rehelp_tried(&mut self) {
        let names: Vec<String> = self.frits.keys().cloned().collect();
        for name in names {
            let Ok(launcher) = self.launcher_for(&name) else {
                continue;
            };
            let Some(frit) = self.frits.get_mut(&name) else {
                continue;
            };
            let Some(helper) = frit.helper.as_mut() else {
                continue;
            };
            if helper.active() == launcher.active() {
                continue;
            }
            helper.begin_again(&launcher);
            frit.own.clear();
            frit.asked.clear();
            for h in 0..self.heads.len() {
                let Some(head) = self.heads.get_mut(h) else {
                    continue;
                };
                if head.frit() != Some(name.as_str()) {
                    continue;
                }
                let mut visible: Vec<char> =
                    head.visible().into_iter().flat_map(|s| s.chars).collect();
                visible.sort_unstable();
                visible.dedup();
                for v in head.views.values_mut() {
                    v.glyphs_changed(&visible);
                }
                head.draw_now = true;
                self.ask_glyphs(h);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A family's files are those named for the family, alone or with one
    // of its four styles, with case, blanks, `-` and `_` ignored; a family
    // whose name only begins the same does not take them.
    #[test]
    fn a_family_s_files_are_named_for_it_and_its_styles() {
        let family = key("Cascadia Code NF");
        for name in [
            "CascadiaCodeNF.ttf",
            "CascadiaCodeNF-Regular.ttf",
            "CascadiaCodeNF-Bold.otf",
            "cascadia_code_nf-italic.TTF",
            "CascadiaCodeNF-BoldItalic.ttc",
        ] {
            assert!(of_family(name, &family, false), "{name}");
        }
        for name in [
            "CascadiaCodeNFMono-Regular.ttf",
            "CascadiaCode-Regular.ttf",
            "CascadiaCodeNF-Regular.bdf",
            "CascadiaCodeNF-Light.ttf",
            "CascadiaCodeNF",
        ] {
            assert!(!of_family(name, &family, false), "{name}");
        }
        let console = key("ter-v16n");
        assert!(of_family("ter-v16n.psf.gz", &console, true));
        assert!(!of_family("ter-v16b.psf.gz", &console, true));
    }
}
