//! What vtium-render's filters say about themselves: what each filter and
//! each of its parameters does, which vtium-config's Effects tab shows.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.

/// What the filter color-blind does, which vtium-config's Effects tab shows
/// beside it.
pub const COLOR_BLIND: &str = "Simulates a color vision deficiency, or corrects for it.";

/// What the parameter kind of the filter color-blind does, which
/// vtium-config's Effects tab shows beside it.
pub const COLOR_BLIND_KIND: &str = "the deficiency";

/// What the parameter mode of the filter color-blind does, which
/// vtium-config's Effects tab shows beside it.
pub const COLOR_BLIND_MODE: &str = "show it, or correct for it";

/// What the parameter amount of the filter color-blind does, which
/// vtium-config's Effects tab shows beside it.
pub const COLOR_BLIND_AMOUNT: &str = "how much of the result to show";

/// What the filter contrast does, which vtium-config's Effects tab shows
/// beside it.
pub const CONTRAST: &str = "Scales each channel's distance from middle gray, then shifts it.";

/// What the parameter contrast of the filter contrast does, which
/// vtium-config's Effects tab shows beside it.
pub const CONTRAST_CONTRAST: &str = "above 1 spreads the tones apart";

/// What the parameter brightness of the filter contrast does, which
/// vtium-config's Effects tab shows beside it.
pub const CONTRAST_BRIGHTNESS: &str = "added to each channel";

/// What the filter cube does, which vtium-config's Effects tab shows beside
/// it.
pub const CUBE: &str = "Maps each color through a table read from a .cube file.";

/// What the parameter file of the filter cube does, which vtium-config's
/// Effects tab shows beside it.
pub const CUBE_FILE: &str = "the color table it reads";

/// What the filter gamma does, which vtium-config's Effects tab shows
/// beside it.
pub const GAMMA: &str = "Raises each channel to the power 1 / gamma.";

/// What the parameter gamma of the filter gamma does, which vtium-config's
/// Effects tab shows beside it.
pub const GAMMA_GAMMA: &str = "above 1 lightens the middle tones";

/// What the filter levels does, which vtium-config's Effects tab shows
/// beside it.
pub const LEVELS: &str = "Maps black and white to colors of its own, each channel on a line.";

/// What the parameter black of the filter levels does, which vtium-config's
/// Effects tab shows beside it.
pub const LEVELS_BLACK: &str = "the color black becomes";

/// What the parameter white of the filter levels does, which vtium-config's
/// Effects tab shows beside it.
pub const LEVELS_WHITE: &str = "the color white becomes";

/// What the filter scanlines does, which vtium-config's Effects tab shows
/// beside it.
pub const SCANLINES: &str = "Darkens the last row of every period rows of the picture.";

/// What the parameter period of the filter scanlines does, which
/// vtium-config's Effects tab shows beside it.
pub const SCANLINES_PERIOD: &str = "rows from one line to the next";

/// What the parameter strength of the filter scanlines does, which
/// vtium-config's Effects tab shows beside it.
pub const SCANLINES_STRENGTH: &str = "how much each line darkens";

/// What the filter sharpen does, which vtium-config's Effects tab shows
/// beside it.
pub const SHARPEN: &str = "Sharpens edges against the four nearest pixels.";

/// What the parameter amount of the filter sharpen does, which
/// vtium-config's Effects tab shows beside it.
pub const SHARPEN_AMOUNT: &str = "how strongly";

/// What the filter mask does, which vtium-config's Effects tab shows beside
/// it.
pub const MASK: &str = "Multiplies the picture by a CRT's phosphor pattern.";

/// What the parameter kind of the filter mask does, which vtium-config's
/// Effects tab shows beside it.
pub const MASK_KIND: &str = "the pattern";

/// What the parameter strength of the filter mask does, which
/// vtium-config's Effects tab shows beside it.
pub const MASK_STRENGTH: &str = "how much the pattern darkens";

/// What the parameter size of the filter mask does, which vtium-config's
/// Effects tab shows beside it.
pub const MASK_SIZE: &str = "the pattern's scale on the panel";

/// What the filter curvature does, which vtium-config's Effects tab shows
/// beside it.
pub const CURVATURE: &str = "Bends the picture as a CRT's glass did.";

/// What the parameter horizontal of the filter curvature does, which
/// vtium-config's Effects tab shows beside it.
pub const CURVATURE_HORIZONTAL: &str = "how far the left and right sides bow";

/// What the parameter vertical of the filter curvature does, which
/// vtium-config's Effects tab shows beside it.
pub const CURVATURE_VERTICAL: &str = "how far the top and bottom bow";

/// What the parameter vignette of the filter curvature does, which
/// vtium-config's Effects tab shows beside it.
pub const CURVATURE_VIGNETTE: &str = "how much the corners darken";

/// What the filter glow does, which vtium-config's Effects tab shows beside
/// it.
pub const GLOW: &str = "Spreads light from bright pixels onto their neighbors.";

/// What the parameter strength of the filter glow does, which
/// vtium-config's Effects tab shows beside it.
pub const GLOW_STRENGTH: &str = "how much light the glow adds";

/// What the parameter radius of the filter glow does, which vtium-config's
/// Effects tab shows beside it.
pub const GLOW_RADIUS: &str = "how far the light spreads, in pixels";

/// What the parameter threshold of the filter glow does, which
/// vtium-config's Effects tab shows beside it.
pub const GLOW_THRESHOLD: &str = "how bright a pixel must be to glow";

/// What the filter crt does, which vtium-config's Effects tab shows beside
/// it.
pub const CRT: &str = "Draws the picture as a CRT: scanlines, a phosphor mask and a warp.";

/// What the parameter pitch-x of the filter crt does, which vtium-config's
/// Effects tab shows beside it.
pub const CRT_PITCH_X: &str = "pixels across one beam texel";

/// What the parameter pitch-y of the filter crt does, which vtium-config's
/// Effects tab shows beside it.
pub const CRT_PITCH_Y: &str = "pixels down one beam texel";

/// What the filter tint does, which vtium-config's Effects tab shows beside
/// it.
pub const TINT: &str = "Turns the screen toward one color, as a single-color phosphor.";

/// What the parameter color of the filter tint does, which vtium-config's
/// Effects tab shows beside it.
pub const TINT_COLOR: &str = "the phosphor's color";

/// What the parameter amount of the filter tint does, which vtium-config's
/// Effects tab shows beside it.
pub const TINT_AMOUNT: &str = "how far toward it";

/// What the parameter floor of the filter tint does, which vtium-config's
/// Effects tab shows beside it.
pub const TINT_FLOOR: &str = "how far dark colors rise above black";
