use std::os::fd::{AsFd, OwnedFd};

use rustix::fs::{MemfdFlags, SealFlags};

use super::*;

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
        button: 3,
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
            kind: TextKind::Font,
            bytes: 0,
        },
        FromSession::Text {
            kind: TextKind::Copied(3),
            bytes: COPY_BYTES_MAX,
        },
        FromSession::Resize { cols: 0, rows: 50 },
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
    ]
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
    bound(d, f, 4, &le16(0), &le16(ROWS_MAX + 1), "first row");
    let from_two = patch(f, 4, &le16(2));
    bound(d, from_two, 6, &le16(ROWS_MAX), &le16(1), "end row");
    bound(d, f, 6, &le16(ROWS_MAX), &le16(ROWS_MAX + 1), "end row");
    bound(d, f, 8, &le16(ROWS_MAX - 1), &le16(ROWS_MAX), "cursor row");
    bound(
        d,
        f,
        10,
        &le16(COLUMNS_MAX - 1),
        &le16(COLUMNS_MAX),
        "cursor column",
    );
    bound(d, f, 12, &[1], &[2], "cursor visible");
    bound(d, f, 13, &[3], &[4], "cursor shape");
    bound(d, f, 13, &[1], &[0], "cursor shape");
    bound(d, f, 14, &[1], &[2], "cursor blink");
    bound(d, f, 15, &[1], &[2], "cursor color");
    bound(d, f, 16, &[0, 0, 0], &[0, 0, 1], "cursor color");
    bound(d, f, 19, &[1], &[2], "cursor direction");
    bound(d, f, 20, &[1], &[2], "reverse video");
    bound(d, f, 21, &[1], &[2], "palette changed");
    // one frame places up to 4096 pictures, vtium-image's own bound
    bound(d, f, 22, &le16(4096), &le16(4097), "placements");
    bound(d, f, 24, &[1], &[2], "hovered link");
    bound(d, f, 25, &le16(0), &le16(1), "hovered link");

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
        "picture width",
    );
    bound(d, p, 8, &le32(1), &le32(0), "picture width");
    bound(
        d,
        p,
        12,
        &le32(PICTURE_SIDE_MAX),
        &le32(PICTURE_SIDE_MAX + 1),
        "picture height",
    );
    // 16384 × 8192 pixels are exactly 512 MiB; one more row passes it
    let wide = patch(p, 8, &le32(16384));
    bound(d, wide, 12, &le32(8192), &le32(8193), "picture size");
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
    bound(d, t, 4, &[3, 1], &[4, 1], "text kind");
    bound(d, t, 4, &[1], &[0], "text kind");
    bound(d, t, 5, &le32(0), &le32(1), "copy id");
    let copied = patch(t, 4, &[3, 1, 0, 0, 0]);
    bound(d, copied, 5, &le32(1), &le32(0), "copy id");
    // a copy's text holds up to 16 MiB
    for (tag, max) in [
        (1, CLIPBOARD_BYTES_MAX),
        (2, FONT_NAME_BYTES_MAX),
        (3, 16 << 20),
    ] {
        let kind = patch(copied, 4, &[tag]);
        let kind = if tag == 3 {
            kind
        } else {
            patch(kind, 5, &le32(0))
        };
        bound(d, kind, 9, &le32(max), &le32(max + 1), "text bytes");
    }

    let rz = FromSession::Resize { cols: 0, rows: 0 }.encode();
    bound(
        d,
        rz,
        4,
        &le16(COLUMNS_MAX),
        &le16(COLUMNS_MAX + 1),
        "columns",
    );
    bound(d, rz, 6, &le16(ROWS_MAX), &le16(ROWS_MAX + 1), "rows");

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
        "blank timeout",
    );
    bound(d, b, 4, &[2], &[3], "blank timeout");
    let none = patch(b, 4, &[0]);
    bound(d, none, 5, &[0], &[1], "blank timeout");
    bound(d, b, 6, &[1], &[2], "blank wake");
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
    bound(d, s, 8, &le32(CELL_MAX), &le32(CELL_MAX + 1), "cell width");
    bound(d, s, 12, &le32(1), &le32(0), "cell height");

    let k = ToSession::Key(key()).encode();
    bound(d, k, 4, &[3], &[4], "key event");
    bound(d, k, 4, &[1], &[0], "key event");
    bound(d, k, 17, &le32(0x10_ffff), &le32(0xd800), "base key");
    bound(d, k, 25, &le32(0), &le32(0x11_0000), "key text");

    let p = ToSession::Pointer(pointer()).encode();
    bound(d, p, 4, &[3], &[4], "pointer action");
    bound(d, p, 5, &[BUTTON_MAX], &[BUTTON_MAX + 1], "button");
    bound(
        d,
        p,
        6,
        &le16(COLUMNS_MAX - 1),
        &le16(COLUMNS_MAX),
        "pointer column",
    );
    bound(d, p, 8, &le16(ROWS_MAX - 1), &le16(ROWS_MAX), "pointer row");
    let wide = u32::from(COLUMNS_MAX) * CELL_MAX;
    bound(d, p, 10, &le32(wide - 1), &le32(wide), "pointer x");
    let tall = u32::from(ROWS_MAX) * CELL_MAX;
    bound(d, p, 14, &le32(tall - 1), &le32(tall), "pointer y");

    let paste = ToSession::Paste { bytes: 0 }.encode();
    // a paste holds up to 16 MiB
    bound(
        d,
        paste,
        4,
        &le32(16 << 20),
        &le32((16 << 20) + 1),
        "paste bytes",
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
        "view scroll",
    );
    bound(
        d,
        v,
        4,
        &(-max).to_le_bytes(),
        &(-max - 1).to_le_bytes(),
        "view scroll",
    );
    bound(
        d,
        v,
        4,
        &(-max).to_le_bytes(),
        &i32::MIN.to_le_bytes(),
        "view scroll",
    );

    let c = ToSession::Copy {
        id: 1,
        what: CopyWhat::Selection,
    }
    .encode();
    bound(d, c, 4, &le32(1), &le32(0), "copy id");
    bound(d, c, 8, &[2], &[3], "copy target");
    bound(d, c, 9, &le16(0), &le16(1), "link number");
}

#[test]
fn a_frame_and_a_pointer_event_fit_their_grid() {
    let layout = Layout { cols: 8, rows: 6 };
    assert!(frame().fits(&layout));
    let mut f = frame();
    f.end = 7;
    assert!(!f.fits(&layout));
    let mut f = frame();
    f.cursor.col = 8;
    assert!(!f.fits(&layout));
    let mut f = frame();
    f.cursor.row = 6;
    assert!(!f.fits(&layout));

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
        Pointer { x: 50, ..pointer() },
        Pointer {
            y: 120,
            ..pointer()
        },
    ] {
        assert!(!p.within(&grid), "{p:?}");
    }
}

// --- rows -------------------------------------------------------------

/// A row of 6 cells: a styled `a`, a wide cluster and its tail, a linked
/// cell, a pad and an empty cell.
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
                ..Cell::default()
            },
            Cell::default(),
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
        arena,
        size: LineSize::DoubleTop,
        wrapped: true,
        selection: 1..6,
    }
}

const COLS: u16 = 6;
// where the parts of `row()`'s record start
const CELLS_AT: usize = 16;
const STYLES_AT: usize = CELLS_AT + 6 * 8;
const LINKS_AT: usize = STYLES_AT + 2 * 16;
const ARENA_AT: usize = LINKS_AT + 2;

fn row_bytes() -> Vec<u8> {
    row().encode().unwrap()
}

fn set(mut bytes: Vec<u8>, at: usize, with: &[u8]) -> Vec<u8> {
    bytes[at..at + with.len()].copy_from_slice(with);
    bytes
}

fn row_refused(bytes: &[u8], field: &str) {
    match Row::decode(bytes, COLS) {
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

    // the largest record a row of each width can have fills its slot
    for cols in [1, 80, COLUMNS_MAX] {
        let n = usize::from(cols);
        let full = Row {
            cells: vec![Cell::default(); n],
            styles: vec![Style::default(); n],
            links: vec![0; n],
            arena: vec![0; n * ARENA_BYTES_PER_CELL],
            ..Row::default()
        };
        assert_eq!(full.encode().unwrap().len(), Row::slot_bytes(cols));
    }
}

#[test]
fn a_row_must_have_exactly_the_screens_columns() {
    let bytes = row_bytes();
    assert!(Row::decode(&bytes, COLS).is_ok());
    assert_eq!(
        Row::decode(&bytes, COLS + 1),
        Err(Refusal::Field("row's cells"))
    );
    assert_eq!(
        Row::decode(&bytes, COLS - 1),
        Err(Refusal::Field("row's cells"))
    );
    // a record cut short is refused, whatever field it cuts
    assert!(Row::decode(&bytes[..bytes.len() - 1], COLS).is_err());
}

#[test]
fn a_rows_tables_are_bounded_by_its_cells() {
    let le16 = |v: u16| v.to_le_bytes().to_vec();
    let le32 = |v: u32| v.to_le_bytes().to_vec();
    row_refused(&set(row_bytes(), 2, &le16(COLS + 1)), "row's styles");
    row_refused(&set(row_bytes(), 4, &le16(COLS + 1)), "row's links");
    let arena_max = u32::from(COLS) * ARENA_BYTES_PER_CELL as u32;
    // a record long enough for the arena it names, so only the bound refuses it
    let mut past = set(row_bytes(), 8, &le32(arena_max + 1));
    past.resize(ARENA_AT + arena_max as usize + 1, 0);
    row_refused(&past, "row's arena");
    // the bound itself reads, as far as the record's bytes go
    let mut long = set(row_bytes(), 8, &le32(arena_max));
    long.resize(ARENA_AT + arena_max as usize, 0);
    long[ARENA_AT..ARENA_AT + 4].copy_from_slice(&row_bytes()[ARENA_AT..]);
    assert!(Row::decode(&long, COLS).is_ok());

    let too_many = Row {
        styles: vec![Style::default(); 7],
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
    row_refused(&set(row_bytes(), CELLS_AT + 4, &le16(3)), "cell's style");
    // cell 3 names link 1 of 1
    row_refused(
        &set(row_bytes(), CELLS_AT + 3 * 8 + 6, &le16(2)),
        "cell's link",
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
}

#[test]
fn each_cells_content_word_is_checked() {
    // a bit past the width set
    row_refused(&set(row_bytes(), CELLS_AT + 3, &[1]), "cell");
    // a surrogate is no character
    row_refused(
        &set(row_bytes(), CELLS_AT, &0xd800u32.to_le_bytes()),
        "cell",
    );
}

#[test]
fn each_wide_cell_has_its_tail_beside_it() {
    let narrow = 0u32.to_le_bytes();
    let wide = (u32::from('w') | (1 << 22)).to_le_bytes();
    let tail = (2u32 << 22).to_le_bytes();
    // a wide cell whose tail is gone
    row_refused(&set(row_bytes(), CELLS_AT + 2 * 8, &narrow), "wide cell");
    // a tail with no wide cell before it
    row_refused(&set(row_bytes(), CELLS_AT + 8, &narrow), "wide cell");
    row_refused(&set(row_bytes(), CELLS_AT, &tail), "wide cell");
    // a wide cell in the last column, with no room for its tail
    row_refused(&set(row_bytes(), CELLS_AT + 5 * 8, &wide), "wide cell");
}

#[test]
fn a_rows_header_fields_are_bounded() {
    let le16 = |v: u16| v.to_le_bytes();
    row_refused(&set(row_bytes(), 6, &[4]), "line size");
    row_refused(&set(row_bytes(), 7, &[2]), "wrapped");
    assert!(Row::decode(&set(row_bytes(), 14, &le16(COLS)), COLS).is_ok());
    row_refused(&set(row_bytes(), 14, &le16(COLS + 1)), "selection end");
    // a selection that ends before it starts
    let ends_at_three = set(row_bytes(), 14, &le16(3));
    assert!(Row::decode(&set(ends_at_three.clone(), 12, &le16(3)), COLS).is_ok());
    row_refused(&set(ends_at_three, 12, &le16(4)), "selection end");
    row_refused(&set(row_bytes(), 12, &le16(COLS + 1)), "selection start");
}

#[test]
fn each_style_is_checked() {
    let at = STYLES_AT;
    // a color's tag past 2, and a byte its tag does not use
    row_refused(&set(row_bytes(), at + 3, &[3]), "foreground");
    row_refused(&set(row_bytes(), at + 1, &[1]), "foreground");
    row_refused(&set(row_bytes(), at + 4 + 3, &[0]), "background");
    row_refused(&set(row_bytes(), at + 8 + 3, &[3]), "underline color");
    row_refused(&set(row_bytes(), at + 8, &[1]), "underline color");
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
    bad(Placement { row: -65_536, ..p }, "placement row");
    ok(Placement {
        row: i32::from(ROWS_MAX) - 1,
        ..p
    });
    bad(
        Placement {
            row: i32::from(ROWS_MAX),
            ..p
        },
        "placement row",
    );
    bad(
        Placement {
            col: COLUMNS_MAX,
            ..p
        },
        "placement column",
    );
    bad(Placement { cols: 0, ..p }, "placement columns");
    bad(Placement { rows: 0, ..p }, "placement rows");
    bad(Placement { cell_width: 0, ..p }, "cell width");
    bad(
        Placement {
            cell_height: CELL_MAX + 1,
            ..p
        },
        "cell height",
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
        "drawn size",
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

#[test]
fn a_frame_crosses_the_screen_file() {
    let layout = Layout {
        cols: COLS,
        rows: 5,
    };
    let writer = ScreenWriter::new(layout).unwrap();
    let seals = rustix::fs::fcntl_get_seals(&writer).unwrap();
    assert!(seals.contains(SealFlags::SHRINK | SealFlags::GROW | SealFlags::SEAL));
    assert!(!seals.contains(SealFlags::WRITE));
    let blank = Row {
        cells: vec![Cell::default(); usize::from(COLS)],
        ..Row::default()
    };
    for i in 0..5 {
        writer.write_row(i, &blank).unwrap();
    }
    writer.write_row(2, &row()).unwrap();
    writer.write_row(3, &row()).unwrap();
    writer.write_palette(&palette()).unwrap();
    assert_eq!(writer.write_placements(&[placement(); 2]).unwrap(), 2);
    // a row past the screen, or of another width, is not written
    let refused = |r: std::io::Result<()>| r.unwrap_err().kind();
    assert_eq!(
        refused(writer.write_row(5, &row())),
        std::io::ErrorKind::InvalidInput
    );
    assert_eq!(
        refused(writer.write_row(0, &Row::default())),
        std::io::ErrorKind::InvalidInput
    );

    let fd = rustix::io::dup(&writer).unwrap();
    let file = ScreenFile::open(fd, layout).unwrap();
    let f = Frame {
        first: 1,
        end: 4,
        cursor: Cursor::default(),
        ..Frame::default()
    };
    assert_eq!(file.rows(&f).unwrap(), vec![blank.clone(), row(), row()]);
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
    let at = file_row_at(layout, 3);
    rustix::io::pwrite(&writer, &(COLS + 1).to_le_bytes(), at).unwrap();
    assert_eq!(file.rows(&f), Err(Refusal::Field("row's cells")));
}

fn file_row_at(layout: Layout, row: u16) -> u64 {
    // the palette, then a table of 4096 placements
    let rows_at = Palette::BYTES + 4096 * Placement::BYTES;
    (rows_at + usize::from(row) * Row::slot_bytes(layout.cols)) as u64
}

#[test]
fn the_screen_files_size_follows_its_layout() {
    let layout = Layout { cols: 80, rows: 24 };
    assert_eq!(layout.bytes(), file_row_at(layout, 24));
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
/// each message's layout, a row and a placement.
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
            || Palette::decode(&bytes).is_ok();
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
