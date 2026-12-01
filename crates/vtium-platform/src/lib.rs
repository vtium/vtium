// The only crate that may use `unsafe` (docs/architecture.md): each site
// carries an `#[expect(unsafe_code, reason = "...")]` and a SAFETY comment.
#![deny(unsafe_code)]
// Determinism under hostile input (docs/architecture.md, "Determinism"):
// the pty's output comes from an untrusted program, and nothing it sends
// can panic the loop that reads it.
#![deny(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo
)]
//! The platform layer.
//!
//! Everything that touches the kernel and the session: DRM/KMS and fbdev
//! displays, the virtual terminal (VT_PROCESS switching, keyboard mode),
//! seats and sessions (logind, libseat), keyboard input through
//! xkbcommon, the pty and the child process, and the event loop that
//! serves them without ever blocking.
//!
//! Syscalls go through rustix, so descriptors are owned values and errors
//! are `Result`s, DRM's ioctls through `drm-ffi`, keys through
//! libxkbcommon and the device monitor through libudev. Here are:
//!
//! - [`event_loop::Loop`]: calloop, with one signalfd for every signal the
//!   console handles. The display, VT, udev and input sources go in
//!   through [`event_loop::Loop::handle`].
//! - [`pty::Pty`]: the pty, its child, the window size and the queue of
//!   what the child has not read, which is bounded for replies and
//!   coalesces pointer motion. The child's output reaches a
//!   [`pty::Consumer`] in parts it chooses, and what the consumer sees and
//!   replies depends only on the bytes, never on how reads split them.
//! - [`display`]: a DRM card drawn into dumb buffers ([`display::Drm2d`])
//!   and fbdev ([`display::Fbdev`]), each lending its back buffer to the
//!   compositor and presenting it with the frame's damage, paced by page
//!   flips, and the DPMS blank ([`display::Blank`]).
//! - [`vt`]: the seat's VT, the kernel's ([`vt::KernelVt`]) behind a guard
//!   that restores its keyboard mode, `VT_AUTO` and `KD_TEXT` on every exit,
//!   with `VT_PROCESS` switching whose release waits for the displays.
//! - [`udev`]: the seat's cards, framebuffers and input devices, found at
//!   start and followed as they come and go ([`udev::Udev`]).
//! - [`listing`]: the seat's input devices, cards and connected displays
//!   as a head file's rules see them, read from sysfs and udev's database
//!   without opening a device ([`listing::list`]).
//! - [`path_id`]: a card's path as udev's `path_id` builtin names it, read
//!   from sysfs where udev gave the card none ([`path_id::card`]).
//! - [`input`]: every keyboard and pointer through evdev, keys through
//!   libxkbcommon with compose and a repeat timer ([`input::Input`]).
//! - [`power`]: the reboot, power-off and suspend requests the power keys
//!   make of PID 1, logind and the kernel; with the `logind` feature,
//!   the `logind` module reaches logind through sd-bus.
//! - `seat`, with the `libseat` feature: the seat through a seat manager,
//!   seatd or logind, by libseat: a VT backend whose display devices and
//!   VT switching come from the seat manager, with the seat and each device
//!   retried from the loop's timers, never by waiting on the loop
//!   (ADR-1400's L2 layer).
//! - `gpu`, with the `gpu` feature: the GPU path's GL context on a card's
//!   render node through GBM and EGL, its safe GL type, and the import of a
//!   display's buffer as a dma-buf (ADR-1303 D7).
//! - `image_helper`, with the `images` feature: the image helper's host,
//!   which starts `vtium-image` as the session's user, sends it one
//!   request at a time, checks each reply and bounds its time and crashes
//!   (ADR-1101).
//! - `drawer`, with the `split` feature: the start of the drawing process
//!   under the privilege split, which forks, drops root in the child
//!   between the fork and the exec, and runs the command vtium's root
//!   process gives it.
//! - `account`, with `images` or `split`: an account's passwd entry and
//!   groups through the name service, for the image helper's account and
//!   the drawing process's.
//! - `landlock`, with the `split` feature: the landlock ABI the running
//!   kernel supports, which decides whether it meets vtium's floor for the
//!   privilege split.
//! - `pam`, with the `pam` feature: a PAM session that vtium's root
//!   process opens on a VT for another account, through libpam opened at
//!   run time, as the privilege split's greeter session for the drawing
//!   process under logind.
//!
//! Each bound is defined once in `src/bounds.rs` and tabulated in the
//! crate's README.

#[cfg(any(feature = "images", feature = "split"))]
pub mod account;
mod bounds;
mod channel;
pub mod display;
#[cfg(feature = "split")]
pub mod drawer;
pub mod event_loop;
mod fds;
#[cfg(feature = "gpu")]
pub mod gpu;
#[cfg(feature = "images")]
pub mod image_helper;
pub mod input;
mod ioctl;
#[cfg(feature = "split")]
pub mod landlock;
pub mod listing;
#[cfg(feature = "logind")]
pub mod logind;
mod mmap;
#[cfg(feature = "pam")]
pub mod pam;
pub mod path_id;
pub mod power;
pub mod pty;
mod queue;
pub mod rt_signal;
#[cfg(test)]
mod scratch;
#[cfg(feature = "libseat")]
pub mod seat;
pub mod udev;
pub mod vt;
pub mod watch;
#[cfg(feature = "pam")]
mod words;

pub use bounds::RELEASE_BOUND_MS;
pub use bounds::{
    DAMAGE_CLIPS_MAX, EXIT_FEED_MAX, FLIP_WAIT_MS, IMAGE_CRASHES_MAX, IMAGE_HELPER_BASE,
    INPUT_READS_PER_TURN, MOTION_COALESCE_AT, READ_BUDGET, READ_MAX, READS_PER_TURN, REPLY_HIGH,
    REPLY_LOW, REPLY_MAX, RETAKE_QUIET_MS, WAKE_RETRIES, WAKE_RETRY_MS, WAKE_RETRY_SLOW_MS,
};
pub use calloop;
#[cfg(feature = "split")]
pub use fds::refuse_descriptors;
pub use fds::{cloexec_above_stdio, take_passed};
