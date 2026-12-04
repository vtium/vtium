//! Words of `config`: the log lines, errors and texts that its
//! files show a person.

use std::fmt;

/// Text that `memory_warning` shows or passes on.
pub fn cannot_read_machines_memory(
    meminfo: impl fmt::Display,
    sb_memory_default: impl fmt::Display,
) -> String {
    format!(
        "cannot read the machine's memory size from {meminfo}, so sb-memory is limited to {sb_memory_default}"
    )
}

/// How `Origin::fmt` writes a `Origin` as text.
pub fn argument_arg<R>(arg: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!("argument {arg}"))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn unknown_key_ignored<R>(
    quote: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("unknown key {quote}, ignored"))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn can_set_only_command<R>(
    k: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{k} can be set only on the command line, ignored"
    ))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn can_set_only_look<R>(k: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!(
        "{k} can be set only in a [look NAME] section, ignored"
    ))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn needs_value_ignored<R>(
    k: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("{k} needs a value, ignored"))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn takes_value_ignored<R>(
    k: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("{k} takes no value, ignored"))
}

/// Text that `Problem::fmt` shows or passes on.
pub fn or_one(one: impl fmt::Display) -> String {
    format!(" or {one}")
}

/// Text that `Problem::fmt` shows or passes on.
pub fn or_last(rest: impl fmt::Display, last: impl fmt::Display) -> String {
    format!(", {rest}, or {last}")
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn whole_number_ignored<R>(
    key: impl fmt::Display,
    quote: impl fmt::Display,
    or: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{key}={quote} is not a whole number{or}, ignored"
    ))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn out_range_used<R>(
    key: impl fmt::Display,
    quote: impl fmt::Display,
    used: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{key}={quote} is out of range, so {used} is used"
    ))
}

/// Text that `Problem::fmt` shows or passes on.
pub fn or_a_b(a: impl fmt::Display, b: impl fmt::Display) -> String {
    format!("{a} or {b}")
}

/// Text that `Problem::fmt` shows or passes on.
pub fn or_last_2(rest: impl fmt::Display, last: impl fmt::Display) -> String {
    format!("{rest}, or {last}")
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn value_setting_takes_takes<R>(
    key: impl fmt::Display,
    quote: impl fmt::Display,
    choices: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{key}={quote} is not a value this setting takes. It takes {choices}. Because of this error, vtium ignores this setting."
    ))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn longer_than_bytes_ignored<R>(
    k: impl fmt::Display,
    text_max: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("{k} is longer than {text_max} bytes, ignored"))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn contains_control_character_ignored<R>(
    k: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("{k} contains a control character, ignored"))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn ignored_key_why<R>(
    key: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("{key}: {why}, ignored"))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn ignored_key_why_2<R>(
    key: impl fmt::Display,
    quote: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("{key}={quote}: {why}, ignored"))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn switches_vt_ignores_combination<R>(
    key: impl fmt::Display,
    chord: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{key}: {chord} switches the VT, so vtium ignores this combination. No setting can bind Ctrl+Alt+F1 to F12 or the XF86Switch_VT keys"
    ))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn bound_both_keeps_because<R>(
    chord: impl fmt::Display,
    first: impl fmt::Display,
    then: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{chord} is bound by both {first} and {then}. {first} keeps it, because vtium checks {first} first. To use it for {then}, remove it from {first}, or give {then} another combination"
    ))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn now_called_reads_now<R>(
    old: impl fmt::Display,
    new: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{old} is now called {new}. vtium reads {old} as {new} for now; rename it"
    ))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub const LINE_KEY_IGNORED: &str = "a line with no key, ignored";

/// How `Problem::fmt` writes a `Problem` as text.
pub const LINE_NUL_BYTE_IGNORED: &str = "a line with a NUL byte, ignored";

/// How `Problem::fmt` writes a `Problem` as text.
pub const UTF_TEXT_IGNORED: &str = "not UTF-8 text, ignored";

/// How `Problem::fmt` writes a `Problem` as text.
pub fn line_longer_than_bytes<R>(
    line_max: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("a line longer than {line_max} bytes, ignored"))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn longer_than_bytes_rest<R>(
    file_max: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "longer than {file_max} bytes, so the rest is ignored"
    ))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn cannot_read_ignored<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("cannot be read ({e}), ignored"))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub const REGULAR_FILE_IGNORED: &str = "not a regular file, ignored";

/// How `Problem::fmt` writes a `Problem` as text.
pub fn unknown_option_ignored<R>(
    quote: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!("unknown option {quote}, ignored"))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub const LOGIN_NEEDS_COMMAND_AFTER: &str = "--login needs a command after --, ignored";

/// How `Problem::fmt` writes a `Problem` as text.
pub const OSD_SILENT_DOES_APPLY: &str = "osd=silent does not apply, because another osd line has a value vtium cannot read. vtium runs as osd=off instead, so its notices still show. Correct the other osd line to hide them.";

/// How `Problem::fmt` writes a `Problem` as text.
pub fn font_set_file_needs<R>(
    with_frit: impl fmt::Display,
    quote: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{with_frit} {quote} is not a font set file. It needs a regular file named NAME.vtfrit, where NAME is a font set's name. Because of this error, check-config ignores this option."
    ))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn color_scheme_file_needs<R>(
    with_palette: impl fmt::Display,
    quote: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{with_palette} {quote} is not a color scheme file. It needs a regular file named NAME.palette, where NAME is a color scheme's name that no built-in color scheme has. Because of this error, check-config ignores this option."
    ))
}

/// How `Problem::fmt` writes a `Problem` as text.
pub fn more_warnings<R>(n: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!("{n} more warnings"))
}

/// How `NotAFile::fmt` writes a `NotAFile` as text.
pub const REGULAR_FILE: &str = "not a regular file";

/// An error that `rejection` gives.
pub const CANNOT_READ: &str = "cannot be read";

/// Text that `Schemes::get` shows or passes on.
pub const PLACE_HEADS_DRAW_COLOR: &str = "In its place, the heads draw the color scheme that vtium.conf's top level names. When the top level names this color scheme, or one that fails too, the heads draw legacy.";

/// Text that `Schemes::get` shows or passes on.
pub fn color_scheme_there_file(
    name: impl fmt::Display,
    suffix: impl fmt::Display,
    names: impl fmt::Display,
    instead: impl fmt::Display,
) -> String {
    format!("Color scheme {name}: there is no file {name}{suffix} in {names}. {instead}")
}

/// Text that config/value.rs shows or passes on.
pub const VTLOOKS_NAME_CHARACTERS_Z: &str =
    "a vtlook's name is 1 to 64 of the characters A-Z a-z 0-9 . _ + -, with no path";

/// Text that `parse` shows or passes on.
pub const CHARACTER_CELL_WIDTHXHEIGHT_PIXELS: &str =
    "a character cell is WIDTHxHEIGHT in pixels, as in a font set's cell= line";

/// Text that `parse` shows or passes on.
pub const GIVE_ONE_CHARACTER_CONTROL: &str =
    "give one character that is not a control character or a space";

/// An error that `parse_rgb` gives.
pub const COLOR_THREE_VALUES_R: &str = "a color is three values, r,g,b";

/// An error that `parse_rgb` gives.
pub const EACH_VALUE_MUST_WHOLE: &str = "each value must be a whole number";

/// An error that `parse_rgb` gives.
pub const EACH_VALUE_MUST_LESS: &str = "each value must be 255 or less";

/// Text that `parse_deco_color` shows or passes on.
pub const USE_FG_PALETTE_NUMBER: &str = "use fg, a palette number from 0 to 255, or #rrggbb";

/// An error that `parse_size` gives.
pub const SIZE_WXH_EACH_SIDE: &str =
    "a size is WxH, each side a whole number from 1 up to the limit";

/// An error that `parse_mode` gives.
pub const CONNECTOR_NAME_BRACKETS_EMPTY: &str = "the connector name in brackets is empty";

/// An error that `parse_mode` gives.
pub const CONNECTOR_NAME_LONGER_THAN: &str = "the connector name is longer than 63 bytes";

/// An error that `parse_mode` gives.
pub const A_HAS_NO: &str = "a '[' has no ']'";

/// An error that `parse_mode` gives.
pub const RESOLUTION_WXH_EACH: &str = "a resolution is WxH, each from 1 to 65535";

/// An error that `parse_mode` gives.
pub const REFRESH_RATE_WHOLE_NUMBER: &str = "a refresh rate is a whole number of Hz";

/// An error that `split_command` gives.
pub const COMMAND_ENDS_BACKSLASH: &str = "the command ends with a backslash";

/// An error that `split_command` gives.
pub const QUOTE_CLOSED: &str = "a quote is not closed";

/// An error that `split_command` gives.
pub const NO_COMMAND: &str = "no command";
