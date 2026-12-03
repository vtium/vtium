//! The font a configuration names, and the frit, built-in font or font
//! file vtium finds for a name, as at the start and at OSC 50.

use std::path::{Path, PathBuf};

use vtium_font::Cell;
use vtium_settings::batch;
use vtium_settings::cullet::{self, Rule};
use vtium_settings::fontpath::{self, path_source};
use vtium_settings::mounts::Mounts;

use crate::config::keys::{FONT_ENGINE, FONT_NAME, FONT_PATHS};
use crate::config::{Config, Origin};
use crate::helper::FritText;

use super::frits::{frit_line, layer_present, with_layers};
use super::{
    Came, Chosen, DEFAULT_SET, DEFAULT_SETS, Sources, Wanted, frit, frit_text, gate, log_layer_note,
};

/// The layer that ends every font set vtium makes on the fly: GNU
/// Unifont, which every build installs as a file and which draws most of
/// Unicode, CJK, Hebrew and emoji among it, in 1 bit.
///
/// References:
/// - ADR-1204 D2: the set's own sources, then Unifont, then the built-in
///   font, then the hollow box.
/// - ADR-1204 D5: the `unifont` layer and its file.
pub const FALLBACK_LAYER: &str = "unifont";

/// The name of the font set vtium makes when no font is named and it can
/// use none of the [`DEFAULT_SETS`]: the [`FALLBACK_LAYER`] alone, so the
/// built-in font draws the text in its own cell, and GNU Unifont each
/// character the built-in font lacks. The name is not the built-in font's,
/// [`super::BUILTIN_NAME`], which names the font compiled into vtium
/// alone.
///
/// References:
/// - ADR-1204 D2, amended 2026-12-02: the set's name, and Unifont before
///   the built-in font where no default set can be used.
pub const BUILTIN_WITH_UNIFONT: &str = "vtium-builtin+unifont";

/// The font the configuration asks for (ADR-1200 D9): `font-name`, set in
/// a file or on the command line; unset, the first default set,
/// [`DEFAULT_SET`], which [`frit_named`] follows with the rest of the
/// [`DEFAULT_SETS`]. vconsole's font is not read here: a kbd font is
/// reached by its name in `font-name`. When `font-engine` names the
/// built-in unifont or the 8x16 font, none, and vtium draws its built-in
/// font.
///
/// References:
/// - ADR-1204 D2, amended 2026-12-02: the default sets come straight
///   after `font-name`, and vconsole's `FONT=` is not in the order.
pub fn wanted(config: &Config) -> Option<Wanted> {
    if matches!(config.text(&FONT_ENGINE), Some("unifont" | "8x16")) {
        return None;
    }
    let named = !matches!(config.origin(&FONT_NAME), None | Some(Origin::Default));
    match config.text(&FONT_NAME) {
        Some(name) if named && !name.is_empty() => Some(Wanted {
            name: name.to_owned(),
            came: match config.text(&FONT_ENGINE) {
                Some("freetype" | "pango") => Came::Family,
                _ => Came::Config,
            },
        }),
        _ => Some(Wanted {
            name: DEFAULT_SET.to_owned(),
            came: Came::Default,
        }),
    }
}

/// The frit `wanted` names (ADR-1200 D9): the frit of that name in the
/// frits' directory, read under the sources' ownership check; else a kbd
/// name, a path or an outline family as a frit made on the fly, named as
/// it was named, which holds that one font and then the
/// [`FALLBACK_LAYER`] where its file is installed. With no font named, it
/// is the first of the [`DEFAULT_SETS`] that vtium can use
/// ([`default_frit`]), where a font file counts as active when it is there
/// and the console's gate holds it. When none can be used, it is the
/// [`FALLBACK_LAYER`] alone, named [`BUILTIN_WITH_UNIFONT`], where the
/// layer's file is installed: the built-in font draws the text, and
/// Unifont each character the built-in font lacks. The error is why the
/// frit of that name cannot be read, or why the last default set cannot be
/// used with no [`FALLBACK_LAYER`] installed: vtium then draws its
/// built-in font.
///
/// References:
/// - ADR-1204 D2: a set vtium makes on the fly, and the fallback when no
///   default set can be used, keep the order of the set's own sources,
///   then Unifont, then the built-in font.
pub fn frit_named(sources: &Sources, wanted: &Wanted) -> Result<FritText, String> {
    if wanted.came == Came::Default {
        let gate = gate();
        let found = default_frit(sources, DEFAULT_SETS, &|path| {
            path.is_file() && gate.holds(path)
        });
        return found.or_else(
            |why| match with_fallback_layer(BUILTIN_WITH_UNIFONT, "", sources) {
                Some(text) => {
                    log::warn!(
                        "{}",
                        crate::words::default_set_fallback_layer(&why, BUILTIN_WITH_UNIFONT)
                    );
                    Ok(FritText {
                        name: BUILTIN_WITH_UNIFONT.to_owned(),
                        text,
                    })
                }
                None => Err(why),
            },
        );
    }
    if let Some(path) = frit(&sources.frits, &wanted.name) {
        return FritText::read(&path, &sources.frits, &sources.trust);
    }
    Ok(wanted.on_the_fly(sources))
}

/// The first of the default sets `sets` that vtium can use when no font is
/// named, read from the frits' directory of `sources`. vtium moves on to
/// the next set, with one journal line that says why, when a set is not
/// installed, when its file cannot be read, or when a font file that the
/// set's own `source=` lines name by its path is not `active`: missing, or
/// not an active font. The fonts of the set's layers do not count, since a
/// set draws without a layer's missing font. The last set is drawn when
/// its file reads, whatever its fonts, and its character cells that no
/// font fills draw in the built-in font. The error is why the last set
/// cannot be read, and vtium then draws its built-in font.
///
/// References:
/// - ADR-1204 D2, amended 2026-12-02: which failures move vtium from
///   `cullet-mono` on to `terminus`.
/// - ADR-1204 D7: a set draws without the fonts it names that are missing.
pub fn default_frit(
    sources: &Sources,
    sets: &[&str],
    active: &dyn Fn(&Path) -> bool,
) -> Result<FritText, String> {
    let mut why = crate::words::default_set_missing(DEFAULT_SET);
    let mut rest = sets.iter().peekable();
    while let Some(set) = rest.next() {
        let next = rest.peek();
        let tried = match frit(&sources.frits, set) {
            None => Err(crate::words::default_set_missing(set)),
            Some(path) => usable(set, &path, sources, next.is_some(), active),
        };
        match (tried, next) {
            (Ok(frit), _) => return Ok(frit),
            (Err(skipped), Some(next)) => {
                log::warn!("{}", crate::words::default_set_next(&skipped, next));
            }
            (Err(last), None) => why = last,
        }
    }
    Err(why)
}

/// The default set `set` at `path`, read under the ownership check of
/// `sources`, when vtium can use it. Where vtium would move on to another
/// set, `checked`, each font file that the set's own `source=` lines name
/// by its path must be `active`.
fn usable(
    set: &str,
    path: &Path,
    sources: &Sources,
    checked: bool,
    active: &dyn Fn(&Path) -> bool,
) -> Result<FritText, String> {
    if checked {
        let text =
            frit_text(path, &sources.trust).map_err(|why| super::refusal(set, path, &why))?;
        if let Some(file) = own_files(&text).find(|file| !active(file)) {
            let shown = file.display().to_string();
            return Err(if file.is_file() {
                crate::words::default_set_file_inactive(set, &shown)
            } else {
                crate::words::default_set_file_missing(set, &shown)
            });
        }
    }
    FritText::read(path, &sources.frits, &sources.trust)
}

/// The font files a frit's `text` names by their paths on its own
/// `source=` lines, such as `outline:/usr/share/vtium/fonts/X.ttf`: a
/// family, a built-in font, a kbd name or vconsole's font names no path,
/// and a layer's sources are in the layer's file.
fn own_files(text: &str) -> impl Iterator<Item = &Path> {
    text.lines().filter_map(|line| {
        let (key, value) = line.split('#').next()?.split_once('=')?;
        let (_, path) = value.trim().split_once(':')?;
        (key.trim() == "source" && path.starts_with('/')).then(|| Path::new(path))
    })
}

impl Wanted {
    /// The source line of the frit vtium makes on the fly for this name
    /// (ADR-1200 D9).
    fn own_line(&self) -> String {
        format!("source={}\n", self.source())
    }

    /// The frit vtium makes on the fly for this name, named as it was
    /// named (ADR-1200 D9): its one source, then the [`FALLBACK_LAYER`]
    /// ([`made_on_the_fly`]).
    fn on_the_fly(&self, sources: &Sources) -> FritText {
        made_on_the_fly(&self.name, &self.own_line(), sources)
    }
}

/// The frit vtium makes on the fly, named `name`, with the lines `own`
/// and then the [`FALLBACK_LAYER`] ([`with_fallback_layer`]); `own` alone
/// where vtium cannot put the layer in place, so the set ends in the
/// built-in font.
///
/// References:
/// - ADR-1204 D2: Unifont comes after the set's own sources and before
///   the built-in font, in a set vtium makes on the fly as in a catalog
///   set.
fn made_on_the_fly(name: &str, own: &str, sources: &Sources) -> FritText {
    FritText {
        name: name.to_owned(),
        text: with_fallback_layer(name, own, sources).unwrap_or_else(|| own.to_owned()),
    }
}

/// The text of the frit `name` made of the lines `own` and then the
/// [`FALLBACK_LAYER`], put in place from the layers' folder of the frits'
/// directory of `sources` under its ownership check; `None` where vtium
/// cannot put it in place. Where that folder holds no file for the layer,
/// vtium logs nothing about it: a set made on the fly names the layer in
/// no file a person can mend. A layer file that is there but that vtium
/// cannot use, or a line of it that vtium ignores, is logged once a boot,
/// as for any frit that names the layer.
///
/// References:
/// - ADR-1204 D5: the layer is put in place as a frit's `layer=` line
///   puts it.
fn with_fallback_layer(name: &str, own: &str, sources: &Sources) -> Option<String> {
    if !layer_present(&sources.frits, FALLBACK_LAYER) {
        return None;
    }
    let line = format!("layer={FALLBACK_LAYER}\n");
    let (text, notes) = with_layers(
        name,
        &sources.frits,
        &format!("{own}{line}"),
        &sources.trust,
    );
    for note in &notes {
        log_layer_note(note);
    }
    // a layer put in place keeps its `layer=` line; one that adds nothing
    // leaves only the empty line that closes a layer
    text.contains(&line).then_some(text)
}

/// The built-in font, where `name` is its name, [`super::BUILTIN_NAME`],
/// in `look`, the cell the head's look states, where it states one
/// (ADR-1403 D5). `unifont` and `unscii-8` name no built-in font: GNU
/// Unifont is an installed font, the `unifont` layer, and Unscii-8 is the
/// source of the built-in font's 8×8 strike.
///
/// References:
/// - ADR-1204 D1, D2: the built-in font is the only font compiled in, and
///   Unifont is a file.
pub fn builtin_named(name: &str, look: Option<Cell>) -> Option<Chosen> {
    (name == super::BUILTIN_NAME).then_some(Chosen::Builtin {
        name: Some(super::BUILTIN_NAME),
        cell: look,
    })
}

/// The font named `name` for OSC 50 (ADR-1200 D5): a built-in; else a
/// frit in the frits' directory; else `made`, the frit vtium made on the
/// fly for the font the configuration gives the head (D9), when `name` is
/// the name it was made under. The order is D9's, so a name means the same
/// font at a switch as at the start: a frit in the directory wins over a
/// frit made on the fly under its name. A name that holds `/` is a font
/// file's path. When the file qualifies, which [`qualifying`] checks with
/// `folders` and `gate`, vtium makes a frit for it on the fly, named by
/// the path, as the start does for a path that `font-name` gives. Each
/// draws in `look`, the cell the head's look states, and a frit with its
/// own cell unless `sized`, as [`Chosen::frit`] has it, so the name OSC
/// 50's query reports for the font a head starts in switches back to that
/// font at the size it had. The font keeps the name as the built-in, the
/// frit's file or the configuration spells it, or the path as the request
/// gave it once it qualifies.
pub fn by_name(
    sources: &Sources,
    name: &str,
    sized: bool,
    look: Option<Cell>,
    made: Option<&FritText>,
    folders: &[PathBuf],
    gate: &cullet::Gate,
) -> Result<Chosen, String> {
    if let Some(builtin) = builtin_named(name, look) {
        return Ok(builtin);
    }
    let frit = match frit(&sources.frits, name) {
        Some(path) => FritText::read(&path, &sources.frits, &sources.trust)?,
        None => match made.filter(|made| made.name == name) {
            Some(made) => made.clone(),
            None if name.contains('/') => {
                qualifying(name, folders, gate)?;
                one_source(name, sources)?
            }
            None => return Err("there is no font set of that name".to_owned()),
        },
    };
    Chosen::frit(frit, sized, look)
}

/// The folders a font that OSC 50 names by its path must sit in, or below.
/// They are the folders of `font-paths`, else the system's font folders,
/// [`fontpath::SYSTEM_FONTS`], then the package's font folder and kbd's
/// console-font folders. Root installs
/// fonts in each of them, and a fresh batch already activates the fonts in
/// the last two. The configuration has already left out each folder of
/// `font-paths` that is not an absolute path. vtium-settings holds the
/// rule, so vtium-config's Fonts tab searches the same folders.
///
/// References:
/// - ADR-1200 D5, "A qualifying font": the second check and its folders.
pub fn font_folders(config: &Config) -> Vec<PathBuf> {
    fontpath::folders(config.text(&FONT_PATHS))
}

/// Checks the folder `dir` under the trust rule `rule`, judging its
/// filesystem by `mounts`, or by the system's mount table when `None`.
/// The folder passes when its owner and every folder above it are trusted
/// by `rule`, neither the group nor other users can write any of them,
/// none of them is a symbolic link, and the filesystem stays mounted.
/// vtium opens each folder on the way, and nothing inside `dir`.
///
/// vtium-settings checks a folder on its own only through the gate of a
/// pointer theme, which the batch must list first. So a gate whose batch
/// lists only this folder judges the folder under the trust rule.
/// `vtium check-config` judges a folder of `font-paths` with this check,
/// as root, and OSC 50 judges the folder of a font it is given by path, so
/// the two never disagree on a folder.
///
/// References:
/// - ADR-1205 D4: the trust rule on a resource and every folder above it.
/// - ADR-1200 D5, "A qualifying font": the fourth check.
pub fn trusted_folder(
    dir: &Path,
    rule: Rule,
    mounts: Option<Mounts>,
) -> Result<(), cullet::Refused> {
    let listed = batch::Batch::new(vec![batch::Entry::Path(dir.to_path_buf())]);
    cullet::Gate::new(rule, mounts, listed).theme(dir)
}

/// The frit vtium makes on the fly for the font file at `path`, named by
/// the path, as the start makes it for a path that `font-name` gives: the
/// file's one source, then the [`FALLBACK_LAYER`] where `sources` holds
/// it. vtium first reads the `source=` line back in the frit's line
/// syntax, as the font helper reads it: the line ends at `#`, and the
/// value loses the spaces at either end. The frit is used only when that
/// value names the same path. [`qualifying`]'s first check already
/// refuses every path the reader would change, so this is a second line
/// of defence. If the two rules ever differ, vtium refuses the font
/// instead of checking one file while the helper reads another.
///
/// References:
/// - ADR-1200 D5: vtium builds a frit with the one source, named by the
///   path, as it does at the start for a path.
pub(super) fn one_source(path: &str, sources: &Sources) -> Result<FritText, String> {
    let wanted = Wanted {
        name: path.to_owned(),
        came: Came::Config,
    };
    let own = wanted.own_line();
    match frit_line(&own, "source") {
        Ok(Some((1, read))) if read == path_source(path) => Ok(wanted.on_the_fly(sources)),
        _ => Err("the font set vtium would make for this path would name another file".to_owned()),
    }
}

/// Whether `path`, the text OSC 50 carries, names a qualifying font: one
/// that root already installed and trusts. vtium makes four checks, in
/// this order, and the error says which one failed:
///
/// 1. The path is plain: it starts with `/`, is in its plain form and has
///    no `..` component. It holds no control character and no `#`, and
///    has no whitespace at either end. A path in another form, such as
///    one with a `/` at its end, names the same file as the batch's line,
///    but the query would report that other spelling. The frit reader
///    ends a line at `#` and trims the spaces around a value, so a path
///    with either would reach the font helper as another file.
/// 2. The file sits in one of `folders` ([`font_folders`]), or in a folder
///    below one. vtium compares whole components, so
///    `/usr/share/fonts-old/x.ttf` is not under `/usr/share/fonts`.
/// 3. The batch that `gate` holds lists the file, so the font is active.
/// 4. The folder that holds the file passes the trust rule of `gate`
///    ([`trusted_folder`]).
///
/// The checks read the path's text, the batch and the folders, and open
/// no font file. The font helper opens the file later through its own
/// gate, which checks the batch and the trust rule again on the file it
/// opened.
///
/// References:
/// - ADR-1200 D5, "A qualifying font": the four checks and their order.
/// - ADR-1205 D4: the trust rule and the batch.
pub fn qualifying(path: &str, folders: &[PathBuf], gate: &cullet::Gate) -> Result<(), String> {
    let file = Path::new(path);
    if !fontpath::plain(path) {
        return Err("a font's path must be absolute and plain: no `.`, `..` or empty component, no `/` at its end, no control character, no `#`, and no space at either end".to_owned());
    }
    if !fontpath::inside(file, folders) {
        return Err(
            "the file is not in a folder that vtium searches for fonts: those of font-paths, the package's font folder and kbd's console-font folders".to_owned(),
        );
    }
    if !gate.holds(file) {
        return Err(format!(
            "the font is not active, because {} does not list it",
            batch::BATCH_FILE
        ));
    }
    let dir = file.parent().unwrap_or(file);
    trusted_folder(dir, gate.rule.clone(), gate.mounts.clone()).map_err(|refused| {
        format!(
            "the folder {} fails the trust rule, because {}",
            dir.display(),
            refused.check
        )
    })
}
