//! The start set: the glyphs a renderer makes once its display shows its
//! first frame, before any program asks for them, so that a full-screen
//! program started later, such as `vtium-config tui`, finds the glyphs of
//! its frames and boxes already in the cache.
//!
//! A glyph drawn from the font for the first time costs more than the
//! cached glyph does: the font draws it, or its sprite, and the cache packs
//! it to 1 bit a pixel. A TUI's first screen shows box drawing, block
//! elements, arrows, geometric shapes and bold text that the shell before
//! it never showed, so its first frame drew a hundred or more glyphs from
//! the font. The renderer makes the set a few glyphs at a time while its
//! display has nothing to draw ([`crate::Renderer::make_start_glyphs`]), so
//! the set costs the console's first frame nothing.
//!
//! The set is a list of code point ranges, not a table, so it adds almost
//! nothing to the binary. Each range is drawn in the regular style, and
//! the ranges a TUI draws in bold in the bold style too.

use vtium_font::{Script, Style, Variant};

/// The ranges drawn in the regular style: printable ASCII with the space,
/// whose glyph a cell with a line or a background of its own draws, the
/// printable part of Latin-1, general punctuation (dashes, quotes, the ellipsis, the
/// bullet, the single guillemets), arrows, box drawing with the block
/// elements and the geometric shapes, and the check marks and crosses.
const REGULAR: [(u32, u32); 6] = [
    (0x20, 0x7e),
    (0xa1, 0xff),
    (0x2010, 0x205e),
    (0x2190, 0x21ff),
    (0x2500, 0x25ff),
    (0x2713, 0x2717),
];

/// The ranges drawn in the bold style too: printable ASCII with the space,
/// arrows, and
/// box drawing with the block elements and the geometric shapes, which a
/// TUI's highlighted card and heavy frames draw in bold.
const BOLD: [(u32, u32); 3] = [(0x20, 0x7e), (0x2190, 0x21ff), (0x2500, 0x25ff)];

/// How many places the set has: each code point of [`REGULAR`], then each
/// of [`BOLD`]. Some places hold no character, or one that is not one
/// cell wide, and the renderer passes over them.
pub(crate) fn len() -> usize {
    REGULAR.iter().chain(&BOLD).map(|&(a, b)| span(a, b)).sum()
}

/// The code points from `a` to `b`, both included.
fn span(a: u32, b: u32) -> usize {
    usize::try_from(b.saturating_sub(a)).map_or(0, |n| n.saturating_add(1))
}

/// The character and the variant at place `i` of the set: `None` past its
/// end, and for a place whose code point is no character or is not drawn
/// in one cell.
pub(crate) fn at(i: usize) -> Option<(char, Variant)> {
    let mut i = i;
    for (ranges, bold) in [(&REGULAR[..], false), (&BOLD[..], true)] {
        for &(a, b) in ranges {
            let n = span(a, b);
            if i < n {
                let c = char::from_u32(a.saturating_add(u32::try_from(i).ok()?))?;
                if vtium_term::cluster_width(&[c]) != 1 {
                    return None;
                }
                let variant = Variant {
                    style: Style {
                        bold,
                        italic: false,
                    },
                    script: Script::Baseline,
                };
                return Some((c, variant));
            }
            i = i.saturating_sub(n);
        }
    }
    None
}

/// Whether the set holds `c` in some style: an arrival of `c` asks for
/// the set to be walked again.
pub(crate) fn holds(c: char) -> bool {
    let c = u32::from(c);
    REGULAR.iter().any(|&(a, b)| (a..=b).contains(&c))
}

/// Where a renderer is in making the set: the next place to make, or
/// done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Progress {
    next: usize,
}

impl Progress {
    /// Whether places remain to make.
    pub(crate) fn owed(self) -> bool {
        self.next < len()
    }

    /// The next place to make, and moves past it.
    pub(crate) fn step(&mut self) -> usize {
        let i = self.next;
        self.next = self.next.saturating_add(1);
        i
    }

    /// Ends the set where it is: the cache has no more room for it.
    pub(crate) fn end(&mut self) {
        self.next = len();
    }

    /// Starts over: an arrival replaced glyphs of the set, which the next
    /// walk makes again. The glyphs still cached are passed over.
    pub(crate) fn again(&mut self) {
        self.next = 0;
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    #[test]
    fn each_place_is_one_character_of_the_ranges_in_order() {
        assert_eq!(at(0), Some((' ', Variant::default())));
        let first_bold = REGULAR.iter().map(|&(a, b)| span(a, b)).sum::<usize>();
        let (c, v) = at(first_bold).unwrap();
        assert_eq!(c, ' ');
        assert!(v.style.bold);
        assert_eq!(at(len()), None);
        // every box-drawing character is in the set, regular and bold
        let all: Vec<(char, Variant)> = (0..len()).filter_map(at).collect();
        for c in '\u{2500}'..='\u{259f}' {
            assert!(all.contains(&(c, Variant::default())), "{c}");
            assert!(all.iter().any(|&(d, v)| d == c && v.style.bold), "{c}");
        }
        assert!(holds('\u{2502}') && holds('…') && !holds('中'));
    }
}
