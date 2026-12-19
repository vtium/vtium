//! `vtium check-config`: the configuration read as vtium would read it at
//! start, with every warning, and nothing applied. It writes nothing, and
//! the only device it opens is a GPU's render node, which any user may
//! open, to measure each vtlook's frame rate, so it runs unprivileged:
//! the devices present it reads from sysfs and udev's database (ADR-1401
//! D7).
//!
//! It checks one vtium.conf, the installed one or a candidate given as
//! FILE, both its parts in one run with one exit status (ADR-1403 D3).
//! The top level goes through the console's own reader, and its reports go
//! to standard error. The sections go through vtium-settings's reader,
//! parser and evaluator, the ones the start runs (ADR-1401 D7): the
//! file's own errors, each with what it drops, its warnings and a
//! configuration with no complete route go to standard error, and each
//! makes the status 1. What depends on the machine it is checked on, or
//! is a choice rather than a fault, is noted on standard output outside
//! the status, so a file can be checked away from its machine, and the
//! notes end on what a start does with the file and the policy it states.
//! A candidate's notes then name each key whose value it changes from the
//! installed vtium.conf, with when a reload applies the change.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use vtium_settings::{Identity, Trust, batch};

use vtium_devices::{SEAT, UDEV_CONTROL, devices, udev_daemon_runs};
use vtium_platform::listing::{self, Roots};

use crate::config::{Config, Loaded, Origin, keys};
use crate::font;
use crate::helper;

mod conf;
#[cfg(feature = "split")]
mod drawer;
#[cfg(all(feature = "gpu", feature = "filters"))]
mod floors;
mod frits;
mod notes;
mod palettes;
mod resources;
mod rules;
pub mod words;
#[cfg(feature = "filters")]
use resources::Shading;
use resources::{
    batch_findings, font_files, font_needs, palette_findings, pointer_findings, vtlook_findings,
};

pub use conf::{
    AskCoverage, FontSources, HeadCheck, Settings, Squeeze, conf_file, device_findings,
};
use conf::{Helpers, same_file};
#[cfg(feature = "split")]
pub use drawer::Reader;
pub use frits::{CONSOLE_FONT_FOLDERS, DraftFrits, with_frit_name};
use frits::{font_name_frit, font_name_not_found, frit_layers, named_frit, partial_note};
use notes::{changed_notes, counts, warnings_of};
pub use notes::{notes, semantics, warnings};
pub use palettes::{DraftPalettes, with_palette_name};
#[cfg(test)]
pub(crate) use rules::findings as rule_findings;
pub use rules::{AskCell, Cells};

/// The subcommand's name, which stands among the options.
pub const SUBCOMMAND: &str = "check-config";

/// The subcommand's option that judges the rules alone, without the
/// devices present (ADR-1403 D3).
pub const NO_DEVICES: &str = "--no-devices";

/// The subcommand's option that counts the font set file it names,
/// `NAME.vtfrit`, as the installed font set NAME.
pub const WITH_FRIT: &str = "--with-frit";

/// The subcommand's option that counts the font set it names as not
/// installed.
pub const WITHOUT_FRIT: &str = "--without-frit";

/// The subcommand's option that counts the color scheme file it names,
/// `NAME.palette`, as the active color scheme NAME in the administrator's
/// palette folder.
pub const WITH_PALETTE: &str = "--with-palette";

/// The subcommand's option that counts the color scheme it names as
/// removed from the administrator's palette folder.
pub const WITHOUT_PALETTE: &str = "--without-palette";

/// The subcommand's option that counts the resource at the path it names
/// as active, as the install of the draft that activates it will make it.
///
/// References:
/// - ADR-1205 D4, "An upgrade activates what the package newly ships": the check of a draft that activates a shader.
pub const WITH_ACTIVE: &str = "--with-active";

/// The subcommand's help, which `vtium check-config --help` and `vtium
/// --help` show: the lines of [`words::HELP`], joined at compile time, so
/// the binary holds one string and no table of the lines.
pub const HELP: &str = crate::joined!(words::HELP);

/// The subcommand on the configuration `loaded`, which the command line
/// named it in: the lines to print and the exit status.
pub fn run(loaded: &Loaded) -> (Vec<String>, i32) {
    if loaded.config.switch(&keys::HELP) {
        return (vec![HELP.to_owned()], 0);
    }
    let lines = warnings_of(loaded, counts);
    let status = i32::from(!lines.is_empty());
    (lines, status)
}

/// Where the subcommand finds the machine's files: the installed
/// vtium.conf, the udev daemon's control socket, sysfs and udev's
/// database, which list the devices present, and the frits a look names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Host {
    pub conf_file: PathBuf,
    pub udev_control: PathBuf,
    pub roots: Roots,
    pub frits: PathBuf,
    /// The ownership check a frit there is read under: [`font::trust`],
    /// or in a test whose frits sit under a directory others can write,
    /// one that stops below it.
    pub frit_trust: Trust,
    /// The root under which systemd's unit links say which VTs vtium is
    /// enabled on: `/`, or a scratch directory in a test.
    pub systemd_root: PathBuf,
    /// The folders where the font helper finds a kbd console font by its
    /// name, which a `font-name` that names no font set is looked up in:
    /// [`CONSOLE_FONT_FOLDERS`], or scratch folders in a test.
    pub console_fonts: Vec<PathBuf>,
    /// The batch file, the list of active fonts, color schemes, effects and
    /// pointer themes: [`vtium_settings::batch::BATCH_FILE`], `batch.conf`
    /// in the configuration directory that `--configdir` names where it is
    /// not `/etc/vtium`, or a scratch file in a test.
    pub batch: PathBuf,
    /// check-config may open the machine's GPU to measure each vtlook's
    /// frame rate: the machine's own, and not a test's, whose checks read
    /// no wall clock.
    pub gpu: bool,
    /// Whether a start on this machine runs a session process for each
    /// console, which keeps one station's sessions apart from another's.
    pub sessions: Sessions,
}

/// Whether vtium runs a separate session process for each console, and
/// why not. Only a build with the feature `session-processes` runs them,
/// and it runs them only on a kernel at vtium's floor and with both of
/// the accounts that the split runs its parts as. Without them, one
/// process holds every console's terminal, the one vtium process or the
/// drawing process, so a file that sets up stations warns
/// ([`words::stations_share`]).
///
/// References:
/// - ADR-1400 D4, "Stations": which vtium runs no session processes, and
///   that check-config warns of stations there.
/// - ADR-1400 D4, "The kernel floor": the split with session processes
///   needs a kernel at the floor and both accounts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sessions {
    /// A start runs a session process for each console.
    Run,
    /// The build leaves session processes out.
    NotBuilt,
    /// This account does not exist, so vtium runs as one process.
    NoAccount(&'static str),
    /// The kernel is below vtium's floor, so vtium runs as one process.
    BelowFloor,
}

impl Sessions {
    /// What a start of this build runs on a machine whose kernel is at
    /// vtium's floor, `at_floor`, and that lacks `missing`, the first of
    /// the split's accounts that does not exist, if any. The kernel is
    /// judged first, then the accounts, as the start judges them. A
    /// build without `session-processes` runs none on any machine.
    pub fn of(at_floor: bool, missing: Option<&'static str>) -> Sessions {
        match (at_floor, missing) {
            _ if !cfg!(feature = "session-processes") => Sessions::NotBuilt,
            (false, _) => Sessions::BelowFloor,
            (true, Some(account)) => Sessions::NoAccount(account),
            (true, None) => Sessions::Run,
        }
    }

    /// Why a start runs no session process for each console, as the
    /// stations warning says it; `None` when it runs them.
    fn why_not(self) -> Option<String> {
        match self {
            Sessions::Run => None,
            Sessions::NotBuilt => Some(words::SESSIONS_NOT_BUILT.to_owned()),
            Sessions::NoAccount(account) => Some(words::sessions_no_account(account)),
            Sessions::BelowFloor => Some(words::SESSIONS_BELOW_FLOOR.to_owned()),
        }
    }
}

impl Host {
    /// The machine's own, with the vtium.conf and the frits `config`
    /// names, which the binary takes and nothing overrides.
    pub fn system(config: &Config) -> Host {
        Host {
            conf_file: crate::config::path(config),
            udev_control: PathBuf::from(UDEV_CONTROL),
            roots: Roots::system(),
            frits: font::frits(config),
            frit_trust: font::trust(),
            systemd_root: PathBuf::from("/"),
            console_fonts: CONSOLE_FONT_FOLDERS.iter().map(PathBuf::from).collect(),
            batch: other_configdir(config).map_or_else(
                || PathBuf::from(vtium_settings::batch::BATCH_FILE),
                |dir| dir.join("batch.conf"),
            ),
            gpu: true,
            sessions: Sessions::of(true, None),
        }
    }
}

/// The configuration directory that `--configdir` names in `config`, where
/// it is not `/etc/vtium`, the one the system's files sit in. vtium-config
/// installs the color schemes and the list of active resources into such a
/// directory, as `palettes/` and `batch.conf`, so check-config reads them
/// there too.
///
/// References:
/// - ADR-1403 D8, "A draft's font set changes": under `--configdir`, the color schemes found are the installed ones, in the directory's `palettes` folder.
/// - ADR-1205 D4: the batch file an install to another directory writes is that directory's `batch.conf`.
fn other_configdir(config: &Config) -> Option<PathBuf> {
    let dir = Path::new(config.text(&keys::CONFIGDIR)?);
    let system = match keys::CONFIGDIR.default {
        vtium_settings::keys::Default::Text(system) => Path::new(system),
        _ => Path::new("/etc/vtium"),
    };
    (dir != system).then(|| dir.to_path_buf())
}

/// What vtium.conf's sections are checked against of the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Machine<'a> {
    /// A udev daemon runs ([`udev_daemon_runs`]).
    pub udev_daemon: bool,
    /// The devices present, as [`devices`] gives them; `None` checks the
    /// file alone, as away from its machine and as `--no-devices` asks.
    pub devices: Option<&'a [Identity]>,
    /// The VTs vtium is enabled on, which a head's `vt` is checked against
    /// (ADR-1401 D3, "Enter on a head's own keyboard").
    pub vts: VtsEnabled<'a>,
    /// Whether a start runs a session process for each console, which a
    /// file that sets up stations is checked against.
    pub sessions: Sessions,
}

/// What the check knows of the VTs vtium is enabled on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VtsEnabled<'a> {
    /// The VTs systemd's links enable vtium on, at boot or as logind's
    /// autovt, and the mode they use ([`crate::console::enabled_vts`]).
    On(&'a crate::console::Enabled),
    /// Not read: `--no-devices` checks the file alone.
    FileAlone,
    /// Not read: the machine was not started with systemd, whose links
    /// say where vtium is enabled.
    NoSystemd,
}

/// What the subcommand prints, and its exit status.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// The top level's reports, and the sections' errors and warnings.
    pub stderr: Vec<String>,
    /// What the status does not count.
    pub stdout: Vec<String>,
    /// 0 when standard error holds no line,
    /// [`vtium_settings::CHECK_MISSING_FONTS`] when every line it holds
    /// is a warning on a font that a font set needs and this machine
    /// lacks, and 1 otherwise.
    pub status: u8,
}

/// The installed resources, including the changes the draft makes.
fn check_batch(host: &Host, active: &[PathBuf]) -> batch::Read {
    let places = batch::Places {
        file: host.batch.clone(),
        ..batch::Places::system()
    };
    let mut batch = batch::Batch::system(&places, &host.frit_trust);
    for path in active {
        batch.batch.activate(path);
    }
    batch
}

/// The subcommand on `loaded` and the machine `host`.
pub fn outcome(loaded: &Loaded, host: &Host) -> Outcome {
    if loaded.config.switch(&keys::HELP) {
        return Outcome {
            stderr: vec![HELP.to_owned()],
            stdout: Vec::new(),
            status: 0,
        };
    }
    let batch = check_batch(host, &loaded.draft_active);
    outcome_with(loaded, host, batch, None, None, None)
}

/// [`outcome`], asking the glyph helper through `squeeze` which letters of
/// the locale's everyday letters each look's font set covers, and through
/// `sources` which fonts each font set lacks. Each distinct font set is
/// asked each question once, however many looks name it, and `font-name`
/// as well, since each question starts or waits on a helper.
///
/// Through `cells` it asks the font helper the cell each font set's fonts
/// give at its `font-size`, and learns whether the font helper starts, for
/// the rule checker's findings.
///
/// References:
/// - ADR-1401 D7: the note on the letters a look's font set leaves to the
///   squeeze.
/// - ADR-1204 D7: check-config names each font a set lacks.
/// - ADR-1301 D8: check-config prints the rule checker's findings.
fn outcome_with(
    loaded: &Loaded,
    host: &Host,
    batch: batch::Read,
    squeeze: Option<Squeeze<'_>>,
    sources: Option<FontSources<'_>>,
    cells: Option<Cells<'_>>,
) -> Outcome {
    type Covered = Result<(Vec<u32>, Option<String>), String>;
    type Asked = Vec<((helper::FritText, Vec<u32>), Covered)>;
    let covered: RefCell<Asked> = RefCell::default();
    let cover_once = |frit: &helper::FritText, letters: &[u32]| -> Covered {
        let key = (frit.clone(), letters.to_vec());
        if let Some((_, answer)) = covered.borrow().iter().find(|(k, _)| *k == key) {
            return answer.clone();
        }
        let answer = squeeze.map_or_else(|| Err(String::new()), |sq| (sq.ask)(frit, letters));
        covered.borrow_mut().push((key, answer.clone()));
        answer
    };
    let lacked: RefCell<Vec<(helper::FritText, Result<String, String>)>> = RefCell::default();
    let sources_once = |frit: &helper::FritText| -> Result<String, String> {
        if let Some((_, answer)) = lacked.borrow().iter().find(|(k, _)| k == frit) {
            return answer.clone();
        }
        let answer = sources.map_or_else(|| Err(String::new()), |s| (s.ask)(frit));
        lacked.borrow_mut().push((frit.clone(), answer.clone()));
        answer
    };
    let squeeze = squeeze.map(|sq| Squeeze {
        locale: sq.locale,
        ask: &cover_once,
    });
    let sources = sources.map(|_| FontSources { ask: &sources_once });
    let (stderr, _) = run(loaded);
    let devices = devices(&listing::list(&host.roots, SEAT));
    let enabled = (!loaded.no_devices)
        .then(|| crate::console::enabled_vts(&host.systemd_root))
        .flatten();
    let vts = match &enabled {
        _ if loaded.no_devices => VtsEnabled::FileAlone,
        Some(enabled) => VtsEnabled::On(enabled),
        None => VtsEnabled::NoSystemd,
    };
    let machine = Machine {
        udev_daemon: udev_daemon_runs(&host.udev_control),
        devices: (!loaded.no_devices).then_some(devices.as_slice()),
        vts,
        sessions: host.sessions,
    };
    let (batch_counted, batch_notes) = batch_findings(&batch);
    let gate = vtium_settings::cullet::Gate::new(
        vtium_settings::cullet::Rule::new(host.frit_trust.clone()),
        Some(vtium_settings::mounts::Mounts::system().unwrap_or_default()),
        batch.batch,
    );
    let settings = Settings {
        squeeze,
        sources,
        gate: Some(&gate),
        draft: loaded.draft_frits.clone(),
        console_fonts: host.console_fonts.clone(),
        cells,
        ..Settings::of(&loaded.config, &host.frits, host.frit_trust.clone())
    };
    // a candidate that is the installed file is checked as the start
    // reads it, ownership and all
    let path = loaded.candidate.as_deref().unwrap_or(&host.conf_file);
    let candidate = loaded.candidate.is_some() && !same_file(path, &host.conf_file);
    let heads = conf_file(path, candidate, &Trust::ROOT, &machine, &settings);
    let changed = if candidate {
        changed_notes(&host.conf_file, path)
    } else {
        Vec::new()
    };
    // a start reads none of an installed file it does not trust, so the
    // file's own top-level reports are no start's
    let from_file = |r: &crate::config::Report| matches!(r.origin, Origin::File { .. });
    let stderr: Vec<String> = if heads.refused {
        warnings_of(loaded, |r| counts(r) && !from_file(r))
    } else {
        stderr
    };
    // the old names a start reads, each noted where it does not count
    let renamed = loaded
        .reports
        .iter()
        .filter(|r| !counts(r) && !(heads.refused && from_file(r)))
        .map(ToString::to_string);
    // the font-name frit, which at the start the font's own read reports
    let (refused, root_refuses) = font_name_frit(
        &loaded.config,
        settings.frits,
        &settings.trust,
        &settings.draft,
    );
    // a top-level font-name that gives no font vtium loads, which a start
    // reads only from a file it trusts or from the command line
    let not_found = font_name_not_found(&loaded.config, &settings).filter(|_| {
        !(heads.refused
            && matches!(
                loaded.config.origin(&keys::FONT_NAME),
                Some(Origin::File { .. })
            ))
    });
    let font_name = named_frit(&loaded.config, settings.frits, &settings.draft);
    let layers = font_name
        .as_ref()
        .map(|(name, found)| frit_layers(name, &found.file, settings.frits, &settings.trust))
        .unwrap_or_default();
    // the font-name frit's stack where it is partial, a note on the line
    // that names it, which a start reads as it reads the font-name
    let partial = font_name
        .as_ref()
        .and_then(|(name, found)| {
            let of = words::StackOf::TopLevel;
            partial_note(of, name, &found.file, &[], &settings.trust)
        })
        .zip(loaded.config.origin(&keys::FONT_NAME))
        .filter(|(_, origin)| !(heads.refused && matches!(origin, Origin::File { .. })))
        .map(|(said, origin)| format!("{origin}: {said}"));
    // the rule checker's findings on the font-name frit, which a start
    // reads only from a file it trusts or from the command line
    let rules = match heads.refused
        && matches!(
            loaded.config.origin(&keys::FONT_NAME),
            Some(Origin::File { .. })
        ) {
        true => Vec::new(),
        false => rules::font_name(&loaded.config, &settings),
    };
    // the fonts the font-name frit needs and this machine lacks: a missing
    // font is a warning, and an older one a note
    let mut needs = font_name
        .as_ref()
        .map(|(name, found)| font_needs(name, &found.file, &settings))
        .unwrap_or_default();
    // the font files the font-name frit names by path that a start would
    // treat as missing; each line names the font set's file and line, so a
    // line a look's check already holds, for a font set the top level and
    // a look share, is said once
    if let Some((_, found)) = &font_name {
        needs.warnings.extend(
            font_files(&found.file, &settings)
                .into_iter()
                .filter(|said| !heads.counted.contains(said)),
        );
    }
    let missing_fonts = needs.warnings.len().saturating_add(heads.missing_fonts);
    // each vtlook a start would read, read as the start reads it, with
    // where vtium.conf or the command line names the top level's; a start
    // reads none of a file it does not trust, but takes the command line
    let top_vtlook = vtium_settings::vtlook::chosen(loaded.config.text(&keys::VTLOOK))
        .zip(loaded.config.origin(&keys::VTLOOK))
        .filter(|(_, origin)| !(heads.refused && matches!(origin, Origin::File { .. })))
        .map(|(name, origin)| (name, origin.to_string()));
    // the machine's GPU, where it reaches one, measures each vtlook
    // against the frame-rate floor of a display at 60 Hz
    #[cfg(all(feature = "gpu", feature = "filters"))]
    let gpu = RefCell::new(floors::Gpu::first_render_node());
    #[cfg(all(feature = "gpu", feature = "filters"))]
    let machine = loaded.config.look_min_fps();
    #[cfg(all(feature = "gpu", feature = "filters"))]
    let floor_note = |look: &vtium_settings::vtlook::Vtlook| {
        gpu.borrow_mut().note(
            look,
            machine,
            &mut vtium_render::gpu::measure::Monotonic::new(),
        )
    };
    // a head on the CPU path skips the spatial filters it cannot draw
    #[cfg(feature = "filters")]
    let (vtlooks, vtlook_notes) = vtlook_findings(
        top_vtlook,
        path,
        &heads.vtlooks,
        &vtium_settings::vtlook::folders(),
        &Shading {
            folders: &crate::head::look::shader_folders(),
            gpu: cfg!(feature = "gpu") && loaded.config.switch(&keys::HWACCEL),
            #[cfg(feature = "gpu")]
            floors: (host.gpu && !loaded.no_devices && loaded.config.switch(&keys::HWACCEL))
                .then_some(&floor_note),
        },
        &settings.trust,
        &gate,
    );
    #[cfg(not(feature = "filters"))]
    let (vtlooks, vtlook_notes) = vtlook_findings(
        top_vtlook,
        path,
        &heads.vtlooks,
        &vtium_settings::vtlook::folders(),
        &settings.trust,
        &gate,
    );
    // each color scheme a start would read, read as the start reads it
    let top_palette = loaded
        .config
        .text(&keys::PALETTE)
        .zip(loaded.config.origin(&keys::PALETTE))
        .filter(|(_, origin)| !(heads.refused && matches!(origin, Origin::File { .. })))
        .map(|(name, origin)| (name, origin.to_string()));
    // the pointer file a start would read, read as the start reads it
    let top_pointer = loaded
        .config
        .text(&keys::POINTER_THEME)
        .zip(loaded.config.origin(&keys::POINTER_THEME))
        .filter(|(_, origin)| !(heads.refused && matches!(origin, Origin::File { .. })))
        .map(|(value, origin)| (value, origin.to_string()));
    let pointers = pointer_findings(top_pointer, path, &heads.pointers, &gate);
    let folders = palettes::folders(&loaded.config);
    let folders: Vec<&Path> = folders.iter().map(PathBuf::as_path).collect();
    let (schemes, scheme_notes) = palette_findings(
        top_palette,
        path,
        &heads.palettes,
        &folders,
        &loaded.draft_palettes,
        &gate,
    );
    let stderr: Vec<String> = stderr
        .into_iter()
        .chain(not_found)
        .chain(refused)
        .chain(layers)
        .chain(needs.warnings)
        .chain(vtlooks)
        .chain(schemes)
        .chain(pointers)
        .chain(batch_counted)
        .collect();
    let problems = stderr.len().saturating_add(heads.counted.len());
    let status = match problems {
        0 => 0,
        _ if problems == missing_fonts => vtium_settings::CHECK_MISSING_FONTS,
        _ => 1,
    };
    Outcome {
        stderr: stderr.into_iter().chain(heads.counted).collect(),
        stdout: batch_notes
            .into_iter()
            .chain(renamed)
            .chain(notes(&loaded.config))
            .chain(root_refuses)
            .chain(partial)
            .chain(rules)
            .chain(needs.notes)
            .chain(heads.notes)
            .chain(scheme_notes)
            .chain(vtlook_notes)
            .chain(changed)
            .collect(),
        status,
    }
}

/// The warning when `reader`, the account of vtium's drawing process,
/// cannot read the vtium.conf that `loaded` checks on the machine `host`:
/// the installed file, judged with each folder above it, or a candidate,
/// judged by its own owner, group and mode.
///
/// References:
/// - ADR-1400 D4, "vtium.conf under the split": check-config warns when
///   the drawer's account cannot read vtium.conf.
#[cfg(feature = "split")]
pub fn unreadable(loaded: &Loaded, host: &Host, reader: &Reader) -> Option<String> {
    let path = loaded.candidate.as_deref().unwrap_or(&host.conf_file);
    let candidate = loaded.candidate.is_some() && !same_file(path, &host.conf_file);
    drawer::finding(path, !candidate, reader)
}

/// Adds [`unreadable`]'s warning to `out`, the outcome of `loaded` on
/// `host`, as a line on standard error that makes the status 1. The help
/// and a machine without the account `drawer` get none.
#[cfg(feature = "split")]
pub fn warn_unreadable(out: &mut Outcome, loaded: &Loaded, host: &Host, drawer: Option<&Reader>) {
    if loaded.config.switch(&keys::HELP) {
        return;
    }
    if let Some(line) = drawer.and_then(|reader| unreadable(loaded, host, reader)) {
        out.stderr.push(line);
        out.status = 1;
    }
}

/// The checker and the font helper must see the same active files, even
/// before the draft reaches disk.
fn check_resources(
    loaded: &Loaded,
    host: &Host,
) -> (batch::Read, Result<helper::Launcher, String>) {
    let batch = check_batch(host, &loaded.draft_active);
    let launcher = helper::Launcher::for_batch(&loaded.config, &batch.batch);
    (batch, launcher)
}

/// The subcommand as the binary runs it on the machine's own files: it
/// prints [`outcome`] and returns the exit status. It asks the glyph
/// helper which of the locale's everyday letters each look's font set
/// covers, and which fonts each font set lacks, waiting by `clock`.
/// `sessions` says whether a start on this machine runs a session process
/// for each console, which the binary finds from the kernel and the
/// accounts. In a build with `split`, it also warns when `drawer`, the
/// account of vtium's drawing process, cannot read vtium.conf
/// (`unreadable`); `drawer` is `None` on a machine without the account,
/// where vtium runs as one process.
pub fn main(
    loaded: &Loaded,
    clock: &dyn Fn() -> std::time::Instant,
    sessions: Sessions,
    #[cfg(feature = "split")] drawer: Option<Reader>,
) -> u8 {
    if loaded.config.switch(&keys::HELP) {
        eprintln!("{HELP}");
        return 0;
    }
    let env: Vec<_> = std::env::vars_os().collect();
    let locale = crate::app::locale(&env);
    let host = Host {
        sessions,
        ..Host::system(&loaded.config)
    };
    let (batch, launcher) = check_resources(loaded, &host);
    let helpers = Helpers {
        launcher: launcher.map(|l| l.with_locale(&locale)),
        clock,
        started: RefCell::default(),
    };
    let ask = |frit: &helper::FritText, letters: &[u32]| {
        helpers.ask(frit, |helper, wait| helper.coverage(letters, wait, clock))
    };
    let squeeze = Squeeze {
        locale: &locale,
        ask: &ask,
    };
    let ask_sources =
        |frit: &helper::FritText| helpers.ask(frit, |helper, wait| helper.sources(wait, clock));
    let sources = FontSources { ask: &ask_sources };
    let ask_cell = |frit: &helper::FritText, height: u32| {
        helpers.ask(
            frit,
            |helper, wait| Ok(helper.own_cell(height, wait, clock)),
        )
    };
    let cells = Cells {
        starts: helpers.launcher.is_ok(),
        ask: &ask_cell,
    };
    let out = outcome_with(
        loaded,
        &host,
        batch,
        Some(squeeze),
        Some(sources),
        Some(cells),
    );
    #[cfg(feature = "split")]
    let out = {
        let mut out = out;
        warn_unreadable(&mut out, loaded, &host, drawer.as_ref());
        out
    };
    for line in &out.stderr {
        eprintln!("{line}");
    }
    for line in &out.stdout {
        println!("{line}");
    }
    out.status
}

#[cfg(test)]
mod lists_tests;
#[cfg(test)]
mod palettes_tests;
#[cfg(test)]
mod stack_tests;
#[cfg(test)]
mod tests;
