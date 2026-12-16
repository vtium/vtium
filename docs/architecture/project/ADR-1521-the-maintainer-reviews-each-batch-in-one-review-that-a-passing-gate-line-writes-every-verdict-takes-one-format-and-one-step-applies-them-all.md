---
contract: adr/v1
kind: decision
verb: change
capability: harness
basis:
  - operator: aaronsb
    level: guided
    said: this work I'm more interested in having a unified experience for review and evaluation, and an automated experience for vtium-config, than perfection of wording in strings
    via: the steering session, 2026-12-16, in conversation; the maintainer chose to draft this record now, beside the UI spec of vtium-config that ADR-1519 orders
  - evidence: 'Surveyed by this record''s agent on 2026-12-16 at integration 17e186453, by reading the tools and counting files with find and grep. tools/picture-sheet/src/stores.rs lists 11 stores in 7 groups (tier 1, tier 2, vtium-render, the specimens, tier 3, vtium-config''s screens and its snapshots); the page draws pictures at 1:1, vtium-config''s text screens through vtium in unifont, and tier 1''s state baselines as their text; its Copy verdicts gives text that the maintainer pastes into the session, and Download approvals gives LIST<TAB>NAME rows that `make picture-sheet APPLY=FILE` takes off the lists (src/apply.rs). There are 18 files named unapproved.tsv holding 558 rows, two of them empty; tools/tier3/unapproved.tsv alone holds 157. tools/vt/accept.sh asks one question for each test case of tools/testcases on the card''s screens, then walks 40 page scripts in tools/vt/sections/; tools/vt/checks/ holds 17 guides; card.map has 72 rows. An answer is y, n, u or s with a comment, in a markdown pass record under ~/.local/state/vtium/acceptance, and four passes are committed under docs/acceptance/. `feedback.sh --tsv PASS` prints a pass''s answers as tab-separated rows. Tier 3 writes target/tier3/report.json and no page; its use-cases variant keeps look-N.png beside each look-for line in target/tier3/run/use-cases/ for the maintainer''s verdict, and no page carries those pictures. `make tier1-shots` and `make tier1-play` draw tier 1''s baselines and keep no verdict. `make tui-shots` draws the 153 screen baselines of crates/vtium-config/tests/screens/ as PNGs, unapproved ones marked, with no verdict form. `make strings-review` writes a read-only page of every words item. docs/specimens/ holds 259 PNGs in 9 profile folders and a simulated set. docs/showcase/ holds 14 PNGs that no baseline judges, reviewed in the pull request that takes a batch to main. crates/vtium-config/tests/acceptance/ holds 30 acceptance test cases in five folders, 3 state baselines and 1 unapproved row.'
  - evidence: 'Reported to this record''s agent by the steering session on 2026-12-16: a published review page holds at most 512 files, so a picture sheet larger than that is cut by hand with ONLY= and CHANGED=1; two cards in flight that day give the 18 lists one reader and build `make strings-export` and `make strings-import`, a CSV of the words items that is read back after it is edited.'
  - evidence: 'docs/design-notes/alpha16-test-inventory.md, "Proposed consolidation moves": move 4 merges vtium-config''s four text-screen stores into one set of macro test cases with one unapproved list, move 5 writes each key script of tests/screens.rs and each walk path as a macro, move 14 settles the 314 snapshots that fail on a difference with no approval record, and move 15 folds the unapproved lists into one field of each baseline.'
  - precedent: ADR-1503
  - precedent: ADR-1505
  - precedent: ADR-1501
  - precedent: ADR-1516
  - precedent: ADR-1517
  - precedent: ADR-1518
  - precedent: ADR-1519
  - precedent: ADR-1520
agent:
  name: Claude
  model: claude-opus-5-5
observable:
  - '`make review BASE=<commit>` writes target/review/index.html and its parts, each part''s files.json lists at most 512 files, and each item stands in exactly one part'
  - After `make gates` passes on a clean tree, target/review/ holds the review of HEAD against main's merge base; after a run that fails, it holds no review of that tree
  - A verdict file from a part and a VT pass's rows from feedback.sh apply in one `make review APPLY=...`, where a passed baseline leaves its unapproved list and a failed one becomes a row of target/review/fixes.tsv
  - The apply step refuses a pass on a baseline whose bytes differ from the bytes at the verdict file's HEAD
  - Each tier 1 card shows the picture that tier1-shots draws beside the baseline's text, with its `make tier1-play` command
status: proposed
date: 2026-12-16
deciders:
  - aaronsb
related: [ADR-1503, ADR-1505, ADR-1501, ADR-1516, ADR-1517, ADR-1518, ADR-1519, ADR-1520]
---

# ADR-1521: The maintainer reviews each batch in one review that a passing gate line writes, every verdict takes one format, and one step applies them all

## Summary

- **Guided by the maintainer (2026-12-16):** review and evaluation become one experience, and vtium-config's tests feed it automatically. The maintainer puts this ahead of the wording of vtium's strings.
- **Proposed by this record's agent, for the maintainer to confirm:** one command, `make review BASE=<commit>`, writes one review of a batch: an index and parts that each fit one published page (D1). The picture sheet grows into it. The review gathers every kind of evidence that a page can show: image baselines, state baselines drawn as screens, tier 1's questions, vtium-config's acceptance test cases as strips of their steps, tier 3's look-for pictures, changed words, and the results that judged themselves (D2). Every verdict is a row of one verdict file: an id, pass, fail or blocked, and a note (D3). One step, `make review APPLY=FILE...`, applies every verdict file, the console's included (D4). What needs time, keys, a font switch or the real display stays on a real VT, and the review lists those questions with the command that walks them (D5). A passing run of the full gate line writes the review by itself, in parts of at most 512 files, with the batch's own items first and the backlog last (D6). vtium-config's screens, acceptance test cases and look-for pictures reach the same review through the same stores (D7). The build runs in seven slices (D8).
- **Trades away:** each passing run of the full gate line takes a few minutes more to draw the review. The picture sheet's tool takes on more kinds of item, so it grows. The verdict text that the steering session reads from the page changes form. A batch's verdicts still come in two sittings, one at the page and one at a VT, though they now land in one file format and one step. Until the backlog of 558 unapproved rows is cleared, the review writes backlog parts that nobody may read.
- **One-way?** No. The review is tools in this repository, and its verdict file is a provisional format that ADR-1510 governs. The cost is the build.
- **Probes:**
  - *Not confident (when the review is written):* every run of the full gate line that passes on a clean tree writes the review into target/review/, against main's merge base. The steering session publishes it on the stage commit for V3, and on a wave's candidate only when you ask for an early look. Answer in a word: every run, or stage only. For: nobody cuts a sheet by hand, and the review shows the tree that the gates just drew. Against: each full run takes a few minutes more, and most of those reviews are never opened. Lean: every run (D6).
  - *Not confident (keeping the verdicts):* each review's verdict files are committed under docs/acceptance/, beside the VT pass records, and the baseline commit that applies them names them. Answer in a word: commit, or not. For: one lasting record of every verdict, image approvals included, which today live only in the session's text and in baseline commits. Against: one more file per batch, and an approval is recorded twice. Lean: commit (D4).
  - *Not confident (one set of words):* every verdict is pass, fail or blocked, the test results that ADR-1503 D11 names, and on a baseline a pass approves it. The VT keys stay y, n, u and s, and they map onto those words. Answer in a word: yes, or keep "approved". For: one vocabulary on the page, on the console and in the fix list. Against: approval testing says "approve" for a baseline, and the page's buttons say Approved today. Lean: yes, with the button labelled "Pass (approve)" (D3).
- **Inversion:** The decision sits between two ends. At one end, each tier keeps its own page, its own list and its own way to a verdict, which is where vtium is today: five ways in and three ways out. At the other end, one tool judges everything, the console included, and the real hardware drops out of the review. Here one page and one verdict path cover everything a page can show, the real VT keeps its walk, and its answers join the same verdict file.

## Context

On 2026-12-16 the maintainer said that this alpha's work is more about one experience for review and evaluation, and an automated experience for vtium-config, than about the wording of strings.

vtium is judged in tiers, and a person judges what no tier can (ADR-1503 D10, ADR-1505 V3). Each surface for that judgment was built for one tier or one need. This table lists every place where a person reviews vtium's output today, from the tree at integration 17e186453:

| Surface | Command | What it shows, and at what size | Where the verdict goes |
|---|---|---|---|
| The picture sheet | `make picture-sheet BASE=<commit>` (`tools/picture-sheet`) | A card for each baseline that moved, was added, or is unapproved, from the 11 stores of `stores.rs` in 7 groups. Pictures at 1:1, with before, after and the changed pixels. vtium-config's text screens drawn by vtium in unifont at 1:1. Tier 1's state baselines as their text. | Approved or Not approved and a note on each card. Copy verdicts gives text that the maintainer pastes into the session. Download approvals gives `LIST<TAB>NAME` rows, which `APPLY=FILE` takes off the lists. |
| The unapproved lists | read by each tier's runner and by the sheet | 18 files named `unapproved.tsv`, 558 rows: a key, a tab and the reason it waits. Tier 3's list holds 157 of them. | A row leaves its list when the maintainer approves the baseline. A card in flight gives the lists one reader. |
| The VT review | `make vt-accept` (`tools/vt/accept.sh`), `make vt-check GUIDE=` | On a real VT at the display's own resolution: one question for each test case of the test repository on the card's screens, then 40 page scripts, and 17 guides. `SHOTS=1` keeps a PNG of each page. | y, n, u or s and a comment, in a markdown pass record under `~/.local/state/vtium/acceptance`. Four passes are committed under `docs/acceptance/`. `feedback.sh --compare` compares two passes. A guide's answers go to the run's log. |
| Tier 3's report | `make tier3`, `make tier3-minimal` | `target/tier3/report.json`: each case's status with thumbnails of its baseline, capture and difference, and the size and memory figures. No page. | Its baselines reach the picture sheet. Its other results pass or fail on their own. |
| Tier 3's look-for pictures | `make tier3 VARIANTS=use-cases` | `look-N.png` beside each look-for line of an acceptance test case, in `target/tier3/run/use-cases/` (ADR-1516 D8). | Kept "for the maintainer's verdict", which no page or file collects. |
| Tier 1's questions | `make tier1-shots`, `make tier1-play` | Each tier 1 baseline drawn through vtium's renderer, and a live play of the same input. | The maintainer answers a short question in the session, and the steering session records it with `adr consider` (ADR-1503 D10). The picture sheet shows these baselines as text, not as the pictures ADR-1505 names. |
| The specimens | `make specimens` | The test card drawn for each display profile: 259 PNGs in 9 profiles and a simulated set, under `docs/specimens/`. | The picture sheet, one list row for each profile. |
| The strings | `make strings-review`; a card in flight builds `make strings-export` and `make strings-import` | A read-only page of every words item, its file and line, and where it shows. The card adds a CSV of the items that is read back after an edit. | The words are judged on the screens of the picture sheet (ADR-1520 D5). A new text goes into its words.rs by hand, or through the CSV once that card lands. |
| vtium-config's acceptance test cases | their tests, and tier 3's use-cases variant | 30 cases in five folders under `crates/vtium-config/tests/acceptance/`, with 3 state baselines of a screen after a step. | A case passes or fails its run. Its state baselines reach the picture sheet as TUI screens. |
| The TUI's screens as pictures | `make tui-shots` | The 153 screen baselines of `crates/vtium-config/tests/screens/` as PNGs at 1:1 in unifont, the unapproved ones marked, in `target/tui-shots/`. | None. The picture sheet now holds the same baselines. |
| The showcase | `make showcase` | 14 PNGs at 1920×1080 under `docs/showcase/`, which no baseline judges. | The pull request that takes the batch to main. |

Two surfaces carry a verdict form: the picture sheet and the VT review. Their verdicts come back in three ways: text pasted into the session with rows for `APPLY`, a markdown pass record, and an `adr consider` line written from the session's text. Four surfaces show evidence with no verdict at all: tier1-shots, tui-shots, the strings page, and tier 3's report and look-for pictures. The steering session starts each surface by hand and chooses each BASE. When a sheet holds more files than one published page can, the session cuts it by hand with `ONLY=` and `CHANGED=1`.

Much is already shared. The picture sheet reads every store of baselines, the TUI's screens and snapshots among them. Every list has one row format. The card questions of the VT review draw the same test cases that tier 1, tier 2 and the specimens run (ADR-1517 D1). What differs is the way in, which evidence a page shows, and the way out.

ADR-1519 makes vtium-config's interface work acceptance test-driven: the maintainer judges each task's flow as prose, and a case encodes the task. Moves 4, 5 and 14 of alpha.16's inventory turn every vtium-config screen into a state baseline of a macro test case with one unapproved list. Both add evidence that the maintainer judges, and both need a place on the same review.

## Decision

The figure shows the whole flow. On the left is what a passing gate line leaves in the tree, and tier 3's report when tier 3 ran on the same tree. In the middle is the review that `make review` writes. On the right the maintainer judges on the page and on a real VT. At the bottom, one step applies every verdict.

![One review for each batch. On the left, what a passing gate line leaves in the candidate's tree: tier 1's state baselines, tier 2's drawing of today, the specimens, vtium-config's screens, snapshots and acceptance test cases, the changed words items and each gate's result; below it, tier 3's report figures and the use cases' look-for pictures, when tier 3 ran on the same tree. Both feed make review, whose base is main's merge base. In the middle, the review: an index that says what to judge here, what to judge on a real console and what judged itself; first parts with what the batch moved or added; next parts with questions, case flows, look-for pictures and words; and dashed last parts with the backlog of unapproved baselines that did not move. On the right, the maintainer judges each item on the page as pass, fail or blocked with a note, which gives a verdict file of rows under the review's base and head; and walks the questions the batch reaches on a real VT with make vt-accept, whose pass record feedback.sh turns into verdict rows. Both reach make review APPLY, which applies every verdict in one step: a pass takes the baseline off its unapproved list, a fail or blocked becomes a row of the fix list, a question's answer an adr consider line for its record, a word's new text a CSV row for make strings-import, and the verdict files are committed under docs/acceptance.](figures/ADR-1521-one-review.svg)

### D1: one review, from one command

A batch's review is one review, and `make review BASE=<commit>` writes it into `target/review/`. HEAD is the current commit unless `HEAD=` names another. The review covers every item that moved or was added between BASE and HEAD, and every item that a list still holds as unapproved.

The picture sheet's tool grows into the review, and no second tool is built beside it. The tool already reads every store of baselines through git, draws each kind at 1:1, and writes the rows that its apply step reads. `make picture-sheet` stays as a name for the same command until the docs and the steering page move to `make review`.

The review is an index and its parts (D6). The index has three sections:

- **To judge here:** each part, with the count of its items by kind.
- **To judge on a real console:** the VT questions that the batch reaches, and the commands that walk them on the GPU path and on the CPU path (D5).
- **What judged itself:** each gate's result from the run, the minspec binary's size against its budget, tier 3's statuses and figures when its report is of this tree, and each acceptance test case's result in each runner, a case that `waits-for` a defect included. These carry no verdict form. A person reads them as context, and a concern about one goes in the note on the whole review (D3).

One review session for the maintainer is: open the index, walk the parts in order, and copy each part's verdicts into the session. Then walk the console's questions on a VT, if the index lists any. The steering session applies both with one command (D4).

### D2: what the review shows, and how

Every kind of evidence that a page can show is an item of the review, and each kind shows as the maintainer judges it best:

| Item | Comes from | How it shows | What the verdict says |
|---|---|---|---|
| Image baseline | tier 2, the test repository's tier 2, vtium-render's pictures, the specimens, tier 3 | At 1:1: before, after and the changed pixels for a moved one, alone for a new one. An unapproved one is held against today's drawing where its tier wrote one, as the sheet does now. | pass approves it |
| State baseline of the terminal | tier 1's corpus, its scenarios, the test repository's tier 1 | The picture that tier1-shots draws through vtium's renderer, at 1:1, beside the baseline's text, with its `make tier1-play` command. This is the picture that ADR-1505 V3 names. | pass approves it |
| TUI screen | vtium-config's screens, snapshots and acceptance test cases' baselines | Drawn by vtium in unifont at 1:1, as the sheet draws it now. | pass approves it |
| A flow | an acceptance test case whose steps or baselines changed (D7) | A strip: for each step, the person's sentence, the macro lines it became, and the screen after it. | pass accepts the flow; a note may name a step |
| Tier 1 question | ADR-1503 D10's third step: a case that the fresh reviewer could not settle | The specification's words, the readings, the reading vtium follows, and the case's picture. | the note names the reading chosen |
| Look-for picture | tier 3's use-cases variant, when its run is of this tree | The real screen at 1:1 under the case's look-for words (ADR-1516 D8). | pass or fail |
| Changed words item | each words.rs item whose text differs from BASE's | The old and the new text, and a link to each item on the review whose screen shows the words. | pass, or fail with a new text in the note |
| VT question | the test cases and pages that the batch reaches | Listed on the index with the command that walks them. It is judged on the console (D5). | pass, fail, blocked or skip, from the pass record |

A words item comes onto the review only when its text changed. A word is judged where it shows, so most words are judged on the screens. The item lets the maintainer write a better text straight into the verdict, and the apply step hands that text to the strings tool (D4). The maintainer put the wording behind review and automation, so the words are the last slice of the build (D8).

The showcase stays out of the review. Its pictures judge nothing, and the maintainer reads them in the pull request that takes the batch to main, beside the README and the pages that show them.

### D3: one verdict format

Every verdict is one row of a verdict file: a tab-separated text file whose first lines say what was judged, then one row for each item judged.

- **The header.** A review's verdict file starts with `# review BASE HEAD`, the two commits the review was written for. A VT pass's rows start with `# pass ID`, the pass's id, and its record names the render path and the machine.
- **The id.** A baseline's id is its file's path from the checkout's root, as `tools/tier3/baselines/2d-1280x800/blocks.png`. The apply step finds the baseline's list and row through the store table, as the sheet does today, so the id stays the same when move 15 folds the lists into a field of each baseline. Any other item's id is the path of the file that defines it, then `#` and its name inside the file: `crates/vtium-config/tests/acceptance/looks/NAME.case#step-3` for a look-for picture, `crates/CRATE/src/PATH/words.rs#NAME` for a words item, and `vt#NAME` for a VT question, NAME being the name the pass record gives it. A flow and a tier 1 question take the path of their case.
- **The verdict.** One of `pass`, `fail` and `blocked`, the test results of ADR-1503 D11. A pass on a baseline approves it. Blocked means the maintainer cannot judge the item now, and says why in the note. A VT question may also be `skip`, as the walk records a page that cannot show. The VT keys stay y, n, u and s, and they read as pass, fail, blocked and skip (the third probe).
- **The note.** Free text, which may be empty. A tier 1 question's note names the reading chosen. A words item's note may hold `text:` and the new text.
- **The whole review.** A row whose id is `review` and whose verdict is `-` holds a note on the whole review, such as a concern about a figure on the index.

The page writes this file from the maintainer's picks, as Copy verdicts and Download approvals do today. The same text is what the maintainer pastes into the session, so the session reads the same rows that the apply step reads.

### D4: one apply step

`make review APPLY=FILE...` reads one or more verdict files, a review's and a VT pass's, and applies each row:

- **A pass on a baseline** takes the baseline off its unapproved list, through the one reader of the lists. A list row that names several baselines, such as a tier 1 test case in each of its views, leaves only when every baseline it names has passed, as the sheet's rule is today. The step refuses a pass on a baseline whose bytes in the working tree differ from its bytes at the file's HEAD, because the maintainer approved what HEAD held.
- **A fail or a blocked** becomes a row of `target/review/fixes.tsv`: the id, the verdict and the note. ADR-1505 makes the verdicts the fix list, and this file is that list for the steering session's fix round.
- **A tier 1 question's answer** becomes an `adr consider` command line in `target/review/consider.sh`, for the record that governs the case. The steering session reads each line and runs it, because choosing the record and checking the quote is the session's work (ADR-1503 D10).
- **A words item's new text** becomes a row of a CSV in the form that `make strings-export` writes, so `make strings-import` puts it into its words.rs.
- **The verdict files** are copied under `docs/acceptance/`, named by the review's date and HEAD, beside the VT pass records (the second probe). The baseline commit that holds the lists' changes names them.

The step changes only the working tree and `target/review/`. The steering session commits the result as a baseline commit, as tools/AGENTS.md sets out.

### D5: what stays on a real VT, and why

A question stays on a real VT when what it judges needs a live terminal. ADR-1517 D1 names four reasons: something that happens over time, the person's keys or the pointer, a font set the walk switches to, and pictures that the image helper decodes or that are sized to the cell the terminal reports. The hardware path adds a fifth. Tier 2 draws in memory and tier 3 draws in a virtual machine, so neither shows the real display, the GPU's drawing or the machine's fonts. The pass of 2026-12-02 found five defects that every automated tier had passed, each in the gap between the test environment and a real install. A card test answered no on a VT, whose image baseline passed on the page, isolates that hardware path (ADR-1517 D1).

So the VT review stays a walk of its own on the console, and the review does not draw its questions. The review's index lists the questions that the batch reaches: each test case whose fixture or baselines changed since BASE, each page in `tools/vt/sections/` whose script changed, and each question that no committed pass has answered. It prints the `make vt-accept` command that walks only those, once for the GPU path and once for the CPU path. The full pass still runs twice in each set of waves that moves towards a release, as the steering page sets.

The pass record keeps its form (ADR-1501 D3). `feedback.sh --tsv` already prints a pass's answers as rows. It gains the verdict file's form, so the same apply step reads a pass beside a review.

### D6: written at the end of a passing gate line

When `make gates` passes on a clean tree and records its pass, it then runs `make review` with BASE set to the merge base of HEAD and `origin/main`, which is the batch so far. A run that fails writes no review, because a tree that fails a gate is not ready for a person's eye. The review's own failure prints a warning and leaves the gates' result as it is, as the minspec size report does.

The gate line is the right place for three reasons. Its tier 2 run has just drawn today's pictures in the same tree, so an unapproved baseline is held against what vtium draws now. Its tier 1, specimens and vtium-config runs have just judged the same baselines that the review shows. And nobody chooses a BASE or cuts a sheet by hand. Tier 3 is not in the gate line, so its report and look-for pictures join the review only when the report's `tools` field names a commit with HEAD's tree. Otherwise the index says that tier 3 has not run on this tree. The steering session can still run `make review BASE=<commit>` by hand for a narrower look.

**Parts.** A published page holds at most 512 files, so the review writes parts, each with its own page and its own `files.json` of at most 512 files. The index links every part. The parts come in a fixed order:

1. What the batch moved or added, by group in the sheet's order.
2. Tier 1's questions, the flows, the look-for pictures and the changed words.
3. The backlog: baselines that only an unapproved list names and that did not move between BASE and HEAD.

A group larger than one part splits in the order of its ids, and each part names the first and last ids it holds. Each item stands in exactly one part. The steering session publishes the first two kinds of part for V3, and the backlog parts only when the maintainer asks for them. This replaces `ONLY=` and `CHANGED=1` as the way a large sheet is cut.

### D7: vtium-config's automation feeds the same review

vtium-config's tests reach the review through the same stores and the same verdict file:

- **Its screens.** Moves 4, 5 and 14 of alpha.16's inventory make each vtium-config screen a state baseline of a macro test case, with one unapproved list. Those baselines come onto the review as TUI screens, as the sheet already draws them. The store table changes in one row for each store that a move folds, and the review needs nothing more.
- **Its acceptance test cases.** ADR-1519 has the maintainer judge each task's flow as prose before a card builds it. Once a case encodes the task, the review shows the case as a flow: a strip of its steps, each with the person's sentence, the macro lines from the use-case reader's `plan.tsv`, and the screen after the step. A case comes onto the review when its steps or its baselines changed. The maintainer then judges the built flow as a whole, beside the prose it encodes, and not as separate snapshots. A step's screen that is a state baseline is still approved as a baseline. The flow's verdict says whether the flow reads as the spec asks.
- **Its look-for pictures.** Tier 3's use-cases variant keeps the real screen after each look-for line. These come onto the review as items with pass or fail, so the verdict that ADR-1516 D8 asks for has a place to go.
- **Help and fixes.** The macros of help and of fixes are tested by macro test cases like any other. Their screens come in as TUI screens, and they need no item of their own.

### D8: the order of the work

Each slice names what it proves. ADR-1505 sets which checks each slice runs.

1. **One verdict format and one apply step.** The sheet writes the verdict file of D3, and its apply step reads it: a pass takes a baseline off its list through the one reader, and a fail or blocked becomes a row of the fix list. This proves that a verdict file from a sheet applies, that a planted fail lands in the fix list, and that the step refuses a pass on a baseline whose bytes moved after HEAD.
2. **Tier 1 as pictures, and its questions.** The sheet draws each tier 1 baseline with tier1-shots' renderer beside its text, with its play command. A tier 1 question comes onto the page from a file that the fresh reviewer writes, and its answer becomes an `adr consider` line. This proves that each tier 1 card shows the same picture that `make tier1-shots` draws, and that an answered question gives one `adr consider` line that names the case and the reading.
3. **Parts and the index.** The review writes its index and its parts in D6's order. This proves that a review of more than 512 files writes parts of at most 512 files each, with each item in exactly one part, and that the backlog comes last.
4. **At the end of the gate line.** `make gates` writes the review once every gate has passed on a clean tree, with each gate's result on the index, and tier 3's figures when its report is of this tree. This proves that a passing run writes the review, that a failing run writes none, and that a tier 3 report of another tree is left out with the reason given.
5. **The console's share.** The index lists the VT questions that the batch reaches with the commands that walk them, and `feedback.sh --tsv` writes the verdict file's form. This proves that a pass of the listed questions applies beside a review's verdicts in one step, and that a no becomes a row of the fix list.
6. **vtium-config's flows and look-for pictures.** An acceptance test case whose steps or baselines changed shows as its strip, and tier 3's look-for pictures show as items. This proves that a case with a moved baseline shows as one strip with a screen for each step, and that a look-for picture from a run of this tree takes a verdict. It follows moves 4, 5 and 14, whose stores it reads.
7. **The words.** A changed words item shows with its old and new text and links to the screens that show it, and a new text in its verdict reaches the strings tool's CSV. This proves that a new text written on the review arrives in its words.rs through `make strings-import`. It follows the card that builds the CSV.

## Consequences

### Positive

- The maintainer has one place to start a review, one file format for every verdict, and one step that applies them.
- No sheet is cut by hand. A passing gate line leaves a review ready to publish, of the tree it just judged.
- Every verdict that a surface asks for has a place to go, the look-for pictures and tier 1's questions included.
- An approval is always of what HEAD held, so a baseline that moves after the review cannot be approved by an old verdict.
- vtium-config's flows reach the maintainer as flows, which is how ADR-1519 judges them.
- With the verdict files committed, each batch's review is on record beside its VT passes.

### Negative

- Each passing run of the full gate line takes a few minutes more, for a review that is often not opened.
- The picture sheet's tool takes on four new kinds of item, so it grows and needs care to stay readable.
- The backlog of unapproved baselines is written into every review until it is cleared.
- The judgment on the console still takes a second sitting, at a VT.
- The steering session reads a new form of verdict text, and the steering page and AGENTS.md change with it.

### Neutral

- The pass record, the unapproved lists and the store table keep their forms. The review reads them.
- ADR-1503 D10's ladder and ADR-1505's levels stay as they are. The review is where V3's picture page and the drift review live.
- When this record is accepted, ADR-1505 D1's paragraph on V3, ADR-1503 D10's drift review, tools/AGENTS.md, docs/contributing/steering.md and the picture sheet's README gain notes or edits that name the review.

## Alternatives Considered

- **Keep each surface and write a guide that lists them.** The guide would tell the steering session which command to run for each kind of evidence. It costs nothing to build. But the maintainer would still read several pages and answer in three forms, and the look-for pictures and tier 1's questions would still have no place to go. The maintainer asked for one experience, not a list of them.
- **A new review tool beside the picture sheet.** It would start clean, with a model of items from the start. But the sheet already reads every store through git, draws each kind at 1:1, and holds an approval against today's drawing. A second tool would duplicate that and split the stores' table in two.
- **Bring the VT walk into the review.** The page would show the card's questions as pictures, and the console would be left for the pages that need time or keys. But a card question on the console judges the real display, the GPU's drawing and the machine's fonts, which no picture in memory shows, and the pass of 2026-12-02 found its defects there. The page already shows the same test cases' image baselines.
- **Write the review only on the stage commit.** Fewer reviews would be written. But a wave whose cards move pictures could not be looked at before stage, and the steering session would choose when to write one, which is the hand step this record removes. This is the first probe's other answer.
- **Show strings only on the screens.** The review would carry no words items, and the words would be judged only where they show. But a better text found on the review would have no way into the code except by hand. The item costs one row for each changed text, and it is the last slice.
- **Keep the verdict files out of git.** The baseline commits already record each approval. But a fail, a blocked and a note would leave no record once the fix round ends. This is the second probe's other answer.
