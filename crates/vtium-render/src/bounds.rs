//! The renderer's bounds: one source for the constants the code uses and
//! for the table in this crate's README.
//!
//! The README table is generated from `BOUNDS`, which only a test build
//! holds, and `readme_table_matches_bounds` fails when the committed copy
//! differs. `VTIUM_RENDER_BLESS=1 cargo test -p vtium-render readme_table`
//! rewrites it.

/// One bound and its account, a row of the README table.
pub(crate) struct Bound {
    value: usize,
    #[cfg(test)]
    name: &'static str,
    #[cfg(test)]
    what: &'static str,
    #[cfg(test)]
    past: &'static str,
    #[cfg(test)]
    cite: &'static str,
}

/// A [`Bound`] row, written in the README table's order. Only the test
/// that checks the README reads the name and the text, so a build outside
/// tests keeps the value alone.
macro_rules! bound {
    (
        name: $name:expr,
        value: $value:expr,
        what: $what:expr,
        past: $past:expr,
        cite: $cite:expr $(,)?
    ) => {
        Bound {
            value: $value,
            #[cfg(test)]
            name: $name,
            #[cfg(test)]
            what: $what,
            #[cfg(test)]
            past: $past,
            #[cfg(test)]
            cite: $cite,
        }
    };
}

const POOL_BYTES: Bound = bound! {
    name: "POOL_BYTES_PERFORMANCE",
    value: 64 * 1024 * 1024,
    what: "Bytes of glyph pixels each of the four glyph pools holds in the performance profile; minspec's pools hold two screens of their format",
    past: "Older glyphs are evicted; a glyph that would evict one the frame draws, or that alone passes it, is drawn uncached",
    cite: "ADR-1300 D3 and D4: it bounds the glyph cache's memory, and a full cache changes no pixel",
};

const ROW_SCRATCH: Bound = bound! {
    name: "ROW_SCRATCH_MAX",
    value: 1024 * 1024,
    what: "Bytes of the row scratch, where each run of a row's drawn cells is composed",
    past: "The run is composed in bands of pixel lines that fit",
    cite: "ADR-1300 D5: one 16-pixel row across 1366 pixels is 87,424 bytes",
};

const TIMER_SAMPLES: Bound = bound! {
    name: "RENDER_TIMER_SAMPLES",
    value: 1024,
    what: "Frames whose time the render timer keeps in an interval, for the median and the 95th percentile",
    past: "Later frames count in the mean and the maximum only",
    cite: "It keeps the timer's memory fixed: 1,024 frames is about 17 seconds at 60 frames a second",
};

const POINTER_SIDE: Bound = bound! {
    name: "POINTER_SIDE_MAX",
    value: 64,
    what: "Pixels on the longest side of the pointer's arrow, which is a cell tall",
    past: "The arrow stays this tall over taller cells",
    cite: "64 by 64 is the cursor size DRM reports for `DRM_CAP_CURSOR_WIDTH` and `DRM_CAP_CURSOR_HEIGHT` when a driver sets none, so the arrow fits a cursor plane",
};

const XCURSOR_FILE: Bound = bound! {
    name: "XCURSOR_FILE_MAX",
    value: 16 * 1024 * 1024,
    what: "Bytes of one cursor theme file that the console reads and the font helper parses",
    past: "vtium does not read the file, logs why, and tries the shape's next file name",
    cite: "ADR-1309 D6: Adwaita's busy cursors are 4.7 MB, and the bound matches the font helper's largest frame",
};

const XCURSOR_TOC: Bound = bound! {
    name: "XCURSOR_TOC_MAX",
    value: 4096,
    what: "Entries in a cursor file's table of contents",
    past: "The font helper refuses the file, and vtium tries the shape's next file name",
    cite: "ADR-1309 D6: Adwaita's busy cursors have 360 entries",
};

const POINTER_SVG_BYTES: Bound = bound! {
    name: "POINTER_SVG_BYTES_MAX",
    value: 1024 * 1024,
    what: "Bytes of an SVG pointer file that the console reads and sends to the font helper",
    past: "vtium does not read the file, logs why, and draws its own pointer pictures",
    cite: "ADR-1309 D4: vtium's own file is a few kilobytes",
};

const POINTER_THEME_PIXELS: Bound = bound! {
    name: "POINTER_THEME_PIXELS_MAX",
    value: 16_384,
    what: "Pixels of one shape's pictures that the console keeps from a cursor theme, across all the sizes it keeps",
    past: "The font helper keeps the sizes from the smallest up and leaves out the rest",
    cite: "ADR-1309 D6: four pictures of 64 by 64, so the ten shapes hold at most 640 KiB",
};

#[cfg(any(test, feature = "images"))]
const PICTURE_SCREENS: Bound = bound! {
    name: "PICTURE_CACHE_SCREENS",
    value: 2,
    what: "Screens of the display, in 4-byte pixels, that its scaled and turned copies of pictures hold, in a build with `images`",
    past: "The copy no placement of the frame shows that was placed longest ago is evicted; a copy that still does not fit is scaled for each frame it draws and not kept",
    cite: "ADR-1100 D5: it bounds the memory a display's copies take, whatever pictures a program sends",
};

#[cfg(any(test, feature = "gpu"))]
const PRESENT_FRAMES: Bound = bound! {
    name: "PRESENT_HISTORY",
    value: 3,
    what: "Frames whose composed rectangles the GPU path's present keeps, to draw what a buffer of that age lacks, in a build with `gpu`",
    past: "A buffer older than the history is presented whole",
    cite: "`display-buffers`, at most 3 buffers a display (ADR-1401 D2); ADR-1303 D6",
};

#[cfg(any(test, feature = "gpu"))]
const DAMAGE_RECTS_MAX: Bound = bound! {
    name: "DAMAGE_RECTS",
    value: 20,
    what: "Rectangles that the GPU path's present draws, reads back and commits for one buffer, once the damage over the buffer's age is cut into rectangles that do not overlap, in a build with `gpu`",
    past: "The damage is the bounding box of its rectangles; a pixel present draws that was not damaged is copied from the upright frame, which the buffer already matches",
    cite: "wlroots' damage ring takes the bounding box past 20 rectangles (`WLR_DAMAGE_RING_MAX_RECTS`); ADR-1303 D6",
};

const FAILED: Bound = bound! {
    name: "FAILED_GLYPHS",
    value: 1024,
    what: "Glyphs the font drew nothing for that the glyph cache remembers, so the font is not asked for them again every frame",
    past: "A glyph that lands on a remembered one's place takes it over, and the one it replaced is asked for again the next time it is drawn",
    cite: "It bounds the table's memory however many characters a screen shows that no font holds; the table keeps no expiry, since `Renderer::glyphs_changed` and `forget_glyphs` forget the glyphs whose characters arrive",
};

const MISSING: Bound = bound! {
    name: "MISSING_CHARS",
    value: 1024,
    what: "Characters the renderer keeps of the texts it drew as the font's missing glyph since the last arrival, so that the next arrival draws those cells again",
    past: "The renderer keeps none, and the next arrival draws every cell again",
    cite: "The maintainer's choice: past 1024 different characters, one full redraw at the next arrival costs less than keeping track of each of them, and a console rarely shows that many different characters as the missing glyph. It bounds the list's memory at 4 KiB, where a screen with no arrivals would otherwise collect characters for as long as it runs",
};

#[cfg(any(test, feature = "gpu"))]
const GLYPH_TEXTURE: Bound = bound! {
    name: "GLYPH_TEXTURE_SIDE",
    value: 2048,
    what: "Pixels on the longer side of each texture a GPU glyph pool lays its slots out in, at most the GPU's largest texture, in a build with `gpu`",
    past: "The pool takes another texture",
    cite: "2048 is the least `GL_MAX_TEXTURE_SIZE` OpenGL ES 3.0 allows, so every GPU takes the pools' textures; ADR-1300 D6",
};

#[cfg(any(test, feature = "gpu"))]
const GLYPH_CEILING: Bound = bound! {
    name: "GLYPH_TEXTURE_CEILING",
    value: 512 * 1024 * 1024,
    what: "Bytes of the textures one display's GPU glyph pools and decoration sprites hold together, in a build with `gpu`",
    past: "A pool takes no new texture: a glyph it has no free slot for is drawn blank, and the pool's slots are reused as its budget evicts glyphs",
    cite: "It bounds the GPU memory a display's glyphs take at twice the 256 MiB the four pools' budgets hold together, which leaves room for the slots a frame holds past its budgets; the issue on GPU texture garbage collection; ADR-1303 D9",
};

#[cfg(any(test, feature = "gpu"))]
const IDLE: Bound = bound! {
    name: "GPU_IDLE_FRAMES",
    value: 600,
    what: "Frames a GPU texture may go unused before the GPU path gives it back: a glyph pool's last texture with no glyph in it, a picture's texture no placement showed, and the copy of the pixels beneath that no draw read, in a build with `gpu`",
    past: "The texture is freed, and made again if a later frame needs it; frames are counted, never wall time, so a display that draws nothing frees nothing",
    cite: "600 frames is ten seconds at 60 frames a second; ADR-1303 D9",
};

#[cfg(any(test, feature = "filters"))]
const COLOR_TABLE: Bound = bound! {
    name: "COLOR_TABLE_SIDE",
    value: 33,
    what: "Nodes on each side of a look's color table, which merges the look's color filters into one lattice of red, green and blue, in a build with `filters`",
    past: "Fixed: a color between two nodes is blended from the eight nodes around it",
    cite: "ADR-1304 D2: 33 is the size `.cube` files most often hold, it keeps the table under half a megabyte, and a gamma of 1.2 stays within one level of the exact curve",
};

#[cfg(any(test, all(feature = "gpu", feature = "filters")))]
const SPATIAL_REACH: Bound = bound! {
    name: "SPATIAL_REACH_MAX",
    value: 256,
    what: "Pixels from the pixel they write that a vtlook's spatial filters read, their reaches together, in a build with `gpu` and `filters`",
    past: "The chain is refused, and the head draws the built-in vtlook",
    cite: "ADR-1304 D3: a hard limit, so that the upright frame's tiles, which overlap by twice the reach, keep 1536 of OpenGL ES 3.0's least 2048 pixels for their own",
};

#[cfg(any(test, all(feature = "gpu", feature = "filters")))]
const SPATIAL_READS: Bound = bound! {
    name: "SPATIAL_READS_MAX",
    value: 25,
    what: "Pixels of its input that one pass of a vtlook's spatial filters reads for each pixel it writes, its filters' reads multiplied, in a build with `gpu` and `filters`",
    past: "The chain is refused, and the head draws the built-in vtlook",
    cite: "ADR-1304 D3 and D18: a starting value, which the maintainer revisits once real shaders have run",
};

#[cfg(any(test, all(feature = "gpu", feature = "filters")))]
const SPATIAL_FRAMES_ROW: Bound = bound! {
    name: "SPATIAL_FRAMES",
    value: 2,
    what: "Intermediate frames a display holds while a vtlook's spatial filters run in more than one pass, each RGBA8, the size of the upright frame and tiled as it is: 7.9 MiB at 1920×1080 and 31.6 MiB at 3840×2160, outside the glyph and picture budgets, in a build with `gpu` and `filters`",
    past: "A chain of three passes or more writes the two in turn, each pass reading the frame the pass before it drew",
    cite: "ADR-1304 D3: a chain of two passes needs one intermediate frame, a longer chain two, and vtium makes them only while such a chain is in force",
};

#[cfg(any(test, all(feature = "gpu", feature = "filters")))]
const HISTORY: Bound = bound! {
    name: "HISTORY_TEXTURES",
    value: 2,
    what: "Textures of a display's history for each tile of the upright frame, held while the display draws on the frame clock under a vtlook with a spatial filter that reads its previous frame, each RGBA8 and the tile's size: 15.8 MiB at 1920×1080 and 63.3 MiB at 3840×2160 in one tile, outside the glyph and picture budgets, in a build with `gpu` and `filters`",
    past: "One texture is read and the other written, and they swap after each frame that succeeds, since GL ES 3.0 leaves undefined a draw that reads the texture it writes",
    cite: "ADR-1305 D2: two RGBA8 textures for each tile of the upright frame, made only while a feedback look draws on the clock, in no budget, with a bounds row of their own",
};

#[cfg(any(test, all(feature = "gpu", feature = "filters")))]
const TIME_WRAP: Bound = bound! {
    name: "TIME_WRAP_SECONDS",
    value: 3600,
    what: "Seconds after which `vtTime`, the time a spatial shader that reads the time gets, wraps back to 0, in a build with `gpu` and `filters`",
    past: "The time starts again from 0, worked out from whole nanoseconds, so it is exact after any length of run; a shader whose cycle does not divide an hour jumps once an hour",
    cite: "ADR-1305 D1: below 4096 s a `highp float` resolves a quarter of a millisecond, and an hour divides evenly by many periods",
};

#[cfg(any(
    test,
    all(feature = "gpu", feature = "filters", feature = "test-hooks")
))]
const FLOOR_RUN: Bound = bound! {
    name: "FLOOR_RUN_FRAMES",
    value: 8,
    what: "Frames of the run that measures a vtlook's filters against a display's frame-rate floor, drawn off-screen at the display's size and each timed between two `glFinish` calls, when a vtlook loads or a display changes, in a build with `gpu` and `filters`",
    past: "The run draws no more; one second over the median frame's time is the measured rate",
    cite: "ADR-1304 D16: a run of 8 frames, a row of vtium-render's bounds table, costs a few tens of milliseconds on a desktop GPU and up to 1.7 s on the slowest GPU measured, once for each change",
};

#[cfg(any(test, all(feature = "gpu", feature = "filters")))]
const COMPILE_LOG: Bound = bound! {
    name: "COMPILE_LOG_MAX",
    value: 4096,
    what: "Bytes of a driver's compile log that the log line about a refused vtlook carries, its line breaks written as `\\n`, in a build with `gpu` and `filters`",
    past: "The log is cut there, and the cut is marked",
    cite: "ADR-1304 D6: a compile log can run to many lines, and the log line is written once for each set-up",
};

#[cfg(any(test, feature = "scroll-pan"))]
const TWINS: Bound = bound! {
    name: "TWIN_BUFFERS",
    value: 4,
    what: "Display buffers the pan remembers the stale copies of rows for, in a build with `scroll-pan`; a display flips between two or three buffers",
    past: "The buffer drawn longest ago is forgotten, and a buffer the pan does not remember has both copies of every row stale, so each row is drawn again before a window shows it",
    cite: "ADR-1310 D6: the pan draws a row's second copy only where a window reaches it; `display-buffers` allows at most 3 buffers a display (ADR-1401 D2)",
};

#[cfg(any(test, feature = "scroll-pan"))]
const COPY_LOG: Bound = bound! {
    name: "COPY_FRAMES",
    value: 4,
    what: "Frames whose changed areas the copy keeps, so that it copies into a display buffer that many frames old only those areas, in a build with `scroll-pan`",
    past: "A buffer older than that gets the whole screen copied into it",
    cite: "ADR-1310 D6 and ADR-1401 D2: the copy keeps its ring in system memory; `display-buffers` allows at most 3 buffers a display",
};

#[cfg(any(test, feature = "scroll-pan"))]
const OVERSCAN: Bound = bound! {
    name: "OVERSCAN_ROWS",
    value: 4,
    what: "Rows of the scrollback above the screen that a frame asks vtium-term to hand it at least, in a build with `scroll-pan`; spare pixel lines above the grid that show more rows ask for as many as they show",
    past: "A row further up is drawn only when the spare lines show it, or once it scrolls into view",
    cite: "ADR-1310 D2: K is 4 rows on each side, fixed, and the snapshot captures one row more for the ink of the rows next to it",
};

/// Every bound, in the README table's order.
#[cfg(test)]
pub(crate) const BOUNDS: [Bound; 27] = [
    POOL_BYTES,
    ROW_SCRATCH,
    TIMER_SAMPLES,
    POINTER_SIDE,
    XCURSOR_FILE,
    XCURSOR_TOC,
    POINTER_SVG_BYTES,
    POINTER_THEME_PIXELS,
    PICTURE_SCREENS,
    PRESENT_FRAMES,
    DAMAGE_RECTS_MAX,
    FAILED,
    MISSING,
    GLYPH_TEXTURE,
    GLYPH_CEILING,
    IDLE,
    COLOR_TABLE,
    SPATIAL_REACH,
    SPATIAL_READS,
    SPATIAL_FRAMES_ROW,
    HISTORY,
    TIME_WRAP,
    FLOOR_RUN,
    COMPILE_LOG,
    TWINS,
    COPY_LOG,
    OVERSCAN,
];

/// Rows of the scrollback above the screen that a frame asks for at
/// least.
///
/// References:
/// - ADR-1310 D2: this bound is K, 4 rows on each side, fixed.
#[cfg(feature = "scroll-pan")]
pub(crate) const OVERSCAN_ROWS: usize = OVERSCAN.value;

/// Nodes on each side of a look's color table.
#[cfg(feature = "filters")]
pub const COLOR_TABLE_SIDE: usize = COLOR_TABLE.value;

/// Pixels a vtlook's spatial filters reach together.
#[cfg(all(feature = "gpu", feature = "filters"))]
#[expect(clippy::cast_possible_truncation, reason = "the bound is 256")]
pub const SPATIAL_REACH_MAX: u32 = SPATIAL_REACH.value as u32;

/// Pixels one pass of a vtlook's spatial filters reads for each pixel.
#[cfg(all(feature = "gpu", feature = "filters"))]
#[expect(clippy::cast_possible_truncation, reason = "the bound is 25")]
pub const SPATIAL_READS_MAX: u32 = SPATIAL_READS.value as u32;

/// Intermediate frames a display holds for a chain of spatial filters in
/// several passes.
#[cfg(all(feature = "gpu", feature = "filters"))]
pub(crate) const SPATIAL_FRAMES: usize = SPATIAL_FRAMES_ROW.value;

/// Textures of a display's history for each tile of the upright frame.
#[cfg(all(feature = "gpu", feature = "filters"))]
pub(crate) const HISTORY_TEXTURES: usize = HISTORY.value;

/// Seconds after which the time a spatial shader reads wraps back to 0.
#[cfg(all(feature = "gpu", feature = "filters"))]
pub(crate) const TIME_WRAP_SECONDS: u64 = TIME_WRAP.value as u64;

/// Frames of the frame-rate floor's run. Only tests run it until the
/// binary measures a vtlook against its floor.
#[cfg(all(
    feature = "gpu",
    feature = "filters",
    any(test, feature = "test-hooks")
))]
pub(crate) const FLOOR_RUN_FRAMES: usize = FLOOR_RUN.value;

/// Bytes of a driver's compile log that a log line carries.
#[cfg(all(feature = "gpu", feature = "filters"))]
pub(crate) const COMPILE_LOG_MAX: usize = COMPILE_LOG.value;

/// Bytes each glyph pool may hold in the performance profile.
pub const POOL_BYTES_PERFORMANCE: u64 = POOL_BYTES.value as u64;

/// Bytes the row scratch may hold; a taller row is composed in bands.
pub const ROW_SCRATCH_MAX: usize = ROW_SCRATCH.value;

/// Frames whose time an interval keeps for its percentiles.
pub const RENDER_TIMER_SAMPLES: usize = TIMER_SAMPLES.value;

/// Screens of 4-byte pixels a display's copies of pictures hold.
#[cfg(feature = "images")]
pub const PICTURE_CACHE_SCREENS: usize = PICTURE_SCREENS.value;

/// Frames of composed rectangles the GPU path's present keeps.
#[cfg(feature = "gpu")]
pub const PRESENT_HISTORY: usize = PRESENT_FRAMES.value;

/// Rectangles the GPU path's present gives for one buffer before it gives
/// their bounding box.
#[cfg(feature = "gpu")]
pub(crate) const DAMAGE_RECTS: usize = DAMAGE_RECTS_MAX.value;

/// Glyphs the font drew nothing for that the cache remembers.
pub(crate) const FAILED_GLYPHS: usize = FAILED.value;

/// Characters of the texts drawn as the missing glyph that the renderer
/// keeps between arrivals. Past 1024 different characters, one full redraw
/// at the next arrival costs less than keeping track of each of them, and a
/// console rarely shows that many different characters as the missing
/// glyph.
pub(crate) const MISSING_CHARS: usize = MISSING.value;

/// The longer side of a GPU glyph pool's texture.
#[cfg(feature = "gpu")]
#[expect(clippy::cast_possible_truncation, reason = "the bound is 2048")]
pub(crate) const GLYPH_TEXTURE_SIDE: u32 = GLYPH_TEXTURE.value as u32;

/// Bytes of one display's GPU glyph textures together.
#[cfg(feature = "gpu")]
pub(crate) const GLYPH_TEXTURE_CEILING: u64 = GLYPH_CEILING.value as u64;

/// Frames an unused GPU texture is kept before it is given back.
#[cfg(feature = "gpu")]
pub const GPU_IDLE_FRAMES: u64 = IDLE.value as u64;

/// Display buffers the pan remembers stale second copies of rows for.
#[cfg(feature = "scroll-pan")]
pub(crate) const TWIN_BUFFERS: usize = TWINS.value;

/// Frames of changed areas the copy keeps.
#[cfg(feature = "scroll-pan")]
pub(crate) const COPY_FRAMES: usize = COPY_LOG.value;

/// The pointer's longest side in pixels.
#[expect(clippy::cast_possible_truncation, reason = "the bound is 64")]
pub const POINTER_SIDE_MAX: u32 = POINTER_SIDE.value as u32;

/// The most bytes of one cursor theme file vtium reads.
pub const XCURSOR_FILE_MAX: usize = XCURSOR_FILE.value;

/// The most entries of a cursor file's table of contents.
pub const XCURSOR_TOC_MAX: usize = XCURSOR_TOC.value;

/// The most bytes of an SVG pointer file vtium reads.
pub const POINTER_SVG_BYTES_MAX: usize = POINTER_SVG_BYTES.value;

/// The most pixels of one shape's pictures kept from a cursor theme.
pub const POINTER_THEME_PIXELS_MAX: usize = POINTER_THEME_PIXELS.value;

#[cfg(test)]
#[expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]
mod tests {
    use super::*;

    const BEGIN: &str = "<!-- bounds table: generated from src/bounds.rs -->\n";
    const END: &str = "<!-- end of bounds table -->\n";

    /// The README table, generated from [`BOUNDS`].
    fn table() -> String {
        let mut t = String::from(
            "| Bound | Value | What it bounds | Past it | Citation |\n|---|---|---|---|---|\n",
        );
        for b in &BOUNDS {
            t += &format!(
                "| `{}` | {} | {} | {} | {} |\n",
                b.name, b.value, b.what, b.past, b.cite
            );
        }
        t
    }

    #[test]
    fn readme_table_matches_bounds() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/README.md");
        let readme = std::fs::read_to_string(path).expect("README.md");
        let start = readme
            .find(BEGIN)
            .expect("README.md lacks the begin marker")
            + BEGIN.len();
        let end = readme.find(END).expect("README.md lacks the end marker");
        let want = table();
        if readme[start..end] == want {
            return;
        }
        if std::env::var_os("VTIUM_RENDER_BLESS").is_some() {
            let fresh = format!("{}{want}{}", &readme[..start], &readme[end..]);
            std::fs::write(path, fresh).expect("rewrite README.md");
            return;
        }
        panic!(
            "README.md's bounds table differs from src/bounds.rs; \
             rerun with VTIUM_RENDER_BLESS=1 to rewrite it. Generated:\n{want}"
        );
    }
}
