//! EGL: the display, the context and the import of a dma-buf as an EGL
//! image (ADR-1303 D7, D8, D9).
//!
//! vtium loads libEGL when a context is made, through khronos-egl's
//! `dynamic` feature, and needs EGL 1.5 for `eglGetPlatformDisplay` and
//! `eglCreateImage`. A head's context lives on a GBM device over its card's
//! render node, which needs no DRM master. A test's context lives on Mesa's
//! software device, llvmpipe, through the device platform: Mesa's
//! surfaceless platform picks the machine's GPU where it has one, so only
//! the software device draws the same pixels on every machine.
//!
//! The context is OpenGL ES 3.0 or later with no surface, current on the
//! thread that made it. It needs no config where the driver has
//! `EGL_KHR_no_config_context`, draws into imported buffers, and reports a
//! GPU reset where the driver offers that.

use std::cell::Cell;
use std::ffi::{CStr, c_char, c_void};
use std::os::fd::AsRawFd;
use std::rc::Rc;

use khronos_egl as egl;

use super::gbm::Gbm;
use super::{SetupError, Step};
use crate::display::{DmaBuf, MODIFIER_INVALID};
use crate::gpu::words;

type Instance = egl::DynamicInstance<egl::EGL1_5>;

/// The library vtium opens: the runtime's soname, never the unversioned
/// name a development package installs.
const LIBRARY: &str = "libEGL.so.1";

const PLATFORM_GBM_KHR: egl::Enum = 0x31D7;
const PLATFORM_DEVICE_EXT: egl::Enum = 0x313F;
const CONTEXT_MAJOR_VERSION: egl::Int = 0x3098;
const CONTEXT_MINOR_VERSION: egl::Int = 0x30FB;
const OPENGL_ES3_BIT: egl::Int = 0x40;
const CONTEXT_OPENGL_ROBUST_ACCESS_EXT: egl::Int = 0x30BF;
const CONTEXT_OPENGL_RESET_NOTIFICATION_STRATEGY_EXT: egl::Int = 0x3138;
const LOSE_CONTEXT_ON_RESET_EXT: egl::Int = 0x31BF;
/// `EGL_OPENGL_BIT`, a config that renders desktop OpenGL.
const OPENGL_BIT: egl::Int = 0x08;
const CONTEXT_OPENGL_PROFILE_MASK: egl::Int = 0x30FD;
const CONTEXT_OPENGL_CORE_PROFILE_BIT: egl::Int = 0x01;
/// `EGL_GL_TEXTURE_2D`, an image of a GL texture's level.
const GL_TEXTURE_2D: egl::Enum = 0x30B1;
const GL_TEXTURE_LEVEL: egl::Attrib = 0x30BC;
/// The extensions the handoff between the ES context and the desktop
/// context needs of the display: images of a GL texture, fences, and a wait
/// on a fence inside a context's commands.
const HANDOFF: [&str; 3] = [
    "EGL_KHR_gl_texture_2D_image",
    "EGL_KHR_fence_sync",
    "EGL_KHR_wait_sync",
];
/// `EGL_TRUE` as an attribute's value.
const ATTRIB_TRUE: egl::Int = 1;
const LINUX_DMA_BUF_EXT: egl::Enum = 0x3270;
/// `EGL_SYNC_FENCE`, as `eglCreateSync` takes its type.
const SYNC_FENCE: egl::Enum = 0x30F9;
const LINUX_DRM_FOURCC_EXT: egl::Attrib = 0x3271;
/// Each plane's descriptor, offset, pitch, and modifier's low and high
/// halves.
const PLANE_ATTRIBS: [[egl::Attrib; 5]; 4] = [
    [0x3272, 0x3273, 0x3274, 0x3443, 0x3444],
    [0x3275, 0x3276, 0x3277, 0x3445, 0x3446],
    [0x3278, 0x3279, 0x327A, 0x3447, 0x3448],
    [0x3440, 0x3441, 0x3442, 0x3449, 0x344A],
];
/// Most devices the software device is looked for among.
const DEVICES_MAX: usize = 32;

/// `EGL_DEVICE_EXT`, the display's device in `eglQueryDisplayAttribEXT`.
const DEVICE_EXT: egl::Int = 0x322C;
/// The extension a device of Mesa's software renderer names.
const SOFTWARE: &str = "EGL_MESA_device_software";

type QueryDevices = unsafe extern "system" fn(egl::Int, *mut *mut c_void, *mut egl::Int) -> u32;
type QueryDeviceString = unsafe extern "system" fn(*mut c_void, egl::Int) -> *const c_char;
type QueryDisplayAttrib = unsafe extern "system" fn(*mut c_void, egl::Int, *mut egl::Attrib) -> u32;

/// An EGL display with one context, current on the thread that made it.
pub(super) struct Egl {
    api: Instance,
    display: egl::Display,
    context: egl::Context,
    /// The display's extensions.
    extensions: String,
    /// The display's EGL version, major and minor.
    version: (egl::Int, egl::Int),
    /// How many fences it made and has not destroyed, shared so a test can
    /// read the count after the display is gone.
    syncs: Rc<Cell<usize>>,
    /// For each fence made since a test last read the list, whether the ES
    /// context was the current one: for the test that each fence goes into
    /// the commands of the context it is meant for.
    #[cfg(any(test, feature = "test-hooks"))]
    fenced: std::cell::RefCell<Vec<bool>>,
    /// Whether dropping it terminates the display. The software device's
    /// display is one for the whole process, which every software context
    /// shares, so it is never terminated.
    terminate: bool,
    /// The GBM device the display was made over, kept until the display is
    /// terminated.
    _gbm: Option<Gbm>,
}

fn setup(step: Step, detail: impl Into<String>) -> SetupError {
    SetupError {
        step,
        detail: detail.into(),
    }
}

/// Opens libEGL.
fn load() -> Result<Instance, SetupError> {
    // SAFETY: libEGL.so.1 is the Khronos ABI that khronos-egl declares, and
    // loading it runs only its own constructors.
    #[expect(unsafe_code, reason = "opening libEGL")]
    unsafe { Instance::load_required_from_filename(LIBRARY) }.map_err(|e| {
        setup(
            Step::EglDisplay,
            words::library_cannot_loaded_lacks_egl_1(LIBRARY, &e),
        )
    })
}

/// Whether `list`, EGL's space-separated extensions, names `name`.
fn names(list: &str, name: &str) -> bool {
    list.split_ascii_whitespace().any(|e| e == name)
}

/// The client extensions, which EGL reports with no display.
fn client_extensions(api: &Instance) -> String {
    api.query_string(None, egl::EXTENSIONS)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl Egl {
    /// A display over `gbm`, a GBM device on a render node, and its context.
    pub(super) fn on_gbm(gbm: Gbm) -> Result<Egl, SetupError> {
        let api = load()?;
        let client = client_extensions(&api);
        if !names(&client, "EGL_KHR_platform_gbm") && !names(&client, "EGL_MESA_platform_gbm") {
            return Err(setup(
                Step::EglDisplay,
                words::LIBEGL_NO_GBM_PLATFORM_EGL_KHR,
            ));
        }
        // SAFETY: the GBM platform takes a `struct gbm_device *`, which
        // `gbm` holds live until the display is terminated.
        #[expect(unsafe_code, reason = "eglGetPlatformDisplay over a live GBM device")]
        let display = unsafe {
            api.get_platform_display(PLATFORM_GBM_KHR, gbm.as_ptr(), &[egl::ATTRIB_NONE])
        }
        .map_err(|e| setup(Step::EglDisplay, words::eglgetplatformdisplay_e(e)))?;
        let egl = Egl::finish(api, display, true, Some(gbm))?;
        // Mesa's GBM falls back to its software renderer on a device whose
        // driver it lacks; drawing a head through it is no GPU path
        if egl.device_extensions().is_some_and(|e| names(&e, SOFTWARE)) {
            return Err(setup(
                Step::EglDisplay,
                words::RENDER_NODE_GIVES_MESA_SOFTWARE_RENDERER,
            ));
        }
        Ok(egl)
    }

    /// A display on Mesa's software device, llvmpipe, and its context.
    pub(super) fn software() -> Result<Egl, SetupError> {
        let api = load()?;
        let client = client_extensions(&api);
        // EGL_EXT_device_base holds the enumeration and the query
        let base = names(&client, "EGL_EXT_device_base");
        for needed in [
            "EGL_EXT_device_enumeration",
            "EGL_EXT_device_query",
            "EGL_EXT_platform_device",
        ] {
            let base_holds = base && needed != "EGL_EXT_platform_device";
            if !base_holds && !names(&client, needed) {
                return Err(setup(
                    Step::EglDisplay,
                    words::libegl_lacks_needed_which_finds_mesa(needed),
                ));
            }
        }
        let device = software_device(&api)?;
        // SAFETY: the device platform takes an `EGLDeviceEXT`, which
        // eglQueryDevicesEXT gave and which lives as long as libEGL.
        #[expect(unsafe_code, reason = "eglGetPlatformDisplay over an EGL device")]
        let display =
            unsafe { api.get_platform_display(PLATFORM_DEVICE_EXT, device, &[egl::ATTRIB_NONE]) }
                .map_err(|e| setup(Step::EglDisplay, words::eglgetplatformdisplay_e(e)))?;
        Egl::finish(api, display, false, None)
    }

    /// Initializes `display` and makes its context.
    fn finish(
        api: Instance,
        display: egl::Display,
        terminate: bool,
        gbm: Option<Gbm>,
    ) -> Result<Egl, SetupError> {
        let version = api
            .initialize(display)
            .map_err(|e| setup(Step::EglDisplay, words::eglinitialize_e(e)))?;
        match Egl::context(&api, display) {
            Ok((context, extensions)) => Ok(Egl {
                api,
                display,
                context,
                extensions,
                version,
                syncs: Rc::default(),
                #[cfg(any(test, feature = "test-hooks"))]
                fenced: std::cell::RefCell::default(),
                terminate,
                _gbm: gbm,
            }),
            Err(e) => {
                if terminate {
                    let _ = api.terminate(display);
                }
                Err(e)
            }
        }
    }

    /// Checks the display's extensions and makes its context, current on
    /// this thread.
    fn context(
        api: &Instance,
        display: egl::Display,
    ) -> Result<(egl::Context, String), SetupError> {
        let extensions = api
            .query_string(Some(display), egl::EXTENSIONS)
            .map(|s| s.to_string_lossy().into_owned())
            .map_err(|e| setup(Step::EglExtensions, words::eglquerystring_e(e)))?;
        if !names(&extensions, "EGL_KHR_surfaceless_context") {
            return Err(setup(
                Step::EglExtensions,
                words::EGL_DISPLAY_LACKS_EGL_KHR_SURFACELESS,
            ));
        }
        api.bind_api(egl::OPENGL_ES_API)
            .map_err(|e| setup(Step::Context, words::eglbindapi_opengl_es_e(e)))?;
        let config = if names(&extensions, "EGL_KHR_no_config_context") {
            // SAFETY: EGL_NO_CONFIG_KHR, the null config, is what
            // EGL_KHR_no_config_context asks for.
            #[expect(unsafe_code, reason = "EGL_NO_CONFIG_KHR")]
            unsafe {
                egl::Config::from_ptr(std::ptr::null_mut())
            }
        } else {
            api.choose_first_config(display, &[egl::RENDERABLE_TYPE, OPENGL_ES3_BIT, egl::NONE])
                .ok()
                .flatten()
                .ok_or_else(|| setup(Step::Context, "no EGL config renders OpenGL ES 3"))? // not on screen: the prefix of GL's version string, which vtium reads
        };
        let version = [CONTEXT_MAJOR_VERSION, 3, CONTEXT_MINOR_VERSION, 0];
        let robust = [
            CONTEXT_OPENGL_ROBUST_ACCESS_EXT,
            ATTRIB_TRUE,
            CONTEXT_OPENGL_RESET_NOTIFICATION_STRATEGY_EXT,
            LOSE_CONTEXT_ON_RESET_EXT,
        ];
        let plain: Vec<egl::Int> = version.iter().copied().chain([egl::NONE]).collect();
        let context = if names(&extensions, "EGL_EXT_create_context_robustness") {
            let with: Vec<egl::Int> = version
                .iter()
                .chain(&robust)
                .copied()
                .chain([egl::NONE])
                .collect();
            api.create_context(display, config, None, &with)
                .or_else(|_| api.create_context(display, config, None, &plain))
        } else {
            api.create_context(display, config, None, &plain)
        }
        .map_err(|e| {
            setup(
                Step::Context,
                format!("eglCreateContext(OpenGL ES 3.0): {e}"), // not on screen: the prefix of GL's version string, which vtium reads
            )
        })?;
        if let Err(e) = api.make_current(display, None, None, Some(context)) {
            let _ = api.destroy_context(display, context);
            return Err(setup(Step::Context, words::eglmakecurrent_e(e)));
        }
        Ok((context, extensions))
    }

    /// The extensions of the display's EGL device, where EGL reports its
    /// device: the client extensions name `EGL_EXT_device_query`, or
    /// `EGL_EXT_device_base`, which includes it.
    fn device_extensions(&self) -> Option<String> {
        let client = client_extensions(&self.api);
        if !names(&client, "EGL_EXT_device_query") && !names(&client, "EGL_EXT_device_base") {
            return None;
        }
        let attrib = self.api.get_proc_address("eglQueryDisplayAttribEXT")?;
        let string = self.api.get_proc_address("eglQueryDeviceStringEXT")?;
        // SAFETY: both pointers are the functions of their names, which
        // EGL_EXT_device_query declares with these signatures; the first
        // writes one attribute into `device`, and the second returns a
        // string EGL owns, or null.
        #[expect(unsafe_code, reason = "EGL's device query, loaded by name")]
        unsafe {
            let attrib = std::mem::transmute::<extern "system" fn(), QueryDisplayAttrib>(attrib);
            let string = std::mem::transmute::<extern "system" fn(), QueryDeviceString>(string);
            let mut device: egl::Attrib = 0;
            if attrib(self.display.as_ptr(), DEVICE_EXT, &mut device) != egl::TRUE {
                return None;
            }
            let list = string(
                std::ptr::with_exposed_provenance_mut(device),
                egl::EXTENSIONS,
            );
            (!list.is_null()).then(|| CStr::from_ptr(list).to_string_lossy().into_owned())
        }
    }

    /// Whether the display has the extension `name`.
    pub(super) fn has(&self, name: &str) -> bool {
        names(&self.extensions, name)
    }

    /// Makes the context current on this thread where it is not, so a call
    /// never reaches another context the thread made current since.
    pub(super) fn current(&self) -> Result<(), String> {
        self.make_current(self.context)
    }

    /// Makes `context`, the display's ES context or its desktop context,
    /// current on this thread where it is not. EGL counts OpenGL and
    /// OpenGL ES as one API here, so one of the two is current at a time.
    pub(super) fn make_current(&self, context: egl::Context) -> Result<(), String> {
        if self.api.get_current_context() == Some(context) {
            return Ok(());
        }
        self.api
            .make_current(self.display, None, None, Some(context))
            .map_err(words::eglmakecurrent_e)
    }

    /// A second context on the display, of desktop OpenGL 3.3 core or
    /// later, which shares nothing with the ES context: the two exchange
    /// textures only as EGL images. It runs shaders a person wrote, so it
    /// asks for robust access, where a read out of range gives 0, and to be
    /// lost on a GPU reset, as the ES context does; a driver that refuses
    /// those gets a context without them. Refused where the display offers
    /// no desktop OpenGL, is older than EGL 1.5, whose core holds the
    /// handoff's fence, wait and image calls, or lacks an extension the
    /// handoff needs.
    ///
    /// It binds the thread to desktop OpenGL to make the context, and binds
    /// it to OpenGL ES again before it returns. Where that second bind
    /// fails, the thread stays bound to desktop OpenGL, and the call is
    /// refused: with the error that refused the context where none was
    /// made, and otherwise with the bind's error, once it has destroyed the
    /// context it made.
    ///
    /// References:
    /// - ADR-1304 D20, "the handoff between the two contexts": the extensions it needs, and a GPU that lacks one counts as one that offers OpenGL ES alone.
    pub(super) fn desktop(&self) -> Result<egl::Context, String> {
        let apis = self
            .api
            .query_string(Some(self.display), egl::CLIENT_APIS)
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !names(&apis, "OpenGL") {
            return Err(words::egl_no_desktop_gl(&apis));
        }
        if self.version < (1, 5) {
            let (major, minor) = self.version;
            return Err(words::egl_too_old_handoff(major, minor));
        }
        if let Some(missing) = HANDOFF.iter().find(|e| !self.has(e)) {
            return Err(words::egl_lacks_handoff(missing));
        }
        let config = if self.has("EGL_KHR_no_config_context") {
            // SAFETY: EGL_NO_CONFIG_KHR, the null config, is what
            // EGL_KHR_no_config_context asks for.
            #[expect(unsafe_code, reason = "EGL_NO_CONFIG_KHR")]
            unsafe {
                egl::Config::from_ptr(std::ptr::null_mut())
            }
        } else {
            self.api
                .choose_first_config(self.display, &[egl::RENDERABLE_TYPE, OPENGL_BIT, egl::NONE])
                .ok()
                .flatten()
                .ok_or_else(|| words::egl_no_desktop_gl(&apis))?
        };
        self.api
            .bind_api(egl::OPENGL_API)
            .map_err(words::egl_no_desktop_gl)?;
        // EGL 1.5's own attributes: EGL_EXT_create_context_robustness's
        // apply to an OpenGL ES context alone
        let version = [
            CONTEXT_MAJOR_VERSION,
            3,
            CONTEXT_MINOR_VERSION,
            3,
            CONTEXT_OPENGL_PROFILE_MASK,
            CONTEXT_OPENGL_CORE_PROFILE_BIT,
        ];
        let robust = [
            egl::CONTEXT_OPENGL_ROBUST_ACCESS,
            ATTRIB_TRUE,
            egl::CONTEXT_OPENGL_RESET_NOTIFICATION_STRATEGY,
            egl::LOSE_CONTEXT_ON_RESET,
        ];
        let with: Vec<egl::Int> = version
            .iter()
            .chain(&robust)
            .copied()
            .chain([egl::NONE])
            .collect();
        let plain: Vec<egl::Int> = version.iter().copied().chain([egl::NONE]).collect();
        let made = self
            .api
            .create_context(self.display, config, None, &with)
            .or_else(|_| self.api.create_context(self.display, config, None, &plain));
        let es = self.api.bind_api(egl::OPENGL_ES_API);
        let context = made.map_err(words::egl_no_desktop_gl)?;
        if let Err(e) = es {
            self.destroy_context(context);
            return Err(words::eglbindapi_opengl_es_e(e));
        }
        Ok(context)
    }

    /// Destroys `context`, a desktop context [`Egl::desktop`] made,
    /// releasing it first where it is current; the ES context's next call
    /// makes that one current again.
    pub(super) fn destroy_context(&self, context: egl::Context) {
        if self.api.get_current_context() == Some(context) {
            let _ = self.api.make_current(self.display, None, None, None);
        }
        let _ = self.api.destroy_context(self.display, context);
    }

    /// An EGL image of level 0 of `texture`, a 2D texture of the ES
    /// context, which the desktop context then reads or draws into. It is
    /// made while the ES context is current: NVIDIA refuses an image of a
    /// texture whose context is not.
    ///
    /// References:
    /// - ADR-1304 D20, "the handoff between the two contexts": each image made while the ES context is current.
    pub(super) fn texture_image(&self, texture: u32) -> Result<egl::Image, String> {
        self.current()?;
        let buffer = usize::try_from(texture).map_err(|e| e.to_string())?;
        // SAFETY: EGL_GL_TEXTURE_2D takes the texture's name in place of a
        // client buffer, a number EGL never reads as a pointer; the texture
        // is the ES context's, which is current.
        #[expect(unsafe_code, reason = "a GL texture's name as EGL's client buffer")]
        let client =
            unsafe { egl::ClientBuffer::from_ptr(std::ptr::without_provenance_mut(buffer)) };
        self.api
            .create_image(
                self.display,
                self.context,
                GL_TEXTURE_2D,
                client,
                &[GL_TEXTURE_LEVEL, 0, egl::ATTRIB_NONE],
            )
            .map_err(words::eglcreateimage_gl_texture_2d)
    }

    /// Makes the current context's next commands wait, on the GPU, until it
    /// passes `sync`, a fence another context of the display made, and
    /// destroys the fence. The CPU does not wait.
    pub(super) fn wait_on(&self, sync: egl::Sync) -> Result<(), egl::Error> {
        let waited = self.api.wait_sync(self.display, sync, 0);
        self.destroy_sync(sync);
        waited
    }

    /// Whether the display makes fence syncs through EGL 1.5's
    /// `eglCreateSync`: an EGL 1.5 display that names
    /// `EGL_KHR_fence_sync`, whose fences a GL context also needs
    /// `GL_OES_EGL_sync` for.
    pub(super) fn fence_syncs(&self) -> bool {
        self.version >= (1, 5) && self.has("EGL_KHR_fence_sync")
    }

    /// A fence after the commands the current context has queued:
    /// `eglCreateSync` with `EGL_SYNC_FENCE`. Making it promises no flush;
    /// the wait flushes ([`Egl::wait`]).
    pub(super) fn fence(&self) -> Result<egl::Sync, egl::Error> {
        // SAFETY: the display is this one's, initialized, and the attribute
        // list is empty and ends with EGL_NONE, as khronos-egl checks.
        #[expect(unsafe_code, reason = "eglCreateSync")]
        let made = unsafe {
            self.api
                .create_sync(self.display, SYNC_FENCE, &[egl::ATTRIB_NONE])
        };
        if made.is_ok() {
            self.syncs.set(self.syncs.get().saturating_add(1));
            #[cfg(any(test, feature = "test-hooks"))]
            self.fenced
                .borrow_mut()
                .push(self.api.get_current_context() == Some(self.context));
        }
        made
    }

    /// Waits at most `timeout_ns` nanoseconds for the GPU to pass `sync`,
    /// flushing the current context's commands first
    /// (`EGL_SYNC_FLUSH_COMMANDS_BIT`), and destroys it either way. Gives
    /// whether the fence was signalled: false when the wait timed out.
    pub(super) fn wait(&self, sync: egl::Sync, timeout_ns: u64) -> Result<bool, egl::Error> {
        // SAFETY: `sync` is a fence this display made, not yet destroyed:
        // the context keeps each fence once, and gives it here once.
        #[expect(unsafe_code, reason = "eglClientWaitSync on a fence of this display")]
        let waited = unsafe {
            self.api
                .client_wait_sync(self.display, sync, egl::SYNC_FLUSH_COMMANDS_BIT, timeout_ns)
        };
        self.destroy_sync(sync);
        waited.map(|status| status != egl::TIMEOUT_EXPIRED)
    }

    /// Whether the GPU has passed `sync`, asked without waiting and
    /// without flushing the current context's commands; the fence is
    /// kept. For the test of a context's finish.
    #[cfg(any(test, feature = "test-hooks"))]
    pub(super) fn passed(&self, sync: egl::Sync) -> Result<bool, egl::Error> {
        // SAFETY: `sync` is a fence this display made, not yet destroyed:
        // the context keeps each fence until its wait.
        #[expect(unsafe_code, reason = "eglClientWaitSync on a fence of this display")]
        let waited = unsafe { self.api.client_wait_sync(self.display, sync, 0, 0) };
        waited.map(|status| status != egl::TIMEOUT_EXPIRED)
    }

    /// Destroys `sync`, a fence this display made, waited on or not. EGL
    /// defers the destruction of a fence not yet signalled.
    pub(super) fn destroy_sync(&self, sync: egl::Sync) {
        self.syncs.set(self.syncs.get().saturating_sub(1));
        // SAFETY: as in `wait`: a fence of this display, destroyed once.
        #[expect(unsafe_code, reason = "eglDestroySync on a fence of this display")]
        if let Err(e) = unsafe { self.api.destroy_sync(self.display, sync) } {
            words::egldestroysync_e(e, crate::log_to::warn(module_path!()));
        }
    }

    /// The count of fences made and not destroyed, which outlives the
    /// display.
    #[cfg(any(test, feature = "test-hooks"))]
    pub(super) fn syncs(&self) -> Rc<Cell<usize>> {
        Rc::clone(&self.syncs)
    }

    /// Makes the display count as one of EGL `version`: for the test of a
    /// display older than the desktop context needs.
    #[cfg(test)]
    pub(super) fn pretend_version(&mut self, version: (egl::Int, egl::Int)) {
        self.version = version;
    }

    /// For each fence made since the last call, whether the ES context was
    /// current when it was made; the list starts again empty.
    #[cfg(any(test, feature = "test-hooks"))]
    pub(super) fn fenced(&self) -> Vec<bool> {
        self.fenced.take()
    }

    /// A GL or EGL function by name.
    pub(super) fn proc_address(&self, name: &str) -> Option<extern "system" fn()> {
        self.api.get_proc_address(name)
    }

    /// Imports `buffer` as an EGL image.
    pub(super) fn import(&self, buffer: &DmaBuf) -> Result<egl::Image, String> {
        if !self.has("EGL_EXT_image_dma_buf_import") {
            return Err(words::EGL_DISPLAY_LACKS_EGL_EXT_IMAGE.to_owned());
        }
        let modifier = buffer.modifier();
        let explicit = modifier != MODIFIER_INVALID;
        if explicit && !self.has("EGL_EXT_image_dma_buf_import_modifiers") {
            return Err(words::egl_display_cannot_import_buffer_modifier(modifier));
        }
        let attrib = |v: u32| egl::Attrib::try_from(v).map_err(|e| e.to_string());
        let (width, height) = buffer.size();
        let mut attribs = vec![
            egl::Attrib::try_from(egl::WIDTH).map_err(|e| e.to_string())?,
            attrib(width)?,
            egl::Attrib::try_from(egl::HEIGHT).map_err(|e| e.to_string())?,
            attrib(height)?,
            LINUX_DRM_FOURCC_EXT,
            attrib(buffer.format())?,
        ];
        let lo = attrib(u32::try_from(modifier & 0xffff_ffff).unwrap_or(0))?;
        let hi = attrib(u32::try_from(modifier >> 32).unwrap_or(0))?;
        for ((fd, offset, stride), names) in buffer.planes().zip(PLANE_ATTRIBS) {
            let [fd_name, offset_name, pitch_name, lo_name, hi_name] = names;
            let fd = egl::Attrib::try_from(fd.as_raw_fd()).map_err(|e| e.to_string())?;
            attribs.extend([
                fd_name,
                fd,
                offset_name,
                attrib(offset)?,
                pitch_name,
                attrib(stride)?,
            ]);
            if explicit {
                attribs.extend([lo_name, lo, hi_name, hi]);
            }
        }
        attribs.push(egl::ATTRIB_NONE);
        // SAFETY: EGL_LINUX_DMA_BUF_EXT takes no context and no client
        // buffer, and the descriptors the list names stay open through the
        // call; EGL takes no ownership of them.
        #[expect(unsafe_code, reason = "EGL_NO_CONTEXT and a null client buffer")]
        let (no_context, no_buffer) = unsafe {
            (
                egl::Context::from_ptr(egl::NO_CONTEXT),
                egl::ClientBuffer::from_ptr(std::ptr::null_mut()),
            )
        };
        self.api
            .create_image(
                self.display,
                no_context,
                LINUX_DMA_BUF_EXT,
                no_buffer,
                &attribs,
            )
            .map_err(words::eglcreateimage_egl_linux_dma_buf_ext)
    }

    /// Destroys an image [`Egl::import`] or [`Egl::texture_image`] made.
    pub(super) fn destroy_image(&self, image: egl::Image) {
        if let Err(e) = self.api.destroy_image(self.display, image) {
            words::egldestroyimage_e(e, crate::log_to::warn(module_path!()));
        }
    }
}

impl Drop for Egl {
    fn drop(&mut self) {
        let _ = self.api.make_current(self.display, None, None, None);
        let _ = self.api.destroy_context(self.display, self.context);
        if self.terminate {
            let _ = self.api.terminate(self.display);
        }
    }
}

/// Mesa's software device: the EGL device whose extensions name
/// `EGL_MESA_device_software`.
fn software_device(api: &Instance) -> Result<*mut c_void, SetupError> {
    let missing = || {
        setup(
            Step::EglDisplay,
            words::EGL_NO_SOFTWARE_DEVICE_MESA_LLVMPIPE,
        )
    };
    let (Some(query), Some(string)) = (
        api.get_proc_address("eglQueryDevicesEXT"),
        api.get_proc_address("eglQueryDeviceStringEXT"),
    ) else {
        return Err(missing());
    };
    // SAFETY: both pointers are the functions of their names, which
    // EGL_EXT_device_enumeration and EGL_EXT_device_query declare with
    // these signatures. eglQueryDevicesEXT writes at most `DEVICES_MAX`
    // devices into a list that long, and eglQueryDeviceStringEXT returns a
    // string EGL owns, or null.
    #[expect(unsafe_code, reason = "EGL's device enumeration, loaded by name")]
    unsafe {
        let query: QueryDevices = std::mem::transmute::<extern "system" fn(), QueryDevices>(query);
        let string: QueryDeviceString =
            std::mem::transmute::<extern "system" fn(), QueryDeviceString>(string);
        let mut devices = [std::ptr::null_mut(); DEVICES_MAX];
        let mut count: egl::Int = 0;
        let max = egl::Int::try_from(DEVICES_MAX).unwrap_or(0);
        if query(max, devices.as_mut_ptr(), &mut count) != egl::TRUE {
            return Err(missing());
        }
        let count = usize::try_from(count).unwrap_or(0).min(DEVICES_MAX);
        for &device in devices.iter().take(count) {
            let extensions = string(device, egl::EXTENSIONS);
            if !extensions.is_null()
                && names(&CStr::from_ptr(extensions).to_string_lossy(), SOFTWARE)
            {
                return Ok(device);
            }
        }
    }
    Err(missing())
}
