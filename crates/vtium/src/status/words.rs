//! Words of `vtium status`: its usage, the line that says why it prints no
//! table, and the block it prints for each VT's state file: who runs
//! there, the policy, the active head, each device and where it went, the
//! guards that acted, and each head with its displays and keyboards.

use vtium_settings::state::Unread;

/// `vtium status`'s usage, which `vtium status --help` and vtium(8) show.
pub const USAGE: &[&str] = &[
    "Usage: vtium status [--json]",
    "Shows which program each VT runs, and what each running vtium did with the connected displays and input devices. For each device, vtium status shows the rule that placed the device and where the device went. vtium status also shows the active display group, the guards that acted, and the keyboards that reach each display group. Any user may run vtium status. With --json, vtium status prints what each running vtium did as one JSON object, without the table of the VTs. vtium console status prints the table alone.",
    "",
];

/// The line in place of the table of the VTs, on a host booted without
/// systemd.
pub const NO_TABLE: &str = "This host does not run systemd, so vtium status cannot show which program each VT runs. vtium status shows only what each running vtium did.";

/// The line when no VT has a state file.
pub const NO_STATE_FILES: &str = "No running vtium has written a state file in /run/vtium, so vtium status has nothing more to show.";

/// The line for a VT whose state file could not be read, with `vt` and
/// `why`.
pub fn state_unread(vt: u16, why: &str) -> String {
    format!("VT {vt}: vtium status cannot read its state file: {why}")
}

/// Why a state file could not be read, as [`state_unread`] says it.
pub fn unread(why: &Unread) -> String {
    match why {
        Unread::NotJson => "the file is not a state file.".to_owned(),
        Unread::Version(v) => format!("the file has version {v}, which this vtium does not know."),
        Unread::Missing(key) => format!("the file has no {key}."),
    }
}

/// The line for a VT whose state file names a process that is not a
/// running vtium, with `vt` and `pid`.
pub fn not_running(vt: u16, pid: u32) -> String {
    format!(
        "VT {vt}: vtium does not run there. The last state file of that vtium, from process {pid}, is out of date, so vtium status does not show the file."
    )
}

/// The first line of a VT's block: the VT `vt` runs vtium as process
/// `pid`, which the service manager `supervisor` starts again.
pub fn runs(vt: u16, pid: u32, supervisor: &str) -> String {
    format!("VT {vt}: vtium runs as process {pid}, and its service manager is {supervisor}.")
}

/// The line of the policy `policy` and what runs of vtium.conf, `runs`.
pub fn policy(policy: &str, runs: &str) -> String {
    format!("The policy is {policy}, and vtium runs {runs}.")
}

/// What runs: the file as written.
pub const RUNS_FILE: &str = "vtium.conf as written";

/// What runs: the file, which names no head.
pub const RUNS_NO_HEAD: &str = "vtium.conf, which has no display group";

/// What runs: what is left of the file after its errors.
pub const RUNS_SURVIVORS: &str = "what is left of vtium.conf after its errors";

/// What runs: the built-in configuration.
pub const RUNS_BUILTIN: &str = "the built-in configuration";

/// What runs: nothing, so no input reaches a console.
pub const RUNS_OFF: &str = "no configuration, so no input reaches a console";

/// The line of the console line `line` a start shows about vtium.conf.
pub fn console_line(line: &str) -> String {
    format!("At start, vtium said: {line}")
}

/// The line of the active head, `head`, the one roaming keyboards type
/// into.
pub fn active_head(head: &str) -> String {
    format!("The active display group is {head}.")
}

/// The line when no head can be the active head.
pub const NO_ACTIVE_HEAD: &str = "No display group is active. Roaming keyboards cannot send input.";

/// The line of the display `name`, where it `went` and what placed it,
/// `by`.
pub fn display(name: &str, went: &str, by: &str) -> String {
    format!("Display {name} {went}, {by}.")
}

/// The line of the input device `name`, where it `went` and what placed
/// it, `by`.
pub fn input(name: &str, went: &str, by: &str) -> String {
    format!("Input {name} {went}, {by}.")
}

/// Where a device went: to the head `head`.
pub fn went_head(head: &str) -> String {
    format!("goes to display group {head}")
}

/// Where a device went: it roams.
pub const WENT_ROAMING: &str = "roams to the active display group";

/// Where a device went: vtium ignores it.
pub const WENT_IGNORED: &str = "is ignored";

/// Where a device went: the display is off.
pub const WENT_OFF: &str = "is off";

/// Where a device went: the display shows a notice alone.
pub const WENT_NOTICE: &str = "shows a notice and no terminal";

/// Where a device went: it stays with the head `head` on another VT.
pub fn went_elsewhere(head: &str) -> String {
    format!("stays with display group {head}, which runs on another VT")
}

/// Where a device went: the display shows why it has no terminal.
pub const WENT_UNUSED: &str = "shows why it has no terminal here";

/// What placed a device: the rule on line `line` of vtium.conf.
pub fn by_rule(line: u32) -> String {
    format!("by the rule on line {line} of vtium.conf")
}

/// What placed a device: no rule matched it.
pub const BY_NO_MATCH: &str = "because no rule matches it";

/// What placed a device: the rules vtium ships.
pub const BY_SHIPPED: &str = "by the rules vtium ships";

/// What placed a device: the built-in configuration.
pub const BY_BUILTIN: &str = "by the built-in configuration";

/// What placed a device: the guard `guard`.
pub fn by_guard(guard: &str) -> String {
    format!("moved there by the {guard}")
}

/// The display guard's name.
pub const DISPLAY_GUARD: &str = "display guard";

/// The anti-lockout guard's name.
pub const ANTI_LOCKOUT: &str = "anti-lockout guard";

/// The rescue key's name.
pub const RESCUE_KEY: &str = "rescue key";

/// The line of a guard, `guard`, that moved the devices `devices`.
pub fn guard(guard: &str, devices: &str) -> String {
    format!("The {guard} moved {devices}.")
}

/// The line of the head `head`, with its displays and the keyboards that
/// reach it.
pub fn head(head: &str, displays: &str, keyboards: &str) -> String {
    format!("Display group {head} shows displays {displays}, and keyboards {keyboards} reach it.")
}

/// The word for an empty list of displays or keyboards.
pub const NONE: &str = "none";

/// A word of the state file that this vtium does not know, `word`, shown
/// as the file has it.
pub fn as_it_came(word: &str) -> String {
    format!("\"{word}\"")
}
