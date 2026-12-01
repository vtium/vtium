//! The messages between the broker and the drawer, and the socket that
//! carries them.
//!
//! The broker runs as root and the drawer runs as the account `vtium`, so
//! every message the drawer sends is untrusted input to a root process.
//! Each message is exactly [`SIZE`] bytes, and the reader checks every
//! field before it hands the message on: a kind it does not know, a field
//! outside its range, a byte set past the fields, a message of another
//! size, or a descriptor where none belongs refuses the whole message.
//! The encoding is canonical, so a message the reader accepts encodes back
//! to the same bytes, which the fuzz target `protocol` checks.
//!
//! The two ends share one `SOCK_SEQPACKET` socket, which keeps each
//! message whole. A descriptor travels with the one message it belongs to,
//! as `SCM_RIGHTS`, and only the broker sends descriptors.
//!
//! All numbers are little-endian. Bytes 0 and 1 hold the kind, bytes 2
//! and 3 are zero, and the body follows from byte 4. Each kind's body is
//! laid out in the order of its fields below, and the rest of the message
//! is zero.
//!
//! The broker in the vtium crate and the drawer both speak this protocol,
//! so it is a crate of its own, which depends on std and rustix only.
//!
//! References:
//! - ADR-1400 D4, "The device protocol": the requests and orders, the
//!   fixed size, the checks before the broker acts, and `SCM_RIGHTS`.
//! - ADR-1513 D4: why the protocol is a crate of its own.

#![forbid(unsafe_code)]
// Determinism under hostile input (docs/architecture.md, "Determinism"):
// the broker runs as root and reads what the drawer sends, so nothing the
// drawer sends can panic it.
#![deny(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo
)]

use std::fmt;

mod courier;
mod fields;
mod kernel_font;
mod link;
mod messages;
mod reload;
mod sealed;
mod wire;

pub use courier::{Arrived, CALL_BOUND_MS, Courier};
pub use fields::{ConsoleRef, DevicePath, Display, Errno, Grid, Head, Helper, PowerKey, Status};
pub use kernel_font::{FontFile, KernelFont};
pub use link::{Got, Link, Refused};
pub use messages::{Order, Request};
pub use reload::{
    CONF_BYTES_MAX, ConfFile, KEYS_MAX, KeySet, NotApplied, Reloaded, SESSIONS_END_MAX,
};

/// The size of every message, in bytes.
pub const SIZE: usize = 128;

/// The longest device path, in bytes. A device node's path under `/dev/`
/// is short, such as `/dev/dri/card0` or `/dev/input/event12`.
pub const PATH_MAX: usize = 63;

/// The longest head name, in characters, the same bound vtium.conf puts
/// on a `[head NAME]` section.
pub const NAME_MAX: usize = 64;

/// The highest VT number. The kernel has 63 VTs, `MAX_NR_CONSOLES` in
/// `include/uapi/linux/vt.h`, and the lowest is 1.
pub const VT_MAX: u8 = 63;

/// The widest or tallest character cell, in pixels, that a session's
/// request may name. vtium's largest font at its largest zoom stays far
/// below it.
pub const CELL_MAX: u32 = 1024;

/// The highest signal number. Linux numbers its signals from 1 to 64.
pub const SIGNAL_MAX: u8 = 64;

/// The highest error number. Linux's errors run from 1 to 4095.
pub const ERRNO_MAX: u16 = 4095;

/// The most bytes an image helper's request may name, as its budget or as
/// its largest reply file: 4 GiB, past any budget vtium.conf names.
pub const IMAGE_BYTES_MAX: u64 = 1 << 32;

/// The widest kernel font, in pixels, that the kernel's font call gives.
pub const FONT_WIDTH_MAX: u8 = 32;

/// The tallest kernel font, in pixels, that the kernel's tall font call
/// gives.
pub const FONT_HEIGHT_MAX: u8 = 64;

/// The most glyphs a kernel font holds.
pub const FONT_GLYPHS_MAX: u16 = 512;

/// `EINVAL`, the error in the answer to a refused request.
const EINVAL: u16 = 22;

/// Why the reader refused a message. The broker acts on no part of a
/// refused message, apart from answering a request that waits for an
/// answer with an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The message is not [`SIZE`] bytes long.
    Size(usize),
    /// The socket cut the message or its descriptors short.
    Truncated,
    /// The message's kind is not one this direction carries.
    Kind(u16),
    /// The named field is outside the values it allows.
    Field(&'static str),
    /// A byte past the message's fields is not zero.
    Padding,
    /// The message came with this many descriptors, where its kind
    /// carries a different number.
    Descriptors(usize),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Size(n) => write!(f, "the message has {n} bytes, not {SIZE}"),
            Refusal::Truncated => write!(f, "the socket cut the message short"),
            Refusal::Kind(k) => write!(f, "the message's kind {k} is not one vtium knows"),
            Refusal::Field(name) => write!(f, "the message's {name} is out of range"),
            Refusal::Padding => write!(f, "the message has bytes set past its fields"),
            Refusal::Descriptors(n) => {
                write!(f, "the message came with {n} descriptors, the wrong number")
            }
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "a test fails by panicking"
)]
mod tests;
