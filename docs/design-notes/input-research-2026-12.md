# Input in four terminals: research for vtium's input record

This note is research, not a decision. It gathers what four terminals do with keys, buttons, the wheel and touch, and it serves ADR-1408, which decides vtium's input pipeline and each device's map. Four scouts read the terminals on 2026-12-10, and the steering session keeps their reports. This note keeps the findings that bear on vtium's decisions, with the scouts' citations.

The four are Ghostty and kitty, which run on a desktop, and kmscon and mlterm's framebuffer build, which run on the Linux console as vtium does. The scouts read Ghostty, kmscon and mlterm in their source. kitty's source is GPL-3.0, and vtium's contributors never read it (CONTRIBUTING.md, "Write from specs and permissive sources"). So the kitty scout read only kitty's published documentation and the text of its issues.

Each section ends with the scout's own word on how sure it is. The claim ledger at the end lists each claim ADR-1408 relies on, with its source and whether anyone checked it again.

## Ghostty

The scout read Ghostty's main branch at commit 90c60853de95, which is newer than release 1.4.0. Paths are under `https://github.com/ghostty-org/ghostty/blob/90c60853de95/`.

- **The pipeline.** GTK resolves the layout, the keysym, dead keys and compose (`src/apprt/gtk/class/surface.zig`, `keyEvent`, near line 1304). Every press and release goes first to the input method, through `gtk.IMMulticontext.filterKeypress` (near lines 1364 to 1397). Then `Surface.keyCallback` applies `key-remap` and looks for a binding (`src/Surface.zig`, `maybeHandleBinding`, lines 2830 and 3024). A key with no binding goes to the encoder.
- **Who owns a key.** Bindings come first, before the encoder, on a press and on a repeat. The release of a key whose press a binding took is swallowed (`src/Surface.zig`, lines 3030 to 3045). A binding consumes its key by default. The prefix `unconsumed:` acts and sends the key as well. The prefix `performable:` acts only when the action can run, and otherwise treats the key as unbound (`Config.zig`, lines 6779 to 6793). The default copy and paste keys are performable. No sequence lets a program claim a bound key, and the kitty protocol's flag 8, report all keys, does not bypass the bindings. A discussion reports that `performable:` can leak a keystroke to the program (discussion 14932).
- **Protocol state.** The encoder prefers the kitty protocol when any flag is set, then win32-input mode, then the legacy encoding, which includes modifyOtherKeys level 2 (`key_encode.zig`). The kitty flags are a stack of eight for each screen (`src/terminal/kitty/key.zig`, lines 9 to 60). RIS resets the modes, modifyOtherKeys and the main screen's kitty stack (`Terminal.zig`, `fullReset`, line 5961). DECSTR resets the cursor and keypad modes, KAM and modifyOtherKeys, and leaves the kitty stack (`softReset`, line 6011). A switch to the alternate screen keeps each screen's stack (`switchScreen`, line 5773). A program's exit resets nothing (`src/Surface.zig`, line 1297).
- **The mouse.** Ghostty supports tracking modes 9, 1000, 1002 and 1003, and the encodings X10, 1005, 1006, 1015 and 1016 (`src/terminal/mouse.zig`). `mouse-shift-capture` decides whether Shift reaches a tracking program, and XTSHIFTESCAPE overrides it unless the setting is `always` or `never` (`Surface.mouseShiftCapture`, line 3941). Mode 1007 is on by default, so on the alternate screen with no tracking the wheel sends cursor keys (near line 3756). `mouse-scroll-multiplier` takes separate values for precise and for notched wheels. `mouse-hide-while-typing` is off by default.
- **Paste.** A paste replaces NUL, BS, ENQ, EOT, ESC, DEL and the terminal's control bytes such as ^C and ^Z with spaces (`src/input/paste.zig`). Text that an input method or an on-screen keyboard sends outside a key event takes the paste path.
- **Input methods.** GTK4's `IMMulticontext` reaches IBus, Fcitx and Wayland's text-input protocol, and Ghostty calls no IBus or Fcitx interface itself. The preedit text lives in the renderer's state and never in the grid (`src/Surface.zig`, `preeditCallback`, line 2707). The renderer draws it as an overlay at the cursor, clipped to the row and underlined (`renderer/generic.zig`, near line 2696, `addPreeditCell` near line 3632). Text committed during a key press belongs to that key event, and text committed outside one goes to the program as text (`imCommit`, near line 3394). While the method composes, the kitty encoder sends only plain modifier keys. A binding that consumes a key resets the method's context.
- **Accessibility.** On macOS the surface is a VoiceOver text area. On Linux, a change merged on 2026-11-30 exposes the text to Orca through `GtkAccessibleText` (`src/apprt/gtk/class/surface_a11y.zig`). The scout found no Braille support.
- **Open work.** Bindings with Ctrl and Shift fail on non-Latin layouts and reach the program as `CSI u` (issue 15110). A discussion reports a stale composing state after the input method module changes (discussion 15051). Korean composition hides the text after the cursor (discussion 15258).

The scout rates the pipeline, key ownership, protocol state, paste, input methods and accessibility high, the mouse high to medium, and the open work medium. It did not run Ghostty.

## kitty, from its documentation

The scout read kitty's documentation at `https://sw.kovidgoyal.net/kitty/`: the keyboard protocol, mapping, configuration, actions, FAQ, clipboard, the miscellaneous protocols, the glossary and the changelog. It read no kitty source.

- **The pipeline.** kitty bundles a modified GLFW, which on Linux uses libxkbcommon for compose, dead keys and layout changes (changelog 0.6.0 and 0.9.0). Shortcuts match ordinary map entries first, then their shifted and US-layout fallbacks, and raw native-code maps last (mapping page). A key that matches nothing goes to the program (FAQ). The documentation does not say how the input method, compose and shortcuts are ordered.
- **Who owns a key.** kitty owns any key bound to an action: the FAQ says that a key `kitten show-key` cannot see is bound to an action. An empty map unmaps a key, `clear_all_shortcuts` removes every default, and `discard_event` drops a key. Modal mappings can pass unknown keys on with `--on-unknown passthrough`. A program can affect a binding by one route, which needs the user's help. A mapping with `--when-focus-on var:NAME` acts only when the program has set that variable with OSC 1337 `SetUserVar`. So the user's configuration reacts to the program. A program cannot claim a key through the protocol, and flag 8 does not capture Ctrl+Shift+V (discussion 10103).
- **Protocol state.** The keyboard protocol page defines the five flags, the push, pop and set forms and the query. The main and alternate screens "must maintain" separate stacks. The scout found no statement on what RIS does to the flags. A program that dies with flags pushed leaves them in force, and the documented cure is the Ctrl+Shift+Delete reset (issues 7603 and 10298).
- **The mouse.** `mouse_map` binds a button, an event and a mode, where grabbed means the program asked for the mouse. While the mouse is grabbed, the defaults select and paste with Shift held. `wheel_scroll_multiplier`, `wheel_scroll_min_lines` and `touch_scroll_multiplier` scale scrolling, and wheel maps fire once a step. On the alternate screen with no tracking, the wheel sends arrow keys (issue 10264). The scout did not establish what the right button does by default.
- **Paste and clipboard.** `paste_actions` can quote URLs, replace dangerous control codes, replace newlines and confirm large pastes. `clipboard_control` lets programs write the clipboard and asks before they read it.
- **Input methods.** On X11, IBus works only with `GLFW_IM_MODULE=ibus`, which is off by default because of latency and lost keystrokes (glossary; changelog 0.12.1). On Wayland the text-input protocol is on by default, and the documentation calls it "often buggy". kitty draws the preedit underlined.
- **Accessibility.** None: a discussion says that "kitty contains no code to integrate with screen readers" (discussion 9202). A proposal for an accessibility protocol was closed (issue 10874).
- **Open work.** An open request proposes smooth scrolling and detailed mouse events with pixel deltas, phases and timestamps (issue 10936).

The scout rates key ownership, protocol state, paste and accessibility high, and the pipeline, the mouse, input methods and open work medium.

## kmscon

The scout read kmscon's main branch at commit 5ad443871991, and its release 10.1.3 of 2026-12-02. Paths are under `https://github.com/kmscon/kmscon/blob/5ad443871991d08fd3570fd19ed5c16293c43ca4/`. On main, the terminal emulation that libtsm held has moved into kmscon as a Rust module, `src/tsm/`.

- **The pipeline.** kmscon reads evdev itself and does not use libinput (`src/input/input.c`, lines 56 to 75 and 300 to 370). It takes no exclusive grab of a device. It builds one xkbcommon keymap and one state for every keyboard, and compose comes from the locale or a compose file (`input_uxkb.c`, lines 79 to 206). Releases are not dispatched, and a timer makes the key repeat (lines 375 to 422 and 540 to 541). Hooks run in the order they registered, and the first that marks the event handled wins (`shl/hook.h`, line 126). The order is the VT switch, then the seat's grabs, then the terminal's grabs, then the encoder. The encoder encodes only a key's first keysym.
- **Who owns a key.** Release 10.1.3 has `--grab-*` options. Main replaces them with a `[keys]` table in `kmscon.toml`, where an empty value disables a key (`src/config/grab.rs`). A grab matches the modifiers exactly and exactly one keysym (`src/config/grab.rs`, lines 45 to 47), which fixed a grab of Shift+Up that swallowed Ctrl+Shift+Up. The VT switch keys are built in: Ctrl+Alt+F1 to F12 and XF86Switch_VT (`uterm/vt_real.c`, lines 491 to 516). A compatibility mode with the kernel console adds Alt+F1 to F12, and Alt or Logo with Left and Right. A user of a compositor reported that the Logo binding took Super with an arrow away from it, and a later change made the keys selectable. No key passes through, and a program cannot claim a shortcut.
- **Protocol state.** kmscon has no modifyOtherKeys and no kitty protocol, and it parses XTMODKEYS only to ignore it (`src/tsm/vt/csi.rs`, line 101). DECSTR and RIS reset the keyboard modes, the mouse state and bracketed paste (`src/tsm/vt/core.rs`, lines 194 to 215). Coming back to its VT rebuilds the xkb state and keeps the locked modifiers and the layout (`input_uxkb.c`, lines 556 to 578).
- **The mouse.** The mouse is on by default, through relative, absolute and touchpad devices, and the pointer hides after 20 s (`input_pointer.c`, lines 9 to 18). It offers natural scrolling and swapped buttons. Without tracking, a left drag selects and a double click selects a word (`terminal.c`, lines 966 to 1078). The middle button pastes, the wheel scrolls three lines, and Ctrl with the wheel zooms. With tracking, events go to the program, and Shift does not override (lines 1039 to 1042). It supports modes 9, 1000, 1002, 1003, 1006 and 1016. Tap-to-click is an open request (issue 193).
- **Paste.** One selection buffer for each terminal, filled when a selection ends, and pasted with the middle button. kmscon supports bracketed paste, and it has no OSC 52 and no keyboard copy or paste by default.
- **Input methods.** None. The request has been open since 2013 (issue 74). Users run uim-fep, an input method that runs as a program inside the terminal, to type Chinese. A compose sequence whose result is a string with no single keysym is treated as cancelled (`input_uxkb.c`, lines 487 to 497; issue 284).
- **Seats and monitors.** One process serves one seat, from udev's `ID_SEAT`. kmscon acts only while its VT is active, and the pointer is clamped to the smallest screen, because kmscon mirrors its displays.
- **Open work.** Users ask for the kitty protocol (issue 461), Braille through BRLTTY (issue 587) and tap-to-click (issue 193). Others ask for touch that follows the screen's rotation (issue 190), and for custom escape strings for keys (issue 174).

The scout rates the pipeline to paste high from the source, input methods medium to high, and seats and the open work medium, because it hit a rate limit.

## mlterm

The scout read mlterm's master branch at commit 665fe06bd3d6 of 2026-12-05, mostly its framebuffer build, which runs on the Linux console. Paths are under `https://github.com/arakiken/mlterm/blob/665fe06bd3d602816dda32986f40c9d0b4015e6e/`.

- **The pipeline.** The framebuffer build reads `/dev/input/eventN` directly and takes no grab (`uitoolkit/fb/ui_display_linux.c`, near lines 340 to 365). It translates key codes through the kernel console's keymap, read once at start with `KDGKBENT` and `KDGKBDIACR` (lines 62 to 230), and reports presses and repeats but no releases. The common key path runs in this order (`uitoolkit/ui_screen.c`, lines 2637 to 3020). First come the backend's string, BRLTTY's key echo, the input method's hotkey and the input method itself. Then come copy mode, shortcuts, modifyOtherKeys, special keys, Meta, and the write to the pty.
- **Who owns a key.** `~/.mlterm/key` maps a key, or a mouse button, to a feature, a string, a protocol command or a menu. `UNUSED` disables a mapping (`ui_shortcut.c`, line 309). The input method comes before the shortcuts, and the shortcuts come before the program (`uitoolkit/ui_screen.c`, lines 2699 to 2750). The scout found no pass-through.
- **Protocol state.** mlterm supports modifyCursorKeys, modifyFunctionKeys and modifyOtherKeys, and no kitty protocol. Its RIS replays the DEC modes and a soft reset, and neither resets the modify settings (`vtemu/vt_parser.c`, lines 4472 to 4550). Meta sends the eighth bit by default.
- **The mouse.** mlterm supports modes 1000, 1002, 1003, 1004, 1005, 1006, 1015 and 1016, and keeps 1007 always set. Shift or Ctrl bypasses tracking. The framebuffer build draws its own pointer and turns touches into clicks. Mouse buttons can be bound in the key file. A report says mouse reports leak after Emacs exits over ssh (issue 188).
- **Paste.** Bracketed paste wraps every paste. OSC 52 is off by default and writes only.
- **Input methods.** `--im=NAME` loads a plugin, `libim-NAME`, through a small interface with an ABI check (`uitoolkit/ui_im.c`, lines 41 to 190). The plugin's `key_event` returns 0 when it consumed the key. Keys reach the plugin before the shortcuts. The preedit is drawn over the cursor's spot as an overlay, never written into the cells, and it wraps across rows (`uitoolkit/ui_screen.c`, lines 5826 to 6010). mlterm draws the candidate list and the status itself, and on the framebuffer it paints them into the frame (`ui_im_candidate_screen.c`). On the framebuffer, its IBus plugin asks IBus to let mlterm draw the lookup table (`inputmethod/ibus/im_ibus.c`, lines 891 to 907). The plugin writes committed text to the pty in the terminal's encoding. Plugins on the framebuffer include kbd, a layout remapper with no daemon, skk, a built-in Japanese method with its own dictionaries, and uim, IBus and Fcitx. A program can save, set and restore the input method's open state with Tera Term's sequences.
- **Accessibility.** With `--enable-brlapi`, mlterm sends its text to a Braille display through BrlAPI, BRLTTY's interface, and echoes keys to speech. This works on the framebuffer too (`uitoolkit/ui_brltty.c`, lines 51 to 260).
- **Open work.** The framebuffer's keyboard detection by device name is fragile (issue 154), and Alt with Backspace sends no ESC (issue 190).

The scout rates the framebuffer pipeline, key ownership, protocol state, the mouse and the input method core high, and the rest medium or low.

## By topic

| Topic | Ghostty | kitty (documented) | kmscon | mlterm (framebuffer) |
|---|---|---|---|---|
| Reads keys from | GTK | GLFW with xkbcommon | evdev with xkbcommon | evdev with the kernel keymap |
| Order | input method, bindings, encoder | bindings, encoder; input method order not documented | VT keys, seat grabs, terminal grabs, encoder | input method, shortcuts, encoder |
| A binding can pass its key on | yes: `unconsumed:`, `performable:` | in modal maps: `--on-unknown passthrough` | no | no |
| A program can claim a bound key | no | no; the user's map can react to a variable the program sets | no | no |
| kitty flags after RIS | main screen's stack reset | not documented | no protocol | no protocol |
| kitty flags after DECSTR | kept | not documented | no protocol | no protocol |
| kitty flags after a crash | kept | kept; a reset key is the cure | no protocol | no protocol |
| Shift overrides tracking | yes, configurable | yes, by the mouse map | no | Shift or Ctrl |
| Wheel on the alternate screen, no tracking | cursor keys (1007 on) | arrow keys | scrollback | cursor keys (1007 always on) |
| Extra mouse buttons | not covered | `mouse_map` | no | bindable in the key file |
| Touchpad taps and gestures | from the desktop | from the desktop | no tap-to-click | touch becomes clicks |
| Pointer hides | while typing, off by default | not covered | after 20 s | not covered |
| Input methods | GTK, preedit as an overlay | GLFW, off on X11 | none; uim-fep in the pty | plugins; preedit overlay; own candidate list |
| Screen readers and Braille | Orca on Linux, merged 2026-11-30 | none | requested | BrlAPI |

## What the research means for vtium

Three findings shape ADR-1408 most.

- **No terminal lets a program take a key the terminal keeps.** The only cooperative route is kitty's: the user's own configuration reacts to a variable that the program sets. So vtium can keep its bindings in the configuration alone, and a program never moves them.
- **The two console terminals read evdev themselves.** Neither uses libinput, and kmscon's users ask for tap-to-click. On the desktop, the compositor's libinput gives taps, gestures and palm rejection, and the console has no compositor. So on the console, vtium itself owns what a desktop's touchpad settings own.
- **An input method sits before the shortcuts, and its preedit is an overlay.** Ghostty and mlterm both give every key to the input method first, and both draw the preedit at the cursor without writing it into the grid. On the console, mlterm draws the candidate list itself, because no desktop draws it.

## The claim ledger

Each row is a claim ADR-1408 relies on. "From the scout report, not re-checked" means that this note copies the scout's reading and nobody has read the source again. The steering session runs a separate check of those rows. "Checked" rows were read again for this note, in vtium's tree at `67d785d7f` or in the document named.

| # | Claim | Source | Status |
|---|---|---|---|
| 1 | No surveyed terminal lets a program claim a key the terminal binds. | Ghostty `src/Surface.zig` 3024 to 3090; kitty FAQ and discussion 10103; kmscon `src/config/grab.rs`; mlterm `uitoolkit/ui_screen.c` 2699 to 2750 | from the scout reports, not re-checked |
| 2 | kitty's one cooperative route is `--when-focus-on var:NAME`, a variable the program sets with OSC 1337. | kitty mapping documentation | from the scout report, not re-checked |
| 3 | Ghostty's `performable:` acts only when the action can run, and a discussion reports a leaked keystroke. | Ghostty `Config.zig` 6779 to 6793; discussion 14932 | from the scout report, not re-checked |
| 4 | Ghostty and kitty leave a crashed program's kitty flags in force, and kitty documents a reset key as the cure. | Ghostty `src/Surface.zig` 1297; kitty issues 7603 and 10298 | from the scout reports, not re-checked |
| 5 | Ghostty and mlterm give every key to the input method before their bindings. | Ghostty `surface.zig` 1364 to 1397; mlterm `ui_screen.c` 2699 to 2750 | from the scout reports, not re-checked |
| 6 | Ghostty and mlterm draw the preedit as an overlay at the cursor and never write it into the grid. | Ghostty `renderer/generic.zig`; mlterm `ui_screen.c` 5826 to 6010 | from the scout reports, not re-checked |
| 7 | mlterm draws the candidate list itself on the framebuffer, and asks IBus to let it. | mlterm `ui_im_candidate_screen.c`; `im_ibus.c` 891 to 907 | from the scout report, not re-checked |
| 8 | While an input method composes, Ghostty's kitty encoder sends only plain modifier keys. | Ghostty `src/Surface.zig`, near 3463 | from the scout report, not re-checked |
| 9 | mlterm reaches a Braille display through BrlAPI, on the framebuffer too. | mlterm `uitoolkit/ui_brltty.c`; `doc/en/README.brltty` | from the scout report, not re-checked |
| 10 | kmscon and mlterm's framebuffer build read evdev directly and do not use libinput. | kmscon `src/input/input.c`; mlterm `ui_display_linux.c` | from the scout reports, not re-checked |
| 11 | kmscon has no tap-to-click, and users ask for it. | kmscon issue 193 | from the scout report, not re-checked |
| 12 | kmscon treats a compose result that is only a string as cancelled. | kmscon `input_uxkb.c` 487 to 497; issue 284 | from the scout report, not re-checked |
| 13 | vtium treats a compose result that is only a string as cancelled too. | vtium `crates/vtium-platform/src/input/keyboard.rs`, `Keyboard::process` | checked |
| 14 | kmscon's compatibility mode switches VTs with Alt+F1 to F12 and Alt with Left and Right, and its Logo binding took Super with an arrow from a compositor. | kmscon `uterm/vt_real.c` 491 to 516; its issue 634 | from the scout report, not re-checked |
| 15 | ctlseqs reports buttons 1 to 3, the wheel as 4 and 5 with 64 added, buttons 6 and 7 with 64 added, and buttons 8 to 11 with 128 added; past 11 the code is ambiguous, and X10 mode reports only buttons 1 to 3. | xterm's Control Sequences, "Mouse Tracking", read 2026-12-10 | checked |
| 16 | The kernel names mouse buttons `BTN_LEFT` to `BTN_TASK`, and the wheels `REL_WHEEL`, `REL_HWHEEL`, `REL_WHEEL_HI_RES` and `REL_HWHEEL_HI_RES`. | `include/uapi/linux/input-event-codes.h` | checked |
| 17 | A high-resolution wheel reports 120 units for one notch. | the kernel's `Documentation/input/event-codes.rst` | not re-checked |
| 18 | libinput 1.32 on Arch Linux depends on libevdev, mtdev, libwacom, lua and systemd's libraries. | `pacman -Qi libinput` on the maintainer's machine, 2026-12-10 | checked |
| 19 | vtium maps a two- or three-finger contact on a touchpad to a held middle button. | vtium `crates/vtium-platform/src/input/pointer.rs`, `Pointer::button` | checked |
| 20 | vtium's pointer hides on every head together, after `pointer-hide-timeout` with no pointer event. | vtium `crates/vtium/src/app/input.rs`, `App::pointer_to`; `crates/vtium-platform/src/input.rs`, `POINTER_HIDE` | checked |
| 21 | vtium starts each new session in a console from a hard reset, so the session's end clears its kitty flags and modifyOtherKeys. | vtium `crates/vtium/src/head/session.rs`, `Head::session_ended`; `crates/vtium-term/src/terminal.rs`, `soft_reset` and `hard_reset` | checked |
| 22 | The X server numbers the side, extra, forward and back buttons 8 to 11. | the X server's evdev and libinput drivers | not re-checked |
