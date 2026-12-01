//! Where a display's buffers come from. A buffer source makes each buffer
//! a display shows, with the framebuffer over it, and frees both. The rest
//! of drm2d (its modesets, flips, waits, DPMS, dark connectors, hotplug and
//! cursor plane) sees a buffer only as that framebuffer and what a frame
//! is drawn into. drm2d's own source is [`Dumbs`], which makes dumb
//! buffers, mapped into memory, for the CPU path to draw into.
//!
//! In a build with the `gpu` feature, a display whose owner asks for it
//! makes buffers the GPU draws into instead: each a buffer object the card
//! makes through libgbm, which the display lends as a dma-buf, so the
//! head's GL context draws each frame straight into the buffer the display
//! shows (`Drm2d::set_gpu_buffers`).
//!
//! The cursor plane's image is a dumb buffer whatever the source, and
//! drm2d makes it itself.
//!
//! References:
//! - ADR-1401 D2, "The GPU path keeps no shadow either": the display's GBM
//!   buffer, which the render thread imports and draws into.
//! - ADR-1303 D11, part 6: the displays lending their buffers as dma-bufs.

use std::io;
use std::sync::{Arc, Mutex};

#[cfg(feature = "gpu")]
use super::super::DmaBuf;
use super::super::kms::Kms;
#[cfg(feature = "gpu")]
use super::super::kms::Scanout;
use super::output::XRGB8888;

/// The format of every buffer a source makes, a DRM fourcc.
pub(super) const FORMAT: u32 = XRGB8888;

/// A display's buffer with its framebuffer.
pub(crate) struct Buffer<M> {
    pub(super) fb: u32,
    /// The bytes from one line of pixels to the next.
    pub(super) pitch: u32,
    /// What a frame is drawn into, which a token the display lends shares
    /// while it is out (ADR-1401 D2).
    pub(super) held: Held<M>,
    /// The size it was made for.
    pub(super) size: (u32, u32),
    /// The card's handle on the buffer, which the framebuffer was made
    /// over.
    pub(super) handle: u32,
}

/// What a frame is drawn into: memory the CPU path writes, or a buffer the
/// GPU draws into.
pub(crate) enum Held<M> {
    /// A dumb buffer's mapping.
    Memory(Arc<Mutex<M>>),
    /// A buffer the GPU draws into, as the dma-buf a token lends, and what
    /// keeps it allocated.
    #[cfg(feature = "gpu")]
    Gpu {
        dma_buf: Arc<DmaBuf>,
        _object: Box<dyn std::any::Any>,
    },
}

impl<M> Buffer<M> {
    /// The memory a frame is drawn into, `None` for a buffer the GPU draws
    /// into.
    pub(super) fn memory(&self) -> Option<&Arc<Mutex<M>>> {
        match &self.held {
            Held::Memory(map) => Some(map),
            #[cfg(feature = "gpu")]
            Held::Gpu { .. } => None,
        }
    }

    /// Whether the GPU draws into it.
    #[cfg(feature = "gpu")]
    pub(super) fn gpu(&self) -> bool {
        matches!(self.held, Held::Gpu { .. })
    }

    /// Whether a token lent for it is still out: the token shares its
    /// memory or its dma-buf until it is given back or dropped.
    pub(super) fn lent_out(&self) -> bool {
        match &self.held {
            Held::Memory(map) => Arc::strong_count(map) > 1,
            #[cfg(feature = "gpu")]
            Held::Gpu { dma_buf, .. } => Arc::strong_count(dma_buf) > 1,
        }
    }
}

/// A buffer the GPU draws into, of `width` by `height` pixels in
/// [`FORMAT`], and the framebuffer over it, as the card makes them. The
/// card refusing either fails it, and nothing it made is left.
#[cfg(feature = "gpu")]
pub(super) fn create_gpu<K: Kms, M>(card: &K, width: u32, height: u32) -> io::Result<Buffer<M>> {
    let scanout: Scanout = card.create_scanout(width, height, FORMAT)?;
    let fb = card.add_scanout_fb(&scanout, FORMAT)?;
    let pitch = scanout
        .dma_buf
        .planes()
        .next()
        .map_or(0, |(_, _, stride)| stride);
    Ok(Buffer {
        fb,
        pitch,
        held: Held::Gpu {
            dma_buf: Arc::new(scanout.dma_buf),
            _object: scanout.object,
        },
        size: (width, height),
        handle: scanout.handle,
    })
}

/// Frees a buffer the GPU draws into: its framebuffer, then the buffer
/// itself. A card the kernel removed frees its framebuffers with its file.
#[cfg(feature = "gpu")]
pub(super) fn destroy_gpu<K: Kms, M>(card: &K, buffer: Buffer<M>) {
    if !card.removed() {
        let _ = card.rm_fb(buffer.fb);
    }
    drop(buffer.held);
}

/// Makes and frees the buffers a display shows, in [`FORMAT`], each with
/// its framebuffer.
pub(crate) trait Source<K: Kms> {
    /// A buffer's memory, which the display lends in a token, so the
    /// head's render thread draws into it.
    type Memory: AsMut<[u8]> + Send + 'static;

    /// A buffer of `width` by `height` pixels and the framebuffer over it.
    /// Its pixels hold whatever the memory held.
    fn create(&self, card: &K, width: u32, height: u32) -> io::Result<Buffer<Self::Memory>>;

    /// Frees a buffer and its framebuffer. drm2d frees a buffer only once
    /// no token holds its memory.
    fn destroy(&self, card: &K, buffer: Buffer<Self::Memory>);
}

/// The source of dumb buffers, mapped into memory.
#[derive(Clone, Copy, Debug, Default)]
pub struct Dumbs;

impl<K: Kms> Source<K> for Dumbs {
    type Memory = K::Map;

    fn create(&self, card: &K, width: u32, height: u32) -> io::Result<Buffer<K::Map>> {
        let dumb = card.create_dumb(width, height)?;
        let fb = match card.add_fb(dumb.handle, dumb.pitch, width, height, FORMAT) {
            Ok(fb) => fb,
            Err(e) => {
                let _ = card.destroy_dumb(dumb.handle);
                return Err(e);
            }
        };
        match card.map_dumb(&dumb) {
            Ok(map) => Ok(Buffer {
                fb,
                pitch: dumb.pitch,
                held: Held::Memory(Arc::new(Mutex::new(map))),
                size: (width, height),
                handle: dumb.handle,
            }),
            Err(e) => {
                let _ = card.rm_fb(fb);
                let _ = card.destroy_dumb(dumb.handle);
                Err(e)
            }
        }
    }

    /// A card the kernel removed answers ENODEV to the framebuffer's
    /// removal. That is the state of a card that is gone and no failure:
    /// the kernel frees the card's buffers when the card's file closes, so
    /// the dumb buffer is left to it.
    fn destroy(&self, card: &K, buffer: Buffer<K::Map>) {
        drop(buffer.held);
        let _ = card.rm_fb(buffer.fb);
        if card.removed() {
            return;
        }
        if let Err(e) = card.destroy_dumb(buffer.handle)
            && !card.removed()
        {
            log::warn!("cannot destroy a dumb buffer: {e}");
        }
    }
}
