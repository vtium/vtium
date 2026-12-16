//! What vtium says of vtium.conf's flow, its heads, looks and rules: every
//! error, warning and note a check of the file finds, what vtium drops for
//! each error, what a start does with the file, the console line of each
//! outcome and what to do next, and the lines on the fonts a font set
//! needs. `vtium check-config` prints each error, warning and note after
//! the file and the line it names, as `/etc/vtium/vtium.conf:4: ...`, and
//! vtium-config's Problems list shows the same lines. The console shows an
//! error in the notice of a file it ignores. `vtium config fonts` prints
//! the lines on fonts after its list. The file's own syntax, such as
//! `[display-group NAME]` or `version = 1`, enters a text as a value, so the words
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
        "This section heading has no closing `{closing}`. Add `{closing}` at the end of the line."
    )
}

/// `Syntax::HeadOneName`: `[head]` with no name or with more than one.
pub fn syntax_head_one_name(f: &mut fmt::Formatter<'_>, head: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The heading of a display group takes one name without spaces, such as `{head}`. Give the heading one name."
    )
}

/// `Syntax::LookOneName`: `[look]` with no name or with more than one.
pub fn syntax_look_one_name(f: &mut fmt::Formatter<'_>, look: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The heading of a look takes one name without spaces, such as `{look}`. Give the heading one name."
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
        "This line has no `{equals}`. Write the line as `{key_value}`, with `{equals}` between the key and the value."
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
        "A rule starts with `{display}` or `{input}`. Start this rule with the kind of device that the rule sends."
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
        "This rule matches nothing. Before `{arrow}`, write what the rule matches: `{star}`, or one or more `{token}` matches."
    )
}

/// `Syntax::StarAlone`: `*` beside other tokens.
pub fn syntax_star_alone(f: &mut fmt::Formatter<'_>, star: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "A rule with `{star}` takes no other match, because `{star}` matches every device. Remove the other matches, or remove `{star}`."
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
        "A label line starts with `{display}` or `{input}`. Start this line with the kind of device that the line labels."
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
        "This label is longer than {max} characters. Shorten the label to {max} characters or fewer."
    )
}

/// `Problem::NotAFile`: the path is not a regular file once symlinks are
/// followed.
pub const PROBLEM_NOT_A_FILE: &str = "This path does not name a regular file. Put the text of vtium.conf in a regular file at this path.";

/// `Problem::Unreadable`: the file could not be read.
pub fn problem_unreadable(
    f: &mut fmt::Formatter<'_>,
    system_error: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium cannot read this file: {system_error}. Make sure that root can read the file."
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
        "vtium does not trust this file, because {path} belongs to user {uid}, not to root. Make root the owner of that path. Let only root write to that path."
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
        "vtium does not trust this file, because other users can change {path} (mode {mode:o}). Make root the owner of that path. Let only root write to that path."
    )
}

/// `Problem::TooLarge`: more than [`FILE_MAX`](crate::FILE_MAX) bytes.
pub fn problem_too_large(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "This file is longer than {max} bytes. vtium reads at most {max} bytes of a file. Remove the lines that the file does not need."
    )
}

/// `Problem::NotUtf8`: A line that is not UTF-8.
pub const PROBLEM_NOT_UTF8: &str = "This line is not UTF-8 text. Save the file as UTF-8.";

/// `Problem::LineTooLong`: A line longer than [`LINE_MAX`](crate::LINE_MAX)
/// bytes.
pub fn problem_line_too_long(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "This line is longer than {max} bytes. A line holds at most {max} bytes. Shorten the line."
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
        "This line contains the control character {character}. vtium.conf cannot contain that character. Delete the character."
    )
}

/// `Problem::MissingVersion`: no `version` line above the first section.
pub fn problem_missing_version(
    f: &mut fmt::Formatter<'_>,
    version: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "`{version}` must be at the top of vtium.conf, above the first section. Add `{version}` as the first line."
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
        "vtium does not know version {v}. vtium reads only `{version}`. Change the version line to `{version}`."
    )
}

/// `Problem::DuplicateSection`: A second `[rules]`.
pub fn problem_duplicate_section(
    f: &mut fmt::Formatter<'_>,
    section: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "This `[{section}]` section is the second in the file. vtium.conf can have only one `[{section}]` section. Move the lines of this section into the first `[{section}]` section."
    )
}

/// `Problem::UnknownKey`: A key a section does not take.
pub fn problem_unknown_key(f: &mut fmt::Formatter<'_>, k: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "This section has no key named {k}. Correct the spelling, or remove the line."
    )
}

/// `Problem::DuplicateKey`: A key a section already set.
pub fn problem_duplicate_key(f: &mut fmt::Formatter<'_>, k: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "A line above the first section already sets `{k}`. Keep one of the two lines."
    )
}

/// `Problem::DuplicateKey`: A key a section already set.
pub fn problem_duplicate_key_in_section(
    f: &mut fmt::Formatter<'_>,
    k: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "A line of this section already sets `{k}`. Keep one of the two lines."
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
        "vtium cannot use the name {n}. A name has 1 to {max} characters, each a letter, a digit or one of `{punctuation}`. Change the name."
    )
}

/// `Problem::ReservedName`: `roaming`, `ignore` or `off` as a head's name.
pub fn problem_reserved_name(f: &mut fmt::Formatter<'_>, n: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "A display group cannot have the name {n}, because rules use {n} as a special target. Give the display group another name."
    )
}

/// `Problem::DuplicateHead`: two heads of one name.
pub fn problem_duplicate_head(f: &mut fmt::Formatter<'_>, n: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The file already has a display group named {n}. Rename one of the two display groups."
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
        "`{key}` cannot be {value}. Change the value to one of {choices}."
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
        "`{key}` cannot be {value}. Change the value to a character cell in pixels, WIDTHxHEIGHT, such as 8x16. Each side is {min} to {max}, with no leading zero."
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
        "`{key}` cannot be {value}. Change the value to `any`, or to a character cell in pixels, WIDTHxHEIGHT, such as 8x16. Each side is {min} to {max}."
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
        "`{key}` cannot be {value}. Change the value to {words}{or}a whole number of {min} or more."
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
        "`{key}` cannot be {value}. Change the value to {words}{or}a whole number from {min} to {max}."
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
        "`{key}` cannot be {value}. Change the value to a number of seconds up to {max}."
    )
}

/// `Problem::BadValue` of a key that takes text and is empty.
pub fn takes_text(f: &mut fmt::Formatter<'_>, key: impl fmt::Display) -> fmt::Result {
    write!(f, "`{key}` cannot be empty. Give `{key}` a value.")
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
        "`{key}` cannot be {value}. A name has 1 to {max} characters, each a letter, a digit or one of `{punctuation}`. Change the name."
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
        "`{key}` cannot be {value}. `{key}` takes {words}{or}{min} or more."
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
        "`{key}` cannot be {value}. `{key}` takes {words}{or}{min} to {max}."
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
        "`{key}` cannot be {value}. `{key}` takes up to {max} seconds."
    )
}

/// `Problem::OutOfRange` of a key that takes words, text or a name.
pub fn out_of_range(
    f: &mut fmt::Formatter<'_>,
    key: impl fmt::Display,
    value: impl fmt::Display,
) -> fmt::Result {
    write!(f, "`{key}` cannot be {value}. The value is out of range.")
}

/// `Problem::BadVt` of a head's `vt` line that names no VT.
pub fn problem_bad_vt_empty(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The `vt` line of this display group names no VT. Give the line a VT number from 1 to {max}. Or remove the line so that the display group runs on every VT."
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
        "The `vt` line of this display group names {v}, which is not a VT. A VT is a number from 1 to {max}. `vt = 3 4` names two VTs."
    )
}

/// `Problem::RepeatedVt`: A head's `vt` that names this VT twice.
pub fn problem_repeated_vt(f: &mut fmt::Formatter<'_>, vt: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The `vt` line of this display group names VT {vt} twice. Remove one of the two."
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
        "The match {t} has a value that its key cannot take. Write the match as `{form}`."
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
        "The match {t} has no serial. The match cannot tell apart two displays of this model. Match the display by its connector, as `{form}`. vtium-config flow lists the connector under the display."
    )
}

/// `Problem::BadToken` of the match `t`, whose key vtium does not know the form
/// of.
pub fn problem_bad_token(f: &mut fmt::Formatter<'_>, t: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The match {t} has a value that its key cannot take. Correct the value."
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
        "This rule sends devices to display group {n}, but the file has no display group of that name. Correct the name, or add a `{head}` section for {n}."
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
        "A display rule cannot send to `{target}`. Send the display to a display group or to `{off}`."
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
        "An input rule cannot send to `{target}`. Send the device to a display group, to `{roaming}` or to `{ignore}`."
    )
}

/// `Problem::TooManyHeads`: more than [`HEADS_MAX`](crate::HEADS_MAX) heads.
pub fn problem_too_many_heads(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The file has more than {max} display groups. vtium runs at most {max} display groups. Remove the display groups that you do not need."
    )
}

/// `Problem::TooManyRules`: more than [`RULES_MAX`](crate::RULES_MAX) rules.
pub fn problem_too_many_rules(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The file has more than {max} rules. vtium reads at most {max} rules. Remove the rules that you do not need."
    )
}

/// `Problem::TooManyTokens`: more than [`TOKENS_MAX`](crate::TOKENS_MAX) tokens
/// in one match.
pub fn problem_too_many_tokens(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "This rule has more than {max} matches. A rule takes at most {max} matches. Use fewer matches."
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
        "vtium ignores this line. `{policy}` must be at the top of vtium.conf, above the first section. Move the line there, beside `{version}`."
    )
}

/// `Problem::NotASection`: A section of vtium.conf that is none of `[look
/// NAME]`, `[display-group NAME]` and `[rules]` (ADR-1403 D4).
pub fn problem_not_a_section(
    f: &mut fmt::Formatter<'_>,
    s: impl fmt::Display,
    look: impl fmt::Display,
    head: impl fmt::Display,
    rules: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium.conf has no section {s}. The sections are `{look}`, `{head}` and `{rules}`. Rename this section."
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
        "vtium cannot use the look name {n}. A name has 1 to {max} characters, each a letter, a digit or one of `{punctuation}`. Rename the look. Then change each `{look}` line that names the look."
    )
}

/// `Problem::DuplicateLook`: A second look of one name; the first stays.
pub fn problem_duplicate_look(f: &mut fmt::Formatter<'_>, n: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium skips this second look named {n}. Rename one of the two looks, or move the lines of this section into the first look."
    )
}

/// `Problem::TooManyLooks`: more than [`LOOKS_MAX`](crate::LOOKS_MAX) looks.
pub fn problem_too_many_looks(f: &mut fmt::Formatter<'_>, max: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium.conf has more than {max} looks. vtium reads at most {max} looks. Remove the looks that you do not need."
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
        "The value of `{key}` is longer than {max} bytes. A value holds at most {max} bytes. Shorten the value."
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
        "vtium treats the file as broken with the closed policy. vtium cannot read this `{policy}` line, because the line is not UTF-8 text. Save the file as UTF-8."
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
        "vtium treats the file as broken with the closed policy. vtium cannot read this `{policy}` line, because the line contains the control character {character}. Delete the character."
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
        "vtium treats the file as broken with the closed policy. vtium cannot read this `{policy}` line, because the line is longer than {max} bytes. Write the line as `{open}` or `{closed}`."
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
        "vtium treats the file as broken with the closed policy. vtium cannot read this `{policy}` line, because the line runs past the first {max} bytes. vtium reads only the first {max} bytes of a file. Remove the lines that the file does not need."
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
        "vtium treats the file as broken with the closed policy. vtium cannot read this `{policy}` line, because the line has no `{equals}`. (Above the first section, any line that starts with `{policy}`, in any letter case, is the policy line.) Write the line as `{open}` or `{closed}`."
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
        "vtium treats the file as broken with the closed policy. vtium cannot read this `{policy}` line, because the key of the line is {key}. (Above the first section, any line that starts with `{policy}`, in any letter case, is the policy line.) Write the line as `{open}` or `{closed}`."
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
        "`{policy}` cannot be {value}. vtium treats the file as broken with the closed policy. Did you mean `{word}`? Change the value to one of {choices}."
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
        "`{policy}` cannot be {value}. vtium treats the file as broken with the closed policy. Change the value to one of {choices}."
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
        "`{consoles}` is higher than {max}, the most consoles that a display group can have. This display group gets {max} consoles. Lower `{consoles}` to {max} or fewer."
    )
}

/// `Warning::PastHeadCap`: the head whose `consoles` is on `line` asks for more
/// consoles than `cap`, vtium.conf's `display-group-consoles-max`, and gets the cap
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
        "Display group {head} asks for more consoles than `{key}` allows. Display group {head} gets {cap}. Lower the `{consoles}` line of display group {head} to {cap} or fewer, or raise `{key}` in vtium.conf."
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
        "The display groups together ask for more consoles than `{key}` ({total}) allows. Display group {head} gets {gets}. Lower the `{consoles}` lines of the display groups, or raise `{key}` in vtium.conf."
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
        "Look {look} uses the font set {set}, but {dir} has no {set}.vtfrit. vtium then looks for a kbd font named {set}. If there is no such font, vtium uses its built-in font. Put the font set in {dir}, or change the `{key}` line of the look."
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
        "Display group {head} uses the default look, because vtium.conf has no look named {look}. Add a `{heading}` section with that name, or change the `{key}` line of the display group."
    )
}

/// `Warning::OldHeading`: the heading `old`, the old spelling of `new`,
/// which vtium reads as `new` for one release (ADR-1520 D8).
pub fn warning_old_heading(
    f: &mut fmt::Formatter<'_>,
    old: impl fmt::Display,
    new: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "{old} is the old name of this section. vtium reads it as {new}. Write {new}."
    )
}

/// `Warning::Shadowed`: no device can reach the rule: the earlier rule at `by`
/// takes every device it matches.
pub fn warning_shadowed(f: &mut fmt::Formatter<'_>, by: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "this rule never matches: the rule on line {by} already matches every device that this rule would match"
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
        "The new name of the target `{focus}` is `{roaming}`. Change the target of this rule to `{roaming}`."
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
        "The new name of the target `{dark}` is `{off}`. Change the target of this rule to `{off}`."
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
        "A display group cannot have the name `{focus}`, because `{focus}` is the old name of the target `{roaming}`. Give the display group another name."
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
        "A display group cannot have the name `{dark}`, because `{dark}` is the old name of the target `{off}`. Give the display group another name."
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
        "The new name of the key `{on_loss}` is `{when_display_lost}`. Rename the key."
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
        "The new name of the value `{nohup}` is `{keep}`. Change the value to `{keep}`."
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
        "The key `{rescue}` no longer exists. Use `{isolated}` in place of `{rescue}`, or remove the line. With `{isolated}`, the rescue key does not move the keyboards of this display group. Those keyboards also cannot switch the VT."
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
        "The new name of the key `{profile}` is `{look}`. Rename the key to `{look}`. Then give the look a `{look_heading}` section."
    )
}

/// `Renamed::ProfileSection`: A `[profile NAME]` section in vtium.conf, which
/// `[look NAME]` replaced (ADR-1403 D1).
pub fn renamed_profile_section(f: &mut fmt::Formatter<'_>, look: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium now calls a profile a look. Rename the heading to `{look}`."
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
        "The `{guards}` section no longer exists. `{policy}` now sets the guards: `{open}` turns the guards on, and `{closed}` turns the guards off. Remove the section and its lines."
    )
}

/// The words that begin the message of a display that reaches no head.
pub const NO_DISPLAY_REACHES: &str = "No connected display reaches a display group";

/// The words that begin the message of a head that no keyboard reaches,
/// before the head's name.
pub const NO_KEYBOARD_REACHES: &str = "No keyboard reaches display group";

/// The words after the name of an isolated head that no keyboard reaches.
pub const ISOLATED_FROM_ROAMING: &str =
    "is isolated. Keyboards that go to the active terminal never reach an isolated display group";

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
        "{lead}: rule {rule} sends display {display} to `{off}`. Add a rule above rule {rule} that sends the display to a display group."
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
        "{lead}: display {display} stays off, because no rule matches the display. Add a display rule that sends {display} to a display group."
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
        "Display group {head} {isolated}. Add an input rule that sends a keyboard to {head}, or write `{not}` in the section of {head}."
    )
}

/// `Missing::NoDisplayRule`: by the rules alone: no display rule sends displays
/// to a head.
pub fn missing_no_display_rule(f: &mut fmt::Formatter<'_>, rule: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "No display rule sends a display to a display group. Add a rule `{rule}` with a display group as its target."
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
        "No input rule sends a keyboard to display group {head}. Rule {rule} sends displays to {head}. Add an input rule that sends a keyboard to {head} or to `{roaming}`."
    )
}

/// `Judged::Devices`: by the devices present.
pub const JUDGED_DEVICES: &str = "vtium checked the routes against the connected devices.";

/// `Judged::NoDisplay`: by the rules alone, since no display is present.
pub const JUDGED_NO_DISPLAY: &str =
    "vtium checked the routes by the rules alone, because no display is connected.";

/// `Judged::NoKeyboard`: by the rules alone, since no keyboard is present.
pub const JUDGED_NO_KEYBOARD: &str =
    "vtium checked the routes by the rules alone, because no keyboard is connected.";

/// `Judged::RulesAlone`: by the rules alone, since the caller read no devices,
/// as `vtium check-config --no-devices` asks.
pub const JUDGED_RULES_ALONE: &str =
    "vtium checked the routes by the rules alone, without the connected devices.";

/// A key that only vtium's command line sets, on a line of vtium.conf.
pub fn not_here_command_line(f: &mut fmt::Formatter<'_>, key: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium.conf cannot set `{key}`. Only the command line of vtium sets `{key}`. Remove the line."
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
        "The section of a display group cannot set `{key}`. A display group gets `{key}` from its look. Set `{key}` in the display group's `{look}` section, or at the top of vtium.conf for every display group."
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
        "The section of a display group cannot set `{key}`. Only a look can set `{key}`. Set `{key}` in the display group's `{look}` section."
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
        "A look cannot set `{key}`. Set `{key}` in a `{head}` section for one display group, or at the top of vtium.conf for every display group."
    )
}

/// A key that a head's section sets and that only the top level sets.
pub fn not_here_head_top(f: &mut fmt::Formatter<'_>, key: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The section of a display group cannot set `{key}`, because `{key}` applies to every display group alike. Set `{key}` at the top of vtium.conf, above the first section."
    )
}

/// A key that a look sets and that only the top level sets.
pub fn not_here_look_top(f: &mut fmt::Formatter<'_>, key: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "A look cannot set `{key}`, because `{key}` applies to every display group alike. Set `{key}` at the top of vtium.conf, above the first section."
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
        "other users can change {path} (mode {mode:o}). Run `{mend}` so that only the owner can change that path."
    )
}

/// Why vtium ignores the whole file and uses its built-in configuration, with
/// the `reason`, which the console's notice of the file shows.
pub fn refusal(f: &mut fmt::Formatter<'_>, reason: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium uses its built-in configuration. vtium ignores this file, because {reason}"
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
        "vtium ignores the whole file except the `{policy}` line, because of this error."
    )
}

/// What vtium drops for an error in a head's section.
pub const DROPS_HEAD: &str = "vtium ignores this display group and each rule that names the display group, because of this error.";

/// What vtium drops for an error that costs a whole section.
pub const DROPS_SECTION: &str = "vtium ignores this whole section, because of this error.";

/// What vtium drops for an error in a rule.
pub const DROPS_RULE: &str =
    "vtium ignores this rule, because of this error. Each device goes on to the next rule.";

/// What vtium drops for an error that costs one line.
pub const DROPS_LINE: &str = "vtium ignores this line, because of this error.";

/// What vtium drops for an error that makes the file closed and broken.
pub const DROPS_CLOSED: &str = "vtium treats the whole file as broken with the closed policy, because of this error. vtium runs nothing from the file and takes no input. The boot display shows an error screen.";

/// What a start does with no vtium.conf at the path, in check-config's report.
pub const AT_START_MISSING: &str = "vtium starts with its built-in configuration and shows no notice, because there is no vtium.conf here.";

/// What a start does with a vtium.conf it does not trust: the built-in
/// configuration, and the console line `line`.
pub fn at_start_untrusted(f: &mut fmt::Formatter<'_>, line: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium starts with its built-in configuration and shows `{line}`, because vtium does not trust this file."
    )
}

/// What a start does with a vtium.conf it cannot read: the built-in
/// configuration, and the console line `line`.
pub fn at_start_unreadable(f: &mut fmt::Formatter<'_>, line: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium starts with its built-in configuration and shows `{line}`, because vtium cannot read this file."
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
        "At start, vtium treats the whole file as broken with the closed policy, because vtium cannot read a `{policy}` line of this file. vtium takes no input. The boot display shows an error screen that starts with `{line}`."
    )
}

/// What a start does with a vtium.conf with no error: it runs the file as
/// written.
pub const AT_START_AS_WRITTEN: &str = "vtium starts with this file as written and shows no notice.";

/// What a start does with a vtium.conf of rules and no head, under the open
/// policy.
pub const AT_START_RULES_NO_HEAD_OPEN: &str = "vtium starts with the rules of this file, because the file has rules but no display group. Each display that no rule turns off shows a notice that the display is not configured for any display group.";

/// What a start does with a vtium.conf with no head, under the closed policy.
pub const AT_START_NO_HEAD_CLOSED: &str = "vtium starts with every display off and takes no input. This file has no display group, and its policy is closed.";

/// What a start does with a vtium.conf whose parts have errors, under the open
/// policy, with the console line `line`.
pub fn at_start_survivors_open(
    f: &mut fmt::Formatter<'_>,
    isolated: impl fmt::Display,
    line: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "vtium starts with the display groups and rules that have no errors, then the built-in rules. Every display group acts as not isolated, whatever its `{isolated}` line says. vtium shows `{line}`."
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
        "vtium starts with the display groups and rules that have no errors, and the rescue key off. Each display group keeps its `{isolated}` setting. A display group without an `{isolated}` setting is isolated. vtium shows `{line}`."
    )
}

/// What a start does with a vtium.conf with no head or rule: its settings with
/// the built-in looks, heads and rules.
pub const AT_START_NOTHING_TO_RUN: &str = "vtium uses the settings of this file with the built-in looks, display groups and rules, and shows no notice. The file has no display group and no rule.";

/// What a start does with a vtium.conf whose every head has errors: the
/// built-in configuration, and the console line `line`.
pub fn at_start_builtin(f: &mut fmt::Formatter<'_>, line: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium starts with its built-in configuration and shows `{line}`, because every display group in this file has errors."
    )
}

/// What a start does with a vtium.conf whose every head has errors under the
/// closed policy: no input, and the console line `line`.
pub fn at_start_off(f: &mut fmt::Formatter<'_>, line: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium takes no input, because every display group in this file has errors and the policy is closed. The boot display shows an error screen that starts with `{line}`."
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
        "The policy is open, because the file sets no `{policy}`. Input from a device that no rule matches goes to the active terminal. A display group is isolated only where its section says `{isolated}`. The keyboard safeguards (anti-lockout and the rescue key) are on."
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
        "The policy is open, because the file sets no `{policy}`. Every display group acts as not isolated, whatever its `{isolated}` line says, because parts of the file have errors. An input device that no working rule matches goes on to the built-in rules. The keyboard safeguards (anti-lockout and the rescue key) are on."
    )
}

/// The open policy that a vtium.conf states, while the rescue key works as each
/// head sets it.
pub fn stating_open(f: &mut fmt::Formatter<'_>, isolated: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The policy is open. Input from a device that no rule matches goes to the active terminal. A display group is isolated only where its section says `{isolated}`. The keyboard safeguards (anti-lockout and the rescue key) are on."
    )
}

/// The open policy that a vtium.conf states, while its errors make every head
/// act as not isolated.
pub fn stating_open_forced(f: &mut fmt::Formatter<'_>, isolated: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The policy is open. Every display group acts as not isolated, whatever its `{isolated}` line says, because parts of the file have errors. An input device that no working rule matches goes on to the built-in rules. The keyboard safeguards (anti-lockout and the rescue key) are on."
    )
}

/// The closed policy that a vtium.conf states.
pub fn stating_closed(f: &mut fmt::Formatter<'_>, isolated: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "The policy is closed. vtium ignores input from a device that no rule matches. A display group without an `{isolated}` line is isolated. The keyboard safeguards (anti-lockout and the rescue key) are off."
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
        "The policy of the file is closed, because vtium cannot read the `{policy}` line above the first section. Write the line as `{open}` or `{closed}`."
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
        "No rule sends a display or input device to display group {head}. Add a rule that sends a display to {head}, or remove the display group."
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
        "No rule names display group {head}. Under the open policy, vtium gives the boot display to {head} when no other display group has a display, because the file has errors. Add a rule that sends a display to {head}, or remove the display group."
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
        "Every display group is isolated. No keyboard can switch the VT. No display group can be active. A display group gets only the keyboards that its own rules send there. If keyboards that go to the active terminal should reach a display group, write `{isolated}` in the section of that display group."
    )
}

/// `Remark::NoActiveHead`: no head that can be the active head has a display
/// present.
pub const REMARK_NO_ACTIVE_HEAD: &str = "No display group that can be active has a connected display. Keyboards that go to the active terminal reach no display group until such a display group gets a connected display. Connect a display for a display group that is not isolated.";

/// `Remark::ClosedLockout`: under closed, no keyboard present reaches any head:
/// a lockout.
pub fn remark_closed_lockout(
    f: &mut fmt::Formatter<'_>,
    roaming: impl fmt::Display,
) -> fmt::Result {
    write!(
        f,
        "No keyboard reaches a display group. With the closed policy, nobody can type at this machine. Before you install the file, send a keyboard to a display group, or to `{roaming}` with a display group that is not isolated."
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
        "Display {device} stays off, because no rule matches the display. If a display group should use the display, add a `{display}` rule for the display."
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
        "No rule matches input device {device}. With the open policy, the input of {device} goes to the active terminal. To send the device somewhere else, add an `{input}` rule."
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
        "Input device {device} reaches no display group. With the open policy, the input of a device that no rule matches goes to the active terminal. But no display group that can be active has a connected display. Add an `{input}` rule that sends the device to a display group."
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
        "No rule matches input device {device}. With the closed policy, vtium ignores the device. If the device should reach a display group, add an `{input}` rule for the device."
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
        "No working rule matches input device {device}. The device goes on to the built-in rules, which send the input of {device} to the active terminal. Correct the errors in the file, or add an `{input}` rule that sends the device somewhere else."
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
        "Input device {device} reaches no display group. No working rule matches the device. The built-in rules send the input of the device to the active terminal. But no display group that can be active has a connected display. Correct the errors in the file, or add an `{input}` rule that sends the device to a display group."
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
        "No working rule matches input device {device}. The device goes on to the built-in rules, which ignore the device. Correct the errors in the file. Or, if the device should reach a display group, add an `{input}` rule for the device."
    )
}

/// `SectionEdit::NoSection`: no section of this kind and name.
pub fn section_edit_no_section(f: &mut fmt::Formatter<'_>, name: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium.conf has no section named {name}. Choose one of the sections of vtium.conf."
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
        "vtium cannot use {name} as a name. A name has 1 to {max} letters, digits or {name_punctuation}. Choose another name."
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
        "This section has no key named {key}. Correct the spelling."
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
        "`{key}` cannot be {value}, because vtium would read {value} back as a different value. Write the value on one line, without a comment."
    )
}

/// `SectionEdit::NoRule`: no rule of this number, counting the rules from 1.
pub fn section_edit_no_rule(f: &mut fmt::Formatter<'_>, n: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium.conf has no rule {n}. The rules count from 1, in the order that `[rules]` lists them."
    )
}

/// `SectionEdit::BadRule`: text that is not one rule vtium reads.
pub const SECTION_EDIT_BAD_RULE: &str = "This text is not a valid rule. Write the rule as `display MATCH -> TARGET` or `input MATCH -> TARGET`.";

/// `SectionEdit::Ambiguous`: two sections of this kind and name, so the writer
/// cannot tell which one it is asked to edit.
pub fn section_edit_ambiguous(f: &mut fmt::Formatter<'_>, name: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "vtium-config cannot tell which section to change, because vtium.conf has two sections named {name}. Rename or remove one of the two sections with vtium config edit."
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
        "vtium-config leaves vtium.conf as it is. This change would make line {line} {bytes} bytes long. vtium does not read a line longer than {max} bytes. Use a shorter value, rule or name. Or shorten the comment on that line with vtium config edit."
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
        "Font set {set} needs the font {font}. {found} is a different font, because that font lacks the character {character}. vtium does not use that font."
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
        "Font set {set} needs the font {font}, version {version} or later. {found} is a different font, because that font lacks the character {character}. vtium does not use that font."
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
        "Font set {set} asks for the font {font}, version {version} or later. The installed font is version {found}. vtium still uses the installed font."
    )
}

/// A font file `path` that the font set `set` names, whose SHA-256 is not the
/// one the font set gives.
pub fn font_other_file(path: impl fmt::Display, set: impl fmt::Display) -> String {
    format!(
        "The SHA-256 of the font file {path} is not the SHA-256 that font set {set} gives. The file is possibly another version of the font. vtium still uses the file."
    )
}

/// check-config's line on the font set `set` when the font helper gives no
/// answer on its fonts, for the reason `why`, so the check never passes in
/// silence on fonts it could not ask about.
pub fn fonts_not_checked(set: impl fmt::Display, why: impl fmt::Display) -> String {
    format!(
        "Font set {set}: vtium cannot tell whether the fonts that the font set needs are installed: {why}."
    )
}

/// check-config's note on a font that the font set `set` names and that this
/// machine has but vtium cannot read, for the reason `why`.
pub fn font_refused(
    set: impl fmt::Display,
    font: impl fmt::Display,
    why: impl fmt::Display,
) -> String {
    format!(
        "Font set {set}: vtium cannot use the font {font}: {why}. vtium draws the characters of {font} from the next font that has them."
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
