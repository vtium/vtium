//! The move pass's copy: the pixels of a band of the upright frame moved
//! up or down inside the band, through a scratch strip.
//!
//! A scroll moves rows the upright frame already holds. GL leaves
//! undefined a pass that reads the texture it draws into, so the band's
//! pixels go out into the strip, another frame, and come back at their new
//! place, in pieces as tall as the strip. The pieces go in the order that
//! reads each row of the band before any piece writes over it: from the
//! band's top when the pixels move up, and from its bottom when they move
//! down.
//!
//! References:
//! - ADR-1310 D5, "The move pass": one draw shifts the rows already composed, through a scratch strip.

use super::gl::{DrawTarget, Error, ErrorKind, Gl};
use crate::gpu::words;
use crate::target::Rect;

/// Moves the pixels of `band`, a rectangle of the upright frame `frame`,
/// `by` pixels down, or up when `by` is negative, through `strip`, another
/// upright frame at least as wide as the band. The pixels that move past
/// the band's edge are dropped, the rows the move uncovers at its other
/// edge keep what they held, and every pixel outside the band stays. A
/// strip shorter than the moved part takes it in pieces. Gives how many
/// copies it made, two for each piece.
pub fn shift_band<G: Gl>(
    gl: &mut G,
    frame: &DrawTarget,
    strip: &DrawTarget,
    band: Rect,
    by: i32,
) -> Result<usize, Error> {
    let step = by.unsigned_abs();
    let kept = band.height.saturating_sub(step);
    if kept == 0 || step == 0 || band.width == 0 {
        return Ok(0);
    }
    let piece = strip.size().height.min(kept);
    if piece == 0 || strip.size().width < band.width {
        return Err(Error::new(
            ErrorKind::Misuse,
            words::SCRATCH_STRIP_NARROWER_THAN_BAND_MOVES,
        ));
    }
    // the band's rows that move, and where the first of them lands
    let (from, to) = match by > 0 {
        true => (band.y, band.y.saturating_add(step)),
        false => (band.y.saturating_add(step), band.y),
    };
    let mut copies = 0usize;
    let mut done = 0u32;
    while done < kept {
        let h = piece.min(kept.saturating_sub(done));
        // the piece's offset into the moved rows: from the top when the
        // pixels move up, from the bottom when they move down
        let off = match by > 0 {
            true => kept.saturating_sub(done).saturating_sub(h),
            false => done,
        };
        let src = Rect {
            x: band.x,
            y: from.saturating_add(off),
            width: band.width,
            height: h,
        };
        gl.copy_rect(frame, src, strip, (0, 0))?;
        let back = Rect {
            x: 0,
            y: 0,
            width: band.width,
            height: h,
        };
        gl.copy_rect(strip, back, frame, (band.x, to.saturating_add(off)))?;
        copies = copies.saturating_add(2);
        done = done.saturating_add(h);
    }
    Ok(copies)
}
