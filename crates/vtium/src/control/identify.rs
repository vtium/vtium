//! `vtium identify`: asks a running vtium to label each of its displays
//! for a few seconds with the display's name and its head's, so a person
//! setting up vtium.conf can tell the displays apart.
//!
//! Only the VT on screen shows anything, so without `--vt N` the command
//! asks the vtium on the VT the kernel shows now, which it reads from
//! tty0's `active`. When no vtium answers there, as when a desktop is in
//! front, it asks no other vtium: it says so, names the VTs that run
//! vtium, and points to `--vt N`. With `--vt N` it asks VT N's vtium, and
//! when VT N is not the VT on screen, it says that the labels show once
//! VT N is shown. It says each answer in a sentence and exits 0 when
//! vtium labelled a display and 1 otherwise, as `vtium head active` does.
//!
//! References:
//! - ADR-1401 D12, "`vtium identify` asks the vtium on the shown VT": which vtium it asks, and what it says when none runs there.
//! - ADR-1401 D12, "The overlay": the request `identify` and its answers `ok` and `error osd-off`.

use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::time::Duration;

use vtium_settings::control::{Answer, IdentifyAnswer, Request};

use super::{Unanswered, ask, socket_path, words};
use crate::notice::words::blank as option_words;

/// The subcommand's word, `vtium identify`.
pub const WORD: &str = "identify";

/// `vtium identify`'s usage as one text, the lines of
/// [`words::IDENTIFY_USAGE`].
pub(crate) const USAGE: &str = crate::joined!(words::IDENTIFY_USAGE);

/// What `vtium identify`'s words ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parsed {
    /// Identify the displays of the vtium on the VT given, or on the VT
    /// on screen.
    Run {
        vt: Option<u16>,
    },
    Help,
}

/// `vtium identify`'s words parsed, `None` when the first word is not
/// `identify`. `--vt N` or `--vt=N` names the VT, N its number or `ttyN`.
pub fn parse(args: &[OsString]) -> Option<Result<Parsed, String>> {
    if args.first()? != WORD {
        return None;
    }
    let mut rest = args.iter().skip(1);
    let mut vt = None;
    while let Some(word) = rest.next() {
        let Some(word) = word.to_str() else {
            return Some(Err(option_words::not_utf8(word)));
        };
        let value = match word.split_once('=') {
            Some(("--vt", value)) => value,
            None if word == "--vt" => match rest.next().and_then(|w| w.to_str()) {
                Some(value) => value,
                None => return Some(Err(option_words::VT_NEEDS_NUMBER.to_owned())),
            },
            None if word == "--help" || word == "-h" => return Some(Ok(Parsed::Help)),
            _ => return Some(Err(option_words::unknown_option(word))),
        };
        if vt.is_some() {
            return Some(Err(option_words::VT_TWICE.to_owned()));
        }
        match crate::blank::vt_number(value) {
            Some(n) => vt = Some(n),
            None => return Some(Err(option_words::not_a_vt(value, crate::blank::LAST_VT))),
        }
    }
    Some(Ok(Parsed::Run { vt }))
}

/// The VTs under `run` whose state file names a running vtium, by the
/// processes listed under `proc`, lowest first, leaving out `but`.
fn running(run: &Path, proc: &Path, but: u16) -> Vec<u16> {
    crate::status::found(run, proc)
        .into_iter()
        .filter(|f| f.running && f.vt != but)
        .map(|f| f.vt)
        .collect()
}

/// Where `vtium identify` finds what it needs: the run directory with
/// each VT's control socket and state file, the processes, and the VT on
/// screen.
pub struct Host<'a> {
    pub run: &'a Path,
    pub proc: &'a Path,
    pub shown: io::Result<u16>,
}

/// Asks the vtium on VT `asked`, or without it on the VT on screen, to
/// identify its displays, waiting at most `wait`, and returns what to say
/// and the exit status: 0 when vtium labelled a display, 1 otherwise. The
/// words go to standard output for a 0 and to standard error otherwise.
pub fn identify(host: &Host<'_>, asked: Option<u16>, wait: Duration) -> (String, i32) {
    let shown = host.shown.as_ref().ok().copied();
    let vt = match (asked, &host.shown) {
        (Some(vt), _) => vt,
        (None, Ok(vt)) => *vt,
        (None, Err(why)) => return (words::identify_shown_unknown(why), 1),
    };
    let path = socket_path(host.run, vt);
    let at = path.display().to_string();
    let line = match ask(&path, &Request::Identify, wait) {
        Ok(answer) => match IdentifyAnswer::parse(&answer) {
            IdentifyAnswer::Ok if shown.is_none_or(|s| s == vt) => {
                return (words::identified(vt), 0);
            }
            IdentifyAnswer::Ok => {
                return (
                    words::identified_once_shown(vt, shown.unwrap_or_default()),
                    0,
                );
            }
            IdentifyAnswer::OsdOff => words::identify_osd_off(vt),
            IdentifyAnswer::Other(Answer::NotAllowed) => words::identify_not_allowed(vt),
            IdentifyAnswer::Other(Answer::UnknownRequest) => words::identify_unknown(vt),
            IdentifyAnswer::Other(_) => words::answered(vt, &answer),
        },
        Err(Unanswered::NoSocket) if asked.is_none() => {
            let others = running(host.run, host.proc, vt);
            if others.is_empty() {
                words::identify_none_anywhere(vt)
            } else {
                let named: Vec<String> = others.into_iter().map(words::vt_named).collect();
                words::identify_none_on_screen(vt, &named.join(", "))
            }
        }
        Err(Unanswered::NoSocket) => words::identify_no_socket(vt, &at),
        Err(Unanswered::Unreachable(e)) => words::identify_unreachable(vt, &at, &e),
        Err(Unanswered::Closed) => words::identify_closed(vt),
        Err(Unanswered::Late) => words::identify_no_answer(vt, wait.as_secs()),
    };
    (line, 1)
}

/// `vtium identify [--vt N]`: asks as [`identify`] says, prints its words
/// and returns the exit status, 2 for words it does not take. `None` for
/// any other command line.
pub fn subcommand(args: &[OsString]) -> Option<i32> {
    Some(match parse(args)? {
        Ok(Parsed::Run { vt }) => {
            let host = Host {
                run: Path::new(crate::getty::DIR),
                proc: Path::new("/proc"),
                shown: vtium_platform::vt::shown_vt(),
            };
            let (line, status) = identify(&host, vt, super::ANSWER_WAIT);
            if status == 0 {
                println!("{line}");
            } else {
                eprintln!("{line}");
            }
            status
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
