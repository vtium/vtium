//! The kernel probes and the landlock domain builder that vtium's
//! sandboxed processes share. The font helper and the image helper each
//! keep their own seccomp filters and their own choice of what the domain
//! refuses. What they share lives here: how a process tells why the
//! kernel gives it no seccomp filters or no landlock, which landlock
//! version the kernel offers, and how a process enters a landlock domain.
//!
//! The crate depends on no other vtium crate, so each helper, and later
//! vtium's own processes, can link it without the others. Each helper
//! carries the reasons on its own wire in its own numbering, and maps
//! [`MissingFilters`] and [`MissingLandlock`] to it.
//!
//! References:
//! - ADR-1200 D15: the reasons a filter or a domain is not in force, and
//!   how a process tells them apart.
//! - ADR-1101 D9: the image helper's filters and its workers' domain.
//! - ADR-1400 D4: the later processes that take a landlock domain.

#![forbid(unsafe_code)]

mod domain;
mod kernel;

pub use domain::{
    Error, Handled, LANDLOCK_NEWEST, MissingLandlock, NotInForce, enter, kernel_lacks_landlock,
    landlock_version, no_landlock,
};
pub use kernel::{
    MissingFilters, kernel_lacks_filters, kernel_release, release, running_kernel_lacks_filters,
};
