//! What each screen verifies, and why it narrows its test configurations:
//! a row for each screen, which the screen reads by its name
//! ([`Screen::requirement`](crate::draw::Screen::requirement)). A row's
//! requirement names the rows of ADR-1000's tables and the numbered
//! decisions the screen verifies, as the screen's description, its
//! comments, its name and the records it cites give them; a screen they
//! give none for is an orphan. A row's reasons say why the screen draws on
//! a display of its own, in a font other than unifont, or on a grid wider
//! than 40 columns or taller than 25 rows. [`crate::trace::check`] holds
//! each row to its screen.
//!
//! References:
//! - ADR-1503 D11: each test case traces to a requirement, and a test case runs in every test configuration unless it states a reason.

use crate::trace::Narrowing;
use crate::trace::Requirement::{self, Orphan, Verifies};

/// A screen's row: its name, the requirements it verifies and why it
/// narrows its test configurations.
struct Trace {
    name: &'static str,
    requirement: Requirement,
    narrowing: Narrowing,
}

const fn t(name: &'static str, requirement: Requirement, narrowing: Narrowing) -> Trace {
    Trace {
        name,
        requirement,
        narrowing,
    }
}

/// The reasons `display`, `font` and `size`.
const fn n(
    display: Option<&'static str>,
    font: Option<&'static str>,
    size: Option<&'static str>,
) -> Narrowing {
    Narrowing {
        display,
        font,
        size,
    }
}

const NONE: Narrowing = Narrowing::NONE;

const EDGES_DISPLAY: &str = "a display a few pixels larger than the grid, turned each of four ways, to show where the grid sits on it (ADR-1310 D10)";
const BORDER_DISPLAY: &str = "a display larger than the grid, whose border the redraw, the pan and the copy must draw alike (ADR-1310 D6)";
const BORDER_DISPLAY_RIGHT: &str = "a display larger than the grid and turned right, whose border the redraw, the pan and the copy must draw alike (ADR-1310 D6)";
const SPARE_LINES: &str = "a display taller than the grid, whose spare lines show the rows of history above it, the border's color or the partial row (ADR-1310 D10, D12)";
const ONE_BIT: &str = "a 1-bit display, which draws each cell's colors lit or unlit (ADR-1301 D7)";
const POINTER_TURNED: &str =
    "a display turned right, which turns the pointer's picture with the text (ADR-1309 D8)";
const PANEL_320: &str = "the 320x240 panel, minspec's display floor (vtium/vtium#75)";
const PANEL_640: &str = "a 640x480 panel (vtium/vtium#75)";
const PANEL_320_ONE_BIT: &str = "the 320x240 panel as a 1-bit display, which draws each cell's colors lit or unlit (ADR-1301 D7)";
const PANEL_640_ONE_BIT: &str =
    "a 640x480 panel as a 1-bit display, which draws each cell's colors lit or unlit (ADR-1301 D7)";
const PICTURES_TURNED: &str = "a display turned right, 5 pixels wider and 3 taller than its grid, where the pictures turn with the text (ADR-1303 D3)";
const TURNED: &str =
    "a display turned right, where the text and what it holds turn together (ADR-1303 D3)";
const MASK_TURNED: &str = "a display turned right, where the mask's stripes keep to the display's own pixels (ADR-1304 D15)";
const LOGIN_DISPLAY: &str = "a display larger than the grid, as the login picture is placed on the whole display (ADR-1100 D17)";
const SLIDE_DISPLAY: &str =
    "a display taller than the grid, whose spare lines the rows slide through (ADR-1310 D5, D6)";
const SPRITES: &str = "sprites and spaces alone, in the cell of the outline font its baseline was drawn with, so the baseline judges the sprites alone";
const OUTLINE_TWIN: &str =
    "the outline test font set (ADR-1503 D9); its twin in unifont draws the same bytes";
const OUTLINE: &str =
    "text drawn from outline fonts, the test font set's (ADR-1503 D9), which the screen verifies";
const OUTLINE_PICTURES: &str =
    "the outline test font set (ADR-1503 D9), the font its baseline draws under the pictures";
const SHADER_CARD: &str =
    "the shader card, whose baseline is drawn in the outline test font set (ADR-1503 D9)";
const BIDI_FONTS: &str = "right-to-left text drawn from the test font set's Noto Sans Hebrew and Noto Sans Arabic (ADR-1004 D14)";
const INK: &str = "glyphs whose ink reaches past their cells by known amounts, in the ink test font and in DejaVu Sans Mono (ADR-1302 D1, ADR-1306 D1)";
const FONT_SET: &str = "a font set, whose own fonts the screen verifies (ADR-1200 D1)";
const PSF: &str = "the small display's PSF test font (vtium/vtium#75)";
const VITRIFIED: &str = "glyphs generated from a frit that names a PSF test font (ADR-1301 D2)";
const FLOOR: &str = "the built-in font alone, as vtium draws with no font file (ADR-1204 D1)";
const BUILTIN: &str =
    "GNU Unifont through the console's own face, which joins Arabic (ADR-1004 D6)";
const COLOR_SET: &str = "a vitrified set that holds color glyphs (vtium/vtium#23)";
const UNIFONT_AT: &str =
    "unifont at a whole multiple of its size, as a high-DPI display draws it (ADR-1202 D3)";
const SCRIPT_SOURCE: &str = "a frit whose script-source= line names a smaller font (ADR-1202 D12)";
const LARGE_CELL: &str = "the 3840x540 display's 24x54 cell, unifont tripled in it (ADR-1401 D5)";
const DISPLAY_800: &str =
    "the overlay fills the 800x480 display, 100 by 30 cells of unifont (ADR-1401 D5, D7)";
const DISPLAY_3840: &str =
    "the overlay fills the 3840x540 display's top band, 160 by 10 cells of 24x54 (ADR-1401 D5, D7)";
const SCHEME_TOP: &str = "the top of the 800x480 display, 100 cells wide, where the notice and the on-screen display's line draw (ADR-1401 D5)";
const PANIC_80: &str =
    "the panic screen at 80 by 25 cells, beside its twin at 40 by 25 (ADR-1401 D7)";
const GRID_320: &str = "the 320x240 panel's own grid, 40 by 30 cells of 8x8 (vtium/vtium#75)";
const GRID_640: &str = "the 640x480 panel's own grid, 80 by 30 cells of 8x16 (vtium/vtium#75)";
const BASELINE_SIZE: &str = "its baseline is drawn at this size, and fitting the screen to 40 by 25 cells needs a new baseline";

/// Every screen's row, in the report's order, under the module that
/// holds the screen.
const TRACES: &[Trace] = &[
    // grid.rs
    t(
        "blocks",
        Verifies(&["text.sprites"]),
        n(None, Some(SPRITES), Some(BASELINE_SIZE)),
    ),
    t(
        "blocks-spaced",
        Verifies(&["text.sprites"]),
        n(None, Some(SPRITES), Some(BASELINE_SIZE)),
    ),
    t(
        "edges",
        Verifies(&["platform.compositor", "ADR-1310 D10"]),
        n(Some(EDGES_DISPLAY), None, None),
    ),
    t(
        "edges-right",
        Verifies(&["platform.compositor", "ADR-1310 D10"]),
        n(Some(EDGES_DISPLAY), None, None),
    ),
    t(
        "edges-upside-down",
        Verifies(&["platform.compositor", "ADR-1310 D10"]),
        n(Some(EDGES_DISPLAY), None, None),
    ),
    t(
        "edges-left",
        Verifies(&["platform.compositor", "ADR-1310 D10"]),
        n(Some(EDGES_DISPLAY), None, None),
    ),
    t(
        "scroll-unifont",
        Verifies(&["ADR-1310 D6"]),
        n(Some(BORDER_DISPLAY), None, Some(BASELINE_SIZE)),
    ),
    t(
        "scroll-unifont-right",
        Verifies(&["ADR-1310 D6", "platform.compositor"]),
        n(Some(BORDER_DISPLAY_RIGHT), None, Some(BASELINE_SIZE)),
    ),
    t(
        "rows-above-alt",
        Verifies(&["DEC-1049", "ADR-1310 D10"]),
        n(Some(SPARE_LINES), None, Some(BASELINE_SIZE)),
    ),
    t(
        "rows-above-notice",
        Verifies(&["ADR-1310 D10"]),
        n(Some(SPARE_LINES), None, Some(BASELINE_SIZE)),
    ),
    t(
        "rows-above-ink",
        Verifies(&["ADR-1310 D10", "ADR-1306 D1"]),
        n(Some(SPARE_LINES), Some(INK), None),
    ),
    t(
        "rows-above-dhl",
        Verifies(&["ADR-1310 D10", "text.line-size"]),
        n(Some(SPARE_LINES), None, None),
    ),
    t(
        "rows-above-blank",
        Verifies(&["ADR-1310 D12"]),
        n(Some(SPARE_LINES), None, Some(BASELINE_SIZE)),
    ),
    t(
        "rows-above-fade",
        Verifies(&["ADR-1310 D12"]),
        n(Some(SPARE_LINES), None, Some(BASELINE_SIZE)),
    ),
    t(
        "centred-bars",
        Verifies(&["ADR-1310 D12"]),
        n(Some(SPARE_LINES), None, Some(BASELINE_SIZE)),
    ),
    // text.rs
    t("erase-pen", Verifies(&["ctl.bce"]), NONE),
    t("vs16-unifont", Verifies(&["text.vs-width"]), NONE),
    t(
        "vs16-wcwidth",
        Verifies(&["text.vs-width", "DEC-2027"]),
        NONE,
    ),
    t(
        "wide-deco-unifont",
        Verifies(&["sgr.underline-style", "sgr.strike", "ADR-1302 D5"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t("redraw-unifont", Orphan, n(None, None, Some(BASELINE_SIZE))),
    t(
        "ascii-unifont",
        Verifies(&["text.psf"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "bold-unifont",
        Verifies(&["sgr.bold"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "palette-unifont",
        Verifies(&["sgr.palette", "sgr.extended-color"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "inverse-unifont",
        Verifies(&["sgr.inverse"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "cjk-unifont",
        Verifies(&["text.grapheme"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "box-unifont",
        Verifies(&["text.sprites"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "underline-unifont",
        Verifies(&["sgr.underline-style", "sgr.underline-color"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    // pointer.rs
    t("link-hover-unifont", Verifies(&["osc.8"]), NONE),
    t(
        "link-hover-unifont-1bit",
        Verifies(&["osc.8", "ADR-1301 D7"]),
        n(Some(ONE_BIT), None, None),
    ),
    t("pointer-default", Verifies(&["window.pointer-shape"]), NONE),
    t("pointer-text", Verifies(&["window.pointer-shape"]), NONE),
    t("pointer-pointer", Verifies(&["window.pointer-shape"]), NONE),
    t(
        "pointer-crosshair",
        Verifies(&["window.pointer-shape"]),
        NONE,
    ),
    t("pointer-wait", Verifies(&["window.pointer-shape"]), NONE),
    t(
        "pointer-progress",
        Verifies(&["window.pointer-shape"]),
        NONE,
    ),
    t(
        "pointer-not-allowed",
        Verifies(&["window.pointer-shape"]),
        NONE,
    ),
    t("pointer-move", Verifies(&["window.pointer-shape"]), NONE),
    t(
        "pointer-ew-resize",
        Verifies(&["window.pointer-shape"]),
        NONE,
    ),
    t(
        "pointer-ns-resize",
        Verifies(&["window.pointer-shape"]),
        NONE,
    ),
    t("pointer-change", Verifies(&["window.pointer-shape"]), NONE),
    t(
        "pointer-file-default",
        Verifies(&["window.pointer-shape", "ADR-1309 D7"]),
        NONE,
    ),
    t(
        "pointer-file-text",
        Verifies(&["window.pointer-shape", "ADR-1309 D7"]),
        NONE,
    ),
    t(
        "pointer-file-pointer",
        Verifies(&["window.pointer-shape", "ADR-1309 D7"]),
        NONE,
    ),
    t(
        "pointer-file-crosshair",
        Verifies(&["window.pointer-shape", "ADR-1309 D7"]),
        NONE,
    ),
    t(
        "pointer-file-wait",
        Verifies(&["window.pointer-shape", "ADR-1309 D7"]),
        NONE,
    ),
    t(
        "pointer-file-progress",
        Verifies(&["window.pointer-shape", "ADR-1309 D7"]),
        NONE,
    ),
    t(
        "pointer-file-not-allowed",
        Verifies(&["window.pointer-shape", "ADR-1309 D7"]),
        NONE,
    ),
    t(
        "pointer-file-move",
        Verifies(&["window.pointer-shape", "ADR-1309 D7"]),
        NONE,
    ),
    t(
        "pointer-file-ew-resize",
        Verifies(&["window.pointer-shape", "ADR-1309 D7"]),
        NONE,
    ),
    t(
        "pointer-file-ns-resize",
        Verifies(&["window.pointer-shape", "ADR-1309 D7"]),
        NONE,
    ),
    t(
        "pointer-file-adwaita",
        Verifies(&["window.pointer-shape", "ADR-1309 D6"]),
        NONE,
    ),
    t(
        "pointer-file-turned",
        Verifies(&["window.pointer-shape", "ADR-1309 D7", "ADR-1309 D8"]),
        n(Some(POINTER_TURNED), None, None),
    ),
    t("link-overlay-unifont", Verifies(&["osc.8"]), NONE),
    t(
        "link-overlay-reverse-unifont",
        Verifies(&["osc.8", "DEC-5"]),
        NONE,
    ),
    t("link-overlay-cut-unifont", Verifies(&["osc.8"]), NONE),
    t(
        "link-hints-unifont",
        Verifies(&["osc.8"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "link-hints-unifont-1bit",
        Verifies(&["osc.8", "ADR-1301 D7"]),
        n(Some(ONE_BIT), None, Some(BASELINE_SIZE)),
    ),
    t(
        "link-hints-typed-unifont",
        Verifies(&["osc.8"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    // text.rs
    t(
        "strike-unifont",
        Verifies(&["sgr.strike"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "conceal-unifont",
        Verifies(&["sgr.conceal"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "rapid-blink-shown-unifont",
        Verifies(&["sgr.blink", "sgr.rapid-blink"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "rapid-blink-hidden-unifont",
        Verifies(&["sgr.blink", "sgr.rapid-blink"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "script-unifont",
        Verifies(&["sgr.script", "ADR-1202 D8"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "script-unifont-2x",
        Verifies(&["sgr.script", "ADR-1202 D3", "ADR-1202 D8"]),
        n(None, Some(UNIFONT_AT), Some(BASELINE_SIZE)),
    ),
    t(
        "underline-unifont-2x",
        Verifies(&["sgr.underline-style", "sgr.underline-color"]),
        n(None, Some(UNIFONT_AT), Some(BASELINE_SIZE)),
    ),
    t(
        "script-unifont-3x",
        Verifies(&["sgr.script", "ADR-1202 D3", "ADR-1202 D8"]),
        n(None, Some(UNIFONT_AT), Some(BASELINE_SIZE)),
    ),
    t(
        "script-source",
        Verifies(&["sgr.script", "ADR-1202 D3", "ADR-1202 D12", "ADR-1202 D8"]),
        n(None, Some(SCRIPT_SOURCE), Some(BASELINE_SIZE)),
    ),
    t(
        "overline-unifont",
        Verifies(&["sgr.overline"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "deco-config-unifont",
        Verifies(&["sgr.underline-color"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "deco-force-unifont",
        Verifies(&["sgr.underline-color"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "combining-unifont",
        Verifies(&["text.grapheme"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "mosaic-unifont",
        Verifies(&["text.sprites"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "legacy-unifont",
        Verifies(&["text.sprites", "ADR-1209 D1"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "emoji-unifont",
        Verifies(&["text.grapheme", "text.vs-width"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "emoji-rgba",
        Verifies(&["text.emoji", "text.vitrify", "ADR-1302 D5"]),
        n(None, Some(COLOR_SET), Some(BASELINE_SIZE)),
    ),
    t(
        "emoji-rgba-marks",
        Verifies(&["text.emoji", "ADR-1302 D5", "ADR-1306 D4"]),
        n(None, Some(COLOR_SET), None),
    ),
    // small.rs
    t(
        "small-320x240",
        Verifies(&["text.psf"]),
        n(Some(PANEL_320), Some(PSF), Some(GRID_320)),
    ),
    t(
        "small-640x480",
        Verifies(&["text.psf"]),
        n(Some(PANEL_640), Some(PSF), Some(GRID_640)),
    ),
    t(
        "small-320x240-1bit",
        Verifies(&["text.psf", "ADR-1301 D7"]),
        n(Some(PANEL_320_ONE_BIT), Some(PSF), Some(GRID_320)),
    ),
    t(
        "small-640x480-1bit",
        Verifies(&["text.psf", "ADR-1301 D7"]),
        n(Some(PANEL_640_ONE_BIT), Some(PSF), Some(GRID_640)),
    ),
    t(
        "palette-unifont-1bit",
        Verifies(&["sgr.palette", "sgr.extended-color", "ADR-1301 D7"]),
        n(Some(ONE_BIT), None, Some(BASELINE_SIZE)),
    ),
    t(
        "underline-unifont-1bit",
        Verifies(&["sgr.underline-style", "sgr.underline-color", "ADR-1301 D7"]),
        n(Some(ONE_BIT), None, Some(BASELINE_SIZE)),
    ),
    t(
        "legacy-unifont-1bit",
        Verifies(&["text.sprites", "ADR-1209 D1", "ADR-1301 D7"]),
        n(Some(ONE_BIT), None, Some(BASELINE_SIZE)),
    ),
    t(
        "light-theme-1bit",
        Verifies(&["color.dynamic.set", "ADR-1301 D7"]),
        n(Some(ONE_BIT), None, None),
    ),
    t(
        "vitrified-320x240",
        Verifies(&["text.vitrify", "ADR-1301 D2", "ADR-1204 D1", "ADR-1204 D2"]),
        n(None, Some(VITRIFIED), Some(GRID_320)),
    ),
    t(
        "vitrified-640x480",
        Verifies(&[
            "text.vitrify",
            "ADR-1301 D2",
            "ADR-1204 D1",
            "ADR-1204 D2",
            "ADR-1204 D5",
        ]),
        n(Some(PANEL_640), Some(VITRIFIED), Some(GRID_640)),
    ),
    t(
        "builtin-floor",
        Verifies(&["ADR-1204 D1"]),
        n(Some(PANEL_640), Some(FLOOR), Some(GRID_640)),
    ),
    // overlays.rs
    t("osd-full", Verifies(&["ADR-1401 D5"]), NONE),
    t("osd-minimal", Verifies(&["ADR-1401 D5"]), NONE),
    t(
        "notice-no-keyboard-800x480",
        Verifies(&["ADR-1401 D8"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "notice-anti-lockout-800x480",
        Verifies(&["platform.heads.guards", "ADR-1401 D9"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "notice-rescue-800x480",
        Verifies(&["platform.heads.rescue-key", "ADR-1401 D9"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "notice-rescue-no-head-800x480",
        Verifies(&["platform.heads.rescue-key", "ADR-1401 D9"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "notice-oneshot-800x480",
        Orphan,
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "notice-trial-800x480",
        Verifies(&["ADR-1401 D12"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "notice-no-console-opened-800x480",
        Verifies(&["ADR-1401 D5"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "notice-head-file-800x480",
        Verifies(&["ADR-1401 D7", "ADR-1403 D3"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "notice-head-file-two-800x480",
        Verifies(&["ADR-1401 D7", "ADR-1403 D3"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "osd-full-800x480",
        Verifies(&["ADR-1401 D5"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "identify-full-800x480",
        Verifies(&["ADR-1401 D12"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "osd-full-other-800x480",
        Verifies(&["ADR-1401 D5"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "osd-minimal-800x480",
        Verifies(&["ADR-1401 D5"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "osd-minimal-other-800x480",
        Verifies(&["ADR-1401 D5"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "osd-full-notice-800x480",
        Verifies(&["ADR-1401 D5", "ADR-1401 D7"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "osd-minimal-notice-800x480",
        Verifies(&["ADR-1401 D5", "ADR-1401 D7"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "notices-four-800x480",
        Verifies(&["ADR-1401 D7"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "panic-800x480",
        Verifies(&["ADR-1401 D7"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "notice-alone-partly-800x480",
        Verifies(&["ADR-1401 D7", "ADR-1401 D9", "ADR-1403 D3"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "notice-alone-stopped-800x480",
        Verifies(&["platform.heads.policy", "ADR-1401 D1"]),
        n(None, None, Some(DISPLAY_800)),
    ),
    t(
        "notice-no-keyboard-3840x540",
        Verifies(&["ADR-1401 D8"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "notice-anti-lockout-3840x540",
        Verifies(&["platform.heads.guards", "ADR-1401 D9"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "notice-rescue-3840x540",
        Verifies(&["platform.heads.rescue-key", "ADR-1401 D9"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "notice-rescue-no-head-3840x540",
        Verifies(&["platform.heads.rescue-key", "ADR-1401 D9"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "notice-oneshot-3840x540",
        Orphan,
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "notice-no-console-opened-3840x540",
        Verifies(&["ADR-1401 D5"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "notice-head-file-3840x540",
        Verifies(&["ADR-1401 D7", "ADR-1403 D3"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "notice-head-file-two-3840x540",
        Verifies(&["ADR-1401 D7", "ADR-1403 D3"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "osd-full-3840x540",
        Verifies(&["ADR-1401 D5"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "osd-full-other-3840x540",
        Verifies(&["ADR-1401 D5"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "osd-minimal-3840x540",
        Verifies(&["ADR-1401 D5"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "osd-minimal-other-3840x540",
        Verifies(&["ADR-1401 D5"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "osd-full-notice-3840x540",
        Verifies(&["ADR-1401 D5", "ADR-1401 D7"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "osd-minimal-notice-3840x540",
        Verifies(&["ADR-1401 D5", "ADR-1401 D7"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "notices-four-3840x540",
        Verifies(&["ADR-1401 D7"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "panic-3840x540",
        Verifies(&["ADR-1401 D7"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "notice-alone-partly-3840x540",
        Verifies(&["ADR-1401 D7", "ADR-1401 D9", "ADR-1403 D3"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t(
        "notice-alone-stopped-3840x540",
        Verifies(&["platform.heads.policy", "ADR-1401 D1"]),
        n(None, Some(LARGE_CELL), Some(DISPLAY_3840)),
    ),
    t("panic-320x240", Verifies(&["ADR-1401 D7"]), NONE),
    t(
        "panic-640x400",
        Verifies(&["ADR-1401 D7"]),
        n(None, None, Some(PANIC_80)),
    ),
    t("panic-one-320x400", Verifies(&["ADR-1401 D7"]), NONE),
    t(
        "panic-images-640x400",
        Verifies(&["ADR-1401 D7"]),
        n(None, None, Some(PANIC_80)),
    ),
    t("panic-images-one-320x400", Verifies(&["ADR-1401 D7"]), NONE),
    t(
        "scheme-light-notice",
        Verifies(&["ADR-1401 D5"]),
        n(None, None, Some(SCHEME_TOP)),
    ),
    t(
        "scheme-light-osd",
        Verifies(&["ADR-1401 D5"]),
        n(None, None, Some(SCHEME_TOP)),
    ),
    t(
        "scheme-dark-notice",
        Verifies(&["ADR-1401 D5"]),
        n(None, None, Some(SCHEME_TOP)),
    ),
    t(
        "scheme-dark-osd",
        Verifies(&["ADR-1401 D5"]),
        n(None, None, Some(SCHEME_TOP)),
    ),
    t(
        "scheme-color-blind-safe-notice",
        Verifies(&["ADR-1401 D5"]),
        n(None, None, Some(SCHEME_TOP)),
    ),
    t(
        "scheme-color-blind-safe-osd",
        Verifies(&["ADR-1401 D5"]),
        n(None, None, Some(SCHEME_TOP)),
    ),
    // images.rs
    t(
        "pictures-kitty",
        Verifies(&[
            "image.kitty",
            "image.compositor",
            "ADR-1100 D4",
            "ADR-1100 D5",
            "ADR-1303 D2",
        ]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "pictures-kitty-right",
        Verifies(&["image.kitty", "image.compositor", "ADR-1303 D3"]),
        n(Some(PICTURES_TURNED), None, Some(BASELINE_SIZE)),
    ),
    t(
        "pictures-selection",
        Verifies(&[
            "image.kitty",
            "image.compositor",
            "clipboard.selection",
            "ADR-1100 D4",
        ]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "pictures-sixel",
        Verifies(&["image.sixel", "image.compositor", "ADR-1100 D8"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "pictures-budget",
        Verifies(&[
            "image.kitty",
            "image.compositor",
            "ADR-1100 D5",
            "ADR-1303 D2",
        ]),
        NONE,
    ),
    t(
        "pictures-tiled",
        Verifies(&["image.kitty", "image.compositor", "ADR-1303 D2"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    // isolated.rs
    t(
        "pictures-kitty-below-backgrounds",
        Verifies(&["image.kitty", "image.compositor", "ADR-1100 D4"]),
        NONE,
    ),
    t(
        "pictures-kitty-below-text",
        Verifies(&["image.kitty", "image.compositor", "ADR-1100 D4"]),
        NONE,
    ),
    t(
        "pictures-kitty-above-text",
        Verifies(&["image.kitty", "image.compositor", "ADR-1100 D4"]),
        NONE,
    ),
    t(
        "pictures-kitty-half-transparent",
        Verifies(&["image.kitty", "image.compositor", "ADR-1100 D4"]),
        NONE,
    ),
    t(
        "pictures-kitty-half-transparent-over-opaque",
        Verifies(&["image.kitty", "image.compositor", "ADR-1100 D4"]),
        NONE,
    ),
    t(
        "pictures-selection-below-backgrounds",
        Verifies(&[
            "image.kitty",
            "image.compositor",
            "clipboard.selection",
            "ADR-1100 D4",
        ]),
        NONE,
    ),
    t(
        "pictures-selection-below-text",
        Verifies(&[
            "image.kitty",
            "image.compositor",
            "clipboard.selection",
            "ADR-1100 D4",
        ]),
        NONE,
    ),
    t(
        "pictures-selection-above-text",
        Verifies(&[
            "image.kitty",
            "image.compositor",
            "clipboard.selection",
            "ADR-1100 D4",
        ]),
        NONE,
    ),
    t(
        "pictures-selection-half-transparent",
        Verifies(&[
            "image.kitty",
            "image.compositor",
            "clipboard.selection",
            "ADR-1100 D4",
        ]),
        NONE,
    ),
    t(
        "pictures-selection-edge",
        Verifies(&[
            "image.kitty",
            "image.compositor",
            "clipboard.selection",
            "ADR-1100 D4",
        ]),
        NONE,
    ),
    t(
        "pictures-kitty-shrunk",
        Verifies(&["image.kitty", "image.compositor", "ADR-1303 D2"]),
        NONE,
    ),
    t(
        "pictures-kitty-grown",
        Verifies(&["image.kitty", "image.compositor", "ADR-1303 D2"]),
        NONE,
    ),
    t(
        "pictures-kitty-fitted",
        Verifies(&["image.kitty", "image.compositor", "ADR-1303 D2"]),
        NONE,
    ),
    t(
        "pictures-kitty-half-transparent-scaled",
        Verifies(&["image.kitty", "image.compositor", "ADR-1303 D2"]),
        NONE,
    ),
    // outline.rs
    t(
        "ascii",
        Verifies(&["text.outline"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "bold",
        Verifies(&["sgr.bold", "sgr.italic", "text.outline", "ADR-1306 D12"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "palette",
        Verifies(&["sgr.palette", "sgr.extended-color"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "inverse",
        Verifies(&["sgr.inverse"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "box",
        Verifies(&["text.sprites"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "underline",
        Verifies(&["sgr.underline-style", "sgr.underline-color"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "underline-spaces",
        Verifies(&["sgr.underline-style", "sgr.strike", "sgr.overline"]),
        n(None, Some(OUTLINE), None),
    ),
    t(
        "strike",
        Verifies(&["sgr.strike"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "conceal",
        Verifies(&["sgr.conceal"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "overline",
        Verifies(&["sgr.overline"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "deco-config",
        Verifies(&["sgr.underline-color"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "deco-force",
        Verifies(&["sgr.underline-color"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "combining",
        Verifies(&["text.grapheme", "ADR-1306 D1", "ADR-1306 D2"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "mosaic",
        Verifies(&["text.sprites"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "legacy",
        Verifies(&["text.sprites", "ADR-1209 D1"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "emoji-mono",
        Verifies(&["text.outline", "ADR-1204 D2", "ADR-1204 D5"]),
        n(None, Some(OUTLINE), Some(BASELINE_SIZE)),
    ),
    t(
        "redraw",
        Orphan,
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "cjk",
        Verifies(&["text.grapheme"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "emoji",
        Verifies(&["text.emoji", "text.vs-width"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "vs16",
        Verifies(&["text.vs-width", "text.emoji"]),
        n(None, Some(OUTLINE_TWIN), None),
    ),
    t(
        "wide-deco",
        Verifies(&["sgr.underline-style", "sgr.strike", "ADR-1302 D5"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "osd",
        Verifies(&["ADR-1401 D5"]),
        n(None, Some(OUTLINE), Some(BASELINE_SIZE)),
    ),
    t(
        "mosaic-spaced-12",
        Verifies(&["text.sprites", "ADR-1302 D13"]),
        n(None, Some(OUTLINE), Some(BASELINE_SIZE)),
    ),
    t(
        "mosaic-spaced-30",
        Verifies(&["text.sprites", "ADR-1302 D13"]),
        n(None, Some(OUTLINE), Some(BASELINE_SIZE)),
    ),
    t(
        "emoji-spaced-12",
        Verifies(&["text.emoji", "ADR-1302 D13", "ADR-1306 D1", "ADR-1306 D8"]),
        n(None, Some(OUTLINE), Some(BASELINE_SIZE)),
    ),
    t(
        "emoji-spaced-30",
        Verifies(&["text.emoji", "ADR-1302 D13", "ADR-1306 D1", "ADR-1306 D8"]),
        n(None, Some(OUTLINE), Some(BASELINE_SIZE)),
    ),
    // images.rs
    t(
        "img-bands",
        Verifies(&["image.kitty", "image.compositor", "ADR-1100 D4"]),
        n(None, Some(OUTLINE_PICTURES), Some(BASELINE_SIZE)),
    ),
    t(
        "kitty-bands",
        Verifies(&["image.kitty", "image.compositor"]),
        n(None, Some(OUTLINE_PICTURES), Some(BASELINE_SIZE)),
    ),
    t(
        "img-sixel",
        Verifies(&["image.sixel", "image.compositor", "ADR-1100 D3"]),
        n(None, Some(OUTLINE_PICTURES), Some(BASELINE_SIZE)),
    ),
    t(
        "sixel-vte",
        Verifies(&["image.sixel", "image.compositor"]),
        n(None, Some(OUTLINE_PICTURES), Some(BASELINE_SIZE)),
    ),
    t(
        "img-scale",
        Verifies(&["image.kitty", "image.compositor"]),
        n(None, Some(OUTLINE_PICTURES), Some(BASELINE_SIZE)),
    ),
    t(
        "img-region",
        Verifies(&["image.kitty", "image.sixel", "ADR-1100 D8", "ADR-1100 D3"]),
        n(None, Some(OUTLINE_PICTURES), Some(BASELINE_SIZE)),
    ),
    t(
        "img-rotated",
        Verifies(&["image.kitty", "image.compositor", "platform.compositor"]),
        n(Some(TURNED), Some(OUTLINE_PICTURES), None),
    ),
    t(
        "img-moves",
        Verifies(&["image.kitty", "image.compositor"]),
        n(None, Some(OUTLINE_PICTURES), Some(BASELINE_SIZE)),
    ),
    t(
        "img-banner-bg",
        Verifies(&["image.kitty", "image.compositor"]),
        n(None, Some(OUTLINE_PICTURES), Some(BASELINE_SIZE)),
    ),
    t(
        "img-banner-text",
        Verifies(&["image.kitty", "image.compositor"]),
        n(None, Some(OUTLINE_PICTURES), Some(BASELINE_SIZE)),
    ),
    t(
        "img-ed2",
        Verifies(&[
            "image.sixel",
            "image.kitty",
            "image.compositor",
            "ADR-1100 D8",
        ]),
        n(None, Some(OUTLINE_PICTURES), Some(BASELINE_SIZE)),
    ),
    t(
        "kitty-text",
        Verifies(&["image.kitty", "image.compositor"]),
        n(None, Some(OUTLINE_PICTURES), Some(BASELINE_SIZE)),
    ),
    t(
        "kitty-banner-bg",
        Verifies(&["image.kitty", "image.compositor"]),
        n(None, Some(OUTLINE_PICTURES), Some(BASELINE_SIZE)),
    ),
    t(
        "kitty-banner-text",
        Verifies(&["image.kitty", "image.compositor"]),
        n(None, Some(OUTLINE_PICTURES), Some(BASELINE_SIZE)),
    ),
    // font_sets.rs
    t(
        "scripts-indic",
        Verifies(&["text.grapheme", "ADR-1006 D1"]),
        n(None, Some(FONT_SET), Some(BASELINE_SIZE)),
    ),
    t(
        "scripts-arabic",
        Verifies(&["text.bidi"]),
        n(None, Some(FONT_SET), Some(BASELINE_SIZE)),
    ),
    t(
        "ligatures",
        Verifies(&["text.ligatures", "ADR-1308 D8"]),
        n(None, Some(FONT_SET), None),
    ),
    t(
        "ligatures-off",
        Verifies(&["text.ligatures", "ADR-1308 D8"]),
        n(None, Some(FONT_SET), None),
    ),
    t(
        "block-fill-dejavu",
        Verifies(&["ADR-1200 D1"]),
        n(None, Some(FONT_SET), None),
    ),
    t(
        "block-fill-iosevka",
        Verifies(&["ADR-1200 D1"]),
        n(None, Some(FONT_SET), None),
    ),
    t(
        "proportional",
        Verifies(&["ADR-1311 D1", "ADR-1302 D7"]),
        n(None, Some(FONT_SET), None),
    ),
    t(
        "frit-arabic",
        Verifies(&["ADR-1200 D1", "ADR-1302 D13"]),
        n(None, Some(FONT_SET), Some(BASELINE_SIZE)),
    ),
    t(
        "frit-hebrew",
        Verifies(&["ADR-1200 D1", "ADR-1302 D13"]),
        n(None, Some(FONT_SET), Some(BASELINE_SIZE)),
    ),
    t(
        "frit-indic",
        Verifies(&["ADR-1200 D1", "ADR-1302 D13"]),
        n(None, Some(FONT_SET), Some(BASELINE_SIZE)),
    ),
    t(
        "frit-kannada-syllables",
        Verifies(&["ADR-1200 D1", "ADR-1302 D13", "ADR-1203 D3", "ADR-1203 D4"]),
        n(None, Some(FONT_SET), Some(BASELINE_SIZE)),
    ),
    t(
        "frit-thai-lao",
        Verifies(&["ADR-1200 D1", "ADR-1302 D13"]),
        n(None, Some(FONT_SET), Some(BASELINE_SIZE)),
    ),
    t(
        "frit-vietnamese",
        Verifies(&["ADR-1200 D1", "ADR-1302 D13"]),
        n(None, Some(FONT_SET), Some(BASELINE_SIZE)),
    ),
    t(
        "frit-cjk-jp",
        Verifies(&["ADR-1200 D1"]),
        n(None, Some(FONT_SET), Some(BASELINE_SIZE)),
    ),
    t(
        "frit-cjk-tc",
        Verifies(&["ADR-1200 D1"]),
        n(None, Some(FONT_SET), Some(BASELINE_SIZE)),
    ),
    t(
        "frit-cjk-kr",
        Verifies(&["ADR-1200 D1"]),
        n(None, Some(FONT_SET), Some(BASELINE_SIZE)),
    ),
    // lines.rs
    t("lines-dwl-unifont", Verifies(&["text.line-size"]), NONE),
    t(
        "lines-dwl",
        Verifies(&["text.line-size"]),
        n(None, Some(OUTLINE_TWIN), None),
    ),
    t("lines-dhl-unifont", Verifies(&["text.line-size"]), NONE),
    t(
        "lines-dhl",
        Verifies(&["text.line-size"]),
        n(None, Some(OUTLINE_TWIN), None),
    ),
    t(
        "lines-deco-unifont",
        Verifies(&["text.line-size", "sgr.underline-style", "sgr.strike"]),
        n(None, None, Some(BASELINE_SIZE)),
    ),
    t(
        "lines-deco",
        Verifies(&["text.line-size", "sgr.underline-style", "sgr.strike"]),
        n(None, Some(OUTLINE_TWIN), Some(BASELINE_SIZE)),
    ),
    t(
        "lines-mixed-unifont",
        Verifies(&["text.line-size", "clipboard.selection"]),
        NONE,
    ),
    t(
        "lines-mixed",
        Verifies(&["text.line-size", "clipboard.selection"]),
        n(None, Some(OUTLINE_TWIN), None),
    ),
    t(
        "lines-cursor-dwl-unifont",
        Verifies(&["text.line-size", "cursor.style"]),
        NONE,
    ),
    t(
        "lines-cursor-dwl",
        Verifies(&["text.line-size", "cursor.style"]),
        n(None, Some(OUTLINE_TWIN), None),
    ),
    t(
        "lines-cursor-dhl-top-unifont",
        Verifies(&["text.line-size", "cursor.style"]),
        NONE,
    ),
    t(
        "lines-cursor-dhl-top",
        Verifies(&["text.line-size", "cursor.style"]),
        n(None, Some(OUTLINE_TWIN), None),
    ),
    t(
        "lines-cursor-dhl-bottom-unifont",
        Verifies(&["text.line-size", "cursor.style"]),
        NONE,
    ),
    t(
        "lines-cursor-dhl-bottom",
        Verifies(&["text.line-size", "cursor.style"]),
        n(None, Some(OUTLINE_TWIN), None),
    ),
    t("runs-scale-unifont", Verifies(&["text.kitty-sizing"]), NONE),
    t(
        "runs-scale",
        Verifies(&["text.kitty-sizing"]),
        n(None, Some(OUTLINE_TWIN), None),
    ),
    t(
        "runs-fraction-unifont",
        Verifies(&["text.kitty-sizing"]),
        NONE,
    ),
    t(
        "runs-fraction",
        Verifies(&["text.kitty-sizing"]),
        n(None, Some(OUTLINE_TWIN), None),
    ),
    t(
        "runs-decorations-unifont",
        Verifies(&["text.kitty-sizing", "sgr.underline-style"]),
        NONE,
    ),
    t(
        "runs-decorations",
        Verifies(&["text.kitty-sizing", "sgr.underline-style"]),
        n(None, Some(OUTLINE_TWIN), None),
    ),
    t(
        "lines-emoji",
        Verifies(&["text.line-size", "text.emoji"]),
        n(None, Some(OUTLINE), None),
    ),
    t(
        "lines-marks",
        Verifies(&["text.line-size", "text.grapheme"]),
        n(None, Some(OUTLINE), None),
    ),
    t(
        "lines-arabic",
        Verifies(&["text.line-size", "text.bidi"]),
        n(None, Some(OUTLINE), None),
    ),
    t(
        "lines-indic",
        Verifies(&["text.line-size", "text.grapheme"]),
        n(None, Some(FONT_SET), None),
    ),
    t(
        "lines-graphics",
        Verifies(&["text.line-size", "text.sprites", "text.charsets"]),
        n(None, Some(OUTLINE_TWIN), None),
    ),
    t(
        "lines-graphics-unifont",
        Verifies(&["text.line-size", "text.sprites", "text.charsets"]),
        NONE,
    ),
    t(
        "lines-powerline",
        Verifies(&["text.line-size", "text.font-merge"]),
        n(None, Some(FONT_SET), None),
    ),
    // font_sets.rs
    t(
        "glyph-fit",
        Verifies(&["text.font-merge"]),
        n(None, Some(FONT_SET), None),
    ),
    t(
        "glyph-fit-spaced",
        Verifies(&["text.font-merge", "ADR-1302 D13"]),
        n(None, Some(FONT_SET), None),
    ),
    t(
        "bitmap-outline",
        Verifies(&["text.outline", "ADR-1200 D1"]),
        n(None, Some(FONT_SET), None),
    ),
    t(
        "bitmap-outline-smooth",
        Verifies(&["text.outline", "ADR-1200 D1"]),
        n(None, Some(FONT_SET), None),
    ),
    // login.rs
    t(
        "login-cover",
        Verifies(&["image.login", "ADR-1100 D17"]),
        n(None, Some(OUTLINE_PICTURES), None),
    ),
    t(
        "login-contain",
        Verifies(&["image.login", "ADR-1100 D17"]),
        n(
            Some(LOGIN_DISPLAY),
            Some(OUTLINE_PICTURES),
            Some(BASELINE_SIZE),
        ),
    ),
    t(
        "login-rotated",
        Verifies(&["image.login", "ADR-1100 D17"]),
        n(Some(TURNED), Some(OUTLINE_PICTURES), None),
    ),
    t(
        "login-banner",
        Verifies(&["image.login", "ADR-1100 D17"]),
        n(
            Some(LOGIN_DISPLAY),
            Some(OUTLINE_PICTURES),
            Some(BASELINE_SIZE),
        ),
    ),
    t(
        "login-contain-top-left",
        Verifies(&["image.login", "ADR-1100 D17"]),
        n(
            Some(LOGIN_DISPLAY),
            Some(OUTLINE_PICTURES),
            Some(BASELINE_SIZE),
        ),
    ),
    t(
        "login-contain-right",
        Verifies(&["image.login", "ADR-1100 D17"]),
        n(
            Some(LOGIN_DISPLAY),
            Some(OUTLINE_PICTURES),
            Some(BASELINE_SIZE),
        ),
    ),
    t(
        "login-contain-bottom",
        Verifies(&["image.login", "ADR-1100 D17"]),
        n(
            Some(LOGIN_DISPLAY),
            Some(OUTLINE_PICTURES),
            Some(BASELINE_SIZE),
        ),
    ),
    t(
        "login-cover-top",
        Verifies(&["image.login", "ADR-1100 D17"]),
        n(None, Some(OUTLINE_PICTURES), None),
    ),
    t(
        "login-none-bottom-left",
        Verifies(&["image.login", "ADR-1100 D17"]),
        n(None, Some(OUTLINE_PICTURES), None),
    ),
    t(
        "login-scale-bottom-right",
        Verifies(&["image.login", "ADR-1100 D17"]),
        n(
            Some(LOGIN_DISPLAY),
            Some(OUTLINE_PICTURES),
            Some(BASELINE_SIZE),
        ),
    ),
    t(
        "login-banner-bottom-right",
        Verifies(&["image.login", "ADR-1100 D17"]),
        n(
            Some(LOGIN_DISPLAY),
            Some(OUTLINE_PICTURES),
            Some(BASELINE_SIZE),
        ),
    ),
    t(
        "login-rotated-scale",
        Verifies(&["image.login", "ADR-1100 D17"]),
        n(Some(TURNED), Some(OUTLINE_PICTURES), None),
    ),
    // looks.rs
    t("look-amber", Verifies(&["ADR-1304 D2"]), NONE),
    t("look-deuteranopia", Verifies(&["ADR-1304 D2"]), NONE),
    t(
        "look-amber-floor",
        Verifies(&["ADR-1304 D2", "ADR-1304 D21"]),
        NONE,
    ),
    t("look-green", Verifies(&["ADR-1304 D2"]), NONE),
    t("look-white", Verifies(&["ADR-1304 D2"]), NONE),
    t(
        "look-cube-sepia",
        Verifies(&["ADR-1304 D2", "ADR-1304 D9"]),
        NONE,
    ),
    t(
        "look-deuteranopia-correct",
        Verifies(&["ADR-1304 D2", "ADR-1304 D8"]),
        NONE,
    ),
    t(
        "look-dim",
        Verifies(&["ADR-1304 D2", "ADR-1304 D8", "ADR-1304 D21"]),
        NONE,
    ),
    t(
        "look-high-contrast",
        Verifies(&["ADR-1304 D2", "ADR-1304 D8"]),
        NONE,
    ),
    t(
        "look-night",
        Verifies(&["ADR-1304 D2", "ADR-1304 D8", "ADR-1304 D21"]),
        NONE,
    ),
    t(
        "look-protanopia",
        Verifies(&["ADR-1304 D2", "ADR-1304 D8"]),
        NONE,
    ),
    t(
        "look-tritanopia",
        Verifies(&["ADR-1304 D2", "ADR-1304 D8"]),
        NONE,
    ),
    t(
        "shader-plain",
        Verifies(&["ADR-1300 D6"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    t(
        "shader-scanlines",
        Verifies(&["ADR-1304 D3"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    t(
        "shader-scanlines-dense",
        Verifies(&["ADR-1304 D3"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    t(
        "shader-mask",
        Verifies(&["ADR-1304 D3", "ADR-1304 D15"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    t(
        "shader-mask-slot-right",
        Verifies(&["ADR-1304 D15"]),
        n(Some(MASK_TURNED), Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    t(
        "palette-kiln",
        Verifies(&["color.palette.named", "ADR-1205 D10"]),
        NONE,
    ),
    t(
        "palette-dracula",
        Verifies(&["color.palette.named", "ADR-1205 D10"]),
        NONE,
    ),
    t(
        "palette-catppuccin-latte",
        Verifies(&["color.palette.named", "ADR-1205 D10"]),
        NONE,
    ),
    t(
        "palette-catppuccin-frappe",
        Verifies(&["color.palette.named", "ADR-1205 D10"]),
        NONE,
    ),
    t(
        "palette-catppuccin-macchiato",
        Verifies(&["color.palette.named", "ADR-1205 D10"]),
        NONE,
    ),
    t(
        "palette-catppuccin-mocha",
        Verifies(&["color.palette.named", "ADR-1205 D10"]),
        NONE,
    ),
    t(
        "palette-tokyo-night",
        Verifies(&["color.palette.named", "ADR-1205 D10"]),
        NONE,
    ),
    t(
        "palette-tokyo-night-storm",
        Verifies(&["color.palette.named", "ADR-1205 D10"]),
        NONE,
    ),
    t(
        "palette-tokyo-night-moon",
        Verifies(&["color.palette.named", "ADR-1205 D10"]),
        NONE,
    ),
    t(
        "palette-tokyo-night-day",
        Verifies(&["color.palette.named", "ADR-1205 D10"]),
        NONE,
    ),
    t(
        "palette-gruvbox-dark",
        Verifies(&["color.palette.named", "ADR-1205 D10"]),
        NONE,
    ),
    t(
        "palette-gruvbox-light",
        Verifies(&["color.palette.named", "ADR-1205 D10"]),
        NONE,
    ),
    t(
        "palette-sunny",
        Verifies(&["color.palette.named", "ADR-1205 D10"]),
        NONE,
    ),
    t(
        "palette-ink",
        Verifies(&["color.palette.named", "ADR-1205 D10"]),
        NONE,
    ),
    // slide.rs
    t(
        "slide-half-row-cpu",
        Verifies(&["ADR-1310 D6"]),
        n(Some(SLIDE_DISPLAY), None, None),
    ),
    // ink.rs
    t(
        "overflow-accents",
        Verifies(&["ADR-1306 D1", "ADR-1306 D4", "ADR-1306 D6"]),
        n(None, Some(INK), None),
    ),
    t(
        "overflow-accents-1bit",
        Verifies(&["ADR-1306 D1", "ADR-1306 D4", "ADR-1306 D6", "ADR-1301 D7"]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overflow-accents-dejavu",
        Verifies(&["ADR-1306 D1", "ADR-1306 D4", "ADR-1306 D6", "ADR-1200 D17"]),
        n(None, Some(INK), None),
    ),
    t(
        "overflow-accents-dejavu-1bit",
        Verifies(&[
            "ADR-1306 D1",
            "ADR-1306 D4",
            "ADR-1306 D6",
            "ADR-1200 D17",
            "ADR-1301 D7",
        ]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overflow-marks",
        Verifies(&["ADR-1004 D3", "ADR-1004 D6", "ADR-1306 D1", "ADR-1306 D2"]),
        n(None, Some(INK), None),
    ),
    t(
        "overflow-marks-1bit",
        Verifies(&[
            "ADR-1004 D3",
            "ADR-1004 D6",
            "ADR-1306 D1",
            "ADR-1306 D2",
            "ADR-1301 D7",
        ]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overflow-marks-dejavu",
        Verifies(&[
            "ADR-1004 D3",
            "ADR-1004 D6",
            "ADR-1306 D1",
            "ADR-1306 D2",
            "ADR-1200 D17",
        ]),
        n(None, Some(INK), None),
    ),
    t(
        "overflow-marks-dejavu-1bit",
        Verifies(&[
            "ADR-1004 D3",
            "ADR-1004 D6",
            "ADR-1306 D1",
            "ADR-1306 D2",
            "ADR-1200 D17",
            "ADR-1301 D7",
        ]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overflow-meet",
        Verifies(&["ADR-1306 D4"]),
        n(None, Some(INK), None),
    ),
    t(
        "overflow-meet-1bit",
        Verifies(&["ADR-1306 D4", "ADR-1301 D7"]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overflow-meet-dejavu",
        Verifies(&["ADR-1306 D4", "ADR-1200 D17"]),
        n(None, Some(INK), None),
    ),
    t(
        "overflow-meet-dejavu-1bit",
        Verifies(&["ADR-1306 D4", "ADR-1200 D17", "ADR-1301 D7"]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overflow-spaced",
        Verifies(&["ADR-1004 D3", "ADR-1004 D6", "ADR-1306 D1", "ADR-1306 D8"]),
        n(None, Some(INK), None),
    ),
    t(
        "overflow-spaced-1bit",
        Verifies(&[
            "ADR-1004 D3",
            "ADR-1004 D6",
            "ADR-1306 D1",
            "ADR-1306 D8",
            "ADR-1301 D7",
        ]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overflow-spaced-dejavu",
        Verifies(&[
            "ADR-1004 D3",
            "ADR-1004 D6",
            "ADR-1306 D1",
            "ADR-1306 D8",
            "ADR-1200 D17",
        ]),
        n(None, Some(INK), None),
    ),
    t(
        "overflow-spaced-dejavu-1bit",
        Verifies(&[
            "ADR-1004 D3",
            "ADR-1004 D6",
            "ADR-1306 D1",
            "ADR-1306 D8",
            "ADR-1200 D17",
            "ADR-1301 D7",
        ]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overflow-pictures",
        Verifies(&["ADR-1004 D3", "ADR-1004 D6", "ADR-1306 D7"]),
        n(None, Some(INK), None),
    ),
    t(
        "overflow-pictures-1bit",
        Verifies(&["ADR-1004 D3", "ADR-1004 D6", "ADR-1306 D7", "ADR-1301 D7"]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overflow-pictures-dejavu",
        Verifies(&["ADR-1004 D3", "ADR-1004 D6", "ADR-1306 D7", "ADR-1200 D17"]),
        n(None, Some(INK), None),
    ),
    t(
        "overflow-pictures-dejavu-1bit",
        Verifies(&[
            "ADR-1004 D3",
            "ADR-1004 D6",
            "ADR-1306 D7",
            "ADR-1200 D17",
            "ADR-1301 D7",
        ]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overhang-italic",
        Verifies(&[
            "text.overhang",
            "ADR-1302 D4",
            "ADR-1004 D3",
            "ADR-1004 D6",
            "ADR-1302 D1",
            "ADR-1302 D7",
            "ADR-1302 D8",
        ]),
        n(None, Some(INK), None),
    ),
    t(
        "overhang-italic-1bit",
        Verifies(&[
            "text.overhang",
            "ADR-1302 D4",
            "ADR-1004 D3",
            "ADR-1004 D6",
            "ADR-1302 D1",
            "ADR-1302 D7",
            "ADR-1302 D8",
            "ADR-1301 D7",
        ]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overhang-italic-dejavu",
        Verifies(&[
            "text.overhang",
            "ADR-1302 D4",
            "ADR-1004 D3",
            "ADR-1004 D6",
            "ADR-1302 D1",
            "ADR-1302 D7",
            "ADR-1302 D8",
            "ADR-1200 D17",
        ]),
        n(None, Some(INK), None),
    ),
    t(
        "overhang-italic-dejavu-1bit",
        Verifies(&[
            "text.overhang",
            "ADR-1302 D4",
            "ADR-1004 D3",
            "ADR-1004 D6",
            "ADR-1302 D1",
            "ADR-1302 D7",
            "ADR-1302 D8",
            "ADR-1200 D17",
            "ADR-1301 D7",
        ]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overhang-wm",
        Verifies(&["text.overhang", "ADR-1302 D1", "ADR-1302 D2", "ADR-1302 D4"]),
        n(None, Some(INK), None),
    ),
    t(
        "overhang-wm-1bit",
        Verifies(&[
            "text.overhang",
            "ADR-1302 D1",
            "ADR-1302 D2",
            "ADR-1302 D4",
            "ADR-1301 D7",
        ]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overhang-wm-dejavu",
        Verifies(&[
            "text.overhang",
            "ADR-1302 D1",
            "ADR-1302 D2",
            "ADR-1302 D4",
            "ADR-1200 D17",
        ]),
        n(None, Some(INK), None),
    ),
    t(
        "overhang-wm-dejavu-1bit",
        Verifies(&[
            "text.overhang",
            "ADR-1302 D1",
            "ADR-1302 D2",
            "ADR-1302 D4",
            "ADR-1200 D17",
            "ADR-1301 D7",
        ]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overhang-underscore",
        Verifies(&["text.overhang", "ADR-1302 D3"]),
        n(None, Some(INK), None),
    ),
    t(
        "overhang-underscore-1bit",
        Verifies(&["text.overhang", "ADR-1302 D3", "ADR-1301 D7"]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overhang-underscore-dejavu",
        Verifies(&["text.overhang", "ADR-1302 D3", "ADR-1200 D17"]),
        n(None, Some(INK), None),
    ),
    t(
        "overhang-underscore-dejavu-1bit",
        Verifies(&[
            "text.overhang",
            "ADR-1302 D3",
            "ADR-1200 D17",
            "ADR-1301 D7",
        ]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overhang-wide",
        Verifies(&["text.overhang", "ADR-1302 D1", "ADR-1302 D5"]),
        n(None, Some(INK), None),
    ),
    t(
        "overhang-wide-1bit",
        Verifies(&["text.overhang", "ADR-1302 D1", "ADR-1302 D5", "ADR-1301 D7"]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    t(
        "overhang-wide-dejavu",
        Verifies(&[
            "text.overhang",
            "ADR-1302 D1",
            "ADR-1302 D5",
            "ADR-1200 D17",
        ]),
        n(None, Some(INK), None),
    ),
    t(
        "overhang-wide-dejavu-1bit",
        Verifies(&[
            "text.overhang",
            "ADR-1302 D1",
            "ADR-1302 D5",
            "ADR-1200 D17",
            "ADR-1301 D7",
        ]),
        n(Some(ONE_BIT), Some(INK), None),
    ),
    // bidi.rs
    t(
        "bidi-mixed",
        Verifies(&["text.bidi", "ADR-1004 D3", "ADR-1004 D5"]),
        n(None, Some(BIDI_FONTS), None),
    ),
    t(
        "bidi-mixed-1bit",
        Verifies(&["text.bidi", "ADR-1004 D3", "ADR-1004 D5", "ADR-1301 D7"]),
        n(Some(ONE_BIT), Some(BIDI_FONTS), None),
    ),
    t(
        "bidi-title",
        Verifies(&["text.bidi", "ADR-1004 D6"]),
        n(None, Some(BIDI_FONTS), Some(BASELINE_SIZE)),
    ),
    t(
        "bidi-title-1bit",
        Verifies(&["text.bidi", "ADR-1004 D6", "ADR-1301 D7"]),
        n(Some(ONE_BIT), Some(BIDI_FONTS), Some(BASELINE_SIZE)),
    ),
    t(
        "bidi-mixed-rtl",
        Verifies(&["text.bidi", "ADR-1004 D2", "ADR-1004 D5"]),
        n(None, Some(BIDI_FONTS), None),
    ),
    t(
        "bidi-mixed-rtl-1bit",
        Verifies(&["text.bidi", "ADR-1004 D2", "ADR-1004 D5", "ADR-1301 D7"]),
        n(Some(ONE_BIT), Some(BIDI_FONTS), None),
    ),
    t(
        "bidi-explicit",
        Verifies(&["text.bidi", "ADR-1004 D4"]),
        n(None, Some(BIDI_FONTS), None),
    ),
    t(
        "bidi-explicit-1bit",
        Verifies(&["text.bidi", "ADR-1004 D4", "ADR-1301 D7"]),
        n(Some(ONE_BIT), Some(BIDI_FONTS), None),
    ),
    t(
        "bidi-cursor-block",
        Verifies(&["text.bidi", "ADR-1004 D9"]),
        n(None, Some(BIDI_FONTS), None),
    ),
    t(
        "bidi-cursor-block-1bit",
        Verifies(&["text.bidi", "ADR-1004 D9", "ADR-1301 D7"]),
        n(Some(ONE_BIT), Some(BIDI_FONTS), None),
    ),
    t(
        "bidi-cursor-bar",
        Verifies(&["text.bidi", "ADR-1004 D9"]),
        n(None, Some(BIDI_FONTS), None),
    ),
    t(
        "bidi-cursor-bar-1bit",
        Verifies(&["text.bidi", "ADR-1004 D9", "ADR-1301 D7"]),
        n(Some(ONE_BIT), Some(BIDI_FONTS), None),
    ),
    t(
        "bidi-selection",
        Verifies(&["text.bidi", "ADR-1004 D10"]),
        n(None, Some(BIDI_FONTS), None),
    ),
    t(
        "bidi-selection-1bit",
        Verifies(&["text.bidi", "ADR-1004 D10", "ADR-1301 D7"]),
        n(Some(ONE_BIT), Some(BIDI_FONTS), None),
    ),
    t(
        "bidi-unifont",
        Verifies(&["text.bidi", "ADR-1004 D6"]),
        n(None, Some(BUILTIN), None),
    ),
    t(
        "bidi-unifont-1bit",
        Verifies(&["text.bidi", "ADR-1004 D6", "ADR-1301 D7"]),
        n(Some(ONE_BIT), Some(BUILTIN), None),
    ),
    // looks.rs
    t(
        "look-sharpen",
        Verifies(&["ADR-1304 D8"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    t(
        "shader-sharpen-strong",
        Verifies(&["ADR-1304 D8"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    t(
        "shader-curvature",
        Verifies(&["ADR-1304 D8", "ADR-1304 D18"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    t(
        "shader-curvature-strong",
        Verifies(&["ADR-1304 D7"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    t(
        "shader-glow",
        Verifies(&["ADR-1304 D8", "ADR-1304 D17"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    t(
        "shader-glow-wide",
        Verifies(&["ADR-1304 D8"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    t(
        "look-crt",
        Verifies(&["ADR-1304 D3", "ADR-1304 D8"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    t(
        "shader-tiles-sharpen",
        Verifies(&["ADR-1304 D8"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    t(
        "shader-tiles-crt",
        Verifies(&["ADR-1304 D3"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    // clock.rs
    t("clock-roll", Verifies(&["ADR-1305 D1"]), NONE),
    t("clock-afterglow", Verifies(&["ADR-1305 D2"]), NONE),
    // slide.rs
    t(
        "slide-half-row",
        Verifies(&["ADR-1310 D5"]),
        n(Some(SLIDE_DISPLAY), None, None),
    ),
    // ghostty.rs
    t(
        "ghostty-crt",
        Verifies(&["ADR-1304 D20"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
    t(
        "ghostty-vhs",
        Verifies(&["ADR-1304 D20"]),
        n(None, Some(SHADER_CARD), Some(BASELINE_SIZE)),
    ),
];

/// The requirement and reasons of the row named `name`, or
/// [`Requirement::Unstated`] and no reason when no row names it.
pub(crate) fn of(name: &str) -> (Requirement, Narrowing) {
    TRACES
        .iter()
        .find(|t| t.name == name)
        .map_or((Requirement::Unstated, Narrowing::NONE), |t| {
            (t.requirement, t.narrowing)
        })
}

/// The name of each row.
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    TRACES.iter().map(|t| t.name)
}
