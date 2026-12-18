//! How the console starts the font helper, and how it checks the helper's
//! program and the account the helper runs as.

use std::ffi::OsString;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command as Process;
use std::sync::Arc;

use rustix::fs::{FileType, Mode, OFlags};

use vtium_settings::batch::{Batch, Entry};

use crate::config::Config;
use crate::config::keys::FONT_HELPER;

use super::sandbox::sandbox_args;
use super::wire::{ACTIVE, ACTIVE_BYTES_MAX, ACTIVE_PATH_MAX, REQUEST_MAGIC, len32, put32};
use super::words;

/// The helper's program vtium is built with, `font-helper`'s default, set
/// at build time with `VTIUM_FONT_HELPER`: the key table's.
pub const PROGRAM: &str = vtium_settings::keys::HELPER_PROGRAM;

/// The account the helper runs as when the console is root: `nobody`,
/// its uid and gid read from `passwd`.
pub fn nobody(passwd: &str) -> Option<(u32, u32)> {
    passwd.lines().find_map(|line| {
        let mut fields = line.split(':');
        (fields.next() == Some("nobody")).then_some(())?;
        let _password = fields.next()?;
        let uid = fields.next()?.parse().ok()?;
        let gid = fields.next()?.parse().ok()?;
        (uid != 0 && gid != 0).then_some((uid, gid))
    })
}

/// How to start the helper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// The uid and gid to run as; `None` keeps the console's.
    pub account: Option<(u32, u32)>,
}

impl Command {
    /// `program`, the font helper's own program, with no argument yet, as
    /// `nobody` when the console is root; an error as root with no
    /// `nobody` in `/etc/passwd`, since the helper never runs as root.
    pub fn system(program: &Path) -> Result<Command, String> {
        let account = if rustix::process::geteuid().is_root() {
            let passwd = std::fs::read_to_string("/etc/passwd")
                .map_err(|e| words::cannot_read_etc_passwd(&e))?;
            Some(nobody(&passwd).ok_or(words::ETC_PASSWD_HAS_USER)?)
        } else {
            None
        };
        Ok(Command {
            program: program.to_owned(),
            args: Vec::new(),
            account,
        })
    }
}

/// The helper's program, opened once, and the command each start runs it
/// with. Every helper starts from the opened file, so a package upgrade
/// that renames a new program into place reaches a console only when the
/// console starts again, and an old console never talks to a new helper.
#[derive(Clone, Debug)]
pub struct Launcher {
    pub(super) command: Command,
    program: Arc<OwnedFd>,
    /// The active fonts' request, which each helper is sent first; `None`
    /// sends none, for a test's stand-in helper.
    pub(super) active: Option<Arc<[u8]>>,
    /// The account whose files pass the trust rule beside root's in the
    /// active fonts' request ([`Launcher::with_active`]).
    owner: u32,
    /// Whether each helper is asked first to say as it reads each source
    /// of the frit ([`Launcher::telling_reads`]); off for a test's
    /// stand-in helper, whose requests a test reads byte for byte.
    pub(super) tells_reads: bool,
}

/// The request that names the active fonts to the helper: `owner`, whose
/// files pass the trust rule beside root's, and each path `batch` lists,
/// in the helper's layout (vtium-font-helper's `serve/wire.rs`). The helper refuses
/// the whole request over one path that is not absolute UTF-8, holds a NUL
/// byte or is too long, and then exits, so such a path is left out here
/// and the other active fonts still reach the helper. The paths stop
/// before they would pass the helper's bound, which a merged batch within
/// its own bound never reaches.
pub(super) fn active_request(owner: u32, batch: &Batch) -> Vec<u8> {
    let mut paths = Vec::new();
    let mut total = 0usize;
    for Entry::Path(path) in batch.entries() {
        let Some(text) = path
            .to_str()
            .filter(|t| t.starts_with('/') && !t.contains('\0') && t.len() <= ACTIVE_PATH_MAX)
        else {
            continue;
        };
        total = total.saturating_add(text.len());
        if total > ACTIVE_BYTES_MAX {
            break;
        }
        paths.push(text);
    }
    let mut out = REQUEST_MAGIC.to_vec();
    put32(&mut out, ACTIVE);
    put32(&mut out, owner);
    put32(&mut out, len32(paths.len()));
    for path in paths {
        put32(&mut out, len32(path.len()));
        out.extend_from_slice(path.as_bytes());
    }
    out
}

impl Launcher {
    /// Opens `command`'s program ([`open_program`]), for the account vtium
    /// runs as.
    pub fn open(command: Command) -> Result<Launcher, String> {
        let me = rustix::process::geteuid().as_raw();
        let program = open_program(&command.program, me)?;
        Ok(Launcher {
            command,
            program: Arc::new(program),
            active: None,
            owner: me,
            tells_reads: false,
        })
    }

    /// The helper `config` names, `font-helper`, opened, with the font
    /// folders `font-paths` lists in place of the build's, and told the
    /// active fonts: the batch of the console's gate
    /// ([`crate::font::gate`]), under the account vtium runs as.
    ///
    /// References:
    /// - ADR-1200 D25: `font-paths` names the font folders.
    /// - ADR-1205 D4: the helper draws only from the active fonts.
    pub fn configured(config: &Config) -> Result<Launcher, String> {
        Self::for_batch(config, &crate::font::gate().batch)
    }

    /// Starts the same helper with a specific list of active fonts. The
    /// configuration check includes the fonts a draft activates.
    pub(crate) fn for_batch(config: &Config, batch: &Batch) -> Result<Launcher, String> {
        let mut command = Command::system(&program(config))?;
        command.args.extend(font_dirs(config));
        command.args.extend(sandbox_args(config));
        let launcher = Launcher::open(command)?;
        let owner = launcher.owner();
        Ok(launcher.with_active(owner, batch).telling_reads())
    }

    /// This launcher, asking each helper it starts to say as it begins
    /// to read each source of the frit and when the read is over. The
    /// first read of a large font set can take seconds on a slow machine,
    /// and the console then sees that the helper is working, not hung.
    ///
    /// References:
    /// - ADR-1200 D15, its note of 2026-12-02: a source being read is
    ///   given the general bound, even while a console's output waits.
    #[must_use]
    pub fn telling_reads(mut self) -> Launcher {
        self.tells_reads = true;
        self
    }

    /// This launcher, telling each helper it starts that the fonts `batch`
    /// lists are the active ones, and that `owner`'s files pass the trust
    /// rule beside root's. `owner` is the account vtium runs as: root, or
    /// the account of a test or a run by hand, which the helper runs as
    /// too. The helper draws from no other font file.
    ///
    /// References:
    /// - ADR-1205 D4: vtium draws only from the active resources, and an unprivileged vtium accepts its own account's files.
    pub fn with_active(mut self, owner: u32, batch: &Batch) -> Launcher {
        self.active = Some(active_request(owner, batch).into());
        self.owner = owner;
        self
    }

    /// The account whose files pass the trust rule beside root's in the
    /// active fonts' request: the one [`Launcher::with_active`] was last
    /// given, else the account vtium runs as.
    pub fn owner(&self) -> u32 {
        self.owner
    }

    /// The request naming the active fonts that each helper this launcher
    /// starts is sent first; `None` when it sends none.
    pub fn active(&self) -> Option<&[u8]> {
        self.active.as_deref()
    }

    /// This launcher, starting each helper with the console's `locale`
    /// (`--locale`), so that the helper picks the built-in font the console
    /// draws, which in a zh, ja or ko locale is Unifont at every height.
    ///
    /// References:
    /// - ADR-1200 D7: the built-in font for a cell height and locale.
    /// - ADR-1204 D5: the built-in font draws the text of a set whose text
    ///   font is missing.
    pub fn with_locale(mut self, locale: &str) -> Launcher {
        self.command
            .args
            .extend([OsString::from("--locale"), OsString::from(locale)]);
        self
    }

    /// The arguments each helper starts with, for a test.
    #[cfg(test)]
    pub(crate) fn args(&self) -> &[OsString] {
        &self.command.args
    }

    /// The process that starts a helper: the opened program, through
    /// `/proc/self/fd`, which the kernel lets a process read as any
    /// account, with the program's path as its name.
    pub fn process(&self) -> Process {
        let c = &self.command;
        let mut process = Process::new(format!("/proc/self/fd/{}", self.program.as_raw_fd()));
        process
            .arg0(&c.program)
            .args(&c.args)
            .env_clear()
            .current_dir("/")
            .process_group(0);
        if let Some((uid, gid)) = c.account {
            // std drops the supplementary groups before setuid when root
            process.uid(uid).gid(gid);
        }
        process
    }

    /// Checks that the helper started as `pid` holds the account the
    /// console dropped it to, read back from its `/proc/<pid>/status` once
    /// it runs. std drops the supplementary
    /// groups before it sets the uid, but goes on when the kernel refuses
    /// it that, so a console without the capability to change its groups
    /// would start a helper holding root's groups. A helper whose four
    /// uids are not the account's uid, whose four gids are not its gid, or
    /// that holds any supplementary group is refused. A console that keeps
    /// its own account checks nothing, since the helper holds what the
    /// console holds.
    pub fn dropped(&self, pid: u32) -> Result<(), String> {
        let Some(account) = self.command.account else {
            return Ok(());
        };
        let status = std::fs::read_to_string(format!("/proc/{pid}/status"))
            .map_err(|e| words::cannot_read_font_helpers(pid, &e))?;
        holds_account(&status, account)
    }

    /// Why a start failed with `e`. vtium starts the helper from the file it
    /// opened, through `/proc/self/fd`, so the message says `/proc` must be
    /// mounted: with `/proc` unmounted the start fails there, not at the
    /// program's path.
    pub fn failed(&self, e: &std::io::Error) -> String {
        words::cannot_start_font_helper(self.command.program.display(), e)
    }
}

/// The ids a `/proc/<pid>/status` line names after its `key`, such as
/// `Uid:`'s real, effective, saved and filesystem uids, or `Groups:`'s
/// supplementary groups; `None` when the line is missing or a field is not
/// a number.
pub(super) fn status_ids(status: &str, key: &str) -> Option<Vec<u32>> {
    let line = status.lines().find_map(|l| l.strip_prefix(key))?;
    line.split_whitespace().map(|id| id.parse().ok()).collect()
}

/// Whether `status`, a helper's `/proc/<pid>/status`, shows it holding
/// `(uid, gid)` alone: each of its four uids `uid`, each of its four gids
/// `gid`, and no supplementary group. Says why not.
pub(super) fn holds_account(status: &str, (uid, gid): (u32, u32)) -> Result<(), String> {
    let ids = |key: &str| status_ids(status, key).ok_or_else(|| words::helpers_ids_do_read(key));
    let (uids, gids, groups) = (ids("Uid:")?, ids("Gid:")?, ids("Groups:")?);
    if uids.len() != 4 || uids.iter().any(|&u| u != uid) {
        return Err(words::helper_runs_uids_alone(&uids, uid));
    }
    if gids.len() != 4 || gids.iter().any(|&g| g != gid) {
        return Err(words::helper_runs_gids_alone(&gids, gid));
    }
    if !groups.is_empty() {
        return Err(words::helper_holds_supplementary_groups(&groups, uid));
    }
    Ok(())
}

/// The options that hand the helper the folders `font-paths` lists, a
/// `--font-dir` before each, in their order; none when it is unset, so
/// the helper searches the build's list (ADR-1200 D25).
pub fn font_dirs(config: &Config) -> Vec<OsString> {
    config
        .text(&crate::config::keys::FONT_PATHS)
        .map(|paths| {
            paths
                .split(':')
                .flat_map(|dir| [OsString::from("--font-dir"), OsString::from(dir)])
                .collect()
        })
        .unwrap_or_default()
}

/// The helper's program `config` names, `font-helper`.
pub fn program(config: &Config) -> PathBuf {
    PathBuf::from(config.text(&FONT_HELPER).unwrap_or(PROGRAM))
}

/// Opens the helper's program at `path` to start it from, close-on-exec
/// so no child keeps it and above stdio so no child's stdio replaces it,
/// and checks the opened file, so the file checked is the file that runs. It refuses a path that is not absolute, a file
/// that is not a regular file, and a file an account other than root or
/// `me`, the account vtium runs as, could change: one another account
/// owns, or that its group or others may write; and a setuid or setgid
/// file, which would run with its owner's or group's rights.
pub fn open_program(path: &Path, me: u32) -> Result<OwnedFd, String> {
    open_trusted(path, me, words::FONT_HELPER)
}

/// Opens and checks the program at `path` as [`open_program`] opens the
/// font helper's, for `vtium config` too, which runs vtium-config. `what`
/// names the program in the reasons, such as "the font helper".
pub fn open_trusted(path: &Path, me: u32, what: &str) -> Result<OwnedFd, String> {
    let name = path.display();
    if !path.is_absolute() {
        return Err(words::does_start_path_absolute(what, &name));
    }
    let opened = rustix::fs::open(path, OFlags::PATH | OFlags::CLOEXEC, Mode::empty())
        .map_err(|e| words::cannot_open(what, &name, e))?;
    // A descriptor from 0 to 2 would be replaced by a child's stdio before
    // its exec. Rust's runtime opens /dev/null on each of them that vtium
    // starts with closed, so this keeps that from mattering to the helper
    // if it ever stops.
    let file = rustix::io::fcntl_dupfd_cloexec(&opened, 3)
        .map_err(|e| words::cannot_prepare(what, &name, e))?;
    drop(opened);
    let stat = rustix::fs::fstat(&file)
        .map_err(|e| words::cannot_read_owner_permissions(what, &name, e))?;
    match refusal(
        FileType::from_raw_mode(stat.st_mode),
        stat.st_uid,
        stat.st_mode,
        me,
    ) {
        None => Ok(file),
        Some(why) => Err(words::does_start(what, &name, &why)),
    }
}

/// Why vtium refuses a helper program of `kind`, owned by `owner`, with
/// `mode`, when it runs as `me`; `None` when it does not.
pub(super) fn refusal(kind: FileType, owner: u32, mode: u32, me: u32) -> Option<String> {
    if kind != FileType::RegularFile {
        return Some(words::REGULAR_FILE.to_owned());
    }
    if mode & 0o6000 != 0 {
        // vtium drops to nobody before the exec, and the helper sets
        // no_new_privs only after it, so a setuid root helper runs as root
        return Some(words::setuid_setgid_mode(&mode & 0o7777));
    }
    if owner != 0 && owner != me {
        return Some(words::belongs_uid_which_neither(owner));
    }
    if mode & 0o022 != 0 {
        return Some(words::can_changed_group_other(&mode & 0o7777));
    }
    None
}
