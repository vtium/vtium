//! The declarations of the spatial filters vtium knows by name:
//! `scanlines`, `sharpen`, `mask`, `curvature`, `glow` and `crt`. A reader
//! that has no shader folders, as the template, the docs' tests and the
//! fuzz target read, checks a section that names one against its
//! declaration here. A reader with the folders takes a filter's
//! declaration from its shader file's header, and the parameters here
//! match those headers, which a test of vtium-settings holds them to.
//!
//! `crt`, the port of Lottes's CRT shader, has no shader file, so its
//! declaration here is the only one vtium has: a vtlook that names it
//! reads, and vtium draws the rest of the vtlook without it. `crt`
//! declares only the two pitches the record's table names, since the rest
//! of its parameters are its port's to state. Each other declaration takes
//! its parameters from the record's table of the first filters.
//!
//! References:
//! - ADR-1304 D8: the spatial filters, their parameters, ranges and defaults; `crt` has no shader file, and `curvature` and `glow` gain parameters by its note of 2026-11-30.
//! - ADR-1304 D14: the help lines of scanlines and sharpen in the template.
//! - ADR-1304 D3, its note of 2026-11-28: a filter with no shader file reads in a vtlook and does nothing.

use super::{Declaration, Fixed, Given, Kind, Layer, Param};

const SCANLINES: Declaration = Declaration {
    name: "scanlines",
    layer: Layer::Spatial,
    help: "Darkens the last row of every period rows of the picture.",
    params: &[
        Param {
            name: "period",
            kind: Kind::Integer { min: 2, max: 8 },
            default: Some(Given::Integer(3)),
            help: "rows from one line to the next",
        },
        Param {
            name: "strength",
            kind: Kind::Number {
                min: Fixed::of(0, 0),
                max: Fixed::of(1, 0),
            },
            default: Some(Given::Number(Fixed::of(0, 3000))),
            help: "how much each line darkens",
        },
    ],
};

const SHARPEN: Declaration = Declaration {
    name: "sharpen",
    layer: Layer::Spatial,
    help: "Sharpens edges against the four nearest pixels.",
    params: &[Param {
        name: "amount",
        kind: Kind::Number {
            min: Fixed::of(0, 0),
            max: Fixed::of(2, 0),
        },
        default: Some(Given::Number(Fixed::of(0, 5000))),
        help: "how strongly",
    }],
};

const MASKS: &[&str] = &["grille", "grille-lite", "slot", "shadow"];

const MASK: Declaration = Declaration {
    name: "mask",
    layer: Layer::Spatial,
    help: "Multiplies the picture by a CRT's phosphor pattern.",
    params: &[
        Param {
            name: "kind",
            kind: Kind::Choice(MASKS),
            default: Some(Given::Choice("grille")),
            help: "the pattern",
        },
        Param {
            name: "strength",
            kind: Kind::Number {
                min: Fixed::of(0, 0),
                max: Fixed::of(1, 0),
            },
            default: Some(Given::Number(Fixed::of(0, 3000))),
            help: "how much the pattern darkens",
        },
        Param {
            name: "size",
            kind: Kind::Integer { min: 1, max: 4 },
            default: Some(Given::Integer(1)),
            help: "the pattern's scale on the panel",
        },
    ],
};

const CURVATURE: Declaration = Declaration {
    name: "curvature",
    layer: Layer::Spatial,
    help: "Bends the picture as a CRT's glass did.",
    params: &[
        Param {
            name: "horizontal",
            kind: Kind::Number {
                min: Fixed::of(0, 0),
                max: Fixed::of(0, 1000),
            },
            default: Some(Given::Number(Fixed::of(0, 310))),
            help: "how far the left and right sides bow",
        },
        Param {
            name: "vertical",
            kind: Kind::Number {
                min: Fixed::of(0, 0),
                max: Fixed::of(0, 1000),
            },
            default: Some(Given::Number(Fixed::of(0, 420))),
            help: "how far the top and bottom bow",
        },
        Param {
            name: "vignette",
            kind: Kind::Number {
                min: Fixed::of(0, 0),
                max: Fixed::of(1, 0),
            },
            default: Some(Given::Number(Fixed::of(0, 2500))),
            help: "how much the corners darken",
        },
    ],
};

const GLOW: Declaration = Declaration {
    name: "glow",
    layer: Layer::Spatial,
    help: "Spreads light from bright pixels onto their neighbors.",
    params: &[
        Param {
            name: "strength",
            kind: Kind::Number {
                min: Fixed::of(0, 0),
                max: Fixed::of(1, 0),
            },
            default: Some(Given::Number(Fixed::of(0, 3000))),
            help: "how much light the glow adds",
        },
        Param {
            name: "radius",
            kind: Kind::Integer { min: 1, max: 16 },
            default: Some(Given::Integer(4)),
            help: "how far the light spreads, in pixels",
        },
        Param {
            name: "threshold",
            kind: Kind::Number {
                min: Fixed::of(0, 0),
                max: Fixed::of(1, 0),
            },
            default: Some(Given::Number(Fixed::of(0, 5000))),
            help: "how bright a pixel must be to glow",
        },
    ],
};

const CRT: Declaration = Declaration {
    name: "crt",
    layer: Layer::Spatial,
    help: "Draws the picture as a CRT: scanlines, a phosphor mask and a warp.",
    params: &[
        Param {
            name: "pitch-x",
            kind: Kind::Integer { min: 1, max: 8 },
            default: Some(Given::Integer(1)),
            help: "pixels across one beam texel",
        },
        Param {
            name: "pitch-y",
            kind: Kind::Integer { min: 1, max: 8 },
            default: Some(Given::Integer(3)),
            help: "pixels down one beam texel",
        },
    ],
};

/// The spatial filters vtium knows by name, in the order a template lists
/// them.
pub const SPATIAL: &[&Declaration] = &[&SCANLINES, &SHARPEN, &MASK, &CURVATURE, &GLOW, &CRT];

/// The declaration of the spatial filter vtium knows by the name `name`.
pub fn spatial(name: &str) -> Option<&'static Declaration> {
    SPATIAL.iter().copied().find(|d| d.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every declaration is well formed and in the spatial layer, and the
    // list holds the filters the record names, in its order.
    #[test]
    fn each_spatial_declaration_is_well_formed() {
        for d in SPATIAL {
            assert_eq!(super::super::fault(d), None);
            assert_eq!(d.layer, Layer::Spatial, "{}", d.name);
        }
        let names: Vec<&str> = SPATIAL.iter().map(|d| d.name).collect();
        assert_eq!(
            names,
            ["scanlines", "sharpen", "mask", "curvature", "glow", "crt"]
        );
        assert_eq!(spatial("mask").map(|d| d.params.len()), Some(3));
        assert_eq!(spatial("gamma"), None);
    }

    // The defaults are the record's: scanlines every 3 rows at 0.3,
    // sharpen at 0.5, an aperture grille at 0.3, curvature's bow and
    // vignette, a glow of 0.3 over 4 pixels above half, and crt's 1 by 3
    // pitch.
    #[test]
    fn the_defaults_are_the_record_s() {
        let defaults = |name: &str| -> Vec<Option<Given>> {
            spatial(name)
                .map(|d| d.params.iter().map(|p| p.default).collect())
                .unwrap_or_default()
        };
        assert_eq!(
            defaults("scanlines"),
            [
                Some(Given::Integer(3)),
                Some(Given::Number(Fixed::of(0, 3000)))
            ]
        );
        assert_eq!(
            defaults("sharpen"),
            [Some(Given::Number(Fixed::of(0, 5000)))]
        );
        assert_eq!(
            defaults("mask"),
            [
                Some(Given::Choice("grille")),
                Some(Given::Number(Fixed::of(0, 3000))),
                Some(Given::Integer(1))
            ]
        );
        assert_eq!(
            defaults("curvature"),
            [
                Some(Given::Number(Fixed::of(0, 310))),
                Some(Given::Number(Fixed::of(0, 420))),
                Some(Given::Number(Fixed::of(0, 2500)))
            ]
        );
        assert_eq!(
            defaults("glow"),
            [
                Some(Given::Number(Fixed::of(0, 3000))),
                Some(Given::Integer(4)),
                Some(Given::Number(Fixed::of(0, 5000)))
            ]
        );
        assert_eq!(
            defaults("crt"),
            [Some(Given::Integer(1)), Some(Given::Integer(3))]
        );
    }
}
