//! The store of the glyphs the font helper sent this boot: each set it
//! sent, keyed by its cell, its variant and its double size, the lines its
//! strikes report at each cell, and the limit on the store's bytes, past
//! which the glyphs least recently on the screen leave and their sets are
//! written again without them.
//!
//! References:
//! - ADR-1200 D18: a set that carries glyphs the store holds adds only the new.
//! - ADR-1200 D19: the limit and the compaction of a full store.
//! - ADR-1200 D20: a glyph is keyed by its text, its variant and its cell.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use vtium_font::set::{PixelFormat, Set, SetBuilder, SetFace, StrikeBuilder, StrikeInfo};
use vtium_font::spacing::{Band, SpacedCell};
use vtium_font::{Cell, Decorations, Doubled, Face, Format, Glyph, Script, Variant, Width};

use super::{Shown, Text};

const GIB: u64 = 1 << 30;

/// The store's bytes on a machine with `ram` bytes, as the scrollback takes
/// its own (vtium-term's `sb_size_cap`): 16 MiB below 2 GiB, 64 MiB from 2
/// GiB, 128 MiB from 4 GiB.
pub fn store_limit(ram: u64) -> u64 {
    match ram {
        r if r >= 4 * GIB => 128 << 20,
        r if r >= 2 * GIB => 64 << 20,
        _ => 16 << 20,
    }
}

/// One set the helper sent, or its rebuild: its cell and the rows line
/// spacing adds to it, the style and script of its strikes, the face it draws
/// through, each text it maps with when the screen last showed it, and its
/// bytes.
#[derive(Debug)]
pub(super) struct Entry {
    cell: Cell,
    band: Band,
    pub(super) variant: Variant,
    /// The double size its glyphs are drawn at, in the cell
    /// [`Doubled::cell`] gives for `cell`, or `None` for the normal size.
    doubled: Option<Doubled>,
    pub(super) face: SetFace,
    /// Sorted by text.
    pub(super) glyphs: Vec<(Text, u64)>,
    bytes: u64,
}

/// The glyph `face` draws for `text` in `variant`: a codepoint's from the
/// set's map, a cluster's from its cluster map, at the face's scale or at
/// a scale of 1. A superscript or subscript glyph comes from a strike of
/// its script alone, at the face's scale, which is 1 for the helper's
/// sets.
fn draw_text(face: &SetFace, text: &[char], variant: Variant, unscaled: bool) -> Option<Glyph> {
    let style = variant.style;
    match text {
        _ if variant.script != Script::Baseline => face.draw_variant(text, variant),
        [c] if unscaled => face.draw_unscaled(&[*c], style),
        [c] => face.draw(&[*c], style),
        _ => face.cluster(text, style),
    }
}

impl Entry {
    /// The cell and band it was generated for, which it is held by.
    fn at(&self) -> SpacedCell {
        SpacedCell {
            cell: self.cell,
            band: self.band,
        }
    }

    /// The cell its set's strikes are at: its own cell, or the cell its
    /// double size draws in.
    fn drawn(&self) -> Cell {
        self.doubled
            .and_then(|d| d.cell(self.cell))
            .unwrap_or(self.cell)
    }

    /// Whether it holds glyphs in `variant` at `doubled` at `at`.
    fn is(&self, at: SpacedCell, variant: Variant, doubled: Option<Doubled>) -> bool {
        self.at() == at && self.variant == variant && self.doubled == doubled
    }

    fn find(&self, text: &[char]) -> Result<usize, usize> {
        self.glyphs
            .binary_search_by(|(t, _)| t.as_slice().cmp(text))
    }

    /// Each glyph's share of the set's bytes, rounded up: what dropping
    /// it is taken to free when the glyphs to evict are chosen.
    fn share(&self) -> u64 {
        let n = u64::try_from(self.glyphs.len()).unwrap_or(u64::MAX).max(1);
        self.bytes.div_ceil(n).max(1)
    }

    /// Drops `gone`, sorted, and writes the set again without them: the
    /// texts it no longer holds, every one of them when the set cannot be
    /// written again or holds nothing after, and the entry then left to be
    /// removed.
    fn compact(&mut self, gone: &[Text]) -> (Vec<Text>, bool) {
        self.glyphs.retain(|(t, _)| gone.binary_search(t).is_err());
        if !self.glyphs.is_empty()
            && let Some((face, bytes)) =
                rewrite(&self.face, self.drawn(), self.variant, &self.glyphs)
        {
            self.face = face;
            self.bytes = bytes;
            return (gone.to_vec(), false);
        }
        let mut all = gone.to_vec();
        all.extend(self.glyphs.iter().map(|(t, _)| t.clone()));
        all.sort_unstable();
        (all, true)
    }
}

/// The set `face` draws, written again through vtium-font's set writer
/// with only `kept`'s glyphs at `cell` in `variant`, as the helper writes an
/// answer:
/// a strike a pixel format, its chunks raw, a codepoint in its map and a
/// cluster in its cluster map. Each glyph keeps its format: RGBA stays
/// RGBA, and a mask whose every pixel, and every pixel of its ink box, is
/// 0 or 255 in a set with a 1-bit strike stays 1-bit, every other mask R8.
/// Each mask keeps its ink box past its cells (ADR-1306 D3), so the set
/// written again draws every kept glyph as the helper's set drew it. The
/// new face and its bytes; `None` when a glyph cannot be drawn or the set
/// cannot be written.
fn rewrite(
    face: &SetFace,
    cell: Cell,
    variant: Variant,
    kept: &[(Text, u64)],
) -> Option<(SetFace, u64)> {
    let set = face.set();
    let Variant { style, script } = variant;
    let strikes: Vec<StrikeInfo> = set
        .strikes()
        .filter(|s| s.cell == cell && s.style == style && s.script == script)
        .collect();
    let one_bit = strikes.iter().any(|s| s.format == PixelFormat::Bits);
    let formats = [PixelFormat::Bits, PixelFormat::R8, PixelFormat::Rgba];
    let mut builders = formats.map(|format| {
        let mut s = StrikeBuilder::new(format, cell, style)
            .script(script)
            .compress(false);
        if let Some(info) = strikes.iter().find(|s| s.format == format) {
            s = s.baseline(info.baseline).decorations(info.decorations);
        }
        (s, BTreeMap::<(bool, Vec<u8>, Option<InkBytes>), u32>::new())
    });
    let binary = |pixels: &[u8]| pixels.iter().all(|&p| p == 0 || p == 0xff);
    for (text, _) in kept {
        let glyph = draw_text(face, text, variant, true)?;
        let pixels = glyph.pixels();
        let ink = glyph.ink();
        let (slot, bytes, ink) = match glyph.format() {
            Format::Rgba => (2, pixels.to_vec(), None),
            Format::Mask if one_bit && binary(pixels) && ink.is_none_or(|i| binary(i.pixels())) => {
                let ink = match ink {
                    Some(i) => Some(ink_bytes(i, pack(i.pixels(), i.width())?)),
                    None => None,
                };
                (0, pack(pixels, glyph.width())?, ink)
            }
            Format::Mask => (
                1,
                pixels.to_vec(),
                ink.map(|i| ink_bytes(i, i.pixels().to_vec())),
            ),
        };
        let (strike, placed) = builders.get_mut(slot)?;
        let wide = glyph.cells() == Width::Wide;
        // texts that shared a glyph, its pixels and its ink, share it again
        let key = (wide, bytes, ink);
        let index = match placed.get(&key) {
            Some(&i) => i,
            None => {
                let (_, bytes, ink) = &key;
                let i = strike.glyph(glyph.cells(), bytes.clone());
                if let Some((at, size, boxed)) = ink {
                    strike.ink(i, *at, *size, boxed.clone());
                }
                placed.insert(key, i);
                i
            }
        };
        match text.as_slice() {
            [c] => strike.map(*c, index),
            cluster => strike.cluster(cluster, index),
        }
    }
    let mut builder = SetBuilder::new(set.name()).policy(set.policy());
    for (key, value) in set.meta().filter(|(k, _)| !matches!(*k, "name" | "format")) {
        builder = builder.meta(key, value);
    }
    for (strike, _) in builders {
        if !strike.is_empty() {
            builder = builder.strike(strike);
        }
    }
    let bytes = builder.write().ok()?;
    let len = u64::try_from(bytes.len()).ok()?;
    let set = Set::from_bytes(bytes).ok()?;
    Some((SetFace::new(Arc::new(set), cell.height)?, len))
}

/// An ink box as a strike writes it ([`StrikeBuilder::ink`]): its place
/// from the glyph's first cell, its size, and its bytes in the strike's
/// format.
pub(super) type InkBytes = ((i32, i32), (u32, u32), Vec<u8>);

/// `ink`'s place and size, with `bytes`, its pixels in the strike's format.
pub(super) fn ink_bytes(ink: &vtium_font::Ink, bytes: Vec<u8>) -> InkBytes {
    ((ink.left(), ink.top()), (ink.width(), ink.height()), bytes)
}

/// A mask of 0 and 255, `width` pixels a row, as 1-bit rows padded to a
/// byte, the first pixel the high bit.
fn pack(pixels: &[u8], width: u32) -> Option<Vec<u8>> {
    let width = usize::try_from(width).ok().filter(|&w| w > 0)?;
    let row = width.div_ceil(8);
    let mut out = Vec::with_capacity(row.checked_mul(pixels.len().checked_div(width)?)?);
    for line in pixels.chunks(width) {
        let at = out.len();
        out.resize(at.checked_add(row)?, 0);
        for (x, _) in line.iter().enumerate().filter(|&(_, &p)| p != 0) {
            *out.get_mut(at.checked_add(x / 8)?)? |= 0x80 >> (x % 8);
        }
    }
    Some(out)
}

/// The helper's glyphs this boot.
#[derive(Debug, Default)]
pub struct Generated {
    pub(super) entries: Vec<Entry>,
    /// The underline and strike-through lines the helper's answers report
    /// at each cell and band, one for each script, from the last answer
    /// that added a glyph there. They are kept apart from the glyphs, so a
    /// cell keeps its font's lines when a full store evicts every glyph at
    /// it, and they go only when [`Generated::retain`] drops the cell.
    lines: Vec<CellLines>,
    /// Counts [`Generated::touch`]es: the store's clock.
    tick: u64,
}

/// The lines the helper's answers in `script` report at `at`.
#[derive(Clone, Copy, Debug)]
struct CellLines {
    at: SpacedCell,
    script: Script,
    lines: Decorations,
}

/// The store, shared between the console and its displays' faces, which
/// draw on their heads' render threads: each lock is held for one lookup
/// or one change, never across a frame.
pub type Shared = Arc<Mutex<Generated>>;

/// The store behind `shared`, locked. A panic while it was held ends the
/// process (ADR-1401 D10), so a poisoned lock is never met outside a test.
pub fn lock(shared: &Shared) -> MutexGuard<'_, Generated> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a set of the store's glyphs is held by: the cell and the rows line
/// spacing adds to it, the variant, and the double size, `None` for the
/// normal size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub at: SpacedCell,
    pub variant: Variant,
    pub doubled: Option<Doubled>,
}

/// A set the helper sent, without the glyphs the store held at its cell
/// when it was made ([`Generated::fresh`]): what adding it takes.
#[derive(Debug)]
pub struct Fresh(Entry);

impl Fresh {
    /// The bytes the store counts for it.
    pub fn bytes(&self) -> u64 {
        self.0.bytes
    }

    /// The texts it adds, in order.
    pub fn texts(&self) -> impl Iterator<Item = &Text> + '_ {
        self.0.glyphs.iter().map(|(t, _)| t)
    }
}

impl Generated {
    /// A checked set of glyphs at `at`, a cell and the rows line spacing
    /// adds to it (ADR-1302 D13), in `variant`, mapping the codepoints of
    /// `runs` and the clusters its cluster map holds at the cell in that
    /// variant, and taking `bytes`, without the glyphs the store holds at
    /// `at` in `variant` (ADR-1200 D18): a set that carries some is written again without them, as
    /// compaction writes one (`rewrite`), and counts the bytes written.
    /// It adds nothing when it carries nothing new, or when it cannot be
    /// written again. `None` when `set` has no face at the cell.
    pub fn fresh(
        &self,
        (at, variant): (impl Into<SpacedCell>, Variant),
        set: Arc<Set>,
        runs: &[(u32, u32)],
        bytes: u64,
    ) -> Option<Fresh> {
        self.fresh_at((at.into(), variant, None), set, runs, bytes)
    }

    /// [`Generated::fresh`] for a set of glyphs drawn at the double size
    /// `doubled` for the cell `at`, as the helper answers a double ask: its
    /// strikes are at the cell [`Doubled::cell`] gives, and the store holds
    /// them apart from the glyphs of the normal size.
    pub fn fresh_doubled(
        &self,
        (at, variant, doubled): (impl Into<SpacedCell>, Variant, Doubled),
        set: Arc<Set>,
        runs: &[(u32, u32)],
        bytes: u64,
    ) -> Option<Fresh> {
        self.fresh_at((at.into(), variant, Some(doubled)), set, runs, bytes)
    }

    fn fresh_at(
        &self,
        (at, variant, doubled): (SpacedCell, Variant, Option<Doubled>),
        set: Arc<Set>,
        runs: &[(u32, u32)],
        bytes: u64,
    ) -> Option<Fresh> {
        let drawn = match doubled {
            Some(d) => d.cell(at.cell)?,
            None => at.cell,
        };
        let clusters: Vec<Text> = set
            .strike_clusters()
            .filter(|(of, _)| {
                of.cell == drawn && of.style == variant.style && of.script == variant.script
            })
            .map(|(_, key)| key)
            .collect();
        let face = SetFace::new(set, drawn.height)?;
        let mut glyphs: Vec<(Text, u64)> = runs
            .iter()
            .flat_map(|&(first, n)| (0..n).map(move |i| first.checked_add(i)))
            .filter_map(|c| char::from_u32(c?))
            .map(|c| vec![c])
            .chain(clusters)
            .map(|t| (t, self.tick))
            .collect();
        glyphs.sort_unstable();
        glyphs.dedup_by(|a, b| a.0 == b.0);
        let held: Vec<Text> = glyphs
            .iter()
            .map(|(t, _)| t)
            .filter(|t| self.entry_at((at, variant, doubled), t).is_some())
            .cloned()
            .collect();
        let mut entry = Entry {
            cell: at.cell,
            band: at.band,
            variant,
            doubled,
            face,
            glyphs,
            bytes,
        };
        if !held.is_empty() && entry.compact(&held).1 {
            entry.glyphs.clear();
            entry.bytes = 0;
        }
        Some(Fresh(entry))
    }

    /// Adds `fresh`: the face it draws through, for the caller to ask what
    /// it holds; `None` when it adds no glyph. The lines its strikes
    /// report become its cell's lines in its script when it adds a glyph,
    /// and when the store keeps none there yet.
    pub fn add(&mut self, fresh: Fresh) -> Option<SetFace> {
        let Fresh(entry) = fresh;
        self.keep_lines(&entry);
        if entry.glyphs.is_empty() {
            return None;
        }
        let face = entry.face.clone();
        self.entries.push(entry);
        Some(face)
    }

    /// Keeps the lines `entry`'s strikes report at its cell and band in
    /// its script. Every answer in one script at one cell and band reports
    /// the same lines while the helper runs: the frit's first source's, at
    /// the small glyph's size for a superscript or subscript. When the
    /// helper crashes on a font, vtium leaves that font out and starts the
    /// helper again without dropping the store, so the next source's
    /// answers report other lines. An answer that adds a glyph therefore
    /// replaces the kept lines, and the lines follow the font that draws
    /// the newest glyphs. An answer that adds none keeps its lines only
    /// where none are kept yet, since the glyphs already held at the cell
    /// came with the kept lines. An answer drawn at a double size reports
    /// the lines of the larger cell, so it says nothing about the cell's
    /// own lines.
    fn keep_lines(&mut self, entry: &Entry) {
        if entry.doubled.is_some() {
            return;
        }
        let (at, script) = (entry.at(), entry.variant.script);
        let lines = match script {
            Script::Baseline => entry.face.decorations(),
            _ => entry.face.script_decorations(script),
        };
        match self
            .lines
            .iter_mut()
            .find(|l| l.at == at && l.script == script)
        {
            Some(kept) if !entry.glyphs.is_empty() => kept.lines = lines,
            Some(_) => {}
            None => self.lines.push(CellLines { at, script, lines }),
        }
    }

    /// Whether the store holds at `at`, in any variant, the glyph of a
    /// cluster `c` begins.
    pub(super) fn begins(&self, at: SpacedCell, c: char) -> bool {
        self.normal().filter(|e| e.at() == at).any(|e| {
            let i = e
                .glyphs
                .partition_point(|(t, _)| t.as_slice() <= [c].as_slice());
            e.glyphs
                .get(i)
                .is_some_and(|(t, _)| t.len() > 1 && t.first() == Some(&c))
        })
    }

    /// Whether the store holds `text`'s glyph at `at` in `variant`.
    pub(super) fn held(&self, at: SpacedCell, variant: Variant, text: &[char]) -> bool {
        self.entry(at, variant, text).is_some()
    }

    /// Whether the store holds `text`'s glyph at `at` in `variant`, for
    /// the tests of the console's record of what it holds.
    #[cfg(test)]
    pub(crate) fn holds_variant(&self, at: SpacedCell, variant: Variant, text: &[char]) -> bool {
        self.held(at, variant, text)
    }

    /// Whether the store holds `text`'s glyph at `at` in any variant.
    pub(super) fn held_any(&self, at: SpacedCell, text: &[char]) -> bool {
        self.normal().any(|e| e.at() == at && e.find(text).is_ok())
    }

    /// The entries of glyphs at the normal size.
    fn normal(&self) -> impl Iterator<Item = &Entry> + '_ {
        self.entries.iter().filter(|e| e.doubled.is_none())
    }

    /// The entry holding `text`'s glyph at `at` in `variant`.
    fn entry(&self, at: SpacedCell, variant: Variant, text: &[char]) -> Option<&Entry> {
        self.entry_at((at, variant, None), text)
    }

    /// The entry holding `text`'s glyph at `at` in `variant` at `doubled`.
    fn entry_at(
        &self,
        (at, variant, doubled): (SpacedCell, Variant, Option<Doubled>),
        text: &[char],
    ) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|e| e.is(at, variant, doubled) && e.find(text).is_ok())
    }

    /// The bytes held: each set's as the helper sent it or as compaction
    /// wrote it again.
    pub fn bytes(&self) -> u64 {
        self.entries.iter().map(|e| e.bytes).sum()
    }

    /// Frees at least `overrun` bytes for an ask at a full store: drops
    /// the glyphs least recently shown, across every set, until their
    /// share of their sets' bytes covers it, and writes each set they
    /// leave again without them (`rewrite`). When the rewritten sets
    /// free less than their share, the next least recently shown glyphs
    /// go too. The texts no longer held, by cell, band, variant and double
    /// size; nothing is redrawn, and each is asked for again when the
    /// screen shows it. Each cell keeps the lines its answers reported,
    /// even when no glyph at it is left.
    pub fn make_room(&mut self, overrun: u64) -> Vec<(Held, Vec<Text>)> {
        let mut out: Vec<(Held, Vec<Text>)> = Vec::new();
        let mut short = overrun;
        while short > 0 && !self.entries.is_empty() {
            let held = self.bytes();
            let mut oldest: Vec<(u64, usize, &Text)> = self
                .entries
                .iter()
                .enumerate()
                .flat_map(|(i, e)| e.glyphs.iter().map(move |(t, used)| (*used, i, t)))
                .collect();
            oldest.sort_unstable();
            let mut gone: Vec<Vec<Text>> = vec![Vec::new(); self.entries.len()];
            let mut freed = 0u64;
            for (_, i, t) in oldest {
                if freed >= short {
                    break;
                }
                let (Some(list), Some(e)) = (gone.get_mut(i), self.entries.get(i)) else {
                    continue;
                };
                list.push(t.clone());
                freed = freed.saturating_add(e.share());
            }
            if freed == 0 {
                // no set maps a text, so none draws a glyph
                self.entries.clear();
                break;
            }
            for (i, mut list) in gone.into_iter().enumerate().rev() {
                let Some(e) = self.entries.get_mut(i).filter(|_| !list.is_empty()) else {
                    continue;
                };
                list.sort_unstable();
                let (lost, empty) = e.compact(&list);
                let held = Held {
                    at: e.at(),
                    variant: e.variant,
                    doubled: e.doubled,
                };
                if empty {
                    self.entries.remove(i);
                }
                match out.iter_mut().find(|(of, _)| *of == held) {
                    Some((_, texts)) => texts.extend(lost),
                    None => out.push((held, lost)),
                }
            }
            short = short.saturating_sub(held.saturating_sub(self.bytes()));
        }
        for (_, texts) in &mut out {
            texts.sort_unstable();
            texts.dedup();
        }
        out.retain(|(_, texts)| !texts.is_empty());
        out
    }

    /// The screen shows `shown` at `at`: the glyphs of its characters
    /// and its clusters in its variant are the most recently shown.
    pub fn touch(&mut self, at: SpacedCell, shown: &Shown) {
        self.tick = self.tick.saturating_add(1);
        let tick = self.tick;
        let singles = shown.chars.iter().map(std::slice::from_ref);
        let texts: Vec<&[char]> = singles
            .chain(shown.clusters.iter().map(Vec::as_slice))
            .collect();
        for e in self
            .entries
            .iter_mut()
            .filter(|e| e.is(at, shown.variant, shown.doubled))
        {
            for &t in &texts {
                if let Ok(i) = e.find(t)
                    && let Some((_, used)) = e.glyphs.get_mut(i)
                {
                    *used = tick;
                }
            }
        }
    }

    /// Drops the glyphs and the kept lines of every cell and band but
    /// `cells`.
    pub fn retain(&mut self, cells: &[SpacedCell]) {
        self.entries.retain(|e| cells.contains(&e.at()));
        self.lines.retain(|l| cells.contains(&l.at));
    }

    /// Whether any glyph at `at` is held.
    pub fn holds(&self, at: SpacedCell) -> bool {
        self.entries.iter().any(|e| e.at() == at)
    }

    /// The lines the helper's strikes in `script` at `at` report, kept
    /// from the last answer that added a glyph in that script at the cell
    /// and band: for the baseline, the frit's first source's lines, and
    /// for a superscript or subscript, those lines at the small glyph's
    /// size, where its own box lies. `None` until the helper's first
    /// answer in `script` at `at` is added, and again once the store drops
    /// the cell.
    ///
    /// References:
    /// - ADR-1302 D3: the underline and strike-through follow the font's lines.
    /// - ADR-1202 D8: a superscript or subscript strike reports its script's lines.
    pub(super) fn decorations(&self, at: SpacedCell, script: Script) -> Option<Decorations> {
        self.lines
            .iter()
            .find(|l| l.at == at && l.script == script)
            .map(|l| l.lines)
    }

    /// Whether the store keeps lines at `at` in any script: whether the
    /// helper has answered at the cell at its normal size since the store
    /// last dropped it.
    pub(super) fn answered(&self, at: SpacedCell) -> bool {
        self.lines.iter().any(|l| l.at == at)
    }

    /// How many cells the store's normal glyph for `c` at `at` spans, as
    /// its set's map marks it, without drawing it; `None` when the store
    /// holds no such glyph.
    pub(super) fn advance(&self, at: SpacedCell, c: char) -> Option<Width> {
        self.entry(at, Variant::default(), &[c])?.face.advance(c)
    }

    /// `text`'s glyph at `at` in `variant`, from the store: a set of that
    /// variant's, drawn as it is.
    pub(super) fn draw(&self, at: SpacedCell, text: &[char], variant: Variant) -> Option<Glyph> {
        let face = &self.entry(at, variant, text)?.face;
        draw_text(face, text, variant, false)
    }

    /// The glyph for `text`, a character or a cluster, in `variant` drawn
    /// at the double size `doubled` for the cell `at`, from a set the
    /// helper drew at that size; `None` while the store holds none.
    pub(super) fn draw_doubled(
        &self,
        at: SpacedCell,
        text: &[char],
        (variant, doubled): (Variant, Doubled),
    ) -> Option<Glyph> {
        let face = &self.entry_at((at, variant, Some(doubled)), text)?.face;
        draw_text(face, text, variant, false)
    }
}
