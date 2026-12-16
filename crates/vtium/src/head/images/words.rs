//! Words of `head::images`: the log lines, errors and texts that its
//! files show a person.

#[cfg(feature = "images")]
use std::fmt;

/// A warning that `login_unsupported` logs.
#[cfg(not(feature = "images"))]
pub const BUILD_CANNOT_SHOW_PICTURES: &str =
    "vtium ignores login-image. This build of vtium cannot show pictures.";

/// A warning that `hosts` logs.
#[cfg(feature = "images")]
pub fn files_shared_memory_png<R>(
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium answers each picture from a file or shared memory, and each PNG or zlib picture, as if no image helper runs: {why}"
    ))
}

/// A warning that `Watch::new` logs.
#[cfg(feature = "images")]
pub fn cannot_watch_image_helpers<R>(
    error: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the reply of the image helper waits for the next wake of vtium's loop. vtium cannot watch the image helper's socket ({error})"
    ))
}

/// Text that `Login::step` shows or passes on.
#[cfg(feature = "images")]
pub const IMAGE_HELPER_DID_ANSWER: &str = "the image helper did not answer within 2 seconds";

/// Text that `Login::ask` shows or passes on.
#[cfg(feature = "images")]
pub const SCREEN_HAS_ROOM_PICTURE: &str = "the screen has no room for the picture";

/// Text that `Login::ask` shows or passes on.
#[cfg(feature = "images")]
pub const IMAGE_HELPER_CANNOT_START: &str = "the image helper cannot start";

/// Text that `Login::finish` shows or passes on.
#[cfg(feature = "images")]
pub const FILE_DOES_DECODE_PNG: &str = "the file does not decode as a PNG or JPEG picture";

/// Text that `Login::finish` shows or passes on.
#[cfg(feature = "images")]
pub fn picture_larger_than_pixels(
    largest: impl fmt::Display,
    largest2: impl fmt::Display,
) -> String {
    format!("the picture is larger than {largest}×{largest2} pixels or 256 MiB")
}

/// Text that `Login::finish` shows or passes on.
#[cfg(feature = "images")]
pub const IMAGE_HELPER_CANNOT_DECODE: &str = "the image helper cannot decode the picture";

/// Text that `Login::finish` shows or passes on.
#[cfg(feature = "images")]
pub const IMAGE_HELPER_SENT_PICTURE: &str = "the image helper sent no picture";

/// Text that `Login::finish` shows or passes on.
#[cfg(feature = "images")]
pub const IMAGE_HELPERS_PICTURE_DOES: &str = "the image helper's picture does not fit the screen";

/// Text that `Login::finish` shows or passes on.
#[cfg(feature = "images")]
pub const IMAGE_HELPERS_PICTURE_CANNOT: &str = "vtium cannot read the image helper's picture";

/// Text that `Login::fail` shows or passes on.
#[cfg(feature = "images")]
pub fn cannot_show_login_picture(path: impl fmt::Display, why: impl fmt::Display) -> String {
    format!(
        "vtium cannot show the login picture {path}: {why}. vtium starts the login prompt without the picture."
    )
}

/// Text that `bool::place` shows or passes on.
#[cfg(feature = "images")]
pub fn cannot_show_login_picture_2(value: impl fmt::Display) -> String {
    format!(
        "vtium cannot show the login picture {value}: the console's image memory cannot hold the picture. vtium starts the login prompt without the picture."
    )
}

/// Text that head/images/login.rs shows or passes on.
#[cfg(feature = "images")]
pub const MAY_READ_FILE: &str = "vtium may not read the file";

/// An error that `open` gives.
#[cfg(feature = "images")]
pub const FILE_DOES_EXIST: &str = "the file does not exist";

/// An error that `open` gives.
#[cfg(feature = "images")]
pub fn cannot_open_file(e: impl fmt::Display) -> String {
    format!("vtium cannot open the file ({e})")
}

/// An error that `open` gives.
#[cfg(feature = "images")]
pub fn cannot_read_file(e: impl fmt::Display) -> String {
    format!("vtium cannot read the file ({e})")
}

/// An error that `open` gives.
#[cfg(feature = "images")]
pub const FILE_REGULAR_FILE: &str = "the file is not a regular file";

/// An error that `picture_file` gives.
#[cfg(feature = "images")]
pub const FILE_PNG_JPEG_PICTURE: &str = "the file is not a PNG or JPEG picture";

/// An error that `read` gives.
#[cfg(feature = "images")]
pub const FILE_LARGER_THAN_MIB: &str = "the file is larger than 64 MiB";
