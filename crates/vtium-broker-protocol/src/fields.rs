//! The field types that the requests and orders carry: a head's name, a
//! device node's path, one console of one head, a session's grid and the
//! kind of display it draws on, the helper the drawer asks for, a power
//! key, how a process ended, and an error number. A head's name and a
//! device's path are checked when they are made, and the reader checks
//! the range of every other field before it makes a message.
//!
//! References:
//! - ADR-1400 D4, "The device protocol": the fields of each request and order.

use crate::{NAME_MAX, PATH_MAX};

#[cfg(doc)]
use crate::{CELL_MAX, ERRNO_MAX, IMAGE_BYTES_MAX, SIGNAL_MAX};

/// A head's name: 1 to [`NAME_MAX`] characters, each one of
/// `A-Z a-z 0-9 . _ + -`, as vtium.conf allows.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Head(String);

impl Head {
    /// The name, or `None` when vtium.conf would not allow it.
    pub fn new(name: &str) -> Option<Head> {
        let allowed = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-');
        (!name.is_empty() && name.len() <= NAME_MAX && name.bytes().all(allowed))
            .then(|| Head(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A device node's path: under `/dev/`, at most [`PATH_MAX`] bytes, each
/// one of `A-Z a-z 0-9 / _ - . :`, with no empty component, and no
/// component that starts with a dot, so `.` and `..` never appear. The
/// broker checks the node itself before it opens it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevicePath(String);

impl DevicePath {
    /// The path, or `None` when it is not a plain path under `/dev/`.
    pub fn new(path: &str) -> Option<DevicePath> {
        let rest = path.strip_prefix("/dev/")?;
        let allowed =
            |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'-' | b'.' | b':');
        let plain = path.len() <= PATH_MAX
            && path.bytes().all(allowed)
            && rest
                .split('/')
                .all(|part| !part.is_empty() && !part.starts_with('.'));
        plain.then(|| DevicePath(path.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One console of one head: the head's name and the console's id, which
/// vtium never gives another console of that head. Any id is allowed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ConsoleRef {
    pub head: Head,
    pub console: u64,
}

/// A session's grid and character cell. The broker sets them on the pty
/// before the session starts, so the session's first program sees its
/// size at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    /// 1 to 65535 columns.
    pub cols: u16,
    /// 1 to 65535 rows.
    pub rows: u16,
    /// 1 to [`CELL_MAX`] pixels.
    pub cell_width: u32,
    /// 1 to [`CELL_MAX`] pixels.
    pub cell_height: u32,
}

/// The kind of display a session's head draws on, which the session's
/// `TERM_SESSION_TYPE` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display {
    Kms,
    Fbdev,
}

/// The helper the drawer asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Helper {
    /// The image helper of one console, for one request. Its account and
    /// its limits depend on the request, so the broker chooses them from
    /// these fields.
    Image {
        console: ConsoleRef,
        /// The request's budget, 1 to [`IMAGE_BYTES_MAX`] bytes, from which
        /// the helper's memory cap follows.
        max_bytes: u64,
        /// The largest file the helper may write for its reply, 1 to
        /// [`IMAGE_BYTES_MAX`] bytes.
        largest_file: u64,
        /// Whether the request reads a file, which needs the account of
        /// the session's user, rather than bytes the program sent inline.
        file: bool,
    },
    /// A font helper.
    Font,
    /// The image helper that decodes the login picture of one head, before
    /// any session of that head opens. The broker runs it as the pre-login
    /// account, for inline bytes only, under limits it sets itself, so the
    /// request names only the head.
    ///
    /// References:
    /// - ADR-1100 D17: the login picture, decoded before the head's first
    ///   login prompt starts.
    /// - ADR-1400 D4: the broker starts the login picture's helper itself.
    LoginPicture { head: Head },
}

/// A power key that vtium.conf binds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerKey {
    Reboot,
    PowerOff,
    Suspend,
}

/// How a process the broker started ended: its exit code, or the signal
/// that killed it, 1 to [`SIGNAL_MAX`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Code(u8),
    Signal(u8),
}

/// An error number from the broker, 1 to [`ERRNO_MAX`], in a reply that
/// would otherwise carry a descriptor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Errno(pub u16);
