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

    /// The built-in font's glyphs at the strike that `name`, a `builtin:`
    /// source's name, draws in its own cell: the 8×16 strike for
    /// `vtium-builtin`, the built-in font's own name, and for `unifont`,
    /// the name frits wrote before GNU Unifont left the binary; the 8×8
    /// strike for `unscii-8`, the source of that strike. `vtium-builtin`
    /// draws its other strikes in the cells they fit
    /// ([`Font::builtin_strikes`]). Read through the built-in font's own
    /// face, so U+25A1, the glyph drawn for a character no source holds,
    /// is its hollow box, as the console draws it.
    ///
    /// References:
    /// - ADR-1204 D1: the built-in font is the only font compiled into
    ///   vtium, and its strikes.
    pub fn from_builtin(name: &str) -> Result<Font, String> {
        Font::builtin_strike(name, own_strike(name)?)
    }

    /// The built-in font's strikes besides the one [`Font::from_builtin`]
    /// gives, which a `builtin:` source named `name` draws as a bitmap
    /// source draws its `strike=` fonts, each in the cells it fits: the
    /// 8×8 and 16×32 strikes for `vtium-builtin`, so that the source draws
    /// the strike for the cell as the console's built-in font does. None
    /// for `unifont` and `unscii-8`, which name one strike each.
    ///
    /// References:
    /// - ADR-1204 D1: the built-in font's strikes.
    /// - ADR-1204 D2: each cell draws the tallest strike that fits it.
    pub fn builtin_strikes(name: &str) -> Result<Vec<Font>, String> {
        if name != vtium_font::set::own::SET_NAME {
            return Ok(Vec::new());
        }
        let own = own_strike(name)?;
        (0..)
            .map_while(|n| vtium_font::set::own::strike(n).map(|_| n))
            .filter(|&n| n != own)
            .map(|n| Font::builtin_strike(name, n))
            .collect()
    }

    /// The built-in font's glyphs at its strike numbered `n`, smallest
    /// first, under the `builtin:` source name `name`.
    fn builtin_strike(name: &str, n: usize) -> Result<Font, String> {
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

/// The number of the built-in font's strike, smallest first, that the
/// `builtin:` source name `name` draws in its own cell.
fn own_strike(name: &str) -> Result<usize, String> {
    match name {
        "unscii-8" => Ok(0),
        _ if crate::frit::BUILTIN_SOURCES.contains(&name) => Ok(1),
        _ => Err(format!("there is no built-in font {name}")),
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

    #[test]
    fn only_the_built_in_fonts_own_name_takes_its_other_strikes() {
        let cells = |name: &str| {
            Font::builtin_strikes(name)
                .expect(name)
                .iter()
                .map(|f| (f.cell.width, f.cell.height))
                .collect::<Vec<_>>()
        };
        assert_eq!(cells("vtium-builtin"), [(8, 8), (16, 32)]);
        assert_eq!(cells("unifont"), []);
        assert_eq!(cells("unscii-8"), []);
        assert!(Font::builtin_strikes("other").is_ok_and(|s| s.is_empty()));
    }
}
