<!-- Generated from ADR-1000's features table and crates/vtium-term/src/terminal/sequences.rs by the test generated_documents_of_the_sequences_match_the_tables. VTIUM_TERM_BLESS=1 cargo test -p vtium-term generated_documents rewrites it. -->

# SGR 7 and 27: inverse

| Sequence | What it does |
|---|---|
| `CSI 7 m` | inverse |
| `CSI 27 m` | not inverse |

## Parameters

- `Pm`: One or more SGR codes separated by `;`. vtium applies them in order, so `CSI 1 ; 4 m` sets bold and underline. The default is 0, which resets every attribute.

## What vtium does

vtium draws inverse text with its foreground and background colors swapped.

## Status

- **Status:** supported. vtium implements this as the specifications below define it.
- **Why:** programs highlight a selection or a status bar with it.
- **Specifications:** [xterm's control sequences](https://invisible-island.net/xterm/ctlseqs/ctlseqs.html)

## Tests

These tests check what vtium does with the sequences on this page.

- `inverse_is_set_and_cleared` in [crates/vtium-term/tests/sgr.rs](https://github.com/vtium/vtium/blob/main/crates/vtium-term/tests/sgr.rs)
- [tools/conformance/corpus/cases/colour-resolve.bin](https://github.com/vtium/vtium/blob/main/tools/conformance/corpus/cases/colour-resolve.bin)
- [tools/conformance/corpus/cases/sgr-basic.bin](https://github.com/vtium/vtium/blob/main/tools/conformance/corpus/cases/sgr-basic.bin)

## Where to read more

To follow the work on this row, see issue [#12](https://github.com/vtium/vtium/issues/12).

To read why vtium does what it does here, see [ADR-1000, "The target set"](../architecture/term/ADR-1000-the-modes-and-features-vtium-supports.md#the-target-set).
