//! The chain of text fonts a head draws: the fonts of its look in order,
//! each with the cell it needs, its `min-cell`, the built-in font last.
//!
//! A head draws the first font of its chain whose files are there and
//! whose cell on the head meets its `min-cell`. vtium builds the chain
//! when it chooses the head's font, and leaves out each font whose files
//! are missing there, with one log line for each. It judges `min-cell`
//! when it lays the head out (`App::chain_font`), since only then is the
//! cell known: at the start, at each change of the head's size, on a
//! display that joins, and when the font helper reports an outline font's
//! cell.
//!
//! The built-in looks are compiled into vtium-settings
//! ([`vtium_settings::looks`]), so they read no font set or layer file.
//! Each font they name sits in the package's font folder,
//! [`package_fonts`].
//!
//! References:
//! - ADR-1204 D16: the built-in looks, their chains and layers, which look
//!   a head draws, the protected names, and where a font a person chose
//!   falls.
//! - ADR-1304 D7: `min-cell`, when vtium judges it, and the log line for
//!   each miss.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use vtium_font::Cell;
use vtium_font::set::layer;
use vtium_settings::batch::PACKAGE_FONTS;
use vtium_settings::looks::{self, BuiltinLook, MinCell, TextFont};

use crate::helper::FritText;

use super::{Came, Chosen, Sources, Wanted, builtin_named, frit_named, with_layers};

/// The look a head draws, as its chain needs it.
///
/// References:
/// - ADR-1204 D16: which look a head draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drawing {
    /// A built-in look, adjusted by the section of its name where there is
    /// one.
    Builtin(BuiltinLook),
    /// A look a person wrote, by its name.
    Written(String),
}

impl Default for Drawing {
    /// The look a head draws that names none: `default`.
    fn default() -> Drawing {
        Drawing::Builtin(BuiltinLook::Default)
    }
}

impl Drawing {
    /// The look vtium.conf gives a head, as [`vtium_settings::Config::drawn`]
    /// resolves it.
    pub fn of(drawn: vtium_settings::Drawn<'_>) -> Drawing {
        match drawn {
            vtium_settings::Drawn::Builtin { look, .. } => Drawing::Builtin(look),
            vtium_settings::Drawn::Written(look) => Drawing::Written(look.name.clone()),
        }
    }

    /// The look's name, as the log names it.
    pub fn name(&self) -> &str {
        match self {
            Drawing::Builtin(look) => look.name(),
            Drawing::Written(name) => name,
        }
    }

    /// Whether the top level's `font-name` sets the look's font where the
    /// look's own section sets none: `default` and a look a person wrote
    /// name no font of their own, while `vt-console` and `builtin` name
    /// theirs, which win over the top level.
    pub fn takes_top_level(&self) -> bool {
        !matches!(
            self,
            Drawing::Builtin(BuiltinLook::VtConsole | BuiltinLook::Builtin)
        )
    }

    /// The built-in look whose chain draws where no font is chosen: the
    /// look itself, or `default` for a look a person wrote.
    fn own(&self) -> BuiltinLook {
        match self {
            Drawing::Builtin(look) => *look,
            Drawing::Written(_) => BuiltinLook::Default,
        }
    }

    /// Whether the look draws `default`'s own chain where no font is
    /// chosen, which the small-display rule replaces with the built-in
    /// font.
    pub fn draws_default(&self) -> bool {
        self.own() == BuiltinLook::Default
    }
}

/// The font of one link of a chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkFont {
    /// The built-in font alone, `named` where `font-name` named it.
    Builtin { named: bool },
    /// A frit. vtium made it, where `made` holds, so OSC 50 switches back
    /// to it by the name its query reports, from the head's copy.
    Frit { frit: FritText, made: bool },
}

/// One font of a head's chain, and the cell it needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The font's name in the log.
    pub name: String,
    pub font: LinkFont,
    pub min_cell: MinCell,
}

/// A head's chain: the fonts whose files are there, in order, the built-in
/// font last, and what vtium found when it judged their cells.
#[derive(Clone, Debug)]
pub struct Chain {
    /// The look's name in the log.
    pub look: String,
    pub links: Vec<Link>,
    /// Whether a link's cell met its `min-cell`, by the link and the height
    /// judged at, so that a head laid out again asks no font helper for a
    /// cell vtium already judged.
    judged: BTreeMap<(usize, u32), bool>,
}

impl PartialEq for Chain {
    /// The same look and the same links, whatever vtium judged.
    fn eq(&self, other: &Chain) -> bool {
        self.look == other.look && self.links == other.links
    }
}

impl Chain {
    /// The font of link `at` as a head draws it, sized as `sized` and `look`
    /// say ([`Chosen::frit`]). `None` past the chain's end or for a frit
    /// whose text vtium cannot read, which the chain left out already.
    pub fn chosen(&self, at: usize, sized: bool, look: Option<Cell>) -> Option<Chosen> {
        match &self.links.get(at)?.font {
            LinkFont::Builtin { named: true } => builtin_named(super::BUILTIN_NAME, look),
            LinkFont::Builtin { named: false } => Some(Chosen::builtins(look)),
            LinkFont::Frit { frit, .. } => Chosen::frit(frit.clone(), sized, look).ok(),
        }
    }

    /// The frit of link `at` that OSC 50 switches back to by name, where
    /// vtium made it.
    pub fn made(&self, at: usize) -> Option<FritText> {
        match &self.links.get(at)?.font {
            LinkFont::Frit { frit, made: true } => Some(frit.clone()),
            _ => None,
        }
    }

    /// The link whose font `chosen` is, where it is one of the chain's.
    pub fn link_of(&self, chosen: &Chosen) -> Option<usize> {
        self.links
            .iter()
            .position(|link| match (&link.font, chosen) {
                (LinkFont::Builtin { named }, Chosen::Builtin { name, .. }) => {
                    *named == name.is_some()
                }
                (LinkFont::Frit { frit, .. }, Chosen::Frit { frit: drawn, .. }) => {
                    // a frit made under a name that is no frit's goes to the
                    // helper as `generated`, so its shown name counts
                    let name = chosen.name(0, "");
                    (frit.name == name || frit.name == drawn.name) && frit.text == drawn.text
                }
                _ => false,
            })
    }

    /// What vtium found when it judged link `at`'s cell at `height`.
    pub fn judged(&self, at: usize, height: u32) -> Option<bool> {
        self.judged.get(&(at, height)).copied()
    }

    /// Keeps what vtium found when it judged link `at`'s cell at `height`.
    pub fn judge(&mut self, at: usize, height: u32, met: bool) {
        self.judged.insert((at, height), met);
    }

    /// A change to the available fonts can change the cell without
    /// changing any of the names or sizes in the chain.
    pub(crate) fn forget_cells(&mut self) {
        self.judged.clear();
    }

    /// The chain's fonts with what vtium judged of `kept`'s, where the two
    /// are the same chain.
    pub fn keeping(self, kept: Option<Chain>) -> Chain {
        match kept {
            Some(kept) if kept == self => kept,
            _ => self,
        }
    }
}

/// The folder the built-in looks' font files sit in: the package's font
/// folder, [`PACKAGE_FONTS`]. A test build names a folder that does not
/// exist unless the test puts one in place with `put_package_fonts`, so
/// a test draws the same on every machine, whatever the machine has
/// installed.
pub fn package_fonts() -> PathBuf {
    PACKAGE_AT
        .with_borrow(Clone::clone)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_PACKAGE))
}

#[cfg(not(any(test, feature = "test-hooks")))]
const DEFAULT_PACKAGE: &str = PACKAGE_FONTS;

/// The package's font folder in a test build, which no machine has.
#[cfg(any(test, feature = "test-hooks"))]
const DEFAULT_PACKAGE: &str = "/nonexistent/vtium-test-package-fonts";

thread_local! {
    /// The folder a test puts in place of the package's font folder.
    static PACKAGE_AT: std::cell::RefCell<Option<PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// Puts `dir` in place of the package's font folder for this thread, as a
/// test that lays out an install tree does.
#[cfg(any(test, feature = "test-hooks"))]
pub fn put_package_fonts(dir: &Path) {
    PACKAGE_AT.set(Some(dir.to_path_buf()));
}

/// `text`, a compiled text that names its font files in
/// [`PACKAGE_FONTS`], with each moved to `fonts`.
fn moved(text: &str, fonts: &Path) -> String {
    let from = format!("{}/", PACKAGE_FONTS.trim_end_matches('/'));
    let to = format!("{}/", fonts.to_string_lossy().trim_end_matches('/'));
    text.replace(&from, &to)
}

/// The font files that a frit's `text` names by their paths on its own
/// `source=` lines, outside its layers.
fn own_sources(text: &str) -> Vec<&Path> {
    super::frits::set_sources(text)
        .filter_map(path_of)
        .collect()
}

/// The font files that a frit's `text` names by their paths on every
/// `source=` line, its layers' included.
fn all_sources(text: &str) -> impl Iterator<Item = &Path> {
    text.split('\n').filter_map(source_path)
}

/// The path that `line`, a `source=` line, names, such as
/// `outline:/usr/share/vtium/fonts/X.ttf`; `None` for any other line, and
/// for a source named with no path: a family, a built-in font, a kbd name
/// or vconsole's font.
fn source_path(line: &str) -> Option<&Path> {
    let (key, value) = line.split('#').next()?.split_once('=')?;
    (key.trim() == "source")
        .then(|| path_of(value.trim()))
        .flatten()
}

fn path_of(value: &str) -> Option<&Path> {
    let (_, path) = value.split_once(':')?;
    path.starts_with('/').then(|| Path::new(path))
}

/// The layers a frit's spliced `text` holds, by name, in order: each layer
/// that put lines in place.
fn layer_names(text: &str) -> Vec<&str> {
    let mut names: Vec<&str> = Vec::new();
    for from in layer::lines(text) {
        if let layer::Line::Layer { name, .. } = from
            && !names.contains(&name)
        {
            names.push(name);
        }
    }
    names
}

/// The compiled lines of the built-in layer `name`, put in place as a
/// frit's `layer=` line puts them, its font files in `fonts`.
fn compiled_layer(name: &str, fonts: &Path) -> String {
    let mut read = |n: &str| Ok(looks::layer_text(n));
    moved(
        &layer::expand(&format!("layer={name}\n"), &mut read).text,
        fonts,
    )
}

/// Why a font of a chain cannot draw.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Missing {
    /// The font file at the path is not there.
    File(String),
    /// The font file at the path is there, but not an active font.
    Inactive(String),
    /// The frit cannot be read, for the reason given.
    Unread(String),
    /// The font helper, which reads the frit's font files, cannot start,
    /// for the reason given.
    NoHelper(String),
}

/// A font that a chain may hold, before vtium checks its files.
struct Candidate {
    link: Link,
    missing: Option<Missing>,
}

/// The chain of the head that draws the look `look` with the font
/// `wanted`, the font a person chose for it, where one is chosen. Each
/// font of the chain whose files are missing, its own `source=` files and
/// not its layers', is left out, with one log line naming the font that
/// draws in its place, unless a font before it needs no cell and so
/// always draws. A font of a built-in look counts as missing unless
/// each of its files is `active`, as the console's gate counts it. A font
/// a person chose counts as missing where none of the files its own
/// `source=` lines name is there, since its set draws without the fonts
/// that are missing and the next of them sets the cell; the font helper's
/// gate judges its files in turn.
///
/// With no font chosen, the chain is the look's own: the built-in look's,
/// or `default`'s for a look a person wrote, its fonts each followed by
/// the look's layers. A font that a look's section names, `from_section`,
/// in a built-in look heads that look's own chain. Any other font chosen,
/// the top level's `font-name` or a written look's, is followed by the
/// end of `default`'s chain, bitmap Terminus and then the built-in font,
/// with that font's own layers and then Unifont behind each. `min_cell`,
/// the section's `min-cell` where it sets one, is the first font's.
///
/// References:
/// - ADR-1204 D16: the chains, the protected names, and where a font a
///   person chose falls.
/// - ADR-1304 D7: a miss moves the font on, and a section's `min-cell`.
pub fn chain(
    sources: &Sources,
    look: &Drawing,
    wanted: Option<&Wanted>,
    from_section: bool,
    min_cell: Option<MinCell>,
    active: &dyn Fn(&Path) -> bool,
) -> Chain {
    chain_with_helper(
        sources,
        look,
        wanted,
        from_section,
        min_cell,
        active,
        Ok(()),
        None,
    )
}

/// [`chain`] for a console that can start the font helper, which reads
/// every font file a frit names, where `helper` is `Ok`. Where it is not,
/// every font of the chain that is a frit counts as missing, for the
/// reason `helper` gives, and the built-in font ends the chain alone, in
/// its own cell, with no layer: a font vtium cannot read draws no glyph.
/// `carried` is the font set that the trial of a look carries for this
/// head, with its layers in place: the font a person chose is that set
/// where it bears the name chosen, in place of the frits' directory's
/// set of that name, and like a frit made on the fly it lives in the
/// head's copy alone.
///
/// References:
/// - ADR-1204 D16: where a layer's font file is missing, the next layer or
///   the built-in font draws.
/// - ADR-1204 D1: the built-in font draws without the font helper.
/// - The UI spec's fonts and looks page, the task "How do I switch my console to a font I name?", step 4 (<https://github.com/vtium/vtium-config/blob/main/docs/design-notes/vtium-config/ui-spec/fonts-and-looks.md>): Use draws the look at once, though the pick made its font set in the draft.
#[expect(
    clippy::too_many_arguments,
    reason = "each is one input the chain is judged from, and a struct for them would be built at its one call"
)]
pub fn chain_with_helper(
    sources: &Sources,
    look: &Drawing,
    wanted: Option<&Wanted>,
    from_section: bool,
    min_cell: Option<MinCell>,
    active: &dyn Fn(&Path) -> bool,
    helper: Result<(), &str>,
    carried: Option<&FritText>,
) -> Chain {
    let fonts = package_fonts();
    let wanted = wanted.filter(|w| w.came != Came::Default);
    let mut candidates = match wanted {
        None => own(look.own(), &fonts, active),
        Some(w) if builtin_named(&w.name, None).is_some() => vec![Candidate {
            link: Link {
                name: super::BUILTIN_NAME.to_owned(),
                font: LinkFont::Builtin { named: true },
                min_cell: MinCell::Any,
            },
            missing: None,
        }],
        Some(w) => {
            let carried = carried.filter(|c| c.name == w.name);
            let read = carried.cloned().map_or_else(|| frit_named(sources, w), Ok);
            let tail = match look {
                Drawing::Builtin(l) if from_section => own(*l, &fonts, active),
                _ => fall(sources, w, read.as_ref().ok(), &fonts, active),
            };
            std::iter::once(chosen_font(sources, w, read, carried.is_some()))
                .chain(tail)
                .collect()
        }
    };
    if let Err(why) = helper {
        without_helper(&mut candidates, why);
    }
    if let (Some(min), Some(first)) = (min_cell, candidates.first_mut())
        && !matches!(first.link.font, LinkFont::Builtin { .. })
    {
        first.link.min_cell = min;
    }
    let mut links: Vec<Link> = Vec::new();
    let mut fell: Vec<(String, Missing)> = Vec::new();
    for c in candidates {
        match c.missing {
            Some(why) => fell.push((c.link.name, why)),
            None => {
                // a font behind one that always draws never would: its
                // fall moves nothing, so the log leaves it out
                let reached = links.iter().all(|l| l.min_cell != MinCell::Any);
                for (font, why) in fell.drain(..).filter(|_| reached) {
                    log_fall(look.name(), &font, &why, &c.link.name);
                }
                links.push(c.link);
            }
        }
    }
    Chain {
        look: look.name().to_owned(),
        links,
        judged: BTreeMap::new(),
    }
}

/// Logs that `font` of the look `look` cannot draw, for `why`, and that
/// `next` draws in its place.
fn log_fall(look: &str, font: &str, why: &Missing, next: &str) {
    match why {
        Missing::File(path) => {
            crate::words::chain_font_missing(
                look,
                font,
                path,
                next,
                crate::log_to::warn(module_path!()),
            );
        }
        Missing::Inactive(path) => crate::words::chain_font_inactive(
            look,
            font,
            path,
            next,
            crate::log_to::warn(module_path!()),
        ),
        Missing::Unread(reason) => crate::words::chain_font_unread(
            look,
            font,
            format_args!("{}.", reason.trim_end_matches('.')),
            next,
            crate::log_to::warn(module_path!()),
        ),
        Missing::NoHelper(reason) => crate::words::chain_font_unread(
            look,
            font,
            super::words::no_font_helper(reason.trim_end_matches('.')),
            next,
            crate::log_to::warn(module_path!()),
        ),
    }
}

/// `candidates`, a chain's fonts, for a console that cannot start the font
/// helper, for `why`: each frit counts as missing, and the built-in font,
/// which ends every chain, draws alone.
fn without_helper(candidates: &mut [Candidate], why: &str) {
    let last = candidates.len().saturating_sub(1);
    for (i, c) in candidates.iter_mut().enumerate() {
        if !matches!(c.link.font, LinkFont::Frit { .. }) {
            continue;
        }
        match i == last {
            true => c.link.font = LinkFont::Builtin { named: false },
            false => {
                c.missing
                    .get_or_insert_with(|| Missing::NoHelper(why.to_owned()));
            }
        }
    }
}

/// The built-in look `look`'s own chain, its font files in `fonts`: each
/// text font of its chain with its sources and then the look's stack, and
/// the built-in font last. The built-in font draws with the look's stack
/// too where any font file of the stack is `active`, and alone otherwise.
fn own(look: BuiltinLook, fonts: &Path, active: &dyn Fn(&Path) -> bool) -> Vec<Candidate> {
    let terminus_first = super::DEFAULT_SETS.first() == Some(&TextFont::Terminus.name());
    look.chain(terminus_first)
        .iter()
        .map(|link| match link.font {
            TextFont::Builtin => builtin_with(
                format!("{}.builtin", look.name()),
                moved(&behind_builtin(look), fonts),
                active,
            ),
            font => {
                let own = font.text().map(|t| moved(&t, fonts)).unwrap_or_default();
                let text = look
                    .frit(font)
                    .map(|t| moved(&t, fonts))
                    .unwrap_or_default();
                Candidate {
                    link: Link {
                        name: font.name().to_owned(),
                        font: LinkFont::Frit {
                            frit: FritText {
                                name: format!("{}.{}", look.name(), font.name()),
                                text,
                            },
                            made: true,
                        },
                        min_cell: link.min_cell,
                    },
                    missing: inactive(&own, active),
                }
            }
        })
        .collect()
}

/// The built-in look `look`'s stack as the built-in font draws with it:
/// each layer put in place from the compiled layers, and the stack's own
/// sources, such as `default`'s Cullet Mono icons, in a region of their
/// own, as a layer's are. The built-in font then draws the text in its own
/// cell, since a layer's source never sets the cell, while the stack's
/// sources draw the characters they cover.
///
/// References:
/// - ADR-1204 D16: the layers after the chain serve whichever text font
///   draws, the built-in font included.
/// - ADR-1204 D5: a layer's font never sets the cell.
fn behind_builtin(look: BuiltinLook) -> String {
    let stack = look.stack();
    let (layers, own): (Vec<&str>, Vec<&str>) = stack.lines().partition(|line| {
        line.split('#')
            .next()
            .and_then(|body| body.split_once('='))
            .is_some_and(|(k, _)| k.trim() == "layer")
    });
    let mut read = |n: &str| Ok(looks::layer_text(n));
    let layers = layer::expand(&layers.join("\n"), &mut read).text;
    match own.iter().any(|line| source_path(line).is_some()) {
        true => format!(
            "layer={}-stack\n{}\n{}\n{layers}",
            look.name(),
            own.join("\n"),
            layer::END
        ),
        false => layers,
    }
}

/// The built-in font as the last link of a chain: drawing with the layers
/// `stack` as the frit `name`, where any font file the stack names is
/// `active`, and alone otherwise.
fn builtin_with(name: String, stack: String, active: &dyn Fn(&Path) -> bool) -> Candidate {
    let font = if all_sources(&stack).any(active) {
        LinkFont::Frit {
            frit: FritText { name, text: stack },
            made: true,
        }
    } else {
        LinkFont::Builtin { named: false }
    };
    Candidate {
        link: Link {
            name: crate::words::BUILTIN_FONT.to_owned(),
            font,
            min_cell: MinCell::Any,
        },
        missing: None,
    }
}

/// Why a font whose own lines are `text` cannot draw: the first of its
/// files that is not `active`.
fn inactive(text: &str, active: &dyn Fn(&Path) -> bool) -> Option<Missing> {
    own_sources(text).into_iter().find(|f| !active(f)).map(|f| {
        let shown = f.display().to_string();
        if f.is_file() {
            Missing::Inactive(shown)
        } else {
            Missing::File(shown)
        }
    })
}

/// The font a person chose, `wanted`, as its chain's first font, read as
/// `read` gives it, from the font set a look's trial carries where
/// `carried`.
fn chosen_font(
    sources: &Sources,
    wanted: &Wanted,
    read: Result<FritText, String>,
    carried: bool,
) -> Candidate {
    let missing = match &read {
        Err(why) => Some(Missing::Unread(why.clone())),
        Ok(frit) => match Chosen::frit(frit.clone(), false, None) {
            Err(why) => Some(Missing::Unread(why)),
            // A style file cannot decide whether the text family exists.
            Ok(chosen) if chosen.names_family() => None,
            // the font is missing where none of its own files is there; a
            // set draws without those of its fonts that are missing
            Ok(_) => {
                let files = own_sources(&frit.text);
                match files.iter().any(|f| f.is_file()) {
                    true => None,
                    false => files
                        .first()
                        .map(|f| Missing::File(f.display().to_string())),
                }
            }
        },
    };
    // a frit read from its file is found by its name again; one made on
    // the fly, or carried by a look's trial, lives in the head's copy alone
    let made = carried || super::frit(&sources.frits, &wanted.name).is_none();
    Candidate {
        link: Link {
            name: wanted.name.clone(),
            font: LinkFont::Frit {
                frit: read.unwrap_or_else(|_| FritText {
                    name: wanted.name.clone(),
                    text: String::new(),
                }),
                made,
            },
            min_cell: MinCell::Any,
        },
        missing,
    }
}

/// Where a font a person chose, `wanted`, falls: bitmap Terminus, then the
/// built-in font, with the layers of `read`, the font's frit where vtium
/// could read it, and then the built-in `unifont` layer behind each, its
/// font files in `fonts`. A layer of the font's frit is put in place again
/// from the catalog's layers' folder, as the frit's own `layer=` line put
/// it.
fn fall(
    sources: &Sources,
    wanted: &Wanted,
    read: Option<&FritText>,
    fonts: &Path,
    active: &dyn Fn(&Path) -> bool,
) -> Vec<Candidate> {
    let names = read.map(|f| layer_names(&f.text)).unwrap_or_default();
    let mut layers = String::new();
    if !names.is_empty() {
        let lines: String = names.iter().map(|n| format!("layer={n}\n")).collect();
        let (text, _) = with_layers(&wanted.name, &sources.frits, &lines, &sources.trust);
        layers.push_str(&text);
    }
    if !names.contains(&looks::UNIFONT_LAYER) {
        layers.push_str(&compiled_layer(looks::UNIFONT_LAYER, fonts));
    }
    let terminus = TextFont::Terminus
        .text()
        .map(|t| moved(&t, fonts))
        .unwrap_or_default();
    vec![
        Candidate {
            link: Link {
                name: TextFont::Terminus.name().to_owned(),
                font: LinkFont::Frit {
                    frit: FritText {
                        name: format!("{}.{}", wanted.name, TextFont::Terminus.name()),
                        text: format!("{terminus}\n{layers}"),
                    },
                    made: true,
                },
                min_cell: MinCell::Any,
            },
            missing: inactive(&terminus, active),
        },
        builtin_with(format!("{}.builtin", wanted.name), layers, active),
    ]
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "a test fails by panicking"
)]
mod tests;
