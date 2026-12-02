# vtium-session-protocol fuzz target

A cargo-fuzz target in its own workspace, so the main workspace and CI never build it or pull `libfuzzer-sys`. The compositor reads every message, row, placement and palette that a session process sends, so those readers run under fuzzing (ADR-1400 D4). The readers are in this crate's `src/messages.rs`, `src/row.rs`, `src/screen.rs`, `src/fields.rs` and `src/wire.rs`, and the target depends on the crate. Run the target on nightly from this directory: `cargo +nightly fuzz run session corpus/session seeds/session`. Your own corpus directory comes first and the seeds after it.

From the repository's root, `make fuzz FUZZ_TARGETS=vtium-session-protocol:session` runs the target from a fresh corpus outside the repository, with the seeds copied in. It appends a row to `runs.tsv`, which records how long each run lasted, against which commit, and what it found.

| Path | What it is |
|---|---|
| `fuzz_targets/session.rs` | Any input as a message from a session process, as a message from the compositor, as a row whose record names its own cells, as a placement, and as the palette: no panic, and whatever a reader accepts encodes back to the same bytes. |
| `seeds/session/` | Whole inputs to start from: one of each message's layout in each direction, a row with a cluster, a wide cell, styles, a link and a selection, a placement, and a palette. The unit test `the_fuzz_seeds_are_the_accepted_messages` checks that each one is accepted, and `VTIUM_SESSION_SEEDS_BLESS=1` makes the test write them again. |
| `Cargo.toml`, `Cargo.lock` | The fuzz crate and its pinned dependencies. |
| `.gitignore` | Leaves out `target`, `corpus`, `artifacts` and `coverage`. |
