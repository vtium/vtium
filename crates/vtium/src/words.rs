//! Words the console shows that live in no catalog of their own yet: the
//! notice of a console whose output waits for the font helper. The rest of
//! the console's notices are in [`crate::notice`].

/// The one-line notice over a console whose program's output has waited
/// more than [`crate::head::PAUSE_NOTICE_AFTER`] for the font helper to
/// give the size of a font's character cells, after a font switch or a
/// text area request. It shows until the output flows again.
pub const OUTPUT_PAUSED: &str =
    "Output paused: vtium is waiting for the font helper to measure this font.";
