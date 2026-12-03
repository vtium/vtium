//! drm2d in the event loop: the card's page flip events, the bound on
//! each flip in flight, and the wake-up retries, fast and slow.

use std::io;
use std::marker::PhantomData;
use std::time::Duration;

use calloop::generic::Generic;
use calloop::timer::{TimeoutAction, Timer};
use calloop::{Interest, LoopHandle, Mode as Trigger, PostAction, RegistrationToken};

use super::super::card::Card;
use super::super::kms::Kms;
use super::super::mode::ModePolicy;
use super::super::token::Buffers;
use super::Drm2d;
use super::buffers::Source;
use crate::display::drm2d::words;
use crate::event_loop::Removals;

/// The loop's timers, while armed, besides each display's flip bound.
#[derive(Default)]
pub(super) struct Timers {
    pub(super) wake_retry: Option<RegistrationToken>,
    /// The next slow try, once the fast tries ran out.
    pub(super) slow_retry: Option<RegistrationToken>,
}

#[derive(Clone, Copy)]
pub(super) enum Clock {
    /// The bound on a flip in flight on the CRTC, [`crate::FLIP_WAIT_MS`].
    Flip(u32),
    /// The bound on the event a flip of a display let go owes on the CRTC,
    /// [`crate::FLIP_WAIT_MS`] ([`Drm2d::stale_expired`]).
    Stale(u32),
    /// The next wake-up try, after [`crate::WAKE_RETRY_MS`].
    WakeRetry,
    /// The next slow try after [`Event::WakeFailed`], after
    /// [`crate::WAKE_RETRY_SLOW_MS`].
    ///
    /// [`Event::WakeFailed`]: crate::display::Event::WakeFailed
    SlowRetry,
}

impl Clock {
    fn after(self) -> Duration {
        let ms = match self {
            Clock::Flip(_) | Clock::Stale(_) => crate::FLIP_WAIT_MS,
            Clock::WakeRetry => crate::WAKE_RETRY_MS,
            Clock::SlowRetry => crate::WAKE_RETRY_SLOW_MS,
        };
        Duration::from_millis(u64::try_from(ms).unwrap_or(u64::MAX))
    }
}

/// What ties a device to the loop it was inserted in.
pub(super) trait Link {
    fn arm(&self, clock: Clock) -> Option<RegistrationToken>;
    fn disarm(&self, token: RegistrationToken);
}

impl Drm2d<Card> {
    /// Takes a card, asleep: [`Drm2d::wake_up`] takes DRM master and sets
    /// the displays up, each with `buffers` buffers.
    pub fn new(card: Card, policy: ModePolicy, buffers: Buffers) -> io::Result<Drm2d<Card>> {
        let mut drm = Drm2d::with(card, policy)?;
        drm.buffers = buffers;
        Ok(drm)
    }
}

#[expect(private_bounds, reason = "the card is a Card outside the crate")]
impl<K: Kms + 'static, S: Source<K> + 'static> Drm2d<K, S> {
    /// Puts the card in the loop behind `handle`: its page flip events,
    /// the bound on each flip in flight and the wake-up retries, fast and
    /// slow. `access`
    /// finds the device in the loop's data, or `None` once it is gone.
    pub fn insert<D, A>(&mut self, handle: &LoopHandle<'static, D>, access: A) -> io::Result<()>
    where
        D: 'static,
        A: Fn(&mut D) -> Option<&mut Drm2d<K, S>> + Clone + 'static,
    {
        let removals = Removals::new(handle);
        let source = removals
            .insert(
                Generic::new(self.card.fd(), Interest::READ, Trigger::Level),
                {
                    let access = access.clone();
                    move |readiness, _, data: &mut D| {
                        let Some(video) = access(data) else {
                            return Ok(PostAction::Remove);
                        };
                        if readiness.error {
                            log::error!("{}", words::ERROR_HANGUP_DRM_CARD);
                            return Ok(PostAction::Remove);
                        }
                        if let Err(e) = video.dispatch() {
                            words::cannot_read_drm_card_events_e(
                                &e,
                                crate::log_to::warn(module_path!()),
                            );
                        }
                        Ok(PostAction::Continue)
                    }
                },
                || Ok(PostAction::Continue),
            )
            .map_err(|e| io::Error::from(e.error))?;
        self.link = Some(Box::new(LoopLink {
            removals,
            source,
            access,
            card: PhantomData::<fn(&K, &S)>,
        }));
        self.settle();
        Ok(())
    }
}

/// The card's sources in the loop. The card's descriptor and its timers
/// leave the loop through [`Removals`]. Inside a batch of events, the
/// card's own descriptor disarms a timer: the bound of a flip that it
/// reports done, or the stale bound of a flip left to the kernel, perhaps
/// in the batch in which that bound expired. The bound then leaves the loop
/// when the dispatch returns. vtium drops a removed card between
/// dispatches, so the card's descriptor and timers leave the loop at once.
struct LoopLink<D: 'static, K, S, A> {
    removals: Removals<D>,
    source: RegistrationToken,
    access: A,
    card: PhantomData<fn(&K, &S)>,
}

impl<D, K, S, A> Link for LoopLink<D, K, S, A>
where
    D: 'static,
    K: Kms + 'static,
    S: Source<K> + 'static,
    A: Fn(&mut D) -> Option<&mut Drm2d<K, S>> + Clone + 'static,
{
    fn arm(&self, clock: Clock) -> Option<RegistrationToken> {
        let access = self.access.clone();
        self.removals
            .insert(
                Timer::from_duration(clock.after()),
                move |_, _, data| {
                    if let Some(video) = access(data) {
                        match clock {
                            Clock::Flip(crtc) => video.flip_expired(crtc),
                            Clock::Stale(crtc) => video.stale_expired(crtc),
                            Clock::WakeRetry => {
                                video.timers.wake_retry = None;
                                video.retry_wake();
                            }
                            Clock::SlowRetry => {
                                video.timers.slow_retry = None;
                                video.retry_slowly();
                            }
                        }
                    }
                    TimeoutAction::Drop
                },
                || TimeoutAction::Drop,
            )
            .inspect_err(|e| {
                words::cannot_arm_display_timer(&e.error, crate::log_to::error(module_path!()))
            })
            .ok()
    }

    fn disarm(&self, token: RegistrationToken) {
        self.removals.remove(token);
    }
}

impl<D: 'static, K, S, A> Drop for LoopLink<D, K, S, A> {
    fn drop(&mut self) {
        self.removals.remove(self.source);
    }
}
