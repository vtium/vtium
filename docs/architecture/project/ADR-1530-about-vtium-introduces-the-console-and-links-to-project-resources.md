---
contract: adr/v1
kind: decision
verb: change
capability: process
basis:
  - operator: aaronsb
    level: guided
    said: "the about vtium should be more focused on just about, and offer links to the vtium resources (github, packages, etc) and the screenshots, why, in depth, suite etc can be moved off the about page"
    via: "Review of the public site, 2026-12-21"
  - precedent: ADR-1509
  - precedent: ADR-1529
  - evidence: "The landing page repeats installation, configuration, and recovery instructions already available from the tabs."
agent:
  name: Codex
  model: GPT-6
considered:
  - operator: aaronsb
    said: "could we capture it on padnoir instead?"
    via: The maintainer asks for a screenshot of the web demo greeting and shell prompt on the About page, 2026-12-21
  - operator: aaronsb
    said: "I've gone through the ADRs and accept them"
    via: Maintainer review of the eight outstanding Alpha 18 proposals, 2026-12-21
status: accepted
date: 2026-12-21
deciders:
  - aaronsb
related: []
---

# ADR-1530: About VTium introduces the console and links to project resources

## Summary

- **Decision.** Give About VTium a short introduction, a browser trial, and direct links to project resources.
- **Trade-off.** The gallery takes one more click.
- **Reversibility.** Moving menu entries leaves the addresses of their pages intact.
- **Probes.** Can a phone user try the console, find the source, and check which packages are available? Can a reader find the screenshots from Features?
- **Inversion.** A reader who already knows vtium can go straight to a task from any page.

## Context

ADR-1509 D8 gives the README and the website the same outline. The website now has subject tabs on every page. Repeating their contents on the first screen makes the project links hard to find.

[Ghostty Docs](https://ghostty.org/docs) puts installation near the introduction and keeps [About Ghostty](https://ghostty.org/docs/about) separate. [Alacritty](https://alacritty.org/) states its release status in About. The [W3C writing guidance](https://www.w3.org/WAI/tips/writing/) recommends link text that identifies the destination.

## Decision

### D1. Give About one page

Keep the eight tabs of ADR-1529 D1. About opens with a capture of the demo greeting and shell prompt on a Linux console. The page explains where vtium runs and what you can do there. It names the alpha release and links to the demo, installation guide, downloads, Arch packages, source repository, and Rust library. The docs own those links so the website build can use the page as written.

Install includes the demo guide and Where to find VTium. Features includes Screenshots, Why VTium, VTium in depth, and Concepts, including The suite. Existing bookmarks to the old home page sections lead to the corresponding guides.

This changes the website part of ADR-1509 D1, D8, and D9. The README keeps its current scope.

### D2. Keep the screenshot in link previews

Why VTium illustrates the console with the shell session from ADR-1502 D6. The social card uses that image and its text alternative. The gallery stays at its existing address.

## Consequences

The installation guide carries the warning about which consoles the Arch package takes over. The browser demo lets you try vtium without changing your login screen.

## Alternatives Considered

Shortening the article alone would leave a second list of topics beside it on a desktop. A single About page needs only the main menu.
