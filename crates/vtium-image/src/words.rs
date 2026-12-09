//! What vtium-image says that a person reads: why the console or the image
//! helper refuses a packet on the socket between them, which the log line
//! of the refusal shows. A picture's notes show only in info and debug log
//! lines, and kitty's replies to a program are kitty's own words, so both
//! stay beside the code that sends them.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const HELLO_UNKNOWN_SECCOMP_REASON: &str = "a hello with an unknown seccomp reason";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const HELLO_UNKNOWN_LANDLOCK_REASON: &str = "a hello with an unknown landlock reason";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const PACKET_SHORTER_THAN_FIXED_FIELDS: &str = "a packet shorter than its fixed fields";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const PACKET_ANOTHER_KIND: &str = "a packet of another kind";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const PACKET_WHOSE_LENGTH_FIELD_LENGTH: &str = "a packet whose length field is not its length";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const PACKET_ANOTHER_VERSION: &str = "a packet of another version";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const HELLO_WRONG_LENGTH: &str = "a hello of the wrong length";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const HELLO_UNKNOWN_SECCOMP_STATE: &str = "a hello with an unknown seccomp state";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const HELLO_WHOSE_SECCOMP_FILTER_BOTH_FORCE: &str =
    "a hello whose seccomp filter is both in force and missing, or neither";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const HELLO_WHOSE_LANDLOCK_VERSION_LANDLOCK_REASON: &str =
    "a hello whose landlock version and landlock reason contradict each other";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const HELLO_GIVES_SETTING_REASON_ONE_PART: &str =
    "a hello that gives the setting as the reason for one part of its sandbox only";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const DESCRIPTION_WHOSE_COMPRESSION_REQUEST: &str =
    "a description whose compression is not the request's";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REQUEST_UNKNOWN_FLAG: &str = "a request with an unknown flag";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REQUEST_WHOSE_LENGTH_FIELDS_NAME: &str =
    "a request whose length is not its fields and its name";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const NAMED_MEDIUM_NO_NAME_NAME_TOO: &str = "a named medium with no name or a name too long";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REQUEST_UNKNOWN_MEDIUM_NAME_INLINE_BYTES: &str =
    "a request with an unknown medium or a name for inline bytes";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REQUEST_NO_FIT_BUT_FITTING: &str = "a request with no fit but a fitting";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REQUEST_UNKNOWN_FIT: &str = "a request with an unknown fit";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REQUEST_UNKNOWN_POSITION: &str = "a request with an unknown position";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REQUEST_SCALE_OUTSIDE_1_100: &str = "a request with a scale outside 1 to 100";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REQUEST_RESERVED_BYTE_SET: &str = "a request with a reserved byte set";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const FRAME_BOUNDS_WITHOUT_FRAMES_FLAG: &str = "frame bounds without the frames flag";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REQUEST_WHOSE_MAX_FRAMES_OUT_BOUNDS: &str = "a request whose max_frames is out of bounds";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REQUEST_UNKNOWN_PIXEL_LAYOUT: &str = "a request with an unknown pixel layout";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REQUEST_UNKNOWN_ALPHA: &str = "a request with an unknown alpha";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const LOGIN_PICTURE_FIT_BESIDE_ANYTHING_BUT: &str =
    "a login picture's fit beside anything but one inline picture";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const DISCARD_ANYTHING_BUT_NAME: &str = "a discard with anything but its name";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const DECODE_PIXEL_DESCRIPTION: &str = "a decode with a pixel description";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const ANY_IMAGE_ANYTHING_BUT_INLINE_BYTES: &str = "any image from anything but inline bytes";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const RAW_PIXELS_WITHOUT_DESCRIPTION: &str = "raw pixels without a description";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const DESCRIPTION_WHOSE_BYTES_THOSE_PICTURE_NEEDS: &str =
    "a description whose bytes are not those the picture needs";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const INLINE_RAW_PIXELS_WITHOUT_ZLIB: &str = "inline raw pixels without zlib";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const EXACT_WITHOUT_INFLATE: &str = "exact without inflate";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const FRAMES_FLAG_WITHOUT_ANY_IMAGE_FLAG: &str = "the frames flag without the any-image flag";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REQUEST_NEEDS_MORE_BYTES_THAN_BUDGET: &str =
    "a request that needs more bytes than its budget";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REPLY_MORE_FRAMES_THAN_MAY_COUNT: &str = "a reply with more frames than it may count";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REPLY_WHOSE_LENGTH_FIELDS_DELAYS: &str =
    "a reply whose length is not its fields, its delays and its reason";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REPLY_UNKNOWN_LOOP_FLAG: &str = "a reply with an unknown loop flag";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REPLY_RESERVED_BYTE_SET: &str = "a reply with a reserved byte set";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REPLY_UNKNOWN_STATUS: &str = "a reply with an unknown status";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REPLY_UNKNOWN_POOLED_FLAG: &str = "a reply with an unknown pooled flag";

/// Why the console or the image helper refuses a packet on the socket
/// between them. The log line of the refusal shows it.
pub const REPLY_UNKNOWN_ENDS_FLAG: &str =
    "a reply with an unknown flag for whether the image helper ends";
