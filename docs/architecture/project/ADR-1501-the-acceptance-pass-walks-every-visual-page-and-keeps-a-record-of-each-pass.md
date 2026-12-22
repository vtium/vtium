---
contract: adr/v1
kind: decision
verb: add
capability: process
basis:
  - operator: aaronsb
    level: directed
    said: "The C reference's test harness had a series of pages that exercised the terminal's capabilities. vtium gets a script that walks the operator through all the visuals and takes the same interview answers, looks correct, yes or no, and comments, without the operator typing commands, and that records each pass, as a playtest for the operator."
    via: "the steering session, 2026-11-03, quoted in this record's brief by the team lead"
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "vtium is not copying the C reference and aims to exceed it. The C fork's pages carry hard-won knowledge of what's worth checking, so use them, but the C fork's page set is a starting point, not a boundary."
    via: "the steering session, 2026-11-03, relayed by the team lead; the wording is the team lead's"
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "The pass also shows text in other languages, with their formatting such as lines, italic, bold, superscript and subscript, in a series of pages that each state the same thing. English describes what every page shows, since the maintainer reads only English."
    via: "the steering session, 2026-11-03, quoted by the team lead"
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "Run each language page in a common outline font and in a bitmap font: DejaVu Sans Mono with Noto Sans fallbacks, and GNU Unifont with Terminus, named by frits kept beside the pages; each pass record names the frit and each font file's path and version or SHA-256; a page whose font is not installed records skip with the missing file named."
    via: "the steering session, 2026-11-03, relayed by the team lead; the wording is the team lead's"
    paraphrase: true
  - upstream: "the C reference's last commit, in its fork/demo/ directory: demo.sh walked about thirty section scripts in fork/demo/sections/, one page each with its `# look-for:` and `# wrong-looks-like:` guidance below it, rated with the keys 1, 2 and 3, s, c, r, b and q; each answer appended a line to /tmp/kmscon-demo/feedback.tsv; feedback.sh printed a run and compared the latest run of each label side by side; the pages fell into review kits (text, sixel, kitty, glyphs); docs/fork/demo.md described it all"
  - evidence: "the tree on integration at 6d70669: tools/vt/demo.sh walked tools/vt/sections/ (10-sgr.sh alone) with the C reference's keys and appended each answer to /tmp/vtium-vt/feedback.tsv; tools/vt/checks/guide.sh asks y, n or skip and a note for each step of a guide and appends the answers to /tmp/vtium-vt/vt-check.log; make vt-demo runs demo.sh as the session of a review run through tools/vt/vt.sh and run-vt.sh, which pass the session DEMO_LABEL=\"vtium dev build <git describe>\" and clear the rest of its environment"
  - evidence: "measured 2026-11-03 in the work's worktree: each text page's output, fed to tools/conformance's vtium-replay at 80x25 below demo.sh's two header rows, gives the screen its guidance describes (the charsets pairs match, DECCRA's copy keeps its colors, DECFRA and DECERA fill and empty their rectangles, the scroll region keeps lines 7 to 12 between its markers, OSC 4 turns color 1 to #ffa500); the picture pages, run on a pseudo-terminal that answers as a build with pictures, place three sixel bars and a transparent frame, and four kitty placements in the three layers, and vtium-replay shows the third kitty-layers placement deleted"
  - evidence: "the tree on integration at 6d70669: vtium takes OSC 50 under allow-font-ops, on by default, switches the console to a frit in its frits directory (font-frits) at once, and answers OSC 50's query with the font in use (crates/vtium/src/app.rs, switch_font; crates/vtium-term/src/terminal/reply.rs); the frit format refuses style= other than regular (crates/vtium-config/src/frit.rs), so every font set draws bold by widening the regular glyph a pixel and italic upright (crates/vtium-font/src/set/read.rs, strike_by); joining forms are keyed only in the helper (crates/vtium-config/src/shaping), and the console orders no right-to-left text"
  - evidence: "measured 2026-11-03 in the work's worktree, on integration at 1167462f: each language page, drawn at 80x25 through the console's own face for a frit (crates/vtium/src/deferred.rs, DeferredFace over the store of the helper's glyphs), with the store filled as the console fills it, by one ask of vtium-config's engine for every codepoint and every cluster the screen shows (crates/vtium/src/helper.rs, crates/vtium-config/src/serve.rs), shows every combining mark, dependent vowel sign and virama in both frits: in acceptance-outline the helper shapes every cluster the pages hold (13 on the Vietnamese marks page, 20 on Hindi, 13 on Thai), and in acceptance-bitmap, which has no outline source to shape them, the console draws each cluster as its base with each mark overstruck, so a Devanagari vowel sign that stands beside its letter is drawn over that letter; Hebrew and Arabic come out letter by letter in typed order and the Arabic letters unjoined. An earlier measurement that showed every mark missing drew each cluster by its first character alone, a defect of that measurement and not of vtium"
  - evidence: "the tree on integration at 6d70669: vtium-term keeps SGR 8, 53, 6 and 73 to 75 and DECDWL, DECDHL and DECSWL in its cells and lines, and vtium-render reads no conceal, overline, script or line-size attribute when it draws"
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "The name is the acceptance pass, make vt-accept, which replaces vt-demo; committed passes go under docs/acceptance/."
    via: the maintainer's answers in the steering session's interview, 2026-11-03, relayed by the team lead; the wording is the team lead's
    paraphrase: true
  - operator: aaronsb
    said: "Commit one pass per batch that goes from stage to main. Each pass record names the hardware it ran on and says it is evidence about that hardware only, and the comparison warns when two passes ran on different hardware. The record argues its choices on vtium's own grounds, not on the C reference's."
    via: the maintainer's answers in the steering session's interview, 2026-11-03, relayed by the team lead; the wording is the team lead's
    paraphrase: true
  - operator: aaronsb
    said: "Pictures are on by default: make vt-accept builds with images unless FEATURES is named, and a minspec pass is make vt-accept FEATURES=."
    via: the maintainer's answers in the steering session's interview, 2026-11-03, relayed by the team lead; the wording is the team lead's
    paraphrase: true
  - operator: aaronsb
    said: "A language page takes one answer, with the comment naming any style that looked wrong. Keep the UDHR text. Keep the u key for unsure. One pass covers both font sets."
    via: the maintainer's answers in the steering session's interview, 2026-11-03, relayed by the team lead; the wording is the team lead's
    paraphrase: true
  - operator: aaronsb
    said: "Fix gaps, then accept (Recommended)"
    via: steering session, 2026-11-12, at the question tool, after a records check found four gaps
  - operator: aaronsb
    said: "Walk first, then accept"
    via: steering session, 2026-11-12, at the question tool, after the gaps card
  - operator: aaronsb
    said: "Accept it (Recommended)"
    via: steering session, 2026-11-12, at the question tool, after the maintainer walked the acceptance pass on both render paths (CPU 67 yes, GPU 68 yes; both committed under docs/acceptance/)
  - operator: aaronsb
    said: "we should probably add a test requirements check at the beginning of the session, so it can offer to exit early if fonts etc are missing"
    via: Padnoir console review, 2026-12-21. The CPU pass skipped 21 pages for a missing CJK file and used a fallback for inactive Terminus files.
status: accepted
date: 2026-11-03
deciders:
  - aaronsb
related: []
---

# ADR-1501: The acceptance pass walks every visual page and keeps a record of each pass

## Summary

> Note 2026-12-10: the maintainer decided on 2026-12-09 that vtium's tests use standard testing terms (ADR-1503 D11). In those terms the acceptance pass, the VT review, is user acceptance testing. A page of this record, one script under `tools/vt/sections/`, is a test case. It is an isolated test case when it runs alone, and a semi-automated test when it drives vtium-config. This page is not the "page" that ADR-1503 D11 maps to a run view, which lays out several test cases side by side. A page's `look-for` and `wrong-looks-like` lines are its acceptance criteria, and the walk's question is its verification steps. The answers y, n and u are the test results pass, fail and blocked, s records a skipped test case, and a comment holds the tester's notes. A pass record is the record of one test run. ADR-1517 D5 says how the test card's test cases join the walk.

- **Decided:** The acceptance pass is one walk, by the operator on a VT, through every page in `tools/vt/sections/`. A page draws one thing vtium supports and says below itself, in plain words, what right and wrong look like. The operator answers each page with one key (y looks right, n looks wrong, u unsure, s skip), may type a comment first, may go back a page, and may quit and resume later; no command is typed between pages. Each pass is a markdown record in `~/.local/state/vtium/acceptance/`, rewritten after every answer, that names the build, the hardware it ran on, the fonts, the VT, the terminal and each page's answer and comment, and says it is evidence about that hardware only. `make vt-accept` runs a pass, with pictures and bidirectional text unless `FEATURES` is named, on the render path `RENDER_PATH` names, `cpu` or `gpu`, and the pass of each render path on the build of each batch that goes from `stage` to main is committed under `docs/acceptance/`, where `tools/vt/feedback.sh --save` puts it. `tools/vt/feedback.sh --compare A B` prints the pages whose answer changed between two passes, warns first when the two ran on different hardware, and exits 1 when a page went from yes to no. Thirteen language pages each show one sentence under every style, and the walk shows each twice, switching the console with OSC 50 to an outline font set and then a bitmap one, and records every font file's SHA-256.
- **Trades away:** `make vt-demo`, its keys 1, 2 and 3 and its answers file in `/tmp`; earlier runs' answers are not read. Pages that need programs on the host (chafa, mpv, tmux) or file media in a login have no page yet. A pass takes the operator most of an hour, and a batch takes two, one on each render path. A pass is evidence about one machine's GPU and displays only.
- **One-way?** No. The pages are shell scripts and the record is a generated text file; the format can change with its reader in one change, and each of the maintainer's answers below is one setting. Committed records stay as they were written.
- **Probes:** *Confident (keys):* one key per answer, a typed comment, back, and quit-and-resume cover the interview the maintainer asked for, the way the guides' y, n and skip already do. *Not confident (cadence):* one committed pass per batch is often enough to catch a regression before main. The maintainer answered both (`considered`).
- **Inversion:** Between "record every answer in one log and compute passes from it" (a pass is a run id among many, and nothing can be resumed or committed on its own) and "commit every pass" (the repository grows with every look at the VT). The answer keeps one file per pass outside the repository, readable as it stands, and commits only the passes the maintainer chooses.

## Context

The maintainer judges what vtium draws by eye, on a VT of this machine. The tools for that exist (`docs/vt-review.md`): a review run puts a build of the checkout on the development VT, and a guide (`make vt-check GUIDE=NAME`) asks y, n or skip for each step, or the demo (`make vt-demo`) shows the pages in `tools/vt/sections/`. Before this record the demo had one page, the SGR attributes. The C reference's demo had about thirty, one for each kind of thing the C reference drew, and its answers went to a file in `/tmp`, which a reboot clears.

The maintainer asked for a visual acceptance pass, first called a playtest: a script that walks every visual page in order, says on each what correct looks like, takes the same interview answers the guides take with single keys, and records each pass, so that two passes can be compared and a regression shows as a page that went from yes to no.

The C reference's pages are where the acceptance pass starts, not where it stops: vtium aims to do more than the C reference did, and every visible thing vtium does gets a page. The maintainer reads only English and asked for pages in other scripts all the same, each described in English in shapes a person can check without reading the script, and run in an outline font and a bitmap font, because the two take different paths through vtium: a real face or a synthetic style, marks and joining from the font's data or from vtium's own rules, scaling to fit the cell or by whole multiples.

A page is a short script that draws one screen of output. The pass record is the file that holds one pass's answers. A build is the vtium binary under review, named by its `git describe` and the features it was built with.

## Decision

### D1: the walk

The acceptance pass is how the maintainer accepts what vtium draws on real hardware. The tiers judge bytes, screen state and pixels drawn in memory, and a VT pass judges what reaches a display through a real GPU and a real font, which only a person looking can do.


`tools/vt/accept.sh` is the walk. It shows a title page that names the build and lists the pages, then each page in file name order, then a summary. Each page is drawn below a header row that numbers it (`[3/27] color-forms`), and below the page a footer gives the page's guidance, `right:` from its `# look-for:` lines and `wrong:` from its `# wrong-looks-like:` lines. When the footer does not fit below the page, a key shows it on a screen of its own.

One key answers the page and goes to the next: y (yes, it looks right), n (no, it looks wrong), u (unsure: looked at and cannot tell) and s (skip: not judged this time). c opens a comment of as many lines as needed, ended by Ctrl-D or a line holding only a dot, and one of y, n, u or s then answers the page. r draws the page again, b goes back a page, where a new answer replaces the old one, and q quits to the summary. Keys typed before a prompt appears are discarded, so a double press never answers a page unseen. The walk turns on bracketed paste (DECSET 2004) while it runs and drops a paste whole while it waits for an answer, so a pasted y, n, c or q never answers a page; in a comment a paste is comment text, so an address can be pasted into one.

Before each page the walk puts back what the page before it may have changed: the pen, reverse video for the whole screen (DECSCNM), the cursor's shape and visibility, the palette (OSC 104), the scroll region, and kitty pictures. A page that changes any other state puts it back itself.

A page that this build cannot show, such as a pictures page under a build without pictures, says so on the screen in plain words and exits with status 77. The walk records it as skip, with the reason the page gave `common.inc`'s `cannot_show` as its comment, and any key goes on. A page that gives no reason gets the comment "this build cannot show this page". Such a page is never recorded as no.

> Edited 2026-11-12: the maintainer's CPU walk of 2026-11-12 recorded the reflow page's skip with the general comment only, so the record did not say why the page skipped. The page's own reason now reaches the record. The sentence read: "The walk records it as skip, with the comment "this build cannot show this page", and any key goes on." The earlier text is in git at ff4b109c.

> Note 2026-12-02: the maintainer decided that a page a review run fails to set up counts as a regression (decision 241 of the steering log: "we should count the auto skipped tests as regressions too"). The Looks pages had recorded skip for days because the review run no longer staged `vtium-config`. A page that cannot show because the build leaves its feature out, such as a pictures page under a build without pictures, still exits 77 through `cannot_show` and records skip. A page that cannot show because the review run did not provide what it needs, a staged program, a staged file or the runtime directory, exits 78 through `common.inc`'s `regression`, and the walk records it as no, with the comment `regression:` and the page's reason. The record and the summary count the no answers, the regressions among them, and the skips. Outside a review run, `regression` records skip. So the sentence "Such a page is never recorded as no." holds only for a page the build cannot show.

### D2: the pages

A page is one file, `tools/vt/sections/NN-name.sh`. `NN` orders the pages and `name` is what the title page lists and what `accept.sh name` runs alone. A page:

- holds both guidance fields, each in terms a person checks by eye, at most four rows of the footer at 80 columns;
- draws the same output on every run: no clock, no randomness and no dependence on the locale, with invisible code points written as UTF-8 bytes;
- fits 80x25 with the header and the footer: at most 17 rows, none wider than 80 columns;
- places anything by absolute row from the row it starts on, which the walk passes it as `ACCEPT_TOP`, and which `common.inc`'s `top_row` asks of the terminal when the page runs alone;
- asks the terminal what it needs through `tools/vt/sections/common.inc` (DA1, the cell size, a kitty query, whether the image helper decodes), and exits 77 through `cannot_show` when the build cannot show it.

A page that blinks text (SGR 5 or 6) names, below what it draws, the blink style vtium draws it in and what that looks like when it is right: `full` hides the text in the off phase, `partial` dims it halfway to its background and never hides it, and `off` keeps it steady. `tools/vt/blink.inc` reads the style as the user from the config file vtium reads, the last `blink-text=` line and the `blink` switch winning as they do in vtium, then from the blink options on vtium's command line; a review run names its copy of its own config, `tools/vt/config/vtium.conf`, which it installs as root's under `/run/vtium-vt/config/` because vtium reads only a vtium.conf root owns, and passes its blink options, and a pass run by hand reads `/etc/vtium/vtium.conf`. Without any of them the style is vtium's default, which the page reads when it runs from the checkout's key table (`crates/vtium-settings/src/keys.rs`), so the page and the build agree; a file the user cannot read is said to be one. With partial the page also says that on a 1-bit display vtium draws partial as full, so blinking text hides there.

> Edited 2026-11-05: ADR-1403 made vtium refuse a vtium.conf that root does not own (ADR-1403 D3), so a review run gives vtium a root-owned copy of its config. The sentence read: "a review run names its own config, `tools/vt/config/vtium.conf`, and passes its blink options".

A change that makes vtium draw something new adds its page.

These are the pages, and the ADR-1000 rows each one shows:

| Page | What it shows | ADR-1000 rows |
|---|---|---|
| 21-skip-ink | each underline style, in color, on color, bold and italic, and on a double-width line, broken around the descenders of g, j, p, q and y, beside a strike and an overline that skip nothing, walked in both font sets (D6) | `sgr.underline-style`, `sgr.double-underline`, `sgr.underline-color` |
| 35-blink | SGR 5 beside steady text, and SGR 25 halfway along a line | `sgr.blink`, `sgr.blink.style`, `sgr.blink.decorations` |
| 37-sync | twelve frames of mode 2026, one left open past `sync-timeout`, and what DECRQM answered | `DEC-2026`, `query.decrqm` |
| 53-ligatures | programming ligatures with `font-ligatures` on: operators in lines of code drawn as the font's joined shapes across their cells, each line above a ruler, and spaced, two-colored, letter and long runs drawn each character on its own, walked in one font set (D6) | `text.ligatures` |
| 56-glyph-fit | a symbol font merged behind the text font: Powerline separators, icons, box lines and blocks under the default fit and under fit=natural, walked in two font sets (D6) | `text.font-merge` |
| 57-bitmap-outline | outline glyphs that fill the gaps of a bitmap font: symbols, Hebrew, Devanagari, CJK, bold, reverse and color emoji beside Terminus's Latin, 1-bit by default and antialiased under `render=smooth`, walked in two font sets (D6) | `text.outline` |
| 58-double-size-scripts | color emoji with marks, Arabic with Hindi, DEC special graphics with blocks and box drawing, and a Powerline prompt, each on a normal line, a double-width line and a double-height pair, walked in three font sets (D6) | `text.line-size` |
| 33-script | SGR 73, 74 and 75: superscripts and subscripts with tails, accents, wide characters, styles and lines, walked in three font sets (D6) | `sgr.script` |
| 36-rapid-blink | SGR 6 beside SGR 5, and SGR 25 halfway along a line | `sgr.rapid-blink`, `sgr.blink.style` |
| 62-ink | glyph ink past its cell: accents over the row above, descenders meeting accents, leaning italics, Arabic marks and a parked cursor, in both font sets (D6) | `text.outline` |
| 63-vtlook | a card for judging the vtlook the pass runs with: a line saying what that look does on the pass's render path, then text in four styles, the 16 colors, a gray ramp, a white bar on black, lines and box drawing in a frame, a picture at the panel's own pixels (a grid of lines one pixel wide, a white disc and a gray ramp, or the same in cells without pictures), and a block that moves along its track | none: a vtlook's frame filters (ADR-1304) |
| 64-look-pointer | vtium-config's Looks tab on a vtium.conf of the page's own: one look's card with the pointer theme vtium.conf sets, another's with its own, and the card's list of pointer themes | none: a screen of vtium-config |
| 69-kitty-spec | kitty pictures sent as palette indices from each medium and compressed, recolored when the palette changes, and two replies that end at their closing quote | `image.kitty` |
| 71-kitty-animation | two kitty animations of three frames, one looping for ever and one that plays twice and stops | `image.kitty-animation` |
| 72-kitty-placeholders | one kitty picture placed virtually and shown three times by its placeholder characters, the third copy with its rows swapped | `image.kitty-placeholders` |
| 73-kitty-relative | a kitty picture placed relative to another, which follows it when the other moves | `image.kitty-relative` |
| 74-looks-sizes | vtium-config's Looks tab on a vtium.conf of the page's own: a look card's line naming the cell and the grid of its size, the same line beside the card's size list following the highlighted size, and `u` using the look on the console for 10 seconds | none: a screen of vtium-config |
| 76-looks-font-set | vtium-config's Looks tab on a vtium.conf of the page's own: the form for a new font set by role, and the new font set in the list of font sets and in a look card's list | none: a screen of vtium-config |
| 75-cursor-shape | DECSCUSR 4, a steady underline cursor | `cursor.style` |
| 79-reflow | two long lines, one written with mode 2028 reset, then the grid halved by a font switch: the first rewraps and the second is cut | `text.reflow`, `DEC-2028` |
| 80-links | OSC 8 links, underlined only under the pointer, and their address while Ctrl is held | `osc.8` |
| 81-english to 93-emoji-styles | the language pages (D7): one sentence in English, Vietnamese twice (precomposed, and every mark combining), Greek, Russian, Hebrew, Arabic, Hindi, Thai, Chinese, Japanese and Korean, and an emoji line, each under every style, each walked in both font sets (D6) | `sgr.*`, `text.grapheme`, `text.vs-width`, `text.emoji`, `text.outline` (the outline set's glyphs, in every style the page shows, bold and italic among them) |
| 94-ink-move | glyph ink beside kitty pictures in three layers and two sixels, moved a step at a time by a key, in both font sets (D6) | `text.outline`, `image.compositor` |
| 95-sixel | sixel bars beside text cells of the same color, and a frame with a clear middle over words | `image.sixel`, `image.compositor` |
| 96-kitty | kitty pictures sent as raw pixels, one in each layer, and a placement that moves the cursor | `image.kitty`, `image.compositor` |
| 97-kitty-layers | one kitty picture placed over and under text, and a placement deleted | `image.kitty`, `image.overlap` |
| 98-kitty-png | kitty pictures sent as PNG and as zlib, which the image helper decodes | `image.kitty`, `image.helper` |
| 99-iterm2 | iTerm2 pictures, OSC 1337 File=, at two sizes | `image.iterm2`, `image.helper` |

The picture pages that sixel and kitty's raw pixels serve need a build with pictures, which DA1's attribute 4 and an answer to a kitty query show. The two that the helper serves also need the image helper to decode a PNG, which a kitty query of one PNG pixel shows. The card's right-to-left screen, `screen/bidi`, needs a build with the bidi feature, which DECRQM shows by answering mode 8 with a value other than 0, so the walk asks before it. The reflow page needs a terminal that answers OSC 50's query and a walk that asks for answers, because the walk puts the console's font back after it. Each says which of these it lacks and records skip.

These rows have a visible effect and no page yet. Each page comes with the change that makes it drawable or the change that adds it:

- `text.line-size`: vtium-term keeps a line's size, and no sequence sets it yet.
- `text.kitty-sizing`: not built yet.
- `text.font-merge`: partial. A frit's `cover=` line draws a range from a second font, and the page waits for those glyphs to fit the main font's cell.
- The C reference's pages that need programs on the host (photos, photo-scroll, mpv-sixel and the tmux grids need chafa, mpv and tmux and the C reference's photograph), its sixel ramps, article and eviction pages, its kitty-files page, which needs a logind session of the program's own that a review run's session lacks, and its glyph cache pages, which judged the C reference's GPU renderer.

> Edited 2026-11-12: a records check found that the table lacked 62-ink and 94-ink-move, and that the list of rows with no page named rows ADR-1000 calls supported. The table gains both pages and nine new ones: 31-conceal, 32-overline, 33-script, 36-rapid-blink, 68-bidi, 71-kitty-animation, 72-kitty-placeholders, 73-kitty-relative and 79-reflow. The list keeps only the rows still planned or partial, and the paragraph on picture pages says what the bidirectional and reflow pages need. `tools/vt/tests/test_accept.py` checks that the table names every page in `tools/vt/sections/`. The earlier text is in git at 7ad138f0.

> Edited 2026-11-21: the maintainer's look at the wave that builds skip-ink underlines, the color scheme Ink, a pointer theme for each look, and the Looks tab's size preview and new-font-set form. D2's table gains the pages 21-skip-ink, 26-ink-scheme, 64-look-pointer, 74-looks-sizes and 76-looks-font-set. The last three run the review run's own vtium-config, which a review run stages beside its copy of vtium.conf, on a vtium.conf and a home of the page's own (`common.inc`'s `looks_tui`). Each prints its steps and waits for a key before the TUI starts, so these three pages take keys, and away from a review run each is a skip that says why.

> Edited 2026-12-01: the slice of ADR-1304 that judges a vtlook on a VT. D2's table gains the page 63-vtlook. `make vt-accept LOOK=NAME` runs the pass with the vtlook NAME: the review run writes `vtlook = NAME` into its copy of vtium.conf, and the walk gives the pages the name as `ACCEPT_LOOK`. The record's list then holds a `vtlook:` line after the render path, and a pass resumes only a pass of the same vtlook, or of none (D3). The comparison names a vtlook that differs (D4), and a committed pass of a vtlook has `-<vtlook>` after the render path in its file name (D8). Without `LOOK`, the pass and its record are as before.

> Edited 2026-12-03: page 74-looks-sizes judges what vtium-config's Looks tab does now (ADR-1201 D4, its note of 2026-11-29; ADR-1403 D11, the note of 2026-12-03 under its Looks bullet). A look's card names the cell and the grid of its size on the line under its lines. In the card's size list that line stands beside the list, which covers the card's own line, and follows the highlighted size. `u` uses the look: vtium-config sends the console the look's font set at its size in OSC 50's trial form, which `allow-font-ops`, on by default, lets through, and counts down 10 seconds before the console goes back. The row read: "vtium-config's Looks tab on a vtium.conf of the page's own: a look card's size list with the preview of the highlighted size below it".

> Edited 2026-12-09: the VT review asks its questions on the test card's screens (ADR-1517). The walk first asks one question for each test on the card, on the card's screens drawn for the VT's grid. Then it walks the pages in `tools/vt/sections/`, and the rules above for a page hold for the 40 that stay. Twenty-three pages became tests on the card, so they left `tools/vt/sections/` and this table: 10-sgr, 12-colors-256, 15-color-forms, 20-underline-styles, 25-underline-color, 26-ink-scheme, 30-strike, 31-conceal, 32-overline, 40-boxdraw, 45-blocks, 47-mosaic, 50-cjk, 51-double-size, 55-wide-margin, 60-combining, 65-charsets, 66-rectangles, 67-scroll-region, 68-bidi, 70-emoji, 77-reverse-screen and 78-palette-change. Before the card's right-to-left screen, the walk asks DECRQM for mode 8 as 68-bidi did, so the record still says when a build has no bidi. The paragraph on what a page needs named the bidirectional page, and it names that screen now. A record names a card question by its test's id, such as `attributes/underline-styles` (D3). The file `tools/vt/card.map` pairs each page that left with the tests that took over its checks. When one pass has such a page and the other has its tests, `feedback.sh --compare` sets the page's answer beside each test's answer and marks a pair that went from yes to no (D4). So a pass from before this change still compares with a pass after it. The earlier text is in git at 7a23564ec.

### D3: the pass record

A pass is one walk through the pages, named by the time it started and the walk's process id, such as `20261103T142200-12345`. Its record is the markdown file of that name in the passes directory, `$XDG_STATE_HOME/vtium/acceptance/` (`~/.local/state/vtium/acceptance/`), or the directory `ACCEPT_DIR` names. The walk creates the directory with mode 0700 and records nothing into a directory that is a symlink, another user's or open to anyone else, as the guides' log does; the title and summary pages then say why.

The record holds, in order:

1. a list: the pass, the label (`ACCEPT_LABEL`, which a review run sets to `vtium dev build <git describe>`), the VT, the binary and its features (`ACCEPT_VT`, `ACCEPT_BINARY` and `ACCEPT_FEATURES`, or `not given`), the render path (`ACCEPT_RENDER_PATH`: `gpu, vtium run with --hwaccel`, `cpu, vtium run with --no-hwaccel`, or `not given`), the terminal's `TERM` and size, its DA1 answer, the font OSC 50's query named at the start, the blink style the pages that blink text are judged in and where it comes from, each font set the pass uses with its frit file's SHA-256, each font file it names with its SHA-256 and the package that owns it (or `missing`), one SHA-256 over those font lines, the hardware (below), when the pass started, when it was last written, and how many pages it has answered;
2. a table of every page in order, with its answer (yes, no, unsure, skip, or `-` for none yet) and its comment, in which `&`, `<` and `>` are entities, a backslash and `|` are escaped with a backslash, and each line break is `<br>`;
3. what each page shows when it is right, its `# look-for:` text, so the record reads on its own after the pages change.

The hardware is what the walk reads from `/sys` and `/proc` as the user: the machine's model from `/sys/class/dmi` when it is there, the kernel's version, each DRM card with its kernel driver, its PCI vendor and device and, with `lspci`, its name, each connected display's connector, its preferred mode and the make, product code and model its EDID gives, and the text area vtium reports (XTWINOPS 14), which is the mode in use as far as a program can see it. A line with one SHA-256 over those, the text area left out, says the pass is evidence about the hardware above only. A pass on this machine says nothing of another GPU, display controller or display, so the record says so where every reader sees it.

The walk writes the whole record after every answer, to a file beside it that it then renames into place, so a record is never seen half written and a pass that ends any way keeps every answer given.

When the walk starts and the newest pass with the same label still has a page without an answer, the title page offers to resume it at that page, or to start a new pass. A pass is never resumed under another label, once any font file it named has changed, on other hardware, or on the other render path, so one pass judges one build in one set of fonts on one machine and one render path.

> Edited 2026-11-12: the record names the render path, and a pass resumes only on its own (D5). The list and the resume rule named neither. The earlier text is in git at 7ad138f0.

### D4: comparing passes

`tools/vt/feedback.sh` reads records. With no option it prints the newest pass, or the one named; `--list` lists every pass; `--compare A B` compares two passes, each named by its id or by the path of a record, such as one committed to the repository; `--compare` alone compares the two newest. The comparison names both passes, then lists each page whose answer differs, with both answers and both comments, and marks a page that went from yes to no. It then lists every font set or font file line that is in one pass and not the other, so a page that changed between two passes is not blamed on vtium when a font package changed under it. When the two passes name different hardware, the comparison prints a warning before the pages, listing each hardware line that is in one pass and not the other: a page that changed may be the hardware's doing, and each pass is evidence about its own hardware only. When they name different render paths, it says so after the pages, since a page that changed may be the path's doing. It exits 1 when any page went from yes to no, and 0 otherwise.

> Edited 2026-11-12: the comparison names a render path that differs (D5). The earlier text is in git at 7ad138f0.

### D5: running a pass

A pass runs as the session of a review run (`docs/vt-review.md`), with the build's details passed to the walk:

- `make vt-accept` runs it, in place of `make vt-demo`, and builds the console with pictures and bidirectional text (`FEATURES='images bidi'`) unless `FEATURES` is named on make's command line, so a pass covers every page; a pass of the minspec build is `make vt-accept FEATURES=`. A binary named with `VTIUM_BIN` is run as it is, so without `FEATURES` the target takes its features from the binary: images when it carries the line only a build with pictures carries, the one `make vt-install` tells such a build by, and none otherwise. The target exports `FEATURES` to `vt.sh`;
- `make vt-accept RENDER_PATH=gpu` or `RENDER_PATH=cpu` chooses the render path the pass judges, and `cpu` is the default. A batch gets a pass on each, as the maintainer's look (AGENTS.md, V3) asks. The run gives vtium `--hwaccel` for `gpu` and `--no-hwaccel` for `cpu`, the `hwaccel` key of the configuration (`docs/config.md`), so one build serves both paths. `RENDER_PATH=gpu` adds `gpu` to the default features and refuses `FEATURES` named without it. A binary named with `VTIUM_BIN` is run as it is, and vtium shows a notice when it lacks the GPU path that `--hwaccel` asks for. `DEMO_ARGS` may not name `hwaccel` beside the render path. `make vt-accept` reads `RENDER_PATH` from its command line only, and the other review targets do not read it;
- `vt.sh` passes `run-vt.sh` the VT, the binary, the features, the render path and the passes directory, and after the run prints the pass the run wrote with `feedback.sh`;
- `run-vt.sh` puts `ACCEPT_VT`, `ACCEPT_BINARY`, `ACCEPT_FEATURES`, `ACCEPT_RENDER_PATH` and `ACCEPT_DIR` into the session's environment beside `ACCEPT_LABEL`, each checked for the characters it may hold, and copies the system's frits and the acceptance pass's into `/run/vtium-vt/frits`, a directory of root's alone made for the run, and runs vtium with `--font-frits` naming it, so the walk can switch among them (D6). With pictures in the build, it copies the image helper built with the console, `vtium-image`, into the same directory and runs vtium with `--image-helper` naming the copy, as it does for the glyph helper, so the helper pages show pictures.

The walk also runs in any terminal by hand, `ACCEPT_LABEL='foot 1.21' tools/vt/accept.sh`, so a page can be compared in vtium and in another terminal; that pass carries its own label.

> Edited 2026-11-12: a records check found that AGENTS.md's V3 runs the acceptance pass on the GPU path and on the CPU path, and that nothing chose the path. `RENDER_PATH` chooses it, and the default features gain `bidi`, so that the bidirectional page and the Hebrew and Arabic pages are judged in the build they describe. The variable is not `HWACCEL`, which sets the default a build bakes in and which the review targets refuse beside a built `VTIUM_BIN`. The earlier text is in git at 7ad138f0.

### D6: font sets

A font set is a frit (a font set file, ADR-1200 D1). The acceptance pass keeps ten in `tools/vt/sections/frits/`:

- `acceptance-outline`: DejaVu Sans Mono, then Noto Sans Hebrew, Arabic, Devanagari and Thai, Noto Sans CJK and Noto Color Emoji, each by its file in Arch Linux's packages, then the built-in unifont.
- `acceptance-bitmap`: Terminus at 8x16 (`ter-v16n`, from `terminus-font`) for Latin, Greek and Cyrillic, then the built-in GNU Unifont, which holds every other script on the pages. GNU Unifont is vtium's own built-in font, so no unifont file is needed.
- `script-terminus`: Terminus at 8x16 with a `script-source=` line naming Terminus at 6x12 (`ter-v12n`), a smaller size of the same font, which draws its superscripts and subscripts (ADR-1202 D3). The superscript page is walked in it beside the other two, and the superscript guide (`tools/vt/checks/script.guide`) switches to it too.
- `acceptance-large`: Terminus at 16x32 (`ter-v32n`), then the built-in GNU Unifont. Its cells are twice as wide and twice as tall as the 8x16 fonts', so the reflow page switches the console to it to halve the grid's columns while the page shows.
- `glyph-fit-default`: DejaVu Sans Mono with Monoid Nerd Font Mono merged behind it by `cover=` for the private-use ranges that hold Nerd Fonts' and Powerline's symbols, with 30 per cent of line spacing and every `fit=` left at its default. The glyph-fit page is walked in it.
- `glyph-fit-natural`: the same font set with `fit=natural` for the merged source's symbols and for box drawing, U+2500 to U+257F, so those glyphs keep the text's height with gaps between rows. The glyph-fit page is walked in it beside `glyph-fit-default`.
- `ligatures-jetbrains`: JetBrains Mono (`JetBrainsMono-Regular.ttf`, from `ttf-jetbrains-mono`), whose programming ligatures draw across their cells while the review's vtium.conf turns `font-ligatures` on, then the built-in GNU Unifont for anything JetBrains Mono lacks. The ligatures page is walked in it.
- `bitmap-outline`: Terminus at 8×16 (`ter-v16n`), then DejaVu Sans Mono, Noto Sans Hebrew and Devanagari, Noto Sans CJK and Noto Color Emoji, each by its file in Arch Linux's packages, then the built-in GNU Unifont. No source has a `render=` line, so the outline sources draw 1-bit behind the bitmap first source (ADR-1200 D1). The bitmap-outline page is walked in it.
- `bitmap-outline-smooth`: the same font set with `render=smooth` under each outline source, so those sources draw antialiased. The bitmap-outline page is walked in it beside `bitmap-outline`.
- `script-unifont`: GNU Unifont alone, from `unifont_all-17.0.03.hex`, the file every vtium build installs. No page is walked in it. The superscript guide (`tools/vt/checks/script.guide`) switches to it for its steps in Unifont at one, two and three times its size.

> Edited 2026-11-14: the glyph-fit page brings two font sets, `glyph-fit-default` and `glyph-fit-natural`, so the list names six. The sentence read "The acceptance pass keeps four in `tools/vt/sections/frits/`:". D2's table gains the pages 51-double-size, 56-glyph-fit and 69-kitty-spec.

> Edited 2026-11-14: the ligatures page brings the font set `ligatures-jetbrains`, so the list names seven. The sentence read "The acceptance pass keeps six in `tools/vt/sections/frits/`:". D2's table gains the pages 53-ligatures and 58-double-size-scripts, and the list of rows with no page drops `text.ligatures`, which 53-ligatures shows. That line read "`text.ligatures` and `text.kitty-sizing`: not built yet."

> Edited 2026-11-15: the bitmap-outline page brings two font sets, `bitmap-outline` and `bitmap-outline-smooth`, so the list names nine. The sentence read "The acceptance pass keeps seven in `tools/vt/sections/frits/`:". D2's table gains the page 57-bitmap-outline.

> Edited 2026-12-03: the superscript guide switched the console to `unifont` with OSC 50, which names no font now that vtium compiles in no GNU Unifont. The guide switches to the frit `script-unifont` instead, so the list names ten. The sentence read "The acceptance pass keeps nine in `tools/vt/sections/frits/`:".

A page whose `# frits:` line names font sets is an entry of the walk for each, as `84-greek@acceptance-outline` and `84-greek@acceptance-bitmap`. Before such an entry the walk switches the console to the frit with OSC 50, makes a round trip to the terminal so the switch has been read, and asks OSC 50's query which font is in use; a page with no `# frits:` line switches the console back to the font the query named when the walk started, and asks the query again. When vtium does not switch back, that page is recorded as skip, with a comment that names the starting font and what the query answered, so that no page is judged in a font it was not meant for. vtium switches the live console among the frits in its frits directory, so one pass covers both font sets, and the review run gives vtium a frits directory holding the acceptance pass's frits (D5). The page prints which font set it is drawn in and, from the frit's `# checks:` lines, what that set checks: glyphs scaled to the cell with marks placed from the font's own data, or whole-multiple bitmaps with marks placed by vtium's rules.

A page whose `# font-switch:` line names a font set switches the console to it itself, part way through the page, as the reflow page does after it writes its lines. The walk records that set's files with the others, records the page as skip when one is missing, and switches the console back to its own font before the next page. vtium sets a frit's own cell only when the font helper tells it that cell, which can come a moment after the switch, so the reflow page waits for the grid's size to change. It reads the size again after each round trip to the terminal, and a SIGWINCH wakes it early. After 5 seconds with no change it records skip, so a font set that leaves the grid as it was still ends the page.

An entry is recorded as skip, with the reason as its comment, when a file its frit names is missing on this machine (the comment names the file), or when vtium does not switch to it (the comment names what OSC 50's query answered). Neither acceptance frit names a bold or an italic face, so vtium draws both styles from each set's regular glyphs: the outline set's bold grows each stroke sideways by a 24th of the size, a pixel at least, and its italic slants the glyph by 0.2 about the baseline; the bitmap set's bold widens each row by a pixel, and its italic shears the glyph by 0.2 one pixel row at a time (ADR-1302 D4).

> Edited 2026-11-12: a records check found that the list named two font sets while the walk loads `script-terminus` too. The list names it and `acceptance-large`, which the reflow page added, and the paragraph on `# font-switch:` describes how the reflow page switches. `tools/vt/tests/test_accept.py` checks that the list names every frit in `tools/vt/sections/frits/`. The earlier text is in git at 7ad138f0.

> Edited 2026-11-12: the maintainer's CPU walk of 2026-11-12 showed two defects in the walk. The reflow page read the grid's size right after vtium named acceptance-large, before vtium set that frit's cell, and skipped itself. The walk sent OSC 50 back to the font vtium named at the start, `ter-124n`, the font vconsole.conf names, and vtium refused it because OSC 50 switches only to a frit in its frits directory or a built-in font. The walk did not check, so the pages after the reflow page were drawn in acceptance-large. The reflow page now waits for the new grid, and the walk checks the switch back and records a skip that says why when vtium refuses it. The two sentences read: "a page with no `# frits:` line switches the console back to the font the query named when the walk started." and "The walk records that set's files with the others, records the page as skip when one is missing, and switches the console back to its own font before the next page." The earlier text is in git at ff4b109c.

### D7: the language pages

Each language page shows, from `tools/vt/sections/text/udhr-article1.tsv`:

1. the first sentence of Article 1 of the Universal Declaration of Human Rights in its language, which may wrap onto a second row, and its English: "All human beings are born free and equal in dignity and rights.";
2. a few of its words, with their English, in sixteen styles, two to a row: plain, bold, italic, bold italic, dim, reverse, underline, double, curly, dotted and dashed underlines, a red underline, strike, overline, and SGR 73 and 74, superscript and subscript;
3. Unicode's superscript and subscript characters, digits for every script and the small letters where Unicode has them (Latin, Greek and one Cyrillic letter), with a sentence that says where it has none;
4. the font set (D6) and what it checks.

The sentences come from the UDHR in XML project at a fixed commit; `tools/vt/sections/text/README.md` names it and the three entries that differ from the files. Each page's guidance describes the right picture in shapes: marks stacked on their letters and not cut at the row's top, Arabic letters each with its dots, Hangul syllables as square blocks, a decoration reaching across both cells of a wide character. Hebrew and Arabic read right to left, in the order the bidirectional algorithm gives, and Arabic letters join (ADR-1004), in a build with the bidi feature, which the pass builds by default (D5). Where vtium does not do what the script needs, the guidance says what vtium draws and that it is expected: in the bitmap set, which has no outline source to shape a cluster, a Devanagari vowel sign that stands beside its letter is drawn over that letter. The operator judges the rest of the page and answers yes when only those look as described. The two Vietnamese pages draw the same words, once precomposed and once with every mark a combining character, so a difference between them is vtium's handling of combining marks.

> Edited 2026-11-04: the work that draws bold and italic through the glyph helper (ADR-1302 D4). D2, D6 and D7 said that a frit takes only regular faces, so bold was the regular glyph widened a pixel and italic stayed upright, and D2 listed `text.outline`'s bold and italic faces among the rows with no page. A frit can now name bold, italic and bold-italic faces of its own, and vtium synthesises the styles it names no face for, so the language pages draw bold, italic and bold italic, and italic leaves the list of styles marked `*`. The earlier text is in git at 2aea866a.

> Edited 2026-11-12: a records check found that the language pages still marked overline and SGR 73 and 74 with `*` as styles vtium does not draw, and that this decision said Hebrew and Arabic run left to right with their letters apart. vtium draws all three styles (ADR-1000's `sgr.overline` and `sgr.script`) and orders and joins right-to-left text in a build with bidi, so the pages label SGR 73 and 74 raised and lowered, mark no style, and the list loses its fourth item. The earlier text is in git at 7ad138f0.

### D8: committing passes, and the maintainer's answers

The maintainer answered the record's questions in the steering session's interview of 2026-11-03 (`considered`):

1. **The name.** It is the acceptance pass, run by `make vt-accept`, which replaces `make vt-demo`.
2. **Committed passes.** The steering session runs a pass on each render path (D5) on the build of each batch that goes from `stage` to main, compares each with the last committed pass of its path, names any page that went from yes to no in the stage PR's body, and commits the passes on `integration` with the batch. `tools/vt/feedback.sh --save PASS` copies a pass, the record as it stands, to `docs/acceptance/<YYYY-MM-DD>-<git describe>-<render path>.md`, from the day the pass started, the build its label names and the path its record names. It refuses a pass whose label is not a review run's, one that names no render path, and a file already there. No pass is committed yet: the first comes from the maintainer's next walk. One pass a batch is enough because a batch is the unit that reaches main: a pass between batches judges work that has not landed, and a pass for each batch puts the judgement next to the change it judges. Passes between batches stay in the passes directory. Each committed pass is evidence about the hardware it names (D3), and the comparison warns when two passes ran on different hardware (D4).
3. **Pictures.** On by default: `make vt-accept` builds with pictures unless `FEATURES` is named (D5).
4. **A language page** takes one answer, with the comment naming any style that looked wrong (D7).
5. **The UDHR text** stays as it is (D7).
6. **unsure** keeps its key, u: a page looked at and not judged is different from a page skipped.
7. **Fonts.** One pass walks both font sets (D6).

> Edited 2026-11-12: a records check found no committed pass and no tool that writes one where this item says. `feedback.sh --save` writes it, and a committed pass's name carries its render path, because a batch has a pass on each. The item read: "The steering session runs a pass on the build of each batch that goes from `stage` to main, compares it with the last committed pass, names any page that went from yes to no in the stage PR's body, and commits the pass on `integration` with the batch, as `docs/acceptance/<YYYY-MM-DD>-<git describe>.md`, the record as it stands."

## C notes: the C reference's demo

The C reference's `fork/demo/demo.sh` walked the section scripts in `fork/demo/sections/`, most of them links to tier 3's screen scripts, with the same footer of guidance. Its keys were 1 right, 2 wrong, 3 unsure, s skip, c comment, r redraw, b back and q quit. Each answer appended a line to `/tmp/kmscon-demo/feedback.tsv`: the time, a run id, the label, `TERM`, the size, the section, the rating and the note. `fork/demo/feedback.sh` printed one run and compared the latest run of each label side by side. A `# kit:` line put each page in a review kit, and `make vt-demo KIT=NAME` ran one kit. A picture page whose terminal lacked the protocol printed so and exited 0, and the operator rated it. The idea of committing one record per bring-home first appeared in the C reference's records for its conformance runs; the acceptance pass's cadence rests on its own grounds (D8).

## Where vtium departs from the C reference

- The answers are y, n, u and s, the guides' words, in place of 1, 2 and 3.
- Each pass is one record, rewritten whole after each answer, in a directory a reboot keeps; the C reference appended to one answers file in `/tmp`.
- A pass quit part way resumes at its first page without an answer.
- A page the build cannot show records skip by itself.
- A comparison is between two passes, by id or record path, and its exit status marks a page that went from yes to no; the C reference compared the latest run of each label.
- One pass covers every page; there are no review kits.
- The walk puts back the terminal state a page may have changed before the next page.
- Each pass names the hardware it ran on, and the comparison warns across hardware.
- Thirteen language pages, each walked in an outline and a bitmap font set with the fonts recorded; the C reference's demo ran in whatever font its console had.

## Consequences

### Positive

- The maintainer walks every visual page in one sitting, with keys only, and can stop and come back.
- Each pass names its build, so a regression between two builds shows as a page that went from yes to no, and the comparison's exit status lets the steering session check it.
- A record reads on its own: what ran, what each page should show, and what the operator said.

### Negative

- A pass takes most of an hour: 68 entries: the 35 pages with no font set of their own once each, the 13 language pages, 62-ink and 94-ink-move once in each of two font sets, and 33-script in three. A batch takes a pass on each render path. A page added later is unanswered in every earlier pass.
- The pages that need programs or file media, and the rows vtium does not draw yet, are not judged by a pass.
- The tests of the earlier demo in `tools/vt/tests/test_vt.py` move to `tools/vt/tests/test_accept.py`, and `vt.sh`, `run-vt.sh` and the Makefile change with the walk.
- A committed pass says nothing of other GPUs, display controllers or displays; vtium on other hardware needs its own pass.

### Neutral

- `feedback.tsv` in `/tmp/vtium-vt` is no longer written; files there from earlier runs stay until a reboot clears them.
- `docs/vt-review.md`'s section on the demo becomes "The acceptance pass".

## Alternatives Considered

- **An acceptance guide for `guide.sh`.** A guide step runs a command and asks y, n or skip, so each page could be a `run:` step. Rejected: a guide asks Enter before each step's command, records to a log of every guide, and has no back, no resume and no record per pass; the demo's walk already had the footer, the keys and back.
- **Keep appending to the answers file, and compute passes from it.** Rejected: a run id among many lines is not a pass a person can read, resume or commit, and `/tmp` does not survive a reboot.
- **Write the records into the checkout's `target/`.** Rejected: `cargo clean` removes them, and each worktree would hold its own passes.
- **Commit every pass.** Rejected: most passes look at work in flight, which has not landed, and the repository would grow with every look at the VT.
- **A pass per font set.** Rejected by the maintainer (D8): one pass shows the same page in both fonts one after the other.
