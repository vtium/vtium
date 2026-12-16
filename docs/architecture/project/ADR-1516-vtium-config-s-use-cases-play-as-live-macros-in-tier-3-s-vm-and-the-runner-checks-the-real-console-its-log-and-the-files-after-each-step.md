---
contract: adr/v1
kind: decision
verb: add
capability: harness
basis:
  - operator: aaronsb
    level: directed
    said: "vtium-config's use cases are played in tier 3's VM, against a real vtium console with a real install, and vtium-config's help is generated from the same cases."
    via: "the maintainer's decision of 2026-11-25, as the issue that asks for the use cases in tier 3's VM records it"
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "This is how all of vtium-config's activity gets verified: every user scenario is checked against reality in a VM."
    via: "the maintainer's addition of 2026-11-27, as the same issue records it"
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "The step format is a vtium-config macro. One player in vtium-config plays a macro against the TUI's state machine, and the runner in tier 3 plays the same files against a real console in tier 3's VM."
    via: "the maintainer's decision of 2026-11-27 on the step format, as the steering session's comment on the same issue records it"
    paraphrase: true
  - evidence: "alpha.12's acceptance pass of 2026-11-27 found two defects in vtium-config that the stand-in console could not show. In the Looks tab's size list, Enter sent only a grid request and never switched the console to the look's font set, so vtium kept its 12×24 glyphs in a smaller centred grid; the stand-in accepted any grid in any font. After vtium-config quit, the grid its trial asked for stayed."
  - evidence: "Read by this record's agent on 2026-12-02 at integration 3c6fae4c1. The cases are 26 files under crates/vtium-config/tests/scenarios/cases/, and no test plays them: the use-case runner (usecase/mod.rs, steps.rs, console.rs) and the README's section on the case format left with the old TUI on 2026-11-28. The macro player (crates/vtium-config-tui/src/player/) writes debug mode's step-NNNN.txt once the TUI rests after a step, and plays `--macro -` from a stream. sim.rs's stand-in terminal takes any OSC 50 name as the font it draws and ignores the grid request. vtium logs `OSC 50: the font is now NAME` at a switch, `Display NAME … cell size WxH` when a display's layout is told, and a line when a grid request does not fit; it logs no line naming a head's font set, cell and grid together. Tier 3's console log reaches the serial console; the agent (guest/t3-agent) answers fixed requests on a root-only port, and its request `ptys` reports each session's pty and its size. The control socket takes the one request `reload`. Acceptance page 74 describes a size trial through the grid request that vtium-config no longer sends."
  - precedent: ADR-1208
  - precedent: ADR-1505
  - precedent: ADR-1503
  - precedent: ADR-1401
  - precedent: ADR-1403
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "agree [a step's screen text is the screen vtium-config drew, from the player's step file; the cases that name devices the guest lacks map onto the guest's devices]"
    via: the maintainer's answers to the overnight list, in conversation, 2026-12-02
    covers: [where "the text on screen" comes from, cases that name devices the guest lacks]
status: accepted
date: 2026-12-02
deciders:
  - aaronsb
related:
  - ADR-1208
  - ADR-1505
  - ADR-1503
  - ADR-1501
  - ADR-1401
  - ADR-1403
  - ADR-1201
observable:
  - "`make tier3 VARIANTS=use-cases` plays every case under crates/vtium-config/tests/scenarios/cases/ against a real vtium console in the guest, and passes when every check of every case holds"
  - "A planted defect that makes Use send no font switch fails the case at the first check that reads the console's font set, in the stand-in runner and in tier 3"
  - "A failed case in tier 3 leaves a folder with the real screen as a PNG, the screen vtium-config drew as text, the failure report with the keys from the start, the console's log lines since the case began, and the files under /etc/vtium and the draft"
  - "The stand-in console draws the built-in font when it is asked for a font set whose fonts are not active, and refuses a grid that the displays cannot hold in the current font's cell, as the real console does"
  - "A case's `look-for` line saves the real screen at that point onto the run's picture page, and passes or fails nothing"
  - "The flows of acceptance pages 64, 74 and 76 are cases, and both runners play them"
---

# ADR-1516: vtium-config's use cases play as live macros in tier 3's VM, and the runner checks the real console, its log and the files after each step

## Summary

- **Decided by the maintainer (2026-11-25 and 2026-11-27):** every use case of vtium-config plays in tier 3's VM, against a real vtium console with a real install. The runner checks what really happened after each step. The step format is a vtium-config macro, which one player plays.
- **This record decides:** one tool reads a case and writes its plan: the machine's files, the macro lines, the shell commands, the restarts, the checks and the points a person must look at. Two runners play the same plans. The stand-in runner plays them in the scenario tests, as the fast check while working and at the end of a card. Tier 3's runner plays them in a variant of its own. After each step, a check may read the console's font set, cell and grid, the console's log, the text on screen, the commands' output, and the files under /etc/vtium and the draft. A case stops at its first mismatch, and the runner keeps the evidence. Steps that judge a picture go to the maintainer's picture page. The stand-in console refuses what the real console refuses.
- **Proposed by this record's agent, for the maintainer to confirm:** the plan tool under `tools/use-cases` (D2); three macro steps that the player resolves from the TUI's state, `Choose`, `Choose … For` and `Erase` (D3); one log line for each head's font set, cell, grid and palette (D5); the agent handing the session one step at a time (D6); the `look-for` line (D8); the variant's name `use-cases`.
- **Trades away:** A case in tier 3 takes tens of seconds, so the variant runs when named and on the schedule, never as a gate on each card. The checks read the console's own account of itself, through its log, so a console that logs one thing and draws another passes them; tier 2 and the screen goldens judge the drawing. A check of the bytes vtium-config sent runs only on the stand-in.
- **One-way?** No. The plans are generated, the three steps are a few lines of grammar, and the head line is one log line. The cases are the costly part, and they exist already.
- **Probes:**
  - *Not confident (where "the text on screen" comes from):* in tier 3, a check of the text on screen reads the screen vtium-config drew, as the player writes it once the TUI rests. The runner also saves the real screen as a PNG, but reads no text from it. Is that what you want? For: it needs no new request in vtium, and the grid and cell checks catch a console that holds a different grid than vtium-config drew for. Against: it is vtium-config's account of the screen, so a console that loses or misplaces text passes the check. The other way is a control socket request that answers the shown console's text. Lean: the player's screen. The control socket takes one request, `reload`, from any user logged in on the console (control.rs). A screen request there would let one logged-in user read another's session. (Answered 2026-12-02; see `considered`.)
  - *Not confident (cases that name devices the guest lacks):* five cases name displays and keyboards by connector, EDID and name, such as `HDMI-A-1 GSM:0x5b88:LEFT0001`. The guest's devices have other names. The runner maps each device a case names onto a device of the guest, in order, and rewrites the case's labels and checks to the guest's names before it plays. Is that what you want? For: every case runs against reality, as you asked. Against: in the VM the case shows other labels than the help page that is generated from it. The other way leaves those cases to the stand-in alone, listed with the reason, beside tier 3's head variants. Lean: map them. The Flow tab labels a display by its connector and picks a device by the keys it reports, its EDID or else its connector (paths.rs, `own_key`), so the names are the only difference. (Answered 2026-12-02; see `considered`.)
- **Inversion:** The decision sits between two ends. At one end, a test drives a pty and reads characters back, knowing nothing of the TUI or the console's state. At the other, every check is a stand-in's word, so the test passes wherever the stand-in is wrong. Here a case speaks in a person's words, the player resolves them from the TUI's own state, and the checks read what the real console, its log and the real files say.

> Note 2026-12-02: the maintainer agreed with the lean of both probes, and the record is accepted (`considered`, 2026-12-02). A step's screen text is the screen vtium-config drew, and the five cases that name devices the guest lacks map onto the guest's devices.

> Note 2026-12-08: tier 3's first run of the cases against a real console found faults in the cases themselves, and the maintainer decided four things on 2026-12-08. First, each case names its console's display by its connector in its machine's vtium.conf, as `display connector:pci-0000:00:01.0/Virtual-1 -> console`, and not by a rule for every display, which would shadow the rules of a path the case adds. The stand-in machine's card sits at the guest's PCI address, so the rule means the same in both runners, and a case that sets up displays of its own names its console's display last. Second, a Save or an Install keeps its trial through a step of the case, `Press k on the console to keep the new configuration.`, which waits until the console shows the trial and then presses k on the console's keyboard. Tier 3's runner no longer presses k by itself, and the stand-in console shows the same trial on a control socket of its own and installs nothing without k (D9). Third, the case "I want to use a look that no terminal uses yet" follows today's TUI: a new look stays used by no terminal until Use keeps it on the console, which gives it to the console's terminal. Fourth, the case "show a terminal on a display that reports no EDID" is about a display on a card with no path, where only the EDID could tell the display apart; the stand-in machine puts such a display on a virtual card. Beside these, following D9, the stand-in console converts a size in points at the density `display-dpi` states, as the real console does, and the cases that check a cell in points state `display-dpi`, since the density a display reports differs between machines and, in tier 3's guest, with the display's size.

> Note 2026-12-09: the guest's density does not change with the display's size. After a case grows the display to 1600x960, the guest's EDID gives 406x243 mm, still about 100 DPI. The change the note of 2026-12-08 saw came from vtium, which kept the physical size it read when it first bound the display. vtium now takes the size the connector reports at each scan, and keeps the size from the EDID in sysfs only for a connector that reports none, so a case whose look is in points draws the cell its comment expects. The cases that check a cell in points still state `display-dpi`, because the density a display reports differs between machines.

> Note 2026-12-10: the maintainer decided on 2026-12-09 that vtium's tests use standard testing terms (ADR-1503 D11). In those terms each use case is a semi-automated test. A script drives vtium-config, the runner verifies the declared end state after each step, and a tester judges the steps that judge a picture (D8). Played by tier 3's runner, a case is an end-to-end system test. vtium-config's text screens join the one test repository after its image tests.

> Note 2026-12-14: ADR-1518, proposed for the maintainer, makes each case an acceptance test case in three parts: preconditions (the case's machine), steps in the person's words, and expected results. The cases keep their file type and both runners, and move to a folder of their own under vtium-config's tests (ADR-1518 D2). Their expected results gain the whole screen against a state baseline and one field found by its label, and D4's checks stay as expected results that each runner reads. The test runner reaches the macro player through one interface, and macros keep only `Expect At` of their checks.

> Note 2026-12-15: under ADR-1518, proposed for the maintainer, help is no longer generated from the cases, as this record's basis and D8 have it. A case is an acceptance test case, and no package carries it or anything generated from it. Help's automations are macros that ship, each with help text of its own, and a case may play one (ADR-1518 D2).

## Context

vtium-config's use cases are how-tos written from the person's side, such as "How do I create a new look?". Each is a file of numbered steps in the person's words, with checks of what must hold after a step. A runner once played every case against a stand-in console, in a folder that stood in for the machine. That runner left with the old TUI, so today no test plays the cases.

The stand-in accepted what the real console refuses. alpha.12's acceptance pass found two defects in vtium-config that the stand-in could not show: a size trial that changed the grid without switching the font, and a grid that stayed after vtium-config quit. A case played against the real console would have failed at its first step.

The macro player plays a macro's steps against the TUI's state machine, the same state the scenario tests drive (ADR-1208). Tier 3 runs vtium's install tree on a VT in a QEMU guest, reads the console's log from the serial console, and asks a root agent in the guest for facts (tools/tier3/README.md).

## Decision

### D1: one set of cases, two runners

The cases under `crates/vtium-config/tests/scenarios/cases/` are the source. Two runners play every case.

- **The stand-in runner** plays each case in the scenario tests, with the stand-in machine and console of `sim.rs`. It is the fast check, which an author runs while working and at the end of a card (ADR-1505).
- **Tier 3's runner** plays each case in the variant `use-cases`, against a real vtium console in the guest. The variant runs when named, as `make tier3 VARIANTS=use-cases`, and on the schedule. ADR-1505's levels decide when else it runs.

The use-case reader's README describes the case format, with the `look-for` line of D8, and the scenarios' README links to it. A case that fails today on a known defect keeps its `waits-for` line, and both runners report it as expected to fail until the defect is fixed.

### D2: a case becomes a plan

One tool reads a case and writes its plan. The tool is a Rust crate under `tools/use-cases`, a member of the workspace, so the scenario tests use it as a library and tier 3 runs it as a program. Tier 3 writes the plans onto the run's disc, so the guest runs no Rust of the tests.

A plan holds:

- **the machine:** each file the case names, written out in full. A `font PATH WxH` line becomes a BDF file of that cell. `ROOT/etc` names `/etc/vtium`, and the rest of `ROOT` names a folder of root's own that stays mounted, as ADR-1205 requires of an active font.
- **the steps,** in order: macro lines for the TUI (D3), the case's shell commands, and restarts of vtium.
- **the checks,** each at the step it follows, named by the case's `at` line.
- **the points to look at** (D8).

Both runners play the same plan, so a case means the same steps in each.

### D3: a step in a person's words becomes macro steps

Each sentence form of a case becomes the macro steps that do what a person does:

| Case step | Plan |
|---|---|
| `Go to the Looks tab.` | `Click "Looks"` |
| `Choose New look.` | `Choose "New look"` |
| `Highlight mono.` | `Click "mono"` |
| `Set Font set to mono.` | `Choose "mono" For "Font set"` |
| `Erase the name.` | `Erase` |
| `Type big.` | `Type "big"` |
| `Press y to save and quit.` | an `Expect` that the screen offers the label, then `y` |
| ``Run `vtium-config install`.`` | a command at the session's shell |
| `Restart vtium.` | a restart of vtium's unit |

Three steps are new to ADR-1208's grammar, because each needs the TUI's state, which only the player can read:

- `Choose "LABEL"` presses the button or menu item with that label. Failing that, it highlights the line that begins with LABEL and presses Enter.
- `Choose "VALUE" For "FIELD"` highlights the line FIELD and picks VALUE among its choices, with the keys that line takes. Enter opens a list and Enter picks from it, and Right steps through a line of choices marked ● and ○.
- `Erase` presses Backspace until the text being typed is empty.

The player resolves each one through the label finder that `Click` uses (ADR-1208 D3), so a failure names its keys from the start in the same way. The card that builds the three steps amends ADR-1208 D2's table.

> Note 2026-12-14: the `Press` row writes an `Expect` of the label, a step that ADR-1518 takes out of the macro grammar. Under ADR-1518 the runner reads the screen through the player and plays the key only when the screen offers it with that label. For a first step, the runner reads the screen vtium-config opened on, once it rests.

### D4: what a step may check, and how each runner reads it

A check reads one fact. Tier 3's runner reads each fact from the real console, its log or the real files:

| Check | The fact | Stand-in runner | Tier 3's runner |
|---|---|---|---|
| `console font` | the font set the console was last asked for | the stand-in console | the console's last OSC 50 line, which names the font it switched to or the one it refused |
| `console draws`, `console fell-back` | the font set the console draws | the stand-in console | the console's last head line (D5) |
| `console cell WxH` | the console's cell in pixels | the stand-in console | the head line |
| `console grid COLSxROWS` | the console's grid | the stand-in console | the session's pty size, from the agent's `ptys` request; the head line must agree |
| `console palette NAME` | the console's sixteen colors | the stand-in console | the head line |
| `screen shows`, `screen lacks` | the text on screen | the TUI's screen | the screen vtium-config drew, from the player's step file (the first probe) |
| `said shows`, `said lacks` | what the commands printed | the commands' output | each command's output, which the session saves |
| `draft …`, `installed …`, `batch …` | the files under /etc/vtium and the person's draft | the stand-in machine's files | the guest's files, which the agent copies out; the plan tool judges them |
| `exited` | vtium-config's exit status | the TUI's state | the session's line for vtium-config's end |
| `console received`, `console never-received` | the bytes vtium-config sent | the stand-in console | not checked; the facts above check what those bytes did |

A check that a fact holds reads it again until it holds, for up to 10 seconds. Then it fails, naming the fact it waited for and what it read last. A check that something is absent reads once, after the time a log line takes to reach the serial console. Tier 3 already waits this way for every fact it reads (tools/tier3/README.md).

The plan tool judges the file checks over the files the agent copied out, with the code the stand-in runner uses. For a check of a display or keyboard, it reads the guest's devices, which the agent reports from sysfs. So a key's value on a head, and the head a device reaches, mean the same in both runners.

### D5: vtium logs each head's font set, cell, grid and palette

vtium logs one informational line for a head whenever its font set, its cell, its grid or its palette changes, and once when the head starts. The line names the head and all four, as in `head console: font set mono, cell 8x16, grid 100x30, palette vga`. The palette reads `custom` once a program has changed a color. The line is a fact for tier 3 and for a person reading the log. The lines vtium logs today name these facts on separate lines and at different times.

> Note 2026-12-16: since this date the line opens with `display-group NAME:` where it opened with `head NAME:`, as in `display-group console: font set mono, cell 8x16, grid 100x30, palette vga`, because vtium's log lines use ADR-1520's term display group. The rest of the line keeps the form above, and tier 3's runner reads the new prefix.

### D6: how tier 3 plays a case

1. The variant boots the guest once. The user `tester` may run the commands that Save and Install run through sudo without a password, as ADR-1208 D5 expects of tier 3's VM. The driver logs in on tty2, and the session runs the case script from the run's disc.
2. For each case, the agent installs the case's machine as root, clears the person's drafts, and restarts vtium's unit. The logged-in session outlives the restart (ADR-1401 D13).
3. The agent hands the session one step at a time, by its number in the case's plan on the run's disc. So the agent's port runs no text that the driver sends, as with its other requests.
4. The session starts `vtium config tui --macro - --live --macro-debug DIR` for the TUI's steps, and hands it the macro's lines. The first line is `Set Live`, so the run is live and Save, Use and Install act for real (ADR-1208 D5).
5. After each macro line, the runner waits for the player's `step-NNNN.txt`. The player writes that file once the TUI rests, so the step's effects have their answers. Then the runner reads the facts of the checks at that step.
6. A command runs at the session's shell as the person. The session saves its output and exit status, and the runner reads them back.

### D7: a case stops at its first mismatch, and the runner keeps the evidence

A case stops at the first check that fails, or at the first step that cannot play. The runner keeps a folder for the case, under the variant's output, holding:

- the real screen, as a PNG from QEMU's screendump;
- the screen vtium-config drew, and the player's step files;
- the failure report, with the keys from the start, which played as a macro reach the same screen (ADR-1208 D6), and each command the case typed;
- the console's log lines since the case began;
- the lines vtium-config logged for each real command of the live run;
- the files under /etc/vtium and the draft, and the pty sizes, as they were at the failure.

The next case then starts from its own machine, so one failure does not hide the next. The variant fails when any case fails, and the report names each case, its step and its check.

### D8: steps that judge a picture stay with the maintainer

A case may hold a line `look-for TEXT` after a step. It says what a person should see there, in the words of an acceptance page's `look-for` comment. Tier 3 saves the real screen at that point onto the run's picture page, beside the text, for the maintainer's verdict (ADR-1505 V3). Neither runner passes or fails it. The help generated from a case shows the line as what the person sees.

### D9: the stand-in console refuses what the real console refuses

The stand-in console follows the real console's rules for each request vtium-config sends:

- OSC 50 switches only while the vtium.conf it started from leaves `allow-font-ops` on. A switch to a font set whose files are missing or not active in batch.conf draws the built-in font.
- The cell is the cell of the font set it draws, read with the font helper's own code.
- The grid request works only while `allow-window-ops` is on. A grid that the displays cannot hold in the current cell gets the largest grid that fits, as vtium logs.
- OSC 4 and OSC 104 change and reset its palette.
- A restart reads the installed vtium.conf through vtium-settings' own reading of a head's keys.

When tier 3 finds a mismatch that the stand-in runner passed, the fix adds the refusal to the stand-in in the same change. So the fast check learns what the real console taught.

### D10: the acceptance pages' flows become cases

The flows of acceptance pages 64, 74 and 76 become cases, with `look-for` lines for what needs eyes: each look's own pointer theme, a size used on the console, and a new font set made from a font for each role. Page 74's case follows the size trial the code has now. Each page then keeps only what needs the maintainer's eyes.

### D11: what changes

- **`tools/use-cases`,** a new crate: the case reader, the plan writer and the judge of file checks.
- **vtium-config-macro and the player** gain `Choose`, `Choose … For` and `Erase` (D3).
- **The scenario tests** gain the stand-in runner, and `sim.rs`'s console gains the rules of D9.
- **vtium** logs the head line (D5).
- **Tier 3** gains the variant `use-cases`, the agent's requests for a case's machine, steps and files, the case script, the sudo rule for `vtium-config apply`, and a section of its README.
- **The cases** gain the flows of D10 and the `look-for` lines.

## Consequences

### Positive

- A defect that only the real console shows fails a case at the step that caused it, with the screen and the log kept.
- The stand-in runner stays fast for authors, and each tier 3 failure teaches it a refusal.
- The maintainer judges only the pictures, from a page, not by pressing the keys of each flow.

### Negative

- vtium maintains a plan tool, three more macro steps, a variant and four agent requests.
- A case that names a device the guest lacks plays with other labels in the VM (the second probe).
- The checks trust the console's log for its font set, cell and palette.

### Neutral

- The bytes vtium-config sends are checked on the stand-in alone.
- The head line adds one log line at each change of a head's font, grid or palette.

## Alternatives Considered

- **Rewrite each case as a macro by hand.** Macros already play everywhere. But each case would exist twice, as a help page and as keys, and the two would drift. The plan tool writes the macro from the case, so the case stays the one source.
- **Record the keys on the stand-in and replay them in the VM.** That needs no new macro step. But the guest lists other fonts and devices than the stand-in machine, so a count of Down presses that reaches `mono` on one misses it on the other. The player resolves a label from the TUI's state on each machine.
- **Read the console's facts through new control socket requests.** That avoids parsing the log. But the control socket is the console's privileged door, and each request widens what a logged-in user may ask. The log already carries the facts, and one line gathers them (D5).
- **Run the cases at every card's V1.** That catches a defect earliest. But a case takes tens of seconds in the VM, and ADR-1505 keeps tier 3 out of a card unless the card touches the install tree, the VT or session handling, DRM and KMS, the GPU context or systemd. The stand-in runner carries the fast check.
