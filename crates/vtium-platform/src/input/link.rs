//! What ties the input to the loop it was inserted in: each open device's
//! descriptor, the repeat timers and the pointer's hide timer.

use std::os::fd::OwnedFd;
use std::time::{Duration, Instant};

use calloop::generic::Generic;
use calloop::timer::{TimeoutAction, Timer};
use calloop::{Interest, LoopHandle, Mode, PostAction, RegistrationToken};

use super::{DeviceId, Input, Open};
use crate::event_loop::Removals;
use crate::input::words;

/// What ties the input to the loop it was inserted in.
pub(super) trait Link {
    fn watch(&self, id: DeviceId, fd: OwnedFd) -> Option<RegistrationToken>;
    fn unwatch(&self, token: RegistrationToken);
    fn repeat(&self, id: DeviceId, serial: u64, delay: Duration, rate: Duration);
    /// Arms the pointer's hide timer, `after` from now, if it is not.
    fn hide(&self, after: Duration);
    /// Arms the timer that tries the waiting devices again, `after` from
    /// now. Returns whether it is armed.
    fn retry(&self, after: Duration) -> bool;
}

pub(super) struct LoopLink<D: 'static, A> {
    handle: LoopHandle<'static, D>,
    /// A device's descriptor leaves the loop through [`Removals`]. Inside a
    /// batch of events, a device removes itself after a read error or a
    /// hangup, and its descriptor leaves the loop when the dispatch
    /// returns. vtium removes a device that udev reports gone, and sleeps
    /// the input at a VT release, between dispatches, so those descriptors
    /// leave the loop at once.
    removals: Removals<D>,
    access: A,
    /// The hide timer is in the loop.
    hide_armed: std::rc::Rc<std::cell::Cell<bool>>,
}

impl<D: 'static, A> LoopLink<D, A> {
    /// The link to the loop behind `handle`; `access` finds the input in
    /// the loop's data.
    pub(super) fn new(handle: &LoopHandle<'static, D>, access: A) -> LoopLink<D, A> {
        LoopLink {
            handle: handle.clone(),
            removals: Removals::new(handle),
            access,
            hide_armed: std::rc::Rc::new(std::cell::Cell::new(false)),
        }
    }
}

impl<D, A, O> Link for LoopLink<D, A>
where
    D: 'static,
    O: Open + 'static,
    A: Fn(&mut D) -> Option<&mut Input<O>> + Clone + 'static,
{
    fn watch(&self, id: DeviceId, fd: OwnedFd) -> Option<RegistrationToken> {
        let access = self.access.clone();
        self.removals
            .insert(
                Generic::new(fd, Interest::READ, Mode::Level),
                move |readiness, _, data: &mut D| {
                    let Some(input) = access(data) else {
                        return Ok(PostAction::Remove);
                    };
                    if readiness.error {
                        input.hangup(id);
                        return Ok(PostAction::Continue);
                    }
                    #[expect(
                        clippy::disallowed_methods,
                        reason = "the double click reads the clock, held in vtium-platform"
                    )]
                    let now = Instant::now();
                    input.dispatch(id, now);
                    Ok(PostAction::Continue)
                },
                || Ok(PostAction::Continue),
            )
            .inspect_err(
                |e| log::warn!(target: "input", "{}", words::cannot_watch_device(&e.error)),
            )
            .ok()
    }

    fn unwatch(&self, token: RegistrationToken) {
        self.removals.remove(token);
    }

    fn repeat(&self, id: DeviceId, serial: u64, delay: Duration, rate: Duration) {
        let access = self.access.clone();
        let inserted = self
            .handle
            .insert_source(Timer::from_duration(delay), move |_, _, data| {
                if access(data).is_some_and(|input| input.repeat(id, serial)) {
                    TimeoutAction::ToDuration(rate)
                } else {
                    TimeoutAction::Drop
                }
            });
        if let Err(e) = inserted {
            log::warn!(target: "input", "{}", words::cannot_start_key_repeat(&e.error));
        }
    }

    fn hide(&self, after: Duration) {
        if self.hide_armed.replace(true) {
            return;
        }
        let access = self.access.clone();
        let armed = std::rc::Rc::clone(&self.hide_armed);
        let inserted = self
            .handle
            .insert_source(Timer::from_duration(after), move |_, _, data| {
                #[expect(
                    clippy::disallowed_methods,
                    reason = "the pointer's hide timer is one of the timers vtium-platform holds"
                )]
                let now = Instant::now();
                match access(data).and_then(|input| input.hide(now)) {
                    Some(left) => TimeoutAction::ToDuration(left),
                    None => {
                        armed.set(false);
                        TimeoutAction::Drop
                    }
                }
            });
        if let Err(e) = inserted {
            self.hide_armed.set(false);
            log::warn!(target: "input", "{}", words::cannot_arm_pointer_hide_timer(&e.error));
        }
    }

    fn retry(&self, after: Duration) -> bool {
        let access = self.access.clone();
        let inserted = self
            .handle
            .insert_source(
                Timer::from_duration(after),
                move |_, _, data| match access(data).and_then(Input::retry) {
                    Some(again) => TimeoutAction::ToDuration(again),
                    None => TimeoutAction::Drop,
                },
            );
        match inserted {
            Ok(_) => true,
            Err(e) => {
                log::warn!(target: "input", "{}", words::cannot_arm_timer_tries_devices_again(&e.error));
                false
            }
        }
    }
}
