//! Files of vtium's own tree that the tests and fixtures of vtium-config
//! read: files that the vtium package installs, fonts of the tests of
//! vtium's other crates, and the table of the font packages. vtium-config
//! names them here, and not by a path of its own, because it takes this
//! crate as a git dependency from another repository. cargo checks vtium's
//! repository out whole for that, so the paths below hold there too, and
//! the files are the ones of the revision that vtium-config is built with.
//!
//! Small files are here as their text. A folder of files, or a font that a
//! test hands to a program by its path, is here as its path.
//!
//! Only builds with `test-hooks` hold them.
//!
//! References:
//! - ADR-1515: code that only tests name stays out of the shipped build.

/// The path of the file or folder `$at` of the tree, from its root.
macro_rules! path {
    ($at:literal) => {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../", $at)
    };
}

/// The text of the file `$at` of the tree, from its root.
macro_rules! text {
    ($at:literal) => {
        include_str!(path!($at))
    };
}

/// The shaders of the preset `crt`, and `sharpen`, each by its filter's
/// name with its `.vtshader` file's text.
pub const SHADERS: [(&str, &str); 5] = [
    (
        "curvature",
        text!("crates/vtium/install/shaders/curvature.vtshader"),
    ),
    ("glow", text!("crates/vtium/install/shaders/glow.vtshader")),
    ("mask", text!("crates/vtium/install/shaders/mask.vtshader")),
    (
        "scanlines",
        text!("crates/vtium/install/shaders/scanlines.vtshader"),
    ),
    (
        "sharpen",
        text!("crates/vtium/install/shaders/sharpen.vtshader"),
    ),
];

/// The preset vtlook `amber`, a tint with no shader.
pub const AMBER: &str = text!("crates/vtium/install/looks/amber.vtlook");

/// vtium's own pointer file, `pointers.svg`.
pub const POINTERS: &str = path!("crates/vtium/install/pointers.svg");

/// The font sets that vtium's packages install, in a folder for each
/// category, and their layers in `layers`.
pub const FONT_SETS: &str = path!("data/font-sets");

/// The fonts that the font sets name, and the Arch package that installs
/// each.
pub const FONT_PACKAGES: &str = text!("tools/fonts/packages.tsv");

/// GNU Unifont, which draws every character of the Basic Multilingual
/// Plane.
pub const UNIFONT: &str = path!("crates/vtium-font/data/unifont.hex");

/// The bitmap font Terminus at 8×16 pixels, a BDF file.
pub const TERMINUS: &str = path!("crates/vtium-font/data/ter-u16n.bdf");

/// HarfBuzz's subset of Noto Sans Kannada UI: ka, ra and the virama, and
/// ra's below-base form.
pub const KANNADA: &str = path!(
    "crates/vtium-font-helper/tests/harfbuzz/fonts/3c96e7a303c58475a8c750bf4289bbe73784f37d.ttf"
);

/// A vtium.conf for a kiosk with a display group for its operator, which
/// docs/heads.md shows.
pub const KIOSK_ADMIN: &str = text!("docs/heads/kiosk-admin.conf");

/// A vtium.conf for three stations at one computer, each a display group
/// with its own monitor and keyboard, which docs/heads.md shows.
pub const STATIONS: &str = text!("docs/heads/stations.conf");
