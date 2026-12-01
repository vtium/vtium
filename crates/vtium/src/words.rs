//! Words the console shows that live in no catalog of their own yet: the
//! notice of a console whose output waits for the font helper, the start's
//! journal line for a font name that differs from a font set's only in
//! case, and the journal's warnings about a display the GPU path draws
//! into its own buffers. The rest of the console's notices are in
//! [`crate::notice`].

/// The one-line notice over a console whose program's output has waited
/// more than [`crate::head::PAUSE_NOTICE_AFTER`] for the font helper to
/// give the size of a font's character cells, after a font switch or a
/// text area request. It shows until the output flows again.
pub const OUTPUT_PAUSED: &str =
    "Output paused: vtium is waiting for the font helper to measure this font.";

/// The start's journal line for a `font-name` whose value, `name`, is no
/// font set's name, while the font set `set`'s name differs from it only
/// in case: it names `set` and tells the person to correct the name, in
/// the words check-config uses ([`crate::notice::check_config::other_case`]).
pub fn font_set_in_other_case(name: &str, set: &str) -> String {
    format!(
        "No font set is named {name:?}. {}",
        crate::notice::check_config::other_case(set)
    )
}

/// The journal's warning for display `display`, whose own buffers the GPU
/// cannot import, for the driver's reason `why`: the display takes buffers
/// in memory again, and the GPU path draws its frames through a copy.
#[cfg(feature = "gpu")]
pub fn gpu_cannot_import(display: &str, why: &str) -> String {
    format!(
        "Display {display}: the GPU cannot draw straight into the buffers it shows ({why}), so it draws them through a copy."
    )
}

/// The journal's warning for display `display`, whose frame failed on the
/// GPU path for `why` while the display lent its own buffer, which only
/// the GPU draws into: the frame is dropped, the next is drawn whole, and
/// the display's later failures go unlogged.
#[cfg(feature = "gpu")]
pub fn gpu_frame_dropped(display: &str, why: &str) -> String {
    format!(
        "Display {display}: a frame failed on the GPU path ({why}), so vtium drops it and draws the next frame whole. Later failures of this display's frames are not logged."
    )
}

/// The journal's warning for display `display`, which cannot change its
/// buffers to those its head's drawing path asks for, for `why`.
#[cfg(feature = "gpu")]
pub fn gpu_buffers_unchanged(display: &str, why: &str) -> String {
    format!("Display {display}: cannot change the buffers its head draws into ({why}).")
}
