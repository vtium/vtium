//! A display's frames: the token that lends the render thread the buffer
//! the next frame is drawn into, the token given back unused, and the
//! swap or commit that shows the drawn buffer with a non-blocking commit.

use std::sync::Arc;

use drm_ffi::{DRM_MODE_ATOMIC_NONBLOCK, DRM_MODE_PAGE_FLIP_EVENT};
use rustix::io::Errno;

use super::super::kms::{Kms, Request};
use super::super::{DisplayId, Loan, Memory, Rect, SwapError, Swapped, Token, lock};
use super::buffers::{Held, Source};
use super::output::clip_bytes;
use super::{Drm2d, card_removed, errno};
use crate::display::drm2d::words;

#[expect(private_bounds, reason = "the card is a Card outside the crate")]
impl<K: Kms, S: Source<K>> Drm2d<K, S> {
    /// The prepare step: lends the buffer the next frame is drawn into, as
    /// a token with its age, while the display is ready for a frame
    /// ([`Drm2d::ready_for_frame`]). The token lends memory, or, where the
    /// display holds buffers the GPU draws into, a dma-buf. While the
    /// token is out the display lends no other. Give it back with [`Drm2d::swap`], or unused with
    /// [`Drm2d::give_back`]; a token dropped instead leaves every buffer of
    /// the display at age 0.
    pub fn lend(&mut self, id: DisplayId) -> Option<Token> {
        self.reap();
        if let Some(o) = self.output_mut(id)
            && o.loan.as_ref().is_some_and(|l| !l.out())
        {
            o.loan = None;
            o.forget();
        }
        if !self.ready_for_frame(id) {
            return None;
        }
        let o = self.output_mut(id)?;
        let buffer = o.buffers.get(o.back)?;
        let age = o.ages.age(o.back);
        let (token, loan) = match &buffer.held {
            Held::Memory(map) => {
                let memory: Arc<Memory> = map.clone();
                Loan::lend(id, o.back, age, o.lease, buffer.size, buffer.pitch, memory)
            }
            #[cfg(feature = "gpu")]
            Held::Gpu { dma_buf, .. } => {
                Loan::lend_dma_buf(id, o.back, age, o.lease, Arc::clone(dma_buf))
            }
        };
        #[cfg(feature = "scroll-pan")]
        let token = match o.tall().filter(|_| o.holds_tall()) {
            Some(t) => token.showing(o.size(), o.pan.window, t.turned),
            None => token,
        };
        o.loan = Some(loan);
        Some(token)
    }

    /// Takes back a token with nothing drawn into its buffer, as one the
    /// owner could not send to the render thread: the buffer holds what it
    /// held, and nothing is presented.
    pub fn give_back(&mut self, token: Token) {
        if let Some(o) = self.outputs.iter_mut().find(|o| o.id == token.id())
            && o.loan.as_ref().is_some_and(|l| l.lent(&token))
        {
            o.loan = None;
            if o.clear_owed {
                o.clear_owed = false;
                if let Some(memory) = token.memory() {
                    lock(memory).as_mut().fill(0);
                }
            }
        }
        drop(token);
        self.reap();
    }

    /// The swap: takes back the token lent for this frame and presents what
    /// changed, the frame drawn into its buffer with its `damage`, or else
    /// nothing. A rectangle covering the screen is the whole screen. A
    /// failed swap does not count as presented: its error reaches the
    /// caller, and the frame and its damage go with the next swap.
    ///
    /// A token that comes back too late, to a display that has gone, has
    /// been given new buffers, or was let go for a VT release or powered
    /// down meanwhile, is dropped with [`SwapError::Dropped`]: its frame is
    /// not shown, and every buffer of the display is age 0, so its next
    /// frame is drawn whole.
    ///
    /// On a display with tall buffers, the swap shows the window the token
    /// carries. A window that starts past the display's ring is clamped to
    /// the ring's end, the furthest window that lies inside the buffer.
    pub fn swap(&mut self, token: Token, damage: &[Rect]) -> Result<Swapped, SwapError> {
        let id = token.id();
        let Some(o) = self.outputs.iter_mut().find(|o| o.id == id && o.announced) else {
            drop(token);
            self.reap();
            return Err(SwapError::Dropped);
        };
        let Some(loan) = o.loan.take_if(|l| l.lent(&token)) else {
            return Err(SwapError::Dropped);
        };
        if !loan.current(&token, o.lease) {
            // The buffer holds part of a frame nobody counts, over any frame
            // kept from a failed swap: it goes whole.
            o.forget();
            o.damage.set_whole();
            if std::mem::take(&mut o.clear_owed)
                && let Some(memory) = token.memory()
            {
                lock(memory).as_mut().fill(0);
            }
            drop(token);
            self.reap();
            return Err(SwapError::Dropped);
        }
        // A frame that moves the window is presented even where nothing
        // was drawn, since the screen shows another part of the buffer. The
        // display bounds the window by its own ring, whatever the token
        // says, so the plane never reads past the buffer's end.
        #[cfg(feature = "scroll-pan")]
        let moved = match o.tall().filter(|_| o.holds_tall()) {
            Some(t) => {
                let window = token.window().min(t.ring);
                o.pan.window = window;
                window != o.pan.shown
            }
            None => false,
        };
        #[cfg(not(feature = "scroll-pan"))]
        let moved = false;
        drop(token);
        // The frame drawn into the token's buffer is kept whatever the
        // swap's outcome: the back buffer holds it, so it counts as a frame.
        // Its damage is in the buffer's coordinates, which on a tall buffer
        // reach past the screen.
        if !damage.is_empty() || moved {
            let (w, h) = o.buffer_size();
            o.damage.add(damage, w, h);
            o.ages.drawn(o.back);
            o.fresh = true;
        }
        self.reap();
        self.send(id)
    }

    /// Presents what changed with no new frame: a frame kept from a failed
    /// swap, or else nothing. While a token is out, its frame carries the
    /// frame kept, and this sends nothing.
    pub fn commit(&mut self, id: DisplayId) -> Result<Swapped, SwapError> {
        self.send(id)
    }

    fn send(&mut self, id: DisplayId) -> Result<Swapped, SwapError> {
        let (awake, waiting, legacy) = (self.awake, self.waiting.is_some(), self.legacy);
        let Some(o) = self.outputs.iter_mut().find(|o| o.id == id && o.announced) else {
            return Err(SwapError::Off);
        };
        if !awake || !o.online || !o.dpms_on() {
            return Err(SwapError::Off);
        }
        if waiting || o.flipping {
            return Err(SwapError::Busy);
        }
        if !o.fresh || o.lent() {
            return Ok(Swapped::Nothing);
        }
        let sent = if legacy {
            self.card.page_flip(o.crtc, o.back_fb())
        } else {
            let clips = match o.damage.clips() {
                Some(rects) if o.planes.as_ref().is_some_and(|p| p.damage) => {
                    match self.card.create_blob(&clip_bytes(rects)) {
                        Ok(blob) => Some(blob),
                        // The commit after it fails the same way.
                        Err(e) if card_removed(&e) => None,
                        Err(e) => {
                            words::cannot_create_damage_blob_e(
                                &e,
                                crate::log_to::warn(module_path!()),
                            );
                            None
                        }
                    }
                }
                _ => None,
            };
            // The damage clips are in the framebuffer's coordinates. A
            // commit that moves the source rectangle updates the whole
            // plane whatever its clips say
            // (`drm_atomic_helper_damage_iter_init`).
            let mut req = Request::default();
            let origin = o.frame_origin();
            let sent = o
                .prepare(&mut req, o.back_fb(), origin, o.mode_blob, clips)
                .and_then(|()| {
                    self.card
                        .commit(&req, DRM_MODE_PAGE_FLIP_EVENT | DRM_MODE_ATOMIC_NONBLOCK)
                });
            if let Some(blob) = clips
                && let Err(e) = self.card.destroy_blob(blob)
            {
                words::cannot_destroy_damage_blob_e(&e, crate::log_to::warn(module_path!()));
            }
            sent
        };
        if let Err(e) = sent {
            if card_removed(&e) {
                // The card is gone with every display on it, and the owner
                // hears each removed.
                self.settle();
                return Err(SwapError::Off);
            }
            if errno(&e) == Some(Errno::BUSY) {
                // Another commit holds the CRTC while vtium knows of no flip
                // of its own in flight: a commit vtium does not track, or a
                // flip of vtium's that the bound took as done while the
                // kernel still had it. When the first lands, the kernel sends
                // vtium no event. The display's next vblank stands in for
                // that event: it is waited for as a flip in flight is, and
                // the owner draws again after it.
                match self.card.wait_vblank(o.pipe) {
                    Ok(()) => {
                        o.start_flip();
                        o.vblank = true;
                    }
                    // A card with no vblank interrupt and no software vblank
                    // timer refuses the wait with EOPNOTSUPP, and nothing
                    // then asks for the frame again
                    // until the next draw (vtium/vtium#176).
                    Err(v) => log::debug!("cannot wait for the next vblank of {}: {v}", o.name),
                }
                self.settle();
            } else {
                words::cannot_flip_e(&o.name, &e, crate::log_to::warn(module_path!()));
            }
            return Err(e.into());
        }
        o.start_flip();
        o.back = o.after_back();
        o.damage.clear();
        o.fresh = false;
        #[cfg(feature = "scroll-pan")]
        {
            o.pan.shown = o.pan.window;
        }
        self.settle();
        Ok(Swapped::Frame)
    }
}
