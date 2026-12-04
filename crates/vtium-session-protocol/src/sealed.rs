//! The memory files that cross the socket: a file sealed against any
//! change, which carries a picture's pixels or a text, and the read that
//! copies a file's bytes out. Every reader checks a file's seals before it
//! trusts the file's size, because a file that can still shrink can lose
//! the bytes its size promised by the time they are read.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": each picture's size and seals are checked before it is used.

use std::io;
use std::os::fd::{AsFd, OwnedFd};

use rustix::fs::{MemfdFlags, SealFlags};

use crate::Refusal;

/// A memory file named `name` that holds `bytes`, sealed so that nobody
/// can write to it, grow it or shrink it, or take the seals off. A
/// picture's pixels and a text cross in such a file.
pub fn write_sealed(name: &str, bytes: &[u8]) -> io::Result<OwnedFd> {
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

/// The `size` bytes of `file`, a memory file that must be sealed against
/// writes and against a change of size, checked first, and then hold
/// exactly `size` bytes.
pub fn read_sealed(file: impl AsFd, size: u64) -> Result<Vec<u8>, Refusal> {
    let file = file.as_fd();
    held(
        file,
        SealFlags::SHRINK | SealFlags::GROW | SealFlags::WRITE,
        size,
    )?;
    let len = usize::try_from(size).map_err(|_| Refusal::FileSize(size))?;
    let mut bytes = vec![0u8; len];
    read_at(file, &mut bytes, 0)?;
    Ok(bytes)
}

/// Checks that `file` carries every seal in `seals`, and only then that it
/// holds exactly `size` bytes. A descriptor that is not a memory file
/// carries no seals.
pub(crate) fn held(file: impl AsFd, seals: SealFlags, size: u64) -> Result<(), Refusal> {
    let sealed = rustix::fs::fcntl_get_seals(&file).is_ok_and(|s| s.contains(seals));
    if !sealed {
        return Err(Refusal::Unsealed);
    }
    let stat = rustix::fs::fstat(&file).map_err(|e| Refusal::Read(io::Error::from(e).kind()))?;
    let held = u64::try_from(stat.st_size).unwrap_or(u64::MAX);
    if held != size {
        return Err(Refusal::FileSize(held));
    }
    Ok(())
}

/// Fills `buf` from `file` at `offset`.
pub(crate) fn read_at(file: impl AsFd, buf: &mut [u8], offset: u64) -> Result<(), Refusal> {
    let mut got = 0usize;
    while let Some(rest) = buf.get_mut(got..).filter(|r| !r.is_empty()) {
        let at = offset.saturating_add(u64::try_from(got).unwrap_or(u64::MAX));
        match rustix::io::pread(&file, rest, at) {
            Ok(0) => return Err(Refusal::Read(io::ErrorKind::UnexpectedEof)),
            Ok(n) => got = got.saturating_add(n),
            Err(rustix::io::Errno::INTR) => {}
            Err(e) => return Err(Refusal::Read(io::Error::from(e).kind())),
        }
    }
    Ok(())
}
