//! The two keys that say how fast a head's displays draw an animated
//! vtlook: `look-clock`, how often the frame clock asks for a frame, and
//! `look-min-fps`, the frame rate a vtlook must reach on a display before
//! the display keeps it. Each takes a number of frames a second or a
//! word, and a head's section sets its own over the top level's, so a
//! head reads them from the configuration [`Config::for_head`] gives it.
//!
//! The frame clock reads [`Config::look_clock`] from each head's
//! configuration, the one `App::head_config` gives, when it decides
//! whether and when a display draws its next clock frame. Nothing outside
//! tests reads `look-min-fps` yet, so [`MinFps`] and
//! [`Config::look_min_fps`] build only for tests, as `make unused` asks.
//! The measured run of 8 frames will read [`Config::look_min_fps`] there
//! when it judges a display's floor, beside the floor that the vtlook's own
//! `min-fps` raises, and then drops their `#[cfg(test)]`.
//!
//! References:
//! - ADR-1305 D4: `look-clock`'s values, and that a head sets its own.
//! - ADR-1304 D16: `look-min-fps`'s values, its default, and that only the
//!   administrator's `any` turns the floor off.
//! - ADR-1406 D3: a reload changes both in place.

use std::num::NonZeroU16;

use super::{Config, keys};

/// How often a display that draws an animated vtlook draws a clock frame,
/// as `look-clock` sets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookClock {
    /// A clock frame as soon as the last frame reaches the screen, so at
    /// the display's refresh rate while the GPU keeps up. The default.
    Refresh,
    /// At most this many clock frames a second, 1 to 1000. A rate at or
    /// above the display's refresh rate draws as [`LookClock::Refresh`]
    /// does.
    PerSecond(NonZeroU16),
    /// No clock frames: an animated vtlook draws one still picture, at
    /// time 0 and frame 0.
    Off,
}

/// The lowest frame rate a display must reach to keep its head's vtlook,
/// as `look-min-fps` sets it.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinFps {
    /// No floor of the administrator's: only a vtlook's own `min-fps`
    /// sets one.
    Any,
    /// The display's refresh rate, from its mode. The default.
    Refresh,
    /// This many frames a second, 1 to 1000.
    PerSecond(NonZeroU16),
}

/// A number the key table bounds to 1 to 1000, as a rate. The reader
/// clamps a number to the table's bound before it stores it, so `None`
/// comes only from a value the table never lets through.
fn rate(n: u64) -> Option<NonZeroU16> {
    u16::try_from(n).ok().and_then(NonZeroU16::new)
}

impl Config {
    /// `look-clock`: how often a display that draws an animated vtlook
    /// draws a clock frame. In a head's configuration, the one
    /// [`Config::for_head`] gives, the head's value wins over the top
    /// level's. [`LookClock::Refresh`] when no source sets it.
    pub fn look_clock(&self) -> LookClock {
        if let Some(n) = self.number(&keys::LOOK_CLOCK).and_then(rate) {
            return LookClock::PerSecond(n);
        }
        match self.text(&keys::LOOK_CLOCK) {
            Some("off") => LookClock::Off,
            _ => LookClock::Refresh,
        }
    }

    /// `look-min-fps`: the lowest frame rate a display must reach to keep
    /// its head's vtlook. In a head's configuration, the one
    /// [`Config::for_head`] gives, the head's value wins over the top
    /// level's. [`MinFps::Refresh`] when no source sets it.
    #[cfg(test)]
    pub fn look_min_fps(&self) -> MinFps {
        if let Some(n) = self.number(&keys::LOOK_MIN_FPS).and_then(rate) {
            return MinFps::PerSecond(n);
        }
        match self.text(&keys::LOOK_MIN_FPS) {
            Some("any") => MinFps::Any,
            _ => MinFps::Refresh,
        }
    }
}
