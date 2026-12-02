//! Tier 2's own Rust versions of the spatial filters whose formulas cost
//! little to write twice and that only the GPU path draws: sharpen, and
//! the two shaders that draw on the frame clock, roll and afterglow. The
//! GPU path's drawing of a [`crate::screens::Judge::Reference`] screen is
//! judged against [`apply`] of its vtlook to the CPU path's drawing of the
//! same screen with no vtlook, and a [`crate::screens::Judge::Clock`]
//! screen's frames against [`roll`] or [`afterglow`] run through the same
//! ticks (`crate::clock`).
//!
//! Each version works a pixel out as the GPU does: each 8-bit channel of
//! the frame it reads as a 32-bit float from 0 to 1, the shader's
//! arithmetic in the shader's order, and one rounding back to 8 bits at
//! the end, as the GPU writes its frame. A read past the frame's edge takes
//! the nearest pixel at that edge, as the shader's prelude reads it.
//!
//! References:
//! - ADR-1304, Verification, "Tier 2 judges each filter": sharpen, which the CPU path does not draw, judged against tier 2's own Rust version of its formula applied to the CPU path's drawing.
//! - ADR-1305, Verification, "Tier 2": roll and afterglow judged against tier 2's own Rust versions of their formulas, run through the same ticks and the same sequence of frames.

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
pub fn number(values: &[(&str, Value)], name: &str) -> Result<f32, String> {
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

/// An 8-bit channel as the GPU reads it from a texture: the byte times
/// the 32-bit float nearest 1/255, which differs from the byte divided by
/// 255 in the last place for some bytes.
fn read(v: u8) -> f32 {
    f32::from(v) * (1.0 / 255.0)
}

/// `roll.vtshader`'s formula at the time `time`, in seconds, as the shader
/// reads `vtTime`: each channel of a pixel lifted by `strength` at the
/// middle of a bar whose middle lies at `fract(time / period)` of the
/// picture's height from the top, the lift falling off smoothly to nothing
/// half of `height` away, measured around the screen so the bar leaving the
/// bottom enters at the top, and clamped to 1. A pixel's place is its
/// center, half a pixel below its row's top edge.
pub fn roll(img: &Image, time: f32, period: f32, height: f32, strength: f32) -> Image {
    let (w, h) = (img.width(), img.height());
    let bar = fract(time / period);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a display's height is far below 2^24"
    )]
    let size = h as f32;
    let mut out = Vec::with_capacity(img.rgb().len());
    for y in 0..h {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a row's place is far below 2^24"
        )]
        let at = y as f32 + 0.5;
        let d = (at / size - bar).abs();
        let d = d.min(1.0 - d);
        let lift = strength * (1.0 - smoothstep(0.0, 0.5 * height, d));
        for &v in img.row(y) {
            out.push(level((read(v) + lift).min(1.0)));
        }
    }
    Image::new(w, h, out).expect("the same size as its input")
}

/// `afterglow.vtshader`'s formula: each channel of a pixel the larger of
/// this frame's input and the previous frame's output times `decay`, less
/// one level and never below 0. `prev` is the shader's output of the frame
/// before; `None` on the first frame from an empty history, which reads as
/// this frame's own input.
pub fn afterglow(input: &Image, prev: Option<&Image>, decay: f32) -> Image {
    let prev = prev.unwrap_or(input);
    let rgb = input
        .rgb()
        .iter()
        .zip(prev.rgb())
        .map(|(&c, &p)| {
            let faded = (read(p) * decay - 1.0 / 255.0).max(0.0);
            level(read(c).max(faded))
        })
        .collect();
    Image::new(input.width(), input.height(), rgb).expect("the same size as its input")
}

/// GLSL's `fract`: `x` less the largest whole number not above it.
fn fract(x: f32) -> f32 {
    x - x.floor()
}

/// GLSL's `smoothstep` from `edge0` to `edge1`: 0 below `edge0`, 1 above
/// `edge1`, and the cubic `t * t * (3 - 2 * t)` between, as the GLSL ES
/// 3.00 specification defines it.
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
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

    #[test]
    fn roll_lifts_the_rows_around_the_bar_and_wraps_it_round_the_screen() {
        let black = gray(1, 100, |_, _| 0);
        let lift = |img: &Image, y: u32| img.row(y)[0];
        // at time 0 the bar's middle is the top edge: the first rows and
        // the last are lifted alike, the middle not at all
        let out = roll(&black, 0.0, 8.0, 0.1, 0.06);
        assert_eq!(lift(&out, 0), lift(&out, 99));
        assert!(lift(&out, 0) > 10, "{}", lift(&out, 0));
        assert_eq!(lift(&out, 50), 0);
        // half a period later the bar's middle is half way down
        let out = roll(&black, 4.0, 8.0, 0.1, 0.06);
        assert_eq!((lift(&out, 0), lift(&out, 50) > 10), (0, true));
        // five pixels from the middle, the bar's height away, no lift
        assert_eq!(lift(&out, 44), 0);
        // a lit channel is clamped at white
        let white = gray(1, 4, |_, _| 255);
        assert_eq!(roll(&white, 0.0, 8.0, 0.1, 0.06), white);
    }

    #[test]
    fn afterglow_keeps_the_brighter_and_fades_the_last_frame() {
        let lit = gray(2, 1, |x, _| [255, 40][x as usize]);
        let dark = gray(2, 1, |_, _| 0);
        // the first frame reads its own input: it draws the input
        assert_eq!(afterglow(&lit, None, 0.6), lit);
        // then the input goes, and the last frame fades: 255 * 0.6 - 1
        // is 152, and 40 * 0.6 - 1 is 23
        let once = afterglow(&dark, Some(&lit), 0.6);
        assert_eq!(once.row(0)[..6], [152, 152, 152, 23, 23, 23]);
        // a frame of black stays black
        assert_eq!(afterglow(&dark, Some(&dark), 0.6), dark);
    }
}
