# vtium-broker-protocol fuzz target

A cargo-fuzz target in its own workspace, so the main workspace and CI never build it or pull `libfuzzer-sys`. The broker runs as root and reads every message the drawer sends, so the reader of those messages runs under fuzzing (ADR-1400 D4). The readers are in this crate's `src/messages.rs` and `src/wire.rs`, and the target depends on the crate. Run the target on nightly from this directory: `cargo +nightly fuzz run protocol corpus/protocol seeds/protocol`. Your own corpus directory comes first and the seeds after it.

From the repository's root, `make fuzz FUZZ_TARGETS=vtium-broker-protocol:protocol` runs the target from a fresh corpus outside the repository, with the seeds copied in. It appends a row to `runs.tsv`, which records how long each run lasted, against which commit, and what it found.

| Path | What it is |
|---|---|
| `fuzz_targets/protocol.rs` | Any input as a request from the drawer and as an order from the broker: no panic, and every message either reader accepts encodes back to the same bytes. The answer that the broker gives a refused request is an order the drawer accepts. |
| `seeds/protocol/` | Whole messages to start from, at least one of each kind of request and order, and more where a kind has several layouts: a pty refused and one passed with its master, and each answer about a trial, from its drawn notice to a count that timed out, a candidate not tried and one the drawer runs already. The unit test `the_fuzz_seeds_are_accepted_messages` checks that each one is accepted, and `each_kind_of_message_has_a_fuzz_seed` that every kind either reader takes has a seed, so a kind added later needs one. |
| `Cargo.toml`, `Cargo.lock` | The fuzz crate and its pinned dependencies. |
| `.gitignore` | Leaves out `target`, `corpus`, `artifacts` and `coverage`. |
