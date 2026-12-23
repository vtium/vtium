# testcases

vtium's test repository: the visual test cases that every tier runs, each kept once. A test case is a fixture, the bytes a test writes to the terminal, with its title, the requirements it verifies, its expected result and what a failure looks like. ADR-1503 D11 decides that vtium keeps one such repository, and ADR-1517 D5 makes the test card's 38 tests its first test cases.

| Path | What it is |
|---|---|
| `cases/cases.list` | The test cases in the order every tier runs them, one id a line. |
| `cases/GROUP/NAME.testcase` | One test case. Its id is its path under `cases/` without the extension, such as `attributes/strike`. |
| `src/lib.rs` | The library: it reads the files, refuses a malformed one, and places a fixture on a grid. |
| `build.rs` | Compiles the files that `cases.list` names into the library, so a binary built from it reads no file at run time. |
| `baselines/tier1/VIEW/ID.txt` | Tier 1's state baselines of each test case, one for each view of the terminal's state that tier 1 compares for it, such as `screen` and `frame`. `make conformance-testcases-write` writes those a test case lacks. |
| `baselines/tier2/CONFIGURATION/ID.ppm` | Tier 2's image baselines of each test case, one for each test configuration it runs in. `make tier2-record` draws those a test case lacks. |
| `baselines/tier1/unapproved.tsv`, `baselines/tier2/unapproved.tsv` | The baselines of each store that are not yet approved. A tier 1 row names a test case by its id, and a tier 2 row names it as `CONFIGURATION/ID`. |

```
cargo test -p vtium-testcases   # parse every committed test case, and check the parser's refusals
```

## A test case's file

A file is plain text. It starts with its fields, one a line as `NAME: VALUE`, then a line `fixture:` and the fixture's rows. A line that starts with `#` is a comment, and blank lines are ignored.

```
title: Strike, SGR 9, ended by 29
covers: sgr.strike
expected: A line through the middle of each struck run, in the text's color.
fail: No strike, a strike off the middle or in another color, or plain struck.
size: 40x4
fixture:
1 \e[90m9 wide    \e[m\e[9m中文 日本語
4 \e[90m9, 29     \e[m\e[9mstruck\e[29m plain
```

| Field | What it holds |
|---|---|
| `title` | The words a run view draws above the fixture, which name the test case for the tester. |
| `covers` | The requirements the test case verifies, parted by commas: a row of ADR-1000's tables by its id, such as `sgr.strike` or `DEC-5`, or a numbered decision of a record, such as `ADR-1004 D6`. `none` marks an orphan test, one that verifies no requirement yet. |
| `expected` | The expected result: what the fixture looks like when vtium draws it right. |
| `fail` | What it looks like when vtium draws it wrong. |
| `size` | The fixture's columns and rows, as `40x4`. |
| `size-reason` | Why the fixture is larger than 40×25. The library refuses a larger fixture that gives no reason. |
| `isolated` | Why the test case runs alone, never beside another: it changes a whole row or the whole screen. |
| `right-edge` | Why the test case judges the grid's right edge. Such a test case runs alone too, with its last column on the grid's last. |
| `configurations` | The test configurations the test case runs in, parted by commas, when it runs in fewer than all. |
| `configurations-reason` | Why it runs only in those. |

The first five fields are in every test case. Each field is named once, and an optional field is named only where it applies. A test case runs in every test configuration unless it names `configurations`.

### Configuration names

A configuration name names one test configuration of a tier, and the tiers share one set of names. Tier 2's configurations are the rows of `tools/tier2/configurations.tsv`, such as `unifont` and `outline`. The VT review's are its font sets, the files `tools/vt/sections/frits/<name>.vtfrit`, such as `acceptance-bitmap`. A name means the same in each tier that holds it: tier 2's `acceptance-outline` draws the VT review's font set of that name, from tier 2's own copies of its fonts. The crate's tests fail on a name in `configurations` that is neither tier 2's nor the VT review's. A tier runs a narrowed test case in each of its configurations that the test case names. Tier 2's summary names each test case it draws in none of its configurations, with the test case's reason, and the VT review asks such a test case in each font set it names.

`expected` and `fail` are the test case's acceptance criteria. Its verification step is the one question the VT review asks of it: does the drawing look as `expected` says, and show none of what `fail` names? The tester answers pass, fail or blocked, and may add notes.

### The fixture

Each fixture line is a row, from 1, then one space, then that row's text. A runner moves the cursor to the row's first column with CUP, writes the text, and ends the row with SGR 0, so no row's attributes reach the next. A line that starts with `+` continues the row above it, for a row too long to read on one line. The rows are written in the file's order, and a row may be written twice, as when a test case draws boxes and then copies one of them with DECCRA.

The text is UTF-8, written as it is, apart from these forms:

| Written | Means |
|---|---|
| `\e` | ESC, which starts an escape sequence |
| `\\` | a backslash |
| `\{` | a left brace |
| `\xHH` | the ASCII byte HH, such as `\x0e` for SO or `\x20` for a space |
| `\u{HHHH}` | the character U+HHHH, for one that is hard to see, such as a combining mark or a zero-width joiner |
| `{row N}` | the grid's row, from 1, of the fixture's row N |
| `{col N}` | the grid's column, from 1, of the fixture's column N |

A line may not end in a space, because an editor may remove it. A final space is written `\x20`.

`{row N}` and `{col N}` name a place on the grid in a sequence that takes coordinates, such as DECSTBM's scroll region or DECCRA's rectangle. On a terminal of the fixture's own they are N, and a run view that places the fixture elsewhere adds the fixture's offset.

### What the library refuses

`cases()` parses every committed file, and the crate's tests fail on a malformed one, naming its file and line. The library refuses:

- a field it does not know, a field named twice, or a field with no value;
- a test case without one of the five required fields, at its `fixture:` line;
- a size larger than 40×25 with no `size-reason`, and a `size-reason` for a fixture within 40×25;
- `configurations` without its reason, and `isolated` beside `right-edge`;
- a row outside the fixture's size, a `+` line that continues no row, and a placeholder outside the fixture;
- an escape it does not know, and a line that ends in a space.

The crate's tests also fail on a configuration name that no tier holds (see [Configuration names](#configuration-names)).

The parser cannot measure how wide a row draws, because that needs a terminal. `tools/specimens` draws every fixture on a terminal of its own and fails a test case that draws outside its size.

## The library

```rust
for case in vtium_testcases::cases() {
    let bytes = case.fixture.placed(0, 0); // the bytes for a terminal of the fixture's own
    let (cols, rows) = (case.size.cols, case.size.rows);
}
```

`vtium_testcases::cases()` returns every test case, in the order `cases.list` gives, as a `TestCase` with the fields above; the `covers` field is its `requirements`. `Fixture::placed(top, left)` gives a fixture's bytes with its top left cell on the grid's row `top` and column `left`, each from 0. `placed(0, 0)` gives the bytes for a terminal of the fixture's own size, which a tier that runs one test case at a time writes to a terminal it has just started. A run view places test cases side by side, as `tools/specimens` does, and draws each title above its fixture.

An isolated test case changes what outlives it on a terminal, such as the palette or reverse video for the screen. A tier that runs test cases one after another starts each on a fresh terminal, or sends a reset after it, as `RESET` in `tools/specimens/src/card.rs` does.

## Who reads it

- `tools/specimens` lays out the test cases that run in every configuration as the test card, and draws them for each display profile into `docs/specimens/`. It gives the VT review its questions and screens. `specimens run-view` lays out any test cases side by side on a grid of any size, as a run view.
- Tier 1 writes each fixture and compares the terminal's state against the test case's state baselines.
- Tier 2 draws each test case in each of its test configurations, and compares the drawing against the test case's image baselines.
- Tier 3's showcase draws three of its scenes as run views, whose bytes `specimens run-view` writes, and links each scene to its test cases' requirements.
- The VT review asks one question for each test case. It asks those the card lays out on the card's screens. It asks a test case that narrows its configurations once in each font set it names, alone on the screen (`specimens case`).

## The test cases

The 38 test cases came from the test card's tests, which were blocks of 40×30 cells in `tools/specimens/src/card.rs`. Each keeps what its test checked, and each test's look-for and wrong-looks-like guidance became its `expected` and `fail`. Each fixture fits 40×25. Two test cases changed how they are placed:

- `emoji/wide-margin` judges the grid's right edge. As a test, it sat at the foot of the Emoji and scripts block, and its dots ran to the right edge of whatever grid drew it. As a test case it is 40 columns wide, and it runs alone with its last column on the grid's last.
- `screen/wide-margin` does the same, where its dots ran from the grid's left edge to its right one.

On a grid wider than 40 columns, the character that wraps lands at the start of the row below, the grid's first column, so it stands left of the test case.

Twenty-nine more test cases came from 27 pages of the VT review, `tools/vt/sections/`, whose checks each one keeps. They are the attributes `skip-ink`, `script`, `blink` and `rapid-blink`; the fonts `ligatures`, `glyph-fit` and `bitmap-outline`; thirteen languages under `languages/`; six kitty pictures under `pictures/`; and `screen/cursor-shape`, `screen/double-size-scripts` and `screen/double-size-powerline`. A page's checks that differ by font set went to a test case that narrows its configurations to those font sets. `tools/vt/card.map` pairs each page with its test cases, so a pass from before the change compares with a pass after it.

The text cases check where glyphs fit. In `text/ascii`, the underscore and descenders must stay inside the cell (ADR-1302 D3). In `text/latin` and `text/greek-cyrillic`, the accents on Ā and Ў must remain visible even when they extend into the row above (ADR-1306 D2). In `text/symbols`, each arrow and card suit takes one cell (ADR-1200 D21).
