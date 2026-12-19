//! Tier 2's screens, each with the baseline that judges it.
//!
//! The first baselines were drawn with an outline font, DejaVu Sans Mono
//! through FreeType; two of them judge vtium where no outline glyph shows,
//! the two block screens, which hold only sprites and spaces. vtium's own
//! screens follow: text in unifont, color glyphs from an RGBA strike of a
//! vitrified set built in memory (vtium/vtium#23), the small displays in
//! the PSF fonts `tools/testfont` writes (vtium/vtium#75), vtium's own
//! drawing over a frame, its notices and on-screen display, at two display
//! sizes (ADR-1401 D5, D7), and pictures. The outline screens come last,
//! drawn from the test font set of outline fonts that [`crate::fonts`]
//! fetches (ADR-1503 D9).

use crate::draw::Screen;
use bidi::BIDI_CASES;
use clock::CLOCK_CASES;
use font_sets::{FONT_SET_CASES, MERGED_CASES};
use ghostty::GHOSTTY_CASES;
use grid::GRID_CASES;
use images::{OUTLINE_PICTURE_CASES, PICTURE_CASES};
use ink::INK_CASES;
use isolated::ISOLATED_CASES;
use lines::LINE_CASES;
use login::LOGIN_CASES;
use looks::{GPU_ONLY_CASES, LOOK_CASES};
use outline::OUTLINE_CASES;
use overlays::OVERLAY_CASES;
use pointer::POINTER_CASES;
use slide::{SLIDE_CASES, SLIDE_CPU_CASES};
use small::SMALL_CASES;
use text::{MORE_TEXT_CASES, TEXT_CASES};

mod bidi;
mod clock;
mod font_sets;
pub mod ghostty;
mod grid;
mod images;
mod ink;
mod isolated;
mod lines;
mod login;
mod looks;
mod outline;
mod overlays;
mod pointer;
mod slide;
mod small;
mod text;
pub(crate) mod traces;

/// A screen, whose baseline is `tools/tier2/baselines/<name>.ppm`.
#[derive(Clone, Copy, Debug)]
pub struct Case {
    pub screen: Screen,
}

/// A screen only the GPU path draws: a vtlook with spatial filters that
/// the CPU path does not draw, such as sharpen, curvature and glow. The
/// screen's `vtlook` holds the vtlook, and `judge` says what its drawing
/// on Mesa's llvmpipe is judged against. Its case in the report is
/// `<name>@gpu`, and a run with no GL reports it as not run.
///
/// References:
/// - ADR-1304, Verification, "Tier 2 judges each filter": sharpen against tier 2's own Rust version of its formula, curvature and glow against vtium's own baselines drawn on the GPU path alone; "The reach holds across tiles".
#[derive(Clone, Copy, Debug)]
pub struct GpuOnly {
    pub screen: Screen,
    pub judge: Judge,
}

/// What a [`GpuOnly`] screen's drawing is judged against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judge {
    /// Tier 2's own Rust version of the vtlook's spatial filters
    /// (`crate::reference`), applied to the CPU path's drawing of the
    /// screen with no vtlook, within the sidecar `gpu/<name>.tol`.
    Reference,
    /// Its own baseline, `baselines/<name>.ppm`, drawn on llvmpipe, which
    /// stays unapproved until the maintainer reviews it.
    Baseline,
    /// The same screen drawn whole in one tile, within the sidecar
    /// `gpu/<name>.tol`, while this drawing holds the largest texture to
    /// `largest` pixels a side, so the upright frame is drawn in tiles
    /// that overlap by twice the chain's reach.
    OneTile { largest: u32 },
    /// Frames drawn on the frame clock at the ticks `Clock` gives, each
    /// stacked below the one before into one picture. The picture is
    /// judged twice: against its own baseline, `baselines/<name>.ppm`, which
    /// stays unapproved until the maintainer reviews it, and against tier
    /// 2's own Rust version of the shader's formula, run through the same
    /// ticks and inputs, within the sidecar `gpu/<name>.tol`.
    Clock(&'static Clock),
    /// Frames drawn while the grid slides, each with the lag `Slide`
    /// gives, stacked below the one before into one picture. The picture
    /// is judged twice: against its own baseline, `baselines/<name>.ppm`,
    /// which stays unapproved until the maintainer reviews it, and
    /// against tier 2's own model of the slide built from the CPU path's
    /// drawings of the screen (`crate::slide`), within the sidecar
    /// `gpu/<name>.tol`.
    Slide(&'static Slide),
    /// A shader in Ghostty's dialect, drawn through the console's own
    /// set-up of such a shader, one frame or one at each of its ticks,
    /// stacked from the top. The picture is judged against its own baseline,
    /// `baselines/<name>.ppm`, which stays unapproved until the maintainer
    /// reviews it. A set-up that logs a warning, or whose translation
    /// report is not the one `Ghostty` pins, is an error.
    Ghostty(&'static Ghostty),
}

/// A shader written for Ghostty, as its author wrote it, and what its
/// screen draws with it.
///
/// References:
/// - ADR-1304 D20: the file loads unchanged, and its translation report, pinned under llvmpipe in tier 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ghostty {
    /// The shader's name, its file's name without `.glsl`, as a vtlook
    /// names it in `[spatial NAME]`.
    pub name: &'static str,
    /// The author's file.
    pub code: &'static str,
    /// Each frame's tick on the frame clock, for a shader that reads the
    /// time; `None` draws the screen once, as a display off the clock.
    pub ticks: Option<&'static [ClockTick]>,
    /// The lines of the shader's translation report under llvmpipe.
    pub report: &'static [&'static str],
}

/// The frames of a screen drawn while the grid slides, on a console with
/// smooth scrolling on: the lag of each frame, set on the renderer before
/// the frame as the head sets it. The screen's second part, `Screen::next`,
/// is fed before the frame that says so, and the frames after it show it
/// too.
///
/// References:
/// - ADR-1310 D5: the row slot on the GPU path draws the grid's rows moved by the lag, from the ring of drawn rows.
/// - ADR-1310, Verification, "What moves and what stays".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slide {
    /// Each frame's step, in the order they are drawn.
    pub steps: &'static [SlideStep],
}

/// One frame of a slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlideStep {
    /// The lag in the display's pixels along the rows, positive while the
    /// text shows below its place, as `Renderer::set_slide` takes it.
    pub lag: i64,
    /// Whether the screen's second part is fed before this frame.
    pub next: bool,
}

/// The frames of a screen drawn on the frame clock: the shader its
/// display draws, at its declared defaults, and the tick of each frame.
/// The screen's second part, `Screen::next`, is fed before the frame that
/// says so, and the frames after it show it too.
///
/// References:
/// - ADR-1305, Verification, "Tier 2": a shader that reads the time drawn at fixed ticks, and one that reads its previous frame through a fixed sequence of frames, with no clock at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    /// The packaged shader the display draws, by its filter's name.
    pub shader: &'static str,
    /// Each frame's tick, in the order they are drawn. A frame's delta is
    /// the time since the frame before, 0 on the first, as the clock
    /// gives it.
    pub ticks: &'static [ClockTick],
}

/// One frame's tick on the frame clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockTick {
    /// Nanoseconds since the clock started: `vtTime` before the hour's
    /// wrap.
    pub nanos: u64,
    /// `vtFrame`.
    pub frame: u32,
    /// Whether the screen's second part is fed before this frame.
    pub next: bool,
}

impl Judge {
    /// Whether the screen has a baseline of its own.
    pub fn by_baseline(self) -> bool {
        matches!(
            self,
            Judge::Baseline | Judge::Clock(_) | Judge::Slide(_) | Judge::Ghostty(_)
        )
    }

    /// How the report and the lists' check name it.
    pub fn name(self) -> &'static str {
        match self {
            Judge::Reference => "against its Rust reference",
            Judge::Baseline | Judge::Ghostty(_) => "against its baseline",
            Judge::OneTile { .. } => "against its drawing in one tile",
            Judge::Clock(_) => "against its baseline and against its Rust reference",
            Judge::Slide(_) => "against its baseline and against tier 2's model of the slide",
        }
    }
}

/// The screens only the GPU path draws, in the order the report lists
/// them, after every screen's GPU case: the shaders' screens, then the
/// frame clock's, then the slide's, then the Ghostty shaders'.
pub const GPU_ONLY: &[GpuOnly] = &join_only::<
    { GPU_ONLY_CASES.len() + CLOCK_CASES.len() + SLIDE_CASES.len() + GHOSTTY_CASES.len() },
>(&[GPU_ONLY_CASES, CLOCK_CASES, SLIDE_CASES, GHOSTTY_CASES]);

/// Each of `parts`' cases in order, `N` in all.
const fn join_only<const N: usize>(parts: &[&[GpuOnly]]) -> [GpuOnly; N] {
    let mut all = [parts[0][0]; N];
    let mut i = 0;
    let mut p = 0;
    while p < parts.len() {
        let mut j = 0;
        while j < parts[p].len() {
            all[i] = parts[p][j];
            i += 1;
            j += 1;
        }
        p += 1;
    }
    assert!(i == N, "every case once");
    all
}

/// A [`GpuOnly`] screen's case in the report: its name, with `@gpu`
/// after it, as each screen's case on the GPU path is named.
pub fn gpu_only_name(screen: &str) -> String {
    format!("{screen}@gpu")
}

/// The case of a [`Judge::Clock`] screen judged against tier 2's Rust
/// version of its shader's formula: its name, with `@gpu-formula` after
/// it.
pub fn formula_name(screen: &str) -> String {
    format!("{screen}@gpu-formula")
}

/// The case of a [`Judge::Slide`] screen judged against tier 2's model of
/// the slide: its name, with `@gpu-model` after it.
pub fn model_name(screen: &str) -> String {
    format!("{screen}@gpu-model")
}

/// Every case of the report that `case` gives: its `@gpu` case, and after
/// it, for a screen drawn on the frame clock its `@gpu-formula` case, and
/// for a screen drawn while the grid slides its `@gpu-model` case.
pub fn gpu_only_names(case: &GpuOnly) -> Vec<String> {
    let mut names = vec![gpu_only_name(case.screen.name)];
    match case.judge {
        Judge::Clock(_) => names.push(formula_name(case.screen.name)),
        Judge::Slide(_) => names.push(model_name(case.screen.name)),
        Judge::Reference | Judge::Baseline | Judge::OneTile { .. } | Judge::Ghostty(_) => {}
    }
    names
}

/// Every case, in the order the report lists them: the screens below,
/// then the ink screens, then the right-to-left screens.
pub const CASES: &[Case] =
    &join::<{ BASE.len() + 4 * INK_CASES.len() + BIDI_CASES.len() }>(BASE, &INK_CASES, &BIDI_CASES);

/// `base` followed by each of `ink`'s cases, then `rest`, `N` in all.
const fn join<const N: usize>(base: &[Case], ink: &[[Case; 4]], rest: &[Case]) -> [Case; N] {
    assert!(
        N == base.len() + 4 * ink.len() + rest.len(),
        "every case once"
    );
    let mut all = [base[0]; N];
    let mut i = 0;
    while i < base.len() {
        all[i] = base[i];
        i += 1;
    }
    let mut k = 0;
    while k < ink.len() {
        let mut j = 0;
        while j < 4 {
            all[base.len() + 4 * k + j] = ink[k][j];
            j += 1;
        }
        k += 1;
    }
    let mut r = 0;
    while r < rest.len() {
        all[base.len() + 4 * ink.len() + r] = rest[r];
        r += 1;
    }
    all
}

/// The screens before the ink screens, part by part.
const BASE_PARTS: &[&[Case]] = &[
    GRID_CASES,
    TEXT_CASES,
    POINTER_CASES,
    MORE_TEXT_CASES,
    SMALL_CASES,
    OVERLAY_CASES,
    PICTURE_CASES,
    ISOLATED_CASES,
    OUTLINE_CASES,
    OUTLINE_PICTURE_CASES,
    FONT_SET_CASES,
    LINE_CASES,
    MERGED_CASES,
    LOGIN_CASES,
    LOOK_CASES,
    SLIDE_CPU_CASES,
];

/// The screens before the ink screens.
const BASE: &[Case] = &concat::<{ total(BASE_PARTS) }>(BASE_PARTS);

/// How many cases `parts` hold in all.
const fn total(parts: &[&[Case]]) -> usize {
    let mut n = 0;
    let mut p = 0;
    while p < parts.len() {
        n += parts[p].len();
        p += 1;
    }
    n
}

/// Each of `parts`' cases in order, `N` in all.
const fn concat<const N: usize>(parts: &[&[Case]]) -> [Case; N] {
    let mut all = [parts[0][0]; N];
    let mut i = 0;
    let mut p = 0;
    while p < parts.len() {
        let mut j = 0;
        while j < parts[p].len() {
            all[i] = parts[p][j];
            i += 1;
            j += 1;
        }
        p += 1;
    }
    assert!(i == N, "every case once");
    all
}

/// The outline screens whose drawing shows a defect, each listed in
/// `pending.tsv` with the issue that owes the fix. `tier2 run` does not
/// draw them, so no baseline records the defect; `tier2 render` draws them
/// with the others, so the defect can be seen. When its fix lands, a
/// screen moves to [`CASES`], its baseline is added and its pending row
/// goes.
pub const WAITING: &[Case] = &[];
