//! The words of the files at the crate's root that a person reads: the
//! errors of the PAM session that vtium's root process opens (`pam`),
//! which vtium logs when the session cannot open or close.

use std::ffi::c_int;

/// A PAM call that failed, with what libpam said: the error of a session
/// that did not open or close.
pub fn pam_failed(call: &str, why: &str) -> String {
    format!("PAM's {call} failed: {why}")
}

/// libpam itself could not be opened or lacks a call vtium makes.
pub fn pam_unloaded(library: &str, why: &str) -> String {
    format!("{library} cannot be used: {why}")
}

/// libpam's own words for an answer that is not success, with the
/// answer's number, which security/_pam_types.h names.
pub fn pam_answer(code: c_int, said: &str) -> String {
    format!("{said} (PAM answer {code})")
}

/// A name or variable that holds a NUL byte, which no PAM call can take.
pub fn pam_nul(name: &str) -> String {
    format!("{name:?} holds a NUL byte, which PAM cannot take")
}
