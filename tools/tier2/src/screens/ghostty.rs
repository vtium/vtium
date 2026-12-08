//! The Ghostty screens: shaders written for Ghostty's `custom-shader`,
//! each as its author wrote it, drawn over the shader card on the GPU path
//! alone through the console's own set-up of a display whose chain holds
//! a shader in Ghostty's dialect (`vtium::gpu::ghostty::pipeline`): the
//! translation for the desktop OpenGL context at every set-up, the link,
//! and the translation report from the linked program's active uniforms.
//!
//! The files are `tools/tier2/ghostty/crt.glsl` and `vhs.glsl`, from the
//! collection hackrdotsh/ghostty-shaders at the commit tools/shader-timing
//! names. They are the only files of that collection whose licenses let
//! vtium's tree hold them: crt's Unlicense and vhs's MIT, each stated in
//! the file's own header. Each is the author's file byte for byte, which
//! [`SHA256`] pins, so `vhs.glsl` keeps the int literal that
//! tools/shader-timing changes for OpenGL ES.
//!
//! crt reads no time, so its screen is one frame. vhs reads `iTime`, so
//! its display draws on the frame clock, and its screen draws three frames
//! at fixed ticks, with no clock at all, stacked from the top as the frame
//! clock's screens stack theirs (`crate::clock::stack`). Each screen is
//! judged against its own golden, drawn on llvmpipe, provisional until the
//! maintainer reviews it. Each also pins its shader's translation report
//! under llvmpipe: a set-up that logs a warning, a report that differs, or
//! a display that drops the shader is an error, never a pass.
//!
//! References:
//! - ADR-1304 D20: a Ghostty shader loads as its author wrote it, is translated at every load, and draws on the desktop OpenGL context; "the reports as a test" pins the reports of crt and of vhs under llvmpipe in tier 2.
//! - ADR-1305, Verification, "Tier 2": a shader that reads the time drawn at fixed ticks, with no clock at all.

use super::looks::card;
use super::{ClockTick, Ghostty, GpuOnly, Judge};
use crate::draw::Screen;

/// The SHA-256 of each Ghostty file the screens draw, by its shader's
/// name: the author's file in hackrdotsh/ghostty-shaders at
/// 6b3e4d1c88e62989e5fa626a9fa59b4a8664ce6f, byte for byte.
pub const SHA256: &[(&str, &str)] = &[
    (
        "crt",
        "a963689b984b204bf300db7b3b66e79be7d174d2860b42e800e4399c202c07dd",
    ),
    (
        "vhs",
        "bf0f3e4ecfc32c733dc4fb6faf06e1cf433cae8972150e3637de1ae27b17bbe8",
    ),
];

/// crt.glsl, Timothy Lottes's CRTS as Qwerasd adapted it for Ghostty.
const CRT: Ghostty = Ghostty {
    name: "crt",
    code: include_str!("../../ghostty/crt.glsl"),
    ticks: None,
    report: &[],
};

/// vhs.glsl's three ticks: time 0 at frame 0, 2.5 s at frame 150, and
/// 12 s at frame 720, at 60 frames a second, so the tracking band, which
/// rolls down the screen once every 25 s, sits at three places.
const VHS_TICKS: &[ClockTick] = &[
    ClockTick {
        nanos: 0,
        frame: 0,
        next: false,
    },
    ClockTick {
        nanos: 2_500_000_000,
        frame: 150,
        next: false,
    },
    ClockTick {
        nanos: 12_000_000_000,
        frame: 720,
        next: false,
    },
];

/// vhs.glsl, Alex Brinsmead's degraded VHS tape and CRT monitor.
const VHS: Ghostty = Ghostty {
    name: "vhs",
    code: include_str!("../../ghostty/vhs.glsl"),
    ticks: Some(VHS_TICKS),
    report: &[],
};

const GHOSTTY_CRT_DESC: &str = concat!(
    "crt.glsl, written for Ghostty's custom-shader, as its author wrote it (tools/tier2/ghostty/crt.glsl, Unlicense), drawn on the GPU path alone on llvmpipe through the console's own set-up of a Ghostty shader: translated for the desktop OpenGL context, linked, and drawn as a pass of its own over the whole frame, judged against its own golden (ADR-1304 D20). Its translation report is empty. ",
    "The screen is the shader card, 48 by 14 cells of DejaVu Sans Mono at 16 pixels, 432x224, with vtium's pointer over the word green. ",
    "Correct: the card as on a curved CRT tube, at a third of the display's resolution, since the file's SCALE of 0.33 makes each scanline 3 pixels high. The picture is coarse and soft: the large color areas and the white block keep their places and colors, while the smaller letters blur into blocks that are hard to read. Dark scanlines run across the whole picture, and a fine shadow mask textures the colors at 1:1. The picture bows slightly toward its corners, and the corners and edges are darker than the middle. The card reads the right way up, with nothing mirrored: the title row at the top, the prompt at the bottom and the colors left to right as in shader-plain."
);

const GHOSTTY_VHS_DESC: &str = concat!(
    "vhs.glsl, written for Ghostty's custom-shader, as its author wrote it (tools/tier2/ghostty/vhs.glsl, MIT), drawn on the GPU path alone on llvmpipe through the console's own set-up of a Ghostty shader, at three ticks the case sets: time 0 at frame 0, 2.5 s at frame 150 and 12 s at frame 720. The shader reads iTime, so the display draws on the frame clock, and each tick presents a new frame. The three frames are stacked from the top, each 432x224, with a gray band 4 pixels high between two frames, judged against its own golden (ADR-1304 D20, ADR-1305). Its translation report is empty. ",
    "The screen is the shader card, 48 by 14 cells of DejaVu Sans Mono at 16 pixels, with vtium's pointer over the word green. ",
    "Correct: each frame is the card as a worn VHS tape played on a CRT: brighter and warmer than shader-plain, with a slight bulge, darkened corners, colors smeared to the right with red and blue fringes, grain and white specks, and the text still readable. The card reads the right way up, with nothing mirrored. The frames differ in their grain. In each frame the tracking band, a strip of rows shifted sideways, sits at a height that follows the time, counted from the bottom as Ghostty counts: at the bottom and top edges in the first frame, a tenth of the way up, across the bright block's row, in the second, and about half way up, across the italic row, in the third."
);

/// The shader card under the Ghostty shader `name`, which `tier2 ghostty`
/// draws for a file it is given, judged against nothing.
pub const fn screen(name: &'static str) -> Screen {
    card(
        name,
        "A shader written for Ghostty, drawn over the shader card by tier2 ghostty.",
        None,
    )
}

/// The Ghostty screens, judged against their goldens.
pub(super) const GHOSTTY_CASES: &[GpuOnly] = &[
    GpuOnly {
        screen: card("ghostty-crt", GHOSTTY_CRT_DESC, None),
        judge: Judge::Ghostty(&CRT),
    },
    GpuOnly {
        screen: card("ghostty-vhs", GHOSTTY_VHS_DESC, None),
        judge: Judge::Ghostty(&VHS),
    },
];
