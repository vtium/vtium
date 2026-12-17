//! What vtium-session-protocol says: why a reader refused a message, a
//! row, a placement or a memory file, with the name of the field it
//! refused, and the errors of the socket and of the screen file's writer.
//! vtium's compositor logs a refusal from a session process, and a session
//! process logs a refusal from the compositor.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.

use std::fmt;

/// A refused message whose size, `n` bytes, is not the size of its kind.
pub fn wrong_size(f: &mut fmt::Formatter<'_>, n: impl fmt::Display) -> fmt::Result {
    write!(f, "invalid message size ({n} bytes) for this message type")
}

/// A refused message that the socket cut short.
pub const CUT_SHORT: &str = "the socket cut the message short";

/// A refused message whose kind, `k`, is not one vtium knows.
pub fn unknown_kind(f: &mut fmt::Formatter<'_>, k: impl fmt::Display) -> fmt::Result {
    write!(f, "the message's kind {k} is not one vtium knows")
}

/// A refused message, row or file whose field `name` is out of range.
/// `name` is one of the field names below.
pub fn out_of_range(f: &mut fmt::Formatter<'_>, name: impl fmt::Display) -> fmt::Result {
    write!(f, "the {name} is out of range")
}

/// A refused message with bytes set past its fields.
pub const PADDING: &str = "the message has bytes set past its fields";

/// A refused message that came with `n` descriptors, the wrong number for
/// its kind.
pub fn wrong_descriptors(f: &mut fmt::Formatter<'_>, n: impl fmt::Display) -> fmt::Result {
    write!(f, "the message came with {n} descriptors, the wrong number")
}

/// A refused memory file that lacks the seals its kind needs.
pub const UNSEALED: &str = "the memory file lacks its seals";

/// A refused memory file that holds `n` bytes, not the bytes its message
/// names.
pub fn wrong_file_size(f: &mut fmt::Formatter<'_>, n: impl fmt::Display) -> fmt::Result {
    write!(
        f,
        "the memory file size ({n} bytes) does not match the size specified in the message"
    )
}

/// A memory file that could not be read, with the kind of the error,
/// `kind`.
pub fn unreadable(f: &mut fmt::Formatter<'_>, kind: impl fmt::Display) -> fmt::Result {
    write!(f, "the memory file could not be read: {kind}")
}

/// A session process's error when the descriptor it was given is not a
/// sequenced-packet Unix socket.
pub const NOT_COMPOSITOR_SOCKET: &str = "the descriptor is not a socket from vtium's compositor";

/// A sender's error when a message's kind and the descriptor that goes with
/// it disagree.
pub const DESCRIPTOR_MISMATCH: &str =
    "a message goes with a descriptor exactly when it carries one";

/// A reader's error when a message's descriptors do not fit the room for
/// them.
pub const NO_DESCRIPTOR_ROOM: &str = "no room for the descriptor";

/// A sender's error when the socket took only part of a message.
pub const PART_SENT: &str = "the socket took part of a message";

/// The screen file's writer's error when a row does not fit the slots left
/// or the layout's columns.
pub const ROW_UNFIT: &str = "the row does not fit the screen file";

/// The screen file's writer's error when a frame's span of records is
/// longer than a 32-bit count.
pub const SPAN_TOO_LONG: &str = "the span is too long";

/// A screen file's writer's error when a frame has more moves of rows
/// than the table holds.
pub const TOO_MANY_MOVES: &str = "the frame contains more row moves than the table can store";

/// The field "picture budget" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const PICTURE_BUDGET: &str = "picture budget";

/// The field "cell width" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const CELL_WIDTH: &str = "cell width";

/// The field "cell height" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const CELL_HEIGHT: &str = "cell height";

/// The field "picture width" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const PICTURE_WIDTH: &str = "picture width";

/// The field "picture height" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const PICTURE_HEIGHT: &str = "picture height";

/// The field "picture column" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const PICTURE_COLUMN: &str = "picture column";

/// The field "picture row" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const PICTURE_ROW: &str = "picture row";

/// The field "picture columns" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const PICTURE_COLUMNS: &str = "picture columns";

/// The field "picture rows" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const PICTURE_ROWS: &str = "picture rows";

/// The field "prompt row" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const PROMPT_ROW: &str = "prompt row";

/// The field "picture size" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const PICTURE_SIZE: &str = "picture size";

/// The field "underline color" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const UNDERLINE_COLOR: &str = "underline color";

/// The field "cursor row" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const CURSOR_ROW: &str = "cursor row";

/// The field "cursor column" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const CURSOR_COLUMN: &str = "cursor column";

/// The field "cursor visible" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const CURSOR_VISIBLE: &str = "cursor visible";

/// The field "cursor shape" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const CURSOR_SHAPE: &str = "cursor shape";

/// The field "cursor blink" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const CURSOR_BLINK: &str = "cursor blink";

/// The field "cursor color" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const CURSOR_COLOR: &str = "cursor color";

/// The field "cursor direction" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const CURSOR_DIRECTION: &str = "cursor direction";

/// The field "key event" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const KEY_EVENT: &str = "key event";

/// The field "unshifted keysym" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const UNSHIFTED_KEYSYM: &str = "unshifted keysym";

/// The field "shifted keysym" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const SHIFTED_KEYSYM: &str = "shifted keysym";

/// The field "base key" of a message, a row or a memory file, which the log
/// line of a refused one names.
pub const BASE_KEY: &str = "base key";

/// The field "ascii keysym" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const ASCII_KEYSYM: &str = "ascii keysym";

/// The field "key text" of a message, a row or a memory file, which the log
/// line of a refused one names.
pub const KEY_TEXT: &str = "key text";

/// The field "pointer action" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const POINTER_ACTION: &str = "pointer action";

/// The field "pointer column" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const POINTER_COLUMN: &str = "pointer column";

/// The field "pointer row" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const POINTER_ROW: &str = "pointer row";

/// The field "pointer x" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const POINTER_X: &str = "pointer x";

/// The field "pointer y" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const POINTER_Y: &str = "pointer y";

/// The field "selection column" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const SELECTION_COLUMN: &str = "selection column";

/// The field "selection row" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const SELECTION_ROW: &str = "selection row";

/// The field "selection cell" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const SELECTION_CELL: &str = "selection cell";

/// The field "hovered cell" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const HOVERED_CELL: &str = "hovered cell";

/// The field "hovered column" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const HOVERED_COLUMN: &str = "hovered column";

/// The field "hovered row" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const HOVERED_ROW: &str = "hovered row";

/// The field "blank timeout" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const BLANK_TIMEOUT: &str = "blank timeout";

/// The field "blank minutes" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const BLANK_MINUTES: &str = "blank minutes";

/// The field "blank wake" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const BLANK_WAKE: &str = "blank wake";

/// The field "text kind" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const TEXT_KIND: &str = "text kind";

/// The field "copy id" of a message, a row or a memory file, which the log
/// line of a refused one names.
pub const COPY_ID: &str = "copy id";

/// The field "font trial" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const FONT_TRIAL: &str = "font trial";

/// The field "trial size" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const TRIAL_SIZE: &str = "trial size";

/// The field "trial outcome" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const TRIAL_OUTCOME: &str = "trial outcome";

/// The field "look name bytes" of a message, a row or a memory file,
/// which the log line of a refused one names.
pub const LOOK_NAME_BYTES: &str = "look name bytes";

/// The field "copy target" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const COPY_TARGET: &str = "copy target";

/// The field "link number" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const LINK_NUMBER: &str = "link number";

/// The field "pointer shape" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const POINTER_SHAPE: &str = "pointer shape";

/// The field "mouse tracking" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const MOUSE_TRACKING: &str = "mouse tracking";

/// The field "display request" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const DISPLAY_REQUEST: &str = "display request";

/// The field "request answered" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const REQUEST_ANSWERED: &str = "request answered";

/// The field "hint step" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const HINT_STEP: &str = "hint step";

/// The field "typed letters" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const TYPED_LETTERS: &str = "typed letters";

/// The field "first row" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const FIRST_ROW: &str = "first row";

/// The field "end row" of a message, a row or a memory file, which the log
/// line of a refused one names.
pub const END_ROW: &str = "end row";

/// The field "reverse video" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const REVERSE_VIDEO: &str = "reverse video";

/// The field "palette changed" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const PALETTE_CHANGED: &str = "palette changed";

/// The field "hovered link" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const HOVERED_LINK: &str = "hovered link";

/// The field "captures shift" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const CAPTURES_SHIFT: &str = "captures shift";

/// The field "alternate screen" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const ALTERNATE_SCREEN: &str = "alternate screen";

/// The field "answered keys" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const ANSWERED_KEYS: &str = "answered keys";

/// The field "rows above" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const ROWS_ABOVE: &str = "rows above";

/// The field "rows above changed" of a message, a row or a memory file,
/// which the log line of a refused one names.
pub const ROWS_ABOVE_CHANGED: &str = "rows above changed";

/// The field "placements above" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const PLACEMENTS_ABOVE: &str = "placements above";

/// The field "link hints" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const LINK_HINTS: &str = "link hints";

/// The field "row bytes" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const ROW_BYTES: &str = "row bytes";

/// The field "rows above's bytes" of a message, a row or a memory file,
/// which the log line of a refused one names.
pub const ROWS_ABOVES_BYTES: &str = "rows above's bytes";

/// The field "cursor blink interval" of a message, a row or a memory file,
/// which the log line of a refused one names.
pub const CURSOR_BLINK_INTERVAL: &str = "cursor blink interval";

/// The field "smooth scroll" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const SMOOTH_SCROLL: &str = "smooth scroll";

/// The field "frame end" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const FRAME_END: &str = "frame end";

/// The field "rows changed in place" of a message, a row or a memory file,
/// which the log line of a refused one names.
pub const ROWS_IN_PLACE: &str = "rows changed in place";

/// The field "move's top row" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const MOVE_TOP: &str = "move's top row";

/// The field "move's bottom row" of a message, a row or a memory file,
/// which the log line of a refused one names.
pub const MOVE_BOTTOM: &str = "move's bottom row";

/// The field "move's rows" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const MOVE_ROWS: &str = "move's rows";

/// The field "move's direction" of a message, a row or a memory file,
/// which the log line of a refused one names.
pub const MOVE_UP: &str = "move's direction";

/// The field "move of the screen" of a message, a row or a memory file,
/// which the log line of a refused one names.
pub const MOVE_OF_THE_SCREEN: &str = "move of the screen";

/// The field "text bytes" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const TEXT_BYTES: &str = "text bytes";

/// The field "paste bytes" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const PASTE_BYTES: &str = "paste bytes";

/// The field "view scroll" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const VIEW_SCROLL: &str = "view scroll";

/// The field "settings bytes" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const SETTINGS_BYTES: &str = "settings bytes";

/// The field "hold replies" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const HOLD_REPLIES: &str = "hold replies";

/// The field "font name bytes" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const FONT_NAME_BYTES: &str = "font name bytes";

/// The field "image helper started" of a message, a row or a memory file,
/// which the log line of a refused one names.
pub const IMAGE_HELPER_STARTED: &str = "image helper started";

/// The field "image helper files" of a message, a row or a memory file,
/// which the log line of a refused one names.
pub const IMAGE_HELPER_FILES: &str = "image helper files";

/// The field "prompt up" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const PROMPT_UP: &str = "prompt up";

/// The field "wheel lines" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const WHEEL_LINES: &str = "wheel lines";

/// The field "note bytes" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const NOTE_BYTES: &str = "note bytes";

/// The field "display width" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const DISPLAY_WIDTH: &str = "display width";

/// The field "display height" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const DISPLAY_HEIGHT: &str = "display height";

/// The field "sized run" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const SIZED_RUN: &str = "sized run";

/// The field "row's cells" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const ROWS_CELLS: &str = "row's cells";

/// The field "row's styles" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const ROWS_STYLES: &str = "row's styles";

/// The field "row's links" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const ROWS_LINKS: &str = "row's links";

/// The field "line size" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const LINE_SIZE: &str = "line size";

/// The field "row's arena" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const ROWS_ARENA: &str = "row's arena";

/// The field "selection start" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const SELECTION_START: &str = "selection start";

/// The field "selection end" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const SELECTION_END: &str = "selection end";

/// The field "row's runs" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const ROWS_RUNS: &str = "row's runs";

/// The field "row's order" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const ROWS_ORDER: &str = "row's order";

/// The field "order's flags" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const ORDERS_FLAGS: &str = "order's flags";

/// The field "order's paragraph" of a message, a row or a memory file,
/// which the log line of a refused one names.
pub const ORDERS_PARAGRAPH: &str = "order's paragraph";

/// The field "row's fill" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const ROWS_FILL: &str = "row's fill";

/// The field "cell's run mark" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const CELLS_RUN_MARK: &str = "cell's run mark";

/// The field "wide cell" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const WIDE_CELL: &str = "wide cell";

/// The field "cell's style" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const CELLS_STYLE: &str = "cell's style";

/// The field "cell's link" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const CELLS_LINK: &str = "cell's link";

/// The field "placement row" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const PLACEMENT_ROW: &str = "placement row";

/// The field "placement column" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const PLACEMENT_COLUMN: &str = "placement column";

/// The field "placement columns" of a message, a row or a memory file,
/// which the log line of a refused one names.
pub const PLACEMENT_COLUMNS: &str = "placement columns";

/// The field "placement rows" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const PLACEMENT_ROWS: &str = "placement rows";

/// The field "drawn size" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const DRAWN_SIZE: &str = "drawn size";

/// The field "hint's link" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const HINTS_LINK: &str = "hint's link";

/// The field "hint's column" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const HINTS_COLUMN: &str = "hint's column";

/// The field "hint's row" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const HINTS_ROW: &str = "hint's row";

/// The field "hint shown" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const HINT_SHOWN: &str = "hint shown";

/// The field "hint's label" of a message, a row or a memory file, which the
/// log line of a refused one names.
pub const HINTS_LABEL: &str = "hint's label";

/// The field "scrollback cap" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const SCROLLBACK_CAP: &str = "scrollback cap";

/// The field "scrollback lines" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const SCROLLBACK_LINES: &str = "scrollback lines";

/// The field "scrollback bytes" of a message, a row or a memory file, which
/// the log line of a refused one names.
pub const SCROLLBACK_BYTES: &str = "scrollback bytes";

/// The field "scrollback bytes set" of a message, a row or a memory file,
/// which the log line of a refused one names.
pub const SCROLLBACK_BYTES_SET: &str = "scrollback bytes set";
