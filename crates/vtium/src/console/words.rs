//! What `vtium console` says, in one place, so it can be read and reworded
//! together.

use std::fmt;

use std::fmt::Debug;

use super::advice::{self, Facts, Refusals, SeatBlock};
use super::held::{Holder, Reason};
use super::{Mode, Which};

/// `vtium console`'s usage, which `vtium console --help` and vtium(8) show,
/// and which follows an error in its words.
pub const USAGE: &[&str] = &[
    "Usage: vtium console enable --direct|--seat N|--all | enable [N|--all] | disable N|--all | status | fallback N",
    "",
    "enable makes vtium run on VT N, or on every VT, from its next start. disable reverses enable. N is 1 to 63, or ttyN.",
    "",
    "--direct runs vtium in direct mode. In direct mode, vtium opens the screen and the keyboards itself as root. Where seatd runs and vtium is built with libseat, vtium gets the screen and the keyboards from seatd. --seat runs vtium in seat mode, which gets the screen and the keyboards from logind. Where vtium can split into a root process and a rendering process, seat mode uses vtium-seat-split@.service, and elsewhere vtium-seat@.service.",
    "",
    "enable with no mode changes nothing. enable then shows the mode that fits this machine, and the command to run.",
    "",
    "enable and disable need root. Neither command starts or stops anything now. disable turns off either mode. status shows what runs on each VT.",
    "",
    "vtium-getty@.service runs fallback N when vtium on VT N fails. fallback N starts a login prompt (getty) on VT N, unless the login prompt would stop another program.",
    "",
];

/// The error of `vtium console` given no command.
pub const NO_VERB: &str = "give a command: enable, disable, status or fallback";

/// The error of a `vtium console` word, `word`, that is not UTF-8 text.
pub fn not_utf8(word: impl Debug) -> String {
    format!("{word:?} is not UTF-8 text")
}

/// The error of `vtium console` given a word, `word`, after its command's
/// last.
pub fn extra_word(word: &str) -> String {
    format!("unexpected argument {word}")
}

/// The error of the command `verb` given no VT number and no `--all`.
pub fn needs_which(verb: &str) -> String {
    format!("{verb} needs a VT number or --all")
}

/// The error of `vtium console enable` given both `--direct` and `--seat`.
pub const TWO_MODES: &str = "enable takes one mode: --direct or --seat, not both";

/// The error of `vtium console disable` given a mode, `flag`.
pub fn disable_no_mode(flag: &str) -> String {
    format!(
        "{flag} does not fit here, because disable takes no mode. disable turns off vtium on each VT, in either mode. Give a VT number or --all."
    )
}

/// The mode of the unit whose prefix is `prefix`, in words.
fn mode_of(prefix: &str) -> &'static str {
    mode_name(Mode::of(prefix))
}

/// The unit whose prefix is `prefix` as the words that follow "vtium is
/// enabled" or "vtium runs" in the middle of a sentence: its mode, and on
/// the split's seat unit how vtium runs there.
fn in_unit(prefix: &str) -> String {
    if prefix == super::SEAT_SPLIT {
        "in seat mode, split into a root process and a rendering process,".to_owned()
    } else {
        format!("in {mode_of}", mode_of = mode_of(prefix))
    }
}

/// The name of `mode` in a sentence: direct mode or seat mode.
fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Direct => "direct mode",
        Mode::Seat => "seat mode",
    }
}

/// Why `enable --seat` refuses, and the same command in direct mode.
pub fn seat_cannot_run(block: SeatBlock, which: &str) -> String {
    let why = match block {
        SeatBlock::Build => {
            "Seat mode cannot run with this vtium. Seat mode needs libseat and logind, and this vtium is built without them."
        }
        SeatBlock::Unit => {
            "Seat mode cannot run here, because no systemd unit folder has vtium-seat@.service. A vtium built with libseat and logind installs that unit."
        }
        SeatBlock::Masked => {
            "Seat mode cannot run here, because vtium-seat@.service is masked. vtium does not change a masked unit. To unmask the unit, run systemctl unmask vtium-seat@.service."
        }
        SeatBlock::Pam => {
            "Seat mode cannot run here, because /etc/pam.d/vtium is missing. Seat mode opens the session of vtium with that PAM file. A vtium built with libseat and logind installs the file."
        }
        SeatBlock::Logind => {
            "Seat mode cannot run here, because logind manages no seat0 on this machine (/run/systemd/seats/seat0 is missing)."
        }
    };
    format!(
        "{why} Nothing changed. To turn vtium on in direct mode instead, run vtium console enable --direct {which}."
    )
}

/// The error of `vtium console` given a command it has not, `word`.
pub fn unknown_verb(word: &str) -> String {
    format!("vtium console has no command {word}. Use enable, disable, status or fallback.")
}

/// The error of `vtium console` given an option it has not, `word`.
pub fn unknown_option(word: &str) -> String {
    format!("unknown option {word}")
}

/// The error of a VT number, `word`, that is not one from 1 to the last VT.
pub fn not_a_vt(word: &str) -> String {
    format!(
        "{word} is not a VT number from 1 to {last_vt}",
        last_vt = super::LAST_VT
    )
}

/// What `vtium console enable` says on a machine not started with systemd,
/// where it changes nothing.
pub const NO_SYSTEMD: &str = "nothing to change: this machine does not run systemd (/run/systemd/system is missing). To run vtium on a VT, make your init system start vtium --vt=ttyN --no-switchvt in place of a getty. docs/systemd.md tells how.";

/// The error of a command that changes systemd units, run without root;
/// `words` is the command's words after `vtium console`.
pub fn needs_root(words: &str) -> String {
    format!(
        "this command needs root because the command changes systemd units. For example: sudo vtium console {words}"
    )
}

/// The error of a mode whose unit, `prefix`@.service, no systemd unit
/// directory has.
pub fn not_installed(prefix: &str) -> String {
    format!(
        "{prefix}@.service, the unit of {mode_of}, is not installed. No systemd unit folder has the unit. The vtium package installs the unit in /usr/lib/systemd/system.",
        mode_of = mode_of(prefix)
    )
}

/// The error of a `systemctl` call, `line`, that vtium could not run,
/// because of `why`.
pub fn cannot_run(line: &str, why: &str) -> String {
    format!("cannot run systemctl {line}: {why}")
}

/// The error of a `systemctl` call, `line`, that failed, with what it said
/// on its standard error, `stderr`, and that the steps after it were not
/// done.
pub fn failed(line: &str, stderr: &str) -> String {
    let said = stderr.trim_end();
    let mut text = format!("systemctl {line} failed");
    if !said.is_empty() {
        text.push(':');
        text.push('\n');
        text.push_str(said);
    }
    text.push('\n');
    text.push_str("vtium did not do the steps after that command. To finish the change, run the same command again. To reverse the change, run the opposite command (enable or disable).");
    text
}

/// The line `vtium console` prints before each `systemctl` call, `line`, it
/// makes.
pub fn running(line: &str) -> String {
    format!("vtium runs systemctl {line}")
}

/// The line `vtium console` prints before it links `path` to `to`.
pub fn linking(path: &str, to: &str) -> String {
    format!("vtium links {path} to {to}")
}

/// The line `vtium console` prints before it removes `path`.
pub fn removing(path: &str) -> String {
    format!("vtium removes {path}")
}

/// The line `vtium console` prints before it records `what` in `path`, for
/// `disable` to restore.
pub fn recorded(what: &str, path: &str) -> String {
    format!("vtium records {what} in {path}")
}

/// The error of a file, `path`, that `vtium console` cannot write, because
/// of `why`.
pub fn cannot_write(path: &str, why: &str) -> String {
    format!("cannot write {path}: {why}")
}

/// The error of a file, `path`, that `vtium console` cannot remove, because
/// of `why`.
pub fn cannot_remove(path: &str, why: &str) -> String {
    format!("cannot remove {path}: {why}")
}

/// What [`recorded`] records for VT `n`: that its getty was enabled, linked
/// to `to`.
pub fn getty_unit(n: u16, to: &str) -> String {
    format!("that getty@tty{n}.service was enabled (linked to {to})")
}

/// What [`recorded`] records for VT `n`: that no getty was enabled there.
pub fn no_getty(n: u16) -> String {
    format!("that no getty was enabled on VT {n}")
}

/// What [`recorded`] records for `enable --all`: where autovt@.service
/// pointed.
pub const TEMPLATE_WHAT: &str = "where autovt@.service pointed";

/// Why `enable N` refuses VT `n`, where kmscon runs; `own_link` when VT `n`
/// has an autovt link of its own that `disable` does not remove.
pub fn kmscon_holds(n: u16, own_link: bool) -> String {
    let link = if own_link {
        format!(
            " Then run rm /etc/systemd/system/autovt@tty{n}.service, because disable does not remove that link."
        )
    } else {
        String::new()
    };
    format!(
        "kmscon (kmsconvt@tty{n}.service) runs on VT {n}. To free the VT, run systemctl disable --now kmsconvt@tty{n}.service. That command ends every session on VT {n}.{link}"
    )
}

/// Why `enable --all` refuses where kmscon runs on every VT.
pub const KMSCON_TEMPLATE: &str = "kmscon runs on every VT, because autovt@.service links to kmsconvt@.service. vtium can take every VT only on a machine without kmscon. systemctl disable kmsconvt@.service removes the links of kmscon. To run vtium beside kmscon, give vtium one VT with vtium console enable N.";

/// What `enable --all` says of VT `n`, which it leaves to kmscon.
pub fn kept_kmscon(n: u16) -> String {
    format!(
        "VT {n} stays with kmscon (kmsconvt@tty{n}), because kmscon is enabled, linked or active there. To free VT {n}, run systemctl disable --now kmsconvt@tty{n}.service. That command ends every session on VT {n}."
    )
}

/// Why `enable --all` leaves /etc/systemd/system/autovt@.service alone: it
/// is a file, not a link.
pub const TEMPLATE_NOT_LINK: &str = "vtium does not replace /etc/systemd/system/autovt@.service, because that path is a file and not a link. Someone wrote that file on purpose.";

/// Why `enable N` refuses VT `n`, where a development build of vtium runs.
pub fn dev_holds(n: u16) -> String {
    format!(
        "a development build of vtium (vtium-dev@tty{n}.service) runs on VT {n}. To free VT {n}, run make vt-uninstall VT={n}."
    )
}

/// Why `enable N` refuses VT `n`, whose unit of the mode `prefix` is
/// masked.
pub fn masked(n: u16, prefix: &str) -> String {
    format!(
        "{prefix}@tty{n}.service is masked, and vtium does not change a masked unit. To unmask the unit, run systemctl unmask {prefix}@tty{n}.service."
    )
}

/// Why `enable N` refuses VT `n`, whose own autovt link points to `to`.
pub fn own_link_elsewhere(n: u16, to: &str) -> String {
    format!(
        "vtium console cannot enable vtium on VT {n}, because /etc/systemd/system/autovt@tty{n}.service links to {to}. To give VT {n} to vtium, remove that link first."
    )
}

/// Why `enable N` leaves VT `n`'s own autovt unit alone: it is a file, not
/// a link.
pub fn own_link_not_link(n: u16) -> String {
    format!(
        "vtium does not replace /etc/systemd/system/autovt@tty{n}.service, because that path is a file and not a link. Someone wrote that file on purpose."
    )
}

/// What `enable N` says when VT `n` has the unit whose prefix is `prefix`
/// already.
pub fn already_given(n: u16, prefix: &str) -> String {
    format!(
        "vtium is already enabled {in_unit} on VT {n}. Nothing changed.",
        in_unit = in_unit(prefix)
    )
}

/// What `enable` says for a VT it moved to the unit whose prefix is `to`
/// from the unit whose prefix is `from`: from the other mode, or from seat
/// mode's other unit.
pub fn moved(n: u16, from: &str, to: &str) -> String {
    if Mode::of(from) != Mode::of(to) {
        let (from, to) = (mode_of(from), mode_of(to));
        return format!(
            "VT {n} moves from {from} to {to}. vtium console disables the unit of {from} there."
        );
    }
    let how = if to == super::SEAT_SPLIT {
        "on which vtium splits into a root process and a rendering process"
    } else {
        "on which vtium runs as one process"
    };
    format!(
        "VT {n} moves to {to}@tty{n}.service, {how}. vtium console disables {from}@tty{n}.service there."
    )
}

/// What `enable N` says once VT `n` is vtium's on the unit whose prefix
/// is `unit`; `running` when vtium runs on VT `n` on that unit already, so
/// there is nothing to start and no getty to stop.
pub fn given(n: u16, unit: &str, running: bool) -> String {
    let switch = match n {
        // logind never starts a console on VT 1.
        1 => String::new(),
        super::RESERVED_VT if running => String::new(),
        super::RESERVED_VT => format!(
            " logind also starts vtium when you switch to VT {n}, logind's reserved VT. logind then stops a login prompt that waits there, but no session ends."
        ),
        _ => {
            format!(" logind also starts vtium when you switch to VT {n} while nothing runs there.")
        }
    };
    let now = if running {
        " vtium already runs there.".to_owned()
    } else {
        format!(
            " To start vtium now, run systemctl start {unit}@tty{n}.service. That command ends every session on VT {n}."
        )
    };
    format!(
        "vtium is enabled {in_unit} on VT {n}. systemd starts vtium there at the next boot.{switch}{now}",
        in_unit = in_unit(unit)
    )
}

/// What `disable N` says when vtium was not enabled on VT `n`.
pub fn not_given(n: u16) -> String {
    format!("vtium is not enabled on VT {n}. Nothing changed.")
}

/// What `disable N` says; `running` names the units of vtium that run on
/// VT `n`.
pub fn taken_back(n: u16, running: &[String]) -> String {
    let stop = match running.first() {
        Some(unit) => format!(
            " vtium stays on VT {n} until vtium stops. To stop vtium now, run systemctl stop {unit}. That command ends every session on VT {n}."
        ),
        None => String::new(),
    };
    format!("vtium is disabled on VT {n} from its next start.{stop}")
}

/// What `disable N` adds when autovt@.service still links to vtium's unit
/// `unit`, so that logind still starts vtium on VT `n`.
pub fn template_still_vtium(n: u16, unit: &str) -> String {
    format!(
        "logind still starts vtium on VT {n}, because /etc/systemd/system/autovt@.service links to {unit}@.service. To remove vtium from autovt@.service, run vtium console disable --all."
    )
}

/// What `enable --all` says when every VT it would claim has the unit
/// whose prefix is `prefix` already.
pub fn already_all(prefix: &str) -> String {
    format!(
        "vtium is already enabled {in_unit} on every VT. Nothing changed.",
        in_unit = in_unit(prefix)
    )
}

/// VT numbers as a person reads them: "VT 4", "VTs 4 and 5", or "VTs 2,
/// 3, 4, and 5".
fn vt_list(vts: &[u16]) -> String {
    match vts {
        [] => String::new(),
        [n] => format!("VT {n}"),
        [a, b] => format!("VTs {a} and {b}"),
        [first @ .., last] => {
            let first: Vec<String> = first.iter().map(u16::to_string).collect();
            format!("VTs {first}, and {last}", first = first.join(", "))
        }
    }
}

/// What `enable --all` says once it is done, on the unit whose prefix is
/// `unit`: `at_boot` names the VTs from 1 to 6 that systemd starts vtium
/// on at boot, `switched` the VTs from 2 to 5 that logind starts it on at
/// a switch instead, and `vt6` whether logind starts vtium on VT 6, its
/// reserved VT, at the next switch there.
pub fn given_all(unit: &str, at_boot: &[u16], switched: &[u16], vt6: bool) -> String {
    let boot = if at_boot.is_empty() {
        " systemd starts vtium at boot on no VT, because other programs hold VTs 1 to 6.".to_owned()
    } else {
        format!(
            " systemd starts vtium at boot on {vt_list}, and vtium holds those VTs open from boot.",
            vt_list = vt_list(at_boot)
        )
    };
    let switch = if switched.is_empty() {
        String::new()
    } else {
        format!(
            " On {vt_list}, logind starts vtium when you switch there while nothing runs there.",
            vt_list = vt_list(switched)
        )
    };
    let now = if at_boot.is_empty() {
        String::new()
    } else {
        format!(
            " To start vtium now on one of those VTs, run systemctl start {unit}@ttyN.service, with the number of that VT as N. That command ends every session on that VT."
        )
    };
    let six = if vt6 {
        format!(
            " On VT {reserved_vt}, logind's reserved VT, logind starts vtium the next time you switch to that VT. logind then stops a login prompt that waits there, but no session ends.",
            reserved_vt = super::RESERVED_VT
        )
    } else {
        String::new()
    };
    format!(
        "vtium is enabled {in_unit} on every VT from its next start.{boot}{switch} A login prompt that runs now keeps its VT until it stops.{six}{now}",
        in_unit = in_unit(unit)
    )
}

/// The line `status` prints under its table for the VTs from 2 to 5 that
/// nothing holds open at boot while the template link names vtium.
pub fn not_held_at_boot(vts: &[u16], mode: Mode) -> String {
    let them = if vts.len() == 1 {
        "that VT"
    } else {
        "those VTs"
    };
    format!(
        "vtium does not start at boot on {vt_list}. Until you switch to {them}, nothing holds {them} open, and a display manager can put a desktop session there. To start vtium at boot on {them}, run sudo vtium console enable {flag} --all. The command names each VT that it leaves to another console.",
        vt_list = vt_list(vts),
        flag = mode.flag()
    )
}

/// The error of a mode whose template unit, `prefix`@.service, is masked.
pub fn template_masked(prefix: &str) -> String {
    format!(
        "{prefix}@.service is masked, and vtium does not change a masked unit. To unmask the unit, run systemctl unmask {prefix}@.service."
    )
}

/// Who holds a VT, in words: "the display manager sddm.service", "the
/// graphical session of aaron (sddm, wayland)", "the program
/// /usr/lib/Xorg (process 1207, in sddm.service)".
fn who(holder: &Holder) -> String {
    match holder {
        Holder::Unit {
            unit,
            display_manager: true,
            ..
        } => format!("the display manager {unit}"),
        Holder::Unit { unit, .. } => unit.clone(),
        Holder::Console { unit } => format!("another console, {unit},"),
        Holder::Process {
            pid,
            program,
            unit: Some(unit),
        } => format!("the program {program} (process {pid}, in {unit})"),
        Holder::Process { pid, program, .. } => format!("the program {program} (process {pid})"),
        Holder::Session {
            user,
            service,
            kind,
        } if kind == "greeter" => format!("the greeter of {user} ({service})"),
        Holder::Session {
            user,
            service,
            kind,
        } => format!("the graphical session of {user} ({service}, {kind})"),
    }
}

/// What holds VT `n` and why, a clause for each holder: "the greeter of
/// sddm (sddm-greeter) uses VT 1 now".
fn holders(n: u16, list: &[Holder]) -> String {
    list.iter()
        .map(|h| match h {
            Holder::Unit { reason, .. } => {
                format!("{who} uses VT {n} at boot{reason_tail}", who = who(h), reason_tail = reason_tail(n, reason))
            }
            Holder::Process { .. } => format!("{who} uses VT {n} now: /dev/tty{n} is its controlling terminal, the terminal that the kernel ties its session to", who = who(h)),
            _ => format!("{who} uses VT {n} now", who = who(h)),
        })
        .collect::<Vec<_>>()
        .join("; and ")
}

/// Why a unit uses VT `n` at boot, as the end of a sentence.
fn reason_tail(n: u16, reason: &Reason) -> String {
    match reason {
        Reason::Convention => ": a display manager is enabled. By convention, VT 1 belongs to the display manager and its login prompt, whatever VT the display manager uses now".to_owned(),
        Reason::Conflicts => format!(
            ": its unit lists getty@tty{n}.service in Conflicts=, and takes the VT from the login prompt"
        ),
        Reason::TtyPath => format!(": its unit runs on /dev/tty{n} (TTYPath=)"),
        Reason::Instance => ": the unit is enabled at boot on that VT".to_owned(),
        Reason::Configured(s) => format!(" because of {source}: {effect}", source = s.source, effect = s.effect),
    }
}

/// Why `enable N` refuses VT `n`, where the graphical programs `list` run.
pub fn graphics_hold(n: u16, list: &[Holder]) -> String {
    format!(
        "{holders}. vtium console does not enable vtium on VT {n}, because vtium must never take the VT or the display away. Give vtium another VT.",
        holders = holders(n, list)
    )
}

/// What SDDM's settings say, in words.
pub mod sddm {
    /// Where SDDM's MinimumVT comes from: its value, `n`, in the file
    /// `file`.
    pub fn setting(n: u16, file: &str) -> String {
        format!("MinimumVT={n} in {file}")
    }

    pub fn minimum_vt(vt: u16) -> String {
        format!("SDDM before 0.20 starts its login screen on VT {vt} or the first free VT after it")
    }
}

/// What LightDM's settings say, in words.
pub mod lightdm {
    pub const DEFAULT: &str = "LightDM's built-in minimum-vt=7, which no file changes";

    pub fn effect(vt: u16) -> String {
        format!("LightDM starts its first login screen on VT {vt}")
    }

    /// Where LightDM's minimum-vt comes from: its value, `value`, in the
    /// file `file`.
    pub fn setting(value: &str, file: &str) -> String {
        format!("minimum-vt={value} in {file}")
    }

    pub fn not_a_number(value: &str, file: &str) -> String {
        format!("minimum-vt={value} in {file}, which LightDM reads as 1")
    }
}

/// What greetd's settings say, in words.
pub mod greetd {
    pub fn effect(vt: u16) -> String {
        format!("greetd runs its login screen on VT {vt}")
    }

    pub fn current() -> String {
        "greetd runs its login screen on the VT that is on screen when greetd starts, which is VT 1 at boot"
            .to_owned()
    }

    /// Where greetd's VT comes from: the `vt` setting's value, `value`,
    /// in its configuration file `file`.
    pub fn setting(value: &str, file: &str) -> String {
        format!("vt = {value} in {file}")
    }

    pub fn command_line(value: &str, unit: &str) -> String {
        format!("--vt {value} on the ExecStart= line of {unit}")
    }
}

/// Why `enable --all` refuses while the graphical programs `list` run on
/// logind's reserved VT, `n`.
pub fn graphics_on_reserved_vt(n: u16, list: &[Holder]) -> String {
    format!(
        "{holders}. VT {n} is logind's reserved VT. logind starts autovt@tty{n}.service each time you switch to VT {n}, even while the VT is in use. If autovt@.service linked to vtium, vtium would start there beside that program. Move that program to another VT, or give vtium one VT at a time with vtium console enable N.",
        holders = holders(n, list)
    )
}

/// Who is logged in on a VT, in words: "the login session of carol
/// (login, tty)".
fn logins(list: &[Holder]) -> String {
    list.iter()
        .map(|h| match h {
            Holder::Session {
                user,
                service,
                kind,
            } => format!("the login session of {user} ({service}, {kind})"),
            other => who(other),
        })
        .collect::<Vec<_>>()
        .join(" and ")
}

/// Why a VT cannot be given to vtium while `what` is on VT `n`, logind's
/// reserved VT, and what to do: the `cause`, which says what the next
/// switch to VT `n` would do, then the `fix`, each a whole message.
fn reserved_vt(cause: String, fix: String) -> String {
    format!("{cause} {fix}")
}

/// Why `enable` refuses while the login sessions `list` run on logind's
/// reserved VT, `n`; `all` when the command was `enable --all`.
pub fn login_on_reserved_vt(n: u16, list: &[Holder], all: bool) -> String {
    let who = logins(list);
    let run = if list.len() > 1 { "run" } else { "runs" };
    let cause = if all {
        format!(
            "{who} {run} on VT {n}, logind's reserved VT. logind starts autovt@tty{n}.service each time you switch to VT {n}, even while the VT is in use. With autovt@.service linked to vtium, the next switch to VT {n} would start vtium there. vtium would then stop the login prompt and end every session on the VT."
        )
    } else {
        format!(
            "{who} {run} on VT {n}, logind's reserved VT. logind starts autovt@tty{n}.service each time you switch to VT {n}, even while the VT is in use. With autovt@tty{n}.service linked to vtium, the next switch to VT {n} would start vtium there. vtium would then stop the login prompt and end every session on the VT."
        )
    };
    let fix = format!(
        "Log out of VT {n} first. The login prompt then only waits, and nothing ends when the login prompt stops."
    );
    reserved_vt(cause, fix)
}

/// Why `enable` refuses VT `n`, logind's reserved VT, for the unit whose
/// prefix is `unit` while vtium runs there on its unit `other`.
pub fn other_mode_on_reserved_vt(n: u16, other: &str, unit: &str) -> String {
    let cause = format!(
        "vtium runs {in_unit} on VT {n} ({other}@tty{n}.service). VT {n} is logind's reserved VT. logind starts autovt@tty{n}.service each time you switch to VT {n}, even while the VT is in use. After this change, the next switch to VT {n} would start vtium {in_unit2} there. The new vtium would stop vtium {in_unit3} and end every session on VT {n}, with the logins on VT {n}. Nothing changed.",
        in_unit = in_unit(other),
        in_unit2 = in_unit(unit),
        in_unit3 = in_unit(other)
    );
    let fix = format!(
        "When nobody needs a session on VT {n} any more, go to another VT and run systemctl stop {other}@tty{n}.service. Then run this command again."
    );
    reserved_vt(cause, fix)
}

/// Why `enable --all` refuses while kmscon runs on logind's reserved VT,
/// `n`.
pub fn kmscon_on_reserved_vt(n: u16) -> String {
    let cause = format!(
        "kmscon (kmsconvt@tty{n}.service) is enabled or active on VT {n}, logind's reserved VT. logind starts autovt@tty{n}.service each time you switch to VT {n}, even while the VT is in use. With autovt@.service linked to vtium, the next switch to VT {n} would start vtium there and stop kmscon."
    );
    let fix = format!(
        "To free VT {n}, run systemctl disable --now kmsconvt@tty{n}.service, which ends every session on VT {n}. To keep VT {n} for kmscon, give VT {n} a link of its own: ln -s /usr/lib/systemd/system/kmsconvt@.service /etc/systemd/system/autovt@tty{n}.service."
    );
    reserved_vt(cause, fix)
}

/// Why `enable --all` refuses while a development build of vtium runs on
/// logind's reserved VT, `n`.
pub fn dev_on_reserved_vt(n: u16) -> String {
    let cause = format!(
        "a development build of vtium (vtium-dev@tty{n}.service) is enabled or active on VT {n}, logind's reserved VT. logind starts autovt@tty{n}.service each time you switch to VT {n}, even while the VT is in use. With autovt@.service linked to vtium, the next switch to VT {n} would start vtium there and stop the development build."
    );
    let fix = format!("To free VT {n}, run make vt-uninstall VT={n}.");
    reserved_vt(cause, fix)
}

/// Why `disable --all` leaves VT `n`, whose vtium unit is masked, still
/// running vtium; `reserved` when VT `n` is logind's reserved VT.
pub fn masked_under_template(n: u16, reserved: bool) -> String {
    let when = if reserved {
        format!("each time you switch to VT {n}, logind's reserved VT, even while the VT is in use")
    } else {
        format!(
            "when you switch to VT {n} while nothing runs there, because no getty is enabled there to hold the VT"
        )
    };
    format!(
        "Nothing changed. vtium@tty{n}.service is masked, but a mask does not apply to a unit that systemd loads through a link. With autovt@.service linked to vtium, logind would still start vtium {when}. Unmask the unit with systemctl unmask vtium@tty{n}.service. Or give VT {n} its own link, /etc/systemd/system/autovt@tty{n}.service, to the console that VT {n} should have."
    )
}

/// What `disable --all` says of VT `n`, whose vtium unit is masked; `getty`
/// when its login prompt is masked too.
pub fn kept_masked(n: u16, getty: bool) -> String {
    let getty = if getty {
        " and keeps its login prompt"
    } else {
        ""
    };
    format!(
        "VT {n} is unchanged{getty}, because vtium@tty{n}.service is masked. To unmask the unit, run systemctl unmask vtium@tty{n}.service."
    )
}

/// What `disable --all` says of VT `n`, whose vtium unit is masked while
/// its own autovt link points to vtium.
pub fn kept_masked_own_link(n: u16) -> String {
    format!(
        "VT {n} is unchanged, and still runs vtium. vtium@tty{n}.service is masked, but VT {n}'s own link, /etc/systemd/system/autovt@tty{n}.service, points to vtium@.service. A mask does not apply to a unit that systemd loads through a link. To take VT {n} back from vtium, run vtium console disable {n}."
    )
}

/// What `enable --all` says of VT `n`, which it leaves to the graphical
/// programs `list`.
pub fn kept_graphics(n: u16, list: &[Holder]) -> String {
    format!(
        "VT {n} is unchanged: {holders}.",
        holders = holders(n, list)
    )
}

/// What holds a VT, in a cell of `status`'s table: "display manager
/// (sddm.service)", "cage@tty1", "login screen of sddm (sddm-greeter)",
/// "/usr/lib/Xorg (sddm.service)".
pub fn holder_cell(h: &Holder) -> String {
    match h {
        Holder::Unit {
            unit,
            display_manager: true,
            ..
        } => format!("display manager ({unit})"),
        Holder::Unit { unit, .. } | Holder::Console { unit } => {
            unit.strip_suffix(".service").unwrap_or(unit).to_owned()
        }
        Holder::Process {
            program,
            unit: Some(unit),
            ..
        } => format!("{program} ({unit})"),
        Holder::Process { pid, program, .. } => format!("{program} (process {pid})"),
        Holder::Session {
            user,
            service,
            kind,
        } if kind == "greeter" => format!("login screen of {user} ({service})"),
        Holder::Session {
            user,
            service,
            kind,
        } => format!("graphical session of {user} ({service}, {kind})"),
    }
}

/// Why VT `n` is held, a line under `status`'s table.
pub fn status_held(n: u16, list: &[Holder]) -> String {
    format!("VT {n}: {holders}.", holders = holders(n, list))
}

/// Why `enable` refuses when it cannot ask logind which graphical sessions
/// run: the `loginctl` call `line` failed because of `why`.
pub fn cannot_ask_logind(line: &str, why: &str) -> String {
    format!(
        "vtium console cannot ask logind which graphical sessions run (loginctl {line}: {why}). vtium console cannot tell which VTs those sessions use, and enables vtium on no VT."
    )
}

/// The line of `vtium console status` that names the display manager, `dm`.
pub fn status_display_manager(dm: &str) -> String {
    format!(
        "The display manager is {dm} (/etc/systemd/system/display-manager.service links to {dm})."
    )
}

/// What `enable --all` says of VT `n`, which it leaves to a development
/// build of vtium.
pub fn kept_dev(n: u16) -> String {
    format!(
        "VT {n} stays with the development build of vtium (vtium-dev@tty{n}). To free VT {n}, run make vt-uninstall VT={n}."
    )
}

/// What `enable --all` says of VT `n`, whose own autovt link points to the
/// unit `unit`.
pub fn kept_own_link(n: u16, unit: &str) -> String {
    format!(
        "VT {n} stays with {unit}@tty{n}, because its own link, /etc/systemd/system/autovt@tty{n}.service, points to {unit}@.service."
    )
}

/// What `enable --all` says of VT `n`, above VT 6, whose login prompt it
/// keeps.
pub fn kept_high_getty(n: u16) -> String {
    format!(
        "VT {n} keeps its login prompt (getty@tty{n}), because logind starts consoles by itself only on VTs 1 to 6. To give VT {n} to vtium, run vtium console enable {n}."
    )
}

/// What `disable --all` says when vtium was enabled on no VT.
pub const NOT_GIVEN_ANY: &str = "vtium is not enabled on any VT. Nothing changed.";

/// What `disable --all` says once it is done.
pub const TAKEN_BACK_ALL: &str = "vtium is disabled on every VT from its next start. vtium console enables again the login prompts that vtium replaced. autovt@.service points again where it pointed before.";

/// What `disable` adds for the VTs `vts`, where vtium still runs until it
/// stops.
pub fn still_running(vts: &[u16]) -> String {
    let list = vts
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "vtium stays on VT {list} until vtium stops. To stop vtium now, run systemctl stop with the unit that runs there: vtium@ttyN.service, or in seat mode vtium-seat@ttyN.service or vtium-seat-split@ttyN.service. That command ends every session on that VT."
    )
}

/// The line of `vtium console status` when no unit directory has
/// autovt@.service.
pub fn template_none() -> String {
    "On a VT with no link of its own, logind starts nothing, because no unit folder has autovt@.service."
        .to_owned()
}

/// The line of `vtium console status` when autovt@.service is a unit file,
/// not a link.
pub fn template_not_link() -> String {
    "On a VT with no link of its own, logind starts autovt@.service, which is a unit file, not a link."
        .to_owned()
}

/// The line of `vtium console status` that says what autovt@.service,
/// linked to the unit `unit`, starts.
pub fn template_names(unit: &str) -> String {
    let who = match unit {
        "vtium" => "vtium in direct mode",
        "vtium-seat" => "vtium in seat mode",
        "vtium-seat-split" => {
            "vtium in seat mode, split into a root process and a rendering process"
        }
        "getty" => "a login prompt (getty)",
        "kmsconvt" => "kmscon",
        "vtium-dev" => "the development build of vtium",
        _ => "another console",
    };
    format!(
        "On a VT with no link of its own, logind starts {who}: autovt@.service links to {unit}@.service."
    )
}

/// The column headings of `vtium console status`'s table.
pub const STATUS_HEADER: [&str; 4] = ["VT", "at boot", "when switched to", "running"];

/// A cell of `vtium console status`'s table: vtium's unit on VT `n` is
/// masked.
pub fn masked_cell(n: u16) -> String {
    format!("vtium@tty{n} masked")
}

/// A cell of `vtium console status`'s table: what `disable` would restore,
/// from `record`.
pub fn recorded_cell(record: &super::Record) -> &'static str {
    match record {
        super::Record::NoGetty => "no getty to restore",
        _ => "getty to restore",
    }
}

/// The error of `vtium console fallback` given `--all` or no VT.
pub fn fallback_one_vt() -> String {
    "fallback needs one VT number: the VT where vtium failed".to_owned()
}

/// Why `vtium console fallback` starts no login prompt on VT `n`: it cannot
/// tell what starting one would stop, because of `why`.
pub fn fallback_cannot_tell(n: u16, why: &str) -> String {
    format!(
        "vtium on VT {n} failed. VT {n} has no console now. vtium starts no login prompt, because vtium cannot tell whether getty@tty{n}.service would stop another program. {why}"
    )
}

/// The reason [`fallback_cannot_tell`] gives when `systemctl show` did not
/// report the states of `units`.
pub fn fallback_short_answer(units: &[String]) -> String {
    format!(
        "systemctl show did not report the state of {units}.",
        units = units.join(", ")
    )
}

/// Why `vtium console fallback` starts no login prompt on VT `n`: starting
/// one would stop the units `units`.
pub fn fallback_held_back(n: u16, units: &[super::fallback::UnitState]) -> String {
    let list = units
        .iter()
        .map(|u| {
            let mut state = vec![u.active.clone()];
            if !u.file.is_empty() {
                state.push(u.file.clone());
            }
            if !u.job.is_empty() {
                state.push(format!("job {job}", job = u.job));
            }
            format!("{id} ({state})", id = u.id, state = state.join(", "))
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "vtium on VT {n} failed. VT {n} has no console now. vtium starts no login prompt, because getty@tty{n}.service would stop {list}. Log in on another VT or over ssh. Then restart vtium with systemctl restart vtium@tty{n}.service."
    )
}

/// What `vtium console fallback` says as it starts a login prompt on VT
/// `n`.
pub fn fallback_starting(n: u16) -> String {
    format!(
        "vtium on VT {n} failed. vtium starts a login prompt (getty@tty{n}.service) in its place. The login prompt stops no other program."
    )
}

/// What plain `enable` says: what vtium finds on this machine, the mode it
/// recommends and why, whether seat mode can run, why `enable` would
/// refuse `which`, the VT named or `--all`, in a mode, and the command that
/// turns the recommended mode on for `which` where `enable` would not
/// refuse it, with `sudo` before it when the user is not root.
pub fn advice(facts: &Facts, which: Which, refusals: &Refusals, sudo: bool) -> Vec<String> {
    let sudo = if sudo { "sudo " } else { "" };
    let word = super::which_word(which);
    let mut lines = vec![
        "vtium console enable turns nothing on without a mode. vtium console finds these facts on this machine:".to_owned(),
        "- systemd runs as PID 1, so vtium console can turn vtium on.".to_owned(),
        if facts.seat0 {
            "- logind runs and manages seat0.".to_owned()
        } else {
            "- logind manages no seat0 here (/run/systemd/seats/seat0 is missing).".to_owned()
        },
        if facts.seat_build {
            "- This vtium is built with libseat and logind, which seat mode needs.".to_owned()
        } else {
            "- This vtium is built without libseat and logind, which seat mode needs.".to_owned()
        },
    ];
    if let Some(dm) = &facts.display_manager {
        lines.push(format!(
            "- The display manager {dm} is enabled. VT 1 and the other VTs that {dm} holds stay with {dm}."
        ));
    }
    let mode = advice::recommend(facts);
    lines.push(String::new());
    lines.push(match mode {
        Mode::Direct => "vtium recommends direct mode for this machine. In direct mode, vtium opens the screen and the keyboards itself. Each login at vtium's prompt gets an active logind session on seat0, as a login at a getty does. Sound, removable disks and the actions that polkit allows the active session then work as usual.".to_owned(),
        Mode::Seat => "vtium recommends seat mode for this machine.".to_owned(),
    });
    lines.push(match advice::seat_block(facts) {
        None => {
            let cost = "Seat mode can also run here. In seat mode, vtium gets the screen, the keyboards and the VT switches from logind. Each login gets a logind session with no seat. polkit treats that session as inactive, and udev gives that session no devices, such as sound cards.";
            match refusals.seat {
                None => format!("{cost} To use seat mode, run {sudo}vtium console enable --seat {word}."),
                Some(_) => cost.to_owned(),
            }
        }
        Some(SeatBlock::Build) => "Seat mode cannot run with this vtium, because this vtium is built without libseat and logind.".to_owned(),
        Some(SeatBlock::Unit) => "Seat mode cannot run here, because no systemd unit folder has vtium-seat@.service.".to_owned(),
        Some(SeatBlock::Masked) => "Seat mode cannot run here, because vtium-seat@.service is masked.".to_owned(),
        Some(SeatBlock::Pam) => "Seat mode cannot run here, because /etc/pam.d/vtium is missing. Seat mode opens the session of vtium with that PAM file.".to_owned(),
        Some(SeatBlock::Logind) => "Seat mode cannot run here, because logind manages no seat0.".to_owned(),
    });
    let what = match which {
        Which::Vt(n) => format!("VT {n}"),
        Which::All => "every VT".to_owned(),
    };
    let refused: Vec<(String, &String)> = match (&refusals.direct, &refusals.seat) {
        (Some(direct), Some(seat)) if direct == seat => vec![("in either mode".to_owned(), direct)],
        (direct, seat) => [(Mode::Direct, direct), (Mode::Seat, seat)]
            .into_iter()
            .filter_map(|(m, why)| {
                why.as_ref()
                    .map(|why| (format!("in {mode_name}", mode_name = mode_name(m)), why))
            })
            .collect(),
    };
    if !refused.is_empty() {
        lines.push(String::new());
        for (how, why) in refused {
            lines.push(format!(
                "vtium console enable refuses to give vtium {what} {how} now, for this reason:"
            ));
            lines.push(format!("  {why}"));
        }
        lines.push("To see which VTs are free, run vtium console status.".to_owned());
    }
    let offered = match mode {
        Mode::Direct => &refusals.direct,
        Mode::Seat => &refusals.seat,
    };
    if offered.is_none() {
        lines.push(String::new());
        lines.push(format!(
            "To turn vtium on in {mode_name}, run:",
            mode_name = mode_name(mode)
        ));
        lines.push(format!(
            "  {sudo}vtium console enable {flag} {word}",
            flag = mode.flag()
        ));
    }
    lines
}

/// Text that `Verb::words` shows or passes on.
pub fn enable(flag: impl fmt::Display, which_word: impl fmt::Display) -> String {
    format!("enable {flag} {which_word}")
}

/// Text that `Verb::words` shows or passes on.
pub fn enable_2(which_word: impl fmt::Display) -> String {
    format!("enable {which_word}")
}

/// Text that `Verb::words` shows or passes on.
pub fn disable(which_word: impl fmt::Display) -> String {
    format!("disable {which_word}")
}

/// Text that `Verb::words` shows or passes on.
pub fn fallback_n(n: impl fmt::Display) -> String {
    format!("fallback {n}")
}

/// An error that `parse_words` gives.
pub fn enable_3(flag: impl fmt::Display) -> String {
    format!("enable {flag}")
}

/// The error line of a `vtium console` command, `verb`, that stopped
/// because of `why`.
pub fn stopped<R>(
    verb: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("vtium console {verb}: {why}"))
}

/// The error line of a `vtium console` command line that vtium cannot
/// read, because of `e`. The usage follows it.
pub fn refused(e: impl fmt::Display) -> String {
    format!("vtium console: {e}")
}
