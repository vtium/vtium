# alpha.16: the gap-check and the inventory of vtium's tests

This note is a report for the maintainer, not a decision. It holds steps 2 and 3 of alpha.16's plan (vtium/vtium#540). The gap-check reads vtium's tests against the amended records. The inventory lists every test case in every store, grouped by what each one verifies. It ends with the consolidation moves the inventory suggests and the questions that need the maintainer's answer before step 4. The records it reads are [ADR-1503](../architecture/project/ADR-1503-vtium-judges-itself-by-its-own-goldens-and-its-committed-tree-names-no-c-fork.md) D10 and D11, [ADR-1517](../architecture/project/ADR-1517-the-vt-review-asks-its-questions-on-the-test-card-s-screens-and-the-card-s-text-is-colored-by-its-role.md) D5, [ADR-1208](../architecture/font/ADR-1208-vtium-config-s-tui-plays-macros-short-scripts-of-keys-and-checks-in-a-subset-of-vhs-s-tape-format-on-a-scratch-copy-unless-a-live-run-is-asked-for-and-allowed.md), and the notes of 2026-12-10 in [ADR-1000](../architecture/term/ADR-1000-the-modes-and-features-vtium-supports.md), [ADR-1206](../architecture/font/ADR-1206-vtium-config-s-tui-draws-through-ratatui-s-core-and-widgets-over-its-own-terminal-layer-and-each-tab-is-a-module-that-one-navigation-module-and-one-update-loop-connect.md), [ADR-1501](../architecture/project/ADR-1501-the-acceptance-pass-walks-every-visual-page-and-keeps-a-record-of-each-pass.md), [ADR-1504](../architecture/project/ADR-1504-tier-1-scenarios-readable-files-that-each-check-one-behaviour-or-one-capability-played-through-the-replay-interface.md), [ADR-1505](../architecture/project/ADR-1505-verification-runs-at-five-levels-each-with-a-stop-rule-and-a-brief-names-its-level.md) and [ADR-1516](../architecture/project/ADR-1516-vtium-config-s-use-cases-play-as-live-macros-in-tier-3-s-vm-and-the-runner-checks-the-real-console-its-log-and-the-files-after-each-step.md).

The counts were taken on 2026-12-10 at commit 5ba6bc674 of `integration`, with `find`, `grep` and the stores' own lists. Nothing was run but listings.

## Summary

vtium keeps its visual test cases in eight stores, and each tier runs test cases of its own. Tier 1 holds 514 test cases: 164 corpus cases, 204 of vtium's own cases and 146 scenarios. Tier 2 draws 355 screens against 351 image baselines (pixel goldens). Tier 3 keeps 254 image baselines of its own, for 63 screen names across 28 variant directories, beside 16 showcase scenes that no baseline judges. The test card holds 38 test cases, drawn on 9 display profiles and a simulated set into 195 specimen pictures. The VT review asks about 40 pages, the card's 38 test cases and 17 guides. vtium-config keeps 479 text screens as state baselines in 11 directories, beside 29 use cases and 38 macros. About 1,200 visual test cases trace to no requirement in a form a tool can read. They are 218 of tier 1's, all of tier 2's, tier 3's, the card's and the use cases', and vtium-config's 479 text screens. The 40 VT pages are orphans too, though 30 of them name a record in a comment. The inventory finds 22 groups of test cases that share an intent across stores. Of vtium-config's 1,471 integration tests, 195 tests in 16 files reach the macro engine, though two of those files, with 97 tests, mostly drive the TUI's `App` directly. Another 69 test the engine's parser. The other 1,207 tests in 110 files drive vtium-config another way, as do its 507 unit tests. No check reports an orphan test yet, and tier 3 compares with its own baselines, never with tier 2's.

| Store | Test cases | Baselines | Unapproved | Orphans |
|---|---|---|---|---|
| Tier 1 (`tools/conformance`) | 514 | 368 state baselines, 65 transcripts | 80 | 218 |
| Tier 2 (`tools/tier2`) | 355 screens | 351 image baselines, 308 GPU sidecars | 55 | 355 |
| Tier 3 (`tools/tier3`) | 63 screen names, 81 variants | 254 image baselines | 181 | 63 |
| Specimens (`tools/specimens`, `docs/specimens`) | 38 on the card | 195 pictures on 9 profiles and the simulated set | 0 | 38 |
| VT review (`tools/vt`) | 40 pages, 38 card questions, 17 guides | none, 4 pass records | not applicable | 40 |
| vtium-config text screens | 479 | 479 text files | 153 listed | 479 |
| vtium-config use cases and macros | 29 cases, 38 macros | the declared end states | not applicable | 29 |
| Crates' saved outputs | 3 screen digests, 5 pictures, 181 shaping cases | digests, PPMs, shaping tables, sprite and glyph digest tables | 0 | all |

> Note 2026-12-14: the cards of alpha.16's first wave corrected three counts. `digests/screens.tsv` holds 3 screen digests, and its 100 lines were first counted as 100 digests. The shaping cases are kept once, in `crates/vtium-font-helper/tests/harfbuzz/`. Tier 2 has 355 screens, not 317.

## The gap-check

Each row is a statement of the amended records, read against the tests as they are. "Holds" means the tests do what the statement says, "partly" that they do for some stores, and "does not hold" that they do not yet.

| Statement | Verdict | Evidence | What would make it hold |
|---|---|---|---|
| One test repository holds each visual test case once, with its baselines and its links to requirements (ADR-1503 D11). | Does not hold | Eight stores: `tools/conformance/`, `tools/tier2/src/screens/`, `tools/tier3/guest/screens/`, `tools/specimens/src/card.rs`, `tools/vt/sections/`, `crates/vtium-config/tests/screens/`, `crates/vtium-config/tests/scenarios/`, and the tab crates' `tests/snapshots/`. 22 groups of test cases share an intent across them. | The consolidation of step 4: one list of test cases, each a fixture with its title, requirement, expected result and verification steps. |
| Every tier runs the same test cases (D11). | Does not hold | Tier 1 replays `corpus/cases.list` and `vtium/cases.list`. Tier 2 draws `screens::CASES`. Tier 3 runs `guest/screens/*.sh`. The card's fixtures reach only the specimens and the VT review. The use cases are the one set two runners share: the stand-in runner in `crates/vtium-config/tests/scenarios/use_cases.rs` and `tools/tier3/t3_use_cases.py`. | Each tier reads the repository's fixtures: tier 1 replays them, tier 2 draws them, tier 3 plays them in the guest. |
| vtium uses standard testing terms (D11). | Partly | The records carry the table and the dated notes. `tools/AGENTS.md`, the tools' READMEs, the directory names (`golden/`, `goldens/`) and the lists (`provisional.tsv`) keep the earlier words. | Rename in the consolidation's pass, or keep file names and change the prose. See question 9. |
| Tier 1 is a state snapshot test: it writes the fixture's bytes, draws nothing, and compares the grid, the cursor and the replies with the state baseline. | Holds | `conformance` replays each case through `vtium-replay` (`tools/conformance/src/replay.rs`) and judges the screen, frame and display views (`src/runner.rs`). | Nothing for tier 1 itself. |
| Tier 2 draws the fixture in memory in each test configuration and judges the drawing by image comparison. | Partly | Tier 2 draws its own screens through `vtium-render` and compares each with its baseline within its sidecar (`tools/tier2/src/tol.rs`). The GPU path judges 308 screens against the CPU path's drawing. Only 34 screens have a 1-bit twin, and each screen fixes its own display and font. | Tier 2 draws the repository's fixtures, and the configurations become a matrix that each test case runs through. |
| Tier 3 runs the installed binary on DRM in its VM and draws the fixture after a real boot. | Partly | Tier 3 does so for its own scenes (`tools/tier3/README.md`, "Goldens, tolerances and masks"). | Tier 3 plays the repository's fixtures. |
| The VT review is user acceptance testing: the maintainer follows a test case's verification steps and records a test result and notes. | Holds | `make vt-accept` walks the pages and the card's questions (`tools/vt/accept.sh`, `tools/vt/feedback.sh`). The answers y, n, u and s and a comment are recorded in `docs/acceptance/`, 4 pass records so far. | Nothing beyond the renaming. |
| A test case is 40 columns wide and up to 25 rows tall. | Does not hold | Tier 1: 45 of 164 corpus cases run at 80×24, and 3 of vtium's 204 cases exceed the size (`cursor-cnl-cpl-clamp` and `osc-long` at 80×24, `scroll-large-counts` at 3×300). Tier 2: 174 of its 355 screens are wider or taller. Corrected 2026-12-14: the note first said 55 of 93, counting only the screens built with `Screen::new`. The card's blocks are 40×30 cells. Tier 3 scenes and VT pages fill the display. vtium-config's screens are 80×25, 100×30 and 120×32. | Each fixture is rewritten to fit 40×25, or names its reason. Questions 4 and 5 ask about the corpus and vtium-config. |
| A state baseline is written from the specification wherever one exists (D10, D11). | Partly | 166 `.case` files and all 146 scenarios carry a `# spec:` line, and 61 sealed expectations under `vtium/expect/` were written before vtium ran. The 164 corpus baselines were copied from the outputs of the programs vtium began from, and 38 of vtium's `.bin` cases were recorded. | Each corpus case gets a `# spec:` line and a fresh reviewer's check of its baseline, or a reason why none applies. |
| The maintainer approves each image baseline by eye, and a state baseline climbs D10's ladder. | Partly | `tools/picture-sheet` shows tier 2's, the specimens' and tier 3's baselines. 55 of tier 2's and 181 of tier 3's are unapproved. vtium-config's text screens reach the maintainer through `make tui-shots`, not the picture sheet. | One approval page for every baseline, as ADR-1505's note keeps for the picture sheet. |
| Every test case runs in every test configuration, unless it states a reason. | Does not hold | Configurations are chosen screen by screen. Tier 2's `gpu::waits` gives reasons for screens the GPU path skips, which holds for that one axis. Tier 3's six `2d-*` variants run the same 29 to 33 screens, and its other variants run 1 to 12. The card runs on all 9 profiles. | A configuration list in the repository, and a narrowing field with a reason on each test case. |
| Tier 3 keeps no image baseline of its own and compares its capture with tier 2's, within the declared tolerance. | Does not hold | `tools/tier3/goldens/` holds 254 PNGs. The only reuse is `GOLDENS_OF` in `t3_evaluate.py`, which points `gl-1280x800` at `2d-1280x800`, inside tier 3. Both tiers read the same sidecar format, `max_delta` and `max_pixels` (`tools/tier2/src/tol.rs`, `tools/tier3/t3img.py`), so the tolerance has a declared form. | Tier 2 draws each test configuration that tier 3 runs, and tier 3 crops its capture to the test case's cells before the comparison. Question 6 asks how. |
| vtium-config's text screens join the repository after the image tests. | Not due yet | 479 text baselines in 11 directories, listed under "vtium-config's screens" below. | The step after the image tests. |
| Each test case traces to a requirement: a row of a requirement table or a numbered decision. | Partly | Tier 1: 149 of 166 `.case` files and 64 of 65 behaviour scenarios carry `# covers:`, and the 81 capability scenarios trace through `capabilities.list`. The 162 corpus `.bin` cases, 38 of vtium's `.bin` cases, 17 parser cases and `view-scrollback` carry no link. Tier 2's `Screen` has no requirement field. 37 of tier 3's 71 screen scripts name a record or an issue in a comment. The card's 38 tests and the 29 use cases name none. | A requirement field on every test case. |
| A check fails an orphan test, starting as a report. | Does not hold | `docs/scripts/coverage` checks that each `covers:` tag names a known row and that the `tests` column matches the tags. It does not list visual test cases without a link. | The check reads the repository's links and reports each orphan. |
| The same links list the coverage gaps. | Partly | For code tests it holds: ADR-1000's `tests` column names a test for every supported mode row, and for 132 of the 133 supported feature rows. Visual test cases do not feed it. | The orphan check also writes, for each requirement, the visual test cases that verify it. |
| An unapproved baseline is compared and reported, and fails no run. | Partly | Seven lists do this: tier 1's two, tier 2's, tier 3's, the specimens', `vtium-render`'s pictures and vtium-config's screens. `crates/vtium-config/tests/scenarios/screens.rs` calls its 62 snapshots provisional, but a moved snapshot fails. The tab crates' 252 snapshots fail on any difference, and no list or record shows that the maintainer approved them. | One unapproved state per baseline, kept in one place. Question 8 asks about the 314 snapshots. |
| A baseline commit changes baselines and nothing else. | Holds as a rule | `tools/AGENTS.md` and each store's README state it. No tool checks it. | Nothing is required. A check is possible later. |
| A duplicate is retired only once the baseline of the test case that replaces it is approved. | Not due yet | No consolidation has run. | Step 4 follows it. |
| The test card's test cases each keep one question and trace to a requirement (ADR-1517 D5). | Partly | `specimens questions` gives one question per test, which `tools/vt/card.map` maps back to the 23 pages the card replaced. No test names a requirement. | A requirement on each of the 38 test cases. |
| Each use case is a semi-automated test, and played by tier 3's runner it is an end-to-end system test (ADR-1516's note). | Holds | `tools/use-cases` turns each `.case` into macro lines and commands, which both runners play. | Nothing beyond the link to a requirement. |
| Every vtium-config test is driven through the macro engine, the TUI and the non-interactive commands alike (#540, the maintainer's direction of 2026-12-10). | Does not hold | See "vtium-config and the macro engine" below. 1,207 integration tests and 507 unit tests drive vtium-config another way. The grammar of ADR-1208 D2 has no step that runs a command at the shell, so a macro cannot drive the non-interactive commands today. | Questions 1 to 3. |

## Where the macro engine already drives vtium-config

"Fix it for me" plays a macro in the product. `crates/vtium-config-core/src/fixes/mod.rs` keeps a table of fixes, each with a macro from the 12 `.vtmacro` files beside it. `[f] Fix` hands the problem's `Fix` to the TUI's loop, and `vtium-config-tui/src/player/fix.rs` plays its macro through the `Player` as a second source of events (ADR-1208 D11). `vtium config tui --macro FILE` and `--macro -` play a macro from the command line, on a scratch copy unless the run is live (ADR-1208 D4, D5).

The tests that reach the engine fall into four kinds:

- **The player's own tests** check the engine against the TUI: `vtium-config-tui/tests/player.rs`, `player_choose.rs`, `player_rest.rs` and `player_scroll.rs` (52 tests), and the parser's 69 tests in `crates/vtium-config-macro/tests/`.
- **Macro test cases** play a macro and check where it ends. `vtium-config-tui/tests/fix.rs` and `vtium-config/tests/scenarios/fixes.rs` play the 12 fix macros. `vtium-config/tests/scenarios/macros/` holds 3 macros and `vtium-config-tui/tests/macros/` 3 more. `vtium-config/tests/doc_scenarios.rs` plays the 8 tapes of `docs/scenarios/`, and `tools/tui-review/tests/book.rs` the 8 chapter macros of `tools/tui-review/book/`.
- **The use cases**: 29 `.case` files under `crates/vtium-config/tests/scenarios/cases/`, whose plans play as macro lines on the real binary over a pty, and whose commands run at the shell. `scenarios/use_cases.rs` holds 11 tests.
- **The binary headless**: `vtium-config/tests/macro_cli.rs` (10 tests) and `scenarios/pairs.rs`.

`vtium-config-tui/tests/app.rs` (54 tests) and `live.rs` (43 tests) name the engine once or twice, and mostly drive the `App` directly.

## The inventory by intent

Each group below gathers the test cases that verify one behaviour, wherever they live. The stores are tier 1 (T1), tier 2 (T2), tier 3 (T3), the VT review's pages (VT) and the test card (card), which the specimens draw and the VT review asks about. Tier 1 drives vtium through the replay interface, and tier 2 through `vtium-render` in memory. Tier 3 runs the installed binary in its VM, and the VT review runs the staged binary on a real VT. T1 keeps state baselines, and T2, T3 and the card keep image baselines. A count is the number of test cases.

### Attributes of text (SGR)

1. **Strike.** T1 scenario `sgr-strike`; T2 `strike`, `strike-unifont`; T3 `strike` in six variants; card `attributes/strike`; `vtium-render`'s strike sprite digests. Trace: T1 only.
2. **Underline styles and colors.** T1 `sgr-underline-styles`, `sgr-underline-colour`, corpus `sgr-underline-extended`; T2 `underline`, `underline-unifont`, `underline-unifont-2x`, `underline-spaces`, `deco-*` (4); T3 `underline-styles`, `underline-colour`; card `attributes/underline-styles`, `attributes/underline-colors`, `attributes/together`; the sprite digests in `crates/vtium-render/tests/digests/cells.tsv`. Trace: T1 only.
3. **Overline.** T1 `sgr-overline`; T2 `overline`, `overline-unifont`; card `escapes/overline`. Trace: T1 only.
4. **Bold, dim, inverse, conceal and blink.** T1 corpus `sgr-basic` and 13 more `sgr-*` cases, scenario `sgr-blink`; T2 `bold*`, `inverse*`, `conceal*`, `rapid-blink-*` (8); card `attributes/each`, `attributes/resets`, `attributes/conceal`, `color/reverse-dim`; VT `35-blink`, `36-rapid-blink`. Trace: T1's scenarios; the corpus cases are orphans.

### Color

5. **16, 256 and 24-bit color and their forms.** T1 corpus `sgr-extended-color`, scenarios `sgr-colon-subparams`, `sgr-truecolor`, 9 capability scenarios `sgr-*`; T3 `colour-forms`, `sgr`; card `color/*` (7). Trace: T1's scenarios.
6. **The palette and color schemes.** T1 scenarios `palette` (behaviour and capability); T2 `palette-*` (16), `scheme-*` (6), `light-theme-1bit`; card `screen/palette-change`. Trace: T1 only.
7. **Ink, the scheme for e-paper.** T2 `ink-*` (4) and the ink screens of `src/screens/ink.rs`; card `screen/ink-scheme`; VT `21-skip-ink`, `62-ink`, `94-ink-move`. Trace: none machine-readable.

### Glyphs vtium draws itself

8. **Box drawing, blocks, braille, legacy computing and Nerd Font symbols.** T2 `box*`, `blocks*`, `mosaic*` (4), `legacy*`, `glyph*`; T3 `boxdraw`, `blocks`, `mosaic`, `legacy-chart`, `legacy-rectangle`; card `sprites/*` (5); tier 3's `showcase-boxes`; `crates/vtium-font/tests/digests/box.tsv`. Trace: none.

### Text in many scripts

9. **CJK, combining marks, emoji and wide characters.** T1 corpus `combining-*`, `cluster-*`, `emoji-*`, `vs16-*`, `vs15-*`, `wide-*`, `width-*` (13), vtium `width-*` (5); T2 `cjk*`, `combining*`, `emoji*` (7), `vs16*` (3), `wide*`; T3 `cjk`, `combining`, `emoji`, `wide-margin`; card `text/*` (6), `emoji/*` (3), `screen/wide-margin`; VT `90-chinese`, `91-japanese`, `92-korean`, `93-emoji-styles`; showcase `showcase-emoji`, `showcase-text`. Trace: T1's tagged cases only.
10. **Scripts that need shaping, and font sets.** T2 `scripts*`, `script-*`, `frit-*` (9), `overhang-*`, `overflow-*`; VT `33-script`, `53-ligatures`, `56-glyph-fit`, `57-bitmap-outline`, `81-english` to `85-russian`, `88-hindi`, `89-thai`; showcase `showcase-scripts`, `showcase-syllables`, `showcase-fonts-*` (4); the shaping table `tests/harfbuzz/cases.tsv` (181 rows) in `crates/vtium-font-helper/` (corrected 2026-12-14: vtium-config's second copy is gone); `crates/vtium-config/tests/shaping.rs`. Trace: none for the visual ones.
11. **Right-to-left text.** T1 vtium `bidi-*` (14, with `golden-display/`), capability `bidi`; T2 `bidi-*` (8) and their 8 1-bit twins; card `screen/bidi`; VT `86-hebrew`, `87-arabic`; `crates/vtium-term/tests/bidi_pictures.rs`. Trace: T1 only.

### Lines and the screen

12. **Double-width and double-height lines.** T1 vtium `line-*` (8), capabilities `decdwl`, `decdhl`, `decswl`; T2 `lines-*` (21), `runs-*` (6); card `screen/double-size`; VT `58-double-size-scripts`; showcase `showcase-double-size`; `crates/vtium-term/tests/line_size_pictures.rs`. Trace: T1 only.
13. **Scroll regions and scrolling.** T1 vtium `margins-*` (8), `scroll-*` (4), corpus `scroll`, `scrollback`; T2 `scroll*`, `slide*`; T3 `s1-scroll`, `flood`, `photo-scroll`; card `screen/scroll-region`. Trace: T1's tagged cases.
14. **Reverse video for the screen.** T1 capability `reverse`; card `screen/reverse-screen`. Trace: T1 only.
15. **Character sets and rectangles.** T1 vtium `charset-*` (8), corpus `dec-*`; card `escapes/charsets`, `escapes/rectangles`. Trace: T1 only.

### Pictures

16. **The kitty graphics protocol.** T1 corpus `kit-*` (50), vtium `kitty-*` (57) and `kit-*` (24), capability `kitty-graphics`; T2 `pictures-kitty*`, `kitty-*` (4); T3 `kitty`, `kitty-files`, `kitty-layers`, `kitty-photo`, `img-kitty`, `img-placeholder`, `img-relative`, `img-animation`, `img-delete`, `img-overwrite`; VT `69-kitty-spec` to `73-kitty-relative` (4), `96-kitty`, `97-kitty-layers`, `98-kitty-png`; `crates/vtium-render/tests/pictures/` (5). Trace: T1's `.case` files. All 65 of vtium's unapproved tier 1 cases are here.
17. **Sixel.** T1 corpus `six-*` (20), vtium `sixel-*` (3), capability `sixel`; T2 `pictures-sixel`; T3 `sixel-*` (9), `mpv-sixel`, `img-sixel`; VT `95-sixel`. Trace: T1's capability only.
18. **iTerm2 and PNG pictures.** T1 vtium `iterm2-*` (10); T3 `img-iterm2`, `img-png`, `photos`; VT `99-iterm2`. Trace: T1 only.

### Links, the pointer and overlays

19. **Links and the pointer.** T1 behaviour scenarios `reply-pointer-*` (5), capability `pointer`, the `link` and `hover` commands; T2 `link-*` (6), `pointer-*` (23); T3 `pointer`; VT `64-look-pointer`, `80-links`; showcase `showcase-pointer`. Trace: T1 only.
20. **Notices, the on-screen display, panic and login screens.** T2 `notice-*` (21), `notices-*`, `osd-*` (15), `panic-*` (7), `login-*` (12); T3 `heads-*` (5 variants), `kmsg-notice`, `images-login-640x480`, `builtin-font`. These have no twin in the card, and they are full-display screens by nature. Trace: none.
21. **Looks, shaders and the frame clock.** T2 `look-*` (13), `shader-*` (9), `ghostty-*`, `clock-*`, the GPU-only cases; T3 `gl-1280x800-ghostty`, `gl-1280x800-clock`; VT `63-vtlook`, `74-looks-sizes`, `76-looks-font-set`. The three VT pages run vtium-config's TUI by hand. Trace: none.

### Input, replies and modes

These verify state, not drawing, and live in tier 1 alone. They are 23 `key-*` behaviour scenarios and 9 capability scenarios, 9 `mouse-*` and 7 capability, 9 `reply-*`, 9 `select-*`, 4 `keypad-*`, 4 `reset-*` and 3 `paste-*`. The capability scenarios for modes and device attributes join them. The VT guides `chords`, `clipboard`, `typepad`, `insert` and `editor` and tier 3's `key-echo` and `usb-keyboards` check the same input on real hardware. vtium-term's 706 code tests cover many of the same ADR-1000 rows through `// covers:` tags. These are not visual test cases, and the inventory lists them as a group so that the consolidation can leave them where they are.

### vtium-config's screens

22. **The TUI's screens as text.** Four stores hold them, all drawn through ratatui's `TestBackend`:

| Store | Files | Drives the TUI by | Approval |
|---|---|---|---|
| `crates/vtium-config/tests/screens/` | 153, of 78 screens at 80×25, 100×30, 120×32 and 79×24 | `Bench::keys` in `tests/screens.rs`, a key script of its own (`Down*15`) sent to `App::event` | all 153 listed as unapproved |
| `crates/vtium-config/tests/scenarios/snapshots/` | 62 nodes, four screens each | the walk's shortest keys (`scenarios/walk.rs`), sent to `App::event` | called provisional, but a difference fails |
| the tab crates' and widgets' `tests/snapshots/` | 252: flow 98, tui 48, looks 30, widgets 24, effects 16, settings 12, help 12, fonts 12 | each tab's `Tab` methods, through each crate's own `tests/common` helpers | a difference fails; no list |
| `crates/vtium-config-core/tests/cards/` | 12 cards at 50 and 80 columns | library calls | a difference fails; no list |

Near-duplicates are common between them. For example, 28 of the 30 rows of `vtium-config-tab-effects/tests/snapshots/effects-list.txt` match `vtium-config/tests/screens/effects-100x30.txt`. The File menu has a screen in three stores: `menu-file.txt` in the widgets crate, `any.menu.file.txt` in the walk's snapshots and `menu-file-*.txt` under `tests/screens/`. The design notes book, `docs/design-notes/vtium-config/`, shows ten chapters of screens. Eight macros under `tools/tui-review/book/` draw the screens of chapters 1 to 5 and 10. Two of them are a second macro for chapter 2 at 80×25 and a live run. `tools/tui-review/tests/book.rs` checks that those chapters still match the TUI.

The macros sit in six folders, one for each purpose, which `MACRO_FOLDERS` in `tools/use-cases/src/case.rs` lists. Two files are named `refuse-builtin.vtmacro`, and they differ on purpose: the copy in `crates/vtium-config/tests/scenarios/macros/` is the macro an acceptance test case plays, and the copy in `crates/vtium-config-tui/tests/macros/` is the one whose key path the player test checks. The third copy, a fuzz seed in `crates/vtium-config-macro/fuzz/seeds/parse/`, is gone (move 12, 2026-12-16).

### vtium-config's tests that drive it another way

These numbers count `#[test]` functions in vtium-config's 12 crates by what a test file uses:

| How the test drives vtium-config | Files | Tests |
|---|---|---|
| Library calls and `Tab` methods, no key path through the `App` | 69 | 615 |
| The binary, by its arguments and its output | 16 | 289 |
| `App::event` with keys, or the `Bench` key script | 15 | 192 |
| The binary on a pty, by bytes (`tui_pty.rs`, `help_pty.rs`, `vtium-config-terminal/tests/probe.rs` and others) | 8 | 86 |
| `App::event` and a pty together | 2 | 25 |
| Unit tests inside `src/` | | 507 |

The exhaustive walk (`scenarios/explore.rs`) and the property test (`scenarios/run.rs`) drive `App::event` too. Their three maps, `map-vtium.tsv`, `map-ops-off.tsv` and `map-other.tsv`, hold 27,781 transitions. ADR-1208 D8 decided that the walk and the explorer stay as they are.

### Stores with no visual test cases of their own

- **Tier 1's pictures** (`tools/tier1-shots`, `make tier1-shots`) draw tier 1's state baselines through the renderer for review. They keep no baseline and judge nothing.
- **The picture sheet** (`tools/picture-sheet`) is the approval page for tier 2's, the specimens' and tier 3's image baselines.
- **The showcase** (`tools/tier3/guest/screens/showcase-*.sh`, 16 scenes) captures pictures for `docs/showcase/`, which no baseline judges. Its scenes repeat groups 8, 9, 10, 12 and 19.
- **The fuzz targets**: 35 targets in 12 crates, with 186 seeds under `fuzz/seeds/`. They keep no baseline, and their results go to each crate's `fuzz/runs.tsv`.
- **The crates' digests**: `crates/vtium-render/tests/digests/screens.tsv` holds 3 screen digests and `cells.tsv` 6,915 sprite digests; `crates/vtium-font/tests/digests/` holds three glyph digest tables. They are unit-level image baselines that tier 2 already overlaps.

## Proposed consolidation moves

Ordered by how much each simplifies:

1. Rewrite the card's 38 fixtures to 40×25 and make them the repository's first test cases (groups 1 to 9 and 11 to 15). Tier 1, tier 2, the specimens and the VT review then all run them.
2. Retire the tier 2 screens in groups 1 to 9 and 11 to 13 that duplicate a card test case, once tier 2's drawing of that test case is approved.
3. Retire tier 3's own baselines of the six `2d-*` variants (about 190 PNGs) once tier 3 compares its crop of each card test case with tier 2's approved baseline.
4. Merge vtium-config's four text-screen stores (479 files) into one set of macro test cases, one per node and size, with one unapproved list.
5. Write each `Bench::keys` script of `tests/screens.rs` and each walk path as a macro; `KeyPath::to_macro` already writes keys as macro text.
6. Merge `tools/conformance/corpus/` and `tools/conformance/vtium/` into one case list with one unapproved list.
7. Add a requirement link to each of tier 1's 218 orphans: `# covers:` lines for the 17 parser cases, and a side table for the 200 `.bin` cases.
8. Add a requirement field to tier 2's `Screen`, tier 3's screen headers, the card's `Test` and the use case format, and fill it.
9. Extend `docs/scripts/coverage` to report every orphan test case, as a report first.
10. Move the VT pages that remain (groups 9, 10 and 16 to 21) into the repository as test cases. Each animating page becomes an isolated test case, and the three Looks pages become semi-automated tests driven by macro. Two pages are test cases now: 69-kitty-spec is `pictures/kitty-spec` and 95-sixel is `pictures/sixel`. Five pages stay VT review pages of their own, as ADR-1517 D1 keeps them, because a test case cannot judge them (decided 2026-12-16). 37-sync judges whole frames over time, and 79-reflow switches the font while it shows. In 62-ink and 94-ink-move the person's keys step the page, and in 80-links the pointer hovers a link. 63-vtlook also stays a page, because it judges a look's motion. Two parts of the move are still to do. 98-kitty-png and 99-iterm2 need the image helper to decode their pictures, so they become test cases once tier 2 has a stand-in for the image helper. 64-look-pointer, 74-looks-sizes and 76-looks-font-set judge vtium-config's screens, so they wait for the VT review to play a macro.
11. Keep one copy of `tests/harfbuzz/`, in a crate that does not build vtium, so the pages job can also run its test (#540's first comments).
12. Keep the macros in one folder per purpose and drop the third copy of `refuse-builtin.vtmacro`.
13. Make the showcase a run view of repository test cases, so its 16 scenes stop restating groups 8 to 12.
14. Settle the 314 vtium-config snapshots that fail on a difference with no approval record, by listing them as unapproved or recording their approval.
15. Fold the seven unapproved lists, in three formats, into one field of each baseline. By 2026-12-16 the lists were 18 files named `unapproved.tsv` in one format, a key and a reason a line, which about nineteen functions parsed. On 2026-12-16 the maintainer chose one shared reader in place of this move. The lists stay where they are, and every tool and test reads them through `tools/unapproved` (the Rust crate vtium-unapproved), and tier 3's Python harness through `tools/tier3/t3_unapproved.py`.

## Open questions for the maintainer

1. The macro grammar has no step that runs a command at the shell, so a macro cannot drive `vtium config apply` or the other non-interactive commands. Should alpha.16 add such a step to the grammar? Or should the use case format, whose plans already mix macro lines and commands, count as the macro engine for those commands?
2. About 1,100 of vtium-config's tests, 615 integration tests and 507 unit tests, call library functions or `Tab` methods and check a value, not a screen or an end state. Does the direction "every vtium-config test is driven through the macro engine" cover them, or only the tests that check a screen or what a person ends with?
3. The exhaustive walk and the property test generate their key sequences. ADR-1208 D8 keeps them as they are. Do they stay outside the macro engine, with only their screens joining the repository as macros?
4. 45 corpus cases run at 80×24, and their streams and baselines assume that size. Do they keep 80×24 with a stated reason, or are they rewritten at 40 columns?
5. vtium-config's screens need 80×25 at least. Do its text screens keep their sizes as test configurations with a stated reason when they join the repository?
6. Tier 3 captures the whole display at its resolution, while tier 2 draws a grid. Should tier 2 draw each tier 3 display configuration whole, or should tier 3 crop its capture to the test case's cells before the comparison?
7. About 50 of tier 3's 81 variants keep no baseline directory, and most of them check seats, power, hand-over and sessions, not pictures. Do they stay outside the repository as end-to-end checks with no fixture?
8. The tab crates' 252 snapshots and the walk's 62 fail on any difference, though ADR-1206 D5 calls the TUI's snapshots provisional until accepted. Are they approved baselines or unapproved ones?
9. Do the files and directories take the new words (`baselines/` for `goldens/`, `unapproved.tsv` for `provisional.tsv`), or does only the prose change?
10. Do `vtium-render`'s and `vtium-font`'s digests stay as unit-level image checks, or are they retired once tier 2 runs the same fixtures?
