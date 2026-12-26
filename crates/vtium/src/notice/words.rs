//! The catalog of what vtium shows a person on its own screen: every
//! notice (ADR-1401 D7, D8, D9), the on-screen display's full line (D5),
//! the label `identify` shows on each display (D12)
//! and the overlay row's lines for link hints, in one place, so they can be reviewed and reworded together, and
//! tier 2 and the specimens draw the same words the console shows. The head
//! file's own errors come from vtium-settings's catalog, `messages`.
//!
//! Each notice says what happened, then what the person reading it can do
//! next, in plain words. A key it names is built from the binding vtium
//! acts on, the one vtium.conf binds ([`Bindings::keys`]), never typed in.
//! A notice that would name a key vtium.conf leaves empty leaves the key
//! out.

use std::fmt::Display;

use crate::grab::{Action, Bindings};
use crate::head::chord::HeadChord;

/// The start found no keyboard on the seat (ADR-1401 D8).
pub const NO_KEYBOARD: &str = "No keyboard found. Connect a keyboard to type.";

/// The anti-lockout guard sent every keyboard to the head named `to`
/// (ADR-1401 D9).
pub fn anti_lockout(to: &str) -> String {
    format!(
        "Every keyboard now goes to {to}. No keyboard reached a screen that is on. To send a keyboard elsewhere, change its rule in {conf_file}. Then restart vtium or reboot.",
        conf_file = vtium_settings::CONF_FILE
    )
}

/// The rescue key moved the keyboard at `device` to the active head `to`
/// (ADR-1401 D9).
pub fn rescue(device: impl Display, to: &str) -> String {
    format!(
        "The rescue key sent keyboard {device} to {to}, the active screen, until the next boot. To keep the keyboard on {to}, add a rule for the keyboard in {conf_file}.",
        conf_file = vtium_settings::CONF_FILE
    )
}

/// The words of `items` as a list: `a`, `a and b`, or `a, b, and c`.
pub(crate) fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{rest}, and {last}", rest = rest.join(", ")),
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
        return format!("{connector} is not configured for any display group.");
    };
    let vts: Vec<String> = owner.vts.iter().map(u16::to_string).collect();
    let on = match vts.as_slice() {
        [one] => format!("VT {one}"),
        _ => format!("VTs {listed}", listed = listed(&vts)),
    };
    format!(
        "{connector} is not configured for VT {vt}. {connector} shows display group {head}, on {on}.",
        head = owner.head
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
                "vtium is not running on VTs {listed}. To enable it on VT {first}, run {enable}.",
                listed = listed(&each)
            )
        }
    }
}

/// The command that enables vtium on VT `vt` in `mode`, the mode the VTs
/// vtium is enabled on already use.
pub(crate) fn enable_command(vt: u16, mode: crate::console::Mode) -> String {
    format!("sudo vtium console enable {flag} {vt}", flag = mode.flag())
}

/// `sentence` with the keys `bindings` binds to `chord` in place of its
/// `{keys}`, after a space; nothing when vtium.conf leaves the chord empty.
fn press(bindings: &Bindings, chord: HeadChord, sentence: &str) -> String {
    bindings
        .keys(Action::Head(chord))
        .map(|keys| format!(" {sentence}", sentence = sentence.replace("{keys}", &keys)))
        .unwrap_or_default()
}

/// The rescue key moved the keyboard at `device` on a VT where no head
/// runs (ADR-1401 D3, D9). The roaming chord chooses nothing there, so the
/// line names the VT keys, which switch to a VT that runs a terminal.
pub fn rescue_no_terminal(device: impl Display) -> String {
    format!(
        "The rescue key sent keyboard {device} to the active screen until the next boot. No terminal runs on this VT. Press Ctrl-Alt and a function key to switch to a VT with a terminal."
    )
}

/// The rescue key moved the keyboard at `device` while no head is active
/// (ADR-1401 D9), naming the focus chord's keys `bindings` binds.
pub fn rescue_no_head(device: impl Display, bindings: &Bindings) -> String {
    format!(
        "The rescue key sent keyboard {device} to the active screen until the next boot. No screen is active.{press}",
        press = press(
            bindings,
            HeadChord::NextHead,
            "Press {keys} to choose a screen."
        )
    )
}

/// What a console whose session ended under `oneshot` shows while no
/// other console of its head runs: the roaming chord's keys `bindings`
/// binds, which switch to another screen (vtium/vtium#156, ADR-1401 D1).
pub fn session_ended(bindings: &Bindings) -> String {
    format!(
        "Session ended. vtium does not start the session again.{press}",
        press = press(
            bindings,
            HeadChord::NextHead,
            "Press {keys} to switch to another screen."
        )
    )
}

/// What a console whose session ended under `oneshot` shows while another
/// console of its head still runs: the console chord's keys `bindings`
/// binds, which show that console (ADR-1401 D1, D5).
pub fn session_ended_console(bindings: &Bindings) -> String {
    format!(
        "Session ended. vtium does not start the session again.{press}",
        press = press(
            bindings,
            HeadChord::NextConsole,
            "Press {keys} to show another console on this screen."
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

/// The countdown's notice of a trial of a new vtium.conf (ADR-1401 D12),
/// with the whole seconds `left` before the trial goes back. `k` keeps
/// the new configuration, and any other key goes back at once.
pub fn trial(left: u64) -> String {
    format!(
        "Live trial of a new configuration. Press k to keep the configuration, or any other key to go back. vtium goes back in {left} s."
    )
}

/// The countdown's notice of a preview of a change to vtium.conf
/// (ADR-1401 D12, ADR-1403 D7), with the whole seconds `left` before the
/// preview ends. `k` keeps the change for the session that asked, until
/// that session ends, and any other key drops it. The notice is vtium's,
/// so it names no program.
pub fn preview(left: u64) -> String {
    format!(
        "Live trial of a change. Press k to keep the change, or any other key to drop the change. The live trial ends in {left} s."
    )
}

/// What the boot display shows once a crash loop stopped every head under
/// the closed policy, for as long as vtium runs (ADR-1401 D1).
pub fn stopped() -> String {
    format!(
        "All screens stopped. A session ended each time that it started. No screen here takes input. Fix the login command in {conf_file}. Then restart vtium or reboot.",
        conf_file = vtium_settings::CONF_FILE
    )
}

/// The panic screen's second line (ADR-1401 D7): what the errors of the
/// broken closed head file at `path` left.
fn no_head_left(path: &std::path::Path) -> String {
    format!(
        "No display group can run because of the errors in {path}, listed below.",
        path = vtium_settings::Shown(path)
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
        drawing: Some(super::penguin::drawing()),
    }
}

/// The label of a count of a head file's errors past those listed
/// (ADR-1401 D7), which the number follows.
const MORE_ERRORS: &str = "More errors:";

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
/// finds it at `display-group-consoles-max`, its `n` consoles (ADR-1401 D5).
pub fn no_more_consoles(head: &str, n: usize) -> String {
    format!("No more consoles: {head} has its limit of {n}.")
}

/// The on-screen display's brief line when the open chord finds every head
/// together at `consoles-max`, their `n` consoles (ADR-1401 D5).
pub fn no_more_consoles_together(n: usize) -> String {
    format!("No more consoles: all display groups together have the limit of {n}.")
}

/// The on-screen display's full line on a head (ADR-1401 D5), such as
/// `● desk · console 2 of 3`: a filled dot on the `active` head and a
/// hollow one on the others, the head's name, and the shown console's
/// place among the head's `of` consoles, counted from 1.
pub fn osd_line(active: bool, head: &str, console: usize, of: usize) -> String {
    let dot = if active { '\u{25cf}' } else { '\u{25cb}' };
    format!("{dot} {head} \u{b7} console {console} of {of}")
}

/// The label `identify` shows on a display (ADR-1401 D12), such as
/// `Left monitor · desk`: the display's label from vtium.conf's
/// `[labels]`, or else its connector, then the name of the head that
/// holds it, in the style of the on-screen display's full line.
pub fn display_label(display: &str, head: &str) -> String {
    format!("{display} \u{b7} {head}")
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

/// The notice when a picture that a console's program sent holds more
/// than 512 MiB of pixels, the most a console's session process may pass
/// the process that draws, which then does not show it.
pub const PICTURE_TOO_LARGE: &str =
    "Cannot display image. Its pixel data exceeds the 512 MiB limit per image.";

/// The notice when a picture would take a console's pictures past
/// `image-storage-limit`, so the process that draws does not keep it.
pub const PICTURE_OVER_BUDGET: &str =
    "Cannot display image. Storing it would exceed this console's image-storage-limit.";

/// The notice when vtium's process for a console passed a picture in a
/// form the process that draws does not take, such as a memory file that
/// can still change, so the picture is not shown.
pub const PICTURE_REFUSED: &str =
    "Cannot display image. The console process sent image data in an unsupported format.";

/// The notice when vtium's root process stopped starting a console's
/// session process again, as it kept ending, so the console's session
/// ended as at its program's exit.
pub const SESSION_PROCESS_GAVE_UP: &str =
    "vtium ended the session because its console process stopped repeatedly.";

/// The notice when the selected text a copy asked for holds more than
/// 16 MiB, so nothing was copied.
pub const COPY_TOO_LARGE: &str = "Copy failed. The selection exceeds the 16 MiB copy limit.";

/// The notice when vtium's process for a console answered a copy in a
/// form the process that draws does not take, such as text that is not
/// UTF-8 or a link's address past the bound of one, so nothing was copied.
pub const COPY_REFUSED: &str =
    "Copy failed. The console process sent text in an unsupported format.";

/// The notice when a paste holds more than 16 MiB, the most a paste
/// passes to a console's session process, so nothing was pasted.
pub const PASTE_TOO_LARGE: &str = "Paste failed. The text exceeds the 16 MiB paste limit.";

/// What `vtium blank` and `vtium wake` print: their usage, the errors in
/// their words, and what became of the request.
pub mod blank {
    use std::fmt::{Debug, Display};

    /// `vtium blank`'s usage.
    const USAGE_BLANK_LINES: &[&str] = &[
        "Usage: vtium blank --vt N",
        "Turns off the displays of vtium on VT N now. vtium blank sends SIGRTMIN+1. Run vtium blank as root or as the user that vtium runs as.",
        "",
    ];

    /// `vtium blank`'s usage as one text.
    pub const USAGE_BLANK: &str = crate::joined!(USAGE_BLANK_LINES);

    /// `vtium wake`'s usage.
    const USAGE_WAKE_LINES: &[&str] = &[
        "Usage: vtium wake --vt N",
        "Turns on the displays of vtium on VT N. vtium wake sends SIGRTMIN+2. Run vtium wake as root or as the user that vtium runs as.",
        "",
    ];

    /// `vtium wake`'s usage as one text.
    pub const USAGE_WAKE: &str = crate::joined!(USAGE_WAKE_LINES);

    /// The subcommand `word` refused its words for `why`, then its
    /// `usage`.
    pub fn refused(word: &str, why: &str, usage: &str) -> String {
        let mut text = format!("vtium {word}: {why}");
        text.push('\n');
        text.push_str(usage);
        text
    }

    pub fn not_utf8(word: impl Debug) -> String {
        format!("{word:?} is not UTF-8 text")
    }

    pub const VT_NEEDS_NUMBER: &str = "--vt needs a VT number";

    pub fn unknown_option(word: &str) -> String {
        format!("unknown option {word}")
    }

    pub const VT_TWICE: &str = "--vt appears twice";

    pub fn not_a_vt(value: &str, last: u16) -> String {
        format!("{value} is not a VT number from 1 to {last}")
    }

    pub const VT_MISSING: &str = "give the VT with --vt N";

    /// No vtium found on VT `vt`, and another user's could not be read.
    pub fn none_readable(word: &str, vt: u16) -> String {
        format!(
            "vtium {word}: no vtium found on VT {vt}. Only root or the same user can see a vtium that another user runs. Run vtium {word} as root or as that user."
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

    /// No file is at `program`, the path vtium was built with.
    pub fn not_installed(program: impl Display) -> String {
        format!(
            "vtium config: vtium-config is not installed at {program}. Install the package vtium-config. vtium runs without vtium-config, from a vtium.conf that you write by hand."
        )
    }

    /// vtium refused the tool at the path it was built with for `why`,
    /// which names the path.
    pub fn refused(why: &str) -> String {
        format!(
            "vtium config: {why}. vtium config runs vtium-config from the path that vtium was built with."
        )
    }

    /// The tool at `program`, which vtium config starts through
    /// `/proc/self/fd`, could not be started, for `why`.
    pub fn cannot_run(program: impl Display, why: impl Display) -> String {
        format!(
            "vtium config: cannot start {program}: {why}. vtium config needs /proc, because vtium config starts vtium-config through /proc/self/fd."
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
    const CONFIG_HELP_LINES: &[&str] = &[
        "vtium config runs vtium-config, the font and settings tool, with the words that follow. vtium-config runs as the user who runs vtium config. vtium finds vtium-config at the path that vtium was built with. vtium-config is a package of its own.",
        "",
        "vtium runs vtium-config only from a regular file. vtium refuses a file that is setuid or setgid. vtium also refuses a file that an account other than root or the user owns, or that its group or others can write.",
        "",
    ];

    /// `vtium config`'s help as one text.
    const CONFIG_HELP: &str = crate::joined!(CONFIG_HELP_LINES);

    /// What the console does for the package after an upgrade.
    const ACTIVATE_LINES: &[&str] = &[
        "Usage: vtium activate-shipped",
        "",
        "Run this command as root after a package upgrade. vtium adds new resources to /etc/vtium/batch.conf and leaves disabled resources off. Without that file, vtium already uses all the resources the package ships.",
        "",
        "vtium keeps the previous file as /etc/vtium/batch.conf.bak. vtium records what the package ships in /var/lib/vtium/shipped.conf. If nothing is new, the command prints nothing.",
        "",
    ];

    /// Help for the upgrade command and its entry in vtium(8).
    pub const ACTIVATE_HELP: &str = crate::joined!(ACTIVATE_LINES);

    /// Every subcommand, in the order `vtium --help` lists them.
    pub const COMMANDS: [Command; 10] = [
        Command {
            word: "check-config",
            forms: &[Form {
                synopsis: "check-config [OPTION]... [FILE]",
                does: "check the configuration and apply nothing",
            }],
            help: || crate::check::HELP,
        },
        Command {
            word: "activate-shipped",
            forms: &[Form {
                synopsis: "activate-shipped",
                does: "activate new resources after an upgrade as root",
            }],
            help: || ACTIVATE_HELP,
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
                does: "turn off the displays of vtium on VT N now",
            }],
            help: || super::blank::USAGE_BLANK,
        },
        Command {
            word: "wake",
            forms: &[Form {
                synopsis: "wake --vt N",
                does: "turn on the displays of vtium on VT N",
            }],
            help: || super::blank::USAGE_WAKE,
        },
        Command {
            word: crate::control::WORD,
            forms: &[Form {
                synopsis: "reload --vt N",
                does: "make vtium on VT N apply vtium.conf again",
            }],
            help: || crate::control::USAGE,
        },
        Command {
            word: crate::status::WORD,
            forms: &[Form {
                synopsis: "status [--json]",
                does: "show what runs on each VT and what each vtium did",
            }],
            help: || crate::status::USAGE,
        },
        Command {
            word: crate::control::head::WORD,
            forms: &[Form {
                synopsis: "display-group active NAME [--vt N]",
                does: "make NAME the active display group",
            }],
            help: || crate::control::head::USAGE,
        },
        Command {
            word: crate::control::identify::WORD,
            forms: &[Form {
                synopsis: "identify [--vt N]",
                does: "label each display with its name and its display group",
            }],
            help: || crate::control::identify::USAGE,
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
                    does: "stop vtium on VT N, or on every VT",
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
    /// subcommand's forms with what each does in a column, one blank past
    /// the longest form.
    pub fn lines() -> String {
        let mut out = format!("Usage: {SYNOPSIS}");
        out.push('\n');
        let forms: Vec<(String, &str)> = COMMANDS
            .iter()
            .flat_map(|c| c.forms)
            .map(|f| (format!("vtium {synopsis}", synopsis = f.synopsis), f.does))
            .collect();
        let width = forms.iter().map(|(s, _)| s.len()).max().unwrap_or(0);
        for (synopsis, does) in &forms {
            out.push_str(&format!("       {synopsis:<width$} {does}"));
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // `vtium --help` lists the subcommands from the usage table, with
    // what each does in a column one blank past the longest form.
    #[test]
    fn the_usage_lines_list_each_subcommand_in_a_column() {
        assert_eq!(
            usage::lines(),
            "Usage: vtium [OPTION]... [--login -- COMMAND...]\n       vtium check-config [OPTION]... [FILE]    check the configuration and apply nothing\n       vtium activate-shipped                   activate new resources after an upgrade as root\n       vtium config [COMMAND] [ARG]...          run vtium-config, the font and settings tool\n       vtium blank --vt N                       turn off the displays of vtium on VT N now\n       vtium wake --vt N                        turn on the displays of vtium on VT N\n       vtium reload --vt N                      make vtium on VT N apply vtium.conf again\n       vtium status [--json]                    show what runs on each VT and what each vtium did\n       vtium display-group active NAME [--vt N] make NAME the active display group\n       vtium identify [--vt N]                  label each display with its name and its display group\n       vtium console enable N|--all             run vtium on VT N, or on every VT, from the next start\n       vtium console disable N|--all            stop vtium on VT N, or on every VT\n       vtium console status                     show what runs on each VT\n       vtium console fallback N                 start a login prompt on VT N after vtium failed there\n"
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

    // After the maintainer's wording of 2026-11-10: each unused display
    // names itself and the display group it is configured for, or says it
    // has none.
    #[test]
    fn an_unused_display_says_which_display_group_it_is_configured_for() {
        let desk = Owner {
            head: "desk",
            vts: &[3],
        };
        assert_eq!(
            unused_display(Some(4), "DP-8", Some(&desk)),
            "DP-8 is not configured for VT 4. DP-8 shows display group desk, on VT 3."
        );
        let panel = Owner {
            head: "panel",
            vts: &[2, 3, 5],
        };
        assert_eq!(
            unused_display(Some(4), "HDMI-A-1", Some(&panel)),
            "HDMI-A-1 is not configured for VT 4. HDMI-A-1 shows display group panel, on VTs 2, 3, and 5."
        );
        assert_eq!(
            unused_display(Some(4), "DP-9", None),
            "DP-9 is not configured for any display group."
        );
        assert_eq!(
            unused_display(None, "DP-9", None),
            "DP-9 is not configured for any display group."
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
            "Session ended. vtium does not start the session again. Press Ctrl+Super+↑ to switch to another screen."
        );
    }

    // While another console of the head runs, the notice names the console
    // chord's keys as vtium binds them.
    #[test]
    fn the_ended_session_names_the_keys_that_show_another_console() {
        assert_eq!(
            session_ended_console(&Bindings::default()),
            "Session ended. vtium does not start the session again. Press Ctrl+Super+→ to show another console on this screen."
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
            "Session ended. vtium does not start the session again. Press Alt+n to switch to another screen."
        );
        assert_eq!(
            rescue_no_head("/dev/input/event3", &bound),
            "The rescue key sent keyboard /dev/input/event3 to the active screen until the next boot. No screen is active. Press Alt+n to choose a screen."
        );
        assert_eq!(
            session_ended_console(&bound),
            "Session ended. vtium does not start the session again."
        );
    }

    #[test]
    fn the_label_names_the_display_then_its_head() {
        assert_eq!(display_label("Left monitor", "desk"), "Left monitor · desk");
        assert_eq!(display_label("DP-8", "console"), "DP-8 · console");
    }

    #[test]
    fn the_full_line_names_the_head_and_the_shown_console() {
        assert_eq!(osd_line(true, "desk", 2, 3), "● desk · console 2 of 3");
        assert_eq!(osd_line(false, "panel", 1, 1), "○ panel · console 1 of 1");
    }

    // The banner of a trial belongs to vtium, whichever program asked for
    // the trial, so neither countdown names a program.
    //
    // References:
    // - The UI spec's rules on every screen, rule 5: the banner names no program.
    #[test]
    fn the_trial_s_banners_name_no_program() {
        for banner in [trial(10), preview(10)] {
            assert!(
                !banner.contains("vtium config") && !banner.contains("vtium-config"),
                "{banner}"
            );
        }
    }
}
