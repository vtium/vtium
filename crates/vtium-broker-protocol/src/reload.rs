//! A reload under the split: the broker reads vtium.conf again, decides
//! that it applies, and passes its bytes to the drawer in a sealed memory
//! file with the order. The drawer applies the same bytes and answers what
//! it did: each changed key that waits, and what it waits for, or why the
//! file did not apply.
//!
//! A key travels as its number, its place in vtium's key table, since the
//! broker and the drawer are the same program and share that table. The
//! broker checks each number against the table before it names the key.
//!
//! References:
//! - ADR-1406 D7: the answer's codes.
//! - ADR-1406 D8: the root process reads the file once and hands the drawing process the same bytes.

use crate::words;
use std::io;
use std::os::fd::OwnedFd;

#[cfg(doc)]
use crate::{Order, Request};

/// The most bytes of vtium.conf that [`Order::Reload`] carries: the
/// console's bound on vtium.conf, 64 KiB, and one byte more, which the
/// console's reader keeps so that it can report a file that runs past the
/// bound.
pub const CONF_BYTES_MAX: u32 = 64 * 1024 + 1;

/// The highest key number and one: the room in a [`KeySet`]. vtium's key
/// table holds fewer keys.
pub const KEYS_MAX: u16 = 256;

/// The most heads one reload's answer names as kept for their sessions.
/// Each such head holds a running session, and vtium runs at most 50
/// consoles together, so a reload never keeps more heads than that.
pub const SESSIONS_END_MAX: u8 = 64;

/// How many bytes a [`KeySet`] takes in a message.
pub(crate) const KEY_SET_BYTES: usize = KEYS_MAX as usize / 8;

/// vtium.conf as the broker read it for a reload or a trial, in a sealed
/// memory file that comes with [`Order::Reload`] or [`Order::Trial`]:
/// `bytes` bytes, at most [`CONF_BYTES_MAX`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfFile {
    pub bytes: u32,
}

impl ConfFile {
    /// `conf` in a sealed memory file the broker passes with
    /// [`Order::Reload`] or [`Order::Trial`], or `None` when it holds more
    /// than [`CONF_BYTES_MAX`] bytes.
    pub fn file(conf: &[u8]) -> io::Result<Option<(ConfFile, OwnedFd)>> {
        let Some(bytes) = u32::try_from(conf.len())
            .ok()
            .filter(|&n| n <= CONF_BYTES_MAX)
        else {
            return Ok(None);
        };
        let fd = crate::sealed::write("vtium-conf", conf)?;
        Ok(Some((ConfFile { bytes }, fd)))
    }

    /// The bytes in `file`, the memory file that came with
    /// [`Order::Reload`] or [`Order::Trial`]. The file must be sealed
    /// against writes and against a change of size, and hold exactly
    /// `bytes` bytes.
    pub fn read(&self, file: &OwnedFd) -> io::Result<Vec<u8>> {
        let size = usize::try_from(self.bytes).unwrap_or(usize::MAX);
        crate::sealed::read(file, size, words::CONF_FILE)
    }
}

/// A set of key numbers below [`KEYS_MAX`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeySet(pub(crate) [u8; KEY_SET_BYTES]);

impl KeySet {
    /// Adds key `n`. Returns `false`, and adds nothing, when `n` is not
    /// below [`KEYS_MAX`].
    pub fn insert(&mut self, n: u16) -> bool {
        let Some(byte) = self.0.get_mut(usize::from(n / 8)) else {
            return false;
        };
        *byte |= bit(n);
        true
    }

    /// Whether the set holds key `n`.
    pub fn contains(&self, n: u16) -> bool {
        self.0
            .get(usize::from(n / 8))
            .is_some_and(|byte| byte & bit(n) != 0)
    }

    /// The key numbers in the set, lowest first.
    pub fn iter(&self) -> impl Iterator<Item = u16> + '_ {
        (0..KEYS_MAX).filter(|&n| self.contains(n))
    }

    /// Whether the set holds no key.
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&b| b == 0)
    }
}

/// Key `n`'s bit within its byte of a [`KeySet`].
fn bit(n: u16) -> u8 {
    1u8.checked_shl(u32::from(n % 8)).unwrap_or(0)
}

/// Why vtium.conf did not apply, as ADR-1406 D7 names the reasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotApplied {
    /// The file has an error that drops something.
    Invalid,
    /// The file fails the ownership check, or cannot be read.
    Untrusted,
    /// There is no file.
    Missing,
    /// The file states an open policy while a closed one runs.
    ClosedPolicy,
}

/// What the drawer's reload did, which [`Request::Reloaded`] carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reloaded {
    /// The file applied. The changed keys in `next_session` wait for each
    /// console's next session, and those in `restart` for vtium's next
    /// start. `sessions_end`, at most [`SESSIONS_END_MAX`], counts the
    /// heads the reload kept for their sessions, which wait for those
    /// sessions to end. A head's name does not fit in this message beside
    /// the keys, so the drawer names each such head in a
    /// [`Request::SessionsEnd`] of its own, sent just before this answer.
    Applied {
        next_session: KeySet,
        restart: KeySet,
        sessions_end: u8,
    },
    /// The file did not apply, and nothing changed.
    NotApplied(NotApplied),
}
