//! The kernel's font, which the broker reads from the VT while the VT is
//! still in text mode and hands the drawer in a sealed memory file: the
//! font's shape as the order names it, the writing of the file, and its
//! reading back, checked against that shape.
//!
//! References:
//! - ADR-1400 D4, "The device protocol": the orders that carry a descriptor.

use std::io;
use std::os::fd::OwnedFd;

use crate::{FONT_GLYPHS_MAX, FONT_HEIGHT_MAX, FONT_WIDTH_MAX};

#[cfg(doc)]
use crate::Order;

/// The kernel's font, as the broker read it from the VT while the VT was
/// still in text mode. The glyphs and the Unicode map travel in a sealed
/// memory file that comes with the order: `glyphs` glyphs of `height`
/// rows of `width.div_ceil(8)` bytes, then `pairs` pairs of a codepoint
/// and a glyph's place, each two little-endian `u16`s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KernelFont {
    /// 1 to [`FONT_WIDTH_MAX`] pixels.
    pub width: u8,
    /// 1 to [`FONT_HEIGHT_MAX`] pixels.
    pub height: u8,
    /// 1 to [`FONT_GLYPHS_MAX`].
    pub glyphs: u16,
    /// The Unicode map's pairs, any number the kernel's map call can give.
    pub pairs: u16,
}

/// A kernel font's glyphs, and its Unicode map as `(codepoint, place)`.
pub type FontFile = (Vec<u8>, Vec<(u16, u16)>);

impl KernelFont {
    /// How many bytes the glyphs fill.
    pub fn glyph_bytes(&self) -> usize {
        let row = usize::from(self.width).div_ceil(8);
        row.saturating_mul(usize::from(self.height))
            .saturating_mul(usize::from(self.glyphs))
    }

    /// How many bytes the memory file holds: the glyphs, then the pairs.
    pub fn bytes(&self) -> usize {
        self.glyph_bytes()
            .saturating_add(usize::from(self.pairs).saturating_mul(4))
    }

    /// The font of `width` by `height` pixels whose glyphs are `glyphs`
    /// and whose Unicode map is `pairs`, as `(codepoint, place)`, in a
    /// sealed memory file the broker passes with [`Order::Font`]. `None`
    /// when the shape is outside the protocol's bounds or `glyphs` does not
    /// fill whole glyphs of that shape.
    pub fn file(
        width: u32,
        height: u32,
        glyphs: &[u8],
        pairs: &[(u16, u16)],
    ) -> io::Result<Option<(KernelFont, OwnedFd)>> {
        let row = usize::try_from(width.div_ceil(8)).unwrap_or(usize::MAX);
        let glyph = row.saturating_mul(usize::try_from(height).unwrap_or(usize::MAX));
        let count = glyphs.len().checked_div(glyph).unwrap_or(0);
        let font = (|| {
            Some(KernelFont {
                width: u8::try_from(width)
                    .ok()
                    .filter(|w| (1..=FONT_WIDTH_MAX).contains(w))?,
                height: u8::try_from(height)
                    .ok()
                    .filter(|h| (1..=FONT_HEIGHT_MAX).contains(h))?,
                glyphs: u16::try_from(count)
                    .ok()
                    .filter(|g| (1..=FONT_GLYPHS_MAX).contains(g))?,
                pairs: u16::try_from(pairs.len()).ok()?,
            })
        })();
        let Some(font) = font.filter(|f| f.glyph_bytes() == glyphs.len()) else {
            return Ok(None);
        };
        use rustix::fs::{MemfdFlags, SealFlags};
        let fd = rustix::fs::memfd_create(
            "vtium-kernel-font",
            MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING,
        )?;
        let mut bytes = glyphs.to_vec();
        for &(codepoint, place) in pairs {
            bytes.extend_from_slice(&codepoint.to_le_bytes());
            bytes.extend_from_slice(&place.to_le_bytes());
        }
        let mut written = 0;
        while let Some(rest) = bytes.get(written..).filter(|r| !r.is_empty()) {
            written = written.saturating_add(rustix::io::write(&fd, rest)?);
        }
        rustix::fs::fcntl_add_seals(
            &fd,
            SealFlags::SHRINK | SealFlags::GROW | SealFlags::WRITE | SealFlags::SEAL,
        )?;
        Ok(Some((font, fd)))
    }

    /// The glyphs and the Unicode map in `file`, the memory file that came
    /// with [`Order::Font`]. The file must be sealed against writes and
    /// against a change of size, and hold exactly [`KernelFont::bytes`].
    pub fn read(&self, file: &OwnedFd) -> io::Result<FontFile> {
        use rustix::fs::SealFlags;
        let wanted = SealFlags::SHRINK | SealFlags::GROW | SealFlags::WRITE;
        if !rustix::fs::fcntl_get_seals(file)?.contains(wanted) {
            return Err(io::Error::other("the kernel font's file is not sealed"));
        }
        let size = usize::try_from(rustix::fs::fstat(file)?.st_size).unwrap_or(usize::MAX);
        if size != self.bytes() {
            return Err(io::Error::other(
                "the kernel font's file does not hold the font the order names",
            ));
        }
        let mut bytes = vec![0u8; size];
        let mut got = 0;
        while let Some(rest) = bytes.get_mut(got..).filter(|r| !r.is_empty()) {
            let offset = u64::try_from(got).unwrap_or(u64::MAX);
            match rustix::io::pread(file, rest, offset)? {
                0 => return Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
                n => got = got.saturating_add(n),
            }
        }
        let pairs_at = self.glyph_bytes();
        let pairs = bytes
            .get(pairs_at..)
            .unwrap_or_default()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[a, b, c, d]| (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d])))
            .collect();
        bytes.truncate(pairs_at);
        Ok((bytes, pairs))
    }
}
