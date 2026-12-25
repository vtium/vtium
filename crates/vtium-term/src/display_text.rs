//! Names and other text that a tool shows on a terminal. A control can
//! move the cursor and a direction override can disguise a file name.
//! Keep these rules separate from the width of a character on the screen.
//!
//! References:
//! - ADR-1401 D12: the names that `vtium status` reads from a state file.

/// Replace each control or format character with `?`, keeping the joiners
/// in words and emoji sequences.
pub fn printable(text: &str) -> String {
    text.chars()
        .map(|c| if is_printable(c) { c } else { '?' })
        .collect()
}

/// Whether [`printable`] leaves `c` unchanged. A writer that must preserve
/// the original text can escape the other characters instead.
pub fn is_printable(c: char) -> bool {
    !c.is_control() && !format(c)
}

/// The format characters, Unicode's general category Cf, as of Unicode
/// 16.0, each range from its first to its last code point. They include
/// the direction marks, embeddings, overrides and isolates, which make a
/// terminal draw the text around them in another order. The table holds
/// numbers, not characters: vtium-font's scan of vtium's own text reads
/// each character literal as text vtium may draw, and vtium never draws
/// these.
const FORMAT: [(u32, u32); 21] = [
    (0x00ad, 0x00ad),
    (0x0600, 0x0605),
    (0x061c, 0x061c),
    (0x06dd, 0x06dd),
    (0x070f, 0x070f),
    (0x0890, 0x0891),
    (0x08e2, 0x08e2),
    (0x180e, 0x180e),
    (0x200b, 0x200f),
    (0x202a, 0x202e),
    (0x2060, 0x2064),
    (0x2066, 0x206f),
    (0xfeff, 0xfeff),
    (0xfff9, 0xfffb),
    (0x110bd, 0x110bd),
    (0x110cd, 0x110cd),
    (0x13430, 0x1343f),
    (0x1bca0, 0x1bca3),
    (0x1d173, 0x1d17a),
    (0xe0001, 0xe0001),
    (0xe0020, 0xe007f),
];

/// Whether `c` is a format character that [`printable`] shows as `?`. The
/// zero-width joiner and non-joiner stay: they join or part the
/// characters on either side, as in an emoji sequence or a Persian word,
/// and change no order. No ASCII character is one, so most text costs
/// one comparison a character.
fn format(c: char) -> bool {
    let c = u32::from(c);
    c >= 0x80
        && !matches!(c, 0x200c | 0x200d)
        && FORMAT.iter().any(|(from, to)| (*from..=*to).contains(&c))
}

#[cfg(test)]
mod tests {
    use super::printable;

    #[test]
    fn a_name_keeps_wide_text_and_joiners_but_loses_controls_and_direction_changes() {
        let name = "键盘\u{1f469}\u{200d}\u{1f4bb}a\u{200c}b";
        let label = format!("\x1b[2J{name}\u{9b}\u{202e}exe\u{2069}\n");
        assert_eq!(printable(&label), format!("?[2J{name}??exe??"));
    }
}
