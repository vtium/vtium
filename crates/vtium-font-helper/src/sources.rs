//! Finding and reading a frit's sources, as the helper's account, before
//! anything is parsed (ADR-1200 D1, D8, D14): kbd names resolved as
//! `setfont` resolves them, outline families found among the installed
//! fonts, files, vconsole.conf with the kernel's command line over it, the
//! kernel's own font, and the built-in fonts. Each source becomes the
//! bytes the parser is handed, or the glyphs vtium-config reads itself: a
//! built-in font's, and a BDF font's through [`crate::bdf`].
//!
//! The console's font helper draws only from the active fonts ([`Gate`]).
//! A font file counts only while the batch lists it, and vtium opens it
//! through the trust rule: root owns the file and every folder above it,
//! neither its group nor other users can write any of them, none of them
//! is a symbolic link, and the filesystem that holds it stays mounted. A
//! file that fails counts as missing, and its characters draw from the
//! next source. The built-in fonts are always active.
//!
//! References:
//! - ADR-1205 D4: the batch, the trust rule, and a refused file counting
//!   as missing.
//! - ADR-1204 D7: a missing font's characters draw from the next source.

use std::path::{Path, PathBuf};

use vtium_font::{PSF_BYTES_MAX, Sha256, sha256_hex};
use vtium_platform::vt::font::ConsoleFont;
use vtium_settings::cullet::{self, Check};

use crate::child::Request;
use crate::font::Font;
use crate::frit::{Hinting, Origin, Source};
use crate::outline::{OUTLINE_BYTES_MAX, OutlineRequest, family_key as outline_key};

/// The kbd data directories the build names, in the order they are
/// searched: kbd's own, Debian's console-setup and the Red Hat family's.
pub const KBD_DIRS: [&str; 3] = ["/usr/share/kbd", "/usr/share", "/usr/lib/kbd"];

/// The suffixes `setfont` tries after a font's name, in order
/// (`src/libkfont/context.c`).
pub const FONT_SUFFIXES: [&str; 5] = ["", ".psfu", ".psf", ".cp", ".fnt"];
/// The suffixes it tries after a unimap's name.
pub const UNIMAP_SUFFIXES: [&str; 3] = ["", ".uni", ".sfm"];
/// The compressions it tries after each, in order (`kbdfile.c`).
pub const COMPRESSED: [&str; 5] = ["", ".gz", ".bz2", ".xz", ".zst"];

/// The directories installed outline fonts are found in, as fontconfig's
/// default configuration names them for the system. vtium-config's
/// `--font-dir` names other directories in their place
/// (`Host::font_dirs`); no user's own font directory is searched.
pub const FONT_DIRS: [&str; 2] = ["/usr/share/fonts", "/usr/local/share/fonts"];
/// The extensions an outline font file carries, case ignored.
pub const OUTLINE_SUFFIXES: [&str; 4] = ["ttf", "otf", "ttc", "otc"];
/// How deep under a font directory an outline family is looked for.
pub const FONT_DEPTH_MAX: usize = 8;

/// The first two bytes of a gzip member (RFC 1952 2.3.1).
const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

/// The most bytes vconsole.conf or the kernel's command line holds.
pub(crate) const CONFIG_BYTES_MAX: u64 = 64 * 1024;

/// What the host gives a build: where kbd's data is, where vconsole.conf
/// and the kernel's command line are, and the kernel's VT fonts.
pub struct Host<'a> {
    pub kbd_dirs: Vec<PathBuf>,
    /// Where installed outline fonts are found, in order.
    pub font_dirs: Vec<PathBuf>,
    pub vconsole_conf: PathBuf,
    pub kernel_cmdline: PathBuf,
    pub consoles: &'a dyn Consoles,
    /// Which font files the sources may read.
    pub gate: &'a Gate,
}

/// Which font files a frit's sources may read.
#[derive(Clone, Debug)]
pub enum Gate {
    /// Any font file a frit names. vtium-config's own previews read fonts
    /// this way in vtium-config's window, and so do the tests.
    Open,
    /// The active fonts alone, as the console's font helper draws: the
    /// files the batch lists that pass the trust rule, through the gate
    /// every resource passes. Its mount table is `None`, so the helper
    /// reads the system's table at each open, and a filesystem mounted
    /// since counts as it is now.
    Active(Box<cullet::Gate>),
}

/// Why a file the batch does not list is refused, as what follows
/// "because" in [`SourceError::Refused`], and what follows a refused font
/// file's path in that reason.
pub use vtium_settings::batch::{MISSING_BECAUSE, NOT_ACTIVE};

impl Gate {
    /// Whether a search may take `path` as a candidate: any file through
    /// an open gate, and only a file the batch lists through an active
    /// one. A search never opens a file the batch does not list.
    fn lists(&self, path: &Path) -> bool {
        match self {
            Gate::Open => true,
            Gate::Active(active) => active.holds(path),
        }
    }

    /// Whether the gate reads the active fonts alone.
    fn active(&self) -> bool {
        matches!(self, Gate::Active(_))
    }

    /// Opens the font file at `path` for reading. Through an open gate it
    /// opens any regular file. Through an active gate the batch must list
    /// `path`, and the trust rule must pass on the descriptor this returns,
    /// so the file read is the file checked. A file that fails is
    /// [`SourceError::Refused`], which counts as missing.
    ///
    /// References:
    /// - ADR-1205 D4: a font draws only while the batch holds it and the
    ///   file passes the rule, checked on the file opened.
    fn open(&self, path: &Path) -> Result<std::fs::File, SourceError> {
        let Gate::Active(active) = self else {
            return open_regular(path)
                .map_err(|e| SourceError::Failed(format!("{}: {e}", path.display())));
        };
        match active.open(path) {
            Ok(opened) => Ok(opened.file),
            Err(refused) if refused.check == Check::Missing => Err(SourceError::Missing(format!(
                "{} is not on this machine",
                path.display()
            ))),
            Err(refused) if refused.check == Check::Inactive => Err(SourceError::Refused {
                path: refused.path,
                because: NOT_ACTIVE.to_owned(),
            }),
            Err(refused) => Err(SourceError::Refused {
                path: refused.path,
                because: refused.check.to_string(),
            }),
        }
    }

    /// Reads the font file at `path`, at most `limit` bytes, opened by
    /// [`Gate::open`].
    pub(crate) fn read(&self, path: &Path, limit: u64) -> Result<Vec<u8>, SourceError> {
        let file = self.open(path)?;
        read_limited(file, limit)
            .map_err(|e| SourceError::Failed(format!("{}: {e}", path.display())))
    }
}

/// The kernel's VT fonts, as the console hands them to the helper; a test
/// stands in.
pub trait Consoles {
    fn font(&self, vt: u16) -> Result<ConsoleFont, String>;
}

/// A source read: what the parser is to be given, or glyphs already read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// A PSF font, the font of a CPI file `cp-size=` took, or the
    /// kernel's, with the maps it may take.
    Font(Request),
    /// An outline font, its cells and coverage filled in when the cell is
    /// known.
    Outline(OutlineRequest),
    /// A BDF font's bytes, read here and parsed by [`crate::bdf`] when the
    /// frit loads, where the other untrusted fonts are.
    Bdf(Vec<u8>),
    /// A `.hex` font's bytes, uncompressed, read here and parsed by
    /// [`crate::hex`] when the frit loads, as a BDF font's are.
    Hex(Vec<u8>),
    /// A bitmap font's glyphs at its own cell, already read: a built-in
    /// font's.
    Bitmap(Font),
}

/// Opens `path` for reading: once, without blocking on a FIFO and never as
/// a controlling terminal, and refused unless that descriptor is a regular
/// file. The error leaves the path to the caller.
pub fn open_regular(path: &Path) -> Result<std::fs::File, String> {
    use std::os::unix::fs::OpenOptionsExt;
    let flags = rustix::fs::OFlags::NONBLOCK | rustix::fs::OFlags::NOCTTY;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(flags.bits() as i32)
        .open(path)
        .map_err(|e| e.to_string())?;
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Err("not a regular file".to_owned());
    }
    Ok(file)
}

/// Reads `path`, at most `limit` bytes, opened by [`open_regular`]. The
/// error leaves the path to the caller.
pub(crate) fn read_regular(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    read_limited(open_regular(path)?, limit)
}

/// Reads `file` to its end, at most `limit` bytes. The error leaves the
/// path to the caller.
fn read_limited(file: std::fs::File, limit: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err(format!("larger than {limit} bytes"));
    }
    Ok(bytes)
}

/// [`read_regular`], its error naming `path`.
fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    read_regular(path, limit).map_err(|e| format!("{}: {e}", path.display()))
}

fn is_file(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file())
}

/// Finds `name` in `dir` as kbd's `findfile_in_dir` does at depth 0: a name
/// with a `/` looks in the subdirectory its first component names; any
/// other is `name` followed by the first of `suffixes` for which a file
/// exists plain or compressed, plain first.
fn find_in_dir(name: &str, dir: &Path, suffixes: &[&str]) -> Option<PathBuf> {
    if let Some((sub, rest)) = name.split_once('/') {
        let sub = dir.join(sub);
        return if sub.is_dir() {
            find_in_dir(rest, &sub, suffixes)
        } else {
            None
        };
    }
    suffixes.iter().find_map(|suffix| {
        COMPRESSED.iter().find_map(|z| {
            let path = dir.join(format!("{name}{suffix}{z}"));
            is_file(&path).then_some(path)
        })
    })
}

/// Finds a kbd font or unimap as `setfont` finds it (`kbdfile_find`): an
/// absolute path as given, then with each suffix, each plain then
/// compressed; any other name in `<data>/<sub>/` of each data directory in
/// turn. Unlike `setfont`, a relative name is never looked for in the
/// working directory, which an unattended `create` does not choose.
pub fn find(name: &str, data_dirs: &[PathBuf], sub: &str, suffixes: &[&str]) -> Option<PathBuf> {
    if name.starts_with('/') {
        return suffixes.iter().find_map(|suffix| {
            COMPRESSED.iter().find_map(|z| {
                let path = PathBuf::from(format!("{name}{suffix}{z}"));
                is_file(&path).then_some(path)
            })
        });
    }
    data_dirs
        .iter()
        .find_map(|d| find_in_dir(name, &d.join(sub), suffixes))
}

/// A PSF2 font of the kernel's glyphs, with its map as the table (ADR-1200
/// D8): a VT's font is vitrified as a PSF with that map.
pub fn console_psf(font: &ConsoleFont) -> Vec<u8> {
    let row = font.width.div_ceil(8);
    let has_table = !font.unimap.is_empty();
    let mut out = Vec::with_capacity(32usize.saturating_add(font.data.len()));
    for v in [
        0x864a_b572u32,
        0,
        32,
        u32::from(has_table),
        font.charcount,
        row.saturating_mul(font.height),
        font.height,
        font.width,
    ] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&font.data);
    if has_table {
        let mut by_glyph: Vec<Vec<char>> = vec![Vec::new(); font.charcount as usize];
        for pair in &font.unimap {
            if let (Some(glyph), Some(c)) = (
                by_glyph.get_mut(usize::from(pair.fontpos)),
                char::from_u32(u32::from(pair.unicode)),
            ) {
                glyph.push(c);
            }
        }
        for chars in by_glyph {
            let mut buf = [0u8; 4];
            for c in chars {
                out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            }
            out.push(0xff);
        }
    }
    out
}

/// Why a source gave no font.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceError {
    /// The font is not on this machine.
    Missing(String),
    /// The font file is here, and the console's font helper may not draw
    /// from it, so it counts as missing: the batch does not list it, or it
    /// fails the trust rule.
    Refused {
        /// The font file.
        path: PathBuf,
        /// Why, as what follows "because", ending with a period.
        because: String,
    },
    /// The source is there and cannot be read.
    Failed(String),
}

impl std::fmt::Display for SourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SourceError::Missing(why) | SourceError::Failed(why) => f.write_str(why),
            SourceError::Refused { path, because } => {
                write!(f, "{}{MISSING_BECAUSE}{because}", path.display())
            }
        }
    }
}

impl From<String> for SourceError {
    fn from(why: String) -> SourceError {
        SourceError::Failed(why)
    }
}

/// Lowercase with blanks dropped, as fontconfig compares family names.
fn family_key(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// `name` less the compression and then the font suffix kbd tries.
fn font_stem(name: &str) -> &str {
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

/// The most entries a `consolefonts/` directory holds for a family's
/// scan: Arch's kbd ships about 300 fonts.
pub const FAMILY_ENTRIES_MAX: usize = 65536;

/// Finds a font by family (`font:`): a kbd console font whose name is the
/// family as `setfont` would find it, else the first, in each data
/// directory's sorted `consolefonts/` in turn, whose name less its
/// suffixes equals the family with case and blanks ignored, as fontconfig
/// compares families. Outline and BDF families are matched once those
/// formats are read (vtium/vtium#23). A directory past
/// `FAMILY_ENTRIES_MAX` entries fails the search.
pub fn find_family(family: &str, data_dirs: &[PathBuf]) -> Result<Option<PathBuf>, String> {
    find_family_capped(family, data_dirs, FAMILY_ENTRIES_MAX, &Gate::Open)
}

/// [`find_family`], taking only the files `gate` lists.
fn find_family_capped(
    family: &str,
    data_dirs: &[PathBuf],
    cap: usize,
    gate: &Gate,
) -> Result<Option<PathBuf>, String> {
    if let Some(p) =
        find(family, data_dirs, "consolefonts", &FONT_SUFFIXES).filter(|p| gate.lists(p))
    {
        return Ok(Some(p));
    }
    let key = family_key(family);
    for d in data_dirs {
        let dir = d.join("consolefonts");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut names = Vec::new();
        for entry in entries.flatten() {
            if names.len() >= cap {
                return Err(format!("{} has more than {cap} entries", dir.display()));
            }
            names.push(entry.path());
        }
        names.sort();
        let found = names.into_iter().find(|p| {
            is_file(p)
                && gate.lists(p)
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| family_key(font_stem(n)) == key)
        });
        if found.is_some() {
            return Ok(found);
        }
    }
    Ok(None)
}

/// The most outline font files one `font:` search opens to read their
/// family (ADR-1500 D8); a search that would open more fails.
pub const FAMILY_FILES_MAX: usize = 4096;

/// Finds an outline font by family (`font:`) under `dirs`: a TrueType or
/// OpenType file or collection with a face of that family, as its name
/// table stores it, typographic or legacy, compared with case, blanks, `-`
/// and `_` ignored (ADR-1500 D8). Reading a name table costs a file open,
/// so the search takes two passes. It first takes the files whose name,
/// less its extension, is the family, or the family and `Regular`, the
/// plain name first, then in the order the directories are given and by
/// path, and returns the first whose name table confirms the family. Only
/// when none does, it opens every other file in that same order and
/// returns the first with a Regular face of the family, one whose
/// subfamily is `Regular`, else the first with any face of it. A face is
/// of the family by [`crate::names::matches`], the predicate the
/// rasteriser's choice of a face uses too. A search that would open more
/// than [`FAMILY_FILES_MAX`] files fails, even when it has found a face of
/// the family in another style, and its message names that file. A directory past `FAMILY_ENTRIES_MAX`
/// entries fails the search; directories deeper than `FONT_DEPTH_MAX` and
/// links to directories are not entered. A file is opened only if, its
/// links resolved, it stays under `dirs`.
///
/// This search reads every file under `dirs`, through no gate, as the
/// tests ask. The helper's sources search through their gate.
#[cfg(any(test, feature = "test-hooks"))]
pub fn find_outline_family(family: &str, dirs: &[PathBuf]) -> Result<Option<PathBuf>, String> {
    find_outline_family_capped(family, dirs, FAMILY_FILES_MAX, &Gate::Open, &mut None)
}

/// The family search, as `find_outline_family` describes it, among the
/// files `gate` lists, opening at most `cap` files. A file the gate does
/// not list is never opened, and counts toward no bound. Through an
/// active gate, each candidate is opened through the gate, with no link
/// followed, and its faces are read from the file the gate checked. A
/// candidate the gate refuses is skipped, so it cannot hide a later one
/// that passes. The first refusal of a file named for the family goes into
/// `refused` for the message. A refusal of a file the search opens to read
/// its families says nothing of the family, so the search drops it.
fn find_outline_family_capped(
    family: &str,
    dirs: &[PathBuf],
    cap: usize,
    gate: &Gate,
    refused: &mut Option<SourceError>,
) -> Result<Option<PathBuf>, String> {
    let key = outline_key(family);
    let regular = format!("{key}regular");
    let files = outline_files(dirs, gate)?;
    let over = |first: Option<&PathBuf>| match first {
        None => format!(
            "no font of family {family} among the first {cap} outline font files, \
             the most one search opens"
        ),
        Some(path) => format!(
            "no Regular face of family {family} among the first {cap} outline font files, \
             the most one search opens; {} holds a face of it in another style",
            path.display()
        ),
    };
    let roots: Vec<PathBuf> = dirs
        .iter()
        .filter_map(|d| std::fs::canonicalize(d).ok())
        .collect();
    let mut opened = 0usize;
    // what the search learns of the candidate `path`: its faces, with the
    // path the search returns for it, or why it is skipped. A refusal is
    // kept, to report when no file matches, only where `named` holds: the
    // file's name names the family. A refusal of any other file comes
    // before its faces are read, so it says nothing of the family.
    let mut look = |path: &PathBuf, named: bool| -> Look {
        let real = if gate.active() {
            path.clone()
        } else {
            let Some(real) = std::fs::canonicalize(path)
                .ok()
                .filter(|real| roots.iter().any(|r| real.starts_with(r)))
            else {
                return Look::Outside;
            };
            real
        };
        if opened >= cap {
            return Look::Over;
        }
        opened += 1;
        let file = if gate.active() {
            match gate.open(path) {
                Ok(file) => Some(file),
                Err(e) => {
                    if named {
                        refused.get_or_insert(e);
                    }
                    return Look::Refused;
                }
            }
        } else {
            open_regular(&real).ok()
        };
        let faces = file
            .and_then(|f| crate::names::faces(&f).ok())
            .unwrap_or_default();
        Look::Faces(real, faces)
    };
    // whether a face is of the family, and whether one such is Regular
    let declares = |faces: &[crate::names::Face]| {
        faces
            .iter()
            .filter(|f| crate::names::matches(f, family))
            .map(|f| f.regular)
            .max()
    };
    // first pass: the files named for the family
    let mut named: Vec<(u8, usize, &PathBuf)> = files
        .iter()
        .filter_map(|(order, path)| {
            let stem = outline_key(path.file_stem()?.to_str()?);
            let rank = if stem == key {
                0
            } else if stem == regular {
                1
            } else {
                return None;
            };
            Some((rank, *order, path))
        })
        .collect();
    named.sort();
    for (_, _, path) in &named {
        match look(path, true) {
            Look::Faces(found, faces) if declares(&faces).is_some() => return Ok(Some(found)),
            Look::Faces(..) | Look::Refused => {}
            Look::Over => return Err(over(None)),
            Look::Outside => {
                return Err(format!(
                    "{} is a link that leads out of the font directories",
                    path.display()
                ));
            }
        }
    }
    // second pass: every other file, by the family its name table stores
    let mut first = None;
    for (_, path) in &files {
        if named.iter().any(|(_, _, p)| p == &path) {
            continue;
        }
        match look(path, false) {
            Look::Faces(found, faces) => match declares(&faces) {
                Some(true) => return Ok(Some(found)),
                Some(false) if first.is_none() => first = Some(found),
                _ => {}
            },
            Look::Over => return Err(over(first.as_ref())),
            Look::Outside | Look::Refused => {}
        }
    }
    Ok(first)
}

/// What an outline family search learns of one candidate file.
enum Look {
    /// Its faces, and the path the search returns for it: through an
    /// active gate the path the batch lists, else the file with its links
    /// resolved.
    Faces(PathBuf, Vec<crate::names::Face>),
    /// The active gate refused it.
    Refused,
    /// Its links lead out of the font folders.
    Outside,
    /// The search has opened as many files as it may.
    Over,
}

/// The font file a `font:` source of `family` draws from among the
/// outline fonts under `dirs`, and the other files that hold the family
/// in the same style, so the name could as well have meant one of them.
/// The file vtium draws from is the one [`find_outline_family`]'s search
/// takes through `gate`, so it is the file the source loads. When that
/// file holds a Regular face of the family, the others are the files
/// that hold a Regular face of it too. When it holds none, the others
/// are every file with a face of the family, since no file holds a
/// Regular one and the search took the first. A file that holds the
/// family only in another style, such as Bold beside the Regular file,
/// is none of the others. The others come in the search's order: the
/// order of `dirs`, then by path. `None` when no file holds the family,
/// when no other file does, or when the search fails.
///
/// The scan opens every outline file under `dirs` that `gate` lists, at
/// most [`FAMILY_FILES_MAX`] of them, to read its families, so only a
/// sources query asks for it, and never a start.
///
/// References:
/// - ADR-1500 D8: how a `font:` source finds its file among the installed
///   outline fonts.
pub fn shared_family(
    family: &str,
    dirs: &[PathBuf],
    gate: &Gate,
) -> Option<(PathBuf, Vec<PathBuf>)> {
    let took = find_outline_family_capped(family, dirs, FAMILY_FILES_MAX, gate, &mut None)
        .ok()
        .flatten()?;
    let roots: Vec<PathBuf> = dirs
        .iter()
        .filter_map(|d| std::fs::canonicalize(d).ok())
        .collect();
    // each file with a face of the family, as the search names it, and
    // whether one such face is Regular
    let mut holding = Vec::new();
    for (_, path) in outline_files(dirs, gate)
        .ok()?
        .iter()
        .take(FAMILY_FILES_MAX)
    {
        let (named, file) = if gate.active() {
            (path.clone(), gate.open(path).ok())
        } else {
            let Some(real) = std::fs::canonicalize(path)
                .ok()
                .filter(|real| roots.iter().any(|r| real.starts_with(r)))
            else {
                continue;
            };
            let file = open_regular(&real).ok();
            (real, file)
        };
        let faces = file
            .and_then(|f| crate::names::faces(&f).ok())
            .unwrap_or_default();
        let regular = faces
            .iter()
            .filter(|f| crate::names::matches(f, family))
            .map(|f| f.regular)
            .max();
        if let Some(regular) = regular
            && !holding.iter().any(|(p, _)| *p == named)
        {
            holding.push((named, regular));
        }
    }
    let took_regular = holding.iter().find(|(p, _)| *p == took)?.1;
    let others: Vec<PathBuf> = holding
        .into_iter()
        .filter(|(p, regular)| *p != took && (*regular || !took_regular))
        .map(|(p, _)| p)
        .collect();
    (!others.is_empty()).then_some((took, others))
}

/// The outline font file under `dirs` whose file name, less its extension,
/// is `family`, or `family` and `Regular`, with case, blanks, `-` and `_`
/// ignored: the first, as the family search's first pass orders them. Only the names in the folders are read, and no file is opened.
fn outline_named(family: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    let key = outline_key(family);
    let regular = format!("{key}regular");
    let files = outline_files(dirs, &Gate::Open).ok()?;
    let mut named: Vec<(u8, usize, PathBuf)> = files
        .into_iter()
        .filter_map(|(order, path)| {
            let stem = outline_key(path.file_stem()?.to_str()?);
            let rank = if stem == key {
                0
            } else if stem == regular {
                1
            } else {
                return None;
            };
            Some((rank, order, path))
        })
        .collect();
    named.sort();
    named.into_iter().next().map(|(_, _, path)| path)
}

/// The family of an installed outline font under `dirs` that covers the
/// most of `letters`, which the font set leaves to the squeeze (ADR-1401
/// D7): a face's first family name that prints as itself (`printable`),
/// among its Regular faces first; a face with no such name is left out. A face
/// covers a letter its character map gives a glyph for. The search opens
/// at most [`FAMILY_FILES_MAX`] files, in the order the directories are
/// given and by path, as the family search does, and a file holds at most
/// [`OUTLINE_BYTES_MAX`] bytes; files past either bound are left out.
/// `None` when no face covers any of `letters`. It reads only the files
/// `gate` lets the sources read, so the family it names is one a
/// `source=font:` line can draw.
pub fn font_covering_in(letters: &[char], dirs: &[PathBuf], gate: &Gate) -> Option<String> {
    if letters.is_empty() {
        return None;
    }
    let files = outline_files(dirs, gate).ok()?;
    let mut best: Option<(usize, bool, String)> = None;
    for (_, path) in files.iter().take(FAMILY_FILES_MAX) {
        let Ok(data) = gate.read(path, OUTLINE_BYTES_MAX) else {
            continue;
        };
        let Ok(faces) = crate::names::faces(data.as_slice()) else {
            continue;
        };
        let Ok(fonts) = crate::names::swash_fonts(&data) else {
            continue;
        };
        for face in faces {
            let Some(font) = fonts.get(face.index as usize) else {
                continue;
            };
            // The font file is user-writable, so its family name can hold
            // ESC, a newline or a bidirectional override. Such a name would
            // print control sequences into check-config's output and break
            // the source= line that the note suggests, so the search skips
            // the name.
            let Some(family) = face.families.iter().find(|f| printable(f)) else {
                continue;
            };
            let map = font.charmap();
            let covered = letters.iter().filter(|&&c| map.map(c) != 0).count();
            let better = best
                .as_ref()
                .is_none_or(|(n, regular, _)| (covered, face.regular) > (*n, *regular));
            if covered > 0 && better {
                best = Some((covered, face.regular, family.clone()));
            }
        }
    }
    best.map(|(_, _, family)| family)
}

/// Whether a family name prints as itself on a terminal and in a
/// `source=font:` line: not empty, and with no control character (Unicode's
/// Cc), and no character that turns text around or hides (the bidirectional
/// overrides, isolates and marks, zero-width characters and the byte order
/// mark).
fn printable(name: &str) -> bool {
    let hidden = |c: char| {
        matches!(
            c,
            '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'
        )
    };
    !name.trim().is_empty() && !name.chars().any(|c| c.is_control() || hidden(c))
}

/// Every TrueType or OpenType file or collection under `dirs` that `gate`
/// lists, with the place of its directory in `dirs`, in that order and
/// then by path.
fn outline_files(dirs: &[PathBuf], gate: &Gate) -> Result<Vec<(usize, PathBuf)>, String> {
    let mut files = Vec::new();
    for (order, root) in dirs.iter().enumerate() {
        let mut pending = vec![(root.clone(), 0usize)];
        while let Some((dir, depth)) = pending.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for (n, entry) in entries.flatten().enumerate() {
                if n >= FAMILY_ENTRIES_MAX {
                    return Err(format!(
                        "{} has more than {FAMILY_ENTRIES_MAX} entries",
                        dir.display()
                    ));
                }
                let path = entry.path();
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if kind.is_dir() {
                    if depth < FONT_DEPTH_MAX {
                        pending.push((path, depth.saturating_add(1)));
                    }
                    continue;
                }
                let outline = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|ext| {
                        OUTLINE_SUFFIXES.iter().any(|s| s.eq_ignore_ascii_case(ext))
                    });
                if outline && gate.lists(&path) && is_file(&path) {
                    files.push((order, path));
                }
            }
        }
    }
    files.sort();
    Ok(files)
}

/// `path`, found by name under `<data>/<sub>/`, resolved through its links
/// and refused unless it stays under that directory of one of
/// `data_dirs`, so a link out of kbd's directories reads nothing.
fn contained(path: &Path, data_dirs: &[PathBuf], sub: &str) -> Result<PathBuf, String> {
    let real = std::fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let inside = data_dirs
        .iter()
        .any(|d| std::fs::canonicalize(d.join(sub)).is_ok_and(|root| real.starts_with(root)));
    if inside {
        Ok(real)
    } else {
        Err(format!(
            "{} is a link that leads out of the kbd data directories",
            path.display()
        ))
    }
}

/// Why a `font:` source found no font of `family`, whose kbd console fonts
/// were looked for in `kbd`. Through an active gate the search took the
/// active fonts alone, so vtium looks again in the same folders for a font
/// file named for the family, by its file name alone, as a kbd console font
/// is found. A file found that
/// way is refused as not active, and the refusal names it, so the person
/// learns which file to activate. That second look opens no file: a font
/// the batch does not list is never parsed, so a file anyone could have
/// written never reaches the parser, even in the helper's sandbox.
///
/// References:
/// - ADR-1205 D4: a font the batch does not hold counts as missing, and
///   vtium names the file and the check it failed.
fn family_missing(family: &str, host: &Host<'_>, kbd: &str) -> SourceError {
    if host.gate.active() {
        let inactive = find_family(family, &host.kbd_dirs)
            .ok()
            .flatten()
            .or_else(|| outline_named(family, &host.font_dirs));
        if let Some(path) = inactive {
            return SourceError::Refused {
                path,
                because: NOT_ACTIVE.to_owned(),
            };
        }
    }
    let fonts: Vec<String> = host
        .font_dirs
        .iter()
        .map(|d| d.display().to_string())
        .collect();
    SourceError::Missing(format!(
        "no font of family {family}: no kbd console font of that name in {kbd}, \
         and no outline font of that family in {}",
        fonts.join(", ")
    ))
}

/// Reads `source` for the parser.
pub fn resolve(source: &Source, host: &Host<'_>) -> Result<Input, SourceError> {
    read_source(source, host, false).map(|(input, _)| input)
}

/// [`resolve`], with the SHA-256 of the file that `source` names when its
/// `sha256=` line asks for one, as lowercase hexadecimal digits. The hash
/// is of the bytes this read takes from the file, as the file is stored,
/// so the font that is parsed is the font that is checked, and the file
/// is read once. `None` when the source asks for no hash, or names no
/// file of its own: a `font:`, `kbd:` or `vconsole` source, a console's
/// font, or a built-in font.
///
/// References:
/// - ADR-1204 D7: `sha256=` is the hash of the file a source names by its
///   path.
pub fn resolve_hashed(
    source: &Source,
    host: &Host<'_>,
) -> Result<(Input, Option<String>), SourceError> {
    read_source(source, host, source.needs.sha256.is_some())
}

/// [`resolve`], which also hashes the file a path source names when
/// `hash` is true.
fn read_source(
    source: &Source,
    host: &Host<'_>,
    hash: bool,
) -> Result<(Input, Option<String>), SourceError> {
    let limit = u64::from(PSF_BYTES_MAX);
    let digest = |bytes: &[u8]| hash.then(|| sha256_hex(&Sha256::digest(bytes)));
    let dirs = || {
        host.kbd_dirs
            .iter()
            .map(|d| d.join("consolefonts").display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    // a name found in kbd's directories is read only from inside them
    let inside = |name: &str, path: PathBuf, sub: &str| {
        if name.starts_with('/') {
            Ok(path)
        } else {
            contained(&path, &host.kbd_dirs, sub)
        }
    };
    let gate = host.gate;
    // a kbd font is found as setfont finds it; an active gate then opens
    // the file found, never the file a link there leads to, and refuses a
    // link
    let find_font = |name: &str| -> Result<PathBuf, SourceError> {
        let path = find(name, &host.kbd_dirs, "consolefonts", &FONT_SUFFIXES)
            .ok_or_else(|| SourceError::Missing(format!("no kbd font {name} in {}", dirs())))?;
        if gate.active() {
            return Ok(path);
        }
        Ok(inside(name, path, "consolefonts")?)
    };
    let read_unimap = |name: &str| -> Result<Vec<u8>, String> {
        let path = find(name, &host.kbd_dirs, "unimaps", &UNIMAP_SUFFIXES)
            .ok_or_else(|| format!("no kbd unimap {name}"))?;
        read_bounded(&inside(name, path, "unimaps")?, limit)
    };
    let def_uni = || {
        find("def.uni", &host.kbd_dirs, "unimaps", &UNIMAP_SUFFIXES)
            .map(|p| read_bounded(&contained(&p, &host.kbd_dirs, "unimaps")?, limit))
            .transpose()
    };
    let not_here =
        |path: &Path| SourceError::Missing(format!("{} is not on this machine", path.display()));
    // the hash of a file: source's file, before cp-size= takes one height
    // out of it
    let mut found = None;
    let (font, unimap_name) = match &source.origin {
        Origin::Builtin(name) => return Ok((Input::Bitmap(Font::from_builtin(name)?), None)),
        Origin::Bdf(path) if !path.exists() => return Err(not_here(path)),
        Origin::Bdf(path) => {
            let bytes = gate.read(path, limit)?;
            let found = digest(&bytes);
            return Ok((Input::Bdf(bytes), found));
        }
        Origin::Hex(path) if !path.exists() => return Err(not_here(path)),
        Origin::Hex(path) => {
            let bytes = gate.read(path, limit)?;
            // a .hex font is read as it is installed, uncompressed
            if bytes.starts_with(&GZIP_MAGIC) {
                return Err(SourceError::Failed(format!(
                    "{} is gzipped. vtium reads a .hex font uncompressed, so decompress the file with gunzip and name the file that gives.",
                    path.display()
                )));
            }
            let found = digest(&bytes);
            return Ok((Input::Hex(bytes), found));
        }
        Origin::Kbd(name) => (gate.read(&find_font(name)?, limit)?, source.unimap.clone()),
        Origin::Font(family) => {
            match find_family_capped(family, &host.kbd_dirs, FAMILY_ENTRIES_MAX, gate)? {
                Some(path) => {
                    let path = if gate.active() {
                        path
                    } else {
                        contained(&path, &host.kbd_dirs, "consolefonts")?
                    };
                    (gate.read(&path, limit)?, source.unimap.clone())
                }
                None => {
                    let mut refused = None;
                    let found = find_outline_family_capped(
                        family,
                        &host.font_dirs,
                        FAMILY_FILES_MAX,
                        gate,
                        &mut refused,
                    )?;
                    let Some(path) = found else {
                        return Err(
                            refused.unwrap_or_else(|| family_missing(family, host, &dirs()))
                        );
                    };
                    if source.cp_size.is_some() {
                        return Err(SourceError::Failed(format!(
                            "cp-size= is for a CPI font, and {} is an outline font",
                            path.display()
                        )));
                    }
                    return Ok((outline(gate.read(&path, OUTLINE_BYTES_MAX)?, family), None));
                }
            }
        }
        Origin::Outline(path) if !path.exists() => return Err(not_here(path)),
        Origin::Outline(path) => {
            let bytes = gate.read(path, OUTLINE_BYTES_MAX)?;
            let found = digest(&bytes);
            return Ok((outline(bytes, ""), found));
        }
        Origin::File(path) if !path.exists() => return Err(not_here(path)),
        Origin::File(path) => {
            let bytes = gate.read(path, limit)?;
            found = digest(&bytes);
            (bytes, source.unimap.clone())
        }
        Origin::Vconsole => {
            let conf = match read_bounded(&host.vconsole_conf, CONFIG_BYTES_MAX) {
                Ok(b) => String::from_utf8_lossy(&b).into_owned(),
                Err(_) if !host.vconsole_conf.exists() => String::new(),
                Err(e) => return Err(e.into()),
            };
            let cmdline = read_bounded(&host.kernel_cmdline, CONFIG_BYTES_MAX)
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            let named = vtium_settings::batch::vconsole(&conf, &cmdline);
            let font = named.font.ok_or_else(|| {
                format!(
                    "{} names no FONT= and the kernel command line no vconsole.font=, \
                     so the console keeps the kernel's font: use console:VT",
                    host.vconsole_conf.display()
                )
            })?;
            (
                gate.read(&find_font(&font)?, limit)?,
                source.unimap.clone().or(named.unimap),
            )
        }
        Origin::Console(vt) => (console_psf(&host.consoles.font(*vt)?), None),
    };
    let font = match source.cp_size {
        Some(height) => crate::decode::cpi(&font, height)?,
        None => font,
    };
    let unimap = unimap_name.as_deref().map(read_unimap).transpose()?;
    let def_uni = if unimap.is_none() { def_uni()? } else { None };
    Ok((
        Input::Font(Request {
            font,
            unimap,
            def_uni,
        }),
        found,
    ))
}

/// A smaller size of a source's font as [`smaller`] reads it: the line and
/// the spelling of the `script-source=` that names it, `None` for a CPI
/// source's other height, and the font read for the parser.
pub type Smaller = (Option<(usize, String)>, Result<Input, SourceError>);

/// The smaller sizes of `source`'s font that its superscript and
/// subscript glyphs may come from (ADR-1202 D3, D12), read for the parser,
/// each with the spelling and the line its messages name, in the order
/// the engine names them: a CPI source's other heights, each read as
/// `cp-size=` reads one, then each font `script-source=` names, which
/// takes the source's `unimap=` (the parser keeps the font's own Unicode
/// table where it has one). A CPI height the file does not hold is left
/// out. A `script-source=` font comes with its line and its spelling, and
/// a CPI height with none. Each entry's error says why its font cannot be
/// read.
pub fn smaller(source: &Source, host: &Host<'_>) -> Vec<Smaller> {
    let mut out = Vec::new();
    if let Some(own) = source.cp_size {
        for height in crate::frit::CP_SIZES.into_iter().filter(|&h| h != own) {
            let other = Source {
                cp_size: Some(height),
                script_sources: Vec::new(),
                strikes: Vec::new(),
                ..source.clone()
            };
            if let Ok(input) = resolve(&other, host) {
                out.push((None, Ok(input)));
            }
        }
    }
    for named in &source.script_sources {
        let small = Source {
            spelling: named.spelling.clone(),
            origin: named.origin.clone(),
            unimap: source.unimap.clone(),
            cover: Vec::new(),
            cp_size: None,
            script_sources: Vec::new(),
            strikes: Vec::new(),
            style: source.style,
            fits: Vec::new(),
            layer: source.layer.clone(),
            line: named.line,
            needs: crate::frit::Needs::default(),
        };
        out.push((
            Some((named.line, named.spelling.clone())),
            resolve(&small, host),
        ));
    }
    out
}

/// An outline font's bytes as the parser's input: the family the parser
/// is to find in it, the cells and coverage filled in once the cell is
/// known.
fn outline(font: Vec<u8>, family: &str) -> Input {
    Input::Outline(OutlineRequest {
        cluster_width: Default::default(),
        font: font.into(),
        family: family.to_owned(),
        cells: Vec::new(),
        cover: Vec::new(),
        clusters: Vec::new(),
        baselines: Vec::new(),
        sizes: Vec::new(),
        reaches: Vec::new(),
        hinting: Hinting::default(),
        synth: vtium_font::Style::default(),
        script: vtium_font::Script::Baseline,
        fit: false,
        double_width: false,
    })
}

#[cfg(test)]
#[expect(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]
mod tests;
