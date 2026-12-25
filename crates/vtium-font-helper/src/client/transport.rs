//! The child and its two pipes. A single deadline covers every partial
//! read and write, even if a child keeps a pipe open without using it.
//!
//! References:
//! - ADR-1200 D15: the account the helper may run as.
//! - ADR-1210 D2 and D3: bounds, deadlines and the end of the child.

use std::io;
use std::os::fd::AsFd;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, poll};
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
use rustix::io::Errno;

use super::{Failure, Helper, Limits, clean};
use crate::serve::{self, FRAME_BYTES_MAX, FRAME_FAILED, FRAME_SANDBOX, FRAME_WARNING, PROTOCOL};

#[expect(
    clippy::disallowed_methods,
    reason = "a real process and its pipes need a monotonic deadline"
)]
pub(super) fn now() -> Instant {
    Instant::now()
}

pub(super) fn deadline(
    start: Instant,
    wait: Duration,
    until: Option<Instant>,
) -> Result<Instant, Failure> {
    let end = start.checked_add(wait).ok_or(Failure::InvalidTimeout)?;
    let end = until.map_or(end, |limit| limit.min(end));
    remaining(end)?;
    Ok(end)
}

fn remaining(end: Instant) -> Result<Duration, Failure> {
    end.checked_duration_since(now())
        .filter(|d| !d.is_zero())
        .ok_or(Failure::Deadline)
}

impl From<Errno> for Failure {
    fn from(error: Errno) -> Self {
        io::Error::from(error).into()
    }
}

fn nonblocking(fd: impl AsFd) -> Result<(), Failure> {
    fcntl_setfl(&fd, fcntl_getfl(&fd)? | OFlags::NONBLOCK)?;
    Ok(())
}

// Try the operation first. A hangup can leave the last answer in the
// pipe, so even after a hangup let the read decide whether it ended.
fn transfer(
    fd: impl AsFd,
    events: PollFlags,
    end: Instant,
    mut step: impl FnMut() -> rustix::io::Result<usize>,
) -> Result<usize, Failure> {
    loop {
        remaining(end)?;
        match step() {
            Ok(0) => return Err(Failure::Ended),
            Ok(n) => return Ok(n),
            Err(Errno::INTR) => continue,
            Err(Errno::AGAIN) => {}
            Err(e) => return Err(e.into()),
        }
        let wait = remaining(end)?
            .try_into()
            .map_err(|_| Failure::InvalidTimeout)?;
        match poll(&mut [PollFd::new(&fd, events)], Some(&wait)) {
            Ok(0) => return Err(Failure::Deadline),
            Ok(_) | Err(Errno::INTR) => {}
            Err(e) => return Err(e.into()),
        }
    }
}

#[derive(Debug)]
pub(super) struct Process {
    child: Child,
    first: bool,
}

impl Drop for Process {
    fn drop(&mut self) {
        // Never wait for a child to notice EOF. Both pipes stay open
        // until the child has been killed and reaped.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn holds_account(status: &str, uid: u32, gid: u32) -> bool {
    serve::status_ids(status, "Uid:").as_deref() == Some(&[uid; 4])
        && serve::status_ids(status, "Gid:").as_deref() == Some(&[gid; 4])
        && serve::status_ids(status, "Groups:").as_deref() == Some(&[])
}

impl Process {
    pub(super) fn spawn(helper: &Helper) -> Result<Self, Failure> {
        let mut command = Command::new(&helper.program);
        if let Some((uid, gid)) = helper.account {
            command.uid(uid).gid(gid);
        }
        let child = command
            .arg("--protocol")
            .arg(PROTOCOL.to_string())
            .args(&helper.options)
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let process = Self { child, first: true };
        if let Some((uid, gid)) = helper.account {
            let status = std::fs::read_to_string(format!("/proc/{}/status", process.child.id()))
                .map_err(|_| Failure::Account)?;
            if !holds_account(&status, uid, gid) {
                return Err(Failure::Account);
            }
        }
        nonblocking(process.child.stdin.as_ref().ok_or(Failure::Ended)?)?;
        nonblocking(process.child.stdout.as_ref().ok_or(Failure::Ended)?)?;
        Ok(process)
    }

    fn exact(&self, mut bytes: &mut [u8], end: Instant) -> Result<(), Failure> {
        let fd = self.child.stdout.as_ref().ok_or(Failure::Ended)?;
        while !bytes.is_empty() {
            let n = transfer(fd, PollFlags::IN, end, || rustix::io::read(fd, &mut *bytes))?;
            bytes = bytes.get_mut(n..).ok_or(Failure::Malformed)?;
        }
        Ok(())
    }

    pub(super) fn header(&self, end: Instant) -> Result<(u32, usize), Failure> {
        let mut bytes = [0; 8];
        self.exact(&mut bytes, end)?;
        let mut fields = bytes.as_slice();
        Ok((
            super::word(&mut fields)?,
            super::word(&mut fields)? as usize,
        ))
    }

    pub(super) fn read(&self, len: usize, end: Instant) -> Result<Vec<u8>, Failure> {
        let mut bytes = vec![0; len];
        self.exact(&mut bytes, end)?;
        Ok(bytes)
    }
}

pub(super) struct Exchange<'a> {
    process: &'a mut Process,
    end: Instant,
    frames: usize,
    bytes: usize,
    pub(super) warnings: Vec<String>,
}

impl<'a> Exchange<'a> {
    pub(super) fn new(
        process: &'a mut Process,
        limits: Limits,
        started: Instant,
        until: Option<Instant>,
    ) -> Result<Self, Failure> {
        let end = deadline(started, limits.answer, until)?;
        Ok(Self {
            process,
            end,
            frames: limits.frames,
            bytes: limits.bytes,
            warnings: Vec::new(),
        })
    }

    pub(super) fn check(&self) -> Result<(), Failure> {
        remaining(self.end).map(drop)
    }

    pub(super) fn send(&self, mut bytes: &[u8]) -> Result<(), Failure> {
        let fd = self.process.child.stdin.as_ref().ok_or(Failure::Ended)?;
        while !bytes.is_empty() {
            let n = transfer(fd, PollFlags::OUT, self.end, || {
                rustix::io::write(fd, bytes)
            })?;
            bytes = bytes
                .get(n..)
                .ok_or(Failure::Io(io::ErrorKind::InvalidData))?;
        }
        Ok(())
    }

    /// The sandbox report can only lead the first reply. Warnings belong
    /// to the current question. Neither renews its budget.
    pub(super) fn next(&mut self, expected: &[u32]) -> Result<(u32, Vec<u8>), Failure> {
        loop {
            self.frames = self.frames.checked_sub(1).ok_or(Failure::Limit)?;
            let (kind, len) = self.process.header(self.end)?;
            self.bytes = self
                .bytes
                .checked_sub(8)
                .and_then(|n| n.checked_sub(len))
                .ok_or(Failure::Limit)?;
            let first = std::mem::take(&mut self.process.first);
            if len > FRAME_BYTES_MAX as usize {
                return Err(Failure::Limit);
            }
            if !matches!(kind, FRAME_WARNING | FRAME_FAILED | FRAME_SANDBOX)
                && !expected.contains(&kind)
            {
                return Err(Failure::Malformed);
            }
            // A header alone can already rule out an answer. Never wait
            // for a payload that the kind cannot carry.
            match kind {
                FRAME_SANDBOX if !first || len != 4 => return Err(Failure::Malformed),
                serve::FRAME_DONE if len != 0 => return Err(Failure::Malformed),
                serve::FRAME_OWN_CELL | serve::FRAME_OUTLINE_CELL if len != 8 => {
                    return Err(Failure::Malformed);
                }
                FRAME_WARNING
                | FRAME_FAILED
                | serve::FRAME_NO_OWN_CELL
                | serve::FRAME_NO_TEXT_FONT
                | serve::FRAME_DRAWS_NOTHING
                | serve::FRAME_NO_DESCRIPTION
                    if len > serve::REASON_BYTES_MAX =>
                {
                    return Err(Failure::Limit);
                }
                serve::FRAME_NO_POINTER if len > 8 + serve::REASON_BYTES_MAX => {
                    return Err(Failure::Limit);
                }
                serve::FRAME_POINTER
                    if len > 24 + 4 * (vtium_render::POINTER_SIDE_MAX as usize).pow(2) =>
                {
                    return Err(Failure::Limit);
                }
                _ => {}
            }
            let data = self.process.read(len, self.end)?;
            match kind {
                FRAME_SANDBOX => {}
                FRAME_WARNING => self.warnings.push(clean(&data)?),
                FRAME_FAILED => return Err(Failure::Helper(clean(&data)?)),
                _ => return Ok((kind, data)),
            }
        }
    }
}

// Check the root caller's boundary without changing the test's account.
#[cfg(test)]
mod tests {
    use super::holds_account;

    #[test]
    fn only_four_matching_ids_and_no_other_groups_pass() {
        let ids = "Uid:\t7 7 7 7\nGid:\t8 8 8 8\nGroups:\t\n";
        assert!(holds_account(ids, 7, 8));
        for bad in [
            ids.replace("7 7 7 7", "7 7 0 7"),
            ids.replace("8 8 8 8", "8 8 8"),
            ids.replace("Groups:", "Groups: 8"),
            ids.replace("Groups:", "Missing:"),
            ids.replace("7 7 7 7", "7 7 ? 7"),
        ] {
            assert!(!holds_account(&bad, 7, 8), "{bad}");
        }
    }
}
