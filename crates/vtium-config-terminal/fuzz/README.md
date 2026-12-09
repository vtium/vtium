# vtium-config-terminal fuzz target

A cargo-fuzz target in its own workspace, so the main workspace and CI never build it or pull `libfuzzer-sys`. The terminal's bytes are untrusted, and the reply reader reads every byte the terminal sends while vtium-config waits for the replies to a batch: the probe's, `use-frit`'s and `preview`'s. So the reader runs under fuzzing. The target depends on this crate. Run it on nightly from this directory: `cargo +nightly fuzz run replies corpus/replies seeds/replies`. Your own corpus directory comes first and the seeds after it.

From the repository's root, `make fuzz FUZZ_TARGETS=vtium-config-terminal:replies` runs the target from a fresh corpus outside the repository, with the seeds copied in. It appends a row to `runs.tsv`, which records how long each run lasted, against which commit, and what it found.

| Path | What it is |
|---|---|
| `fuzz_targets/replies.rs` | Any bytes as what the terminal sends, read by `reply::Reader` in reads that the input's first byte cuts. The target checks that nothing panics, and that one read, the reads the input cuts and one read per byte give the same replies. It reaches the string replies, DCS, OSC and APC, with XTVERSION's text and XTGETTCAP's names in hex, DA1's parameters, XTWINOPS 14's text area, keys and other sequences dropped among them, and an ESC that cancels a sequence. |
| `seeds/replies/` | vtium's answer to the probe's first batch, another terminal's answers to both batches, and replies among typed keys. |
| `runs.tsv` | One row for each run of `make fuzz`. |
| `Cargo.toml`, `Cargo.lock` | The fuzz crate and its pinned dependencies. |
| `.gitignore` | Leaves out `target`, `corpus`, `artifacts` and `coverage`. |
