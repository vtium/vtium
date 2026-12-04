//! A message's bytes, field by field: the writer that lays each field
//! out after the kind, and the reader that takes each field back and
//! checks it against the range it allows.
//!
//! References:
//! - ADR-1400 D4, "The device protocol": the fixed size and the checks before the broker acts.

use crate::{
    CELL_MAX, ConsoleRef, ERRNO_MAX, Errno, Head, IMAGE_BYTES_MAX, NAME_MAX, Refusal, SIGNAL_MAX,
    SIZE, Status,
};

/// A message being written. Every kind's fields fit in [`SIZE`] bytes,
/// which a test checks for the largest of each, so no write runs past the
/// end.
pub(super) struct Out {
    pub(super) bytes: [u8; SIZE],
    at: usize,
}

impl Out {
    pub(super) fn new(kind: u16) -> Out {
        let mut out = Out {
            bytes: [0; SIZE],
            at: 0,
        };
        out.put(&kind.to_le_bytes());
        out.put(&[0, 0]);
        out
    }

    pub(super) fn put(&mut self, bytes: &[u8]) {
        let end = self.at.saturating_add(bytes.len());
        if let Some(slot) = self.bytes.get_mut(self.at..end) {
            slot.copy_from_slice(bytes);
        }
        self.at = end;
    }

    pub(super) fn u8(&mut self, v: u8) {
        self.put(&[v]);
    }

    pub(super) fn u16(&mut self, v: u16) {
        self.put(&v.to_le_bytes());
    }

    pub(super) fn u32(&mut self, v: u32) {
        self.put(&v.to_le_bytes());
    }

    pub(super) fn u64(&mut self, v: u64) {
        self.put(&v.to_le_bytes());
    }

    /// A string in a field of `room` bytes: its length in one byte, then
    /// its bytes, then zeros.
    pub(super) fn text(&mut self, text: &str, room: usize) {
        let len = text.len().min(room);
        self.u8(u8::try_from(len).unwrap_or(u8::MAX));
        self.put(text.as_bytes().get(..len).unwrap_or_default());
        self.at = self.at.saturating_add(room.saturating_sub(len));
    }

    pub(super) fn console(&mut self, c: &ConsoleRef) {
        self.text(c.head.as_str(), NAME_MAX);
        self.u64(c.console);
    }

    pub(super) fn outcome(&mut self, r: Result<(), Errno>) {
        self.u16(match r {
            Ok(()) => 0,
            Err(Errno(e)) => e,
        });
    }

    pub(super) fn status(&mut self, s: Status) {
        let (tag, value) = match s {
            Status::Code(c) => (1, c),
            Status::Signal(n) => (2, n),
        };
        self.u8(tag);
        self.u8(value);
    }
}

/// A message being read, checked field by field.
pub(super) struct In<'a> {
    pub(super) bytes: &'a [u8],
    pub(super) at: usize,
}

impl<'a> In<'a> {
    /// The message's kind, once its size and reserved bytes are checked.
    pub(super) fn new(bytes: &'a [u8]) -> Result<(In<'a>, u16), Refusal> {
        if bytes.len() != SIZE {
            return Err(Refusal::Size(bytes.len()));
        }
        let mut r = In { bytes, at: 0 };
        let kind = r.u16("kind")?;
        if r.u16("kind")? != 0 {
            return Err(Refusal::Padding);
        }
        Ok((r, kind))
    }

    fn take(&mut self, n: usize, field: &'static str) -> Result<&'a [u8], Refusal> {
        let end = self.at.saturating_add(n);
        let got = self.bytes.get(self.at..end).ok_or(Refusal::Field(field))?;
        self.at = end;
        Ok(got)
    }

    pub(super) fn array<const N: usize>(
        &mut self,
        field: &'static str,
    ) -> Result<[u8; N], Refusal> {
        self.take(N, field)?
            .try_into()
            .map_err(|_| Refusal::Field(field))
    }

    pub(super) fn u8(&mut self, field: &'static str) -> Result<u8, Refusal> {
        Ok(u8::from_le_bytes(self.array(field)?))
    }

    pub(super) fn u16(&mut self, field: &'static str) -> Result<u16, Refusal> {
        Ok(u16::from_le_bytes(self.array(field)?))
    }

    pub(super) fn u32(&mut self, field: &'static str) -> Result<u32, Refusal> {
        Ok(u32::from_le_bytes(self.array(field)?))
    }

    fn u64(&mut self, field: &'static str) -> Result<u64, Refusal> {
        Ok(u64::from_le_bytes(self.array(field)?))
    }

    pub(super) fn bool(&mut self, field: &'static str) -> Result<bool, Refusal> {
        match self.u8(field)? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Refusal::Field(field)),
        }
    }

    /// A string in a field of `room` bytes, as [`Out::text`] writes it,
    /// with the bytes past its length zero.
    pub(super) fn text(&mut self, room: usize, field: &'static str) -> Result<&'a str, Refusal> {
        let len = usize::from(self.u8(field)?);
        let all = self.take(room, field)?;
        let (text, rest) = all.split_at_checked(len).ok_or(Refusal::Field(field))?;
        if rest.iter().any(|&b| b != 0) {
            return Err(Refusal::Field(field));
        }
        std::str::from_utf8(text).map_err(|_| Refusal::Field(field))
    }

    /// An id the drawer chose: never 0.
    pub(super) fn id(&mut self, field: &'static str) -> Result<u32, Refusal> {
        match self.u32(field)? {
            0 => Err(Refusal::Field(field)),
            id => Ok(id),
        }
    }

    pub(super) fn console(&mut self) -> Result<ConsoleRef, Refusal> {
        let head = Head::new(self.text(NAME_MAX, "head")?).ok_or(Refusal::Field("head"))?;
        let console = self.u64("console")?;
        Ok(ConsoleRef { head, console })
    }

    pub(super) fn outcome(&mut self) -> Result<Result<(), Errno>, Refusal> {
        match self.u16("errno")? {
            0 => Ok(Ok(())),
            e if e <= ERRNO_MAX => Ok(Err(Errno(e))),
            _ => Err(Refusal::Field("errno")),
        }
    }

    pub(super) fn status(&mut self) -> Result<Status, Refusal> {
        let tag = self.u8("status")?;
        let value = self.u8("status")?;
        match tag {
            1 => Ok(Status::Code(value)),
            2 if (1..=SIGNAL_MAX).contains(&value) => Ok(Status::Signal(value)),
            2 => Err(Refusal::Field("signal")),
            _ => Err(Refusal::Field("status")),
        }
    }

    pub(super) fn cell(&mut self, field: &'static str) -> Result<u32, Refusal> {
        match self.u32(field)? {
            c @ 1..=CELL_MAX => Ok(c),
            _ => Err(Refusal::Field(field)),
        }
    }

    pub(super) fn image_bytes(&mut self, field: &'static str) -> Result<u64, Refusal> {
        match self.u64(field)? {
            n @ 1..=IMAGE_BYTES_MAX => Ok(n),
            _ => Err(Refusal::Field(field)),
        }
    }

    pub(super) fn cells(&mut self, field: &'static str) -> Result<u16, Refusal> {
        match self.u16(field)? {
            0 => Err(Refusal::Field(field)),
            n => Ok(n),
        }
    }

    /// The message once every byte past its fields is checked to be zero.
    pub(super) fn end<T>(self, message: T) -> Result<T, Refusal> {
        let rest = self.bytes.get(self.at..).unwrap_or_default();
        if rest.iter().any(|&b| b != 0) {
            return Err(Refusal::Padding);
        }
        Ok(message)
    }
}
