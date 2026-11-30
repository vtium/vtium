//! The word a misspelt value most likely means, so that an error about the
//! value can ask "did you mean open?".
//!
//! A value is near a word when at most [`NEAR_MAX`] edits turn the one into
//! the other, letter case aside. An edit inserts, deletes or replaces one
//! character, or swaps two characters side by side, so `opne` is one edit
//! from `open` and `closd` one from `closed`. A suggestion names a word
//! only when exactly one word is nearest: where two words are as near as
//! each other, the value could mean either, and the error names neither.

/// The most edits a value may be from a word and still suggest it. Two
/// catches a swapped pair and a dropped letter together, as in `opn` or
/// `clsoed`, and stays short of turning a short unrelated word into a
/// policy word.
pub(crate) const NEAR_MAX: usize = 2;

/// The one word of `words` nearest to `value`, at most [`NEAR_MAX`] edits
/// away with letter case ignored; `None` when no word is that near, or
/// when two words are equally nearest.
pub(crate) fn nearest(value: &str, words: &[&'static str]) -> Option<&'static str> {
    let value: Vec<char> = value.to_lowercase().chars().collect();
    let mut best: Option<(usize, &'static str)> = None;
    let mut tied = false;
    for &word in words {
        let word_chars: Vec<char> = word.to_lowercase().chars().collect();
        let Some(d) = edits(&value, &word_chars) else {
            continue;
        };
        match best {
            Some((b, _)) if d > b => {}
            Some((b, _)) if d == b => tied = true,
            _ => {
                best = Some((d, word));
                tied = false;
            }
        }
    }
    best.filter(|_| !tied).map(|(_, word)| word)
}

/// How many edits turn `a` into `b`, an edit being an insertion, a
/// deletion, a replacement or a swap of two neighbours, when that is at
/// most [`NEAR_MAX`]; `None` when it is more. Values whose lengths differ
/// by more than [`NEAR_MAX`] are never near, which bounds the work for a
/// long value before any row is counted.
fn edits(a: &[char], b: &[char]) -> Option<usize> {
    if a.len().abs_diff(b.len()) > NEAR_MAX {
        return None;
    }
    // Each row holds, for each length j of b's start, the edits between
    // that start and a's start of one length: `above` for a's first i
    // characters, `before` for its first i - 1, which a swap reaches back
    // to. Missing cells and sums saturate, since vtium.conf may hold any
    // value and nothing in it may panic the console.
    let mut before: Vec<usize> = Vec::new();
    let mut above: Vec<usize> = (0..=b.len()).collect();
    for (i, &ca) in a.iter().enumerate() {
        let mut row = Vec::with_capacity(above.len());
        row.push(i.saturating_add(1));
        for (j, &cb) in b.iter().enumerate() {
            let cell = |r: &[usize], at: Option<usize>| {
                at.and_then(|at| r.get(at)).copied().unwrap_or(usize::MAX)
            };
            let replace = cell(&above, Some(j)).saturating_add(usize::from(ca != cb));
            let delete = cell(&above, j.checked_add(1)).saturating_add(1);
            let insert = cell(&row, Some(j)).saturating_add(1);
            let mut d = replace.min(delete).min(insert);
            let back = |s: &[char], at: usize| at.checked_sub(1).and_then(|p| s.get(p)).copied();
            if back(a, i) == Some(cb) && back(b, j) == Some(ca) {
                d = d.min(cell(&before, j.checked_sub(1)).saturating_add(1));
            }
            row.push(d);
        }
        before = std::mem::replace(&mut above, row);
    }
    above.last().copied().filter(|&d| d <= NEAR_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const POLICY: [&str; 2] = ["open", "closed"];

    #[test]
    fn a_swap_a_dropped_letter_or_a_case_change_is_near_its_word() {
        for (value, word) in [
            ("opne", "open"),
            ("closd", "closed"),
            ("opn", "open"),
            ("clsoed", "closed"),
            ("Open", "open"),
            ("CLOSED", "closed"),
            ("opened", "open"),
            // two swaps, which take four edits without the swap
            ("lcosde", "closed"),
        ] {
            assert_eq!(nearest(value, &POLICY), Some(word), "{value}");
        }
    }

    #[test]
    fn a_value_far_from_every_word_suggests_nothing() {
        for value in [
            "maybe",
            "",
            "yes",
            "open closed",
            "o",
            "x".repeat(200).as_str(),
        ] {
            assert_eq!(nearest(value, &POLICY), None, "{value:?}");
        }
    }

    #[test]
    fn two_words_as_near_as_each_other_suggest_neither() {
        assert_eq!(nearest("cat", &["bat", "hat"]), None);
        assert_eq!(nearest("cat", &["bat", "hut"]), Some("bat"));
    }
}
