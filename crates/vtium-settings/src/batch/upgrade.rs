//! An upgrade of the package: the resources it newly ships, added to a
//! batch file that already exists.
//!
//! A machine whose batch file was written before an upgrade keeps the list
//! of active resources as it stood then, so a shader or a color scheme the
//! new package ships would stay inactive, and every preset that names it
//! would draw nothing. After an upgrade, root runs `vtium
//! activate-shipped`, which calls [`activate_shipped`]. It adds to the
//! batch file each file the package ships now and did not ship before,
//! unless the batch file already lists it, turns it off with a `-` line,
//! or a list in a `batch.d` folder activates it.
//!
//! What the package ships is what the list of a fresh install reads from
//! the package's folders, less the console font: [`shipped`]. What it
//! shipped before is the record that the last run kept, [`RECORD`], or,
//! on a machine that never kept one, what 0.1.0-alpha.13 shipped,
//! [`known_without_record`]. A file the administrator removed from the
//! batch file was shipped before, so it is not new and is never added
//! back.
//!
//! The batch file is replaced in one rename, and the file it replaces is
//! kept as `batch.conf.bak`, as every configuration file vtium-config
//! installs is. With no batch file, vtium uses the list of a fresh
//! install, which already holds everything the package ships, so nothing
//! is written.
//!
//! References:
//! - ADR-1205 D4, "An upgrade activates what the package newly ships": the decision of 2026-12-02, the record of known files, the files 0.1.0-alpha.13 shipped, the backup and the command.
//! - ADR-1201 D5: the one way a configuration file is replaced, keeping the old one as `NAME.bak`.

use super::words;
use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::{BATCH_MAX, Batch, Entry, FRESH_FONTS, Finding, Places, folder_files};
use crate::Trust;

/// The record of the files the package shipped when vtium last
/// read the batch file after an upgrade, or wrote it from the list of a
/// fresh install: set at build time with `VTIUM_SHIPPED_RECORD`, as the
/// batch file is with `VTIUM_BATCH`.
pub const RECORD: &str = match option_env!("VTIUM_SHIPPED_RECORD") {
    Some(path) => path,
    None => "/var/lib/vtium/shipped.conf",
};

/// The color schemes 0.1.0-alpha.13 shipped in the package's palette
/// folder. That release is the last one before the record, so on a
/// machine with no record these are known, with [`FRESH_FONTS`] and the
/// pointer file, which it shipped too. The list is copied from that
/// release's tree, and a test checks that the package still ships each
/// one.
pub const PALETTES_BEFORE_RECORD: [&str; 14] = [
    "catppuccin-frappe.palette",
    "catppuccin-latte.palette",
    "catppuccin-macchiato.palette",
    "catppuccin-mocha.palette",
    "dracula.palette",
    "gruvbox-dark.palette",
    "gruvbox-light.palette",
    "ink.palette",
    "kiln.palette",
    "sunny.palette",
    "tokyo-night-day.palette",
    "tokyo-night-moon.palette",
    "tokyo-night-storm.palette",
    "tokyo-night.palette",
];

/// The comment that opens the record.
const RECORD_HEADER: &str = "\
# The files the vtium package shipped at the last update of batch.conf.
# vtium activate-shipped adds only files absent from this list, so a file
# root deactivated stays inactive. vtium writes this file. Do not edit it.
"; // not on screen: the comment atop the record of shipped files

/// The files the package ships at `places`: the fonts of
/// [`FRESH_FONTS`], the pointer file, every file in the palette folder
/// and, in a build with filters, every file in the shader folder. These
/// are the list of a fresh install less the console font, which the
/// system's configuration names and the package does not ship.
pub fn shipped(places: &Places) -> Vec<PathBuf> {
    let mut out: Vec<Entry> = FRESH_FONTS
        .iter()
        .map(|f| Entry::Path(places.fonts.join(f)))
        .collect();
    out.push(Entry::Path(places.pointers.clone()));
    folder_files(&places.palettes, &mut out);
    #[cfg(feature = "filters")]
    folder_files(&places.shaders, &mut out);
    out.into_iter().map(|Entry::Path(p)| p).collect()
}

/// What counts as shipped before on a machine with no record: what
/// 0.1.0-alpha.13 shipped at `places`, its fonts, its pointer file and its
/// color schemes.
pub fn known_without_record(places: &Places) -> BTreeSet<PathBuf> {
    let mut out: BTreeSet<PathBuf> = FRESH_FONTS.iter().map(|f| places.fonts.join(f)).collect();
    out.insert(places.pointers.clone());
    out.extend(
        PALETTES_BEFORE_RECORD
            .iter()
            .map(|p| places.palettes.join(p)),
    );
    out
}

/// The text of the record that names `files`.
pub fn record_text(files: &[PathBuf]) -> String {
    let mut out = RECORD_HEADER.to_owned();
    for file in files {
        out.push_str(&file.display().to_string());
        out.push('\n');
    }
    out
}

/// Writes the record of `files` at `record`, making its folder with mode
/// 0755 when it is missing. The record replaces the earlier one in one
/// rename and keeps no backup, since only this command and
/// vtium-config write it.
pub fn write_record(record: &Path, files: &[PathBuf]) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    if let Some(folder) = record.parent().filter(|f| !f.as_os_str().is_empty()) {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o755)
            .create(folder)?;
    }
    crate::write::replace_file(record, record_text(files).as_bytes(), 0o644)
}

/// The record at `record` read under `trust`: the paths it names, or
/// `None` when there is none or vtium cannot use it, as for a batch file
/// someone other than root could have written.
fn read_record(record: &Path, trust: &Trust) -> Option<BTreeSet<PathBuf>> {
    let bytes = crate::file::read_limited(record, trust, BATCH_MAX).ok()??;
    let read = Batch::parse(&bytes, record);
    Some(
        read.batch
            .entries()
            .iter()
            .map(|Entry::Path(p)| p.clone())
            .collect(),
    )
}

/// What [`activate_shipped`] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Upgraded {
    /// No batch file exists, so vtium uses the list of a fresh install,
    /// which holds every file the package ships. Nothing was written.
    NoBatchFile,
    /// vtium does not use the batch file, for the finding's reason, so it
    /// uses the list of a fresh install. Nothing was written.
    Refused(Finding),
    /// The batch file already holds every file the package newly ships,
    /// so it was left as it is. `record` says whether the record was
    /// written, because it was missing or named other files.
    Unchanged { record: bool },
    /// The batch file now lists `added`, and the file it replaced is kept
    /// at `backup`.
    Added {
        added: Vec<PathBuf>,
        backup: PathBuf,
    },
    /// The batch file with the new lines would be `len` bytes, longer than
    /// vtium reads, so nothing was written. `new` lists the files it would
    /// have added.
    TooLong { len: usize, new: Vec<PathBuf> },
}

/// The batch file's text `text` with a line for each of `added` at its
/// end, under a comment that names `version`, the vtium that added them.
pub fn with_added(text: &str, added: &[PathBuf], version: &str) -> String {
    let mut out = text.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&format!(
        "# Added by the upgrade to vtium {version}, which ships these files.\n" // not on screen: a comment in batch.conf
    ));
    for path in added {
        out.push_str(&path.display().to_string());
        out.push('\n');
    }
    out
}

/// Adds to the batch file at `places` each file the package ships now and
/// did not ship before, as the module comment says, reading the batch
/// file, the lists and the record under `trust`. `version` names the vtium
/// that adds them, in the comment above the new lines. The record at
/// `record` then names what the package ships now. Nothing is written
/// when no batch file exists or vtium refuses the one that does, and the
/// batch file is left as it is when nothing is new. `Err` is a write that
/// failed: the batch file is then the old one or the new one, never half
/// of each.
///
/// References:
/// - ADR-1205 D4, "An upgrade activates what the package newly ships": what is new, what is added, the backup and the record.
pub fn activate_shipped(
    places: &Places,
    record: &Path,
    trust: &Trust,
    version: &str,
) -> io::Result<Upgraded> {
    let bytes = match crate::file::read_limited(&places.file, trust, BATCH_MAX) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return Ok(Upgraded::NoBatchFile),
        Err(_) => {
            let read = Batch::read(&places.file, trust, Batch::default());
            let finding = read
                .findings
                .into_iter()
                .next()
                .unwrap_or(Finding::Missing {
                    path: places.file.clone(),
                });
            return Ok(Upgraded::Refused(finding));
        }
    };
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return Ok(Upgraded::Refused(Finding::Line {
            path: places.file.clone(),
            line: 1,
            fault: super::LineFault::NotUtf8,
        }));
    };
    let mut read = Batch::parse(&bytes, &places.file);
    read.add_lists(&places.package_lists(), &places.admin_lists(), trust);
    let now = shipped(places);
    let recorded = read_record(record, trust);
    let known = recorded
        .clone()
        .unwrap_or_else(|| known_without_record(places));
    let new: Vec<PathBuf> = now
        .iter()
        .filter(|p| !known.contains(*p))
        .filter(|p| !read.batch.holds(p) && !read.batch.turns_off(p))
        .cloned()
        .collect();
    let same_record = recorded.is_some_and(|r| r == now.iter().cloned().collect());
    if new.is_empty() {
        if !same_record {
            write_record(record, &now)?;
        }
        return Ok(Upgraded::Unchanged {
            record: !same_record,
        });
    }
    let after = with_added(text, &new, version);
    if after.len() > BATCH_MAX {
        return Ok(Upgraded::TooLong {
            len: after.len(),
            new,
        });
    }
    crate::write::install_file(&places.file, after.as_bytes(), 0o644)?;
    write_record(record, &now)?;
    let mut backup = places.file.clone().into_os_string();
    backup.push(".bak");
    Ok(Upgraded::Added {
        added: new,
        backup: PathBuf::from(backup),
    })
}

/// The program running `activate-shipped` and the files installed by the package.
/// Each program supplies its name for diagnostics and its version for
/// the comment in batch.conf.
pub struct Upgrade<'a> {
    pub program: &'a str,
    pub version: &'a str,
    pub places: &'a Places,
    pub record: &'a Path,
}

impl Upgrade<'_> {
    /// Run the upgrade as root. Any argument is a usage error.
    pub fn command(&self, argument: Option<&str>, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
        let program = self.program;
        if let Some(arg) = argument {
            let _ = writeln!(
                err,
                "{}",
                words::shipped_error(program, &words::shipped_takes_none(arg))
            );
            let _ = writeln!(err, "{}", words::shipped_help(program));
            return 2;
        }
        if !rustix::process::geteuid().is_root() {
            let _ = writeln!(
                err,
                "{}",
                words::shipped_error(program, &words::shipped_as_root(program))
            );
            return 1;
        }
        self.run(&Trust::ROOT, out, err)
    }

    // A refused batch uses the list of a fresh install, which already
    // contains every shipped resource. Only a failed update exits 1.
    fn run(&self, trust: &Trust, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
        let Self {
            program,
            places,
            record,
            ..
        } = *self;
        let file = places.file.display().to_string();
        match activate_shipped(places, record, trust, self.version) {
            Ok(Upgraded::NoBatchFile | Upgraded::Unchanged { .. }) => 0,
            Ok(Upgraded::Refused(finding)) => {
                let _ = writeln!(out, "{}", words::shipped_refused(&finding.to_string()));
                0
            }
            Ok(Upgraded::Added { added, backup }) => {
                let backup = backup.display().to_string();
                let _ = writeln!(
                    out,
                    "{}",
                    words::shipped_added(program, added.len(), &file, &backup)
                );
                for path in &added {
                    let line = words::shipped_line(super::kind(path), &path.display().to_string());
                    let _ = writeln!(out, "{line}");
                }
                0
            }
            Ok(Upgraded::TooLong { len, new }) => {
                let _ = writeln!(
                    err,
                    "{}",
                    words::shipped_error(
                        program,
                        &words::shipped_too_long(program, &file, new.len(), len, BATCH_MAX)
                    )
                );
                1
            }
            Err(e) => {
                let _ = writeln!(
                    err,
                    "{}",
                    words::shipped_error(
                        program,
                        &words::shipped_not_written(&file, &e.to_string())
                    )
                );
                1
            }
        }
    }
}

#[cfg(test)]
#[path = "upgrade_tests.rs"]
mod tests;
