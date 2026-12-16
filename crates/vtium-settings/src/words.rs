//! What vtium-settings says of the files beside vtium.conf: why the trust
//! rule refuses a resource file, and why the place it sits on is
//! unsteady; a color scheme's errors; the name of a display with no
//! connector; and why vtium-config cannot replace a file. check-config
//! prints them, vtium-config's Problems list and messages show them, and
//! the journal logs a refused resource.
//!
//! References:
//! - ADR-1205 D4: the trust rule, and a resource that is not active.
//! - ADR-1205 D10: the color schemes.
//! - ADR-1514 D1: the words of the files at the crate's root.

use std::fmt;

/// Why vtium treats a resource file as missing: its path is not plain,
/// after "because" in a refusal.
pub const CHECK_NOT_PLAIN: &str = "the path of a resource must be absolute and must not hold `..`.";

/// Why vtium treats a resource file as missing: no file is there.
pub const CHECK_MISSING: &str = "no file exists at that path.";

/// Why vtium treats a resource file as missing: `at` on its path is a
/// symbolic link.
pub fn check_link(f: &mut fmt::Formatter<'_>, at: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "{at} is a symbolic link. vtium does not follow a symbolic link to a resource."
    )
}

/// Why vtium treats a pointer theme's file as missing: the symbolic link
/// `link` leads outside the theme's folder `theme`.
pub fn check_leaves_theme(
    f: &mut fmt::Formatter<'_>,
    link: impl fmt::Display,
    theme: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "the symbolic link {link} leads outside the pointer theme's folder {theme}."
    )
}

/// Why vtium treats a resource file as missing: `at` is not a regular
/// file.
pub fn check_not_a_file(f: &mut fmt::Formatter<'_>, at: impl fmt::Display) -> fmt::Result {
    write!(f, "{at} is not a regular file.")
}

/// Why vtium treats a resource file as missing: `at` on its path is not
/// a folder.
pub fn check_not_a_folder(f: &mut fmt::Formatter<'_>, at: impl fmt::Display) -> fmt::Result {
    write!(f, "{at} is not a folder.")
}

/// Why vtium treats a resource file as missing: `at` changed while vtium
/// opened it.
pub fn check_swapped(f: &mut fmt::Formatter<'_>, at: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "another file or folder took the place of {at} while vtium opened that path."
    )
}

/// Why vtium treats a resource file as missing: it cannot read `at`,
/// for the system's error `kind`.
pub fn check_unreadable(
    f: &mut fmt::Formatter<'_>,
    at: impl fmt::Display,
    kind: impl fmt::Display,
) -> fmt::Result {
    write!(f, "vtium cannot read {at}: {kind}.")
}

/// Why vtium treats a resource file as missing: the batch,
/// `batch_file`, does not list it.
pub fn check_inactive(f: &mut fmt::Formatter<'_>, batch_file: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "the file is not active: {batch_file} does not list the file."
    )
}

/// A resource file `path` that vtium treats as missing, with the
/// `check` it failed, as check-config and the journal show it.
pub fn refused(
    f: &mut fmt::Formatter<'_>,
    path: impl fmt::Display,
    check: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{path}: vtium treats this file as missing, because {check}"
    )
}

/// Why a resource is unsteady: vtium cannot find the filesystem that
/// holds `path`, after "because" in a refusal.
pub fn unsteady_unknown(f: &mut fmt::Formatter<'_>, path: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium cannot find the filesystem that holds {path} in the mount table"
    )
}

/// The start of why a resource is unsteady: the mount point `point` it
/// sits on, which one of the clauses below follows.
pub fn sits_on(f: &mut fmt::Formatter<'_>, point: impl fmt::Display) -> fmt::Result {
    write!(f, "the file is on {point}")
}

/// After [`sits_on`]: the filesystem is a network one, of type `fstype`.
pub fn on_network(f: &mut fmt::Formatter<'_>, fstype: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        ", a network filesystem ({fstype}), which can change or go away while vtium runs"
    )
}

/// After [`sits_on`]: the filesystem is a FUSE one, of type `fstype`.
pub fn on_fuse(f: &mut fmt::Formatter<'_>, fstype: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        ", a FUSE filesystem ({fstype}), which a program serves and can change while vtium runs"
    )
}

/// After [`sits_on`]: the mount point is an automount point.
pub const ON_AUTOMOUNT: &str =
    ", an automount point, which the system mounts only when a program asks for it";

/// After [`sits_on`]: the mount point is below the automount point
/// `automount`.
pub fn below_automount(f: &mut fmt::Formatter<'_>, automount: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        ", below the automount point {automount}, which the system mounts only when a program asks for it"
    )
}

/// After [`sits_on`]: the filesystem is on the removable disk `disk`.
pub fn on_removable(f: &mut fmt::Formatter<'_>, disk: impl fmt::Display) -> fmt::Result {
    write!(f, ", on the removable disk {disk}")
}

/// After [`sits_on`]: the filesystem is on `disk`, a disk on a USB bus.
pub fn on_usb(f: &mut fmt::Formatter<'_>, disk: impl fmt::Display) -> fmt::Result {
    write!(f, ", on {disk}, a USB disk that a person can unplug")
}

/// After [`sits_on`]: the filesystem is a loop device whose file
/// `file` fails the same check, `why`.
pub fn on_loop(
    f: &mut fmt::Formatter<'_>,
    file: impl fmt::Display,
    why: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        ", a loop device that reads the file {file}, and that file fails the same check: {why}"
    )
}

/// After [`sits_on`]: vtium cannot tell whether `source` is on a
/// removable disk.
pub fn on_unknown_disk(f: &mut fmt::Formatter<'_>, source: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        ", and sysfs does not tell vtium whether {source} is on a removable disk"
    )
}

/// The error on a line of a color scheme that is not a setting.
pub const PALETTE_NOT_KEY_VALUE: &str = "This line is not a setting. Each line of a color scheme reads key = value, or is a comment that starts with #.";

/// The error on the color `value` of the key `key`, which vtium cannot
/// read, with the forms a color takes.
pub fn palette_bad_color(
    f: &mut fmt::Formatter<'_>,
    value: impl fmt::Display,
    key: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium cannot read the color {value} of {key}. A color is #rrggbb, rrggbb or an X11 color name, such as DarkSlateGray."
    )
}

/// The error on a `palette` line `value` that does not read N=COLOR.
pub fn palette_bad_entry(f: &mut fmt::Formatter<'_>, value: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The value {value} does not read N=COLOR. N is a color number from 0 to 255: decimal, or binary, octal or hexadecimal after 0b, 0o or 0x."
    )
}

/// The error on the color number `index`, past the last of the 256.
pub fn palette_past_last_color(
    f: &mut fmt::Formatter<'_>,
    index: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The color number {index} is larger than 255. The 256 colors have the numbers 0 to 255."
    )
}

/// The error on a color scheme file that is not UTF-8 text.
pub const PALETTE_NOT_TEXT: &str = "The file is not UTF-8 text.";

/// The error on a color scheme file larger than `palette_file_max`
/// bytes.
pub fn palette_too_large(
    f: &mut fmt::Formatter<'_>,
    palette_file_max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The file is larger than {palette_file_max} bytes. A color scheme holds at most {palette_file_max} bytes."
    )
}

/// The error on a color scheme file named `custom`, the name of the
/// colors vtium.conf's palette-* keys set.
pub fn palette_shadows_custom(
    f: &mut fmt::Formatter<'_>,
    custom: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium never reads this file. Its name, {custom}, stands for the colors that vtium.conf's keys palette-black to palette-background set. Give the file another name."
    )
}

/// The error on a color scheme file named as the built-in scheme `name`.
pub fn palette_shadows(f: &mut fmt::Formatter<'_>, name: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium never reads this file, because the built-in color scheme {name} has the same name. Give the file another name."
    )
}

/// The error on a color scheme file that the trust rule refuses,
/// `check`.
pub fn palette_refused(f: &mut fmt::Formatter<'_>, check: impl fmt::Display) -> fmt::Result {
    write!(f, "vtium treats the file as missing, because {check}")
}

/// The error on a color scheme that is not active, with how to activate
/// it: a color scheme is active while the batch, `batch_file`, lists it.
pub fn palette_inactive(f: &mut fmt::Formatter<'_>, batch_file: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium treats the file as missing, because the color scheme is not active. A color scheme is active while {batch_file} lists the file's path. To activate the color scheme, select it on vtium-config's Looks tab and press [Space]. Or run vtium-config activate with the file's path. Then install the change."
    )
}

/// The error on a color scheme file vtium cannot read, for the system's
/// error `kind`.
pub fn palette_unreadable(f: &mut fmt::Formatter<'_>, kind: impl fmt::Display) -> fmt::Result {
    write!(f, "vtium cannot read the file: {kind}.")
}

/// After the first error of a color scheme, one more error that the line
/// does not name, in [`scheme_failed`].
pub const ONE_MORE_ERROR: &str = " 1 more error.";

/// After the first error of a color scheme, `n` more errors, two or
/// more, that the line does not name, in [`scheme_failed`].
pub fn more_errors(n: impl fmt::Display) -> String {
    format!(" {n} more errors.")
}

/// The journal's line on the color scheme `name`, read at `at`, that
/// vtium does not draw: its first error `why`, `more`, and `instead`,
/// what vtium draws in its place.
pub fn scheme_failed(
    name: impl fmt::Display,
    at: impl fmt::Display,
    why: impl fmt::Display,
    more: impl fmt::Display,
    instead: impl fmt::Display,
) -> String {
    format!("Color scheme {name} ({at}): {why}{more} {instead}")
}

/// The name of a display that reports no connector and no serial, by its
/// place `n` among the displays, in the messages that name it.
pub fn unnamed_display(n: impl fmt::Display) -> String {
    format!("display {n}")
}

/// Why vtium-config cannot replace the file at `path`: it is not a
/// regular file.
pub fn not_replaceable(path: impl fmt::Display) -> String {
    format!("vtium-config cannot replace {path}, because the path is not a regular file")
}

/// Why vtium-config keeps no copy of the earlier file: it is not a
/// regular file.
pub const EARLIER_NOT_A_FILE: &str = "vtium-config keeps no copy of the earlier file, because the earlier file is not a regular file";

/// Why vtium-config cannot replace the file at `path`: `name` is not
/// the name of a file in its folder.
pub fn not_in_folder(path: impl fmt::Display, name: impl fmt::Debug) -> String {
    format!("vtium-config cannot replace {path}: {name:?} is not the name of a file in the folder")
}

/// Why vtium-config cannot replace a file: its path has no file name.
pub const NO_FILE_NAME: &str = "the path has no file name";

/// The journal's warning on the vtlook `vtlook` of head `head`, in a
/// build without frame filters. It lives here, not in the vtlook
/// module's words.rs, because that module builds only with frame
/// filters.
pub fn no_filters_build(head: impl fmt::Display, vtlook: impl fmt::Display) -> String {
    format!(
        "Display group {head} draws the built-in vtlook instead of vtlook {vtlook}. This build of vtium has no frame filters."
    )
}
