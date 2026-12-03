//! logind over the system bus, through sd-bus from libsystemd or libelogind
//! (feature `logind`, ADR-1400's L2 layer). The binding is the few calls
//! vtium makes; everything around them is Rust. The build script links the
//! library pkg-config finds first, libsystemd then libelogind: both export
//! these calls with the same signatures and `sd_bus_error`'s layout.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::io;
use std::ptr;

mod follow;
#[cfg(test)]
mod library;
mod localed;
pub mod scope;
mod words;

pub use follow::{LayoutFollow, SystemSignals};
pub(crate) use localed::layout;

/// sd-bus's error, as `sd-bus.h` lays it out.
#[repr(C)]
struct BusError {
    name: *const c_char,
    message: *const c_char,
    need_free: c_int,
}

#[expect(unsafe_code, reason = "sd-bus's C interface")]
unsafe extern "C" {
    fn sd_bus_open_system(bus: *mut *mut c_void) -> c_int;
    fn sd_bus_set_method_call_timeout(bus: *mut c_void, usec: u64) -> c_int;
    fn sd_bus_call_method(
        bus: *mut c_void,
        destination: *const c_char,
        path: *const c_char,
        interface: *const c_char,
        member: *const c_char,
        ret_error: *mut BusError,
        reply: *mut *mut c_void,
        types: *const c_char,
        ...
    ) -> c_int;
    fn sd_bus_error_free(e: *mut BusError);
    fn sd_bus_message_unref(m: *mut c_void) -> *mut c_void;
    fn sd_bus_flush_close_unref(bus: *mut c_void) -> *mut c_void;
}

/// Why logind did not take a request.
#[derive(Debug)]
pub enum Error {
    /// The system bus cannot be reached.
    NoBus(io::Error),
    /// The bus has no logind on it, and cannot start one.
    NotRunning(String),
    /// logind, or the bus on its behalf, refused: an inhibitor, polkit, a
    /// sleep state the machine lacks.
    Refused { name: String, message: String },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NoBus(e) => words::no_system_bus_e(f, e),
            Error::NotRunning(name) => words::logind_bus_name(f, name),
            Error::Refused { name, message } => write!(f, "{name}: {message}"),
        }
    }
}

/// How long the loop waits for logind's answer. sd-bus's default is 25 s;
/// logind answers a `Suspend` it takes at once, and queues the sleep.
pub const CALL_TIMEOUT_US: u64 = 2_000_000;

/// The bus errors that mean nothing owns, and nothing can start,
/// `org.freedesktop.login1`: no such name, or the bus or systemd failing
/// to start it, as on a host with logind masked.
const NOT_RUNNING: [&str; 3] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
    "org.freedesktop.DBus.Error.TimedOut",
];

/// The prefixes of the same: the bus's errors starting a service, and
/// systemd's errors starting its unit.
const NOT_RUNNING_PREFIXES: [&str; 2] = [
    "org.freedesktop.DBus.Error.Spawn.",
    "org.freedesktop.systemd1.",
];

/// The error a failed call gives, from the bus error's name and message.
fn classify(name: Option<String>, message: Option<String>, code: c_int) -> Error {
    let not_running =
        |n: &str| NOT_RUNNING.contains(&n) || NOT_RUNNING_PREFIXES.iter().any(|p| n.starts_with(p));
    match name {
        Some(name) if not_running(&name) => Error::NotRunning(name),
        Some(name) => Error::Refused {
            name,
            message: message.unwrap_or_default(),
        },
        None => Error::Refused {
            name: "errno".to_owned(),
            message: io::Error::from_raw_os_error(code.saturating_neg()).to_string(),
        },
    }
}

/// logind's `Suspend(false)`: suspend once the inhibitors that delay
/// sleep let go, without asking polkit interactively. It returns when
/// logind has taken the request, before the machine sleeps.
pub fn suspend() -> Result<(), Error> {
    let mut bus: *mut c_void = ptr::null_mut();
    #[expect(unsafe_code, reason = "sd-bus's C interface")]
    // SAFETY: `bus` is a valid out pointer; sd-bus sets it only on success.
    let opened = unsafe { sd_bus_open_system(&mut bus) };
    if opened < 0 {
        return Err(Error::NoBus(io::Error::from_raw_os_error(
            opened.saturating_neg(),
        )));
    }
    #[expect(unsafe_code, reason = "sd-bus's C interface")]
    // SAFETY: `bus` is the connection just opened.
    let timed = unsafe { sd_bus_set_method_call_timeout(bus, CALL_TIMEOUT_US) };
    if timed < 0 {
        words::cannot_bound_logind_answer(
            io::Error::from_raw_os_error(timed.saturating_neg()),
            crate::log_to::warn("power"),
        );
    }
    let mut error = BusError {
        name: ptr::null(),
        message: ptr::null(),
        need_free: 0,
    };
    let mut reply: *mut c_void = ptr::null_mut();
    #[expect(unsafe_code, reason = "sd-bus's C interface")]
    // SAFETY: `bus` is the open connection; every string is a NUL-ended
    // literal; `error` starts as SD_BUS_ERROR_NULL and `reply` as null, as
    // sd-bus requires of out parameters; the signature "b" takes one C
    // int, which the variadic argument is.
    let called = unsafe {
        sd_bus_call_method(
            bus,
            c"org.freedesktop.login1".as_ptr(),
            c"/org/freedesktop/login1".as_ptr(),
            c"org.freedesktop.login1.Manager".as_ptr(),
            c"Suspend".as_ptr(),
            &mut error,
            &mut reply,
            c"b".as_ptr(),
            0 as c_int,
        )
    };
    let text = |p: *const c_char| -> Option<String> {
        if p.is_null() {
            return None;
        }
        #[expect(unsafe_code, reason = "a string sd-bus owns")]
        // SAFETY: sd-bus sets the error's name and message to NUL-ended
        // strings or leaves them null, and they live until the error is
        // freed, below.
        let s = unsafe { CStr::from_ptr(p) };
        Some(s.to_string_lossy().into_owned())
    };
    let result = if called < 0 {
        Err(classify(text(error.name), text(error.message), called))
    } else {
        Ok(())
    };
    #[expect(unsafe_code, reason = "sd-bus's C interface")]
    // SAFETY: each is what sd-bus gave above, freed once: the error (a
    // no-op while it is null), the reply (null-tolerant) and the bus.
    unsafe {
        sd_bus_error_free(&mut error);
        sd_bus_message_unref(reply);
        sd_bus_flush_close_unref(bus);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_logind_on_the_bus_is_told_from_a_refusal() {
        // Nothing owns the name and nothing can start it: a host without
        // logind, or with it masked.
        for name in [
            "org.freedesktop.DBus.Error.ServiceUnknown",
            "org.freedesktop.DBus.Error.NameHasNoOwner",
            "org.freedesktop.DBus.Error.TimedOut",
            "org.freedesktop.DBus.Error.Spawn.ServiceNotFound",
            "org.freedesktop.DBus.Error.Spawn.ChildExited",
            "org.freedesktop.systemd1.UnitMasked",
            "org.freedesktop.systemd1.NoSuchUnit",
        ] {
            assert!(
                matches!(
                    classify(Some(name.to_owned()), None, -2),
                    Error::NotRunning(_)
                ),
                "{name}"
            );
        }
        // logind answered, or is too slow to: never worked around.
        for name in [
            "org.freedesktop.login1.BlockedByInhibitor",
            "org.freedesktop.DBus.Error.AccessDenied",
            "org.freedesktop.DBus.Error.InteractiveAuthorizationRequired",
            "org.freedesktop.DBus.Error.NoReply",
            "org.freedesktop.DBus.Error.Timeout",
        ] {
            assert!(matches!(
                classify(Some(name.to_owned()), Some("no".to_owned()), -1),
                Error::Refused { .. }
            ));
        }
        assert!(matches!(classify(None, None, -110), Error::Refused { .. }));
    }
}
