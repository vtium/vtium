---
contract: adr/v1
kind: decision
verb: add
capability: process
basis:
  - operator: aaronsb
    level: guided
    said: "it would be sort of easter-egg ish."
    via: "Alpha 18 planning, 2026-12-20"
  - precedent: ADR-1010
  - operator: aaronsb
    level: directed
    said: "I also think we need a cool ansi graphic for ourselves, maybe we build a couple versions, one for 80x25, then up to a much more modern capable cell resolution."
    via: "the same discussion"
  - evidence: "The existing About banner handles narrow screens and noninteractive output. A recorded Ray pendant loop supplies 98 physically rendered poses including reflected light and dispersion."
  - evidence: On vtium, entering mode 1049 clears the alternate screen even when active. A paused output queue can block a frame while the raw input guard holds termination signals.
agent:
  name: Codex
  model: GPT-6
considered:
  - operator: aaronsb
    said: "we don't have to base it on the pendant scene specifically"
    via: Alpha 18 artwork, 2026-12-20
  - operator: aaronsb
    said: "we could have a wrapping set of langauges seperated by a classy looking character, and the text isn't fully contrasted, but sort of just a brighter or more saturated color foreground against a background."
    via: Alpha 18 artwork, 2026-12-20
  - operator: aaronsb
    said: "we might want to store this as a crate so it can be the newer 'vtium-config --help about' screen. we can build it independently as an exe (sort of like our boing demo)"
    via: Alpha 18 artwork, 2026-12-20
  - operator: aaronsb
    said: "this way we can use it to emit a proper .ans with sauce"
    via: Alpha 18 artwork, 2026-12-20
  - operator: aaronsb
    said: "cp437 is pretty limited, and so is sauce, so this is sort of a hybrid"
    via: Alpha 18 artwork, 2026-12-20
  - operator: aaronsb
    said: "I agree with your order. I like the spectrum animation and we can get that completed."
    via: Alpha 18 review, 2026-12-21
  - operator: aaronsb
    said: "I've gone through the ADRs and accept them"
    via: Maintainer review of the eight outstanding Alpha 18 proposals, 2026-12-21
status: accepted
date: 2026-12-20
deciders:
  - aaronsb
related: []
---

# ADR-1526: The optional ANSI showcase uses original art and precomputed frames

## Summary

Offer an optional crystal animation and static ANSI pictures at 80×25 and 160×50. Let the About command play Spectrum on a vtium console. Keep the static banner and plain text available.

## Context

A screenshot needs a complete frame. A demo can replay motion. A downloaded ANSI file may contain terminal commands, and a final screen can be blank after an animation clears it.

## Decision

### D1. Keep the files separate from the login path

The project supplies its own artwork for screenshots and the demo. A local tour can select a user's archive files by relative name. No archive artwork ships with the project. Generated scenes keep their source, license, and reproduction instructions.

### D2. Bake light before playback

Use the glass lettering of the About screen as the reference. Sample frames from Ray's rendered pendant loop for the refracted light. Encode the stills for the ANSI viewer. A separate player advances the project's own frames at a bounded rate. Neither the renderer nor an archive is a runtime dependency of the console.

### D3. Keep the entry point optional

The preview runs only when requested. Preserve the current plain help output, terminal checks, and the user's font and cursor. Static output remains useful on a narrow or noninteractive display. A general player for other people's animation commands would require a separate change to ADR-1010 D7.

### D4. Use the terminal to set the type

Keep the original Prism pictures and offer a separate VTium edition. A bright trace crosses a cushion-cut stone and the words, then fades like a phosphor. A second version turns the stone through one revolution. Place the name higher to leave room for a multilingual line below it. Use Unicode text in the terminal grid, with a diamond between phrases. Break lines between phrases and measure each line with the terminal engine. Keep two columns aligned on the same diamond as the pages change. On a large grid, DEC double-height pairs display the same five rows at twice the size. The footer uses italic and underlined text with a raised and lowered page count.

Use the console's `TERM_PROGRAM` marker to select live playback. The marker identifies the intended host and grants no privileges. A preview can draw the same byte stream through the terminal and CPU renderer in memory. This also shows how the font, script support and bidirectional layout affect the result.

### D5. Separate the picture from the player

The `vtium-spectrum` library returns a frame as bytes for a host to display. The executable handles timing and checks the terminal. The configuration command links the library directly. The console and login service need no player.

Live frames use UTF-8, true color and the console's Cullet Mono set with its installed fallback. The specimen tool draws them in memory and checks the caption glyphs and their placement. Preserve logical text order for scripts that read right to left. Play the same captured stream elsewhere for comparison.

For a classic ANSI file, choose captions CP437 can encode. Use the ANSI palette and a SAUCE character record with dimensions, font name and the length of the picture in bytes. The classic file works with the existing viewer.

For a native still, preserve the exact UTF-8 frame. Append the same kind of SAUCE record and a comment that names UTF-8, Cullet Mono, true color and DEC line sizes. SAUCE has no flag for this encoding. A reader that assumes CP437 will misread this hybrid. Offer the frame without metadata for direct display. The live player generates the stone and its reflections as it draws each frame. Only the original Prism edition needs the precomputed light from Ray.

### D6. Play one cycle before the About banner

Run Spectrum only on an explicit `vtium-config --help about` or `vtium-config help about` request. Keep the banner and version from ADR-1407 D7. Play only when the banner would draw, the existing terminal probe identifies vtium, the session sets `TERM_PROGRAM=vtium`, and `NO_COLOR` is absent. Use 160×50 when it fits and 80×25 on smaller screens that fit it.

Before entering the alternate screen, ask the native console which screen is active and whether the cursor is visible. Play only when the console confirms the main screen and reports cursor visibility. Leave a caller's alternate screen and saved cursor visibility alone. Bound the wait for replies and for room to write, so a paused reader cannot keep the terminal in raw mode.

Play the four pages once on the alternate screen. Stop on a key or when the grid no longer fits. Restore the terminal before printing the banner. Leave the active font alone. A user who wants plain text can pipe the output or set `NO_COLOR=1`. The Help tab stays static.

## Gaps

Before D6, the standalone player displayed Spectrum and the About command printed only the static banner. About now plays Spectrum on a suitable vtium console and keeps the same plain text when the output goes to a pipe.

## Consequences

A player can show the effect on a machine without a GPU. Precomputed frames trade storage for predictable playback cost.
