//! Any input as a state file, which a running vtium writes in its VT's
//! run directory and `vtium status` and vtium-config read.
//!
//! Under the privilege split the drawing process sends the file's text,
//! and the root process reads it before it writes the file as root, so
//! the reader takes text from a process that may be compromised, and must
//! never panic. The target also checks that a state the reader accepts
//! writes a file of one line that holds no raw control or direction
//! override and reads back as the same state, and that any JSON value the
//! reader accepts writes text that reads back as the same value.
//!
//! References:
//! - ADR-1401 D12: the state file and what it holds.
//! - ADR-1400 D4: the root process checks what the drawing process sends before it acts on it.
#![no_main]

use libfuzzer_sys::fuzz_target;
use vtium_settings::state::{BYTES_MAX, State, Value, printable};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    if let Some(value) = Value::parse(text) {
        let written = value.to_string();
        assert_eq!(Value::parse(&written).as_ref(), Some(&value), "{written}");
        assert_eq!(printable(&written), written, "a raw control in {written:?}");
    }
    if let Ok(state) = State::read(text) {
        let json = state.json();
        assert_eq!(json.lines().count(), 1, "{json:?}");
        let line = json.trim_end_matches('\n');
        assert_eq!(printable(line), line, "a raw control in {json:?}");
        if json.len() <= BYTES_MAX {
            assert_eq!(State::read(&json).as_ref(), Ok(&state), "{json}");
        }
    }
});
