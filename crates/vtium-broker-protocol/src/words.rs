//! What vtium-broker-protocol says: why a reader refused a message, with
//! the name of the field it refused, and the errors of the socket between
//! vtium's root process and the console, and of the sealed files that
//! cross it. The console and the root process log them.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.

use std::fmt;

/// The console's error when vtium's root process does not answer an order
/// within its bound.
pub const NO_ANSWER: &str = "vtium's root process did not answer";

/// The console's error when vtium's root process has closed its end of the
/// socket.
pub const ROOT_GONE: &str = "vtium's root process has closed its socket";

/// The sealed file that carries a kernel font, as an error about it names
/// the file.
pub const KERNEL_FONT_FILE: &str = "the kernel font's file";

/// The sealed file that carries vtium.conf for a reload, as an error about
/// it names the file.
pub const CONF_FILE: &str = "vtium.conf's file";

/// The error for a file, `what`, that crossed the socket without its seals
/// against writes and a change of size.
pub fn not_sealed(what: impl fmt::Display) -> String {
    format!("{what} is not sealed")
}

/// The error for a sealed file, `what`, whose size is not the size its
/// order names.
pub fn wrong_bytes(what: impl fmt::Display) -> String {
    format!("{what} does not hold the bytes the order names")
}

/// A refused message of `n` bytes, while every message is `size` bytes.
pub fn wrong_size(
    f: &mut fmt::Formatter<'_>,
    n: impl fmt::Display,
    size: impl fmt::Display,
) -> fmt::Result {
    write!(f, "the message has {n} bytes, not {size}")
}

/// A refused message that the socket cut short.
pub const CUT_SHORT: &str = "the socket cut the message short";

/// A refused message whose kind, `k`, is not one vtium knows.
pub fn unknown_kind(f: &mut fmt::Formatter<'_>, k: impl fmt::Display) -> fmt::Result {
    write!(f, "the message's kind {k} is not one vtium knows")
}

/// A refused message whose field `name` is out of range. `name` is one of
/// the field names below.
pub fn out_of_range(f: &mut fmt::Formatter<'_>, name: impl fmt::Display) -> fmt::Result {
    write!(f, "the message's {name} is out of range")
}

/// A refused message with bytes set past its fields.
pub const PADDING: &str = "the message has bytes set past its fields";

/// A refused message that came with `n` descriptors, the wrong number for
/// its kind.
pub fn wrong_descriptors(f: &mut fmt::Formatter<'_>, n: impl fmt::Display) -> fmt::Result {
    write!(f, "the message came with {n} descriptors, the wrong number")
}

/// The console's error when its descriptor 3 is not the sequenced-packet
/// Unix socket from vtium's root process.
pub const NOT_ROOT_SOCKET: &str = "descriptor 3 is not the socket from vtium's root process";

/// A sender's error when an order's kind and the descriptor that goes with
/// it disagree.
pub const DESCRIPTOR_MISMATCH: &str = "an order goes with a descriptor exactly when it carries one";

/// A reader's error when a message's descriptors do not fit the room for
/// them.
pub const NO_DESCRIPTOR_ROOM: &str = "no room for the descriptor";

/// A sender's error when the socket took only part of a message.
pub const PART_SENT: &str = "the socket took part of a message";

/// The field "cell width" of a message, which the log line of a refused one
/// names.
pub const CELL_WIDTH: &str = "cell width";

/// The field "cell height" of a message, which the log line of a refused
/// one names.
pub const CELL_HEIGHT: &str = "cell height";

/// The field "helper kind" of a message, which the log line of a refused
/// one names.
pub const HELPER_KIND: &str = "helper kind";

/// The field "max bytes" of a message, which the log line of a refused one
/// names.
pub const MAX_BYTES: &str = "max bytes";

/// The field "largest file" of a message, which the log line of a refused
/// one names.
pub const LARGEST_FILE: &str = "largest file";

/// The field "power key" of a message, which the log line of a refused one
/// names.
pub const POWER_KEY: &str = "power key";

/// The field "reload's outcome" of a message, which the log line of a
/// refused one names.
pub const RELOADS_OUTCOME: &str = "reload's outcome";

/// The field "keys that wait" of a message, which the log line of a refused
/// one names.
pub const KEYS_THAT_WAIT: &str = "keys that wait";

/// The field "heads kept" of a message, which the log line of a refused one
/// names.
pub const HEADS_KEPT: &str = "heads kept";

/// The field "font width" of a message, which the log line of a refused one
/// names.
pub const FONT_WIDTH: &str = "font width";

/// The field "font height" of a message, which the log line of a refused
/// one names.
pub const FONT_HEIGHT: &str = "font height";

/// The field "conf bytes" of a message, which the log line of a refused one
/// names.
pub const CONF_BYTES: &str = "conf bytes";

/// The field "trial" of a message, the trial's id, which the log line of a
/// refused one names.
pub const TRIAL: &str = "trial";

/// The field "trial kind" of a message, which the log line of a refused
/// one names.
pub const TRIAL_KIND: &str = "trial kind";

/// The field "trial answer" of a message, which the log line of a refused
/// one names.
pub const TRIAL_ANSWER: &str = "trial answer";

/// The field "state file part" of a message, which the log line of a
/// refused one names.
pub const STATE_PART: &str = "state file part";

/// The field "head active answer" of a message, which the log line of a
/// refused one names.
pub const HEAD_ACTIVE: &str = "head active answer";

/// The field "identify answer" of a message, which the log line of a
/// refused one names.
pub const IDENTIFY: &str = "identify answer";
