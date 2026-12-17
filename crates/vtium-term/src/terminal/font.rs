//! OSC 50: a program asks for a font by name, or asks which font is in
//! use (ADR-1200 D5). The terminal keeps a name asked for until the host
//! takes it with
//! [`Terminal::take_font_request`](crate::Terminal::take_font_request);
//! the host looks the name up among its frits and built-in fonts,
//! switches, and says which font is in use with
//! [`Terminal::set_font_name`](crate::Terminal::set_font_name).
//!
//! - `OSC 50 ; Pt ST`: Pt names a frit or a built-in font, as
//!   `vtium config set` sends it, or an outline font family, or is a font
//!   file's path, which the host checks before it takes the font. A
//!   frit's name has 1 to 64 characters of `A-Z a-z 0-9 . _ + -`, not
//!   starting with `.`. A family's name has 1 to 128 bytes of letters and
//!   digits of any script, spaces and `- _ . + ' &`, starts with a letter
//!   or a digit and does not end in a space. A path holds `/` and has at
//!   most 4095 bytes of UTF-8. Any other Pt is ignored. The input call
//!   returns after a request, as after a synchronized update, so the host
//!   takes the request before the next byte is parsed.
//! - `OSC 50 ; ? ST`: the reply is `OSC 50 ; NAME ST`, the font in use as
//!   the host named it, ended as the query was. NAME is empty until the
//!   host names a font, and once the host says the font in use has no
//!   name the query can report
//!   ([`Terminal::clear_font_name`](crate::Terminal::clear_font_name)).
//! - `OSC 50 ; trial:look:TEXT ST` asks for the trial of a look. TEXT is
//!   base64 (RFC 4648, section 4) of vtium.conf text, UTF-8 of at most
//!   [`LOOK_TRIAL_MAX`](crate::LOOK_TRIAL_MAX) bytes, that holds the look's
//!   `[look NAME]` section. The host reads the look from
//!   [`Terminal::take_look_trial`](crate::Terminal::take_look_trial), tries
//!   it on its own display, with its own banner and countdown, and keeps it
//!   only when a person at the machine says so. Text that is not base64,
//!   is longer, or is not UTF-8 is ignored. The input call returns after
//!   the request, as after a font request.
//! - `OSC 50 ; trial:SIZE:NAME ST`, `OSC 50 ; keep:NAME ST` and
//!   `OSC 50 ; back:NAME ST` are vtium-config's Try live. The first starts
//!   a live trial of NAME at SIZE points, the second ends it and keeps the
//!   font and the size, and the third ends it and puts back NAME at the
//!   size before the trial. SIZE is empty for the size in use, or 1 to 4
//!   digits, where 0 asks for the automatic size. NAME takes the rules of
//!   a plain request. The host reads the trial from
//!   [`Terminal::take_font_switch`](crate::Terminal::take_font_switch). No
//!   set, family or absolute path starts with these words and a colon, so
//!   a terminal that does not know them refuses them as a relative path.
//! - `OSC 50 ; trial:? ST` asks how the last trial went. The reply is
//!   `OSC 50 ; trial:OUTCOME:NAME ST` once the trial of a look was asked
//!   for, NAME the look and OUTCOME `running`, `kept`, `reverted` or
//!   `timed-out`, or, for a request the host refused, `inactive` (the look
//!   needs a resource that is not active), `invalid` (the text is no look
//!   the host takes, and NAME may be empty) or `busy` (another trial
//!   runs). It stays until the next trial starts. While a trial of Try
//!   live runs, the reply is `OSC 50 ; trial:SIZE:NAME ST`, NAME the font
//!   tried and SIZE the size in points the console draws at, 0 for the
//!   automatic size and empty for a size in pixels, and once it ends,
//!   `OSC 50 ; trial: ST`. Each is ended as the query was. The host says
//!   which with [`Terminal::set_trial_outcome`](crate::Terminal::set_trial_outcome)
//!   and [`Terminal::set_font_trial`](crate::Terminal::set_font_trial). A
//!   terminal that does not know the trial's forms ignores this query, so
//!   vtium-config tells such a console from one that refused the font. No
//!   OUTCOME is digits, so a reply never reads as a size.
//! - xterm's font menu, a Pt starting with `#`, is ignored: vtium has no
//!   menu.
//!
//! Until the host turns font operations on, OSC 50 and its query are
//! ignored, as xterm ignores them under `allowFontOps: false`, apart from
//! the trial of a look, and `trial:?` once the host has said how a trial
//! of a look went. The setting keeps a program from
//! switching the font unasked, and a trial lasts only once a person at the
//! machine keeps it, so the setting stops no trial.
//!
//! References:
//! - ADR-1200 D5: OSC 50's request and query, and `allow-font-ops`.
//! - ADR-1201 D4, its note of 2026-11-28: the forms of Try live's trial.
//! - The UI spec's rules on every screen, rules 4 and 5 (docs/design-notes/vtium-config/ui-spec/every-screen.md): one trial whichever program asks, `trial:?` reads its outcome, and allow-font-ops stops no trial.

use vtium_parse::StringEnd;

use super::State;
use super::reply::{Query, osc_end};

/// A font set OSC 50 asked for, with the live trial the request starts or
/// ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontRequest {
    /// The set's name, a family's or a font file's path, as a plain
    /// request names it.
    pub name: String,
    /// What the request does to vtium-config's live trial, `None` for a
    /// plain request.
    pub trial: Option<FontTrial>,
}

/// What an OSC 50 request of vtium-config's Try live does to its trial.
///
/// References:
/// - ADR-1201 D4, its note of 2026-11-28: the forms of the live trial's request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontTrial {
    /// `trial:SIZE:NAME`: starts a trial of the font at `points`, `None`
    /// for the size in use and `Some(0)` for the automatic size.
    Start { points: Option<u32> },
    /// `keep:NAME`: ends the trial, and the font and the size stay.
    Keep,
    /// `back:NAME`: ends the trial and puts back NAME at the size the
    /// console drew before the trial.
    Back,
}

/// How the last trial of a look went, as `trial:?` reports it.
///
/// References:
/// - The UI spec's rules on every screen, rule 5: vtium reports a trial's outcome, kept, reverted or timed out, until the next trial starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrialOutcome {
    /// The trial runs, and waits for a person's key.
    Running,
    /// A person pressed `k`, and the look stays.
    Kept,
    /// A person pressed another key, or the host went back for another
    /// reason, such as the end of the session that asked.
    Reverted,
    /// The countdown ended with no key pressed, and the host went back.
    TimedOut,
    /// The host refused the trial: the look needs a resource that is not
    /// active.
    Inactive,
    /// The host refused the trial: the text is no look it takes.
    Invalid,
    /// The host refused the trial: another trial runs.
    Busy,
}

impl TrialOutcome {
    /// The outcome's word in `trial:?`'s reply.
    pub fn word(self) -> &'static str {
        match self {
            TrialOutcome::Running => "running",
            TrialOutcome::Kept => "kept",
            TrialOutcome::Reverted => "reverted",
            TrialOutcome::TimedOut => "timed-out",
            TrialOutcome::Inactive => "inactive",
            TrialOutcome::Invalid => "invalid",
            TrialOutcome::Busy => "busy",
        }
    }
}

/// The most digits a trial's size has.
const SIZE_DIGITS_MAX: usize = 4;

/// The trial `pt` asks for and the font it names, or `None` where `pt` is
/// no trial's request.
fn trial(pt: &[u8]) -> Option<(FontTrial, &[u8])> {
    if let Some(name) = pt.strip_prefix(b"keep:") {
        return Some((FontTrial::Keep, name));
    }
    if let Some(name) = pt.strip_prefix(b"back:") {
        return Some((FontTrial::Back, name));
    }
    let rest = pt.strip_prefix(b"trial:")?;
    let mut parts = rest.splitn(2, |&b| b == b':');
    let (size, name) = (parts.next()?, parts.next()?);
    if size.len() > SIZE_DIGITS_MAX || !size.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let points = core::str::from_utf8(size).ok().and_then(|s| s.parse().ok());
    Some((FontTrial::Start { points }, name))
}

/// Whether `pt` names a font a request can take: a set, a family or a
/// font file's path.
fn is_font(pt: &[u8]) -> bool {
    is_set_name(pt) || core::str::from_utf8(pt).is_ok_and(is_family) || is_font_path(pt)
}

/// The longest name a frit takes (ADR-1200 D1).
const NAME_MAX: usize = 64;

/// The longest font file path OSC 50 takes, in bytes. It is 4095, the
/// longest path the kernel opens: the kernel's `PATH_MAX` is 4096 bytes,
/// and it counts the zero byte that ends the path.
const PATH_MAX: usize = 4095;

/// The longest outline family's name OSC 50 takes, in bytes. It is far
/// above the longest family name a font in common use carries, and it
/// keeps the query's reply short.
const FAMILY_MAX: usize = 128;

/// Whether `pt` can be a font file's path, which the host checks before it
/// takes the font: UTF-8 text of at most [`PATH_MAX`] bytes that holds
/// `/`. The parser gives each byte of the string that is not UTF-8 as
/// U+FFFD, so a `pt` holding U+FFFD came from bytes that were not UTF-8,
/// and no font file has that name. A relative path passes here, so the
/// host can say why it refuses one.
///
/// References:
/// - ADR-1200 D5, "A qualifying font": the host's checks of a path.
pub(super) fn is_font_path(pt: &[u8]) -> bool {
    pt.len() <= PATH_MAX
        && pt.contains(&b'/')
        && core::str::from_utf8(pt).is_ok_and(|text| !text.contains('\u{fffd}'))
}

/// Whether `name` is a font file's absolute path that the query can
/// report. It is the path in its plain form: it starts with `/`, and each
/// component between slashes is neither empty, `.` nor `..`, so it holds
/// no `//` and does not end in `/`. It also holds no control character
/// and no `#`, and has no whitespace at either end. The host's first
/// check of a path refuses every other path, because the frit reader
/// would cut the line at `#` or trim the spaces and read another file.
/// So every path the query reports is one a switch can take back.
///
/// References:
/// - ADR-1200 D5: every name the query reports is one a switch takes, and
///   "A qualifying font" gives the first check.
pub(super) fn is_reported_path(name: &str) -> bool {
    name.strip_prefix('/')
        .is_some_and(|rest| rest.split('/').all(|part| !matches!(part, "" | "." | "..")))
        && is_font_path(name.as_bytes())
        && !name.chars().any(char::is_control)
        && !name.contains('#')
        && name.trim() == name
}

/// Whether `name` can be an outline font family's name, which the host
/// makes a frit of when the head's configuration gives the family. The
/// name has 1 to [`FAMILY_MAX`] bytes. It starts with a letter or a digit
/// and does not end in a space. Its other characters are letters and
/// digits of any script, the space, and `- _ . + ' &`. The rule leaves out
/// every character that could end the query's reply or confuse a program
/// or a person that reads it: control and format characters such as
/// ESC, DEL and the bidirectional overrides, and `;`. It also leaves out
/// `/`, which makes a path, `#` and `=`, which a frit's line reads as
/// syntax, and every space but U+0020.
///
/// References:
/// - ADR-1200 D5: the query reports a frit made from a family by the
///   family's name, and a switch takes that name back.
pub(super) fn is_family(name: &str) -> bool {
    let word = |c: char| c.is_alphanumeric();
    name.len() <= FAMILY_MAX
        && name.chars().next().is_some_and(word)
        && !name.ends_with(' ')
        && name
            .chars()
            .all(|c| word(c) || matches!(c, ' ' | '-' | '_' | '.' | '+' | '\'' | '&'))
}

/// Whether `name` can name a frit: ADR-1200 D1's characters and length.
pub(super) fn is_set_name(name: &[u8]) -> bool {
    (1..=NAME_MAX).contains(&name.len())
        && name.first() != Some(&b'.')
        && name
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-'))
}

impl State {
    /// OSC 50 from its `Pt`, the string past `50;`.
    pub(super) fn osc_font(&mut self, pt: &[u8], end: StringEnd) {
        // Off, `trial:?` stays as silent as every OSC 50 until the host says
        // how a trial of a look went, so a client that tells a terminal
        // with font operations off by its silence still can.
        if pt == b"trial:?" && (self.host.font_ops || self.host.look_outcome) {
            let reply = format!(
                "\x1b]50;trial:{}{}",
                self.host.font_trial.as_deref().unwrap_or_default(),
                osc_end(end)
            );
            self.reply(Query::FontTrial, reply.as_bytes());
            return;
        }
        if let Some(text) = pt.strip_prefix(b"trial:look:") {
            let look = super::clipboard::decode(text, crate::LOOK_TRIAL_MAX)
                .and_then(|bytes| String::from_utf8(bytes).ok());
            if look.is_some() {
                self.look_trial = look;
                // The input call returns here, so the host takes the
                // request before the next byte, and a `trial:?` that
                // follows reads the trial it started.
                self.pause = true;
            }
            return;
        }
        if !self.host.font_ops {
            return;
        }
        if pt == b"?" {
            let reply = format!(
                "\x1b]50;{}{}",
                self.host.font_name.as_deref().unwrap_or_default(),
                osc_end(end)
            );
            self.reply(Query::Font, reply.as_bytes());
        } else {
            let (trial, name) = match trial(pt) {
                Some((trial, name)) => (Some(trial), name),
                None => (None, pt),
            };
            if !is_font(name) {
                return;
            }
            // Try live's request starts the next trial, so the outcome of
            // the last trial of a look is no longer what `trial:?` reports.
            if trial.is_some() && self.host.look_outcome {
                self.host.font_trial = None;
                self.host.look_outcome = false;
            }
            self.font_request = core::str::from_utf8(name).ok().map(|name| FontRequest {
                name: name.to_owned(),
                trial,
            });
            // The input call returns here, so the host switches before
            // the next byte, and a query that follows names the new font.
            self.pause = true;
        }
    }
}
