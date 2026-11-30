//! The Unicode properties the lookup of a cluster reads: which characters
//! are combining marks, default ignorables or spacing marks, the canonical
//! composition and decomposition that find a cluster's precomposed form,
//! and the sides a joined letter joins its neighbours on. The tables come
//! from the Unicode Character Database through `gen-lookup`
//! ([`super::data`]).
//!
//! References:
//! - ADR-1200 D22: the lookup's steps that read these properties.
//! - ADR-1004 D6: the sides a letter of a joining script joins on.

#[cfg(feature = "bidi")]
use super::Text;
use super::data;

/// The sides a letter of a joining script joins its neighbours on, read in
/// its script's order (ADR-1004 D6): its glyph is keyed with U+200D on
/// each.
#[cfg(feature = "bidi")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Sides {
    pub(super) before: bool,
    pub(super) after: bool,
}

#[cfg(feature = "bidi")]
impl Sides {
    /// `inner`, a letter and its marks, keyed with U+200D on each side.
    pub(super) fn key(self, mut inner: Text) -> Text {
        const ZWJ: char = '\u{200d}';
        if self.before {
            inner.insert(0, ZWJ);
        }
        if self.after {
            inner.push(ZWJ);
        }
        inner
    }

    /// Whether the letter joins neither side.
    pub(super) fn none(self) -> bool {
        !self.before && !self.after
    }
}

/// Whether `c` is a combining mark, drawn over or beside its base. The
/// font helper reads the same table ([`vtium_font::marks`]).
pub(super) fn is_mark(c: char) -> bool {
    vtium_font::marks::is_mark(u32::from(c))
}

/// Whether `c` is a default ignorable, drawn as nothing.
pub(super) fn is_ignorable(c: char) -> bool {
    within(&data::IGNORABLES, c)
}

#[cfg(feature = "bidi")]
/// Whether a part of a cluster may leave `c` out: a combining mark or a
/// default ignorable, which the helper leaves out of a cluster's part when
/// the font draws no glyph for it (ADR-1200 D22 step 3).
pub fn droppable(c: char) -> bool {
    is_mark(c) || is_ignorable(c)
}

fn within(ranges: &[(u32, u32)], c: char) -> bool {
    let c = u32::from(c);
    let i = ranges.partition_point(|&(_, last)| last < c);
    ranges.get(i).is_some_and(|&(first, _)| first <= c)
}

/// `c`'s canonical combining class.
fn class(c: char) -> u8 {
    let c = u32::from(c);
    let i = data::CLASSES.partition_point(|&(_, last, _)| last < c);
    match data::CLASSES.get(i) {
        Some(&(first, _, class)) if first <= c => class,
        _ => 0,
    }
}

const HANGUL_S: u32 = 0xac00;
const HANGUL_L: u32 = 0x1100;
const HANGUL_V: u32 = 0x1161;
const HANGUL_T: u32 = 0x11a7;
const HANGUL_V_COUNT: u32 = 21;
const HANGUL_T_COUNT: u32 = 28;
const HANGUL_S_COUNT: u32 = 19 * HANGUL_V_COUNT * HANGUL_T_COUNT;

/// The primary composite of `a` and `b`, a Hangul syllable by rule.
fn compose(a: char, b: char) -> Option<char> {
    let (a, b) = (u32::from(a), u32::from(b));
    let l = a.wrapping_sub(HANGUL_L);
    let v = b.wrapping_sub(HANGUL_V);
    if l < 19 && v < HANGUL_V_COUNT {
        let lv = l.checked_mul(HANGUL_V_COUNT)?.checked_add(v)?;
        return char::from_u32(HANGUL_S.checked_add(lv.checked_mul(HANGUL_T_COUNT)?)?);
    }
    let s = a.wrapping_sub(HANGUL_S);
    let t = b.wrapping_sub(HANGUL_T);
    if s < HANGUL_S_COUNT && s % HANGUL_T_COUNT == 0 && (1..HANGUL_T_COUNT).contains(&t) {
        return char::from_u32(a.checked_add(t)?);
    }
    let i = data::COMPOSE
        .binary_search_by(|&(x, y, _)| (x, y).cmp(&(a, b)))
        .ok()?;
    data::COMPOSE
        .get(i)
        .and_then(|&(_, _, c)| char::from_u32(c))
}

/// `c`'s full canonical decomposition, `c` itself when it has none: a
/// Hangul syllable by rule, the CJK compatibility ideographs' left out.
pub(super) fn decompose(c: char, out: &mut Vec<char>) {
    let u = u32::from(c);
    let s = u.wrapping_sub(HANGUL_S);
    if s < HANGUL_S_COUNT {
        let lv = s / HANGUL_T_COUNT;
        let parts = [
            HANGUL_L.checked_add(lv / HANGUL_V_COUNT),
            HANGUL_V.checked_add(lv % HANGUL_V_COUNT),
            (s % HANGUL_T_COUNT != 0)
                .then(|| HANGUL_T.checked_add(s % HANGUL_T_COUNT))
                .flatten(),
        ];
        out.extend(parts.into_iter().flatten().filter_map(char::from_u32));
        return;
    }
    match data::DECOMPOSE.binary_search_by_key(&u, |&(cp, _, _)| cp) {
        Ok(i) => {
            for part in data::DECOMPOSE
                .get(i)
                .map(|&(_, a, b)| [a, b])
                .into_iter()
                .flatten()
                .filter(|&p| p != 0)
                .filter_map(char::from_u32)
            {
                decompose(part, out);
            }
        }
        Err(_) => out.push(c),
    }
}

/// The characters `c` decomposes to canonically, `c` among them: a cell
/// whose cluster holds any of them may draw from `c`'s glyph (step 2).
pub fn decomposition(c: char) -> Vec<char> {
    let mut out = vec![c];
    decompose(c, &mut out);
    out.sort_unstable();
    out.dedup();
    out
}

/// The one codepoint `cluster`'s NFC form is, when it is one: the cluster
/// decomposed canonically, each run of marks of a class but 0 put in
/// canonical order, then each composed into the base in turn, as none is
/// left between to block the next.
pub(super) fn precomposed(cluster: &[char]) -> Option<char> {
    if cluster.len() < 2 {
        return None;
    }
    let mut chars = Vec::new();
    for &c in cluster {
        decompose(c, &mut chars);
    }
    let (&base, rest) = chars.split_first()?;
    let mut marks = rest.to_vec();
    for run in marks.split_mut(|&c| class(c) == 0) {
        run.sort_by_key(|&c| class(c));
    }
    marks.into_iter().try_fold(base, compose)
}

/// Whether `c` is a spacing mark (General_Category Mc), and if it is,
/// whether its body stands before its letter.
pub(super) fn spacing_side(c: char) -> Option<bool> {
    let c = u32::from(c);
    let i = data::SPACING.partition_point(|&(_, last, _)| last < c);
    match data::SPACING.get(i) {
        Some(&(first, _, before)) if first <= c => Some(before),
        _ => None,
    }
}
