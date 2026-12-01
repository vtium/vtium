//! The sealed memory files that carry what does not fit in a message: the
//! broker writes the bytes into a memory file and seals it against writes
//! and against a change of size before it passes the file, and the drawer
//! reads the file back only when those seals are set and the file holds
//! exactly the bytes the order names.
//!
//! References:
//! - ADR-1400 D4, "The device protocol": the orders that carry a descriptor.

use std::io;
use std::os::fd::OwnedFd;

use rustix::fs::{MemfdFlags, SealFlags};

/// A memory file named `name` that holds `bytes`, sealed so that nobody
/// can write to it, grow it or shrink it, or take the seals off.
pub(crate) fn write(name: &str, bytes: &[u8]) -> io::Result<OwnedFd> {
    let fd = rustix::fs::memfd_create(name, MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING)?;
    let mut written = 0;
    while let Some(rest) = bytes.get(written..).filter(|r| !r.is_empty()) {
        written = written.saturating_add(rustix::io::write(&fd, rest)?);
    }
    rustix::fs::fcntl_add_seals(
        &fd,
        SealFlags::SHRINK | SealFlags::GROW | SealFlags::WRITE | SealFlags::SEAL,
    )?;
    Ok(fd)
}

/// The `size` bytes of `file`, which must be sealed against writes and
/// against a change of size, and hold exactly `size` bytes. `what` names
/// the file in an error.
pub(crate) fn read(file: &OwnedFd, size: usize, what: &str) -> io::Result<Vec<u8>> {
    let wanted = SealFlags::SHRINK | SealFlags::GROW | SealFlags::WRITE;
    if !rustix::fs::fcntl_get_seals(file)?.contains(wanted) {
        return Err(io::Error::other(format!("{what} is not sealed")));
    }
    let held = usize::try_from(rustix::fs::fstat(file)?.st_size).unwrap_or(usize::MAX);
    if held != size {
        return Err(io::Error::other(format!(
            "{what} does not hold the bytes the order names"
        )));
    }
    let mut bytes = vec![0u8; size];
    let mut got = 0;
    while let Some(rest) = bytes.get_mut(got..).filter(|r| !r.is_empty()) {
        let offset = u64::try_from(got).unwrap_or(u64::MAX);
        match rustix::io::pread(file, rest, offset)? {
            0 => return Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
            n => got = got.saturating_add(n),
        }
    }
    Ok(bytes)
}
