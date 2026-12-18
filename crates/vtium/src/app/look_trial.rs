//! The trial of a look that a program asks for in its terminal, and the
//! looks that sessions keep.
//!
//! A program asks with OSC 50's `trial:look:` form, which carries the
//! look as vtium.conf text: one `[look NAME]` section, with blank lines,
//! comments and a `version` line beside it and nothing else. The program
//! runs as the user who logged in, so the request needs no root, and it
//! reaches only the head of the console that asked, the display group the
//! person sees. vtium makes a candidate of the vtium.conf that runs, with
//! the look laid under a section name of its own that only that head
//! draws, `trial.HEAD` or the first free `trial.N`. So no other head
//! changes, even one that draws a look of the same name, and the section
//! the file gives that name stays as the file has it. A look that bears a
//! built-in look's name draws as that built-in look adjusted by the
//! request's keys, as its section would. vtium tries the candidate as the
//! trial of the control socket tries one (`conf_trial.rs`): the same
//! checks, the same banner and countdown, and the same keys, from the
//! keyboards that type into that head. The look may exist only in a
//! client's draft, which is why the request carries it whole. So may the
//! font set it names, which the request then carries after the look
//! under a `[font-set NAME]` heading ([`vtium_settings::trial`]): vtium
//! reads it as it reads a set file, with its layers from the layers'
//! folder, and the head that tries the look draws it in place of any set
//! of that name in the frits' directory. The carried set lives as long as
//! the trial and the look its session keeps, and no other head draws it.
//! vtium refuses a carried set with more sources than a font set holds,
//! or more lines that name a file than it judges ([`CARRIED_FILES_MAX`]),
//! before it judges any, and logs one sentence about its layers for each
//! trial at most.
//!
//! The trial draws the resources the batch makes active, and a font that
//! root installed for everyone that is not active yet (`look_fonts.rs`):
//! a font file that the font set names, a carried set's as an installed
//! set's, a color scheme file, a pointer
//! file and a shader must each pass the console's gate, and a font file
//! the batch does not list must lie in a font folder, pass the trust rule
//! and not be turned off. vtium refuses a look that needs another, before
//! anything changes. It refuses text that is no look it takes, and a
//! request while another trial runs, in the same way.
//!
//! `k` keeps the look for the session that asked. vtium then lays the
//! look over each vtium.conf it reads, at a reload or at the trial of a
//! configuration, so the look stays through them, until the session in
//! that console ends: the person has logged out of that VT, and the head
//! draws the installed configuration again. vtium takes the looks as a
//! file lays them only once that file runs: a reload it refuses, or the
//! trial of a configuration that goes back, leaves each kept look as it
//! was. A session that ends while the trial of a configuration runs
//! loses its look once that trial ends, since vtium changes nothing
//! while a trial runs. A restart of vtium is a new start, so it drops
//! every kept look. Any other key than `k`, the end of the count, or the
//! end of the session, puts the session back from the trial at once.
//!
//! The console that asked reads how the trial goes with `trial:?`:
//! running, kept, reverted or timed out, or why vtium refused it, until
//! the next trial starts. vtium never sends the outcome unasked, since a
//! program that has quit would see it typed at its shell's prompt.
//!
//! References:
//! - The UI spec's rules on every screen, rule 4 (docs/design-notes/vtium-config/ui-spec/every-screen.md): Use applies a change to the person's own display group with no sudo, and a confirmed Use lasts until the person logs out of that VT, through a reload and not through a restart.
//! - The UI spec's fonts and looks page, decision 1 (docs/design-notes/vtium-config/ui-spec/fonts-and-looks.md): Use draws a font that is installed for everyone and trusted but not active yet.
//! - The UI spec's fonts and looks page, the task "How do I switch my console to a font I name?", step 4: the console draws the look at once when the person presses u, though the pick made the look's font set in the draft.
//! - The UI spec's rules on every screen, rule 5: one trial whichever program asks, and its outcome, which any program in the session reads and vtium never sends unasked.
//! - ADR-1205 D4: the batch lists the active resources, and the gate opens a file only under the trust rule.
//! - ADR-1401 D12: the trial of a candidate, which this trial is one kind of.

use std::path::{Path, PathBuf};
use std::time::Instant;

use vtium_font::set::scope::{self, CurrentSource, Describes};
use vtium_settings::looks::BuiltinLook;
use vtium_settings::{Look, Of, SectionEdit, add_section, remove_section, set_key};
use vtium_term::TrialOutcome;

use super::App;
use super::conf_trial::{Asker, Kind, NotTried, Serving};
use super::words;
use crate::config::{File, Loaded};
use crate::helper::FritText;
use crate::term::requests::Answer;

/// A look that a console asked to try, or that its session kept: the
/// head it reaches, the console that asked, by its id, the look as the
/// request gave it, the section name it is laid under, the font set it
/// draws by name, the font files it draws with that set though the batch
/// does not list them (`look_fonts.rs`), and the font set the request
/// carried, with its layers in place, where the set exists only in the
/// client's draft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Laid {
    pub(super) head: String,
    pub(super) console: u64,
    pub(super) look: Look,
    pub(super) section: String,
    pub(super) set: Option<String>,
    pub(super) fonts: Vec<PathBuf>,
    /// Boxed, so a trial that carries no set holds one pointer for it.
    pub(super) carried: Option<Box<FritText>>,
}

impl Laid {
    /// The built-in look that the head draws for this look's section: the
    /// one whose name the request gave the look, where it gave one.
    fn builtin(&self) -> Option<BuiltinLook> {
        BuiltinLook::named(&self.look.name)
    }
}

/// The looks that sessions keep, laid over a vtium.conf that was read,
/// which vtium takes as its own only once that file runs
/// ([`App::take_kept`]).
pub(super) struct Kept {
    /// The file as it was read, which the looks lie over.
    raw: Vec<u8>,
    /// Each kept look the file has a place for, under the section the
    /// laid file gives it.
    looks: Vec<Laid>,
    /// Each kept look the file has no place for, which goes once the file
    /// runs.
    lost: Vec<Laid>,
}

impl Kept {
    /// The file as it was read, which the looks lie over.
    pub(super) fn raw(&self) -> &[u8] {
        &self.raw
    }

    /// Each kept look the file has a place for.
    pub(super) fn looks(&self) -> &[Laid] {
        &self.looks
    }
}

/// `raw` with each look of `kept` laid over it, in the order the sessions
/// kept them, and the looks as it lays them.
fn lay(raw: &[u8], kept: &[Laid]) -> (Vec<u8>, Kept) {
    let mut bytes = raw.to_vec();
    let mut looks = Vec::with_capacity(kept.len());
    let mut lost = Vec::new();
    for k in kept {
        let placed = free_section(&bytes, &k.head, Some(&k.section)).and_then(|section| {
            let laid = with_look(&bytes, &k.head, &k.look, &section, false)?;
            Some((section, laid))
        });
        match placed {
            Some((section, laid)) => {
                bytes = laid;
                looks.push(Laid {
                    section,
                    ..k.clone()
                });
            }
            None => lost.push(k.clone()),
        }
    }
    let kept = Kept {
        raw: raw.to_vec(),
        looks,
        lost,
    };
    (bytes, kept)
}

/// The section name of the look tried on head `head`, among the sections
/// of the vtium.conf `text`: `prefer` where the text has no look of that
/// name, then `trial.HEAD`, then the first `trial.N` the text has no look
/// of. `None` for a text the writer cannot read.
fn free_section(text: &[u8], head: &str, prefer: Option<&str>) -> Option<String> {
    let text = std::str::from_utf8(text).ok()?;
    let free = |name: &String| {
        name.len() <= vtium_settings::NAME_MAX
            && matches!(
                remove_section(text, Of::Look(name)),
                Err(SectionEdit::NoSection(_))
            )
    };
    prefer
        .map(str::to_owned)
        .into_iter()
        .chain([format!("trial.{head}")])
        .chain((1_u32..).map(|n| format!("trial.{n}")))
        .find(free)
}

/// The look that `text` holds, or `None` where it is no look vtium takes:
/// one `[look NAME]` section that the section reader reads with no error,
/// and above it only blank lines, comments and a `version` line. The look
/// sets no `login-image`: the login picture shows only at a login prompt,
/// which no trial in a session shows, and vtium opens its file as the
/// process that holds the seat.
fn read_look(text: &str) -> Option<Look> {
    let split = vtium_settings::split(text.as_bytes());
    let top = split.top_lines().all(|(_, line)| {
        let trimmed = line.trim_ascii();
        trimmed.is_empty()
            || trimmed.starts_with(b"#")
            || vtium_settings::key_line(line).is_some_and(|l| l.key == b"version")
    });
    if !top {
        return None;
    }
    let sections = std::str::from_utf8(split.sections).ok()?;
    let parsed = vtium_settings::parse_sections(&format!("version = 1\n{sections}")).ok()??;
    let config = parsed.config;
    let alone = config.heads.is_empty() && config.rules.is_empty() && config.labels.is_empty();
    match <[Look; 1]>::try_from(config.looks) {
        Ok([look]) if alone && !look.settings.iter().any(|s| s.key.name == "login-image") => {
            Some(look)
        }
        _ => None,
    }
}

/// The vtium.conf `bytes` with `look`'s keys in the look section
/// `section`, in place of a section of that name, and that section given
/// to the head `head`; `None` where the writer cannot place it, as in a
/// file that is not UTF-8 or has no section for the head. A file that
/// declares no display group and no rule runs the compiled-in flow, though
/// it holds a look section or a policy line, so the look goes into that
/// flow's sections. No other section changes.
fn with_look(bytes: &[u8], head: &str, look: &Look, section: &str, trial: bool) -> Option<Vec<u8>> {
    let mut text = String::from_utf8(bytes.to_vec()).ok()?;
    let file = vtium_settings::split(bytes);
    let declares_nothing = vtium_settings::sections(bytes)
        .is_none_or(|r| r.kept() == vtium_settings::Kept::Nothing && r.scopes.is_empty());
    if declares_nothing {
        let versioned = file
            .top_lines()
            .any(|(_, l)| vtium_settings::key_line(l).is_some_and(|k| k.key == b"version"));
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        if !versioned {
            text.push_str("version = 1\n");
        }
        let flow = vtium_settings::split(vtium_settings::TEMPLATE.as_bytes()).sections;
        text.push_str(std::str::from_utf8(flow).ok()?);
    }
    let of = Of::Look(section);
    text = match remove_section(&text, of) {
        Ok(text) => text,
        Err(SectionEdit::NoSection(_)) => text,
        Err(_) => return None,
    };
    text = add_section(&text, of).ok()?;
    for setting in &look.settings {
        text = set_key(&text, of, setting.key.name, Some(&setting.value)).ok()?;
    }
    if let Some(vtlook) = &look.vtlook {
        text = set_key(&text, of, "vtlook", Some(vtlook)).ok()?;
    }
    // The trial carries the draft group's density in its temporary
    // look. On a reload the new file's display group takes precedence.
    if trial {
        text = set_key(&text, Of::Head(head), "display-dpi", None).ok()?;
    }
    text = set_key(&text, Of::Head(head), "look", Some(section)).ok()?;
    Some(text.into_bytes())
}

/// What the font set whose lines are `text`, with its layers in place,
/// draws, in a line the font set's reader reads, beyond the batch: each
/// file it names by its path that the trial draws beside the batch, and
/// each family it names, whose files vtium looks for once every other
/// check of the look passes (`look_fonts.rs`). `Err` names the first file
/// it names by its path that the console refuses. A file that does not
/// exist is the font set's missing font, which the font set draws past.
///
/// A line names a file by its path where the font helper would read that
/// file: a `source=`, `script-source=` or `strike=` line with a `file:`,
/// `bdf:`, `hex:` or `outline:` path or a `kbd:` name that is a path, and
/// a `unimap=` line with a path. The helper takes a kbd name or a unimap
/// that is a path with each of kbd's suffixes after it ([`kbd_files`]),
/// so vtium judges every file of those names that exists. The set's other
/// keys name no file: `layer=` names a layer of the layers' folder, which
/// vtium has already put in place, `url=` names where the font came from,
/// and a `console:`, `builtin:` or `vconsole` source names the kernel's,
/// vtium's own or the system's console font.
fn set_fonts(text: &str, folders: &[PathBuf]) -> Result<(Vec<PathBuf>, Vec<String>), PathBuf> {
    use super::look_fonts::{Stands, stands};
    use vtium_settings::batch::{FONT_SUFFIXES, UNIMAP_SUFFIXES};
    let gate = crate::font::gate();
    let mut current = CurrentSource::default();
    let mut added = Vec::new();
    let mut families: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default();
        let Some((key, value)) = line.trim().split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        let read = match (key, current.read(key, value)) {
            ("source", _) => true,
            ("script-source", Describes::Source(source)) => scope::takes_script_sources(source),
            ("strike", Describes::Source(source)) => scope::takes_strikes(source),
            _ => false,
        };
        let files: Vec<PathBuf> = match value.split_once(':').filter(|_| read) {
            _ if key == "unimap" && value.starts_with('/') => kbd_files(value, &UNIMAP_SUFFIXES),
            Some(("font", family)) => {
                if !families.iter().any(|f| f == family) {
                    families.push(family.to_owned());
                }
                continue;
            }
            Some(("kbd", name)) if name.starts_with('/') => kbd_files(name, &FONT_SUFFIXES),
            Some(("file" | "bdf" | "hex" | "outline", path)) if path.starts_with('/') => {
                vec![PathBuf::from(path)]
            }
            _ => continue,
        };
        for font in files {
            match stands(&gate, folders, &font) {
                Stands::Drawn => {}
                Stands::Added => added.push(font),
                Stands::Refused => return Err(font),
            }
        }
    }
    Ok((added, families))
}

/// The files that the font helper may read for the kbd font or unimap
/// named by the path `name`, as kbd's `setfont` finds one: `name` with
/// each of `suffixes` after it, each plain and then with each compression
/// of [`COMPRESSED`](vtium_settings::batch::COMPRESSED), where something
/// is at that path. vtium looks at each path, and opens none.
fn kbd_files(name: &str, suffixes: &[&str]) -> Vec<PathBuf> {
    use vtium_settings::batch::COMPRESSED;
    suffixes
        .iter()
        .flat_map(|suffix| COMPRESSED.iter().map(move |z| format!("{name}{suffix}{z}")))
        .map(PathBuf::from)
        .filter(|path| path.symlink_metadata().is_ok())
        .collect()
}

/// The most lines of a font set that a look's trial carries that name a
/// file vtium judges ([`set_fonts`]): `source=`, `script-source=`,
/// `strike=` and `unimap=` lines. Each judgement may read the system's
/// mount table, so vtium refuses a set with more before it judges any. A
/// set holds at most [`SET_SOURCES_MAX`](vtium_font::set::layer::SET_SOURCES_MAX)
/// sources, and this leaves each of them room for a unimap and two
/// smaller fonts on average; a set that a pick makes names one file.
pub(super) const CARRIED_FILES_MAX: usize = 4 * vtium_font::set::layer::SET_SOURCES_MAX;

/// Whether the lines `text` of a font set that a look's trial carries
/// stay within the bounds vtium judges a carried set within: at most
/// [`SET_SOURCES_MAX`](vtium_font::set::layer::SET_SOURCES_MAX) `source=`
/// lines, and at most [`CARRIED_FILES_MAX`] lines that may name a file.
fn within_bounds(text: &str) -> bool {
    let keys = || {
        text.lines().filter_map(|line| {
            let line = line.split('#').next().unwrap_or_default();
            line.split_once('=').map(|(key, _)| key.trim())
        })
    };
    let sources = keys().filter(|&key| key == "source").count();
    let files = keys()
        .filter(|key| matches!(*key, "source" | "script-source" | "strike" | "unimap"))
        .count();
    sources <= vtium_font::set::layer::SET_SOURCES_MAX && files <= CARRIED_FILES_MAX
}

/// The font set `carried` that the text of the trial of `look` carries,
/// read as vtium reads a font set file: its layers put in place from the
/// layers' folder of `sources`, under the same limits, and its `cell=`,
/// `size=` and `line-spacing=` lines checked as vtium checks a font set's.
/// `None` where it is no font set vtium takes: its name is no font set's
/// name, the look does not name it, it is past the bounds of
/// [`within_bounds`], or one of those lines is wrong.
///
/// A sentence about its layers, such as a layer the layers' folder does
/// not hold, is logged once for the trial, the first of them alone, and
/// not through the boot's own sentences about layers, which a program
/// that asks for trial after trial would otherwise use up.
fn carried_set(
    carried: vtium_settings::trial::Carried<'_>,
    look: &Look,
    sources: &crate::font::Sources,
) -> Option<FritText> {
    let named = look
        .settings
        .iter()
        .any(|s| s.key.name == "font-name" && s.value == carried.name);
    if !named || !crate::font::frit_name(carried.name) || !within_bounds(carried.text) {
        return None;
    }
    let (text, notes) =
        crate::font::with_layers(carried.name, &sources.frits, carried.text, &sources.trust);
    if let Some(note) = notes.first() {
        log::warn!("{note}");
    }
    let frit = FritText {
        name: carried.name.to_owned(),
        text,
    };
    crate::font::Chosen::frit(frit.clone(), false, None).ok()?;
    Some(frit)
}

/// Whether the gate refuses the pointer file or the cursor theme's folder
/// at `path`: the batch does not list it, which vtium checks before it
/// looks at the path, or it fails the trust rule. A path the batch lists
/// with nothing there is the missing file, which keeps vtium's own
/// pictures.
fn not_listed(gate: &vtium_settings::cullet::Gate, path: &Path) -> bool {
    use crate::pointer_file::{Located, locate};
    if !gate.holds(path) {
        return true;
    }
    let missing =
        |r: &vtium_settings::cullet::Refused| r.check == vtium_settings::cullet::Check::Missing;
    match locate(path) {
        Located::Theme(_) => gate.theme(path).is_err_and(|r| !missing(&r)),
        Located::Svg(_) => gate.open(path).is_err_and(|r| !missing(&r)),
        Located::Unusable(_) => false,
    }
}

impl App {
    /// The program on console `console` of head `h` asked, at `now`, for
    /// the trial of the look that `text` holds. vtium tries it on head `h`
    /// alone, or refuses it, and the console's `trial:?` reads which.
    pub(super) fn look_trial_asked(&mut self, h: usize, console: u64, text: &str, now: Instant) {
        let Some(head) = self.heads.get(h).map(|head| head.name().to_owned()) else {
            return;
        };
        let read = vtium_settings::trial::split(text)
            .and_then(|(text, carried)| Some((read_look(text)?, carried)));
        let Some((look, carried)) = read else {
            log::warn!("{}", words::look_trial_invalid(&head));
            self.tell_outcome(&head, console, TrialOutcome::Invalid, "");
            return;
        };
        let name = super::logged_name(&look.name);
        let carried = match carried.map(|c| carried_set(c, &look, &self.font_sources)) {
            None => None,
            Some(Some(set)) => Some(set),
            Some(None) => {
                log::warn!("{}", words::look_trial_invalid(&head));
                self.tell_outcome(&head, console, TrialOutcome::Invalid, &look.name);
                return;
            }
        };
        if self.trial_runs() {
            log::warn!("{}", words::look_trial_busy(&name, &head));
            self.tell_outcome(&head, console, TrialOutcome::Busy, &look.name);
            return;
        }
        let (set, fonts) = match self.needs(&look, carried.as_ref()) {
            Ok(needs) => needs,
            Err(resource) => {
                let resource = super::logged_name(&resource);
                log::warn!("{}", words::look_trial_inactive(&name, &head, &resource));
                self.tell_outcome(&head, console, TrialOutcome::Inactive, &look.name);
                return;
            }
        };
        // the head's own section, where its session keeps a look, is the
        // one place the running file holds that is the trial's already
        let ours = self
            .kept_looks
            .iter()
            .find(|k| k.head == head)
            .map(|k| k.section.clone());
        let laid = ours
            .or_else(|| free_section(&self.running_file, &head, None))
            .and_then(|section| {
                let bytes = with_look(&self.running_file, &head, &look, &section, true)?;
                Some((section, bytes))
            });
        let Some((section, bytes)) = laid else {
            log::warn!("{}", words::look_trial_invalid(&head));
            self.tell_outcome(&head, console, TrialOutcome::Invalid, &look.name);
            return;
        };
        let laid = Laid {
            head: head.clone(),
            console,
            look,
            section,
            set,
            fonts,
            carried: carried.map(Box::new),
        };
        let loaded = Loaded {
            config: self.config.clone(),
            reports: Vec::new(),
            check: false,
            candidate: None,
            no_devices: false,
            draft_frits: Default::default(),
            draft_palettes: Default::default(),
            draft_active: Vec::new(),
            path: crate::config::path(&self.config),
            file: File::Read(bytes),
        };
        log::info!("{}", words::look_trial_asked(&name, &head));
        // the heads the candidate makes read which built-in look the
        // trial's section stands for
        self.laying = Some(laid.clone());
        let tried = self.try_candidate(loaded, None);
        self.laying = None;
        let outcome = match tried {
            Ok(_) => TrialOutcome::Running,
            Err(NotTried::Running) => TrialOutcome::Busy,
            Err(NotTried::Refused(_) | NotTried::NoSupervisor) => TrialOutcome::Invalid,
        };
        let tried = laid.look.name.clone();
        if outcome == TrialOutcome::Running
            && let Some(ran) = self.ran.as_mut()
        {
            let asker = Asker::Console(laid);
            ran.serving = Some(Serving::new(Kind::Trial, asker, None));
            // the displays wake at once, as a key would wake them
            self.activity(now);
        }
        self.own_helpers();
        self.tell_outcome(&head, console, outcome, &tried);
    }

    /// The font set that `look` draws, by its name, and the font files it
    /// draws with that set though the batch does not list them
    /// (`look_fonts.rs`): the set `carried` where the request carried the
    /// one the look names, else the set of that name in the frits'
    /// directory. `Err` names the first resource that `look` needs
    /// and the console does not open, by its name or its path: a font
    /// file that the font set it names gives by its path, or a font file
    /// it names itself, which the batch must list, or its pointer file,
    /// which the batch must list, or its color scheme file, or a shader
    /// file its vtlook names. vtium looks in the font folders for the files
    /// of the families the font set names only once every other check
    /// passes, so a refused look costs no walk of the folders.
    fn needs(
        &self,
        look: &Look,
        carried: Option<&FritText>,
    ) -> Result<(Option<String>, Vec<PathBuf>), String> {
        use vtium_settings::palette;
        let gate = crate::font::gate();
        if let Some(shader) = look
            .vtlook
            .as_deref()
            .and_then(crate::head::look::inactive_shader)
        {
            return Err(shader.display().to_string());
        }
        let mut set = None;
        let mut fonts = Vec::new();
        let mut families = Vec::new();
        let folders = crate::font::font_folders(&self.config);
        for setting in &look.settings {
            let value = setting.value.as_str();
            match setting.key.name {
                "font-name" if value.contains('/') => {
                    // A path the batch does not list is refused before
                    // anything looks at it, whether a file is there or not,
                    // so the answer tells a program nothing of the paths
                    // that exist, and no mount wakes or hangs for it.
                    let path = Path::new(value);
                    let refused = !gate.holds(path)
                        || gate
                            .open(path)
                            .is_err_and(|r| r.check != vtium_settings::cullet::Check::Missing);
                    if refused {
                        return Err(value.to_owned());
                    }
                }
                "font-name" => {
                    let sources = &self.font_sources;
                    let text = match carried.filter(|c| c.name == value) {
                        Some(carried) => Some(carried.text.clone()),
                        None => crate::font::frit(&sources.frits, value)
                            .and_then(|file| crate::font::frit_text(&file, &sources.trust).ok())
                            .map(|text| {
                                let frits = &sources.frits;
                                crate::font::with_layers(value, frits, &text, &sources.trust).0
                            }),
                    };
                    if let Some(text) = text {
                        (fonts, families) = set_fonts(&text, &folders)
                            .map_err(|font| font.display().to_string())?;
                    }
                    set = Some(value.to_owned());
                }
                "pointer-theme" if not_listed(&gate, Path::new(value)) => {
                    return Err(value.to_owned());
                }
                "palette" if !palette::built_in(value) && value != palette::CUSTOM => {
                    let package = crate::font::package_palettes();
                    let folders = [Path::new(palette::FOLDERS[0]), package.as_path()];
                    let refused = palette::read(value, &folders, &gate).is_err_and(|f| {
                        f.faults.first().is_some_and(|fault| {
                            matches!(
                                fault.reason,
                                palette::Reason::Inactive | palette::Reason::Refused(_)
                            )
                        })
                    });
                    if refused {
                        return Err(value.to_owned());
                    }
                }
                _ => {}
            }
        }
        // every other check passed: the files of the set's families, each
        // that the trial draws beside the batch, or none where the walk
        // passes its bounds
        let gate = crate::font::gate();
        let found = super::look_fonts::family_files(&families, &folders).unwrap_or_default();
        for path in found {
            if super::look_fonts::stands(&gate, &folders, &path) == super::look_fonts::Stands::Added
            {
                fonts.push(path);
            }
        }
        fonts.sort();
        fonts.dedup();
        Ok((set, fonts))
    }

    /// Says `outcome` for the look `look` to console `console` of the head
    /// named `head`, whose `trial:?` then reports it.
    pub(super) fn tell_outcome(
        &mut self,
        head: &str,
        console: u64,
        outcome: TrialOutcome,
        look: &str,
    ) {
        let Some(head) = self.heads.iter_mut().find(|h| h.name() == head) else {
            return;
        };
        if let Some(c) = head.consoles_mut().find(|c| c.id == console) {
            c.session.answer(Answer::TrialOutcome {
                outcome,
                name: look,
            });
        }
    }

    /// `k` kept the trial of a look: the trial ends with the candidate kept,
    /// and the session that asked keeps the look until it ends.
    pub(super) fn keep_look(&mut self) {
        let Some(ran) = self.ran.as_mut() else {
            return;
        };
        let Some(Asker::Console(laid)) = ran.serving.take().map(|s| s.asker) else {
            return;
        };
        // the looks lie over the file they lie over already, or where no
        // session kept one, over the file that ran before the trial
        let raw = self
            .conf_base
            .clone()
            .unwrap_or_else(|| ran.bytes().to_vec());
        let mut looks: Vec<Laid> = self
            .kept_looks
            .iter()
            .filter(|k| k.head != laid.head)
            .cloned()
            .collect();
        looks.push(laid.clone());
        ran.kept = Some(Kept {
            raw,
            looks,
            lost: Vec::new(),
        });
        self.keep();
        self.own_helpers();
        log::info!(
            "{}",
            words::look_kept(&super::logged_name(&laid.look.name), &laid.head)
        );
        self.tell_outcome(
            &laid.head,
            laid.console,
            TrialOutcome::Kept,
            &laid.look.name,
        );
    }

    /// The built-in look that the look section `section` stands for, where
    /// it holds a look that a console tries or that a session keeps and
    /// that bears a built-in look's name: the head that draws the section
    /// draws that built-in look, adjusted by the section's keys. A look
    /// that a head tries lies under the section of the look its session
    /// keeps, so the look it tries is the one the section holds.
    pub(super) fn stands_for(&self, section: &str) -> Option<BuiltinLook> {
        let trying = self.served().and_then(|s| match &s.asker {
            Asker::Console(laid) => Some(laid),
            Asker::Socket(_) => None,
        });
        // while the trial of a configuration runs, the looks as its
        // candidate lays them
        let kept = self
            .ran
            .as_ref()
            .and_then(|r| r.kept.as_ref())
            .map_or(self.kept_looks.as_slice(), |k| k.looks.as_slice());
        self.laying
            .iter()
            .chain(trying)
            .chain(kept)
            .find(|laid| laid.section == section)
            .and_then(Laid::builtin)
    }

    /// `loaded`, a vtium.conf read for a reload or the trial of a
    /// configuration, with each kept look laid over it. Returns the looks
    /// as it lays them, which [`App::take_kept`] takes once `loaded` runs,
    /// or `None` where no session keeps a look. Nothing else changes, so a
    /// file that does not run leaves the kept looks as they were.
    pub(super) fn lay_kept_looks(&self, loaded: &mut Loaded) -> Option<Kept> {
        if self.kept_looks.is_empty() {
            return None;
        }
        let File::Read(raw) = &loaded.file else {
            return None;
        };
        let (bytes, kept) = lay(raw, &self.kept_looks);
        loaded.file = File::Read(bytes);
        Some(kept)
    }

    /// The file that `kept` was laid over runs: its looks become the kept
    /// looks, each under the section that file gives it, and the file
    /// becomes the one the kept looks lie over. A kept look that the file
    /// has no place for, such as one whose head the file removes, goes,
    /// with one line in the log.
    pub(super) fn take_kept(&mut self, kept: Kept) {
        for k in &kept.lost {
            let name = super::logged_name(&k.look.name);
            log::warn!("{}", words::look_not_laid(&name, &k.head));
        }
        self.conf_base = (!kept.looks.is_empty()).then_some(kept.raw);
        self.kept_looks = kept.looks;
        self.own_helpers();
    }

    /// `base` with the looks that sessions keep laid over it again, once
    /// the sessions that kept a look on the heads `ended` have ended: the
    /// bytes to run, whose looks vtium takes.
    pub(super) fn laid_again(&mut self, base: &[u8], ended: &[String]) -> Vec<u8> {
        let (bytes, kept) = lay(base, &self.kept_looks);
        self.take_kept(kept);
        for head in ended {
            log::info!("{}", words::look_dropped(head));
        }
        bytes
    }

    /// Runs `base` with the looks that sessions keep laid over it again,
    /// once the sessions that kept a look on the heads `ended` have ended.
    pub(super) fn lay_again(&mut self, base: &[u8], ended: &[String], now: Instant) {
        let bytes = self.laid_again(base, ended);
        let path = crate::config::path(&self.config);
        let start = self.head_file(&path, &File::Read(bytes.clone()));
        let outcome = self.outcome.reload(&start.read());
        self.put(self.config.clone(), bytes, start, outcome, now);
    }

    /// The session in console `id` of head `h` ended. A trial of a look
    /// or a preview that the console asked for goes back, and a look that
    /// its session kept goes, as does the configuration it kept from a
    /// preview (`kept_conf.rs`): the head draws the configuration again
    /// with the looks that other sessions keep. While the trial of a
    /// configuration runs, vtium changes nothing, and the look goes from
    /// the screen once that trial ends, whether it goes back or is kept.
    pub(super) fn look_session_ended(&mut self, h: usize, id: u64, now: Instant) {
        let Some(head) = self.heads.get(h).map(|head| head.name().to_owned()) else {
            return;
        };
        let asked = self.served().is_some_and(
            |s| matches!(&s.asker, Asker::Console(laid) if laid.head == head && laid.console == id),
        );
        if asked {
            self.end_back(None, TrialOutcome::Reverted);
        }
        let dropped = self.conf_session_ended(&head, id);
        let ended = |k: &Laid| k.head == head && k.console == id;
        let before = self.kept_looks.len();
        self.kept_looks.retain(|k| !ended(k));
        let mut gone = self.kept_looks.len() != before;
        if let Some(ran) = self.ran.as_mut() {
            // the trial's candidate lays the look too
            if let Some(kept) = ran.kept.as_mut() {
                let before = kept.looks.len();
                kept.looks.retain(|k| !ended(k));
                gone |= kept.looks.len() != before;
            }
            if gone {
                ran.ended.push(head);
            }
            return;
        }
        if !gone && dropped.is_none() {
            return;
        }
        if let Some(dropped) = &dropped {
            dropped.restore(&mut self.config, None);
        }
        let base = dropped
            .map(|d| d.bytes)
            .or_else(|| self.conf_base.clone())
            .unwrap_or_else(|| self.running_file.clone());
        let ended: Vec<String> = gone.then_some(head).into_iter().collect();
        self.lay_again(&base, &ended, now);
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    // The text of a look is one look's section: a heading and its keys,
    // with blank lines, comments and `version` above it. Text with a
    // display group, rules, a top-level key, a policy, two looks, or a key
    // a look does not take, is no look.
    #[test]
    fn a_look_s_text_holds_one_look_and_nothing_else() {
        let look = read_look("# warm\nversion = 1\n\n[look warm]\npalette = nord\n").unwrap();
        assert_eq!(look.name, "warm");
        assert_eq!(look.settings.len(), 1);
        for text in [
            "",
            "palette = nord\n",
            "policy = closed\n[look warm]\npalette = nord\n",
            "palette = legacy\n[look warm]\npalette = nord\n",
            "[look warm]\npalette = nord\n[look cool]\npalette = nord\n",
            "[look warm]\nlogin = /bin/sh\n",
            "[look warm]\n[display-group a]\n",
            "[look warm]\n[rules]\ndisplay * -> a\n",
        ] {
            assert_eq!(read_look(text), None, "{text:?}");
        }
    }

    // The look goes into the running file under a section of its own,
    // which only its head takes: a look of the request's name keeps the
    // keys the file gives it, and a head that draws it goes on drawing it.
    // The section is `trial.HEAD`, or the first free `trial.N` where the
    // file has a look of that name. A file with no flow gains the
    // compiled-in flow, so its one display group takes the look; and a
    // head the file has no section for gives no place.
    #[test]
    fn a_look_goes_into_the_file_under_its_own_section_and_to_its_head() {
        let look = read_look("[look warm]\npalette = nord\n").unwrap();
        let running = "version = 1\n[look warm]\npalette = solarized\n[display-group a]\nlook = cool\n[display-group b]\nlook = warm\n[rules]\ndisplay * -> a\n";
        let section = free_section(running.as_bytes(), "a", None).unwrap();
        assert_eq!(section, "trial.a");
        let laid = with_look(running.as_bytes(), "a", &look, &section, true).unwrap();
        let read = vtium_settings::parse(std::str::from_utf8(&laid).unwrap())
            .unwrap()
            .config;
        let value = |name: &str| {
            let look = read.looks.iter().find(|l| l.name == name).unwrap();
            look.settings.first().unwrap().value.clone()
        };
        assert_eq!(value("trial.a"), "nord");
        assert_eq!(value("warm"), "solarized", "the file's own look");
        let a = read.heads.iter().find(|h| h.name == "a").unwrap();
        let b = read.heads.iter().find(|h| h.name == "b").unwrap();
        assert_eq!((a.look.as_str(), b.look.as_str()), ("trial.a", "warm"));
        let taken = "version = 1\n[look trial.a]\n[look trial.1]\n[display-group a]\n";
        assert_eq!(
            free_section(taken.as_bytes(), "a", None).as_deref(),
            Some("trial.2")
        );
        assert_eq!(
            free_section(taken.as_bytes(), "a", Some("trial.a")).as_deref(),
            Some("trial.2"),
            "a preferred name the file has"
        );
        let bare = with_look(b"font-size = 12\n", "console", &look, "trial.console", true).unwrap();
        let bare = String::from_utf8(bare).unwrap();
        let read = vtium_settings::parse(&bare).unwrap().config;
        assert_eq!(read.heads.first().unwrap().look, "trial.console", "{bare}");
        assert!(!read.rules.is_empty(), "the compiled-in rules: {bare}");
        assert_eq!(
            with_look(running.as_bytes(), "c", &look, "trial.c", true),
            None
        );
    }

    #[test]
    fn a_trial_can_change_the_running_density_for_one_group() {
        let look = read_look("[look warm]\ndisplay-dpi = 142\n").unwrap();
        let running = b"version = 1\n[display-group a]\ndisplay-dpi = 69\n[display-group b]\ndisplay-dpi = 96\n[rules]\ndisplay * -> a\n";
        let bytes = with_look(running, "a", &look, "trial.a", true).unwrap();
        let config = vtium_settings::sections(&bytes).unwrap().parsed.config;
        let dpi = |name| {
            config
                .settings(config.head(name).unwrap())
                .into_iter()
                .find(|(_, s)| s.key.name == "display-dpi")
                .unwrap()
                .1
                .value
                .clone()
        };
        assert_eq!(dpi("a"), "142");
        assert_eq!(dpi("b"), "96");
    }

    // A vtium.conf that declares no display group and no rule runs the
    // compiled-in flow, though it holds a look section or a policy line,
    // so the look goes into that flow's display group there too.
    #[test]
    fn a_file_that_declares_no_flow_gains_the_compiled_in_flow() {
        let look = read_look("[look warm]\npalette = nord\n").unwrap();
        for running in [
            "version = 1\n[look big]\nfont-size = 14\n",
            "version = 1\npolicy = open\n",
            "version = 1\nfont-size = 12\n# a comment\n[look big]\nfont-size = 14\n",
        ] {
            let laid = with_look(running.as_bytes(), "console", &look, "trial.console", true);
            let laid = String::from_utf8(laid.unwrap_or_default()).unwrap();
            let read = vtium_settings::parse(&laid).unwrap().config;
            assert_eq!(
                read.heads.first().map(|h| h.look.as_str()),
                Some("trial.console"),
                "{running:?} gave {laid:?}"
            );
            assert!(!read.rules.is_empty(), "the compiled-in rules: {laid}");
        }
    }
}
