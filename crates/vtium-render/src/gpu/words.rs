//! The words the GPU path's pipeline writes to the log about a vtlook it
//! could not draw, the reasons a spatial filter's chain is refused, which
//! the head writes into the vtlook's error report, and the end of the log
//! line about a display that missed its frame-rate floor.

use std::fmt;

/// The log's note for a display that draws without its vtlook's filters,
/// `why` the reason, one of the reasons below. The head that logs it names
/// the display.
#[cfg(feature = "filters")]
pub(crate) fn dropped(why: &str) -> String {
    format!("vtium draws this display without the vtlook's filters: {why}")
}

/// The reason a color table could not be built, `e` the error.
#[cfg(feature = "filters")]
pub(crate) fn building_table(e: &str) -> String {
    format!("building the color table failed: {e}")
}

/// The reason GL refused a color table's upload, `e` the error.
#[cfg(feature = "filters")]
pub(crate) fn uploading_table(e: &str) -> String {
    format!("uploading the color table failed: {e}")
}

/// The reason the driver refused present with the color step, `e` the
/// error.
#[cfg(feature = "filters")]
pub(crate) fn compiling_color(e: &str) -> String {
    format!("compiling the color step failed: {e}")
}

/// The reason the driver refused present with the spatial filters joined,
/// `places` the chain's filters by the places the log numbers them with,
/// such as `1 roll, 2 mask`, and `log` the compile log, on one line and
/// cut to its bound.
#[cfg(feature = "filters")]
pub(crate) fn compiling_spatial(places: &str, log: &str) -> String {
    format!(
        "compiling the spatial filters failed, and the compiler's log numbers each filter by its place in the chain, {places}: {log}"
    )
}

/// The reason the desktop context refused the shader in Ghostty's dialect
/// `name`, `log` the compile log, on one line and cut to its bound. The
/// translation numbers the log's lines as the lines of the shader's own
/// file.
#[cfg(feature = "filters")]
pub(crate) fn compiling_ghostty(name: &str, log: &str) -> String {
    format!(
        "compiling the shader {name} in Ghostty's dialect failed, and the line numbers in the compiler's log are the lines of the shader's own file: {log}"
    )
}

/// The reason a display draws without a shader in Ghostty's dialect
/// because its upright frame, `size`, needs more than one tile: the
/// shader reads the whole frame, which tiles cannot give it.
#[cfg(feature = "filters")]
pub(crate) fn desktop_tiles(size: super::Size) -> String {
    format!(
        "a shader in Ghostty's dialect reads the whole frame, and this display's frame of {width}x{height} is larger than the GPU's largest texture; a tuned .vtshader with a smaller reach can run here",
        width = size.width,
        height = size.height
    )
}

/// The end of the log line about a display that draws the built-in vtlook
/// because its filters missed its frame-rate floor: `fps` the measured
/// rate, `size` the display's size such as `3840x2160`, and `needs` the
/// floor, a number or [`refresh_floor`]'s words. The head writes the
/// line's start, which names the vtlook and the display.
#[cfg(feature = "filters")]
pub(crate) fn missed_floor(fps: &str, size: &str, needs: &str) -> String {
    format!("measured {fps} fps at {size}, needs {needs}")
}

/// A floor of the display's refresh rate, `fps` that rate in whole frames
/// a second.
#[cfg(feature = "filters")]
pub(crate) fn refresh_floor(fps: &str) -> String {
    format!("{fps} (refresh)")
}

/// Marks where a compile log was cut at its bound.
#[cfg(feature = "filters")]
pub(crate) const LOG_CUT: &str = " [the rest of the compiler's log is cut]";

/// A spatial filter's name or a parameter's that does not make a name in
/// the shader, `name` the name.
#[cfg(feature = "filters")]
pub(crate) fn bad_name(name: &str) -> String {
    format!(
        "{name} cannot name a filter or a parameter: a name is lowercase letters and digits, starts with a letter, and joins its words with single dashes"
    )
}

/// A spatial filter that names one parameter twice.
#[cfg(feature = "filters")]
pub(crate) fn param_twice(filter: &str, param: &str) -> String {
    format!("the spatial filter {filter} sets its parameter {param} twice")
}

/// A spatial filter that declares fewer than one read.
#[cfg(feature = "filters")]
pub(crate) fn no_reads(filter: &str) -> String {
    format!("the spatial filter {filter} declares no reads; a filter reads at least 1 pixel")
}

/// A chain of spatial filters with none in it.
#[cfg(feature = "filters")]
pub(crate) const EMPTY_CHAIN: &str = "a chain of spatial filters needs at least one filter";

/// A chain that names one filter twice.
#[cfg(feature = "filters")]
pub(crate) fn filter_twice(filter: &str) -> String {
    format!("the vtlook names the spatial filter {filter} twice")
}

/// A chain whose filters reach further than the cap, `reach` their reach
/// together.
#[cfg(feature = "filters")]
pub(crate) fn reach_past_cap(reach: u64, cap: u32) -> String {
    format!(
        "the spatial filters reach {reach} pixels together, and a vtlook's spatial filters reach at most {cap}"
    )
}

/// A pass whose filters read more pixels than the cap, `reads` their
/// reads together.
#[cfg(feature = "filters")]
pub(crate) fn reads_past_cap(reads: u64, cap: u32) -> String {
    format!(
        "the spatial filters read {reads} pixels for each pixel they write, and one pass reads at most {cap}"
    )
}

/// A GL error of the kind `kind` after the call `before`, with GL's own
/// words in `detail`. The console logs it when the GPU path cannot draw a
/// frame.
pub fn gl_error_after(
    f: &mut fmt::Formatter<'_>,
    kind: impl fmt::Debug,
    before: impl fmt::Debug,
    detail: impl fmt::Display,
) -> fmt::Result {
    write!(f, "{kind:?} after {before:?}: {detail}")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn cannot_tile(
    width: impl fmt::Display,
    height: impl fmt::Display,
    largest_width: impl fmt::Display,
    largest_height: impl fmt::Display,
) -> String {
    format!("a {width}x{height} frame cannot be tiled within {largest_width}x{largest_height}")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn decoration_texture(
    cell_width: impl fmt::Display,
    cell_height: impl fmt::Display,
    width: impl fmt::Display,
    height: impl fmt::Display,
    largest: impl fmt::Display,
) -> String {
    format!(
        "the decoration sprites of a {cell_width}x{cell_height} cell take a {width}x{height} texture, which passes the largest texture, {largest}"
    )
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn ink_box_too_large(
    width: impl fmt::Display,
    height: impl fmt::Display,
    largest: impl fmt::Display,
) -> String {
    format!("a {width}x{height} box of a glyph's ink passes the largest texture, {largest}")
}

/// The note when the GPU's glyph textures reach their ceiling of `mib` MiB,
/// after which glyphs are drawn blank. The console logs it once.
pub fn glyph_ceiling(mib: impl fmt::Display) -> String {
    format!("GPU glyph textures at their ceiling of {mib} MiB: glyphs past it are drawn blank")
}

/// The note when the GPU's glyph textures hold no more glyphs whose ink
/// passes their cells, after `held` of them. The console logs it once.
pub fn ink_boxes_full(held: impl fmt::Display) -> String {
    format!(
        "GPU glyph textures hold no more glyphs whose ink passes their cells: glyphs past the {held} held are drawn cut at their cells"
    )
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn glyph_too_large(
    width: impl fmt::Display,
    height: impl fmt::Display,
    side: impl fmt::Display,
) -> String {
    format!("a {width}x{height} glyph passes the largest texture, {side}")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn ink_grid_too_large(cols: impl fmt::Display, rows: impl fmt::Display) -> String {
    format!("the ink grid of {cols}x{rows} cells passes the largest texture")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn texture_too_large(
    width: impl fmt::Display,
    height: impl fmt::Display,
    largest: impl fmt::Display,
) -> String {
    format!("a {width}x{height} texture passes the largest texture, {largest}")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn upload_past_texture(
    rect: impl fmt::Debug,
    width: impl fmt::Display,
    height: impl fmt::Display,
) -> String {
    format!("an upload to {rect:?} passes the {width}x{height} texture")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn frame_too_large(width: impl fmt::Display, height: impl fmt::Display) -> String {
    format!("a {width}x{height} frame passes the largest texture or viewport")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn buffer_too_large(width: impl fmt::Display, height: impl fmt::Display) -> String {
    format!("a {width}x{height} buffer passes the largest renderbuffer or viewport")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn no_uniform(name: impl fmt::Display) -> String {
    format!("the program declares no uniform `{name}`")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn uniform_is_array(name: impl fmt::Display) -> String {
    format!("`{name}` is an array, which no input value fills")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn uniform_type(
    name: impl fmt::Display,
    declared: impl fmt::Display,
    given: impl fmt::Debug,
) -> String {
    format!("`{name}` is declared a {declared}, not a {given:?}")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn input_twice(name: impl fmt::Display) -> String {
    format!("the input `{name}` is listed twice")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn value_kind(
    name: impl fmt::Display,
    kind: impl fmt::Debug,
    given: impl fmt::Debug,
) -> String {
    format!("`{name}` takes a {kind:?}, not a {given:?}")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn texture_underline_gaps_beside_n_magnified(n: impl fmt::Display) -> String {
    format!(
        "the texture of the underline gaps beside {n} magnified characters is larger than the GPU's largest texture"
    )
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const TILE_NO_COPY_MADE_READY: &str = "a tile has no copy made ready";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const TILE_NO_TEXTURE: &str = "a tile has no texture";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const COPY_NO_TEXTURE: &str = "the copy has no texture";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const PROGRAM_MADE: &str = "a program was not made";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const NO_GLYPHS_MADE_READY: &str = "no glyphs made ready";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
#[cfg(feature = "smooth-scroll")]
pub const ROW_SLOT_ONE_TILE: &str = "the row slot draws only in an upright frame of one tile";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const ROWS_MOVE_ONLY_UPRIGHT_FRAME_ONE: &str =
    "rows move only in an upright frame of one tile, through a strip made ready";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const COPY_PIXELS_BENEATH_MADE_READY: &str = "the copy of the pixels beneath is not made ready";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const CELLS_DRAWN_NO_GLYPHS: &str = "cells drawn with no glyphs";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const NO_SUCH_TEXTURE_GLYPHS: &str = "no such texture of glyphs";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const ARROW_UPLOADED: &str = "the arrow is not uploaded";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const GL_CANNOT_WAIT_GPU_FINISH_COMMANDS: &str =
    "this GL cannot wait for the GPU to finish its commands";

/// Why a GL that has no second, desktop OpenGL context refuses a shader
/// in Ghostty's dialect. The note that puts the display on the built-in
/// vtlook carries it to the log.
pub const NO_DESKTOP_GL: &str =
    "this GPU offers no desktop OpenGL context, which a shader in Ghostty's dialect needs";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const NO_TEXTURE_BOXES: &str = "no texture of boxes";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const NO_TEXTURE_COLOR_BOXES: &str = "no texture of color boxes";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const NO_SUCH_BOX: &str = "no such box";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const NO_SUCH_POOL: &str = "no such pool";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const NO_SUCH_SLOT: &str = "no such slot";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const NO_SUCH_TEXTURE: &str = "no such texture";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
#[cfg(feature = "filters")]
pub const TILE_NO_HISTORY: &str = "a tile has no history";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
#[cfg(feature = "filters")]
pub const TILE_HISTORY_NO_TEXTURE: &str = "a tile's history has no texture";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const FENCE_WAITED: &str = "the fence was waited on";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const CONTEXT_LOST: &str = "the context was lost";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn what_belongs_another_context(what: impl fmt::Display) -> String {
    format!("the {what} belongs to another context")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const TEXTURE_FREED: &str = "the texture was freed";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const RGBA16F_TEXTURE_3D_TEXTURE_WHICH_CREATE: &str =
    "an RGBA16F texture is a 3D texture, which create_volume makes";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn n3d_texture_side_side_passes_largest(
    side: impl fmt::Display,
    volume_side_max: impl fmt::Display,
) -> String {
    format!("a 3D texture {side} a side passes the largest, {volume_side_max}")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn n3d_texture_side_side_takes_need(
    side: impl fmt::Display,
    need: impl fmt::Display,
    len: impl fmt::Display,
) -> String {
    format!("a 3D texture {side} a side takes {need} bytes, not {len}")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const N3D_TEXTURE_TAKES_NO_UPLOAD_AFTER: &str = "a 3D texture takes no upload after it is made";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const UPLOAD_ROW_TOO_LONG: &str = "an upload's row is too long";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn stride_stride_bytes_does_hold_whole(
    stride: impl fmt::Display,
    row: impl fmt::Display,
) -> String {
    format!("a stride of {stride} bytes does not hold whole rows of {row} bytes")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn upload_len_bytes_short_need_rectang(
    len: impl fmt::Display,
    need: impl fmt::Display,
) -> String {
    format!("an upload of {len} bytes is short of the {need} its rectangle needs")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const TARGET_FREED: &str = "the target was freed";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const FRAGMENT_SHADERS_LACK_HIGHP_WHICH_EVERY: &str =
    "fragment shaders lack highp, which every program needs";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const PROGRAM_FREED: &str = "the program was freed";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn draw_gives_no_value_input(input: impl fmt::Display) -> String {
    format!("the draw gives no value for `{input}`")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn program_no_input_name(name: impl fmt::Display) -> String {
    format!("the program has no input `{name}`")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn name_given_twice(name: impl fmt::Display) -> String {
    format!("duplicate entry for `{name}`")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const N2D_SAMPLER_GIVEN_3D_TEXTURE: &str = "a 2D sampler is given a 3D texture";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const DRAW: &str = "a draw call reads from its target texture";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const N3D_SAMPLER_GIVEN_2D_TEXTURE: &str = "a 3D sampler is given a 2D texture";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const COPY_GOES_ONE_UPRIGHT_FRAME_ANOTHER: &str =
    "a copy goes from one upright frame to another";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const COPY: &str = "a copy reads the frame it draws into; it goes through a second frame";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn copy_src_put_passes_one_frames(src: impl fmt::Debug, put: impl fmt::Debug) -> String {
    format!("a copy of {src:?} to {put:?} passes one of its frames")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn read_rect_passes_target(rect: impl fmt::Debug) -> String {
    format!("a read of {rect:?} passes the target")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub fn read_need_bytes_given_len_bytes(need: impl fmt::Display, len: impl fmt::Display) -> String {
    format!("a read of {need} bytes is given {len} bytes")
}

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
#[cfg(feature = "filters")]
pub const PASS_NO_FRAME_DRAW: &str = "a pass has no frame to draw";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
#[cfg(feature = "filters")]
pub const PASS_FRAME_NO_TEXTURE: &str = "a pass's frame has no texture";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
#[cfg(feature = "images")]
pub const BLEND_TABLES_UPLOADED: &str = "the blend's tables are not uploaded";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
#[cfg(feature = "images")]
pub const PICTURE_TEXTURE_GONE: &str = "a picture's texture is gone";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
#[cfg(feature = "images")]
pub const NO_SCRATCH_TEXTURE: &str = "no scratch texture";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const PRESENT: &str = "present reads no frame";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const BUFFER_SIZE_DISPLAY: &str = "the buffer's size is not the display's";

/// An error of the GPU path, which the console logs when the GPU path
/// cannot draw a frame.
pub const SCRATCH_STRIP_NARROWER_THAN_BAND_MOVES: &str =
    "the scratch strip is narrower than the band it moves";

/// Why the ledger refuses a desktop draw into a display buffer or a buffer
/// in GL's memory: the desktop context draws into a frame's texture. The
/// GPU path's error carries it.
pub const DESKTOP_DRAWS_INTO_FRAME: &str =
    "a draw in the desktop context goes into an upright or intermediate frame";

/// Why the ledger refuses a texture among a desktop draw's other values,
/// `name` the uniform: the draw reads one texture, its input. The GPU
/// path's error carries it.
pub(crate) fn desktop_texture_value(name: &str) -> String {
    format!("{name}: a draw in the desktop context reads one texture, its input")
}
