//! What vtium says of the batch, `/etc/vtium/batch.conf`, and of the lists
//! of active resources beside it: what each finding means and what to do,
//! in check-config's report and vtium-config's Problems list, and the
//! font helper's reason for a font file the batch does not list.
//!
//! References:
//! - ADR-1205 D4, as amended on 2026-11-27: the batch, the lists, their
//!   bounds, and a resource that is not active.
//! - ADR-1514 D1: the words of batch.rs and its folder.

use std::fmt;

/// A list of active resources that a list of the administrator's folder
/// of the same name turns off, as vtium-config's list of lists shows its
/// state.
pub const TURNED_OFF: &str = "turned off";

/// check-config's error on the list of active resources at `path`,
/// which the trust rule refuses, `why`: vtium activates nothing from it.
pub fn list_refused(
    f: &mut fmt::Formatter<'_>,
    path: impl fmt::Display,
    why: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{path}: vtium activates nothing from this list of active fonts, color schemes, effects and pointer themes, because {why}"
    )
}

/// What follows [`list_refused`] when the refused list's name still
/// turns off the package's list `masked`.
pub fn list_still_masks(f: &mut fmt::Formatter<'_>, masked: impl fmt::Display) -> fmt::Result {
    write!(f, " Its name still turns off the package's list {masked}.")
}

/// check-config's error on the list at `path`, which comes after the
/// `lists_max` entries vtium takes from its folder.
pub fn list_past_limit(
    f: &mut fmt::Formatter<'_>,
    path: impl fmt::Display,
    lists_max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{path}: vtium activates nothing from this list of active resources, because vtium takes at most {lists_max} entries from its folder, in the byte order of their names, and this one comes after them. Remove the lists this machine does not need."
    )
}

/// check-config's line that counts the `count` more lists past the
/// limit, beyond the first `errors_max` it names.
pub fn more_lists(
    f: &mut fmt::Formatter<'_>,
    count: impl fmt::Display,
    lists_max: impl fmt::Display,
    errors_max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium also activates nothing from {count} more lists of active resources past the first {lists_max} of their folders. Only the first {errors_max} of those are listed."
    )
}

/// check-config's error on the list at `path`, which would take the
/// merged batch past `merged_batch_max` bytes.
pub fn list_past_bound(
    f: &mut fmt::Formatter<'_>,
    path: impl fmt::Display,
    merged_batch_max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{path}: vtium activates nothing from this list of active resources, because the paths of the lists before it already come close to {merged_batch_max} bytes, the most vtium holds, and this list would pass that. Remove the lists this machine does not need."
    )
}

/// check-config's error on the line `line` of the list or batch at
/// `path`, for the fault `fault`: vtium ignores the line.
pub fn line_ignored(
    f: &mut fmt::Formatter<'_>,
    path: impl fmt::Display,
    line: impl fmt::Display,
    fault: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{path}:{line}: {fault}. Because of this, vtium ignores the line."
    )
}

/// check-config's line that counts the `count` more faulty lines of the
/// file at `path`, beyond the first `errors_max` it names.
pub fn more_lines(
    f: &mut fmt::Formatter<'_>,
    path: impl fmt::Display,
    count: impl fmt::Display,
    errors_max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{path}: vtium also ignores {count} more lines of this file. Only the first {errors_max} are listed."
    )
}

/// check-config's error on the folder of lists at `path`, which vtium
/// cannot list, `why`: vtium activates nothing from it.
pub fn lists_folder_unreadable(
    f: &mut fmt::Formatter<'_>,
    path: impl fmt::Display,
    why: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{path}: vtium cannot list the entries in this folder of lists of active resources: {why}. vtium activates nothing from it. Check that root can read it."
    )
}

/// Why the font helper refuses a font file the batch does not list, as
/// what follows "because" in its reason.
pub const NOT_ACTIVE: &str = "it is not among the active fonts.";

/// What follows a refused font file's path in the font helper's reason,
/// before why vtium refuses the file. `vtium check-config` reads the path
/// and the why back from the helper's answer to a sources query.
pub const MISSING_BECAUSE: &str = ": vtium treats this file as missing, because ";

/// The fault of a line of the batch or a list that holds no absolute
/// path, before [`line_ignored`]'s period.
pub const LINE_NOT_ABSOLUTE: &str =
    "This line does not hold an absolute path, one that starts with /";

/// The fault of a line whose path holds `..`.
pub const LINE_PARENT_STEP: &str =
    "This path holds `..`, so vtium cannot tell which folder it names without following it";

/// The fault of a line longer than the longest path Linux takes.
pub const LINE_TOO_LONG: &str = "This line is longer than the longest path Linux takes";

/// The fault of a line that is not UTF-8 text.
pub const LINE_NOT_UTF8: &str = "This line is not UTF-8 text";

/// The fault of a line that holds a NUL byte.
pub const LINE_NUL: &str = "This line holds a NUL byte, which no file's path can hold";

/// The fault of a line of a list that turns a path off, which only
/// batch.conf may do.
pub const LINE_OFF_IN_LIST: &str =
    "This line starts with -, which turns a path off, and only batch.conf can turn a path off";

/// check-config's note on the batch at `path`, which does not exist:
/// vtium uses the list of a fresh install, and how to activate a resource.
pub fn batch_missing(f: &mut fmt::Formatter<'_>, path: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "{path}: The list of active fonts, color schemes, effects and pointer themes does not exist. vtium uses the list of a fresh install instead: the built-in font, Cullet Mono, Terminus, Unifont, the console font that vconsole.conf names, the color schemes vtium ships, and vtium's pointer file. To activate a resource, press Space on it in vtium-config's Fonts, Effects or Looks tab, or run vtium-config activate PATH, then install the change. vtium-config then writes this file with the fresh-install list and your change. If you write the file by hand instead, it replaces the fresh-install list, so list every path that stays active, vtium's own fonts, color schemes and pointer file included."
    )
}

/// check-config's error on the batch at `path`, which vtium does not
/// read, `why`: vtium uses the list of a fresh install.
pub fn batch_refused(
    f: &mut fmt::Formatter<'_>,
    path: impl fmt::Display,
    why: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{path}: vtium ignores this list of active fonts, color schemes, effects and pointer themes and uses the list of a fresh install, because {why}"
    )
}

/// Why vtium does not read the batch: it is longer than `batch_max`
/// bytes, after "because" in [`batch_refused`].
pub fn batch_too_large(f: &mut fmt::Formatter<'_>, batch_max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "the file is longer than {batch_max} bytes, the most vtium reads. Remove the lines it does not need."
    )
}

/// Why vtium does not read the batch: its path names no regular file.
pub const BATCH_NOT_A_FILE: &str = "the path does not name a regular file.";

/// Why vtium does not read the batch: the system's error `kind`.
pub fn batch_unreadable(f: &mut fmt::Formatter<'_>, kind: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium cannot read the file: {kind}. Check that root can read it."
    )
}

/// check-config's line that counts the `count` more faulty lines of the
/// batch at `path`, beyond the first `errors_max` it names.
pub fn more_lines_of(
    path: impl fmt::Display,
    count: impl fmt::Display,
    errors_max: impl fmt::Display,
) -> String {
    format!(
        "{path}: vtium also ignores {count} more lines of this file. Only the first {errors_max} are listed."
    )
}
