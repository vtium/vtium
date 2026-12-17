//! The privilege split's lines in the journal that a person reads after a
//! start: why vtium runs as one process where it would split, why the root
//! process refuses a request of the drawing process in seat mode, why the
//! drawing process stops when its seat manager does not answer it, why
//! the drawing process's greeter session does not open under logind, why
//! a reload changed nothing or did not reach systemd, and why a trial of a
//! new configuration was refused or goes back by a restart, and why the
//! state file was not written.

use std::fmt;

/// The journal line of a vtium started as root on a machine without the
/// system account `account`, which runs as one process.
pub fn no_account(account: &str) -> String {
    format!("vtium runs as one process, as root. The system account {account} does not exist.")
}

/// The journal line of a vtium started as root on a kernel below vtium's
/// floor, which runs as one process: `abi` is the kernel's answer to
/// landlock's version query, the highest ABI it supports or the error
/// that says it has no landlock.
///
/// References:
/// - ADR-1400 D4, "The kernel floor": one line that says the kernel is
///   below the floor and names the landlock ABI it found.
pub fn below_floor(abi: &std::io::Result<u32>) -> String {
    let found = match abi {
        Ok(v) => format!("landlock ABI {v}"),
        Err(e) => format!("no landlock ABI ({e})"),
    };
    format!(
        "vtium runs as one process, as root. This kernel is below vtium's floor and reports {found}. vtium splits into two processes only from landlock ABI {floor_abi}, of Linux 6.12, with landlock among the active security modules.",
        floor_abi = vtium_platform::landlock::FLOOR_ABI
    )
}

/// The journal line of a vtium started as root where seatd serves the
/// seat and the system account `account`, which the drawing process runs
/// as, may not connect to seatd's socket. vtium then runs as one process.
pub fn seatd_unreachable(account: &str) -> String {
    format!(
        "vtium runs as one process, as root. The system account {account} cannot connect to seatd's socket. Add the account {account} to the group of seatd's socket, as vtium's package does."
    )
}

/// The journal line, written once, when the drawing process asks the root
/// process in seat mode to open a device or to take DRM master, which
/// `manager`, seatd or logind, serves there.
pub fn seat_mode_refuses(manager: &str) -> String {
    format!(
        "vtium's root process refuses the request of its rendering process. In seat mode, {manager} serves the devices and DRM master, and the root process opens no device."
    )
}

/// The journal line of a drawing process in seat mode that `manager`,
/// seatd or logind, does not answer, which stops, so the root process
/// exits with a failure.
pub fn no_seat_manager(manager: &str) -> String {
    format!(
        "The rendering process stopped because {manager} did not respond to its request for the seat."
    )
}

/// The journal line of a vtium started as root in a logind session of its
/// own, as seat mode's unit for one process, `vtium-seat@.service`, opens
/// it. That session serves its seat, and vtium runs as one process.
pub const ONE_PROCESS_SEAT_UNIT: &str = "vtium runs as one process, as root. vtium runs in a logind session of its own, as on seat mode's unit vtium-seat@.service, and takes its seat from that session. On vtium-seat-split@.service, vtium runs in seat mode as a root process and a rendering process.";

/// Why the drawing process's greeter session did not open: the worker
/// that opens it gave no answer in time.
pub const GREETER_NO_ANSWER: &str =
    "the process that opens the rendering process's logind session gave no answer";

/// Why the drawing process's greeter session did not open: the worker's
/// answer was not one vtium reads.
pub const GREETER_GARBLED: &str = "the process that opens the rendering process's logind session gave an answer that vtium cannot read";

/// Why the drawing process's greeter session did not open: PAM refused it,
/// as `why` says.
pub fn greeter_refused(why: &str) -> String {
    format!("PAM did not open the rendering process's logind session: {why}")
}

/// The journal line of the worker that opens the greeter session, started
/// without a VT's number or without its socket.
pub const GREETER_NO_VT: &str = "vtium's greeter worker needs a VT's number and a socket to vtium's root process. vtium's root process gives the worker both. Do not start the worker by hand.";

/// The journal line of a root process whose drawing process's greeter
/// session does not open, `why`, which then exits with a failure.
pub fn no_greeter(why: &str) -> String {
    format!(
        "vtium stops. vtium cannot open the logind session that its rendering process takes the seat from: {why}"
    )
}

/// The journal line of a root process whose drawing process's greeter
/// session ended while the drawing process ran, which then stops the
/// drawing process and exits with a failure.
pub const GREETER_ENDED: &str = "vtium stops the rendering process because the logind session that provided its seat has ended.";

/// The log's line for a session on `place` that runs in the scope `unit`,
/// as vtium in one process writes it.
pub fn in_scope(place: &str, unit: &str) -> String {
    format!("The session on {place} runs in the systemd scope {unit}.")
}

/// The log's line for a session on `place` that the root process cannot
/// move into a scope of its own, because of `why`. The session then
/// starts in vtium's unit, outside every logind session, where
/// `pam_systemd` still gives it a logind session of its own.
pub fn no_scope(place: &str, why: &str) -> String {
    format!(
        "The session on {place} starts without a systemd scope of its own. vtium cannot move the session into a scope, because {why}. The session starts in vtium's unit, and logind still gives the session a logind session of its own."
    )
}

/// The journal line of a reload whose vtium.conf holds more bytes than
/// the order to the drawing process can carry, so nothing changes.
pub const RELOAD_TOO_LONG: &str = "vtium did not reload vtium.conf and keeps its current configuration. The file is longer than vtium reads.";

/// The journal line of a reload whose vtium.conf the root process cannot
/// hand to the drawing process, because of `why`, so nothing changes.
pub fn reload_not_passed(why: &std::io::Error) -> String {
    format!(
        "vtium did not reload vtium.conf and keeps its current configuration. vtium's root process cannot hand the file to its rendering process: {why}"
    )
}

/// The journal line of a reload that the drawing process did not apply,
/// though the root process found that the file applies, with the
/// drawing process's answer, `answer`.
pub fn drawer_not_applied(answer: &str) -> String {
    format!(
        "The rendering process could not apply the reloaded vtium.conf. The displays retain the current configuration. Response: {answer}"
    )
}

/// The journal line of a reload that cannot tell systemd that it began
/// or ended, because of `why`. The reload goes on.
pub fn systemd_not_told(why: &std::io::Error) -> String {
    format!(
        "systemctl may show the wrong state. vtium cannot tell systemd that a reload began or ended: {why}"
    )
}

/// The journal line of a reload that SIGHUP or a request asked for while
/// a trial of a new configuration runs, so nothing changes.
pub const RELOAD_TRIAL_RUNNING: &str =
    "vtium cannot reload vtium.conf during a live trial. Try again when the trial ends.";

/// The journal line of a trial asked for when no candidate is staged in
/// the VT's run directory, or the staged files fail the check.
pub const NO_CANDIDATE: &str = "vtium did not start a live trial. The trial folder in vtium's run folder holds no new configuration, or root alone does not own the files there.";

/// The journal line of a preview that names no session a display group
/// could hold, so vtium does not try it.
pub const PREVIEW_NO_SESSION: &str = "vtium did not start the live trial of a route. The request names no session, and only a session on this VT can keep the route.";

/// The journal line of a preview whose new configuration closes the open
/// policy, so vtium does not try it.
pub const PREVIEW_CLOSES_POLICY: &str = "vtium did not start the live trial of a route. The new configuration uses a closed policy, and a live trial of a route cannot turn on the closed policy.";

/// The journal line of a trial whose candidate, the vtium.conf at `path`,
/// would not apply as a reload, so nothing changes.
pub fn not_tried(path: &std::path::Path) -> String {
    let path = path.display();
    format!(
        "Cannot start a live trial. vtium cannot apply {path} by reloading vtium.conf. Run vtium check-config {path} for details."
    )
}

/// The journal line of a trial whose candidate the root process cannot
/// hand to the drawing process, because of `why`, so nothing changes.
pub fn trial_not_passed(why: &std::io::Error) -> String {
    format!(
        "vtium did not start a live trial of a new configuration. vtium's root process cannot hand the file to its rendering process: {why}"
    )
}

/// The journal line of a trial that the drawing process did not start,
/// with its answer, `answer`, so nothing changes.
pub fn drawer_not_tried(answer: &str) -> String {
    format!(
        "The rendering process could not start a live trial of the new configuration. No changes made. Response: {answer}"
    )
}

/// The journal line of a trial whose candidate, the vtium.conf at `path`,
/// would close the open policy while no supervisor starts vtium again
/// after it exits, so the root process refuses it and nothing changes.
pub fn no_supervisor(path: &std::path::Path) -> String {
    let path = path.display();
    format!(
        "vtium did not start a live trial of the configuration in {path}. The configuration closes the open policy. Only a restart of vtium can go back from a closed policy. No supervisor that vtium knows starts vtium's root process again: systemd, runsv, s6-supervise, supervise-daemon or init."
    )
}

/// The journal line of a trial that goes back by a restart, because the
/// new configuration closed the policy that was open, with `supervisor`,
/// the name of what starts vtium again. The root process then stops its
/// drawing process and exits with the status 100.
pub fn back_by_restart(supervisor: &str) -> String {
    format!(
        "vtium restarts to go back to the configuration from before the live trial. The new configuration closed the policy, and a closed policy stays closed while vtium runs. vtium's root process stops its rendering process and exits with status 100. The sessions do not stop. {supervisor} starts vtium again with the installed vtium.conf."
    )
}

/// The journal line of a trial whose connection closed before
/// vtium-config installed the new configuration.
pub const TRIAL_CLOSED: &str = "vtium goes back to the configuration from before the live trial. The connection that asked for the live trial closed before vtium-config installed the new configuration.";

/// The journal line when vtium's drawing process went back from a trial
/// at its own limit after the root process had kept the new
/// configuration, which is installed now, so the root process reloads it.
pub const KEPT_TRIAL_REVERTED: &str = "vtium reloads the installed configuration because the rendering process reverted the new configuration after installation.";

/// The log line of a root process whose loop cannot watch its control
/// socket, with `why`.
pub fn control_unwatched(why: &std::io::Error) -> String {
    format!(
        "vtium reload cannot reach vtium's root process. SIGHUP still reloads vtium. The root process cannot watch its control socket: {why}"
    )
}

/// The journal line of a session process that died and starts again, on
/// the same pty master with a blank terminal, while its console's session
/// runs on.
#[cfg(feature = "session-processes")]
pub fn session_process_restarted(
    console: &super::protocol::ConsoleRef,
    status: super::protocol::Status,
) -> String {
    format!(
        "display-group {head}: console {console}: the session process ended ({status:?}), so vtium starts it again with a blank screen. The session runs on.",
        head = console.head.as_str(),
        console = console.console
    )
}

/// The journal line of a session process that ended too soon after its
/// start too many times running, so vtium does not start it again.
#[cfg(feature = "session-processes")]
pub fn session_process_too_quick(console: &super::protocol::ConsoleRef) -> String {
    format!(
        "display-group {head}: console {console}: vtium does not start the session process again. The session process ended within {quick} s of its start {times} times in a row.",
        head = console.head.as_str(),
        console = console.console,
        quick = vtium::respawn::QUICK.as_secs(),
        times = vtium::respawn::QUICK_RESTARTS.saturating_add(1)
    )
}

/// A warning that `Begun::read` logs.
pub fn cannot_make_run_directory<R>(
    vt: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot make its run folder for tty{vt}: {e}"
    ))
}

/// A warning that `Begun::processes` logs.
#[cfg(feature = "images")]
pub fn root_process_starts_image<R>(
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's root process starts no image helper: {why}"
    ))
}

/// A warning that `Closer::close` logs.
pub fn root_process_cannot_start<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's root process leaves open the descriptors that its rendering process sends. The root process cannot start the thread that closes them: {e}"
    ))
}

/// An error that `vt_path` gives.
pub const VT_FOUND: &str = "no VT found";

/// A warning that `Devices::turn` logs.
pub fn root_process_cannot_tell<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's root process cannot tell its rendering process about the VT: {e}"
    ))
}

/// A warning that `worker` logs.
pub fn greeter_worker_cannot_answer<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's greeter worker cannot answer vtium's root process: {e}"
    ))
}

/// A warning that `worker` logs.
pub fn greeter_worker_cannot_close<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's greeter worker cannot close the session: {e}"
    ))
}

/// A warning that `Helpers::start_image` logs.
#[cfg(feature = "images")]
pub fn ptys_owner_uid_user<R>(
    owner: impl fmt::Display,
    logind: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium starts the image helper as uid {logind}, the user of the session's logind session, and not as the pty's owner, uid {owner}"
    ))
}

/// A warning that `Helpers::start_font` logs.
pub fn root_process_cannot_start_2<R>(
    what: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's root process cannot start the font helper: {what}: {e}"
    ))
}

/// An error that `Helpers::start_font` gives.
pub const ITS_SOCKET: &str = "its socket";

/// An error that `Helpers::start_font` gives.
pub const ITS_DESCRIPTORS: &str = "its descriptors";

/// An error that `drawers_vt` gives.
pub const ROOT_PROCESS_GAVE_DRAWING: &str =
    "vtium's root process gave its rendering process no VT number";

/// An error that `drawers_vt` gives.
pub const ROOT_PROCESS_GAVE_DRAWING_2: &str =
    "vtium's root process gave its rendering process no mode it knows";

/// An error that `broker` gives.
pub fn is_not_a_vt(path: impl fmt::Display) -> String {
    format!("{path} is not a VT")
}

/// A warning that `broker` logs.
pub fn cannot_reach_systemds_notification<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "systemd's watchdog may stop vtium. vtium cannot reach systemd's notification socket: {e}"
    ))
}

/// A warning that `broker` logs.
pub fn cannot_tell_systemd_ready<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot tell systemd that vtium is ready: {e}"
    ))
}

/// A warning that `broker` logs.
pub fn cannot_make_folder_gpu<R>(
    cache: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "The GPU driver compiles its shaders again at each start of the rendering process. vtium cannot make the folder {cache} for the driver's shader cache: {e}. The driver's disk cache is off."
    ))
}

/// A warning that `broker` logs.
pub fn cannot_pass_drawing_process<R>(
    order: impl fmt::Debug,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot pass {order:?} to its rendering process: {e}"
    ))
}

/// An error that `Outbox::order` gives.
pub const ORDER_GOES_DESCRIPTOR_EXACTLY: &str =
    "an order goes with a descriptor exactly when it carries one";

/// An error that `Outbox::order` gives.
pub fn orders_already_wait_drawing(queue: impl fmt::Display) -> String {
    format!("{queue} commands are already waiting for the rendering process")
}

/// A warning that `PowerKeys::run` logs.
pub fn root_process_does_run<R>(
    name: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's root process does not run {name}, because vtium.conf binds no keys to it"
    ))
}

/// An error line that `PowerKeys::run` logs.
pub fn cannot_watch_suspend<R>(
    name: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{name}: vtium cannot watch for a suspend: {e}"
    ))
}

/// How `Line::fmt` writes a `Line` as text.
pub fn drawing_process_sent_message<R>(
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium refuses and ignores a message from its rendering process: {why}"
    ))
}

/// How `Line::fmt` writes a `Line` as text.
pub fn drawing_process_sent_more<R>(
    latest: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's rendering process sent 1 more message that vtium refuses and ignores: {latest}"
    ))
}

/// How `Line::fmt` writes a `Line` as text.
pub fn drawing_process_sent_more_2<R>(
    count: impl fmt::Display,
    latest: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's rendering process sent {count} more messages that vtium refuses and ignores. The latest: {latest}"
    ))
}

/// A warning that `Processes::tick` logs.
pub fn root_process_cannot_tell_2<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's root process cannot tell its rendering process: {e}"
    ))
}

/// A warning that `SessionProcesses::spawn` logs.
#[cfg(feature = "session-processes")]
pub fn root_process_cannot_start_3<R>(
    what: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's root process cannot start a session process: {what}: {e}"
    ))
}

/// An error that `SessionProcesses::spawn` gives.
#[cfg(feature = "session-processes")]
pub const ITS_PROCESS: &str = "its process";

/// An error that `SessionProcesses::spawn` gives.
#[cfg(feature = "session-processes")]
pub const ITS_PTY: &str = "its pty";

/// A warning that `wake_at_exit` logs.
pub fn root_process_cannot_watch<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's root process learns of the exit of a process that it started only at its next event. The root process cannot watch the process: {e}"
    ))
}

/// A warning that `Sessions::open` logs.
pub fn head_console_root_process<R>(
    head: impl fmt::Display,
    console: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display-group {head}: console {console}: vtium's root process cannot start the session: {e}"
    ))
}

/// An error that `Sessions::start` gives.
pub const COMMAND_RUN: &str = "no command to run";

/// A warning that `adopt` logs.
pub fn head_console_cannot_size<R>(
    head: impl fmt::Display,
    console: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "display-group {head}: console {console}: vtium cannot set the size of the recovered session: {e}"
    ))
}

/// An error line that `split` logs.
pub fn cannot_start_drawing_process<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium cannot start its rendering process: {e}"
    ))
}

/// An error that `gpu_cache` gives.
pub fn symbolic_link_folder(root: impl fmt::Display) -> String {
    format!("{root} is a symbolic link or not a folder")
}

/// An error that `gpu_cache` gives.
pub fn belongs_user_id_uses(
    root: impl fmt::Display,
    st_uid: impl fmt::Display,
    by: impl fmt::Display,
) -> String {
    format!(
        "{root} belongs to user id {st_uid}. vtium uses the folder only when user id {by} owns it"
    )
}

/// An error that `gpu_cache` gives.
pub fn other_accounts_can_write(root: impl fmt::Display, gpu_cache: impl fmt::Display) -> String {
    format!(
        "another account could replace the folder {gpu_cache} inside {root} because other accounts can write to {root}"
    )
}

/// An error that `gpu_cache` gives.
pub fn other_accounts_cannot_enter(
    root: impl fmt::Display,
    gpu_cache: impl fmt::Display,
) -> String {
    format!(
        "the account that draws cannot reach the folder {gpu_cache} inside {root}, because other accounts cannot enter {root}"
    )
}

/// An error that `gpu_cache` gives.
pub fn symbolic_link_folder_2(gpu: impl fmt::Display) -> String {
    format!("{gpu} is a symbolic link or not a folder")
}

/// An error that `gpu_cache` gives.
pub fn belongs_user_id_which(gpu: impl fmt::Display, owner: impl fmt::Display) -> String {
    format!(
        "{gpu} belongs to user id {owner}, which is neither vtium's root process nor the account that draws"
    )
}

/// An error that `begin` gives.
pub const ROOT_PROCESS_PASSED_SOCKET: &str =
    "vtium's root process passed no socket on descriptor 3";

/// A warning that `Store::hang_up` logs.
pub fn hangs_up_session_kept<R>(
    describe: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "{describe}: vtium hangs up the session that the last vtium kept because {why}"
    ))
}

/// A warning that `Store::hang_up` logs.
pub const HANGS_UP_SESSION_KEPT: &str =
    "vtium hangs up a session that the last vtium kept under a name that vtium does not know";

/// A warning that `Store::give_up` logs.
pub fn root_process_can_longer<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "The sessions end if vtium restarts. vtium's root process can no longer keep the sessions' ptys: {e}"
    ))
}

/// Text that `Store::waiting` shows or passes on.
pub const ANOTHER_SESSION_KEPT_SAME: &str = "another session was kept for the same console";

/// Text that `Store::waiting` shows or passes on.
pub const HEAD_CONF: &str = "the display group of the session is not in vtium.conf";

/// An error line that `turns` logs.
pub fn cannot_watch_drawing_process<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium stops the rendering process because vtium cannot watch the process: {e}"
    ))
}

/// An error line that `turns` logs.
pub fn root_process_cannot_wait<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium stops its rendering process. vtium's root process cannot wait for events: {e}"
    ))
}

/// A warning that `turns` logs.
pub fn root_process_cannot_send<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's root process cannot send to its rendering process: {e}"
    ))
}

/// A warning that `turns` logs.
pub fn root_process_cannot_answer<R>(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium's root process cannot answer its rendering process: {e}"
    ))
}

/// An error line that `turns` logs.
pub fn drawing_process_did_start<R>(
    as_millis: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium stops the rendering process because it did not start within {as_millis} ms"
    ))
}

/// A warning that `turns` logs.
pub fn drawing_process_did_stop<R>(
    as_millis: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium kills the rendering process because it did not stop within {as_millis} ms"
    ))
}

/// The journal line of a state file the drawing process sent that the root
/// process could not read as one, so it wrote nothing.
pub const STATE_NOT_READ: &str = "vtium's root process did not write the state file. The root process cannot read what the rendering process sent as a state file. vtium status shows the state of the last write.";

/// The journal line of a state file the root process could not write, with
/// `path`, the file, and `error`, why.
pub fn state_not_written(path: &str, error: &dyn fmt::Display) -> String {
    format!(
        "vtium's root process cannot write the state file {path}: {error}. vtium status shows the state of the last write."
    )
}
