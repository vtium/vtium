//! What tier 2's screens on the frame clock draw and should show: the
//! vtlook of the one shader each draws, and each frame worked out by tier
//! 2's own Rust version of that shader's formula (`crate::reference`) from
//! the CPU path's drawing of the same screen and the frame's tick.
//!
//! The frames are drawn with no clock at all: each frame's time and count
//! come from the screen's [`Clock`], so every picture repeats.
//!
//! References:
//! - ADR-1305 D1: `vtTime`, the seconds since the clock started, wrapped every hour on whole nanoseconds before the value becomes a float.
//! - ADR-1305 D2: an empty history reads as the current frame.
//! - ADR-1305, Verification, "Tier 2": a shader that reads the time drawn at fixed ticks, and one that reads its previous frame through a fixed sequence of frames, each frame compared with tier 2's own Rust version of the formula.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use vtium_render::filter::Given;
use vtium_settings::vtlook::{
    Filter, PACKAGE_SHADERS, Requires, SHADER_SUFFIX, Value, Vtlook, read_shader,
};

use crate::draw::{self, Screen};
use crate::ppm::Image;
use crate::reference::{self, number};
use crate::screens::{Clock, ClockTick};

/// Nanoseconds after which `vtTime` wraps back to 0: an hour.
const WRAP_NANOS: u64 = 3_600 * 1_000_000_000;

/// The vtlook a screen drawn on `clock` draws with: the packaged shader
/// `clock.shader` alone, read from its text in `shaders` by vtium-settings's
/// shader reader, each parameter at the default its header declares.
///
/// vtium-settings's vtlook reader knows a spatial filter by a declaration
/// built into vtium-render, or by its shader file in a folder on disk. Roll
/// and afterglow declare themselves in their files' headers alone, so
/// tier 2 builds their vtlook from the header here, as the reader would
/// from a folder that holds the file.
pub fn look(clock: &Clock, shaders: &[(&str, &str)]) -> Result<Vtlook, String> {
    let name = clock.shader;
    let text = shaders
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| *t)
        .ok_or_else(|| format!("the clock's shader {name} has no shader file"))?;
    let file = Path::new(PACKAGE_SHADERS).join(format!("{name}{SHADER_SUFFIX}"));
    let shader = read_shader(name, &file, text.as_bytes())
        .map_err(|faults| format!("{}: {faults:?}", file.display()))?;
    let declaration = shader.declaration();
    let values = declaration
        .params
        .iter()
        .map(|p| {
            let value = match p.default {
                Some(Given::Number(n)) => Value::Number(n),
                Some(Given::Integer(n)) => Value::Integer(n),
                Some(Given::Color(c)) => Value::Color(c),
                Some(Given::Choice(w)) => Value::Choice(w),
                Some(Given::Switch(b)) => Value::Switch(b),
                None => return Err(format!("{name}: {} has no default", p.name)),
            };
            Ok((p.name, value))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Vtlook {
        name: format!("clock-{name}"),
        file: PathBuf::from("screen.vtlook"),
        requires: Requires::default(),
        spatial: vec![Filter {
            declaration,
            line: 2,
            values,
            shader: Some(Arc::new(shader)),
        }],
        color: Vec::new(),
        planned: Vec::new(),
    })
}

/// `vtTime` at `tick`: its nanoseconds wrapped every hour, then in seconds
/// as the nearest 32-bit float.
pub fn seconds(tick: &ClockTick) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "below an hour the nanoseconds fit an f64 exactly, and the f32 is the shader's"
    )]
    let s = ((tick.nanos % WRAP_NANOS) as f64 / 1e9) as f32;
    s
}

/// The CPU path's drawing of `screen` with no vtlook as each frame of
/// `clock` takes it: the screen's first part until the frame that feeds
/// its second part, and the screen with both parts from that frame on.
pub fn inputs(screen: &Screen, clock: &Clock) -> Result<Vec<Image>, String> {
    let fed = clock.ticks.iter().filter(|t| t.next).count();
    if fed != usize::from(screen.next.is_some()) {
        return Err(format!(
            "{}: {fed} frame(s) feed the second part, and the screen has {}",
            screen.name,
            if screen.next.is_some() { "one" } else { "none" }
        ));
    }
    let plain = Screen {
        vtlook: None,
        ..*screen
    };
    let first = draw::draw(&Screen {
        next: None,
        ..plain
    })?;
    let both = match screen.next {
        Some(_) => Some(draw::draw(&plain)?),
        None => None,
    };
    let mut after = false;
    Ok(clock
        .ticks
        .iter()
        .map(|t| {
            after |= t.next;
            match (&both, after) {
                (Some(both), true) => both.clone(),
                _ => first.clone(),
            }
        })
        .collect())
}

/// Rows of the gray band between two frames of a stacked picture.
pub const BAND: u32 = 4;

/// The level of each channel of the band between two frames.
const BAND_LEVEL: u8 = 0x80;

/// `frames`, each of one size, stacked from the top into one picture, with
/// a gray band [`BAND`] rows high between two frames, so the eye sees where
/// one frame ends.
pub fn stack(frames: &[Image]) -> Result<Image, String> {
    let first = frames.first().ok_or("no frame to stack")?;
    let (w, h) = (first.width(), first.height());
    if frames.iter().any(|f| (f.width(), f.height()) != (w, h)) {
        return Err("frames of different sizes".to_owned());
    }
    let mut rgb = Vec::new();
    for (i, f) in frames.iter().enumerate() {
        if i > 0 {
            rgb.extend(std::iter::repeat_n(BAND_LEVEL, (w * BAND * 3) as usize));
        }
        rgb.extend_from_slice(f.rgb());
    }
    let n = u32::try_from(frames.len()).map_err(|_| "too many frames")?;
    Image::new(w, n * h + (n - 1) * BAND, rgb).ok_or_else(|| "an empty frame".to_owned())
}

/// What `screen` should show at each frame of `clock`, worked out by tier
/// 2's own Rust version of the shader's formula from [`inputs`], the frames
/// stacked by [`stack`], as the GPU path's drawing stacks them.
pub fn expected(screen: &Screen, clock: &Clock, shaders: &[(&str, &str)]) -> Result<Image, String> {
    let look = look(clock, shaders)?;
    let values = &look.spatial[0].values;
    let inputs = inputs(screen, clock)?;
    let mut frames: Vec<Image> = Vec::with_capacity(inputs.len());
    for (tick, input) in clock.ticks.iter().zip(&inputs) {
        let frame = match clock.shader {
            "roll" => reference::roll(
                input,
                seconds(tick),
                number(values, "period")?,
                number(values, "height")?,
                number(values, "strength")?,
            ),
            "afterglow" => reference::afterglow(input, frames.last(), number(values, "decay")?),
            other => return Err(format!("tier 2 has no Rust version of {other}")),
        };
        frames.push(frame);
    }
    stack(&frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_wraps_every_hour_on_whole_nanoseconds() {
        let at = |nanos| {
            seconds(&ClockTick {
                nanos,
                frame: 0,
                next: false,
            })
        };
        assert_eq!(at(500_000_000), 0.5);
        assert_eq!(at(3_599_900_000_000), 3599.9);
        assert_eq!(at(WRAP_NANOS), 0.0);
        // a day and a half second: exact, where a float of the whole time
        // holds only 2^-7 s
        assert_eq!(at(24 * WRAP_NANOS + 500_000_000), 0.5);
    }
}
