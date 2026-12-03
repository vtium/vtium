//! What vtium-devices says: why vtium cannot write a rule that names a
//! display, which the console logs for a display that no rule claims.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.

use std::fmt;

/// A reason vtium cannot name a display: its monitor reports no EDID. It
/// shows in the log line of a display that no rule claims.
pub const NO_EDID: &str = "its monitor reports no EDID";

/// A reason vtium cannot name a display: its monitor's EDID has no serial
/// number.
pub const NO_SERIAL: &str = "its monitor's EDID carries no serial number";

/// A reason vtium cannot name a display: a rule cannot hold the maker or
/// serial number its EDID names.
pub const EDID_UNWRITABLE: &str =
    "its monitor's EDID names a maker or serial number that a rule cannot hold";

/// A reason vtium cannot name a display: a rule cannot hold the path of the
/// DisplayPort hub it hangs from.
pub const HUB_UNWRITABLE: &str =
    "its DisplayPort hub's path has a character that a rule cannot hold";

/// A reason vtium cannot name a display: the udev daemon gave its card no
/// ID_PATH.
pub const NO_CARD_PATH: &str = "udev gave its card no path (ID_PATH)";

/// A reason vtium cannot name a display: no udev daemon runs to give its
/// card an ID_PATH.
pub const NO_UDEV: &str = "no udev daemon runs to give its card a path (ID_PATH)";

/// A reason vtium cannot name a display: a rule cannot hold its card's path
/// or its connector's name.
pub const PORT_UNWRITABLE: &str =
    "its card's path or its connector's name has a character that a rule cannot hold";

/// The reason vtium cannot name a display when no part of it fails on its
/// own: it reports nothing a rule can match.
pub const NOTHING_TO_MATCH: &str = "it reports nothing a rule can match";

/// The reasons vtium cannot name a display, when there are several: `first`
/// holds all but the last, joined by commas, and `last` the last.
pub fn reasons_and(first: impl fmt::Display, last: impl fmt::Display) -> String {
    format!("{first}, and {last}")
}

/// The log line of a display that no rule claims and that vtium cannot
/// write a rule for, with the reasons in `because`.
pub fn no_rule(because: impl fmt::Display) -> String {
    format!("vtium cannot write a rule that names this display, because {because}.")
}
