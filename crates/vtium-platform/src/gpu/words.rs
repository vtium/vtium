//! What the GPU context says: the errors of EGL, of the render node and of
//! the context's textures, frames, shaders and draws, which the console
//! logs when the GPU path cannot start or draw.
//!
//! A function for a log line takes the log call last, as `out`, and hands
//! it the text: `words::name(.., crate::log_to::warn("vt"))` logs a line
//! under the target `vt`. The logger formats the text once, as a
//! `log::warn!` at the call site would, and no `String` is made for it.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.
//! - ADR-1514 D6: what moving the console's words may cost its binary.

use std::fmt;

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const TOO_MANY_QUADS: &str = "too many quads";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn draw_textures_textures_passes_gpu_units(
    textures: impl fmt::Display,
    texture_units: impl fmt::Display,
) -> String {
    format!("a draw of {textures} textures passes the GPU's {texture_units} units")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn texture_texture_no_3d_texture_context(texture: impl fmt::Display) -> String {
    format!("texture {texture} is not a 3D texture in this context")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn no_fence_fence_waits(fence: impl fmt::Display) -> String {
    format!("no fence {fence} waits")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn gpu_did_finish_frame_within_ms(ms: impl fmt::Display) -> String {
    format!("the GPU did not finish the frame within {ms} ms")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const GPU_RESET: &str = "the GPU was reset";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn read_x_pixels_given_bytes(
    width: impl fmt::Display,
    height: impl fmt::Display,
    out_len: impl fmt::Display,
) -> String {
    format!("a read of {width}x{height} pixels is given {out_len} bytes")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn texture_texture_context(texture: impl fmt::Display) -> String {
    format!("texture {texture} is not this context's")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn upload_rect_passes_x_texture(
    rect: impl fmt::Debug,
    width: impl fmt::Display,
    height: impl fmt::Display,
) -> String {
    format!("an upload to {rect:?} passes the {width}x{height} texture")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const UPLOAD_ROW_TOO_LONG: &str = "an upload's row is too long";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn stride_stride_bytes_holds_no_whole(
    stride: impl fmt::Display,
    row: impl fmt::Display,
) -> String {
    format!("the stride ({stride} bytes) is too small for a row of {row} bytes")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const TOO_MANY_ROWS: &str = "too many rows";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const UPLOAD_PAST_MEMORY: &str = "an upload past memory";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn upload_bytes_short_need_rectangle(
    pixels_len: impl fmt::Display,
    need: impl fmt::Display,
) -> String {
    format!("an upload of {pixels_len} bytes is short of the {need} its rectangle needs")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const STRIDE_PAST_GL_INTEGERS: &str = "a stride past GL's integers";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn n3d_texture_side_side_passes_256(side: impl fmt::Display) -> String {
    format!("a 3D texture {side} a side passes the 256 every context takes")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn n3d_texture_side_side_takes_need(
    side: impl fmt::Display,
    need: impl fmt::Display,
    texels_len: impl fmt::Display,
) -> String {
    format!("a 3D texture {side} a side takes {need} bytes, not {texels_len}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn what_framebuffer_incomplete_status_06x(
    what: impl fmt::Display,
    status: impl fmt::LowerHex,
) -> String {
    format!("{what}'s framebuffer is incomplete ({status:#06x})")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const UPRIGHT_FRAME: &str = "the upright frame";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const GL_LACKS_GL_OES_EGL_IMAGE: &str = "GL lacks GL_OES_EGL_image";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const IMPORTED_BUFFER: &str = "an imported buffer";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const BUFFER: &str = "a buffer";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn framebuffer_framebuffer_buffer_upright_fra(framebuffer: impl fmt::Display) -> String {
    format!("framebuffer {framebuffer} is a buffer's, not an upright frame's")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn framebuffer_framebuffer_no_buffer_context(framebuffer: impl fmt::Display) -> String {
    format!("framebuffer {framebuffer} does not belong to this context")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn label_shader_cannot_made_e(label: impl fmt::Display, e: impl fmt::Display) -> String {
    format!("the {label} shader cannot be made: {e}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn label_shader_does_compile(
    label: impl fmt::Display,
    get_shader_info_log: impl fmt::Display,
) -> String {
    format!("the {label} shader does not compile: {get_shader_info_log}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn program_does_link(log: impl fmt::Display) -> String {
    format!("the program does not link: {log}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn uniform_name_uniform_holds_nul(uniform: impl fmt::Debug) -> String {
    format!("the uniform name {uniform:?} contains a NUL byte")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn v_passes_gl_integers(v: impl fmt::Display) -> String {
    format!("{v} passes GL's integers")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn context_lost_reset_status_reset_06x(reset: impl fmt::LowerHex) -> String {
    format!("the context was lost (reset status {reset:#06x})")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn gl_error(e: impl fmt::LowerHex, others: impl fmt::Display) -> String {
    format!("GL error {e:#06x}{others}")
}

/// What the error of a GL call adds when GL reported more errors than the
/// first. The console logs it when the GPU path cannot start or draw.
pub const OTHERS: &str = " and others";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const GL_OBJECT_NAMED_0: &str = "a GL object named 0";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const GL_NO_GLGETSTRING: &str = "GL has no glGetString";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const GL_VERSION_CANNOT_READ: &str = "GL_VERSION cannot be read";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn renderer_lacks_highp_floats_integers_fragment(renderer: impl fmt::Display) -> String {
    format!("{renderer} lacks highp floats or integers in fragment shaders")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn gl_error_error_06x_making_draw(error: impl fmt::LowerHex) -> String {
    format!("GL error {error:#06x} making the draw's objects")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const TWO_SAMPLERS: &str = "two samplers";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const RAISED_TEST: &str = "raised by a test";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn binding_buffer_image_raised(detail: impl fmt::Display) -> String {
    format!("binding the buffer's image raised {detail}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn library_cannot_loaded_lacks_egl_1(
    library: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!("{library} cannot be loaded or lacks EGL 1.5: {e}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const LIBEGL_NO_GBM_PLATFORM_EGL_KHR: &str =
    "libEGL has no GBM platform (EGL_KHR_platform_gbm)";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn eglgetplatformdisplay_e(e: impl fmt::Display) -> String {
    format!("eglGetPlatformDisplay: {e}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const RENDER_NODE_GIVES_MESA_SOFTWARE_RENDERER: &str =
    "the render node gives Mesa's software renderer, not a GPU";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn libegl_lacks_needed_which_finds_mesa(needed: impl fmt::Display) -> String {
    format!("libEGL lacks {needed}, which finds Mesa's software device")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn eglinitialize_e(e: impl fmt::Display) -> String {
    format!("eglInitialize: {e}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn eglquerystring_e(e: impl fmt::Display) -> String {
    format!("eglQueryString: {e}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const EGL_DISPLAY_LACKS_EGL_KHR_SURFACELESS: &str =
    "the EGL display lacks EGL_KHR_surfaceless_context";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn eglbindapi_opengl_es_e(e: impl fmt::Display) -> String {
    format!("eglBindAPI(OpenGL ES): {e}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn eglmakecurrent_e(e: impl fmt::Display) -> String {
    format!("eglMakeCurrent: {e}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn egldestroysync_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("eglDestroySync: {e}"))
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const EGL_DISPLAY_LACKS_EGL_EXT_IMAGE: &str =
    "the EGL display lacks EGL_EXT_image_dma_buf_import";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn egl_display_cannot_import_buffer_modifier(modifier: impl fmt::LowerHex) -> String {
    format!("the EGL display cannot import a buffer of modifier {modifier:#x}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn eglcreateimage_egl_linux_dma_buf_ext(e: impl fmt::Display) -> String {
    format!("eglCreateImage(EGL_LINUX_DMA_BUF_EXT): {e}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn egldestroyimage_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("eglDestroyImage: {e}"))
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const EGL_NO_SOFTWARE_DEVICE_MESA_LLVMPIPE: &str = "EGL has no software device: Mesa's llvmpipe is not installed (Debian and Ubuntu: libgl1-mesa-dri and libegl-mesa0; Arch: mesa)";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn library_cannot_opened_e(library: impl fmt::Display, e: impl fmt::Display) -> String {
    format!("{library} cannot be opened: {e}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn library_lacks_e(
    library: impl fmt::Display,
    n: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!("{library} lacks {n}: {e}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const GBM_CREATE_DEVICE_FAILED_DEVICE: &str = "gbm_create_device failed on the device";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn buffer_count_planes(count: impl fmt::Display) -> String {
    format!("a buffer of {count} planes")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const LIBGBM_DESCRIBED_BUFFER_NO_DMA_BUF: &str = "libgbm described a buffer no dma-buf holds";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const RENDER_NODE: &str = "the render node";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const GBM_DEVICE: &str = "the GBM device";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const EGL_DISPLAY: &str = "the EGL display";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const EGL_DISPLAY_EXTENSIONS: &str = "the EGL display's extensions";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const GL_CONTEXT: &str = "the GL context";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub const HIGHP_FRAGMENT_SHADERS: &str = "highp in fragment shaders";

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn gpu_path_set_up_failed(
    f: &mut fmt::Formatter<'_>,
    step: impl fmt::Display,
    detail: impl fmt::Display,
) -> fmt::Result {
    write!(f, "the GPU path's set-up failed at {step}: {detail}")
}

/// An error of the GPU context, which the console logs when the GPU path
/// cannot start or draw.
pub fn no_render_node(card: impl fmt::Display) -> String {
    format!("{card} has no render node")
}

/// Why the GPU path draws without a shader in Ghostty's dialect: the EGL
/// display offers no desktop OpenGL context, `apis` the client APIs it
/// names or the error that refused the context. The note that puts the
/// display on the built-in vtlook carries it to the log.
pub fn egl_no_desktop_gl(apis: impl fmt::Display) -> String {
    format!(
        "the EGL display offers no desktop OpenGL context, which a shader in Ghostty's dialect needs ({apis})"
    )
}

/// Why the GPU path draws without a shader in Ghostty's dialect: the EGL
/// display lacks `extension`, which hands the frame between its two
/// contexts. The note that puts the display on the built-in vtlook carries
/// it to the log.
pub fn egl_lacks_handoff(extension: impl fmt::Display) -> String {
    format!(
        "the EGL display lacks {extension}, which hands the frame to a shader in Ghostty's dialect"
    )
}

/// An error of the desktop context's draw, which the console logs when the
/// GPU path cannot draw: EGL refused an image of a texture, `e` its error.
pub fn eglcreateimage_gl_texture_2d(e: impl fmt::Display) -> String {
    format!("eglCreateImage(EGL_GL_TEXTURE_2D): {e}")
}

/// Why the GPU path draws without a shader in Ghostty's dialect: the EGL
/// display is of version `major`.`minor`, older than the EGL 1.5 whose
/// fences, waits and images hand the frame to the desktop context. The
/// note that puts the display on the built-in vtlook carries it to the log.
pub fn egl_too_old_handoff(major: impl fmt::Display, minor: impl fmt::Display) -> String {
    format!(
        "the EGL display is version {major}.{minor}, and handing the frame to a shader in Ghostty's dialect needs EGL 1.5"
    )
}

/// Why the GPU path draws without a shader in Ghostty's dialect: the
/// desktop context's OpenGL, `version`, gives none of the GLSL versions a
/// Ghostty shader compiles in. The note that puts the display on the
/// built-in vtlook carries it to the log.
pub fn desktop_too_old(version: impl fmt::Display) -> String {
    format!(
        "the desktop OpenGL context is {version}, and a shader in Ghostty's dialect needs OpenGL 4.2, or 3.3 with GL_ARB_shading_language_420pack"
    )
}

/// Why the GPU path draws without a shader in Ghostty's dialect: the
/// desktop context cannot bind an EGL image to a texture. The note that
/// puts the display on the built-in vtlook carries it to the log.
pub const DESKTOP_LACKS_OES_EGL_IMAGE: &str =
    "the desktop OpenGL context lacks GL_OES_EGL_image, which hands it the frame";

/// Why a desktop draw or free is refused before it reaches GL: the
/// context has no desktop context, as when it could not be made. The GPU
/// path's error carries it.
pub const NO_DESKTOP_CONTEXT: &str = "this context has no desktop OpenGL context";

/// Why a desktop draw or free is refused before it reaches GL: `program`
/// is no program of the desktop context. The GPU path's error carries it.
pub fn program_program_desktop(program: impl fmt::Display) -> String {
    format!("program {program} does not belong to the desktop context")
}

/// Why a desktop draw is refused before it reaches GL: it would read the
/// texture it draws into. The GPU path's error carries it.
pub const DESKTOP_READS_ITS_OUTPUT: &str =
    "a draw in the desktop context reads the texture it draws into";

/// Why a desktop draw is refused before it reaches GL: `name` is given a
/// texture, and the draw reads one texture, its input. The GPU path's
/// error carries it.
pub fn desktop_value_texture(name: impl fmt::Display) -> String {
    format!("{name}: a draw in the desktop context reads one texture, its input")
}

/// Why a desktop draw is refused before it reaches GL: the value given
/// `name` is of another kind than the uniform the program reads. The GPU
/// path's error carries it.
pub fn desktop_value_kind(name: impl fmt::Display) -> String {
    format!("{name}: value type does not match the shader's uniform type")
}

/// An error of the desktop context's draw, which the console logs when the
/// GPU path cannot draw: binding an EGL image to the desktop context's
/// texture raised the GL error `e`.
pub fn desktop_image_bind(e: impl fmt::LowerHex) -> String {
    format!("binding an EGL image to the desktop context's texture raised GL error {e:#06x}")
}
