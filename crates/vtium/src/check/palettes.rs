//! The color schemes a draft adds or takes away, which check-config counts
//! in place of the administrator's palette folder's.

use std::path::{Path, PathBuf};

use vtium_settings::palette::{self, Failure, Fault, Reason, Scheme};

#[cfg(doc)]
use super::{WITH_PALETTE, WITHOUT_PALETTE};

/// The color schemes a draft adds, replaces and removes in the
/// administrator's palette folder, as the subcommand's [`WITH_PALETTE`]
/// and [`WITHOUT_PALETTE`] give them. vtium-config keeps a draft's color
/// schemes in a folder beside the draft until the install, and passes them
/// here, so the check judges the draft against the schemes the install
/// leaves. A scheme named here takes the place of the administrator's file
/// of its name, and a removed scheme is looked up in the folders after the
/// administrator's, as the next start looks it up once the file is gone.
///
/// vtium-config activates each scheme it adds in the same change, so the
/// check reads a scheme the draft adds as an active one: the draft's file
/// passes no trust rule and no batch, and the install checks it with the
/// strict reader again before it writes the file as root's.
///
/// References:
/// - ADR-1403 D8, "A draft's font set changes": the options for a draft's color schemes, which copy the font sets' two.
/// - ADR-1205 D10, "Where palette files live": the administrator's folder wins over the package's on a name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DraftPalettes {
    /// Each scheme the draft adds or replaces: its name and its file.
    pub with: Vec<(String, PathBuf)>,
    /// Each scheme of the administrator's that the draft removes, by name.
    pub without: Vec<String>,
}

impl DraftPalettes {
    /// Takes `name`'s file as a scheme the draft adds or replaces, in place
    /// of any earlier option for that name.
    pub fn add(&mut self, name: String, file: PathBuf) {
        self.forget(&name);
        self.with.push((name, file));
    }

    /// Takes `name` as a scheme the draft removes, in place of any earlier
    /// option for that name.
    pub fn remove(&mut self, name: String) {
        self.forget(&name);
        self.without.push(name);
    }

    fn forget(&mut self, name: &str) {
        self.with.retain(|(n, _)| n != name);
        self.without.retain(|n| n != name);
    }

    /// The scheme `name` as the check reads it in `folders`, the
    /// administrator's first, through `gate`, with the draft's changes:
    /// the draft's file for a scheme it adds or replaces, the folders
    /// after the administrator's for one it removes, and otherwise
    /// [`palette::read`]'s lookup.
    pub(super) fn read(
        &self,
        name: &str,
        folders: &[&Path],
        gate: &vtium_settings::cullet::Gate,
    ) -> Result<Option<Scheme>, Failure> {
        if let Some((_, file)) = self.with.iter().find(|(n, _)| n == name) {
            return draft_scheme(name, file).map(Some);
        }
        if self.without.iter().any(|n| n == name) {
            return palette::read(name, folders.get(1..).unwrap_or_default(), gate);
        }
        palette::read(name, folders, gate)
    }
}

/// The scheme `name` read from the draft's file `file` with vtium's strict
/// reader, as the start would read the file once the install writes it.
fn draft_scheme(name: &str, file: &Path) -> Result<Scheme, Failure> {
    use std::io::Read as _;
    let failure = |faults: Vec<Fault>, more: usize| Failure {
        name: name.to_owned(),
        file: file.to_path_buf(),
        faults,
        more,
    };
    let limit = u64::try_from(vtium_settings::PALETTE_FILE_MAX).unwrap_or(u64::MAX);
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .and_then(|f| f.take(limit.saturating_add(1)).read_to_end(&mut bytes))
        .map_err(|e| {
            let reason = Reason::Unreadable(e.kind());
            failure(vec![Fault { line: None, reason }], 0)
        })?;
    match palette::parse(&bytes) {
        Ok((palette, ignored, more_ignored)) => Ok(Scheme {
            name: name.to_owned(),
            file: file.to_path_buf(),
            palette,
            ignored,
            more_ignored,
        }),
        Err((faults, more)) => Err(failure(faults, more)),
    }
}

/// The folders check-config reads color schemes from under `config`, in
/// the order a name is looked up. For `/etc/vtium` they are the
/// administrator's palette folder, then the package's. For any other
/// configuration directory that `--configdir` names, such as a test's, they
/// are the directory's own `palettes` folder, then the package's.
/// vtium-config installs a draft's schemes into that folder and scans it,
/// so the check reads the schemes an earlier install put there.
///
/// References:
/// - ADR-1205 D10, "Where palette files live": the administrator's folder wins over the package's on a name.
/// - ADR-1403 D8, "A draft's font set changes": under `--configdir`, the color schemes found are the installed ones, in the directory's `palettes` folder.
pub(super) fn folders(config: &crate::config::Config) -> Vec<PathBuf> {
    match super::other_configdir(config) {
        Some(dir) => vec![
            dir.join("palettes"),
            PathBuf::from(palette::PACKAGE_PALETTES),
        ],
        None => palette::FOLDERS.map(PathBuf::from).to_vec(),
    }
}

/// The scheme name of the color scheme file `path` that [`WITH_PALETTE`]
/// names: its file name without `.palette`, when that is a name a scheme of
/// one's own can have and `path` is a regular file. A built-in scheme's
/// name never names a file, so it never names a draft's scheme either.
pub fn with_palette_name(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?.strip_suffix(palette::SUFFIX)?;
    (palette::named(name) && !palette::built_in(name) && path.is_file()).then(|| name.to_owned())
}
