//! The terminal's level of support, and the probe that finds it.
//!
//! A level says which features styled output may use on the terminal the
//! output goes to. Bare uses no escape sequence at all. Partial uses bold,
//! dim, underline and the sixteen colors, and the curly underline and its
//! color where the terminal says it has them. Native is a vtium console,
//! which names itself when asked, and uses everything vtium supports.
//!
//! The probe asks only the terminal that the output goes to, and only when
//! it is safe to: the output is a terminal, that terminal is this
//! process's controlling terminal, and the process is in its foreground,
//! so a read or a write cannot stop the process with SIGTTIN or SIGTTOU.
//! `TERM` must name a terminal, and a `TERM` of the kernel's own console
//! gets its level from `TERM`, since that console answers neither query
//! that matters. Otherwise the level comes from the environment alone.
//!
//! The probe asks XTVERSION and DA1 first. vtium names itself in its
//! XTVERSION answer, which settles the level as native. Another terminal
//! that answers XTVERSION has just sent a DCS string, so it parses them,
//! and only such a terminal is asked XTGETTCAP, in a second batch. A
//! terminal that does not parse DCS strings could show one as text. Every
//! batch ends with DA1, and the whole probe waits at most [`WAIT`]: a
//! terminal that answers nothing gets its level from `TERM`. The second
//! batch goes only when the time left is longer than the first batch took,
//! so that its replies, which take about as long, come before the wait
//! ends and not at the shell's prompt.
//!
//! Keys that wait unread when the probe starts were typed before it, such
//! as the rest of a pasted line, and are the shell's. Then the probe asks
//! nothing, takes the level from `TERM` and leaves the keys where they are.
//!
//! References:
//! - ADR-1407 D4: the three levels, and color as a switch of its own.
//! - ADR-1407 D5: when the probe runs, its two batches and its wait.

use std::fs::File;
use std::os::fd::{AsFd, BorrowedFd};
use std::path::Path;
use std::time::Duration;

use rustix::fs::{Mode, OFlags, open};
use rustix::termios::{isatty, tcgetpgrp};

use crate::env::Env;
use crate::query::{SETULC, SMULX, UNDERLINES, XTVERSION};
use crate::raw::{Answers, Raw, Timed, WAIT, after, ask, now};
use crate::reply::is_vtium;

/// The terminal's level of support.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// No escape sequence at all.
    Bare,
    /// Bold, dim and underline, and the sixteen colors where the terminal
    /// has color.
    Partial,
    /// A vtium console: everything partial uses, and the curly underline
    /// and its color, italic, and double-width and double-height lines.
    Native,
}

/// What styled output may use on the terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Support {
    pub level: Level,
    /// The sixteen colors: off under `NO_COLOR`, whatever the level.
    pub color: bool,
    /// The curly underline, SGR 4:3.
    pub curly: bool,
    /// The underline's own color, SGR 58 and 59.
    pub underline_color: bool,
}

impl Support {
    /// No styling at all.
    pub const BARE: Support = Support {
        level: Level::Bare,
        color: false,
        curly: false,
        underline_color: false,
    };

    /// Partial, from the environment alone: color where `TERM` and
    /// `COLORTERM` say the terminal has it.
    fn from_term(env: &Env) -> Support {
        Support {
            level: Level::Partial,
            color: env.depth().is_some(),
            curly: false,
            underline_color: false,
        }
    }

    /// The level that the probe's answers give, with `env` for color: the
    /// first batch's, and the second's when there was one.
    fn from_answers(env: &Env, first: &Answers, second: Option<&Answers>) -> Support {
        if first.version().is_some_and(is_vtium) {
            return Support {
                level: Level::Native,
                color: !env.no_color(),
                curly: true,
                underline_color: !env.no_color(),
            };
        }
        let Some(attributes) = &first.attributes else {
            return Support::from_term(env);
        };
        let color = !env.no_color() && (attributes.contains(&22) || env.depth().is_some());
        let has = |name: &str| second.is_some_and(|s| s.capabilities.iter().any(|c| c == name));
        Support {
            level: Level::Partial,
            color,
            curly: has(SMULX),
            underline_color: color && has(SETULC),
        }
    }
}

/// The level of the terminal that standard output goes to, probed through
/// `/dev/tty` when that is safe, within [`WAIT`].
pub fn probe(env: &Env) -> Support {
    probe_at(std::io::stdout().as_fd(), Path::new("/dev/tty"), env, WAIT)
}

/// The level of the terminal that `out` goes to, probed through the
/// controlling terminal at `tty` when that is safe, waiting at most `wait`
/// in all.
pub fn probe_at(out: BorrowedFd<'_>, tty: &Path, env: &Env, wait: Duration) -> Support {
    if !env.names_a_terminal() {
        return Support::BARE;
    }
    let Some(tty) = controlling(out, tty) else {
        return Support::BARE;
    };
    if env.kernel_console() {
        return Support::from_term(env);
    }
    ask_terminal(&tty, env, wait)
}

/// The terminal at `path`, opened, when `out` and it are both this
/// process's controlling terminal and the process is in its foreground.
///
/// Only a process's own controlling terminal tells it the foreground
/// group, and a process has one controlling terminal, so the two are the
/// same terminal when both tell it. Comparing the files' device numbers
/// would not show this: `/dev/tty` has a device number of its own.
fn controlling(out: BorrowedFd<'_>, path: &Path) -> Option<File> {
    let group = rustix::process::getpgrp();
    let foreground = |fd: BorrowedFd<'_>| tcgetpgrp(fd).is_ok_and(|g| g == group);
    if !isatty(out) || !foreground(out) {
        return None;
    }
    // A stopped terminal can block even the first query. Give the probe
    // its own nonblocking descriptor so the shell keeps its flags.
    let flags = OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC | OFlags::NONBLOCK;
    let tty = File::from(open(path, flags, Mode::empty()).ok()?);
    foreground(tty.as_fd()).then_some(tty)
}

/// Asks the terminal `tty` what it is, in raw mode, waiting at most `wait`
/// in all: XTVERSION and DA1, then XTGETTCAP and DA1 when the terminal
/// answered XTVERSION with another name than vtium's and the time left is
/// longer than the first batch took. When keys wait unread before it asks,
/// when the mode cannot be set, or when the terminal fails a read or a
/// write, the level comes from `TERM`.
pub fn ask_terminal(tty: &File, env: &Env, wait: Duration) -> Support {
    let deadline = after(wait);
    let asked = Raw::new(tty).and_then(|mut raw| {
        if raw.typed_ahead() {
            return Ok(None);
        }
        let mut tty = Timed::new(tty.as_fd(), deadline);
        let sent = now();
        let first = ask(&mut tty, XTVERSION, deadline)?;
        let took = now().saturating_duration_since(sent);
        let left = deadline.saturating_duration_since(now());
        let parses_dcs = first.version().is_some_and(|v| !is_vtium(v));
        let second = if parses_dcs && first.attributes.is_some() && left > took {
            Some(ask(&mut tty, UNDERLINES, deadline)?)
        } else {
            None
        };
        Ok(Some((first, second)))
    });
    match asked {
        Ok(Some((first, second))) => Support::from_answers(env, &first, second.as_ref()),
        Ok(None) | Err(_) => Support::from_term(env),
    }
}
