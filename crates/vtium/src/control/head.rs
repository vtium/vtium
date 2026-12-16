//! `vtium display-group active NAME`: asks a running vtium to make the
//! head NAME the active head, the one that roaming keyboards type into,
//! as the roaming chord does.
//!
//! The command's old word, `vtium head active NAME`, still runs for one
//! release. It runs as the new word does, and first prints a note on
//! standard error that names the new word.
//!
//! `--vt N` names the VT whose vtium it asks. Without it, vtium asks the
//! vtium whose state file names a head called NAME, the lowest VT first,
//! so a person need not know which VT runs the head. The answer comes
//! back as a code, which it says in a sentence: the head is active now,
//! vtium has no head of that name, or the head cannot be the active head
//! now.
//!
//! References:
//! - ADR-1401 D12: `vtium head active NAME`, the request `head active` and its answers.
//! - ADR-1401 D5: which head can be the active head.
//! - ADR-1520 D8: the command's word `display-group`, and the one release that runs the old word `head` with a note.

use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use vtium_settings::control::{HeadAnswer, Request};

use super::{Unanswered, ask, socket_path, words};
use crate::notice::words::blank as option_words;

/// The subcommand's words, `vtium display-group active`.
pub const WORD: &str = "display-group";

/// The subcommand's old word, which still runs for one release with a
/// note that names [`WORD`] (ADR-1520 D8).
pub const OLD_WORD: &str = "head"; // not on screen: the command's old word, a placeholder's value in its note

/// The subcommand's own words, which a refusal quotes.
const COMMAND: &str = "display-group active"; // not on screen: the subcommand's own words, which the refusal quotes

/// `vtium display-group active`'s usage as one text, the lines of
/// [`words::HEAD_USAGE`].
pub(crate) const USAGE: &str = crate::joined!(words::HEAD_USAGE);

/// What `vtium display-group active`'s words ask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parsed {
    /// Make the head of this name active, on the VT given or on the one
    /// whose state file names the head.
    Run {
        name: String,
        vt: Option<u16>,
    },
    Help,
}

/// `vtium display-group active`'s words parsed, `None` when the first
/// word is neither [`WORD`] nor [`OLD_WORD`].
pub fn parse(args: &[OsString]) -> Option<Result<Parsed, String>> {
    let first = args.first()?;
    if first != WORD && first != OLD_WORD {
        return None;
    }
    let mut rest = args.iter().skip(1);
    let (mut name, mut vt) = (None, None);
    let mut verb = false;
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
            None if !verb && word == "active" => {
                verb = true;
                continue;
            }
            None if verb && name.is_none() && !word.starts_with('-') => {
                name = Some(word.to_owned());
                continue;
            }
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
    Some(match (verb, name) {
        (true, Some(name)) => Ok(Parsed::Run { name, vt }),
        _ => Err(words::HEAD_NAME_MISSING.to_owned()),
    })
}

/// The VT whose state file under `run` names a head called `name`, the
/// lowest first.
fn vt_of(run: &Path, name: &str) -> Option<u16> {
    crate::status::found(run, Path::new("/proc"))
        .into_iter()
        .filter(|f| f.running)
        .find(|f| {
            f.read
                .as_ref()
                .is_ok_and(|s| s.heads.iter().any(|h| h.name == name))
        })
        .map(|f| f.vt)
}

/// Asks the vtium on VT `vt`, whose control socket is under `run`, to
/// make the head `name` active, waiting at most `wait`; prints the
/// outcome and returns the exit status: 0 when the head is active, 1
/// otherwise.
pub fn run(run: &Path, name: &str, vt: u16, wait: Duration) -> i32 {
    let path = socket_path(run, vt);
    let shown = path.display().to_string();
    let request = Request::HeadActive(name.to_owned());
    let line = match ask(&path, &request, wait) {
        Ok(answer) => match HeadAnswer::parse(&answer) {
            HeadAnswer::Ok => {
                println!("{}", words::head_active(vt, name));
                return 0;
            }
            HeadAnswer::NoSuchHead(name) => words::no_such_head(vt, &name),
            HeadAnswer::Isolated => words::head_isolated(vt, name),
            HeadAnswer::Other(_) => super::said(vt, &answer).0,
        },
        Err(Unanswered::NoSocket) => words::head_no_socket(vt, &shown),
        Err(Unanswered::Unreachable(e)) => words::head_unreachable(vt, &shown, &e),
        Err(Unanswered::Closed) => words::head_closed(vt),
        Err(Unanswered::Late) => words::head_no_answer(vt, wait.as_secs()),
    };
    eprintln!("{line}");
    1
}

/// The note that `vtium head ...` prints on standard error before it runs
/// as `vtium display-group ...`, or `None` for a command line that does
/// not start with the old word.
pub fn old_word_note(args: &[OsString]) -> Option<String> {
    (args.first()? == OLD_WORD).then(|| words::old_command_word(OLD_WORD, WORD))
}

/// `vtium display-group active NAME [--vt N]`: asks as [`run`] says and
/// returns the exit status, 2 for words it does not take. `None` for any
/// other command line. The old word `head` runs the same way, after its
/// note on standard error.
pub fn subcommand(args: &[OsString]) -> Option<i32> {
    let dir = Path::new(crate::getty::DIR);
    let parsed = parse(args)?;
    if let Some(note) = old_word_note(args) {
        eprintln!("{note}");
    }
    Some(match parsed {
        Ok(Parsed::Run { name, vt }) => match vt.or_else(|| vt_of(dir, &name)) {
            Some(vt) => run(dir, &name, vt, super::ANSWER_WAIT),
            None => {
                eprintln!("{}", words::head_nowhere(&name));
                1
            }
        },
        Ok(Parsed::Help) => {
            print!("{USAGE}");
            0
        }
        Err(why) => {
            eprint!("{}", option_words::refused(COMMAND, &why, USAGE));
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
mod tests {
    use super::*;

    #[test]
    fn head_active_takes_a_name_and_a_vt() {
        let args = |w: &[&str]| w.iter().map(OsString::from).collect::<Vec<_>>();
        let run = |name: &str, vt| {
            Some(Ok(Parsed::Run {
                name: name.into(),
                vt,
            }))
        };
        assert_eq!(
            parse(&args(&["display-group", "active", "desk"])),
            run("desk", None)
        );
        assert_eq!(
            parse(&args(&["display-group", "active", "desk", "--vt", "tty3"])),
            run("desk", Some(3))
        );
        assert_eq!(
            parse(&args(&["display-group", "--vt=2", "active", "desk"])),
            run("desk", Some(2))
        );
        assert_eq!(
            parse(&args(&["display-group", "--help"])),
            Some(Ok(Parsed::Help))
        );
        for bad in [
            &["display-group"][..],
            &["display-group", "active"],
            &["display-group", "desk"],
            &["display-group", "active", "desk", "more"],
            &["display-group", "active", "desk", "--vt"],
        ] {
            assert!(matches!(parse(&args(bad)), Some(Err(_))), "{bad:?}");
        }
        assert_eq!(parse(&args(&["status"])), None);
    }

    // ADR-1520 D8: the old word runs for one release, after a note that
    // names the new word.
    #[test]
    fn the_old_word_head_runs_as_display_group_after_a_note() {
        let args = |w: &[&str]| w.iter().map(OsString::from).collect::<Vec<_>>();
        let old = args(&["head", "active", "desk", "--vt", "tty3"]);
        assert_eq!(
            parse(&old),
            parse(&args(&["display-group", "active", "desk", "--vt", "tty3"]))
        );
        assert_eq!(
            parse(&old),
            Some(Ok(Parsed::Run {
                name: "desk".into(),
                vt: Some(3),
            }))
        );
        assert_eq!(parse(&args(&["head", "--help"])), Some(Ok(Parsed::Help)));
        let note = words::old_command_word(OLD_WORD, WORD);
        assert_eq!(old_word_note(&old), Some(note.clone()));
        assert!(note.contains("vtium display-group"), "{note}");
        assert_eq!(
            old_word_note(&args(&["display-group", "active", "desk"])),
            None
        );
        assert_eq!(old_word_note(&args(&["status"])), None);
    }
}
