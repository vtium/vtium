//! The catalog of what vtium shows a person on its own screen: every
//! notice (ADR-1401 D7, D8, D9), the on-screen display's full line (D5)
//! and the overlay row's lines for link hints, in one place, so they can be reviewed and reworded together, and
//! tier 2 and the specimens draw the same words the console shows. The head
//! file's own errors come from vtium-settings's catalog, `messages`.
//!
//! Each notice says what happened, then what the person reading it can do
//! next, in plain words. A key it names is built from the binding vtium
//! acts on, the one vtium.conf binds ([`Bindings::keys`]), never typed in.
//! A notice that would name a key vtium.conf leaves empty leaves the key
//! out.

pub mod penguin;

use std::fmt::Display;

use crate::grab::{Action, Bindings};
use crate::head::chord::HeadChord;

/// The start found no keyboard on the seat (ADR-1401 D8).
pub const NO_KEYBOARD: &str = "No keyboard found. Connect one to type.";

/// The anti-lockout guard sent every keyboard to the head named `to`
/// (ADR-1401 D9).
pub fn anti_lockout(to: &str) -> String {
    format!(
        "Every keyboard now types into {to}, because no keyboard reached a screen that is on. To send a keyboard elsewhere, change its rule in {}, then restart vtium or reboot.",
        vtium_settings::CONF_FILE
    )
}

/// The rescue key moved the keyboard at `device` to the active head `to`
/// (ADR-1401 D9).
pub fn rescue(device: impl Display, to: &str) -> String {
    format!(
        "Keyboard {device} now types into {to}, the active screen, until the next boot (the rescue key moved it). To keep it there, give it a rule in {}.",
        vtium_settings::CONF_FILE
    )
}

/// The words of `items` as a list: `a`, `a and b`, or `a, b, and c`.
fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// The terminal a display is configured for, on other VTs: its name and
/// the VTs it runs on.
pub struct Owner<'a> {
    pub head: &'a str,
    pub vts: &'a [u16],
}

/// What the display at `connector` shows on VT `vt` when no terminal of
/// this VT uses it and no rule sends it to `off` (the maintainer,
/// 2026-11-10: on every VT it runs on, vtium shows either a terminal or a
/// notice that says why there is none). `owner` is the terminal of other
/// VTs it is configured for, or `None` when no terminal is. Without a VT
/// number, `vt` is `None` and every head runs, so no display has an owner
/// on other VTs (ADR-1401 D2).
pub fn unused_display(vt: Option<u16>, connector: &str, owner: Option<&Owner<'_>>) -> String {
    let (Some(owner), Some(vt)) = (owner, vt) else {
        return format!("{connector} is not configured for any terminal.");
    };
    let vts: Vec<String> = owner.vts.iter().map(u16::to_string).collect();
    let on = match vts.as_slice() {
        [one] => format!("VT {one}"),
        _ => format!("VTs {}", listed(&vts)),
    };
    format!(
        "{connector} is not configured for VT {vt}. It is configured for terminal {}, on {on}.",
        owner.head
    )
}

/// The line a display's notice adds while Enter on a keyboard of the
/// display's head switches to VT `vt`, where the head runs (ADR-1401 D3,
/// "Enter on a head's own keyboard"), in the maintainer's words.
pub fn enter_switches(vt: u16) -> String {
    format!("Press Enter on this keyboard to switch to VT {vt}.")
}

/// The line a display's notice adds while vtium runs on none of `vts`,
/// the VTs of the display's head that Enter could switch to (ADR-1401 D3):
/// which VT to enable, and the command that enables vtium there in `mode`.
pub fn enable_to_switch(vts: &[u16], mode: crate::console::Mode) -> String {
    let first = vts.first().copied().unwrap_or_default();
    let enable = enable_command(first, mode);
    match vts {
        [_] => format!("vtium is not running on VT {first}. To enable it there, run {enable}."),
        _ => {
            let each: Vec<String> = vts.iter().map(u16::to_string).collect();
            format!(
                "vtium is not running on VTs {}. To enable it on VT {first}, run {enable}.",
                listed(&each)
            )
        }
    }
}

/// The command that enables vtium on VT `vt` in `mode`, the mode the VTs
/// vtium is enabled on already use.
fn enable_command(vt: u16, mode: crate::console::Mode) -> String {
    format!("sudo vtium console enable {} {vt}", mode.flag())
}

/// `sentence` with the keys `bindings` binds to `chord` in place of its
/// `{}`, after a space; nothing when vtium.conf leaves the chord empty.
fn press(bindings: &Bindings, chord: HeadChord, sentence: &str) -> String {
    bindings
        .keys(Action::Head(chord))
        .map(|keys| format!(" {}", sentence.replace("{}", &keys)))
        .unwrap_or_default()
}

/// The rescue key moved the keyboard at `device` on a VT where no head
/// runs (ADR-1401 D3, D9). The roaming chord chooses nothing there, so the
/// line names the VT keys, which switch to a VT that runs a terminal.
pub fn rescue_no_terminal(device: impl Display) -> String {
    format!(
        "Keyboard {device} now types into the active screen until the next boot (the rescue key moved it), but no terminal runs on this VT. Press Ctrl-Alt and a function key to switch to a VT that runs one."
    )
}

/// The rescue key moved the keyboard at `device` while no head is active
/// (ADR-1401 D9), naming the focus chord's keys `bindings` binds.
pub fn rescue_no_head(device: impl Display, bindings: &Bindings) -> String {
    format!(
        "Keyboard {device} now types into the active screen until the next boot (the rescue key moved it), but no screen is active.{}",
        press(bindings, HeadChord::NextHead, "Press {} to choose one.")
    )
}

/// What a console whose session ended under `oneshot` shows while no
/// other console of its head runs: the roaming chord's keys `bindings`
/// binds, which switch to another screen (vtium/vtium#156, ADR-1401 D1).
pub fn session_ended(bindings: &Bindings) -> String {
    format!(
        "Session ended. It will not start again.{}",
        press(
            bindings,
            HeadChord::NextHead,
            "Press {} to switch to another screen."
        )
    )
}

/// What a console whose session ended under `oneshot` shows while another
/// console of its head still runs: the console chord's keys `bindings`
/// binds, which show that console (ADR-1401 D1, D5).
pub fn session_ended_console(bindings: &Bindings) -> String {
    format!(
        "Session ended. It will not start again.{}",
        press(
            bindings,
            HeadChord::NextConsole,
            "Press {} to show another console on this screen."
        )
    )
}

/// The line under the kernel's messages (ADR-1401 D15), in the
/// maintainer's words, with the whole seconds `left` before the box goes
/// on its own. Esc dismisses the box and stays with vtium; any other key
/// dismisses it and goes on to the console's program. `shown` is how many
/// messages and notices the box holds.
pub fn esc_dismisses(shown: usize, left: u64) -> String {
    let what = if shown == 1 {
        "this message"
    } else {
        "these messages"
    };
    format!("Press Esc to dismiss {what} ({left})")
}

/// What the boot display shows once a crash loop stopped every head under
/// the closed policy, for as long as vtium runs (ADR-1401 D1).
pub fn stopped() -> String {
    format!(
        "All screens stopped: a session kept ending as soon as it started. Nothing here takes input. Fix the login command in {}, then restart vtium or reboot.",
        vtium_settings::CONF_FILE
    )
}

/// The panic screen's second line (ADR-1401 D7): what the errors of the
/// broken closed head file at `path` left.
pub fn no_head_left(path: &std::path::Path) -> String {
    format!(
        "No display head can run because of the errors in {}, listed below.",
        vtium_settings::Shown(path)
    )
}

/// The panic screen (ADR-1401 D7), which the broken closed head file at
/// `path` shows on the boot display for as long as vtium runs: its console
/// line, that no head is left, the file's first `errors`, each with its
/// file and line, the count of the `more` past them and of any the display
/// has no room for, and what to do next, each naming that file; and the
/// drawing of a panicked Tux beside or above them, where the text keeps
/// every line it shows without it.
pub fn panic(
    path: &std::path::Path,
    errors: Vec<String>,
    more: usize,
) -> vtium_render::NoticeReport {
    let line = vtium_settings::Line::ClosedOff;
    vtium_render::NoticeReport {
        happened: vec![line.text().to_owned(), no_head_left(path)],
        items: errors,
        more,
        label: MORE_ERRORS.to_owned(),
        next: line.next(path).to_string(),
        drawing: Some(penguin::drawing()),
    }
}

/// The label of a count of a head file's errors past those listed
/// (ADR-1401 D7), which the number follows.
pub const MORE_ERRORS: &str = "More errors:";

/// The line that counts the `n` errors of a head file past those listed
/// (ADR-1401 D7).
pub fn more_errors(n: usize) -> String {
    format!("{MORE_ERRORS} {n}")
}

/// vtium's notice when the session of a console the open chord opened
/// cannot start, and the console leaves: a notice of a problem, which
/// shows at every level of `osd` but `silent`.
///
/// References:
/// - ADR-1401 D5: the notices that only `osd = silent` hides.
pub const NO_CONSOLE_OPENED: &str = "Console not opened: login could not start.";

/// The on-screen display's brief line on head `head` when the open chord
/// finds it at `head-consoles-max`, its `n` consoles (ADR-1401 D5).
pub fn no_more_consoles(head: &str, n: usize) -> String {
    format!("No more consoles: {head} has its limit of {n}.")
}

/// The on-screen display's brief line when the open chord finds every head
/// together at `consoles-max`, their `n` consoles (ADR-1401 D5).
pub fn no_more_consoles_together(n: usize) -> String {
    format!("No more consoles: all heads together have the limit of {n}.")
}

/// The on-screen display's full line on a head (ADR-1401 D5), such as
/// `● desk · console 2 of 3`: a filled dot on the `active` head and a
/// hollow one on the others, the head's name, and the shown console's
/// place among the head's `of` consoles, counted from 1.
pub fn osd_line(active: bool, head: &str, console: usize, of: usize) -> String {
    let dot = if active { '\u{25cf}' } else { '\u{25cb}' };
    format!("{dot} {head} \u{b7} console {console} of {of}")
}

/// The overlay row's line while link hints are on: the link hints key,
/// Ctrl+Shift+O by default, has put a label of letters on each link on the
/// screen, and typing a label copies that link's address. Escape always ends
/// hints, whatever vtium.conf binds, so the line names Escape itself instead
/// of a key built from a binding.
///
/// References:
/// - ADR-1002, section 7: the hint line, the keys read while hints are on,
///   and how hints end.
pub const LINK_HINTS: &str = "Type a link's label to copy its address. Press Escape to stop.";

/// The overlay row's line when the link hints key finds no link on the
/// screen to label, so hints do not start.
pub const NO_LINKS: &str = "No links are on the screen.";

/// The overlay row's line after typing a link's label copied the link's
/// address `uri`.
pub fn link_copied(uri: &str) -> String {
    format!("Copied: {uri}")
}

/// What `vtium check-config` prints (ADR-1401 D7, D12; ADR-1403 D3): its
/// help, and the lines of its report that it writes itself. The errors of
/// vtium.conf's sections come from vtium-settings's catalog, and the
/// reports of its top level from the configuration's reader.
pub mod check_config {
    use std::fmt::Display;

    /// The sentences on a font that a font set needs and that is missing
    /// or differs. vtium-config's `fonts` report says the same, so both
    /// take them from vtium-settings' catalog.
    ///
    /// References:
    /// - ADR-1204 D7: `vtium check-config` prints the same lines as
    ///   `vtium config fonts`.
    pub use vtium_settings::fonts_report as font_needs;

    /// The subcommand's help.
    pub const HELP: &str = "Usage: vtium check-config [OPTION]... [--no-devices]\n\
\x20      [--with-frit FILE]... [--without-frit NAME]...\n\
\x20      [--with-palette FILE]... [--without-palette NAME]...\n\
\x20      [--with-active PATH]... [FILE]\n\n\
Checks vtium's configuration without applying it. It reads\n\
/etc/vtium/vtium.conf (or the vtium.conf in --configdir, or FILE, to\n\
check a file before you install it) and the other options, as vtium\n\
would at start.\n\n\
It checks the whole file: the settings at the top, and the [look],\n\
[head] and [rules] sections. It prints each error with what vtium would\n\
skip because of it, and each warning, such as a rule that never matches,\n\
a head with too many consoles, or a look whose font set is missing.\n\n\
It also checks that at least one display that is connected reaches a\n\
head that a keyboard reaches, and says what is missing if not. With no\n\
display or keyboard connected, or with --no-devices, it checks the rules\n\
alone and says so.\n\n\
--with-frit FILE counts the font set file FILE, named NAME.vtfrit, as\n\
the installed font set NAME, and --without-frit NAME counts the font set\n\
NAME as not installed. vtium-config passes them for the font sets that a\n\
draft adds, replaces and removes, so that a look naming a font set the\n\
draft adds gets no warning.\n\n\
--with-palette FILE counts the color scheme file FILE, named\n\
NAME.palette, as the active color scheme NAME in /etc/vtium/palettes,\n\
and --without-palette NAME counts the color scheme NAME as removed from\n\
there. vtium-config passes them for the color schemes that a draft adds,\n\
replaces and removes, so that a look naming a color scheme the draft\n\
adds gets no warning.\n\n\
--with-active PATH counts the resource at PATH as active, as if\n\
/etc/vtium/batch.conf listed it. vtium-config passes it for each font,\n\
color scheme, effect or pointer theme that a draft activates, so that a\n\
look whose shader the draft activates is checked as it will draw.\n\n\
When --configdir names a directory other than /etc/vtium, such as a\n\
test's, it reads the color schemes from the palettes folder in that\n\
directory, then from the package's folder, and the list of active\n\
fonts, color schemes, effects and pointer themes from batch.conf in that\n\
directory. vtium-config installs them there for such a directory, so\n\
the check reads what an earlier install wrote. --with-palette and\n\
--without-palette then act on that palettes folder.\n\n\
It exits 0 when it finds no error or warning. It exits 6 when the only\n\
warnings are fonts that a font set needs and this machine lacks: a font\n\
that is not installed, or one that lacks a character the set checks for.\n\
vtium-config installs such a file anyway, because vtium draws the set\n\
without those fonts. Any other error or warning makes it exit 1.\n\
Notes, printed on standard output, do not count: for example a weak\n\
match, a rule that needs udev, a head no rule uses, a device no rule\n\
places, a head whose VTs have no vtium enabled, a font helper vtium\n\
would refuse, or a look whose font set has no glyph for letters of the\n\
system's language, which vtium then draws squeezed. The notes end with\n\
what vtium would do with the file at start, and the file's policy.\n\n\
It only reads: vtium.conf, the font set font-name names, the font\n\
helper's owner and mode, the devices from /sys and /run/udev/data, and\n\
systemd's unit links under /etc/systemd. It starts the font helper to\n\
ask which of the language's letters a look's font set covers, and the\n\
font helper reads the installed fonts. It opens nothing under /dev and\n\
changes nothing.\n";

    /// The frit `font-name` names, at `path`, that vtium does not read,
    /// and why, `reason` ([`crate::font::frit_text`]).
    pub fn frit_unreadable(name: &str, path: &std::path::Path, reason: &str) -> String {
        format!(
            "{} vtium uses its built-in font instead.",
            crate::font::refusal(name, path, reason)
        )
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
            "The font set {set:?} differs from that name only in case, and font set names match case-sensitively. Correct the name to {set:?}."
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
                "vtium.conf's top-level `font-name` names the font {name:?}, and this machine has no font of that name, so vtium draws its built-in font."
            ),
            FontNameSet::CommandLine => format!(
                "`--font-name` on the command line names the font {name:?}, and this machine has no font of that name, so vtium draws its built-in font."
            ),
            FontNameSet::Look(look) => format!(
                "Look {look:?} uses the font {name:?}, and this machine has no font of that name, so vtium draws that look in its built-in font."
            ),
        };
        let folders: Vec<String> = kbd.iter().map(|p| crate::font::quoted(p)).collect();
        let frits = crate::font::quoted(frits);
        let file = format!("\"{}.vtfrit\"", name.escape_debug());
        let looked = match folders.as_slice() {
            [] => format!(
                "vtium looked for the font set file {file} in {frits} and the category folders inside it."
            ),
            folders => format!(
                "vtium looked for the font set file {file} in {frits} and the category folders inside it, and for a kbd console font named {name:?} in {}.",
                super::listed(folders)
            ),
        };
        let fix = match (other_case, package) {
            (Some(stem), _) => self::other_case(stem),
            (None, SetPackage::Fonts) => format!(
                "The font set {name:?} is part of vtium's catalog: install the vtium-fonts package to add it."
            ),
            (None, SetPackage::Console) => format!(
                "Every vtium console package, such as vtium or vtium-minspec, installs the font set {name:?}: reinstall the one this machine uses to put it back."
            ),
            (None, SetPackage::None) => {
                format!("Correct the name, or put the font set file {file} in {frits}.")
            }
        };
        format!("{what} {looked} {fix}")
    }

    /// `hwaccel` on in a build without the `gpu` feature (ADR-1303 D9).
    pub const HWACCEL_NOT_IN_BUILD: &str =
        "hwaccel needs a build with GPU support, so vtium draws in software";

    /// A key vtium takes and does not act on yet, set by a source.
    pub fn not_built(key: &str) -> String {
        format!("{key} has no effect yet, so vtium ignores it")
    }

    pub const MODE_OVER_ORIGINAL: &str = "mode is set, so use-original-mode is off";

    /// `key-power-off` is bound and PID 1 neither catches nor blocks the
    /// power-off `signal`.
    pub fn power_off_not_taken(signal: i32) -> String {
        format!(
            "the key-power-off key will not work: the init system (PID 1) neither handles nor blocks SIGRTMIN+4 (signal {signal}, from SigCgt and SigBlk in /proc/1/status). Unbind the key, or use an init system that powers off on that signal, such as systemd or sysvinit."
        )
    }

    /// `key-power-off` is bound and `/proc/1/status` could not be read,
    /// the system saying `system_error`.
    pub fn power_off_status_unreadable(signal: i32, system_error: impl Display) -> String {
        format!(
            "the key-power-off key may not work: vtium cannot tell whether the init system (PID 1) handles SIGRTMIN+4 (signal {signal}), because /proc/1/status could not be read: {system_error}"
        )
    }

    /// `key-power-off` is bound and `/proc/1/status` has no `line` line,
    /// `SigCgt` or `SigBlk`.
    pub fn power_off_no_mask(signal: i32, line: &str) -> String {
        format!(
            "the key-power-off key may not work: vtium cannot tell whether the init system (PID 1) handles SIGRTMIN+4 (signal {signal}), because /proc/1/status has no {line} line"
        )
    }

    /// `key-power-off` is bound and the `line` line of `/proc/1/status`,
    /// `SigCgt` or `SigBlk`, holds `mask`, which is not a hex mask.
    pub fn power_off_bad_mask(signal: i32, line: &str, mask: &str) -> String {
        format!(
            "the key-power-off key may not work: vtium cannot tell whether the init system (PID 1) handles SIGRTMIN+4 (signal {signal}), because the {line} line of /proc/1/status is not a hex mask: {mask:?}"
        )
    }

    pub fn display_dpi(dpi: u64) -> String {
        format!(
            "display-dpi={dpi}: every display uses {dpi} DPI for font sizes, whatever density it reports"
        )
    }

    pub const MEASURED_DENSITY: &str = "each display uses the density it reports from its physical size for font sizes, or 96 DPI with a warning if it reports none; vtium logs which at start";

    /// The helper `font-helper` names is one vtium refuses, `why`, for the
    /// account the check runs as; the start, which may run as another,
    /// checks it again.
    pub fn helper_refused(why: &str) -> String {
        format!(
            "font-helper: {why}. vtium would use its built-in font. vtium checks again at start, for the account it runs as."
        )
    }

    /// The helper `font-helper` names is one a start as root refuses,
    /// `why`, though the account the check runs as takes it.
    pub fn helper_refused_as_root(why: &str) -> String {
        format!(
            "font-helper: when vtium runs as root, it refuses this helper: {why}. vtium would then use its built-in font."
        )
    }

    /// The frit `font-name` names, at `path`, is one a start as root does
    /// not read, `reason`, though the account the check runs as reads it.
    pub fn frit_refused_as_root(name: &str, path: &std::path::Path, reason: &str) -> String {
        let path = crate::font::quoted(path);
        format!(
            "When vtium runs as root, it does not read the font set {name} from {path}, because {reason} vtium would then use its built-in font."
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
            "Look {look:?}: vtium does not read its font set {name} from {path}, because {reason} vtium draws that look in its built-in font."
        )
    }

    /// A look whose font set, `frit`, leaves `left` of the everyday letters
    /// of the system locale's language, written in `script`, to the
    /// squeeze, the last step of the fallback (ADR-1401 D7, ADR-1302 D14),
    /// and an installed font that covers them, `font`, when one does.
    pub fn squeezed_script(
        look: &str,
        frit: &str,
        (script, left): (&str, usize),
        font: Option<&str>,
    ) -> String {
        let letters = if left == 1 { "letter" } else { "letters" };
        let fix = match font {
            Some(font) => format!(
                "The installed font {font} covers them; add it to the font set with a source=font:{font} line."
            ),
            None => "No installed font covers them; install a font for this language and add it to the font set.".to_owned(),
        };
        format!(
            "Look {look:?}: the font set {frit} has no glyph for {left} {letters} that the system's language writes in the {script} script. vtium draws those letters from its built-in font squeezed into their character cells, which keeps them whole but narrow. {fix}"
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
            "Look {look:?}: when vtium runs as root, it does not read its font set {name} from {path}, because {reason} vtium would then draw that look in its built-in font."
        )
    }

    /// The helper `image-helper` names is one vtium refuses, `why`, for
    /// the account the check runs as; the start, which may run as
    /// another, checks it again.
    pub fn image_helper_refused(why: &str) -> String {
        format!(
            "image-helper: {why}. vtium would refuse images sent as files or shared memory, and PNG and zlib images. vtium checks again at start, for the account it runs as."
        )
    }

    /// The helper `image-helper` names is one a start as root refuses,
    /// `why`, though the account the check runs as takes it.
    pub fn image_helper_refused_as_root(why: &str) -> String {
        format!(
            "image-helper: when vtium runs as root, it refuses this helper: {why}. vtium would then refuse images sent as files or shared memory, and PNG and zlib images."
        )
    }

    /// `helper-sandbox=off`, and what turning the helpers' sandbox off
    /// gives up.
    ///
    /// References:
    /// - ADR-1200 D15, "What turning it off gives up".
    pub const HELPER_SANDBOX_OFF: &str = "helper-sandbox: the sandbox is off, so the font helper and the image helper run without their seccomp filters and landlock domains. A font or an image that takes over a helper can then open network connections, change any file that the helper's account may change, and signal and trace that account's other processes. Turn it off only when vtium runs inside another sandbox whose kernel refuses the helpers' filters.";

    /// A folder of `font-paths` that does not exist (ADR-1200 D25).
    pub fn font_path_missing(dir: &str) -> String {
        format!("font-paths: {dir:?} does not exist, so no fonts can be found there")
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
            "font-paths: vtium draws no font from {dir:?}, because {why} vtium uses a font only from folders that root owns and only root can change. vtium-config lists the fonts there, but cannot activate them. To use one of these fonts on the console, install it as a system font: press Enter on it in vtium-config's Fonts tab, or run `vtium config fonts --install-system FILE`."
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
            "font-paths: other users cannot read {dir:?}. Before someone logs in, the font helper runs as nobody and cannot use the fonts there; they appear only after login."
        )
    }

    /// The looks of a file with no head, which no head uses, or `None`
    /// when the file has no look.
    pub fn looks_unused(looks: &[vtium_settings::Look]) -> Option<String> {
        let names: Vec<String> = looks.iter().map(|l| format!("`{}`", l.name)).collect();
        let (first, listed) = match names.as_slice() {
            [] => return None,
            [one] => (looks.first()?, format!("the look {one}")),
            [rest @ .., last] => (
                looks.first()?,
                format!("the looks {} and {last}", rest.join(", ")),
            ),
        };
        Some(format!(
            "No head uses {listed}, because this file has no head. A `[head NAME]` section uses a look by naming it, as in `look = {}`.",
            first.name
        ))
    }

    /// A candidate vtium.conf that is not there.
    pub const NO_SUCH_FILE: &str = "does not exist";

    pub const ROOT_ONLY: &str = "permission denied: only root can check this file";

    /// A vtium.conf with no section and no policy line: a kmscon.conf,
    /// whose keys apply and for which vtium runs its compiled-in flow
    /// (ADR-1403 D3).
    pub const NO_FLOW: &str = "This file has no sections and no policy line, so vtium uses its settings with the built-in looks, heads and rules, and shows no notice.";

    /// A candidate vtium.conf owned by `uid`, not root: the start trusts it
    /// once it is installed.
    pub fn candidate_owner(path: impl Display, uid: u32) -> String {
        format!(
            "{path} belongs to user {uid}, not to root. That is fine for a check: vtium reads the file once it is installed, owned by root and writable only by root."
        )
    }

    /// A candidate vtium.conf its group or others may change, in `mode`:
    /// the start trusts it once it is installed.
    pub fn candidate_writable(path: impl Display, mode: u32) -> String {
        format!(
            "Other users can change {path} (mode {mode:o}). That is fine for a check: vtium reads the file once it is installed, owned by root and writable only by root."
        )
    }

    pub fn more_warnings(n: usize) -> String {
        format!("More warnings: {n}")
    }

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
        let enable = super::enable_command(first, mode);
        match vts {
            [_] => format!(
                "Head {head} runs only on VT {first}, and vtium is not enabled on VT {first}, so nothing shows this head. To enable vtium there, run {enable}."
            ),
            _ => {
                let each: Vec<String> = vts.iter().map(u16::to_string).collect();
                format!(
                    "Head {head} runs only on VTs {}, and vtium is enabled on none of them, so nothing shows this head. To enable vtium on VT {first}, run {enable}.",
                    super::listed(&each)
                )
            }
        }
    }

    /// The VTs a head names were not checked against the VTs vtium is
    /// enabled on, because `--no-devices` checks the file alone.
    pub const VTS_UNCHECKED_FILE_ALONE: &str = "vtium check-config did not check whether vtium is enabled on the VTs that the heads name, because --no-devices checks the file alone.";

    /// The VTs a head names were not checked, because no systemd links
    /// say where vtium is enabled.
    pub const VTS_UNCHECKED_NO_SYSTEMD: &str = "vtium check-config did not check whether vtium is enabled on the VTs that the heads name, because this machine was not started with systemd, whose links say where vtium is enabled.";

    /// A rule using `connector-path:`, which vtium matches when it finds
    /// the display and check-config cannot check against the displays
    /// present.
    pub fn unchecked_connector_path() -> String {
        format!(
            "`{token}` is not checked against the connected displays, because check-config does not open the graphics card; vtium matches it when it finds the display",
            token = "connector-path:",
        )
    }

    /// A device that reports no name, path or connector.
    pub const UNNAMED_DEVICE: &str = "a device with no name";

    pub const MATCHES_NOTHING: &str = "the rule matches no connected device";

    pub fn pointers_only(head: &str) -> String {
        format!("head {head} has mice but no keyboard: every keyboard goes to another head")
    }

    pub const EVERY_KEYBOARD_IGNORED: &str = "every keyboard is ignored";

    /// The head `head`'s only keyboard is the one `device`, as it reports
    /// itself.
    pub fn one_keyboard(head: &str, device: &str) -> String {
        format!("head {head} has only one keyboard, {device}")
    }
}

/// What `vtium blank` and `vtium wake` print: their usage, the errors in
/// their words, and what became of the request.
pub mod blank {
    use std::fmt::{Debug, Display};

    /// `vtium blank`'s usage.
    pub const USAGE_BLANK: &str = "Usage: vtium blank --vt N\nTurns off the displays of the vtium on VT N now (it sends SIGRTMIN+1). Run it as root or as the user vtium runs as.\n";

    /// `vtium wake`'s usage.
    pub const USAGE_WAKE: &str = "Usage: vtium wake --vt N\nTurns on the displays of the vtium on VT N (it sends SIGRTMIN+2). Run it as root or as the user vtium runs as.\n";

    /// The subcommand `word` refused its words for `why`, then its
    /// `usage`.
    pub fn refused(word: &str, why: &str, usage: &str) -> String {
        format!("vtium {word}: {why}\n{usage}")
    }

    pub fn not_utf8(word: impl Debug) -> String {
        format!("{word:?} is not UTF-8 text")
    }

    pub const VT_NEEDS_NUMBER: &str = "--vt needs a VT number";

    pub fn unknown_option(word: &str) -> String {
        format!("unknown option {word}")
    }

    pub const VT_TWICE: &str = "--vt is given twice";

    pub fn not_a_vt(value: &str, last: u16) -> String {
        format!("{value} is not a VT number from 1 to {last}")
    }

    pub const VT_MISSING: &str = "give the VT with --vt N";

    /// No vtium found on VT `vt`, and another user's could not be read.
    pub fn none_readable(word: &str, vt: u16) -> String {
        format!(
            "vtium {word}: no vtium found on VT {vt}. A vtium run by another user cannot be seen: run this as root or as that user."
        )
    }

    pub fn none_on(word: &str, vt: u16) -> String {
        format!("vtium {word}: no vtium runs on VT {vt}")
    }

    pub fn left_before(word: &str, pid: u32, vt: u16) -> String {
        format!("vtium {word}: vtium (process {pid}) left VT {vt} before the signal reached it")
    }

    pub fn cannot_signal(word: &str, pid: u32, vt: u16, why: impl Display) -> String {
        format!("vtium {word}: cannot signal vtium (process {pid}) on VT {vt}: {why}")
    }
}

/// What `vtium config` prints when it cannot hand its words to
/// vtium-config (ADR-1201 D12).
pub mod config_tool {
    use std::fmt::Display;

    /// vtium refused the tool at the path it was built with for `why`,
    /// which names the path.
    pub fn refused(why: &str) -> String {
        format!(
            "vtium config: {why}. vtium config runs vtium-config from the path vtium was built with."
        )
    }

    /// The tool at `program`, which vtium config starts through
    /// `/proc/self/fd`, could not be started, for `why`.
    pub fn cannot_run(program: impl Display, why: impl Display) -> String {
        format!(
            "vtium config: cannot start {program}: {why}. vtium config starts it through /proc/self/fd, so /proc must be mounted."
        )
    }
}

/// vtium's command line and its subcommands: the one list that
/// `vtium --help` prints its usage from, and that vtium(8), the man page
/// tools/man generates, reads each subcommand's forms and help from.
pub mod usage {
    /// One way to write a subcommand, and what it does.
    pub struct Form {
        pub synopsis: &'static str,
        pub does: &'static str,
    }

    /// A subcommand: its word, its forms, and its help. The help is plain
    /// text, its paragraphs separated by a blank line, and may start with
    /// a `Usage:` line.
    pub struct Command {
        pub word: &'static str,
        pub forms: &'static [Form],
        pub help: fn() -> &'static str,
    }

    /// How the console itself is started.
    pub const SYNOPSIS: &str = "vtium [OPTION]... [--login -- COMMAND...]";

    /// `vtium config`'s help.
    const CONFIG_HELP: &str = "vtium config runs vtium-config, the font and settings tool, with the words that follow, as the user who runs it. vtium finds vtium-config at the path that the font-helper setting names, else at the path vtium was built with.\n\nvtium refuses to run a file that is not a regular file, that is setuid or setgid, that an account other than root or the user owns, or that its group or others can write.\n";

    /// Every subcommand, in the order `vtium --help` lists them.
    pub const COMMANDS: [Command; 6] = [
        Command {
            word: "check-config",
            forms: &[Form {
                synopsis: "check-config [OPTION]... [FILE]",
                does: "check the configuration without applying it",
            }],
            help: || super::check_config::HELP,
        },
        Command {
            word: crate::config_tool::WORD,
            forms: &[Form {
                synopsis: "config [COMMAND] [ARG]...",
                does: "run vtium-config, the font and settings tool",
            }],
            help: || CONFIG_HELP,
        },
        Command {
            word: "blank",
            forms: &[Form {
                synopsis: "blank --vt N",
                does: "turn off the displays of the vtium on VT N now",
            }],
            help: || super::blank::USAGE_BLANK,
        },
        Command {
            word: "wake",
            forms: &[Form {
                synopsis: "wake --vt N",
                does: "turn on the displays of the vtium on VT N",
            }],
            help: || super::blank::USAGE_WAKE,
        },
        Command {
            word: crate::control::WORD,
            forms: &[Form {
                synopsis: "reload --vt N",
                does: "make the vtium on VT N apply vtium.conf again",
            }],
            help: || crate::control::USAGE,
        },
        Command {
            word: "console",
            forms: &[
                Form {
                    synopsis: "console enable N|--all",
                    does: "run vtium on VT N, or on every VT, from the next start",
                },
                Form {
                    synopsis: "console disable N|--all",
                    does: "stop running vtium on VT N, or on every VT",
                },
                Form {
                    synopsis: "console status",
                    does: "show what runs on each VT",
                },
                Form {
                    synopsis: "console fallback N",
                    does: "start a login prompt on VT N after vtium failed there",
                },
            ],
            help: crate::console::usage,
        },
    ];

    /// The usage lines of `vtium --help`: the console's synopsis, then each
    /// subcommand's forms with what each does in a column.
    pub fn lines() -> String {
        let mut out = format!("Usage: {SYNOPSIS}\n");
        for f in COMMANDS.iter().flat_map(|c| c.forms) {
            let synopsis = format!("vtium {}", f.synopsis);
            out.push_str(&format!("       {synopsis:<39} {}\n", f.does));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // `vtium --help` lists the subcommands from the usage table in the
    // columns it always had.
    #[test]
    fn the_usage_lines_list_each_subcommand_in_a_column() {
        assert_eq!(
            usage::lines(),
            "Usage: vtium [OPTION]... [--login -- COMMAND...]\n       vtium check-config [OPTION]... [FILE]   check the configuration without applying it\n       vtium config [COMMAND] [ARG]...         run vtium-config, the font and settings tool\n       vtium blank --vt N                      turn off the displays of the vtium on VT N now\n       vtium wake --vt N                       turn on the displays of the vtium on VT N\n       vtium reload --vt N                     make the vtium on VT N apply vtium.conf again\n       vtium console enable N|--all            run vtium on VT N, or on every VT, from the next start\n       vtium console disable N|--all           stop running vtium on VT N, or on every VT\n       vtium console status                    show what runs on each VT\n       vtium console fallback N                start a login prompt on VT N after vtium failed there\n"
        );
        for command in &usage::COMMANDS {
            assert!(
                command
                    .forms
                    .iter()
                    .all(|f| f.synopsis.starts_with(command.word)),
                "{}",
                command.word
            );
            assert!(!(command.help)().is_empty(), "{}", command.word);
        }
    }

    // The maintainer's wording, 2026-11-10: each unused display names
    // itself and the terminal it is configured for, or says it has none.
    #[test]
    fn an_unused_display_says_which_terminal_it_is_configured_for() {
        let desk = Owner {
            head: "desk",
            vts: &[3],
        };
        assert_eq!(
            unused_display(Some(4), "DP-8", Some(&desk)),
            "DP-8 is not configured for VT 4. It is configured for terminal desk, on VT 3."
        );
        let panel = Owner {
            head: "panel",
            vts: &[2, 3, 5],
        };
        assert_eq!(
            unused_display(Some(4), "HDMI-A-1", Some(&panel)),
            "HDMI-A-1 is not configured for VT 4. It is configured for terminal panel, on VTs 2, 3, and 5."
        );
        assert_eq!(
            unused_display(Some(4), "DP-9", None),
            "DP-9 is not configured for any terminal."
        );
        assert_eq!(
            unused_display(None, "DP-9", None),
            "DP-9 is not configured for any terminal."
        );
    }

    // ADR-1401 D3, "Enter on a head's own keyboard": the switch's line in
    // the maintainer's words, and the line that names the VT to enable
    // where vtium runs on none of the head's VTs.
    #[test]
    fn the_enter_lines_name_the_vt_it_switches_to_or_the_vt_to_enable() {
        use crate::console::Mode;
        assert_eq!(
            enter_switches(12),
            "Press Enter on this keyboard to switch to VT 12."
        );
        assert_eq!(
            enable_to_switch(&[12], Mode::Direct),
            "vtium is not running on VT 12. To enable it there, run sudo vtium console enable --direct 12."
        );
        assert_eq!(
            enable_to_switch(&[7, 12], Mode::Seat),
            "vtium is not running on VTs 7 and 12. To enable it on VT 7, run sudo vtium console enable --seat 7."
        );
    }

    // The maintainer's wording: the ended session's notice names the focus
    // chord's keys as vtium binds them.
    #[test]
    fn the_ended_session_names_the_keys_that_switch_screens() {
        assert_eq!(
            session_ended(&Bindings::default()),
            "Session ended. It will not start again. Press Ctrl+Super+↑ to switch to another screen."
        );
    }

    // While another console of the head runs, the notice names the console
    // chord's keys as vtium binds them.
    #[test]
    fn the_ended_session_names_the_keys_that_show_another_console() {
        assert_eq!(
            session_ended_console(&Bindings::default()),
            "Session ended. It will not start again. Press Ctrl+Super+→ to show another console on this screen."
        );
    }

    // ADR-1005 D10: a notice names the keys vtium.conf binds, and leaves
    // out the sentence that would name a key vtium.conf empties.
    #[test]
    fn a_notice_names_the_keys_vtium_conf_binds() {
        let mut config = crate::config::Config::default();
        config.set_chords(
            &crate::config::keys::KEY_FOCUS_NEXT,
            crate::grab::parse("<Alt>n").unwrap_or_default(),
        );
        config.set_chords(&crate::config::keys::KEY_CONSOLE_NEXT, Vec::new());
        let bound = Bindings::of(&config);
        assert_eq!(
            session_ended(&bound),
            "Session ended. It will not start again. Press Alt+n to switch to another screen."
        );
        assert_eq!(
            rescue_no_head("/dev/input/event3", &bound),
            "Keyboard /dev/input/event3 now types into the active screen until the next boot (the rescue key moved it), but no screen is active. Press Alt+n to choose one."
        );
        assert_eq!(
            session_ended_console(&bound),
            "Session ended. It will not start again."
        );
    }

    #[test]
    fn the_full_line_names_the_head_and_the_shown_console() {
        assert_eq!(osd_line(true, "desk", 2, 3), "● desk · console 2 of 3");
        assert_eq!(osd_line(false, "panel", 1, 1), "○ panel · console 1 of 1");
    }
}
