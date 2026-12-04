//! The broker's loop: it waits within its bound for the drawer to say it
//! runs, serves the drawer's requests, notes the messages it refuses,
//! stops the drawer within its bound, and puts the VT back once after any
//! end of the drawer.
//!
//! References:
//! - ADR-1400 D4, "Start, stop and exit": the bounds and the broker's exit status.

use std::os::fd::AsFd;
use std::time::Instant;

use vtium_platform::event_loop::Loop;

use super::outbox::Outbox;
use super::protocol::{Got, Link, Request};
use super::refusals::Refusals;
use super::serve::Serve;
use super::start::Started;
use super::watch::{FAILURE, RESTART, Seen};
use super::words;
use super::{Bounds, descriptors, watch};
#[cfg(doc)]
use super::{outbox, protocol::Order, refusals};

/// Runs the broker's loop for the started `drawer` until the drawer ends,
/// and returns the broker's exit status.
///
/// - The drawer has [`Bounds::start`] to say it runs. A drawer that exits
///   first, or is not ready by then, is a failed start: the broker stops
///   it, puts the VT back and exits with a failure.
/// - The broker serves each other request through `serve`.
/// - The broker ignores each message that the protocol's reader refuses,
///   answers it with an error when its kind waits for an answer, and goes
///   on serving the drawer. [`refusals`] keeps the log of such messages
///   short.
/// - The broker never waits for room in the drawer's socket. [`outbox`]
///   holds the orders the socket cannot take yet, and the broker reads no
///   request while that queue is full.
/// - When something asks the broker to stop, it sends the drawer
///   [`Order::Stop`] and waits [`Bounds::stop`] for the drawer to exit.
/// - When the drawer closes its socket, the broker puts the VT back at
///   once, and waits the same bound for the drawer to exit.
/// - When [`Serve::restarts`] says that a trial went back by a restart,
///   the broker stops the drawer the same way, and once the drawer has
///   ended it exits with [`RESTART`], whatever the drawer's own status,
///   so the supervisor starts vtium again.
/// - A drawer still running at the end of the stop bound gets `SIGKILL`.
///
/// `restore` puts the VT back. The broker calls it exactly once, after
/// any end of the drawer, and then [`Serve::end`] once. Once the drawer
/// has said it runs, the broker exits with the drawer's own status, or
/// with [`RESTART`] after a restart was asked for. It
/// exits with a failure instead when a signal killed the drawer, or when
/// the VT hung up, as vtium in one process does at a hangup.
///
/// References:
/// - ADR-1400 D4, "Start, stop and exit": the broker's exit status.
/// - ADR-1401 D9: under the closed policy, systemd restarts vtium after a
///   failure, and no getty takes the VT.
/// - ADR-1401 D12, "A closed candidate tried under an open policy goes back by a restart": the root process exits with the status 100.
/// - ADR-1401 D13: the sessions the keeper holds run on when vtium leaves.
pub fn run(
    lp: &mut Loop<Seen>,
    link: &Link,
    drawer: &Started,
    serve: &mut dyn Serve,
    restore: &mut dyn FnMut(),
    bounds: Bounds,
    clock: &dyn Fn() -> Instant,
) -> u8 {
    let mut refusals = Refusals::default();
    let status = turns(
        lp,
        link,
        drawer,
        serve,
        restore,
        bounds,
        clock,
        &mut refusals,
    );
    if let Some(line) = refusals.end() {
        log::warn!(target: "broker", "{line}");
    }
    serve.end();
    status
}

/// The turns of [`run`]'s loop, which note each refused message in
/// `refusals`.
#[expect(
    clippy::too_many_arguments,
    reason = "run's arguments and the log of refused messages that run writes out at the end"
)]
fn turns(
    lp: &mut Loop<Seen>,
    link: &Link,
    drawer: &Started,
    serve: &mut dyn Serve,
    restore: &mut dyn FnMut(),
    bounds: Bounds,
    clock: &dyn Fn() -> Instant,
    refusals: &mut Refusals,
) -> u8 {
    let pidfd = drawer.pidfd.as_fd();
    let mut back = Restore {
        restore,
        done: false,
    };
    let mut out = Outbox::new(link);
    let mut closer = descriptors::Closer::default();
    let mut socket = match watch::watch(lp, link.as_fd(), pidfd) {
        Ok(watched) => Some(watched),
        Err(e) => {
            words::cannot_watch_drawing_process(&e, vtium::log_to::error("broker"));
            watch::kill(pidfd);
            back.run();
            return FAILURE;
        }
    };
    let started = clock();
    let ready_by = started.checked_add(bounds.start).unwrap_or(started);
    let mut ready = false;
    // Set once the start fails or the VT hangs up, whatever the drawer's
    // own status. vtium in one process exits with a failure at a hangup,
    // so systemd restarts it under the closed policy, and the broker does
    // the same.
    let mut failed = false;
    // Set once a trial went back by a restart: the broker leaves with
    // RESTART, so the supervisor starts vtium again.
    let mut restart = false;
    let mut stop_by: Option<Instant> = None;
    let stop_at = |now: Instant| Some(now.checked_add(bounds.stop).unwrap_or(now));
    let status = |ended: watch::Ended, ready: bool, failed: bool, restart: bool| match (
        ready && !failed,
        restart,
    ) {
        (true, true) => RESTART,
        (true, false) => ended.status(),
        (false, _) => FAILURE,
    };
    loop {
        // What the loop saw besides the drawer's requests, such as the VT's
        // switches, before the loop waits again; and whether the VT hung
        // up, which stops the drawer.
        let hung_up = serve.turn(clock(), &mut out);
        failed |= hung_up;
        // While the queue of orders is full, the broker reads no requests
        // and waits for room; while any order waits, it watches for room.
        if let Some(watched) = socket.as_mut()
            && let Err(e) = watched.want(lp, !out.full(), out.waiting())
        {
            words::cannot_watch_drawing_process(&e, vtium::log_to::error("broker"));
            watch::kill(pidfd);
            back.run();
            return FAILURE;
        }
        let mut seen = Seen {
            stop: hung_up,
            ..Seen::default()
        };
        let now = clock();
        let deadline = [
            stop_by,
            (!ready).then_some(ready_by),
            refusals.due(),
            serve.due(),
        ]
        .into_iter()
        .flatten()
        .min();
        if let Err(e) = lp.dispatch(
            deadline.map(|d| d.saturating_duration_since(now)),
            &mut seen,
        ) {
            words::root_process_cannot_wait(&e, vtium::log_to::error("broker"));
            watch::kill(pidfd);
            back.run();
            return FAILURE;
        }
        if seen.room
            && let Err(e) = out.flush()
        {
            words::root_process_cannot_send(&e, vtium::log_to::warn("broker"));
        }
        // The socket first, so a ready that the drawer sent before it
        // exited counts.
        if (seen.socket || seen.exited) && socket.is_some() {
            while !out.full() {
                match link.next_request() {
                    Ok(Got::Message(Ok(Request::Ready))) => {
                        ready = true;
                        serve.alive();
                    }
                    Ok(Got::Message(Ok(request))) => {
                        if let Err(e) = serve.serve(request, &mut out) {
                            words::root_process_cannot_answer(&e, vtium::log_to::warn("broker"));
                        }
                    }
                    Ok(Got::Message(Err(refused))) => {
                        closer.close(refused.descriptors);
                        if let Some(line) = refusals.note(refused.why, clock()) {
                            log::warn!(target: "broker", "{line}");
                        }
                        if let Some(answer) = refused.answer
                            && let Err(e) = out.order(answer, None)
                        {
                            words::root_process_cannot_answer(&e, vtium::log_to::warn("broker"));
                        }
                    }
                    Ok(Got::Nothing) => break,
                    Ok(Got::Closed) | Err(_) => {
                        if let Some(watched) = socket.take() {
                            watched.unwatch(lp);
                        }
                        // The drawer has let go of the socket, and with
                        // it the VT, so the VT comes back now.
                        back.run();
                        stop_by = stop_by.or(stop_at(clock()));
                        break;
                    }
                }
            }
        }
        if socket.is_some() {
            serve.tick(&mut out);
        }
        // A trial that went back by a restart stops the drawer as a stop
        // does, after the orders the turn queued, such as the one to go
        // back.
        if !restart && serve.restarts() {
            restart = true;
            if stop_by.is_none() {
                let _ = out.stop();
                stop_by = stop_at(clock());
            }
        }
        if (seen.exited || socket.is_none())
            && let Ok(Some(ended)) = watch::ended(pidfd)
        {
            back.run();
            return status(ended, ready, failed, restart);
        }
        // A stop that finds the drawer's socket full waits in the queue,
        // and the stop bound ends a drawer that never reads it.
        if seen.stop && stop_by.is_none() {
            let _ = out.stop();
            stop_by = stop_at(clock());
        }
        if !ready && stop_by.is_none() && clock() >= ready_by {
            words::drawing_process_did_start(
                bounds.start.as_millis(),
                vtium::log_to::error("broker"),
            );
            failed = true;
            let _ = out.stop();
            stop_by = stop_at(clock());
        }
        if let Some(by) = stop_by
            && clock() >= by
        {
            words::drawing_process_did_stop(bounds.stop.as_millis(), vtium::log_to::warn("broker"));
            let ended = watch::kill(pidfd);
            back.run();
            return status(ended, ready, failed, restart);
        }
        if let Some(line) = refusals.tick(clock()) {
            log::warn!(target: "broker", "{line}");
        }
    }
}

/// The VT's restore, run at most once.
struct Restore<'a> {
    restore: &'a mut dyn FnMut(),
    done: bool,
}

impl Restore<'_> {
    fn run(&mut self) {
        if !self.done {
            self.done = true;
            (self.restore)();
        }
    }
}
