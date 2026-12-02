//! Bytes field by field: the writer that lays each field out in order,
//! and the reader that takes each field back and checks it against the
//! range it allows. Messages, rows, placements and the palette are all
//! written and read through these two.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": the compositor checks each field before it uses it.

use crate::{Refusal, Rgb, SIZE};

/// Bytes being written. A message writes into [`SIZE`] bytes, which every
/// kind's fields fit, as a test checks for the largest of each; a row or
/// a placement writes into a buffer of its own size.
pub(crate) struct Out {
    pub(crate) bytes: Vec<u8>,
}

impl Out {
    /// A message of `kind`: the kind, two zero bytes, then the body.
    pub(crate) fn message(kind: u16) -> Out {
        let mut out = Out {
            bytes: Vec::with_capacity(SIZE),
        };
        out.u16(kind);
        out.u16(0);
        out
    }

    /// Bytes with no kind, such as a row or a placement.
    pub(crate) fn plain(capacity: usize) -> Out {
        Out {
            bytes: Vec::with_capacity(capacity),
        }
    }

    /// The message's [`SIZE`] bytes, zero past its fields.
    pub(crate) fn finish(mut self) -> [u8; SIZE] {
        self.bytes.resize(SIZE, 0);
        let mut bytes = [0; SIZE];
        bytes.copy_from_slice(self.bytes.get(..SIZE).unwrap_or_default());
        bytes
    }

    pub(crate) fn put(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    pub(crate) fn u8(&mut self, v: u8) {
        self.put(&[v]);
    }

    pub(crate) fn bool(&mut self, v: bool) {
        self.u8(u8::from(v));
    }

    pub(crate) fn u16(&mut self, v: u16) {
        self.put(&v.to_le_bytes());
    }

    pub(crate) fn u32(&mut self, v: u32) {
        self.put(&v.to_le_bytes());
    }

    pub(crate) fn u64(&mut self, v: u64) {
        self.put(&v.to_le_bytes());
    }

    pub(crate) fn i32(&mut self, v: i32) {
        self.put(&v.to_le_bytes());
    }

    pub(crate) fn rgb(&mut self, c: Rgb) {
        self.put(&[c.r, c.g, c.b]);
    }
}

/// Bytes being read, checked field by field.
pub(crate) struct In<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> In<'a> {
    /// Bytes with no kind, read from the start.
    pub(crate) fn plain(bytes: &'a [u8]) -> In<'a> {
        In { bytes, at: 0 }
    }

    /// A message's kind, once its size and reserved bytes are checked.
    pub(crate) fn message(bytes: &'a [u8]) -> Result<(In<'a>, u16), Refusal> {
        if bytes.len() != SIZE {
            return Err(Refusal::Size(bytes.len()));
        }
        let mut r = In::plain(bytes);
        let kind = r.u16("kind")?;
        if r.u16("kind")? != 0 {
            return Err(Refusal::Padding);
        }
        Ok((r, kind))
    }

    pub(crate) fn take(&mut self, n: usize, field: &'static str) -> Result<&'a [u8], Refusal> {
        let end = self.at.checked_add(n).ok_or(Refusal::Field(field))?;
        let got = self.bytes.get(self.at..end).ok_or(Refusal::Field(field))?;
        self.at = end;
        Ok(got)
    }

    fn array<const N: usize>(&mut self, field: &'static str) -> Result<[u8; N], Refusal> {
        self.take(N, field)?
            .try_into()
            .map_err(|_| Refusal::Field(field))
    }

    pub(crate) fn u8(&mut self, field: &'static str) -> Result<u8, Refusal> {
        Ok(u8::from_le_bytes(self.array(field)?))
    }

    pub(crate) fn u16(&mut self, field: &'static str) -> Result<u16, Refusal> {
        Ok(u16::from_le_bytes(self.array(field)?))
    }

    pub(crate) fn u32(&mut self, field: &'static str) -> Result<u32, Refusal> {
        Ok(u32::from_le_bytes(self.array(field)?))
    }

    pub(crate) fn u64(&mut self, field: &'static str) -> Result<u64, Refusal> {
        Ok(u64::from_le_bytes(self.array(field)?))
    }

    pub(crate) fn i32(&mut self, field: &'static str) -> Result<i32, Refusal> {
        Ok(i32::from_le_bytes(self.array(field)?))
    }

    pub(crate) fn rgb(&mut self, field: &'static str) -> Result<Rgb, Refusal> {
        let [r, g, b] = self.array(field)?;
        Ok(Rgb { r, g, b })
    }

    pub(crate) fn bool(&mut self, field: &'static str) -> Result<bool, Refusal> {
        match self.u8(field)? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Refusal::Field(field)),
        }
    }

    /// A `u16` from `lo` to `hi`.
    pub(crate) fn u16_in(&mut self, lo: u16, hi: u16, field: &'static str) -> Result<u16, Refusal> {
        let v = self.u16(field)?;
        (lo..=hi)
            .contains(&v)
            .then_some(v)
            .ok_or(Refusal::Field(field))
    }

    /// A `u32` from `lo` to `hi`.
    pub(crate) fn u32_in(&mut self, lo: u32, hi: u32, field: &'static str) -> Result<u32, Refusal> {
        let v = self.u32(field)?;
        (lo..=hi)
            .contains(&v)
            .then_some(v)
            .ok_or(Refusal::Field(field))
    }

    /// A `u64` from `lo` to `hi`.
    pub(crate) fn u64_in(&mut self, lo: u64, hi: u64, field: &'static str) -> Result<u64, Refusal> {
        let v = self.u64(field)?;
        (lo..=hi)
            .contains(&v)
            .then_some(v)
            .ok_or(Refusal::Field(field))
    }

    /// An id the sender chose: never 0.
    pub(crate) fn id(&mut self, field: &'static str) -> Result<u32, Refusal> {
        self.u32_in(1, u32::MAX, field)
    }

    /// A character, or `None` for 0.
    pub(crate) fn char(&mut self, field: &'static str) -> Result<Option<char>, Refusal> {
        match self.u32(field)? {
            0 => Ok(None),
            c => char::from_u32(c).map(Some).ok_or(Refusal::Field(field)),
        }
    }

    /// Nothing, once every byte is read: a byte left over refuses the
    /// whole as `field`.
    pub(crate) fn done(self, field: &'static str) -> Result<(), Refusal> {
        match self.at == self.bytes.len() {
            true => Ok(()),
            false => Err(Refusal::Field(field)),
        }
    }

    /// The value, once every byte past the fields is checked to be zero.
    pub(crate) fn end<T>(self, value: T) -> Result<T, Refusal> {
        let rest = self.bytes.get(self.at..).unwrap_or_default();
        if rest.iter().any(|&b| b != 0) {
            return Err(Refusal::Padding);
        }
        Ok(value)
    }
}
