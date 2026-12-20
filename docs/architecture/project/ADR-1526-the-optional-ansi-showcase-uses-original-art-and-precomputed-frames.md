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
agent:
  name: Codex
  model: GPT-6
status: proposed
date: 2026-12-20
deciders:
  - aaronsb
related: []
---

# ADR-1526: The optional ANSI showcase uses original art and precomputed frames

## Summary

Offer an optional crystal animation and static ANSI pictures at 80×25 and 160×50. Keep the existing About command available without an animation or an added dependency.

## Context

A screenshot needs a complete frame. A demo can replay motion. A downloaded ANSI file may contain terminal commands, and a final screen can be blank after an animation clears it.

## Decision

### D1. Keep the files separate from the login path

The project supplies its own artwork for screenshots and the demo. A local tour can select a user's archive files by relative name. No archive artwork ships with the project. Generated scenes keep their source, license, and reproduction instructions.

### D2. Bake light before playback

Use the glass lettering of the About screen as the reference. Sample frames from Ray's rendered pendant loop for the refracted light. Encode the stills for the ANSI viewer. A separate player advances the project's own frames at a bounded rate. Neither the renderer nor an archive is a runtime dependency of the console.

### D3. Keep the entry point optional

The preview runs only when requested. Preserve the current plain help output, terminal checks, and the user's font and cursor. Static output remains useful on a narrow or noninteractive display. A general player for other people's animation commands would require a separate change to ADR-1010 D7.

## Gaps

The existing viewer displays the final grid of an input file. The About command has a separate small banner. Compare the optional preview on both grids before proposing any integration into the installed programs.

## Consequences

A player can show the effect on a machine without a GPU. Precomputed frames trade storage for predictable playback cost.
