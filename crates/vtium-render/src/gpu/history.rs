//! A display's history: what the spatial filter that reads its previous
//! frame drew in the frame before, for each tile of the upright frame.
//!
//! The history is tiled exactly as the upright frame is, with the same
//! tiles and overlaps, each tile's history the tile's size and in its
//! upright places. Each tile holds two textures, RGBA8 as the upright
//! frame is: one holds the last presented frame's output, which the next
//! frame reads, and the next frame writes the other. GL ES 3.0 leaves
//! undefined a draw that reads the texture it writes, so one texture
//! cannot serve both. The two swap after each frame that succeeds, so a
//! frame that fails leaves the history as the last presented frame left
//! it, and the next frame draws from that again.
//!
//! A new history is empty: nothing in it was drawn yet. The frame that
//! reads it is told so, and its filter reads its own input in place of
//! the history, as if the screen had already shown this frame. After that
//! frame succeeds the history is no longer empty.
//!
//! The pipeline makes a history only while its display draws on the frame
//! clock under a chain with such a filter, and frees it whenever that
//! stops: at a VT release, when the clock stops, when the vtlook's filters
//! are dropped, and at a turn, after which the next clock frame makes it
//! again for the new tiles, empty. A display under any other chain holds
//! none.
//!
//! References:
//! - ADR-1305 D2: two RGBA8 textures for each tile of the upright frame, read and written in turn, made only while a feedback look draws on the clock, freed whenever it stops and made again empty after a turn, and an empty history read as the shader's own input.
//! - ADR-1303 D3: the upright frame's tiles and their overlaps, which the history shares.

use super::gl::{DrawTarget, Error, ErrorKind, Gl, Size, Texture};
use crate::bounds::HISTORY_TEXTURES;
use crate::gpu::words;
use crate::target::Rect;

/// The history of one display, tile by tile.
#[derive(Debug)]
pub(crate) struct History {
    /// For each tile of the upright frame, in its order, the part of the
    /// frame the tile holds and the history's textures for it.
    tiles: Vec<(Rect, Vec<DrawTarget>)>,
    /// Which of each tile's textures holds the last presented frame's
    /// output, the one the next frame reads.
    last: usize,
    /// Whether no frame drawn into the history has succeeded yet.
    empty: bool,
}

impl History {
    /// Makes an empty history for the upright frame's tiles, which hold
    /// the parts `held` of it: `HISTORY_TEXTURES` textures for each tile,
    /// each the tile's size. A texture that cannot be made frees those made
    /// before it, and gives the error, out of memory included, for the
    /// pipeline to answer as any.
    pub(crate) fn make<G: Gl>(gl: &mut G, held: &[Rect]) -> Result<History, Error> {
        let mut tiles: Vec<(Rect, Vec<DrawTarget>)> = Vec::with_capacity(held.len());
        for &r in held {
            let mut textures = Vec::with_capacity(HISTORY_TEXTURES);
            for _ in 0..HISTORY_TEXTURES {
                match gl.create_frame(Size::new(r.width, r.height)) {
                    Ok(t) => textures.push(t),
                    Err(e) => {
                        // the error that matters is the allocation's
                        for t in tiles.into_iter().flat_map(|(_, t)| t).chain(textures) {
                            let _ = gl.free_target(t);
                        }
                        return Err(e);
                    }
                }
            }
            tiles.push((r, textures));
        }
        Ok(History {
            tiles,
            last: 0,
            empty: true,
        })
    }

    /// How many textures it holds: `HISTORY_TEXTURES` for each tile.
    pub(crate) fn textures(&self) -> usize {
        self.tiles.iter().map(|(_, t)| t.len()).sum()
    }

    /// Whether no frame drawn into it has succeeded yet.
    pub(crate) fn empty(&self) -> bool {
        self.empty
    }

    /// The history of the `k`-th tile of the upright frame, which holds
    /// `held`: the texture the last presented frame wrote, which this frame
    /// reads, and the target this frame writes. A tile it does not stand
    /// for is a misuse.
    pub(crate) fn tile(&self, k: usize, held: Rect) -> Result<(&Texture, &DrawTarget), Error> {
        let textures = self
            .tiles
            .get(k)
            .filter(|(r, _)| *r == held)
            .map(|(_, t)| t)
            .ok_or_else(|| Error::new(ErrorKind::Misuse, words::TILE_NO_HISTORY))?;
        let next = self.last.saturating_add(1).checked_rem(textures.len());
        let read = textures.get(self.last).and_then(DrawTarget::texture);
        let write = next.and_then(|n| textures.get(n));
        read.zip(write)
            .ok_or_else(|| Error::new(ErrorKind::Misuse, words::TILE_HISTORY_NO_TEXTURE))
    }

    /// Ends a frame that succeeded: the textures it wrote become the ones
    /// the next frame reads, and the history is no longer empty.
    pub(crate) fn swap(&mut self) {
        self.last = self
            .last
            .saturating_add(1)
            .checked_rem(HISTORY_TEXTURES)
            .unwrap_or(0);
        self.empty = false;
    }

    /// Frees its textures.
    pub(crate) fn free<G: Gl>(self, gl: &mut G) -> Result<(), Error> {
        let mut out = Ok(());
        for t in self.tiles.into_iter().flat_map(|(_, t)| t) {
            out = out.and(gl.free_target(t));
        }
        out
    }
}
