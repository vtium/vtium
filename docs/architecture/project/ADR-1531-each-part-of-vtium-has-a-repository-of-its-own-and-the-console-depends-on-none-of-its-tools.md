---
contract: adr/v1
kind: decision
verb: change
capability: process
basis:
  - operator: aaronsb
    level: directed
    said: 'one of my principles for vtium is that it does not require [vtium-config] to run, the config files are completely dependable and predictable, therefore can be hand edited'
    via: in conversation with the steering session, 2026-12-24
  - operator: aaronsb
    level: directed
    said: 'ok, so generally these repos: fonts, vtium (core and core tools including the console identifier etc), vtium-config, vtium-tools, distro builders, docs'
    via: in conversation with the steering session, 2026-12-24
  - operator: aaronsb
    level: directed
    said: "don't forget libvtium"
    via: in conversation with the steering session, 2026-12-24
  - operator: aaronsb
    level: directed
    said: "oh and I guess our qt test console which might grow into it's own tool"
    via: in conversation with the steering session, 2026-12-24
  - operator: aaronsb
    level: guided
    said: "I sort of like the idea of using my own terminal I built myself"
    via: in conversation with the steering session, 2026-12-24
  - operator: aaronsb
    level: directed
    said: "the default posture for vtium (on arch, at least, and should be similar intent for other distros) is that it pulls in all these parts of the ecosystem to build the complete thing"
    via: in conversation with the steering session, 2026-12-24
  - operator: aaronsb
    level: directed
    said: "[this] makes it so libvtium becomes our data contract and helps us get to an actual stable spec"
    via: in conversation with the steering session, 2026-12-24
  - operator: aaronsb
    level: directed
    said: "let's put a plan that gets us to a finish with all the changes to repos and seperation of work. this could be alpha 19"
    via: in conversation with the steering session, 2026-12-24
  - operator: aaronsb
    level: directed
    said: "nobody really uses vtium that I can tell. it's alpha and it's at their peril right now, so no worries about changing things - release notes would be fine."
    via: in conversation with the steering session, 2026-12-24
  - operator: aaronsb
    level: guided
    said: 'we might be able to /greatly/ simplify the core vtium repo by moving vtium-config out of it'
    via: in conversation with the steering session, 2026-12-24
  - precedent: ADR-1525
  - evidence: "Tried on 2026-12-24 with 0.1.0-alpha.18 on the maintainer's test laptop: a console started with vtium-config made inaccessible to it, and with a vtium.conf of ten lines written by hand. It took the font set, the size and the color palette from the file, and vtium check-config explained the file."
  - evidence: "Counted at main 092a12d43: the twelve crates whose names begin with vtium-config hold 138,752 of the 621,758 lines of Rust under crates/*/src, and 90,229 of the 216,554 lines in the crates' tests, examples and fuzz targets. cargo tree lists 94 outside crates that vtium-config needs and the console does not."
  - evidence: "Counted over the merges from 0.1.0-alpha.10 to main 092a12d43, leaving out merges of 400 files or more: 611 branches touched the vtium-config crates. 417 of them touched no console crate, no settings and no font helper. 194 touched at least one."
  - evidence: "Read in the manifests at main 092a12d43: vtium-parse, vtium-term, vtium-image, vtium-font and vtium-render depend on each other and on no other vtium crate. vtium-config-core depends on nine other vtium crates."
agent:
  name: Claude
  model: claude-opus-5-6
observable:
  - "vtium starts, and check-config explains its file, on a machine where vtium-config is not installed."
  - "cargo tree in vtium's repository lists no crate of vtium-config or vtium-tools, in its tests or anywhere else."
status: accepted
date: 2026-12-24
deciders:
  - aaronsb
extends: [ADR-1525]
considered:
  - operator: aaronsb
    said: "I agree with your leans [merge the map of repositories]"
    via: session chat, 2026-12-24, answering the steering session's table of leans
related: [ADR-1500, ADR-1510, ADR-1522]
---

# ADR-1531: Each part of vtium has a repository of its own, and the console depends on none of its tools

## Summary

- **Decided:** vtium's parts live in repositories by what they are for: the console, the fonts, the configuration tool, the small tools, the Qt terminal, the packages and the website. Dependencies point one way. The tools build against a released vtium, and the console needs none of them to build, start or be configured. `vtium-config` moves out before the first beta. libvtium starts as an interface in a repository of its own, and its code follows when two programs outside the console have proven that interface.
- **What a person installs** stays the whole set by default, from packages of its parts.
- **Trades away:** one change across the console and `vtium-config` becomes two, in two repositories. About a third of `vtium-config`'s branches during the alphas were such changes. `vtium-config` gets a change to the console only once a release or a pinned revision carries it.
- **One-way?** No, but expensive. A repository can be merged back with its history. The packages, the links and the habits that follow a split take longer to move twice.
- **Probes:**
  - *Confident (the pages):* each page of documentation stays with the thing it describes, and the website gathers the pages. Pages that are generated from code, or checked against it, would drift if they lived somewhere else. Is that what you mean by a docs repository?
  - *Not confident (the font sets):* the shipped font sets would go to the fonts repository in the end, with the format staying in vtium. vtium's tests draw with those sets, so vtium would keep a pinned copy. Is the second copy worth having them beside the fonts?
- **Inversion:** Between one workspace that holds everything and a repository for every crate. Each repository here is something a person could install, or could read, without the others.

## Context

`vtium.conf` is a text file that a person can write by hand, and the console reads it without help. `vtium-config` is one way to write that file. The code says so already: the console starts and explains its configuration where `vtium-config` is missing. The repository does not. `vtium-config` holds more than a fifth of the workspace's source, two fifths of its test code, and most of its outside dependencies. Four of the console's own test files use its code.

New tools raise the same question. A small program that is useful in any terminal has no reason to wait for a console's release. ADR-1525 keeps the libraries in one workspace, and says to look again when their interface has two proven consumers.

One more tie does not show in the code. The packages ask `vtium-config` to add a new release's effects to a person's list of active ones during an upgrade, and skip that step where the tool is missing.

## Decision

### D1: the repositories

| Repository | What it holds |
|---|---|
| `vtium` | The console and the commands that are part of it, such as `check-config`, `status` and `identify`. Also the font and image helpers, the terminfo entry, and the format of `vtium.conf` and of font sets. The code of the engine and the renderer lives here too, until D7's last step. |
| `libvtium` | One crate that offers the names other programs use of the engine and the renderer, the tests of what they promise, and examples. It names a release of vtium for the code behind them, so the code can move here later without a change to any program that uses it. |
| `vtium-config` | The configuration tool and its demonstration. |
| `vtium-tools` | The small tools that a person runs as `vt`, which work in any terminal. |
| `vtium-fonts` | Cullet Mono and the project's font releases. |
| `vtium-qt` | A terminal in a desktop window, built on libvtium. It tests the library from outside. The aim is a terminal that the maintainer can use every day on the desktop. |
| `vtium-arch`, `vtium-debian`, `vtium-rpm`, `vtium-apk` | The packages, as ADR-1500 and ADR-1522 decide. |
| `website` | The site, gathered from the pages in the other repositories. |

### D2: dependencies point one way

- **The console depends on nothing above it.** vtium's build, tests and start use no code from `vtium-config`, `vtium-tools` or `vtium-qt`. `vtium config` still hands over to `vtium-config` where it is installed, and says so where it is not.
- **The tools name a vtium release.** Each one pins a tag, or a full revision between releases, and commits its lockfile.
- **What a file means is vtium's.** The format, its checks and their messages stay in vtium-settings, so a file written by hand and one written by `vtium-config` get the same answer.

### D3: two contracts hold the parts together

- **libvtium** is the contract for what a terminal shows, and a program outside the console takes the engine from nowhere else. It says what bytes from a program mean, what a screen holds, and how a screen is drawn. A program that uses it draws what the console draws.
- **The format of `vtium.conf` and of font sets** is the contract for what a person asks for. ADR-1510 says how it may change.

Each contract is what a stable specification of vtium would describe. A part that needs something neither one offers asks for it there, and does not reach into the console.

### D4: where a tool goes

A tool goes to `vtium-tools` when it is useful in a terminal that is not vtium. The ANSI art viewer, the clipboard tool and the picture gallery pass. `vtium-config` does not: it installs files as root and only makes sense beside the console. A program that the console starts, such as the font helper, stays in vtium.

### D5: the usual install is the whole of vtium

> Edited 2026-12-25: the maintainer decided that installing `vtium` brings everything on every distribution, and that nobody needs a migration from alpha 18. On Arch the section named `vtium-full` for that, and `vtium` was the console alone. Its last paragraph said that the release notes name the package to install after the upgrade.

Installing `vtium` brings the console, its fonts, `vtium-config` and the small tools. On Arch, `vtium` holds no files and depends on each part. The console there is the package `vtium-console`, and `vtium-full` adds the rest of the font sets with their fonts. The Debian and RPM packages of the console have the name `vtium` and recommend the other parts, so their package managers install them unless a person says no.

The console's own package still works alone. It never depends on a tool, and a small machine can leave the rest out.

The console packages up to alpha 18 hold `vtium-config` themselves. The release notes of the first release after it tell a person to remove vtium and install it again, and nothing else carries the parts across.

### D6: documentation stays with what it describes

Each repository holds the pages about its own part, and the website builds them into one site. A page that is generated from code, or that a check compares with code, stays beside that code.

### D7: the order

The split comes before the first beta. Until then a format, a package or a path may change for a practical reason, as ADR-1510 says, and nobody has been promised otherwise.

1. **Untangling inside vtium.** The shipped font sets move to a folder of their own. The console's tests, and the tools that draw specimens and pictures, stop using `vtium-config`, and the console itself does what its packages ask of `vtium-config` during an upgrade. The interface toolkit loses the screens and keys that belong to `vtium-config` alone, and stays in vtium beside the engine for every tool to use. This step ends when vtium passes its gates with `vtium-config`'s crates deleted.
2. **`vtium-config` moves,** with its history, its tests, its baselines and its open issues. The files do not change in the move.
3. **The small tools move** to `vtium-tools`.
4. **The packages follow,** and the release notes say what to install.
5. **libvtium is looked at again,** as ADR-1525 D3 says. `vtium-config` draws its previews with the engine and the renderer, so it is the second program to use them from outside, after `vtium-qt`.

`vtium-fonts` has Cullet Mono's builder already. vtium takes the built faces from its first release, and drops its own copy of the builder then. The tests that ADR-1510 asks for before the first beta come after the split, because that is when someone may first rely on a format.

## Consequences

### Positive

- A person who reads vtium's source reads the console.
- A change to the console no longer runs `vtium-config`'s tests, and the reverse.
- The rule that vtium runs without its tools is kept by the build, and no longer by care alone.

### Negative

- A new setting reaches `vtium-config` in a second change. Until then a person sets it by hand, which has to work anyway.
- `vtium-config` uses nine of vtium's crates today. Each one becomes an interface that a change can break, so step 2 should reduce their number.
- A failure that comes from both sides is harder to find. `vtium-config` needs a scheduled check against vtium's main branch.

## Alternatives considered

- **Split after the first beta.** The beta would have come sooner. Its first users would then have met the largest change to the packages, at a time when vtium has asked them to rely on it.
- **Leave `vtium-config` in vtium.** One change stays one change. The console's repository would go on carrying a program that the console does not need, and nothing would stop the two from growing together.
- **Put `vtium-config` in `vtium-tools`.** Its size and its outside dependencies would outweigh every other tool there, and a tool that writes system files needs its own care.
- **Move libvtium's code first.** The console changes the engine often, and only one program outside vtium uses it. Its interface would be fixed before anyone knew what it should be.
- **One repository for all documentation.** The checks that compare a page with the code would have to reach across repositories, and a page would change after the code it describes.
