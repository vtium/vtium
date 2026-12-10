---
contract: adr/v1
kind: decision
verb: add
capability: platform
extends:
  - ADR-1403
  - ADR-1005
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
status: proposed
date: 2026-12-10
deciders:
  - aaronsb
related:
  - ADR-1007
---

# ADR-1408: Input flows from each device through vtium's own bindings to the program's encoding, and each device's map says what its keys, buttons, wheel and gestures do

## Summary

- **Decided:** Input reaches a program through fixed stages, each owned by one crate (D1). vtium-platform reads each device's events and applies the device's map. Then xkbcommon gives the key's symbols and compose, and the head file's rules send the device to a head. Next come an input method when one is active, then vtium's own bindings, then vtium-term's encoding under the modes the program set, and the pty. The VT keys and the rescue key act before anything else can take them, and an input method sees every other key before vtium's bindings (D2). A binding always keeps its key, and no program can claim a key vtium binds. Several bindings can share one chord, and pressing it runs all of them (D3). The Linux console's other VT keys, Alt+F1 to F12 and Alt with Left or Right, switch VTs by default, and each can be turned off. kmscon's key names read as aliases (D4). ADR-1005's resets stay, and D5 tabulates them for every input mode. A crashed program's keyboard modes stay set until a reset, and Ctrl+Shift+Delete is the way out. By default that chord runs two bindings: `key-reset`, the full reset of the console, and a new `key-reset-input`, which resets only the keyboard and mouse modes. Each input device can have a map, a `[map NAME]` section of vtium.conf, which says what each code the device reports does (D6). A code can act as a pointer button that a program may track, run a vtium action, type a key or a string, or do nothing. The default map works fully with two buttons, because the right button pastes while no program tracks the mouse (D7). The wheel, its tilt and a touchpad's scroll belong to the same map (D8). For now a touchpad gives the pointer, its click and two-finger scroll, and vtium owns the touchpad settings a desktop would own (D9). Taps, swipes, pinches and holds are named triggers in the map, and they do nothing until a later decision chooses what recognizes them. Typing on a laptop's own keyboard pauses its touchpad for a short time, and palm detection by contact shape waits with the gesture decision (D10). The pointer hides by its head's settings, and by default it hides while the user types (D11). An input method's preedit is an overlay that vtium draws, and its committed text goes to the pty as text (D12). A Braille display connects through BrlAPI (D13).
- **Trades away:** vtium.conf gains a section kind, with keys for buttons, the wheel, gestures and touchpad settings, and vtium-config's Flow view gains a part to draw. vtium owns the two-finger scroll and the typing pause, heuristics that a desktop gets from its compositor. A laptop's touchpad has no tap-to-click until the gesture recognizer is chosen. A stray right click pastes, in a program that does not track the mouse. A binding never passes its key on, so a key bound to an action that has nothing to do is still taken. A mouse button past 11 can never reach a program as a button. Alt+F1 to F12 and Alt with Left or Right stop reaching programs, unless the user turns their bindings off. By default the way out of a crashed program's keyboard modes also runs the full reset, which clears the screen and the scrollback. A user who wants to keep them gives `key-reset` another chord. A chord bound twice by mistake runs both actions, and vtium-config shows it as a note, not an error. An input method sees keys before vtium's bindings, so a method that takes a binding's key hides it.
- **One-way?** No. Every new key has a default that keeps today's behaviour where today has one, so a vtium.conf written today still means what it says. The trigger names in a map do not depend on what recognizes the gestures, so the later choice of a recognizer changes no configuration line. The map's syntax is what people's files will hold once a release ships it, so it becomes expensive to change after that release.
- **Probes:**
  - *Not confident (who recognizes touchpad gestures):* vtium needs taps, two-finger scroll, swipes, pinches, typing pauses and palm detection from touchpads. There are three ways. vtium can link libinput, the library desktops use, through a thin C binding. It can recognize them in Rust from evdev's multitouch data, as it reads every other event now. Or it can keep touchpads as they are and decide later. For libinput: years of heuristics and per-model quirks. Against: libinput 1.32 also brings libevdev, mtdev, libwacom and lua into vtium's build and its sandbox, and its device handling overlaps what vtium already does. Lean: Rust, starting with taps, two-finger scroll and typing pauses, because the console terminals surveyed read evdev themselves and the map's trigger names leave libinput open later. Which do you want? (Answered 2026-12-10: decide later. Touchpads stay basic for now, with the pointer, the click and two-finger scroll. The map names the gesture triggers so that configuration files stay valid; see `considered`, D9 and D10.)
  - *Not confident (the right button):* with a left click and a right click as the default, the right button can extend the selection, paste, or do nothing. For paste: someone with two buttons or a touchpad then selects and pastes with the mouse alone. Against: a stray right click pastes, and in a program that has not turned on bracketed paste a pasted newline runs a command. Extend is harmless, but then pasting needs the middle button or Shift+Insert. Lean: paste. Which one? (Answered 2026-12-10: paste; see `considered` and D7.)
  - *Not confident (hiding the pointer while typing):* `pointer-hide-while-typing` is off today. Turned on by default, the arrow leaves the text as soon as you type into a program, and it comes back when the mouse moves. A key vtium takes for itself, such as a scroll key, leaves it shown. Lean: on by default. On or off? (Answered 2026-12-10: on; see `considered` and D11.)
  - *Confident (a crashed program's keyboard modes):* when a program inside a session crashes with the kitty keyboard flags or modifyOtherKeys set, vtium leaves them set. They clear at the session's end, at a reset, or with the reset key Ctrl+Shift+Delete, as ADR-1005 decided. vtium cannot tell a program that exited from one that was suspended, and a shell such as fish sets its own flags at each prompt. Lean: keep ADR-1005's answer. Keep it? (Answered 2026-12-10: keep it, with the reset key as the way out and no lighter chord. A later message lets `key-reset` and a new `key-reset-input` share Ctrl+Shift+Delete; see `considered`, D3 and D5.)
  - *Not confident (whether a binding can pass its key on):* a binding could act only when its action applies and otherwise hand the key to the program. Ctrl+Shift+C could copy when text is selected and reach the program when nothing is. For: one key serves both. Against: whether a key reaches the program then depends on state the user cannot see, and the one terminal surveyed that offers it has a report of a leaked keystroke. Lean: no, a binding always takes its key, and emptying a binding hands the key over. Do you want pass-on? (Answered 2026-12-10: no, a binding always keeps its key; see `considered` and D3.)
  - *Not confident (the Linux console's VT keys):* on the Linux console, Alt+F1 to F12 also switch VTs, and Alt with Left or Right goes to the previous or next VT. vtium could bind them the same way by default, with a vtium.conf key that hands them back to programs. Against: shells and editors use Alt with Left and Right to move by word. Lean: bind them by default, to match the Linux console. Yes or no? (Answered 2026-12-10: yes, by default, each binding able to be turned off; see `considered` and D4.)
- **Inversion:** One end is the desktop terminal's model, where the terminal owns input and a program gets what is left. The other is the Linux console's raw keyboard mode, where the program gets every event raw. vtium keeps the keys and buttons that lead out of a program or act on the console, as bindings the user edits. It gives the program every other event, in the encoding the program asked for. For devices, it sits between one global setting for every mouse and a desktop's settings panel. vtium puts each device's behaviour in the same file and the same flow that already place the device on a head.

## Context

Input in vtium crosses three crates and five decision records. vtium-platform reads the devices and the keyboard layout (ADR-1400, ADR-1401). The binary decides which head a device serves, which keys vtium takes and what the pointer does (ADR-1401, ADR-1005 D7). vtium-term encodes keys and mouse reports by the modes the program set (ADR-1000, ADR-1005). vtium.conf holds the configuration as one flow from the displays to the input devices (ADR-1403). No record names the whole path, so a new kind of input, such as an input method or a touchpad gesture, has no stated place in it.

The maintainer decided on 2026-12-10 how each pointer device behaves (`basis`). A device's buttons, wheel and gestures are configurable per device, as a part of the flow from the input device to the display. Any button a device reports can be mapped, and the default needs only a left and a right click. vtium owns the touchpad settings that a desktop would own on another system. This record places that map in the pipeline and in vtium.conf.

The research note `docs/design-notes/input-research-2026-12.md` surveys four terminals, two of them on the Linux console. The `basis` gives the findings this record rests on. The note's claim ledger marks which of them were checked again.

The maintainer answered the record's six probes on 2026-12-10, and in a later message let several bindings share one chord (`considered`). The decisions below carry those answers.

## Decision

### D1: the stages and who owns each

A key press and a pointer event each pass through these stages, in this order.

| Stage | What happens | Owner | Decided by |
|---|---|---|---|
| 1. The device | vtium reads the device's evdev events, which a head file's rules let it open | vtium-platform | ADR-1400, ADR-1401 D3 and D4 |
| 2. The device's map | a code the map binds becomes a pointer button, an action, a key, text or nothing; a touchpad's contacts become motion, a click and two-finger scroll, and later taps and gestures | vtium-platform recognizes, the binary acts | D6 to D10 |
| 3. Layout and compose | a key code becomes symbols and characters, through xkbcommon's keymap and compose table | vtium-platform | ADR-1005 D8 and D9 |
| 4. The head | the head file's rules send the device to a head, or let it roam to the active head | the binary | ADR-1401 D5 |
| 5. The input method | when one is active, it takes the keys it composes with and returns committed text | the binary, with the method | D12 |
| 6. vtium's bindings | the key order of D2 | the binary | D2, ADR-1005 D7 and D10 |
| 7. The encoding | a key or a pointer event becomes bytes under the modes the program set | vtium-term | ADR-1005, ADR-1000 |
| 8. The pty | the bytes reach the session | vtium-platform | ADR-1400 |

A pointer event takes the same path with its own stage 6: the pointer's place, the selection, the wheel and the buttons' actions. Its stage 7 is mouse reporting under the tracking modes the program set (D7, D8).

The encoding in stage 7 depends on the modes the program set. A key goes out in xterm's legacy encoding, or with modifyOtherKeys, or under the kitty keyboard protocol's flags. The cursor and keypad modes (DECCKM, DECKPAM and mode 66) and the Alt and Meta modes (1034, 1035 and 1036) shape it too, as ADR-1005 D6 decides. A pointer event goes out under tracking modes 9, 1000, 1002 and 1003, in the encoding that mode 1006, 1015 or 1016 chooses. Mode 1004 reports focus, and mode 2004 brackets a paste.

### D2: the key order

vtium handles each key press in this order. The first step that acts takes the key, and its repeats and release follow it, as ADR-1005 D7 decides. A chord that several bindings share runs every one of them, as D3 says.

| Step | What acts | Where it is set |
|---|---|---|
| 1 | a code the device's map binds (D6) | the device's `[map]` section |
| 2 | Ctrl+Alt+F1 to F12 and XF86Switch_VT_1 to 12 switch the VT from a head that is not isolated, the rescue key among them | fixed (ADR-1401 D3 and D9, ADR-1005 D10) |
| 3 | the Linux console's other VT keys (D4) | `vt-keys-alt`, `key-vt-previous`, `key-vt-next` |
| 4 | the input method, while one is active (D12) | the input method's own settings |
| 5 | the power keys | `key-reboot`, `key-power-off`, `key-suspend` |
| 6 | link hints, which take every key while they are on | `key-link-hints` (ADR-1002) |
| 7 | the head chords: the console keys and, from a roaming keyboard, the roaming keys | `key-console-*`, `key-focus-*` (ADR-1401 D5) |
| 8 | paste | `key-paste` |
| 9 | the grabs: scroll, prompt jumps, zoom, rotate, the input reset and the full reset, the scroll keys and prompt jumps on the main screen only | `key-*` (ADR-1005 D7 and D10), `key-reset-input` (D5) |
| 10 | DECARM drops a repeat while the program turned repeat off | the program's mode 8 |
| 11 | the encoder | vtium-term |

Steps 5 to 11 are today's order. The record adds steps 1, 3 and 4.

- **A map cannot take the fixed keys.** A keyboard's Ctrl and Alt keys, F1 to F12 and the XF86Switch_VT keys stay with stage 3. `vtium check-config` reports a map line that binds one of these codes, and vtium ignores that line. So no map can leave a person without a way off a console.
- **The input method comes after the VT keys.** A method that composes can never take the way to another VT or the rescue key. It comes before every binding, because a method that composes reads keys such as Space, Enter and the arrows that vtium's bindings might also name.
- **A key from a map's `key` value enters at step 2.** A mouse button bound to `key <Shift>Insert` therefore pastes through `key-paste`, as the same key on a keyboard does.

### D3: a binding takes its key, and a program never claims one

- **A binding takes its key whenever the key matches,** on the screens where the binding acts (ADR-1005 D7). It does not first ask whether its action has anything to do. A paste with nothing to paste, or a prompt jump with no marks, still takes the key. To hand a key to programs, the user empties its binding, or isolates the head (ADR-1401 D5). The maintainer decided that a binding never passes its key on (`considered`).
- **Several bindings can share one chord.** Pressing the chord runs every binding that names it and acts on the screen shown, as the maintainer asked: "pressing ctrl+shift+delete activates anything assigned to it". They run in the key order of D2, and within one step in the order the key table lists them. The program sees neither the chord's press nor its release. When none of the chord's bindings acts on the screen shown, the chord reaches the program. To split a shared chord, the user gives one binding another chord, and an empty value removes a binding.
- **A shared chord is a note, not an error.** The configuration's reading, which `vtium check-config` prints, names each chord that several bindings share as a note, so that a person sees it. vtium-config shows the same note beside each binding of the chord. This changes ADR-1005 D10, where vtium gave such a chord to the first binding in the key order and reported it as a problem.
- **No program can claim a key that vtium binds.** No escape sequence moves, disables or adds a binding. The bindings are vtium.conf's, and root owns that file (ADR-1403 D3). A program that needs a key vtium binds tells the user, who changes vtium.conf. The kitty keyboard protocol's flag 8 changes how vtium encodes the keys it sends, and never which keys it sends (ADR-1005 D7).
- **vtium sets nothing a binding could react to.** The bindings have no condition on a variable a program sets, because such a variable would let program output change which keys vtium keeps.

### D4: the Linux console's VT keys, and kmscon's key names

- **Alt+F1 to F12 and Alt with Left or Right switch the VT** when their bindings are set, as the Linux console's default keymap does. They take three new keys. `vt-keys-alt` is a switch that turns Alt+F1 to F12 on or off together, because each key goes to its own VT. `key-vt-previous` and `key-vt-next` take key combinations, as every `key-` binding does. The maintainer decided that the Linux console's keys act by default (`considered`). So `vt-keys-alt` is on by default, and `key-vt-previous` and `key-vt-next` default to `<Alt>Left` and `<Alt>Right`. `vt-keys-alt = off` hands Alt+F1 to F12 to programs, and an empty `key-vt-previous` or `key-vt-next` hands its key over.
- **A key switches only with no other modifier held,** so Shift+Alt+F1 still reaches the program.
- **They act from a head that is not isolated,** as Ctrl+Alt+F1 to F12 do (ADR-1401 D5).
- **During a hand-over of the display** to a graphical program (ADR-1401 D16), only Ctrl+Alt+F1 to F12 and XF86Switch_VT act, so the added keys reach the graphical program alone.
- **vtium does not bind Logo with Left or Right** to the VTs. Those keys sit beside the console chords, Ctrl+Logo with Left and Right.
- **kmscon's key names are aliases.** vtium reads each of kmscon's `grab-` keys as the `key-` binding that does the same thing, as it already reads `grab-paste` as `key-paste` (ADR-1005 D10). kmscon's lock key and its timeout join the table when the screen lock does.

### D5: what the program's input modes are, and what resets them

Each console of each head has its own terminal, so each console keeps its own modes. The kitty keyboard flags are also kept for each screen of a console, main and alternate (ADR-1005 D3).

| State | DECSTR | RIS | Switching to or from the alternate screen | A program inside the session ends | The session ends and the console starts again | `key-reset` | `key-reset-input` | vtium restarts and keeps the session |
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
- **The way out is the reset chord, Ctrl+Shift+Delete.** vtium already uses chords to leave a console, so the way out of stuck modes is a chord too. By default two bindings share it (D3):
  - `key-reset`, the full reset of ADR-1005 D10, returns every mode to its initial state as RIS does, and clears the screen and the scrollback. Its meaning does not change, so a vtium.conf that sets it keeps working.
  - `key-reset-input`, new in this record, returns every mode in the table above to its initial value, as its column shows. Among them are the kitty flags of both screens, modifyOtherKeys, mouse tracking and bracketed paste. It keeps the screen, the scrollback and every other mode.
- **With both bound to one chord,** `key-reset-input` runs first and then `key-reset`, because the key table lists the input reset first. So the chord resets the whole console. A user who wants to keep the screen gives `key-reset` another chord or empties it, and Ctrl+Shift+Delete then resets the input modes alone. Typing the `reset` command also works while Enter still sends a plain byte, but the chord is the way out that this record names.
- **The session's own end** restarts the console from a hard reset (ADR-1401 D1), so no mode outlives the session.
- **A restart of vtium that keeps the sessions** keeps every mode, as ADR-1400 decides for a restart.
- **A VT switch changes no mode.** It sends a release for every key the program saw pressed, as ADR-1005 D7 decides.

### D6: each device's map, in the configuration's flow

The maintainer decided that a device's behaviour is "a composable part of the display graph from input device to output device" (`basis`). In vtium.conf the flow already runs from the displays through the heads to the input devices (ADR-1403 D1). A device's map is a new part on the input side of that flow, between a device and its head.

- **A map is a `[map NAME]` section.** It comes after the `[head NAME]` sections and before `[rules]`. Its `match` lines name the devices it serves, each written as a rule's MATCH is written (ADR-1401 D4), so `match = serial:046d:c52b:7A1B2C3D` or `match = class:touchpad`. A section may have several `match` lines.
- **A device takes the first map whose `match` line matches it,** in the file's order, as the first line of `[labels]` that matches a device wins (ADR-1403 D4). A device that no map matches takes the top level's map keys, and a key the top level leaves unset takes its built-in default.
- **The top level's map keys are the defaults every map inherits,** as the top level's other keys are the defaults every head inherits (ADR-1403 D5). `natural-scrolling` is one of them already, so a vtium.conf that sets it keeps its meaning.
- **A map places nothing.** The rules still decide which head a device serves, and a device the rules ignore has no map. Several devices can share one map. The kernel splits some physical devices into several event nodes, such as a mouse with a keyboard interface. Such a device takes one map when the map matches by `path` or `serial`.
- **A map holds what a device does, never where it goes.** So vtium-config's Flow view draws a map as a box between an input and its terminal. A person composes a path from a display, a terminal, a map and an input.
- **A device is found by using it.** vtium-config identifies an input device by a key press or a button press on it, and offers the device's strongest match keys for a new map (ADR-1401 D12). The same step shows the code of each button pressed, so a person can name a button they cannot see in a manual.

A map for a mouse with side buttons, and one for a laptop's touchpad:

```ini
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
# Valid now, and acts once a recognizer is chosen (D9).
gesture-swipe-3-left = console-previous
gesture-swipe-3-right = console-next
```

### D7: buttons

- **A button is named by the code the device reports.** The kernel's names apply, such as `BTN_LEFT`, `BTN_SIDE` or `BTN_TASK`. So do the `KEY_` codes that many USB mice send for their extra buttons, such as `KEY_PROG1`. A code with no name is written as a number, such as `0x118`. Any code a device reports can be mapped, so a mouse with 34 buttons maps all 34, as the maintainer asked.
- **`button-CODE = VALUE` maps one code.** The value is one of five kinds:
  - **A number from 1 to 11** makes the code that pointer button, as ctlseqs numbers buttons. A program that tracks the pointer receives it as that button (below). Otherwise vtium does what that button's `pointer-N` key says.
  - **An action** that vtium runs, tracked or not: `select`, `extend`, `paste`, `menu`, `scroll-up`, `scroll-down`, `page-up`, `page-down`, `prompt-up`, `prompt-down`, `zoom-in`, `zoom-out`, `console-next`, `console-previous`, `focus-next`, `focus-previous`, `vt-next`, `vt-previous`, `link-hints` or `reset`. Each action does what the binding of the same name does. `focus-next` and `focus-previous` move the active head only from a roaming device, as their keys do. The VT actions act only from a head that is not isolated (ADR-1401 D5).
  - **`key COMBINATION`,** written as a `key-` binding writes one, such as `key <Alt>Left`. The press enters the key order at step 2 as if a keyboard of the device's head had made it (D2).
  - **`text "STRING"`,** typed to the program as if the user had typed it, never bracketed as a paste. The string holds at most 256 bytes, and `\r`, `\n`, `\t`, `\e`, `\\` and `\"` stand for their characters.
  - **`none`.** vtium drops the code, and no program sees it.
- **The defaults.** `BTN_LEFT` is button 1, `BTN_MIDDLE` button 2 and `BTN_RIGHT` button 3. `BTN_SIDE`, `BTN_EXTRA`, `BTN_FORWARD` and `BTN_BACK` are buttons 8 to 11, the numbers X servers give them. Any other `BTN_` code is `none`. A `KEY_` code with no line goes on to the keyboard layout, as it does today, so a mouse's key still types its key.
- **`pointer-N = ACTION` says what button N does** while no program tracks the pointer, or while Shift overrides tracking. The defaults: `pointer-1 = select`, `pointer-2 = paste` and `pointer-3 = paste`, as the maintainer decided for the right button (`considered`). Buttons 4 to 7 are the wheel's (D8), and buttons 8 to 11 do nothing until a map gives them an action. The `menu` action opens a pointer menu, which a later decision designs, and no default binds it.
- **With Ctrl, buttons 1 and 3 keep ADR-1002's actions.** Ctrl with button 1 on a link copies its address, and Ctrl with button 3 on a command's output selects and copies the output. Elsewhere, Ctrl changes nothing.
- **What a program that tracks the pointer receives.** While tracking mode 9, 1000, 1002 or 1003 is on, vtium reports each button whose value is a number. Mode 9 carries presses of buttons 1 to 3, and the other modes carry buttons 1 to 11 in every encoding vtium supports, as ctlseqs defines them. A button that the program's mode cannot carry is reported as nothing, and vtium does not act on it either. Shift overrides tracking as it does today: with Shift held, the button does what its `pointer-N` key says, unless the program asked with XTSHIFTESCAPE to receive Shift (ADR-1000, `input.xtshiftescape`, `input.shift-override`). A button whose value is an action, a key, text or `none` behaves the same whether a program tracks the pointer or not.
- **A button past 11 never reaches a program as a button.** ctlseqs leaves the codes past 11 ambiguous. Such a button maps to an action, a key or text.
- **The default works with two buttons.** Button 1 selects and button 3 pastes, so a two-button mouse, or a clickpad pressed with one or two fingers (D9), selects and pastes. The middle button still pastes for those who have one, and `key-paste` pastes from the keyboard. In a program that has not turned on bracketed paste, a stray right click pastes, and a pasted newline runs a command.

### D8: the wheel

- **One notch is one step.** A device that reports `REL_WHEEL_HI_RES` is read on that axis alone, at 120 units a notch, and vtium ignores its plain `REL_WHEEL`, which the kernel sends beside it. The horizontal wheel and a tilting wheel follow the same rule with `REL_HWHEEL` and `REL_HWHEEL_HI_RES`. A touchpad's two-finger scroll gives steps too (D9). vtium handles every notch, so a fast turn that the kernel reports as one event of three notches scrolls three times as far as one notch.
- **What a vertical notch does,** in this order:
  1. While a program tracks the pointer, and Shift is not overriding, vtium reports button 4 or 5 once for each notch.
  2. Otherwise, with Ctrl held, it zooms, as `wheel-with-ctrl` says (`zoom` by default).
  3. Otherwise, on the alternate screen with mode 1007 set, it sends `wheel-lines` cursor-up or cursor-down keys for each notch, as ctlseqs describes alternate scroll.
  4. Otherwise it scrolls vtium's view of the scrollback by `wheel-lines` lines, 3 by default, or by a page with Alt held, as `wheel-with-alt` says (`page` by default). Shift held while a program tracks the pointer lands here, so Shift with the wheel always scrolls the scrollback.
- **What a horizontal notch does.** While a program tracks the pointer, vtium reports button 6 or 7. Otherwise `wheel-left` and `wheel-right` say what it does, and each takes the values a button takes, `none` by default.
- **The direction.** `natural-scrolling = on` in a map reverses both wheels for that device: the scroll, the cursor keys and the reports. Ctrl's zoom keeps the wheel's own direction, as today.
- **Part of a notch.** A high-resolution wheel or a touchpad reports parts of a notch, which vtium adds up. With smooth scrolling on (`smooth-scroll`), vtium's view slides by the part. Reports and cursor keys go out only for whole notches, because ctlseqs has no part of a button press.
- **The keys** `wheel-lines`, `wheel-with-ctrl`, `wheel-with-alt`, `wheel-left`, `wheel-right` and `natural-scrolling` are map keys. They take their defaults from the top level, as D6 says.

### D9: touchpads

The console has no desktop whose settings panel owns a touchpad. vtium therefore owns the touchpad's settings itself, for each device, in its map.

- **For now a touchpad stays basic.** vtium-platform reads the touchpad's contacts: each finger's place in the kernel's multitouch slots, the finger count tools `BTN_TOOL_FINGER` to `BTN_TOOL_QUINTTAP`, and whether the pad is a clickpad (`INPUT_PROP_BUTTONPAD`). From them it gives three things: the pointer's motion, the click, and two-finger scroll. The maintainer chose to keep touchpads at that until the gesture work starts (`considered`).
- **Who recognizes gestures is not decided.** Taps, swipes, pinches and holds need a recognizer, and so does palm detection by the contact's shape (D10). The recognizer can be libinput, vtium's own code in Rust reading evdev, or another way. The choice is made when that work starts, and the Alternatives give the evidence for each. Whatever recognizes gestures may then take over two-finger scroll as well.
- **The triggers.** The map names every trigger now, so a vtium.conf that maps one stays valid when the recognizer arrives. Until then, `scroll-2` is the only trigger that acts. vtium accepts a line that maps any other trigger and does nothing with it, and `vtium check-config` notes that the line has no effect yet.
  - `tap-1`, `tap-2` and `tap-3`: a quick touch and lift with one, two or three fingers. A tap followed at once by a touch that moves drags with the tapped button held.
  - `scroll-2`: two fingers that move together. It scrolls as the wheel does, vertically and horizontally, with parts of a notch (D8).
  - `swipe-3-left`, `swipe-3-right`, `swipe-3-up`, `swipe-3-down`, and the same four with 4: three or four fingers that move together in one direction.
  - `pinch-in` and `pinch-out`: two or more fingers that move together or apart.
  - `hold-1` to `hold-4`: fingers that rest without moving for a moment.
- **`gesture-TRIGGER = VALUE` maps a trigger.** It takes the values a button takes (D7). `gesture-scroll-2 = wheel` is the default, and it scrolls as D8 says. Once the recognizer arrives, the taps default to `gesture-tap-1 = 1`, `gesture-tap-2 = 3` and `gesture-tap-3 = 2`. Every other trigger is `none` by default, because a swipe or a pinch made by accident should do nothing.
- **No program receives a gesture.** No terminal protocol reports one. A trigger mapped to a button number is reported as that button, and one mapped to a key or text reaches the program as that key or text.
- **The settings vtium owns, for each touchpad:**
  - `tap`, on by default, turns the tap triggers on or off once the recognizer arrives.
  - `click` says what pressing a clickpad down does: `fingers`, the default, makes one finger button 1, two fingers button 3 and three fingers button 2. `areas` makes the pad's lower right corner button 3 and its lower middle button 2.
  - `natural-scrolling` reverses `scroll-2`, as it reverses a wheel (D8).
  - `typing-pause` and `pairs-with` set D10's pause.
- **Touchscreens stay open.** A touchscreen moves the pointer to the finger, as today. Which touches click, select or scroll on a touchscreen, and its gestures, wait for a later decision.

### D10: typing pauses the touchpad, and palms

- **After a key press on a keyboard paired with a touchpad,** vtium ignores the touchpad's motion, taps and scrolling for `typing-pause` milliseconds after the last key, 300 by default. A press of a modifier key alone starts no pause, so Ctrl or Shift held with a tap or a click still works. A press on the clickpad's own button still clicks.
- **The pairing.** By default, a touchpad pairs with the keyboards the kernel reports on the same internal bus as the touchpad, such as a laptop's i8042 keyboard. So an external USB keyboard never pauses a laptop's touchpad. `pairs-with = MATCH` in the touchpad's map names the keyboards that pause it instead, written as a rule's MATCH, and `pairs-with = none` turns the pause off.
- **The pause needs no gesture recognizer.** It is a timer that a key press starts, so it is decided now, while the gesture recognizer waits (D9).
- **Palms and thumbs.** A touch the kernel marks as a palm, through `ABS_MT_TOOL_TYPE`, never moves the pointer or scrolls. Detecting a palm or a thumb from the contact's shape, its size and pressure through `ABS_MT_TOUCH_MAJOR` and `ABS_MT_PRESSURE`, waits with the gesture decision. It is the same kind of heuristic, and the same recognizer would own it.

### D11: hiding the pointer

- **`pointer-hide-timeout` and `pointer-hide-while-typing` become head keys.** A `[head NAME]` section may set them, and a head that does not takes the top level's values (ADR-1403 D5). The arrow belongs to a head, since vtium draws it on the head's displays, so each head hides its own arrow. The timeout counts the activity of the pointers that move on that head.
- **A device's map can keep a keyboard from hiding the pointer.** `hides-pointer = no` in a keyboard's map means its keys never hide the arrow, as for a barcode scanner or a keypad. The default is `yes`.
- **`pointer-hide-while-typing` is on by default,** as the maintainer decided (`considered`). The arrow leaves the text as soon as the user types into a program, and it comes back when the pointer moves. A key vtium takes for itself, such as a scroll key, never hides the arrow.

### D12: input methods

An input method turns several keys into text that the keyboard cannot type directly, as for Chinese, Japanese or Korean (ADR-1000, `input.ime`).

- **Where it sits.** A method, while one is active, receives every key after the VT keys and before vtium's bindings (D2), with its press and its release. A key the method takes reaches no binding and no program, and its release follows it there, as ADR-1005 D7 has a key vtium takes. A key the method passes on continues down the key order.
- **The preedit.** The text being composed is drawn by vtium as an overlay at the cursor, underlined, with the method's cursor inside it. vtium never writes the preedit into the grid, so the program never sees it and the screen's contents never change for it. A preedit longer than the rest of the row wraps onto the rows below, over their text, and those rows are drawn again when it ends.
- **The candidates.** On the console no desktop draws the method's list of candidates, so vtium draws it in a box beside the cursor. The method gives the list, and vtium only draws it.
- **The commit.** Committed text goes to the pty as text, as typed characters are. It is never wrapped as a bracketed paste, and it is never encoded as key events, under any kitty flags.
- **A binding that takes a key while the method composes** cancels the composition first, so the preedit never outlives the key that moved away from it.
- **Not decided here: which framework.** Four ways are open. vtium can give methods a plugin interface of its own. It can talk to IBus or Fcitx 5 over D-Bus. It can build methods in. Or a person can run a method inside the session, such as uim-fep, which needs nothing from vtium and works today. A method belongs to the person who logged in, with their dictionary and their settings, while vtium's processes run under vtium's own accounts (ADR-1400). So the choice depends on which process acts for the session's user, and a later decision makes it.

### D13: Braille displays

A blind user reads the console on a Braille display, a row of pins that BRLTTY drives (ADR-1000, `input.braille`). BRLTTY reads the Linux console's text from the kernel, and vtium draws its text itself through KMS, so BRLTTY cannot read vtium's text that way. This is the reading of this record's agent, not a measured result.

- **vtium sends the shown console's text and cursor through BrlAPI,** BRLTTY's interface for programs, over its local socket. It sends the active head's shown console, the one the roaming keyboards type into.
- **Keys from the Braille display come back through BrlAPI** and enter the key order at step 2 as a keyboard of the active head (D2).
- **Not decided here:** whether vtium links libbrlapi through a thin binding or speaks its protocol in Rust, and speech output beyond Braille.

## Gap-check

This section reads vtium's code at `67d785d7f` against the record, statement by statement. Building waits for a later release.

| Statement | What the code does | Gap |
|---|---|---|
| D1, stage 1: vtium reads evdev | vtium-platform reads every event node itself (`crates/vtium-platform/src/input.rs`) | none |
| D1, stage 2 and D6: the device's map | no `[map]` section, no map keys; the platform turns a pointer's codes into three buttons (`Pointer::button`) | the whole stage |
| D1, stage 3: layout and compose | one keymap and compose table, a state for each keyboard (`Keyboard`) | a compose result that is only a string is dropped as cancelled (`Keyboard::process`); libxkbcommon's `xkb_compose_state_get_utf8` gives the string |
| D1, stage 4: the head | the rules place each device (ADR-1401) | none |
| D1, stage 5 and D12: the input method | none; ADR-1000's `input.ime` is planned | the whole stage, and the framework's decision |
| D2: the key order | VT keys, power keys, link hints, chords, paste, grabs, DECARM, encoder (`App::key`) | steps 1, 3 and 4; `check-config`'s report of a map line that binds a fixed key |
| D3: a binding takes its key | as decided (`App::key`) | none |
| D3: a shared chord runs every binding | the configuration's reading gives a chord to the first key in the key order and reports each other key that binds it as a problem (`Config::resolve_bindings`, `Problem::BoundTwice`); the binding table returns one action for a chord (`Bindings::action`); a test holds that the defaults share no chord (`crates/vtium/src/grab.rs`) | every binding of a shared chord runs, in the key order; the report becomes a note, in `vtium check-config` and in vtium-config beside the binding; the test allows the default shared by `key-reset` and `key-reset-input` |
| D4: Alt+F1 to F12, Alt with Left and Right, on by default | only Ctrl+Alt+F1 to F12 and XF86Switch_VT switch (`grab::switches_vt`) | `vt-keys-alt`, `key-vt-previous` and `key-vt-next` with their defaults, the hand-over rule, the modifier rule |
| D4: kmscon's key names | four `grab-` names are read (`RENAMED` in `crates/vtium-settings/src/keys.rs`) | the other `grab-` aliases |
| D5: the resets | as tabulated (`soft_reset`, `hard_reset`, `Head::session_ended`); `key-reset` resets the shown console as RIS does (`Grab::Reset`) | `key-reset-input`, its default Ctrl+Shift+Delete, and its place before `key-reset` in the key table |
| D7: any code can be mapped | `BTN_SIDE` and every code past `BTN_MIDDLE` are dropped (`Pointer::button`); `Button` has three values | buttons 4 to 11 in the platform and the binary, the five value kinds, `pointer-N` |
| D7: reports of buttons 1 to 11 | vtium-term reports buttons 1 to 3 and the wheel's 4 and 5 (`MouseButton`) | buttons 6 to 11 in the encoder, with mode 9's limit |
| D7: the right button | untracked, it clears the selection (`Head::select_button`) | its default, `paste` |
| D7: Ctrl with buttons 1 and 3 | as decided (`Head::select_button`) | none |
| D7: Shift override and XTSHIFTESCAPE | as decided (`Head::pointer_event`) | none |
| D8: high-resolution and horizontal wheels | only `REL_WHEEL` is read (`Pointer::rel`) | `REL_WHEEL_HI_RES`, `REL_HWHEEL`, `REL_HWHEEL_HI_RES` |
| D8: every notch counts | an event does one thing whatever its step count: three lines, one zoom or one report (`wheel`, `WHEEL_LINES`) | a count of notches; `wheel-lines` and the other wheel keys |
| D8: Alt with the wheel pages | Alt changes nothing | `wheel-with-alt` |
| D8: natural scrolling for each device | one top-level switch for every device (`NATURAL_SCROLLING`) | the key in a map |
| D9: the pointer, the click and two-finger scroll | a touch moves the pointer, and a tap clicks nothing; two or three fingers resting on the pad hold the middle button, so the start of a two-finger scroll pastes when the fingers lift (`Pointer::button`) | two-finger scroll, `click`, and the removal of the finger-count middle button |
| D9: the gesture triggers | none | the trigger names and `tap` in the map, and `check-config`'s note on a line that has no effect yet; the recognizer waits for its own decision |
| D9: touchscreens | a touch puts the pointer under the finger and presses no button (`Pointer::button` on `BTN_TOUCH`) | open, by decision |
| D10: typing pauses the touchpad | none | the pause, the pairing, `typing-pause`, `pairs-with`, palms through `ABS_MT_TOOL_TYPE` |
| D11: hiding by head | one seat-wide timer hides the arrow on every head (`POINTER_HIDE`, `App::pointer_to`); both keys are top-level | head keys, a timer for each head, `hides-pointer` |
| D11: hide while typing by default | off (`POINTER_HIDE_WHILE_TYPING`) | its default, on |
| D6: identifying a device by a press | vtium-config's identify by a key press is held for later (ADR-1401 D12) | a button press, and the code of each button pressed |
| D13: Braille | none; ADR-1000's `input.braille` is planned | the whole of D13 |

## Consequences

### Positive

- Every kind of input has a stated place, so a new device or an input method joins the pipeline at a known stage, owned by a known crate.
- A mouse with any number of buttons, a trackball, a macro pad and a touchpad each get their own behaviour on one machine. Their maps live in the file that places them on a head.
- A laptop's touchpad scrolls with two fingers and pauses while its owner types, with no desktop.
- A two-button mouse or a clickpad alone selects and pastes.
- A vtium.conf that maps a gesture today keeps its meaning when the recognizer arrives.
- One chord, Ctrl+Shift+Delete, undoes any stuck keyboard or mouse mode, and a user can narrow it to the input modes alone.
- Programs that read the wheel's tilt or the side buttons receive them, as ctlseqs defines them.
- A person moving from the Linux console keeps its VT keys.
- The VT keys and the rescue key stay out of reach of every map and every input method.

### Negative

- vtium.conf grows by a section kind and its keys, and vtium-config's Flow view and Settings view grow with them.
- vtium owns the heuristics of two-finger scroll and the typing pause. A wrong threshold shows on real hardware only, so tier 3 cannot prove it, and the VT review must.
- A laptop's touchpad has no tap-to-click until the gesture recognizer is chosen, and a line that maps a gesture does nothing until then.
- A touchpad gesture that a person makes by accident can act, once a recognizer exists and a map binds it.
- A stray right click pastes, in a program that does not track the mouse.
- Alt+F1 to F12 and Alt with Left and Right stop reaching programs by default, so a shell's or an editor's Alt+Left and Alt+Right word motions need `key-vt-previous` and `key-vt-next` emptied.
- By default Ctrl+Shift+Delete also clears the screen and the scrollback, because the full reset shares the chord.
- A chord bound twice by mistake runs both actions, where it used to be reported as a problem.
- The pointer's hide becomes a timer for each head, where it was one for the seat.

### Neutral

- ADR-1403's D4 and D5 gain the `[map]` section and two head keys, and ADR-1005's D7 gains steps 1, 3 and 4. When this record is accepted, each of those passages gets a dated note that names this record.
- ADR-1005's D10 gives a chord that two bindings name to the first in the key order. D3 replaces that sentence: every binding of a shared chord runs. ADR-1005 carries a dated note under D10 that says so.
- `key-reset` keeps its meaning and its default, so a vtium.conf that sets it keeps working.
- ADR-1000 gains rows for buttons 6 to 11 in mouse reports, for the horizontal wheel, and for the alternate scroll of mode 1007 under several notches.
- The input method and Braille rows of ADR-1000 stay planned, now with a place in the pipeline.

## Alternatives Considered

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
- **Leave input methods to programs that run inside the session, such as uim-fep.** Not taken as the whole answer: it works today and keeps working, but vtium then has no part in where the preedit and the candidates are drawn. It stays open as one of D12's ways.
