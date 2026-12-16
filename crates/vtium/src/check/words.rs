//! What `vtium check-config` says: its help, and the lines of its report
//! that it writes itself, on the configuration's top level, the font
//! sets and fonts the looks name, the font helper and the image helper,
//! the displays and keyboards each head reaches, the VTs vtium is enabled
//! on, the active resources, the notes on each key whose value a
//! candidate vtium.conf changes from the installed file, and the notes on
//! each vtlook's frame rate measured on the machine's GPU and on each
//! animated vtlook. vtium-config's Problems list shows the same lines.
//! The errors of vtium.conf's sections come from vtium-settings' words,
//! and so do the lines on the fonts a font set needs, which
//! `vtium config fonts` prints too.
//!
//! References:
//! - ADR-1401 D7, D12; ADR-1403 D3: what check-config prints.
//! - ADR-1514 D1, D8: check-config's words live in the words.rs of its
//!   module, beside the code that shows them.

use std::fmt::{self, Display};

/// The note on the top-level key `key`, whose value the candidate file
/// changes from the installed vtium.conf. `when` is the key's sentence on
/// when a reload applies a change, from the key table. It follows the
/// candidate's path and the line that sets the key.
pub fn changed(key: &str, when: &str) -> String {
    format!("{key} differs from the installed vtium.conf. {when}")
}

/// The note on the key `key` of the look `look`, whose value the
/// candidate file changes from the installed vtium.conf, with `when` as
/// [`changed`] has it.
pub fn changed_in_look(look: &str, key: &str, when: &str) -> String {
    format!("Look {look:?}: {key} differs from the installed vtium.conf. {when}")
}

/// The note on the key `key` of the head `head`, whose value the
/// candidate file changes from the installed vtium.conf, with `when` as
/// [`changed`] has it.
pub fn changed_in_head(head: &str, key: &str, when: &str) -> String {
    format!("Display group {head:?}: {key} differs from the installed vtium.conf. {when}")
}

/// The warning on `key`, `look-clock` or `look-min-fps`, set by a source
/// in a build of vtium without the GPU path or frame filters, which never
/// draws a vtlook's spatial filters on the GPU.
#[cfg(not(all(feature = "gpu", feature = "filters")))]
pub fn needs_gpu_filters(key: &str) -> String {
    format!("{key} needs a build with GPU support and frame filters, so vtium ignores {key}")
}

/// The note on the vtlook `look` whose filters meet their frame-rate
/// floor on the machine's GPU: `fps` the rate check-config measured, at
/// `size` such as `1920x1080`, on the GPU `gpu`, against the floor
/// `needs`, a number or [`REFRESH_FLOOR`].
#[cfg(all(feature = "gpu", feature = "filters"))]
pub fn floor_met(look: &str, fps: &str, size: &str, gpu: &str, needs: &str) -> String {
    format!(
        "vtlook {look}: check-config measured {fps} fps at {size} on {gpu}. The floor is {needs}, so a 60 Hz display of that size draws the vtlook."
    )
}

/// The note on the vtlook `look` whose filters miss their frame-rate
/// floor on the machine's GPU, with the measure as [`floor_met`] has it.
#[cfg(all(feature = "gpu", feature = "filters"))]
pub fn floor_missed(look: &str, fps: &str, size: &str, gpu: &str, needs: &str) -> String {
    format!(
        "vtlook {look}: check-config measured {fps} fps at {size} on {gpu}, below the floor of {needs}. A 60 Hz display of that size draws the built-in vtlook instead."
    )
}

/// The note on the vtlook `look` whose run on the GPU `gpu` failed, for
/// the reason `why`.
#[cfg(all(feature = "gpu", feature = "filters"))]
pub fn floor_failed(look: &str, gpu: &str, why: &str) -> String {
    format!(
        "vtlook {look}: check-config cannot measure the frame rate of this vtlook on {gpu}: {why}."
    )
}

/// The note when check-config opens no GPU to measure the vtlooks on,
/// for the reason `why`.
#[cfg(all(feature = "gpu", feature = "filters"))]
pub fn floor_unmeasured(why: &str) -> String {
    format!(
        "check-config cannot open a GPU ({why}), so check-config measures the frame rate of no vtlook."
    )
}

/// Why check-config opens no GPU: the folder `dir` holds no render node.
#[cfg(all(feature = "gpu", feature = "filters"))]
pub fn no_render_node(dir: &str) -> String {
    format!("{dir} holds no render node")
}

/// The frame-rate floor of a 60 Hz display under `refresh`, as a note on a
/// vtlook's measure names it.
#[cfg(all(feature = "gpu", feature = "filters"))]
pub const REFRESH_FLOOR: &str = "60 (refresh)";

/// The note on the vtlook `look`, whose spatial filters animate it on the
/// GPU path: `reads` says what each such filter reads, as one or more of
/// [`reads_time`] and [`reads_frame_before`] joined into one clause. It
/// says what the animation costs and which keys limit it.
#[cfg(feature = "filters")]
pub fn animated(look: &str, reads: &str) -> String {
    format!(
        "vtlook {look} is animated: {reads}. On the GPU path, a display that shows this vtlook redraws at each refresh. Each redraw costs power. look-clock limits or stops the redraws. dpms-timeout stops the redraws while the displays are blank."
    )
}

/// What the spatial filter `filter` of an animated vtlook reads, when it
/// reads the time, in [`animated`]'s note.
#[cfg(feature = "filters")]
pub fn reads_time(filter: &str) -> String {
    format!("the filter {filter} reads the time")
}

/// What the spatial filter `filter` of an animated vtlook reads, when it
/// reads its previous frame, in [`animated`]'s note: the afterglow, and
/// the memory it holds.
#[cfg(feature = "filters")]
pub fn reads_frame_before(filter: &str) -> String {
    format!(
        "the filter {filter} draws an afterglow from the previous frame, and vtium keeps that frame in two textures the size of each display"
    )
}

/// `vtium check-config --help`: the subcommand's usage and what it
/// checks, one line of the screen to each item, an empty item between
/// paragraphs. `vtium --help check-config` shows it too.
pub const HELP: [&str; 75] = [
    "Usage: vtium check-config [OPTION]... [--no-devices]",
    "       [--with-frit FILE]... [--without-frit NAME]...",
    "       [--with-palette FILE]... [--without-palette NAME]...",
    "       [--with-active PATH]... [FILE]",
    "",
    "Checks vtium's configuration and applies nothing. check-config reads",
    "/etc/vtium/vtium.conf and the other options, as vtium reads them at",
    "start. With --configdir, check-config reads the vtium.conf in that",
    "folder. With FILE, check-config reads FILE, so you can check a file",
    "before you install it.",
    "",
    "check-config checks the whole file: the settings at the top, and the",
    "[look], [display-group] and [rules] sections. For each error,",
    "check-config prints the error and what vtium would skip because of it.",
    "check-config also prints each warning, such as a rule that never",
    "matches, a display group with too many consoles, or a look whose font",
    "set is missing.",
    "",
    "check-config also checks that at least one connected display reaches a",
    "display group that a keyboard reaches. If none does, check-config says",
    "what is missing. With no connected display or keyboard, or with",
    "--no-devices, check-config checks the rules alone and says so.",
    "",
    "--with-frit FILE counts the font set file FILE, named NAME.vtfrit, as",
    "the installed font set NAME. --without-frit NAME counts the font set",
    "NAME as not installed. vtium-config passes these options for the font",
    "sets that a draft adds, replaces and removes. Then a look that uses a",
    "new font set of the draft gets no warning.",
    "",
    "--with-palette FILE counts the color scheme file FILE, named",
    "NAME.palette, as the active color scheme NAME in /etc/vtium/palettes.",
    "--without-palette NAME counts the color scheme NAME as removed from",
    "that folder. vtium-config passes these options for the color schemes",
    "that a draft adds, replaces and removes. Then a look that uses a new",
    "color scheme of the draft gets no warning.",
    "",
    "--with-active PATH counts the resource at PATH as active, as if",
    "/etc/vtium/batch.conf listed it. vtium-config passes this option for",
    "each font, color scheme, effect or pointer theme that a draft",
    "activates. Then check-config checks a look whose shader the draft",
    "activates as the look will draw.",
    "",
    "When --configdir DIR names a folder other than /etc/vtium,",
    "check-config reads the color schemes from DIR/palettes, then from the",
    "package's folder. Tests use such a folder. check-config reads the list",
    "of active fonts, color schemes, effects and pointer themes from",
    "DIR/batch.conf. vtium-config installs these files in such a folder, so",
    "the check reads what an earlier install wrote. --with-palette and",
    "--without-palette then act on DIR/palettes.",
    "",
    "check-config exits 0 when it finds no error or warning. check-config",
    "exits 6 when the only warnings are fonts that a font set needs and this",
    "machine lacks: a font that is not installed, or a font that lacks a",
    "character that the font set checks for. vtium-config installs such a",
    "file anyway, because vtium draws the font set without those fonts. Any",
    "other error or warning makes check-config exit 1.",
    "",
    "check-config prints notes on standard output, and notes do not change",
    "the exit status. A note can be about a weak match, a rule that needs",
    "udev, a display group that no rule uses, or a device that the rules do",
    "not place. A note can also be about a display group whose VTs have no",
    "vtium enabled, or a font helper that vtium would refuse. Other notes are",
    "about a look whose font set has no glyph for letters of the system's",
    "language, or a font set whose CJK layer has no unifont layer after it.",
    "vtium draws such letters as hollow boxes. The notes end with what vtium",
    "would do with the file at start, and the policy of the file.",
    "",
    "check-config only reads. check-config reads vtium.conf, the font set",
    "that font-name names, and the owner and mode of the font helper.",
    "check-config also reads the vtium and vtium-session accounts, the",
    "kernel's landlock version, the devices from /sys and /run/udev/data,",
    "and systemd's unit links under /etc/systemd. check-config starts the",
    "font helper to ask which letters of the language a look's font set",
    "has, and the font helper reads the installed fonts. check-config opens",
    "nothing under /dev and changes nothing.",
];

/// The frit `font-name` names, at `path`, that vtium does not read,
/// and why, `reason` ([`crate::font::frit_text`]).
pub fn frit_unreadable(name: &str, path: &std::path::Path, reason: &str) -> String {
    let refusal = crate::font::refusal(name, path, reason);
    format!("{refusal} vtium uses its built-in font instead.")
}

/// Where a `font-name` is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontNameSet<'a> {
    /// At vtium.conf's top level.
    TopLevel,
    /// As `--font-name` on the command line.
    CommandLine,
    /// In the `[look NAME]` section of this name.
    Look(&'a str),
}

/// Which package installs a font set of vtium's catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetPackage {
    /// Every vtium console package.
    Console,
    /// The vtium-fonts package.
    Fonts,
    /// None: the font set is not one of the catalog's.
    None,
}

/// The sentence that names the font set `set`, whose name differs
/// from the name a `font-name` gives only in case, and tells the
/// person to correct the name to it, since font set names match
/// case-sensitively (ADR-1200 D1).
pub fn other_case(set: &str) -> String {
    format!(
        "The font set {set:?} differs from that name only in case. Font set names are case-sensitive. Correct the name to {set:?}."
    )
}

/// A `font-name`, set where `set` says, whose value `name` gives no
/// font vtium loads: no font set in the frits' directory `frits`, no
/// kbd console font in the folders `kbd`, and no built-in font. It
/// names the places vtium looked, and what to do: correct the name to
/// `other_case`, the font set whose name differs from `name` only in
/// case, where there is one ([`other_case`]); else install `package`
/// for a font set of the catalog, or else correct the name or install
/// the font set.
pub fn font_not_found(
    set: FontNameSet<'_>,
    name: &str,
    frits: &std::path::Path,
    kbd: &[std::path::PathBuf],
    package: SetPackage,
    other_case: Option<&str>,
) -> String {
    let what = match set {
        FontNameSet::TopLevel => format!(
            "vtium.conf's top-level `font-name` names the font {name:?}. This machine has no font of that name, so vtium draws its built-in font."
        ),
        FontNameSet::CommandLine => format!(
            "`--font-name` on the command line names the font {name:?}. This machine has no font of that name, so vtium draws its built-in font."
        ),
        FontNameSet::Look(look) => format!(
            "Look {look:?} uses the font {name:?}. This machine has no font of that name, so vtium draws that look in its built-in font."
        ),
    };
    let folders: Vec<String> = kbd.iter().map(|p| crate::font::quoted(p)).collect();
    let folder = crate::font::quoted(frits);
    let stem = name.escape_debug();
    let file = format!("\"{stem}.vtfrit\"");
    let looked = match folders.as_slice() {
        [] => format!(
            "vtium looked for the font set file {file} in {folder} and in its category folders."
        ),
        folders => {
            let folders = crate::notice::words::listed(folders);
            format!(
                "vtium looked for the font set file {file} in {folder} and in its category folders. vtium also looked for a kbd console font named {name:?} in {folders}."
            )
        }
    };
    let fix = match (other_case, package) {
        (Some(stem), _) => self::other_case(stem),
        (None, SetPackage::Fonts) => format!(
            "The font set {name:?} is part of vtium's catalog. Install the vtium-fonts package to add this font set."
        ),
        (None, SetPackage::Console) => format!(
            "Every vtium console package, such as vtium or vtium-minspec, installs the font set {name:?}. To put the font set back, install the vtium package of this machine again."
        ),
        (None, SetPackage::None) => {
            format!("Correct the name, or put the font set file {file} in {folder}.")
        }
    };
    format!("{what} {looked} {fix}")
}

/// `hwaccel` on in a build without the `gpu` feature (ADR-1303 D9).
pub const HWACCEL_NOT_IN_BUILD: &str =
    "hwaccel needs a build with GPU support, so vtium draws in software";

/// A key vtium takes and does not act on yet, set by a source.
pub fn not_built(key: &str) -> String {
    format!("This vtium does not act on {key} yet, so vtium ignores {key}")
}

/// The note when a source sets `mode`, which turns `use-original-mode`
/// off, since vtium then sets the mode it names.
pub const MODE_OVER_ORIGINAL: &str = "mode is set, so use-original-mode is off";

/// `key-power-off` is bound and PID 1 neither catches nor blocks the
/// power-off `signal`.
pub fn power_off_not_taken(signal: i32) -> String {
    format!(
        "the key-power-off key will not work. The init system (PID 1) neither handles nor blocks SIGRTMIN+4 (signal {signal}, from SigCgt and SigBlk in /proc/1/status). Unbind the key, or use an init system that powers off on that signal, such as systemd or sysvinit."
    )
}

/// `key-power-off` is bound and `/proc/1/status` could not be read,
/// the system saying `system_error`.
pub fn power_off_status_unreadable(signal: i32, system_error: impl Display) -> String {
    format!(
        "the key-power-off key may not work. vtium cannot tell whether the init system (PID 1) handles SIGRTMIN+4 (signal {signal}), because vtium cannot read /proc/1/status: {system_error}"
    )
}

/// `key-power-off` is bound and `/proc/1/status` has no `line` line,
/// `SigCgt` or `SigBlk`.
pub fn power_off_no_mask(signal: i32, line: &str) -> String {
    format!(
        "the key-power-off key may not work. vtium cannot tell whether the init system (PID 1) handles SIGRTMIN+4 (signal {signal}), because /proc/1/status has no {line} line"
    )
}

/// `key-power-off` is bound and the `line` line of `/proc/1/status`,
/// `SigCgt` or `SigBlk`, holds `mask`, which is not a hex mask.
pub fn power_off_bad_mask(signal: i32, line: &str, mask: &str) -> String {
    format!(
        "the key-power-off key may not work. vtium cannot tell whether the init system (PID 1) handles SIGRTMIN+4 (signal {signal}). The {line} line of /proc/1/status is not a hex mask: {mask:?}"
    )
}

/// The note on the density every display's fonts are sized at, when
/// `display-dpi` sets it to `dpi`.
pub fn display_dpi(dpi: u64) -> String {
    format!(
        "display-dpi={dpi}: every display uses {dpi} DPI for font sizes, whatever density the display reports"
    )
}

/// The note on the density every display's fonts are sized at, when
/// `display-dpi` is unset and each display's own report decides it.
pub const MEASURED_DENSITY: &str = "each display uses the density that it reports from its physical size for font sizes. A display that reports no size uses 96 DPI, with a warning. vtium logs the density of each display at start.";

/// The helper `font-helper` names is one vtium refuses, `why`, for the
/// account the check runs as; the start, which may run as another,
/// checks it again.
pub fn helper_refused(why: &str) -> String {
    format!(
        "font-helper: {why}. vtium would use its built-in font. vtium checks the font helper again at start, for the account that vtium runs as."
    )
}

/// The helper `font-helper` names is one a start as root refuses,
/// `why`, though the account the check runs as takes it.
pub fn helper_refused_as_root(why: &str) -> String {
    format!(
        "font-helper: vtium refuses this font helper when vtium runs as root: {why}. vtium as root would then use its built-in font."
    )
}

/// The frit `font-name` names, at `path`, is one a start as root does
/// not read, `reason`, though the account the check runs as reads it.
pub fn frit_refused_as_root(name: &str, path: &std::path::Path, reason: &str) -> String {
    let path = crate::font::quoted(path);
    format!(
        "When vtium runs as root, vtium uses its built-in font. vtium as root does not read the font set {name} from {path}, because {reason}"
    )
}

/// A look whose `font-name` names a frit, at `path`, that vtium does
/// not read for the account the check runs as, `reason`.
pub fn look_frit_unreadable(
    look: &str,
    name: &str,
    path: &std::path::Path,
    reason: &str,
) -> String {
    let path = crate::font::quoted(path);
    format!(
        "Look {look:?}: vtium draws this look in its built-in font. vtium does not read the font set {name} from {path}, because {reason}"
    )
}

/// A look whose font set, `frit`, leaves `left` of the everyday letters
/// of the system locale's language, written in `script`, to the built-in
/// font, which lacks them and draws each as a hollow box (ADR-1204 D1),
/// and an installed font that covers them, `font`, when one does.
pub fn squeezed_script(
    look: &str,
    set: &str,
    (script, left): (&str, usize),
    font: Option<&str>,
) -> String {
    let letters = if left == 1 { "letter" } else { "letters" };
    let fix = match font {
        Some(font) => format!(
            "The installed font {font} has these letters. Add {font} to the font set with a source=font:{font} line."
        ),
        None => "No installed font has these letters. Install a font for this language, and add the font to the font set.".to_owned(),
    };
    format!(
        "Look {look:?}: the font set {set} has no glyph for {left} {letters} that the system's language writes in the {script} script. vtium's built-in font also lacks these letters, so vtium draws each one as a hollow box. {fix}"
    )
}

/// Whose font set a note on a partial stack is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StackOf<'a> {
    /// The font set that the top level's `font-name` names.
    TopLevel,
    /// The font set of the look of this name.
    Look(&'a str),
}

/// The note on the font set `set`, of `of`, whose stack names the CJK
/// layers `partial`, in its order, with no `unifont` layer after them, so
/// that Han, kana and Hangul draw as hollow boxes wherever those layers
/// cannot draw them. A partial stack is a choice, not a fault, so the
/// note says what completes it and that vtium still draws. vtium-config's
/// Looks tab says the same of such a look.
///
/// References:
/// - ADR-1204 D16, "Looks people write": the note names the CJK layer and
///   says that adding the `unifont` layer after it completes the stack.
pub fn partial_stack(of: StackOf<'_>, set: &str, partial: &[&str]) -> String {
    let named: Vec<String> = partial.iter().map(|&l| l.to_owned()).collect();
    let layers = crate::notice::words::listed(&named);
    let last = partial.last().copied().unwrap_or_default();
    let layer = match partial {
        [_] => "layer",
        _ => "layers",
    };
    let (whose, draws) = match of {
        StackOf::TopLevel => (format!("The font set {set}"), "the font set"),
        StackOf::Look(look) => (format!("Look {look:?}: the font set {set}"), "the look"),
    };
    format!(
        "{whose} names the {layer} {layers} and no unifont layer after {last}. Han, kana and Hangul then draw as hollow boxes where {layers} cannot draw them. Add the layer unifont after {last} to complete the font set. vtium still draws {draws}."
    )
}

/// A look whose `font-name` names a frit, at `path`, that a start as
/// root does not read, `reason`, though the account the check runs as
/// reads it.
pub fn look_frit_refused_as_root(
    look: &str,
    name: &str,
    path: &std::path::Path,
    reason: &str,
) -> String {
    let path = crate::font::quoted(path);
    format!(
        "Look {look:?}: when vtium runs as root, vtium draws this look in its built-in font. vtium as root does not read the font set {name} from {path}, because {reason}"
    )
}

/// The helper `image-helper` names is one vtium refuses, `why`, for
/// the account the check runs as; the start, which may run as
/// another, checks it again.
#[cfg(feature = "images")]
pub fn image_helper_refused(why: &str) -> String {
    format!(
        "image-helper: {why}. vtium would refuse PNG and zlib images, and images sent as files or in shared memory. vtium checks the image helper again at start, for the account that vtium runs as."
    )
}

/// The helper `image-helper` names is one a start as root refuses,
/// `why`, though the account the check runs as takes it.
#[cfg(feature = "images")]
pub fn image_helper_refused_as_root(why: &str) -> String {
    format!(
        "image-helper: vtium refuses this image helper when vtium runs as root: {why}. vtium as root would then refuse PNG and zlib images, and images sent as files or in shared memory."
    )
}

/// `helper-sandbox=off`, and what turning the helpers' sandbox off
/// gives up.
///
/// References:
/// - ADR-1200 D15, "What turning it off gives up".
pub const HELPER_SANDBOX_OFF: &str = "helper-sandbox: the sandbox is off. The font helper and the image helper run without their seccomp filters and landlock domains. A font or an image that takes control of a helper can then open network connections. Such a font or image can also change any file that the account of that helper can change. The font or image can also signal and trace the other processes of that account. Turn the sandbox off only when vtium runs inside another sandbox whose kernel refuses the filters of the helpers.";

/// A folder of `font-paths` that does not exist (ADR-1200 D25).
pub fn font_path_missing(dir: &str) -> String {
    format!("font-paths: {dir:?} does not exist, so vtium finds no fonts there")
}

/// A folder of `font-paths` whose fonts can never be active, because
/// the folder fails the trust rule, `why`, a sentence that follows
/// "because" and ends in a full stop. The note says how such a font
/// reaches the console instead: vtium-config installs it as a system
/// font.
///
/// References:
/// - ADR-1205 D4: a font draws only from a folder that passes the trust rule.
/// - ADR-1205 D5: a user's font reaches the console by its install as a system font.
pub fn font_path_untrusted(dir: &str, why: &str) -> String {
    format!(
        "font-paths: vtium draws no font from {dir:?}, because {why} vtium uses a font only from folders that root owns and only root can change. vtium-config lists the fonts in this folder, but cannot activate them. To use one of these fonts on the console, install the font as a system font. Press [Enter] on the font in vtium-config's Fonts tab, or run `vtium config fonts --install-system FILE`."
    )
}

/// The reason for [`font_path_untrusted`] when the folder `path`, or a
/// folder above it, belongs to user `uid`, as a user's own font folder
/// does. It names the owner and, unlike the trust rule's own reason,
/// no `chown`, since handing a user's folder to root is not the way to
/// use its fonts.
pub fn font_path_owner(path: impl Display, uid: u32) -> String {
    format!("{path} belongs to user {uid}, not to root.")
}

/// A folder of `font-paths` that other accounts cannot read and
/// search (ADR-1200 D25).
pub fn font_path_private(dir: &str) -> String {
    format!(
        "font-paths: other users cannot read {dir:?}. Before a login, the font helper runs as nobody and cannot use the fonts in this folder. The fonts appear only after a login."
    )
}

/// The looks `names` of a file with no head, which no head uses, or
/// `None` when there are none. A `[look default]` section is not among
/// them, since the head such a file runs draws `default`.
pub fn looks_unused(names: &[&str]) -> Option<String> {
    let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    let first = names.first()?;
    let listed = match quoted.as_slice() {
        [one] => format!("the look {one}"),
        [rest @ .., last] => {
            let rest = rest.join(", ");
            format!("the looks {rest} and {last}")
        }
        [] => return None,
    };
    Some(format!(
        "No display shows {listed}, because this file has no display group. A `[display-group NAME]` section names the look that it uses, as in `look = {first}`."
    ))
}

/// The warning on a file whose `heads` heads under the closed policy can
/// serve stations, several people at once on one machine, each at their
/// own display and keyboard, on a vtium that runs no session process for
/// each console, for the reason `why`, one of [`SESSIONS_NOT_BUILT`],
/// [`sessions_no_account`] and [`SESSIONS_BELOW_FLOOR`].
pub fn stations_share(heads: usize, why: &str) -> String {
    format!(
        "This file sets up stations. Under the closed policy, its {heads} display groups let several people use one machine at once, each at their own display and keyboard. One process of this vtium reads the terminal output of every station and holds the terminals of every station. A program that takes control of that process reaches every station. vtium still starts with this file and runs its stations. This vtium runs no separate session process for each console, because {why}"
    )
}

/// Why vtium runs no session process for each console, in
/// [`stations_share`]: the build leaves them out.
pub const SESSIONS_NOT_BUILT: &str =
    "this build of vtium leaves out the feature session-processes, which vtium's packages include.";

/// Why vtium runs no session process for each console, in
/// [`stations_share`]: the account `account`, which vtium runs a part of
/// itself as, does not exist.
pub fn sessions_no_account(account: &str) -> String {
    format!(
        "the account {account} does not exist. vtium's packages create this account, and vtium runs a part of itself as {account}."
    )
}

/// Why vtium runs no session process for each console, in
/// [`stations_share`]: the kernel lacks the sandboxing that the session
/// processes need.
pub const SESSIONS_BELOW_FLOOR: &str = "this kernel lacks landlock version 6, which the session processes need for their sandbox. Linux 6.12 and later have landlock version 6.";

/// A candidate vtium.conf that is not there.
pub const NO_SUCH_FILE: &str = "does not exist";

/// A candidate vtium.conf that the account check-config runs as may not
/// read, after the file's path.
pub const ROOT_ONLY: &str = "permission denied: only root can check this file";

/// A vtium.conf with no section and no policy line: a kmscon.conf,
/// whose keys apply and for which vtium runs its compiled-in flow
/// (ADR-1403 D3).
pub const NO_FLOW: &str = "This file has no sections and no policy line. vtium uses the settings of this file with the built-in looks, display groups and rules, and shows no notice.";

/// A candidate vtium.conf owned by `uid`, not root: the start trusts it
/// once it is installed.
pub fn candidate_owner(path: impl Display, uid: u32) -> String {
    format!(
        "{path} belongs to user {uid}, not to root. A check can read such a file. vtium reads the file after the install, when root owns the file and only root can change it."
    )
}

/// A candidate vtium.conf its group or others may change, in `mode`:
/// the start trusts it once it is installed.
pub fn candidate_writable(path: impl Display, mode: u32) -> String {
    format!(
        "Other users can change {path} (mode {mode:o}). A check can read such a file. vtium reads the file after the install, when root owns the file and only root can change it."
    )
}

/// The line after the warnings a check keeps, which counts the `n` more
/// warnings it found and did not keep.
pub fn more_warnings(n: usize) -> String {
    format!("More warnings: {n}")
}

/// The line after the notes a check keeps, which counts the `n` more
/// notes it found and did not keep.
pub fn more_notes(n: usize) -> String {
    format!("More notes: {n}")
}

/// A rule matching on `key`, which only a udev daemon gives.
pub fn no_udev(key: impl Display) -> String {
    format!("`{key}:` matches nothing, because udev is not running")
}

/// A head whose `vt` names only `vts`, none of which vtium is
/// enabled on, so no vtium runs it (ADR-1401 D3): the VT to enable,
/// the first the head names, and the command that enables vtium there.
pub fn vtium_not_enabled(head: &str, vts: &[u16], mode: crate::console::Mode) -> String {
    let first = vts.first().copied().unwrap_or_default();
    let enable = crate::notice::words::enable_command(first, mode);
    match vts {
        [_] => format!(
            "No display shows display group {head}. Display group {head} runs only on VT {first}, and vtium is not enabled on VT {first}. To enable vtium on VT {first}, run {enable}."
        ),
        _ => {
            let each: Vec<String> = vts.iter().map(u16::to_string).collect();
            let vts = crate::notice::words::listed(&each);
            format!(
                "No display shows display group {head}. Display group {head} runs only on VTs {vts}, and vtium is enabled on none of them. To enable vtium on VT {first}, run {enable}."
            )
        }
    }
}

/// The VTs a head names were not checked against the VTs vtium is
/// enabled on, because `--no-devices` checks the file alone.
pub const VTS_UNCHECKED_FILE_ALONE: &str = "vtium check-config did not check whether vtium is enabled on the VTs of the display groups. --no-devices checks the file alone.";

/// The VTs a head names were not checked, because no systemd links
/// say where vtium is enabled.
pub const VTS_UNCHECKED_NO_SYSTEMD: &str = "vtium check-config did not check whether vtium is enabled on the VTs of the display groups. This machine did not start with systemd, whose links say where vtium is enabled.";

/// A rule using `connector-path:`, which vtium matches when it finds
/// the display and check-config cannot check against the displays
/// present.
pub fn unchecked_connector_path() -> String {
    format!(
        "check-config does not check `{token}` against the connected displays, because check-config does not open the graphics card. vtium matches `{token}` when vtium finds the display.",
        token = "connector-path:",
    )
}

/// A device that reports no name, path or connector.
pub const UNNAMED_DEVICE: &str = "a device with no name";

/// A rule that matches none of the devices connected now, on the rule's
/// line.
pub const MATCHES_NOTHING: &str = "the rule matches no connected device";

/// The head `head` gets mice and no keyboard, because the rules send
/// every keyboard to other heads, so nobody can type on it.
pub fn pointers_only(head: &str) -> String {
    format!(
        "display group {head} has mice but no keyboard: every keyboard goes to another display group"
    )
}

/// The rules send every connected keyboard to `ignore`, so nobody can
/// type on any head.
pub const EVERY_KEYBOARD_IGNORED: &str = "vtium ignores every keyboard";

/// The head `head`'s only keyboard is the one `device`, as it reports
/// itself.
pub fn one_keyboard(head: &str, device: &str) -> String {
    format!("display group {head} has only one keyboard, {device}")
}

/// Who draws a vtlook that vtium.conf's top level names, in check-config's
/// lines on that vtlook: the heads whose look names no vtlook. It opens a
/// sentence.
pub const TOP_HEADS: &str = "Display groups whose look names no vtlook of its own";

/// Who draws a color scheme that vtium.conf's top level names, in
/// check-config's lines on that color scheme: the heads whose look names
/// no color scheme. It opens a sentence.
pub const TOP_SCHEME_HEADS: &str = "Display groups whose look names no color scheme of its own";

/// What the heads draw in place of a color scheme that vtium.conf's top
/// level names and that fails, at the end of check-config's line on it.
pub const TOP_INSTEAD: &str = "draw the color scheme legacy instead";

/// What the heads draw in place of a color scheme that a look names and
/// that fails, at the end of check-config's line on it.
pub const LOOK_INSTEAD: &str = "draw the color scheme of vtium.conf's top level instead, or legacy if that color scheme also fails";

/// Why check-config cannot ask the font helper about a font set's fonts:
/// the font helper it started for that font set is gone, in the line that
/// says the font set's fonts were not checked.
pub const HELPER_NOT_STARTED: &str = "the font helper did not start";

/// The error on the installed vtium.conf `f` when the drawing process,
/// which runs as the account `name`, cannot search the folder `folder` on
/// the way to it, whose mode is `mode`: the console starts without the
/// file's settings, and the line gives the command that opens the folder.
#[cfg(feature = "split")]
pub fn drawer_folder_closed(
    f: impl fmt::Display,
    name: impl fmt::Display,
    folder: impl fmt::Display,
    mode: impl fmt::Octal,
) -> String {
    format!(
        "{f}: vtium's drawing process cannot read this file, so vtium starts without the settings of this file. The drawing process runs as the account {name}. The folder {folder} has mode {mode:04o}, and that mode does not let the account open the files in the folder. Run `chmod 755 {folder}` to let every account open them."
    )
}

/// The error on the installed vtium.conf `f` when the drawing process,
/// which runs as the account `name`, may not read it, whose mode is
/// `mode`: the console starts without the file's settings, and the line
/// gives the command that lets every account read it.
#[cfg(feature = "split")]
pub fn drawer_file_closed(
    f: impl fmt::Display,
    name: impl fmt::Display,
    mode: impl fmt::Octal,
) -> String {
    format!(
        "{f}: vtium's drawing process cannot read this file, so vtium starts without the settings of this file. The drawing process runs as the account {name}, and the file's mode {mode:04o} does not let that account read the file. Run `chmod 644 {f}` to let every account read the file."
    )
}

/// The warning on a candidate vtium.conf `f` whose mode `mode` would not
/// let the drawing process, which runs as the account `name`, read it
/// once it is installed, and the mode to install it with.
#[cfg(feature = "split")]
pub fn drawer_candidate_closed(
    f: impl fmt::Display,
    name: impl fmt::Display,
    mode: impl fmt::Octal,
) -> String {
    format!(
        "{f}: after the install, vtium's drawing process could not read this file. The drawing process runs as the account {name}, and the file's mode {mode:04o} does not let that account read the file. Install the file with mode 644, so that every account can read the file."
    )
}

/// What starts a line on the login picture that the look `look` names,
/// in place of `login-image`, the top-level key.
#[cfg(feature = "images")]
pub fn look_named(look: impl fmt::Debug) -> String {
    format!("Look {look:?}")
}

/// The note on a login picture `path` that the account check-config runs
/// as may not read, after `what`, `login-image` or the look that names
/// it, with `its` as "the" or "its": vtium reads it as root at start.
#[cfg(feature = "images")]
pub fn login_picture_unreadable(
    what: impl fmt::Display,
    its: impl fmt::Display,
    path: impl fmt::Display,
) -> String {
    format!(
        "{what}: check-config cannot check {its} login picture {path}, because this account may not read the picture. vtium reads the picture as root."
    )
}

/// The warning on a login picture `path` that vtium cannot show, for the
/// reason `why`, after `what` and with `its` as
/// [`login_picture_unreadable`] has them: the login prompt starts without
/// it.
#[cfg(feature = "images")]
pub fn login_picture_unusable(
    what: impl fmt::Display,
    its: impl fmt::Display,
    path: impl fmt::Display,
    why: impl fmt::Display,
) -> String {
    format!(
        "{what}: vtium cannot show {its} login picture {path}, because {why}. vtium would start the login prompt without the picture."
    )
}

/// The error on the vtlook `name`, which has errors, on each line of
/// vtium.conf that names it: `heads`, [`TOP_HEADS`] or
/// [`heads_of_look`], draw the built-in vtlook in its place.
#[cfg(feature = "filters")]
pub fn vtlook_fails(name: impl fmt::Display, heads: impl fmt::Display) -> String {
    format!("The vtlook {name} has errors. {heads} draw the built-in vtlook instead.")
}

/// Who draws a vtlook or a color scheme that the look `look` names, in
/// check-config's lines on it. It opens a sentence.
pub fn heads_of_look(look: impl fmt::Display) -> String {
    format!("Display groups that use look {look}")
}

/// Why the CPU path draws a vtlook without a spatial filter, in a build
/// with GPU support: `hwaccel` is off, in [`spatial_needs_gpu`].
#[cfg(feature = "filters")]
pub const HWACCEL_OFF: &str = "hwaccel is off";

/// Why the CPU path draws a vtlook without a spatial filter, in a build
/// without GPU support, in [`spatial_needs_gpu`].
#[cfg(feature = "filters")]
pub const NO_GPU_BUILD: &str = "this build of vtium has no GPU support";

/// The note on the spatial filter `filter`, on the line `line` of the
/// vtlook file `file`, which the CPU path cannot draw, for the reason
/// `why`, [`HWACCEL_OFF`] or [`NO_GPU_BUILD`]: the heads draw the vtlook
/// without it.
#[cfg(feature = "filters")]
pub fn spatial_needs_gpu(
    file: impl fmt::Display,
    line: impl fmt::Display,
    filter: impl fmt::Display,
    why: impl fmt::Display,
) -> String {
    format!(
        "{file}:{line}: The spatial filter {filter} needs the GPU, and {why}. Display groups that use this vtlook draw the vtlook without that filter."
    )
}

/// The error on the vtlook `name` in a build of vtium without frame
/// filters, on each line of vtium.conf that names it: `heads`, as
/// `vtlook_fails` has them, draw the built-in vtlook in its place.
#[cfg(not(feature = "filters"))]
pub fn no_filters_build(heads: impl fmt::Display, name: impl fmt::Display) -> String {
    format!(
        "This build of vtium has no frame filters. {heads} draw the built-in vtlook in place of vtlook {name}."
    )
}

/// The warning on the pointer file `path`, an SVG picture, that vtium
/// treats as missing because the trust rule refuses it, `check`: vtium
/// draws its own pointer pictures.
pub fn pointer_file_refused(path: impl fmt::Display, check: impl fmt::Display) -> String {
    format!(
        "{path}: vtium draws its own pointer pictures in place of this pointer file. vtium treats the file as missing, because {check}"
    )
}

/// The warning on the file `file` of the pointer theme `theme`, which
/// vtium treats as missing because the trust rule refuses it, `check`:
/// vtium tries the shape's next file, or draws its own picture of it.
pub fn pointer_theme_file_refused(
    file: impl fmt::Display,
    theme: impl fmt::Display,
    check: impl fmt::Display,
) -> String {
    format!(
        "{file}: vtium tries the next file of the pointer theme {theme} for this shape, or draws its own picture of the shape. vtium treats this file as missing, because {check}"
    )
}

/// Why vtium ignores a color scheme's `config-file` or `theme` key, which
/// would name another file, in [`scheme_key_ignored`].
pub const SCHEME_KEY_FOLLOWS: &str =
    "vtium never follows a key that names another file, so a color scheme sets only colors";

/// Why vtium ignores another key of a color scheme that is not a color,
/// in [`scheme_key_ignored`].
pub const SCHEME_KEY_NOT_COLOR: &str = "vtium reads only colors from a color scheme";

/// The note on the key `key`, on the line `line` of the color scheme
/// file `file`, that the color scheme `name` sets and vtium ignores, for
/// the reason `why`.
pub fn scheme_key_ignored(
    file: impl fmt::Display,
    line: impl fmt::Display,
    name: impl fmt::Display,
    key: impl fmt::Display,
    why: impl fmt::Display,
) -> String {
    format!("{file}:{line}: vtium ignores the key {key} of the color scheme {name}: {why}.")
}

/// One more key that a color scheme sets and vtium ignores, past the
/// keys [`scheme_key_ignored`] names, in [`scheme_keys_ignored`].
pub const ONE_MORE_KEY: &str = "1 more key";

/// `n` more keys, two or more, that a color scheme sets and vtium
/// ignores, past the keys [`scheme_key_ignored`] names, in
/// [`scheme_keys_ignored`].
pub fn more_keys(n: impl fmt::Display) -> String {
    format!("{n} more keys")
}

/// The note on the color scheme `name` in the file `file` that counts the
/// `keys` it sets past those [`scheme_key_ignored`] names, which vtium
/// ignores too.
pub fn scheme_keys_ignored(
    file: impl fmt::Display,
    name: impl fmt::Display,
    keys: impl fmt::Display,
) -> String {
    format!("{file}: vtium also ignores {keys} of the color scheme {name}.")
}

/// The error on the color scheme `name` that no built-in scheme and no
/// file `name` and `suffix` in `folders` gives, on each line of
/// vtium.conf that names it: `heads`, as [`TOP_SCHEME_HEADS`] or
/// [`heads_of_look`] have them, draw what `instead` says,
/// [`TOP_INSTEAD`] or [`LOOK_INSTEAD`].
pub fn scheme_missing(
    name: impl fmt::Display,
    suffix: impl fmt::Display,
    folders: impl fmt::Display,
    heads: impl fmt::Display,
    instead: impl fmt::Display,
) -> String {
    format!(
        "The color scheme {name} does not exist. No built-in color scheme has that name, and there is no file {name}{suffix} in {folders}. {heads} {instead}."
    )
}

/// What check-config says of the color scheme `name` whose file is not
/// active, before [`scheme_fails`] says what the heads draw instead.
pub fn scheme_inactive(name: impl fmt::Display) -> String {
    format!("The color scheme {name} is not active")
}

/// What check-config says of the color scheme `name` whose file the
/// trust rule refuses, before [`scheme_fails`] says what the heads draw
/// instead.
pub fn scheme_refused(name: impl fmt::Display) -> String {
    format!("vtium treats the color scheme {name} as missing")
}

/// What check-config says of the color scheme `name` whose file has
/// errors, before [`scheme_fails`] says what the heads draw instead.
pub fn scheme_has_errors(name: impl fmt::Display) -> String {
    format!("The color scheme {name} has errors")
}

/// The error on a color scheme that fails, on each line of vtium.conf
/// that names it: `said`, [`scheme_inactive`], [`scheme_refused`] or
/// [`scheme_has_errors`], then `heads` and `instead` as
/// [`scheme_missing`] has them.
pub fn scheme_fails(
    said: impl fmt::Display,
    heads: impl fmt::Display,
    instead: impl fmt::Display,
) -> String {
    format!("{said}. {heads} {instead}.")
}

/// The warning, at `at`, the font set file and line, on the font file
/// `font` that a source names and that is not active, with how to
/// activate it: a font is active while the batch, `b`, lists its path.
pub fn font_file_inactive(
    at: impl fmt::Display,
    font: impl fmt::Display,
    b: impl fmt::Display,
) -> String {
    format!(
        "{at}: The font {font} is not active. vtium treats the font as missing and draws its characters from the next font in the font set. A font is active while {b} lists the path of the font file. To activate the font, press [Space] on it in vtium-config's Fonts tab, or run vtium-config activate with the path of the file. Then install the change."
    )
}

/// The warning, at `at`, the font set file and line, on the font file
/// `font` that a source names and that the trust rule refuses, `check`:
/// vtium draws its characters from the next font in the set.
pub fn font_file_refused(
    at: impl fmt::Display,
    font: impl fmt::Display,
    check: impl fmt::Display,
) -> String {
    format!(
        "{at}: vtium draws the characters of the font {font} from the next font in the font set. vtium treats {font} as missing, because {check}"
    )
}

/// The note on the font `family` that the font set `set` names by its
/// family, when several font files hold that family in the style vtium
/// draws, so the name could mean any of them: `took` is the file vtium
/// draws, and `others` the other files, in the order vtium searches them.
/// The note says how to name one file alone.
pub fn family_shared(set: &str, family: &str, took: &str, others: &[&str]) -> String {
    let n = others.len().saturating_add(1);
    let others = match others {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => {
            let rest = rest.join(", ");
            format!("{rest}, and {last}")
        }
    };
    format!(
        "Font set {set} names the font {family}, and {n} font files hold a font of that name. vtium draws {took}, not {others}. To draw one of the other files, write source=outline: and the path of that file in the font set."
    )
}

/// The note on the font `font` that the font set `set` needs, whose file
/// `path` is not active, with how to activate it: a font is active while
/// the batch, `b`, lists its path.
pub fn needed_font_inactive(
    set: impl fmt::Display,
    font: impl fmt::Display,
    path: impl fmt::Display,
    b: impl fmt::Display,
) -> String {
    format!(
        "Font set {set} needs the font {font}, and the font file {path} is not active. vtium treats the font as missing and draws its characters from the next font in the font set. A font is active while {b} lists the path of the font file. To activate the font, press [Space] on it in vtium-config's Fonts tab, or run vtium-config activate with the path of the file. Then install the change."
    )
}

/// The note on the font `font` that the font set `set` needs, whose file
/// `path` vtium treats as missing, `because` the trust rule refuses it:
/// vtium draws the font's characters from the next font in the set.
pub fn needed_font_refused(
    set: impl fmt::Display,
    font: impl fmt::Display,
    path: impl fmt::Display,
    because: impl fmt::Display,
) -> String {
    format!(
        "Font set {set} needs the font {font}. vtium draws the characters of {font} from the next font in the font set. vtium treats the file {path} as missing, because {because}"
    )
}
