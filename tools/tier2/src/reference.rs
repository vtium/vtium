//! Tier 2's own Rust versions of the spatial filters whose formulas cost
//! little to write twice and that only the GPU path draws: today sharpen.
//! The GPU path's drawing of a [`crate::screens::Judge::Reference`] screen
//! is judged against [`apply`] of its vtlook to the CPU path's drawing of
//! the same screen with no vtlook.
//!
//! Each version works a pixel out as the GPU does: each 8-bit channel of
//! the frame it reads as a 32-bit float from 0 to 1, the shader's
//! arithmetic in the shader's order, and one rounding back to 8 bits at
//! the end, as the GPU writes its frame. A read past the frame's edge takes
//! the nearest pixel at that edge, as the shader's prelude reads it.
//!
//! References:
//! - ADR-1304, Verification, "Tier 2 judges each filter": sharpen, which the CPU path does not draw, judged against tier 2's own Rust version of its formula applied to the CPU path's drawing.

use vtium_render::filter::Fixed;
use vtium_settings::vtlook::{Value, Vtlook};

use crate::ppm::Image;

/// `base`, the CPU path's drawing of a screen with no vtlook, through
/// each spatial filter of `look` in its order. `Err` names a filter tier 2
/// has no Rust version of, and a vtlook with color filters, whose table
/// the GPU applies after the spatial filters.
pub fn apply(look: &Vtlook, base: &Image) -> Result<Image, String> {
    if !look.color.is_empty() {
        return Err("a Rust reference of a vtlook with color filters".to_owned());
    }
    let mut img = base.clone();
    for f in look.spatial.iter().chain(&look.planned) {
        img = match f.declaration.name {
            "sharpen" => sharpen(&img, number(&f.values, "amount")?),
            other => return Err(format!("tier 2 has no Rust version of {other}")),
        };
    }
    Ok(img)
}

/// The number parameter `name` among `values`, as the GPU reads it: the
/// vtlook's fixed-point value as a 32-bit float.
fn number(values: &[(&str, Value)], name: &str) -> Result<f32, String> {
    match values.iter().find(|(n, _)| *n == name) {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a vtlook's number holds at most 4 digits after the point, as the console converts it"
        )]
        Some((_, Value::Number(n))) => Ok(n.0 as f32 / Fixed::ONE as f32),
        other => Err(format!("{name}: {other:?}, want a number")),
    }
}

/// `sharpen.vtshader`'s formula: each channel of a pixel plus `amount`
/// times how far it stands out from the mean of its four neighbours,
/// right, left, below and above, summed in that order, clamped to 0 and 1.
pub fn sharpen(img: &Image, amount: f32) -> Image {
    let (w, h) = (img.width(), img.height());
    let at = |x: i64, y: i64| -> [f32; 3] {
        let x = u32::try_from(x.clamp(0, i64::from(w) - 1)).unwrap_or(0);
        let y = u32::try_from(y.clamp(0, i64::from(h) - 1)).unwrap_or(0);
        let i = (y as usize * w as usize + x as usize) * 3;
        let rgb = img.rgb();
        [rgb[i], rgb[i + 1], rgb[i + 2]].map(|v| f32::from(v) / 255.0)
    };
    let mut out = Vec::with_capacity(img.rgb().len());
    for y in 0..i64::from(h) {
        for x in 0..i64::from(w) {
            let c = at(x, y);
            let (r, l, d, u) = (at(x + 1, y), at(x - 1, y), at(x, y + 1), at(x, y - 1));
            for k in 0..3 {
                let around = r[k] + l[k] + d[k] + u[k];
                let edge = c[k] - around / 4.0;
                out.push(level((c[k] + amount * edge).clamp(0.0, 1.0)));
            }
        }
    }
    Image::new(w, h, out).expect("the same size as its input")
}

/// `x`, from 0 to 1, as the 8-bit level the GPU writes for it: `x` times
/// 255 in a 32-bit float, rounded to the nearest level, and a tie to the
/// even one, as Mesa converts a float to an 8-bit channel. The product
/// lands on a tie often: 255 times 0.7 in a 32-bit float is 178.5 exactly.
fn level(x: f32) -> u8 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "x is clamped to 0 and 1, so the level is a whole number from 0 to 255"
    )]
    let v = (x * 255.0).round_ties_even().clamp(0.0, 255.0) as u8;
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gray(w: u32, h: u32, f: impl Fn(u32, u32) -> u8) -> Image {
        let rgb = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .flat_map(|(x, y)| [f(x, y); 3])
            .collect();
        Image::new(w, h, rgb).unwrap()
    }

    #[test]
    fn sharpen_leaves_a_flat_picture_and_pushes_an_edge_apart() {
        let flat = gray(4, 3, |_, _| 90);
        assert_eq!(sharpen(&flat, 1.5), flat);
        // a column of 200 between columns of 100: the middle stands 50
        // above the mean of its neighbours (100, 100, 200, 200), and each
        // side 25 below the mean of its (200, 100, 100, 100)
        let edge = gray(3, 3, |x, _| if x == 1 { 200 } else { 100 });
        let out = sharpen(&edge, 1.0);
        let px = |x: u32| out.row(1)[x as usize * 3];
        assert_eq!((px(0), px(1), px(2)), (75, 250, 75));
    }

    #[test]
    fn a_read_past_the_edge_takes_the_edge_pixel() {
        // the left column's left neighbour is itself, so a ramp's first
        // pixel moves by a quarter of its step to the right
        let ramp = gray(3, 1, |x, _| [40, 80, 120][x as usize]);
        let out = sharpen(&ramp, 1.0);
        assert_eq!(out.row(0)[0], 30);
    }
}
