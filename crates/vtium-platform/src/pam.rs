//! A PAM session that vtium's root process opens on a VT for another
//! account, feature `pam`.
//!
//! Under the privilege split in seat mode under logind, the process that
//! draws runs as the account `vtium`, and logind lets only a session's own
//! account, or root, take control of a session's VT and devices. So the
//! root process opens a session for `vtium` on the VT through the PAM file
//! `vtium`, whose `pam_systemd` line registers it with logind as a
//! greeter's session, and starts the drawing process inside it with the
//! session's environment. A display manager opens its greeter's session
//! the same way.
//!
//! vtium is a PAM client here, never a PAM module: it calls libpam's
//! application interface, and the modules that the PAM file names run
//! inside it. The calls are systemd's for a unit's `PAMName=`, in the same
//! order: `pam_start`, `PAM_TTY` set to the VT's tty, each variable put
//! into PAM's environment, `pam_acct_mgmt`, `pam_setcred` to establish the
//! credentials, `pam_open_session`, and `pam_getenvlist`. A [`Session`]
//! closes in the reverse order, `pam_close_session`, `pam_setcred` to
//! delete the credentials and `pam_end`, when it is closed or dropped.
//! Every call passes `PAM_SILENT`, and the conversation refuses every
//! question, as systemd's does: nobody sits at the VT to answer one, and
//! the PAM file asks for no password.
//!
//! vtium links no PAM library. It opens `libpam.so.0` with libloading
//! when it opens a session and takes the calls it makes, so the build
//! needs no PAM headers, and a machine without libpam reports the step
//! that failed.
//!
//! References:
//! - ADR-1400 D4, "Seat mode under the split": the root process opens the
//!   drawing process's greeter session through the PAM file `vtium`.
//! - ADR-1400 D3, the note of 2026-11-11: the session's class `greeter`,
//!   which the PAM file sets.
//! - ADR-1400 D4, check 6: a greeter session of a system account may call
//!   `TakeControl`.

use std::ffi::{CStr, CString, OsStr, OsString, c_char, c_int, c_void};
use std::fmt;
use std::os::unix::ffi::OsStrExt;
use std::ptr::NonNull;

use libloading::Library;

use crate::words;

/// The library vtium opens.
const LIBRARY: &str = "libpam.so.0";

/// `PAM_SUCCESS`.
const SUCCESS: c_int = 0;
/// `PAM_CONV_ERR`: the conversation failed.
const CONV_ERR: c_int = 19;
/// `PAM_TTY`, the item that names the terminal.
const ITEM_TTY: c_int = 3;
/// `PAM_SILENT`: no module writes a message.
const SILENT: c_int = 0x8000;
/// `PAM_ESTABLISH_CRED`.
const ESTABLISH_CRED: c_int = 0x2;
/// `PAM_DELETE_CRED`.
const DELETE_CRED: c_int = 0x4;

/// `struct pam_conv`, which `pam_start` copies.
#[repr(C)]
struct Conversation {
    conv: unsafe extern "C" fn(c_int, *mut *const c_void, *mut *mut c_void, *mut c_void) -> c_int,
    appdata: *mut c_void,
}

/// The conversation: it answers no message, so a module that asks a
/// question fails, as it does under systemd's `PAMName=`.
extern "C" fn refuse(
    _count: c_int,
    _messages: *mut *const c_void,
    _responses: *mut *mut c_void,
    _appdata: *mut c_void,
) -> c_int {
    CONV_ERR
}

/// A step of opening or closing a session, each named after its PAM call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Opening `libpam.so.0` and taking its calls.
    Load,
    /// `pam_start`, or a name that holds a NUL before it.
    Start,
    /// `pam_set_item` with `PAM_TTY`.
    Tty,
    /// `pam_putenv`.
    Env,
    /// `pam_acct_mgmt`.
    Account,
    /// `pam_setcred` with `PAM_ESTABLISH_CRED`.
    Credentials,
    /// `pam_open_session`.
    Open,
    /// `pam_close_session`.
    Close,
}

impl Step {
    /// The PAM call the step makes, or the library it opens.
    fn call(self) -> &'static str {
        match self {
            Step::Load => LIBRARY,
            Step::Start => "pam_start",
            Step::Tty => "pam_set_item",
            Step::Env => "pam_putenv",
            Step::Account => "pam_acct_mgmt",
            Step::Credentials => "pam_setcred",
            Step::Open => "pam_open_session",
            Step::Close => "pam_close_session",
        }
    }
}

/// Why a session did not open or close: the step that failed and what
/// libpam, or the loader, said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub step: Step,
    pub detail: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.step {
            Step::Load => f.write_str(&words::pam_unloaded(LIBRARY, &self.detail)),
            step => f.write_str(&words::pam_failed(step.call(), &self.detail)),
        }
    }
}

impl std::error::Error for Error {}

/// The calls vtium makes, taken from the opened library, which the value
/// keeps open for as long as the pointers are used.
struct Api {
    start: unsafe extern "C" fn(
        *const c_char,
        *const c_char,
        *const Conversation,
        *mut *mut c_void,
    ) -> c_int,
    /// `pam_start_confdir`, which the tests call to read their own PAM
    /// files instead of `/etc/pam.d`.
    #[cfg(test)]
    start_confdir: unsafe extern "C" fn(
        *const c_char,
        *const c_char,
        *const Conversation,
        *const c_char,
        *mut *mut c_void,
    ) -> c_int,
    set_item: unsafe extern "C" fn(*mut c_void, c_int, *const c_void) -> c_int,
    putenv: unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int,
    getenvlist: unsafe extern "C" fn(*mut c_void) -> *mut *mut c_char,
    acct_mgmt: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
    setcred: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
    open_session: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
    close_session: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
    end: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
    strerror: unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char,
    /// Last, so the pointers above are never used past it.
    _library: Library,
}

impl Api {
    /// Opens libpam and takes each call, or says which is missing.
    fn load() -> Result<Api, Error> {
        let failed = |detail: String| Error {
            step: Step::Load,
            detail,
        };
        // SAFETY: libpam's constructors only set up its own state, and
        // every symbol below is declared with the signature
        // security/pam_appl.h gives it.
        #[expect(unsafe_code, reason = "opening libpam and taking its calls")]
        unsafe {
            let library = Library::new(LIBRARY).map_err(|e| failed(e.to_string()))?;
            macro_rules! call {
                ($name:literal) => {
                    *library
                        .get(concat!($name, "\0").as_bytes())
                        .map_err(|e| failed(e.to_string()))?
                };
            }
            Ok(Api {
                start: call!("pam_start"),
                #[cfg(test)]
                start_confdir: call!("pam_start_confdir"),
                set_item: call!("pam_set_item"),
                putenv: call!("pam_putenv"),
                getenvlist: call!("pam_getenvlist"),
                acct_mgmt: call!("pam_acct_mgmt"),
                setcred: call!("pam_setcred"),
                open_session: call!("pam_open_session"),
                close_session: call!("pam_close_session"),
                end: call!("pam_end"),
                strerror: call!("pam_strerror"),
                _library: library,
            })
        }
    }

    /// What libpam says of the answer `rc`.
    fn say(&self, handle: *mut c_void, rc: c_int) -> String {
        // SAFETY: pam_strerror returns a static string for any answer and
        // reads nothing through the handle, which may be null after a
        // failed pam_start.
        #[expect(unsafe_code, reason = "pam_strerror")]
        let text = unsafe { (self.strerror)(handle, rc) };
        let said = if text.is_null() {
            String::new()
        } else {
            // SAFETY: a non-null answer is a C string that lives as long
            // as the library.
            #[expect(unsafe_code, reason = "reading pam_strerror's C string")]
            unsafe { CStr::from_ptr(text) }
                .to_string_lossy()
                .into_owned()
        };
        words::pam_answer(rc, &said)
    }
}

/// An open PAM session. It closes when [`Session::close`] is called, or
/// when it is dropped.
pub struct Session {
    api: Api,
    handle: NonNull<c_void>,
    /// PAM's environment, read once the session opened.
    env: Vec<(OsString, OsString)>,
    /// Whether the session is still open.
    open: bool,
    /// The conversation `pam_start` was given, kept for the handle's life.
    _conversation: Box<Conversation>,
}

/// Opens a session of `user` through the PAM file `service` on VT `vt`,
/// whose tty `ttyN` becomes `PAM_TTY`, with each of `env` put into PAM's
/// environment first, as a display manager puts `XDG_SESSION_TYPE` there.
/// The calling process must be root. `pam_systemd` makes the calling
/// process the session's leader, and moves it into the session's scope.
pub fn open(service: &str, user: &str, vt: u32, env: &[(&str, &str)]) -> Result<Session, Error> {
    open_in(Files::System, service, user, vt, env)
}

/// Where libpam reads the PAM file.
enum Files {
    /// `/etc/pam.d`, through `pam_start`.
    System,
    /// A folder of a test's own, through `pam_start_confdir`.
    #[cfg(test)]
    Dir(CString),
}

/// [`open`], reading the PAM file from `files`.
fn open_in(
    files: Files,
    service: &str,
    user: &str,
    vt: u32,
    env: &[(&str, &str)],
) -> Result<Session, Error> {
    let nul = |name: &str| Error {
        step: Step::Start,
        detail: words::pam_nul(name),
    };
    let cservice = CString::new(service).map_err(|_| nul(service))?;
    let cuser = CString::new(user).map_err(|_| nul(user))?;
    let tty = CString::new(format!("tty{vt}")).map_err(|_| nul("tty"))?;
    let mut items = Vec::with_capacity(env.len());
    for (name, value) in env {
        let item = format!("{name}={value}");
        items.push(CString::new(item.as_str()).map_err(|_| nul(&item))?);
    }
    let api = Api::load()?;
    let conversation = Box::new(Conversation {
        conv: refuse,
        appdata: std::ptr::null_mut(),
    });
    let mut raw: *mut c_void = std::ptr::null_mut();
    // SAFETY: the strings live across the call, the conversation outlives
    // the handle in the session, and `raw` is a handle pointer to fill.
    #[expect(unsafe_code, reason = "pam_start")]
    let rc = unsafe {
        match &files {
            Files::System => {
                (api.start)(cservice.as_ptr(), cuser.as_ptr(), &*conversation, &mut raw)
            }
            #[cfg(test)]
            Files::Dir(dir) => (api.start_confdir)(
                cservice.as_ptr(),
                cuser.as_ptr(),
                &*conversation,
                dir.as_ptr(),
                &mut raw,
            ),
        }
    };
    let handle = match NonNull::new(raw) {
        Some(h) if rc == SUCCESS => h,
        _ => {
            return Err(Error {
                step: Step::Start,
                detail: api.say(raw, rc),
            });
        }
    };
    // From here the session owns the handle, so every early return ends it
    // through the drop, which closes only what opened.
    let mut session = Session {
        api,
        handle,
        env: Vec::new(),
        open: false,
        _conversation: conversation,
    };
    let h = handle.as_ptr();
    // SAFETY: the handle is open and the item is a C string, which PAM
    // copies.
    #[expect(unsafe_code, reason = "pam_set_item")]
    let rc = unsafe { (session.api.set_item)(h, ITEM_TTY, tty.as_ptr().cast()) };
    session.check(Step::Tty, rc)?;
    for item in &items {
        // SAFETY: the handle is open and the variable is a C string, which
        // PAM copies.
        #[expect(unsafe_code, reason = "pam_putenv")]
        let rc = unsafe { (session.api.putenv)(h, item.as_ptr()) };
        session.check(Step::Env, rc)?;
    }
    // SAFETY: the handle is open.
    #[expect(unsafe_code, reason = "pam_acct_mgmt")]
    let rc = unsafe { (session.api.acct_mgmt)(h, SILENT) };
    session.check(Step::Account, rc)?;
    // SAFETY: the handle is open.
    #[expect(unsafe_code, reason = "pam_setcred")]
    let rc = unsafe { (session.api.setcred)(h, ESTABLISH_CRED | SILENT) };
    session.check(Step::Credentials, rc)?;
    // SAFETY: the handle is open.
    #[expect(unsafe_code, reason = "pam_open_session")]
    let rc = unsafe { (session.api.open_session)(h, SILENT) };
    if let Err(e) = session.check(Step::Open, rc) {
        // SAFETY: the handle is open, and its credentials were established
        // above.
        #[expect(unsafe_code, reason = "pam_setcred")]
        unsafe {
            (session.api.setcred)(h, DELETE_CRED | SILENT)
        };
        return Err(e);
    }
    session.open = true;
    session.env = session.read_env();
    Ok(session)
}

impl Session {
    /// PAM's environment once the session opened, which carries
    /// `XDG_SESSION_ID` and `XDG_RUNTIME_DIR` from `pam_systemd`, for the
    /// process started in the session.
    pub fn env(&self) -> &[(OsString, OsString)] {
        &self.env
    }

    /// The logind session's id, `XDG_SESSION_ID` in PAM's environment.
    pub fn id(&self) -> Option<&str> {
        self.env
            .iter()
            .find(|(name, _)| name == "XDG_SESSION_ID")
            .and_then(|(_, value)| value.to_str())
    }

    /// Closes the session, deletes its credentials and ends PAM. The
    /// error names `pam_close_session` when the session did not close;
    /// the credentials are deleted and PAM ends either way.
    pub fn close(mut self) -> Result<(), Error> {
        self.finish()
    }

    /// `rc` as the result of `step`, with libpam's words for an error.
    fn check(&self, step: Step, rc: c_int) -> Result<(), Error> {
        if rc == SUCCESS {
            Ok(())
        } else {
            Err(Error {
                step,
                detail: self.api.say(self.handle.as_ptr(), rc),
            })
        }
    }

    /// `pam_getenvlist`'s list, each `NAME=VALUE` split at its first `=`.
    fn read_env(&self) -> Vec<(OsString, OsString)> {
        let mut out = Vec::new();
        // SAFETY: the handle is open. pam_getenvlist returns null or a
        // malloc'd array of malloc'd C strings ending in null, which the
        // caller frees: each string, then the array.
        #[expect(unsafe_code, reason = "pam_getenvlist and freeing its list")]
        unsafe {
            let list = (self.api.getenvlist)(self.handle.as_ptr());
            if list.is_null() {
                return out;
            }
            let mut p = list;
            while !(*p).is_null() {
                let entry = CStr::from_ptr(*p).to_bytes();
                if let Some(at) = entry.iter().position(|&b| b == b'=') {
                    let (name, value) = entry.split_at(at);
                    let value = value.get(1..).unwrap_or_default();
                    out.push((
                        OsStr::from_bytes(name).to_os_string(),
                        OsStr::from_bytes(value).to_os_string(),
                    ));
                }
                libc::free((*p).cast());
                p = p.add(1);
            }
            libc::free(list.cast());
        }
        out
    }

    /// Closes the session and deletes its credentials, once, while it is
    /// open.
    fn finish(&mut self) -> Result<(), Error> {
        if !self.open {
            return Ok(());
        }
        self.open = false;
        let h = self.handle.as_ptr();
        // SAFETY: the handle is open.
        #[expect(unsafe_code, reason = "pam_close_session")]
        let rc = unsafe { (self.api.close_session)(h, SILENT) };
        // SAFETY: the handle is open, and its credentials were established
        // when the session opened.
        #[expect(unsafe_code, reason = "pam_setcred")]
        unsafe {
            (self.api.setcred)(h, DELETE_CRED | SILENT)
        };
        self.check(Step::Close, rc)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.finish();
        // SAFETY: the handle came from pam_start, and nothing uses it
        // after pam_end.
        #[expect(unsafe_code, reason = "pam_end")]
        unsafe {
            (self.api.end)(self.handle.as_ptr(), SUCCESS)
        };
    }
}

#[cfg(test)]
mod tests;
