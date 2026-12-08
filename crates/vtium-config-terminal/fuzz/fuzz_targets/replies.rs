//! Any bytes as what the terminal sends while vtium-config waits for the
//! replies to a batch, read by the reply reader in the reads the input
//! picks.
//!
//! The terminal's bytes are untrusted, so the reader must never panic,
//! however the reads cut them. The first byte picks the reads: each later
//! byte whose low bit the first byte's bits mark ends a read. The reader
//! holds a reply cut by a read until the rest arrives, so the replies of
//! one read equal the replies of one read per byte, for any input shorter
//! than the bound past which the reader drops a sequence that never ends.
//!
//! References:
//! - ADR-1407 D5 and D6: the probe reads the terminal's replies, DA1's
//!   parameters and XTGETTCAP's replies included.
#![no_main]

use libfuzzer_sys::fuzz_target;
use vtium_config_terminal::reply::{Heard, Reader, STRING_MAX};

/// Every reply in `bytes`, read in the reads `cut` picks.
fn read(bytes: &[u8], cut: u8) -> Vec<Heard> {
    let mut reader = Reader::default();
    let mut heard = Vec::new();
    let mut start = 0;
    for (i, b) in bytes.iter().enumerate() {
        if i + 1 == bytes.len() || (b & 1 == 1 && cut & (1 << (i % 8)) != 0) {
            heard.extend(reader.feed(&bytes[start..=i]));
            start = i + 1;
        }
    }
    heard
}

fuzz_target!(|data: &[u8]| {
    let Some((&cut, bytes)) = data.split_first() else {
        return;
    };
    let heard = read(bytes, cut);
    if bytes.len() <= STRING_MAX {
        let mut reader = Reader::default();
        let mut each = Vec::new();
        for b in bytes {
            each.extend(reader.feed(std::slice::from_ref(b)));
        }
        assert_eq!(heard, each, "{bytes:?}");
        assert_eq!(heard, Reader::default().feed(bytes), "{bytes:?}");
    }
});
