---
contract: adr/v1
kind: decision
verb: change
capability: harness
amends:
  - 'ADR-1208#D2: the grammar'
  - 'ADR-1208#D8: the scenario tests play macros'
  - 'ADR-1516#D3: a step in a person''s words becomes macro steps'
  - 'ADR-1516#D4: what a step may check, and how each runner reads it'
basis:
  - operator: aaronsb
    level: directed
    said: the goal is to likely read the screen as a whole, or specific fields. I'd like to think about how a gherkin format might be written for tests, and how the test can call an automation script without having the two become part of the same system. the goal is to not over-build a scripting engine either. it's intention is to ease interactive help within the tui, and act as the necessary test harness to verify the application delivers as it is intended.
    via: the steering session, 2026-12-14, in conversation, on the first question of alpha.16's test inventory (commands, and reading values back)
  - operator: aaronsb
    level: directed
    said: gherkin is a named type of test. I dont necessarily need to name it that in file name. a test case that can be consumed is sufficient.
    via: the steering session, 2026-12-14, in conversation
  - operator: aaronsb
    level: directed
    said: let's just make sure what I'm asking for is defined in real terms not mine.
    via: the steering session, 2026-12-14, in conversation
  - operator: aaronsb
    level: directed
    paraphrase: true
    via: the steering session, 2026-12-14, in conversation; the maintainer's answers on the pull request of alpha.16's test inventory
    said: 'A macro acts and a test case checks. A macro keeps its action steps and Expect At, as a synchronization point, so that in-app help and a fix never press a key on the wrong screen. Expect "TEXT", Expect Not, Expect Saved, Expect Unsaved and Expect Exited leave the macro grammar, and their checks move into test cases as expected results. The macro grammar gains no command step, no variables, no branches and no loops; this replaces the earlier answer that would have added a command step to macros. A vtium-config acceptance test is a test case with preconditions, steps and expected results, the structure Gherkin uses, in vtium''s own file type, not named Gherkin. One file has two readers: the test runner runs it and the help pages render it. Its steps are declarative, in a person''s words, and each resolves to macro steps through the player. Its expected results read the whole screen against a state baseline, one field found by its label, the configuration document or draft, and a command''s exit status and output, and its steps may run a command. Reading the running vtium on a real console stays with tier 3''s runner. The test runner calls the macro player through one interface: play a macro or a step, read the screen as text, find a field by its label. The player knows nothing of test cases. The test runner lives in test code only; macros and the player ship. Every part is named in standard testing terms.'
  - evidence: 'Read by this record''s agent on 2026-12-14 at integration 51317c3f4. The tree holds 38 macro files (`*.vtmacro`, and the `*.tape` files under docs/scenarios/ that crates/vtium-config/tests/doc_scenarios.rs plays). A script counted 103 steps that this record takes out of the grammar (`Expect "TEXT"`, `Expect Not`, `Expect Saved`, `Expect Unsaved`, `Expect Exited`) in 26 of them: the 3 macros under crates/vtium-config/tests/scenarios/macros/, the 2 under crates/vtium-config-tui/tests/macros/ that hold such steps, 3 fuzz seeds under crates/vtium-config-macro/fuzz/seeds/parse/, the fixes fonts-not-active and look-fonts-not-active under crates/vtium-config-core/src/fixes/, the 8 chapter macros under tools/tui-review/book/ and the 8 tapes under docs/scenarios/. The other 10 fix macros, cullet-11-live.vtmacro and the seed record-2.vtmacro hold none. docs/configure.md shows a macro that ends with `Expect "font-size"`. The use-case reader (tools/use-cases) writes a `Press` step with a label as `Expect "[Ctrl+S] Save"` and then the key. The stand-in runner (crates/vtium-config/tests/scenarios/use_cases.rs) plays the real binary on a pty with `--macro - --live --macro-debug DIR` and reads each step''s screen from the player''s step file. A fix plays through the same player, and a step that fails ends the fix with a line saying why (crates/vtium-config-tui/src/player/fix.rs). The top row shows a count of changes not saved (crates/vtium-config-widgets/src/roles.rs).'
  - standard: 'ISTQB Glossary, read 2026-12-14 through its public API (api.glossary.istqb.org/v1/terms/NAME), entries shown at https://glossary.istqb.org/en_US/term/NAME. test case: "A set of preconditions, inputs, actions (where applicable), expected results and postconditions, developed based on test conditions." precondition: "The required state of a test item and its test environment prior to test execution." expected result: "The observable predicted behavior of a test item under specified conditions based on its test basis." test oracle: "A source to determine an expected result." test harness: "A collection of drivers and test doubles needed to execute a test suite." driver: "A component or tool that temporarily replaces another component and controls or calls a test item in isolation." stub: "A type of test double providing predefined responses." keyword-driven testing: "A test automation approach in which test scripts contain keywords and supporting files that contain scripts that implement those keywords." acceptance testing: "A test level that focuses on determining whether to accept the system." acceptance criteria: "The criteria that a work product must satisfy to be accepted by the stakeholders."'
  - standard: 'ISTQB Certified Tester Advanced Level Syllabus, Test Automation Engineer, version 2016 (https://www.istqb.org/wp-content/uploads/2024/11/ISTQB-CT-TAE_Syllabus_v1.0_2016.pdf), read in full in section 3.1 on 2026-12-14: the generic test automation architecture (gTAA) "is structured into horizontal layers" for test generation, test definition, test execution and test adaptation. The test definition layer "supports the definition and implementation of test suites and/or test cases. It separates the test definition from the SUT and/or test system technologies and tools." The test adaptation layer "provides the necessary code to adapt the automated tests for the various components or interfaces of the SUT", and its tools support "Controlling the test harness" and "Interacting with the SUT". The successor, Certified Tester Advanced Level Test Automation Engineering (CTAL-TAE) v2.0 of 2024-05-03 (https://www.istqb.org/wp-content/uploads/2024/11/ISTQB_CTAL-TAE_Syllabus_v2.0.pdf), section 3.1.1, keeps the four as the gTAA''s capabilities, described in nearly the same words, and its section 3.1.4 says that BDD "leverages a natural language format (i.e., given, when, and then) in formulating acceptance criteria that can be used as automated test cases".'
  - standard: 'ISTQB Certified Tester Foundation Level Syllabus v4.0.1, 2024-09-15 (https://www.istqb.org/wp-content/uploads/2024/11/ISTQB_CTFL_Syllabus_v4.0.1.pdf), read 2026-12-14: section 2.1.3 says BDD "Expresses the desired behavior of an application with test cases written in a simple form of natural language … usually using the Given/When/Then format", and section 4.5.3 says acceptance test cases "contain sentences in natural language involving the necessary preconditions (if any), the inputs, and the postconditions."'
  - standard: 'ISO/IEC/IEEE 29119-5:2024, Software and systems engineering — Software testing — Part 5: Keyword-driven testing, second edition, 2024-12; its first edition is of 2016. Read 2026-12-14 in the publisher''s preview of the cover, the introduction and the scope (https://vde-verlag.de/iec-normen/preview-pdf/info_isoiecieee29119-5{ed2.0}en.pdf), not the normative clauses: "The term ''keyword'' refers to the elements which are, once defined, used to compose test cases, such as with building blocks."'
  - evidence: 'Cucumber''s documentation, read 2026-12-14. The Gherkin reference (https://cucumber.io/docs/gherkin/reference/): "Gherkin uses a set of special keywords to give structure and meaning to executable specifications"; "Given steps are used to describe the initial context of the system"; "When steps are used to describe an event, or an action"; "Then steps are used to describe an expected outcome, or result." Step definitions (https://cucumber.io/docs/cucumber/step-definitions/): "A Step Definition is a method with an expression that links it to one or more Gherkin steps." Writing better Gherkin (https://cucumber.io/docs/bdd/better-gherkin/): "Declarative style describes the behaviour of the application, rather than the implementation details. Declarative scenarios read better as ''living documentation''."'
  - evidence: 'Read 2026-12-14. Playwright''s locators (https://playwright.dev/docs/locators): "page.getByLabel() to locate a form control by associated label''s text." Martin Fowler, "PageObject", 10 September 2013 (https://martinfowler.com/bliki/PageObject.html): "A page object wraps an HTML page, or fragment, with an application-specific API", and "I favor having no assertions in page objects", except that "These assertions are those that check the invariants of a page or the application at this point, rather than specific things that a test is probing." Martin Fowler, "TestDouble" (https://martinfowler.com/bliki/TestDouble.html): "Test Double is a generic term for any case where you replace a production object for testing purposes." Selenium''s documentation, Waiting Strategies (https://www.selenium.dev/documentation/webdriver/waits/): the processes "often end up in a race condition where sometimes the browser gets into the right state first … and sometimes the Selenium code executes first", and its waits are "mechanisms for synchronization".'
  - precedent: ADR-1208
  - precedent: ADR-1516
  - precedent: ADR-1503
  - precedent: ADR-1505
agent:
  name: Claude
  model: claude-opus-5-5
observable:
  - A macro with `Expect "TEXT"`, `Expect Not`, `Expect Saved`, `Expect Unsaved` or `Expect Exited` is refused before its first step, with the file, the line and a sentence saying that a check belongs in a test case
  - Every macro and tape in the tree parses and plays, and holds no check but `Expect At`
  - A test case's expected result on a field fails when a planted defect changes that field's value, and the failure names the case's line, the field, the value read and the keys from the start
  - A test case whose screen differs from its state baseline fails, and shows the rows that differ
  - A `Press` step whose label the screen does not offer fails at that step, naming the key and the label
  - Both runners play the 29 cases in the three-part form
  - vtium-config's binary holds no code of the test case reader or the runners
status: proposed
date: 2026-12-14
deciders:
  - aaronsb
related: [ADR-1208, ADR-1516, ADR-1503, ADR-1505, ADR-1403, ADR-1206]
---

# ADR-1518: vtium-config's test cases check and its macros act: a test case in Given When Then form reads the screen, a field, the configuration or a command, and calls the macro player through one interface

## Summary

- **Decided by the maintainer (2026-12-14):** a macro acts, and a test case checks. A macro keeps its action steps, and `Expect At` as a synchronization point, so that in-app help and a fix never press a key on the wrong screen. Its other `Expect` steps leave the grammar, which gains no command step, no variables, no branches and no loops. A test of whether vtium-config delivers what a person asked for is a test case in three parts: preconditions, steps and expected results. That is the structure of Gherkin's Given, When and Then, kept in vtium's own file type. The test runner runs the file, and the help pages render it. An expected result reads the whole screen against a state baseline, one field found by its label, the configuration, or a command's exit status and output. The test runner reaches the macro player through one interface, and the player knows nothing of test cases. The test runner lives in test code, while macros and the player ship. Each part carries its standard testing name.
- **Proposed by this record's agent, for the maintainer to confirm:** the player lists each screen's fields beside the screen in debug mode's step file, so a runner in another process reads a field as an in-process runner does (D4). A `Press` step that names a label checks the label in the test runner, not in a macro step (D3). `Expect Saved` and `Expect Unsaved` become expected results on the top row's count of changes not saved (D2). The spelling in D6's examples stands until the build settles the grammar.
- **Trades away:** a macro on its own no longer says whether its action worked. A fix whose action silently does nothing ends at its `Expect At` without a failure, and only the fix's test case catches it. A macro that is a test today becomes a macro and a test case that plays it, so one test is two files. The file is not Gherkin, so Cucumber's tools and editors cannot read it.
- **One-way?** No. The grammar loses five steps in one crate, and the test case format is the use-case reader's own. The costly part is the rewrite: 103 steps in 26 macro files, and 29 cases.
- **Probes:**
  - *Confident (one file, two readers):* the help page shows the same file that the test runs, so a help page cannot describe steps that no longer work. Is that the test case that can be consumed, as you asked? Lean: yes, because the use cases already carry `intro`, `note` and `look-for` lines for a help page. Against: a help writer can use only the sentence forms that have a keyword behind them (D3).
  - *Not confident (a field read from another process):* tier 3's runner and the stand-in runner play the real binary, so they read a field from the player's step file, which would list the fields the TUI shows with their labels and values. For: the player finds a field from the TUI's state, as `Choose … For` does, so every runner reads the same answer. Against: debug mode writes one more list for each step, and a run without debug mode cannot read a field from outside. The other way takes a field from the screen's text, as the line that begins with the label. It needs nothing new, but it guesses where the TUI knows. Lean: the step file (D4).
- **Inversion:** The decision sits between two ends. At one end the macro grows into a scripting language that acts, checks and runs commands, so help and the tests share one system and help carries the tests' machinery. At the other end the tests drive the TUI's state machine in Rust, and macros stay a feature for people that no test plays. Here a product feature, the macro player, serves as the tests' adaptation layer, and every check stays on the test side of one interface.

## Context

ADR-1208 gave vtium-config macros: short scripts of keys, clicks and checks that one player plays against the TUI's state machine. The same player plays a problem's fix in the open session, and Help's Show me will play macros too. ADR-1516 made vtium-config's use cases, how-tos in a person's words, into plans that two runners play: one against a stand-in console, and one against a real console in tier 3's VM. A use case's steps become macro lines, and its `check` lines read the console, the screen, the commands' output and the files.

So checks live in two places: a macro checks with `Expect`, and a use case with `check`. The inventory of vtium's tests for alpha.16 asked whether the macro grammar should also gain a step that runs a command, so that every vtium-config test could be a macro. The maintainer answered with a split instead. A test reads the screen as a whole or one field, help and the tests share the automation without becoming one system, and nothing grows into a scripting engine. The maintainer also asked that each part be named in standard testing terms, as ADR-1503 D11 already names vtium's other tests.

## Decision

### D1: a macro acts

A macro's steps are actions, with one kind of check. The actions stay as ADR-1208 D2 lists them: keys by name with any modifier, counts, `Type`, `Click`, `Click Mouse`, `Choose`, `Choose … For`, `Erase`, `Sleep`, `Screenshot` and `Set Live`, with comments between them. The check that stays is `Expect At STATE`.

`Expect At` is a synchronization point. The player already waits before each step until the TUI rests (ADR-1208 D3), so `Expect At` reads the place where the TUI came to rest. When that place is another one, the macro stops. So the keys after it reach only the screen they were written for, whether a test, a help page or a fix plays them. It checks the application's state at that point, not what a test probes. That is the one kind of check that Fowler's page object pattern keeps in the layer that drives a user interface.

Five steps leave the grammar: `Expect "TEXT"`, `Expect Not "TEXT"`, `Expect Saved`, `Expect Unsaved` and `Expect Exited N`. The parser refuses each one with its line and a sentence saying that a check belongs in a test case. Each check they made moves into a test case as an expected result (D2).

The grammar gains no step that runs a command, and no variables, branches or loops. A test case runs a command as a step of its own (D3). A macro stays a list of what a person would press, with the places where it makes sure of the screen.

The build rewrites the macros that hold the steps that leave, 103 steps in 26 files:

- the three macros under `crates/vtium-config/tests/scenarios/macros/`, and `cullet-11.vtmacro` and `refuse-builtin.vtmacro` under `crates/vtium-config-tui/tests/macros/`;
- the macro crate's fuzz seeds `cullet-11`, `every-step` and `refuse-builtin`;
- the fixes `fonts-not-active` and `look-fonts-not-active` under `crates/vtium-config-core/src/fixes/`, which end with `Expect "Activated"`;
- the eight chapter macros under `tools/tui-review/book/`, which check a screen before a `Screenshot`;
- the eight tapes under `docs/scenarios/`.

The macro that `docs/configure.md` shows, ADR-1208 D2's two macros and D6's example of a failure change with them. A check that only waited for a screen becomes `Expect At` with that screen's place. A check that tested a result becomes an expected result of a test case that plays the macro. A fix ends at the place it promises, as ADR-1208 D11 asks, and the fix's own test reads the line that says what it did.

### D2: a test case checks

vtium-config's acceptance tests decide whether it delivers what a person asked for, against acceptance criteria. Each one is a test case in three parts:

- **Preconditions,** Gherkin's Given: the state of the machine and of vtium-config before the first step. These are the case's files, fonts, font sets, devices, draft and terminal, as the use cases set them up today.
- **Steps,** Gherkin's When: what the person does, in the person's words and in order (D3).
- **Expected results,** Gherkin's Then: what must hold after a step. Each one reads one thing and compares it with what the test case states, or with the state baseline that the test oracle provides.

The parts follow the structure of Gherkin, the language of Cucumber's feature files, so that a reader who knows Gherkin knows the shape. The file is not Gherkin, and Gherkin's tools do not read it. It keeps vtium's own file type, `.case` today, and its own spelling, which the build settles.

One file has two readers. The test runner runs it as an acceptance test. The help pages render it as instructions, with its title, its introduction, its steps and its notes. A help page then shows only steps that a test runs. In the words of behaviour-driven development, the test case is an executable specification and living documentation. The renderer of the help pages comes with Help's own work (ADR-1208 D9).

An expected result reads one of four things:

- **The whole screen,** compared with the test case's state baseline for that step: a snapshot test. vtium-config's stores of text screens fold into these baselines in alpha.16's consolidation, the fourth move of its test inventory (ADR-1503 D11). Each baseline is reviewed as ADR-1503 D10 and D11 review a state baseline.
- **One field,** found by its label: the value that the line labelled FIELD shows, such as `mono` on the line `Font set`. The player finds the line from the TUI's state, as `Choose "VALUE" For "FIELD"` finds the line it changes (ADR-1208 D2). This is a label-based locator, as Playwright's `getByLabel` finds a form control by the text of its label. A test that reads one field keeps passing when the rest of the screen changes.
- **The configuration:** the open document, the person's draft or the installed files, as the use cases' `draft`, `installed` and `batch` checks read them today (ADR-1516 D4). Whether the open document holds changes that are not saved is read from the top row, which shows their count. That is where `Expect Saved` and `Expect Unsaved` go.
- **A command:** its exit status and what it printed. vtium-config's own exit status, where `Expect Exited` goes, is read the same way.

The checks of the console that ADR-1516 D4 lists stay as they are: the font set, the cell, the grid, the palette, and the bytes vtium-config sent. The stand-in runner reads them from the stand-in console, and tier 3's runner reads them from the real console in its VM.

### D3: a step is a keyword, written declaratively

A step says what the person does, not which keys they press: "Set Font set to mono.", not "Down Down Enter". Cucumber calls this the declarative style, and recommends it because such a step need not change when the screen's layout does. Each sentence form is a keyword, in the sense of keyword-driven testing that ISO/IEC/IEEE 29119-5 standardizes: a building block that test cases are composed from, whose implementation is kept elsewhere. Cucumber calls that implementation a step definition. Here the use-case reader holds each keyword's implementation. Most keywords become macro steps, as ADR-1516 D3's table gives them, and the rest are steps that a macro cannot take:

- A step may run a command at the person's shell, as ``Run `vtium-config install`.`` does today.
- A step may restart vtium, or press a key on the console's keyboard, as ADR-1516 D3 and its note of 2026-12-08 decide.
- A step may play a macro file by its name, so that a macro that a fix, a help page or a demonstration plays is tested as it stands.

A `Press` step that names a label, such as `Press Ctrl-S to save.`, became an `Expect` of the label and then the key. That check moves into the test runner. The runner reads the screen through the interface (D4) and plays the key only when the screen offers it with that label. Otherwise the step fails, naming the key and the label.

### D4: one interface between the test runner and the player

The test runner reaches the player through one interface, which has three operations:

1. **Play** a macro or one macro step, and return once the TUI rests.
2. **Read the screen** as text, one line for each row.
3. **Find a field** by its label, and read the value it shows.

The player knows nothing of test cases, preconditions or expected results. It plays steps and answers the two reads. The test runner knows nothing of keys or of the TUI's state, and reaches them only through the three operations.

The same interface serves a runner in another process. Both runners play the real binary, the stand-in runner on a pty and tier 3's runner in its VM. For them, the first operation is the macro stream, `--macro -`, and the two reads come from debug mode's step file, which the player writes once the TUI rests (ADR-1208 D6). The step file holds the screen today. It gains the fields the screen shows, each with its label and its value, which is this record's agent's proposal (the second probe).

The ISTQB's test automation syllabus describes a generic test automation architecture in layers. In its terms, the test cases are the test definition layer, the runners the test execution layer, and the player the test adaptation layer. The interface is the boundary between them, and nothing of a test case crosses it. The player and its label finder work as a page object: they let a test press and read what a person can, and hide how the screen is built.

**What ships.** The macro grammar, the player, the label finder and the field read ship in vtium-config, because help and the fixes use them. The test case reader, the runners and the expected results live in test code only: the use-case reader under `tools/use-cases`, the stand-in runner in the scenario tests, and tier 3's runner. vtium-config's binary holds none of them.

### D5: the parts in standard terms

The player is the test driver. The stand-in desk and console of `sim.rs` are test doubles that give predefined answers, which the ISTQB calls stubs. Together they are the test harness, which the ISTQB glossary defines as "a collection of drivers and test doubles needed to execute a test suite". ADR-1503 D11's table of terms gains a row for each part this record names, with a dated note.

One part has no standard testing name. Help's Show me and the fixes play macros for a person, which user-interface design calls an in-app guided walkthrough. The tests reuse that product feature as their adaptation layer, so the code that drives the TUI in a test is the code that drives it for a person. A test automation framework usually builds its adaptation layer for the tests alone. vtium reuses the product's on purpose, so that the tests exercise what help plays.

### D6: two examples

**A use case as a test case.** `crates/vtium-config/tests/scenarios/cases/looks/use-a-bigger-font-on-the-console.case` reads today:

```
kind i-want-to
title I want to use a bigger font on the console.
intro A bigger font means a look with a bigger size. This is the example that the scenarios README walks through.
see looks/make-a-look-and-use-it-on-the-console

file etc/vtium.conf
    version = 1
    display-dpi = 96
    [head console]
    vt = 5
    look = big
    [rules]
    display connector:pci-0000:00:01.0/Virtual-1 -> console
file etc/batch.conf
    ROOT/fonts/mono.bdf
# mono is drawn 32 pixels high, so vtium-config offers 24 pt for it
font fonts/mono.bdf 16x32
frit mono
    source=bdf:ROOT/fonts/mono.bdf

1. Go to the Looks tab.
2. Choose New.
3. Erase the name.
4. Type big.
5. Press Enter.
6. Set Font set to mono.
7. Set Size to 24 pt.
8. Press Esc.
9. Press q to quit.
note vtium-config says that changes are not saved, and that the draft keeps them.
10. Press q to quit.
at the end of vtium-config
check exited 0
check draft look big font-name mono

11. Run `vtium-config install`.
12. Press k on the console to keep the new configuration.
13. Restart vtium.
at the restart
check console draws mono
check console cell 16x32
```

The same test case in three parts follows. The lines `Given`, `When` and `Then`, and the spelling of the new expected results, show the structure, and the build settles the grammar.

```
kind i-want-to
title I want to use a bigger font on the console.
intro A bigger font means a look with a bigger size. This is the example that the scenarios README walks through.
see looks/make-a-look-and-use-it-on-the-console

Given
file etc/vtium.conf
    version = 1
    display-dpi = 96
    [head console]
    vt = 5
    look = big
    [rules]
    display connector:pci-0000:00:01.0/Virtual-1 -> console
file etc/batch.conf
    ROOT/fonts/mono.bdf
# mono is drawn 32 pixels high, so vtium-config offers 24 pt for it
font fonts/mono.bdf 16x32
frit mono
    source=bdf:ROOT/fonts/mono.bdf

When
1. Go to the Looks tab.
2. Choose New.
3. Erase the name.
4. Type big.
5. Press Enter.
6. Set Font set to mono.
7. Set Size to 24 pt.
Then
check field "Font set" shows "mono"
check field "Size" shows "24 pt"
check screen matches its baseline

When
8. Press Esc.
9. Press q to quit.
note vtium-config says that changes are not saved, and that the draft keeps them.
10. Press q to quit.
Then
check exited 0
check draft look big font-name mono

When
11. Run `vtium-config install`.
12. Press k on the console to keep the new configuration.
13. Restart vtium.
Then
check console draws mono
check console cell 16x32
```

The expected results after step 7 are new: the two fields the person set, and the whole screen against its state baseline. The other expected results are the case's checks as they stand, and the `at` lines that named a point become the `Then` that follows each group of steps.

**A macro whose checks move into a test case.** `crates/vtium-config/tests/scenarios/macros/refuse-builtin.vtmacro` reads today:

```
# ADR-1208 D2's second macro: a built-in font is always active, so Space
# on it changes nothing. …
Alt+N
Expect At fonts
Type "?"
Type "vtium-builtin"
Enter
Click "vtium-builtin"
Space
Expect "always active"
Expect Saved
```

The macro keeps its actions and makes sure of the screen before and after them:

```
# A built-in font is always active: Space on it, in the Fonts tab.
Alt+N
Expect At fonts
Type "?"
Type "vtium-builtin"
Enter
Click "vtium-builtin"
Space
Expect At fonts
```

A test case plays it and checks what it did:

```
kind check-if
title Check if the built-in font can be turned off.

Given
file etc/vtium.conf
    version = 1

When
1. Play the macro refuse-builtin.
Then
check screen shows "always active"
check no change waits to be saved
```

`Expect "always active"` becomes an expected result on the screen, and `Expect Saved` an expected result on the top row's count of changes not saved. The plan of a "Check if" case also ends with `check nothing changed`, as every such plan does today.

### D7: what the build does

Each slice names what it proves.

1. **The player's reads.** The player answers the screen as text and a field by its label, in process and in debug mode's step file. This proves that a field read in process and the same field read from the step file give the same value, and that a label the screen lacks fails with that label.
2. **The macro grammar acts.** The parser refuses the five steps that leave, with the line and D1's sentence. The 26 macro files are rewritten, and each check they lose becomes an expected result in a test case. This proves that every macro in the tree parses and plays, and that each moved check fails in its test case when the defect it catches is planted.
3. **The test case reader and the runners.** The use-case reader reads the three parts and the four reads, and both runners judge them. The 29 cases move to the new form. This proves that each case plays the same steps as before, and that a screen baseline and a field each fail on a planted defect.
4. **The label check of `Press`.** The runner checks a `Press` step's label before it plays the key (D3). This proves that a step whose label is missing fails at that step.
5. **The text screens as baselines.** alpha.16's consolidation folds vtium-config's text-screen stores into the test cases' state baselines (ADR-1503 D11). This record adds nothing to that work.

The renderer of the help pages belongs to Help's work (ADR-1208 D9), and reads the same files.

## Consequences

### Positive

- Help, the fixes and the tests drive the TUI through one player, so a test that passes plays what a person sees in help.
- A help page is a test case, so it cannot describe steps that no longer work.
- The macro grammar stays small: actions and synchronization points, with nothing of a scripting language.
- A test case reads one field when only that field matters, so a change elsewhere on the screen does not break it.
- A reader who knows standard testing terms knows each part by its name.

### Negative

- A fix no longer checks its own result while it plays. A fix whose action changes nothing ends without a failure, and only its test case shows the defect.
- A macro that serves as a test needs a test case beside it.
- The rewrite touches 26 macro files, 29 cases, two decision records' examples and the page that shows a macro.
- Debug mode writes the fields of each screen beside the screen (the second probe).
- A help writer can use only the sentence forms the use-case reader knows, and each new form needs a keyword.

### Neutral

- A person who knows Gherkin reads a test case at once, and Cucumber's tools cannot run it.
- A harness that drives vtium-config over ssh with `--macro -` reads results from the step files, as tier 3's runner already reads the screen.

## Alternatives Considered

- **A command step and checks in the macro grammar.** This was the earlier answer to the inventory's first question. One file would then act, check and run commands, and every test could be a macro. But help and the fixes would carry the tests' machinery, and the grammar would grow toward variables and branches as tests asked for more. The maintainer asked not to over-build a scripting engine, and chose the split.
- **Gherkin itself, run by a Cucumber implementation for Rust.** Feature files would open in Cucumber's tools and editors. But each step needs a step definition in Rust, the runner adds a dependency, and the maintainer does not want the format named Gherkin. The 29 cases already have a format that the help pages and both runners can read. This record keeps Gherkin's structure without its syntax.
- **Checks in both.** Macros keep `Expect "TEXT"`, and test cases check as well, so nothing is rewritten. But a check would then live in two places that can disagree, and a macro written for help would fail on wording that the help page never promised.
- **No checks in macros, `Expect At` included.** A macro would be actions alone. But a help page or a fix would then press keys on whatever screen the TUI shows after a slow step or a refusal. `Expect At` costs one line and keeps the keys on their screen.
- **A test runner that drives the TUI's state machine directly.** It would run faster and need no step files. But help would play macros that no test plays, and tier 3's runner, which plays the real binary in a VM, could not use it.
- **A field read from the screen's text.** A field would be the line that begins with its label, and the player would need no change. But the player knows the TUI's lines from its state, and a match on text can find a label inside another line (the second probe).
