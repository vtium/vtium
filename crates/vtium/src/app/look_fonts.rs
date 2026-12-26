//! The font files that the trial of a look draws though the batch does
//! not list them, and the helper that draws them for the head that tries
//! the look.
//!
//! The trial of a look draws a font that root installed for everyone and
//! that is not active yet. Such a file lies in one of the font folders
//! (`font-paths`, else the system font folders, then the package's fonts
//! and kbd's console fonts), passes the trust rule on the file vtium
//! opens, and is not turned off: neither by a `-` line of the batch file,
//! for the file itself or a folder above it, nor by root's entry that
//! turns off or replaces a package's list that names it. The person keeps
//! the trial only with `k` at the machine, and the activation lasts past
//! the next login only once the configuration that activates it is
//! installed. A file elsewhere that the batch does not list is refused
//! before vtium looks at it, whether anything is there or not, so a
//! program learns nothing of the paths that exist and no mount wakes for
//! it.
//!
//! A font set names a font by its family too, and the console reads no
//! font file to learn its family, so the files of a family are found by
//! their names, as the font helper's search takes a family's file by its
//! name first ([`vtium_settings::fontpath::named_for`]): a kbd console font
//! named for the family, and an outline file named for the family alone or
//! with `Regular` after it. vtium-config's guard on Use takes the same
//! files, so the two agree on what the trial draws. vtium looks for them
//! only once every other check of the look passes, in one walk of the
//! font folders for all of the set's families, which reads at most
//! [`WALK_ENTRIES_MAX`] entries and takes at most [`FAMILY_FILES_MAX`]
//! files. A walk that would pass either bound adds no family's file, so
//! the trial draws those families from the batch alone, as before the
//! trial; a program that asks again and again costs a bounded walk each
//! time, and a refused trial costs none.
//!
//! The head that tries the look draws from a helper of its own, keyed by
//! the font set, the head and the lines of the set where the trial
//! carries the set, and the files the trial adds, and told those files
//! beside the batch's ([`App::launcher_for`]). It keeps that helper while
//! its session keeps the look. Every other head that draws the same font set
//! keeps the helper it shares, which is never told the added files and
//! never starts again for the trial. The trying head's helper goes when
//! the trial goes back or runs out, when the session that kept the look
//! ends, when a second trial on the head tries another look, and when
//! vtium starts again ([`App::own_helpers`]).
//!
//! References:
//! - The UI spec's fonts and looks page, decision 1 (<https://github.com/vtium/vtium-config/blob/main/docs/design-notes/vtium-config/ui-spec/fonts-and-looks.md>): Use draws a font that is installed for everyone and trusted but not active yet; the trial lasts only when the person presses k at the machine, and the activation installs with Save. The page lists this decision among the records it overrides, so it replaces ADR-1205 D4's notes of 2026-11-28 to 2026-11-30 on what a trial may draw.
//! - The maintainer's decision of 2026-12-17: the head that tries a look gets a helper of its own, keyed by the font set and the files the trial adds, and other heads keep the shared helper.
//! - ADR-1205 D4: the trust rule on the file opened, a `-PATH` line turns a file and the folders below it off, and a list root turned off is turned off on purpose.
//! - ADR-1500 D8: the font helper takes a family's file by its name first.

use std::path::{Path, PathBuf};

use vtium_settings::batch::{Batch, CONSOLE_FONT_FOLDERS, Entry};
use vtium_settings::cullet::{Check, Gate, Refused};
use vtium_settings::fontpath;

use super::App;
use crate::font::Chosen;
use crate::helper::Launcher;

/// The most entries vtium reads in one walk of the font folders for a
/// trial's families, over every folder: the font helper's bound on one
/// folder's entries, `FAMILY_ENTRIES_MAX`, taken over the whole walk.
const WALK_ENTRIES_MAX: usize = 65536;

/// The most files of the families one walk takes, as the font helper's
/// `FAMILY_FILES_MAX` bounds the files one family search opens.
const FAMILY_FILES_MAX: usize = 4096;

/// How many folders deep below a font folder vtium looks for a family's
/// outline files, as the font helper's `FONT_DEPTH_MAX` reaches:
/// `/usr/share/fonts/TTF/x.ttf` is one deep. A kbd console font lies in
/// its folder itself.
const DEPTH_MAX: usize = 8;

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

/// Whether root turned `path` off in the batch `batch`: a `-` line for
/// the file or a folder above it, or root's entry that turns off or
/// replaces a package's list that names it.
fn turned_off(batch: &Batch, path: &Path) -> bool {
    path.ancestors().any(|p| batch.turns_off(p)) || batch.masked_by(path).is_some()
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
    // a file the batch does not list draws in a trial only from a font
    // folder, and only where root has not turned it off (the fonts and
    // looks page, decision 1); vtium decides both from the path's text
    // before it looks at the path
    if !fontpath::inside(path, folders) || turned_off(&gate.batch, path) {
        return Stands::Refused;
    }
    match trusted(gate, path) {
        Ok(()) => Stands::Added,
        Err(r) if missing(&r) => Stands::Drawn,
        Err(_) => Stands::Refused,
    }
}

/// The files under `folders` that a `font:` source of one of `families`
/// takes by its name ([`fontpath::named_for`]), found by their names
/// alone: no file is opened. A kbd console-font folder is read itself,
/// and every other folder [`DEPTH_MAX`] folders deep. `None` where the
/// walk would read more than [`WALK_ENTRIES_MAX`] entries or take more
/// than [`FAMILY_FILES_MAX`] files.
pub(super) fn family_files(families: &[String], folders: &[PathBuf]) -> Option<Vec<PathBuf>> {
    walk(families, folders, WALK_ENTRIES_MAX, FAMILY_FILES_MAX)
}

/// [`family_files`], reading at most `entries_max` entries and taking at
/// most `files_max` files.
fn walk(
    families: &[String],
    folders: &[PathBuf],
    entries_max: usize,
    files_max: usize,
) -> Option<Vec<PathBuf>> {
    let mut found = Vec::new();
    if families.is_empty() {
        return Some(found);
    }
    #[cfg(test)]
    WALKS.with(|w| w.set(w.get().saturating_add(1)));
    let mut read = 0_usize;
    for root in folders {
        let console = CONSOLE_FONT_FOLDERS.iter().any(|c| Path::new(c) == root);
        let depth_max = if console { 0 } else { DEPTH_MAX };
        let mut pending = vec![(root.clone(), 0_usize)];
        while let Some((dir, depth)) = pending.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                read = read.saturating_add(1);
                if read > entries_max {
                    return None;
                }
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                let path = entry.path();
                if kind.is_dir() {
                    if depth < depth_max {
                        pending.push((path, depth.saturating_add(1)));
                    }
                    continue;
                }
                let name = entry.file_name();
                let Some(name) = name.to_str() else {
                    continue;
                };
                if families
                    .iter()
                    .any(|family| fontpath::named_for(name, family, console))
                {
                    if found.len() >= files_max {
                        return None;
                    }
                    found.push(path);
                }
            }
        }
    }
    found.sort();
    found.dedup();
    Some(found)
}

/// The batch of `batch`'s entries, with each of `added` that it does not
/// hold and root has not turned off after them.
fn with_added(batch: &Batch, added: &[PathBuf]) -> Batch {
    let mut entries = batch.entries().to_vec();
    for path in added {
        if !batch.holds(path) && !turned_off(batch, path) {
            entries.push(Entry::Path(path.clone()));
        }
    }
    Batch::new(entries)
}

/// The key of the font set `name` among the frits in use, for a head that
/// draws `added` beside the batch, and draws the font set a look's trial
/// carries where `carried` gives that set's part of the key
/// ([`carried_key`]): `name` alone where it adds none and draws a set of
/// the frits' directory, so every such head shares one helper; and else
/// `name`, then `set` and the carried set's part for a carried set, then
/// each added file, each after a NUL, which no set's name, head's name or
/// path holds. So the key of a trial's helper is never a set's own, and a
/// carried set never shares the helper of an installed set of the same
/// name, whose text differs.
pub(super) fn frit_key(name: &str, carried: Option<&str>, added: &[PathBuf]) -> String {
    let mut key = name.to_owned();
    if let Some(carried) = carried {
        // an added file's path starts with `/`, so it never reads `set`
        key.push_str("\0set\0");
        key.push_str(carried);
    }
    for path in added {
        key.push('\0');
        key.push_str(&path.to_string_lossy());
    }
    key
}

/// The part of a frit's key ([`frit_key`]) for the font set whose lines,
/// with its layers in place, are `text`, carried by the trial of a look on
/// the head `head`: the head's name, then a NUL and the SHA-256 of the
/// lines. So a carried set's helper belongs to the head that tried it,
/// and a second trial that carries other lines under the same name draws
/// them from a helper of their own.
pub(super) fn carried_key(head: &str, text: &str) -> String {
    let digest = vtium_font::Sha256::digest(text.as_bytes());
    format!("{head}\0{}", vtium_font::sha256_hex(&digest))
}

/// The font set's name in the key `key` ([`frit_key`]), as a log line
/// names it.
pub(super) fn set_of(key: &str) -> &str {
    key.split('\0').next().unwrap_or(key)
}

impl App {
    /// The look that head `h` tries, or that its session keeps: as the
    /// candidate of its trial lays it, as the trial that runs or the
    /// trial of a configuration lays it, or as the session kept it.
    pub(super) fn laid_for(&self, h: usize) -> Option<&super::look_trial::Laid> {
        let head = self.heads.get(h)?;
        let trying = self.served().and_then(|s| match &s.asker {
            super::conf_trial::Asker::Console(laid) => Some(laid),
            super::conf_trial::Asker::Socket(_) => None,
        });
        // while the trial of a configuration runs, the looks as its
        // candidate lays them
        let kept = self
            .ran
            .as_ref()
            .and_then(|r| r.kept.as_ref())
            .map_or(&[][..], |k| k.looks());
        self.laying
            .iter()
            .chain(trying)
            .chain(kept)
            .chain(&self.kept_looks)
            .find(|laid| laid.head == head.name())
    }

    /// The font files that head `h` draws beside the batch with the font
    /// set it draws, and the part of its key ([`carried_key`]) where that
    /// set is the one the look's trial carries: those of the look it
    /// tries, or of the look its session keeps, where that look draws this
    /// font set; else none, from the frits' directory.
    pub(super) fn tried_for(&self, h: usize) -> (Option<String>, Vec<PathBuf>) {
        let Some(Chosen::Frit { name, .. }) = self.heads.get(h).and_then(|head| head.font.as_ref())
        else {
            return (None, Vec::new());
        };
        self.laid_for(h)
            .filter(|laid| laid.set.as_deref() == Some(name.as_str()))
            .map_or_else(
                || (None, Vec::new()),
                |laid| {
                    let carried = laid.carried.as_ref();
                    let key = carried.map(|set| carried_key(&laid.head, &set.text));
                    (key, laid.fonts.clone())
                },
            )
    }

    /// The font set, with its layers in place, that the look head `h`
    /// tries or keeps carries, where the look's text carried one.
    pub(super) fn carried_for(&self, h: usize) -> Option<&crate::helper::FritText> {
        self.laid_for(h).and_then(|laid| laid.carried.as_deref())
    }

    /// The launcher a font set's helper starts from: the console's, whose
    /// active fonts also hold `added`, the files the trial of a look adds
    /// beside the batch for the head that tries it.
    pub(super) fn launcher_for(&self, added: &[PathBuf]) -> Result<Launcher, String> {
        let launcher = self.launcher.clone()?;
        if added.is_empty() {
            return Ok(launcher);
        }
        let owner = launcher.owner();
        let batch = with_added(&crate::font::gate().batch, added);
        Ok(launcher.with_active(owner, &batch))
    }

    /// Gives each head the frit its font set and the files its trial adds
    /// call for, as when a trial of a look starts, goes back or is kept,
    /// or a session that kept a look ends: a head whose key changes draws
    /// from that key's helper and store, new ones where no head shares
    /// them, and asks for its glyphs again. A frit no head draws any more
    /// goes with its helper. A head whose key stays keeps its helper as it
    /// runs.
    pub(super) fn own_helpers(&mut self) {
        for h in 0..self.heads.len() {
            let Some(was) = self
                .heads
                .get(h)
                .and_then(|head| head.frit())
                .map(str::to_owned)
            else {
                continue;
            };
            self.share(h);
            let Some(head) = self.heads.get_mut(h) else {
                continue;
            };
            if head.frit() == Some(was.as_str()) {
                continue;
            }
            let mut visible: Vec<char> = head.visible().into_iter().flat_map(|s| s.chars).collect();
            visible.sort_unstable();
            visible.dedup();
            for v in head.views.values_mut() {
                v.glyphs_changed(&visible);
            }
            head.draw_now = true;
            self.ask_glyphs(h);
        }
        self.prune();
    }
}

#[cfg(test)]
thread_local! {
    /// How many walks of the font folders [`family_files`] made on this
    /// thread, for a test that a refused trial makes none.
    static WALKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// How many walks of the font folders [`family_files`] made on this
/// thread.
#[cfg(test)]
pub(super) fn walks() -> u32 {
    WALKS.with(std::cell::Cell::get)
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    // A walk that would read more entries, or take more files, than its
    // bounds allow takes no file, and within them it takes each file
    // named for a family, below the folder too.
    #[test]
    fn a_walk_past_its_bounds_takes_no_file() {
        let dir = crate::scratch::Scratch::new("look-fonts-walk-bounds");
        std::fs::create_dir_all(dir.join("TTF")).unwrap();
        for file in ["Wide.ttf", "TTF/Wide-Regular.otf", "TTF/Other.ttf"] {
            std::fs::write(dir.join(file), "").unwrap();
        }
        let families = ["Wide".to_owned()];
        let folders = [dir.to_path_buf()];
        let found = walk(&families, &folders, 16, 16).unwrap();
        assert_eq!(
            found,
            [dir.join("TTF/Wide-Regular.otf"), dir.join("Wide.ttf")]
        );
        assert_eq!(walk(&families, &folders, 16, 1), None, "past the files");
        assert_eq!(walk(&families, &folders, 3, 16), None, "past the entries");
    }
}
