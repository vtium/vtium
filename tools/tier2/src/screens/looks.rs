//! The looks' screens: the color filters of the shipped looks and a
//! color-blind correction, drawn over a screen of colors with the pointer
//! on it; each shipped palette drawn over a screen of labelled colors, a
//! listing and a diff; and the shaders vtium ships, at their defaults and
//! at one other setting each, with the presets that use them, drawn over
//! the shader card.
//!
//! Scanlines and the mask draw on both paths, so their screens are cases
//! of the CPU path with a baseline, and the GPU path is judged against the
//! CPU path's drawing as every screen's is. Sharpen, curvature and glow
//! draw on the GPU path alone, so their screens are [`GpuOnly`]: sharpen
//! judged against tier 2's own Rust version of its formula, curvature,
//! glow and the `crt` preset against baselines of their own, and two screens
//! drawn in tiles against their drawing in one tile.
//!
//! References:
//! - ADR-1304 D2: the color filters, built into one color table.
//! - ADR-1304 D3: scanlines and the mask on the CPU path; sharpen, curvature and glow on the GPU path alone.
//! - ADR-1304, Verification, "Tier 2 judges each filter" and "The reach holds across tiles": what judges each shader's screens.

use vtium_render::Orientation;
use vtium_render::filter::{Fixed, Given};

use super::{Case, GpuOnly, Judge};
use crate::draw::{Emoji, FontKind, Screen};

/// The screen the color filters' cases draw, 40 by 6 cells in unifont: a
/// line of text, the sixteen ANSI background colors, a line of colored
/// words, a gradient from green to red over a mid blue, a gray ramp from
/// black to white, and a prompt, with the pointer over the colored words.
const COLORS: &[u8] = concat!(
    "vtlook color filters\r\n",
    "\x1b[40m  \x1b[41m  \x1b[42m  \x1b[43m  \x1b[44m  \x1b[45m  \x1b[46m  \x1b[47m  \x1b[100m  \x1b[101m  \x1b[102m  \x1b[103m  \x1b[104m  \x1b[105m  \x1b[106m  \x1b[107m  \x1b[0m\r\n",
    "\x1b[31mred \x1b[32mgreen \x1b[33myellow \x1b[34mblue \x1b[35mmagenta \x1b[36mcyan \x1b[1;37mwhite\x1b[0m\r\n",
    "\x1b[48;2;0;255;128m \x1b[48;2;7;248;128m \x1b[48;2;13;242;128m \x1b[48;2;20;235;128m \x1b[48;2;26;229;128m \x1b[48;2;33;222;128m \x1b[48;2;39;216;128m \x1b[48;2;46;209;128m \x1b[48;2;52;203;128m \x1b[48;2;59;196;128m \x1b[48;2;65;190;128m \x1b[48;2;72;183;128m \x1b[48;2;78;177;128m \x1b[48;2;85;170;128m \x1b[48;2;92;163;128m \x1b[48;2;98;157;128m \x1b[48;2;105;150;128m \x1b[48;2;111;144;128m \x1b[48;2;118;137;128m \x1b[48;2;124;131;128m \x1b[48;2;131;124;128m \x1b[48;2;137;118;128m \x1b[48;2;144;111;128m \x1b[48;2;150;105;128m \x1b[48;2;157;98;128m \x1b[48;2;163;92;128m \x1b[48;2;170;85;128m \x1b[48;2;177;78;128m \x1b[48;2;183;72;128m \x1b[48;2;190;65;128m \x1b[48;2;196;59;128m \x1b[48;2;203;52;128m \x1b[48;2;209;46;128m \x1b[48;2;216;39;128m \x1b[48;2;222;33;128m \x1b[48;2;229;26;128m \x1b[48;2;235;20;128m \x1b[48;2;242;13;128m \x1b[48;2;248;7;128m \x1b[48;2;255;0;128m \x1b[0m\r\n",
    "\x1b[48;2;0;0;0m \x1b[48;2;7;7;7m \x1b[48;2;13;13;13m \x1b[48;2;20;20;20m \x1b[48;2;26;26;26m \x1b[48;2;33;33;33m \x1b[48;2;39;39;39m \x1b[48;2;46;46;46m \x1b[48;2;52;52;52m \x1b[48;2;59;59;59m \x1b[48;2;65;65;65m \x1b[48;2;72;72;72m \x1b[48;2;78;78;78m \x1b[48;2;85;85;85m \x1b[48;2;92;92;92m \x1b[48;2;98;98;98m \x1b[48;2;105;105;105m \x1b[48;2;111;111;111m \x1b[48;2;118;118;118m \x1b[48;2;124;124;124m \x1b[48;2;131;131;131m \x1b[48;2;137;137;137m \x1b[48;2;144;144;144m \x1b[48;2;150;150;150m \x1b[48;2;157;157;157m \x1b[48;2;163;163;163m \x1b[48;2;170;170;170m \x1b[48;2;177;177;177m \x1b[48;2;183;183;183m \x1b[48;2;190;190;190m \x1b[48;2;196;196;196m \x1b[48;2;203;203;203m \x1b[48;2;209;209;209m \x1b[48;2;216;216;216m \x1b[48;2;222;222;222m \x1b[48;2;229;229;229m \x1b[48;2;235;235;235m \x1b[48;2;242;242;242m \x1b[48;2;248;248;248m \x1b[48;2;255;255;255m \x1b[0m\r\n",
    "pi@desk:~$ ",
)
.as_bytes();

/// Where the color filters' cases draw the pointer: over the colored
/// words of the third row.
const COLORS_TIP: (u32, u32) = (52, 40);

/// The amber look of docs/looks.md: tint toward 255,176,0 at full
/// amount, then a contrast of 1.15.
const AMBER: &[(&str, &[Given])] = &[
    (
        "tint",
        &[Given::Color([255, 176, 0]), Given::Number(Fixed::of(1, 0))],
    ),
    (
        "contrast",
        &[
            Given::Number(Fixed::of(1, 1500)),
            Given::Number(Fixed::of(0, 0)),
        ],
    ),
];

/// Deuteranopia simulated at full amount.
const DEUTERANOPIA: &[(&str, &[Given])] = &[(
    "color-blind",
    &[
        Given::Choice("deuteranopia"),
        Given::Choice("simulate"),
        Given::Number(Fixed::of(1, 0)),
    ],
)];

/// The amber look with a brightness floor of 0.15 on its tint, so dark
/// colors such as blue stay visible.
const AMBER_FLOOR: &[(&str, &[Given])] = &[
    (
        "tint",
        &[
            Given::Color([255, 176, 0]),
            Given::Number(Fixed::of(1, 0)),
            Given::Number(Fixed::of(0, 1500)),
        ],
    ),
    (
        "contrast",
        &[
            Given::Number(Fixed::of(1, 1500)),
            Given::Number(Fixed::of(0, 0)),
        ],
    ),
];

/// The green preset: a tint toward 51,255,102 at full amount.
const GREEN: &[(&str, &[Given])] = &[(
    "tint",
    &[
        Given::Color([51, 255, 102]),
        Given::Number(Fixed::of(1, 0)),
        Given::Number(Fixed::of(0, 0)),
    ],
)];

/// The white preset: a tint toward 230,235,255 at full amount.
const WHITE: &[(&str, &[Given])] = &[(
    "tint",
    &[
        Given::Color([230, 235, 255]),
        Given::Number(Fixed::of(1, 0)),
        Given::Number(Fixed::of(0, 0)),
    ],
)];

/// A cube filter reading tier 2's sepia table, a 3D table of 9 a side.
const SEPIA: &[(&str, &[Given])] = &[("cube", &[])];

const LOOK_AMBER_DESC: &str = "A vtlook's color filters on the CPU path (ADR-1304 D2): tint toward amber, 255,176,0, at full amount, then a contrast of 1.15, merged into one color table that every pixel is looked up in. The screen is 40 by 6 cells: a title, the sixteen ANSI background colors, colored words, a gradient from green at the left to red at the right over a mid blue, a gray ramp from black to white and a prompt, with vtium's pointer over the word green. Correct: every pixel is a shade of amber or black, with no other hue anywhere: the text, each color block, both gradients and the pointer, whose outline stays black. Each shade follows its color's lightness, so the gray ramp runs evenly from black to a bright amber, the blue block and the word blue are nearly black, yellow and white are the brightest, and the green-to-red gradient darkens from left to right because green is lighter than red.";

const LOOK_DEUTERANOPIA_DESC: &str = "A vtlook's color filters on the CPU path (ADR-1304 D2): color-blind simulating deuteranopia at full amount, through Machado, Oliveira and Fernandes's matrix in linear light. The screen is look-amber's, with vtium's pointer over the word green. Correct: red and green no longer stand apart. Red, green and yellow, as blocks and as words, become olive and baseline yellows, blue stays a strong blue, magenta becomes a mid blue and cyan a pale blue gray. The gradient runs from a pale khaki at the left through a blue gray to a gray olive at the right. Every gray of the gray ramp, the white text, the black background and the white pointer with its black outline stay as they are.";

const LOOK_AMBER_FLOOR_DESC: &str = "A vtlook's color filters on the CPU path (ADR-1304 D2, D21): look-amber's tint and contrast, with the tint's brightness floor at 0.15. The screen is look-amber's, with vtium's pointer over the word green. Correct: as look-amber, every pixel is a shade of amber or black, with no other hue, and the shades keep look-amber's order. Every color above black is lighter than in look-amber, most of all the dark ones: the blue block and the word blue are a dim but plainly visible amber where look-amber shows them nearly black, and the darkest steps of the gray ramp lift off black. The black background, the black outline of the pointer and the first step of the gray ramp stay black, and white and yellow stay about as bright as in look-amber.";

const LOOK_GREEN_DESC: &str = "A vtlook's color filters on the CPU path (ADR-1304 D2): the green preset, a tint toward 51,255,102 at full amount, as a green phosphor monitor. The screen is look-amber's, with vtium's pointer over the word green. Correct: every pixel is a shade of one green or black, with no other hue anywhere. Each shade follows its color's lightness as in look-amber, so the gray ramp runs evenly from black to a bright green, the blue block and the word blue are nearly black, yellow and white are the brightest, and the green-to-red gradient darkens from left to right.";

const LOOK_CUBE_SEPIA_DESC: &str = "A vtlook's cube filter on the CPU path (ADR-1304 D2, D9): tools/tier2/cubes/sepia.cube, a 3D table of 9 a side holding the classic sepia matrix, read by the console's .cube reader and sampled into the 33-a-side color table. The screen is look-amber's, with vtium's pointer over the word green. Correct: every pixel is a warm brown, a cream or black, with no blue, green or purple hue anywhere. Each color becomes the sepia of its own mix: white becomes a pale cream, 255,255,239, and black stays black. Red and green, as blocks and as words, become mid browns and tans, yellow a pale cream, blue a dark brown close to black, magenta a mid brown and cyan a light tan. The gray ramp runs from black through browns to a pale cream at its light end, where it reaches full brightness before its last step. The green-to-red gradient runs from a lighter tan at the left to a darker brown at the right, and the pointer keeps its black outline around a cream fill.";

const LOOK_WHITE_DESC: &str = "A vtlook's color filters on the CPU path (ADR-1304 D2): the white preset, a tint toward 230,235,255 at full amount, as a paper-white monochrome monitor. The screen is look-amber's, with vtium's pointer over the word green. Correct: every pixel is a gray with a faint cool cast, or black, with no other hue anywhere. Each gray follows its color's lightness as in look-amber, so the gray ramp runs evenly from black to a slightly blue white, the blue block and the word blue are nearly black, yellow and white are the brightest, and the green-to-red gradient darkens from left to right.";

/// The shader card, 48 by 14 cells of DejaVu Sans Mono at 16 pixels,
/// 432x224: a bold title with shade blocks, letters with descenders and
/// characters that look alike, and rounded box corners; the sixteen ANSI
/// background colors; the 216 colors of the 256-color cube in six rows,
/// red rising from row to row, beside words in colors, bold, dim,
/// underlined, inverse and italic; the 24 grays of the 256-color ramp; a
/// gradient from red through green to blue; a box of line-drawing
/// characters beside two lines of text and a bright white block; and a
/// colored prompt and listing.
const CARD: &[u8] = concat!(
    "\x1b[1mvtium shader card\x1b[0m  ░▒▓█  gjpq WMW 0O1lI|  ╭─╮\r\n",
    "\x1b[40m   \x1b[41m   \x1b[42m   \x1b[43m   \x1b[44m   \x1b[45m   \x1b[46m   \x1b[47m   \x1b[100m   \x1b[101m   \x1b[102m   \x1b[103m   \x1b[104m   \x1b[105m   \x1b[106m   \x1b[107m   \x1b[0m\r\n",
    "\x1b[48;5;16m \x1b[48;5;17m \x1b[48;5;18m \x1b[48;5;19m \x1b[48;5;20m \x1b[48;5;21m \x1b[48;5;22m \x1b[48;5;23m \x1b[48;5;24m \x1b[48;5;25m \x1b[48;5;26m \x1b[48;5;27m \x1b[48;5;28m \x1b[48;5;29m \x1b[48;5;30m \x1b[48;5;31m \x1b[48;5;32m \x1b[48;5;33m \x1b[48;5;34m \x1b[48;5;35m \x1b[48;5;36m \x1b[48;5;37m \x1b[48;5;38m \x1b[48;5;39m \x1b[48;5;40m \x1b[48;5;41m \x1b[48;5;42m \x1b[48;5;43m \x1b[48;5;44m \x1b[48;5;45m \x1b[48;5;46m \x1b[48;5;47m \x1b[48;5;48m \x1b[48;5;49m \x1b[48;5;50m \x1b[48;5;51m \x1b[0m  \x1b[31mred \x1b[32mgreen\x1b[0m\r\n",
    "\x1b[48;5;52m \x1b[48;5;53m \x1b[48;5;54m \x1b[48;5;55m \x1b[48;5;56m \x1b[48;5;57m \x1b[48;5;58m \x1b[48;5;59m \x1b[48;5;60m \x1b[48;5;61m \x1b[48;5;62m \x1b[48;5;63m \x1b[48;5;64m \x1b[48;5;65m \x1b[48;5;66m \x1b[48;5;67m \x1b[48;5;68m \x1b[48;5;69m \x1b[48;5;70m \x1b[48;5;71m \x1b[48;5;72m \x1b[48;5;73m \x1b[48;5;74m \x1b[48;5;75m \x1b[48;5;76m \x1b[48;5;77m \x1b[48;5;78m \x1b[48;5;79m \x1b[48;5;80m \x1b[48;5;81m \x1b[48;5;82m \x1b[48;5;83m \x1b[48;5;84m \x1b[48;5;85m \x1b[48;5;86m \x1b[48;5;87m \x1b[0m  \x1b[36mcyan \x1b[34mblue\x1b[0m\r\n",
    "\x1b[48;5;88m \x1b[48;5;89m \x1b[48;5;90m \x1b[48;5;91m \x1b[48;5;92m \x1b[48;5;93m \x1b[48;5;94m \x1b[48;5;95m \x1b[48;5;96m \x1b[48;5;97m \x1b[48;5;98m \x1b[48;5;99m \x1b[48;5;100m \x1b[48;5;101m \x1b[48;5;102m \x1b[48;5;103m \x1b[48;5;104m \x1b[48;5;105m \x1b[48;5;106m \x1b[48;5;107m \x1b[48;5;108m \x1b[48;5;109m \x1b[48;5;110m \x1b[48;5;111m \x1b[48;5;112m \x1b[48;5;113m \x1b[48;5;114m \x1b[48;5;115m \x1b[48;5;116m \x1b[48;5;117m \x1b[48;5;118m \x1b[48;5;119m \x1b[48;5;120m \x1b[48;5;121m \x1b[48;5;122m \x1b[48;5;123m \x1b[0m  \x1b[1mbold\x1b[0m \x1b[2mdim\x1b[0m\r\n",
    "\x1b[48;5;124m \x1b[48;5;125m \x1b[48;5;126m \x1b[48;5;127m \x1b[48;5;128m \x1b[48;5;129m \x1b[48;5;130m \x1b[48;5;131m \x1b[48;5;132m \x1b[48;5;133m \x1b[48;5;134m \x1b[48;5;135m \x1b[48;5;136m \x1b[48;5;137m \x1b[48;5;138m \x1b[48;5;139m \x1b[48;5;140m \x1b[48;5;141m \x1b[48;5;142m \x1b[48;5;143m \x1b[48;5;144m \x1b[48;5;145m \x1b[48;5;146m \x1b[48;5;147m \x1b[48;5;148m \x1b[48;5;149m \x1b[48;5;150m \x1b[48;5;151m \x1b[48;5;152m \x1b[48;5;153m \x1b[48;5;154m \x1b[48;5;155m \x1b[48;5;156m \x1b[48;5;157m \x1b[48;5;158m \x1b[48;5;159m \x1b[0m  \x1b[4munderline\x1b[0m\r\n",
    "\x1b[48;5;160m \x1b[48;5;161m \x1b[48;5;162m \x1b[48;5;163m \x1b[48;5;164m \x1b[48;5;165m \x1b[48;5;166m \x1b[48;5;167m \x1b[48;5;168m \x1b[48;5;169m \x1b[48;5;170m \x1b[48;5;171m \x1b[48;5;172m \x1b[48;5;173m \x1b[48;5;174m \x1b[48;5;175m \x1b[48;5;176m \x1b[48;5;177m \x1b[48;5;178m \x1b[48;5;179m \x1b[48;5;180m \x1b[48;5;181m \x1b[48;5;182m \x1b[48;5;183m \x1b[48;5;184m \x1b[48;5;185m \x1b[48;5;186m \x1b[48;5;187m \x1b[48;5;188m \x1b[48;5;189m \x1b[48;5;190m \x1b[48;5;191m \x1b[48;5;192m \x1b[48;5;193m \x1b[48;5;194m \x1b[48;5;195m \x1b[0m  \x1b[7m inverse \x1b[0m\r\n",
    "\x1b[48;5;196m \x1b[48;5;197m \x1b[48;5;198m \x1b[48;5;199m \x1b[48;5;200m \x1b[48;5;201m \x1b[48;5;202m \x1b[48;5;203m \x1b[48;5;204m \x1b[48;5;205m \x1b[48;5;206m \x1b[48;5;207m \x1b[48;5;208m \x1b[48;5;209m \x1b[48;5;210m \x1b[48;5;211m \x1b[48;5;212m \x1b[48;5;213m \x1b[48;5;214m \x1b[48;5;215m \x1b[48;5;216m \x1b[48;5;217m \x1b[48;5;218m \x1b[48;5;219m \x1b[48;5;220m \x1b[48;5;221m \x1b[48;5;222m \x1b[48;5;223m \x1b[48;5;224m \x1b[48;5;225m \x1b[48;5;226m \x1b[48;5;227m \x1b[48;5;228m \x1b[48;5;229m \x1b[48;5;230m \x1b[48;5;231m \x1b[0m  \x1b[3mitalic\x1b[0m\r\n",
    "\x1b[48;5;232m  \x1b[48;5;233m  \x1b[48;5;234m  \x1b[48;5;235m  \x1b[48;5;236m  \x1b[48;5;237m  \x1b[48;5;238m  \x1b[48;5;239m  \x1b[48;5;240m  \x1b[48;5;241m  \x1b[48;5;242m  \x1b[48;5;243m  \x1b[48;5;244m  \x1b[48;5;245m  \x1b[48;5;246m  \x1b[48;5;247m  \x1b[48;5;248m  \x1b[48;5;249m  \x1b[48;5;250m  \x1b[48;5;251m  \x1b[48;5;252m  \x1b[48;5;253m  \x1b[48;5;254m  \x1b[48;5;255m  \x1b[0m\r\n",
    "\x1b[48;2;255;0;0m \x1b[48;2;250;11;5m \x1b[48;2;244;22;11m \x1b[48;2;239;33;16m \x1b[48;2;233;43;22m \x1b[48;2;228;54;27m \x1b[48;2;222;65;33m \x1b[48;2;217;76;38m \x1b[48;2;212;87;43m \x1b[48;2;206;98;49m \x1b[48;2;201;109;54m \x1b[48;2;195;119;60m \x1b[48;2;190;130;65m \x1b[48;2;184;141;71m \x1b[48;2;179;152;76m \x1b[48;2;174;163;81m \x1b[48;2;168;174;87m \x1b[48;2;163;184;92m \x1b[48;2;157;195;98m \x1b[48;2;152;206;103m \x1b[48;2;146;217;109m \x1b[48;2;141;228;114m \x1b[48;2;136;239;119m \x1b[48;2;130;250;125m \x1b[48;2;125;250;130m \x1b[48;2;119;239;136m \x1b[48;2;114;228;141m \x1b[48;2;109;217;146m \x1b[48;2;103;206;152m \x1b[48;2;98;195;157m \x1b[48;2;92;184;163m \x1b[48;2;87;174;168m \x1b[48;2;81;163;174m \x1b[48;2;76;152;179m \x1b[48;2;71;141;184m \x1b[48;2;65;130;190m \x1b[48;2;60;119;195m \x1b[48;2;54;109;201m \x1b[48;2;49;98;206m \x1b[48;2;43;87;212m \x1b[48;2;38;76;217m \x1b[48;2;33;65;222m \x1b[48;2;27;54;228m \x1b[48;2;22;43;233m \x1b[48;2;16;33;239m \x1b[48;2;11;22;244m \x1b[48;2;5;11;250m \x1b[48;2;0;0;255m \x1b[0m\r\n",
    "┌────────────┐ The quick brown fox jumps over\r\n",
    "│ boxed text │ the lazy dog. 0123456789 #$%&\r\n",
    "└────────────┘ \x1b[1;97m████████\x1b[0m bright block\r\n",
    "\x1b[1;32mpi@desk\x1b[0m:\x1b[1;34m~\x1b[0m$ ls --color \x1b[1;34mdocs\x1b[0m \x1b[1;32mrun.sh\x1b[0m README",
)
.as_bytes();

/// Where the shader screens draw the pointer: over the word green beside
/// the cube's first row.
const CARD_TIP: (u32, u32) = (383, 38);

/// What every shader screen shows, before what it does to it.
macro_rules! card {
    () => {
        "The shader card, 48 by 14 cells of DejaVu Sans Mono at 16 pixels, 432x224: a bold title with shade blocks, letters with descenders and characters that look alike, and rounded box corners; the sixteen ANSI background colors; the 216 colors of the 256-color cube in six rows beside words in colors, bold, dim, underlined, inverse and italic; the 24 grays of the 256-color ramp; a gradient from red through green to blue; a box of line-drawing characters beside two lines of text and a bright white block; and a colored prompt and listing, with vtium's pointer over the word green."
    };
}

/// A screen of the shader card under the vtlook `look`, with the pointer.
pub(super) const fn card(
    name: &'static str,
    desc: &'static str,
    look: Option<&'static [u8]>,
) -> Screen {
    Screen {
        arrow: Some(CARD_TIP),
        vtlook: look,
        font: FontKind::Outline {
            emoji: Emoji::Nothing,
            spacing: None,
        },
        ..Screen::new(name, desc, CARD, 48, 14)
    }
}

/// The scanlines shader at its defaults: a period of 3 rows and a
/// strength of 0.3.
const SCANLINES: &[u8] = b"version = 1\n[spatial scanlines]\n";

/// The scanlines shader at a period of 2 rows and a strength of 0.6.
const SCANLINES_DENSE: &[u8] = b"version = 1\n[spatial scanlines]\nperiod = 2\nstrength = 0.6\n";

/// The mask shader at its defaults: the aperture grille at a strength of
/// 0.3, a stripe one display pixel wide.
const MASK: &[u8] = b"version = 1\n[spatial mask]\n";

/// The mask shader as the slot mask at a strength of 0.6, each stripe two
/// display pixels wide.
const MASK_SLOT: &[u8] = b"version = 1\n[spatial mask]\nkind = slot\nstrength = 0.6\nsize = 2\n";

/// The sharpen shader at an amount of 1.5, three times its default.
const SHARPEN_STRONG: &[u8] = b"version = 1\n[spatial sharpen]\namount = 1.5\n";

/// The curvature shader at its defaults: sides that bow out by 0.031 of
/// half the width and 0.042 of half the height, and corners darkened by a
/// quarter.
const CURVATURE: &[u8] = b"version = 1\n[spatial curvature]\n";

/// The curvature shader at 0.1 each way, with the corners darkened by 0.6.
const CURVATURE_STRONG: &[u8] =
    b"version = 1\n[spatial curvature]\nhorizontal = 0.1\nvertical = 0.1\nvignette = 0.6\n";

/// The glow shader at its defaults: a strength of 0.3, a radius of 4
/// pixels and a threshold of 0.5 in linear light.
const GLOW: &[u8] = b"version = 1\n[spatial glow]\n";

/// The glow shader at a strength of 0.8, a radius of 8 pixels and a
/// threshold of 0.2.
const GLOW_WIDE: &[u8] =
    b"version = 1\n[spatial glow]\nstrength = 0.8\nradius = 8\nthreshold = 0.2\n";

/// The sharpen preset as vtium ships it: the sharpen shader at its
/// default amount of 0.5, on a display drawn on the GPU path.
const SHARPEN_PRESET: &[u8] =
    include_bytes!("../../../../crates/vtium/install/looks/sharpen.vtlook");

/// The crt preset as vtium ships it: scanlines, curvature, glow and the
/// mask, each at its defaults.
const CRT_PRESET: &[u8] = include_bytes!("../../../../crates/vtium/install/looks/crt.vtlook");

/// The largest texture side the screens drawn in tiles hold the GPU to:
/// the shader card's upright frame, 432 pixels wide, then takes two tiles
/// across.
const TILE_SIDE: u32 = 256;

const SHADER_PLAIN_DESC: &str = concat!(
    "The shader card with no vtlook, on the CPU path and on the GPU path: the picture each shader screen starts from, and the one sharpen's Rust reference is applied to. ",
    card!(),
    " Correct: every color, gray and letter as the terminal sets it, with nothing darkened, bent, blurred or striped."
);

const SHADER_SCANLINES_DESC: &str = concat!(
    "The scanlines shader at its defaults, a period of 3 rows and a strength of 0.3, drawn on the CPU path by vtium-render's Rust version of the shader and on the GPU path by crates/vtium/install/shaders/scanlines.vtshader, which is judged exactly against the CPU path's drawing (ADR-1304 D3). ",
    card!(),
    " Correct: shader-plain with every third row of pixels, rows 2, 5, 8 and so on counted from 0 at the top, at 70 per cent of its brightness in every channel, across the whole picture and the pointer, so fine dark lines run across the card; black stays black, and every other row is unchanged."
);

const SHADER_SCANLINES_DENSE_DESC: &str = concat!(
    "The scanlines shader at a period of 2 rows and a strength of 0.6, on the CPU path and on the GPU path as shader-scanlines. ",
    card!(),
    " Correct: shader-plain with every second row of pixels, rows 1, 3, 5 and so on, at 40 per cent of its brightness, so the card looks darker and finely striped, like a CRT's picture seen close; every other row is unchanged."
);

const SHADER_MASK_DESC: &str = concat!(
    "The mask shader at its defaults, the aperture grille at a strength of 0.3 and a stripe one display pixel wide, drawn on the CPU path by vtium-render's Rust version and on the GPU path by crates/vtium/install/shaders/mask.vtshader, judged exactly against the CPU path's drawing (ADR-1304 D3, D15). ",
    card!(),
    " Correct: every display column keeps one channel at full strength and the other two at 70 per cent, red, green and blue in turn from the left edge, so white and light areas show fine vertical red, green and blue stripes at 1:1, and the picture is a little darker overall; black stays black."
);

const SHADER_MASK_SLOT_RIGHT_DESC: &str = concat!(
    "The mask shader as the slot mask at a strength of 0.6, each stripe two display pixels wide, on a display turned a quarter right, 224x432, on the CPU path and on the GPU path as shader-mask. The mask lies on the display's own pixels, so its stripes follow the panel's red, green and blue columns however the display is turned (ADR-1304 D15). ",
    card!(),
    " Correct: the card reads from top to bottom. Over it, stripes two pixels wide run down the display's columns, red, green and blue in turn from the display's left edge, each keeping its own channel and the other two at 40 per cent. Every fourth pair of display rows breaks the stripes, all three channels at 40 per cent, and the breaks of every second group of three stripes sit two pairs lower, so the breaks form a brick pattern. The stripes run along the card's rows of text, not across them."
);

const LOOK_SHARPEN_DESC: &str = concat!(
    "The sharpen preset, crates/vtium/install/looks/sharpen.vtlook, which holds the sharpen shader at its default amount of 0.5, drawn on the GPU path alone on llvmpipe and judged against tier 2's own Rust version of the shader's formula applied to the CPU path's drawing of shader-plain (ADR-1304, Verification). ",
    card!(),
    " Correct: shader-plain with every edge crisper. A pixel lighter than the mean of its four neighbours grows lighter by half the difference, and a darker one darker, so each letter, line and color boundary gains a thin fringe on each side; flat areas of one color, and the inside of each cube cell and gray step, are unchanged."
);

const SHADER_SHARPEN_STRONG_DESC: &str = concat!(
    "The sharpen shader at an amount of 1.5, three times its default, on the GPU path alone and judged against tier 2's Rust version of its formula as look-sharpen. ",
    card!(),
    " Correct: look-sharpen with each fringe three times as strong: the text looks harsh, light fringes clip to white and dark ones to black along strong edges, and the antialiased letters show bright and dark halos; flat areas are still unchanged."
);

const SHADER_CURVATURE_DESC: &str = concat!(
    "The curvature shader at its defaults, sides that bow out by 0.031 of half the width and 0.042 of half the height, with the corners darkened by a quarter, drawn on the GPU path alone on llvmpipe, through the GPU's smooth reads, and judged against its own baseline (ADR-1304 D8, D18). ",
    card!(),
    " Correct: the card as on a CRT's curved glass. The picture shrinks toward its middle more the nearer a point lies to a corner, so straight rows and columns bow outward and the box's lines curve. Black wedges fill the edges near each corner, widest at the corners, about 7 pixels at the left and right and 5 at the top and bottom, and none at the middle of each side. The corners darken to three quarters of their brightness, the middle of each side to about 94 per cent, and the center not at all. The letters stay smooth, with no stair steps, and look slightly softer than in shader-plain."
);

const SHADER_CURVATURE_STRONG_DESC: &str = concat!(
    "The curvature shader at 0.1 each way, with the corners darkened by 0.6, on the GPU path alone and judged against its own baseline as shader-curvature. ",
    card!(),
    " Correct: shader-curvature bent about three times as far: black wedges about 20 pixels wide at the left and right corners and 10 at the top and bottom, the rows and columns plainly bowed, and the corners at 40 per cent of their brightness; the middle of the card stays unbent and its letters smooth. The pointer is drawn into the picture before the bend, as on a display whose look holds a filter, so it bends and moves with the word green, and its tip stays on the g where shader-plain shows it (ADR-1304 D7)."
);

const SHADER_GLOW_DESC: &str = concat!(
    "The glow shader at its defaults, a strength of 0.3, a radius of 4 pixels and a threshold of 0.5 in linear light, drawn on the GPU path alone on llvmpipe and judged against its own baseline (ADR-1304 D8, D17). ",
    card!(),
    " Correct: a soft, smooth haze of light spreads up to about 4 pixels from the brightest pixels onto their neighbours: most around the white block, the white and bright letters, the light grays and the light cube colors, and none around dark ones. The haze fades evenly with distance, with no faint copies of a line or letter beside it. The bright areas themselves grow a little brighter; dark areas away from bright ones are unchanged; the letters keep their shapes."
);

const SHADER_GLOW_WIDE_DESC: &str = concat!(
    "The glow shader at a strength of 0.8, a radius of 8 pixels and a threshold of 0.2, on the GPU path alone and judged against its own baseline as shader-glow. ",
    card!(),
    " Correct: shader-glow's haze much brighter and wider, reaching about 8 pixels, and coming from many more colors, since the lower threshold lets mid-bright colors glow; the white block and white text bloom strongly, and the dark background between bright rows lightens. The haze still fades evenly, with no copies of an edge at steps of a few pixels."
);

const LOOK_CRT_DESC: &str = concat!(
    "The crt preset, crates/vtium/install/looks/crt.vtlook, which chains scanlines, curvature, glow and the mask, each at its defaults, drawn on the GPU path alone on llvmpipe in the chain's passes and judged against its own baseline (ADR-1304 D3, D8). ",
    card!(),
    " Correct: shader-curvature's bent picture with its black corner wedges and darkened corners. Its scanlines, dark every third row, bend with the picture, since curvature reads the lines scanlines drew. A soft glow spreads around the bright areas as in shader-glow. Over everything, the mask's fine red, green and blue stripes run straight down the display, unbent, since the mask lies on the display's own pixels."
);

const SHADER_TILES_SHARPEN_DESC: &str = concat!(
    "The sharpen preset over the shader card as look-sharpen, drawn with the GPU's largest texture held to 256 pixels, so the 432-pixel-wide upright frame is drawn in two tiles that overlap by twice the shader's reach, judged exactly against the same frame drawn in one tile (ADR-1304, Verification, \"The reach holds across tiles\"). ",
    card!(),
    " Correct: the same picture as look-sharpen, with no seam, line or step where the two tiles meet."
);

const SHADER_TILES_CRT_DESC: &str = concat!(
    "The crt preset over the shader card as look-crt, drawn with the GPU's largest texture held to 256 pixels, so the upright frame and each pass's intermediate frame are drawn in two tiles that overlap by twice the chain's reach, judged exactly against the same frame drawn in one tile (ADR-1304 D3, Verification, \"The reach holds across tiles\"). ",
    card!(),
    " Correct: the same picture as look-crt, with no seam where the two tiles meet: the bent lines, the glow and the mask's stripes run on across the join."
);

/// The screens only the GPU path draws: the shaders that read other
/// pixels than their own, and the presets that hold them.
pub(super) const GPU_ONLY_CASES: &[GpuOnly] = &[
    GpuOnly {
        screen: card("look-sharpen", LOOK_SHARPEN_DESC, Some(SHARPEN_PRESET)),
        judge: Judge::Reference,
    },
    GpuOnly {
        screen: card(
            "shader-sharpen-strong",
            SHADER_SHARPEN_STRONG_DESC,
            Some(SHARPEN_STRONG),
        ),
        judge: Judge::Reference,
    },
    GpuOnly {
        screen: card("shader-curvature", SHADER_CURVATURE_DESC, Some(CURVATURE)),
        judge: Judge::Baseline,
    },
    GpuOnly {
        screen: card(
            "shader-curvature-strong",
            SHADER_CURVATURE_STRONG_DESC,
            Some(CURVATURE_STRONG),
        ),
        judge: Judge::Baseline,
    },
    GpuOnly {
        screen: card("shader-glow", SHADER_GLOW_DESC, Some(GLOW)),
        judge: Judge::Baseline,
    },
    GpuOnly {
        screen: card("shader-glow-wide", SHADER_GLOW_WIDE_DESC, Some(GLOW_WIDE)),
        judge: Judge::Baseline,
    },
    GpuOnly {
        screen: card("look-crt", LOOK_CRT_DESC, Some(CRT_PRESET)),
        judge: Judge::Baseline,
    },
    GpuOnly {
        screen: card(
            "shader-tiles-sharpen",
            SHADER_TILES_SHARPEN_DESC,
            Some(SHARPEN_PRESET),
        ),
        judge: Judge::OneTile { largest: TILE_SIDE },
    },
    GpuOnly {
        screen: card("shader-tiles-crt", SHADER_TILES_CRT_DESC, Some(CRT_PRESET)),
        judge: Judge::OneTile { largest: TILE_SIDE },
    },
];

/// The screen each color scheme's case draws, 40 by 12 cells in unifont:
/// the sixteen colors as labelled swatches, normal, bold and dim text,
/// the six colors and their bright twins as words, a prompt, a listing as
/// `ls --color` colors it, a diff as `git diff` colors it, and a last
/// prompt where the cursor waits.
const SCHEME: &[u8] = concat!(
    " 0\x1b[40m  \x1b[0m  1\x1b[41m  \x1b[0m  2\x1b[42m  \x1b[0m  3\x1b[43m  \x1b[0m  4\x1b[44m  \x1b[0m  5\x1b[45m  \x1b[0m  6\x1b[46m  \x1b[0m  7\x1b[47m  \x1b[0m \r\n",
    " 8\x1b[100m  \x1b[0m  9\x1b[101m  \x1b[0m 10\x1b[102m  \x1b[0m 11\x1b[103m  \x1b[0m 12\x1b[104m  \x1b[0m 13\x1b[105m  \x1b[0m 14\x1b[106m  \x1b[0m 15\x1b[107m  \x1b[0m \r\n",
    "Normal text, \x1b[1mbold text\x1b[0m, \x1b[2mdim text\x1b[0m\r\n",
    "\x1b[31mred \x1b[32mgreen \x1b[33myellow \x1b[34mblue \x1b[35mmagenta \x1b[36mcyan \x1b[37mwhite\x1b[0m\r\n",
    "\x1b[91mred \x1b[92mgreen \x1b[93myellow \x1b[94mblue \x1b[95mmagenta \x1b[96mcyan \x1b[97mwhite\x1b[0m\r\n",
    "\x1b[1;32mpi@desk\x1b[0m:\x1b[1;34m~/src\x1b[0m$ ls --color\r\n",
    "\x1b[1;34mdocs\x1b[0m  \x1b[1;32mrun.sh\x1b[0m  \x1b[1;36mlib\x1b[0m  README  \x1b[1;31ma.tgz\x1b[0m  \x1b[1;35ma.png\x1b[0m\r\n",
    "\x1b[1;32mpi@desk\x1b[0m:\x1b[1;34m~/src\x1b[0m$ git diff \x1b[90m# one line\x1b[0m\r\n",
    "\x1b[36m@@ -4,2 +4,2 @@\x1b[0m int main(void)\r\n",
    "\x1b[31m-    puts(\"goodbye\");\x1b[0m\r\n",
    "\x1b[32m+    puts(\"hello, world\");\x1b[0m\r\n",
    "\x1b[1;32mpi@desk\x1b[0m:\x1b[1;34m~/src\x1b[0m$ make",
)
.as_bytes();

/// What a color scheme's case shows and what correct looks like:
/// `$scheme` names the scheme, and `$correct` says what correct looks
/// like, which depends on whether the file sets the cursor's and the
/// selection's colors.
macro_rules! scheme_desc {
    ($scheme:literal, $correct:expr) => {
        concat!(
            $scheme,
            ", read from its file in crates/vtium/install/palettes by vtium-settings's palette reader and given to the terminal as a head gives a look's palette (ADR-1205 D10). The screen is 40 by 12 cells in unifont: the sixteen colors as swatches, each labelled with its number in the foreground; normal, bold and dim text; the words red to white in colors 1 to 7, then in 9 to 15; a prompt in bold green and bold blue; a listing as ls --color colors it; a diff as git diff colors it, its command followed by a comment in color 8; and a prompt with a steady block cursor after the word make. The diff's added line is selected. ",
            $correct,
        )
    };
}

/// The correct words of a scheme whose file sets the cursor's color and
/// the selection's colors.
macro_rules! scheme_set {
    () => {
        "Correct: the background and the text are the file's background and foreground; each swatch and each colored word is the file's color of that number; bold text is the foreground drawn bold and dim text a fainter foreground; the cursor is a block in the file's cursor color; and the selected line is drawn in the file's selection foreground on its selection background. The maintainer judges by eye whether every word reads well on the background."
    };
}

/// The correct words of a scheme whose file sets neither the cursor's
/// color nor the selection's.
macro_rules! scheme_inverted {
    () => {
        "The file sets no cursor color and no selection colors. Correct: the background and the text are the file's background and foreground; each swatch and each colored word is the file's color of that number; bold text is the foreground drawn bold and dim text a fainter foreground; the cursor draws the cell under it inverted, a block in the foreground; and the selected line draws inverted, each letter in the background's color on a block of its own color. The maintainer judges by eye whether every word reads well on the background."
    };
}

const PALETTE_KILN_DESC: &str = scheme_desc!(
    "Kiln, vtium's own color scheme: a warm near-black background, saturated glaze colors, a warm light foreground and an ember-orange cursor",
    scheme_set!()
);
const PALETTE_SUNNY_DESC: &str = scheme_desc!(
    "Sunny, vtium's own color scheme: black text on a white background, deep colors that read on white, a light gray color 7, a vermilion cursor and a pale blue selection",
    scheme_set!()
);
const PALETTE_INK_DESC: &str = scheme_desc!(
    "Ink, vtium's own color scheme for a display of three inks: black text on white, colors 1, 3 and 5 and their bright colors in pure red, colors 2, 4, 6 and 8 and their bright colors in black, colors 7 and 15 white, a red cursor and a red selection with white text",
    scheme_set!()
);
const PALETTE_DRACULA_DESC: &str = scheme_desc!("Dracula, a dark color scheme", scheme_set!());
const PALETTE_CATPPUCCIN_LATTE_DESC: &str = scheme_desc!(
    "Catppuccin Latte, the light flavor of Catppuccin",
    scheme_set!()
);
const PALETTE_CATPPUCCIN_FRAPPE_DESC: &str = scheme_desc!(
    "Catppuccin Frappé, the lightest of Catppuccin's three dark flavors",
    scheme_set!()
);
const PALETTE_CATPPUCCIN_MACCHIATO_DESC: &str = scheme_desc!(
    "Catppuccin Macchiato, the middle one of Catppuccin's three dark flavors",
    scheme_set!()
);
const PALETTE_CATPPUCCIN_MOCHA_DESC: &str = scheme_desc!(
    "Catppuccin Mocha, the darkest of Catppuccin's flavors",
    scheme_set!()
);
const PALETTE_TOKYO_NIGHT_DESC: &str =
    scheme_desc!("Tokyo Night, a dark blue color scheme", scheme_set!());
const PALETTE_TOKYO_NIGHT_STORM_DESC: &str = scheme_desc!(
    "Tokyo Night Storm, Tokyo Night on a lighter slate background",
    scheme_set!()
);
const PALETTE_TOKYO_NIGHT_MOON_DESC: &str = scheme_desc!(
    "Tokyo Night Moon, Tokyo Night's softer dark variant",
    scheme_set!()
);
const PALETTE_TOKYO_NIGHT_DAY_DESC: &str = scheme_desc!(
    "Tokyo Night Day, Tokyo Night's light variant, with dark blue text",
    scheme_set!()
);
const PALETTE_GRUVBOX_DARK_DESC: &str = scheme_desc!(
    "Gruvbox dark, a warm retro color scheme on a dark background",
    scheme_inverted!()
);
const PALETTE_GRUVBOX_LIGHT_DESC: &str = scheme_desc!(
    "Gruvbox light, a warm retro color scheme on a light background",
    scheme_inverted!()
);

/// A case drawing [`SCHEME`] in the color scheme whose file's bytes are
/// `file`, with the cursor shown and the diff's added line selected.
const fn color_scheme(name: &'static str, desc: &'static str, file: &'static [u8]) -> Case {
    Case {
        screen: Screen {
            palette: Some(file),
            selection: Some(((0, 10), (25, 10))),
            tail: b"\x1b[2 q\x1b[?25h",
            phase: crate::draw::Phase {
                cursor_on: true,
                blink_hidden: false,
                rapid_hidden: false,
            },
            ..Screen::new(name, desc, SCHEME, 40, 12)
        },
    }
}

const LOOK_DEUTERANOPIA_CORRECT_DESC: &str = "The deuteranopia preset, crates/vtium/install/looks/deuteranopia.vtlook, read by vtium-settings's vtlook reader and built into one color table (ADR-1304 D2, D8): color-blind correcting for deuteranopia at full amount. In linear light, the filter works out the difference between each color and how a viewer with deuteranopia sees it, through Machado, Oliveira and Fernandes's matrix, and adds that lost difference to green and blue. The screen is look-amber's, with vtium's pointer over the word green. Correct: the reds gain blue, so red turns a rose pink and bright red a pink; green and bright green stay pure greens, a little darker; yellow stays yellow; blue turns a brighter blue, magenta a lilac and cyan a teal green. The gradient runs from a pure green at the left through a neutral gray to a pink at the right, so its two ends differ in blue as well as in red and green. Every gray of the gray ramp, the white text, the black background and the white pointer with its black outline stay exactly as they are, since a gray loses nothing to deuteranopia.";

/// A case drawing [`COLORS`] through the preset vtlook whose file's bytes
/// are `file`, with the pointer, as look-deuteranopia-correct draws.
const fn preset(name: &'static str, desc: &'static str, file: &'static [u8]) -> Case {
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            vtlook: Some(file),
            ..Screen::new(name, desc, COLORS, 40, 6)
        },
    }
}

const LOOK_DIM_DESC: &str = "The dim preset, crates/vtium/install/looks/dim.vtlook, read by vtium-settings's vtlook reader and built into one color table (ADR-1304 D2, D8, D21): levels with white at 160,160,160, then a gamma of 1.2, which lifts the middle tones. The screen is look-amber's, with vtium's pointer over the word green. Correct: the whole screen dimmer, its brightest white a mid gray of 160, with every hue kept: red stays red, blue stays blue. The gray ramp runs from black to that gray, its dark steps a little lighter than a plain scaling would make them, so dark text stays readable. Black stays black.";

const LOOK_HIGH_CONTRAST_DESC: &str = "The high-contrast preset, crates/vtium/install/looks/high-contrast.vtlook, built into one color table (ADR-1304 D2, D8): a contrast of 1.5 around middle gray. The screen is look-amber's, with vtium's pointer over the word green. Correct: each channel moves half as far again from middle gray, so dark colors darken and light colors lighten. The gray ramp stays black over its first few steps and reaches full white before its last few, with a steeper ramp between. Red, green, blue and the other strong colors reach full strength and look more saturated; black and white stay as they are.";

const LOOK_NIGHT_DESC: &str = "The night preset, crates/vtium/install/looks/night.vtlook, built into one color table (ADR-1304 D2, D8, D21): levels with white at 255,180,110, a warm night light. The screen is look-amber's, with vtium's pointer over the word green. Correct: every color warmer, its red kept and its green and blue lowered by fixed shares, so white becomes a warm peach of 255,180,110 and the gray ramp runs from black to that peach. The colors stay apart from each other: blue turns a dark navy, green a darker green, cyan a sea green and magenta a crimson, while red and yellow stay vivid, yellow turning orange. Black stays black.";

const LOOK_PROTANOPIA_DESC: &str = "The protanopia preset, crates/vtium/install/looks/protanopia.vtlook, read by vtium-settings's vtlook reader and built into one color table (ADR-1304 D2, D8): color-blind correcting for protanopia, the lack of red cones, at full amount. In linear light the filter works out what a viewer with protanopia loses of each color, through Machado, Oliveira and Fernandes's matrix, and adds that lost difference to green and blue. The screen is look-amber's, with vtium's pointer over the word green. Correct: the reds gain blue, so red turns a rose pink and bright red a pink; green and bright green stay green; the gradient runs from a green at the left through a gray to a pink at the right, so its two ends differ in blue as well as in red and green. Every gray of the gray ramp, the white text, the black background and the white pointer with its black outline stay exactly as they are, since a gray loses nothing to protanopia.";

const LOOK_TRITANOPIA_DESC: &str = "The tritanopia preset, crates/vtium/install/looks/tritanopia.vtlook, built into one color table (ADR-1304 D2, D8): color-blind correcting for tritanopia, the lack of blue cones, at full amount, through Machado, Oliveira and Fernandes's matrix in linear light, the lost difference added to the other channels. The screen is look-amber's, with vtium's pointer over the word green. Correct: the colors a viewer with tritanopia confuses shift apart in red and green: blue turns a light lilac, magenta a pink, cyan a teal and red an orange red, while green and yellow change little. The gradient runs from a teal green at the left to a coral at the right. Every gray of the gray ramp, the white text, the black background and the white pointer with its black outline stay exactly as they are, since a gray loses nothing to tritanopia.";

/// The looks' color filters, the shipped presets of color filters, the
/// shaders that draw on both paths over the shader card, and the shipped
/// palettes.
pub(super) const LOOK_CASES: &[Case] = &[
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            color_filters: Some(AMBER),
            ..Screen::new("look-amber", LOOK_AMBER_DESC, COLORS, 40, 6)
        },
    },
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            color_filters: Some(DEUTERANOPIA),
            ..Screen::new("look-deuteranopia", LOOK_DEUTERANOPIA_DESC, COLORS, 40, 6)
        },
    },
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            color_filters: Some(AMBER_FLOOR),
            ..Screen::new("look-amber-floor", LOOK_AMBER_FLOOR_DESC, COLORS, 40, 6)
        },
    },
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            color_filters: Some(GREEN),
            ..Screen::new("look-green", LOOK_GREEN_DESC, COLORS, 40, 6)
        },
    },
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            color_filters: Some(WHITE),
            ..Screen::new("look-white", LOOK_WHITE_DESC, COLORS, 40, 6)
        },
    },
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            color_filters: Some(SEPIA),
            cube: Some(include_str!("../../cubes/sepia.cube")),
            ..Screen::new("look-cube-sepia", LOOK_CUBE_SEPIA_DESC, COLORS, 40, 6)
        },
    },
    Case {
        screen: Screen {
            arrow: Some(COLORS_TIP),
            vtlook: Some(include_bytes!(
                "../../../../crates/vtium/install/looks/deuteranopia.vtlook"
            )),
            ..Screen::new(
                "look-deuteranopia-correct",
                LOOK_DEUTERANOPIA_CORRECT_DESC,
                COLORS,
                40,
                6,
            )
        },
    },
    preset(
        "look-dim",
        LOOK_DIM_DESC,
        include_bytes!("../../../../crates/vtium/install/looks/dim.vtlook"),
    ),
    preset(
        "look-high-contrast",
        LOOK_HIGH_CONTRAST_DESC,
        include_bytes!("../../../../crates/vtium/install/looks/high-contrast.vtlook"),
    ),
    preset(
        "look-night",
        LOOK_NIGHT_DESC,
        include_bytes!("../../../../crates/vtium/install/looks/night.vtlook"),
    ),
    preset(
        "look-protanopia",
        LOOK_PROTANOPIA_DESC,
        include_bytes!("../../../../crates/vtium/install/looks/protanopia.vtlook"),
    ),
    preset(
        "look-tritanopia",
        LOOK_TRITANOPIA_DESC,
        include_bytes!("../../../../crates/vtium/install/looks/tritanopia.vtlook"),
    ),
    Case {
        screen: card("shader-plain", SHADER_PLAIN_DESC, None),
    },
    Case {
        screen: card("shader-scanlines", SHADER_SCANLINES_DESC, Some(SCANLINES)),
    },
    Case {
        screen: card(
            "shader-scanlines-dense",
            SHADER_SCANLINES_DENSE_DESC,
            Some(SCANLINES_DENSE),
        ),
    },
    Case {
        screen: card("shader-mask", SHADER_MASK_DESC, Some(MASK)),
    },
    Case {
        screen: Screen {
            orientation: Orientation::Right,
            ..card(
                "shader-mask-slot-right",
                SHADER_MASK_SLOT_RIGHT_DESC,
                Some(MASK_SLOT),
            )
        },
    },
    color_scheme(
        "palette-kiln",
        PALETTE_KILN_DESC,
        include_bytes!("../../../../crates/vtium/install/palettes/kiln.palette"),
    ),
    color_scheme(
        "palette-dracula",
        PALETTE_DRACULA_DESC,
        include_bytes!("../../../../crates/vtium/install/palettes/dracula.palette"),
    ),
    color_scheme(
        "palette-catppuccin-latte",
        PALETTE_CATPPUCCIN_LATTE_DESC,
        include_bytes!("../../../../crates/vtium/install/palettes/catppuccin-latte.palette"),
    ),
    color_scheme(
        "palette-catppuccin-frappe",
        PALETTE_CATPPUCCIN_FRAPPE_DESC,
        include_bytes!("../../../../crates/vtium/install/palettes/catppuccin-frappe.palette"),
    ),
    color_scheme(
        "palette-catppuccin-macchiato",
        PALETTE_CATPPUCCIN_MACCHIATO_DESC,
        include_bytes!("../../../../crates/vtium/install/palettes/catppuccin-macchiato.palette"),
    ),
    color_scheme(
        "palette-catppuccin-mocha",
        PALETTE_CATPPUCCIN_MOCHA_DESC,
        include_bytes!("../../../../crates/vtium/install/palettes/catppuccin-mocha.palette"),
    ),
    color_scheme(
        "palette-tokyo-night",
        PALETTE_TOKYO_NIGHT_DESC,
        include_bytes!("../../../../crates/vtium/install/palettes/tokyo-night.palette"),
    ),
    color_scheme(
        "palette-tokyo-night-storm",
        PALETTE_TOKYO_NIGHT_STORM_DESC,
        include_bytes!("../../../../crates/vtium/install/palettes/tokyo-night-storm.palette"),
    ),
    color_scheme(
        "palette-tokyo-night-moon",
        PALETTE_TOKYO_NIGHT_MOON_DESC,
        include_bytes!("../../../../crates/vtium/install/palettes/tokyo-night-moon.palette"),
    ),
    color_scheme(
        "palette-tokyo-night-day",
        PALETTE_TOKYO_NIGHT_DAY_DESC,
        include_bytes!("../../../../crates/vtium/install/palettes/tokyo-night-day.palette"),
    ),
    color_scheme(
        "palette-gruvbox-dark",
        PALETTE_GRUVBOX_DARK_DESC,
        include_bytes!("../../../../crates/vtium/install/palettes/gruvbox-dark.palette"),
    ),
    color_scheme(
        "palette-gruvbox-light",
        PALETTE_GRUVBOX_LIGHT_DESC,
        include_bytes!("../../../../crates/vtium/install/palettes/gruvbox-light.palette"),
    ),
    color_scheme(
        "palette-sunny",
        PALETTE_SUNNY_DESC,
        include_bytes!("../../../../crates/vtium/install/palettes/sunny.palette"),
    ),
    color_scheme(
        "palette-ink",
        PALETTE_INK_DESC,
        include_bytes!("../../../../crates/vtium/install/palettes/ink.palette"),
    ),
];
