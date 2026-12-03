//! The iTerm2 compatibility handler, which takes iTerm2's inline pictures,
//! OSC `1337;File=` and its transfer in parts (ADR-1103).
//!
//! vtium-term's router hands the handler each string whole, with the
//! `1337;` cut off, in one [`feed`](Handler::feed) between a
//! [`start`](Handler::start) and a [`finish`](Handler::finish). The
//! handler takes four strings:
//!
//! - `File=KEYS:BASE64` is a picture in one string. Its keys are read as
//!   `keys` describes; a string with no `:`, or without `inline=1`, is
//!   dropped.
//! - `MultipartFile=KEYS` starts a *transfer in parts*: a picture too large
//!   for one string, sent as a run of `FilePart=BASE64` strings, each a
//!   piece of the base64 file, and ended by `FileEnd`. A part need not hold
//!   a multiple of 4 base64 characters: the decoder carries up to 3 left
//!   over into the next part. Output between the parts, text included,
//!   leaves the transfer as it is. A `FilePart=` or `FileEnd` with no
//!   transfer in progress is ignored.
//!
//! The handler decodes the base64 into a buffer reserved under the
//! console's image budget as it grows. Once a picture's file is whole, the
//! handler sends it to the image helper as inline bytes with the any-image
//! flag (ADR-1101, D7), and the helper decodes it as PNG, JPEG or GIF by
//! its first bytes. The decoded picture is stored at its own size under the
//! sixel tag, so every sixel rule applies to it, and placed at the cursor
//! as a sixel is with sixel scrolling on (`place_scrolling`), sized by
//! its keys. Mode 80 (DECSDM) and mode 8452 are sixel modes and do not
//! apply: an iTerm2 picture always scrolls, and the cursor ends at the
//! picture's left column.
//!
//! The handler drops a transfer in progress, giving its reservation back,
//! on a new `MultipartFile=` or `File=`, which then goes on as a string of
//! its own; on RIS; when its file would pass [`ITERM2_FILE_MAX`] or its
//! parts [`ITERM2_PARTS_MAX`]; when a part's base64 does not decode; when
//! the budget refuses the buffer's growth; and when it is cancelled, which
//! vtium-term does when the iTerm2 switch goes off and when it drops an
//! OSC 1337 string, one past the OSC bound or one a control cut short.
//!
//! iTerm2's protocol answers nothing, so the handler writes no reply: a
//! picture that fails at any step is dropped, and the context notes why.

mod keys;
#[cfg(test)]
mod tests;

use vtium_parse::Chunk;

use self::keys::{Keys, drawn};
use crate::bounds::{
    BOX_CELLS_MAX, FRAMES_MAX, IMAGE_OVERHEAD, IMAGE_SIDE_MAX, ITERM2_FILE_MAX, ITERM2_PARTS_MAX,
};
use crate::decode::base64::{Base64, Sink};
use crate::decode::{FrameLimits, Medium, Payload, Reply, Request};
use crate::handler::{Cause, Context, Handler, Intro};
use crate::image::{ImageKey, NewImage};
use crate::protocol::{chunk_work, place_scrolling};
use crate::rules::Protocol;
use crate::store::{Control, NewFrame, Reservation, layer_cost};

/// The first bytes a file's buffer reserves; it doubles from there.
const BUFFER_FIRST: u64 = 4096;

/// The iTerm2 protocol's front end.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Iterm2 {
    /// A picture whose file the string just fed made whole, for
    /// [`finish`](Handler::finish) to send to the helper.
    ready: Option<(Keys, File)>,
    /// The transfer in parts in progress.
    transfer: Option<Transfer>,
    /// The keys of the picture whose request is out, and the reservation
    /// its file holds until the answer comes.
    pending: Option<(Keys, Option<Reservation>)>,
}

/// A file's bytes as the base64 decodes, and the reservation that holds
/// them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct File {
    data: Vec<u8>,
    /// The bytes reserved, which the buffer grows within.
    cap: u64,
    reservation: Option<Reservation>,
}

impl File {
    fn release(self, ctx: &mut dyn Context) {
        if let Some(r) = self.reservation {
            ctx.unreserve(r);
        }
    }
}

/// A transfer in parts.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Transfer {
    keys: Keys,
    base64: Base64,
    file: File,
    parts: u64,
}

/// The base64 decoder's sink: a file growing under the budget and
/// [`ITERM2_FILE_MAX`], which fails once and takes nothing more.
struct Fill<'a> {
    ctx: &'a mut dyn Context,
    file: &'a mut File,
    failed: Option<&'static str>,
}

impl Sink for Fill<'_> {
    fn open(&self) -> bool {
        self.failed.is_none()
    }

    fn bytes(&mut self, data: &[u8]) {
        let len = u64::try_from(self.file.data.len()).unwrap_or(u64::MAX);
        let need = len.saturating_add(u64::try_from(data.len()).unwrap_or(u64::MAX));
        if need > ITERM2_FILE_MAX {
            self.failed = Some("the file passes ITERM2_FILE_MAX"); // not on screen: a picture's note, which only info and debug log lines show
            return;
        }
        if need > self.file.cap {
            let mut grown = self.file.cap.max(BUFFER_FIRST);
            while grown < need {
                grown = grown.saturating_mul(2);
            }
            let grown = grown.min(ITERM2_FILE_MAX);
            let more = grown.saturating_sub(self.file.cap);
            let ok = match &mut self.file.reservation {
                Some(r) => self.ctx.grow(r, more).is_ok(),
                None => match self.ctx.reserve(Protocol::SIXEL, 0, more) {
                    Ok(r) => {
                        self.file.reservation = Some(r);
                        true
                    }
                    Err(_) => false,
                },
            };
            if !ok {
                self.failed = Some("the budget refuses the file's buffer"); // not on screen: a picture's note, which only info and debug log lines show
                return;
            }
            self.file.cap = grown;
            let room = usize::try_from(more).unwrap_or(0);
            if self.file.data.try_reserve_exact(room).is_err() {
                self.failed = Some("memory refuses the file's buffer"); // not on screen: a picture's note, which only info and debug log lines show
                return;
            }
        }
        self.file.data.extend_from_slice(data);
    }

    fn error(&mut self) {
        self.failed = Some(BAD_BASE64);
    }
}

/// Who can act on a failure of [`fill`]: base64 that does not decode is
/// the program's, and a bound, the budget or memory is the console's.
fn fill_cause(why: &str) -> Cause {
    if why == BAD_BASE64 {
        Cause::Program
    } else {
        Cause::Console
    }
}

/// The reason for base64 that does not decode.
const BAD_BASE64: &str = "base64 that does not decode"; // not on screen: a picture's note, which only info and debug log lines show

/// Decodes `text` into `file` through `base64`, ending the base64 too when
/// `last`; why it failed, if it did.
fn fill(
    ctx: &mut dyn Context,
    base64: &mut Base64,
    file: &mut File,
    text: &[u8],
    last: bool,
) -> Result<(), &'static str> {
    let mut sink = Fill {
        ctx,
        file,
        failed: None,
    };
    base64.feed(text, &mut sink);
    if last {
        base64.flush(&mut sink);
    }
    sink.failed.map_or(Ok(()), Err)
}

/// The keys of `text`, up to its first `:`, and what follows the `:`.
fn split_keys(text: &[u8]) -> (&[u8], Option<&[u8]>) {
    match text.iter().position(|&b| b == b':') {
        Some(at) => (
            text.get(..at).unwrap_or_default(),
            text.get(at.saturating_add(1)..),
        ),
        None => (text, None),
    }
}

/// `max-graphic-size`, bounded by the store's largest side.
fn graphic(ctx: &dyn Context) -> (u32, u32) {
    let side = u32::try_from(IMAGE_SIDE_MAX).unwrap_or(u32::MAX);
    let (w, h) = ctx.limits().graphic;
    (w.min(side), h.min(side))
}

impl Iterm2 {
    /// Drops the transfer in progress and gives its reservation back.
    fn drop_transfer(&mut self, ctx: &mut dyn Context) {
        if let Some(t) = self.transfer.take() {
            t.file.release(ctx);
        }
    }

    /// Drops everything the handler holds: the picture ready, the transfer
    /// and the request out, whose answer is then ignored.
    fn drop_all(&mut self, ctx: &mut dyn Context) {
        if let Some((_, file)) = self.ready.take() {
            file.release(ctx);
        }
        self.drop_transfer(ctx);
        if let Some((_, Some(r))) = self.pending.take() {
            ctx.unreserve(r);
        }
    }

    /// `File=KEYS:BASE64`.
    fn file(&mut self, ctx: &mut dyn Context, text: &[u8]) {
        self.drop_transfer(ctx);
        let (keys, base64) = split_keys(text);
        let Some(base64) = base64 else {
            return ctx.note(Cause::Program, "an iTerm2 File= string with no ':'"); // not on screen: a picture's note, which only info and debug log lines show
        };
        let keys = Keys::parse(keys);
        if !keys.inline {
            return ctx.note(Cause::Program, "an iTerm2 picture without inline=1"); // not on screen: a picture's note, which only info and debug log lines show
        }
        let mut file = File::default();
        match fill(ctx, &mut Base64::new(), &mut file, base64, true) {
            Ok(()) => self.ready = Some((keys, file)),
            Err(why) => {
                file.release(ctx);
                ctx.note(fill_cause(why), why);
            }
        }
    }

    /// `MultipartFile=KEYS`.
    fn multipart(&mut self, ctx: &mut dyn Context, text: &[u8]) {
        self.drop_transfer(ctx);
        let keys = Keys::parse(split_keys(text).0);
        if !keys.inline {
            return ctx.note(Cause::Program, "an iTerm2 picture without inline=1"); // not on screen: a picture's note, which only info and debug log lines show
        }
        self.transfer = Some(Transfer {
            keys,
            base64: Base64::new(),
            file: File::default(),
            parts: 0,
        });
    }

    /// `FilePart=BASE64`, or with `last` the `FileEnd` that ends the
    /// transfer.
    fn part(&mut self, ctx: &mut dyn Context, text: &[u8], last: bool) {
        let Some(t) = self.transfer.as_mut() else {
            return;
        };
        if !last {
            t.parts = t.parts.saturating_add(1);
            if t.parts > ITERM2_PARTS_MAX {
                self.drop_transfer(ctx);
                return ctx.note(Cause::Console, "an iTerm2 transfer passes ITERM2_PARTS_MAX"); // not on screen: a picture's note, which only info and debug log lines show
            }
        }
        if let Err(why) = fill(ctx, &mut t.base64, &mut t.file, text, last) {
            self.drop_transfer(ctx);
            return ctx.note(fill_cause(why), why);
        }
        if last && let Some(t) = self.transfer.take() {
            self.ready = Some((t.keys, t.file));
        }
    }

    /// The decoded picture `payload` of `size` pixels, stored under the
    /// sixel tag, with an animated GIF's frames, and placed at the cursor as
    /// `keys` size it.
    fn store(ctx: &mut dyn Context, keys: &Keys, payload: &Payload, size: (u32, u32)) {
        // max-graphic-size may have been lowered since the request
        let (max_w, max_h) = graphic(ctx);
        if size.0 > max_w || size.1 > max_h {
            return ctx.note(Cause::Console, "an iTerm2 picture past max-graphic-size"); // not on screen: a picture's note, which only info and debug log lines show
        }
        // the box its keys give is checked first, so a picture the store
        // would refuse scrolls nothing, reserves nothing and is not copied
        let cell = ctx.cell_size();
        let (dw, dh) = drawn(keys, size, cell, ctx.grid());
        let fits = |d: u64, c: u32| d <= BOX_CELLS_MAX.saturating_mul(u64::from(c));
        let (Ok(draw_width), Ok(draw_height)) = (u32::try_from(dw), u32::try_from(dh)) else {
            return ctx.note(
                Cause::Console,
                "an iTerm2 picture's box passes BOX_CELLS_MAX", // not on screen: a picture's note, which only info and debug log lines show
            );
        };
        if !fits(dw, cell.0) || !fits(dh, cell.1) {
            return ctx.note(
                Cause::Console,
                "an iTerm2 picture's box passes BOX_CELLS_MAX", // not on screen: a picture's note, which only info and debug log lines show
            );
        }
        let count = u64::from(size.0).saturating_mul(u64::from(size.1));
        let charge = count.saturating_mul(4).saturating_add(IMAGE_OVERHEAD);
        // the budget refuses before a byte of the picture is copied
        let Ok(reservation) = ctx.reserve(Protocol::SIXEL, 0, charge) else {
            return ctx.note(Cause::Console, "the budget refuses an iTerm2 picture"); // not on screen: a picture's note, which only info and debug log lines show
        };
        // and the frame allowance before a byte of the frames past the
        // first; refused, the picture is its first frame, still
        let frames = payload.frame_count();
        let ahead = (frames > 1)
            .then(|| {
                let past = u64::try_from(frames.saturating_sub(1)).unwrap_or(u64::MAX);
                let cost = layer_cost(size.0, size.1).saturating_mul(past);
                ctx.edit(|e| e.frames_ahead(cost)).and_then(Result::ok)
            })
            .flatten();
        let Some(mut copied) = copy(payload, ahead.is_some()) else {
            ctx.unreserve(reservation);
            if let Some(r) = ahead {
                ctx.unreserve(r);
            }
            return ctx.note(
                Cause::Console,
                "an iTerm2 picture's reply file does not read whole", // not on screen: a picture's note, which only info and debug log lines show
            );
        };
        let (pixels, opaque) = copied.remove(0);
        let read = u64::try_from(frames)
            .unwrap_or(u64::MAX)
            .saturating_mul(count);
        ctx.add_work(read);
        let image = NewImage {
            protocol: Protocol::SIXEL,
            width: size.0,
            height: size.1,
            pixels,
            id: 0,
            number: 0,
            transient: false,
            opaque: Some(opaque),
        };
        let Ok(key) = ctx.add_image(image, Some(reservation)) else {
            if let Some(r) = ahead {
                ctx.unreserve(r);
            }
            return ctx.note(Cause::Console, "the store refuses an iTerm2 picture"); // not on screen: a picture's note, which only info and debug log lines show
        };
        if let (Some(ahead), Payload::Frames { delays, loops, .. }) = (ahead, payload) {
            animate(ctx, key, size, ahead, copied, delays, *loops);
        }
        let tall = usize::try_from(dh.div_ceil(u64::from(cell.1.max(1)))).unwrap_or(usize::MAX);
        if !place_scrolling(ctx, key, Some((draw_width, draw_height)), tall, false) {
            ctx.note(
                Cause::Console,
                "the store refuses an iTerm2 picture's place", // not on screen: a picture's note, which only info and debug log lines show
            );
        }
    }
}

/// The one copy of `payload`'s pixels into memory the console holds: every
/// frame of an animated GIF when the frame allowance granted the frames
/// past the first (`frames_granted`), and its first frame alone when it did
/// not, so nothing the allowance refused is copied; the picture of any
/// other payload. `None` when the pixels do not read whole.
fn copy(payload: &Payload, frames_granted: bool) -> Option<Vec<(Vec<u32>, bool)>> {
    let copied = match payload {
        Payload::Frames { .. } => {
            let keep = if frames_granted {
                payload.frame_count()
            } else {
                1
            };
            payload.copy_frames(keep)
        }
        _ => payload.copy_into(Vec::new()).map(|one| vec![one]),
    };
    copied.filter(|c| !c.is_empty())
}

/// The gap a GIF frame's delay of `delay` hundredths of a second gives, in
/// milliseconds: 10 for each hundredth, and 100 for a delay of 0 or 1, as
/// web browsers show such frames (ADR-1103, D2).
fn gap(delay: u16) -> i32 {
    if delay <= 1 {
        100
    } else {
        i32::from(delay).saturating_mul(10)
    }
}

/// Kitty's loops, `v`, for a GIF's loop count: no extension plays the
/// frames once, a count of 0 loops forever, and a count of L plays them
/// L + 1 times in all, L being the repeats after the first (ADR-1103, D2).
fn loops(count: Option<u16>) -> u32 {
    match count {
        None => 2,
        Some(0) => 1,
        Some(l) => u32::from(l).saturating_add(2),
    }
}

/// Stores an animated GIF's `frames` past its first, already copied, on
/// image `key` of `size` pixels, each as a whole frame under its share of
/// `ahead`, with the gaps its `delays` give and the loops its loop count
/// gives, running from its first frame. A frame the store refuses leaves
/// the picture its first frame, still.
fn animate(
    ctx: &mut dyn Context,
    key: ImageKey,
    size: (u32, u32),
    ahead: Reservation,
    frames: Vec<(Vec<u32>, bool)>,
    delays: &[u16],
    count: Option<u16>,
) {
    let each = layer_cost(size.0, size.1);
    let n = frames.len();
    let Some(reservations) = ctx.edit(|e| e.split_frames(ahead, key, each, n)).flatten() else {
        return ctx.note(
            Cause::Console,
            "the frame allowance refuses an iTerm2 picture's frames", // not on screen: a picture's note, which only info and debug log lines show
        );
    };
    let mut reservations = reservations.into_iter();
    for ((pixels, opaque), delay) in frames.into_iter().zip(delays.iter().skip(1)) {
        let Some(r) = reservations.next() else {
            break;
        };
        let new = NewFrame {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
            pixels,
            opaque,
            replace: true,
            base: 0,
            background: 0,
            edit: 0,
            gap: gap(*delay),
        };
        if !matches!(ctx.edit(|e| e.add_frame(new, r)), Some(Ok(_))) {
            for r in reservations {
                ctx.unreserve(r);
            }
            ctx.edit(|e| e.delete_frames(key));
            return ctx.note(
                Cause::Console,
                "the store refuses an iTerm2 picture's frame", // not on screen: a picture's note, which only info and debug log lines show
            );
        }
    }
    let control = Control {
        current: 0,
        run: 3,
        loops: loops(count),
        frame: 1,
        gap: gap(delays.first().copied().unwrap_or(0)),
    };
    if !matches!(
        ctx.edit(|e| e.control_animation(key, control)),
        Some(Ok(()))
    ) {
        ctx.note(
            Cause::Console,
            "the store refuses an iTerm2 picture's animation", // not on screen: a picture's note, which only info and debug log lines show
        );
    }
}

impl Handler for Iterm2 {
    fn start(&mut self, ctx: &mut dyn Context, _: Intro<'_>) {
        if let Some((_, file)) = self.ready.take() {
            file.release(ctx);
        }
    }

    fn feed(&mut self, ctx: &mut dyn Context, data: Chunk<'_>) {
        ctx.add_work(chunk_work(data));
        let Chunk::Bytes(text) = data else {
            return;
        };
        if let Some(rest) = text.strip_prefix(b"File=") {
            self.file(ctx, rest);
        } else if let Some(rest) = text.strip_prefix(b"MultipartFile=") {
            self.multipart(ctx, rest);
        } else if let Some(rest) = text.strip_prefix(b"FilePart=") {
            self.part(ctx, rest, false);
        } else if text == b"FileEnd" {
            self.part(ctx, &[], true);
        }
    }

    fn finish(&mut self, ctx: &mut dyn Context) {
        let Some((keys, file)) = self.ready.take() else {
            return;
        };
        if !ctx.helper() {
            file.release(ctx);
            return ctx.note(Cause::Console, "no image helper decodes an iTerm2 picture"); // not on screen: a picture's note, which only info and debug log lines show
        }
        let File {
            data, reservation, ..
        } = file;
        let request = Request {
            medium: Medium::Direct(data),
            offset: 0,
            max: 0,
            min: 0,
            inflate: false,
            png: false,
            exact: false,
            discard: false,
            any_image: true,
            // every frame of an animated GIF, within what the frame
            // allowance could hold for them
            frames: (ctx.store().frame_limit() > 0).then(|| FrameLimits {
                max_frames: u32::try_from(FRAMES_MAX).unwrap_or(u32::MAX),
                max_frame_bytes: ctx.store().frame_room(),
            }),
            pixels: None,
            largest: graphic(ctx),
            largest_bytes: ctx.store().limit().saturating_sub(IMAGE_OVERHEAD),
            fit: None,
        };
        self.pending = Some((keys, reservation));
        ctx.request(request);
    }

    fn cancel(&mut self, ctx: &mut dyn Context) {
        self.drop_all(ctx);
    }

    fn decoded(&mut self, ctx: &mut dyn Context, reply: Reply) {
        let Some((keys, held)) = self.pending.take() else {
            return;
        };
        if let Some(r) = held {
            ctx.unreserve(r);
        }
        match reply {
            Reply::Ok(payload) => match payload.size() {
                Some(size) => Self::store(ctx, &keys, &payload, size),
                None => ctx.note(Cause::Console, "an iTerm2 picture answered with no picture"), // not on screen: a picture's note, which only info and debug log lines show
            },
            Reply::Unreadable | Reply::TooShort | Reply::Corrupt => ctx.note(
                Cause::Program,
                "the image helper cannot decode an iTerm2 picture's file", // not on screen: a picture's note, which only info and debug log lines show
            ),
            Reply::TooLarge => ctx.note(
                Cause::Console,
                "the image helper finds an iTerm2 picture past its bounds", // not on screen: a picture's note, which only info and debug log lines show
            ),
            Reply::OverBudget => ctx.note(Cause::Console, "the budget refuses an iTerm2 picture"), // not on screen: a picture's note, which only info and debug log lines show
            Reply::Failed => ctx.note(
                Cause::Console,
                "the image helper fails on an iTerm2 picture", // not on screen: a picture's note, which only info and debug log lines show
            ),
        }
    }

    fn reset(&mut self, ctx: &mut dyn Context) {
        self.drop_all(ctx);
    }

    fn clone_box(&self) -> Box<dyn Handler> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }

    fn same(&self, other: &dyn Handler) -> bool {
        other.as_any().downcast_ref::<Self>() == Some(self)
    }
}
