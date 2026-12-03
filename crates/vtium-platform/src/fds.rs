//! Descriptors kept from a child: every descriptor above stdio marked
//! close-on-exec, so a program started afterwards holds only what its
//! spawn hands it. Rust opens its own descriptors close-on-exec; the ones
//! the process inherited may lack the flag.
//!
//! With `split`, it also keeps descriptors from vtium's root process:
//! [`refuse_descriptors`] has the kernel refuse every descriptor sent to
//! the root process's end of its socket with the drawing process.

use crate::words;
use std::io;
#[cfg(feature = "split")]
use std::os::fd::{AsRawFd, BorrowedFd};
use std::os::fd::{FromRawFd, OwnedFd, RawFd};
use std::sync::atomic::{AtomicBool, Ordering};

/// Marks every descriptor from 3 up close-on-exec, those the process
/// inherited included. It goes through `close_range(2)` with
/// `CLOSE_RANGE_CLOEXEC`, or, on a kernel without that flag (before
/// Linux 5.11) or a filter that refuses the call, through each descriptor
/// `/proc/self/fd` lists. The descriptors stay open and usable here.
pub fn cloexec_above_stdio() -> io::Result<()> {
    cloexec_after(|| close_range_cloexec(3))
}

/// The first descriptor a service manager passes, `SD_LISTEN_FDS_START`
/// (sd_listen_fds(3)).
const LISTEN_FDS_START: RawFd = 3;

/// Whether [`take_passed`] has run in this process.
static TAKEN: AtomicBool = AtomicBool::new(false);

/// Takes ownership of the `count` descriptors a service manager passed
/// the process from descriptor 3 up, as systemd passes the descriptors of
/// a service's file-descriptor store when it starts the service again
/// (sd_listen_fds(3), ADR-1401 D13). Each is marked close-on-exec, so no
/// child inherits it. It runs once in a process: a second call fails,
/// and so does a call for a descriptor that is not open, which takes
/// none.
pub fn take_passed(count: usize) -> io::Result<Vec<OwnedFd>> {
    if TAKEN.swap(true, Ordering::SeqCst) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            words::PASSED_DESCRIPTORS_WERE_ALREADY_TAKEN,
        ));
    }
    #[expect(
        unsafe_code,
        reason = "taking ownership of the descriptors the process inherited"
    )]
    // SAFETY: the service manager passed the descriptors from 3 up, so
    // nothing in this process opened them or owns them, and TAKEN makes
    // this the only call that takes them.
    unsafe {
        take_from(LISTEN_FDS_START, count)
    }
}

/// Takes ownership of the `count` descriptors from `first` up, each marked
/// close-on-exec, once each is shown open; takes none when one is not.
///
/// # Safety
///
/// Nothing else in the process owns or will close any open descriptor in
/// the range.
#[expect(
    unsafe_code,
    reason = "taking ownership of descriptors no Rust value owns"
)]
unsafe fn take_from(first: RawFd, count: usize) -> io::Result<Vec<OwnedFd>> {
    let last = RawFd::try_from(count)
        .ok()
        .and_then(|n| first.checked_add(n))
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    let fds: Vec<RawFd> = (first..last).collect();
    for &fd in &fds {
        // SAFETY: F_SETFD sets the descriptor's flags, of which
        // FD_CLOEXEC is the only one, and touches no memory; a number that
        // is not open gives EBADF.
        let done = unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
        if done != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(fds
        .into_iter()
        // SAFETY: each descriptor is open, as its fcntl above showed, and
        // the caller promises that nothing else owns it.
        .map(|fd| unsafe { OwnedFd::from_raw_fd(fd) })
        .collect())
}

/// [`cloexec_above_stdio`] before a child is started, its error naming
/// the marking, so a spawn that fails on it says so.
pub(crate) fn cloexec_before_spawn() -> io::Result<()> {
    // In the unit tests, a test that starts a child marks every descriptor
    // here, so it waits while this file's tests check that a descriptor
    // they opened is still unmarked.
    #[cfg(test)]
    let _one = tests::one_at_a_time();
    cloexec_above_stdio().map_err(named)
}

fn named(e: io::Error) -> io::Error {
    io::Error::new(
        e.kind(),
        words::cannot_mark_inherited_descriptors_close_exec(&e),
    )
}

/// `first`, or where it fails, the walk of `/proc/self/fd`.
fn cloexec_after(first: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    first().or_else(|_| cloexec_listed())
}

/// Marks every descriptor from `first` up close-on-exec through
/// `close_range(2)` with `CLOSE_RANGE_CLOEXEC`. A kernel before Linux 5.11
/// refuses the flag. It makes one raw system call and allocates nothing,
/// so it may run between fork and exec.
pub(crate) fn close_range_cloexec(first: libc::c_uint) -> io::Result<()> {
    #[expect(unsafe_code, reason = "close_range(2), which rustix does not wrap")]
    // SAFETY: with CLOSE_RANGE_CLOEXEC, close_range closes nothing and
    // reads or writes no memory of the process: it sets the close-on-exec
    // flag on each open descriptor in the range, which changes only what
    // a later exec keeps.
    let done = unsafe {
        libc::syscall(
            libc::SYS_close_range,
            first,
            libc::c_uint::MAX,
            libc::CLOSE_RANGE_CLOEXEC,
        )
    };
    if done == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn cloexec_listed() -> io::Result<()> {
    // listed first, so the directory's own descriptor is closed before
    // any flag is set
    let listed: Vec<RawFd> = std::fs::read_dir("/proc/self/fd")?
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse().ok())
        .filter(|&fd| fd > 2)
        .collect();
    for fd in listed {
        #[expect(
            unsafe_code,
            reason = "fcntl(2) on a descriptor this code does not own"
        )]
        // SAFETY: F_SETFD sets the descriptor's flags, of which
        // FD_CLOEXEC is the only one, and touches no memory. A descriptor
        // closed since it was listed, the directory's own among them,
        // gives EBADF; one reopened under the same number by another
        // thread is only marked close-on-exec.
        let done = unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
        if done != 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::EBADF) {
                return Err(error);
            }
        }
    }
    Ok(())
}

/// `SO_PASSRIGHTS`, which neither rustix nor the libc crate names yet. Its
/// number is the kernel's generic one, apart from SPARC's. Other
/// architectures whose number differs go without it, as an older kernel
/// does.
#[cfg(all(feature = "split", any(target_arch = "sparc", target_arch = "sparc64")))]
const SO_PASSRIGHTS: Option<libc::c_int> = Some(0x5c);
#[cfg(all(
    feature = "split",
    any(
        target_arch = "x86",
        target_arch = "x86_64",
        target_arch = "arm",
        target_arch = "aarch64",
        target_arch = "riscv32",
        target_arch = "riscv64",
        target_arch = "loongarch64",
        target_arch = "powerpc",
        target_arch = "powerpc64",
        target_arch = "s390x"
    )
))]
const SO_PASSRIGHTS: Option<libc::c_int> = Some(83);
#[cfg(all(
    feature = "split",
    not(any(
        target_arch = "sparc",
        target_arch = "sparc64",
        target_arch = "x86",
        target_arch = "x86_64",
        target_arch = "arm",
        target_arch = "aarch64",
        target_arch = "riscv32",
        target_arch = "riscv64",
        target_arch = "loongarch64",
        target_arch = "powerpc",
        target_arch = "powerpc64",
        target_arch = "s390x"
    ))
))]
const SO_PASSRIGHTS: Option<libc::c_int> = None;

/// Turns off `SO_PASSRIGHTS` on the Unix socket `socket`, so that the
/// kernel refuses any message that carries descriptors to it: the sender's
/// `sendmsg` fails with `EPERM`, and nothing reaches `socket`. A kernel
/// older than Linux 6.16 answers `ENOPROTOOPT`.
///
/// References:
/// - ADR-1400 D4, "The device protocol": only the broker sends
///   descriptors, and the broker refuses a request that comes with one.
#[cfg(feature = "split")]
pub fn refuse_descriptors(socket: BorrowedFd<'_>) -> io::Result<()> {
    let name = SO_PASSRIGHTS.ok_or_else(|| io::Error::from_raw_os_error(libc::ENOPROTOOPT))?;
    let off: libc::c_int = 0;
    let len = libc::socklen_t::try_from(size_of_val(&off)).map_err(io::Error::other)?;
    #[expect(
        unsafe_code,
        reason = "setsockopt(2) with SO_PASSRIGHTS, which rustix does not wrap"
    )]
    // SAFETY: setsockopt reads `len` bytes from `off`, a live local of
    // exactly that size, and touches no other memory of this process.
    let set = unsafe {
        libc::setsockopt(
            socket.as_raw_fd(),
            libc::SOL_SOCKET,
            name,
            (&raw const off).cast(),
            len,
        )
    };
    if set != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;
    use rustix::io::{FdFlags, dup, fcntl_getfd};
    use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
    use std::sync::{Mutex, MutexGuard};

    /// Held by each test here, and by [`cloexec_before_spawn`] in every
    /// unit test that starts a child, so no other test's marking reaches a
    /// descriptor before its test sees it unmarked.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    pub(super) fn one_at_a_time() -> MutexGuard<'static, ()> {
        ONE_AT_A_TIME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn inherited() -> OwnedFd {
        // dup's copy is not close-on-exec, as an inherited descriptor may
        // not be
        let fd = dup(std::fs::File::open("/dev/null").unwrap()).unwrap();
        assert!(!cloexec(fd.as_fd()));
        fd
    }

    fn cloexec(fd: BorrowedFd<'_>) -> bool {
        fcntl_getfd(fd).unwrap().contains(FdFlags::CLOEXEC)
    }

    fn stdio() -> Vec<FdFlags> {
        [
            std::io::stdin().as_fd(),
            std::io::stdout().as_fd(),
            std::io::stderr().as_fd(),
        ]
        .into_iter()
        .map(|fd| fcntl_getfd(fd).unwrap())
        .collect()
    }

    #[test]
    fn close_range_marks_an_inherited_descriptor() {
        let _one = one_at_a_time();
        let fd = inherited();
        let before = stdio();
        if let Err(e) = close_range_cloexec(3) {
            // a kernel before 5.11 refuses the flag, one before 5.9 the
            // call, and a seccomp filter may refuse either
            let refused = [libc::EINVAL, libc::ENOSYS, libc::EPERM].map(Some);
            assert!(refused.contains(&e.raw_os_error()), "{e}");
            println!("skipped: this kernel refuses close_range's CLOEXEC flag: {e}");
            return;
        }
        assert!(cloexec(fd.as_fd()));
        assert_eq!(stdio(), before);
    }

    #[test]
    fn a_refused_close_range_falls_back_to_the_listing() {
        let _one = one_at_a_time();
        let fd = inherited();
        let before = stdio();
        // as a kernel before 5.11 answers the CLOEXEC flag
        cloexec_after(|| Err(io::Error::from_raw_os_error(libc::EINVAL))).unwrap();
        assert!(cloexec(fd.as_fd()));
        assert_eq!(stdio(), before);
    }

    #[test]
    fn a_failed_marking_is_named() {
        let e = named(io::Error::from_raw_os_error(libc::ENOENT));
        assert!(
            e.to_string()
                .starts_with("cannot mark the inherited descriptors close-on-exec: "),
            "{e}"
        );
        assert_eq!(e.kind(), io::ErrorKind::NotFound);
    }

    // A descriptor that is not open is never taken: the number at the
    // limit on open descriptors cannot be open.
    #[test]
    fn a_closed_descriptor_is_not_taken() {
        let limit = rustix::process::getrlimit(rustix::process::Resource::Nofile)
            .current
            .and_then(|n| RawFd::try_from(n).ok())
            .unwrap();
        #[expect(unsafe_code, reason = "the descriptor taken is not open")]
        // SAFETY: no descriptor at the limit is open, so nothing owns it.
        let taken = unsafe { take_from(limit, 1) };
        assert_eq!(
            taken.map(|fds| fds.len()).map_err(|e| e.raw_os_error()),
            Err(Some(libc::EBADF))
        );
    }

    // The descriptors a service manager passed are taken once: a second
    // call would make a second owner of each. Zero descriptors are taken
    // here, since the test binary's descriptors from 3 up are its own.
    #[test]
    fn the_passed_descriptors_are_taken_once() {
        assert_eq!(take_passed(0).unwrap().len(), 0);
        let again = take_passed(0).map(|fds| fds.len());
        assert_eq!(
            again.map_err(|e| e.kind()),
            Err(io::ErrorKind::AlreadyExists)
        );
    }

    #[test]
    fn a_marked_descriptor_still_works() {
        let _one = one_at_a_time();
        use std::io::{Read, Write};
        let (mut a, mut b) = std::os::unix::net::UnixStream::pair().unwrap();
        let fd = inherited();
        cloexec_above_stdio().unwrap();
        assert!(cloexec(fd.as_fd()));
        a.write_all(b"x").unwrap();
        let mut byte = [0];
        b.read_exact(&mut byte).unwrap();
        assert_eq!(&byte, b"x");
    }
}
