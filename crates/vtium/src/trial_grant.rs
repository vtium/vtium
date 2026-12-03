//! The grant root writes for a live trial of a font that the batch does
//! not make active, as the console reads it and drops it, and the
//! candidate configuration root stages for a trial of vtium.conf.
//!
//! vtium-config's Use asks root, through `sudo vtium-config apply`, to let
//! this console try one font file or font set that the batch does not make
//! active. Root writes the grant as `/run/vtium/ttyN/trial-grant`
//! ([`vtium_settings::grant`]). The console takes such a trial only while
//! a grant names exactly that font, and reads the grant only through
//! descriptors it checks: the run directory and the file must each be
//! owned by root, and neither the group nor other users may write either.
//! The directory is opened without following a link, and the file is
//! opened inside it without following one, so the file the console reads
//! is the file it checked. A grant that fails any check grants nothing.
//!
//! A grant lasts as long as the trial it let run, and a kept trial keeps
//! it for the session. The console drops it at `back:`, when it switches
//! to another font, when a trial that no `keep:` answered reaches its
//! recovery limit, and when a session of the console ends: it removes the
//! file where it runs as root, and remembers the file it dropped, so a
//! drawing process that may not remove the file never takes it again.
//! vtium removes a grant left in its run directory when it starts, since
//! no trial runs then.
//!
//! The trial of a configuration reads its candidate through the same
//! check. `sudo vtium-config apply` stages the candidate's vtium.conf, and
//! its batch file when the draft has one, in `trial/` in the run
//! directory. The console takes the candidate only where the run
//! directory, `trial/` and each staged file are owned by root and neither
//! the group nor other users may write them, each opened without
//! following a link. A candidate that fails any check is no candidate.
//! vtium removes a `trial/` left in its run directory when it starts, and
//! never tries what it found there, since a trial that a crash ended
//! counts as reverted.
//!
//! References:
//! - ADR-1205 D4, its note of 2026-11-30: root grants a trial of a font that is not active, the grant ends with the trial, and a kept trial keeps it for the session.
//! - ADR-1401 D10: `trial/` holds a candidate that only root can write, and vtium applies it only when root owns it and no one else can write it.
//! - ADR-1401 D12, "A crash during a trial counts as a revert": vtium never applies a candidate it finds in `trial/` at start.

use std::io::Read;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use rustix::fs::{Mode, OFlags};
pub use vtium_settings::grant::Grant;
use vtium_settings::grant::{FILE, GRANT_MAX};

/// The folder in a VT's run directory where root stages the candidate of
/// a trial of vtium.conf.
pub const TRIAL_DIR: &str = "trial";

/// The candidate's vtium.conf in [`TRIAL_DIR`].
pub const TRIAL_CONF: &str = "vtium.conf";

/// The candidate's batch file in [`TRIAL_DIR`], which a draft that changes
/// no resource leaves out.
pub const TRIAL_BATCH: &str = "batch.conf";

/// A candidate configuration staged in a run directory's [`TRIAL_DIR`],
/// which passed the check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// The folder that holds the candidate's vtium.conf, which vtium reads
    /// as its configuration directory.
    pub dir: PathBuf,
    /// The candidate's batch file; `None` where none is staged, so the
    /// trial runs the installed batch.
    pub batch: Option<PathBuf>,
}

/// How many dropped grants the console remembers. Root writes each grant
/// as a new file, and the console drops one at the end of each trial, so
/// a few cover every grant a drawing process cannot remove.
const SPENT_MAX: usize = 8;

/// Which file a grant was read from: its device, its inode and the time
/// of its last change, so a grant root writes again, as a new file, reads
/// as new.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Id {
    dev: u64,
    ino: u64,
    ctime: (i64, u64),
}

/// A grant as the console read it, with the file it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub grant: Grant,
    pub id: Id,
}

/// The grants of this console's VT: where they are, who must own them,
/// and those the console dropped.
#[derive(Clone, Debug, Default)]
pub struct Grants {
    /// The VT's run directory, `None` where the console runs on no VT,
    /// which no grant reaches.
    dir: Option<PathBuf>,
    /// The account that must own the run directory and the grant: root,
    /// or the account a test runs as.
    owner: u32,
    /// The grants dropped, newest last.
    spent: Vec<Id>,
}

impl Grants {
    /// The grants in the run directory `dir`, owned by `owner`.
    pub fn new(dir: Option<PathBuf>, owner: u32) -> Grants {
        Grants {
            dir,
            owner,
            spent: Vec::new(),
        }
    }

    /// The grants of the VT numbered `vt`, under `/run/vtium`, which root
    /// owns.
    pub fn of_vt(vt: Option<u16>) -> Grants {
        let dir = vt.map(|n| Path::new(vtium_settings::grant::RUN_DIR).join(format!("tty{n}")));
        Grants::new(dir, 0)
    }

    /// The grant in the run directory, where one passes every check and
    /// was not dropped.
    pub fn read(&self) -> Option<Taken> {
        let dir = self.dir.as_deref()?;
        let read = read_checked(dir, self.owner)?;
        (!self.spent.contains(&read.id)).then_some(read)
    }

    /// Drops the grant read as `id`: the console never takes it again, and
    /// removes its file where it may and the file is still that grant.
    pub fn drop_grant(&mut self, id: Id) {
        if !self.spent.contains(&id) {
            if self.spent.len() >= SPENT_MAX {
                self.spent.remove(0);
            }
            self.spent.push(id);
        }
        let Some(dir) = self.dir.as_deref() else {
            return;
        };
        if read_checked(dir, self.owner).is_some_and(|r| r.id == id) {
            // a drawing process that may not write the run directory
            // leaves the file, which it no longer takes
            let _ = std::fs::remove_file(dir.join(FILE));
        }
    }

    /// Drops the grant in the run directory, whatever font it names: at
    /// the end of a session, which ends any grant for its trials.
    pub fn drop_any(&mut self) {
        if let Some(read) = self.read() {
            self.drop_grant(read.id);
        }
    }

    /// The candidate configuration staged in the run directory's
    /// [`TRIAL_DIR`]: the run directory, the folder, its vtium.conf and
    /// its batch file, if one is there, must each be owned by the grants'
    /// owner with no one else able to write it, and each is opened
    /// without following a link. `None` where there is no such folder or
    /// vtium.conf, or anything fails the check.
    pub fn candidate(&self) -> Option<Candidate> {
        let run = self.dir.as_deref()?;
        let at = open_at(None, run, OFlags::DIRECTORY)?;
        owned(&at, self.owner)?;
        let trial = open_at(Some(&at), Path::new(TRIAL_DIR), OFlags::DIRECTORY)?;
        owned(&trial, self.owner)?;
        let file = |name: &str| -> Result<bool, ()> {
            let fd = match rustix::fs::openat(
                &trial,
                name,
                OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
                Mode::empty(),
            ) {
                Ok(fd) => fd,
                Err(rustix::io::Errno::NOENT) => return Ok(false),
                Err(_) => return Err(()),
            };
            let stat = owned(&fd, self.owner).ok_or(())?;
            let regular = rustix::fs::FileType::from_raw_mode(stat.st_mode)
                == rustix::fs::FileType::RegularFile;
            if regular { Ok(true) } else { Err(()) }
        };
        if file(TRIAL_CONF) != Ok(true) {
            return None;
        }
        let dir = run.join(TRIAL_DIR);
        let batch = file(TRIAL_BATCH).ok()?.then(|| dir.join(TRIAL_BATCH));
        Some(Candidate { dir, batch })
    }
}

/// Opens `path` under `at`, or `path` itself where `at` is `None`, without
/// following a link, for reading.
fn open_at(at: Option<&OwnedFd>, path: &Path, flags: OFlags) -> Option<OwnedFd> {
    let flags = flags | OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    match at {
        Some(dir) => rustix::fs::openat(dir, path, flags, Mode::empty()).ok(),
        None => rustix::fs::open(path, flags, Mode::empty()).ok(),
    }
}

/// Whether `fd` is owned by `owner` and neither its group nor others may
/// write it.
fn owned(fd: &OwnedFd, owner: u32) -> Option<rustix::fs::Stat> {
    let stat = rustix::fs::fstat(fd).ok()?;
    (stat.st_uid == owner && stat.st_mode & 0o022 == 0).then_some(stat)
}

/// The grant in the run directory `dir`, read through descriptors that
/// each pass [`owned`]: the directory, then the grant, a regular file of
/// at most [`GRANT_MAX`] bytes in the form the grant's module gives.
fn read_checked(dir: &Path, owner: u32) -> Option<Taken> {
    let dir = open_at(None, dir, OFlags::DIRECTORY)?;
    owned(&dir, owner)?;
    let file = open_at(Some(&dir), Path::new(FILE), OFlags::NONBLOCK)?;
    let stat = owned(&file, owner)?;
    if rustix::fs::FileType::from_raw_mode(stat.st_mode) != rustix::fs::FileType::RegularFile {
        return None;
    }
    let mut bytes = Vec::new();
    let limit = u64::try_from(GRANT_MAX)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    std::fs::File::from(file)
        .take(limit)
        .read_to_end(&mut bytes)
        .ok()?;
    let grant = Grant::parse(&bytes)?;
    #[expect(
        clippy::useless_conversion,
        reason = "stat's fields are 64 bits wide on some architectures and narrower on others"
    )]
    let id = Id {
        dev: u64::from(stat.st_dev),
        ino: u64::from(stat.st_ino),
        ctime: (i64::from(stat.st_ctime), u64::from(stat.st_ctime_nsec)),
    };
    Some(Taken { grant, id })
}

/// Removes a grant and a staged candidate left in the run directory of
/// the VT at `tty`, under `run`, as vtium starts and no trial runs. Only
/// root may remove them, and a vtium run as another user leaves them, as
/// it leaves the directory.
pub fn clear_at_start(run: &Path, tty: Option<&Path>) {
    if let Some(vt) = tty.and_then(crate::getty::vt_number) {
        clear_vt(run, vt);
    }
}

/// [`clear_at_start`] for VT number `vt`.
fn clear_vt(run: &Path, vt: u16) {
    let dir = run.join(format!("tty{vt}"));
    let file = dir.join(FILE);
    if std::fs::remove_file(&file).is_ok() {
        log::info!(
            "vtium removed the grant of a live trial that an earlier vtium left, {}",
            file.display()
        );
    }
    // remove_dir_all removes a link in the folder's place, and never
    // what it points to
    let trial = dir.join(TRIAL_DIR);
    if std::fs::remove_dir_all(&trial).is_ok() {
        log::info!(
            "vtium removed the candidate configuration that an earlier vtium left staged for a trial, {}; it does not try it",
            trial.display()
        );
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::scratch::Scratch;

    fn me() -> u32 {
        rustix::process::geteuid().as_raw()
    }

    /// A run directory with a grant of `font` in it, both mode 0755 and
    /// 0644, owned by the account the test runs as.
    fn granted(name: &str, font: &str) -> (Scratch, PathBuf) {
        let scratch = Scratch::new(name);
        let dir = scratch.join("tty3");
        std::fs::create_dir(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let file = dir.join(FILE);
        std::fs::write(
            &file,
            format!("font\t{font}\npath\t/usr/share/fonts/a.ttf\n"),
        )
        .unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        (scratch, dir)
    }

    #[test]
    fn a_grant_its_owner_alone_can_write_reads() {
        let (_s, dir) = granted("grant-reads", "evening");
        let read = Grants::new(Some(dir), me()).read().unwrap();
        assert_eq!(read.grant.font, "evening");
        assert_eq!(read.grant.paths, [PathBuf::from("/usr/share/fonts/a.ttf")]);
    }

    // A grant owned by another account than root, as any file a user
    // writes is, grants nothing.
    #[test]
    fn a_grant_another_account_owns_is_ignored() {
        let (_s, dir) = granted("grant-owner", "evening");
        let other = me().wrapping_add(1);
        assert_eq!(Grants::new(Some(dir), other).read(), None);
    }

    #[test]
    fn a_grant_the_group_or_others_can_write_is_ignored() {
        for mode in [0o664, 0o646] {
            let (_s, dir) = granted("grant-mode", "evening");
            std::fs::set_permissions(dir.join(FILE), std::fs::Permissions::from_mode(mode))
                .unwrap();
            assert_eq!(Grants::new(Some(dir), me()).read(), None, "{mode:o}");
        }
        for mode in [0o775, 0o757] {
            let (_s, dir) = granted("grant-dir-mode", "evening");
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
            assert_eq!(Grants::new(Some(dir), me()).read(), None, "{mode:o}");
        }
    }

    #[test]
    fn a_grant_reached_through_a_link_is_ignored() {
        let (s, dir) = granted("grant-link", "evening");
        let link = s.join("tty4");
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        assert_eq!(
            Grants::new(Some(link), me()).read(),
            None,
            "a linked folder"
        );
        let real = dir.join("real");
        std::fs::rename(dir.join(FILE), &real).unwrap();
        std::os::unix::fs::symlink(&real, dir.join(FILE)).unwrap();
        assert_eq!(Grants::new(Some(dir), me()).read(), None, "a linked file");
    }

    #[test]
    fn a_dropped_grant_is_never_taken_again_and_a_new_one_is() {
        let (_s, dir) = granted("grant-drop", "evening");
        let mut grants = Grants::new(Some(dir.clone()), me());
        let read = grants.read().unwrap();
        grants.drop_grant(read.id);
        assert_eq!(grants.read(), None);
        assert!(!dir.join(FILE).exists(), "its file goes where it may");
        // root writes a grant again, as a new file
        std::fs::write(dir.join("new"), "font\tmorning\n").unwrap();
        std::fs::set_permissions(dir.join("new"), std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::rename(dir.join("new"), dir.join(FILE)).unwrap();
        assert_eq!(grants.read().unwrap().grant.font, "morning");
    }

    /// A run directory `tty3` with a candidate staged in its `trial/`,
    /// each folder mode 0755 and each file 0644, owned by the account the
    /// test runs as, and with a batch file where `batch`.
    fn staged(name: &str, batch: bool) -> (Scratch, PathBuf) {
        let (scratch, dir) = granted(name, "evening");
        let trial = dir.join(TRIAL_DIR);
        std::fs::create_dir(&trial).unwrap();
        std::fs::set_permissions(&trial, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut files = vec![TRIAL_CONF];
        if batch {
            files.push(TRIAL_BATCH);
        }
        for file in files {
            std::fs::write(trial.join(file), "").unwrap();
            std::fs::set_permissions(trial.join(file), std::fs::Permissions::from_mode(0o644))
                .unwrap();
        }
        (scratch, dir)
    }

    // A candidate is the staged `trial/`, with its batch file where one is
    // staged; a `trial/` or a vtium.conf reached through a link is none.
    #[test]
    fn a_candidate_is_read_in_place_and_never_through_a_link() {
        let (_s, dir) = staged("candidate-batch", true);
        let trial = dir.join(TRIAL_DIR);
        assert_eq!(
            Grants::new(Some(dir.clone()), me()).candidate(),
            Some(Candidate {
                dir: trial.clone(),
                batch: Some(trial.join(TRIAL_BATCH)),
            })
        );
        let (s, dir) = staged("candidate-alone", false);
        let grants = Grants::new(Some(dir.clone()), me());
        assert_eq!(grants.candidate().unwrap().batch, None, "no batch file");
        assert_eq!(
            Grants::new(Some(dir.clone()), me().wrapping_add(1)).candidate(),
            None
        );
        let elsewhere = s.join("elsewhere");
        std::fs::rename(dir.join(TRIAL_DIR), &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, dir.join(TRIAL_DIR)).unwrap();
        assert_eq!(grants.candidate(), None, "a linked folder");
        std::fs::remove_file(dir.join(TRIAL_DIR)).unwrap();
        std::fs::create_dir(dir.join(TRIAL_DIR)).unwrap();
        std::fs::set_permissions(dir.join(TRIAL_DIR), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        std::os::unix::fs::symlink(
            elsewhere.join(TRIAL_CONF),
            dir.join(TRIAL_DIR).join(TRIAL_CONF),
        )
        .unwrap();
        assert_eq!(grants.candidate(), None, "a linked vtium.conf");
    }

    // vtium removes a grant and a staged candidate that an earlier vtium
    // left in its run directory when it starts, and leaves those of other
    // VTs.
    #[test]
    fn a_start_removes_the_grant_and_the_candidate_left_behind() {
        let (s, dir) = staged("clear-at-start", true);
        let (_o, other) = staged("clear-other", true);
        clear_vt(&s, 3);
        assert!(!dir.join(FILE).exists(), "the grant");
        assert!(!dir.join(TRIAL_DIR).exists(), "the candidate");
        assert!(dir.exists(), "the run directory stays");
        assert!(
            other.join(TRIAL_DIR).join(TRIAL_CONF).exists(),
            "another run directory's"
        );
    }
}
