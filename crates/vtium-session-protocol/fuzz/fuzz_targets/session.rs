//! Any input, as every reader the compositor and a session process run
//! on what the other sends: a message from a session process, a message
//! from the compositor, a row of the screen file, a placement, the
//! palette, a label of link hints, a move of rows and the terminal's
//! settings. No input panics a reader, and whatever a reader accepts
//! encodes back to the same bytes, so the reader checked every byte of
//! it.
#![no_main]

use libfuzzer_sys::fuzz_target;

use vtium_session_protocol::{
    COLUMNS_MAX, FromSession, Hint, Layout, Move, Palette, Placement, ROWS_MAX, Row, Settings,
    ToSession,
};

/// The pictures the compositor knows while the target runs: ids below
/// 100, each 640 by 480 pixels.
fn pictures(id: u32) -> Option<(u32, u32)> {
    (id < 100).then_some((640, 480))
}

fuzz_target!(|data: &[u8]| {
    if let Ok(m) = FromSession::decode(data) {
        assert_eq!(m.encode().as_slice(), data);
    }
    if let Ok(m) = ToSession::decode(data) {
        assert_eq!(m.encode().as_slice(), data);
    }
    // a row's record names its own cells first, which the reader then
    // holds to the screen's columns: a screen as wide as the row, and the
    // widest screen, on which the row is a trimmed row of the scrollback
    if let [a, b, ..] = *data {
        for cols in [u16::from_le_bytes([a, b]), COLUMNS_MAX] {
            if let Ok(row) = Row::decode(data, cols) {
                let record = row.encode().expect("an accepted row fits its slot");
                assert!(record.len() <= Row::slot_bytes(cols));
                assert_eq!(Some(record.as_slice()), data.get(..record.len()));
            }
        }
    }
    if let Ok(p) = Placement::decode(data, pictures) {
        assert_eq!(p.encode().as_slice(), data);
    }
    if let Ok(p) = Palette::decode(data) {
        assert_eq!(p.encode().as_slice(), data);
    }
    if let Ok(s) = Settings::decode(data) {
        assert_eq!(s.encode().as_slice(), data);
    }
    // a label is held to the largest grid
    let largest = Layout {
        cols: COLUMNS_MAX,
        rows: ROWS_MAX,
    };
    if let Ok(h) = Hint::decode(data, &largest) {
        assert_eq!(h.encode().as_slice(), data);
    }
    // a move is held to the tallest screen
    if let Ok(m) = Move::decode(data, &largest) {
        assert_eq!(m.encode().as_slice(), data);
    }
});
