//! The landlock domain a process enters, the landlock version the kernel
//! offers, and why a kernel gives a process no domain.

use landlock::{
    ABI, Access, AccessFs, AccessNet, CompatLevel, Compatible, LandlockStatus, RestrictSelf,
    Ruleset, RulesetAttr, RulesetError, RulesetStatus, Scope,
};

use crate::kernel::kernel_release;

/// The newest landlock version this build knows. A domain handles each
/// right of the kernel's landlock version up to this one.
pub const LANDLOCK_NEWEST: ABI = ABI::V9;

/// Why a kernel gives a process no landlock domain. Each helper numbers
/// these reasons on its own wire, beside reasons of its own, such as a
/// setting that turns its domain off.
///
/// References:
/// - ADR-1200 D15, "Nothing on screen, and the log says why": the
///   reasons a landlock domain is not in force.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingLandlock {
    /// The kernel is older than landlock, Linux 5.13.
    TooOld,
    /// The kernel is 5.13 or later and was built without landlock, so
    /// landlock's version query answers `ENOSYS`.
    NotBuilt,
    /// The kernel was built with landlock but did not turn it on at boot,
    /// as when the boot's `lsm=` list leaves it out, so the version query
    /// answers `EOPNOTSUPP`.
    NotEnabled,
}

/// Why a kernel whose landlock query answered `status` gives a process no
/// domain, by its release. `ENOSYS` means either a kernel older than
/// landlock or one built without it, and the release tells the two
/// apart. A kernel that answers with a version enforces a domain, so a
/// process meets that answer here only if a later kernel refuses the
/// domain all the same, and it reads as a kernel without landlock.
pub fn no_landlock(status: LandlockStatus, release: Option<(u32, u32)>) -> MissingLandlock {
    match status {
        LandlockStatus::NotEnabled => MissingLandlock::NotEnabled,
        _ if release.is_some_and(|r| r < (5, 13)) => MissingLandlock::TooOld,
        _ => MissingLandlock::NotBuilt,
    }
}

/// Why the running kernel offers no landlock: its answer to landlock's
/// version query, which the `landlock` crate reads without entering a
/// domain, and its release from `uname`.
pub fn kernel_lacks_landlock() -> MissingLandlock {
    let status = RestrictSelf::default()
        .no_new_privs(false)
        .apply()
        .map_or(LandlockStatus::NotImplemented, |s| s.landlock);
    no_landlock(status, kernel_release())
}

/// The landlock version the kernel offers, 0 for none, found by making
/// rulesets of each version, newest first, without entering any.
pub fn landlock_version() -> u32 {
    const VERSIONS: [(ABI, u32); 9] = [
        (ABI::V9, 9),
        (ABI::V8, 8),
        (ABI::V7, 7),
        (ABI::V6, 6),
        (ABI::V5, 5),
        (ABI::V4, 4),
        (ABI::V3, 3),
        (ABI::V2, 2),
        (ABI::V1, 1),
    ];
    VERSIONS
        .into_iter()
        .find(|&(abi, _)| {
            Ruleset::default()
                .set_compatibility(CompatLevel::HardRequirement)
                .handle_access(AccessFs::from_all(abi))
                .and_then(|r| r.create())
                .is_ok()
        })
        .map_or(0, |(_, n)| n)
}

/// The filesystem rights a domain handles. A domain grants none of the
/// rights it handles, so each one it handles is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handled {
    /// Every filesystem right: the process opens nothing more and reads
    /// only the descriptors it already holds.
    All,
    /// Every right to write, create, remove, rename or truncate a file:
    /// the process may still open files to read them.
    Writes,
}

/// Why a process could not enter its landlock domain: the kernel refused
/// a step that it offers, so the process stops rather than going on
/// without the domain.
#[derive(Debug)]
pub struct Error(RulesetError);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for Error {}

/// A domain that [`enter`] built but the kernel did not enforce, with the
/// kernel's answer to landlock's version query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotInForce(LandlockStatus);

impl NotInForce {
    /// Why the kernel enforces no domain, by its `release`.
    pub fn why(self, release: Option<(u32, u32)>) -> MissingLandlock {
        no_landlock(self.0, release)
    }
}

/// Enters a landlock domain for the calling thread and the threads it
/// starts later. The domain handles the filesystem rights that `handled`
/// names, refuses binding and connecting TCP sockets, and is scoped, so
/// the process signals no process outside it and connects to no abstract
/// Unix socket made outside it. Each part holds as far as the kernel's
/// landlock version knows it. Returns `None` when the domain is in force,
/// wholly or in part. Otherwise it returns the kernel's answer, and the
/// process goes on without the domain.
///
/// The process asks no `uname` here, so a process under a seccomp
/// allow-list that leaves `uname` out can enter its domain.
pub fn enter(handled: Handled) -> Result<Option<NotInForce>, Error> {
    let fs = match handled {
        Handled::All => AccessFs::from_all(LANDLOCK_NEWEST),
        Handled::Writes => AccessFs::from_write(LANDLOCK_NEWEST),
    };
    let status = Ruleset::default()
        .set_compatibility(CompatLevel::BestEffort)
        .handle_access(fs)
        .and_then(|r| r.handle_access(AccessNet::from_all(LANDLOCK_NEWEST)))
        .and_then(|r| r.scope(Scope::from_all(LANDLOCK_NEWEST)))
        .and_then(|r| r.create())
        .and_then(|r| r.restrict_self())
        .map_err(Error)?;
    Ok((status.ruleset == RulesetStatus::NotEnforced).then_some(NotInForce(status.landlock)))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    // Why a process enters no landlock domain, from each answer the
    // version query can give and the kernel's release: ENOSYS before 5.13
    // is a kernel older than landlock, and from 5.13 one built without
    // it; EOPNOTSUPP is landlock left off at boot.
    //
    // References:
    // - ADR-1200 D15, "Nothing on screen, and the log says why": the
    //   landlock reasons.
    #[test]
    fn the_missing_landlock_reads_as_its_kernels_reason() {
        let not_built = LandlockStatus::NotImplemented;
        assert_eq!(
            no_landlock(not_built, Some((5, 12))),
            MissingLandlock::TooOld
        );
        assert_eq!(
            no_landlock(not_built, Some((4, 19))),
            MissingLandlock::TooOld
        );
        assert_eq!(
            no_landlock(not_built, Some((5, 13))),
            MissingLandlock::NotBuilt
        );
        assert_eq!(
            no_landlock(not_built, Some((6, 7))),
            MissingLandlock::NotBuilt
        );
        // a release the process cannot read counts as one new enough for landlock
        assert_eq!(no_landlock(not_built, None), MissingLandlock::NotBuilt);
        let off = LandlockStatus::NotEnabled;
        assert_eq!(no_landlock(off, Some((6, 7))), MissingLandlock::NotEnabled);
        assert_eq!(no_landlock(off, Some((5, 12))), MissingLandlock::NotEnabled);
        assert_eq!(no_landlock(off, None), MissingLandlock::NotEnabled);
        // a kernel that answered with a version and still enforced nothing
        let available = LandlockStatus::Available {
            effective_abi: ABI::V6,
            kernel_abi: None,
        };
        assert_eq!(
            no_landlock(available, Some((6, 12))),
            MissingLandlock::NotBuilt
        );
        assert_eq!(
            NotInForce(off).why(Some((6, 7))),
            MissingLandlock::NotEnabled
        );
        assert_eq!(
            NotInForce(not_built).why(Some((5, 10))),
            MissingLandlock::TooOld
        );
    }

    #[test]
    fn the_landlock_version_is_read() {
        // the build machine's kernel has landlock; a kernel without it reads 0
        assert!(landlock_version() <= 9);
    }

    // A thread that enters a domain handling every right opens no
    // directory; one that handles only writes still opens one to read. A
    // thread of its own enters each domain, so the rest of the test
    // process stays outside it. On a kernel without landlock neither
    // domain is in force, and both threads still open the directory.
    #[test]
    fn a_domain_refuses_what_it_handles_and_leaves_the_rest() {
        let opens = |handled: Handled| {
            std::thread::spawn(move || {
                let entered = enter(handled).unwrap().is_none();
                (entered, std::fs::read_dir("/").is_ok())
            })
            .join()
            .unwrap()
        };
        let (all_entered, all_opens) = opens(Handled::All);
        assert_eq!(all_opens, !all_entered);
        let (_, writes_opens) = opens(Handled::Writes);
        assert!(writes_opens, "a domain of writes refused a read");
        assert_eq!(all_entered, landlock_version() > 0);
    }
}
