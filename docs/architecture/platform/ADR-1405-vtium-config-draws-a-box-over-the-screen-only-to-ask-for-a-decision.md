---
contract: adr/v1
kind: decision
verb: change
capability: platform
amends:
  - 'ADR-1403#D7: the Flow view'
basis:
  - operator: aaronsb
    level: guided
    said: "it's time to not clear the screen on a subconfiguration screen and instead use a window centered over the previous screen. think how many tui apps as you dig deeper into configurations just place a stack of windows in z order over the last."
    via: "the maintainer in the steering session on 2026-11-25, during the VT review of vtium-config's looks; the GitHub issue that asks for vtium-config's deeper screens to open as stacked windows records the request"
  - operator: aaronsb
    level: guided
    said: "in many cases, a contextual box is only intended to force a decision, too. so many of these don't warrant one"
    via: "the maintainer in conversation with the steering session on 2026-12-07, when the stacked windows were stripped back from this record"
  - evidence: "Read by this record's agent on 2026-12-07 at integration c9f0df7b3. The list box (`ListBox` in crates/vtium-config-widgets/src/list_box/mod.rs) opens under a line with choices: a Flow card's lines, a look card's lines, a setting's values, the font set form's roles, the Fonts tab's filters, the Effects tab's groups, Add to a font set and the color scheme editor. Questions ask on the viewer's last row (`message` in crates/vtium-config-tui/src/view.rs), and the question before a system font is installed adds a box above that row (crates/vtium-config-tui/src/live/sheet.rs). The shell's sheets are boxes drawn with `vtium_config_widgets::menu::sheet`, apart from Find, the Problems screen and Show changes, which take rows with no border (`Sheet::place` in crates/vtium-config-tui/src/sheets/mod.rs). The filter picker replaces the part maker's whole area (`draw` in crates/vtium-config-tab-flow/src/edit/makers.rs). Esc on the font set form's rows sets `tab.form = None` whatever the form holds, though `Form::changed` in crates/vtium-config-tab-looks/src/forms/new_frit.rs says whether it holds a change. The picker's node, `flow.maker.picker`, is a layer by `kind` in crates/vtium-config-tui/src/nav/levels.rs, as `flow.card.list` is. Neither ADR-1403 nor ADR-1206 carries the dated notes that this record's first text said they would gain."
  - precedent: ADR-1403
  - precedent: ADR-1206
  - precedent: ADR-1201
observable:
  - "In the Flow tab at 80×25, Enter on a part maker's choice that filters, such as USB port, opens the filter picker as the list box under that choice, with the rest of the maker visible around it; Esc closes the list box and leaves the maker with the same choice highlighted"
  - "In that list box each value shows the devices it matches on rows under it, Other… comes last, and Enter on Other… opens a value for typing"
  - "On the font set form, Esc with nothing changed closes the form at once; after a role is changed, Esc asks on the message row, [y] throws the form away, and Esc goes back to the form with the change kept"
  - "Every node's snapshot other than those of the filter picker, its typed value and the form's question stays byte-identical"
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "it's time to not clear the screen on a subconfiguration screen and instead use a window centered over the previous screen. think how many tui apps as you dig deeper into configurations just place a stack of windows in z order over the last."
    via: the maintainer in the steering session on 2026-11-25, during the VT review of vtium-config's looks; the request that this record answers
  - operator: aaronsb
    said: "I've decided this refactor is more important than after 0.1.0"
    via: the maintainer in conversation with the steering session on 2026-11-25, about the stacked windows, which had been filed for after 0.1.0 earlier that day; the change moves into 0.1.0, after the work that fixes vtium-config's looks and the work that writes its use cases as scripts
  - operator: aaronsb
    said: "Fit the content (Recommended)"
    via: question tool, 2026-11-25, after the figure of ADR-1405 at 80x25; the option's wording is the steering session's, on the window size
    paraphrase: true
  - operator: aaronsb
    said: "No dimming (Recommended)"
    via: question tool, 2026-11-25, after the figure of ADR-1405 at 80x25; the option's wording is the steering session's, on dimming the screen below
    paraphrase: true
  - operator: aaronsb
    said: "Keep the 80x25 minimum (Recommended)"
    via: question tool, 2026-11-25, after the figure of ADR-1405 at 80x25; the option's wording is the steering session's, on a terminal smaller than 80x25
    paraphrase: true
  - operator: aaronsb
    said: "yes"
    via: conversation, 2026-11-25, asked whether to accept ADR-1405 as it stands after its figure and three answers
  - operator: aaronsb
    said: "'pop-overs' (floating dialogs) likely should remain for contextual actions"
    via: the maintainer in conversation with the steering session on 2026-12-07, after the day's sessions found that the stacked windows would touch about 17 screens, every snapshot, the navigation state of four tabs and how pictures are drawn
  - operator: aaronsb
    said: "in many cases, a contextual box is only intended to force a decision, too. so many of these don't warrant one"
    via: the maintainer in conversation with the steering session on 2026-12-07, after the day's sessions found that the stacked windows would touch about 17 screens, every snapshot, the navigation state of four tabs and how pictures are drawn
  - operator: aaronsb
    said: "let's strip back the adr where it advises the work to make this the canonical view for those boxes."
    via: the maintainer in conversation with the steering session on 2026-12-07, after the day's sessions found that the stacked windows would touch about 17 screens, every snapshot, the navigation state of four tabs and how pictures are drawn
  - operator: aaronsb
    said: "good I like it."
    via: the maintainer in the steering session on 2026-12-07, after reading the rewritten record on its branch
    covers: [when a box]
status: accepted
date: 2026-11-25
deciders:
  - aaronsb
related:
  - ADR-1201
  - ADR-1205
---

# ADR-1405: vtium-config draws a box over the screen only to ask for a decision

## Summary

- **Decided by the maintainer (2026-12-07):** vtium-config's TUI draws a box over the screen only to ask the person for a decision. The person picks one of several choices, answers a question, or confirms an action. Esc in a box backs out without deciding and changes nothing. A screen the person reads or works in takes the tab's whole area, as it does today (D1, D2). For example, a font's detail is a screen to read, and a card, a form or a Settings pane is one to work in. The boxes vtium-config draws today already follow the rule, and three panels that only show something stay as they are (D3).
- **Applied by the steering session (2026-12-07), for the maintainer to read before this edit merges:** two places change. The Flow tab's filter picker asks the person to pick what a part matches. So it opens as the list box over the part maker, where today it replaces the maker (D4). Esc on the font set form throws away everything in it without asking, so once the form holds a change, Esc asks first (D5). The 80×25 minimum stays, no key changes meaning outside those two places, and the interface tree keeps every node (D6).
- **Trades away:** A screen to read or work in still hides the screen it opened from. The person sees where they came from only in the name on its first row. The filter picker has less room under a choice than in the maker's whole area, so a long list of values scrolls sooner.
- **One-way?** No. The rule decides how the TUI draws its screens. The files vtium-config writes do not change, and either change can be undone at the cost of its snapshots.
- **Probes:**
  - *Confident (when a box):* a box over the screen means a decision, and a screen to read or work in takes the tab's area. (Answered 2026-12-07; see `considered`.)
- **Inversion:** The rule sits between "every level is a box" and "nothing is a box". The first is the stacked windows this record first decided. In the second, even a list of choices or a question replaces the screen. vtium-config draws a box where the person must decide, and nowhere else.

> Edited 2026-12-07: the maintainer decided that a box over the screen is for a decision, and stripped the stacked windows out of this record (`considered`, 2026-12-07). The record was titled "vtium-config opens each deeper screen as a window centered over the screen below, and Esc closes the top window". Its D1 to D9 decided that every level below a tab opens as a window centered over the screen below and sized to its content, that the windows stack, and that Esc closes the top one. They also decided double borders for the top window, words in each window's lower border, the deletion of a picture under a window, the stack in the navigation module, the windows' drawing order, and dated notes in ADR-1403 D10 and ADR-1206 D2, which were never written. A figure showed that design. The earlier text is in git at c9f0df7b3.

## Context

vtium-config's TUI has six tabs, and below each tab it opens levels, as ADR-1403 D10's tree of use sets out. A level is a detail or a card, then a list of choices or a typed value. Some levels are boxes drawn over what is on screen, and the rest take the tab's whole area. Until now no record said which is which.

On 2026-11-25 this record decided that every level would open as a window centered over the screen below, with the windows stacked and Esc closing the top one. Building that would have touched about 17 screens, every snapshot, the navigation state of four tabs and the way pictures of the console are drawn. vtium-config is stable now, and the maintainer's concern is that the stacked windows would break much of it. On 2026-12-07 the maintainer decided that boxes stay for contextual actions, and that most of them exist only to force a decision (`considered`). So this record now states when vtium-config draws a box.

A reading of the code at c9f0df7b3 (`basis`) found that the boxes vtium-config draws today already follow that rule, apart from two places. The Flow tab's filter picker asks for a choice but replaces the part maker. The font set form's Esc makes a decision, to throw the form away, without asking.

## Decision

D1 and D2 state the rule. D3 lists what already follows it, D4 and D5 are the two places that change, and D6 says what stays.

### D1: a box over the screen asks for a decision

- **When vtium-config draws a box.** vtium-config draws a box over the screen only when it asks the person to decide something. The person picks one of several choices, answers a question, or confirms an action. The box opens where the decision belongs, such as under the line whose value it picks, so the screen the decision is about stays in sight around it.
- **Esc backs out.** Esc in a box closes it without deciding, and nothing changes. Enter, or the key the box names for an answer, makes the decision.
- **A new screen** takes the same test. A screen that asks for a decision may be a box. A screen to read or work in takes the tab's area (D2).

### D2: a screen to read or work in takes the tab's area

- **What takes the area.** A screen the person reads takes the tab's whole area between the top row and the action bar, as it does today. A font's detail, a color scheme and what a look still misses are such screens. A screen the person works in, such as a card, a form, an editor or a Settings pane, takes the area too.
- **Where the person is.** Such a screen names what is open on its first row, as the Flow tab's breadcrumb `Flow › DP-8` does.
- **Esc goes back** one level, with the item the screen opened from highlighted, as the key table's `esc.layer` row says.

### D3: what already follows the rule

- **The list box.** The list box (`crates/vtium-config-widgets/src/list_box/`) is the pop-up list of choices. It opens under a line with choices: a Flow card's lines, a look card's lines, a setting's values and the font set form's roles. The Fonts tab's filters, the Effects tab's groups, Add to a font set and the color scheme editor open it too.
- **Questions.** A question asks on the message row, the viewer's last row (`message` in `crates/vtium-config-tui/src/view.rs`). The questions before quitting, before an action such as Revert, and before Use of a look whose font is missing all ask there. The question before a system font is installed adds a box above that row, with the exact command it runs (`crates/vtium-config-tui/src/live/sheet.rs`). Use's countdown stays on the message row on purpose, so the console's whole screen stays in view while the person judges a look (ADR-1201 D4, its note of 2026-11-29).
- **The shell's boxes.** The menus, and the sheets drawn with `vtium_config_widgets::menu::sheet`, ask for a decision: File › New…, Manage configurations, a version chosen from History with its two buttons, and Save's review. Save's screen for a file changed on disk, its settling of the lines both sides changed, and its question about a restart ask too.
- **Three panels that only show something.** F1's help, Save's trial screen and Save's last screen are boxes that ask for no decision. They are built, and they stay as they are. A new screen does not take them as its model.
- **Rows with no box.** Find takes rows above the action bar, as the `?` search does. The Problems screen and Show changes fill the viewer with no border, and stay so.

### D4: the filter picker opens as the list box

- **The picker asks for a choice.** In the Flow tab, a part maker's choice that matches by one key, such as USB port, opens the filter picker (`crates/vtium-config-tab-flow/src/edit/pickers.rs`). The picker lists each value the connected devices give for that key, and the person picks one. Today it replaces the maker's whole area (`draw` in `crates/vtium-config-tab-flow/src/edit/makers.rs`).
- **It opens as the list box.** The picker opens as the same list box that cards use, under the maker's choice it opened from, with the rest of the maker in sight around it. What it lists stays as ADR-1403 D7 and its note of 2026-12-03 decide: each value with the devices it matches on rows indented under it, and `Other…` last. Enter on `Other…` opens a value for typing, as `Other…` does in a Flow card's login list.
- **Its keys** are the list box's. Enter picks a value and makes the part, and Esc closes the list box and leaves the maker as it was. A click on a choice acts as it does in any list box.

### D5: Esc on the font set form asks before it throws away a change

- **The form.** The font set form makes a new font set on `n` among the font sets, and changes one of the person's own from Edit (`crates/vtium-config-tab-looks/src/forms/new_frit.rs`). Today Esc on its rows closes it at once and throws away everything it holds, and the action bar says only `[Esc] Back`. Throwing the form's work away is a decision, so vtium-config asks for it.
- **With a change.** The form holds a change once what it holds differs from what it held when it opened (`Form::changed`). Esc then asks on the message row whether to throw the changes away or keep editing. `[y]` throws them away and goes back to the Looks tab. Esc or Ctrl+C goes back to the form with every change kept.
- **With nothing changed,** Esc closes the form at once, as it does today.
- **Inside the form,** Esc keeps its meaning. In a role's list box it closes the list box, and while a value is typed it drops the typed value. Either way the form stays open.

### D6: what stays

- **The 80×25 minimum.** Below 80×25 the TUI draws only the screen that asks for a larger terminal (`MIN_SIZE` in `crates/vtium-config-tui/src/app/mod.rs`), as ADR-1201 D3 decides. No box reaches past the tab's area.
- **The keys and the tree.** Outside D4 and D5, no key changes meaning. No node of ADR-1403's interface tree comes or goes. Two rows of the tree change, and the key table gains one row:
  - `flow.maker.picker` keeps its id and its kind. It is a layer by `kind` in `crates/vtium-config-tui/src/nav/levels.rs`, as `flow.card.list` is. Its description says that the picker opens as the list box over the part maker. Its keys gain `click-choice.layer.list`, the list box's click, as `flow.card.list` lists it. The node names no fields for the search, so the list box offers no search there, and Ctrl+F still opens Find. `flow.maker.picker.typing` stays as it is.
  - `looks.new-frit` names a new key row for Esc in place of `esc.layer`, and that row says that Esc asks first once the form holds a change. The node's `leave` column names the question. The question is `any.question.confirm`, whose description and `reach` column gain the font set form, so no question node is added.
  - This record amends ADR-1403 D7 because D7 decides the picker, what Esc does in the form, and the key table and the interface tree. The work that builds D4 and D5 makes these edits to ADR-1403's tables, with a dated note in ADR-1403 D7.

## Consequences

### Positive

- A later screen has a test to apply: a box asks for a decision, and every other screen takes the tab's area.
- vtium-config's screens, snapshots and navigation state stay as they are, apart from the filter picker's and the font set form's.
- The filter picker opens the same list box as every other set of choices, so the person meets one kind of pop-up list.
- One press of Esc no longer loses the work in a font set's form.

### Negative

- A screen to read or work in still hides the screen below it, and the person goes back with Esc to see that screen again.
- The list box draws one row for each choice today, and the filter picker shows each value's devices on rows under the value. So the list box learns to draw rows under a choice.
- Three panels that only show something stay boxes, as exceptions to the rule.

### Neutral

- The files vtium-config writes, its commands and the help generated from its use cases do not change.
- The snapshots of the filter picker, its typed value and the form's question move once, and go back to the maintainer.

## Alternatives Considered

- **Stacked windows for every level, as this record decided on 2026-11-25.** Each level below a tab opened as a window centered over the screen below, sized to its content, and Esc closed the top window. Not taken: building it would have touched about 17 screens, every snapshot, the navigation state of four tabs and the drawing of pictures, while vtium-config is stable. Most of those windows would also ask for no decision, and the maintainer wants a box to mean one.
- **A box for each read-only detail,** such as a font's detail, a color scheme or what a look still misses, about nine screens. Not taken: those screens ask for no decision, so a box would add no meaning and would move their snapshots.
- **One screen at a time, with a line that names the path, such as `Flow › DP-8`.** This was the alternative to the windows on 2026-11-25. It is now what a screen to read or work in keeps (D2).
