//! A batch of queries to the terminal and the wait for its replies: the
//! terminal put in raw mode ([`Raw`]), the queries written with DA1 last,
//! and the replies read until DA1's ([`ask`]), within [`WAIT`].
//!
//! Every terminal of the VT100 line answers DA1, and replies come in the
//! order of the queries, so a reply that has not come before DA1's will
//! not come. The wait matters only on a terminal that answers nothing.
//!
//! References:
//! - ADR-1407 D5: every batch ends with DA1, and the wait is one second.
//! - ADR-1200 D5: `use-frit` asks its batch this way.

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use nix::sys::signal::{SigSet, SigmaskHow, Signal};
use rustix::termios::{
    OptionalActions, QueueSelector, SpecialCodeIndex, Termios, tcflush, tcgetattr, tcsetattr,
};

use crate::query::DA1;
use crate::reply::{Heard, Reader, Reply};

/// How long a batch's replies are waited for.
pub const WAIT: Duration = Duration::from_secs(1);

/// The most bytes read while the replies are looked for, so a terminal
/// that floods the reader cannot keep it reading.
const READ_MAX: usize = 4096;

/// What a batch heard before DA1's reply ended it, or before the wait ran
/// out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answers {
    /// The replies to the batch's queries, in the order they came.
    pub replies: Vec<Reply>,
    /// DA1's parameters, or `None` when DA1's reply did not come.
    pub attributes: Option<Vec<u16>>,
    /// The capabilities XTGETTCAP's replies say the terminal has.
    pub capabilities: Vec<String>,
}

impl Answers {
    /// The text of the XTVERSION reply, if one came.
    pub fn version(&self) -> Option<&str> {
        self.replies.iter().find_map(|r| match r {
            Reply::Version(v) => Some(v.as_str()),
            _ => None,
        })
    }
}

/// Writes `queries` and DA1 to `tty`, already raw, and reads until DA1's
/// reply or `deadline`: what came before DA1's reply, and DA1's own.
/// Keys typed meanwhile are read and dropped.
pub fn ask(
    tty: &mut (impl Read + Write),
    queries: &[u8],
    deadline: Instant,
) -> io::Result<Answers> {
    tty.write_all(queries)?;
    tty.write_all(DA1)?;
    tty.flush()?;
    let mut reader = Reader::default();
    let mut answers = Answers::default();
    let mut buf = [0u8; 256];
    let mut read = 0usize;
    while now() < deadline && read < READ_MAX {
        let n = match tty.read(&mut buf) {
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        read = read.saturating_add(n);
        for heard in reader.feed(buf.get(..n).unwrap_or_default()) {
            match heard {
                Heard::Attributes(params) => {
                    answers.attributes = Some(params);
                    return Ok(answers);
                }
                Heard::Reply(r) => answers.replies.push(r),
                Heard::Capabilities(names) => answers.capabilities.extend(names),
            }
        }
    }
    Ok(answers)
}

#[expect(
    clippy::disallowed_methods,
    reason = "the wait for the terminal's replies is bounded in time (ADR-1407 D5)"
)]
pub(crate) fn now() -> Instant {
    Instant::now()
}

/// The end of a wait of `wait` from now.
pub(crate) fn after(wait: Duration) -> Instant {
    now().checked_add(wait).unwrap_or_else(now)
}

/// The end of a wait of [`WAIT`] from now.
pub fn deadline() -> Instant {
    after(WAIT)
}

/// A terminal in raw mode, each read waiting at most a tenth of a second,
/// until it drops: the input left unread is dropped and the mode before
/// put back, so no late reply and no key typed meanwhile reaches the
/// shell's prompt. Meanwhile SIGTERM, SIGHUP, SIGINT and SIGQUIT are held
/// in the thread's signal mask, and one that comes acts once the mask is
/// put back, after the mode.
pub struct Raw<'a> {
    tty: &'a File,
    saved: Termios,
    /// The thread's signal mask before, which drop puts back.
    mask: SigSet,
}

impl<'a> Raw<'a> {
    pub fn new(tty: &'a File) -> io::Result<Raw<'a>> {
        let mut held = SigSet::empty();
        for signal in [
            Signal::SIGTERM,
            Signal::SIGHUP,
            Signal::SIGINT,
            Signal::SIGQUIT,
        ] {
            held.add(signal);
        }
        let mask = held
            .thread_swap_mask(SigmaskHow::SIG_BLOCK)
            .map_err(io::Error::from)?;
        let raw = tcgetattr(tty.as_fd()).and_then(|saved| {
            let mut raw = saved.clone();
            raw.make_raw();
            raw.special_codes[SpecialCodeIndex::VMIN] = 0;
            raw.special_codes[SpecialCodeIndex::VTIME] = 1;
            tcsetattr(tty.as_fd(), OptionalActions::Now, &raw).map(|()| saved)
        });
        match raw {
            Ok(saved) => Ok(Raw { tty, saved, mask }),
            Err(e) => {
                let _ = mask.thread_set_mask();
                Err(e.into())
            }
        }
    }
}

impl Drop for Raw<'_> {
    fn drop(&mut self) {
        let _ = tcflush(self.tty.as_fd(), QueueSelector::IFlush);
        let _ = tcsetattr(self.tty.as_fd(), OptionalActions::Now, &self.saved);
        let _ = self.mask.thread_set_mask();
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    /// A terminal that hands back `replies` a read at a time, then
    /// nothing, and keeps what was written.
    struct Scripted {
        replies: Vec<&'static [u8]>,
        written: Vec<u8>,
    }

    impl Write for Scripted {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.written.extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Read for Scripted {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.replies.is_empty() {
                return Ok(0);
            }
            let reply = self.replies.remove(0);
            buf.get_mut(..reply.len()).unwrap().copy_from_slice(reply);
            Ok(reply.len())
        }
    }

    // the batch ends at DA1's reply: what comes after it is left unread
    #[test]
    fn a_batch_ends_with_da1_and_reads_until_its_reply() {
        let mut t = Scripted {
            replies: vec![
                b"\x1bP>|vtium(0.1.0)\x1b\\",
                b"\x1b[?62;22c",
                b"\x1b]50;late\x1b\\",
            ],
            written: Vec::new(),
        };
        let answers = ask(&mut t, b"\x1b[>q", deadline()).unwrap();
        assert_eq!(t.written, b"\x1b[>q\x1b[c");
        assert_eq!(answers.version(), Some("vtium(0.1.0)"));
        assert_eq!(answers.attributes, Some(vec![62, 22]));
        assert_eq!(t.replies.len(), 1, "the reply after DA1's is not read");
    }

    #[test]
    fn with_no_reply_the_wait_ends() {
        let mut silent = Scripted {
            replies: Vec::new(),
            written: Vec::new(),
        };
        let answers = ask(&mut silent, b"", after(Duration::from_millis(50))).unwrap();
        assert_eq!(answers, Answers::default());
        assert_eq!(silent.written, b"\x1b[c");
    }
}
