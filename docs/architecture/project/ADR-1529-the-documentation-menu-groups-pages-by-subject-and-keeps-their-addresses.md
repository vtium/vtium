---
contract: adr/v1
kind: decision
verb: change
capability: process
basis:
  - operator: aaronsb
    level: guided
    said: "I think ghostty's documentation site has a reasonably useful top level structure, maybe we could incorporate some of that"
    via: "Documentation review, 2026-12-21. The maintainer listed the sections he finds useful, including Install, Configuration, Linux, Features, Terminal API (VT), and Help."
  - precedent: ADR-1502
  - precedent: ADR-1507
  - evidence: "The previous menu put configuring vtium under How-to guides, configuration keys under Reference, and display groups under Explanation."
agent:
  name: Codex
  model: GPT-6
considered:
  - operator: aaronsb
    said: "this makes more sense and I'd like to adopt it"
    via: Review of the desktop and mobile documentation menu, 2026-12-21
status: accepted
date: 2026-12-21
deciders:
  - aaronsb
related: []
---

# ADR-1529: The documentation menu groups pages by subject and keeps their addresses

## Summary

- **Decision.** Group the public menu by subject. Keep the four kinds of page from ADR-1502 D1 and the existing page addresses.
- **Trade-off.** Readers can find related instructions and reference material together. Readers looking for every tutorial in one place lose that tab.
- **Reversibility.** The menu can change without moving a file.
- **Probes.** Can a reader find a configuration key, recover a console, and look up a CSI sequence from the first screen? Do the same routes work in the mobile menu?
- **Inversion.** A page can teach one task while its menu entry sits beside the reference for that task.

## Context

A reader who wants to change a shortcut has to know whether to look under How-to guides or Reference. A reader with an unreadable console has to find the recovery guide among the setup instructions. The sequence reference already groups entries by the bytes that introduce them.

## Decision

### D1. Group related pages

Change the menu order in ADR-1502 D1 to About VTium, Install, Configuration, Linux, Features, Terminal API, Help, and For contributors. Each tab opens a page that readers can use immediately. Keep tutorials, instructions, reference pages, and explanations distinct within each subject. Keep the decision records under For contributors.

Install includes release notes and distinguishes package tests from installation. Configuration puts the editor, option reference, and keybindings together. Linux covers startup, displays, and sessions. Help opens on troubleshooting and offers recovery from an unreadable console.

### D2. Give terminal programs and Rust hosts separate routes

Terminal API covers the bytes a program exchanges with a terminal. Its overview links to the six families in the existing sequence reference. This changes the position of the index in ADR-1507 D1. The generated sequence pages stay outside the menu. For contributors keeps the Rust interfaces and their examples.

## Consequences

The menu changes the order of the previous and next links. Page addresses, heading anchors, and the publishing workflow stay the same. The original diagram in ADR-1502 records the earlier arrangement.

## Alternatives Considered

Keeping the seven tabs and adding more links to the home page would help readers who start there. A reader who arrives at a configuration option from a search would still have to switch tabs to find the editor.
