//! The terminal's settings, as one record that the compositor reads from
//! vtium.conf and sends a session process in a sealed memory file, at the
//! session's start and after each reload, look or trial. A session
//! process opens no file, so the record holds every value its terminal
//! takes from vtium.conf.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": the terminal's settings cross from the compositor as one record.
//! - ADR-1406 D3: the keys a reload applies at once, on every console.

use crate::wire::{In, Out};
use crate::words;
use crate::{
    COLOR_REGISTERS_MAX, COLOR_REGISTERS_MIN, PICTURE_SIDE_MAX, Palette, Refusal,
    SCROLLBACK_BYTES_MAX, SCROLLBACK_LINES_MAX, SYNC_TIMEOUT_MS_MAX, TERM_BYTES_MAX,
};

/// `blink-text`: how text that a program marks blinking blinks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlinkText {
    /// The text does not blink.
    Off,
    #[default]
    Partial,
    Full,
}

/// `text-direction`: the direction a paragraph runs in when no program
/// sets it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextDirection {
    #[default]
    Ltr,
    Rtl,
    Auto,
}

/// `cluster-width`: what a syllable with a spacing vowel sign or a virama
/// conjunct takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClusterWidth {
    Single,
    #[default]
    Double,
}

/// What a session's terminal takes from vtium.conf. The record takes
/// 1,096 bytes and then `TERM`'s, in this order: the scrollback's three
/// bounds (three `u32`s), ten switches and choices (a byte each), the
/// hold of mode 2026 (a `u16`), the largest picture and the color
/// registers (three `u32`s), the length of `TERM` (a `u16`),
/// `smooth-scroll` (a byte), a zero byte, the palette, and `TERM`'s
/// bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// The most lines the scrollback can ever hold, which the terminal
    /// takes once, when it is made: 0 to [`SCROLLBACK_LINES_MAX`].
    pub scrollback_cap: u32,
    /// `sb-size`, the most lines the scrollback holds: 0 to the cap.
    pub scrollback_lines: u32,
    /// The most bytes the scrollback's lines hold, 0 to
    /// [`SCROLLBACK_BYTES_MAX`]: `sb-memory` where `scrollback_bytes_set`,
    /// else the most that the budget which follows the grid may be.
    pub scrollback_bytes: u32,
    /// The configuration sets `sb-memory`, so the budget stays at
    /// `scrollback_bytes` through every resize.
    pub scrollback_bytes_set: bool,
    /// `backspace-delete`: Backspace sends DEL rather than BS.
    pub backspace_delete: bool,
    /// `blink`: blinking text blinks, and the cursor a session starts
    /// with blinks.
    pub blink: bool,
    /// `blink-text`.
    pub blink_text: BlinkText,
    /// `allow-font-ops`.
    pub font_ops: bool,
    /// `allow-window-ops`.
    pub window_ops: bool,
    /// `allow-display-ops`.
    pub display_ops: bool,
    /// `text-direction`, which only a build with right-to-left text
    /// takes.
    pub text_direction: TextDirection,
    /// `cluster-width`.
    pub cluster_width: ClusterWidth,
    /// `sync-timeout`, in milliseconds, 0 to [`SYNC_TIMEOUT_MS_MAX`]: how
    /// long mode 2026 holds an update; 0 offers no mode 2026.
    pub sync_timeout_ms: u16,
    /// `max-graphic-size`: the widest picture, 1 to
    /// [`PICTURE_SIDE_MAX`] pixels.
    pub graphic_width: u32,
    /// The tallest picture, 1 to [`PICTURE_SIDE_MAX`] pixels.
    pub graphic_height: u32,
    /// `num-color-registers`, [`COLOR_REGISTERS_MIN`] to
    /// [`COLOR_REGISTERS_MAX`].
    pub registers: u32,
    /// `private-color-registers`.
    pub private_registers: bool,
    /// `smooth-scroll`: the state DECSCLM starts in, set for smooth
    /// scroll, which a reset of the terminal returns to.
    pub smooth_scroll: bool,
    /// The head's configured palette: its look's, else the top level's.
    pub palette: Palette,
    /// `TERM`, whose table answers XTGETTCAP: UTF-8, at most
    /// [`TERM_BYTES_MAX`] bytes.
    pub term: String,
}

impl Settings {
    /// The bytes the record takes before `TERM`'s.
    pub const FIXED_BYTES: usize = 40 + Palette::BYTES;

    /// The most bytes a record takes.
    pub const BYTES_MAX: usize = Self::FIXED_BYTES + TERM_BYTES_MAX;

    /// The record's bytes. A `TERM` past [`TERM_BYTES_MAX`] writes a
    /// record the reader refuses.
    pub fn encode(&self) -> Vec<u8> {
        let term = self.term.as_bytes();
        let mut o = Out::plain(Self::FIXED_BYTES.saturating_add(term.len()));
        o.u32(self.scrollback_cap);
        o.u32(self.scrollback_lines);
        o.u32(self.scrollback_bytes);
        o.bool(self.scrollback_bytes_set);
        o.bool(self.backspace_delete);
        o.bool(self.blink);
        o.u8(match self.blink_text {
            BlinkText::Off => 1,
            BlinkText::Partial => 2,
            BlinkText::Full => 3,
        });
        o.bool(self.font_ops);
        o.bool(self.window_ops);
        o.bool(self.display_ops);
        o.u8(match self.text_direction {
            TextDirection::Ltr => 1,
            TextDirection::Rtl => 2,
            TextDirection::Auto => 3,
        });
        o.u8(match self.cluster_width {
            ClusterWidth::Single => 1,
            ClusterWidth::Double => 2,
        });
        o.bool(self.private_registers);
        o.u16(self.sync_timeout_ms);
        o.u32(self.graphic_width);
        o.u32(self.graphic_height);
        o.u32(self.registers);
        o.u16(u16::try_from(term.len()).unwrap_or(u16::MAX));
        o.bool(self.smooth_scroll);
        o.u8(0);
        o.put(&self.palette.encode());
        o.put(term);
        o.bytes
    }

    /// The record in `bytes`, once every field is checked: each value in
    /// its range, `TERM` whole UTF-8 of the length the record names, and
    /// no byte past it.
    pub fn decode(bytes: &[u8]) -> Result<Settings, Refusal> {
        if !(Self::FIXED_BYTES..=Self::BYTES_MAX).contains(&bytes.len()) {
            return Err(Refusal::Size(bytes.len()));
        }
        let mut r = In::plain(bytes);
        let scrollback_cap = r.u32_in(0, SCROLLBACK_LINES_MAX, words::SCROLLBACK_CAP)?;
        let scrollback_lines = r.u32_in(0, scrollback_cap, words::SCROLLBACK_LINES)?;
        let scrollback_bytes = r.u32_in(0, SCROLLBACK_BYTES_MAX, words::SCROLLBACK_BYTES)?;
        let scrollback_bytes_set = r.bool(words::SCROLLBACK_BYTES_SET)?;
        let backspace_delete = r.bool("backspace-delete")?;
        let blink = r.bool("blink")?;
        let blink_text = match r.u8("blink-text")? {
            1 => BlinkText::Off,
            2 => BlinkText::Partial,
            3 => BlinkText::Full,
            _ => return Err(Refusal::Field("blink-text")),
        };
        let font_ops = r.bool("allow-font-ops")?;
        let window_ops = r.bool("allow-window-ops")?;
        let display_ops = r.bool("allow-display-ops")?;
        let text_direction = match r.u8("text-direction")? {
            1 => TextDirection::Ltr,
            2 => TextDirection::Rtl,
            3 => TextDirection::Auto,
            _ => return Err(Refusal::Field("text-direction")),
        };
        let cluster_width = match r.u8("cluster-width")? {
            1 => ClusterWidth::Single,
            2 => ClusterWidth::Double,
            _ => return Err(Refusal::Field("cluster-width")),
        };
        let private_registers = r.bool("private-color-registers")?;
        let sync_timeout_ms = r.u16_in(0, SYNC_TIMEOUT_MS_MAX, "sync-timeout")?;
        let graphic_width = r.u32_in(1, PICTURE_SIDE_MAX, "max-graphic-size")?;
        let graphic_height = r.u32_in(1, PICTURE_SIDE_MAX, "max-graphic-size")?;
        let registers = r.u32_in(
            COLOR_REGISTERS_MIN,
            COLOR_REGISTERS_MAX,
            "num-color-registers",
        )?;
        let term_len = usize::from(r.u16("TERM")?);
        let smooth_scroll = r.bool("smooth-scroll")?;
        if r.u8("settings")? != 0 {
            return Err(Refusal::Padding);
        }
        let palette = Palette::decode(r.take(Palette::BYTES, "palette")?)?;
        // the record's size bounds TERM's
        if bytes.len() != Self::FIXED_BYTES.saturating_add(term_len) {
            return Err(Refusal::Field("TERM"));
        }
        let term = std::str::from_utf8(r.take(term_len, "TERM")?)
            .map_err(|_| Refusal::Field("TERM"))?
            .to_owned();
        r.end(Settings {
            scrollback_cap,
            scrollback_lines,
            scrollback_bytes,
            scrollback_bytes_set,
            backspace_delete,
            blink,
            blink_text,
            font_ops,
            window_ops,
            display_ops,
            text_direction,
            cluster_width,
            sync_timeout_ms,
            graphic_width,
            graphic_height,
            registers,
            private_registers,
            smooth_scroll,
            palette,
            term,
        })
    }
}
