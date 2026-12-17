use std::os::fd::{AsFd, OwnedFd};

use rustix::fs::{MemfdFlags, SealFlags};

use super::*;
use crate::words;

// --- messages ---------------------------------------------------------

fn frame() -> Frame {
    Frame {
        first: 2,
        end: 5,
        cursor: Cursor {
            row: 3,
            col: 7,
            visible: true,
            shape: CursorShape::Bar,
            blink: true,
            color: Some(Rgb { r: 1, g: 2, b: 3 }),
            rtl: true,
        },
        reverse: true,
        palette: true,
        placements: 2,
        hovered: Some(9),
        pointer: PointerShape::NsResize,
        tracking: MouseTracking::Any,
        captures_shift: true,
        alternate: true,
        answered: u64::MAX,
        above: 3,
        above_first: 1,
        above_end: 3,
        above_placements: 2,
        hints: 2,
        bytes: 1000,
        above_bytes: 500,
        cursor_blink_ms: Some(u16::MAX),
        smooth_scroll: true,
        moves: MOVES_MAX,
        ended: true,
    }
}

fn key() -> Key {
    Key {
        event: KeyEvent::Repeat,
        keysym: 0x61,
        unshifted: 0x61,
        shifted: 0x41,
        base: Some('a'),
        ascii: 0x61,
        text: Some('é'),
        mods: 0xff,
    }
}

fn pointer() -> Pointer {
    Pointer {
        action: PointerAction::Press,
        button: PointerButton::Right,
        col: 4,
        row: 5,
        x: 40,
        y: 90,
        mods: 4,
    }
}

fn from_session_all() -> Vec<FromSession> {
    vec![
        FromSession::Screen {
            layout: Layout {
                cols: COLUMNS_MAX,
                rows: ROWS_MAX,
            },
        },
        FromSession::Frame(frame()),
        FromSession::Frame(Frame::default()),
        FromSession::Picture {
            id: 7,
            width: 640,
            height: 480,
        },
        FromSession::PictureGone { id: u32::MAX },
        FromSession::Bell,
        FromSession::Text {
            kind: TextKind::Clipboard,
            bytes: CLIPBOARD_BYTES_MAX,
        },
        FromSession::Text {
            kind: TextKind::Font(None),
            bytes: 0,
        },
        FromSession::Text {
            kind: TextKind::Copied(3),
            bytes: COPY_BYTES_MAX,
        },
        FromSession::Resize {
            cols: Extent::Keep,
            rows: Extent::Cells(50),
        },
        FromSession::Blank(Blank {
            timeout: Some(Some(BLANK_MINUTES_MAX)),
            wake: true,
        }),
        FromSession::Blank(Blank {
            timeout: Some(None),
            wake: false,
        }),
        FromSession::Blank(Blank {
            timeout: None,
            wake: true,
        }),
        FromSession::Text {
            kind: TextKind::Font(Some(FontTrial::Start {
                points: Some(TRIAL_POINTS_MAX),
            })),
            bytes: FONT_NAME_BYTES_MAX,
        },
        FromSession::Text {
            kind: TextKind::Font(Some(FontTrial::Start { points: None })),
            bytes: 1,
        },
        FromSession::Text {
            kind: TextKind::Font(Some(FontTrial::Keep)),
            bytes: 1,
        },
        FromSession::Text {
            kind: TextKind::Font(Some(FontTrial::Back)),
            bytes: 1,
        },
        FromSession::Resize {
            cols: Extent::Cells(COLUMNS_MAX),
            rows: Extent::Display,
        },
        FromSession::Display(DisplayRequest::Background),
        FromSession::Display(DisplayRequest::Foreground),
        FromSession::ImageHelper,
        FromSession::Text {
            kind: TextKind::Look,
            bytes: LOOK_BYTES_MAX,
        },
    ]
}

fn settings() -> Settings {
    Settings {
        scrollback_cap: 100_000,
        scrollback_lines: 1000,
        scrollback_bytes: 5 << 20,
        scrollback_bytes_set: true,
        backspace_delete: true,
        blink: true,
        blink_text: BlinkText::Full,
        font_ops: true,
        window_ops: false,
        display_ops: true,
        text_direction: TextDirection::Auto,
        cluster_width: ClusterWidth::Single,
        sync_timeout_ms: 200,
        graphic_width: 10_000,
        graphic_height: 9_000,
        registers: 1024,
        private_registers: true,
        smooth_scroll: true,
        palette: palette(),
        term: "xterm-vtium".into(),
    }
}

fn offer() -> Offer {
    Offer {
        limit: IMAGE_BUDGET_MAX,
        sixel: true,
        kitty: false,
        cell_width: CELL_MAX,
        cell_height: 1,
    }
}

fn login_picture() -> LoginPicture {
    LoginPicture {
        width: 640,
        height: 480,
        opaque: true,
        col: 2,
        row: 1,
        cols: 20,
        rows: 10,
        prompt_row: Some(11),
    }
}

fn to_session_all() -> Vec<ToSession> {
    vec![
        ToSession::Size(Grid {
            cols: 80,
            rows: 24,
            cell_width: CELL_MAX,
            cell_height: 1,
        }),
        ToSession::Key(key()),
        ToSession::Pointer(pointer()),
        ToSession::Paste {
            bytes: PASTE_BYTES_MAX,
        },
        ToSession::Focus(true),
        ToSession::Shown(false),
        ToSession::ScrollView {
            lines: -(VIEW_SCROLL_MAX as i32),
        },
        ToSession::Copy {
            id: 1,
            what: CopyWhat::Selection,
        },
        ToSession::Copy {
            id: 2,
            what: CopyWhat::Link(u16::MAX),
        },
        ToSession::Pty,
        ToSession::Settings {
            bytes: Settings::BYTES_MAX as u32,
            recolor: Recolor::Now,
        },
        ToSession::Settings {
            bytes: Settings::FIXED_BYTES as u32,
            recolor: Recolor::Later,
        },
        ToSession::Drawn { owed: true },
        ToSession::Reach { above: ROWS_MAX },
        ToSession::Hints(HintStep::Start),
        ToSession::Hints(HintStep::Show(Letters::new("abcdefgh").unwrap())),
        ToSession::Hints(HintStep::Show(Letters::new("").unwrap())),
        ToSession::Hints(HintStep::End),
        ToSession::HoldReplies(true),
        ToSession::HoldReplies(false),
        ToSession::Answered(Asked::Font),
        ToSession::Answered(Asked::Grid),
        ToSession::Answered(Asked::Display),
        ToSession::FontName {
            bytes: FONT_NAME_BYTES_MAX,
        },
        ToSession::FontName { bytes: 0 },
        ToSession::Trial {
            bytes: 7,
            points: Some(TRIAL_POINTS_MAX),
        },
        ToSession::Trial {
            bytes: 7,
            points: None,
        },
        ToSession::Trial {
            bytes: 0,
            points: None,
        },
        ToSession::Offer(offer()),
        ToSession::ImageHelper {
            started: true,
            files: true,
        },
        ToSession::ImageHelper {
            started: true,
            files: false,
        },
        ToSession::ImageHelper {
            started: false,
            files: false,
        },
        ToSession::LoginPicture(login_picture()),
        ToSession::LoginPicture(LoginPicture {
            prompt_row: None,
            ..login_picture()
        }),
        ToSession::Reset,
        ToSession::Prompt { up: true },
        ToSession::Prompt { up: false },
        ToSession::Select(Select::Start(COLUMNS_MAX - 1, ROWS_MAX - 1)),
        ToSession::Select(Select::To(1, 2)),
        ToSession::Select(Select::Word(3, 4)),
        ToSession::Select(Select::Line(5, 6)),
        ToSession::Select(Select::Output(7, 8)),
        ToSession::Select(Select::Clear),
        ToSession::Hover(Hover {
            at: Some((COLUMNS_MAX - 1, ROWS_MAX - 1)),
            ctrl: true,
        }),
        ToSession::Hover(Hover {
            at: None,
            ctrl: false,
        }),
        ToSession::Wheel {
            lines: VIEW_SCROLL_MAX as i32,
        },
        ToSession::Wheel { lines: -3 },
        ToSession::Note {
            bytes: NOTE_BYTES_MAX,
        },
        ToSession::Note { bytes: 0 },
        ToSession::DisplaySize {
            width: u32::from(COLUMNS_MAX) * CELL_MAX,
            height: u32::from(ROWS_MAX) * CELL_MAX,
        },
        // every button of a report, motion with none held among them
        ToSession::Pointer(Pointer {
            action: PointerAction::Motion,
            button: PointerButton::None,
            ..pointer()
        }),
        ToSession::Pointer(Pointer {
            button: PointerButton::Left,
            ..pointer()
        }),
        ToSession::Pointer(Pointer {
            action: PointerAction::Release,
            button: PointerButton::Middle,
            ..pointer()
        }),
        ToSession::Pointer(Pointer {
            button: PointerButton::WheelUp,
            ..pointer()
        }),
        ToSession::Pointer(Pointer {
            button: PointerButton::WheelDown,
            ..pointer()
        }),
        ToSession::Outcome {
            outcome: TrialOutcome::Running,
            bytes: LOOK_NAME_BYTES_MAX,
        },
        ToSession::Outcome {
            outcome: TrialOutcome::Busy,
            bytes: 0,
        },
    ]
}

#[test]
fn every_message_reads_back_as_written() {
    for m in from_session_all() {
        assert_eq!(FromSession::decode(&m.encode()), Ok(m), "{m:?}");
        assert!(matches!(
            ToSession::decode(&m.encode()),
            Err(Refusal::Kind(_))
        ));
    }
    for m in to_session_all() {
        assert_eq!(ToSession::decode(&m.encode()), Ok(m), "{m:?}");
        assert!(matches!(
            FromSession::decode(&m.encode()),
            Err(Refusal::Kind(_))
        ));
    }
}

#[test]
fn a_message_of_another_size_or_kind_is_refused() {
    let bytes = FromSession::Bell.encode();
    assert_eq!(
        FromSession::decode(&bytes[..SIZE - 1]),
        Err(Refusal::Size(SIZE - 1))
    );
    let mut long = bytes.to_vec();
    long.push(0);
    assert_eq!(FromSession::decode(&long), Err(Refusal::Size(SIZE + 1)));
    assert_eq!(FromSession::decode(&[0; SIZE]), Err(Refusal::Kind(0)));
    assert_eq!(
        FromSession::decode(&patch(bytes, 0, &[99, 0])),
        Err(Refusal::Kind(99))
    );
    assert_eq!(
        FromSession::decode(&patch(bytes, 2, &[1])),
        Err(Refusal::Padding)
    );
    assert_eq!(
        FromSession::decode(&patch(bytes, SIZE - 1, &[1])),
        Err(Refusal::Padding)
    );
    let gone = FromSession::PictureGone { id: 1 }.encode();
    assert_eq!(
        FromSession::decode(&patch(gone, 8, &[1])),
        Err(Refusal::Padding)
    );
}

fn patch(mut bytes: [u8; SIZE], at: usize, with: &[u8]) -> [u8; SIZE] {
    bytes[at..at + with.len()].copy_from_slice(with);
    bytes
}

/// Each field set to its last allowed value reads, and set one past it
/// is refused with the field's name.
fn bound<T: std::fmt::Debug>(
    decode: impl Fn(&[u8]) -> Result<T, Refusal>,
    bytes: [u8; SIZE],
    at: usize,
    last: &[u8],
    past: &[u8],
    field: &str,
) {
    let ok = decode(&patch(bytes, at, last));
    assert!(ok.is_ok(), "{field} at its bound: {ok:?}");
    match decode(&patch(bytes, at, past)) {
        Err(Refusal::Field(f)) => assert_eq!(f, field),
        other => panic!("{field} past its bound: {other:?}"),
    }
}

#[test]
fn every_field_a_session_process_sends_is_bounded() {
    let d = FromSession::decode;
    let le16 = |v: u16| v.to_le_bytes();
    let le32 = |v: u32| v.to_le_bytes();

    let screen = FromSession::Screen {
        layout: Layout { cols: 1, rows: 1 },
    }
    .encode();
    bound(
        d,
        screen,
        4,
        &le16(COLUMNS_MAX),
        &le16(COLUMNS_MAX + 1),
        "columns",
    );
    bound(d, screen, 4, &le16(1), &le16(0), "columns");
    bound(d, screen, 6, &le16(ROWS_MAX), &le16(ROWS_MAX + 1), "rows");
    bound(d, screen, 6, &le16(1), &le16(0), "rows");

    let f = FromSession::Frame(Frame::default()).encode();
    bound(d, f, 4, &le16(0), &le16(ROWS_MAX + 1), words::FIRST_ROW);
    let from_two = patch(f, 4, &le16(2));
    bound(d, from_two, 6, &le16(ROWS_MAX), &le16(1), words::END_ROW);
    bound(
        d,
        f,
        6,
        &le16(ROWS_MAX),
        &le16(ROWS_MAX + 1),
        words::END_ROW,
    );
    bound(
        d,
        f,
        8,
        &le16(ROWS_MAX - 1),
        &le16(ROWS_MAX),
        words::CURSOR_ROW,
    );
    bound(
        d,
        f,
        10,
        &le16(COLUMNS_MAX - 1),
        &le16(COLUMNS_MAX),
        words::CURSOR_COLUMN,
    );
    bound(d, f, 12, &[1], &[2], words::CURSOR_VISIBLE);
    bound(d, f, 13, &[3], &[4], words::CURSOR_SHAPE);
    bound(d, f, 13, &[1], &[0], words::CURSOR_SHAPE);
    bound(d, f, 14, &[1], &[2], words::CURSOR_BLINK);
    bound(d, f, 15, &[1], &[2], words::CURSOR_COLOR);
    bound(d, f, 16, &[0, 0, 0], &[0, 0, 1], words::CURSOR_COLOR);
    bound(d, f, 19, &[1], &[2], words::CURSOR_DIRECTION);
    bound(d, f, 20, &[1], &[2], words::REVERSE_VIDEO);
    bound(d, f, 21, &[1], &[2], words::PALETTE_CHANGED);
    // one frame places up to 4096 pictures, vtium-image's own bound
    bound(d, f, 22, &le16(4096), &le16(4097), "placements");
    bound(d, f, 24, &[1], &[2], words::HOVERED_LINK);
    bound(d, f, 25, &le16(0), &le16(1), words::HOVERED_LINK);
    // the ten shapes of OSC 22, and the four modes of mouse tracking
    bound(d, f, 27, &[9], &[10], words::POINTER_SHAPE);
    bound(d, f, 28, &[4], &[5], words::MOUSE_TRACKING);
    bound(d, f, 29, &[1], &[2], words::CAPTURES_SHIFT);
    bound(d, f, 30, &[1], &[2], words::ALTERNATE_SCREEN);
    // the answered keys take any count, which the compositor checks
    // against the keys it sent
    let all_keys = patch(f, 31, &u64::MAX.to_le_bytes());
    assert!(FromSession::decode(&all_keys).is_ok());
    bound(
        d,
        f,
        39,
        &le16(ABOVE_MAX),
        &le16(ABOVE_MAX + 1),
        words::ROWS_ABOVE,
    );
    // the changed rows above lie inside the rows above, in order
    let three = patch(patch(f, 39, &le16(3)), 41, &le16(2));
    bound(d, three, 43, &le16(3), &le16(4), words::ROWS_ABOVE_CHANGED);
    bound(d, three, 43, &le16(2), &le16(1), words::ROWS_ABOVE_CHANGED);
    let to_three = patch(three, 43, &le16(3));
    bound(
        d,
        to_three,
        41,
        &le16(3),
        &le16(4),
        words::ROWS_ABOVE_CHANGED,
    );
    bound(
        d,
        f,
        45,
        &le16(PLACEMENTS_MAX),
        &le16(PLACEMENTS_MAX + 1),
        words::PLACEMENTS_ABOVE,
    );
    bound(
        d,
        f,
        47,
        &le16(HINTS_MAX),
        &le16(HINTS_MAX + 1),
        words::LINK_HINTS,
    );
    // each span's bytes lie within as many slots of the widest screen as
    // the span has rows: none for an empty span
    let slot = u32::try_from(Row::slot_bytes(COLUMNS_MAX)).unwrap();
    bound(d, f, 49, &le32(0), &le32(1), words::ROW_BYTES);
    let two_rows = patch(f, 6, &le16(2));
    bound(
        d,
        two_rows,
        49,
        &le32(2 * slot),
        &le32(2 * slot + 1),
        words::ROW_BYTES,
    );
    let all_rows = patch(f, 6, &le16(ROWS_MAX));
    let most = u32::from(ROWS_MAX) * slot;
    bound(
        d,
        all_rows,
        49,
        &le32(most),
        &le32(most + 1),
        words::ROW_BYTES,
    );
    bound(d, f, 53, &le32(0), &le32(1), words::ROWS_ABOVES_BYTES);
    // a program sets the cursor's blink interval from 50 ms to 65535 ms,
    // as the Linux console takes it, and 0 says it set none
    bound(
        d,
        f,
        57,
        &le16(u16::MAX),
        &le16(1),
        words::CURSOR_BLINK_INTERVAL,
    );
    bound(
        d,
        f,
        57,
        &le16(CURSOR_BLINK_MS_MIN),
        &le16(49),
        words::CURSOR_BLINK_INTERVAL,
    );
    assert!(matches!(
        d(&patch(f, 57, &le16(0))),
        Ok(FromSession::Frame(Frame {
            cursor_blink_ms: None,
            ..
        }))
    ));
    // DECSCLM's state, a switch
    bound(d, f, 59, &[1], &[2], words::SMOOTH_SCROLL);
    assert!(matches!(
        d(&patch(f, 59, &[0])),
        Ok(FromSession::Frame(Frame {
            smooth_scroll: false,
            ..
        }))
    ));
    // the table of moves holds at most 64, as vtium-term's record keeps
    bound(d, f, 60, &[MOVES_MAX], &[MOVES_MAX + 1], "moves");
    // the end of a synchronized update, a switch
    bound(d, f, 61, &[1], &[2], words::FRAME_END);
    assert!(matches!(
        d(&patch(f, 61, &[0])),
        Ok(FromSession::Frame(Frame { ended: false, .. }))
    ));
    bound(
        d,
        to_three,
        53,
        &le32(slot),
        &le32(slot + 1),
        words::ROWS_ABOVES_BYTES,
    );
    let all_above = patch(patch(f, 39, &le16(ABOVE_MAX)), 43, &le16(ABOVE_MAX));
    let most = u32::from(ABOVE_MAX) * slot;
    bound(
        d,
        all_above,
        53,
        &le32(most),
        &le32(most + 1),
        words::ROWS_ABOVES_BYTES,
    );

    let p = FromSession::Picture {
        id: 1,
        width: 1,
        height: 1,
    }
    .encode();
    bound(d, p, 4, &le32(1), &le32(0), "picture");
    bound(
        d,
        p,
        8,
        &le32(PICTURE_SIDE_MAX),
        &le32(PICTURE_SIDE_MAX + 1),
        words::PICTURE_WIDTH,
    );
    bound(d, p, 8, &le32(1), &le32(0), words::PICTURE_WIDTH);
    bound(
        d,
        p,
        12,
        &le32(PICTURE_SIDE_MAX),
        &le32(PICTURE_SIDE_MAX + 1),
        words::PICTURE_HEIGHT,
    );
    // 16384 × 8192 pixels are exactly 512 MiB; one more row passes it
    let wide = patch(p, 8, &le32(16384));
    bound(d, wide, 12, &le32(8192), &le32(8193), words::PICTURE_SIZE);
    // a picture at the default max-graphic-size, 10000 × 10000, crosses
    let default_max = patch(patch(p, 8, &le32(10_000)), 12, &le32(10_000));
    assert!(FromSession::decode(&default_max).is_ok());

    let gone = FromSession::PictureGone { id: 1 }.encode();
    bound(d, gone, 4, &le32(1), &le32(0), "picture");

    let t = FromSession::Text {
        kind: TextKind::Clipboard,
        bytes: 0,
    }
    .encode();
    bound(d, t, 4, &[3, 1], &[5, 1], words::TEXT_KIND);
    bound(d, t, 4, &[4], &[5], words::TEXT_KIND);
    let look = patch(t, 4, &[4]);
    bound(d, look, 5, &le32(0), &le32(1), words::COPY_ID);
    bound(d, t, 4, &[1], &[0], words::TEXT_KIND);
    bound(d, t, 5, &le32(0), &le32(1), words::COPY_ID);
    let copied = patch(t, 4, &[3, 1, 0, 0, 0]);
    bound(d, copied, 5, &le32(1), &le32(0), words::COPY_ID);
    // a copy's text holds up to 16 MiB
    for (tag, max) in [
        (1, CLIPBOARD_BYTES_MAX),
        (2, FONT_NAME_BYTES_MAX),
        (3, 16 << 20),
        (4, LOOK_BYTES_MAX),
    ] {
        let kind = patch(copied, 4, &[tag]);
        let kind = if tag == 3 {
            kind
        } else {
            patch(kind, 5, &le32(0))
        };
        bound(d, kind, 13, &le32(max), &le32(max + 1), words::TEXT_BYTES);
    }
    // only a font request names a trial, and only a start names a size
    bound(d, t, 9, &[0], &[1], words::FONT_TRIAL);
    bound(d, copied, 9, &[0], &[1], words::FONT_TRIAL);
    let font = patch(t, 4, &[2]);
    bound(d, font, 9, &[3], &[4], words::FONT_TRIAL);
    bound(d, font, 10, &[0], &[1], words::TRIAL_SIZE);
    let keep = patch(font, 9, &[2]);
    bound(d, keep, 10, &[0], &[1], words::TRIAL_SIZE);
    let start = patch(font, 9, &[1]);
    bound(d, start, 10, &[1], &[2], words::TRIAL_SIZE);
    bound(d, start, 11, &le16(0), &le16(1), words::TRIAL_SIZE);
    let sized = patch(start, 10, &[1]);
    bound(
        d,
        sized,
        11,
        &le16(TRIAL_POINTS_MAX as u16),
        &le16(TRIAL_POINTS_MAX as u16 + 1),
        words::TRIAL_SIZE,
    );

    let rz = FromSession::Resize {
        cols: Extent::Cells(1),
        rows: Extent::Cells(1),
    }
    .encode();
    bound(
        d,
        rz,
        5,
        &le16(COLUMNS_MAX),
        &le16(COLUMNS_MAX + 1),
        "columns",
    );
    bound(d, rz, 5, &le16(1), &le16(0), "columns");
    bound(d, rz, 8, &le16(ROWS_MAX), &le16(ROWS_MAX + 1), "rows");
    bound(d, rz, 8, &le16(1), &le16(0), "rows");
    bound(d, rz, 4, &[2], &[3], "columns");
    bound(d, rz, 7, &[2], &[3], "rows");
    // a side kept or of the display's length names no cells
    let kept = FromSession::Resize {
        cols: Extent::Keep,
        rows: Extent::Display,
    }
    .encode();
    bound(d, kept, 5, &le16(0), &le16(1), "columns");
    bound(d, kept, 8, &le16(0), &le16(1), "rows");

    let disp = FromSession::Display(DisplayRequest::Background).encode();
    bound(d, disp, 4, &[2], &[3], words::DISPLAY_REQUEST);
    bound(d, disp, 4, &[1], &[0], words::DISPLAY_REQUEST);

    let b = FromSession::Blank(Blank {
        timeout: Some(Some(0)),
        wake: false,
    })
    .encode();
    bound(
        d,
        b,
        5,
        &[BLANK_MINUTES_MAX],
        &[BLANK_MINUTES_MAX + 1],
        words::BLANK_TIMEOUT,
    );
    bound(d, b, 4, &[2], &[3], words::BLANK_TIMEOUT);
    let none = patch(b, 4, &[0]);
    bound(d, none, 5, &[0], &[1], words::BLANK_TIMEOUT);
    bound(d, b, 6, &[1], &[2], words::BLANK_WAKE);
}

#[test]
fn every_field_the_compositor_sends_is_bounded() {
    let d = ToSession::decode;
    let le16 = |v: u16| v.to_le_bytes();
    let le32 = |v: u32| v.to_le_bytes();

    let s = ToSession::Size(Grid {
        cols: 1,
        rows: 1,
        cell_width: 1,
        cell_height: 1,
    })
    .encode();
    bound(
        d,
        s,
        4,
        &le16(COLUMNS_MAX),
        &le16(COLUMNS_MAX + 1),
        "columns",
    );
    bound(d, s, 4, &le16(1), &le16(0), "columns");
    bound(d, s, 6, &le16(ROWS_MAX), &le16(0), "rows");
    bound(
        d,
        s,
        8,
        &le32(CELL_MAX),
        &le32(CELL_MAX + 1),
        words::CELL_WIDTH,
    );
    bound(d, s, 12, &le32(1), &le32(0), words::CELL_HEIGHT);

    let k = ToSession::Key(key()).encode();
    bound(d, k, 4, &[3], &[4], words::KEY_EVENT);
    bound(d, k, 4, &[1], &[0], words::KEY_EVENT);
    bound(d, k, 17, &le32(0x10_ffff), &le32(0xd800), words::BASE_KEY);
    bound(d, k, 25, &le32(0), &le32(0x11_0000), words::KEY_TEXT);

    let p = ToSession::Pointer(pointer()).encode();
    bound(d, p, 4, &[3], &[4], words::POINTER_ACTION);
    // none, three buttons and the wheel's two steps, as vtium-term names
    // them
    bound(d, p, 5, &[5], &[6], "button");
    bound(
        d,
        p,
        6,
        &le16(COLUMNS_MAX - 1),
        &le16(COLUMNS_MAX),
        words::POINTER_COLUMN,
    );
    bound(
        d,
        p,
        8,
        &le16(ROWS_MAX - 1),
        &le16(ROWS_MAX),
        words::POINTER_ROW,
    );
    let wide = u32::from(COLUMNS_MAX) * CELL_MAX;
    bound(d, p, 10, &le32(wide - 1), &le32(wide), words::POINTER_X);
    let tall = u32::from(ROWS_MAX) * CELL_MAX;
    bound(d, p, 14, &le32(tall - 1), &le32(tall), words::POINTER_Y);

    let paste = ToSession::Paste { bytes: 0 }.encode();
    // a paste holds up to 16 MiB
    bound(
        d,
        paste,
        4,
        &le32(16 << 20),
        &le32((16 << 20) + 1),
        words::PASTE_BYTES,
    );

    let focus = ToSession::Focus(false).encode();
    bound(d, focus, 4, &[1], &[2], "focus");
    let shown = ToSession::Shown(false).encode();
    bound(d, shown, 4, &[1], &[2], "shown");

    let v = ToSession::ScrollView { lines: 0 }.encode();
    let max = VIEW_SCROLL_MAX as i32;
    bound(
        d,
        v,
        4,
        &max.to_le_bytes(),
        &(max + 1).to_le_bytes(),
        words::VIEW_SCROLL,
    );
    bound(
        d,
        v,
        4,
        &(-max).to_le_bytes(),
        &(-max - 1).to_le_bytes(),
        words::VIEW_SCROLL,
    );
    bound(
        d,
        v,
        4,
        &(-max).to_le_bytes(),
        &i32::MIN.to_le_bytes(),
        words::VIEW_SCROLL,
    );

    let c = ToSession::Copy {
        id: 1,
        what: CopyWhat::Selection,
    }
    .encode();
    bound(d, c, 4, &le32(1), &le32(0), words::COPY_ID);
    bound(d, c, 8, &[2], &[3], words::COPY_TARGET);
    bound(d, c, 9, &le16(0), &le16(1), words::LINK_NUMBER);

    // the settings record takes its fixed bytes and at most 4095 of TERM
    let st = ToSession::Settings {
        bytes: Settings::FIXED_BYTES as u32,
        recolor: Recolor::Now,
    }
    .encode();
    let (fixed, most) = (Settings::FIXED_BYTES as u32, Settings::BYTES_MAX as u32);
    assert_eq!(most, fixed + 4095);
    bound(
        d,
        st,
        4,
        &le32(fixed),
        &le32(fixed - 1),
        words::SETTINGS_BYTES,
    );
    bound(
        d,
        st,
        4,
        &le32(most),
        &le32(most + 1),
        words::SETTINGS_BYTES,
    );
    bound(d, st, 8, &[2], &[3], "recolor");
    bound(d, st, 8, &[1], &[0], "recolor");

    let drawn = ToSession::Drawn { owed: false }.encode();
    bound(d, drawn, 4, &[1], &[2], "owed");

    let reach = ToSession::Reach { above: 0 }.encode();
    bound(
        d,
        reach,
        4,
        &le16(ROWS_MAX),
        &le16(ROWS_MAX + 1),
        words::ROWS_ABOVE,
    );

    let start = ToSession::Hints(HintStep::Start).encode();
    bound(d, start, 4, &[3], &[4], words::HINT_STEP);
    bound(d, start, 4, &[1], &[0], words::HINT_STEP);
    // a start and an end carry no letters
    bound(d, start, 5, &[0], &[1], words::TYPED_LETTERS);
    let end = ToSession::Hints(HintStep::End).encode();
    bound(d, end, 5, &[0], &[1], words::TYPED_LETTERS);
    for step in [start, end] {
        assert_eq!(
            ToSession::decode(&patch(step, 5, &[1, b'a'])),
            Err(Refusal::Field(words::TYPED_LETTERS))
        );
    }
    let show = ToSession::Hints(HintStep::Show(Letters::new("ab").unwrap())).encode();
    // up to 8 letters, each a lowercase letter
    let eight = patch(show, 8, b"cdefgh");
    bound(d, eight, 5, &[8], &[9], words::TYPED_LETTERS);
    bound(d, show, 6, b"z", b"A", words::TYPED_LETTERS);
    bound(d, show, 7, b"b", &[0], words::TYPED_LETTERS);
    assert_eq!(
        ToSession::decode(&patch(show, 8, b"c")),
        Err(Refusal::Padding),
        "a letter past the count"
    );

    let hold = ToSession::HoldReplies(false).encode();
    bound(d, hold, 4, &[1], &[2], words::HOLD_REPLIES);

    let ans = ToSession::Answered(Asked::Font).encode();
    bound(d, ans, 4, &[3], &[4], words::REQUEST_ANSWERED);
    bound(d, ans, 4, &[1], &[0], words::REQUEST_ANSWERED);

    let name = ToSession::FontName { bytes: 0 }.encode();
    bound(
        d,
        name,
        4,
        &le32(FONT_NAME_BYTES_MAX),
        &le32(FONT_NAME_BYTES_MAX + 1),
        words::FONT_NAME_BYTES,
    );

    let trial = ToSession::Trial {
        bytes: 1,
        points: None,
    }
    .encode();
    bound(
        d,
        trial,
        4,
        &le32(FONT_NAME_BYTES_MAX),
        &le32(FONT_NAME_BYTES_MAX + 1),
        words::FONT_NAME_BYTES,
    );
    bound(d, trial, 8, &[1], &[2], words::TRIAL_SIZE);
    bound(d, trial, 9, &le16(0), &le16(1), words::TRIAL_SIZE);
    let sized = patch(trial, 8, &[1]);
    bound(
        d,
        sized,
        9,
        &le16(TRIAL_POINTS_MAX as u16),
        &le16(TRIAL_POINTS_MAX as u16 + 1),
        words::TRIAL_SIZE,
    );
    // no trial runs, so it has no size
    let none = patch(trial, 4, &le32(0));
    bound(d, none, 8, &[0], &[1], words::TRIAL_SIZE);

    let outcome = ToSession::Outcome {
        outcome: TrialOutcome::Kept,
        bytes: 0,
    }
    .encode();
    bound(d, outcome, 4, &[7], &[8], words::TRIAL_OUTCOME);
    bound(d, outcome, 4, &[1], &[0], words::TRIAL_OUTCOME);
    bound(
        d,
        outcome,
        5,
        &le32(LOOK_NAME_BYTES_MAX),
        &le32(LOOK_NAME_BYTES_MAX + 1),
        words::LOOK_NAME_BYTES,
    );

    let off = ToSession::Offer(offer()).encode();
    bound(
        d,
        off,
        4,
        &IMAGE_BUDGET_MAX.to_le_bytes(),
        &(IMAGE_BUDGET_MAX + 1).to_le_bytes(),
        words::PICTURE_BUDGET,
    );
    bound(d, off, 12, &[1], &[2], "sixel");
    bound(d, off, 13, &[1], &[2], "kitty");
    bound(
        d,
        off,
        14,
        &le32(CELL_MAX),
        &le32(CELL_MAX + 1),
        words::CELL_WIDTH,
    );
    bound(d, off, 14, &le32(1), &le32(0), words::CELL_WIDTH);
    bound(
        d,
        off,
        18,
        &le32(CELL_MAX),
        &le32(CELL_MAX + 1),
        words::CELL_HEIGHT,
    );
    bound(d, off, 18, &le32(1), &le32(0), words::CELL_HEIGHT);

    let helper = ToSession::ImageHelper {
        started: true,
        files: false,
    }
    .encode();
    bound(d, helper, 4, &[1], &[2], words::IMAGE_HELPER_STARTED);
    bound(d, helper, 5, &[1], &[2], words::IMAGE_HELPER_FILES);
    // a helper that may read files is one that started
    let none = ToSession::ImageHelper {
        started: false,
        files: false,
    }
    .encode();
    bound(d, none, 5, &[0], &[1], words::IMAGE_HELPER_FILES);

    let login = ToSession::LoginPicture(login_picture()).encode();
    bound(
        d,
        login,
        4,
        &le32(PICTURE_SIDE_MAX),
        &le32(PICTURE_SIDE_MAX + 1),
        words::PICTURE_WIDTH,
    );
    bound(d, login, 4, &le32(1), &le32(0), words::PICTURE_WIDTH);
    bound(
        d,
        login,
        8,
        &le32(PICTURE_SIDE_MAX),
        &le32(PICTURE_SIDE_MAX + 1),
        words::PICTURE_HEIGHT,
    );
    bound(d, login, 8, &le32(1), &le32(0), words::PICTURE_HEIGHT);
    // 16384 × 8192 pixels are exactly 512 MiB; one more row passes it
    let wide = patch(login, 4, &le32(16384));
    bound(d, wide, 8, &le32(8192), &le32(8193), words::PICTURE_SIZE);
    bound(d, login, 12, &[1], &[2], "opaque");
    bound(
        d,
        login,
        13,
        &le16(COLUMNS_MAX - 1),
        &le16(COLUMNS_MAX),
        words::PICTURE_COLUMN,
    );
    bound(
        d,
        login,
        15,
        &le16(ROWS_MAX - 1),
        &le16(ROWS_MAX),
        words::PICTURE_ROW,
    );
    bound(
        d,
        login,
        17,
        &le16(COLUMNS_MAX),
        &le16(COLUMNS_MAX + 1),
        words::PICTURE_COLUMNS,
    );
    bound(
        d,
        login,
        19,
        &le16(ROWS_MAX),
        &le16(ROWS_MAX + 1),
        words::PICTURE_ROWS,
    );
    bound(d, login, 21, &[1], &[2], words::PROMPT_ROW);
    bound(
        d,
        login,
        22,
        &le16(ROWS_MAX - 1),
        &le16(ROWS_MAX),
        words::PROMPT_ROW,
    );
    let background = patch(login, 21, &[0, 0, 0]);
    bound(d, background, 22, &le16(0), &le16(1), words::PROMPT_ROW);

    let prompt = ToSession::Prompt { up: false }.encode();
    bound(d, prompt, 4, &[1], &[2], words::PROMPT_UP);

    let select = ToSession::Select(Select::Start(0, 0)).encode();
    bound(d, select, 4, &[6], &[7], "selection");
    bound(d, select, 4, &[1], &[0], "selection");
    bound(
        d,
        select,
        5,
        &le16(COLUMNS_MAX - 1),
        &le16(COLUMNS_MAX),
        words::SELECTION_COLUMN,
    );
    bound(
        d,
        select,
        7,
        &le16(ROWS_MAX - 1),
        &le16(ROWS_MAX),
        words::SELECTION_ROW,
    );
    // a clear names no cell
    let clear = ToSession::Select(Select::Clear).encode();
    bound(d, clear, 5, &le16(0), &le16(1), words::SELECTION_CELL);
    bound(d, clear, 7, &le16(0), &le16(1), words::SELECTION_CELL);

    let hover = ToSession::Hover(Hover {
        at: Some((0, 0)),
        ctrl: false,
    })
    .encode();
    bound(d, hover, 4, &[1], &[2], words::HOVERED_CELL);
    bound(
        d,
        hover,
        5,
        &le16(COLUMNS_MAX - 1),
        &le16(COLUMNS_MAX),
        words::HOVERED_COLUMN,
    );
    bound(
        d,
        hover,
        7,
        &le16(ROWS_MAX - 1),
        &le16(ROWS_MAX),
        words::HOVERED_ROW,
    );
    bound(d, hover, 9, &[1], &[2], "ctrl");
    // a pointer over no cell names none
    let nowhere = patch(hover, 4, &[0]);
    bound(d, nowhere, 5, &le16(0), &le16(1), words::HOVERED_CELL);
    bound(d, nowhere, 7, &le16(0), &le16(1), words::HOVERED_CELL);

    let wheel = ToSession::Wheel { lines: 0 }.encode();
    bound(
        d,
        wheel,
        4,
        &max.to_le_bytes(),
        &(max + 1).to_le_bytes(),
        words::WHEEL_LINES,
    );
    bound(
        d,
        wheel,
        4,
        &(-max).to_le_bytes(),
        &i32::MIN.to_le_bytes(),
        words::WHEEL_LINES,
    );

    let note = ToSession::Note { bytes: 0 }.encode();
    bound(
        d,
        note,
        4,
        &le32(NOTE_BYTES_MAX),
        &le32(NOTE_BYTES_MAX + 1),
        words::NOTE_BYTES,
    );

    let display = ToSession::DisplaySize {
        width: 1,
        height: 1,
    }
    .encode();
    let wide = u32::from(COLUMNS_MAX) * CELL_MAX;
    let tall = u32::from(ROWS_MAX) * CELL_MAX;
    bound(
        d,
        display,
        4,
        &le32(wide),
        &le32(wide + 1),
        words::DISPLAY_WIDTH,
    );
    bound(d, display, 4, &le32(1), &le32(0), words::DISPLAY_WIDTH);
    bound(
        d,
        display,
        8,
        &le32(tall),
        &le32(tall + 1),
        words::DISPLAY_HEIGHT,
    );
    bound(d, display, 8, &le32(1), &le32(0), words::DISPLAY_HEIGHT);
}

#[test]
fn each_message_carries_exactly_the_descriptors_its_kind_names() {
    let carries = |m: ToSession| m.carries_descriptor();
    assert!(carries(ToSession::Settings {
        bytes: Settings::FIXED_BYTES as u32,
        recolor: Recolor::Now,
    }));
    assert!(carries(ToSession::LoginPicture(login_picture())));
    assert!(carries(ToSession::ImageHelper {
        started: true,
        files: false
    }));
    assert!(!carries(ToSession::ImageHelper {
        started: false,
        files: false
    }));
    assert!(carries(ToSession::FontName { bytes: 1 }));
    assert!(!carries(ToSession::FontName { bytes: 0 }));
    assert!(carries(ToSession::Trial {
        bytes: 1,
        points: None
    }));
    assert!(!carries(ToSession::Trial {
        bytes: 0,
        points: None
    }));
    assert!(carries(ToSession::Outcome {
        outcome: TrialOutcome::Kept,
        bytes: 1
    }));
    assert!(!carries(ToSession::Outcome {
        outcome: TrialOutcome::Invalid,
        bytes: 0
    }));
    assert!(carries(ToSession::Note { bytes: 1 }));
    assert!(!carries(ToSession::Note { bytes: 0 }));
    for m in [
        ToSession::Drawn { owed: true },
        ToSession::Reach { above: 1 },
        ToSession::Hints(HintStep::Start),
        ToSession::HoldReplies(true),
        ToSession::Answered(Asked::Grid),
        ToSession::Offer(offer()),
        ToSession::Reset,
        ToSession::Prompt { up: true },
        ToSession::Select(Select::Word(1, 1)),
        ToSession::Hover(Hover {
            at: Some((1, 1)),
            ctrl: true,
        }),
        ToSession::Wheel { lines: 3 },
        ToSession::DisplaySize {
            width: 640,
            height: 480,
        },
    ] {
        assert!(!carries(m), "{m:?}");
    }
    for m in [
        FromSession::Display(DisplayRequest::Foreground),
        FromSession::ImageHelper,
        FromSession::Frame(frame()),
    ] {
        assert!(!m.carries_descriptor(), "{m:?}");
    }
}

#[test]
fn typed_letters_hold_only_up_to_eight_lowercase_letters() {
    assert_eq!(Letters::new("").unwrap().as_str(), "");
    assert_eq!(Letters::new("abcdefgh").unwrap().as_str(), "abcdefgh");
    assert_eq!(Letters::new("abcdefghi"), None);
    assert_eq!(Letters::new("aB"), None);
    assert_eq!(Letters::new("a1"), None);
    assert_eq!(Letters::new("é"), None);
}

#[test]
fn the_settings_record_reads_back_and_each_field_is_bounded() {
    let bytes = settings().encode();
    assert_eq!(bytes.len(), Settings::FIXED_BYTES + "xterm-vtium".len());
    assert_eq!(Settings::FIXED_BYTES, 1096);
    assert_eq!(Settings::decode(&bytes), Ok(settings()));
    let ok = |s: Settings| assert_eq!(Settings::decode(&s.encode()), Ok(s.clone()), "{s:?}");
    let bad = |s: Settings, field| {
        assert_eq!(
            Settings::decode(&s.encode()),
            Err(Refusal::Field(field)),
            "{s:?}"
        );
    };
    let s = settings();
    ok(Settings {
        scrollback_lines: 100_000,
        scrollback_bytes: 1 << 30,
        sync_timeout_ms: 10_000,
        graphic_width: PICTURE_SIDE_MAX,
        graphic_height: 1,
        registers: 65_535,
        term: "t".repeat(4095),
        ..s.clone()
    });
    ok(Settings {
        scrollback_cap: 0,
        scrollback_lines: 0,
        scrollback_bytes: 0,
        registers: 2,
        term: String::new(),
        ..s.clone()
    });
    bad(
        Settings {
            scrollback_cap: 100_001,
            ..s.clone()
        },
        words::SCROLLBACK_CAP,
    );
    // the lines sb-size asks for lie within the cap
    bad(
        Settings {
            scrollback_cap: 10,
            scrollback_lines: 11,
            ..s.clone()
        },
        words::SCROLLBACK_LINES,
    );
    bad(
        Settings {
            scrollback_bytes: (1 << 30) + 1,
            ..s.clone()
        },
        words::SCROLLBACK_BYTES,
    );
    bad(
        Settings {
            sync_timeout_ms: 10_001,
            ..s.clone()
        },
        "sync-timeout",
    );
    for (w, h) in [(0, 1), (1, 0), (PICTURE_SIDE_MAX + 1, 1), (1, 65_536)] {
        bad(
            Settings {
                graphic_width: w,
                graphic_height: h,
                ..s.clone()
            },
            "max-graphic-size",
        );
    }
    for registers in [1, 65_536] {
        bad(
            Settings {
                registers,
                ..s.clone()
            },
            "num-color-registers",
        );
    }
    // TERM past 4095 bytes
    let long = Settings {
        term: "t".repeat(4096),
        ..s.clone()
    };
    assert_eq!(
        Settings::decode(&long.encode()),
        Err(Refusal::Size(Settings::BYTES_MAX + 1))
    );

    // each switch, choice and byte, by hand
    let set = |at: usize, with: &[u8]| {
        let mut b = bytes.clone();
        b[at..at + with.len()].copy_from_slice(with);
        Settings::decode(&b)
    };
    for (at, field) in [
        (12, words::SCROLLBACK_BYTES_SET),
        (13, "backspace-delete"),
        (14, "blink"),
        (16, "allow-font-ops"),
        (17, "allow-window-ops"),
        (18, "allow-display-ops"),
        (21, "private-color-registers"),
        (38, "smooth-scroll"),
    ] {
        assert!(set(at, &[1]).is_ok(), "{field}");
        assert_eq!(set(at, &[2]), Err(Refusal::Field(field)));
    }
    for (at, last, field) in [
        (15, 3, "blink-text"),
        (19, 3, "text-direction"),
        (20, 2, "cluster-width"),
    ] {
        assert!(set(at, &[last]).is_ok(), "{field}");
        assert_eq!(set(at, &[last + 1]), Err(Refusal::Field(field)));
        assert_eq!(set(at, &[0]), Err(Refusal::Field(field)));
    }
    assert_eq!(set(39, &[1]), Err(Refusal::Padding));
    // the palette is checked as the screen file's is
    assert_eq!(set(40 + 3, &[1]), Err(Refusal::Field("palette")));
    // TERM's length is the record's, and TERM is UTF-8
    assert_eq!(set(36, &[12, 0]), Err(Refusal::Field("TERM")));
    assert_eq!(set(36, &[10, 0]), Err(Refusal::Field("TERM")));
    assert_eq!(set(1096, &[0xff]), Err(Refusal::Field("TERM")));
    assert_eq!(Settings::decode(&bytes[..1095]), Err(Refusal::Size(1095)));
}

#[test]
fn a_frame_and_a_pointer_event_fit_their_grid() {
    let layout = Layout { cols: 8, rows: 6 };
    assert!(frame().fits(&layout));
    // the rows' bytes lie within the slots of the frame's three rows
    let slots = 3 * u32::try_from(Row::slot_bytes(8)).unwrap();
    assert!(
        Frame {
            bytes: slots,
            ..frame()
        }
        .fits(&layout)
    );
    assert!(
        !Frame {
            bytes: slots + 1,
            ..frame()
        }
        .fits(&layout)
    );
    let mut f = frame();
    f.end = 7;
    assert!(!f.fits(&layout));
    let mut f = frame();
    f.cursor.col = 8;
    assert!(!f.fits(&layout));
    let mut f = frame();
    f.cursor.row = 6;
    assert!(!f.fits(&layout));
    // a frame answers no more keys than the compositor sent
    let f = Frame {
        answered: 5,
        ..frame()
    };
    assert!(f.answers(5));
    assert!(!f.answers(4));

    let grid = Grid {
        cols: 5,
        rows: 6,
        cell_width: 10,
        cell_height: 20,
    };
    assert!(pointer().within(&grid));
    for p in [
        Pointer {
            col: 5,
            ..pointer()
        },
        Pointer {
            row: 6,
            ..pointer()
        },
    ] {
        assert!(!p.within(&grid), "{p:?}");
    }
    // a report from the strip a display leaves past the grid names the
    // grid's nearest cell and the pixels past it
    let strip = Pointer {
        col: 4,
        row: 5,
        x: 55,
        y: 125,
        ..pointer()
    };
    assert!(strip.within(&grid));

    // a change of the selection and the hovered cell lie inside the grid
    for select in [
        Select::Start(4, 5),
        Select::To(0, 0),
        Select::Word(4, 0),
        Select::Line(0, 5),
        Select::Output(4, 5),
        Select::Clear,
    ] {
        assert!(select.within(&grid), "{select:?}");
    }
    for select in [
        Select::Start(5, 0),
        Select::To(0, 6),
        Select::Word(5, 5),
        Select::Line(0, 6),
        Select::Output(5, 0),
    ] {
        assert!(!select.within(&grid), "{select:?}");
    }
    let hover = |at| Hover { at, ctrl: false };
    assert!(hover(Some((4, 5))).within(&grid));
    assert!(hover(None).within(&grid));
    assert!(!hover(Some((5, 0))).within(&grid));
    assert!(!hover(Some((0, 6))).within(&grid));
}

// --- rows -------------------------------------------------------------

/// A row of 6 cells: a styled `a`, a wide cluster and its tail, a linked
/// cell, and a pad and an empty cell that hold a sized run. The row is the
/// top half of double height, so it shows 3 columns, drawn right to left.
/// Its fill is its second style.
fn row() -> Row {
    let mut arena = vec![3];
    arena.extend_from_slice("e\u{301}".as_bytes());
    Row {
        cells: vec![
            Cell {
                content: Content::Char('a'),
                style: 1,
                ..Cell::default()
            },
            Cell {
                content: Content::Cluster(0),
                width: Width::Wide,
                ..Cell::default()
            },
            Cell {
                width: Width::WideTail,
                ..Cell::default()
            },
            Cell {
                content: Content::Char('x'),
                style: 2,
                link: 1,
                ..Cell::default()
            },
            Cell {
                width: Width::Pad,
                run: true,
                ..Cell::default()
            },
            Cell {
                run: true,
                ..Cell::default()
            },
        ],
        styles: vec![
            Style {
                fg: Color::Indexed(3),
                bg: Color::Rgb(Rgb { r: 1, g: 2, b: 3 }),
                underline: Color::Default,
                attrs: 1 | (5 << 10) | (2 << 13),
            },
            Style::default(),
        ],
        links: vec![40_000],
        runs: vec![sized_run()],
        order: Some(RowOrder {
            visual: vec![2, 1, 0],
            marks: vec![
                RowOrder::RTL,
                RowOrder::RTL | RowOrder::JOINS_AFTER,
                RowOrder::RTL | RowOrder::JOINS_BEFORE,
            ],
            rtl: true,
            box_mirror: true,
            paragraph: 2..4,
        }),
        arena,
        fill: 2,
        size: LineSize::DoubleTop,
        wrapped: true,
        selection: 1..6,
    }
}

/// The bottom row of a run 2 rows high and 2 columns wide, of text drawn
/// at half its block's size, in the block's middle and at its right.
fn sized_run() -> SizedRun {
    SizedRun {
        col: 4,
        cols: 2,
        row: 1,
        scale: 2,
        width: 1,
        numerator: 1,
        denominator: 2,
        vertical: 2,
        horizontal: 1,
    }
}

const COLS: u16 = 6;
// where the parts of `row()`'s record start
const FILL_AT: usize = 26;
const CELLS_AT: usize = 28;
const STYLES_AT: usize = CELLS_AT + 6 * 8;
const LINKS_AT: usize = STYLES_AT + 2 * 16;
const RUNS_AT: usize = LINKS_AT + 2;
const ORDER_AT: usize = RUNS_AT + 6;
const ARENA_AT: usize = ORDER_AT + 3 * 2;

fn row_bytes() -> Vec<u8> {
    row().encode().unwrap()
}

fn set(mut bytes: Vec<u8>, at: usize, with: &[u8]) -> Vec<u8> {
    bytes[at..at + with.len()].copy_from_slice(with);
    bytes
}

fn row_refused(bytes: &[u8], field: &str) {
    row_refused_at(bytes, COLS, field);
}

fn row_refused_at(bytes: &[u8], cols: u16, field: &str) {
    match Row::decode(bytes, cols) {
        Err(Refusal::Field(f)) => assert_eq!(f, field),
        other => panic!("{field}: {other:?}"),
    }
}

#[test]
fn a_row_reads_back_as_written_and_fits_its_slot() {
    let bytes = row_bytes();
    assert_eq!(bytes.len(), ARENA_AT + 4);
    let read = Row::decode(&bytes, COLS).unwrap();
    assert_eq!(read, row());
    assert_eq!(read.cluster(0), Some("e\u{301}"));
    // bytes past the record are not the row's
    let mut slot = bytes.clone();
    slot.resize(Row::slot_bytes(COLS), 0xff);
    assert_eq!(Row::decode(&slot, COLS).unwrap(), row());

    // the largest record a row of each width can have fills its slot, and
    // reads back
    for cols in [1, 80, COLUMNS_MAX] {
        let full = largest_row(cols);
        let record = full.encode().unwrap();
        assert_eq!(record.len(), Row::slot_bytes(cols));
        assert_eq!(Row::decode(&record, cols).unwrap(), full);
    }
}

/// The row of `cols` cells with the largest record: every table as large
/// as the cells allow, its arena full, its runs apart inside the row and
/// marking its cells, so it reads back.
fn largest_row(cols: u16) -> Row {
    let n = usize::from(cols);
    let runs = (0..cols)
        .map(|col| SizedRun {
            col,
            cols: 1,
            row: 0,
            ..sized_run()
        })
        .collect();
    Row {
        cells: vec![
            Cell {
                run: true,
                ..Cell::default()
            };
            n
        ],
        styles: vec![Style::default(); n + 1],
        links: vec![0; n],
        runs,
        order: Some(RowOrder {
            visual: (0..cols).collect(),
            marks: vec![0; n],
            ..RowOrder::default()
        }),
        arena: vec![0; n * ARENA_BYTES_PER_CELL],
        fill: cols + 1,
        ..Row::default()
    }
}

#[test]
fn a_row_holds_at_most_the_screens_columns() {
    let bytes = row_bytes();
    assert!(Row::decode(&bytes, COLS).is_ok());
    assert_eq!(
        Row::decode(&bytes, COLS - 1),
        Err(Refusal::Field(words::ROWS_CELLS))
    );
    // a record cut short is refused, whatever field it cuts
    assert!(Row::decode(&bytes[..bytes.len() - 1], COLS).is_err());

    // a row of the scrollback, trimmed of its empty end, holds fewer
    // cells; its selection and its order still count the screen's columns
    let wide = COLS * 2;
    let short = Row {
        selection: 1..wide,
        order: Some(RowOrder {
            visual: (0..COLS).rev().collect(),
            marks: vec![RowOrder::RTL; usize::from(COLS)],
            ..row().order.unwrap()
        }),
        ..row()
    };
    let bytes = short.encode().unwrap();
    assert_eq!(Row::decode(&bytes, wide), Ok(short.clone()));
    let le16 = |v: u16| v.to_le_bytes();
    row_refused_at(
        &set(bytes.clone(), 14, &le16(wide + 1)),
        wide,
        words::SELECTION_END,
    );
    // the entries are as many as the columns the screen's row shows
    row_refused_at(&bytes, wide + 2, words::ROWS_ORDER);
    let no_cells = Row {
        cells: vec![],
        styles: vec![Style::default()],
        links: vec![],
        runs: vec![],
        arena: vec![],
        fill: 1,
        ..short
    };
    assert_eq!(
        Row::decode(&no_cells.encode().unwrap(), wide),
        Ok(no_cells.clone())
    );
}

#[test]
fn a_rows_fill_names_one_of_its_styles() {
    let le16 = |v: u16| v.to_le_bytes();
    let read = Row::decode(&row_bytes(), COLS).unwrap();
    assert_eq!(read.fill, 2);
    // 0 is the default style, and 2 the last of the row's two
    assert_eq!(
        Row::decode(&set(row_bytes(), FILL_AT, &le16(0)), COLS).map(|r| r.fill),
        Ok(0)
    );
    row_refused(&set(row_bytes(), FILL_AT, &le16(3)), words::ROWS_FILL);
    // the style table holds one style past the cells, for the fill alone
    let fill_only = Row {
        styles: vec![Style::default(); 7],
        fill: 7,
        ..row()
    };
    let bytes = fill_only.encode().unwrap();
    assert_eq!(Row::decode(&bytes, COLS), Ok(fill_only));
    row_refused(&set(bytes, 2, &le16(COLS + 2)), words::ROWS_STYLES);
}

#[test]
fn a_rows_tables_are_bounded_by_its_cells() {
    let le16 = |v: u16| v.to_le_bytes().to_vec();
    let le32 = |v: u32| v.to_le_bytes().to_vec();
    row_refused(&set(row_bytes(), 2, &le16(COLS + 2)), words::ROWS_STYLES);
    row_refused(&set(row_bytes(), 4, &le16(COLS + 1)), words::ROWS_LINKS);
    let arena_max = u32::from(COLS) * ARENA_BYTES_PER_CELL as u32;
    // a record long enough for the arena it names, so only the bound refuses it
    let mut past = set(row_bytes(), 8, &le32(arena_max + 1));
    past.resize(ARENA_AT + arena_max as usize + 1, 0);
    row_refused(&past, words::ROWS_ARENA);
    // the bound itself reads, as far as the record's bytes go
    let mut long = set(row_bytes(), 8, &le32(arena_max));
    long.resize(ARENA_AT + arena_max as usize, 0);
    long[ARENA_AT..ARENA_AT + 4].copy_from_slice(&row_bytes()[ARENA_AT..]);
    assert!(Row::decode(&long, COLS).is_ok());

    let too_many = Row {
        styles: vec![Style::default(); 8],
        ..row()
    };
    assert_eq!(too_many.encode(), None);
    let too_much = Row {
        arena: vec![0; usize::from(COLS) * ARENA_BYTES_PER_CELL + 1],
        ..row()
    };
    assert_eq!(too_much.encode(), None);
}

#[test]
fn each_cells_style_and_link_are_in_its_rows_tables() {
    let le16 = |v: u16| v.to_le_bytes();
    // cell 0 names style 1 of 2: style 2 is the last, 3 is past it
    assert!(Row::decode(&set(row_bytes(), CELLS_AT + 4, &le16(2)), COLS).is_ok());
    row_refused(
        &set(row_bytes(), CELLS_AT + 4, &le16(3)),
        words::CELLS_STYLE,
    );
    // cell 3 names link 1 of 1
    row_refused(
        &set(row_bytes(), CELLS_AT + 3 * 8 + 6, &le16(2)),
        words::CELLS_LINK,
    );
}

#[test]
fn each_cluster_lies_inside_the_arena_and_holds_whole_codepoints() {
    let cluster_word = |offset: u32| ((1u32 << 21) | offset | (1 << 22)).to_le_bytes();
    // the cluster's offset past the arena
    row_refused(&set(row_bytes(), CELLS_AT + 8, &cluster_word(4)), "cluster");
    // its length past the arena
    row_refused(&set(row_bytes(), ARENA_AT, &[4]), "cluster");
    // an empty cluster
    row_refused(&set(row_bytes(), ARENA_AT, &[0]), "cluster");
    // bytes that are not UTF-8
    row_refused(&set(row_bytes(), ARENA_AT + 1, &[0xff]), "cluster");

    // 32 codepoints read, 33 are refused
    let cluster = |n: usize| {
        let text = "e".repeat(n);
        let mut arena = vec![n as u8];
        arena.extend_from_slice(text.as_bytes());
        Row { arena, ..row() }
    };
    let ok = cluster(CLUSTER_MAX).encode().unwrap();
    assert!(Row::decode(&ok, COLS).is_ok());
    let long = cluster(CLUSTER_MAX + 1).encode().unwrap();
    row_refused(&long, "cluster");
    // a run's text is held to the same bound, as vtium-term holds it
    let run_text = |n: usize| {
        let mut r = cluster(n);
        r.cells[4].content = Content::Cluster(0);
        r.cells[1] = Cell::default();
        r.cells[2] = Cell::default();
        r
    };
    assert!(Row::decode(&run_text(CLUSTER_MAX).encode().unwrap(), COLS).is_ok());
    row_refused(&run_text(CLUSTER_MAX + 1).encode().unwrap(), "cluster");
}

#[test]
fn the_arena_holds_the_longest_cluster_in_every_cell() {
    // 32 codepoints of 4 bytes each, and the length byte
    let longest: String = core::iter::once('\u{1F600}')
        .chain(core::iter::repeat_n('\u{E0100}', CLUSTER_MAX - 1))
        .collect();
    assert_eq!(longest.len() + 1, ARENA_BYTES_PER_CELL);
    let mut arena = Vec::new();
    let mut cells = Vec::new();
    for _ in 0..3 {
        cells.push(Cell {
            content: Content::Cluster(arena.len() as u32),
            ..Cell::default()
        });
        arena.push(longest.len() as u8);
        arena.extend_from_slice(longest.as_bytes());
    }
    let full = Row {
        cells,
        arena,
        ..Row::default()
    };
    let bytes = full.encode().unwrap();
    assert_eq!(Row::decode(&bytes, 3), Ok(full.clone()));
    // one byte more than three cells allow
    let mut past = full;
    past.arena.push(0);
    assert_eq!(past.encode(), None);
}

#[test]
fn each_cells_content_word_is_checked() {
    // a bit past the run's mark set
    row_refused(&set(row_bytes(), CELLS_AT + 3, &[2]), "cell");
    row_refused(&set(row_bytes(), CELLS_AT + 3, &[0x80]), "cell");
    // a surrogate is no character
    row_refused(
        &set(row_bytes(), CELLS_AT, &0xd800u32.to_le_bytes()),
        "cell",
    );
}

#[test]
fn each_cells_run_mark_is_where_a_run_covers_it() {
    let read = Row::decode(&row_bytes(), COLS).unwrap();
    let marks: Vec<bool> = read.cells.iter().map(|c| c.run).collect();
    assert_eq!(marks, [false, false, false, false, true, true]);
    // a mark on a cell no run covers
    row_refused(&set(row_bytes(), CELLS_AT + 3, &[1]), words::CELLS_RUN_MARK);
    row_refused(
        &set(row_bytes(), CELLS_AT + 3 * 8 + 3, &[1]),
        words::CELLS_RUN_MARK,
    );
    // a cell a run covers without its mark, the run's first or its last
    row_refused(
        &set(row_bytes(), CELLS_AT + 4 * 8 + 3, &[0]),
        words::CELLS_RUN_MARK,
    );
    row_refused(
        &set(row_bytes(), CELLS_AT + 5 * 8 + 3, &[0]),
        words::CELLS_RUN_MARK,
    );
    // two runs side by side mark every cell they cover, and none between
    let two = changed_row(|r| {
        r.runs = vec![
            SizedRun {
                col: 0,
                cols: 1,
                ..sized_run()
            },
            SizedRun {
                col: 2,
                cols: 2,
                ..sized_run()
            },
        ];
        r.cells = vec![Cell::default(); 6];
        for col in [0, 2, 3] {
            r.cells[col].run = true;
        }
        r.arena = vec![];
    });
    assert!(two.is_ok(), "{two:?}");
}

#[test]
fn each_wide_cell_has_its_tail_beside_it() {
    let narrow = 0u32.to_le_bytes();
    let tail = (2u32 << 22).to_le_bytes();
    // a wide cell whose tail is gone
    row_refused(
        &set(row_bytes(), CELLS_AT + 2 * 8, &narrow),
        words::WIDE_CELL,
    );
    // a tail with no wide cell before it
    row_refused(&set(row_bytes(), CELLS_AT + 8, &narrow), words::WIDE_CELL);
    row_refused(&set(row_bytes(), CELLS_AT, &tail), words::WIDE_CELL);
    // a wide cell in the last column, with no room for its tail, its
    // run's mark kept
    let wide_in_run = (u32::from('w') | (1 << 22) | (1 << 24)).to_le_bytes();
    row_refused(
        &set(row_bytes(), CELLS_AT + 5 * 8, &wide_in_run),
        words::WIDE_CELL,
    );
}

#[test]
fn a_rows_header_fields_are_bounded() {
    let le16 = |v: u16| v.to_le_bytes();
    row_refused(&set(row_bytes(), 6, &[4]), words::LINE_SIZE);
    row_refused(&set(row_bytes(), 7, &[2]), "wrapped");
    assert!(Row::decode(&set(row_bytes(), 14, &le16(COLS)), COLS).is_ok());
    row_refused(&set(row_bytes(), 14, &le16(COLS + 1)), words::SELECTION_END);
    // a selection that ends before it starts
    let ends_at_three = set(row_bytes(), 14, &le16(3));
    assert!(Row::decode(&set(ends_at_three.clone(), 12, &le16(3)), COLS).is_ok());
    row_refused(&set(ends_at_three, 12, &le16(4)), words::SELECTION_END);
    row_refused(
        &set(row_bytes(), 12, &le16(COLS + 1)),
        words::SELECTION_START,
    );
}

#[test]
fn each_style_is_checked() {
    let at = STYLES_AT;
    // a color's tag past 2, and a byte its tag does not use
    row_refused(&set(row_bytes(), at + 3, &[3]), "foreground");
    row_refused(&set(row_bytes(), at + 1, &[1]), "foreground");
    row_refused(&set(row_bytes(), at + 4 + 3, &[0]), "background");
    row_refused(&set(row_bytes(), at + 8 + 3, &[3]), words::UNDERLINE_COLOR);
    row_refused(&set(row_bytes(), at + 8, &[1]), words::UNDERLINE_COLOR);
    let attrs = |v: u16| v.to_le_bytes();
    assert!(
        Row::decode(
            &set(row_bytes(), at + 12, &attrs((5 << 10) | (2 << 13))),
            COLS
        )
        .is_ok()
    );
    row_refused(&set(row_bytes(), at + 12, &attrs(6 << 10)), "attributes");
    row_refused(&set(row_bytes(), at + 12, &attrs(3 << 13)), "attributes");
    row_refused(&set(row_bytes(), at + 12, &attrs(1 << 15)), "attributes");
    assert_eq!(
        Row::decode(&set(row_bytes(), at + 14, &[1]), COLS),
        Err(Refusal::Padding)
    );
}

/// `row()` with its fields changed by `change`, written and read back.
fn changed_row(change: impl FnOnce(&mut Row)) -> Result<Row, Refusal> {
    let mut r = row();
    change(&mut r);
    Row::decode(&r.encode().unwrap(), COLS)
}

/// `row()` with `runs` in place of its run, each cell marked where a run
/// covers it, written and read back.
fn row_with_runs(runs: Vec<SizedRun>) -> Result<Row, Refusal> {
    changed_row(|r| {
        for (col, cell) in r.cells.iter_mut().enumerate() {
            let col = col as u16;
            cell.run = runs
                .iter()
                .any(|run| run.col <= col && col < run.col.saturating_add(u16::from(run.cols)));
        }
        r.runs = runs;
    })
}

#[test]
fn a_rows_sized_runs_read_back_and_each_key_is_bounded() {
    assert_eq!(
        Row::decode(&row_bytes(), COLS).unwrap().runs,
        vec![sized_run()]
    );
    let ok = |run: SizedRun| {
        let read = row_with_runs(vec![run]);
        assert_eq!(read.map(|r| r.runs), Ok(vec![run]), "{run:?}");
    };
    let bad = |run: SizedRun| {
        let read = row_with_runs(vec![run]);
        assert_eq!(read, Err(Refusal::Field(words::SIZED_RUN)), "{run:?}");
    };
    let run = sized_run();
    // a run of 49 columns needs a row as wide, so its bound is read alone
    ok(SizedRun {
        col: 0,
        cols: 6,
        ..run
    });
    bad(SizedRun { cols: 0, ..run });
    ok(SizedRun {
        scale: 7,
        row: 6,
        ..run
    });
    bad(SizedRun {
        scale: 0,
        row: 0,
        ..run
    });
    // the run's row lies inside its scale
    bad(SizedRun {
        scale: 2,
        row: 2,
        ..run
    });
    ok(SizedRun { width: 7, ..run });
    // the denominator is 0, or above the numerator
    ok(SizedRun {
        numerator: 15,
        denominator: 0,
        ..run
    });
    ok(SizedRun {
        numerator: 14,
        denominator: 15,
        ..run
    });
    bad(SizedRun {
        numerator: 2,
        denominator: 2,
        ..run
    });
    ok(SizedRun {
        vertical: 2,
        horizontal: 2,
        ..run
    });
    bad(SizedRun { vertical: 3, ..run });
    bad(SizedRun {
        horizontal: 3,
        ..run
    });

    // the packed word: the columns at bits 0 to 5, and nothing past bit 26
    let word = |bits: u32| bits.to_le_bytes();
    let packed = |cols: u32| cols | (1 << 6) | (2 << 9) | (1 << 12);
    let wide = Row {
        cells: vec![
            Cell {
                run: true,
                ..Cell::default()
            };
            49
        ],
        runs: vec![SizedRun { col: 0, ..run }],
        order: None,
        selection: 0..0,
        size: LineSize::Single,
        styles: vec![],
        links: vec![],
        arena: vec![],
        fill: 0,
        ..row()
    };
    let at = CELLS_AT + 49 * 8 + 2;
    let wide_bytes = wide.encode().unwrap();
    assert!(Row::decode(&set(wide_bytes.clone(), at, &word(packed(49))), 49).is_ok());
    match Row::decode(&set(wide_bytes, at, &word(packed(50))), 49) {
        Err(Refusal::Field(words::SIZED_RUN)) => {}
        other => panic!("50 columns: {other:?}"),
    }
    row_refused(
        &set(row_bytes(), RUNS_AT + 2, &word(packed(2) | (1 << 27))),
        words::SIZED_RUN,
    );
    row_refused(
        &set(row_bytes(), RUNS_AT + 2, &word(packed(2) | (1 << 31))),
        words::SIZED_RUN,
    );
}

#[test]
fn a_rows_sized_runs_lie_apart_inside_the_row() {
    let run = |col: u16, cols: u8| SizedRun {
        col,
        cols,
        ..sized_run()
    };
    let apart = row_with_runs(vec![run(0, 2), run(2, 2), run(4, 2)]);
    assert!(apart.is_ok(), "{apart:?}");
    // a run past the row's end
    let past = row_with_runs(vec![run(5, 2)]);
    assert_eq!(past, Err(Refusal::Field(words::SIZED_RUN)));
    let past = row_with_runs(vec![run(u16::MAX, 2)]);
    assert_eq!(past, Err(Refusal::Field(words::SIZED_RUN)));
    // runs that overlap, or out of the order of their columns
    let overlap = row_with_runs(vec![run(0, 3), run(2, 2)]);
    assert_eq!(overlap, Err(Refusal::Field(words::SIZED_RUN)));
    let unsorted = row_with_runs(vec![run(2, 2), run(0, 2)]);
    assert_eq!(unsorted, Err(Refusal::Field(words::SIZED_RUN)));
    // more runs than cells
    let le16 = |v: u16| v.to_le_bytes();
    row_refused(&set(row_bytes(), 16, &le16(COLS + 1)), words::ROWS_RUNS);
}

#[test]
fn a_rows_order_is_a_permutation_of_the_columns_it_shows() {
    let read = Row::decode(&row_bytes(), COLS).unwrap();
    assert_eq!(read.order, row().order);
    let le16 = |v: u16| v.to_le_bytes();
    // an entry twice, so another is missing
    row_refused(&set(row_bytes(), ORDER_AT, &le16(1)), words::ROWS_ORDER);
    // a column past the 3 the row shows, with and without its marks
    row_refused(&set(row_bytes(), ORDER_AT, &le16(3)), words::ROWS_ORDER);
    row_refused(
        &set(row_bytes(), ORDER_AT, &le16(3 | (7 << 13))),
        words::ROWS_ORDER,
    );
    // every entry's marks read
    let marks = Row::decode(&set(row_bytes(), ORDER_AT, &le16(2 | (7 << 13))), COLS).unwrap();
    assert_eq!(marks.order.unwrap().marks[2], 7);

    // the entries are as many as the columns the row shows: half the
    // screen's at double size, all of them at single size
    for n in [1, 2, 4, 6] {
        let wrong = changed_row(|r| {
            let o = r.order.as_mut().unwrap();
            o.visual = (0..n).collect();
            o.marks = vec![0; usize::from(n)];
        });
        assert_eq!(wrong, Err(Refusal::Field(words::ROWS_ORDER)), "{n}");
    }
    let single = changed_row(|r| {
        r.size = LineSize::Single;
        let o = r.order.as_mut().unwrap();
        o.visual = (0..COLS).rev().collect();
        o.marks = vec![RowOrder::RTL; usize::from(COLS)];
    });
    assert_eq!(
        single.unwrap().order.unwrap().visual,
        vec![5, 4, 3, 2, 1, 0]
    );
    let short = changed_row(|r| r.size = LineSize::Single);
    assert_eq!(short, Err(Refusal::Field(words::ROWS_ORDER)));
    // a double-size row of 1 column still shows 1
    let one = Row {
        cells: vec![Cell::default()],
        styles: vec![],
        links: vec![],
        runs: vec![],
        arena: vec![],
        fill: 0,
        selection: 0..0,
        order: Some(RowOrder {
            visual: vec![0],
            marks: vec![0],
            ..RowOrder::default()
        }),
        ..row()
    };
    assert_eq!(Row::decode(&one.encode().unwrap(), 1), Ok(one.clone()));
    // a row of no cells shows none, so it has no order either
    let mut none = one.encode().unwrap();
    none[0] = 0;
    row_refused_at(&none, 0, words::ROWS_ORDER);
    let logical = Row::decode(&set(none, 18, &le16(0)), 0).unwrap();
    assert_eq!((logical.cells.len(), logical.order), (0, None));
}

#[test]
fn a_rows_order_flags_and_paragraph_are_checked() {
    let le16 = |v: u16| v.to_le_bytes();
    // a flag past the two
    assert!(Row::decode(&set(row_bytes(), 20, &[0]), COLS).is_ok());
    row_refused(&set(row_bytes(), 20, &[4]), words::ORDERS_FLAGS);
    assert_eq!(
        Row::decode(&set(row_bytes(), 21, &[1]), COLS),
        Err(Refusal::Padding)
    );
    // a paragraph that ends before it starts, or past the largest screen
    row_refused(&set(row_bytes(), 24, &le16(1)), words::ORDERS_PARAGRAPH);
    assert!(Row::decode(&set(row_bytes(), 24, &le16(ROWS_MAX)), COLS).is_ok());
    row_refused(
        &set(row_bytes(), 24, &le16(ROWS_MAX + 1)),
        words::ORDERS_PARAGRAPH,
    );

    // a row in logical order has no flags and no paragraph
    let logical = changed_row(|r| r.order = None).unwrap();
    assert_eq!(logical.order, None);
    let bytes = logical.encode().unwrap();
    assert!(Row::decode(&bytes, COLS).is_ok());
    row_refused(&set(bytes.clone(), 20, &[1]), words::ORDERS_FLAGS);
    row_refused(&set(bytes.clone(), 22, &le16(1)), words::ORDERS_PARAGRAPH);
    row_refused(&set(bytes, 24, &le16(1)), words::ORDERS_PARAGRAPH);
}

// --- the labels of link hints ---------------------------------------------

fn hint() -> Hint {
    Hint {
        link: 40_000,
        label: "jf".into(),
        shown: true,
        col: 5,
        row: 4,
    }
}

const HINT_LAYOUT: Layout = Layout { cols: 6, rows: 5 };

#[test]
fn a_label_reads_back_and_each_field_is_bounded() {
    let bytes = hint().encode();
    assert_eq!(bytes.len(), Hint::BYTES);
    assert_eq!(Hint::decode(&bytes, &HINT_LAYOUT), Ok(hint()));
    let ok = |h: Hint| {
        assert_eq!(
            Hint::decode(&h.encode(), &HINT_LAYOUT),
            Ok(h.clone()),
            "{h:?}"
        );
    };
    let bad = |h: Hint, field| {
        let read = Hint::decode(&h.encode(), &HINT_LAYOUT);
        assert_eq!(read, Err(Refusal::Field(field)), "{h:?}");
    };
    let h = hint();
    // the label starts inside the grid
    ok(Hint {
        col: 0,
        row: 0,
        ..h.clone()
    });
    bad(
        Hint {
            col: 6,
            ..h.clone()
        },
        words::HINTS_COLUMN,
    );
    bad(
        Hint {
            row: 5,
            ..h.clone()
        },
        words::HINTS_ROW,
    );
    // 1 to 8 lowercase letters
    ok(Hint {
        label: "abcdefgh".into(),
        ..h.clone()
    });
    bad(
        Hint {
            label: String::new(),
            ..h.clone()
        },
        words::HINTS_LABEL,
    );
    bad(
        Hint {
            label: "abcdefghi".into(),
            ..h.clone()
        },
        words::HINTS_LABEL,
    );
    for label in ["jF", "j1", "j ", "é"] {
        bad(
            Hint {
                label: label.into(),
                ..h.clone()
            },
            words::HINTS_LABEL,
        );
    }
    let mut shown = h.encode();
    shown[6] = 2;
    assert_eq!(
        Hint::decode(&shown, &HINT_LAYOUT),
        Err(Refusal::Field(words::HINT_SHOWN))
    );
    // a letter past the label's own
    let mut past = h.encode();
    past[10] = b'a';
    assert_eq!(Hint::decode(&past, &HINT_LAYOUT), Err(Refusal::Padding));
    assert_eq!(
        Hint::decode(&bytes[..15], &HINT_LAYOUT),
        Err(Refusal::Size(15))
    );
}

// --- moves of rows ------------------------------------------------------

fn a_move() -> Move {
    Move {
        top: 1,
        bottom: 3,
        rows: 2,
        up: true,
        counted: false,
    }
}

/// A screen of five rows, whose moves the tests check.
const MOVE_LAYOUT: Layout = Layout { cols: 6, rows: 5 };

// A move reads back as written, and each field is held to the screen: its
// range lies on the screen's rows, top to bottom, it moves 1 row to the
// range's height, and a move the record counts as a scroll of the whole
// screen covers every row.
#[test]
fn a_move_reads_back_and_each_field_is_bounded() {
    let bytes = a_move().encode();
    assert_eq!(bytes.len(), Move::BYTES);
    assert_eq!(Move::decode(&bytes, &MOVE_LAYOUT), Ok(a_move()));
    let ok = |m: Move| assert_eq!(Move::decode(&m.encode(), &MOVE_LAYOUT), Ok(m), "{m:?}");
    let bad = |m: Move, field| {
        let read = Move::decode(&m.encode(), &MOVE_LAYOUT);
        assert_eq!(read, Err(Refusal::Field(field)), "{m:?}");
    };
    let m = a_move();
    ok(Move {
        top: 4,
        bottom: 4,
        rows: 1,
        ..m
    });
    bad(
        Move {
            top: 5,
            bottom: 5,
            ..m
        },
        words::MOVE_TOP,
    );
    bad(Move { bottom: 5, ..m }, words::MOVE_BOTTOM);
    bad(Move { bottom: 0, ..m }, words::MOVE_BOTTOM);
    // rows 1 to 3 are three rows high
    ok(Move { rows: 3, ..m });
    bad(Move { rows: 4, ..m }, words::MOVE_ROWS);
    bad(Move { rows: 0, ..m }, words::MOVE_ROWS);
    ok(Move { up: false, ..m });
    let whole = Move {
        top: 0,
        bottom: 4,
        rows: 5,
        up: false,
        counted: true,
    };
    ok(whole);
    bad(
        Move {
            top: 1,
            rows: 4,
            ..whole
        },
        words::MOVE_OF_THE_SCREEN,
    );
    bad(
        Move {
            bottom: 3,
            rows: 4,
            ..whole
        },
        words::MOVE_OF_THE_SCREEN,
    );
    let mut flag = m.encode();
    flag[6] = 2;
    assert_eq!(
        Move::decode(&flag, &MOVE_LAYOUT),
        Err(Refusal::Field(words::MOVE_UP))
    );
    flag[6] = 1;
    flag[7] = 2;
    assert_eq!(
        Move::decode(&flag, &MOVE_LAYOUT),
        Err(Refusal::Field(words::MOVE_OF_THE_SCREEN))
    );
    assert_eq!(
        Move::decode(&bytes[..7], &MOVE_LAYOUT),
        Err(Refusal::Size(7))
    );
    let mut long = bytes.clone();
    long.push(0);
    assert_eq!(Move::decode(&long, &MOVE_LAYOUT), Err(Refusal::Size(9)));
}

// The moves of a frame and the rows that changed in place once the lines
// moved cross the screen file's table, as many moves as the frame names.
// The rows changed in place lie inside the rows the frame sends, and the
// table holds at most 64 moves.
#[test]
fn the_moves_and_the_rows_changed_in_place_cross_the_screen_file() {
    let writer = ScreenWriter::new(MOVE_LAYOUT).unwrap();
    let file = ScreenFile::open(rustix::io::dup(&writer).unwrap(), MOVE_LAYOUT).unwrap();
    let whole = Move {
        top: 0,
        bottom: 4,
        rows: 1,
        up: true,
        counted: true,
    };
    let table = MoveTable {
        in_place: 3..5,
        moves: vec![whole, a_move()],
    };
    assert_eq!(writer.write_moves(&table).unwrap(), 2);
    let frame = Frame {
        first: 0,
        end: 5,
        moves: 2,
        ..Frame::default()
    };
    assert_eq!(file.moves(&frame), Ok(table.clone()));
    // a frame that names one move reads the first
    let one = Frame { moves: 1, ..frame };
    assert_eq!(file.moves(&one).unwrap().moves, vec![whole]);
    // the rows changed in place lie inside the rows the frame sends
    for (first, end) in [(4, 5), (0, 4)] {
        let fewer = Frame {
            first,
            end,
            ..frame
        };
        assert_eq!(
            file.moves(&fewer),
            Err(Refusal::Field(words::ROWS_IN_PLACE)),
            "rows {first} to {end}"
        );
    }
    // a span that ends before it starts
    let backwards = MoveTable {
        in_place: std::ops::Range { start: 4, end: 3 },
        moves: Vec::new(),
    };
    writer.write_moves(&backwards).unwrap();
    assert_eq!(
        file.moves(&Frame { moves: 0, ..frame }),
        Err(Refusal::Field(words::ROWS_IN_PLACE))
    );
    // a move off the screen is refused once copied
    let off = MoveTable {
        in_place: 0..0,
        moves: vec![Move {
            bottom: 5,
            ..a_move()
        }],
    };
    writer.write_moves(&off).unwrap();
    assert_eq!(
        file.moves(&Frame { moves: 1, ..frame }),
        Err(Refusal::Field(words::MOVE_BOTTOM))
    );
    // 64 moves fit the table, and a writer given more writes none
    let most = MoveTable {
        in_place: 0..0,
        moves: vec![a_move(); usize::from(MOVES_MAX)],
    };
    assert_eq!(writer.write_moves(&most).unwrap(), MOVES_MAX);
    let all = Frame {
        moves: MOVES_MAX,
        ..frame
    };
    assert_eq!(file.moves(&all), Ok(most));
    let more = MoveTable {
        in_place: 0..0,
        moves: vec![a_move(); usize::from(MOVES_MAX) + 1],
    };
    assert!(writer.write_moves(&more).is_err());
    assert_eq!(file.moves(&all).unwrap().moves.len(), 64, "nothing written");
    let past = Frame {
        moves: MOVES_MAX + 1,
        ..frame
    };
    assert_eq!(file.moves(&past), Err(Refusal::Field("moves")));
}

// --- placements and the palette ----------------------------------------

fn placement() -> Placement {
    Placement {
        picture: 7,
        row: -2,
        col: 3,
        cols: 4,
        rows: 2,
        layer: PlacementLayer::BelowText,
        visible: [0, 10, 40, 30],
        source: [5, 5, 60, 40],
        crop: [0, 0, 640, 480],
        offset_x: -5,
        offset_y: -20,
        drawn_width: 40,
        drawn_height: 40,
        cell_width: 10,
        cell_height: 20,
        z: -1,
    }
}

fn pictures(id: u32) -> Option<(u32, u32)> {
    (id == 7).then_some((640, 480))
}

fn placement_refused(bytes: &[u8], field: &str) {
    match Placement::decode(bytes, pictures) {
        Err(Refusal::Field(f)) => assert_eq!(f, field),
        other => panic!("{field}: {other:?}"),
    }
}

#[test]
fn a_placement_reads_back_and_names_a_known_picture() {
    let bytes = placement().encode();
    assert_eq!(bytes.len(), Placement::BYTES);
    assert_eq!(Placement::decode(&bytes, pictures), Ok(placement()));
    assert_eq!(
        Placement::decode(&bytes, |_| None),
        Err(Refusal::Field("picture"))
    );
}

#[test]
fn every_field_of_a_placement_is_bounded() {
    let at = |p: Placement| p.encode();
    let ok = |p: Placement| assert!(Placement::decode(&at(p), pictures).is_ok(), "{p:?}");
    let bad = |p: Placement, field| placement_refused(&at(p), field);
    let p = placement();

    ok(Placement { row: -65_535, ..p });
    bad(Placement { row: -65_536, ..p }, words::PLACEMENT_ROW);
    ok(Placement {
        row: i32::from(ROWS_MAX) - 1,
        ..p
    });
    bad(
        Placement {
            row: i32::from(ROWS_MAX),
            ..p
        },
        words::PLACEMENT_ROW,
    );
    bad(
        Placement {
            col: COLUMNS_MAX,
            ..p
        },
        words::PLACEMENT_COLUMN,
    );
    bad(Placement { cols: 0, ..p }, words::PLACEMENT_COLUMNS);
    bad(Placement { rows: 0, ..p }, words::PLACEMENT_ROWS);
    bad(Placement { cell_width: 0, ..p }, words::CELL_WIDTH);
    bad(
        Placement {
            cell_height: CELL_MAX + 1,
            ..p
        },
        words::CELL_HEIGHT,
    );
    // the visible part inside the box of 40 by 40 pixels
    ok(Placement {
        visible: [0, 0, 40, 40],
        ..p
    });
    bad(
        Placement {
            visible: [1, 0, 40, 40],
            ..p
        },
        "visible",
    );
    bad(
        Placement {
            visible: [0, 0, 40, u32::MAX],
            ..p
        },
        "visible",
    );
    // the source and the crop inside the picture of 640 by 480 pixels
    ok(Placement {
        source: [600, 400, 40, 80],
        ..p
    });
    bad(
        Placement {
            source: [600, 401, 40, 80],
            ..p
        },
        "source",
    );
    bad(
        Placement {
            crop: [0, 0, 641, 480],
            ..p
        },
        "crop",
    );
    bad(
        Placement {
            crop: [u32::MAX, 0, 2, 1],
            ..p
        },
        "crop",
    );
    let reach = 65_535 * CELL_MAX;
    ok(Placement {
        offset_x: -(reach as i32),
        drawn_width: reach,
        ..p
    });
    bad(
        Placement {
            offset_x: -(reach as i32) - 1,
            ..p
        },
        "offset",
    );
    bad(
        Placement {
            offset_y: i32::MIN,
            ..p
        },
        "offset",
    );
    bad(
        Placement {
            drawn_height: reach + 1,
            ..p
        },
        words::DRAWN_SIZE,
    );

    let mut bytes = at(p);
    bytes[14] = 3;
    placement_refused(&bytes, "layer");
    let mut bytes = at(p);
    bytes[15] = 1;
    assert_eq!(Placement::decode(&bytes, pictures), Err(Refusal::Padding));
    for tail in [92, 95] {
        let mut bytes = at(p);
        bytes[tail] = 1;
        assert_eq!(Placement::decode(&bytes, pictures), Err(Refusal::Padding));
    }
}

fn palette() -> Palette {
    let mut p = Palette::default();
    for (i, c) in p.colors.iter_mut().enumerate() {
        *c = Rgb {
            r: i as u8,
            g: 255 - i as u8,
            b: 7,
        };
    }
    p.fg = Rgb { r: 9, g: 9, b: 9 };
    p.special[2] = Some(Rgb { r: 0, g: 0, b: 0 });
    p
}

#[test]
fn the_palette_reads_back_and_each_entry_is_checked() {
    let bytes = palette().encode();
    assert_eq!(bytes.len(), Palette::BYTES);
    assert_eq!(Palette::decode(&bytes), Ok(palette()));
    // an indexed color's fourth byte
    let mut bad = bytes.clone();
    bad[3] = 1;
    assert_eq!(Palette::decode(&bad), Err(Refusal::Field("palette")));
    // an unset special color that holds a color
    let special = 258 * 4;
    let mut bad = bytes.clone();
    bad[special] = 1;
    assert_eq!(Palette::decode(&bad), Err(Refusal::Field("palette")));
    let mut bad = bytes.clone();
    bad[special + 3] = 2;
    assert_eq!(Palette::decode(&bad), Err(Refusal::Field("palette")));
    let mut bad = bytes;
    bad[Palette::BYTES - 1] = 1;
    assert_eq!(Palette::decode(&bad), Err(Refusal::Padding));
}

// --- memory files and their seals ---------------------------------------

/// A memory file of `size` bytes with `seals`.
fn memfd(size: u64, seals: SealFlags) -> OwnedFd {
    let fd = rustix::fs::memfd_create("test", MemfdFlags::ALLOW_SEALING).unwrap();
    rustix::fs::ftruncate(&fd, size).unwrap();
    if !seals.is_empty() {
        rustix::fs::fcntl_add_seals(&fd, seals).unwrap();
    }
    fd
}

#[test]
fn a_screen_file_needs_its_seals_before_its_size_is_trusted() {
    let layout = Layout { cols: 6, rows: 4 };
    let size = layout.bytes();
    let both = SealFlags::SHRINK | SealFlags::GROW;
    assert!(ScreenFile::open(memfd(size, both), layout).is_ok());
    // the right size is not enough without the seals
    for seals in [SealFlags::empty(), SealFlags::SHRINK, SealFlags::GROW] {
        let file = ScreenFile::open(memfd(size, seals), layout);
        assert_eq!(file.unwrap_err(), Refusal::Unsealed, "{seals:?}");
    }
    // an unsealed file of the wrong size is refused for its seals, since
    // its size could change before it is read
    assert_eq!(
        ScreenFile::open(memfd(size - 1, SealFlags::empty()), layout).unwrap_err(),
        Refusal::Unsealed
    );
    // a sealed file of the wrong size
    for wrong in [size - 1, size + 1, 0] {
        assert_eq!(
            ScreenFile::open(memfd(wrong, both), layout).unwrap_err(),
            Refusal::FileSize(wrong)
        );
    }
    // a descriptor that is no memory file has no seals
    let null = OwnedFd::from(std::fs::File::open("/dev/null").unwrap());
    assert_eq!(
        ScreenFile::open(null, layout).unwrap_err(),
        Refusal::Unsealed
    );
}

#[test]
fn a_sealed_file_needs_every_seal_before_its_size_is_trusted() {
    let fd = write_sealed("text", b"hello").unwrap();
    assert_eq!(read_sealed(&fd, 5).unwrap(), b"hello");
    assert_eq!(read_sealed(&fd, 4), Err(Refusal::FileSize(5)));
    assert_eq!(read_sealed(&fd, 6), Err(Refusal::FileSize(5)));
    let all = SealFlags::SHRINK | SealFlags::GROW | SealFlags::WRITE;
    assert_eq!(read_sealed(memfd(5, all), 5).unwrap(), vec![0; 5]);
    for missing in [SealFlags::SHRINK, SealFlags::GROW, SealFlags::WRITE] {
        let fd = memfd(5, all - missing);
        assert_eq!(read_sealed(&fd, 5), Err(Refusal::Unsealed), "{missing:?}");
        assert_eq!(read_sealed(&fd, 4), Err(Refusal::Unsealed), "{missing:?}");
    }
    let empty = write_sealed("empty", b"").unwrap();
    assert_eq!(read_sealed(&empty, 0).unwrap(), Vec::<u8>::new());
}

/// Writes `rows` as the span of the screen's rows from row `first`, and
/// gives the bytes the frame names for them.
fn write_span(writer: &mut ScreenWriter, first: u16, rows: &[Row]) -> u32 {
    let mut span = writer.span(first);
    for row in rows {
        span.push(row).unwrap();
    }
    span.finish().unwrap()
}

/// Writes `rows` as the span of the rows above the screen from row
/// `first`, and gives the bytes the frame names for them.
fn write_span_above(writer: &mut ScreenWriter, first: u16, rows: &[Row]) -> u32 {
    let mut span = writer.span_above(first);
    for row in rows {
        span.push(row).unwrap();
    }
    span.finish().unwrap()
}

/// The bytes of each of `rows`' records, one after another.
fn records(rows: &[Row]) -> u32 {
    let bytes: usize = rows.iter().map(|r| r.encode().unwrap().len()).sum();
    u32::try_from(bytes).unwrap()
}

#[test]
fn a_frame_crosses_the_screen_file() {
    let layout = Layout {
        cols: COLS,
        rows: 5,
    };
    let mut writer = ScreenWriter::new(layout).unwrap();
    let seals = rustix::fs::fcntl_get_seals(&writer).unwrap();
    assert!(seals.contains(SealFlags::SHRINK | SealFlags::GROW | SealFlags::SEAL));
    assert!(!seals.contains(SealFlags::WRITE));
    let blank = Row {
        cells: vec![Cell::default(); usize::from(COLS)],
        ..Row::default()
    };
    let span = [blank.clone(), row(), row()];
    let bytes = write_span(&mut writer, 1, &span);
    assert_eq!(bytes, records(&span));
    writer.write_palette(&palette()).unwrap();
    assert_eq!(writer.write_placements(&[placement(); 2]).unwrap(), 2);
    // a row past the screen, or wider than it, is not written
    let refused = |r: std::io::Result<()>| r.unwrap_err().kind();
    assert_eq!(
        refused(writer.span(5).push(&row())),
        std::io::ErrorKind::InvalidInput
    );
    let mut to_the_end = writer.span(3);
    to_the_end.push(&row()).unwrap();
    to_the_end.push(&row()).unwrap();
    assert_eq!(
        refused(to_the_end.push(&row())),
        std::io::ErrorKind::InvalidInput
    );
    let wider = Row {
        cells: vec![Cell::default(); usize::from(COLS) + 1],
        ..Row::default()
    };
    assert_eq!(
        refused(writer.span(0).push(&wider)),
        std::io::ErrorKind::InvalidInput
    );
    // nor one whose order has more entries than the screen's columns
    let mut long_order = blank.clone();
    long_order.order = Some(RowOrder {
        visual: (0..=COLS).collect(),
        marks: vec![0; usize::from(COLS) + 1],
        ..RowOrder::default()
    });
    assert_eq!(
        refused(writer.span(0).push(&long_order)),
        std::io::ErrorKind::InvalidInput
    );
    // a span whose pushes were refused writes nothing
    let mut spoiled = writer.span(1);
    assert!(spoiled.push(&wider).is_err());
    assert_eq!(spoiled.finish().unwrap(), 0);

    let fd = rustix::io::dup(&writer).unwrap();
    let file = ScreenFile::open(fd, layout).unwrap();
    let f = Frame {
        first: 1,
        end: 4,
        cursor: Cursor::default(),
        bytes,
        ..Frame::default()
    };
    assert_eq!(file.rows(&f).unwrap(), span.to_vec());
    assert_eq!(file.rows(&Frame::default()).unwrap(), vec![]);
    assert_eq!(file.palette().unwrap(), palette());
    assert_eq!(file.placements(2, pictures).unwrap(), vec![placement(); 2]);
    // the table holds 4096 placements, and a writer given more writes
    // only those
    assert_eq!(writer.write_placements(&[placement(); 4097]).unwrap(), 4096);
    assert_eq!(
        file.placements(4096, pictures).unwrap(),
        vec![placement(); 4096]
    );
    assert_eq!(
        file.placements(4097, pictures),
        Err(Refusal::Field("placements"))
    );
    // a frame that does not fit the file's layout reads nothing
    let past = Frame { end: 6, ..f };
    assert_eq!(file.rows(&past), Err(Refusal::Field("frame")));
    // a row the session process spoiled in the file is refused once copied
    let at = file_row_at(layout, 1) + u64::from(records(&span[..2]));
    rustix::io::pwrite(&writer, &(COLS + 1).to_le_bytes(), at).unwrap();
    assert_eq!(file.rows(&f), Err(Refusal::Field(words::ROWS_CELLS)));
}

// A record the session process kept from an earlier frame is written
// again as it is, and reads back as the row it was encoded from; a
// record longer than a slot, or past the area's rows, is not written.
#[test]
fn a_kept_record_is_written_again_as_it_is() {
    let layout = Layout {
        cols: COLS,
        rows: 5,
    };
    let writer = ScreenWriter::new(layout).unwrap();
    let file = ScreenFile::open(rustix::io::dup(&writer).unwrap(), layout).unwrap();
    let mut kept = Vec::new();
    assert!(row().encode_into(&mut kept));
    assert_eq!(kept, row_bytes());
    let bytes = writer.write_records(3, &[&kept, &kept]).unwrap();
    assert_eq!(usize::try_from(bytes).unwrap(), 2 * kept.len());
    let f = Frame {
        first: 3,
        end: 5,
        bytes,
        ..Frame::default()
    };
    assert_eq!(file.rows(&f).unwrap(), vec![row(), row()]);
    let refused = |r: std::io::Result<u32>| r.unwrap_err().kind();
    assert_eq!(
        refused(writer.write_records(3, &[&kept, &kept, &kept])),
        std::io::ErrorKind::InvalidInput
    );
    assert_eq!(
        refused(writer.write_records(5, &[&kept])),
        std::io::ErrorKind::InvalidInput
    );
    // the largest record fits its slot, and one byte more does not
    let mut largest = Vec::new();
    assert!(largest_row(COLS).encode_into(&mut largest));
    let bytes = writer.write_records(0, &[&largest]).unwrap();
    let f = Frame {
        first: 0,
        end: 1,
        bytes,
        ..Frame::default()
    };
    assert_eq!(file.rows(&f).unwrap(), vec![largest_row(COLS)]);
    largest.push(0);
    assert_eq!(
        refused(writer.write_records(0, &[&largest])),
        std::io::ErrorKind::InvalidInput
    );
    // more records than one vectored write takes are all written
    let tall = Layout {
        cols: 1,
        rows: 1500,
    };
    let tall_writer = ScreenWriter::new(tall).unwrap();
    let tall_file = ScreenFile::open(rustix::io::dup(&tall_writer).unwrap(), tall).unwrap();
    let rows: Vec<Row> = (0..1500u32)
        .map(|i| Row {
            cells: vec![Cell {
                content: Content::Char(char::from_u32(0x41 + i % 26).unwrap()),
                ..Cell::default()
            }],
            ..Row::default()
        })
        .collect();
    let records: Vec<Vec<u8>> = rows.iter().map(|r| r.encode().unwrap()).collect();
    let refs: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let f = Frame {
        first: 0,
        end: 1500,
        bytes: tall_writer.write_records(0, &refs).unwrap(),
        ..Frame::default()
    };
    assert_eq!(tall_file.rows(&f).unwrap(), rows);
    // a row that does not fit is not encoded
    let wider = Row {
        cells: vec![Cell::default(); usize::from(COLUMNS_MAX) + 1],
        ..Row::default()
    };
    let mut none = Vec::new();
    assert!(!wider.encode_into(&mut none));
    assert!(none.is_empty());
}

#[test]
fn a_frame_copies_only_the_bytes_its_rows_use() {
    let layout = Layout {
        cols: COLS,
        rows: 5,
    };
    let mut writer = ScreenWriter::new(layout).unwrap();
    let file = ScreenFile::open(rustix::io::dup(&writer).unwrap(), layout).unwrap();
    let short = Row {
        cells: vec![Cell::default(); 1],
        ..Row::default()
    };
    let span = [row(), short.clone(), row()];
    let bytes = write_span(&mut writer, 1, &span);
    // each record follows the one before it, and the frame's bytes are
    // theirs alone, far fewer than the slots of its rows
    assert_eq!(bytes, records(&span));
    let slot = u32::try_from(Row::slot_bytes(COLS)).unwrap();
    assert!(bytes < slot, "{bytes} of {slot}");
    let f = Frame {
        first: 1,
        end: 4,
        bytes,
        ..Frame::default()
    };
    // the bytes past the span's records are not copied
    let past = file_row_at(layout, 1) + u64::from(bytes);
    rustix::io::pwrite(&writer, &[0xff; 64], past).unwrap();
    assert_eq!(file.rows(&f).unwrap(), span.to_vec());
    // the rows' records must take exactly the bytes the frame names: one
    // byte fewer cuts the last record short, and one more is left over
    let fewer = Frame {
        bytes: bytes - 1,
        ..f
    };
    assert_eq!(file.rows(&fewer), Err(Refusal::Field(words::ROWS_ARENA)));
    let more = Frame {
        bytes: bytes + 1,
        ..f
    };
    assert_eq!(file.rows(&more), Err(Refusal::Field(words::ROW_BYTES)));
    // and they lie within the slots of the frame's rows, which the frame's
    // check against the file's layout holds before anything is copied
    let slots = 3 * slot;
    let zeros = vec![0u8; 3 * Row::slot_bytes(COLS)];
    rustix::io::pwrite(&writer, &zeros, file_row_at(layout, 1)).unwrap();
    let blanks = vec![Row::default(); 3];
    let all = Frame { bytes: slots, ..f };
    assert_eq!(file.rows(&all), Err(Refusal::Field(words::ROW_BYTES)));
    let over = Frame {
        bytes: slots + 1,
        ..f
    };
    assert!(!over.fits(&layout));
    assert_eq!(file.rows(&over), Err(Refusal::Field("frame")));
    let rows = Frame {
        bytes: records(&blanks),
        ..f
    };
    assert_eq!(file.rows(&rows).unwrap(), blanks);
    // a span with no rows copies no bytes
    let empty = Frame {
        first: 2,
        end: 2,
        bytes: 1,
        ..Frame::default()
    };
    assert_eq!(file.rows(&empty), Err(Refusal::Field("frame")));
}

#[test]
fn the_rows_above_their_placements_and_the_labels_cross_the_screen_file() {
    let layout = Layout {
        cols: COLS,
        rows: 5,
    };
    let mut writer = ScreenWriter::new(layout).unwrap();
    let file = ScreenFile::open(rustix::io::dup(&writer).unwrap(), layout).unwrap();
    let blank = Row {
        cells: vec![Cell::default(); usize::from(COLS)],
        ..Row::default()
    };
    let above = Row {
        order: None,
        ..row()
    };
    // the area's last slot lies just before the screen's first row
    let last = write_span_above(&mut writer, ABOVE_MAX - 1, std::slice::from_ref(&above));
    let screen = write_span(&mut writer, 0, std::slice::from_ref(&blank));
    let changed = write_span_above(&mut writer, 1, &[above.clone(), blank.clone()]);
    let refused = |r: std::io::Result<()>| r.unwrap_err().kind();
    assert_eq!(
        refused(writer.span_above(ABOVE_MAX).push(&above)),
        std::io::ErrorKind::InvalidInput
    );
    let wider = Row {
        cells: vec![Cell::default(); usize::from(COLS) + 1],
        ..Row::default()
    };
    assert_eq!(
        refused(writer.span_above(0).push(&wider)),
        std::io::ErrorKind::InvalidInput
    );
    assert_eq!(writer.write_placements_above(&[placement(); 2]).unwrap(), 2);
    let labels = [hint(), Hint { col: 0, ..hint() }];
    assert_eq!(writer.write_hints(&labels).unwrap(), 2);

    // the frame names what of the rows above and the tables to read
    let e = Frame {
        above_bytes: changed,
        ..frame()
    };
    // only the changed rows above are read
    assert_eq!(
        file.rows_above(&e).unwrap(),
        vec![above.clone(), blank.clone()]
    );
    let all = write_span_above(
        &mut writer,
        0,
        &[blank.clone(), above.clone(), blank.clone()],
    );
    let all = Frame {
        above_first: 0,
        above_bytes: all,
        ..e
    };
    assert_eq!(
        file.rows_above(&all).unwrap(),
        vec![blank.clone(), above.clone(), blank.clone()]
    );
    let whole = Frame {
        above: ABOVE_MAX,
        above_first: ABOVE_MAX - 1,
        above_end: ABOVE_MAX,
        above_bytes: last,
        ..e
    };
    assert_eq!(file.rows_above(&whole).unwrap(), vec![above.clone()]);
    // writing the rows above leaves the screen's first row as it was
    let first = Frame {
        end: 1,
        bytes: screen,
        ..Frame::default()
    };
    assert_eq!(file.rows(&first).unwrap(), vec![blank.clone()]);
    // the changed rows above take exactly the bytes the frame names,
    // within the slots of their span
    let more = Frame {
        above_bytes: changed + 1,
        ..e
    };
    assert_eq!(
        file.rows_above(&more),
        Err(Refusal::Field(words::ROWS_ABOVES_BYTES))
    );
    let fewer = Frame {
        above_bytes: changed - 1,
        ..e
    };
    assert!(file.rows_above(&fewer).is_err());
    let slots = 2 * u32::try_from(Row::slot_bytes(COLS)).unwrap();
    let over = Frame {
        above_bytes: slots + 1,
        ..e
    };
    assert_eq!(
        file.rows_above(&over),
        Err(Refusal::Field(words::ROWS_ABOVE_CHANGED))
    );
    // the area's last slot holds the largest record, and the area ends
    // where the screen's rows start
    let largest = largest_row(COLS);
    let largest_bytes =
        write_span_above(&mut writer, ABOVE_MAX - 1, std::slice::from_ref(&largest));
    assert_eq!(largest_bytes, slots / 2);
    let whole = Frame {
        above_bytes: largest_bytes,
        ..whole
    };
    assert_eq!(file.rows_above(&whole).unwrap(), vec![largest]);
    assert_eq!(file.rows(&first).unwrap(), vec![blank.clone()]);
    assert_eq!(
        file.placements_above(&e, pictures).unwrap(),
        vec![placement(); 2]
    );
    // the screen's own table is apart from the table of the rows above
    assert_eq!(
        file.placements(2, pictures).unwrap_err(),
        Refusal::Field("picture")
    );
    assert_eq!(file.hints(&e).unwrap(), labels.to_vec());

    // a frame made by hand that names more than the file holds reads
    // nothing
    let past = Frame {
        above_first: 2,
        above_end: 4,
        ..e
    };
    assert_eq!(
        file.rows_above(&past),
        Err(Refusal::Field(words::ROWS_ABOVE_CHANGED))
    );
    let backwards = Frame {
        above_first: 3,
        above_end: 2,
        ..e
    };
    assert_eq!(
        file.rows_above(&backwards),
        Err(Refusal::Field(words::ROWS_ABOVE_CHANGED))
    );
    let past = Frame {
        above: ABOVE_MAX + 1,
        above_first: 0,
        above_end: 1,
        ..e
    };
    assert_eq!(
        file.rows_above(&past),
        Err(Refusal::Field(words::ROWS_ABOVE_CHANGED))
    );
    let past = Frame {
        above_placements: PLACEMENTS_MAX + 1,
        ..e
    };
    assert_eq!(
        file.placements_above(&past, pictures),
        Err(Refusal::Field(words::PLACEMENTS_ABOVE))
    );
    let past = Frame {
        hints: HINTS_MAX + 1,
        ..e
    };
    assert_eq!(file.hints(&past), Err(Refusal::Field(words::LINK_HINTS)));
    // the tables hold 4096 labels, and a writer given more writes only those
    assert_eq!(writer.write_hints(&vec![hint(); 4097]).unwrap(), 4096);
    let full = Frame {
        hints: HINTS_MAX,
        ..e
    };
    assert_eq!(file.hints(&full).unwrap().len(), 4096);
    assert_eq!(
        writer.write_placements_above(&[placement(); 4097]).unwrap(),
        4096
    );

    // a label outside the file's grid is refused
    writer.write_hints(&[Hint { row: 5, ..hint() }]).unwrap();
    assert_eq!(file.hints(&e), Err(Refusal::Field(words::HINTS_ROW)));
}

#[test]
fn an_orders_paragraph_lies_among_the_screens_rows() {
    let layout = Layout {
        cols: COLS,
        rows: 4,
    };
    let mut writer = ScreenWriter::new(layout).unwrap();
    let file = ScreenFile::open(rustix::io::dup(&writer).unwrap(), layout).unwrap();
    let to = |end: u16| {
        let mut r = row();
        r.order.as_mut().unwrap().paragraph = 0..end;
        r
    };
    let f = Frame {
        end: 1,
        bytes: write_span(&mut writer, 0, &[to(4)]),
        ..Frame::default()
    };
    assert_eq!(file.rows(&f).unwrap(), vec![to(4)]);
    write_span(&mut writer, 0, &[to(5)]);
    assert_eq!(file.rows(&f), Err(Refusal::Field(words::ORDERS_PARAGRAPH)));
    // a row above the screen is held to the same rows
    let e = Frame {
        above: 1,
        above_end: 1,
        above_bytes: write_span_above(&mut writer, 0, &[to(5)]),
        ..Frame::default()
    };
    assert_eq!(
        file.rows_above(&e),
        Err(Refusal::Field(words::ORDERS_PARAGRAPH))
    );
    write_span_above(&mut writer, 0, &[to(4)]);
    assert_eq!(file.rows_above(&e).unwrap(), vec![to(4)]);
}

fn file_row_at(layout: Layout, row: u16) -> u64 {
    (file_above_at(layout, ABOVE_MAX) + usize::from(row) * Row::slot_bytes(layout.cols)) as u64
}

fn file_above_at(layout: Layout, row: u16) -> usize {
    // the palette, two tables of 4096 placements, a table of 4096 labels,
    // the table of 64 moves after its head of 4 bytes, then the rows above
    let above_at = Palette::BYTES + 2 * 4096 * Placement::BYTES + 4096 * 16 + 4 + 64 * 8;
    above_at + usize::from(row) * Row::slot_bytes(layout.cols)
}

#[test]
fn the_screen_files_size_follows_its_layout() {
    let layout = Layout { cols: 80, rows: 24 };
    assert_eq!(layout.bytes(), file_row_at(layout, 24));
    // the rows above take 2049 slots whatever the frame holds
    assert_eq!(
        file_row_at(layout, 0) - file_above_at(layout, 0) as u64,
        2049 * Row::slot_bytes(80) as u64
    );
    let largest = Layout {
        cols: COLUMNS_MAX,
        rows: ROWS_MAX,
    };
    assert_eq!(largest.bytes(), file_row_at(largest, ROWS_MAX));
}

// --- the socket ---------------------------------------------------------

fn next(link: &Link) -> Got<FromSession> {
    link.next_from_session().unwrap()
}

#[test]
fn a_message_crosses_the_socket_with_exactly_its_descriptors() {
    let (compositor, session) = Link::pair().unwrap();
    assert!(matches!(next(&compositor), Got::Nothing));

    let layout = Layout { cols: 2, rows: 2 };
    let writer = ScreenWriter::new(layout).unwrap();
    let screen = FromSession::Screen { layout };
    session
        .send_from_session(&screen, Some(writer.as_fd()))
        .unwrap();
    match next(&compositor) {
        Got::Message(Ok((m, Some(fd)))) => {
            assert_eq!(m, screen);
            assert!(ScreenFile::open(fd, layout).is_ok());
        }
        other => panic!("{other:?}"),
    }
    session.send_from_session(&FromSession::Bell, None).unwrap();
    assert!(matches!(
        next(&compositor),
        Got::Message(Ok((FromSession::Bell, None)))
    ));

    // the sender refuses to send a message without its descriptor, or one
    // with a descriptor it does not carry
    assert!(session.send_from_session(&screen, None).is_err());
    assert!(
        session
            .send_from_session(&FromSession::Bell, Some(writer.as_fd()))
            .is_err()
    );

    // the reader refuses them all the same, and hands the descriptors back
    session.send(&screen.encode(), false, None).unwrap();
    match next(&compositor) {
        Got::Message(Err(r)) => {
            assert_eq!(r.why, Refusal::Descriptors(0));
            assert!(r.descriptors.is_empty());
        }
        other => panic!("{other:?}"),
    }
    session
        .send(&FromSession::Bell.encode(), true, Some(writer.as_fd()))
        .unwrap();
    match next(&compositor) {
        Got::Message(Err(r)) => {
            assert_eq!(r.why, Refusal::Descriptors(1));
            assert_eq!(r.descriptors.len(), 1);
        }
        other => panic!("{other:?}"),
    }

    // the other direction, read by the session process
    let paste = ToSession::Paste { bytes: 5 };
    let text = write_sealed("paste", b"hello").unwrap();
    compositor
        .send_to_session(&paste, Some(text.as_fd()))
        .unwrap();
    match session.next_to_session().unwrap() {
        Got::Message(Ok((m, Some(fd)))) => {
            assert_eq!(m, paste);
            assert_eq!(read_sealed(&fd, 5).unwrap(), b"hello");
        }
        other => panic!("{other:?}"),
    }

    // the terminal's settings cross as a sealed record
    let record = settings().encode();
    let given = ToSession::Settings {
        bytes: record.len() as u32,
        recolor: Recolor::Later,
    };
    let file = write_sealed("settings", &record).unwrap();
    compositor
        .send_to_session(&given, Some(file.as_fd()))
        .unwrap();
    match session.next_to_session().unwrap() {
        Got::Message(Ok((m @ ToSession::Settings { bytes, .. }, Some(fd)))) => {
            assert_eq!(m, given);
            let read = read_sealed(&fd, u64::from(bytes)).unwrap();
            assert_eq!(Settings::decode(&read), Ok(settings()));
        }
        other => panic!("{other:?}"),
    }
    assert!(compositor.send_to_session(&given, None).is_err());

    // vtium's note on the overlay row crosses as sealed text, and a note
    // taken away crosses with no file
    let words = "No links are on the screen.".as_bytes();
    let note = ToSession::Note {
        bytes: words.len() as u32,
    };
    let file = write_sealed("note", words).unwrap();
    compositor
        .send_to_session(&note, Some(file.as_fd()))
        .unwrap();
    match session.next_to_session().unwrap() {
        Got::Message(Ok((m, Some(fd)))) => {
            assert_eq!(m, note);
            assert_eq!(read_sealed(&fd, words.len() as u64).unwrap(), words);
        }
        other => panic!("{other:?}"),
    }
    let gone = ToSession::Note { bytes: 0 };
    compositor.send_to_session(&gone, None).unwrap();
    assert!(matches!(
        session.next_to_session().unwrap(),
        Got::Message(Ok((ToSession::Note { bytes: 0 }, None)))
    ));
    assert!(compositor.send_to_session(&note, None).is_err());
}

#[test]
fn a_short_an_empty_or_a_long_message_is_refused_and_a_close_is_told_apart() {
    let (compositor, session) = Link::pair().unwrap();
    for len in [0, 1, SIZE - 1] {
        rustix::net::send(&session, &vec![0; len], rustix::net::SendFlags::empty()).unwrap();
        match next(&compositor) {
            Got::Message(Err(r)) => assert_eq!(r.why, Refusal::Size(len)),
            other => panic!("{len}: {other:?}"),
        }
    }
    rustix::net::send(&session, &[0; SIZE + 1], rustix::net::SendFlags::empty()).unwrap();
    match next(&compositor) {
        Got::Message(Err(r)) => assert_eq!(r.why, Refusal::Truncated),
        other => panic!("{other:?}"),
    }
    drop(session);
    assert!(matches!(next(&compositor), Got::Closed));
}

// A side that sends its last message and closes with the other side's
// messages unread leaves a reset, which Linux reports in front of that
// last message. The message is still read, each way, and then the end.
#[test]
fn the_last_message_in_front_of_a_close_is_read() {
    let drawn = ToSession::Drawn { owed: true };
    let said = from_session_all()
        .into_iter()
        .find(|m| !m.carries_descriptor())
        .unwrap();

    let (compositor, session) = Link::pair().unwrap();
    compositor.send_to_session(&drawn, None).unwrap();
    session.send_from_session(&said, None).unwrap();
    drop(session);
    match compositor.next_from_session().unwrap() {
        Got::Message(Ok((m, None))) => assert_eq!(m, said),
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        compositor.next_from_session().unwrap(),
        Got::Closed
    ));

    let (compositor, session) = Link::pair().unwrap();
    session.send_from_session(&said, None).unwrap();
    compositor.send_to_session(&drawn, None).unwrap();
    drop(compositor);
    match session.next_to_session().unwrap() {
        Got::Message(Ok((m, None))) => assert_eq!(m, drawn),
        other => panic!("{other:?}"),
    }
    assert!(matches!(session.next_to_session().unwrap(), Got::Closed));
}

#[test]
fn a_passed_descriptor_must_be_a_seqpacket_socket() {
    let null = OwnedFd::from(std::fs::File::open("/dev/null").unwrap());
    assert!(Link::passed(null).is_err());
    let (a, _b) = rustix::net::socketpair(
        rustix::net::AddressFamily::UNIX,
        rustix::net::SocketType::STREAM,
        rustix::net::SocketFlags::CLOEXEC,
        None,
    )
    .unwrap();
    assert!(Link::passed(a).is_err());
    let (a, _b) = rustix::net::socketpair(
        rustix::net::AddressFamily::UNIX,
        rustix::net::SocketType::SEQPACKET,
        rustix::net::SocketFlags::CLOEXEC,
        None,
    )
    .unwrap();
    let link = Link::passed(a).unwrap();
    // the end is made non-blocking, so an empty socket reads nothing
    assert!(matches!(next(&link), Got::Nothing));
}

// --- the fuzz target's seeds ---------------------------------------------

/// Every seed of the fuzz target `session`, by its file's name: one of
/// each message's layout, a row, a placement, the palette, a label and
/// the terminal's settings.
fn seeds() -> Vec<(String, Vec<u8>)> {
    let mut seeds = Vec::new();
    for (i, m) in from_session_all().iter().enumerate() {
        seeds.push((format!("from-session-{i:02}"), m.encode().to_vec()));
    }
    for (i, m) in to_session_all().iter().enumerate() {
        seeds.push((format!("to-session-{i:02}"), m.encode().to_vec()));
    }
    seeds.push(("row".into(), row_bytes()));
    seeds.push(("placement".into(), placement().encode()));
    seeds.push(("palette".into(), palette().encode()));
    seeds.push(("hint".into(), hint().encode()));
    seeds.push(("move".into(), a_move().encode()));
    seeds.push(("settings".into(), settings().encode()));
    seeds
}

/// The seeds are what the tests above accept. `VTIUM_SESSION_SEEDS_BLESS=1
/// cargo test -p vtium-session-protocol fuzz_seeds` writes them again.
#[test]
fn the_fuzz_seeds_are_the_accepted_messages() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/seeds/session");
    let bless = std::env::var_os("VTIUM_SESSION_SEEDS_BLESS").is_some();
    let mut names = Vec::new();
    for (name, bytes) in seeds() {
        let path = dir.join(&name);
        if bless {
            std::fs::write(&path, &bytes).unwrap();
        }
        assert_eq!(std::fs::read(&path).unwrap(), bytes, "{name}");
        let accepted = FromSession::decode(&bytes).is_ok()
            || ToSession::decode(&bytes).is_ok()
            || Row::decode(&bytes, COLS).is_ok()
            || Placement::decode(&bytes, pictures).is_ok()
            || Palette::decode(&bytes).is_ok()
            || Hint::decode(&bytes, &HINT_LAYOUT).is_ok()
            || Move::decode(&bytes, &MOVE_LAYOUT).is_ok()
            || Settings::decode(&bytes).is_ok();
        assert!(accepted, "{name}");
        names.push(name);
    }
    let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    on_disk.sort();
    names.sort();
    assert_eq!(on_disk, names, "a seed the tests do not make");
}

#[test]
fn a_placement_and_the_palette_have_exactly_their_size() {
    // zeros past the record, found by the fuzz target: the record has a
    // fixed size, so a longer or shorter one is refused
    let mut long = placement().encode();
    long.extend_from_slice(&[0; 8]);
    assert_eq!(Placement::decode(&long, pictures), Err(Refusal::Size(104)));
    let short = &placement().encode()[..95];
    assert_eq!(Placement::decode(short, pictures), Err(Refusal::Size(95)));
    let mut long = palette().encode();
    long.push(0);
    assert_eq!(
        Palette::decode(&long),
        Err(Refusal::Size(Palette::BYTES + 1))
    );
}
