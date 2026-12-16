//! How the head file's messages (ADR-1401 D7) are shown: the `Display` of
//! every error, warning and note a check of the file finds, and the
//! console line of each outcome. Each picks its words from [`words`], the
//! one place where they can be reviewed and reworded together. vtium shows
//! an error on the screen in the notice of a file it ignores, and `vtium
//! check-config` prints every one, each after the file and the line it
//! names, as `/etc/vtium/vtium.conf:4: ...`. Text quoted from the file
//! goes through [`Quoted`](crate::Quoted), which escapes it.
//!
//! Each error says what is wrong, then what the person reading it can do
//! about it, in plain words. Each is a whole message: a choice between
//! wordings is two messages, never one sentence built from pieces. The
//! file's own syntax, such as `[display-group NAME]` or `version = 1`, enters a
//! message as a placeholder's value from [`syntax`], so a translation of
//! the words can never change it; so does the system's own error text,
//! named `system_error` where a message carries it.
//!
//! The four console lines of D7's outcomes keep ADR-1401's wording, and
//! each gains a sentence that says what to do next ([`Line::next`]).

use std::fmt;

use crate::error::{
    AtStart, Drops, Fate, Mend, Note, PolicyFault, Problem, Reason, Refusal, Remark, Renamed,
    Shown, Stating, Syntax, Untrusted, Warning,
};
use crate::identity::{Class, Kind};
use crate::keys::{Level, Levels};
use crate::matching::Token;
use crate::outcome::{Line, Policy, Read, Rescue, Runs, Stated, Trusted, resolve};
use crate::parse::{Takes, range, takes};
use crate::route::{Judged, Missing};

pub mod words;

/// The file's own words `items`, each in backticks, separated by commas:
/// a list for a message to name, written as it is shown.
struct Listed<'a>(&'a [&'static str]);

impl fmt::Display for Listed<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (n, item) in self.0.iter().enumerate() {
            if n > 0 {
                f.write_str(", ")?;
            }
            write!(f, "`{item}`")?;
        }
        Ok(())
    }
}

/// A number key's `words`, each in backticks, written before the "or"
/// that names the number: "`auto` " for one word, and "`refresh`, `off`, "
/// for two, so the number ends the list. Nothing for a key with no word.
struct BeforeNumber<'a>(&'a [&'static str]);

impl fmt::Display for BeforeNumber<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let comma = if self.0.len() > 1 { "," } else { "" };
        for item in self.0 {
            write!(f, "`{item}`{comma} ")?;
        }
        Ok(())
    }
}

/// The head file's own syntax as messages name it: placeholders' values,
/// never words to translate.
pub mod syntax {
    pub const HEAD_HEADING: &str = "[display-group NAME]"; // not on screen: the file's own syntax, a placeholder's value in its messages
    /// The kind word of a display group's heading.
    pub const DISPLAY_GROUP: &str = "display-group";
    /// The kind word a display group's heading had before
    /// [`DISPLAY_GROUP`] (ADR-1520 D8).
    pub const OLD_DISPLAY_GROUP: &str = "head";
    pub const LOOK_HEADING: &str = "[look NAME]"; // not on screen: the file's own syntax, a placeholder's value in its messages
    /// A head's key that names its look.
    pub const LOOK: &str = "look";
    pub const RULES_HEADING: &str = "[rules]";
    pub const GUARDS_HEADING: &str = "[guards]";
    pub const VERSION: &str = "version";
    pub const VERSION_LINE: &str = "version = 1";
    pub const POLICY: &str = "policy";
    pub const POLICY_OPEN: &str = "policy = open";
    pub const POLICY_CLOSED: &str = "policy = closed";
    pub const KEY_VALUE: &str = "key = value";
    pub const EQUALS: &str = "=";
    pub const CLOSING: &str = "]";
    pub const DISPLAY: &str = "display";
    pub const INPUT: &str = "input";
    pub const DISPLAY_RULE: &str = "display MATCH -> TARGET"; // not on screen: the file's own syntax, a placeholder's value in its messages
    pub const INPUT_RULE: &str = "input MATCH -> TARGET"; // not on screen: the file's own syntax, a placeholder's value in its messages
    pub const DISPLAY_LABEL: &str = "display MATCH = LABEL"; // not on screen: the file's own syntax, a placeholder's value in its messages
    pub const INPUT_LABEL: &str = "input MATCH = LABEL"; // not on screen: the file's own syntax, a placeholder's value in its messages
    pub const ARROW: &str = "->";
    pub const STAR: &str = "*";
    pub const TOKEN: &str = "key:value";
    pub const DARK: &str = "dark";
    pub const FOCUS: &str = "focus";
    pub const OFF: &str = "off";
    pub const ROAMING: &str = "roaming";
    pub const IGNORE: &str = "ignore";
    pub const ON_LOSS: &str = "on-loss";
    pub const WHEN_DISPLAY_LOST: &str = "when-display-lost";
    pub const NOHUP: &str = "nohup";
    pub const KEEP: &str = "keep";
    pub const RESCUE: &str = "rescue";
    pub const ISOLATED_YES: &str = "isolated = yes";
    pub const ISOLATED: &str = "isolated";
    pub const ISOLATED_NO: &str = "isolated = no";
    pub const CONSOLES: &str = "consoles";
    /// vtium.conf's key for a display group's console cap.
    pub const DISPLAY_GROUP_CONSOLES_MAX: &str = "display-group-consoles-max";
    /// vtium.conf's key for the consoles every head holds together.
    pub const CONSOLES_TOTAL_MAX: &str = "consoles-max";
    /// The command that checks the head file, as a next step names it.
    pub const CHECK_CONFIG: &str = "vtium check-config"; // not on screen: the file's own syntax, a placeholder's value in its messages
    pub const PROFILE: &str = "profile";
    pub const ID: &str = "id";
    pub const NAME: &str = "name";
    /// The characters a name takes beyond letters and digits.
    pub const NAME_PUNCTUATION: &str = ". _ + -";
}

use syntax::*;

impl fmt::Display for Syntax {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Syntax::UnclosedHeading => words::syntax_unclosed_heading(f, CLOSING),
            Syntax::HeadOneName => words::syntax_head_one_name(f, HEAD_HEADING),
            Syntax::LookOneName => words::syntax_look_one_name(f, LOOK_HEADING),
            Syntax::NotKeyValue => words::syntax_not_key_value(f, KEY_VALUE, EQUALS),
            Syntax::RuleKind => words::syntax_rule_kind(f, DISPLAY, INPUT),
            Syntax::RuleArrow => words::syntax_rule_arrow(f, ARROW, DISPLAY_RULE, INPUT_RULE),
            Syntax::RuleOneTarget => words::syntax_rule_one_target(f, ARROW),
            Syntax::RuleMatch => words::syntax_rule_match(f, ARROW, STAR, TOKEN),
            Syntax::StarAlone => words::syntax_star_alone(f, STAR),
            Syntax::LabelKind => words::syntax_label_kind(f, DISPLAY, INPUT),
            Syntax::LabelEquals => {
                words::syntax_label_equals(f, EQUALS, DISPLAY_LABEL, INPUT_LABEL)
            }
            Syntax::LabelEmpty => words::syntax_label_empty(f, EQUALS),
            Syntax::LabelLong => words::syntax_label_long(f, crate::LABEL_MAX),
        }
    }
}

/// Whether `problem` refuses an `edid:` match with an empty serial, whose
/// message says to match the display by its connector. `rule add` shows
/// that message in place of its own, so a person who copied such a key
/// learns which key to use.
fn edid_without_serial(problem: &Problem) -> bool {
    matches!(problem, Problem::BadToken(t) if crate::matching::edid_without_serial(t.raw()))
}

/// How the match key `key` is written, as [`Token::FORMS`] gives it, or
/// nothing for a key D4 does not name.
fn form_of(key: &str) -> &'static str {
    Token::KEYS
        .iter()
        .position(|k| *k == key)
        .and_then(|i| Token::FORMS.get(i).copied())
        .unwrap_or_default()
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::NotAFile => f.write_str(words::PROBLEM_NOT_A_FILE),
            Problem::Unreadable(system_error) => words::problem_unreadable(f, system_error),
            Problem::Untrusted(Untrusted::Owner { path, uid }) => {
                words::problem_untrusted_owner(f, path, uid)
            }
            Problem::Untrusted(Untrusted::Writable { path, mode }) => {
                words::problem_untrusted_writable(f, path, mode)
            }
            Problem::TooLarge => words::problem_too_large(f, crate::FILE_MAX),
            Problem::NotUtf8 => f.write_str(words::PROBLEM_NOT_UTF8),
            Problem::LineTooLong => words::problem_line_too_long(f, crate::LINE_MAX),
            Problem::ControlCharacter(c) => words::problem_control_character(f, c.escape_unicode()),
            Problem::MissingVersion => words::problem_missing_version(f, VERSION_LINE),
            Problem::UnknownVersion(v) => words::problem_unknown_version(f, v, VERSION_LINE),
            Problem::Syntax(syntax) => write!(f, "{syntax}"),
            Problem::DuplicateSection(section) => words::problem_duplicate_section(f, section),
            Problem::UnknownKey(k) => words::problem_unknown_key(f, k),
            // the top-level keys sit above every section
            Problem::DuplicateKey(k) if *k == VERSION || *k == POLICY => {
                words::problem_duplicate_key(f, k)
            }
            Problem::DuplicateKey(k) => words::problem_duplicate_key_in_section(f, k),
            Problem::BadName(n) => words::problem_bad_name(f, n, crate::NAME_MAX, NAME_PUNCTUATION),
            Problem::ReservedName(n) => words::problem_reserved_name(f, n),
            Problem::DuplicateHead(n) => words::problem_duplicate_head(f, n),
            Problem::BadValue { key, value } => match takes(key) {
                Takes::Words(words) => words::takes_words(f, key, value, Listed(words)),
                Takes::Number {
                    min,
                    max: None,
                    words,
                } => words::takes_number_from(
                    f,
                    key,
                    value,
                    BeforeNumber(words),
                    if words.is_empty() { "" } else { "or " },
                    min,
                ),
                Takes::Number {
                    min,
                    max: Some(max),
                    words,
                } => words::takes_number_between(
                    f,
                    key,
                    value,
                    BeforeNumber(words),
                    if words.is_empty() { "" } else { "or " },
                    min,
                    max,
                ),
                Takes::Seconds { max } => words::takes_seconds(f, key, value, max),
                Takes::Text => words::takes_text(f, key),
                Takes::Name => words::takes_name(f, key, value, crate::NAME_MAX, NAME_PUNCTUATION),
                Takes::Cell {
                    min,
                    max,
                    any: true,
                } => words::takes_cell_or_any(f, key, value, min, max),
                Takes::Cell {
                    min,
                    max,
                    any: false,
                } => words::takes_cell(f, key, value, min, max),
            },
            Problem::OutOfRange { key, value } => match range(key) {
                Takes::Number {
                    min,
                    max: None,
                    words,
                } => words::range_from(
                    f,
                    key,
                    value,
                    BeforeNumber(words),
                    if words.is_empty() { "" } else { "or " },
                    min,
                ),
                Takes::Number {
                    min,
                    max: Some(max),
                    words,
                } => words::range_between(
                    f,
                    key,
                    value,
                    BeforeNumber(words),
                    if words.is_empty() { "" } else { "or " },
                    min,
                    max,
                ),
                Takes::Seconds { max } => words::range_seconds(f, key, value, max),
                Takes::Words(_) | Takes::Text | Takes::Name | Takes::Cell { .. } => {
                    words::out_of_range(f, key, value)
                }
            },
            Problem::BadVt(v) if v.raw().is_empty() => {
                words::problem_bad_vt_empty(f, crate::VT_MAX)
            }
            Problem::BadVt(v) => words::problem_bad_vt(f, v, crate::VT_MAX),
            Problem::RepeatedVt(vt) => words::problem_repeated_vt(f, vt),
            Problem::UnknownMatchKey(t) => {
                words::problem_unknown_match_key(f, t, Listed(&Token::KEYS))
            }
            Problem::BadToken(t) if edid_without_serial(self) => {
                words::problem_edid_without_serial(f, t, form_of("connector"))
            }
            Problem::BadToken(t) if t.raw().starts_with("class:") => {
                words::problem_bad_class(f, t, Listed(&Class::ALL.map(Class::name)))
            }
            Problem::BadToken(t) => {
                let key = t.raw().split(':').next().unwrap_or_default();
                match form_of(key) {
                    "" => words::problem_bad_token(f, t),
                    form => words::problem_bad_token_form(f, t, form),
                }
            }
            Problem::UndefinedHead(n) => words::problem_undefined_head(f, n, HEAD_HEADING),
            Problem::WrongKind {
                target,
                kind: Kind::Display,
            } => words::wrong_kind_display(f, target, OFF),
            Problem::WrongKind {
                target,
                kind: Kind::Input,
            } => words::wrong_kind_input(f, target, ROAMING, IGNORE),
            Problem::TooManyHeads => words::problem_too_many_heads(f, crate::HEADS_MAX),
            Problem::TooManyRules => words::problem_too_many_rules(f, crate::RULES_MAX),
            Problem::TooManyTokens => words::problem_too_many_tokens(f, crate::TOKENS_MAX),
            Problem::Renamed(renamed) => write!(f, "{renamed}"),
            Problem::PolicyInSection => words::problem_policy_in_section(f, POLICY, VERSION),
            Problem::UnreadablePolicy(fault) => write!(f, "{fault}"),
            Problem::NotASection(s) => {
                words::problem_not_a_section(f, s, LOOK_HEADING, HEAD_HEADING, RULES_HEADING)
            }
            Problem::BadLookName(n) => {
                words::problem_bad_look_name(f, n, crate::NAME_MAX, NAME_PUNCTUATION, LOOK)
            }
            Problem::DuplicateLook(n) => words::problem_duplicate_look(f, n),
            Problem::TooManyLooks => words::problem_too_many_looks(f, crate::LOOKS_MAX),
            Problem::NotHere {
                key,
                section,
                levels,
            } => write!(
                f,
                "{}",
                NotHere {
                    key,
                    section: *section,
                    levels: *levels,
                }
            ),
            Problem::TooLong(key) => words::problem_too_long(f, key, crate::keys::TEXT_MAX),
            Problem::VersionInSection => words::problem_version_in_section(f, VERSION),
        }
    }
}

impl fmt::Display for PolicyFault {
    /// Why vtium cannot read a `policy` line, which makes the file closed
    /// and broken (D7), and what to do about it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PolicyFault::NotUtf8 => words::policy_fault_not_utf8(f, POLICY),
            PolicyFault::ControlCharacter(c) => {
                words::policy_fault_control_character(f, POLICY, c.escape_unicode())
            }
            PolicyFault::LineTooLong => words::policy_fault_line_too_long(
                f,
                POLICY,
                crate::LINE_MAX,
                POLICY_OPEN,
                POLICY_CLOSED,
            ),
            PolicyFault::Cut => words::policy_fault_cut(f, POLICY, crate::FILE_MAX),
            PolicyFault::NotKeyValue => {
                words::policy_fault_not_key_value(f, POLICY, EQUALS, POLICY_OPEN, POLICY_CLOSED)
            }
            PolicyFault::Key(key) => {
                words::policy_fault_key(f, POLICY, key, POLICY_OPEN, POLICY_CLOSED)
            }
            PolicyFault::Value(value) => match self.meant() {
                Some(word) => words::policy_fault_value_meant(
                    f,
                    POLICY,
                    value,
                    word,
                    Listed(&crate::parse::POLICY),
                ),
                None => words::policy_fault_value(f, POLICY, value, Listed(&crate::parse::POLICY)),
            },
        }
    }
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Warning::ConsolesCapped { .. } => {
                words::warning_consoles_capped(f, CONSOLES, crate::CONSOLES_MAX)
            }
            Warning::PastHeadCap { head, cap, .. } => {
                words::warning_past_head_cap(f, head, DISPLAY_GROUP_CONSOLES_MAX, cap, CONSOLES)
            }
            Warning::PastTotal {
                head, gets, total, ..
            } => words::warning_past_total(f, CONSOLES_TOTAL_MAX, total, head, gets, CONSOLES),
            Warning::MissingFrit {
                look, frit, dir, ..
            } => words::warning_missing_frit(f, look, frit, dir, crate::keys::FONT_NAME.name),
            Warning::NoLook { head, look, .. } => {
                words::warning_no_look(f, head, look, LOOK_HEADING, LOOK)
            }
            Warning::Shadowed { by, .. } => words::warning_shadowed(f, by),
            Warning::OldHeading { name, .. } => {
                let name = name.raw();
                words::warning_old_heading(
                    f,
                    format_args!("[{OLD_DISPLAY_GROUP} {name}]"),
                    format_args!("[{DISPLAY_GROUP} {name}]"),
                )
            }
        }
    }
}

impl fmt::Display for Renamed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Renamed::Focus => words::renamed_focus(f, FOCUS, ROAMING),
            Renamed::Dark => words::renamed_dark(f, DARK, OFF),
            Renamed::FocusHead => words::renamed_focus_head(f, FOCUS, ROAMING),
            Renamed::DarkHead => words::renamed_dark_head(f, DARK, OFF),
            Renamed::OnLoss => words::renamed_on_loss(f, ON_LOSS, WHEN_DISPLAY_LOST),
            Renamed::Nohup => words::renamed_nohup(f, NOHUP, KEEP),
            Renamed::Rescue => words::renamed_rescue(f, RESCUE, ISOLATED_YES),
            Renamed::Profile => words::renamed_profile(f, PROFILE, LOOK, LOOK_HEADING),
            Renamed::ProfileSection => words::renamed_profile_section(f, LOOK_HEADING),
            Renamed::Guards => {
                words::renamed_guards(f, GUARDS_HEADING, POLICY, POLICY_OPEN, POLICY_CLOSED)
            }
        }
    }
}

impl Missing {
    /// Words that only the messages of the gaps a connected device leaves
    /// contain: a display that reaches no head, a head no keyboard reaches,
    /// and an isolated head no keyboard reaches. A reader of `vtium
    /// check-config`'s report finds those messages by them.
    pub const DEVICE_GAPS: [&'static str; 3] = [
        words::NO_DISPLAY_REACHES,
        words::NO_KEYBOARD_REACHES,
        words::ISOLATED_FROM_ROAMING,
    ];
}

impl fmt::Display for Missing {
    /// The first thing a complete route lacks, and what to do about it
    /// (ADR-1403 D3).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Missing::NoDisplay {
                display,
                rule: Some(rule),
            } => words::missing_display_off(f, words::NO_DISPLAY_REACHES, rule, display, OFF),
            Missing::NoDisplay {
                display,
                rule: None,
            } => words::missing_display_unmatched(f, words::NO_DISPLAY_REACHES, display),
            Missing::NoKeyboard { head, display } => {
                words::missing_no_keyboard(f, words::NO_KEYBOARD_REACHES, head, display, ROAMING)
            }
            Missing::Isolated { head } => {
                words::missing_isolated(f, head, words::ISOLATED_FROM_ROAMING, ISOLATED_NO)
            }
            Missing::NoDisplayRule => words::missing_no_display_rule(f, DISPLAY_RULE),
            Missing::NoKeyboardRule { head, rule } => {
                words::missing_no_keyboard_rule(f, head, rule, ROAMING)
            }
        }
    }
}

impl fmt::Display for Judged {
    /// How the route was judged, which `vtium check-config` notes when it
    /// judged by the rules alone (ADR-1403 D3).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Judged::Devices => words::JUDGED_DEVICES,
            Judged::NoDisplay => words::JUDGED_NO_DISPLAY,
            Judged::NoKeyboard => words::JUDGED_NO_KEYBOARD,
            Judged::RulesAlone => words::JUDGED_RULES_ALONE,
        })
    }
}

/// A key a section cannot set, and where the key table lets it be set:
/// each pairing of the section and the levels is a whole message.
struct NotHere<'a> {
    key: &'a str,
    section: Level,
    levels: Levels,
}

impl fmt::Display for NotHere<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let key = self.key;
        match (self.section, self.levels) {
            (_, Levels::NONE) => words::not_here_command_line(f, key),
            (Level::Head, Levels::TOP_LOOK) => words::not_here_head_top_look(f, key, LOOK_HEADING),
            (Level::Head, Levels::LOOK) => words::not_here_head_look(f, key, LOOK_HEADING),
            (Level::Look, Levels::TOP_HEAD) => words::not_here_look(f, key, HEAD_HEADING),
            (Level::Head, _) => words::not_here_head_top(f, key),
            (Level::Look | Level::Top, _) => words::not_here_look_top(f, key),
        }
    }
}

/// A path as a shell command takes it: bare when every character is one a
/// shell reads as itself, else in single quotes, with every control and
/// format character escaped so the message stays on one line.
struct ShellPath<'a>(&'a str);

impl fmt::Display for ShellPath<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let plain = |c: char| {
            c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '+' | ':' | ',')
        };
        if !self.0.is_empty() && self.0.chars().all(plain) {
            return f.write_str(self.0);
        }
        f.write_str("'")?;
        for c in self.0.chars() {
            match c {
                '\'' => f.write_str("'\\''")?,
                c if c.escape_debug().count() > 1 && c != '\\' && c != '"' => {
                    for e in c.escape_debug() {
                        fmt::Write::write_char(f, e)?;
                    }
                }
                c => fmt::Write::write_char(f, c)?,
            }
        }
        f.write_str("'")
    }
}

impl fmt::Display for Mend<'_> {
    /// `chown root:root PATH` or `chmod go-w PATH`, the path as a shell
    /// takes it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Untrusted::Owner { path, .. } => write!(f, "chown root:root {}", ShellPath(path.raw())), // not on screen: a shell command, which the reason quotes
            Untrusted::Writable { path, .. } => write!(f, "chmod go-w {}", ShellPath(path.raw())), // not on screen: a shell command, which the reason quotes
        }
    }
}

impl fmt::Display for Reason<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mend = self.0.mend();
        match self.0 {
            Untrusted::Owner { path, uid } => words::reason_owner(f, path, uid, mend),
            Untrusted::Writable { path, mode } => words::reason_writable(f, path, mode, mend),
        }
    }
}

impl fmt::Display for Refusal<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        words::refusal(f, self.0.reason())
    }
}

impl Line {
    /// The line as the console shows it, worded exactly as ADR-1401's
    /// outcomes table words it, since the observables and `outcomes.tsv`
    /// quote it.
    pub fn text(self) -> &'static str {
        match self {
            Line::Skipped => words::LINE_SKIPPED,
            Line::Partly => words::LINE_PARTLY,
            Line::ClosedOff => words::LINE_CLOSED_OFF,
        }
    }

    /// The sentence the notice shows after [`text`](Self::text): what to
    /// do next about the head file at `path` (D7, "What to do next").
    pub fn next(self, path: &std::path::Path) -> Next<'_> {
        Next { line: self, path }
    }
}

/// What to do next after a console line, about the head file at `path`.
#[derive(Clone, Copy, Debug)]
pub struct Next<'a> {
    line: Line,
    path: &'a std::path::Path,
}

impl fmt::Display for Next<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = Shown(self.path);
        match self.line {
            Line::Skipped | Line::Partly => words::next_see_why(f, CHECK_CONFIG, path),
            Line::ClosedOff => words::next_closed_off(f, CHECK_CONFIG, path),
        }
    }
}

impl fmt::Display for Drops {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Drops::File => words::drops_file(f, POLICY),
            Drops::Head => f.write_str(words::DROPS_HEAD),
            Drops::Section => f.write_str(words::DROPS_SECTION),
            Drops::Rule => f.write_str(words::DROPS_RULE),
            Drops::Line => f.write_str(words::DROPS_LINE),
            Drops::Closed => f.write_str(words::DROPS_CLOSED),
        }
    }
}

impl fmt::Display for AtStart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let outcome = resolve(&self.0);
        let line = outcome.line.map_or("", Line::text);
        match self.0 {
            Read::Missing => f.write_str(words::AT_START_MISSING),
            Read::Untrusted => words::at_start_untrusted(f, line),
            Read::Inaccessible => words::at_start_unreadable(f, line),
            Read::Trusted(Trusted {
                stated: Stated::Unreadable,
                ..
            }) => words::at_start_policy_unreadable(f, POLICY, line),
            Read::Trusted(_) => match (outcome.runs, outcome.policy, outcome.line) {
                (Runs::File, Policy::Open | Policy::Closed, _) => {
                    f.write_str(words::AT_START_AS_WRITTEN)
                }
                (Runs::NoHead, Policy::Open, _) => f.write_str(words::AT_START_RULES_NO_HEAD_OPEN),
                (Runs::NoHead, Policy::Closed, _) => f.write_str(words::AT_START_NO_HEAD_CLOSED),
                (Runs::Survivors, Policy::Open, _) => {
                    words::at_start_survivors_open(f, ISOLATED, line)
                }
                (Runs::Survivors, Policy::Closed, _) => {
                    words::at_start_survivors_closed(f, ISOLATED, line)
                }
                (Runs::Builtin, Policy::Open | Policy::Closed, None) => {
                    f.write_str(words::AT_START_NOTHING_TO_RUN)
                }
                (Runs::Builtin, Policy::Open | Policy::Closed, Some(_)) => {
                    words::at_start_builtin(f, line)
                }
                (Runs::Off, Policy::Open | Policy::Closed, _) => words::at_start_off(f, line),
            },
        }
    }
}

impl fmt::Display for Stating {
    /// The policy a trusted file states, and what it sets: under a partly
    /// broken open file every head acts as not isolated (D7).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rescue = resolve(&Read::Trusted(self.0)).rescue;
        match (self.0.stated, rescue) {
            (Stated::Unset, Rescue::AsSet | Rescue::Sticky) => {
                words::stating_unset(f, POLICY, ISOLATED_YES)
            }
            (Stated::Unset, Rescue::Forced) => words::stating_unset_forced(f, POLICY, ISOLATED),
            (Stated::Open, Rescue::AsSet | Rescue::Sticky) => words::stating_open(f, ISOLATED_YES),
            (Stated::Open, Rescue::Forced) => words::stating_open_forced(f, ISOLATED),
            (Stated::Closed, Rescue::AsSet | Rescue::Sticky | Rescue::Forced) => {
                words::stating_closed(f, ISOLATED)
            }
            (Stated::Unreadable, Rescue::AsSet | Rescue::Sticky | Rescue::Forced) => {
                words::stating_unreadable(f, POLICY, POLICY_OPEN, POLICY_CLOSED)
            }
        }
    }
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Note::WeakMatch { .. } => words::note_weak_match(f, ID, NAME),
        }
    }
}

impl fmt::Display for Remark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Remark::Unnamed { head } => words::remark_unnamed(f, head),
            Remark::UnnamedLitByGuard { head } => words::remark_unnamed_lit_by_guard(f, head),
            Remark::EveryHeadIsolated => words::remark_every_head_isolated(f, ISOLATED_NO),
            Remark::NoActiveHead => f.write_str(words::REMARK_NO_ACTIVE_HEAD),
            Remark::ClosedLockout => words::remark_closed_lockout(f, ROAMING),
            Remark::Fell { device, fate } => match fate {
                Fate::Dark => words::fate_dark(f, device, DISPLAY),
                Fate::Roams => words::fate_roams(f, device, INPUT),
                Fate::RoamsNowhere => words::fate_roams_nowhere(f, device, INPUT),
                Fate::Ignored => words::fate_ignored(f, device, INPUT),
                Fate::TailRoams => words::fate_tail_roams(f, device, INPUT),
                Fate::TailRoamsNowhere => words::fate_tail_roams_nowhere(f, device, INPUT),
                Fate::TailIgnored => words::fate_tail_ignored(f, device, INPUT),
            },
        }
    }
}

impl fmt::Display for crate::write::SectionEdit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use crate::error::Quoted;
        use crate::write::SectionEdit;
        use syntax::NAME_PUNCTUATION;
        match self {
            SectionEdit::NoSection(name) => words::section_edit_no_section(f, Quoted::new(name)),
            SectionEdit::Exists(name) => words::section_edit_exists(f, Quoted::new(name)),
            SectionEdit::BadName(name) => words::section_edit_bad_name(
                f,
                Quoted::new(name),
                crate::NAME_MAX,
                NAME_PUNCTUATION,
            ),
            // the section reader's message for a key in the wrong section,
            // which says where the key is set
            SectionEdit::BadKey { key, .. } if key == VERSION => {
                words::section_edit_version(f, VERSION)
            }
            SectionEdit::BadKey { key, section } => match crate::keys::find(key) {
                Some(table) => write!(
                    f,
                    "{}",
                    NotHere {
                        key: table.name,
                        section: *section,
                        levels: table.levels,
                    }
                ),
                None => words::section_edit_bad_key(f, Quoted::new(key)),
            },
            SectionEdit::BadValue { key, value } => {
                words::section_edit_bad_value(f, key, Quoted::new(value))
            }
            SectionEdit::NoRule(n) => words::section_edit_no_rule(f, n),
            // a match the reader names a better way to write keeps its
            // own message, which says what to write in its place
            SectionEdit::BadRule(rejected) => {
                match rejected
                    .errors
                    .iter()
                    .find(|e| edid_without_serial(&e.problem))
                {
                    Some(e) => write!(f, "{}", e.problem),
                    None => f.write_str(words::SECTION_EDIT_BAD_RULE),
                }
            }
            SectionEdit::Ambiguous(name) => words::section_edit_ambiguous(f, Quoted::new(name)),
            SectionEdit::LineTooLong { line, bytes } => {
                words::section_edit_line_too_long(f, line, bytes, crate::LINE_MAX)
            }
        }
    }
}

/// The report that `vtium config fonts` prints after its list, on the
/// fonts each font set needs: a font that is not installed, an installed
/// font of that name that is a different font, an older version, and a
/// font file with a different SHA-256. Each names the font set and the
/// font, and the last line points to the help page on installing fonts.
/// vtium-config gives no command to install a font, because a list of
/// commands for each distribution is hard to keep current.
///
/// References:
/// - ADR-1204 D7: what vtium-config reports, and the help page each report
///   points to.
pub mod fonts {
    use super::words;

    /// The help page on installing fonts, which each report points to.
    pub const INSTALL_PAGE: &str = "https://vtium.github.io/vtium/fonts/#install-a-missing-font";

    /// How the font set names a font: by a name that vtium looks up among
    /// the installed fonts, or by the path of its file. The report says
    /// "no font of that name is installed" of the one and "there is no
    /// file at that path" of the other.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Named {
        /// A family's or a kbd font's name.
        ByName,
        /// A file's path: a source's or a strike's `file:`, `bdf:`, `hex:` or `outline:` font.
        ByPath,
    }

    /// A font the font set `set` needs and that this machine lacks.
    pub fn missing(set: &str, font: &str, named: Named) -> String {
        let absent = absent(named);
        words::font_missing(set, font, absent)
    }

    /// A font of version `version` or later that the font set `set` needs,
    /// and that this machine lacks.
    pub fn missing_version(set: &str, font: &str, version: &str, named: Named) -> String {
        let absent = absent(named);
        words::font_missing_version(set, font, version, absent)
    }

    /// A font that the font set `set` needs, where the installed font of
    /// that name, or the file at that path, lacks the character
    /// `character`, which tells the right font from another of a similar
    /// name.
    pub fn lacks(set: &str, font: &str, character: &str, named: Named) -> String {
        let found = found(named);
        words::font_lacks(set, font, found, character)
    }

    /// As [`lacks`], for a font of version `version` or later.
    pub fn lacks_version(
        set: &str,
        font: &str,
        version: &str,
        character: &str,
        named: Named,
    ) -> String {
        let found = found(named);
        words::font_lacks_version(set, font, version, found, character)
    }

    /// What this machine lacks of a font named `named`.
    fn absent(named: Named) -> &'static str {
        match named {
            Named::ByName => words::NO_FONT_OF_THAT_NAME,
            Named::ByPath => words::NO_FILE_AT_THAT_PATH,
        }
    }

    /// The font this machine has in place of a font named `named`.
    fn found(named: Named) -> &'static str {
        match named {
            Named::ByName => words::INSTALLED_FONT_OF_THAT_NAME,
            Named::ByPath => words::FONT_FILE_AT_THAT_PATH,
        }
    }

    /// An installed font of version `found`, older than the `version` the
    /// font set `set` asks for.
    pub fn older(set: &str, font: &str, version: &str, found: &str) -> String {
        words::font_older(set, font, version, found)
    }

    /// A font file `path` that the font set `set` names, whose SHA-256 is
    /// not the one the font set gives.
    pub fn other_file(set: &str, path: &str) -> String {
        words::font_other_file(path, set)
    }

    /// `vtium check-config`'s line on the font set `set` when the font
    /// helper gives no answer on its fonts, with the reason `why`, so the
    /// check never passes in silence on fonts it could not ask about.
    pub fn not_checked(set: &str, why: &str) -> String {
        let why = why.trim().trim_end_matches('.');
        words::fonts_not_checked(set, why)
    }

    /// `vtium check-config`'s note on a font that the font set `set` names
    /// and that this machine has but vtium cannot read, with why, so that
    /// font's characters come from the next font that has them.
    pub fn refused(set: &str, font: &str, why: &str) -> String {
        let why = why.trim().trim_end_matches('.');
        words::font_refused(set, font, why)
    }

    /// The font's upstream page, `url`, after a report on the font.
    pub fn page(url: &str) -> String {
        words::font_page(url)
    }

    /// The last line of the report, which points to the help page.
    pub fn how_to_install() -> String {
        words::how_to_install(INSTALL_PAGE)
    }
}

#[cfg(test)]
mod tests {

    use std::path::Path;

    use crate::outcome::Line;

    // ADR-1401 D7, "What to do next": each console line keeps the record's
    // wording, which the observables and `outcomes.tsv` quote, and gains a
    // next step naming the file from its path
    // covers: platform.heads.rules
    #[test]
    fn each_console_line_keeps_its_wording_and_gains_a_next_step() {
        let path = Path::new("/etc/vtium/heads.conf");
        let shown: Vec<(&str, String)> = Line::ALL
            .iter()
            .map(|l| (l.text(), l.next(path).to_string()))
            .collect();
        assert_eq!(
            shown,
            [
                (
                    crate::messages::words::LINE_SKIPPED,
                    "To see why, run vtium check-config /etc/vtium/heads.conf.".to_owned()
                ),
                (
                    crate::messages::words::LINE_PARTLY,
                    "To see why, run vtium check-config /etc/vtium/heads.conf.".to_owned()
                ),
                (
                    crate::messages::words::LINE_CLOSED_OFF,
                    "This console takes no input. For the full report, run vtium check-config /etc/vtium/heads.conf over ssh or from other boot media.".to_owned()
                ),
            ]
        );
    }

    // a backslash in a path is escaped too, so a path holding a backslash
    // and an `n` never reads as one holding a newline
    #[test]
    fn a_backslash_in_a_path_is_escaped() {
        let backslash = crate::error::Shown(Path::new("/tmp/a\\nb.conf")).to_string();
        let newline = crate::error::Shown(Path::new("/tmp/a\nb.conf")).to_string();
        assert_eq!(backslash, "/tmp/a\\\\nb.conf");
        assert_eq!(newline, "/tmp/a\\nb.conf");
        assert_ne!(backslash, newline);
    }

    // the path is the file's, escaped, so a control character in it never
    // reaches the screen as itself
    #[test]
    fn the_next_step_shows_its_path_escaped() {
        let path = Path::new("/tmp/a\nb\u{1b}[2J.conf");
        assert_eq!(
            Line::Partly.next(path).to_string(),
            "To see why, run vtium check-config /tmp/a\\nb\\u{1b}[2J.conf."
        );
    }
}
