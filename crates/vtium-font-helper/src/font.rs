//! A bitmap source's glyphs at its own cell (ADR-1200 D1), as the helper's
//! engine draws them: a parsed PSF or CPI font, a BDF font, or the
//! built-in font.

use std::collections::BTreeMap;

use std::sync::Arc;

use vtium_font::{Cell, Face, Style, Width};

use crate::glyphs::Glyphs;

/// One source's glyphs at its own cell: 1-bit, each row padded to a byte,
/// one or two cells wide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Font {
    pub cell: Cell,
    /// The baseline's row from the cell's top, where the font gives one:
    /// a built-in set's strike does, a PSF font does not.
    pub baseline: Option<u32>,
    pub glyphs: Vec<(Width, Vec<u8>)>,
    /// Each codepoint and its glyph.
    pub map: BTreeMap<u32, u32>,
    /// What was decoded, as `psf2+gzip+table` or `builtin:vtium-builtin`.
    pub format: String,
}

impl Font {
    /// A parsed bitmap font: every glyph one cell wide.
    pub fn from_glyphs(g: Glyphs) -> Font {
        let size = g.glyph_bytes().max(1);
        Font {
            cell: Cell {
                width: g.width,
                height: g.height,
            },
            baseline: None,
            glyphs: g
                .bits
                .chunks(size)
                .map(|rows| (Width::Narrow, rows.to_vec()))
                .collect(),
            map: g.map.into_iter().collect(),
            format: g.format,
        }
    }

    /// The built-in font's glyphs at one of its strikes, which `name`, a
    /// `builtin:` source's name, picks: the 8×16 strike for
    /// `vtium-builtin`, the built-in font's own name, and for `unifont`,
    /// the name frits wrote before GNU Unifont left the binary; the 8×8
    /// strike for `unscii-8`, the source of that strike. Read through the
    /// built-in font's own face, so U+25A1, the glyph drawn for a character
    /// no source holds, is its hollow box, as the console draws it.
    ///
    /// References:
    /// - ADR-1204 D1: the built-in font is the only font compiled into
    ///   vtium, and its strikes.
    pub fn from_builtin(name: &str) -> Result<Font, String> {
        let n = match name {
            "unscii-8" => 0,
            _ if crate::frit::BUILTIN_SOURCES.contains(&name) => 1,
            _ => return Err(format!("there is no built-in font {name}")),
        };
        let set = vtium_font::set::own::strike(n)
            .map(Arc::clone)
            .ok_or_else(|| format!("the built-in font {name} has no size to draw"))?;
        let cell = *set
            .cells()
            .first()
            .ok_or_else(|| format!("the built-in font {name} has no size to draw"))?;
        let baseline = set
            .strikes()
            .find(|s| s.cell == cell && s.style == Style::default())
            .map(|s| s.baseline);
        let face = vtium_font::set::own::face(cell)
            .filter(|f| f.cell() == cell)
            .ok_or_else(|| format!("the built-in font {name} has no size to draw"))?;
        let mut font = Font {
            cell,
            baseline,
            glyphs: Vec::new(),
            map: BTreeMap::new(),
            format: format!("builtin:{name}"),
        };
        for c in (0..=0x10_ffff_u32).filter_map(char::from_u32) {
            if !face.has_glyph(c) {
                continue;
            }
            let Some(glyph) = face.draw(&[c], Style::default()) else {
                continue;
            };
            let row = glyph.width().div_ceil(8) as usize;
            let mut bits = vec![0u8; row.saturating_mul(glyph.height() as usize)];
            for y in 0..glyph.height() {
                for x in 0..glyph.width() {
                    if glyph
                        .pixel(x, y)
                        .and_then(|p| p.first())
                        .is_some_and(|&a| a >= 0x80)
                    {
                        set_bit(&mut bits, row, x, y);
                    }
                }
            }
            let g = u32::try_from(font.glyphs.len()).map_err(|_| "too many glyphs".to_owned())?;
            font.glyphs.push((glyph.cells(), bits));
            font.map.insert(u32::from(c), g);
        }
        Ok(font)
    }
}

fn set_bit(bits: &mut [u8], row: usize, x: u32, y: u32) {
    let at = (y as usize)
        .saturating_mul(row)
        .saturating_add((x / 8) as usize);
    if let Some(b) = bits.get_mut(at) {
        *b |= 0x80 >> (x % 8);
    }
}

#[cfg(test)]
#[expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]
mod tests {
    use super::*;

    #[test]
    fn a_builtin_reads_as_a_font() {
        let f = Font::from_builtin("unscii-8").expect("unscii-8");
        assert_eq!((f.cell.width, f.cell.height), (8, 8));
        assert!(f.map.contains_key(&0x41));
        for name in ["vtium-builtin", "unifont"] {
            let u = Font::from_builtin(name).expect(name);
            assert_eq!((u.cell.width, u.cell.height), (8, 16), "{name}");
            assert_eq!(u.format, format!("builtin:{name}"));
            let a = u.map[&0x41];
            assert_eq!(u.glyphs[a as usize].0, Width::Narrow);
            assert_eq!(u.glyphs[a as usize].1.len(), 16);
            // the built-in font holds no CJK: GNU Unifont is a file now
            assert!(!u.map.contains_key(&0x4e00), "{name}");
        }
        assert!(Font::from_builtin("other").is_err());
        // U+25A1 is the built-in font's hollow box, drawn for a character
        // no source holds
        let u = Font::from_builtin("vtium-builtin").expect("the built-in font");
        let boxed = u.map[&0x25a1];
        assert_eq!(u.glyphs[boxed as usize].0, Width::Narrow);
        assert!(u.glyphs[boxed as usize].1.iter().any(|&b| b != 0));
    }
}
