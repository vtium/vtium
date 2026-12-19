# vtium-term fuzz targets

Two cargo-fuzz targets in their own workspace, so the main workspace and CI never build them or pull `libfuzzer-sys`. Run them on nightly from this directory: `cargo +nightly fuzz run screen` or `cargo +nightly fuzz run parts`.

From the repository's root, `make fuzz FUZZ_TARGETS=vtium-term:screen` runs a target from a fresh corpus outside the repository. It appends a row to `runs.tsv`, the record of how long each run lasted, against which commit, and what it found.

| Path | What it is |
|---|---|
| `fuzz_targets/screen.rs` | Any input, parsed by `vtium-parse` into the screen: no panic, and the input cut where its third byte says gives the screen, the replies and the drawn frame it gives whole. While the host holds the replies, the input gives the same screen, and the release gives the same replies. Its first two bytes pick the screen's size. Drawing the frame runs each paragraph through the bidirectional algorithm, and the target maps a pointer back to its logical cell on every row (ADR-1004 D8, D10). |
| `fuzz_targets/parts.rs` | Lines and drawing orders built from parts (ADR-1400 D4). An even first byte reads the rest as a stream. Every line of its screen and scrollback comes back from its parts and draws every cell as it did, and the frame's order comes back too, so no line a terminal holds is refused. An odd first byte reads the rest as a line's parts and a row's order. Refused parts change nothing. Taken parts build a line that reads every cell, gives back its compact parts and takes the line's own edits with no panic. |
| `seeds/parts/` | The parts target's seeds: streams of styles and links, clusters and wide characters, sized runs, line sizes and right-to-left text on a screen of 24 by 6, and one line's parts with a cluster, a wide character, a style and a link. |
| `seeds/screen/` | The screen target's seeds, which `make fuzz` copies into a fresh corpus: the streams of vtium's own replay cases for left and right margins (`tools/conformance/corpus/cases/margins-*.bin`), each after three bytes that pick a screen of 10 by 5 and a cut at byte 60, so a run of 60 s starts inside DECSLRM, the editing functions and the column functions. |
| `Cargo.toml`, `Cargo.lock` | The fuzz crate and its pinned dependencies. It builds vtium-term with the `bidi` feature, so the target reaches the paragraph properties, the modes and controls that set them, and the frame's order with the guarded call into unicode-bidi (ADR-1004 D13, D14). |
| `.gitignore` | Leaves out `target`, `corpus`, `artifacts` and `coverage`. |
