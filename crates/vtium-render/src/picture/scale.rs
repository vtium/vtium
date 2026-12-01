//! Scaling and turning a picture in integer arithmetic only, so a picture
//! scales to the same pixels on every machine (docs/architecture.md,
//! "Determinism").
//!
//! Each output pixel is a weighted sum of source pixels, with one list of
//! weights for each output column and one for each output row. A weight is
//! 16-bit fixed point, and each list sums to exactly 65,536, so an opaque
//! picture stays opaque and a premultiplied channel never passes its alpha.
//! Where a picture shrinks, each output pixel averages the source pixels
//! its span covers, weighted by how much of each it covers (a box filter);
//! where it grows, it blends the two source pixels nearest its centre
//! (bilinear). Each output pixel is computed directly from its weights and
//! rounded once, which gives the bytes the two passes of [`turned_copy`]
//! give, whether the pixel goes into a kept copy or is scaled for one
//! frame.

use crate::target::Orientation;

/// One, in the weights' fixed point.
const ONE: u32 = 1 << 16;

/// Half of one after both axes' weights multiply, for rounding.
const HALF: u64 = 1 << 31;

/// The source pixels and weights of the output pixels `o0` onward along
/// one axis: output `o` reads `count` source pixels from `first`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Taps {
    o0: u32,
    first: Vec<u32>,
    count: Vec<u32>,
    /// `max` weights for each output pixel.
    w: Vec<u32>,
    max: usize,
}

impl Taps {
    /// The weights that take `s` source pixels to `d` output pixels, for
    /// the outputs from `o0` up to `o1`. Both sizes are at least 1 and
    /// `o1` is at most `d`; anything else gives no outputs.
    pub(crate) fn new(s: u32, d: u32, o0: u32, o1: u32) -> Taps {
        let o1 = o1.min(d);
        if s == 0 || d == 0 || o0 >= o1 {
            return Taps::default();
        }
        let max = if s > d {
            usize::try_from(s.checked_div(d).unwrap_or(0))
                .unwrap_or(usize::MAX)
                .saturating_add(2)
        } else {
            2
        };
        let n = usize::try_from(o1.saturating_sub(o0)).unwrap_or(0);
        let mut t = Taps {
            o0,
            first: Vec::with_capacity(n),
            count: Vec::with_capacity(n),
            w: vec![0; n.saturating_mul(max)],
            max,
        };
        for (i, o) in (o0..o1).enumerate() {
            let at = i.saturating_mul(max);
            let w = t.w.get_mut(at..at.saturating_add(max)).unwrap_or_default();
            let (first, count) = weights(s, d, o, w);
            t.first.push(first);
            t.count.push(count);
        }
        t
    }

    /// Output `o`'s first source pixel and its weights.
    fn at(&self, o: u32) -> Option<(u32, &[u32])> {
        let i = usize::try_from(o.checked_sub(self.o0)?).ok()?;
        let first = *self.first.get(i)?;
        let count = usize::try_from(*self.count.get(i)?).ok()?;
        let at = i.checked_mul(self.max)?;
        Some((first, self.w.get(at..at.checked_add(count)?)?))
    }
}

/// Output `o`'s weights along an axis of `s` source pixels drawn as `d`,
/// into `w`: its first source pixel and how many it reads.
fn weights(s: u32, d: u32, o: u32, w: &mut [u32]) -> (u32, u32) {
    let set = |w: &mut [u32], k: usize, v: u32| {
        if let Some(x) = w.get_mut(k) {
            *x = v;
        }
    };
    if s == d {
        set(w, 0, ONE);
        return (o, 1);
    }
    if s > d {
        // the box: the source span [o * s, (o + 1) * s), in units where a
        // source pixel is d wide
        let (s64, d64) = (u64::from(s), u64::from(d));
        let lo = u64::from(o).saturating_mul(s64);
        let hi = lo.saturating_add(s64);
        let first = u32::try_from(lo.checked_div(d64).unwrap_or(0)).unwrap_or(u32::MAX);
        let (mut count, mut sum, mut big) = (0usize, 0u32, 0usize);
        let mut i = first;
        while i < s && u64::from(i).saturating_mul(d64) < hi && count < w.len() {
            let a = u64::from(i).saturating_mul(d64);
            let b = a.saturating_add(d64);
            let ov = hi.min(b).saturating_sub(lo.max(a));
            let v = u32::try_from(
                ov.saturating_mul(u64::from(ONE))
                    .checked_div(s64)
                    .unwrap_or(0),
            )
            .unwrap_or(ONE);
            set(w, count, v);
            sum = sum.saturating_add(v);
            if v > w.get(big).copied().unwrap_or(0) {
                big = count;
            }
            count = count.saturating_add(1);
            i = i.saturating_add(1);
        }
        // the rounding left over goes to the heaviest weight
        if let Some(x) = w.get_mut(big) {
            *x = x.saturating_add(ONE.saturating_sub(sum));
        }
        return (first, u32::try_from(count).unwrap_or(0));
    }
    // bilinear: the output pixel's centre, in source pixels
    let num = u128::from(o)
        .saturating_mul(2)
        .saturating_add(1)
        .saturating_mul(u128::from(s))
        .saturating_mul(u128::from(ONE));
    let centre = num
        .checked_div(u128::from(d).saturating_mul(2))
        .unwrap_or(0);
    let p = i128::try_from(centre)
        .unwrap_or(i128::MAX)
        .saturating_sub(i128::from(ONE / 2))
        .max(0);
    let one = i128::from(ONE);
    let mut i = u32::try_from(p.checked_div(one).unwrap_or(0)).unwrap_or(u32::MAX);
    let mut f = u32::try_from(p.checked_rem(one).unwrap_or(0)).unwrap_or(0);
    if i >= s.saturating_sub(1) {
        i = s.saturating_sub(1);
        f = 0;
    }
    set(w, 0, ONE.saturating_sub(f));
    set(w, 1, f);
    (i, if f == 0 { 1 } else { 2 })
}

/// One channel, `c` 0 to 3 from blue up, of a pixel.
fn chan(p: u32, c: u32) -> u64 {
    u64::from(p >> c.saturating_mul(8) & 0xff)
}

/// The source of a scaled picture: the image's pixels, `stride` a row, and
/// the source rectangle's top left.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Source<'a> {
    pub(crate) pixels: &'a [u32],
    pub(crate) stride: usize,
    pub(crate) x: u32,
    pub(crate) y: u32,
}

impl Source<'_> {
    /// The source rectangle's row `y`, `len` pixels from its left.
    fn row(&self, y: u32, len: usize) -> &[u32] {
        let x = usize::try_from(self.x).unwrap_or(usize::MAX);
        let y = usize::try_from(self.y.saturating_add(y)).unwrap_or(usize::MAX);
        let start = y.saturating_mul(self.stride).saturating_add(x);
        self.pixels
            .get(start..start.saturating_add(len))
            .unwrap_or_default()
    }

    fn pixel(&self, x: u32, y: u32) -> u32 {
        let x = usize::try_from(self.x.saturating_add(x)).unwrap_or(usize::MAX);
        let y = usize::try_from(self.y.saturating_add(y)).unwrap_or(usize::MAX);
        y.checked_mul(self.stride)
            .and_then(|r| r.checked_add(x))
            .and_then(|i| self.pixels.get(i))
            .copied()
            .unwrap_or(0)
    }
}

/// The scaled picture's pixel at column `u`, row `v`.
pub(crate) fn eval(src: &Source<'_>, tx: &Taps, ty: &Taps, u: u32, v: u32) -> u32 {
    let (Some((fx, wx)), Some((fy, wy))) = (tx.at(u), ty.at(v)) else {
        return 0;
    };
    if let ([ONE], [ONE]) = (wx, wy) {
        return src.pixel(fx, fy);
    }
    let mut acc = [0u64; 4];
    for (k, &wyk) in (0u32..).zip(wy) {
        let row = fy.saturating_add(k);
        let mut h = [0u64; 4];
        for (i, &wxi) in (0u32..).zip(wx) {
            let p = src.pixel(fx.saturating_add(i), row);
            for (c, hc) in (0u32..).zip(h.iter_mut()) {
                *hc = hc.saturating_add(u64::from(wxi).saturating_mul(chan(p, c)));
            }
        }
        for (a, hc) in acc.iter_mut().zip(h) {
            *a = a.saturating_add(u64::from(wyk).saturating_mul(hc));
        }
    }
    round(acc)
}

/// The picture's column and row under the pixel `ox`, `oy` of its display
/// rectangle, for a picture `w` by `h` turned as `o` says. A quarter turn
/// right puts the picture's row `v` in display column `h - 1 - v`, and a
/// quarter turn left its column `u` in display row `w - 1 - u`, as the
/// renderer turns the grid.
pub(crate) fn uv(o: Orientation, (w, h): (u32, u32), (ox, oy): (u32, u32)) -> (u32, u32) {
    let back = |n: u32, v: u32| n.saturating_sub(1).saturating_sub(v);
    match o {
        Orientation::Normal => (ox, oy),
        Orientation::UpsideDown => (back(w, ox), back(h, oy)),
        Orientation::Right => (oy, back(h, ox)),
        Orientation::Left => (back(w, oy), ox),
    }
}

/// Sums the ring of filtered rows holds at most, four to a pixel: the
/// output columns go in slices narrow enough that the rows one output row
/// reads fit, so the ring's memory stays bounded however wide the picture.
const RING_MAX: usize = 1 << 16;

/// Where the picture's column `u`, row `v` lands in its display rectangle,
/// a row `dw` long: [`uv`] undone.
fn display_index(o: Orientation, (w, h): (u32, u32), (u, v): (u32, u32), dw: u32) -> usize {
    let back = |n: u32, x: u32| n.saturating_sub(1).saturating_sub(x);
    let (ox, oy) = match o {
        Orientation::Normal => (u, v),
        Orientation::UpsideDown => (back(w, u), back(h, v)),
        Orientation::Right => (back(h, v), u),
        Orientation::Left => (v, back(w, u)),
    };
    let i = u64::from(oy)
        .saturating_mul(u64::from(dw))
        .saturating_add(u64::from(ox));
    usize::try_from(i).unwrap_or(usize::MAX)
}

/// The source rectangle `sw` by `sh` of `src` scaled to `w` by `h` and
/// turned as `o` says, row by row in display order: [`turned_copy_into`]
/// into a buffer of its own.
pub(crate) fn turned_copy(
    src: &Source<'_>,
    (sw, sh): (u32, u32),
    (w, h): (u32, u32),
    o: Orientation,
) -> Vec<u32> {
    let mut out = Vec::new();
    turned_copy_into(
        src,
        (sw, sh),
        (w, h),
        o,
        false,
        (&mut Scratch::default(), &mut out),
    );
    out
}

/// One axis's weights laid out for a pass over whole rows: each output
/// pixel reads exactly `taps` source pixels from its first, as many as
/// the output that reads most, and its weights past its own count are
/// zero. Where the last of them would pass the source's end, the first
/// moves back and the weights move with it, so every read lies inside the
/// source, and a zero weight adds nothing to a sum, which leaves every sum
/// [`Taps`] gives as it is.
#[derive(Debug, Default)]
struct Dense {
    first: Vec<usize>,
    w: Vec<u32>,
    taps: usize,
}

impl Dense {
    /// The outputs of `t`, an axis whose source is `s` pixels long.
    fn new(t: &Taps, s: u32) -> Dense {
        let s = usize::try_from(s).unwrap_or(0);
        let most = t.count.iter().max().copied().unwrap_or(0);
        let taps = usize::try_from(most).unwrap_or(0).min(s).max(1);
        let n = t.first.len();
        let mut d = Dense {
            first: Vec::with_capacity(n),
            w: vec![0; n.saturating_mul(taps)],
            taps,
        };
        for (o, row) in (t.o0..).zip(d.w.chunks_exact_mut(taps)) {
            let (first, ws) = t.at(o).unwrap_or((0, &[]));
            let first = usize::try_from(first).unwrap_or(0);
            let shift = first.saturating_add(taps).saturating_sub(s);
            d.first.push(first.saturating_sub(shift));
            for (x, &k) in row.iter_mut().skip(shift).zip(ws) {
                *x = k;
            }
        }
        d
    }

    /// The power of two every nonzero weight is a multiple of: 16 when
    /// each output reads one source pixel whole.
    fn twos(&self) -> u32 {
        self.w
            .iter()
            .filter(|&&k| k != 0)
            .map(|k| k.trailing_zeros())
            .min()
            .unwrap_or(16)
            .min(16)
    }

    /// The same outputs with every weight divided by 2^`by`, which each
    /// is a multiple of ([`Dense::twos`]).
    fn divided(&self, by: u32) -> Dense {
        Dense {
            first: self.first.clone(),
            w: self
                .w
                .iter()
                .map(|k| k.checked_shr(by).unwrap_or(0))
                .collect(),
            taps: self.taps,
        }
    }

    /// Output `o`'s first source pixel and its `taps` weights.
    fn at(&self, o: usize) -> (usize, &[u32]) {
        let first = self.first.get(o).copied().unwrap_or(0);
        let at = o.saturating_mul(self.taps);
        let w = self
            .w
            .get(at..at.saturating_add(self.taps))
            .unwrap_or_default();
        (first, w)
    }
}

/// The buffers a scaled copy is made in, kept from one copy to the next
/// so a picture scaled every frame, as a video's is, allocates nothing
/// once they have grown. A ring holds at most [`RING_MAX`] sums of at
/// most 16 bytes, 1 MiB, and the other buffers one source row and one
/// output row.
#[derive(Debug, Default)]
pub(crate) struct Scratch {
    /// The rows of [`Wide`]'s sums and of [`Narrow`]'s, as the copy uses.
    wide: Rows<[u32; 4]>,
    narrow: Rows<u64>,
    /// The source row each of the ring's rows holds.
    held: Vec<Option<usize>>,
    /// One output row of a column slice, before a turn places it.
    line: Vec<u32>,
}

/// A filter's ring of rows filtered across, and one source row's pixels
/// split as the filter sums them.
#[derive(Debug, Default)]
struct Rows<S> {
    ring: Vec<S>,
    split: Vec<S>,
}

/// How a copy's two passes sum: a source pixel split into the sum's form,
/// a source row filtered across, and the filtered rows summed down and
/// rounded.
trait Filter {
    type Sum: Copy + Default + core::fmt::Debug;

    /// Pixel `p` in the sum's form, before any weight.
    fn split(&self, p: u32) -> Self::Sum;

    /// The sum of `px` weighted by `k`.
    fn across(&self, px: &[Self::Sum], k: &[u32]) -> Self::Sum;

    /// The sum of the rows' sums `h` weighted by `k`, rounded to a pixel.
    fn down(&self, h: &[Self::Sum], k: &[u32]) -> u32;

    /// [`Filter::across`] of two pixels, the common case of a picture that
    /// grows.
    fn across2(&self, p0: Self::Sum, p1: Self::Sum, k0: u32, k1: u32) -> Self::Sum {
        self.across(&[p0, p1], &[k0, k1])
    }

    /// [`Filter::down`] of two rows.
    fn down2(&self, h0: Self::Sum, h1: Self::Sum, k0: u32, k1: u32) -> u32 {
        self.down(&[h0, h1], &[k0, k1])
    }
}

/// The filter for any weights: each channel summed in its own 32-bit
/// lane across and in 64 bits down, as [`eval`] sums it. With `ALPHA`
/// false the alpha channel is left out and every output pixel's alpha is
/// 255, which is what an opaque picture's alpha sums to, since each
/// output's weights sum to exactly one.
#[derive(Debug, Default)]
struct Wide<const ALPHA: bool>;

impl<const ALPHA: bool> Wide<ALPHA> {
    fn mul(c: [u32; 4], k: u32) -> [u32; 4] {
        c.map(|x| k.wrapping_mul(x))
    }

    fn add(a: [u32; 4], b: [u32; 4]) -> [u32; 4] {
        [
            a[0].wrapping_add(b[0]),
            a[1].wrapping_add(b[1]),
            a[2].wrapping_add(b[2]),
            a[3].wrapping_add(b[3]),
        ]
    }

    fn term(h: [u32; 4], k: u32) -> [u64; 4] {
        h.map(|c| u64::from(k).wrapping_mul(u64::from(c)))
    }

    /// Each channel's sum rounded once to a byte, as [`round`] rounds it.
    fn pack(acc: [u64; 4]) -> u32 {
        let byte = |a: u64| u32::try_from((a.wrapping_add(HALF) >> 32).min(255)).unwrap_or(255);
        let alpha = if ALPHA { byte(acc[3]) } else { 0xff };
        byte(acc[0]) | byte(acc[1]) << 8 | byte(acc[2]) << 16 | alpha << 24
    }
}

impl<const ALPHA: bool> Filter for Wide<ALPHA> {
    type Sum = [u32; 4];

    fn split(&self, p: u32) -> [u32; 4] {
        let alpha = if ALPHA { p >> 24 } else { 0 };
        [p & 0xff, p >> 8 & 0xff, p >> 16 & 0xff, alpha]
    }

    fn across(&self, px: &[[u32; 4]], k: &[u32]) -> [u32; 4] {
        px.iter()
            .zip(k)
            .fold([0; 4], |acc, (&p, &k)| Self::add(acc, Self::mul(p, k)))
    }

    fn down(&self, h: &[[u32; 4]], k: &[u32]) -> u32 {
        let mut acc = [0u64; 4];
        for (&h, &k) in h.iter().zip(k) {
            for (a, t) in acc.iter_mut().zip(Self::term(h, k)) {
                *a = a.wrapping_add(t);
            }
        }
        Self::pack(acc)
    }

    fn across2(&self, p0: [u32; 4], p1: [u32; 4], k0: u32, k1: u32) -> [u32; 4] {
        Self::add(Self::mul(p0, k0), Self::mul(p1, k1))
    }

    fn down2(&self, h0: [u32; 4], h1: [u32; 4], k0: u32, k1: u32) -> u32 {
        let (a, b) = (Self::term(h0, k0), Self::term(h1, k1));
        Self::pack([
            a[0].wrapping_add(b[0]),
            a[1].wrapping_add(b[1]),
            a[2].wrapping_add(b[2]),
            a[3].wrapping_add(b[3]),
        ])
    }
}

/// Every lane of a [`Narrow`] word: four 16-bit lanes.
const LANES: u64 = 0x0001_0001_0001_0001;

/// The filter for weights that share enough factors of two, as a picture
/// drawn at twice, four or eight times its size, at half its size or at
/// its own size along an axis has: each axis's weights are divided by the
/// power of two all of them share ([`Dense::divided`]), so that every sum
/// fits 16 bits, and the four channels are summed at once in the four
/// 16-bit lanes of one word. A sum of the divided weights times bytes is
/// the whole sum divided by both powers, so the byte it rounds to, at the
/// remaining `shift` bits, is the byte [`round`] gives the whole sum.
#[derive(Debug, Default)]
struct Narrow {
    /// The bits the summed weights take, `16 - x` plus `16 - y` for
    /// weights divided by 2^x across and 2^y down, at most 8, so a lane's
    /// sum, at most 255 times 2^shift, fits its 16 bits.
    shift: u32,
}

impl Narrow {
    /// The filter for weights whose nonzero values are multiples of 2^x
    /// across and 2^y down, when their sums fit 16 bits.
    fn of(x: u32, y: u32) -> Option<Narrow> {
        let shift = 16u32.checked_sub(x)?.checked_add(16u32.checked_sub(y)?)?;
        (shift <= 8).then_some(Narrow { shift })
    }

    fn mul(p: u64, k: u32) -> u64 {
        p.wrapping_mul(u64::from(k))
    }
}

impl Filter for Narrow {
    type Sum = u64;

    fn split(&self, p: u32) -> u64 {
        let p = u64::from(p);
        p & 0xff | (p & 0xff00) << 8 | (p & 0x00ff_0000) << 16 | (p & 0xff00_0000) << 24
    }

    fn across(&self, px: &[u64], k: &[u32]) -> u64 {
        px.iter()
            .zip(k)
            .fold(0, |acc, (&p, &k)| acc.wrapping_add(Self::mul(p, k)))
    }

    fn down(&self, h: &[u64], k: &[u32]) -> u32 {
        let acc = h
            .iter()
            .zip(k)
            .fold(0u64, |acc, (&h, &k)| acc.wrapping_add(Self::mul(h, k)));
        // each lane plus half its last place, shifted down: a lane's bits
        // that cross into the lane below land above its byte, which the
        // mask leaves out
        let half = LANES.wrapping_mul((1u64 << self.shift) >> 1);
        let x = acc.wrapping_add(half) >> self.shift & 0x00ff_00ff_00ff_00ff;
        let p = x & 0xff | x >> 8 & 0xff00 | x >> 16 & 0x00ff_0000 | x >> 24 & 0xff00_0000;
        u32::try_from(p).unwrap_or(0)
    }

    fn across2(&self, p0: u64, p1: u64, k0: u32, k1: u32) -> u64 {
        Self::mul(p0, k0).wrapping_add(Self::mul(p1, k1))
    }

    fn down2(&self, h0: u64, h1: u64, k0: u32, k1: u32) -> u32 {
        self.down(&[h0, h1], &[k0, k1])
    }
}

/// Source row `row` filtered across by `f` for the outputs `first` and
/// `w` describe, `taps` weights to an output, into `line`. Each source
/// pixel is split once, into `split`, since a picture that grows reads
/// each pixel for several outputs.
fn across<F: Filter>(
    f: &F,
    row: &[u32],
    split: &mut Vec<F::Sum>,
    (first, w, taps): (&[usize], &[u32], usize),
    line: &mut [F::Sum],
) {
    split.clear();
    split.extend(row.iter().map(|&p| f.split(p)));
    let split: &[F::Sum] = split;
    if taps == 2 {
        let (pairs, _) = w.as_chunks::<2>();
        for ((&f0, &[k0, k1]), sum) in first.iter().zip(pairs).zip(line) {
            *sum = match split.get(f0..f0.saturating_add(2)) {
                Some(&[p0, p1]) => f.across2(p0, p1, k0, k1),
                _ => F::Sum::default(),
            };
        }
    } else {
        for ((&f0, k), sum) in first.iter().zip(w.chunks_exact(taps)).zip(line) {
            let px = split.get(f0..f0.saturating_add(taps)).unwrap_or_default();
            *sum = f.across(px, k);
        }
    }
}

/// The filtered rows that start at `starts` in `ring`, `width` sums long,
/// summed down by `f` with the weights `wy`, into `out`.
fn down<F: Filter>(
    f: &F,
    ring: &[F::Sum],
    starts: &[usize],
    (width, wy): (usize, &[u32]),
    out: &mut [u32],
) {
    let row = |start: usize| {
        ring.get(start..start.saturating_add(width))
            .unwrap_or_default()
    };
    if let (&[s0, s1], &[k0, k1]) = (starts, wy) {
        for ((px, &h0), &h1) in out.iter_mut().zip(row(s0)).zip(row(s1)) {
            *px = f.down2(h0, h1, k0, k1);
        }
        return;
    }
    let mut h = Vec::with_capacity(starts.len());
    for (k, px) in out.iter_mut().enumerate() {
        h.clear();
        h.extend(
            starts
                .iter()
                .map(|&s| ring.get(s.saturating_add(k)).copied().unwrap_or_default()),
        );
        *px = f.down(&h, wy);
    }
}

/// The source rectangle `sw` by `sh` of `src` scaled to `w` by `h` and
/// turned as `o` says, row by row in display order, into `out`, with
/// `scratch`'s buffers. When `opaque` says every pixel of the source is
/// opaque, each output pixel's alpha is 255 without being summed, which is
/// what the sum gives, since each output's weights sum to exactly one.
///
/// It runs in two passes: each source row an output row reads is filtered
/// across once, into a ring holding the rows one output row needs, and
/// each output pixel then sums those rows down and is rounded once. The
/// sums are whole numbers, so the bytes are those [`eval`] gives each
/// pixel alone. When both axes' weights share enough factors of two that
/// every sum fits 16 bits, the four channels are summed at once, in one
/// word ([`Narrow`]).
pub(crate) fn turned_copy_into(
    src: &Source<'_>,
    (sw, sh): (u32, u32),
    (w, h): (u32, u32),
    o: Orientation,
    opaque: bool,
    (scratch, out): (&mut Scratch, &mut Vec<u32>),
) {
    let tx = Dense::new(&Taps::new(sw, w, 0, w), sw);
    let ty = Dense::new(&Taps::new(sh, h, 0, h), sh);
    let n = usize::try_from(u64::from(w).saturating_mul(u64::from(h))).unwrap_or(0);
    out.clear();
    out.resize(n, 0);
    let copy = Pass {
        src,
        sw,
        size: (w, h),
        o,
        tx: &tx,
        ty: &ty,
    };
    let Scratch {
        wide,
        narrow,
        held,
        line,
    } = scratch;
    let (x, y) = (tx.twos(), ty.twos());
    if let Some(f) = Narrow::of(x, y) {
        let (tx, ty) = (tx.divided(x), ty.divided(y));
        let copy = Pass {
            tx: &tx,
            ty: &ty,
            ..copy
        };
        copy.passes(&f, narrow, (held, line), out);
    } else if opaque {
        copy.passes(&Wide::<false>, wide, (held, line), out);
    } else {
        copy.passes(&Wide::<true>, wide, (held, line), out);
    }
}

/// One scaled copy: the source rectangle's pixels, `sw` wide, scaled to
/// `size` and turned as `o` says, with the weights `tx` across and `ty`
/// down.
struct Pass<'a, 'b> {
    src: &'a Source<'b>,
    sw: u32,
    size: (u32, u32),
    o: Orientation,
    tx: &'a Dense,
    ty: &'a Dense,
}

impl Pass<'_, '_> {
    /// The two passes through `f`, with the buffers of `rows`, `held` and
    /// `line`, into `out`, which holds the copy's pixels.
    fn passes<F: Filter>(
        &self,
        f: &F,
        rows: &mut Rows<F::Sum>,
        (held, line): (&mut Vec<Option<usize>>, &mut Vec<u32>),
        out: &mut [u32],
    ) {
        let (w, h) = self.size;
        let (o, tx, ty) = (self.o, self.tx, self.ty);
        let dw = if o.turned() { h } else { w };
        let taps = ty.taps;
        let wide = usize::try_from(w).unwrap_or(0);
        let slice = RING_MAX
            .checked_div(taps)
            .unwrap_or(1)
            .clamp(1, wide.max(1));
        let sw_px = usize::try_from(self.sw).unwrap_or(0);
        let mut pair: [usize; 2];
        let mut many: Vec<usize> = Vec::new();
        let mut c0 = 0usize;
        while c0 < wide {
            let c1 = c0.saturating_add(slice).min(wide);
            let width = c1.saturating_sub(c0);
            rows.ring.clear();
            rows.ring
                .resize(taps.saturating_mul(width), F::Sum::default());
            held.clear();
            held.resize(taps, None);
            line.clear();
            line.resize(width, 0);
            let first = tx.first.get(c0..c1).unwrap_or_default();
            let wx =
                tx.w.get(c0.saturating_mul(tx.taps)..c1.saturating_mul(tx.taps))
                    .unwrap_or_default();
            for v in 0..h {
                let (fy, wy) = ty.at(usize::try_from(v).unwrap_or(usize::MAX));
                // the source rows this output row reads, filtered across
                // once each; they are `taps` rows in a row, so none is
                // replaced while this output row needs it
                for r in (fy..).take(taps) {
                    let slot = r.checked_rem(taps).unwrap_or(0);
                    if held.get(slot).copied().flatten() == Some(r) {
                        continue;
                    }
                    if let Some(s) = held.get_mut(slot) {
                        *s = Some(r);
                    }
                    let at = slot.saturating_mul(width);
                    let Some(sums) = rows.ring.get_mut(at..at.saturating_add(width)) else {
                        continue;
                    };
                    let r = u32::try_from(r).unwrap_or(u32::MAX);
                    let row = self.src.row(r, sw_px);
                    across(f, row, &mut rows.split, (first, wx, tx.taps), sums);
                }
                // where each of those rows starts in the ring
                let at = |r: usize| r.checked_rem(taps).unwrap_or(0).saturating_mul(width);
                let starts: &[usize] = if taps == 2 {
                    pair = [at(fy), at(fy.saturating_add(1))];
                    &pair
                } else {
                    many.clear();
                    many.extend((fy..).take(taps).map(at));
                    &many
                };
                if o == Orientation::Normal {
                    let base = usize::try_from(u64::from(v).saturating_mul(u64::from(w)))
                        .unwrap_or(usize::MAX);
                    let span = base.saturating_add(c0)..base.saturating_add(c1);
                    if let Some(dst) = out.get_mut(span) {
                        down(f, &rows.ring, starts, (width, wy), dst);
                    }
                } else {
                    down(f, &rows.ring, starts, (width, wy), line);
                    for (u, &px) in (c0..).zip(line.iter()) {
                        let u = u32::try_from(u).unwrap_or(u32::MAX);
                        if let Some(d) = out.get_mut(display_index(o, (w, h), (u, v), dw)) {
                            *d = px;
                        }
                    }
                }
            }
            c0 = c1;
        }
    }
}

/// Four channels' sums of weights times bytes, each rounded once to a byte.
fn round(acc: [u64; 4]) -> u32 {
    let mut out = 0u32;
    for (c, a) in (0u32..).zip(acc) {
        let v = u32::try_from((a.saturating_add(HALF) >> 32).min(255)).unwrap_or(255);
        out |= v << c.saturating_mul(8);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sums(t: &Taps, n: u32) {
        for o in 0..n {
            let (_, w) = t.at(o).unwrap_or((0, &[]));
            assert_eq!(w.iter().sum::<u32>(), ONE, "output {o}");
        }
    }

    // Each output pixel's weights sum to exactly one, so an opaque picture
    // stays opaque
    #[test]
    fn every_output_pixels_weights_sum_to_one() {
        for (s, d) in [
            (1, 1),
            (3, 7),
            (7, 3),
            (16, 8),
            (100, 37),
            (37, 100),
            (65535, 1),
        ] {
            sums(&Taps::new(s, d, 0, d), d);
        }
    }

    #[test]
    fn an_opaque_picture_stays_opaque_at_every_scale() {
        let px: Vec<u32> = (0..35u32)
            .map(|i| 0xff00_0000 | (i * 0x0007_0503))
            .collect();
        let src = Source {
            pixels: &px,
            stride: 7,
            x: 0,
            y: 0,
        };
        for (w, h) in [(3, 2), (7, 5), (13, 11), (1, 1)] {
            for p in turned_copy(&src, (7, 5), (w, h), Orientation::Normal) {
                assert_eq!(p >> 24, 0xff, "{w}x{h}: {p:08x}");
            }
        }
    }

    #[test]
    fn at_its_own_size_a_picture_is_its_pixels() {
        let px: Vec<u32> = (0..12u32).map(|i| i * 0x0101_0101).collect();
        let src = Source {
            pixels: &px,
            stride: 4,
            x: 0,
            y: 0,
        };
        assert_eq!(turned_copy(&src, (4, 3), (4, 3), Orientation::Normal), px);
    }

    // a 2x1 picture, a over b, turned each way
    #[test]
    fn a_turned_copy_puts_each_pixel_where_the_grid_turns_it() {
        let (a, b) = (0xff00_0001, 0xff00_0002);
        let px = [a, b];
        let src = Source {
            pixels: &px,
            stride: 2,
            x: 0,
            y: 0,
        };
        let copy = |o| turned_copy(&src, (2, 1), (2, 1), o);
        assert_eq!(copy(Orientation::Normal), [a, b]);
        assert_eq!(copy(Orientation::UpsideDown), [b, a]);
        // a quarter right: the picture's left goes to the top
        assert_eq!(copy(Orientation::Right), [a, b]);
        // a quarter left: the picture's left goes to the bottom
        assert_eq!(copy(Orientation::Left), [b, a]);
    }

    /// The copy one pixel at a time through [`eval`], for the two-pass
    /// copy to match.
    fn one_pass(src: &Source<'_>, s: (u32, u32), d: (u32, u32), o: Orientation) -> Vec<u32> {
        let tx = Taps::new(s.0, d.0, 0, d.0);
        let ty = Taps::new(s.1, d.1, 0, d.1);
        let (dw, dh) = if o.turned() { (d.1, d.0) } else { d };
        let mut out = Vec::new();
        for oy in 0..dh {
            for ox in 0..dw {
                let (u, v) = uv(o, d, (ox, oy));
                out.push(eval(src, &tx, &ty, u, v));
            }
        }
        out
    }

    // the two passes sum the same whole numbers and round once, so they
    // give every byte one pass gives
    #[test]
    fn the_two_passes_give_the_bytes_of_one() {
        let px: Vec<u32> = (0..37u32 * 23)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 3) | 0x8000_0000)
            .collect();
        let src = Source {
            pixels: &px,
            stride: 37,
            x: 2,
            y: 1,
        };
        let turns = [
            Orientation::Normal,
            Orientation::Right,
            Orientation::UpsideDown,
            Orientation::Left,
        ];
        for d in [(70, 44), (35, 21), (9, 5), (1, 1), (100, 3), (2, 90)] {
            for o in turns {
                let two = turned_copy(&src, (35, 21), d, o);
                assert_eq!(two, one_pass(&src, (35, 21), d, o), "{d:?} {o:?}");
            }
        }
    }

    /// The copy as `turned_copy` made it before its buffers were kept
    /// from one copy to the next, line for line, for the new copy to match
    /// byte for byte.
    fn old_turned_copy(
        src: &Source<'_>,
        (sw, sh): (u32, u32),
        (w, h): (u32, u32),
        o: Orientation,
    ) -> Vec<u32> {
        let tx = Taps::new(sw, w, 0, w);
        let ty = Taps::new(sh, h, 0, h);
        let dw = if o.turned() { h } else { w };
        let n = usize::try_from(u64::from(w).saturating_mul(u64::from(h))).unwrap_or(0);
        let mut out = vec![0u32; n];
        let rows = ty.max.max(1);
        let slice = u32::try_from(RING_MAX.checked_div(rows).unwrap_or(1).max(1))
            .unwrap_or(u32::MAX)
            .min(w.max(1));
        // each source row filtered across: four channels' sums a pixel, each
        // at most 65,536 times 255, so a u32 holds it
        let mut ring: Vec<[u32; 4]> = Vec::new();
        let mut ring_row: Vec<Option<u32>> = vec![None; rows];
        let mut starts: Vec<usize> = Vec::with_capacity(rows);
        let width_of = |a: u32, b: u32| usize::try_from(b.saturating_sub(a)).unwrap_or(0);
        let sw_px = usize::try_from(sw).unwrap_or(0);
        let mut c0 = 0u32;
        while c0 < w {
            let c1 = c0.saturating_add(slice).min(w);
            let width = width_of(c0, c1);
            ring.clear();
            ring.resize(rows.saturating_mul(width), [0; 4]);
            ring_row.fill(None);
            for v in 0..h {
                let Some((fy, wy)) = ty.at(v) else { continue };
                // the source rows this output row reads, filtered across once
                // each; they span at most `rows`, so none is replaced while
                // this output row needs it
                for r in (fy..).take(wy.len()) {
                    let slot = usize::try_from(r)
                        .unwrap_or(0)
                        .checked_rem(rows)
                        .unwrap_or(0);
                    if ring_row.get(slot).copied().flatten() == Some(r) {
                        continue;
                    }
                    if let Some(s) = ring_row.get_mut(slot) {
                        *s = Some(r);
                    }
                    let at = slot.saturating_mul(width);
                    let Some(line) = ring.get_mut(at..at.saturating_add(width)) else {
                        continue;
                    };
                    let row = src.row(r, sw_px);
                    for (u, sum) in (c0..c1).zip(line.iter_mut()) {
                        let Some((fx, wx)) = tx.at(u) else { continue };
                        let fx = usize::try_from(fx).unwrap_or(usize::MAX);
                        let taps = row.get(fx..fx.saturating_add(wx.len())).unwrap_or_default();
                        let (mut b, mut g, mut rr, mut a) = (0u32, 0u32, 0u32, 0u32);
                        for (&p, &k) in taps.iter().zip(wx) {
                            b = b.wrapping_add(k.wrapping_mul(p & 0xff));
                            g = g.wrapping_add(k.wrapping_mul(p >> 8 & 0xff));
                            rr = rr.wrapping_add(k.wrapping_mul(p >> 16 & 0xff));
                            a = a.wrapping_add(k.wrapping_mul(p >> 24));
                        }
                        *sum = [b, g, rr, a];
                    }
                }
                // each output pixel of the slice: its rows summed down, rounded;
                // where each of those rows starts in the ring, found once a row
                starts.clear();
                starts.extend((fy..).take(wy.len()).map(|r| {
                    let slot = usize::try_from(r)
                        .unwrap_or(0)
                        .checked_rem(rows)
                        .unwrap_or(0);
                    slot.saturating_mul(width)
                }));
                let base = u64::from(v).saturating_mul(u64::from(w));
                for (k, u) in (c0..c1).enumerate() {
                    let mut acc = [0u64; 4];
                    for (&start, &wyk) in starts.iter().zip(wy) {
                        let Some(hs) = ring.get(start.saturating_add(k)) else {
                            continue;
                        };
                        for (a, &hc) in acc.iter_mut().zip(hs) {
                            *a = a.wrapping_add(u64::from(wyk).wrapping_mul(u64::from(hc)));
                        }
                    }
                    let i = if o == Orientation::Normal {
                        usize::try_from(base.saturating_add(u64::from(u))).unwrap_or(usize::MAX)
                    } else {
                        display_index(o, (w, h), (u, v), dw)
                    };
                    if let Some(px) = out.get_mut(i) {
                        *px = round(acc);
                    }
                }
            }
            c0 = c1;
        }
        out
    }

    /// A picture `w` by `h` of pixels that differ in every channel,
    /// alpha included, premultiplied as the store keeps them.
    fn busy(w: u32, h: u32) -> Vec<u32> {
        (0..w.wrapping_mul(h))
            .map(|i| {
                let p = i.wrapping_mul(2_654_435_761) >> 3;
                let a = p >> 24 | 0x40;
                let c = |s: u32| {
                    (p >> s & 0xff)
                        .wrapping_mul(a)
                        .checked_div(255)
                        .unwrap_or(0)
                };
                a << 24 | c(16) << 16 | c(8) << 8 | c(0)
            })
            .collect()
    }

    /// Whether `s` pixels drawn as `d`, across and down, sum in 16-bit
    /// lanes.
    fn narrow(s: (u32, u32), d: (u32, u32)) -> bool {
        let twos = |s: u32, d: u32| Dense::new(&Taps::new(s, d, 0, d), s).twos();
        Narrow::of(twos(s.0, d.0), twos(s.1, d.1)).is_some()
    }

    // The copy made in kept buffers gives the bytes the copy before it
    // gave: at twice the size and at four and eight times, which sum in
    // 16-bit lanes, as do half the size and the picture's own size along
    // an axis; at one and a half times and shrunk by a third, which do
    // not; at sizes with no whole ratio; at every turn; with the buffers a
    // copy of another size left behind; and for an opaque picture, whose
    // alpha is not summed.
    #[test]
    fn the_copy_in_kept_buffers_gives_the_old_copys_bytes() {
        let (iw, ih) = (41, 29);
        let px = busy(iw, ih);
        let opaque: Vec<u32> = px.iter().map(|p| p | 0xff00_0000).collect();
        let at = |pixels| Source {
            pixels,
            stride: 41,
            x: 3,
            y: 2,
        };
        let s = (36, 24);
        let turns = [
            Orientation::Normal,
            Orientation::Right,
            Orientation::UpsideDown,
            Orientation::Left,
        ];
        let sizes = [
            ((72, 48), true),
            ((144, 96), true),
            ((288, 192), true),
            ((18, 12), true),
            ((72, 24), true),
            ((36, 24), true),
            ((54, 36), false),
            ((12, 8), false),
            ((25, 17), false),
            ((37, 61), false),
            ((300, 5), false),
            ((1, 1), false),
        ];
        let mut scratch = Scratch::default();
        let mut out = Vec::new();
        for (d, sums_narrow) in sizes {
            assert_eq!(narrow(s, d), sums_narrow, "{d:?}");
            for o in turns {
                for (pixels, opaque) in [(&px, false), (&opaque, true)] {
                    let src = at(pixels);
                    let old = old_turned_copy(&src, s, d, o);
                    if !opaque {
                        assert_eq!(turned_copy(&src, s, d, o), old, "{d:?} {o:?}");
                    }
                    turned_copy_into(&src, s, d, o, opaque, (&mut scratch, &mut out));
                    assert_eq!(out, old, "{d:?} {o:?}, opaque {opaque}, kept buffers");
                }
            }
        }
        // a source one pixel wide or tall, which reads fewer pixels than
        // a growing axis's two
        let src = at(&px);
        for (s, d) in [((1, 24), (8, 48)), ((36, 1), (72, 3)), ((1, 1), (5, 4))] {
            let old = old_turned_copy(&src, s, d, Orientation::Normal);
            let kept = (&mut scratch, &mut out);
            turned_copy_into(&src, s, d, Orientation::Normal, false, kept);
            assert_eq!(out, old, "{s:?} to {d:?}");
        }
    }

    #[test]
    fn doubling_blends_neighbours_and_keeps_the_ends() {
        let px = [0xff00_0000, 0xff00_00ff];
        let src = Source {
            pixels: &px,
            stride: 2,
            x: 0,
            y: 0,
        };
        let out = turned_copy(&src, (2, 1), (4, 1), Orientation::Normal);
        let blue: Vec<u32> = out.iter().map(|p| p & 0xff).collect();
        // centres at -0.25, 0.25, 0.75, 1.25 source pixels
        assert_eq!(blue, [0, 64, 191, 255]);
    }
}
