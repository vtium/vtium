//! The privilege split: a broker that keeps root, and a drawer that runs
//! everything else as the system account `vtium`.
//!
//! The broker starts the drawer, waits for the drawer to say it runs,
//! serves the drawer's requests, and stops it when systemd stops the unit.
//! A drawer that sends messages the broker refuses, or reads none of the
//! broker's answers, is not stopped for it: the broker ignores what it
//! refuses and never waits for the drawer.
//! When the drawer ends, the broker puts the VT back and exits with the
//! drawer's status, or with a failure when a signal killed the drawer or
//! the VT hung up. vtium splits only when it starts as root, in no logind
//! session of its own, and the account `vtium` exists, as [`plan`]
//! decides. Otherwise it runs as one process. Where seatd serves the
//! seat, the drawer takes its devices from seatd; on the split's seat
//! unit, which names logind, the drawer takes them from logind, through a
//! greeter session that the broker has opened for it ([`greeter`]). In
//! both, the broker holds the VT only to switch it.
//!
//! This module is built only with the feature `split`, and there
//! [`SPLIT`] is `true`. A build without the feature has no broker and
//! runs as one process. The tests run the broker against stand-in
//! drawers, since a test runs without root.
//!
//! References:
//! - ADR-1400 D4: the broker, the drawer, when vtium runs as one process,
//!   the drawer's setup, and its start, stop and exit.

// Determinism under hostile input (docs/architecture.md, "Determinism"):
// the broker runs as root and reads what the drawer sends, so nothing the
// drawer sends can panic it.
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

pub mod descriptors;
pub mod devices;
pub mod greeter;
pub mod kmsg;
pub mod outbox;
pub mod refusals;
pub mod start;
pub mod watch;

// The process jobs: sessions, helpers, the power keys and the store.
pub mod helpers;
pub mod power;
#[cfg(feature = "session-processes")]
pub mod session_processes;
pub mod sessions;
pub mod store;

mod begun;
pub mod reload;
mod serve;
mod split_plan;
mod turns;
pub mod words;

pub use vtium_broker_protocol as protocol;

use std::ffi::OsString;
use std::io;
use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use vtium_platform::event_loop::{Loop, Signal};

use protocol::Link;
use start::{ACCOUNT, Account, DRAWER, Mode, Program};
use watch::Seen;

pub use begun::Begun;
pub use serve::{Jobs, Served};
#[cfg(test)]
pub use serve::{Processes, Serve, Unserved};
#[cfg(doc)]
pub use split_plan::plan;
pub use split_plan::split;
#[cfg(test)]
pub use split_plan::{Facts, Plan, Seat, may_connect, plan_at};
pub use turns::run;

/// The internal switch that turns the privilege split on. It is on in
/// every build with the feature `split`, the only builds that carry this
/// module. vtium then splits whenever [`plan`] says so: when it starts as
/// root, in no logind session of its own, and the account `vtium` exists.
/// The packages install that account with the sysusers file
/// `vtium-split.conf`.
///
/// References:
/// - ADR-1400 D4, "The accounts": the sysusers file makes the account.
/// - ADR-1400 D4, "The slices", the note on the build: the split builds
///   only behind the feature `split`, which the minspec build leaves out.
pub const SPLIT: bool = true;

/// How long the broker waits for the drawer's ready after it starts the
/// drawer. A drawer that is not ready by then is stopped, and the broker
/// exits with a failure.
pub const START_BOUND: Duration = Duration::from_millis(10_000);

/// How long the broker waits for the drawer to exit after it tells the
/// drawer to stop, or after the drawer closes its socket. A drawer still
/// running then gets `SIGKILL`. systemd's own stop timeout is 90 s by
/// default, well above it.
pub const STOP_BOUND: Duration = Duration::from_millis(5_000);

/// The broker's two bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub start: Duration,
    pub stop: Duration,
}

impl Default for Bounds {
    fn default() -> Bounds {
        Bounds {
            start: START_BOUND,
            stop: STOP_BOUND,
        }
    }
}

/// When the drawer is running as the drawer, its first step: it takes
/// [`DRAWER`], the VT's number and its mode off the front of `args`, so
/// the rest of vtium reads the broker's own arguments, and returns its
/// link to the broker, the number of the VT the broker holds, and how it
/// reaches its seat. Any other run returns `None` and leaves `args` as
/// they are.
pub fn drawer(args: &mut Vec<OsString>) -> io::Result<Option<(Link, u16, Mode)>> {
    let Some(vt) = drawers_vt(args) else {
        return Ok(None);
    };
    let (vt, mode) = vt?;
    start::begin().map(|link| Some((link, vt, mode)))
}

/// Takes [`DRAWER`], the VT's number and the drawer's mode off the front
/// of `args`: `None` when the run is not the drawer's, and an error when
/// the number is missing or is not a VT's, or the mode is missing or is
/// not one vtium knows.
fn drawers_vt(args: &mut Vec<OsString>) -> Option<io::Result<(u16, Mode)>> {
    if args.first().is_none_or(|a| a != DRAWER) {
        return None;
    }
    args.remove(0);
    let vt = (!args.is_empty())
        .then(|| args.remove(0))
        .and_then(|n| n.to_str().and_then(|n| n.parse::<u16>().ok()))
        .filter(|&n| (1..=u16::from(protocol::VT_MAX)).contains(&n));
    let Some(vt) = vt else {
        return Some(Err(io::Error::other(
            "vtium's root process gave its drawing process no VT number",
        )));
    };
    let mode = (!args.is_empty())
        .then(|| args.remove(0))
        .and_then(|w| Mode::from_word(&w));
    Some(mode.map(|mode| (vt, mode)).ok_or_else(|| {
        io::Error::other("vtium's root process gave its drawing process no mode it knows")
    }))
}

#[expect(
    clippy::disallowed_methods,
    reason = "the broker's loop reads the clock and passes it in (docs/architecture.md, Determinism)"
)]
fn now() -> Instant {
    Instant::now()
}

fn broker(
    args: &[OsString],
    account: &Account,
    mode: Mode,
    session: Option<Account>,
) -> io::Result<u8> {
    // Before the loop blocks any signal, since a holder of the pty masters
    // started here inherits the mask.
    let mut begun = Begun::read(args);
    let mut lp: Loop<Seen> = Loop::new()?;
    for signal in [Signal::SIGTERM, Signal::SIGINT] {
        lp.on_signal(signal, |seen: &mut Seen| seen.stop = true)?;
    }
    // A write to a drawer gone returns an error in place of ending the
    // broker.
    lp.on_signal(Signal::SIGPIPE, |_| {})?;
    let env = begun.env.clone();
    let kernel = begun.kernel(&lp);
    let mut processes = begun.processes(&lp);
    if mode == Mode::Logind {
        processes
            .sessions
            .on_logind_seat(Box::new(vtium::app::login_scope));
    }
    #[cfg(feature = "session-processes")]
    if let Some(session) = session {
        let handle = lp.handle();
        let arg0 = std::env::args_os()
            .next()
            .unwrap_or_else(|| OsString::from("vtium"));
        processes.session_processes = Some(session_processes::SessionProcesses::new(
            session,
            session_processes::SessionProcesses::program(arg0, &env),
            true,
            Box::new(move |pidfd| sessions::wake_at_exit(&handle, pidfd)),
        ));
    }
    #[cfg(not(feature = "session-processes"))]
    let _ = session;
    processes.listen(&mut lp)?;
    processes.name_kept();
    // The broker holds the VT before it says it is ready and before the
    // drawer starts, and puts the VT back after any end of the drawer.
    let path = devices::vt_path(args)?;
    let vt = vtium::getty::vt_number(&path)
        .ok_or_else(|| io::Error::other(format!("{} is not a VT", path.display())))?;
    // systemd's watchdog watches this process, the unit's main one. The
    // drawer's loop says at half the watchdog's interval that it turns,
    // and the broker passes each word on, so a hung drawer, or a hung
    // broker that reads no word, starves the watchdog.
    let interval = vtium::survive::notify::watchdog_interval(&env, std::process::id());
    let watchdog = match interval.and_then(|_| vtium::survive::notify::Notifier::from_env(&env)) {
        Some(Ok(notifier)) => Some(notifier),
        Some(Err(e)) => {
            log::warn!(target: "broker", "vtium cannot reach systemd's notification socket, so systemd's watchdog may stop it: {e}");
            None
        }
        None => None,
    };
    let devices = match mode.manager() {
        None => devices::Devices::open(&mut lp, &path)?,
        Some(manager) => devices::Devices::open_seat(&mut lp, &path, manager)?,
    };
    let mut served = Served {
        devices,
        jobs: Jobs { processes },
        watchdog,
        greeter: None,
        greeter_ended: false,
    };
    let mut restore = served.devices.give_back();
    let (link, theirs) = descriptors::link()?;
    let arg0 = std::env::args_os()
        .next()
        .unwrap_or_else(|| OsString::from("vtium"));
    // systemd starts the display manager only once vtium holds its VT, so
    // the broker says it is ready once it holds the VT open, and before
    // the drawer starts.
    if let Err(e) = vtium::survive::notify::ready(&env) {
        log::warn!(target: "broker", "vtium cannot tell systemd that it is ready: {e}");
    }
    // Under logind the drawer takes its seat from a greeter session of its
    // account, which a worker opens and leads, so the broker stays in its
    // unit's control group.
    if mode == Mode::Logind {
        let greeter = greeter::Greeter::open(&arg0, vt, &env, START_BOUND)
            .map_err(|e| io::Error::other(words::no_greeter(&e.to_string())))?;
        greeter.watch(&lp)?;
        log::info!(
            target: "broker",
            "vtium's drawing process takes its seat from logind session {}, which process {} opened for the account {ACCOUNT}",
            greeter.id().unwrap_or("?"),
            greeter.leader()
        );
        served.greeter = Some(greeter);
    }
    // The drawer runs with the environment of its own account, and with
    // the folder of the GPU driver's shader cache, which the broker makes
    // for that account at each start.
    let mut program = Program::vtium(arg0, vt, mode, args);
    let cache = start::cache_root(&env);
    let gpu = start::gpu_cache(&cache, 0, account);
    if let Err(e) = &gpu {
        log::warn!(
            target: "broker",
            "vtium cannot make the folder {} for the GPU driver's shader cache: {e}. The drawing process runs with the driver's disk cache off, so the driver compiles its shaders again at each start.",
            cache.join("gpu").display()
        );
    }
    let home = start::home(ACCOUNT).unwrap_or_else(|| std::path::PathBuf::from("/"));
    program.as_account(ACCOUNT, &home, gpu.as_deref().ok(), &env);
    match (mode, &served.greeter) {
        (Mode::Seatd, _) => program.seatd(&env),
        (Mode::Logind, Some(greeter)) => program.logind(greeter.env()),
        _ => {}
    }
    if served.watchdog.is_some()
        && let Some(interval) = interval
    {
        program.watched(interval);
    }
    let drawer = start::spawn(&program, account, theirs, true)?;
    // The socket is empty, so these first orders fit in it.
    for (order, fd) in &kernel {
        if let Err(e) = link.order(order, Some(fd.as_fd())) {
            log::warn!(target: "broker", "vtium cannot pass its drawing process {order:?}: {e}");
        }
    }
    log::info!(
        target: "broker",
        "vtium runs as two processes: this root process, and drawing process {}, which runs everything else as the account {ACCOUNT}",
        drawer.pid.as_raw_nonzero()
    );
    Ok(run(
        &mut lp,
        &link,
        &drawer,
        &mut served,
        &mut restore,
        Bounds::default(),
        &now,
    ))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "a test fails by panicking"
)]
mod tests;
