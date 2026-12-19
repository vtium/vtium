//! The candidate configuration root stages for a trial of vtium.conf, as
//! the console reads it.
//!
//! `sudo vtium-config apply` stages the candidate's vtium.conf, and its
//! batch file when the draft has one, in `trial/` in the VT's run
//! directory, `/run/vtium/ttyN/`. The console takes the candidate only
//! where the run directory, `trial/` and each staged file are owned by root
//! and neither the group nor other users may write them, each opened
//! without following a link, so the file the console reads is the file it
//! checked. A candidate that fails any check is no candidate. vtium removes
//! a `trial/` left in its run directory when it starts, and never tries
//! what it found there, since a trial that a crash ended counts as
//! reverted.
//!
//! References:
//! - ADR-1401 D10: `trial/` holds a candidate that only root can write, and vtium applies it only when root owns it and no one else can write it.
//! - ADR-1401 D12, "A crash during a trial counts as a revert": vtium never applies a candidate it finds in `trial/` at start.

use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use rustix::fs::{Mode, OFlags};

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

/// The run directory of this console's VT, where root stages a
/// candidate, and who must own it.
#[derive(Clone, Debug, Default)]
pub struct RunDir {
    /// The VT's run directory, `None` where the console runs on no VT,
    /// which no candidate reaches.
    dir: Option<PathBuf>,
    /// The account that must own the run directory and the candidate:
    /// root, or the account a test runs as.
    owner: u32,
}

impl RunDir {
    /// The run directory `dir`, owned by `owner`.
    pub fn new(dir: Option<PathBuf>, owner: u32) -> RunDir {
        RunDir { dir, owner }
    }

    /// The run directory of the VT numbered `vt`, under `/run/vtium`,
    /// which root owns.
    pub fn of_vt(vt: Option<u16>) -> RunDir {
        let dir = vt.map(|n| Path::new(vtium_settings::run::RUN_DIR).join(format!("tty{n}")));
        RunDir::new(dir, 0)
    }

    /// The candidate configuration staged in the run directory's
    /// [`TRIAL_DIR`]: the run directory, the folder, its vtium.conf and
    /// its batch file, if one is there, must each be owned by the run
    /// directory's owner with no one else able to write it, and each is
    /// opened without following a link. `None` where there is no such
    /// folder or vtium.conf, or anything fails the check.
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

/// Removes a staged candidate left in the run directory of the VT at
/// `tty`, under `run`, as vtium starts and no trial runs. Only root may
/// remove it, and a vtium run as another user leaves it, as it leaves the
/// directory.
pub fn clear_at_start(run: &Path, tty: Option<&Path>) {
    if let Some(vt) = tty.and_then(crate::getty::vt_number) {
        clear_vt(run, vt);
    }
}

/// [`clear_at_start`] for VT number `vt`.
fn clear_vt(run: &Path, vt: u16) {
    let dir = run.join(format!("tty{vt}"));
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

    /// A run directory `tty3`, mode 0755, owned by the account the test
    /// runs as.
    fn run_dir(name: &str) -> (Scratch, PathBuf) {
        let scratch = Scratch::new(name);
        let dir = scratch.join("tty3");
        std::fs::create_dir(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        (scratch, dir)
    }

    /// A run directory `tty3` with a candidate staged in its `trial/`,
    /// each folder mode 0755 and each file 0644, owned by the account the
    /// test runs as, and with a batch file where `batch`.
    fn staged(name: &str, batch: bool) -> (Scratch, PathBuf) {
        let (scratch, dir) = run_dir(name);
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
            RunDir::new(Some(dir.clone()), me()).candidate(),
            Some(Candidate {
                dir: trial.clone(),
                batch: Some(trial.join(TRIAL_BATCH)),
            })
        );
        let (s, dir) = staged("candidate-alone", false);
        let run = RunDir::new(Some(dir.clone()), me());
        assert_eq!(run.candidate().unwrap().batch, None, "no batch file");
        assert_eq!(
            RunDir::new(Some(dir.clone()), me().wrapping_add(1)).candidate(),
            None
        );
        let elsewhere = s.join("elsewhere");
        std::fs::rename(dir.join(TRIAL_DIR), &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, dir.join(TRIAL_DIR)).unwrap();
        assert_eq!(run.candidate(), None, "a linked folder");
        std::fs::remove_file(dir.join(TRIAL_DIR)).unwrap();
        std::fs::create_dir(dir.join(TRIAL_DIR)).unwrap();
        std::fs::set_permissions(dir.join(TRIAL_DIR), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        std::os::unix::fs::symlink(
            elsewhere.join(TRIAL_CONF),
            dir.join(TRIAL_DIR).join(TRIAL_CONF),
        )
        .unwrap();
        assert_eq!(run.candidate(), None, "a linked vtium.conf");
    }

    // vtium removes a staged candidate that an earlier vtium left in its
    // run directory when it starts, and leaves those of other VTs.
    #[test]
    fn a_start_removes_the_candidate_left_behind() {
        let (s, dir) = staged("clear-at-start", true);
        let (_o, other) = staged("clear-other", true);
        clear_vt(&s, 3);
        assert!(!dir.join(TRIAL_DIR).exists(), "the candidate");
        assert!(dir.exists(), "the run directory stays");
        assert!(
            other.join(TRIAL_DIR).join(TRIAL_CONF).exists(),
            "another run directory's"
        );
    }
}
