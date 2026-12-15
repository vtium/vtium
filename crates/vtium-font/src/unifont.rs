//! [`Unifont`]: GNU Unifont, 8x16 and 16x16 glyphs for every codepoint it
//! covers, for the tests and the tools, with the `test-unifont` feature.
//! vtium itself compiles no Unifont in: the console draws its built-in
//! font ([`crate::set::own`]) and the installed `unifont` layer.
//!
//! The glyphs come from `data/unifont.hex` (GNU Unifont 17.0.03, the
//! unifont-all build, under the SIL Open Font License 1.1 in
//! `data/OFL-1.1.txt`), read from vtium-font's source folder the first
//! time a glyph is asked for and packed in memory into a vitrified set,
//! named `unifont`: one 1-bit strike of 8x16 cells, its chunks stored raw.
//! The file is trusted, checked into the repository, so a malformed line
//! leaves the set out, and every glyph with it, which the tests hold
//! against.
//!
//! The drawing was ported from kmscon's `font_unifont.c`, whose notice,
//! under the MIT licence whose text is in COPYING, is:
//!
//! Copyright (c) 2012 Ted Kotz <ted@kotz.us>
//! Copyright (c) 2012-2013 David Herrmann <dh.herrmann@googlemail.com>
//!
//! References:
//! - ADR-1204 D1: GNU Unifont leaves the binary, and the file stays in
//!   the tree only for the tests and the tools that read it.

use std::sync::OnceLock;

use crate::bounds::CELL_SIDE_MAX;
use crate::face::{Cell, Decorations, Face, Style, Width};
use crate::glyph::Glyph;
use crate::policy::{RangeCoverage, SpritePolicy};
use crate::script::Origin;
use crate::set::Set;
use crate::set::format::{FORMAT_BITS, MAJOR, MINOR, SOURCE_SPRITES};
use crate::set::write::{RawSet, RawStrike, encode};
use crate::sprite::Range;

/// The set's one cell.
const CELL: Cell = Cell {
    width: 8,
    height: 16,
};

/// Where GNU Unifont's hex file is: in vtium-font's source folder.
const HEX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/data/unifont.hex");

/// The unifont set, read and packed the first time it is asked for.
fn set() -> Option<&'static Set> {
    static SET: OnceLock<Option<Set>> = OnceLock::new();
    SET.get_or_init(|| pack(&std::fs::read(HEX).ok()?)).as_ref()
}

/// The set the hex file `hex` holds, in the `codepoint:bits` form
/// unifont's tools write; `None` for a malformed line.
fn pack(hex: &[u8]) -> Option<Set> {
    let sha = crate::sha256::hex(&crate::sha256::Sha256::digest(hex));
    let text = std::str::from_utf8(hex).ok()?;
    // a narrow glyph's hex digits: two a byte, a byte for each of its 16
    // rows, and a wide glyph's twice as many
    let narrow = 32;
    let mut glyphs = Vec::new();
    let mut map = Vec::new();
    for line in text.lines() {
        let (cp, bits) = line.split_once(':')?;
        let cp = u32::from_str_radix(cp, 16).ok()?;
        let wide = match bits.len() {
            len if len == narrow => false,
            64 => true,
            _ => return None,
        };
        let glyph = (0..bits.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(bits.get(i..i.checked_add(2)?)?, 16).ok())
            .collect::<Option<Vec<u8>>>()?;
        map.push((cp, u32::try_from(glyphs.len()).ok()?));
        glyphs.push((wide, glyph));
    }
    // the lines vtium-font gives a 16-pixel face with no metrics of its
    // own (Decorations::for_height); Unifont's glyphs stand on row 14
    let strike = RawStrike {
        style: 0,
        format: FORMAT_BITS,
        script: 0,
        cell_width: 8,
        cell_height: 16,
        baseline: 14,
        underline: 15,
        underline_thickness: 1,
        strike: 8,
        strike_thickness: 1,
        overline: 0,
        compress: false,
        glyphs,
        map,
        clusters: Vec::new(),
        inks: Vec::new(),
    };
    let meta = [
        ("name", "unifont".to_owned()),
        ("format", format!("{MAJOR}.{MINOR}")),
        ("tool", format!("vtium-font {}", env!("CARGO_PKG_VERSION"))), // not on screen: the tool field of the built-in font set's META
        ("source", "GNU Unifont 17.0.03, unifont-all".to_owned()), // not on screen: the source field of the built-in font set's META
        ("source-sha256", sha),
        ("source-format", "unifont-hex".to_owned()),
        ("license", "OFL-1.1".to_owned()),
    ];
    let set = RawSet {
        meta: meta.map(|(k, v)| (k.to_owned(), v)).into(),
        // the sprites for every range, though unifont covers all six: the
        // sprites line up exactly at every cell size, and the baselines show
        // that look
        policy: [SOURCE_SPRITES; 6],
        strikes: vec![strike],
    };
    Set::from_bytes(encode(&set).ok()?).ok()
}

/// GNU Unifont, drawn at a whole multiple of 8x16.
#[derive(Clone, Copy, Debug)]
pub struct Unifont {
    scale: u32,
}

impl Default for Unifont {
    fn default() -> Unifont {
        Unifont { scale: 1 }
    }
}

impl Unifont {
    /// The font scaled by the largest whole factor of 16 that fits
    /// `height`, at least 1, as far as keeps a wide glyph's cell inside
    /// [`CELL_SIDE_MAX`].
    pub fn new(height: u32) -> Unifont {
        let mut font = Unifont::default();
        font.set_height(height);
        font
    }

    /// Rescales the font as [`Unifont::new`] does.
    pub fn set_height(&mut self, height: u32) {
        self.scale = (height / 16).clamp(1, CELL_SIDE_MAX / 16);
    }

    /// The factor glyphs are drawn at.
    pub fn scale(&self) -> u32 {
        self.scale
    }

    /// The glyph for `c` at its own width, 1 cell or 2, bold widening each
    /// byte of a row by a pixel to the right; `None` if unifont lacks it.
    pub fn render(&self, c: char, style: Style) -> Option<Glyph> {
        self.render_at(c, style, self.scale)
    }

    /// The glyph for `c` drawn at `scale`.
    fn render_at(&self, c: char, style: Style, scale: u32) -> Option<Glyph> {
        set()?.draw(CELL, c, style, scale)
    }
}

impl Face for Unifont {
    fn cell(&self) -> Cell {
        Cell {
            width: self.scale.saturating_mul(8),
            height: self.scale.saturating_mul(16),
        }
    }

    fn size_step(&self) -> u32 {
        16
    }

    fn has_glyph(&self, c: char) -> bool {
        set().is_some_and(|s| s.has(CELL, c))
    }

    /// The set's own count, from its `POLY`.
    fn coverage(&self, range: Range) -> RangeCoverage {
        set()
            .and_then(|s| s.coverage(CELL, range))
            .unwrap_or_else(|| RangeCoverage::count(range, |c| self.has_glyph(c)))
    }

    /// The sprites, though unifont covers every range: they line up exactly
    /// at every cell size, and the baselines show that look. The set carries
    /// this policy.
    fn sprite_policy(&self) -> SpritePolicy {
        set().map_or(SpritePolicy::SPRITES, Set::policy)
    }

    /// The set's lines, which are those of a 16-pixel face with no metrics
    /// of its own, scaled.
    fn decorations(&self) -> Decorations {
        Decorations::for_height(self.cell().height)
    }

    /// The cells the set's map marks the glyph with: two for a glyph GNU
    /// Unifont draws 16 pixels wide.
    fn advance(&self, c: char) -> Option<Width> {
        set()?.advance(CELL, c)
    }

    fn draw(&self, cluster: &[char], style: Style) -> Option<Glyph> {
        self.render(*cluster.first()?, style)
    }

    fn scale(&self) -> u32 {
        self.scale
    }

    fn draw_unscaled(&self, cluster: &[char], style: Style) -> Option<Glyph> {
        self.render_at(*cluster.first()?, style, 1)
    }

    /// The set's one 8x16 strike, at the font's scale.
    fn strike(&self) -> Option<(Cell, u32)> {
        Some((CELL, self.scale))
    }

    fn draw_multiple(&self, cluster: &[char], style: Style, multiple: u32) -> Option<Glyph> {
        self.render_at(*cluster.first()?, style, multiple.max(1))
    }

    /// A 1-bit bitmap, whose bold and italic the small glyph takes
    /// (ADR-1202 D4, D7).
    fn origin(&self, cluster: &[char], style: Style) -> Origin {
        set()
            .and_then(|s| s.origin(CELL, cluster.first().copied(), style, self.scale))
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[expect(
    clippy::indexing_slicing,
    clippy::expect_used,
    reason = "a test fails by panicking"
)]
mod tests {
    use super::*;
    use crate::face::Width;

    // the set packed from the hex file reads back through the set
    // reader, whole: its provenance, one strike, its policy and every
    // chunk
    #[test]
    fn the_unifont_set_reads() {
        let set = set().expect("the unifont set");
        assert_eq!(set.name(), "unifont");
        assert_eq!(set.meta_values("license").collect::<Vec<_>>(), ["OFL-1.1"]);
        let strikes: Vec<_> = set.strikes().collect();
        assert_eq!(strikes.len(), 1);
        assert_eq!(strikes[0].cell, CELL);
        assert_eq!(set.policy(), SpritePolicy::SPRITES);
        set.check_chunks().expect("every chunk decodes");
    }

    // the last codepoint unifont holds draws, and one past it does not
    #[test]
    fn the_last_glyph_reads_back() {
        let u = Unifont::new(16);
        let last = (0..=0x10ffffu32)
            .rev()
            .filter_map(char::from_u32)
            .find(|&c| u.has_glyph(c))
            .expect("a glyph");
        assert!(u32::from(last) >> 16 == 15, "plane 15's last glyph");
        assert!(u.render(last, Style::default()).is_some());
        assert!(u.render('A', Style::default()).is_some());
        assert!(!u.has_glyph('\u{10ffff}'));
        let wide = u.render('\u{4e00}', Style::default()).expect("a CJK glyph");
        assert_eq!((wide.width(), wide.cells()), (16, Width::Wide));
    }
}
