//! What the image helper says: the reason it gives the console for a
//! request it could not serve, which goes back in its reply, and the
//! errors of its socket, its worker and its sandbox, which end it or its
//! worker and reach the console's log.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.

use std::fmt;

/// The error of a send to the worker with more descriptors than one packet
/// carries.
pub const TOO_MANY_DESCRIPTORS: &str = "too many descriptors for one packet";

/// The error of a send on the worker's channel that the socket took only
/// part of.
pub const SENT_IN_PART: &str = "a packet sent in part";

/// Why the worker's channel broke: its socket failed with `e`.
pub fn socket_failed(e: impl fmt::Display) -> String {
    format!("the socket failed: {e}")
}

/// Why the worker's channel broke: a packet too long, or with too many
/// descriptors.
pub const PACKET_TOO_LONG: &str = "a packet too long or with too many descriptors";

/// Why the worker's channel broke: a packet with a control message other
/// than descriptors.
pub const STRANGE_CONTROL_MESSAGE: &str = "a packet with a control message other than descriptors";

/// The reason for a refused picture whose width or height is 0.
pub const NO_PIXELS: &str = "a picture with no pixels";

/// The reason for a refused picture of `width` by `height` pixels, past
/// max-graphic-size.
pub fn past_max_graphic_size(width: impl fmt::Display, height: impl fmt::Display) -> String {
    format!("{width}×{height} exceeds max-graphic-size")
}

/// The reason for a refused picture of `width` by `height` pixels, whose
/// pixels pass the budget.
pub fn past_budget(width: impl fmt::Display, height: impl fmt::Display) -> String {
    format!("{width}×{height} exceeds the size limit")
}

/// The reason for a request whose `len` bytes could not be allocated.
pub fn cannot_allocate(len: impl fmt::Display) -> String {
    format!("cannot allocate {len} bytes")
}

/// The reason for a file that is no format the image helper decodes.
pub const NOT_AN_IMAGE: &str = "not a PNG, JPEG or GIF file";

/// The reason for a PNG whose decoding needs more memory than the budget.
pub const PNG_WORK_PAST_BUDGET: &str = "the PNG decoder's work passes the budget";

/// The reason for a PNG the decoder refuses, with the decoder's words in
/// `e`.
pub fn corrupt_png(e: impl fmt::Display) -> String {
    format!("corrupt PNG: {e}")
}

/// The reason for a PNG whose frame is not the size of its picture.
pub const PNG_FRAME_OTHER_SIZE: &str = "PNG frame dimensions do not match";

/// The reason for a palette PNG that the decoder did not expand into
/// colors.
pub const PNG_PALETTE_NOT_EXPANDED: &str = "a palette PNG not expanded";

/// The reason for a PNG whose palette is shorter than its indices need.
pub const PNG_PALETTE_CUT_SHORT: &str = "a PNG palette cut short";

/// The reason for a JPEG the decoder refuses, with the decoder's error in
/// `e`.
pub fn corrupt_jpeg(e: impl fmt::Debug) -> String {
    format!("corrupt JPEG: {e:?}")
}

/// The reason for a JPEG whose header gives no size.
pub const JPEG_NO_SIZE: &str = "a JPEG with no size";

/// The reason for a JPEG of no pixels.
pub const JPEG_NO_PIXELS: &str = "a JPEG of no pixels";

/// The reason a worker answers when a decoder crate panicked on the
/// file, with where in the decoder's source it panicked, `at`, and the
/// panic's message, `what`.
pub fn decoder_panicked_at(at: impl fmt::Display, what: &str) -> String {
    format!("a file the decoder failed on at {at}: {what}")
}

/// The reason a worker answers when a decoder crate panicked on the
/// file at a place the panic does not give, with the panic's message,
/// `what`.
pub fn decoder_panicked(what: &str) -> String {
    format!("a file the decoder failed on: {what}")
}

/// The reason for a JPEG whose first component has a smaller horizontal
/// sampling factor than another component, which the JPEG decoder lays
/// out wrongly.
pub const JPEG_FIRST_COMPONENT_NARROWER: &str = "a JPEG whose first component is sampled less finely across than another, which the decoder cannot lay out";

/// The reason for a JPEG whose frame header the decoder read but the
/// helper's check of its sampling did not find, so the helper cannot tell
/// whether the decoder would lay it out wrongly.
pub const JPEG_FRAME_HEADER_NOT_FOUND: &str =
    "a JPEG whose frame header the image helper could not find to check its sampling";

/// The reason for a GIF the decoder refuses, with the decoder's words in
/// `e`.
pub fn corrupt_gif(e: impl fmt::Display) -> String {
    format!("corrupt GIF: {e}")
}

/// The reason for a GIF with no frame.
pub const GIF_NO_FRAME: &str = "a GIF with no frame";

/// Why a GIF shows only its first frame: a later frame does not decode, as
/// `e` says.
pub fn later_frame_fails(e: impl fmt::Display) -> String {
    format!("failed to decode a frame after the first: {e}")
}

/// Why a GIF shows only its first frame: a frame's rectangle lies past the
/// picture.
pub const GIF_FRAME_PAST_BYTES: &str = "a GIF frame's rectangle past the picture's bytes";

/// Why a GIF shows only its first frame: the frames' rectangles pass the
/// bytes they may take.
pub const FRAMES_PAST_BYTES: &str = "the frames' rectangles pass the bytes they may take";

/// Why a GIF shows only its first frame: it has more than `max` frames.
pub fn too_many_frames(max: impl fmt::Display) -> String {
    format!("more than {max} frames")
}

/// Why a GIF shows only its first frame: its frames pass the frame
/// allowance.
pub const FRAMES_PAST_ALLOWANCE: &str = "the frames pass the frame allowance";

/// The reason for a GIF whose frame could not be allocated.
pub const CANNOT_ALLOCATE_FRAME: &str = "cannot allocate a frame";

/// The reason for a GIF whose saved canvas could not be allocated.
pub const CANNOT_ALLOCATE_CANVAS: &str = "cannot allocate a saved canvas";

/// The reason for a file the helper cannot reach at `path`, with the
/// system's error `e`.
pub fn cannot_reach(path: impl fmt::Display, e: impl fmt::Display) -> String {
    format!("cannot reach {path}: {e}")
}

/// The reason for a named file at `path` that is not a regular file.
pub fn not_regular(path: impl fmt::Display) -> String {
    format!("{path} is not a regular file")
}

/// The reason for a named file at `path` on a kernel pseudo-filesystem,
/// such as /proc.
pub fn pseudo_filesystem(path: impl fmt::Display) -> String {
    format!("{path} is on a kernel pseudo-filesystem")
}

/// The reason for a file at `path` the helper cannot open, with the
/// system's error `e`.
pub fn cannot_open(path: impl fmt::Display, e: impl fmt::Display) -> String {
    format!("cannot open {path}: {e}")
}

/// The reason for a file at `path` whose opened file is not the one the
/// helper checked.
pub fn not_file_checked(path: impl fmt::Display) -> String {
    format!("the file opened for {path} is not the file checked")
}

/// The reason for a path the helper cannot resolve, with the system's error
/// `e`.
pub fn cannot_resolve(e: impl fmt::Display) -> String {
    format!("cannot resolve the path: {e}")
}

/// The reason for a file whose resolved path, `path`, is in a place the
/// helper refuses.
pub fn refused_location(path: impl fmt::Display) -> String {
    format!("refused location {path}")
}

/// The reason for a temporary file at `path` that is not in a temporary
/// folder.
pub fn not_temporary(path: impl fmt::Display) -> String {
    format!("not a temporary file: {path}")
}

/// The reason for a shared-memory name the helper refuses.
pub const REFUSED_SHM_NAME: &str = "refused shared-memory name";

/// The reason for a shared-memory folder the helper cannot open, `dir`,
/// with the system's error `e`.
pub fn cannot_open_shm(dir: impl fmt::Display, e: impl fmt::Display) -> String {
    format!("cannot open {dir}: {e}")
}

/// The reason for a removal whose resolved path, `path`, has no file name.
pub fn no_file_name(path: impl fmt::Display) -> String {
    format!("no file name in {path}")
}

/// The reason for a removal whose folder, `path`, the helper cannot open
/// without following a symlink.
pub fn cannot_open_no_symlinks(path: impl fmt::Display, e: impl fmt::Display) -> String {
    format!("cannot open {path} without symlinks: {e}")
}

/// The reason for a removal of a file at `path` that has gone, with the
/// system's error `e`.
pub fn gone(path: impl fmt::Display, e: impl fmt::Display) -> String {
    format!("{path} is gone: {e}")
}

/// The reason for a removal of a file at `path` that is no longer the file
/// the helper read.
pub fn no_longer_read(path: impl fmt::Display) -> String {
    format!("{path} is no longer the file read")
}

/// The reason for a removal of a file at `path` that belongs to `uid`, not
/// to the helper's account, `owner`.
pub fn not_owner(
    path: impl fmt::Display,
    uid: impl fmt::Display,
    owner: impl fmt::Display,
) -> String {
    format!("{path} belongs to uid {uid}, not the image helper's {owner}")
}

/// The reason for a file at `path` the helper cannot remove, with the
/// system's error `e`.
pub fn cannot_remove(path: impl fmt::Display, e: impl fmt::Display) -> String {
    format!("cannot remove {path}: {e}")
}

/// The error of a fork that gave a process id below 1.
pub const FORK_NO_PID: &str = "fork returned a pid below 1";

/// The reason for zlib data whose `size` bytes to inflate into could not be
/// allocated.
pub fn cannot_allocate_inflate(size: impl fmt::Display) -> String {
    format!("cannot allocate {size} bytes to inflate into")
}

/// The reason for zlib data whose limit, `limit` bytes, the helper's memory
/// cannot hold.
pub fn inflate_limit(limit: impl fmt::Display) -> String {
    format!("{limit} bytes to inflate")
}

/// The reason for zlib data that ends before its stream does.
pub const TRUNCATED_ZLIB: &str = "truncated zlib data";

/// The reason for zlib data the inflater refuses.
pub const CORRUPT_ZLIB: &str = "corrupt zlib data";

/// The reason for zlib data that inflates to `total` bytes, fewer than the
/// `min` the picture needs.
pub fn inflates_short(total: impl fmt::Display, min: impl fmt::Display) -> String {
    format!("zlib data inflates to {total} bytes, {min} needed")
}

/// The reason for zlib data that inflates past the `n` bytes the picture
/// needs.
pub fn inflates_past(n: impl fmt::Display) -> String {
    format!("decompressed zlib data exceeds {n} bytes")
}

/// The reason for zlib data that inflates past the budget.
pub const INFLATES_PAST_BUDGET: &str = "decompressed zlib data exceeds the size limit";

/// The reason for a request of inline bytes that came with none.
pub const NO_INLINE_BYTES: &str = "no inline bytes";

/// The outcome of a discard that removed the temporary file at `path`.
pub fn discarded(path: impl fmt::Display) -> String {
    format!("discarded {path}")
}

/// The outcome of a discard that removed nothing, as `why` says.
pub fn not_removed(why: impl fmt::Display) -> String {
    format!("not removed: {why}")
}

/// The outcome of a discard of a file at `path` that is not a temporary
/// file, so the helper kept it.
pub fn not_removed_not_temporary(path: impl fmt::Display) -> String {
    format!("not removed, not a temporary file: {path}")
}

/// The outcome of a discard of shared memory, which removes nothing.
pub const DISCARD_SHM: &str = "a discard of shared memory removes nothing";

/// The reason for inline bytes the helper cannot read from their memory
/// file.
pub const CANNOT_READ_INLINE: &str = "cannot read the inline bytes";

/// The reason for a request that came with no reply file.
pub const NO_REPLY_FILE: &str = "no reply file";

/// The reason for a stream whose frame is not the size of its stream.
pub const FRAME_OTHER_SIZE: &str = "frame dimensions do not match the stream dimensions";

/// The reason for a reply the helper cannot write into its reply file, with
/// the system's error `e`.
pub fn cannot_write_reply(e: impl fmt::Display) -> String {
    format!("cannot write the reply: {e}")
}

/// The reason for raw pixels with fewer bytes than the picture needs.
pub const FEWER_BYTES: &str = "insufficient pixel data for the image";

/// The reason for a picture the helper cannot fit to the screen.
pub const CANNOT_FIT: &str = "the picture cannot be fitted to the screen";

/// The reason for a request whose frames would go to a pooled reply file.
pub const FRAMES_POOLED: &str = "frames for a pooled reply file";

/// The reason for a frame that does not fit its reply file.
pub const FRAME_PAST_FILE: &str = "frame extends beyond the end of the file";

/// The reason for a named file whose `offset` lies at or past its end,
/// `size` bytes.
pub fn offset_past_end(offset: impl fmt::Display, size: impl fmt::Display) -> String {
    format!("offset {offset} is at or beyond the end of the file ({size} bytes)")
}

/// The reason for a named file with `avail` bytes to read, fewer than the
/// `min` the request needs.
pub fn too_few_bytes(avail: impl fmt::Display, min: impl fmt::Display) -> String {
    format!("{avail} bytes to read, {min} needed")
}

/// The reason for a named file whose `avail` bytes to read pass the budget.
pub fn bytes_past_budget(avail: impl fmt::Display) -> String {
    format!("read size of {avail} bytes exceeds the limit")
}

/// The reason for a named file larger than the helper's memory can address.
pub const PAST_MEMORY: &str = "past memory";

/// The reason for a named file that ended before the bytes the helper read
/// for.
pub const SHORT_READ_END: &str = "a short read: the end of the file";

/// The reason for a named file whose read stopped short, with the system's
/// error `e`.
pub fn short_read(e: impl fmt::Display) -> String {
    format!("a short read: {e}")
}

/// The error of a write into a reply file that took no bytes.
pub const NO_SPACE: &str = "no space";

/// The worker's error when it cannot enter its landlock domain, with the
/// error `e`. It ends the worker.
pub fn no_landlock(e: impl fmt::Display) -> String {
    format!("the worker cannot enter its landlock domain: {e}")
}

/// The image helper's error when it cannot build a seccomp rule, with the
/// error `e`. It ends the helper.
pub fn cannot_build_rule(e: impl fmt::Display) -> String {
    format!("cannot build a seccomp rule: {e}")
}

/// The image helper's error when it cannot build its seccomp filter, with
/// the error `e`. It ends the helper.
pub fn cannot_build_filter(e: impl fmt::Display) -> String {
    format!("cannot build the seccomp filter: {e}")
}

/// The image helper's error when it cannot install its seccomp filter, with
/// the error `e`. It ends the helper.
pub fn cannot_install_filter(e: impl fmt::Display) -> String {
    format!("cannot install the seccomp filter: {e}")
}

/// Why a stream ends: its worker was killed by a signal.
pub const WORKER_KILLED: &str = "the stream worker was killed by a signal";

/// The error of a pooled reply file the helper cannot grow.
pub const NO_POOL_SPACE: &str = "no space for the pool";

/// The image helper's error when it cannot make a reply file, with the
/// error `e`.
pub fn no_reply_file(e: impl fmt::Display) -> String {
    format!("no reply file: {e}")
}

/// The reason for a request that names a pooled reply file the helper does
/// not hold.
pub const NO_POOLED_FILE: &str = "no pooled file";

/// What a reply's reason gains when the helper could not remove the shared
/// memory it read, as `why` says.
pub fn shm_not_removed(why: impl fmt::Display) -> String {
    format!("shared memory not removed: {why}")
}

/// The image helper's error when it cannot make a worker's channel, with
/// the error `e`.
pub fn cannot_make_channel(e: impl fmt::Display) -> String {
    format!("cannot make the worker's channel: {e}")
}

/// The image helper's error when it cannot send a worker its request, with
/// the error `e`.
pub fn cannot_send_request(e: impl fmt::Display) -> String {
    format!("cannot send the worker its request: {e}")
}

/// The image helper's error when its worker gave no outcome, with the
/// channel's error `e`.
pub fn no_outcome(e: impl fmt::Debug) -> String {
    format!("the worker gave no outcome: {e:?}")
}

/// The image helper's error when its worker's outcome does not decode.
pub const MALFORMED_OUTCOME: &str = "a malformed outcome";

/// The image helper's error when it cannot fork a worker, with the error
/// `e`.
pub fn cannot_fork(e: impl fmt::Display) -> String {
    format!("cannot fork a worker: {e}")
}
