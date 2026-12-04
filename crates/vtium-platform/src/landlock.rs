//! The landlock ABI the running kernel supports, which decides whether the
//! kernel meets vtium's floor for the privilege split.
//!
//! vtium asks the kernel itself rather than reading the version that
//! `uname` gives. `landlock_create_ruleset` with no attributes, a size of 0
//! and the flag `LANDLOCK_CREATE_RULESET_VERSION` returns the highest ABI
//! the kernel supports. The call fails on a kernel older than landlock, on
//! one built without it, and on one that leaves landlock out of its active
//! security modules, so one call catches all three.
//!
//! References:
//! - ADR-1400 D4, "The kernel floor": the floor and how vtium tests it.

use std::io;

/// The oldest landlock ABI vtium's floor accepts: ABI 6, of Linux 6.12,
/// whose scopes keep a process's signals and abstract unix sockets inside
/// its own landlock domain.
pub const FLOOR_ABI: u32 = 6;

/// `LANDLOCK_CREATE_RULESET_VERSION`, from `linux/landlock.h`.
const CREATE_RULESET_VERSION: u32 = 1;

/// The highest landlock ABI the running kernel supports, or why the
/// kernel answered none.
pub fn abi() -> io::Result<u32> {
    #[expect(
        unsafe_code,
        reason = "landlock_create_ruleset(2) has no wrapper in rustix or libc"
    )]
    // SAFETY: the version query reads no attribute, so the null pointer
    // with a size of 0 is what the call's manual page asks for, and the
    // call touches no memory of the caller's.
    let answer = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            std::ptr::null::<libc::c_void>(),
            0usize,
            CREATE_RULESET_VERSION,
        )
    };
    if answer < 0 {
        return Err(io::Error::last_os_error());
    }
    u32::try_from(answer).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))
}

/// Whether the kernel's answer to [`abi`] meets vtium's floor.
pub fn at_floor(abi: &io::Result<u32>) -> bool {
    abi.as_ref().is_ok_and(|v| *v >= FLOOR_ABI)
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::{FLOOR_ABI, abi, at_floor};

    #[test]
    fn the_floor_is_abi_6_or_later_and_no_answer_is_below_it() {
        assert!(at_floor(&Ok(FLOOR_ABI)));
        assert!(at_floor(&Ok(FLOOR_ABI + 1)));
        assert!(!at_floor(&Ok(FLOOR_ABI - 1)));
        assert!(!at_floor(&Err(io::Error::from_raw_os_error(libc::ENOSYS))));
        assert!(!at_floor(&Err(io::Error::from_raw_os_error(
            libc::EOPNOTSUPP
        ))));
    }

    /// The kernel the tests run on answers with an ABI, or with the
    /// errors that mean it has no landlock: ENOSYS, or EOPNOTSUPP when
    /// landlock is not among its active security modules.
    #[test]
    fn the_running_kernel_answers_an_abi_or_why_it_has_none() {
        match abi() {
            Ok(v) => assert!(v >= 1, "ABI {v}"),
            Err(e) => assert!(
                matches!(e.raw_os_error(), Some(libc::ENOSYS | libc::EOPNOTSUPP)),
                "{e}"
            ),
        }
    }
}
