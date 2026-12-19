//! The drawn-glyph cache (ADR-1300 D1 to D4).
//!
//! A glyph is cached under its text (the cluster's codepoints), its
//! variant (bold, italic, and superscript or subscript), its width in
//! cells and its piece: the glyph itself, one cell of it doubled for a
//! line of double size (`crate::renderer::double`), or one cell of a sized
//! run's block (`crate::renderer::sized`). So the same text in the same variant is drawn by the font once however often the screen re-creates it. Glyphs
//! live in four pools, masks and color glyphs each one or two cells wide,
//! and each pool has its own least-recently-used order, a glyph count and a
//! byte ceiling. Recency is the drawn frame. A glyph that would evict one
//! the frame draws, or that alone passes its pool's ceiling, is drawn
//! without being cached, so a full cache costs a font call and never a
//! blank cell.
//!
//! The table is open addressing with a fixed hash, and nothing iterates it
//! to draw (docs/architecture.md, "Determinism").
//!
//! The CPU path keeps each glyph's pixels in the cache. The GPU path keeps
//! its glyphs in textures and the cache holds each one's slot, so both
//! paths share one key, one set of budgets and one LRU (ADR-1300 D6).
//!
//! A glyph the font draws nothing for is remembered in a small table, so
//! a screen that shows it does not ask the font again every frame. Any
//! arrival empties the table. A glyph refused
//! for room is not remembered: the next frame may have the room.

use vtium_font::{Cell, Doubled, Drawn, Face, Font, Glyph, Script, Variant, Width};

use crate::beside::{Beside, Ink};
use crate::bounds::{FAILED_GLYPHS, POOL_BYTES_PERFORMANCE};
use crate::deco::magnification;
use crate::mono::Fallback;
use crate::reach::Reach;
use crate::renderer::double::{self, Piece};
use crate::renderer::sized::{Block, RunPiece, RunSize};
use crate::stored::Stored;
use crate::target::Orientation;

/// The cache's budgets, chosen by the `glyph-cache` configuration key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// Twice the screen's cells of narrow glyphs and once of wide, each
    /// pool's bytes at most two screens of its format.
    Minspec,
    /// Twice minspec's glyphs, each pool's bytes at most 64 MiB.
    Performance,
}

impl Default for Profile {
    /// `performance` in a build with the `performance-cache` feature, else
    /// `minspec`.
    fn default() -> Profile {
        if cfg!(feature = "performance-cache") {
            Profile::Performance
        } else {
            Profile::Minspec
        }
    }
}

/// How many glyphs and bytes each pool may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budgets {
    /// Glyphs in each one-cell pool.
    pub narrow: u32,
    /// Glyphs in each two-cell pool.
    pub wide: u32,
    /// Bytes in each mask pool.
    pub mask_bytes: u64,
    /// Bytes in each color pool.
    pub color_bytes: u64,
}

impl Budgets {
    /// `profile`'s budgets for a display `width` by `height` pixels that
    /// holds `cells` cells.
    pub fn for_profile(profile: Profile, cells: u32, width: u32, height: u32) -> Budgets {
        let screen = u64::from(width).saturating_mul(u64::from(height));
        match profile {
            Profile::Minspec => Budgets {
                narrow: cells.saturating_mul(2),
                wide: cells,
                mask_bytes: screen.saturating_mul(2),
                color_bytes: screen.saturating_mul(8),
            },
            Profile::Performance => Budgets {
                narrow: cells.saturating_mul(4),
                wide: cells.saturating_mul(2),
                mask_bytes: POOL_BYTES_PERFORMANCE,
                color_bytes: POOL_BYTES_PERFORMANCE,
            },
        }
    }

    /// `n` glyphs in every pool, with the performance profile's byte
    /// ceilings: the sizes the cache-invariance test draws at.
    pub fn glyphs(n: u32) -> Budgets {
        Budgets {
            narrow: n,
            wide: n,
            mask_bytes: POOL_BYTES_PERFORMANCE,
            color_bytes: POOL_BYTES_PERFORMANCE,
        }
    }

    fn pool(&self, pool: usize) -> (u32, u64) {
        let count = if pool & WIDE != 0 {
            self.wide
        } else {
            self.narrow
        };
        let bytes = if pool & COLOR != 0 {
            self.color_bytes
        } else {
            self.mask_bytes
        };
        (count, bytes)
    }
}

/// How glyphs are stored. Both are on by default; turned off, they let
/// tier 2 check that each changes no pixel (ADR-1300, "Verification").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Storage {
    /// A mask of only 0 and 255 is stored at 1 bit a pixel.
    pub bits: bool,
    /// A bitmap font's glyph is stored at the font's own size and scaled
    /// while drawn.
    pub unscaled: bool,
}

impl Default for Storage {
    fn default() -> Storage {
        Storage {
            bits: true,
            unscaled: true,
        }
    }
}

const NIL: u32 = u32::MAX;
pub(crate) const WIDE: usize = 1;
pub(crate) const COLOR: usize = 2;

/// What the cache holds for each glyph: its pixels, or a slot that holds
/// them elsewhere.
pub(crate) trait Held {
    /// Bytes it counts against its pool's ceiling.
    fn bytes(&self) -> usize;

    /// Whether its glyph's ink passes its cells.
    fn reaches(&self) -> bool {
        false
    }

    /// Whether the cache hands back what it evicts ([`GlyphCache::take_evicted`]),
    /// for a slot its owner reuses. Pixels are dropped.
    const RECLAIM: bool = false;
}

impl Held for Stored {
    fn bytes(&self) -> usize {
        Stored::bytes(self)
    }

    fn reaches(&self) -> bool {
        !self.reach().is_none()
    }
}

/// The pool a glyph goes to: masks or color glyphs, one or two cells wide.
pub(crate) fn pool_of(color: bool, wide: bool) -> usize {
    let c = if color { COLOR } else { 0 };
    c | if wide { WIDE } else { 0 }
}

/// A glyph's text: one codepoint held in place, or a cluster's.
#[derive(Debug)]
enum Text {
    One(char),
    Many(Box<[char]>),
}

impl Text {
    fn of(text: &[char]) -> Text {
        match *text {
            [c] => Text::One(c),
            _ => Text::Many(text.into()),
        }
    }

    fn chars(&self) -> &[char] {
        match self {
            Text::One(c) => core::slice::from_ref(c),
            Text::Many(cs) => cs,
        }
    }
}

#[derive(Debug)]
struct Entry<T> {
    text: Text,
    variant: Variant,
    wide: bool,
    piece: Piece,
    hash: u64,
    glyph: T,
    /// Whether the font drew it as its missing glyph, which any arrival
    /// may change ([`vtium_font::Drawn::missing`]).
    missing: bool,
    pool: usize,
    /// The drawn frame that last used it.
    used: u64,
    /// Toward the pool's most recently used.
    prev: u32,
    /// Toward the pool's least recently used.
    next: u32,
}

#[derive(Clone, Copy, Debug)]
struct Pool {
    /// Most recently used.
    head: u32,
    /// Least recently used: the next to go.
    tail: u32,
    count: u32,
    bytes: u64,
}

const EMPTY_POOL: Pool = Pool {
    head: NIL,
    tail: NIL,
    count: 0,
    bytes: 0,
};

/// Each codepoint folded in with one multiply by the golden ratio's
/// 64-bit constant, after the variant's flags, the width and the piece;
/// the high half folded into the low bits a slot is chosen by.
fn hash(text: &[char], variant: Variant, wide: bool, piece: Piece) -> u64 {
    const K: u64 = 0x9e37_79b9_7f4a_7c15;
    let flags = flags(variant) | u64::from(wide) << 4 | piece.bits() << 5;
    let h = text.iter().fold(flags, |h, &c| {
        (h.rotate_left(21) ^ u64::from(u32::from(c))).wrapping_mul(K)
    });
    h ^ h >> 32
}

/// Glyph lookups since the counts were last taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheCounts {
    /// Glyphs the font drew.
    pub misses: u32,
    /// Of those, the glyphs drawn without being cached.
    pub uncached: u32,
}

/// What [`GlyphCache::make`] did with a glyph of the start set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Made {
    /// The glyph was cached already, or the font lacks its character.
    Passed,
    /// The font drew it.
    Drawn,
    /// The set's half of the pool is full: the set takes no more.
    Full,
}

/// The glyph a line of double size last drew at its double size, for its
/// text, width, variant and size, or `None` where the line doubles the
/// pixels of the glyph at the normal size.
#[derive(Debug)]
struct LastDoubled {
    text: Text,
    width: Width,
    variant: Variant,
    size: Doubled,
    glyph: Option<Glyph>,
}

/// The block a sized run last drew, for its text, variant and size, which
/// each cell's piece of the run is cut from. A run's cells on one row draw
/// one after the other, so the block is drawn once for each row of the run
/// whose pieces are not yet cached, not once for each cell. Runs side by
/// side take turns on each row, so each of them draws its block again on
/// each of its rows.
#[derive(Debug)]
struct LastSized {
    text: Text,
    variant: Variant,
    size: RunSize,
    block: Option<Block>,
}

/// A glyph the font drew nothing for: its text, variant, width and piece.
#[derive(Debug)]
struct Failed {
    hash: u64,
    text: Text,
    variant: Variant,
    wide: bool,
    piece: Piece,
}

/// The drawn glyphs a renderer keeps: their pixels on the CPU path, their
/// slots on the GPU path.
#[derive(Debug)]
pub(crate) struct GlyphCache<T = Stored> {
    budgets: Budgets,
    storage: Storage,
    orientation: Orientation,
    /// Entry indices by hash, `NIL` when free; a power of two long.
    slots: Vec<u32>,
    entries: Vec<Option<Entry<T>>>,
    free: Vec<u32>,
    live: usize,
    pools: [Pool; 4],
    /// The glyph drawn uncached, kept until the next.
    spare: Option<T>,
    /// What eviction took, when `T` asks for it back.
    evicted: Vec<T>,
    /// Glyphs the font drew nothing for, each at its hash modulo
    /// [`FAILED_GLYPHS`]; one that lands on a taken place takes it over.
    failed: Vec<Option<Failed>>,
    frame: u64,
    counts: CacheCounts,
    /// The characters of each text the font drew as its missing glyph, or
    /// drew nothing for, since [`GlyphCache::take_missing`] was last asked.
    missing: Vec<char>,
    /// A color glyph's bitmap stand-in on a 1-bit or gray display.
    fallback: Option<Fallback>,
    /// The glyph last drawn at a double size, which each piece of it is
    /// cut from. A line of double size draws the pieces of one cell one
    /// after the other, so the font draws the glyph once for them, not
    /// once for each piece. An arrival forgets it.
    last_doubled: Option<LastDoubled>,
    /// The block a sized run last drew. An arrival forgets it.
    last_sized: Option<LastSized>,
    /// The font has drawn a glyph whose ink passes its cells.
    reaching: bool,
    /// How far the glyph of each ASCII character in each variant reaches,
    /// once read: the renderer asks for every cell that changes, and the
    /// answer changes only when the font's glyphs do.
    reaches: Vec<Option<Reach>>,
}

/// Bold, italic and the script of `variant` in the low four bits: each
/// variant of a text its own number, which the hash and the reach slots
/// key on.
fn flags(variant: Variant) -> u64 {
    let script = match variant.script {
        Script::Baseline => 0,
        Script::Super => 1,
        Script::Sub => 2,
    };
    u64::from(variant.style.bold) | u64::from(variant.style.italic) << 1 | script << 2
}

/// How many reach slots each ASCII character has: one for each value of
/// [`flags`].
const REACH_VARIANTS: usize = 16;

/// Where the reach of `text` in `variant`, `width` cells wide, is remembered:
/// a narrow ASCII character's place among [`GlyphCache::reaches`].
fn reach_slot(text: &[char], width: Width, variant: Variant) -> Option<usize> {
    match (text, width) {
        ([c], Width::Narrow) if c.is_ascii() => {
            let variant = usize::try_from(flags(variant)).ok()?;
            usize::from(*c as u8)
                .checked_mul(REACH_VARIANTS)?
                .checked_add(variant)
        }
        _ => None,
    }
}

impl<T: Held> GlyphCache<T> {
    pub(crate) fn new(
        budgets: Budgets,
        storage: Storage,
        orientation: Orientation,
    ) -> GlyphCache<T> {
        GlyphCache {
            budgets,
            storage,
            orientation,
            slots: vec![NIL; 16],
            entries: Vec::new(),
            free: Vec::new(),
            live: 0,
            pools: [EMPTY_POOL; 4],
            spare: None,
            evicted: Vec::new(),
            failed: Vec::new(),
            frame: 0,
            counts: CacheCounts::default(),
            missing: Vec::new(),
            fallback: None,
            last_doubled: None,
            last_sized: None,
            reaching: false,
            reaches: Vec::new(),
        }
    }

    /// Whether this cache stores its glyphs as `other` does: in the same
    /// [`Storage`], turned the same way, and on a color display, where
    /// neither puts a stand-in for a color glyph, so a glyph one holds is
    /// the glyph the other would make.
    #[cfg(feature = "gpu")]
    pub(crate) fn same_form<U>(&self, other: &GlyphCache<U>) -> bool {
        self.storage == other.storage
            && self.orientation == other.orientation
            && self.fallback.is_none()
            && other.fallback.is_none()
    }

    /// The cache with `fallback` standing in for color glyphs.
    pub(crate) fn with_fallback(self, fallback: Option<Fallback>) -> GlyphCache<T> {
        GlyphCache { fallback, ..self }
    }

    /// Drops each glyph whose text, alone or in a cluster, holds one of
    /// `chars`, which are sorted: the characters the font now draws
    /// differently. It drops too each glyph the font drew as its missing
    /// glyph, and asks again for every glyph the font drew nothing for:
    /// both came from the fallback chain, U+25A1, `?` and the last resort,
    /// which any arrival may change. Every other glyph stays.
    pub(crate) fn forget(&mut self, chars: &[char]) {
        if chars.is_empty() {
            return;
        }
        self.failed.clear();
        self.reaches.clear();
        self.last_doubled = None;
        self.last_sized = None;
        // eviction frees an entry in place, so the indices ahead stand
        for i in 0..self.entries.len() {
            let Ok(i) = u32::try_from(i) else { break };
            let stale = self.entry(i).is_some_and(|e| {
                e.missing
                    || e.text
                        .chars()
                        .iter()
                        .any(|c| chars.binary_search(c).is_ok())
            });
            if stale {
                self.evict(i);
            }
        }
    }

    /// Starts a drawn frame: glyphs used from now on are this frame's.
    pub(crate) fn begin_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
    }

    /// The counts since they were last taken, and resets them.
    pub(crate) fn take_counts(&mut self) -> CacheCounts {
        core::mem::take(&mut self.counts)
    }

    /// The characters of each text the font drew as its missing glyph, or
    /// drew nothing for, since this was last asked, in the order drawn, and
    /// forgets them.
    pub(crate) fn take_missing(&mut self) -> Vec<char> {
        core::mem::take(&mut self.missing)
    }

    /// Bytes of glyph pixels the cache holds.
    #[cfg(any(test, feature = "test-hooks"))]
    pub(crate) fn pixel_bytes(&self) -> u64 {
        self.pools.iter().fold(0, |n, p| n.saturating_add(p.bytes))
    }

    #[cfg(feature = "gpu")]
    /// The cached piece `piece` of the glyph for `text` in `variant`,
    /// `width` cells wide, marked used by this frame.
    pub(crate) fn lookup(
        &mut self,
        (text, width, variant): (&[char], Width, Variant),
        piece: Piece,
    ) -> Option<&T> {
        let wide = width == Width::Wide;
        let i = self.find(
            hash(text, variant, wide, piece),
            (text, variant, wide, piece),
        )?;
        self.touch(i);
        self.entry(i).map(|e| &e.glyph)
    }

    /// The piece `piece` of the glyph for `text` from the font, as the
    /// cache stores it: at the font's own size and at 1 bit where
    /// [`Storage`] allows, with a color glyph's stand-in where the display
    /// needs one, and whether it is the font's missing glyph. A doubled
    /// piece is one cell, cut from the glyph that
    /// [`double::piece_glyph`] gives. `None` when the font draws nothing,
    /// which is remembered, so the font is not asked again until
    /// [`GlyphCache::forget`] runs, and counted with the missing glyphs
    /// ([`GlyphCache::take_missing`]).
    pub(crate) fn draw<F: Face>(
        &mut self,
        font: &Font<F>,
        (text, width, variant): (&[char], Width, Variant),
        piece: Piece,
    ) -> Option<(Stored, bool)> {
        let wide = width == Width::Wide;
        let h = hash(text, variant, wide, piece);
        let at = usize::try_from(h.checked_rem(FAILED_GLYPHS as u64).unwrap_or(0)).unwrap_or(0);
        let known = self
            .failed
            .get(at)
            .and_then(Option::as_ref)
            .is_some_and(|f| {
                f.hash == h
                    && f.variant == variant
                    && f.wide == wide
                    && f.piece == piece
                    && f.text.chars() == text
            });
        if known {
            return None;
        }
        self.counts.misses = self.counts.misses.saturating_add(1);
        if let Some(run) = piece.run() {
            let ((glyph, color), missing) = self.run_piece(font, (text, variant), run)?;
            if missing {
                self.missing.extend_from_slice(text);
            }
            let beside = self.run_beside(font.cell(), run, magnification(piece));
            let (o, bits) = (self.orientation, self.storage.bits);
            let stored = Stored::new(&glyph, 1, o, bits).with_beside(beside);
            let stored = match color {
                Some(c) => stored.with_layer(Stored::new(&c, 1, o, bits)),
                None => stored,
            };
            return Some((stored, missing));
        }
        let Some(Drawn {
            glyph,
            scale,
            missing,
        }) = self.font_glyph(font, (text, width, variant))
        else {
            if self.failed.is_empty() {
                self.failed.resize_with(FAILED_GLYPHS, || None);
            }
            if let Some(f) = self.failed.get_mut(at) {
                *f = Some(Failed {
                    hash: h,
                    text: Text::of(text),
                    variant,
                    wide,
                    piece,
                });
            }
            // the whole fallback chain drew nothing, and an arrival may give
            // it a glyph, so the cell draws again then, as a cell that drew
            // the missing glyph does. The cache asks the font for a failed
            // text once after each arrival, so each arrival records it once.
            self.missing.extend_from_slice(text);
            return None;
        };
        if missing {
            self.missing.extend_from_slice(text);
        }
        // The missing glyph has its own shape. A display fallback for the
        // original character would put a disabled sprite back in its place.
        let (glyph, scale) = if missing {
            (glyph, scale)
        } else {
            self.stand_in(glyph, scale, (text, width, variant))
        };
        let (glyph, scale, beside) = match piece.doubled() {
            None => (glyph, scale, None),
            Some(size) => {
                let drawn = if missing {
                    None
                } else {
                    self.doubled_glyph(font, (text, width, variant), size)
                };
                let at = (font.cell(), width);
                let (cut, cut_scale) = double::piece_glyph(drawn, (&glyph, scale), at, piece)?;
                let gap = magnification(piece);
                let beside = double::piece_beside(drawn, (&glyph, scale), at, piece, gap);
                (cut, cut_scale, beside)
            }
        };
        let stored = Stored::new(&glyph, scale, self.orientation, self.storage.bits);
        Some((stored.with_beside(beside), missing))
    }

    /// The font's glyph for `text` in `variant`, `width` cells wide, as
    /// the cache stores it: at the font's own size where [`Storage`]
    /// allows, else at the cell's.
    fn font_glyph<F: Face>(
        &self,
        font: &Font<F>,
        (text, width, variant): (&[char], Width, Variant),
    ) -> Option<Drawn> {
        if self.storage.unscaled {
            font.glyph_unscaled_variant(text, width, variant)
        } else {
            font.drawn_variant(text, width, variant)
        }
    }

    /// `glyph`, drawn at `scale`, as the display shows it: a color
    /// glyph's bitmap stand-in on a display that needs one, else itself.
    fn stand_in(
        &self,
        glyph: Glyph,
        scale: u32,
        (text, width, variant): (&[char], Width, Variant),
    ) -> (Glyph, u32) {
        match self
            .fallback
            .and_then(|f| f.glyph(&glyph, scale, text, width, variant))
        {
            Some(bitmap) => (bitmap, 1),
            None => (glyph, scale),
        }
    }

    /// The glyph for `text` drawn at the double size `size`
    /// ([`double::doubled_glyph`]): the one last drawn when it is for the
    /// same text, width, variant and size, else drawn now and kept in its
    /// place.
    fn doubled_glyph<F: Face>(
        &mut self,
        font: &Font<F>,
        (text, width, variant): (&[char], Width, Variant),
        size: Doubled,
    ) -> Option<&Glyph> {
        let same = self.last_doubled.as_ref().is_some_and(|d| {
            d.text.chars() == text && d.width == width && d.variant == variant && d.size == size
        });
        if !same {
            self.last_doubled = Some(LastDoubled {
                text: Text::of(text),
                width,
                variant,
                size,
                glyph: double::doubled_glyph(
                    font,
                    (text, width, variant),
                    size,
                    self.fallback.as_ref(),
                ),
            });
        }
        self.last_doubled.as_ref().and_then(|d| d.glyph.as_ref())
    }

    /// The piece `run` of the sized run whose text is `text`, cut from the
    /// run's block ([`Block::draw`]): the block last drawn when it is for
    /// the same text, variant and size, else drawn now and kept in its
    /// place. Gives whether any of the run's clusters drew the font's
    /// missing glyph.
    fn run_piece<F: Face>(
        &mut self,
        font: &Font<F>,
        (text, variant): (&[char], Variant),
        run: RunPiece,
    ) -> Option<((Glyph, Option<Glyph>), bool)> {
        let same = self
            .last_sized
            .as_ref()
            .is_some_and(|l| l.text.chars() == text && l.variant == variant && l.size == run.size);
        if !same {
            self.last_sized = Some(LastSized {
                text: Text::of(text),
                variant,
                size: run.size,
                block: Block::draw(font, (text, variant), run.size, self.fallback.as_ref()),
            });
        }
        let block = self.last_sized.as_ref()?.block.as_ref()?;
        Some((block.piece(font.cell(), run)?, block.missing))
    }

    /// The pixels near the ink in the pieces beside the sized run's piece
    /// `run`, in a font of cell `cell`, for an underline that keeps a gap
    /// of `gap` display pixels on each side of the ink ([`Beside`]): the
    /// pieces beside it in its row of the run's block, which
    /// [`GlyphCache::run_piece`] has just drawn. The whole block is the
    /// run's one character, so the ink of every piece of its row counts.
    fn run_beside(&self, cell: Cell, run: RunPiece, gap: u32) -> Option<Beside> {
        let block = self.last_sized.as_ref()?.block.as_ref()?;
        let cut = |column: Option<u8>| {
            block.piece(
                cell,
                RunPiece {
                    column: column?,
                    ..run
                },
            )
        };
        // the pieces a gap of `gap` pixels reaches into, on each side
        let reach = u8::try_from(gap.div_ceil(cell.width.max(1))).unwrap_or(u8::MAX);
        let left: Vec<_> = (1..=reach)
            .map(|k| cut(run.column.checked_sub(k)))
            .collect();
        let right: Vec<_> = (1..=reach)
            .map(|k| cut(run.column.checked_add(k)))
            .collect();
        fn ink(p: &[Option<(Glyph, Option<Glyph>)>]) -> Vec<Option<Ink<'_>>> {
            p.iter()
                .map(|p| {
                    p.as_ref().map(|(glyph, layer)| Ink {
                        glyph,
                        layer: layer.as_ref(),
                        scale: 1,
                    })
                })
                .collect()
        }
        Beside::of((cell.width, cell.height), gap, &ink(&left), &ink(&right))
    }

    /// Whether the font has drawn a glyph whose ink passes its cells: until
    /// it has, no cell's ink reaches another.
    pub(crate) fn reaching(&self) -> bool {
        self.reaching
    }

    /// Keeps `glyph` for `text` in pool `pool` when the pool has room
    /// without evicting a glyph this frame draws, evicting older glyphs to
    /// make it; `missing` when the font drew it as its missing glyph.
    /// Otherwise it is drawn uncached: the cache keeps it as its spare
    /// until the next, and counts it.
    #[cfg(any(test, feature = "test-hooks"))]
    pub(crate) fn keep(
        &mut self,
        key: (&[char], Width, Variant),
        pool: usize,
        glyph: T,
        missing: bool,
    ) -> Option<&T> {
        self.keep_piece((key, Piece::WHOLE), pool, glyph, missing)
    }

    /// [`GlyphCache::keep`] for the piece `piece` of the glyph.
    pub(crate) fn keep_piece(
        &mut self,
        ((text, width, variant), piece): ((&[char], Width, Variant), Piece),
        pool: usize,
        glyph: T,
        missing: bool,
    ) -> Option<&T> {
        self.reaching |= glyph.reaches();
        if !self.make_room(pool, glyph.bytes()) {
            self.counts.uncached = self.counts.uncached.saturating_add(1);
            return Some(self.spare.insert(glyph));
        }
        let wide = width == Width::Wide;
        let i = self.insert(Entry {
            text: Text::of(text),
            variant,
            wide,
            piece,
            hash: hash(text, variant, wide, piece),
            glyph,
            missing,
            pool,
            used: self.frame,
            prev: NIL,
            next: NIL,
        })?;
        self.entry(i).map(|e| &e.glyph)
    }

    #[cfg(feature = "gpu")]
    /// Whether pool `pool` can take a glyph of `bytes` now, evicting older
    /// glyphs to make room: what [`GlyphCache::keep`] asks before it keeps
    /// one.
    pub(crate) fn room(&mut self, pool: usize, bytes: usize) -> bool {
        self.make_room(pool, bytes)
    }

    #[cfg(feature = "gpu")]
    /// Counts a glyph drawn uncached by the cache's owner.
    pub(crate) fn count_uncached(&mut self) {
        self.counts.uncached = self.counts.uncached.saturating_add(1);
    }

    #[cfg(feature = "gpu")]
    /// What eviction took since the last call, when `T` asks for it back.
    pub(crate) fn take_evicted(&mut self) -> Vec<T> {
        core::mem::take(&mut self.evicted)
    }

    fn entry(&self, i: u32) -> Option<&Entry<T>> {
        self.entries.get(usize::try_from(i).ok()?)?.as_ref()
    }

    fn entry_mut(&mut self, i: u32) -> Option<&mut Entry<T>> {
        self.entries.get_mut(usize::try_from(i).ok()?)?.as_mut()
    }

    fn mask(&self) -> usize {
        self.slots.len().wrapping_sub(1)
    }

    fn home(&self, hash: u64) -> usize {
        // the low bits of a 64-bit hash; the table is never 2^32 long
        usize::try_from(hash & 0xffff_ffff).unwrap_or(0) & self.mask()
    }

    fn find(
        &self,
        h: u64,
        (text, variant, wide, piece): (&[char], Variant, bool, Piece),
    ) -> Option<u32> {
        let mut at = self.home(h);
        loop {
            let i = *self.slots.get(at)?;
            if i == NIL {
                return None;
            }
            let e = self.entry(i)?;
            let same = e.variant == variant && e.wide == wide && e.piece == piece;
            if e.hash == h && same && e.text.chars() == text {
                return Some(i);
            }
            at = at.wrapping_add(1) & self.mask();
        }
    }

    /// Whether pool `pool` can take a glyph of `bytes` without evicting one
    /// this frame draws, evicting older glyphs to make room.
    fn make_room(&mut self, pool: usize, bytes: usize) -> bool {
        let (count, ceiling) = self.budgets.pool(pool);
        let bytes = u64::try_from(bytes).unwrap_or(u64::MAX);
        if count == 0 || bytes > ceiling {
            return false;
        }
        loop {
            let Some(p) = self.pools.get(pool) else {
                return false;
            };
            if p.count < count && p.bytes.saturating_add(bytes) <= ceiling {
                return true;
            }
            let victim = p.tail;
            match self.entry(victim) {
                Some(e) if e.used != self.frame => self.evict(victim),
                _ => return false,
            }
        }
    }

    fn insert(&mut self, e: Entry<T>) -> Option<u32> {
        if self.live.saturating_add(1).saturating_mul(2) > self.slots.len() {
            self.grow();
        }
        let (h, pool, bytes) = (e.hash, e.pool, e.glyph.bytes());
        let i = match self.free.pop() {
            Some(i) => {
                *self.entries.get_mut(usize::try_from(i).ok()?)? = Some(e);
                i
            }
            None => {
                let i = u32::try_from(self.entries.len())
                    .ok()
                    .filter(|&i| i != NIL)?;
                self.entries.push(Some(e));
                i
            }
        };
        self.place(i, h);
        self.live = self.live.saturating_add(1);
        let p = self.pools.get_mut(pool)?;
        p.count = p.count.saturating_add(1);
        p.bytes = p
            .bytes
            .saturating_add(u64::try_from(bytes).unwrap_or(u64::MAX));
        self.push_front(i);
        Some(i)
    }

    /// Puts entry `i` in the first free slot from its home.
    fn place(&mut self, i: u32, h: u64) {
        let mut at = self.home(h);
        while let Some(s) = self.slots.get_mut(at) {
            if *s == NIL {
                *s = i;
                return;
            }
            at = at.wrapping_add(1) & self.mask();
        }
    }

    fn grow(&mut self) {
        let len = self.slots.len().saturating_mul(2);
        self.slots = vec![NIL; len];
        for i in 0..self.entries.len() {
            let Ok(i) = u32::try_from(i) else { break };
            if let Some(h) = self.entry(i).map(|e| e.hash) {
                self.place(i, h);
            }
        }
    }

    fn evict(&mut self, i: u32) {
        self.unlink(i);
        let Some(e) = self
            .entries
            .get_mut(usize::try_from(i).unwrap_or(usize::MAX))
            .and_then(Option::take)
        else {
            return;
        };
        if let Some(p) = self.pools.get_mut(e.pool) {
            p.count = p.count.saturating_sub(1);
            p.bytes = p
                .bytes
                .saturating_sub(u64::try_from(e.glyph.bytes()).unwrap_or(0));
        }
        self.free.push(i);
        self.live = self.live.saturating_sub(1);
        let hash = e.hash;
        if T::RECLAIM {
            self.evicted.push(e.glyph);
        }
        // take it out of the table, moving later entries of its run back
        let mut hole = self.home(hash);
        while self.slots.get(hole).is_some_and(|&s| s != i) {
            hole = hole.wrapping_add(1) & self.mask();
        }
        let mut at = hole;
        loop {
            at = at.wrapping_add(1) & self.mask();
            let s = self.slots.get(at).copied().unwrap_or(NIL);
            if s == NIL {
                break;
            }
            let Some(home) = self.entry(s).map(|e| self.home(e.hash)) else {
                break;
            };
            // `s` may fill the hole when its home is not between the hole
            // and its slot, cyclically
            let dist = |from: usize, to: usize| to.wrapping_sub(from) & self.mask();
            if dist(home, at) >= dist(hole, at) {
                if let Some(slot) = self.slots.get_mut(hole) {
                    *slot = s;
                }
                hole = at;
            }
        }
        if let Some(slot) = self.slots.get_mut(hole) {
            *slot = NIL;
        }
    }

    fn unlink(&mut self, i: u32) {
        let Some((pool, prev, next)) = self.entry(i).map(|e| (e.pool, e.prev, e.next)) else {
            return;
        };
        match self.entry_mut(prev) {
            Some(p) => p.next = next,
            None => {
                if let Some(p) = self.pools.get_mut(pool) {
                    p.head = next;
                }
            }
        }
        match self.entry_mut(next) {
            Some(n) => n.prev = prev,
            None => {
                if let Some(p) = self.pools.get_mut(pool) {
                    p.tail = prev;
                }
            }
        }
    }

    fn push_front(&mut self, i: u32) {
        let Some(pool) = self.entry(i).map(|e| e.pool) else {
            return;
        };
        let Some(head) = self.pools.get(pool).map(|p| p.head) else {
            return;
        };
        if let Some(e) = self.entry_mut(i) {
            e.prev = NIL;
            e.next = head;
        }
        match self.entry_mut(head) {
            Some(h) => h.prev = i,
            None => {
                if let Some(p) = self.pools.get_mut(pool) {
                    p.tail = i;
                }
            }
        }
        if let Some(p) = self.pools.get_mut(pool) {
            p.head = i;
        }
    }

    /// Puts entry `i` at its pool's least recently used end: the first to
    /// go when the pool needs room.
    fn push_back(&mut self, i: u32) {
        let Some(pool) = self.entry(i).map(|e| e.pool) else {
            return;
        };
        let Some(tail) = self.pools.get(pool).map(|p| p.tail) else {
            return;
        };
        if let Some(e) = self.entry_mut(i) {
            e.prev = tail;
            e.next = NIL;
        }
        match self.entry_mut(tail) {
            Some(t) => t.next = i,
            None => {
                if let Some(p) = self.pools.get_mut(pool) {
                    p.head = i;
                }
            }
        }
        if let Some(p) = self.pools.get_mut(pool) {
            p.tail = i;
        }
    }

    /// Marks entry `i` used by the frame. Recency is the frame, so a glyph
    /// the frame already used is already among its pool's newest.
    fn touch(&mut self, i: u32) {
        let frame = self.frame;
        match self.entry_mut(i) {
            Some(e) if e.used != frame => e.used = frame,
            _ => return,
        }
        self.unlink(i);
        self.push_front(i);
    }
}

impl GlyphCache<Stored> {
    /// The glyph for `text` in `variant`, `width` cells wide: cached, drawn
    /// and cached, or drawn uncached. `None` when the font draws nothing.
    pub(crate) fn get<F: Face>(
        &mut self,
        font: &Font<F>,
        text: &[char],
        width: Width,
        variant: Variant,
    ) -> Option<&Stored> {
        self.get_piece(font, (text, width, variant), Piece::WHOLE)
    }

    /// The piece `piece` of the glyph for `text` in `variant`, `width`
    /// cells wide, as [`GlyphCache::get`] gives the glyph. A doubled piece
    /// is one cell, so it goes to a one-cell pool whatever the glyph's
    /// width.
    pub(crate) fn get_piece<F: Face>(
        &mut self,
        font: &Font<F>,
        key: (&[char], Width, Variant),
        piece: Piece,
    ) -> Option<&Stored> {
        let (text, width, variant) = key;
        let wide = width == Width::Wide;
        if let Some(i) = self.find(
            hash(text, variant, wide, piece),
            (text, variant, wide, piece),
        ) {
            self.touch(i);
            return self.entry(i).map(|e| &e.glyph);
        }
        let (glyph, missing) = self.draw(font, key, piece)?;
        let pool = pool_of(glyph.is_rgba(), wide && piece.is_whole());
        self.keep_piece((key, piece), pool, glyph, missing)
    }

    /// Makes the glyph for `c` in `variant`, one cell wide, ahead of any
    /// frame that shows it, as part of the start set ([`crate::start`]).
    /// A glyph already cached is left as it is. The set takes at most half
    /// of a pool's glyphs and half of its bytes, so a screen's glyphs keep
    /// the other half without evicting one, and a glyph of the set is kept
    /// as the least recently used: a glyph a screen shows is never evicted
    /// for it, and it is the first to go when a screen's glyph needs the
    /// room. A character the font lacks, or draws nothing or its missing
    /// glyph for, is passed over and not remembered: no cell shows it, so
    /// neither its failure nor its missing glyph may stand for it when a
    /// cell does. Nothing is counted among a frame's misses.
    pub(crate) fn make<F: Face>(&mut self, font: &Font<F>, c: char, variant: Variant) -> Made {
        let text = [c];
        let key = (&text[..], Width::Narrow, variant);
        let h = hash(&text, variant, false, Piece::WHOLE);
        if self
            .find(h, (&text, variant, false, Piece::WHOLE))
            .is_some()
            || !font.has_glyph(c)
        {
            return Made::Passed;
        }
        // a glyph of one cell goes to a narrow pool, of masks or of color
        // glyphs, whose half is full when either one's is
        let half = |cache: &Self, pool: usize, bytes: u64| {
            let (count, ceiling) = cache.budgets.pool(pool);
            cache.pools.get(pool).is_some_and(|p| {
                p.count < count / 2 && p.bytes.saturating_add(bytes) <= ceiling / 2
            })
        };
        if !half(self, pool_of(false, false), 0) || !half(self, pool_of(true, false), 0) {
            return Made::Full;
        }
        let Some(drawn) = self.font_glyph(font, key) else {
            return Made::Drawn;
        };
        if drawn.missing {
            return Made::Drawn;
        }
        let (glyph, scale) = self.stand_in(drawn.glyph, drawn.scale, key);
        let stored = Stored::new(&glyph, scale, self.orientation, self.storage.bits);
        let pool = pool_of(stored.is_rgba(), false);
        let bytes = u64::try_from(stored.bytes()).unwrap_or(u64::MAX);
        if !half(self, pool, bytes) {
            return Made::Full;
        }
        self.reaching |= stored.reaches();
        let entry = Entry {
            text: Text::One(c),
            variant,
            wide: false,
            piece: Piece::WHOLE,
            hash: h,
            glyph: stored,
            missing: false,
            pool,
            // older than any frame, so no frame's guard keeps it
            used: self.frame.wrapping_sub(1),
            prev: NIL,
            next: NIL,
        };
        if let Some(i) = self.insert(entry) {
            self.unlink(i);
            self.push_back(i);
        }
        Made::Drawn
    }

    /// The cached piece `piece` of the glyph for `text` in `variant`,
    /// `width` cells wide, and whether the font drew it as its missing
    /// glyph, without marking it used: what the GPU path takes before it
    /// asks the font, so a glyph the CPU path already made is not drawn
    /// again.
    #[cfg(feature = "gpu")]
    pub(crate) fn peek(
        &self,
        (text, width, variant): (&[char], Width, Variant),
        piece: Piece,
    ) -> Option<(&Stored, bool)> {
        let wide = width == Width::Wide;
        let i = self.find(
            hash(text, variant, wide, piece),
            (text, variant, wide, piece),
        )?;
        self.entry(i).map(|e| (&e.glyph, e.missing))
    }

    /// How far the glyph for `text` in `variant`, `width` cells wide, reaches
    /// past its cells: none for a glyph the font draws nothing for.
    pub(crate) fn reach<F: Face>(
        &mut self,
        font: &Font<F>,
        text: &[char],
        width: Width,
        variant: Variant,
    ) -> Reach {
        let slot = reach_slot(text, width, variant);
        if let Some(r) = slot.and_then(|i| self.reaches.get(i).copied().flatten()) {
            return r;
        }
        let reach = self
            .get(font, text, width, variant)
            .map_or(Reach::NONE, Stored::reach);
        if let Some(i) = slot {
            if self.reaches.is_empty() {
                self.reaches.resize(128 * REACH_VARIANTS, None);
            }
            if let Some(r) = self.reaches.get_mut(i) {
                *r = Some(reach);
            }
        }
        reach
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests;
