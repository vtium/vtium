//! What the console logs of the font helper's sandbox, and the options that
//! turn the sandbox off.

use std::ffi::OsString;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::config::Config;
use crate::config::keys::HELPER_SANDBOX;

use super::wire::OTHER_BUILD;
use super::words;

/// The reason the helper failed, as the console logs it: a helper of an
/// older build's refusal of this console's request says what to do. A
/// helper that does not know the active fonts' request is of an older
/// build too, since the console sends only kinds its own build knows.
pub(super) fn failure(why: &str) -> String {
    match why.trim() {
        words::SERVE_REQUEST | words::MALFORMED_REQUEST_UNKNOWN_REQUEST => OTHER_BUILD.to_owned(),
        why => words::helper_failed(why),
    }
}
/// Why the helper's seccomp filters are not in force, as the byte of its
/// sandbox report at [`SANDBOX_SECCOMP_SHIFT`] numbers it: the setting is
/// off, vtium has no filter for the machine's architecture, or the kernel
/// offers no seccomp filters. `None` for any other number, 0 included,
/// which names no reason vtium knows.
fn seccomp_reason(code: u32) -> Option<&'static str> {
    Some(match code {
        1 => words::SETTING_HELPER_SANDBOX_OFF,
        2 => words::HAS_SECCOMP_FILTER_MACHINES,
        3 => words::KERNEL_NEW_ENOUGH_OFFER,
        4 => words::KERNEL_BUILT_SECCOMP_BUT,
        5 => words::KERNEL_OLDER_THAN_LINUX,
        _ => return None,
    })
}

/// Why the helper's landlock domain is not in force, as the byte of its
/// sandbox report at [`SANDBOX_DOMAIN_SHIFT`] numbers it: the setting is
/// off, or the kernel is too old for landlock, was built without it, or
/// did not turn it on at boot. `None` for any other number, 0 included.
fn domain_reason(code: u32) -> Option<&'static str> {
    Some(match code {
        1 => words::SETTING_HELPER_SANDBOX_OFF_2,
        2 => words::KERNEL_OLDER_THAN_LINUX_2,
        3 => words::KERNEL_BUILT_WITHOUT_LANDLOCK,
        4 => words::KERNEL_DID_TURN_LANDLOCK,
        _ => return None,
    })
}

/// The end of a sentence that says a part of the helper's sandbox is
/// missing: the reason `why`, or, for a number vtium does not know, that
/// number, so the line never names a reason the helper did not give.
fn because(why: Option<&str>, code: u32) -> String {
    match why {
        Some(why) => words::because_why(why),
        None => words::font_helpers_report_gives(code),
    }
}

/// The line the console logs when the helper's report of its sandbox,
/// `report`, lacks a part: each part not in force and the reason the
/// helper gives, and whether the fallback filter stands in for the
/// landlock domain. `None` when every part is in force.
///
/// References:
/// - ADR-1200 D15, "Nothing on screen, and the log says why": the line
///   and the reasons it tells apart.
pub(super) fn sandbox_notice(report: u32) -> Option<String> {
    let parts = report & SANDBOX_PARTS;
    let seccomp = report >> SANDBOX_SECCOMP_SHIFT & 0xff;
    let domain = report >> SANDBOX_DOMAIN_SHIFT & 0xff;
    if parts == 0 && seccomp == 1 && domain == 1 {
        return Some(words::FONT_HELPER_RUNS_WITHOUT.to_owned());
    }
    let domain = (parts & SANDBOX_DOMAIN == 0).then(|| {
        let stands_in = if parts & SANDBOX_FALLBACK != 0 {
            words::SECCOMP_FILTER_REFUSES_PLACE
        } else {
            words::FILTER_TAKES_DOMAINS_PLACE
        };
        words::font_helper_runs_without(because(domain_reason(domain), domain), stands_in)
    });
    let sockets = (parts & SANDBOX_SOCKETS == 0)
        .then(|| words::font_helper_runs_without_2(because(seccomp_reason(seccomp), seccomp)));
    let lines: Vec<String> = domain.into_iter().chain(sockets).collect();
    (!lines.is_empty()).then(|| lines.join(" "))
}

/// Whether this boot has logged a font helper's sandbox line: one line a
/// boot, whichever helper reports first, for every font set and user.
pub(super) static SANDBOX_LOGGED: AtomicBool = AtomicBool::new(false);

/// Logs `line` unless `boot` says a helper's sandbox line was logged
/// already, and marks it logged; whether it logged.
pub(super) fn log_sandbox_once(boot: &AtomicBool, line: &str) -> bool {
    let first = !boot.swap(true, Ordering::Relaxed);
    if first {
        log::warn!("{line}");
    }
    first
}

/// Whether the helpers lock themselves in with their seccomp filters and
/// landlock domains: `config`'s `helper-sandbox`, on unless it is `off`.
///
/// References:
/// - ADR-1200 D15, "A setting turns the sandbox off": the key, on by
///   default, which only root's vtium.conf and vtium's command line set.
pub fn sandbox_on(config: &Config) -> bool {
    config.text(&HELPER_SANDBOX) != Some("off")
}

/// The options that tell the font helper `helper-sandbox=off`, `--sandbox
/// off`; none when the sandbox is on, since a helper started without the
/// option sandboxes itself in full.
pub fn sandbox_args(config: &Config) -> Vec<OsString> {
    if sandbox_on(config) {
        Vec::new()
    } else {
        vec!["--sandbox".into(), "off".into()]
    }
}

/// The bits of a [`FRAME_SANDBOX`]: the helper's landlock domain, its
/// fallback filter and its socket filter are in force.
pub(super) const SANDBOX_DOMAIN: u32 = 1;
pub(super) const SANDBOX_FALLBACK: u32 = 2;
pub(super) const SANDBOX_SOCKETS: u32 = 4;
const SANDBOX_PARTS: u32 = 0xff;
/// Where a [`FRAME_SANDBOX`] carries why the seccomp filters are not in
/// force ([`seccomp_reason`]) and why the landlock domain is not
/// ([`domain_reason`]), a byte each.
pub(super) const SANDBOX_SECCOMP_SHIFT: u32 = 8;
pub(super) const SANDBOX_DOMAIN_SHIFT: u32 = 16;
