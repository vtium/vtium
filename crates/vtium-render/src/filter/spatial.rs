//! The CPU path's spatial filters: Rust versions of the packaged
//! `scanlines.vtshader` and `mask.vtshader`, the two spatial filters that
//! read only the pixel they write.
//!
//! Each is a function of a pixel's color, its place in the upright frame
//! and its place on the panel, and does what its shader's `apply()` does.
//! Scanlines darkens the last row of every `period` rows of the upright
//! frame, so its lines run along the rows of text however the display is
//! turned. The mask multiplies each pixel by a phosphor pattern tiled on
//! the panel's own pixels, so its stripes stay on the panel's red, green
//! and blue columns however the display is turned.
//!
//! A pixel's color is worked out as the GPU path works it out: each 8-bit
//! channel as a 32-bit float from 0 to 1, every filter of the chain in
//! turn, and one rounding back to 8 bits at the end, as the GPU writes its
//! frame.
//!
//! References:
//! - ADR-1304 D3, the maintainer's decision of 2026-11-30: scanlines and the mask run on the CPU path as functions of a pixel's color, its place in the upright frame and its place on the panel, and curvature and glow stay on the GPU path.
//! - ADR-1304 D15: the mask reads the panel's own pixel, so its stripes follow the panel's subpixel columns.

use super::{Fixed, Given};
use crate::target::Orientation;

/// The phosphor layouts of the mask, in the order of the words the shader's
/// `kind` parameter lists: `grille`, `grille-lite`, `slot` and `shadow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskKind {
    /// Red, green and blue stripes, one panel column each.
    Grille,
    /// The grille at half its darkness.
    GrilleLite,
    /// The grille's stripes broken every fourth row, the break moved two
    /// rows down in every second triad.
    Slot,
    /// Triads that move one column along from each row to the next.
    Shadow,
}

impl MaskKind {
    /// The layout `word` names, `None` for a word the shader does not list.
    pub fn of_word(word: &str) -> Option<MaskKind> {
        Some(match word {
            "grille" => MaskKind::Grille,
            "grille-lite" => MaskKind::GrilleLite,
            "slot" => MaskKind::Slot,
            "shadow" => MaskKind::Shadow,
            _ => return None,
        })
    }
}

/// One spatial filter the CPU path draws, with its parameters set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CpuSpatial {
    /// Darkens the last row of every `period` rows of the upright frame by
    /// `strength`: 0 leaves the row as it is, 1 makes it black.
    Scanlines { period: u32, strength: f32 },
    /// Multiplies each pixel by the phosphor pattern `kind`, each stripe
    /// `size` panel pixels wide. Between the phosphors each channel keeps
    /// 1 − `strength` of its value.
    Mask {
        kind: MaskKind,
        strength: f32,
        size: u32,
    },
}

impl CpuSpatial {
    /// The filter `name`, `scanlines` or `mask`, with `values`, each
    /// parameter by its name as the packaged shader declares it. A
    /// parameter `values` leaves out takes the shader's default. `None`
    /// for another name, for a value of another kind, and for a `period`
    /// or a `size` below 1, which the shaders' ranges never give. The
    /// vtlook reader has already checked each value against the shader's
    /// header.
    pub fn new(name: &str, values: &[(&str, Given)]) -> Option<CpuSpatial> {
        let value = |param: &str| values.iter().find(|(n, _)| *n == param).map(|(_, v)| *v);
        let strength = match value("strength") {
            Some(Given::Number(n)) => number(n),
            None => 0.3,
            Some(_) => return None,
        };
        let whole = |param: &str, default: u32| match value(param) {
            Some(Given::Integer(n)) => u32::try_from(n).ok().filter(|n| *n >= 1),
            None => Some(default),
            Some(_) => None,
        };
        Some(match name {
            "scanlines" => CpuSpatial::Scanlines {
                period: whole("period", 3)?,
                strength,
            },
            "mask" => CpuSpatial::Mask {
                kind: match value("kind") {
                    Some(Given::Choice(word)) => MaskKind::of_word(word)?,
                    None => MaskKind::Grille,
                    Some(_) => return None,
                },
                strength,
                size: whole("size", 1)?,
            },
            _ => return None,
        })
    }

    /// The color `c`, each channel from 0 to 1, of the pixel at `upright`
    /// in the upright frame and at `panel` on the panel, after this filter.
    pub fn apply(&self, c: [f32; 3], upright: (u32, u32), panel: (u32, u32)) -> [f32; 3] {
        match *self {
            CpuSpatial::Scanlines { period, strength } => {
                let row = upright.1;
                let last = row.checked_rem(period) == Some(period.saturating_sub(1));
                if last {
                    c.map(|x| x * (1.0 - strength))
                } else {
                    c
                }
            }
            CpuSpatial::Mask {
                kind,
                strength,
                size,
            } => {
                let m = mask(kind, strength, size, panel);
                [c[0] * m[0], c[1] * m[1], c[2] * m[2]]
            }
        }
    }
}

/// The mask's factor for each channel at the panel's pixel `panel`, as
/// `mask.vtshader` works it out.
fn mask(kind: MaskKind, strength: f32, size: u32, panel: (u32, u32)) -> [f32; 3] {
    let (x, y) = (
        panel.0.checked_div(size).unwrap_or(panel.0),
        panel.1.checked_div(size).unwrap_or(panel.1),
    );
    let mut m = [1.0 - strength; 3];
    let lit = |m: &mut [f32; 3], channel: u32| {
        if let Some(c) = usize::try_from(channel).ok().and_then(|i| m.get_mut(i)) {
            *c = 1.0;
        }
    };
    let column = x % 3;
    match kind {
        MaskKind::Grille => lit(&mut m, column),
        MaskKind::GrilleLite => {
            lit(&mut m, column);
            // GLSL's mix(m, vec3(1.0), 0.5)
            m = m.map(|v| v * 0.5 + 0.5);
        }
        MaskKind::Slot => {
            let shift = ((x / 3) % 2).wrapping_mul(2);
            if y.wrapping_add(shift) % 4 != 0 {
                lit(&mut m, column);
            }
        }
        MaskKind::Shadow => lit(&mut m, x.wrapping_add(y.wrapping_mul(2)) % 3),
    }
    m
}

/// A `number` parameter's value as the GPU path's uniform holds it.
fn number(n: Fixed) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "as the GPU path's uniform: the same division in 32-bit floats"
    )]
    let v = n.0 as f32 / Fixed::ONE as f32;
    v
}

/// The place in the upright frame of the display pixel `x`, `y` of a
/// display `width` by `height` turned as `orientation` says: the inverse of
/// the turn the renderer draws the upright frame with.
pub(crate) fn upright(
    orientation: Orientation,
    (width, height): (u32, u32),
    x: u32,
    y: u32,
) -> (u32, u32) {
    let last = |n: u32, v: u32| n.saturating_sub(1).saturating_sub(v);
    match orientation {
        Orientation::Normal => (x, y),
        Orientation::UpsideDown => (last(width, x), last(height, y)),
        Orientation::Right => (y, last(width, x)),
        Orientation::Left => (last(height, y), x),
    }
}

/// The pixel `px`, `0x00RRGGBB`, after `filters` in their order, at the
/// display pixel `panel` whose place in the upright frame is `upright`.
/// The byte above red passes through unchanged.
pub(crate) fn run(filters: &[CpuSpatial], px: u32, upright: (u32, u32), panel: (u32, u32)) -> u32 {
    let channel = |shift: u32| f32::from(u8::try_from(px >> shift & 0xff).unwrap_or(0)) / 255.0;
    let mut c = [channel(16), channel(8), channel(0)];
    for f in filters {
        c = f.apply(c, upright, panel);
    }
    let [r, g, b] = c.map(level);
    px & 0xff00_0000 | r << 16 | g << 8 | b
}

/// A channel from 0 to 1 as an 8-bit level, rounded to the nearest.
fn level(x: f32) -> u32 {
    let v = (x * 255.0 + 0.5).floor();
    if v.is_nan() || v <= 0.0 {
        return 0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "v is a whole number from 1 to 255 once held"
    )]
    let v = v.min(255.0) as u32;
    v
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    const GRAY: u32 = 0x00c8_c8c8;

    fn scanlines(period: i64, strength: i32) -> CpuSpatial {
        CpuSpatial::new(
            "scanlines",
            &[
                ("period", Given::Integer(period)),
                ("strength", Given::Number(Fixed(strength))),
            ],
        )
        .unwrap()
    }

    fn mask(kind: &'static str, strength: i32, size: i64) -> CpuSpatial {
        CpuSpatial::new(
            "mask",
            &[
                ("kind", Given::Choice(kind)),
                ("strength", Given::Number(Fixed(strength))),
                ("size", Given::Integer(size)),
            ],
        )
        .unwrap()
    }

    /// Gray 200 through `f` at the upright row `row` and the panel pixel
    /// `panel`.
    fn gray(f: CpuSpatial, row: u32, panel: (u32, u32)) -> u32 {
        run(&[f], GRAY, (0, row), panel)
    }

    // Scanlines darkens the last row of every period rows of the upright
    // frame, and no other: 200 at a strength of 0.3 is 140 on rows 2, 5
    // and 8 of a period of 3. The byte above red passes through.
    #[test]
    fn scanlines_darkens_the_last_row_of_each_period() {
        let f = scanlines(3, 3000);
        for row in 0..9 {
            let want = if row % 3 == 2 { 0x008c_8c8c } else { GRAY };
            assert_eq!(gray(f, row, (7, 1)), want, "row {row}");
        }
        let f = scanlines(4, 10_000);
        assert_eq!(gray(f, 3, (0, 0)), 0);
        assert_eq!(gray(f, 7, (0, 0)), 0);
        assert_eq!(gray(f, 2, (0, 0)), GRAY);
        assert_eq!(run(&[f], 0xff12_3456, (0, 3), (0, 0)), 0xff00_0000);
    }

    // Each of the mask's four layouts at known panel pixels, each channel
    // either kept or multiplied by 1 − strength: 200 at a strength of 0.3
    // is 140, and 170 for grille-lite's gaps at half the darkness.
    #[test]
    fn each_mask_layout_lights_its_phosphor_at_known_pixels() {
        let (k, d, l) = (0xc8, 0x8c, 0xaa);
        let rgb = |r: u32, g: u32, b: u32| r << 16 | g << 8 | b;
        let grille = mask("grille", 3000, 1);
        assert_eq!(gray(grille, 0, (0, 0)), rgb(k, d, d));
        assert_eq!(gray(grille, 0, (1, 9)), rgb(d, k, d));
        assert_eq!(gray(grille, 0, (2, 4)), rgb(d, d, k));
        assert_eq!(gray(grille, 0, (3, 0)), rgb(k, d, d));
        let lite = mask("grille-lite", 3000, 1);
        assert_eq!(gray(lite, 0, (1, 0)), rgb(l, k, l));
        // slot: the first triad's stripes break on rows 0, 4, 8 and the
        // second triad's on rows 2, 6, 10
        let slot = mask("slot", 3000, 1);
        assert_eq!(gray(slot, 0, (0, 0)), rgb(d, d, d));
        assert_eq!(gray(slot, 0, (0, 1)), rgb(k, d, d));
        assert_eq!(gray(slot, 0, (2, 4)), rgb(d, d, d));
        assert_eq!(gray(slot, 0, (3, 2)), rgb(d, d, d));
        assert_eq!(gray(slot, 0, (3, 0)), rgb(k, d, d));
        assert_eq!(gray(slot, 0, (4, 4)), rgb(d, k, d));
        // shadow: the lit channel moves two along from each row to the next
        let shadow = mask("shadow", 3000, 1);
        assert_eq!(gray(shadow, 0, (0, 0)), rgb(k, d, d));
        assert_eq!(gray(shadow, 0, (0, 1)), rgb(d, d, k));
        assert_eq!(gray(shadow, 0, (1, 1)), rgb(k, d, d));
        assert_eq!(gray(shadow, 0, (0, 2)), rgb(d, k, d));
        // a size of 2 gives each stripe two panel pixels
        let wide = mask("grille", 3000, 2);
        assert_eq!(gray(wide, 0, (1, 0)), rgb(k, d, d));
        assert_eq!(gray(wide, 0, (2, 0)), rgb(d, k, d));
        assert_eq!(gray(wide, 0, (5, 0)), rgb(d, d, k));
        assert_eq!(gray(wide, 0, (6, 0)), rgb(k, d, d));
        // the mask reads the panel's pixel, never the upright frame's row
        assert_eq!(run(&[grille], GRAY, (1, 7), (0, 0)), rgb(k, d, d));
    }

    // Two filters in a chain round once, as the GPU path's one pass does.
    // A channel of 5 on a scanline, in a gap of the mask, both at a
    // strength of 0.3, is 5 × 0.7 × 0.7 = 2.45, which rounds to 2, where
    // rounding between the filters would give round(3.5) × 0.7 = 2.8 and
    // then 3. The green phosphor, lit, is 3.5, which rounds to 4.
    #[test]
    fn a_chain_rounds_once_at_its_end() {
        let chain = [scanlines(3, 3000), mask("grille", 3000, 1)];
        assert_eq!(run(&chain, 0x0005_0505, (0, 2), (1, 0)), 0x0002_0402);
        assert_eq!(run(&chain, 0x0005_0505, (0, 1), (1, 0)), 0x0004_0504);
    }

    // A filter is read from its parameters by name, each left out at the
    // shader's default; another name, a value of another kind, a word the
    // mask does not list, and a period or size of 0 give none.
    #[test]
    fn a_filter_is_read_from_its_parameters_by_name() {
        assert_eq!(
            CpuSpatial::new("scanlines", &[]),
            Some(CpuSpatial::Scanlines {
                period: 3,
                strength: 0.3
            })
        );
        assert_eq!(
            CpuSpatial::new("mask", &[("size", Given::Integer(2))]),
            Some(CpuSpatial::Mask {
                kind: MaskKind::Grille,
                strength: 0.3,
                size: 2
            })
        );
        assert_eq!(
            CpuSpatial::new("mask", &[("kind", Given::Choice("shadow"))]),
            Some(CpuSpatial::Mask {
                kind: MaskKind::Shadow,
                strength: 0.3,
                size: 1
            })
        );
        assert_eq!(CpuSpatial::new("bend", &[]), None);
        assert_eq!(
            CpuSpatial::new("mask", &[("kind", Given::Choice("dots"))]),
            None
        );
        assert_eq!(
            CpuSpatial::new("scanlines", &[("period", Given::Number(Fixed(3)))]),
            None
        );
        assert_eq!(
            CpuSpatial::new("scanlines", &[("period", Given::Integer(0))]),
            None
        );
        assert_eq!(
            CpuSpatial::new("mask", &[("size", Given::Integer(0))]),
            None
        );
    }

    // A display pixel's place in the upright frame, for each turn of a
    // display 5 across and 3 down: the inverse of the turn the renderer
    // draws with, so the upright frame's top left pixel lands at the
    // display's top right when it is turned a quarter clockwise.
    #[test]
    fn a_display_pixel_s_place_in_the_upright_frame_undoes_the_turn() {
        let size = (5, 3);
        assert_eq!(upright(Orientation::Normal, size, 4, 1), (4, 1));
        assert_eq!(upright(Orientation::Right, size, 4, 0), (0, 0));
        assert_eq!(upright(Orientation::Right, size, 0, 2), (2, 4));
        assert_eq!(upright(Orientation::UpsideDown, size, 4, 2), (0, 0));
        assert_eq!(upright(Orientation::Left, size, 0, 2), (0, 0));
        assert_eq!(upright(Orientation::Left, size, 4, 0), (2, 4));
    }
}
