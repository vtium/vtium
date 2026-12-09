//! What vtium says of vtium.conf's flow, its heads, looks and rules: every
//! error, warning and note a check of the file finds, what vtium drops for
//! each error, what a start does with the file, the console line of each
//! outcome and what to do next, and the lines on the fonts a font set
//! needs. `vtium check-config` prints each error, warning and note after
//! the file and the line it names, as `/etc/vtium/vtium.conf:4: ...`, and
//! vtium-config's Problems list shows the same lines. The console shows an
//! error in the notice of a file it ignores. `vtium config fonts` prints
//! the lines on fonts after its list. The file's own syntax, such as
//! `[head NAME]` or `version = 1`, enters a text as a value, so the words
//! never change it, and so does the system's own error text.
//!
//! References:
//! - ADR-1401 D7: the messages, each a whole message that says what is
//!   wrong and what to do, and the console lines of the outcomes.
//! - ADR-1204 D7: what the fonts report says, and the help page it points
//!   to.
//! - ADR-1514 D1, D8: the words of messages.rs live in this file, and each
//!   `Display` implementation calls a function here that writes into the
//!   formatter.

use std::fmt;

/// `Syntax::UnclosedHeading`: A section heading that does not end in `]`.
pub fn syntax_unclosed_heading(
    f: &mut fmt::Formatter<'_>,
    closing: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "This section heading has no closing `{closing}`. Add one at the end of the line."
    )
}

/// `Syntax::HeadOneName`: `[head]` with no name or with more than one.
pub fn syntax_head_one_name(f: &mut fmt::Formatter<'_>, head: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "A head's heading takes one name with no spaces, such as `{head}`. Give it one name."
    )
}

/// `Syntax::LookOneName`: `[look]` with no name or with more than one.
pub fn syntax_look_one_name(f: &mut fmt::Formatter<'_>, look: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "A look's heading takes one name with no spaces, such as `{look}`. Give it one name."
    )
}

/// `Syntax::NotKeyValue`: A line of a section that takes keys with no `=` in
/// it.
pub fn syntax_not_key_value(
    f: &mut fmt::Formatter<'_>,
    key_value: impl fmt::Display,
    equals: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "This line should read `{key_value}`. Put an `{equals}` between the key and its value."
    )
}

/// `Syntax::RuleKind`: A rule that starts with neither kind.
pub fn syntax_rule_kind(
    f: &mut fmt::Formatter<'_>,
    display: impl fmt::Display,
    input: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "A rule starts with `{display}` or `{input}`. Start this rule with the kind of device it places."
    )
}

/// `Syntax::RuleArrow`: A rule with no `->`.
pub fn syntax_rule_arrow(
    f: &mut fmt::Formatter<'_>,
    arrow: impl fmt::Display,
    display_rule: impl fmt::Display,
    input_rule: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "This rule has no `{arrow}`. A rule reads `{display_rule}` or `{input_rule}`. Add `{arrow}` before the target."
    )
}

/// `Syntax::RuleOneTarget`: A rule with no target, or more than one, after
/// `->`.
pub fn syntax_rule_one_target(f: &mut fmt::Formatter<'_>, arrow: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "This rule has more than one target after `{arrow}`. Leave one target there."
    )
}

/// `Syntax::RuleMatch`: A rule with nothing between its kind and `->`.
pub fn syntax_rule_match(
    f: &mut fmt::Formatter<'_>,
    arrow: impl fmt::Display,
    star: impl fmt::Display,
    token: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "This rule matches nothing. Before `{arrow}`, write `{star}` or one or more `{token}` matches. Add what this rule should match."
    )
}

/// `Syntax::StarAlone`: `*` beside other tokens.
pub fn syntax_star_alone(f: &mut fmt::Formatter<'_>, star: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "`{star}` matches every device, so it cannot be combined with other matches. Remove the other matches, or remove the `{star}`."
    )
}

/// `Syntax::LabelKind`: A label line that starts with neither kind.
pub fn syntax_label_kind(
    f: &mut fmt::Formatter<'_>,
    display: impl fmt::Display,
    input: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "A label line starts with `{display}` or `{input}`. Start this line with the kind of device it labels."
    )
}

/// `Syntax::LabelEquals`: A label line with no `=` standing alone after its
/// match.
pub fn syntax_label_equals(
    f: &mut fmt::Formatter<'_>,
    equals: impl fmt::Display,
    display_label: impl fmt::Display,
    input_label: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "This label line has no `{equals}`. A label line reads `{display_label}` or `{input_label}`. Add `{equals}` between the match and the label."
    )
}

/// `Syntax::LabelEmpty`: A label line with nothing after its `=`.
pub fn syntax_label_empty(f: &mut fmt::Formatter<'_>, equals: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "This label line has no label after `{equals}`. Write the label after `{equals}`, or remove the line."
    )
}

/// `Syntax::LabelLong`: A label longer than [`LABEL_MAX`](crate::LABEL_MAX)
/// characters.
pub fn syntax_label_long(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "This label is longer than {max} characters. Shorten it to {max} characters or fewer."
    )
}

/// `Problem::NotAFile`: the path is not a regular file once symlinks are
/// followed.
pub const PROBLEM_NOT_A_FILE: &str =
    "This is not a regular file. Put vtium.conf's text in a regular file at this path.";

/// `Problem::Unreadable`: the file could not be read.
pub fn problem_unreadable(
    f: &mut fmt::Formatter<'_>,
    system_error: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium cannot read this file: {system_error}. Check that root can read it."
    )
}

/// `Untrusted::Owner`: owned by another user than the one trusted.
pub fn problem_untrusted_owner(
    f: &mut fmt::Formatter<'_>,
    path: impl fmt::Display,
    uid: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium does not trust this file: {path} belongs to user {uid}, not to root. Make root the owner of that path, and let only root write to it."
    )
}

/// `Untrusted::Writable`: writable by its group or by others.
pub fn problem_untrusted_writable(
    f: &mut fmt::Formatter<'_>,
    path: impl fmt::Display,
    mode: impl fmt::Octal,
) -> fmt::Result {
    write!(
        f,
        "vtium does not trust this file: other users can change {path} (mode {mode:o}). Make root the owner of that path, and let only root write to it."
    )
}

/// `Problem::TooLarge`: more than [`FILE_MAX`](crate::FILE_MAX) bytes.
pub fn problem_too_large(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "This file is too long: vtium reads at most {max} bytes. Remove what it does not need."
    )
}

/// `Problem::NotUtf8`: A line that is not UTF-8.
pub const PROBLEM_NOT_UTF8: &str = "This line is not UTF-8 text. Save the file as UTF-8.";

/// `Problem::LineTooLong`: A line longer than [`LINE_MAX`](crate::LINE_MAX)
/// bytes.
pub fn problem_line_too_long(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "This line is too long: a line holds at most {max} bytes. Shorten it."
    )
}

/// `Problem::ControlCharacter`: A control character other than tab, and other
/// than a carriage return ending a line.
pub fn problem_control_character(
    f: &mut fmt::Formatter<'_>,
    character: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "This line contains the control character {character}, which vtium.conf cannot contain. Delete it."
    )
}

/// `Problem::MissingVersion`: no `version` line above the first section.
pub fn problem_missing_version(
    f: &mut fmt::Formatter<'_>,
    version: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{version}` must be at the top of vtium.conf, above the first section. Add that line at the top."
    )
}

/// `Problem::UnknownVersion`: A version vtium does not know.
pub fn problem_unknown_version(
    f: &mut fmt::Formatter<'_>,
    v: impl fmt::Display,
    version: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium does not know version {v}; it reads only `{version}`. Change the version line to `{version}`."
    )
}

/// `Problem::DuplicateSection`: A second `[rules]`.
pub fn problem_duplicate_section(
    f: &mut fmt::Formatter<'_>,
    section: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The file has a second `[{section}]` section, and only one is allowed. Move this section's lines into the first one."
    )
}

/// `Problem::UnknownKey`: A key a section does not take.
pub fn problem_unknown_key(f: &mut fmt::Formatter<'_>, k: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "This section has no key named {k}. Check the spelling, or remove the line."
    )
}

/// `Problem::DuplicateKey`: A key a section already set.
pub fn problem_duplicate_key(f: &mut fmt::Formatter<'_>, k: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "`{k}` is already set above the first section. Keep one of the two lines."
    )
}

/// `Problem::DuplicateKey`: A key a section already set.
pub fn problem_duplicate_key_in_section(
    f: &mut fmt::Formatter<'_>,
    k: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{k}` is already set in this section. Keep one of the two lines."
    )
}

/// `Problem::BadName`: A head's or a profile's name outside the name rule.
pub fn problem_bad_name(
    f: &mut fmt::Formatter<'_>,
    n: impl fmt::Display,
    max: impl fmt::Display,
    punctuation: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The name {n} cannot be used: a name has 1 to {max} characters, each a letter, a digit or one of `{punctuation}`. Rename it."
    )
}

/// `Problem::ReservedName`: `roaming`, `ignore` or `off` as a head's name.
pub fn problem_reserved_name(f: &mut fmt::Formatter<'_>, n: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "A head cannot be named {n}: rules use {n} as a special target. Choose another name."
    )
}

/// `Problem::DuplicateHead`: two heads of one name.
pub fn problem_duplicate_head(f: &mut fmt::Formatter<'_>, n: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The file already has a head named {n}. Rename one of the two."
    )
}

/// `Problem::BadValue` of a key that takes one of the words `choices`.
pub fn takes_words(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    value: impl fmt::Display,
    choices: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{key}` cannot be {value}. Change it to one of {choices}."
    )
}

/// `Problem::BadValue` of a key that takes a character cell, each side
/// from `min` to `max` pixels with no leading zero, as a look's `cell`
/// does.
pub fn takes_cell(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    value: impl fmt::Display,
    min: impl fmt::Display,
    max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{key}` cannot be {value}. Change it to a character cell in pixels, WIDTHxHEIGHT, each side {min} to {max} with no leading zero, such as 8x16."
    )
}

/// `Problem::BadValue` of a key that takes `any` or a character cell, each
/// side from `min` to `max` pixels, as a look's `min-cell` does.
pub fn takes_cell_or_any(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    value: impl fmt::Display,
    min: impl fmt::Display,
    max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{key}` cannot be {value}. Change it to `any`, or to a character cell in pixels, WIDTHxHEIGHT, each side {min} to {max}, such as 8x16."
    )
}

/// `Problem::BadValue` of a key that takes a whole number with no maximum,
/// `min` or more, after the words it also takes, `words` and `or`.
pub fn takes_number_from(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    value: impl fmt::Display,
    words: impl fmt::Display,
    or: impl fmt::Display,
    min: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{key}` cannot be {value}. Change it to {words}{or}a whole number of {min} or more."
    )
}

/// `Problem::BadValue` of a key that takes a whole number from `min` to `max`,
/// after the words it also takes, `words` and `or`.
pub fn takes_number_between(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    value: impl fmt::Display,
    words: impl fmt::Display,
    or: impl fmt::Display,
    min: impl fmt::Display,
    max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{key}` cannot be {value}. Change it to {words}{or}a whole number from {min} to {max}."
    )
}

/// `Problem::BadValue` of a key that takes a number of seconds up to `max`.
pub fn takes_seconds(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    value: impl fmt::Display,
    max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{key}` cannot be {value}. Change it to a number of seconds up to {max}."
    )
}

/// `Problem::BadValue` of a key that takes text and is empty.
pub fn takes_text(f: &mut fmt::Formatter<'_>, key: impl fmt::Display) -> fmt::Result {
    write!(f, "`{key}` cannot be empty. Give it a value.")
}

/// `Problem::BadValue` of a key that takes a name, with what a name holds.
pub fn takes_name(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    value: impl fmt::Display,
    max: impl fmt::Display,
    punctuation: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{key}` cannot be {value}: a name has 1 to {max} characters, each a letter, a digit or one of `{punctuation}`. Change the name."
    )
}

/// `Problem::OutOfRange` of a key that takes a whole number with no maximum,
/// `min` or more, after the words it also takes.
pub fn range_from(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    value: impl fmt::Display,
    words: impl fmt::Display,
    or: impl fmt::Display,
    min: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{key}` cannot be {value}: it takes {words}{or}{min} or more."
    )
}

/// `Problem::OutOfRange` of a key that takes a whole number from `min` to
/// `max`, after the words it also takes.
pub fn range_between(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    value: impl fmt::Display,
    words: impl fmt::Display,
    or: impl fmt::Display,
    min: impl fmt::Display,
    max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{key}` cannot be {value}: it takes {words}{or}{min} to {max}."
    )
}

/// `Problem::OutOfRange` of a key that takes up to `max` seconds.
pub fn range_seconds(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    value: impl fmt::Display,
    max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{key}` cannot be {value}: it takes up to {max} seconds."
    )
}

/// `Problem::OutOfRange` of a key that takes words, text or a name.
pub fn out_of_range(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    value: impl fmt::Display,
) -> fmt::Result {
    write!(f, "`{key}` cannot be {value}: it is out of range.")
}

/// `Problem::BadVt` of a head's `vt` line that names no VT.
pub fn problem_bad_vt_empty(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "This head's `vt` names no VT. Give it a VT number from 1 to {max}, or remove the line so that the head runs on every VT."
    )
}

/// `Problem::BadVt` of a head's `vt` line that names `v`, which is not a VT.
pub fn problem_bad_vt(
    f: &mut fmt::Formatter<'_>,
    v: impl fmt::Display,
    max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "This head's `vt` names {v}, which is not a VT. A VT is a number from 1 to {max}, and `vt = 3 4` names two of them."
    )
}

/// `Problem::RepeatedVt`: A head's `vt` that names this VT twice.
pub fn problem_repeated_vt(f: &mut fmt::Formatter<'_>, vt: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "This head's `vt` names VT {vt} twice. Remove one of the two."
    )
}

/// `Problem::UnknownMatchKey`: A rule's match key D4 does not name.
pub fn problem_unknown_match_key(
    f: &mut fmt::Formatter<'_>,
    t: impl fmt::Display,
    keys: impl fmt::Display,
) -> fmt::Result {
    write!(f, "A rule cannot match on {t}. Use one of {keys}.")
}

/// `Problem::BadToken` of a `class:` match whose class vtium does not know,
/// with the classes it knows.
pub fn problem_bad_class(
    f: &mut fmt::Formatter<'_>,
    t: impl fmt::Display,
    classes: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium does not know the device class in {t}. Use one of {classes}."
    )
}

/// `Problem::BadToken` of the match `t`, whose value its key cannot take, with
/// the form the key takes.
pub fn problem_bad_token_form(
    f: &mut fmt::Formatter<'_>,
    t: impl fmt::Display,
    form: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The match {t} has a value its key cannot take. Write it as `{form}`."
    )
}

/// `Problem::BadToken` of the `edid:` match `t` with an empty serial, which
/// two monitors of one model would share, with `form`, how the connector key
/// to match the display by is written. `rule add` shows it too.
pub fn problem_edid_without_serial(
    f: &mut fmt::Formatter<'_>,
    t: impl fmt::Display,
    form: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The match {t} has no serial, so it cannot tell two monitors of this model apart. Match the display by its connector, written `{form}`, which vtium-config flow lists under the display."
    )
}

/// `Problem::BadToken` of the match `t`, whose key vtium does not know the form
/// of.
pub fn problem_bad_token(f: &mut fmt::Formatter<'_>, t: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The match {t} has a value its key cannot take. Check the value."
    )
}

/// `Problem::UndefinedHead`: A rule naming a head no section declares.
pub fn problem_undefined_head(
    f: &mut fmt::Formatter<'_>,
    n: impl fmt::Display,
    head: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "This rule sends devices to head {n}, but the file has no head of that name. Correct the name, or add a `{head}` section for it."
    )
}

/// `Problem::WrongKind` of a display rule that sends to `target`, which takes
/// only input devices.
pub fn wrong_kind_display(
    f: &mut fmt::Formatter<'_>,
    target: impl fmt::Display,
    off: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "A display rule cannot send to `{target}`. Send the display to a head or to `{off}`."
    )
}

/// `Problem::WrongKind` of an input rule that sends to `target`, which takes
/// only displays.
pub fn wrong_kind_input(
    f: &mut fmt::Formatter<'_>,
    target: impl fmt::Display,
    roaming: impl fmt::Display,
    ignore: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "An input rule cannot send to `{target}`. Send the device to a head, to `{roaming}` or to `{ignore}`."
    )
}

/// `Problem::TooManyHeads`: more than [`HEADS_MAX`](crate::HEADS_MAX) heads.
pub fn problem_too_many_heads(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The file has too many heads: vtium runs at most {max}. Remove the heads you do not need."
    )
}

/// `Problem::TooManyRules`: more than [`RULES_MAX`](crate::RULES_MAX) rules.
pub fn problem_too_many_rules(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The file has too many rules: vtium reads at most {max}. Remove the rules you do not need."
    )
}

/// `Problem::TooManyTokens`: more than [`TOKENS_MAX`](crate::TOKENS_MAX) tokens
/// in one match.
pub fn problem_too_many_tokens(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "This rule has too many matches: a rule takes at most {max}. Use fewer."
    )
}

/// `Problem::PolicyInSection`: A `policy` line inside a section, which counts
/// as no policy (D3).
pub fn problem_policy_in_section(
    f: &mut fmt::Formatter<'_>,
    policy: impl fmt::Display,
    version: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{policy}` must be at the top of vtium.conf, above the first section, so vtium ignores this line. Move it there, beside `{version}`."
    )
}

/// `Problem::NotASection`: A section of vtium.conf that is none of `[look
/// NAME]`, `[head NAME]` and `[rules]` (ADR-1403 D4).
pub fn problem_not_a_section(
    f: &mut fmt::Formatter<'_>,
    s: impl fmt::Display,
    look: impl fmt::Display,
    head: impl fmt::Display,
    rules: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium.conf has no section {s}. The sections are `{look}`, `{head}` and `{rules}`; rename this one."
    )
}

/// `Problem::BadLookName`: A look's name outside the name rule.
pub fn problem_bad_look_name(
    f: &mut fmt::Formatter<'_>,
    n: impl fmt::Display,
    max: impl fmt::Display,
    punctuation: impl fmt::Display,
    look: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The look name {n} cannot be used: a name has 1 to {max} characters, each a letter, a digit or one of `{punctuation}`. Rename the look, and change every head's `{look}` line that names it."
    )
}

/// `Problem::DuplicateLook`: A second look of one name; the first stays.
pub fn problem_duplicate_look(f: &mut fmt::Formatter<'_>, n: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium.conf already has a look named {n}, so vtium skips this second one. Rename one of the two, or move this section's lines into the first."
    )
}

/// `Problem::TooManyLooks`: more than [`LOOKS_MAX`](crate::LOOKS_MAX) looks.
pub fn problem_too_many_looks(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium.conf has too many looks: vtium reads at most {max}. Remove the looks you do not need."
    )
}

/// `Problem::TooLong`: A value longer than [`TEXT_MAX`](crate::keys::TEXT_MAX)
/// bytes.
pub fn problem_too_long(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The value of `{key}` is too long: a value holds at most {max} bytes. Shorten it."
    )
}

/// `Problem::VersionInSection`: A `version` line inside a section, where it is
/// the top line misplaced.
pub fn problem_version_in_section(
    f: &mut fmt::Formatter<'_>,
    version: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{version}` must be at the top of vtium.conf, above the first section. Move this line there."
    )
}

/// `PolicyFault::NotUtf8`: A byte that is not UTF-8.
pub fn policy_fault_not_utf8(f: &mut fmt::Formatter<'_>, policy: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium cannot read this `{policy}` line because it is not UTF-8 text, so it treats the file as broken with the closed policy. Save the file as UTF-8."
    )
}

/// `PolicyFault::ControlCharacter`: A control character other than tab, and
/// other than a carriage return ending the line.
pub fn policy_fault_control_character(
    f: &mut fmt::Formatter<'_>,
    policy: impl fmt::Display,
    character: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium cannot read this `{policy}` line because it contains the control character {character}, so it treats the file as broken with the closed policy. Delete the character."
    )
}

/// `PolicyFault::LineTooLong`: more than [`LINE_MAX`](crate::LINE_MAX) bytes.
pub fn policy_fault_line_too_long(
    f: &mut fmt::Formatter<'_>,
    policy: impl fmt::Display,
    max: impl fmt::Display,
    open: impl fmt::Display,
    closed: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium cannot read this `{policy}` line because it is longer than {max} bytes, so it treats the file as broken with the closed policy. Write it as `{open}` or `{closed}`."
    )
}

/// `PolicyFault::Cut`: the line runs past [`FILE_MAX`](crate::FILE_MAX), where
/// vtium stops reading the file.
pub fn policy_fault_cut(
    f: &mut fmt::Formatter<'_>,
    policy: impl fmt::Display,
    max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium cannot read this `{policy}` line because it runs past the first {max} bytes, which is all vtium reads of a file, so it treats the file as broken with the closed policy. Remove what the file does not need."
    )
}

/// `PolicyFault::NotKeyValue`: no `=` between a key and a value, as in `policy`
/// alone.
pub fn policy_fault_not_key_value(
    f: &mut fmt::Formatter<'_>,
    policy: impl fmt::Display,
    equals: impl fmt::Display,
    open: impl fmt::Display,
    closed: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium cannot read this `{policy}` line because it has no `{equals}`, so it treats the file as broken with the closed policy. (Above the first section, any line that begins with `{policy}`, in any letter case, is the policy line.) Write it as `{open}` or `{closed}`."
    )
}

/// `PolicyFault::Key`: A key other than `policy` exactly, as in `Policy` or
/// `policies`.
pub fn policy_fault_key(
    f: &mut fmt::Formatter<'_>,
    policy: impl fmt::Display,
    key: impl fmt::Display,
    open: impl fmt::Display,
    closed: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium cannot read this `{policy}` line because its key is {key}, so it treats the file as broken with the closed policy. (Above the first section, any line that begins with `{policy}`, in any letter case, is the policy line.) Write it as `{open}` or `{closed}`."
    )
}

/// `PolicyFault::Value` of a `policy` value close to the word `word`, which it
/// may mean.
pub fn policy_fault_value_meant(
    f: &mut fmt::Formatter<'_>,
    policy: impl fmt::Display,
    value: impl fmt::Display,
    word: impl fmt::Display,
    choices: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{policy}` cannot be {value}, so vtium treats the file as broken with the closed policy. Did you mean `{word}`? Change it to one of {choices}."
    )
}

/// `PolicyFault::Value` of a `policy` value close to no word it takes.
pub fn policy_fault_value(
    f: &mut fmt::Formatter<'_>,
    policy: impl fmt::Display,
    value: impl fmt::Display,
    choices: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{policy}` cannot be {value}, so vtium treats the file as broken with the closed policy. Change it to one of {choices}."
    )
}

/// `Warning::ConsolesCapped`: A head asked for more than
/// [`CONSOLES_MAX`](crate::CONSOLES_MAX) consoles and gets the cap.
pub fn warning_consoles_capped(
    f: &mut fmt::Formatter<'_>,
    consoles: impl fmt::Display,
    max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{consoles}` is too high: a head can have at most {max} consoles, so this head gets {max}. Lower it to {max} or fewer."
    )
}

/// `Warning::PastHeadCap`: the head whose `consoles` is on `line` asks for more
/// consoles than `cap`, vtium.conf's `head-consoles-max`, and gets the cap
/// (D10).
pub fn warning_past_head_cap(
    f: &mut fmt::Formatter<'_>,
    head: impl fmt::Display,
    key: impl fmt::Display,
    cap: impl fmt::Display,
    consoles: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "Head {head} asks for more consoles than `{key}` allows, so it gets {cap}. Lower its `{consoles}` to {cap} or fewer, or raise `{key}` in vtium.conf."
    )
}

/// `Warning::PastTotal`: the heads together ask for more consoles than `total`,
/// vtium.conf's `consoles-max`, so the head whose `consoles` is on `line` gets
/// `gets` (D10).
pub fn warning_past_total(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    total: impl fmt::Display,
    head: impl fmt::Display,
    gets: impl fmt::Display,
    consoles: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The heads together ask for more consoles than `{key}` ({total}) allows, so head {head} gets {gets}. Lower the heads' `{consoles}`, or raise `{key}` in vtium.conf."
    )
}

/// `Warning::MissingFrit`: the look's `font-name`, on `line`, names a frit that
/// is not in `dir` (D7; ADR-1403 D5).
pub fn warning_missing_frit(
    f: &mut fmt::Formatter<'_>,
    look: impl fmt::Display,
    set: impl fmt::Display,
    dir: impl fmt::Display,
    key: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "Look {look} uses the font set {set}, but {dir} has no {set}.vtfrit. vtium then looks for a kbd font named {set}, and uses its built-in font if there is none. Put the font set in {dir}, or change the look's `{key}`."
    )
}

/// `Warning::NoLook`: the head's `look`, on `line`, names a look vtium.conf has
/// no `[look NAME]` section for, so the head draws with the default look
/// (ADR-1403 D5).
pub fn warning_no_look(
    f: &mut fmt::Formatter<'_>,
    head: impl fmt::Display,
    look: impl fmt::Display,
    heading: impl fmt::Display,
    key: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "Head {head} uses the default look, because vtium.conf has no look named {look}. Add a `{heading}` section with that name, or change the head's `{key}`."
    )
}

/// `Warning::Shadowed`: no device can reach the rule: the earlier rule at `by`
/// takes every device it matches.
pub fn warning_shadowed(f: &mut fmt::Formatter<'_>, by: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "this rule never matches: the rule on line {by} matches every device it would"
    )
}

/// `Renamed::Focus`: the target `focus`, now `roaming`.
pub fn renamed_focus(
    f: &mut fmt::Formatter<'_>,
    focus: impl fmt::Display,
    roaming: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The target `{focus}` is now called `{roaming}`. Change this rule's target to `{roaming}`."
    )
}

/// `Renamed::Dark`: the target `dark`, now `off`.
pub fn renamed_dark(
    f: &mut fmt::Formatter<'_>,
    dark: impl fmt::Display,
    off: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The target `{dark}` is now called `{off}`. Change this rule's target to `{off}`."
    )
}

/// `Renamed::FocusHead`: `focus` as a head's name, reserved as the first cut's
/// target.
pub fn renamed_focus_head(
    f: &mut fmt::Formatter<'_>,
    focus: impl fmt::Display,
    roaming: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "A head cannot be named `{focus}`: it is the old name of the target `{roaming}`. Choose another name."
    )
}

/// `Renamed::DarkHead`: `dark` as a head's name, reserved as the first cut's
/// target.
pub fn renamed_dark_head(
    f: &mut fmt::Formatter<'_>,
    dark: impl fmt::Display,
    off: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "A head cannot be named `{dark}`: it is the old name of the target `{off}`. Choose another name."
    )
}

/// `Renamed::OnLoss`: the head key `on-loss`, now `when-display-lost`.
pub fn renamed_on_loss(
    f: &mut fmt::Formatter<'_>,
    on_loss: impl fmt::Display,
    when_display_lost: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The key `{on_loss}` is now called `{when_display_lost}`. Rename the key."
    )
}

/// `Renamed::Nohup`: `when-display-lost`'s value `nohup`, now `keep`.
pub fn renamed_nohup(
    f: &mut fmt::Formatter<'_>,
    nohup: impl fmt::Display,
    keep: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The value `{nohup}` is now called `{keep}`. Change it to `{keep}`."
    )
}

/// `Renamed::Rescue`: the head key `rescue`, which `isolated` replaced.
pub fn renamed_rescue(
    f: &mut fmt::Formatter<'_>,
    rescue: impl fmt::Display,
    isolated: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The key `{rescue}` no longer exists. Use `{isolated}` instead: it stops the rescue key from moving this head's keyboards, and stops them from switching the VT. Or remove the line."
    )
}

/// `Renamed::Profile`: A head's `profile` in vtium.conf, which `look` replaced
/// (ADR-1403 D1).
pub fn renamed_profile(
    f: &mut fmt::Formatter<'_>,
    profile: impl fmt::Display,
    look: impl fmt::Display,
    look_heading: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The key `{profile}` is now called `{look}`. Rename the key to `{look}`, and give the look a `{look_heading}` section."
    )
}

/// `Renamed::ProfileSection`: A `[profile NAME]` section in vtium.conf, which
/// `[look NAME]` replaced (ADR-1403 D1).
pub fn renamed_profile_section(f: &mut fmt::Formatter<'_>, look: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "A profile is now called a look. Rename the heading to `{look}`."
    )
}

/// `Renamed::Guards`: the `[guards]` section, which the policy replaced.
pub fn renamed_guards(
    f: &mut fmt::Formatter<'_>,
    guards: impl fmt::Display,
    policy: impl fmt::Display,
    open: impl fmt::Display,
    closed: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The `{guards}` section no longer exists: `{policy}` now sets the guards, on with `{open}` and off with `{closed}`. Remove the section and its lines."
    )
}

/// The words that begin the message of a display that reaches no head.
pub const NO_DISPLAY_REACHES: &str = "No connected display reaches a head";

/// The words that begin the message of a head that no keyboard reaches,
/// before the head's name.
pub const NO_KEYBOARD_REACHES: &str = "No keyboard reaches head";

/// The words after the name of an isolated head that no keyboard reaches.
pub const ISOLATED_FROM_ROAMING: &str = "is isolated, so roaming keyboards do not reach it";

/// `Missing::NoDisplay` of a display that the rule `rule` sends to `off`, after
/// `lead`, [`NO_DISPLAY_REACHES`].
pub fn missing_display_off(
    f: &mut fmt::Formatter<'_>,
    lead: impl fmt::Display,
    rule: impl fmt::Display,
    display: impl fmt::Display,
    off: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{lead}: rule {rule} sends display {display} to `{off}`. Add a rule above it that sends the display to a head."
    )
}

/// `Missing::NoDisplay` of a display that no rule matches, after `lead`,
/// [`NO_DISPLAY_REACHES`].
pub fn missing_display_unmatched(
    f: &mut fmt::Formatter<'_>,
    lead: impl fmt::Display,
    display: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{lead}: no rule matches display {display}, so it stays off. Add a display rule that sends it to a head."
    )
}

/// `Missing::NoKeyboard`: the head `head`, which shows on `display`, gets no
/// keyboard, after `lead`, [`NO_KEYBOARD_REACHES`].
pub fn missing_no_keyboard(
    f: &mut fmt::Formatter<'_>,
    lead: impl fmt::Display,
    head: impl fmt::Display,
    display: impl fmt::Display,
    roaming: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{lead} {head}, which shows on {display}. Add an input rule that sends a keyboard to {head} or to `{roaming}`."
    )
}

/// `Missing::Isolated`: the isolated head `head` gets no keyboard, with
/// `isolated` as [`ISOLATED_FROM_ROAMING`].
pub fn missing_isolated(
    f: &mut fmt::Formatter<'_>,
    head: impl fmt::Display,
    isolated: impl fmt::Display,
    not: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "Head {head} {isolated}. Add an input rule that sends a keyboard to {head}, or write `{not}` in its section."
    )
}

/// `Missing::NoDisplayRule`: by the rules alone: no display rule sends displays
/// to a head.
pub fn missing_no_display_rule(f: &mut fmt::Formatter<'_>, rule: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "No display rule sends a display to a head. Add a rule `{rule}` whose target is a head."
    )
}

/// `Missing::NoKeyboardRule`: by the rules alone: the rule numbered `rule`
/// sends displays to the head, but no input rule sends keyboards to it or to
/// `roaming`.
pub fn missing_no_keyboard_rule(
    f: &mut fmt::Formatter<'_>,
    head: impl fmt::Display,
    rule: impl fmt::Display,
    roaming: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "No input rule sends a keyboard to head {head}, which gets its displays from rule {rule}. Add an input rule that sends a keyboard to {head} or to `{roaming}`."
    )
}

/// `Judged::Devices`: by the devices present.
pub const JUDGED_DEVICES: &str = "vtium checked the routes against the connected devices.";

/// `Judged::NoDisplay`: by the rules alone, since no display is present.
pub const JUDGED_NO_DISPLAY: &str =
    "No display is connected, so vtium checked the routes by the rules alone.";

/// `Judged::NoKeyboard`: by the rules alone, since no keyboard is present.
pub const JUDGED_NO_KEYBOARD: &str =
    "No keyboard is connected, so vtium checked the routes by the rules alone.";

/// `Judged::RulesAlone`: by the rules alone, since the caller read no devices,
/// as `vtium check-config --no-devices` asks.
pub const JUDGED_RULES_ALONE: &str =
    "vtium checked the routes by the rules alone, without the connected devices.";

/// A key that only vtium's command line sets, on a line of vtium.conf.
pub fn not_here_command_line(f: &mut fmt::Formatter<'_>, key: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "`{key}` can be set only on vtium's command line, not in vtium.conf. Remove the line."
    )
}

/// A key that a head's section sets and that only a look or the top level sets.
pub fn not_here_head_top_look(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    look: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "A head's section cannot set `{key}`: a head gets it from its look. Set it in the head's `{look}` section, or at the top of vtium.conf for every head."
    )
}

/// A key that a head's section sets and that only a look sets.
pub fn not_here_head_look(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    look: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "A head's section cannot set `{key}`: only a look can set it. Set it in the head's `{look}` section."
    )
}

/// A key that a look sets and that only a head's section or the top level sets.
pub fn not_here_look(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    head: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "A look cannot set `{key}`. Set it in a `{head}` section for one head, or at the top of vtium.conf for every head."
    )
}

/// A key that a head's section sets and that only the top level sets.
pub fn not_here_head_top(f: &mut fmt::Formatter<'_>, key: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "A head's section cannot set `{key}`: it applies to every head alike. Set it at the top of vtium.conf, above the first section."
    )
}

/// A key that a look sets and that only the top level sets.
pub fn not_here_look_top(f: &mut fmt::Formatter<'_>, key: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "A look cannot set `{key}`: it applies to every head alike. Set it at the top of vtium.conf, above the first section."
    )
}

/// Why vtium does not trust the file: `path` belongs to the user `uid`, with
/// the command `mend` that makes root its owner.
pub fn reason_owner(
    f: &mut fmt::Formatter<'_>,
    path: impl fmt::Display,
    uid: impl fmt::Display,
    mend: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{path} belongs to user {uid}, not to root. Run `{mend}` to make root the owner."
    )
}

/// Why vtium does not trust the file: other users can change `path`, of mode
/// `mode`, with the command `mend` that stops them.
pub fn reason_writable(
    f: &mut fmt::Formatter<'_>,
    path: impl fmt::Display,
    mode: impl fmt::Octal,
    mend: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "other users can change {path} (mode {mode:o}). Run `{mend}` so that only its owner can change it."
    )
}

/// Why vtium ignores the whole file and uses its built-in configuration, with
/// the `reason`, which the console's notice of the file shows.
pub fn refusal(f: &mut fmt::Formatter<'_>, reason: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium ignores this file and uses its built-in configuration, because {reason}"
    )
}

/// The console's line when vtium uses none of vtium.conf and runs its built-in
/// configuration, worded as ADR-1401's outcomes table words it.
pub const LINE_SKIPPED: &str = "vtium.conf not used: running the built-in configuration.";

/// The console's line when vtium.conf has errors and vtium runs the parts
/// without errors, worded as ADR-1401's outcomes table words it.
pub const LINE_PARTLY: &str = "vtium.conf has errors: running the parts without errors.";

/// The console's line when vtium.conf has errors and its closed policy turns
/// all input off, worded as ADR-1401's outcomes table words it.
pub const LINE_CLOSED_OFF: &str = "vtium.conf has errors and counts as closed: all input is off.";

/// What to do after [`LINE_SKIPPED`] or [`LINE_PARTLY`]: run `check` on the
/// file at `path`.
pub fn next_see_why(
    f: &mut fmt::Formatter<'_>,
    check: impl fmt::Display,
    path: impl fmt::Display,
) -> fmt::Result {
    write!(f, "To see why, run {check} {path}.")
}

/// What to do after [`LINE_CLOSED_OFF`]: the console takes no input, so run
/// `check` on the file at `path` from elsewhere.
pub fn next_closed_off(
    f: &mut fmt::Formatter<'_>,
    check: impl fmt::Display,
    path: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "This console takes no input. For the full report, run {check} {path} over ssh or from other boot media."
    )
}

/// What vtium drops for an error that costs the whole file but its `policy`
/// line.
pub fn drops_file(f: &mut fmt::Formatter<'_>, policy: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "Because of this error, vtium ignores the whole file except its `{policy}` line."
    )
}

/// What vtium drops for an error in a head's section.
pub const DROPS_HEAD: &str =
    "Because of this error, vtium ignores this head and every rule that names it.";

/// What vtium drops for an error that costs a whole section.
pub const DROPS_SECTION: &str = "Because of this error, vtium ignores this whole section.";

/// What vtium drops for an error in a rule.
pub const DROPS_RULE: &str =
    "Because of this error, vtium ignores this rule, and each device goes on to the next rule.";

/// What vtium drops for an error that costs one line.
pub const DROPS_LINE: &str = "Because of this error, vtium ignores this line.";

/// What vtium drops for an error that makes the file closed and broken.
pub const DROPS_CLOSED: &str = "Because of this error, vtium treats the whole file as broken with the closed policy: it runs nothing from the file, takes no input, and shows an error screen on the boot display.";

/// What a start does with no vtium.conf at the path, in check-config's report.
pub const AT_START_MISSING: &str = "There is no vtium.conf here, so vtium starts with its built-in configuration and shows no notice.";

/// What a start does with a vtium.conf it does not trust: the built-in
/// configuration, and the console line `line`.
pub fn at_start_untrusted(f: &mut fmt::Formatter<'_>, line: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium does not read a file it does not trust, so it starts with its built-in configuration and shows `{line}`."
    )
}

/// What a start does with a vtium.conf it cannot read: the built-in
/// configuration, and the console line `line`.
pub fn at_start_unreadable(f: &mut fmt::Formatter<'_>, line: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium cannot read this file, so it starts with its built-in configuration and shows `{line}`."
    )
}

/// What a start does with a vtium.conf whose `policy` line it cannot read: the
/// closed policy, and the console line `line`.
pub fn at_start_policy_unreadable(
    f: &mut fmt::Formatter<'_>,
    policy: impl fmt::Display,
    line: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium cannot read a `{policy}` line of this file, so at start it treats the whole file as broken with the closed policy: it takes no input and shows an error screen on the boot display, starting `{line}`."
    )
}

/// What a start does with a vtium.conf with no error: it runs the file as
/// written.
pub const AT_START_AS_WRITTEN: &str = "vtium starts with this file as written and shows no notice.";

/// What a start does with a vtium.conf of rules and no head, under the open
/// policy.
pub const AT_START_RULES_NO_HEAD_OPEN: &str = "This file has rules but no head, so vtium starts with its rules. Each display that no rule turns off shows a notice that it is not configured for any terminal.";

/// What a start does with a vtium.conf with no head, under the closed policy.
pub const AT_START_NO_HEAD_CLOSED: &str = "This file has no head and its policy is closed, so vtium starts with every display off, takes no input and shows nothing.";

/// What a start does with a vtium.conf whose parts have errors, under the open
/// policy, with the console line `line`.
pub fn at_start_survivors_open(
    f: &mut fmt::Formatter<'_>,
    isolated: impl fmt::Display,
    line: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium starts with the heads and rules that have no errors, then the built-in rules. Every head acts as not isolated, whatever its `{isolated}` says. It shows `{line}`."
    )
}

/// What a start does with a vtium.conf whose parts have errors, under the
/// closed policy, with the console line `line`.
pub fn at_start_survivors_closed(
    f: &mut fmt::Formatter<'_>,
    isolated: impl fmt::Display,
    line: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium starts with the heads and rules that have no errors, and the rescue key off. Each head keeps its `{isolated}` setting, and a head without one is isolated. It shows `{line}`."
    )
}

/// What a start does with a vtium.conf with no head or rule: its settings with
/// the built-in looks, heads and rules.
pub const AT_START_NOTHING_TO_RUN: &str = "This file has no head or rule, so vtium uses its settings with the built-in looks, heads and rules, and shows no notice.";

/// What a start does with a vtium.conf whose every head has errors: the
/// built-in configuration, and the console line `line`.
pub fn at_start_builtin(f: &mut fmt::Formatter<'_>, line: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "Every head in this file has errors, so vtium starts with its built-in configuration and shows `{line}`."
    )
}

/// What a start does with a vtium.conf whose every head has errors under the
/// closed policy: no input, and the console line `line`.
pub fn at_start_off(f: &mut fmt::Formatter<'_>, line: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "Every head in this file has errors and the policy is closed, so vtium takes no input and shows an error screen on the boot display, starting `{line}`."
    )
}

/// The policy a vtium.conf with no `policy` line gets, open, while the rescue
/// key works as each head sets it.
pub fn stating_unset(
    f: &mut fmt::Formatter<'_>,
    policy: impl fmt::Display,
    isolated: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The file sets no `{policy}`, so its policy is open: an input device no rule places roams, a head is isolated only where it says `{isolated}`, and the keyboard safeguards (anti-lockout and the rescue key) are on."
    )
}

/// The policy a vtium.conf with no `policy` line gets, open, while its errors
/// make every head act as not isolated.
pub fn stating_unset_forced(
    f: &mut fmt::Formatter<'_>,
    policy: impl fmt::Display,
    isolated: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "The file sets no `{policy}`, so its policy is open. Because parts of the file have errors, every head acts as not isolated, whatever its `{isolated}` says; an input device that no working rule places goes on to the built-in rules; and the keyboard safeguards (anti-lockout and the rescue key) are on."
    )
}

/// The open policy that a vtium.conf states, while the rescue key works as each
/// head sets it.
pub fn stating_open(f: &mut fmt::Formatter<'_>, isolated: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The policy is open: an input device no rule places roams, a head is isolated only where it says `{isolated}`, and the keyboard safeguards (anti-lockout and the rescue key) are on."
    )
}

/// The open policy that a vtium.conf states, while its errors make every head
/// act as not isolated.
pub fn stating_open_forced(f: &mut fmt::Formatter<'_>, isolated: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The policy is open. Because parts of the file have errors, every head acts as not isolated, whatever its `{isolated}` says; an input device that no working rule places goes on to the built-in rules; and the keyboard safeguards (anti-lockout and the rescue key) are on."
    )
}

/// The closed policy that a vtium.conf states.
pub fn stating_closed(f: &mut fmt::Formatter<'_>, isolated: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The policy is closed: an input device no rule places is ignored, a head without an `{isolated}` line is isolated, and the keyboard safeguards (anti-lockout and the rescue key) are off."
    )
}

/// The closed policy of a vtium.conf whose `policy` line vtium cannot read.
pub fn stating_unreadable(
    f: &mut fmt::Formatter<'_>,
    policy: impl fmt::Display,
    open: impl fmt::Display,
    closed: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium cannot read the `{policy}` line above the first section, so the file's policy is closed. Write that line as `{open}` or `{closed}`."
    )
}

/// `Note::WeakMatch`: A rule sends input to a head by `id` or `name` alone
/// (probe 4).
pub fn note_weak_match(
    f: &mut fmt::Formatter<'_>,
    id: impl fmt::Display,
    name: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "weak match: this rule matches by `{id}` or `{name}` alone, which any device can claim"
    )
}

/// `Remark::Unnamed`: no rule names the head declared on the line it names.
pub fn remark_unnamed(f: &mut fmt::Formatter<'_>, head: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "Head {head} is not used: no rule sends a display or input device to it. Add a rule that sends a display to it, or remove the head."
    )
}

/// `Remark::UnnamedLitByGuard`: no rule names the first head of what survives
/// of an open file with errors, which the display guard gives the boot display
/// while no head has a display.
pub fn remark_unnamed_lit_by_guard(
    f: &mut fmt::Formatter<'_>,
    head: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "No rule names head {head}. Because the file has errors, vtium gives it the boot display under the open policy when no other head has a display. Add a rule that sends a display to it, or remove the head."
    )
}

/// `Remark::EveryHeadIsolated`: every head is isolated, so no keyboard can
/// switch the VT and no head can be the active head.
pub fn remark_every_head_isolated(
    f: &mut fmt::Formatter<'_>,
    isolated: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "Every head is isolated, so no keyboard can switch the VT and no head can be the active head. A head gets only the keyboards its own rules send to it. Write `{isolated}` in a head's section if a keyboard should roam to it."
    )
}

/// `Remark::NoActiveHead`: no head that can be the active head has a display
/// present.
pub const REMARK_NO_ACTIVE_HEAD: &str = "No head that can be active has a connected display, so a roaming keyboard reaches no head until one turns on. Connect a display for a head that is not isolated.";

/// `Remark::ClosedLockout`: under closed, no keyboard present reaches any head:
/// a lockout.
pub fn remark_closed_lockout(
    f: &mut fmt::Formatter<'_>,
    roaming: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "No keyboard reaches any head, so with the closed policy nobody can type at this machine. Before you install the file, send a keyboard to a head, or to `{roaming}` with a head that is not isolated."
    )
}

/// `Fate::Dark`: A display: it stays dark.
pub fn fate_dark(
    f: &mut fmt::Formatter<'_>,
    device: impl fmt::Display,
    display: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "No rule matches display {device}, so it stays off. Add a `{display}` rule for it if a head should use it."
    )
}

/// `Fate::Roams`: an input under open: it roams into the active head.
pub fn fate_roams(
    f: &mut fmt::Formatter<'_>,
    device: impl fmt::Display,
    input: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "No rule matches input device {device}, so with the open policy it types into the active head. Add an `{input}` rule to send it somewhere else."
    )
}

/// `Fate::RoamsNowhere`: an input under open that roams while no head can be
/// the active head: it reaches none.
pub fn fate_roams_nowhere(
    f: &mut fmt::Formatter<'_>,
    device: impl fmt::Display,
    input: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "Input device {device} reaches no head: no rule matches it, so with the open policy it roams, but no head that can be active has a connected display. Add an `{input}` rule that sends it to a head."
    )
}

/// `Fate::Ignored`: an input under closed: it is ignored.
pub fn fate_ignored(
    f: &mut fmt::Formatter<'_>,
    device: impl fmt::Display,
    input: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "No rule matches input device {device}, so with the closed policy vtium ignores it. Add an `{input}` rule for it if it should reach a head."
    )
}

/// `Fate::TailRoams`: an input of a partly broken open file that walks the
/// shipped rules' tail and roams into the active head.
pub fn fate_tail_roams(
    f: &mut fmt::Formatter<'_>,
    device: impl fmt::Display,
    input: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "No working rule matches input device {device}, so it goes on to the built-in rules and types into the active head. Fix the file's errors, or add an `{input}` rule to send it somewhere else."
    )
}

/// `Fate::TailRoamsNowhere`: an input of a partly broken open file that walks
/// the shipped rules' tail and roams while no head can be the active head: it
/// reaches none.
pub fn fate_tail_roams_nowhere(
    f: &mut fmt::Formatter<'_>,
    device: impl fmt::Display,
    input: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "Input device {device} reaches no head: no working rule matches it, so it goes on to the built-in rules and roams, but no head that can be active has a connected display. Fix the file's errors, or add an `{input}` rule that sends it to a head."
    )
}

/// `Fate::TailIgnored`: an input of a partly broken open file that walks the
/// shipped rules' tail and is ignored.
pub fn fate_tail_ignored(
    f: &mut fmt::Formatter<'_>,
    device: impl fmt::Display,
    input: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "No working rule matches input device {device}, so it goes on to the built-in rules, which ignore it. Fix the file's errors, or add an `{input}` rule for it if it should reach a head."
    )
}

/// `SectionEdit::NoSection`: no section of this kind and name.
pub fn section_edit_no_section(f: &mut fmt::Formatter<'_>, name: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium.conf has no section named {name}. Pick one of its sections."
    )
}

/// `SectionEdit::Exists`: A section of this kind and name is there already.
pub fn section_edit_exists(f: &mut fmt::Formatter<'_>, name: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium.conf already has a section named {name}. Choose another name."
    )
}

/// `SectionEdit::BadName`: A name vtium would refuse for a section of this
/// kind.
pub fn section_edit_bad_name(
    f: &mut fmt::Formatter<'_>,
    name: impl fmt::Display,
    max: impl fmt::Display,
    name_punctuation: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{name} cannot be used as a name: a name has 1 to {max} letters, digits or {name_punctuation}. Choose another name."
    )
}

/// `SectionEdit::BadKey` of `version`, which only the top of vtium.conf holds.
pub fn section_edit_version(f: &mut fmt::Formatter<'_>, version: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "`{version}` must be at the top of vtium.conf, above the first section."
    )
}

/// `SectionEdit::BadKey` of the key `key`, which the section does not have.
pub fn section_edit_bad_key(f: &mut fmt::Formatter<'_>, key: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "This section has no key named {key}. Check the spelling."
    )
}

/// `SectionEdit::BadValue`: A value vtium would read back as another value, or
/// not at all.
pub fn section_edit_bad_value(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    value: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{key}` cannot be set to {value}: vtium would read it back as a different value. Write the value on one line, with no comment in it."
    )
}

/// `SectionEdit::NoRule`: no rule of this number, counting the rules from 1.
pub fn section_edit_no_rule(f: &mut fmt::Formatter<'_>, n: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium.conf has no rule {n}. Rules are numbered from 1, in the order `[rules]` lists them."
    )
}

/// `SectionEdit::BadRule`: text that is not one rule vtium reads.
pub const SECTION_EDIT_BAD_RULE: &str =
    "This is not a valid rule. Write it as `display MATCH -> TARGET` or `input MATCH -> TARGET`.";

/// `SectionEdit::Ambiguous`: two sections of this kind and name, so the writer
/// cannot tell which one it is asked to edit.
pub fn section_edit_ambiguous(f: &mut fmt::Formatter<'_>, name: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium.conf has two sections named {name}, so vtium-config cannot tell which one to change. Rename or remove one of them with vtium config edit."
    )
}

/// `SectionEdit::LineTooLong`: A line the edit would write that is longer than
/// [`LINE_MAX`](crate::LINE_MAX) bytes, which vtium does not read: the line's
/// number in the edited file, counting from 1, and its length as the reader
/// measures it.
pub fn section_edit_line_too_long(
    f: &mut fmt::Formatter<'_>,
    line: impl fmt::Display,
    bytes: impl fmt::Display,
    max: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "This change would make line {line} of vtium.conf {bytes} bytes long. vtium does not read a line longer than {max} bytes, so vtium-config leaves the file as it is. Use a shorter value, rule, or name, or shorten the comment on that line with vtium config edit."
    )
}

/// A font the font set `set` needs and that this machine lacks, as `absent`
/// says: in check-config's report and in `vtium config fonts`.
pub fn font_missing(
    set: impl fmt::Display,
    font: impl fmt::Display,
    absent: impl fmt::Display,
) -> String {
    format!("Font set {set} needs the font {font}, and {absent}.")
}

/// A font of version `version` or later that the font set `set` needs and that
/// this machine lacks, as `absent` says.
pub fn font_missing_version(
    set: impl fmt::Display,
    font: impl fmt::Display,
    version: impl fmt::Display,
    absent: impl fmt::Display,
) -> String {
    format!("Font set {set} needs the font {font}, version {version} or later, and {absent}.")
}

/// A font that the font set `set` needs, where `found`, the font this machine
/// has in its place, lacks the character `character`, which tells the right
/// font from another of a similar name.
pub fn font_lacks(
    set: impl fmt::Display,
    font: impl fmt::Display,
    found: impl fmt::Display,
    character: impl fmt::Display,
) -> String {
    format!(
        "Font set {set} needs the font {font}. {found} lacks the character {character}, so it is a different font, and vtium does not use it."
    )
}

/// As [`font_lacks`], for a font of version `version` or later.
pub fn font_lacks_version(
    set: impl fmt::Display,
    font: impl fmt::Display,
    version: impl fmt::Display,
    found: impl fmt::Display,
    character: impl fmt::Display,
) -> String {
    format!(
        "Font set {set} needs the font {font}, version {version} or later. {found} lacks the character {character}, so it is a different font, and vtium does not use it."
    )
}

/// What this machine lacks of a font the font set names by its name, in
/// [`font_missing`].
pub const NO_FONT_OF_THAT_NAME: &str = "no font of that name is installed";

/// What this machine lacks of a font the font set names by its file's path, in
/// [`font_missing`].
pub const NO_FILE_AT_THAT_PATH: &str = "there is no file at that path";

/// The font this machine has in place of a font the font set names by its name,
/// in [`font_lacks`].
pub const INSTALLED_FONT_OF_THAT_NAME: &str = "The installed font of that name";

/// The font this machine has in place of a font the font set names by its
/// file's path, in [`font_lacks`].
pub const FONT_FILE_AT_THAT_PATH: &str = "The font file at that path";

/// An installed font of version `found`, older than the `version` the font set
/// `set` asks for.
pub fn font_older(
    set: impl fmt::Display,
    font: impl fmt::Display,
    version: impl fmt::Display,
    found: impl fmt::Display,
) -> String {
    format!(
        "Font set {set} asks for the font {font}, version {version} or later, and the installed font is version {found}. vtium still uses it."
    )
}

/// A font file `path` that the font set `set` names, whose SHA-256 is not the
/// one the font set gives.
pub fn font_other_file(path: impl fmt::Display, set: impl fmt::Display) -> String {
    format!(
        "The font file {path} that font set {set} names has a different SHA-256 from the one the font set gives, so it may be another version of the font. vtium still uses it."
    )
}

/// check-config's line on the font set `set` when the font helper gives no
/// answer on its fonts, for the reason `why`, so the check never passes in
/// silence on fonts it could not ask about.
pub fn fonts_not_checked(set: impl fmt::Display, why: impl fmt::Display) -> String {
    format!("Font set {set}: vtium cannot check whether the fonts it needs are installed: {why}.")
}

/// check-config's note on a font that the font set `set` names and that this
/// machine has but vtium cannot read, for the reason `why`.
pub fn font_refused(
    set: impl fmt::Display,
    font: impl fmt::Display,
    why: impl fmt::Display,
) -> String {
    format!(
        "Font set {set}: vtium cannot use the font {font}: {why}. It draws that font's characters from the next font that has them."
    )
}

/// The font's upstream page, `url`, after a report on the font.
pub fn font_page(url: impl fmt::Display) -> String {
    format!("You can get the font from {url}.")
}

/// The last line of the fonts report, which points to the help page on
/// installing fonts, `INSTALL_PAGE`.
pub fn how_to_install(install_page: impl fmt::Display) -> String {
    format!("To install a font that a font set needs, see {install_page}.")
}
