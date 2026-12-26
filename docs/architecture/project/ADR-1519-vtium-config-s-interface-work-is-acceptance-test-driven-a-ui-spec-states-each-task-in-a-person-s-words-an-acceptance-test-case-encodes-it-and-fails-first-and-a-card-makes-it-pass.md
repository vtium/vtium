---
contract: adr/v1
kind: decision
verb: add
capability: process
basis:
  - operator: aaronsb
    level: directed
    said: one of my goals at the end of this alpha release will be to run test scnearios against vtium-config, and I think we will find a lot of gaps and contradictions in the ui flow
    via: the steering session, 2026-12-15, in conversation
  - operator: aaronsb
    level: directed
    said: 'what I mean is: we might write tests that match vtium-config, but if we look at the test, it will read as a very poor ui flow. so this affords us to use the tests as a conduit to a ui spec'
    via: the steering session, 2026-12-15, in conversation
  - operator: aaronsb
    level: directed
    said: therefore we can rewrite the spec of how it should be used, which informs the test, then the test is immediately failing and we can fix the code
    via: the steering session, 2026-12-15, in conversation
  - operator: aaronsb
    level: guided
    paraphrase: true
    said: The method is acceptance test-driven development (ATDD), with behaviour-driven development's Given/When/Then shape.
    via: the steering session's words, 2026-12-15, in conversation; the steering session named the method and the maintainer agreed
  - standard: 'ISTQB Glossary, read 2026-12-15 through its public API (api.glossary.istqb.org/v1/terms/NAME), entries shown at https://glossary.istqb.org/en_US/term/NAME. acceptance test-driven development (ATDD): "A collaboration-based test-first approach that defines acceptance tests in the stakeholders'' domain language." behavior-driven development (BDD): "A collaborative approach to development in which the team is focusing on delivering expected behavior of a component or system for the customer, which forms the basis for testing."'
  - standard: 'ISTQB Certified Tester Foundation Level Syllabus v4.0.1, 2024-09-15 (https://www.istqb.org/wp-content/uploads/2024/11/ISTQB_CTFL_Syllabus_v4.0.1.pdf), sections 2.1.3 and 4.5.3 read in full on 2026-12-15. Section 2.1.3 says ATDD "Derives tests from acceptance criteria as part of the system design process" and "Tests are written before the part of the application is developed to satisfy the tests". Section 4.5.3: "ATDD is a test-first approach … Test cases are created prior to implementing the user story." "The first step is a specification workshop where the user story and (if not yet defined) its acceptance criteria are analyzed, discussed, and written by the team members. Incompleteness, ambiguities, or defects in the user story are resolved during this process. The next step is to create the test cases." "Test cases should be expressed in a way that is understandable for the stakeholders." "The test cases must cover all the characteristics of the user story and should not go beyond the story." "The acceptance tests then become executable requirements."'
  - evidence: 'Read by this record''s agent on 2026-12-15 on the candidate branch of ADR-1518''s build, at a5c80ac67, which merges into integration within the day. The 30 acceptance test cases sit in five folders under crates/vtium-config/tests/acceptance/: looks (13), heads-and-rules (5), fonts (5), install-and-restore (4) and effects (3). ADR-1208''s note of 2026-12-15 on D2 says: "The first macro presses Escape before Ctrl+S, because the look''s card has no Ctrl+S row in the key table." The macro refuse-builtin.vtmacro types a search for vtium-builtin, clicks it, presses Space and ends with `Expect At any.filter`; its comment says "the search finds it first, and its filter stays open over the Fonts tab." The case fonts/check-if-the-built-in-font-can-be-turned-off.case gives the console the font set mono, and its comment says "the console draws mono, so the Fonts tab names vtium-builtin only on its own line, where the macro clicks it". The case checks `check screen shows "always active"`, and vtium-config-core''s batch words hold "always active" both as the state of a built-in font (ALWAYS_ACTIVE) and inside the message "The built-in font is always active." (BUILT_IN_ALWAYS_ACTIVE). The use-case reader writes a case''s plan to plan.tsv, where each step''s `step` record holds the person''s sentence and its `macro` records hold the macro lines the sentence becomes (tools/use-cases/README.md, "The plan"). A case may carry `waits-for TEXT`, and both runners then report it as expected to fail until the defect is fixed. The design notes under docs/design-notes/vtium-config/ say of themselves: "The book is a reference, not a baseline … Nothing fails when the TUI differs from this book."'
  - evidence: 'Reported to this record''s agent by the steering session on 2026-12-15, from ADR-1518''s build: Space''s "always active" message repeats words that the Fonts tab''s facts pane already shows, so a test cannot tell whether Space said anything; and the Looks list''s preview and the Flow tab''s column headings read poorly when the field read takes a line as a label and its value.'
  - precedent: ADR-1518
  - precedent: ADR-1516
  - precedent: ADR-1505
  - precedent: ADR-1503
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "By family (Recommended) [one spec page for each family of tasks]"
    via: question tool, 2026-12-15, steering session 8fb25dae
    covers: ['one page per family of tasks, or one per tab']
  - operator: aaronsb
    said: "Yes (Recommended) [one card may build several tasks, each with its own case failing in the card's first commit]"
    via: question tool, 2026-12-15, steering session 8fb25dae
    covers: [several tasks in one card]
  - operator: aaronsb
    said: "yes [accept ADR-1519 and merge it]"
    via: chat, 2026-12-15, steering session 8fb25dae
observable:
  - The UI spec's index has one section for each folder of acceptance test cases, and a page for the rules that hold on every screen
  - Each task that the spec states names the acceptance test case that encodes it, once that case passes
  - In each card that builds a task of the spec, the first commit holds the task's case and the case fails there, and the last commit makes the case pass
  - No commit on integration's first-parent line holds a failing acceptance test case
  - The gap review of the cases sets each case's steps beside the keys each step costs, and flags each detour, the five in this record's basis among them
status: accepted
date: 2026-12-15
deciders:
  - aaronsb
related: [ADR-1518, ADR-1516, ADR-1505, ADR-1503, ADR-1208]
---

# ADR-1519: vtium-config's interface work is acceptance test-driven: a UI spec states each task in a person's words, an acceptance test case encodes it and fails first, and a card makes it pass

## Summary

- **Directed by the maintainer (2026-12-15):** changes to how a person uses vtium-config's TUI follow acceptance test-driven development (ATDD). A UI spec says, in a person's words, how they do each task. Each task of the spec becomes an acceptance test case in ADR-1518's Given/When/Then form. The case fails first, and a card changes the code until it passes. The maintainer steers at the spec: a task's flow is judged as prose before it becomes a case. The cases written for today's flow are read as a review of that flow, to find its gaps and contradictions.
- **Proposed by this record's agent, for the maintainer to confirm:** no failing case lands on integration. A card's first commit holds its task's case, seen failing, and its last commit makes the case pass (D3). The card's first commit rewrites in place the case that pins today's flow of the same task (D3). The gap review sets each case's steps beside the keys each step costs, from the plan the use-case reader writes, and flags each detour (D4). Whether that review is a tool is a slice of the build (D6). The spec lives in `docs/design-notes/vtium-config/ui-spec/`, with one page for each family of tasks and one page for the rules that hold on every screen (D5).
- **Trades away:** a change to how a task flows waits until the maintainer has judged the task's prose, so a small fix to a flow costs a spec edit first. A card's branch carries a commit whose case fails, so a bisect that walks into a card's branch can stop there. The cases stop recording whatever the TUI does today, and record what the spec asks.
- **One-way?** No. The spec is a set of design-note pages, and the loop is a working rule that the steering session's briefs carry. The cost is the maintainer's time on each task's prose, and it is spent one family of tasks at a time.
- **Probes:**
  - *Not confident (one page per family of tasks, or one per tab):* the spec has one page for each family of tasks, matching the five folders the cases sit in today. A task that crosses tabs then stays whole on one page. Should it have one page for each tab instead? Answer in a word: family, or tab. For family: a task is what a person does and what a case encodes, and making a look and using it on the console crosses the Looks and Flow tabs. Against: a reader who wants to judge one tab whole reads several pages. Lean: family (D5).
  - *Confident (several tasks in one card):* may one card build several tasks of the spec when one change to the code serves them all? Answer in a word: yes, or no. For: a rule that holds on every screen, such as Ctrl+S saving from wherever the person is, changes one key table and fixes many tasks. Against: a larger card, and a failure that names one task while several changed. Lean: yes, while each task keeps its own case and each case fails in the card's first commit (D3).
- **Inversion:** The decision sits between two ends. At one end, the tests record whatever the TUI does, so a poor flow passes and stays. At the other end, the spec is a document that nothing checks, as the book of vtium-config's screens is a reference that fails nothing when the TUI differs. Here the spec is prose that the maintainer judges, and each of its tasks is a test that fails until the code does what the prose says.

## Context

ADR-1516 made vtium-config's use cases into plans that two runners play, and ADR-1518 made each one an acceptance test case: preconditions, steps in a person's words, and expected results. The 30 cases were written to pass against the TUI as it is built. They record how a person does a task today, detours included.

The maintainer plans to run test scenarios against vtium-config at the end of the alpha release, and expects them to find gaps and contradictions in the UI flow. A test written to match the code can read as a poor flow, so the tests can lead to a UI spec. The spec is rewritten to say how vtium-config should be used, the test follows the spec and fails at once, and the code is fixed until the test passes. The steering session named the method acceptance test-driven development, with behaviour-driven development's Given/When/Then shape, and the maintainer agreed.

ADR-1518's build already met such detours. The first macro of ADR-1208 D2 presses Escape before Ctrl+S, because Ctrl+S does nothing on a look's card. A search's filter stays open over the Fonts tab after Space, so the macro refuse-builtin rests at the filter and not at the tab. When the console draws the built-in font, the Fonts tab names vtium-builtin twice, so a click by name cannot tell which line is meant. The case gives its console another font to dodge that. Space's message on a built-in font repeats the words "always active" that the facts pane already shows, so a test cannot tell whether Space said anything. The Looks list's preview and the Flow tab's column headings read poorly when a line is taken as a label and its value.

## Decision

### D1: the loop

vtium-config's interface work follows ATDD, which the ISTQB defines as "a collaboration-based test-first approach that defines acceptance tests in the stakeholders' domain language". Here the stakeholder is the person who uses vtium-config, and the maintainer speaks for them. The loop has four steps:

1. **The spec states the task.** A UI spec says in the person's words how they do one task with vtium-config: what they want, where they start, what they do, and what they see (D2).
2. **A case encodes the task.** An acceptance test case in ADR-1518's form encodes the task. Its preconditions are where the person starts, its steps what they do, and its expected results what they see. The case's title is the task's title.
3. **The case fails first.** Before the code changes, the case runs and fails at the first step where the TUI differs from the spec (ADR-1505, each new test seen failing first).
4. **A card makes it pass.** A card changes the code until the case passes, and the card's other tests still pass (D3).

The loop governs a change to how a task flows: which keys a step takes, what a screen offers, where the TUI rests, and what it says. A crash, a wrong value or another defect in a flow that already matches the spec is fixed as any defect is, with its test seen failing first.

### D2: the spec comes first, and the maintainer steers there

The maintainer judges a task's flow as prose in the spec, before the flow becomes a case. This is the specification workshop of the ISTQB's account of ATDD, where gaps and ambiguities in what is asked are resolved before any test is written. Prose is cheaper to judge and to change than a case or code. A poor flow shows in a sentence such as "Press Escape to leave the card, then press Ctrl+S".

The maintainer writes each task's flow, or approves a draft that an agent writes from the gap review (D4). A task's prose merges into the spec only with the maintainer's approval, as a decision that sets direction does. A spec task reaches a card only once it has merged.

Each task in the spec says, in the third person:

- what the person wants, in their words, which is the task's title and its case's title;
- where they start: the machine, the configuration and the screen;
- each step as the person would say it, with what the screen offers for it;
- what the person sees and what holds once the task is done.

Once its case passes, a task names that case by its path. A task that names no case is approved and waits for its card. A case's steps cover the task and do not go beyond it, as the ISTQB's account of ATDD asks.

The spec says how vtium-config should be used. Where the TUI differs from the spec, the TUI is what changes. The book of screens under `docs/design-notes/vtium-config/` keeps showing the TUI as it is built, and is redrawn from its macros after the cards land.

### D3: no failing case lives on integration

Each task of the spec becomes a card, which ADR-1505 sizes and verifies at V0 and V1. The card's first commit holds the task's case, and nothing else that changes behaviour. The author runs the case on that commit and watches it fail, and the card's report quotes the failure: the case's line, the step, and what the check found. The card's last commit makes the case pass. The card merges with `git merge --no-ff`, so integration's first-parent line never holds a commit whose case fails. The scoped review at V2 can check out the first commit and watch the case fail again.

A spec task does not land on integration as a case marked `waits-for`. That line stays for a defect that makes a case fail for a reason outside the case's own task. A case that waits on integration would be a backlog of spec tasks that no card owns.

Most tasks of the spec replace a case that pins today's flow of the same task. The card's first commit rewrites that case in place, under the same file name, to the spec's flow. The old steps leave in that commit, and git keeps them. Until its card, a case that pins today's flow stays as it is and goes on checking that flow, so the TUI cannot drift while its spec is written. Three other shapes follow the same rule:

- When the spec drops a task, the card removes the task's case, and the spec says why the task is gone.
- When the spec splits a task, or joins two, the card's first commit writes the cases the spec names and removes those it replaces.
- When the spec adds a task that no case covers, the card's first commit adds its case.

A case's screen baselines follow its steps. The card's first commit removes the baselines of the steps that changed. Its last commit writes the new flow's baselines, which stay unapproved until the maintainer's review at V3 (ADR-1503 D10 and D11).

Several tasks may share one card when one change to the code serves them all, such as a rule that holds on every screen (the second probe). Each task still has its own case, and each case fails in the card's first commit.

### D4: finding the gaps

The cases written for today's flow are read as a review of that flow, before any spec text is written. Each case's steps, its When, are set beside the keys each step costs. The use-case reader's plan holds both: each `step` record of `plan.tsv` carries the person's sentence, and the `macro` records after it carry the sentence's macro lines. A step that costs more than its sentence says, or a step that the person's goal does not explain, is a detour. The review flags each one:

- **A key that only leaves a place:** Escape pressed so that the next key works, as Escape before Ctrl+S on a look's card.
- **A state left behind:** a filter, a menu or a message that stays after the step that needed it, as the search's filter over the Fonts tab after Space.
- **A name dodged:** a precondition or a step chosen so that a label is found once, as in the case that gives its console another font.
- **A tab passed through:** a tab or a screen visited only on the way to another.
- **A result that cannot be told:** a step whose effect the screen does not set apart from what it showed before, as Space's "always active" beside the facts pane's.
- **A line that misreads as a field:** the field read takes the line as a label and its value, where a person would not. The Looks list's preview and the Flow tab's column headings are two such lines.
- **A comment that explains a step:** a comment in a case or a macro that says why a step is there. Such a comment usually explains a workaround.

The review's output is a list of detours for each task, sorted by family. Each detour becomes a question for the task's prose in the spec. The review changes no code and no case.

### D5: where the spec lives

The spec lives in [`docs/design-notes/vtium-config/ui-spec/`](https://github.com/vtium/vtium-config/blob/main/docs/design-notes/vtium-config/ui-spec/index.md), beside the book of vtium-config's screens and apart from it. Its pages are:

- `index.md`, which says how the spec is read and written and lists the families of tasks;
- one page for each family of tasks, named as the folder of its cases under `crates/vtium-config/tests/acceptance/`: `looks.md`, `fonts.md`, `effects.md`, `heads-and-rules.md` and `install-and-restore.md`;
- `every-screen.md`, for the rules that hold on every screen, such as which key saves, which key leaves a place, and when a search's filter closes.

Each task is a section of its family's page, and its heading is the task's title. A rule that many tasks rely on is stated once, on `every-screen.md`, and each task's prose relies on it without repeating it. A new family of tasks gets a page and a folder of cases of the same name.

A page for each family keeps each task whole on one page, and many tasks cross tabs. A task is what the person judges and what a case encodes (the first probe). The rules that hold on every screen get a page of their own, because several of today's detours are one such rule seen from different tasks.

### D6: what the build does

Each slice names what it proves.

1. **The spec's index.** The index page of `ui-spec/`, with a section for each family and for the rules on every screen, each empty but for what it will hold. This proves that the site builds with the page in its place.
2. **The gap review.** The review of D4 over every case, by family. Whether it is a tool that reads `plan.tsv` and prints the detours, a report written by hand, or both, is this slice's call. This proves that each case's steps and keys are set side by side, and that the five detours in this record's basis appear among the flagged ones.
3. **The spec, one family at a time.** The maintainer writes or approves each family's tasks and the rules on every screen. This proves nothing in the code. It ends when the family's page merges.
4. **The cards.** One card for each task, or for each group of tasks that one change serves (D3). Each proves that its cases fail in its first commit and pass in its last.

## Consequences

### Positive

- A poor flow shows in prose, where the maintainer judges it, before it shows in code.
- Each task of the spec is checked by a case, so the TUI cannot drift from the spec unnoticed.
- The cases stop recording workarounds, and a case's steps read as the task a person does.
- A rule stated once on `every-screen.md` fixes every task that relies on it, and its card shows which cases it fixed.

### Negative

- Each change to a flow costs the maintainer's time on prose before any code changes.
- A card's branch carries a commit whose case fails, so a bisect through a card's commits can stop there. `git bisect --first-parent` on integration passes over it.
- Until a task's card lands, its case keeps checking today's flow, detours included.
- The gap review costs a pass over 30 cases before the first spec text, and grows with each new case.

### Neutral

- The book of vtium-config's screens and the spec say different things until the cards land. The book shows what is built, and the spec what is asked.
- ADR-1505's levels and ADR-1518's case form stay as they are, and this record adds an order to the work they govern.

## Alternatives Considered

- **Fix the code from the gap review alone.** Each detour the review finds becomes a fix, and the case is edited to match. It is faster for a detour with one obvious fix. But the maintainer would judge flows only as finished code, and the maintainer asked to rewrite the spec first so that the spec informs the test.
- **Land each spec task's case first, marked `waits-for`.** The spec and its cases would reach integration together, and cards would follow. But integration would carry failing cases that no card owns, a backlog that grows faster than the cards that clear it. It would also give `waits-for` a second meaning beside a defect outside the task.
- **Write the spec as the cases themselves.** The case is an executable specification, so the maintainer would judge the case files directly. But a case carries preconditions written as files, macro sentences and checks, which hide the flow behind the test's machinery. Prose shows the flow, and the ISTQB's account of ATDD puts the specification workshop before the test cases.
- **Retire today's cases first.** Today's cases would be removed before the spec is written, and new ones added card by card. But the TUI would go unchecked between the two, and a card would lose the old case that shows what its change replaced.
- **One spec page for each task.** Each task would have a short page of its own, thirty and more in all. But a family's tasks share their preconditions and screens, and a reader would open many pages to judge one family.
- **One spec page for each tab.** It follows the TUI's own layout and the book's chapters. But a task that crosses tabs would be split or repeated, and a case encodes a task, not a tab (the first probe).
