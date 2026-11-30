//! systemd's file-descriptor store, reached through the unit's
//! notification socket (sd_notify(3), sd_pid_notify_with_fds(3)).
//!
//! The unit enables the store with `FileDescriptorStoreMax=`, and systemd
//! then sets `FDSTORE` to that number and `NOTIFY_SOCKET` to its socket in
//! vtium's environment. vtium stores a master by sending the datagram
//! `FDSTORE=1`, `FDNAME=<name>` and `FDPOLL=0` with the master attached,
//! and drops one with `FDSTOREREMOVE=1` and `FDNAME=<name>`. Without
//! `FDPOLL=0`, systemd would close a stored master as soon as the master
//! reports a hangup. vtium decides when a session has ended, by its
//! program's exit, and drops each master itself then, so a hangup the
//! session lives through, such as one `login` may cause when it calls
//! vhangup(2) on its terminal, never costs the session its copy.
//!
//! When systemd starts vtium again, it passes the stored masters from
//! descriptor 3 up, with `LISTEN_PID`, `LISTEN_FDS` and `LISTEN_FDNAMES`
//! (sd_listen_fds(3)), which [`passed`] reads.
//!
//! The same socket carries `READY=1`, which vtium sends once it holds its
//! VT open, under the unit's `Type=notify` ([`opened`]). systemd orders
//! vtium's units before the display manager, so the display manager starts
//! only once every claimed VT is held open (ADR-1500 D7, "Ready before the
//! display manager").
//!
//! The socket also carries `WATCHDOG=1`, which tells systemd's watchdog
//! that vtium's loop still turns ([`Watchdog`]). The unit sets
//! `WatchdogSec=`, and systemd passes that interval in `WATCHDOG_USEC`.
//! When the interval passes with no `WATCHDOG=1`, systemd ends vtium, and
//! the unit's TTY settings give the VT and its keyboard back to the kernel.
//!
//! vtium writes the datagrams itself, so it links no libsystemd.

use std::ffi::{OsStr, OsString};
use std::io::{self, IoSlice};
use std::os::fd::{BorrowedFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::time::{Duration, Instant};

use rustix::net::{
    AddressFamily, SendAncillaryBuffer, SendAncillaryMessage, SendFlags, SocketAddrUnix,
    SocketFlags, SocketType, sendmsg_addr, socket_with,
};

use super::storable;

/// The unit's notification socket, while the unit enables the store.
pub struct Store {
    socket: OwnedFd,
    addr: SocketAddrUnix,
    /// How many descriptors the store takes, `FDSTORE`.
    capacity: usize,
}

/// The value of `name` in `env`.
fn var<'a>(env: &'a [(OsString, OsString)], name: &str) -> Option<&'a OsStr> {
    env.iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_os_str())
}

impl Store {
    /// The store `env` names: `NOTIFY_SOCKET`, with `FDSTORE` above zero,
    /// which systemd sets only when the unit enables the store. `None`
    /// without either, or when the socket cannot be opened, which is
    /// logged.
    pub fn from_env(env: &[(OsString, OsString)]) -> Option<Store> {
        let capacity: usize = var(env, "FDSTORE")?.to_str()?.parse().ok()?;
        if capacity == 0 {
            return None;
        }
        let path = var(env, "NOTIFY_SOCKET")?;
        match Store::open(path.as_bytes(), capacity) {
            Ok(store) => Some(store),
            Err(e) => {
                log::warn!(
                    "cannot reach systemd's notification socket, so the sessions end if vtium restarts: {e}"
                );
                None
            }
        }
    }

    /// The store of `capacity` descriptors behind the notification socket
    /// at `path`: a file's path, or, starting `@`, a name in the abstract
    /// namespace.
    pub fn open(path: &[u8], capacity: usize) -> io::Result<Store> {
        let (socket, addr) = notification_socket(path)?;
        Ok(Store {
            socket,
            addr,
            capacity,
        })
    }

    /// How many descriptors the store takes.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Stores a copy of `fd` under `name`.
    pub fn keep(&self, name: &str, fd: BorrowedFd<'_>) -> io::Result<()> {
        self.send(
            &format!("FDSTORE=1\nFDNAME={name}\nFDPOLL=0\n"),
            name,
            Some(fd),
        )
    }

    /// Closes the copy stored under `name`.
    pub fn forget(&self, name: &str) -> io::Result<()> {
        self.send(&format!("FDSTOREREMOVE=1\nFDNAME={name}\n"), name, None)
    }

    fn send(&self, text: &str, name: &str, fd: Option<BorrowedFd<'_>>) -> io::Result<()> {
        if name.is_empty() || !storable(name) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("systemd takes no descriptor named {name:?}"),
            ));
        }
        let fds: Vec<BorrowedFd<'_>> = fd.into_iter().collect();
        let mut space = [std::mem::MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut control = SendAncillaryBuffer::new(&mut space);
        if !fds.is_empty() && !control.push(SendAncillaryMessage::ScmRights(&fds)) {
            return Err(io::Error::from(io::ErrorKind::OutOfMemory));
        }
        let sent = sendmsg_addr(
            &self.socket,
            &self.addr,
            &[IoSlice::new(text.as_bytes())],
            &mut control,
            SendFlags::NOSIGNAL,
        )?;
        if sent != text.len() {
            return Err(io::Error::from(io::ErrorKind::WriteZero));
        }
        Ok(())
    }
}

/// A socket to send datagrams to the notification socket at `path`: a
/// file's path, or, starting `@`, a name in the abstract namespace.
fn notification_socket(path: &[u8]) -> io::Result<(OwnedFd, SocketAddrUnix)> {
    let addr = match path.strip_prefix(b"@") {
        Some(name) => SocketAddrUnix::new_abstract_name(name)?,
        None if path.starts_with(b"/") => SocketAddrUnix::new(path)?,
        None => return Err(io::Error::from(io::ErrorKind::InvalidInput)),
    };
    let socket = socket_with(
        AddressFamily::UNIX,
        SocketType::DGRAM,
        SocketFlags::CLOEXEC,
        None,
    )?;
    Ok((socket, addr))
}

/// The unit's notification socket, for messages that carry no
/// descriptor: `READY=1` and `WATCHDOG=1`.
pub struct Notifier {
    socket: OwnedFd,
    addr: SocketAddrUnix,
}

impl Notifier {
    /// The socket that `NOTIFY_SOCKET` in `env` names, or `None` without
    /// it, as on a host without systemd or in a run by hand.
    pub fn from_env(env: &[(OsString, OsString)]) -> Option<io::Result<Notifier>> {
        let path = var(env, "NOTIFY_SOCKET")?;
        Some(notification_socket(path.as_bytes()).map(|(socket, addr)| Notifier { socket, addr }))
    }

    /// Sends `text`, one datagram.
    pub fn send(&self, text: &str) -> io::Result<()> {
        let sent = sendmsg_addr(
            &self.socket,
            &self.addr,
            &[IoSlice::new(text.as_bytes())],
            &mut SendAncillaryBuffer::default(),
            SendFlags::NOSIGNAL,
        )?;
        if sent != text.len() {
            return Err(io::Error::from(io::ErrorKind::WriteZero));
        }
        Ok(())
    }

    /// Tells systemd's watchdog that vtium runs, with `WATCHDOG=1`.
    pub fn alive(&self) -> io::Result<()> {
        self.send("WATCHDOG=1\n")
    }
}

/// Tells systemd that vtium has started, with `READY=1` on the
/// notification socket that `NOTIFY_SOCKET` in `env` names
/// (sd_notify(3)). Returns whether it sent it: without `NOTIFY_SOCKET`, as
/// on a host without systemd or in a run by hand, it sends nothing.
pub fn ready(env: &[(OsString, OsString)]) -> io::Result<bool> {
    let Some(notifier) = Notifier::from_env(env) else {
        return Ok(false);
    };
    notifier?.send("READY=1\n")?;
    Ok(true)
}

/// The variable through which the broker gives its drawing process the
/// watchdog's interval, in microseconds, as `WATCHDOG_USEC` gives it to
/// the broker. The drawing process has no notification socket of its own,
/// so it tells the broker that it runs, and the broker tells systemd.
pub const DRAWER_WATCHDOG: &str = "VTIUM_WATCHDOG_USEC";

/// The interval, in microseconds, that the variable `name` of `env` holds,
/// when it is a whole number above zero.
pub fn interval(env: &[(OsString, OsString)], name: &str) -> Option<Duration> {
    let usec: u64 = var(env, name)?.to_str()?.parse().ok()?;
    (usec > 0).then(|| Duration::from_micros(usec))
}

/// The interval of systemd's watchdog for the process `pid`, from `env`:
/// `WATCHDOG_USEC`, with `WATCHDOG_PID`, when it is set, naming `pid`, as
/// sd_watchdog_enabled(3) reads them. `None` without them, as on a host
/// without systemd, in a run by hand, or under a unit with no
/// `WatchdogSec=`. The word goes to `NOTIFY_SOCKET` ([`Notifier`]).
pub fn watchdog_interval(env: &[(OsString, OsString)], pid: u32) -> Option<Duration> {
    let ours = match var(env, "WATCHDOG_PID") {
        Some(p) => p.to_str().and_then(|p| p.parse::<u32>().ok()) == Some(pid),
        None => true,
    };
    ours.then(|| interval(env, "WATCHDOG_USEC")).flatten()
}

/// The loop's word to a watchdog that it still turns. The loop calls
/// [`Watchdog::turn`] at the end of each turn, a point that a loop hung in
/// a dispatch or a turn never reaches, and the word goes out once every
/// half of the watchdog's interval, as sd_watchdog_enabled(3) advises. So
/// a loop that hangs for the whole interval stops the words, and the
/// watchdog acts.
pub struct Watchdog {
    /// Half the watchdog's interval.
    every: Duration,
    /// When the next word is due.
    due: Instant,
    /// Sends one word: `WATCHDOG=1` to systemd, or, in the drawing
    /// process, a word to the broker.
    send: Box<dyn FnMut() -> io::Result<()>>,
    /// A send failed and was logged, so the next failure is not.
    failed: bool,
}

impl Watchdog {
    /// A watchdog of `interval`, whose first word is due at `now`.
    pub fn new(
        interval: Duration,
        now: Instant,
        send: Box<dyn FnMut() -> io::Result<()>>,
    ) -> Watchdog {
        Watchdog {
            every: interval.checked_div(2).unwrap_or_default(),
            due: now,
            send,
            failed: false,
        }
    }

    /// systemd's watchdog for this process, as `env` sets it
    /// ([`watchdog_interval`]), sending `WATCHDOG=1` on the notification
    /// socket. `None` without it, so vtium sends nothing. A socket that
    /// cannot be opened is logged, and vtium sends nothing either.
    pub fn systemd(env: &[(OsString, OsString)], pid: u32, now: Instant) -> Option<Watchdog> {
        let interval = watchdog_interval(env, pid)?;
        match Notifier::from_env(env)? {
            Ok(notifier) => Some(Watchdog::new(
                interval,
                now,
                Box::new(move || notifier.alive()),
            )),
            Err(e) => {
                log::warn!(
                    "vtium cannot reach systemd's notification socket, so systemd's watchdog may stop it: {e}"
                );
                None
            }
        }
    }

    /// When the next word is due, for the loop's wait.
    pub fn due(&self) -> Instant {
        self.due
    }

    /// Sends the word when it is due at `now`, and sets the next one half
    /// an interval later. The first failure to send is logged.
    pub fn turn(&mut self, now: Instant) {
        if now < self.due {
            return;
        }
        self.due = now.checked_add(self.every).unwrap_or(now);
        match (self.send)() {
            Ok(()) => self.failed = false,
            Err(e) => {
                if !std::mem::replace(&mut self.failed, true) {
                    log::warn!(
                        "vtium cannot tell systemd's watchdog that it runs, so systemd may stop it: {e}"
                    );
                }
            }
        }
    }
}

/// Runs `open`, which opens vtium's VT, and once it has, tells systemd
/// that vtium is ready ([`ready`]), before vtium opens a display card or
/// reads a device. A VT that does not open sends nothing, so the unit's
/// start fails when vtium exits. A notification that cannot be sent is
/// logged, and vtium runs on.
pub fn opened<T>(
    env: &[(OsString, OsString)],
    open: impl FnOnce() -> io::Result<T>,
) -> io::Result<T> {
    let vt = open()?;
    if let Err(e) = ready(env) {
        log::warn!(
            "vtium cannot tell systemd that it holds its VT, so its unit may never start: {e}"
        );
    }
    Ok(vt)
}

/// The descriptors systemd passed vtium at its start, each with its name:
/// none unless `LISTEN_PID` is vtium's own `pid`, and `LISTEN_FDS` of
/// them from descriptor 3 up, which `take` takes. A name missing from
/// `LISTEN_FDNAMES` is `unknown`, as sd_listen_fds_with_names(3) gives it.
/// A count or a pid that cannot be read takes nothing, which is logged.
pub fn passed(
    env: &[(OsString, OsString)],
    pid: u32,
    take: impl FnOnce(usize) -> io::Result<Vec<OwnedFd>>,
) -> Vec<(String, OwnedFd)> {
    let number = |name| var(env, name).and_then(|v| v.to_str()?.parse::<u64>().ok());
    let Some(count) = number("LISTEN_FDS") else {
        return Vec::new();
    };
    if number("LISTEN_PID") != Some(u64::from(pid)) {
        log::warn!("systemd passed descriptors to another process, so vtium takes none of them");
        return Vec::new();
    }
    let Ok(count) = usize::try_from(count) else {
        return Vec::new();
    };
    let fds = match take(count) {
        Ok(fds) => fds,
        Err(e) => {
            log::warn!("cannot take the {count} descriptors systemd passed: {e}");
            return Vec::new();
        }
    };
    let names = var(env, "LISTEN_FDNAMES")
        .and_then(OsStr::to_str)
        .unwrap_or("");
    let mut names = names.split(':').filter(|_| !names.is_empty());
    fds.into_iter()
        .map(|fd| (names.next().unwrap_or("unknown").to_owned(), fd))
        .collect()
}
