---
contract: adr/v1
kind: decision
verb: add
capability: process
basis:
  - operator: aaronsb
    level: guided
    said: "I'm considering making libvtium it's own repo as well, and we would take a pattern of using that as a submodule for vtium the kms/drm console system rather than integrated into it."
    via: "Alpha 18 planning, 2026-12-20"
  - precedent: ADR-1312
  - evidence: "At 69a718573 the default vtium-term runtime depends only on vtium-parse. The render manifest still depends on vtium-term. The terminal tests use other workspace crates and include the embedding guide."
agent:
  name: Codex
  model: GPT-6
status: proposed
date: 2026-12-20
deciders:
  - aaronsb
related: []
---

# ADR-1525: The Rust libraries share a workspace and external clients select a revision

## Summary

Keep the Rust crates in one workspace for Alpha 18. Test the public engine from an independent Qt application with a pinned revision. Revisit separate repositories when the interface has two proven consumers.

## Context

A library can have a separate API, release version, and source repository. Each solves a different problem. The Linux host and an application embedding a terminal already have different device and session responsibilities.

## Decision

### D1. Draw the boundary at the Rust interface

The engine owns parsing, cells, modes, input encoding, and replies. The host owns the PTY, event loop, time, and policy. Only the console host manages seats, display routing, KMS, logins, and the session sandbox. Two terminals in one application share process permissions.

Follow the proposed frame contract in ADR-1312. Keep the row interface independent of the engine. Demonstrate one renderer consuming both a terminal and independently supplied rows. An in-process view never replaces validation across the console's process boundary.

### D2. Prove consumption outside the workspace

An external client selects a full revision of the Rust package and commits its lockfile. It uses public APIs and builds without a sibling checkout or console devices. The first check drives a shell through a PTY, handles a resize, returns terminal replies, and closes the session. The client owns any private toolkit adapter. This experiment creates no public C ABI.

### D3. Reconsider extraction with evidence

A separate repository becomes useful if downstream hosts need a different release schedule or a smaller review and maintenance boundary. Before moving, test the library's self-contained source archive, its license notices, offline dependencies, API examples, conformance fixtures, and an upgrade in both hosts. Keep the terminal's optional image and bidirectional dependencies explicit.

Prefer a versioned Cargo dependency for released Rust consumers. A Git submodule pins a whole checkout. An update would require a second commit in the console and new checks that source archives contain the nested files. Choose that extra work only when the build actually needs the checkout beyond Cargo's package contents.

## Comparison and gaps

- [Ghostty](https://github.com/ghostty-org/ghostty/blob/main/PACKAGING-LIBGHOSTTY.md) builds an independently packaged terminal library from the main source tree. Its [installation guide](https://lib.ghostty.org/vt/installing.html) describes the C interface and separate version tags.
- [Alacritty](https://github.com/alacritty/alacritty/blob/master/Cargo.toml) keeps the application and terminal crate in one Rust workspace. [WezTerm](https://github.com/wezterm/wezterm/tree/main/term) exposes a terminal model whose caller provides the connection to the child.
- [kmscon](https://github.com/kmscon/kmscon) depends on a separate [libtsm](https://github.com/kmscon/libtsm) project. Its division of host responsibilities is useful even before a repository split.
- [kitty](https://github.com/kovidgoyal/kitty/blob/master/kitty/window.py) combines a window implementation with internal native types. That arrangement can work when the application is the primary consumer.

A standalone Qt build pinned to 69a718573 resolves the engine without a sibling checkout. Cargo also fetches the existing Arch packaging submodule when it fetches the Git source. A packaged crate could omit that unrelated checkout.

The Rust input interface is usable now. The independent frame producer and CPU renderer remain unproven. A stable C interface, detached source distribution, and compatibility guarantee each need their own evidence.

## Consequences

A change to the engine and its tests can travel in one commit. External clients must choose when to update and test that revision.
