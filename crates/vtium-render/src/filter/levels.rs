//! `levels`: maps each channel from 0 to 1 onto the range from that
//! channel of the output black to that channel of the output white. Black
//! becomes the black color and white the white color, and every color
//! between them moves in a straight line, each channel on its own.
//!
//! A white below full white lowers the brightest colors, so a white of
//! 255,180,110 keeps red and lowers green and blue by fixed shares, as a
//! warm night light does, and a gray white dims the whole screen. A black
//! above black lifts the darkest colors. Unlike `tint`, `levels` does not
//! turn the screen toward one color, so the colors stay apart as it warms
//! or dims them. A black above the white turns the channel over, which is
//! allowed: the filter is a line through the two colors, whichever way it
//! runs.
//!
//! At the defaults, 0,0,0 and 255,255,255, each channel is multiplied by 1
//! and added to 0, which IEEE 754 does exactly, so the table is the
//! identity byte for byte.
//!
//! References:
//! - ADR-1304 D8: the filter, its two parameters and their defaults, and the night and dim settings.
//! - ADR-1304 D21: the filter as that section describes it, chosen for the night light and the dim preset by its note of 2026-11-30.

use super::{Declaration, Given, Kind, Layer, Param};

pub(super) const DECLARATION: Declaration = Declaration {
    name: "levels",
    layer: Layer::Color,
    help: "Maps black and white to colors of its own, each channel on a line.",
    params: &[
        Param {
            name: "black",
            kind: Kind::Color,
            default: Some(Given::Color([0, 0, 0])),
            help: "the color black becomes",
        },
        Param {
            name: "white",
            kind: Kind::Color,
            default: Some(Given::Color([255, 255, 255])),
            help: "the color white becomes",
        },
    ],
};

/// The filter with its parameters set: each channel's output black and its
/// span, the white less the black, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Levels {
    black: [f64; 3],
    span: [f64; 3],
}

impl Levels {
    /// The filter for `values`, the black and then the white.
    pub(super) fn of(values: &[Given]) -> Option<Levels> {
        let (Some(Given::Color(black)), Some(Given::Color(white))) =
            (values.first(), values.get(1))
        else {
            return None;
        };
        let black = black.map(|c| f64::from(c) / 255.0);
        let white = white.map(|c| f64::from(c) / 255.0);
        let mut span = [0.0; 3];
        for ((s, w), b) in span.iter_mut().zip(white).zip(black) {
            *s = w - b;
        }
        Some(Levels { black, span })
    }

    pub(super) fn apply(&self, c: [f64; 3]) -> [f64; 3] {
        let mut out = c;
        for ((x, b), s) in out.iter_mut().zip(self.black).zip(self.span) {
            *x = b + *x * s;
        }
        out
    }
}

#[cfg(test)]
#[expect(clippy::panic, reason = "a test fails by panicking")]
mod tests {
    use super::super::{Given, Lookup, Map, Table, color};

    fn table(values: &[Given]) -> Table {
        let d = color("levels").unwrap_or_else(|| panic!("levels"));
        let m = Map::new(d, values).unwrap_or_else(|| panic!("{values:?}"));
        Table::build(&[m]).unwrap_or_else(|e| panic!("{e}"))
    }

    /// The color `px` maps to through `t`, as three channels.
    fn through(t: &Table, px: u32) -> [u32; 3] {
        let got = Lookup::new(t).unwrap_or_else(|e| panic!("{e}")).map(px);
        [got >> 16 & 0xff, got >> 8 & 0xff, got & 0xff]
    }

    fn black(rgb: [u8; 3]) -> Given {
        Given::Color(rgb)
    }

    fn white(rgb: [u8; 3]) -> Given {
        Given::Color(rgb)
    }

    // At its defaults the filter changes no color: its table is the
    // identity table byte for byte, whether the values are given or taken
    // from the declaration.
    #[test]
    fn the_defaults_are_the_identity() {
        let identity = Table::build(&[]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(table(&[black([0, 0, 0]), white([255, 255, 255])]), identity);
        assert_eq!(table(&[]), identity);
        let d = color("levels").unwrap_or_else(|| panic!("levels"));
        let m = Map::defaults(d).unwrap_or_else(|| panic!("levels"));
        assert_eq!(
            Table::build(&[m]).unwrap_or_else(|e| panic!("{e}")),
            identity
        );
    }

    // The night setting, white = 255,180,110: white becomes the warm
    // white, black stays black, red keeps its full value, and a middle
    // gray lands halfway in each channel. Each channel keeps its own
    // share, so pure green and pure blue lower by the white's shares and
    // stay green and blue.
    #[test]
    fn a_warm_white_lowers_green_and_blue_by_fixed_shares() {
        let t = table(&[black([0, 0, 0]), white([255, 180, 110])]);
        assert_eq!(through(&t, 0xffffff), [255, 180, 110], "white");
        assert_eq!(through(&t, 0x000000), [0, 0, 0], "black");
        assert_eq!(through(&t, 0xff0000), [255, 0, 0], "red");
        assert_eq!(through(&t, 0x00ff00), [0, 180, 0], "green");
        assert_eq!(through(&t, 0x0000ff), [0, 0, 110], "blue");
        // a gray of 128 lands at 128/255 of each channel of the white
        assert_eq!(through(&t, 0x808080), [128, 90, 55], "gray");
    }

    // The dim setting, white = 160,160,160, scales every channel by 160/255,
    // so the screen darkens and keeps its hues. A black of 40,40,40 lifts
    // black to that gray, and white then spans from it.
    #[test]
    fn a_gray_white_dims_and_a_lifted_black_raises_the_darkest_colors() {
        let t = table(&[black([0, 0, 0]), white([160, 160, 160])]);
        assert_eq!(through(&t, 0xffffff), [160, 160, 160], "white");
        assert_eq!(through(&t, 0xcd0000), [129, 0, 0], "legacy red");
        assert_eq!(through(&t, 0x000000), [0, 0, 0], "black");
        let t = table(&[black([40, 40, 40]), white([255, 255, 255])]);
        assert_eq!(through(&t, 0x000000), [40, 40, 40], "black");
        assert_eq!(through(&t, 0xffffff), [255, 255, 255], "white");
        // 40 + 128 × 215 / 255 is 147.9
        assert_eq!(through(&t, 0x808080), [148, 148, 148], "gray");
    }

    // A black above the white turns the channel over: black becomes the
    // black color and white the white color, whichever is lighter.
    #[test]
    fn a_black_above_the_white_turns_the_channel_over() {
        let t = table(&[black([255, 255, 255]), white([0, 0, 0])]);
        assert_eq!(through(&t, 0x000000), [255, 255, 255]);
        assert_eq!(through(&t, 0xffffff), [0, 0, 0]);
        assert_eq!(through(&t, 0x3399cc), [0xcc, 0x66, 0x33]);
    }
}
