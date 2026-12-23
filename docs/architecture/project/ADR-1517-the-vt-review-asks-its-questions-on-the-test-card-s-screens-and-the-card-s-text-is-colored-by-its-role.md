---
contract: adr/v1
kind: decision
verb: change
capability: harness
basis:
  - operator: aaronsb
    level: directed
    said: "'make vt-accept' should begin to use the same pictures/specimens as these, we just add the review to them … this is another card that we should begin to unify specimens with vt-accept"
    via: "the maintainer's notes on the alpha.14 picture sheet, 2026-12-03, as the steering log's decision 279 records them"
  - operator: aaronsb
    level: directed
    said: "I'd like to use a few more colors in our goldens review - the yellow is helpful for identifying a different test in the screen, as well as different shades of color for text for the explanation vs the test article"
    via: "the maintainer's notes on the alpha.14 picture sheet, 2026-12-03, as the steering log's decision 279 records them"
  - operator: aaronsb
    level: directed
    said: "Record now, build in alpha.15"
    via: "the steering session's question tool, 2026-12-03, as the steering log's decision 279 records it"
  - operator: aaronsb
    level: directed
    said: "I'd really like the make vt-accept interface to use the title card as much as possible across the top like we did in the alpha 14 picture sheet screenshots"
    via: "the steering session, 2026-12-03, as the steering log's decision 274 records it"
  - evidence: "Read by this record's agent on 2026-12-03 at integration ec71cbfa5. tools/specimens/src/card.rs writes the test card as five blocks of 40×30 cells (Text, Attributes, Color, Sprites and symbols, Emoji and scripts), each placed with CUP from its own top left. Block 1 opens with the title card: a bold reverse bar ` VTium test card` with the profile's name at the right, three rows of facts with each label plain and each value bold, and a rule of U+2500. Every heading and label inside a block is drawn dim (SGR 2), and dim, bold, reverse and the 16 colors are themselves tests on the Attributes and Color blocks. A grid shorter than 30 rows shows each block in slices cut at the rows that fit (Layout in src/profiles.rs). tools/vt/accept.sh walks 63 pages in tools/vt/sections, each a shell script of at most 17 rows of 80 columns with its `# look-for:` and `# wrong-looks-like:` lines, and opens each page with one bold line `[n/N] name`. tools/tier2 judges 349 goldens, drawn in memory, several in test fonts that exist only in memory (the ink test font, the merged symbol test font, the 8×8 PSF test font)."
  - evidence: "Read in crates/vtium-render/README.md at the same commit: on a 1-bit display a cell's foreground is always its background's opposite, so a foreground color carries nothing there; only a background's luma against 128, reverse video, the selection and the cursor change what a cell shows. A gray panel draws as color and its driver converts each pixel by BT.601 luma, (77r + 150g + 29b) / 256, then keeps the top 2 bits (st7586, gray4) or the top 4 (SSD132x, gray16), as tools/specimens/src/profiles.rs simulates. In the default palette, legacy (crates/vtium-term/src/palette.rs), the default foreground (229, 229, 229) has luma 229, gray4 level 3 and gray16 level 14; color 3 (205, 205, 0) has luma 181, levels 2 and 11; color 8 (127, 127, 127) has luma 127, levels 1 and 7; today's dim label over black (114, 114, 114) has luma 114, levels 1 and 7. Computed by this record's agent."
  - precedent: ADR-1501
  - precedent: ADR-1503
  - precedent: ADR-1505
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "Whole screen"
    via: the steering session, question tool, 2026-12-03
    covers: [what a question shows]
  - operator: aaronsb
    said: "card only. a future issue we can write to move all the higher tier goldens over as sort of an adminstrative change"
    via: the steering session, question tool, 2026-12-03
    covers: [tier 2]
  - operator: aaronsb
    said: "Yes [yellow headings, gray explanations, the test in its own colors]"
    via: the steering session, question tool, 2026-12-03
    covers: [the colors]
  - operator: aaronsb
    said: "Whole screen (Recommended)"
    via: the maintainer, through the question tool in the steering session on 2026-12-08; the option's wording is the steering session's, on what a question shows
    paraphrase: true
    covers: [what a question shows]
  - operator: aaronsb
    said: "Card only (Recommended)"
    via: the maintainer, through the question tool in the steering session on 2026-12-08; the option's wording is the steering session's, on tier 2
    paraphrase: true
    covers: [tier 2]
  - operator: aaronsb
    said: "Yes, that split (Recommended)"
    via: the maintainer, through the question tool in the steering session on 2026-12-08; the option's wording is the steering session's, on the role colors
    paraphrase: true
    covers: [the colors]
  - operator: aaronsb
    said: "In alpha 15, last and alone"
    via: the maintainer's answer on the steering session's question page for alpha.15, 2026-12-07; the option's wording is the steering session's
    paraphrase: true
status: accepted
date: 2026-12-03
deciders:
  - aaronsb
related: [ADR-1516]
---

# ADR-1517: The VT review asks its questions on the test card's screens, and the card's text is colored by its role

## Summary

> Note 2026-12-10: the maintainer decided on 2026-12-09 that vtium's visual tests combine into one test repository, named in standard testing terms (ADR-1503 D11). D5 says what that changes here. The card's tests become test cases of 40 columns and up to 25 rows, the review's questions become their verification steps, and the review is user acceptance testing.

> Note 2026-12-19: On 2026-12-09 the maintainer asked the walk to drive vtium-config and ask what changed. Page 74 starts with the size trial from ADR-1516 D10. The macro player tries the review's own 20 pt look on the VT. The console reverts when the countdown expires or the operator presses Esc. The walk checks the result and asks whether the text changed size and returned intact. The full size picker case still runs in tier 3 with its 24 pt bitmap font and fixed display. The review uses a private draft and never saves it.

> Note 2026-12-19: Pages 64 and 76 use the same live player and private draft. Only live playback calls the helpers that draw previews. One highlights the pointer theme and the other builds a font set. The walk checks which preview opened. The operator judges the pictures. All three pages still offer manual steps.

- **Decided by the maintainer (2026-12-03):** the VT review (`make vt-accept`) shows the same pictures as the specimens, and adds the review's questions to them. The card's text uses more colors: yellow marks where a new test starts on a screen, and the text that explains a test is a different shade from the thing under test. The VT review's pages open with the specimens' title card. This record is written during alpha.14, and the build is alpha.15.
- **This record decides:** the test card becomes the one source of every still picture the review asks about. The card names each of its tests, with a heading, its rows, and the lines that say what right and wrong look like. The review draws the card's screens for the VT's own grid and asks one question for each test, naming it by its yellow heading. Of the review's 63 pages, 23 become tests on the card. Fourteen of them are tests the card already draws, extended with the page's own checks. Three join a new block, and six become screens of their own after the card's blocks. The other 40 stay pages of their own, because what they judge needs a live terminal: time, keys or the pointer, a font set the walk switches to, or pictures. The card's text takes three roles: a heading in palette color 3 (SGR 33), an explanation in palette color 8 (SGR 90), and the thing under test in its own colors or the default ones. No role uses bold, dim, reverse or a background, since each of those is itself a test on the card. The title card is one function in `tools/specimens`, which the card and the walk both call.
- **Trades away:** every specimen moves once, and the maintainer accepts them again, the gray simulations among them. The 23 pages are rewritten to the card's 40 columns, so their labels shorten. On a wide VT a question's screen shows tests it does not ask about. The review run stages one more binary, `specimens`. On a 1-bit display the roles' colors are lost, so the screens read there as they do today, by their layout.
- **One-way?** No. The card and the walk are code, and the committed passes keep their page names, which a map pairs with the card's test names. The cost that cannot be taken back is the maintainer's time to accept the moved specimens.
- **Probes:**
  - *Not confident (what a question shows):* each question shows the card's whole screen, as the specimens draw it for the VT's grid, and its footer names the one test it asks about by that test's yellow heading. Several questions share one screen. Is that what you want? For: it is the specimens' picture with the review added, as you asked. Against: on a wide VT the screen holds several blocks, and the eye must find the heading among them. The other way shows only the block that holds the test. Lean: the whole screen.
  - *Not confident (tier 2):* the colors by role apply to the test card only. Tier 2's screens keep their bytes, so no tier 2 golden moves. Is that what you want? For: the review shows the card, not tier 2's screens, and moving tier 2's goldens puts pictures on a picture sheet that nothing new asks about. Against: tier 2's pictures on a picture sheet keep today's look, with no yellow headings. Lean: the card only.
  - *Confident (the colors):* yellow, palette color 3, for the heading that starts a test; gray, palette color 8, for the words that explain; the default text color, or the test's own colors, for the thing under test. Is that the split you asked for? Lean: yes.
- **Inversion:** The decision sits between two ends. At one end, the review keeps its own pages and the specimens keep their own card, so one capability is judged in memory in one wording and on hardware in another, and the two drift apart. At the other end, every review page becomes a still picture, and what needs time, keys or a font switch is lost. Here the card holds every still test, and the review's own pages keep what a still picture cannot show.

## Context

vtium is judged by eye in two places. The specimens (`tools/specimens`, `docs/specimens/`) draw vtium's test card in memory for each display profile, from a 1-bit 320×240 panel to a 2560×1440 monitor, and the maintainer accepts each moved screen on a picture sheet (ADR-1503 D10). The VT review's acceptance pass (ADR-1501, `docs/vt-review.md`) walks 63 pages on a real VT, each a shell script under `tools/vt/sections/` that draws one capability and asks y, n, u or s. The two were written separately. A capability on both, such as the five underline styles, is drawn by two byte streams with different labels, and nothing holds them to the same test.

The test card is a byte stream that `tools/specimens/src/card.rs` writes in blocks of 40×30 cells, so that one block fills a 320×240 display at 8×8 pixels a cell. A page of the card holds as many blocks as its grid fits. A grid shorter than 30 rows shows each block in slices.

On the alpha.14 picture sheet, the maintainer asked that the review use the specimens' pictures, and that the goldens use more color. Each heading and label on the card is drawn dim today, in the same way as the dim test on the Attributes block. A reader cannot tell at a glance where one test ends and the next begins, or which text is the label and which is the thing being judged.

Three terms are used below. A test is one thing the card checks, such as the five underline styles. Its heading is the row that names it. The article is what the test draws for judging, such as "Sphinx of black quartz" underlined.

## Decision

### D1: the card is the source of the review's still pictures

The card's source names each test: an id such as `attributes/underline-styles`, its heading, its rows, and its `look-for` and `wrong-looks-like` lines, the guidance the review shows below a page today. Each test opens with its heading row. A block that no longer fits its tests once each has a heading gives the tests that do not fit to a new block after it, under the same title. Every block stays 40×30 cells. A grid shorter than a block is sliced only between tests, so a test is never split across two screens.

> Note 2026-12-10: D5 replaces the 40×30 block with a test case 40 columns wide and up to 25 rows tall (ADR-1503 D11). Test cases lie side by side in a run view. A grid of 25 rows or more shows each test case whole, with no slicing.

The review asks one question for each test on the card. The walk draws the card's screen for the VT's grid, less the rows that its title card and its footer take. It asks the questions of every test on that screen in the card's order, and draws the next screen when the next question's test is on it. The footer names the test by its heading and gives its guidance. The blocks draw the same cells on every grid, as the card's unit tests already check, so a test the review shows is the test the specimens show, cell for cell. The specimens draw a block in each profile's font, and the review in the VT's.

A page stays a page of its own, in `tools/vt/sections/`, when what it judges needs a live terminal. That means something that happens over time, the person's keys or the pointer, a font set the walk switches to, or pictures, which the specimens do not draw. Before a question, the walk still checks the build and the terminal as a page does today, for example by asking DECRQM whether the build has bidirectional text. A screen that cannot show records a skip or a regression by ADR-1501's rules.

| Review page | Becomes | What the card gains |
|---|---|---|
| 10-sgr | Tests on the Attributes and Color blocks | Each of the 16 color names written in its own color. The page's blink line goes to 35-blink. |
| 12-colors-256 | The Color block's cube, grays and 24-bit ramp | Nothing. |
| 15-color-forms | A test on the Color block | Each color in the colon form under the same color in the semicolon form, and bold green on blue in both. |
| 20-underline-styles | The Attributes block's underline styles | 4:0 and SGR 24 ending an underline in the middle of a line. |
| 25-underline-color | The Attributes block's colored underlines | SGR 58 alone, which draws no line. |
| 30-strike | A test on the Attributes block | A strike across CJK, in reverse video, over a curly underline, and ended by SGR 29 in the middle of a line. |
| 31-conceal | A test on the Attributes block | Concealed text between brackets: colored, on a background, reversed, underlined, wide, and ended by SGR 28. |
| 40-boxdraw, 45-blocks | The Sprites and symbols block | Box lines of each weight joining down several rows, and blocks in color on a background. |
| 47-mosaic | The Sprites and symbols block | The octant band with its row of square holes, and solid Braille. |
| 50-cjk | The Text block's CJK and Hangul | The rows of bars, such as `|一|二|` over `|ab|cd|`, that line up only when each CJK character takes two cells. |
| 60-combining | The Text block's combining marks | Each mark on its letter beside the precomposed letter, between bars. |
| 70-emoji | The Emoji and scripts block | Bars beside each emoji, which line up only when it takes two cells. |
| 55-wide-margin | The Emoji and scripts block's wide character at the margin | The page's four other cases at the right edge. |
| 32-overline, 65-charsets, 66-rectangles | Tests in a new block | Overline (SGR 53 and 55); text drawn through a character set or REP beside the same text in Unicode; DECCRA's copy, DECFRA's fill and DECERA's hole. |
| 26-ink-scheme, 51-double-size, 67-scroll-region, 68-bidi, 77-reverse-screen, 78-palette-change | Screens of their own after the card's blocks, as the message bars are | Each changes a whole row or the whole screen, so it cannot share a screen with other blocks. The changes are the ink scheme's 16 colors (OSC 4), double-width and double-height lines, a scroll region, the paragraph direction, reverse video for the screen (DECSCNM), and color 1 changed after it was written. |
| 35-blink, 36-rapid-blink, 37-sync, 63-vtlook, 71-kitty-animation, 75-cursor-shape | Pages of their own | What they judge happens over time: blinking, whole frames, the look's motion, an animation, a cursor that must not blink. |
| 62-ink, 64-look-pointer, 74-looks-sizes, 76-looks-font-set, 80-links, 94-ink-move | Pages of their own | The person acts: keys step the page, vtium-config's screens answer keys, or the pointer hovers a link. |
| 21-skip-ink, 33-script, 53-ligatures, 56-glyph-fit, 57-bitmap-outline, 58-double-size-scripts, 79-reflow, and the 13 language pages 81 to 93 | Pages of their own | Each is drawn in font sets the walk switches to, which no specimen profile draws. 79-reflow switches the font while it shows. |
| 69-kitty-spec, 72-kitty-placeholders, 73-kitty-relative, 95-sixel, 96-kitty, 97-kitty-layers, 98-kitty-png, 99-iterm2 | Pages of their own | Pictures, which the specimens do not draw. 69, 98 and 99 also need the image helper to decode, and 95 sizes its pictures from the cell size the terminal reports. |

> Note 2026-12-16: 69-kitty-spec and 95-sixel are test cases of the test repository, `pictures/kitty-spec` and `pictures/sixel`, because the test repository now draws pictures. Five kitty pages the table names moved there before them: 71-kitty-animation, 72-kitty-placeholders, 73-kitty-relative and 97-kitty-layers became `pictures/kitty-animation`, `pictures/kitty-placeholders`, `pictures/kitty-relative` and `pictures/kitty-layers`, and 96-kitty became `pictures/kitty-below` and `pictures/kitty-above`. `tools/vt/card.map` pairs each page with its test cases. Each new test case leaves out one part of its page. `pictures/kitty-spec` leaves out the bar compressed with zlib (`o=z`), which only the image helper decodes, and tier 1's corpus case `kit-spec-indexed-media` still checks `o=z` with `f=8`. `pictures/sixel` leaves out the cell size the terminal reports: its pictures are made for an 8×16 cell, so it runs only in the configurations whose cell is 8×16.

The specimens gain 23 of the review's pages: the nine extensions to the card's tests, three new tests, and six screens of their own. Overline and double-width and double-height lines leave the list of what the card leaves out (`tools/specimens/README.md`).

The pass record (ADR-1501 D3) keeps one answer for each question, and names a card question by its test's id and a page of its own by its name, as today. The record's guidance for a card question is the test's `look-for` line. A file beside the walk maps each page that became a card test to the test's id. So `tools/vt/feedback.sh --compare` pairs a pass from before this change with one after it, and still reports a test that went from yes to no. The review has no goldens of its own. A card test answered no on a VT whose specimen golden is accepted points at what the hardware path draws differently from the drawing in memory: the GPU path, the display, or the machine's fonts.

### D2: the card's text takes a color for each role

| Role | What it is | How it is drawn |
|---|---|---|
| Frame | The title card, each block's title bar, the block's number | As today: bold reverse video for the bars. The block's number, dim today, takes the explanation's color. |
| Heading | The row that starts a test and names it | Palette color 3, yellow (SGR 33), on the default background |
| Explanation | The words that explain the article: a test's labels, the SGR it names, a sample's script and byte count, a line that says what to look for | Palette color 8, gray (SGR 90), on the default background |
| Article | What the test draws for judging | The test's own colors and attributes, and the default colors (SGR 39 and 49) where the test sets none |

A role uses the foreground color alone. It never uses bold, dim, italic, reverse or a background, because each of those is the article of some test on the card. A reader who sees dim text then knows it is the dim test. The colors are palette indexes, so on a VT the roles follow the palette the machine sets. On a screen that changes the palette, such as the ink scheme's, they follow the change, and that screen's guidance says so.

The roles read on every display the specimens draw:

- **Color displays:** yellow headings, gray explanations and the article in the default white stand apart.
- **Gray panels:** in the default palette, the article (luma 229) is gray4's level 3 and gray16's level 14. The heading (luma 181) is level 2 and level 11, and the explanation (luma 127) is level 1 and level 7. Three levels stay apart on both panels. The explanation sits where today's dim labels sit, at luma 114.
- **1-bit displays:** a cell's foreground is always its background's opposite, so the roles' colors are lost. The layout carries the roles, as it does today. A heading stands alone on its row at the block's left edge, and an explanation sits in the label column or on a row of its own.

The colors apply to the test card: its blocks, its screens of their own, and the label under each message bar. Tier 2's screens keep their bytes.

When this lands, every specimen moves: each screen and collage of each color profile, and the three gray simulations. The 1-bit profile's screens move where the new tests, the headings' rows and the slicing between tests move them, but not by color. The new block and the six new screens add screens to every profile. No tier 2 golden moves.

### D3: one title card

The title card is one function in `tools/specimens`. It takes a width, a title for the bar's left end, a label for its right end, and a list of facts, each a label and a value. It writes the bar in bold reverse video across the width. Below the bar it writes the facts, with each label plain and each value bold, in as many rows as the width needs, never splitting a fact. A rule of U+2500 across the width closes it.

The card calls it at the top of block 1, 40 columns wide, with ` VTium test card`, the profile's name and the profile's facts, as it draws them today. The walk calls it at the top of every page and every card screen, across the terminal's width. The walk passes the page's place and name, or the question's place and test, on the left. On the right go the render path, the vtlook and the grid. The facts are the terminal, the font set, and the cell and display sizes when the terminal reports them. The walk gets these bytes from the `specimens` binary, which the review run stages as it stages vtium-config. The alpha.14 title card that `accept.sh` draws in shell keeps its form and is replaced by this call. A card screen in the review thus shows the walk's title card across the top, and block 1, where it shows, carries its own.

### D4: the build in alpha.15

Each slice says what it proves. The verification levels (ADR-1505) say which checks run.

1. **Tests and roles on the card.** The card's source names each test with its id, heading, rows and guidance. Each test draws its heading, explanations and article in their roles. The title card is one function, and the slicing cuts only between tests. It proves that every heading row is drawn in the heading's color and every explanation in the explanation's, that no role sets an attribute, that each block still draws the same cells on every profile's grid, and that no test is split across two screens.
2. **The card gains the review's still pages.** The nine extensions, the new block and the six screens of their own each get guidance and are written for 40 columns. It proves that each new test's guidance holds for its drawing at 320×240 and at 1920×1080. It also proves that the specimens' README no longer lists as left out what the card now draws.
3. **One redraw of the specimens,** once slices 1 and 2 are both in, so the maintainer accepts the new specimens once on the picture sheet. It proves that the roles read on the color, gray and 1-bit profiles, by the maintainer's eye.
4. **The walk asks on the card's screens.** `specimens` prints the card's screens for a grid less reserved rows at the top and bottom, the list of their questions, and the title card for given fields. The review run stages `specimens`. `accept.sh` draws each card screen and asks its tests' questions, then walks the pages of their own. Its title card is the shared one. It proves that a pass on a pseudo-terminal, at 80×25 and at a wide grid, asks every card test once and every page of its own once. It proves that each question's heading is on the screen the walk shows for it, and that the record holds one answer for each question.
5. **The record across the change, and the pages the card took over.** The map pairs the 23 pages with their tests, and those pages leave `tools/vt/sections/`. ADR-1501 D2 gains a dated note, and `docs/vt-review.md` and the specimens' READMEs say what the walk shows. It proves that comparing alpha.14's committed pass with a pass of the new walk pairs each of the 23 pages with its test and reports a page that went from yes to no. It also proves that no page of its own duplicates a card test.

### D5: the card in the test repository's terms

> Added 2026-12-10 by the maintainer's decisions of 2026-12-09, which ADR-1503 D11 records.

The test card joins vtium's one test repository of visual tests (ADR-1503 D11), and this record's words map to standard testing terms:

| This record's word | Standard term |
|---|---|
| the test card's set of tests | fixtures and the test cases built on them |
| a test's drawing, its article | its fixture, drawn bare |
| a test with its heading, `look-for` and `wrong-looks-like` lines | a test case: its title and its acceptance criteria |
| a screen of the card drawn for a grid, a page of the specimens | a run view |
| a review question | the test case's verification steps |
| y, n and u, and a comment | a test result of pass, fail or blocked, and the tester's notes |
| a specimen golden | an image baseline |
| a display profile, the GPU path and the CPU path | test configurations of the test matrix |
| a page of its own that animates or changes the whole screen | an isolated test case |
| a page of its own that drives vtium-config | a semi-automated test |

A test case is 40 columns wide and up to 25 rows tall, where a block is 40×30 cells today. A run view lays out as many test cases side by side as the terminal's columns hold, so a small console shows one and an 80-column console shows two. Each test case keeps D2's roles.

The VT review is the user acceptance testing of these test cases, and it keeps one question for each test case. Each test case traces to a requirement, a row of a requirement table or a numbered decision of an ADR. Today the card's 38 tests name no requirement, and 30 of the review's 40 pages name a record only in a comment. The consolidation that ADR-1503 D11 orders adds the link to each test case.

## Consequences

### Positive

- One byte stream is judged in memory, on the picture sheet, and on hardware, so the two judgments cannot drift apart. A no on hardware for an accepted specimen isolates the hardware path.
- The specimens show 23 more of the review's checks, among them overline and the double-size lines that the card left out.
- On the picture sheet and on the VT, yellow headings show where each test starts, and gray explanations stand apart from what is judged. On gray panels the three roles take three levels.
- The title card is written once.

### Negative

- Every specimen moves once, and the maintainer accepts them all again.
- The 23 pages' checks are rewritten for 40 columns. Their labels shorten, and a check that needs the grid's full width becomes a screen of its own.
- A pass asks about 35 card questions, one for each test the card holds today plus the new ones, where the 23 pages asked 23. On an 80×25 VT the card's blocks show in slices, so the walk draws more screens.
- On a wide VT, a question's screen shows tests it does not ask about.
- The review run stages and checks one more binary.

### Neutral

- `tools/vt/sections/` keeps 40 pages, and ADR-1501's rules for a page hold for them.
- The roles' colors are lost on a 1-bit display, which reads by its layout as it does today.
- Tier 2 judges what it judges today. Its screens are no source of the review's.

## Alternatives Considered

- **Each review page becomes a specimen screen of its own, at 80 columns.** Rejected: an 80-column page does not fit the 40 columns of the 320×240 profiles, the small displays the card's blocks are sized for. The card would then hold two kinds of screen with two layouts.
- **Tier 2's screens become the review's source where they cover a page.** Rejected: tier 2 draws in pinned test fonts at sizes of its own, and several of those fonts exist only in memory, so a VT cannot show those screens as tier 2 draws them. Tier 2's job is to judge pixels exactly, and its screens are written for that.
- **The walk is rewritten in Rust and calls the card's code directly.** Not chosen now: `accept.sh` holds the record, the resume, the regression rules and their tests in `tools/vt/tests/test_accept.py`. Taking the screens, the questions and the title card from the `specimens` binary changes less. A later record can still move the walk.
- **The heading drawn as a yellow bar behind its text.** Rejected: a background survives on a 1-bit display as a lit bar, but there it looks like the frame's reverse title bar and the reverse-video test. A background is also an article on the Color block.
- **Bold or dim for a role.** Rejected: both are tests on the Attributes block, which is the confusion that the colors remove.
- **A question for each block or screen instead of each test.** Rejected: one answer for a screen of many tests says nothing of which test failed, where a page answers for one capability today.
