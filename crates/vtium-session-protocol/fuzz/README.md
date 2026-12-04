# vtium-session-protocol fuzz target

A cargo-fuzz target in its own workspace, so the main workspace and CI never build it or pull `libfuzzer-sys`. The compositor reads every message, row, placement and palette that a session process sends, so those readers run under fuzzing (ADR-1400 D4). It also reads the labels of link hints. A session process reads every message the compositor sends and the terminal's settings, so those readers run too. The readers are in this crate's `src/messages.rs`, `src/row.rs`, `src/screen.rs`, `src/settings.rs`, `src/fields.rs` and `src/wire.rs`, and the target depends on the crate. Run the target on nightly from this directory: `cargo +nightly fuzz run session corpus/session seeds/session`. Your own corpus directory comes first and the seeds after it.

From the repository's root, `make fuzz FUZZ_TARGETS=vtium-session-protocol:session` runs the target from a fresh corpus outside the repository, with the seeds copied in. It appends a row to `runs.tsv`, which records how long each run lasted, against which commit, and what it found.

| Path | What it is |
|---|---|
| `fuzz_targets/session.rs` | Any input fed to every reader: no panic, and whatever a reader accepts encodes back to the same bytes. The readers take it as a message either way, a row whose record names its own cells, on a screen as wide as its cells and on the widest screen, a placement, the palette, a label of link hints, and the terminal's settings. |
| `seeds/session/` | Whole inputs to start from: one of each message's layout in each direction, a row with a cluster, a wide cell, styles, a link, a fill, a selection, a sized run and an order. There is also a placement, a palette, a label and a record of the terminal's settings. The unit test `the_fuzz_seeds_are_the_accepted_messages` checks that each one is accepted, and `VTIUM_SESSION_SEEDS_BLESS=1` makes the test write them again. |
| `Cargo.toml`, `Cargo.lock` | The fuzz crate and its pinned dependencies. |
| `.gitignore` | Leaves out `target`, `corpus`, `artifacts` and `coverage`. |
