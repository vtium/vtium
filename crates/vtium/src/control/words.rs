//! Words of the control socket: what `vtium reload` prints, its usage and
//! the answer of the vtium it asked, said in sentences, including the
//! answers of a trial of a configuration, and the log lines of a console
//! that cannot listen on its control socket. The words of `vtium
//! display-group active` and of `vtium identify`: their usage, and the
//! answer of the vtium each asked.

/// `vtium reload`'s usage, which `vtium reload --help` and vtium(8) show.
pub const USAGE: &[&str] = &[
    "Usage: vtium reload --vt N",
    "Asks vtium on VT N to read vtium.conf and the batch again, and to apply them without ending a session. vtium reload waits for the answer and prints it. vtium reload exits 0 when the file applied, and 1 otherwise. Run vtium reload as root, as the user that vtium runs as, or as a user logged in on a console of that vtium. vtium reload sends no signal, so vtium reload never ends a vtium that cannot reload.",
    "",
];

/// The first line of the answer `ok`: the vtium on VT `vt` applied
/// vtium.conf.
pub fn reloaded(vt: u16) -> String {
    format!("vtium on VT {vt} reloaded vtium.conf.")
}

/// A line under [`reloaded`] for the changed key `key`, which each
/// console takes when its next session starts.
pub fn waits_for_next_session(key: &str) -> String {
    format!("{key} changes at the next session of each console.")
}

/// A line under [`reloaded`] for the changed key `key`, which keeps its
/// running value until vtium restarts.
pub fn waits_for_restart(key: &str) -> String {
    format!("{key} changes when vtium restarts.")
}

/// A line under [`reloaded`] for the head `head`, which keeps running as
/// it was configured while its sessions last.
pub fn waits_for_sessions_end(head: &str) -> String {
    format!("Display group {head} keeps its running configuration until its last session ends.")
}

/// A line under [`reloaded`] for an item of the answer, `item`, that this
/// vtium does not know, shown as the console sent it.
pub fn also_said(item: &str) -> String {
    format!("The console also answered {item}.")
}

/// The answer `error not-allowed`: the vtium on VT `vt` takes no request
/// from this user.
pub fn not_allowed(vt: u16) -> String {
    format!(
        "vtium on VT {vt} refused to reload for this user. vtium takes the request from root, from the user that vtium runs as, and from a user logged in on one of its consoles."
    )
}

/// The answer `error not-applied invalid`.
pub fn invalid(vt: u16) -> String {
    format!(
        "vtium on VT {vt} did not reload, because vtium.conf has an error that drops part of the file. vtium keeps its running configuration. vtium check-config names the error."
    )
}

/// The answer `error not-applied untrusted`.
pub fn untrusted(vt: u16) -> String {
    format!(
        "vtium on VT {vt} did not reload, because vtium cannot read vtium.conf or does not trust the file. vtium keeps its running configuration. vtium check-config says why."
    )
}

/// The answer `error not-applied missing`.
pub fn missing(vt: u16) -> String {
    format!(
        "vtium on VT {vt} did not reload, because there is no vtium.conf. vtium keeps its running configuration."
    )
}

/// The answer `error not-applied closed-policy`.
pub fn closed_policy(vt: u16) -> String {
    format!(
        "vtium on VT {vt} did not reload, because vtium.conf states an open policy and a closed policy runs. Only a restart of vtium changes the policy from closed to open."
    )
}

/// The answer `error trial-running`.
pub fn trial_running(vt: u16) -> String {
    format!(
        "vtium on VT {vt} did not reload, because a live trial runs. Ask again after the live trial ends."
    )
}

/// The answer `kept`: a person pressed k during the trial of a
/// configuration on VT `vt`.
pub fn kept(vt: u16) -> String {
    format!(
        "vtium on VT {vt} keeps the configuration of the live trial, because a person pressed [k] at the machine."
    )
}

/// The answer `error no-candidate`.
pub fn no_candidate(vt: u16) -> String {
    format!(
        "vtium on VT {vt} found no configuration to try that it trusts. No configuration is staged, or a user other than root can change the staged one. vtium changed nothing."
    )
}

/// The answer `error candidate-invalid`.
pub fn candidate_invalid(vt: u16) -> String {
    format!(
        "vtium on VT {vt} did not try the staged configuration. The staged configuration has an error, or states an open policy while a closed policy runs. vtium keeps its running configuration."
    )
}

/// The answer `error no-trial`.
pub fn no_trial(vt: u16) -> String {
    format!("No live trial runs on VT {vt}, so there is nothing to revert.")
}

/// The answer `error no-supervisor`.
pub fn no_supervisor(vt: u16) -> String {
    format!(
        "vtium on VT {vt} did not try the staged configuration. The staged configuration states a closed policy, so only a restart of vtium could go back to the open policy that runs. No service manager that vtium knows would start vtium again."
    )
}

/// The answer `error reverted`.
pub fn reverted(vt: u16) -> String {
    format!(
        "vtium on VT {vt} went back to the configuration that it ran before the live trial. A person pressed a key other than [k], or pressed no key in time."
    )
}

/// The answer `error unknown-request`: the console does not know the
/// request `reload`.
pub fn unknown_request(vt: u16) -> String {
    format!("vtium on VT {vt} does not know the request to reload.")
}

/// An answer this vtium cannot say in words, `answer`, shown as the
/// console sent it.
pub fn answered(vt: u16, answer: &str) -> String {
    format!("vtium on VT {vt} answered: {answer}")
}

/// No vtium listens on VT `vt`'s control socket at `path`.
pub fn no_socket(vt: u16, path: &str) -> String {
    format!(
        "No vtium on VT {vt} answers at {path}, so vtium.conf did not reload. No vtium runs on VT {vt}, or the vtium there cannot reload. A restart of that vtium applies vtium.conf."
    )
}

/// `vtium reload` cannot reach VT `vt`'s control socket at `path`, for
/// `why`.
pub fn unreachable(vt: u16, path: &str, why: &std::io::Error) -> String {
    format!("vtium reload cannot reach the vtium on VT {vt} at {path}: {why}")
}

/// The vtium on VT `vt` closed the connection without an answer, as it
/// does when it ends before the reload has applied.
pub fn closed(vt: u16) -> String {
    format!(
        "vtium on VT {vt} closed the connection without an answer, so vtium reload cannot say whether vtium.conf reloaded. vtium's log says what happened."
    )
}

/// The vtium on VT `vt` kept the connection past `seconds` without an
/// answer.
pub fn no_answer(vt: u16, seconds: u64) -> String {
    format!(
        "vtium on VT {vt} gave no answer within {seconds} s, so vtium reload cannot say whether vtium.conf reloaded. vtium's log says what happened."
    )
}

/// The log line of a console that cannot listen on its control socket at
/// `path`, for `why`.
pub fn not_listening(path: &str, why: &std::io::Error) -> String {
    format!(
        "vtium cannot listen on its control socket {path}: {why}. vtium reload cannot reach this vtium. SIGHUP still makes this vtium reload."
    )
}

/// An error that `bind_at` gives.
pub const ANSWERS_THERE_ALREADY: &str = "a vtium answers there already";

/// `vtium display-group active`'s usage, which `vtium display-group
/// --help` and vtium(8) show.
pub const HEAD_USAGE: &[&str] = &[
    "Usage: vtium display-group active NAME [--vt N]",
    "Asks a running vtium to make the display group NAME the active display group, as the roaming chord does. Roaming keyboards type into the active display group. Without --vt, vtium display-group asks the vtium whose state file names the display group. vtium display-group exits 0 when the display group is active, and 1 otherwise. Run vtium display-group as root, as the user that vtium runs as, or as a user logged in on a console of that vtium.",
    "",
];

/// The note on standard error when a person runs the command by its old
/// word `old`, which still runs for one release and names `new`, the
/// command's word now (ADR-1520 D8).
pub fn old_command_word(old: &str, new: &str) -> String {
    format!(
        "vtium {old} is the old name of this command. vtium runs it as vtium {new}. Write vtium {new}."
    )
}

/// Why `vtium display-group` refused its words: it needs `active` and a
/// display group's name.
pub const HEAD_NAME_MISSING: &str =
    "vtium display-group takes the word active and the name of a display group.";

/// The answer `ok` to `head active`: the head `head` on VT `vt` is the
/// active head now.
pub fn head_active(vt: u16, head: &str) -> String {
    format!("Display group {head} is the active display group of vtium on VT {vt}.")
}

/// The answer `error no-such-head`: the vtium on VT `vt` has no head
/// `head`.
pub fn no_such_head(vt: u16, head: &str) -> String {
    format!(
        "vtium on VT {vt} has no display group named {head}. vtium status lists the display groups of each running vtium."
    )
}

/// The answer `error isolated`: the head `head` on VT `vt` cannot be the
/// active head now.
pub fn head_isolated(vt: u16, head: &str) -> String {
    format!(
        "Display group {head} on VT {vt} cannot be the active display group now. The display group is isolated, shows no display, or a program holds all its displays. The active display group does not change."
    )
}

/// No running vtium's state file names a head `head`, so `vtium
/// display-group active` has no VT to ask.
pub fn head_nowhere(head: &str) -> String {
    format!(
        "No running vtium has a display group named {head}. vtium status lists the display groups of each running vtium. --vt N asks the vtium on VT N."
    )
}

/// No vtium answers on VT `vt`'s control socket at `path`.
pub fn head_no_socket(vt: u16, path: &str) -> String {
    format!(
        "No vtium on VT {vt} answers at {path}, so the active display group did not change. No vtium runs on VT {vt}, or the vtium there does not take this request."
    )
}

/// vtium display-group active cannot reach VT `vt`'s control socket at
/// `path`, for `why`.
pub fn head_unreachable(vt: u16, path: &str, why: &std::io::Error) -> String {
    format!("vtium display-group active cannot reach the vtium on VT {vt} at {path}: {why}")
}

/// The vtium on VT `vt` closed the connection without an answer.
pub fn head_closed(vt: u16) -> String {
    format!(
        "vtium on VT {vt} closed the connection without an answer, so vtium display-group active cannot say whether the active display group changed. vtium's log says what happened."
    )
}

/// No answer came from the vtium on VT `vt` within `secs` seconds.
pub fn head_no_answer(vt: u16, secs: u64) -> String {
    format!(
        "vtium on VT {vt} did not answer within {secs} seconds, so vtium display-group active cannot say whether the active display group changed."
    )
}

/// `vtium identify`'s usage, which `vtium identify --help` and vtium(8)
/// show.
pub const IDENTIFY_USAGE: &[&str] = &[
    "Usage: vtium identify [--vt N]",
    "Asks a running vtium to label each of its displays for 5 seconds, so you can tell the displays apart. Each label shows the name of the display and the name of its display group. The name of a display is its label in the [labels] section of vtium.conf, or its connector. Without --vt, vtium identify asks the vtium on the VT on screen. vtium identify exits 0 when vtium labelled a display, and 1 otherwise. Run vtium identify as root, as the user that vtium runs as, or as a user logged in on a console of that vtium.",
    "",
];

/// A VT by its number, `n`, as a list of the VTs that run vtium names
/// it.
pub fn vt_named(n: u16) -> String {
    format!("VT {n}")
}

/// The answer `ok` to `identify` from the vtium on VT `vt`, the VT on
/// screen.
pub fn identified(vt: u16) -> String {
    format!(
        "vtium on VT {vt} labels each of its displays for 5 seconds with the name of the display and the name of its display group."
    )
}

/// The answer `ok` to `identify` from the vtium on VT `vt`, which is not
/// on screen: VT `shown` is.
pub fn identified_once_shown(vt: u16, shown: u16) -> String {
    format!(
        "vtium on VT {vt} labels each of its displays for 5 seconds when VT {vt} comes on screen. VT {shown} is on screen now."
    )
}

/// The answer `error osd-off` to `identify` from the vtium on VT `vt`.
pub fn identify_osd_off(vt: u16) -> String {
    format!(
        "vtium on VT {vt} labelled no display, because its on-screen display is off. vtium.conf sets osd = off or osd = silent for every display group that shows a display."
    )
}

/// The answer `error not-allowed` to `identify` from the vtium on VT
/// `vt`.
pub fn identify_not_allowed(vt: u16) -> String {
    format!(
        "vtium on VT {vt} refused to label its displays for this user. vtium takes the request from root, from the user that vtium runs as, and from a user logged in on one of its consoles."
    )
}

/// The answer `error unknown-request` to `identify` from the vtium on VT
/// `vt`, a vtium from before the request.
pub fn identify_unknown(vt: u16) -> String {
    format!(
        "vtium on VT {vt} does not know the request to label its displays. That vtium is an older release."
    )
}

/// No vtium answers on VT `shown`, the VT on screen, and `others` run
/// vtium, such as `VT 2, VT 5`.
pub fn identify_none_on_screen(shown: u16, others: &str) -> String {
    format!(
        "No vtium runs on VT {shown}, the VT on screen, so vtium labelled no display. These VTs run vtium: {others}. Switch to one of them, or ask one with vtium identify --vt N."
    )
}

/// No vtium answers on VT `shown`, the VT on screen, and no other VT runs
/// one.
pub fn identify_none_anywhere(shown: u16) -> String {
    format!(
        "No vtium runs on VT {shown}, the VT on screen, or on any other VT, so vtium labelled no display. vtium identify --vt N asks the vtium on VT N."
    )
}

/// vtium identify cannot read which VT is on screen, for `why`.
pub fn identify_shown_unknown(why: &std::io::Error) -> String {
    format!(
        "vtium identify cannot tell which VT is on screen: {why}. vtium identify --vt N asks the vtium on VT N."
    )
}

/// No vtium answers on VT `vt`'s control socket at `path`, the VT that
/// `--vt` named.
pub fn identify_no_socket(vt: u16, path: &str) -> String {
    format!(
        "No vtium on VT {vt} answers at {path}, so vtium labelled no display. No vtium runs on VT {vt}, or the vtium there does not take this request."
    )
}

/// vtium identify cannot reach VT `vt`'s control socket at `path`, for
/// `why`.
pub fn identify_unreachable(vt: u16, path: &str, why: &std::io::Error) -> String {
    format!("vtium identify cannot reach the vtium on VT {vt} at {path}: {why}")
}

/// The vtium on VT `vt` closed the connection without an answer to
/// `identify`.
pub fn identify_closed(vt: u16) -> String {
    format!(
        "vtium on VT {vt} closed the connection without an answer, so vtium identify cannot say whether vtium labelled its displays. vtium's log says what happened."
    )
}

/// No answer to `identify` came from the vtium on VT `vt` within `secs`
/// seconds.
pub fn identify_no_answer(vt: u16, secs: u64) -> String {
    format!(
        "vtium on VT {vt} did not answer within {secs} seconds, so vtium identify cannot say whether vtium labelled its displays."
    )
}
