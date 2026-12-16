//! What vtium's display path says about a card or a display outside the
//! two-dimensional KMS path: the errors and notes of the card, of fbdev and
//! of KMS's blobs and properties, which the console logs.
//!
//! A function for a log line takes the log call last, as `out`, and hands
//! it the text: `words::name(.., crate::log_to::warn("vt"))` logs a line
//! under the target `vt`. The logger formats the text once, as a
//! `log::warn!` at the call site would, and no `String` is made for it.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.
//! - ADR-1514 D6: what moving the console's words may cost its binary.

use std::fmt;

/// A message of the display path about a card or a display. The console
/// logs it.
pub const CARD_CRTC_CONNECTOR_COUNTS_CHANGED_EVERY: &str =
    "the card's CRTC and connector counts changed at every read";

/// A message of the display path about a card or a display. The console
/// logs it.
#[cfg(feature = "gpu")]
pub fn card_takes_no_layout_modifier_buffer(modifier: impl fmt::LowerHex) -> String {
    format!("the card takes no layout modifier, and the buffer's layout is {modifier:#x}")
}

/// A message of the display path about a card or a display. The console
/// logs it.
pub fn cannot_destroy_dumb_buffer_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot destroy a dumb buffer: {e}"))
}

/// A message of the display path about a card or a display. The console
/// logs it.
pub const DISPLAY_ONLINE: &str = "the display is not online";

/// A message of the display path about a card or a display. The console
/// logs it.
pub fn cannot_unblank_framebuffer_after_tried_retries(
    tried: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot unblank the framebuffer after {tried} retries: {e}"
    ))
}

/// A message of the display path about a card or a display. The console
/// logs it.
pub fn cannot_unblank_framebuffer_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot unblank the framebuffer: {e}"))
}

/// A message of the display path about a card or a display. The console
/// logs it.
pub fn render_thread_held_framebuffer_ms_past(
    n: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "the render thread held the framebuffer for {n} ms past the VT release"
    ))
}

/// A message of the display path about a card or a display. The console
/// logs it.
pub fn framebuffer_bits_pixel_1_16_24(bits_per_pixel: impl fmt::Display) -> String {
    format!("the framebuffer has {bits_per_pixel} bits a pixel, not 1, 16, 24 or 32")
}

/// A message of the display path about a card or a display. The console
/// logs it.
pub const FRAMEBUFFER_NEITHER_TRUE_COLOR_NOR_1: &str =
    "the framebuffer is neither true color nor 1-bit";

/// A message of the display path about a card or a display. The console
/// logs it.
pub const FRAMEBUFFER_CHANNELS_PASS_8_BITS: &str = "the framebuffer's channels pass 8 bits";

/// A message of the display path about a card or a display. The console
/// logs it.
pub const FB_VISUAL_MONO10_1_BIT_DISPLAY: &str = ", FB_VISUAL_MONO10: a 1-bit display";

/// A message of the display path about a card or a display. The console
/// logs it.
pub const FB_VISUAL_MONO01_1_BIT_DISPLAY: &str = ", FB_VISUAL_MONO01: a 1-bit display";

/// A message of the display path about a card or a display. The console
/// logs it.
pub const CANNOT_READ_REFRESH_RATE_TAKING_60: &str = "cannot read the refresh rate; taking 60 Hz";

/// A message of the display path about a card or a display. The console
/// logs it.
pub fn cannot_arm_framebuffer_timer(
    error: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot arm the framebuffer's timer: {error}"))
}

/// A message of the display path about a card or a display. The console
/// logs it.
pub fn blob_len_bytes_past_blob_max(len: impl fmt::Display, blob_max: impl fmt::Display) -> String {
    format!("the blob size ({len} bytes) exceeds vtium's limit of {blob_max} bytes")
}

/// A message of the display path about a card or a display. The console
/// logs it.
pub fn blob_changed_len_again_bytes_between(
    len: impl fmt::Display,
    again: impl fmt::Display,
) -> String {
    format!("the blob changed from {len} to {again} bytes between two reads")
}

/// A message of the display path about a card or a display. The console
/// logs it.
pub fn count_what_past_max_vtium(
    count: impl fmt::Display,
    what: impl fmt::Display,
    max: impl fmt::Display,
) -> String {
    format!("it has {count} {what}, past the {max} vtium reads")
}

/// A message of the display path about a card or a display. The console
/// logs it.
pub fn what_changed_sized_filled_between_two(
    what: impl fmt::Display,
    sized: impl fmt::Display,
    filled: impl fmt::Display,
) -> String {
    format!("its {what} changed from {sized} to {filled} between two reads")
}
