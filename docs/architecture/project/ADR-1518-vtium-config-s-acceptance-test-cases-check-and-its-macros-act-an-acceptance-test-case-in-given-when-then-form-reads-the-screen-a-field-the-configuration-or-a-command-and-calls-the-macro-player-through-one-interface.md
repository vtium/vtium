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
  - 'ADR-1516#D8: steps that judge a picture stay with the maintainer'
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
  - evidence: 'Read by a gap-check of this record on 2026-12-14 at integration 3f236f9cd. Beside the 103 steps in 26 macro files, 91 such steps are written inline in 10 test files (scenarios/pairs.rs 37, the player tests player_choose.rs 17, player.rs 11, player_scroll.rs 5, fix.rs 3 and player_rest.rs 2, macro_cli.rs 6, tools/use-cases/tests/plan.rs 4 and cases.rs 2, and tools/tier3/test_t3.py 4), and 31 lines of the macro crate''s own tests hold one (errors.rs 13, grammar.rs 12, examples.rs 5, path.rs 1). Five pages outside docs/architecture show one: docs/configure.md, crates/vtium-config-macro/README.md, tools/use-cases/README.md, and the design notes 10-problems-and-fonts.md and 11-macros.md. Choose … For finds its line in the screen as the view draws it into a test backend, inside the viewer''s area and outside its boxes, and a line of choices shows its value as the choice marked ● (crates/vtium-config-tui/src/player/label.rs). The top row''s count of changes not saved lies outside the viewer. Debug mode writes step-NNNN.txt only after a step that acts, and three readers wait for that file and read it as the screen. Four cases start with a labelled Press. The macros look-size and delete-configuration play on the fixture machine Machine::Map. tools/use-cases/src/plan.rs builds Expectation::Shows for a labelled Press. The stand-in runner drops a command''s exit status, and tier 3''s runner records it without judging it.'
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "I don't ever want to ship in the package that people use for daily driving the given/when/then files"
    via: the steering session, 2026-12-15, in conversation
    covers: ['one file, two readers']
  - operator: aaronsb
    said: "help files that aren't a test but are automations should persist."
    via: the steering session, 2026-12-15, in conversation
    covers: ['one file, two readers']
  - operator: aaronsb
    said: "my lean is b on cases [vtium-config's Given/When/Then files and the test repository's test cases are two stores with distinct names]"
    via: the steering session, 2026-12-15, in conversation, answering the record's open question on which files keep the name test case
  - operator: aaronsb
    said: "let's merge [the pull request that carries this record]"
    via: chat, 2026-12-15, steering session 8fb25dae
observable:
  - A macro with `Expect "TEXT"`, `Expect Not`, `Expect Saved`, `Expect Unsaved` or `Expect Exited` is refused before its first step, with the file, the line and a sentence saying that a check belongs in an acceptance test case
  - Every macro and tape in the tree parses and plays, and holds no check but `Expect At`
  - An acceptance test case's expected result on a field fails when a planted defect changes that field's value, and the failure names the case's line, the field, the value read and the keys from the start
  - An acceptance test case whose screen differs from its state baseline fails, and shows the rows that differ
  - A `Press` step whose label the screen does not offer fails at that step, naming the key and the label
  - Both runners play the 29 cases in the three-part form
  - vtium-config's binary holds no code of the acceptance test case reader or the runners
  - No package that the build makes holds an acceptance test case file, or a file generated from one
  - An acceptance test case whose first step is a labelled `Press` reads the screen vtium-config opened on, and fails there when the screen does not offer the label
  - Each check that leaves a macro fails in its new place when the defect it caught is planted
status: accepted
date: 2026-12-14
deciders:
  - aaronsb
related: [ADR-1208, ADR-1516, ADR-1503, ADR-1505, ADR-1403, ADR-1206]
---

# ADR-1518: vtium-config's acceptance test cases check and its macros act: an acceptance test case in Given When Then form reads the screen, a field, the configuration or a command, and calls the macro player through one interface

## Summary

- **Decided by the maintainer (2026-12-14):** a macro acts, and an acceptance test case checks. A macro keeps its action steps, and `Expect At` as a synchronization point, so that in-app help and a fix never press a key on the wrong screen. Its other `Expect` steps leave the grammar, which gains no command step, no variables, no branches and no loops. A test of whether vtium-config delivers what a person asked for is an acceptance test case in three parts: preconditions, steps and expected results. That is the structure of Gherkin's Given, When and Then, kept in vtium's own file type. An expected result reads the whole screen against a state baseline, one field found by its label, the configuration, or a command's exit status and output. The test runner reaches the macro player through one interface, and the player knows nothing of acceptance test cases. The test runner lives in test code, while macros and the player ship. Each part carries its standard testing name.
- **Decided by the maintainer (2026-12-15):** an acceptance test case is test material only. No package carries an acceptance test case file or anything generated from one, the package for daily use included. In-app help is automations: macros that the help plays, with help text of their own. They ship and persist. A help macro is not derived from an acceptance test case, and an acceptance test case may play one as it plays any macro (D2). vtium-config's Given/When/Then files and the test repository's test cases are two stores with distinct names: vtium-config's files are acceptance test cases, in a folder of their own, and "test case" alone means a test case of the test repository, `tools/testcases/` (ADR-1503 D11).
- **Proposed by this record's agent, for the maintainer to confirm:** the player writes the fields it finds on each screen to a file of its own beside debug mode's step file, so a runner in another process reads a field as an in-process runner does (D4). Before the first step, the runner starts vtium-config and waits for it to rest, and the player writes that first screen (D3). A `Press` step that names a label checks the label in the test runner, not in a macro step (D3). `Expect Saved` and `Expect Unsaved` become an expected result of their own on the top row's count of changes not saved (D2). The stand-in runner judges a screen against its state baseline, and tier 3's runner does not (D2). A check of the player itself, or of a macro that plays on a fixture an acceptance test case cannot write, becomes a Rust assertion on the screen, not an expected result of an acceptance test case (D1). The acceptance test cases' folder of their own is `crates/vtium-config/tests/acceptance/`, in place of `tests/scenarios/cases/` (D2). The spelling in D6's examples stands until the build settles the grammar.
- **Trades away:** a macro on its own no longer says whether its action worked. A fix whose action silently does nothing ends at its `Expect At` without a failure, and only the fix's own test catches it. A macro that is a test today becomes a macro and a test that plays it, so one test is two files. Help's text is written beside its macro, so a test that plays the macro checks the steps and not the text. The file is not Gherkin, so Cucumber's tools and editors cannot read it.
- **One-way?** No. The grammar loses five steps in one crate, and the acceptance test case format is the use-case reader's own. The costly part is the rewrite: 103 steps in 26 macro files, 91 in 10 test files, 31 lines of the macro crate's own tests, five pages, and 29 cases.
- **Probes:**
  - *Confident (two kinds of file called "test case"):* this probe asked which files the name "test case" should mean. ADR-1503 D11 made `tools/testcases/` vtium's one test repository, whose test cases are `.testcase` files: bytes written to the terminal, at most 40×25 cells, that tiers 1 to 3 run. vtium-config's `.case` files hold preconditions, steps and expected results, and the test runner plays them against vtium-config's TUI. (Answered 2026-12-15; see `considered`.) The maintainer chose two stores with distinct names. vtium-config's files are acceptance test cases, in a folder of their own, and "test case" alone means a test case of the repository (D2). The name is acceptance test case and not scenario, because D11 already calls the VT review user acceptance testing and speaks of acceptance criteria, and tier 1 already has scenarios. The shipping rule of D2 holds as before, because the acceptance test cases stay in the source tree.
  - *Confident (one file, two readers):* this probe asked whether a help page should show the same file that the test runs. (Answered 2026-12-15; see `considered`.) The maintainer answered that no package carries an acceptance test case, and that help's automations are macros that ship (D2).
  - *Not confident (a field read from another process):* the player finds a field in the screen it draws, as `Choose … For` finds its line. In process, it knows the viewer's area, the boxes inside it and which choice is marked ●. The stand-in runner and tier 3's runner play the real binary, and the step file gives them only the screen's text. So the player writes the fields it finds, each with its label and value, to a file beside each step file. For: every runner reads the answer that the in-process player finds. Against: debug mode writes one more file for each step, and a run without debug mode cannot read a field from outside. The other way finds a field in the step file's text, as the line that begins with the label. It needs nothing new, but it cannot tell the viewer from a pane or a box, or tell which choice is marked. Lean: the fields file (D4).
- **Inversion:** The decision sits between two ends. At one end the macro grows into a scripting language that acts, checks and runs commands, so help and the tests share one system and help carries the tests' machinery. At the other end the tests drive the TUI's state machine in Rust, and macros stay a feature for people that no test plays. Here a product feature, the macro player, serves as the tests' adaptation layer, and every check stays on the test side of one interface.

## Context

ADR-1208 gave vtium-config macros: short scripts of keys, clicks and checks that one player plays against the TUI's state machine. The same player plays a problem's fix in the open session, and Help's Show me will play macros too. ADR-1516 made vtium-config's use cases, how-tos in a person's words, into plans that two runners play: one against a stand-in console, and one against a real console in tier 3's VM. A use case's steps become macro lines, and its `check` lines read the console, the screen, the commands' output and the files.

So checks live in two places: a macro checks with `Expect`, and a use case with `check`. The inventory of vtium's tests for alpha.16 asked whether the macro grammar should also gain a step that runs a command, so that every vtium-config test could be a macro. The maintainer answered with a split instead. A test reads the screen as a whole or one field, help and the tests share the automation without becoming one system, and nothing grows into a scripting engine. The maintainer also asked that each part be named in standard testing terms, as ADR-1503 D11 already names vtium's other tests.

## Decision

### D1: a macro acts

A macro's steps are actions, with one kind of check. The actions stay as ADR-1208 D2 lists them: keys by name with any modifier, counts, `Type`, `Click`, `Click Mouse`, `Choose`, `Choose … For`, `Erase`, `Sleep`, `Screenshot` and `Set Live`, with comments between them. The check that stays is `Expect At STATE`.

`Expect At` is a synchronization point. The player already waits before each step until the TUI rests (ADR-1208 D3), so `Expect At` reads the place where the TUI came to rest. When that place is another one, the macro stops. So the keys after it reach only the screen they were written for, whether a test, a help page or a fix plays them. It checks the application's state at that point, not what a test probes. That is the one kind of check that Fowler's page object pattern keeps in the layer that drives a user interface.

Five steps leave the grammar: `Expect "TEXT"`, `Expect Not "TEXT"`, `Expect Saved`, `Expect Unsaved` and `Expect Exited N`. The parser refuses each one with its line and a sentence saying that a check belongs in an acceptance test case. Each check they made moves to the place that the table below names.

The grammar gains no step that runs a command, and no variables, branches or loops. An acceptance test case runs a command as a step of its own (D3). A macro stays a list of what a person would press, with the places where it makes sure of the screen.

The build rewrites every step that leaves, wherever it is written, and each check becomes one of three things. A check that only waited for a screen becomes `Expect At` with that screen's place. A check of what vtium-config delivers to a person becomes an expected result of an acceptance test case. A check of the player itself, or of a macro that plays on a fixture that an acceptance test case's preconditions cannot write, becomes a Rust assertion on the screen in the test that plays the macro. An acceptance test case decides whether vtium-config delivers what a person asked for, and the player's own tests sit below the interface through which an acceptance test case reaches the player (D4).

| Where the steps are written | Steps | What their checks become |
|---|---|---|
| `refuse-builtin.vtmacro` under `crates/vtium-config/tests/scenarios/macros/` | 2 | Expected results of an acceptance test case that plays the macro (D6). |
| `look-size.vtmacro` and `delete-configuration.vtmacro` beside it | 7 | Rust assertions in `scenarios/macros/mod.rs`. Both macros play on the fixture machine `Machine::Map`, a saved draft and fonts that vtium-config-core builds, which an acceptance test case's preconditions cannot write. |
| `cullet-11.vtmacro` and `refuse-builtin.vtmacro` under `crates/vtium-config-tui/tests/macros/` | 5 | Rust assertions in the player tests that play them. |
| The macro crate's fuzz seeds `cullet-11`, `every-step` and `refuse-builtin` | 10 | Nothing: each seed follows the grammar, and `every-step` holds every step that remains. |
| The fixes `fonts-not-active` and `look-fonts-not-active` under `crates/vtium-config-core/src/fixes/`, which end with `Expect "Activated"` | 2 | Each fix ends with `Expect At` at the place it promises, as ADR-1208 D11 asks. `scenarios/fixes.rs`, which plays each fix in process, asserts the line that says what the fix did. The test in `fixes/mod.rs` that asks each fix to end with an `Expect` asks for `Expect At`. |
| The eight chapter macros under `tools/tui-review/book/`, which check a screen before a `Screenshot` | 33 | `Expect At` with the place the check waited for. Each chapter's screenshot, which `tools/tui-review/tests/book.rs` compares with the chapter, already judges the result. |
| The eight tapes under `docs/scenarios/`, the how-to guide's steps, which `doc_scenarios.rs` plays | 44 | Rust assertions on the screen in `doc_scenarios.rs`, and the tapes stay the guide's steps. |
| The player's tests (`player.rs`, `player_choose.rs`, `player_scroll.rs`, `player_rest.rs` and `fix.rs` under `crates/vtium-config-tui/tests/`) and `scenarios/pairs.rs` | 75 | Rust assertions on the screen once the macro has played. They test the player, and that a key does what its command does, which is not a person's request. |
| `crates/vtium-config/tests/macro_cli.rs` | 6 | Assertions on the step files and the exit status that the binary leaves. |
| `tools/use-cases/tests/plan.rs` and `cases.rs`, and `tools/tier3/test_t3.py` | 10 | Tests that a labelled `Press` reaches the runner as a check of its label, and that a plan holds no check but `Expect At` (D3). |
| The macro crate's own tests: `grammar.rs`, `errors.rs`, `examples.rs` and `path.rs` | 31 lines | Tests that the parser refuses each of the five steps with its line and the sentence above. `examples.rs` follows ADR-1208 D2's rewritten macros. |

> Note 2026-12-16: the fuzz seed `refuse-builtin` is gone. It held the same steps as the player's copy under `crates/vtium-config-tui/tests/macros/`, and `every-step` already holds every step of the grammar, so the seeds are now `cullet-11`, `every-step` and `record-2`. The other two `refuse-builtin.vtmacro` files stay, and they differ on purpose: the scenario copy is the macro that an acceptance test case plays, and the player's copy is the macro whose key path the player test checks (alpha.16's move 12).

Five pages show a step that leaves and change with the macros: `docs/configure.md`, `crates/vtium-config-macro/README.md`, `tools/use-cases/README.md`, and the design notes `10-problems-and-fonts.md` and `11-macros.md` under `docs/design-notes/vtium-config/`. ADR-1208 D2's two macros and D6's example of a failure change with them.

### D2: an acceptance test case checks

vtium-config's acceptance tests decide whether it delivers what a person asked for, against acceptance criteria. Each one is an acceptance test case in three parts:

- **Preconditions,** Gherkin's Given: the state of the machine and of vtium-config before the first step. These are the case's files, fonts, font sets, devices, draft and terminal, as the use cases set them up today.
- **Steps,** Gherkin's When: what the person does, in the person's words and in order (D3).
- **Expected results,** Gherkin's Then: what must hold after a step. Each one reads one thing and compares it with what the acceptance test case states, or with the state baseline that the test oracle provides. A `Then` may also follow the preconditions directly, to check the machine before the first step, as `fonts/use-a-font-file-that-is-not-active.case` checks the console today.

The parts follow the structure of Gherkin, the language of Cucumber's feature files, so that a reader who knows Gherkin knows the shape. The file is not Gherkin, and Gherkin's tools do not read it. It keeps vtium's own file type, `.case` today, and its own spelling, which the build settles.

The acceptance test cases sit in a folder of their own under vtium-config's tests, where the `.case` files are today. This record's agent proposes `crates/vtium-config/tests/acceptance/`, in place of `tests/scenarios/cases/`, and the build settles the folder. The name says what each file is. "Test case" alone means a test case of the test repository under `tools/testcases/`, which ADR-1503 D11 defines as visual test cases at 40×25. An acceptance test case is a different kind: it runs on its own harness, against vtium-config's TUI, and differs in shape and size.

An acceptance test case is test material only, and the test runner is its one reader. In the words of behaviour-driven development, the acceptance test case is an executable specification. No package carries an acceptance test case file, the package for daily use included. No package carries anything generated from an acceptance test case either, such as help text built from one at build time. This replaces the 2026-12-14 answer that one file has two readers, the test runner and the help pages.

In-app help is automations: macros that the help plays, each with help text of its own. They ship and persist, as the fixes do. A help macro is written as a macro, not derived from an acceptance test case. An acceptance test case may play a help macro through the player's interface, as it plays any macro (D3, D4), so the test checks what help plays and help carries nothing of the test. So a how-to that today is one use case becomes two files: the help page's automation is a macro that ships, and its test is an acceptance test case that does not. Help's pages and their macros come with Help's own work (ADR-1208 D9).

An expected result reads one of four things:

- **The whole screen,** compared with the acceptance test case's state baseline for that step: a snapshot test. vtium-config's stores of text screens fold into these baselines in alpha.16's consolidation, the fourth move of its test inventory (ADR-1503 D11). Each baseline is reviewed as ADR-1503 D10 and D11 review a state baseline. The stand-in runner judges a screen against its baseline, and tier 3's runner does not. Tier 3's runner maps the case's devices onto those of its VM, so its screens differ from the stand-in's, and one baseline cannot serve both. A baseline masks what changes from run to run, such as the path of a run's temporary folder and the time of a version.
- **One field,** found by its label: the value that the line labelled FIELD shows, such as `mono` on the line `Font set`. The player finds the line in the screen it draws, as `Choose "VALUE" For "FIELD"` finds the line it changes (ADR-1208 D2). It looks only inside the viewer, the part of the screen that shows the tab's lines, and a line inside a box counts as the box's. On a line of choices, the field's value is the choice marked ●. On any other line, the value is the text after the label. This is a label-based locator, as Playwright's `getByLabel` finds a form control by the text of its label. A test that reads one field keeps passing when the rest of the screen changes.
- **The configuration:** the open document, the person's draft or the installed files, as the use cases' `draft`, `installed` and `batch` checks read them today (ADR-1516 D4). Whether the open document holds changes that are not saved is an expected result of its own, read from the top row's count of those changes. The top row lies outside the viewer, so the field read cannot find it. That is where `Expect Saved` and `Expect Unsaved` go.
- **A command:** its exit status and what it printed. The use cases check a command's output today, and both runners gain a check of its exit status. vtium-config's own exit status, where `Expect Exited` goes, is read the same way.

The checks of the console that ADR-1516 D4 lists stay as they are: the font set, the cell, the grid, the palette, and the bytes vtium-config sent. The stand-in runner reads them from the stand-in console, and tier 3's runner reads them from the real console in its VM.

### D3: a step is a keyword, written declaratively

A step says what the person does, not which keys they press: "Set Font set to mono.", not "Down Down Enter". Cucumber calls this the declarative style, and recommends it because such a step need not change when the screen's layout does. Each sentence form is a keyword, in the sense of keyword-driven testing that ISO/IEC/IEEE 29119-5 standardizes: a building block that test cases are composed from, whose implementation is kept elsewhere. Cucumber calls that implementation a step definition. Here the use-case reader holds each keyword's implementation. Most keywords become macro steps, as ADR-1516 D3's table gives them, and the rest are steps that a macro cannot take:

- A step may run a command at the person's shell, as ``Run `vtium-config install`.`` does today.
- A step may restart vtium, or press a key on the console's keyboard, as ADR-1516 D3 and its note of 2026-12-08 decide.
- A step may play a macro file by its name, as in `Play the macro refuse-builtin.`, so that a macro that a fix, a help page or a demonstration plays is tested as it stands. This keyword is new. The build settles how a name finds its file, and how a case plays a macro that holds `Set Live` or a fix that fills a placeholder from its problem.

A `Press` step that names a label, such as `Press Ctrl-S to save.`, becomes an `Expect` of the label and then the key today. That check moves into the test runner. The runner reads the screen through the interface (D4) and plays the key only when the screen offers it with that label. Otherwise the step fails, naming the key and the label.

Four cases start with a labelled `Press`, `Press q to quit.`, so a screen must exist before the first step. Today the player writes a screen only after a step that acts. Under this record, each runner starts vtium-config and waits for it to rest before it plays the first step, and the screen it reads then is the screen vtium-config opened on. In process, the runner reads that screen through the interface. Out of process, the player writes it to debug mode's folder once the TUI first rests, as the screen of step 0, `step-0000.txt`, whose number no line of a macro has.

### D4: one interface between the test runner and the player

The test runner reaches the player through one interface, which has three operations:

1. **Play** a macro or one macro step, and return once the TUI rests.
2. **Read the screen** as text, one line for each row.
3. **Find a field** by its label, and read the value it shows (D2).

The player knows nothing of acceptance test cases, preconditions or expected results. It plays steps and answers the two reads. The test runner knows nothing of keys or of the TUI's state, and reaches them only through the three operations.

In process, the player and its label finder already play a step and read the screen: the scenario tests play each macro by the player's own loop, and `Screen::of` draws the screen as text. The field read is new. It reads the screen as the view draws it, with the viewer's area, the boxes inside it and the marks of its cells, which the screen's text does not carry.

The same interface serves a runner in another process. Both runners play the real binary, the stand-in runner on a pty and tier 3's runner in its VM. For them, the first operation is the macro stream, `--macro -`, and the two reads come from debug mode's folder, where the player writes each step's screen once the TUI rests (ADR-1208 D6). The step file, `step-NNNN.txt`, holds the screen. The player also writes the fields it finds on that screen, each with its label and its value, to a file of its own beside the step file, which is this record's agent's proposal (the last probe). It writes the fields file first. Three readers wait for the step file and read it whole as the screen: the stand-in runner, tier 3's guest script and the stand-in for that script in tier 3's tests. So the step file keeps its form, and the fields are in place by the time it appears.

The ISTQB's test automation syllabus describes a generic test automation architecture in layers. In its terms, the acceptance test cases are the test definition layer, the runners the test execution layer, and the player the test adaptation layer. The interface is the boundary between them, and nothing of an acceptance test case crosses it. The player and its label finder work as a page object: they let a test press and read what a person can, and hide how the screen is built.

**What ships.** The macro grammar, the player, the label finder and the field read ship in vtium-config, because help and the fixes use them. The acceptance test case reader, the runners and the expected results live in test code only: the use-case reader under `tools/use-cases`, the stand-in runner in the scenario tests, and tier 3's runner. vtium-config's binary holds none of them.

### D5: the parts in standard terms

The player is the test driver. The stand-in desk and console of `sim.rs` are test doubles that give predefined answers, which the ISTQB calls stubs. Together they are the test harness, which the ISTQB glossary defines as "a collection of drivers and test doubles needed to execute a test suite". ADR-1503 D11's table of terms gains a row for each part this record names, with a dated note. Those rows call vtium-config's files acceptance test cases, and leave the name test case alone to the test repository's test cases, as the maintainer chose (the first probe).

One part has no standard testing name. Help's Show me and the fixes play macros for a person, which user-interface design calls an in-app guided walkthrough. The tests reuse that product feature as their adaptation layer, so the code that drives the TUI in a test is the code that drives it for a person. A test automation framework usually builds its adaptation layer for the tests alone. vtium reuses the product's on purpose, so that the tests exercise what help plays.

### D6: two examples

**A use case as an acceptance test case.** `crates/vtium-config/tests/scenarios/cases/looks/use-a-bigger-font-on-the-console.case` reads today:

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

The same acceptance test case in three parts follows. The lines `Given`, `When` and `Then`, and the spelling of the new expected results, show the structure, and the build settles the grammar.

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

**A macro whose checks move into an acceptance test case.** `crates/vtium-config/tests/scenarios/macros/refuse-builtin.vtmacro` reads today:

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
Expect At any.filter
```

The search's filter stays open over the Fonts tab after Space, so the macro rests at `any.filter`.

An acceptance test case plays it and checks what it did:

```
kind check-if
title Check if the built-in font can be turned off.

Given
file etc/vtium.conf
    version = 1
    font-name = mono
    [head console]
    vt = 5
    [rules]
    display connector:pci-0000:00:01.0/Virtual-1 -> console
file etc/batch.conf
    ROOT/fonts/mono.bdf
font fonts/mono.bdf 8x16
frit mono
    source=bdf:ROOT/fonts/mono.bdf

When
1. Play the macro refuse-builtin.
Then
check screen shows "always active"
check no change waits to be saved
```

`Expect "always active"` becomes an expected result on the screen, and `Expect Saved` an expected result on the top row's count of changes not saved. Both, and the step `Play the macro`, are new in the case format (D2, D3). The plan of a "Check if" case also ends with `check nothing changed`, as every such plan does today.

> Edited 2026-12-15: the build plays both, and two details of the sketch changed. The macro ends with `Expect At any.filter`, where the TUI rests, in place of `Expect At fonts`. The case's preconditions give the console the font set mono, so the Fonts tab names vtium-builtin on one line only, where the macro clicks it, and the console's head and display rule that tier 3's runner needs. The preconditions held only `version = 1`, with which the click found vtium-builtin twice.

> Note 2026-12-16: the acceptance test cases' preconditions write `[display-group console]` where the examples above write `[head console]`, because vtium.conf names a head's section that way since this date (ADR-1520 D8).

### D7: what the build does

Each slice names what it proves. The parser's refusal of the five steps lands last, once every check they made has its new place. Until then, the use-case reader's planner (`tools/use-cases/src/plan.rs`) writes a labelled `Press` as an `Expect` of the label, and the tree would stop building if the grammar lost that step first.

1. **The player's reads.** The player answers the screen as text and a field by its label, in process and in debug mode's folder. It writes the fields file beside each step file, and the first screen once the TUI rests (D3, D4). This proves that a field read in process and the same field read from the fields file give the same value, and that a label the screen lacks fails with that label.
2. **The acceptance test case reader and the runners, with the label check of `Press`.** The use-case reader reads the three parts, the four reads and the step that plays a macro, and both runners judge them. The 29 cases move to the new form and to their folder (D2). The runner checks a `Press` step's label before it plays the key, so the planner writes no `Expect` (D3). The label check shares this slice because both edit the planner and both runners. This proves that each case plays the same steps as before, that a screen baseline and a field each fail on a planted defect, and that a step whose label is missing fails at that step.
3. **The macros act.** Every step that leaves is rewritten as D1's table says, in macro files, test code and pages. This proves that each moved check fails in its new place when the defect it caught is planted, and that no macro in the tree holds a step that leaves.
4. **The parser refuses.** The macro crate refuses the five steps with the line and D1's sentence, and the player loses its judgement of them. This proves that each of the five is refused, and that every macro in the tree still parses and plays.
5. **The text screens as baselines.** alpha.16's consolidation folds vtium-config's text-screen stores into the acceptance test cases' state baselines (ADR-1503 D11). This record adds nothing to that work.

Help's macros and their text belong to Help's work (ADR-1208 D9), which reads no acceptance test case (D2).

## Consequences

### Positive

- Help, the fixes and the tests drive the TUI through one player, and an acceptance test case can play a help macro as it ships, so a test that passes plays what a person sees in help.
- The package for daily use carries no test material: no acceptance test case file, and nothing generated from one.
- The macro grammar stays small: actions and synchronization points, with nothing of a scripting language.
- An acceptance test case reads one field when only that field matters, so a change elsewhere on the screen does not break it.
- A reader who knows standard testing terms knows each part by its name.

### Negative

- A fix no longer checks its own result while it plays. A fix whose action changes nothing ends without a failure, and only its test in `scenarios/fixes.rs` shows the defect.
- A macro that serves as a test needs an acceptance test case or a Rust assertion beside it.
- The rewrite touches 26 macro files, 10 test files, the macro crate's own tests, 29 cases, two decision records' examples and five pages.
- Debug mode writes the fields of each screen in a file beside the screen, and the first screen before any step (the last probe).
- A screen baseline judges only the stand-in runner's screens, so tier 3's runner checks fields and text but no whole screen.
- An acceptance test case's author can use only the sentence forms the use-case reader knows, and each new form needs a keyword.
- Help's text is written by hand beside its macro, so it can describe steps that no longer work while the macro still passes its test.

### Neutral

- A person who knows Gherkin reads an acceptance test case at once, and Cucumber's tools cannot run it.
- A harness that drives vtium-config over ssh with `--macro -` reads results from the step files, as tier 3's runner already reads the screen.

## Alternatives Considered

- **A command step and checks in the macro grammar.** This was the earlier answer to the inventory's first question. One file would then act, check and run commands, and every test could be a macro. But help and the fixes would carry the tests' machinery, and the grammar would grow toward variables and branches as tests asked for more. The maintainer asked not to over-build a scripting engine, and chose the split.
- **Gherkin itself, run by a Cucumber implementation for Rust.** Feature files would open in Cucumber's tools and editors. But each step needs a step definition in Rust, the runner adds a dependency, and the maintainer does not want the format named Gherkin. The 29 cases already have a format that both runners read. This record keeps Gherkin's structure without its syntax.
- **Help generated from the acceptance test cases.** One file would describe the steps to a person and test them, so a help page could show only steps that a test runs. But the package for daily use would then carry test material. The maintainer decided on 2026-12-15 that no package carries an acceptance test case or anything generated from one, and that help's automations are macros of their own.
- **Checks in both.** Macros keep `Expect "TEXT"`, and acceptance test cases check as well, so nothing is rewritten. But a check would then live in two places that can disagree, and a macro written for help would fail on wording that the help page never promised.
- **No checks in macros, `Expect At` included.** A macro would be actions alone. But a help page or a fix would then press keys on whatever screen the TUI shows after a slow step or a refusal. `Expect At` costs one line and keeps the keys on their screen.
- **A test runner that drives the TUI's state machine directly.** It would run faster and need no step files. But help would play macros that no test plays, and tier 3's runner, which plays the real binary in a VM, could not use it.
- **A field read from the step file's text.** A field would be the line that begins with its label, and the player would need no change. But the text loses the viewer's area, the boxes and the marks of the cells. A match on it can find a label in a pane or a box, and cannot tell which choice is marked ● (the last probe).
- **One test repository with two kinds of test case.** vtium-config's files would move into `tools/testcases/` as a second kind of test case beside the fixtures. There would be one place to look, and one way to link each test to the requirement it verifies, where two stores give two places and a check of links to requirements that reads both. But the two kinds run on different harnesses and differ in shape and size, and ADR-1503 D11 defines the repository as visual test cases at 40×25, which a second kind would stretch. The maintainer chose two stores with distinct names on 2026-12-15.
- **Every moved check as an expected result of an acceptance test case.** One kind of oracle would judge every check. But most of the checks in test code test the player itself, below the interface an acceptance test case reaches it through, and two scenario macros play on a fixture machine that a case's preconditions cannot write. Those stay Rust assertions (D1).
