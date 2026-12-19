---
contract: adr/v1
kind: decision
verb: add
capability: platform
extends:
  - ADR-1403
  - ADR-1005
  - ADR-1401
basis:
  - operator: aaronsb
    level: directed
    said: "If someone has a usb hid device mouse with 34 buttons, then it's mappable"
    via: "the maintainer's decisions of 2026-12-10 on input, relayed by the steering session in its brief for this record"
  - operator: aaronsb
    level: directed
    said: "The default is a left click and a right click"
    via: "the maintainer's decisions of 2026-12-10 on input, relayed by the steering session in its brief for this record"
  - operator: aaronsb
    level: directed
    said: "Mouse button behaviour is configurable per pointer device, as a composable part of the display graph from input device to output device. Each button maps to a vtium action (select, extend, paste, menu, scroll, VT switch, roam), a key or string to type, a reported mouse button, or nothing. A tracking program still gets the buttons it asks for, and Shift override stays. A menu is a bindable action, not on by default."
    via: "the maintainer's decisions of 2026-12-10 on input, as the steering session wrote them into its brief for this record"
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "The scroll wheel is part of the map: lines per notch or a page with a modifier, direction including natural scrolling, the horizontal wheel or tilt, high-resolution wheels and smooth scrolling, modifier+wheel actions; no tracking on the normal screen scrolls the scrollback, the alternate screen with mode 1007 sends arrows, tracking reports buttons 4 to 7, Shift scrolls the scrollback."
    via: "the maintainer's decisions of 2026-12-10 on input, as the steering session wrote them into its brief for this record"
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "Touchpad gestures are named triggers in the same map, bound to an action or a key; no protocol reports a gesture to a program. Touchpad settings have no desktop to own them on the console, so vtium owns them per device. Touchscreen gestures stay open."
    via: "the maintainer's decisions of 2026-12-10 on input, as the steering session wrote them into its brief for this record"
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "pointer-hide-while-typing and pointer-hide-timeout are placed per head and per device. After a keypress on the machine's internal keyboard, vtium ignores the paired internal touchpad's motion, taps and scrolling for a short timeout set per device; an external keyboard does not freeze the pad. Palm and thumb detection needs touch-contact data."
    via: "the maintainer's decisions of 2026-12-10 on input, as the steering session wrote them into its brief for this record"
    paraphrase: true
  - standard: "xterm's Control Sequences (ctlseqs), Mouse Tracking, read 2026-12-10: X10 compatibility mode (mode 9) reports presses of buttons 1, 2 and 3 only; wheel mice return buttons 4 and 5, with 64 added to the event code, and their releases are not reported; additional buttons are encoded by adding 64 for buttons 6 and 7, and 128 for buttons 8 through 11; past button 11 the encoding is ambiguous; with Alternate Scroll mode (1007) set, the wheel sends cursor up and down controls while the alternate screen is shown"
  - standard: "Linux's include/uapi/linux/input-event-codes.h: the mouse buttons BTN_LEFT, BTN_RIGHT, BTN_MIDDLE, BTN_SIDE, BTN_EXTRA, BTN_FORWARD, BTN_BACK and BTN_TASK; BTN_TOUCH, BTN_TOOL_FINGER, BTN_TOOL_DOUBLETAP, BTN_TOOL_TRIPLETAP, BTN_TOOL_QUADTAP and BTN_TOOL_QUINTTAP; the axes REL_WHEEL, REL_HWHEEL, REL_WHEEL_HI_RES and REL_HWHEEL_HI_RES; the multitouch axes ABS_MT_SLOT, ABS_MT_TOUCH_MAJOR, ABS_MT_PRESSURE and ABS_MT_TOOL_TYPE; INPUT_PROP_BUTTONPAD"
  - standard: "the kernel's Documentation/input/event-codes.rst, as the steering session's brief gives it and not re-checked: a high-resolution wheel reports 120 units for one notch, and the device also sends the plain wheel axis"
  - standard: "libxkbcommon's compose interface: xkb_compose_state_get_one_sym gives NoSymbol for a sequence whose result is a string, and xkb_compose_state_get_utf8 gives that string"
  - evidence: "docs/design-notes/input-research-2026-12.md, from four scout reports of 2026-12-10 on Ghostty (source), kitty (documentation only), kmscon (source) and mlterm (source): no surveyed terminal lets a program claim a key the terminal binds, and the one cooperative route is a user's mapping that reacts to a variable the program sets; a binding that passes its key on when it cannot act exists in one terminal, and a discussion there reports a leaked keystroke; a crashed program's kitty flags stay in force, and a reset key is the documented cure; the two console terminals read evdev themselves and have no tap-to-click; an input method sees every key before the bindings, its preedit is an overlay at the cursor that is never written into the grid, and on the console the terminal draws the candidate list itself; a Braille display is reached through BrlAPI. Its claim ledger marks which rows were checked again."
  - evidence: "vtium at 67d785d7f, read 2026-12-10, the input path: vtium-platform reads evdev and udev, and runs xkbcommon with one keymap and compose table for the seat and a state for each keyboard (crates/vtium-platform/src/input/keyboard.rs, Keyboard); a compose sequence whose result is a string with no keysym is dropped as cancelled (Keyboard::process); the binary's key order is the VT keys, the power keys, link hints, the head chords, paste, the grabs, DECARM and the encoder (crates/vtium/src/app/key_order.rs, App::key); only Ctrl+Alt+F1 to F12 and XF86Switch_VT_1 to 12 switch the VT (crates/vtium/src/grab.rs, switches_vt)"
  - evidence: "vtium at 67d785d7f, read 2026-12-10, the pointer path: a pointer reports Left, Middle and Right buttons only, and BTN_TOOL_DOUBLETAP and BTN_TOOL_TRIPLETAP count as the middle button held (crates/vtium-platform/src/input/pointer.rs, Pointer::button); BTN_TOUCH marks a touch and clicks nothing; only REL_WHEEL is read, and a wheel event does one thing whatever its step count, three lines of scrollback, a zoom with Ctrl, or one report (crates/vtium/src/head/pointer.rs, wheel and WHEEL_LINES); untracked, the left button selects, the middle pastes and the right clears the selection, and Ctrl with left or right copies a link or a command's output (Head::select_button); Shift overrides tracking unless XTSHIFTESCAPE gave Shift to the program (Head::pointer_event); vtium-term reports buttons 1 to 3 and the wheel's 4 and 5 (crates/vtium-term/src/terminal/input.rs, MouseButton)"
  - evidence: "vtium at 67d785d7f, read 2026-12-10, configuration: natural-scrolling, pointer-hide-timeout and pointer-hide-while-typing are top-level keys (crates/vtium-settings/src/keys.rs); the hide timeout is one seat-wide timer in vtium-platform (crates/vtium-platform/src/input.rs, POINTER_HIDE and InputConfig::with_pointer_hide), and its hide reaches every head and clears the selection (crates/vtium/src/app/input.rs, App::pointer_to); typing hides the head's arrow when the encoder took the key and pointer-hide-while-typing is on, which it is not by default (App::key, Head::hide_pointer)"
  - evidence: "vtium at 67d785d7f, read 2026-12-10, resets: DECSTR clears modifyOtherKeys and both kitty flag stacks, and RIS adds XTSHIFTESCAPE and the rest (crates/vtium-term/src/terminal.rs, soft_reset and hard_reset); every mode of the input path, 1, 9, 66, 1000 to 1007, 1015, 1016, 1034 to 1036 and 2004, returns to its initial value at DECSTR and RIS (docs/modes.md); a console whose program ends starts its next session from a hard reset (crates/vtium/src/head/session.rs, Head::session_ended)"
  - evidence: "the work on the Linux console's other VT keys, read 2026-12-10: with the kernel's default keymap, kbd's linux-keys-bare.inc, the Linux console switches VTs with Ctrl+Alt+F1 to F12 and Alt+F1 to F12, and with Alt+Left and Alt+Right to the previous and the next VT; shells and editors often bind Alt with Left and Right to move by word"
  - evidence: "libinput 1.32.0 as Arch Linux packages it, read with pacman on 2026-12-10: it depends on libevdev, mtdev, libwacom, lua and systemd's libraries"
  - precedent: ADR-1000
  - precedent: ADR-1002
  - precedent: ADR-1005
  - precedent: ADR-1008
  - precedent: ADR-1309
  - precedent: ADR-1400
  - precedent: ADR-1401
  - precedent: ADR-1403
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "Decide later [keep touchpads basic for now: pointer, click, two-finger scroll; record the gesture names in the map so configs stay valid; choose the recognizer when the work starts]"
    via: "the steering session's question tool, 2026-12-10, while reviewing the pull request that proposes this record"
    covers: [who recognizes touchpad gestures]
  - operator: aaronsb
    said: "Paste [the right button pastes by default when no program tracks the mouse]"
    via: "the steering session's question tool, 2026-12-10, while reviewing the pull request that proposes this record"
    covers: [the right button]
  - operator: aaronsb
    said: "On [pointer-hide-while-typing is on by default]"
    via: "the steering session's question tool, 2026-12-10, while reviewing the pull request that proposes this record"
    covers: [hiding the pointer while typing]
  - operator: aaronsb
    said: "Yes, by default [vtium also switches VTs with Alt+F1 to F12 and Alt+Left/Right, each binding able to be turned off]"
    via: "the steering session's question tool, 2026-12-10, while reviewing the pull request that proposes this record"
    covers: [the Linux console's VT keys]
  - operator: aaronsb
    said: "No, a binding always keeps its key"
    via: "the steering session's question tool, 2026-12-10, while reviewing the pull request that proposes this record"
    covers: [whether a binding can pass its key on]
  - operator: aaronsb
    said: "I think taking a string 'reset' seems...weird and wrong maybe? we're using chords to move between sessions already. what kind of sequence might be universally recognizable?"
    via: "the steering session's question tool, 2026-12-10, while reviewing the pull request that proposes this record"
    covers: [a crashed program's keyboard modes]
  - operator: aaronsb
    said: "Reset key is enough [Ctrl+Shift+Delete, key-reset, stays the one way out of a stuck keyboard; no lighter chord]"
    via: "the steering session's question tool, 2026-12-10, while reviewing the pull request that proposes this record"
    covers: [a crashed program's keyboard modes]
  - operator: aaronsb
    said: "key-reset = ctrl+shift+delete, console-reset = ctrl+shift+delete : pressing ctrl+shift+delete activates anything assigned to it"
    via: "the maintainer's message to the steering session, 2026-12-10, reviewing the pull request that proposes this record"
  - operator: aaronsb
    said: "I don't want to get into 'press keys to bind' because that's complicated. I'd rather leave it more single purpose. the operator can figure out on their own (maybe we add a comment on a common tool that they can use to discover their keys). the rescue keys and vt keys could technically be shared. I think what we really want to do is make actions all declareative, and allow shared chords. we should group all the key definitons in one section of the canonical configuration file, and also, this should give us one configuration key system (one crate?) to operate this rather than spread all over the place"
    via: the maintainer's message to the steering session, 2026-12-10, reviewing the pull request that proposes this record
  - operator: aaronsb
    said: "rebind or share, and if they're invalid (like, poorly written in the config, or reference a key that doesn't exist) they always land on the config we have now, as the default, like a builtin. this is so having a missing config file survives"
    via: the steering session's question tool, 2026-12-10, to the question whether a config may unbind the VT-switch keys and the rescue key
  - operator: aaronsb
    said: "bindings is fine, instead of keys. (good catch) crate isolation is probably good. don't want monolith code bricks declarative configuration is something people probably would like. fallback is good, and the fallback to default configuration is a known item, so it's sort of a self healing loop we don't need to offer any kind of migration code. nobody uses vtium really. we can just change it discovering key names suggestion is good. something that occurs to me is if the key name tokens were used in the config, that would make it very easy to check/parse vt switch and rescue chords add to the builtins. we should clearly indicate that it's additve though"
    via: the maintainer's message to the steering session, 2026-12-10, reviewing the restructured record
  - operator: aaronsb
    said: "= sets yours; fixed always added [every [bindings] line uses plain =; for vt-1 to vt-12 and rescue, Ctrl+Alt+Fn and XF86Switch_VT_n are fixed and always work in addition; the line sets only the removable chords, which default to Alt+Fn; an empty line removes Alt+Fn but never the fixed chords; additivity shown by the table's Fixed column, the example config's comment and check-config's output]"
    via: the steering session's question tool, 2026-12-10, on how a [bindings] line for a VT action works
  - operator: aaronsb
    said: "lets accept"
    via: the maintainer's message to the steering session, 2026-12-10
status: accepted
date: 2026-12-10
deciders:
  - aaronsb
related:
  - ADR-1007
---

# ADR-1408: Input flows from each device through vtium's own bindings to the program's encoding, and each device's map says what its keys, buttons, wheel and gestures do

## Summary

- **Decided:** Input reaches a program through fixed stages, each owned by one crate (D1). vtium-platform reads each device's events and applies the device's map. Then xkbcommon gives the key's symbols and compose, and the head file's rules send the device to a head. Next come vtium's VT actions and the rescue, an input method when one is active, vtium's other bindings, and vtium-term's encoding under the modes the program set (D2). Every action vtium runs on a key is declared the same way, as a line of one section of vtium.conf, `[bindings]`, which names the action and its chords (D3). A chord is a list of names joined by `+`, such as `Ctrl+Shift+Delete`. Each name is one that a discovery tool prints, and vtium checks it by looking it up. A key is named by its keysym name, as `xkbcli interactive-evdev` prints it, and a device's code in a map by its evdev name, as `evtest` prints it. Several actions can share a chord, and pressing it runs every one of them, in the order of D3's table (D4). A binding always keeps its key, and no program can claim one. Every action has a built-in default, which for an action vtium has today is today's chord. A missing vtium.conf, a missing section, or a line with a name vtium cannot look up leaves the action on its built-in default. So a broken file heals itself, and `vtium check-config` reports the bad line (D5). Every line uses `=`. The Ctrl+Alt chords of the VT actions and the rescue are fixed: they always work, in addition to whatever the action's line says, and no line removes them. The line sets only the action's removable chords. Alt+F1 to F12 and Alt with Left or Right switch VTs by default, and an empty line removes them (D6). `[bindings]` is the one place for bindings. The top-level `key-` lines, their `--key-` options and the old `grab-` names are removed, a breaking change of vtium.conf (D7). A new crate, vtium-bindings, owns the chord syntax, the name lookups, the action table, the section's reading, the fallback and the matching. The console, vtium-platform and vtium-config all use it (D8). ADR-1005's resets stay, and D9 tabulates them for every input mode. Ctrl+Shift+Delete runs two actions by default: `reset-input`, which resets only the keyboard and mouse modes, and `reset`, the full reset. Each input device can have a map, a `[map NAME]` section of vtium.conf, which says what each code the device reports does (D10). A code can act as a pointer button that a program may track, run an action of `[bindings]`, type a key or a string, or do nothing. The default map works fully with two buttons, because the right button pastes while no program tracks the mouse (D11). The wheel, its tilt and a touchpad's scroll belong to the same map (D12). For now a touchpad gives the pointer, its click and two-finger scroll, and vtium owns the touchpad settings a desktop would own (D13). Taps, swipes, pinches and holds are named triggers in the map, and they do nothing until a later decision chooses what recognizes them. Typing on a laptop's own keyboard pauses its touchpad for a short time, and palm detection by contact shape waits with the gesture decision (D14). The pointer hides by its head's settings, and by default it hides while the user types (D15). An input method's preedit is an overlay that vtium draws, and its committed text goes to the pty as text (D16). A Braille display connects through BrlAPI (D17).
- **Trades away:** vtium.conf gains two section kinds, `[bindings]` and `[map NAME]`, and vtium-config's Flow view gains a part to draw. A vtium.conf that binds keys with top-level `key-` lines loses those bindings, and its owner moves them into `[bindings]` by hand. The operator types each chord by its key names, which another tool shows, because vtium-config does not record a pressed key. vtium owns the two-finger scroll and the typing pause, heuristics that a desktop gets from its compositor. A laptop's touchpad has no tap-to-click until the gesture recognizer is chosen. A stray right click pastes, in a program that does not track the mouse. A binding never passes its key on, so a key bound to an action that has nothing to do is still taken. A mouse button past 11 can never reach a program as a button. Alt+F1 to F12 and Alt with Left or Right stop reaching programs, unless the operator rebinds them. By default the way out of a crashed program's keyboard modes also runs the full reset, which clears the screen and the scrollback. A chord bound twice by mistake runs both actions, and vtium-config shows it as a note, not an error. No file can take the fixed Ctrl+Alt chords of the VT actions and the rescue from a keyboard. Only an isolated head hands them to its program. An input method sees most keys before vtium's bindings, so a method that takes a binding's key hides it.
- **One-way?** Partly. Removing the top-level `key-` lines breaks the files that set them, and the maintainer accepted that because vtium has few users yet. Every action's built-in default is the chord it has today, so a vtium.conf that sets no binding behaves as it does today. The trigger names in a map do not depend on what recognizes the gestures, so the later choice of a recognizer changes no configuration line. The syntax of `[bindings]` and of the maps is what people's files will hold once a release ships them, so it becomes expensive to change after that release.
- **Probes:**
  - *Not confident (who recognizes touchpad gestures):* vtium needs taps, two-finger scroll, swipes, pinches, typing pauses and palm detection from touchpads. There are three ways. vtium can link libinput, the library desktops use, through a thin C binding. It can recognize them in Rust from evdev's multitouch data, as it reads every other event now. Or it can keep touchpads as they are and decide later. For libinput: years of heuristics and per-model quirks. Against: libinput 1.32 also brings libevdev, mtdev, libwacom and lua into vtium's build and its sandbox, and its device handling overlaps what vtium already does. Lean: Rust, starting with taps, two-finger scroll and typing pauses, because the console terminals surveyed read evdev themselves and the map's trigger names leave libinput open later. Which do you want? (Answered 2026-12-10: decide later. Touchpads stay basic for now, with the pointer, the click and two-finger scroll. The map names the gesture triggers so that configuration files stay valid; see `considered`, D13 and D14.)
  - *Not confident (the right button):* with a left click and a right click as the default, the right button can extend the selection, paste, or do nothing. For paste: someone with two buttons or a touchpad then selects and pastes with the mouse alone. Against: a stray right click pastes, and in a program that has not turned on bracketed paste a pasted newline runs a command. Extend is harmless, but then pasting needs the middle button or Shift+Insert. Lean: paste. Which one? (Answered 2026-12-10: paste; see `considered` and D11.)
  - *Not confident (hiding the pointer while typing):* `pointer-hide-while-typing` is off today. Turned on by default, the arrow leaves the text as soon as you type into a program, and it comes back when the mouse moves. A key vtium takes for itself, such as a scroll key, leaves it shown. Lean: on by default. On or off? (Answered 2026-12-10: on; see `considered` and D15.)
  - *Confident (a crashed program's keyboard modes):* when a program inside a session crashes with the kitty keyboard flags or modifyOtherKeys set, vtium leaves them set. They clear at the session's end, at a reset, or with the reset key Ctrl+Shift+Delete, as ADR-1005 decided. vtium cannot tell a program that exited from one that was suspended, and a shell such as fish sets its own flags at each prompt. Lean: keep ADR-1005's answer. Keep it? (Answered 2026-12-10: keep it, with the reset key as the way out and no lighter chord. A later message lets `reset` and a new `reset-input` share Ctrl+Shift+Delete; see `considered`, D4 and D9.)
  - *Not confident (whether a binding can pass its key on):* a binding could act only when its action applies and otherwise hand the key to the program. Ctrl+Shift+C could copy when text is selected and reach the program when nothing is. For: one key serves both. Against: whether a key reaches the program then depends on state the user cannot see, and the one terminal surveyed that offers it has a report of a leaked keystroke. Lean: no, a binding always takes its key, and emptying a binding hands the key over. Do you want pass-on? (Answered 2026-12-10: no, a binding always keeps its key; see `considered` and D4.)
  - *Not confident (the Linux console's VT keys):* on the Linux console, Alt+F1 to F12 also switch VTs, and Alt with Left or Right goes to the previous or next VT. vtium could bind them the same way by default, with a vtium.conf key that hands them back to programs. Against: shells and editors use Alt with Left and Right to move by word. Lean: bind them by default, to match the Linux console. Yes or no? (Answered 2026-12-10: yes, by default, each binding able to be turned off; see `considered` and D6.)
- **Inversion:** One end is the desktop terminal's model, where the terminal owns input and a program gets what is left. The other is the Linux console's raw keyboard mode, where the program gets every event raw. vtium keeps the keys and buttons that lead out of a program or act on the console, as bindings the operator edits in one section. It gives the program every other event, in the encoding the program asked for. For devices, it sits between one global setting for every mouse and a desktop's settings panel. vtium puts each device's behaviour in the same file and the same flow that already place the device on a head.

## Context

Input in vtium crosses three crates and five decision records. vtium-platform reads the devices and the keyboard layout (ADR-1400, ADR-1401). The binary decides which head a device serves, which keys vtium takes and what the pointer does (ADR-1401, ADR-1005 D7). vtium-term encodes keys and mouse reports by the modes the program set (ADR-1000, ADR-1005). vtium.conf holds the configuration as one flow from the displays to the input devices (ADR-1403). No record names the whole path, so a new kind of input, such as an input method or a touchpad gesture, has no stated place in it.

The maintainer decided on 2026-12-10 how each pointer device behaves (`basis`). A device's buttons, wheel and gestures are configurable per device, as a part of the flow from the input device to the display. Any button a device reports can be mapped, and the default needs only a left and a right click. vtium owns the touchpad settings that a desktop would own on another system. This record places that map in the pipeline and in vtium.conf.

The keys vtium takes are spread out today. 22 of them are top-level `key-` lines of vtium.conf, read through the key table in vtium-settings and matched in the binary (ADR-1005 D10). The VT keys and the rescue key are fixed, and vtium-platform matches them itself (ADR-1401 D3 and D9). The maintainer asked on 2026-12-10 that every action be declared the same way, in one section, with shared chords allowed, and that one component own the whole system (`considered`). The maintainer also decided that a bad or missing binding always lands on today's chord, "so having a missing config file survives". In a later review the same day, the maintainer decided that the change needs no migration, and that the file uses the names the discovery tools print. Chords written for the VT actions and the rescue add to the built-in ones, and a later answer that day kept `=` on every line (`considered`).

The research note `docs/design-notes/input-research-2026-12.md` surveys four terminals, two of them on the Linux console. The `basis` gives the findings this record rests on. The note's claim ledger marks which of them were checked again.

The maintainer answered the record's six probes on 2026-12-10, and in later messages let several bindings share one chord and set how the bindings are declared (`considered`). The decisions below carry those answers.

## Decision

### D1: the stages and who owns each

A key press and a pointer event each pass through these stages, in this order.

| Stage | What happens | Owner | Decided by |
|---|---|---|---|
| 1. The device | vtium reads the device's evdev events, which a head file's rules let it open | vtium-platform | ADR-1400, ADR-1401 D3 and D4 |
| 2. The device's map | a code the map binds becomes a pointer button, an action, a key, text or nothing; a touchpad's contacts become motion, a click and two-finger scroll, and later taps and gestures | vtium-platform recognizes, the binary acts | D10 to D14 |
| 3. Layout and compose | a key code becomes symbols and characters, through xkbcommon's keymap and compose table | vtium-platform | ADR-1005 D8 and D9 |
| 4. The head | the head file's rules send the device to a head, or let it roam to the active head | the binary | ADR-1401 D5 |
| 5. The input method | when one is active, it takes the keys it composes with and returns committed text | the binary, with the method | D16 |
| 6. vtium's bindings | the key order of D2, with the chords `[bindings]` declares | the binary runs the actions, and vtium-bindings matches the chords | D2 to D8, ADR-1005 D7 |
| 7. The encoding | a key or a pointer event becomes bytes under the modes the program set | vtium-term | ADR-1005, ADR-1000 |
| 8. The pty | the bytes reach the session | vtium-platform | ADR-1400 |

The VT actions and the rescue are bindings of stage 6, but they act before stage 5, as D2 says. A pointer event takes the same path with its own stage 6: the pointer's place, the selection, the wheel and the buttons' actions. Its stage 7 is mouse reporting under the tracking modes the program set (D11, D12).

The encoding in stage 7 depends on the modes the program set. A key goes out in xterm's legacy encoding, or with modifyOtherKeys, or under the kitty keyboard protocol's flags. The cursor and keypad modes (DECCKM, DECKPAM and mode 66) and the Alt and Meta modes (1034, 1035 and 1036) shape it too, as ADR-1005 D6 decides. A pointer event goes out under tracking modes 9, 1000, 1002 and 1003, in the encoding that mode 1006, 1015 or 1016 chooses. Mode 1004 reports focus, and mode 2004 brackets a paste.

### D2: the key order

vtium handles each key press in this order. A step that acts takes the key, and its repeats and release follow it, as ADR-1005 D7 decides.

| Step | What acts | Where it is set |
|---|---|---|
| 1 | a code the device's map binds (D10) | the device's `[map NAME]` section |
| 2 | a chord bound to a VT action or the rescue (D6), from a keyboard whose VT keys count (ADR-1401 D3) | `[bindings]` |
| 3 | the input method, while one is active (D16) | the input method's own settings |
| 4 | a chord bound to a power action | `[bindings]` |
| 5 | link hints, which take every other key while they are on (ADR-1002) | `[bindings]`, the `link-hints` action |
| 6 | a chord bound to any other action | `[bindings]` |
| 7 | DECARM drops a repeat while the program turned repeat off | the program's mode 8 |
| 8 | the encoder | vtium-term |

Step 2 is where the VT keys act today. Steps 4 to 8 are today's order, with the head chords, paste and the grabs of ADR-1005 D7 now one step. The record adds steps 1 and 3, and step 2 now reads its chords from D3's table and `[bindings]`.

- **A chord runs all its actions at one step.** When a chord is bound to several actions, vtium runs them at the first step that holds one of them that acts, as D4 says. The key goes no further. So a chord that shares a VT action with `paste` pastes before the input method sees it.
- **A map cannot take the keys of the VT actions and the rescue.** A map line that binds a key that one of their chords uses, its modifiers included, is a bad line (D5). vtium ignores it, and `vtium check-config` reports it. So no map can leave a person without a way off a console.
- **The input method comes after the VT actions.** A method that composes can never take the way to another VT or the rescue. It comes before every other binding, because a method that composes reads keys such as Space, Enter and the arrows that a binding might also name.
- **A key from a map's `key` value enters at step 2.** A mouse button bound to `key Shift+Insert` therefore pastes through the `paste` action, as the same key on a keyboard does.

### D3: every action is declared in one section, `[bindings]`

The maintainer asked to "make actions all declareative" and to "group all the key definitons in one section of the canonical configuration file" (`considered`). So every action vtium runs on a chord is declared the same way, in one section of vtium.conf.

- **The section is `[bindings]`.** It has no name after the word, and a vtium.conf has at most one. It comes after the top level and before the first `[look NAME]` section, because its actions belong to the whole console, as the top level's keys do. vtium reads the first `[bindings]` section and reports a second one, whose lines do nothing.
- **Why not `[keys]`.** In vtium.conf a key is the name on the left of every setting line, so "a key of the `[keys]` section" would mean two things (ADR-1403 D4 and D5). ADR-1005 already calls each line a key binding, after the maintainer's rename of 2026-11-07. `[bindings]` also reads as a list, like `[rules]` and `[labels]`, the other sections with no name.
- **Each line is `ACTION = CHORDS`,** for every action. The value is a list of chords separated by commas, such as `zoom-in = Ctrl+plus, Ctrl+equal`. vtium drops the spaces around each name. An action named on two lines is reported, and vtium reads its first line.
- **A chord is names joined by `+`.** The last name is the key, and every name before it is a modifier, as in `Ctrl+Shift+Delete`. The modifiers are `Shift`, `Ctrl`, `Alt`, `Logo` and `Lock`, in any case. The key is an xkbcommon keysym name, written in its own case, as `xkbcli interactive-evdev` prints it: `Delete`, `plus`, `F1` or `XF86AudioMute`.
- **vtium checks each name by looking it up.** It looks a modifier up in the list of five, and a key with xkbcommon's lookup of keysym names, `xkb_keysym_from_name`. No modifier, keysym name or evdev name holds `+` or `,`, so splitting a value at those two characters gives its names. The value needs no other grammar. A map names a device's codes the same way, by the kernel's evdev names (D11).
- **Why `Ctrl+Shift+Delete` and not `<Ctrl><Shift>Delete`.** Once every name is a lookup, the angle brackets say nothing that a name's place in the chord does not. vtium's own pages and most people already write a chord with `+`. In xkb's own files, angle brackets name key codes, such as `<LCTL>`, so `<Ctrl>` looks like a name of a kind it is not. vtium reads the one form only. The change breaks no file that D7 does not already break, because `[bindings]` is new.
- **Typing a chord by name is the one way to bind it.** The maintainer decided that vtium-config does not record a pressed key as a binding, to keep it "more single purpose" (`considered`). To find a key's name, the operator runs `xkbcli interactive-evdev`, which libxkbcommon ships beside the library vtium already uses. Some distributions package it separately, as Debian's libxkbcommon-tools does. It runs on the console, as root or as a member of the `input` group. It prints each key's keysym name as the key is pressed, and `--layout` sets the layout to match vtium.conf's. The example vtium.conf names the tool in a comment above `[bindings]`, and names `evtest` above the maps (D10). Naming the tools there is the steering session's call, which the maintainer may overrule.
- **The maps name the same actions.** A device's map gives an action another trigger, such as a mouse's side button (D11). A map line names the action, and `[bindings]` still decides what chords run it. A map can name every action of the table below except `rescue`, which moves the keyboard that pressed it. A map can also name the pointer's own actions, `select`, `extend` and `menu`, which no chord runs.

Every action, with its built-in chords and what it does. The table's order is also the order in which a shared chord runs its actions (D4). An action's built-in chords are of two kinds:

- **Fixed chords** always act, in addition to whatever the action's line says, and no line removes them. Only `vt-1` to `vt-12` and `rescue` have them (D6).
- **Default chords** are the removable ones. They are the value of the action's line when vtium.conf has no line for it, and a line replaces them, as every vtium.conf value replaces its default.

| Action | Fixed chords, which always act beside the line's | Default chords, which a line replaces | What it does |
|---|---|---|---|
| `reset-input` | none | `Ctrl+Shift+Delete` | returns the input modes of the console shown to their initial values, and keeps the screen (D9) |
| `reset` | none | `Ctrl+Shift+Delete` | resets the console shown as RIS does, and clears the screen and the scrollback (ADR-1005 D10) |
| `paste` | none | `Shift+Insert` | pastes the copied text, once a press |
| `link-hints` | none | `Ctrl+Shift+O` | starts link hints, or ends them while they are on (ADR-1002) |
| `scroll-up`, `scroll-down` | none | `Shift+Up`, `Shift+Down` | scrolls the view by a line, on the main screen only (ADR-1005 D7) |
| `page-up`, `page-down` | none | `Shift+Prior`, `Shift+Next` | scrolls the view by a page, on the main screen only |
| `prompt-up`, `prompt-down` | none | `Ctrl+Shift+Up`, `Ctrl+Shift+Down` | jumps to the prompt above or below, on the main screen only (ADR-1002) |
| `zoom-in`, `zoom-out` | none | `Ctrl+plus, Ctrl+equal`, `Ctrl+minus` | makes the font of the console shown larger or smaller |
| `rotate-cw`, `rotate-ccw` | none | `Logo+plus, Logo+equal`, `Logo+minus` | turns the head's displays a quarter turn |
| `console-next`, `console-previous` | none | `Ctrl+Logo+Right`, `Ctrl+Logo+Left` | shows the head's next or previous console (ADR-1401 D5) |
| `console-open`, `console-close` | none | `Ctrl+Logo+Return`, `Ctrl+Logo+BackSpace` | opens or closes a console, under an open policy (ADR-1401 D5) |
| `focus-next`, `focus-previous` | none | `Ctrl+Logo+Up`, `Ctrl+Logo+Down` | moves the active head, from a roaming keyboard (ADR-1401 D5) |
| `vt-1` to `vt-12` | for `vt-1`, `Ctrl+Alt+F1, XF86Switch_VT_1`, and the same for each number | for `vt-1`, `Alt+F1`, and the same for each number | switches to that VT, from a head that is not isolated (D6) |
| `vt-previous`, `vt-next` | none | `Alt+Left`, `Alt+Right` | switches to the previous or the next VT (D6) |
| `rescue` | `Ctrl+Alt+FN, XF86Switch_VT_N`, where N is the VT vtium runs on | none | under an open policy, makes the keyboard that pressed it roam for the rest of the boot (ADR-1401 D9) |
| `reboot`, `power-off`, `suspend` | none | none | reboots, powers off or suspends the machine |

The actions that act on the console shown come first, then the head's actions, then those that leave the VT, and the power actions last. So when one chord runs several actions, each acts on the console the person saw when they pressed it.

A `[bindings]` section that changes four defaults:

```ini
# Key names: run `xkbcli interactive-evdev` on the console as root,
# press the key, and copy the keysym name it prints. Escape quits.
[bindings]
# The full reset gets a chord of its own, so Ctrl+Shift+Delete
# resets the input modes alone.
reset = Ctrl+Alt+Shift+Delete
# Alt with Left and Right go to the shell, to move by word.
vt-previous =
vt-next =
# Ctrl+Alt+F1 always works in addition to what you write here,
# and so does XF86Switch_VT_1. This line replaces the default
# Alt+F1 with Logo+F1.
vt-1 = Logo+F1
```

### D4: a chord runs every action bound to it, and no program claims one

- **Several actions can share one chord.** Pressing the chord runs every action bound to it that acts on the screen shown, as the maintainer asked: "pressing ctrl+shift+delete activates anything assigned to it". The VT actions and the rescue can share a chord too (`considered`). The actions run in the order of D3's table, at the step of D2 that holds the first of them. The program sees neither the chord's press nor its release.
- **An action acts only where it applies.** The scroll actions and the prompt jumps act on the main screen only (ADR-1005 D7). The VT actions and the rescue act only from a keyboard whose VT keys count, on a head that is not isolated (ADR-1401 D3 and D5). The focus actions act only from a roaming keyboard. When none of a chord's actions acts, the chord goes on down the key order and reaches the program.
- **The default `rescue` shares a chord with a VT action.** When vtium runs on VT 3 and VT 3 is shown, Ctrl+Alt+F3 runs `vt-3`, which has nothing to do, and `rescue`, which moves the keyboard. This is today's behaviour, now stated as a shared chord.
- **A shared chord is a note, not an error.** `vtium check-config` names each chord that several actions share, as a note, so that a person sees it. vtium-config shows the same note beside each action of the chord. To split a shared chord, the operator gives one action another chord.
- **A binding takes its key whenever the key matches,** where its action applies. It does not first ask whether its action has anything to do. A paste with nothing to paste, or a prompt jump with no marks, still takes the key. To hand a key to programs, the operator empties its binding, or isolates the head (ADR-1401 D5). The maintainer decided that a binding never passes its key on (`considered`).
- **No program can claim a key that vtium binds.** No escape sequence moves, disables or adds a binding. The bindings are vtium.conf's, and root owns that file (ADR-1403 D3). A program that needs a key vtium binds tells the user, who changes vtium.conf. The kitty keyboard protocol's flag 8 changes how vtium encodes the keys it sends, and never which keys it sends (ADR-1005 D7).
- **vtium sets nothing a binding could react to.** The bindings have no condition on a variable a program sets, because such a variable would let program output change which keys vtium keeps.

### D5: the built-in defaults, and what vtium does with a bad line

The maintainer decided that a bad binding lands on today's chord, "like a builtin", "so having a missing config file survives" (`considered`). A bad binding is one "poorly written in the config", or one that names "a key that doesn't exist".

- **Every action has built-in chords,** the fixed and default chords of D3's table. vtium compiles them in, so it needs no file to have them.
- **vtium falls back action by action.** An action keeps its built-in chords when vtium.conf is missing or vtium refuses it (ADR-1403 D3). It also keeps them when the file has no `[bindings]` section, when the section has no line for the action, and when the action's line is bad.
- **A bad line is one vtium cannot read whole.** A name that is not one of the five modifiers makes the line bad. So does a key name that xkbcommon's lookup does not find, or finds only in another case, and an empty name between two `+` or `,`. vtium never keeps part of a line, so one bad chord sends the whole line back to the action's built-in chords.
- **What `vtium check-config` reports for a name it cannot look up.** It gives the file, the line number and the name, and says that the action keeps its built-in chords, which it lists. A keysym name written in the wrong case is reported with its right spelling, as today. The console logs the same report when it starts or reloads.
- **A line that names no action vtium knows** is reported and ignored, as an unknown key is (ADR-1510 D2).
- **A bad line drops only itself.** The rest of `[bindings]` still applies, and so does every other section. This departs from ADR-1403 D5, where a bad value in a section drops the section.
- **The fallback heals a broken file.** The built-in chords are always the known starting point. A missing, broken or half-edited `[bindings]` leaves each action whose line vtium cannot read on the chords it has with no file. The next correct edit applies over that same start. The maintainer called it "a self healing loop" (`considered`).
- **An empty value removes the action's default chords.** For most actions that leaves no chord, and the key reaches the program, as ADR-1005 D10 has it. `vt-previous =` hands Alt+Left back to the shell. For a VT action or the rescue, an empty value removes no fixed chord, so `vt-1 =` drops Alt+F1 and leaves Ctrl+Alt+F1 and XF86Switch_VT_1. `vt-previous` and `vt-next` have only default chords, so `vt-next =` leaves `vt-next` with no chord.
- **No line removes a fixed chord.** The fixed chords of `vt-1` to `vt-12` and the rescue lead to every other VT and win a keyboard back to a head (ADR-1401 D9). The maintainer decided that chords written for them add to the built-in ones (`considered`). A bad line of a VT action or the rescue leaves the action on its default chords, such as Alt+F1, and its fixed chords act throughout. So every keyboard whose VT keys count keeps a way off a console, whatever the file says. `vt-previous` and `vt-next` have no fixed chords, because the maintainer decided that each Alt binding can be turned off, and `vt-1` to `vt-12` still lead off the console.
- **A map line falls back the same way.** A map line can fail to parse, or name a code, a trigger or an action that vtium does not know. Such a line leaves its code or trigger on the built-in default (D11, D13). An empty value in a map is a bad line too, because `none` is the way to drop a code. vtium reports the line and keeps the rest of the map. A `match` line that does not parse is dropped alone, and a map with no `match` line that parses serves no device.

### D6: the VT actions and the rescue

The VT actions and the rescue are bindings of `[bindings]`, as every other action is. ADR-1401 still decides which keyboards may switch VTs, when the rescue acts, and what it does. This record changes only which chords run them.

- **A line sets only the removable chords, and the fixed chords act in addition.** The maintainer decided that "vt switch and rescue chords add to the builtins", and asked that this be clearly indicated (`considered`). A later answer kept plain `=` on every line of `[bindings]`. So the line of `vt-1` to `vt-12` or `rescue` sets that action's default chords, as every other line does, and its fixed chords act beside them. With `vt-1 = Logo+F1`, Logo+F1, Ctrl+Alt+F1 and XF86Switch_VT_1 switch to VT 1, and Alt+F1 no longer does.
- **Three places show that the fixed chords add, so a reader cannot miss it.** D3's table gives them a column of their own. The example vtium.conf's comment above these lines says "Ctrl+Alt+F1 always works in addition to what you write here". For each VT action and the rescue, `vtium check-config` prints the effective chords as "fixed + yours": the fixed ones, marked as built in, and then the ones the line sets. vtium-config shows the same list beside each of these actions.
- **The fixed chords are today's VT keys.** For `vt-1` to `vt-12` they are Ctrl+Alt+F1 to F12 and XF86Switch_VT_1 to 12. The rescue's are below.
- **Alt+F1 to F12 and Alt with Left or Right switch the VT by default,** as the Linux console's default keymap does. They are default chords, so a line replaces them. The maintainer decided that each of them can be turned off (`considered`). `vt-1 =` hands Alt+F1 to programs, and `vt-previous =` hands Alt+Left to the shell. The switch `vt-keys-alt`, which an earlier draft of this record proposed, does not exist. This is the steering session's call, which the maintainer may overrule.
- **The fixed Ctrl+Alt chords match as the VT keys match today.** `Ctrl+Alt+F1` matches whatever other modifiers are held. A chord whose key is an XF86Switch_VT key matches whatever modifiers are held, because the keyboard layout makes that key from Ctrl, Alt and an F key. Every other chord, `Alt+F1` included, matches its modifiers exactly, so Shift+Alt+F1 still reaches the program (ADR-1005 D10).
- **The rescue's fixed chords follow the VT vtium runs on.** They are the Ctrl+Alt F key and the XF86Switch_VT key of that VT, as today. The `rescue` line sets chords of its own beside them, the same on every VT. It has none by default.
- **vtium watches for these chords on the keyboards the rules ignore.** Under an open policy, vtium opens such a keyboard only to watch for the chords of the VT actions and the rescue (ADR-1401 D9). It now watches for their fixed chords and for the chords that their lines in `[bindings]` set.
- **During a hand-over of the display** to a graphical program (ADR-1401 D16), only the chords that hold both Ctrl and Alt and the XF86Switch_VT keys act. So Alt+F1 to F12 and Alt with Left or Right reach the graphical program alone.
- **vtium does not bind Logo with Left or Right** to the VTs. Those keys sit beside the console chords, Ctrl+Logo with Left and Right.

### D7: `[bindings]` is the one place, and the top-level `key-` lines are removed

The maintainer decided that the change needs no migration: "we don't need to offer any kind of migration code. nobody uses vtium really. we can just change it" (`considered`). So this is a breaking change of vtium.conf.

- **The 22 top-level `key-` keys are removed,** from `key-paste` to `key-focus-previous`. So are the `--key-` options that set them on vtium's command line. vtium reads no binding anywhere but `[bindings]`.
- **The old `grab-` names go with them.** vtium reads four old names, `grab-paste`, `grab-reboot`, `grab-power-off` and `grab-suspend`, as the `key-` lines they were renamed to (ADR-1005 D10). They are top-level binding lines too. An earlier draft of this record also read kmscon's other `grab-` names as aliases, and that goes as well.
- **An old line is an unknown key.** vtium reports a top-level `key-` or `grab-` line and ignores it, as it does any key it does not know (ADR-1510 D2). The action keeps its built-in chords (D5).
- **No binding is set on the command line.** An earlier draft of this record let a `--key-` option win over `[bindings]`. With the options gone, `[bindings]` alone sets the chords. This is the steering session's call, which the maintainer may overrule.
- **The example vtium.conf and the pages change with it.** `crates/vtium/install/vtium.conf.example` replaces its `key-` lines with a `[bindings]` section that lists every action with its chords, commented out, and the comments of D3 and D6. `docs/config.md`, which the key table generates, lists the section's actions in place of the keys. `docs/keys.md` names the actions too.

### D8: one crate owns the bindings

The maintainer asked for "one configuration key system (one crate?) to operate this rather than spread all over the place" (`considered`). Today the binding code sits in four places:

- **The binary, `crates/vtium`.** The chord type, its parser, its matcher and the names it prints are in `src/grab.rs` (`Chord`, `parse`, `matches`, `written`, `pressed`). So are the order of the 22 actions (`ORDER`), the table that matches a pressed key (`Bindings`), and the check that refuses a VT chord (`switches_vt`). `head/chord.rs` (`HeadChord`) and `power.rs` (`PowerKey`) name actions. `config/mod.rs` gives a shared chord to the first action and reports the rest (`resolve_bindings`, `Problem::BoundTwice`, `Problem::SwitchesVt`). `app/key_order.rs` runs the key order (`App::key`).
- **vtium-settings.** The 22 `key-` rows of the key table, their defaults and descriptions, and the old `grab-` names (`RENAMED`) are in `src/keys.rs`. `src/conf.rs` makes an empty value bind nothing.
- **vtium-platform.** The VT keys are a fixed match in `src/vt/kernel.rs` (`switch_target`). The kernel VT, the broker's VT, the test VT, the seat and the watch of ignored keyboards all call it (`src/input.rs`, `device_events`).
- **vtium-config.** Its Settings view edits a key binding's value as text, with an empty value binding nothing and the word `default` restoring the default (`crates/vtium-config-tab-settings/src/value.rs`). Its checks come from `vtium check-config`.

**The owner is a new crate, vtium-bindings.** It holds the chord syntax and its parser, and the two name lookups: keysym names through xkbcommon, and evdev names in a table of the kernel's input codes. It also holds the action table, with each action's fixed chords, default chords and description. It reads `[bindings]`, applies D5's fallback and makes the reports, the effective chords that `vtium check-config` prints among them. It matches a pressed key to the actions bound to it, in run order, and it reads the names and values of a map's lines.

- **Not vtium-settings,** because vtium-platform must match the VT actions and the rescue. vtium-platform does not link vtium-settings, which would bring vtium-font's and vtium-term's constants into it.
- **Not vtium-platform,** because vtium-settings must read `[bindings]` to check a file, and it does not link the platform's devices, VTs and seat.
- **Not the binary,** because vtium-platform and vtium-config cannot link the binary.
- **A small crate that both can link** depends only on xkbcommon, which every program that links vtium-platform already builds. It carries the kernel's names of input codes as a table of its own. vtium-settings links it to read the section, vtium-platform to tell which VT a key press names, and the binary to run the key order. vtium-config reaches it through vtium-settings. So the console, `vtium check-config` and vtium-config read a binding the same way.
- **What stays where it is.** The binary runs each action: the power keys, the head chords, the grabs and the resets. vtium-platform still decides whether a VT switch can happen now, and asks the broker for it. vtium-settings still splits vtium.conf into its sections and hands the lines of `[bindings]` to vtium-bindings.

### D9: what the program's input modes are, and what resets them

Each console of each head has its own terminal, so each console keeps its own modes. The kitty keyboard flags are also kept for each screen of a console, main and alternate (ADR-1005 D3).

| State | DECSTR | RIS | Switching to or from the alternate screen | A program inside the session ends | The session ends and the console starts again | `reset` | `reset-input` | vtium restarts and keeps the session |
|---|---|---|---|---|---|---|---|---|
| kitty flags, both stacks | cleared | cleared | each screen keeps its own | kept | cleared | cleared | cleared | kept |
| modifyOtherKeys | cleared | cleared | kept | kept | cleared | cleared | cleared | kept |
| Cursor and keypad modes: 1, 66, DECKPAM | reset | reset | kept | kept | reset | reset | reset | kept |
| Alt and Meta: 1034, 1035, 1036 | set again | set again | kept | kept | set again | set again | set again | kept |
| Mouse tracking and encoding: 9, 1000 to 1003, 1006, 1015, 1016 | reset | reset | kept | kept | reset | reset | reset | kept |
| Focus reports, 1004; bracketed paste, 2004 | reset | reset | kept | kept | reset | reset | reset | kept |
| Alternate scroll, 1007 | set again | set again | kept | kept | set again | set again | set again | kept |
| XTSHIFTESCAPE | kept | cleared | kept | kept | cleared | cleared | cleared | kept |

- **A program inside the session that ends leaves its modes as they are.** vtium sees the session's process, not the programs that the shell runs. So a crashed editor's kitty flags and modifyOtherKeys stay until a reset, the reset chord or the session's end, as ADR-1005 D4 decides. The maintainer kept that decision (`considered`).
- **The way out is the reset chord, Ctrl+Shift+Delete.** vtium already uses chords to leave a console, so the way out of stuck modes is a chord too. By default two actions share it (D4):
  - `reset`, the full reset of ADR-1005 D10, returns every mode to its initial state as RIS does, and clears the screen and the scrollback. Its meaning and its default chord do not change.
  - `reset-input`, new in this record, returns every mode in the table above to its initial value, as its column shows. Among them are the kitty flags of both screens, modifyOtherKeys, mouse tracking and bracketed paste. It keeps the screen, the scrollback and every other mode.
- **With both on one chord,** `reset-input` runs first and then `reset`, in the order of D3's table. So the chord resets the whole console. An operator who wants to keep the screen gives `reset` another chord or empties it, and Ctrl+Shift+Delete then resets the input modes alone. Typing the `reset` command also works while Enter still sends a plain byte, but the chord is the way out that this record names.
- **The session's own end** restarts the console from a hard reset (ADR-1401 D1), so no mode outlives the session.
- **A restart of vtium that keeps the sessions** keeps every mode, as ADR-1400 decides for a restart.
- **A VT switch changes no mode.** It sends a release for every key the program saw pressed, as ADR-1005 D7 decides.

### D10: each device's map, in the configuration's flow

The maintainer decided that a device's behaviour is "a composable part of the display graph from input device to output device" (`basis`). In vtium.conf the flow already runs from the displays through the heads to the input devices (ADR-1403 D1). A device's map is a new part on the input side of that flow, between a device and its head.

- **A map is a `[map NAME]` section.** It comes after the `[head NAME]` sections and before `[rules]`. Its `match` lines name the devices it serves, each written as a rule's MATCH is written (ADR-1401 D4), so `match = serial:046d:c52b:7A1B2C3D` or `match = class:touchpad`. A section may have several `match` lines.
- **A device takes the first map whose `match` line matches it,** in the file's order, as the first line of `[labels]` that matches a device wins (ADR-1403 D4). A device that no map matches takes the top level's map keys, and a key the top level leaves unset takes its built-in default.
- **The top level's map keys are the defaults every map inherits,** as the top level's other keys are the defaults every head inherits (ADR-1403 D5). `natural-scrolling` is one of them already, so a vtium.conf that sets it keeps its meaning.
- **A map and `[bindings]` divide the work.** `[bindings]` says which chords run each action, for every keyboard. A map says what each code of one device does, and one thing a code can do is run an action of `[bindings]` (D3).
- **A map places nothing.** The rules still decide which head a device serves, and a device the rules ignore has no map. Several devices can share one map. The kernel splits some physical devices into several event nodes, such as a mouse with a keyboard interface. Such a device takes one map when the map matches by `path` or `serial`.
- **A map holds what a device does, never where it goes.** So vtium-config's Flow view draws a map as a box between an input and its terminal. A person composes a path from a display, a terminal, a map and an input.
- **A device is found by using it.** vtium-config identifies an input device by a key press or a button press on it, and offers the device's strongest match keys for a new map (ADR-1401 D12). The press only finds the device, and vtium-config binds nothing from it (D3).
- **`evtest` names a device's codes.** It prints each event with the kernel's name for its code, such as `BTN_SIDE`, and a map line takes that name (D11). vtium-config does not show button codes, so the example vtium.conf names `evtest` in a comment above the maps. This is the steering session's call, which the maintainer may overrule.

A map for a mouse with side buttons, and one for a laptop's touchpad:

```ini
# Code names: run `evtest` as root, choose the device, press the
# button, and copy the name it prints, such as BTN_SIDE.
# Back and forward show the head's previous and next console.
[map desk-mouse]
match = serial:046d:c52b:7A1B2C3D
button-BTN_SIDE = console-previous
button-BTN_EXTRA = console-next

[map laptop-pad]
match = class:touchpad
click = fingers
natural-scrolling = on
typing-pause = 300
# Valid now, and acts once a recognizer is chosen (D13).
gesture-swipe-3-left = console-previous
gesture-swipe-3-right = console-next
```

> Note 2026-12-16: the `[map NAME]` sections go after the `[display-group NAME]` sections since this date, because vtium.conf names a head's section `[display-group NAME]` by ADR-1520's dictionary (ADR-1520 D8). For one release vtium still reads a `[head NAME]` section, and `vtium check-config` warns on it.

### D11: buttons

- **A button is named by the code the device reports,** with the kernel's evdev name, as `evtest` prints it. Such names are `BTN_LEFT`, `BTN_SIDE` or `BTN_TASK`, and the `KEY_` codes that many USB mice send for their extra buttons, such as `KEY_PROG1`. vtium checks the name by looking it up in the kernel's table of input codes, `input-event-codes.h`. A code the table does not name is written as the number `evtest` prints for it, such as `280`. Any code a device reports can be mapped, so a mouse with 34 buttons maps all 34, as the maintainer asked.
- **`button-CODE = VALUE` maps one code.** The value is one of five kinds:
  - **A number from 1 to 11** makes the code that pointer button, as ctlseqs numbers buttons. A program that tracks the pointer receives it as that button (below). Otherwise vtium does what that button's `pointer-N` key says.
  - **An action** that vtium runs, tracked or not. It is an action of D3's table other than `rescue`, or one of the pointer's own actions, `select`, `extend` and `menu`. Each action does what it does when its chord is pressed. The VT actions act only from a head that is not isolated, and the focus actions only from a roaming device (ADR-1401 D5).
  - **`key COMBINATION`,** written as a chord of `[bindings]` is written, such as `key Alt+Left`. The press enters the key order at step 2 as if a keyboard of the device's head had made it (D2).
  - **`text "STRING"`,** typed to the program as if the user had typed it, never bracketed as a paste. The string holds at most 256 bytes, and `\r`, `\n`, `\t`, `\e`, `\\` and `\"` stand for their characters.
  - **`none`.** vtium drops the code, and no program sees it.
- **The defaults.** `BTN_LEFT` is button 1, `BTN_MIDDLE` button 2 and `BTN_RIGHT` button 3. `BTN_SIDE`, `BTN_EXTRA`, `BTN_FORWARD` and `BTN_BACK` are buttons 8 to 11, the numbers X servers give them. Any other `BTN_` code is `none`. A `KEY_` code with no line goes on to the keyboard layout, as it does today, so a mouse's key still types its key.
- **`pointer-N = ACTION` says what button N does** while no program tracks the pointer, or while Shift overrides tracking. The defaults: `pointer-1 = select`, `pointer-2 = paste` and `pointer-3 = paste`, as the maintainer decided for the right button (`considered`). Buttons 4 to 7 are the wheel's (D12), and buttons 8 to 11 do nothing until a map gives them an action. The `menu` action opens a pointer menu, which a later decision designs, and no default binds it.
- **With Ctrl, buttons 1 and 3 keep ADR-1002's actions.** Ctrl with button 1 on a link copies its address, and Ctrl with button 3 on a command's output selects and copies the output. Elsewhere, Ctrl changes nothing.
- **What a program that tracks the pointer receives.** While tracking mode 9, 1000, 1002 or 1003 is on, vtium reports each button whose value is a number. Mode 9 carries presses of buttons 1 to 3, and the other modes carry buttons 1 to 11 in every encoding vtium supports, as ctlseqs defines them. A button that the program's mode cannot carry is reported as nothing, and vtium does not act on it either. Shift overrides tracking as it does today: with Shift held, the button does what its `pointer-N` key says, unless the program asked with XTSHIFTESCAPE to receive Shift (ADR-1000, `input.xtshiftescape`, `input.shift-override`). A button whose value is an action, a key, text or `none` behaves the same whether a program tracks the pointer or not.
- **A button past 11 never reaches a program as a button.** ctlseqs leaves the codes past 11 ambiguous. Such a button maps to an action, a key or text.
- **The default works with two buttons.** Button 1 selects and button 3 pastes, so a two-button mouse, or a clickpad pressed with one or two fingers (D13), selects and pastes. The middle button still pastes for those who have one, and the `paste` action pastes from the keyboard. In a program that has not turned on bracketed paste, a stray right click pastes, and a pasted newline runs a command.

### D12: the wheel

- **One notch is one step.** A device that reports `REL_WHEEL_HI_RES` is read on that axis alone, at 120 units a notch, and vtium ignores its plain `REL_WHEEL`, which the kernel sends beside it. The horizontal wheel and a tilting wheel follow the same rule with `REL_HWHEEL` and `REL_HWHEEL_HI_RES`. A touchpad's two-finger scroll gives steps too (D13). vtium handles every notch, so a fast turn that the kernel reports as one event of three notches scrolls three times as far as one notch.
- **What a vertical notch does,** in this order:
  1. While a program tracks the pointer, and Shift is not overriding, vtium reports button 4 or 5 once for each notch.
  2. Otherwise, with Ctrl held, it zooms, as `wheel-with-ctrl` says (`zoom` by default).
  3. Otherwise, on the alternate screen with mode 1007 set, it sends `wheel-lines` cursor-up or cursor-down keys for each notch, as ctlseqs describes alternate scroll.
  4. Otherwise it scrolls vtium's view of the scrollback by `wheel-lines` lines, 3 by default, or by a page with Alt held, as `wheel-with-alt` says (`page` by default). Shift held while a program tracks the pointer lands here, so Shift with the wheel always scrolls the scrollback.
- **What a horizontal notch does.** While a program tracks the pointer, vtium reports button 6 or 7. Otherwise `wheel-left` and `wheel-right` say what it does, and each takes the values a button takes, `none` by default.
- **The direction.** `natural-scrolling = on` in a map reverses both wheels for that device: the scroll, the cursor keys and the reports. Ctrl's zoom keeps the wheel's own direction, as today.
- **Part of a notch.** A high-resolution wheel or a touchpad reports parts of a notch, which vtium adds up. With smooth scrolling on (`smooth-scroll`), vtium's view slides by the part. Reports and cursor keys go out only for whole notches, because ctlseqs has no part of a button press.
- **The keys** `wheel-lines`, `wheel-with-ctrl`, `wheel-with-alt`, `wheel-left`, `wheel-right` and `natural-scrolling` are map keys. They take their defaults from the top level, as D10 says.

### D13: touchpads

The console has no desktop whose settings panel owns a touchpad. vtium therefore owns the touchpad's settings itself, for each device, in its map.

- **For now a touchpad stays basic.** vtium-platform reads the touchpad's contacts: each finger's place in the kernel's multitouch slots, the finger count tools `BTN_TOOL_FINGER` to `BTN_TOOL_QUINTTAP`, and whether the pad is a clickpad (`INPUT_PROP_BUTTONPAD`). From them it gives three things: the pointer's motion, the click, and two-finger scroll. The maintainer chose to keep touchpads at that until the gesture work starts (`considered`).
- **Who recognizes gestures is not decided.** Taps, swipes, pinches and holds need a recognizer, and so does palm detection by the contact's shape (D14). The recognizer can be libinput, vtium's own code in Rust reading evdev, or another way. The choice is made when that work starts, and the Alternatives give the evidence for each. Whatever recognizes gestures may then take over two-finger scroll as well.
- **The triggers.** The map names every trigger now, so a vtium.conf that maps one stays valid when the recognizer arrives. Until then, `scroll-2` is the only trigger that acts. vtium accepts a line that maps any other trigger and does nothing with it, and `vtium check-config` notes that the line has no effect yet.
  - `tap-1`, `tap-2` and `tap-3`: a quick touch and lift with one, two or three fingers. A tap followed at once by a touch that moves drags with the tapped button held.
  - `scroll-2`: two fingers that move together. It scrolls as the wheel does, vertically and horizontally, with parts of a notch (D12).
  - `swipe-3-left`, `swipe-3-right`, `swipe-3-up`, `swipe-3-down`, and the same four with 4: three or four fingers that move together in one direction.
  - `pinch-in` and `pinch-out`: two or more fingers that move together or apart.
  - `hold-1` to `hold-4`: fingers that rest without moving for a moment.
- **`gesture-TRIGGER = VALUE` maps a trigger.** It takes the values a button takes (D11). `gesture-scroll-2 = wheel` is the default, and it scrolls as D12 says. Once the recognizer arrives, the taps default to `gesture-tap-1 = 1`, `gesture-tap-2 = 3` and `gesture-tap-3 = 2`. Every other trigger is `none` by default, because a swipe or a pinch made by accident should do nothing.
- **No program receives a gesture.** No terminal protocol reports one. A trigger mapped to a button number is reported as that button, and one mapped to a key or text reaches the program as that key or text.
- **The settings vtium owns, for each touchpad:**
  - `tap`, on by default, turns the tap triggers on or off once the recognizer arrives.
  - `click` says what pressing a clickpad down does: `fingers`, the default, makes one finger button 1, two fingers button 3 and three fingers button 2. `areas` makes the pad's lower right corner button 3 and its lower middle button 2.
  - `natural-scrolling` reverses `scroll-2`, as it reverses a wheel (D12).
  - `typing-pause` and `pairs-with` set D14's pause.
- **Touchscreens stay open.** A touchscreen moves the pointer to the finger, as today. Which touches click, select or scroll on a touchscreen, and its gestures, wait for a later decision.

### D14: typing pauses the touchpad, and palms

- **After a key press on a keyboard paired with a touchpad,** vtium ignores the touchpad's motion, taps and scrolling for `typing-pause` milliseconds after the last key, 300 by default. A press of a modifier key alone starts no pause, so Ctrl or Shift held with a tap or a click still works. A press on the clickpad's own button still clicks.
- **The pairing.** By default, a touchpad pairs with the keyboards the kernel reports on the same internal bus as the touchpad, such as a laptop's i8042 keyboard. So an external USB keyboard never pauses a laptop's touchpad. `pairs-with = MATCH` in the touchpad's map names the keyboards that pause it instead, written as a rule's MATCH, and `pairs-with = none` turns the pause off.
- **The pause needs no gesture recognizer.** It is a timer that a key press starts, so it is decided now, while the gesture recognizer waits (D13).
- **Palms and thumbs.** A touch the kernel marks as a palm, through `ABS_MT_TOOL_TYPE`, never moves the pointer or scrolls. Detecting a palm or a thumb from the contact's shape, its size and pressure through `ABS_MT_TOUCH_MAJOR` and `ABS_MT_PRESSURE`, waits with the gesture decision. It is the same kind of heuristic, and the same recognizer would own it.

### D15: hiding the pointer

- **`pointer-hide-timeout` and `pointer-hide-while-typing` become head keys.** A `[head NAME]` section may set them, and a head that does not takes the top level's values (ADR-1403 D5). The arrow belongs to a head, since vtium draws it on the head's displays, so each head hides its own arrow. The timeout counts the activity of the pointers that move on that head.
- **A device's map can keep a keyboard from hiding the pointer.** `hides-pointer = no` in a keyboard's map means its keys never hide the arrow, as for a barcode scanner or a keypad. The default is `yes`.
- **`pointer-hide-while-typing` is on by default,** as the maintainer decided (`considered`). The arrow leaves the text as soon as the user types into a program, and it comes back when the pointer moves. A key vtium takes for itself, such as a scroll key, never hides the arrow.

> Note 2026-12-16: a `[display-group NAME]` section takes these two keys since this date, because vtium.conf names a head's section that way by ADR-1520's dictionary (ADR-1520 D8).

### D16: input methods

An input method turns several keys into text that the keyboard cannot type directly, as for Chinese, Japanese or Korean (ADR-1000, `input.ime`).

- **Where it sits.** A method, while one is active, receives every key after the VT actions and the rescue and before vtium's other bindings (D2), with its press and its release. A key the method takes reaches no binding and no program, and its release follows it there, as ADR-1005 D7 has a key vtium takes. A key the method passes on continues down the key order.
- **The preedit.** The text being composed is drawn by vtium as an overlay at the cursor, underlined, with the method's cursor inside it. vtium never writes the preedit into the grid, so the program never sees it and the screen's contents never change for it. A preedit longer than the rest of the row wraps onto the rows below, over their text, and those rows are drawn again when it ends.
- **The candidates.** On the console no desktop draws the method's list of candidates, so vtium draws it in a box beside the cursor. The method gives the list, and vtium only draws it.
- **The commit.** Committed text goes to the pty as text, as typed characters are. It is never wrapped as a bracketed paste, and it is never encoded as key events, under any kitty flags.
- **A binding that takes a key while the method composes** cancels the composition first, so the preedit never outlives the key that moved away from it.
- **Not decided here: which framework.** Four ways are open. vtium can give methods a plugin interface of its own. It can talk to IBus or Fcitx 5 over D-Bus. It can build methods in. Or a person can run a method inside the session, such as uim-fep, which needs nothing from vtium and works today. A method belongs to the person who logged in, with their dictionary and their settings, while vtium's processes run under vtium's own accounts (ADR-1400). So the choice depends on which process acts for the session's user, and a later decision makes it.

### D17: Braille displays

A blind user reads the console on a Braille display, a row of pins that BRLTTY drives (ADR-1000, `input.braille`). BRLTTY reads the Linux console's text from the kernel, and vtium draws its text itself through KMS, so BRLTTY cannot read vtium's text that way. This is the reading of this record's agent, not a measured result.

- **vtium sends the shown console's text and cursor through BrlAPI,** BRLTTY's interface for programs, over its local socket. It sends the active head's shown console, the one the roaming keyboards type into.
- **Keys from the Braille display come back through BrlAPI** and enter the key order at step 2 as a keyboard of the active head (D2).
- **Not decided here:** whether vtium links libbrlapi through a thin binding or speaks its protocol in Rust, and speech output beyond Braille.

## What this record changes in ADR-1005, ADR-1401 and ADR-1400

- **ADR-1005 D10** puts the key bindings at vtium.conf's top level, one `key-` line each, with each chord written `<Mod>...key`. D3 moves them into `[bindings]` and writes each chord as names joined by `+`. D7 removes the top-level lines, their command-line options and the old `grab-` names, which ADR-1005's note of 2026-11-07 kept readable.
- **ADR-1005 D10** keeps the VT keys and the rescue key fixed, with no vtium.conf key. D3, D5 and D6 make them actions whose fixed chords no line removes. A line adds chords to them, or shares theirs with another action.
- **ADR-1005 D10** gives a chord that two bindings name to the first in the key order, and reports the second as a problem. D4 runs every action of a shared chord and reports the chord as a note.
- **ADR-1005 D10** leaves a vtium-config field that records a pressed key to a later decision. D3 records the maintainer's choice not to build one.
- **ADR-1005 D7's key order** gains steps 1, 2 and 3 of D2, and its head chords, paste and grabs become one step.
- **ADR-1401 D3, "Who switches VTs",** names `Ctrl-Alt-F<n>` and `XF86Switch_VT_<n>` as the VT keys. D6 makes them the fixed chords of `vt-1` to `vt-12`, beside the default chords Alt+F1 to F12 and the defaults of `vt-previous` and `vt-next`. Which keyboards may switch VTs does not change.
- **ADR-1401 D9, layer 3,** makes the shown VT's own `Ctrl-Alt-F<n>` the rescue key. D6 makes it the fixed chord of the `rescue` action, to which a line can add chords. The policy and `isolated` still decide when the rescue acts, and the keyboards the rules ignore are watched for every chord of the VT actions and the rescue.
- **ADR-1401 D16** keeps `Ctrl-Alt-F<n>` acting during a hand-over. D6 keeps every chord that holds Ctrl and Alt acting then, and lets the Alt chords reach the graphical program.
- **ADR-1400's note of 2026-11-07** says that vtium still reads `grab-suspend` as `key-suspend`. D7 removes both names, and `suspend` is an action of `[bindings]`.

ADR-1005 carries a dated note under D10 that says so. ADR-1400's note, ADR-1401 D3, D9 and D16 and ADR-1403 D4 and D5 each get a dated note that names this record when the record is accepted.

## Gap-check

This section reads vtium's code at `67d785d7f` against the record, statement by statement. It reads the rows for D3 to D8 again at `ccb29fd55`, and those for D3, D5, D6 and D7 at `231f606eb`. Building waits for a later release.

| Statement | What the code does | Gap |
|---|---|---|
| D1, stage 1: vtium reads evdev | vtium-platform reads every event node itself (`crates/vtium-platform/src/input.rs`) | none |
| D1, stage 2 and D10: the device's map | no `[map]` section, no map keys; the platform turns a pointer's codes into three buttons (`Pointer::button`) | the whole stage |
| D1, stage 3: layout and compose | one keymap and compose table, a state for each keyboard (`Keyboard`) | a compose result that is only a string is dropped as cancelled (`Keyboard::process`); libxkbcommon's `xkb_compose_state_get_utf8` gives the string |
| D1, stage 4: the head | the rules place each device (ADR-1401) | none |
| D1, stage 5 and D16: the input method | none; ADR-1000's `input.ime` is planned | the whole stage, and the framework's decision |
| D2: the key order | VT keys, power keys, link hints, chords, paste, grabs, DECARM, encoder (`App::key`) | steps 1, 2 and 3; the head chords, paste and grabs as one step; the report of a map line that binds a key of a VT action or the rescue |
| D3: the `[bindings]` section | none; the bindings are 22 top-level keys of the key table (`crates/vtium-settings/src/keys.rs`, `KEY_PASTE` to `KEY_FOCUS_PREVIOUS`) | the section, its place in the file, the report of a second section and of an action named twice |
| D3: the action table | 22 actions in the binary's `ORDER` (`crates/vtium/src/grab.rs`); `Grab`, `HeadChord` and `PowerKey` name them | `reset-input`, `vt-1` to `vt-12`, `vt-previous`, `vt-next` and `rescue`; the run order of D3's table |
| D3: the chord syntax and its lookups | a chord is `<Mod>...key`, and a list is separated by commas; `parse` looks the key up with `xkb::keysym_from_name` and reports a name in the wrong case (`crates/vtium/src/grab.rs`) | the `+` form, and a report that lists the action's built-in chords; the lookup itself stays |
| D3: naming keys with `xkbcli interactive-evdev` | the example vtium.conf carries each `key-` line with the key table's description (`crates/vtium/install/vtium.conf.example`) | a `[bindings]` section in the example, with the comment that names the tool, and the comment above the maps that names `evtest` |
| D3: maps name the actions of `[bindings]` | none | the map's action values read from the action table |
| D4: a shared chord runs every action | the configuration's reading gives a chord to the first key in the key order and reports each other key that binds it as a problem (`Config::resolve_bindings`, `Problem::BoundTwice`); the binding table returns one action for a chord (`Bindings::action`); a test holds that the defaults share no chord (`crates/vtium/src/grab.rs`) | every action of a shared chord runs, in the run order; the report becomes a note, in `vtium check-config` and in vtium-config beside each action; the test allows the defaults that `reset` and `reset-input`, and `rescue` and its `vt-N`, share |
| D4: a binding takes its key | as decided (`App::key`) | none |
| D5: the fallback | a bad top-level line is dropped alone, so its key keeps its default (ADR-1403 D3); a VT chord in a key binding is reported and dropped (`Problem::SwitchesVt`) | the same rule for each line of `[bindings]` and of a map; the report that names the right case of a keysym name and lists the built-in chords the action keeps |
| D6: the VT actions and the rescue as bindings | the VT keys are a fixed match (`switch_target` in `crates/vtium-platform/src/vt/kernel.rs`), called by the kernel VT, the broker's VT, the test VT and the seat; the rescue is the shown VT's own key | the VT actions and the rescue matched from their fixed chords and from the chords their `[bindings]` lines set; `vtium check-config`'s list of their effective chords as "fixed + yours", and the same list in vtium-config |
| D6: Alt+F1 to F12, Alt with Left and Right, on by default | only Ctrl+Alt+F1 to F12 and XF86Switch_VT switch (`switch_target`) | the Alt chords in the built-in defaults, the hand-over rule |
| D6: the watch of ignored keyboards | it keeps only the fixed VT keys of a watched keyboard (`Input::device_events`) | the chords that `[bindings]` sets for the VT actions and the rescue |
| D7: the top-level `key-` lines | they are the bindings: 22 rows of the key table, `KEY_PASTE` to `KEY_FOCUS_PREVIOUS`, each with its `--key-` option (`crates/vtium-settings/src/keys.rs`); the example vtium.conf, `docs/config.md` and `docs/keys.md` name them; `docs/vt-review.md` passes `--key-reboot` and the other machine keys on the command line | the rows and their options removed, and an old line reported as an unknown key; the example, `docs/config.md` and `docs/keys.md` rewritten for `[bindings]`; the VT review sets those chords in a `[bindings]` section |
| D7: the old `grab-` names | four are read as the `key-` lines they became (`RENAMED` in `crates/vtium-settings/src/keys.rs`); `docs/config.md` and `docs/keys.md` describe them | `RENAMED` removed, and the pages' paragraphs on the old names |
| D8: vtium-bindings owns the bindings | the code sits in the binary (`grab.rs`, `head/chord.rs`, `power.rs`, `config/mod.rs`, `config/value.rs`), in vtium-settings (`keys.rs`, `conf.rs`), in vtium-platform (`switch_target`) and in vtium-config's Settings view (`crates/vtium-config-tab-settings/src/value.rs`) | the crate; moving into it the chord type, `parse`, `matches`, `written` and `pressed`, the action table from `ORDER` with the defaults and descriptions of the 22 `KEY_` rows, the fallback and reports from `resolve_bindings`, and the VT match from `switch_target`; a table of the kernel's evdev names; vtium-settings, vtium-platform and the binary linking it; `docs/config.md` generated from its table; vtium-config's Settings view, `get` and `set` reaching `[bindings]` |
| D9: the resets | as tabulated (`soft_reset`, `hard_reset`, `Head::session_ended`); `key-reset` resets the shown console as RIS does (`Grab::Reset`) | `reset-input`, its default Ctrl+Shift+Delete, and its place before `reset` in the run order |
| D10: identifying a device by a press | vtium-config's identify by a key press is held for later (ADR-1401 D12) | a button press |
| D11: any code can be mapped | `BTN_SIDE` and every code past `BTN_MIDDLE` are dropped (`Pointer::button`); `Button` has three values | buttons 4 to 11 in the platform and the binary, the five value kinds, `pointer-N`, and each code's name checked in the kernel's table |
| D11: reports of buttons 1 to 11 | vtium-term reports buttons 1 to 3 and the wheel's 4 and 5 (`MouseButton`) | buttons 6 to 11 in the encoder, with mode 9's limit |
| D11: the right button | untracked, it clears the selection (`Head::select_button`) | its default, `paste` |
| D11: Ctrl with buttons 1 and 3 | as decided (`Head::select_button`) | none |
| D11: Shift override and XTSHIFTESCAPE | as decided (`Head::pointer_event`) | none |
| D12: high-resolution and horizontal wheels | only `REL_WHEEL` is read (`Pointer::rel`) | `REL_WHEEL_HI_RES`, `REL_HWHEEL`, `REL_HWHEEL_HI_RES` |
| D12: every notch counts | an event does one thing whatever its step count: three lines, one zoom or one report (`wheel`, `WHEEL_LINES`) | a count of notches; `wheel-lines` and the other wheel keys |
| D12: Alt with the wheel pages | Alt changes nothing | `wheel-with-alt` |
| D12: natural scrolling for each device | one top-level switch for every device (`NATURAL_SCROLLING`) | the key in a map |
| D13: the pointer, the click and two-finger scroll | a touch moves the pointer, and a tap clicks nothing; two or three fingers resting on the pad hold the middle button, so the start of a two-finger scroll pastes when the fingers lift (`Pointer::button`) | two-finger scroll, `click`, and the removal of the finger-count middle button |
| D13: the gesture triggers | none | the trigger names and `tap` in the map, and `check-config`'s note on a line that has no effect yet; the recognizer waits for its own decision |
| D13: touchscreens | a touch puts the pointer under the finger and presses no button (`Pointer::button` on `BTN_TOUCH`) | open, by decision |
| D14: typing pauses the touchpad | none | the pause, the pairing, `typing-pause`, `pairs-with`, palms through `ABS_MT_TOOL_TYPE` |
| D15: hiding by head | one seat-wide timer hides the arrow on every head (`POINTER_HIDE`, `App::pointer_to`); both keys are top-level | head keys, a timer for each head, `hides-pointer` |
| D15: hide while typing by default | off (`POINTER_HIDE_WHILE_TYPING`) | its default, on |
| D17: Braille | none; ADR-1000's `input.braille` is planned | the whole of D17 |

## Consequences

### Positive

- Every kind of input has a stated place, so a new device or an input method joins the pipeline at a known stage, owned by a known crate.
- One section of vtium.conf lists every key vtium takes, and each line there has the same shape.
- A missing, refused or broken vtium.conf never costs a person the VT keys, the rescue or any other action's default.
- One crate reads and matches the bindings, so the console, `vtium check-config` and vtium-config agree on every chord.
- Every name in a binding or a map line is one that `xkbcli interactive-evdev` or `evtest` prints. vtium checks each name by looking it up, so `vtium check-config` reports a mistyped name with its line.
- A broken or half-edited `[bindings]` heals itself, because each line vtium cannot read leaves its action on the built-in chords.
- A person can add chords to the VT actions and the rescue, or share them, where ADR-1005 D10 kept them fixed. The Ctrl+Alt chords stay, so no edit loses the way off a console.
- A mouse with any number of buttons, a trackball, a macro pad and a touchpad each get their own behaviour on one machine. Their maps live in the file that places them on a head.
- A laptop's touchpad scrolls with two fingers and pauses while its owner types, with no desktop.
- A two-button mouse or a clickpad alone selects and pastes.
- A vtium.conf that maps a gesture today keeps its meaning when the recognizer arrives.
- One chord, Ctrl+Shift+Delete, undoes any stuck keyboard or mouse mode, and an operator can narrow it to the input modes alone.
- Programs that read the wheel's tilt or the side buttons receive them, as ctlseqs defines them.
- A person moving from the Linux console keeps its VT keys.
- No map and no input method can take the chords of the VT actions and the rescue.

### Negative

- vtium.conf grows by two section kinds and their keys, and vtium-config's Flow view and Settings view grow with them.
- A vtium.conf that sets top-level `key-` lines or the old `grab-` names loses those bindings, and its owner moves them into `[bindings]` by hand. A chord copied from such a line must also be rewritten from `<Ctrl><Shift>Delete` to `Ctrl+Shift+Delete`.
- vtium's command line can no longer set a binding.
- A person types every chord by its key names, and finds an unfamiliar name with another tool.
- The workspace gains a crate, and vtium-settings' build gains xkbcommon. The crate carries its own copy of the kernel's names of input codes, which grows when the kernel adds codes.
- vtium owns the heuristics of two-finger scroll and the typing pause. A wrong threshold shows on real hardware only, so tier 3 cannot prove it, and the VT review must.
- A laptop's touchpad has no tap-to-click until the gesture recognizer is chosen, and a line that maps a gesture does nothing until then.
- A touchpad gesture that a person makes by accident can act, once a recognizer exists and a map binds it.
- A stray right click pastes, in a program that does not track the mouse.
- Alt+F1 to F12 and Alt with Left and Right stop reaching programs by default. A shell's or an editor's Alt+Left and Alt+Right word motions need `vt-previous` and `vt-next` emptied.
- By default Ctrl+Shift+Delete also clears the screen and the scrollback, because the full reset shares the chord.
- A chord bound twice by mistake runs both actions, where it used to be reported as a problem.
- No file can take the fixed Ctrl+Alt chords from a keyboard whose VT keys count. A program that needs them runs on an isolated head (ADR-1401 D5).
- The line of a VT action or the rescue does not list every chord that runs it, because the fixed chords act beside it. The table, the example's comment and `vtium check-config` show them.
- The pointer's hide becomes a timer for each head, where it was one for the seat.

### Neutral

- The section above lists what this record changes in ADR-1005 and ADR-1401.
- ADR-1403's D4 and D5 gain the `[bindings]` and `[map]` sections and two head keys, and D5 the rule that a bad line of either section drops only that line. D5's rule that the command line wins does not reach the bindings, which have no command-line options.
- `reset` keeps its meaning and its default chord.
- ADR-1000 gains rows for buttons 6 to 11 in mouse reports, for the horizontal wheel, and for the alternate scroll of mode 1007 under several notches.
- The input method and Braille rows of ADR-1000 stay planned, now with a place in the pipeline.

## Alternatives Considered

- **Bind a key by pressing it in vtium-config.** Rejected by the maintainer: "I don't want to get into 'press keys to bind' because that's complicated" (`considered`). The field would have to read keys that the terminal's own encoding hides, such as Ctrl+Shift with a letter. The operator types the names instead, and `xkbcli interactive-evdev` shows them.
- **Keep the bindings as top-level `key-` lines,** as ADR-1005 D10 decided. Not taken: the maintainer asked for every key definition in one section (`considered`).
- **Name the section `[keys]`.** Not taken: in vtium.conf every setting's name is a key, so the name would mean two things. ADR-1005 already calls each line a key binding.
- **Keep reading the top-level `key-` lines for a while, as a migration.** Declined by the maintainer: "we don't need to offer any kind of migration code" (`considered`). vtium has few users yet, and two places for one binding would need a rule for which one wins.
- **Keep the `<Ctrl><Shift>Delete` form of a chord.** Not taken: once every name is a lookup, the brackets say nothing that a name's place does not, and in xkb's own files angle brackets name key codes. Reading both forms would give one chord two spellings.
- **Keep the VT keys and the rescue key fixed,** as ADR-1005 D10 did. Not taken: the maintainer asked that they be declared as every other action is, and that they may be rebound or shared (`considered`). Their Ctrl+Alt chords stay fixed, and a line adds chords beside them.
- **Let a line replace the chords of a VT action or the rescue.** Declined by the maintainer, who decided that their chords add to the built-in ones (`considered`). A replaced set could leave a keyboard with no way off a console.
- **Make every VT chord fixed, the Alt chords included.** Not taken: the maintainer decided that each Alt binding can be turned off (`considered`), and shells use Alt with Left and Right to move by word.
- **Write the lines of the VT actions and the rescue with `+=`,** so that the line itself says that its chords add to the fixed ones. An earlier draft of this record proposed it, and the maintainer replaced it with plain `=` on every line, the fixed chords shown in the table, the example's comment and `vtium check-config` (`considered`).
- **A switch, `vt-keys-alt`, that turns the Alt chords on or off together.** Not taken, as the steering session's call: the Alt chords are default chords of their actions, so a line drops each one.
- **Show a button's code in vtium-config.** Not taken, as the steering session's call: `evtest` prints each code with the kernel's name, which is the name a map line takes.
- **Keep a good chord from a line that holds a bad one.** Not taken: a line read in part would bind keys its writer did not list whole, and the built-in chords are a known state.
- **Own the bindings in vtium-settings.** Not taken: vtium-platform matches the VT actions and the rescue, and it would have to link vtium-settings with its constants from vtium-font and vtium-term.
- **Own the bindings in vtium-platform.** Not taken: vtium-settings must read `[bindings]` to check a file, and it would have to link the platform's devices and VTs.
- **Leave the binding code where it is.** Not taken: the maintainer asked for one system, and the same chords are read in the binary and matched again in vtium-platform.
- **Choose the gesture recognizer now.** Not taken: the maintainer chose to keep touchpads basic and decide when the gesture work starts (`considered`). Two options are on the table, and the choice can also fall elsewhere.
- **Link libinput for touchpads, or for every pointer device.** Open until the gesture work starts. libinput brings years of tested heuristics and quirks for many models, palm detection among them. It is C, reached through a thin binding. libinput 1.32 also brings libevdev, mtdev, libwacom and lua into vtium's build and its sandbox, and a second layer that classifies devices beside vtium's own.
- **Recognize gestures in Rust from evdev's multitouch data.** Open until the gesture work starts. vtium already reads every other event from evdev, and the two console terminals surveyed do the same. vtium would then own each heuristic and tune it on real hardware, without libinput's quirks for each model.
- **Let a binding pass its key on when its action does not apply.** Rejected by the maintainer (`considered`). It lets one key do two jobs, and makes whether a key reaches a program depend on state the user cannot see. The one terminal surveyed that offers it has a report of a leaked keystroke.
- **Give a chord to one binding alone, and report a second binding as an error,** as ADR-1005 D10 did. Not taken: the maintainer asked that a chord run everything bound to it (`considered`).
- **A second, lighter chord that clears only the input modes.** Rejected by the maintainer: "Reset key is enough" (`considered`). The input reset shares the reset chord instead, so the way out stays one chord.
- **Name typing the `reset` command as the way out of stuck modes.** Not taken: the maintainer found typing a word the wrong remedy when vtium's other ways off a console are chords. Under kitty flag 8, Enter no longer sends a plain byte, so the command cannot always be typed.
- **Leave Alt+F1 to F12 and Alt with Left and Right to programs by default.** Not taken: the maintainer chose to match the Linux console (`considered`). Each binding can be turned off.
- **Make the right button extend the selection.** Not taken: the maintainer chose paste (`considered`). Extend is harmless, but then pasting needs the middle button or Shift+Insert.
- **Let a program ask, by an escape sequence, for a key that vtium binds.** Rejected: program output would change which keys lead off a console, and no specification defines such a request.
- **Attach a map to a rule, as `input MATCH -> HEAD map=NAME`.** Not taken: it would put two decisions on one line, where the device goes and what it does. A device that roams would also need its map on a rule that names no head.
- **A map for each head instead of each device.** Not taken: two mice on one head, such as a trackball and a gaming mouse, need different maps, and the maintainer asked for devices.
- **One global button swap and natural scrolling, as the console terminals surveyed offer.** Not taken: it cannot map a side button or a 34-button mouse, as the maintainer asked.
- **Report buttons past 11 with the codes ctlseqs leaves ambiguous.** Rejected: a program could not tell such a button from a button with a modifier.
- **Report gestures to programs through a private sequence of vtium's own.** Rejected: no specification defines one, and no program would read it.
- **Clear a program's kitty flags when the shell gets the terminal back.** Rejected by ADR-1005, and the maintainer kept that answer (`considered`).
- **Leave input methods to programs that run inside the session, such as uim-fep.** Not taken as the whole answer: it works today and keeps working, but vtium then has no part in where the preedit and the candidates are drawn. It stays open as one of D16's ways.
