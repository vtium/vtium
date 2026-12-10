//! `vtium status`: what runs on each VT, and what each running vtium did
//! with the devices present.
//!
//! It prints the table of the program each VT runs, which `vtium console
//! status` prints too, and then the state file of each VT that has one,
//! `/run/vtium/ttyN/state`: the policy, each display and input with the
//! rule that placed it and where it went, the active head, the guards
//! that acted, and the keyboards that reach each head. Any user may run
//! it, since the state files are readable by everyone. On a host booted
//! without systemd it leaves the table out, says why, and still prints the
//! state files, which need no systemd. A vtium that crashed leaves its last
//! state file behind, so when the process a file names is not a running
//! vtium, `status` says that the console is not running and shows nothing
//! of the file as current. `--json` prints the state files as one JSON
//! object, for a script.
//!
//! References:
//! - ADR-1401 D12: `vtium status`, the state file, the table it folds in, a host without systemd, and a stale file.
//! - ADR-1500 D7: the table of the program each VT runs.

use std::ffi::OsString;
use std::io::{self, Read as _, Write};
use std::path::{Path, PathBuf};

use vtium_settings::state::{self, Device, State, Unread, Value};

use crate::notice::words::blank as option_words;

pub mod words;

/// The subcommand's word, `vtium status`.
pub const WORD: &str = "status";

/// `vtium status`'s usage as one text, the lines of [`words::USAGE`].
pub(crate) const USAGE: &str = crate::joined!(words::USAGE);

/// What `vtium status`'s words ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parsed {
    /// Print the table and the state files, as JSON when `json`.
    Run {
        json: bool,
    },
    Help,
}

/// `vtium status`'s words parsed, `None` when the first word is not
/// `status`.
pub fn parse(args: &[OsString]) -> Option<Result<Parsed, String>> {
    if args.first()? != WORD {
        return None;
    }
    let mut json = false;
    for word in args.iter().skip(1) {
        match word.to_str() {
            Some("--json") => json = true,
            Some("--help" | "-h") => return Some(Ok(Parsed::Help)),
            Some(other) => return Some(Err(option_words::unknown_option(other))),
            None => return Some(Err(option_words::not_utf8(word))),
        }
    }
    Some(Ok(Parsed::Run { json }))
}

/// The state file of one VT, as `vtium status` found it.
#[derive(Debug, PartialEq, Eq)]
pub struct Found {
    pub vt: u16,
    /// The state the file holds, or why it could not be read.
    pub read: Result<State, String>,
    /// Whether the process the file names is a running vtium.
    pub running: bool,
}

/// The state file of each VT under `run` that has one, in the VTs' order,
/// each judged running by the processes listed under `proc`.
pub fn found(run: &Path, proc: &Path) -> Vec<Found> {
    let Ok(entries) = std::fs::read_dir(run) else {
        return Vec::new();
    };
    let mut vts: Vec<u16> = entries
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_prefix("tty")?.parse().ok())
        .collect();
    vts.sort_unstable();
    vts.into_iter()
        .filter_map(|vt| {
            let path = state::path(run, vt);
            let text = match read_bounded(&path) {
                Ok(bytes) if bytes.len() > state::BYTES_MAX => Err(words::unread(&Unread::NotJson)),
                Ok(bytes) => String::from_utf8(bytes).map_err(|_| words::unread(&Unread::NotJson)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
                Err(e) => Err(e.to_string()),
            };
            let read = text.and_then(|t| State::read(&t).map_err(|e| words::unread(&e)));
            let running = read.as_ref().is_ok_and(|s| runs_vtium(proc, s.pid));
            Some(Found { vt, read, running })
        })
        .collect()
}

/// The bytes of the file at `path`, at most one past the state file's
/// bound, so a file past the bound reads as one, and a file that never
/// ends is never read whole.
fn read_bounded(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take((state::BYTES_MAX as u64).saturating_add(1))
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Whether the process `pid` listed under `proc` is a running vtium: its
/// name, which any user may read, is `vtium`, and its real user is root.
/// Any user may name a process of theirs vtium, but only root's vtium has
/// a run directory, under the split and in one process alike. The real
/// user is the one a program that is root's through a set-user-ID bit
/// keeps, and the one no process can change but root's; the owner of
/// `/proc/PID` would not do, since a process that makes itself not
/// dumpable hands it to root.
fn runs_vtium(proc: &Path, pid: u32) -> bool {
    let dir = proc.join(pid.to_string());
    pid != 0
        && std::fs::read_to_string(dir.join("comm")).is_ok_and(|comm| comm.trim_end() == "vtium")
        && crate::control::real_uid(&dir) == Some(0)
}

/// The state files in `found` as text, a block for each VT. Each line
/// passes through [`state::printable`], so a control character or a
/// direction override that a device's name or the drawing process put in
/// the file shows as `?`, and never reaches the terminal as a control.
pub fn text(found: &[Found]) -> String {
    if found.is_empty() {
        return format!("{}\n", words::NO_STATE_FILES);
    }
    let mut out = String::new();
    for f in found {
        out.push('\n');
        let state = match (&f.read, f.running) {
            (Err(why), _) => {
                out.push_str(&state::printable(&words::state_unread(f.vt, why)));
                out.push('\n');
                continue;
            }
            (Ok(state), false) => {
                out.push_str(&state::printable(&words::not_running(f.vt, state.pid)));
                out.push('\n');
                continue;
            }
            (Ok(state), true) => state,
        };
        let lines = std::iter::once(words::runs(f.vt, state.pid, &state.supervisor))
            .chain([words::policy(&state.policy, &runs_phrase(&state.runs))])
            .chain(state.line.as_deref().map(words::console_line))
            .chain([match &state.active_head {
                Some(head) => words::active_head(head),
                None => words::NO_ACTIVE_HEAD.to_owned(),
            }])
            .chain(
                state
                    .displays
                    .iter()
                    .map(|d| words::display(&d.name, &went(d), &by(d))),
            )
            .chain(
                state
                    .inputs
                    .iter()
                    .map(|d| words::input(&d.name, &went(d), &by(d))),
            )
            .chain(
                state
                    .guards
                    .iter()
                    .map(|g| words::guard(&guard_phrase(&g.guard), &g.devices.join(", "))),
            )
            .chain(
                state
                    .heads
                    .iter()
                    .map(|h| words::head(&h.name, &or_none(&h.displays), &or_none(&h.keyboards))),
            );
        for (i, line) in lines.enumerate() {
            if i > 0 {
                out.push_str("  ");
            }
            out.push_str(&state::printable(&line));
            out.push('\n');
        }
    }
    out
}

/// The names in `list`, or "none".
fn or_none(list: &[String]) -> String {
    if list.is_empty() {
        words::NONE.to_owned()
    } else {
        list.join(", ")
    }
}

/// What runs of vtium.conf, from the reader's side.
fn runs_phrase(runs: &str) -> String {
    match runs {
        "file" => words::RUNS_FILE.to_owned(),
        "no-head" => words::RUNS_NO_HEAD.to_owned(),
        "survivors" => words::RUNS_SURVIVORS.to_owned(),
        "builtin" => words::RUNS_BUILTIN.to_owned(),
        "off" => words::RUNS_OFF.to_owned(),
        other => words::as_it_came(other),
    }
}

/// Where a device went, from the reader's side.
fn went(d: &Device) -> String {
    let head = d.head.as_deref().unwrap_or("?");
    match d.went.as_str() {
        "head" => words::went_head(head),
        "roaming" => words::WENT_ROAMING.to_owned(),
        "ignored" => words::WENT_IGNORED.to_owned(),
        "off" => words::WENT_OFF.to_owned(),
        "notice" => words::WENT_NOTICE.to_owned(),
        "elsewhere" => words::went_elsewhere(head),
        "unused" => words::WENT_UNUSED.to_owned(),
        other => words::as_it_came(other),
    }
}

/// What placed a device, from the reader's side.
fn by(d: &Device) -> String {
    match (d.by.as_str(), d.rule_line) {
        ("rule", Some(line)) => words::by_rule(line),
        ("no-match", _) => words::BY_NO_MATCH.to_owned(),
        ("shipped-rules", _) => words::BY_SHIPPED.to_owned(),
        ("builtin", _) => words::BY_BUILTIN.to_owned(),
        ("display-guard" | "anti-lockout" | "rescue-key", _) => {
            words::by_guard(&guard_phrase(&d.by))
        }
        (other, _) => words::as_it_came(other),
    }
}

/// A guard's name, from the reader's side.
fn guard_phrase(guard: &str) -> String {
    match guard {
        "display-guard" => words::DISPLAY_GUARD.to_owned(),
        "anti-lockout" => words::ANTI_LOCKOUT.to_owned(),
        "rescue-key" => words::RESCUE_KEY.to_owned(),
        other => words::as_it_came(other),
    }
}

/// The state files in `found` as one JSON object whose `version` is 1:
/// `consoles` lists each VT with a state file, with `running`, and
/// `state`, the file's own object, or `null` and `error` for a file that
/// could not be read.
pub fn json(found: &[Found]) -> String {
    let consoles = found
        .iter()
        .map(|f| {
            let mut members = vec![
                ("vt".to_owned(), Value::Number(f.vt.into())),
                ("running".to_owned(), Value::Bool(f.running)),
            ];
            match &f.read {
                Ok(state) => members.push(("state".to_owned(), state.value())),
                Err(why) => {
                    members.push(("state".to_owned(), Value::Null));
                    members.push(("error".to_owned(), Value::Str(why.clone())));
                }
            }
            Value::Object(members)
        })
        .collect();
    let all = Value::Object(vec![
        ("version".to_owned(), Value::Number(state::VERSION)),
        ("consoles".to_owned(), Value::Array(consoles)),
    ]);
    format!("{all}\n")
}

/// Runs `vtium status` against the host under `root`, with the state
/// files under `run` and the processes under `proc`: the table where the
/// host runs systemd, which `table` prints, then the state files. Returns
/// the exit status: the table's, 0 when the host has no table.
pub fn run(
    (root, run, proc): (&Path, &Path, &Path),
    json: bool,
    table: &mut dyn FnMut(&mut dyn Write, &mut dyn Write) -> i32,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let found = found(run, proc);
    if json {
        let _ = out.write_all(self::json(&found).as_bytes());
        return 0;
    }
    let status = if crate::console::systemd_booted(root) {
        table(out, err)
    } else {
        let _ = writeln!(out, "{}", words::NO_TABLE);
        0
    };
    let _ = out.write_all(text(&found).as_bytes());
    status
}

/// `vtium status`: runs it on this host and returns its exit status, or 2
/// for words it does not take. `None` for any other command line.
/// `splits` says whether this vtium can split, which the table names.
pub fn subcommand(args: &[OsString], splits: fn() -> bool) -> Option<i32> {
    Some(match parse(args)? {
        Ok(Parsed::Run { json }) => {
            let run_dir = PathBuf::from(crate::getty::DIR);
            run(
                (Path::new("/"), &run_dir, Path::new("/proc")),
                json,
                &mut |out, err| crate::console::status_table(splits, out, err),
                &mut io::stdout(),
                &mut io::stderr(),
            )
        }
        Ok(Parsed::Help) => {
            print!("{USAGE}");
            0
        }
        Err(why) => {
            eprint!("{}", option_words::refused(WORD, &why, USAGE));
            2
        }
    })
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]
mod tests;
