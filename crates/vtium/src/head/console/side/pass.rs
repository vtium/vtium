//! What a console's session gives its head's displays for one pass of
//! drawing: the terminal's [`Present`] while it runs in this process, or
//! the screen the session process sent once one runs it, with what the
//! compositor keeps of the console. The pass answers the displays with
//! [`Present`]'s methods either way.
//!
//! References:
//! - ADR-1400 D4, the later note of 2026-12-02 on the routing: the displays draw the mirror.

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use vtium_term::{Age, PointerShape};

use super::Own;
use crate::head::remote::Remote;
use crate::sync::{Draw, Wait};
use crate::term::{Clock, Present, Snapshot};

/// What a session gives its head's displays for one pass of drawing:
/// its terminal's [`Present`], or the screen its session process sent.
pub enum Pass<'a> {
    Local(Present<'a>),
    Remote(RemotePass<'a>),
}

/// A pass of drawing over the screen a session process sent: the
/// mirror's screen, with what the compositor keeps of the console.
pub struct RemotePass<'a> {
    own: &'a mut Own,
    remote: &'a mut Remote,
    /// The session's newest screen, which the pass's frame replaces.
    shown: &'a mut Option<(Arc<Snapshot>, Age)>,
    /// The screen this pass draws, once the first display took it.
    frame: Option<(Arc<Snapshot>, Age)>,
}

impl<'a> RemotePass<'a> {
    /// A pass over `remote`'s mirror, with what the compositor keeps of
    /// the console in `own`; the pass's screen replaces `shown`.
    pub(super) fn new(
        own: &'a mut Own,
        remote: &'a mut Remote,
        shown: &'a mut Option<(Arc<Snapshot>, Age)>,
    ) -> RemotePass<'a> {
        RemotePass {
            own,
            remote,
            shown,
            frame: None,
        }
    }
}

/// The methods of [`Present`], whose comments say what each gives. A
/// session process holds a synchronized update itself and sends no frame
/// until it ends, so its screen is never held. The frame that ends the
/// update says so, and the displays take that end as they take it from a
/// session in this process: each owes the finished frame until it draws
/// it, and the pass's end keeps whether one still does for the turn's
/// end, which tells the session process.
///
/// References:
/// - ADR-1401 D2, the later note of 2026-12-03: every finished frame of a
///   synchronized update is drawn under session processes too.
impl Pass<'_> {
    pub fn held(&self) -> bool {
        match self {
            Pass::Local(p) => p.held(),
            Pass::Remote(_) => false,
        }
    }

    pub fn take_frame_end(&mut self) -> bool {
        match self {
            Pass::Local(p) => p.take_frame_end(),
            Pass::Remote(r) => r.remote.take_frame_end(),
        }
    }

    pub fn keys(&self) -> u64 {
        match self {
            Pass::Local(p) => p.keys(),
            Pass::Remote(r) => r.own.keys,
        }
    }

    pub fn pointer(&self) -> PointerShape {
        match self {
            Pass::Local(p) => p.pointer(),
            Pass::Remote(r) => r.remote.screen().pointer(),
        }
    }

    #[cfg(feature = "scroll-pan")]
    pub fn grid(&self) -> (usize, usize) {
        match self {
            Pass::Local(p) => p.grid(),
            Pass::Remote(r) => {
                let layout = r.remote.screen().layout();
                (usize::from(layout.cols), usize::from(layout.rows))
            }
        }
    }

    /// Notes the rows above the screen a display asks for. A session
    /// process is asked for the most that any display asks for.
    #[cfg(feature = "scroll-pan")]
    pub fn ask_rows_above(&mut self, ask: &Rc<std::cell::Cell<usize>>) {
        match self {
            Pass::Local(p) => p.ask_rows_above(ask),
            Pass::Remote(r) => {
                let above = r.own.rows_above(ask);
                r.remote.reach(above);
            }
        }
    }

    pub fn draw_after_output(
        &self,
        holding: bool,
        wait: &mut Wait,
        after_key: bool,
        now: Instant,
        refresh: Option<Duration>,
    ) -> Option<Draw> {
        match self {
            Pass::Local(p) => p.draw_after_output(holding, wait, after_key, now, refresh),
            Pass::Remote(r) => r.own.changed.then(|| {
                r.own
                    .pacing
                    .decide(holding, wait, false, after_key, now, refresh)
            }),
        }
    }

    pub fn frame(&mut self) -> (Arc<Snapshot>, Age) {
        match self {
            Pass::Local(p) => p.frame(),
            Pass::Remote(r) => {
                let (remote, shown) = (&mut *r.remote, &mut *r.shown);
                let (snapshot, age) = r.frame.get_or_insert_with(|| {
                    let taken = remote.mirror().snapshot();
                    *shown = Some((Arc::clone(&taken.0), taken.1));
                    taken
                });
                (Arc::clone(snapshot), *age)
            }
        }
    }

    pub fn answered(&self) -> u64 {
        match self {
            Pass::Local(p) => p.answered(),
            Pass::Remote(r) => r.own.answered,
        }
    }

    pub fn first_key_after(&self, seen: u64) -> Option<Instant> {
        match self {
            Pass::Local(p) => p.first_key_after(seen),
            Pass::Remote(r) => r.own.first_key_after(seen),
        }
    }

    pub fn clock(&self) -> Clock {
        match self {
            Pass::Local(p) => p.clock(),
            Pass::Remote(r) => Rc::clone(&r.own.clock),
        }
    }

    pub fn echoed(&mut self, key: Option<Instant>, clock: &dyn Fn() -> Instant) {
        match self {
            Pass::Local(p) => p.echoed(key, clock),
            Pass::Remote(r) => {
                if let Some(key) = key {
                    let time = clock().saturating_duration_since(key);
                    let f = &mut r.own.figures;
                    f.count = f.count.saturating_add(1);
                    f.sum = f.sum.saturating_add(time);
                    f.max = f.max.max(time);
                }
            }
        }
    }

    pub fn drawn(&mut self, wait: &mut Wait, start: Instant, end: Instant, presented: bool) {
        match self {
            Pass::Local(p) => p.drawn(wait, start, end, presented),
            Pass::Remote(r) => r.own.pacing.drawn(wait, start, end, presented),
        }
    }

    pub fn finish(self, owed: bool) {
        match self {
            Pass::Local(p) => p.finish(owed),
            Pass::Remote(r) => r.own.owed = owed,
        }
    }
}
