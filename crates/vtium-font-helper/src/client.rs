//! A font helper started for a preview, a font check or a scan.
//!
//! Call [`Helper::start`] once and ask the returned [`Client`] questions.
//! A scan passes the first client's [`Pair`] to every later start. The
//! caller chooses when to replace that helper and what to do with answers.
//! No request goes to a child until its own greeting has passed both checks.
//!
//! A refused file, a missing pointer and a font set with no text font are
//! answers. [`Failure::NotSent`] leaves the client ready for another question.
//! Every other failure ends it so a late reply cannot answer the next one.
//!
//! The client owns the request kinds and reply decoders. Even a caller
//! that asks for the source of each glyph works with `Made` values.
//!
//! ```compile_fail
//! use vtium_font_helper::serve::ASK_MADE;
//! ```
//!
//! ```compile_fail
//! use vtium_font_helper::made::Made;
//! let _ = Made::decode_all(&[]);
//! ```
//!
//! References:
//! - ADR-1210 D2 and D3: the greeting and the client's responsibilities.
//! - ADR-1210 D5: the pair that every helper in a scan must match.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub use crate::serve::FritText;
use crate::serve::{FRAME_FAILED, FRAME_GREETING, PROTOCOL, REASON_BYTES_MAX};

mod answers;
mod transport;
pub use answers::{
    CellAnswer, Described, GlyphAnswer, Glyphs, Invalid, Pointer, PointerAnswer, Sources,
};
use transport::{Exchange, Process, deadline, now};

/// The program and the options that locate its fonts. The client supplies
/// the protocol option. The caller resolves the program before starting it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Helper {
    pub program: PathBuf,
    pub options: Vec<OsString>,
    /// A uid and gid, or the caller's account when absent.
    pub account: Option<(u32, u32)>,
    pub limits: Limits,
}

/// Waiting and space allowed to a single helper. The protocol also bounds
/// each individual message, even when the caller allows more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// From before spawn through the last byte of the greeting.
    pub start: Duration,
    /// Each question, including the write and every part of the answer.
    pub answer: Duration,
    /// From before spawn across all questions. A long scan may set this
    /// to None to give each file a wait of its own.
    pub total: Option<Duration>,
    /// Maximum number of messages per answer, warnings included.
    pub frames: usize,
    /// Maximum bytes per answer, including headers and warnings.
    pub bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        let wait = Duration::from_secs(5);
        Self {
            start: wait,
            answer: wait,
            total: Some(wait),
            frames: 4096,
            bytes: 64 << 20,
        }
    }
}

/// The layout and the font descriptions a particular helper supplies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pair {
    pub protocol: u32,
    pub revision: u32,
}

/// The four ways a start can turn out, with a separate result for a
/// compatible helper whose pair changed within a scan.
#[derive(Debug)]
pub enum Start {
    Ready(Client),
    AnotherProtocol {
        expected: u32,
        actual: u32,
        version: String,
    },
    OlderOrFailed {
        reason: String,
    },
    Unavailable(Failure),
    Changed {
        expected: Pair,
        actual: Pair,
    },
}

/// Why the client could not get an answer. The caller supplies the words
/// on screen. The helper's own reason is bounded and safe for a terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The client rejected the question before writing anything. Only
    /// this failure lets the caller ask another question on this client.
    NotSent(Invalid),
    /// A configured wait cannot be represented by the clock.
    InvalidTimeout,
    Deadline,
    Ended,
    /// The helper sent bytes outside the expected form.
    Malformed,
    /// The helper's greeting or answer exceeded a bound.
    Limit,
    Helper(String),
    Account,
    Io(io::ErrorKind),
    /// An earlier failure already ended this client.
    Finished,
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::BrokenPipe | io::ErrorKind::UnexpectedEof => Self::Ended,
            kind => Self::Io(kind),
        }
    }
}

/// One child that has greeted the caller. Dropping it ends and reaps it.
#[derive(Debug)]
pub struct Client {
    process: Option<Process>,
    uid: u32,
    pair: Pair,
    limits: Limits,
    until: Option<Instant>,
}

impl Helper {
    /// Use the caller's account and the default limits.
    pub fn at(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            options: Vec::new(),
            account: None,
            limits: Limits::default(),
        }
    }

    /// Start one helper. The greeting alone decides compatibility.
    /// A different protocol takes precedence over a changed revision.
    pub fn start(&self, required: Option<Pair>) -> Start {
        self.open(required).unwrap_or_else(Start::Unavailable)
    }

    fn open(&self, required: Option<Pair>) -> Result<Start, Failure> {
        let started = now();
        let until = self
            .limits
            .total
            .map(|d| started.checked_add(d).ok_or(Failure::InvalidTimeout))
            .transpose()?;
        let end = deadline(started, self.limits.start, until)?;
        let uid = self
            .account
            .map_or_else(|| rustix::process::geteuid().as_raw(), |(uid, _)| uid);
        let process = Process::spawn(self)?;
        let (kind, len) = process.header(end)?;
        match kind {
            FRAME_FAILED if (1..=REASON_BYTES_MAX).contains(&len) => {
                let reason = clean(&process.read(len, end)?)?;
                return Ok(Start::OlderOrFailed { reason });
            }
            FRAME_FAILED if len > REASON_BYTES_MAX => return Err(Failure::Limit),
            FRAME_GREETING if len > 72 => return Err(Failure::Limit),
            FRAME_GREETING if len >= 9 => {}
            _ => return Err(Failure::Malformed),
        }
        let bytes = process.read(len, end)?;
        let mut fields = bytes.as_slice();
        let protocol = word(&mut fields)?;
        let revision = word(&mut fields)?;
        if protocol == 0 || revision == 0 || !fields.iter().all(u8::is_ascii_graphic) {
            return Err(Failure::Malformed);
        }
        if protocol != PROTOCOL {
            return Ok(Start::AnotherProtocol {
                expected: PROTOCOL,
                actual: protocol,
                version: utf8(fields)?.to_owned(),
            });
        }
        let pair = Pair { protocol, revision };
        if let Some(expected) = required
            && expected != pair
        {
            return Ok(Start::Changed {
                expected,
                actual: pair,
            });
        }
        Ok(Start::Ready(Client {
            process: Some(process),
            uid,
            pair,
            limits: self.limits,
            until,
        }))
    }
}

impl Client {
    /// The values read from this child, including on an all-cache scan.
    pub fn pair(&self) -> Pair {
        self.pair
    }

    // Preparation has no access to the pipes. Only a question that
    // passed every check can reach the exchange, even in two parts.
    fn ask<Q, T>(
        &mut self,
        prepare: impl FnOnce() -> Result<Q, Invalid>,
        question: impl FnOnce(&mut Exchange<'_>, Q) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let process = self.process.as_mut().ok_or(Failure::Finished)?;
        let started = now();
        let request = prepare().map_err(Failure::NotSent)?;
        let result =
            Exchange::new(process, self.limits, started, self.until).and_then(|mut exchange| {
                let answer = question(&mut exchange, request)?;
                exchange.check()?;
                Ok(answer)
            });
        if result.is_err() {
            self.process.take();
        }
        result
    }
}

fn utf8(bytes: &[u8]) -> Result<&str, Failure> {
    std::str::from_utf8(bytes).map_err(|_| Failure::Malformed)
}

fn clean(bytes: &[u8]) -> Result<String, Failure> {
    if bytes.len() > REASON_BYTES_MAX {
        return Err(Failure::Limit);
    }
    Ok(crate::onscreen::text(utf8(bytes)?))
}

fn word(bytes: &mut &[u8]) -> Result<u32, Failure> {
    let (value, rest) = bytes.split_first_chunk::<4>().ok_or(Failure::Malformed)?;
    *bytes = rest;
    Ok(u32::from_le_bytes(*value))
}
