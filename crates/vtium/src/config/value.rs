//! A key's value from its text, checked against the key's bound.

use std::ffi::OsString;

use vtium_render::DecoColor;
use vtium_term::Rgb;

use super::keys::{self, Key, Kind, TEXT_MAX};
use super::{ModeSpec, Origin, Problem, Reports, Value};

/// The key's default as a value; `None` when it has none.
pub(super) fn default(key: &Key) -> Option<Value> {
    match key.default {
        keys::Default::Switch(b) => Some(Value::Switch(b)),
        keys::Default::Number(n) => Some(Value::Number(n)),
        keys::Default::Text(t) => match key.kind {
            Kind::KeyBinding => crate::grab::parse(t).ok().map(Value::Chords),
            Kind::DecoColor => parse_deco_color(t).ok().map(Value::DecoColor),
            Kind::Size { max } => parse_size(t, max).ok().map(|(w, h)| Value::Size(w, h)),
            _ => Some(Value::Text(t.to_owned())),
        },
        keys::Default::Command(c) => Some(Value::Command(c.iter().map(OsString::from).collect())),
        keys::Default::Rgb(c) => Some(Value::Rgb(c)),
        keys::Default::Unset => None,
    }
}

/// The key a name sets, and whether it is a switch's `no-` form.
pub(super) fn lookup(name: &str) -> Option<(&'static Key, bool)> {
    if let Some(key) = keys::find(name) {
        return Some((key, false));
    }
    let key = keys::find(name.strip_prefix("no-")?)?;
    (key.kind == Kind::Switch).then_some((key, true))
}

/// Why vtium refuses a top-level `vtlook` that is not a vtlook's name.
///
/// References:
/// - ADR-1304 D5: a vtlook's name, and the top level's `vtlook`.
const VTLOOK_NAME: &str =
    "a vtlook's name is 1 to 64 of the characters A-Z a-z 0-9 . _ + -, with no path";

/// Text holds at most [`TEXT_MAX`] bytes and no control character.
fn text_ok(key: &'static Key, text: &str, origin: &Origin, reports: &mut Reports) -> bool {
    if text.len() > TEXT_MAX {
        reports.push(origin.clone(), Problem::TooLong(key.name));
        false
    } else if text.chars().any(char::is_control) {
        reports.push(origin.clone(), Problem::ControlCharacter(key.name));
        false
    } else {
        true
    }
}

/// The value `text` gives a number, text or choice key; `None`, reported,
/// when it gives none.
pub(super) fn parse(
    key: &'static Key,
    text: &str,
    origin: &Origin,
    reports: &mut Reports,
) -> Option<Value> {
    match key.kind {
        Kind::Number { words, .. } if words.contains(&text) => Some(Value::Text(text.to_owned())),
        Kind::Number { min, max, unit, .. } => {
            // A byte count may end in K, M or G, powers of 1024.
            let suffixed = |s: [char; 2], scale| {
                text.strip_suffix(s)
                    .filter(|_| unit == "bytes")
                    .map(|d| (d, scale))
            };
            let (digits, scale) = suffixed(['K', 'k'], 1 << 10)
                .or_else(|| suffixed(['M', 'm'], 1 << 20))
                .or_else(|| suffixed(['G', 'g'], 1 << 30))
                .unwrap_or((text, 1));
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                let value = text.to_owned();
                reports.push(
                    origin.clone(),
                    Problem::NotANumber {
                        key: key.name,
                        value,
                    },
                );
                return None;
            }
            // All digits: too large to parse is past any bound.
            let n = digits
                .parse::<u64>()
                .unwrap_or(u64::MAX)
                .saturating_mul(scale);
            // `sb-memory` is also at most what this machine allows.
            let max = if key.name == keys::SB_MEMORY.name {
                max.min(super::budget::sb_memory_cap())
            } else {
                max
            };
            let used = n.clamp(min, max);
            if used != n {
                let value = text.to_owned();
                reports.push(
                    origin.clone(),
                    Problem::Clamped {
                        key: key.name,
                        value,
                        used,
                    },
                );
            }
            Some(Value::Number(used))
        }
        Kind::Choice(choices) => {
            if choices.contains(&text) {
                Some(Value::Text(text.to_owned()))
            } else {
                let value = text.to_owned();
                reports.push(
                    origin.clone(),
                    Problem::NotAChoice {
                        key: key.name,
                        value,
                    },
                );
                None
            }
        }
        // A name becomes a file's name in a folder vtium reads, so a value
        // that is not one of the key's words follows the rule for a head's
        // name and never holds a path. Whether the file exists is for its
        // reader to say.
        Kind::Name(words) => {
            if !text_ok(key, text, origin, reports) {
                return None;
            }
            if keys::name(words, text) {
                return Some(Value::Text(text.to_owned()));
            }
            reports.push(
                origin.clone(),
                Problem::BadValue {
                    key: key.name,
                    value: text.to_owned(),
                    why: keys::NOT_A_NAME,
                },
            );
            None
        }
        Kind::Text => {
            if !text_ok(key, text, origin, reports) {
                return None;
            }
            // A vtlook's name becomes a file name in the looks folder, so
            // it follows the rule for a head's name and never holds a path.
            if key.name == keys::VTLOOK.name && !vtium_settings::vtlook::named(text) {
                reports.push(
                    origin.clone(),
                    Problem::BadValue {
                        key: key.name,
                        value: text.to_owned(),
                        why: VTLOOK_NAME,
                    },
                );
                return None;
            }
            Some(Value::Text(text.to_owned()))
        }
        Kind::Path => {
            if !text_ok(key, text, origin, reports) {
                return None;
            }
            if keys::absolute(text) {
                return Some(Value::Text(text.to_owned()));
            }
            let value = text.to_owned();
            reports.push(
                origin.clone(),
                Problem::BadValue {
                    key: key.name,
                    value,
                    why: keys::NOT_ABSOLUTE,
                },
            );
            None
        }
        Kind::Paths => {
            if !text_ok(key, text, origin, reports) {
                return None;
            }
            // each folder that is no absolute path is reported and left out
            let mut kept = Vec::new();
            for folder in text.split(':') {
                if keys::absolute(folder) {
                    kept.push(folder);
                } else {
                    reports.push(
                        origin.clone(),
                        Problem::BadValue {
                            key: key.name,
                            value: folder.to_owned(),
                            why: keys::NOT_ABSOLUTE,
                        },
                    );
                }
            }
            (!kept.is_empty()).then(|| Value::Text(kept.join(":")))
        }
        Kind::Command => {
            if !text_ok(key, text, origin, reports) {
                return None;
            }
            match split_command(text) {
                Ok(words) => Some(Value::Command(
                    words.into_iter().map(OsString::from).collect(),
                )),
                Err(why) => {
                    reports.push(origin.clone(), Problem::BadCommand { key: key.name, why });
                    None
                }
            }
        }
        Kind::Rgb => match parse_rgb(text) {
            Ok(c) => Some(Value::Rgb(c)),
            Err(why) => {
                let value = text.to_owned();
                reports.push(
                    origin.clone(),
                    Problem::BadValue {
                        key: key.name,
                        value,
                        why,
                    },
                );
                None
            }
        },
        Kind::Mode => match parse_mode(text) {
            Ok(m) => Some(Value::Modes(vec![m])),
            Err(why) => {
                let value = text.to_owned();
                reports.push(
                    origin.clone(),
                    Problem::BadValue {
                        key: key.name,
                        value,
                        why,
                    },
                );
                None
            }
        },
        Kind::KeyBinding => {
            if !text_ok(key, text, origin, reports) {
                return None;
            }
            match crate::grab::parse(text) {
                Ok(chords) => Some(Value::Chords(chords)),
                Err(why) => {
                    let value = text.to_owned();
                    reports.push(
                        origin.clone(),
                        Problem::BadValue {
                            key: key.name,
                            value,
                            why,
                        },
                    );
                    None
                }
            }
        }
        Kind::Cell => match keys::parse_cell(text) {
            Some((w, h)) => Some(Value::Size(w, h)),
            None => {
                let value = text.to_owned();
                let why =
                    "a character cell is WIDTHxHEIGHT in pixels, as in a font set's cell= line";
                reports.push(
                    origin.clone(),
                    Problem::BadValue {
                        key: key.name,
                        value,
                        why,
                    },
                );
                None
            }
        },
        Kind::Size { max } => match parse_size(text, max) {
            Ok((w, h)) => Some(Value::Size(w, h)),
            Err(why) => {
                let value = text.to_owned();
                reports.push(
                    origin.clone(),
                    Problem::BadValue {
                        key: key.name,
                        value,
                        why,
                    },
                );
                None
            }
        },
        Kind::Char => {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if !c.is_control() && !c.is_whitespace() => {
                    Some(Value::Text(text.to_owned()))
                }
                _ => {
                    let value = text.to_owned();
                    reports.push(
                        origin.clone(),
                        Problem::BadValue {
                            key: key.name,
                            value,
                            why: "give one character that is not a control character or a space",
                        },
                    );
                    None
                }
            }
        }
        Kind::DecoColor => match parse_deco_color(text) {
            Ok(c) => Some(Value::DecoColor(c)),
            Err(why) => {
                let value = text.to_owned();
                reports.push(
                    origin.clone(),
                    Problem::BadValue {
                        key: key.name,
                        value,
                        why,
                    },
                );
                None
            }
        },
        Kind::Switch => {
            reports.push(origin.clone(), Problem::TakesNoValue(key.name));
            None
        }
    }
}

/// A color, `r,g,b`, each a whole number from 0 to 255.
pub(super) fn parse_rgb(text: &str) -> Result<[u8; 3], &'static str> {
    let mut out = [0_u8; 3];
    let mut parts = text.split(',');
    for slot in &mut out {
        let part = parts.next().ok_or("a color is three values, r,g,b")?.trim();
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return Err("each value must be a whole number");
        }
        *slot = part.parse().map_err(|_| "each value must be 255 or less")?;
    }
    if parts.next().is_some() {
        return Err("a color is three values, r,g,b");
    }
    Ok(out)
}

/// A decoration color: `fg`, a palette index of one to three decimal
/// digits from 0 to 255, a leading 0 not octal, or `#rrggbb`.
pub(super) fn parse_deco_color(text: &str) -> Result<DecoColor, &'static str> {
    const WHY: &str = "use fg, a palette number from 0 to 255, or #rrggbb";
    if text == "fg" {
        return Ok(DecoColor::Foreground);
    }
    if let Some(hex) = text.strip_prefix('#') {
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(WHY);
        }
        let v = u32::from_str_radix(hex, 16).map_err(|_| WHY)?;
        let [_, r, g, b] = v.to_be_bytes();
        return Ok(DecoColor::Rgb(Rgb::new(r, g, b)));
    }
    if text.is_empty() || text.len() > 3 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(WHY);
    }
    text.parse::<u8>().map(DecoColor::Indexed).map_err(|_| WHY)
}

/// The most bytes of a card's or a connector's name in a mode line.
const MODE_NAME_MAX: usize = 63;

/// A size, `WxH`, each side a whole number from 1 to `max`.
fn parse_size(text: &str, max: u32) -> Result<(u32, u32), &'static str> {
    let side = |s: &str| {
        s.parse::<u32>()
            .ok()
            .filter(|n| (1..=max).contains(n) && s.bytes().all(|b| b.is_ascii_digit()))
    };
    text.split_once('x')
        .and_then(|(w, h)| Some((side(w)?, side(h)?)))
        .ok_or("a size is WxH, each side a whole number from 1 up to the limit")
}

/// A mode line, `[GPU][CONNECTOR]WxH[@RATE]`.
pub(super) fn parse_mode(text: &str) -> Result<ModeSpec, &'static str> {
    let name = |s: &str| -> Result<Option<String>, &'static str> {
        if s.is_empty() {
            Err("the connector name in brackets is empty")
        } else if s.len() > MODE_NAME_MAX {
            Err("the connector name is longer than 63 bytes")
        } else {
            Ok(Some(s.to_owned()))
        }
    };
    let (gpu, connector, dims) = match text.split_once('[') {
        Some((gpu, rest)) => {
            let (connector, dims) = rest.split_once(']').ok_or("a '[' has no ']'")?;
            let gpu = if gpu.is_empty() { None } else { name(gpu)? };
            (gpu, name(connector)?, dims)
        }
        None => (None, None, text),
    };
    let side = |s: &str| -> Result<u32, &'static str> {
        match s.parse::<u32>() {
            Ok(n) if (1..=65_535).contains(&n) && s.bytes().all(|b| b.is_ascii_digit()) => Ok(n),
            _ => Err("a resolution is WxH, each from 1 to 65535"),
        }
    };
    let (size, rate) = match dims.split_once('@') {
        Some((size, rate)) => {
            let rate = rate
                .parse::<u32>()
                .ok()
                .filter(|_| rate.bytes().all(|b| b.is_ascii_digit()))
                .ok_or("a refresh rate is a whole number of Hz")?;
            (size, (rate > 0).then_some(rate))
        }
        None => (dims, None),
    };
    let (w, h) = size
        .split_once('x')
        .ok_or("a resolution is WxH, each from 1 to 65535")?;
    Ok(ModeSpec {
        gpu,
        connector,
        width: side(w)?,
        height: side(h)?,
        rate,
    })
}

/// A command line split into words as a `kmscon` configuration file's
/// `login` key is:
/// spaces and tabs separate words; single quotes keep everything up to the
/// next one; double quotes keep everything up to the next one but a
/// backslash before `"` or `\`; outside quotes a backslash keeps the next
/// character. Nothing is expanded.
pub(super) fn split_command(text: &str) -> Result<Vec<String>, &'static str> {
    #[derive(PartialEq)]
    enum Quote {
        None,
        Single,
        Double,
    }
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut quote = Quote::None;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (&quote, c) {
            (Quote::None, ' ' | '\t') => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            (Quote::None, '\'') => quote = Quote::Single,
            (Quote::None, '"') => quote = Quote::Double,
            (Quote::None, '\\') => {
                word.push(chars.next().ok_or("the command ends with a backslash")?);
                in_word = true;
            }
            (Quote::Single, '\'') | (Quote::Double, '"') => quote = Quote::None,
            (Quote::Double, '\\') => match chars.peek() {
                Some(&next @ ('"' | '\\')) => {
                    word.push(next);
                    in_word = true;
                    chars.next();
                }
                _ => {
                    word.push('\\');
                    in_word = true;
                }
            },
            (_, c) => {
                word.push(c);
                in_word = true;
            }
        }
    }
    if quote != Quote::None {
        return Err("a quote is not closed");
    }
    if in_word {
        words.push(word);
    }
    if words.is_empty() {
        return Err("no command");
    }
    Ok(words)
}
