// vtium's binary, the broker of the privilege split included, holds no
// unsafe code: the calls that need it live in vtium-platform
// (docs/architecture.md).
#![forbid(unsafe_code)]
//! vtium: a terminal for the Linux virtual console.
//!
//! Start-up first reads the kernel command line: with `vtium.enable=0` on
//! it, vtium exits with status 1 before it reads anything else (ADR-1401
//! D9). Then it reads the configuration, vtium.conf's top level and its
//! sections, the flow (ADR-1401 D3, ADR-1403 D3), writes or removes the closed policy's getty marker (`getty.rs`), and
//! then opens the loop and its signals, the VT, the seat's devices and the
//! sessions, and runs the loop until something asks it to end; at the end
//! the VT switches back, the loop is served while that is pending, and the
//! VT is put back before the loop goes.
//!
//! vtium reads the flow before it opens the loop, its signals and the VT,
//! because the marker needs the file's policy before the VT opens, so
//! that a failure opening the loop or the VT under a closed policy still
//! leaves the marker.
//!
//! Under the privilege split, the same binary runs as two processes. The
//! root process holds the VT, writes the marker, keeps the sessions and
//! tells systemd that vtium is ready. The drawing process skips those
//! jobs. It reaches its VT, devices, sessions and helpers through the
//! root process, and takes the kernel's messages and font from it.

use std::ffi::OsString;
use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Instant;

use vtium::app::{App, Exit, SeatVt};
use vtium::check;
use vtium::config::{self, KEYS, Kind, Scope, keys};
use vtium::start::Start;
use vtium::term::Clock;
use vtium_platform::event_loop::{Loop, Signal};
use vtium_platform::input::locale;
use vtium_platform::udev::Udev;
use vtium_platform::vt::font::{ConsoleFont, ConsoleTty};
use vtium_platform::vt::{FakeVt, KernelVt, Switch, Tty};

#[cfg(feature = "split")]
mod broker;
#[cfg(feature = "session-processes")]
mod session_process;

fn help() -> String {
    let mut out = vtium::notice::words::usage::lines();
    out.push('\n');
    for k in &KEYS {
        let arg = match k.kind {
            Kind::Switch if k.scope == Scope::CommandLine => String::new(),
            Kind::Switch => format!(", --no-{}", k.name),
            Kind::Command => " -- COMMAND...".to_owned(),
            _ => "=VALUE".to_owned(),
        };
        let short = k.short.map(|c| format!("-{c}, ")).unwrap_or_default();
        out.push_str(&format!(
            "  {short}--{}{arg}\n      {}\n",
            k.name,
            k.what_line()
        ));
    }
    out
}

/// What `--version` prints: the package's version, as it always has on
/// its first line, then the build's revision and the features it was built
/// with on top of minspec, `none` where it has none, so that
/// `vtium-config report` can tell a build apart (ADR-1200 D24).
fn version() -> String {
    let on: Vec<&str> = vtium::video::FEATURES_ON_TOP
        .iter()
        .filter(|(_, on)| *on)
        .map(|(name, _)| *name)
        .collect();
    let features = if on.is_empty() {
        "none".to_owned()
    } else {
        on.join(" ")
    };
    vtium::words::version(env!("CARGO_PKG_VERSION"), vtium::logger::REVISION, features)
}

#[expect(
    clippy::disallowed_methods,
    reason = "the binary's loop reads the clock and passes it in (docs/architecture.md, Determinism)"
)]
fn clock() -> Clock {
    Rc::new(Instant::now)
}

/// Whether this vtium can split into a root process and a drawing process
/// on this machine, which `vtium console enable --seat` asks to choose seat
/// mode's unit: the build has `split`, the kernel's landlock ABI meets
/// vtium's floor, and the drawing process's account exists.
///
/// References:
/// - ADR-1400 D4, "Seat mode under the split": the two seat units.
/// - ADR-1400 D4, "The kernel floor": the floor and how vtium tests it.
#[cfg(feature = "split")]
fn splits_here() -> bool {
    use vtium_platform::landlock;
    landlock::at_floor(&landlock::abi()) && broker::start::lookup(broker::start::ACCOUNT).is_some()
}

/// A build without `split` never splits.
#[cfg(not(feature = "split"))]
fn splits_here() -> bool {
    false
}

fn main() -> ExitCode {
    vtium::logger::init(log::Level::Info);
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    // The privilege split, in a build with the `split` feature, whose
    // switch `broker::SPLIT` is on there: a drawer takes its word, its
    // VT's number and its mode off the arguments, and holds its link to
    // the broker for the rest of the run.
    #[cfg(feature = "split")]
    let mut args = args;
    // A session process, which the root process starts for one console's
    // session, and which runs nothing else.
    #[cfg(feature = "session-processes")]
    if let Some(status) = session_process::role(&args) {
        return ExitCode::from(status);
    }
    // The worker that opens and leads the drawer's greeter session under
    // logind, which the broker starts and which runs nothing else.
    #[cfg(feature = "split")]
    if let Some(status) = broker::greeter::worker(&args) {
        return ExitCode::from(status);
    }
    #[cfg(feature = "split")]
    let drawer = if broker::SPLIT {
        match broker::drawer(&mut args) {
            Ok(link) => link,
            Err(e) => {
                vtium::words::drawing_process_cannot_reach(
                    &e,
                    vtium::log_to::error(module_path!()),
                );
                return ExitCode::FAILURE;
            }
        }
    } else {
        None
    };
    if args.first().is_some_and(|word| word == "activate-shipped") {
        use vtium_settings::batch::{Places, RECORD, Upgrade};

        if matches!(args.as_slice(), [_, arg] if arg == "--help" || arg == "-h") {
            print!("{}", vtium::notice::words::usage::ACTIVATE_HELP);
            return ExitCode::SUCCESS;
        }
        let upgrade = Upgrade {
            program: "vtium",
            version: env!("CARGO_PKG_VERSION"),
            places: &Places::system(),
            record: Path::new(RECORD),
        };
        let arg = args.get(1).map(|arg| arg.to_string_lossy());
        return ExitCode::from(upgrade.command(
            arg.as_deref(),
            &mut io::stdout(),
            &mut io::stderr(),
        ));
    }
    if let Some(status) = vtium::config_tool::subcommand(&args)
        .or_else(|| vtium::blank::subcommand(&args))
        .or_else(|| vtium::control::subcommand(&args))
        .or_else(|| vtium::status::subcommand(&args, splits_here))
        .or_else(|| vtium::control::head::subcommand(&args))
        .or_else(|| vtium::control::identify::subcommand(&args))
        .or_else(|| vtium::console::subcommand(&args, splits_here))
        .or_else(|| vtium::survive::hold::subcommand(&args))
    {
        return ExitCode::from(u8::try_from(status).unwrap_or(1));
    }
    // Before vtium reads vtium.conf whole, and before the VT and any card
    // (ADR-1401 D9).
    if let Some(status) = vtium::kernel::off_at_start(
        &args,
        Path::new(vtium::kernel::CMDLINE),
        Path::new(vtium::getty::DIR),
    ) {
        return ExitCode::from(status);
    }
    let loaded = config::load(&args, &mut config::read_file);
    let readers = Readers::of(&args);
    if loaded.check {
        // check-config reads a candidate whoever owns it, and judges its
        // ownership apart (ADR-1403 D3)
        let loaded = config::load(&args, &mut config::read_bytes);
        // The account vtium's drawing process runs as, which must be able
        // to read vtium.conf, where the build splits vtium (ADR-1400 D4).
        #[cfg(feature = "split")]
        let drawer = broker::start::lookup(broker::start::ACCOUNT).map(|account| check::Reader {
            name: broker::start::ACCOUNT.to_owned(),
            uid: account.uid,
            gid: account.gid,
            groups: account.groups.unwrap_or_default(),
        });
        // Whether a start runs a session process for each console, which
        // keeps one station's sessions apart from another's: the kernel
        // at vtium's floor, then both of the split's accounts, as the
        // start judges them (ADR-1400 D4, "Stations").
        #[cfg(feature = "session-processes")]
        let sessions = check::Sessions::of(
            vtium_platform::landlock::at_floor(&vtium_platform::landlock::abi()),
            [broker::start::ACCOUNT, broker::start::SESSION_ACCOUNT]
                .into_iter()
                .find(|name| broker::start::lookup(name).is_none()),
        );
        #[cfg(not(feature = "session-processes"))]
        let sessions = check::Sessions::of(true, None);
        #[cfg(feature = "split")]
        return ExitCode::from(check::main(&loaded, &*clock(), sessions, drawer));
        #[cfg(not(feature = "split"))]
        return ExitCode::from(check::main(&loaded, &*clock(), sessions));
    }
    for w in check::warnings(&loaded) {
        vtium::warn::warn(w);
    }
    if loaded.refuses_start() {
        log::error!("{}", vtium::words::CANNOT_START_THESE_OPTIONS);
        return ExitCode::FAILURE;
    }
    let config = loaded.config;
    if config.switch(&keys::HELP) {
        print!("{}", help());
        return ExitCode::SUCCESS;
    }
    if config.switch(&keys::VERSION) {
        print!("{}", version());
        return ExitCode::SUCCESS;
    }
    log::info!(target: "log", "{}", vtium::logger::revision());
    // As root with the account `vtium`, and with logind not serving the
    // seat, this process becomes the broker and runs the rest of vtium as
    // the drawer.
    #[cfg(feature = "split")]
    if broker::SPLIT
        && drawer.is_none()
        && let Some(status) = broker::split(&args)
    {
        return ExitCode::from(status);
    }
    let start = Start::new(&config, locale());
    log::set_max_level(start.log.to_level_filter());
    // The drawing process opens no tty, and takes its VT's number from
    // its root process.
    let path = match start.vt.clone() {
        #[cfg(feature = "split")]
        _ if drawer.is_some() => None,
        Some(vt) => Some(vt),
        None => match Tty::find() {
            Ok(path) => path,
            Err(e) => {
                vtium::words::cannot_start_vt_found(&e, vtium::log_to::error(module_path!()));
                return ExitCode::FAILURE;
            }
        },
    };
    // Each vtium builds the heads of its own VT (ADR-1401 D2). Without a
    // kernel VT every head runs. The drawing process works on the VT its
    // root process holds, which it opens no tty for.
    let vt = path.as_deref().and_then(vtium::getty::vt_number);
    #[cfg(feature = "split")]
    let vt = drawer.as_ref().map_or(vt, |(_, vt, _)| Some(*vt));
    let heads = vtium::head::rules(&loaded.path, &loaded.file).on_vt(vt);
    #[cfg(feature = "split")]
    if let Some((link, vt, mode)) = drawer {
        return leave(run_drawer(config, readers, start, heads, link, vt, mode));
    }
    // Before the loop and the VT, so a failure opening either under a
    // closed policy still leaves the marker that keeps the getty off.
    vtium::getty::mark(
        Path::new(vtium::getty::DIR),
        path.as_deref(),
        heads.outcome.policy,
    );
    // no trial runs yet, so vtium never tries a candidate an earlier vtium left
    vtium::candidate::clear_at_start(Path::new(vtium::getty::DIR), path.as_deref());
    // Before the loop blocks any signal, since a holder started here
    // inherits the mask (ADR-1401 D13).
    let env: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    // Outside a logind session of its own, as in direct mode, vtium pins
    // libseat to seatd, so that no open of the seat reaches logind's
    // backend (ADR-1400 D3). It runs while vtium has one thread, and after
    // `env` is read, so no session inherits the variable.
    #[cfg(feature = "libseat")]
    vtium_platform::seat::keep_from_logind();
    let (keeper, kept) = vtium::survive::start(
        &env,
        path.as_deref(),
        Path::new(vtium::getty::DIR),
        Path::new("/proc/self/exe"),
        vtium_platform::take_passed,
    );
    let status = match path {
        Some(path) => run_kernel(config, readers, start, heads, (keeper, kept), env, &path),
        None => run(
            config,
            readers,
            start,
            heads,
            env,
            Role::One {
                keeper,
                kept,
                console: None,
                control: None,
                open: Box::new(|lp| {
                    #[cfg(feature = "libseat")]
                    if let Ok(vt) = seat(lp, None)? {
                        return Ok(vt);
                    }
                    #[cfg(not(feature = "libseat"))]
                    let _ = lp;
                    log::info!(target: "vt", "no VTs: using a fake VT");
                    Ok(Box::new(FakeVt::new()))
                }),
            },
        ),
    };
    leave(status_of(status))
}

/// The readers of vtium.conf that the running seat keeps, both on the
/// start's command line and through the start's reader, with its
/// ownership check. Under the privilege split, the file a reload applies
/// is the one the root process read and passed to the drawing process.
///
/// References:
/// - ADR-1201 D11: the font keys are read again at a session's end.
/// - ADR-1406 D2: a reload reads the whole file as the start read it.
/// - ADR-1406 D8: under the split the root process passes the bytes it read.
/// - ADR-1401 D12: a trial reads the candidate staged in a directory of its own.
struct Readers {
    /// Reads the installed vtium.conf again.
    reread: vtium::app::Reread,
    /// Reads vtium.conf in a given directory, such as a trial's.
    at: vtium::app::conf_trial::ReadAt,
}

impl Readers {
    /// The readers on the command line `args`. A directory's vtium.conf
    /// is read as `--configdir` given last among vtium's options would
    /// read it, before the `--` that starts a login's command.
    fn of(args: &[OsString]) -> Readers {
        #[cfg(feature = "split")]
        let (mut read, mut read_at) = (
            vtium::app::broker::from_root_or(config::read_file),
            vtium::app::broker::from_root_or(config::read_file),
        );
        #[cfg(not(feature = "split"))]
        let (mut read, mut read_at) = (config::read_file, config::read_file);
        let reread = {
            let args = args.to_vec();
            Box::new(move || config::load(&args, &mut read))
        };
        let args = args.to_vec();
        let at = Box::new(move |dir: &Path| {
            let mut args = args.clone();
            let mut configdir = OsString::from("--configdir=");
            configdir.push(dir);
            let end = args.iter().position(|a| a == "--").unwrap_or(args.len());
            args.insert(end, configdir);
            config::load(&args, &mut read_at)
        });
        Readers { reread, at }
    }
}

/// Runs the drawing process under the privilege split, on VT `vt`, which
/// its root process at the other end of `link` holds, reaching its seat as
/// `mode` says, and returns its exit status. The root process writes the
/// getty marker before it opens the VT, keeps the sessions through a
/// restart and tells systemd that vtium is ready, so the drawing process
/// does none of those jobs.
#[cfg(feature = "split")]
fn run_drawer(
    config: config::Config,
    readers: Readers,
    start: Start,
    heads: vtium::head::Start,
    link: vtium_broker_protocol::Link,
    vt: u16,
    mode: broker::start::Mode,
) -> u8 {
    let env: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    let role = Role::Drawer { link, vt, mode };
    status_of(run(config, readers, start, heads, env, role))
}

/// The drawing process's courier to its root process at the other end of
/// `link`, and its VT `vt` as `mode` says: through the root process in
/// direct mode, and in seat mode through libseat, with the switches
/// through the root process.
///
/// References:
/// - ADR-1400 D4, "Seat mode under the split": the drawer takes the cards,
///   the input devices and the switch signals from libseat, and asks the
///   broker for VT switches and every process job.
#[cfg(feature = "split")]
fn drawer_vt(
    lp: &mut Loop<App>,
    link: vtium_broker_protocol::Link,
    vt: u16,
    mode: broker::start::Mode,
) -> io::Result<(Rc<vtium_broker_protocol::Courier>, Box<dyn SeatVt>)> {
    match mode {
        broker::start::Mode::Direct => {
            let (courier, vt) = vtium::app::broker::through_broker(link, vt);
            Ok((courier, Box::new(vt)))
        }
        broker::start::Mode::Seatd => seat_vt(lp, link, vt, "seatd"),
        broker::start::Mode::Logind => seat_vt(lp, link, vt, "logind"),
    }
}

/// The drawing process's seat from `manager`, seatd or logind, on VT `vt`,
/// with its courier to the root process at the other end of `link`. The
/// root process held libseat to that manager through `LIBSEAT_BACKEND`,
/// and under logind named the drawing process's greeter session through
/// `XDG_SESSION_ID`. A drawing process that its seat manager does not
/// answer cannot take its seat, so it stops.
#[cfg(all(feature = "split", feature = "libseat"))]
fn seat_vt(
    lp: &mut Loop<App>,
    link: vtium_broker_protocol::Link,
    vt: u16,
    manager: &str,
) -> io::Result<(Rc<vtium_broker_protocol::Courier>, Box<dyn SeatVt>)> {
    use vtium_platform::seat::{Chosen, DrawerSeat};
    let courier = Rc::new(vtium_broker_protocol::Courier::new(link));
    let started =
        DrawerSeat::start_through_broker(lp, Rc::clone(&courier), vt, |app: &mut App| {
            app.vt.get::<DrawerSeat>()
        })?;
    match started {
        Chosen::Seat(seat) => Ok((courier, Box::new(seat))),
        Chosen::Kernel(_) => Err(io::Error::other(broker::words::no_seat_manager(manager))),
    }
}

/// A build without libseat cannot take a seat from a seat manager, and its
/// root process never splits in seat mode, since it finds none.
#[cfg(all(feature = "split", not(feature = "libseat")))]
fn seat_vt(
    _lp: &mut Loop<App>,
    _link: vtium_broker_protocol::Link,
    _vt: u16,
    manager: &str,
) -> io::Result<(Rc<vtium_broker_protocol::Courier>, Box<dyn SeatVt>)> {
    Err(io::Error::other(broker::words::no_seat_manager(manager)))
}

/// The exit status of a run that returned `status`, its error logged.
fn status_of(status: io::Result<i32>) -> u8 {
    match status {
        Ok(code) => u8::try_from(code).unwrap_or(1),
        Err(e) => {
            log::error!("{e}");
            1
        }
    }
}

/// Ends vtium with `code` once the seat has dropped. A render thread that
/// vtium went on without at a head's drop, because its GPU driver had not
/// let go of the head's GL context in time (ADR-1303 D9), may still be
/// inside the driver. The process's exit handlers would then tear libEGL
/// and Mesa down under it, which corrupts the heap or aborts, or hangs on
/// the driver's lock. So while such a thread runs, vtium ends at once
/// without running its exit handlers, after flushing its output.
fn leave(code: u8) -> ExitCode {
    #[cfg(feature = "gpu")]
    {
        let running = vtium::painter::wait_for_left(std::time::Duration::ZERO, &*clock());
        // No test reaches this branch. It needs the vtium binary to leave a
        // render thread at its exit, which takes a GPU driver that hangs
        // destroying a head's GL context, and only the in-process test GPU
        // can stand in for one; the binary has no such source. Its parts
        // are tested apart: tests/gpu.rs leaves threads through the app and
        // counts them with `wait_for_left`, and vtium-platform's
        // `exit_now_runs_no_exit_handler` shows that `exit_now` ends a
        // process with its status and runs no exit handler.
        if running > 0 {
            vtium::words::drawing_thread_still_waiting(
                running,
                vtium::log_to::warn(module_path!()),
            );
            use std::io::Write;
            let _ = io::stdout().flush();
            log::logger().flush();
            vtium_platform::gpu::exit_now(code);
        }
    }
    ExitCode::from(code)
}

fn run_kernel(
    config: config::Config,
    readers: Readers,
    start: Start,
    heads: vtium::head::Start,
    (keeper, kept): Kept,
    env: Vec<(OsString, OsString)>,
    path: &Path,
) -> io::Result<i32> {
    let console = kernel_font(path);
    // As root on a VT, vtium listens on its control socket, which it binds
    // before its loop, so a stale socket is replaced before anyone asks.
    //
    // References:
    // - ADR-1406 D1: the control socket's `reload`, which `vtium reload` sends.
    // - ADR-1406 D8: in one process, vtium itself listens.
    let control = vtium::getty::vt_number(path).and_then(|vt| {
        vtium::control::bind_for(Path::new(vtium::getty::DIR), vt).map(|socket| (socket, vt))
    });
    let path = path.to_owned();
    // The VT opens once the loop blocks its signals: `vtium blank` finds a
    // vtium by its open VT, and its signal at the default disposition
    // would end vtium.
    let open: Open = Box::new(move |lp| {
        let (tty, num) = Tty::open(&path)?;
        #[cfg(feature = "libseat")]
        let Some((tty, num)) = (match seat(lp, Some((tty, num)))? {
            Ok(vt) => return Ok(vt),
            Err(tty) => tty,
        }) else {
            return Err(io::Error::other(vtium::words::SEAT_KEPT_VT_DID));
        };
        let vt = KernelVt::new(lp, tty, num, |app: &mut App| app.vt.get::<KernelVt<Tty>>())?;
        let restore = vt.restorer()?;
        vtium::hook::restore_first(move || restore.run());
        Ok(Box::new(vt))
    });
    let role = Role::One {
        keeper,
        kept,
        console,
        open,
        control,
    };
    run(config, readers, start, heads, env, role)
}

/// A VT and its number, or none on a system without VTs.
#[cfg(feature = "libseat")]
type VtTty = Option<(Tty, u16)>;

/// With the `libseat` feature, the seat through its seat manager when one
/// answers, on the VT `tty` when the seat has VTs (ADR-1400's L2 layer);
/// otherwise `tty`, handed back for the kernel's VT or a fake one.
#[cfg(feature = "libseat")]
fn seat(lp: &mut Loop<App>, tty: VtTty) -> io::Result<Result<Box<dyn SeatVt>, VtTty>> {
    use vtium_platform::seat::{Chosen, LibseatVt};
    let chosen = LibseatVt::start(lp, tty, |app: &mut App| app.vt.get::<LibseatVt>())?;
    Ok(match chosen {
        Chosen::Seat(vt) => Ok(Box::new(vt)),
        Chosen::Kernel(tty) => Err(tty),
    })
}

/// The kernel's font on the VT at `path`, read once at start while the
/// VT is still in text mode, for any frit's `console:` source to draw
/// from, the one OSC 50 switches to included (ADR-1200 D8). A VT already
/// in graphics mode, as when vtium starts again on it, gives none, logged
/// at debug.
fn kernel_font(path: &Path) -> Option<ConsoleFont> {
    let read = ConsoleTty::open(path)
        .map_err(|e| e.to_string())
        .and_then(|tty| vtium_platform::vt::font::read(&tty).map_err(|e| e.to_string()));
    match read {
        Ok(font) => Some(font),
        Err(e) => {
            log::debug!("the kernel's font is not read from {}: {e}", path.display());
            None
        }
    }
}

/// How the seat's VT is opened, in the loop it runs in.
type Open = Box<dyn FnOnce(&mut Loop<App>) -> io::Result<Box<dyn SeatVt>>>;

/// Where each session's pty is kept through a restart, and the ptys an
/// earlier vtium left (ADR-1401 D13).
type Kept = (vtium::survive::Keeper, Vec<(String, OwnedFd)>);

/// Which process `run` runs.
#[cfg_attr(
    feature = "split",
    expect(
        clippy::large_enum_variant,
        reason = "main makes one role, once, for the run"
    )
)]
enum Role {
    /// vtium in one process, on the VT `open` gives, with the kernel's
    /// font read at start, the keeper of its sessions, and its control
    /// socket where it has one.
    One {
        keeper: vtium::survive::Keeper,
        kept: Vec<(String, OwnedFd)>,
        console: Option<ConsoleFont>,
        open: Open,
        control: Option<(OwnedFd, u16)>,
    },
    /// The drawing process under the privilege split, on VT `vt`, which
    /// its root process at the other end of `link` holds, reaching its
    /// seat as `mode` says.
    ///
    /// References:
    /// - ADR-1400 D4, "What the broker does": the broker holds the VT,
    ///   opens the devices, starts every process vtium runs, keeps the
    ///   pty masters and passes `vtium blank` on.
    /// - ADR-1400 D4, "Seat mode under the split": under seatd, the
    ///   drawer takes its devices from libseat.
    #[cfg(feature = "split")]
    Drawer {
        link: vtium_broker_protocol::Link,
        vt: u16,
        mode: broker::start::Mode,
    },
}

/// Runs the seat as `role` says, with the head file `heads` resolved to,
/// until it ends; returns the exit status. It is compiled once, whichever
/// VT it runs on.
fn run(
    config: config::Config,
    readers: Readers,
    start: Start,
    heads: vtium::head::Start,
    env: Vec<(OsString, OsString)>,
    role: Role,
) -> io::Result<i32> {
    let mut lp: Loop<App> = Loop::new()?;
    for signal in [Signal::SIGTERM, Signal::SIGINT] {
        lp.on_signal(signal, |app: &mut App| app.request_exit(Exit::Signal))?;
    }
    // A write to a child gone returns an error in place of ending vtium.
    lp.on_signal(Signal::SIGPIPE, |_| {})?;
    // SIGHUP reloads the configuration in one process. The drawing
    // process under the privilege split leaves the reload to its root
    // process, which orders it, and logs the signal it ignores.
    //
    // References:
    // - ADR-1406 D1: SIGHUP reloads vtium.
    // - ADR-1406 D8: the drawing process ignores SIGHUP.
    #[cfg(feature = "split")]
    let drawing = matches!(role, Role::Drawer { .. });
    #[cfg(not(feature = "split"))]
    let drawing = false;
    vtium::app::reload::listen(&mut lp, drawing)?;
    // Under the privilege split, the drawing process's courier to its root
    // process.
    #[cfg(feature = "split")]
    let mut courier = None;
    let (vt, kept, console, control, supervisor) = match role {
        Role::One {
            keeper,
            kept,
            console,
            open,
            control,
        } => {
            vtium::blank::listen(&lp.handle())?;
            // systemd starts the display manager only once vtium holds its
            // VT (ADR-1500 D7, "Ready before the display manager").
            let vt = vtium::survive::notify::opened(&env, || open(&mut lp))?;
            let supervisor = supervisor_of(&env);
            (vt, (keeper, kept), console, control, Some(supervisor))
        }
        // The root process sends `vtium blank`, the kernel's messages and
        // its font as orders, so the drawing process listens for none of
        // them itself. Its parent is the root process, which a supervisor
        // watches in its place, so the root process finds the supervisor
        // and decides a trial that only a restart can end.
        #[cfg(feature = "split")]
        Role::Drawer { link, vt, mode } => {
            let (to_root, vt) = drawer_vt(&mut lp, link, vt, mode)?;
            courier = Some(to_root);
            (vt, Kept::default(), None, None, None)
        }
    };
    #[cfg(feature = "split")]
    let split = courier.is_some();
    #[cfg(not(feature = "split"))]
    let split = false;
    let clock = clock();
    // The loop's word to systemd's watchdog, or under the split to the
    // root process, which passes it on (ADR-1500 D7, the note of
    // 2026-11-29). Without a watchdog there is none.
    let now = clock();
    #[cfg(feature = "split")]
    let watchdog = match &courier {
        Some(courier) => vtium::app::broker::drawer_watchdog(&env, courier, now),
        None => vtium::survive::notify::Watchdog::systemd(&env, std::process::id(), now),
    };
    #[cfg(not(feature = "split"))]
    let watchdog = vtium::survive::notify::Watchdog::systemd(&env, std::process::id(), now);
    // A process with no root process beside it tells systemd of each
    // reload itself; under the split the root process does.
    let notifier = if split {
        None
    } else {
        vtium::survive::notify::Notifier::from_env(&env)
    };
    let mut app = App::new(config, vt, lp.handle(), clock.clone(), env);
    if let Some(notifier) = notifier {
        app.set_notifier(notifier);
    }
    #[cfg(feature = "split")]
    if let Some(courier) = courier {
        app.set_broker(courier)?;
    }
    if let Some(watchdog) = watchdog {
        app.set_watchdog(watchdog);
    }
    if let Some(font) = console {
        app.set_console_font(font);
    }
    // The state file sits beside the control socket, in the run directory
    // that only a vtium running as root has (ADR-1401 D10, D12).
    if let Some((socket, vt)) = control {
        app.listen_control(socket);
        app.write_state(vtium_settings::state::path(
            Path::new(vtium::getty::DIR),
            vt,
        ));
    }
    if let Some(supervisor) = supervisor {
        app.set_supervisor(supervisor);
    }
    app.set_config_reader(readers.reread);
    app.set_candidate_reader(readers.at);
    app.set_heads(heads);
    app.set_survival(kept.0, kept.1);
    // Under the privilege split, the root process holds the kept sessions
    // and names their consoles before any head starts.
    #[cfg(feature = "split")]
    app.take_kept_from_root();
    if !split {
        kernel_messages(&mut app);
    }

    let system = vtium_platform::input::system_layout();
    match start.input(&system) {
        Some(mut input) => {
            input.insert(&lp.handle(), |app: &mut App| app.input.as_mut());
            // The drawing process in seat mode opens its keyboards and
            // pointers through the seat manager that gave it the seat.
            #[cfg(all(feature = "split", feature = "libseat"))]
            if let Some(seat) = app.vt.get::<vtium_platform::seat::DrawerSeat>() {
                input.open_through(seat.input());
            }
            app.set_input(input);
        }
        None => log::error!("{}", vtium::words::KEYMAP_CANNOT_READ_KEYBOARD),
    }
    #[cfg(feature = "logind")]
    if let Some(input) = app.input.as_ref() {
        let applied = input.keymap().compiled().clone();
        vtium::app::keyboard_layout::follow(&lp.handle(), start.keymap_settings(), applied);
    }
    // The drawing process cannot open a device node to probe it, so it
    // reads each device's driver and name from sysfs.
    let udev = Udev::new(app.vt.seat());
    #[cfg(feature = "split")]
    let udev = udev.map(|udev| if split { udev.probing_sysfs() } else { udev });
    match udev {
        Ok(mut udev) => {
            if let Err(e) = udev.scan() {
                vtium::words::cannot_list_devices(&e, vtium::log_to::warn(module_path!()));
            }
            app.scanned();
            udev.insert(&lp.handle(), |app: &mut App| app.udev.as_mut())?;
            app.udev = Some(udev);
        }
        Err(e) => vtium::words::cannot_watch_new_devices(&e, vtium::log_to::warn(module_path!())),
    }

    let started = if start.switch {
        app.vt.activate()
    } else {
        app.vt.wait()
    };
    if let Err(e) = started.as_ref() {
        vtium::words::cannot_switch_vt(e, vtium::log_to::error(module_path!()));
    }
    if matches!(started, Ok(Switch::Done)) && app.vt.is_active() {
        log::debug!("the VT is shown");
    }
    app.start();
    app.turn(clock());

    let exit = loop {
        let wait = app.next_wake(clock());
        lp.dispatch(wait, &mut app)?;
        app.turn(clock());
        if let Some(exit) = app.finished() {
            break exit;
        }
    };
    // The sessions a keeper holds run on for the next vtium (ADR-1401
    // D13); the VT is put back before the loop's signalfd goes.
    app.release_sessions();
    drop(app);
    drop(lp);
    Ok(exit.status())
}

/// What starts this vtium again after it exits, found from `env`, its
/// environment, and its parent in `/proc`, and logged. A trial that only a
/// restart can end needs one.
///
/// References:
/// - ADR-1401 D12, "A closed candidate tried under an open policy goes back by a restart": vtium finds its supervisor at start.
fn supervisor_of(env: &[(OsString, OsString)]) -> vtium::survive::supervisor::Supervisor {
    let supervisor =
        vtium::survive::supervisor::Supervisor::find(env, Path::new("/proc"), std::process::id());
    log::info!(
        "vtium's supervisor, which starts it again after it exits: {}",
        supervisor.name()
    );
    supervisor
}

/// Reads the kernel's messages from `/dev/kmsg` through the loop, for the
/// app to show (ADR-1401 D15). Where vtium cannot open the device, it
/// logs why and shows none.
fn kernel_messages(app: &mut App) {
    match vtium::kernel::System::open() {
        Ok(system) => app.watch_kernel(system),
        Err(e) => log::info!(
            "vtium cannot read the kernel's messages from {}: {e}. It does not show them on screen.",
            vtium::kernel::KMSG
        ),
    }
}

#[cfg(test)]
mod tests {
    /// `--help`'s synopsis names every command of `vtium console`, the
    /// fallback that vtium-getty@.service runs included.
    #[test]
    fn help_names_every_console_command() {
        let help = super::help();
        for command in [
            "vtium console enable N|--all",
            "vtium console disable N|--all",
            "vtium console status",
            "vtium console fallback N",
        ] {
            assert!(help.contains(command), "{command}");
        }
    }

    /// The reader of a directory's vtium.conf reads `vtium.conf` in that
    /// directory, in place of the configuration directory the command
    /// line names, and leaves the login's command as the command line
    /// gives it, though the directory is named after vtium's options.
    #[test]
    fn a_directory_is_read_in_place_of_the_configuration_directory() {
        use super::config::keys::{CONFIGDIR, LOGIN};
        let args: Vec<std::ffi::OsString> = [
            "--configdir=/nonexistent/etc",
            "--login",
            "--",
            "/bin/sh",
            "-c",
            "exec sleep 30",
        ]
        .iter()
        .map(std::ffi::OsString::from)
        .collect();
        let mut readers = super::Readers::of(&args);
        let dir = std::path::Path::new("/nonexistent/trial");
        let loaded = (readers.at)(dir);
        assert_eq!(loaded.path, dir.join("vtium.conf"));
        assert_eq!(loaded.config.text(&CONFIGDIR), Some("/nonexistent/trial"));
        let login: Vec<&str> = loaded
            .config
            .command(&LOGIN)
            .unwrap()
            .iter()
            .map(|a| a.to_str().unwrap())
            .collect();
        assert_eq!(login, ["/bin/sh", "-c", "exec sleep 30"]);
        let installed = (readers.reread)();
        assert_eq!(
            installed.path,
            std::path::Path::new("/nonexistent/etc/vtium.conf")
        );
    }

    /// `run` opens the VT through `notify::opened`, which sends systemd
    /// `READY=1` once the VT is open, and builds the app, which opens the
    /// cards and devices, only after it (ADR-1500 D7, "Ready before the
    /// display manager"). `run` is the binary's wiring, which no test
    /// drives, so this reads its text; `survive`'s tests drive `opened`.
    #[test]
    fn run_tells_systemd_it_is_ready_once_the_vt_is_open() {
        let source = include_str!("main.rs");
        let body = source
            .split_once("\nfn run(")
            .and_then(|(_, rest)| rest.split_once("\nfn "))
            .map(|(body, _)| body)
            .unwrap();
        let opened = body
            .find("vtium::survive::notify::opened(&env, || open(&mut lp))?")
            .expect("run opens the VT through notify::opened");
        assert_eq!(
            body.matches("open(&mut lp)").count(),
            1,
            "the VT opens once"
        );
        let app = body.find("App::new(").unwrap();
        assert!(opened < app, "READY=1 comes before the app opens the cards");
    }

    /// `run` finds the supervisor of vtium in one process and gives it to
    /// the app before the loop starts, so a trial that only a restart can
    /// end is refused where nothing would start vtium again. The drawing
    /// process finds none, since its parent is the root process; under the
    /// split the root process finds it and gives it to its reloads, which
    /// decide such a trial. `run` and the root process's start are the
    /// binary's wiring, which no test drives, so this reads their text;
    /// `survive::supervisor`'s tests drive the search, and the broker's
    /// tests drive the root process's decision.
    #[test]
    fn run_gives_the_app_the_supervisor_it_finds_in_one_process() {
        let source = include_str!("main.rs");
        let body = source
            .split_once("\nfn run(")
            .and_then(|(_, rest)| rest.split_once("\nfn "))
            .map(|(body, _)| body)
            .unwrap();
        let (one, drawer) = body
            .split_once("Role::Drawer { link, vt, mode } =>")
            .unwrap();
        assert!(one.contains("let supervisor = supervisor_of(&env);"));
        assert!(
            !drawer
                .split_once("};")
                .unwrap()
                .0
                .contains("supervisor_of(")
        );
        let given = body.find("app.set_supervisor(supervisor)").unwrap();
        let looped = body.find("let exit = loop {").unwrap();
        assert!(given < looped, "the supervisor is set before the loop");
        let root = include_str!("broker/begun.rs");
        assert!(
            root.contains("reloads.watched_by(crate::supervisor_of(&self.env));"),
            "the root process finds the supervisor"
        );
    }

    /// The drawing process runs the seat on the VT its root process holds:
    /// it asks the root process for every device it uses, opens none
    /// itself, and ends with the signal's status at the root process's
    /// stop. A stand-in root process refuses each request on a thread of
    /// its own.
    #[cfg(feature = "split")]
    #[test]
    fn the_drawing_process_runs_through_its_root_process_until_it_stops() {
        use vtium_broker_protocol::{Errno, Got, Link, Order, Request};
        let (root, theirs) = Link::pair().unwrap();
        root.order(&Order::Stop, None).unwrap();
        let seen = std::thread::spawn(move || {
            let mut seen = Vec::new();
            loop {
                let mut fds = [rustix::event::PollFd::new(
                    &root,
                    rustix::event::PollFlags::IN,
                )];
                let bound = rustix::event::Timespec {
                    tv_sec: 30,
                    tv_nsec: 0,
                };
                assert_eq!(rustix::event::poll(&mut fds, Some(&bound)).unwrap(), 1);
                match root.next_request().unwrap() {
                    Got::Message(Ok(request)) => {
                        let refused = Err(Errno(libc::ENOENT as u16));
                        let answer = match &request {
                            Request::OpenDevice { device, .. } => Some(Order::Device {
                                device: *device,
                                opened: refused,
                            }),
                            Request::TakeMaster { device } => Some(Order::Master {
                                device: *device,
                                taken: false,
                            }),
                            Request::OpenSession { console, .. } => Some(Order::Pty {
                                console: console.clone(),
                                opened: refused,
                                master: false,
                            }),
                            Request::StartHelper { helper, .. } => Some(Order::Helper {
                                helper: *helper,
                                started: refused,
                            }),
                            _ => None,
                        };
                        if let Some(answer) = answer {
                            root.order(&answer, None).unwrap();
                        }
                        seen.push(request);
                    }
                    Got::Message(Err(refused)) => panic!("{refused:?}"),
                    Got::Nothing => {}
                    Got::Closed => return seen,
                }
            }
        });
        let args: Vec<std::ffi::OsString> = ["--login", "--", "/bin/true"]
            .iter()
            .map(std::ffi::OsString::from)
            .collect();
        let loaded = super::config::load(&args, &mut |_: &std::path::Path| Ok(None));
        let start = super::Start::new(&loaded.config, String::new());
        let heads = vtium::head::rules(&loaded.path, &loaded.file).on_vt(Some(7));
        let readers = super::Readers {
            reread: Box::new(move || {
                super::config::load(&args, &mut |_: &std::path::Path| Ok(None))
            }),
            at: Box::new(|_: &std::path::Path| {
                super::config::load(&[], &mut |_: &std::path::Path| Ok(None))
            }),
        };
        let role = super::Role::Drawer {
            link: Link::passed(theirs).unwrap(),
            vt: 7,
            mode: super::broker::start::Mode::Direct,
        };
        let status = super::run(loaded.config, readers, start, heads, Vec::new(), role).unwrap();
        assert_eq!(
            status,
            vtium::app::Exit::Signal.status(),
            "stopped by its root process"
        );
        let seen = seen.join().unwrap();
        // the switch to its VT goes through the root process too
        assert!(seen.contains(&Request::SwitchVt { vt: 7 }), "{seen:?}");
        for request in &seen {
            if let Request::OpenDevice { path, .. } = request {
                assert!(path.as_str().starts_with("/dev/"), "{seen:?}");
            }
        }
    }

    /// `--version` keeps its first line as it was, so a reader of that line
    /// alone sees no change, and adds the revision and the features, each
    /// read here from the build itself.
    #[test]
    fn version_names_the_revision_and_the_features_built() {
        let text = super::version();
        let lines: Vec<&str> = text.lines().collect();
        let built: Vec<&str> = [
            ("bidi", cfg!(feature = "bidi")),
            ("filters", cfg!(feature = "filters")),
            ("gpu", cfg!(feature = "gpu")),
            ("images", cfg!(feature = "images")),
            ("libseat", cfg!(feature = "libseat")),
            ("logind", cfg!(feature = "logind")),
            ("scroll-pan", cfg!(feature = "scroll-pan")),
            ("session-processes", cfg!(feature = "session-processes")),
            ("smooth-scroll", cfg!(feature = "smooth-scroll")),
            ("split", cfg!(feature = "split")),
        ]
        .iter()
        .filter(|(_, on)| *on)
        .map(|(name, _)| *name)
        .collect();
        let features = if built.is_empty() {
            "features none".to_owned()
        } else {
            format!("features {}", built.join(" "))
        };
        assert_eq!(
            lines,
            [
                format!("vtium {}", env!("CARGO_PKG_VERSION")).as_str(),
                format!("revision {}", vtium::logger::REVISION).as_str(),
                features.as_str(),
            ],
            "{text}"
        );
        assert!(text.ends_with('\n'), "{text:?}");
    }
}
