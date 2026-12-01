//! Words that `vtium check-config` shows on standard output when it checks
//! a candidate vtium.conf: the note on each key whose value the candidate
//! changes from the installed file. The rest of check-config's words are
//! in [`crate::notice::check_config`].

/// The note on the top-level key `key`, whose value the candidate file
/// changes from the installed vtium.conf. `when` is the key's sentence on
/// when a reload applies a change, from the key table. It follows the
/// candidate's path and the line that sets the key.
pub fn changed(key: &str, when: &str) -> String {
    format!("{key} differs from the installed vtium.conf. {when}")
}

/// The note on the key `key` of the look `look`, whose value the
/// candidate file changes from the installed vtium.conf, with `when` as
/// [`changed`] has it.
pub fn changed_in_look(look: &str, key: &str, when: &str) -> String {
    format!("Look {look:?}: {key} differs from the installed vtium.conf. {when}")
}

/// The note on the key `key` of the head `head`, whose value the
/// candidate file changes from the installed vtium.conf, with `when` as
/// [`changed`] has it.
pub fn changed_in_head(head: &str, key: &str, when: &str) -> String {
    format!("Head {head:?}: {key} differs from the installed vtium.conf. {when}")
}
