//! The values of a source's keys that name characters or the font the
//! source needs: the ranges of `cover=` and `check=`, and the four keys
//! `version=`, `check=`, `sha256=` and `url=`, with the sources each one
//! applies to.
//!
//! References:
//! - ADR-1200 D1: `cover=` and its named sets.
//! - ADR-1204 D7: the four keys, their values and the sources each one is
//!   for.

use super::{Cover, Needs, Origin, Version};
use crate::words;

/// The ASCII graphic characters, `cover=ascii`.
const ASCII: Cover = (0x20, 0x7e);
/// Latin-1's beyond ASCII, which `cover=latin-1` adds.
const LATIN_1: Cover = (0xa0, 0xff);

/// A `cover=` value's ranges: `ascii`, `latin-1`, a named set of
/// [`crate::cover`], or `U+XXXX` or `U+XXXX-U+YYYY`.
pub(super) fn cover(value: &str) -> Result<Vec<Cover>, String> {
    match value {
        "ascii" => return Ok(vec![ASCII]),
        "latin-1" => return Ok(vec![ASCII, LATIN_1]),
        _ => {}
    }
    if let Some((_, set)) = crate::cover::SETS.iter().find(|(name, _)| *name == value) {
        return Ok(set.to_vec());
    }
    code_points(value)
        .map(|range| vec![range])
        .ok_or_else(|| words::cover_value_one_ascii_latin_1(value))
}

/// A code point, `U+XXXX`, or a range of them, `U+XXXX-U+YYYY`, with four
/// to six hexadecimal digits each, as `cover=` and `check=` write them;
/// `None` for any other value, and for a range that ends before it starts.
fn code_points(value: &str) -> Option<Cover> {
    let point = |s: &str| {
        let hex = s.strip_prefix("U+")?;
        if !(4..=6).contains(&hex.len()) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(hex, 16)
            .ok()
            .filter(|&c| c <= 0x10_ffff)
    };
    let (a, b) = match value.split_once('-') {
        Some((a, b)) => (point(a)?, point(b)?),
        None => (point(value)?, point(value)?),
    };
    (a <= b).then_some((a, b))
}

/// Why one of the four keys that say which font a source needs does not
/// apply under a source whose origin is `origin`, or `None` when it does.
/// `sha256=` is only for a source that names a file by its path, because
/// only such a file has one hash. `version=` and `check=` are only for a
/// font a person installs: a `builtin:` font is always there, and
/// `vconsole` and `console:` name the system's console font, so the
/// helper never counts one of them missing, and no report could name it.
///
/// References:
/// - ADR-1204 D7: the four keys, and the sources each one is for.
pub(super) fn need_misplaced(origin: &Origin, key: &str) -> Option<&'static str> {
    match key {
        "version" | "check"
            if matches!(
                origin,
                Origin::Builtin(_) | Origin::Vconsole | Origin::Console(_)
            ) =>
        {
            Some(if key == "version" {
                words::VERSION_FONT_YOU_INSTALL_SOURCE_ABOVE
            } else {
                words::CHECK_FONT_YOU_INSTALL_SOURCE_ABOVE
            })
        }
        "sha256"
            if !matches!(
                origin,
                Origin::File(_) | Origin::Bdf(_) | Origin::Hex(_) | Origin::Outline(_)
            ) =>
        {
            Some(words::SHA256_SOURCE_NAMED_PATH_FILE_BDF)
        }
        _ => None,
    }
}

/// Reads one of the four keys that say which font a source needs into
/// `needs`, for a source that [`need_misplaced`] has found the key
/// applies to. `check=` may come
/// several times, and its ranges join; each other key comes once for a
/// source.
///
/// References:
/// - ADR-1204 D7: the four keys and their values.
pub(super) fn need(needs: &mut Needs, key: &str, value: &str) -> Result<(), String> {
    let twice = || words::key_appears_twice_one_source(key);
    match key {
        "version" => {
            if needs.version.is_some() {
                return Err(twice());
            }
            needs.version = Some(
                Version::parse(value)
                    .ok_or_else(|| words::version_value_version_write_version_numb(value))?,
            );
        }
        "check" => {
            let range = code_points(value).ok_or_else(|| words::check_value_one_u_xxxx_u(value))?;
            needs.check = merged([std::mem::take(&mut needs.check), vec![range]].concat());
        }
        "sha256" => {
            if needs.sha256.is_some() {
                return Err(twice());
            }
            if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(words::SHA256_TAKES_FILE_SHA_256_64.to_owned());
            }
            needs.sha256 = Some(value.to_ascii_lowercase());
        }
        _ => {
            if needs.url.is_some() {
                return Err(twice());
            }
            let rest = value
                .strip_prefix("https://")
                .or_else(|| value.strip_prefix("http://"));
            if !rest.is_some_and(|r| !r.is_empty() && !r.contains(char::is_whitespace)) {
                return Err(words::url_value_web_address_give_font(value));
            }
            needs.url = Some(value.to_owned());
        }
    }
    Ok(())
}

/// `ranges` sorted, with those that overlap or touch merged.
pub(super) fn merged(mut ranges: Vec<Cover>) -> Vec<Cover> {
    ranges.sort_unstable();
    let mut out: Vec<Cover> = Vec::with_capacity(ranges.len());
    for (a, b) in ranges {
        match out.last_mut() {
            Some((_, end)) if a <= end.saturating_add(1) => *end = (*end).max(b),
            _ => out.push((a, b)),
        }
    }
    out
}
