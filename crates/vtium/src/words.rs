//! Words the console shows that live in no catalog of their own yet: the
//! notice of a console whose output waits for the font helper, and the
//! start's journal line for a font name that differs from a font set's
//! only in case. The rest of the console's notices are in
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
