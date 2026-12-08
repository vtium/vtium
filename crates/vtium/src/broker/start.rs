//! The drawer's start: the broker forks, the child drops root, and the
//! child runs vtium's own binary again as the drawer.
//!
//! The broker resolves the account `vtium`, and builds the drawer's
//! command line and environment. vtium-platform's `drawer` module then
//! forks, makes the child's calls between the fork and the exec, which
//! drop root, and runs the drawer. Those calls need unsafe code, which
//! this binary forbids, and that module's comment lists them in their
//! order.
//!
//! After the exec, the drawer makes itself not dumpable ([`begin`]),
//! because the kernel makes a process dumpable again at an exec that
//! leaves its ids equal, and a dumpable drawer could be traced by another
//! process of the account `vtium`.
//!
//! References:
//! - ADR-1400 D4, "The drawer's setup": the account, the steps that
//!   vtium-platform makes, and not dumpable after the exec.

use std::ffi::{CString, OsString};
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use rustix::process::{Gid, Uid};
use vtium_platform::account;
pub use vtium_platform::drawer::Started;

use super::protocol::{Link, Request};
use super::words;

/// The system account the drawer runs as.
pub const ACCOUNT: &str = "vtium";

/// The system account the session processes run as, one for each
/// console's session.
///
/// References:
/// - ADR-1400 D4, "One process for each session": the session processes
///   share one account, and the compositor runs as another.
pub const SESSION_ACCOUNT: &str = "vtium-session";

/// The word on the drawer's command line, before vtium's own arguments,
/// that tells vtium it runs as the drawer.
pub const DRAWER: &str = "drawer";

/// How the drawer reaches its seat, which the broker names on the drawer's
/// command line after the VT's number. The mode is fixed before the
/// drawer starts, and the drawer needs it before it opens anything, to
/// choose how it takes its devices.
///
/// References:
/// - ADR-1400 D4, "Seat mode under the split": the drawer learns its mode
///   from an argument at its exec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The broker holds the VT, opens the devices and holds DRM master.
    Direct,
    /// seatd serves the drawer's devices and the VT's switch signals
    /// through libseat, and the broker switches VTs when the drawer asks.
    Seatd,
    /// logind serves them, through the greeter session that the broker
    /// opens for the drawer's account, and the broker switches VTs when
    /// the drawer asks.
    Logind,
}

impl Mode {
    /// The mode's word on the drawer's command line.
    pub fn word(self) -> &'static str {
        match self {
            Mode::Direct => "direct",
            Mode::Seatd => "seatd",
            Mode::Logind => "logind",
        }
    }

    /// The mode whose word is `word`.
    pub fn from_word(word: &std::ffi::OsStr) -> Option<Mode> {
        [Mode::Direct, Mode::Seatd, Mode::Logind]
            .into_iter()
            .find(|m| word == m.word())
    }

    /// The seat manager that serves the drawer's devices, by its name, in
    /// seat mode.
    pub fn manager(self) -> Option<&'static str> {
        match self {
            Mode::Direct => None,
            Mode::Seatd => Some("seatd"),
            Mode::Logind => Some("logind"),
        }
    }
}

/// An account, resolved before the fork: its user id, its group id, and
/// its supplementary groups, which only a broker running as root sets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub uid: u32,
    pub gid: u32,
    pub groups: Option<Vec<u32>>,
}

/// The account `name` through the name service, with its supplementary
/// groups, or `None` when it does not exist.
pub fn lookup(name: &str) -> Option<Account> {
    let cname = CString::new(name).ok()?;
    let entry = account::by_name(&cname)?;
    let groups = account::groups(&cname, entry.gid)?;
    Some(Account {
        uid: entry.uid,
        gid: entry.gid,
        groups: Some(groups),
    })
}

/// The home folder that the passwd entry of the account `name` names, `/`
/// where the entry names none, or `None` when the account does not exist.
pub fn home(name: &str) -> Option<PathBuf> {
    let cname = CString::new(name).ok()?;
    account::by_name(&cname).map(|entry| entry.home.unwrap_or_else(|| PathBuf::from("/")))
}

/// The program the broker starts as the drawer, its arguments, and its
/// environment. With `clear_env`, the drawer's environment is `env` alone.
/// Without it, the drawer inherits the broker's environment, less the
/// variables through which systemd talks to the broker, with `env` set on
/// top, as a test's stand-in for the drawer does.
#[derive(Clone, Debug)]
pub struct Program {
    pub path: PathBuf,
    pub arg0: OsString,
    pub args: Vec<OsString>,
    pub clear_env: bool,
    pub env: Vec<(OsString, OsString)>,
}

/// vtium's cache folder, where systemd's `CACHE_DIRECTORY` names none.
pub const CACHE: &str = "/var/cache/vtium";

/// The folder inside vtium's cache folder that holds the GPU driver's
/// shader cache, which only the account that draws can read and write.
const GPU_CACHE: &str = "gpu";

/// The variables of the broker's environment that the drawer keeps, by
/// their full names. Every other variable of the broker's stays out of
/// the drawer's environment, so that what a root shell or sudo leaves
/// there, such as the shell's desktop session bus, its SSH agent, its
/// display, sudo's record of who ran it or a preloaded library, never
/// reaches the drawer, which runs as another account. Each entry stays
/// for this reason:
///
/// - `PATH`, for any program that a library the drawer loads looks up.
/// - `TERM`, which names the terminal vtium started from.
/// - `LANG` and `LANGUAGE`, with the `LC_` variables below: the locale,
///   which vtium reads for compose and which the C library reads.
/// - `TMPDIR`, which vtium reads for the image helper's rule on temporary
///   files.
/// - `RUST_BACKTRACE`, so that a panic of the drawer writes its backtrace
///   to the log when the administrator asked for one.
/// - `XCOMPOSEFILE` and `XLOCALEDIR`, which libxkbcommon reads for the
///   compose table, with the `XKB_` variables below.
/// - `DRI_PRIME`, with which Mesa chooses the GPU on a machine that has
///   two.
const DRAWER_KEEPS: [&str; 9] = [
    "PATH",
    "TERM",
    "LANG",
    "LANGUAGE",
    "TMPDIR",
    "RUST_BACKTRACE",
    "XCOMPOSEFILE",
    "XLOCALEDIR",
    "DRI_PRIME",
];

/// The starts of the names of the variables of the broker's environment
/// that the drawer keeps:
///
/// - `LC_`, the locale's categories.
/// - `XKB_`, the folders where libxkbcommon finds its keyboard layouts.
/// - `MESA_`, `GALLIUM_`, `LIBGL_` and `LP_`: Mesa's settings, the
///   choice of its driver, and llvmpipe's, its driver that renders on the
///   CPU.
/// - `__GL_`, NVIDIA's driver's settings.
/// - `EGL_` and `__EGL_`, the EGL loader's and libglvnd's choice of
///   vendor library.
/// - `GBM_`, the choice of the GBM backend.
/// - `VK_`, the Vulkan loader's settings.
///
/// Some of these name a library that the drawer then loads. Only the
/// administrator who starts vtium sets them, and the drawer loads the
/// library as the account that draws, which gains nothing by it.
const DRAWER_KEEPS_PREFIX: [&str; 11] = [
    "LC_", "XKB_", "MESA_", "GALLIUM_", "LIBGL_", "LP_", "__GL_", "EGL_", "__EGL_", "GBM_", "VK_",
];

/// Whether the drawer keeps the variable `name` of the broker's
/// environment: [`DRAWER_KEEPS`] names it, or it starts with one of
/// [`DRAWER_KEEPS_PREFIX`].
pub(super) fn kept(name: &std::ffi::OsStr) -> bool {
    let name = name.as_bytes();
    DRAWER_KEEPS.iter().any(|k| name == k.as_bytes())
        || DRAWER_KEEPS_PREFIX
            .iter()
            .any(|p| name.starts_with(p.as_bytes()))
}

/// The cache folder that systemd made for vtium's unit, the first that
/// `CACHE_DIRECTORY` names in `env`, the broker's environment, or else
/// [`CACHE`].
pub fn cache_root(env: &[(OsString, OsString)]) -> PathBuf {
    env.iter()
        .find(|(k, _)| k == "CACHE_DIRECTORY")
        .and_then(|(_, v)| v.as_bytes().split(|&b| b == b':').next())
        .filter(|first| first.starts_with(b"/"))
        .map_or_else(
            || PathBuf::from(CACHE),
            |first| PathBuf::from(std::ffi::OsStr::from_bytes(first)),
        )
}

/// Makes the folder for the GPU driver's shader cache inside `root`,
/// vtium's cache folder, for `account`, the account that draws, and gives
/// its path. `by` is the user id of the process that calls it, root's in
/// the broker.
///
/// vtium makes `root` first where it is missing, owned by `by` and
/// readable by everyone, and sets its mode after making it, because the
/// umask would otherwise narrow it. vtium then holds `root` open and works
/// inside it only through that descriptor. It refuses a `root` that is a
/// symbolic link, that `by` does not own, or that its group or other
/// accounts can write, since an account that can write to `root` could
/// put a `gpu` of its own choosing there between two of these steps. It
/// also refuses a `root` that other accounts cannot enter, since the
/// account that draws could not reach `gpu` through it.
///
/// The folder `gpu` inside `root` belongs to `account`, and only that
/// account can read or write it, so no other account reads what the
/// driver compiled. vtium opens `gpu` without following a symbolic link,
/// so a `gpu` that is a symbolic link or not a folder is refused, and the
/// owner and the mode that vtium sets go to no other folder. A `gpu` that
/// another account owns holds entries that account wrote, so vtium removes
/// it and makes it again, empty. Before it gives the folder to `account`,
/// vtium checks that the folder it holds open belongs to `by`, who just
/// made it, or to `account`.
///
/// References:
/// - ADR-1304 D20: the folder, its owner and mode, the symbolic link, and
///   the emptying when the account that draws changes.
/// - ADR-1400 D4, its note on the GPU driver's shader cache: the broker
///   makes the folder at each start.
pub fn gpu_cache(root: &Path, by: u32, account: &Account) -> io::Result<PathBuf> {
    use rustix::fs::{Mode, OFlags};
    use rustix::io::Errno;
    let refused = |what: String| io::Error::other(what);
    let made = match rustix::fs::mkdir(root, Mode::from_raw_mode(0o755)) {
        Ok(()) => true,
        Err(Errno::EXIST) => false,
        Err(e) => return Err(e.into()),
    };
    let folder_flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let dir = match rustix::fs::open(root, folder_flags, Mode::empty()) {
        Ok(dir) => dir,
        Err(Errno::LOOP | Errno::NOTDIR) => {
            return Err(refused(words::symbolic_link_folder(root.display())));
        }
        Err(e) => return Err(e.into()),
    };
    // The umask has masked the mode that mkdir asked for, and a root shell
    // with umask 077 would make a folder that the account cannot enter.
    if made {
        rustix::fs::fchmod(&dir, Mode::from_raw_mode(0o755))?;
    }
    let st = rustix::fs::fstat(&dir)?;
    if st.st_uid != by {
        return Err(refused(words::belongs_user_id_uses(
            root.display(),
            st.st_uid,
            by,
        )));
    }
    if st.st_mode & 0o022 != 0 {
        return Err(refused(words::other_accounts_can_write(
            root.display(),
            GPU_CACHE,
        )));
    }
    if st.st_mode & 0o001 == 0 {
        return Err(refused(words::other_accounts_cannot_enter(
            root.display(),
            GPU_CACHE,
        )));
    }
    let gpu = root.join(GPU_CACHE);
    let make = || match rustix::fs::mkdirat(&dir, GPU_CACHE, Mode::from_raw_mode(0o700)) {
        Ok(()) | Err(Errno::EXIST) => Ok(()),
        Err(e) => Err(io::Error::from(e)),
    };
    // Opened without following a symbolic link, so the owner and the mode
    // that vtium sets below go to this folder and to no other.
    let open = || match rustix::fs::openat(&dir, GPU_CACHE, folder_flags, Mode::empty()) {
        Ok(folder) => Ok(folder),
        Err(Errno::LOOP | Errno::NOTDIR) => {
            Err(refused(words::symbolic_link_folder_2(gpu.display())))
        }
        Err(e) => Err(io::Error::from(e)),
    };
    let folder = match open() {
        Err(e) if e.raw_os_error() == Some(Errno::NOENT.raw_os_error()) => {
            make()?;
            open()?
        }
        Err(e) => return Err(e),
        Ok(folder) if rustix::fs::fstat(&folder)?.st_uid != account.uid => {
            drop(folder);
            // `root` belongs to `by` and nobody else can write to it, so
            // the `gpu` that this path names is the one opened above.
            std::fs::remove_dir_all(&gpu)?;
            make()?;
            open()?
        }
        Ok(folder) => folder,
    };
    taken(&folder, by, account)
        .map_err(|owner| refused(words::belongs_user_id_which(gpu.display(), owner)))?;
    rustix::fs::fchown(
        &folder,
        Some(Uid::from_raw(account.uid)),
        Some(Gid::from_raw(account.gid)),
    )?;
    rustix::fs::fchmod(&folder, Mode::from_raw_mode(0o700))?;
    Ok(gpu)
}

/// Checks that `folder`, the open `gpu` folder, belongs to `by`, the
/// process that made it, or to `account`, before vtium gives it to
/// `account`. Otherwise it gives the user id that owns the folder.
fn taken(folder: &OwnedFd, by: u32, account: &Account) -> Result<(), u32> {
    let owner = rustix::fs::fstat(folder).map_or(u32::MAX, |st| st.st_uid);
    if owner == by || owner == account.uid {
        Ok(())
    } else {
        Err(owner)
    }
}

impl Program {
    /// vtium's own binary, through `/proc/self/exe`, so the drawer is the
    /// same build as the broker even when a newer vtium has replaced the
    /// file since. It runs with [`DRAWER`], the number of the VT the
    /// broker holds, the word of the drawer's `mode`, and then the
    /// broker's own arguments. The drawer takes the VT's number and its
    /// mode from there and finds no VT of its own, so both processes
    /// always work on the same VT.
    pub fn vtium(arg0: OsString, vt: u16, mode: Mode, args: &[OsString]) -> Program {
        let mut all = vec![
            OsString::from(DRAWER),
            OsString::from(vt.to_string()),
            OsString::from(mode.word()),
        ];
        all.extend(args.iter().cloned());
        Program {
            path: PathBuf::from("/proc/self/exe"),
            arg0,
            args: all,
            clear_env: false,
            env: Vec::new(),
        }
    }

    /// Gives the drawer the environment of the account it runs as, named
    /// `name`, whose passwd entry names the home folder `home`, in place
    /// of `broker`, the broker's own environment. `HOME`, `USER` and
    /// `LOGNAME` name that account. Of `broker`, the drawer keeps only
    /// what [`kept`] lets through, so the folders of the user who started
    /// vtium and that user's session stay out. `gpu` is
    /// the folder for the GPU driver's shader cache, which each driver
    /// learns from its own variable: Mesa from `MESA_SHADER_CACHE_DIR` and
    /// NVIDIA's driver from `__GL_SHADER_DISK_CACHE_PATH`. Without the
    /// folder, both drivers' disk caches are off, so no driver tries to
    /// write into a folder the account cannot write. vtium sets these only
    /// for the drawer, and never in a session's environment.
    ///
    /// References:
    /// - ADR-1304 D20: the drivers' variables, and the cache turned off
    ///   where the folder cannot be made.
    pub fn as_account(
        &mut self,
        name: &str,
        home: &Path,
        gpu: Option<&Path>,
        broker: &[(OsString, OsString)],
    ) {
        let mut ours: Vec<(OsString, OsString)> = Vec::new();
        let mut set = |k: &str, v: &std::ffi::OsStr| ours.push((k.into(), v.to_owned()));
        set("HOME", home.as_os_str());
        set("USER", name.as_ref());
        set("LOGNAME", name.as_ref());
        match gpu {
            Some(folder) => {
                set("MESA_SHADER_CACHE_DIR", folder.as_os_str());
                set("__GL_SHADER_DISK_CACHE_PATH", folder.as_os_str());
            }
            None => {
                set("MESA_SHADER_CACHE_DISABLE", "true".as_ref());
                set("__GL_SHADER_DISK_CACHE", "0".as_ref());
            }
        }
        self.clear_env = true;
        let mut env: Vec<(OsString, OsString)> = broker
            .iter()
            .filter(|(k, _)| kept(k) && !ours.iter().any(|(o, _)| o == k))
            .cloned()
            .collect();
        env.extend(ours);
        self.env = env;
    }
}

impl Program {
    /// Holds a drawer that takes its seat from seatd to seatd's backend of
    /// libseat, `LIBSEAT_BACKEND=seatd`, and passes on the `SEATD_SOCK`
    /// of `broker`, the broker's own environment, when it names one, so
    /// the drawer finds the socket the broker found. The drawer is in no
    /// logind session of its own, and libseat's logind backend would take
    /// another session there, such as a user's login on another VT.
    ///
    /// References:
    /// - ADR-1400 D3, the note on direct mode under logind: outside a
    ///   session of its own, vtium holds libseat to seatd.
    pub fn seatd(&mut self, broker: &[(OsString, OsString)]) {
        self.env
            .retain(|(k, _)| k != "LIBSEAT_BACKEND" && k != "SEATD_SOCK");
        self.env.push(("LIBSEAT_BACKEND".into(), "seatd".into()));
        if let Some((k, v)) = broker.iter().find(|(k, _)| k == "SEATD_SOCK") {
            self.env.push((k.clone(), v.clone()));
        }
    }

    /// Holds a drawer that takes its seat from logind to logind's backend
    /// of libseat, `LIBSEAT_BACKEND=logind`, and gives it the variables of
    /// `session`, the environment of the greeter session that the broker
    /// opened for it: libseat takes the session named by
    /// `XDG_SESSION_ID`, so the drawer takes control of its own session
    /// and of no other. Of `session`, only the `XDG_` variables pass, those
    /// that `pam_systemd` sets.
    ///
    /// References:
    /// - ADR-1400 D4, "Seat mode under the split": under logind the drawer
    ///   takes `XDG_SESSION_ID` from its greeter session's environment.
    pub fn logind(&mut self, session: &[(OsString, OsString)]) {
        self.env.retain(|(k, _)| {
            k != "LIBSEAT_BACKEND" && k != "SEATD_SOCK" && !k.as_bytes().starts_with(b"XDG_")
        });
        self.env.push(("LIBSEAT_BACKEND".into(), "logind".into()));
        self.env.extend(
            session
                .iter()
                .filter(|(k, _)| k.as_bytes().starts_with(b"XDG_"))
                .cloned(),
        );
    }

    /// Gives the drawer the interval of systemd's watchdog, which watches
    /// the broker, under [`vtium::survive::notify::DRAWER_WATCHDOG`], so
    /// the drawer's loop tells the broker at half of it that it turns.
    pub fn watched(&mut self, interval: std::time::Duration) {
        self.env.push((
            vtium::survive::notify::DRAWER_WATCHDOG.into(),
            interval.as_micros().to_string().into(),
        ));
    }
}

/// The environment variables through which systemd talks to the unit's
/// main process. The broker is that process, so the drawer never sees
/// them: it never tells systemd it is ready or that it runs, and it takes
/// no descriptor from systemd's store. The broker gives the drawer the
/// watchdog's interval under a name of vtium's own
/// ([`vtium::survive::notify::DRAWER_WATCHDOG`]).
const SYSTEMD_ONLY: [&str; 6] = [
    "NOTIFY_SOCKET",
    "LISTEN_FDS",
    "LISTEN_PID",
    "LISTEN_FDNAMES",
    "WATCHDOG_USEC",
    "WATCHDOG_PID",
];

/// Starts `program` as the drawer, as `account`, with `theirs`, the
/// drawer's end of the socket, on its descriptor 3. `root` says the broker
/// runs as root, so the bounding set must empty; a broker without root,
/// as in a test, cannot empty it and has no capability to keep from the
/// drawer.
pub fn spawn(
    program: &Program,
    account: &Account,
    theirs: OwnedFd,
    root: bool,
) -> io::Result<Started> {
    let mut command = Command::new(&program.path);
    command.arg0(&program.arg0).args(&program.args);
    if program.clear_env {
        command.env_clear();
    }
    for name in SYSTEMD_ONLY {
        command.env_remove(name);
    }
    command.envs(program.env.iter().map(|(k, v)| (k, v)));
    vtium_platform::drawer::spawn(
        command,
        (account.uid, account.gid),
        account.groups.as_deref(),
        theirs,
        root,
    )
}

/// The drawer's first steps after the exec: it makes itself not dumpable,
/// takes the broker's socket from descriptor 3, and tells the broker it
/// runs. vtium calls it once, at the start of a process that runs as the
/// drawer.
pub fn begin() -> io::Result<Link> {
    rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)?;
    let mut passed = vtium_platform::take_passed(1)?;
    let fd = passed
        .pop()
        .ok_or_else(|| io::Error::other(words::ROOT_PROCESS_PASSED_SOCKET))?;
    let link = Link::passed(fd)?;
    link.request(&Request::Ready)?;
    Ok(link)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]
mod tests {
    use super::*;

    /// The drawer's command line is [`DRAWER`], the VT's number, the
    /// drawer's mode and then the broker's own arguments, run from
    /// `/proc/self/exe`.
    #[test]
    fn the_drawer_runs_vtiums_own_binary_with_the_brokers_arguments() {
        for (mode, word) in [
            (Mode::Direct, "direct"),
            (Mode::Seatd, "seatd"),
            (Mode::Logind, "logind"),
        ] {
            let program = Program::vtium("vtium".into(), 3, mode, &["--vt=tty3".into()]);
            assert_eq!(program.path, PathBuf::from("/proc/self/exe"));
            assert_eq!(
                program.args,
                [
                    OsString::from("drawer"),
                    "3".into(),
                    word.into(),
                    "--vt=tty3".into()
                ]
            );
            assert_eq!(Mode::from_word(std::ffi::OsStr::new(word)), Some(mode));
        }
        for bad in ["", "Logind", "Seatd", "--vt=tty3"] {
            assert_eq!(Mode::from_word(std::ffi::OsStr::new(bad)), None, "{bad}");
        }
    }

    /// A drawer that takes its seat from seatd is held to seatd's backend
    /// of libseat, since it is in no logind session of its own, and keeps
    /// the broker's `SEATD_SOCK`, so it finds the socket the broker found.
    /// A drawer in direct mode gets neither.
    #[test]
    fn a_drawer_under_seatd_is_held_to_seatd() {
        let mut broker = ROOT_SHELL.to_vec();
        broker.extend([
            ("SEATD_SOCK", "/run/other-seatd.sock"),
            ("LIBSEAT_BACKEND", "logind"),
        ]);
        let mut program = Program::vtium("vtium".into(), 3, Mode::Seatd, &[]);
        program.as_account("vtium", Path::new("/"), None, &os_env(&broker));
        program.seatd(&os_env(&broker));
        let env = seen(&program, &broker);
        let value = |name: &str| env.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
        assert_eq!(value("LIBSEAT_BACKEND"), Some("seatd"));
        assert_eq!(value("SEATD_SOCK"), Some("/run/other-seatd.sock"));
        let mut program = Program::vtium("vtium".into(), 3, Mode::Direct, &[]);
        program.as_account("vtium", Path::new("/"), None, &os_env(&broker));
        let env = seen(&program, &broker);
        let value = |name: &str| env.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
        assert_eq!(value("LIBSEAT_BACKEND"), None);
        assert_eq!(value("SEATD_SOCK"), None);
    }

    /// A drawer that takes its seat from logind is held to logind's
    /// backend of libseat and gets its greeter session's `XDG_` variables,
    /// `XDG_SESSION_ID` among them, and none of the session's other
    /// variables. A seatd socket that the broker's environment names does
    /// not reach it.
    #[test]
    fn a_drawer_under_logind_takes_its_greeter_sessions_variables() {
        let mut broker = ROOT_SHELL.to_vec();
        broker.extend([
            ("SEATD_SOCK", "/run/other-seatd.sock"),
            ("LIBSEAT_BACKEND", "seatd"),
            ("XDG_SESSION_ID", "c1"),
        ]);
        let session = os_env(&[
            ("XDG_SESSION_ID", "c4"),
            ("XDG_SEAT", "seat0"),
            ("XDG_VTNR", "3"),
            ("XDG_SESSION_CLASS", "greeter"),
            ("XDG_RUNTIME_DIR", "/run/user/969"),
            ("LANG", "C"),
            ("MAIL", "/var/mail/vtium"),
        ]);
        let mut program = Program::vtium("vtium".into(), 3, Mode::Logind, &[]);
        program.as_account("vtium", Path::new("/"), None, &os_env(&broker));
        program.logind(&session);
        let env = seen(&program, &broker);
        let value = |name: &str| env.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
        assert_eq!(value("LIBSEAT_BACKEND"), Some("logind"));
        assert_eq!(value("XDG_SESSION_ID"), Some("c4"));
        assert_eq!(value("XDG_SEAT"), Some("seat0"));
        assert_eq!(value("XDG_VTNR"), Some("3"));
        assert_eq!(value("XDG_SESSION_CLASS"), Some("greeter"));
        assert_eq!(value("XDG_RUNTIME_DIR"), Some("/run/user/969"));
        assert_eq!(value("SEATD_SOCK"), None);
        assert_eq!(value("MAIL"), None);
        assert_eq!(value("LANG"), Some("en_US.UTF-8"), "the broker's locale");
    }

    /// The user running the tests, as the drawer's account.
    fn me() -> Account {
        Account {
            uid: rustix::process::getuid().as_raw(),
            gid: rustix::process::getgid().as_raw(),
            groups: None,
        }
    }

    /// An empty folder of the test's own under the system's temporary
    /// folder, removed when the guard drops.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let dir =
                std::env::temp_dir().join(format!("vtium-broker-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Sets the process's umask to `mask` until the guard drops, then
    /// puts back the umask it found.
    struct Umask(rustix::fs::Mode);

    impl Umask {
        fn set(mask: u32) -> Umask {
            Umask(rustix::process::umask(rustix::fs::Mode::from_raw_mode(
                mask,
            )))
        }
    }

    impl Drop for Umask {
        fn drop(&mut self) {
            rustix::process::umask(self.0);
        }
    }

    /// `list` as the environment of a process, as `std::env::vars_os`
    /// gives it.
    fn os_env(list: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        list.iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect()
    }

    /// The environment `program` gives the drawer over a broker whose own
    /// environment is `broker`: what the drawer would see.
    fn seen(program: &Program, broker: &[(&str, &str)]) -> Vec<(String, String)> {
        let mut env: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
        if !program.clear_env {
            env.extend(
                broker
                    .iter()
                    .filter(|(k, _)| !SYSTEMD_ONLY.contains(k))
                    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
            );
        }
        for (k, v) in &program.env {
            env.insert(
                k.to_string_lossy().into_owned(),
                v.to_string_lossy().into_owned(),
            );
        }
        env.into_iter().collect()
    }

    /// The environment of a broker started from a root shell: root's own
    /// folders, the shell's desktop session, sudo's record of who ran it,
    /// systemd's socket, and what the drawer needs.
    const ROOT_SHELL: [(&str, &str); 25] = [
        ("HOME", "/root"),
        ("USER", "root"),
        ("LOGNAME", "root"),
        ("MAIL", "/var/mail/root"),
        ("XDG_RUNTIME_DIR", "/run/user/0"),
        ("XDG_CONFIG_HOME", "/root/.config"),
        ("XDG_CACHE_HOME", "/root/.cache"),
        ("XDG_DATA_HOME", "/root/.local/share"),
        ("XDG_STATE_HOME", "/root/.local/state"),
        ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1000/bus"),
        ("SSH_AUTH_SOCK", "/run/user/1000/ssh-agent.socket"),
        ("DISPLAY", ":0"),
        ("WAYLAND_DISPLAY", "wayland-0"),
        ("SUDO_USER", "someone"),
        ("SUDO_UID", "1000"),
        ("SUDO_COMMAND", "/usr/bin/vtium"),
        ("NOTIFY_SOCKET", "/run/systemd/notify"),
        ("LD_PRELOAD", "/root/preload.so"),
        ("PATH", "/usr/bin:/bin"),
        ("TERM", "linux"),
        ("LANG", "en_US.UTF-8"),
        ("LC_TIME", "C"),
        ("MESA_LOADER_DRIVER_OVERRIDE", "iris"),
        ("MESA_SHADER_CACHE_DIR", "/root/.cache/mesa_shader_cache"),
        ("VK_ICD_FILENAMES", "/usr/share/vulkan/icd.d/intel_icd.json"),
    ];

    /// The drawer runs with the environment of its own account: its home
    /// folder and its name, and only the variables of the broker's
    /// environment that it needs, such as the locale and the GPU driver's
    /// settings. Root's folders, the root shell's desktop session and
    /// sudo's record do not reach it. Each GPU driver finds its shader
    /// cache in the folder the broker made, and where the broker could
    /// not make one, each driver's disk cache is off.
    ///
    /// References:
    /// - ADR-1304 D20: the drivers' variables, and the cache turned off
    ///   where the folder cannot be made.
    #[test]
    fn the_drawer_runs_with_its_accounts_home_and_the_drivers_cache_folder() {
        let pairs = |list: &[(&str, &str)]| -> Vec<(String, String)> {
            list.iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect()
        };
        let kept = [
            ("LANG", "en_US.UTF-8"),
            ("LC_TIME", "C"),
            ("MESA_LOADER_DRIVER_OVERRIDE", "iris"),
            ("PATH", "/usr/bin:/bin"),
            ("TERM", "linux"),
            ("VK_ICD_FILENAMES", "/usr/share/vulkan/icd.d/intel_icd.json"),
        ];
        let mut program = Program::vtium("vtium".into(), 3, Mode::Direct, &[]);
        program.as_account(
            "vtium",
            Path::new("/"),
            Some(Path::new("/var/cache/vtium/gpu")),
            &os_env(&ROOT_SHELL),
        );
        let mut want = pairs(&kept);
        want.extend(pairs(&[
            ("HOME", "/"),
            ("LOGNAME", "vtium"),
            ("MESA_SHADER_CACHE_DIR", "/var/cache/vtium/gpu"),
            ("USER", "vtium"),
            ("__GL_SHADER_DISK_CACHE_PATH", "/var/cache/vtium/gpu"),
        ]));
        want.sort();
        assert_eq!(seen(&program, &ROOT_SHELL), want);
        let mut program = Program::vtium("vtium".into(), 3, Mode::Direct, &[]);
        program.as_account("vtium", Path::new("/"), None, &os_env(&ROOT_SHELL));
        let mut want = pairs(&kept);
        want.extend(pairs(&[
            ("HOME", "/"),
            ("LOGNAME", "vtium"),
            // the root shell's own choice of folder, which the account
            // could not write anyway, and which the driver ignores while
            // its cache is off
            ("MESA_SHADER_CACHE_DIR", "/root/.cache/mesa_shader_cache"),
            ("MESA_SHADER_CACHE_DISABLE", "true"),
            ("USER", "vtium"),
            ("__GL_SHADER_DISK_CACHE", "0"),
        ]));
        want.sort();
        assert_eq!(seen(&program, &ROOT_SHELL), want);
    }

    /// Under systemd's watchdog, the drawer learns the watchdog's interval
    /// under vtium's own name, and none of systemd's variables for the
    /// watchdog, which name the broker (ADR-1500 D7, the note of
    /// 2026-11-29).
    #[test]
    fn a_watched_drawer_learns_the_interval_under_vtiums_own_name() {
        let mut broker = ROOT_SHELL.to_vec();
        broker.extend([("WATCHDOG_USEC", "30000000"), ("WATCHDOG_PID", "1")]);
        let mut program = Program::vtium("vtium".into(), 3, Mode::Direct, &[]);
        program.as_account("vtium", Path::new("/"), None, &os_env(&broker));
        program.watched(std::time::Duration::from_secs(30));
        let env = seen(&program, &broker);
        let value = |name: &str| env.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
        assert_eq!(
            value(vtium::survive::notify::DRAWER_WATCHDOG),
            Some("30000000")
        );
        assert_eq!(value("WATCHDOG_USEC"), None);
        assert_eq!(value("WATCHDOG_PID"), None);
        assert_eq!(value("NOTIFY_SOCKET"), None);
    }

    /// The drawer that the broker starts sees the environment that
    /// [`Program::as_account`] gives it, and nothing of the broker's own
    /// environment besides: a shell run as the drawer writes its
    /// environment to a file. The broker's environment is the test's
    /// [`ROOT_SHELL`], so the test does not depend on the environment it
    /// runs in, and none of the test runner's own variables may reach the
    /// shell either.
    #[test]
    fn a_started_drawer_sees_its_accounts_environment() {
        use rustix::net::{AddressFamily, SocketFlags, SocketType, socketpair};
        let folder = Folder::new("drawer-env");
        let out = folder.0.join("env");
        let mut program = Program {
            path: PathBuf::from("/bin/sh"),
            arg0: "sh".into(),
            args: vec![
                "-c".into(),
                "env > \"$1\"".into(),
                "sh".into(),
                out.clone().into(),
            ],
            clear_env: false,
            env: Vec::new(),
        };
        program.as_account(
            "vtium-test",
            Path::new("/home-of-the-drawer"),
            Some(Path::new("/cache-of-the-drawer")),
            &os_env(&ROOT_SHELL),
        );
        let (_ours, theirs) = socketpair(
            AddressFamily::UNIX,
            SocketType::STREAM,
            SocketFlags::CLOEXEC,
            None,
        )
        .unwrap();
        let started = spawn(&program, &me(), theirs, false).unwrap();
        use std::os::fd::AsFd;
        rustix::process::waitid(
            rustix::process::WaitId::PidFd(started.pidfd.as_fd()),
            rustix::process::WaitIdOptions::EXITED,
        )
        .unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        for want in [
            "HOME=/home-of-the-drawer",
            "USER=vtium-test",
            "LOGNAME=vtium-test",
            "MESA_SHADER_CACHE_DIR=/cache-of-the-drawer",
            "__GL_SHADER_DISK_CACHE_PATH=/cache-of-the-drawer",
            "PATH=/usr/bin:/bin",
            "LANG=en_US.UTF-8",
            "LC_TIME=C",
            "MESA_LOADER_DRIVER_OVERRIDE=iris",
            "VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/intel_icd.json",
        ] {
            assert!(lines.contains(&want), "{want} in {lines:#?}");
        }
        // the variables that the shell itself sets
        let shells = ["PWD", "SHLVL", "_", "OLDPWD"];
        let set = [
            "HOME",
            "USER",
            "LOGNAME",
            "MESA_SHADER_CACHE_DIR",
            "__GL_SHADER_DISK_CACHE_PATH",
        ];
        for line in &lines {
            let name = line.split('=').next().unwrap_or(line);
            assert!(
                set.contains(&name) || shells.contains(&name) || kept(name.as_ref()),
                "{name} reached the drawer: {lines:#?}"
            );
        }
        for (name, _) in ROOT_SHELL {
            if !set.contains(&name) && !kept(name.as_ref()) {
                assert!(
                    !lines.iter().any(|l| l.starts_with(&format!("{name}="))),
                    "{name} in {lines:#?}"
                );
            }
        }
    }

    /// The VT unit asks systemd for the cache folder that vtium makes
    /// itself where systemd is absent: systemd makes a system unit's
    /// `CacheDirectory=` under `/var/cache` and names it in
    /// `CACHE_DIRECTORY`, and the broker then uses the same folder.
    ///
    /// References:
    /// - ADR-1304 D20, "the cache folder": with systemd the unit sets `CacheDirectory=vtium`, and without it vtium makes `/var/cache/vtium` itself.
    #[test]
    fn the_unit_s_cache_folder_is_the_one_vtium_makes_without_systemd() {
        let unit = include_str!("../../install/vtium@.service");
        let named: Vec<&str> = unit
            .lines()
            .filter_map(|l| l.strip_prefix("CacheDirectory="))
            .collect();
        let [name] = named.as_slice() else {
            panic!("one CacheDirectory= in the unit: {named:?}");
        };
        let env = [(
            OsString::from("CACHE_DIRECTORY"),
            OsString::from(format!("/var/cache/{name}")),
        )];
        assert_eq!(cache_root(&env), Path::new(CACHE));
        assert_eq!(cache_root(&[]), Path::new(CACHE));
    }

    /// The broker makes the folder for the GPU driver's shader cache inside
    /// vtium's cache folder, which it makes first where it is missing. The
    /// folder belongs to the account that draws, and only that account
    /// can read or write it. A second start keeps what the folder holds.
    /// A folder that is a symbolic link is not used.
    ///
    /// References:
    /// - ADR-1304 D20: the folder, its owner and mode, and the symbolic link.
    #[test]
    fn the_shader_cache_folder_belongs_to_the_account_that_draws() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        // a umask as strict as an administrator's root shell may set, so
        // the modes come from vtium and not from the runner's umask
        let _umask = Umask::set(0o077);
        let folder = Folder::new("gpu-cache");
        let root = folder.0.join("vtium");
        let gpu = gpu_cache(&root, me().uid, &me()).unwrap();
        assert_eq!(gpu, root.join("gpu"));
        let made = std::fs::symlink_metadata(&gpu).unwrap();
        assert!(made.is_dir());
        assert_eq!(made.permissions().mode() & 0o7777, 0o700);
        assert_eq!((made.uid(), made.gid()), (me().uid, me().gid));
        assert_eq!(
            std::fs::metadata(&root).unwrap().permissions().mode() & 0o7777,
            0o755
        );
        std::fs::write(gpu.join("entry"), "compiled").unwrap();
        std::fs::set_permissions(&gpu, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(gpu_cache(&root, me().uid, &me()).unwrap(), gpu);
        assert!(gpu.join("entry").exists(), "the cache kept");
        assert_eq!(
            std::fs::metadata(&gpu).unwrap().permissions().mode() & 0o7777,
            0o700
        );
    }

    /// A `gpu` that is a symbolic link could point the owner and the mode
    /// that the broker sets at any folder, so the broker refuses it and
    /// leaves the folder it points at as it was: its mode, its owner and
    /// what it holds.
    ///
    /// References:
    /// - ADR-1304 D20: the symbolic link.
    #[test]
    fn a_shader_cache_folder_that_is_a_symbolic_link_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("gpu-cache-link");
        let target = folder.0.join("elsewhere");
        std::fs::create_dir(&target).unwrap();
        std::fs::write(target.join("entry"), "kept").unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o750)).unwrap();
        let root = folder.0.join("vtium");
        std::fs::create_dir(&root).unwrap();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink(&target, root.join("gpu")).unwrap();
        let e = gpu_cache(&root, me().uid, &me()).unwrap_err();
        assert!(e.to_string().contains("symbolic link"), "{e}");
        assert_eq!(
            std::fs::metadata(&target).unwrap().permissions().mode() & 0o7777,
            0o750
        );
        assert_eq!(
            std::fs::read_to_string(target.join("entry")).unwrap(),
            "kept"
        );
        assert!(
            std::fs::symlink_metadata(root.join("gpu"))
                .unwrap()
                .is_symlink()
        );
    }

    /// Only root may own vtium's cache folder or write to it. Another
    /// account that could write there could put a `gpu` of its own choosing
    /// there between the broker's checks, which the broker would then give to
    /// the account that draws. So the broker refuses a cache folder that
    /// another account owns, or that its group or other accounts can
    /// write, and makes nothing inside it. A test runs without root, so
    /// the test's own account stands for root, and another user id for
    /// the account that is not root.
    #[test]
    fn a_cache_folder_that_another_account_owns_or_can_write_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("gpu-cache-open");
        let root = folder.0.join("vtium");
        std::fs::create_dir(&root).unwrap();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
        let e = gpu_cache(&root, me().uid.wrapping_add(1), &me()).unwrap_err();
        assert!(e.to_string().contains("belongs to"), "{e}");
        for mode in [0o775, 0o757, 0o777] {
            std::fs::set_permissions(&root, std::fs::Permissions::from_mode(mode)).unwrap();
            let e = gpu_cache(&root, me().uid, &me()).unwrap_err();
            assert!(e.to_string().contains("can write"), "{mode:o}: {e}");
        }
        assert!(!root.join("gpu").exists());
    }

    /// vtium's cache folder must let other accounts enter it, since the
    /// account that draws reaches `gpu` through it. The broker refuses an
    /// existing cache folder that other accounts cannot enter, and makes
    /// nothing inside it.
    #[test]
    fn a_cache_folder_that_others_cannot_enter_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("gpu-cache-closed");
        let root = folder.0.join("vtium");
        std::fs::create_dir(&root).unwrap();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        let e = gpu_cache(&root, me().uid, &me()).unwrap_err();
        assert!(e.to_string().contains("cannot enter"), "{e}");
        assert!(!root.join("gpu").exists());
    }

    /// The broker gives the open `gpu` folder to the account that draws
    /// only when the folder belongs to the broker, which just made it, or
    /// already to that account. A folder that a third account owns is
    /// one the broker did not make.
    #[test]
    fn only_a_gpu_folder_of_the_broker_or_the_account_is_given_away() {
        let folder = Folder::new("gpu-cache-taken");
        let fd = rustix::fs::open(
            &folder.0,
            rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::DIRECTORY,
            rustix::fs::Mode::empty(),
        )
        .unwrap();
        let mine = me().uid;
        let other = |uid: u32| Account { uid, ..me() };
        assert_eq!(taken(&fd, mine, &other(mine.wrapping_add(1))), Ok(()));
        assert_eq!(taken(&fd, mine.wrapping_add(1), &me()), Ok(()));
        assert_eq!(
            taken(&fd, mine.wrapping_add(1), &other(mine.wrapping_add(2))),
            Err(mine)
        );
    }

    /// A `gpu` folder that another account owns holds what that account's
    /// driver wrote, so the broker empties it before the account that
    /// draws takes it. A test runs without root, so it stands for the
    /// change of account with an account it cannot give the folder to:
    /// the old entry is gone, and giving the folder away then fails.
    #[test]
    fn a_shader_cache_folder_of_another_account_is_emptied() {
        let folder = Folder::new("gpu-cache-other");
        let root = folder.0.join("vtium");
        let gpu = gpu_cache(&root, me().uid, &me()).unwrap();
        std::fs::create_dir_all(gpu.join("ab")).unwrap();
        std::fs::write(gpu.join("ab").join("entry"), "compiled").unwrap();
        let other = Account {
            uid: me().uid.wrapping_add(1),
            ..me()
        };
        let given = gpu_cache(&root, me().uid, &other);
        assert!(!gpu.join("ab").exists(), "the other account's entries");
        if rustix::process::geteuid().is_root() {
            assert!(given.is_ok(), "{given:?}");
        } else {
            assert!(given.is_err(), "{given:?}");
        }
    }

    /// The lookup finds an account every system has, with its own group
    /// among its groups, and finds none for a name nobody uses.
    #[test]
    fn the_lookup_finds_an_account_and_its_groups() {
        let root = lookup("root").unwrap();
        assert_eq!((root.uid, root.gid), (0, 0));
        assert!(root.groups.unwrap().contains(&0));
        assert_eq!(lookup("vtium-no-such-account"), None);
        assert_eq!(lookup("a\0b"), None);
    }
}
